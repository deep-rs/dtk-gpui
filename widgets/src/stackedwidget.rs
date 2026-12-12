//! Fluent ExStackedWidget（T19/B21，DTK `DStackWidget` 语义直译）——带页面切换
//! 滑动动画的堆叠容器（QStackedWidget 子类）。
//!
//! 真值来源：参照克隆 `ExWidgets/controls/exstackedwidget.{h,cpp}`（master @
//! 616cb092，2026-12-09；**普通 QWidget 组装 + QPropertyAnimation，源码即真值**，
//! fluentui3style.cpp 零 StackWidget 覆写，无需探针）。
//!
//! 规格（exstackedwidget.cpp 直译）：
//! - **方向**：`verticalMode` 缺省 false（水平滑动）；`forward = index > current`。
//!   水平前进：当前页 0 → −W（左出）、新页 +W → 0（右入）；后退反向。
//!   垂直前进：当前页 0 → −H（上出）、新页 +H → 0（下入）。
//! - **时长/缓动**：缺省 250ms + `QEasingCurve::OutCubic`（`setSpeed` 钳 ≥0；
//!   `m_duration <= 0` 直接切换不播动画）。
//! - **slideToIndex 决策序**（逐分支直译）：越界忽略 → 在途动画排队最新目的地
//!   （与在途目的地相同则清队列，**不 snap 在途动画**）→ 同页早退（Qt
//!   setCurrentIndex 同值早退）→ 不可见/零时长/页缺失 → 直接切换 → 滑动。
//! - **finish**（finishAnimation 直译）：currentIndex = 目标（currentChanged
//!   在**动画完成时点**发出）→ 处理排队目的地（≠ 当前则继续滑动）。
//! - **页面底色**：`addWidget` 设 `backgroundRole(QPalette::Base)` —— 容器
//!   底 = palette Base。
//!
//! 与 Qt 的差异（在案）：Qt 用 QPixmap 快照两层 QLabel 滑动（动画期真件
//! 隐藏），gpui 侧为声明式渲染，直接以两层真实页面元素位移近似（动画期
//! 两页并存、逐帧重渲染；快照的「内容冻结」效果不复刻）；Qt 可从中断处
//! 续播，gpui with_animation 为重放式（epoch 换 key 重播，T16/T18 判例）；
//! `setCurrentWidget/indexOf` 属 QWidget 指针语义，gpui 页面为每帧新建的
//! `AnyElement`（非 Clone），不建模——按序号寻址（`set_current_index`）；
//! 动态 addWidget/removeWidget 不建模，页数以渲染期回写为准（页数变化时
//! 取消在途动画并钳位）。

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    div, relative, Animation, AnimationExt as _, AnyElement, App, Context, ElementId, Entity,
    IntoElement, RenderOnce, SharedString, Window,
};

use theme::ActiveDtkTheme;

use crate::buttons::child_id;
use crate::motion::{ease_out_cubic, effective_ms};

// ---------------------------------------------------------------------------
// 规格常量（exstackedwidget.h 缺省值）
// ---------------------------------------------------------------------------

/// 缺省切换时长（`m_duration{ 250 }`）。
pub const STACK_DEFAULT_DURATION_MS: u64 = 250;

// ---------------------------------------------------------------------------
// 纯函数（slideToIndex 决策表 + 滑动几何）
// ---------------------------------------------------------------------------

/// slideToIndex 的决策结果（exstackedwidget.cpp 分支直译）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StackAction {
    /// 越界（`index < 0 || index >= count`）——忽略。
    Ignore,
    /// 在途动画排队（`Some(新目的地)`；目的地与在途相同 → `None` 清队列）。
    Queue(Option<usize>),
    /// 同页早退（Qt `setCurrentIndex` 同值直接返回，无信号）。
    Noop,
    /// 直接切换（不可见/零时长——Qt `setCurrentIndex(index)`）。
    Snap,
    /// 启动滑动（`forward = index > current`）。
    Slide { forward: bool },
}

