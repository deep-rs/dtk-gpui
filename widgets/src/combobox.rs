//! DComboBox 基础组合框（M14/T9）——下拉列表 + 选中 + 键盘。
//!
//! 真值来源：
//! - `dtkwidget/src/widgets/dcombobox.cpp`：`setMaxVisibleItems(10)`；
//!   `computeWidthHint` 按最长项 + `CT_ComboBox` 的省略号宽度计算弹层宽。
//! - `qt6integration/styleplugins/chameleon/chameleonstyle.cpp` CC_ComboBox：
//!   非编辑态字段 = `PE_PanelButtonCommand`（普通按钮面板：36 高、圆角 8、
//!   Light→Dark 渐变、1px FrameBorder）；文本左内边距
//!   `Layout_ChildMarginWidth(4) + ComboBox_ContentLeftMargin(6) = 10`，
//!   右侧让出 `ComboBox_ArrowButtonWidth(40)`；文本 `ElideRight`。
//!
//! 基础版范围：非编辑、纯文本项、单选。不含可编辑输入框、图标项、
//! 分组/多选；弹层超过 [`COMBO_MAX_VISIBLE_ITEMS`] 项时按滚动窗口渲染
//! （滚轮/键盘高亮自动滚动，右侧显示滑块，对齐 QComboBox 弹出列表）。
//!
//! 键盘（Qt QComboBox 非编辑态语义）：
//! - 关闭：`Up/Down/Home/End` 直接改选中项；`Space/Enter/F4` 打开；
//! - 打开：`Up/Down/Home/End` 移动高亮；`Enter/Space` 确认并关闭；
//!   `Escape` 关闭不确认。
//!
//! 弹出动效（A7/T7），真值来源 Fluent：
//! - **高度揭示**：`comboboxpopupanimation_p.cpp`（`AnimationDuration = 300`，
//!   `QVariantAnimation` + `QEasingCurve::OutCubic`——非 QNumberStyleAnimation，
//!   缓动有效）：弹层窗口高度 1→终值生长、列表 view 贴生长边滑入。
//!   等价 gpui 合成与 T1 menu 揭示同构（见 `menu.rs` 模块文档推导）：
//!   `overflow_hidden` 容器高度 `combo_reveal_height` 生长 + 内容 absolute
//!   贴生长边（向下开贴 bottom）。关闭不播揭示动画（同文件注释「关闭完全
//!   交还 Qt」），弹层即时卸载。
//! - **列表淡入**：proposal A7 口径，透明度 0→1 与揭示同步（300ms
//!   OutCubic）。
//! - **阴影**：`combo_popup_shadow` 挂在揭示容器上——Qt 弹层窗口阴影随
//!   窗口高度生长，容器自身阴影不被自身 `overflow_hidden` 裁剪。
//! - **箭头旋转 + 底边 Accent 线**（fluentui3style.cpp CC_ComboBox 动画区段
//!   ≈L1889）：`QNumberStyleAnimation` 0↔180，300ms `InOutSine`、收起 180ms
//!   （非 ExComboBox）；注意 `QNumberStyleAnimation::currentValue` 线性覆写
//!   缓动（T3 教训），实际为**线性**时间。驱动两处绘制：箭头 Chevron
//!   `painter->rotate(angle)`（180° 朝上）；非编辑组合框展开时底边
//!   `inputUnderlineFocusedHeight = 2` px Accent 线经 `drawRoundedUnderline`
//!   从中心向两侧展开（`expandProgress = angle / 180`，与 T8 line_edit
//!   聚焦下划线同款机制）。动画 key 按开合代次（epoch）隔离，重开/收起
//!   均从 t=0 重播；reduce_motion 由 gpui 动画层落终态（motion 契约）。
//!
//! 简化：弹层仅向下揭示（基础版即只向下定位；Fluent 的 opensAbove 需要窗口
//! 坐标测量，超出本任务范围）。

use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{
    Animation, AnimationExt as _, canvas, deferred, div, point, px, App, Context, ElementId, Entity,
    FocusHandle, Focusable, IntoElement, KeyDownEvent, MouseButton, PathBuilder, RenderOnce,
    SharedString, Window,
};

use theme::color::DtkColor;
use theme::font::DtkThemeFontExt;
use theme::ActiveDtkTheme;

use crate::a11y::{self, A11yExt as _};
use crate::buttons::{BrushState, ButtonKind, button_geometry, resolve_button_colors};
use crate::motion::{ease_out_cubic, effective_ms, ms};
use crate::tabbar::measure_text_width;

// ---------------------------------------------------------------------------
// 几何 / 行为常量
// ---------------------------------------------------------------------------

/// 字段右侧箭头区宽度（chameleon `ComboBox_ArrowButtonWidth`）。
pub const COMBO_ARROW_WIDTH: f64 = 40.0;
/// 字段文本左内边距（`Layout_ChildMarginWidth + ComboBox_ContentLeftMargin`）。
pub const COMBO_TEXT_LEFT: f64 = 10.0;
/// 字段文本右缘预留（给箭头区让位）。
pub const COMBO_TEXT_RIGHT: f64 = 30.0;
/// 弹层与字段的间距。
pub const COMBO_POPUP_GAP: f64 = 4.0;
/// 弹层项高（与按钮/输入行高一致）。
pub const COMBO_ITEM_HEIGHT: f64 = 36.0;
/// 弹层内边距。
pub const COMBO_POPUP_PADDING: f64 = 4.0;
/// 弹层最大可见项数（DComboBox `MaxVisibleItems`）。
pub const COMBO_MAX_VISIBLE_ITEMS: usize = 10;
/// 默认字段宽度（未按内容测量时的兜底）。
pub const COMBO_DEFAULT_WIDTH: f64 = 200.0;
/// 弹层圆角（PM_FrameRadius）。
pub const COMBO_POPUP_RADIUS: f64 = 8.0;
/// 弹层揭示 + 列表淡入时长（Fluent `comboboxpopupanimation_p.cpp`
/// `AnimationDuration`，OutCubic——QVariantAnimation 缓动有效）。
pub const COMBO_POPUP_REVEAL_MS: u64 = 300;
/// 箭头旋转 / 底边 Accent 线展开时长（CC_ComboBox `QNumberStyleAnimation`
/// 300ms；`currentValue` 线性覆写 → 实际线性时间）。
pub const COMBO_FIELD_OPEN_MS: u64 = 300;
/// 箭头旋转 / 底边线收起时长（Fluent：非 ExComboBox 收起加快到 180ms）。
pub const COMBO_FIELD_CLOSE_MS: u64 = 180;
/// 底边 Accent 线高度（Fluent `inputUnderlineFocusedHeight = 2`）。
pub const COMBO_UNDERLINE_HEIGHT: f64 = 2.0;

