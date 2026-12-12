//! Splitter（QSplitter 语义）——可拖动分隔条（水平/垂直）。
//!
//! 真值来源：
//! - **Qt 5.15 源码直译**（本地 qtbase 树 `qsplitter.cpp`/`qsplitterhandle.cpp`）：
//!   拖拽 = 光标父窗坐标 − 按下偏移（`mouseOffset` = 柄内点击位），实时重排
//!   （`SH_Splitter_OpaqueResize` 缺省 true）；范围钳制 `getRange`
//!   （各 pane 最小/最大贡献 + 跨柄首个可见 pane 的可折叠延伸 farMin/farMax）；
//!   折叠阈值 `adjustPos`：`delta > width/2 && delta >= min(40, width)` 才落到
//!   farMin/farMax（pane 缩到 0 = 折叠，柄隐藏、sizer 持久为 0）；`doMove`
//!   只改被拖柄相邻两个 pane 的尺寸（其余 pane 顺序排布、尺寸不动）。
//!   `moveSplitter` 后发 `splitterMoved(pos, index)`。极值处 Qt 把柄叠画在
//!   pane 上（`QSplitterHandle::resizeEvent` 注释明言 handles drawn on top
//!   of widgets）；本实现渲染从 0 顺序铺开，不复刻负位/叠画（pane 尺寸仍与
//!   Qt 一致，观感差异仅在极值钳制瞬间，见 `splitter_layout`）。
//! - **DTK 视觉（DTK6 oracle 探针 `/tmp/probe-split/`，chameleon 风格实机）**：
//!   `PM_SplitterWidth` 返回 0，而 handle 实际几何 4px（`CT_Splitter`
//!   sizeFromContents 补偿）；`CE_Splitter` **零绘制**（chameleon 无覆写、
//!   qcommonstyle 基类无 case、libchameleon.so 无 Splitter 符号）——直调
//!   drawControl 任意 State 全透明，真窗 grab 中柄区域 = 纯窗底。hover/press
//!   亦无视觉变化（paintEvent → CE_Splitter no-op），仅光标切
//!   SplitHCursor/SplitVCursor。本 crate 诚实复刻：**透明 4px 缝 + 拖拽 +
//!   resize 光标**，不自创 hover 高亮。
//! - 动效：无（Qt 拆分器无动画路径；motion 契约不受影响）。
//!
//! 布局：模型尺寸为 px 真值（Qt `sizes()` 语义，不含柄宽）；渲染 =
//! `splitter_layout` 顺序铺开（pane i 前有柄 ⟺ 该柄可见）。折叠 pane
//! （size 0）按 Qt recalc 规则隐藏其前柄——等价于「首个可见 pane 前、
//! 隐藏 pane 前的柄隐藏」。窗口拉长后的重分配是 `distribute`（等分补足、
//! 尊重 min；Qt 走 qGeomCalc 拉伸因子，本 crate 无 stretch 概念，简化在案），
//! 不自动接线，容器 resize 由宿主决定是否调用。

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{
    canvas, div, px, AnyElement, App, Bounds, Context, CursorStyle, DragMoveEvent, ElementId,
    Empty, Entity, IntoElement, MouseButton, MouseDownEvent, Pixels, Point, Render, RenderOnce,
    SharedString, Window,
};

use crate::a11y::{self, A11yExt as _};

// ---------------------------------------------------------------------------
// 几何/交互真值（纯函数，单测锚点）
// ---------------------------------------------------------------------------

/// 柄厚（DTK6 oracle：chameleon `CT_Splitter` 实际 4px，不可见缝）。
pub const SPLITTER_HANDLE_WIDTH: f64 = 4.0;

/// 折叠阈值（qsplitter.cpp `QSplitterPrivate::adjustPos` 的 `Threshold = 40`）。
pub const SPLITTER_COLLAPSE_THRESHOLD: f64 = 40.0;

/// 拆分方向（Qt `Qt::Orientation`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SplitterOrientation {
    /// 水平拆分：pane 左右排布，柄为竖缝。
    #[default]
    Horizontal,
    /// 垂直拆分：pane 上下排布，柄为横缝。
    Vertical,
}

/// 顺序布局：返回每个 pane 的起点与消耗的总长。
/// pane i 前的柄（i>0）恒占 `handle_width`（可见性由渲染层按
/// `splitter_handle_visible` 跳过；折叠 pane 尺寸 0 本身不占位）。
pub fn splitter_layout(sizes: &[f64], handle_width: f64) -> (Vec<f64>, f64) {
    let mut starts = Vec::with_capacity(sizes.len());
    let mut cursor = 0.0;
    for (i, s) in sizes.iter().enumerate() {
        if i > 0 {
            cursor += handle_width;
        }
        starts.push(cursor);
        cursor += s.max(0.0);
    }
    (starts, cursor)
}

