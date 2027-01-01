#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! 船舶有限元工具箱 · GPUI 版
//!
//! 界面换成 GPUI（GPU 渲染）+ 系统 DWM 材质（Mica），计算逻辑与 egui 版共用 `src/logic.rs`。
//! 主题只保留浅色 / 深色 / 跟随系统三档，不再做透明度换挡。

#[path = "../../src/logic.rs"]
#[allow(dead_code)]
mod logic;

use gpui::prelude::*;
use gpui::*;
use gpui_base::input::{Textarea, TextareaState};
use gpui_component::input::{Input, InputState};
use gpui_component::theme::{Theme as UiTheme, ThemeMode};
use gpui_platform::application;

const FONT: &[u8] = include_bytes!("../../assets/font_shipfea.otf");
const FONT_FAMILY: &str = "ShipFEA Sans";
const APP_VERSION: &str = "2.0.0";
const AUTHOR: &str = "王岩浩";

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

/// 常用粗牙螺纹：(公称直径, 螺距, 有效直径 de, 有效面积 Ae)
const BOLTS: [(f64, f64, f64, u32); 28] = [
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

// ==================== 配色 ====================

#[derive(Clone, Copy)]
struct Pal {
    bg: u32,
    pane: u32,
    card: u32,
    field: u32,
    text: u32,
    muted: u32,
    faint: u32,
    accent: u32,
    accent_light: u32,
    border: u32,
    teal: u32,
    warn: u32,
}

fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            bg: 0x14171C,
            pane: 0x161A20,
            card: 0x1B1F26,
            field: 0x232830,
            text: 0xE7EAF0,
            muted: 0xA0A8B4,
            faint: 0x6F7783,
            accent: 0x4C8DFF,
            accent_light: 0x23324A,
            border: 0x2A3039,
            teal: 0x3FBFA0,
            warn: 0xF0A24B,
        }
    } else {
        Pal {
            bg: 0xF2F4F8,
            pane: 0xF7F9FC,
            card: 0xFFFFFF,
            field: 0xF2F5FA,
            text: 0x1B2130,
            muted: 0x78829A,
            faint: 0xA3ABBB,
            accent: 0x2F6BFF,
            accent_light: 0xEAF0FF,
            border: 0xE2E7F0,
            teal: 0x0E9C86,
            warn: 0xC4701A,
        }
    }
}

/// 背景叠加透明度：留一点让 DWM 的 Mica 透出来
fn veil(color: u32, alpha: u32) -> u32 {
    (color << 8) | alpha
}

// ==================== 通用小件 ====================

fn card(p: Pal) -> Div {
    div()
        .flex()
        .flex_col()
        .p(px(16.))
        .rounded_md()
        .bg(rgb(p.card))
        .border_1()
        .border_color(rgb(p.border))
}

fn card_title(title: &str, hint: Option<&str>, right: Option<String>, p: Pal) -> Div {
    let mut head = div()
        .flex()
        .flex_row()
        .items_start()
        .justify_between()
        .gap(px(12.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(SharedString::from(title.to_string())),
                )
                .child(match hint {
                    Some(h) => div()
                        .text_size(px(12.))
                        .text_color(rgb(p.muted))
                        .child(SharedString::from(h.to_string())),
                    None => div().h(px(0.)),
                }),
        );
    if let Some(r) = right {
        head = head.child(
            div()
                .text_size(px(11.5))
                .text_color(rgb(p.muted))
                .child(SharedString::from(r)),
        );
    }
    head
}

fn label(text: &str, p: Pal) -> Div {
    div()
        .text_size(px(11.5))
        .text_color(rgb(p.muted))
        .child(SharedString::from(text.to_string()))
}

/// 带标签的单行输入框
fn field(label_text: &str, state: &Entity<InputState>, p: Pal) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(label(label_text, p))
        .child(
            div()
                .h(px(36.))
                .rounded_md()
                .bg(rgb(p.field))
                .border_1()
                .border_color(rgb(p.border))
                .px(px(9.))
                .flex()
                .items_center()
                .text_size(px(14.))
                .text_color(rgb(p.text))
                .child(Input::new(state).appearance(false).bordered(false)),
        )
}

/// 数值结果框
fn metric(title: &str, value: String, unit: &str, color: u32, p: Pal) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .p(px(12.))
        .rounded_md()
        .bg(rgb(p.field))
        .border_1()
        .border_color(rgb(p.border))
        .child(label(title, p))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(5.))
                .child(
                    div()
                        .text_size(px(21.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(color))
                        .child(SharedString::from(value)),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgb(p.faint))
                        .child(SharedString::from(unit.to_string())),
                ),
        )
}

/// 胶囊按钮（浅底、点击变色）
fn chip(id: String, text: &str, on: bool, p: Pal) -> Stateful<Div> {
    let (bg, fg) = if on {
        (p.accent, 0xFFFFFF)
    } else {
        (p.field, p.muted)
    };
    div()
        .id(SharedString::from(id))
        .flex()
        .items_center()
        .h(px(27.))
        .px(px(11.))
        .rounded_md()
        .bg(rgb(bg))
        .border_1()
        .border_color(rgb(if on { p.accent } else { p.border }))
        .text_size(px(12.))
        .text_color(rgb(fg))
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(if on { p.accent } else { p.accent_light })))
        .child(SharedString::from(text.to_string()))
}

/// 主按钮
fn primary_btn(id: &str, text: &str, p: Pal) -> Stateful<Div> {
    div()
        .id(SharedString::from(id.to_string()))
        .flex()
        .items_center()
        .h(px(34.))
        .px(px(16.))
        .rounded_md()
        .bg(rgb(p.accent))
        .text_size(px(13.))
        .text_color(rgb(0xFFFFFF))
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(p.accent_light)).text_color(rgb(p.accent)))
        .child(SharedString::from(text.to_string()))
}

