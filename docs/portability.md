# 可移植性指南（T24 / M6 收口）

dtk-gpui 的目标是**在 Linux / macOS / Windows 上构建、运行和定制**的
DTK 风格组件库。本页是使用与移植的总入口；细节见文末分册。

## 1. 快速开始（三平台）

```bash
cargo check --workspace --all-targets   # 全目标编译
cargo test --workspace                  # 纯逻辑单测（无窗口依赖）
cargo run -p gallery                    # 组件画廊（验收基准应用）
cargo run -p gallery -- --smoke         # 无头冒烟：窗口渲染数秒后 exit 0
```

- Linux：X11（gpui-kit default `x11`）与 Wayland（默认启用）均支持；
  Linux 专属能力（顶窗 Motif hints/系统圆角、系统图标链、XDG 目录）
  由 `cfg(target_os = "linux")` 门控，见 [platform-matrix.md](platform-matrix.md)。
- macOS / Windows：上游 gpui-pre 0.3.16 原生后端（Metal / DirectX）；
  CI 三平台矩阵见 [.github/workflows/ci.yml](../.github/workflows/ci.yml)。

## 2. 定制入口（库不绑定平台资产）

| 定制点 | API | 默认 |
|---|---|---|
| 字体 | `DtkTheme::set_font(cx, FontConfig { family, size, weight, line_height, cjk_fallback, .. })` | 系统字体（`.SystemUIFont`）+ CJK 回退链 |
| 图标 | `icons::register_icon(name, format, bytes)` / `set_system_icons(bool)` | 内嵌 28 图标子集（bloom，GPL-2+，见 [icon-assets.md](icon-assets.md)） |
| 语言 | `widgets::i18n::set_locale("zh-CN")`；目录 `widgets/locales/*.yml` | en fallback；gallery 默认 zh-CN 基线 |
| 尺寸模式 | `DtkTheme::set_size_mode(cx, SizeMode::Compact/Normal)` | `D_DTK_SIZEMODE` 环境变量 |
| 亮暗 | `DtkTheme::set_color_type(cx, ColorType::Dark)` | 浅色；gallery `--dark/--system` |
| 缩放 | 唯一真值 `window.scale_factor()`；见 [hidpi.md](hidpi.md) | — |
| web 承载（M6/T5，feature `webview` 默认关） | `dtk_gpui::webview`：`bridge::build/build_with`（URL）/ `build_html`（内嵌页）；`DtkWebView::set_locale`（`dtk:locale` 事件）/ `set_visible`（离树须显式 hide）/ 白名单 `NavWhitelist::allow_exact/allow_prefix`；能力桥 `BridgeOptions { ipc_hook, notification_hook }` | 无 URL 时 `bridge::build_html`；白名单基线 = 仅初始 URL；HTML 加载 = 仅放行初始 `about:blank`、其余全拒；`notification.push` 默认日志（宿主经 hook 对接真实通知面） |
| 窗口磁吸整合（window-dock，`dock` crate / facade feature `dock`） | `dtk_gpui::dock`：`init(cx)`、`DockController`（元数据/槽位/菜单 handler/手势）、`DockWindow`/`DockHost`（标准壳或自定义壳内容区）、`DockSurface`（槽位构建器）、`DockBackend` trait（后续平台后端） | Linux X11/XWayland 全功能；其他平台/非 X11 窗口自动退化普通窗口；不 fork gpui-kit；行为与限制见 [dock.md](dock.md) |

旧 API（`TAB_FONT_FAMILY`、`INPUT_DIALOG_OK_TEXT`、`APP_FONT_LINE_HEIGHT`…）
`#[deprecated]` 保留一个里程碑后删除——渐进迁移策略见 design.md。

## 3. 门禁体系

| 命令 | 覆盖 | 适用 |
|---|---|---|
| `bash scripts/gate-all.sh` | 汇总以下全部 + 全量测试 + release 构建 | M6 / 发版前 |
| `bash scripts/gate-platform.sh` | 平台依赖 cfg 泄漏 / `$HOME` 直读 / 矩阵文档 | M1 |
| `bash scripts/gate-icons.sh` | manifest sha / 引用全覆盖 / 空环境 / 4MiB 预算 | M3 |
| `bash scripts/gate-i18n.sh` | 键集一致 / 值非空 / 接线 / zh 基线 | M5 |
| `bash scripts/gate-perf.sh` | env 缩放泄漏 / 5 项性能绊线 / 空闲 CPU <8% | M4 |
| 三平台 CI | 编译 + 单测 + release（macOS/Windows 不建窗） | 每次推送 |

发布前人工项：Linux 逐像素基准（oracle 管线，`DTK_FIDELITY_FONT` 显式字体）+
macOS/Windows 冒烟清单（窗口/字体/CJK/图标/FileDialog/HiDPI 125–200%/语言切换）。

