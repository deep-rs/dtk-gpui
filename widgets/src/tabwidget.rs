//! Fluent ExTabWidget（T20/B22，DTK QTabWidget 语义直译）——TabBar +
//! StackWidget 组合容器（QTabWidget 子类，页面切换带滑动动画）。
//!
//! 真值来源：参照克隆 `ExWidgets/controls/extabwidget.{h,cpp}`（master @
//! 616cb092，2026-12-09；QTabWidget 子类 + 双 QPixmap overlay 滑动，源码即
//! 真值，fluentui3style.cpp 零 TabWidget 覆写，无需探针）。容器组装与窗格
//! 框取 Qt 基类/DTK 风格链真值（本仓 Qt 5.15 源码树 qtabwidget.cpp +
//! qcommonstyle.cpp；chameleon chameleonstyle.cpp/common.h；dstyle.cpp），
//! 无需探针。
//!
//! 规格（extabwidget.cpp 直译；**与 ExStackedWidget 的关键差异**）：
//! - **真栈即时切换**：QTabWidget 的 currentChanged 在 setCurrentIndex 时点
//!   即发出（页面已切换），滑动动画只是盖在真件上的双 QPixmap overlay 视效
//!   ——gpui 侧 current 即刻生效 + currentChanged 即刻回调（T19 StackWidget
//!   则是动画完成时点才切换/回调，两者真值不同源）。
//! - **中断 = 中止起新**：在途动画中再次切换 → 先 `finishAnimation()`（中止
//!   在途 overlay、视觉定格其目标）→ 以该目标为新起点滑向新页；**无排队**
//!   （ExStackedWidget 是排队补播、不 snap 在途——决策两分支语义相反）。
//! - **方向/时长**：缺省水平 250ms OutCubic；`setVerticalMode`/`setSpeed`
//!   语义同 T19；`forward = index > 起点`（起点 = 在途目标或旧页）；水平
//!   前进 = 当前页左出、新页右入；垂直前进 = 上出下入（同页早退、越界
//!   忽略、零时长直切三分支亦同 T19 决策表）。
//! - **几何**：滑动轨道与 T19 `stack_layer_tracks` 同轨（直接复用，净位移
//!   与 currentEnd/nextStart 直译一致）。
//! - **窗格框**（QTabWidget 基类，非 documentMode）：内容窗格 =
//!   `PE_FrameTabWidget`（chameleon 直译：`QPalette::Window` 底 +
//!   `QPalette::Dark` 1px 框，`PM_DefaultFrameWidth` = 1 取 dstyle）；
//!   页面区 = 窗格内缩 2（qcommonstyle `SE_TabWidgetTabContents` 的
//!   `r.adjust(2, 2, -2, -2)`，lineWidth > 0 生效）；窗格顶 = 标签条底
//!   （chameleon `PM_TabBarBaseOverlap` = 0，无重叠）。
//!
//! 与 Qt 的差异（在案）：QPixmap 快照冻结不复刻（两层真实页面元素逐帧
//! 重渲染，T19 同口径）；`setAnimation(QEasingCurve::Type)` 不建模（固定
//! 缺省 OutCubic，with_animation 纯函数缓动）；动态 addTab/removeTab 与
//! 页面联动不建模（页面为每帧新建 `AnyElement`，页数真值 = 渲染端
//! `sync_page_count`，标签数与页数由调用方保持一致）；tabPosition 仅
//! North（South/West/East 与竖排文本不在 T3 TabBar 能力内）；关闭钮/
//! 添加钮/拖拽重排是 DTabBar 附加能力，容器场景缺省关闭（QTabWidget 基类
//! movable = false / tabsClosable = false）。

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{div, px, AnyElement, App, Context, ElementId, Entity, RenderOnce, Window};
use theme::ActiveDtkTheme;
use theme::palette::{ColorGroup, Role};

