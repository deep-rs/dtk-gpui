//! Fluent ExCarousel（T27/B10，语义直译）——水平轮播图（任意页面/图片），
//! 自动播放、循环、指示点（Pips）与两侧圆形切换按钮（OnHover 淡入）。
//!
//! 真值来源：参照克隆 `ExWidgets/controls/excarousel.{h,cpp}`（master @
//! 616cb092，2026-12-09；普通 QWidget 组装 + QVariantAnimation/QTimer，
//! fluentui3style.cpp 零 Carousel 覆写，**源码即真值，无探针**）。
//!
//! 规格（excarousel.cpp 直译）：
//! - **几何**：视口铺满控件；prev 按钮 x=12、next 按钮 x=右缘−12−36+1
//!   （**+1 quirk**：右侧留 11px）、垂直居中；指示点带高 20、贴底
//!   （bottom−10−20+1 → 净底距 9px）、水平居中，槽宽 16；圆钮 36×36。
//! - **切页动画**：QVariantAnimation 0→1 `OutCubic`，缺省 550ms；离场页
//!   自 0 滑向 −dir×W、进场页自 dir×W 滑向 0（同向等速双页平移）；
//!   `dur <= 0` / 尺寸 0 → 直接切换。
//! - **在途语义（与 StackWidget 不同源）**：在途中再翻页 = 记
//!   `pending`（**方向为原始请求值，可为 0**，完成时才解析），完成后以
//!   `min(animationDuration, 180)` 缩短时长补播（快速连打跟手）。
//!   方向解析：requested==0 → `index >= current ? 1 : −1`；wrap 特判
//!   （末→0 = 前进、0→末 = 后退）。
//! - **next/previous**：`count < 2` 早退；wrap 时下标回绕、否则钳端点
//!   （端点再翻同向 → 下标不变 → 早退）。
//! - **自动播放**：QTimer(interval) repeat → next；`timerShouldRun =
//!   autoPlay && count>1 && visible && !(pauseOnHover && hovered) &&
//!   !animating`；hover 进入/离开、各 setter、动画完成、页数变化都
//!   restartTimer（**满间隔重置，非冻结剩余**——与 InfoBarHost 悬停
//!   暂停不同源）。hideEvent 停表、showEvent 重启（gpui 无可见性回调，
//!   渲染期 ensure_tick 兜底，在案）。
//! - **指示点**：选中 = accent（Qt resolveAccentColor → Highlight，DTK
//!   管线 = #1F6EE7/#024CCA）；悬停 = 亮 黑 α180/暗 白 α220；常态 =
//!   亮 黑 α95/暗 白 α120；直径 6/7/8（常态/悬停/选中）；每点下方
//!   (+0.5px) 先画黑 α40 投影圆保证任意图上轮廓清晰；点击槽
//!   （16px 全槽命中）→ setCurrentIndex；悬停槽放大直径。
//! - **圆钮绘制**：Button 底 α190（hover 230 / press 245）+ Mid 1px 描边
//!   + ButtonText 16px chevron 字形（Segoe 图标字体，本 crate 以折线
//!   canvas 近似——ExFontIcon 不移植口径）；`wrap || 端点` 之外的按钮
//!   disabled。
//! - **OnHover 触发**：`navigationButtonTrigger == OnHover` 时按钮层
//!   opacity 随 hovered 0↔1（QPropertyAnimation 160ms，起点 = 当前
//!   opacity → with_spring 重定向，T9 口径）；AlwaysVisible 恒 1。
//! - **键盘/滚轮**：Left = previous、Right = next（StrongFocus）；
//!   滚轮 dy>0 previous / dy<0 next（y 为 0 回退 x）。
//! - **slideClicked**：当前页上的鼠标释放 → slideClicked(index)。
//! - **图片页助手**（CarouselImageSlide 语义）：底部渐变暗遮罩 + 白字
//!   （无副标题遮罩高 56 / 有 76；渐变 α 0/110/175 @ 0/0.4/1.0；标题
//!   16px 粗体 [底距 12·高 28 单标题 / 底距 32·高 24 双行]、副标题
//!   12px (240,240,240,220) 底距 12·高 20；左右内距 20）。
//!
//! 与 Qt 的差异（在案）：
//! - **快照滑动不复刻**（T19/T20 口径）：Qt 用 `grab()` 冻结 QPixmap
//!   两层平移，gpui 侧动画期渲染两层真实页面元素（逐帧重渲染）；resize
//!   途中 Qt 直接 finish 快照动画，本实现双层随布局重排，无需中断。
//! - 页面为每帧新建 `AnyElement`：`insertSlide/removeSlide` 的下标补偿
//!   语义不可建模——页数以渲染期回写（`sync_count`），页数变化取消在途
//!   动画/队列并钳位（Qt 页数变化后完成动画会落到旧下标，属快照语义
//!   quirk，不复刻）；首挂时 current = 0（insertSlide 语义）。
//! - 可见性（`q->isVisible()`）不建模：gpui 侧模型不知可见性，卸载期
//!   定时仅更新状态不渲染。
//! - 按钮按下时圆面内缩 1px 的按压形变不复刻（仅 α 加深）；disabled
//!   视觉 = 字形 α×0.45（T25 withDisabledAlpha 口径近似 Disabled 组）。
//! - 触发模式切换时 Qt 直接 setOpacity（无动画），本实现经 spring
//!   重定向有 160ms 过渡（更贴 motion 契约，在案）。
//! - 标题 TextSingleLine 的无省略裁剪 → `.truncate()`（带 "…"，更优雅）。

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, Context, ElementId, Entity, FocusHandle, Hsla,
    IntoElement, KeyDownEvent, PathBuilder, RenderOnce, ScrollEvent, SharedString, SpringAnimation,
    Window, canvas, div, linear_color_stop, linear_gradient, point, px, relative,
};
use theme::palette::{ColorGroup, Role};
use theme::{ActiveDtkTheme, DtkColor};

use crate::a11y::{self, A11yExt as _};
use crate::buttons::child_id;
use crate::motion::{ease_out_cubic, effective_ms, spring_fast};

// ---------------------------------------------------------------------------
// 规格常量（excarousel.cpp 匿名 namespace）
// ---------------------------------------------------------------------------

