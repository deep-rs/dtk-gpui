//! lyrics 页（T37/B12）——滚动歌词（ExLyricsWidget）。
//!
//! 主展示：多行滚动 + 卡拉 OK 扫光；位置由 app.rs 的 45ms 循环推进（本页激活
//! 且播放中）。按钮：播放/暂停、±5s、字号档、单行/多行、扫光开关、清空/恢复。

use crate::app::Gallery;
use crate::prelude::*;
use gpui_kit::{AnyElement, Entity, IntoElement, ParentElement, Styled, div, px};
use widgets::{LyricsState, LyricsViewMode, LyricsWidget};

/// 演示歌词（LRC，含一行多戳与 offset 之外的常见格式）。
pub(crate) const DEMO_LRC: &str = "\
[00:00.00]滚动歌词 · ExLyricsWidget
[00:04.00]多行视图平滑居中滚动
[00:08.00]当前行加粗并高亮
[00:12.00]唱到的部分从左往右扫光
[00:16.00]邻近行半透明次级
[00:20.00]远端行渐隐淡出
[00:24.00]上下边缘 42px 羽化
[00:28.00]滚轮可手动浏览
[00:32.00]3 秒无操作自动回正
[00:36.00]单行模式专注一句
[00:40.00][00:44.00]同一行多个时间戳
[00:48.00]最后一句
";

fn lyrics_action(
    id: &'static str,
    text: &str,
    delta: i64,
    gallery: &gpui_kit::WeakEntity<Gallery>,
) -> AnyElement {
    let gallery = gallery.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            let _ = gallery.update(cx, |g, cx| {
                g.lyrics_position = (g.lyrics_position + delta).max(0);
                let position = g.lyrics_position;
                g.lyrics.update(cx, |s, cx| s.set_position(position, cx));
                cx.notify();
            });
        })
        .into_any_element()
}

fn lyrics_toggle(
    id: &'static str,
    text: &str,
    flag: LyricsFlag,
    state: &Entity<LyricsState>,
) -> AnyElement {
    let state = state.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            state.update(cx, |s, cx| match flag {
                LyricsFlag::Karaoke => {
                    let next = !s.karaoke_progress;
                    s.set_karaoke_progress(next, cx);
                }
                LyricsFlag::ViewMode => {
                    let next = match s.view_mode {
                        LyricsViewMode::MultiLine => LyricsViewMode::SingleLine,
                        LyricsViewMode::SingleLine => LyricsViewMode::MultiLine,
                    };
                    s.set_view_mode(next, cx);
                }
            });
        })
        .into_any_element()
}

#[derive(Clone, Copy)]
enum LyricsFlag {
    Karaoke,
    ViewMode,
}

fn lyrics_level_button(
    id: &'static str,
    text: &str,
    level: usize,
    state: &Entity<LyricsState>,
) -> AnyElement {
    let state = state.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            state.update(cx, |s, cx| s.set_font_size_level(level, cx));
        })
        .into_any_element()
}

/// Lyrics 页：滚动歌词演示 + 位置/样式按钮。
pub(crate) fn build_lyrics_page(g: &mut Gallery, p: &theme::Palette) -> AnyElement {
    let playing = g.lyrics_playing;
    let position = g.lyrics_position;
    let view = LyricsWidget::new("lyrics-main", &g.lyrics)
        .size(520.0, 300.0)
        .into_any_element();

    let play_button = {
        let h = g.handle.clone();
        PushButton::new(
            "lyrics-play",
            if playing { "暂停" } else { "播放" },
        )
        .on_click(move |_, _, cx| {
            let _ = h.update(cx, |g, cx| {
                g.lyrics_playing = !g.lyrics_playing;
                cx.notify();
            });
        })
        .into_any_element()
    };
    let gallery = g.handle.clone();
    let seek_row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .child(play_button)
        .child(lyrics_action("lyrics-back-5", "−5s", -5000, &gallery))
        .child(lyrics_action("lyrics-forward-5", "+5s", 5000, &gallery))
        .child(
            div()
                .text_size(px(12.))
                .text_color(p.text_tips().to_hsla())
                .child(format!("位置 {} ms", position)),
        );
    let style_row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .child(lyrics_toggle("lyrics-karaoke", "扫光", LyricsFlag::Karaoke, &g.lyrics))
        .child(lyrics_toggle("lyrics-view", "单行/多行", LyricsFlag::ViewMode, &g.lyrics))
        .child(lyrics_level_button("lyrics-level-0", "小", 0, &g.lyrics))
        .child(lyrics_level_button("lyrics-level-1", "标准", 1, &g.lyrics))
        .child(lyrics_level_button("lyrics-level-2", "大", 2, &g.lyrics))
        .child(lyrics_level_button("lyrics-level-3", "特大", 3, &g.lyrics));

    div()
        .id("lyrics-page")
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
                .child("LyricsWidget"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("滚动歌词（ExLyricsWidget）：LRC 解析（多戳/内联逐字/offset/元信息过滤）、二分定位高亮行、OutCubic 平滑居中滚动、焦点梯队、边缘羽化、卡拉 OK 扫光与单行沉浸模式。"),
        )
        .child(section("LyricsWidget · 多行滚动", vec![view], p))
        .child(section("播放位置", vec![seek_row], p))
        .child(section("样式", vec![style_row], p))
        .into_any_element()
}