use crate::buttons::child_id;
use crate::motion::effective_ms;
use crate::stackedwidget::{
    StackSlide, StackWidget, StackWidgetState, STACK_DEFAULT_DURATION_MS,
};
use crate::tabbar::{TabBar, TabBarState, TabBarStyle, TabItem};

// ---------------------------------------------------------------------------
// 规格常量（窗格框几何）
// ---------------------------------------------------------------------------

/// 缺省切换时长（`m_duration{ 250 }`，extabwidget.h；与 T19 同值）。
pub const TABWIDGET_DEFAULT_DURATION_MS: u64 = STACK_DEFAULT_DURATION_MS;

/// 窗格框宽（dstyle.cpp `PM_DefaultFrameWidth` = 1）。
pub const TABWIDGET_FRAME_WIDTH: f64 = 1.0;

/// 页面区内缩（qcommonstyle `SE_TabWidgetTabContents`：lineWidth > 0 时
/// `r.adjust(2, 2, -2, -2)`）。
pub const TABWIDGET_CONTENTS_INSET: f64 = 2.0;

// ---------------------------------------------------------------------------
// 纯函数（决策表）
// ---------------------------------------------------------------------------

/// 切换决策（extabwidget.cpp onCurrentChanged 分支直译）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabSlideAction {
    /// 越界（`index < 0 || index >= count()`——QTabWidget setCurrentIndex
    /// 越界忽略，QTabBar 无此页）。
    Ignore,
    /// 无动画直切：同页早退（`m_lastIndex == index`）或 `m_duration <= 0`
    /// （含 reduce_motion 归零——motion 契约「落终态」）。
    Static,
    /// 启动滑动（`forward = index > 起点`；起点 = 在途目标或旧页——在途
    /// 中止后以其目标为新起点）。
    Slide { forward: bool },
}

/// 切换决策表：给定目的地、当前页（= 在途目标，真栈即时切换语义）、
/// 有效时长与页数，返回应执行的动作。
///
/// `duration_ms` 传**有效时长**（调用方先过 [`crate::motion::effective_ms`]）。
pub fn tab_slide_action(
    index: usize,
    current: usize,
    duration_ms: u64,
    count: usize,
) -> TabSlideAction {
    if index >= count {
        return TabSlideAction::Ignore;
    }
    if current == index || duration_ms == 0 {
        return TabSlideAction::Static;
    }
    TabSlideAction::Slide {
        forward: index > current,
    }
}

// ---------------------------------------------------------------------------
// 状态（调用方持有；bar/stack 子状态实体由调用方或 [`Self::with_tabs`] 建）
// ---------------------------------------------------------------------------

/// TabWidget 状态：标签条（T3/T18 TabBarState）+ 页面堆叠（T19
/// StackWidgetState 载体）两真值源的组合，切换语义按 extabwidget（真栈
/// 即时切换 + 在途中止起新，见模块文档）。
///
/// `stack` 的滑动字段（anim/epoch/count）由本状态直接驱动：StackWidget
/// 元素只负责双层滑动渲染与页数回写（`sync_page_count`），不经过它自己的
/// 排队式 `set_current_index`（那是 ExStackedWidget 语义，与 TabWidget 的
/// 「中止起新」不同源）。
#[derive(Clone)]
pub struct TabWidgetState {
    /// 标签条状态（tabs/selected 真值；TabBar 元素渲染）。
    pub bar: Entity<TabBarState>,
    /// 页面堆叠状态（current/anim/epoch 真值；StackWidget 元素渲染）。
    pub stack: Entity<StackWidgetState>,
    /// currentChanged 回调（setCurrentIndex 时点即刻；Qt 信号语义，异步派发）。
    pub on_current_change: Option<Rc<dyn Fn(usize, &mut Context<Self>)>>,
}

impl TabWidgetState {
    pub fn new(bar: Entity<TabBarState>, stack: Entity<StackWidgetState>) -> Self {
        Self {
            bar,
            stack,
            on_current_change: None,
        }
    }

