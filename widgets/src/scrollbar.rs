//! DTK 滚动条族（T17 初版 / T44 逐控件校准）——QScrollBar（DScrollBar typedef）。
//!
//! 真值来源（T44 探针 `tools/probe/t44_scrollbar.cpp` + dde-qt6integration
//! `styleplugins/chameleon/chameleonstyle.cpp` CE_ScrollBarSlider）：
//! - **DScrollBar 只是 QScrollBar**（`/usr/include/dtk6/DWidget/DScrollBar` →
//!   `#include <QScrollBar>`），DStyle 不绘制 CC_ScrollBar，实际观感来自
//!   chameleon 风格插件。旧版本文件头按 dtkdeclarative ScrollBar.qml 固化
//!   （padding2/把手4/hover12 药丸）是错误真值，T44 已按 QScrollBar 重写。
//! - **条带 = 16px**：`CT_ScrollBar` sizeFromContents 把 cross 轴固定为
//!   `ScrollBar_SliderWidth = 16`（PM_ScrollBarExtent=20 只用于 sizeHint 高度/滑块）。
//!   QAbstractScrollArea 的滚动条 widget 宽即 16，overlay 在视口右缘
//!   （PM_ScrollView_ScrollBarOverlap=true → 不占内容宽度）。
//! - **手柄厚度**（16 条带）：normal = 16/2−2 = **6px**（圆角 3），
//!   hover/pressed = 16/2 = **8px**（圆角 4）；右缘留 2px（16 宽条带 → x=8/6..13）。
//!   沿长度两端各内缩 `PM_FocusBorderSpacing = 2`。
//! - **手柄长度**：Qt 整数管线 `pageStep × 槽长 / (range + pageStep)`，
//!   下限 `PM_ScrollBarSliderMin = 36`，上限槽长；`range = max(0, content−viewport)`。
//! - **配色**（chameleon 源码，按 Base→Light/Dark 分支；本机 Base=white/#282828）：
//!   浅 = 黑 α0.5(normal)/0.7(hover)/0.6(pressed)，深 = 白 α0.2/0.5/0.4；
//!   内描边 1px（浅黑/深白 α0.1）、外描边 1px（浅白/深黑 α0.1）；**轨道透明**。
//! - **transient 显隐**：`SH_ScrollBar_Transient=true`。本机
//!   `isSpecialEffectsEnvironment()=true` → 走 `DScrollbarStyleAnimation`：
//!   滚动（valueChanged）时出现，保持 450ms 后 1500ms 线性渐隐
//!   （dstyleanimation.cpp `ScrollBarFadeOutDelay/Duration`）；**静止与单纯悬停
//!   不显示**（实测：hover 静止条带无绘制）。悬停/拖动期间以全不透明绘制。
//! - 横向分支照 6.7.52 源码（贴底 2px、厚度=高/2）；本机 Qt6 插件 6.7.47 的
//!   横向实现误用竖直线程（右半宽贴右），无 golden 对照，按源码修正并记
//!   regression-known-issues。
//!
//! T9/A9 相位过渡（Fluent `CC_ScrollBar` ≈L2254 真值）：hover/离出的相位切换
//! 不是跳变，而是 hover progress（QNumberStyleAnimation **167ms**，currentValue
//! 线性覆写 → 线性 t；styleObject 存 `_q_stylestate` 判沿）驱动的插值——上游
//! thumb 宽 `2.5 + (strip/2 − 2.5)×p`、圆角 `1.25 + (4−1.25)×p`、轨道/描边
//! α×p 全随 p 连续。本 crate 沿 T8 先例把时长照抄落 with_spring 重定向
//! （`.to(target)` 换目标即从当前值续播 = 可中断，比上游「重启动画从端点起」
//! 更贴近 motion 契约）；几何/α 仍按 chameleon 真值（6↔8px、α0.5↔0.7 等），
//! p∈[0,1] 只做 normal↔hover 两态插值，pressed（拖拽）保持离散真值不动
//! （上游按下也无独立过渡）。「延迟淡出」（450ms 保持 + 1500ms 渐隐）为
//! DTK 真值，T44 已落，与相位插值正交（opacity wipe × 厚度/α 插值）。

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    canvas, div, hsla, px, AnimationExt as _, App, ElementId, Entity, Hsla, IntoElement,
    RenderOnce, SpringAnimation, Window,
};

use theme::ActiveDtkTheme;

use crate::a11y::{self, A11yExt as _};
use crate::buttons::child_id;
use crate::dialogs::rounded_rect_into;
use crate::motion::spring_fast;

// ---------------------------------------------------------------------------
// 真值常量
// ---------------------------------------------------------------------------

