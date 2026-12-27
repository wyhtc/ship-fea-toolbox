# Windows 11 云母（Mica）背景

> 状态：**实验分支（test）**，仅验证外观，未发 Release。主线（main）保持 1.0.6 的不透明外观。

## 做法

Windows 11 的云母是 DWM 自己画的窗口背景，程序只能"把客户区让出来"，不能自己伪造。三步：

1. 窗口透明：`ViewportBuilder::with_transparent(true)`。winit 在 Windows 上实现为
   `DwmEnableBlurBehindWindow`（空区域），客户区因此可以被 DWM 的背景透出。
2. 设置系统背景类型：
   - Win11 22H2+：`DWMWA_SYSTEMBACKDROP_TYPE(38) = DWMSBT_MAINWINDOW(2)`
   - Win11 21H2 回退：旧属性 `DWMWA_MICA_LEGACY(1029) = 1`
   - 另设 `DWMWA_WINDOW_CORNER_PREFERENCE(33) = DWMWCP_ROUND(2)` 圆角，
     `DWMWA_USE_IMMERSIVE_DARK_MODE(20) = 0` 强制浅色（否则深色壁纸下云母变暗，深色文字发糊）。
3. 客户区自己画的地方留出 alpha：
   - 清屏色改为全透明（覆盖 `eframe::App::clear_color`），否则 eframe 默认的
     `(12,12,12,180)` 深灰半透明会把云母压成灰底。
   - 卡片/面板/输入框底色在云母生效时改为半透明（alpha 206/180/112/222/198），
     未生效时仍是原来的不透明常量，1.0.6 的外观一点不变。

dwmapi 走手写 FFI（不引 `windows-sys`），因为主线用的是 rustc 1.77.2，要避开新版本依赖。
窗口句柄用 `EnumWindows` + `GetWindowThreadProcessId` 找本进程窗口：优先类名 `Window Class`
（winit 默认），跳过事件循环内部的 `Winit Thread Event Target`，都不匹配时取第一个本进程顶层窗口兜底。

## 行为与开关

- Win7 / Win8 / Win10 / 关闭了 DWM 的 Windows：`DwmSetWindowAttribute` 返回失败，
  `MICA=false`，所有填色回到不透明值，界面与 1.0.6 完全一致。
- 想强制关掉云母看对照：设环境变量 `SHIPFEA_NO_MICA=1`。

## 已知边界

- 本仓库的 CI/开发环境是 Linux，只能验证"云母关闭时不掉样子"；真机 Win11 上的透出效果、
  各层 alpha 的观感需要在实际 Win11（22H2 及以上）机器上确认。
- 使用系统标题栏（未自绘），标题栏的云母由 DWM 负责，与客户区同一背景。
- 部分老显卡驱动 / 远程桌面会话下 DWM 不提供 Mica，此时自动退回不透明外观。
- 显示器色彩配置、系统"透明效果"总开关（设置 → 个性化 → 颜色）关闭时，云母不会出现。

## 已知坑：启用成功也会被冲掉

`DWMWA_SYSTEMBACKDROP_TYPE` 是窗口属性，不是持久状态。实测 winit 真正 show 窗口、
切换 DPI / 显示器、系统刷新主题时，这个属性会被冲回 `Default(0)`，而
`with_transparent(true)` 叠加的 `DwmEnableBlurBehindWindow` 还在，于是窗口变成
「透明玻璃」：后面的窗口内容直接透出来，看起来跟云母没了差不多，细线也会因为背景
杂乱而显得粗细不一。

现在的做法是「钉住」：启用成功后的前 90 帧里再补设若干次
（`MICA_KEEP` 计数，前 8 帧每帧一次，之后每 10 帧一次），覆盖 winit 显示窗口那段时序；
主题切换、深浅模式变化时也会重设。诊断日志里能看到 `mica: 第 N 次重试成功，已启用`。