/// 次按钮
fn ghost_btn(id: &str, text: &str, p: Pal) -> Stateful<Div> {
    div()
        .id(SharedString::from(id.to_string()))
        .flex()
        .items_center()
        .h(px(34.))
        .px(px(16.))
        .rounded_md()
        .bg(rgb(p.field))
        .border_1()
        .border_color(rgb(p.border))
        .text_size(px(13.))
        .text_color(rgb(p.muted))
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(p.accent_light)).text_color(rgb(p.accent)))
        .child(SharedString::from(text.to_string()))
}

fn hint_line(text: &str, p: Pal) -> Div {
    div()
        .text_size(px(11.5))
        .text_color(rgb(p.faint))
        .child(SharedString::from(text.to_string()))
}

// ==================== 线型页定义 ====================

fn line_labels(mode: usize) -> [&'static str; 3] {
    match mode {
        0 => ["X 偏移", "Y 偏移", "自定义 Z"],
        1 => ["自定义 X", "Y 偏移", "Z 偏移"],
        _ => ["X 偏移", "自定义 Y", "Z 偏移"],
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
        0 => "X= 1200.50  Y= -32.40\nX= 1240.00  Y= -30.10\nX= 1280.00  Y= -27.60\nX= 1320.00  Y= -24.90\nX= 1360.00  Y= -22.10\nX= 1400.00  Y= -19.20",
        1 => "Y= 3400.00  Z= -18.20\nY= 3480.00  Z= -15.60\nY= 3560.00  Z= -12.90\nY= 3640.00  Z= -10.10\nY= 3720.00  Z= -7.40\nY= 3800.00  Z= -4.60",
        _ => "X= 3200.00  Z= -2.40\nX= 3280.00  Z= -2.30\nX= 3360.00  Z= -2.20\nX= 3440.00  Z= -2.10\nX= 3520.00  Z= -2.00\nX= 3600.00  Z= -1.90",
    }
}

// ==================== 应用状态 ====================

struct Toolbox {
    page: usize,
    /// 0 浅色 / 1 深色 / 2 跟随系统
    theme: u8,
    status: String,
    status_ok: bool,
    /// 组件主题是否已跟随深浅色同步过
    theme_synced: Option<bool>,

    // 线型坐标提取
    line_mode: usize,
    line_f: [Entity<InputState>; 3],
    line_raw: Entity<TextareaState>,
    line_out: String,
    line_note: String,

    // 球扁钢等效
    bulb_h: Entity<InputState>,
    bulb_t: Entity<InputState>,
    bulb_mode: usize,

    // 锚泊板厚
    plate_t: Entity<InputState>,

    // 分力计算器
    force_f: Entity<InputState>,
    force_angle: Entity<InputState>,

    // 螺栓力转换
    bolt_start: Entity<InputState>,
    bolt_raw: Entity<TextareaState>,
    bolt_rows: Vec<[Entity<InputState>; 4]>,
    bolt_note: String,
    bolt_error: String,

    _subs: Vec<Subscription>,
}

impl Toolbox {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut subs = Vec::new();

        let mk = |window: &mut Window, cx: &mut Context<Self>, v: &str| {
            cx.new(|cx| InputState::new(window, cx).default_value(v.to_string()))
        };
        let mk_text = |window: &mut Window, cx: &mut Context<Self>, v: &str| {
            cx.new(|cx| {
                TextareaState::new(window, cx)
                    .default_value(v.to_string())
                    .auto_grow(4, 9)
            })
        };

        let line_f = [
            mk(window, cx, "0"),
            mk(window, cx, "0"),
            mk(window, cx, "0"),
        ];
        let line_raw = mk_text(window, cx, "");
        let bulb_h = mk(window, cx, "200");
        let bulb_t = mk(window, cx, "10");
        let plate_t = mk(window, cx, "14");
        let force_f = mk(window, cx, "100");
        let force_angle = mk(window, cx, "30");
        let bolt_start = mk(window, cx, "130001");
        let bolt_raw = mk_text(window, cx, "");

        let mut all_inputs: Vec<Entity<InputState>> = vec![
            line_f[0].clone(),
            line_f[1].clone(),
            line_f[2].clone(),
            bulb_h.clone(),
            bulb_t.clone(),
            plate_t.clone(),
            force_f.clone(),
            force_angle.clone(),
            bolt_start.clone(),
        ];
        for e in all_inputs.drain(..) {
            subs.push(cx.observe(&e, |_, _, cx| cx.notify()));
        }
        subs.push(cx.observe(&line_raw, |_, _, cx| cx.notify()));
        subs.push(cx.observe(&bolt_raw, |_, _, cx| cx.notify()));

        let dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let _ = dark;

