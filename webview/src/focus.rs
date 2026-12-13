//! Linux 键盘焦点接线（X11）——页面可输入（含 IME 中文）的前提。
//!
//! # 上游缺口（gpui-webview 0.13.0 + wry 0.57.4，X11 子窗口承载）
//!
//! wry 给 webview 造的容器 X11 子窗口从不成为 X 输入焦点窗口：点击页面后焦点
//! 仍停在 GPUI 顶层窗口，按键全部由 GPUI 消费，页面（含 IME 预编辑）收不到键
//! 盘输入——中英文都无法输入，中文 IME（fcitx5）实测复现。上游只补了鼠标链
//! 路（`forward_mouse_down` → GPUI 合成事件）与失焦归还（`focus_parent`，目标
//! 是 wry 容器而非 GPUI 顶层），键盘焦点链路整体缺失。
//!
//! # 本层接线（GPUI 侧调度，落点全在 GDK 的 X 连接上，error_trap 兜底）
//!
//! - **进**：按下落在 webview bounds 内 → `XSetInputFocus(WebKit 视图窗口)`。
//!   wire 期经 `gdk::Window::set_events` 为它选 KeyPress|KeyRelease|FocusChange
//!   （X 只把键事件送给已选掩码的焦点窗口；掩码必须走 GDK API，只 XSelectInput
//!   会被 GDK 的客户端缓存挡下——两处实测踩坑详见 `webview_window_xid`）。焦点
//!   落在 GDK 原生窗口上，FocusIn 走完整处理链：widget focus-in-event → WebKit
//!   激活 caret + IM 上下文 → GTK IM 模块（fcitx/ibus）过滤按键 → 预编辑/上屏。
//!   注意**焦点目标不能是 wry 容器（foreign）窗口**：GDK 对 foreign 窗口不处理
//!   FocusIn，GTK 全链无感知，caret/IME 不亮（实测复现）。
//! - **出**：按下落在 bounds 外 → `XSetInputFocus(GPUI 顶层窗口)`。上游内建
//!   `focus_parent` 只还到 wry 容器（仍是 GTK 窗口），本层以 GPUI 顶层 XID 纠
//!   正；两侧 handler 同帧先后派发（本层注册晚、后执行），最终态以本层为准。
//!
//! # 已知边界（文档化，不展开）
//!
//! - 同窗多 webview：出向回调互踩（各自都判"落点在我外"），焦点归后执行者；
//!   当前宿主（gallery/BitFun）单窗单 webview。
//! - 页面持焦期间 GPUI 收 FocusOut → 窗口 inactive（TitleBar 状态类视觉，上游
//!   已文档化的固有行为）；Alt+Tab / 他应用抢焦后 X 焦点回 GPUI 顶层，页面需
//!   重新点击聚焦。
//! - 键盘焦点判定依赖上游转发的合成 MouseDown；真实 X 按键事件不经过 GPUI。

use std::rc::Rc;

use gpui_kit::Window;
use wry::WebView;

#[cfg(target_os = "linux")]
use gpui_kit::{Bounds, Pixels, Point};

/// 焦点接线句柄：[`wire`](Self::wire) 期捕获两侧 XID 并为 WebKit 视图窗口选
/// 键盘事件掩码；
/// [`sync`](Self::sync) 期按指针落点双向切换 X 输入焦点。
///
/// 非 Linux（macOS/Windows 原生承载，键盘/IME 由系统框架处理）为空实现。
#[derive(Clone, Default)]
pub(crate) struct WebviewFocus {
    #[cfg(target_os = "linux")]
    inner: Option<Rc<Inner>>,
    #[cfg(not(target_os = "linux"))]
    _no_op: (),
}

#[cfg(target_os = "linux")]
struct Inner {
    /// WebKit 视图自身窗口（GDK 原生；见 webview_window_xid 注释）。
    webview_window: x11::xlib::Window,
    /// GPUI 顶层窗口 XID。
    host: x11::xlib::Window,
    /// 进焦点的 GTK 侧接线（合成 FocusIn + WebKit IM notify_focus_in）。
    engage: Box<dyn Fn()>,
    /// 出焦点的 GTK 侧接线（notify_focus_out + 合成 FocusOut）。
    release: Box<dyn Fn()>,
}

