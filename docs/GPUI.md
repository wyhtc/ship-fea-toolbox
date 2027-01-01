# GPUI 版（gpui-test 分支）

界面从 egui 全量迁到 [GPUI](https://crates.io/crates/gpui) 0.3.0（Zed 的 GPU UI 框架），
六个功能模块全部带真实计算逻辑，逻辑部分直接复用 `src/logic.rs`（与 egui 版同一份代码）。

## 功能

| 模块 | 状态 |
| --- | --- |
| 线型坐标提取（水线面 / 横剖面 / 纵剖面） | 可用，含示例填充、复制结果、一键清空 |
| 球扁钢等效 | 可用，三种腐蚀扣除方式互斥 |
| 锚泊板厚计算 | 可用，附常用板厚速查 |
| 分力计算器 | 可用，常用角度一键填、带合力回代校核 |
| 螺栓有效面积 | 可用，28 种常用粗牙螺纹 |
| 螺栓力转换 | 可用：粘贴 Excel 表格 → 起始节点号 → 表格内可改 → 导出 CSV（系统另存为对话框） |

螺栓力页两条提示保留在输入区上方：先定义好 Patran 节点编号；提前插入足够数量的 ROW。
「一键清空」不清起始节点编号（同一条船螺栓位置固定）。

## 与 egui 版的差异

- **材质交系统**：窗口背景用 `MicaBackdrop`（DWM 系统背景），`gpui` 的 Windows 后端原生支持；
  不再做 egui 那套透明度换挡 / 自绘云母。
- 主题只保留三档：浅色 / 深色 / 跟随系统（跟随用窗口外观事件实时重绘）。
- 分力示意图用 GPUI canvas 自绘：十字轴、Fx / Fy 分量实线带箭头、合力矢量、投影虚线、角度弧。
- 快捷键：`Ctrl+Enter` 当前页执行转换（线型 / 螺栓力），`Ctrl+D` 复制结果（线型）/ 导出 CSV（螺栓力）。
- 主题与置顶状态写 `ship_fea_toolbox.ini`（exe 同级，只读目录回退到 `%APPDATA%\ShipFEAToolbox\settings.ini`），
  取修改时间最新的那份，只更新 `theme=` / `top=` 两行，旧版的 `mode=` / `scale=` 保留。
- 置顶按钮在页头版本徽标左侧，走 `EnumWindows` 找本进程可见窗口 + `SetWindowPos(HWND_TOPMOST)`。
- 暂未做：界面缩放滑块（跟随系统 DPI）。

## 平台

- **Windows 10 1903+ / Windows 11**，DX11 显卡（GPUI 官方要求，Win7 不支持）。
- 窗口按显示器可用区自适应：4K / 2K / 1080P 都能完整显示，最小 1024×640。
- 高 DPI 用 PerMonitorV2 清单，跟随系统缩放。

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

产物单文件、静态 CRT（不依赖 vcruntime），约 24 MB。
