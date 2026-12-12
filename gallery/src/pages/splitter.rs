//! splitter 页（控件陈列）——Splitter 可拖动分隔条（T11/A13）。

use crate::app::Gallery;
use crate::prelude::*;

/// Splitter 页：水平三栏 / 垂直两栏 / 折叠演示。
///
/// 交互：柄透明 4px 缝（DTK6 oracle 真值——chameleon 对 CE_Splitter 零绘制），
/// hover 切 resize 光标，拖动实时重排（Qt opaqueResize 语义）；拖过阈值
/// （40px 且过半）折叠相邻 pane（缝消失），拖回复位。
pub(crate) fn build_splitter_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};

    let pane_box = |text: &str, p: &theme::Palette| {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .bg(p.item_background().to_hsla())
            .text_size(px(13.))
            .text_color(p.text().to_hsla())
            .child(text.to_string())
    };
    let pane_box_tall = |text: &str, p: &theme::Palette| {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .bg(p.item_background().to_hsla())
            .text_size(px(13.))
            .text_color(p.text().to_hsla())
            .child(text.to_string())
    };

    // 水平三栏：pane1 带 min 80（拖动可验证钳制）。
    let h_h = g.handle.clone();
    let horizontal = Splitter::new("splitter-h", &g.splitter_h)
        .width(560.0)
        .height(120.0)
        .pane(pane_box("左（200）", p))
        .pane(pane_box("中（150 · min 80）", p))
        .pane(pane_box("右（200）", p))
        .on_moved(move |pos, index, _window, cx| {
            let _ = h_h.update(cx, |g, cx| {
                g.splitter_last = Some(format!("水平柄 {index} → pos {pos:.0}px").into());
                cx.notify();
            });
        });

    // 垂直两栏。
    let h_v = g.handle.clone();
    let vertical = Splitter::new("splitter-v", &g.splitter_v)
        .width(560.0)
        .height(324.0)
        .pane(pane_box_tall("上（160）", p))
        .pane(pane_box_tall("下（160）", p))
        .on_moved(move |pos, index, _window, cx| {
            let _ = h_v.update(cx, |g, cx| {
                g.splitter_last = Some(format!("垂直柄 {index} → pos {pos:.0}px").into());
                cx.notify();
            });
        });

    // 折叠演示：pane0 min 60 且可折叠（Qt 折叠 = 允许拖越 min 落 far）；
    // 把柄拖到最左（超过折叠阈值：过半且 ≥40px）左 pane 消失，拖回复位。
    let h_c = g.handle.clone();
    let collapse = Splitter::new("splitter-collapse", &g.splitter_collapse)
        .width(560.0)
        .height(100.0)
        .pane(pane_box("左（min 60 可折叠）", p))
        .pane(pane_box("右（256）", p))
        .on_moved(move |pos, index, _window, cx| {
            let _ = h_c.update(cx, |g, cx| {
                g.splitter_last = Some(format!("折叠演示柄 {index} → pos {pos:.0}px").into());
                cx.notify();
            });
        });

    let status = match &g.splitter_last {
        Some(text) => text.to_string(),
        None => "拖动任意分隔条（透明缝处光标变 ↔/↕）".to_string(),
    };

    div()
        .id("splitter-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("Splitter"))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("可拖动分隔条：柄 = 透明 4px 缝；拖动实时分配两侧空间，可折叠侧在越过最小尺寸时折叠并显示把手。"),
        )
        .child(crate::ui::section(
            "Splitter · 水平三栏（pane1 min 80）",
            vec![horizontal.into_any_element()],
            p,
        ))
        .child(crate::ui::section(
            "Splitter · 垂直两栏",
            vec![vertical.into_any_element()],
            p,
        ))
        .child(crate::ui::section(
            "Splitter · 折叠（拖到最左把左 pane 折为 0，拖回复位）",
            vec![collapse.into_any_element()],
            p,
        ))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(format!("上次拖动：{status}")),
        )
        .into_any_element()
}