/// 柄可见性（qsplitter recalc 语义的尺寸域等价式）：柄在 pane `i` 之前
/// （i ≥ 1），当且仅当 pane `i` 可见（size > 0）且之前存在可见 pane。
///
/// ⚠️ 本 crate 渲染不使用此规则：模型没有显式 `hide()` 概念，拖拽折叠的
/// pane 按 Qt `setGeo` 的「不调 hide() 以柄保持可见」语义保留柄（可拖回复
/// 位）；该函数仅作为「显式隐藏 widget」场景的 recalc 等价式保留（测试锚）。
pub fn splitter_handle_visible(sizes: &[f64], i: usize) -> bool {
    i > 0 && i < sizes.len() && sizes[i] > 0.0 && sizes[..i].iter().any(|s| *s > 0.0)
}

/// 柄 `handle`（两侧 pane 下标 `handle-1`/`handle`）的合法范围。
/// 直译 `QSplitterPrivate::get_range`：`min`/`max` 为不折叠任何 pane 的
/// 范围，`far_min`/`far_max` 把跨柄 pane 的可折叠余量计入。
/// `total` = 拆分器内容区长（Qt 的 contentsRect pick；调用方传 prepaint
/// 实测值）。
///
/// 折叠语义锚点（qsplitter.cpp `setGeo` 注释）：拖拽折叠只把 widget 移出
/// 屏幕、**不调 hide()**——因此折叠 pane 依旧参与范围贡献：`maximumSize`
/// 恒计入（缺省 ∞ → 柄总能拖回、解折叠恢复），`minimumSize` 仅当它正是
/// 跨柄 pane（`addContribution` 的 mayCollapse 分支）时计入。本模型没有
/// 显式 `hide()`，故无跳过分支。
pub fn splitter_handle_range(
    handle: usize,
    sizes: &[f64],
    mins: &[f64],
    maxs: &[f64],
    collapsible: &[bool],
    total: f64,
) -> (f64, f64, f64, f64) {
    let n = sizes.len();
    debug_assert!(handle >= 1 && handle < n, "柄下标必须在 1..n");
    if handle < 1 || handle >= n {
        return (0.0, 0.0, total.max(0.0), total.max(0.0));
    }

    // 跨柄 pane（findWidgetJustBeforeOrJustAfter 的非隐藏等价式：
    // 拖拽折叠不算隐藏 → 直接取相邻 pane）。
    let id_before = handle - 1;
    let id_after = handle;
    let collapsible_before = if collapsible[id_before] { mins[id_before] } else { 0.0 };
    let collapsible_after = if collapsible[id_after] { mins[id_after] } else { 0.0 };

    // addContribution：max 恒计入；min 对折叠 pane 仅在跨柄位计入。
    let mut min_before = 0.0;
    let mut max_before = 0.0;
    for i in 0..handle {
        let collapsed = sizes[i] <= 0.0;
        if !collapsed || i == id_before {
            min_before += mins[i];
        }
        max_before += maxs[i];
    }
    let mut min_after = 0.0;
    let mut max_after = 0.0;
    for i in handle..n {
        let collapsed = sizes[i] <= 0.0;
        if !collapsed || i == id_after {
            min_after += mins[i];
        }
        max_after += maxs[i];
    }

    let smart_min_before = min_before.max(total - max_after);
    let smart_max_before = max_before.min(total - min_after);
    let min = smart_min_before;
    let max = smart_max_before.max(min);

    let far_min = if min_before - collapsible_before >= total - max_after {
        min - collapsible_before
    } else {
        min
    };
    let far_max = if total - (min_after - collapsible_after) <= max_before {
        max + collapsible_after
    } else {
        max
    };
    (far_min.min(min), min, max, far_max.max(max))
}

/// 拖拽位钳制，直译 `QSplitterPrivate::adjustPos`（含 Threshold=40 折叠判定）：
/// 超出 max 时，只有当超出量过半且不小于 min(40, 余量) 才落到 far_max
/// （右侧 pane 折叠为 0）；低于 min 对称。返回最终柄位。
pub fn splitter_adjust_pos(pos: f64, far_min: f64, min: f64, max: f64, far_max: f64) -> f64 {
    if (min..=max).contains(&pos) {
        pos
    } else if pos > max {
        let delta = pos - max;
        let width = (far_max - max).max(0.0);
        if delta > width / 2.0 && delta >= SPLITTER_COLLAPSE_THRESHOLD.min(width) {
            far_max
        } else {
            max
        }
    } else {
        let delta = min - pos;
        let width = (min - far_min).max(0.0);
        if delta > width / 2.0 && delta >= SPLITTER_COLLAPSE_THRESHOLD.min(width) {
            far_min
        } else {
            min
        }
    }
}