impl WebviewFocus {
    /// wire 期接线：捕获 GPUI 顶层与 WebKit 视图窗口的 XID、选键盘事件掩码、
    /// 装配 GTK 侧焦点进出回调（一次即可；窗口随 webview 生命周期稳定）。
    ///
    /// 任一 XID 拿不到（非 X11 会话等）返回空实现——行为退化为上游现状，不崩。
    pub(crate) fn wire(wry: &WebView, window: &Window) -> Self {
        #[cfg(target_os = "linux")]
        {
            let host = host_window_xid(window);
            let webview_window = webview_window_xid(wry);
            let (engage, release) = gtk_focus_engage(wry);
            if let (Some(host), Some(webview_window)) = (host, webview_window) {
                debug_probe(wry);
                log::info!("WebviewFocus: wired webview_window={webview_window:#x} host={host:#x}");
                return Self {
                    inner: Some(Rc::new(Inner {
                        webview_window,
                        host,
                        engage,
                        release,
                    })),
                };
            }
            log::warn!(
                "WebviewFocus: 非 X11 会话，键盘焦点接线跳过（host={host:?} container={webview_window:?}）"
            );
            Self { inner: None }
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (wry, window);
            Self { _no_op: () }
        }
    }

    /// 指针按下后的焦点同步：`position` = GPUI 坐标落点，`bounds` = webview 区域。
    pub(crate) fn sync(&self, position: Point<Pixels>, bounds: &Bounds<Pixels>) {
        match (&self.inner, should_focus_webview(position, bounds)) {
            #[cfg(target_os = "linux")]
            (Some(inner), true) => {
                set_input_focus(inner.webview_window);
                (inner.engage)();
            }
            #[cfg(target_os = "linux")]
            (Some(inner), false) => {
                set_input_focus(inner.host);
                (inner.release)();
            }
            _ => {}
        }
    }
}

/// 焦点判定（纯函数，单测覆盖）：指针落点是否应把 X 输入焦点交给 webview。
/// GPUI `Bounds::contains` 右/下边界开区间，与命中框语义一致。
fn should_focus_webview(position: Point<Pixels>, bounds: &Bounds<Pixels>) -> bool {
    #[cfg(target_os = "linux")]
    {
        bounds.contains(&position)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (position, bounds);
        false
    }
}

/// GTK 侧焦点进出接线：合成 FocusIn/FocusOut 事件给 WebKit widget
/// （`gtk_widget_send_focus_change`，send_event=TRUE 绕过 GDK 的事件门控），
/// 并直接通知 WebKit 输入法上下文（caret 渲染与 IM 预编辑的开关）。
///
/// 背景：X 焦点进/出 WebKit 视图窗口时，GDK 对子窗口类型不派发 widget 级
/// focus-in/out 事件、对 foreign 顶层窗口整体跳过（都实测过）——WebKit 的
/// isActive/IM 状态永远不亮。这里绕开事件门控直接驱动两端状态。
#[cfg(target_os = "linux")]
fn gtk_focus_engage(wry: &WebView) -> (Box<dyn Fn()>, Box<dyn Fn()>) {
    use gtk::prelude::WidgetExt as _;
    use wry::WebViewExtUnix as _;
    use webkit2gtk::{InputMethodContextExt as _, WebViewExt as _};

    let view = wry.webview();
    let im_context = view.input_method_context();
    let gdk_window = view.window();

    let gain = {
        let view = view.clone();
        let im_context = im_context.clone();
        let gdk_window = gdk_window.clone();
        move || {
            if let Some(window) = &gdk_window {
                let event = synthetic_focus_event(window, true);
                view.send_focus_change(&event);
            }
            if let Some(context) = &im_context {
                context.notify_focus_in();
            }
        }
    };
    let release = {
        let view = view.clone();
        let im_context = im_context.clone();
        let gdk_window = gdk_window.clone();
        move || {
            if let Some(window) = &gdk_window {
                let event = synthetic_focus_event(window, false);
                view.send_focus_change(&event);
            }
            if let Some(context) = &im_context {
                context.notify_focus_out();
            }
        }
    };
    (Box::new(gain), Box::new(release))
}

