//! DTK 菜单族（T1/A1）——通用弹出菜单 + MenuBar 的 GPUI 版本。
//!
//! 组成：
//! - [`PopupMenu`] / [`PopupMenuItem`]：gpui-kit component 的弹出菜单实体
//!   （条目/子菜单/键盘导航/快捷键提示/a11y/滚动），经 `theme::theme_json`
//!   桥接的 DTK 调色板自动着色（popover.background=Base、accent=ItemBackground
//!   为菜单项 hover 底、radius=PM_FrameRadius 6/8）。本模块只做呈现层封装，
//!   不 fork 上游。
//! - [`ContextMenuArea`]：右键弹出（光标处）；[`DropdownMenuArea`]：点击在
//!   触发器下方开合；[`MenuBar`]：菜单栏（标题行 + 打开的菜单锚在标题下方，
//!   打开时悬停其它标题直接切换，Qt QMenuBar 语义）。
//! - **400ms 揭示动效**：Fluent 参照 `menupopupanimation_p.cpp`
//!   （`MenuPopupAnimatorImpl::m_duration = 400`，QEasingCurve::OutCubic）：
//!   快照从锚边外侧滑入 + 遮罩从锚边揭开。等价 gpui 实现：`overflow_hidden`
//!   容器高度按 OutCubic 0→full 生长，菜单内容 absolute 贴住**生长边**
//!   （向下开贴 bottom、向上开贴 top），两者合成即"内容随揭开边缘滑入"，
//!   与 Fluent 的遮罩数学逐帧一致（见
//!   `menu_reveal_growth_edge_pins_leading_row_like_fluent` 单测推导）。
//!   收起不播动画（Fluent：QMenu Hide 只恢复真实绘制）；reduce_motion 由
//!   gpui 动画层直接落终态（`docs/motion.md` 契约）。
//!
//! 菜单面板几何沿用上游（项高 1.625rem、内边距 p_1 等）+ DTK 调色板；
//! MenuBar 几何取 Fluent `CE_MenuBarItem`（CT_MenuBarItem itemHeight 32、
//! 文本 hPadding 11、高亮水平内缩 MenuBarItemHorizontalInset 5、高亮圆角
//! secondLevelRoundingRadius 4），高亮色用 DTK `ItemBackground`。
//! 与 T54 标题栏自绘菜单（`window.rs` 的 MENU_ITEM_HEIGHT 一族）互不影响。
//!
//! 简化（相对上游 ContextMenu）：不做触屏长按、不做输入框选区交接
//! （`selection_input`）；菜单每次打开重建实体（与上游 dropdown 的
//! dismiss 后重建语义一致）。

use std::rc::Rc;

use gpui_kit::Focusable as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, Animation, AnimationExt as _, AnyElement, App, Bounds, Context, DismissEvent,
    ElementId, Entity, FocusHandle, IntoElement, MouseButton, MouseDownEvent, Pixels, Point,
    RenderOnce, SharedString, Subscription, Window, anchored, deferred, div, point, px,
};

use theme::ActiveDtkTheme as _;

use crate::buttons::child_id;
use crate::motion::{ease_out_cubic, effective_ms, ms};

pub use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};

// ---------------------------------------------------------------------------
// 规格 / Fluent 参照
// ---------------------------------------------------------------------------

/// 揭示动效时长：Fluent `MenuPopupAnimatorImpl::m_duration` 缺省 400ms，
/// `QEasingCurve::OutCubic`。
pub const MENU_REVEAL_MS: u64 = 400;

/// 弹出层贴窗边距（上游 ContextMenu `snap_to_window_with_margin(px(8.))`）。
pub const MENU_SNAP_MARGIN: f32 = 8.0;

/// 弹出层 deferred 优先级：`gpui_base::POPUP_PRIORITY`（gpui-kit 未再导出，
/// 镜像常量；上游子菜单按 +1 递增，顶层必须同值才能压住同层内容）。
const MENU_POPUP_PRIORITY: usize = 100;

