//! dial 页（控件陈列）——表盘 Dial 三样式（T2/A2）。

use crate::app::Gallery;
use crate::prelude::*;

/// Dial 页：Ring / Dots / Thumb 三样式 + 环形 + 禁用态。
///
/// 交互：按下/拖动按角度改值（Qt 顺时针语义，缺口区取近端）；滚轮/方向键
/// 步进；Thumb 样式手柄 hover/press 内圆半径动效（0.55/0.70/0.40）。
pub(crate) fn build_dial_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{IntoElement, Styled, div, px};

    let cell = |w: gpui_kit::AnyElement, name: &str| {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .child(w)
            .child(label_caption(name, p))
            .into_any_element()
    };

    // Ring：普通 / 环形（360°，0..1 百分比格式）/ 禁用。
    let ring = Dial::new("dial-ring", &g.dial_ring)
        .size(100.0)
        .range(0.0, 100.0)
        .step(1.0);
    let ring_wrap = Dial::new("dial-ring-wrap", &g.dial_ring_wrap)
        .size(100.0)
        .range(0.0, 1.0)
        .step(0.05)
        .wrapping(true)
        .value_format(|v| format!("{:.0}%", v * 100.0));
    let ring_disabled = Dial::new("dial-ring-dis", &g.dial_ring)
        .size(100.0)
        .disabled(true);

    // Dots：离散 0..10 / 环形。
    let dots = Dial::new("dial-dots", &g.dial_dots)
        .size(100.0)
        .range(0.0, 10.0)
        .step(1.0)
        .style(DialStyle::Dots);
    let dots_wrap = Dial::new("dial-dots-wrap", &g.dial_dots_wrap)
        .size(100.0)
        .range(0.0, 10.0)
        .step(1.0)
        .style(DialStyle::Dots)
        .wrapping(true);

    // Thumb：hover/press 半径动效 + 禁用。
    let thumb = Dial::new("dial-thumb", &g.dial_thumb)
        .size(120.0)
        .style(DialStyle::Thumb);
    let thumb_disabled = Dial::new("dial-thumb-dis", &g.dial_thumb_disabled)
        .size(120.0)
        .style(DialStyle::Thumb)
        .disabled(true);

    div()
        .id("dial-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("Dial"))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("表盘三样式（Fluent drawFluentDial）：按下/拖动按角度改值（顺时针，min 左下/max 右下，缺口取近端）；滚轮/方向键步进、Home/End 端点；Thumb 手柄 hover/press 内圆半径动效（0.55/0.70/0.40，180ms spring）。"),
        )
        .child(section(
            "Dial · Ring（弧线轨道 + glow）",
            vec![
                cell(ring.into_any_element(), "0–100 · 值 40"),
                cell(ring_wrap.into_any_element(), "环形 0–1 · 百分比"),
                cell(ring_disabled.into_any_element(), "禁用（随 Ring 态值）"),
            ],
            p,
        ))
        .child(section(
            "Dial · Dots（11 点点阵轨道）",
            vec![
                cell(dots.into_any_element(), "0–10 · 值 3"),
                cell(dots_wrap.into_any_element(), "环形 0–10"),
            ],
            p,
        ))
        .child(section(
            "Dial · Thumb（轨道手柄 + 半径动效）",
            vec![
                cell(thumb.into_any_element(), "0–100 · 120px"),
                cell(thumb_disabled.into_any_element(), "禁用 · 值 60"),
            ],
            p,
        ))
        .into_any_element()
}
