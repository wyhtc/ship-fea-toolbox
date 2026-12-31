//! 船舶有限元工具箱（Rust + egui 版）
//!
//! 把四个常用的船体结构小工具合并到一个窗口里：
//! 分力计算器、有限元锚泊计算板厚、球扁钢等效角钢、PATRAN 线型坐标提取。
//! 界面沿用同系列工具的扁平卡片风格：左侧图标导航、白卡片分区、结果只读区、状态栏反馈。

#![cfg_attr(
    all(not(debug_assertions), not(feature = "console")),
    windows_subsystem = "windows"
)]

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, FontFamily, FontId, Layout, Margin, Pos2, Rect,
    Response, RichText, Rounding, Sense, Shape, Stroke, TextStyle, Vec2,
};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use toolbox_core as logic;

// ==================== 主题色 ====================
/// 主题模式：浅色 / 深色 / 跟随系统
#[derive(Clone, Copy, PartialEq, Eq)]
enum ThemeMode {
    Light,
    Dark,
    System,
}

static THEME_MODE: AtomicU8 = AtomicU8::new(2); // 0 浅 1 深 2 跟随系统
static DARK_UI: AtomicBool = AtomicBool::new(false);

#[inline]
fn theme_mode() -> ThemeMode {
    match THEME_MODE.load(Ordering::Relaxed) {
        0 => ThemeMode::Light,
        1 => ThemeMode::Dark,
        _ => ThemeMode::System,
    }
}

#[inline]
fn set_theme_mode(mode: ThemeMode) {
    THEME_MODE.store(
        match mode {
            ThemeMode::Light => 0,
            ThemeMode::Dark => 1,
            ThemeMode::System => 2,
        },
        Ordering::Relaxed,
    );
}

/// 当前是否按深色排色（每帧在 update 开头按模式与系统主题刷新）
#[inline]
fn dark() -> bool {
    DARK_UI.load(Ordering::Relaxed)
}

/// 一套界面配色。浅色 / 深色只换这张表，绘制代码不用分支。
struct Palette {
    bg: Color32,
    card: Color32,
    /// 侧栏 / 状态栏 / 弹窗底色（深色下比卡片更沉一档）
    pane: Color32,
    border: Color32,
    /// 侧栏与状态栏的分界线（比 border 更淡、半透明，叠在云母上不突兀）
    divider: Color32,
    /// 矢量示意图区的底色（不透明、比卡片深一档，靠色差勾出区域，不指望 1px 描边）
    diagram_bg: Color32,
    /// 矢量示意图里的十字轴线（浅色下要比 border 深，否则在白底上看不见）
    diagram_axis: Color32,
    field_bg: Color32,
    readonly_bg: Color32,
    field_border: Color32,
    field_border_hover: Color32,
    text: Color32,
    muted: Color32,
    faint: Color32,
    scroll_handle: Color32,
    scroll_handle_hover: Color32,
    accent: Color32,
    accent_dark: Color32,
    accent_light: Color32,
    hover: Color32,
    green: Color32,
    teal: Color32,
    /// 界面缩放滑块的轨道、刻度点、手柄填充与手柄描边
    slider_track: Color32,
    slider_tick: Color32,
    slider_knob: Color32,
    slider_knob_stroke: Color32,
    /// 弹窗遮罩
    scrim: Color32,
}

const LIGHT_PAL: Palette = Palette {
    bg: Color32::from_rgb(0xF2, 0xF4, 0xF8),
    card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    pane: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    border: Color32::from_rgb(0xE2, 0xE7, 0xF0),
    divider: Color32::from_rgba_premultiplied(0xAC, 0xB2, 0xBC, 0xD0),
    diagram_bg: Color32::from_rgb(0xF0, 0xF4, 0xFA),
    diagram_axis: Color32::from_rgb(0xB9, 0xC6, 0xDB),
    field_bg: Color32::from_rgb(0xF2, 0xF5, 0xFA),
    readonly_bg: Color32::from_rgb(0xEF, 0xF3, 0xF9),
    field_border: Color32::from_rgb(0xC2, 0xCE, 0xE2),
    field_border_hover: Color32::from_rgb(0x8F, 0xA3, 0xC6),
    text: Color32::from_rgb(0x1B, 0x21, 0x30),
    muted: Color32::from_rgb(0x78, 0x82, 0x9A),
    faint: Color32::from_rgb(0xA3, 0xAB, 0xBB),
    scroll_handle: Color32::from_rgb(0xC2, 0xCE, 0xE2),
    scroll_handle_hover: Color32::from_rgb(0x8F, 0xA3, 0xC6),
    accent: Color32::from_rgb(0x2F, 0x6B, 0xFF),
    accent_dark: Color32::from_rgb(0x1E, 0x53, 0xDA),
    accent_light: Color32::from_rgb(0xEA, 0xF0, 0xFF),
    hover: Color32::from_rgb(0xE9, 0xEE, 0xF8),
    green: Color32::from_rgb(0x0F, 0xA9, 0x68),
    teal: Color32::from_rgb(0x0E, 0x9B, 0x8A),
    slider_track: Color32::from_rgb(0xEB, 0xED, 0xF1),
    slider_tick: Color32::from_rgb(0xD3, 0xD7, 0xDE),
    slider_knob: Color32::WHITE,
    slider_knob_stroke: Color32::from_rgb(0xDD, 0xE2, 0xEB),
    scrim: Color32::from_rgba_premultiplied(0, 0, 0, 40),
};

const DARK_PAL: Palette = Palette {
    bg: Color32::from_rgb(0x14, 0x17, 0x1C),
    card: Color32::from_rgb(0x1B, 0x1F, 0x26),
    pane: Color32::from_rgb(0x10, 0x12, 0x16),
    border: Color32::from_rgb(0x2A, 0x30, 0x39),
    divider: Color32::from_rgba_premultiplied(0x2D, 0x33, 0x3D, 0xC0),
    diagram_bg: Color32::from_rgb(0x26, 0x2C, 0x36),
    diagram_axis: Color32::from_rgb(0x3E, 0x48, 0x56),
    field_bg: Color32::from_rgb(0x23, 0x28, 0x30),
    readonly_bg: Color32::from_rgb(0x1F, 0x24, 0x2B),
    field_border: Color32::from_rgb(0x3A, 0x42, 0x4D),
    field_border_hover: Color32::from_rgb(0x55, 0x60, 0x6E),
    text: Color32::from_rgb(0xE7, 0xEA, 0xF0),
    muted: Color32::from_rgb(0xA0, 0xA8, 0xB4),
    faint: Color32::from_rgb(0x6F, 0x77, 0x83),
    scroll_handle: Color32::from_rgb(0x3A, 0x42, 0x4D),
    scroll_handle_hover: Color32::from_rgb(0x55, 0x60, 0x6E),
    accent: Color32::from_rgb(0x4C, 0x8D, 0xFF),
    accent_dark: Color32::from_rgb(0x3B, 0x78, 0xE0),
    accent_light: Color32::from_rgb(0x23, 0x32, 0x4A),
    hover: Color32::from_rgb(0x24, 0x2A, 0x32),
    green: Color32::from_rgb(0x34, 0xC4, 0x8A),
    teal: Color32::from_rgb(0x2A, 0xB3, 0xA3),
    slider_track: Color32::from_rgb(0x35, 0x3A, 0x42),
    slider_tick: Color32::from_rgb(0x4E, 0x55, 0x5F),
    slider_knob: Color32::WHITE,
    slider_knob_stroke: Color32::from_rgb(0x59, 0x62, 0x6F),
    scrim: Color32::from_rgba_premultiplied(0, 0, 0, 130),
};

/// 按模式 + 系统主题解析当前是否深色
fn resolve_dark(ctx: &egui::Context) -> bool {
    match theme_mode() {
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
        // 跟随系统：优先直接读系统设置（winit 的 ThemeChanged 在有些窗口上不派发，
        // 只靠 ctx.system_theme() 会变成"要重启软件才变色"）
        ThemeMode::System => mica_backdrop::system_dark()
            .or_else(|| ctx.system_theme().map(|t| t == egui::Theme::Dark))
            .unwrap_or(false),
    }
}

/// 把 egui 的 theme 钉到我们算好的深浅上（不用 FollowSystem，避免它自己换 style）
fn apply_theme_pref(ctx: &egui::Context, d: bool) {
    let want = if d {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    };
    ctx.set_theme(want);
}

/// 切换模式：同步 egui 的 theme preference，并让云母切浅/深
fn apply_theme_mode(ctx: &egui::Context, mode: ThemeMode) {
    set_theme_mode(mode);
    let d = resolve_dark(ctx);
    // 不用 ThemePreference::System：egui 自己跟随系统时会在系统事件里切 theme、
    // 换成另一套 style，界面配色就乱了（要手动切一次深浅才恢复）。跟随系统由我们读注册表来做。
    apply_theme_pref(ctx, d);
    DARK_UI.store(d, Ordering::Relaxed);
    mica_backdrop::set_dark(d);
    install_style(ctx);
    ctx.request_repaint();
}

/// 主题记忆文件候选：先 exe 同级（便携），再用户配置目录（exe 在只读目录时）
fn settings_paths() -> Vec<std::path::PathBuf> {
    let mut v = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            v.push(dir.join("ship_fea_toolbox.ini"));
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        v.push(
            std::path::PathBuf::from(appdata)
                .join("ShipFEAToolbox")
                .join("settings.ini"),
        );
    } else if let Some(home) = std::env::var_os("HOME") {
        v.push(
            std::path::PathBuf::from(home)
                .join(".config")
                .join("ship-fea-toolbox")
                .join("settings.ini"),
        );
    }
    v
}

fn theme_key(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::Light => "light",
        ThemeMode::Dark => "dark",
        ThemeMode::System => "system",
    }
}

fn parse_theme(v: &str) -> Option<ThemeMode> {
    match v.trim().to_ascii_lowercase().as_str() {
        "light" => Some(ThemeMode::Light),
        "dark" => Some(ThemeMode::Dark),
        "system" => Some(ThemeMode::System),
        _ => None,
    }
}

/// 读上次记住的设置（主题 + 背景模式）。
/// exe 目录和用户配置目录都可能存在 ini（用户换目录放新版 exe 时旧文件会留在原处），
/// 所以不按顺序取第一个命中，而是取修改时间最新的那个，避免被旧文件压住；
/// theme 与 mode 各自独立取最新，旧版 ini 只有 theme= 一行也能正常读。
fn load_saved_settings() -> (
    Option<ThemeMode>,
    Option<u32>,
    Option<bool>,
    Option<u32>,
    Option<bool>,
) {
    let mut best_theme: Option<(std::time::SystemTime, ThemeMode, std::path::PathBuf)> = None;
    let mut best_mode: Option<(std::time::SystemTime, u32, std::path::PathBuf)> = None;
    let mut best_top: Option<(std::time::SystemTime, bool, std::path::PathBuf)> = None;
    let mut best_scale: Option<(std::time::SystemTime, u32, std::path::PathBuf)> = None;
    let mut best_follow: Option<(std::time::SystemTime, bool, std::path::PathBuf)> = None;
    for p in settings_paths() {
        let Ok(text) = std::fs::read_to_string(&p) else {
            continue;
        };
        let mtime = p
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        for line in text.lines() {
            let line = line.trim();
            if let Some(v) = line.strip_prefix("theme=") {
                if let Some(m) = parse_theme(v) {
                    if best_theme.as_ref().map_or(true, |(t, _, _)| mtime > *t) {
                        best_theme = Some((mtime, m, p.clone()));
                    }
                }
            } else if let Some(v) = line.strip_prefix("mode=") {
                if let Some(m) = parse_mode(v) {
                    if best_mode.as_ref().map_or(true, |(t, _, _)| mtime > *t) {
                        best_mode = Some((mtime, m, p.clone()));
                    }
                }
            } else if let Some(v) = line.strip_prefix("scale=") {
                if let Ok(pct) = v.trim().parse::<u32>() {
                    let pct = pct.clamp(SCALE_MIN_PCT, SCALE_MAX_PCT);
                    if best_scale.as_ref().map_or(true, |(t, _, _)| mtime > *t) {
                        best_scale = Some((mtime, pct, p.clone()));
                    }
                }
            } else if let Some(v) = line.strip_prefix("top=") {
                let t = v.trim();
                let on = t == "1" || t.eq_ignore_ascii_case("true");
                let off = t == "0" || t.eq_ignore_ascii_case("false");
                if on || off {
                    if best_top.as_ref().map_or(true, |(t, _, _)| mtime > *t) {
                        best_top = Some((mtime, on, p.clone()));
                    }
                }
            } else if let Some(v) = line.strip_prefix("dpi_follow=") {
                let t = v.trim();
                let on = t == "1" || t.eq_ignore_ascii_case("true");
                let off = t == "0" || t.eq_ignore_ascii_case("false");
                if on || off {
                    if best_follow.as_ref().map_or(true, |(t, _, _)| mtime > *t) {
                        best_follow = Some((mtime, on, p.clone()));
                    }
                }
            }
        }
    }
    let theme = best_theme.map(|(_, m, p)| {
        diag(&format!("settings: 记住的主题 {} <- {}", theme_key(m), p.display()));
        m
    });
    let mode = best_mode.map(|(_, m, p)| {
        diag(&format!("settings: 记住的背景模式 {m} <- {}", p.display()));
        m
    });
    let top = best_top.map(|(_, t, p)| {
        diag(&format!("settings: 记住的置顶 {} <- {}", if t { "开" } else { "关" }, p.display()));
        t
    });
    let scale = best_scale.map(|(_, v, p)| {
        diag(&format!("settings: 记住的界面缩放 {v}% <- {}", p.display()));
        v
    });
    let follow = best_follow.map(|(_, v, p)| {
        diag(&format!(
            "settings: 记住的 DPI 跟随 {} <- {}",
            if v { "开" } else { "关" },
            p.display()
        ));
        v
    });
    (theme, mode, top, scale, follow)
}

/// 背景模式只接受 1..=MODE_COUNT，越界当没写过
fn parse_mode(v: &str) -> Option<u32> {
    let m: u32 = v.trim().parse().ok()?;
    if (1..=mica_backdrop::MODE_COUNT).contains(&m) {
        Some(m)
    } else {
        None
    }
}

/// 记住主题 + 背景模式：每个候选位置都写一份，失败静默（只记日志，不影响使用）。
/// 写多份是为了下一次从别的目录启动（换目录放新版 exe）也能读回来。
/// 注意是整文件覆盖，所以几个键必须一起写，不能只写一行，
/// 否则点一次主题按钮就会把别的键抹掉（反之亦然）。
fn save_settings() {
    let theme = theme_mode();
    let mode = mica_backdrop::current_mode();
    let top = if topmost() { 1 } else { 0 };
    let scale = ui_scale_pct();
    let follow = if dpi_follow() { 1 } else { 0 };
    let text = format!(
        "theme={}\nmode={}\ntop={}\nscale={}\ndpi_follow={}\n",
        theme_key(theme),
        mode,
        top,
        scale,
        follow
    );
    let mut written = false;
    for p in settings_paths() {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if std::fs::write(&p, &text).is_ok() {
            diag(&format!(
                "settings: 已记住 theme={} mode={} top={} scale={} dpi_follow={} -> {}",
                theme_key(theme),
                mode,
                top,
                scale,
                follow,
                p.display()
            ));
            written = true;
        }
    }
    if !written {
        diag("settings: 记忆写入失败（目录不可写）");
    }
}

#[inline]
fn topmost() -> bool {
    TOPMOST.load(Ordering::Relaxed)
}

/// 设置窗口置顶并落盘。命令只在切换时发一次：每帧发会导致窗口不停重设 Z 序，
/// 看着像闪烁，也会一直抢焦点层。
fn set_topmost(ctx: &egui::Context, on: bool) {
    TOPMOST.store(on, Ordering::Relaxed);
    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if on {
        egui::WindowLevel::AlwaysOnTop
    } else {
        egui::WindowLevel::Normal
    }));
    diag(&format!("topmost: {}", if on { "开" } else { "关" }));
    save_settings();
    ctx.request_repaint();
}

/// 环境变量预设：SHIPFEA_THEME=light|dark|system
fn theme_from_env() -> Option<ThemeMode> {
    let v = std::env::var_os("SHIPFEA_THEME")?;
    parse_theme(&v.to_string_lossy())
}

#[inline]
fn pal() -> &'static Palette {
    if dark() { &DARK_PAL } else { &LIGHT_PAL }
}

/// 按调色板生成一套 style。palette 与深浅都从参数来，不读全局，
/// 这样浅/深两套可以一次都装好。
fn make_style(base: &egui::Style, p: &Palette, d: bool) -> egui::Style {
    let mut style = base.clone();
    let mut v = if d {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let card = if mica() {
        translucent(p.card, if d { 206 } else { 178 })
    } else {
        p.card
    };
    let bg = if mica() {
        translucent(p.bg, if d { 112 } else { 40 })
    } else {
        p.bg
    };
    let field = if mica() {
        translucent(p.field_bg, if d { 222 } else { 196 })
    } else {
        p.field_bg
    };
    v.panel_fill = bg;
    // 弹窗（右键菜单、tooltip）也吃这个底色：Mica 下别设全透明，否则菜单白字直接浮在材质上
    v.window_fill = card;
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.menu_rounding = Rounding::same(8.0);
    v.extreme_bg_color = field;
    v.override_text_color = Some(p.text);
    // 选中背景要和白底拉开差距：半透明色叠在浅灰底色上几乎看不出，直接用不透明的浅蓝/深蓝
    v.selection.bg_fill = if d {
        Color32::from_rgb(0x2C, 0x48, 0x78)
    } else {
        Color32::from_rgb(0xBF, 0xD3, 0xFF)
    };
    v.selection.stroke = Stroke::new(1.0_f32, p.accent);
    v.widgets.noninteractive.bg_fill = card;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.inactive.bg_fill = field;
    v.widgets.inactive.weak_bg_fill = card;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.field_border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.hovered.bg_fill = p.accent_light;
    v.widgets.hovered.weak_bg_fill = p.accent_light;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.field_border_hover);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.active.bg_fill = p.accent_light;
    v.widgets.active.weak_bg_fill = p.accent_light;
    v.widgets.active.bg_stroke = Stroke::new(1.5_f32, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent);
    v.window_rounding = Rounding::same(12.0);
    style.visuals = v;
    style
}

fn install_style(ctx: &egui::Context) {
    let mut base = (*ctx.style_of(egui::Theme::Light)).clone();
    base.spacing.scroll.floating = false;
    base.spacing.item_spacing = Vec2::new(10.0, 8.0);
    base.spacing.button_padding = Vec2::new(14.0, 6.0);
    base.text_styles = [
        (TextStyle::Heading, FontId::new(19.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(13.5, FontFamily::Monospace)),
    ]
    .into();
    // 浅/深两套 style 都装上：egui 因系统主题事件自己切 theme 时用的就是这两套，
    // 只装当前那套的话，另一套还是 egui 默认色（输入框文字、底色就全跑偏了）。
    ctx.set_style_of(egui::Theme::Light, make_style(&base, &LIGHT_PAL, false));
    ctx.set_style_of(egui::Theme::Dark, make_style(&base, &DARK_PAL, true));
}

// ==================== 通用控件 ====================
/// 螺栓规格：(公称直径 de, 螺距 p, 螺纹处有效直径, 有效面积 Ae)
pub const BOLTS: [(f64, f64, f64, u32); 28] = [
    (10.0, 1.5, 8.59, 58),
    (12.0, 1.8, 10.36, 84),
    (14.0, 2.0, 12.12, 115),
    (16.0, 2.0, 14.12, 157),
    (18.0, 2.5, 15.65, 192),
    (20.0, 2.5, 17.65, 245),
    (22.0, 2.5, 19.65, 303),
    (24.0, 3.0, 21.19, 352),
    (27.0, 3.0, 24.19, 459),
    (30.0, 3.5, 26.72, 560),
    (33.0, 3.5, 29.72, 693),
    (36.0, 4.0, 32.25, 816),
    (39.0, 4.0, 35.25, 975),
    (42.0, 4.5, 37.78, 1120),
    (45.0, 4.5, 40.78, 1305),
    (48.0, 5.0, 43.31, 1472),
    (52.0, 5.0, 47.31, 1757),
    (56.0, 5.5, 50.84, 2029),
    (60.0, 5.5, 54.84, 2361),
    (64.0, 6.0, 58.37, 2675),
    (68.0, 6.0, 62.37, 3054),
    (72.0, 6.0, 66.37, 3458),
    (76.0, 6.0, 70.37, 3887),
    (80.0, 6.0, 74.37, 4342),
    (85.0, 6.0, 79.37, 4945),
    (90.0, 6.0, 84.37, 5588),
    (95.0, 6.0, 89.37, 6270),
    (100.0, 6.0, 94.37, 6991),
];

const AUTHOR: &str = "王岩浩";

// ==================== Windows 11 云母（Mica）背景 ====================
// 说明：Win11 22H2+ 用 DwmSetWindowAttribute(DWMWA_SYSTEMBACKDROP_TYPE) 开启 Mica，
// 需要窗口本身是透明窗口、且界面各层填色带 alpha，云母才透得出来。
// 开启失败（Win7/8/10、或系统禁止）时所有填色自动退回不透明版本，外观与旧版一致。

/// 云母重试计数：窗口创建与 App::new 之间有时序差，首帧可能枚举不到窗口
static MICA_TRIES: AtomicU32 = AtomicU32::new(0);
/// 启用之后还要「钉住」背景类型的帧计数（winit 显示窗口会把 DWM 属性冲掉）
static MICA_KEEP: AtomicU32 = AtomicU32::new(0);
/// 复查系统「透明效果」开关的帧计数（约每秒一次）
static MICA_POLL: AtomicU32 = AtomicU32::new(0);
/// 窗口置顶（always on top）：状态 + 首帧是否已恢复过
static TOPMOST: AtomicBool = AtomicBool::new(false);
static TOPMOST_INITED: AtomicBool = AtomicBool::new(false);

#[inline]
fn mica() -> bool {
    mica_backdrop::translucent()
}

/// 给颜色加 alpha（仅在 Mica 生效时使用）
#[inline]
fn translucent(base: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), a)
}

/// 卡片底色
fn card_fill() -> Color32 {
    // 浅色底色本身接近白，同样的 alpha 叠在浅色材质上仍是一块白，所以浅色要压得更透
    if mica() {
        translucent(pal().card, if dark() { 206 } else { 178 })
    } else {
        pal().card
    }
}
/// 侧边栏 / 状态栏 / 弹窗底色
fn pane_fill() -> Color32 {
    if mica() {
        translucent(pal().pane, if dark() { 180 } else { 88 })
    } else {
        pal().pane
    }
}
/// 主内容区底色
fn bg_fill() -> Color32 {
    if mica() {
        translucent(pal().bg, if dark() { 112 } else { 40 })
    } else {
        pal().bg
    }
}
/// 输入框 / 指标块底色
fn field_fill() -> Color32 {
    if mica() {
        translucent(pal().field_bg, if dark() { 222 } else { 196 })
    } else {
        pal().field_bg
    }
}
/// 只读文本域底色
fn readonly_fill() -> Color32 {
    if mica() {
        translucent(pal().readonly_bg, if dark() { 198 } else { 156 })
    } else {
        pal().readonly_bg
    }
}

// ==================== 嵌入资源 ====================
const APP_ICON_RGBA: &[u8] = include_bytes!("../assets/icon_256.rgba");
const APP_ICON_SIZE: u32 = 256;
/// 界面整体缩放：14 pt 正文 × 1.15 ≈ 16 pt 观感，可用 SHIPFEA_ZOOM 覆盖
const ZOOM_DEFAULT: f32 = 1.15;

/// 页面内容在 1.0 倍基准下大约需要的高度（逻辑点）。
/// 窗口比这个矮就必然出滚动条（球扁钢页最吃高度），4K 高缩放时靠它反算合适的 zoom。
const CONTENT_H: f32 = 1000.0;

