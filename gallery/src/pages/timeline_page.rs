//! timeline 页（T29/B13）——时间轴 ExTimeline：水平/垂直、单侧/交错
//! 布局、六种状态节点（对勾/叉/感叹号/描边/呼吸环）+ Current 呼吸动画。

use crate::app::Gallery;
use crate::prelude::*;
use chrono::{Local, TimeZone};
use theme::color::DtkColor;
use gpui_kit::{AnyElement, IntoElement, div, px};
use widgets::{
    Timeline, TimelineEvent, TimelineLayoutMode, TimelineOrientation, TimelinePlacement,
    TimelineState, TimelineStatus,
};

fn demo_box(inner: AnyElement, w: f64, h: f64, p: &theme::Palette) -> AnyElement {
    div()
        .w(px(w as f32))
        .h(px(h as f32))
        .border_1()
        .border_color(
            p.q(
                theme::palette::ColorGroup::Normal,
                theme::palette::Role::Dark,
            )
            .to_hsla(),
        )
        .rounded(px(8.))
        .overflow_hidden()
        .flex_shrink_0()
        .child(inner)
        .into_any_element()
}

fn btn(
    id: &'static str,
    label: &str,
    h: &gpui_kit::WeakEntity<Gallery>,
    f: impl Fn(&mut Gallery, &mut gpui_kit::App) + 'static,
) -> AnyElement {
    let h = h.clone();
    PushButton::new(id, label)
        .on_click(move |_, _, cx| {
            let _ = h.update(cx, |g, cx| {
                f(g, cx);
                cx.notify();
            });
        })
        .into_any_element()
}

