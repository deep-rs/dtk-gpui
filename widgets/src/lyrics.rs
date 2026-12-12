//! 滚动歌词 LyricsWidget（B12 `ExLyricsWidget` 语义直译）。
//!
//! 真值来源：`ExWidgets/media/exlyricswidget.{h,cpp}`（123+1238 行，纯 QPainter 矢量）。
//!
//! - **LRC 解析**：`[offset:±N]` 加到每行时间；时间戳 `[mm:ss]`、`[mm:ss.xx]`、
//!   `[mm:ss:xxx]`，一行多戳逐戳成行；戳间内联文字拼回整句（逐字轴）；
//!   `<mm:ss.xx>` 逐字标签剔除；空文本丢弃；元信息行（含冒号或「作词/作曲…」
//!   开头）过滤；最后按时间稳定排序。
//! - **高亮行**：二分查找 `timeMs <= 当前播放位置` 的最大下标（未开始 −1）。
//! - **布局**：基础行高按字号档 28/34/40/48；可用宽 = max(60, 控件宽−32)；
//!   每行高 = max(基础, 文本折行高 + 8)；当前行用大字号粗体。
//! - **滚动**：目标 = 当前行中心对齐控件几何中心；OutCubic 缓动，时长
//!   `scrollDurationMs`（缺省 350ms）；用户滚轮接管后暂停自动滚动，3 秒无
//!   操作自动回正。
//! - **焦点梯队**：活跃行高亮色（缺省强调色），唱到的部分从左往右扫光；
//!   邻近行按距离 1/2/其它 → α 0.58/0.38/0.22；上下边缘 42px 渐变羽化。
//! - **单行模式**：只显示当前行（负索引取第 0 行），大字号粗体 + 进度扫光，
//!   无羽化；无歌词时居中显示状态提示。
//!
//! 本仓差异（记录在案）：字体 pt 按 96dpi 换算 px（`pt×4/3`）；文本测量用
//! `window.text_system()` 实测宽度 + 逐字符宽度估算折行；扫光裁切用
//! `overflow_hidden` 容器近似 Qt 的 `setClipRect`（文本单行时等价）。

use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, App, Context, ElementId, Entity, FontWeight, Hsla, IntoElement, RenderOnce,
    SharedString, TextRun, Window,
};

use theme::font::DtkThemeFontExt as _;
use theme::palette::{ColorGroup, Role};
use theme::ActiveDtkTheme;

use crate::a11y::{self, A11yExt as _};

/// 缺省滚动时长（ms，`DefaultScrollDurationMs`）。
pub const LYRICS_DEFAULT_SCROLL_MS: u64 = 350;
/// 缺省字号档（0 小 / 1 标准 / 2 大 / 3 特大）。
pub const LYRICS_DEFAULT_FONT_LEVEL: usize = 1;
/// 缺省开启卡拉 OK 扫光。
pub const LYRICS_DEFAULT_KARAOKE: bool = true;
/// 边缘羽化距离（px，`kFadeDistance`）。
pub const LYRICS_FADE_DISTANCE: f64 = 42.0;
/// 用户滚轮接管后回正延时（ms）。
pub const LYRICS_USER_SCROLL_RESET_MS: u64 = 3000;
/// 滚动动画帧间隔（ms）。
pub const LYRICS_TICK_MS: u64 = 16;
/// 滚轮每点滚动量（`−angleDelta.y × 0.45`）。
pub const LYRICS_WHEEL_STEP: f64 = 0.45;

/// 无歌词占位文案的 i18n 键（`widgets/locales/{en,zh-CN}.yml`）。
const LYRICS_EMPTY_KEY: &str = "dtk.lyrics.empty";

/// 无歌词占位文案（随进程 locale）。
fn lyrics_empty_message() -> SharedString {
    crate::i18n::t(LYRICS_EMPTY_KEY).into()
}

/// 单行歌词（`ExLyricLine`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LyricLine {
    /// 开始时间（ms）。
    pub time_ms: i64,
    /// 正文。
    pub text: SharedString,
}

impl LyricLine {
    /// 新建。
    pub fn new(time_ms: i64, text: impl Into<SharedString>) -> Self {
        Self {
            time_ms,
            text: text.into(),
        }
    }

    /// 文本去空白后非空。
    pub fn is_valid(&self) -> bool {
        !self.text.trim().is_empty()
    }
}

/// 视图模式（`ViewMode`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LyricsViewMode {
    /// 多行滚动（缺省）。
    #[default]
    MultiLine,
    /// 单行卡拉 OK 沉浸。
    SingleLine,
}

/// 字号档的 `(活跃行 pt, 普通行 pt, 基础行高)`。
pub fn lyrics_level_metrics(level: usize) -> (f64, f64, f64) {
    match level {
        0 => (11.0, 9.0, 28.0),
        2 => (15.0, 12.0, 40.0),
        3 => (17.0, 13.0, 48.0),
        _ => (13.0, 10.0, 34.0),
    }
}