## 4. 已知平台差异（不承诺逐像素一致）

- 字体渲染栈三异（fontconfig/CoreText/DirectWrite）：视觉以 DTK 风格一致
  为目标；跨平台像素级一致只在 Linux + 显式字体环境下成立。
- 顶窗圆角/阴影：Linux 走 deepin-kwin 合成器 + Motif hints + `_DEEPIN_*`
  属性；mac/win 用原生圆角窗口；客户端 AA 圆角全平台兜底。
- 系统图标链与 XDG user-dirs 是 Linux 增强；其他平台内嵌集合 +
  known folders。
- Windows 打包需自带 manifest（gpui-fast `windows-manifest-provided-by-host`）。
- **窗口磁吸整合（`dock`）已知限制**：仅 Linux X11/XWayland 支持跨进程嵌入（应用须
  `WindowingModes::X11`）；原生 Wayland、macOS 不支持，Windows 仅留抽象/编译桩；
  外扩拼接在靠近屏幕边缘的一侧可能使合并窗口部分超出屏幕；宿主菜单/模态弹层打开时
  嵌入客人临时 unmap 隐藏（X11 子窗口在宿主 GPUI 之上）；不做跨重启布局持久化、
  AT-SPI 树不合并；详见 [dock.md](dock.md)。
- **webview（feature `webview`，M6/T5）已知 quirks**（上游固有限制，文档化不绕）：
  - 原生子视图**盖住**其 bounds 内一切 GPUI 内容且不可裁剪（弹层/tooltip/
    对话框压不住网页）；需要重叠时用独立窗口或 Popup 层；
  - 页面持键盘时窗口报 inactive（TitleBar 状态类视觉，"单一 X 输入焦点"模型
    的固有代价，点击 GPUI 内容即恢复）；点击页面同时到达 GPUI（outside-click
    弹层会关）；
  - **键盘焦点/IME 为本层接线**（上游缺失，`webview/src/focus.rs`，实测三处
    GDK/X11 陷阱：焦点目标不能是 foreign 容器窗口、事件掩码必须走
    `gdk::Window::set_events` 合并、GDK 不给子窗口派发 widget 级 focus 事件
    须合成 FocusIn + IM notify——细节与手工验收配方见 [webview.md](webview.md)
    §2）；Alt+Tab 回来后页面需重新点击聚焦；
  - GTK 整数缩放，上游以 page zoom 补偿并覆盖应用自设 zoom；`--dtk-scale`
    仅为 viewport 换算语义，不设 zoom；
  - Wayland 不支持（`build` 直接报错），须 XWayland（缩放发虚）；Linux 需
    `libwebkit2gtk-4.1-dev` + `libgtk-3-dev`（CI/gate 已接线；feature 默认关，
    默认构建不拉此依赖图）；
  - 无 `filter:blur` 类合成效果；圆角不裁剪网页内容；
  - `set_theme`（prefers-color-scheme）在 Linux 是进程级
    `gtk-application-prefer-dark-theme`，非单 webview 隔离。
  - ipc 协议（`window.ipc.postMessage` ↔ `dtk:response`/`dtk:locale`
    CustomEvent）详见 `webview/src/bridge/capability.rs` 模块文档；前端适配
    模块对接位 = `BridgeOptions.ipc_hook`（tauri-compat shim 接口位）。
  - **历史上 lb-wry 的 IPC 用页面 URI 构造 `http::Request`（`Request::builder().uri(...)`）**：
    `file://` 等非 http(s) URI 上触发 IPC 会 panic（`InvalidUri`，T6 实测）。
    现已升级到 wry 0.57；本地前端资源仍**勿用 `file://` + `window.ipc`**：走
    custom protocol / 本地 http 服务，或内嵌 HTML（`build_html`，初始文档 URI =
    `about:blank`）。
  - 内嵌 HTML（`load_html`）的初始文档 URI 是 `about:blank` 且**会走**
    decide-policy；`bridge::build_html` 的白名单基线已显式放行它（其余导航
    仍全拒），自定义 `NavWhitelist` 替换基线时须保留该放行。

## 5. 分册索引

- 平台矩阵与依赖盘点：[platform-matrix.md](platform-matrix.md)
- 字体/CJK 回退/字重标定：[fonts.md](fonts.md)
- 图标资产审计与许可证：[icon-assets.md](icon-assets.md)
- HiDPI 语义与冒烟清单：[hidpi.md](hidpi.md)
- 跨进程窗口磁吸整合（接入/行为/平台边界/验收）：[dock.md](dock.md)
- web 承载层使用指南（创建入口/键盘焦点与 IME/演示验收）：[webview.md](webview.md)
- 变更包（proposal/design/tasks）：`.relay/spec/cross-platform/`
