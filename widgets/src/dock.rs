//! 可停靠面板 DockWidget（A15，`QDockWidget` 语义直译 + DTK 标题栏风格）。
//!
//! 真值来源：Qt `QDockWidget` 的语义契约（可停靠四边、可浮动、可关闭、
//! 标题栏、允许区域/特性位、尺寸可调）与 DTK 标题栏观感；Qt 侧无独立
//! ExWidgets 真值源（本任务在 ExWidgets 中无对应文件），因此本模块以
//! 语义直译 + 纯几何函数为锚点。
//!
//! - **停靠区**：Left/Right/Top/Bottom 四条边带 + Floating 浮层。左右带通高、
//!   上下带横跨左右带之间（角落不重叠）。同一区域内多个面板按加入顺序堆叠，
//!   区域厚度 = Σ面板尺寸 + 分隔线。
//! - **标题栏**：高 28，右侧两个按钮（浮动、关闭，各 18×18，右/左顺排），
//!   关闭按钮仅在 `features.closable` 时出现。
//! - **允许区域/特性**：`DockAllowedAreas` 四向布尔；`DockFeatures`
//!   closable/movable/floatable。`set_panel_area` 对不被允许的区域无效。
//! - **浮动**：浮动面板脱离边带，按序号级联摆放（每级 +18px）。
//!
//! 本仓差异（记录在案）：拖拽停靠未实现（`dock_hit_zone` 提供命中区纯函数，
//! 供后续接入）；尺寸调整以纯函数 + API 表达，不做鼠标拖分隔线。

use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, AnyElement, App, Context, ElementId, Entity, FontWeight, Hsla, IntoElement,
    RenderOnce, SharedString, Window,
};

use theme::palette::{ColorGroup, Role};
use theme::ActiveDtkTheme;

use crate::a11y::{self, A11yExt as _};

/// 标题栏高度（QDockWidget 风格）。
pub const DOCK_TITLE_BAR_HEIGHT: f64 = 28.0;
/// 面板与内容区之间的分隔线宽。
pub const DOCK_SEPARATOR: f64 = 1.0;
/// 面板缺省尺寸。
pub const DOCK_DEFAULT_PANEL_SIZE: f64 = 200.0;
/// 面板最小尺寸。
pub const DOCK_MIN_PANEL_SIZE: f64 = 80.0;
/// 拖拽停靠的边距阈值。
pub const DOCK_EDGE_MARGIN: f64 = 36.0;
/// 标题栏按钮边长。
pub const DOCK_BUTTON_SIZE: f64 = 18.0;
/// 标题栏按钮外边距。
pub const DOCK_BUTTON_MARGIN: f64 = 5.0;
/// 浮动面板级联步长。
pub const DOCK_FLOAT_CASCADE: f64 = 18.0;

/// 停靠区域。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DockArea {
    /// 左侧带（缺省）。
    #[default]
    Left,
    /// 右侧带。
    Right,
    /// 顶部带。
    Top,
    /// 底部带。
    Bottom,
    /// 浮动层。
    Floating,
}

/// 允许停靠的区域（`QDockWidget::allowedAreas`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DockAllowedAreas {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}

impl DockAllowedAreas {
    /// 四向全允许。
    pub const fn all() -> Self {
        Self {
            left: true,
            right: true,
            top: true,
            bottom: true,
        }
    }

    /// 仅左右。
    pub const fn horizontal() -> Self {
        Self {
            left: true,
            right: true,
            top: false,
            bottom: false,
        }
    }

    /// 该区域是否允许（Floating 恒允许）。
    pub fn allows(&self, area: DockArea) -> bool {
        match area {
            DockArea::Left => self.left,
            DockArea::Right => self.right,
            DockArea::Top => self.top,
            DockArea::Bottom => self.bottom,
            DockArea::Floating => true,
        }
    }
}

impl Default for DockAllowedAreas {
    fn default() -> Self {
        Self::all()
    }
}

/// 面板特性位（`QDockWidget::DockWidgetFeatures`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DockFeatures {
    /// 可关闭（标题栏显示关闭按钮）。
    pub closable: bool,
    /// 可移动。
    pub movable: bool,
    /// 可浮动。
    pub floatable: bool,
}

