//! 桌面场景 demo（`gallery --desktop` / `--widget <name>`）。
//!
//! 桌面宿主窗口声明任意可编辑槽位（`DockSurface`/`SlotSpec`）：把小组件窗口拖到
//! 区域上吸附；长按已吸附组件 3 秒进入编辑态，在编辑态拖动空白处新建区域、拖动
//! 区域移动、拖 8 向手柄缩放、点 × 删除；点「保存并锁定」退出编辑态并落盘布局，
//! 之后布局固定，避免误操作。小组件窗口是独立进程（`--widget clock|todo|weather`），
//! 可通过 `--snap-distance <px>` 自定义自身磁吸阈值。

use std::path::PathBuf;

use crate::capture::WIN_TITLE;
use crate::prelude::*;
use dock::{DockController, DockEdges, ScreenRect, SlotSpec};
use gpui_kit::{
    div, px, AnyElement, Context, Entity, IntoElement, ParentElement, SharedString, Styled,
    Window,
};

fn layout_path() -> PathBuf {
    if let Ok(p) = std::env::var("DTK_DESKTOP_LAYOUT") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    let base = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .map(|h| PathBuf::from(h).join(".config"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("dtk-gpui").join("desktop-slots.json")
}

fn default_slots(scale: f64) -> Vec<SlotSpec> {
    let s = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let mk = |id: &str, x: f32, y: f32, w: f32, h: f32| {
        SlotSpec::new(
            id,
            ScreenRect::new(
                (x as f64 * s).round() as i32,
                (y as f64 * s).round() as i32,
                (w as f64 * s).round() as i32,
                (h as f64 * s).round() as i32,
            ),
        )
        .accept_kinds(["widget"])
    };
    vec![
        mk("clock", 60.0, 200.0, 300.0, 200.0),
        mk("todo", 420.0, 200.0, 340.0, 260.0),
        mk("notes", 60.0, 450.0, 300.0, 220.0),
    ]
}

fn load_slots(scale: f64) -> Vec<SlotSpec> {
    let path = layout_path();
    if let Ok(text) = std::fs::read_to_string(&path) {
        if let Ok(slots) = serde_json::from_str::<Vec<SlotSpec>>(&text) {
            if !slots.is_empty() {
                return slots;
            }
        }
    }
    default_slots(scale)
}

/// 桌面宿主：声明可编辑槽位，承载吸附的小组件窗口。
pub(crate) struct DesktopHost {
    dock: Entity<DockController>,
    status: SharedString,
}

impl DesktopHost {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let dock = cx.new(|cx| DockController::new(window, cx));
        cx.observe(&dock, |_, _, cx| cx.notify()).detach();
        let scale = dock.read(cx).scale();
        let slots = load_slots(scale);
        let count = slots.len();
        let weak = cx.entity().downgrade();
        dock.update(cx, |d, cx| {
            d.set_kind("desktop", cx);
            // 桌面只接受槽位吸附，不参与窗口外扩拼接。
            d.set_accept(DockEdges::NONE, vec!["widget".into()], cx);
            // 桌面可自定义吸附阈值（源窗口未配置时生效）。
            d.set_snap_distance(40.0, cx);
            d.set_slot_edit_enabled(true, cx);
            d.set_slots(slots, cx);
            d.set_slot_save_handler(move |slots, cx| {
                let path = layout_path();
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let json = serde_json::to_string_pretty(slots).unwrap_or_default();
                let ok = std::fs::write(&path, json).is_ok();
                let _ = weak.update(cx, |host, cx| {
                    host.status = if ok {
                        format!("已保存并锁定：{} 个区域 → {}", slots.len(), path.display()).into()
                    } else {
                        format!("保存失败：无法写入 {}", path.display()).into()
                    };
                    cx.notify();
                });
            });
        });
        Self {
            dock,
            status: format!(
                "已加载 {} 个区域 · 拖动空白处新建 · 长按已吸附组件 3 秒进入编辑",
                count
            )
            .into(),
        }
    }
}

impl Render for DesktopHost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let editing = self.dock.read(cx).slot_edit_mode();
        let count = self.dock.read(cx).meta().slots.len();
        let snap_distance = self.dock.read(cx).meta().snap_distance.unwrap_or(60.0);
        let status = self.status.clone();
        let dock_edit = self.dock.clone();
        let mut header = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .w_full()
            .child(
                div()
                    .text_size(px(22.))
                    .text_color(p.text_title().to_hsla())
                    .child("DTK 桌面 · 磁吸区域"),
            );
        if !editing {
            header = header.child(
                PushButton::suggest("desktop-edit-layout", "编辑桌面布局").on_click(
                    move |_, _, cx| {
                        dock_edit.update(cx, |d, cx| d.set_slot_edit_mode(true, cx));
                    },
                ),
            );
        }
        let content = div()
            .id("desktop-content")
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(20.))
            .bg(p.window().to_hsla())
            .child(header)
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(p.text_tips().to_hsla())
                    .child(
                        "将小组件窗口（gallery --widget clock）拖到桌面区域上吸附；长按已吸附组件 3 秒进入编辑；\
                         编辑时拖动空白处新建区域、拖动区域移动、拖 8 向手柄缩放、点 × 删除；保存后固定锁定。",
                    ),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(p.text_tips().to_hsla())
                    .child(format!(
                        "当前 {} 个区域 · 吸附阈值 {}px · {}",
                        count,
                        snap_distance.round() as i32,
                        if editing { "编辑中" } else { "已锁定（长按组件 3 秒可编辑）" }
                    )),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(p.text_tips().to_hsla())
                    .child(status),
            );

        dock::DockWindow::new("desktop-host", &self.dock)
            .icon(DtkIcon::from_theme("preferences-system").size(px(20.)))
            .title(format!("{WIN_TITLE} — DTK 桌面"))
            .buttons(default_window_buttons(true))
            .on_min(|window, _| window.minimize_window())
            .on_max(|window, _| window.zoom_window())
            .on_close(|window, _| window.remove_window())
            .on_double_click(|window, _| window.zoom_window())
            .content(content)
            .into_any_element()
    }
}

