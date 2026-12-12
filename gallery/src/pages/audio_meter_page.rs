//! audio_meter 页（T25/B3）——音频电平表（dBFS 刻度/峰值保持/衰减/单立体声）。
//!
//! 参照 ExGallery pageaudiolevelmeter：mono 105×330 RightScale 无声道标签、
//! stereo 190×330 CenterScale、属性预览 240×390（自定义刻度 + dBFS 单位 +
//! 短刻度线）。电平源 = app.rs 后台循环（45ms 正弦+伪噪声，页激活且播放中
//! 才喂，离页静默不烧帧）；「暂停」后画面静止，便于像素级截图。
//! 开关类控件的真值以实体字段为准（read→toggle→update），Gallery 侧仅镜像
//! 布尔供按钮文案使用。

use crate::app::Gallery;
use crate::prelude::*;
use gpui_kit::{AnyElement, Entity, IntoElement, ParentElement, Styled, div, px};
use widgets::{
    AudioLevelMeter, AudioMeterColorMode, AudioMeterScaleMode, AudioMeterScalePosition,
    AudioMeterState,
};

/// 颜色模式按钮（预览表）。
fn color_mode_btn(
    id: &'static str,
    text: &str,
    mode: AudioMeterColorMode,
    preview: &Entity<AudioMeterState>,
) -> AnyElement {
    let preview = preview.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            preview.update(cx, |s, cx| s.set_color_mode(mode, cx));
        })
        .into_any_element()
}

/// 刻度位置按钮（预览表）。
fn scale_pos_btn(
    id: &'static str,
    text: &str,
    pos: AudioMeterScalePosition,
    preview: &Entity<AudioMeterState>,
) -> AnyElement {
    let preview = preview.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            preview.update(cx, |s, cx| s.set_scale_position(pos, cx));
        })
        .into_any_element()
}

/// 刻度模式按钮（预览表）。
fn scale_mode_btn(
    id: &'static str,
    text: &str,
    mode: AudioMeterScaleMode,
    preview: &Entity<AudioMeterState>,
) -> AnyElement {
    let preview = preview.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            preview.update(cx, |s, cx| s.set_scale_mode(mode, cx));
        })
        .into_any_element()
}

/// 声道数按钮（预览表；setLevels 输入长度 ≠ 声道数时也会自动切换）。
fn channel_btn(
    id: &'static str,
    text: &str,
    n: usize,
    preview: &Entity<AudioMeterState>,
) -> AnyElement {
    let preview = preview.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            preview.update(cx, |s, cx| s.set_channel_count(n, cx));
        })
        .into_any_element()
}

/// 衰减速度按钮（dB/s；0 = 保持当前显示值）。
fn decay_btn(
    id: &'static str,
    text: &str,
    rate: f64,
    preview: &Entity<AudioMeterState>,
) -> AnyElement {
    let preview = preview.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            preview.update(cx, |s, cx| s.set_decay_rate(rate, cx));
        })
        .into_any_element()
}

/// 峰值保持时长按钮（ms；0 = 立即回落）。
fn hold_btn(
    id: &'static str,
    text: &str,
    ms: u32,
    preview: &Entity<AudioMeterState>,
) -> AnyElement {
    let preview = preview.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            preview.update(cx, |s, cx| s.set_peak_hold_duration(ms, cx));
        })
        .into_any_element()
}

/// 开关行的小按钮（实体字段 read→toggle→update；旗标枚举避免闭包工厂 HRTB）。
#[derive(Clone, Copy)]
enum PreviewFlag {
    PeakHold,
    Labels,
    Unit,
    TickMarks,
    Anim,
}

