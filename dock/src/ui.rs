//! 窗口壳 UI 组件：`DockWindow`（标准 DTK 壳 + 外扩拼接区域渲染 + 客人区域顶条
//! 三/X + 外侧 30px 预览带 + 菜单迁移 + 长按解吸附）与 `DockHost`。

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{
    deferred, div, px, Animation, AnimationExt as _, AnyElement, App, CursorStyle, ElementId,
    Entity, IntoElement, MouseButton, RenderOnce, SharedString, Window,
};
use theme::color::DtkColor;
use theme::font::DtkThemeFontExt;
use theme::ActiveDtkTheme;

use widgets::a11y::{self as wa11y, A11yExt as _};
use widgets::WindowGlyph;

use crate::controller::{
    DockController, DisplayLayout, GestureKind, GesturePhase, HostGesture, MenuTarget, OpenMenu,
    PreviewState, RemoteRegion, SlotResizeHandle, PREVIEW_OUTER_LOGICAL,
};
use crate::layout::{Axis, PaneRef, RectF, Seam};
use crate::menu::to_titlebar_items;
use crate::protocol::{MenuItem, ScreenRect, SlotSpec, WindowMeta};

type Callback = Rc<dyn Fn(&mut Window, &mut App)>;

// ---------------------------------------------------------------------------
// 纯几何辅助（供单测）
// ---------------------------------------------------------------------------

/// 槽位 guest 的宿主本地设备像素矩形（内缩 gutter）。
pub fn slot_guest_rect(slot: &SlotSpec, scale: f64) -> ScreenRect {
    crate::controller::slot_guest_rect_device(slot, scale)
}

/// 槽位矩形换算到窗口本地逻辑坐标。
pub fn slot_rect_logical(slot: &SlotSpec, scale: f64) -> RectF {
    let s = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    RectF::new(
        slot.rect.x as f32 / s as f32,
        slot.rect.y as f32 / s as f32,
        slot.rect.width as f32 / s as f32,
        slot.rect.height as f32 / s as f32,
    )
}

/// 外扩拼接的缝命中几何（都在宿主可绘制区域：顶条带内）。
///
/// - Horizontal split（竖缝）：命中条/线位于顶部控制条带 `(seam.x±3, 0..tb_h)`；
/// - Vertical split（横缝）：命中条/线位于边界下方顶条带 `(0..total_w, seam.y..+6)`。
pub fn host_seam_geometry(
    seam: &Seam,
    titlebar_h: f32,
    local_rect: &RectF,
    thickness: f32,
    remote_is_first: bool,
) -> (RectF, RectF) {
    let t = thickness.max(1.0);
    match seam.axis {
        Axis::Horizontal => {
            // 竖缝：命中带放在宿主本地区域一侧的内容高度内（不穿过整宽标题栏，
            // 保持合并标题栏视觉统一），宿主 GPUI 可接收事件。
            let x = if remote_is_first {
                seam.x
            } else {
                seam.x - t
            };
            let y = local_rect.y + titlebar_h.max(0.0);
            let h = (local_rect.height - titlebar_h.max(0.0)).max(1.0);
            let line_x = if remote_is_first { seam.x + 0.5 } else { seam.x - 0.5 };
            (
                RectF::new(x, y, t, h),
                RectF::new(line_x, y, 1.0, h),
            )
        }
        Axis::Vertical => {
            // 横缝：B 在下方 → 命中带在宿主内容底边上方；B 在上方 → 命中带在
            // 宿主标题栏顶边下方（都在宿主可绘制侧）。
            let y = if remote_is_first {
                seam.y
            } else {
                seam.y - t
            };
            let x = local_rect.x;
            let w = local_rect.width.max(1.0);
            let line_y = if remote_is_first { seam.y + 0.5 } else { seam.y - 0.5 };
            (
                RectF::new(x, y, w, t),
                RectF::new(x, line_y, w, 1.0),
            )
        }
    }
}

/// 幽灵矩形（窗口本地逻辑坐标）：仅 Detaching 阶段有值。
pub fn ghost_content_rect(
    gesture: &HostGesture,
    host_screen_origin: (i32, i32),
    scale: f64,
) -> Option<RectF> {
    gesture.ghost_window_rect(host_screen_origin, scale)
}

/// 菜单面板相对窗口右缘的 `right` 偏移：面板左缘对齐所在区域菜单按钮左缘。
pub fn region_menu_right_inset(
    window_logical_w: f32,
    region_rect: &RectF,
    trailing_buttons_width: f64,
    menu_width: f64,
) -> f64 {
    let from_region_right = (window_logical_w - region_rect.right()) as f64;
    (from_region_right + trailing_buttons_width - menu_width).max(0.0)
}

/// 宿主/客人区域菜单按钮规格（顺序：宿主 → 按 token 排序的带菜单客人）。
pub fn menu_button_specs(
    host_menu: &[MenuItem],
    remotes: &HashMap<String, RemoteRegion>,
) -> Vec<(MenuTarget, String)> {
    let mut out = Vec::new();
    if !host_menu.is_empty() {
        out.push((MenuTarget::Host, "窗口菜单".to_string()));
    }
    let mut tokens: Vec<String> = remotes.keys().cloned().collect();
    tokens.sort();
    for token in tokens {
        if let Some(region) = remotes.get(&token) {
            if !region.meta.menu.is_empty() {
                let title = if region.meta.title.trim().is_empty() {
                    "面板"
                } else {
                    region.meta.title.trim()
                };
                out.push((MenuTarget::Pane(token), format!("{title} 菜单")));
            }
        }
    }
    out
}

fn overlay_color(color: DtkColor, a: f64) -> DtkColor {
    DtkColor { a, ..color }
}

fn ease_out_cubic_local(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

fn slot_handle_key(handle: SlotResizeHandle) -> &'static str {
    match handle {
        SlotResizeHandle::Left => "l",
        SlotResizeHandle::Right => "r",
        SlotResizeHandle::Top => "t",
        SlotResizeHandle::Bottom => "b",
        SlotResizeHandle::TopLeft => "tl",
        SlotResizeHandle::TopRight => "tr",
        SlotResizeHandle::BottomLeft => "bl",
        SlotResizeHandle::BottomRight => "br",
    }
}