/// 构造合成 FocusIn/FocusOut 事件（`send_event=TRUE`，window 指向目标窗口）。
#[cfg(target_os = "linux")]
fn synthetic_focus_event(window: &gtk::gdk::Window, is_in: bool) -> gtk::gdk::Event {
    use gtk::glib::translate::{FromGlibPtrFull as _, ToGlibPtr as _};

    // SAFETY: gdk_event_new 返回持有的事件；字段填合法值后由 Event 包装接管。
    // window 字段按 GdkEvent 契约持**强引用**（gdk_event_copy 会 ref、
    // gdk_event_free 会 unref）：必须 to_glib_full 取得引用再移交事件。
    // 借指针（to_glib_none）会让每次合成事件在 drop 时额外 unref 一次目标
    // GdkWindow——几次焦点进出后活着的窗口被提前释放，下一个事件派发在
    // gdk_event_copy → g_object_ref 上踩野指针 SIGSEGV（2026-12-06 deb 崩溃
    // 实证，13 对跨界点击必现，见 BitFun crash.log + coredump）。
    unsafe {
        let raw = gtk::gdk::ffi::gdk_event_new(gtk::gdk::ffi::GDK_FOCUS_CHANGE);
        let focus = &mut (*raw).focus_change;
        focus.window = window.to_glib_full();
        focus.in_ = is_in as _;
        focus.send_event = 1;
        gtk::gdk::Event::from_glib_full(raw)
    }
}

/// GPUI 顶层窗口的 XID（上游 X11Parent 同源：经 `HasWindowHandle` trait 取
/// 原始句柄；GPUI 自带的固有 `window_handle()` 返回的是 AnyWindowHandle）。
#[cfg(target_os = "linux")]
pub(crate) fn host_window_xid(window: &Window) -> Option<x11::xlib::Window> {
    use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = HasWindowHandle::window_handle(window).ok()?.as_raw();
    match handle {
        RawWindowHandle::Xcb(handle) => Some(u64::from(handle.window.get()) as _),
        RawWindowHandle::Xlib(handle) => Some(handle.window as _),
        _ => None,
    }
}

/// WebKit 视图自身窗口的 XID + 键盘事件接线。
///
/// **焦点目标是 WebKit 自己的 GdkWindow，不是 wry 容器（foreign）窗口**：实测
/// 把 X 焦点交给 foreign 容器后，GDK 对 foreign 窗口不处理 FocusIn——GTK 全链
/// 无感知（view.has_focus=false / toplevel inactive），caret 与 IM 上下文不点
/// 亮。WebKit 视图窗口是 GDK 原生创建的，FocusIn/KeyPress 走完整处理链：
/// widget focus-in-event → WebKit 激活 caret + IM 上下文（fcitx/ibus 可过滤
/// 按键）；掩码经 [`gdk::Window::set_events`] 选（同时更新 X 服务端与 GDK 客
/// 户端缓存——只 XSelectInput 时 GDK 按建窗旧缓存把 KeyPress 丢在门口，实测
/// 踩坑）。
#[cfg(target_os = "linux")]
fn webview_window_xid(wry: &WebView) -> Option<x11::xlib::Window> {
    use gtk::gdk::EventMask;
    use gtk::glib::Cast;
    use gtk::prelude::WidgetExt as _;
    use wry::WebViewExtUnix as _;

    let view = wry.webview();
    let window = view.window()?;
    // 合并而非替换：set_events 是整体覆盖，冲掉 WebKit 自选的 ButtonPress/
    // Exposure 等掩码会让点击全废（实测踩坑）。
    window.set_events(
        window.events()
            | EventMask::KEY_PRESS_MASK
            | EventMask::KEY_RELEASE_MASK
            | EventMask::FOCUS_CHANGE_MASK,
    );
    let x11 = window.dynamic_cast_ref::<gdkx11::X11Window>()?;
    Some(x11.xid())
}

