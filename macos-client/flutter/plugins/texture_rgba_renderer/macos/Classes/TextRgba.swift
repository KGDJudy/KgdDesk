//
//  TextRgba.swift
//  texture_rgba_renderer
//
//  Created by kingtous on 2023/2/17.
//

import Foundation
import FlutterMacOS
import CoreVideo
import IOSurface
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
    // 当前发布给 Flutter 的缓冲下标（data 指向它）
    private var currentIndex = -1
    // 最近一次 copyPixelBuffer() 交出去的缓冲下标：Flutter 光栅线程 / WindowServer
    // 可能仍在合成它，解码线程在这之前绝不能往同一块 IOSurface 里写。
    private var lastCopiedIndex = -1
    // Flutter 光栅线程可能还持有前几帧的缓冲，轮换 4 个足够安全。
    private let poolCount = 4

    // KgdDesk 零拷贝通路：解码器直接把 VideoToolbox 解出来的 CVPixelBuffer
    // 交过来，这里在 GPU 上（VTPixelTransferSession）转成 BGRA 写进复用池，
    // 全程不落 CPU 内存。详见 FlutterRgbaRendererPluginOnCVPixelBuffer。
    private var transferSession: VTPixelTransferSession?
    // 同一时刻只允许一路 GPU 转换写缓冲（多显示器 / 多会话共用同一个 texture 时防并发覆盖）。
    private var transferBusy = false
    private var lastFailLogTime: CFTimeInterval = 0
    private var failCountSinceLog = 0
    private var busySkipFrames = 0

    /// 判断某块像素缓冲的 IOSurface 是否仍被别的进程（Flutter 引擎光栅线程 / WindowServer）
    /// 占用。只要还在用就绝不能往里写，否则 GPU 边读边写会把画面卡死。
    private func isSurfaceBusy(_ pb: CVPixelBuffer) -> Bool {
        guard let surf = CVPixelBufferGetIOSurface(pb)?.takeUnretainedValue() else {
            return false
        }
        return IOSurfaceIsInUse(surf)
    }

    private func throttledFailLog(_ msg: String) {
        let now = CACurrentMediaTime()
        if now - lastFailLogTime > 5 {
            NSLog("KgdDesk: %@ (failed %d frames in last window, busy-skipped %d)",
                  msg, failCountSinceLog, busySkipFrames)
            lastFailLogTime = now
            failCountSinceLog = 0
            busySkipFrames = 0
        }
    }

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
            lastCopiedIndex = currentIndex
            return Unmanaged.passRetained(data!)
        }
    }

    /// 选一块可写的缓冲：避开当前已发布的缓冲、最近一次交给 Flutter 合成的缓冲，
    /// 以及 IOSurface 仍被 Flutter / WindowServer 占用的缓冲。
    /// Flutter 没来取帧、或者引擎仍拿着更早的一帧在做合成时，轮换如果照常回绕就会
    /// 写进还在被采样的那块 IOSurface，GPU 边读边写会花屏甚至卡死画面。
    /// 返回 -1 表示池里此刻没有安全的缓冲可用，调用方应临时新建一块而不是硬写。
    private func pickWritableIndex() -> Int {
        let count = pool.count
        guard count > 0 else { return -1 }
        var idx = poolIndex % count
        for _ in 0..<count {
            if idx != currentIndex && idx != lastCopiedIndex && !isSurfaceBusy(pool[idx]) {
                return idx
            }
            idx = (idx + 1) % count
        }
        // 所有候选都还在被 GPU 读：宁可临时新建缓冲（见 markCvPixelBufferAvailable），
        // 只有 CPU 拷贝路径（锁内短拷贝）才退而求其次写进这里。
        return -1
    }

    private func nextWritableIndex() -> Int {
        let count = pool.count
        guard count > 0 else { return 0 }
        var idx = poolIndex % count
        var fallback = -1
        for _ in 0..<count {
            if idx != currentIndex && idx != lastCopiedIndex {
                if !isSurfaceBusy(pool[idx]) {
                    return idx
                }
                if fallback < 0 {
                    fallback = idx
                }
            }
            idx = (idx + 1) % count
        }
        return fallback >= 0 ? fallback : poolIndex % count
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
        currentIndex = -1
        lastCopiedIndex = -1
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
        let idx = nextWritableIndex()
        let pixelBuffer = pool[idx]
        poolIndex = (idx + 1) % pool.count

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
        self.currentIndex = idx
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
        // 1) 锁内只做状态操作：准备复用池、挑一块可写缓冲。
        //    pickedIndex == -1 表示池里的缓冲都还被占用（Flutter/WindowServer 仍在读），
        //    这时临时新建一块缓冲来写，绝不复用正在被读的 IOSurface。
        let picked: (buffer: CVPixelBuffer?, index: Int, transfer: VTPixelTransferSession)? = queue.sync { () -> (buffer: CVPixelBuffer?, index: Int, transfer: VTPixelTransferSession)? in
            guard width > 0 && height > 0 else {
                return nil
            }
            guard ensurePool(width: width, height: height), !pool.isEmpty else {
                return nil
            }
            if self.transferBusy {
                // 上一帧的 GPU 转换还没结束（多显示器/多路会话并发），丢掉这一帧
                self.busySkipFrames += 1
                return nil
            }
            if self.transferSession == nil {
                var session: VTPixelTransferSession?
                let status = VTPixelTransferSessionCreate(allocator: nil, pixelTransferSessionOut: &session)
                guard status == noErr, let s = session else {
                    self.throttledFailLog("VTPixelTransferSessionCreate failed: \(status)")
                    return nil
                }
                self.transferSession = s
            }
            guard let transfer = self.transferSession else {
                return nil
            }
            let idx = pickWritableIndex()
            self.transferBusy = true
            if idx >= 0 {
                self.poolIndex = (idx + 1) % self.pool.count
                return (self.pool[idx], idx, transfer)
            }
            self.busySkipFrames += 1
            return (nil, -1, transfer)
        }
        guard let (poolBuffer, dstIndex, transfer) = picked else {
            return false
        }
        // 池里没有安全缓冲：这一帧单独分配，交给 Flutter 合成完由 ARC 释放
        var fresh: CVPixelBuffer?
        let dst: CVPixelBuffer
        if let pb = poolBuffer {
            dst = pb
        } else {
            let result = CVPixelBufferCreate(
                kCFAllocatorDefault, width, height, kCVPixelFormatType_32BGRA,
                pixelBufferAttributes() as CFDictionary, &fresh)
            guard result == kCVReturnSuccess, let pb = fresh else {
                queue.sync { self.transferBusy = false }
                failCountSinceLog += 1
                throttledFailLog("temporary CVPixelBufferCreate failed: \(result)")
                return false
            }
            dst = pb
        }
        // 2) GPU 转换放在锁外：copyPixelBuffer 是 Flutter 光栅线程在调，不能让它等 GPU
        var status = VTPixelTransferSessionTransferImage(transfer, from: src, to: dst)
        if status != noErr {
            // 转换会话偶尔会被 VideoToolbox 判失效，重建后再试一次
            NSLog("KgdDesk: VTPixelTransferSessionTransferImage failed: %d, recreating session", status)
            var newSession: VTPixelTransferSession?
            if VTPixelTransferSessionCreate(allocator: nil, pixelTransferSessionOut: &newSession) == noErr,
               let s = newSession {
                status = VTPixelTransferSessionTransferImage(s, from: src, to: dst)
                if status == noErr {
                    queue.sync { self.transferSession = s }
                }
            }
        }
        guard status == noErr else {
            queue.sync { self.transferBusy = false }
            failCountSinceLog += 1
            throttledFailLog("VTPixelTransferSessionTransferImage failed: \(status)")
            return false
        }
        // 3) 锁内只发布指针，通知 Flutter 也放在锁外，避免锁顺序反转
        queue.sync {
            self.data = dst
            self.currentIndex = dstIndex
            self.width = width
            self.height = height
            self.transferBusy = false
        }
        if self.textureId != -1 {
            self.registry?.textureFrameAvailable(self.textureId)
            return true
        }
        return false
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