        let mut app = Self {
            page: 0,
            theme: 2,
            status: "就绪".to_string(),
            status_ok: true,
            theme_synced: None,
            line_mode: 0,
            line_f,
            line_raw,
            line_out: String::new(),
            line_note: String::new(),
            bulb_h,
            bulb_t,
            bulb_mode: 0,
            plate_t,
            force_f,
            force_angle,
            bolt_start,
            bolt_raw,
            bolt_rows: Vec::new(),
            bolt_note: String::new(),
            bolt_error: String::new(),
            _subs: subs,
        };
        app.status = "就绪".to_string();
        cx.observe_window_appearance(window, |this, _window, cx| {
            if this.theme == 2 {
                cx.notify();
            }
        })
        .detach();
        app
    }

    fn is_dark(&self, window: &Window) -> bool {
        match self.theme {
            0 => false,
            1 => true,
            _ => matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        }
    }

    fn set_status(&mut self, text: impl Into<String>, ok: bool) {
        self.status = text.into();
        self.status_ok = ok;
    }

    fn value(cx: &gpui::App, e: &Entity<InputState>) -> String {
        e.read(cx).value().to_string()
    }

    fn text_value(cx: &gpui::App, e: &Entity<TextareaState>) -> String {
        e.read(cx).value().to_string()
    }

    // ---------- 侧栏 ----------
    fn sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>, p: Pal) -> Div {
        let mut side = div()
            .flex()
            .flex_col()
            .w(px(216.))
            .h_full()
            .bg(rgba(veil(p.pane, 0xE6)))
            .border_r_1()
            .border_color(rgb(p.border))
            .p(px(14.));

        side = side.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .w(px(30.))
                        .h(px(30.))
                        .rounded_md()
                        .bg(rgb(p.accent))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(15.))
                        .text_color(rgb(0xFFFFFF))
                        .child("⛴"),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text))
                                .child("船舶有限元工具箱"),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(rgb(p.faint))
                                .child(SharedString::from(format!("Ship FEA Toolbox v{APP_VERSION}"))),
                        ),
                ),
        );
        side = side.child(div().h(px(14.)));
        side = side.child(label("功能模块", p));
        side = side.child(div().h(px(8.)));

        for i in 0..6 {
            let on = i == self.page;
            side = side.child(
                div()
                    .id(SharedString::from(format!("nav-{i}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .h(px(36.))
                    .px(px(9.))
                    .mb(px(3.))
                    .rounded_md()
                    .bg(rgb(if on { p.accent_light } else { p.pane }))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(p.accent_light)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.page = i;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(3.))
                            .h(px(14.))
                            .rounded_md()
                            .bg(rgb(if on { p.accent } else { p.border })),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(if on { p.accent } else { p.muted }))
                            .child(PAGES[i]),
                    ),
            );
        }

        side = side.child(div().flex_1());
        side = side.child(
            div()
                .flex()
                .flex_row()
                .gap(px(6.))
                .child(chip("theme-0".into(), "浅色", self.theme == 0, p).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.theme = 0;
                        this.set_status("主题：浅色", true);
                        cx.notify();
                    },
                )))
                .child(chip("theme-1".into(), "深色", self.theme == 1, p).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.theme = 1;
                        this.set_status("主题：深色", true);
                        cx.notify();
                    },
                )))
                .child(chip("theme-2".into(), "跟随系统", self.theme == 2, p).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.theme = 2;
                        this.set_status("主题：跟随系统", true);
                        cx.notify();
                    }),
                )),
        );
        side = side.child(div().h(px(8.)));
        side = side.child(
            div()
                .text_size(px(10.5))
                .text_color(rgb(p.faint))
                .child("GPUI 渲染 · DWM 系统材质"),
        );

        let _ = window;
        side
    }

    // ---------- 页头 ----------
    fn page_head(&mut self, p: Pal) -> Div {
        div()
            .flex()
            .flex_row()
            .items_start()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(19.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text))
                            .child(PAGES[self.page]),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(p.muted))
                            .child(PAGE_SUBS[self.page]),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(24.))
                    .px(px(10.))
                    .rounded_md()
                    .bg(rgb(p.accent_light))
                    .text_size(px(11.5))
                    .text_color(rgb(p.accent))
                    .child(SharedString::from(format!("GPUI v{APP_VERSION}"))),
            )
    }

    // ---------- 页 0：线型坐标提取 ----------
    fn page_lines(&mut self, _window: &mut Window, cx: &mut Context<Self>, p: Pal) -> Div {
        let mode = self.line_mode;
        let labels = line_labels(mode);

        // 左侧：参数 + 原始文本
        let mut params = card(p)
            .child(card_title("坐标参数", Some(line_hint(mode)), None, p))
            .child(div().h(px(10.)));
        params = params.child(
            div()
                .flex()
                .flex_row()
                .gap(px(10.))
                .child(field(labels[0], &self.line_f[0], p))
                .child(field(labels[1], &self.line_f[1], p))
                .child(field(labels[2], &self.line_f[2], p)),
        );
        params = params.child(div().h(px(12.)));
        params = params.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(label("原始坐标文本", p))
                .child(
                    chip("line-sample".into(), "填充示例", false, p).on_click(cx.listener(
                        move |this, _, window, cx| {
                            let s = line_sample(this.line_mode);
                            let raw = this.line_raw.clone();
                            raw.update(cx, |st, cx| st.set_value(s, window, cx));
                            this.set_status("已填充示例数据", true);
                            cx.notify();
                        },
                    )),
                ),
        );
        params = params.child(div().h(px(8.)));
        params = params.child(
            div()
                .rounded_md()
                .bg(rgb(p.field))
                .border_1()
                .border_color(rgb(p.border))
                .p(px(8.))
                .h(px(200.))
.id(SharedString::from("scroll-0"))                .overflow_y_scroll()
                .text_size(px(12.5))
                .text_color(rgb(p.text))
                .child(Textarea::new(&self.line_raw)),
        );

        // 右侧：结果
        let out_text = if self.line_out.is_empty() {
            "转换结果将显示在这里，可直接改数值后再复制".to_string()
        } else {
            self.line_out.clone()
        };
        let out_color = if self.line_out.is_empty() { p.faint } else { p.text };
        let mut out = card(p)
            .child(card_title(
                "转换结果",
                Some(if self.line_note.is_empty() {
                    "每行 [X Y Z]"
                } else {
                    self.line_note.as_str()
                }),
                Some(if self.line_out.is_empty() {
                    String::new()
                } else {
                    format!(
                        "共 {} 个点",
                        self.line_out.lines().filter(|l| !l.trim().is_empty()).count()
                    )
                }),
                p,
            ))
            .child(div().h(px(10.)));
        out = out.child(
            div()
                .id("line-out")
                .flex_1()
                .rounded_md()
                .bg(rgb(p.field))
                .border_1()
                .border_color(rgb(p.border))
                .p(px(10.))
.id(SharedString::from("scroll-1"))                .overflow_y_scroll()
                .text_size(px(12.5))
                .text_color(rgb(out_color))
                .child(SharedString::from(out_text)),
        );

        let modes = ["水线面", "横剖面", "纵剖面"];
        let mut tabs = div().flex().flex_row().gap(px(8.));
        for (i, name) in modes.iter().enumerate() {
            tabs = tabs.child(chip(format!("line-tab-{i}"), name, mode == i, p).on_click(
                cx.listener(move |this, _, window, cx| {
                    this.line_mode = i;
                    // 换模式时字段回到默认值
                    for (k, st) in this.line_f.iter().enumerate() {
                        let _ = k;
                        st.update(cx, |s, cx| s.set_value("0", window, cx));
                    }
                    this.line_out.clear();
                    this.line_note.clear();
                    cx.notify();
                }),
            ));
        }

        let body = div()
            .flex()
            .flex_row()
            .gap(px(12.))
            .child(div().flex_1().child(params))
            .child(div().flex_1().child(out));

        let buttons = div()
            .flex()
            .flex_row()
            .gap(px(8.))
            .child(primary_btn("line-convert", "开始转换", p).on_click(cx.listener(
                |this, _, window, cx| {
                    let m = this.line_mode;
                    let raw = Toolbox::text_value(cx, &this.line_raw);
                    let f0 = Toolbox::value(cx, &this.line_f[0]);
                    let f1 = Toolbox::value(cx, &this.line_f[1]);
                    let f2 = Toolbox::value(cx, &this.line_f[2]);
                    let num = |t: &str| logic::parse_f64(t).unwrap_or(0.0);
                    let done: Result<logic::Converted, logic::ParseError> = match m {
                        0 => logic::convert_waterline(&raw, num(&f0), num(&f1), f2.trim()),
                        1 => {
                            let ix = logic::parse_int(&f0).unwrap_or(0);
                            logic::convert_cross(&raw, ix, num(&f1), num(&f2))
                        }
                        _ => logic::convert_longitudinal(&raw, num(&f0), num(&f2), f1.trim()),
                    };
                    match done {
                        Ok(c) => {
                            this.line_out = c.lines.join("\n");
                            this.line_note = if c.skipped > 0 {
                                format!("已跳过 {} 行非坐标文本", c.skipped)
                            } else {
                                String::new()
                            };
                            let n = c.lines.len();
                            this.set_status(format!("转换完成：{n} 个点"), true);
                        }
                        Err(_) => {
                            this.line_out.clear();
                            this.line_note.clear();
                            this.set_status("没找到成对的坐标，请检查粘贴内容", false);
                        }
                    }
                    let _ = window;
                    cx.notify();
                },
            )))
            .child(ghost_btn("line-copy", "复制结果", p).on_click(cx.listener(
                |this, _, _, cx| {
                    if this.line_out.is_empty() {
                        this.set_status("还没有可复制的结果", false);
                    } else {
                        cx.write_to_clipboard(ClipboardItem::new_string(this.line_out.clone()));
                        this.set_status("转换结果已复制到剪贴板", true);
                    }
                    cx.notify();
                },
            )))
            .child(ghost_btn("line-clear", "一键清空", p).on_click(cx.listener(
                |this, _, window, cx| {
                    let raw = this.line_raw.clone();
                    raw.update(cx, |s, cx| s.set_value("", window, cx));
                    this.line_out.clear();
                    this.line_note.clear();
                    this.set_status("已清空", true);
                    cx.notify();
                },
            )));

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(tabs)
            .child(body)
            .child(buttons)
    }

    // ---------- 页 1：球扁钢等效 ----------
    fn page_bulb(&mut self, cx: &mut Context<Self>, p: Pal) -> Div {
        let mode = match self.bulb_mode {
            1 => logic::CorrosionMode::Mooring,
            2 => logic::CorrosionMode::Berthing,
            _ => logic::CorrosionMode::None,
        };

        let hp = logic::parse_f64(&Self::value(cx, &self.bulb_h));
        let tp = logic::parse_f64(&Self::value(cx, &self.bulb_t));
        let res = match (hp, tp) {
            (Some(h), Some(t)) => logic::bulb_equivalent(h, t),
            _ => None,
        };

        let mut top = card(p)
            .child(card_title(
                "球扁钢规格",
                Some("按 CSR / BV 规则等效为角钢，例 HP200×10 → 高度 200、腹板厚度 10"),
                None,
                p,
            ))
            .child(div().h(px(10.)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(10.))
                    .child(field("球扁钢高度 h'w（mm）", &self.bulb_h, p))
                    .child(field("腹板厚度 t'w（mm）", &self.bulb_t, p)),
            )
            .child(div().h(px(12.)))
            .child(label("腐蚀扣除方式（作用于 t1 / t2）", p))
            .child(div().h(px(6.)));

        let modes = [
            logic::CorrosionMode::None,
            logic::CorrosionMode::Mooring,
            logic::CorrosionMode::Berthing,
        ];
        let mut chips = div().flex().flex_row().gap(px(8.));
        for (i, m) in modes.iter().enumerate() {
            chips = chips.child(
                chip(format!("bulb-mode-{i}"), m.label(), self.bulb_mode == i, p).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.bulb_mode = i;
                        cx.notify();
                    }),
                ),
            );
        }
        top = top.child(chips);

        let tf_net = res.and_then(|r| logic::plate_net(r.tf, mode));
        let tw_net = res.and_then(|r| logic::plate_net(r.tw, mode));
        let suffix = if mode == logic::CorrosionMode::None {
            ""
        } else {
            "（扣后）"
        };

        let (bf, h, t1, t2, hw, alpha, cap) = match res {
            Some(r) => {
                let net = |v: Option<logic::PlateResult>, ori: f64| {
                    v.map(|x| logic::fmt2(x.tnet))
                        .unwrap_or_else(|| logic::fmt2(ori))
                };
                let cap = match (tf_net, tw_net) {
                    (Some(a), Some(b)) if mode != logic::CorrosionMode::None => format!(
                        "tf {} − {} ； tw {} − {}",
                        logic::fmt2(r.tf),
                        logic::fmt2(a.tc),
                        logic::fmt2(r.tw),
                        logic::fmt2(b.tc)
                    ),
                    _ => format!("tf {} ； tw {}", logic::fmt2(r.tf), logic::fmt2(r.tw)),
                };
                (
                    logic::fmt2(r.bf),
                    logic::fmt2(r.h),
                    net(tf_net, r.tf),
                    net(tw_net, r.tw),
                    logic::fmt2(r.hw),
                    r.alpha,
                    cap,
                )
            }
            None => (
                "--".to_string(),
                "--".to_string(),
                "--".to_string(),
                "--".to_string(),
                "--".to_string(),
                0.0,
                String::new(),
            ),
        };

        let result = card(p)
            .child(card_title("等效角钢参数", Some(mode.label()), None, p))
            .child(div().h(px(10.)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(10.))
                    .child(metric("bf（翼板宽度 W）", bf, "mm", p.text, p))
                    .child(metric("H（hw + tf）", h, "mm", p.text, p)),
            )
            .child(div().h(px(8.)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(10.))
                    .child(metric(
                        &format!("t1 翼板厚度{suffix}"),
                        t1,
                        "mm",
                        p.accent,
                        p,
                    ))
                    .child(metric(
                        &format!("t2 腹板厚度{suffix}"),
                        t2,
                        "mm",
                        p.accent,
                        p,
                    )),
            )
            .child(div().h(px(7.)))
            .child(hint_line(&cap, p))
            .child(div().h(px(3.)))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .child(SharedString::from(format!("hw = {} mm    α = {:.4}", hw, alpha))),
            );

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(top)
            .child(result)
    }

    // ---------- 页 2：锚泊板厚 ----------
    fn page_plate(&mut self, cx: &mut Context<Self>, p: Pal) -> Div {
        let res = logic::parse_f64(&Self::value(cx, &self.plate_t)).and_then(logic::plate_thickness);
        let pick = |f: fn(&logic::PlateResult) -> f64| {
            res.map(|r| logic::fmt2(f(&r)))
                .unwrap_or_else(|| "--".into())
        };

        let input = card(p)
            .child(card_title(
                "输入参数",
                Some("输入锚泊校核用原始板厚，按腐蚀余量折算净板厚"),
                Some("例：t=14 时 t_c=1.90、t_net=12.10".to_string()),
                p,
            ))
            .child(div().h(px(10.)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(10.))
                    .child(field("板厚 t（mm）", &self.plate_t, p))
                    .child(div().flex_1()),
            );

        let t = pick(|r| r.t);
        let tc = pick(|r| r.tc);
        let tnet = pick(|r| r.tnet);

        let result = card(p)
            .child(card_title(
                "计算结果",
                Some("锚泊腐蚀板厚扣除"),
                Some("t_net = t − t_c".to_string()),
                p,
            ))
            .child(div().h(px(10.)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(10.))
                    .child(metric("原始板厚 t", t, "mm", p.text, p))
                    .child(metric("腐蚀余量 t_c", tc, "mm", p.muted, p))
                    .child(metric("净板厚 t_net", tnet, "mm", p.accent, p)),
            );

        let rules = card(p)
            .child(card_title("扣除规则", Some("锚泊工况，与有限元锚泊计算一致"), None, p))
            .child(div().h(px(8.)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(hint_line("t ≤ 10 mm：t_c = 1.5 mm", p))
                    .child(hint_line("t > 10 mm：t_c = 0.1 t + 0.5 mm，且不超过 3.2 mm", p))
                    .child(hint_line("净板厚 t_net = t − t_c；t ≤ 0 视为无效输入", p))
                    .child(hint_line("净板厚可直接用作锚泊工况板单元厚度", p)),
            );

        let list = [
            6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 25.0, 28.0, 30.0, 32.0, 35.0,
            38.0, 40.0,
        ];
        let mut table_rows = div().flex().flex_col().gap(px(2.));
        for v in list {
            if let Some(r) = logic::plate_thickness(v) {
                table_rows = table_rows.child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(6.))
                        .child(
                            div()
                                .w(px(52.))
                                .text_size(px(11.))
                                .text_color(rgb(p.muted))
                                .child(SharedString::from(format!("t={}", v as i32))),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(p.text))
                                .child(SharedString::from(format!(
                                    "{} / {}",
                                    logic::fmt2(r.tc),
                                    logic::fmt2(r.tnet)
                                ))),
                        ),
                );
            }
        }

        let quick = card(p)
            .child(card_title(
                "常用板厚速查",
                Some("t / t_c / t_net（mm）"),
                None,
                p,
            ))
            .child(div().h(px(8.)))
            .child(table_rows);

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(input)
            .child(result)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.))
                    .child(div().flex_1().child(rules))
                    .child(div().flex_1().child(quick)),
            )
    }

    // ---------- 页 3：分力计算器 ----------
    fn page_force(&mut self, cx: &mut Context<Self>, p: Pal) -> Div {
        let f = logic::parse_f64(&Self::value(cx, &self.force_f));
        let ang = logic::parse_f64(&Self::value(cx, &self.force_angle));
        let valid = matches!((f, ang), (Some(v), Some(_)) if v > 0.0);
        let (mut fx, mut fy) = (0.0, 0.0);
        if let (Some(v), Some(a)) = (f, ang) {
            let (x, y) = logic::force_components(v, a);
            fx = x;
            fy = y;
        }

        let mut input = card(p)
            .child(card_title(
                "输入参数",
                Some("逆时针为正，0° 水平向右，90° 垂直向上"),
                None,
                p,
            ))
            .child(div().h(px(10.)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(10.))
                    .child(field("合力 F（kN）", &self.force_f, p))
                    .child(field("与水平线夹角 θ（°）", &self.force_angle, p)),
            )
            .child(div().h(px(12.)))
            .child(label("常用角度", p))
            .child(div().h(px(6.)));

        let mut chips = div().flex().flex_row().gap(px(6.));
        for a in [0, 15, 30, 45, 60, 90] {
            let on = matches!(ang, Some(v) if (v - a as f64).abs() < 1e-6);
            chips = chips.child(chip(format!("ang-{a}"), &format!("{a}°"), on, p).on_click(
                cx.listener(move |this, _, window, cx| {
                    let st = this.force_angle.clone();
                    st.update(cx, |s, cx| s.set_value(a.to_string(), window, cx));
                    cx.notify();
                }),
            ));
        }
        input = input.child(chips);

        let check = if valid {
            format!(
                "校核：√(Fx² + Fy²) = {} kN，与合力一致",
                logic::fmt2((fx * fx + fy * fy).sqrt())
            )
        } else {
            "输入合力与角度后自动计算，无需点按钮".to_string()
        };

        let result = card(p)
            .child(card_title(
                "分力结果",
                None,
                Some("结果与输入同单位".to_string()),
                p,
            ))
            .child(div().h(px(10.)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(10.))
                    .child(metric(
                        "水平向右分力 Fx",
                        if valid {
                            logic::fmt2(fx)
                        } else {
                            "--".into()
                        },
                        "kN",
                        p.accent,
                        p,
                    ))
                    .child(metric(
                        "垂直向上分力 Fy",
                        if valid {
                            logic::fmt2(fy)
                        } else {
                            "--".into()
                        },
                        "kN",
                        p.teal,
                        p,
                    )),
            )
            .child(div().h(px(10.)))
            .child(hint_line(&check, p));

        div().flex().flex_col().gap(px(12.)).child(input).child(result)
    }

    // ---------- 页 4：螺栓有效面积 ----------
    fn page_bolts(&mut self, p: Pal) -> Div {
        let mk_col = |start: usize, end: usize, p: Pal| {
            let mut col = div().flex().flex_col().gap(px(3.));
            col = col.child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(46.))
                            .text_size(px(11.))
                            .text_color(rgb(p.muted))
                            .child("规格"),
                    )
                    .child(
                        div()
                            .w(px(52.))
                            .text_size(px(11.))
                            .text_color(rgb(p.muted))
                            .child("螺距 P"),
                    )
                    .child(
                        div()
                            .w(px(58.))
                            .text_size(px(11.))
                            .text_color(rgb(p.muted))
                            .child("de（mm）"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(11.))
                            .text_color(rgb(p.muted))
                            .child("Ae（mm²）"),
                    ),
            );
            for (d, pitch, de, ae) in BOLTS[start..end].iter() {
                col = col.child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(8.))
                        .child(
                            div()
                                .w(px(46.))
                                .text_size(px(12.))
                                .text_color(rgb(p.text))
                                .child(SharedString::from(format!("M{}", *d as i32))),
                        )
                        .child(
                            div()
                                .w(px(52.))
                                .text_size(px(12.))
                                .text_color(rgb(p.muted))
                                .child(SharedString::from(logic::fmt2(*pitch))),
                        )
                        .child(
                            div()
                                .w(px(58.))
                                .text_size(px(12.))
                                .text_color(rgb(p.muted))
                                .child(SharedString::from(logic::fmt2(*de))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(12.))
                                .text_color(rgb(p.accent))
                                .child(SharedString::from(logic::fmt2(*ae as f64))),
                        ),
                );
            }
            col
        };

        card(p)
            .child(card_title(
                "螺栓有效直径与螺纹处有效面积",
                Some("常用粗牙螺纹，de 为螺纹处有效直径，Ae 为有效截面积"),
                None,
                p,
            ))
            .child(div().h(px(10.)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(18.))
                    .child(div().flex_1().child(mk_col(0, 14, p)))
                    .child(div().flex_1().child(mk_col(14, BOLTS.len(), p))),
            )
            .child(div().h(px(10.)))
            .child(hint_line(
                "Ae ≈ π/4 × de²；表中数值取自常用规格表，可直接用于螺栓截面校核。",
                p,
            ))
    }

    // ---------- 页 5：螺栓力转换 ----------
    fn page_bolt_force(&mut self, window: &mut Window, cx: &mut Context<Self>, p: Pal) -> Div {
        let start_text = Self::value(cx, &self.bolt_start);
        let range = if self.bolt_rows.is_empty() {
            String::new()
        } else {
            let n = self.bolt_rows.len();
            let first = start_text.trim().to_string();
            let last = logic::parse_int(&first).map(|s| s + n as i64 - 1).unwrap_or(0);
            format!("共 {n} 行 → 节点 {first} – {last}")
        };

        let notice = div()
            .flex()
            .flex_col()
            .gap(px(3.))
            .p(px(10.))
            .rounded_md()
            .bg(rgb(p.accent_light))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.accent))
                    .child("请先在 Patran 中定义好螺栓的节点编号，以防导入失败"),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(rgb(p.accent))
                    .child("请提前插入足够数量的 ROW，否则螺栓数量超过 30 时数据会导入不全"),
            );

        let mut input = card(p)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.text))
                                    .child("输入数据"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(p.muted))
                                    .child("把 Excel 里的表格整块复制，粘到下方框里"),
                            ),
                    )
                    .child(if self.bolt_rows.is_empty() {
                        div().h(px(0.)).into_any_element()
                    } else {
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(p.faint))
                            .child(SharedString::from(range))
                            .into_any_element()
                    }),
            )
            .child(div().h(px(10.)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_end()
                    .gap(px(10.))
                    .child(
                        div()
                            .w(px(180.))
                            .child(field("起始节点编号", &self.bolt_start, p)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(hint_line(
                                "节点号按起始节点逐行 +1，与 Excel 的 No. 无关",
                                p,
                            )),
                    ),
            )
            .child(div().h(px(10.)))
            .child(
                div()
                    .rounded_md()
                    .bg(rgb(p.field))
                    .border_1()
                    .border_color(rgb(p.border))
                    .p(px(8.))
                    .h(px(150.))
.id(SharedString::from("scroll-2"))                    .overflow_y_scroll()
                    .text_size(px(12.5))
                    .text_color(rgb(p.text))
                    .child(Textarea::new(&self.bolt_raw)),
            );

        let mut msg = div().flex().flex_col().gap(px(2.));
        if !self.bolt_error.is_empty() {
            msg = msg.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.warn))
                    .child(SharedString::from(self.bolt_error.clone())),
            );
        } else if !self.bolt_note.is_empty() {
            msg = msg.child(
                div()
                    .text_size(px(11.5))
                    .text_color(rgb(p.muted))
                    .child(SharedString::from(self.bolt_note.clone())),
            );
        }

        let actions = div()
            .flex()
            .flex_row()
            .gap(px(8.))
            .items_center()
            .child(primary_btn("bolt-convert", "开始转换", p).on_click(cx.listener(
                |this, _, window, cx| {
                    let raw = Toolbox::text_value(cx, &this.bolt_raw);
                    let start = logic::parse_int(&Toolbox::value(cx, &this.bolt_start)).unwrap_or(0);
                    match logic::parse_bolt_force(&raw, start) {
                        Ok(parsed) => {
                            let n = parsed.rows.len();
                            let mut rows: Vec<[Entity<InputState>; 4]> = Vec::with_capacity(n);
                            for r in parsed.rows {
                                let node = this.mk_input(window, cx, &r.node);
                                let fx = this.mk_input(window, cx, &r.fx);
                                let fy = this.mk_input(window, cx, &r.fy);
                                let rz = this.mk_input(window, cx, &r.rz);
                                rows.push([node, fx, fy, rz]);
                            }
                            this.bolt_rows = rows;
                            let mut note = format!("共解析 {n} 行");
                            if parsed.skipped > 0 {
                                note.push_str(&format!("，跳过 {} 行非数据行", parsed.skipped));
                            }
                            if !parsed.missing.is_empty() {
                                note.push_str(&format!("；未给出的列按 0 补：{}", parsed.missing.join("、")));
                            }
                            this.bolt_note = note;
                            this.bolt_error.clear();
                            this.set_status(format!("螺栓力已转换：{n} 行"), true);
                        }
                        Err(e) => {
                            this.bolt_rows.clear();
                            this.bolt_note.clear();
                            this.bolt_error = e.clone();
                            this.set_status(e, false);
                        }
                    }
                    cx.notify();
                },
            )))
            .child(ghost_btn("bolt-clear", "一键清空", p).on_click(cx.listener(
                |this, _, window, cx| {
                    // 起始节点编号不清：同一条船的螺栓位置固定
                    this.bolt_rows.clear();
                    this.bolt_note.clear();
                    this.bolt_error.clear();
                    let raw = this.bolt_raw.clone();
                    raw.update(cx, |s, cx| s.set_value("", window, cx));
                    this.set_status("已清空（起始节点编号保留）", true);
                    cx.notify();
                },
            )))
            .child(ghost_btn("bolt-paste", "从剪贴板粘贴", p).on_click(cx.listener(
                |this, _, window, cx| {
                    if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
                        let raw = this.bolt_raw.clone();
                        raw.update(cx, |s, cx| s.set_value(text, window, cx));
                        this.set_status("已从剪贴板读入数据", true);
                    } else {
                        this.set_status("剪贴板里没有文本", false);
                    }
                    cx.notify();
                },
            )))
            .child(div().flex_1())
            .child(if self.bolt_rows.is_empty() {
                ghost_btn("bolt-export", "导出螺栓力", p).into_any_element()
            } else {
                primary_btn("bolt-export", "导出螺栓力", p)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let mut rows: Vec<logic::BoltRow> = Vec::with_capacity(this.bolt_rows.len());
                        for r in &this.bolt_rows {
                            rows.push(logic::BoltRow {
                                node: Toolbox::value(cx, &r[0]),
                                fx: Toolbox::value(cx, &r[1]),
                                fy: Toolbox::value(cx, &r[2]),
                                rz: Toolbox::value(cx, &r[3]),
                            });
                        }
                        let csv = logic::bolts_to_csv(&rows);
                        match file_dialog::save_csv("bolt_force.csv") {
                            Some(path) => match std::fs::write(&path, csv) {
                                Ok(_) => this.set_status(
                                    format!("已导出：{}", path.display()),
                                    true,
                                ),
                                Err(e) => this.set_status(format!("写入失败：{e}"), false),
                            },
                            None => this.set_status("已取消导出", false),
                        }
                        let _ = cx;
                    }))
                    .into_any_element()
            });

        // 结果表
        let mut table = card(p).child(card_title(
            "节点力列表",
            Some("可直接在表格里改数值，改完再导出"),
            Some(if self.bolt_rows.is_empty() {
                String::new()
            } else {
                format!("共 {} 个点", self.bolt_rows.len())
            }),
            p,
        ));
        if self.bolt_rows.is_empty() {
            table = table
                .child(div().h(px(10.)))
                .child(
                    div()
                        .h(px(80.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.5))
                        .text_color(rgb(p.faint))
                        .child("还没有数据，先粘贴 Excel 表格再点「开始转换」"),
                );
        } else {
            let mut head = div()
                .flex()
                .flex_row()
                .gap(px(8.))
                .pt(px(10.))
                .pb(px(4.));
            for (i, name) in ["Node", "Fxi(kN)", "Fyi(kN)", "Ri(kN)"].iter().enumerate() {
                let w = if i == 0 { 100.0 } else { 0.0 };
                head = head.child(
                    div()
                        .when(w > 0.0, |d| d.w(px(w)))
                        .when(w == 0.0, |d| d.flex_1())
                        .text_size(px(11.))
                        .text_color(rgb(p.muted))
                        .child(SharedString::from(name.to_string())),
                );
            }
            table = table.child(head);

            let mut rows = div().id("bolt-rows").flex().flex_col().gap(px(4.));
            for (i, row) in self.bolt_rows.iter().enumerate() {
                let mut line = div().flex().flex_row().gap(px(8.)).items_center();
                for (k, e) in row.iter().enumerate() {
                    let cell = div()
                        .when(k == 0, |d| d.w(px(100.)))
                        .when(k > 0, |d| d.flex_1())
                        .h(px(30.))
                        .rounded_md()
                        .bg(rgb(p.field))
                        .border_1()
                        .border_color(rgb(p.border))
                        .px(px(7.))
                        .flex()
                        .items_center()
                        .text_size(px(12.))
                        .text_color(rgb(if k == 0 { p.muted } else { p.text }))
                        .child(Input::new(e).appearance(false).bordered(false));
                    line = line.child(cell);
                }
                let _ = i;
                rows = rows.child(line);
            }
            table = table.child(
                div()
                    .flex_1()
                    .min_h(px(0.))
.id(SharedString::from("scroll-3"))                    .overflow_y_scroll()
                    .child(rows),
            );
        }

        let _ = window;
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(notice)
            .child(input)
            .child(msg)
            .child(actions)
            .child(table)
    }

    fn mk_input(&mut self, window: &mut Window, cx: &mut Context<Self>, v: &str) -> Entity<InputState> {
        let e = cx.new(|cx| InputState::new(window, cx).default_value(v.to_string()));
        let sub = cx.observe(&e, |_, _, cx| cx.notify());
        self._subs.push(sub);
        e
    }

    // ---------- 状态栏 ----------
    fn status_bar(&self, p: Pal) -> Div {
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .h(px(30.))
            .px(px(14.))
            .bg(rgba(veil(p.pane, 0xE6)))
            .border_t_1()
            .border_color(rgb(p.border))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(7.))
                    .child(
                        div()
                            .w(px(7.))
                            .h(px(7.))
                            .rounded_full()
                            .bg(rgb(if self.status_ok { p.teal } else { p.warn })),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(p.muted))
                            .child(SharedString::from(self.status.clone())),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(p.faint))
                    .child(SharedString::from(format!(
                        "作者 {AUTHOR} · GPUI v{APP_VERSION}"
                    ))),
            )
    }
}

