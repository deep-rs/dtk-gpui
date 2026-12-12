//! Fluent ExBreadcrumbBar（WinUI 3 BreadcrumbBar 语义直译，T17/B11）——
//! 路径导航 + 前缀溢出菜单 + 文本省略。
//!
//! 真值来源：参照克隆 `ExWidgets/navigation/exbreadcrumbbar.{h,cpp}`（master @
//! 616cb092；**全自绘 QWidget + QToolButton 子件——fluentui3style.cpp 零
//! BreadcrumbBar 覆写，无 QProxyStyle 路径，源码即真值，不需要探针**）。
//!
//! 规格（源码常量，匿名 namespace）：
//! - `SeparatorWidth` 16（WinUI 3 `BreadcrumbBarChevronFontSize=12` 的 chevron
//!   区宽）、`ItemHorizontalPadding` 8、`ItemHeight` 28、`ItemCornerRadius` 4。
//! - 条目字号 14px（setupUi `setPixelSize(14)`）；条目高 = max(28, fm.height()+8)、
//!   条高 = max(32, fm.height()+10)，条目垂直居中（h = min(contentsH, sizeHintH)）。
//!
//! WinUI 3 语义（源注释直译）：
//! - **最后一项是只读的当前位置标识**（current：加粗、100% 主文字色、
//!   ArrowCursor、不连 clicked）；祖先项 hover 100% 主文字色、常规 α×0.72
//!   （`TextFillColorSecondary`）、PointingHandCursor；点击发
//!   `itemClicked(index)`——**路径由调用方维护，不自动截断**。
//! - Subtle 悬停/按下卡片微底色：亮黑 α15/α24、暗白 α18/α24，圆角 4
//!   （`rect().adjusted(0.5,…)` 半像素 AA 在案省略）；当前项不画背景
//!   （`interactive = !current || isOverflow || dropDown`）。
//! - 分隔符 chevron = 次级文字色 α×0.65、13px 字形（Segoe MDL2 ChevronRight；
//!   gpui 侧折线 canvas 近似——无字体图标资产，combobox/expander 同款）。
//! - **溢出（WinUI 3 BreadcrumbLayout）**：从末尾向前保留可完整容纳的项目，
//!   `first` 下界 1（溢出时首项必入菜单、可见项 ≥2）；溢出按钮 "…" 宽
//!   max(28, sizeHint)，可见时占首位 + 后随分隔符；**最后一项钳到剩余宽**
//!   （paint elide——唯一会被钳的条目：溢出循环的不变式保证其余条目完整）。
//!   菜单 = `CloneEllipsisItemSource` **逆序**（最近的父级在最上方），点条目
//!   → activateItem(i)（与祖先点击同语义）。
//! - 溢出按钮 a11y 名 = tr("上级路径")（`setAccessibleName`）；tooltip =
//!   tr("显示折叠的路径")——gpui 侧 tooltip 宿主机制组件外置，省略在案。
//! - 键盘（eventFilter 直译）：Enter/Return = 溢出按钮 showMenu / 祖先项
//!   click；Left/Right/Home/End（NoModifier）在可见项间移动焦点（溢出按钮
//!   在序列首），qBound 钳制。焦点框 = `PE_FrameFocusRect` 内缩 1 的 1px
//!   矩形（chameleon 无该原语真值，色近似 WindowText，T16 同款在案）。
//!
//! 与 Qt 的差异（在案）：
//! - **文本宽 = 布局真值两阶段测量**（`item_natural`）：gpui 布局期字形
//!   advance 与 shape_line 度量有逐字形取整差（实测 "src" shape 18.97 →
//!   布局折行），shape_line 直测会让「宽 = 文本 + 16」的条目误触发省略——
//!   改为测量帧自然布局 + prepaint 回写（menu/expander 同款 defer 管线），
//!   条目盒 = 渲染管线自身的自然宽 + 16，与 Qt「sizeHint 与绘制同源 fm」
//!   同构。可用宽同样两阶段（首帧不溢出渲染、外层 overflow_hidden 裁剪）。
//! - 溢出按钮 "…" 自然宽仍用 shape_line（`max(28,…)` 下限吸收取整差）。
//! - **溢出菜单焦点回接**：Qt QMenu 关闭后焦点回按钮；gpui 侧层通用恢复因
//!   「打开时菜单夺焦、关闭时 moved_away 成立」不生效——dismiss 回调里
//!   焦点已空或仍在菜单句柄上时回接溢出按钮（点中其它可聚焦控件不抢）。
//!   Enter/Return = showMenu 经自写 on_key_down（不走 on_click 以避开「菜单
//!   外点 dismiss → click 再 toggle」双触发）；祖先条目 Enter/Space 走 gpui
//!   内建 track_focus+on_click 激活链路（T16 判例）。
//! - `firstVisible` 菜单缓存不移植（gpui 每次打开重建菜单实体，语义同
//!   rebuildItems 的 clear+重建）；溢出按钮焦点代理 / 重建焦点恢复
//!   （hadFocus→last）随 gpui 焦点模型省略；itemTemplate 委托绘制不移植
//!   （标准分级文字路径足够）；RTL 镜像不移植（导航纯函数保留 rtl 参数供
//!   语义单测）；溢出按钮 tooltip（tr("显示折叠的路径")）随 tooltip 宿主
//!   组件外置省略，a11y 名（tr("上级路径")）保留。
//! - 无动画（Qt 源码无 QVariantAnimation；hover/按下即时着色）。

use std::rc::Rc;

use gpui_kit::Focusable as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    canvas, div, point, px, App, Bounds, ClickEvent, ElementId, Entity, FocusHandle, IntoElement,
    KeyDownEvent, MouseButton, PathBuilder, Pixels, Point, RenderOnce, SharedString, Window,
};

use theme::color::DtkColor;
use theme::font::DtkThemeFontExt as _;
use theme::palette::Palette;
use theme::{ActiveDtkTheme, ColorType};

use crate::a11y::{self, A11yExt as _};
use crate::buttons::child_id;
use crate::flags::{read_flag, set_flag};
use crate::menu::{LayerCallback, MeasureCallback, MenuLayerState, PopupMenu, PopupMenuItem};
use crate::tabbar::measure_text_width;