/// slideToIndex 决策表：给定目的地、当前页、在途目的地、有效时长与页数，
/// 返回应执行的动作。
///
/// `duration_ms` 传**有效时长**（调用方先过 [`crate::motion::effective_ms`]，
/// reduce_motion 归零 → Snap，对应 motion 契约「落终态」）。
pub fn stack_slide_action(
    index: usize,
    current: usize,
    anim_target: Option<usize>,
    duration_ms: u64,
    count: usize,
) -> StackAction {
    if index >= count {
        return StackAction::Ignore;
    }
    if let Some(target) = anim_target {
        // 在途：排队最新目的地，不 snap 在途动画（源注释直译）。
        return StackAction::Queue(stack_queue_pending(target, index));
    }
    if current == index {
        return StackAction::Noop;
    }
    if duration_ms == 0 {
        return StackAction::Snap;
    }
    StackAction::Slide {
        forward: stack_is_forward(current, index),
    }
}

/// `forward = index > current`（水平后退/垂直向下 = 倒放）。
pub fn stack_is_forward(current: usize, index: usize) -> bool {
    index > current
}

/// 在途排队语义：目的地与在途相同则清队列（否则动画完成后会回放同一页），
/// 否则记新目的地。
pub fn stack_queue_pending(anim_target: usize, index: usize) -> Option<usize> {
    if index == anim_target {
        None
    } else {
        Some(index)
    }
}

/// 单层页面的滑动轨道（容器尺寸的分数域）。
///
/// **实机判例（T19）**：`left/top` 负分数（如 −100%→0 的进场）静默不渲染
/// ——反向位移一律用对边锚表达（right/bottom 承担出向位移），分数全程
/// ∈ [0,1]：
/// - 前进：离场页锚 `right/bottom` 0 → 1（盒左/上移出）、进场页锚
///   `left/top` 1 → 0（自右/下入）；
/// - 后退：离场页锚 `left/top` 0 → 1（右/下移出）、进场页锚
///   `right/bottom` 1 → 0（自左/上入）。
///
/// 净位移与 Qt currentEnd/nextStart 直译一致（同向等速两页滑动）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StackEdge {
    /// `left`（水平）/ `top`（垂直）。
    Leading,
    /// `right`（水平）/ `bottom`（垂直）。
    Trailing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StackLayerTrack {
    /// 位移锚定的边（水平：Leading=left/Trailing=right；垂直：top/bottom）。
    pub edge: StackEdge,
    /// 起点分数。
    pub start: f32,
    /// 终点分数。
    pub end: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StackTracks {
    /// 离场页轨道。
    pub from: StackLayerTrack,
    /// 进场页轨道。
    pub to: StackLayerTrack,
}

/// 按滑动方向取两层页面的（锚边 + start/end 分数）轨道。
pub fn stack_layer_tracks(forward: bool) -> StackTracks {
    if forward {
        StackTracks {
            from: StackLayerTrack { edge: StackEdge::Trailing, start: 0.0, end: 1.0 },
            to: StackLayerTrack { edge: StackEdge::Leading, start: 1.0, end: 0.0 },
        }
    } else {
        StackTracks {
            from: StackLayerTrack { edge: StackEdge::Leading, start: 0.0, end: 1.0 },
            to: StackLayerTrack { edge: StackEdge::Trailing, start: 1.0, end: 0.0 },
        }
    }
}

/// 轨道插值：t ∈ [0,1]（渲染端已过缓动；此处防御性钳制）。
pub fn stack_layer_offset(start: f32, end: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    start + (end - start) * t
}

/// 页数收缩后的钳位（`count == 0` → 0）。
pub fn stack_clamp_index(current: usize, count: usize) -> usize {
    if count == 0 {
        0
    } else {
        current.min(count - 1)
    }
}

// ---------------------------------------------------------------------------
// 状态（调用方持有；Qt ExStackedWidget 的滑动模型）
// ---------------------------------------------------------------------------

/// 一次滑动动画的在途描述。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackSlide {
    /// 离场页。
    pub from: usize,
    /// 进场页。
    pub to: usize,
    /// `index > current`（水平向左/垂直向上）。
    pub forward: bool,
    /// 动画代次（with_animation 换 key 重播）。
    pub epoch: u64,
}