/// 缺省尺寸提示（`sizeHint`）。
pub const CAROUSEL_DEFAULT_WIDTH: f64 = 560.0;
pub const CAROUSEL_DEFAULT_HEIGHT: f64 = 260.0;
/// 最小尺寸提示（`minimumSizeHint`）。
pub const CAROUSEL_MIN_WIDTH: f64 = 160.0;
pub const CAROUSEL_MIN_HEIGHT: f64 = 96.0;
/// 圆形切换按钮边长。
pub const CAROUSEL_BUTTON_SIZE: f64 = 36.0;
/// 按钮水平边距（prev 左距；next 右距为 `margin−1`，见 +1 quirk）。
pub const CAROUSEL_BUTTON_MARGIN: f64 = 12.0;
/// 指示点带高 / 贴底距离 / 槽宽。
pub const CAROUSEL_PIPS_HEIGHT: f64 = 20.0;
pub const CAROUSEL_PIPS_BOTTOM: f64 = 10.0;
pub const CAROUSEL_PIP_SLOT_WIDTH: f64 = 16.0;
/// 指示点直径：常态 / 悬停 / 选中。
pub const CAROUSEL_PIP_NORMAL_DIAMETER: f64 = 6.0;
pub const CAROUSEL_PIP_HOVER_DIAMETER: f64 = 7.0;
pub const CAROUSEL_PIP_SELECTED_DIAMETER: f64 = 8.0;
/// 投影偏移与透明度（每点下方 +0.5px 黑 α40）。
pub const CAROUSEL_PIP_SHADOW_OFFSET: f64 = 0.5;
pub const CAROUSEL_PIP_SHADOW_ALPHA: f64 = 40.0 / 255.0;
/// 缺省自动播放间隔 / 切页时长 / 圆角。
pub const CAROUSEL_DEFAULT_INTERVAL_MS: u64 = 4000;
pub const CAROUSEL_DEFAULT_DURATION_MS: u64 = 550;
pub const CAROUSEL_DEFAULT_BORDER_RADIUS: f64 = 8.0;
/// `setInterval` 下限（`qMax(200, msec)`）。
pub const CAROUSEL_MIN_INTERVAL_MS: u64 = 200;
/// 快速连打补播时长（`qMin(animationDuration, 180)`）。
pub const CAROUSEL_PENDING_DURATION_MS: u64 = 180;
/// OnHover 按钮淡入淡出时长（QPropertyAnimation 160ms）。
pub const CAROUSEL_BUTTON_FADE_MS: u64 = 160;
/// 圆钮底透明度：常态 / 悬停 / 按下。
pub const CAROUSEL_BUTTON_ALPHA: f32 = 190.0 / 255.0;
pub const CAROUSEL_BUTTON_HOVER_ALPHA: f32 = 230.0 / 255.0;
pub const CAROUSEL_BUTTON_PRESS_ALPHA: f32 = 245.0 / 255.0;
/// 自动播放轮询周期（QTimer CoarseTimer 的 gpui 轮询近似）。
pub const CAROUSEL_TICK_MS: u64 = 100;
/// 图片页遮罩高：单标题 / 标题+副标题。
pub const CAROUSEL_BANNER_HEIGHT: f64 = 56.0;
pub const CAROUSEL_BANNER_HEIGHT_WITH_SUBTITLE: f64 = 76.0;

// ---------------------------------------------------------------------------
// 纯函数（决策表 / 轨道 / 几何 / 色表）
// ---------------------------------------------------------------------------

/// `wrapIndex`：负数回绕（`m < 0 → m + count`）、空表归 0。
pub fn carousel_wrap_index(index: i64, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    let count = count as i64;
    let m = index % count;
    if m < 0 {
        (m + count) as usize
    } else {
        m as usize
    }
}

/// `nextIndex`：空表 None；wrap 回绕、否则钳端点。
pub fn carousel_next_index(from: usize, direction: i32, wrap: bool, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let candidate = from as i64 + direction as i64;
    Some(if wrap {
        carousel_wrap_index(candidate, count)
    } else {
        candidate.clamp(0, count as i64 - 1) as usize
    })
}

/// 方向解析（goTo 的 `direction == 0` 分支 + wrap 特判直译）。
///
/// `requested` 为原始请求方向（可为 0）；wrap 下「末→0」恒前进、
/// 「0→末」恒后退（跨端翻页走短边）。
pub fn carousel_resolve_direction(
    current: usize,
    index: usize,
    requested: i32,
    wrap: bool,
    count: usize,
) -> i32 {
    let mut dir = if requested == 0 {
        if index >= current { 1 } else { -1 }
    } else {
        requested.signum()
    };
    if wrap && count > 0 {
        let last = count - 1;
        if current == last && index == 0 {
            dir = 1;
        } else if current == 0 && index == last {
            dir = -1;
        }
    }
    dir
}

/// goTo 的决策结果（分支直译）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarouselGoAction {
    /// 空表——忽略。
    Ignore,
    /// 同页且无在途动画——早退（无信号）。
    Noop,
    /// 在途：记 pending（**方向为调用方显式值**，完成时才结合新 current
    /// 解析——wrap 特判下 previous 的 −1 不能从下标比较推导）。
    Queue { index: usize, direction: i32 },
    /// 启动滑动（`direction` 已解析、`index` 已钳位/回绕）。
    Slide { index: usize, direction: i32 },
}

/// goTo 决策表：`requested` 可为任意整数（wrap 回绕 / 否则钳位）；
/// `direction_hint` 为调用方显式方向（next/previous = ±1，
/// setCurrentIndex 传 0 → 由下标比较解析）。
pub fn carousel_go_action(
    requested: i64,
    direction_hint: i32,
    current: usize,
    animating: bool,
    wrap: bool,
    count: usize,
) -> CarouselGoAction {
    if count == 0 {
        return CarouselGoAction::Ignore;
    }
    let index = if wrap {
        carousel_wrap_index(requested, count)
    } else {
        requested.clamp(0, count as i64 - 1) as usize
    };
    if index == current && !animating {
        return CarouselGoAction::Noop;
    }
    if animating {
        return CarouselGoAction::Queue {
            index,
            direction: direction_hint,
        };
    }
    CarouselGoAction::Slide {
        index,
        direction: carousel_resolve_direction(current, index, direction_hint, wrap, count),
    }
}

/// 快速连打补播时长：`qMin(animationDuration, 180)`。
pub fn carousel_pending_duration(duration_ms: u64) -> u64 {
    duration_ms.min(CAROUSEL_PENDING_DURATION_MS)
}

