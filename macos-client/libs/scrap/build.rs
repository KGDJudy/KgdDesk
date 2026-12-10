use std::{
    env, fs,
    path::{Path, PathBuf},
    println,
};

#[cfg(all(target_os = "linux", feature = "linux-pkg-config"))]
fn link_pkg_config(name: &str) -> Vec<PathBuf> {
    // sometimes an override is needed
    let pc_name = match name {
        "libvpx" => "vpx",
        _ => name,
    };
    let lib = pkg_config::probe_library(pc_name)
        .expect(format!(
            "unable to find '{pc_name}' development headers with pkg-config (feature linux-pkg-config is enabled).
            try installing '{pc_name}-dev' from your system package manager.").as_str());

    lib.include_paths
}
#[cfg(not(all(target_os = "linux", feature = "linux-pkg-config")))]
fn link_pkg_config(_name: &str) -> Vec<PathBuf> {
    unimplemented!()
}

/// Link vcpkg package.
fn link_vcpkg(mut path: PathBuf, name: &str) -> PathBuf {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    let mut target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    if target_arch == "x86_64" {
        target_arch = "x64".to_owned();
    } else if target_arch == "x86" {
        target_arch = "x86".to_owned();
    } else if target_arch == "loongarch64" {
        target_arch = "loongarch64".to_owned();
    } else if target_arch == "aarch64" {
        target_arch = "arm64".to_owned();
    } else {
        target_arch = "arm".to_owned();
    }
    let mut target = if target_os == "macos" {
        if target_arch == "x64" {
            "x64-osx".to_owned()
        } else if target_arch == "arm64" {
            "arm64-osx".to_owned()
        } else {
            format!("{}-{}", target_arch, target_os)
        }
    } else if target_os == "windows" {
        format!("{}-windows-static", target_arch)
    } else {
        format!("{}-{}", target_arch, target_os)
    };
    if target_arch == "x86" {
        target = target.replace("x64", "x86");
    }
    println!("cargo:info={}", target);
    if let Ok(vcpkg_root) = std::env::var("VCPKG_INSTALLED_ROOT") {
        path = vcpkg_root.into();
    } else {
        path.push("installed");
    }
    path.push(target);
    println!(
        "cargo:rustc-link-lib=static={}",
        name.trim_start_matches("lib")
    );
    println!(
        "cargo:rustc-link-search={}",
        path.join("lib").to_str().unwrap()
    );
    let include = path.join("include");
    println!("cargo:include={}", include.to_str().unwrap());
    include
}

/// Link homebrew package(for Mac M1).
fn link_homebrew_m1(name: &str) -> PathBuf {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    if target_os != "macos" || target_arch != "aarch64" {
        panic!("Couldn't find VCPKG_ROOT, also can't fallback to homebrew because it's only for macos aarch64.");
    }
    let mut path = PathBuf::from("/opt/homebrew/Cellar");
    path.push(name);
    let entries = if let Ok(dir) = std::fs::read_dir(&path) {
        dir
    } else {
        panic!("Could not find package in {}. Make sure your homebrew and package {} are all installed.", path.to_str().unwrap(),&name);
    };
    let mut directories = entries
        .into_iter()
        .filter(|x| x.is_ok())
        .map(|x| x.unwrap().path())
        .filter(|x| x.is_dir())
        .collect::<Vec<_>>();
    // Find the newest version.
    directories.sort_unstable();
    if directories.is_empty() {
        panic!(
            "There's no installed version of {} in /opt/homebrew/Cellar",
            name
        );
    }
    path.push(directories.pop().unwrap());
    // Link the library.
    println!(
        "cargo:rustc-link-lib=static={}",
        name.trim_start_matches("lib")
    );
    // Add the library path.
    println!(
        "cargo:rustc-link-search={}",
        path.join("lib").to_str().unwrap()
    );
    // Add the include path.
    let include = path.join("include");
    println!("cargo:include={}", include.to_str().unwrap());
    include
}

/// Find package. By default, it will try to find vcpkg first, then homebrew(currently only for Mac M1).
/// If building for linux and feature "linux-pkg-config" is enabled, will try to use pkg-config
/// unless check fails (e.g. NO_PKG_CONFIG_libyuv=1)
fn find_package(name: &str) -> Vec<PathBuf> {
    let no_pkg_config_var_name = format!("NO_PKG_CONFIG_{name}");
    println!("cargo:rerun-if-env-changed={no_pkg_config_var_name}");
    if cfg!(all(target_os = "linux", feature = "linux-pkg-config"))
        && std::env::var(no_pkg_config_var_name).as_deref() != Ok("1")
    {
        link_pkg_config(name)
    } else if let Ok(vcpkg_root) = std::env::var("VCPKG_ROOT") {
        vec![link_vcpkg(vcpkg_root.into(), name)]
    } else {
        // Try using homebrew
        vec![link_homebrew_m1(name)]
    }
}

fn generate_bindings(
    ffi_header: &Path,
    include_paths: &[PathBuf],
    ffi_rs: &Path,
    exact_file: &Path,
    regex: &str,
) {
    let mut b = bindgen::builder()
        .header(ffi_header.to_str().unwrap())
        .allowlist_type(regex)
        .allowlist_var(regex)
        .allowlist_function(regex)
        .rustified_enum(regex)
        .trust_clang_mangling(false)
        .layout_tests(false) // breaks 32/64-bit compat
        .generate_comments(false); // comments have prefix /*!\

    for dir in include_paths {
        b = b.clang_arg(format!("-I{}", dir.display()));
    }

    b.generate().unwrap().write_to_file(ffi_rs).unwrap();
    fs::copy(ffi_rs, exact_file).ok(); // ignore failure
}

fn gen_vcpkg_package(package: &str, ffi_header: &str, generated: &str, regex: &str) {
    let includes = find_package(package);
    let src_dir = env::var_os("CARGO_MANIFEST_DIR").unwrap();
    let src_dir = Path::new(&src_dir);
    let out_dir = env::var_os("OUT_DIR").unwrap();
    let out_dir = Path::new(&out_dir);

    let ffi_header = src_dir.join("src").join("bindings").join(ffi_header);
    println!("rerun-if-changed={}", ffi_header.display());
    for dir in &includes {
        println!("rerun-if-changed={}", dir.display());
    }

    let ffi_rs = out_dir.join(generated);
    let exact_file = src_dir.join("generated").join(generated);
    generate_bindings(&ffi_header, &includes, &ffi_rs, &exact_file, regex);
}

// If you have problems installing ffmpeg, you can download $VCPKG_ROOT/installed from ci
// Linux require link in hwcodec
/*
fn ffmpeg() {
    // ffmpeg
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let static_libs = vec!["avcodec", "avutil", "avformat"];
    static_libs.iter().for_each(|lib| {
        find_package(lib);
    });
    if target_os == "windows" {
        println!("cargo:rustc-link-lib=static=libmfx");
    }

    // os
    let dyn_libs: Vec<&str> = if target_os == "windows" {
        ["User32", "bcrypt", "ole32", "advapi32"].to_vec()
    } else if target_os == "linux" {
        let mut v = ["va", "va-drm", "va-x11", "vdpau", "X11", "stdc++"].to_vec();
        if target_arch == "x86_64" {
            v.push("z");
        }
        v
    } else if target_os == "macos" || target_os == "ios" {
        ["c++", "m"].to_vec()
    } else if target_os == "android" {
        ["z", "m", "android", "atomic"].to_vec()
    } else {
        panic!("unsupported os");
    };
    dyn_libs
        .iter()
        .map(|lib| println!("cargo:rustc-link-lib={}", lib))
        .count();

    if target_os == "macos" || target_os == "ios" {
        println!("cargo:rustc-link-lib=framework=CoreFoundation");
        println!("cargo:rustc-link-lib=framework=CoreVideo");
        println!("cargo:rustc-link-lib=framework=CoreMedia");
        println!("cargo:rustc-link-lib=framework=VideoToolbox");
        println!("cargo:rustc-link-lib=framework=AVFoundation");
    }
}
*/

/// OHOS（KaihongOS 等 OpenHarmony 发行版）分支：没有 vcpkg，也就没有 libyuv/libvpx/aom。
///
/// 布局转换仍然需要 libyuv（`convert.rs` 直接调它的 C 接口），所以这里用仓库内置的
/// `third_party/libyuv` 源码，按目标 ABI 现场编成静态库，再用 bindgen 生成绑定。
/// 编解码不依赖 vpx/aom：H.264/H.265 走系统 AVCodec，软解走 ffmpeg（见 common/ohos.rs）。
fn build_for_ohos() {
    use std::path::{Path, PathBuf};

    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ly = manifest.join("third_party").join("libyuv");
    let ly_include = ly.join("include");
    let ly_source = ly.join("source");

    // 1) 编译 libyuv 静态库（C++17，纯 C 实现，不依赖 SIMD 汇编文件）
    let mut cc = cc::Build::new();
    cc.cpp(true)
        .std("c++17")
        .warnings(false)
        .opt_level(2)
        .include(&ly_include)
        .define("LIBYUV_DISABLE_NEON", None)
        .flag_if_supported("-fPIC")
        .flag_if_supported("-fno-exceptions")
        .flag_if_supported("-fno-rtti");
    let mut sources: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = fs::read_dir(&ly_source) {
        for entry in rd.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("cc") {
                sources.push(path);
            }
        }
    }
    sources.sort();
    if sources.is_empty() {
        panic!(
            "libyuv 源码缺失：{} 下没有 .cc 文件",
            ly_source.display()
        );
    }
    for path in &sources {
        cc.file(path);
        println!("cargo:rerun-if-changed={}", path.display());
    }
    println!("cargo:rerun-if-changed={}", ly_include.display());
    cc.compile("yuv");

    // 2) 生成 Rust 绑定（libyuv 由本脚本编，vpx/aom 用预编译依赖）
    gen_ohos_bindings(
        &manifest,
        "yuv_ffi.h",
        "yuv_ffi.rs",
        &[ly_include.clone()],
        ".*",
    );

    // 3) libvpx / libaom：用 tools/ohos_deps.sh 预编译好的静态库
    let deps = PathBuf::from(env::var("KGD_OHOS_DEPS").unwrap_or_else(|_| {
        format!(
            "{}/kgd-deps",
            env::var("HOME").unwrap_or_else(|_| ".".into())
        )
    }));
    for (name, dir, header, generated, regex, link) in [
        ("libvpx", "vpx-ohos", "vpx_ffi.h", "vpx_ffi.rs", "^[vV].*", "vpx"),
        ("libaom", "aom-ohos", "aom_ffi.h", "aom_ffi.rs", "^(aom|AOM|OBU|AV1).*", "aom"),
    ] {
        let root = deps.join(dir);
        let include = root.join("include");
        let lib = root.join("lib");
        if !include.is_dir() || !lib.is_dir() {
            panic!(
                "缺少 OHOS 依赖 {name}：{}（先跑 tools/ohos_deps.sh）",
                root.display()
            );
        }
        println!("cargo:rustc-link-search=native={}", lib.display());
        println!("cargo:rustc-link-lib=static={link}");
        gen_ohos_bindings(&manifest, header, generated, &[include], regex);
    }

    // OpenHarmony 的 C++ 运行时是 libc++
    println!("cargo:rustc-link-lib=c++");
    println!("cargo:rustc-link-lib=m");
}

/// 用 bindgen 生成 ohos 目标的绑定。clang 需要 `--target`，否则会按宿主
/// （macOS）的类型布局生成，指针宽度一致但结构体对齐可能不同。
fn gen_ohos_bindings(
    manifest: &std::path::Path,
    header: &str,
    generated: &str,
    include_paths: &[std::path::PathBuf],
    regex: &str,
) {
    let ffi_header = manifest.join("src").join("bindings").join(header);
    let ffi_rs = std::path::Path::new(&env::var("OUT_DIR").unwrap()).join(generated);
    let exact_file = manifest.join("generated").join(generated);
    let mut builder = bindgen::builder()
        .header(ffi_header.to_str().unwrap())
        .allowlist_type(regex)
        .allowlist_var(regex)
        .allowlist_function(regex)
        .rustified_enum(regex)
        .trust_clang_mangling(false)
        .layout_tests(false)
        .generate_comments(false)
        .clang_arg("--target=x86_64-linux-ohos")
        .clang_arg("-D__MUSL__");
    for dir in include_paths {
        builder = builder.clang_arg(format!("-I{}", dir.display()));
    }
    if let Ok(sysroot) = env::var("OHOS_SYSROOT") {
        builder = builder
            .clang_arg(format!("-I{}/usr/include", sysroot))
            .clang_arg(format!("-I{}/usr/include/x86_64-linux-ohos", sysroot));
    }
    println!("cargo:rerun-if-changed={}", ffi_header.display());
    builder.generate().unwrap().write_to_file(&ffi_rs).unwrap();
    fs::copy(&ffi_rs, &exact_file).ok();
}

fn main() {
    // in this crate, these are also valid configurations
    println!("cargo:rustc-check-cfg=cfg(dxgi,quartz,x11,ohos)");
    // OHOS(KaihongOS 等)：没有 vcpkg 的 libyuv/libvpx/aom，采集与编解码
    // 走鸿蒙原生 AVCodec/AVScreenCapture（见 common/ohos.rs）。
    if std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default() == "ohos" {
        println!("cargo:rustc-cfg=ohos");
        build_for_ohos();
        return;
    }

    // there is problem with cfg(target_os) in build.rs, so use our workaround
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();

    // note: all link symbol names in x86 (32-bit) are prefixed wth "_".
    // run "rustup show" to show current default toolchain, if it is stable-x86-pc-windows-msvc,
    // please install x64 toolchain by "rustup toolchain install stable-x86_64-pc-windows-msvc",
    // then set x64 to default by "rustup default stable-x86_64-pc-windows-msvc"
    let target = target_build_utils::TargetInfo::new();
    if target.unwrap().target_pointer_width() != "64" {
        // panic!("Only support 64bit system");
    }
    env::remove_var("CARGO_CFG_TARGET_FEATURE");
    env::set_var("CARGO_CFG_TARGET_FEATURE", "crt-static");

    find_package("libyuv");
    gen_vcpkg_package("libvpx", "vpx_ffi.h", "vpx_ffi.rs", "^[vV].*");
    gen_vcpkg_package("aom", "aom_ffi.h", "aom_ffi.rs", "^(aom|AOM|OBU|AV1).*");
    gen_vcpkg_package("libyuv", "yuv_ffi.h", "yuv_ffi.rs", ".*");
    // ffmpeg();

    if target_os == "ios" {
        // nothing
    } else if target_os == "android" {
        println!("cargo:rustc-cfg=android");
    } else if cfg!(windows) {
        // The first choice is Windows because DXGI is amazing.
        println!("cargo:rustc-cfg=dxgi");
    } else if cfg!(target_os = "macos") {
        // Quartz is second because macOS is the (annoying) exception.
        println!("cargo:rustc-cfg=quartz");
    } else if cfg!(unix) {
        // On UNIX we pray that X11 (with XCB) is available.
        println!("cargo:rustc-cfg=x11");
    }
}