impl Default for DockFeatures {
    fn default() -> Self {
        Self {
            closable: true,
            movable: true,
            floatable: true,
        }
    }
}

/// 一个停靠面板。
#[derive(Clone, Debug, PartialEq)]
pub struct DockPanel {
    /// 稳定键（内容映射用）。
    pub key: SharedString,
    /// 标题。
    pub title: SharedString,
    /// 当前停靠区域。
    pub area: DockArea,
    /// 是否可见。
    pub visible: bool,
    /// 边带内尺寸（左右带 = 宽，上下带 = 高）。
    pub size: f64,
}

impl DockPanel {
    /// 新建面板（缺省左侧、可见、200px）。
    pub fn new(key: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            area: DockArea::Left,
            visible: true,
            size: DOCK_DEFAULT_PANEL_SIZE,
        }
    }

    /// 指定区域。
    pub fn area(mut self, area: DockArea) -> Self {
        self.area = area;
        self
    }

    /// 指定尺寸。
    pub fn size(mut self, size: f64) -> Self {
        self.size = size;
        self
    }
}

// ---------------------------------------------------------------------------
// 纯几何真值（单测锚点）
// ---------------------------------------------------------------------------

/// 某边带的总厚度（可见停靠面板尺寸和 + 每块一条分隔线）。
pub fn dock_area_thickness(panels: &[DockPanel], area: DockArea) -> f64 {
    let visible: Vec<&DockPanel> = panels
        .iter()
        .filter(|panel| panel.visible && panel.area == area)
        .collect();
    if visible.is_empty() {
        return 0.0;
    }
    visible.iter().map(|panel| panel.size).sum::<f64>() + DOCK_SEPARATOR * visible.len() as f64
}

/// 中央内容区 `(x, y, w, h)`：扣掉四条边带。
pub fn dock_content_rect(width: f64, height: f64, panels: &[DockPanel]) -> (f64, f64, f64, f64) {
    let left = dock_area_thickness(panels, DockArea::Left);
    let right = dock_area_thickness(panels, DockArea::Right);
    let top = dock_area_thickness(panels, DockArea::Top);
    let bottom = dock_area_thickness(panels, DockArea::Bottom);
    (
        left,
        top,
        (width - left - right).max(0.0),
        (height - top - bottom).max(0.0),
    )
}

/// 各可见停靠面板的矩形 `(面板下标, (x, y, w, h))`。
///
/// 左右带通高、上下带横跨左右带之间；同区按加入顺序堆叠。
pub fn dock_panel_rects(
    width: f64,
    height: f64,
    panels: &[DockPanel],
) -> Vec<(usize, (f64, f64, f64, f64))> {
    let left = dock_area_thickness(panels, DockArea::Left);
    let right = dock_area_thickness(panels, DockArea::Right);
    let mut rects = Vec::new();
    // 各区域的已用长度（堆叠游标）。
    let mut used = [0.0f64; 5];
    for (index, panel) in panels.iter().enumerate() {
        if !panel.visible || panel.area == DockArea::Floating {
            continue;
        }
        let slot = used[panel.area as usize];
        used[panel.area as usize] += panel.size + DOCK_SEPARATOR;
        let rect = match panel.area {
            DockArea::Left => (0.0, slot, panel.size, height),
            DockArea::Right => (width - right + slot, 0.0, panel.size, height),
            DockArea::Top => (left, slot, (width - left - right).max(0.0), panel.size),
            DockArea::Bottom => (
                left,
                height - dock_area_thickness(panels, DockArea::Bottom) + slot,
                (width - left - right).max(0.0),
                panel.size,
            ),
            DockArea::Floating => continue,
        };
        rects.push((index, rect));
    }
    rects
}

/// 浮动面板矩形：按序号级联 `(x, y, w, h)`。
pub fn dock_floating_rect(index: usize, width: f64, height: f64, size: f64) -> (f64, f64, f64, f64) {
    let offset = index as f64 * DOCK_FLOAT_CASCADE;
    let w = size.min(width.max(1.0));
    let h = (size * 0.75).min(height.max(1.0));
    (width - w - 24.0 + offset.min(60.0), 24.0 + offset, w, h)
}