/// 4K 上把系统缩放拉到 200%/300% 时，逻辑高度只剩 1080/720 点，1.15 倍排版塞不下，页面会出滚动条、
/// 底部按钮被裁。这里按屏幕物理高度反算 zoom 上限：宁可整体略缩，也不裁内容。
/// 100%~140% 缩放的普通屏维持既有观感不动。
fn zoom_for_screen(monitor_h_logical: f32, native_ppp: f32, base: f32) -> f32 {
    if monitor_h_logical <= 0.0 || native_ppp <= 0.0 || base <= 0.0 {
        return base.max(0.1);
    }
    if native_ppp <= 1.4 {
        return base;
    }
    // monitor_size 是「除以系统缩放后的逻辑高度」，乘回去才是物理像素
    let phys_h = monitor_h_logical * native_ppp;
    // 任务栏 + 标题栏折成物理像素的余量
    let avail = (phys_h * 0.94 - 32.0).max(320.0);
    let cap = avail / (native_ppp * CONTENT_H);
    if cap >= base {
        base
    } else {
        cap.max(base * 0.82)
    }
}

/// 界面文字缩放（用户可调）：80% ~ 160%，步进 10%，默认 100% 就是 v1.0.42 的观感
const SCALE_MIN_PCT: u32 = 80;
const SCALE_MAX_PCT: u32 = 160;
const SCALE_STEP_PCT: u32 = 10;
const SCALE_DEFAULT_PCT: u32 = 100;
/// 当前缩放百分比，记在 ini 的 scale= 行
static UI_SCALE_PCT: AtomicU32 = AtomicU32::new(SCALE_DEFAULT_PCT);

#[inline]
fn ui_scale_pct() -> u32 {
    UI_SCALE_PCT
        .load(Ordering::Relaxed)
        .clamp(SCALE_MIN_PCT, SCALE_MAX_PCT)
}

/// 运行中跟随 DPI：把窗口拖到另一块 DPI 不同的屏、或改系统缩放时，自动按新屏幕重算窗口与缩放。
/// 默认关（启动算一次就够，窗口大小交给用户）；开了之后换屏会被程序重设一次尺寸。
static DPI_FOLLOW: AtomicBool = AtomicBool::new(false);

#[inline]
fn dpi_follow() -> bool {
    DPI_FOLLOW.load(Ordering::Relaxed)
}

/// 按 1.15 倍排好的初始窗口尺寸（逻辑点）。1270×1050 刚好容纳球扁钢页三张卡片，
/// 但 1080P 屏可用高度只有约 1008 逻辑点，装不下——所以首帧会按显示器可用区域自动收窄
const WINDOW_SIZE: [f32; 2] = [1270.0, 1050.0];
/// 最小可缩放尺寸。宽度按实测定：球扁钢页"等效角钢参数 + 换算公式"两张卡并排时，
/// 内容区宽度低于约 640 逻辑点就会互相压上去，所以窗口最小宽度取 1000（内容区约 756），留余量
const MIN_WINDOW_SIZE: [f32; 2] = [1000.0, 600.0];
/// 内容区最小宽度（逻辑点）：低于这个宽度就出横向滚动条，卡片不再叠在一起
const PAGE_MIN_WIDTH: f32 = 700.0;
/// 侧栏底部固定区（界面缩放 + DPI 跟随开关 + 主题开关 + 几行小字）占的高度，导航列表要给它让出来
const SIDEBAR_BOTTOM_H: f32 = 268.0;

/// 界面默认字体：思源黑体（Source Han Sans CN Medium 2.005）的子集，
/// 只含界面用字（约 152 KB）。按 SIL OFL 1.1 修改：已重命名（不再带保留名 Source），
/// 许可证全文见 assets/OFL.txt。
const UI_FONT: &[u8] = include_bytes!("../assets/font_shipfea.otf");

// ==================== 页面 ====================
const PAGES: [&str; 6] = [
    "线型坐标提取",
    "球扁钢等效",
    "锚泊板厚计算",
    "分力计算器",
    "螺栓有效面积",
    "螺栓力转换",
];
const PAGE_SUBS: [&str; 6] = [
    "PATRAN 水线面 / 横剖面 / 纵剖面坐标批量换算",
    "球扁钢按 CSR 规则等效为角钢，直接给出建模尺寸",
    "锚泊工况的腐蚀余量折算净板厚",
    "按夹角把合力分解为水平 / 垂直分力",
    "常用粗牙螺纹的有效直径与螺纹处有效面积",
    "Excel 螺栓力表格 → PATRAN 可导入的 CSV",
];

#[derive(Clone, Copy, PartialEq)]
enum Icon {
    Force,
    Plate,
    Bulb,
    Lines,
    Bolt,
    BoltForce,
}

const ICONS: [Icon; 6] = [
    Icon::Lines,
    Icon::Bulb,
    Icon::Plate,
    Icon::Force,
    Icon::Bolt,
    Icon::BoltForce,
];

#[derive(Clone, Copy)]
enum Tone {
    Ok,
    Neutral,
}

// ==================== 各模块状态 ====================
struct ForceState {
    force: String,
    angle: String,
}

impl Default for ForceState {
    fn default() -> Self {
        Self {
            force: String::new(),
            angle: "30".to_string(),
        }
    }
}

struct PlateState {
    t: String,
}

impl Default for PlateState {
    fn default() -> Self {
        Self {
            t: "14".to_string(),
        }
    }
}

struct BulbState {
    h: String,
    t: String,
    /// 0 无腐蚀扣除 / 1 锚泊 / 2 系泊
    mode: usize,
}

impl Default for BulbState {
    fn default() -> Self {
        Self {
            h: "200".to_string(),
            t: "10".to_string(),
            mode: 0,
        }
    }
}

/// PATRAN 螺栓力转换：原始 Excel 文本、起始节点、转换后的可编辑行
struct BoltForceState {
    raw: String,
    /// 起始节点编号（第一行数据用这个号，之后逐行 +1）
    start: String,
    rows: Vec<logic::BoltRow>,
    /// 上一次转换的附加说明（缺哪些列、跳过几行）
    note: String,
    /// 解析或导出失败的原因，红字显示
    error: String,
    /// 最近一次导出的文件路径
    last_saved: String,
}

impl Default for BoltForceState {
    fn default() -> Self {
        Self {
            raw: String::new(),
            start: String::new(),
            rows: Vec::new(),
            note: String::new(),
            error: String::new(),
            last_saved: String::new(),
        }
    }
}

const LINE_MODES: [&str; 3] = ["水线面", "横剖面", "纵剖面"];

#[derive(Clone, Copy, PartialEq)]
enum FieldKind {
    Float,
    Int,
    Text,
}

struct LineFieldDef {
    label: &'static str,
    default: &'static str,
    kind: FieldKind,
}

fn line_fields(mode: usize) -> [LineFieldDef; 3] {
    match mode {
        0 => [
            LineFieldDef { label: "X 偏移", default: "0", kind: FieldKind::Float },
            LineFieldDef { label: "Y 偏移", default: "0", kind: FieldKind::Float },
            LineFieldDef { label: "自定义 Z", default: "0", kind: FieldKind::Text },
        ],
        1 => [
            LineFieldDef { label: "自定义 X", default: "0", kind: FieldKind::Int },
            LineFieldDef { label: "Y 偏移", default: "0", kind: FieldKind::Float },
            LineFieldDef { label: "Z 偏移", default: "0", kind: FieldKind::Float },
        ],
        _ => [
            LineFieldDef { label: "X 偏移", default: "0", kind: FieldKind::Float },
            LineFieldDef { label: "自定义 Y", default: "0", kind: FieldKind::Text },
            LineFieldDef { label: "Z 偏移", default: "0", kind: FieldKind::Float },
        ],
    }
}

fn line_hint(mode: usize) -> &'static str {
    match mode {
        0 => "把水线点换算到目标 Z 平面",
        1 => "固定 X，点序反转，Y 取半宽绝对值",
        _ => "固定 Y，X / Z 平移",
    }
}

fn line_sample(mode: usize) -> &'static str {
    match mode {
        0 => "X= 1200.50  Y= -32.40\nX= 1240.00  Y= -30.10\nX= 1280.00  Y= -27.60\nX= 1320.00  Y= -24.90\nX= 1360.00  Y= -22.10\nX= 1400.00  Y= -19.20\nX= 1440.00  Y= -16.30\nX= 1480.00  Y= -13.40",
        1 => "Y= 3400.00  Z= -18.20\nY= 3480.00  Z= -15.60\nY= 3560.00  Z= -12.90\nY= 3640.00  Z= -10.10\nY= 3720.00  Z= -7.40\nY= 3800.00  Z= -4.60",
        _ => "X= 3200.00  Z= -2.40\nX= 3280.00  Z= -2.30\nX= 3360.00  Z= -2.20\nX= 3440.00  Z= -2.10\nX= 3520.00  Z= -2.00\nX= 3600.00  Z= -1.90",
    }
}

struct LineTab {
    fields: [String; 3],
    raw: String,
    result: String,
    count: usize,
}

impl LineTab {
    fn new(mode: usize) -> Self {
        let defs = line_fields(mode);
        Self {
            fields: [
                defs[0].default.to_string(),
                defs[1].default.to_string(),
                defs[2].default.to_string(),
            ],
            raw: String::new(),
            result: String::new(),
            count: 0,
        }
    }
}

struct LinesState {
    mode: usize,
    tabs: [LineTab; 3],
    /// 由快捷键置位，页面渲染时消费
    pending_convert: bool,
    pending_copy: bool,
}

impl Default for LinesState {
    fn default() -> Self {
        Self {
            mode: 0,
            tabs: [LineTab::new(0), LineTab::new(1), LineTab::new(2)],
            pending_convert: false,
            pending_copy: false,
        }
    }
}

