//! ToolBar + StatusBar（QToolBar/QStatusBar 语义直译）——工具条与状态栏（T12/A14）。
//!
//! 真值来源：
//! - **DTK6 oracle 探针（`/tmp/probe-toolbar/probe.cpp`，chameleon 实机亮/暗双跑）**：
//!   chameleon **直接继承 QCommonStyle**（非 fusion），libchameleon.so 无任何
//!   ToolBar/StatusBar/SizeGrip 符号（nm 全零）——dstyle.cpp 仅覆写
//!   `PM_ToolBarIconSize=16`，其余全部落 Qt 基类绘制。
//!   PM 真值（亮暗一致）：HandleExtent=8、SeparatorExtent=6、FrameWidth=1、
//!   ItemMargin=0、ItemSpacing=4 → 布局边距 = ItemMargin(0)+FrameWidth(1) = 1。
//!   QToolBar 实窗（movable，两按钮+分隔）：handle 槽 `SE_ToolBarHandle`
//!   =(1,1,8,39)；按钮 39 高、x=9（handle 后**无间距**，条目间 4）；
//!   分隔 6×39 两侧间距 4（按钮 [9, 86, 96] 起点逐位吻合，单测锚）。
//!   像素：工具栏底 = **Button 角色**（#e5e5e5/#444444）+ 1px 微凸边
//!   （顶 = palette Light #e6e6e6/#484848、底 = palette Dark #e3e3e3/#414141
//!   ——qcommonstyle `CE_ToolBar` = `PE_PanelToolBar`（空绘制）+
//!   qDrawShadePanel(raised) Button 刷填充，与 crate 调色板表逐位闭环）；
//!   handle = 两根 3px shade 条（槽内 x=2/5、y=2..h−4，qDrawShadePanel
//!   raised），亮色 ±2/255 近不可见、暗色 +4/−3 可见凹槽；分隔 = 中央
//!   1px shade 线对（qDrawShadeLine sunken：dark 左/light 右），极淡。
//!   QStatusBar 实窗：高 29（默认字体 fm 24 + 顶 3 + 底 2）；常规项 x=2、
//!   间距 6；永久项右缘贴 grip.x−6；sizegrip 16×16 贴底右（y=13..29，
//!   **无视顶/底内距**——reformat 把 resizer 加在外层 hbox 并 AlignBottom）；
//!   `showMessage` 隐藏常规项、消息文本画在 x=6..右钳位（window_text 色、
//!   单行、垂直居中），`clearMessage` 恢复（`hideOrShow` 只切可见性，
//!   timeout>0 起 QTimer 自动清除）；底色实测 #ffffff/#242424（与 Window
//!   #f8f8f8/#252525 差 1..7 灰阶、机制无符号级真值——语义取 window 角色，
//!   差异在案）；条目凹框（`PE_FrameStatusBarItem` sunken 1px）实测近不可见
//!   ——诚实简化不复刻。
//! - **CE_SizeGrip**（qcommonstyle）：sw=min(w,h)=16、步距 s=sw/3=5，4 组
//!   对角线三元组（light 在 −1 偏移 + dark 在 0/+1），从角点 (0,sw)→(sw,0)
//!   逐级内收（(4,16)→(16,4)、(9,16)→(16,9)、(14,16)→(16,14)）——放大裁片
//!   双主题可见淡对角线。grip 光标 = nwse-resize。
//! - **Qt 语义**（本地 qt5.15 源码 qtoolbar.cpp/qstatusbar.cpp）：
//!   `messageChanged` 信号由宿主在调用点自派（本 crate 无信号机制）；
//!   `sizeGripEnabled` 缺省 true；工具栏 orientation 可切（水平缺省）。
//! - **Fluent 参照**（fluentui3style.cpp L3560/L3594/L7271，仅参照不采用）：
//!   CE_ToolBar 空绘制、把手点阵（r1 step4 2..5 点）、分隔线 margin
//!   =max(6,h×0.22)——视觉口径仍 DTK（chameleon 真值优先）。
//! - 简化在案：浮置/拖动移位（QToolBar movable 拖拽把手挪条）不移植
//!   （handle 仅视觉，无交互无光标）；溢出扩展按钮（QToolBarExtension）
//!   不移植（overflow_hidden 裁剪，T11 同法）；`PM_ToolBarIconSize=16`
//!   由 ToolButton 自身消费，ToolBar 不重复接 iconSize；状态栏 strut
//!   定高（Qt 会在条目变高后 reformat 抬杆——宿主可 `height()` 覆盖）；
//!   状态栏 sizegrip 仅视觉+光标（窗口 resize 由 WM 管辖，不接线）。

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    canvas, div, point, px, AnyElement, App, Bounds, Context, CursorStyle, ElementId, Entity,
    IntoElement, PathBuilder, Pixels, RenderOnce, SharedString, Window,
};