    /// 带初始标签创建（QTabWidget::addTab 等价：标签条与页面堆叠同源建）；
    /// 页面元素仍由调用方随帧提供。
    pub fn with_tabs(tabs: Vec<TabItem>, cx: &mut App) -> Self {
        Self::new(
            cx.new(|_| TabBarState::new(tabs)),
            cx.new(|_| StackWidgetState::new()),
        )
    }

    /// 当前页（QTabWidget currentIndex；真栈即时切换 = 滑动期间已是目标页）。
    pub fn current_index(&self, cx: &App) -> usize {
        self.stack.read(cx).current
    }

    /// 垂直模式开关（`setVerticalMode` 直译；返回是否变化）。
    pub fn set_vertical_mode(&self, vertical: bool, cx: &mut Context<Self>) -> bool {
        self.stack.update(cx, |s, cx| {
            let changed = s.set_vertical_mode(vertical);
            if changed {
                cx.notify();
            }
            changed
        })
    }

    pub fn vertical_mode(&self, cx: &App) -> bool {
        self.stack.read(cx).vertical
    }

    /// 切换时长（`setSpeed` 直译；0 = 直接切换）。
    pub fn set_speed(&self, duration_ms: u64, cx: &mut Context<Self>) {
        self.stack.update(cx, |s, _| s.set_speed(duration_ms));
    }

    pub fn speed(&self, cx: &App) -> u64 {
        self.stack.read(cx).speed()
    }

