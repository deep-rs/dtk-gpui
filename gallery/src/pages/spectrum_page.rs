//! spectrum 页（T32/B18）——实时音频频谱（ExSpectrumWidget）。
//!
//! 两实例：彩虹主表（倒影 + 峰值帽，ExSpectrumWidget 缺省形态）与单色对照
//! （无倒影/无峰值帽/32 柱）。PCM 源 = app.rs 后台循环的合成信号
//! （`spectrum_demo_chunk`，仅本页激活时喂，离页静默不烧帧）；属性按钮
//! 直接改实体，画面即时反映。

use crate::app::Gallery;
use crate::prelude::*;
use gpui_kit::{AnyElement, Entity, IntoElement, ParentElement, Styled, div, px};
use widgets::{SpectrumState, SpectrumWidget};

/// 开关类属性（按钮点击时读实体真值再取反）。
#[derive(Clone, Copy)]
enum SpectrumFlag {
    Rainbow,
    Reflection,
    PeakCap,
}

fn toggle_spectrum(
    id: &'static str,
    text: &str,
    flag: SpectrumFlag,
    state: &Entity<SpectrumState>,
) -> AnyElement {
    let state = state.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            state.update(cx, |s, cx| match flag {
                SpectrumFlag::Rainbow => s.set_rainbow_enabled(!s.rainbow_enabled, cx),
                SpectrumFlag::Reflection => s.set_reflection_enabled(!s.reflection_enabled, cx),
                SpectrumFlag::PeakCap => s.set_peak_cap_enabled(!s.peak_cap_enabled, cx),
            });
        })
        .into_any_element()
}

fn bars_button(
    id: &'static str,
    text: &str,
    count: usize,
    state: &Entity<SpectrumState>,
) -> AnyElement {
    let state = state.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            state.update(cx, |s, cx| s.set_bar_count(count, cx));
        })
        .into_any_element()
}

fn gravity_button(
    id: &'static str,
    text: &str,
    gravity: f64,
    state: &Entity<SpectrumState>,
) -> AnyElement {
    let state = state.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            state.update(cx, |s, cx| s.set_gravity(gravity, cx));
        })
        .into_any_element()
}

fn clear_button(id: &'static str, state: &Entity<SpectrumState>) -> AnyElement {
    let state = state.clone();
    PushButton::new(id, "clear")
        .on_click(move |_, _, cx| {
            state.update(cx, |s, cx| s.clear(cx));
        })
        .into_any_element()
}

fn row(items: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .children(items)
        .into_any_element()
}

/// Spectrum 页：彩虹主表 + 单色对照 + 属性按钮组。
pub(crate) fn build_spectrum_page(g: &mut Gallery, p: &theme::Palette) -> AnyElement {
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

    let main_row = div()
        .flex()
        .flex_wrap()
        .items_start()
        .justify_center()
        .gap(px(24.))
        .child(cell(
            SpectrumWidget::new("spectrum-main", &g.spectrum)
                .size(640.0, 160.0)
                .into_any_element(),
            "主表 · 彩虹 + 倒影 + 峰值帽（缺省 64 柱）",
        ))
        .child(cell(
            SpectrumWidget::new("spectrum-plain", &g.spectrum_plain)
                .size(640.0, 160.0)
                .into_any_element(),
            "对照 · 单色 + 无倒影 + 无峰值帽（32 柱）",
        ));

    let flags_row = row(vec![
        toggle_spectrum("spectrum-ck-rainbow", "彩虹色", SpectrumFlag::Rainbow, &g.spectrum),
        toggle_spectrum("spectrum-ck-reflection", "倒影", SpectrumFlag::Reflection, &g.spectrum),
        toggle_spectrum("spectrum-ck-peak", "峰值帽", SpectrumFlag::PeakCap, &g.spectrum),
    ]);
    let bars_row = row(vec![
        bars_button("spectrum-bars-16", "16 柱", 16, &g.spectrum),
        bars_button("spectrum-bars-32", "32 柱", 32, &g.spectrum),
        bars_button("spectrum-bars-64", "64 柱", 64, &g.spectrum),
        bars_button("spectrum-bars-128", "128 柱", 128, &g.spectrum),
        bars_button("spectrum-bars-256", "256 柱", 256, &g.spectrum),
    ]);
    let gravity_row = row(vec![
        gravity_button("spectrum-gravity-1", "重力 1", 1.0, &g.spectrum),
        gravity_button("spectrum-gravity-42", "重力 4.2（缺省）", 4.2, &g.spectrum),
        gravity_button("spectrum-gravity-8", "重力 8", 8.0, &g.spectrum),
        gravity_button("spectrum-gravity-20", "重力 20", 20.0, &g.spectrum),
        clear_button("spectrum-clear", &g.spectrum),
    ]);

    div()
        .id("spectrum-page")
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
                .child("SpectrumWidget"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("实时音频频谱（ExSpectrumWidget）：int16 PCM → 多声道下混 → 2048 点汉宁窗 FFT → 对数频带（连续 Bin 插值 / RMS+峰值融合）→ 等响度频倾 → dBFS(-54..-3) 归一 → 瞬态冲刺 + 重力落体 + 浮动峰值帽；圆角柱体、水波倒影镜像、彩虹/强调色。"),
        )
        .child(section("SpectrumWidget · 主表与对照", vec![main_row], p))
        .child(section("主表 · 开关", vec![flags_row], p))
        .child(section("主表 · 柱数", vec![bars_row], p))
        .child(section("主表 · 动力学", vec![gravity_row], p))
        .into_any_element()
}

/// 供 app.rs 电平源循环使用：本页激活时的合成 PCM。
pub(crate) fn spectrum_feed_chunk(frame: u64) -> Vec<i16> {
    widgets::spectrum_demo_chunk(frame, 44100, 0.045)
}
