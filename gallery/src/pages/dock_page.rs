//! dock 页（T38/A15）——可停靠面板（QDockWidget 语义）。
//!
//! 中央内容区 + 左/右/底三个停靠面板；按钮把一个面板在四边之间移动、
//! 切换浮动/可见。停靠区厚度与内容区几何由纯函数计算。

use crate::app::Gallery;
use crate::prelude::*;
use gpui_kit::{AnyElement, Entity, IntoElement, ParentElement, Styled, div, px};
use widgets::{DockArea, DockState, DockWidget};

fn dock_area_button(
    id: &'static str,
    text: &str,
    area: DockArea,
    index: usize,
    state: &Entity<DockState>,
) -> AnyElement {
    let state = state.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            state.update(cx, |s, cx| s.set_panel_area(index, area, cx));
        })
        .into_any_element()
}

fn dock_action_button(
    id: &'static str,
    text: &str,
    action: DockAction,
    index: usize,
    state: &Entity<DockState>,
) -> AnyElement {
    let state = state.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            state.update(cx, |s, cx| match action {
                DockAction::Float => s.toggle_panel_floating(index, cx),
                DockAction::Visible => s.toggle_panel_visible(index, cx),
            });
        })
        .into_any_element()
}

#[derive(Clone, Copy)]
enum DockAction {
    Float,
    Visible,
}

/// Dock 页：三面板停靠演示 + 区域/浮动按钮。
pub(crate) fn build_dock_page(g: &mut Gallery, p: &theme::Palette) -> AnyElement {
    let dock = DockWidget::new("dock-main", &g.dock)
        .size(640.0, 400.0)
        .center(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(16.))
                        .child("中央内容区"),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .child("停靠面板围绕四边；按钮可改区域/浮动/可见"),
                ),
        )
        .panel_content(
            "nav",
            div()
                .p(px(8.))
                .text_size(px(12.))
                .child("导航树占位\n· 项目\n· 文件\n· 设置"),
        )
        .panel_content(
            "props",
            div()
                .p(px(8.))
                .text_size(px(12.))
                .child("属性面板占位\n宽 180 / 可浮到右侧"),
        )
        .panel_content(
            "out",
            div()
                .p(px(8.))
                .text_size(px(12.))
                .child("输出面板占位\n底部 120 高"),
        );

    let nav_buttons = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .child(dock_area_button("dock-nav-left", "导航→左", DockArea::Left, 0, &g.dock))
        .child(dock_area_button("dock-nav-right", "导航→右", DockArea::Right, 0, &g.dock))
        .child(dock_area_button("dock-nav-top", "导航→上", DockArea::Top, 0, &g.dock))
        .child(dock_area_button("dock-nav-bottom", "导航→下", DockArea::Bottom, 0, &g.dock))
        .child(dock_action_button("dock-nav-float", "导航浮动/归位", DockAction::Float, 0, &g.dock))
        .child(dock_action_button("dock-nav-visible", "导航显示/隐藏", DockAction::Visible, 0, &g.dock));
    let other_buttons = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .child(dock_action_button("dock-props-float", "属性浮动/归位", DockAction::Float, 1, &g.dock))
        .child(dock_action_button("dock-out-visible", "输出显示/隐藏", DockAction::Visible, 2, &g.dock));

    div()
        .id("dock-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(
            div()
                .text_size(px(20.))
                .text_color(p.text_title().to_hsla())
                .child("DockWidget"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("可停靠面板（QDockWidget 语义 + DTK 标题栏）：四边停靠区、可浮动/关闭、标题栏按钮、允许区域与特性位；同区多面板按序堆叠，区域厚度 = Σ尺寸 + 分隔线。"),
        )
        .child(section("DockWidget · 三面板", vec![dock.into_any_element()], p))
        .child(section("导航面板", vec![nav_buttons], p))
        .child(section("属性 / 输出面板", vec![other_buttons], p))
        .into_any_element()
}