/// StackWidget 状态（`currentChanged` 在动画完成时点回调）。
#[derive(Clone)]
pub struct StackWidgetState {
    /// 当前页（Qt currentIndex——滑动期间保持旧值，finish 时才指向目标）。
    pub current: usize,
    /// 垂直模式（`m_verticalMode`）。
    pub vertical: bool,
    /// 切换时长 ms（`m_duration`；0 = 直接切换）。
    pub duration_ms: u64,
    /// currentChanged 回调（finish/snap 时点；Qt 信号语义）。
    pub on_current_change: Option<Rc<dyn Fn(usize, &mut Context<Self>)>>,
    pub(crate) anim: Option<StackSlide>,
    pub(crate) pending: Option<usize>,
    pub(crate) count: usize,
    pub(crate) epoch: u64,
}

impl StackWidgetState {
    pub fn new() -> Self {
        Self {
            current: 0,
            vertical: false,
            duration_ms: STACK_DEFAULT_DURATION_MS,
            on_current_change: None,
            anim: None,
            pending: None,
            count: 0,
            epoch: 0,
        }
    }

    /// 垂直模式开关（`setVerticalMode`）；返回是否变化（调用方重绘）。
    pub fn set_vertical_mode(&mut self, vertical: bool) -> bool {
        if self.vertical == vertical {
            return false;
        }
        self.vertical = vertical;
        true
    }

    pub fn vertical_mode(&self) -> bool {
        self.vertical
    }

    /// 切换时长（`setSpeed`；Qt `qMax(0, duration)`，usize 恒 ≥0）。
    pub fn set_speed(&mut self, duration_ms: u64) {
        self.duration_ms = duration_ms;
    }

    pub fn speed(&self) -> u64 {
        self.duration_ms
    }

    pub fn current_index(&self) -> usize {
        self.current
    }

    /// 渲染期页数回写（Qt addWidget/count 的 gpui 等价——页面为每帧新建
    /// 元素，页数真值在渲染端）。页数变化时取消在途动画/队列并钳位
    /// （removeWidget 语义近似，在案）。
    pub fn sync_page_count(&mut self, count: usize, cx: &mut Context<Self>) {
        if self.count == count {
            return;
        }
        self.count = count;
        let mut changed = self.anim.take().is_some();
        changed |= self.pending.take().is_some();
        let clamped = stack_clamp_index(self.current, count);
        if clamped != self.current {
            self.current = clamped;
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    /// 切换到指定页（`setCurrentIndex` / `slideToIndex` 直译）。
    ///
    /// 返回 currentChanged 是否已在本调用内发出（仅 Snap 路径即时发出；
    /// Slide 路径由 finish 定时器在动画完成时点发出）。
    pub fn set_current_index(&mut self, index: usize, cx: &mut Context<Self>) -> bool {
        let duration = effective_ms(self.duration_ms, cx);
        let action = stack_slide_action(
            index,
            self.current,
            self.anim.as_ref().map(|a| a.to),
            duration,
            self.count,
        );
        self.apply_action(action, index, duration, cx)
    }

    fn apply_action(
        &mut self,
        action: StackAction,
        index: usize,
        duration_ms: u64,
        cx: &mut Context<Self>,
    ) -> bool {
        match action {
            StackAction::Ignore | StackAction::Noop => false,
            StackAction::Queue(pending) => {
                self.pending = pending;
                false
            }
            StackAction::Snap => {
                self.current = index;
                cx.notify();
                self.emit_change(cx);
                true
            }
            StackAction::Slide { forward } => {
                self.start_slide(index, forward, duration_ms, cx);
                false
            }
        }
    }

    fn start_slide(&mut self, index: usize, forward: bool, duration_ms: u64, cx: &mut Context<Self>) {
        self.epoch += 1;
        self.anim = Some(StackSlide {
            from: self.current,
            to: index,
            forward,
            epoch: self.epoch,
        });
        cx.notify();
        // finishAnimation 由 QParallelAnimationGroup::finished 触发——gpui
        // 无动画完成回调，以一次性定时器近似（toolbar showMessage 先例）。
        let epoch = self.epoch;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(duration_ms))
                .await;
            let _ = this.update(cx, |s, cx| s.finish(epoch, cx));
        })
        .detach();
    }

    /// 滑动完成（finishAnimation 直译）：current = 目标 → 发 currentChanged
    /// → 处理排队目的地（≠ 当前则继续滑动）。
    ///
    /// `epoch` 守卫：新滑动启动会自增代次，旧定时器过期作废（Qt group 停止
    /// 等价；实际上排队语义下 finish 前 anim 不变，守卫只为防御）。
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

        let pending = self.pending.take();
        if let Some(index) = pending {
            if index != self.current {
                let duration = effective_ms(self.duration_ms, cx);
                let action = stack_slide_action(
                    index,
                    self.current,
                    self.anim.as_ref().map(|a| a.to),
                    duration,
                    self.count,
                );
                self.apply_action(action, index, duration, cx);
            }
        }
    }

    /// currentChanged 派发。
    ///
    /// **必须经 executor 下一拍派发**（不能同步调用）：典型用法是调用方在
    /// Gallery/视图实体的 update 栈内触发 `set_current_index`，Snap 路径
    /// 若同步回调 `on_current_change`（回调里再 update 视图实体）= 嵌套
    /// 更新同一实体，gpui 直接 panic（T19 实机：速度 0 demo 点「下一页」
    /// 即崩）。Slide 路径本就由定时器异步 finish，无此问题。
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