// ==================== 应用 ====================
struct App {
    page: usize,
    force: ForceState,
    plate: PlateState,
    bulb: BulbState,
    bolts: BoltForceState,
    lines: LinesState,
    status: String,
    tone: Tone,
    dialog: Option<(String, String)>,
    /// 首帧按显示器可用区域收一次窗口尺寸
    fitted: bool,
    /// 上次定窗口时的系统缩放（native_pixels_per_point）：换屏 / 改缩放时用它判断 DPI 变了
    native_ppp: f32,
    /// 侧栏右边界（逻辑点），分界线按设备像素对齐后画在这里
    sidebar_right: f32,
    /// 状态栏顶边（逻辑点）
    status_top: f32,
    /// 侧栏左下角的"最近一次切换"提示（F10 背景材质 / 主题）及其时间
    switch_hint: String,
    switch_hint_at: f64,
    /// 界面缩放滑块上正在拖的百分比（松手才真正应用，拖动中界面不重排，避免鼠标与滑块互相追着跑）
    scale_edit: u32,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // 云母要靠 framebuffer 的 alpha 才能透出来；alpha 位为 0 时整窗是不透明的，
        // 此时即使 DWM 属性设成功也看不到材质，日志里留个证据。
        if let Some(gl) = &cc.gl {
            use eframe::glow::HasContext as _;
            const GL_ALPHA_BITS: u32 = 0x0D55;
            const GL_FRAMEBUFFER: u32 = 0x8D40;
            // 必须绑回默认帧缓冲再查：eframe 的 glow 后端做 sRGB 后处理时会绑自己的 FBO，
            // 查到的是那个 FBO 的格式（alpha=0），会误判成"窗口没有 alpha"。
            let bits = unsafe {
                gl.bind_framebuffer(GL_FRAMEBUFFER, None);
                gl.get_parameter_i32(GL_ALPHA_BITS)
            };
            diag(&format!("gl: 窗口帧缓冲 ALPHA_BITS={bits}（云母需要 > 0）"));
        }
        // 先恢复上次记住的背景模式（必须在首次 try_apply 之前，否则会被初始化成 1）
        let (saved_theme, saved_mode, saved_top, saved_scale, saved_follow) = load_saved_settings();
        if let Some(pct) = saved_scale {
            UI_SCALE_PCT.store(pct, Ordering::Relaxed);
        }
        if let Some(f) = saved_follow {
            DPI_FOLLOW.store(f, Ordering::Relaxed);
        }
        mica_backdrop::restore_mode(saved_mode);
        if let Some(t) = saved_top {
            TOPMOST.store(t, Ordering::Relaxed);
        }
        let first_try = mica_backdrop::try_apply(true);
        diag(&format!("mica: 首次尝试 -> {first_try}"));
        install_fonts(&cc.egui_ctx);
        let mode = theme_from_env().or(saved_theme).unwrap_or(ThemeMode::System);
        set_theme_mode(mode);
        let d = resolve_dark(&cc.egui_ctx);
        apply_theme_pref(&cc.egui_ctx, d);
        DARK_UI.store(d, Ordering::Relaxed);
        mica_backdrop::set_dark(d);
        install_style(&cc.egui_ctx);
        Self {
            page: 0,
            force: ForceState::default(),
            plate: PlateState::default(),
            bulb: BulbState::default(),
            bolts: BoltForceState::default(),
            lines: LinesState::default(),
            status: "就绪".to_string(),
            tone: Tone::Ok,
            dialog: None,
            fitted: false,
            native_ppp: 0.0,
            sidebar_right: 0.0,
            status_top: 0.0,
            switch_hint: String::new(),
            switch_hint_at: 0.0,
            scale_edit: ui_scale_pct(),
        }
    }

    fn set_status(&mut self, text: impl Into<String>, tone: Tone) {
        self.status = text.into();
        self.tone = tone;
    }

    fn error(&mut self, title: &str, message: impl Into<String>) {
        self.dialog = Some((title.to_string(), message.into()));
    }

    /// 应用界面缩放：改 zoom → 重排样式 → 按新 zoom 重新给窗口定尺寸 → 落盘。
    /// 只改 FontId 字号会让固定尺寸的自绘控件错位，所以走整体 zoom_factor。
    fn apply_scale(&mut self, ctx: &egui::Context) {
        let pct = self.scale_edit.clamp(SCALE_MIN_PCT, SCALE_MAX_PCT);
        self.scale_edit = pct;
        UI_SCALE_PCT.store(pct, Ordering::Relaxed);
        ctx.set_zoom_factor(zoom_factor());
        install_style(ctx);
        // 只改缩放、不改窗口：窗口大小交给用户，缩放后字变大/变小、放不下的部分出滚动条。
        // 跟随缩放去改窗口尺寸的话，跟着 ppp 换算容易和窗口管理器各算一套，窗口会跳成奇怪的尺寸
        save_settings();
        diag(&format!(
            "scale: 界面缩放 {pct}%（zoom={:.2}）",
            zoom_factor()
        ));
        self.set_status(format!("界面缩放：{pct}%"), Tone::Ok);
    }

    // ---------- 侧边栏 ----------
    fn sidebar(&mut self, ctx: &egui::Context) {
        let hint_text = self.switch_hint.clone();
        let hint_at = self.switch_hint_at;
        let mut switch_to: Option<usize> = None;
        let panel = egui::SidePanel::left("nav")
            .exact_width(214.0)
            .resizable(false)
            .frame(egui::Frame::none().fill(pane_fill()))
            .show(ctx, |ui| {
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    let (rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                    draw_logo(ui.painter(), rect);
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(RichText::new("船舶有限元工具箱").size(14.5).color(pal().text));
                        ui.label(
                            RichText::new(format!("Ship FEA Toolbox v{}", env!("CARGO_PKG_VERSION")))
                                .size(10.5)
                                .color(pal().faint),
                        );
                    });
                });

                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.label(RichText::new("功能模块").size(11.0).color(pal().faint));
                });
                ui.add_space(6.0);

                // 导航列表放进可滚动的区域。界面放大或窗口压矮时，底部固定区（界面缩放、主题开关）
                // 必须始终完整可见，否则导航项会被 bottom_up 的底部区顶上去、文字压在一起。
                // 高度实在不够就逐级砍掉底部那几行小字：整页缩放到 200% 时侧栏逻辑高度只剩四百上下，
                // 全留着必定重叠。
                let full = ui.max_rect();
                let avail_h = (full.bottom() - ui.cursor().min.y).max(120.0);
                let side_level: u8 = if avail_h >= 520.0 {
                    2
                } else if avail_h >= 330.0 {
                    1
                } else {
                    0
                };
                let bottom_h = match side_level {
                    2 => SIDEBAR_BOTTOM_H,
                    1 => 146.0,
                    _ => 134.0,
                };
                // 窗口矮到极限时底部区不能把导航压没，按剩余空间再收一次
                let bottom_h = bottom_h.min((avail_h - 80.0).max(60.0));
                let nav_h = (avail_h - bottom_h - 8.0).max(72.0);

                // 用固定高度的容器把导航区框住：ScrollArea 的内容高度会撑破 max_height，
                // 若不框住，下面 bottom_up 的底部区只剩几十点、滑块会压到主题开关上。
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), nav_h),
                    Layout::top_down(Align::Min),
                    |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("nav_scroll")
                    .max_height(nav_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (i, title) in PAGES.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.add_space(10.0);
                                let w = ui.available_width() - 10.0;
                                let (rect, resp) =
                                    ui.allocate_exact_size(vec2(w, 40.0), Sense::click());
                                let selected = self.page == i;
                                let fill = if selected {
                                    pal().accent_light
                                } else if resp.hovered() {
                                    pal().hover
                                } else {
                                    Color32::TRANSPARENT
                                };
                                if fill != Color32::TRANSPARENT {
                                    ui.painter().rect_filled(rect, Rounding::same(9.0), fill);
                                }
                                let color = if selected { pal().accent } else { pal().muted };
                                let icon_rect = Rect::from_center_size(
                                    pos2(rect.left() + 22.0, rect.center().y),
                                    vec2(18.0, 18.0),
                                );
                                draw_icon(ui.painter(), icon_rect, ICONS[i], color);
                                ui.painter().text(
                                    pos2(rect.left() + 40.0, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    title,
                                    FontId::new(13.5, FontFamily::Proportional),
                                    if selected { pal().accent } else { pal().text },
                                );
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if resp.clicked() && !selected {
                                    switch_to = Some(i);
                                }
                            });
                            ui.add_space(2.0);
                        }
                    });
                    },
                );

                // 底部区：框在面板底边往上 bottom_h 的矩形里，内部按 top_down 从上往下正常排。
                // 不能用 bottom_up —— 里面的 horizontal 会向下展开，滑块底部会压到主题开关上。
                let bottom_rect = Rect::from_min_max(
                    pos2(full.left(), full.bottom() - bottom_h),
                    full.max,
                );
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(bottom_rect)
                        .layout(Layout::top_down(Align::Min)),
                    |ui| {
                    // 上面几行小字只在侧栏够高时显示（缩到 160% 或窗口压矮时会挤成一团）
                    if side_level >= 2 {
                        ui.horizontal(|ui| {
                            ui.add_space(16.0);
                            ui.label(
                                RichText::new("单文件 · 无运行库依赖")
                                    .size(10.5)
                                    .color(pal().faint),
                            );
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_space(16.0);
                            ui.label(RichText::new("Ctrl+1…6 切换模块").size(10.5).color(pal().faint));
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_space(16.0);
                            let m = mica_backdrop::current_mode();
                            let now = ctx.input(|i| i.time);
                            let fresh = !hint_text.is_empty() && (now - hint_at) < 5.0;
                            if fresh {
                                ctx.request_repaint_after(std::time::Duration::from_millis(200));
                            }
                            let (text, color) = if fresh {
                                (hint_text.clone(), pal().accent)
                            } else {
                                (
                                    format!("背景模式 {m} · {}", mica_backdrop::mode_name(m)),
                                    pal().faint,
                                )
                            };
                            ui.label(RichText::new(text).size(10.5).color(color))
                                .on_hover_text("按 F10 依次切换：1 不透明 / 2 云母 / 3 系统亚克力 / 4 亚克力");
                        });
                        ui.add_space(10.0);
                    }
                    // 界面缩放：标签 + 百分比（点数字回 100%）
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        ui.label(RichText::new("界面缩放").size(10.5).color(pal().faint));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(16.0);
                            let pct = self.scale_edit;
                            let color = if pct == SCALE_DEFAULT_PCT {
                                pal().faint
                            } else {
                                pal().accent
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(format!("{pct}%")).size(10.5).color(color),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("点一下回到 100%")
                                .clicked()
                            {
                                self.scale_edit = SCALE_DEFAULT_PCT;
                                self.apply_scale(ctx);
                            }
                        });
                    });
                    ui.add_space(2.0);
                    // 滑块：拖动中只改数字，松手才真正应用（否则界面一边缩放一边追鼠标，抖得没法用）
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        let before = self.scale_edit;
                        let resp = scale_slider(ui, &mut self.scale_edit, 182.0)
                            .on_hover_text("界面缩放 80%~160%，松手生效");
                        if resp.drag_stopped() || (resp.clicked() && self.scale_edit != before) {
                            self.apply_scale(ctx);
                        }
                    });
                    ui.add_space(10.0);
                    // 运行中 DPI 跟随（默认关）：换屏 / 改系统缩放时是否自动重算窗口尺寸与界面缩放
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        let follow = dpi_follow();
                        ui.label(
                            RichText::new("DPI 变化自动适配")
                                .size(10.5)
                                .color(if follow { pal().accent } else { pal().faint }),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(16.0);
                            let resp = small_toggle(ui, follow).on_hover_text(
                                "打开后，把窗口拖到另一块 DPI 不同的屏、或改 Windows 缩放比例，会按新屏幕重算窗口尺寸与界面缩放（窗口大小会被重设一次）；默认关，窗口大小完全交给用户",
                            );
                            if resp.clicked() {
                                let on = !follow;
                                DPI_FOLLOW.store(on, Ordering::Relaxed);
                                save_settings();
                                diag(&format!("dpi: 跟随 {}", if on { "开" } else { "关" }));
                                if on {
                                    // 打开即按当前屏幕算一次，不用再动一次缩放才生效
                                    let base = zoom_factor();
                                    fit_window_to_monitor(ctx, true, base);
                                }
                                self.switch_hint =
                                    format!("DPI 跟随：{}", if on { "开" } else { "关" });
                                self.switch_hint_at = ctx.input(|i| i.time);
                                self.set_status(
                                    format!(
                                        "DPI 变化自动适配：{}",
                                        if on { "开" } else { "关" }
                                    ),
                                    Tone::Ok,
                                );
                                ctx.request_repaint();
                            }
                        });
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        if let Some(m) = theme_switch(ui, theme_mode()) {
                            apply_theme_mode(ctx, m);
                            save_settings();
                            let name = match m {
                                ThemeMode::Light => "浅色",
                                ThemeMode::Dark => "深色",
                                ThemeMode::System => "跟随系统",
                            };
                            self.switch_hint = format!("主题：{name}");
                            self.switch_hint_at = ctx.input(|i| i.time);
                            self.set_status(format!("主题：{name}"), Tone::Ok);
                        }
                    });
                    ui.add_space(14.0);

                });
            });

        self.sidebar_right = panel.response.rect.right();

        if let Some(i) = switch_to {
            self.page = i;
            sel_keep_clear();
            self.set_status("就绪", Tone::Ok);
        }
    }

    // ---------- 状态栏 ----------
    fn status_bar(&mut self, ctx: &egui::Context) {
        let panel = egui::TopBottomPanel::bottom("status")
            .exact_height(30.0)
            .frame(egui::Frame::none().fill(pane_fill()).inner_margin(Margin {
                left: 16.0,
                right: 16.0,
                top: 0.0,
                bottom: 0.0,
            }))
            .show(ctx, |ui| {
                let color = match self.tone {
                    Tone::Ok => pal().green,
                    Tone::Neutral => pal().muted,
                };
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new("●").size(10.0).color(color));
                    ui.label(RichText::new(&self.status).size(12.0).color(pal().muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("作者 {} · {}", AUTHOR, env!("BUILD_DATE")))
                                .size(12.0)
                                .color(pal().faint),
                        )
                        .on_hover_text("四个模块均为本地计算，不联网、不写注册表");
                    });
                });
            });
        self.status_top = panel.response.rect.top();
    }

    /// 侧栏竖线 + 状态栏横线：自绘 1 物理像素矩形。
    /// 用 panel 占 1 点宽会被 DPI×zoom 缩放成 1.7 像素，落在半像素上就糊成两行淡线，
    /// 不同纵坐标处宽窄不一（看着"上粗下细"），所以这里按设备像素对齐后实心填色。
    fn draw_dividers(&self, ctx: &egui::Context) {
        if self.sidebar_right <= 0.0 || self.status_top <= 0.0 {
            return;
        }
        let ppp = ctx.pixels_per_point();
        let snap = |v: f32| (v * ppp).round() / ppp;
        let one = 1.0 / ppp;
        let screen = ctx.screen_rect();
        let x = snap(self.sidebar_right);
        let y = snap(self.status_top);
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new("window_dividers"),
        ));
        let c = pal().divider;
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(x - one, screen.top()), egui::pos2(x, y)),
            0.0,
            c,
        );
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(x - one, y - one), egui::pos2(screen.right(), y)),
            0.0,
            c,
        );
    }

    // ---------- 页头 ----------
    fn page_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(RichText::new(PAGES[self.page]).size(19.0).color(pal().text));
                ui.label(RichText::new(PAGE_SUBS[self.page]).size(12.0).color(pal().muted));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                egui::Frame::none()
                    .fill(pal().accent_light)
                    .rounding(Rounding::same(6.0))
                    .inner_margin(Margin::symmetric(10.0, 4.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("Rust 原生 v{}", env!("CARGO_PKG_VERSION")))
                                .size(12.0)
                                .color(pal().accent),
                        );
                    });
                ui.add_space(8.0);
                // 置顶开关：和版本徽标同一排，开了是实底高亮，关着是浅底
                let on = topmost();
                let (bg, fg) = if on {
                    (pal().accent, egui::Color32::WHITE)
                } else {
                    (pal().accent_light, pal().accent)
                };
                let resp = egui::Frame::none()
                    .fill(bg)
                    .rounding(Rounding::same(6.0))
                    .inner_margin(Margin::symmetric(10.0, 4.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(if on { "已置顶" } else { "置顶" })
                                .size(12.0)
                                .color(fg),
                        );
                    })
                    .response
                    .interact(egui::Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.clicked() {
                    let next = !on;
                    set_topmost(ui.ctx(), next);
                    let msg = format!("窗口置顶：{}", if next { "开" } else { "关" });
                    self.switch_hint = msg.clone();
                    self.switch_hint_at = ui.ctx().input(|i| i.time);
                    self.set_status(msg, Tone::Ok);
                }
            });
        });
    }

    // ---------- 页 1：分力计算器 ----------
    fn page_force(&mut self, ui: &mut egui::Ui) {
        let mut copied = false;
        let mut status: Option<String> = None;
        let st = &mut self.force;

        card(ui, (16.0, 14.0), |ui| {
            card_header(ui, "输入参数", Some("逆时针为正，0° 水平向右，90° 垂直向上"), None);
            ui.add_space(10.0);
            ui.columns(2, |cols| {
                labeled_field(&mut cols[0], "合力 F（kN）", &mut st.force);
                labeled_field(&mut cols[1], "与水平线夹角 θ（°）", &mut st.angle);
            });
            ui.add_space(10.0);
            // 同球扁钢页的腐蚀扣除行：标签单独一行落在标签列，按钮另起一行与输入框左边缘对齐
            ui.label(RichText::new("常用角度").size(12.0).color(pal().muted));
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                for a in [0, 15, 30, 45, 60, 90] {
                    if chip(ui, &format!("{}°", a)) {
                        st.angle = format!("{}", a);
                    }
                }
            });
        });

        ui.add_space(12.0);

        let f = logic::parse_f64(&st.force);
        let ang = logic::parse_f64(&st.angle);
        let valid = matches!((f, ang), (Some(v), Some(_)) if v > 0.0);
        let (mut fx, mut fy) = (0.0, 0.0);
        if let (Some(v), Some(a)) = (f, ang) {
            let (x, y) = logic::force_components(v, a);
            fx = x;
            fy = y;
            if v <= 0.0 {
                status = Some("合力需大于 0".to_string());
            }
        } else if !st.force.trim().is_empty() {
            status = Some("请输入有效的数字（合力、角度）".to_string());
        }

        card(ui, (16.0, 14.0), |ui| {
            card_header(
                ui,
                "分力结果",
                None,
                Some(RichText::new("结果与输入同单位").size(12.0).color(pal().muted).into()),
            );
            ui.add_space(10.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(252.0);
                    metric_box(
                        ui,
                        "水平向右分力 Fx",
                        if valid { logic::fmt2(fx) } else { "--".into() },
                        "kN",
                        pal().accent,
                    );
                    ui.add_space(8.0);
                    metric_box(
                        ui,
                        "垂直向上分力 Fy",
                        if valid { logic::fmt2(fy) } else { "--".into() },
                        "kN",
                        pal().teal,
                    );
                    ui.add_space(10.0);
                    let check = if valid {
                        format!(
                            "校核：√(Fx² + Fy²) = {} kN，与合力一致",
                            logic::fmt2((fx * fx + fy * fy).sqrt())
                        )
                    } else {
                        "输入合力与角度后自动计算，无需点按钮".to_string()
                    };
                    ui.label(RichText::new(check).size(11.5).color(pal().faint));
                    ui.add_space(6.0);
                    if secondary_button(ui, "复制结果").clicked() && valid {
                        copy_text(
                            ui,
                            format!(
                                "F = {} kN，θ = {}°\nFx = {} kN（水平向右）\nFy = {} kN（垂直向上）",
                                logic::fmt2(f.unwrap_or(0.0)),
                                logic::fmt2(ang.unwrap_or(0.0)),
                                logic::fmt2(fx),
                                logic::fmt2(fy)
                            ),
                        );
                        copied = true;
                    }
                });
                ui.add_space(14.0);
                draw_force_diagram(ui, f.unwrap_or(0.0), ang.unwrap_or(0.0), valid);
            });
        });

        if copied {
            self.set_status("分力结果已复制到剪贴板", Tone::Ok);
        } else if let Some(m) = status {
            self.set_status(m, Tone::Neutral);
        }
    }

    // ---------- 页 2：锚泊板厚计算 ----------
    fn page_plate(&mut self, ui: &mut egui::Ui) {
        let res = logic::parse_f64(&self.plate.t).and_then(logic::plate_thickness);
        let mut copied = false;

        card(ui, (16.0, 14.0), |ui| {
            card_header(
                ui,
                "输入参数",
                Some("输入锚泊校核用原始板厚，按腐蚀余量折算净板厚"),
                Some(
                    RichText::new("例：t=14 时 t_c=1.90、t_net=12.10")
                        .size(12.0)
                        .color(pal().muted)
                        .into(),
                ),
            );
            ui.add_space(10.0);
            // 示例挪到标题行右端，与「计算结果」卡的 t_net = t − t_c 同一条右对齐线，
            // 输入区只留输入框，不再有悬在标签与输入框之间的半行小字
            ui.columns(2, |cols| {
                labeled_field(&mut cols[0], "板厚 t（mm）", &mut self.plate.t);
            });
        });

        ui.add_space(12.0);

        card(ui, (16.0, 14.0), |ui| {
            card_header(
                ui,
                "计算结果",
                Some("锚泊腐蚀板厚扣除"),
                Some(
                    RichText::new("t_net = t − t_c")
                        .size(12.0)
                        .color(pal().muted)
                        .into(),
                ),
            );
            ui.add_space(10.0);
            let pick = |f: fn(&logic::PlateResult) -> f64| {
                res.map(|r| logic::fmt2(f(&r)))
                    .unwrap_or_else(|| "--".into())
            };
            ui.columns(3, |cols| {
                metric_box(&mut cols[0], "原始板厚 t", pick(|r| r.t), "mm", pal().text);
                metric_box(&mut cols[1], "腐蚀余量 t_c", pick(|r| r.tc), "mm", pal().muted);
                metric_box(&mut cols[2], "净板厚 t_net", pick(|r| r.tnet), "mm", pal().accent);
            });
            ui.add_space(10.0);
            if secondary_button(ui, "复制结果").clicked() {
                let text = match res {
                    Some(r) => format!(
                        "板厚：t = {} mm，t_c = {} mm，t_net = {} mm",
                        logic::fmt2(r.t),
                        logic::fmt2(r.tc),
                        logic::fmt2(r.tnet)
                    ),
                    None => "板厚：无有效输入".to_string(),
                };
                copy_text(ui, text);
                copied = true;
            }
        });

        ui.add_space(12.0);

        ui.columns(2, |cols| {
            card(&mut cols[0], (16.0, 14.0), |ui| {
                card_header(ui, "扣除规则", Some("锚泊工况，与有限元锚泊计算一致"), None);
                ui.add_space(8.0);
                for line in [
                    "t ≤ 10 mm：t_c = 1.5 mm",
                    "t > 10 mm：t_c = 0.1 t + 0.5 mm，且不超过 3.2 mm",
                    "净板厚 t_net = t − t_c；t ≤ 0 视为无效输入",
                    "净板厚可直接用作锚泊工况板单元厚度",
                ] {
                    ui.label(RichText::new(line).size(11.5).color(pal().muted));
                    ui.add_space(4.0); // (换成下面显式占位)
                }
            });

            card(&mut cols[1], (16.0, 14.0), |ui| {
                card_header(ui, "常用板厚速查", Some("t / t_c / t_net（mm）"), None);
                ui.add_space(8.0);
                let list = [
                    6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 25.0, 28.0, 30.0, 32.0,
                    35.0, 38.0, 40.0,
                ];
                ui.columns(2, |cols| {
                    for (i, v) in list.iter().enumerate() {
                        let col = &mut cols[i % 2];
                        col.spacing_mut().item_spacing.y = 2.0;
                        if let Some(r) = logic::plate_thickness(*v) {
                            col.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                // 已改用比例字宽的思源，这里靠定宽槽位对齐，不再靠字符补空格
                                ui.allocate_ui_with_layout(
                                    vec2(44.0, 16.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!("t={}", *v as i32))
                                                .size(11.0)
                                                .color(pal().muted),
                                        );
                                    },
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} / {}",
                                        logic::fmt2(r.tc),
                                        logic::fmt2(r.tnet)
                                    ))
                                    .size(11.0)
                                    .family(FontFamily::Monospace)
                                    .color(pal().text),
                                );
                            });
                        }
                    }
                });
            });
        });

        if copied {
            self.set_status("板厚结果已复制到剪贴板", Tone::Ok);
        } else if res.is_none() && !self.plate.t.trim().is_empty() {
            self.set_status("板厚必须为大于 0 的数字", Tone::Neutral);
        }
    }

    // ---------- 页 5：螺栓有效面积 ----------
    fn page_bolts(&mut self, ui: &mut egui::Ui) {
        card(ui, (16.0, 14.0), |ui| {
            card_header(
                ui,
                "螺栓有效直径与螺纹处有效面积",
                Some("常用粗牙螺纹，de 为螺纹处有效直径，Ae 为有效截面积"),
                None,
            );
            ui.add_space(10.0);
            ui.columns(2, |cols| {
                bolt_table(&mut cols[0], 0, 14);
                bolt_table(&mut cols[1], 14, BOLTS.len());
            });
            ui.add_space(10.0);
            ui.label(
                RichText::new("Ae ≈ π/4 × de²；表中数值取自常用规格表，可直接用于螺栓截面校核。")
                    .size(11.5)
                    .color(pal().faint),
            );
        });
    }

    // ---------- 页 6：PATRAN 螺栓力转换 ----------
    fn page_bolt_force(&mut self, ui: &mut egui::Ui) {
        let mut do_convert = false;
        let mut do_clear = false;
        let mut do_export = false;
        let mut do_sample = false;
        let mut status: Option<(String, Tone)> = None;
        let page_h = ui.available_height();
        {
            let st = &mut self.bolts;

            // 顶部提示：节点号没定义过会导入失败；PATRAN 的 ROW 不够会截断
            egui::Frame::none()
                .fill(pal().accent_light)
                .rounding(Rounding::same(9.0))
                .inner_margin(Margin::symmetric(14.0, 9.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        for line in [
                            "请先在 PATRAN 中定义好螺栓的节点编号，以防导入失败",
                            "请提前插入足够数量的 ROW，否则螺栓数量超过 30 时数据会导入不全",
                        ] {
                            ui.horizontal(|ui| {
                                let (dot, _) =
                                    ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
                                ui.painter().circle_filled(
                                    pos2(dot.left() + 4.0, dot.center().y),
                                    3.5,
                                    pal().accent,
                                );
                                ui.label(RichText::new(line).size(12.5).color(pal().accent));
                            });
                        }
                    });
                });
            ui.add_space(10.0);

            card(ui, (16.0, 13.0), |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(RichText::new("输入数据").size(14.5).color(pal().text));
                        ui.label(
                            RichText::new(
                                "从 Excel 直接复制，连表头一起粘贴；列顺序不限，缺的力分量按 0 补",
                            )
                            .size(12.0)
                            .color(pal().muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        do_sample = chip(ui, "填充示例");
                    });
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(220.0);
                        labeled_field(ui, "起始节点编号", &mut st.start);
                    });
                    ui.add_space(18.0);
                    ui.vertical(|ui| {
                        ui.add_space(34.0);
                        ui.label(
                            RichText::new("第一行数据用这个节点号，之后逐行 +1（例如 130001）")
                                .size(11.5)
                                .color(pal().muted),
                        );
                        let range = if st.rows.is_empty() {
                            "转换后这里显示节点的起止范围".to_string()
                        } else {
                            let first = st.rows.first().map(|r| r.node.clone()).unwrap_or_default();
                            let last = st.rows.last().map(|r| r.node.clone()).unwrap_or_default();
                            format!("共 {} 行 → 节点 {} – {}", st.rows.len(), first, last)
                        };
                        ui.label(RichText::new(range).size(11.5).color(pal().faint));
                    });
                });
                ui.add_space(10.0);
                text_area(
                    ui,
                    &mut st.raw,
                    104.0,
                    false,
                    "在此粘贴 Excel 螺栓力表格（Ctrl+V）\n表头形如 No. / Ri(kN) / Fxi(kN) / Fyi(kN)，可省略任意力分量列",
                    "bolt_raw",
                );
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if primary_button(ui, "开始转换").clicked() {
                    do_convert = true;
                }
                if secondary_button(ui, "一键清空").clicked() {
                    do_clear = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(ui, "导出螺栓力").clicked() {
                        do_export = true;
                    }
                    if !st.rows.is_empty() {
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(format!("共 {} 个点", st.rows.len()))
                                .size(11.5)
                                .color(pal().faint),
                        );
                    }
                });
            });

            ui.add_space(10.0);
            card(ui, (16.0, 13.0), |ui| {
                card_header(
                    ui,
                    "转换结果",
                    Some("数值可直接改，导出以当前内容为准"),
                    Some(
                        RichText::new(format!("共 {} 个点", st.rows.len()))
                            .size(12.0)
                            .color(pal().muted)
                            .into(),
                    ),
                );
                ui.add_space(8.0);

                if !st.error.is_empty() {
                    ui.label(RichText::new(st.error.clone()).size(12.0).color(warn_color()));
                    ui.add_space(6.0);
                } else if !st.note.is_empty() {
                    ui.label(RichText::new(st.note.clone()).size(11.5).color(pal().muted));
                    ui.add_space(6.0);
                }

                // 表格区用不透明底色和卡片分出层次，不靠细描边
                let area_w = ui.available_width();
                let inner_w = (area_w - 20.0).max(240.0);
                let table_bg = if dark() {
                    pal().diagram_bg
                } else {
                    pal().readonly_bg
                };
                egui::Frame::none()
                    .fill(table_bg)
                    .rounding(Rounding::same(8.0))
                    .inner_margin(Margin::symmetric(10.0, 9.0))
                    .show(ui, |ui| {
                        ui.set_min_width(inner_w);
                        let gap = 6.0;
                        let node_w = 110.0;
                        let val_w = (((inner_w - 8.0 - node_w - gap * 3.0) / 3.0).min(240.0))
                            .max(90.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            bolt_head(ui, "节点号", node_w);
                            bolt_head(ui, "Fxi（kN）", val_w);
                            bolt_head(ui, "Fyi（kN）", val_w);
                            bolt_head(ui, "Ri（kN）", val_w);
                        });
                        ui.add_space(6.0);
                        if st.rows.is_empty() {
                            ui.allocate_ui_with_layout(
                                vec2(inner_w, 104.0),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(
                                            "转换结果将显示在这里，转换后可直接改数值再导出",
                                        )
                                        .size(12.5)
                                        .color(pal().faint),
                                    );
                                },
                            );
                        } else {
                            // 结果表按整页剩余高度定长（窗口够高就多露几行），框内滚动
                            let table_h = (page_h - 448.0).clamp(200.0, 442.0);
                            egui::ScrollArea::vertical()
                                .id_salt("bolt_rows")
                                .max_height(table_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for (i, r) in st.rows.iter_mut().enumerate() {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = gap;
                                            bolt_cell(ui, &mut r.node, node_w, "node", i);
                                            bolt_cell(ui, &mut r.fx, val_w, "fx", i);
                                            bolt_cell(ui, &mut r.fy, val_w, "fy", i);
                                            bolt_cell(ui, &mut r.rz, val_w, "rz", i);
                                        });
                                        ui.add_space(4.0);
                                    }
                                });
                        }
                    });
            });
        }

        if do_sample {
            let st = &mut self.bolts;
            let sample = bolt_sample();
            if !st.raw.trim().is_empty() && !st.raw.ends_with('\n') {
                st.raw.push('\n');
            }
            st.raw.push_str(sample);
            if st.start.trim().is_empty() {
                st.start = "130001".to_string();
            }
            status = Some((
                "已填入示例数据，可直接点击“开始转换”试用".to_string(),
                Tone::Ok,
            ));
        }
        if do_clear {
            // 起始节点编号是这条船固定的，清空数据时保留，换数据不必重填
            let st = &mut self.bolts;
            st.raw.clear();
            st.rows.clear();
            st.note.clear();
            st.error.clear();
            st.last_saved.clear();
            status = Some(("已清空，起始节点编号保留".to_string(), Tone::Neutral));
        }
        if do_convert {
            let st = &mut self.bolts;
            match logic::parse_int(&st.start) {
                None => {
                    st.rows.clear();
                    st.note.clear();
                    st.error = "请先填写起始节点编号（例如 130001）".to_string();
                    status = Some(("还没有起始节点编号".to_string(), Tone::Neutral));
                }
                Some(n) => match logic::parse_bolt_force(&st.raw, n) {
                    Ok(p) => {
                        let mut notes: Vec<String> = Vec::new();
                        if !p.has_header {
                            notes.push("未识别到表头，已按列顺序解析".to_string());
                        }
                        if !p.missing.is_empty() {
                            notes.push(format!("缺少 {} 列，已按 0 补", p.missing.join(" / ")));
                        }
                        if p.skipped > 0 {
                            notes.push(format!("跳过 {} 行非数字数据", p.skipped));
                        }
                        let first = p.rows.first().map(|r| r.node.clone()).unwrap_or_default();
                        let last = p.rows.last().map(|r| r.node.clone()).unwrap_or_default();
                        let count = p.rows.len();
                        st.rows = p.rows;
                        st.error.clear();
                        st.note = notes.join("；");
                        status = Some((
                            format!("已转换 {count} 行，节点 {first} – {last}"),
                            Tone::Ok,
                        ));
                    }
                    Err(msg) => {
                        st.rows.clear();
                        st.note.clear();
                        st.error = msg;
                        status = Some(("转换失败，请检查原始数据".to_string(), Tone::Neutral));
                    }
                },
            }
        }
        if do_export {
            let st = &mut self.bolts;
            if st.rows.is_empty() {
                status = Some((
                    "还没有可导出的数据，先点“开始转换”".to_string(),
                    Tone::Neutral,
                ));
            } else {
                let csv = logic::bolts_to_csv(&st.rows);
                let first = st.rows.first().map(|r| r.node.clone()).unwrap_or_default();
                let name = format!("bolt_force_{first}.csv");
                match file_dialog::save_csv(&name) {
                    None => {
                        status = Some(("已取消导出".to_string(), Tone::Neutral));
                    }
                    Some(path) => match std::fs::write(&path, csv.as_bytes()) {
                        Ok(_) => {
                            st.last_saved = path.display().to_string();
                            status = Some((
                                format!("已导出 {} 行 → {}", st.rows.len(), path.display()),
                                Tone::Ok,
                            ));
                        }
                        Err(e) => {
                            st.error = format!("写入失败：{e}");
                            status = Some(("导出失败".to_string(), Tone::Neutral));
                        }
                    },
                }
            }
        }
        if let Some((msg, tone)) = status {
            self.set_status(msg, tone);
        }
    }

    // ---------- 页 3：球扁钢等效角钢 ----------
    fn page_bulb(&mut self, ui: &mut egui::Ui) {
        let mut copied = false;
        let st = &mut self.bulb;
        let mode = match st.mode {
            1 => logic::CorrosionMode::Mooring,
            2 => logic::CorrosionMode::Berthing,
            _ => logic::CorrosionMode::None,
        };

        card(ui, (16.0, 14.0), |ui| {
            card_header(
                ui,
                "球扁钢规格",
                Some("按 CSR / BV 规则等效为角钢，例 HP200×10 → 高度 200、腹板厚度 10"),
                None,
            );
            ui.add_space(6.0);
            ui.columns(2, |cols| {
                labeled_field(&mut cols[0], "球扁钢高度 h'w（mm）", &mut st.h);
                labeled_field(&mut cols[1], "腹板厚度 t'w（mm）", &mut st.t);
            });
            ui.add_space(7.0);
            // 标签单独一行，与上面「球扁钢高度」标签落在同一条左对齐线；
            // 三个胶囊另起一行，与输入框左边缘对齐（原来挤成一行，标签和胶囊都找不到参照）
            ui.label(
                RichText::new("腐蚀扣除方式（作用于 t1 / t2）")
                    .size(12.0)
                    .color(pal().muted),
            );
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let modes = [
                    logic::CorrosionMode::None,
                    logic::CorrosionMode::Mooring,
                    logic::CorrosionMode::Berthing,
                ];
                for (i, m) in modes.into_iter().enumerate() {
                    if radio_chip(ui, m.label(), st.mode == i).clicked() {
                        st.mode = i;
                    }
                }
            });
        });

        ui.add_space(10.0);

        let hp = logic::parse_f64(&st.h);
        let tp = logic::parse_f64(&st.t);
        let res = match (hp, tp) {
            (Some(h), Some(t)) => logic::bulb_equivalent(h, t),
            _ => None,
        };
        let tf_net = res.and_then(|r| logic::plate_net(r.tf, mode));
        let tw_net = res.and_then(|r| logic::plate_net(r.tw, mode));
        let suffix = if mode == logic::CorrosionMode::None { "" } else { "（扣后）" };

        ui.columns(2, |cols| {
            card(&mut cols[0], (16.0, 14.0), |ui| {
                card_header(ui, "等效角钢参数", Some(mode.label()), None);
                ui.add_space(8.0);
                match res {
                    Some(r) => {
                        ui.columns(2, |c| {
                            metric_box(&mut c[0], "bf（翼板宽度 W）", logic::fmt2(r.bf), "mm", pal().text);
                            metric_box(&mut c[1], "H（hw + tf）", logic::fmt2(r.h), "mm", pal().text);
                        });
                        ui.add_space(8.0);
                        let net = |v: Option<logic::PlateResult>, ori: f64| {
                            v.map(|x| logic::fmt2(x.tnet))
                                .unwrap_or_else(|| logic::fmt2(ori))
                        };
                        ui.columns(2, |c| {
                            metric_box(
                                &mut c[0],
                                &format!("t1 翼板厚度{}", suffix),
                                net(tf_net, r.tf),
                                "mm",
                                pal().accent,
                            );
                            metric_box(
                                &mut c[1],
                                &format!("t2 腹板厚度{}", suffix),
                                net(tw_net, r.tw),
                                "mm",
                                pal().accent,
                            );
                        });
                        ui.add_space(7.0);
                        let cap = match (tf_net, tw_net) {
                            (Some(a), Some(b)) if mode != logic::CorrosionMode::None => format!(
                                "tf {} − {} ； tw {} − {}",
                                logic::fmt2(r.tf),
                                logic::fmt2(a.tc),
                                logic::fmt2(r.tw),
                                logic::fmt2(b.tc)
                            ),
                            _ => format!(
                                "tf {} ； tw {}",
                                logic::fmt2(r.tf),
                                logic::fmt2(r.tw)
                            ),
                        };
                        ui.label(RichText::new(cap).size(11.0).color(pal().faint));
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new(format!(
                                "hw = {} mm    α = {:.4}",
                                logic::fmt2(r.hw),
                                r.alpha
                            ))
                            .size(12.0)
                            .color(pal().muted),
                        );
                        if r.tf <= 0.0 || r.hw <= 0.0 {
                            ui.allocate_exact_size(vec2(2.0, 4.0), Sense::hover());
                            ui.label(
                                RichText::new("高度过小，等效翼板厚度非正，请核对规格")
                                    .size(11.5)
                                    .color(pal().accent),
                            );
                        }
                        ui.add_space(8.0);
                        if secondary_button(ui, "复制结果").clicked() {
                            let line = |name: &str, ori: f64, v: Option<logic::PlateResult>| {
                                match v {
                                    Some(x) if mode != logic::CorrosionMode::None => format!(
                                        "{} = {} → {} mm（扣 {}）",
                                        name,
                                        logic::fmt2(ori),
                                        logic::fmt2(x.tnet),
                                        logic::fmt2(x.tc)
                                    ),
                                    _ => format!("{} = {} mm", name, logic::fmt2(ori)),
                                }
                            };
                            copy_text(
                                ui,
                                format!(
                                    "球扁钢 HP{}×{} → 等效角钢（{}）\nbf(W)    = {} mm\n{}\n{}\nH(hw+tf) = {} mm\nhw       = {} mm\nα        = {:.4}",
                                    logic::fmt2(r.h_prime),
                                    logic::fmt2(r.t_prime),
                                    mode.label(),
                                    logic::fmt2(r.bf),
                                    line("tf(t1)   ", r.tf, tf_net),
                                    line("tw(t2)   ", r.tw, tw_net),
                                    logic::fmt2(r.h),
                                    logic::fmt2(r.hw),
                                    r.alpha
                                ),
                            );
                            copied = true;
                        }
                    }
                    None => {
                        ui.label(
                            RichText::new("请输入有效的高度与腹板厚度")
                                .size(12.5)
                                .color(pal().faint),
                        );
                    }
                }
            });

            card(&mut cols[1], (16.0, 14.0), |ui| {
                card_header(ui, "换算公式", Some("IACS CSR · BV NR467"), None);
                ui.add_space(10.0);
                formula_line(ui, "hw", "h'w − h'w / 9.2 + 2");
                formula_line(ui, "tf", "h'w / 9.2 − 2");
                formula_line(ui, "tw", "t'w");
                formula_line(ui, "bf", "α × (t'w + h'w / 6.7 − 2)");
                formula_line(ui, "α", "1.1 + ((120 − h'w)/3000)²");
                formula_line(ui, "", "h'w > 120 时 α = 1.0");
                ui.add_space(6.0);
                ui.label(
                    RichText::new("H = hw + tf；α 为小规格球扁钢的翼板宽度扩大系数。")
                        .size(11.5)
                        .color(pal().faint),
                );
                ui.allocate_exact_size(vec2(2.0, 4.0), Sense::hover());
                ui.label(
                    RichText::new(format!("t1 / t2 扣除规则：{}", corrosion_rule_short(mode)))
                        .size(11.0)
                        .color(pal().faint),
                );
            });
        });

        ui.add_space(10.0);

        card(ui, (16.0, 10.0), |ui| {
            card_header(
                ui,
                "截面示意",
                Some("左：球扁钢    右：等效角钢（几何尺寸按比例，厚度见上方 t1 / t2）"),
                None,
            );
            ui.add_space(2.0);
            draw_bulb_diagram(ui, res);
        });

        if copied {
            self.set_status("等效角钢参数已复制到剪贴板", Tone::Ok);
        } else if res.is_none() && !(st.h.trim().is_empty() && st.t.trim().is_empty()) {
            self.set_status("高度与腹板厚度需为大于 0 的数字", Tone::Neutral);
        }
    }

    // ---------- 页 4：线型坐标提取 ----------
    fn page_lines(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mode = self.lines.mode;
        let mut status: Option<(String, Tone)> = None;
        let mut dialog: Option<(String, String)> = None;
        let mut do_convert = std::mem::take(&mut self.lines.pending_convert);
        let mut do_copy = std::mem::take(&mut self.lines.pending_copy);
        let mut do_clear = false;
        let mut do_sample = false;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (i, title) in LINE_MODES.iter().enumerate() {
                if tab_button(ui, title, mode == i).clicked() && mode != i {
                    self.lines.mode = i;
                    status = Some(("就绪".to_string(), Tone::Ok));
                }
            }
        });
        ui.add_space(10.0);

        let defs = line_fields(mode);

        card(ui, (16.0, 13.0), |ui| {
            card_header(ui, "坐标参数", Some(line_hint(mode)), None);
            ui.add_space(8.0);
            let tab = &mut self.lines.tabs[mode];
            ui.columns(3, |cols| {
                for i in 0..3 {
                    labeled_field(&mut cols[i], defs[i].label, &mut tab.fields[i]);
                }
            });
        });

        ui.add_space(10.0);

        // 高度分配：两块文本域固定高度、框内滚动，按钮与结果区常驻可见
        let remain = (ui.available_height() - 8.0).max(240.0);
        let chrome = 10.0 + 38.0 + 10.0 + 12.0 + 62.0;
        let space = (remain - chrome).max(250.0);
        let input_text_h = (space * 0.5 - 58.0).clamp(88.0, (space - 58.0 - 110.0).max(88.0));
        let result_text_h = (space - input_text_h - 58.0 - 58.0).max(76.0);

        card(ui, (16.0, 13.0), |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new("原始坐标文本").size(14.5).color(pal().text));
                    let pair = match mode {
                        0 => "X= / Y=",
                        1 => "Y= / Z=",
                        _ => "X= / Z=",
                    };
                    ui.label(
                        RichText::new(format!("每行一组 {pair}，表头、节点号等其他内容自动忽略"))
                            .size(12.0)
                            .color(pal().muted),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    let link = ui.add(
                        egui::Label::new(RichText::new("填充示例").size(12.0).color(pal().accent))
                            .sense(Sense::click()),
                    );
                    if link.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    do_sample = link.clicked();
                });
            });
            ui.add_space(8.0);
            let tab = &mut self.lines.tabs[mode];
            let ph = format!(
                "在此粘贴 PATRAN 端点坐标，每行一组 {}\n其他内容（表头、节点号、说明）会自动忽略",
                match mode {
                    0 => "X= / Y=",
                    1 => "Y= / Z=",
                    _ => "X= / Z=",
                }
            );
            text_area(ui, &mut tab.raw, input_text_h, false, &ph, "raw");
        });

        ui.add_space(10.0);

        ui.horizontal(|ui| {
            if primary_button(ui, "开始转换").clicked() {
                do_convert = true;
            }
            if secondary_button(ui, "复制结果").clicked() {
                do_copy = true;
            }
            if secondary_button(ui, "一键清空").clicked() {
                do_clear = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // 分开成两个 label：靠全角空格凑间距在换字体后会挤在一起
                ui.label(RichText::new("Ctrl+D 复制").size(11.5).color(pal().faint));
                ui.add_space(16.0);
                ui.label(RichText::new("Ctrl+Enter 转换").size(11.5).color(pal().faint));
            });
        });

        ui.add_space(10.0);

        card(ui, (16.0, 13.0), |ui| {
            let count = self.lines.tabs[mode].count;
            card_header(
                ui,
                "转换结果",
                None,
                Some(
                    RichText::new(format!("共 {} 个点", count))
                        .size(12.0)
                        .color(pal().muted)
                        .into(),
                ),
            );
            ui.add_space(8.0);
            let tab = &mut self.lines.tabs[mode];
            text_area(
                ui,
                &mut tab.result,
                result_text_h,
                true,
                "转换结果将显示在这里",
                "result",
            );
        });

        if do_sample {
            let sample = line_sample(mode);
            let tab = &mut self.lines.tabs[mode];
            if !tab.raw.is_empty() {
                tab.raw.push('\n');
            }
            tab.raw.push_str(sample);
            status = Some((
                "已填入示例数据，可直接点击“开始转换”试用".to_string(),
                Tone::Ok,
            ));
        }

        if do_clear {
            self.lines.tabs[mode] = LineTab::new(mode);
            status = Some(("已清空当前页".to_string(), Tone::Neutral));
        }

        if do_copy {
            let text = self.lines.tabs[mode].result.clone();
            if text.trim().is_empty() {
                dialog = Some(("提示".to_string(), "没有可复制的结果".to_string()));
            } else {
                let count = self.lines.tabs[mode].count;
                ctx.output_mut(|o| o.copied_text = text);
                status = Some((format!("结果已复制到剪贴板，共 {} 个点", count), Tone::Ok));
            }
        }

        if do_convert {
            let tab = &self.lines.tabs[mode];
            let mut nums = [0.0f64; 3];
            let mut int_v = 0i64;
            let mut texts: [String; 3] = Default::default();
            let mut invalid = false;

            for (i, def) in defs.iter().enumerate() {
                let raw = tab.fields[i].trim().to_string();
                match def.kind {
                    FieldKind::Float => match logic::parse_f64(&raw) {
                        Some(v) => nums[i] = v,
                        None => {
                            dialog = Some(("错误".to_string(), "请输入有效的数字".to_string()));
                            invalid = true;
                        }
                    },
                    FieldKind::Int => match logic::parse_int(&raw) {
                        Some(v) => int_v = v,
                        None => {
                            dialog = Some(("错误".to_string(), "请输入有效的数字".to_string()));
                            invalid = true;
                        }
                    },
                    FieldKind::Text => {
                        if raw.is_empty() {
                            let msg = if mode == 0 { "请输入自定义 Z 值" } else { "请输入自定义 Y 值" };
                            dialog = Some(("错误".to_string(), msg.to_string()));
                            invalid = true;
                        } else {
                            texts[i] = raw;
                        }
                    }
                }
            }

            if !invalid && tab.raw.trim().is_empty() {
                dialog = Some(("提示".to_string(), "请先粘贴原始坐标文本".to_string()));
                invalid = true;
            }

            if !invalid {
                let result = match mode {
                    0 => logic::convert_waterline(&tab.raw, nums[0], nums[1], &texts[2]),
                    1 => logic::convert_cross(&tab.raw, int_v, nums[1], nums[2]),
                    _ => logic::convert_longitudinal(&tab.raw, nums[0], nums[2], &texts[1]),
                };
                match result {
                    Ok(conv) => {
                        let count = conv.lines.len();
                        let skipped = conv.skipped;
                        let tab = &mut self.lines.tabs[mode];
                        tab.result = conv.lines.join(" ");
                        tab.count = count;
                        let mut msg = if skipped > 0 {
                            format!("转换完成，共 {} 个点（已忽略 {} 行非坐标内容）", count, skipped)
                        } else {
                            format!("转换完成，共 {} 个点", count)
                        };
                        if mode == 1 {
                            msg.push_str("，Y 已取半宽绝对值");
                        }
                        status = Some((msg, Tone::Ok));
                    }
                    Err(_) => {
                        let tab = &mut self.lines.tabs[mode];
                        tab.result.clear();
                        tab.count = 0;
                        let need = match mode {
                            0 => "X= 与 Y=",
                            1 => "Y= 与 Z=",
                            _ => "X= 与 Z=",
                        };
                        dialog = Some((
                            "未找到坐标".to_string(),
                            format!(
                                "文本里没有同时包含 {need} 的行，请检查粘贴内容，或点“填充示例”查看格式"
                            ),
                        ));
                    }
                }
            }
        }

        if let Some((text, tone)) = status {
            self.set_status(text, tone);
        }
        if let Some((title, message)) = dialog {
            self.error(&title, message);
        }
    }

    fn dialog(&mut self, ctx: &egui::Context) {
        let Some((title, message)) = self.dialog.clone() else {
            return;
        };
        let screen = ctx.screen_rect();
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("dim"),
        ))
        .rect_filled(screen, 0.0, pal().scrim);

        let mut close = false;
        egui::Window::new("dialog")
            .order(egui::Order::Tooltip)
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::none()
                    .fill(pane_fill())
                    .stroke(Stroke::new(1.0_f32, pal().border))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::symmetric(22.0, 18.0))
                    .shadow(egui::epaint::Shadow {
                        offset: vec2(0.0, 6.0),
                        blur: 18.0,
                        spread: 0.0,
                        color: if dark() {
                            Color32::from_black_alpha(120)
                        } else {
                            Color32::from_black_alpha(30)
                        },
                    }),
            )
            .show(ctx, |ui| {
                ui.set_width(300.0);
                ui.label(RichText::new(&title).size(15.0).color(pal().text));
                ui.add_space(8.0);
                ui.label(RichText::new(&message).size(13.5).color(pal().text));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        if primary_button(ui, "确定").clicked() {
                            close = true;
                        }
                    });
                });
            });

        if close
            || ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape))
        {
            self.dialog = None;
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // 云母透出需要 alpha=0 的清屏；未启用云母时保持不透明底色
        if mica() {
            [0.0, 0.0, 0.0, 0.0]
        } else {
            pal().bg.to_normalized_gamma_f32()
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 置顶：启动时按记忆恢复一次。命令只在切换时发，别每帧发（会不停重设 Z 序）。
        if !TOPMOST_INITED.swap(true, Ordering::Relaxed) && topmost() {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::WindowLevel::AlwaysOnTop,
            ));
            diag("topmost: 恢复置顶");
        }

        // 右键菜单刚关掉的头几帧：把被失焦清掉的焦点/选区补回来
        sel_keep_tick(ctx);

        // Ctrl+T：开关窗口置顶
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::T)) {
            let on = !topmost();
            set_topmost(ctx, on);
            let msg = format!("窗口置顶：{}", if on { "开" } else { "关" });
            self.switch_hint = msg.clone();
            self.switch_hint_at = ctx.input(|i| i.time);
            self.set_status(msg, Tone::Ok);
        }

        // 云母：winit 建窗与 App::new 之间有先后差，首帧枚举顶层窗口可能扑空，
        // 那一次失败不该判死刑——前 40 次机会里继续重试，成功后重设深色属性并重绘
        if !mica() {
            let n = MICA_TRIES.fetch_add(1, Ordering::Relaxed);
            if n < 40 && (n < 3 || n % 5 == 0) && mica_backdrop::try_apply(n == 0) {
                diag(&format!("mica: 第 {} 次重试成功，已启用", n));
                install_style(ctx);
                ctx.request_repaint();
            }
        } else {
            // 启用成功也没完：winit 真正 show 窗口、切换 DPI、系统主题刷新都可能把
            // DWMWA_SYSTEMBACKDROP_TYPE 冲回 Default(0)。丢了以后窗口只剩透明玻璃，
            // 后面的窗口会直接透出来（看着像"云母没了"），所以开头几十帧再补设几次。
            let f = MICA_KEEP.fetch_add(1, Ordering::Relaxed);
            if f < 90 && (f < 8 || f % 10 == 0) {
                mica_backdrop::set_dark(dark());
            }
        }

        // F10：循环切换背景材质模式（1..6），换到能生效的那一档，状态栏会显示当前模式
        if ctx.input(|i| i.key_pressed(egui::Key::F10)) {
            mica_backdrop::cycle_mode();
            MICA_TRIES.store(0, Ordering::Relaxed);
            MICA_KEEP.store(0, Ordering::Relaxed);
            let on = mica_backdrop::try_apply(true);
            install_style(ctx);
            let m = mica_backdrop::current_mode();
            diag(&format!("mica: 手动切到模式 {m}，透出={on}"));
            // 切完立刻落盘：下次启动直接用这一档
            save_settings();
            let msg = format!("背景模式 {m} · {}", if on { "半透明" } else { "不透明" });
            self.switch_hint = msg.clone();
            self.switch_hint_at = ctx.input(|i| i.time);
            self.set_status(msg, Tone::Ok);
            ctx.request_repaint();
        }

        // 系统「透明效果」开关随时会被切：关掉后 Mica 不再绘制，整窗扩展过的客户区
        // 就成了没有底色的一块黑玻璃（透明再打开也回不来）。所以每秒复查一次，
        // 关了就退回不透明窗口，重新打开就再启用一遍。
        if MICA_POLL.fetch_add(1, Ordering::Relaxed) % 60 == 0 {
            match mica_backdrop::transparency_on() {
                Some(false) if mica() => {
                    mica_backdrop::teardown();
                    diag("mica: 系统透明效果已关闭，退回不透明");
                    install_style(ctx);
                    ctx.request_repaint();
                }
                Some(true) if !mica() => {
                    MICA_TRIES.store(0, Ordering::Relaxed);
                    if mica_backdrop::try_apply(true) {
                        MICA_KEEP.store(0, Ordering::Relaxed);
                        diag("mica: 系统透明效果已恢复，重新启用云母");
                        install_style(ctx);
                        ctx.request_repaint();
                    }
                }
                _ => {}
            }
        }

        // 跟随系统时每 0.8 秒自唤醒一次：窗口空闲不会重绘，没有帧就读不到系统改色
        if theme_mode() == ThemeMode::System {
            ctx.request_repaint_after(std::time::Duration::from_millis(800));
        }

        // 系统主题可能随时变（跟随系统模式），变了就重排配色
        let want_dark = resolve_dark(ctx);
        if want_dark != dark() {
            DARK_UI.store(want_dark, Ordering::Relaxed);
            mica_backdrop::set_dark(want_dark);
            apply_theme_pref(ctx, want_dark);
            install_style(ctx);
            ctx.request_repaint();
        }
        // egui 的当前 theme 必须和我们排的深浅一致：系统那堆颜色开关一动，
        // winit 可能报 ThemeChanged，egui 就会自己换 theme；不一致时马上掰回来。
        let want_theme = if dark() {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        if ctx.theme() != want_theme {
            apply_theme_pref(ctx, dark());
            install_style(ctx);
            ctx.request_repaint();
        } else if ctx.style().visuals.override_text_color != Some(pal().text) {
            // style 被谁重置过（egui 换 theme、系统主题事件）就补齐，
            // 不然输入框里的字会跟底色一个色，必须手动切一次深浅才回来
            install_style(ctx);
            ctx.request_repaint();
        }

        // 首帧：窗口按 1.15 倍排好，若显示器可用区域不够就收一次，避免底边跑到屏幕外
        if !self.fitted {
            self.fitted = true;
            // 首帧的 pixels_per_point 往往还没拿到显示器真实 DPI（Windows 150%/200% 时尤其明显），
            // 字体度量与行高是错的，表现为文字被裁、上下不居中。拿到 ppp 后重设一次缩放并重排。
            let base = zoom_factor();
            fit_window_to_monitor(ctx, false, base);
            self.native_ppp = ctx
                .input(|i| i.viewport().native_pixels_per_point)
                .unwrap_or(0.0);
            ctx.request_repaint();
        } else {
            // 运行中 DPI 变化（把窗口拖到另一块屏、或改 Windows 缩放比例）：开关打开时按新屏幕重算一次。
            // 只看 native_pixels_per_point：界面缩放滑块改的是 zoom，不会误触发这个分支。
            let native_now = ctx
                .input(|i| i.viewport().native_pixels_per_point)
                .unwrap_or(self.native_ppp);
            if self.native_ppp > 0.0 && (native_now - self.native_ppp).abs() > 0.02 {
                self.native_ppp = native_now;
                if dpi_follow() {
                    let base = zoom_factor();
                    fit_window_to_monitor(ctx, true, base);
                    diag(&format!("dpi: 运行中 DPI 变化 -> native={native_now:.2}，已重设窗口"));
                    self.set_status(
                        format!("DPI 变化：已按 {native_now:.2}x 屏幕重设窗口"),
                        Tone::Ok,
                    );
                    ctx.request_repaint();
                }
            }
        }
        let mut jump: Option<usize> = None;
        // 界面缩放的快捷键：Ctrl+加号放大 / Ctrl+减号缩小 / Ctrl+0 回到 100%
        let mut scale_step: Option<i32> = None;
        ctx.input_mut(|i| {
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::Num1) {
                jump = Some(0);
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::Num2) {
                jump = Some(1);
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::Num3) {
                jump = Some(2);
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::Num4) {
                jump = Some(3);
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::Num5) {
                jump = Some(4);
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::Num6) {
                jump = Some(5);
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::Enter) {
                self.lines.pending_convert = true;
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::D) {
                self.lines.pending_copy = true;
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::Plus)
                || i.consume_key(
                    egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
                    egui::Key::Plus,
                )
            {
                scale_step = Some(1);
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::Minus) {
                scale_step = Some(-1);
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::Num0) {
                scale_step = Some(0);
            }
        });
        if let Some(step) = scale_step {
            let next = match step {
                0 => SCALE_DEFAULT_PCT,
                1 => (self.scale_edit + SCALE_STEP_PCT).min(SCALE_MAX_PCT),
                _ => self.scale_edit
                    .saturating_sub(SCALE_STEP_PCT)
                    .max(SCALE_MIN_PCT),
            };
            if next != self.scale_edit || step == 0 {
                self.scale_edit = next;
                self.apply_scale(ctx);
            }
        }
        if let Some(p) = jump {
            if p != self.page {
                self.page = p;
                sel_keep_clear();
                self.set_status("就绪", Tone::Ok);
            }
        }

        self.sidebar(ctx);
        self.status_bar(ctx);

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(bg_fill()).inner_margin(Margin {
                left: 16.0,
                right: 14.0,
                top: 14.0,
                bottom: 10.0,
            }))
            .show(ctx, |ui| {
                self.page_header(ui);
                ui.add_space(14.0);

                let page = self.page;
                ui.scope(|ui| {
                    let st = ui.style_mut();
                    st.spacing.scroll.floating = false;
                    st.spacing.scroll.foreground_color = false;
                    st.spacing.scroll.bar_width = 9.0;
                    st.spacing.scroll.bar_inner_margin = 3.0;
                    st.spacing.scroll.bar_outer_margin = 2.0;
                    st.visuals.widgets.inactive.bg_fill = pal().scroll_handle;
                    st.visuals.widgets.hovered.bg_fill = pal().scroll_handle_hover;
                    st.visuals.widgets.active.bg_fill = pal().scroll_handle_hover;

                    // 内容区够宽时和原来一样只用纵向滚动；窄到两列卡片会互相压上去的时候
                    // （窗口拖得比最小尺寸还窄、或界面放大后屏幕装不下）才切成双向滚动并保住最小宽度
                    let narrow = ui.available_width() - 14.0 < PAGE_MIN_WIDTH;
                    let mut scroll = if narrow {
                        egui::ScrollArea::both()
                    } else {
                        egui::ScrollArea::vertical()
                    };
                    scroll
                        .id_salt("page_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if narrow {
                                ui.set_min_width(PAGE_MIN_WIDTH);
                            }
                            match page {
                                0 => self.page_lines(ui, ctx),
                                1 => self.page_bulb(ui),
                                2 => self.page_plate(ui),
                                3 => self.page_force(ui),
                                4 => self.page_bolts(ui),
                                _ => self.page_bolt_force(ui),
                            }
                        });
                });
            });

        self.dialog(ctx);
        self.draw_dividers(ctx);
    }
}

