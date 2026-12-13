//! bridge —— DTK 桥装配（M6/T3 主题·字体·缩放·i18n；T4 `window.dtk` 能力桥）。
//!
//! [`build`] / [`build_with`] 是推荐入口：builder 期挂 `on_page_load_handler`
//! （`Finished` 首推 CSS 变量，页面未就绪时容错挂起）、白名单导航基线、
//! `with_ipc_handler` 能力桥（协议见 [`capability`]）；创建后填充交接槽、冲掉
//! 挂起首推、`observe_global::<DtkTheme>` 实时重推。i18n 经
//! [`DtkWebView::set_locale`]（`dtk:locale` 事件）。

pub mod assets;
pub mod capability;
pub mod css_vars;

use std::sync::{Arc, Mutex};

use gpui_kit::{App, Entity, PathPromptOptions, Window};
use gpui_webview::WebViewHandle;
use wry::PageLoadEvent;
use serde_json::{Value, json};
use theme::{ActiveDtkTheme, DtkTheme};

use crate::dtk_web_view::{DtkWebView, NavWhitelist};

use capability::PushNotificationParams;

/// `with_ipc_handler` 透传口（tauri-compat shim 接口位）：capability 内置方法
/// 之外的请求转给它；`Some(result)` 回结果，`None` 回 error。主线程、App 上下文
/// 内调用。
pub type IpcHook = Arc<dyn Fn(&capability::IpcRequest, &mut App) -> Option<Value> + 'static>;

/// `notification.push` 的宿主对接面（本库暂无 DTK 通知控件）；缺省仅日志。
pub type NotificationHook = Arc<dyn Fn(&PushNotificationParams, &mut App) + 'static>;

/// 桥的宿主钩子（[`build_with`] 消费）。
#[derive(Clone, Default)]
pub struct BridgeOptions {
    /// ipc 透传口（capability 协议未覆盖的方法）。
    pub ipc_hook: Option<IpcHook>,
    /// notification.push 的真实通知面对接位。
    pub notification_hook: Option<NotificationHook>,
    /// builder 期注入页面的初始化脚本（按序执行；宿主调试/观测用，
    /// 例如把页面 console/未捕获异常转发到 `host.log`）。
    pub initialization_scripts: Vec<String>,
}

/// builder 期 handler 与创建完成之间的交接槽：
/// - `handle`/`pending`：on_page_load 先到（页面比实体创建快）挂 `pending`，
///   创建后冲掉——首推不依赖事件顺序；
/// - `web`：ipc 应答目标实体（消息只会在页面加载后到达，但槽与首推同构）。
#[derive(Default)]
struct BridgeSlot {
    handle: Option<WebViewHandle>,
    pending: bool,
    web: Option<Entity<DtkWebView>>,
}

impl BridgeSlot {
    fn set_web(&mut self, web: &Entity<DtkWebView>) {
        self.web = Some(web.clone());
    }

    fn take_pending(&mut self, handle: WebViewHandle) -> bool {
        self.handle = Some(handle);
        std::mem::take(&mut self.pending)
    }
}

/// WebKitGTK `load_html` 的初始文档 URI（无 base URL 时）。
pub const ABOUT_BLANK: &str = "about:blank";

/// HTML 初始内容的白名单基线：只放行初始文档 `about:blank`，其余导航全拒。
///
/// 与 URL 加载不同，`load_html` 的初始文档**会走** `decide-policy`（实测 URI
/// 恰为 `about:blank`）；不放行它会让内嵌页在首次决定时被拒成空白页。
pub fn html_baseline_whitelist() -> NavWhitelist {
    let whitelist = NavWhitelist::default();
    whitelist.allow_exact(ABOUT_BLANK);
    whitelist
}

/// 初始内容：URL 加载、内嵌 HTML（`with_html`）或本地 dist 目录
/// （自定义协议 `dtkasset://`，M6/T9）。
#[derive(Clone, Debug)]
pub enum BridgeLoad {
    /// 初始 URL；白名单基线 = 仅此 URL。
    Url(String),
    /// 内嵌 HTML（示例页/离线资源）；白名单基线 = 仅放行初始文档 `about:blank`，
    /// 其余导航全拒（见 [`html_baseline_whitelist`]）。
    Html(String),
    /// 本地构建产物目录：`dtkasset://localhost/<entry>` 加载，页面同源资源
    /// 经自定义协议读盘（[`assets::AssetServer`]）；白名单放行整个 scheme 源。
    AssetDir(assets::AssetServer),
}

/// 创建带主题桥 + 能力桥的 DtkWebView（白名单导航基线）。
///
/// 必须在活窗口内调用（Linux 须 X11/XWayland）；`Result` 向上传播不吞。
pub fn build(
    url: impl Into<String>,
    window: &mut Window,
    cx: &mut App,
) -> wry::Result<Entity<DtkWebView>> {
    build_with(BridgeOptions::default(), url, window, cx)
}