impl Default for StackWidgetState {
    /// 与 [`Self::new`] 一致（derive(Default) 会给 `duration_ms = 0` 的
    /// 直接切换语义，故手写——Qt 缺省 250ms 是真值）。
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// 元素
// ---------------------------------------------------------------------------

/// 带滑动切换动画的页面堆叠容器（ExStackedWidget 呈现层）。
///
/// 页面为每帧新建的 `Vec<AnyElement>`（AnyElement 非 Clone 判例）；动画期
/// 渲染离场/进场两层（绝对定位 + 分数域位移，`overflow_hidden` 裁剪），
/// 静止期只渲染当前页（QStackedWidget 单页可见语义）。
#[derive(gpui_kit::IntoElement)]
pub struct StackWidget {
    id: ElementId,
    state: Entity<StackWidgetState>,
    pages: Vec<AnyElement>,
    on_current_change: Option<Rc<dyn Fn(usize, &mut Context<StackWidgetState>)>>,
}

impl StackWidget {
    /// `id` 在当前视图内必须唯一（动画代次按 id+epoch 键控）。
    pub fn new(
        id: impl Into<ElementId>,
        state: &Entity<StackWidgetState>,
        pages: Vec<AnyElement>,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            pages,
            on_current_change: None,
        }
    }

    /// currentChanged（动画完成/直接切换时点；Qt 信号语义）。
    pub fn on_current_change(
        mut self,
        handler: impl Fn(usize, &mut Context<StackWidgetState>) + 'static,
    ) -> Self {
        self.on_current_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for StackWidget {
    fn render(mut self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        // 页数回写 + 回调注册（Presence 渲染期 state.update 先例）。
        let mut pages = std::mem::take(&mut self.pages);
        let on_change = self.on_current_change.take();
        self.state.update(cx, |s, _cx| {
            s.on_current_change = on_change;
        });
        self.state.update(cx, |s, cx| s.sync_page_count(pages.len(), cx));
        let mut state = self.state.read(cx).clone();
        let p = cx.dtk_palette().clone();

        let mut container = div()
            .relative()
            .w_full()
            .h_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            // addWidget → setBackgroundRole(QPalette::Base)：容器底 = Base。
            .bg(p.base().to_hsla());

        if pages.is_empty() {
            return container.into_any_element();
        }
        state.current = state.current.min(pages.len() - 1);

        // AnyElement 非 Default/Clone：按序号取出（swap 到尾部再 pop，
        // 先取大下标避免互相干扰）。
        fn take_page(pages: &mut Vec<AnyElement>, idx: usize) -> AnyElement {
            let last = pages.len() - 1;
            pages.swap(idx, last);
            pages.pop().expect("idx < len 已由调用方保证")
        }

        let page_layer = |page: AnyElement, edge: StackEdge, vertical: bool| {
            let layer = div().absolute().w_full().h_full().overflow_hidden();
            match (edge, vertical) {
                (StackEdge::Leading, false) => layer.top_0().left_0(),
                (StackEdge::Trailing, false) => layer.top_0().right_0(),
                (StackEdge::Leading, true) => layer.left_0().top_0(),
                (StackEdge::Trailing, true) => layer.left_0().bottom_0(),
            }
            .child(page)
        };

        // 单层动画包装（with_animation 每帧按进度改写锚边偏移；两层的
        // key 同帧新建 = 同帧起播，视觉同步，T16 判例）。
        let animated_layer = |page: AnyElement,
                              track: StackLayerTrack,
                              vertical: bool,
                              key: SharedString,
                              duration: u64| {
            page_layer(page, track.edge, vertical)
                .with_animation(
                    child_id(&self.id, key),
                    Animation::new(Duration::from_millis(duration))
                        .with_easing(ease_out_cubic),
                    move |el, t| {
                        let f = stack_layer_offset(track.start, track.end, t);
                        match (track.edge, vertical) {
                            (StackEdge::Leading, false) => el.left(relative(f)),
                            (StackEdge::Trailing, false) => el.right(relative(f)),
                            (StackEdge::Leading, true) => el.top(relative(f)),
                            (StackEdge::Trailing, true) => el.bottom(relative(f)),
                        }
                    },
                )
                .into_any_element()
        };

        if let Some(anim) = state.anim.filter(|a| a.from < pages.len() && a.to < pages.len()) {
            // 滑动期：离场/进场两层并存（Qt 双 QLabel 快照直译——gpui 侧为
            // 真实页面元素位移，快照冻结效果不复刻，在案）。
            let tracks = stack_layer_tracks(anim.forward);
            let vertical = state.vertical;
            let duration = state.duration_ms.max(1);
            let (hi, lo) = if anim.from > anim.to {
                (anim.from, anim.to)
            } else {
                (anim.to, anim.from)
            };
            let hi_page = take_page(&mut pages, hi);
            let lo_page = take_page(&mut pages, lo);
            let (from_page, to_page) = if anim.from > anim.to {
                (hi_page, lo_page)
            } else {
                (lo_page, hi_page)
            };
            let from_layer = animated_layer(
                from_page,
                tracks.from,
                vertical,
                SharedString::from(format!("from-{}", anim.epoch)),
                duration,
            );
            let to_layer = animated_layer(
                to_page,
                tracks.to,
                vertical,
                SharedString::from(format!("to-{}", anim.epoch)),
                duration,
            );
            container = container.child(from_layer).child(to_layer);
        } else {
            // 静止期：只渲染当前页。
            let current = state.current;
            let page = take_page(&mut pages, current);
            container = container.child(page_layer(page, StackEdge::Leading, state.vertical));
        }
        container.into_any_element()
    }
}

// ---------------------------------------------------------------------------
// 单测（决策表 / 轨道几何 / 钳位）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slide_action_decision_table() {
        let act = |index, current, target, dur, count| {
            stack_slide_action(index, current, target, dur, count)
        };
        // 越界
        assert_eq!(act(3, 0, None, 250, 3), StackAction::Ignore);
        // 在途排队：不同目的地入队，相同目的地清队列
        assert_eq!(
            act(2, 0, Some(1), 250, 4),
            StackAction::Queue(Some(2)),
            "在途中点别的页 = 排队"
        );
        assert_eq!(
            act(1, 0, Some(1), 250, 4),
            StackAction::Queue(None),
            "在途中重复点目标页 = 清队列（不回放）"
        );
        // 同页早退
        assert_eq!(act(1, 1, None, 250, 4), StackAction::Noop);
        // 零时长直接切换
        assert_eq!(act(2, 1, None, 0, 4), StackAction::Snap);
        // 正常滑动 + 方向
        assert_eq!(act(2, 1, None, 250, 4), StackAction::Slide { forward: true });
        assert_eq!(
            act(0, 1, None, 250, 4),
            StackAction::Slide { forward: false }
        );
    }