/// 8 向缩放手柄相对区域左上角的位置与光标。
pub fn slot_edit_handles(
    w: f32,
    h: f32,
) -> Vec<(SlotResizeHandle, f32, f32, CursorStyle)> {
    let s = 10.0_f32;
    let half = s / 2.0;
    vec![
        (SlotResizeHandle::Left, -half, h / 2.0 - half, CursorStyle::ResizeLeftRight),
        (SlotResizeHandle::Right, w - half, h / 2.0 - half, CursorStyle::ResizeLeftRight),
        (SlotResizeHandle::Top, w / 2.0 - half, -half, CursorStyle::ResizeUpDown),
        (SlotResizeHandle::Bottom, w / 2.0 - half, h - half, CursorStyle::ResizeUpDown),
        (SlotResizeHandle::TopLeft, -half, -half, CursorStyle::ResizeUpRightDownLeft),
        (SlotResizeHandle::TopRight, w - half, -half, CursorStyle::ResizeUpRightDownLeft),
        (SlotResizeHandle::BottomLeft, -half, h - half, CursorStyle::ResizeUpRightDownLeft),
        (SlotResizeHandle::BottomRight, w - half, h - half, CursorStyle::ResizeUpRightDownLeft),
    ]
}

/// 桌面/壳的槽位声明构建器（`DockSurface`）：产出 `SlotSpec` 列表供
/// `DockController::set_slots` 注册；槽位是宿主窗口内固定区域，不参与外扩拼接。
#[derive(Clone, Debug, Default)]
pub struct DockSurface {
    slots: Vec<SlotSpec>,
}

impl DockSurface {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn slot(mut self, id: impl Into<String>, rect: ScreenRect) -> Self {
        self.slots.push(SlotSpec::new(id, rect));
        self
    }

    pub fn slot_with_kinds(
        mut self,
        id: impl Into<String>,
        rect: ScreenRect,
        kinds: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        self.slots.push(SlotSpec::new(id, rect).accept_kinds(kinds));
        self
    }

    pub fn accept_kinds(
        mut self,
        slot_id: &str,
        kinds: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        if let Some(slot) = self.slots.iter_mut().find(|s| s.id == slot_id) {
            slot.accept_kinds.extend(kinds.into_iter().map(Into::into));
        }
        self
    }

    pub fn slots(&self) -> &[SlotSpec] {
        &self.slots
    }

    pub fn into_slots(self) -> Vec<SlotSpec> {
        self.slots
    }
}

// ---------------------------------------------------------------------------
// DockWindow
// ---------------------------------------------------------------------------

/// 标准 Dock 窗口壳（外扩拼接）：
/// - 正常态：窗口外框 = 区域树总尺寸；A 区域保留完整原标题栏/内容（尺寸与屏幕位置
///   不变，三/X 在 A 区右上）；客人区域顶部 50px 控制条只保留客人自己的三+X，内容
///   子 X 窗口在条下方；拖拽靠近边缘时在窗口外侧临时扩出 30px 预览带；长按缝拖出。
/// - 嵌入态：仅渲染 `content`（+ overlays），不画标题栏/圆角/阴影/边框。
#[derive(gpui_kit::IntoElement)]
pub struct DockWindow {
    id: ElementId,
    controller: Entity<DockController>,
    icon: Option<AnyElement>,
    title: Option<SharedString>,
    sidebar_toggle: bool,
    on_sidebar_toggle: Option<Callback>,
    buttons: Vec<widgets::WindowButton>,
    on_min: Option<Callback>,
    on_max: Option<Callback>,
    on_close: Option<Callback>,
    on_double_click: Option<Callback>,
    menu: Vec<MenuItem>,
    font_weight: Option<gpui_kit::FontWeight>,
    sidebar_strip: Option<f64>,
    overlays: Option<AnyElement>,
    content: Option<AnyElement>,
}

impl DockWindow {
    pub fn new(id: impl Into<ElementId>, controller: &Entity<DockController>) -> Self {
        Self {
            id: id.into(),
            controller: controller.clone(),
            icon: None,
            title: None,
            sidebar_toggle: false,
            on_sidebar_toggle: None,
            buttons: widgets::default_window_buttons(true),
            on_min: None,
            on_max: None,
            on_close: None,
            on_double_click: None,
            menu: Vec::new(),
            font_weight: None,
            sidebar_strip: None,
            overlays: None,
            content: None,
        }
    }

    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn sidebar_toggle(mut self, toggle: bool) -> Self {
        self.sidebar_toggle = toggle;
        self
    }

    pub fn on_sidebar_toggle(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_sidebar_toggle = Some(Rc::new(cb));
        self
    }

    pub fn buttons(mut self, buttons: Vec<widgets::WindowButton>) -> Self {
        self.buttons = buttons;
        self
    }

    pub fn on_min(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_min = Some(Rc::new(cb));
        self
    }

    pub fn on_max(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_max = Some(Rc::new(cb));
        self
    }

    pub fn on_close(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(cb));
        self
    }

    pub fn on_double_click(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_double_click = Some(Rc::new(cb));
        self
    }

    pub fn menu(mut self, items: Vec<MenuItem>) -> Self {
        self.menu = items;
        self
    }

    pub fn font_weight(mut self, weight: gpui_kit::FontWeight) -> Self {
        self.font_weight = Some(weight);
        self
    }

    pub fn sidebar_strip(mut self, width: Option<f64>) -> Self {
        self.sidebar_strip = width;
        self
    }

    pub fn overlays(mut self, overlays: impl IntoElement) -> Self {
        self.overlays = Some(overlays.into_any_element());
        self
    }

    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }
}

#[derive(Clone)]
struct HostSnapshot {
    embedded: bool,
    meta: WindowMeta,
    display: DisplayLayout,
    remotes: HashMap<String, RemoteRegion>,
    slot_panes: HashMap<String, String>,
    preview: Option<PreviewState>,
    gesture: Option<HostGesture>,
    open_menu: Option<OpenMenu>,
    host_origin: (i32, i32),
    scale: f64,
    slot_edit_enabled: bool,
    slot_edit_mode: bool,
    slot_edit_selected: Option<String>,
    slot_edit_draft: Option<RectF>,
    slot_titles: HashMap<String, String>,
    floating_controls_hover: bool,
    floating_controls_epoch: u64,
    split_resize_active: bool,
}

fn read_snapshot(controller: &Entity<DockController>, cx: &mut App) -> HostSnapshot {
    let c = controller.read(cx);
    let mut slot_titles = HashMap::new();
    for slot_id in c.slot_panes().keys() {
        if let Some(meta) = c.slot_guest_meta(cx, slot_id) {
            let title = if meta.title.trim().is_empty() {
                if meta.kind.trim().is_empty() {
                    "已吸附组件".to_string()
                } else {
                    meta.kind.clone()
                }
            } else {
                meta.title.trim().to_string()
            };
            slot_titles.insert(slot_id.clone(), title);
        }
    }
    HostSnapshot {
        embedded: c.is_embedded(),
        meta: c.meta().clone(),
        display: c.display_layout(),
        remotes: c.remotes().clone(),
        slot_panes: c.slot_panes().clone(),
        preview: c.preview().cloned(),
        gesture: c.gesture().cloned(),
        open_menu: c.open_menu_state().cloned(),
        host_origin: c.host_screen_origin(cx),
        scale: c.scale(),
        slot_edit_enabled: c.slot_edit_enabled(),
        slot_edit_mode: c.slot_edit_mode(),
        slot_edit_selected: c.slot_edit_selected().map(str::to_string),
        slot_edit_draft: c.slot_edit_draft(),
        slot_titles,
        floating_controls_hover: c.floating_controls_hover(),
        floating_controls_epoch: c.floating_controls_epoch(),
        split_resize_active: c.split_resize_active(),
    }
}