/// 滚动条条带 cross 轴尺寸（`CT_ScrollBar` = chameleon `ScrollBar_SliderWidth`）。
pub const SCROLLBAR_STRIP_WIDTH: f64 = 16.0;
/// 手柄最短长度（`PM_ScrollBarSliderMin`）。
pub const SCROLLBAR_MIN_HANDLE: f64 = 36.0;
/// 手柄沿长度方向两端内缩（`PM_FocusBorderSpacing`）。
pub const SCROLLBAR_HANDLE_SPACING: f64 = 2.0;
/// 静止时手柄相对条带右（下）缘的内缩。
pub const SCROLLBAR_HANDLE_MARGIN: f64 = 2.0;
/// 渐隐前保持时长（`ScrollBarFadeOutDelay`）。
pub const SCROLLBAR_FADE_PAUSE_MS: u64 = 450;
/// 渐隐时长（`ScrollBarFadeOutDuration`）。
pub const SCROLLBAR_FADE_DURATION_MS: u64 = 1500;
/// 一次滚动显现的总时长（保持 + 渐隐）。
pub const SCROLLBAR_FADE_TOTAL_MS: u64 = SCROLLBAR_FADE_PAUSE_MS + SCROLLBAR_FADE_DURATION_MS;
/// 渐隐刷新步进（DScrollbarStyleAnimation 由 QPropertyAnimation 驱动，约 60fps）。
pub const SCROLLBAR_FADE_TICK_MS: u64 = 16;
/// hover 相位过渡时长（Fluent `CC_ScrollBar` QNumberStyleAnimation 167ms；
/// currentValue 线性覆写 → 线性 t。落地为 spring 物理收敛，motion 契约近似）。
pub const SCROLLBAR_HOVER_TRANSITION_MS: u64 = 167;

/// 滚动条视觉状态（QStyleOptionSlider 的 normal / State_MouseOver / State_Sunken）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ScrollBarPhase {
    /// 未悬停/未按下：手柄 6px、浅黑 α0.5 / 深白 α0.2。
    #[default]
    Normal,
    /// 悬停：手柄 8px、浅黑 α0.7 / 深白 α0.5。
    Hover,
    /// 滚动中（按住滑块）：手柄 8px、浅黑 α0.6 / 深白 α0.4。
    Pressed,
}

/// 手柄填充色（chameleon CE_ScrollBarSlider：浅黑 0.5/0.7/0.6、深白 0.2/0.5/0.4）。
pub fn scrollbar_fill(dark: bool, phase: ScrollBarPhase) -> Hsla {
    let a = match (dark, phase) {
        (false, ScrollBarPhase::Normal) => 0.5,
        (false, ScrollBarPhase::Hover) => 0.7,
        (false, ScrollBarPhase::Pressed) => 0.6,
        (true, ScrollBarPhase::Normal) => 0.2,
        (true, ScrollBarPhase::Hover) => 0.5,
        (true, ScrollBarPhase::Pressed) => 0.4,
    };
    hsla(0.0, 0.0, if dark { 1.0 } else { 0.0 }, a)
}

/// hover 进度 [0,1] 插值的填充色：normal↔hover 的 α 线性插值
/// （上游同型 `setAlphaF(α × progress)` 的两态版；色相/明度不动）。
pub fn scrollbar_fill_progress(dark: bool, progress: f32) -> Hsla {
    let n = scrollbar_fill(dark, ScrollBarPhase::Normal);
    let h = scrollbar_fill(dark, ScrollBarPhase::Hover);
    let p = f32::clamp(progress, 0.0, 1.0);
    hsla(0.0, 0.0, n.l, n.a + (h.a - n.a) * p)
}

/// 内描边色（浅黑/深白 α0.1）。
pub fn scrollbar_inside_border(dark: bool) -> Hsla {
    hsla(0.0, 0.0, if dark { 1.0 } else { 0.0 }, 0.1)
}

/// 外描边色（浅白/深黑 α0.1）。
pub fn scrollbar_outside_border(dark: bool) -> Hsla {
    hsla(0.0, 0.0, if dark { 0.0 } else { 1.0 }, 0.1)
}

/// 手柄厚度：normal = 条带/2 − 2，hover/pressed = 条带/2（chameleon 源码）。
pub fn handle_thickness(strip: f64, phase: ScrollBarPhase) -> f64 {
    let half = (strip / 2.0).floor();
    match phase {
        ScrollBarPhase::Normal => (half - SCROLLBAR_HANDLE_MARGIN).max(1.0),
        _ => half,
    }
}

/// hover 进度 [0,1] 插值的手柄厚度：`normal + (hover − normal) × p`。
///
/// Fluent thumb 宽插值 `2.5 + (strip/2 − 2.5)×p` 的 chameleon 口径换算
/// （端点 6/8，线性 t；圆角恒 = 厚/2 药丸）。
pub fn handle_thickness_progress(strip: f64, progress: f32) -> f64 {
    let normal = handle_thickness(strip, ScrollBarPhase::Normal);
    let hover = handle_thickness(strip, ScrollBarPhase::Hover);
    normal + (hover - normal) * f64::from(progress.clamp(0.0, 1.0))
}

/// 手柄在条带 cross 轴的起点（贴右/贴底，留 2px）。
pub fn handle_cross_offset(strip: f64, thickness: f64) -> f64 {
    strip - SCROLLBAR_HANDLE_MARGIN - thickness
}

