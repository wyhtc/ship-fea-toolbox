# beta 待验证清单（test 分支）

本文件只记录 `test` 分支上**尚未在真机验证**的功能。合入 `main` 前请对照这里逐项确认；合入并验证后把对应条目删掉或标注「已验证」。

## v1.0.54 · DPI 变化自动适配（开关，默认关）

- 现象/需求：把窗口拖到另一块 DPI 不同的显示器、或在软件运行中改 Windows 缩放比例时，按新屏幕重算窗口尺寸与界面缩放，不用重启。
- 未验证项：
  1. 真机双显示器拖动（A 屏 100% → B 屏 150% / 200%）
  2. 运行中改 Windows 显示缩放（设置里改完点「保留更改」）
  3. 打开开关的瞬间按当前屏幕重算一次窗口，观感是否可接受（窗口尺寸会被重设，用户手动拉过的宽度回到计算值）
- 已做过的验证：Linux + Xvfb（1080P 100%、3840×2160 @200%）下渲染、ini 写入/读回、单测、Windows 包 PE 校验；**没有**在 Windows 真机双屏上跑过。
- 代码位置（合入 main 时按这几处检查）：
  - `src/main.rs`：`static DPI_FOLLOW`、`fn dpi_follow()`、`App.native_ppp` 字段、`App::update` 里 `else` 分支判断 `native_pixels_per_point` 变化、侧栏底部 `small_toggle` 那一行
  - `src/main.rs`：`load_saved_settings()` / `save_settings()` 里的 `dpi_follow=` 键
  - `src/main.rs`：`const SIDEBAR_BOTTOM_H = 268.0`（从 244 加上去的一行开关高度，合入时别被旧值覆盖）
- 启用方法：把 `test` 分支合入 `main`，改 `Cargo.toml` / `app.rc` 版本号，重新出包并打 tag。
- 排查用的日志行：`dpi: 运行中 DPI 变化 -> native=…`、`window: 显示器 …`（在 exe 同级的 `ship_fea_toolbox_run.log`）。
