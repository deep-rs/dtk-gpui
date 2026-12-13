//! Linux 原生窗口控制（X11，GDK 同源连接）——gpui-pre X11 平台缺口的三处补位。
//!
//! # 缺口一：去服务端窗口装饰（双标题栏）
//!
//! gpui-pre 的 `WindowDecorations::Client` 需要 compositor **且**
//! `_GTK_FRAME_EXTENTS` 双支持；deepin/DDE 只满足前者（2026-12-06 真机
//! shell.log：`compositor present: true, gtk_frame_extents_supported: false`），
//! 于是回退 Server 装饰——web face 自绘标题栏之外又叠一条 WM 标题栏。
//! `_MOTIF_WM_HINTS`（decorations=0）是真 WM 普遍尊重的去装饰通道
//! （tao/Tauri 的 undecorated 窗口同款），本层直接写属性。
//!
//! # 缺口二：真隐藏窗口（关闭到托盘）
//!
//! `PlatformWindow::hide` 无 X11 覆写（log-and-ignore 桩），上游只能把窗口缩
//! 到 1x1 佯装隐藏；真 WM 按 `window_min_size` 钳制 resize，遗留一块窗口
//! （2026-12-06 deb 实证）。托盘语义的正确原语是 withdraw/map：
//! `XWithdrawWindow`（受管窗口=礼貌 unmap，WM 摘出屏幕与任务栏）+ 显式
//! `XMapRaised` + EWMH `_NET_ACTIVE_WINDOW` 唤回。Tauri/tao 的 tray hide 走
//! 的正是这条 unmap/map 链，深工同款 WM 已长期验证。
//!
//! # 缺口三：wry 容器 GtkWindow 不透明背景（透明 aux 窗黑底）
//!
//! wry 0.57 在 GPUI 窗口内建 wry 容器（foreign X window）并在其上 realize 一个
//! GtkWindow；GTK 默认把 widget 背景画成主题实色（DTK 深色≈黑），页眉透明的
//! 桌面宠物窗口因此黑底（gpui 顶层与 WebKit 视图都已 ARGB，只这一层挡光）。
//! 标准透明配方：`app-paintable=true` 抑制默认背景绘制（视觉已是 ARGB——
//! 容器由 `XCreateSimpleWindow` 从 GPUI 顶层继承 depth-32 视觉，无需再设；
//! gtk 0.18 删了 deprecated 的背景色 setter，抑制默认绘制即够）。
//!
//! 全部调用走 [`with_gdk_xdisplay`]（wry/GTK 同一条 X 连接 + error trap），
//! 非 X11 会话（XID 取不到）一律 log-and-return，行为退化为上游现状。

use gpui_kit::Window;

/// 去掉宿主窗口的服务端装饰：写 `_MOTIF_WM_HINTS`（decorations=0）。
///
/// 与 gpui-pre 自身的 `request_decorations` 无竞态：后者只在窗口创建/显式
/// 请求时写 decorations=1 的 hints（且 deepin 场景必回退），本调用在其后
/// 执行、属性以最后一次写入为准。
pub fn undecorate_host_window(window: &Window) {
    #[cfg(target_os = "linux")]
    {
        let Some(host) = super::focus::host_window_xid(window) else {
            log::info!("NativeWindow: 非 X11 会话，去装饰跳过");
            return;
        };
        super::focus::with_gdk_xdisplay(|display| {
            // SAFETY: 活的 X 显示连接与有效窗口；X 错误由 error trap 吞掉。
            unsafe {
                let atom = x11::xlib::XInternAtom(
                    display,
                    b"_MOTIF_WM_HINTS\0".as_ptr() as *const std::os::raw::c_char,
                    x11::xlib::False,
                );
                // flags(2=decorations) | functions(0=全部保留) | decorations(0=无)
                let hints: [std::os::raw::c_long; 5] = [2, 0, 0, 0, 0];
                x11::xlib::XChangeProperty(
                    display,
                    host,
                    atom,
                    atom,
                    32,
                    x11::xlib::PropModeReplace,
                    hints.as_ptr() as *const u8,
                    5,
                );
                x11::xlib::XFlush(display);
            }
        });
        log::info!("NativeWindow: host window decorations removed (motif hints)");
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = window;
    }
}