/// 拖拽命中：距边 ≤ margin 返回最近边；否则 None（中央不可停靠）。
pub fn dock_hit_zone(x: f64, y: f64, width: f64, height: f64, margin: f64) -> Option<DockArea> {
    let distances = [
        (DockArea::Left, x),
        (DockArea::Right, width - x),
        (DockArea::Top, y),
        (DockArea::Bottom, height - y),
    ];
    let mut best: Option<(DockArea, f64)> = None;
    for (area, distance) in distances {
        if distance <= margin && best.map(|(_, d)| distance < d).unwrap_or(true) {
            best = Some((area, distance));
        }
    }
    best.map(|(area, _)| area)
}

/// 尺寸钳制（`[DOCK_MIN_PANEL_SIZE, max]`）。
pub fn dock_clamp_size(size: f64, max: f64) -> f64 {
    size.clamp(DOCK_MIN_PANEL_SIZE, max.max(DOCK_MIN_PANEL_SIZE))
}

/// 标题栏按钮矩形：`(浮动按钮, 关闭按钮)`（从右往左排；特性关闭则 None）。
pub fn dock_title_button_rects(
    title_bar_width: f64,
    title_bar_height: f64,
    features: DockFeatures,
) -> (Option<(f64, f64, f64, f64)>, Option<(f64, f64, f64, f64)>) {
    let y = (title_bar_height - DOCK_BUTTON_SIZE) * 0.5;
    let mut right = title_bar_width - DOCK_BUTTON_MARGIN;
    let mut close = None;
    let mut float = None;
    if features.closable {
        right -= DOCK_BUTTON_SIZE;
        close = Some((right, y, DOCK_BUTTON_SIZE, DOCK_BUTTON_SIZE));
    }
    if features.floatable {
        right -= DOCK_BUTTON_SIZE + 4.0;
        float = Some((right, y, DOCK_BUTTON_SIZE, DOCK_BUTTON_SIZE));
    }
    (float, close)
}

// ---------------------------------------------------------------------------
// 状态实体
// ---------------------------------------------------------------------------

/// 停靠面板族状态。
pub struct DockState {
    /// 面板列表（顺序即同区堆叠顺序）。
    pub panels: Vec<DockPanel>,
    /// 允许区域。
    pub allowed_areas: DockAllowedAreas,
    /// 特性位。
    pub features: DockFeatures,
    /// 当前激活面板。
    pub active: Option<usize>,
    /// 标题栏高度。
    pub title_bar_height: f64,
    /// 分隔线宽。
    pub separator: f64,
}

impl DockState {
    /// 缺省构造。
    pub fn new() -> Self {
        Self {
            panels: Vec::new(),
            allowed_areas: DockAllowedAreas::all(),
            features: DockFeatures::default(),
            active: None,
            title_bar_height: DOCK_TITLE_BAR_HEIGHT,
            separator: DOCK_SEPARATOR,
        }
    }

    /// 追加面板。
    pub fn add_panel(&mut self, panel: DockPanel, cx: &mut Context<Self>) {
        self.panels.push(panel);
        cx.notify();
    }

    /// 按键移除。
    pub fn remove_panel(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some(index) = self.panels.iter().position(|panel| panel.key == key) {
            self.panels.remove(index);
            if self.active == Some(index) {
                self.active = None;
            }
            cx.notify();
        }
    }

    /// 设置区域（不被允许的区域无效）。
    pub fn set_panel_area(&mut self, index: usize, area: DockArea, cx: &mut Context<Self>) {
        if !self.allowed_areas.allows(area) {
            return;
        }
        if let Some(panel) = self.panels.get_mut(index) {
            panel.area = area;
            cx.notify();
        }
    }

    /// 切换浮动（在 Floating 与上次停靠边之间；Floatable 关闭时无效）。
    pub fn toggle_panel_floating(&mut self, index: usize, cx: &mut Context<Self>) {
        if !self.features.floatable {
            return;
        }
        if let Some(panel) = self.panels.get_mut(index) {
            panel.area = if panel.area == DockArea::Floating {
                DockArea::Left
            } else {
                DockArea::Floating
            };
            cx.notify();
        }
    }

    /// 切换可见性。
    pub fn toggle_panel_visible(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(panel) = self.panels.get_mut(index) {
            panel.visible = !panel.visible;
            cx.notify();
        }
    }

