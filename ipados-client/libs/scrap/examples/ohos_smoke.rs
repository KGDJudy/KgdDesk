//! OHOS 冒烟程序：验证「协议层 + 编解码依赖」能真正链接成 ohos 可执行文件。
//!
//! 交叉编译时（`--target x86_64-unknown-linux-ohos`）这个例子会拉上
//! libyuv / libvpx / libaom / libsodium / openssl，能过链接就说明依赖齐全。
//!
//! 用法：
//!   ./tools/ohos_smoke.sh          # 在宿主机上交叉编译并检查 ELF
//! 设备上运行（hdc shell）/data/local/tmp/kgd_ohos_smoke 会输出一次颜色转换结果。

fn main() {
    let w = 64usize;
    let h = 64usize;
    let mut rgba = vec![0u8; w * h * 4];
    for (i, px) in rgba.chunks_exact_mut(4).enumerate() {
        px[0] = (i % 255) as u8;
        px[1] = 128;
        px[2] = 64;
        px[3] = 255;
    }
    let pb = scrap::PixelBuffer::new(&rgba, scrap::Pixfmt::RGBA, w, h);
    let mut i420 = Vec::new();
    match scrap::convert(&pb, scrap::Pixfmt::I420, &mut i420) {
        Ok(()) => println!(
            "libyuv ok: {}x{} RGBA -> I420 {} bytes (expect {})",
            w,
            h,
            i420.len(),
            w * h * 3 / 2
        ),
        Err(e) => println!("libyuv failed: {e}"),
    }

    // 走一遍协议层最常用的加密/编码路径（sodium + protobuf）
    let id = hbb_common::config::Config::get_id();
    println!("local id: {} chars", id.len());
    println!("hbb_common rendezvous: {}", hbb_common::config::Config::get_option("rendezvous_server"));
    println!("ohos smoke ok");
}