// ---------------------------------------------------------------------------
// 动效数学（纯函数）
// ---------------------------------------------------------------------------

/// 揭示进度的可见高度：`full × ease_out_cubic(t)`（Fluent 遮罩/窗口高度
/// 生长；内容贴生长边滑入，gpui 端等价合成见模块文档）。
pub fn combo_reveal_height(full: f64, t: f32) -> f64 {
    full * f64::from(ease_out_cubic(t))
}

/// 箭头旋转角（度，顺时针）：打开 0→180、收起 180→0
/// （CC_ComboBox `angle = 180 × t` / `180 × (1−t)`）。
pub fn combo_arrow_angle(open: bool, t: f32) -> f64 {
    let t = (t.clamp(0.0, 1.0)) as f64;
    if open { 180.0 * t } else { 180.0 * (1.0 - t) }
}

/// 底边 Accent 线几何 `(宽, 左缘偏移)`：从中心向两侧展开
/// （`drawRoundedUnderline`：activeRect 居中，稳态 progress=1 覆盖全宽）。
pub fn combo_underline_span(full_width: f64, progress: f64) -> (f64, f64) {
    let progress = progress.clamp(0.0, 1.0);
    let width = full_width * progress;
    (width, (full_width - width) / 2.0)
}

/// 弹层自然高度：内边距 ×2 + 可见行数 × 行高 + 边框 1px ×2
/// （与渲染结构逐项对应；空列表打不开，最少按 1 行计）。
pub fn combo_popup_height(item_count: usize) -> f64 {
    let rows = item_count.min(COMBO_MAX_VISIBLE_ITEMS).max(1);
    2.0 * COMBO_POPUP_PADDING + rows as f64 * COMBO_ITEM_HEIGHT + 2.0
}

// ---------------------------------------------------------------------------
// 纯逻辑模型（选中 / 开合 / 高亮 / 键盘）
// ---------------------------------------------------------------------------

/// 组合框的纯状态机：不依赖窗口/焦点，便于单测。
pub struct ComboBoxModel {
    items: Vec<SharedString>,
    selected: usize,
    open: bool,
    /// 打开时的高亮项（键盘/鼠标移动；确认后才改 selected）。
    highlight: Option<usize>,
    /// 弹层滚动窗口的第一项下标（项数超过可见上限时生效）。
    popup_offset: usize,
    /// 开合代次：每次开/合自增，作动画 key（重开/收起从 t=0 重播，
    /// 不复用已收敛动画——menu.rs 同款教训）。
    epoch: u64,
}

impl ComboBoxModel {
    /// 带初始项创建；默认选中第 0 项。
    pub fn new<I: Into<SharedString>>(items: Vec<I>) -> Self {
        Self {
            items: items.into_iter().map(Into::into).collect(),
            selected: 0,
            open: false,
            highlight: None,
            popup_offset: 0,
            epoch: 0,
        }
    }

    /// 项列表。
    pub fn items(&self) -> &[SharedString] {
        &self.items
    }

    /// 当前选中下标（空列表为 0）。
    pub fn selected_index(&self) -> usize {
        self.selected
    }

    /// 当前选中项文本（空列表为空串）。
    pub fn selected_text(&self) -> SharedString {
        self.items
            .get(self.selected)
            .cloned()
            .unwrap_or_else(|| SharedString::from(""))
    }

    /// 弹层是否打开。
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// 打开时的高亮项。
    pub fn highlight(&self) -> Option<usize> {
        self.highlight
    }

    /// 替换项列表：选中下标钳到新范围；打开时高亮跟随选中。
    /// 返回是否发生变化。
    pub fn set_items<I: Into<SharedString>>(&mut self, items: Vec<I>) -> bool {
        let items: Vec<SharedString> = items.into_iter().map(Into::into).collect();
        let changed = items != self.items;
        if !changed {
            return false;
        }
        self.items = items;
        if self.items.is_empty() {
            let was_open = self.open;
            self.selected = 0;
            self.open = false;
            self.highlight = None;
            self.popup_offset = 0;
            if was_open {
                self.epoch += 1;
            }
        } else {
            self.selected = self.selected.min(self.items.len() - 1);
            if self.open {
                self.highlight = Some(self.selected);
                self.show_index(self.selected);
            } else {
                self.popup_offset = self.popup_offset.min(self.max_popup_offset());
            }
        }
        true
    }

    /// 选中某一项并关闭弹层（点击/Enter 确认）。
    pub fn select(&mut self, index: usize) -> bool {
        if index >= self.items.len() {
            return false;
        }
        let was_open = self.open;
        let changed = self.selected != index || self.open;
        self.selected = index;
        self.open = false;
        self.highlight = None;
        if was_open {
            self.epoch += 1;
        }
        changed
    }

    /// 设置弹层开合；空列表不能打开。返回是否变化。
    pub fn set_open(&mut self, open: bool) -> bool {
        if self.items.is_empty() || self.open == open {
            return false;
        }
        self.open = open;
        self.epoch += 1;
        self.highlight = open.then_some(self.selected);
        if open {
            self.show_index(self.selected);
        }
        true
    }

    /// 切换弹层开合。
    pub fn toggle_open(&mut self) -> bool {
        self.set_open(!self.open)
    }

    /// 打开态移动高亮（循环）；关闭态等同于改选中项（Qt Up/Down 行为）。
    pub fn move_highlight(&mut self, delta: isize) -> bool {
        if self.items.is_empty() {
            return false;
        }
        let len = self.items.len() as isize;
        let base = if self.open {
            self.highlight.unwrap_or(self.selected)
        } else {
            self.selected
        } as isize;
        let next = (base + delta).rem_euclid(len) as usize;
        self.move_highlight_to(next)
    }

    /// 高亮/选中直接跳到某一项（Home/End）。
    pub fn move_highlight_to(&mut self, index: usize) -> bool {
        if self.items.is_empty() || index >= self.items.len() {
            return false;
        }
        if self.open {
            let changed = self.highlight != Some(index);
            self.highlight = Some(index);
            self.show_index(index);
            changed
        } else {
            let changed = self.selected != index;
            self.selected = index;
            changed
        }
    }

    /// 确认高亮项（打开态 Enter/Space）：选中并关闭。
    pub fn accept_highlight(&mut self) -> bool {
        if !self.open {
            return false;
        }
        let index = self.highlight.unwrap_or(self.selected);
        self.select(index)
    }

