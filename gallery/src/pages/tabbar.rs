//! tabbar 页（控件陈列）。

use crate::app::Gallery;
use crate::prelude::*;

/// TabBar 页：DTabBar 基础（T18）——closable/movable/添加钮/拖入遮罩与闪烁。
pub(crate) fn build_tabbar_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{IntoElement, Styled, div, px};

    let state = g.tabbar_state.clone();
    let bar = TabBar::new("tabbar-demo", &state)
        .closable(true)
        .movable(true);

    let sim_drag = PushButton::new("tb-sim-drag", "模拟拖入").on_click({
        let st = state.clone();
        move |_, _, cx| {
            st.update(cx, |s, cx| {
                let idx = s.current().map(|i| i + 1).unwrap_or(0).min(s.tabs.len());
                let n = s.tabs.len() + 1;
                s.insert_tab_from_drag(idx, TabItem::new(format!("拖入标签 {n}")));
                cx.notify();
            });
        }
    });
    let toggle_mask = PushButton::new("tb-mask", "切换拖入遮罩").on_click({
        let st = state.clone();
        move |_, _, cx| {
            st.update(cx, |s, cx| {
                s.set_drag_from_other(!s.mask);
                cx.notify();
            });
        }
    });
    let close_current = PushButton::new("tb-close-current", "关闭当前").on_click({
        let st = state.clone();
        move |_, _, cx| {
            st.update(cx, |s, cx| {
                if let Some(i) = s.current() {
                    s.remove_tab(i);
                    cx.notify();
                }
            });
        }
    });
    let add_tab = PushButton::new("tb-add", "添加标签").on_click({
        let st = state.clone();
        move |_, _, cx| {
            st.update(cx, |s, cx| {
                let n = s.tabs.len() + 1;
                s.add_tab(TabItem::new(format!("新标签 {n}")));
                s.select(s.tabs.len() - 1);
                cx.notify();
            });
        }
    });

    let button = |b: PushButton| div().flex().w(px(120.)).child(b.stretch());

    // Fluent 九样式（T3）：名称 + 一句规格 + 独立状态的标签条。
    let style_names: [(&str, &str); 9] = [
        (
            "Capsule（胶囊）",
            "选中「底缘两端外扩 14px、圆角 7」盖形；hover 顶圆角块；常态不画。条高 32、宽 +30。",
        ),
        (
            "Pivot Grow（生长）",
            "底部 24×3 accent 条在新选中处从中心展开（300ms）；内缩 15。",
        ),
        (
            "Pivot Slide（滑动）",
            "定宽 24 指示条中心 easeOutCubic 滑动（200ms）。",
        ),
        (
            "Pivot Stretch（拉伸）",
            "先朝起点外缘拉伸（前 0.66 相位）再在目标端回缩落位 + easeOutBack 微弹（450ms）；内缩 20。",
        ),
        (
            "Pill（药丸，Fluent 默认）",
            "每标签独立圆角 2 面板 + 1px 描边；选中 #CECECE/#525254、hover 黑 7%/白 12%。",
        ),
        (
            "Segmented Slide（滑动）",
            "分段内缩（首末 4/中间 2、上下 4，圆角 4）；选中填充整块滑动（300ms）。",
        ),
        (
            "Segmented Fade（淡化）",
            "同 Segmented 几何；新旧选中填充交叉淡化（600ms）。",
        ),
        (
            "Navigation（导航，纵向）",
            "条目高 32 间隙 4；左缘 3px accent 指示条从中心生长（160ms）；文字左对齐。",
        ),
        (
            "Segmented WinUI3",
            "选中卡片（白 70%/白 6% + 1px 描边）+ 底部 16×2 accent 条生长（120ms，按下压扁半宽）。",
        ),
    ];
    let fluent_rows: Vec<gpui_kit::AnyElement> = widgets::TabBarStyle::ALL
        .iter()
        .zip(g.fluent_tab_states.iter())
        .zip(style_names.iter())
        .enumerate()
        .map(|(i, ((style, st), (name, desc)))| {
            let bar =
                TabBar::new(SharedString::from(format!("fluent-tabbar-{i}")), st).style(*style);
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(p.text_title().to_hsla())
                        .child(SharedString::from(*name)),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(p.text_tips().to_hsla())
                        .child(SharedString::from(*desc)),
                )
                .child(bar)
                .into_any_element()
        })
        .collect();

    div()
        .id("tabbar-page")
        .h_full()
        .flex_1()
        .min_w(px(0.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("TabBar"))
        .child(
            div().text_size(px(13.)).text_color(p.text_tips().to_hsla()).child(
                "DTabBar（chameleon CE_TabBarTab）：条高 40、tab 绘制 34 高/圆角 8、宽 = 文本 + 50（closable +10，16px 字体），选中 Highlight / hover 10% 前景 / 常态 ItemBackground；关闭钮 22 槽仅当前标签（文字右端淡出）；添加钮 36×36 渐变；拖拽 >10px 重排；拖入遮罩/闪烁 rgba(0,0,255,125)（500ms×3）。",
            ),
        )
        .child(bar)
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.))
                .child(button(add_tab))
                .child(button(sim_drag))
                .child(button(toggle_mask))
                .child(button(close_current)),
        )
        .child(label_caption(
            "拖动标签可重排；× 关闭（选中/hover 显示）；＋ 追加；模拟拖入插入并闪烁。",
            p,
        ))
        .child(
            div()
                .border_t_1()
                .border_color(p.frame_border().to_hsla())
                .pt(px(12.))
                .text_size(px(20.))
                .text_color(p.text_title().to_hsla())
                .child("TabBar · 九种标签样式"),
        )
        .child(
            div().text_size(px(13.)).text_color(p.text_tips().to_hsla()).child(
                "九种标签条呈现（默认胶囊样式）：选中指示条平滑滑动，切换时长 120–600ms 随样式不同；点击标签即可观察指示条动画；系统开启「减少动态效果」时直接落位。",
            ),
        )
        .children(fluent_rows)
        .into_any_element()
}
