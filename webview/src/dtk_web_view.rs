//! DtkWebView —— [`gpui_webview::WebView`] 的 DTK 包装层（M6/T2）。
//!
//! 上游真值（lb-wry 0.53.3 / gpui-webview 0.11.0 源码）：
//! - bounds 跟随由上游 `WebViewElement::prepaint` 完成（`set_geometry(bounds,
//!   content_mask)` + hitbox 挡鼠标 + scale_factor 补偿），本层**不做换算**，也
//!   不手动 `set_bounds`（上游硬规则 2）。
//! - 上游 prepaint 对隐藏实体跳过几何同步：**离树/隐藏必须显式 [`DtkWebView::hide`]**
//!   （或 `set_visible(false)`），否则原生子视图停在旧位置盖住窗口。
//! - 初始 `load_uri` 不走 WebKitGTK `decide-policy`，白名单只拦后续交互导航
//!   （拒航 = `webkit_policy_decision_ignore`）。
//! - 上游内建 `load_url(&mut self)` 静默丢弃 `Result`；本层经 `raw()` 走 lb-wry
//!   层拿回 `Result` 并日志化错误。
//!
//! 职责：builder 创建（`Result` 上传）、持有 `Entity<WebView>`、白名单导航基线、
//! 显式可见性、错误日志化。主题/字体/i18n 桥（T3）与 `window.dtk` 能力桥（T4）
//! 在 `bridge` 模块接线。

use std::sync::{Arc, Mutex};

use gpui_kit::{
    App, Entity, MouseDownEvent, Render, Subscription, Window, canvas, div, prelude::*,
};
use gpui_webview::WebView;
use lb_wry::WebViewBuilder;

use crate::bridge::{self, css_vars};
use crate::focus::WebviewFocus;

/// 白名单导航基线：默认仅放行初始 URL，`allow_exact` / `allow_prefix` 显式放宽。
///
/// 共享态（`Arc<Mutex<…>>`）：handler 在 builder 期装入上游，之后运行期放宽
/// 仍对它生效。匹配纯逻辑，单测覆盖。
#[derive(Clone, Debug, Default)]
pub struct NavWhitelist {
    exact: Arc<Mutex<Vec<String>>>,
    prefixes: Arc<Mutex<Vec<String>>>,
}

impl NavWhitelist {
    /// 以初始 URL 建白名单（精确匹配，不做尾斜杠归一）。
    pub fn with_initial(url: impl Into<String>) -> Self {
        Self {
            exact: Arc::new(Mutex::new(vec![url.into()])),
            prefixes: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// 运行期放行一个精确 URL。
    pub fn allow_exact(&self, url: impl Into<String>) {
        self.exact.lock().unwrap().push(url.into());
    }

    /// 运行期放行一个前缀（整段 starts_with，如 `https://example.com/app/`）。
    ///
    /// 空/纯空白前缀会被忽略并告警：`starts_with("")` 恒真，等价放行一切导航，
    /// 而白名单基线是"默认全拒"——静默接受会一脚踩穿安全模型。
    pub fn allow_prefix(&self, prefix: impl Into<String>) {
        let prefix = prefix.into();
        if prefix.trim().is_empty() {
            log::warn!("DtkWebView: allow_prefix 拒绝空前缀（等价放行一切导航）");
            return;
        }
        self.prefixes.lock().unwrap().push(prefix);
    }

    /// 是否放行该 URL。
    pub fn allows(&self, url: &str) -> bool {
        self.exact.lock().unwrap().iter().any(|u| u == url)
            || self
                .prefixes
                .lock()
                .unwrap()
                .iter()
                .any(|p| url.starts_with(p.as_str()))
    }

    /// 装进 `with_navigation_handler` 的闭包：拒航记 debug 日志。
    pub fn handler(&self) -> impl Fn(String) -> bool + 'static {
        let this = self.clone();
        move |url| {
            let allow = this.allows(&url);
            if !allow {
                log::debug!("DtkWebView: navigation denied by whitelist: {url}");
            }
            allow
        }
    }
}

/// DTK 风格的 web 承载视图：包装上游 `Entity<WebView>`。
///
/// 用法：
/// ```ignore
/// let web = DtkWebView::build("https://example.com", window, cx)?;
/// // 渲染树里放 web（Entity<DtkWebView>，Render 委托给上游 element）
/// // 离树/隐藏前必须 web.hide(cx)——上游对隐藏实体跳过几何同步
/// ```
pub struct DtkWebView {
    webview: Entity<WebView>,
    whitelist: NavWhitelist,
    /// 窗口 scale_factor 采样（`--dtk-scale` viewport 换算语义；不设页面 zoom）。
    scale: f64,
    /// 当前语言（`set_locale` 注入；`None` = 未设置，`locale.get` 能力回 null）。
    locale: Option<String>,
    /// 桥的保活订阅（主题观察等）。
    subscriptions: Vec<Subscription>,
    /// Linux 键盘焦点接线（页面可输入/IME 的前提；见 [`crate::focus`]）。
    focus: WebviewFocus,
}

impl DtkWebView {
    /// 创建：初始 URL + 默认白名单（仅初始 URL）。
    ///
    /// 必须在活窗口内调用（Linux 须 X11/XWayland）；`Result` 向上传播不吞。
    pub fn build(
        url: impl Into<String>,
        window: &mut Window,
        cx: &mut App,
    ) -> lb_wry::Result<Entity<Self>> {
        let url = url.into();
        let whitelist = NavWhitelist::with_initial(url.clone());
        let builder = WebViewBuilder::new()
            .with_url(url)
            .with_navigation_handler(whitelist.handler());
        Self::build_with(builder, whitelist, window, cx)
    }