    /// 弹层滚动窗口的第一项下标。
    pub fn popup_offset(&self) -> usize {
        self.popup_offset
    }

    /// 开合代次（动画 key：每次开/合自增）。
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// 弹层可滚动到的最大起始下标（不足一屏时为 0）。
    pub fn max_popup_offset(&self) -> usize {
        self.items.len().saturating_sub(COMBO_MAX_VISIBLE_ITEMS)
    }

    /// 设置弹层滚动窗口起点（越界钳制）。返回是否变化。
    pub fn set_popup_offset(&mut self, offset: usize) -> bool {
        let next = offset.min(self.max_popup_offset());
        if next == self.popup_offset {
            return false;
        }
        self.popup_offset = next;
        true
    }

    /// 滚动弹层 `delta` 项（正数向下）。返回是否变化。
    pub fn scroll_popup(&mut self, delta: isize) -> bool {
        let next = (self.popup_offset as isize + delta)
            .clamp(0, self.max_popup_offset() as isize) as usize;
        self.set_popup_offset(next)
    }

    /// 让 `index` 落在可见窗口内（键盘移动高亮时调用）。
    fn show_index(&mut self, index: usize) {
        if index < self.popup_offset {
            self.popup_offset = index;
        } else if index >= self.popup_offset + COMBO_MAX_VISIBLE_ITEMS {
            self.popup_offset = index + 1 - COMBO_MAX_VISIBLE_ITEMS;
        }
        self.popup_offset = self.popup_offset.min(self.max_popup_offset());
    }

    /// 键名（gpui `KeyDownEvent.keystroke.key`）驱动；返回是否处理。
    ///
    /// 与 `on_key_down` 分离，便于单测不构造窗口事件。
    pub fn handle_key(&mut self, key: &str) -> bool {
        match key {
            "up" => self.move_highlight(-1),
            "down" => self.move_highlight(1),
            "home" => self.move_highlight_to(0),
            "end" => self
                .items
                .len()
                .checked_sub(1)
                .map(|last| self.move_highlight_to(last))
                .unwrap_or(false),
            "enter" | "space" => {
                if self.open {
                    self.accept_highlight()
                } else {
                    self.set_open(true)
                }
            }
            "escape" => self.set_open(false),
            "f4" => self.toggle_open(),
            _ => false,
        }
    }
}

// ---------------------------------------------------------------------------
// 状态（模型 + 焦点）
// ---------------------------------------------------------------------------

/// DComboBox 状态（调用方以 `cx.new` 持有）。
pub struct ComboBoxState {
    model: ComboBoxModel,
    focus: FocusHandle,
}

impl ComboBoxState {
    /// 空组合框（之后用 [`ComboBoxState::model_mut`] 的 `set_items` 填充）。
    pub fn new(cx: &mut App) -> Self {
        Self::with_items(Vec::<SharedString>::new(), cx)
    }

    /// 带初始项创建；默认选中第 0 项。
    pub fn with_items<I: Into<SharedString>>(items: Vec<I>, cx: &mut App) -> Self {
        Self {
            model: ComboBoxModel::new(items),
            focus: cx.focus_handle(),
        }
    }

    /// 只读模型。
    pub fn model(&self) -> &ComboBoxModel {
        &self.model
    }

    /// 可变模型（选中/开合等交互改这里）。
    pub fn model_mut(&mut self) -> &mut ComboBoxModel {
        &mut self.model
    }

    /// 焦点句柄（字段点击后获得焦点，键盘事件用它路由）。
    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.model.handle_key(event.keystroke.key.as_str()) {
            cx.notify();
        }
    }
}

// ---------------------------------------------------------------------------
// 控件
// ---------------------------------------------------------------------------

/// DComboBox：按钮面板字段 + 浮层列表。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct ComboBox {
    id: ElementId,
    state: Entity<ComboBoxState>,
    width: f64,
    disabled: bool,
    label: Option<SharedString>,
}

impl ComboBox {
    /// `id` 在当前视图内必须唯一（弹层/项 id 与键盘路由都按它派生）。
    pub fn new(id: impl Into<ElementId>, state: &Entity<ComboBoxState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            width: COMBO_DEFAULT_WIDTH,
            disabled: false,
            label: None,
        }
    }

    /// 字段宽度（默认 200；弹层至少同宽）。
    pub fn width(mut self, width: f64) -> Self {
        self.width = width.max(COMBO_ARROW_WIDTH + COMBO_TEXT_LEFT + COMBO_TEXT_RIGHT);
        self
    }

    /// 禁用态（按钮 Disabled 色组）。
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// 可访问名（默认取当前选中项文本）。
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

fn child_id(base: &ElementId, name: impl Into<SharedString>) -> ElementId {
    ElementId::from((base.clone(), name.into()))
}

