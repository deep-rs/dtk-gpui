//! tray —— GPUI 应用的桌面托盘图标（DTK 桌面集成）。
//!
//! Linux 走 StatusNotifierItem（`org.kde.StatusNotifierItem`）+ dbusmenu，
//! 由 zbus 在会话总线上发布；macOS/Windows 本构建暂不提供（返回明确错误）。
//! 移植自 ely 的 `ely-desktop` tray 实现。
//!
//! # 线程模型
//!
//! D-Bus 连接**不能在 GPUI 主线程建立**（zbus 的异步执行器在无 reactor 的
//! GPUI 主线程上会 panic）：[`TrayIcon::new`] 在专用线程里注册 SNI，最多等
//! 3 秒；之后菜单/图标点击经 futures mpsc 回到 GPUI 任务，再执行
//! [`TrayIcon::new`] 的回调。
//!
//! # 用法
//!
//! ```ignore
//! let tray = TrayIcon::new(
//!     TrayLook { symbol: "envelope", png: ICON_PNG, name: "My App".into() },
//!     vec![TrayItem::Action("Show".into()), TrayItem::Separator,
//!          TrayItem::Action("Quit".into())],
//!     |index, cx| match index { 0 => show_window(cx), _ => cx.quit() },
//!     cx,
//! )?;
//! // 保持 tray 存活；drop 即移除图标。
//! ```

use std::rc::Rc;

use gpui_kit::{App, AsyncApp, SharedString};

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
type Inner = linux::Tray;
#[cfg(not(target_os = "linux"))]
type Inner = none::Tray;

/// 非 Linux：没有托盘后端。
#[cfg(not(target_os = "linux"))]
mod none {
    pub(crate) struct Tray;

    impl Tray {
        pub(crate) fn new(
            _: &super::Look,
            _: Vec<super::TrayItem>,
            _: super::Route,
            _: &mut gpui_kit::App,
        ) -> anyhow::Result<Self> {
            anyhow::bail!("tray icons need Linux (StatusNotifierItem) in this build")
        }

        pub(crate) fn pick(&self, _: usize) {}
    }
}

/// 托盘菜单的一项。
#[derive(Clone, Debug)]
pub enum TrayItem {
    /// 可点击行；回调收到它在全部条目中的下标。
    Action(SharedString),
    /// 分隔线。
    Separator,
}

type OnPick = Rc<dyn Fn(usize, &mut App)>;

/// 图标外观：macOS 用 SF Symbol，其余平台用 PNG。
pub struct TrayLook {
    /// SF Symbol 名（macOS 菜单栏）。
    pub symbol: &'static str,
    /// PNG 图标（Linux StatusNotifierItem / Windows 通知区域）。
    pub png: &'static [u8],
    /// 应用名（悬停提示）。
    pub name: SharedString,
}

use TrayLook as Look;

/// 把菜单选择交回应用。
struct Route {
    app: AsyncApp,
    on_pick: OnPick,
}

impl Route {
    #[cfg_attr(
        not(target_os = "linux"),
        expect(dead_code, reason = "no tray takes it")
    )]
    fn pick(&self, index: usize) {
        log::info!("tray: picked item {index}");
        let on_pick = self.on_pick.clone();
        // App 活得比 run loop 长；这个任务只在 run loop 里被轮询。
        self.app
            .spawn(async move |cx| cx.update(|cx| on_pick(index, cx)))
            .detach();
    }
}

/// 菜单栏/托盘里的一个图标及其菜单；drop 即移除。
///
/// 平台：Linux（本构建）；macOS/Windows 待移植。
pub struct TrayIcon {
    inner: Inner,
}

impl TrayIcon {
    /// `on_pick` 收到被选条目的下标；左键点击图标选第一个 Action。
    pub fn new(
        look: TrayLook,
        items: Vec<TrayItem>,
        on_pick: impl Fn(usize, &mut App) + 'static,
        cx: &mut App,
    ) -> anyhow::Result<Self> {
        let route = Route {
            app: cx.to_async(),
            on_pick: Rc::new(on_pick),
        };
        Ok(Self {
            inner: open(&look, items, route, cx)?,
        })
    }

    /// 模拟一次点击，选中条目 `index`。
    pub fn pick(&self, index: usize) {
        self.inner.pick(index)
    }
}

#[cfg(target_os = "linux")]
fn open(look: &Look, items: Vec<TrayItem>, route: Route, cx: &mut App) -> anyhow::Result<Inner> {
    Inner::new(look, items, route, cx)
}

#[cfg(not(target_os = "linux"))]
fn open(look: &Look, items: Vec<TrayItem>, route: Route, cx: &mut App) -> anyhow::Result<Inner> {
    Inner::new(look, items, route, cx)
}