// ---------------------------------------------------------------------------
// 规格常量（exbreadcrumbbar.cpp 匿名 namespace）
// ---------------------------------------------------------------------------

/// `SeparatorWidth`：chevron 分隔符区宽（WinUI 3 chevron 字号 12、区宽 16）。
pub const BREADCRUMB_SEPARATOR_WIDTH: f64 = 16.0;
/// `ItemHorizontalPadding`：条目文本左右内距。
pub const BREADCRUMB_ITEM_H_PADDING: f64 = 8.0;
/// `ItemHeight`：条目盒高（实际 = max(此值, fm.height()+8)）。
pub const BREADCRUMB_ITEM_HEIGHT: f64 = 28.0;
/// `ItemCornerRadius`：hover/按下卡片与焦点框圆角。
pub const BREADCRUMB_ITEM_CORNER_RADIUS: f64 = 4.0;
/// 条目字号（setupUi `itemFont.setPixelSize(14)`）。
pub const BREADCRUMB_FONT_SIZE: f64 = 14.0;
/// 条高：`sizeHint()` 的 `qMax(32, fontMetrics().height() + 10)` 下限。
pub const BREADCRUMB_BAR_MIN_HEIGHT: f64 = 32.0;
/// 溢出按钮最小宽：`qMax(28, overflowButton->sizeHint().width())`。
pub const BREADCRUMB_OVERFLOW_MIN_WIDTH: f64 = 28.0;
/// 常规祖先项文字 α 系数（`TextFillColorSecondary` ≈ 72%）。
pub const BREADCRUMB_SECONDARY_ALPHA: f64 = 0.72;
/// 分隔符 chevron α 系数（源注释「次级文字色（约 65% alpha）」）。
pub const BREADCRUMB_SEPARATOR_ALPHA: f64 = 0.65;
/// hover/按下卡片底内缩半像素（`adjusted(0.5,…)`；gpui 着色省略，在案）。
pub const BREADCRUMB_HOVER_INSET: f64 = 0.5;
/// 焦点框内缩（`QStyleOptionFocusRect rect().adjusted(1,1,-1,-1)`）。
pub const BREADCRUMB_FOCUS_INSET: f64 = 1.0;

// ---------------------------------------------------------------------------
// 颜色（paintEvent / BreadcrumbButton::paintEvent）
// ---------------------------------------------------------------------------

/// 溢出/祖先条目 hover 底：亮黑 α15、暗白 α18。
pub fn breadcrumb_hover_bg(p: &Palette) -> DtkColor {
    match p.color_type {
        ColorType::Dark => DtkColor::from_rgba8(255, 255, 255, 18),
        _ => DtkColor::from_rgba8(0, 0, 0, 15),
    }
}

/// 溢出/祖先条目按下底：亮黑 α24、暗白 α24。
pub fn breadcrumb_press_bg(p: &Palette) -> DtkColor {
    match p.color_type {
        ColorType::Dark => DtkColor::from_rgba8(255, 255, 255, 24),
        _ => DtkColor::from_rgba8(0, 0, 0, 24),
    }
}

/// 条目文字色分级：current/hover = 100% 主文字色；常规祖先 = α×0.72。
/// （Qt Disabled 组分支：本组件无 disabled API，不移植。）
pub fn breadcrumb_item_text_color(base: DtkColor, current: bool, hover: bool) -> DtkColor {
    if current || hover {
        base
    } else {
        DtkColor { a: base.a * BREADCRUMB_SECONDARY_ALPHA, ..base }
    }
}

/// 分隔符 chevron 色：主文字色 α×0.65。
pub fn breadcrumb_separator_color(base: DtkColor) -> DtkColor {
    DtkColor { a: base.a * BREADCRUMB_SEPARATOR_ALPHA, ..base }
}

// ---------------------------------------------------------------------------
// 纯几何（layoutItems / paintEvent 直译）
// ---------------------------------------------------------------------------

/// 条目自然宽 = 文本宽 + 左右内距（`sizeHint` 的 textW + 2×8）。
pub fn breadcrumb_item_width(text_width: f64) -> f64 {
    text_width.max(0.0) + BREADCRUMB_ITEM_H_PADDING * 2.0
}

/// 完整条宽（sizeHint）：Σ条目宽 + (n−1)×分隔宽。
pub fn breadcrumb_size_hint_width(widths: &[f64]) -> f64 {
    widths.iter().sum::<f64>()
        + widths.len().saturating_sub(1) as f64 * BREADCRUMB_SEPARATOR_WIDTH
}

/// 溢出起点（`layoutItems` 直译）：从末尾向前保留可完整容纳的项目。
/// 返回首个可见条目下标（0 = 不溢出）；下界 1（首项必入菜单，WinUI 语义）。
pub fn breadcrumb_overflow_first(widths: &[f64], available: f64, overflow_w: f64) -> usize {
    let n = widths.len();
    let available = available.max(0.0);
    // Qt：count > 1 && sizeHint().width() > available 才进入溢出分支。
    if n <= 1 || breadcrumb_size_hint_width(widths) <= available {
        return 0;
    }
    let sep = BREADCRUMB_SEPARATOR_WIDTH;
    let mut first = n - 1;
    let mut used = overflow_w.max(0.0) + sep + widths[n - 1];
    while first > 1 && used + sep + widths[first - 1] <= available {
        first -= 1;
        used += sep + widths[first];
    }
    first
}

/// 一行的完整布局（`layoutItems` 放置段直译）：溢出按钮 + 分隔符序列 +
/// 条目 (下标, x, 宽)。最后一个条目钳到剩余宽（其余条目由溢出循环不变式
/// 保证完整容纳）。
#[derive(Clone, Debug, PartialEq)]
pub struct BreadcrumbPlacement {
    /// 首个可见条目下标（0 = 不溢出）。
    pub first: usize,
    /// 溢出按钮是否可见（first > 0）。
    pub overflow: bool,
    /// 溢出按钮放置宽（min(available, overflow_w)）。
    pub overflow_w: f64,
    /// 可见条目 (下标, x, 宽)。
    pub items: Vec<(usize, f64, f64)>,
    /// 分隔符 x 序列（宽恒 [`BREADCRUMB_SEPARATOR_WIDTH`]）。
    pub separators: Vec<f64>,
}

