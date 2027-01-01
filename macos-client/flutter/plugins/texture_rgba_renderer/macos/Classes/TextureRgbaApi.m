//
//  TextureRgbaApi.m
//  texture_rgba_renderer
//
//  Created by kingtous on 2023/2/19.
//

#import <Foundation/Foundation.h>
#import "texture_rgba_renderer/texture_rgba_renderer-Swift.h"

#if __cplusplus
extern "C" {
#endif
    
/// Keep the same name with Windows.
void FlutterRgbaRendererPluginOnRgba(void* texture_rgba_ptr, const uint8_t* buffer, int len, int width, int height, int stride_align) {
    TextRgba* texture_rgba = (__bridge TextRgba *)(texture_rgba_ptr);
    [texture_rgba markFrameAvaliableRawWithBuffer:buffer len:len width:width height:height stride_align: stride_align];
}

/// KgdDesk: 零拷贝入口。pixel_buffer 是已 retain 的 CVPixelBufferRef，
/// 所有权随调用转移给插件。
int FlutterRgbaRendererPluginOnCVPixelBuffer(void* texture_rgba_ptr, void* pixel_buffer, int width, int height) {
    TextRgba* texture_rgba = (__bridge TextRgba *)(texture_rgba_ptr);
    if (texture_rgba == nil) {
        return 0;
    }
    BOOL ok = [texture_rgba markCvPixelBufferAvailable:pixel_buffer width:width height:height];
    return ok ? 1 : 0;
}

#if __cplusplus
} //Extern C
#endif
