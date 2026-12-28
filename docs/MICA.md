# Windows 11 云母（Mica）背景

> 状态：v1.0.24 起采用「玻璃合成 + 扩边框 + Mica」路线。此前 v1.0.17–v1.0.23 关掉玻璃合成的判断是错的。

## 根因（v1.0.32）：GL 上下文根本没申请 alpha 位

DWM 的逐像素合成要求窗口帧缓冲存在 alpha 通道。eframe 0.29 的 glow 后端在创建 WGL 上下文时
只设了 `with_transparency(true)`，**没有设 `with_alpha_size`**，glutin 于是按
`cColorBits = 24 / cAlphaBits = 0` 调 `ChoosePixelFormat`，拿到的 24 位 pixel format 没有
alpha，`glGetIntegerv(GL_ALPHA_BITS)` 返回 **0**。所有着色器写入的 alpha 被驱动直接丢弃，
客户区永远按不透明合成——backdrop 设成几档都只是画在窗口后面，用户看到的就是"浅色白底、
深色也只是一块深色底"。

修法：把 eframe 0.29.1 源码 vendor 到 `vendor/eframe`，在 `glow_integration.rs` 的
config template 上加 `.with_alpha_size(8)`，`Cargo.toml` 用
`[patch.crates-io] eframe = { path = "vendor/eframe" }` 指向它。Linux 侧实测该行由
`ALPHA_BITS=0` 变为 `ALPHA_BITS=8`。

## 做法

Windows 11 的云母是 DWM 自己画的窗口背景，程序不能伪造，只能「把客户区让出来」。四步：

1. **保持 winit 的透明玻璃开着**：`ViewportBuilder::with_transparent(true)` 在 Windows 上就是
   `DwmEnableBlurBehindWindow(hRgnBlur = NULL)`。它不是"加一层模糊"，而是 **DWM 逐像素 alpha
   合成的开关**——DWM 只有在窗口被标记成玻璃时才会读取客户区像素的 alpha。
   关掉它，客户区的 alpha 一律被丢弃、窗口按不透明合成，backdrop 设成 Mica 也只会画在窗口
   后面，永远看不见，表现就像"整窗被纯色盖住"。

   > 这条是 v1.0.24 纠正的。v1.0.17–v1.0.23 的 `reset()` 里调了 `DwmEnableBlurBehindWindow(FALSE)`，
   > 等于每帧把 alpha 合成关掉，所以那几个版本无论怎么设 backdrop 都不会有材质。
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

## 档位记忆（v1.0.33）

背景模式（1–4）和主题一样写进 `ship_fea_toolbox.ini` / `%APPDATA%\ShipFEAToolbox\settings.ini`：

```
theme=dark
mode=3
```

- 点主题按钮、按 F10 切档都会立刻整份重写这两行（整文件覆盖，所以两行必须一起写，只写一行会把另一个键抹掉）；
- 启动时 `restore_mode()` 把记住的档塞进 `MODE`，必须在首次 `try_apply()` 之前调用，否则会被初始化成 1；
- `SHIPFEA_MICA_MODE=1..4` 环境变量优先级最高，用来临时压过记忆值；
- 读的时候 theme 与 mode 各自按 mtime 取最新那份文件，旧版只有 `theme=` 一行也能正常读，mode 缺省为 1（不透明）；
- 记住的档若因系统条件（build < 22000、透明效果关闭）实际不生效，状态栏显示的是"实际生效值"，不是记住值。

## 行为与开关

- Win7 / Win8 / Win10：`RtlGetVersion` 的 build < 22000，直接不启用，`MICA=false`，
  所有填色回到不透明值。
- 系统「透明效果」关闭：不启用（读 `HKCU\...\Themes\Personalize\EnableTransparency`）。
- 想强制关掉云母看对照：设环境变量 `SHIPFEA_NO_MICA=1`。
- 切换背景材质：运行中按 **F10** 在 4 档之间循环（状态栏左下角显示「背景模式 N · 半透明/不透明」），
  也可以启动前设 `SHIPFEA_MICA_MODE=N` 指定起始档：

  | 模式 | 做法 | 说明 |
  | --- | --- | --- |
  | 1 | 全关（不玻璃合成、不扩边框、无 backdrop） | **默认**。不透明窗口，浅色主题下最适合阅读 |
  | 2 | 玻璃合成 + 扩边框 + Mica | Win11 云母，深色下浅淡透出壁纸色调 |
  | 3 | 玻璃合成 + 扩边框 + Acrylic | `DWMSBT_TRANSIENTWINDOW`，深色下效果明显 |
  | 4 | 玻璃合成 + 扩边框 + SetWindowCompositionAttribute 亚克力 | 不走 system backdrop，深色下同样有效 |

  早期用于验证 alpha 链路的两个对照档（不做玻璃合成的 Mica、只做玻璃合成不设 backdrop）
  在实测拿到结论后已移除：本机 blur-behind 调用成功、客户区 alpha 生效，Mica/Acrylic 能被 DWM 采纳。

## 诊断日志怎么看

启动日志（`ship_fea_toolbox_run.log`）里几行是关键：

```
gl: 窗口帧缓冲 ALPHA_BITS=8（云母需要 > 0）  ← 为 0 时客户区没有 alpha，任何背景材质都透不出来
mica: 系统 build=22631，模式=1，透明效果=Some(1)
mica: 模式1 extend=0 blur=0 backdrop=true    ← 三个 HRESULT / bool 都为成功值
gl: 窗口帧缓冲 ALPHA_BITS=8（云母需要 > 0）
```

## 已知坑一：调用成功 ≠ 画出来了

`DwmSetWindowAttribute(38, 2)` 返回 S_OK、`DwmGetWindowAttribute` 读回还是 2，云母也可能
完全不绘制。读回值只证明「属性存着」，不证明「DWM 在画」。真正会画不出来的情况：

- **关掉了** `DwmEnableBlurBehindWindow`（winit 的透明）→ DWM 不按 alpha 合成，见上面第 1 步。
- 系统「透明效果」关掉 → 属性照样是 2，但 DWM 不画材质。
- 客户区 GL 帧缓冲没有 alpha 位（`gl: 窗口帧缓冲 ALPHA_BITS=0`）——v1.0.32 之前的版本都踩在这条上，见上面的根因。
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