/// 手柄长度（Qt 整数管线 + PM_ScrollBarSliderMin 下限；range=0 占满槽）。
pub fn handle_length(content: f64, viewport: f64, trough: f64) -> f64 {
    let trough_i = trough.round().max(0.0) as i64;
    let range_i = (content - viewport).max(0.0).round() as i64;
    let page_i = viewport.round().max(0.0) as i64;
    let len = if range_i <= 0 {
        trough_i
    } else {
        page_i * trough_i / (range_i + page_i)
    };
    let min = (SCROLLBAR_MIN_HANDLE.round() as i64).min(trough_i);
    len.clamp(min, trough_i) as f64
}

/// 手柄起点（Qt `sliderPositionFromValue` 整数管线：`round(ratio × span)`）。
pub fn handle_offset(offset: f64, content: f64, viewport: f64, trough: f64) -> f64 {
    let len = handle_length(content, viewport, trough);
    let span = (trough - len).max(0.0);
    let range = (content - viewport).max(0.0);
    if range <= 0.0 {
        return 0.0;
    }
    (offset.clamp(0.0, range) / range * span).round()
}

/// 由滚动偏移换算把手位置比例 [0,1]。
pub fn pos_ratio(offset: f64, content_h: f64, view_h: f64) -> f64 {
    let max = (content_h - view_h).max(0.0);
    if max <= 0.0 {
        0.0
    } else {
        (offset / max).clamp(0.0, 1.0)
    }
}

/// 视口占比 [0,1]（内容不超过视口时为 1）。
pub fn view_ratio(content_h: f64, view_h: f64) -> f64 {
    if content_h <= 0.0 {
        1.0
    } else {
        (view_h / content_h).clamp(0.0, 1.0)
    }
}

/// 渐隐不透明度（Qt `DScrollbarStyleAnimation::currentValue`：450ms 保持，
/// 之后 1500ms 线性降到 0）。
pub fn fade_opacity(elapsed_ms: u64) -> f32 {
    let elapsed = elapsed_ms as f32;
    if elapsed <= SCROLLBAR_FADE_PAUSE_MS as f32 {
        1.0
    } else {
        let t = (elapsed - SCROLLBAR_FADE_PAUSE_MS as f32) / SCROLLBAR_FADE_DURATION_MS as f32;
        (1.0 - t).clamp(0.0, 1.0)
    }
}

// ---------------------------------------------------------------------------
// DScrollBar
// ---------------------------------------------------------------------------

/// `DScrollBar`：QScrollBar 观感（透明轨道 + 6/8px 药丸手柄 + 内外 1px 描边）。
///
/// 静态陈列时用 [`ScrollBar::phase`] 强制状态；显隐由 [`ScrollBar::opacity`]
/// （transient 渐隐）控制，`ScrollArea` 内部用同一个元素绘制 overlay 条。
#[derive(gpui_kit::IntoElement)]
pub struct ScrollBar {
    id: ElementId,
    /// 内容总量（高或宽）。
    content: f64,
    /// 视口量（=槽长）。
    viewport: f64,
    /// 当前偏移。
    offset: f64,
    /// 横向。
    horizontal: bool,
    /// 强制视觉状态（normal = 6px/α0.5 的静止形态）。
    phase: ScrollBarPhase,
    /// hover 相位进度 [0,1]（Some 时 normal↔hover 厚度/α 插值；pressed 仍离散）。
    progress: Option<f32>,
    /// 整体不透明度（transient 渐隐）。
    opacity: f32,
    /// 条带左上角窗口坐标记录（供父级事件换算局部坐标）。
    origin: Option<Rc<Cell<(f64, f64)>>>,
}