impl RenderOnce for ComboBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (h, radius, _) = button_geometry(cx);
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_is_dark();
        let family = cx.dtk_font().effective_family();

        let (items, selected, open, highlight, popup_offset, focus, selected_text, epoch) = {
            let s = self.state.read(cx);
            let m = s.model();
            (
                m.items().to_vec(),
                m.selected_index(),
                m.is_open(),
                m.highlight(),
                m.popup_offset(),
                s.focus_handle(),
                m.selected_text(),
                m.epoch(),
            )
        };

        let normal = resolve_button_colors(ButtonKind::Push, BrushState::Normal, &p, dark);
        let hover = resolve_button_colors(ButtonKind::Push, BrushState::Hover, &p, dark);
        let press = resolve_button_colors(ButtonKind::Push, BrushState::Press, &p, dark);
        let disabled = resolve_button_colors(ButtonKind::Push, BrushState::Disabled, &p, dark);
        let text_color = normal.fg;

        let a11y_id = a11y::id("combobox", &self.id.to_string());
        let a11y_label = self
            .label
            .clone()
            .unwrap_or_else(|| selected_text.clone());
        let a11y_list_id = a11y::id("combobox_list", &self.id.to_string());

        // 弹层宽度：最长项 + 省略号/内边距（>= 字段宽）。
        let max_item = items
            .iter()
            .map(|t| measure_text_width(window, t, &family, 16.0))
            .fold(0.0f64, f64::max);
        let popup_w = (max_item + 32.0).max(self.width);

        let state_toggle = self.state.clone();
        let focus_toggle = focus.clone();
        let state_row = self.state.clone();
        let id = self.id.clone();
        let accent = p.highlight().to_hsla();
        let field_width = self.width;
        let field_anim_ms = if open { COMBO_FIELD_OPEN_MS } else { COMBO_FIELD_CLOSE_MS };

        let field = div()
            .id(self.id.clone())
            .a11y_role(a11y::Role::ComboBox)
            .a11y_id(a11y_id)
            .a11y_label(a11y_label)
            .a11y_expanded(open)
            .relative()
            .w(px(self.width as f32))
            .h(h)
            .rounded(radius)
            .text_size(px(16.))
            .text_color(text_color)
            .track_focus(&focus)
            .on_key_down(window.listener_for(&self.state, ComboBoxState::on_key_down))
            .when(self.disabled, |d| {
                d.bg(disabled.bg)
                    .text_color(disabled.fg)
                    .cursor_default()
            })
            .when(!self.disabled, |d| {
                d.bg(normal.bg)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover.bg))
                    .active(move |s| s.bg(press.bg))
                    .on_mouse_down(MouseButton::Left, move |_event, window, cx| {
                        focus_toggle.focus(window, cx);
                        state_toggle.update(cx, |s, cx| {
                            if s.model_mut().toggle_open() {
                                cx.notify();
                            }
                        });
                    })
            })
            // 选中文本：左 10、右让 30，省略号截断（chameleon ElideRight）。
            .child(
                div()
                    .absolute()
                    .left(px(COMBO_TEXT_LEFT as f32))
                    .right(px(COMBO_TEXT_RIGHT as f32))
                    .top_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .text_ellipsis()
                    .child(selected_text),
            )
            // 底边 Accent 线随字段外框圆角裁剪（drawRoundedUnderline 语义）。
            .overflow_hidden()
            // 箭头旋转 + 底边线展开：CC_ComboBox 0↔180 过渡（开 300ms /
            // 收 180ms；QNumberStyleAnimation currentValue 线性覆写 → 线性）。
            .with_animation(
                child_id(&id, SharedString::from(format!("field-{epoch}"))),
                Animation::new(ms(effective_ms(field_anim_ms, cx))),
                move |el, t| {
                    let angle = combo_arrow_angle(open, t);
                    let progress = angle / 180.0;
                    let el = el.when(progress > 0.0, |el| {
                        let (uw, ul) = combo_underline_span(field_width, progress);
                        el.child(
                            div()
                                .absolute()
                                .left(px(ul as f32))
                                .bottom_0()
                                .w(px(uw as f32))
                                .h(px(COMBO_UNDERLINE_HEIGHT as f32))
                                .bg(accent),
                        )
                    });
                    // 箭头：右侧 40 宽区内居中画 10×5 折线，按 angle 旋转
                    // （180° 朝上，`painter->rotate(angle)` 等价）。
                    el.child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                let cx_ =
                                    f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.0;
                                let cy_ =
                                    f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.0;
                                let (sin, cos) = (angle as f32).to_radians().sin_cos();
                                let rot =
                                    |dx: f32, dy: f32| (cx_ + dx * cos - dy * sin, cy_ + dx * sin + dy * cos);
                                let (x0, y0) = rot(-5.0, -2.5);
                                let (x1, y1) = rot(0.0, 2.5);
                                let (x2, y2) = rot(5.0, -2.5);
                                let mut path = PathBuilder::stroke(px(1.5));
                                path.move_to(point(px(x0), px(y0)));
                                path.line_to(point(px(x1), px(y1)));
                                path.line_to(point(px(x2), px(y2)));
                                if let Ok(path) = path.build() {
                                    window.paint_path(path, text_color);
                                }
                            },
                        )
                        .absolute()
                        .right_0()
                        .top_0()
                        .w(px(COMBO_ARROW_WIDTH as f32))
                        .h(h),
                    )
                },
            );

        let popup = open.then(|| {
            let visible_rows = items.len().min(COMBO_MAX_VISIBLE_ITEMS);
            let offset = popup_offset.min(items.len().saturating_sub(COMBO_MAX_VISIBLE_ITEMS));
            let popup_h = combo_popup_height(items.len());
            let state_scroll = self.state.clone();
            let rows = items
                .iter()
                .skip(offset)
                .take(COMBO_MAX_VISIBLE_ITEMS)
                .enumerate()
                .map(|(i, text)| {
                    let index = offset + i;
                    let is_sel = index == selected;
                    let is_hl = highlight == Some(index);
                    let state = state_row.clone();
                    let row_id = child_id(&id, SharedString::from(format!("item-{i}")));
                    div()
                        .id(row_id)
                        .a11y_role(a11y::Role::ListBoxOption)
                        .a11y_id(a11y::id("combobox_option", &format!("{}-{i}", id)))
                        .a11y_label(text.clone())
                        .a11y_selected(is_sel)
                        .aria_position_in_set(index + 1)
                        .aria_size_of_set(items.len())
                        .h(px(COMBO_ITEM_HEIGHT as f32))
                        .px(px(COMBO_TEXT_LEFT as f32))
                        .flex()
                        .items_center()
                        .rounded(px(6.))
                        .text_ellipsis()
                        .cursor_pointer()
                        .when(is_sel, |d| {
                            d.bg(p.highlight().to_hsla())
                                .text_color(p.highlighted_text().to_hsla())
                        })
                        .when(!is_sel && is_hl, |d| d.bg(p.item_background().to_hsla()))
                        .when(!is_sel && !is_hl, |d| {
                            let hover_bg = p.item_background().to_hsla();
                            d.hover(move |s| s.bg(hover_bg))
                        })
                        .child(text.clone())
                        .on_mouse_down(MouseButton::Left, move |_event, _window, cx| {
                            // 阻止冒泡到字段的 toggle（否则选中后又被重新打开）。
                            cx.stop_propagation();
                            state.update(cx, |s, cx| {
                                if s.model_mut().select(index) {
                                    cx.notify();
                                }
                            });
                        })
                });

            // 列表淡入（0→1 与揭示同步）+ 内容贴生长边（向下开贴 bottom）：
            // Fluent 揭示的等价合成——容器长高、内容随揭开边缘滑入
            // （menu.rs 同构推导）；滚动指示相对内容层定位，揭示期被裁剪。
            let fade = div()
                .absolute()
                .left_0()
                .bottom_0()
                .w_full()
                .p(px(COMBO_POPUP_PADDING as f32))
                .flex()
                .flex_col()
                .with_animation(
                    child_id(&id, SharedString::from(format!("fade-{epoch}"))),
                    Animation::new(ms(effective_ms(COMBO_POPUP_REVEAL_MS, cx)))
                        .with_easing(ease_out_cubic),
                    move |el, t| el.opacity(t),
                )
                .children(rows)
                .when(items.len() > COMBO_MAX_VISIBLE_ITEMS, |d| {
                    let track = visible_rows as f64 * COMBO_ITEM_HEIGHT;
                    let handle = (track * visible_rows as f64 / items.len() as f64)
                        .max(24.0);
                    let top = COMBO_POPUP_PADDING
                        + (track - handle) * offset as f64
                            / (items.len() - COMBO_MAX_VISIBLE_ITEMS) as f64;
                    d.child(
                        div()
                            .absolute()
                            .right(px(4.))
                            .top(px(top as f32))
                            .w(px(4.))
                            .h(px(handle as f32))
                            .rounded(px(2.))
                            .bg(p.frame_border().to_hsla()),
                    )
                });

            // 揭示容器：高度 `combo_reveal_height` 0→popup_h（OutCubic 300ms）；
            // 底色/边框/阴影挂容器随揭示生长（Qt 弹层窗口阴影随窗口高度
            // 生长的等价；容器自身阴影不被自身 overflow_hidden 裁剪）。
            // 超过一屏时滚轮滚动弹层本身，不能再把滚动传给下层的设置页。
            div()
                .id(child_id(&id, "popup"))
                .a11y_role(a11y::Role::ListBox)
                .a11y_id(a11y_list_id)
                .absolute()
                .left_0()
                .top(px(f32::from(h) + COMBO_POPUP_GAP as f32))
                .w(px(popup_w as f32))
                .rounded(px(COMBO_POPUP_RADIUS as f32))
                .bg(p.window().to_hsla())
                .border_1()
                .border_color(p.frame_border().to_hsla())
                .shadow(vec![combo_popup_shadow()])
                .overflow_hidden()
                .when(items.len() > COMBO_MAX_VISIBLE_ITEMS, |d| {
                    d.on_scroll(move |event, _, cx| {
                        let dy = match event.delta {
                            gpui_kit::ScrollDelta::Pixels(point) => {
                                f64::from(point.y) / COMBO_ITEM_HEIGHT
                            }
                            gpui_kit::ScrollDelta::Lines(lines) => f64::from(lines.y),
                        };
                        if dy == 0.0 {
                            return;
                        }
                        state_scroll.update(cx, |s, cx| {
                            if s.model_mut().scroll_popup(-dy.round() as isize) {
                                cx.notify();
                            }
                        });
                        // 弹层打开且可滚动时滚轮到边界也不把滚动传给下层页面。
                        cx.stop_propagation();
                    })
                })
                .child(fade)
                .with_animation(
                    child_id(&id, SharedString::from(format!("reveal-{epoch}"))),
                    Animation::new(ms(effective_ms(COMBO_POPUP_REVEAL_MS, cx)))
                        .with_easing(ease_out_cubic),
                    move |el, t| el.h(px(combo_reveal_height(popup_h, t) as f32)),
                )
        });

        div()
            .id(child_id(&self.id, "root"))
            .relative()
            .w(px(self.width as f32))
            .h(h)
            .child(field)
            // 弹层延后到整棵树之后绘制（同 QComboBox 的弹出容器）：否则
            // 后续兄弟节点（表单下一行、页面其它卡片）会盖住展开的列表。
            .children(popup.map(deferred))
    }
}