use theme::palette::{ColorGroup, Role};
use theme::ActiveDtkTheme;

use crate::a11y::{self, A11yExt as _};
use crate::buttons::child_id;

// ---------------------------------------------------------------------------
// 真值常量（DTK6 oracle + qcommonstyle，单测锚点）
// ---------------------------------------------------------------------------

/// 布局边距 = PM_ToolBarItemMargin(0) + PM_ToolBarFrameWidth(1)。
pub const TOOLBAR_MARGIN: f64 = 1.0;
/// PM_ToolBarHandleExtent（oracle 实测 8）。
pub const TOOLBAR_HANDLE_EXTENT: f64 = 8.0;
/// PM_ToolBarSeparatorExtent（oracle 实测 6）。
pub const TOOLBAR_SEPARATOR_EXTENT: f64 = 6.0;
/// PM_ToolBarItemSpacing（oracle 实测 4；handle 与首条目之间无间距）。
pub const TOOLBAR_ITEM_SPACING: f64 = 4.0;
/// 状态栏顶内距（reformat `vbox->addSpacing(3)`）。
pub const STATUS_BAR_TOP_SPACING: f64 = 3.0;
/// 状态栏底内距（reformat `vbox->addSpacing(2)`）。
pub const STATUS_BAR_BOTTOM_SPACING: f64 = 2.0;
/// 状态栏条目间距（reformat `l->setSpacing(6)`）。
pub const STATUS_BAR_ITEM_SPACING: f64 = 6.0;
/// 状态栏左内缩（reformat `l->addSpacing(2)`）。
pub const STATUS_BAR_LEFT_INSET: f64 = 2.0;
/// 临时消息文本左位（`messageRect` left=6）。
pub const STATUS_BAR_MESSAGE_INSET: f64 = 6.0;
/// 基准文本行高（DTK 默认字体 fm.height，oracle：label 高 24）。
pub const STATUS_BAR_TEXT_LINE: f64 = 24.0;
/// 基准杆高 = fm 24 + 顶 3 + 底 2（oracle 实测 29）。
pub const STATUS_BAR_BASE_HEIGHT: f64 =
    STATUS_BAR_TEXT_LINE + STATUS_BAR_TOP_SPACING + STATUS_BAR_BOTTOM_SPACING;
/// sizegrip 边长（QSizeGrip 16×16，oracle geo 584,13 16x16）。
pub const STATUS_BAR_GRIP_SIZE: f64 = 16.0;

// ---------------------------------------------------------------------------
// 几何真值（纯函数，单测锚点）
// ---------------------------------------------------------------------------

/// 工具栏条目主轴起点（`toolbar_layout` 语义）：首条目起于
/// `margin + handle（movable 时）`（handle 与首条目间**无间距**，
/// oracle：handle 1..9、按钮 x=9）；条目间 `TOOLBAR_ITEM_SPACING`。
/// 返回每条目的起点（槽位紧随其后）。
pub fn toolbar_item_starts(item_extents: &[f64], movable: bool) -> Vec<f64> {
    let mut starts = Vec::with_capacity(item_extents.len());
    let mut cursor = TOOLBAR_MARGIN + if movable { TOOLBAR_HANDLE_EXTENT } else { 0.0 };
    for (i, e) in item_extents.iter().enumerate() {
        if i > 0 {
            cursor += TOOLBAR_ITEM_SPACING;
        }
        starts.push(cursor);
        cursor += e.max(0.0);
    }
    starts
}