impl ScrollBar {
    pub fn new(id: impl Into<ElementId>, content: f64, viewport: f64, offset: f64) -> Self {
        Self {
            id: id.into(),
            content,
            viewport,
            offset,
            horizontal: false,
            phase: ScrollBarPhase::Normal,
            progress: None,
            opacity: 1.0,
            origin: None,
        }
    }

    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }

    /// 强制视觉状态（normal 为静止形态；是否显示由 `opacity` 决定，
    /// `ScrollArea` 在 transient 隐藏时传 0）。
    pub fn phase(mut self, phase: ScrollBarPhase) -> Self {
        self.phase = phase;
        self
    }

    /// hover 相位进度 [0,1]：Some 时厚度/α 在 normal↔hover 间线性插值
    /// （T9 相位过渡；`ScrollArea` 传 with_spring 现值，可中断续播）。
    /// pressed（拖拽）不受 p 影响，保持离散真值。
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = Some(progress);
        self
    }

    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    /// 记录条带原点（canvas prepaint 写入；事件回调里用它换算局部坐标）。
    pub fn track_origin(mut self, origin: Rc<Cell<(f64, f64)>>) -> Self {
        self.origin = Some(origin);
        self
    }

    /// 有效厚度：progress 有值时插值，否则按离散 phase（pressed 同 hover 厚）。
    fn effective_thickness(&self) -> f64 {
        match self.progress {
            Some(p) => handle_thickness_progress(SCROLLBAR_STRIP_WIDTH, p),
            None => handle_thickness(SCROLLBAR_STRIP_WIDTH, self.phase),
        }
    }

    /// 有效填充色：pressed 保持离散真值；其余 progress 插值优先。
    fn effective_fill(&self, dark: bool) -> Hsla {
        if self.phase == ScrollBarPhase::Pressed {
            scrollbar_fill(dark, ScrollBarPhase::Pressed)
        } else {
            match self.progress {
                Some(p) => scrollbar_fill_progress(dark, p),
                None => scrollbar_fill(dark, self.phase),
            }
        }
    }

    /// 手柄矩形（条带局部坐标）：(x, y, w, h)。
    pub fn handle_rect(&self) -> (f64, f64, f64, f64) {
        let trough = self.viewport;
        let len = handle_length(self.content, self.viewport, trough);
        let start = handle_offset(self.offset, self.content, self.viewport, trough);
        let thickness = self.effective_thickness();
        let cross = handle_cross_offset(SCROLLBAR_STRIP_WIDTH, thickness);
        let along = start + SCROLLBAR_HANDLE_SPACING;
        let along_len = (len - SCROLLBAR_HANDLE_SPACING * 2.0).max(0.0);
        if self.horizontal {
            (along, cross, along_len, thickness)
        } else {
            (cross, along, thickness, along_len)
        }
    }
}

impl RenderOnce for ScrollBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.dtk_is_dark();
        let (bar_w, bar_h) = if self.horizontal {
            (self.viewport, SCROLLBAR_STRIP_WIDTH)
        } else {
            (SCROLLBAR_STRIP_WIDTH, self.viewport)
        };
        let (hx, hy, hw, hh) = self.handle_rect();
        let opacity = self.opacity.clamp(0.0, 1.0);
        let fill = self.effective_fill(dark);
        let inside = scrollbar_inside_border(dark);
        let outside = scrollbar_outside_border(dark);
        let origin = self.origin.clone();
        let radius = ((hw.min(hh) / 2.0).max(0.0)) as f32;
        let a11y_id = a11y::id("scrollbar", &self.id.to_string());
        let a11y_label = if self.horizontal {
            a11y::label(a11y::KEY_SCROLL_HORIZONTAL)
        } else {
            a11y::label(a11y::KEY_SCROLL_VERTICAL)
        };
        let a11y_orientation = if self.horizontal {
            a11y::Orientation::Horizontal
        } else {
            a11y::Orientation::Vertical
        };
        let a11y_max = (self.content - self.viewport).max(0.0);

        let wipe = move |c: Hsla| {
            let mut c = c;
            c.a *= opacity;
            c
        };

        div()
            .id(self.id.clone())
            .a11y_role(a11y::Role::ScrollBar)
            .a11y_id(a11y_id)
            .a11y_label(a11y_label)
            .aria_orientation(a11y_orientation)
            .aria_numeric_value(self.offset)
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(a11y_max)
            .w(px(bar_w as f32))
            .h(px(bar_h as f32))
            .relative()
            .child(
                canvas(
                    move |bounds, _window, _cx| {
                        if let Some(o) = origin {
                            o.set((
                                f64::from(bounds.origin.x),
                                f64::from(bounds.origin.y),
                            ));
                        }
                    },
                    move |bounds, _, window, _cx| {
                        if opacity <= 0.0 {
                            return;
                        }
                        let ox = f64::from(bounds.origin.x);
                        let oy = f64::from(bounds.origin.y);
                        let x = ox + hx;
                        let y = oy + hy;
                        let x0 = px(x as f32);
                        let y0 = px(y as f32);
                        let w0 = px(hw as f32);
                        let h0 = px(hh as f32);
                        // Qt 的 1px 笔以边界为中心 → 相邻两列各 50% 覆盖；gpui 的
                        // PathBuilder 描边在整数边界上落满单列，因此用「两条半浓度
                        // 描边」复现两列 50%：外描边外扩 1/2px，内描边内缩 0/1px
                        // （探针实测：内边两列 α0.05、外边两列 α0.05）。
                        let half_ring = |window: &mut Window, color: Hsla, dx: f32, dy: f32,
                                         dw: f32, dh: f32| {
                            let mut color = color;
                            color.a *= 0.5; // 单条描边承担 1px 笔的一半覆盖
                            let mut b = gpui_kit::PathBuilder::stroke(px(1.));
                            rounded_rect_into(
                                &mut b,
                                x0 + px(dx),
                                y0 + px(dy),
                                w0 + px(dw),
                                h0 + px(dh),
                                px(radius),
                            );
                            if let Ok(path) = b.build() {
                                window.paint_path(path, wipe(color));
                            }
                        };
                        // 1) 外描边（浅白/深黑 α0.1 → 两条 α0.05）。
                        half_ring(window, outside, -2., -2., 4., 4.);
                        half_ring(window, outside, -1., -1., 2., 2.);
                        // 2) 填充（药丸：圆角 = 厚度/2）。
                        let mut b = gpui_kit::PathBuilder::fill();
                        rounded_rect_into(&mut b, x0, y0, w0, h0, px(radius));
                        if let Ok(path) = b.build() {
                            window.paint_path(path, wipe(fill));
                        }
                        // 3) 内描边（浅黑/深白 α0.1 → 两条 α0.05：边界与内缩 1px）。
                        half_ring(window, inside, 0., 0., 0., 0.);
                        half_ring(window, inside, 1., 1., -2., -2.);
                    },
                )
                .absolute()
                .inset_0(),
            )
    }
}