/// 计算整行布局（参数语义见 [`breadcrumb_overflow_first`]）。
pub fn breadcrumb_layout(widths: &[f64], available: f64, overflow_w: f64) -> BreadcrumbPlacement {
    let available = available.max(0.0);
    let sep = BREADCRUMB_SEPARATOR_WIDTH;
    let first = breadcrumb_overflow_first(widths, available, overflow_w);
    let overflow = first > 0;
    let placed_ov_w = if overflow { overflow_w.max(0.0).min(available) } else { 0.0 };

    let mut x = 0.0;
    let mut items = Vec::new();
    let mut separators = Vec::new();
    if overflow {
        // Qt：溢出按钮放完后追加分隔符（x += overflowWidth 后再入表）。
        separators.push(placed_ov_w);
        x = placed_ov_w + sep;
    }
    for (k, &w) in widths.iter().enumerate().skip(first) {
        if k > first {
            separators.push(x);
            x += sep;
        }
        // Qt：w = min(sizeHintW, max(0, contentsRect.right()+1 - x))；条目宽
        // 已含左右内距（sizeHint），钳宽随文本 elide。
        let placed = w.min((available - x).max(0.0));
        items.push((k, x, placed));
        x += placed;
    }
    BreadcrumbPlacement { first, overflow, overflow_w: placed_ov_w, items, separators }
}

/// 键盘导航键（eventFilter 的 Key_Home/End/Left/Right）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreadcrumbNavKey {
    Left,
    Right,
    Home,
    End,
}

/// 可见项序列内移动焦点（`visible.at(qBound(0, next, size-1))->setFocus`）。
/// `visible` = [溢出按钮?] + 可见条目；`rtl` 对应 Qt `isRightToLeft()` 的
/// Left/Right 反转（本项目恒 false，参数供语义单测）。
pub fn breadcrumb_nav_step(current: usize, count: usize, key: BreadcrumbNavKey, rtl: bool) -> usize {
    if count == 0 {
        return 0;
    }
    let last = count - 1;
    let cur = current.min(last);
    match key {
        BreadcrumbNavKey::Home => 0,
        BreadcrumbNavKey::End => last,
        BreadcrumbNavKey::Left => {
            if rtl {
                (cur + 1).min(last)
            } else {
                cur.saturating_sub(1)
            }
        }
        BreadcrumbNavKey::Right => {
            if rtl {
                cur.saturating_sub(1)
            } else {
                (cur + 1).min(last)
            }
        }
    }
}

/// 分隔符 chevron 折线三点（朝右 "〉"；Segoe MDL2 ChevronRight @13px ≈
/// 5×7 包盒的近似：臂 dx 2.5、半高 3.5，线宽 1.5 combobox 同款）。
pub fn breadcrumb_chevron_points(cx: f64, cy: f64) -> [(f64, f64); 3] {
    [(cx - 2.5, cy - 3.5), (cx + 2.5, cy), (cx - 2.5, cy + 3.5)]
}

// ---------------------------------------------------------------------------
// 状态（Entity 持有；expander 同款宿主模式）
// ---------------------------------------------------------------------------

/// ExBreadcrumbBar 状态：条目源（调用方维护路径）+ 焦点句柄组。
#[derive(Clone)]
pub struct BreadcrumbBarState {
    /// 条目文本（`itemsSource`；最后一项为只读当前位置）。
    pub items: Vec<SharedString>,
    /// 每条目文本的**布局真值宽**（prepaint 自然布局测量；0 = 未测）。
    ///
    /// gpui 布局期字形 advance 与 shape_line 度量存在逐字形取整差（实测
    /// "src" shape 18.97 → 布局需 ~21）——Qt fm.horizontalAdvance 与绘制同源
    /// 无此缝；本宽度必须取自渲染管线自身，条目盒 = 它 + 左右内距，与 Qt
    /// 「sizeHint 同源 fm」的构造同构。
    pub item_natural: Vec<f64>,
    /// 每条目的焦点句柄（track_focus / 键盘移动）。
    pub crumb_focus: Vec<FocusHandle>,
    /// 溢出按钮焦点句柄。
    pub overflow_focus: Option<FocusHandle>,
}

impl BreadcrumbBarState {
    pub fn new(cx: &mut App) -> Self {
        Self {
            items: Vec::new(),
            item_natural: Vec::new(),
            crumb_focus: Vec::new(),
            overflow_focus: Some(cx.focus_handle()),
        }
    }

    /// `setItemsSource`：纯状态转移；值变化返回 true（焦点句柄同步由
    /// [`set_breadcrumb_bar_items`] 承担——建句柄需要 `&mut App`）。
    pub fn apply_items(&mut self, items: Vec<SharedString>) -> bool {
        if self.items == items {
            return false;
        }
        self.items = items;
        true
    }
}

/// `setItemsSource`：换条目源并同步每条目焦点句柄（保留已有、缺则新建）。
pub fn set_breadcrumb_bar_items(
    state: &Entity<BreadcrumbBarState>,
    items: Vec<SharedString>,
    cx: &mut App,
) {
    state.update(cx, |s, cx| {
        if !s.apply_items(items) {
            return;
        }
        // Qt rebuildItems 重建按钮组；gpui 侧句柄按需增删（重建焦点恢复
        // hadFocus→last 不移植，在案）。
        s.item_natural = vec![0.0; s.items.len()];
        s.crumb_focus.truncate(s.items.len());
        while s.crumb_focus.len() < s.items.len() {
            s.crumb_focus.push(cx.focus_handle());
        }
        cx.notify();
    });
}

// ---------------------------------------------------------------------------
// 溢出菜单层宿主（menu.rs MenuLayerState 复用；DropdownAreaState 同款）
// ---------------------------------------------------------------------------

#[derive(Default)]
struct BreadcrumbMenuState {
    layer: MenuLayerState,
    /// 溢出按钮左下角（prepaint 每帧静默回写，不 notify）。
    anchor: Option<Point<Pixels>>,
}