/// Fluent `CE_MenuBarItem`：菜单栏标题行高（CT_MenuBarItem itemHeight）。
pub const MENUBAR_HEIGHT: f64 = 32.0;
/// Fluent `CE_MenuBarItem`：标题文本水平内距（hPadding）。
pub const MENUBAR_TEXT_PADDING: f64 = 11.0;
/// Fluent `MenuBarItemHorizontalInset`：hover 高亮相对标题格的水平内缩。
pub const MENUBAR_HIGHLIGHT_INSET: f64 = 5.0;
/// Fluent `secondLevelRoundingRadius`：hover 高亮圆角。
pub const MENUBAR_HIGHLIGHT_RADIUS: f64 = 4.0;
/// 菜单栏标题字号：跟随应用正文字号（DTK oracle 菜单文本 = 应用默认 16px）。
pub const MENUBAR_FONT_SIZE: f64 = 16.0;

// ---------------------------------------------------------------------------
// 揭示动效数学（纯函数）
// ---------------------------------------------------------------------------

/// 揭示进度的可见高度：`full × ease_out_cubic(t)`（Fluent 遮罩
/// `visibleHeight = menu.height × progress`，OutCubic）。
///
/// 与 Fluent 的等价性：Qt 端同时把快照从锚边外侧移入（位移
/// `−full×(1−p)`）并揭开遮罩（高 `full×p`），两式叠加后可见内容恒为
/// "菜单贴锚侧的 `full×p` 行、贴锚端行钉在生长边上"。gpui 端容器
/// `overflow_hidden` 高度 `reveal_height(full, t)` + 内容 absolute 贴
/// 生长边（bottom_0/top_0），由布局直接合成同一可见带，无需再动画位移。
pub fn reveal_height(full: f32, t: f32) -> f32 {
    full * ease_out_cubic(t)
}

/// 揭示方向：锚点下方放不下整份菜单时向上开（true = 向上）。
///
/// Fluent 按"菜单中心与光标相对位置"判定开向（opensAbove），等价规则：
/// 锚边贴窗底放不下就翻到锚点上方。
pub fn reveal_upward(anchor_y: f32, full_height: f32, window_height: f32, margin: f32) -> bool {
    anchor_y + full_height > window_height - margin
}

/// 揭示动画元素 id（代次隔离：重开菜单从 t=0 重播，不复用已收敛动画）。
fn reveal_element_id(base: &ElementId, epoch: u64) -> ElementId {
    child_id(base, format!("reveal-{epoch}"))
}

// ---------------------------------------------------------------------------
// 弹出层状态（三类触发器共用）
// ---------------------------------------------------------------------------

/// 宿主回调：把层的事件路由回宿主实体。宿主实体句柄只以**弱**形式进闭包
/// （订阅防循环），经 `Rc` 跨帧持有。
pub(crate) type LayerCallback = Rc<dyn Fn(&mut Window, &mut App)>;
/// 测量回调（携带菜单自然尺寸 宽, 高）。
pub(crate) type MeasureCallback = Rc<dyn Fn(f32, f32, &mut Window, &mut App)>;

/// 一个打开中的菜单层：菜单实体 + 锚点/方向 + 揭示测量态 + 焦点恢复。
///
/// 放在 `window.use_keyed_state` 的实体里（触发器 RenderOnce）或宿主实体
/// 字段里（[`MenuBarState`]），由 [`MenuLayerState::render_layer`] 产出
/// `deferred(anchored(...))` 子元素挂在触发器的元素树内（保证 action
/// 派发路径穿过触发器祖先，与上游 ContextMenu 同一机制）。
///
/// `pub(crate)`：T17 BreadcrumbBar 的前缀溢出菜单复用同一层机制（同 crate
/// 不 fork；测量帧/揭示/翻折/焦点恢复全部继承）。
#[derive(Default)]
pub(crate) struct MenuLayerState {
    menu: Option<Entity<PopupMenu>>,
    /// 锚点（窗口坐标）：向下开 = 容器左上角；向上开 = 容器左下角。
    anchor: Point<Pixels>,
    upward: bool,
    /// 首帧测量出的菜单自然尺寸（宽, 高）。Some 后才开始揭示动画
    /// （测量帧容器 0×0，菜单不可见；量完 refresh 后从 t=0 起播）。
    full: Option<(f32, f32)>,
    /// 打开代次：每次 open 自增，作动画 key。
    epoch: u64,
    /// 打开前持有的焦点，dismiss 后恢复（仅在焦点仍在原处时）。
    prev_focus: Option<FocusHandle>,
    _dismiss: Option<Subscription>,
}