// ==================== 字体与样式 ====================
/// 系统字体候选。按顺序探测，第一个能解析成功的就用它。
struct FontCand {
    path: &'static str,
    /// .ttc 字体集合里的第几个 face（.ttf 恒为 0）
    index: u32,
}

const WIN_FONTS: &[FontCand] = &[
    FontCand { path: r"C:\Windows\Fonts\msyh.ttc", index: 0 },   // 微软雅黑（Vista 起自带）
    FontCand { path: r"C:\Windows\Fonts\msyh.ttf", index: 0 },   // 老版单文件雅黑
    FontCand { path: r"C:\Windows\Fonts\Deng.ttf", index: 0 },   // 等线（Win10 起）
    FontCand { path: r"C:\Windows\Fonts\simhei.ttf", index: 0 }, // 黑体
    FontCand { path: r"C:\Windows\Fonts\simsun.ttc", index: 0 }, // 宋体（最后兜底）
];

const UNIX_FONTS: &[FontCand] = &[
    FontCand { path: "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", index: 2 }, // SC
    FontCand { path: "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", index: 0 },
    FontCand { path: "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", index: 0 },
    FontCand { path: "/usr/share/fonts/truetype/arphic/uming.ttc", index: 0 },
];

fn font_candidates() -> &'static [FontCand] {
    if cfg!(windows) { WIN_FONTS } else { UNIX_FONTS }
}