/// 同 [`build`]，另接宿主钩子（[`BridgeOptions`]）。
pub fn build_with(
    options: BridgeOptions,
    url: impl Into<String>,
    window: &mut Window,
    cx: &mut App,
) -> wry::Result<Entity<DtkWebView>> {
    assemble(options, BridgeLoad::Url(url.into()), window, cx)
}

/// 同 [`build_with`]，初始内容为内嵌 HTML（白名单仅放行初始 `about:blank`，
/// 其余导航全拒）。
pub fn build_html(
    options: BridgeOptions,
    html: impl Into<String>,
    window: &mut Window,
    cx: &mut App,
) -> wry::Result<Entity<DtkWebView>> {
    assemble(options, BridgeLoad::Html(html.into()), window, cx)
}

/// 同 [`build_with`]，初始内容为本地构建产物目录（自定义协议加载，M6/T9）。
///
/// 这是「前端源码 → 原工具链构建 → gpui 宿主运行」的宿主侧加载入口：dist
/// 目录经 [`assets::AssetServer`] 以 `dtkasset://localhost/` 提供，页面内
/// `window.ipc` 走 wry 原生 IPC（不用 `file://`，避免历史 lb-wry 的 URI panic）。
pub fn build_asset_dir(
    options: BridgeOptions,
    server: assets::AssetServer,
    window: &mut Window,
    cx: &mut App,
) -> wry::Result<Entity<DtkWebView>> {
    assemble(options, BridgeLoad::AssetDir(server), window, cx)
}

/// 装配主体：builder 期挂 on_page_load（首推）+ 导航白名单 + 能力桥 ipc；
/// 创建后填交接槽、冲挂起首推、挂主题观察。
///
/// ipc 回调经 `App::to_async` 的 `AsyncApp::update` 回到 App 上下文：WebKitGTK
/// 的脚本消息在 GTK 主循环迭代中分发，该迭代由 GPUI 前台任务驱动、发生在 App
/// 借用之外，同步 update 安全。
fn assemble(
    options: BridgeOptions,
    load: BridgeLoad,
    window: &mut Window,
    cx: &mut App,
) -> wry::Result<Entity<DtkWebView>> {
    let (initial_content, whitelist) = match &load {
        BridgeLoad::Url(url) => (
            wry::WebViewBuilder::new().with_url(url.clone()),
            NavWhitelist::with_initial(url.clone()),
        ),
        BridgeLoad::Html(html) => (
            wry::WebViewBuilder::new().with_html(html.clone()),
            html_baseline_whitelist(),
        ),
        BridgeLoad::AssetDir(server) => {
            let url = server.initial_url();
            let whitelist = NavWhitelist::with_initial(url.clone());
            // 页面同源下的资源/Scheme 内导航全部放行；外部导航仍拒。
            whitelist.allow_prefix(server.origin_prefix());
            let server = server.clone();
            (
                wry::WebViewBuilder::new()
                    .with_url(url)
                    .with_custom_protocol(assets::ASSET_SCHEME.to_string(), move |_id, request| {
                        server.respond(request)
                    }),
                whitelist,
            )
        }
    };
    let mut initial_content = initial_content;
    for script in &options.initialization_scripts {
        initial_content = initial_content.with_initialization_script(script.clone());
    }
    let first_js = css_vars::css_vars(&snapshot(cx, f64::from(window.scale_factor())));
    let slot: Arc<Mutex<BridgeSlot>> = Arc::new(Mutex::new(BridgeSlot::default()));

    let handler_slot = slot.clone();
    let app_async = cx.to_async();
    let ipc_slot = slot.clone();
    let ipc_options = options;
    let builder = initial_content
        .with_navigation_handler(whitelist.handler())
        .with_on_page_load_handler(move |event, _url| {
            if matches!(event, PageLoadEvent::Finished) {
                let mut s = handler_slot.lock().unwrap();
                match s.handle.clone() {
                    Some(handle) => {
                        if let Err(error) = handle.raw().evaluate_script(&first_js) {
                            log::warn!("bridge: 首推 CSS 变量失败: {error:#}");
                        }
                    }
                    None => s.pending = true,
                }
            }
        })
        .with_ipc_handler(move |request: wry::http::Request<String>| {
            let body = request.body().clone();
            let app = app_async.clone();
            let slot = ipc_slot.clone();
            let options = ipc_options.clone();
            app.update(move |cx| {
                let Some(web) = slot.lock().unwrap().web.clone() else {
                    log::warn!("bridge: ipc 请求到达但实体未就绪，已丢弃");
                    return;
                };
                let reply = match capability::parse_ipc(&body) {
                    Ok(req) => match dispatch(&web, &req, &options, cx) {
                        Some(script) => script,
                        None => return, // 异步方法（dialog）自行应答
                    },
                    Err(error) => capability::response_script(&Value::Null, &Err(error)),
                };
                if let Err(error) = web.read(cx).evaluate_script(&reply, cx) {
                    log::warn!("bridge: ipc 应答失败: {error:#}");
                }
            });
        });

    let web = DtkWebView::build_with(builder, whitelist, window, cx)?;
    {
        let mut s = slot.lock().unwrap();
        s.set_web(&web);
        let pending = web.update(cx, |this, cx| {
            let handle = this.webview().read(cx).handle();
            s.take_pending(handle)
        });
        if pending {
            web.read(cx).push_css_vars(cx);
        }
    }
    observe_theme(&web, cx);
    Ok(web)
}

