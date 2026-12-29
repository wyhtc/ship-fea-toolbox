# 船舶有限元工具箱 v1.0.41

把日常做锚系泊 / 舵系 / 基座结构校核时零散用到的几个小工具合并成了一个 Windows 程序，Rust + egui 原生实现，单文件、不联网、不写注册表。

## 下载

预编译 Windows 单文件：[Releases](https://github.com/wyhtc/ship-fea-toolbox/releases) → `ship-fea-toolbox-v1.0.41-windows-x64.exe`（文件名带版本号，便于区分在用版本）。

支持 Windows 7 SP1 / 8.1 / 10 / 11（x64）。Win7 兼容构建用 rustc 1.77.2 + 静态 CRT，导入表只依赖 Win7 自带 DLL，细节见 [docs/WIN7.md](docs/WIN7.md)。

窗口置顶：页头右上角的「置顶」按钮或 `Ctrl+T`，开了会一直显示在其他窗口之上，状态会记住（`top=1` 写进 ini）。

界面支持浅色 / 深色 / 跟随系统三档主题（v1.0.11 起，侧栏左下角切换、点过会记住，详见 [docs/THEME.md](docs/THEME.md)）；在 Windows 11 上会启用云母（Mica）半透明背景，Win7 / 10 自动退回不透明样式，详见 [docs/MICA.md](docs/MICA.md)；字体与字号说明见 [docs/FONT.md](docs/FONT.md)。


## 包含的五个模块

| 模块 | 功能 | 快捷键 |
| --- | --- | --- |
| 线型坐标提取 | PATRAN 水线面 / 横剖面 / 纵剖面坐标批量换算 | Ctrl+1 |
| 球扁钢等效 | 球扁钢按 CSR / BV 规则等效为角钢，t1 / t2 可按三种方式扣腐蚀 | Ctrl+2 |
| 锚泊板厚计算 | 按锚泊腐蚀余量折算净板厚，附常用板厚速查 | Ctrl+3 |
| 分力计算器 | 合力按角度分解为水平、垂直分力，附矢量示意图 | Ctrl+4 |
| 螺栓有效面积 | 常用粗牙螺纹的有效直径 de 与螺纹处有效面积 Ae 对照表 | Ctrl+5 |

## 计算规则

**板厚**（原始板厚 t，mm）

- `t ≤ 10`：腐蚀余量 `t_c = 1.5`
- `t > 10`：`t_c = 0.1 t + 0.5`，且不超过 `3.2`
- 净板厚 `t_net = t − t_c`；`t ≤ 0` 视为无效输入

**分力**（角度逆时针为正，0° 水平向右，垂直向上为正）

- 水平向右分力 `Fx = F · cosθ`
- 垂直向上分力 `Fy = F · sinθ`
- 页内会做 `√(Fx² + Fy²) = F` 的闭环校核

**球扁钢 → 等效角钢**（h'w 为球扁钢高度，t'w 为腹板厚度）

```
hw = h'w − h'w / 9.2 + 2
tf = h'w / 9.2 − 2
tw = t'w
bf = α × (t'w + h'w / 6.7 − 2)
α  = 1.1 + ((120 − h'w) / 3000)²   (h'w ≤ 120)
α  = 1.0                          (h'w > 120)
H  = hw + tf
```

校验：HP200×10 → bf 37.85、tf 19.74、tw 10.00、H 200.00、hw 180.26。

等效后的翼板厚度 tf（t1）与腹板厚度 tw（t2）还要按工况扣腐蚀增量，三种方式互斥、只能选其一：

- 无腐蚀扣除（默认）：t1 / t2 取等效值本身
- 锚泊腐蚀板厚扣除：同板厚计算规则，`t ≤ 10 → 1.5`；`t > 10 → 0.1t + 0.5`（≤ 3.2）
- 系泊腐蚀板厚扣除：直接扣 `2 mm`

例：HP200×10 选锚泊 → t1 19.74 → 17.27、t2 10.00 → 8.50；选系泊 → 17.74 / 8.00。bf、H、hw 仍为规范等效几何值。

> 该组公式按公开规范整理，输出变量与常见球扁钢换算表一致（bf/W、tf/t1、tw/t2、H/hw+tf）。若手上有旧程序的对照样例，可直接用页面对拍。

**线型坐标**

- 水线面：把水线点换算到目标 Z 平面，X / Y 可加偏移
- 横剖面：固定 X，点序反转，Y 一律输出绝对值（半宽统一为正向，便于先建左舷再镜像）
- 纵剖面：固定 Y，X / Z 平移

三页的输入变量分别是：水线面 `X= / Y=`、横剖面 `Y= / Z=`、纵剖面 `X= / Z=`。

解析时只认同一行里同时带这组变量的行，表头、节点号、说明文字自动忽略。

**螺栓有效面积**

- 只做对照查阅，无输入输出：列出 M10–M100 共 28 档常用粗牙螺纹的螺距 p、有效直径 de、螺纹处有效面积 Ae
- 关系式 `Ae ≈ π/4 × de²`，表中数值取自常用规格表，可直接用于螺栓截面校核

## 界面与操作

- 左侧图标导航切换模块，右上角显示版本，底部状态栏显示计算状态与作者信息
- Ctrl+1…5 切模块；坐标页 Ctrl+Enter 转换、Ctrl+D 复制结果
- 坐标页的原始文本、结果文本都是固定高度区域，内容多了在框内滚动，按钮与结果区不会被顶走
- 所有计算本地完成，输入即算（分力 / 板厚 / 球扁钢），坐标页点「开始转换」或 Ctrl+Enter
- 图标全部为程序内矢量自绘，不依赖外部素材；按钮为固定尺寸自绘控件，不受系统字体度量影响

## 字体

界面默认用内嵌的**思源黑体 CN Medium 子集**（约 152 KB，只含界面用字），保证各版本 Windows 观感一致；缺字自动用系统字体补：

- 顺序：`SHIPFEA_FONT` 指定字体 → 内嵌子集 → 系统字体（微软雅黑 / 等线 / 黑体 / 宋体）→ egui 自带字体
- 换字体：`SHIPFEA_FONT=D:\Windows\Fonts\Deng.ttf`，`.ttc` 用 `路径#face索引`
- 界面默认按 1.15 倍排（正文视觉约 16 px），窗口默认 1270×1050，屏幕装不下时（1080P 可用高度约 1008 逻辑点）首帧按显示器可用区域自动收窄；最小可缩尺寸 900×600，可自由拖小
- 缩放可调：`SHIPFEA_ZOOM=1.25`（更大）/ `1.0`（回到原比例）
- 加载前用 ab_glyph 解析校验，坏字体自动跳过，不会启动崩溃

详见 `docs/FONT.md`（含 ClearType 为何不可用的说明与字体授权）。

## 文件

```
船舶有限元工具箱_v1.0.41.exe   直接双击运行，无需安装、无运行库依赖
src/main.rs                   界面与绘制
src/logic.rs                  五个模块的纯计算逻辑 + 单元测试
assets/                       字体子集、应用图标
docs/screenshots/             界面截图（浅色 / 深色 / 字体对比）
build.rs, app.rc              Windows 资源（图标、版本信息）
```

## 构建

```
cargo test --lib                     # 逻辑单元测试
cargo build --release                # 本机

# Windows 单文件 exe：MSVC 目标 + 静态 CRT，需 rustc 1.77.2（Win7 兼容下限）
rustup toolchain install 1.77.2 --target x86_64-pc-windows-msvc
cargo install cargo-xwin --locked
RUSTFLAGS="-C target-feature=+crt-static" \
  cargo +1.77.2 xwin build --release --locked --target x86_64-pc-windows-msvc
```

Windows 构建时 `build.rs` 用 `windres`（msvc 目标加 `--target pe-x86-64`）编译 `app.rc`，把图标与版本信息写进 exe，所以交叉编译环境需要把 mingw 的 `bin` 目录放进 PATH。

> 构建工具链注意：`x86_64-pc-windows-gnu`（mingw）产出的 exe 在本机（Win11 + 加密客户端环境）双击无反应；改用 MSVC 目标 + `+crt-static` 后正常。对比两个产物的差别：gnu 版没有 `.reloc` 段但带 `DYNAMIC_BASE / HIGH_ENTROPY_VA`，且依赖 `msvcrt.dll`；msvc 静态版带 `.reloc`、不依赖任何 CRT DLL，导入表只剩系统 DLL。

> 字体说明：界面字体是思源黑体 CN Medium 的子集（约 152 KB，内嵌进 exe）。改动界面文案后如果出现方框（缺字），需要用 `src/main.rs`、`src/logic.rs`、`app.rc`、本文件的全部字符重新生成子集，注意保留全角空格与全角标点。

## 许可

- **代码**：MIT，全文见 [`LICENSE`](LICENSE)
- **内嵌字体**：SIL Open Font License 1.1。界面字体是思源黑体（Source Han Sans CN Medium 2.005）的子集，按 OFL 第 3 条已重命名为 `ShipFEA Sans`（不再使用保留名 `Source`），仍未改动字形，仅做子集裁剪；许可全文与修改说明见 [`assets/OFL.txt`](assets/OFL.txt)
- 字体允许随本软件一起分发与修改，但不允许将字体文件单独出售；本仓库只在 exe 内嵌子集中使用
