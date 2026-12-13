# webview —— web 承载层使用指南（M6）

`dtk-gpui` 的 `webview` feature（默认关）：基于 gpui-webview（与 gpui-kit 同
版本列车）包一层 `DtkWebView`——布局 bounds 跟随、显式隐藏、DTK 主题/字体/
缩放/i18n 桥、`window.dtk` 能力桥与 **Linux 键盘焦点接线**。

- 上游硬规则与依赖盘点：`webview/src/lib.rs` 模块注释、
  [platform-matrix.md](platform-matrix.md)
- 平台差异与已知 quirks：[portability.md](portability.md) §4

## 1. 创建入口（三选一）

```rust,ignore
use dtk_gpui::webview::bridge;

// ① URL（白名单基线 = 仅此 URL）
let web = bridge::build("https://example.com/app/", window, cx)?;

// ② 内嵌 HTML（离线示例/纯静态页；白名单仅放行初始 about:blank）
let web = bridge::build_html(options, html, window, cx)?;

// ③ 本地前端构建产物目录（dtkasset:// 自定义协议；BitFun 宿主走这条路）
let web = bridge::build_asset_dir(options, assets::AssetServer::new(dist, "index.html"), window, cx)?;
```

宿主钩子经 [`bridge::BridgeOptions`]：

- `ipc_hook`：能力桥透传口（capability 内置方法之外的自定义方法），返回
  `Some(result)` 回结果、`None` 回 error——tauri-compat shim 的接口位；
- `notification_hook`：`notification.push` 对接真实通知面（缺省仅日志）；
- `initialization_scripts`：builder 期注入脚本（console 转发等，见 gallery
  `bitfun_host.rs` 的 `CONSOLE_FORWARD_SCRIPT`）。

渲染树里直接放 `Entity<DtkWebView>`；**离树/隐藏前必须 `hide(cx)`**（上游对
隐藏实体跳过几何同步，不显式隐藏会让原生子视图停在旧位置盖住窗口）。

## 2. 键盘焦点与 IME（Linux，本层补的上游缺口）

### 2.1 问题与解法

0.11 时代的上游（gpui-webview 0.11.0 + lb-wry 0.53.3）只补了鼠标转发与失焦
归还，**键盘焦点链路缺失**：X 输入焦点从不进入 webview 子窗口，页面收不到键盘
输入，中文 IME（fcitx5）无法输入（无预编辑、无 caret）。本层 `webview/src/focus.rs`
为此双向接线；gpui-webview 0.13.0 已自带 X11 键盘焦点，本层暂留以避免 IME
回归。点击 webview 时依次完成：

1. `XSetInputFocus(WebKit 视图窗口)`——键事件进 GTK 连接（焦点目标不能是 wry
   容器 foreign 窗口：GDK 不处理 foreign 窗口的 FocusIn，实测）；
2. 掩码经 `gdk::Window::set_events` 选（**合并**现有掩码，set_events 是整体
   覆盖，直接覆盖会冲掉 WebKit 自选的 ButtonPress 等掩码，实测）；
3. 合成 FocusIn（`gtk_widget_send_focus_change`，send_event=TRUE）+ WebKit
   `input_method_context.notify_focus_in`——GDK 对子窗口类型不派发 widget 级
   focus 事件（实测），必须绕过事件门控直接驱动，否则无 caret、IME 不接入；
4. 点击 webview 之外：`XSetInputFocus(GPUI 顶层)` + 合成 FocusOut +
   `notify_focus_out`（IME 收起、预编辑上屏）。

实测结果（X11 + fcitx5 拼音）：英文直入、中文预编辑/上屏（composition 事件齐
全）、GPUI 控件点击互不干扰。

### 2.2 运行环境要求

- X11 / XWayland（上游硬规则 4；启动须
  `gpui_kit::platform::linux(WindowingModes::X11)`）；
- fcitx5/ibus 按常规 GTK 环境工作（`GTK_IM_MODULE` 等）；wry 已为 fcitx 关闭
  输入法 preedit 内联显示（候选窗浮在光标旁，属上游行为）。

### 2.3 已知边界

- 页面持焦期间 GPUI 收 FocusOut → 窗口 inactive（TitleBar 状态类视觉）；点击
  GPUI 内容即恢复。这是"原生视图 + 单一 X 输入焦点"模型的固有代价。
- Alt+Tab / 他应用抢焦后 X 焦点回 GPUI 顶层，页面需重新点击聚焦。
- 同窗多 webview 时出向焦点回调互踩（当前宿主均单窗单 webview）。
- `DTK_WEBVIEW_FOCUS_DEBUG=1` 启动可打 GTK 焦点态探针（300ms 周期，定位焦点
  链问题用）。

## 3. 演示与验收

- **gallery → WebView 页**（`cargo run -p gallery --features webview -- --page
  WebView`）：亮暗实时、i18n、输入与 IME 实测区、`demo.ping` ipc 往返、宿主
  推送事件、`dialog.openFile`、`notification.push`、白名单拒航。
- **前端源码全链路**（`DTK_WEBVIEW_SRC=<dist 目录>`，M6/T9）：BitFun 原构建
  产物经 dtkasset:// 加载 + 26 命令/39 事件适配（见 bitfun-web 承载计划）。

### GUI 实测配方（X11 会话，手工验收 IME 用）

```bash
cargo run -p gallery --features webview -- --page WebView
# ① 点页面"输入与 IME"输入框 → xdotool type abc → 字符应上屏且按键日志滚动
# ② fcitx5 激活后键入 nihao → 预编辑候选 → 空格上屏"你好"，composition 事件齐全
# ③ 点宿主按钮（亮暗/推送事件）→ 页面主题应实时变色、事件日志应收到 host.poke
# ④ 滚动 GPUI 侧栏/点击其他页 → webview 显式隐藏，无残影盖窗
```