/// pt → px（Qt 96dpi 换算）。
pub fn lyrics_font_px(pt: f64) -> f64 {
    pt * 4.0 / 3.0
}

/// 逐字符宽度估算（ASCII 0.55em，其余 1em）——折行高度用。
pub fn lyrics_estimated_text_width(text: &str, font_px: f64) -> f64 {
    text.chars()
        .map(|c| if c.is_ascii() { font_px * 0.55 } else { font_px })
        .sum()
}

/// 单行文本折行后的高度：`max(基础行高, 行数×字号×1.2 + 8)`。
pub fn lyrics_wrapped_height(
    text: &str,
    font_px: f64,
    available_width: f64,
    base_line_height: f64,
) -> f64 {
    let width = lyrics_estimated_text_width(text, font_px);
    let rows = (width / available_width.max(1.0)).ceil().max(1.0);
    (rows * font_px * 1.2 + 8.0).max(base_line_height)
}

/// 布局结果（行高/偏移/总高）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LyricsLayout {
    pub line_heights: Vec<f64>,
    pub line_offsets: Vec<f64>,
    pub total_content_height: f64,
}

/// 重算布局（`recalculateLayout` 直译；折行按 `width−32`）。
pub fn lyrics_layout(
    lines: &[LyricLine],
    current_index: i32,
    width: f64,
    level: usize,
) -> LyricsLayout {
    let mut layout = LyricsLayout::default();
    if lines.is_empty() {
        return layout;
    }
    let (active_pt, normal_pt, base) = lyrics_level_metrics(level);
    let available = (width - 32.0).max(60.0);
    let mut offset = 0.0;
    for (i, line) in lines.iter().enumerate() {
        layout.line_offsets.push(offset);
        let font = if i as i32 == current_index {
            lyrics_font_px(active_pt)
        } else {
            lyrics_font_px(normal_pt)
        };
        let height = lyrics_wrapped_height(&line.text, font, available, base);
        layout.line_heights.push(height);
        offset += height;
    }
    layout.total_content_height = offset;
    layout
}

/// 二分查找：`timeMs <= ms` 的最大下标；无 → −1（`findLineIndexAtPosition`）。
pub fn lyrics_line_index_at(lines: &[LyricLine], ms: i64) -> i32 {
    let mut left = 0i64;
    let mut right = lines.len() as i64 - 1;
    let mut answer = -1i32;
    while left <= right {
        let mid = left + (right - left) / 2;
        if lines[mid as usize].time_ms <= ms {
            answer = mid as i32;
            left = mid + 1;
        } else {
            right = mid - 1;
        }
    }
    answer
}

/// 单行模式展示下标（负/越界 → 0）。
pub fn lyrics_single_line_index(lines_len: usize, current_index: i32) -> usize {
    if current_index < 0 || current_index as usize >= lines_len {
        0
    } else {
        current_index as usize
    }
}