/// `moveSplitter` 直译：按新柄位更新相邻两个 pane 的尺寸（其余不动），
/// 返回新尺寸表。`total` 同 [`splitter_handle_range`]。
pub fn splitter_move(
    handle: usize,
    pos: f64,
    sizes: &[f64],
    mins: &[f64],
    maxs: &[f64],
    collapsible: &[bool],
    handle_width: f64,
    total: f64,
) -> Vec<f64> {
    let n = sizes.len();
    if handle < 1 || handle >= n {
        return sizes.to_vec();
    }
    let (far_min, min, max, far_max) =
        splitter_handle_range(handle, sizes, mins, maxs, collapsible, total);
    let pos = splitter_adjust_pos(pos, far_min, min, max, far_max);

    let (starts, _) = splitter_layout(sizes, handle_width);
    let start_left = starts[handle - 1];
    let start_right = starts[handle];
    let end_right = start_right + sizes[handle].max(0.0);

    // doMove 的 mayCollapse = collapsible && (pos 越过不折叠边界)。
    let may_left = collapsible[handle - 1] && pos < min;
    let may_right = collapsible[handle] && pos > max;
    let collapsed_left = sizes[handle - 1] <= 0.0;
    let collapsed_right = sizes[handle] <= 0.0;

    // 左：ws = pos − 左 pane 起点；右：ws = 右 pane 旧终点 − pos − 柄宽
    // （Qt 含端坐标 +1 与终点 exclusive 在连续域相消）。仅 ws>0 或
    // 「非折叠且不折叠」时钳到 [min, max]，否则落 0（保持折叠态）。
    let mut ws_left = pos - start_left;
    if ws_left > 0.0 || (!collapsed_left && !may_left) {
        ws_left = ws_left.clamp(mins[handle - 1], maxs[handle - 1]);
    } else {
        ws_left = 0.0;
    }
    let mut ws_right = end_right - pos - handle_width;
    if ws_right > 0.0 || (!collapsed_right && !may_right) {
        ws_right = ws_right.clamp(mins[handle], maxs[handle]);
    } else {
        ws_right = 0.0;
    }

    let mut out = sizes.to_vec();
    out[handle - 1] = ws_left;
    out[handle] = ws_right;
    out
}

// ---------------------------------------------------------------------------
// 模型
// ---------------------------------------------------------------------------

/// 单个 pane 的尺寸与约束（Qt：sizes / minimumSize / maximumSize /
/// setCollapsible）。
#[derive(Clone, Debug)]
pub struct SplitterPane {
    pub(crate) size: f64,
    pub(crate) min: f64,
    pub(crate) max: f64,
    /// `None` = 跟随 [`SplitterModel::children_collapsible`]（Qt Default 语义）。
    pub(crate) collapsible: Option<bool>,
}

/// 拆分器模型（纯数据 + 纯逻辑，`SplitterState` 实体持有）。
#[derive(Clone, Debug)]
pub struct SplitterModel {
    orientation: SplitterOrientation,
    panes: Vec<SplitterPane>,
    handle_width: f64,
    children_collapsible: bool,
}

impl SplitterModel {
    /// `pane_count` 个 pane，尺寸全 0（之后 [`SplitterModel::set_sizes`] 或
    /// [`SplitterModel::distribute`] 给定；Qt 初始尺寸来自子件 sizeHint，
    /// 本 crate 无该概念，显式给定）。
    pub fn new(pane_count: usize) -> Self {
        Self::with_sizes(&vec![0.0; pane_count.max(2)])
    }

    /// 以初始尺寸创建（setSizes 语义：钳非负、抬到 min）。
    pub fn with_sizes(sizes: &[f64]) -> Self {
        let mut model = Self {
            orientation: SplitterOrientation::Horizontal,
            panes: sizes
                .iter()
                .map(|s| SplitterPane {
                    size: s.max(0.0),
                    min: 0.0,
                    max: f64::INFINITY,
                    collapsible: None,
                })
                .collect(),
            handle_width: SPLITTER_HANDLE_WIDTH,
            children_collapsible: true,
        };
        model.set_sizes(sizes);
        model
    }

    pub fn pane_count(&self) -> usize {
        self.panes.len()
    }

    pub fn orientation(&self) -> SplitterOrientation {
        self.orientation
    }

    pub fn set_orientation(&mut self, o: SplitterOrientation) -> bool {
        if self.orientation == o {
            return false;
        }
        self.orientation = o;
        true
    }

    pub fn handle_width(&self) -> f64 {
        self.handle_width
    }

    pub fn set_handle_width(&mut self, w: f64) -> bool {
        let w = w.max(0.0);
        if self.handle_width == w {
            return false;
        }
        self.handle_width = w;
        true
    }

    pub fn children_collapsible(&self) -> bool {
        self.children_collapsible
    }

    pub fn set_children_collapsible(&mut self, v: bool) -> bool {
        if self.children_collapsible == v {
            return false;
        }
        self.children_collapsible = v;
        true
    }

    /// pane 约束（Qt per-widget `setCollapsible` 的三态：None = 跟随全局）。
    pub fn set_pane_collapsible(&mut self, i: usize, collapsible: Option<bool>) -> bool {
        if i >= self.panes.len() {
            return false;
        }
        if self.panes[i].collapsible == collapsible {
            return false;
        }
        self.panes[i].collapsible = collapsible;
        true
    }