fn t(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> chrono::DateTime<Local> {
    Local.with_ymd_and_hms(y, mo, d, h, mi, 0).single().unwrap()
}

/// 全状态演示事件（六状态 + 自定义色/自定义时间文本）。
pub(crate) fn status_events() -> Vec<TimelineEvent> {
    vec![
        TimelineEvent::new("规格核对")
            .with_timestamp(t(2026, 12, 9, 14, 30))
            .with_description("extimeline.{h,cpp} 源码逐式直译，色值取字面表")
            .with_status(TimelineStatus::Completed),
        TimelineEvent::new("元素实现")
            .with_timestamp(t(2026, 12, 11, 9, 0))
            .with_description("双方向布局 + 六状态节点 + 呼吸环（本节点呼吸中）")
            .with_status(TimelineStatus::Current),
        TimelineEvent::new("像素冒烟")
            .with_description("亮暗逐位 + 交互全链路")
            .with_status(TimelineStatus::Warning),
        TimelineEvent::new("回归修复")
            .with_description("冒烟抓出的布局/绘制问题闭环")
            .with_status(TimelineStatus::Error),
        TimelineEvent::new("发布归档")
            .with_time_text("待定")
            .with_description("自定义时间文本优先于 timestamp")
            .with_status(TimelineStatus::Pending),
        TimelineEvent::new("普通节点")
            .with_timestamp(t(2026, 12, 12, 10, 0))
            .with_status(TimelineStatus::Normal),
        TimelineEvent::new("自定义色")
            .with_timestamp(t(2026, 12, 13, 10, 0))
            .with_description("setColor 仅非禁用组生效")
            .with_color(DtkColor::from_hex("#8250DF").unwrap())
            .with_status(TimelineStatus::Completed),
    ]
}

/// 动画演示事件（前后已完成、中间 Current 呼吸）。
pub(crate) fn anim_events() -> Vec<TimelineEvent> {
    vec![
        TimelineEvent::new("开始")
            .with_time_text("00:00")
            .with_status(TimelineStatus::Completed),
        TimelineEvent::new("呼吸中")
            .with_time_text("进行中")
            .with_description("animationDuration 档位切换呼吸节奏")
            .with_status(TimelineStatus::Current),
        TimelineEvent::new("结束")
            .with_time_text("--:--")
            .with_status(TimelineStatus::Pending),
    ]
}

/// Timeline 页：全状态节点 · 布局模式 · 水平轴 · 呼吸动画。
pub(crate) fn build_timeline_page(
    g: &mut Gallery,
    cx: &mut gpui_kit::App,
    p: &theme::Palette,
) -> AnyElement {
    let h = g.handle.clone();

    // 事件点击（eventClicked → 状态行；WeakEntity 捕获，carousel 同款）。
    let h_click = h.clone();
    let main_timeline = Timeline::new("tl-v-main", &g.timeline_v)
        .on_event_click(move |src, cx| {
            let _ = h_click.update(cx, |g, cx| {
                g.timeline_last = Some(format!("eventClicked → 源下标 {src}").into());
                cx.notify();
            });
        });


    // —— 控件行（共享 timeline_v 实体）——
    let mode_btn = |id: &'static str, label: &'static str, mode: TimelineLayoutMode| {
        btn(id, label, &h, move |g, cx| {
            g.timeline_v.update(cx, |s, cx| s.set_layout_mode(mode, cx));
            g.timeline_last = Some(format!("setLayoutMode({label})").into());
        })
    };
    let reverse_btn = btn("tl-reverse", "reverse 反序", &h, |g, cx| {
        let v = !g.timeline_v.read(cx).reverse;
        g.timeline_v.update(cx, |s, cx| s.set_reverse(v, cx));
        g.timeline_last = Some(format!("setReverse({v})").into());
    });
    let place_btn = btn("tl-place", "首项 placement=LeftSide", &h, |g, cx| {
        let cur = g.timeline_v.read(cx).events[0].placement;
        let next = if cur == TimelinePlacement::Automatic {
            TimelinePlacement::LeftSide
        } else if cur == TimelinePlacement::LeftSide {
            TimelinePlacement::RightSide
        } else {
            TimelinePlacement::Automatic
        };
        g.timeline_v.update(cx, |s, _| s.events[0].placement = next);
        g.timeline_last = Some(format!("events[0].setPlacement({next:?})").into());
    });
    let ts_btn = btn("tl-ts", "时间列 显/隐", &h, |g, cx| {
        let v = !g.timeline_v.read(cx).timestamp_visible;
        g.timeline_v.update(cx, |s, cx| s.set_timestamp_visible(v, cx));
        g.timeline_last = Some(format!("setTimestampVisible({v})").into());
    });
    let desc_btn = btn("tl-desc", "描述 显/隐", &h, |g, cx| {
        let v = !g.timeline_v.read(cx).description_visible;
        g.timeline_v.update(cx, |s, cx| s.set_description_visible(v, cx));
        g.timeline_last = Some(format!("setDescriptionVisible({v})").into());
    });
    let node_btn = btn("tl-node", "nodeSize 14/28", &h, |g, cx| {
        let cur = g.timeline_v.read(cx).node_size;
        let next = if cur <= 14.0 { 28.0 } else { 14.0 };
        g.timeline_v.update(cx, |s, cx| s.set_node_size(next, cx));
        g.timeline_last = Some(format!("setNodeSize({next})").into());
    });
    let spacing_btn = btn("tl-spacing", "spacing 18/40", &h, |g, cx| {
        let cur = g.timeline_v.read(cx).item_spacing;
        let next = if cur <= 18.0 { 40.0 } else { 18.0 };
        g.timeline_v.update(cx, |s, cx| s.set_item_spacing(next, cx));
        g.timeline_last = Some(format!("setItemSpacing({next})").into());
    });
    let width_btn = btn("tl-tsw", "timestampWidth 116/200", &h, |g, cx| {
        let cur = g.timeline_v.read(cx).timestamp_width;
        let next = if cur <= 116.0 { 200.0 } else { 116.0 };
        g.timeline_v.update(cx, |s, cx| s.set_timestamp_width(next, cx));
        g.timeline_last = Some(format!("setTimestampWidth({next})").into());
    });

    // —— 水平轴控件 ——
    let h_mode_btn = |id: &'static str, label: &'static str, mode: TimelineLayoutMode| {
        btn(id, label, &h, move |g, cx| {
            g.timeline_h.update(cx, |s, cx| s.set_layout_mode(mode, cx));
            g.timeline_last = Some(format!("水平 setLayoutMode({label})").into());
        })
    };
    let h_reverse_btn = btn("tl-h-reverse", "水平 reverse", &h, |g, cx| {
        let v = !g.timeline_h.read(cx).reverse;
        g.timeline_h.update(cx, |s, cx| s.set_reverse(v, cx));
        g.timeline_last = Some(format!("水平 setReverse({v})").into());
    });
    let h_node_btn = btn("tl-h-node", "水平 nodeSize 14/24", &h, |g, cx| {
        let cur = g.timeline_h.read(cx).node_size;
        let next = if cur <= 14.0 { 24.0 } else { 14.0 };
        g.timeline_h.update(cx, |s, cx| s.set_node_size(next, cx));
        g.timeline_last = Some(format!("水平 setNodeSize({next})").into());
    });

    // —— 呼吸动画控件 ——
    let anim_btn = btn("tl-anim", "呼吸 开/关", &h, |g, cx| {
        let v = !g.timeline_anim.read(cx).animation_enabled;
        g.timeline_anim.update(cx, |s, cx| s.set_animation_enabled(v, cx));
        g.timeline_last = Some(format!("setAnimationEnabled({v})").into());
    });
    let dur_btn = |id: &'static str, label: &'static str, ms: i64| {
        btn(id, label, &h, move |g, cx| {
            g.timeline_anim.update(cx, |s, cx| s.set_animation_duration(ms, cx));
            g.timeline_last = Some(format!("setAnimationDuration({ms})").into());
        })
    };
    let step_btn = btn("tl-step", "推进状态", &h, |g, cx| {
        g.timeline_anim.update(cx, |s, cx| {
            // 归档 Pending → Completed，其余前移一格（演示 itemChanged）。
            if s.events[2].status == TimelineStatus::Pending {
                s.set_event_status(2, TimelineStatus::Completed, cx);
                s.set_event_status(1, TimelineStatus::Completed, cx);
                s.set_event_status(0, TimelineStatus::Completed, cx);
            } else {
                s.set_event_status(0, TimelineStatus::Completed, cx);
                s.set_event_status(1, TimelineStatus::Current, cx);
                s.set_event_status(2, TimelineStatus::Pending, cx);
            }
        });
        g.timeline_last = Some("setStatus 轮换（呼吸跟随 Current 转移）".into());
    });

    // —— 实体快照（状态行）——
    let v = g.timeline_v.read(cx);
    let (v_mode, v_rev, v_node, v_spacing, v_ts_w, v_tsv, v_dv, v_n) = (
        v.layout_mode, v.reverse, v.node_size, v.item_spacing,
        v.timestamp_width, v.timestamp_visible, v.description_visible, v.events.len(),
    );
    let hst = g.timeline_h.read(cx);
    let (h_mode, h_rev) = (hst.layout_mode, hst.reverse);
    let ast = g.timeline_anim.read(cx);
    let (a_on, a_dur) = (ast.animation_enabled, ast.animation_duration_ms);
    drop(v);
    drop(hst);
    drop(ast);

    let controls_v = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .flex_shrink_0()
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(8.))
                .child(mode_btn("tl-m-right", "ContentOnRight", TimelineLayoutMode::ContentOnRight))
                .child(mode_btn("tl-m-left", "ContentOnLeft", TimelineLayoutMode::ContentOnLeft))
                .child(mode_btn("tl-m-alt", "Alternating", TimelineLayoutMode::Alternating))
                .child(mode_btn("tl-m-altr", "AlternatingReverse", TimelineLayoutMode::AlternatingReverse)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(8.))
                .child(reverse_btn)
                .child(place_btn)
                .child(ts_btn)
                .child(desc_btn)
                .child(node_btn)
                .child(spacing_btn)
                .child(width_btn),
        );

    div()
        .id("timeline-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("Timeline"))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("时间轴：六状态节点（完成 对勾 / 当前 强调色+呼吸环 / 警告 / 错误 / 待定 描边轨道色 / 普通 描边强调色，自定义色仅非禁用生效）；轨道 = 文字色与底色混合；布局 = 单侧（时间列宽默认 116）或交错（时间侧钳宽贴轴，可单事件覆盖奇偶）；标题加粗、描述/时间比正文小 1 号（透明度递减）；当前节点呼吸环 1400ms 循环；点击事件发 eventClicked。"),
        )
        .child(crate::ui::section(
            "Timeline · 垂直·全部状态节点（点击事件看状态行；Current 呼吸中）",
            vec![
                demo_box(
                    main_timeline.width(520.0).height(420.0).into_any_element(),
                    540.,
                    440.,
                    p,
                ),
            ],
            p,
        ))
        .child(crate::ui::section(
            "Timeline · 布局模式/属性档位（同一实体二次渲染，只读共享）",
            vec![controls_v],
            p,
        ))
        .child(crate::ui::section(
            "Timeline · 水平轴（右=下/左=上/交错；全宽居中内容跨轴）",
            vec![
                demo_box(
                    Timeline::new("tl-h", &g.timeline_h)
                        .size(720.0, 280.0)
                        .into_any_element(),
                    740.,
                    300.,
                    p,
                ),
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(h_mode_btn("tl-h-right", "内容在下", TimelineLayoutMode::ContentOnRight))
                    .child(h_mode_btn("tl-h-left", "内容在上", TimelineLayoutMode::ContentOnLeft))
                    .child(h_mode_btn("tl-h-alt", "交错", TimelineLayoutMode::Alternating))
                    .child(h_reverse_btn)
                    .child(h_node_btn)
                    .into_any_element(),
            ],
            p,
        ))
        .child(crate::ui::section(
            "Timeline · 状态节点呼吸动画（InOutSine 循环；停机不耗帧）",
            vec![
                demo_box(
                    Timeline::new("tl-anim", &g.timeline_anim)
                        .width(420.0)
                        .height(220.0)
                        .into_any_element(),
                    440.,
                    240.,
                    p,
                ),
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(anim_btn)
                    .child(dur_btn("tl-d-700", "700ms", 700))
                    .child(dur_btn("tl-d-1400", "1400ms（默认）", 1400))
                    .child(dur_btn("tl-d-2800", "2800ms", 2800))
                    .child(step_btn)
                    .into_any_element(),
                demo_box(
                    Timeline::new("tl-anim-disabled", &g.timeline_anim)
                        .width(420.0)
                        .height(220.0)
                        .disabled(true)
                        .into_any_element(),
                    440.,
                    240.,
                    p,
                ),
            ],
            p,
        ))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(format!(
                    "最近交互：{}｜垂直：{v_mode:?} reverse={v_rev} node={v_node} spacing={v_spacing} tsW={v_ts_w} 时间={v_tsv} 描述={v_dv} 共 {v_n} 项｜水平：{h_mode:?} reverse={h_rev}｜动画：enabled={a_on} {a_dur}ms",
                    g.timeline_last
                        .as_ref()
                        .map(|s| s.as_ref())
                        .unwrap_or("点事件行发 eventClicked；切换布局模式看单侧/交错"),
                )),
        )
        .into_any_element()
}