// ---------------------------------------------------------------------------
// DScrollArea
// ---------------------------------------------------------------------------

/// 拖动状态（QScrollBar 滑块拖拽：值随像素位移 1:1 变化）。
#[derive(Clone, Copy, Debug)]
pub struct ScrollDrag {
    pub start_mouse: f64,
    pub start_offset: f64,
}

/// 滚动区状态（调用方持有；滚轮/悬停/拖拽事件写入，渲染期读取）。
#[derive(Clone, Debug, Default)]
pub struct ScrollAreaState {
    /// 滚动偏移 [0, content_h - view_h]。
    pub offset: f64,
    /// 指针是否在滚动条条带上。
    pub bar_hover: bool,
    /// 滑块拖拽中。
    pub drag: Option<ScrollDrag>,
    /// 渐隐代次（每次显现重启动画）。
    pub reveal_epoch: u64,
    /// 显现已过毫秒（450ms 保持 + 1500ms 渐隐）。
    pub reveal_elapsed_ms: u64,
    /// 是否处于显现窗口（动画 running；停止即隐藏，与 QScrollBar 一致）。
    pub revealed: bool,
}

/// 显现滚动条：valueChanged → `DScrollbarStyleAnimation::restart()`（1→0）。
pub fn reveal_scrollbar(state: &Entity<ScrollAreaState>, cx: &mut App) {
    let epoch = state.update(cx, |s, cx| {
        s.revealed = true;
        s.reveal_elapsed_ms = 0;
        s.reveal_epoch = s.reveal_epoch.wrapping_add(1);
        cx.notify();
        s.reveal_epoch
    });
    let state = state.clone();
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(SCROLLBAR_FADE_TICK_MS))
                .await;
            let keep = state.update(cx, |s, cx| {
                if !s.revealed || s.reveal_epoch != epoch {
                    return false;
                }
                s.reveal_elapsed_ms = s.reveal_elapsed_ms.saturating_add(SCROLLBAR_FADE_TICK_MS);
                if s.reveal_elapsed_ms >= SCROLLBAR_FADE_TOTAL_MS {
                    s.revealed = false;
                }
                cx.notify();
                s.revealed
            });
            if !keep {
                break;
            }
        }
    })
    .detach();
}

/// `DScrollArea`：视口 + 右缘 overlay `DScrollBar`（16px，不占内容宽度）。
///
/// 滚动（滚轮/条带点击/拖拽滑块）使手柄显现并 450ms+1500ms 渐隐；
/// 静止与单纯悬停不显示（QScrollBar `SH_ScrollBar_Transient` 真值）。
#[derive(gpui_kit::IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    children: Vec<gpui_kit::AnyElement>,
    state: Entity<ScrollAreaState>,
    width: f64,
    view_height: f64,
    content_height: f64,
}

impl ScrollArea {
    pub fn new(
        id: impl Into<ElementId>,
        state: &Entity<ScrollAreaState>,
        view_height: f64,
        content_height: f64,
    ) -> Self {
        Self {
            id: id.into(),
            children: Vec::new(),
            state: state.clone(),
            width: 280.0,
            view_height,
            content_height,
        }
    }

    pub fn width(mut self, w: f64) -> Self {
        self.width = w;
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }

    /// 批量子项。
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.children
            .extend(children.into_iter().map(|c| c.into_any_element()));
        self
    }
}

impl RenderOnce for ScrollArea {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let st = self.state.read(cx).clone();
        let offset = st.offset.clamp(0.0, (self.content_height - self.view_height).max(0.0));
        let max_offset = (self.content_height - self.view_height).max(0.0);
        let viewport_h = self.view_height;
        let content_h = self.content_height;
        let trough = self.view_height;

        // 滚轮：offset 变化 + 显现滚动条（QScrollBar valueChanged → restart）。
        let wheel = {
            let state = self.state.clone();
            move |event: &gpui_kit::ScrollEvent, _window: &mut Window, cx: &mut App| {
                let dy = match event.delta {
                    gpui_kit::ScrollDelta::Pixels(pt) => f64::from(pt.y),
                    gpui_kit::ScrollDelta::Lines(lines) => f64::from(lines.y) * 40.0,
                };
                let changed = state.update(cx, |s, cx| {
                    let next = (s.offset - dy).clamp(0.0, max_offset);
                    if next != s.offset {
                        s.offset = next;
                        cx.notify();
                        true
                    } else {
                        false
                    }
                });
                if changed {
                    reveal_scrollbar(&state, cx);
                }
            }
        };