    #[test]
    fn layer_tracks_match_qt_slide_geometry() {
        // 前进：离场页锚 right 0 → 1（盒左移出），进场页锚 left 1 → 0（右入）
        let f = stack_layer_tracks(true);
        assert_eq!(f.from.edge, StackEdge::Trailing);
        assert_eq!((f.from.start, f.from.end), (0.0, 1.0));
        assert_eq!(f.to.edge, StackEdge::Leading);
        assert_eq!((f.to.start, f.to.end), (1.0, 0.0));
        // 后退镜像：离场页锚 left（右移出），进场页锚 right（自左入）
        let b = stack_layer_tracks(false);
        assert_eq!(b.from.edge, StackEdge::Leading);
        assert_eq!((b.from.start, b.from.end), (0.0, 1.0));
        assert_eq!(b.to.edge, StackEdge::Trailing);
        assert_eq!((b.to.start, b.to.end), (1.0, 0.0));
    }

    #[test]
    fn layer_tracks_stay_in_unit_interval() {
        // 负分数静默不渲染判例（T19 实机）：轨道分数必须全程 ∈ [0,1]
        for forward in [true, false] {
            let t = stack_layer_tracks(forward);
            for layer in [t.from, t.to] {
                assert!((0.0..=1.0).contains(&layer.start));
                assert!((0.0..=1.0).contains(&layer.end));
            }
        }
    }