    /// 低层构造：调用方自带 wry builder（IPC/页面加载等 builder 期钩子在
    /// `lb_wry::WebViewBuilder` 上，bridge 模块经此接线）与白名单。
    pub fn build_with(
        builder: WebViewBuilder,
        whitelist: NavWhitelist,
        window: &mut Window,
        cx: &mut App,
    ) -> lb_wry::Result<Entity<Self>> {
        let webview = WebView::build(builder, window, cx)?;
        // 页面缩放校准：上游按 gpui_scale/gdk_scale 设 zoom，而 WebKitGTK 的
        // devicePixelRatio 已跟随系统 DPI，二者相乘会放大两次（见函数注释）。
        sync_page_scale(&webview);
        // 文件选择框接管：系统 GTK 对带 mime type 的 filter 会崩（见模块注释）。
        #[cfg(target_os = "linux")]
        crate::file_chooser::install(webview.raw());
        // 键盘焦点接线要在 build 之后（wry 容器子窗口此时已存在）。
        let focus = WebviewFocus::wire(webview.raw(), window);
        let webview = cx.new(|_| webview);
        let scale = f64::from(window.scale_factor());
        Ok(cx.new(|_| Self {
            webview,
            whitelist,
            scale,
            locale: None,
            subscriptions: Vec::new(),
            focus,
        }))
    }

    /// 上游实体（builder 期钩子已定，运行期操作经本层方法）。
    pub fn webview(&self) -> &Entity<WebView> {
        &self.webview
    }

    /// 导航白名单（运行期放宽入口）。
    pub fn whitelist(&self) -> &NavWhitelist {
        &self.whitelist
    }

    /// 当前页面 URL。
    pub fn url(&self, cx: &App) -> lb_wry::Result<String> {
        self.webview.read(cx).url()
    }

    /// 加载 URL：走 `raw()` 层拿回 `Result`（上游内建 `load_url` 静默丢弃），
    /// 错误日志化后原样上传。
    pub fn load_url(&self, url: &str, cx: &App) -> lb_wry::Result<()> {
        let result = self.webview.read(cx).raw().load_url(url);
        if let Err(error) = &result {
            log::warn!("DtkWebView: load_url({url}) failed: {error:#}");
        }
        result
    }