/// 内容区主轴总长（两端 margin + handle + 条目 + 间距）。
pub fn toolbar_content_extent(item_extents: &[f64], movable: bool) -> f64 {
    let items: f64 = item_extents.iter().map(|e| e.max(0.0)).sum();
    let gaps = TOOLBAR_ITEM_SPACING * item_extents.len().saturating_sub(1) as f64;
    let handle = if movable { TOOLBAR_HANDLE_EXTENT } else { 0.0 };
    TOOLBAR_MARGIN * 2.0 + handle + items + gaps
}

/// handle 槽内两根 shade 条的槽局部几何 (x, y, w, h)。
/// qcommonstyle `PE_IndicatorToolBarHandle` 直译：水平槽（横条把手）在
/// `x=extent/3=2` 与 `x+3`、`y=2..h−4`；垂直槽对称（`y=2/5`、
/// `x=2..w−4`）。槽尺寸 < 4 时不画（`if rect.height() > 4` 分支）→
/// 返回全 0 并由渲染跳过。
pub fn toolbar_handle_strips(slot_length: f64, horizontal_slot: bool) -> [(f64, f64, f64, f64); 2] {
    let cross_a = 2.0;
    let cross_b = 5.0;
    let along = slot_length - 4.0;
    if along <= 0.0 || slot_length < 4.0 {
        return [(0.0, 0.0, 0.0, 0.0); 2];
    }
    if horizontal_slot {
        // 竖条把手（水平工具栏）：x=2/5，宽 3，y=2..h−4。
        [(cross_a, 2.0, 3.0, along), (cross_b, 2.0, 3.0, along)]
    } else {
        // 横条把手（垂直工具栏）：y=2/5，高 3，x=2..w−4。
        [(2.0, cross_a, along, 3.0), (2.0, cross_b, along, 3.0)]
    }
}

/// 分隔线 shade 对的槽局部位置（qDrawShadeLine sunken：dark 左/light 右，
/// 中线 = extent/2）：返回 (dark_x, light_x)。
pub fn toolbar_separator_pair(extent: f64) -> (f64, f64) {
    let mid = extent / 2.0;
    (mid - 1.0, mid)
}

/// 状态栏杆高（strut 语义）：max(基准文本行高, 条目高) + 顶 3 + 底 2。
pub fn status_bar_height(item_heights: &[f64]) -> f64 {
    let strut = item_heights
        .iter()
        .fold(STATUS_BAR_TEXT_LINE, |acc, h| acc.max(*h));
    strut + STATUS_BAR_TOP_SPACING + STATUS_BAR_BOTTOM_SPACING
}

/// 临时消息右缘钳位（`messageRect` 直译）：min(宽−12, grip.x（可见时）,
/// 首个可见永久项 x−2)。
pub fn status_bar_message_right(
    width: f64,
    grip_x: Option<f64>,
    permanent_first_x: Option<f64>,
) -> f64 {
    let mut right = width - 12.0;
    if let Some(gx) = grip_x {
        right = right.min(gx);
    }
    if let Some(px_x) = permanent_first_x {
        right = right.min(px_x - 2.0);
    }
    right
}

/// CE_SizeGrip 主对角线（BottomRightCorner 直译，sw=min(w,h)、s=sw/3）：
/// 4 条 dark 主线 (x1, y1, x2, y2)；light 线在两端正交 −1 偏移、第二根
/// dark 在 +1（渲染层按三元组展开）。
pub fn status_bar_grip_lines(size: f64) -> Vec<(f64, f64, f64, f64)> {
    if size <= 0.0 {
        return Vec::new();
    }
    // Qt `int s = sw / 3` 整数除法（16→5）。
    let s = (size / 3.0).floor();
    (0..4)
        .map(|i| {
            let off = i as f64 * s;
            (off, size, size, off)
        })
        .collect()
}

/// 定时器令牌是否仍然有效（showMessage 换新消息即作废旧超时）。
pub fn status_bar_token_alive(current: u64, observed: u64) -> bool {
    current == observed
}

// ---------------------------------------------------------------------------
// 状态栏状态实体
// ---------------------------------------------------------------------------