    pub fn pane_min(&self, i: usize) -> f64 {
        self.panes.get(i).map(|p| p.min).unwrap_or(0.0)
    }

    pub fn set_pane_min(&mut self, i: usize, min: f64) -> bool {
        if i >= self.panes.len() || self.panes[i].min == min {
            return false;
        }
        self.panes[i].min = min.max(0.0);
        // setSizes 语义：现有尺寸低于新 min 时抬起。
        if self.panes[i].size < self.panes[i].min {
            self.panes[i].size = self.panes[i].min;
        }
        true
    }

    pub fn pane_max(&self, i: usize) -> f64 {
        self.panes.get(i).map(|p| p.max).unwrap_or(f64::INFINITY)
    }

    pub fn set_pane_max(&mut self, i: usize, max: f64) -> bool {
        if i >= self.panes.len() || self.panes[i].max == max {
            return false;
        }
        self.panes[i].max = max;
        true
    }

    /// 解析 pane 的可折叠性（per-pane 覆盖 > 全局缺省，Qt `collapsible(s)`）。
    pub fn pane_collapsible(&self, i: usize) -> bool {
        self.panes
            .get(i)
            .map(|p| p.collapsible.unwrap_or(self.children_collapsible))
            .unwrap_or(false)
    }

    /// 当前尺寸表（`sizes()` 语义；折叠 pane 报 0）。
    pub fn sizes(&self) -> Vec<f64> {
        self.panes.iter().map(|p| p.size).collect()
    }

    pub fn pane_size(&self, i: usize) -> f64 {
        self.panes.get(i).map(|p| p.size).unwrap_or(0.0)
    }

    /// `setSizes` 直译：非负钳制；0 且可折叠且 min>0 → 保持折叠；
    /// 其余抬到 min。
    pub fn set_sizes(&mut self, sizes: &[f64]) -> bool {
        if sizes.len() > self.panes.len() {
            return false;
        }
        for (i, s) in sizes.iter().enumerate() {
            let s = s.max(0.0);
            let min = self.panes[i].min;
            let collapsed = if s == 0.0 {
                self.pane_collapsible(i) && min > 0.0
            } else {
                false
            };
            self.panes[i].size = if collapsed { 0.0 } else { s.max(min) };
        }
        true
    }

    /// 容器拉长后的补足分配（简化 qGeomCalc：可见 pane 等分余量、尊重 min；
    /// 不缩现有 pane）。`length` = 内容区总长（含柄）。
    pub fn distribute(&mut self, length: f64) -> bool {
        let n = self.panes.len();
        if n == 0 {
            return false;
        }
        let visible: Vec<usize> = (0..n).filter(|i| self.panes[*i].size > 0.0).collect();
        if visible.is_empty() {
            return false;
        }
        let gaps = self.handle_width * (n - 1) as f64;
        let target_sum = (length - gaps).max(0.0);
        let share = target_sum / visible.len() as f64;
        let mut changed = false;
        for i in visible {
            let want = share.max(self.panes[i].min);
            if (self.panes[i].size - want).abs() > f64::EPSILON {
                self.panes[i].size = want;
                changed = true;
            }
        }
        changed
    }

    /// 拖拽入口（`moveSplitter`）：钳位 + 更新相邻 pane，返回是否变化。
    /// `pos` = 柄左缘（水平）/上缘（垂直）在内容区坐标；`total` = 内容区
    /// 长度（prepaint 实测；None 用当前尺寸表推算，Qt 恒有实几何）。
    pub fn move_splitter(&mut self, handle: usize, pos: f64, total: Option<f64>) -> bool {
        let sizes = self.sizes();
        let mins: Vec<f64> = (0..self.panes.len()).map(|i| self.pane_min(i)).collect();
        let maxs: Vec<f64> = (0..self.panes.len()).map(|i| self.pane_max(i)).collect();
        let cols: Vec<bool> = (0..self.panes.len()).map(|i| self.pane_collapsible(i)).collect();
        let resolved = total.unwrap_or_else(|| splitter_layout(&sizes, self.handle_width).1);
        let next = splitter_move(
            handle,
            pos,
            &sizes,
            &mins,
            &maxs,
            &cols,
            self.handle_width,
            resolved,
        );
        if next == sizes {
            return false;
        }
        for (i, s) in next.into_iter().enumerate() {
            self.panes[i].size = s;
        }
        true
    }

    /// 柄 `handle` 的当前位（`moveSplitter` 的 pos 语义 = 柄左缘 = 左 pane
    /// 终点）。
    pub fn handle_pos(&self, handle: usize) -> Option<f64> {
        if handle < 1 || handle >= self.panes.len() {
            return None;
        }
        let sizes = self.sizes();
        Some(splitter_layout(&sizes, self.handle_width).0[handle] - self.handle_width)
    }