    /// 设置尺寸（钳到 [80, max]）。
    pub fn set_panel_size(&mut self, index: usize, size: f64, max: f64, cx: &mut Context<Self>) {
        if !size.is_finite() {
            return;
        }
        if let Some(panel) = self.panels.get_mut(index) {
            panel.size = dock_clamp_size(size, max);
            cx.notify();
        }
    }

    /// 激活面板。
    pub fn activate(&mut self, index: usize, cx: &mut Context<Self>) {
        self.active = Some(index);
        cx.notify();
    }
}

impl Default for DockState {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// 元素
// ---------------------------------------------------------------------------

/// 可停靠面板容器。
#[derive(gpui_kit::IntoElement)]
pub struct DockWidget {
    id: ElementId,
    state: Entity<DockState>,
    width: f64,
    height: f64,
    center: Option<AnyElement>,
    panel_contents: Vec<(SharedString, AnyElement)>,
}

impl DockWidget {
    /// 创建（缺省 640×420）。
    pub fn new(id: impl Into<ElementId>, state: &Entity<DockState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            width: 640.0,
            height: 420.0,
            center: None,
            panel_contents: Vec::new(),
        }
    }

    /// 显式尺寸。
    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// 中央内容。
    pub fn center(mut self, content: impl IntoElement) -> Self {
        self.center = Some(content.into_any_element());
        self
    }

    /// 面板内容（按 key 匹配）。
    pub fn panel_content(mut self, key: impl Into<SharedString>, content: impl IntoElement) -> Self {
        self.panel_contents.push((key.into(), content.into_any_element()));
        self
    }
}

impl RenderOnce for DockWidget {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let st = self.state.read(cx);
        let panels = st.panels.clone();
        let features = st.features;
        let title_bar_height = st.title_bar_height;
        let width = self.width;
        let height = self.height;

        let background = p.q(ColorGroup::Normal, Role::Window).to_hsla();
        let title_bg = p.q(ColorGroup::Normal, Role::Button).to_hsla();
        let title_text = p.q(ColorGroup::Normal, Role::ButtonText).to_hsla();
        let border = p.q(ColorGroup::Normal, Role::Mid).to_hsla();
        let mut contents: std::collections::HashMap<SharedString, AnyElement> =
            self.panel_contents.into_iter().collect();

        let content_rect = dock_content_rect(width, height, &panels);
        let center_layer = div()
            .absolute()
            .left(px(content_rect.0 as f32))
            .top(px(content_rect.1 as f32))
            .w(px(content_rect.2 as f32))
            .h(px(content_rect.3 as f32))
            .flex()
            .items_center()
            .justify_center()
            .when_some(self.center, |el, center| el.child(center));