/// 状态栏状态（`showMessage`/`clearMessage` + 超时令牌；每 StatusBar 一个实体）。
pub struct StatusBarState {
    temp_message: Option<SharedString>,
    /// 超时定时器令牌：每次 showMessage/clearMessage 递增，旧回调失效
    /// （Qt 的 QTimer delete 语义等价物）。
    timer_token: u64,
}

impl Default for StatusBarState {
    fn default() -> Self {
        Self::new()
    }
}

impl StatusBarState {
    pub fn new() -> Self {
        Self {
            temp_message: None,
            timer_token: 0,
        }
    }

    /// 当前临时消息（`currentMessage()`；None = 无临时消息，常规项可见）。
    pub fn current_message(&self) -> Option<&SharedString> {
        self.temp_message.as_ref()
    }

    /// `showMessage(message, timeout)`：隐藏常规项并显示临时消息；
    /// `timeout_ms` 为 Some 时到点自动清除（Qt timeout>0 语义；None =
    /// 常驻直到下次调用）。同消息重复调用为 no-op（Qt `d->tempItem ==
    /// message` 早退）。
    pub fn show_message(
        &mut self,
        message: impl Into<SharedString>,
        timeout_ms: Option<u64>,
        cx: &mut Context<Self>,
    ) {
        let message = message.into();
        if self.temp_message.as_ref() == Some(&message) {
            return;
        }
        self.temp_message = Some(message);
        self.timer_token = self.timer_token.wrapping_add(1);
        cx.notify();
        if let Some(ms) = timeout_ms {
            let token = self.timer_token;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(ms)).await;
                let _ = this.update(cx, |s, cx| {
                    if status_bar_token_alive(s.timer_token, token) {
                        s.clear_message(cx);
                    }
                });
            })
            .detach();
        }
    }

    /// `clearMessage()`：清除临时消息、恢复常规项可见。
    pub fn clear_message(&mut self, cx: &mut Context<Self>) {
        if self.temp_message.is_none() {
            return;
        }
        self.temp_message = None;
        self.timer_token = self.timer_token.wrapping_add(1);
        cx.notify();
    }
}

// ---------------------------------------------------------------------------
// ToolBar
// ---------------------------------------------------------------------------

/// 工具栏方向（Qt `Qt::Orientation`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ToolBarOrientation {
    /// 水平条（缺省）：条目左右排布，handle 为竖槽。
    #[default]
    Horizontal,
    /// 垂直条：条目上下排布，handle 为横槽。
    Vertical,
}

/// 工具栏条目（QToolBar action 语义：widget 或 separator）。
pub enum ToolBarItem {
    /// `addSeparator()`：6px 槽位 + 中央 shade 线对。
    Separator,
    /// `addWidget()`：任意元素（ToolButton/PushButton 等，显式尺寸自负）。
    Widget(AnyElement),
}

/// QToolBar：Button 底 + 微凸边 + 可选 handle 槽 + 条目流（DTK6 oracle 真值）。
#[derive(gpui_kit::IntoElement)]
pub struct ToolBar {
    id: ElementId,
    orientation: ToolBarOrientation,
    /// movable 缺省 true（Qt 缺省）——handle 槽 8px 视觉；拖动浮置不移植。
    movable: bool,
    items: Vec<ToolBarItem>,
    width: Option<f64>,
    height: Option<f64>,
}

impl ToolBar {
    /// `id` 在当前视图内必须唯一（a11y id 按它派生）。
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            orientation: ToolBarOrientation::Horizontal,
            movable: true,
            items: Vec::new(),
            width: None,
            height: None,
        }
    }

    /// `addWidget()`。
    pub fn item(mut self, item: impl IntoElement) -> Self {
        self.items.push(ToolBarItem::Widget(item.into_any_element()));
        self
    }

    /// `addSeparator()`。
    pub fn separator(mut self) -> Self {
        self.items.push(ToolBarItem::Separator);
        self
    }

    pub fn orientation(mut self, orientation: ToolBarOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// `setMovable`（把手槽显隐；拖动浮置不在移植范围）。
    pub fn movable(mut self, movable: bool) -> Self {
        self.movable = movable;
        self
    }

    pub fn width(mut self, w: f64) -> Self {
        self.width = Some(w);
        self
    }

    pub fn height(mut self, h: f64) -> Self {
        self.height = Some(h);
        self
    }
}