    /// `splitterMoved` 的合法范围（`getRange` 公开语义）。
    pub fn handle_range(&self, handle: usize, total: Option<f64>) -> (f64, f64, f64, f64) {
        let sizes = self.sizes();
        let mins: Vec<f64> = (0..self.panes.len()).map(|i| self.pane_min(i)).collect();
        let maxs: Vec<f64> = (0..self.panes.len()).map(|i| self.pane_max(i)).collect();
        let cols: Vec<bool> = (0..self.panes.len()).map(|i| self.pane_collapsible(i)).collect();
        let resolved = total.unwrap_or_else(|| splitter_layout(&sizes, self.handle_width).1);
        splitter_handle_range(handle, &sizes, &mins, &maxs, &cols, resolved)
    }
}

// ---------------------------------------------------------------------------
// 状态与控件
// ---------------------------------------------------------------------------

/// 拆分器状态（每个 Splitter 实例一个实体；T6 教训的组件级对应物）。
pub struct SplitterState {
    model: SplitterModel,
    /// 拆分器盒子的窗口坐标（prepaint 捕获；拖拽换算用，ScrollArea 先例）。
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// 进行中的拖拽（柄下标 + 按下偏移 = 柄内点击位，`mouseOffset` 语义）。
    drag: Option<(usize, f64)>,
}

impl SplitterState {
    pub fn new(model: SplitterModel) -> Self {
        Self {
            model,
            bounds: Rc::new(Cell::new(Bounds::default())),
            drag: None,
        }
    }

    pub fn model(&self) -> &SplitterModel {
        &self.model
    }

    pub fn model_mut(&mut self) -> &mut SplitterModel {
        &mut self.model
    }
}

/// 拖拽载荷（gpui 拖动需要 Render 视图作载荷；id 判别多柄/多实例，T5 教训）。
#[derive(Clone)]
struct SplitterDrag(ElementId);

impl Render for SplitterDrag {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// QSplitter：pane 序列 + 可拖柄（透明 4px 缝，DTK6 oracle 真值）。
#[derive(gpui_kit::IntoElement)]
pub struct Splitter {
    id: ElementId,
    state: Entity<SplitterState>,
    children: Vec<AnyElement>,
    /// `splitterMoved(pos, index)`：柄新位（内容区坐标）+ 柄下标。
    on_moved: Option<Rc<dyn Fn(f64, usize, &mut Window, &mut App)>>,
    /// 内容区尺寸；None = 主轴随 pane 序列、交叉轴撑满（Qt 由父布局定，
    /// 本 crate 缺省交给调用方容器）。
    width: Option<f64>,
    height: Option<f64>,
    disabled: bool,
}

impl Splitter {
    /// `id` 在当前视图内必须唯一（柄/拖拽载荷 id 都按它派生）。
    pub fn new(id: impl Into<ElementId>, state: &Entity<SplitterState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            children: Vec::new(),
            on_moved: None,
            width: None,
            height: None,
            disabled: false,
        }
    }

    /// 追加一个 pane（与模型 pane 数一致；多余忽略）。
    pub fn pane(mut self, pane: impl IntoElement) -> Self {
        self.children.push(pane.into_any_element());
        self
    }