impl MenuLayerState {
    /// 打开：存菜单实体与锚点、捕获焦点、订阅 dismiss（事件经宿主提供的
    /// `on_dismiss` 回宿主实体——订阅闭包持 `Rc` 闭包而非宿主强句柄，
    /// 避免 `宿主 → _dismiss → 闭包 → 宿主` 循环，上游同款教训）。
    pub(crate) fn open(
        &mut self,
        menu: Entity<PopupMenu>,
        anchor: Point<Pixels>,
        on_dismiss: LayerCallback,
        window: &mut Window,
        cx: &mut App,
    ) {
        if menu.read(cx).is_empty() {
            return;
        }
        self.prev_focus = window.focused(cx);
        self.menu = Some(menu.clone());
        self.anchor = anchor;
        self.upward = false;
        self.full = None;
        self.epoch += 1;

        menu.focus_handle(cx).focus(window, cx);

        self._dismiss =
            Some(
                window.subscribe(&menu, cx, move |_, _: &DismissEvent, window, cx| {
                    on_dismiss(window, cx);
                }),
            );
        window.refresh();
    }

    /// 关闭（dismiss 订阅入口）：卸层 + 恢复焦点。恢复条件与上游
    /// PopupMenu::dismiss 一致——焦点已被条目处理器移走时不抢回。
    pub(crate) fn dismissed(&mut self, window: &mut Window, cx: &mut App) {
        self.menu = None;
        self.full = None;
        if let Some(prev) = self.prev_focus.take() {
            let moved_away = window
                .focused(cx)
                .is_some_and(|focused| focused != prev && !prev.contains_focused(window, cx));
            if !moved_away {
                window.focus(&prev, cx);
            }
        }
    }

    /// 显式关闭（触发器再次点击等）：让菜单自己发 dismiss，走同一条
    /// [`MenuLayerState::dismissed`] 路径完成焦点恢复与卸层。
    pub(crate) fn close(&mut self, _window: &mut Window, cx: &mut App) {
        if let Some(menu) = self.menu.clone() {
            menu.update(cx, |_, cx| cx.emit(DismissEvent));
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.menu.is_some()
    }

    /// 首帧测量回调：记录菜单自然尺寸并决定揭示方向。**刷新必须 defer**：
    /// prepaint 监听里直接 `refresh()`/`notify()` 都不排新帧（实测菜单停在
    /// 0×0 测量帧，直到下一次任意重绘才出现），defer 到本帧收尾后再刷新。
    pub(crate) fn measured(&mut self, width: f32, height: f32, window: &mut Window, cx: &mut App) {
        if !self.is_open() || self.full.is_some() || height <= 0.0 {
            return;
        }
        self.full = Some((width, height));
        self.upward = reveal_upward(
            self.anchor.y.into(),
            height,
            f32::from(window.viewport_size().height),
            MENU_SNAP_MARGIN,
        );
        window.defer(cx, |window, _cx| window.refresh());
    }

    /// 产出弹出层元素（deferred + anchored + 揭示容器 + 菜单实体）。
    ///
    /// `on_measure` 由宿主提供（持宿主弱句柄）：测量帧把子元素自然尺寸送回
    /// [`MenuLayerState::measured`]。返回 None 表示当前没有打开的菜单。
    pub(crate) fn render_layer(
        &self,
        id: &ElementId,
        on_measure: MeasureCallback,
        _window: &mut Window,
        cx: &App,
    ) -> Option<AnyElement> {
        let menu = self.menu.clone()?;
        let upward = self.upward;

        // 揭示容器：测量帧 0×0（on_children_prepainted 量自然尺寸）；
        // 动画帧高度 OutCubic 0→full，内容 absolute 贴生长边（Fluent 等价）。
        let reveal: AnyElement = match self.full {
            None => div()
                .relative()
                .overflow_hidden()
                .w(px(0.))
                .h(px(0.))
                .on_children_prepainted(move |bounds: Vec<Bounds<Pixels>>, window, cx| {
                    if let Some(child) = bounds.first() {
                        on_measure(
                            f32::from(child.size.width),
                            f32::from(child.size.height),
                            window,
                            cx,
                        );
                    }
                })
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .when(upward, |d| d.top_0())
                        .when(!upward, |d| d.bottom_0())
                        .child(menu),
                )
                .into_any_element(),
            Some((width, height)) => {
                let duration = ms(effective_ms(MENU_REVEAL_MS, cx));
                div()
                    .relative()
                    .overflow_hidden()
                    .w(px(width))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .when(upward, |d| d.top_0())
                            .when(!upward, |d| d.bottom_0())
                            .w(px(width))
                            .child(menu),
                    )
                    .with_animation(
                        reveal_element_id(id, self.epoch),
                        Animation::new(duration).with_easing(ease_out_cubic),
                        move |el, t| el.h(px(reveal_height(height, t))),
                    )
                    .into_any_element()
            }
        };