/// handle shade 条的端边（横条把手 = 左右 1px 满高列；竖条把手 = 上下
/// 1px 满宽行）。
fn strip_edge(vertical_strip: bool, color: gpui_kit::Hsla) -> gpui_kit::AnyElement {
    let base = div()
        .flex_shrink(0.0)
        .bg(color)
        .when(vertical_strip, |d| d.w(px(1.0)).h_full())
        .when(!vertical_strip, |d| d.h(px(1.0)).w_full());
    base.into_any_element()
}

impl RenderOnce for ToolBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let light = p.q(ColorGroup::Normal, Role::Light).to_hsla();
        let dark = p.q(ColorGroup::Normal, Role::Dark).to_hsla();
        let button_bg = p.button().to_hsla();
        let horizontal = self.orientation == ToolBarOrientation::Horizontal;
        let a11y_id = a11y::id("toolbar", &self.id.to_string());

        // 微凸边（qDrawShadePanel raised：顶/左 = Light、底/右 = Dark），
        // 4 条 1px 绝对定位边（容器尺寸 flex 撑满，边随容器伸缩）。
        let bevel = || -> Vec<AnyElement> {
            vec![
                div().absolute().top_0().left_0().right_0().h(px(1.0)).bg(light).into_any_element(),
                div().absolute().bottom_0().left_0().right_0().h(px(1.0)).bg(dark).into_any_element(),
                div().absolute().top_0().bottom_0().left_0().w(px(1.0)).bg(light).into_any_element(),
                div().absolute().top_0().bottom_0().right_0().w(px(1.0)).bg(dark).into_any_element(),
            ]
        };

        // handle 槽（movable 时恒画，qcommonstyle 双 shade 条；亮色 ±2/255
        // 近不可见即 DDE 真值）。无交互无光标（浮置不移植，模块文档在案）。
        let handle = self.movable.then(|| {
            let strip_x = toolbar_handle_strips(f64::MAX, horizontal);
            // 槽主轴长度渲染期未知——条沿 inset 2 双向定位（等价 y=2..h−4），
            // 横向偏移取真值 2/5。
            let (a_off, b_off) = if horizontal {
                (strip_x[0].0, strip_x[1].0)
            } else {
                (strip_x[0].1, strip_x[1].1)
            };
            let strip = |off: f64| -> gpui_kit::AnyElement {
                div()
                    .absolute()
                    .when(horizontal, |d| {
                        d.left(px(off as f32))
                            .top(px(2.0))
                            .bottom(px(2.0))
                            .w(px(3.0))
                            .flex()
                            .flex_row()
                    })
                    .when(!horizontal, |d| {
                        d.top(px(off as f32))
                            .left(px(2.0))
                            .right(px(2.0))
                            .h(px(3.0))
                            .flex()
                            .flex_col()
                    })
                    // shade 条 3px：Light 1px | 中透 | Dark 1px（raised 边，
                    // 端边 1px 近似 qDrawShadePanel，省 2 角素在案）。
                    .child(strip_edge(horizontal, light))
                    .child(
                        div()
                            .flex_grow_1()
                            .when(horizontal, |d| d.h_full())
                            .when(!horizontal, |d| d.w_full()),
                    )
                    .child(strip_edge(horizontal, dark))
                    .into_any_element()
            };
            div()
                .flex_shrink(0.0)
                .relative()
                .overflow_hidden()
                .when(horizontal, |d| d.w(px(TOOLBAR_HANDLE_EXTENT as f32)).self_stretch())
                .when(!horizontal, |d| d.h(px(TOOLBAR_HANDLE_EXTENT as f32)).self_stretch())
                .child(strip(a_off))
                .child(strip(b_off))
        });

        // 条目流：条目间 4px 显式间隔（T11 教训：显式尺寸子元素
        // flex_shrink(0) 由各条目自负；容器 overflow_hidden 裁溢出）。
        let mut flow = div()
            .flex()
            .flex_grow_1()
            .min_w_0()
            .min_h_0()
            .when(horizontal, |d| d.flex_row().h_full())
            .when(!horizontal, |d| d.flex_col().w_full())
            .overflow_hidden();
        let mut pending: Vec<gpui_kit::AnyElement> = Vec::new();
        let mut first = true;
        for item in self.items {
            if !first {
                let spacer = div()
                    .flex_shrink(0.0)
                    .when(horizontal, |d| d.w(px(TOOLBAR_ITEM_SPACING as f32)))
                    .when(!horizontal, |d| d.h(px(TOOLBAR_ITEM_SPACING as f32)));
                pending.push(spacer.into_any_element());
            }
            first = false;
            match item {
                ToolBarItem::Separator => {
                    let (dark_x, light_x) = toolbar_separator_pair(TOOLBAR_SEPARATOR_EXTENT);
                    let sep = div()
                        .flex_shrink(0.0)
                        .relative()
                        .overflow_hidden()
                        .when(horizontal, |d| {
                            d.w(px(TOOLBAR_SEPARATOR_EXTENT as f32)).self_stretch()
                        })
                        .when(!horizontal, |d| {
                            d.h(px(TOOLBAR_SEPARATOR_EXTENT as f32)).self_stretch()
                        })
                        .child(
                            div()
                                .absolute()
                                .when(horizontal, |d| {
                                    d.left(px(dark_x as f32)).top_0().bottom_0().w(px(1.0))
                                })
                                .when(!horizontal, |d| {
                                    d.top(px(dark_x as f32)).left_0().right_0().h(px(1.0))
                                })
                                .bg(dark),
                        )
                        .child(
                            div()
                                .absolute()
                                .when(horizontal, |d| {
                                    d.left(px(light_x as f32)).top_0().bottom_0().w(px(1.0))
                                })
                                .when(!horizontal, |d| {
                                    d.top(px(light_x as f32)).left_0().right_0().h(px(1.0))
                                })
                                .bg(light),
                        );
                    pending.push(sep.into_any_element());
                }
                ToolBarItem::Widget(w) => pending.push(w),
            }
        }
        for child in pending {
            flow = flow.child(child);
        }

        let mut box_ = div()
            .id(self.id.clone())
            .a11y_role(a11y::Role::Toolbar)
            .a11y_id(a11y_id)
            .a11y_label_key(a11y::KEY_TOOLBAR)
            .relative()
            .overflow_hidden()
            .flex()
            .bg(button_bg)
            .p(px(TOOLBAR_MARGIN as f32))
            .when(horizontal, |d| d.flex_row())
            .when(!horizontal, |d| d.flex_col())
            .when_some(self.width, |d, w| d.w(px(w as f32)))
            .when_some(self.height, |d, h| d.h(px(h as f32)));
        box_ = box_.children(bevel());
        if let Some(handle) = handle {
            box_ = box_.child(handle);
        }
        box_.child(flow)
    }
}