impl RenderOnce for DockWindow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let mode = cx.dtk_theme().size_mode();
        let tb_h = widgets::titlebar_height_for(mode);
        let id_text = self.id.to_string();

        let DockWindow {
            id,
            controller,
            icon,
            title,
            sidebar_toggle,
            on_sidebar_toggle,
            buttons,
            on_min,
            on_max,
            on_close,
            on_double_click,
            menu,
            font_weight,
            sidebar_strip,
            overlays,
            content,
        } = self;

        let has_overlays = overlays.is_some();
        {
            let title_sync = title.as_ref().map(|t| t.to_string());
            let menu_sync = menu.clone();
            controller.update(cx, |c, cx| {
                if let Some(t) = title_sync {
                    c.set_title(t, cx);
                }
                c.set_menu(menu_sync, cx);
                c.set_overlay_present(has_overlays, cx);
                c.set_titlebar_height(tb_h as f32);
            });
        }

        let snap = read_snapshot(&controller, cx);
        let content_el = content.unwrap_or_else(|| div().into_any_element());
        let overlays_el = overlays;

        // ---- 嵌入态（作为客人被拼接时）：仅内容（+ 应用覆盖层）。
        if snap.embedded {
            let focus_ctrl = controller.clone();
            let mut root = div()
                .id(SharedString::from(format!("{id_text}-dock-embedded-root")))
                .relative()
                .size_full()
                .flex()
                .flex_col()
                .bg(p.window().to_hsla())
                .text_color(p.text().to_hsla())
                .font_family(cx.dtk_font().effective_family())
                .when_some(font_weight, |d, w| d.font_weight(w))
                .capture_any_mouse_down(move |_, _, cx| {
                    focus_ctrl.update(cx, |c, cx| {
                        c.focus_self(cx);
                        c.note_guest_pointer_down(cx);
                    });
                })
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .child(content_el),
                );
            // ---- 嵌入态：右上角浮动控制条（三/X）默认隐藏，鼠标移到右上角
            // 顶点时抽屉式滑出；菜单在本窗口内绘制（不隐藏客人，不遮挡变白）。
            let button_size =
                widgets::window_button_size_for(mode).min(tb_h) as f32;
            // 浮动控制条使用缩小版按钮（更贴合内容右上角抽屉）。
            let float_button = (button_size * 0.68).clamp(26.0, 34.0);
            let float_bar_h = (float_button + 8.0).min(tb_h as f32);
            let has_menu = !snap.meta.menu.is_empty();
            let drawer_w = if has_menu {
                2.0 * float_button as f64
            } else {
                float_button as f64
            };
            let hotspot = 24.0_f64;
            let hovered = snap.floating_controls_hover;
            let epoch = snap.floating_controls_epoch;
            let is_open = snap
                .open_menu
                .as_ref()
                .is_some_and(|m| m.target == MenuTarget::Host);
            let mut inner = div()
                .w(px(drawer_w as f32))
                .h(px(float_bar_h))
                .flex()
                .flex_row()
                .items_center()
                .justify_end()
                .bg(p.window().to_hsla())
                .border_1()
                .border_color(p.frame_border().to_hsla())
                .rounded(px(6.0));
            if has_menu {
                let ctrl_menu = controller.clone();
                let btn = widgets::TitlebarMenuButton::new(
                    SharedString::from(format!("{id_text}-float-menu")),
                    wa11y::label("dtk.a11y.titlebar.menu"),
                )
                .size(float_button as f64)
                .open(is_open)
                .glyph(WindowGlyph::Menu)
                .a11y_id(SharedString::from("dtk.a11y.titlebar.float_dock_menu"))
                .on_click(move |_, cx| {
                    ctrl_menu.update(cx, |c, cx| {
                        let same = c
                            .open_menu_state()
                            .is_some_and(|m| m.target == MenuTarget::Host);
                        if same {
                            c.close_menu(cx);
                        } else {
                            c.open_menu(MenuTarget::Host, cx);
                        }
                    });
                });
                inner = inner.child(btn);
            }
            {
                let ctrl_close = controller.clone();
                let close_cb = on_close.clone();
                let btn = widgets::TitlebarMenuButton::new(
                    SharedString::from(format!("{id_text}-float-close")),
                    wa11y::label("dtk.a11y.titlebar.close"),
                )
                .size(float_button as f64)
                .glyph(WindowGlyph::Close)
                .a11y_id(SharedString::from("dtk.a11y.titlebar.float_dock_close"))
                .on_click(move |window, cx| {
                    if let Some(cb) = close_cb.clone() {
                        cb(window, cx);
                    } else {
                        ctrl_close.update(cx, |c, cx| c.close_self(cx));
                    }
                });
                inner = inner.child(btn);
            }
            // 外层悬停热区：隐藏时只占右上角顶点 hotspot，悬停后立即扩成抽屉宽，
            // 避免动画期间指针移向按钮时丢 hover（按钮无响应）；内层抽屉滑入动画。
            let outer_w = if hovered { drawer_w } else { hotspot };
            let ctrl_hover = controller.clone();
            let inner: AnyElement = if epoch == 0 {
                inner
                    .absolute()
                    .right(px(0.0))
                    .top(px(0.0))
                    .opacity(if hovered { 1.0 } else { 0.0 })
                    .into_any_element()
            } else {
                inner
                    .absolute()
                    .right(px(0.0))
                    .top(px(0.0))
                    .with_animation(
                        SharedString::from(format!("{id_text}-float-controls-{epoch}")),
                        Animation::new(std::time::Duration::from_millis(160))
                            .with_easing(ease_out_cubic_local),
                        move |el, t| {
                            let progress = if hovered { t } else { 1.0 - t };
                            let shift = (1.0 - progress as f64) * drawer_w;
                            el.left(px(shift as f32)).opacity(progress.max(0.01))
                        },
                    )
                    .into_any_element()
            };
            let controls = div()
                .id(SharedString::from(format!("{id_text}-float-controls")))
                .relative()
                .absolute()
                .right(px(0.0))
                .top(px(0.0))
                .w(px(outer_w as f32))
                .h(px(float_bar_h))
                .overflow_hidden()
                .on_hover(move |hovered_state: &bool, _, cx| {
                    ctrl_hover.update(cx, |c, cx| {
                        c.set_floating_controls_hover(*hovered_state, cx)
                    });
                })
                .child(inner);
            root = root.child(controls);

            // 嵌入态本地菜单：在自身窗口内展开（不依赖宿主隐藏/绘制）。
            if let Some(open_menu) = &snap.open_menu {
                if open_menu.target == MenuTarget::Host {
                    let items = snap.meta.menu.clone();
                    if !items.is_empty() {
                        let vp = window.viewport_size();
                        let window_w = f32::from(vp.width) as f64;
                        let menu_width = widgets::menu_width_for_items_for(
                            mode,
                            items
                                .iter()
                                .map(|item| (item.label.as_str(), item.is_submenu())),
                            |text| {
                                widgets::measure_text_width(
                                    window,
                                    text,
                                    &cx.dtk_font().effective_family(),
                                    widgets::MENU_FONT_SIZE,
                                )
                            },
                        );
                        let right_inset = (drawer_w - menu_width).max(0.0).min(window_w.max(0.0));
                        let top = float_bar_h - 1.0;
                        let ctrl_dismiss = controller.clone();
                        let dismiss = div()
                            .id(format!("{id_text}-float-menu-dismiss"))
                            .absolute()
                            .inset_0()
                            .on_click(move |_, _, cx| {
                                ctrl_dismiss.update(cx, |c, cx| c.close_menu(cx));
                            });
                        let is_sub: Vec<bool> =
                            items.iter().map(|i| i.is_submenu()).collect();
                        let ctrl_menu = controller.clone();
                        let ctrl_hover = controller.clone();
                        let ctrl_close = controller.clone();
                        let panel = widgets::TitlebarMenu::new(format!(
                            "{id_text}-float-menu-panel"
                        ))
                        .items(to_titlebar_items(&items))
                        .open_submenu(open_menu.submenu)
                        .submenu_left(true)
                        .anchor_y(px(top))
                        .on_hover_item(move |index, _, cx| {
                            let next = is_sub
                                .get(index)
                                .copied()
                                .unwrap_or(false)
                                .then_some(index);
                            ctrl_hover.update(cx, |c, cx| c.set_open_submenu(next, cx));
                        })
                        .on_close_submenu(move |_, cx| {
                            ctrl_close.update(cx, |c, cx| c.set_open_submenu(None, cx));
                        })
                        .on_item(move |action, _, cx| {
                            ctrl_menu.update(cx, |c, cx| {
                                c.activate_menu_action(&MenuTarget::Host, action, cx)
                            });
                        });
                        root = root
                            .child(dismiss)
                            .child(deferred(
                                div()
                                    .absolute()
                                    .top(px(top))
                                    .right(px(right_inset as f32))
                                    .child(panel),
                            ));
                    }
                }
            }
            if let Some(ov) = overlays_el {
                root = root.child(ov);
            }
            return root.into_any_element();
        }

        // ---- 正常态（宿主合并窗口）。
        let button_size = widgets::window_button_size_for(mode).min(tb_h) as f32;
        let mut window_buttons = buttons;
        window_buttons.retain(|b| *b != widgets::WindowButton::Menu);
        let maximized = widgets::window_is_screen_filled(window, cx);

        let local_rect = snap
            .display
            .pane(&PaneRef::Local)
            .map(|p| p.rect)
            .unwrap_or_else(|| RectF::new(0.0, 0.0, snap.display.size.0, snap.display.size.1));

        let focus_ctrl = controller.clone();
        let mut root = div()
            .id(SharedString::from(format!("{id_text}-dock-root")))
            .relative()
            .size_full()
            .bg(p.window().to_hsla())
            .text_color(p.text().to_hsla())
            .font_family(cx.dtk_font().effective_family())
            .when_some(font_weight, |d, w| d.font_weight(w))
            .capture_any_mouse_down(move |_, _, cx| {
                focus_ctrl.update(cx, |c, cx| {
                    c.focus_self(cx);
                    c.note_guest_pointer_down(cx);
                });
            });

        if snap.slot_edit_mode {
            let ctrl_mv = controller.clone();
            let ctrl_up = controller.clone();
            let ctrl_up_out = controller.clone();
            root = root
                .on_mouse_move(move |event: &gpui_kit::MouseMoveEvent, _window, cx| {
                    let pos = (
                        f64::from(event.position.x) as f32,
                        f64::from(event.position.y) as f32,
                    );
                    ctrl_mv.update(cx, |c, cx| c.update_slot_edit_pointer(pos, cx));
                })
                .on_mouse_up(MouseButton::Left, move |_, _window, cx| {
                    ctrl_up.update(cx, |c, cx| c.finish_slot_edit_pointer(cx));
                })
                .on_mouse_up_out(MouseButton::Left, move |_, _window, cx| {
                    ctrl_up_out.update(cx, |c, cx| c.finish_slot_edit_pointer(cx));
                });
        }

        // ---- A 区域：原尺寸标题栏（三/X 在 A 区右上）+ 内容。
        let mut titlebar = widgets::Titlebar::new(format!("{id_text}-titlebar"))
            .height(tb_h)
            // 标题栏合一看成整窗一条：右侧窗口按钮锚定合并窗最右缘；左侧图标/
            // 侧栏条仍锚定 A 区域左缘（B 在左时 A 左缘 = local_rect.x）。
            .content_insets(local_rect.x as f64, 0.0)
            .sidebar_toggle(sidebar_toggle)
            .buttons(window_buttons.clone())
            .maximized(maximized)
            .separator_visible(true)
            .sidebar_strip(sidebar_strip);
        if let Some(icon) = icon {
            titlebar = titlebar.icon(icon);
        }
        if let Some(title) = title {
            titlebar = titlebar.title(title);
        }
        if let Some(cb) = on_sidebar_toggle {
            titlebar = titlebar.on_sidebar_toggle(move |w, cx| cb(w, cx));
        }
        if let Some(cb) = on_min {
            titlebar = titlebar.on_min(move |w, cx| cb(w, cx));
        }
        if let Some(cb) = on_max {
            titlebar = titlebar.on_max(move |w, cx| cb(w, cx));
        }
        if let Some(cb) = on_close {
            let ctrl_close = controller.clone();
            titlebar = titlebar.on_close(move |w, cx| {
                ctrl_close.update(cx, |c, cx| c.prepare_host_close(cx));
                cb(w, cx);
            });
        } else {
            let ctrl_close = controller.clone();
            titlebar = titlebar.on_close(move |w, cx| {
                ctrl_close.update(cx, |c, cx| {
                    c.prepare_host_close(cx);
                    c.close_self(cx);
                });
                let _ = w;
            });
        }
        if let Some(cb) = on_double_click {
            titlebar = titlebar.on_double_click(move |w, cx| cb(w, cx));
        }
        {
            let ctrl = controller.clone();
            titlebar = titlebar.on_drag_start(move |window, cx| {
                ctrl.update(cx, |c, cx| c.begin_window_drag(window, cx));
            });
        }
        if !menu.is_empty() {
            let is_open = snap
                .open_menu
                .as_ref()
                .is_some_and(|m| m.target == MenuTarget::Host);
            let ctrl = controller.clone();
            let btn = widgets::TitlebarMenuButton::new(
                SharedString::from(format!("{id_text}-host-menu")),
                wa11y::label("dtk.a11y.titlebar.menu"),
            )
            .size(button_size as f64)
            .open(is_open)
            .glyph(WindowGlyph::Menu)
            .a11y_id(SharedString::from("dtk.a11y.titlebar.host_dock_menu"))
            .on_click(move |_, cx| {
                ctrl.update(cx, |c, cx| {
                    let same = c
                        .open_menu_state()
                        .is_some_and(|m| m.target == MenuTarget::Host);
                    if same {
                        c.close_menu(cx);
                    } else {
                        c.open_menu(MenuTarget::Host, cx);
                    }
                });
            });
            titlebar = titlebar.right(button_size as f64, btn);
        }
        // 横向拼接（B 在 A 左/右）：A 标题栏背景横向扩展覆盖整条顶边；A 的
        // 图标/标题/三/X 仍锚定在 A 区域右上；B 内容-only 拼接（无顶部条）。
        let mut remote_panes: Vec<(String, RectF)> = snap
            .display
            .panes
            .iter()
            .filter_map(|p| match &p.pane {
                PaneRef::Remote(token) if snap.remotes.contains_key(token) => {
                    Some((token.clone(), p.rect))
                }
                _ => None,
            })
            .collect();
        remote_panes.sort_by(|a, b| a.0.cmp(&b.0));
        // A 的完整标题栏横向扩展覆盖整条顶边（含 B 区域上方），但图标/标题/
        // 三/X 通过 content_insets 仍锚定在 A 区域；标题栏整条可拖动/双击。
        let a_tb = div()
            .absolute()
            .left(px(0.0))
            .top(px(local_rect.y))
            .w(px(snap.display.size.0))
            .h(px(tb_h as f32))
            .overflow_hidden()
            .child(titlebar);
        root = root.child(a_tb);

        let a_content = div()
            .absolute()
            .left(px(local_rect.x))
            .top(px(local_rect.y + tb_h as f32))
            .w(px(local_rect.width))
            .h(px((local_rect.height - tb_h as f32).max(0.0)))
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(content_el);
        root = root.child(a_content);

        // ---- 客人内容区域（内容-only 拼接：占位即内容矩形，X 子窗口盖在其上；
        // 拖动拼接缝期间客人暂时隐藏，显示宿主占位文字，分栏重绘保持丝滑）。
        let hl = p.highlight();
        for (token, r) in &remote_panes {
            let title = snap
                .remotes
                .get(token)
                .map(|rg| {
                    if rg.meta.title.trim().is_empty() {
                        "窗口".to_string()
                    } else {
                        rg.meta.title.trim().to_string()
                    }
                })
                .unwrap_or_default();
            let mut ph = div()
                .absolute()
                .left(px(r.x))
                .top(px(r.y))
                .w(px(r.width))
                .h(px(r.height))
                .flex()
                .items_center()
                .justify_center()
                .bg(if snap.split_resize_active {
                    overlay_color(p.window(), 1.0).to_hsla()
                } else {
                    p.window().to_hsla()
                });
            if snap.split_resize_active {
                // 拖动分栏时用半透明灰度遮罩代替文字提示（更接近模糊遮罩观感）。
                ph = ph
                    .bg(overlay_color(p.text(), 0.10).to_hsla())
                    .border_1()
                    .border_color(hl.to_hsla());
            }
            let _ = title;
            root = root.child(ph);
        }

        // ---- 槽位（桌面/壳固定区域，不参与外扩）。
        let preview_offset = snap
            .display
            .preview_band
            .as_ref()
            .and_then(|_| snap.preview.as_ref())
            .and_then(|p| p.edge)
            .map(|e| crate::controller::preview_offset(e, PREVIEW_OUTER_LOGICAL))
            .unwrap_or((0.0, 0.0));
        if !snap.slot_edit_mode {
            for slot in &snap.meta.slots {
                let r = slot_rect_logical(slot, snap.scale);
                let r = r.translate(preview_offset.0, preview_offset.1);
                let slot_id = slot.id.clone();
                let active = snap
                    .preview
                    .as_ref()
                    .and_then(|p| p.slot.as_ref())
                    .is_some_and(|s| s == &slot.id)
                    || snap.gesture.as_ref().is_some_and(|g| {
                        matches!(&g.kind, GestureKind::Slot { slot_id: s, .. } if s == &slot.id)
                    });
                let ctrl = controller.clone();
                let ctrl_ctx = controller.clone();
                let sid = slot_id.clone();
                let slot_guest = snap.slot_panes.get(&slot_id).cloned();
                let allow_detach = !snap.slot_edit_enabled;
                let hl = p.highlight();
                let ring = div()
                    .id(SharedString::from(format!("{id_text}-slot-{slot_id}")))
                    .a11y_role(wa11y::Role::Group)
                    .a11y_id(SharedString::from(format!("dtk.a11y.dock.slot_{slot_id}")))
                    .a11y_label(wa11y::label("dtk.a11y.dock.slot"))
                    .absolute()
                    .left(px(r.x))
                    .top(px(r.y))
                    .w(px(r.width))
                    .h(px(r.height))
                    .border_1()
                    .border_color(
                        if active { hl } else { p.frame_border() }.to_hsla(),
                    )
                    .when(active, |d| d.bg(overlay_color(hl, 0.14).to_hsla()))
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        window.prevent_default();
                        ctrl.update(cx, |c, cx| c.begin_slot_gesture(&sid, cx));
                    })
                    .when(allow_detach, |d| {
                        d.on_mouse_down(MouseButton::Right, move |_, window, cx| {
                            window.prevent_default();
                            if let Some(guest) = slot_guest.clone() {
                                ctrl_ctx.update(cx, |c, cx| c.detach_pane(&guest, cx));
                            }
                        })
                    });
                root = root.child(ring);
            }
        }

        // ---- 缝（命中条在顶条带/边界下方顶条带，宿主可绘制）。
        let hl = p.highlight();
        let divider = widgets::fg_overlay(&p, 0.12);
        for seam in &snap.display.seams {
            let active = snap.gesture.as_ref().is_some_and(|g| {
                matches!(&g.kind, GestureKind::Seam { path, .. } if path == &seam.path)
            });
            let line_color = if active { hl } else { divider };
            let direct = controller
                .read(cx)
                .host_layout()
                .direct_remote_side_at_path(&seam.path);
            let remote_is_first = direct.as_ref().map(|(_, first)| *first).unwrap_or(false);
            let (hit, line) = host_seam_geometry(
                seam,
                tb_h as f32,
                &local_rect,
                6.0,
                remote_is_first,
            );
            let seam_cursor = match seam.axis {
                Axis::Horizontal => CursorStyle::ResizeLeftRight,
                Axis::Vertical => CursorStyle::ResizeUpDown,
            };
            let mut sdiv = div()
                .id(SharedString::from(format!("{id_text}-{}", seam.id)))
                .a11y_role(wa11y::Role::Splitter)
                .a11y_id(SharedString::from(format!(
                    "dtk.a11y.dock.seam_{}",
                    seam.path
                        .iter()
                        .map(|b| b.to_string())
                        .collect::<Vec<_>>()
                        .join("_")
                )))
                .a11y_label(wa11y::label("dtk.a11y.dock.seam"))
                .absolute()
                .left(px(hit.x))
                .top(px(hit.y))
                .w(px(hit.width))
                .h(px(hit.height))
                .cursor(seam_cursor)
                .hover(move |s| s.bg(overlay_color(hl, 0.14).to_hsla()));
            sdiv = sdiv.child(
                div()
                    .absolute()
                    .left(px(line.x - hit.x))
                    .top(px(line.y - hit.y))
                    .w(px(line.width))
                    .h(px(line.height))
                    .bg(line_color.to_hsla()),
            );
            let ctrl = controller.clone();
            let seam_left = seam.clone();
            sdiv = sdiv.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.prevent_default();
                ctrl.update(cx, |c, cx| c.begin_seam_gesture(&seam_left, cx));
            });
            if let Some((remote, _)) = direct {
                let ctrl_right = controller.clone();
                sdiv = sdiv.on_mouse_down(MouseButton::Right, move |_, window, cx| {
                    window.prevent_default();
                    ctrl_right.update(cx, |c, cx| c.detach_pane(&remote, cx));
                });
            }
            root = root.child(sdiv);
        }

        // ---- 预览高亮：外侧 30px 预览带 / 槽位预览。
        if let Some(preview) = &snap.preview {
            let band = if let Some(slot_id) = &preview.slot {
                snap.meta
                    .slots
                    .iter()
                    .find(|s| &s.id == slot_id)
                    .map(|slot| slot_rect_logical(slot, snap.scale))
            } else {
                snap.display.preview_band
            };
            if let Some(r) = band {
                root = root.child(
                    div()
                        .absolute()
                        .left(px(r.x))
                        .top(px(r.y))
                        .w(px(r.width))
                        .h(px(r.height))
                        .bg(overlay_color(hl, 0.26).to_hsla())
                        .border_1()
                        .border_color(hl.to_hsla()),
                );
            }
        }

        // ---- 长按提起态高亮。
        if let Some(gesture) = &snap.gesture {
            if gesture.phase == GesturePhase::Armed {
                if let Some(remote) = gesture.kind.remote() {
                    let rect = snap
                        .display
                        .pane(&PaneRef::Remote(remote.clone()))
                        .map(|p| p.rect)
                        .or_else(|| {
                            gesture.kind.slot_id().and_then(|sid| {
                                snap.meta
                                    .slots
                                    .iter()
                                    .find(|s| s.id == sid)
                                    .map(|s| slot_rect_logical(s, snap.scale))
                            })
                        });
                    if let Some(r) = rect {
                        root = root.child(
                            div()
                                .absolute()
                                .left(px(r.x))
                                .top(px(r.y))
                                .w(px(r.width))
                                .h(px(r.height))
                                .bg(overlay_color(hl, 0.10).to_hsla())
                                .border_1()
                                .border_color(hl.to_hsla()),
                        );
                    }
                }
            }
        }

        // ---- 解吸附幽灵矩形（窗口本地逻辑坐标）。
        if let Some(gesture) = &snap.gesture {
            if let Some(r) = ghost_content_rect(gesture, snap.host_origin, snap.scale) {
                root = root.child(
                    div()
                        .absolute()
                        .left(px(r.x))
                        .top(px(r.y))
                        .w(px(r.width))
                        .h(px(r.height))
                        .bg(overlay_color(hl, 0.12).to_hsla())
                        .border_1()
                        .border_color(hl.to_hsla()),
                );
            }
        }

        // ---- 桌面槽位编辑覆盖层（任意区域绘制/移动/缩放/删除/保存锁定）。
        if snap.slot_edit_mode {
            let hl = p.highlight();
            let top = tb_h as f32;
            let h = (snap.display.size.1 - top).max(0.0);
            let ctrl_draw = controller.clone();
            let overlay = div()
                .id(SharedString::from(format!("{id_text}-slot-edit-bg")))
                .absolute()
                .left(px(0.0))
                .top(px(top))
                .w(px(snap.display.size.0))
                .h(px(h))
                .bg(overlay_color(hl, 0.08).to_hsla())
                .on_mouse_down(MouseButton::Left, move |event: &gpui_kit::MouseDownEvent, window, cx| {
                    window.prevent_default();
                    let pos = (
                        f64::from(event.position.x) as f32,
                        f64::from(event.position.y) as f32,
                    );
                    ctrl_draw.update(cx, |c, cx| c.begin_slot_draw(pos, cx));
                });
            // 顶部提示与保存按钮。
            let ctrl_save = controller.clone();
            let hint = div()
                .absolute()
                .left(px(12.0))
                .top(px(top + 8.0))
                .px(px(10.0))
                .py(px(5.0))
                .rounded(px(6.0))
                .bg(p.window().to_hsla())
                .text_size(px(12.0))
                .text_color(p.text_tips().to_hsla())
                .child("编辑桌面：拖动空白处新建区域 · 拖动区域移动 · 拖边角缩放 · 保存后锁定");
            let save = div()
                .absolute()
                .right(px(12.0))
                .top(px(top + 8.0))
                .child(
                    widgets::PushButton::suggest(
                        SharedString::from(format!("{id_text}-slot-edit-save")),
                        "保存并锁定",
                    )
                    .font_size(14.0)
                    .on_click(move |_, _, cx| {
                        ctrl_save.update(cx, |c, cx| c.save_slot_layout(cx));
                    }),
                );
            root = root.child(overlay).child(hint).child(save);

            let mut edit_slots: Vec<&SlotSpec> = snap.meta.slots.iter().collect();
            edit_slots.sort_by_key(|s| {
                snap.slot_edit_selected.as_deref() == Some(s.id.as_str())
            });
            for slot in edit_slots {
                let r = slot_rect_logical(slot, snap.scale);
                let selected = snap.slot_edit_selected.as_deref() == Some(slot.id.as_str());
                let title = snap
                    .slot_titles
                    .get(&slot.id)
                    .cloned()
                    .unwrap_or_else(|| "空区域".to_string());
                let label = format!("{} · {}", slot.id, title);
                let size_label = format!(
                    "{}×{}",
                    r.width.round() as i32,
                    r.height.round() as i32
                );
                let sid_move = slot.id.clone();
                let ctrl_move = controller.clone();
                let card = div()
                    .id(SharedString::from(format!("{id_text}-edit-slot-{}", slot.id)))
                    .absolute()
                    .left(px(r.x))
                    .top(px(r.y))
                    .w(px(r.width))
                    .h(px(r.height))
                    .rounded(px(6.0))
                    .bg(p.window().to_hsla())
                    .border_1()
                    .border_color(if selected { hl } else { p.frame_border() }.to_hsla())
                    .when(selected, |d| d.bg(overlay_color(hl, 0.12).to_hsla()))
                    .cursor(CursorStyle::OpenHand)
                    .on_mouse_down(MouseButton::Left, move |event: &gpui_kit::MouseDownEvent, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        let pos = (
                            f64::from(event.position.x) as f32,
                            f64::from(event.position.y) as f32,
                        );
                        ctrl_move.update(cx, |c, cx| c.begin_slot_move(&sid_move, pos, cx));
                    })
                    .child(
                        div()
                            .absolute()
                            .left(px(8.0))
                            .top(px(6.0))
                            .text_size(px(12.0))
                            .text_color(p.text().to_hsla())
                            .child(label),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(8.0))
                            .bottom(px(6.0))
                            .text_size(px(11.0))
                            .text_color(p.text_tips().to_hsla())
                            .child(size_label),
                    );
                // 删除按钮（仅编辑态显示）。
                let sid_del = slot.id.clone();
                let ctrl_del = controller.clone();
                let del = div()
                    .id(SharedString::from(format!("{id_text}-edit-slot-del-{}", slot.id)))
                    .absolute()
                    .right(px(4.0))
                    .top(px(4.0))
                    .w(px(20.0))
                    .h(px(20.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.0))
                    .text_size(px(14.0))
                    .text_color(p.text().to_hsla())
                    .cursor(CursorStyle::Arrow)
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        ctrl_del.update(cx, |c, cx| c.remove_slot(&sid_del, cx));
                    })
                    .child("×");
                let mut card = card.child(del);
                // 8 向缩放手柄。
                let handles = slot_edit_handles(r.width, r.height);
                for (handle, hx, hy, cursor) in handles {
                    let sid_h = slot.id.clone();
                    let ctrl_h = controller.clone();
                    let hid = format!("{id_text}-edit-slot-{}-h-{}", slot.id, slot_handle_key(handle));
                    card = card.child(
                        div()
                            .id(SharedString::from(hid))
                            .absolute()
                            .left(px(hx))
                            .top(px(hy))
                            .w(px(10.0))
                            .h(px(10.0))
                            .rounded(px(2.0))
                            .bg(hl.to_hsla())
                            .border_1()
                            .border_color(p.window().to_hsla())
                            .cursor(cursor)
                            .on_mouse_down(
                                MouseButton::Left,
                                move |event: &gpui_kit::MouseDownEvent, window, cx| {
                                    window.prevent_default();
                                    cx.stop_propagation();
                                    let pos = (
                                        f64::from(event.position.x) as f32,
                                        f64::from(event.position.y) as f32,
                                    );
                                    ctrl_h.update(cx, |c, cx| {
                                        c.begin_slot_resize(&sid_h, handle, pos, cx)
                                    });
                                },
                            ),
                    );
                }
                root = root.child(card);
            }

            if let Some(draft) = snap.slot_edit_draft {
                root = root.child(
                    div()
                        .absolute()
                        .left(px(draft.x))
                        .top(px(draft.y))
                        .w(px(draft.width))
                        .h(px(draft.height))
                        .rounded(px(4.0))
                        .bg(overlay_color(hl, 0.18).to_hsla())
                        .border_1()
                        .border_color(hl.to_hsla()),
                );
            }
        }

        // ---- 应用覆盖层（About 等）。
        if let Some(ov) = overlays_el {
            root = root.child(ov);
        }

        // ---- 菜单弹层：锚定所在区域右上角按钮。
        let mut menu_panel_devs: Vec<ScreenRect> = Vec::new();
        if let Some(open_menu) = &snap.open_menu {
            let items = match &open_menu.target {
                MenuTarget::Host => menu.clone(),
                MenuTarget::Pane(token) => snap
                    .remotes
                    .get(token)
                    .map(|r| r.meta.menu.clone())
                    .unwrap_or_default(),
            };
            let region_rect = match &open_menu.target {
                // 合一标题栏：菜单按钮在合并窗最右缘，菜单面板按整窗锚定。
                MenuTarget::Host => Some(RectF::new(
                    0.0,
                    0.0,
                    snap.display.size.0,
                    snap.display.size.1,
                )),
                MenuTarget::Pane(token) => snap
                    .display
                    .pane(&PaneRef::Remote(token.clone()))
                    .map(|p| p.rect),
            };
            if !items.is_empty() {
                if let Some(region_rect) = region_rect {
                    let menu_width = widgets::menu_width_for_items_for(
                        mode,
                        items
                            .iter()
                            .map(|item| (item.label.as_str(), item.is_submenu())),
                        |text| {
                            widgets::measure_text_width(
                                window,
                                text,
                                &cx.dtk_font().effective_family(),
                                widgets::MENU_FONT_SIZE,
                            )
                        },
                    );
                    let trailing = match &open_menu.target {
                        MenuTarget::Host => 4.0 * button_size as f64,
                        MenuTarget::Pane(token) => {
                            let has_menu = snap
                                .remotes
                                .get(token)
                                .is_some_and(|r| !r.meta.menu.is_empty());
                            if has_menu {
                                2.0 * button_size as f64
                            } else {
                                button_size as f64
                            }
                        }
                    };
                    let right_inset = region_menu_right_inset(
                        snap.display.size.0,
                        &region_rect,
                        trailing,
                        menu_width,
                    );
                    let top = region_rect.y + tb_h as f32 - 1.0;
                    let sep_count = items.iter().filter(|i| i.separator_before).count();
                    let menu_h = widgets::menu_height_for(items.len(), sep_count);
                    let panel_logical = RectF::new(
                        snap.display.size.0 - right_inset as f32 - menu_width as f32,
                        top,
                        menu_width as f32,
                        menu_h as f32,
                    );
                    let mut panel_rects = vec![panel_logical];
                    // 一级子菜单面板几何（与 TitlebarMenu 渲染一致；submenu_left）：
                    // 宿主菜单覆盖 B 区域时子菜单也需要挖洞，否则会被客人 X 子窗口挡住。
                    if let Some(idx) = open_menu.submenu {
                        if let Some(item) = items.get(idx) {
                            if !item.children.is_empty() {
                                let (_, item_height) =
                                    widgets::menu_metrics_for_font(widgets::MENU_FONT_SIZE);
                                let mut row_top = widgets::MENU_PADDING_Y;
                                let mut item_top = row_top;
                                for (i, it) in items.iter().enumerate() {
                                    if it.separator_before {
                                        row_top += widgets::MENU_SEPARATOR_HEIGHT;
                                    }
                                    item_top = row_top;
                                    row_top += item_height;
                                    if i == idx {
                                        break;
                                    }
                                }
                                let sub_width = widgets::menu_width_for_items_for(
                                    mode,
                                    item.children
                                        .iter()
                                        .map(|c| (c.label.as_str(), !c.children.is_empty())),
                                    |text| {
                                        widgets::measure_text_width(
                                            window,
                                            text,
                                            &cx.dtk_font().effective_family(),
                                            widgets::MENU_FONT_SIZE,
                                        )
                                    },
                                );
                                let sub_height = widgets::menu_height_for_item_height(
                                    item_height,
                                    item.children.len(),
                                    item.children
                                        .iter()
                                        .filter(|c| c.separator_before)
                                        .count(),
                                );
                                let window_h = snap.display.size.1 as f64;
                                let mut sub_top = top as f64 + item_top;
                                if sub_top + sub_height > window_h {
                                    sub_top = (window_h - sub_height).max(0.0);
                                }
                                let sub_x = panel_logical.x as f64
                                    - (sub_width + widgets::MENU_ITEM_MARGIN_X);
                                panel_rects.push(RectF::new(
                                    sub_x as f32,
                                    sub_top as f32,
                                    sub_width as f32,
                                    sub_height as f32,
                                ));
                            }
                        }
                    }
                    menu_panel_devs = panel_rects
                        .into_iter()
                        .map(|r| crate::controller::logical_rect_to_device(r, snap.scale))
                        .collect();
                    let ctrl_dismiss = controller.clone();
                    let dismiss = div()
                        .id(format!("{id_text}-dock-menu-dismiss"))
                        .absolute()
                        .inset_0()
                        .on_click(move |_, _, cx| {
                            ctrl_dismiss.update(cx, |c, cx| c.close_menu(cx));
                        });
                    let is_sub: Vec<bool> =
                        items.iter().map(|i| i.is_submenu()).collect();
                    let target = open_menu.target.clone();
                    let ctrl_menu = controller.clone();
                    let ctrl_hover = controller.clone();
                    let ctrl_close = controller.clone();
                    let panel = widgets::TitlebarMenu::new(format!("{id_text}-dock-menu-panel"))
                        .items(to_titlebar_items(&items))
                        .open_submenu(open_menu.submenu)
                        .submenu_left(true)
                        .anchor_y(px(top))
                        .on_hover_item(move |index, _, cx| {
                            let next = is_sub
                                .get(index)
                                .copied()
                                .unwrap_or(false)
                                .then_some(index);
                            ctrl_hover.update(cx, |c, cx| c.set_open_submenu(next, cx));
                        })
                        .on_close_submenu(move |_, cx| {
                            ctrl_close.update(cx, |c, cx| c.set_open_submenu(None, cx));
                        })
                        .on_item(move |action, _, cx| {
                            ctrl_menu.update(cx, |c, cx| {
                                c.activate_menu_action(&target, action, cx)
                            });
                        });
                    root = root
                        .child(dismiss)
                        .child(deferred(
                            div()
                                .absolute()
                                .top(px(top))
                                .right(px(right_inset as f32))
                                .child(panel),
                        ));
                }
            }
        }
        // 宿主菜单可能覆盖已拼接客人区域：在重叠客人 X 子窗口上挖出菜单矩形洞，
        // 让宿主 GPUI 菜单显示出来，同时客人其余区域保持可见（不变白）。
        controller.update(cx, |c, cx| c.set_menu_panel_rects(menu_panel_devs, cx));

        widgets::WindowFrame::new(id, root)
            .top_level()
            .into_any_element()
    }
}

