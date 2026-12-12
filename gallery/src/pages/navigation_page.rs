//! navigation 页（控件陈列）——NavigationView 主导航 + 页脚导航 + 汉堡折叠
//! 按钮 + 层级分支（T18/B19）。

use crate::app::Gallery;
use crate::prelude::*;

/// demo1 主导航（页号 = 语义页）。
fn basic_main() -> Vec<widgets::NavItem> {
    vec![
        widgets::NavItem::new("主页", 0).with_icon("⌂"),
        widgets::NavItem::new("文档", 1).with_icon("▤"),
        widgets::NavItem::new("音乐", 2).with_icon("♪"),
        widgets::NavItem::new("图片", 3).with_icon("▣"),
    ]
}

/// demo1 页脚导航。
fn basic_footer() -> Vec<widgets::NavItem> {
    vec![
        widgets::NavItem::new("设置", 4).with_icon("⚙"),
        widgets::NavItem::new("反馈", 5).with_icon("✎"),
    ]
}

/// demo2 层级导航（项目/仓库两个分支 + 顶层标签）。
fn tree_main() -> Vec<widgets::NavItem> {
    vec![
        widgets::NavItem::new("项目", 0).with_children(vec![
            widgets::NavItem::new("概览", 1),
            widgets::NavItem::new("文件", 2),
            widgets::NavItem::new("历史", 3),
        ]),
        widgets::NavItem::new("仓库", 4).with_children(vec![
            widgets::NavItem::new("提交", 5),
            widgets::NavItem::new("分支", 6),
        ]),
        widgets::NavItem::new("标签", 7),
    ]
}

fn tree_footer() -> Vec<widgets::NavItem> {
    vec![widgets::NavItem::new("回收站", 8)]
}

/// 页号 → 条目文本（demo 本地小查表）。
fn page_text(items: &[widgets::NavItem], page: i32) -> Option<String> {
    for n in items {
        if n.page == page {
            return Some(n.text.to_string());
        }
        if let Some(t) = page_text(&n.children, page) {
            return Some(t);
        }
    }
    None
}

/// demo1 内容面板的堆叠页（页 0..5 = 主导航 4 + 页脚 2；T19 接线：
/// NavigationView on_page_change → StackWidget 滑动切换）。
fn basic_stack_pages(p: &theme::Palette) -> Vec<gpui_kit::AnyElement> {
    let entries: Vec<(i32, String, String)> = basic_main()
        .into_iter()
        .chain(basic_footer())
        .map(|n| {
            (
                n.page,
                n.text.to_string(),
                n.icon.as_deref().unwrap_or("□").to_string(),
            )
        })
        .collect();
    entries
        .into_iter()
        .map(|(page, text, icon)| {
            gpui_kit::div()
                .w_full()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(gpui_kit::px(8.))
                .child(
                    gpui_kit::div()
                        .text_size(gpui_kit::px(34.))
                        .text_color(p.text_title().to_hsla())
                        .child(icon.to_string()),
                )
                .child(
                    gpui_kit::div()
                        .text_size(gpui_kit::px(16.))
                        .text_color(p.window_text().to_hsla())
                        .child(format!("页 {page}：{text}")),
                )
                .into_any_element()
        })
        .collect()
}

fn page_label(main: &[widgets::NavItem], footer: &[widgets::NavItem], page: i32) -> String {
    page_text(main, page)
        .or_else(|| page_text(footer, page))
        .map(|t| format!("页 {page}：{t}"))
        .unwrap_or_else(|| format!("页 {page}"))
}