// ---------------------------------------------------------------------------
// StatusBar
// ---------------------------------------------------------------------------

/// QStatusBar：常规项（左，临时消息期隐藏）+ 永久项（右）+ sizegrip。
#[derive(gpui_kit::IntoElement)]
pub struct StatusBar {
    id: ElementId,
    state: Entity<StatusBarState>,
    /// `addWidget()`（常规；临时消息显示期间隐藏）。
    items: Vec<AnyElement>,
    /// `addPermanentWidget()`（右；不受临时消息影响）。
    permanent: Vec<AnyElement>,
    /// `sizeGripEnabled`（Qt 缺省 true）。
    size_grip: bool,
    height: Option<f64>,
}

impl StatusBar {
    pub fn new(id: impl Into<ElementId>, state: &Entity<StatusBarState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            items: Vec::new(),
            permanent: Vec::new(),
            size_grip: true,
            height: None,
        }
    }

    /// `addWidget()`。
    pub fn item(mut self, item: impl IntoElement) -> Self {
        self.items.push(item.into_any_element());
        self
    }

    /// `addPermanentWidget()`。
    pub fn permanent(mut self, item: impl IntoElement) -> Self {
        self.permanent.push(item.into_any_element());
        self
    }

    /// `setSizeGripEnabled`。
    pub fn size_grip(mut self, on: bool) -> Self {
        self.size_grip = on;
        self
    }

    pub fn height(mut self, h: f64) -> Self {
        self.height = Some(h);
        self
    }
}