        Some(
            deferred(
                anchored()
                    .position(self.anchor)
                    .anchor(if upward {
                        Anchor::BottomLeft
                    } else {
                        Anchor::TopLeft
                    })
                    .snap_to_window_with_margin(px(MENU_SNAP_MARGIN))
                    .child(reveal),
            )
            .with_priority(MENU_POPUP_PRIORITY)
            .into_any(),
        )
    }
}

/// 根态宿主（层本体即 `Entity<MenuLayerState>`，ContextMenuArea 用）的两条回调。
fn root_layer_callbacks(entity: &Entity<MenuLayerState>) -> (LayerCallback, MeasureCallback) {
    let dismiss_target = entity.downgrade();
    let on_dismiss: LayerCallback = Rc::new(move |window, cx| {
        if let Some(state) = dismiss_target.upgrade() {
            state.update(cx, |layer, cx| {
                layer.dismissed(window, cx);
                cx.notify();
            });
        }
    });
    let measure_target = entity.downgrade();
    let on_measure: MeasureCallback = Rc::new(move |w, h, window, cx| {
        if let Some(state) = measure_target.upgrade() {
            state.update(cx, |layer, cx| {
                layer.measured(w, h, window, cx);
            });
        }
    });
    (on_dismiss, on_measure)
}

// ---------------------------------------------------------------------------
// 触发器一：右键上下文菜单
// ---------------------------------------------------------------------------

/// 菜单构建闭包（上游 ContextMenu 同款签名）。
pub type MenuBuilder = Rc<dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu>;

/// 右键上下文菜单区（ContextMenu 语义）：区域内右键在光标处弹出菜单，
/// 点外/选择条目后关闭。
///
/// ```ignore
/// ContextMenuArea::new("demo-ctx", |menu, _, _| {
///     menu.menu("复制", Box::new(Copy)).separator()
///         .menu("删除", Box::new(Delete))
/// })
/// .child(div().id("target").size_full())
/// ```
///
/// 右键监听走 **capture 相位**：capture 监听按注册序先于后绘制的
/// deferred 菜单层的 `on_mouse_down_out`（同为 capture、注册更晚），
/// 配合 `stop_propagation` 避免"触发器上的再次右键"出现先关后开的竞态。
#[derive(IntoElement)]
pub struct ContextMenuArea {
    id: ElementId,
    build: MenuBuilder,
    children: Vec<AnyElement>,
}

impl ContextMenuArea {
    pub fn new(
        id: impl Into<ElementId>,
        build: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            build: Rc::new(build),
            children: Vec::new(),
        }
    }
}