    #[test]
    fn layer_offset_interpolates_and_clamps() {
        assert_eq!(stack_layer_offset(0.0, 1.0, 0.0), 0.0);
        assert!((stack_layer_offset(0.0, 1.0, 0.5) - 0.5).abs() < 1e-6);
        assert_eq!(stack_layer_offset(0.0, 1.0, 1.0), 1.0);
        assert!((stack_layer_offset(1.0, 0.0, 0.5) - 0.5).abs() < 1e-6);
        // 越界钳制
        assert_eq!(stack_layer_offset(0.0, 1.0, 2.0), 1.0);
        assert_eq!(stack_layer_offset(0.0, 1.0, -1.0), 0.0);
        // 单调
        let mut prev = f32::MIN;
        for i in 0..=100 {
            let v = stack_layer_offset(0.0, 1.0, i as f32 / 100.0);
            assert!(v >= prev, "layer_offset 非单调：{v} < {prev}");
            prev = v;
        }
    }

    #[test]
    fn forward_direction_is_index_gt_current() {
        assert!(stack_is_forward(0, 1));
        assert!(stack_is_forward(2, 5));
        assert!(!stack_is_forward(3, 1));
        assert!(!stack_is_forward(1, 0));
    }

    #[test]
    fn queue_pending_semantics() {
        assert_eq!(stack_queue_pending(1, 2), Some(2));
        assert_eq!(stack_queue_pending(1, 0), Some(0));
        assert_eq!(stack_queue_pending(1, 1), None, "同目的地清队列");
    }

    #[test]
    fn clamp_index_handles_shrink_and_empty() {
        assert_eq!(stack_clamp_index(0, 0), 0);
        assert_eq!(stack_clamp_index(2, 3), 2);
        assert_eq!(stack_clamp_index(5, 3), 2);
    }

    #[test]
    fn default_state_matches_qt_defaults() {
        let s = StackWidgetState::new();
        assert_eq!(s.current_index(), 0);
        assert!(!s.vertical_mode(), "缺省水平模式");
        assert_eq!(s.speed(), STACK_DEFAULT_DURATION_MS);
        assert_eq!(STACK_DEFAULT_DURATION_MS, 250, "ExStackedWidget 缺省 250ms");
    }
}
