//! 船舶有限元工具箱 · GPUI 界面原型
//!
//! 目的：只验证「同一套配色 / 布局 / 字体，在 GPUI（GPU 渲染）下长什么样」。
//! 不接任何计算逻辑：导航可点、主题可切，用来对比 egui 版的观感差异。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui::{
    App, Bounds, Context, SharedString, Window, WindowBounds, WindowOptions, div, prelude::*, px,
    rgb, size,
};
use gpui_platform::application;

/// 与主工程同一份思源黑体子集（OFL），保证字形一致
const FONT: &[u8] = include_bytes!("../../assets/font_shipfea.otf");
const FONT_FAMILY: &str = "ShipFEA Sans";

const PAGES: [&str; 6] = [
    "线型坐标提取",
    "球扁钢等效",
    "锚泊板厚计算",
    "分力计算器",
    "螺栓有效面积",
    "螺栓力转换",
];
const SUBS: [&str; 6] = [
    "PATRAN 水线面 / 横剖面 / 纵剖面坐标批量换算",
    "球扁钢按 CSR 规则等效为角钢，直接给出建模尺寸",
    "锚泊工况的腐蚀余量折算净板厚",
    "按夹角把合力分解为水平 / 垂直分力",
    "常用粗牙螺纹的有效直径与螺纹处有效面积",
    "Excel 螺栓力表格 → PATRAN 可导入的 CSV",
];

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
        }
    }
}

struct Preview {
    page: usize,
    dark: bool,
}

impl Preview {
    fn new() -> Self {
        Self {
            page: 0,
            dark: false,
        }
    }
}