impl ParentElement for ContextMenuArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ContextMenuArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let layer = window.use_keyed_state(self.id.clone(), cx, |_, _| MenuLayerState::default());
        let build = self.build.clone();

        div()
            .id(self.id.clone())
            .relative()
            .capture_any_mouse_down({
                let layer = layer.clone();
                let build = build.clone();
                move |event: &MouseDownEvent, window, cx| {
                    if event.button != MouseButton::Right {
                        return;
                    }
                    // capture + 停止传播：本触发器上的再次右键直接换开新菜单
                    // （旧实体被替换），不被已开菜单的 out 监听抢先关闭。
                    cx.stop_propagation();
                    layer.update(cx, |layer, cx| {
                        let entity = cx.entity();
                        let (on_dismiss, _) = root_layer_callbacks(&entity);
                        let menu = PopupMenu::build(window, cx, {
                            let build = build.clone();
                            move |menu, window, cx| build(menu, window, cx)
                        });
                        layer.open(menu, event.position, on_dismiss, window, cx);
                    });
                }
            })
            .children(self.children)
            .children({
                let id = self.id.clone();
                let (_, on_measure) = root_layer_callbacks(&layer);
                layer.read(cx).render_layer(&id, on_measure, window, cx)
            })
    }
}

// ---------------------------------------------------------------------------
// 触发器二：点击下拉开合
// ---------------------------------------------------------------------------

/// 下拉触发区状态：层 + 触发内容锚点（每帧静默回写）。
#[derive(Default)]
struct DropdownAreaState {
    layer: MenuLayerState,
    anchor: Option<Point<Pixels>>,
}

/// 下拉触发区的两条宿主回调（层是字段，路由经状态实体）。
fn dropdown_callbacks(entity: &Entity<DropdownAreaState>) -> (LayerCallback, MeasureCallback) {
    let dismiss_target = entity.downgrade();
    let on_dismiss: LayerCallback = Rc::new(move |window, cx| {
        if let Some(state) = dismiss_target.upgrade() {
            state.update(cx, |state, cx| {
                state.layer.dismissed(window, cx);
                cx.notify();
            });
        }
    });
    let measure_target = entity.downgrade();
    let on_measure: MeasureCallback = Rc::new(move |w, h, window, cx| {
        if let Some(state) = measure_target.upgrade() {
            state.update(cx, |state, cx| {
                state.layer.measured(w, h, window, cx);
            });
        }
    });
    (on_dismiss, on_measure)
}

/// 下拉菜单触发区（DropdownMenu 语义）：点击触发内容在**其下方**开合菜单，
/// 放不下自动翻到上方；点外/选择条目后关闭。
///
/// ```ignore
/// DropdownMenuArea::new("demo-dd", |menu, _, _| menu.menu("刷新", Box::new(Refresh)))
///     .child(PushButton::new("btn").label("操作"))
/// ```
///
/// 锚点取触发内容包裹层（第一个子元素）的左下角，由
/// `on_children_prepainted` 每帧静默回写（不 notify，避免渲染环）。
#[derive(IntoElement)]
pub struct DropdownMenuArea {
    id: ElementId,
    build: MenuBuilder,
    children: Vec<AnyElement>,
}

impl DropdownMenuArea {
    pub fn new(
        id: impl Into<ElementId>,
        build: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            build: Rc::new(build),
            children: Vec::new(),
        }
    }
}

impl ParentElement for DropdownMenuArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DropdownMenuArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state =
            window.use_keyed_state(self.id.clone(), cx, |_, _| DropdownAreaState::default());
        let build = self.build.clone();

        div()
            .relative()
            .on_children_prepainted({
                let state = state.clone();
                move |bounds: Vec<Bounds<Pixels>>, _window: &mut Window, cx: &mut App| {
                    // bounds[0] = 触发内容包裹层；静默回写锚点（不 notify）。
                    if let Some(first) = bounds.first() {
                        state.update(cx, |state, _| {
                            state.anchor = Some(point(first.origin.x, first.bottom()));
                        });
                    }
                }
            })
            .id(self.id.clone())
            .capture_any_mouse_down({
                let state = state.clone();
                let build = build.clone();
                move |event: &MouseDownEvent, window, cx| {
                    if event.button != MouseButton::Left {
                        return;
                    }
                    // capture + 停止传播：压住已开菜单的 out 关闭，
                    // 开/合判定完全由本处理器决定（再点 = 关）。
                    cx.stop_propagation();
                    state.update(cx, |state, cx| {
                        if state.layer.is_open() {
                            state.layer.close(window, cx);
                            return;
                        }
                        let anchor = state.anchor.unwrap_or(event.position);
                        let entity = cx.entity();
                        let (on_dismiss, _) = dropdown_callbacks(&entity);
                        let menu = PopupMenu::build(window, cx, {
                            let build = build.clone();
                            move |menu, window, cx| build(menu, window, cx)
                        });
                        state.layer.open(menu, anchor, on_dismiss, window, cx);
                    });
                }
            })
            // 触发内容包裹层：flex 行布局，避免块级子元素（按钮等）被拉满宽。
            .child(div().relative().flex().flex_row().children(self.children))
            .children({
                let id = self.id.clone();
                let (_, on_measure) = dropdown_callbacks(&state);
                state
                    .read(cx)
                    .layer
                    .render_layer(&id, on_measure, window, cx)
            })
    }
}