/// 双页滑动轨道（水平；T19 判例：分数全程 ∈ [0,1]，反向位移用对边锚）。
///
/// 前进（direction=1）：离场页锚 right 0→1（左出）、进场页锚 left 1→0
/// （右入）；后退镜像。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarouselLayerEdge {
    /// `left`。
    Leading,
    /// `right`。
    Trailing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarouselLayerTrack {
    pub edge: CarouselLayerEdge,
    pub start: f32,
    pub end: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarouselTracks {
    pub from: CarouselLayerTrack,
    pub to: CarouselLayerTrack,
}

/// 按 direction（±1）取两层轨道。
pub fn carousel_layer_tracks(direction: i32) -> CarouselTracks {
    if direction >= 0 {
        CarouselTracks {
            from: CarouselLayerTrack {
                edge: CarouselLayerEdge::Trailing,
                start: 0.0,
                end: 1.0,
            },
            to: CarouselLayerTrack {
                edge: CarouselLayerEdge::Leading,
                start: 1.0,
                end: 0.0,
            },
        }
    } else {
        CarouselTracks {
            from: CarouselLayerTrack {
                edge: CarouselLayerEdge::Leading,
                start: 0.0,
                end: 1.0,
            },
            to: CarouselLayerTrack {
                edge: CarouselLayerEdge::Trailing,
                start: 1.0,
                end: 0.0,
            },
        }
    }
}

/// 轨道插值（渲染端已过缓动，此处防御性钳制）。
pub fn carousel_layer_offset(start: f32, end: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    start + (end - start) * t
}

/// prev 按钮位置（水平边距 12、垂直居中；与 next 对称保留 width 参）。
pub fn carousel_prev_button_pos(_width: f64, height: f64) -> (f64, f64) {
    (
        CAROUSEL_BUTTON_MARGIN,
        (height - CAROUSEL_BUTTON_SIZE) / 2.0,
    )
}

/// next 按钮位置（`right() − margin − size + 1` —— 右侧净留 margin−1）。
pub fn carousel_next_button_pos(width: f64, height: f64) -> (f64, f64) {
    (
        width - CAROUSEL_BUTTON_MARGIN - CAROUSEL_BUTTON_SIZE + 1.0,
        (height - CAROUSEL_BUTTON_SIZE) / 2.0,
    )
}

/// 指示点带位置（`bottom − 10 − 20 + 1`，水平按 sizeHint 居中）。
pub fn carousel_pips_pos(width: f64, height: f64, count: usize) -> (f64, f64) {
    let total = count as f64 * CAROUSEL_PIP_SLOT_WIDTH;
    (
        (width - total) / 2.0,
        height - CAROUSEL_PIPS_BOTTOM - CAROUSEL_PIPS_HEIGHT + 1.0,
    )
}

/// 指示点带的总宽（`sizeHint = count × 槽宽`）。
pub fn carousel_pips_width(count: usize) -> f64 {
    count as f64 * CAROUSEL_PIP_SLOT_WIDTH
}

/// `indexAt`：整槽命中（x ∈ [start + i×16, start + (i+1)×16)、y 全高）。
pub fn carousel_pip_index_at(
    x: f64,
    y: f64,
    strip_width: f64,
    strip_height: f64,
    count: usize,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let total = carousel_pips_width(count);
    let start_x = (strip_width - total) / 2.0;
    if x < start_x || x >= start_x + total {
        return None;
    }
    if y < 0.0 || y > strip_height {
        return None;
    }
    let idx = ((x - start_x) / CAROUSEL_PIP_SLOT_WIDTH).floor() as usize;
    (idx < count).then_some(idx)
}

/// 指示点直径：选中 > 悬停 > 常态。
pub fn carousel_pip_diameter(selected: bool, hovered: bool) -> f64 {
    if selected {
        CAROUSEL_PIP_SELECTED_DIAMETER
    } else if hovered {
        CAROUSEL_PIP_HOVER_DIAMETER
    } else {
        CAROUSEL_PIP_NORMAL_DIAMETER
    }
}

/// 指示点颜色（paintEvent 色表直译；accent 由调用方传 Highlight）。
pub fn carousel_pip_color(selected: bool, hovered: bool, dark: bool, accent: Hsla) -> Hsla {
    if selected {
        return accent;
    }
    // hovered → α220/180；常态 → α120/95（暗用白、亮用黑）。
    let alpha = if selected {
        1.0
    } else if hovered {
        if dark { 220.0 / 255.0 } else { 180.0 / 255.0 }
    } else if dark {
        120.0 / 255.0
    } else {
        95.0 / 255.0
    };
    Hsla {
        h: accent.h,
        s: 0.0,
        l: if dark { 1.0 } else { 0.0 },
        a: alpha,
    }
}

/// 图片页遮罩高（无副标题 56 / 有副标题 76）。
pub fn carousel_banner_height(has_subtitle: bool) -> f64 {
    if has_subtitle {
        CAROUSEL_BANNER_HEIGHT_WITH_SUBTITLE
    } else {
        CAROUSEL_BANNER_HEIGHT
    }
}

// ---------------------------------------------------------------------------
// 状态（调用方持有；Qt ExCarouselPrivate 的属性 + 计时器模型）
// ---------------------------------------------------------------------------

/// 切换按钮触发模式（`NavigationButtonTrigger`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarouselNavTrigger {
    /// 恒显示。
    AlwaysVisible,
    /// 悬停轮播区时淡入（160ms）、移出淡出。
    OnHover,
}

/// 一次滑动的在途描述。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarouselSlide {
    /// 离场页。
    pub from: usize,
    /// 进场页。
    pub to: usize,
    /// 已解析方向（±1）。
    pub direction: i32,
    /// 动画代次（with_animation 换 key 重播）。
    pub epoch: u64,
    /// 本次动画时长（补播为 min(duration, 180)）。
    pub duration_ms: u64,
}

/// Carousel 状态（`currentIndexChanged` / `slideClicked` 回调）。
pub struct CarouselState {
    /// 当前页（Qt currentIndex；动画期间保持旧值，finish 时才指向目标）。
    pub current: usize,
    /// 自动播放（`autoPlay`，缺省 true）。
    pub auto_play: bool,
    /// 自动播放间隔 ms（`interval`，缺省 4000，`setInterval` 钳 ≥200）。
    pub interval_ms: u64,
    /// 循环（`wrap`，缺省 true）。
    pub wrap: bool,
    /// 显示切换按钮（缺省 true）。
    pub show_navigation_buttons: bool,
    /// 显示指示点（缺省 true）。
    pub show_indicators: bool,
    /// 切页动画时长 ms（缺省 550；0 = 直接切换）。
    pub duration_ms: u64,
    /// 悬停暂停自动播放（缺省 true；满间隔重置语义）。
    pub pause_on_hover: bool,
    /// 视口圆角（缺省 8）。
    pub border_radius: f64,
    /// 切换按钮触发模式（缺省 AlwaysVisible）。
    pub nav_trigger: CarouselNavTrigger,
    /// currentIndexChanged（动画完成/直接切换时点；Qt 信号语义）。
    pub on_current_change: Option<Rc<dyn Fn(usize, &mut Context<Self>)>>,
    /// slideClicked（当前页鼠标释放）。
    pub on_slide_click: Option<Rc<dyn Fn(usize, &mut Context<Self>)>>,
    pub(crate) focus: FocusHandle,
    pub(crate) hovered: bool,
    pub(crate) pip_hover: Option<usize>,
    pub(crate) anim: Option<CarouselSlide>,
    pub(crate) pending: Option<(usize, i32)>,
    pub(crate) count: usize,
    pub(crate) epoch: u64,
    /// 自动播放下次触发时刻（QTimer repeat 的 deadline 近似）。
    pub(crate) deadline: Option<Instant>,
    pub(crate) tick_running: bool,
    pub(crate) tick_epoch: u64,
}