impl RenderOnce for StatusBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let light = p.q(ColorGroup::Normal, Role::Light).to_hsla();
        let dark = p.q(ColorGroup::Normal, Role::Dark).to_hsla();
        let window_bg = p.window().to_hsla();
        let window_text = p.window_text().to_hsla();
        let has_message = self.state.read(cx).current_message().is_some();
        let temp_message = self
            .state
            .read(cx)
            .current_message()
            .cloned()
            .unwrap_or_default();
        let height = self.height.unwrap_or(STATUS_BAR_BASE_HEIGHT);
        let a11y_id = a11y::id("status_bar", &self.id.to_string());

        // 内容行：顶 3 / 底 2 / 左缩 2 / 间距 6（reformat 直译）。常规项在
        // 临时消息期不渲染（hideOrShow 只切可见性）；消息文本 ml4 到 x=6
        // （messageRect left=6）、单行截断（Qt TextSingleLine + 右钳位语义）。
        let mut content = div()
            .flex()
            .flex_row()
            .flex_grow_1()
            .min_w_0()
            .items_center()
            .overflow_hidden()
            .gap(px(STATUS_BAR_ITEM_SPACING as f32))
            .pl(px(STATUS_BAR_LEFT_INSET as f32))
            .pt(px(STATUS_BAR_TOP_SPACING as f32))
            .pb(px(STATUS_BAR_BOTTOM_SPACING as f32));
        if has_message {
            content = content.child(
                div()
                    .min_w_0()
                    .flex_grow_1()
                    .ml(px(
                        (STATUS_BAR_MESSAGE_INSET - STATUS_BAR_LEFT_INSET) as f32,
                    ))
                    .text_size(px(13.))
                    .text_color(window_text)
                    .truncate()
                    .child(temp_message.to_string()),
            );
        } else {
            for item in self.items {
                content = content.child(item);
            }
            content = content.child(div().flex_grow_1());
        }
        for item in self.permanent {
            content = content.child(item);
        }

        let mut box_ = div()
            .id(self.id.clone())
            .a11y_role(a11y::Role::Footer)
            .a11y_id(a11y_id)
            .a11y_label_key(a11y::KEY_STATUS_BAR)
            .relative()
            .flex()
            .flex_row()
            .bg(window_bg)
            .gap(px(STATUS_BAR_ITEM_SPACING as f32))
            .h(px(height as f32));
        box_ = box_.child(content);

        // sizegrip：16×16 贴底右（无视顶/底内距——Qt 把 resizer 加在外层
        // hbox AlignBottom）；4 组对角线三元组（CE_SizeGrip 直译）；仅视觉
        // + nwse 光标（窗口 resize 由 WM 管辖，不接线）。
        if self.size_grip {
            let grip_light = light;
            let grip_dark = dark;
            let grip = canvas(
                |_, _, _| (),
                move |bounds: Bounds<Pixels>, _, window, _| {
                    let size = f64::from(bounds.size.width).min(f64::from(bounds.size.height));
                    for (x1, y1, x2, y2) in status_bar_grip_lines(size) {
                        // 三元组（CE_SizeGrip 直译）：light = 主线两端正交
                        // −1（x1−1 / y2−1）；dark 第二根 = +1（x1+1 / y2+1）。
                        for (dx1, dy2, color) in [
                            (-1.0, -1.0, grip_light),
                            (0.0, 0.0, grip_dark),
                            (1.0, 1.0, grip_dark),
                        ] {
                            let mut path = PathBuilder::stroke(px(1.0));
                            path.move_to(point(
                                px(f32::from(bounds.origin.x) + x1 as f32 + dx1 as f32),
                                px(f32::from(bounds.origin.y) + y1 as f32),
                            ));
                            path.line_to(point(
                                px(f32::from(bounds.origin.x) + x2 as f32),
                                px(f32::from(bounds.origin.y) + y2 as f32 + dy2 as f32),
                            ));
                            if let Ok(path) = path.build() {
                                window.paint_path(path, color);
                            }
                        }
                    }
                },
            );
            box_ = box_.child(
                div()
                    .id(child_id(&self.id, "size-grip"))
                    .w(px(STATUS_BAR_GRIP_SIZE as f32))
                    .h(px(STATUS_BAR_GRIP_SIZE as f32))
                    .flex_shrink(0.0)
                    .self_end()
                    .cursor(CursorStyle::ResizeUpRightDownLeft)
                    .child(grip.absolute().inset_0()),
            );
        }
        box_
    }
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod toolbar_tests {
    use super::*;

    #[test]
    fn toolbar_item_starts_handle_no_gap_matches_oracle() {
        // oracle：movable 工具栏（按钮 73 + 分隔 6 + 按钮 68）条目起点
        // [9, 86, 96]——handle 1..9 与首条目无间距、条目间 4。
        let starts = toolbar_item_starts(&[73.0, 6.0, 68.0], true);
        assert_eq!(starts, vec![9.0, 86.0, 96.0]);
    }

    #[test]
    fn toolbar_item_starts_without_handle() {
        let starts = toolbar_item_starts(&[40.0, 40.0], false);
        assert_eq!(starts, vec![1.0, 45.0]);
    }

    #[test]
    fn toolbar_content_extent_aggregates_margins_and_spacing() {
        let ext = toolbar_content_extent(&[73.0, 6.0, 68.0], true);
        // 1×2 + 8 + 73 + 4 + 6 + 4 + 68 = 165。
        assert_eq!(ext, 165.0);
        let ext = toolbar_content_extent(&[73.0], false);
        assert_eq!(ext, 75.0);
    }

    #[test]
    fn toolbar_handle_strips_geometry() {
        // 水平槽（横条把手槽高 39）：竖条 x=2/5 宽 3、y=2..35（h−4）。
        let strips = toolbar_handle_strips(39.0, true);
        assert_eq!(strips[0], (2.0, 2.0, 3.0, 35.0));
        assert_eq!(strips[1], (5.0, 2.0, 3.0, 35.0));
        // 垂直槽对称。
        let strips = toolbar_handle_strips(39.0, false);
        assert_eq!(strips[0], (2.0, 2.0, 35.0, 3.0));
        assert_eq!(strips[1], (2.0, 5.0, 35.0, 3.0));
        // <4 不画（qcommonstyle 分支）。
        assert_eq!(toolbar_handle_strips(3.0, true), [(0.0, 0.0, 0.0, 0.0); 2]);
    }

    #[test]
    fn toolbar_separator_pair_centered() {
        assert_eq!(toolbar_separator_pair(6.0), (2.0, 3.0));
    }

    #[test]
    fn status_bar_height_strut_semantics() {
        // 空杆 = fm 24 + 5 = 29（oracle）；高条目抬杆（reformat strut）。
        assert_eq!(status_bar_height(&[]), 29.0);
        assert_eq!(status_bar_height(&[20.0, 24.0]), 29.0);
        assert_eq!(status_bar_height(&[20.0, 40.0]), 45.0);
    }

    #[test]
    fn status_bar_message_right_clamped() {
        // oracle：600 宽、grip 16（x=584）、perm 首项 x=538 → 右缘 536。
        assert_eq!(status_bar_message_right(600.0, Some(584.0), Some(538.0)), 536.0);
        assert_eq!(status_bar_message_right(600.0, None, None), 588.0);
        assert_eq!(status_bar_message_right(600.0, Some(584.0), None), 584.0);
    }

    #[test]
    fn status_bar_grip_lines_geometry_matches_qcommonstyle() {
        let lines = status_bar_grip_lines(16.0);
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0], (0.0, 16.0, 16.0, 0.0));
        assert_eq!(lines[1], (5.0, 16.0, 16.0, 5.0));
        assert_eq!(lines[2], (10.0, 16.0, 16.0, 10.0));
        assert_eq!(lines[3], (15.0, 16.0, 16.0, 15.0));
        assert!(status_bar_grip_lines(0.0).is_empty());
    }

    #[test]
    fn status_bar_token_alive_semantics() {
        assert!(status_bar_token_alive(3, 3));
        assert!(!status_bar_token_alive(4, 3));
    }

    #[test]
    fn status_bar_state_defaults_empty() {
        let state = StatusBarState::new();
        assert!(state.current_message().is_none());
    }
}