        let viewport = div()
            .id(child_id(&id, "viewport"))
            .relative()
            .w_full()
            .h_full()
            .overflow_hidden()
            .on_scroll(wheel)
            .child(
                div()
                    .mt(px(-(offset as f32)))
                    .flex()
                    .flex_col()
                    .children(self.children),
            );

        // ---- overlay 滚动条条带（16px，右缘）
        let origin: Rc<Cell<(f64, f64)>> = Rc::new(Cell::new((0.0, 0.0)));
        let phase = if st.drag.is_some() {
            ScrollBarPhase::Pressed
        } else if st.bar_hover {
            ScrollBarPhase::Hover
        } else {
            ScrollBarPhase::Normal
        };
        // 显现窗口之外不绘制（Qt：动画停止即隐藏，单纯悬停亦不显示）。
        let visible = st.revealed || st.drag.is_some();
        let opacity = if !visible {
            0.0
        } else if st.drag.is_some() || st.bar_hover {
            1.0
        } else {
            fade_opacity(st.reveal_elapsed_ms)
        };
        // hover 相位过渡目标（Fluent CC_ScrollBar：progress 0↔1；拖拽按住=满进度，
        // 松开仍悬停则落回 hover 稳态——thickness 同 8px，α 由 pressed 真值接管）。
        let hover_target = if st.bar_hover || st.drag.is_some() { 1.0 } else { 0.0 };

        let state_hover = self.state.clone();
        let on_hover = move |hovered: &bool, _window: &mut Window, cx: &mut App| {
            let now = *hovered;
            let (changed, revealed) = state_hover.update(cx, |s, cx| {
                let changed = s.bar_hover != now;
                s.bar_hover = now;
                if changed {
                    cx.notify();
                }
                (changed, s.revealed)
            });
            // 悬停离开且动画仍在跑：重启渐隐（Qt `_d_dtk_scrollbar_hide_ani`）。
            if changed && !now && revealed {
                reveal_scrollbar(&state_hover, cx);
            }
        };

        let wheel_bar = {
            let state = self.state.clone();
            move |event: &gpui_kit::ScrollEvent, _window: &mut Window, cx: &mut App| {
                let dy = match event.delta {
                    gpui_kit::ScrollDelta::Pixels(pt) => f64::from(pt.y),
                    gpui_kit::ScrollDelta::Lines(lines) => f64::from(lines.y) * 40.0,
                };
                let changed = state.update(cx, |s, cx| {
                    let next = (s.offset - dy).clamp(0.0, max_offset);
                    if next != s.offset {
                        s.offset = next;
                        cx.notify();
                        true
                    } else {
                        false
                    }
                });
                if changed {
                    reveal_scrollbar(&state, cx);
                }
            }
        };

        // 条带点击/拖拽（Qt：命中滑块 → 拖拽；空白 → 翻页）。
        let on_down = {
            let state = self.state.clone();
            let origin = origin.clone();
            move |event: &gpui_kit::MouseDownEvent, _window: &mut Window, cx: &mut App| {
                let y = f64::from(event.position.y) - origin.get().1;
                let len = handle_length(content_h, viewport_h, trough);
                let start = handle_offset(offset, content_h, viewport_h, trough);
                let changed = state.update(cx, |s, cx| {
                    s.revealed = true;
                    if y >= start && y <= start + len {
                        s.drag = Some(ScrollDrag {
                            start_mouse: y,
                            start_offset: s.offset,
                        });
                    } else {
                        let step = if y < start { -viewport_h } else { viewport_h };
                        s.offset = (s.offset + step).clamp(0.0, max_offset);
                        cx.notify();
                    }
                    true
                });
                let _ = changed;
                reveal_scrollbar(&state, cx);
            }
        };
        let on_move = {
            let state = self.state.clone();
            let origin = origin.clone();
            move |event: &gpui_kit::MouseMoveEvent, _window: &mut Window, cx: &mut App| {
                let y = f64::from(event.position.y) - origin.get().1;
                let moved = state.update(cx, |s, cx| {
                    let Some(drag) = s.drag else { return false };
                    let next = (drag.start_offset + (y - drag.start_mouse)).clamp(0.0, max_offset);
                    if next != s.offset {
                        s.offset = next;
                        cx.notify();
                        true
                    } else {
                        false
                    }
                });
                if moved {
                    reveal_scrollbar(&state, cx);
                }
            }
        };
        let on_up = {
            let state = self.state.clone();
            move |_: &gpui_kit::MouseUpEvent, _window: &mut Window, cx: &mut App| {
                let was_dragging = state.update(cx, |s, cx| {
                    let was = s.drag.is_some();
                    s.drag = None;
                    if was {
                        cx.notify();
                    }
                    was
                });
                if was_dragging {
                    // 释放后从全不透明重新渐隐（Qt valueChanged 已 restart）。
                    reveal_scrollbar(&state, cx);
                }
            }
        };
        let on_up_out = {
            let state = self.state.clone();
            move |_: &gpui_kit::MouseUpEvent, _window: &mut Window, cx: &mut App| {
                let was_dragging = state.update(cx, |s, cx| {
                    let was = s.drag.is_some();
                    s.drag = None;
                    if was {
                        cx.notify();
                    }
                    was
                });
                if was_dragging {
                    reveal_scrollbar(&state, cx);
                }
            }
        };

