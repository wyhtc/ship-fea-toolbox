# 主题（浅色 / 深色 / 跟随系统）

v1.0.11 起侧栏左下角有主题切换：**浅色 · 深色 · 跟随系统**（默认跟随系统，选过就记住）。v1.0.12 起开关挪到侧栏最底部，两行提示文字在它上方；v1.0.13 把底部留白加到 24 px，避免贴着状态栏分割线。

## 实现方式

- 整个界面的配色收在一张调色板表里（`Palette`，浅色 `LIGHT_PAL` / 深色 `DARK_PAL`）。绘制代码只写 `pal().accent` 这类取值，不写分支，所以两套主题共用同一套布局与绘制逻辑，不会出现两版界面走样。
- 模式存在 `THEME_MODE`（原子变量），每帧按「模式 + 系统主题」算出 `dark()`；检测到切换时重设 egui 样式（`Visuals::dark()/light()` 底子 + 自定义 widgets 色）并重绘。
- 「跟随系统」读的是 egui 的 `ctx.system_theme()`：Windows 上系统切换浅/深色时，程序跟着变，不用重启。
- 深色下同时把云母切成深色：`DwmSetWindowAttribute(DWMWA_USE_IMMERSIVE_DARK_MODE, 1)`，否则 Win11 标题栏仍是浅色、与客户区割裂。Win7/10 无云母时这一步同样安全（属性设置失败被忽略）。

## 深色配色

| 用途 | 浅色 | 深色 |
| --- | --- | --- |
| 主内容底 `bg` | `#F2F4F8` | `#14171C` |
| 卡片 `card` | `#FFFFFF` | `#1B1F26` |
| 侧栏/状态栏/弹窗 `pane` | `#FFFFFF` | `#101216` |
| 输入框 `field_bg` | `#F2F5FA` | `#232830` |
| 只读域 `readonly_bg` | `#EFF3F9` | `#1F242B` |
| 正文 `text` | `#1B2130` | `#E7EAF0` |
| 次要 `muted` | `#78829A` | `#A0A8B4` |
| 更弱 `faint` | `#A3ABBB` | `#6F7783` |
| 描边 `border` | `#E2E7F0` | `#2A3039` |
| 强调 `accent` | `#2F6BFF` | `#4C8DFF` |
| 选中底 `accent_light` | `#EAF0FF` | `#23324A` |
| 通过/水平 `green` | `#0FA968` | `#34C48A` |
| 垂直/次要线 `teal` | `#0E9B8A` | `#2AB3A3` |

深色不是把浅色反相：卡片比背景亮一档、侧栏比背景暗一档，靠明度分层次；强调色提亮以保证深底上的对比度。

## 偏好优先级与记忆

启动时按这个顺序决定用哪档：**`SHIPFEA_THEME` 环境变量 > 上次点选记住的值 > 跟随系统**。

点一下开关就会记住，下次启动直接生效。记忆写在两个可能的位置，按顺序取第一个能写的：

1. exe 同级的 `ship_fea_toolbox.ini`（便携用法；内容只有一行 `theme=dark`）
2. `%APPDATA%\ShipFEAToolbox\settings.ini`（exe 放在 Program Files 等只读目录时自动落这里）
   - 非 Windows 退到 `$XDG_CONFIG_HOME` 或 `~/.config/ship-fea-toolbox/settings.ini`

不写注册表、不建用户数据目录之外的东西；写入失败只记日志，不影响使用。

```bat
set SHIPFEA_THEME=dark      :: light / dark / system，临时覆盖记忆
```

## 已知边界

- 切换主题只改程序自己的绘制，标题栏颜色由系统的深色属性决定（Win11 生效，Win7 无此属性，标题栏保持经典样式）。
- 深色 + 云母时，半透明层用深色底加 alpha，壁纸透出会更暗；若觉得太闷，设 `SHIPFEA_NO_MICA=1` 走纯深色。
- 没有做主题持久化：不写注册表、不写配置文件，符合「单文件、无残留」的定位。
