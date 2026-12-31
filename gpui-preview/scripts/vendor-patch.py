#!/usr/bin/env python3
"""重建交叉编译所需的 vendored 副本，并打上三处补丁。

背景：本机（Linux）交叉编译 Windows 版 GPUI 时，
1. gpui / gpui_platform 默认打开 windows-manifest，需要 llvm-rc + clang-cl（本机没有 LLVM 工具链）；
2. gpui_renderer_d3d11 的 release 路径要用 fxc.exe 预编译 HLSL（只有 Windows 上才有）。

补丁内容：
- gpui：从默认特性里去掉 windows-manifest（清单改由本工程 build.rs 用 mingw windres 编译注入）
- gpui_platform：去掉 Windows 分支对 gpui 的 windows-manifest 强制要求
- gpui_renderer_d3d11：着色器占位为空时，改为运行时调用系统 d3dcompiler_47.dll 现场编译
用法：python3 scripts/vendor-patch.py
"""
import glob
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
VENDOR = os.path.join(ROOT, "vendor")


def registry_dir(name, version):
    pattern = os.path.expanduser(f"~/.cargo/registry/src/*/{name}-{version}")
    hits = glob.glob(pattern)
    if not hits:
        sys.exit(f"找不到 {name}-{version}，请先 `cargo fetch`")
    return hits[0]


def vendor(name, version):
    src = registry_dir(name, version)
    dst = os.path.join(VENDOR, name)
    if os.path.isdir(dst):
        shutil.rmtree(dst)
    shutil.copytree(src, dst)
    return dst


def patch_file(path, old, new):
    with open(path, encoding="utf-8") as f:
        text = f.read()
    if new in text and old not in text:
        return
    if old not in text:
        sys.exit(f"补丁锚点未找到：{path}")
    with open(path, "w", encoding="utf-8") as f:
        f.write(text.replace(old, new))


def main():
    os.makedirs(VENDOR, exist_ok=True)

    gpui = vendor("gpui", "0.3.0")
    patch_file(
        os.path.join(gpui, "Cargo.toml"),
        'default = [\n    "font-kit",\n    "wayland",\n    "x11",\n    "windows-manifest",\n]',
        'default = [\n    "font-kit",\n    "wayland",\n    "x11",\n]',
    )

    platform = vendor("gpui_platform", "0.3.0")
    patch_file(
        os.path.join(platform, "Cargo.toml"),
        'version = "=0.3.0"\nfeatures = ["windows-manifest"]\ndefault-features = false\npackage = "gpui"',
        'version = "=0.3.0"\ndefault-features = false\npackage = "gpui"',
    )

    renderer = vendor("gpui_renderer_d3d11", "0.3.0")
    subprocess.run(
        [
            "patch",
            "-p0",
            "--forward",
            "-i",
            os.path.join(HERE, "gpui_renderer_d3d11-runtime-shaders.patch"),
        ],
        cwd=renderer,
        check=True,
    )
    print("vendor 已重建并打好补丁")


if __name__ == "__main__":
    main()
