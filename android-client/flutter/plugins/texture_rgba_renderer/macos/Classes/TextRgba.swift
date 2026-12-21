//
//  TextRgba.swift
//  texture_rgba_renderer
//
//  Created by kingtous on 2023/2/17.
//

import Foundation
import FlutterMacOS
import CoreVideo
import VideoToolbox

@objc public class TextRgba: NSObject, FlutterTexture {
    public var textureId: Int64 = -1
    private var registry: FlutterTextureRegistry?
    private var data: CVPixelBuffer?
    private var width: Int = 0
    private var height: Int = 0
    private let queue = DispatchQueue(label: "text_rgba_sync_queue")

    // 复用像素缓冲：每次 `CVPixelBufferCreate` 都会新建一个 IOSurface，
    // 实测 2560x1440 上一帧要 10~13ms（几乎全是分配 + 首次写入的缺页开销），
    // 固定几个缓冲轮换后同样的拷贝只要 2ms 左右。
    private var pool: [CVPixelBuffer] = []
    private var poolWidth = 0
    private var poolHeight = 0
    private var poolIndex = 0
    // Flutter 光栅线程可能还持有前几帧的缓冲，轮换 4 个足够安全。
    private let poolCount = 4

    // KgdDesk 零拷贝通路：解码器直接把 VideoToolbox 解出来的 CVPixelBuffer
    // 交过来，这里在 GPU 上（VTPixelTransferSession）转成 BGRA 写进复用池，
    // 全程不落 CPU 内存。详见 FlutterRgbaRendererPluginOnCVPixelBuffer。
    private var transferSession: VTPixelTransferSession?

    public static func new(registry: FlutterTextureRegistry?) -> TextRgba {
        let textRgba = TextRgba()
        textRgba.registry = registry
        textRgba.textureId = registry?.register(textRgba) ?? -1
        return textRgba
    }

    public func copyPixelBuffer() -> Unmanaged<CVPixelBuffer>? {
        queue.sync {
            if (data == nil) {
                return nil
            }
            return Unmanaged.passRetained(data!)
        }
    }

    private func pixelBufferAttributes() -> [String: Any] {
        return [
            // macOS only support 32BGRA currently.
            kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
            kCVPixelBufferMetalCompatibilityKey as String: true,
            kCVPixelBufferOpenGLCompatibilityKey as String: true,
            kCVPixelBufferIOSurfacePropertiesKey as String: [:] as CFDictionary,
            // https://developer.apple.com/forums/thread/712709
            kCVPixelBufferBytesPerRowAlignmentKey as String: 64
        ]
    }

    private func ensurePool(width: Int, height: Int) -> Bool {
        if !pool.isEmpty && poolWidth == width && poolHeight == height {
            return true
        }
        pool.removeAll()
        poolIndex = 0
        let dict = pixelBufferAttributes()
        for _ in 0..<poolCount {
            var pb: CVPixelBuffer?
            let result = CVPixelBufferCreate(
                kCFAllocatorDefault, width, height, kCVPixelFormatType_32BGRA,
                dict as CFDictionary, &pb)
            guard result == kCVReturnSuccess, let pixelBuffer = pb else {
                pool.removeAll()
                return false
            }
            pool.append(pixelBuffer)
        }
        poolWidth = width
        poolHeight = height
        return true
    }

    private func _markFrameAvaliable(buffer: UnsafePointer<UInt8>, len: Int, width: Int, height: Int, stride_align: Int) -> Bool {
        guard width > 0 && height > 0 && len > 0 else {
            return false
        }
        guard ensurePool(width: width, height: height), !pool.isEmpty else {
            return false
        }
        let pixelBuffer = pool[poolIndex]
        poolIndex = (poolIndex + 1) % pool.count

        CVPixelBufferLockBaseAddress(pixelBuffer, [])
        defer { CVPixelBufferUnlockBaseAddress(pixelBuffer, []) }
        guard let dst = CVPixelBufferGetBaseAddress(pixelBuffer) else {
            return false
        }

        // Rust 侧给的是一块按 `stride_align` 对齐的连续内存，目标缓冲的行宽由
        // CVPixelBuffer 决定，两者不一定相等。以前是直接 memcpy(len)，行宽不一致
        // 时整幅图会错位（表现就是花屏、发紫），这里按行拷贝兜住。
        let dstStride = CVPixelBufferGetBytesPerRow(pixelBuffer)
        let rowBytes = min(width * 4, dstStride)
        let srcStride: Int
        if stride_align > 1 {
            srcStride = (width * 4 + stride_align - 1) / stride_align * stride_align
        } else {
            srcStride = width * 4
        }
        let rows = min(height, len / max(srcStride, 1))
        if srcStride == dstStride {
            memcpy(dst, buffer, min(len, dstStride * rows))
        } else {
            for y in 0..<rows {
                memcpy(
                    dst.advanced(by: y * dstStride),
                    buffer.advanced(by: y * srcStride),
                    rowBytes)
            }
        }

        self.data = pixelBuffer
        self.width = width
        self.height = height
        if textureId != -1 {
            registry?.textureFrameAvailable(textureId)
            return true
        } else {
            return false
        }
    }

    /// 零拷贝入口：`pixelBuffer` 是 Rust 侧 retain 过的 CVPixelBufferRef，
    /// 所有权随这次调用转移过来（takeRetainedValue）。
    /// NV12/YUV -> BGRA 由 VTPixelTransferSession 在 GPU 上完成（实测 1440p 0.3ms），
    /// 比解码后回读内存再 libyuv 转换省 15ms/帧左右。
    @objc public func markCvPixelBufferAvailable(_ pixelBuffer: UnsafeMutableRawPointer, width: Int, height: Int) -> Bool {
        let src = Unmanaged<CVPixelBuffer>.fromOpaque(pixelBuffer).takeRetainedValue()
        return queue.sync {
            guard width > 0 && height > 0 else {
                return false
            }
            guard ensurePool(width: width, height: height), !pool.isEmpty else {
                return false
            }
            if self.transferSession == nil {
                var session: VTPixelTransferSession?
                let status = VTPixelTransferSessionCreate(allocator: nil, pixelTransferSessionOut: &session)
                guard status == noErr, let s = session else {
                    NSLog("KgdDesk: VTPixelTransferSessionCreate failed: %d", status)
                    return false
                }
                self.transferSession = s
            }
            let dst = self.pool[self.poolIndex]
            self.poolIndex = (self.poolIndex + 1) % self.pool.count
            let status = VTPixelTransferSessionTransferImage(self.transferSession!, from: src, to: dst)
            guard status == noErr else {
                NSLog("KgdDesk: VTPixelTransferSessionTransferImage failed: %d", status)
                return false
            }
            self.data = dst
            self.width = width
            self.height = height
            if self.textureId != -1 {
                self.registry?.textureFrameAvailable(self.textureId)
                return true
            } else {
                return false
            }
        }
    }

    @objc public func markFrameAvaliableRaw(buffer: UnsafePointer<UInt8>, len: Int, width: Int, height: Int, stride_align: Int) -> Bool {
        queue.sync {
            _markFrameAvaliable(buffer: buffer, len: len, width: width, height: height, stride_align: stride_align)
        }
    }


    @objc public func markFrameAvaliable(data: Data, width: Int, height: Int, stride_align: Int) -> Bool {
        data.withUnsafeBytes { buffer in
            markFrameAvaliableRaw(
                buffer: buffer.baseAddress!.assumingMemoryBound(to: UInt8.self),
                len: data.count,
                width: width,
                height: height,
                stride_align: stride_align)
        }
    }
}