/// 层的两条宿主回调（dismiss 路由回层 + 测量帧尺寸回写；dropdown 同款）。
///
/// 与 dropdown 的差异：dismiss 时焦点落回溢出按钮（Qt InstantPopup 的
/// QMenu 关闭后焦点回按钮语义）——层通用恢复因「打开时菜单夺焦、关闭时
/// moved_away 成立」而不生效。回接条件 = 焦点已空**或仍在菜单上**（Escape /
/// 点空处关闭）；点中别的可聚焦控件时不抢（Qt 点击即焦点落点）。
fn breadcrumb_menu_callbacks(
    entity: &Entity<BreadcrumbMenuState>,
    ov_focus: FocusHandle,
    menu_focus: FocusHandle,
) -> (LayerCallback, MeasureCallback) {
    let dismiss_target = entity.downgrade();
    let on_dismiss: LayerCallback = Rc::new(move |window, cx| {
        if let Some(state) = dismiss_target.upgrade() {
            state.update(cx, |state, cx| {
                state.layer.dismissed(window, cx);
                let back = match window.focused(cx) {
                    None => true,
                    Some(f) => f == menu_focus,
                };
                if back {
                    window.focus(&ov_focus, cx);
                }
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

// ---------------------------------------------------------------------------
// BreadcrumbBar 元素
// ---------------------------------------------------------------------------

/// ExBreadcrumbBar：路径条（只读末项 + 可点祖先 + chevron 分隔符 + 前缀溢出
/// "…" 菜单 + 文本省略）。路径由调用方维护——点击只上报下标。
#[derive(gpui_kit::IntoElement)]
pub struct BreadcrumbBar {
    id: ElementId,
    state: Entity<BreadcrumbBarState>,
    on_item_click: Option<Rc<dyn Fn(usize, &mut Window, &mut App)>>,
}

impl BreadcrumbBar {
    pub fn new(id: impl Into<ElementId>, state: &Entity<BreadcrumbBarState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            on_item_click: None,
        }
    }

    /// `itemClicked(index, item)`：祖先项 / 溢出菜单条目点击回调（不自动截断
    /// 路径；末项只读不可点）。
    pub fn on_item_click(
        mut self,
        handler: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_item_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for BreadcrumbBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let st = self.state.read(cx).clone();
        let n = st.items.len();
        let family = cx.dtk_font().effective_family();

        // 文本宽两阶段测量（Qt sizeHint 同源真值构造）：gpui 布局期字形
        // advance 与 shape_line 度量有逐字形取整差（实测 "src" 18.97 → 布局
        // 折行），条目盒必须用渲染管线自身的自然宽——测量帧按自然布局渲染
        // （flex_shrink_0 + 外层 clip），prepaint 回写 item_natural 后收敛；
        // 与 available 宽两阶段共用 defer 管线。
        let measuring = st.item_natural.len() != n || st.item_natural.iter().any(|&w| w <= 0.0);
        let widths: Vec<f64> = if measuring {
            Vec::new()
        } else {
            st.item_natural.iter().map(|&w| breadcrumb_item_width(w)).collect()
        };

        // 溢出按钮宽 = max(28, "…" + 左右内距)（sizeHint 语义）。
        let overflow_natural = breadcrumb_item_width(
            measure_text_width(window, "\u{2026}", &family, BREADCRUMB_FONT_SIZE).ceil(),
        )
        .max(BREADCRUMB_OVERFLOW_MIN_WIDTH);

        // 可用宽两阶段测量：首帧按不溢出渲染（外层 overflow_hidden 裁剪），
        // prepaint 量行宽后 defer 刷新收敛（menu/expander 同款管线）。
        let geom = window.use_keyed_state(child_id(&self.id, "geom"), cx, |_, _| 0.0_f64);
        let available = geom.read(cx).max(0.0);
        let placement = if measuring || available <= 0.0 {
            // 测量帧 / 首帧：全部条目自然布局（外层 overflow_hidden 裁剪）。
            BreadcrumbPlacement {
                first: 0,
                overflow: false,
                overflow_w: 0.0,
                items: (0..n).map(|i| (i, 0.0, widths.get(i).copied().unwrap_or(0.0))).collect(),
                separators: Vec::new(),
            }
        } else {
            breadcrumb_layout(&widths, available, overflow_natural)
        };

        // 可用宽测量帧 + defer 刷新（prepaint 里直接 refresh 不排帧）。
        let geom_for_measure = geom.clone();
        let measure_wrap = div()
            .on_children_prepainted(
                move |bounds: Vec<Bounds<Pixels>>, window: &mut Window, cx: &mut App| {
                    let Some(b) = bounds.first() else {
                        return;
                    };
                    let w = f64::from(b.size.width);
                    if (*geom_for_measure.read(cx) - w).abs() > 0.5 {
                        geom_for_measure.update(cx, |g, _| *g = w);
                        window.defer(cx, |window, _cx| window.refresh());
                    }
                },
            )
            .w_full()
            .h_full()
            .flex()
            .items_center();

        // 溢出菜单层（keyed：层 + 锚点）。
        let menu_state =
            window.use_keyed_state(child_id(&self.id, "menu"), cx, |_, _| BreadcrumbMenuState::default());
        let is_open = menu_state.read(cx).layer.is_open();

        let ink = p.window_text();
        let radius = BREADCRUMB_ITEM_CORNER_RADIUS as f32;
        let bar_h = BREADCRUMB_BAR_MIN_HEIGHT as f32;

        // ---- 溢出按钮（"…"） ----
        let ov_id = child_id(&self.id, "overflow");
        let ov_hover = read_flag(&ov_id, "hover", cx);
        let ov_press = read_flag(&ov_id, "press", cx);
        let ov_focused = st
            .overflow_focus
            .as_ref()
            .map(|f| f.is_focused(window))
            .unwrap_or(false);
        let ms_for_toggle = menu_state.clone();
        let first_for_menu = placement.first;
        let items_for_menu: Vec<SharedString> = st.items.clone();
        let on_item_click_for_menu = self.on_item_click.clone();

        let mut ov_btn = div()
            .id(ov_id.clone())
            .w(px(placement.overflow_w as f32))
            .h(px(bar_h))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(radius))
            .cursor_pointer()
            .text_size(px(BREADCRUMB_FONT_SIZE as f32))
            .text_color(ink.to_hsla())
            .when(ov_hover || ov_press, |d| {
                let bg = if ov_press { breadcrumb_press_bg(&p) } else { breadcrumb_hover_bg(&p) };
                d.bg(bg.to_hsla())
            })
            .on_hover({
                let hid = ov_id.clone();
                move |entered: &bool, window, cx| {
                    set_flag(&hid, "hover", *entered, window, cx);
                }
            })
            .on_mouse_down(MouseButton::Left, {
                let pid = ov_id.clone();
                move |_: &gpui_kit::MouseDownEvent, window, cx| {
                    set_flag(&pid, "press", true, window, cx);
                }
            })
            .on_mouse_up(MouseButton::Left, {
                let pid = ov_id.clone();
                move |_: &gpui_kit::MouseUpEvent, window, cx| {
                    set_flag(&pid, "press", false, window, cx);
                }
            })
            .a11y_role(a11y::Role::Button)
            .a11y_id(a11y::id("breadcrumb", &format!("{}/overflow", self.id)))
            .a11y_label_key(a11y::KEY_BREADCRUMB_OVERFLOW)
            .a11y_expanded(is_open)
            // Enter = showMenu（eventFilter 直译）。capture 下压 + 开/合判定
            // 独立：再点 = 关（menu.rs DropdownMenuArea 同款竞态对策）；不走
            // on_click 以避开「menu 外点 dismiss → click 再 toggle」双触发。
            .on_key_down({
                let ov_focus = st.overflow_focus.clone();
                move |event: &KeyDownEvent, window, cx| {
                    let Some(ov_focus) = ov_focus.clone() else {
                        return;
                    };
                    if event.keystroke.key != "enter" {
                        return;
                    }
                    cx.stop_propagation();
                    toggle_overflow_menu(
                        &ms_for_toggle,
                        &ov_focus,
                        first_for_menu,
                        &items_for_menu,
                        &on_item_click_for_menu,
                        window,
                        cx,
                    );
                }
            })
            .child("\u{2026}");

        // 开/合：capture 相位抢在已开菜单的 out 关闭之前（DropdownMenuArea
        // 同款）；锚点 = 按钮左下角（prepaint 每帧回写，QToolButton 菜单位）。
        ov_btn = ov_btn.capture_any_mouse_down({
            let ms = menu_state.clone();
            let ov_focus = st.overflow_focus.clone();
            let first = placement.first;
            let items = st.items.clone();
            let cb = self.on_item_click.clone();
            move |_: &gpui_kit::MouseDownEvent, window, cx| {
                let Some(ov_focus) = ov_focus.clone() else {
                    return;
                };
                cx.stop_propagation();
                toggle_overflow_menu(&ms, &ov_focus, first, &items, &cb, window, cx);
            }
        });
        if let Some(focus) = st.overflow_focus.clone() {
            ov_btn = ov_btn.track_focus(&focus);
        }
        let ov_focused_ring = ov_focused;
        let ov_btn = if ov_focused_ring {
            ov_btn.child(
                div()
                    .absolute()
                    .left(px(BREADCRUMB_FOCUS_INSET as f32))
                    .top(px(BREADCRUMB_FOCUS_INSET as f32))
                    .right(px(BREADCRUMB_FOCUS_INSET as f32))
                    .bottom(px(BREADCRUMB_FOCUS_INSET as f32))
                    .border_1()
                    .rounded(px(radius))
                    .border_color(ink.to_hsla()),
            )
        } else {
            ov_btn
        };
        // 焦点框要 absolute 于按钮盒：包一层 relative（并承载锚点回写）。
        let ov_anchor_target = menu_state.clone();
        let overflow = div()
            .relative()
            .flex_shrink_0()
            .when(placement.overflow, |d| d.child(ov_btn))
            // 锚点回写：bounds[0] = 按钮盒（窗口坐标）。
            .on_children_prepainted(move |bounds: Vec<Bounds<Pixels>>, _window, cx| {
                if let Some(b) = bounds.first() {
                    ov_anchor_target.update(cx, |ms, _| {
                        ms.anchor = Some(point(b.origin.x, b.bottom()));
                    });
                }
            });

        // ---- 行装配：[溢出][分隔][条目][分隔][条目]… ----
        // 分隔符按显示序穿插（溢出按钮后一条 + 相邻条目间）；x 序列在
        // placement.separators 仅供单测锚。
        let ov_visible = placement.overflow && !measuring;
        let first_visible = placement.first;
        let state_for_measure = self.state.clone();
        let mut row = div().w_full().h_full().flex().flex_row().items_center();
        if ov_visible {
            row = row
                .child(overflow)
                .child(separator_element(&self.id, first_visible, &ink));
        }
        for (k, &(idx, _, w)) in placement.items.iter().enumerate() {
            if k > 0 {
                row = row.child(separator_element(&self.id, idx, &ink));
            }
            row = row.child(crumb_element(
                &self.id,
                idx,
                w,
                n,
                &st,
                &ink,
                &p,
                self.on_item_click.clone(),
                measuring,
                state_for_measure.clone(),
                window,
                cx,
            ));
        }

        // 键盘导航：Left/Right/Home/End（NoModifier）在可见项间移动焦点；
        // 菜单开着时不接管（方向键归 PopupMenu 条目导航）。
        let nav_state = self.state.clone();
        let nav_menu = menu_state.clone();
        let nav = move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
            if nav_menu.read(cx).layer.is_open() {
                return;
            }
            let key = match event.keystroke.key.as_str() {
                "left" => Some(BreadcrumbNavKey::Left),
                "right" => Some(BreadcrumbNavKey::Right),
                "home" => Some(BreadcrumbNavKey::Home),
                "end" => Some(BreadcrumbNavKey::End),
                _ => None,
            };
            let Some(key) = key else { return };
            let m = &event.keystroke.modifiers;
            if m.control || m.alt || m.shift || m.platform || m.function {
                return;
            }
            let s = nav_state.read(cx);
            // 可见序列 = [溢出?] + 条目[first..]，与 Qt visible 列表一致。
            let mut order: Vec<FocusHandle> = Vec::new();
            if ov_visible {
                if let Some(f) = s.overflow_focus.clone() {
                    order.push(f);
                }
            }
            order.extend(s.crumb_focus.iter().skip(first_visible).cloned());
            let focused = window.focused(cx);
            let cur = focused.as_ref().and_then(|g| order.iter().position(|f| f == g));
            let Some(cur) = cur else {
                return;
            };
            let next = breadcrumb_nav_step(cur, order.len(), key, false);
            if let Some(f) = order.get(next) {
                window.focus(f, cx);
                cx.stop_propagation();
            }
        };

        let mut outer = div()
            .id(self.id.clone())
            .w_full()
            .h(px(bar_h))
            .overflow_hidden()
            .on_key_down(nav);
        outer = outer.child(measure_wrap.child(row));
        outer = outer.children({
            let layer_id = child_id(&self.id, "layer");
            let fallback_focus = st
                .overflow_focus
                .clone()
                .unwrap_or_else(|| cx.focus_handle());
            let (_, on_measure) =
                breadcrumb_menu_callbacks(&menu_state, fallback_focus.clone(), fallback_focus);
            menu_state
                .read(cx)
                .layer
                .render_layer(&layer_id, on_measure, window, cx)
        });
        outer
    }
}

/// 开/合溢出菜单（InstantPopup 语义）：开着 → close；否则按 CloneEllipsis
/// 逆序（最近的父级在最上方）重建菜单实体并贴按钮左下角打开。
fn toggle_overflow_menu(
    ms: &Entity<BreadcrumbMenuState>,
    ov_focus: &FocusHandle,
    first: usize,
    items: &[SharedString],
    on_item_click: &Option<Rc<dyn Fn(usize, &mut Window, &mut App)>>,
    window: &mut Window,
    cx: &mut App,
) {
    ms.update(cx, |ms, cx| {
        if ms.layer.is_open() {
            ms.layer.close(window, cx);
            return;
        }
        let anchor = ms.anchor.unwrap_or_default();
        let items_owned: Vec<SharedString> = items.to_vec();
        let cb = on_item_click.clone();
        let menu = PopupMenu::build(window, cx, move |menu, _window, _cx| {
            let mut built = menu;
            for i in (0..first).rev() {
                let Some(text) = items_owned.get(i) else { continue };
                let item_cb = cb.clone();
                built = built.item(PopupMenuItem::new(text.clone()).on_click(
                    move |_: &ClickEvent, window, cx| {
                        if let Some(handler) = &item_cb {
                            handler(i, window, cx);
                        }
                    },
                ));
            }
            built
        });
        let menu_focus = menu.focus_handle(cx);
        let entity = cx.entity();
        let (on_dismiss, _) = breadcrumb_menu_callbacks(&entity, ov_focus.clone(), menu_focus);
        ms.layer.open(menu, anchor, on_dismiss, window, cx);
    });
}

/// chevron 分隔符（16 宽区，字形居中）：canvas 折线，色 = α×0.65。
fn separator_element(id: &ElementId, idx: usize, ink: &DtkColor) -> gpui_kit::Stateful<gpui_kit::Div> {
    let color = breadcrumb_separator_color(*ink).to_hsla();
    let sep_id = child_id(id, format!("sep-{idx}"));
    div()
        .id(sep_id)
        .w(px(BREADCRUMB_SEPARATOR_WIDTH as f32))
        .h_full()
        .flex_shrink_0()
        .relative()
        .child(
            canvas(
                move |bounds, _, _| bounds,
                move |bounds, _, window, _| {
                    let ox = f64::from(bounds.origin.x);
                    let oy = f64::from(bounds.origin.y);
                    let w = f64::from(bounds.size.width);
                    let h = f64::from(bounds.size.height);
                    let pts = breadcrumb_chevron_points(ox + w / 2.0, oy + h / 2.0);
                    let mut b = PathBuilder::stroke(px(1.5));
                    b.move_to(point(px(pts[0].0 as f32), px(pts[0].1 as f32)));
                    b.line_to(point(px(pts[1].0 as f32), px(pts[1].1 as f32)));
                    b.line_to(point(px(pts[2].0 as f32), px(pts[2].1 as f32)));
                    if let Ok(path) = b.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
}

/// 条目（QToolButton autoRaise 直译）：只读末项加粗不连 click；祖先 hover/
/// 按下 subtle 卡片底 + 点击上报；文本 truncate 省略；焦点框内缩 1。
#[allow(clippy::too_many_arguments)]
fn crumb_element(
    id: &ElementId,
    idx: usize,
    w: f64,
    count: usize,
    st: &BreadcrumbBarState,
    ink: &DtkColor,
    p: &Palette,
    on_item_click: Option<Rc<dyn Fn(usize, &mut Window, &mut App)>>,
    measuring: bool,
    measure_state: Entity<BreadcrumbBarState>,
    window: &mut Window,
    cx: &App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let crumb_id = child_id(id, format!("crumb-{idx}"));
    let current = idx + 1 == count;
    let hover = read_flag(&crumb_id, "hover", cx);
    let pressed = read_flag(&crumb_id, "press", cx);
    let focused = st
        .crumb_focus
        .get(idx)
        .map(|f| f.is_focused(window))
        .unwrap_or(false);
    let text = st.items.get(idx).cloned().unwrap_or_default();
    let radius = BREADCRUMB_ITEM_CORNER_RADIUS as f32;
    let interactive = !current;
    let text_color = breadcrumb_item_text_color(*ink, current, hover && interactive);

    let mut crumb = div()
        .id(crumb_id.clone())
        .when(!measuring, |d| d.w(px(w.max(0.0) as f32)))
        .h(px(BREADCRUMB_ITEM_HEIGHT as f32))
        .flex_shrink_0()
        .flex()
        .items_center()
        .pl(px(BREADCRUMB_ITEM_H_PADDING as f32))
        .pr(px(BREADCRUMB_ITEM_H_PADDING as f32))
        .rounded(px(radius))
        .min_w_0()
        .when(current, |d| d.cursor_default())
        .when(!current, |d| d.cursor_pointer())
        .when(interactive && (hover || pressed), |d| {
            let bg = if pressed { breadcrumb_press_bg(p) } else { breadcrumb_hover_bg(p) };
            d.bg(bg.to_hsla())
        })
        .on_hover({
            let hid = crumb_id.clone();
            move |entered: &bool, window, cx| {
                set_flag(&hid, "hover", *entered, window, cx);
            }
        })
        .on_mouse_down(MouseButton::Left, {
            let pid = crumb_id.clone();
            move |_: &gpui_kit::MouseDownEvent, window, cx| {
                set_flag(&pid, "press", true, window, cx);
            }
        })
        .on_mouse_up(MouseButton::Left, {
            let pid = crumb_id.clone();
            move |_: &gpui_kit::MouseUpEvent, window, cx| {
                set_flag(&pid, "press", false, window, cx);
            }
        })
        .a11y_role(a11y::Role::Button)
        .a11y_id(a11y::id("breadcrumb", &format!("{}/item-{idx}", id)))
        .a11y_label(text.clone());

    // 祖先项点击（末项只读，不连 clicked）；Enter/Space 激活由 gpui 内建
    // track_focus+on_click 链路承担（expander T16 同款；Qt Enter→click 经
    // eventFilter，末项 click() 无连接 = 无操作，与 gpui 无 on_click 等价）。
    if !current {
        let cb = on_item_click.clone();
        crumb = crumb.on_click(move |_: &ClickEvent, window, cx| {
            if let Some(handler) = &cb {
                handler(idx, window, cx);
            }
        });
    }
    if let Some(focus) = st.crumb_focus.get(idx).cloned() {
        crumb = crumb.track_focus(&focus);
    }

    // truncate（nowrap + ellipsis + overflow_hidden）= fm.elidedText 直译。
    // 测量帧用 prepaint 回写文本布局真值宽（flex_shrink_0 保自然宽不被行
    // 收缩干扰）；测量只发生在无显式宽的帧（收敛后停写，无反馈环）。
    let text_inner = {
        let measure_state = measure_state.clone();
        div()
            .min_w_0()
            .flex_shrink_0()
            .truncate()
            .text_size(px(BREADCRUMB_FONT_SIZE as f32))
            .line_height(px(20.0))
            .font_weight(if current { gpui_kit::FontWeight::BOLD } else { gpui_kit::FontWeight::NORMAL })
            .text_color(text_color.to_hsla())
            .child(text.to_string())
            .when(measuring, |d| {
                d.on_children_prepainted(
                    move |bounds: Vec<Bounds<Pixels>>, window: &mut Window, cx: &mut App| {
                        let Some(b) = bounds.first() else {
                            return;
                        };
                        let w = f64::from(b.size.width);
                        let prev = measure_state.read(cx).item_natural.get(idx).copied();
                        if prev.is_none_or(|prev| (prev - w).abs() > 0.5) {
                            measure_state.update(cx, |s, _| {
                                if idx < s.item_natural.len() {
                                    s.item_natural[idx] = w;
                                }
                            });
                            window.defer(cx, |window, _cx| window.refresh());
                        }
                    },
                )
            })
    };
    crumb = crumb.child(text_inner);

    if focused {
        crumb = crumb.child(
            div()
                .absolute()
                .left(px(BREADCRUMB_FOCUS_INSET as f32))
                .top(px(BREADCRUMB_FOCUS_INSET as f32))
                .right(px(BREADCRUMB_FOCUS_INSET as f32))
                .bottom(px(BREADCRUMB_FOCUS_INSET as f32))
                .border_1()
                .rounded(px(radius))
                .border_color(ink.to_hsla()),
        );
    }
    crumb
}

// ---------------------------------------------------------------------------
// 单测（规格常量 / 溢出算法 / 布局 / 颜色分级 / 键盘导航）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use theme::palette::standard_palette;

    #[test]
    fn breadcrumb_constants_match_source() {
        // exbreadcrumbbar.cpp 匿名 namespace 常量 + setupUi 字号。
        assert_eq!(BREADCRUMB_SEPARATOR_WIDTH, 16.0);
        assert_eq!(BREADCRUMB_ITEM_H_PADDING, 8.0);
        assert_eq!(BREADCRUMB_ITEM_HEIGHT, 28.0);
        assert_eq!(BREADCRUMB_ITEM_CORNER_RADIUS, 4.0);
        assert_eq!(BREADCRUMB_FONT_SIZE, 14.0);
        assert_eq!(BREADCRUMB_BAR_MIN_HEIGHT, 32.0);
        assert_eq!(BREADCRUMB_OVERFLOW_MIN_WIDTH, 28.0);
        assert_eq!(BREADCRUMB_FOCUS_INSET, 1.0);
        // alpha 系数（TextFillColorSecondary ≈ 72% / 分隔符 ≈ 65%）。
        assert!((BREADCRUMB_SECONDARY_ALPHA - 0.72).abs() < 1e-9);
        assert!((BREADCRUMB_SEPARATOR_ALPHA - 0.65).abs() < 1e-9);
        // 条目自然宽 = 文本 + 16；完整条宽 = Σ + (n−1)×16。
        assert_eq!(breadcrumb_item_width(100.0), 116.0);
        assert_eq!(breadcrumb_size_hint_width(&[100.0, 80.0, 60.0]), 272.0);
        assert_eq!(breadcrumb_size_hint_width(&[]), 0.0);
        assert_eq!(breadcrumb_size_hint_width(&[50.0]), 50.0);
    }

    #[test]
    fn breadcrumb_colors_match_source_table() {
        let light = standard_palette(ColorType::Light);
        let dark = standard_palette(ColorType::Dark);
        // hover/按下 subtle 卡片：亮黑 α15/24、暗白 α18/24。
        assert_eq!(breadcrumb_hover_bg(&light).to_hex(), "#0000000F");
        assert_eq!(breadcrumb_press_bg(&light).to_hex(), "#00000018");
        assert_eq!(breadcrumb_hover_bg(&dark).to_hex(), "#FFFFFF12");
        assert_eq!(breadcrumb_press_bg(&dark).to_hex(), "#FFFFFF18");
    }

    #[test]
    fn breadcrumb_text_color_tiers() {
        let base = DtkColor::rgba(0.2, 0.4, 0.6, 1.0);
        // current / hover = 100% 主文字色；常规祖先 α×0.72。
        assert_eq!(breadcrumb_item_text_color(base, true, false), base);
        assert_eq!(breadcrumb_item_text_color(base, false, true), base);
        let normal = breadcrumb_item_text_color(base, false, false);
        assert!((normal.a - 0.72).abs() < 1e-9);
        assert!((normal.r - base.r).abs() < 1e-9);
        // 分隔符恒 α×0.65（hover 与否都一样——Qt 分隔符不吃 hover）。
        let sep = breadcrumb_separator_color(base);
        assert!((sep.a - 0.65).abs() < 1e-9);
    }

    #[test]
    fn breadcrumb_overflow_first_follows_breadcrumb_layout() {
        let sep = BREADCRUMB_SEPARATOR_WIDTH;
        // 放得下 / 单条目：不溢出。
        assert_eq!(breadcrumb_overflow_first(&[60.0; 3], 1000.0, 28.0), 0);
        assert_eq!(breadcrumb_overflow_first(&[200.0], 100.0, 28.0), 0);
        // hint 288 ≤ 300：不溢出。
        assert_eq!(breadcrumb_overflow_first(&[60.0; 4], 300.0, 28.0), 0);
        // hint 288 > 300−88：first=3 → used=104；104+76=180 ≤ 200 → first=2；
        // 180+76=256 > 200 停 → first=2（菜单含 0/1，可见 2/3）。
        assert_eq!(breadcrumb_overflow_first(&[60.0; 4], 200.0, 28.0), 2);
        // [50;4] 可用 230：迭代到下界 1（首项必入菜单，可见 ≥2）。
        assert_eq!(breadcrumb_overflow_first(&[50.0; 4], 230.0, 28.0), 1);
        let _ = sep;
    }

    #[test]
    fn breadcrumb_layout_matches_qt_placement() {
        // 不溢出：x 累加 + 条目间分隔符 [60,136]。
        let full = breadcrumb_layout(&[60.0; 3], 1000.0, 28.0);
        assert_eq!(full.first, 0);
        assert!(!full.overflow);
        assert_eq!(full.items, vec![(0, 0.0, 60.0), (1, 76.0, 60.0), (2, 152.0, 60.0)]);
        assert_eq!(full.separators, vec![60.0, 136.0]);
        // 溢出：[ov 28][sep][条1][sep][条2] 恰好填满 180。
        let ov = breadcrumb_layout(&[60.0; 3], 180.0, 28.0);
        assert_eq!(ov.first, 1);
        assert!(ov.overflow);
        assert_eq!(ov.overflow_w, 28.0);
        assert_eq!(ov.items, vec![(1, 44.0, 60.0), (2, 120.0, 60.0)]);
        assert_eq!(ov.separators, vec![28.0, 104.0]);
        // 末项钳宽：条2 自然 200 → 钳到 100−44=56（唯一被钳条目）。
        let clamp = breadcrumb_layout(&[40.0, 200.0], 100.0, 28.0);
        assert_eq!(clamp.first, 1);
        assert_eq!(clamp.items, vec![(1, 44.0, 56.0)]);
        // 单条目钳宽：不溢出但钳到可用宽。
        let single = breadcrumb_layout(&[200.0], 100.0, 28.0);
        assert_eq!(single.items, vec![(0, 0.0, 100.0)]);
        assert_eq!(single.separators, Vec::<f64>::new());
        // 可用宽 0：进入溢出分支（hint > 0），首项入菜单、末项钳 0。
        let zero = breadcrumb_layout(&[60.0; 2], 0.0, 28.0);
        assert_eq!(zero.first, 1);
        assert!(zero.overflow);
        assert_eq!(zero.items, vec![(1, 16.0, 0.0)]);
        assert_eq!(zero.separators, vec![0.0]);
    }

    #[test]
    fn breadcrumb_nav_step_clamps_like_qt() {
        let count = 5;
        // Left：0 处钳 0；Right：末尾钳末尾；Home/End 直达。
        assert_eq!(breadcrumb_nav_step(0, count, BreadcrumbNavKey::Left, false), 0);
        assert_eq!(breadcrumb_nav_step(2, count, BreadcrumbNavKey::Left, false), 1);
        assert_eq!(breadcrumb_nav_step(4, count, BreadcrumbNavKey::Right, false), 4);
        assert_eq!(breadcrumb_nav_step(2, count, BreadcrumbNavKey::Right, false), 3);
        assert_eq!(breadcrumb_nav_step(2, count, BreadcrumbNavKey::Home, false), 0);
        assert_eq!(breadcrumb_nav_step(2, count, BreadcrumbNavKey::End, false), 4);
        // RTL：Left/Right 反转（Qt isRightToLeft 分支）。
        assert_eq!(breadcrumb_nav_step(0, count, BreadcrumbNavKey::Left, true), 1);
        assert_eq!(breadcrumb_nav_step(4, count, BreadcrumbNavKey::Right, true), 3);
        // 越界 current 钳制 / 空序列返回 0。
        assert_eq!(breadcrumb_nav_step(9, count, BreadcrumbNavKey::Right, false), 4);
        assert_eq!(breadcrumb_nav_step(0, 0, BreadcrumbNavKey::End, false), 0);
    }

    #[test]
    fn breadcrumb_chevron_points_point_right() {
        let pts = breadcrumb_chevron_points(8.0, 16.0);
        // 顶点朝右（apex.x > 两臂 x），臂对称。
        assert!(pts[1].0 > pts[0].0 && pts[1].0 > pts[2].0);
        assert!((pts[0].1 - 12.5).abs() < 1e-9);
        assert!((pts[2].1 - 19.5).abs() < 1e-9);
    }

    #[test]
    fn breadcrumb_state_items_transition_and_handle_sync() {
        let mut s = BreadcrumbBarState {
            items: Vec::new(),
            item_natural: Vec::new(),
            crumb_focus: Vec::new(),
            overflow_focus: None,
        };
        // 变化才返回 true；同值 no-op。
        assert!(s.apply_items(vec!["a".into(), "b".into()]));
        assert!(!s.apply_items(vec!["a".into(), "b".into()]));
        assert!(s.apply_items(vec!["a".into()]));
        assert_eq!(s.items.len(), 1);
    }
}
