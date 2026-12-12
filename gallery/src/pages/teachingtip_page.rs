//! teachingtip 页（T23/B7）——引导气泡 TeachingTip（ExTeachingTip：
//! 目标跟随 + 四向自动换边 + 尾巴锚定 + 轻关闭）。

use crate::app::Gallery;
use crate::prelude::*;
use gpui_kit::{AnyElement, Entity, IntoElement, ParentElement, Stateful, Styled, div, px};
use widgets::{TeachingTip, TeachingTipPlacement, TeachingTipState};

/// 目标按钮：prepaint 回写目标 bounds + 点击开层。
fn tip_target(
    wrap_id: &'static str,
    btn_id: &'static str,
    label: &'static str,
    tip: &Entity<TeachingTipState>,
) -> AnyElement {
    let capture = tip.clone();
    let show = tip.clone();
    div()
        .on_children_prepainted(move |bounds, _window, cx| {
            if let Some(b) = bounds.first() {
                capture.update(cx, |s, cx| s.set_target(*b, cx));
            }
        })
        .id(wrap_id)
        .child(
            PushButton::new(btn_id, label).on_click(move |_, window, cx| {
                show.update(cx, |s, cx| s.show(window, cx));
            }),
        )
        .into_any_element()
}

/// TeachingTip 页：基本 · 四向自动换边（窗口四角）· 显式方位 · 变体。
///
/// 交互：Auto 按可见面积最大侧展开（角落目标自动换边）；preferred 仅
/// 重排候选不强制；尾巴锚定目标中心（钳 13px）；轻关闭/Esc/footer/X
/// 关闭路径经状态行走 on_closed → 状态行。
pub(crate) fn build_teachingtip_page(g: &mut Gallery, p: &theme::Palette) -> AnyElement {
    let status = g
        .tip_last
        .clone()
        .unwrap_or_else(|| "点击各按钮显示气泡；关闭路径会写此状态行".into());

    // 四角模拟区：绝对定位按钮贴近内容区四角，Auto 依窗口可见面积换边。
    let corner = |wrap_id: &'static str,
                  btn_id: &'static str,
                  label: &'static str,
                  tip: &Entity<TeachingTipState>,
                  place: fn(Stateful<gpui_kit::Div>) -> Stateful<gpui_kit::Div>|
     -> AnyElement {
        let capture = tip.clone();
        let show = tip.clone();
        place(
            div()
                .on_children_prepainted(move |bounds, _window, cx| {
                    if let Some(b) = bounds.first() {
                        capture.update(cx, |s, cx| s.set_target(*b, cx));
                    }
                })
                .id(wrap_id)
                .child(
                    PushButton::new(btn_id, label).on_click(move |_, window, cx| {
                        show.update(cx, |s, cx| s.show(window, cx));
                    }),
                ),
        )
        .into_any_element()
    };

    let corner_box = div()
        .relative()
        .w(px(560.))
        .h(px(220.))
        .rounded(px(6.))
        .border_1()
        .border_color(p.frame_border().to_hsla())
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.))
                .text_color(p.text_tips().to_hsla())
                .child("目标贴近窗口四角时，Auto 按可见面积最大的一侧展开"),
        )
        .child(corner(
            "tip-corner-tl-wrap",
            "tip-corner-tl",
            "左上",
            &g.tip_corner_tl,
            |d| d.absolute().left(px(8.)).top(px(8.)),
        ))
        .child(corner(
            "tip-corner-tr-wrap",
            "tip-corner-tr",
            "右上",
            &g.tip_corner_tr,
            |d| d.absolute().right(px(8.)).top(px(8.)),
        ))
        .child(corner(
            "tip-corner-bl-wrap",
            "tip-corner-bl",
            "左下",
            &g.tip_corner_bl,
            |d| d.absolute().left(px(8.)).bottom(px(8.)),
        ))
        .child(corner(
            "tip-corner-br-wrap",
            "tip-corner-br",
            "右下",
            &g.tip_corner_br,
            |d| d.absolute().right(px(8.)).bottom(px(8.)),
        ));

    // 显式方位：共享一个目标，四钮各设 preferred 后开层。
    let dir_btn = |btn_id: &'static str,
                   label: &'static str,
                   placement: TeachingTipPlacement,
                   tip: &Entity<TeachingTipState>|
     -> AnyElement {
        let show = tip.clone();
        PushButton::new(btn_id, label)
            .on_click(move |_, window, cx| {
                show.update(cx, |s, cx| {
                    s.set_preferred_placement(placement);
                    s.show(window, cx);
                });
            })
            .into_any_element()
    };

    let cell = |w: AnyElement, name: &str| {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .child(w)
            .child(label_caption(name, p))
            .into_any_element()
    };

    div()
        .id("teachingtip-page")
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
                .child("TeachingTip"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("引导气泡（ExTeachingTip）：窗口内非模态浮层，跟随目标并按可见面积四向自动换边；尾巴锚定目标中心（钳 13px）；preferred 仅重排候选不强制（面积仍优先）；167ms OutCubic 自目标侧边原点揭示；关闭路径 = header X / footer 关闭钮（CloseButton）、外点或 Esc（LightDismiss）、dismiss()（Programmatic）。"),
        )
        .child(section(
            "TeachingTip · 基本（title + subtitle + action + header X）",
            vec![
                cell(
                    tip_target("tip-basic-wrap", "tip-basic", "显示提示", &g.tip_basic),
                    "Auto · 尾巴随目标",
                ),
            ],
            p,
        ))
        .child(section("TeachingTip · 四向自动换边（窗口四角目标）", vec![corner_box], p))
        .child(section(
            "TeachingTip · 显式方位（preferred 重排，面积仍优先）",
            vec![
                cell(
                    tip_target("tip-dir-wrap", "tip-dir-target", "目标", &g.tip_dir),
                    "共享目标",
                ),
                cell(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(dir_btn("tip-dir-top", "preferred Top", TeachingTipPlacement::Top, &g.tip_dir))
                        .child(dir_btn("tip-dir-bottom", "preferred Bottom", TeachingTipPlacement::Bottom, &g.tip_dir))
                        .into_any_element(),
                    "上/下",
                ),
                cell(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(dir_btn("tip-dir-left", "preferred Left", TeachingTipPlacement::Left, &g.tip_dir))
                        .child(dir_btn("tip-dir-right", "preferred Right", TeachingTipPlacement::Right, &g.tip_dir))
                        .into_any_element(),
                    "左/右",
                ),
            ],
            p,
        ))
        .child(section(
            "TeachingTip · 变体（轻关闭 / 无尾巴 / 无目标 / 自定义内容 / 无动画）",
            vec![
                cell(
                    tip_target("tip-light-wrap", "tip-light", "轻关闭", &g.tip_light),
                    "外点/Esc 关闭 · footer「知道了」· X 隐藏",
                ),
                cell(
                    tip_target("tip-notail-wrap", "tip-notail", "无尾巴", &g.tip_notail),
                    "TailVisibility::Collapsed",
                ),
                cell(
                    div()
                        .id("tip-notarget-wrap")
                        .child(
                            PushButton::new("tip-notarget", "无目标").on_click({
                                let show = g.tip_notarget.clone();
                                move |_, window, cx| {
                                    show.update(cx, |s, cx| s.show(window, cx));
                                }
                            }),
                        )
                        .into_any_element(),
                    "无目标 · 落窗口右下",
                ),
                cell(
                    tip_target("tip-custom-wrap", "tip-custom", "自定义内容", &g.tip_custom),
                    "content 槽任意元素",
                ),
                cell(
                    tip_target("tip-noanim-wrap", "tip-noanim", "无动画", &g.tip_noanim),
                    "animationEnabled = false",
                ),
            ],
            p,
        ))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.window_text().to_hsla())
                .child(status),
        )
        // 层挂载（开层时经 deferred(anchored) 窗口坐标浮出）。
        .child(TeachingTip::new("tip-layer-basic", &g.tip_basic))
        .child(TeachingTip::new("tip-layer-corner-tl", &g.tip_corner_tl))
        .child(TeachingTip::new("tip-layer-corner-tr", &g.tip_corner_tr))
        .child(TeachingTip::new("tip-layer-corner-bl", &g.tip_corner_bl))
        .child(TeachingTip::new("tip-layer-corner-br", &g.tip_corner_br))
        .child(TeachingTip::new("tip-layer-dir", &g.tip_dir))
        .child(TeachingTip::new("tip-layer-light", &g.tip_light))
        .child(TeachingTip::new("tip-layer-notail", &g.tip_notail))
        .child(TeachingTip::new("tip-layer-notarget", &g.tip_notarget))
        .child(TeachingTip::new("tip-layer-custom", &g.tip_custom))
        .child(TeachingTip::new("tip-layer-noanim", &g.tip_noanim))
        .into_any_element()
}