impl CarouselState {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            current: 0,
            auto_play: true,
            interval_ms: CAROUSEL_DEFAULT_INTERVAL_MS,
            wrap: true,
            show_navigation_buttons: true,
            show_indicators: true,
            duration_ms: CAROUSEL_DEFAULT_DURATION_MS,
            pause_on_hover: true,
            border_radius: CAROUSEL_DEFAULT_BORDER_RADIUS,
            nav_trigger: CarouselNavTrigger::AlwaysVisible,
            on_current_change: None,
            on_slide_click: None,
            focus: cx.focus_handle(),
            hovered: false,
            pip_hover: None,
            anim: None,
            pending: None,
            count: 0,
            epoch: 0,
            deadline: None,
            tick_running: false,
            tick_epoch: 0,
        }
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// 自动播放计时是否应运行（`timerShouldRun` 直译；visible 分支不建模）。
    pub(crate) fn timer_should_run(&self) -> bool {
        self.auto_play
            && self.count > 1
            && !(self.pause_on_hover && self.hovered)
            && self.anim.is_none()
    }

    /// 轮询循环活性（T26 教训：用「将有工作」而非「当前有 deadline」——
    /// 悬停暂停 / 在途动画（完成即重启计时）也要保持待命）。
    fn timer_should_poll(&self) -> bool {
        self.auto_play
            && self.count > 1
            && (self.deadline.is_some()
                || self.anim.is_some()
                || (self.pause_on_hover && self.hovered))
    }

    /// restartTimer：满间隔重置（`timer->start(interval)`）。
    pub(crate) fn restart_timer(&mut self, cx: &mut Context<Self>) {
        self.deadline = if self.timer_should_run() {
            Some(Instant::now() + Duration::from_millis(self.interval_ms))
        } else {
            None
        };
        self.ensure_tick(cx);
    }

    /// 后台节拍（QTimer 轮询近似）：到点 next() 并按 repeat 语义续期；
    /// 无工作即停机。
    fn ensure_tick(&mut self, cx: &mut Context<Self>) {
        let should_run = self.timer_should_poll();
        if should_run && !self.tick_running {
            self.tick_running = true;
            self.tick_epoch = self.tick_epoch.wrapping_add(1);
            let epoch = self.tick_epoch;
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(CAROUSEL_TICK_MS))
                        .await;
                    let keep = this.update(cx, |s, cx| {
                        if !s.tick_running || s.tick_epoch != epoch {
                            return false;
                        }
                        s.tick(cx);
                        s.tick_running && s.tick_epoch == epoch
                    });
                    if !matches!(keep, Ok(true)) {
                        break;
                    }
                }
            })
            .detach();
        } else if !should_run && self.tick_running {
            self.tick_running = false;
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = self.deadline {
            if Instant::now() >= d {
                // QTimer repeat：先续期再触发（触发路径 restartTimer 会覆写）。
                self.deadline = Some(Instant::now() + Duration::from_millis(self.interval_ms));
                self.next(cx);
            }
        }
        self.ensure_tick(cx);
    }

    /// 渲染期页数回写（页数真值在渲染端；页数变化取消在途动画/队列并
    /// 钳位——快照语义 quirk 不复刻，见模块差异区）。
    pub fn sync_count(&mut self, count: usize, cx: &mut Context<Self>) {
        if self.count == count {
            return;
        }
        self.count = count;
        self.anim = None;
        self.pending = None;
        if count == 0 {
            self.current = 0;
        } else if self.current >= count {
            self.current = count - 1;
        }
        self.restart_timer(cx);
        cx.notify();
    }

    /// setCurrentIndex：wrap 回绕 / 否则钳位；方向 = `bounded >= current`
    /// 再过 wrap 特判（goTo 内统一解析）。
    pub fn set_current_index(&mut self, index: i64, cx: &mut Context<Self>) {
        if self.count == 0 {
            return;
        }
        self.go_to(index, 0, None, cx);
    }

    /// `next()`：count<2 早退；端点不回绕时同向翻页下标不变 → 早退。
    pub fn next(&mut self, cx: &mut Context<Self>) {
        if self.count < 2 {
            return;
        }
        let Some(index) = carousel_next_index(self.current, 1, self.wrap, self.count) else {
            return;
        };
        if index == self.current {
            return;
        }
        self.go_to(index as i64, 1, None, cx);
    }

    /// `previous()`。
    pub fn previous(&mut self, cx: &mut Context<Self>) {
        if self.count < 2 {
            return;
        }
        let Some(index) = carousel_next_index(self.current, -1, self.wrap, self.count) else {
            return;
        };
        if index == self.current {
            return;
        }
        self.go_to(index as i64, -1, None, cx);
    }

    /// goTo 直译：决策表 + 直切/滑动分支 + pending 补播入口。
    ///
    /// `direction_hint`：next/previous 的 ±1、setCurrentIndex 的 0
    /// （下标比较）；在途排队时原样入 pending（Qt quirk）。
    fn go_to(
        &mut self,
        requested: i64,
        direction_hint: i32,
        override_ms: Option<u64>,
        cx: &mut Context<Self>,
    ) {
        let action = carousel_go_action(
            requested,
            direction_hint,
            self.current,
            self.anim.is_some(),
            self.wrap,
            self.count,
        );
        match action {
            CarouselGoAction::Ignore | CarouselGoAction::Noop => {}
            CarouselGoAction::Queue { index, direction } => {
                self.pending = Some((index, direction));
            }
            CarouselGoAction::Slide { index, direction } => {
                let dur = override_ms.unwrap_or_else(|| effective_ms(self.duration_ms, cx));
                // dur <= 0（零时长 / reduce_motion）→ 直接切换（Qt snap 分支；
                // 可见性/尺寸分支不建模）。
                if dur == 0 {
                    self.anim = None;
                    self.pending = None;
                    self.current = index;
                    self.restart_timer(cx);
                    cx.notify();
                    self.emit_change(cx);
                    return;
                }
                // direction 已在决策表内解析（resolve_direction 直译）。
                self.epoch += 1;
                self.anim = Some(CarouselSlide {
                    from: self.current,
                    to: index,
                    direction,
                    epoch: self.epoch,
                    duration_ms: dur,
                });
                // animating → timerShouldRun 为假：计时暂停（finish 再重启）。
                self.deadline = None;
                cx.notify();
                let epoch = self.epoch;
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(dur))
                        .await;
                    let _ = this.update(cx, |s, cx| s.finish(epoch, cx));
                })
                .detach();
            }
        }
    }

    /// finishAnimation 直译：current = 目标 → 发信号 → pending 补播
    /// （缩短时长 min(duration, 180)）或重启计时。
    pub(crate) fn finish(&mut self, epoch: u64, cx: &mut Context<Self>) {
        let Some(anim) = self.anim else {
            return;
        };
        if anim.epoch != epoch {
            return;
        }
        self.anim = None;
        self.current = anim.to;
        cx.notify();
        self.emit_change(cx);

        if let Some((index, dir)) = self.pending.take() {
            if index != self.current {
                let dur = carousel_pending_duration(self.duration_ms);
                self.go_to(index as i64, dir, Some(dur), cx);
                return;
            }
        }
        self.restart_timer(cx);
    }

    /// 悬停进入/离开（enterEvent/leaveEvent：restartTimer + OnHover 淡入）。
    pub(crate) fn set_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        if self.hovered == hovered {
            return;
        }
        self.hovered = hovered;
        if !hovered {
            self.pip_hover = None;
        }
        self.restart_timer(cx);
        cx.notify();
    }

    // -- 属性 setter（返回是否变化；Qt 各 *_Changed 信号 → 调用方重绘）--

    pub fn set_auto_play(&mut self, enabled: bool, cx: &mut Context<Self>) -> bool {
        if self.auto_play == enabled {
            return false;
        }
        self.auto_play = enabled;
        self.restart_timer(cx);
        true
    }

    pub fn set_interval(&mut self, msec: u64, cx: &mut Context<Self>) -> bool {
        let msec = msec.max(CAROUSEL_MIN_INTERVAL_MS);
        if self.interval_ms == msec {
            return false;
        }
        self.interval_ms = msec;
        self.restart_timer(cx);
        true
    }

    pub fn set_wrap(&mut self, wrap: bool, cx: &mut Context<Self>) -> bool {
        if self.wrap == wrap {
            return false;
        }
        self.wrap = wrap;
        self.restart_timer(cx);
        true
    }

    pub fn set_show_navigation_buttons(&mut self, show: bool) -> bool {
        if self.show_navigation_buttons == show {
            return false;
        }
        self.show_navigation_buttons = show;
        true
    }

    pub fn set_show_indicators(&mut self, show: bool) -> bool {
        if self.show_indicators == show {
            return false;
        }
        self.show_indicators = show;
        true
    }

    pub fn set_animation_duration(&mut self, msec: u64) -> bool {
        if self.duration_ms == msec {
            return false;
        }
        self.duration_ms = msec;
        true
    }

    pub fn set_pause_on_hover(&mut self, pause: bool, cx: &mut Context<Self>) -> bool {
        if self.pause_on_hover == pause {
            return false;
        }
        self.pause_on_hover = pause;
        self.restart_timer(cx);
        true
    }

    pub fn set_border_radius(&mut self, radius: f64) -> bool {
        let radius = radius.max(0.0);
        if (self.border_radius - radius).abs() < f64::EPSILON {
            return false;
        }
        self.border_radius = radius;
        true
    }

    pub fn set_nav_trigger(&mut self, trigger: CarouselNavTrigger) -> bool {
        if self.nav_trigger == trigger {
            return false;
        }
        self.nav_trigger = trigger;
        true
    }

    /// 指示点槽悬停（直径 7 的 hover 态来源）。
    pub(crate) fn set_pip_hover(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        if self.pip_hover == index {
            return;
        }
        self.pip_hover = index;
        cx.notify();
    }

    /// slideClicked 派发（当前页鼠标释放；异步下一拍——T19 嵌套对策）。
    pub(crate) fn emit_slide_click(&self, cx: &mut Context<Self>) {
        if self.on_slide_click.is_some() {
            let index = self.current;
            cx.spawn(async move |this, cx| {
                let _ = this.update(cx, |s, cx| {
                    if let Some(h) = &s.on_slide_click {
                        h(index, cx);
                    }
                });
            })
            .detach();
        }
    }

    /// currentIndexChanged 派发（同上：调用方 update 栈内同步回调 =
    /// 嵌套更新同一实体，gpui 直接 panic——T19 实机判例）。
    fn emit_change(&self, cx: &mut Context<Self>) {
        if self.on_current_change.is_some() {
            let current = self.current;
            cx.spawn(async move |this, cx| {
                let _ = this.update(cx, |s, cx| {
                    if let Some(h) = &s.on_current_change {
                        h(current, cx);
                    }
                });
            })
            .detach();
        }
    }
}