    /// 页面内执行 JS（bridge 推送 CSS 变量/事件的基础通道）。
    pub fn evaluate_script(&self, js: &str, cx: &App) -> lb_wry::Result<()> {
        self.webview.read(cx).evaluate_script(js)
    }

    /// 显式设置可见性。**离树/隐藏路径必须经此置 false**：上游 prepaint 对
    /// 隐藏实体跳过几何同步，不显式隐藏会让原生子视图停在旧位置盖住窗口。
    pub fn set_visible(&self, visible: bool, cx: &App) -> lb_wry::Result<()> {
        self.webview.read(cx).set_visible(visible)
    }

    /// [`Self::set_visible`] 的日志化便捷形态（离树清理时错误只记日志）。
    pub fn hide(&self, cx: &App) {
        if let Err(error) = self.set_visible(false, cx) {
            log::warn!("DtkWebView: hide failed: {error:#}");
        }
    }

    /// [`Self::set_visible`] 的日志化便捷形态。
    pub fn show(&self, cx: &App) {
        if let Err(error) = self.set_visible(true, cx) {
            log::warn!("DtkWebView: show failed: {error:#}");
        }
    }

    /// 页面当前可见性（上游期望态镜像；native 真值以上游为准）。
    pub fn visible(&self, cx: &App) -> bool {
        self.webview.read(cx).visible()
    }

    /// 向页面推送一条 `dtk:event` 事件（T9 适配模块 `listen` 的宿主侧入口）。
    ///
    /// 事件通道是宿主 → 页面单向推送；页面侧以 `{event, id, payload}` 形状收到。
    pub fn dispatch_event(&self, event: &str, payload: &serde_json::Value, cx: &App) {
        let js = bridge::capability::event_script(event, payload);
        if let Err(error) = self.evaluate_script(&js, cx) {
            log::warn!("DtkWebView: 推送事件 {event} 失败: {error:#}");
        }
    }

    // ---- DTK 桥（主题/字体/缩放/i18n，M6/T3） ---------------------------

    /// 窗口 scale_factor 采样值（`--dtk-scale` 语义；窗口跨屏移动后由宿主经
    /// [`Self::set_scale`] 刷新——观察窗口缩放不是本层职责）。
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// 更新缩放采样：重新校准页面 zoom 并重推 CSS 变量。
    pub fn set_scale(&mut self, scale: f64, cx: &App) {
        self.scale = scale;
        sync_page_scale(self.webview.read(cx));
        self.push_css_vars(cx);
    }

    /// 按 [`crate::bridge::snapshot`] 当前值生成并推送 CSS 变量脚本。
    pub fn push_css_vars(&self, cx: &App) {
        let js = css_vars::css_vars(&bridge::snapshot(cx, self.scale));
        if let Err(error) = self.evaluate_script(&js, cx) {
            // 容错：页面脚本未就绪时推送失败不致命，下一轮主题变更会重推。
            log::warn!("DtkWebView: 推送 CSS 变量失败: {error:#}");
        }
    }

    /// 设置语言并派发 `dtk:locale` 事件（页面据此响应语言切换）。
    pub fn set_locale(&mut self, locale: &str, cx: &App) {
        self.locale = Some(locale.to_string());
        let js = css_vars::locale_event(locale);
        if let Err(error) = self.evaluate_script(&js, cx) {
            log::warn!("DtkWebView: 派发 {locale} 事件失败: {error:#}");
        }
    }

    /// 当前语言（`None` = 未设置）。
    pub fn locale(&self) -> Option<&str> {
        self.locale.as_deref()
    }

    /// 挂起一条保活订阅（桥装配层用；对外不暴露订阅句柄）。
    pub(crate) fn retain_subscription(&mut self, subscription: Subscription) {
        self.subscriptions.push(subscription);
    }
}

impl Render for DtkWebView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.focus.clone();
        let web = self.webview.clone();
        // 委托上游 Render（div.track_focus + canvas 记 bounds + WebViewElement
        // prepaint 同步几何/裁剪/缩放），本层不重复接线；额外窗口级鼠标监听做
        // 键盘焦点同步（paint 期注册 → canvas 回调内合法；见 crate::focus）。
        div()
            .size_full()
            .child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        let focus = focus.clone();
                        let web = web.clone();
                        window.on_mouse_event(move |event: &MouseDownEvent, _, _, cx| {
                            let bounds = web.read(cx).bounds();
                            focus.sync(event.position, &bounds);
                        });
                    },
                )
                .absolute()
                .size_full(),
            )
            .child(self.webview.clone())
    }
}