        // 相位过渡：hover progress 弹簧（Fluent QNumberStyleAnimation 167ms 线性
        // 的存值续播等价，T8 先例；.from(target) 首挂即终态，页面载入零伪影）。
        // 闭包每帧按现值 p 重建 ScrollBar（厚度/α 插值），悬停中途反向可中断。
        let spring_id = id.clone();
        let spring_origin = origin.clone();
        let bar = div()
            .id(child_id(&id, "bar"))
            .absolute()
            .right(px(0.))
            .top(px(0.))
            .w(px(SCROLLBAR_STRIP_WIDTH as f32))
            .h_full()
            .on_hover(on_hover)
            .on_scroll(wheel_bar)
            .on_mouse_down(gpui_kit::MouseButton::Left, on_down)
            .on_mouse_move(on_move)
            .on_mouse_up(gpui_kit::MouseButton::Left, on_up)
            .on_mouse_up_out(gpui_kit::MouseButton::Left, on_up_out)
            .with_spring(
                child_id(&spring_id, "hover-spring"),
                SpringAnimation::new(spring_fast())
                    .to(hover_target)
                    .from(hover_target),
                move |el, p: f32| {
                    el.child(
                        ScrollBar::new(child_id(&spring_id, "vbar"), content_h, viewport_h, offset)
                            .phase(phase)
                            .progress(p)
                            .opacity(opacity)
                            .track_origin(spring_origin.clone()),
                    )
                },
            );