// ---------------------------------------------------------------------------
// 元素
// ---------------------------------------------------------------------------

/// 水平轮播容器（ExCarousel 呈现层）。
///
/// 页面为每帧新建的 `Vec<AnyElement>`；动画期渲染离场/进场两层
/// （绝对定位 + 对边锚分数位移，`overflow_hidden` + 圆角裁剪），静止期
/// 只渲染当前页。切换按钮/指示点为绝对定位覆盖层（不参与布局）。
#[derive(gpui_kit::IntoElement)]
pub struct Carousel {
    id: ElementId,
    state: Entity<CarouselState>,
    slides: Vec<AnyElement>,
    on_current_change: Option<Rc<dyn Fn(usize, &mut Context<CarouselState>)>>,
    on_slide_click: Option<Rc<dyn Fn(usize, &mut Context<CarouselState>)>>,
}

impl Carousel {
    /// `id` 在当前视图内必须唯一（动画代次/按钮/指示点均按 id 键控）。
    pub fn new(
        id: impl Into<ElementId>,
        state: &Entity<CarouselState>,
        slides: Vec<AnyElement>,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            slides,
            on_current_change: None,
            on_slide_click: None,
        }
    }

    /// currentIndexChanged（动画完成/直接切换时点；Qt 信号语义）。
    pub fn on_current_change(
        mut self,
        handler: impl Fn(usize, &mut Context<CarouselState>) + 'static,
    ) -> Self {
        self.on_current_change = Some(Rc::new(handler));
        self
    }

    /// slideClicked（当前页鼠标释放；Qt eventFilter 语义）。
    pub fn on_slide_click(
        mut self,
        handler: impl Fn(usize, &mut Context<CarouselState>) + 'static,
    ) -> Self {
        self.on_slide_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Carousel {
    fn render(mut self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut slides = std::mem::take(&mut self.slides);
        let on_change = self.on_current_change.take();
        let on_click = self.on_slide_click.take();
        self.state.update(cx, |s, cx| {
            s.on_current_change = on_change;
            s.on_slide_click = on_click;
            s.sync_count(slides.len(), cx);
            s.ensure_tick(cx);
        });
        let st = self.state.read(cx);
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_is_dark();
        // resolveAccentColor → Highlight（DTK 管线 = 运行时 accent）。
        let accent = p.highlight().to_hsla();
        let button_fill = p.button().to_hsla();
        let mid = p.q(ColorGroup::Normal, Role::Mid).to_hsla();
        let ink = p.button_text().to_hsla();

        // 页面层（AnyElement 非 Clone：按序号取出，先取大下标——T19 判例）。
        fn take_slide(slides: &mut Vec<AnyElement>, idx: usize) -> AnyElement {
            let last = slides.len() - 1;
            slides.swap(idx, last);
            slides.pop().expect("idx < len 已由调用方保证")
        }

        let container = div()
            .id(child_id(&self.id, "root"))
            .relative()
            .w_full()
            .h_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(st.border_radius as f32))
            // 视口底色 = palette Base（CarouselViewport paintEvent）。
            .bg(p.base().to_hsla())
            .track_focus(&st.focus)
            .on_key_down({
                let state = self.state.clone();
                move |event: &KeyDownEvent, _window, cx| match event.keystroke.key.as_str() {
                    "left" => {
                        state.update(cx, |s, cx| s.previous(cx));
                        cx.stop_propagation();
                    }
                    "right" => {
                        state.update(cx, |s, cx| s.next(cx));
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            })
            .on_scroll({
                let state = self.state.clone();
                move |event: &ScrollEvent, _window, cx| {
                    // dy = angleDelta().y（为 0 回退 x）；>0 previous、<0 next。
                    let (dy, dx) = match event.delta {
                        gpui_kit::ScrollDelta::Pixels(pt) => (f64::from(pt.y), f64::from(pt.x)),
                        gpui_kit::ScrollDelta::Lines(lines) => {
                            (f64::from(lines.y) * 40.0, f64::from(lines.x) * 40.0)
                        }
                    };
                    let dy = if dy != 0.0 { dy } else { dx };
                    if dy != 0.0 {
                        state.update(cx, |s, cx| {
                            if dy > 0.0 {
                                s.previous(cx);
                            } else {
                                s.next(cx);
                            }
                        });
                        cx.stop_propagation();
                    }
                }
            })
            .on_hover({
                let state = self.state.clone();
                move |entered: &bool, _window, cx| {
                    state.update(cx, |s, cx| s.set_hovered(*entered, cx));
                }
            });

        let count = slides.len();
        let current = st.current.min(count.saturating_sub(1));

        // 页面层：滑动期两层并存（对边锚分数轨道，同帧起播——T16 判例）。
        let layer = |slide: AnyElement, track: CarouselLayerTrack| {
            let base = div()
                .absolute()
                .top_0()
                .bottom_0()
                .w_full()
                .overflow_hidden();
            match track.edge {
                CarouselLayerEdge::Leading => base.left_0(),
                CarouselLayerEdge::Trailing => base.right_0(),
            }
            .child(slide)
        };
        let animated_layer =
            |slide: AnyElement, track: CarouselLayerTrack, key: SharedString, duration: u64| {
                layer(slide, track)
                    .with_animation(
                        child_id(&self.id, key),
                        Animation::new(Duration::from_millis(duration)).with_easing(ease_out_cubic),
                        move |el, t| {
                            let f = carousel_layer_offset(track.start, track.end, t);
                            match track.edge {
                                CarouselLayerEdge::Leading => el.left(relative(f)),
                                CarouselLayerEdge::Trailing => el.right(relative(f)),
                            }
                        },
                    )
                    .into_any_element()
            };

        let container = if let Some(anim) = st.anim.filter(|a| a.from < count && a.to < count) {
            let tracks = carousel_layer_tracks(anim.direction);
            // AnyElement 非 Clone：按序号取出（swap 到尾部再 pop，先取大
            // 下标避免互相干扰——T19 判例）。
            let (hi, lo) = if anim.from > anim.to {
                (anim.from, anim.to)
            } else {
                (anim.to, anim.from)
            };
            let hi_slide = take_slide(&mut slides, hi);
            let lo_slide = take_slide(&mut slides, lo);
            let (from_slide, to_slide) = if anim.from > anim.to {
                (hi_slide, lo_slide)
            } else {
                (lo_slide, hi_slide)
            };
            let from_layer = animated_layer(
                from_slide,
                tracks.from,
                SharedString::from(format!("from-{}", anim.epoch)),
                anim.duration_ms,
            );
            let to_layer = animated_layer(
                to_slide,
                tracks.to,
                SharedString::from(format!("to-{}", anim.epoch)),
                anim.duration_ms,
            );
            container.child(from_layer).child(to_layer)
        } else if count > 0 {
            let slide = take_slide(&mut slides, current);
            // 当前页鼠标释放 → slideClicked（Qt eventFilter 语义）。
            let slide_layer = layer(
                slide,
                CarouselLayerTrack {
                    edge: CarouselLayerEdge::Leading,
                    start: 0.0,
                    end: 0.0,
                },
            )
            .id(child_id(&self.id, "slide"))
            .on_mouse_up(gpui_kit::MouseButton::Left, {
                let state = self.state.clone();
                move |_event: &gpui_kit::MouseUpEvent, _window, cx| {
                    state.update(cx, |s, cx| s.emit_slide_click(cx));
                }
            });
            container.child(slide_layer)
        } else {
            container
        };

        // ---- 覆盖层：切换按钮 + 指示点（hasSlides = count > 1 才显示）----
        let has_slides = count > 1;

        // prev 位置 = 左距 12、垂直居中（覆盖层锚定免测量：全高条 +
        // flex 居中等价 center.y − 18）。
        let prev_enabled = st.wrap || current > 0;
        let next_enabled = st.wrap || current < count - 1;
        let nav_button = |id: ElementId, left: bool, enabled: bool, label_key: &'static str| {
            let fill_alpha = CAROUSEL_BUTTON_ALPHA;
            let hover_alpha = CAROUSEL_BUTTON_HOVER_ALPHA;
            let press_alpha = CAROUSEL_BUTTON_PRESS_ALPHA;
            let fill = Hsla {
                a: fill_alpha,
                ..button_fill
            };
            let hover_fill = Hsla {
                a: hover_alpha,
                ..button_fill
            };
            let press_fill = Hsla {
                a: press_alpha,
                ..button_fill
            };
            let disabled_ink = Hsla {
                a: ink.a * 0.45,
                ..ink
            };
            let glyph_ink = if enabled { ink } else { disabled_ink };
            let mut btn = div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .size(px(CAROUSEL_BUTTON_SIZE as f32))
                .rounded_full()
                .border_1()
                .border_color(mid)
                .bg(fill)
                .a11y_role(a11y::Role::Button)
                .a11y_id(a11y::id("carousel", if left { "prev" } else { "next" }))
                .a11y_label_key(label_key);
            if enabled {
                btn = btn
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_fill))
                    .active(move |s| s.bg(press_fill))
                    .on_click({
                        let state = self.state.clone();
                        move |_, _, cx| {
                            state.update(cx, |s, cx| {
                                if left {
                                    s.previous(cx);
                                } else {
                                    s.next(cx);
                                }
                            });
                        }
                    });
            } else {
                btn = btn.cursor_default();
            }
            btn.child(canvas(
                move |_, _, _| (),
                move |bounds, _, window, _| {
                    let c = f64::from(bounds.origin.x) + f64::from(bounds.size.width) / 2.0;
                    let cy = f64::from(bounds.origin.y) + f64::from(bounds.size.height) / 2.0;
                    let (ax, bx) = if left { (4.0, -4.0) } else { (-4.0, 4.0) };
                    let mut path = PathBuilder::stroke(px(1.5));
                    path.move_to(point(px((c + ax) as f32), px((cy - 6.0) as f32)));
                    path.line_to(point(px((c + bx) as f32), px(cy as f32)));
                    path.line_to(point(px((c + ax) as f32), px((cy + 6.0) as f32)));
                    if let Ok(p) = path.build() {
                        window.paint_path(p, glyph_ink);
                    }
                },
            ))
        };

        // OnHover 触发：按钮层 opacity 0↔1（160ms，起点 = 当前值 →
        // spring 重定向 T9 口径；AlwaysVisible 恒 1）。
        let fade_target = match st.nav_trigger {
            CarouselNavTrigger::AlwaysVisible => 1.0,
            CarouselNavTrigger::OnHover => {
                if st.hovered {
                    1.0
                } else {
                    0.0
                }
            }
        };
        let prev_id = child_id(&self.id, "prev");
        let next_id = child_id(&self.id, "next");
        let nav_strip = div()
            .absolute()
            .inset_0()
            .when(has_slides && st.show_navigation_buttons, |strip| {
                strip
                    .child(
                        // 全高条 + flex 居中 = prev 按钮 (12, center−18)。
                        // 无监听器的包裹 div 不参与命中测试——覆盖层天然
                        // 不拦截页面事件（gpui hit-test 只登记有监听的元素）。
                        div()
                            .absolute()
                            .left(px(CAROUSEL_BUTTON_MARGIN as f32))
                            .top_0()
                            .bottom_0()
                            .flex()
                            .items_center()
                            .child(nav_button(
                                prev_id,
                                true,
                                prev_enabled,
                                a11y::KEY_CAROUSEL_PREVIOUS,
                            )),
                    )
                    .child(
                        // next：右缘 −12−36+1 → 右侧净留 11px（+1 quirk）。
                        div()
                            .absolute()
                            .right(px((CAROUSEL_BUTTON_MARGIN - 1.0) as f32))
                            .top_0()
                            .bottom_0()
                            .flex()
                            .items_center()
                            .child(nav_button(
                                next_id,
                                false,
                                next_enabled,
                                a11y::KEY_CAROUSEL_NEXT,
                            )),
                    )
            })
            .with_spring(
                child_id(&self.id, "navfade"),
                SpringAnimation::new(spring_fast())
                    .to(fade_target)
                    .from(fade_target),
                |el, op: f32| el.opacity(op),
            );

        // 指示点带：贴底（净底距 9px）、水平居中；槽 16×20 全槽命中。
        let pip_shadow = DtkColor::rgba(0.0, 0.0, 0.0, CAROUSEL_PIP_SHADOW_ALPHA).to_hsla();
        let pips_strip = div()
            .id(child_id(&self.id, "pips"))
            .a11y_role(a11y::Role::Group)
            .a11y_id(a11y::id("carousel", "pips"))
            .a11y_label(SharedString::from(format!("{}/{}", current + 1, count)))
            .absolute()
            .left_0()
            .right_0()
            .bottom(px((CAROUSEL_PIPS_BOTTOM - 1.0) as f32))
            .h(px(CAROUSEL_PIPS_HEIGHT as f32))
            .flex()
            .justify_center()
            .when(has_slides && st.show_indicators && count > 0, |strip| {
                let mut slots: Vec<AnyElement> = Vec::new();
                for i in 0..count {
                    let selected = i == current;
                    let hovered = st.pip_hover == Some(i);
                    let d = carousel_pip_diameter(selected, hovered);
                    let dot = carousel_pip_color(selected, hovered, dark, accent);
                    let off_x = (CAROUSEL_PIP_SLOT_WIDTH - d) / 2.0;
                    let off_y = (CAROUSEL_PIPS_HEIGHT - d) / 2.0;
                    let slot = div()
                        .id(child_id(&self.id, format!("pip-{i}")))
                        .a11y_role(a11y::Role::Button)
                        .a11y_id(a11y::id("carousel", &format!("pip-{i}")))
                        .a11y_label(SharedString::from(format!("{} / {}", i + 1, count)))
                        .when(selected, |slot| slot.a11y_selected(true))
                        .relative()
                        .w(px(CAROUSEL_PIP_SLOT_WIDTH as f32))
                        .h(px(CAROUSEL_PIPS_HEIGHT as f32))
                        .flex_shrink_0()
                        .cursor_pointer()
                        .on_hover({
                            let state = self.state.clone();
                            move |entered: &bool, _window, cx| {
                                state.update(cx, |s, cx| {
                                    // 悬停槽切换时 leave 可能后于相邻 enter
                                    // 到达——只在仍是本槽时才清（避免互相
                                    // 覆盖成 None）。
                                    if *entered {
                                        s.set_pip_hover(Some(i), cx);
                                    } else if s.pip_hover == Some(i) {
                                        s.set_pip_hover(None, cx);
                                    }
                                });
                            }
                        })
                        .on_click({
                            let state = self.state.clone();
                            move |_, _, cx| {
                                state.update(cx, |s, cx| s.set_current_index(i as i64, cx));
                            }
                        })
                        .child(
                            // 投影圆（+0.5px 下偏）——任意底图上轮廓清晰。
                            div()
                                .absolute()
                                .left(px(off_x as f32))
                                .top(px((off_y + CAROUSEL_PIP_SHADOW_OFFSET) as f32))
                                .size(px(d as f32))
                                .rounded_full()
                                .bg(pip_shadow),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(px(off_x as f32))
                                .top(px(off_y as f32))
                                .size(px(d as f32))
                                .rounded_full()
                                .bg(dot),
                        );
                    slots.push(slot.into_any_element());
                }
                strip.children(slots)
            });

        container.child(nav_strip).child(pips_strip)
    }
}