/// NavigationView 页：基础导航（主导航 + 页脚 + 汉堡折叠 + 指示器跨区动画）/
/// 层级导航（分支展开收起 + 箭头旋转 + 图标模式选中迁移）。
pub(crate) fn build_navigation_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};

    // demo1：基础导航（页切换驱动内容面板 StackWidget 滑动 + 状态行）
    let h_basic = g.handle.clone();
    let basic = widgets::NavigationView::new("nav-basic", basic_main(), basic_footer(), &g.nav_basic)
        .on_page_change(move |page, _window, cx| {
            let _ = h_basic.update(cx, |g, cx| {
                g.nav_stack.update(cx, |s, cx| {
                    s.set_current_index(page.max(0) as usize, cx);
                });
                g.nav_last = Some(format!("基础导航 → pageIndexChanged({page})").into());
                cx.notify();
            });
        });

    // demo2：层级导航（分支展开/收起、箭头旋转、折叠迁移）
    let h_tree = g.handle.clone();
    let tree = widgets::NavigationView::new("nav-tree", tree_main(), tree_footer(), &g.nav_tree)
        .on_page_change(move |page, _window, cx| {
            let _ = h_tree.update(cx, |g, cx| {
                g.nav_tree_content = page_label(&tree_main(), &tree_footer(), page).into();
                g.nav_last = Some(format!("层级导航 → pageIndexChanged({page})").into());
                cx.notify();
            });
        });

    // select_page 按钮（setSelectedPageIndex：先主区后页脚）
    let h_jump = g.handle.clone();
    let jump_btn = PushButton::new("nav-jump", "select_page(4)").on_click(move |_, _window, cx| {
        let _ = h_jump.update(cx, |g, cx| {
            let hit = g.nav_tree.update(cx, |s, _cx| {
                s.select_page(&tree_main(), &tree_footer(), 4)
            });
            g.nav_tree_content = page_label(&tree_main(), &tree_footer(), 4).into();
            g.nav_last = Some(format!("select_page(4) → {hit}").into());
            cx.notify();
        });
    });

    div()
        .id("navigation-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("Navigation"))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("导航窗格（Fluent ExWinUINavigationView / WinUI 3 NavigationView 语义）：主导航 + 页脚导航共用一个选中指示器（accent 2×16 圆角 2，行缘 3.5、竖直 inset 行高/3.5，550ms 线性两段式滑移；跨区选中沿 navigationDirection 行进）；条目卡 hover subtle（亮黑 α4%/暗白 α6.05%）选中 subtlePressed（亮黑 α5.5%/暗白 α4.19%）通宽内缩 2 圆角 4、文字不反色；汉堡按钮 44×38 折叠 44↔200（280ms OutCubic，文字阈值 148），三线 14↔9 按压收缩 α×0.72。"),
        )
        .child(crate::ui::section(
            "NavigationView · 主导航 + 页脚（跨区选中 / 汉堡折叠 / 内容面板 StackWidget 滑动）",
            vec![div()
                .w(px(560.))
                .h(px(300.))
                .border_1()
                .border_color(p.q(theme::palette::ColorGroup::Normal, theme::palette::Role::Dark).to_hsla())
                .rounded(px(8.))
                .overflow_hidden()
                .flex()
                .flex_row()
                .flex_shrink_0()
                .child(basic)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_hidden()
                        .child(StackWidget::new("nav-stack-basic", &g.nav_stack, basic_stack_pages(p))),
                )
                .into_any_element()],
            p,
        ))
        .child(crate::ui::section(
            "NavigationView · 层级导航（分支箭头 0°↔180° / 图标模式选中迁移）",
            vec![div()
                .w(px(560.))
                .h(px(340.))
                .border_1()
                .border_color(p.q(theme::palette::ColorGroup::Normal, theme::palette::Role::Dark).to_hsla())
                .rounded(px(8.))
                .overflow_hidden()
                .flex()
                .flex_row()
                .flex_shrink_0()
                .child(tree)
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(10.))
                        .child(jump_btn)
                        .child(
                            div()
                                .text_size(px(16.))
                                .text_color(p.window_text().to_hsla())
                                .child(g.nav_tree_content.clone()),
                        ),
                )
                .into_any_element()],
            p,
        ))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(format!("最近交互：{}", g.nav_last.as_ref().map(|s| s.as_ref()).unwrap_or("点击条目选择；主导航/页脚互斥选中（指示器跨分隔线行进）；汉堡按钮折叠窗格；分支行右缘 30px 点击展开/收起"))),
        )
        .into_any_element()
}