// ---------------------------------------------------------------------------
// 可编辑组合框（QComboBox setEditable(true)）
// ---------------------------------------------------------------------------

/// 可编辑组合框状态：行编辑 + 弹出列表模型。
///
/// DTK 的 DComboBox 在 `setEditable(true)` 时字段是 QLineEdit（可自由输入），
/// 右侧箭头展开历史项。这里的文本真值在 [`InputState`] 里，列表模型只负责
/// 开合/高亮/滚动；选中列表项时把文本写回输入框。
pub struct EditableComboBoxState {
    input: Entity<InputState>,
    model: ComboBoxModel,
    focus: FocusHandle,
}

impl EditableComboBoxState {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        placeholder: impl Into<SharedString>,
    ) -> Self {
        let placeholder = placeholder.into();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        Self {
            input,
            model: ComboBoxModel::new(Vec::<SharedString>::new()),
            focus: cx.focus_handle(),
        }
    }

    /// 文本输入实体（调用方用于读写值/聚焦）。
    pub fn input(&self) -> &Entity<InputState> {
        &self.input
    }

    /// 当前文本（可编辑字段的真值）。
    pub fn text(&self, cx: &App) -> String {
        self.input.read(cx).value().to_string()
    }

    /// 写入文本（打开对话框回填、列表项选中）。
    pub fn set_text(&self, text: &str, window: &mut Window, cx: &mut App) {
        self.input
            .update(cx, |state, cx| state.set_value(text, window, cx));
    }

    /// 候选项（已有分组名等）。
    pub fn items(&self) -> &[SharedString] {
        self.model.items()
    }

    /// 替换候选项；打开态下高亮/滚动窗口跟随收敛。
    pub fn set_items<I: Into<SharedString>>(&mut self, items: Vec<I>) -> bool {
        self.model.set_items(items)
    }

    pub fn is_open(&self) -> bool {
        self.model.is_open()
    }

    pub fn highlight(&self) -> Option<usize> {
        self.model.highlight()
    }

    pub fn popup_offset(&self) -> usize {
        self.model.popup_offset()
    }

    /// 开合代次（动画 key：每次开/合自增）。
    pub fn epoch(&self) -> u64 {
        self.model.epoch()
    }

    pub fn scroll_popup(&mut self, delta: isize) -> bool {
        self.model.scroll_popup(delta)
    }

    /// 列表项鼠标确认：写回文本并关闭弹层。
    fn select_index(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let text = self.model.items().get(index).cloned();
        let changed = self.model.select(index);
        if let Some(text) = text {
            self.input
                .update(cx, |state, cx| state.set_value(text, window, cx));
        }
        changed
    }

    /// 键盘 Enter 确认高亮项（写回文本）。
    fn accept_highlight(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(index) = self.model.highlight() else {
            return self.model.set_open(false);
        };
        self.select_index(index, window, cx)
    }

    /// 键盘：Down 展开；展开后 Up/Down/Home/End 移动高亮、Enter 确认、
    /// Escape 关闭（QComboBox 可编辑态语义）。
    fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let changed = if !self.model.is_open() {
            matches!(key, "down") && self.model.set_open(true)
        } else {
            match key {
                "up" | "down" | "home" | "end" => {
                    self.model.handle_key(key);
                    true
                }
                "enter" => self.accept_highlight(window, cx),
                "escape" => self.model.set_open(false),
                _ => false,
            }
        };
        if changed {
            cx.notify();
        }
    }
}

/// 可编辑组合框：DLineEdit 形态字段 + 右侧箭头 + 候选项弹层。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct EditableComboBox {
    id: ElementId,
    state: Entity<EditableComboBoxState>,
    width: f64,
}