// ---------------------------------------------------------------------------
// 图片页遮罩助手（CarouselImageSlide 的渐变遮罩 + 文字真值）
// ---------------------------------------------------------------------------

/// 底部渐变暗遮罩 + 白字标题/副标题（CarouselImageSlide paintEvent 直译）。
///
/// 覆盖层绝对定位贴底铺满横轴；渐变 α 0/110/175 @ 0/0.4/1.0 以两段
/// 二停点线性渐变拼合（0.4 处 α110 连续）；文字盒锚定遮罩底部：
/// 单标题高 56、标题盒高 28 底距 12；双行高 76、标题盒高 24 底距 32、
/// 副标题盒高 20 底距 12；左右内距 20。
pub fn carousel_image_banner(
    title: impl Into<SharedString>,
    subtitle: Option<SharedString>,
) -> AnyElement {
    let title = title.into();
    let has_sub = subtitle.is_some();
    let banner_h = carousel_banner_height(has_sub);
    let top_alpha = DtkColor::rgba(0.0, 0.0, 0.0, 0.0).to_hsla();
    let mid_alpha = DtkColor::rgba(0.0, 0.0, 0.0, 110.0 / 255.0).to_hsla();
    let end_alpha = DtkColor::rgba(0.0, 0.0, 0.0, 175.0 / 255.0).to_hsla();
    let white = gpui_kit::hsla(0.0, 0.0, 1.0, 1.0);
    let sub_ink =
        DtkColor::rgba(240.0 / 255.0, 240.0 / 255.0, 240.0 / 255.0, 220.0 / 255.0).to_hsla();

    let mut overlay = div()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(px(banner_h as f32))
        .overflow_hidden();
    // 上段 40%：α0 → α110；下段 60%：α110 → α175。
    overlay = overlay
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top_0()
                .h(relative(0.4))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(top_alpha, 0.0),
                    linear_color_stop(mid_alpha, 1.0),
                )),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(relative(0.6))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(mid_alpha, 0.0),
                    linear_color_stop(end_alpha, 1.0),
                )),
        );

    // 标题（16px 粗体白；单标题盒 28/底距 12，双行盒 24/底距 32）。
    let (title_h, title_bottom) = if has_sub { (24.0, 32.0) } else { (28.0, 12.0) };
    let title_el = div()
        .absolute()
        .left(px(20.))
        .right(px(20.))
        .bottom(px(title_bottom as f32))
        .h(px(title_h as f32))
        .text_size(px(16.))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(white)
        .truncate()
        .child(title);
    overlay = overlay.child(title_el);

    // 副标题（12px (240,240,240,220)；盒 20/底距 12）。
    if let Some(sub) = subtitle {
        overlay = overlay.child(
            div()
                .absolute()
                .left(px(20.))
                .right(px(20.))
                .bottom(px(12.))
                .h(px(20.))
                .text_size(px(12.))
                .text_color(sub_ink)
                .truncate()
                .child(sub),
        );
    }
    overlay.into_any_element()
}