/// Linux/WebKitGTK 页面缩放校准：使页面 `devicePixelRatio` == 窗口
/// `scale_factor`（GPUI 逻辑像素与页面 CSS 像素一一对应）。
///
/// 上游 gpui-webview 建视图时按 `gpui_scale / gdk_scale` 设 page zoom，但
/// WebKitGTK 的 devicePixelRatio 本身已跟随系统 DPI（实测口径
/// `base_dpr = gdk_scale × Xft.dpi/96`：144dpi、gdk_scale=1 时 = 1.5；
/// GDK_SCALE=2 时 = 3）：再乘一次 zoom 即 1.5×1.5 = 2.25，界面“放大再放大”。
///
/// 校准值写回上游的 zoom 状态（[`gpui_webview::WebView::set_zoom`]）而不是
/// 直接改 WebKit 的 zoom_level：上游 prepaint 在窗口 scale 变化时会用它保存
/// 的 zoom 重算，直接改 WebKit 会被覆盖。
#[cfg(target_os = "linux")]
fn sync_page_scale(webview: &gpui_webview::WebView) {
    let resolution = gtk::gdk::Screen::default()
        .map(|screen| screen.resolution())
        .filter(|dpi| dpi.is_finite() && *dpi > 0.0)
        .unwrap_or(96.0);
    let zoom = page_zoom_for_resolution(f64::from(resolution));
    if (webview.zoom() - zoom).abs() <= 0.001 {
        return;
    }
    if let Err(error) = webview.set_zoom(zoom) {
        log::warn!("webview: 页面缩放校准失败: {error}");
    }
}

/// 页面 zoom（相对上游 DPI 桥接）：上游乘 `gpui_scale / gdk_scale`，而
/// WebKitGTK 的 devicePixelRatio 是 `gdk_scale × dpi/96`，因此
/// `zoom = 96 / dpi` 时最终 dpr == gpui_scale，且与 gdk_scale 取值无关。
/// 结果钳制在 WebKit 支持的缩放带内。
fn page_zoom_for_resolution(resolution: f64) -> f64 {
    (96.0 / resolution).clamp(0.25, 5.0)
}

/// 非 Linux：页面缩放由上游平台实现负责，保持原样。
#[cfg(not(target_os = "linux"))]
fn sync_page_scale(_webview: &gpui_webview::WebView) {}

#[cfg(test)]
mod tests {
    use super::{page_zoom_for_resolution, NavWhitelist};

    #[test]
    fn page_zoom_matches_the_system_dpi() {
        assert_eq!(page_zoom_for_resolution(96.0), 1.0);
        assert!((page_zoom_for_resolution(144.0) - 2.0 / 3.0).abs() < 1e-9);
        assert_eq!(page_zoom_for_resolution(192.0), 0.5);
        // Degenerate resolutions stay inside WebKit's supported band.
        assert_eq!(page_zoom_for_resolution(0.0), 5.0);
        assert_eq!(page_zoom_for_resolution(f64::INFINITY), 0.25);
    }

    #[test]
    fn default_allows_only_initial_url() {
        let wl = NavWhitelist::with_initial("https://example.com/app/");
        assert!(wl.allows("https://example.com/app/"));
        assert!(!wl.allows("https://example.com/app/index.html"));
        assert!(!wl.allows("https://evil.example.org/"));
        assert!(!wl.allows("https://example.com/other/"));
    }

    #[test]
    fn exact_match_has_no_trailing_slash_normalization() {
        let wl = NavWhitelist::with_initial("https://example.com/app");
        assert!(wl.allows("https://example.com/app"));
        assert!(!wl.allows("https://example.com/app/"));
    }