    /// `splitterMoved(pos, index)` 回调。
    pub fn on_moved(
        mut self,
        handler: impl Fn(f64, usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_moved = Some(Rc::new(handler));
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

    /// 禁用（柄不响应拖拽；Qt 无 disabled 特判，仅事件不达——此处显式在案）。
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

fn child_id(base: &ElementId, name: impl Into<SharedString>) -> ElementId {
    ElementId::from((base.clone(), name.into()))
}

impl RenderOnce for Splitter {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state.clone();
        let (horizontal, handle_width, sizes, bounds_cell) = {
            let s = self.state.read(cx);
            let m = s.model();
            (
                m.orientation() == SplitterOrientation::Horizontal,
                m.handle_width(),
                m.sizes(),
                s.bounds.clone(),
            )
        };

        let (starts, _) = splitter_layout(&sizes, handle_width);
        let n = self.children.len().min(sizes.len());
        // AnyElement 非 Clone（gpui 陷阱）：按位 take。
        let mut panes: Vec<Option<AnyElement>> =
            self.children.into_iter().map(Some).collect();

        // 盒子外框：量测 canvas 挂 absolute inset_0（T2 陷阱：0×0 静默不画）。
        let measure = canvas(
            {
                let bounds = bounds_cell.clone();
                move |b: Bounds<Pixels>, _, _| bounds.set(b)
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let mut box_ = div()
            .id(self.id.clone())
            .relative()
            .overflow_hidden()
            .when_some(self.width, |d, w| d.w(px(w as f32)))
            .when_some(self.height, |d, h| d.h(px(h as f32)))
            .when(horizontal, |d| d.flex().flex_row())
            .when(!horizontal, |d| d.flex().flex_col())
            .child(measure);

        for i in 0..n {
            let size = sizes[i];
            // 柄（pane i 之前）：透明缝 + resize 光标 + 拖拽事件。恒渲染
            // （模型无显式 hide()；拖拽折叠的 pane 按 Qt setGeo「不 hide 以
            // 柄保持可见」语义保留柄，可拖回复位）。
            if i > 0 && !self.disabled {
                let handle_id = child_id(&self.id, SharedString::from(format!("handle-{i}")));
                let drag_id = handle_id.clone();
                let drag_id_move = handle_id.clone();
                let state_down = state.clone();
                let state_move = state.clone();
                let state_up = state.clone();
                let bounds_down = bounds_cell.clone();
                let bounds_move = bounds_cell.clone();
                let on_moved = self.on_moved.clone();
                let handle_start = starts[i] - handle_width;
                let axis = move |p: Point<Pixels>| {
                    if horizontal {
                        f64::from(p.x)
                    } else {
                        f64::from(p.y)
                    }
                };
                let handle_div = div()
                    .id(handle_id.clone())
                    .a11y_role(a11y::Role::Splitter)
                    .a11y_id(a11y::id("splitter", &format!("handle-{i}")))
                    .a11y_label(a11y::label(a11y::KEY_SPLITTER))
                    .aria_orientation(if horizontal {
                        gpui_kit::Orientation::Vertical
                    } else {
                        gpui_kit::Orientation::Horizontal
                    })
                    .flex_shrink(0.0)
                    .when(horizontal, |d| d.w(px(handle_width as f32)).h_full())
                    .when(!horizontal, |d| d.h(px(handle_width as f32)).w_full())
                    // Qt SplitHCursor（水平拆分=竖缝 ↔）/ SplitVCursor。
                    .cursor(if horizontal {
                        CursorStyle::ResizeLeftRight
                    } else {
                        CursorStyle::ResizeUpDown
                    })
                    .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, _, cx| {
                        // 记录按下偏移（柄内点击位，QSplitterHandle mouseOffset）。
                        let b = bounds_down.get();
                        let origin = if horizontal { b.origin.x } else { b.origin.y };
                        state_down.update(cx, |s, cx| {
                            s.drag =
                                Some((i, axis(event.position) - f64::from(origin) - handle_start));
                            cx.notify();
                        });
                    })
                    .on_drag(SplitterDrag(drag_id.clone()), |drag, _, _, cx| {
                        cx.stop_propagation();
                        cx.new(|_| drag.clone())
                    })
                    .on_drag_move(move |event: &DragMoveEvent<SplitterDrag>, window, cx| {
                        if event.drag(cx).0 != drag_id_move {
                            return;
                        }
                        let b = bounds_move.get();
                        let origin = if horizontal { b.origin.x } else { b.origin.y };
                        let length = if horizontal { b.size.width } else { b.size.height };
                        let pos = axis(event.event.position) - f64::from(origin)
                            - state_move.read(cx).drag.map(|(_, off)| off).unwrap_or(0.0);
                        let moved = state_move.update(cx, |s, cx| {
                            s.model_mut().move_splitter(i, pos, Some(f64::from(length)))
                                && {
                                    cx.notify();
                                    true
                                }
                        });
                        if moved {
                            let p = state_move.read(cx).model().handle_pos(i).unwrap_or(pos);
                            if let Some(cb) = on_moved.clone() {
                                cb(p, i, window, cx);
                            }
                        }
                    })
                    .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                        state_up.update(cx, |s, cx| {
                            if s.drag.take().is_some() {
                                cx.notify();
                            }
                        });
                    });
                box_ = box_.child(handle_div);
            } else if i > 0 && self.disabled {
                // 禁用：保留缝占位（无光标无事件）。
                let gap = div()
                    .flex_shrink(0.0)
                    .when(horizontal, |d| d.w(px(handle_width as f32)).h_full())
                    .when(!horizontal, |d| d.h(px(handle_width as f32)).w_full());
                box_ = box_.child(gap);
            }
            // pane：折叠（size 0）不渲染（Qt 隐藏 widget）；其余显式 px
            // （flex_shrink(0)：尺寸表即真值，溢出由外框裁剪——Qt 布局语义）。
            if size > 0.0 {
                let pane_id = child_id(&self.id, SharedString::from(format!("pane-{i}")));
                let mut pane = div()
                    .id(pane_id)
                    .overflow_hidden()
                    .flex_shrink(0.0)
                    .when(horizontal, |d| d.w(px(size as f32)).h_full())
                    .when(!horizontal, |d| d.h(px(size as f32)).w_full());
                if let Some(child) = panes[i].take() {
                    pane = pane.child(child);
                }
                box_ = box_.child(pane);
            }
        }

        box_
    }
}

// ---------------------------------------------------------------------------
// 单测（verify：cargo test -p widgets splitter）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const HW: f64 = SPLITTER_HANDLE_WIDTH;

