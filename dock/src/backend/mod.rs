//! 平台后端抽象：窗口 token、屏幕几何、嵌入/摘出、焦点与指针查询。
//!
//! v1 唯一真实实现是 Linux X11（`backend/x11.rs`，在 T3 接入）；其余平台/会话
//! 使用 `UnavailableBackend`。协议、布局、命中、Manager/Controller 状态机与 UI
//! 不依赖任何 X11 类型，未来其它平台实现同一 trait 即可。

use std::sync::Arc;

use gpui_kit::Window;

use crate::protocol::ScreenRect;

#[cfg(target_os = "linux")]
pub mod x11;

/// 后端窗口标识（X11 = XID 十六进制字符串）。
pub type WindowToken = String;

/// root 指针采样。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointerSample {
    pub x: i32,
    pub y: i32,
    pub button_down: bool,
}

pub type BackendResult<T> = Result<T, String>;

/// 平台后端能力契约。实现必须线程安全（后台 IPC/指针轮询线程会调用）。
pub trait DockBackend: Send + Sync + 'static {
    /// 后端名（日志/诊断）。
    fn name(&self) -> &'static str;

    /// 当前会话是否具备嵌入能力。
    fn available(&self) -> bool;

    /// 取 GPUI 窗口对应的后端窗口 token；非本后端窗口返回 None。
    fn window_token(&self, window: &Window) -> Option<WindowToken>;

    /// 窗口缩放因子（逻辑像素 → 设备像素）。
    fn scale_factor(&self, window: &Window) -> f64;

    /// 窗口在屏幕上的绝对矩形（设备像素）。
    fn screen_rect(&self, token: &WindowToken) -> Option<ScreenRect>;

    /// 让 guest 退出窗管管理（X11: unmap/withdraw + 必要属性清理）。
    fn prepare_embed(&self, guest: &WindowToken) -> BackendResult<()>;

    /// 把 guest 窗口嵌入 host 窗口内部 `rect`（host 本地设备像素）并显示。
    fn embed(
        &self,
        guest: &WindowToken,
        host: &WindowToken,
        rect: ScreenRect,
    ) -> BackendResult<()>;

    /// 设置本窗口/宿主合并窗口的屏幕矩形（设备像素；X11 走 EWMH moveresize）。
    /// 用于外扩拼接时移动/缩放宿主窗口以及 30px 预览外扩/恢复。
    fn set_window_bounds(
        &self,
        _token: &WindowToken,
        _screen_rect: ScreenRect,
    ) -> BackendResult<()> {
        Ok(())
    }

    /// 调整已嵌入 guest 的几何（host 本地设备像素）。
    fn configure(
        &self,
        guest: &WindowToken,
        host: &WindowToken,
        rect: ScreenRect,
    ) -> BackendResult<()>;

    /// 临时隐藏已嵌入 guest（宿主弹出菜单/模态覆盖层时避免 GPU 子窗口盖住
    /// 宿主绘制的弹层；几何保持不变，`show_guest` 后恢复）。
    fn hide_guest(&self, _guest: &WindowToken) -> BackendResult<()> {
        Ok(())
    }

    /// 恢复被 [`hide_guest`] 临时隐藏的 guest。
    fn show_guest(&self, _guest: &WindowToken) -> BackendResult<()> {
        Ok(())
    }

    /// 解吸附：guest 回到 root 顶层并定位到 `screen_rect`（设备像素）。
    fn detach(&self, guest: &WindowToken, screen_rect: ScreenRect) -> BackendResult<()>;

    /// 把输入焦点交给指定窗口。
    fn set_focus(&self, token: &WindowToken) -> BackendResult<()>;

    /// 激活/置前指定窗口（解吸附后）。
    fn activate(&self, token: &WindowToken);

    /// 查询 root 指针状态（拖拽/长按手势与松手检测）。
    fn query_pointer(&self) -> Option<PointerSample>;

    /// 监听某窗口上的指针按下并回调（焦点同步用）；返回取消句柄。
    /// 默认无实现（依赖系统窗管自动聚焦）。
    fn watch_pointer_press(
        &self,
        _token: &WindowToken,
        _callback: Box<dyn Fn() + Send + Sync + 'static>,
    ) -> Option<Box<dyn FnOnce() + Send + Sync>> {
        None
    }

    /// 让贴角面板视觉上服从宿主圆角（尽力而为；默认 no-op）。
    fn apply_guest_clip(
        &self,
        _guest: &WindowToken,
        _host: &WindowToken,
        _radius: f64,
    ) -> BackendResult<()> {
        Ok(())
    }

    /// 显示置顶的吸附目标高亮边框（override-redirect、输入穿透；默认 no-op）。
    fn show_highlight_frame(&self, _rect: ScreenRect, _rgb: (u8, u8, u8)) {}

    /// 隐藏吸附目标高亮边框。
    fn hide_highlight_frame(&self) {}

    /// 在已嵌入客人窗口上挖若干矩形透明洞（客人窗口本地设备像素；空切片恢复完整
    /// 形状），用于宿主菜单/子菜单面板覆盖客人区域时让宿主 GPUI 菜单显示出来且
    /// 客人其余区域不消失。
    fn set_guest_shape_holes(
        &self,
        _guest: &WindowToken,
        _holes: &[ScreenRect],
    ) -> BackendResult<()> {
        Ok(())
    }
}

/// 不可用后端：所有操作安全失败/no-op，UI 自动退化为普通窗口。
#[derive(Default)]
pub struct UnavailableBackend;

impl DockBackend for UnavailableBackend {
    fn name(&self) -> &'static str {
        "unavailable"
    }

    fn available(&self) -> bool {
        false
    }

    fn window_token(&self, _window: &Window) -> Option<WindowToken> {
        None
    }

    fn scale_factor(&self, _window: &Window) -> f64 {
        1.0
    }

    fn screen_rect(&self, _token: &WindowToken) -> Option<ScreenRect> {
        None
    }

    fn prepare_embed(&self, _guest: &WindowToken) -> BackendResult<()> {
        Err("dock backend unavailable".into())
    }

    fn embed(
        &self,
        _guest: &WindowToken,
        _host: &WindowToken,
        _rect: ScreenRect,
    ) -> BackendResult<()> {
        Err("dock backend unavailable".into())
    }

    fn configure(
        &self,
        _guest: &WindowToken,
        _host: &WindowToken,
        _rect: ScreenRect,
    ) -> BackendResult<()> {
        Err("dock backend unavailable".into())
    }
    fn set_window_bounds(
        &self,
        _token: &WindowToken,
        _screen_rect: ScreenRect,
    ) -> BackendResult<()> {
        Err("dock backend unavailable".into())
    }

    fn detach(&self, _guest: &WindowToken, _screen_rect: ScreenRect) -> BackendResult<()> {
        Err("dock backend unavailable".into())
    }

    fn set_focus(&self, _token: &WindowToken) -> BackendResult<()> {
        Err("dock backend unavailable".into())
    }

    fn activate(&self, _token: &WindowToken) {}

    fn query_pointer(&self) -> Option<PointerSample> {
        None
    }
}

/// 选择当前平台后端：Linux 且有 X 显示时使用 X11 后端，否则不可用桩。
/// 后端实例每次调用新建（持有独立 X11 连接；Manager 缓存同一实例）。
pub fn current() -> Arc<dyn DockBackend> {
    #[cfg(target_os = "linux")]
    {
        if let Some(backend) = x11::X11Backend::new() {
            return Arc::new(backend);
        }
    }
    Arc::new(UnavailableBackend)
}

pub mod stub {
    pub use super::{UnavailableBackend as Backend, current};
}