        let panel_layers: Vec<_> = dock_panel_rects(width, height, &panels).into_iter().map(
            |(index, (x, y, w, h))| {
                let panel = &panels[index];
                let content = contents.remove(&panel.key);
                let (float_rect, close_rect) =
                    dock_title_button_rects(w, title_bar_height, features);
                let state = self.state.clone();
                let state_float = self.state.clone();
                let state_close = self.state.clone();
                div()
                    .absolute()
                    .left(px(x as f32))
                    .top(px(y as f32))
                    .w(px(w as f32))
                    .h(px(h as f32))
                    .bg(background)
                    .border_r_1()
                    .border_color(border)
                    .id(ElementId::NamedInteger("dock-panel".into(), index as u64))
                    .when(features.movable, |el| {
                        el.on_click(move |_, _, cx| {
                            state.update(cx, |s, cx| s.activate(index, cx));
                        })
                    })
                    .child(
                        div()
                            .h(px(title_bar_height as f32))
                            .flex()
                            .items_center()
                            .px(px(8.0))
                            .bg(title_bg)
                            .border_b_1()
                            .border_color(border)
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(title_text)
                            .child(panel.title.clone())
                            .when_some(float_rect, |el, (bx, by, bw, bh)| {
                                el.child(
                                    div()
                                        .id(ElementId::NamedInteger("dock-float".into(), index as u64))
                                        .absolute()
                                        .left(px(bx as f32))
                                        .top(px(by as f32))
                                        .w(px(bw as f32))
                                        .h(px(bh as f32))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(3.0))
                                        .hover(|h| h.bg(Hsla { a: 0.12, ..title_text }))
                                        .on_click(move |_, _, cx| {
                                            state_float
                                                .update(cx, |s, cx| s.toggle_panel_floating(index, cx));
                                        })
                                        .child("⧉"),
                                )
                            })
                            .when_some(close_rect, |el, (bx, by, bw, bh)| {
                                el.child(
                                    div()
                                        .id(ElementId::NamedInteger("dock-close".into(), index as u64))
                                        .absolute()
                                        .left(px(bx as f32))
                                        .top(px(by as f32))
                                        .w(px(bw as f32))
                                        .h(px(bh as f32))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(3.0))
                                        .hover(|h| h.bg(Hsla { a: 0.12, ..title_text }))
                                        .on_click(move |_, _, cx| {
                                            state_close.update(cx, |s, cx| {
                                                s.toggle_panel_visible(index, cx)
                                            });
                                        })
                                        .child("×"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(title_bar_height as f32))
                            .right_0()
                            .bottom_0()
                            .overflow_hidden()
                            .when_some(content, |el, content| el.child(content)),
                    )
            },
        ).collect();

        // 浮动面板层：级联摆放。
        let mut float_index = 0usize;
        let floating_layers = panels
            .iter()
            .enumerate()
            .filter(|(_, panel)| panel.visible && panel.area == DockArea::Floating)
            .map(|(index, panel)| {
                let (x, y, w, h) = dock_floating_rect(float_index, width, height, panel.size);
                float_index += 1;
                let content = contents.remove(&panel.key);
                let state_close = self.state.clone();
                div()
                    .absolute()
                    .left(px(x as f32))
                    .top(px(y as f32))
                    .w(px(w as f32))
                    .h(px(h as f32))
                    .bg(background)
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(border)
                    .child(
                        div()
                            .h(px(title_bar_height as f32))
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(8.0))
                            .bg(title_bg)
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(title_text)
                            .child(panel.title.clone())
                            .child(
                                div()
                                    .id(ElementId::NamedInteger("dock-float-close".into(), index as u64))
                                    .w(px(DOCK_BUTTON_SIZE as f32))
                                    .h(px(DOCK_BUTTON_SIZE as f32))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(3.0))
                                    .hover(|h| h.bg(Hsla { a: 0.12, ..title_text }))
                                    .on_click(move |_, _, cx| {
                                        state_close.update(cx, |s, cx| {
                                            s.toggle_panel_visible(index, cx)
                                        });
                                    })
                                    .child("×"),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(title_bar_height as f32))
                            .right_0()
                            .bottom_0()
                            .overflow_hidden()
                            .when_some(content, |el, content| el.child(content)),
                    )
            });

        let id = self.id.clone();
        let a11y_id = a11y::id("dock", &id.to_string());
        div()
            .id(id)
            .a11y_role(a11y::Role::Group)
            .a11y_id(a11y_id)
            .a11y_label(a11y::label(a11y::KEY_DOCK))
            .relative()
            .overflow_hidden()
            .w(px(width as f32))
            .h(px(height as f32))
            .flex_shrink_0()
            .bg(background)
            .child(center_layer)
            .children(panel_layers)
            .children(floating_layers)
    }
}

