//! Windows 下用 mingw 的 windres 编译清单资源，再作为链接输入注入。
//! gpui 自带的 windows-manifest feature 走 llvm-rc + clang-cl，交叉编译环境里没有，因此关掉它自己来。
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    println!("cargo:rerun-if-env-changed=WINDRES");

    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() != "windows" {
        return;
    }
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let obj = out_dir.join("app_res.o");
    let assets = std::fs::canonicalize("assets").expect("assets 目录");

    let candidates = [
        std::env::var("WINDRES").unwrap_or_default(),
        "/home/user/.local/xmingw/usr/bin/x86_64-w64-mingw32-windres".to_string(),
        "x86_64-w64-mingw32-windres".to_string(),
    ];
    for tool in candidates.iter().filter(|t| !t.is_empty()) {
        let ok = std::process::Command::new(tool)
            .arg("--input-format=rc")
            .arg("--output-format=coff")
            .arg("-I")
            .arg(&assets)
            .arg("-i")
            .arg(assets.join("app.rc"))
            .arg("-o")
            .arg(&obj)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            println!("cargo:rustc-link-arg={}", obj.display());
            return;
        }
    }
    panic!("找不到可用的 windres（可设置 WINDRES 环境变量指向 windres 可执行文件）");
}