/// `XSetInputFocus(window, RevertToParent, CurrentTime)`（GDK 连接、error_trap
/// 兜底：容器未映射等 BadMatch 只吞不炸——GDK 默认错误处理会直接退出进程）。
#[cfg(target_os = "linux")]
fn set_input_focus(window: x11::xlib::Window) {
    with_gdk_xdisplay(|display| {
        // SAFETY: 活的 X 显示连接与有效窗口；X 错误由 error trap 吞掉。
        unsafe {
            x11::xlib::XSetInputFocus(
                display,
                window,
                x11::xlib::RevertToParent,
                x11::xlib::CurrentTime,
            );
        }
    });
}

/// 焦点链路探针（DTK_WEBVIEW_FOCUS_DEBUG=1 开）：每 300ms 打印 GTK 焦点态，
/// 定位 caret/IME 链断点（toplevel active / widget has_focus）。
#[cfg(target_os = "linux")]
fn debug_probe(wry: &WebView) {
    use gtk::glib;
    use gtk::prelude::{Cast as _, GtkWindowExt as _, WidgetExt as _};
    use wry::WebViewExtUnix as _;
    if std::env::var("DTK_WEBVIEW_FOCUS_DEBUG").is_err() {
        return;
    }
    let view = wry.webview();
    glib::timeout_add_local(std::time::Duration::from_millis(300), move || {
        let window = view
            .toplevel()
            .and_then(|t| t.dynamic_cast::<gtk::Window>().ok());
        let (active, top_focus) = match &window {
            Some(w) => (w.is_active(), w.has_toplevel_focus()),
            None => (false, false),
        };
        eprintln!(
            "GTKFocusProbe: view.has_focus={} toplevel.is_active={active} has_toplevel_focus={top_focus}",
            view.has_focus()
        );
        glib::ControlFlow::Continue
    });
}

/// 在 GDK（即 wry/GTK 同一条）X 连接上执行一段 xlib 调用，前后配 error trap。
#[cfg(target_os = "linux")]
pub(crate) fn with_gdk_xdisplay(f: impl FnOnce(*mut x11::xlib::Display)) {
    use gtk::glib::Cast as _;
    use gtk::glib::translate::ToGlibPtr as _;

    let Some(display) = gtk::gdk::Display::default()
        .and_then(|display| display.downcast::<gdkx11::X11Display>().ok())
    else {
        return;
    };
    // SAFETY: 活的 GDK X11 display；XDisplay 指针随 display 存活。
    let xdisplay = unsafe { gdkx11::ffi::gdk_x11_display_get_xdisplay(display.to_glib_none().0) };
    display.error_trap_push();
    f(xdisplay);
    display.error_trap_pop_ignored();
}

#[cfg(test)]
mod tests {
    use super::should_focus_webview;
    use gpui_kit::{Bounds, Pixels, point, px, size};

    fn bounds() -> Bounds<Pixels> {
        Bounds::new(point(px(10.), px(10.)), size(px(100.), px(50.)))
    }

    #[test]
    fn inside_focuses_webview_outside_focuses_host() {
        let bounds = bounds();
        assert!(should_focus_webview(point(px(60.), px(35.)), &bounds));
        assert!(!should_focus_webview(point(px(5.), px(5.)), &bounds));
        assert!(!should_focus_webview(point(px(115.), px(35.)), &bounds));
        assert!(!should_focus_webview(point(px(60.), px(65.)), &bounds));
    }

    #[test]
    fn edge_sematic_matches_hitbox() {
        // 左/上边界含、右/下边界不含（GPUI Bounds::contains 语义）。
        let bounds = bounds();
        assert!(should_focus_webview(point(px(10.), px(10.)), &bounds));
        assert!(!should_focus_webview(point(px(110.), px(60.)), &bounds));
    }

    #[test]
    fn empty_bounds_never_focuses_webview() {
        // 零尺寸 bounds（布局未就绪/完全滚出视野）不接焦点，落点永远出向。
        let empty = Bounds::new(point(px(50.), px(50.)), size(px(0.), px(0.)));
        assert!(!should_focus_webview(point(px(50.), px(50.)), &empty));
        assert!(!should_focus_webview(point(px(0.), px(0.)), &empty));
        // 负坐标落点同样不命中常规 bounds。
        let bounds = bounds();
        assert!(!should_focus_webview(point(px(-5.), px(20.)), &bounds));
    }
}