// ---------------------------------------------------------------------------
// 单测
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(key: &str, area: DockArea, size: f64) -> DockPanel {
        DockPanel::new(key, key).area(area).size(size)
    }

    #[test]
    fn area_thickness_sums_sizes_and_separators() {
        let panels = vec![
            panel("a", DockArea::Left, 100.0),
            panel("b", DockArea::Left, 150.0),
            panel("c", DockArea::Right, 80.0),
        ];
        assert_eq!(dock_area_thickness(&panels, DockArea::Left), 252.0);
        assert_eq!(dock_area_thickness(&panels, DockArea::Right), 81.0);
        assert_eq!(dock_area_thickness(&panels, DockArea::Top), 0.0);
        // 隐藏面板不计。
        let mut hidden = panels.clone();
        hidden[0].visible = false;
        assert_eq!(dock_area_thickness(&hidden, DockArea::Left), 151.0);
    }

    #[test]
    fn content_rect_subtracts_docked_bands() {
        let panels = vec![panel("a", DockArea::Left, 200.0)];
        let (x, y, w, h) = dock_content_rect(640.0, 400.0, &panels);
        assert_eq!((x, y, w, h), (201.0, 0.0, 439.0, 400.0));
        let panels = vec![
            panel("a", DockArea::Left, 100.0),
            panel("b", DockArea::Right, 50.0),
            panel("c", DockArea::Top, 60.0),
            panel("d", DockArea::Bottom, 40.0),
        ];
        let (x, y, w, h) = dock_content_rect(640.0, 400.0, &panels);
        assert_eq!((x, y, w, h), (101.0, 61.0, 488.0, 298.0));
    }

    #[test]
    fn panel_rects_stack_in_area() {
        let panels = vec![
            panel("a", DockArea::Left, 100.0),
            panel("b", DockArea::Left, 80.0),
            panel("c", DockArea::Right, 60.0),
        ];
        let rects = dock_panel_rects(640.0, 400.0, &panels);
        assert_eq!(
            rects,
            vec![
                (0, (0.0, 0.0, 100.0, 400.0)),
                (1, (0.0, 101.0, 80.0, 400.0)),
                (2, (579.0, 0.0, 60.0, 400.0)),
            ]
        );
    }

    #[test]
    fn top_band_spans_between_side_bands() {
        let panels = vec![
            panel("a", DockArea::Left, 100.0),
            panel("b", DockArea::Right, 50.0),
            panel("c", DockArea::Top, 40.0),
        ];
        let rects = dock_panel_rects(640.0, 400.0, &panels);
        assert_eq!(rects[2], (2, (101.0, 0.0, 488.0, 40.0)));
    }

    #[test]
    fn hit_zone_picks_nearest_edge() {
        assert_eq!(dock_hit_zone(5.0, 200.0, 640.0, 400.0, 36.0), Some(DockArea::Left));
        assert_eq!(dock_hit_zone(635.0, 200.0, 640.0, 400.0, 36.0), Some(DockArea::Right));
        assert_eq!(dock_hit_zone(300.0, 3.0, 640.0, 400.0, 36.0), Some(DockArea::Top));
        assert_eq!(dock_hit_zone(300.0, 397.0, 640.0, 400.0, 36.0), Some(DockArea::Bottom));
        assert_eq!(dock_hit_zone(300.0, 200.0, 640.0, 400.0, 36.0), None);
    }

    #[test]
    fn size_clamps_to_minimum() {
        assert_eq!(dock_clamp_size(10.0, 300.0), DOCK_MIN_PANEL_SIZE);
        assert_eq!(dock_clamp_size(500.0, 300.0), 300.0);
        assert_eq!(dock_clamp_size(150.0, 300.0), 150.0);
    }

    #[test]
    fn title_buttons_right_aligned() {
        let features = DockFeatures::default();
        let (float, close) = dock_title_button_rects(200.0, 28.0, features);
        let (fx, fy, fw, fh) = float.unwrap();
        let (cx, cy, cw, ch) = close.unwrap();
        assert_eq!((cx, cy, cw, ch), (177.0, 5.0, 18.0, 18.0));
        assert_eq!((fx, fy, fw, fh), (155.0, 5.0, 18.0, 18.0));
        let none = DockFeatures { closable: false, floatable: false, movable: false };
        assert_eq!(dock_title_button_rects(200.0, 28.0, none), (None, None));
    }

    #[test]
    fn floating_rect_cascades() {
        let (x, y, w, h) = dock_floating_rect(0, 640.0, 420.0, 200.0);
        assert_eq!((x, y, w, h), (416.0, 24.0, 200.0, 150.0));
        let (x, y, _, _) = dock_floating_rect(2, 640.0, 420.0, 200.0);
        assert_eq!((x, y), (452.0, 60.0));
    }

    #[test]
    fn allowed_areas_gate() {
        let mut state = DockState::new();
        state.allowed_areas = DockAllowedAreas::horizontal();
        assert!(state.allowed_areas.allows(DockArea::Left));
        assert!(!state.allowed_areas.allows(DockArea::Top));
        assert!(state.allowed_areas.allows(DockArea::Floating));
        state.panels.push(panel("a", DockArea::Left, 100.0));
        // set_panel_area 需要 cx，这里验证纯函数侧与状态缺省。
        assert_eq!(state.panels[0].area, DockArea::Left);
        assert_eq!(DockAllowedAreas::all(), DockAllowedAreas { left: true, right: true, top: true, bottom: true });
    }
}