/// 装配主题观察：`observe_global::<DtkTheme>` → 实时重推 CSS 变量。
///
/// 可对不经 [`build`] 创建的 webview 补桥；Subscription 由 DtkWebView 持有保活。
pub fn observe_theme(web: &Entity<DtkWebView>, cx: &mut App) {
    web.update(cx, |this, cx| {
        let sub = cx.observe_global::<DtkTheme>(|this, cx| {
            this.push_css_vars(cx);
        });
        this.retain_subscription(sub);
    });
}

/// 从全局主题与窗口缩放采样出桥的纯输入快照。
pub fn snapshot(cx: &App, scale: f64) -> css_vars::CssVarsInput {
    let font = DtkTheme::font_config(cx);
    css_vars::CssVarsInput {
        palette: cx.global::<DtkTheme>().palette().clone(),
        font_family: font.family.clone().map(|s| s.to_string()),
        mono_family: font.mono_family.clone().map(|s| s.to_string()),
        font_size: font.size,
        line_height: DtkTheme::effective_line_height(cx),
        radius: cx.global::<DtkTheme>().size_mode().frame_radius(),
        scale,
    }
}

/// 能力分发（capability 协议的宿主侧，主线程、App 上下文内）。
///
/// 返回 `Some(script)` = 需就地 evaluate 的应答脚本；`None` = 异步方法已接管
/// （`dialog.openFile` 关闭后自行应答）。
fn dispatch(
    web: &Entity<DtkWebView>,
    req: &capability::IpcRequest,
    options: &BridgeOptions,
    cx: &mut App,
) -> Option<String> {
    use capability::Method;

    let outcome: Result<Value, String> = match capability::classify(&req.method) {
        Some(Method::ThemeGet) => Ok(json!({
            "colorType": if cx.dtk_is_dark() { "dark" } else { "light" }
        })),
        Some(Method::LocaleGet) => Ok(json!(web.read(cx).locale())),
        Some(Method::DialogOpenFile) => {
            open_file_dialog(web, req.id.clone(), req.params.clone(), cx);
            return None;
        }
        Some(Method::NotificationPush) => {
            let params = capability::parse_notification_params(&req.params);
            match &options.notification_hook {
                Some(hook) => hook(&params, cx),
                None => log::info!(
                    "bridge: notification.push（无宿主通知面，仅日志）title={} body={}",
                    params.title,
                    params.body
                ),
            }
            Ok(json!({"ok": true}))
        }
        None => match &options.ipc_hook {
            Some(hook) => match hook(req, cx) {
                Some(result) => Ok(result),
                None => Err(format!("unhandled by host hook: {}", req.method)),
            },
            None => Err(format!("unknown method: {}", req.method)),
        },
    };
    Some(capability::response_script(&req.id, &outcome))
}

/// `dialog.openFile`：gpui 原生文件对话框（`prompt_for_paths`），关闭后异步回
/// `{paths: […]}`（取消回 `{"paths": null}`）。
fn open_file_dialog(web: &Entity<DtkWebView>, id: Value, params: Value, cx: &mut App) {
    let options = capability::parse_open_file_params(&params);
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: options.multiple,
        prompt: options.title.map(Into::into),
    });
    let web = web.clone();
    cx.spawn(async move |cx| {
        let outcome: Result<Value, String> = match receiver.await {
            Ok(Ok(Some(paths))) => Ok(json!({
                "paths": paths
                    .iter()
                    .map(|p| p.to_string_lossy())
                    .collect::<Vec<_>>()
            })),
            Ok(Ok(None)) => Ok(json!({"paths": Value::Null})),
            Ok(Err(error)) => Err(format!("dialog failed: {error}")),
            Err(error) => Err(format!("dialog channel dropped: {error}")),
        };
        let script = capability::response_script(&id, &outcome);
        if let Err(error) = cx.update(|app| {
            web.read(app)
                .evaluate_script(&script, app)
                .map_err(|e| format!("{e:#}"))
        }) {
            log::warn!("bridge: dialog 应答失败: {error}");
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_baseline_allows_only_initial_about_blank() {
        let whitelist = html_baseline_whitelist();
        assert!(whitelist.allows(ABOUT_BLANK));
        assert!(!whitelist.allows("https://example.com/"));
        assert!(!whitelist.allows("about:srcdoc"));
    }
}