/// 当前句扫光进度（`karaokeProgress` 逐式：naturalDuration 留白规则）。
pub fn lyrics_line_progress(
    position_ms: i64,
    start_ms: i64,
    next_start_ms: Option<i64>,
    text: &str,
) -> f64 {
    let text_len = text.trim().chars().count().max(1) as i64;
    let end_ms = match next_start_ms {
        Some(next) => {
            let natural = (text_len * 300).max(2000);
            if next - start_ms > natural + 1500 {
                start_ms + natural
            } else {
                next
            }
        }
        None => start_ms + (text_len * 350).max(3000),
    };
    if position_ms <= start_ms {
        0.0
    } else if position_ms >= end_ms {
        1.0
    } else {
        let duration = end_ms - start_ms;
        if duration > 0 {
            ((position_ms - start_ms) as f64 / duration as f64).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }
}

/// 非活跃行的透明度梯度：距离 1 → 0.58、2 → 0.38、其余 0.22。
pub fn lyrics_distance_alpha(distance: i32) -> f64 {
    match distance {
        1 => 0.58,
        2 => 0.38,
        _ => 0.22,
    }
}

/// 上下边缘羽化 α（42px 渐变；区间外 1）。
pub fn lyrics_edge_alpha(line_mid_y: f64, height: f64) -> f64 {
    if line_mid_y < LYRICS_FADE_DISTANCE {
        (line_mid_y / LYRICS_FADE_DISTANCE).clamp(0.0, 1.0)
    } else if line_mid_y > height - LYRICS_FADE_DISTANCE {
        ((height - line_mid_y) / LYRICS_FADE_DISTANCE).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// 行顶 y：`中心 − 滚动值 + 行偏移`。
pub fn lyrics_line_y(center_y: f64, scroll_y: f64, line_offset: f64) -> f64 {
    center_y - scroll_y + line_offset
}

/// 目标滚动值：当前行中心对齐控件中心（无行 → 0）。
pub fn lyrics_target_scroll(layout: &LyricsLayout, current_index: i32) -> f64 {
    if current_index < 0 || current_index as usize >= layout.line_offsets.len() {
        return 0.0;
    }
    let index = current_index as usize;
    layout.line_offsets[index] + layout.line_heights[index] * 0.5
}

/// OutCubic 缓动。
pub fn lyrics_out_cubic(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// 元信息行判定（含冒号，或以作词/作曲等开头）。
pub fn lyrics_is_meta_line(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.contains(':') {
        return true;
    }
    const PREFIXES: &[&str] = &[
        "作词", "作曲", "编曲", "制作人", "出品", "监制", "和声", "企划", "统筹", "推广", "发行",
        "录音", "混音", "母带",
    ];
    PREFIXES.iter().any(|prefix| trimmed.starts_with(prefix))
}

/// 解析 LRC 全文（`setLyrics` 直译，含多戳/内联文字/逐字标签/元信息过滤）。
pub fn parse_lrc(content: &str) -> Vec<LyricLine> {
    if content.trim().is_empty() {
        return Vec::new();
    }
    let offset_ms: i64 = find_offset_ms(content).unwrap_or(0);

    let mut parsed: Vec<LyricLine> = Vec::new();
    for raw in content.split('\n') {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let stamps = lrc_stamps(line, offset_ms);
        if stamps.is_empty() {
            continue;
        }
        // 戳间文字拼回整句；存在「戳与戳之间的非空文字」时只保留首戳。
        let mut text = String::new();
        let mut inline_text = false;
        for (i, (_, _start, end)) in stamps.iter().enumerate() {
            let from = *end;
            let to = stamps
                .get(i + 1)
                .map(|s| s.1)
                .unwrap_or(line.len());
            let piece = &line[from.min(line.len())..to.min(line.len())];
            if i + 1 < stamps.len() && !piece.trim().is_empty() {
                inline_text = true;
            }
            text.push_str(piece);
        }
        let text = strip_word_tags(&text);
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        if inline_text {
            parsed.push(LyricLine::new(stamps[0].0, text));
        } else {
            for (time, _, _) in &stamps {
                parsed.push(LyricLine::new(*time, text));
            }
        }
    }
    parsed
}

/// `[offset:±N]`（大小写不敏感）。
fn find_offset_ms(content: &str) -> Option<i64> {
    let lower = content.to_ascii_lowercase();
    let start = lower.find("[offset:")?;
    let rest = &content[start + 8..];
    let end = rest.find(']')?;
    rest[..end].trim().parse().ok()
}

/// 一行内的全部时间戳 `(timeMs, startPos, endPos)`。
fn lrc_stamps(line: &str, offset_ms: i64) -> Vec<(i64, usize, usize)> {
    let bytes = line.as_bytes();
    let mut stamps = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'[' {
            i += 1;
            continue;
        }
        // [digits:digits] 或 [digits:digits.xxx] / [digits:digits:xxx]
        let mut j = i + 1;
        let min_start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() && j - min_start < 3 {
            j += 1;
        }
        if j == min_start || j >= bytes.len() || bytes[j] != b':' {
            i += 1;
            continue;
        }
        let min: i64 = line[min_start..j].parse().unwrap_or(0);
        j += 1;
        let sec_start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() && j - sec_start < 2 {
            j += 1;
        }
        if j == sec_start {
            i += 1;
            continue;
        }
        let sec: i64 = line[sec_start..j].parse().unwrap_or(0);
        let mut ms: i64 = 0;
        if j < bytes.len() && (bytes[j] == b'.' || bytes[j] == b':') {
            let dot = j;
            j += 1;
            let ms_start = j;
            while j < bytes.len() && bytes[j].is_ascii_digit() && j - ms_start < 3 {
                j += 1;
            }
            if j > ms_start {
                let digits = &line[ms_start..j];
                ms = digits.parse().unwrap_or(0);
                match digits.len() {
                    1 => ms *= 100,
                    2 => ms *= 10,
                    _ => {}
                }
            } else {
                j = dot;
            }
        }
        if j < bytes.len() && bytes[j] == b']' {
            let end = j + 1;
            stamps.push((((min * 60 + sec) * 1000 + ms + offset_ms).max(0), i, end));
            i = end;
        } else {
            i += 1;
        }
    }
    stamps
}

/// 剔除 `<mm:ss.xx>` 逐字标签。
fn strip_word_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            if let Some(close) = text[i + 1..].find('>') {
                let inner = &text[i + 1..i + 1 + close];
                let mut parts = inner.split([':', '.']);
                let ok = matches!(
                    (parts.next(), parts.next()),
                    (Some(m), Some(s))
                        if !m.is_empty()
                            && m.len() <= 3
                            && m.chars().all(|c| c.is_ascii_digit())
                            && !s.is_empty()
                            && s.chars().all(|c| c.is_ascii_digit())
                );
                if ok {
                    i += close + 2;
                    continue;
                }
            }
        }
        let ch = text[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

// ---------------------------------------------------------------------------
// 状态实体
// ---------------------------------------------------------------------------

/// 歌词状态（配置 + 数据 + 滚动动画）。
pub struct LyricsState {
    /// 歌词行。
    pub lines: Vec<LyricLine>,
    /// 当前高亮行（−1 = 未开始）。
    pub current_index: i32,
    /// 当前播放位置（ms）。
    pub current_position_ms: i64,
    /// 占位提示。
    pub status_message: SharedString,
    /// 高亮色（None = 强调色）。
    pub highlight_color: Option<Hsla>,
    /// 字号档（0..3）。
    pub font_size_level: usize,
    /// 自动滚动。
    pub auto_scroll: bool,
    /// 滚动动画时长（ms）。
    pub scroll_duration_ms: u64,
    /// 卡拉 OK 扫光。
    pub karaoke_progress: bool,
    /// 视图模式。
    pub view_mode: LyricsViewMode,
    /// 当前滚动位置。
    pub current_scroll_y: f64,
    /// 目标滚动位置。
    pub target_scroll_y: f64,
    /// 用户滚轮接管中。
    pub is_user_scrolling: bool,
    /// 布局宽度（折行按 `宽度−32`；Qt 用控件宽，本仓由调用方设置）。
    pub layout_width: f64,
    /// 布局缓存。
    pub layout: LyricsLayout,

    scroll_from: f64,
    scroll_started: Option<Instant>,
    running: bool,
    epoch: u64,
}

impl LyricsState {
    /// 缺省构造（ExLyricsWidget 构造器 + 属性缺省）。
    pub fn new() -> Self {
        Self {
            lines: Vec::new(),
            current_index: -1,
            current_position_ms: 0,
            status_message: lyrics_empty_message(),
            highlight_color: None,
            font_size_level: LYRICS_DEFAULT_FONT_LEVEL,
            auto_scroll: true,
            scroll_duration_ms: LYRICS_DEFAULT_SCROLL_MS,
            karaoke_progress: LYRICS_DEFAULT_KARAOKE,
            view_mode: LyricsViewMode::MultiLine,
            current_scroll_y: 0.0,
            target_scroll_y: 0.0,
            is_user_scrolling: false,
            layout_width: 320.0,
            layout: LyricsLayout::default(),
            scroll_from: 0.0,
            scroll_started: None,
            running: false,
            epoch: 0,
        }
    }

    /// 当前行文本。
    pub fn current_line_text(&self) -> SharedString {
        self.lines
            .get(self.current_index.max(0) as usize)
            .filter(|_| self.current_index >= 0)
            .map(|line| line.text.clone())
            .unwrap_or_default()
    }

    /// 设置布局宽度并重排。
    pub fn set_layout_width(&mut self, width: f64, cx: &mut Context<Self>) {
        if !width.is_finite() || (self.layout_width - width).abs() < f64::EPSILON {
            return;
        }
        self.layout_width = width;
        self.recalculate_layout();
        cx.notify();
    }

    /// 设置歌词全文（LRC）。
    pub fn set_lyrics(&mut self, content: &str, cx: &mut Context<Self>) {
        let lines = parse_lrc(content);
        self.set_lyrics_lines(lines, cx);
    }

    /// 设置已解析歌词（过滤元信息 + 稳定排序 + 重置状态）。
    pub fn set_lyrics_lines(&mut self, lines: Vec<LyricLine>, cx: &mut Context<Self>) {
        self.lines = lines
            .into_iter()
            .filter(|line| !lyrics_is_meta_line(&line.text))
            .collect();
        self.lines
            .sort_by(|a, b| a.time_ms.partial_cmp(&b.time_ms).unwrap_or(std::cmp::Ordering::Equal));
        self.current_index = -1;
        self.current_position_ms = 0;
        self.current_scroll_y = 0.0;
        self.target_scroll_y = 0.0;
        self.is_user_scrolling = false;
        self.scroll_started = None;
        if self.lines.is_empty() {
            self.status_message = lyrics_empty_message();
        }
        self.recalculate_layout();
        cx.notify();
    }

    /// 设置播放位置（ms）：更新高亮行并在需要时滚动。
    pub fn set_position(&mut self, position_ms: i64, cx: &mut Context<Self>) {
        self.current_position_ms = position_ms;
        if self.lines.is_empty() {
            return;
        }
        let new_index = lyrics_line_index_at(&self.lines, position_ms);
        if new_index != self.current_index {
            self.current_index = new_index;
            self.recalculate_layout();
            if self.auto_scroll && !self.is_user_scrolling {
                self.update_target_scroll(true, cx);
            } else {
                cx.notify();
            }
        } else if self.karaoke_progress || self.view_mode == LyricsViewMode::SingleLine {
            cx.notify();
        }
    }

    /// 设置占位提示。
    pub fn set_status_message(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.status_message = message.into();
        cx.notify();
    }

    /// 清空歌词并恢复缺省占位提示。
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.set_lyrics_lines(Vec::new(), cx);
        self.status_message = lyrics_empty_message();
        cx.notify();
    }

    /// 手动滚动到指定行并居中。
    pub fn scroll_to_line(&mut self, index: usize, animated: bool, cx: &mut Context<Self>) {
        if index >= self.lines.len() {
            return;
        }
        self.current_index = index as i32;
        self.recalculate_layout();
        self.update_target_scroll(animated, cx);
    }

    /// 字号档（0..3）。
    pub fn set_font_size_level(&mut self, level: usize, cx: &mut Context<Self>) {
        let level = level.min(3);
        if self.font_size_level == level {
            return;
        }
        self.font_size_level = level;
        self.recalculate_layout();
        self.update_target_scroll(false, cx);
    }

    /// 卡拉 OK 扫光开关。
    pub fn set_karaoke_progress(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.karaoke_progress == enabled {
            return;
        }
        self.karaoke_progress = enabled;
        cx.notify();
    }

    /// 视图模式。
    pub fn set_view_mode(&mut self, mode: LyricsViewMode, cx: &mut Context<Self>) {
        if self.view_mode == mode {
            return;
        }
        self.view_mode = mode;
        cx.notify();
    }

    /// 自动滚动开关。
    pub fn set_auto_scroll(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.auto_scroll == enabled {
            return;
        }
        self.auto_scroll = enabled;
        if enabled {
            self.update_target_scroll(true, cx);
        } else {
            cx.notify();
        }
    }

    /// 用户滚轮滚动（dy 像素；钳 [0, 总高]）。
    pub fn user_wheel(&mut self, dy: f64, cx: &mut Context<Self>) {
        if self.view_mode == LyricsViewMode::SingleLine || self.lines.is_empty() {
            return;
        }
        self.is_user_scrolling = true;
        self.scroll_started = None;
        self.current_scroll_y =
            (self.current_scroll_y + dy).clamp(0.0, self.layout.total_content_height.max(0.0));
        cx.notify();
    }

    /// 用户停止滚动并回正（3 秒超时后由调用方触发）。
    pub fn end_user_scrolling(&mut self, cx: &mut Context<Self>) {
        if !self.is_user_scrolling {
            return;
        }
        self.is_user_scrolling = false;
        self.update_target_scroll(true, cx);
    }

    /// 重算布局（`recalculateLayout`）。
    pub fn recalculate_layout(&mut self) {
        self.layout = lyrics_layout(
            &self.lines,
            self.current_index,
            self.layout_width,
            self.font_size_level,
        );
    }

    /// 计算并启动滚动动画（`updateTargetScroll`）。
    fn update_target_scroll(&mut self, animated: bool, cx: &mut Context<Self>) {
        self.target_scroll_y = lyrics_target_scroll(&self.layout, self.current_index);
        if self.is_user_scrolling {
            return;
        }
        if !animated || self.scroll_duration_ms == 0 {
            self.current_scroll_y = self.target_scroll_y;
            self.scroll_started = None;
            cx.notify();
            return;
        }
        self.scroll_from = self.current_scroll_y;
        self.scroll_started = Some(Instant::now());
        self.ensure_scroll_tick(cx);
    }

    /// 滚动动画一帧（OutCubic）。
    fn scroll_tick(&mut self, cx: &mut Context<Self>) {
        let Some(started) = self.scroll_started else {
            self.running = false;
            return;
        };
        let t = if self.scroll_duration_ms == 0 {
            1.0
        } else {
            started.elapsed().as_secs_f64() / (self.scroll_duration_ms as f64 / 1000.0)
        };
        let eased = lyrics_out_cubic(t);
        self.current_scroll_y = self.scroll_from + (self.target_scroll_y - self.scroll_from) * eased;
        if t >= 1.0 {
            self.current_scroll_y = self.target_scroll_y;
            self.scroll_started = None;
            self.running = false;
        }
        cx.notify();
    }

    fn ensure_scroll_tick(&mut self, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        self.running = true;
        self.epoch = self.epoch.wrapping_add(1);
        let epoch = self.epoch;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(LYRICS_TICK_MS))
                    .await;
                let keep = this.update(cx, |s, cx| {
                    if s.epoch != epoch || !s.running {
                        return false;
                    }
                    s.scroll_tick(cx);
                    s.running && s.epoch == epoch
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }
}

impl Default for LyricsState {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// 元素
// ---------------------------------------------------------------------------

/// 滚动歌词控件（`ExLyricsWidget`）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct LyricsWidget {
    id: ElementId,
    state: Entity<LyricsState>,
    width: f64,
    height: f64,
}

impl LyricsWidget {
    /// 创建歌词控件（缺省 420×260）。
    pub fn new(id: impl Into<ElementId>, state: &Entity<LyricsState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            width: 420.0,
            height: 260.0,
        }
    }

    /// 显式尺寸。
    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.width = width;
        self.height = height;
        self
    }
}

/// 实测文本宽度（text_system）。
fn lyrics_measure(window: &mut Window, text: &str, font_px: f64, family: &str, _bold: bool) -> f64 {
    if text.is_empty() {
        return 0.0;
    }
    let run = TextRun {
        len: text.len(),
        font: gpui_kit::font(family),
        color: Hsla { h: 0.0, s: 0.0, l: 0.0, a: 1.0 },
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(
        SharedString::from(text.to_owned()),
        px(font_px as f32),
        &[run],
        None,
    );
    f64::from(line.width())
}

impl RenderOnce for LyricsWidget {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_theme().color_type().is_dark();
        let family = cx.dtk_font().effective_family().to_string();
        let st = self.state.read(cx);

        let highlight = st
            .highlight_color
            .unwrap_or_else(|| p.q(ColorGroup::Normal, Role::Highlight).to_hsla());
        let base_text = p.q(ColorGroup::Normal, Role::WindowText).to_hsla();
        let (active_pt, normal_pt, _) = lyrics_level_metrics(st.font_size_level);
        let active_font = lyrics_font_px(active_pt);
        let normal_font = lyrics_font_px(normal_pt);
        let lines = st.lines.clone();
        let current_index = st.current_index;
        let position = st.current_position_ms;
        let karaoke = st.karaoke_progress;
        let view_mode = st.view_mode;
        let scroll_y = st.current_scroll_y;
        let status_message = st.status_message.clone();
        let width = self.width;
        let height = self.height;

        if lines.is_empty() {
            let message_font = lyrics_font_px(normal_pt + 1.0);
            return div()
                .id(self.id)
                .relative()
                .w(px(width as f32))
                .h(px(height as f32))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(message_font as f32))
                .text_color(Hsla {
                    a: 0.45,
                    ..base_text
                })
                .child(status_message);
        }

        // ---- 单行沉浸模式 ----
        if view_mode == LyricsViewMode::SingleLine {
            let index = lyrics_single_line_index(lines.len(), current_index);
            let text = lines[index].text.clone();
            let progress = if karaoke {
                lyrics_line_progress(
                    position,
                    lines[index].time_ms,
                    lines.get(index + 1).map(|l| l.time_ms),
                    &text,
                )
            } else {
                1.0
            };
            let text_width = lyrics_measure(window, &text, active_font, &family, true);
            let dimmed = if dark {
                Hsla { h: 0.0, s: 0.0, l: 1.0, a: 85.0 / 255.0 }
            } else {
                Hsla { h: 0.0, s: 0.0, l: 28.0 / 255.0, a: 70.0 / 255.0 }
            };
            let shadow = if dark {
                Hsla { h: 0.0, s: 0.0, l: 0.0, a: 160.0 / 255.0 }
            } else {
                Hsla { h: 0.0, s: 0.0, l: 0.0, a: 18.0 / 255.0 }
            };
            let full = Hsla { a: 1.0, ..highlight };
            return div()
                .id(self.id)
                .relative()
                .w(px(width as f32))
                .h(px(height as f32))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .relative()
                        .text_size(px(active_font as f32))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(
                            div()
                                .absolute()
                                .left(px(1.0))
                                .top(px(1.0))
                                .text_color(shadow)
                                .child(text.clone()),
                        )
                        .child(div().text_color(dimmed).child(text.clone()))
                        .when(progress > 0.001, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .top_0()
                                    .h_full()
                                    .w(px((text_width * progress) as f32))
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .top_0()
                                            .text_color(full)
                                            .child(text.clone()),
                                    ),
                            )
                        }),
                );
        }

        // ---- 多行滚动视图 ----
        let center_y = height / 2.0;
        let active_weight = FontWeight::SEMIBOLD;
        let normal_weight = FontWeight::NORMAL;
        let line_elements = lines.iter().enumerate().filter_map(|(i, line)| {
            let line_height = st.layout.line_heights.get(i).copied().unwrap_or(34.0);
            let offset = st.layout.line_offsets.get(i).copied().unwrap_or(0.0);
            let line_y = lyrics_line_y(center_y, scroll_y, offset);
            if line_y + line_height < -20.0 || line_y > height + 20.0 {
                return None;
            }
            let mid_y = line_y + line_height * 0.5;
            let edge_alpha = lyrics_edge_alpha(mid_y, height);
            let is_active = i as i32 == current_index;
            let rect_left = 16.0;
            let rect_width = (width - 32.0).max(40.0);

            if is_active {
                let progress = if karaoke {
                    lyrics_line_progress(
                        position,
                        line.time_ms,
                        lines.get(i + 1).map(|l| l.time_ms),
                        &line.text,
                    )
                } else {
                    1.0
                };
                let text_width = lyrics_measure(window, &line.text, active_font, &family, true);
                let dimmed = Hsla {
                    a: (0.35 * edge_alpha) as f32,
                    ..highlight
                };
                let bright = Hsla {
                    a: (edge_alpha) as f32,
                    ..highlight
                };
                Some(
                    div()
                        .absolute()
                        .left(px(rect_left as f32))
                        .top(px(line_y as f32))
                        .w(px(rect_width as f32))
                        .h(px(line_height as f32))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(active_font as f32))
                        .font_weight(active_weight)
                        .child(
                            div()
                                .relative()
                                .child(div().text_color(dimmed).child(line.text.clone()))
                                .when(progress > 0.001, |el| {
                                    el.child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .top_0()
                                            .h_full()
                                            .w(px((text_width * progress) as f32))
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .absolute()
                                                    .left_0()
                                                    .top_0()
                                                    .text_color(bright)
                                                    .child(line.text.clone()),
                                            ),
                                    )
                                }),
                        )
                        .into_any_element(),
                )
            } else {
                let distance = (i as i32 - current_index).abs();
                let alpha = lyrics_distance_alpha(distance) * edge_alpha;
                Some(
                    div()
                        .absolute()
                        .left(px(rect_left as f32))
                        .top(px(line_y as f32))
                        .w(px(rect_width as f32))
                        .h(px(line_height as f32))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(normal_font as f32))
                        .font_weight(normal_weight)
                        .text_color(Hsla {
                            a: alpha as f32,
                            ..base_text
                        })
                        .child(line.text.clone())
                        .into_any_element(),
                )
            }
        });

        let id = self.id.clone();
        let a11y_id = a11y::id("lyrics", &id.to_string());
        div()
            .id(id)
            .a11y_role(a11y::Role::Group)
            .a11y_id(a11y_id)
            .a11y_label(a11y::label(a11y::KEY_LYRICS))
            .relative()
            .overflow_hidden()
            .w(px(width as f32))
            .h(px(height as f32))
            .flex_shrink_0()
            .children(line_elements)
    }
}