/// 把宿主窗口从屏幕与任务栏摘出（托盘隐藏）：`XWithdrawWindow` + flush。
///
/// 受管窗口上等价礼貌 unmap（WM 置 WM_STATE=Withdrawn）；窗口尺寸/最大化态
/// 由 WM 原样保留，唤回无需恢复尺寸。XID 取不到时返回 `false`，调用方退回
/// 1x1 缩窗的旧路径。
pub fn withdraw_host_window(window: &Window) -> bool {
    #[cfg(target_os = "linux")]
    {
        let Some(host) = super::focus::host_window_xid(window) else {
            log::info!("NativeWindow: 非 X11 会话，withdraw 跳过");
            return false;
        };
        super::focus::with_gdk_xdisplay(|display| {
            // SAFETY: 活的 X 显示连接与有效窗口；X 错误由 error trap 吞掉。
            unsafe {
                x11::xlib::XWithdrawWindow(
                    display,
                    host,
                    x11::xlib::XDefaultScreen(display),
                );
                x11::xlib::XFlush(display);
            }
        });
        log::info!("NativeWindow: host window withdrawn to tray");
        true
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = window;
        false
    }
}

/// 唤回被 [`withdraw_host_window`] 摘出的窗口：
/// `XMapRaised` + EWMH `_NET_ACTIVE_WINDOW`（application 来源）+ flush。
///
/// 非 X11 会话返回 `false`（调用方走旧恢复路径）。
pub fn map_host_window(window: &Window) -> bool {
    #[cfg(target_os = "linux")]
    {
        let Some(host) = super::focus::host_window_xid(window) else {
            log::info!("NativeWindow: 非 X11 会话，map 跳过");
            return false;
        };
        super::focus::with_gdk_xdisplay(|display| {
            // SAFETY: 活的 X 显示连接与有效窗口/root；X 错误由 error trap 吞掉。
            unsafe {
                x11::xlib::XMapRaised(display, host);
                let atom = x11::xlib::XInternAtom(
                    display,
                    b"_NET_ACTIVE_WINDOW\0".as_ptr() as *const std::os::raw::c_char,
                    x11::xlib::False,
                );
                let root = x11::xlib::XDefaultRootWindow(display);
                let mut event = x11::xlib::XClientMessageEvent {
                    type_: x11::xlib::ClientMessage,
                    serial: 0,
                    send_event: x11::xlib::True,
                    display,
                    window: root,
                    message_type: atom,
                    format: 32,
                    // EWMH：l[0]=1（application 来源），其余 0。
                    data: {
                        let mut data = x11::xlib::ClientMessageData::default();
                        data.set_long(0, 1);
                        data
                    },
                };
                x11::xlib::XSendEvent(
                    display,
                    root,
                    x11::xlib::False,
                    x11::xlib::SubstructureRedirectMask | x11::xlib::SubstructureNotifyMask,
                    &mut event as *mut _ as *mut x11::xlib::XEvent,
                );
                x11::xlib::XFlush(display);
            }
        });
        log::info!("NativeWindow: host window mapped and activated");
        true
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = window;
        false
    }
}

/// 把 webview 宿主 GTK 顶层（wry 容器 foreign 窗口）的背景设为透明：
/// `app-paintable=true` 抑制 GTK 默认实色背景绘制（gtk 0.18 删了 deprecated
/// setter，走 glib 属性；容器视觉已随 GPUI 顶层为 ARGB depth-32）。
///
/// 透明 aux 面（桌面宠物/浮卡）的必备一步；不透明主面调用亦无害（页面本就
/// 全幅不透明绘制，GTK 背景从不露脸）。
pub fn make_container_transparent(webview: &gpui_webview::WebView) {
    #[cfg(target_os = "linux")]
    {
        use gtk::glib::Cast as _;
        use gtk::prelude::{ObjectExt as _, WidgetExt as _};
        use wry::WebViewExtUnix as _;

        // gpui_webview::WebView Deref 到 wry 0.57 的 webview。
        let wry: &wry::WebView = webview;
        let Some(toplevel) = wry
            .webview()
            .toplevel()
            .and_then(|t| t.dynamic_cast::<gtk::Window>().ok())
        else {
            log::info!("NativeWindow: webview 无 GTK 顶层，透明容器跳过");
            return;
        };
        toplevel.set_property("app-paintable", true);
        log::info!("NativeWindow: webview container background cleared");
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = webview;
    }
}

#[cfg(test)]
mod tests {
    // 纯 X11 FFI 调用层，无可单测纯函数；行为验证走宿主真机（deepin）验收
    // 与 Xvfb 冒烟（进程存活 + withdraw/map 日志）。
    #[test]
    fn module_compiles_on_all_platforms() {
        // 占位：保证非 Linux 目标的 no-op 分支随构建门禁编译。
    }
}
