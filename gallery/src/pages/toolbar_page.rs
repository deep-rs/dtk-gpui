//! toolbar 页（控件陈列）——ToolBar + StatusBar（T12/A14）。

use crate::app::Gallery;
use crate::prelude::*;

/// ToolBar 页：水平工具条 / 垂直工具条 / 无把手工具条 / 状态栏。
///
/// 真值：chameleon（QCommonStyle 直系）Button 底 + Light/Dark 1px 微凸边、
/// handle 槽 8px（亮色 ±2/255 近不可见即 DDE 真值）、分隔 6px 中央 shade
/// 线对、条目间距 4 且 handle 后无间距（oracle 条目起点 [9, 86, 96] 逐位
/// 吻合）；状态栏杆高 29（fm24+3+2）、临时消息遮蔽常规项、sizegrip 16×16
/// 贴底右 4 组对角线。
pub(crate) fn build_toolbar_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};

    // 点击回调工厂（dialog.rs 先例：工厂返回元素、闭包在建处内联持
    // handle 克隆，避免 HRTB 推断失败）。
    let tool_button = |id: &'static str, label: &'static str, name: &'static str| {
        let handle = g.handle.clone();
        ToolButton::new(id, label).on_click(move |_, _, cx| {
            let _ = handle.update(cx, |g, cx| {
                g.toolbar_last = Some(name.into());
                cx.notify();
            });
        })
    };
    let push_button = |id: &'static str, label: &'static str, name: &'static str| {
        let handle = g.handle.clone();
        PushButton::new(id, label).on_click(move |_, _, cx| {
            let _ = handle.update(cx, |g, cx| {
                g.toolbar_last = Some(name.into());
                cx.notify();
            });
        })
    };

    // 水平工具条：handle 槽 + 三按钮 + 分隔 + 按钮 + 分隔 + 按钮（oracle
    // 条目起点 [9, 86, 96] 的真实形态）。
    let horizontal = ToolBar::new("toolbar-h")
        .width(560.0)
        .item(tool_button("tb-open", "Open", "Open"))
        .item(tool_button("tb-save", "Save", "Save"))
        .separator()
        .item(tool_button("tb-copy", "Copy", "Copy"))
        .separator()
        .item(tool_button("tb-paste", "Paste", "Paste"));

    // 垂直工具条（无把手——setMovable(false)），分隔线横置。
    let vertical = ToolBar::new("toolbar-v")
        .orientation(widgets::ToolBarOrientation::Vertical)
        .movable(false)
        .width(56.0)
        .height(180.0)
        .item(tool_button("vtb-a", "A", "竖 A"))
        .separator()
        .item(tool_button("vtb-b", "B", "竖 B"))
        .separator()
        .item(tool_button("vtb-c", "C", "竖 C"));

    // 无把手水平工具条 + 普通 PushButton 混排（addWidget 任意元素）。
    let mixed = ToolBar::new("toolbar-mixed")
        .movable(false)
        .width(560.0)
        .item(push_button("mbtn-new", "新建", "新建"))
        .item(push_button("mbtn-save", "保存", "保存"))
        .separator()
        .item(tool_button("mtb-info", "Info", "Info"));

    // 状态栏：常规项（临时消息期隐藏）+ 永久项 + sizegrip。
    let status_bar = {
        let sb = g.status_bar.clone();
        let sb2 = g.status_bar.clone();
        let sb3 = g.status_bar.clone();
        let label = |text: &str, p: &theme::Palette| {
            div()
                .text_size(px(13.))
                .text_color(p.text().to_hsla())
                .child(text.to_string())
        };
        let bar = StatusBar::new("statusbar-demo", &g.status_bar)
            .item(label("常规项：就绪", p))
            .item(label("常规项 2", p))
            .permanent(tool_button("sbtn-perm", "perm", "永久 perm"));
        let sb_temp = sb.clone();
        let controls = div()
            .flex()
            .flex_row()
            .gap(px(8.))
            .child(PushButton::new("sb-temp", "showMessage 3s").on_click(move |_, _, cx| {
                sb_temp.update(cx, |s, cx| s.show_message("已就绪（3 秒后自动清除）", Some(3000), cx));
            }))
            .child(PushButton::new("sb-hold", "showMessage 常驻").on_click(move |_, _, cx| {
                sb2.update(cx, |s, cx| s.show_message("常驻消息（clearMessage 才清除）", None, cx));
            }))
            .child(PushButton::new("sb-clear", "clearMessage").on_click(move |_, _, cx| {
                sb3.update(cx, |s, cx| s.clear_message(cx));
            }));
        div()
            .flex()
            .flex_col()
            .w(px(560.))
            .gap(px(8.))
            .child(controls)
            .child(bar)
    };

    let last = match &g.toolbar_last {
        Some(text) => text.to_string(),
        None => "点击任意工具条按钮".to_string(),
    };

    div()
        .id("toolbar-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("ToolBar"))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("工具条与状态栏：条底 = 按钮角色底色 + 1px 微凸边；handle 槽 8px 双阴影条，分隔 6px 中央阴影线对；条目间距 4。状态栏杆高 29（字体行高 24+3+2），showMessage 遮蔽常规项、可带超时自动清除，sizegrip 16×16 贴底右（对角线三元组，仅视觉 + 光标）。"),
        )
        .child(crate::ui::section(
            "ToolBar · 水平（movable，handle 槽在最左）",
            vec![horizontal.into_any_element()],
            p,
        ))
        .child(crate::ui::section(
            "ToolBar · 垂直（movable=false）",
            vec![vertical.into_any_element()],
            p,
        ))
        .child(crate::ui::section(
            "ToolBar · 混排（PushButton + ToolButton + 分隔）",
            vec![mixed.into_any_element()],
            p,
        ))
        .child(crate::ui::section(
            "StatusBar（ showMessage 遮蔽常规项 / 超时 / sizegrip）",
            vec![status_bar.into_any_element()],
            p,
        ))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(format!("最近点击：{last}")),
        )
        .into_any_element()
}
