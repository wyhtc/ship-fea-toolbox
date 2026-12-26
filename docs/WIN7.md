# Windows 7 兼容版说明（test 分支）

## 为什么原来的 exe 在 Win7 上打不开

v1.0.5（main 分支，rustc 1.101 + MSVC）的导入表里有 Win7 根本不存在的 DLL：

- `api-ms-win-core-synch-l1-2-0.dll`（`WaitOnAddress` / `WakeByAddressAll`，Win8 起）
- `bcryptprimitives.dll`（`ProcessPrng`，Win10 起）

Windows 加载器在进程启动前解析导入表，只要有一个 DLL 找不到就直接报“不是有效的 Win32 应用程序”或双击毫无反应，代码一行都不会执行。这与程序本身逻辑无关，纯粹是 Rust ≥ 1.78 的 std 把 Windows 最低版本提到了 Win10。

## 兼容版的构建链

- 工具链：**rustc 1.77.2**（最后一个官方支持 Windows 7 的稳定版）
- 目标：`x86_64-pc-windows-msvc`，`RUSTFLAGS="-C target-feature=+crt-static"`（静态 CRT，Win7 不需要装 VC 运行库）
- 界面库仍是 eframe/egui 0.29.1，不需要改 UI 代码

依赖版本需要回退到 1.77 能编译的档位（新版本用了 edition2024 / const fn 可变引用等特性）：

- `Cargo.toml` 增加 `rust-version = "1.77"`
- `.cargo/config.toml` 里 `[resolver] incompatible-rust-versions = "fallback"`，让解析器优先选声明了低 MSRV 的版本
- 手工钉住的几个包：`ab_glyph 0.2.29`、`owned_ttf_parser 0.25.0`、`ttf-parser 0.25.0`、`clipboard-win 5.4.1`

## 构建命令

```bash
export PATH=/tmp/mroot/usr/bin:$PATH          # build.rs 要用 windres
CARGO_TARGET_DIR=/tmp/tgt177 \
RUSTFLAGS="-C target-feature=+crt-static" \
cargo +1.77.2 xwin build --release --locked --target x86_64-pc-windows-msvc
```

## 兼容性核对结果

- 导入 DLL 仅 13 个，全部存在于 Win7 SP1：`KERNEL32 / USER32 / GDI32 / ADVAPI32 / ntdll / ole32 / shell32 / shlwapi / dwmapi / imm32 / uxtheme / OPENGL32 / bcrypt`
- 逐个核对导入函数，无 Win8+ 专属 API（`WaitOnAddress`、`ProcessPrng`、`SetThreadDescription`、`GetDpiForWindow`、`GetSystemTimePreciseAsFileTime` 等均不再出现）
- PE 头 `MajorSubsystemVersion = 6.0`，Win7 可加载
- 带 `.reloc` 段与 `DYNAMIC_BASE`，ASLR 正常

## 仍存在的风险

1. **OpenGL 要求**：界面走 glow(OpenGL) 后端，需要显卡驱动提供 OpenGL 3.3 及以上。Win7 装了正常显卡驱动的机器一般没问题；如果是“标准 VGA 图形适配器”（没装驱动），会只有 OpenGL 1.1，程序起不来。这种情况要么装显卡驱动，要么另做软件渲染（ANGLE/llvmpipe）版本。
2. 未在真机 Win7 上实测过，需要现场验证；如果仍打不开，请提供：双击后的现象（无反应/报错文本/闪退）、`事件查看器 → Windows 日志 → 应用程序` 里对应的错误条目。