        div()
            .id(id)
            .relative()
            .w(px(self.width as f32))
            .h(px(self.view_height as f32))
            .child(viewport)
            .child(bar)
    }
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrollbar_metrics_match_chameleon() {
        // 条带 = CT_ScrollBar（16）；手柄 6/8；内缩 2；最小长度 36。
        assert_eq!(SCROLLBAR_STRIP_WIDTH, 16.0);
        assert_eq!(SCROLLBAR_MIN_HANDLE, 36.0);
        assert_eq!(SCROLLBAR_HANDLE_SPACING, 2.0);
        assert_eq!(handle_thickness(16.0, ScrollBarPhase::Normal), 6.0);
        assert_eq!(handle_thickness(16.0, ScrollBarPhase::Hover), 8.0);
        assert_eq!(handle_thickness(16.0, ScrollBarPhase::Pressed), 8.0);
        assert_eq!(handle_cross_offset(16.0, 6.0), 8.0);
        assert_eq!(handle_cross_offset(16.0, 8.0), 6.0);
    }

    #[test]
    fn scrollbar_palette_matches_chameleon() {
        // 浅：黑 0.5/0.7/0.6；深：白 0.2/0.5/0.4。
        let n_l = scrollbar_fill(false, ScrollBarPhase::Normal);
        let h_l = scrollbar_fill(false, ScrollBarPhase::Hover);
        let p_l = scrollbar_fill(false, ScrollBarPhase::Pressed);
        assert_eq!((n_l.l, n_l.a), (0.0, 0.5));
        assert_eq!((h_l.l, h_l.a), (0.0, 0.7));
        assert_eq!((p_l.l, p_l.a), (0.0, 0.6));
        let n_d = scrollbar_fill(true, ScrollBarPhase::Normal);
        let h_d = scrollbar_fill(true, ScrollBarPhase::Hover);
        let p_d = scrollbar_fill(true, ScrollBarPhase::Pressed);
        assert_eq!((n_d.l, n_d.a), (1.0, 0.2));
        assert_eq!((h_d.l, h_d.a), (1.0, 0.5));
        assert_eq!((p_d.l, p_d.a), (1.0, 0.4));
        // 内描边 浅黑/深白 α0.1；外描边 浅白/深黑 α0.1。
        assert_eq!((scrollbar_inside_border(false).l, scrollbar_inside_border(false).a), (0.0, 0.1));
        assert_eq!((scrollbar_inside_border(true).l, scrollbar_inside_border(true).a), (1.0, 0.1));
        assert_eq!((scrollbar_outside_border(false).l, scrollbar_outside_border(false).a), (1.0, 0.1));
        assert_eq!((scrollbar_outside_border(true).l, scrollbar_outside_border(true).a), (0.0, 0.1));
    }

    #[test]
    fn handle_geometry_matches_qt_integer_pipeline() {
        // 探针真值（trough 220）：50% → 110、20% → 44、100% → 220。
        assert_eq!(handle_length(440.0, 220.0, 220.0), 110.0);
        assert_eq!(handle_length(1100.0, 220.0, 220.0), 44.0);
        // 滑块最小长度 36：content 过大时夹到 36。
        assert_eq!(handle_length(2000.0, 220.0, 220.0), 36.0);
        assert_eq!(handle_length(220.0, 220.0, 220.0), 220.0);
        // 探针 live：page=320/range=580/trough=320 → 113。
        assert_eq!(handle_length(900.0, 320.0, 320.0), 113.0);
        // 起点：0 / 中间 / 末端（span = trough - len）。
        assert_eq!(handle_offset(0.0, 440.0, 220.0, 220.0), 0.0);
        assert_eq!(handle_offset(110.0, 440.0, 220.0, 220.0), 55.0);
        assert_eq!(handle_offset(220.0, 440.0, 220.0, 220.0), 110.0);
        // 内容不足视口：占满、起点 0。
        assert_eq!(handle_length(100.0, 220.0, 220.0), 220.0);
        assert_eq!(handle_offset(50.0, 100.0, 220.0, 220.0), 0.0);
    }

    #[test]
    fn handle_rect_uses_strip_geometry() {
        let bar = ScrollBar::new("t44", 440.0, 220.0, 0.0).phase(ScrollBarPhase::Hover);
        // 竖直：x = 16-2-8 = 6，y = 0+2，w=8，h=110-4=106。
        assert_eq!(bar.handle_rect(), (6.0, 2.0, 8.0, 106.0));
        let normal = ScrollBar::new("t44n", 440.0, 220.0, 0.0);
        // 竖竖直 normal：x=8，w=6。
        assert_eq!(normal.handle_rect(), (8.0, 2.0, 6.0, 106.0));
    }

    #[test]
    fn fade_matches_dscrollbar_style_animation() {
        assert_eq!(fade_opacity(0), 1.0);
        assert_eq!(fade_opacity(SCROLLBAR_FADE_PAUSE_MS), 1.0);
        assert_eq!(fade_opacity(SCROLLBAR_FADE_PAUSE_MS + SCROLLBAR_FADE_DURATION_MS / 2), 0.5);
        assert_eq!(fade_opacity(SCROLLBAR_FADE_TOTAL_MS), 0.0);
        assert_eq!(fade_opacity(SCROLLBAR_FADE_TOTAL_MS + 500), 0.0);
    }

    #[test]
    fn pos_and_view_ratio_truth() {
        assert_eq!(pos_ratio(120.0, 300.0, 180.0), 1.0);
        assert_eq!(pos_ratio(60.0, 300.0, 180.0), 0.5);
        assert_eq!(pos_ratio(50.0, 100.0, 180.0), 0.0);
        assert_eq!(view_ratio(100.0, 180.0), 1.0);
        assert_eq!(view_ratio(300.0, 180.0), 0.6);
    }

    #[test]
    fn hover_progress_interpolates_thickness_and_fill() {
        // Fluent CC_ScrollBar QNumberStyleAnimation 167ms（线性 t）：端点 =
        // chameleon 两态真值，中点线性内插，越界钳制（反向续播瞬时越界）。
        assert_eq!(SCROLLBAR_HOVER_TRANSITION_MS, 167);
        assert_eq!(handle_thickness_progress(16.0, 0.0), 6.0);
        assert_eq!(handle_thickness_progress(16.0, 0.5), 7.0);
        assert_eq!(handle_thickness_progress(16.0, 1.0), 8.0);
        assert_eq!(handle_thickness_progress(16.0, -0.5), 6.0);
        assert_eq!(handle_thickness_progress(16.0, 1.5), 8.0);
        // α 插值：浅 0.5→0.7、深 0.2→0.5（f32 比较用容差）。
        let mid_l = scrollbar_fill_progress(false, 0.5);
        assert_eq!(mid_l.l, 0.0);
        assert!((mid_l.a - 0.6).abs() < 1e-6);
        let mid_d = scrollbar_fill_progress(true, 0.5);
        assert_eq!(mid_d.l, 1.0);
        assert!((mid_d.a - 0.35).abs() < 1e-6);
        let full_d = scrollbar_fill_progress(true, 1.0);
        assert!((full_d.a - 0.5).abs() < 1e-6);
        assert_eq!(scrollbar_fill_progress(false, -1.0).a, scrollbar_fill(false, ScrollBarPhase::Normal).a);
    }

    #[test]
    fn scrollbar_progress_overrides_phase_geometry() {
        // progress 插值驱动 handle_rect：厚 7 → cross = 16-2-7 = 7。
        let mid = ScrollBar::new("t9", 440.0, 220.0, 0.0).progress(0.5);
        assert_eq!(mid.handle_rect(), (7.0, 2.0, 7.0, 106.0));
        // 拖拽（pressed）优先于插值填充：厚度仍 8（progress 满），α 走 pressed 真值。
        let pressed = ScrollBar::new("t9p", 440.0, 220.0, 0.0)
            .phase(ScrollBarPhase::Pressed)
            .progress(1.0);
        assert_eq!(pressed.handle_rect(), (6.0, 2.0, 8.0, 106.0));
        assert_eq!(
            pressed.effective_fill(false).a,
            scrollbar_fill(false, ScrollBarPhase::Pressed).a
        );
    }
}