/// 小组件应用窗口（独立进程）：可拖到桌面槽位吸附，自带磁吸阈值配置。
pub(crate) struct WidgetApp {
    dock: Entity<DockController>,
    name: String,
}

impl WidgetApp {
    pub(crate) fn new(
        name: String,
        snap_distance: Option<f64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let dock = cx.new(|cx| DockController::new(window, cx));
        cx.observe(&dock, |_, _, cx| cx.notify()).detach();
        dock.update(cx, |d, cx| {
            d.set_kind("widget", cx);
            d.set_accept(DockEdges::NONE, Vec::new(), cx);
            d.set_min_size(180.0, 100.0, cx);
            if let Some(distance) = snap_distance {
                d.set_snap_distance(distance, cx);
            }
        });
        Self { dock, name }
    }

    fn body(&self, p: &theme::Palette, distance: f64) -> AnyElement {
        let (title, main, sub) = match self.name.as_str() {
            "clock" => (
                "时钟",
                chrono::Local::now().format("%H:%M:%S").to_string(),
                format!("小组件 · 吸附阈值 {}px · 长按 3 秒可编辑", distance.round() as i32),
            ),
            "todo" => (
                "待办",
                "· 拖动到桌面区域吸附\n· 长按 3 秒编辑\n· 保存后锁定布局".to_string(),
                format!("小组件 · 吸附阈值 {}px", distance.round() as i32),
            ),
            _ => (
                "天气",
                "晴 · 22°C\n微风".to_string(),
                format!("小组件 · 吸附阈值 {}px", distance.round() as i32),
            ),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .p(px(12.))
            .bg(p.window().to_hsla())
            .child(
                div()
                    .text_size(px(28.))
                    .text_color(p.text_title().to_hsla())
                    .child(main),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(p.text_tips().to_hsla())
                    .child(format!("{title} · {sub}")),
            )
            .into_any_element()
    }
}

impl Render for WidgetApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let distance = self
            .dock
            .read(cx)
            .meta()
            .snap_distance
            .unwrap_or_else(|| self.dock.read(cx).config_snap_distance(cx));
        let body = self.body(&p, distance);
        dock::DockWindow::new("widget-app", &self.dock)
            .icon(DtkIcon::from_theme("preferences-system").size(px(18.)))
            .title(format!("小组件 · {}", self.name))
            .buttons(default_window_buttons(true))
            .on_min(|window, _| window.minimize_window())
            .on_max(|window, _| window.zoom_window())
            .on_close(|window, _| window.remove_window())
            .on_double_click(|window, _| window.zoom_window())
            .content(body)
            .into_any_element()
    }
}