// ---------------------------------------------------------------------------
// 单测（决策表 / 回绕 / 轨道 / 几何 / 色表）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_index_handles_negative_and_empty() {
        assert_eq!(carousel_wrap_index(0, 0), 0);
        assert_eq!(carousel_wrap_index(3, 5), 3);
        assert_eq!(carousel_wrap_index(5, 5), 0);
        assert_eq!(carousel_wrap_index(-1, 5), 4, "负数回绕 = m + count");
        assert_eq!(carousel_wrap_index(-6, 5), 4);
        assert_eq!(carousel_wrap_index(7, 5), 2);
    }

    #[test]
    fn next_index_wraps_and_clamps() {
        assert_eq!(carousel_next_index(0, 0, true, 0), None);
        assert_eq!(carousel_next_index(4, 1, true, 5), Some(0), "wrap 末→0");
        assert_eq!(carousel_next_index(0, -1, true, 5), Some(4), "wrap 0→末");
        assert_eq!(
            carousel_next_index(4, 1, false, 5),
            Some(4),
            "无 wrap 端点钳制"
        );
        assert_eq!(carousel_next_index(0, -1, false, 5), Some(0));
    }

    #[test]
    fn resolve_direction_zero_and_wrap_specials() {
        assert_eq!(
            carousel_resolve_direction(1, 3, 0, false, 5),
            1,
            "requested 0 → 前向"
        );
        assert_eq!(carousel_resolve_direction(3, 1, 0, false, 5), -1);
        assert_eq!(carousel_resolve_direction(2, 1, 1, true, 5), 1);
        // wrap 特判：末→0 恒前进、0→末恒后退（覆盖 requested）。
        assert_eq!(carousel_resolve_direction(4, 0, -1, true, 5), 1);
        assert_eq!(carousel_resolve_direction(0, 4, 1, true, 5), -1);
        // 非 wrap 不应用特判。
        assert_eq!(carousel_resolve_direction(0, 4, 1, false, 5), 1);
    }

    #[test]
    fn go_action_decision_table() {
        // 空表
        assert_eq!(
            carousel_go_action(2, 0, 0, false, true, 0),
            CarouselGoAction::Ignore
        );
        // 同页早退
        assert_eq!(
            carousel_go_action(1, 0, 1, false, true, 4),
            CarouselGoAction::Noop
        );
        // 同页但在途 → 排队（Qt: index==current && animating 不早退）
        assert_eq!(
            carousel_go_action(0, 0, 0, true, true, 4),
            CarouselGoAction::Queue {
                index: 0,
                direction: 0
            }
        );
        // 在途排队：方向为调用方显式值（原始请求），原样入 pending
        assert_eq!(
            carousel_go_action(2, -1, 0, true, true, 4),
            CarouselGoAction::Queue {
                index: 2,
                direction: -1
            },
            "previous 请求在 wrap 下目标可在 current 之后，方向 −1 不可推导"
        );
        assert_eq!(
            carousel_go_action(2, 1, 0, true, true, 4),
            carousel_go_action(-2, 1, 0, true, true, 4),
            "requested 2 与 −2 在 wrap(4) 下都回绕到 2，hint 相同则队列相同"
        );
        // 正常滑动 + 方向解析
        assert_eq!(
            carousel_go_action(2, 1, 1, false, true, 4),
            CarouselGoAction::Slide {
                index: 2,
                direction: 1
            }
        );
        assert_eq!(
            carousel_go_action(0, -1, 2, false, true, 4),
            CarouselGoAction::Slide {
                index: 0,
                direction: -1
            }
        );
        // wrap 特判在 Slide 分支同样生效（覆盖显式 hint）
        assert_eq!(
            carousel_go_action(0, -1, 3, false, true, 4),
            CarouselGoAction::Slide {
                index: 0,
                direction: 1
            },
            "末→0 恒前进（previous 显式 −1 也被覆盖）"
        );
        // setCurrentIndex 语义：hint=0 → 下标比较
        assert_eq!(
            carousel_go_action(1, 0, 3, false, true, 4),
            CarouselGoAction::Slide {
                index: 1,
                direction: -1
            }
        );
        // 越界钳位（无 wrap）
        assert_eq!(
            carousel_go_action(9, 0, 1, false, false, 4),
            CarouselGoAction::Slide {
                index: 3,
                direction: 1
            }
        );
        assert_eq!(
            carousel_go_action(-3, 0, 1, false, false, 4),
            CarouselGoAction::Slide {
                index: 0,
                direction: -1
            }
        );
    }

    #[test]
    fn pending_duration_capped_at_180() {
        assert_eq!(carousel_pending_duration(550), 180);
        assert_eq!(carousel_pending_duration(100), 100, "更短时长原样");
        assert_eq!(carousel_pending_duration(180), 180);
    }

    #[test]
    fn layer_tracks_stay_in_unit_interval() {
        // 负分数静默不渲染判例（T19 实机）：轨道分数必须全程 ∈ [0,1]。
        for direction in [-1, 1] {
            let t = carousel_layer_tracks(direction);
            for layer in [t.from, t.to] {
                assert!((0.0..=1.0).contains(&layer.start));
                assert!((0.0..=1.0).contains(&layer.end));
            }
        }
    }

    #[test]
    fn layer_tracks_match_qt_slide_geometry() {
        // 前进：离场锚 right 0→1（左出），进场锚 left 1→0（右入）。
        let f = carousel_layer_tracks(1);
        assert_eq!(f.from.edge, CarouselLayerEdge::Trailing);
        assert_eq!((f.from.start, f.from.end), (0.0, 1.0));
        assert_eq!(f.to.edge, CarouselLayerEdge::Leading);
        assert_eq!((f.to.start, f.to.end), (1.0, 0.0));
        // 后退镜像。
        let b = carousel_layer_tracks(-1);
        assert_eq!(b.from.edge, CarouselLayerEdge::Leading);
        assert_eq!(b.to.edge, CarouselLayerEdge::Trailing);
        assert_eq!((b.to.start, b.to.end), (1.0, 0.0));
    }

    #[test]
    fn layer_offset_interpolates_and_clamps() {
        assert_eq!(carousel_layer_offset(0.0, 1.0, 0.0), 0.0);
        assert!((carousel_layer_offset(1.0, 0.0, 0.5) - 0.5).abs() < 1e-6);
        assert_eq!(carousel_layer_offset(0.0, 1.0, 2.0), 1.0);
        assert_eq!(carousel_layer_offset(0.0, 1.0, -1.0), 0.0);
    }

    #[test]
    fn button_positions_match_quirks() {
        let (px_, py) = carousel_prev_button_pos(560.0, 260.0);
        assert_eq!((px_, py), (12.0, 112.0), "prev = (12, center−18)");
        let (nx, ny) = carousel_next_button_pos(560.0, 260.0);
        assert_eq!(nx, 560.0 - 12.0 - 36.0 + 1.0, "next x 带 +1 quirk");
        assert_eq!(ny, 112.0);
        // 右侧净留 11px。
        assert!((560.0 - (nx + CAROUSEL_BUTTON_SIZE) - 11.0).abs() < 1e-9);
    }

    #[test]
    fn pips_geometry_matches_truth() {
        let (sx, sy) = carousel_pips_pos(560.0, 260.0, 4);
        assert_eq!(sx, 248.0, "(560 − 4×16)/2 居中");
        assert_eq!(sy, 260.0 - 10.0 - 20.0 + 1.0, "bottom−10−20+1（+1 quirk）");
        assert_eq!(carousel_pips_width(5), 80.0);
        // indexAt：整槽命中、越界 None。
        assert_eq!(carousel_pip_index_at(250.0, 10.0, 560.0, 20.0, 4), Some(0));
        assert_eq!(carousel_pip_index_at(263.9, 10.0, 560.0, 20.0, 4), Some(0));
        assert_eq!(carousel_pip_index_at(264.0, 10.0, 560.0, 20.0, 4), Some(1));
        assert_eq!(carousel_pip_index_at(247.0, 10.0, 560.0, 20.0, 4), None);
        assert_eq!(
            carousel_pip_index_at(300.0, 10.0, 560.0, 20.0, 4),
            Some(3),
            "槽带 [248, 312) 内第 4 槽"
        );
        assert_eq!(carousel_pip_index_at(320.0, 10.0, 560.0, 20.0, 4), None);
        assert_eq!(carousel_pip_index_at(250.0, 21.0, 560.0, 20.0, 4), None);
    }

    #[test]
    fn pip_diameters_match_truth() {
        assert_eq!(carousel_pip_diameter(true, false), 8.0);
        assert_eq!(carousel_pip_diameter(false, true), 7.0);
        assert_eq!(carousel_pip_diameter(false, false), 6.0);
        // 选中优先于悬停。
        assert_eq!(carousel_pip_diameter(true, true), 8.0);
    }

    #[test]
    fn pip_colors_match_truth() {
        let accent = gpui_kit::hsla(0.58, 0.86, 0.51, 1.0);
        let sel = carousel_pip_color(true, false, false, accent);
        assert_eq!(sel, accent, "选中 = accent");
        let hov_l = carousel_pip_color(false, true, false, accent);
        assert!((hov_l.a - 180.0 / 255.0).abs() < 1e-6, "亮悬停 = 黑 α180");
        assert!(hov_l.l < 0.01);
        let hov_d = carousel_pip_color(false, true, true, accent);
        assert!((hov_d.a - 220.0 / 255.0).abs() < 1e-6, "暗悬停 = 白 α220");
        let norm_d = carousel_pip_color(false, false, true, accent);
        assert!((norm_d.a - 120.0 / 255.0).abs() < 1e-6, "暗常态 = 白 α120");
        let norm_l = carousel_pip_color(false, false, false, accent);
        assert!((norm_l.a - 95.0 / 255.0).abs() < 1e-6, "亮常态 = 黑 α95");
    }

    #[test]
    fn defaults_match_qt() {
        assert_eq!(CAROUSEL_DEFAULT_INTERVAL_MS, 4000);
        assert_eq!(CAROUSEL_DEFAULT_DURATION_MS, 550);
        assert_eq!(CAROUSEL_DEFAULT_BORDER_RADIUS, 8.0);
        assert_eq!(CAROUSEL_MIN_INTERVAL_MS, 200);
        assert_eq!(CAROUSEL_BUTTON_SIZE, 36.0);
        assert_eq!(CAROUSEL_BUTTON_MARGIN, 12.0);
        assert_eq!(CAROUSEL_PIP_SLOT_WIDTH, 16.0);
        assert_eq!(CAROUSEL_BUTTON_FADE_MS, 160);
        assert_eq!(CAROUSEL_PENDING_DURATION_MS, 180);
        assert_eq!(CAROUSEL_DEFAULT_WIDTH, 560.0);
        assert_eq!(CAROUSEL_DEFAULT_HEIGHT, 260.0);
        assert_eq!(CAROUSEL_MIN_WIDTH, 160.0);
        assert_eq!(CAROUSEL_MIN_HEIGHT, 96.0);
    }

    #[test]
    fn banner_heights_match_truth() {
        assert_eq!(carousel_banner_height(false), 56.0);
        assert_eq!(carousel_banner_height(true), 76.0);
    }

    #[test]
    fn button_alphas_match_truth() {
        assert!((CAROUSEL_BUTTON_ALPHA - 190.0 / 255.0).abs() < 1e-6);
        assert!((CAROUSEL_BUTTON_HOVER_ALPHA - 230.0 / 255.0).abs() < 1e-6);
        assert!((CAROUSEL_BUTTON_PRESS_ALPHA - 245.0 / 255.0).abs() < 1e-6);
        assert!((CAROUSEL_PIP_SHADOW_ALPHA - 40.0 / 255.0).abs() < 1e-6);
    }
}