// ---------------------------------------------------------------------------
// 触发器三：菜单栏
// ---------------------------------------------------------------------------

/// 菜单栏条目：标题 + 该标题下拉菜单的构建闭包。
pub struct MenuBarItem {
    pub label: SharedString,
    pub build: Rc<dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu>,
}

impl MenuBarItem {
    pub fn new(
        label: impl Into<SharedString>,
        build: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            build: Rc::new(build),
        }
    }
}

/// 菜单栏状态（由 [`MenuBar`] 经 `use_keyed_state` 持有）。
///
/// 条目在首次创建时固定；动态改条目请换 id 重建。
struct MenuBarState {
    items: Vec<MenuBarItem>,
    layer: MenuLayerState,
    /// 当前打开的标题下标（与 layer.menu 同生命周期：open 置位、dismiss 清零）。
    active: Option<usize>,
    /// 每个标题格的左下角（窗口坐标），标题行 `on_children_prepainted`
    /// 每帧静默回写（子元素顺序 = 标题们…最后是 deferred 弹出层）。
    anchors: Vec<Point<Pixels>>,
}

impl MenuBarState {
    fn open_item(
        &mut self,
        ix: usize,
        entity: &Entity<MenuBarState>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(anchor) = self.anchors.get(ix).copied() else {
            return;
        };
        let Some(item) = self.items.get(ix) else {
            return;
        };
        let build = item.build.clone();
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| build(menu, window, cx));
        let (on_dismiss, _) = menubar_callbacks(entity);
        self.layer.open(menu, anchor, on_dismiss, window, cx);
        // open 对空菜单是 no-op：以实际打开状态为准。
        self.active = if self.layer.is_open() { Some(ix) } else { None };
    }

    /// 标题按下（capture 相位）：点已开标题 = 关闭；点其它标题 = 换开。
    fn press_item(
        &mut self,
        ix: usize,
        entity: &Entity<MenuBarState>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.layer.is_open() {
            let was_active = self.active == Some(ix);
            self.layer.close(window, cx);
            if was_active {
                return;
            }
        }
        self.open_item(ix, entity, window, cx);
    }

    /// 打开状态下悬停其它标题直接切换（Qt QMenuBar 语义）。
    fn hover_item(
        &mut self,
        ix: usize,
        entity: &Entity<MenuBarState>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if !self.layer.is_open() || self.active == Some(ix) {
            return;
        }
        self.open_item(ix, entity, window, cx);
    }
}

/// 菜单栏的两条宿主回调（层是 MenuBarState 的字段，路由经栏实体）。
fn menubar_callbacks(entity: &Entity<MenuBarState>) -> (LayerCallback, MeasureCallback) {
    let dismiss_target = entity.downgrade();
    let on_dismiss: LayerCallback = Rc::new(move |window, cx| {
        if let Some(state) = dismiss_target.upgrade() {
            state.update(cx, |state, cx| {
                state.layer.dismissed(window, cx);
                state.active = None;
                cx.notify();
            });
        }
    });
    let measure_target = entity.downgrade();
    let on_measure: MeasureCallback = Rc::new(move |w, h, window, cx| {
        if let Some(state) = measure_target.upgrade() {
            state.update(cx, |state, cx| {
                state.layer.measured(w, h, window, cx);
            });
        }
    });
    (on_dismiss, on_measure)
}