    /// 切换到指定页（QTabWidget::setCurrentIndex + ExTabWidget onCurrentChanged
    /// 合并直译）。返回页面是否切换（切换则 currentChanged 异步回调）。
    ///
    /// 语义（见 [`tab_slide_action`]）：真栈即时切换（current 即刻生效）+
    /// 在途中止起新（finishAnimation → 以其目标为新起点，无排队）。
    pub fn set_current_index(&mut self, index: usize, cx: &mut Context<Self>) -> bool {
        let (current, duration, count) = {
            let s = self.stack.read(cx);
            (
                s.current,
                effective_ms(s.duration_ms, cx),
                s.count,
            )
        };
        match tab_slide_action(index, current, duration, count) {
            TabSlideAction::Ignore => false,
            TabSlideAction::Static => {
                // finishAnimation（在途则中止）+ 直切。同页早退不回调。
                let changed = current != index;
                self.stack.update(cx, |s, cx| {
                    s.anim = None;
                    s.pending = None;
                    s.current = index;
                    cx.notify();
                });
                self.sync_bar(index, cx);
                if changed {
                    self.emit_change(cx);
                }
                changed
            }
            TabSlideAction::Slide { forward } => {
                // 中止在途（epoch 自增使旧定时器作废）→ 以当前页（= 在途
                // 目标）为新起点滑向 index。
                let duration = duration.max(1);
                self.stack.update(cx, |s, cx| {
                    s.epoch += 1;
                    let epoch = s.epoch;
                    s.anim = Some(StackSlide {
                        from: s.current,
                        to: index,
                        forward,
                        epoch,
                    });
                    s.current = index;
                    cx.notify();
                    // finishAnimation：gpui 无动画完成回调，一次性定时器近似
                    // （T19/T12 先例）；epoch 守卫过期定时器（在途中止起新）。
                    let stack = cx.entity();
                    cx.spawn(async move |_, cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(duration))
                            .await;
                        let _ = stack.update(cx, |s, cx| {
                            if s.anim.map(|a| a.epoch) == Some(epoch) {
                                s.anim = None;
                                cx.notify();
                            }
                        });
                    })
                    .detach();
                });
                self.sync_bar(index, cx);
                self.emit_change(cx);
                true
            }
        }
    }

    /// 标签条选中同步（QTabBar 与 QTabWidget 同下标真值；越界由
    /// TabBarState::select 静默忽略——标签/页数由调用方保持一致）。
    fn sync_bar(&self, index: usize, cx: &mut Context<Self>) {
        self.bar.update(cx, |b, cx| {
            if b.select(index) {
                cx.notify();
            }
        });
    }

    /// currentChanged 派发。
    ///
    /// **必须经 executor 下一拍派发**（T19 判例②）：典型用法是调用方在
    /// 视图实体 update 栈内触发 `set_current_index`，回调若再 update 同一
    /// 视图实体 = 嵌套更新 panic；组件侧兜底异步派发。
    fn emit_change(&self, cx: &mut Context<Self>) {
        if self.on_current_change.is_some() {
            let current = self.stack.read(cx).current;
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

/// 带滑动切换动画的标签页容器（ExTabWidget 呈现层）：顶部标签条 + 底部
/// 内容窗格（Window 底 + Dark 1px 框 + 页面区内缩 2）。
///
/// 页面为每帧新建的 `Vec<AnyElement>`；滑动期由 StackWidget 渲染离场/进场
/// 两层（T19 同轨），静止期单层当前页。
#[derive(gpui_kit::IntoElement)]
pub struct TabWidget {
    id: ElementId,
    state: Entity<TabWidgetState>,
    pages: Vec<AnyElement>,
    /// 标签条呈现样式（缺省 Dtk = DTabBar 观感；Fluent 档点击即选中，
    /// 与容器切换语义天然匹配）。
    bar_style: TabBarStyle,
    on_current_change: Option<Rc<dyn Fn(usize, &mut Context<TabWidgetState>)>>,
}

impl TabWidget {
    /// `id` 在当前视图内必须唯一（滑动动画代次按 id+epoch 键控）。
    pub fn new(
        id: impl Into<ElementId>,
        state: &Entity<TabWidgetState>,
        pages: Vec<AnyElement>,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            pages,
            bar_style: TabBarStyle::Dtk,
            on_current_change: None,
        }
    }

    /// 标签条呈现样式（T3 九样式透传；缺省 [`TabBarStyle::Dtk`]）。
    pub fn bar_style(mut self, style: TabBarStyle) -> Self {
        self.bar_style = style;
        self
    }

    /// currentChanged（setCurrentIndex 时点，异步派发；Qt 信号语义）。
    pub fn on_current_change(
        mut self,
        handler: impl Fn(usize, &mut Context<TabWidgetState>) + 'static,
    ) -> Self {
        self.on_current_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for TabWidget {
    fn render(mut self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pages = std::mem::take(&mut self.pages);
        let on_change = self.on_current_change.take();
        let id = self.id.clone();
        let (bar_entity, stack_entity) = self.state.update(cx, |s, _cx| {
            s.on_current_change = on_change;
            (s.bar.clone(), s.stack.clone())
        });
        let p = cx.dtk_palette().clone();

        // 标签条：QTabWidget 基类语义——无添加钮、不可关/不可拖（见差异区）；
        // 点击即经容器状态切换（中止起新滑动）。
        let tab_state = self.state.clone();
        let bar = TabBar::new(child_id(&id, "bar"), &bar_entity)
            .style(self.bar_style)
            .add_button(false)
            .on_change(move |index: &usize, _window, cx| {
                tab_state.update(cx, |s, cx| {
                    s.set_current_index(*index, cx);
                });
            });

        let stack = StackWidget::new(child_id(&id, "stack"), &stack_entity, pages);

        div()
            .flex()
            .flex_col()
            .w_full()
            .h_full()
            .min_w_0()
            .min_h_0()
            .child(bar)
            // 内容窗格：PE_FrameTabWidget（chameleon）= Window 底 + Dark 1px
            // 框；页面区 = 窗格内缩 2（边框 1 内 + 1 衬距）。窗格顶 = 标签
            // 条底（PM_TabBarBaseOverlap = 0）。
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .bg(p.window().to_hsla())
                    .border_1()
                    .border_color(p.q(ColorGroup::Normal, Role::Dark).to_hsla())
                    .p(px(TABWIDGET_FRAME_WIDTH as f32))
                    .child(stack),
            )
    }
}

// ---------------------------------------------------------------------------
// 单测（决策表 / 常量）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stackedwidget::{
        stack_layer_offset, stack_layer_tracks, StackEdge, StackLayerTrack,
    };

    #[test]
    fn slide_action_decision_table() {
        let act = |index, current, dur, count| tab_slide_action(index, current, dur, count);
        // 越界忽略
        assert_eq!(act(3, 0, 250, 3), TabSlideAction::Ignore);
        assert_eq!(act(0, 0, 250, 0), TabSlideAction::Ignore, "空容器恒忽略");
        // 同页早退（含点击在途目标页 = 中止定格）
        assert_eq!(act(1, 1, 250, 4), TabSlideAction::Static);
        // 零时长直切
        assert_eq!(act(2, 1, 0, 4), TabSlideAction::Static);
        // 正常滑动 + 方向（forward = index > current）
        assert_eq!(act(2, 1, 250, 4), TabSlideAction::Slide { forward: true });
        assert_eq!(act(0, 1, 250, 4), TabSlideAction::Slide { forward: false });
    }

    #[test]
    fn interruption_restarts_from_current_no_queue() {
        // TabWidget 决策只看 current（真栈即时切换，current = 在途目标）：
        // 在途 0→1 时再点 2 = 中止起新（1→2 前进），与 T19 的 Queue 分支
        // 语义相反。
        let in_flight_current = 1;
        assert_eq!(
            tab_slide_action(2, in_flight_current, 250, 4),
            TabSlideAction::Slide { forward: true }
        );
        // 点击在途目标 = Static（中止定格）
        assert_eq!(
            tab_slide_action(1, in_flight_current, 250, 4),
            TabSlideAction::Static
        );
        // 无 pending/Queue 概念可言：同参重入决策一致
        assert_eq!(
            tab_slide_action(2, in_flight_current, 250, 4),
            tab_slide_action(2, in_flight_current, 250, 4)
        );
    }

    #[test]
    fn duration_and_speed_defaults_match_qt() {
        assert_eq!(TABWIDGET_DEFAULT_DURATION_MS, 250, "extabwidget.h 缺省 250ms");
        let s = StackWidgetState::new();
        assert_eq!(s.speed(), TABWIDGET_DEFAULT_DURATION_MS);
        assert!(!s.vertical_mode(), "缺省水平模式");
    }

    #[test]
    fn pane_geometry_constants_match_style_chain() {
        // dstyle PM_DefaultFrameWidth = 1；qcommonstyle SE_TabWidgetTabContents
        // adjust(2,2,-2,-2)（lineWidth > 0）；chameleon PM_TabBarBaseOverlap = 0
        //（窗格顶 = 标签条底，单测锚留档）。
        assert_eq!(TABWIDGET_FRAME_WIDTH, 1.0);
        assert_eq!(TABWIDGET_CONTENTS_INSET, 2.0);
    }

    #[test]
    fn slide_tracks_reuse_stack_geometry() {
        // 复用 T19 轨道：净位移与 extabwidget currentEnd/nextStart 直译一致
        // （水平前进 = 当前页左出 right 0→1、新页右入 left 1→0）。
        let f = stack_layer_tracks(true);
        assert_eq!(f.from.edge, StackEdge::Trailing);
        assert_eq!(f.to.edge, StackEdge::Leading);
        assert!((stack_layer_offset(f.to.start, f.to.end, 0.0) - 1.0).abs() < 1e-6);
        assert!((stack_layer_offset(f.to.start, f.to.end, 1.0)).abs() < 1e-6);
        let b = stack_layer_tracks(false);
        assert_eq!(b.from.edge, StackEdge::Leading);
        assert_eq!(b.to.edge, StackEdge::Trailing);
        // 轨道分数全程 ∈ [0,1]（负分数静默不渲染判例，T19）
        for forward in [true, false] {
            let t = stack_layer_tracks(forward);
            for layer in [t.from, t.to] {
                let StackLayerTrack { start, end, .. } = layer;
                assert!((0.0..=1.0).contains(&start));
                assert!((0.0..=1.0).contains(&end));
            }
        }
    }
}