impl Render for Toolbox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = self.is_dark(window);
        if self.theme_synced != Some(dark) {
            UiTheme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
            self.theme_synced = Some(dark);
        }
        let p = pal(dark);

        let body: Div = match self.page {
            0 => self.page_lines(window, cx, p),
            1 => self.page_bulb(cx, p),
            2 => self.page_plate(cx, p),
            3 => self.page_force(cx, p),
            4 => self.page_bolts(p),
            _ => self.page_bolt_force(window, cx, p),
        };

        let side = self.sidebar(window, cx, p);
        let head = self.page_head(p);
        let bar = self.status_bar(p);

        div()
            .flex()
            .flex_row()
            .size_full()
            .font_family(FONT_FAMILY)
            .bg(rgba(veil(p.bg, 0xCC)))
            .child(side)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .h_full()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(px(0.))
                            .gap(px(12.))
                            .p(px(18.))
.id(SharedString::from("scroll-4"))                            .overflow_y_scroll()
                            .id("content")
                            .child(head)
                            .child(body),
                    )
                    .child(bar),
            )
    }
}

// ==================== 另存为对话框 ====================

#[cfg(windows)]
mod file_dialog {
    //! 导出 csv 时弹系统「另存为」对话框（comdlg32!GetSaveFileNameW），不引入第三方库。
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;