impl EditableComboBox {
    pub fn new(id: impl Into<ElementId>, state: &Entity<EditableComboBoxState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            width: COMBO_DEFAULT_WIDTH,
        }
    }

    /// 字段宽度（默认 200；弹层与字段同宽）。
    pub fn width(mut self, width: f64) -> Self {
        self.width = width.max(COMBO_ARROW_WIDTH + COMBO_TEXT_LEFT + COMBO_TEXT_RIGHT);
        self
    }
}

impl RenderOnce for EditableComboBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (input, items, open, highlight, popup_offset, focus, epoch) = {
            let s = self.state.read(cx);
            (
                s.input.clone(),
                s.items().to_vec(),
                s.is_open(),
                s.highlight(),
                s.popup_offset(),
                s.focus.clone(),
                s.epoch(),
            )
        };
        let p = cx.dtk_palette().clone();
        let (h, _, _) = button_geometry(cx);
        let id = self.id.clone();
        let text_color = p.window_text().to_hsla();
        let input_focus = Focusable::focus_handle(input.read(cx), cx);

        let state_toggle = self.state.clone();
        let toggle_focus = input_focus.clone();
        let field_anim_ms = if open { COMBO_FIELD_OPEN_MS } else { COMBO_FIELD_CLOSE_MS };
        let arrow = div()
            .id(child_id(&id, "arrow"))
            .w(px(COMBO_ARROW_WIDTH as f32))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |_event, window, cx| {
                cx.stop_propagation();
                window.focus(&toggle_focus, cx);
                state_toggle.update(cx, |s, cx| {
                    if s.model.toggle_open() {
                        cx.notify();
                    }
                });
            })
            // 箭头旋转：CC_ComboBox 0↔180（开 300ms / 收 180ms，线性——
            // QNumberStyleAnimation currentValue 覆写；可编辑态无底边线）。
            .with_animation(
                child_id(&id, SharedString::from(format!("arrow-{epoch}"))),
                Animation::new(ms(effective_ms(field_anim_ms, cx))),
                move |el, t| {
                    let angle = combo_arrow_angle(open, t);
                    el.child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                let cx_ =
                                    f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.0;
                                let cy_ =
                                    f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.0;
                                let (sin, cos) = (angle as f32).to_radians().sin_cos();
                                let rot =
                                    |dx: f32, dy: f32| (cx_ + dx * cos - dy * sin, cy_ + dx * sin + dy * cos);
                                let (x0, y0) = rot(-5.0, -2.5);
                                let (x1, y1) = rot(0.0, 2.5);
                                let (x2, y2) = rot(5.0, -2.5);
                                let mut path = PathBuilder::stroke(px(1.5));
                                path.move_to(point(px(x0), px(y0)));
                                path.line_to(point(px(x1), px(y1)));
                                path.line_to(point(px(x2), px(y2)));
                                if let Ok(path) = path.build() {
                                    window.paint_path(path, text_color);
                                }
                            },
                        )
                        .size_full(),
                    )
                },
            );

        let field = crate::inputs::line_edit_with_suffix(&input, arrow.into_any_element(), window, cx)
            .w(px(self.width as f32));

        let popup = open.then(|| {
            let state_row = self.state.clone();
            let row_focus = input_focus.clone();
            let rows = items
                .iter()
                .skip(popup_offset)
                .take(COMBO_MAX_VISIBLE_ITEMS)
                .enumerate()
                .map(|(i, text)| {
                    let index = popup_offset + i;
                    let is_hl = highlight == Some(index);
                    let state = state_row.clone();
                    let row_id = child_id(&id, SharedString::from(format!("item-{i}")));
                    let bg = p.item_background().to_hsla();
                    let hover_bg = p.obvious_background().to_hsla();
                    let row_focus = row_focus.clone();
                    div()
                        .id(row_id)
                        .a11y_role(a11y::Role::ListBoxOption)
                        .a11y_id(a11y::id("editable_combobox_option", &format!("{}-{i}", id)))
                        .a11y_label(text.clone())
                        .aria_position_in_set(index + 1)
                        .aria_size_of_set(items.len())
                        .h(px(COMBO_ITEM_HEIGHT as f32))
                        .px(px(COMBO_TEXT_LEFT as f32))
                        .flex()
                        .items_center()
                        .rounded(px(6.))
                        .text_ellipsis()
                        .cursor_pointer()
                        .when(is_hl, |d| d.bg(bg))
                        .hover(move |s| s.bg(hover_bg))
                        .child(text.clone())
                        .on_mouse_down(MouseButton::Left, move |_event, window, cx| {
                            cx.stop_propagation();
                            window.focus(&row_focus, cx);
                            state.update(cx, |s, cx| {
                                if s.select_index(index, window, cx) {
                                    cx.notify();
                                }
                            });
                        })
                });

            let state_scroll = self.state.clone();
            let popup_h = combo_popup_height(items.len());
            // 列表淡入 + 内容贴生长边（同基础版；模块文档「弹出动效」）。
            let fade = div()
                .absolute()
                .left_0()
                .bottom_0()
                .w_full()
                .p(px(COMBO_POPUP_PADDING as f32))
                .flex()
                .flex_col()
                .with_animation(
                    child_id(&id, SharedString::from(format!("fade-{epoch}"))),
                    Animation::new(ms(effective_ms(COMBO_POPUP_REVEAL_MS, cx)))
                        .with_easing(ease_out_cubic),
                    move |el, t| el.opacity(t),
                )
                .children(rows);

            // 揭示容器：高度 0→popup_h（OutCubic 300ms），阴影/底色/边框随
            // 容器生长。
            div()
                .id(child_id(&id, "popup"))
                .a11y_role(a11y::Role::ListBox)
                .absolute()
                .left_0()
                .top(px(f32::from(h) + COMBO_POPUP_GAP as f32))
                .w(px(self.width as f32))
                .rounded(px(COMBO_POPUP_RADIUS as f32))
                .bg(p.window().to_hsla())
                .border_1()
                .border_color(p.frame_border().to_hsla())
                .shadow(vec![combo_popup_shadow()])
                .overflow_hidden()
                .when(items.len() > COMBO_MAX_VISIBLE_ITEMS, |d| {
                    d.on_scroll(move |event, _, cx| {
                        let dy = match event.delta {
                            gpui_kit::ScrollDelta::Pixels(point) => {
                                f64::from(point.y) / COMBO_ITEM_HEIGHT
                            }
                            gpui_kit::ScrollDelta::Lines(lines) => f64::from(lines.y),
                        };
                        if dy == 0.0 {
                            return;
                        }
                        state_scroll.update(cx, |s, cx| {
                            if s.model.scroll_popup(-dy.round() as isize) {
                                cx.notify();
                            }
                        });
                        cx.stop_propagation();
                    })
                })
                .child(fade)
                .with_animation(
                    child_id(&id, SharedString::from(format!("reveal-{epoch}"))),
                    Animation::new(ms(effective_ms(COMBO_POPUP_REVEAL_MS, cx)))
                        .with_easing(ease_out_cubic),
                    move |el, t| el.h(px(combo_reveal_height(popup_h, t) as f32)),
                )
        });

        div()
            .id(child_id(&self.id, "root"))
            .relative()
            .w(px(self.width as f32))
            .track_focus(&focus)
            // 键盘事件从聚焦的 Input 冒泡到根容器：Down 展开、Enter 确认，
            // 与 QComboBox 可编辑态一致（Input 不拦截这些导航键）。
            .on_key_down(window.listener_for(&self.state, EditableComboBoxState::on_key_down))
            .child(field)
            .children(popup.map(deferred))
    }
}