/// 读字体文件并确认能解析：epaint 解析失败会直接 panic，所以先自己试一遍。
fn load_font_file(path: &str, index: u32) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 1024 {
        return None;
    }
    ab_glyph::FontVec::try_from_vec_and_index(bytes.clone(), index).ok()?;
    Some(bytes)
}

/// `SHIPFEA_FONT=路径[#face索引]` 指定的字体，优先级最高
fn pick_env_font() -> Option<(String, Vec<u8>, u32)> {
    let spec = std::env::var_os("SHIPFEA_FONT")?;
    let spec = spec.to_string_lossy().to_string();
    let (path, index) = match spec.rsplit_once('#') {
        Some((p, i)) => (p.to_string(), i.parse::<u32>().unwrap_or(0)),
        None => (spec, 0),
    };
    match load_font_file(&path, index) {
        Some(bytes) => Some((path, bytes, index)),
        None => {
            diag(&format!("font: 指定的字体不可用，已忽略 -> {path}"));
            None
        }
    }
}

/// 系统自带的中文字体，作为子集缺字时的补字来源
fn pick_system_font() -> Option<(String, Vec<u8>, u32)> {
    for c in font_candidates() {
        if let Some(bytes) = load_font_file(c.path, c.index) {
            return Some((c.path.to_string(), bytes, c.index));
        }
    }
    None
}

/// 整体缩放系数：基底 1.15 × 用户缩放百分比，可由 SHIPFEA_ZOOM 覆盖
fn zoom_factor() -> f32 {
    let mut zoom = ZOOM_DEFAULT * (ui_scale_pct() as f32 / 100.0);
    if let Some(z) = std::env::var_os("SHIPFEA_ZOOM") {
        if let Ok(z) = z.to_string_lossy().trim().parse::<f32>() {
            if (0.5..=3.0).contains(&z) {
                zoom = z;
            }
        }
    }
    zoom
}

/// 按显示器可用区域给窗口定尺寸。
/// monitor_size 是物理像素，InnerSize 要的是逻辑点（含 zoom）：直接拿物理值去比，
/// 150%/200% 缩放下会算出一个比屏幕还大的"可用区域"，窗口底边跑到屏幕外。
/// 最小尺寸同时按可用区域收一下，否则界面放大后（逻辑点意义上的屏幕变小）最小尺寸会把窗口顶出屏幕。
fn fit_window_to_monitor(ctx: &egui::Context, force: bool, base_zoom: f32) {
    let Some(ms) = ctx.input(|i| i.viewport().monitor_size) else {
        return;
    };
    let native = ctx
        .input(|i| i.viewport().native_pixels_per_point)
        .unwrap_or_else(|| ctx.pixels_per_point() / base_zoom.max(0.1))
        .max(0.5);
    // 高缩放大屏上先把 zoom 压到放得下，再按新 zoom 折出逻辑尺寸
    let z = zoom_for_screen(ms.y, native, base_zoom);
    ctx.set_zoom_factor(z);
    install_style(ctx);
    let ppp = (native * z).max(0.5);
    // monitor_size 已按系统缩放折算过（Windows 4K 200% 下报的是 1920×1080 这种逻辑值），
    // 这里只能再除 zoom；早先又除了 native，窗口被压小 native 倍，4K 上只剩半屏高
    let ms_pt = vec2(ms.x / z.max(0.1), ms.y / z.max(0.1));
    // 余量按物理像素扣（任务栏 ~48、窗口边框留 16），再折成逻辑点：
    // 高 DPI 下固定扣逻辑点会把可用区域吃得过多，窗口被压得莫名小
    let avail = vec2(
        (ms_pt.x - 16.0 / ppp).max(320.0),
        (ms_pt.y - 48.0 / ppp).max(240.0),
    );
    let min_now = vec2(
        MIN_WINDOW_SIZE[0].min(avail.x).max(320.0),
        MIN_WINDOW_SIZE[1].min(avail.y).max(240.0),
    );
    ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(min_now));
    // 高度：屏幕够高时给到可用区域的 86%（4K 上 1050 只占半屏，窗口显小），
    // 屏幕矮时按可用高度收窄。2K / 1080P 上 86% 基本还是 1050，观感与之前一致。
    let want_y = avail
        .y
        .min((avail.y * 0.86).max(WINDOW_SIZE[1]))
        .max(min_now.y);
    // 宽度跟着高度走一点，保持设计稿约 1.2 的宽高比，4K 上不会变成竖条形
    let want = vec2(
        avail.x
            .min((want_y * 1.15).max(WINDOW_SIZE[0]))
            .min(1700.0)
            .max(min_now.x),
        want_y,
    );
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(want));
    diag(&format!(
        "window: 显示器 {ms:?}（native={native:.2}，zoom={z:.2} → {ms_pt:?} 逻辑），可用 {avail:?}，窗口设为 {want:?}，最小 {min_now:?}{}",
        if force { "（强制重设）" } else { "" }
    ));
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut order: Vec<String> = Vec::new();

    // 1) 内嵌的思源黑体子集：界面观感统一，不随系统字体版本变化
    fonts.font_data.insert(
        "shipfea".to_owned(),
        egui::FontData::from_static(UI_FONT).into(),
    );
    order.push("shipfea".to_owned());

    // 2) SHIPFEA_FONT 指定的字体：用户想换字体时排最前
    let mut env_font = None;
    if let Some((path, bytes, index)) = pick_env_font() {
        let mut data = egui::FontData::from_owned(bytes);
        data.index = index;
        fonts.font_data.insert("custom".to_owned(), data.into());
        order.insert(0, "custom".to_owned());
        env_font = Some(format!("{path}#{index}"));
    }

    // 3) 系统自带中文字体：补内嵌子集里没有的生僻字
    let mut sys_font = None;
    if let Some((path, bytes, index)) = pick_system_font() {
        let mut data = egui::FontData::from_owned(bytes);
        data.index = index;
        fonts.font_data.insert("sys".to_owned(), data.into());
        order.push("sys".to_owned());
        sys_font = Some(format!("{path}#{index}"));
    }

    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        for (i, name) in order.iter().enumerate() {
            list.insert(i.min(list.len()), name.clone());
        }
    }
    if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
        // 数字也统一用思源：等宽族同样以 shipfea 打头，不再让 Hack 与中文字形混排
        // （两套字形并排时数字会显宽扁、0 的圈口不一致，看着累）；Hack 留作子集缺字的兜底
        let rest: Vec<String> = list.iter().filter(|n| !order.contains(*n)).cloned().collect();
        let mut new_list = order.clone();
        new_list.extend(rest);
        *list = new_list;
    }
    ctx.set_fonts(fonts);

    // 整体缩放：默认 1.15，正文 14 pt 视觉约 16 pt，字形也按更大像素光栅化（更锐）
    let zoom = zoom_factor();
    ctx.set_zoom_factor(zoom);
    diag(&format!(
        "font: 思源黑体子集{}，系统补字={}，用户指定={}",
        if order.first().map(|s| s == "custom").unwrap_or(false) { "(被替换)" } else { "" },
        sys_font.as_deref().unwrap_or("无"),
        env_font.as_deref().unwrap_or("无"),
    ));
    diag(&format!("ui: zoom={zoom}"));
}

fn radio_chip(ui: &mut egui::Ui, label: &str, selected: bool) -> Response {
    let font = FontId::new(13.0, FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), pal().text);
    let w = galley.size().x + 46.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 32.0), Sense::click());
    let hovered = resp.hovered();

    let (fill, stroke, fg) = if selected {
        (pal().accent_light, Stroke::new(1.2_f32, pal().accent), pal().accent)
    } else if hovered {
        (pal().hover, Stroke::new(1.0_f32, pal().accent), pal().muted)
    } else {
        (card_fill(), Stroke::new(1.0_f32, pal().border), pal().muted)
    };

    let p = ui.painter();
    p.rect(rect, Rounding::same(16.0), fill, stroke);
    let c = pos2(rect.left() + 17.0, rect.center().y);
    if selected {
        p.circle_filled(c, 5.0, pal().accent);
        p.circle_filled(c, 2.0, Color32::WHITE);
    } else {
        p.circle_stroke(c, 5.0, Stroke::new(1.0_f32, pal().border));
    }
    p.text(
        pos2(rect.left() + 30.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn corrosion_rule_short(mode: logic::CorrosionMode) -> &'static str {
    match mode {
        logic::CorrosionMode::None => "不扣除，净板厚即原始板厚",
        logic::CorrosionMode::Mooring => "t ≤ 10 → t_c 1.5；t > 10 → 0.1t + 0.5（≤ 3.2）",
        logic::CorrosionMode::Berthing => "直接扣除 2 mm",
    }
}


/// 螺栓规格表（数据行自绘，表头浅底）
/// 错误/警告文字：深色下用亮红，浅色下用深红，两边都压得住
fn warn_color() -> Color32 {
    if dark() {
        Color32::from_rgb(0xF2, 0x87, 0x87)
    } else {
        Color32::from_rgb(0xC0, 0x39, 0x2B)
    }
}

/// 螺栓力表格的列标题
fn bolt_head(ui: &mut egui::Ui, text: &str, width: f32) {
    ui.allocate_ui_with_layout(
        vec2(width, 16.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(RichText::new(text).size(11.5).color(pal().muted));
        },
    );
}

/// 螺栓力表格的可编辑单元：和主输入框同一套边框/底色，聚焦时描边变蓝
fn bolt_cell(
    ui: &mut egui::Ui,
    value: &mut String,
    width: f32,
    salt: &'static str,
    row: usize,
) -> Response {
    let id = ui.make_persistent_id(("bolt_cell", salt, row));
    let focused = ui.memory(|m| m.has_focus(id));
    let stroke = if focused {
        Stroke::new(1.5_f32, pal().accent)
    } else {
        Stroke::new(1.0_f32, pal().field_border)
    };
    let w = width.max(56.0);
    // 先占住格子并把边框画在下面，再把输入框放进这块矩形里：
    // 用 put 定位，TextEdit 的点击区域才和看得见的框完全重合
    let (rect, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
    ui.painter()
        .rect(rect, Rounding::same(6.0), field_fill(), stroke);
    ui.put(
        rect.shrink2(vec2(6.0, 3.0)),
        egui::TextEdit::singleline(value)
            .id(id)
            .frame(false)
            .font(TextStyle::Monospace)
            .desired_width(f32::INFINITY)
            .margin(Margin::ZERO)
            .vertical_align(Align::Center),
    )
}

/// 「填充示例」用的数据：和用户 Excel 复制出来的形态一致（制表符分隔、带表头）
fn bolt_sample() -> &'static str {
    "No.\tRi(kN)\tFxi(kN)\tFyi(kN)\n\
     1\t18.2\t-29.0\t-38.5\n\
     2\t22.5\t-29.0\t-38.5\n\
     3\t51.8\t-29.0\t-38.5\n\
     4\t56.2\t-29.0\t-38.5\n\
     5\t50.7\t-29.0\t-38.5\n\
     6\t55.0\t-29.0\t-38.5\n\
     7\t38.0\t-29.0\t-38.5\n\
     8\t42.3\t-29.0\t-38.5\n\
     9\t36.8\t-29.0\t-38.5\n\
     10\t41.2\t-29.0\t-38.5\n\
     11\t22.9\t-29.0\t-38.5\n\
     12\t27.3\t-29.0\t-38.5\n\
     13\t19.8\t-29.0\t-38.5\n\
     14\t24.2\t-29.0\t-38.5\n\
     15\t-2.9\t-29.0\t-38.5\n\
     16\t16.8\t-29.0\t-38.5\n"
}

fn bolt_table(ui: &mut egui::Ui, start: usize, end: usize) {
    let rows = &BOLTS[start..end];
    let w = ui.available_width();
    let cols = [w * 0.22, w * 0.22, w * 0.28, w * 0.28];
    let hdr_h = 30.0;
    let row_h = 24.0;
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(w, hdr_h + row_h * rows.len() as f32),
        Sense::hover(),
    );

    let p = ui.painter();
    p.rect_filled(
        Rect::from_min_size(rect.min, Vec2::new(w, hdr_h)),
        Rounding::same(6.0),
        field_fill(),
    );

    let mut xs = [0.0_f32; 4];
    let mut acc = rect.left();
    for i in 0..4 {
        xs[i] = acc + cols[i] * 0.5;
        acc += cols[i];
    }

    let hfont = FontId::new(11.5, FontFamily::Proportional);
    let heads = ["螺栓直径", "螺距 p", "有效直径 de", "有效面积 Ae"];
    for i in 0..4 {
        p.text(
            pos2(xs[i], rect.top() + hdr_h * 0.5),
            Align2::CENTER_CENTER,
            heads[i],
            hfont.clone(),
            pal().muted,
        );
    }

    let font = FontId::new(12.5, FontFamily::Monospace);
    let line_color = pal().border;
    for (r, b) in rows.iter().enumerate() {
        let y = rect.top() + hdr_h + row_h * r as f32;
        if r > 0 {
            p.line_segment(
                [pos2(rect.left() + 4.0, y), pos2(rect.right() - 4.0, y)],
                Stroke::new(1.0_f32, line_color),
            );
        }
        let cy = y + row_h * 0.5;
        p.text(
            pos2(xs[0], cy),
            Align2::CENTER_CENTER,
            format!("{}", b.0 as i32),
            font.clone(),
            pal().text,
        );
        p.text(
            pos2(xs[1], cy),
            Align2::CENTER_CENTER,
            format!("{:.1}", b.1),
            font.clone(),
            pal().muted,
        );
        p.text(
            pos2(xs[2], cy),
            Align2::CENTER_CENTER,
            format!("{:.2}", b.2),
            font.clone(),
            pal().text,
        );
        p.text(
            pos2(xs[3], cy),
            Align2::CENTER_CENTER,
            format!("{}", b.3),
            font.clone(),
            pal().text,
        );
    }
}

fn card(ui: &mut egui::Ui, pad: (f32, f32), add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(card_fill())
        .stroke(Stroke::new(1.0_f32, pal().border))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::symmetric(pad.0, pad.1))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn card_header(
    ui: &mut egui::Ui,
    title: &str,
    hint: Option<&str>,
    right: Option<egui::WidgetText>,
) -> Response {
    let title_label = |ui: &mut egui::Ui| {
        ui.label(RichText::new(title).size(14.5).color(pal().text));
        if let Some(hint) = hint {
            // 窄窗口（或界面放大）时说明会被截断，而不是压到右端那一段上
            ui.add(
                egui::Label::new(RichText::new(hint).size(12.0).color(pal().muted))
                    .truncate(),
            );
        }
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if let Some(right) = right {
            // 右端项先贴右侧排好，剩下的宽度才给标题和说明：顺序反了文字会叠在一起
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(right);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| title_label(ui));
            });
        } else {
            title_label(ui);
        }
    })
    .response
}

fn tab_button(ui: &mut egui::Ui, text: &str, selected: bool) -> Response {
    let font = FontId::new(14.0, FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), pal().text);
    let size = Vec2::new(galley.size().x + 44.0, 36.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());

    let (fill, stroke, color) = if selected {
        (card_fill(), Stroke::new(1.0_f32, pal().border), pal().accent)
    } else if response.hovered() {
        (pal().hover, Stroke::NONE, pal().text)
    } else {
        (Color32::TRANSPARENT, Stroke::NONE, pal().muted)
    };

    if fill != Color32::TRANSPARENT {
        ui.painter().rect(rect, Rounding::same(9.0), fill, stroke);
    }
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, text, font, color);
    if selected {
        let y = rect.bottom() - 6.0;
        ui.painter().line_segment(
            [
                pos2(rect.center().x - 10.0, y),
                pos2(rect.center().x + 10.0, y),
            ],
            Stroke::new(2.0_f32, pal().accent),
        );
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// 界面缩放滑块：外观照豆包输入法那一根——粗一点的圆头轨道 + 已选段填主题蓝
/// + 一排刻度点 + 白色圆手柄（带浅影）+ 两端 A 小 A 大。
/// 拖动时按 10% 吸附，数值实时跟着变；是否应用由调用方在松手（drag_stopped）时决定。
fn scale_slider(ui: &mut egui::Ui, pct: &mut u32, width: f32) -> Response {
    // 高度比"轨道 + 两端 A"实际用到的 48 多留 12：bottom_up 布局里分配的空隙会被 item_spacing 吃掉，
    // 这部分空白留在滑块矩形内部，保证 A 不会贴到下面的主题开关
    let h = 42.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, h), Sense::click_and_drag());
    let track_y = rect.top() + 13.0;
    let knob_r = 10.5;
    let usable = (width - knob_r * 2.0).max(1.0);
    let span = (SCALE_MAX_PCT - SCALE_MIN_PCT) as f32;
    let t = ((*pct).clamp(SCALE_MIN_PCT, SCALE_MAX_PCT) as f32 - SCALE_MIN_PCT as f32) / span;
    let kx = rect.left() + knob_r + t * usable;

    let p = ui.painter();
    // 轨道：细线一根，两端各嵌一个端点圆（豆包那根就是圆点包在轨道里）
    let track_h = 6.0;
    let track = Rect::from_min_max(
        pos2(rect.left() + knob_r - 3.5, track_y - track_h / 2.0),
        pos2(rect.right() - knob_r + 3.5, track_y + track_h / 2.0),
    );
    p.rect_filled(track, Rounding::same(track_h / 2.0), pal().slider_track);
    // 中间等距的 4 个刻度点
    for i in 1..5 {
        let x = rect.left() + knob_r + (i as f32 / 5.0) * usable;
        p.circle_filled(pos2(x, track_y), 1.2, pal().slider_tick);
    }
    // 已选段：左端点圆到手柄，填主题蓝
    let filled = Rect::from_min_max(track.min, pos2(kx, track.max.y));
    if filled.width() > 1.0 {
        p.rect_filled(filled, Rounding::same(track_h / 2.0), pal().accent);
    }
    // 两端的端点圆：左端被蓝色段包住（用深一点的蓝），右端是灰点
    p.circle_filled(pos2(track.min.x + 3.0, track_y), 3.6, pal().accent_dark);
    p.circle_filled(pos2(track.max.x - 3.0, track_y), 3.6, pal().slider_tick);
    // 手柄：一层浅影 + 白底描边的圆，压在填充与底色交界处
    p.circle_filled(
        pos2(kx, track_y + 2.0),
        knob_r + 0.5,
        Color32::from_black_alpha(20),
    );
    p.circle(
        pos2(kx, track_y),
        knob_r,
        pal().slider_knob,
        Stroke::new(1.0_f32, pal().slider_knob_stroke),
    );
    // 两端：A 小 / A 大，与轨道左右端点对齐
    p.text(
        pos2(rect.left() + 1.0, track_y + 16.0),
        Align2::LEFT_CENTER,
        "A",
        FontId::new(11.5, FontFamily::Proportional),
        pal().muted,
    );
    p.text(
        pos2(rect.right() - 1.0, track_y + 16.0),
        Align2::RIGHT_CENTER,
        "A",
        FontId::new(13.5, FontFamily::Proportional),
        pal().muted,
    );

    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let rel = ((pos.x - rect.left() - knob_r) / usable).clamp(0.0, 1.0);
            let raw = SCALE_MIN_PCT as f32 + rel * span;
            let step = SCALE_STEP_PCT as f32;
            let snapped = (((raw / step).round() * step) as u32)
                .clamp(SCALE_MIN_PCT, SCALE_MAX_PCT);
            if snapped != *pct {
                *pct = snapped;
            }
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// 主题三段切换：浅色 / 深色 / 跟随系统，返回被点中的模式
fn theme_switch(ui: &mut egui::Ui, cur: ThemeMode) -> Option<ThemeMode> {
    let segs = [
        (ThemeMode::Light, "浅色", 1.0_f32),
        (ThemeMode::Dark, "深色", 1.0_f32),
        (ThemeMode::System, "跟随系统", 1.7_f32),
    ];
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(182.0, 30.0), Sense::click());
    let p = ui.painter();
    p.rect(
        rect,
        Rounding::same(8.0),
        field_fill(),
        Stroke::new(1.0_f32, pal().field_border),
    );
    let total: f32 = segs.iter().map(|s| s.2).sum();
    let inner = rect.width() - 6.0;
    let mut x = rect.left() + 3.0;
    let mut picked = None;
    let pointer = ui.ctx().pointer_interact_pos();
    for (mode, label, w) in segs {
        let sw = inner * w / total;
        let seg = Rect::from_min_size(pos2(x, rect.top() + 3.0), vec2(sw - 2.0, rect.height() - 6.0));
        let on = mode == cur;
        if on {
            p.rect(seg, Rounding::same(6.0), pal().accent_light, Stroke::NONE);
        }
        p.text(
            seg.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::new(11.5, FontFamily::Proportional),
            if on { pal().accent } else { pal().muted },
        );
        if resp.clicked() {
            if let Some(pos) = pointer {
                if seg.contains(pos) {
                    picked = Some(mode);
                }
            }
        }
        x += sw;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    picked
}

/// 侧栏用的小开关：30×16，开=主题蓝轨道 + 右侧白点
fn small_toggle(ui: &mut egui::Ui, on: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 16.0), Sense::click());
    let p = ui.painter();
    let track = if on { pal().accent } else { pal().border };
    p.rect_filled(rect, Rounding::same(8.0), track);
    let r = 6.0;
    let cx = if on {
        rect.right() - r - 2.0
    } else {
        rect.left() + r + 2.0
    };
    p.circle_filled(pos2(cx, rect.center().y), r, Color32::WHITE);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn chip(ui: &mut egui::Ui, text: &str) -> bool {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        FontId::new(12.0, FontFamily::Proportional),
        pal().text,
    );
    let size = Vec2::new(galley.size().x + 20.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (fill, stroke, color) = if resp.hovered() {
        (pal().accent_light, Stroke::new(1.0_f32, pal().accent), pal().accent)
    } else {
        (field_fill(), Stroke::new(1.0_f32, pal().field_border), pal().muted)
    };
    ui.painter().rect(rect, Rounding::same(7.0), fill, stroke);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::new(12.0, FontFamily::Proportional),
        color,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// 固定尺寸扁平按钮：自己绘制，避免 Button 在不同布局/平台上被拉伸或高度不一致
fn flat_button(ui: &mut egui::Ui, text: &str, primary: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(112.0, 38.0), Sense::click());
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();
    let (fill, stroke, fg) = if primary {
        (
            if hovered || pressed { pal().accent_dark } else { pal().accent },
            Stroke::NONE,
            Color32::WHITE,
        )
    } else if pressed {
        (pal().accent_light, Stroke::new(1.0_f32, pal().accent), pal().accent_dark)
    } else if hovered {
        (pal().hover, Stroke::new(1.0_f32, pal().accent), pal().accent_dark)
    } else {
        (card_fill(), Stroke::new(1.0_f32, pal().border), pal().accent)
    };

    let p = ui.painter();
    p.rect(rect, Rounding::same(9.0), fill, stroke);
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::new(14.0, FontFamily::Proportional),
        fg,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn primary_button(ui: &mut egui::Ui, text: &str) -> Response {
    flat_button(ui, text, true)
}

fn secondary_button(ui: &mut egui::Ui, text: &str) -> Response {
    flat_button(ui, text, false)
}

fn labeled_field(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(12.0).color(pal().muted));
        ui.allocate_exact_size(vec2(2.0, 4.0), Sense::hover());
        let id = ui.make_persistent_id(("field", label));
        let focused = ui.memory(|m| m.has_focus(id));
        let prev_sel =
            egui::text_edit::TextEditState::load(ui.ctx(), id).and_then(|s| s.cursor.char_range());
        let stroke = if focused {
            Stroke::new(1.5_f32, pal().accent)
        } else {
            Stroke::new(1.0_f32, pal().field_border)
        };
        let resp = egui::Frame::none()
            .fill(field_fill())
            .stroke(stroke)
            .rounding(Rounding::same(7.0))
            .inner_margin(Margin::same(1.0))
            .show(ui, |ui| {
                // 失焦但还在保选区时，先把高亮垫在文字下面
                paint_keep_selection(ui, id, value);
                ui.add(
                    egui::TextEdit::singleline(value)
                        .id(id)
                        .frame(false)
                        .font(TextStyle::Monospace)
                        .desired_width(f32::INFINITY)
                        .margin(Margin::symmetric(9.0, 8.0))
                        .vertical_align(Align::Center),
                )
            })
            .inner;
        text_ctx_menu(&resp, value, true, prev_sel);
    });
}