/// 菜单栏（MenuBar 语义）：标题行 + 打开中的菜单锚在标题下方（400ms
/// 揭示）。打开时悬停其它标题直接切换；点击已开标题或菜单外关闭。
///
/// ```ignore
/// MenuBar::new("demo-menubar").items(vec![
///     MenuBarItem::new("文件", |menu, _, _| menu.menu("新建", Box::new(New))),
///     MenuBarItem::new("编辑", |menu, _, _| menu.menu("复制", Box::new(Copy))),
/// ])
/// ```
#[derive(IntoElement)]
pub struct MenuBar {
    id: ElementId,
    items: Vec<MenuBarItem>,
}

impl MenuBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
        }
    }

    pub fn items(mut self, items: Vec<MenuBarItem>) -> Self {
        self.items = items;
        self
    }
}

impl RenderOnce for MenuBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let state = window.use_keyed_state(
            child_id(&id, "state"),
            cx,
            |_: &mut Window, _: &mut Context<MenuBarState>| MenuBarState {
                items: self.items,
                layer: MenuLayerState::default(),
                active: None,
                anchors: Vec::new(),
            },
        );

        // DTK 调色板：高亮 = ItemBackground（菜单项 hover 同源），文本 = Text。
        let palette = cx.dtk_palette();
        let hover_bg = palette.item_background().to_hsla();
        let text_color = palette.text().to_hsla();

        let item_count = state.read(cx).items.len();
        let is_open = state.read(cx).layer.is_open();
        let active = state.read(cx).active;
        let font = px(MENUBAR_FONT_SIZE as f32);

        let mut row = div()
            .relative()
            .on_children_prepainted({
                let state = state.clone();
                move |bounds: Vec<Bounds<Pixels>>, _window: &mut Window, cx: &mut App| {
                    state.update(cx, |state, _| {
                        state.anchors = bounds
                            .iter()
                            .take(state.items.len())
                            .map(|b| point(b.origin.x, b.bottom()))
                            .collect();
                    });
                }
            })
            .id(id.clone())
            .flex()
            .flex_row()
            .items_center()
            .h(px(MENUBAR_HEIGHT as f32));

        for ix in 0..item_count {
            let label = state.read(cx).items[ix].label.clone();
            let title_id = child_id(&id, format!("title-{ix}"));
            let highlighted = is_open && active == Some(ix);
            row = row.child(
                div()
                    .id(title_id)
                    .relative()
                    .mx(px(MENUBAR_HIGHLIGHT_INSET as f32))
                    .px(px(MENUBAR_TEXT_PADDING as f32))
                    .h_full()
                    .flex()
                    .items_center()
                    .rounded(px(MENUBAR_HIGHLIGHT_RADIUS as f32))
                    .text_size(font)
                    .text_color(text_color)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .when(highlighted, |d| d.bg(hover_bg))
                    .capture_any_mouse_down({
                        let state = state.clone();
                        move |_: &MouseDownEvent, window, cx| {
                            // capture + 停止传播：压住菜单 out 关闭，
                            // 开/合判定完全由本处理器决定（再点 = 关）。
                            cx.stop_propagation();
                            state.update(cx, |state, cx| {
                                let entity = cx.entity();
                                state.press_item(ix, &entity, window, cx);
                            });
                        }
                    })
                    .on_hover({
                        let state = state.clone();
                        move |hovered: &bool, window, cx| {
                            if !*hovered {
                                return;
                            }
                            state.update(cx, |state, cx| {
                                let entity = cx.entity();
                                state.hover_item(ix, &entity, window, cx);
                            });
                        }
                    })
                    .child(label),
            );
        }

        row.children({
            let layer_id = child_id(&id, "layer");
            let (_, on_measure) = menubar_callbacks(&state);
            state
                .read(cx)
                .layer
                .render_layer(&layer_id, on_measure, window, cx)
        })
    }
}