impl Render for Preview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(self.dark);
        let page = self.page;

        // ---------- 侧栏 ----------
        let mut side = div()
            .flex()
            .flex_col()
            .w(px(214.))
            .h_full()
            .bg(rgb(p.pane))
            .px(px(16.))
            .pt(px(20.));

        side = side.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(px(34.))
                        .h(px(34.))
                        .rounded_lg()
                        .bg(rgb(p.accent))
                        .flex()
                        .justify_center()
                        .items_center()
                        .child(
                            div()
                                .text_size(px(16.))
                                .text_color(rgb(0xFFFFFF))
                                .child("船"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(16.5))
                                .text_color(rgb(p.text))
                                .child("船舶有限元工具箱"),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(rgb(p.faint))
                                .child("Ship FEA Toolbox · GPUI"),
                        ),
                ),
        );

        side = side.child(div().h(px(22.)));
        side = side.child(
            div()
                .text_size(px(11.5))
                .text_color(rgb(p.faint))
                .child("功能模块"),
        );
        side = side.child(div().h(px(8.)));

        for i in 0..6 {
            let on = i == page;
            side = side.child(
                div()
                    .id(SharedString::from(format!("nav-{i}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(38.))
                    .px(px(10.))
                    .rounded_md()
                    .bg(if on { rgb(p.accent_light) } else { rgb(p.pane) })
                    .hover(move |s| s.bg(rgb(p.accent_light)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.page = i;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(3.))
                            .h(px(15.))
                            .rounded_md()
                            .bg(if on { rgb(p.accent) } else { rgb(p.border) }),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(if on { rgb(p.accent) } else { rgb(p.muted) })
                            .child(PAGES[i]),
                    ),
            );
            side = side.child(div().h(px(2.)));
        }

        // ---------- 侧栏底部 ----------
        side = side.child(div().flex_1());
        side = side.child(
            div()
                .text_size(px(11.))
                .text_color(rgb(p.faint))
                .child("GPU 渲染 · 仅界面原型"),
        );
        side = side.child(div().h(px(14.)));

        side = side.child(
            div()
                .flex()
                .items_center()
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgb(p.faint))
                        .child("界面缩放"),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgb(p.faint))
                        .child("100%"),
                ),
        );
        side = side.child(div().h(px(8.)));
        side = side.child(
            div()
                .w(px(182.))
                .h(px(8.))
                .rounded_lg()
                .bg(rgb(p.border))
                .child(
                    div()
                        .w(px(112.))
                        .h(px(8.))
                        .rounded_lg()
                        .bg(rgb(p.accent)),
                ),
        );
        side = side.child(div().h(px(16.)));

        // 主题三段（GPUI 版把「跟随系统」先做成和浅色等价，只验证外观）
        let mut seg = div()
            .flex()
            .gap_1()
            .w(px(182.))
            .h(px(34.))
            .rounded_lg()
            .bg(rgb(p.field))
            .p_1();
        for (i, name) in ["浅色", "深色", "跟随系统"].iter().enumerate() {
            let on = (i == 1) == self.dark;
            seg = seg.child(
                div()
                    .id(SharedString::from(format!("theme-{i}")))
                    .flex_1()
                    .flex()
                    .justify_center()
                    .items_center()
                    .rounded_md()
                    .bg(if on { rgb(p.accent_light) } else { rgb(p.field) })
                    .hover(move |s| s.bg(rgb(p.accent_light)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if i != 2 {
                            this.dark = i == 1;
                            cx.notify();
                        }
                    }))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(if on { rgb(p.accent) } else { rgb(p.muted) })
                            .child(*name),
                    ),
            );
        }
        side = side.child(seg);
        side = side.child(div().h(px(14.)));

        // ---------- 主区 ----------
        let mut main = div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(p.bg))
            .px(px(28.))
            .pt(px(26.))
            .gap_3();

        main = main.child(
            div()
                .flex()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(22.))
                                .text_color(rgb(p.text))
                                .child(PAGES[page]),
                        )
                        .child(
                            div()
                                .text_size(px(13.5))
                                .text_color(rgb(p.muted))
                                .child(SUBS[page]),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .h(px(34.))
                                .px(px(14.))
                                .rounded_md()
                                .bg(rgb(p.accent_light))
                                .flex()
                                .items_center()
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(rgb(p.accent))
                                        .child("置顶"),
                                ),
                        )
                        .child(
                            div()
                                .h(px(34.))
                                .px(px(14.))
                                .rounded_md()
                                .bg(rgb(p.accent_light))
                                .flex()
                                .items_center()
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(rgb(p.accent))
                                        .child("GPUI 原型 v0.1"),
                                ),
                        ),
                ),
        );

        // 分隔线
        main = main.child(div().h(px(14.)).flex_none());
        let mut tabs = div().flex().gap_2();
        for (i, name) in ["水线面", "横剖面", "纵剖面"].iter().enumerate() {
            let on = i == 0;
            tabs = tabs.child(
                div()
                    .h(px(32.))
                    .px(px(16.))
                    .rounded_md()
                    .bg(if on { rgb(p.card) } else { rgb(p.bg) })
                    .border_1()
                    .border_color(if on { rgb(p.border) } else { rgb(p.bg) })
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(if on { rgb(p.text) } else { rgb(p.muted) })
                            .child(*name),
                    ),
            );
        }
        main = main.child(tabs);

        // 卡片 1：坐标参数
        main = main.child(
            div()
                .bg(rgb(p.card))
                .rounded_lg()
                .border_1()
                .border_color(rgb(p.border))
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(15.))
                                .text_color(rgb(p.text))
                                .child("坐标参数"),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(p.muted))
                                .child("把水线点换算到目标 Z 平面"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap_3()
                        .child(field(px(0.), "X 偏移", "0", p))
                        .child(field(px(0.), "Y 偏移", "0", p))
                        .child(field(px(0.), "自定义 Z", "0", p)),
                ),
        );

        // 卡片 2：原始坐标文本
        main = main.child(
            div()
                .bg(rgb(p.card))
                .rounded_lg()
                .border_1()
                .border_color(rgb(p.border))
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(15.))
                                        .text_color(rgb(p.text))
                                        .child("原始坐标文本"),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(rgb(p.muted))
                                        .child("每行一组 X= / Y=，表头、节点号等其他内容自动忽略"),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(rgb(p.accent))
                                .child("填充示例"),
                        ),
                )
                .child(
                    div()
                        .h(px(170.))
                        .rounded_md()
                        .bg(rgb(p.field))
                        .border_1()
                        .border_color(rgb(p.border))
                        .p_3()
                        .child(
                            div()
                                .text_size(px(14.))
                                .text_color(rgb(p.faint))
                                .child("在此粘贴 PATRAN 端点坐标，每行一组 X= / Y="),
                        ),
                ),
        );

        // 按钮行
        main = main.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .h(px(38.))
                        .px(px(20.))
                        .rounded_md()
                        .bg(rgb(p.accent))
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .text_size(px(14.))
                                .text_color(rgb(0xFFFFFF))
                                .child("开始转换"),
                        ),
                )
                .child(
                    div()
                        .h(px(38.))
                        .px(px(20.))
                        .rounded_md()
                        .bg(rgb(p.field))
                        .border_1()
                        .border_color(rgb(p.border))
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .text_size(px(14.))
                                .text_color(rgb(p.text))
                                .child("复制结果"),
                        ),
                )
                .child(
                    div()
                        .h(px(38.))
                        .px(px(20.))
                        .rounded_md()
                        .bg(rgb(p.field))
                        .border_1()
                        .border_color(rgb(p.border))
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .text_size(px(14.))
                                .text_color(rgb(p.text))
                                .child("一键清空"),
                        ),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(p.faint))
                        .child("Ctrl+Enter 转换"),
                ),
        );

        // 卡片 3：转换结果（空态）
        main = main.child(
            div()
                .flex_1()
                .bg(rgb(p.card))
                .rounded_lg()
                .border_1()
                .border_color(rgb(p.border))
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(15.))
                                .text_color(rgb(p.text))
                                .child("转换结果"),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(p.faint))
                                .child("共 0 个点"),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .rounded_md()
                        .bg(rgb(p.field))
                        .border_1()
                        .border_color(rgb(p.border))
                        .p_3()
                        .child(
                            div()
                                .text_size(px(14.))
                                .text_color(rgb(p.faint))
                                .child("转换结果将显示在这里，转换后可直接改数值再导出"),
                        ),
                ),
        );

        div().flex().size_full().font_family(FONT_FAMILY).child(side).child(main)
    }
}

/// 一个带标题的输入框占位（宽度用 flex_1 均分）
fn field(_w: gpui::Pixels, label: &str, value: &str, p: Pal) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_size(px(11.5))
                .text_color(rgb(p.muted))
                .child(SharedString::from(label.to_string())),
        )
        .child(
            div()
                .h(px(38.))
                .rounded_md()
                .bg(rgb(p.field))
                .border_1()
                .border_color(rgb(p.border))
                .flex()
                .items_center()
                .px(px(12.))
                .child(
                    div()
                        .text_size(px(14.))
                        .text_color(rgb(p.text))
                        .child(SharedString::from(value.to_string())),
                ),
        )
}

fn main() {
    application().run(|cx: &mut App| {
        let _ = cx.text_system().add_fonts(vec![FONT.into()]);
        let bounds = Bounds::centered(None, size(px(1270.), px(900.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Preview::new()),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