/// 只读文本块（结果数字、公式行）的右键菜单：只给「复制」，复制这一块的内容。
fn copy_ctx_menu(ui: &mut egui::Ui, rect: Rect, salt: &str, text: String) {
    let id = ui.auto_id_with(("copy_ctx", salt));
    let resp = ui.interact(rect, id, Sense::click());
    #[cfg(windows)]
    {
        if resp.secondary_clicked() && !text.is_empty() {
            if sys_menu::popup(&[("复制", CTX_COPY, true)]).is_some() {
                resp.ctx.copy_text(text);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let payload = text.clone();
        resp.context_menu(|ui| {
            ui.set_min_width(86.0);
            if ui
                .add_enabled(
                    !payload.is_empty(),
                    egui::Button::new(RichText::new("复制").size(12.5)),
                )
                .clicked()
            {
                ui.ctx().copy_text(payload.clone());
                ui.close_menu();
            }
        });
    }
}

/// 结果数值块：小标签 + 大号等宽数字 + 单位
fn metric_box(ui: &mut egui::Ui, label: &str, value: String, unit: &str, color: Color32) {
    let copied = if unit.trim().is_empty() {
        value.clone()
    } else {
        format!("{value} {unit}")
    };
    let block = egui::Frame::none()
        .fill(field_fill())
        .stroke(Stroke::new(1.0_f32, pal().border))
        .rounding(Rounding::same(9.0))
        .inner_margin(Margin::symmetric(12.0, 7.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(label).size(11.5).color(pal().muted));
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(value)
                        .size(20.5)
                        .family(FontFamily::Monospace)
                        .color(color),
                );
                ui.add_space(2.0);
                ui.label(RichText::new(unit).size(11.5).color(pal().faint));
            });
        });
    copy_ctx_menu(ui, block.response.rect, label, copied);
}

fn formula_line(ui: &mut egui::Ui, sym: &str, expr: &str) {
    let line = ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            vec2(30.0, 18.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(
                    RichText::new(sym)
                        .size(12.5)
                        .family(FontFamily::Monospace)
                        .color(pal().accent),
                );
            },
        );
        ui.label(RichText::new("=").size(12.5).color(pal().faint));
        ui.label(
            RichText::new(expr)
                .size(12.5)
                .family(FontFamily::Monospace)
                .color(pal().text),
        );
    });
    copy_ctx_menu(ui, line.response.rect, sym, format!("{sym} = {expr}"));
}

fn copy_text(ui: &egui::Ui, text: String) {
    ui.ctx().output_mut(|o| o.copied_text = text);
}

// ==================== 右键菜单 ====================
// egui 0.29 的 TextEdit 不带内建右键菜单。Windows 上直接弹系统原生菜单（Win32 TrackPopupMenu），
// 字体、圆角、跟随系统语言都是系统的；其它平台退回 egui 自绘菜单，逻辑一致。
const CTX_CUT: u32 = 1;
const CTX_COPY: u32 = 2;
const CTX_PASTE: u32 = 3;
const CTX_SELECT_ALL: u32 = 4;
const CTX_CLEAR: u32 = 5;

#[cfg(windows)]
mod file_dialog {
    //! 导出 csv 时弹系统「另存为」对话框（comdlg32!GetSaveFileNameW），
    //! 不引入第三方对话框库，Win7 起都支持。
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;

    const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_EXPLORER: u32 = 0x0008_0000;

    /// 与 Windows SDK 的 OPENFILENAMEW 逐字段对应（Vista 起含末尾三个字段）
    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: isize,
        h_instance: isize,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: *mut c_void,
        lp_template_name: *const u16,
        pv_reserved: *mut c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    // 结构体大小必须和系统一致，否则 GetSaveFileNameW 直接返回 CDERR_STRUCTSIZE
    #[cfg(target_pointer_width = "64")]
    const _: () = assert!(std::mem::size_of::<OpenFileNameW>() == 152);

    #[link(name = "comdlg32")]
    extern "system" {
        fn GetSaveFileNameW(ofn: *mut OpenFileNameW) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetActiveWindow() -> isize;
    }

    /// 弹出另存为对话框；用户取消返回 None。成功时返回完整路径（扩展名已按 csv 补齐）
    pub fn save_csv(default_name: &str) -> Option<PathBuf> {
        let mut file_buf = vec![0u16; 1024];
        for (i, ch) in default_name
            .encode_utf16()
            .take(file_buf.len().saturating_sub(1))
            .enumerate()
        {
            file_buf[i] = ch;
        }

        // 过滤器用 \0 分隔、双 \0 结尾
        let mut filter: Vec<u16> = "CSV 文件 (*.csv)\0*.csv\0所有文件 (*.*)\0*.*\0"
            .encode_utf16()
            .collect();
        filter.push(0);
        let title: Vec<u16> = "导出螺栓力 CSV"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let def_ext: Vec<u16> = "csv".encode_utf16().chain(std::iter::once(0)).collect();

        let mut ofn = OpenFileNameW {
            l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
            hwnd_owner: unsafe { GetActiveWindow() },
            h_instance: 0,
            lpstr_filter: filter.as_ptr(),
            lpstr_custom_filter: std::ptr::null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 1,
            lpstr_file: file_buf.as_mut_ptr(),
            n_max_file: file_buf.len() as u32,
            lpstr_file_title: std::ptr::null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: std::ptr::null(),
            lpstr_title: title.as_ptr(),
            flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_EXPLORER | OFN_NOCHANGEDIR,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: def_ext.as_ptr(),
            l_cust_data: 0,
            lpfn_hook: std::ptr::null_mut(),
            lp_template_name: std::ptr::null(),
            pv_reserved: std::ptr::null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };

        let ok = unsafe { GetSaveFileNameW(&mut ofn) };
        if ok == 0 {
            return None;
        }
        let len = file_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(file_buf.len());
        if len == 0 {
            return None;
        }
        let os = std::ffi::OsString::from_wide(&file_buf[..len]);
        Some(PathBuf::from(os))
    }
}

/// 非 Windows（开发机调试用）：直接写到当前目录，不弹对话框
#[cfg(not(windows))]
mod file_dialog {
    use std::path::PathBuf;

    pub fn save_csv(default_name: &str) -> Option<PathBuf> {
        Some(std::env::current_dir().unwrap_or_default().join(default_name))
    }
}

#[cfg(windows)]
mod sys_menu {
    //! 只包一层 Win32：弹系统右键菜单 + 读系统剪贴板文本。
    use std::ffi::c_void;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn CreatePopupMenu() -> isize;
        fn DestroyMenu(menu: isize) -> i32;
        fn AppendMenuW(menu: isize, flags: u32, id: usize, text: *const u16) -> i32;
        fn TrackPopupMenu(
            menu: isize,
            flags: u32,
            x: i32,
            y: i32,
            reserved: i32,
            hwnd: isize,
            rect: *const c_void,
        ) -> i32;
        fn GetActiveWindow() -> isize;
        fn GetForegroundWindow() -> isize;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn GetCursorPos(p: *mut Point) -> i32;
        fn PostMessageW(hwnd: isize, msg: u32, w: usize, l: isize) -> i32;
        fn OpenClipboard(hwnd: isize) -> i32;
        fn CloseClipboard() -> i32;
        fn GetClipboardData(fmt: u32) -> isize;
        fn IsClipboardFormatAvailable(fmt: u32) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalLock(h: isize) -> *mut c_void;
        fn GlobalUnlock(h: isize) -> i32;
    }

    const MF_STRING: u32 = 0x0000;
    const MF_GRAYED: u32 = 0x0001;
    const MF_SEPARATOR: u32 = 0x0800;
    const TPM_RETURNCMD: u32 = 0x0100;
    const TPM_RIGHTBUTTON: u32 = 0x0002;
    const CF_UNICODETEXT: u32 = 13;
    const WM_NULL: u32 = 0;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// items：(菜单文字, 命令号, 是否可点)，文字为 "-" 表示分隔线。
    /// 返回选中的命令号；点空白处取消时为 None。TrackPopupMenu 自带消息循环，会阻塞到用户选完。
    pub fn popup(items: &[(&str, u32, bool)]) -> Option<u32> {
        let hwnd = unsafe {
            let active = GetActiveWindow();
            if active != 0 {
                active
            } else {
                GetForegroundWindow()
            }
        };
        if hwnd == 0 {
            return None;
        }
        unsafe {
            let mut pt = Point { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            let menu = CreatePopupMenu();
            if menu == 0 {
                return None;
            }
            for (label, id, enabled) in items {
                if *label == "-" {
                    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                    continue;
                }
                let mut flags = MF_STRING;
                if !*enabled {
                    flags |= MF_GRAYED;
                }
                let w = wide(label);
                AppendMenuW(menu, flags, *id as usize, w.as_ptr());
            }
            // MSDN：弹出前先把菜单挂到前台窗口，否则点窗口外面菜单不消失
            SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                hwnd,
                std::ptr::null(),
            );
            DestroyMenu(menu);
            PostMessageW(hwnd, WM_NULL, 0, 0);
            // 菜单关掉后把前台还给我们的窗口，winit 才会收到“重新聚焦”，
            // 否则控件焦点一直补不回来，选区就没有高亮
            SetForegroundWindow(hwnd);
            if cmd > 0 {
                Some(cmd as u32)
            } else {
                None
            }
        }
    }

    pub fn clipboard_text() -> Option<String> {
        unsafe {
            if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 || OpenClipboard(0) == 0 {
                return None;
            }
            let handle = GetClipboardData(CF_UNICODETEXT);
            if handle == 0 {
                CloseClipboard();
                return None;
            }
            let p = GlobalLock(handle) as *const u16;
            if p.is_null() {
                CloseClipboard();
                return None;
            }
            let mut n = 0usize;
            while *p.add(n) != 0 {
                n += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            GlobalUnlock(handle);
            CloseClipboard();
            if s.trim().is_empty() {
                None
            } else {
                Some(s)
            }
        }
    }

    pub fn has_clipboard_text() -> bool {
        unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) != 0 }
    }
}

fn clipboard_text() -> Option<String> {
    #[cfg(windows)]
    {
        sys_menu::clipboard_text()
    }
    #[cfg(not(windows))]
    {
        arboard::Clipboard::new()
            .ok()
            .and_then(|mut c| c.get_text().ok())
            .filter(|s| !s.trim().is_empty())
    }
}

fn clipboard_has_text() -> bool {
    #[cfg(windows)]
    {
        sys_menu::has_clipboard_text()
    }
    #[cfg(not(windows))]
    {
        clipboard_text().is_some()
    }
}

fn ctx_copy(ctx: &egui::Context, text: String) {
    ctx.copy_text(text);
}

/// 执行菜单命令：改文本，再把光标/选区写回去（不写会停在旧位置）。
fn ctx_apply(
    ctx: &egui::Context,
    resp_id: egui::Id,
    text: &mut String,
    editable: bool,
    chars: &[char],
    a: usize,
    b: usize,
    cmd: u32,
) {
    let n = chars.len();
    let selected: String = chars[a..b].iter().collect();
    let mut caret = a;
    let mut range: Option<(usize, usize)> = None;
    let mut touched = false;
    match cmd {
        CTX_CUT if editable && b > a => {
            ctx_copy(ctx, selected);
            *text = chars[..a].iter().chain(chars[b..].iter()).collect();
            touched = true;
        }
        CTX_COPY if b > a => ctx_copy(ctx, selected),
        // 没选中时复制全部，和系统输入框一致
        CTX_COPY => ctx_copy(ctx, text.clone()),
        CTX_PASTE if editable => {
            if let Some(clip) = clipboard_text() {
                let before: String = chars[..a].iter().collect();
                let after: String = chars[b..].iter().collect();
                *text = format!("{before}{clip}{after}");
                caret = a + clip.chars().count();
                touched = true;
            }
        }
        CTX_SELECT_ALL => {
            range = Some((0, n));
            touched = true;
        }
        CTX_CLEAR if editable => {
            text.clear();
            caret = 0;
            touched = true;
        }
        _ => {}
    }
    if !touched {
        // 只复制不改文本：不写光标，但焦点要还回去，不然菜单关掉后选区没高亮、光标也不闪
        if editable {
            ctx.memory_mut(|m| m.request_focus(resp_id));
        }
        return;
    }
    let mut st = egui::text_edit::TextEditState::load(ctx, resp_id).unwrap_or_default();
    let r = match range {
        Some((x, y)) => egui::text::CCursorRange::two(
            egui::text::CCursor::new(x),
            egui::text::CCursor::new(y),
        ),
        None => egui::text::CCursorRange::one(egui::text::CCursor::new(
            caret.min(text.chars().count()),
        )),
    };
    st.cursor.set_char_range(Some(r));
    st.store(ctx, resp_id);
    if editable {
        ctx.memory_mut(|m| m.request_focus(resp_id));
    }
}

/// 右键菜单关掉之后要“把焦点和选区还回去”的登记。
/// 弹系统菜单会让窗口短暂失去前台激活，egui 在处理这次失焦时会把控件焦点清掉；
/// 而 TextEdit 只在有焦点时才画选区，所以高亮就没了。只 request 一次不够
/// （失焦事件常常晚一两帧才到，正好把你刚 request 的焦点又清掉），得盯着补几帧。
#[derive(Clone)]
struct SelKeep {
    id: egui::Id,
    /// 这个输入框的位置：只有点在框里才算“用户要重新定位光标”，
    /// 点在菜单/别处（包括右键菜单那一串点击）不该撤掉待恢复。
    rect: egui::Rect,
    range: Option<egui::text::CCursorRange>,
    until: std::time::Instant,
}

static SEL_KEEP: std::sync::Mutex<Option<SelKeep>> = std::sync::Mutex::new(None);

fn sel_keep_clear() {
    *SEL_KEEP.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn sel_keep_arm(ctx: &egui::Context, id: egui::Id, rect: egui::Rect) {
    let range = egui::text_edit::TextEditState::load(ctx, id).and_then(|s| s.cursor.char_range());
    ctx.request_repaint();
    *SEL_KEEP.lock().unwrap_or_else(|e| e.into_inner()) = Some(SelKeep {
        id,
        rect,
        range,
        until: std::time::Instant::now() + std::time::Duration::from_secs(6),
    });
}

/// 每帧开头补焦点和选区；用户自己动了鼠标/键盘就把登记撤掉，不再插手。
fn sel_keep_tick(ctx: &egui::Context) {
    let guard = SEL_KEEP.lock().unwrap_or_else(|e| e.into_inner());
    let Some(k) = guard.clone() else { return };
    drop(guard);

    let focused = ctx.memory(|m| m.focused());
    let took_over = ctx.input(|i| {
        // 左键点在框里 = 用户要取消选区、把光标挪过去，交还给 TextEdit；
        // 点在菜单或别处不算（右键那串点击经常正好落在同一个输入框上）。
        let clicked_here = i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } if k.rect.contains(*pos)
            )
        });
        let key_ev = i
            .events
            .iter()
            .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }));
        clicked_here || key_ev
    });
    if took_over || focused.is_some_and(|f| f != k.id) {
        sel_keep_clear();
        return;
    }
    // 补的窗口过去后不再抢焦点、也不再自唤醒，但登记留着：
    // 输入框还失焦着的话，自绘的那层高亮继续挂着，直到用户自己动它
    if std::time::Instant::now() > k.until {
        return;
    }
    // 弹系统菜单期间窗口会停帧；这里保证补的过程中一直有帧可跑，
    // 否则失焦事件堆在缓冲里、一个重绘都等不到，高亮就补不回来了。
    ctx.request_repaint_after(std::time::Duration::from_millis(120));
    if focused != Some(k.id) {
        ctx.memory_mut(|m| m.request_focus(k.id));
    }
    if let Some(r) = k.range {
        if r.primary.index != r.secondary.index {
            let mut st = egui::text_edit::TextEditState::load(ctx, k.id).unwrap_or_default();
            let cleared = st
                .cursor
                .char_range()
                .map(|c| c.primary.index == c.secondary.index)
                .unwrap_or(true);
            if cleared {
                st.cursor.set_char_range(Some(r));
                st.store(ctx, k.id);
            }
        }
    }
}

/// 保选区期间、输入框已经失焦时，egui 自己不画选区（它只在 has_focus 时画）。
/// 这里在文字之前垫一层高亮，保证「右键复制完高亮还在」这件事不依赖焦点。
fn paint_keep_selection(ui: &egui::Ui, id: egui::Id, text: &str) {
    let Some(k) = SEL_KEEP.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
        return;
    };
    if k.id != id || ui.memory(|m| m.has_focus(id)) {
        return;
    }
    let Some(r) = k.range else { return };
    let a0 = r.primary.index.min(r.secondary.index);
    let b0 = r.primary.index.max(r.secondary.index);
    let chars: Vec<char> = text.chars().collect();
    if a0 >= b0 || b0 > chars.len() {
        return;
    }
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let galley = ui.fonts(|f| f.layout_no_wrap(text.to_owned(), font, pal().text));
    let Some(row) = galley.rows.first() else { return };
    // 空格不产生 glyph，索引会错位；对不上就不画，免得把高亮画到别的字上
    if row.glyphs.len() != chars.len() {
        return;
    }
    let x0 = row.glyphs[a0].pos.x;
    let x1 = row.glyphs[b0 - 1].pos.x + row.glyphs[b0 - 1].advance_width;
    // resp.rect 就是文字绘制区（TextEdit 的 margin 已算在框内），文字起点基本就是它的左边
    let left = k.rect.left() + 0.5;
    let cy = k.rect.center().y;
    let half = (row.glyphs[b0 - 1].line_height * 0.5).max(8.0);
    let sel = Rect::from_min_max(pos2(left + x0, cy - half), pos2(left + x1, cy + half));
    let bg = if dark() {
        Color32::from_rgb(0x2C, 0x48, 0x78)
    } else {
        Color32::from_rgb(0xBF, 0xD3, 0xFF)
    };
    ui.painter().rect_filled(sel, 2.0, bg);
}

/// 挂右键菜单：Windows 走系统原生菜单，其它平台用 egui 自绘。
/// `prev_sel` 是这一帧渲染前（也就是右键按下之前）的选区。
fn text_ctx_menu(
    resp: &Response,
    text: &mut String,
    editable: bool,
    prev_sel: Option<egui::text::CCursorRange>,
) {
    let ctx = &resp.ctx;
    let id = resp.id;
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let current = if editable {
        egui::text_edit::TextEditState::load(ctx, id).and_then(|s| s.cursor.char_range())
    } else {
        None
    };
    let nonempty = |r: egui::text::CCursorRange| r.primary.index != r.secondary.index;
    let as_pair = |r: egui::text::CCursorRange| -> (usize, usize) {
        (
            r.primary.index.min(r.secondary.index).min(n),
            r.primary.index.max(r.secondary.index).min(n),
        )
    };
    // 右键按下那一下，egui 的 TextEdit 会按 any_pressed 把光标挪到点击处、顺手清掉选区，
    // 所以右键要认"按下之前"的选区，否则剪切/复制拿到的是空的，看上去就像选中被取消了。
    let (a, b) = if let Some(r) = current.filter(|r| nonempty(*r)) {
        as_pair(r)
    } else if let Some(r) = prev_sel.filter(|r| nonempty(*r)) {
        as_pair(r)
    } else {
        let i = current.map(|r| r.primary.index).unwrap_or(n).min(n);
        (i, i)
    };

    // 只在这一帧真的是右键按下时才把被清掉的选区写回去；
    // 左键单击必须照旧"取消选区 + 把光标挪到点击处"，不能在这里拦。
    if editable && resp.secondary_clicked() && b > a {
        let cleared_by_right_click = current.map(|r| !nonempty(r)).unwrap_or(true);
        if cleared_by_right_click {
            let mut st = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(a),
                egui::text::CCursor::new(b),
            )));
            st.store(ctx, id);
        }
    }

    // 右键按下那帧 TextEdit 已经把选区清掉了，这一帧画出来就是"高亮没了"，
    // 所以按下就登记保选区：下一帧起把高亮补回来（菜单开着期间也要一直挂着）。
    if editable && resp.secondary_clicked() && b > a {
        sel_keep_arm(ctx, id, resp.rect);
    }

    #[cfg(windows)]
    {
        if resp.secondary_clicked() {
            let mut items: Vec<(&str, u32, bool)> = Vec::new();
            if editable {
                items.push(("剪切", CTX_CUT, b > a));
                items.push(("复制", CTX_COPY, n > 0));
                items.push(("粘贴", CTX_PASTE, clipboard_has_text()));
                items.push(("-", 0, false));
                items.push(("全选", CTX_SELECT_ALL, n > 0));
                items.push(("清空", CTX_CLEAR, n > 0));
            } else {
                items.push(("复制全部", CTX_COPY, n > 0));
            }
            let chosen = sys_menu::popup(&items);
            if let Some(cmd) = chosen {
                ctx_apply(&resp.ctx, id, text, editable, &chars, a, b, cmd);
            }
            if editable {
                // 系统菜单会让窗口短暂失去前台激活，egui 在处理这次失焦时清掉控件焦点，
                // 而选区只在有焦点时绘制。这里先还一次焦点，再登记待恢复补后面几帧。
                resp.ctx.memory_mut(|m| m.request_focus(id));
                sel_keep_arm(&resp.ctx, id, resp.rect);
            }
        }
    }

    #[cfg(not(windows))]
    {
        resp.context_menu(|ui| {
            ui.set_min_width(86.0);
            let hit = |ui: &mut egui::Ui, label: &str, enabled: bool| -> bool {
                ui.add_enabled(enabled, egui::Button::new(RichText::new(label).size(12.5)))
                    .clicked()
            };
            let mut picked: Option<u32> = None;
            if editable {
                if hit(ui, "剪切", b > a) {
                    picked = Some(CTX_CUT);
                }
                if hit(ui, "复制", n > 0) {
                    picked = Some(CTX_COPY);
                }
                if hit(ui, "粘贴", clipboard_has_text()) {
                    picked = Some(CTX_PASTE);
                }
                ui.separator();
                if hit(ui, "全选", n > 0) {
                    picked = Some(CTX_SELECT_ALL);
                }
                if hit(ui, "清空", n > 0) {
                    picked = Some(CTX_CLEAR);
                }
            } else if hit(ui, "复制全部", n > 0) {
                picked = Some(CTX_COPY);
            }
            if let Some(cmd) = picked {
                ctx_apply(ui.ctx(), id, text, editable, &chars, a, b, cmd);
                // 菜单会抢聚焦，关掉之后把焦点还给输入框，选区才继续有高亮
                ui.ctx().memory_mut(|m| m.request_focus(id));
                sel_keep_arm(ui.ctx(), id, resp.rect);
                ui.close_menu();
            }
        });
    }
}

