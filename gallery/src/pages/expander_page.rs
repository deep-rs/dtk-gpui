//! expander 页（控件陈列）——Expander 上/下双向展开折叠容器（T16/B9）。

use crate::app::Gallery;
use crate::prelude::*;

/// Expander 页：Down 基础 / Up 方向 / 多面板。
///
/// 交互：Header 点击 / Space 切换（QAbstractButton clicked→toggle 语义）；
/// 展开 333ms / 收起 167ms OutCubic（ExExpander QVariantAnimation 真值）；
/// Down 顶部向下揭示、Up 底部向上揭示（justify_end 底锚等价 panelY 偏移）；
/// 内容高度 prepaint 自动测量（内容变化即时跟随）。
pub(crate) fn build_expander_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};

    let body = |lines: &[&str], p: &theme::Palette| {
        let mut box_ = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(6.))
            .text_size(px(13.))
            .text_color(p.text().to_hsla());
        for line in lines {
            box_ = box_.child(div().child(line.to_string()));
        }
        box_
    };

    // Down 基础：Header 文本 + 文本内容。
    let h_basic = g.handle.clone();
    let basic = Expander::new("expander-basic", &g.expander_basic)
        .header_text("更多选项")
        .content(body(
            &[
                "Header 始终可见，Content 参与正常布局、不覆盖相邻控件（WinUI 3 语义）。",
                "卡面圆角 4、Header min 高 48、面板内距 16（ExExpander 源码常量）。",
                "展开 333ms / 收起 167ms，OutCubic（QVariantAnimation 缓动有效）。",
            ],
            p,
        ))
        .on_change(move |expanded, _window, cx| {
            let _ = h_basic.update(cx, |g, cx| {
                g.expander_last = Some(format!("基础（Down）→ {expanded}").into());
                cx.notify();
            });
        });

    // Up 方向：Content 在 Header 上方、向上揭示。
    let h_up = g.handle.clone();
    let upward = Expander::new("expander-up", &g.expander_up)
        .header_text("向上展开")
        .content(body(
            &["ExpandDirection::Up：内容栈贴 Header 上侧排布，揭示从底部长出（clipY = h−visible）。"],
            p,
        ))
        .on_change(move |expanded, _window, cx| {
            let _ = h_up.update(cx, |g, cx| {
                g.expander_last = Some(format!("向上展开（Up）→ {expanded}").into());
                cx.notify();
            });
        });

    // 多面板：两块独立 Content 面板（addContentWidget ×2；面板间 1px 分隔线，
    // 最远端面板承担容器外侧圆角）。
    let h_multi = g.handle.clone();
    let multi = Expander::new("expander-multi", &g.expander_multi)
        .header_text("多面板内容")
        .content(body(
            &["面板一：第一添加项始终紧邻 Header。"],
            p,
        ))
        .content(body(
            &["面板二：距离 Header 最远的面板承担外侧圆角（outerEdge）；",
              "面板间的横线由前一面板的远端边承担（exexpander.cpp 注释语义）。"],
            p,
        ))
        .on_change(move |expanded, _window, cx| {
            let _ = h_multi.update(cx, |g, cx| {
                g.expander_last = Some(format!("多面板 → {expanded}").into());
                cx.notify();
            });
        });

    let status = match &g.expander_last {
        Some(text) => text.to_string(),
        None => "点击 Header（或聚焦后按 Space）切换展开".to_string(),
    };

    div()
        .id("expander-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("Expander"))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("上/下双向展开的折叠容器（Fluent ExExpander / WinUI 3 Expander 语义）：Header min 96×48、文本左 16 右 60；chevron 32×32 圆角 4 右距 8，hover/按下 subtleHighlight/Pressed 底色，随进度旋转（Down 收起朝下）；Content 面板 bg+左右边+远端横边，min 高 48 内距 16；connected 时 Header 近端两角直角。"),
        )
        .child(crate::ui::section(
            "Expander · Down 基础",
            vec![div().w(px(560.)).child(basic).into_any_element()],
            p,
        ))
        .child(crate::ui::section(
            "Expander · Up 向上展开（Content 在 Header 上方）",
            vec![div().w(px(560.)).child(upward).into_any_element()],
            p,
        ))
        .child(crate::ui::section(
            "Expander · 多面板（面板间分隔线 + 最远端外侧圆角）",
            vec![div().w(px(560.)).child(multi).into_any_element()],
            p,
        ))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(format!("最近切换：{status}")),
        )
        .into_any_element()
}
