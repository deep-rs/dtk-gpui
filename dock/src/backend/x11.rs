//! Linux X11 后端：基于独立 x11rb 连接实现窗口 token / 屏幕几何 / 嵌入 / 摘出 /
//! 焦点 / 指针查询与点击焦点监听。
//!
//! 不依赖 gpui-fast 的私有类型：窗口只通过 `raw_window_handle::HasWindowHandle`
//! 取 XID；所有跨进程窗口操作直接用 X11 协议完成。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use x11rb::connection::Connection as _;
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{
    self, Atom, ClientMessageEvent, ClipOrdering, ConfigureWindowAux, ConnectionExt as _,
    CreateWindowAux, EventMask, InputFocus, Rectangle, StackMode, Window as XWindow,
    WindowClass,
};
use x11rb::rust_connection::RustConnection;

use gpui_kit::Window;

use super::{BackendResult, DockBackend, PointerSample, WindowToken};
use crate::protocol::ScreenRect;

/// 格式化 XID 为窗口 token（`0x` 小写十六进制）。
pub fn format_xid(id: u32) -> String {
    format!("{id:#x}")
}

/// 解析窗口 token（接受带/不带 `0x` 的十六进制 XID）。
pub fn parse_xid(token: &str) -> Option<u32> {
    let t = token.trim();
    let t = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")).unwrap_or(t);
    u32::from_str_radix(t, 16).ok().filter(|id| *id != 0)
}

fn hex_to_u32(token: &str) -> Option<u32> {
    parse_xid(token)
}

pub struct X11Backend {
    conn: Mutex<RustConnection>,
    root: XWindow,
    net_active_window: Atom,
    net_moveresize_window: Atom,
    highlight_frame: Mutex<Option<XWindow>>,
}

impl X11Backend {
    /// 连接本机 X 显示；无 DISPLAY 或连接失败返回 None。
    pub fn new() -> Option<Self> {
        let (conn, screen_num) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen_num)?.root;
        let intern = |name: &[u8]| -> Atom {
            conn.intern_atom(false, name)
                .ok()
                .and_then(|c| c.reply().ok())
                .map(|r| r.atom)
                .unwrap_or(0)
        };
        let net_active_window = intern(b"_NET_ACTIVE_WINDOW");
        let net_moveresize_window = intern(b"_NET_MOVERESIZE_WINDOW");
        Some(Self {
            conn: Mutex::new(conn),
            root,
            net_active_window,
            net_moveresize_window,
            highlight_frame: Mutex::new(None),
        })
    }

    fn lock_conn(&self) -> BackendResult<std::sync::MutexGuard<'_, RustConnection>> {
        self.conn
            .lock()
            .map_err(|_| "x11 connection lock poisoned".to_string())
    }
}