// ---------------------------------------------------------------------------
// 单测
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, eps: f64) {
        assert!((a - b).abs() <= eps, "{a} ≈ {b} (±{eps})");
    }

    #[test]
    fn parse_lrc_time_formats() {
        let lines = parse_lrc("[00:01.00]A\n[00:05.500]B\n[01:02:3]C\n");
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], LyricLine::new(1000, "A"));
        assert_eq!(lines[1], LyricLine::new(5500, "B"));
        // [mm:ss:xxx]：1 位小数 = ×100。
        assert_eq!(lines[2], LyricLine::new(62_300, "C"));
    }

    #[test]
    fn parse_lrc_offset_and_multi_stamps() {
        let lines = parse_lrc("[offset:+500]\n[00:01.00]X\n");
        assert_eq!(lines[0].time_ms, 1500);
        let lines = parse_lrc("[00:01.00][00:03.00]副歌\n");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].time_ms, 1000);
        assert_eq!(lines[1].time_ms, 3000);
        assert_eq!(lines[0].text, lines[1].text);
    }

    #[test]
    fn parse_lrc_inline_text_and_word_tags() {
        // 戳之间的内联文字拼回整句，只保留首戳。
        let lines = parse_lrc("[00:01.00]你[00:02.00]好\n");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].time_ms, 1000);
        assert_eq!(lines[0].text, "你好");
        // 逐字标签剔除。
        let lines = parse_lrc("[00:01.00]<00:01.50>你<00:02.00>好\n");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "你好");
        // 非时间形状的尖括号保留。
        assert_eq!(strip_word_tags("a<abc>b"), "a<abc>b");
    }

    #[test]
    fn parse_lrc_skips_empty_and_meta_lines() {
        let lines = parse_lrc("[00:01.00]\n[00:02.00]正文\nplain text\n");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "正文");
        assert!(lyrics_is_meta_line("作词: 某人"));
        assert!(lyrics_is_meta_line("作词 某人"));
        assert!(lyrics_is_meta_line("编曲：某人"));
        assert!(!lyrics_is_meta_line("第一句歌词"));
        assert!(parse_lrc("").is_empty());
    }

    #[test]
    fn line_index_binary_search() {
        let lines = vec![
            LyricLine::new(0, "a"),
            LyricLine::new(1000, "b"),
            LyricLine::new(2000, "c"),
        ];
        assert_eq!(lyrics_line_index_at(&lines, -1), -1);
        assert_eq!(lyrics_line_index_at(&lines, 0), 0);
        assert_eq!(lyrics_line_index_at(&lines, 999), 0);
        assert_eq!(lyrics_line_index_at(&lines, 1000), 1);
        assert_eq!(lyrics_line_index_at(&lines, 5000), 2);
        assert_eq!(lyrics_line_index_at(&[], 100), -1);
    }

    #[test]
    fn single_line_index_falls_back_to_zero() {
        assert_eq!(lyrics_single_line_index(3, -1), 0);
        assert_eq!(lyrics_single_line_index(3, 5), 0);
        assert_eq!(lyrics_single_line_index(3, 1), 1);
    }

    #[test]
    fn karaoke_progress_natural_duration() {
        // 下一句很远：natural = max(2000, 10×300) = 3000。
        approx(lyrics_line_progress(1500, 0, Some(100_000), "0123456789"), 0.5, 1e-12);
        // 下一句在自然时长内：end = 下一句。
        approx(lyrics_line_progress(1000, 0, Some(2000), "0123456789"), 0.5, 1e-12);
        // 最后一句：end = max(3000, len×350) = 3500。
        approx(lyrics_line_progress(1750, 0, None, "0123456789"), 0.5, 1e-12);
        assert_eq!(lyrics_line_progress(0, 0, Some(1000), "x"), 0.0);
        assert_eq!(lyrics_line_progress(9999, 0, Some(1000), "x"), 1.0);
    }

    #[test]
    fn edge_and_distance_alphas() {
        approx(lyrics_edge_alpha(21.0, 200.0), 0.5, 1e-12);
        approx(lyrics_edge_alpha(179.0, 200.0), 0.5, 1e-12);
        approx(lyrics_edge_alpha(100.0, 200.0), 1.0, 1e-12);
        assert_eq!(lyrics_distance_alpha(1), 0.58);
        assert_eq!(lyrics_distance_alpha(2), 0.38);
        assert_eq!(lyrics_distance_alpha(7), 0.22);
    }

    #[test]
    fn layout_stacks_lines_and_centers_target() {
        let lines = vec![
            LyricLine::new(0, "a"),
            LyricLine::new(1000, "b"),
            LyricLine::new(2000, "c"),
        ];
        let layout = lyrics_layout(&lines, 1, 400.0, 1);
        assert_eq!(layout.line_heights, vec![34.0, 34.0, 34.0]);
        assert_eq!(layout.line_offsets, vec![0.0, 34.0, 68.0]);
        assert_eq!(layout.total_content_height, 102.0);
        approx(lyrics_target_scroll(&layout, 1), 51.0, 1e-12);
        assert_eq!(lyrics_target_scroll(&layout, -1), 0.0);
        // 长文本折行抬高行高。
        let long = vec![LyricLine::new(0, "长".repeat(200))];
        let layout = lyrics_layout(&long, 0, 400.0, 1);
        assert!(layout.line_heights[0] > 100.0);
    }

    #[test]
    fn level_metrics_and_font_conversion() {
        assert_eq!(lyrics_level_metrics(0), (11.0, 9.0, 28.0));
        assert_eq!(lyrics_level_metrics(1), (13.0, 10.0, 34.0));
        assert_eq!(lyrics_level_metrics(2), (15.0, 12.0, 40.0));
        assert_eq!(lyrics_level_metrics(3), (17.0, 13.0, 48.0));
        assert_eq!(lyrics_level_metrics(9), (13.0, 10.0, 34.0));
        approx(lyrics_font_px(13.0), 17.333333, 1e-5);
    }

    #[test]
    fn out_cubic_eases() {
        approx(lyrics_out_cubic(0.0), 0.0, 1e-12);
        approx(lyrics_out_cubic(0.5), 0.875, 1e-12);
        approx(lyrics_out_cubic(1.0), 1.0, 1e-12);
        approx(lyrics_out_cubic(2.0), 1.0, 1e-12);
    }

    #[test]
    fn state_defaults() {
        let s = LyricsState::new();
        assert_eq!(s.font_size_level, LYRICS_DEFAULT_FONT_LEVEL);
        assert!(s.auto_scroll);
        assert!(s.karaoke_progress);
        assert_eq!(s.view_mode, LyricsViewMode::MultiLine);
        assert_eq!(s.current_index, -1);
        assert_eq!(s.status_message, lyrics_empty_message());
        assert_eq!(s.scroll_duration_ms, LYRICS_DEFAULT_SCROLL_MS);
    }
}