fn toggle_preview_flag(
    id: &'static str,
    text: &str,
    flag: PreviewFlag,
    preview: &Entity<AudioMeterState>,
) -> AnyElement {
    let preview = preview.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            let cur = match flag {
                PreviewFlag::PeakHold => preview.read(cx).peak_hold_enabled,
                PreviewFlag::Labels => preview.read(cx).channel_labels_visible,
                PreviewFlag::Unit => preview.read(cx).scale_unit_visible,
                PreviewFlag::TickMarks => preview.read(cx).scale_tick_marks_visible,
                PreviewFlag::Anim => preview.read(cx).animation_enabled,
            };
            let on = !cur;
            preview.update(cx, |s, cx| match flag {
                PreviewFlag::PeakHold => s.set_peak_hold_enabled(on, cx),
                PreviewFlag::Labels => s.set_channel_labels_visible(on, cx),
                PreviewFlag::Unit => s.set_scale_unit_visible(on, cx),
                PreviewFlag::TickMarks => s.set_scale_tick_marks_visible(on, cx),
                PreviewFlag::Anim => s.set_animation_enabled(on, cx),
            });
        })
        .into_any_element()
}

/// AudioMeter 页：三实例陈列 + 电平源开关 + 预览表实时属性。
pub(crate) fn build_audio_meter_page(g: &mut Gallery, p: &theme::Palette) -> AnyElement {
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

    // —— 陈列（Qt demo 尺寸/方位逐字）——
    let meters_row = div()
        .flex()
        .items_start()
        .justify_center()
        .gap(px(24.))
        .child(cell(
            AudioLevelMeter::new("audio-meter-mono", &g.audio_mono)
                .size(105.0, 330.0)
                .into_any_element(),
            "Mono · RightScale · 无标签",
        ))
        .child(cell(
            AudioLevelMeter::new("audio-meter-stereo", &g.audio_stereo)
                .size(190.0, 330.0)
                .into_any_element(),
            "Stereo · CenterScale",
        ))
        .child(cell(
            AudioLevelMeter::new("audio-meter-preview", &g.audio_preview)
                .size(240.0, 390.0)
                .into_any_element(),
            "预览 · 自定义刻度 + dBFS 单位 + 短刻度线",
        ));

    // —— 电平源（播放中 = 45ms 正弦+噪声；暂停后画面静止便于像素核对）——
    let play_label = if g.audio_playing { "暂停" } else { "播放" };
    let play_btn = {
        let h = g.handle.clone();
        PushButton::suggest("audio-play", play_label)
            .on_click(move |_, _, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.audio_playing = !g.audio_playing;
                    cx.notify();
                });
            })
            .into_any_element()
    };
    let feed_row = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(play_btn)
        .child(label_caption("播放中：45ms 正弦 + 伪噪声电平（页激活才喂）", p));

    // —— 预览表实时属性（行式按钮组）——
    let row = |items: Vec<AnyElement>| {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .children(items)
            .into_any_element()
    };
    let color_row = row(vec![
        color_mode_btn("audio-cm-single", "统一色", AudioMeterColorMode::SingleColor, &g.audio_preview),
        color_mode_btn("audio-cm-threshold", "警告/过载分区", AudioMeterColorMode::ThresholdColors, &g.audio_preview),
        color_mode_btn("audio-cm-gradient", "连续渐变", AudioMeterColorMode::GradientColors, &g.audio_preview),
    ]);
    let pos_row = row(vec![
        scale_pos_btn("audio-sp-none", "隐藏", AudioMeterScalePosition::NoScale, &g.audio_preview),
        scale_pos_btn("audio-sp-left", "左侧", AudioMeterScalePosition::LeftScale, &g.audio_preview),
        scale_pos_btn("audio-sp-right", "右侧", AudioMeterScalePosition::RightScale, &g.audio_preview),
        scale_pos_btn("audio-sp-center", "中间（立体声）", AudioMeterScalePosition::CenterScale, &g.audio_preview),
    ]);
    let mode_row = row(vec![
        scale_mode_btn("audio-sm-interval", "按间隔", AudioMeterScaleMode::IntervalScale, &g.audio_preview),
        scale_mode_btn("audio-sm-fixed", "固定数量", AudioMeterScaleMode::FixedTickCount, &g.audio_preview),
        scale_mode_btn("audio-sm-custom", "自定义数值", AudioMeterScaleMode::CustomScale, &g.audio_preview),
    ]);
    let channel_row = row(vec![
        channel_btn("audio-ch-1", "1 声道", 1, &g.audio_preview),
        channel_btn("audio-ch-2", "2 声道", 2, &g.audio_preview),
        channel_btn("audio-ch-4", "4 声道", 4, &g.audio_preview),
        channel_btn("audio-ch-8", "8 声道", 8, &g.audio_preview),
    ]);
    let decay_row = row(vec![
        decay_btn("audio-decay-hold", "保持 (0)", 0.0, &g.audio_preview),
        decay_btn("audio-decay-default", "缺省 36 dB/s", 36.0, &g.audio_preview),
        decay_btn("audio-decay-fast", "快速 100 dB/s", 100.0, &g.audio_preview),
    ]);
    let hold_row = row(vec![
        hold_btn("audio-hold-0", "立即回落 (0)", 0, &g.audio_preview),
        hold_btn("audio-hold-500", "500 ms", 500, &g.audio_preview),
        hold_btn("audio-hold-1000", "1000 ms", 1000, &g.audio_preview),
        hold_btn("audio-hold-2000", "2000 ms", 2000, &g.audio_preview),
    ]);

    // —— 开关与动作（真值以实体为准；开关状态直接反映在画面上）——
    let flags_row = row(vec![
        toggle_preview_flag("audio-ck-peak", "峰值保持", PreviewFlag::PeakHold, &g.audio_preview),
        toggle_preview_flag("audio-ck-labels", "声道标签", PreviewFlag::Labels, &g.audio_preview),
        toggle_preview_flag("audio-ck-unit", "刻度单位", PreviewFlag::Unit, &g.audio_preview),
        toggle_preview_flag("audio-ck-ticks", "短刻度线", PreviewFlag::TickMarks, &g.audio_preview),
        toggle_preview_flag("audio-ck-anim", "回落动画", PreviewFlag::Anim, &g.audio_preview),
    ]);
    let actions_row = row(vec![
        {
            let preview = g.audio_preview.clone();
            PushButton::new("audio-act-reset-peaks", "resetPeaks")
                .on_click(move |_, _, cx| {
                    preview.update(cx, |s, cx| s.reset_peaks(cx));
                })
                .into_any_element()
        },
        {
            let preview = g.audio_preview.clone();
            PushButton::new("audio-act-clear", "clear")
                .on_click(move |_, _, cx| {
                    preview.update(cx, |s, cx| s.clear(cx));
                })
                .into_any_element()
        },
    ]);

    div()
        .id("audio-meter-page")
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
                .child("AudioLevelMeter"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("只读音频电平表（ExAudioLevelMeter）：dBFS 刻度三模式（间隔/固定数/自定义）、峰值保持与回落、电平衰减、输入超时归零、1..=8 声道；缺省衰减 36 dB/s、峰值保持 1000ms 后按 18 dB/s 回落、输入 120ms 超时归零。"),
        )
        .child(section("AudioLevelMeter · 单声道与立体声（45ms 电平源）", vec![meters_row], p))
        .child(section("AudioLevelMeter · 电平源", vec![feed_row], p))
        .child(section("预览 · 颜色模式", vec![color_row], p))
        .child(section("预览 · 刻度位置", vec![pos_row], p))
        .child(section("预览 · 刻度生成", vec![mode_row], p))
        .child(section("预览 · 声道数", vec![channel_row], p))
        .child(section("预览 · 衰减速度", vec![decay_row], p))
        .child(section("预览 · 峰值保持", vec![hold_row], p))
        .child(section("预览 · 开关", vec![flags_row], p))
        .child(section("预览 · 动作", vec![actions_row], p))
        .into_any_element()
}