impl DockBackend for X11Backend {
    fn name(&self) -> &'static str {
        "x11"
    }

    fn available(&self) -> bool {
        true
    }

    fn window_token(&self, window: &Window) -> Option<WindowToken> {
        let handle = HasWindowHandle::window_handle(window).ok()?.as_raw();
        let id = match handle {
            RawWindowHandle::Xlib(h) => h.window as u32,
            RawWindowHandle::Xcb(h) => h.window.get(),
            _ => return None,
        };
        (id != 0).then(|| format_xid(id))
    }

    fn scale_factor(&self, window: &Window) -> f64 {
        let s = window.scale_factor();
        if s.is_finite() && s > 0.0 {
            f64::from(s)
        } else {
            1.0
        }
    }

    fn screen_rect(&self, token: &WindowToken) -> Option<ScreenRect> {
        let id = hex_to_u32(token)?;
        let conn = self.conn.lock().ok()?;
        let geom = conn.get_geometry(id).ok()?.reply().ok()?;
        // 子窗口（含被 WM frame 包裹/被 reparent 嵌入）的绝对位置用
        // translate_coordinates 到 root，不信任 get_geometry 的相对 x/y。
        let translated = conn
            .translate_coordinates(id, self.root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        Some(ScreenRect::new(
            i32::from(translated.dst_x),
            i32::from(translated.dst_y),
            i32::from(geom.width),
            i32::from(geom.height),
        ))
    }

    fn prepare_embed(&self, guest: &WindowToken) -> BackendResult<()> {
        // 不做 unmap/withdraw：实测先 unmap 会触发窗管异步 withdraw 清理，与随后
        // 的 reparent 竞态（窗管把 guest 挪回 root 并 unmap）。直接在 mapped 状态
        // reparent 进 host，窗管会从 client list 摘除它；摘出时 reparent 回 root
        // + map 窗管会重新纳管（见 detach）。
        let _ = guest;
        Ok(())
    }

    fn embed(
        &self,
        guest: &WindowToken,
        host: &WindowToken,
        rect: ScreenRect,
    ) -> BackendResult<()> {
        let guest_id = hex_to_u32(guest).ok_or_else(|| format!("bad guest token: {guest}"))?;
        let host_id = hex_to_u32(host).ok_or_else(|| format!("bad host token: {host}"))?;
        let conn = self.lock_conn()?;
        dock_trace!("x11 embed guest={guest_id:#x} host={host_id:#x} rect={rect:?}");
        // 把客人窗口加入宿主连接的 save-set：宿主进程异常退出/连接断开时，X 服务器
        // 会把客人窗口 reparent 回 root 并重新映射，而不是随父窗口一起销毁。
        let _ = conn.change_save_set(xproto::SetMode::INSERT, guest_id);
        let x = rect.x.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        let y = rect.y.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        conn.reparent_window(guest_id, host_id, x, y)
            .map_err(|e| format!("reparent: {e}"))?
            .check()
            .map_err(|e| format!("reparent failed: {e:?}"))?;
        conn.configure_window(
            guest_id,
            &ConfigureWindowAux::new()
                .x(rect.x)
                .y(rect.y)
                .width(rect.width.max(1) as u32)
                .height(rect.height.max(1) as u32)
                .border_width(0),
        )
        .map_err(|e| format!("configure: {e}"))?
        .check()
        .map_err(|e| format!("configure failed: {e:?}"))?;
        conn.map_window(guest_id)
            .map_err(|e| format!("map: {e}"))?
            .check()
            .map_err(|e| format!("map failed: {e:?}"))?;
        conn.flush().map_err(|e| e.to_string())?;
        dock_trace!("x11 embed done");
        Ok(())
    }

    fn set_window_bounds(
        &self,
        token: &WindowToken,
        screen_rect: ScreenRect,
    ) -> BackendResult<()> {
        let id = hex_to_u32(token).ok_or_else(|| format!("bad window token: {token}"))?;
        let conn = self.lock_conn()?;
        dock_trace!("x11 set_window_bounds {id:#x} rect={screen_rect:?}");
        if self.net_moveresize_window != 0 {
            let flags = 1u32 | (1 << 8) | (1 << 9) | (1 << 10) | (1 << 11);
            let message = ClientMessageEvent::new(
                32,
                id,
                self.net_moveresize_window,
                [
                    flags,
                    screen_rect.x.max(0) as u32,
                    screen_rect.y.max(0) as u32,
                    screen_rect.width.max(1) as u32,
                    screen_rect.height.max(1) as u32,
                ],
            );
            conn.send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                message,
            )
            .map_err(|e| format!("moveresize event: {e}"))?;
        }
        conn.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn configure(
        &self,
        guest: &WindowToken,
        _host: &WindowToken,
        rect: ScreenRect,
    ) -> BackendResult<()> {
        let guest_id = hex_to_u32(guest).ok_or_else(|| format!("bad guest token: {guest}"))?;
        let conn = self.lock_conn()?;
        conn.configure_window(
            guest_id,
            &ConfigureWindowAux::new()
                .x(rect.x)
                .y(rect.y)
                .width(rect.width.max(1) as u32)
                .height(rect.height.max(1) as u32),
        )
        .map_err(|e| format!("configure: {e}"))?;
        conn.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn hide_guest(&self, guest: &WindowToken) -> BackendResult<()> {
        let id = hex_to_u32(guest).ok_or_else(|| format!("bad guest token: {guest}"))?;
        let conn = self.lock_conn()?;
        conn.unmap_window(id).map_err(|e| format!("unmap: {e}"))?;
        conn.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn show_guest(&self, guest: &WindowToken) -> BackendResult<()> {
        let id = hex_to_u32(guest).ok_or_else(|| format!("bad guest token: {guest}"))?;
        let conn = self.lock_conn()?;
        conn.map_window(id).map_err(|e| format!("map: {e}"))?;
        conn.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn detach(&self, guest: &WindowToken, screen_rect: ScreenRect) -> BackendResult<()> {
        let guest_id = hex_to_u32(guest).ok_or_else(|| format!("bad guest token: {guest}"))?;
        let conn = self.lock_conn()?;
        dock_trace!("x11 detach {guest_id:#x} screen={screen_rect:?}");
        let _ = conn.change_save_set(xproto::SetMode::DELETE, guest_id);
        // 清除宿主菜单挖洞留下的 XShape bounding shape，恢复完整窗口形状。
        if let Some(geom) = conn
            .get_geometry(guest_id)
            .ok()
            .and_then(|c| c.reply().ok())
        {
            let full = [Rectangle {
                x: 0,
                y: 0,
                width: geom.width,
                height: geom.height,
            }];
            let _ = conn
                .shape_rectangles(
                    shape::SO::SET,
                    shape::SK::BOUNDING,
                    ClipOrdering::UNSORTED,
                    guest_id,
                    0,
                    0,
                    &full,
                )
                .map(|c| {
                    let _ = c.check();
                });
        }
        let _ = conn.unmap_window(guest_id);
        let x = screen_rect
            .x
            .clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        let y = screen_rect
            .y
            .clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        conn.reparent_window(guest_id, self.root, x, y)
            .map_err(|e| format!("reparent root: {e}"))?;
        conn.configure_window(
            guest_id,
            &ConfigureWindowAux::new()
                .x(screen_rect.x)
                .y(screen_rect.y)
                .width(screen_rect.width.max(1) as u32)
                .height(screen_rect.height.max(1) as u32),
        )
        .map_err(|e| format!("configure: {e}"))?;
        conn.map_window(guest_id).map_err(|e| format!("map: {e}"))?;
        // 请求窗管把（可能复用旧 frame 的）窗口放到目标位置/尺寸：EWMH
        // _NET_MOVERESIZE_WINDOW（NorthWest gravity = 1，flags: x|y|w|h）。
        if self.net_moveresize_window != 0 {
            let flags = 1u32 | (1 << 8) | (1 << 9) | (1 << 10) | (1 << 11);
            let message = ClientMessageEvent::new(
                32,
                guest_id,
                self.net_moveresize_window,
                [
                    flags,
                    screen_rect.x.max(0) as u32,
                    screen_rect.y.max(0) as u32,
                    screen_rect.width.max(1) as u32,
                    screen_rect.height.max(1) as u32,
                ],
            );
            let _ = conn.send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                message,
            );
        }
        if self.net_active_window != 0 {
            let message = ClientMessageEvent::new(
                32,
                guest_id,
                self.net_active_window,
                [1, x11rb::CURRENT_TIME, 0, 0, 0],
            );
            let _ = conn.send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                message,
            );
        }
        conn.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn set_focus(&self, token: &WindowToken) -> BackendResult<()> {
        let id = hex_to_u32(token).ok_or_else(|| format!("bad token: {token}"))?;
        let conn = self.lock_conn()?;
        conn.set_input_focus(InputFocus::PARENT, id, x11rb::CURRENT_TIME)
            .map_err(|e| format!("set_input_focus: {e}"))?;
        conn.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn activate(&self, token: &WindowToken) {
        let Some(id) = hex_to_u32(token) else { return };
        let Ok(conn) = self.lock_conn() else { return };
        if self.net_active_window != 0 {
            let message = ClientMessageEvent::new(
                32,
                id,
                self.net_active_window,
                [1, x11rb::CURRENT_TIME, 0, 0, 0],
            );
            let _ = conn.send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                message,
            );
        }
        let _ = conn.map_window(id);
        let _ = conn.flush();
    }

    fn query_pointer(&self) -> Option<PointerSample> {
        let conn = self.conn.lock().ok()?;
        let reply = conn.query_pointer(self.root).ok()?.reply().ok()?;
        let pressed = reply.mask.contains(xproto::KeyButMask::BUTTON1);
        Some(PointerSample {
            x: i32::from(reply.root_x),
            y: i32::from(reply.root_y),
            button_down: pressed,
        })
    }

    fn watch_pointer_press(
        &self,
        token: &WindowToken,
        callback: Box<dyn Fn() + Send + Sync + 'static>,
    ) -> Option<Box<dyn FnOnce() + Send + Sync>> {
        let id = hex_to_u32(token)?;
        // 每个窗口一条独立连接选择 ButtonPress（X 事件掩码按 client 隔离），
        // 后台轮询事件；点击窗口内时调用回调（通常让该窗口获得 X 输入焦点）。
        let (conn, _screen) = x11rb::connect(None).ok()?;
        conn.change_window_attributes(
            id,
            &xproto::ChangeWindowAttributesAux::new().event_mask(EventMask::BUTTON_PRESS),
        )
        .ok()?
        .check()
        .ok()?;
        let conn = Arc::new(conn);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop);
        let c2 = Arc::clone(&conn);
        std::thread::Builder::new()
            .name("dtk-dock-focus".into())
            .spawn(move || {
                while !stop_thread.load(Ordering::Relaxed) {
                    match c2.poll_for_event() {
                        // 只响应直接落在本窗口（无子窗口）的按下：核心 ButtonPress
                        // 会从子窗口向上传播，宿主会收到嵌入 guest 的点击；若不过滤
                        // child，会把 guest 刚拿到的焦点抢回宿主。
                        Ok(Some(x11rb::protocol::Event::ButtonPress(ev)))
                            if ev.event == id && ev.child == 0 =>
                        {
                            callback();
                        }
                        Ok(Some(_)) => {}
                        Ok(None) => std::thread::sleep(Duration::from_millis(30)),
                        Err(_) => break,
                    }
                }
            })
            .ok()?;
        Some(Box::new(move || {
            stop.store(true, Ordering::Relaxed);
        }))
    }

    fn set_guest_shape_holes(
        &self,
        guest: &WindowToken,
        holes: &[ScreenRect],
    ) -> BackendResult<()> {
        let guest_id = hex_to_u32(guest).ok_or_else(|| format!("bad guest token: {guest}"))?;
        let conn = self.lock_conn()?;
        let geom = conn
            .get_geometry(guest_id)
            .ok()
            .and_then(|c| c.reply().ok())
            .ok_or_else(|| "geometry failed".to_string())?;
        let w = i32::from(geom.width).max(1);
        let h = i32::from(geom.height).max(1);
        // 把洞裁剪到窗口本地范围；网格分解 窗口 - ∪holes 得到若干完整矩形。
        let holes: Vec<(i32, i32, i32, i32)> = holes
            .iter()
            .filter_map(|hole| {
                let x0 = hole.x.clamp(0, w);
                let y0 = hole.y.clamp(0, h);
                let x1 = hole.x.saturating_add(hole.width).clamp(0, w);
                let y1 = hole.y.saturating_add(hole.height).clamp(0, h);
                (x1 > x0 && y1 > y0).then_some((x0, y0, x1, y1))
            })
            .collect();
        let mut rects: Vec<Rectangle> = Vec::new();
        if holes.is_empty() {
            rects.push(Rectangle {
                x: 0,
                y: 0,
                width: w as u16,
                height: h as u16,
            });
        } else {
            let mut xs = vec![0, w];
            let mut ys = vec![0, h];
            for &(x0, y0, x1, y1) in &holes {
                xs.push(x0);
                xs.push(x1);
                ys.push(y0);
                ys.push(y1);
            }
            xs.sort_unstable();
            xs.dedup();
            ys.sort_unstable();
            ys.dedup();
            for yi in 0..ys.len().saturating_sub(1) {
                for xi in 0..xs.len().saturating_sub(1) {
                    let (x0, x1) = (xs[xi], xs[xi + 1]);
                    let (y0, y1) = (ys[yi], ys[yi + 1]);
                    if x1 <= x0 || y1 <= y0 {
                        continue;
                    }
                    let cx = x0 + (x1 - x0) / 2;
                    let cy = y0 + (y1 - y0) / 2;
                    let inside_hole = holes
                        .iter()
                        .any(|&(hx0, hy0, hx1, hy1)| cx >= hx0 && cx < hx1 && cy >= hy0 && cy < hy1);
                    if !inside_hole {
                        rects.push(Rectangle {
                            x: x0.clamp(0, i32::from(i16::MAX)) as i16,
                            y: y0.clamp(0, i32::from(i16::MAX)) as i16,
                            width: (x1 - x0).min(i32::from(u16::MAX)) as u16,
                            height: (y1 - y0).min(i32::from(u16::MAX)) as u16,
                        });
                    }
                }
            }
        }
        conn.shape_rectangles(
            shape::SO::SET,
            shape::SK::BOUNDING,
            ClipOrdering::UNSORTED,
            guest_id,
            0,
            0,
            &rects,
        )
        .map_err(|e| format!("shape: {e}"))?;
        conn.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn show_highlight_frame(&self, rect: ScreenRect, rgb: (u8, u8, u8)) {
        let Ok(conn) = self.lock_conn() else { return };
        let w = rect.width.max(4) as u16;
        let h = rect.height.max(4) as u16;
        let t = 3u16.min(w / 2).min(h / 2).max(1);
        let pixel = ((rgb.0 as u32) << 16) | ((rgb.1 as u32) << 8) | rgb.2 as u32;
        let rects = [
            Rectangle { x: 0, y: 0, width: w, height: t },
            Rectangle { x: 0, y: (h - t) as i16, width: w, height: t },
            Rectangle { x: 0, y: t as i16, width: t, height: h.saturating_sub(2 * t) },
            Rectangle {
                x: (w - t) as i16,
                y: t as i16,
                width: t,
                height: h.saturating_sub(2 * t),
            },
        ];
        let mut guard = match self.highlight_frame.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let win = if let Some(win) = *guard {
            let _ = conn.configure_window(
                win,
                &ConfigureWindowAux::new()
                    .x(rect.x)
                    .y(rect.y)
                    .width(w as u32)
                    .height(h as u32),
            );
            win
        } else {
            let Ok(win) = conn.generate_id() else { return };
            let aux = CreateWindowAux::new()
                .background_pixel(pixel)
                .override_redirect(1)
                .event_mask(EventMask::NO_EVENT);
            if let Err(e) = conn.create_window(
                0,
                win,
                self.root,
                rect.x as i16,
                rect.y as i16,
                w,
                h,
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &aux,
            ) {
                log::warn!("highlight frame create failed: {e}");
                return;
            }
            dock_trace!("x11 highlight frame create {win:#x} rect={rect:?}");
            *guard = Some(win);
            win
        };
        let _ = conn
            .shape_rectangles(
                shape::SO::SET,
                shape::SK::BOUNDING,
                ClipOrdering::UNSORTED,
                win,
                0,
                0,
                &rects,
            )
            .map(|c| {
                let _ = c.check();
            });
        let _ = conn
            .shape_rectangles(
                shape::SO::SET,
                shape::SK::INPUT,
                ClipOrdering::UNSORTED,
                win,
                0,
                0,
                &[],
            )
            .map(|c| {
                let _ = c.check();
            });
        let _ = conn.map_window(win);
        let _ = conn.configure_window(
            win,
            &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
        );
        let _ = conn.flush();
        dock_trace!("x11 highlight frame mapped {win:#x} rect={rect:?}");
    }

    fn hide_highlight_frame(&self) {
        let Ok(conn) = self.lock_conn() else { return };
        if let Ok(mut guard) = self.highlight_frame.lock() {
            if let Some(win) = guard.take() {
                let _ = conn.destroy_window(win);
                let _ = conn.flush();
            }
        }
    }
}

/// 测试辅助：创建一个 override-redirect X 窗口（不参与窗管，几何精确）。
pub fn create_test_window(
    conn: &RustConnection,
    root: XWindow,
    x: i32,
    y: i32,
    width: u16,
    height: u16,
 ) -> Option<XWindow> {
    let id = conn.generate_id().ok()?;
    let aux = CreateWindowAux::new()
        .override_redirect(1)
        .background_pixel(0);
    conn.create_window(
        0,
        id,
        root,
        x as i16,
        y as i16,
        width,
        height,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &aux,
    )
    .ok()?;
    conn.map_window(id).ok()?;
    conn.flush().ok()?;
    Some(id)
}