fn text_area(
    ui: &mut egui::Ui,
    text: &mut String,
    height: f32,
    read_only: bool,
    hint: &str,
    salt: &str,
) -> Response {
    let id = ui.make_persistent_id(("text_area", salt));
    let focused = ui.memory(|m| m.has_focus(id));
    let prev_sel = if read_only {
        None
    } else {
        egui::text_edit::TextEditState::load(ui.ctx(), id).and_then(|s| s.cursor.char_range())
    };

    let (fill, stroke) = if read_only {
        (readonly_fill(), Stroke::new(1.0_f32, pal().border))
    } else if focused {
        (field_fill(), Stroke::new(1.5_f32, pal().accent))
    } else {
        (field_fill(), Stroke::new(1.0_f32, pal().field_border))
    };

    egui::Frame::none()
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(8.0))
        .show(ui, |ui| {
            ui.scope(|ui| {
                let st = ui.style_mut();
                st.spacing.scroll.floating = false;
                st.spacing.scroll.foreground_color = false;
                st.spacing.scroll.bar_width = 10.0;
                st.spacing.scroll.bar_inner_margin = 4.0;
                st.spacing.scroll.bar_outer_margin = 2.0;
                st.visuals.widgets.inactive.bg_fill = pal().scroll_handle;
                st.visuals.widgets.hovered.bg_fill = pal().scroll_handle_hover;
                st.visuals.widgets.active.bg_fill = pal().scroll_handle_hover;

                let resp = egui::ScrollArea::vertical()
                    .id_salt(("scroll", salt))
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut edit = egui::TextEdit::multiline(text)
                            .id(id)
                            .frame(false)
                            .font(TextStyle::Monospace)
                            .desired_width(f32::INFINITY)
                            .desired_rows(2)
                            .margin(Margin::symmetric(10.0, 8.0))
                            .hint_text(RichText::new(hint).size(13.0).color(pal().faint));
                        if read_only {
                            edit = edit.interactive(false);
                        }
                        let r = ui.add(edit);
                        // 只读区 interactive(false) 拿不到次键点击，垫一层点击区专门接右键
                        if read_only {
                            ui.interact(r.rect, id.with("ro_ctx"), Sense::click())
                        } else {
                            r
                        }
                    })
                    .inner;
                text_ctx_menu(&resp, text, !read_only, prev_sel);
            });
        });
    ui.allocate_response(Vec2::ZERO, Sense::hover())
}

// ==================== 图标（矢量绘制） ====================
fn stroke_of(size: f32) -> f32 {
    (size * 0.1).clamp(1.1, 2.2)
}

fn draw_logo(p: &egui::Painter, rect: Rect) {
    p.rect_filled(rect, Rounding::same(9.0), pal().accent);
    let c = rect.center();
    let w = rect.width();
    let h = rect.height();
    let sw = (w * 0.075).clamp(1.0, 1.8);
    let white = Color32::WHITE;
    let top = rect.top() + h * 0.32;
    let bot = rect.bottom() - h * 0.22;
    let left = rect.left() + w * 0.17;
    let right = rect.right() - w * 0.17;
    p.line_segment(
        [pos2(left, top), pos2(left, bot - h * 0.12)],
        Stroke::new(sw, white),
    );
    p.line_segment(
        [pos2(right, top), pos2(right, bot - h * 0.12)],
        Stroke::new(sw, white),
    );
    p.line_segment(
        [pos2(left, bot - h * 0.12), pos2(c.x - w * 0.08, bot)],
        Stroke::new(sw, white),
    );
    p.line_segment(
        [pos2(right, bot - h * 0.12), pos2(c.x + w * 0.08, bot)],
        Stroke::new(sw, white),
    );
    p.line_segment(
        [pos2(c.x - w * 0.08, bot), pos2(c.x + w * 0.08, bot)],
        Stroke::new(sw, white),
    );
    p.line_segment(
        [pos2(left, top), pos2(right, top)],
        Stroke::new(sw * 0.85, white),
    );
    dashed(
        p,
        pos2(c.x, top),
        pos2(c.x, bot),
        Stroke::new(sw * 0.7, Color32::from_white_alpha(150)),
    );
}

fn draw_icon(p: &egui::Painter, rect: Rect, kind: Icon, color: Color32) {
    let s = rect.width();
    let sw = stroke_of(s);
    match kind {
        Icon::Force => {
            let o = pos2(rect.left() + s * 0.16, rect.bottom() - s * 0.16);
            let tip = pos2(rect.right() - s * 0.14, rect.top() + s * 0.2);
            let faint = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 110);
            dashed(p, tip, pos2(tip.x, o.y), Stroke::new(sw * 0.7, faint));
            dashed(p, tip, pos2(o.x, tip.y), Stroke::new(sw * 0.7, faint));
            p.line_segment([o, pos2(tip.x, o.y)], Stroke::new(sw * 0.9, color));
            p.line_segment([o, pos2(o.x, tip.y)], Stroke::new(sw * 0.9, color));
            p.line_segment([o, tip], Stroke::new(sw * 1.15, color));
            arrow_head(p, o, tip, s * 0.22, color);
        }
        Icon::Plate => {
            let y1 = rect.top() + s * 0.28;
            let y2 = rect.bottom() - s * 0.28;
            p.line_segment(
                [
                    pos2(rect.left() + s * 0.12, y1),
                    pos2(rect.right() - s * 0.12, y1),
                ],
                Stroke::new(sw * 1.6, color),
            );
            p.line_segment(
                [
                    pos2(rect.left() + s * 0.12, y2),
                    pos2(rect.right() - s * 0.12, y2),
                ],
                Stroke::new(sw * 1.6, color),
            );
            let x = rect.center().x;
            p.line_segment(
                [pos2(x, y1 + s * 0.06), pos2(x, y2 - s * 0.06)],
                Stroke::new(sw * 0.8, color),
            );
            arrow_head(p, pos2(x, y2), pos2(x, y1 + s * 0.02), s * 0.16, color);
            arrow_head(p, pos2(x, y1), pos2(x, y2 - s * 0.02), s * 0.16, color);
        }
        Icon::Bulb => {
            let head_h = s * 0.24;
            let x = rect.left() + s * 0.32;
            let top = rect.top() + s * 0.16;
            let bottom = rect.bottom() - s * 0.16;
            p.line_segment(
                [pos2(x, bottom), pos2(x, top + head_h * 0.7)],
                Stroke::new(sw * 1.7, color),
            );
            let head = Rect::from_min_size(pos2(x - s * 0.03, top), vec2(s * 0.36, head_h));
            p.rect(
                head,
                Rounding::same(head_h * 0.5),
                Color32::TRANSPARENT,
                Stroke::new(sw * 1.5, color),
            );
            p.line_segment(
                [
                    pos2(rect.left() + s * 0.1, bottom),
                    pos2(rect.right() - s * 0.1, bottom),
                ],
                Stroke::new(sw * 1.2, color),
            );
        }
        Icon::Bolt => {
            let c = rect.center();
            let r = s * 0.36;
            let mut hex = Vec::new();
            for i in 0..6 {
                let a = std::f32::consts::PI / 6.0 + i as f32 * std::f32::consts::PI / 3.0;
                hex.push(pos2(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            p.add(Shape::closed_line(hex, Stroke::new(sw * 1.15, color)));
            p.circle_stroke(c, s * 0.16, Stroke::new(sw * 1.1, color));
            p.circle_filled(c, s * 0.05, color);
        }
        Icon::Lines => {
            let pts = [
                pos2(rect.left() + s * 0.14, rect.bottom() - s * 0.22),
                pos2(rect.left() + s * 0.4, rect.top() + s * 0.42),
                pos2(rect.left() + s * 0.62, rect.top() + s * 0.55),
                pos2(rect.right() - s * 0.14, rect.top() + s * 0.16),
            ];
            for w in pts.windows(2) {
                p.line_segment([w[0], w[1]], Stroke::new(sw * 1.2, color));
            }
            for pt in pts {
                p.circle_filled(pt, s * 0.07, color);
            }
        }
        Icon::BoltForce => {
            // 一个节点圆点 + 斜向下的力箭头，右侧再加两条「表格」短线
            let node = pos2(rect.left() + s * 0.22, rect.top() + s * 0.26);
            let tip = pos2(rect.left() + s * 0.56, rect.bottom() - s * 0.24);
            p.line_segment([node, tip], Stroke::new(sw * 1.1, color));
            arrow_head(p, node, tip, s * 0.2, color);
            p.circle_filled(node, s * 0.075, color);
            let bx = rect.left() + s * 0.66;
            for (i, w) in [s * 0.26, s * 0.26, s * 0.18].iter().enumerate() {
                let y = rect.top() + s * 0.26 + i as f32 * s * 0.22;
                p.line_segment(
                    [pos2(bx, y), pos2(bx + w, y)],
                    Stroke::new(sw * 1.0, color),
                );
            }
        }
    }
}

fn dashed(p: &egui::Painter, a: Pos2, b: Pos2, stroke: Stroke) {
    let d = b - a;
    let len = d.length();
    if len < 1.0 {
        return;
    }
    let dir = d / len;
    let dash = 4.0;
    let gap = 3.5;
    let mut t = 0.0;
    while t < len {
        let e = (t + dash).min(len);
        p.line_segment([a + dir * t, a + dir * e], stroke);
        t = e + gap;
    }
}

fn arrow_head(p: &egui::Painter, from: Pos2, tip: Pos2, size: f32, color: Color32) {
    let d = tip - from;
    let len = d.length();
    if len < 1.0 {
        return;
    }
    let dir = d / len;
    let normal = vec2(-dir.y, dir.x);
    let base = tip - dir * size;
    p.add(Shape::convex_polygon(
        vec![tip, base + normal * size * 0.45, base - normal * size * 0.45],
        color,
        Stroke::NONE,
    ));
}

// ==================== 示意图 ====================
fn draw_force_diagram(ui: &mut egui::Ui, force: f64, angle: f64, valid: bool) {
    // 示意图按内容居中：宽度收在 560 以内，避免卡片右侧留出大片空白
    let avail = ui.available_width();
    let w = avail.min(560.0).max(220.0);
    let left_pad = ((avail - w) * 0.5).max(0.0);
    let (resp, p) = ui
        .horizontal(|ui| {
            ui.add_space(left_pad);
            ui.allocate_painter(vec2(w, 264.0), Sense::hover())
        })
        .inner;
    let rect = resp.rect;
    // 区域底色单独取色、且不随云母做半透明：浅色下 field_bg 与卡片白只差几个色阶，
    // 叠上半透明以后几乎看不出来，1px 描边在半像素上又会糊成一条极淡的线（只剩四个角
    // 的圆角弧看得见），所以这里靠「不透明的明显色差」勾出区域。
    p.rect_filled(rect, Rounding::same(9.0), pal().diagram_bg);

    let show = valid && force > 0.0;
    let (fx, fy) = if show {
        logic::force_components(force, angle)
    } else {
        (0.0, 0.0)
    };

    // 原点按矢量方向自适应：让「原点 + 矢量」整体落在绘图区正中，
    // 这样 0°~360° 任意角度（含 >90° 的负向分量）都不会被边框裁掉
    let pad_x = 78.0_f32;
    // 竖直方向多留一点：角度弧 + θ 标注都在原点周围，太窄会顶到边框
    let pad_y = 62.0_f32;
    let inner_w = (rect.width() - pad_x * 2.0).max(40.0) as f64;
    let inner_h = (rect.height() - pad_y * 2.0).max(40.0) as f64;
    let mut scale = 0.0_f64;
    if show {
        let mut s = f64::INFINITY;
        if fx.abs() > 1e-9 {
            s = s.min(inner_w / fx.abs());
        }
        if fy.abs() > 1e-9 {
            s = s.min(inner_h / fy.abs());
        }
        if s.is_finite() {
            scale = s * 0.94;
        }
    }
    let center = rect.center();
    // 屏幕 y 向下，而 Fy 正方向向上，所以纵向取负
    let origin = pos2(
        (center.x - (fx * scale / 2.0) as f32)
            .clamp(rect.left() + pad_x * 0.5, rect.right() - pad_x * 0.5),
        (center.y + (fy * scale / 2.0) as f32)
            .clamp(rect.top() + pad_y * 0.5, rect.bottom() - pad_y * 0.5),
    );

    // 十字轴贯穿绘图区，原点落在哪就画到哪
    p.line_segment(
        [
            pos2(rect.left() + 12.0, origin.y),
            pos2(rect.right() - 12.0, origin.y),
        ],
        Stroke::new(1.0_f32, pal().diagram_axis),
    );
    p.line_segment(
        [
            pos2(origin.x, rect.top() + 12.0),
            pos2(origin.x, rect.bottom() - 12.0),
        ],
        Stroke::new(1.0_f32, pal().diagram_axis),
    );

    if !show {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "输入合力与角度后显示矢量图",
            FontId::new(12.5, FontFamily::Proportional),
            pal().faint,
        );
        return;
    }

    let tip = pos2(
        origin.x + (fx * scale) as f32,
        origin.y - (fy * scale) as f32,
    );
    let x_end = pos2(tip.x, origin.y);
    let y_end = pos2(origin.x, tip.y);

    dashed(&p, tip, x_end, Stroke::new(1.0_f32, pal().field_border_hover));
    dashed(&p, tip, y_end, Stroke::new(1.0_f32, pal().field_border_hover));

    p.line_segment([origin, x_end], Stroke::new(2.0_f32, pal().accent));
    if (x_end - origin).length() > 6.0 {
        arrow_head(&p, origin, x_end, 9.0, pal().accent);
    }
    p.line_segment([origin, y_end], Stroke::new(2.0_f32, pal().teal));
    if (y_end - origin).length() > 6.0 {
        arrow_head(&p, origin, y_end, 9.0, pal().teal);
    }

    p.line_segment([origin, tip], Stroke::new(2.4_f32, pal().accent_dark));
    arrow_head(&p, origin, tip, 11.0, pal().accent_dark);

    // 角度弧：半径不超过矢量长度的一半，标注跟着弧的中线走
    let rad = angle.to_radians();
    let len = ((fx * scale) as f32).hypot((fy * scale) as f32);
    let r = 38.0_f32.min(len * 0.45);
    if r > 8.0 {
        let steps = 24;
        let arc: Vec<Pos2> = (0..=steps)
            .map(|i| {
                let a = rad * (i as f64 / steps as f64);
                pos2(
                    origin.x + (r as f64 * a.cos()) as f32,
                    origin.y - (r as f64 * a.sin()) as f32,
                )
            })
            .collect();
        p.add(Shape::line(arc, Stroke::new(1.2_f32, pal().faint)));

        // θ 标注：放在弧起点（水平向右）外侧，文字朝着远离原点的方向排，
        // 这样无论角度多大都不会压到弧线和矢量；右侧放不下就翻到左侧
        let d = r * 1.5 + 6.0;
        let tw = 78.0_f32;
        let lp = if origin.x + d + tw <= rect.right() - 8.0 {
            pos2(origin.x + d, origin.y - 6.0)
        } else {
            pos2(origin.x - d, origin.y - 6.0)
        };
        let align = if lp.x > origin.x {
            Align2::LEFT_CENTER
        } else {
            Align2::RIGHT_CENTER
        };
        // 整数角度不显示多余小数位
        let a_txt = if (angle - angle.round()).abs() < 1e-9 {
            format!("{}", angle.round() as i64)
        } else {
            logic::fmt2(angle)
        };
        p.text(
            lp,
            align,
            format!("θ = {}°", a_txt),
            FontId::new(11.5, FontFamily::Proportional),
            pal().muted,
        );
    }

    // 分量标注避开矢量本体：Fx 写在分力相反侧，Fy 同理
    if fx.abs() > 1e-9 {
        // fy > 0 时矢量向上，标注排到轴的下侧
        let (y, align) = if fy >= 0.0 {
            (origin.y + 9.0, Align2::CENTER_TOP)
        } else {
            (origin.y - 9.0, Align2::CENTER_BOTTOM)
        };
        // 标签放在段长 0.72 处，避开原点附近的角度弧
        p.text(
            pos2(origin.x + (x_end.x - origin.x) * 0.72, y),
            align,
            format!("Fx {}", logic::fmt2(fx)),
            FontId::new(11.5, FontFamily::Proportional),
            pal().accent,
        );
    }
    if fy.abs() > 1e-9 {
        let (x, align) = if fx >= 0.0 {
            (origin.x - 10.0, Align2::RIGHT_CENTER)
        } else {
            (origin.x + 10.0, Align2::LEFT_CENTER)
        };
        p.text(
            pos2(x, origin.y + (y_end.y - origin.y) * 0.72),
            align,
            format!("Fy {}", logic::fmt2(fy)),
            FontId::new(11.5, FontFamily::Proportional),
            pal().teal,
        );
    }

    // 合力标注沿箭头方向再往外一点，随象限换对齐
    let dir = vec2(tip.x - origin.x, tip.y - origin.y).normalized() * 15.0;
    // fy > 0 箭头朝上，标注排到箭头上方
    let falign = match (fx >= 0.0, fy >= 0.0) {
        (true, true) => Align2::LEFT_BOTTOM,
        (false, true) => Align2::RIGHT_BOTTOM,
        (true, false) => Align2::LEFT_TOP,
        (false, false) => Align2::RIGHT_TOP,
    };
    p.text(
        tip + dir,
        falign,
        format!("F {}", logic::fmt2(force)),
        FontId::new(11.5, FontFamily::Proportional),
        pal().accent_dark,
    );
}

fn draw_bulb_diagram(ui: &mut egui::Ui, res: Option<logic::BulbResult>) {
    let (resp, p) = ui.allocate_painter(
        vec2(ui.available_width().max(320.0), 104.0),
        Sense::hover(),
    );
    let rect = resp.rect;
    p.rect_filled(rect, Rounding::same(9.0), field_fill());

    let Some(r) = res else {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "输入规格后显示截面示意",
            FontId::new(12.5, FontFamily::Proportional),
            pal().faint,
        );
        return;
    };
    if r.h_prime <= 0.0 {
        return;
    }

    let shape_top = rect.top() + 20.0;
    let base = rect.bottom() - 26.0;
    let k = (((base - shape_top) / r.h_prime as f32).min(1.2)).max(0.1);
    let sw = 1.2_f32;
    let font = FontId::new(11.0, FontFamily::Proportional);

    p.line_segment(
        [
            pos2(rect.left() + 16.0, base),
            pos2(rect.right() - 16.0, base),
        ],
        Stroke::new(1.0_f32, pal().border),
    );

    // ---------- 左：球扁钢 ----------
    let bulb_x = rect.left() + 16.0 + rect.width() * 0.26;
    let web_w = (r.tw as f32 * k).max(4.0);
    let head_w = (r.bf as f32 * k).max(web_w + 12.0);
    let head_h = (r.tf as f32 * k).max(8.0);
    let top = base - r.h_prime as f32 * k;

    let web = Rect::from_min_size(pos2(bulb_x, top), vec2(web_w, base - top));
    p.rect_filled(web, Rounding::ZERO, pal().accent_light);
    p.rect(
        web,
        Rounding::ZERO,
        Color32::TRANSPARENT,
        Stroke::new(sw, pal().accent),
    );
    let head = Rect::from_min_size(pos2(bulb_x, top), vec2(head_w, head_h));
    p.rect_filled(head, Rounding::same(head_h * 0.5), Color32::from_rgb(0xDD, 0xE7, 0xFF));
    p.rect(
        head,
        Rounding::same(head_h * 0.5),
        Color32::TRANSPARENT,
        Stroke::new(sw, pal().accent),
    );

    dim_v(
        &p,
        bulb_x + head_w + 26.0,
        top,
        base,
        &format!("h'w {}", logic::fmt2(r.h_prime)),
        pal().muted,
    );
    // t'w 底部
    p.line_segment(
        [
            pos2(bulb_x - 4.0, base + 9.0),
            pos2(bulb_x + web_w + 4.0, base + 9.0),
        ],
        Stroke::new(1.0_f32, pal().muted),
    );
    p.text(
        pos2(bulb_x + web_w * 0.5, base + 11.0),
        Align2::CENTER_TOP,
        format!("t'w {}", logic::fmt2(r.t_prime)),
        font.clone(),
        pal().muted,
    );

    // ---------- 右：等效角钢 ----------
    let ax = rect.left() + rect.width() * 0.58;
    let web_h = r.hw as f32 * k;
    let fl_w = (r.bf as f32 * k).max(web_w + 12.0);
    let fl_h = (r.tf as f32 * k).max(8.0);
    let a_top = base - web_h - fl_h;

    let aweb = Rect::from_min_size(pos2(ax, base - web_h), vec2(web_w, web_h));
    let afl = Rect::from_min_size(pos2(ax, a_top), vec2(fl_w, fl_h));
    p.rect_filled(aweb, Rounding::ZERO, Color32::from_rgb(0xE3, 0xF7, 0xF3));
    p.rect_filled(afl, Rounding::ZERO, Color32::from_rgb(0xE3, 0xF7, 0xF3));
    p.rect(
        aweb,
        Rounding::ZERO,
        Color32::TRANSPARENT,
        Stroke::new(sw, pal().teal),
    );
    p.rect(
        afl,
        Rounding::ZERO,
        Color32::TRANSPARENT,
        Stroke::new(sw, pal().teal),
    );

    // bf：翼板上方，标注引到左侧
    p.line_segment(
        [
            pos2(ax - 4.0, a_top - 9.0),
            pos2(ax + fl_w + 4.0, a_top - 9.0),
        ],
        Stroke::new(1.0_f32, pal().teal),
    );
    p.text(
        pos2(ax - 10.0, a_top - 9.0),
        Align2::RIGHT_CENTER,
        format!("bf {}", logic::fmt2(r.bf)),
        font.clone(),
        pal().teal,
    );
    dim_v(
        &p,
        ax + fl_w + 18.0,
        a_top,
        a_top + fl_h,
        &format!("tf {}", logic::fmt2(r.tf)),
        pal().teal,
    );
    dim_v(
        &p,
        ax + fl_w + 18.0,
        a_top + fl_h,
        base,
        &format!("hw {}", logic::fmt2(r.hw)),
        pal().teal,
    );
    p.line_segment(
        [
            pos2(ax - 4.0, base + 9.0),
            pos2(ax + web_w + 4.0, base + 9.0),
        ],
        Stroke::new(1.0_f32, pal().teal),
    );
    p.text(
        pos2(ax + web_w * 0.5, base + 11.0),
        Align2::CENTER_TOP,
        format!("tw {}", logic::fmt2(r.tw)),
        font,
        pal().teal,
    );
}

fn dim_v(p: &egui::Painter, x: f32, y1: f32, y2: f32, label: &str, color: Color32) {
    p.line_segment(
        [pos2(x, y1), pos2(x, y2)],
        Stroke::new(1.0_f32, color),
    );
    p.line_segment(
        [pos2(x - 4.0, y1), pos2(x + 4.0, y1)],
        Stroke::new(1.0_f32, color),
    );
    p.line_segment(
        [pos2(x - 4.0, y2), pos2(x + 4.0, y2)],
        Stroke::new(1.0_f32, color),
    );
    p.text(
        pos2(x + 6.0, (y1 + y2) * 0.5),
        Align2::LEFT_CENTER,
        label,
        FontId::new(11.0, FontFamily::Proportional),
        color,
    );
}

fn load_icon() -> egui::IconData {
    egui::IconData {
        rgba: APP_ICON_RGBA.to_vec(),
        width: APP_ICON_SIZE,
        height: APP_ICON_SIZE,
    }
}

