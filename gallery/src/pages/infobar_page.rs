//! infobar 页（T26/B6）——通知条 InfoBar + InfoBarHost（四级严重度、
//! 窄容器自适应、六向定位、多条堆叠 FIFO、超时悬停暂停、Element
//! 进出场动效）。

use crate::app::Gallery;
use crate::prelude::*;
use gpui_kit::{AnyElement, Entity, IntoElement, ParentElement, Styled, div, px};
use widgets::{InfoBar, InfoBarHost, InfoBarPosition, InfoBarSeverity};

/// 内联通知条（保持实体引用渲染；open 状态驱动显隐）。
fn bar(id: &'static str, state: &Entity<widgets::InfoBarState>) -> AnyElement {
    InfoBar::new(id, state).into_any_element()
}

/// InfoBar 页：内联四级 · 变体与自适应 · Host 六向弹出（堆叠/超时）。
///
/// 交互：动作钮/关闭钮/重开写状态行；Host 六向按钮按缺省超时弹
/// Success 通知（窗口边缘滑入、4500ms 超时、悬停暂停）；「堆叠 ×3」
/// 连发三条演示 FIFO 堆叠与补位滑动；超时档位切换 defaultTimeout。
pub(crate) fn build_infobar_page(
    g: &mut Gallery,
    cx: &mut gpui_kit::App,
    p: &theme::Palette,
) -> AnyElement {
    let last = g
        .infobar_last
        .clone()
        .unwrap_or_else(|| "点击六向按钮弹出通知；动作/关闭与超时到期会写此状态行".into());
    let host = g.infobar_host.clone();
    let (timeout_ms, queued) = {
        let h = host.read(cx);
        (h.default_timeout(), h.entries_len())
    };
    let status = format!("{last} · defaultTimeout={timeout_ms}ms · 在队 {queued} 条");

    // 重开四条（关闭钮动画收起后可一键还原）。
    let reopen = {
        let bars = [
            g.ib_info.clone(),
            g.ib_success.clone(),
            g.ib_warning.clone(),
            g.ib_error.clone(),
        ];
        PushButton::new("ib-reopen", "重开四条").on_click(move |_, _window, cx| {
            for b in &bars {
                b.update(cx, |s, cx| s.open(cx));
            }
        })
    };
    let reopen_all = {
        let bars = [
            g.ib_variant.clone(),
            g.ib_noclose.clone(),
            g.ib_narrow.clone(),
            g.ib_noanim.clone(),
        ];
        PushButton::new("ib-reopen-all", "重开变体").on_click(move |_, _window, cx| {
            for b in &bars {
                b.update(cx, |s, cx| s.open(cx));
            }
        })
    };

    // Host 六向按钮。
    let pos_btn = |id: &'static str, label: &'static str, pos: InfoBarPosition| {
        let host = host.clone();
        PushButton::new(id, label).on_click(move |_, _window, cx| {
            host.update(cx, |h, cx| {
                h.show_info_bar(
                    InfoBarSeverity::Success,
                    "通知",
                    format!("来自 {label} 的窗口级通知（4500ms 超时，悬停暂停）"),
                    pos,
                    -1,
                    cx,
                );
            });
        })
    };

    // 堆叠 ×3（同锚点连发，演示 FIFO 堆叠）。
    let stack3 = {
        let host = host.clone();
        PushButton::new("ib-stack3", "堆叠 ×3（TopRight）").on_click(move |_, _window, cx| {
            host.update(cx, |h, cx| {
                for i in 1..=3 {
                    h.show_info_bar(
                        InfoBarSeverity::Informational,
                        "堆叠通知",
                        format!("第 {i} 条：同锚点按加入顺序堆叠，放不下时严格 FIFO 排队"),
                        InfoBarPosition::TopRight,
                        -1,
                        cx,
                    );
                }
            });
        })
    };

    // dismissAll。
    let dismiss_all = {
        let host = host.clone();
        PushButton::new("ib-dismiss-all", "全部收起").on_click(move |_, _window, cx| {
            host.update(cx, |h, cx| h.dismiss_all(cx));
        })
    };

    // 超时档位（defaultTimeout：缺省 4500 / 常驻 0 / 短 2000）。
    let timeout_btn = |id: &'static str, label: &'static str, ms: u64| {
        let host = host.clone();
        PushButton::new(id, label).on_click(move |_, _window, cx| {
            host.update(cx, |h, cx| h.set_default_timeout(ms, cx));
        })
    };

    let cell = |w: AnyElement, name: &str| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(w)
            .child(label_caption(name, p))
            .into_any_element()
    };

    let four_col = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .w(px(560.))
        .child(bar("ib-info", &g.ib_info))
        .child(bar("ib-success", &g.ib_success))
        .child(bar("ib-warning", &g.ib_warning))
        .child(bar("ib-error", &g.ib_error));

    let variant_col = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .w(px(560.))
        .child(bar("ib-variant", &g.ib_variant))
        .child(bar("ib-noclose", &g.ib_noclose))
        .child(bar("ib-noanim", &g.ib_noanim));

    let narrow_box = div()
        .w(px(320.))
        .rounded(px(6.))
        .border_1()
        .border_color(p.frame_border().to_hsla())
        .p(px(8.))
        .child(bar("ib-narrow", &g.ib_narrow));

    div()
        .id("infobar-page")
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
                .child("InfoBar"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("通知条：页面内非阻塞通知（四级严重度、窄容器自动纵排换行、167ms 高度展开）＋ 窗口级六向弹出宿主（堆叠先进先出、超时、悬停暂停、滑入/淡出/补位动效）。"),
        )
        .child(section(
            "InfoBar · 内联四级（title + message + action + 关闭钮）",
            vec![
                cell(four_col.into_any_element(), "Informational / Success / Warning / Error"),
                cell(reopen.into_any_element(), "关闭后一键还原"),
            ],
            p,
        ))
        .child(section(
            "InfoBar · 变体（无标题无图标 / 不可关闭 / 无动画 / 窄容器自适应）",
            vec![
                cell(variant_col.into_any_element(), "仅消息 · closable=false · animation=false"),
                cell(narrow_box.into_any_element(), "320px 窄容器：横排放不下自动纵排换行"),
                cell(reopen_all.into_any_element(), "重开变体三条"),
            ],
            p,
        ))
        .child(section(
            "InfoBarHost · 六向定位（窗口边缘滑入 · 4500ms 超时 · 悬停暂停）",
            vec![
                cell(
                    pos_btn("ib-pos-tl", "TopLeft", InfoBarPosition::TopLeft).into_any_element(),
                    "左上",
                ),
                cell(
                    pos_btn("ib-pos-t", "Top", InfoBarPosition::Top).into_any_element(),
                    "顶部居中",
                ),
                cell(
                    pos_btn("ib-pos-tr", "TopRight", InfoBarPosition::TopRight).into_any_element(),
                    "右上",
                ),
                cell(
                    pos_btn("ib-pos-bl", "BottomLeft", InfoBarPosition::BottomLeft).into_any_element(),
                    "左下",
                ),
                cell(
                    pos_btn("ib-pos-b", "Bottom", InfoBarPosition::Bottom).into_any_element(),
                    "底部居中",
                ),
                cell(
                    pos_btn("ib-pos-br", "BottomRight", InfoBarPosition::BottomRight).into_any_element(),
                    "右下",
                ),
                cell(stack3.into_any_element(), "连发三条演示堆叠与补位"),
                cell(dismiss_all.into_any_element(), "dismissAll"),
            ],
            p,
        ))
        .child(section(
            "InfoBarHost · 超时档位（defaultTimeout）",
            vec![
                cell(
                    timeout_btn("ib-to-default", "4500ms（缺省）", 4500).into_any_element(),
                    "参照缺省",
                ),
                cell(
                    timeout_btn("ib-to-short", "2000ms（短）", 2000).into_any_element(),
                    "短超时",
                ),
                cell(
                    timeout_btn("ib-to-sticky", "0（常驻）", 0).into_any_element(),
                    "不自动关闭",
                ),
            ],
            p,
        ))
        .child(
            div()
                .text_size(px(12.))
                .text_color(p.text().to_hsla())
                .child(status),
        )
        // Host 覆盖层（deferred/anchored 窗口坐标浮出；页面级挂载）。
        .child(InfoBarHost::new("infobar-host", &g.infobar_host))
        .into_any_element()
}