// ---------------------------------------------------------------------------
// 单测
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_reveal_height_follows_fluent_outcubic_mask() {
        // Fluent：visibleHeight = height × progress，OutCubic。
        assert_eq!(reveal_height(300.0, 0.0), 0.0);
        assert!((reveal_height(300.0, 0.5) - 300.0 * 0.875).abs() < 1e-4);
        assert_eq!(reveal_height(300.0, 1.0), 300.0);
        // 越界钳制（与 ease_out_cubic 一致）
        assert_eq!(reveal_height(300.0, 2.0), 300.0);
        // 单调递增：揭示不回退
        let mut prev = 0.0;
        for i in 0..=100 {
            let v = reveal_height(300.0, i as f32 / 100.0);
            assert!(v >= prev, "揭示高度非单调：{v} < {prev}");
            prev = v;
        }
    }

    #[test]
    fn menu_reveal_direction_flips_when_anchor_edge_would_overflow() {
        const H: f32 = 200.0;
        const MARGIN: f32 = MENU_SNAP_MARGIN;
        // 顶部锚点 + 足够空间 → 向下开
        assert!(!reveal_upward(0.0, H, 800.0, MARGIN));
        // 锚点在 y=650：650+200=850 > 800−8 → 向上开
        assert!(reveal_upward(650.0, H, 800.0, MARGIN));
        // 恰好压线（600+200=800 > 792）→ 仍向上
        assert!(reveal_upward(600.0, H, 800.0, MARGIN));
        // 贴边余量生效：584+200=784 ≤ 792 → 向下
        assert!(!reveal_upward(584.0, H, 800.0, MARGIN));
    }

    /// Fluent 揭示的"生长边钉底"等价性：向下开时，内容 absolute 贴
    /// bottom_0 的可见带 = 遮罩带 [0, h]，且菜单底行钉在生长边上。
    /// 这里用一维模型复算两条公式逐帧一致。
    #[test]
    fn menu_reveal_growth_edge_pins_leading_row_like_fluent() {
        let full = 240.0f32;
        // 向下开：容器 [0, h]，内容贴 bottom → 内容行 r 在容器 y = h − full + r，
        // 可见行 = [full − h, full]，底行（r=full）恒在 y=h（生长边）。
        // Fluent：遮罩带 [0, full·p] 显示快照行 [full(1−p), full]。
        for i in 1..=20 {
            let t = i as f32 / 20.0;
            let h = reveal_height(full, t);
            let top_visible_row = full - h;
            let fluent_top_visible_row = full * (1.0 - ease_out_cubic(t));
            assert!((top_visible_row - fluent_top_visible_row).abs() < 1e-4);
        }
        // 向上开：容器底固定，内容贴 top_0 → 可见行 = [0, h]，与 Fluent
        // 上开遮罩 [full−h, full] 映射到快照行 [0, h] 一致（顶行钉生长边）。
        let h = reveal_height(full, 0.5);
        assert!((h - full * 0.875).abs() < 1e-4);
    }

    #[test]
    fn menu_bar_geometry_matches_fluent_metrics() {
        // CE_MenuBarItem：itemHeight 32；文本 hPadding 11；高亮内缩 5；圆角 4。
        assert_eq!(MENUBAR_HEIGHT, 32.0);
        assert_eq!(MENUBAR_TEXT_PADDING, 11.0);
        assert_eq!(MENUBAR_HIGHLIGHT_INSET, 5.0);
        assert_eq!(MENUBAR_HIGHLIGHT_RADIUS, 4.0);
        // Fluent MenuPopupAnimatorImpl::m_duration 缺省 400。
        assert_eq!(MENU_REVEAL_MS, 400);
    }

    #[test]
    fn menu_reveal_element_id_is_isolated_per_epoch() {
        let base = ElementId::from("menu-layer".to_string());
        assert_ne!(
            reveal_element_id(&base, 1),
            reveal_element_id(&base, 2),
            "不同代次的动画元素必须隔离，否则重开会复用已收敛动画"
        );
        // 同代次稳定（动画帧间不得换 key 重启）。
        assert_eq!(reveal_element_id(&base, 1), reveal_element_id(&base, 1));
    }

    /// 层状态的纯转移：未打开时不产出层、测量守卫不重复测量。
    /// （涉及 Window/App 的 open/dismiss 路径由 gallery 冒烟与上游
    /// PopupMenu 交互测试覆盖。）
    #[test]
    fn menu_layer_defaults_are_closed() {
        let layer = MenuLayerState::default();
        assert!(!layer.is_open());
        assert_eq!(layer.full, None);
        assert_eq!(layer.epoch, 0);
        assert!(!layer.upward);
    }
}
