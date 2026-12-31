# GPUI 界面原型（gpui-test 分支）

用 [GPUI](https://crates.io/crates/gpui) 0.3.0（Zed 的 GPU UI 框架）重画了一遍界面，**只验证观感**，不含任何计算逻辑。

## 能做什么

- 左侧 6 个功能模块可点，右侧标题 / 副标题、卡片、按钮行跟着切
- 浅色 / 深色切换（配色常量与 egui 版逐值一致）
- 字体用主工程同一份思源黑体子集（`assets/font_shipfea.otf`）
- 窗口 1270×900 逻辑点，PerMonitorV2 DPI 感知

## 不能做什么（对比 egui 正式版）

| 项 | GPUI 原型 |
| --- | --- |
| 计算 / 转换 / 导出 CSV | 全部没有，按钮是空壳 |
| 云母 / 亚克力背景 | 无。GPUI 不提供材质接口，要自己调 DWM |
| 输入框右键菜单 | 无（egui 版是系统原生菜单） |
| 另存为对话框 | 无 |
| 主题 / 置顶持久化 | 无 ini |
| 界面缩放滑块 | 只是个静态滑块 |

## 平台

- **Windows 10 1903+ / Windows 11**，需要 DX11 显卡（GPUI 官方要求）
- **不支持 Win7**：GPUI 走 D3D11 + DirectComposition，官方最低就是 Win10 1903
- macOS / Linux 不在此分支范围内（macOS 用不了 PATRAN，Linux 桌面环境还没定）

## 构建（Linux 交叉编译到 Windows）

本机没有 LLVM 工具链（无 clang-cl / llvm-rc），也没有 fxc.exe，所以绕了三处：

1. **清单**：关掉 gpui 的 `windows-manifest` 特性，改由本工程 `build.rs` 用 mingw 的
   `x86_64-w64-mingw32-windres` 编译 `assets/app.rc`，再以 `cargo:rustc-link-arg` 注入。
   效果等价：`.rsrc` 段里有 PerMonitorV2 + Common-Controls。
2. **着色器**：`gpui_renderer_d3d11` 的 release 路径要 `fxc.exe`。改成占位为空时，
   运行时 `LoadLibraryW("d3dcompiler_47.dll")` + `D3DCompile` 现场编译同一份 `shaders.hlsl`
   （Win10/11 自带该 DLL）。因此**必须用 `debug-assertions = true` 的 profile**，
   即本工程的 `shipui` profile（继承 dev，但 opt-level=2、debug=0）。
3. **vendor**：`gpui` / `gpui_platform` / `gpui_renderer_d3d11` 三个包在 `vendor/` 下打了补丁，
   不入库；用 `python3 scripts/vendor-patch.py` 一键重建（含 `scripts/*.patch`）。

```bash
# 1) 重建 vendor（首次或升级 gpui 后）
python3 gpui-preview/scripts/vendor-patch.py

# 2) 出包
export RUSTFLAGS="-C target-feature=+crt-static"
cd gpui-preview
cargo xwin build --profile shipui --target x86_64-pc-windows-msvc
# 产物：<CARGO_TARGET_DIR>/x86_64-pc-windows-msvc/shipui/ship_fea_gpui_preview.exe
```

产物是单文件、静态 CRT（不依赖 vcruntime），约 15 MB。
