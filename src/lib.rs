//! dtk-gpui —— 基于 [GPUI Kit](https://gpui-kit.com) 1:1 复刻 DTK（Deepin Tool Kit）组件库。
//!
//! 分层（目录即 crate）：
//! - [`theme`]：DTK 调色板真值、颜色算法（adjustColor/blendColor/toColorType）、
//!   DPalette 扩展角色 Global、尺寸模式（紧凑/普通）。
//! - [`icons`]：DCI 图标容器解析、三级查找链（dsg DCI → built-in → XDG SVG）、
//!   `Icon::from_theme`。
//! - [`widgets`]：DTK 全部控件（按钮/输入/列表/对话框/进度/特效……）。
//! - [`tray`]（feature `tray`，默认关）：桌面托盘图标（Linux StatusNotifierItem）。
//! - [`webview`]（feature `webview`，默认关）：web 承载层（DtkWebView +
//!   DTK 桥），原生视图不走 GPUI 渲染管线。
//! - [`dock`]（feature `dock`，默认关）：跨进程窗口磁吸整合（抽象 Dock 框架 +
//!   Linux X11 后端；见 `docs/dock.md`）。
//!
//! 行为层继承 gpui-kit（不 fork），外观层 DTK 化；验收基准是 gallery 与
//! Qt `collections` 示例的逐页截图对照。

pub use icons;
pub use theme;
pub use widgets;
#[cfg(feature = "tray")]
pub use tray;
#[cfg(feature = "webview")]
pub use webview;
#[cfg(feature = "dock")]
pub use dock;