#[cfg(windows)]
fn native_msgbox(title: &str, text: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            hwnd: *mut core::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            utype: u32,
        ) -> i32;
    }
    let mut cap: Vec<u16> = title.encode_utf16().collect();
    cap.push(0);
    let mut body: Vec<u16> = text.encode_utf16().collect();
    body.push(0);
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            cap.as_ptr(),
            0x0000_0040 | 0x0004_0000,
        );
    }
}

#[cfg(not(windows))]
fn native_msgbox(_title: &str, _text: &str) {}

fn diag_targets() -> Vec<std::path::PathBuf> {
    let mut v = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            v.push(dir.join("ship_fea_toolbox_run.log"));
        }
    }
    v.push(std::env::temp_dir().join("ship_fea_toolbox_run.log"));
    v
}

fn diag(msg: &str) {
    use std::io::Write;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = format!("[{}] {}\n", stamp, msg);
    for path in diag_targets() {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = f.write_all(line.as_bytes());
            let _ = f.flush();
        }
    }
    #[cfg(feature = "console")]
    eprintln!("{}", line.trim_end());
}

fn install_diagnostics() {
    diag("===== 启动 =====");
    diag(&format!(
        "exe={:?} arch={} profile={}",
        std::env::current_exe().ok(),
        std::env::consts::ARCH,
        if cfg!(debug_assertions) { "debug" } else { "release" }
    ));
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("PANIC: {}", info);
        diag(&msg);
        native_msgbox(
            "船舶有限元工具箱 · 崩溃",
            &format!("程序内部崩溃，已捕获：\n\n{msg}\n\n请把这段文字截图反馈。"),
        );
    }));
}

// ==================== Windows 11 云母背景（平台实现） ====================
#[cfg(not(windows))]
mod mica_backdrop {
    pub const MODE_COUNT: u32 = 4;
    /// 非 Windows 没有这个系统开关，交给 egui 自己上报的主题
    pub fn system_dark() -> Option<bool> {
        None
    }
    pub fn restore_mode(_saved: Option<u32>) {}
    pub fn try_apply(_verbose: bool) -> bool {
        false
    }
    pub fn set_dark(_dark: bool) {}
    pub fn transparency_on() -> Option<bool> {
        None
    }
    pub fn teardown() {}
    pub fn translucent() -> bool {
        false
    }
    pub fn current_mode() -> u32 {
        1
    }
    pub fn cycle_mode() -> u32 {
        1
    }
    pub fn mode_name(m: u32) -> &'static str {
        match m {
            2 => "云母",
            3 => "系统亚克力",
            4 => "亚克力",
            _ => "不透明",
        }
    }
    pub fn reapply(_dark: bool) -> bool {
        false
    }
}

#[cfg(windows)]
mod mica_backdrop {
    //! Windows 11 云母背景 + 逐级降级的对照模式。
    //!
    //! 背景材质本身由 DWM 画，程序只能"把窗口让出来"，让出来的方式有好几种，
    //! 不同系统版本 / 显卡驱动 / 透明效果开关下能生效的并不一样，所以这里做成
    //! 可在运行时切换的 6 档（`Ctrl+Shift+M` 循环），日志会记下"模式 N"。
    //!
    //! 已知事实：
    //! 1. `winit` 的 `with_transparent(true)` 在 Windows 上就是
    //!    `DwmEnableBlurBehindWindow(空区域)`，它是 DWM 逐像素 alpha 合成的开关，
    //!    **必须开着**，否则 Mica 画在窗口后面永远看不见（v1.0.22 之前一直关着，
    //!    表现像"整窗被纯色盖住"）。之前判断它与 backdrop 互斥是错的。
    //! 2. Mica 画在窗口 frame 上，客户区默认不在 frame 里，需要
    //!    `DwmExtendFrameIntoClientArea(-1)` 把整窗扩展成玻璃。
    //! 3. 系统「透明效果」关闭时 Mica 不绘制（属性照样读回 2）。
    //! 4. 客户区能不能透出来，取决于 OpenGL 帧缓冲有没有 alpha 位（日志 `gl: ALPHA_BITS=`）。
    //! 5. 模式 5 走 `SetWindowCompositionAttribute` 的亚克力模糊，不依赖 system backdrop，
    //!    Win10/11 都能用，作为 Mica 完全不可用时的替代材质。
    //!
    //! 模式表（实测后定稿的 4 档，编号即显示编号）：
    //! 1 = 全关（不透明，默认；浅色下最清晰）
    //! 2 = 玻璃合成 + 扩边框 + Mica
    //! 3 = 玻璃合成 + 扩边框 + Acrylic（DWMSBT_TRANSIENTWINDOW）
    //! 4 = 玻璃合成 + 扩边框 + SetWindowCompositionAttribute 亚克力

    use std::ffi::c_void;
    use std::mem::size_of;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, attr: u32, value: *const c_void, size: u32) -> i32;
        fn DwmGetWindowAttribute(hwnd: isize, attr: u32, value: *mut c_void, size: u32) -> i32;
        fn DwmEnableBlurBehindWindow(hwnd: isize, bb: *const DwmBlurBehind) -> i32;
        fn DwmExtendFrameIntoClientArea(hwnd: isize, margins: *const Margins) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(cb: extern "system" fn(isize, isize) -> i32, lparam: isize) -> i32;
        fn GetClassNameW(hwnd: isize, buf: *mut u16, max: i32) -> i32;
        fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        fn GetWindowRect(hwnd: isize, rect: *mut Rect32) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateRectRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> isize;
        fn DeleteObject(obj: isize) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcessId() -> u32;
        fn GetModuleHandleW(name: *const u16) -> isize;
        fn GetProcAddress(module: isize, name: *const u8) -> *const c_void;
    }

    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(info: *mut OsVersionInfoW) -> i32;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            hkey: isize,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut c_void,
            data_size: *mut u32,
        ) -> i32;
    }

    // DWM 属性编号（Windows SDK 里的枚举值）
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    /// Win11 21H2 的旧编号，22H2 起换成 38
    const DWMWA_MICA_LEGACY: u32 = 1029;

    const DWMWCP_ROUND: u32 = 2;
    const DWMSBT_NONE: u32 = 1;
    const DWMSBT_MAINWINDOW: u32 = 2; // Mica
    const DWMSBT_TRANSIENTWINDOW: u32 = 3; // Acrylic

    const DWM_BB_ENABLE: u32 = 1;
    const DWM_BB_BLURREGION: u32 = 2;
    const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    const RRF_RT_REG_DWORD: u32 = 0x0000_0010;

    const WCA_ACCENT_POLICY: u32 = 19;
    const ACCENT_DISABLED: u32 = 0;
    const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;

    /// 当前模式（1..6），默认 1
    /// 四档，编号即显示编号，默认 1：
    /// 1 不透明（默认、浅色下最适合阅读）、2 Mica、3 系统 Acrylic、4 未文档化亚克力
    pub const MODE_COUNT: u32 = 4;
    static MODE: AtomicU32 = AtomicU32::new(1);
    /// 起始模式只定一次：之前 try_apply 每次都把 MODE 写回 1，
    /// 导致 F10 循环永远在 1→2→1→2 之间打转（看起来"只有两个模式"）。
    static MODE_INITED: AtomicBool = AtomicBool::new(false);
    /// 当前模式是否"客户区需要透出"（决定清屏 alpha 与各层填色是否半透明）
    static TRANSLUCENT: AtomicBool = AtomicBool::new(false);


    #[repr(C)]
    struct Margins {
        left: i32,
        right: i32,
        top: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct DwmBlurBehind {
        flags: u32,
        enable: i32,
        blur_region: isize,
        transition_on_maximized: i32,
    }

    #[repr(C)]
    struct OsVersionInfoW {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform_id: u32,
        csd_version: [u16; 128],
    }

    #[repr(C)]
    struct Rect32 {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct AccentPolicy {
        state: u32,
        flags: u32,
        gradient_color: u32,
        animation_id: u32,
    }

    #[repr(C)]
    struct WindowCompositionAttribData {
        attribute: u32,
        data: *mut c_void,
        size: usize,
    }

    fn os_build() -> u32 {
        let mut info = OsVersionInfoW {
            size: size_of::<OsVersionInfoW>() as u32,
            major: 0,
            minor: 0,
            build: 0,
            platform_id: 0,
            csd_version: [0; 128],
        };
        let ok = unsafe { RtlGetVersion(&mut info) } == 0;
        if ok { info.build } else { 0 }
    }

    /// 系统深浅色：HKCU\...\Themes\Personalize 的 AppsUseLightTheme（0 深色 / 1 浅色）
    pub fn system_dark() -> Option<bool> {
        let sub: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
            .encode_utf16()
            .collect();
        let val: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();
        let mut data: u32 = 0;
        let mut size = size_of::<u32>() as u32;
        let hr = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                sub.as_ptr(),
                val.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                &mut data as *mut u32 as *mut c_void,
                &mut size,
            )
        };
        if hr == 0 { Some(data == 0) } else { None }
    }

    /// 系统「透明效果」开关（关掉时 Mica 不绘制）
    fn transparency_enabled() -> Option<u32> {
        let sub: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
            .encode_utf16()
            .collect();
        let val: Vec<u16> = "EnableTransparency\0".encode_utf16().collect();
        let mut data: u32 = 0;
        let mut size = size_of::<u32>() as u32;
        let hr = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                sub.as_ptr(),
                val.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                &mut data as *mut u32 as *mut c_void,
                &mut size,
            )
        };
        if hr == 0 { Some(data) } else { None }
    }

    /// 读回属性，用于确认「调用成功」之后系统是不是真的按 Mica 渲染
    unsafe fn get_u32(hwnd: isize, attr: u32) -> Option<u32> {
        let mut v: u32 = 0;
        let hr = DwmGetWindowAttribute(hwnd, attr, &mut v as *mut u32 as *mut c_void, 4);
        if hr == 0 { Some(v) } else { None }
    }

    unsafe fn set_u32(hwnd: isize, attr: u32, value: u32) -> bool {
        DwmSetWindowAttribute(
            hwnd,
            attr,
            &value as *const u32 as *const c_void,
            size_of::<u32>() as u32,
        ) >= 0
    }

    unsafe fn extend(hwnd: isize, on: bool) -> i32 {
        let v = if on { -1 } else { 0 };
        let margins = Margins { left: v, right: v, top: v, bottom: v };
        DwmExtendFrameIntoClientArea(hwnd, &margins)
    }

    /// 与 winit 的 `with_transparent(true)` 完全同款：只给 `DWM_BB_ENABLE`、`hRgnBlur` 留空，
    /// 表示「整个窗口按玻璃合成」。
    ///
    /// 这个调用不是"加一层模糊"，它是 **DWM 逐像素 alpha 合成的开关**：
    /// 关掉以后 DWM 把窗口当不透明窗口合成，客户区里的 alpha 一律被丢弃，
    /// 于是 backdrop 设成了 Mica 也只会画在窗口后面、永远看不见——
    /// 表现就像"整窗被纯色盖住"。
    unsafe fn blur(hwnd: isize, on: bool) -> i32 {
        let bb = DwmBlurBehind {
            flags: DWM_BB_ENABLE,
            enable: if on { 1 } else { 0 },
            blur_region: 0,
            transition_on_maximized: 0,
        };
        DwmEnableBlurBehindWindow(hwnd, &bb)
    }

    type SetWcaFn = unsafe extern "system" fn(isize, *mut WindowCompositionAttribData) -> i32;

    /// `SetWindowCompositionAttribute` 是 user32 的未文档化导出，没有导入库，
    /// 只能运行时 GetProcAddress 拿地址。
    fn set_wca() -> Option<SetWcaFn> {
        use std::sync::OnceLock;
        static CACHE: OnceLock<Option<SetWcaFn>> = OnceLock::new();
        *CACHE.get_or_init(|| unsafe {
            let dll: Vec<u16> = "user32.dll\0".encode_utf16().collect();
            let module = GetModuleHandleW(dll.as_ptr());
            if module == 0 {
                return None;
            }
            let sym = GetProcAddress(module, b"SetWindowCompositionAttribute\0".as_ptr());
            if sym.is_null() {
                return None;
            }
            Some(std::mem::transmute::<*const c_void, SetWcaFn>(sym))
        })
    }

    /// Win10/11 的亚克力模糊（不依赖 system backdrop）
    unsafe fn accent(hwnd: isize, state: u32, dark: bool) {
        // gradient_color 是 ABGR：Alpha 必须非 0，否则亚克力不生效
        let tint = if dark { 0xB4_20_1C_18u32 } else { 0xB4_FF_FF_FFu32 };
        let mut policy = AccentPolicy {
            state,
            flags: 0,
            gradient_color: if state == ACCENT_DISABLED { 0 } else { tint },
            animation_id: 0,
        };
        let mut data = WindowCompositionAttribData {
            attribute: WCA_ACCENT_POLICY,
            data: &mut policy as *mut AccentPolicy as *mut c_void,
            size: size_of::<AccentPolicy>(),
        };
        if let Some(f) = set_wca() {
            let _ = f(hwnd, &mut data);
        }
    }

    /// 设背景类型，设置不上就走 Win11 21H2 的旧属性；返回是否设进去了
    unsafe fn set_backdrop(hwnd: isize, kind: u32) -> bool {
        if set_u32(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, kind) {
            return true;
        }
        set_u32(hwnd, DWMWA_MICA_LEGACY, 1)
    }

    unsafe fn reset(hwnd: isize) {
        let _ = extend(hwnd, false);
        // 注意：**不能**在这里关 blur-behind。它才是 DWM 逐像素 alpha 合成的开关，
        // 关掉之后窗口被当作不透明窗口合成，Mica 永远画不出来。
        // 需要"不透明"的档位自己调用 blur(hwnd, false)。
        let _ = blur(hwnd, true);
        accent(hwnd, ACCENT_DISABLED, false);
        let _ = set_u32(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE);
    }

    /// 应用指定模式，返回「客户区是否需要透出」
    unsafe fn apply_mode(hwnd: isize, mode: u32, dark: bool) -> bool {
        reset(hwnd);
        let mut hr_extend = -1;
        let mut hr_blur = -1;
        let mut backdrop = false;
        let translucent = match mode {
            // 2：玻璃合成 + 扩边框 + Mica —— 三者齐备才可能画出来
            2 => {
                hr_extend = extend(hwnd, true);
                backdrop = set_backdrop(hwnd, DWMSBT_MAINWINDOW);
                true
            }
            // 3：Acrylic 亚克力（DWMSBT_TRANSIENTWINDOW），同样扩边框
            3 => {
                hr_extend = extend(hwnd, true);
                backdrop = set_backdrop(hwnd, DWMSBT_TRANSIENTWINDOW);
                true
            }
            // 4：SetWindowCompositionAttribute 亚克力（未文档化接口）
            4 => {
                hr_extend = extend(hwnd, true);
                accent(hwnd, ACCENT_ENABLE_ACRYLICBLURBEHIND, dark);
                true
            }
            // 1（默认）：不透明，浅色下最清晰
            _ => {
                hr_blur = blur(hwnd, false);
                false
            }
        };
        let _ = set_u32(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
        let _ = set_u32(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, dark as u32);
        super::diag(&format!(
            "mica: 模式{mode} dark={dark} extend={hr_extend} blur={hr_blur} backdrop={backdrop}"
        ));
        translucent
    }

    /// 档位显示名，侧栏底部常驻显示「背景模式 N · 名称」
    pub fn mode_name(m: u32) -> &'static str {
        match m {
            2 => "云母",
            3 => "系统亚克力",
            4 => "亚克力",
            _ => "不透明",
        }
    }

    /// 启动时把 ini 里记住的背景模式塞进来，必须在首次 try_apply 之前调用。
    /// 越界或没记住则保持默认 1（不透明）。
    pub fn restore_mode(saved: Option<u32>) {
        if let Some(m) = saved {
            if (1..=MODE_COUNT).contains(&m) {
                MODE.store(m, Ordering::Relaxed);
                super::diag(&format!("mica: 恢复记住的背景模式 {m}"));
            }
        }
    }

    pub fn current_mode() -> u32 {
        let m = MODE.load(Ordering::Relaxed);
        if (1..=MODE_COUNT).contains(&m) {
            m
        } else {
            1
        }
    }

    /// 切到下一档（1→2→…→6→1），返回新模式
    pub fn cycle_mode() -> u32 {
        let next = current_mode() % MODE_COUNT + 1;
        MODE.store(next, Ordering::Relaxed);
        next
    }

    /// 客户区是否需要透出（决定 clear_color 与各层 alpha）
    pub fn translucent() -> bool {
        TRANSLUCENT.load(Ordering::Relaxed)
    }

    /// 读一次系统「透明效果」开关：None = 读不到
    pub fn transparency_on() -> Option<bool> {
        transparency_enabled().map(|v| v != 0)
    }

    /// 退回不透明窗口（透明效果关掉时用）
    pub fn teardown() {
        if let Some(hwnd) = find_window() {
            unsafe {
                reset(hwnd);
            }
            TRANSLUCENT.store(false, Ordering::Relaxed);
        }
    }

    /// 枚举本进程的顶层窗口：优先取 winit 主窗口（类名 "Window Class"），
    /// 跳过事件循环内部用的 "Winit Thread Event Target"。
    struct Search {
        found: isize,
        fallback: isize,
    }

    extern "system" fn enum_cb(hwnd: isize, lparam: isize) -> i32 {
        let search = unsafe { &mut *(lparam as *mut Search) };
        unsafe {
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != GetCurrentProcessId() {
                return 1;
            }
            let mut buf = [0u16; 128];
            let n = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            let name = if n > 0 {
                String::from_utf16_lossy(&buf[..n as usize])
            } else {
                String::new()
            };
            if name.contains("Event Target") {
                return 1;
            }
            if name == "Window Class" || name.contains("winit") || name.contains("eframe") {
                search.found = hwnd;
                return 0;
            }
            if search.fallback == 0 {
                search.fallback = hwnd;
            }
            1
        }
    }

    fn find_window() -> Option<isize> {
        let mut search = Search { found: 0, fallback: 0 };
        unsafe {
            EnumWindows(enum_cb, &mut search as *mut Search as isize);
        }
        let hwnd = if search.found != 0 { search.found } else { search.fallback };
        if hwnd == 0 { None } else { Some(hwnd) }
    }

    /// 重新按当前模式设置（切模式 / 切深浅 / 钉住时调用），返回是否需要透出
    pub fn reapply(dark: bool) -> bool {
        if std::env::var_os("SHIPFEA_NO_MICA").is_some() {
            return false;
        }
        let Some(hwnd) = find_window() else {
            return false;
        };
        let on = unsafe { apply_mode(hwnd, current_mode(), dark) };
        TRANSLUCENT.store(on, Ordering::Relaxed);
        on
    }

    pub fn set_dark(dark: bool) {
        reapply(dark);
    }

    pub fn try_apply(verbose: bool) -> bool {
        if std::env::var_os("SHIPFEA_NO_MICA").is_some() {
            if verbose {
                super::diag("mica: SHIPFEA_NO_MICA 已设置，按不透明处理");
            }
            TRANSLUCENT.store(false, Ordering::Relaxed);
            return false;
        }
        // 起始模式只在第一次调用时确定，之后由 F10 / 环境变量自行维护
        if !MODE_INITED.swap(true, Ordering::Relaxed) {
            // 不在这里强写 1：restore_mode 已经把 ini 里记住的档塞进来了（没记住时仍是 1），
            // 环境变量 SHIPFEA_MICA_MODE 优先级最高，用来临时压过记忆值。
            if let Ok(v) = std::env::var("SHIPFEA_MICA_MODE") {
                if let Ok(m) = v.trim().parse::<u32>() {
                    if (1..=MODE_COUNT).contains(&m) {
                        MODE.store(m, Ordering::Relaxed);
                    }
                }
            }
        }
        let build = os_build();
        let tray = transparency_enabled();
        if verbose {
            super::diag(&format!(
                "mica: 系统 build={build}，模式={}，透明效果={tray:?}",
                current_mode()
            ));
        }
        if build != 0 && build < 22000 {
            if verbose {
                super::diag("mica: 不是 Win11（build < 22000），按不透明处理");
            }
            TRANSLUCENT.store(false, Ordering::Relaxed);
            return false;
        }
        if tray == Some(0) && matches!(current_mode(), 2 | 3 | 4) {
            if verbose {
                super::diag("mica: 系统「透明效果」已关闭，Mica 不会绘制，按不透明处理");
            }
            TRANSLUCENT.store(false, Ordering::Relaxed);
            return false;
        }
        let Some(hwnd) = find_window() else {
            if verbose {
                super::diag("mica: 未枚举到本进程顶层窗口");
            }
            return false;
        };
        let on = unsafe { apply_mode(hwnd, current_mode(), super::dark()) };
        if verbose {
            super::diag(&format!(
                "mica: 模式 {} 应用完成，backdrop 读回 {:?}，需透出={on}",
                current_mode(),
                unsafe { get_u32(hwnd, DWMWA_SYSTEMBACKDROP_TYPE) }
            ));
        }
        TRANSLUCENT.store(on, Ordering::Relaxed);
        on
    }
}


fn main() {
    install_diagnostics();

    diag("step1: 读取窗口图标");
    let icon = load_icon();
    diag("step2: 构造 NativeOptions（glow/OpenGL 后端）");
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(WINDOW_SIZE)
            .with_min_inner_size(MIN_WINDOW_SIZE)
            .with_icon(icon)
            .with_transparent(true)
            .with_title(concat!("船舶有限元工具箱 v", env!("CARGO_PKG_VERSION"))),
        ..Default::default()
    };

    diag("step3: run_native 进入事件循环");
    match eframe::run_native(
        concat!("船舶有限元工具箱 v", env!("CARGO_PKG_VERSION")),
        options,
        Box::new(|cc| {
            diag("step4: 创建 App（注册字体）");
            Ok(Box::new(App::new(cc)))
        }),
    ) {
        Ok(()) => diag("exit: 正常关闭"),
        Err(e) => {
            diag(&format!("exit: run_native 失败 -> {e}"));
            native_msgbox(
                "船舶有限元工具箱 · 启动失败",
                &format!(
                    "窗口/图形上下文创建失败：\n\n{e}\n\n\
                     常见原因：显卡驱动异常、无 OpenGL 支持（远程桌面/基本显示驱动）、\
                     或被安全软件阻止创建窗口。\n\n请把这段文字截图反馈。"
                ),
            );
        }
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;

    /// 4K + 200%：显示器报 1080 逻辑高（=物理 2160），1.15 排 1000 点内容刚好差一点，压到 ~1.0
    #[test]
    fn zoom_fits_when_4k_at_200_percent() {
        let z = zoom_for_screen(1080.0, 2.0, 1.15);
        assert!(z < 1.15 && z > 0.99, "实际 {z}");
        assert!(1000.0 * z <= 1080.0 * 0.94, "压完仍放不下：{z}");
    }

    /// 1080P / 2K / 4K 150%：装得下就保持 1.15，不无谓缩小
    #[test]
    fn zoom_kept_when_screen_is_tall_enough() {
        assert_eq!(zoom_for_screen(1080.0, 1.0, 1.15), 1.15);
        assert_eq!(zoom_for_screen(1440.0, 1.0, 1.15), 1.15);
        assert_eq!(zoom_for_screen(1440.0, 1.5, 1.15), 1.15);
        assert_eq!(zoom_for_screen(864.0, 1.25, 1.15), 1.15);
    }

    /// 4K + 300%：物理上怎么压都不够，只压到下限，剩下靠滚动条，不把字缩成蚂蚁
    #[test]
    fn zoom_has_floor_when_hopeless() {
        let z = zoom_for_screen(720.0, 3.0, 1.15);
        assert!((z - 1.15 * 0.82).abs() < 1e-3, "实际 {z}");
    }

    /// 拿不到显示器尺寸时别把界面搞成 0
    #[test]
    fn zoom_survives_missing_monitor() {
        assert_eq!(zoom_for_screen(0.0, 2.0, 1.15), 1.15);
        assert_eq!(zoom_for_screen(1080.0, 0.0, 1.15), 1.15);
    }
}
