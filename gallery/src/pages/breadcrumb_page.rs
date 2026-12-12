//! breadcrumb 页（控件陈列）——BreadcrumbBar 路径导航 + 前缀溢出菜单 + 文本
//! 省略（T17/B11）。

use crate::app::Gallery;
use crate::prelude::*;
use widgets::BreadcrumbBar;

/// demo 路径（固定段数，截图可复现）。
const NAV_PATH: [&str; 7] = ["主页", "文档", "deepin", "项目", "dtk-gpui", "widgets", "src"];

fn path_items(n: usize) -> Vec<SharedString> {
    NAV_PATH.iter().take(n).map(|s| SharedString::from(*s)).collect()
}

/// BreadcrumbBar 页：路径导航（点祖先截断）/ 窄容器溢出菜单 / 动态 setItems。
///
/// 交互：祖先项点击发 itemClicked(index)（路径由调用方维护——demo 截断到
/// 选中段）；末项只读加粗不可点；溢出 "…" InstantPopup 菜单逆序（最近的
/// 父级在最上方）；Enter/Space 激活 + Left/Right/Home/End 可见项间移动焦点。
pub(crate) fn build_breadcrumb_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};

    let h_nav = g.handle.clone();
    let nav = BreadcrumbBar::new("crumb-nav", &g.breadcrumb_nav)
        .on_item_click(move |idx, _window, cx| {
            let _ = h_nav.update(cx, |g, cx| {
                widgets::set_breadcrumb_bar_items(&g.breadcrumb_nav, path_items(idx + 1), cx);
                g.breadcrumb_last =
                    Some(format!("路径导航 → 点击第 {idx} 段，截断至 {} 段", idx + 1).into());
                cx.notify();
            });
        });

    let h_ov = g.handle.clone();
    let overflow = BreadcrumbBar::new("crumb-overflow", &g.breadcrumb_overflow)
        .on_item_click(move |idx, _window, cx| {
            let _ = h_ov.update(cx, |g, cx| {
                widgets::set_breadcrumb_bar_items(&g.breadcrumb_overflow, path_items(idx + 1), cx);
                g.breadcrumb_last =
                    Some(format!("溢出菜单 → 选择第 {idx} 段，截断至 {} 段", idx + 1).into());
                cx.notify();
            });
        });

    let h_dyn = g.handle.clone();
    let dynamic = BreadcrumbBar::new("crumb-dynamic", &g.breadcrumb_dynamic)
        .on_item_click(move |idx, _window, cx| {
            let _ = h_dyn.update(cx, |g, cx| {
                widgets::set_breadcrumb_bar_items(&g.breadcrumb_dynamic, path_items(idx + 1), cx);
                g.breadcrumb_last =
                    Some(format!("动态条目 → 点击第 {idx} 段，截断至 {} 段", idx + 1).into());
                cx.notify();
            });
        });

    let pop_level = g.handle.clone();
    let pop_btn = PushButton::new("crumb-pop", "上一级").on_click(move |_, _window, cx| {
        let _ = pop_level.update(cx, |g, cx| {
            let cur = g.breadcrumb_dynamic.read(cx).items.len();
            widgets::set_breadcrumb_bar_items(
                &g.breadcrumb_dynamic,
                path_items(cur.max(2) - 1),
                cx,
            );
            g.breadcrumb_last = Some("动态条目 → 上一级".into());
            cx.notify();
        });
    });
    let reset_level = g.handle.clone();
    let reset_btn = PushButton::new("crumb-reset", "恢复完整路径").on_click(move |_, _window, cx| {
        let _ = reset_level.update(cx, |g, cx| {
            widgets::set_breadcrumb_bar_items(&g.breadcrumb_dynamic, path_items(NAV_PATH.len()), cx);
            g.breadcrumb_last = Some("动态条目 → 恢复完整路径".into());
            cx.notify();
        });
    });

    let status = match &g.breadcrumb_last {
        Some(text) => text.to_string(),
        None => "点击祖先段（或聚焦后按 Enter）截断路径；末段为只读当前位置".to_string(),
    };

    div()
        .id("breadcrumb-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("Breadcrumb"))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("路径导航条（Fluent ExBreadcrumbBar / WinUI 3 BreadcrumbBar 语义）：分隔符 chevron 区 16、条目左右内距 8、条目高 28 圆角 4；末项只读加粗 100% 文字色，祖先常规 α×0.72、hover 100% + subtle 卡片底（亮黑 α15/按下 α24）；从末尾向前保留可完整容纳的段，溢出 \"…\" 宽 max(28,…) 菜单逆序（最近的父级在最上方），末段钳剩余宽文本省略。"),
        )
        .child(crate::ui::section(
            "BreadcrumbBar · 路径导航（点祖先截断，调用方维护路径）",
            vec![div().w(px(560.)).child(nav).into_any_element()],
            p,
        ))
        .child(crate::ui::section(
            "BreadcrumbBar · 前缀溢出（窄容器 300px：首段入 \"…\" 菜单）",
            vec![div().w(px(300.)).child(overflow).into_any_element()],
            p,
        ))
        .child(crate::ui::section(
            "BreadcrumbBar · 动态 setItems（上一级 / 恢复）",
            vec![div().w(px(560.)).child(dynamic).into_any_element()],
            p,
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(8.))
                .child(pop_btn)
                .child(reset_btn),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(format!("最近点击：{status}")),
        )
        .into_any_element()
}
