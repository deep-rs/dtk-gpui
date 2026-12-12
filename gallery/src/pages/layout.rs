//! layout 页（控件陈列）。

use crate::prelude::*;

/// Layout 页：容器与分割线（T14/T42）——DFrame / DHorizontalLine / DVerticalLine。
///
/// T42 逐控件校准：校准卡统一 300×120 外框（与 `tools/probe/t42_layout.cpp` 同尺寸，
/// 便于截图裁剪逐像素比对）；DFrame 三变体 + 线槽 + PM_ContentsMargins/Spacing 10。
pub(crate) fn build_layout_page(p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};

    // 校准卡：300×120 的空 DFrame（Qt 示例同为无内容空框）。
    let frame =
        |id: &str, rounded: bool, border: bool, caption: &str, p: &theme::Palette| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .w(px(300.))
                .child(
                    Frame::new(SharedString::from(id.to_owned()))
                        .rounded(rounded)
                        .border(border)
                        .padding(0.0)
                        .child(div().w(px(300.)).h(px(120.))),
                )
                .child(label_caption(caption, p))
        };

    let hline = div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .w(px(620.))
        .child(HorizontalLine::new("layout-hline"))
        .child(label_caption(
            "水平分隔线 · 3px 槽 + 1px 线居中 · 明显背景色 10%",
            p,
        ));

    let vline = div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.text().to_hsla())
                        .child("左侧文本"),
                )
                .child(VerticalLine::new("layout-vline").height(28.0))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.text().to_hsla())
                        .child("右侧文本"),
                ),
        )
        .child(label_caption(
            "DVerticalLine · 3px 槽（1px 线居中）/ 28 高",
            p,
        ));

    // PM_ContentsMargins / PM_ContentsSpacing = 10 演示：10px 内边距 + 10px 行距。
    let spacing_card = div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .w(px(300.))
        .child(
            Frame::new("layout-spacing")
                .padding(CONTENTS_MARGINS)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(CONTENTS_SPACING as f32))
                        .children((0..3).map(|i| {
                            div()
                                .w(px(280.))
                                .h(px(24.))
                                .rounded(px(4.))
                                .bg(p.button().to_hsla())
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.))
                                .text_color(p.text_tips().to_hsla())
                                .child(format!("内容行 {}", i + 1))
                        })),
                ),
        )
        .child(label_caption(
            "PM_ContentsMargins / PM_ContentsSpacing = 10（frame 内边距 + 行距）",
            p,
        ));

    div()
        .id("layout-page")
        .h_full()
        .flex_1()
        .min_w(px(0.))
        .flex()
        .flex_col()
        .gap(px(CONTENTS_SPACING as f32))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(
            div()
                .text_size(px(20.))
                .text_color(p.text_title().to_hsla())
                .child("Layout"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(
                    "DFrame：圆角分支 = Base 填充 + 1px FrameBorder 描边（半径 8/6）；\
                     直角分支（frameRounded(false)）= 无底 + 1px WindowText；NoFrame 不绘制。\
                     DHorizontalLine / DVerticalLine：3px 槽、1px 线居中（ObviousBackground 10%）。",
                ),
        )
        .child(section(
            "DFrame（圆角 / 直角 / NoFrame）",
            vec![
                frame(
                    "frame-rounded",
                    true,
                    true,
                    "frameRounded(true) · Base 底 + FrameBorder 1px · 半径 8",
                    p,
                ),
                frame(
                    "frame-square",
                    false,
                    true,
                    "frameRounded(false) · 无底 + WindowText 1px",
                    p,
                ),
                frame(
                    "frame-noframe",
                    true,
                    false,
                    "NoFrame · 不绘制（无底无框）",
                    p,
                ),
                spacing_card,
            ],
            p,
        ))
        .child(section("DHorizontalLine", vec![hline], p))
        .child(section("DVerticalLine", vec![vline], p))
        .into_any_element()
}
