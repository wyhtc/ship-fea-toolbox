# Windows 11 云母（Mica）背景

> 状态：v1.0.17 采用「关玻璃 + 扩边框」路线，等真机确认。

## 做法

Windows 11 的云母是 DWM 自己画的窗口背景，程序不能伪造，只能「把客户区让出来」。四步：

1. **关掉 winit 的透明玻璃**：`ViewportBuilder::with_transparent(true)` 在 Windows 上就是
   `DwmEnableBlurBehindWindow(空区域)`，它和 system backdrop 互斥，开着它云母不会绘制。
   所以窗口照旧用 `with_transparent(true)`（要让 glutin 的 framebuffer 带上 alpha 位），
   但在 `App` 创建后立刻 `DwmEnableBlurBehindWindow(DWM_BB_ENABLE, fEnable=FALSE)` 把它关掉。
2. **把边框扩展到整个客户区**：`DwmExtendFrameIntoClientArea(hwnd, MARGINS{-1,-1,-1,-1})`。
   云母画在窗口 frame 上，客户区默认不在 frame 里，不扩展的话云母只存在于标题栏，
   界面里的透明处会被当成不透明黑/白。
3. **设置系统背景类型**：
   - Win11 22H2+：`DWMWA_SYSTEMBACKDROP_TYPE(38) = DWMSBT_MAINWINDOW(2)`
   - Win11 21H2 回退：旧属性 `DWMWA_MICA_LEGACY(1029) = 1`
   - 另设 `DWMWA_WINDOW_CORNER_PREFERENCE(33) = DWMWCP_ROUND(2)` 保留圆角，
     `DWMWA_USE_IMMERSIVE_DARK_MODE(20)` 按当前主题设置。
   - 系统 build 用 `RtlGetVersion` 读，`< 22000` 一律不启用。
4. **客户区自己画的地方留出 alpha**：
   - 清屏色改为全透明（覆盖 `eframe::App::clear_color`）。
   - 卡片/面板/输入框底色在云母生效时改为半透明（alpha 206/180/112/222/198），
     未生效时仍是原来的不透明常量。

dwmapi 走手写 FFI（不引 `windows-sys`），因为主线用的是 rustc 1.77.2，要避开新版本依赖。
窗口句柄用 `EnumWindows` + `GetWindowThreadProcessId` 找本进程窗口：优先类名 `Window Class`
（winit 默认），跳过事件循环内部的 `Winit Thread Event Target`，都不匹配时取第一个本进程顶层窗口兜底。

## 行为与开关

- Win7 / Win8 / Win10：`RtlGetVersion` 的 build < 22000，直接不启用，`MICA=false`，
  所有填色回到不透明值。
- 系统「透明效果」关闭：不启用（读 `HKCU\...\Themes\Personalize\EnableTransparency`）。
- 想强制关掉云母看对照：设环境变量 `SHIPFEA_NO_MICA=1`。
- 换实现做对照：运行中按 **F10** 依次切换 6 档（状态栏会显示「背景模式 N · 半透明/不透明」），
  也可以启动前设 `SHIPFEA_MICA_MODE=N` 指定起始档：

  | 模式 | 做法 | 说明 |
  | --- | --- | --- |
  | 1 | 关玻璃 + 扩边框 + Mica | 默认，理论正解 |
  | 2 | 关玻璃 + 不扩边框 + Mica | 云母只会出现在标题栏 |
  | 3 | 玻璃全区域 + Mica | winit 原样玻璃 + 云母 |
  | 4 | 关玻璃 + 扩边框 + Acrylic | DWMSBT_TRANSIENTWINDOW |
  | 5 | 扩边框 + SetWindowCompositionAttribute 亚克力 | 不依赖 system backdrop，Win10 也能用 |
  | 6 | 全关 | 不透明对照 |

## 诊断日志怎么看

启动日志（`ship_fea_toolbox_run.log`）里几行是关键：

```
gl: 窗口帧缓冲 ALPHA_BITS=8（云母需要 > 0）  ← 为 0 时客户区没有 alpha，任何背景材质都透不出来
mica: 系统 build=22631，模式=1，透明效果=Some(1)
mica: 模式 1 应用完成，backdrop 读回 Some(2)，需透出=true
```

## 已知坑一：调用成功 ≠ 画出来了

`DwmSetWindowAttribute(38, 2)` 返回 S_OK、`DwmGetWindowAttribute` 读回还是 2，云母也可能
完全不绘制。读回值只证明「属性存着」，不证明「DWM 在画」。真正会画不出来的情况：

- 还开着 `DwmEnableBlurBehindWindow`（winit 的透明）→ 见上面第 1 步。
- 系统「透明效果」关掉 → 属性照样是 2，但 DWM 不画材质。
- 远程桌面会话、部分老显卡驱动。

症状都是「窗口没有材质、后面的内容清楚透出来或干脆一片白」，很容易误判成代码没生效。

## 已知坑二：透明效果开了又关

界面在关掉「透明效果」时还保持 `MICA=true`，客户区是透明的，但 DWM 不再画云母，
窗口就是一块没有底色的黑玻璃，而且「透明效果」再打开也回不来（DWM 已经把 backdrop 清了）。
现在每 60 帧读一次 `EnableTransparency`：关了就 `teardown()`（撤销扩展、背景类型设回
`DWMSBT_NONE`、退回不透明配色）；重新打开就再走一遍完整启用。

## 已知坑三：启用成功也会被冲掉

`DWMWA_SYSTEMBACKDROP_TYPE` 是窗口属性，不是持久状态。winit 真正 show 窗口、切换 DPI /
显示器、系统刷新主题时，这个属性会被冲回 `Default(0)`，而 `with_transparent` 的玻璃还在，
于是窗口变成「只有透明没有材质」。现在启用成功后的前 90 帧里再补设若干次
（`MICA_KEEP` 计数，前 8 帧每帧一次，之后每 10 帧一次），主题切换时也会重设。

## 已知边界

- 本仓库的 CI/开发环境是 Linux，只能验证「云母关闭时不掉样子」；真机效果需要在
  Win11 22H2 及以上机器上确认。
- 使用系统标题栏（未自绘），标题栏由 DWM 负责。
- `DwmExtendFrameIntoClientArea(-1)` 会让窗口不再有系统投影，圆角靠
  `DWMWA_WINDOW_CORNER_PREFERENCE` 维持。不想要这个副作用就用 `SHIPFEA_MICA_MODE=2`。