    fn set3(sizes: [f64; 3]) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<bool>) {
        (
            sizes.to_vec(),
            vec![0.0; 3],
            vec![f64::INFINITY; 3],
            vec![true; 3],
        )
    }

    #[test]
    fn splitter_layout_sequential_with_gaps() {
        // 两 pane：[100, 4, 200]，总长 304。
        let (starts, total) = splitter_layout(&[100.0, 200.0], HW);
        assert_eq!(starts, vec![0.0, 104.0]);
        assert_eq!(total, 304.0);
        // 折叠 pane 贡献 0 但柄占位在尺寸域仍计入（渲染层按可见性跳过）。
        let (starts2, total2) = splitter_layout(&[0.0, 200.0, 100.0], HW);
        assert_eq!(starts2, vec![0.0, 4.0, 208.0]);
        assert_eq!(total2, 308.0);
    }

    #[test]
    fn splitter_handle_visible_rules() {
        let sizes = [0.0, 200.0, 100.0];
        // pane0 折叠：柄 1（pane0|pane1 间）按 recalc 不可见。
        assert!(!splitter_handle_visible(&sizes, 0));
        assert!(!splitter_handle_visible(&sizes, 1));
        assert!(splitter_handle_visible(&sizes, 2));
        let sizes = [100.0, 0.0, 100.0];
        // pane1 折叠：其前柄隐藏。
        assert!(!splitter_handle_visible(&sizes, 1));
        assert!(splitter_handle_visible(&sizes, 2));
    }

    #[test]
    fn splitter_move_uncollapses_via_max_contribution() {
        // 折叠态 [0, 556]（pane0 min 60 可折叠）：拖柄右移应解折叠——
        // maxBefore 含折叠 pane 的 maximumSize（∞），minBefore 含跨柄 min 60。
        let sizes = vec![0.0, 556.0];
        let mins = vec![60.0, 0.0];
        let maxs = vec![f64::INFINITY, f64::INFINITY];
        let cols = vec![true, true];
        let (fmin, min, max, fmax) =
            splitter_handle_range(1, &sizes, &mins, &maxs, &cols, 560.0);
        assert_eq!((fmin, min, max, fmax), (0.0, 60.0, 560.0, 560.0));
        let next = splitter_move(1, 298.0, &sizes, &mins, &maxs, &cols, HW, 560.0);
        assert_eq!(next, vec![298.0, 258.0]);
    }

    #[test]
    fn splitter_range_and_adjust_no_collapse() {
        // [100, 200, 100] min 全 0、全可折叠、total = 404。
        let (sizes, mins, maxs, cols) = set3([100.0, 200.0, 100.0]);
        let (fmin, min, max, fmax) = splitter_handle_range(1, &sizes, &mins, &maxs, &cols, 404.0);
        // min = 0（左侧可全折）、max = 404（右侧可全折）、far 同范围。
        assert_eq!((fmin, min, max, fmax), (0.0, 0.0, 404.0, 404.0));
        // 区间内钳位 = 原位。
        assert_eq!(splitter_adjust_pos(150.0, fmin, min, max, fmax), 150.0);
        // 右侧超出但余量全在 far（宽 0）→ 落 max。
        assert_eq!(splitter_adjust_pos(500.0, fmin, min, max, fmax), 404.0);
    }

    #[test]
    fn splitter_range_with_min_and_threshold_collapse() {
        // [200, 300, 100]：pane0 min 100 不可折叠，pane2 min 60 可折叠。
        let sizes = vec![200.0, 300.0, 100.0];
        let mins = vec![100.0, 0.0, 60.0];
        let maxs = vec![f64::INFINITY; 3];
        let cols = vec![false, true, true];
        let total = 604.0;
        let (fmin, min, max, fmax) = splitter_handle_range(1, &sizes, &mins, &maxs, &cols, total);
        // min = 左 min 100；max = total − 右 min = 544。pane0 不可折叠 →
        // collapsible_before = 0 → far_min 不延伸（= min）。
        assert_eq!(min, 100.0);
        assert_eq!(max, 544.0);
        assert_eq!(fmin, 100.0);
        // far_max：跨柄首个可见 pane = pane1（右 pane 本身），其 min=0 →
        // 延伸量 0 → far_max = max（pane2 的 min 不参与 farMax）。
        assert_eq!(fmax, 544.0);
        // max 右侧无折叠余量：任何超出都钳回 max。
        assert_eq!(splitter_adjust_pos(566.0, fmin, min, max, fmax), 544.0);
        assert_eq!(splitter_adjust_pos(584.0, fmin, min, max, fmax), 544.0);
        // 左侧不足 min：pane0 不可折叠 → far_min = min，任何不足都钳回 min。
        assert_eq!(splitter_adjust_pos(20.0, fmin, min, max, fmax), 100.0);
        assert_eq!(splitter_adjust_pos(70.0, fmin, min, max, fmax), 100.0);
        // 对照：pane1 也带 min 60 且可折叠时，min_after = 120 → max = 484，
        // far_max = 484 + 60 = 544；超出 50 ≥ min(40, 60) 且 > 30 → 折叠落
        // far_max；只超 30（≤ 半）→ 落 max。
        let cols2 = vec![false, true, true];
        let mins2 = vec![100.0, 60.0, 60.0];
        let (_, min3, max3, fmax2) =
            splitter_handle_range(1, &sizes, &mins2, &maxs, &cols2, total);
        assert_eq!((min3, max3, fmax2), (100.0, 484.0, 544.0));
        assert_eq!(splitter_adjust_pos(534.0, min3, min3, max3, fmax2), 544.0);
        assert_eq!(splitter_adjust_pos(514.0, min3, min3, max3, fmax2), 484.0);
    }

    #[test]
    fn splitter_move_updates_adjacent_pair_only() {
        let (sizes, mins, maxs, cols) = set3([200.0, 200.0, 200.0]);
        // 柄 1 拖到 pos=100（= pane0 终点）：left=100、right=右旧终点 404 − 100 − 4。
        let next = splitter_move(1, 100.0, &sizes, &mins, &maxs, &cols, HW, 604.0);
        assert_eq!(next, vec![100.0, 300.0, 200.0]);
        // 柄 2 拖到 pos=500（pane1 起点 204 → left=296；pane2 旧终点 608 →
        // right = 608 − 500 − 4 = 104）。pane0 不动。
        let next = splitter_move(2, 500.0, &sizes, &mins, &maxs, &cols, HW, 604.0);
        assert_eq!(next, vec![200.0, 296.0, 104.0]);
        // 非法柄下标原样返回。
        let same = splitter_move(0, 0.0, &sizes, &mins, &maxs, &cols, HW, 604.0);
        assert_eq!(same, sizes);
    }

    #[test]
    fn splitter_move_collapses_to_zero() {
        let (sizes, mins, maxs, cols) = set3([100.0, 300.0, 100.0]);
        // 柄 1 拖到 far（右 pane 全折）：pos = 404（total 504，右 min 0 →
        // max = 404；far 同）。left = 404、right = 504 − 404 − 4 = 96？
        // —— 注意右 pane 旧终点 = 104+300 = 404，ws = 404 − 404 − 4 < 0 且
        // mayCollapse（pos == max 不大于）→ 钳 min 0 → 0。
        // 重算：total = 4 + 100 + 4 + 300 + 4 + 100 = 512。
        let total = 512.0;
        let next = splitter_move(1, 512.0, &sizes, &mins, &maxs, &cols, HW, total);
        // max = total − 右贡献 = 512 − 100 = 412；pos 512 > 412，宽 = 100，
        // delta = 100 > 50 且 ≥ min(40,100) → far = 512。left = 512，右 =
        // (104+300) − 512 − 4 < 0 → mayCollapse（pos>max）→ 0。
        assert_eq!(next, vec![512.0, 0.0, 100.0]);
        // 拖回 pos=200：left=200；右旧终点含折叠 pane 的占位槽（pane1 起点
        // 516、pane2 起点 520 终点 620）→ right = 620 − 200 − 4 = 416？否——
        // Qt doMove 的 rect 是「柄右侧首个 struct」（pane1 自身，size 0）：
        // ws = pane1 右缘 516 − 200 − 4 = 312，pane2 位形不动（[520,620)）。
        // 与 Qt 一致：pane1 吸收折叠释放的槽 + pane2 保持原位。
        let sizes2 = vec![512.0, 0.0, 100.0];
        let next = splitter_move(1, 200.0, &sizes2, &mins, &maxs, &cols, HW, total);
        assert_eq!(next, vec![200.0, 312.0, 100.0]);
    }

    #[test]
    fn model_set_sizes_and_distribute() {
        let mut m = SplitterModel::with_sizes(&[300.0, -10.0, 40.0]);
        m.set_pane_min(1, 50.0);
        assert_eq!(m.sizes(), vec![300.0, 50.0, 40.0]); // 负 → 0 → 抬 min
        // distribute：total 604 − 柄 8 = 596 / 3 ≈ 198.67，min 抬 50。
        assert!(m.distribute(604.0));
        let sizes = m.sizes();
        assert!((sizes[0] - sizes[1]).abs() < 1e-9);
        assert!((sizes[0] * 3.0 + 8.0 - 604.0).abs() < 1e-9);
        // 0 尺寸 + 可折叠 + min>0 → set_sizes 保持折叠。
        m.set_pane_min(2, 30.0);
        assert!(m.set_sizes(&[300.0, 200.0, 0.0]));
        assert_eq!(m.pane_size(2), 0.0);
    }

    #[test]
    fn model_move_splitter_persists_and_reports() {
        let mut m = SplitterModel::with_sizes(&[200.0, 200.0]);
        assert!(m.move_splitter(1, 100.0, Some(404.0)));
        assert_eq!(m.sizes(), vec![100.0, 300.0]);
        // 原位拖动不变化。
        let pos = m.handle_pos(1).unwrap();
        assert!(!m.move_splitter(1, pos, Some(404.0)));
        // pane0 折叠（size 0）时柄保留在左缘（Qt setGeo「不 hide 以柄保持
        // 可见」），pos = 0 可拖回复位。
        let m2 = SplitterModel::with_sizes(&[0.0, 400.0]);
        assert_eq!(m2.handle_pos(1), Some(0.0));
    }
}