    #[test]
    fn allow_exact_relaxes_at_runtime() {
        let wl = NavWhitelist::with_initial("https://example.com/");
        assert!(!wl.allows("https://example.com/next"));
        wl.allow_exact("https://example.com/next");
        assert!(wl.allows("https://example.com/next"));
    }

    #[test]
    fn allow_prefix_relaxes_subtree() {
        let wl = NavWhitelist::with_initial("https://example.com/");
        wl.allow_prefix("https://cdn.example.org/assets/");
        assert!(wl.allows("https://cdn.example.org/assets/app.js"));
        assert!(!wl.allows("https://cdn.example.org/other/app.js"));
        assert!(!wl.allows("https://example.org/assets/app.js"));
    }

    #[test]
    fn handler_closure_tracks_runtime_relaxation() {
        // handler 在 builder 期被上游持有，放宽必须对已装闭包生效。
        let wl = NavWhitelist::with_initial("https://example.com/");
        let handler = wl.handler();
        assert!(handler("https://example.com/".into()));
        assert!(!handler("https://example.com/allowed-later".into()));
        wl.allow_exact("https://example.com/allowed-later");
        assert!(handler("https://example.com/allowed-later".into()));
    }

    #[test]
    fn whitelist_is_shareable_clone() {
        // DtkWebView 持有一份、handler 闭包持有一份——同一共享态。
        let wl = NavWhitelist::with_initial("https://example.com/");
        let cloned = wl.clone();
        wl.allow_exact("https://example.com/b");
        assert!(cloned.allows("https://example.com/b"));
    }

    #[test]
    fn dangerous_schemes_denied_by_default() {
        // scheme 攻击面：默认基线必须全拒，只能经 allow_exact/prefix 显式放行。
        let wl = NavWhitelist::with_initial("https://example.com/app/");
        for url in [
            "javascript:alert(1)",
            "data:text/html;base64,PHNjcmlwdD4=",
            "vbscript:msgbox(1)",
            "file:///etc/passwd",
            "about:blank",
        ] {
            assert!(!wl.allows(url), "{url} 不应被默认放行");
        }
    }

    #[test]
    fn matching_is_case_sensitive() {
        // 精确/前缀匹配是纯字符串：大小写不同即拒（不猜 scheme/host 归一）。
        let wl = NavWhitelist::with_initial("https://example.com/app/");
        assert!(!wl.allows("HTTPS://EXAMPLE.COM/app/"));
        assert!(!wl.allows("https://Example.com/app/"));
        wl.allow_prefix("https://cdn.example.org/A/");
        assert!(wl.allows("https://cdn.example.org/A/x.js"));
        assert!(!wl.allows("https://cdn.example.org/a/x.js"));
    }

    #[test]
    fn query_and_fragment_changes_denied() {
        // 初始 URL 带 query 时，fragment/query 变体仍是不同字符串 → 拒。
        // SPA 需要同源导航就走 allow_prefix（AssetDir 基线即此形态）。
        let wl = NavWhitelist::with_initial("https://example.com/app?token=1");
        assert!(wl.allows("https://example.com/app?token=1"));
        assert!(!wl.allows("https://example.com/app?token=1#main"));
        assert!(!wl.allows("https://example.com/app?token=2"));
        assert!(!wl.allows("https://example.com/app"));
    }

    #[test]
    fn empty_prefix_is_rejected_not_wildcard() {
        // starts_with("") 恒真——空前缀若静默入列等价放行一切导航，必须防护。
        let wl = NavWhitelist::with_initial("https://example.com/");
        wl.allow_prefix("");
        wl.allow_prefix("   ");
        assert!(!wl.allows("https://evil.example.org/anything"));
        assert!(!wl.allows("file:///etc/passwd"));
        // 合法前缀不受影响。
        wl.allow_prefix("https://example.com/assets/");
        assert!(wl.allows("https://example.com/assets/app.js"));
    }
}
