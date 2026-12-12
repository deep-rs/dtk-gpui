//! timerdial 页（T28/B12）——计时表盘 ExTimerDial：剩余时间 HH:MM:SS +
//! 环形进度（剩余/总量，空闲满值环为空）+ 运行中预计完成胶囊；TimerCard
//! 语义引擎（开始/暂停/重置、归零自动停）、尺寸共享、禁用组调色。

use crate::app::Gallery;
use crate::prelude::*;
use gpui_kit::{AnyElement, IntoElement, div, px};
use widgets::TimerDial;

/// 演示盒（铺满型 demo 显式宽度——T12 判例）。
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
        .flex()
        .items_center()
        .justify_center()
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

/// TimerDial 页：TimerCard 引擎 · 尺寸共享 · 禁用组调色。
pub(crate) fn build_timerdial_page(
    g: &mut Gallery,
    cx: &mut gpui_kit::App,
    p: &theme::Palette,
) -> AnyElement {
    let h = g.handle.clone();
    let st = g.timer_dial.read(cx);
    let (remaining, total, running, finish_visible) = (
        st.remaining_ms,
        st.total_ms,
        st.running,
        st.finish_time_visible,
    );

    // 控件行（TimerCard::toggleRunning/resetTimer/setTimer 语义）。
    let toggle_btn = btn("timer-toggle", "开始/暂停", &h, |g, cx| {
        let run = !g.timer_dial.read(cx).running;
        g.timer_dial.update(cx, |s, cx| s.set_running(run, cx));
        g.timer_last = Some(if run { "setRunning(true)".into() } else { "setRunning(false)".into() });
    });
    let reset_btn = btn("timer-reset", "重置", &h, |g, cx| {
        g.timer_dial.update(cx, |s, cx| s.reset_timer(cx));
        g.timer_last = Some("resetTimer".into());
    });
    let dur_30s = btn("timer-dur-30s", "30 秒", &h, |g, cx| {
        g.timer_dial.update(cx, |s, cx| s.set_time(30_000, 30_000, false, cx));
        g.timer_last = Some("setTime(30s, 30s, false)".into());
    });
    let dur_1m = btn("timer-dur-1m", "1 分钟", &h, |g, cx| {
        g.timer_dial.update(cx, |s, cx| s.set_time(60_000, 60_000, false, cx));
        g.timer_last = Some("setTime(60s, 60s, false)".into());
    });
    let dur_5m = btn("timer-dur-5m", "5 分钟", &h, |g, cx| {
        g.timer_dial.update(cx, |s, cx| s.set_time(300_000, 300_000, false, cx));
        g.timer_last = Some("setTime(300s, 300s, false)".into());
    });
    let dur_90s = btn("timer-dur-90s", "90 秒（1:30）", &h, |g, cx| {
        g.timer_dial.update(cx, |s, cx| s.set_time(90_000, 90_000, false, cx));
        g.timer_last = Some("setTime(90s, 90s, false)".into());
    });
    let finish_btn = btn("timer-finish-toggle", "完成提示 开/关", &h, |g, cx| {
        let v = !g.timer_dial.read(cx).finish_time_visible;
        g.timer_dial.update(cx, |s, cx| s.set_finish_time_visible(v, cx));
        g.timer_last = Some(format!("setFinishTimeVisible({v})").into());
    });
    // 剩余 = 总量一半（静态部分环：不 running 也显示）。
    let half_btn = btn("timer-half", "剩余设为一半", &h, |g, cx| {
        let total = g.timer_dial.read(cx).total_ms;
        g.timer_dial.update(cx, |s, cx| {
            s.set_remaining_ms(total / 2, cx);
        });
        g.timer_last = Some(format!("setRemainingMilliseconds({})", total / 2).into());
    });

    // 主体：同一状态实体三渲染（260 主盘 / 190 迷你 / 340 大盘）+ 禁用对照。
    let main_dial = TimerDial::new("timer-dial-main", &g.timer_dial);
    let mini_dial = TimerDial::new("timer-dial-mini", &g.timer_dial).size(190.0, 190.0);
    let large_dial = TimerDial::new("timer-dial-large", &g.timer_dial).size(340.0, 340.0);
    let disabled_dial = TimerDial::new("timer-dial-disabled", &g.timer_dial).disabled(true);

    let status = format!(
        "remaining {} ms / total {} ms · running {} · finishTimeVisible {} · HH:MM:SS 环 = 剩余/总量",
        remaining, total, running, finish_visible
    );

    div()
        .id("timerdial-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("TimerDial"))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("计时表盘（Fluent ExTimerDial 语义）：中心 HH:MM:SS（秒向上取整、字号 clamp(28, side×0.17, 48)）；环 = 剩余/总量（12 点顺时针 RoundCap、厚度 max(10, side×0.055)、轨道 Mid α105），空闲满值环为空、非 running 只要有剩余就显示部分环；运行中显示预计完成胶囊（字形+HH:mm、Button α210、中心 +42px）且时间上移 12px；引擎 = 示例 TimerCard（100ms 壁钟、暂停先推进、归零自动停、零值再开重置为总量）。"),
        )
        .child(crate::ui::section(
            "TimerDial · 开始/暂停/重置 + 时长档位（260 表盘）",
            vec![
                demo_box(main_dial.into_any_element(), 300., 300., p),
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(toggle_btn)
                    .child(reset_btn)
                    .child(finish_btn)
                    .child(half_btn)
                    .into_any_element(),
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(dur_30s)
                    .child(dur_1m)
                    .child(dur_90s)
                    .child(dur_5m)
                    .into_any_element(),
            ],
            p,
        ))
        .child(crate::ui::section(
            "TimerDial · 尺寸共享（190 迷你 / 340 大盘，同一状态实体）",
            vec![
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.))
                    .flex_shrink_0()
                    .child(demo_box(mini_dial.into_any_element(), 220., 220., p))
                    .child(demo_box(large_dial.into_any_element(), 360., 360., p))
                    .into_any_element(),
            ],
            p,
        ))
        .child(crate::ui::section(
            "TimerDial · 禁用组调色（palette Disabled 组：环 = fillAccentDisabled）",
            vec![
                demo_box(disabled_dial.into_any_element(), 260., 260., p),
                div()
                    .text_size(px(13.))
                    .text_color(p.text_tips().to_hsla())
                    .child("禁用 = QWidget enabled 语义（palette CurrentColorGroup 切 Disabled），只影响颜色不阻断引擎；环禁用色 = WINUI3 fillAccentDisabled（亮黑 α55 / 暗白 α40）。")
                    .into_any_element(),
            ],
            p,
        ))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(format!(
                    "最近交互：{}｜当前：{status}",
                    g.timer_last
                        .as_ref()
                        .map(|s| s.as_ref())
                        .unwrap_or("点「开始/暂停」起跑；运行中显示预计完成胶囊"),
                )),
        )
        .into_any_element()
}
