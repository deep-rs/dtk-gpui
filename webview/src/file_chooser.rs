//! Linux WebKitGTK `run-file-chooser` 接管——绕开系统 GTK 的 mime filter 崩溃。
//!
//! 背景（2026-12-12 实测，GTK 3.24.41-1deepin6 + WebKitGTK 2.50.4）：
//! `gtk_file_chooser_set_filter()` 收到带 mime type 的 filter 时在 GTK 内部
//! `free(): invalid pointer` 崩溃；WebKitGTK 默认处理器恰好把页面
//! `<input type=file accept="image/png">` 的 mime 列表做成这种 filter，所以点
//! “附加图片”必 SIGABRT。根因在 GTK，不在页面或宿主业务代码。
//!
//! 本模块接管信号并自建选择框：**绝不把 request 的 mime filter 设给 GTK**，
//! 也不给选择框设任何 filter（保持最小面）；选中/取消都回填
//! [`FileChooserRequest`]，让页面拿到正常结果。
//!
//! 用裸 `gtk::Window` + `GtkFileChooserWidget` 而不是 `GtkFileChooserDialog`：
//! 后者在映射时会对一个已销毁的窗口调用 `XSetTransientForHint`（本宿主里
//! GTK 窗口内嵌在 GPUI/X11 foreign 窗口下，实测 `BadWindow` → GDK 退出进程）。

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use lb_wry::WebViewExtUnix as _;
use webkit2gtk::{FileChooserRequest, FileChooserRequestExt as _, WebViewExt as _};

/// 在 WebKit 视图上接管 `run-file-chooser`（Linux/GTK）。
///
/// 必须在 webview 创建后调用；信号连接随视图对象存活，无需额外保活。
pub(crate) fn install(wry: &lb_wry::WebView) {
    let view = wry.webview();
    view.connect_run_file_chooser(|_view, request| {
        present_chooser(request);
        // TRUE = 已接管：WebKit 不再走默认的 GTK 文件框（mime filter 崩溃点）。
        true
    });
}

/// 显示不带 mime filter 的 GTK 文件选择框，并在关闭时回填 request。
fn present_chooser(request: &FileChooserRequest) {
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title("Open File");
    window.set_default_size(900, 600);

    let chooser = gtk::FileChooserWidget::new(gtk::FileChooserAction::Open);
    chooser.set_select_multiple(request.selects_multiple());

    let cancel = gtk::Button::with_label("Cancel");
    let open = gtk::Button::with_label("Open");
    let buttons = gtk::ButtonBox::new(gtk::Orientation::Horizontal);
    buttons.set_layout(gtk::ButtonBoxStyle::End);
    buttons.add(&cancel);
    buttons.add(&open);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
    content.pack_start(&chooser, true, true, 0);
    content.pack_end(&buttons, false, false, 0);
    window.add(&content);
    window.show_all();

    // 一次请求只应答一次：Open/Cancel/关窗竞争时以先到者为准。
    let answered = Rc::new(Cell::new(false));

    let request_for_cancel = request.clone();
    let answered_for_cancel = answered.clone();
    let window_for_cancel = window.clone();
    cancel.connect_clicked(move |_| {
        if !answered_for_cancel.replace(true) {
            request_for_cancel.cancel();
        }
        window_for_cancel.close();
    });

    let request_for_open = request.clone();
    let answered_for_open = answered.clone();
    let chooser_for_open = chooser.clone();
    let window_for_open = window.clone();
    open.connect_clicked(move |_| {
        if !answered_for_open.replace(true) {
            let files: Vec<String> = chooser_for_open
                .filenames()
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect();
            let files: Vec<&str> = files.iter().map(String::as_str).collect();
            if files.is_empty() {
                request_for_open.cancel();
            } else {
                request_for_open.select_files(&files);
            }
        }
        window_for_open.close();
    });

    let request_for_close = request.clone();
    let answered_for_close = answered.clone();
    window.connect_delete_event(move |_, _| {
        if !answered_for_close.replace(true) {
            request_for_close.cancel();
        }
        gtk::glib::Propagation::Proceed
    });
}