    const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_EXPLORER: u32 = 0x0008_0000;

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

    pub fn save_csv(default_name: &str) -> Option<PathBuf> {
        let mut file_buf = vec![0u16; 1024];
        for (i, ch) in default_name
            .encode_utf16()
            .take(file_buf.len().saturating_sub(1))
            .enumerate()
        {
            file_buf[i] = ch;
        }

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

#[cfg(not(windows))]
mod file_dialog {
    use std::path::PathBuf;

    pub fn save_csv(default_name: &str) -> Option<PathBuf> {
        Some(std::env::current_dir().unwrap_or_default().join(default_name))
    }
}

// ==================== 入口 ====================

/// 按显示器可用区域决定窗口大小：4K / 2K / 1080P 都不出屏
fn fit_window(window: &mut Window, cx: &mut App) {
    let scale = window.scale_factor().max(0.5);
    let (mut aw, mut ah) = (1280.0_f32, 800.0_f32);
    if let Some(d) = window.display(cx) {
        let b = d.visible_bounds();
        let w = f32::from(b.size.width) / scale;
        let h = f32::from(b.size.height) / scale;
        if w > 400.0 && h > 300.0 {
            aw = w;
            ah = h;
        }
    }
    let w = 1270.0_f32.min((aw - 60.0).max(980.0));
    let h = 900.0_f32.min((ah - 70.0).max(620.0));
    window.resize(size(px(w), px(h)));
}

fn main() {
    application().run(|cx: &mut App| {
        gpui_component::init(cx);
        let _ = cx.text_system().add_fonts(vec![FONT.into()]);
        let bounds = Bounds::centered(None, size(px(1270.), px(900.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_background: WindowBackgroundAppearance::MicaBackdrop,
                window_min_size: Some(size(px(1024.), px(640.))),
                titlebar: Some(TitlebarOptions {
                    title: Some(SharedString::from("船舶有限元工具箱")),
                    appears_transparent: false,
                    traffic_light_position: None,
                }),
                ..Default::default()
            },
            |window, cx| {
                fit_window(window, cx);
                cx.new(|cx| Toolbox::new(window, cx))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