// ---------------------------------------------------------------------------
// DockHost（自定义壳）
// ---------------------------------------------------------------------------

/// 自定义窗口壳使用的内容区容器：渲染本地区域内容与客人区域占位/顶条三+X/缝/
/// 预览/幽灵（不含 WindowFrame/宿主标题栏）。自定义壳应调用
/// `controller.set_titlebar_height(h)` 告知自身顶栏高度；外扩拼接由 DockController
/// 管理宿主窗口 bounds。
#[derive(gpui_kit::IntoElement)]
pub struct DockHost {
    id: ElementId,
    controller: Entity<DockController>,
    content: Option<AnyElement>,
}

impl DockHost {
    pub fn new(id: impl Into<ElementId>, controller: &Entity<DockController>) -> Self {
        Self {
            id: id.into(),
            controller: controller.clone(),
            content: None,
        }
    }

    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }
}

impl RenderOnce for DockHost {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let DockHost {
            id,
            controller,
            content,
        } = self;
        let id_text = id.to_string();
        let p = cx.dtk_palette().clone();
        let snap = read_snapshot(&controller, cx);
        let tb_h = controller.read(cx).titlebar_height();
        let focus_ctrl = controller.clone();
        let content_el = content.unwrap_or_else(|| div().into_any_element());
        let local_rect = snap
            .display
            .pane(&PaneRef::Local)
            .map(|p| p.rect)
            .unwrap_or_else(|| RectF::new(0.0, 0.0, snap.display.size.0, snap.display.size.1));
        let mut root = div()
            .id(SharedString::from(format!("{id_text}-dockhost")))
            .relative()
            .size_full()
            .bg(p.window().to_hsla())
            .capture_any_mouse_down(move |_, _, cx| {
                focus_ctrl.update(cx, |c, cx| {
                    c.focus_self(cx);
                    c.note_guest_pointer_down(cx);
                });
            })
            .child(
                div()
                    .absolute()
                    .left(px(local_rect.x))
                    .top(px(local_rect.y + tb_h))
                    .w(px(local_rect.width))
                    .h(px((local_rect.height - tb_h).max(0.0)))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(content_el),
            );
        for pane in &snap.display.panes {
            if let PaneRef::Remote(token) = &pane.pane {
                let r = pane.rect;
                root = root.child(
                    div()
                        .absolute()
                        .left(px(r.x))
                        .top(px(r.y))
                        .w(px(r.width))
                        .h(px(r.height))
                        .bg(p.window().to_hsla()),
                );
                let _ = token;
            }
        }
        if let Some(r) = snap.display.preview_band {
            let hl = p.highlight();
            root = root.child(
                div()
                    .absolute()
                    .left(px(r.x))
                    .top(px(r.y))
                    .w(px(r.width))
                    .h(px(r.height))
                    .bg(overlay_color(hl, 0.26).to_hsla())
                    .border_1()
                    .border_color(hl.to_hsla()),
            );
        }
        root
    }
}