/// 弹层阴影（近似 DComboBox 弹出容器的窗口阴影）。
pub fn combo_popup_shadow() -> gpui_kit::BoxShadow {
    gpui_kit::BoxShadow {
        color: DtkColor::rgba(0.0, 0.0, 0.0, 0.18).to_hsla(),
        offset: point(px(0.), px(4.)),
        blur_radius: px(12.),
        spread_radius: px(0.),
        inset: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(items: &[&str]) -> ComboBoxModel {
        ComboBoxModel::new(items.to_vec())
    }

    #[test]
    fn combobox_popup_scroll_keeps_highlight_visible() {
        let names: Vec<String> = (1..=25).map(|i| format!("项{i}")).collect();
        let mut m = ComboBoxModel::new(names);
        // 默认选中第 0 项，打开时可见窗口从 0 开始。
        assert!(m.set_open(true));
        assert_eq!(m.popup_offset(), 0);
        // 滚轮向下滚动 15 项：最大值 = 25 - 10。
        assert!(m.scroll_popup(15));
        assert_eq!(m.popup_offset(), 15);
        // 越界钳制。
        assert!(!m.scroll_popup(100));
        assert_eq!(m.popup_offset(), 15);
        // 键盘高亮移到可见窗口外时窗口自动跟随。
        assert!(m.move_highlight_to(5));
        assert_eq!(m.popup_offset(), 5);
        assert!(m.move_highlight_to(0));
        assert_eq!(m.popup_offset(), 0);
        // End 到最后一项：窗口把最后一项放在底部。
        let last = m.items().len() - 1;
        assert!(m.move_highlight_to(last));
        assert_eq!(m.popup_offset(), last + 1 - COMBO_MAX_VISIBLE_ITEMS);
        // 关闭后选中项不变，重新打开窗口跟随选中。
        assert!(m.select(12));
        assert_eq!(m.popup_offset(), 15, "关闭时窗口保持不变");
        assert!(m.set_open(true));
        assert!(m.popup_offset() <= 12);
        assert!(m.popup_offset() + COMBO_MAX_VISIBLE_ITEMS > 12);
    }

    #[test]
    fn combobox_popup_has_no_scroll_when_items_fit() {
        let mut m = model(&["一", "二", "三"]);
        assert_eq!(m.max_popup_offset(), 0);
        assert!(!m.scroll_popup(3));
        assert_eq!(m.popup_offset(), 0);
    }

    #[test]
    fn combobox_selection_and_text() {
        let mut s = model(&["一", "二", "三"]);
        assert_eq!(s.items().len(), 3);
        assert_eq!(s.selected_index(), 0);
        assert_eq!(s.selected_text().as_ref(), "一");
        assert!(s.select(2));
        assert_eq!(s.selected_text().as_ref(), "三");
        assert!(!s.select(2), "重复选中不应产生变化");
        assert!(!s.select(3), "越界选中必须拒绝");
        assert_eq!(s.selected_index(), 2);
    }

    #[test]
    fn combobox_open_close_and_highlight() {
        let mut s = model(&["一", "二", "三"]);
        assert!(s.set_open(true));
        assert!(s.is_open());
        assert_eq!(s.highlight(), Some(0));
        assert!(s.move_highlight(1));
        assert_eq!(s.highlight(), Some(1));
        assert!(s.accept_highlight());
        assert_eq!(s.selected_index(), 1);
        assert!(!s.is_open());
        assert_eq!(s.highlight(), None);
    }

    #[test]
    fn combobox_empty_cannot_open() {
        let mut s = model(&[]);
        assert!(!s.set_open(true));
        assert!(!s.is_open());
        assert!(!s.move_highlight(1));
        assert!(!s.accept_highlight());
        assert_eq!(s.selected_text().as_ref(), "");
    }

    #[test]
    fn combobox_keyboard_closed_changes_selection() {
        let mut s = model(&["一", "二", "三"]);
        assert!(s.handle_key("down"));
        assert_eq!(s.selected_index(), 1);
        assert!(s.handle_key("end"));
        assert_eq!(s.selected_index(), 2);
        // 关闭态下移循环回第 0 项。
        assert!(s.handle_key("down"));
        assert_eq!(s.selected_index(), 0);
        assert!(s.handle_key("up"));
        assert_eq!(s.selected_index(), 2);
        assert!(s.handle_key("home"));
        assert_eq!(s.selected_index(), 0);
    }

    #[test]
    fn combobox_keyboard_open_confirm_and_escape() {
        let mut s = model(&["一", "二", "三"]);
        assert!(s.handle_key("space"));
        assert!(s.is_open());
        assert_eq!(s.highlight(), Some(0));
        assert!(s.handle_key("down"));
        assert_eq!(s.highlight(), Some(1));
        // Escape：关闭且不改变选中。
        assert!(s.handle_key("escape"));
        assert!(!s.is_open());
        assert_eq!(s.selected_index(), 0);
        // Enter 打开后再 Enter 确认高亮项。
        assert!(s.handle_key("enter"));
        assert!(s.handle_key("down"));
        assert!(s.handle_key("enter"));
        assert_eq!(s.selected_index(), 1);
        assert!(!s.is_open());
    }

    #[test]
    fn combobox_empty_keyboard_is_noop() {
        let mut s = model(&[]);
        for key in ["up", "down", "home", "end", "enter", "space", "escape", "f4", "tab"] {
            assert!(!s.handle_key(key), "空列表键 {key} 不应产生变化");
        }
        assert!(!s.is_open());
        assert_eq!(s.selected_index(), 0);
    }

    #[test]
    fn combobox_single_item_open_confirm_and_toggle() {
        let mut s = model(&["唯一"]);
        assert!(s.handle_key("enter"));
        assert!(s.is_open());
        assert_eq!(s.highlight(), Some(0));
        // 单项：上下移动回到原位，不算变化。
        assert!(!s.handle_key("up"));
        assert!(!s.handle_key("down"));
        // 打开态 Enter 确认（同项）也应关闭并报告变化。
        assert!(s.handle_key("enter"));
        assert!(!s.is_open());
        assert_eq!(s.selected_index(), 0);
        // F4 开合；关闭态 Escape 是 no-op。
        assert!(s.handle_key("f4"));
        assert!(s.is_open());
        assert!(s.handle_key("escape"));
        assert!(!s.is_open());
        assert!(!s.handle_key("escape"));
    }

    #[test]
    fn combobox_open_set_items_tracks_highlight() {
        let mut s = model(&["一", "二", "三"]);
        assert!(s.select(2));
        assert!(s.set_open(true));
        assert_eq!(s.highlight(), Some(2));
        // 列表变短：选中钳到末项，打开态高亮跟随。
        assert!(s.set_items(vec!["甲", "乙"]));
        assert_eq!(s.selected_index(), 1);
        assert_eq!(s.highlight(), Some(1));
        assert!(s.is_open());
        // 相同列表不扰动打开态/高亮。
        assert!(!s.set_items(vec!["甲", "乙"]));
        assert!(s.is_open());
        assert_eq!(s.highlight(), Some(1));
    }

    #[test]
    fn combobox_select_same_item_while_open_closes() {
        let mut s = model(&["一", "二"]);
        assert!(s.set_open(true));
        assert!(s.select(0), "打开态确认同项也应关闭并报告变化");
        assert!(!s.is_open());
        assert_eq!(s.highlight(), None);
    }

    #[test]
    fn combobox_set_items_clamps_and_closes_on_empty() {
        let mut s = model(&["一", "二"]);
        s.select(1);
        assert!(s.set_items(vec!["甲"]));
        assert_eq!(s.selected_index(), 0);
        assert!(s.set_items(Vec::<&str>::new()));
        assert!(s.items().is_empty());
        assert_eq!(s.selected_text().as_ref(), "");
        assert!(!s.is_open());
    }

    #[test]
    fn combobox_epoch_bumps_per_open_close_cycle() {
        let mut s = model(&["一", "二", "三"]);
        let base = s.epoch();
        // 关闭态改选中：无开合，代次不变。
        assert!(s.select(1));
        assert_eq!(s.epoch(), base);
        // 打开 +1；关闭再 +1。
        assert!(s.set_open(true));
        assert_eq!(s.epoch(), base + 1);
        assert!(s.set_open(false));
        assert_eq!(s.epoch(), base + 2);
        // 重复设置不变化：代次不动。
        assert!(!s.set_open(false));
        assert_eq!(s.epoch(), base + 2);
        // 打开态确认（同项也关）+1；toggle = 一次开或合各 +1。
        assert!(s.set_open(true));
        assert!(s.select(1), "打开态确认同项也应关闭");
        assert_eq!(s.epoch(), base + 4);
        assert!(s.toggle_open());
        assert_eq!(s.epoch(), base + 5);
        assert!(s.is_open());
        // 打开态清空列表收尾关闭 +1。
        assert!(s.set_items(Vec::<&str>::new()));
        assert_eq!(s.epoch(), base + 6);
    }

    #[test]
    fn combobox_popup_height_matches_visible_rows() {
        // 行数钳制在可见上限；空列表按 1 行（打不开，仅防御）。
        assert_eq!(
            combo_popup_height(3),
            2.0 * COMBO_POPUP_PADDING + 3.0 * COMBO_ITEM_HEIGHT + 2.0
        );
        assert_eq!(
            combo_popup_height(COMBO_MAX_VISIBLE_ITEMS),
            2.0 * COMBO_POPUP_PADDING
                + COMBO_MAX_VISIBLE_ITEMS as f64 * COMBO_ITEM_HEIGHT
                + 2.0
        );
        assert_eq!(combo_popup_height(99), combo_popup_height(COMBO_MAX_VISIBLE_ITEMS));
        assert_eq!(combo_popup_height(0), 2.0 * COMBO_POPUP_PADDING + COMBO_ITEM_HEIGHT + 2.0);
    }

    #[test]
    fn combobox_arrow_angle_and_underline_follow_progress() {
        // 打开：0→180；收起：180→0；端点与钳制。
        assert_eq!(combo_arrow_angle(true, 0.0), 0.0);
        assert_eq!(combo_arrow_angle(true, 1.0), 180.0);
        assert!((combo_arrow_angle(true, 0.5) - 90.0).abs() < 1e-9);
        assert_eq!(combo_arrow_angle(false, 0.0), 180.0);
        assert_eq!(combo_arrow_angle(false, 1.0), 0.0);
        assert_eq!(combo_arrow_angle(true, 2.0), 180.0, "越界 t 钳到端点");
        assert_eq!(combo_arrow_angle(false, -1.0), 180.0);
        // 底边线：从中心向两侧展开，progress=1 覆盖全宽（左缘 0）。
        let (w0, l0) = combo_underline_span(200.0, 0.0);
        assert_eq!((w0, l0), (0.0, 100.0));
        let (wh, lh) = combo_underline_span(200.0, 0.5);
        assert_eq!((wh, lh), (100.0, 50.0));
        let (w1, l1) = combo_underline_span(200.0, 1.0);
        assert_eq!((w1, l1), (200.0, 0.0));
        // 越界 progress 钳制（稳态覆盖完整外框）。
        let (w2, l2) = combo_underline_span(200.0, 3.0);
        assert_eq!((w2, l2), (200.0, 0.0));
    }

    #[test]
    fn combobox_reveal_height_outcubic_monotonic() {
        let full = 372.0; // 10 行 + 2×内边距 + 2px 边框
        assert_eq!(combo_reveal_height(full, 0.0), 0.0);
        assert_eq!(combo_reveal_height(full, 1.0), full);
        assert_eq!(combo_reveal_height(full, 2.0), full, "越界 t 钳到终态");
        // ease_out_cubic 单调不减，且前半程过半（快出）。
        let mut prev = 0.0;
        for i in 0..=100 {
            let h = combo_reveal_height(full, i as f32 / 100.0);
            assert!(h >= prev, "揭示高度必须单调不减");
            prev = h;
        }
        assert!(combo_reveal_height(full, 0.5) > full * 0.5);
    }
}
