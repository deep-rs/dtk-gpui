//! webview —— dtk-gpui 的 web 承载层（facade feature `webview`，默认关）。
//!
//! 基于 [`gpui_webview`]（上游 longbridge/gpui-kit `crates/webview`，与 gpui-kit
//! 同 monorepo 同版本列车，wry 用 lb-wry fork）。本 crate 在其上包一层
//! `DtkWebView`：布局 bounds 跟随、显式隐藏、DTK 主题/字体/缩放/i18n 桥与
//! `window.dtk` 能力桥。
//!
//! 原生视图不走 GPUI 渲染管线，DTK 像素 oracle 契约不适用。
//!
//! # 上游五条硬规则（gpui-webview 0.11.0 README，违反即坏）
//!
//! 1. **创建必须走 `WebView::build`**：把 webview 挂到活 GPUI 窗口并完成平台侧
//!    安装（Linux 由 GPUI 驱动 GTK 初始化）；`Result` 向上传播，不吞错。裸
//!    `WebView::new`（包已有 wry WebView）不提供平台安装，别绕。
//! 2. **bounds/可见性只经 `set_bounds` / `set_visible` 同步**：这是托管容器与
//!    wry 子视图保持一致的唯一通道；裸 wry 句柄绕过该协调，禁用。
//! 3. **gpui-pre 下原生子视图盖住其 bounds 内一切 GPUI 内容，且不可裁剪**：
//!    弹层/tooltip/对话框压不住网页；仅在完全滚出视野或应用显式隐藏时才不可见。
//!    需要重叠 GPUI 内容时用独立窗口或 Popup 层。
//! 4. **Linux 仅 X11 / XWayland**：启动须 `gpui_kit::platform::linux(
//!    WindowingModes::X11)`，Wayland 窗口 `build` 直接报错。
//! 5. **`gpui-fast` feature 必须两 crate 成对一致**：gpui-kit 与 gpui-webview
//!    只开一边无法编译。
//!
//! # 键盘焦点（本层补的上游缺口）
//!
//! 上游只转发了鼠标与失焦归还，键盘焦点链路缺失：X 输入焦点从不进入 wry 容器
//! 子窗口，页面（含 IME 中文）收不到键盘输入。[`DtkWebView`] 在构建期经
//! `focus` 模块双向接线（点击进页面 → 焦点交容器；点外 → 还 GPUI 顶层），
//! 细节与已知边界见 [`focus`]。
//!
//! # 平台系统依赖（Linux）
//!
//! `libwebkit2gtk-4.1-dev` + `libgtk-3-dev`（feature 默认关，默认构建不拉此图）。

pub mod bridge;
mod dtk_web_view;
#[cfg(target_os = "linux")]
mod file_chooser;
mod focus;
mod native_window;

pub use bridge::css_vars;
pub use dtk_web_view::{DtkWebView, NavWhitelist};
pub use native_window::{
    make_container_transparent, map_host_window, undecorate_host_window, withdraw_host_window,
};
