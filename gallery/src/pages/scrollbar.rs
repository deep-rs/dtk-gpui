//! scrollbar 页（控件陈列）。

use crate::prelude::*;
use crate::app::Gallery;

/// ScrollBar 页：DScrollBar（QScrollBar）逐控件校准（T44）+ 相位过渡（T9）。
///
/// 真值：条带 16px（CT_ScrollBar）、手柄 normal 6 / hover·pressed 8（圆角 = 厚/2）、
/// 沿长度两端内缩 2、最小长度 36；浅 黑 α0.5/0.7/0.6，深 白 α0.2/0.5/0.4；
/// 内外 1px 描边；轨道透明；transient：静止/悬停不显示，滚动后 450ms + 1500ms 渐隐。
/// T9 相位过渡：hover 进出厚度/α 按 Fluent QNumberStyleAnimation 167ms 线性插值
/// （with_spring 重定向可中断）。
pub(crate) fn build_scrollbar_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};

    // DScrollArea：360 内容 / 240 视口，右缘 16px overlay 条带（滚轮/拖拽显现）。
    let rows: Vec<gpui_kit::AnyElement> = (1..=9)
        .map(|i| {
            div()
                .h(px(40.))
                .flex()
                .items_center()
                .px(px(10.))
                .text_size(px(14.))
                .text_color(p.text().to_hsla())
                .child(gpui_kit::SharedString::from(format!("列表项 {i}")))
                .into_any_element()
        })
        .collect();
    let area = widgets::ScrollArea::new("scroll-area", &g.scroll_state, 240.0, 360.0)
        .width(320.0)
        .children(rows);

    // 状态校准列：16 宽 × 220 高；normal 不绘制（真值）、hover/pressed 强制态；
    // progress 列 = T9 相位过渡静态中间帧（厚度/α 线性插值）。
    let cal = |name: &'static str,
               content: f64,
               phase: widgets::ScrollBarPhase,
               progress: Option<f32>,
               caption: &'static str| {
        let mut bar = widgets::ScrollBar::new(
            gpui_kit::ElementId::Name(gpui_kit::SharedString::from(name)),
            content,
            220.0,
            0.0,
        )
        .phase(phase);
        if let Some(pr) = progress {
            bar = bar.progress(pr);
        }
        // QScrollBar transient：真实静止态不绘制；陈列里的 normal 手柄用
        // 默认 opacity 1 表达「滚动显现期间」的 6px 形态（真值 α0.5 / r3）。
        div()
            .flex()
            .flex_col()
            .items_center()
            .w(px(120.))
            .gap(px(6.))
            .child(bar)
            .child(
                div()
                    .text_size(px(9.))
                    .line_height(px(14.))
                    .text_color(p.text_tips().to_hsla())
                    .child(caption),
            )
    };

    div()
        .id("scrollbar-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("ScrollBar"))
        .child(
            div()
                .max_w(px(760.))
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(p.text_tips().to_hsla())
                .child("滚动条：条带 16px、手柄常态 6 / 悬停·滚动中 8（圆角 = 厚度/2）、沿长度两端内缩 2、最小长度 36、轨道透明；浅色 黑 α0.5/0.7/0.6、深色 白 α0.2/0.5/0.4，内外 1px 描边；静止与悬停不显示，滚动时出现 450ms 后 1500ms 线性渐隐；悬停进出手柄厚度与透明度按 167ms 线性过渡（可中断续播）。"),
        )
        .child(
            div()
                .flex()
                .gap(px(24.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(area)
                        .child(label_caption(
                            "DScrollArea（滚轮 / 条带点击 / 拖拽滑块 → 显现后渐隐）",
                            p,
                        )),
                )
                .child(
                    div()
                        .max_w(px(360.))
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(p.text().to_hsla())
                                .child("交互语义"),
                        )
                        .child(label_caption(
                            "① 静止不绘制，悬停条带也不绘制。\n② 滚轮/翻页/拖动改变位置 → 手柄出现（保持 450ms）。\n③ 之后 1500ms 线性渐隐到 0（悬停期间保持全不透明）。\n④ 手柄命中区 = 槽内全长滑动子矩形，空白处点击翻一页。\n⑤ 显现期间悬停/移出，厚度 6↔8、透明度按 167ms 线性过渡（可中断）。",
                            p,
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.text().to_hsla())
                        .child("手柄状态（16×220 条带，占比 50% / 20% / 100%）"),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(20.))
                        .items_start()
                        .child(cal(
                            "bar-normal",
                            440.0,
                            widgets::ScrollBarPhase::Normal,
                            None,
                            "滚动中(normal)\n6px α0.5 r3",
                        ))
                        .child(cal(
                            "bar-mid",
                            440.0,
                            widgets::ScrollBarPhase::Normal,
                            Some(0.5),
                            "过渡 50%\n7px α0.6 r3.5",
                        ))
                        .child(cal(
                            "bar-hover-50",
                            440.0,
                            widgets::ScrollBarPhase::Hover,
                            None,
                            "hover 50%\n8px α0.7 r4",
                        ))
                        .child(cal(
                            "bar-hover-20",
                            1100.0,
                            widgets::ScrollBarPhase::Hover,
                            None,
                            "hover 20%\nmin 36",
                        ))
                        .child(cal(
                            "bar-hover-100",
                            220.0,
                            widgets::ScrollBarPhase::Hover,
                            None,
                            "hover 100%\n满槽",
                        ))
                        .child(cal(
                            "bar-pressed",
                            440.0,
                            widgets::ScrollBarPhase::Pressed,
                            None,
                            "pressed\n8px α0.6",
                        )),
                ),
        )
        .into_any_element()
}
