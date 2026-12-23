# 平台特性与依赖矩阵（T1 spike）

> 基线：gpui-kit 0.13.0 / gpui-pre 0.3.16（gpui-fast），2026-12-13 更新。
> 结论先行：四个 crate 均可在 Linux / macOS / Windows 编译；平台特定代码已用
> `cfg(target_os)` 门控；跨平台风险集中在「运行时探测路径」而非编译。

## 1. 渲染与平台后端（上游 gpui-kit → gpui-pre）

| 平台 | 后端 crate | 窗口系统 | 字体栈 | shader |
|---|---|---|---|---|
| Linux / FreeBSD | `gpui-pre-linux` | wayland（gpui-kit 默认启用）+ x11（gpui-kit default feature `x11`，可关） | font-kit + fontconfig | runtime_shaders |
| macOS | `gpui-pre-macos` | AppKit | font-kit（CoreText） | Metal |
| Windows | `gpui-pre-windows` | Win32 | DirectWrite | DirectX |
| iOS / Android / WASM | 上游有 target，不在本计划范围 | — | — | — |

- gpui-kit feature：`default = ["component", "assets", "x11"]`；`x11` 可通过
  `default-features = false` 关闭（Wayland-only 场景），本项目暂用默认。
- `gpui-fast`（Windows）带 `windows-manifest-provided-by-host`：宿主二进制需自带
  manifest（DPI awareness 等），gallery 打 Windows 包时要注意（T22 检查项）。
- `test-support` feature 存在，CI 只跑编译 + 不需要窗口的单测（设计已定：CI 不承诺
  macOS/Windows 可建窗）。

## 2. 本仓库 crate 依赖可移植性

| crate | 依赖 | 可移植性 | 备注 |
|---|---|---|---|
| `dtk-gpui`（facade） | gpui-kit, icons, theme, widgets | ✅ 纯 Rust | `webview` feature（默认关）按需引 `webview` crate |
| `theme` | gpui-kit, serde_json | ✅ 纯 Rust | 调色板/尺寸纯计算 |
| `icons` | gpui-kit, image, usvg, resvg | ✅ 纯 Rust | usvg/resvg 无系统库依赖；`lookup.rs` 的 XDG/DSG 系统图标链是 Linux 运行时增强（T11 会加开关） |
| `widgets` | gpui-kit, log, serde_json, image, icons, theme | ✅ + Linux 门控 | `x11rb`/`raw-window-handle` 仅 `cfg(target_os = "linux")` |
| `webview`（M6/T1） | gpui-kit, gpui-webview, wry, log, serde_json, theme, widgets；Linux 另有 gtk/gdkx11/webkit2gtk/x11（键盘焦点接线，仅限本 crate） | ⚠️ feature-gated | `gpui-webview` 0.13.0（随 gpui-kit 版本列车）；Linux 需系统包 libwebkit2gtk-4.1-dev / libgtk-3-dev（gate-platform 5/6 断言不泄漏出 webview crate）；macOS WKWebView / Windows WebView2 走系统框架无额外依赖；**运行仅 Linux X11/XWayland**（上游硬规则，见 §4）；键盘焦点/IME 接线见 [webview.md](webview.md) |
| `dock`（window-dock） | gpui-kit, log, serde, serde_json, futures, theme, widgets；Linux 另有 x11rb、raw-window-handle（均锁 `cfg(target_os = "linux")`） | ✅ 编译通过 + Linux 门控 | 跨进程窗口外扩拼接（抽象 `DockBackend` + Unix socket 传输 + X11 后端；A 位置/尺寸不变、B 拼在外侧并保留区域三+X、60px 外沿预览）；**运行嵌入仅 Linux X11/XWayland**；其他平台编译为 `UnavailableBackend`/非 unix 传输桩；见 [dock.md](dock.md) |
| `gallery` | gpui-kit, image, icons, theme, widgets, dock (+dtk-gpui feature `webview`) | ✅ 纯 Rust | `--features webview` 时 Linux 锁 X11 启动；无 feature 时 WebView 页灰置；窗口壳用 `dock::DockWindow` |

## 3. 平台特定代码点清单（cfg 门控 / 运行时回退）

| 位置 | 机制 | 其他平台行为 |
|---|---|---|
| `widgets/src/window_shape.rs` | 模块级 `#[cfg(target_os = "linux")]`（X11 Motif hints + `_DEEPIN_*` 属性、系统圆角监听） | 模块整体不编译 |
| `dock/src/backend/x11.rs` | 模块级 `#[cfg(target_os = "linux")]`（x11rb 独立连接：XID/几何/reparent/bounds 移动缩放/焦点/指针/窗口隐藏） | 模块不编译，`backend::current()` 回退 `UnavailableBackend` |
| `dock/src/transport.rs` | Unix：`std::os::unix::net`；非 Unix：`start` 返回 Unsupported 桩 | 跨进程发现禁用，Dock 退化为普通窗口 |
| `widgets/src/window.rs::live_window_radius` | cfg 分支 | 非 Linux 用常量 `WINDOW_RADIUS`（12） |
| `widgets/src/lib.rs` | `pub mod window_shape` 仅 Linux | |
| `gallery/src/system_theme.rs` | 运行时探测 DDE（dde-dconfig/gsettings）→ freedesktop → `GTK_THEME` | 命令不存在时 `Command::output()` 报错 → 回退浅色；mac/win 可走各自 API（后续增强，不阻塞） |
| `gallery/src/assets.rs::ui_scale` | 读 `GPUI_X11_SCALE_FACTOR` | T14 移除，改 `window.scale_factor()` 唯一真值 |
| `gallery/src/shell.rs` | `DTK_T35_WEIGHT` 调试覆盖 | 仅调试用，无平台依赖 |
| `theme/src/state.rs` | `D_DTK_SIZEMODE` 环境变量覆盖 | 跨平台无害 |
| `icons/src/lookup.rs` | `XDG_DATA_HOME`/`HOME`/`DSG_DATA_DIRS` 系统图标链 | Linux 专用；T11 加 `set_system_icons` 开关，默认关 |
| `gallery/src/app.rs` | `HOME` 作 FileDialog 初始目录 | T2 改平台目录抽象 |

## 4. 已知平台差异（不承诺逐像素一致）

- 字体渲染：font-kit/fontconfig vs CoreText vs DirectWrite；系统字体默认后
  视觉以 DTK 风格一致为目标（M2 决策）。
- 顶窗圆角/阴影：Linux 依赖 deepin-kwin 合成器 + Motif hints；mac/win 有原生
  圆角窗口机制，`WindowFrame` 的客户端 AA 圆角在三大平台均生效。
- XShape 式整窗裁切是 X11 特有机制；Wayland/mac/win 依赖合成器/原生 API，
  客户端 AA 圆角兜底。
- **dock（window-dock）**：`DockBackend` 抽象 + X11 实现仅 Linux X11/XWayland；
  原生 Wayland 无跨 client 嵌入/全局窗口坐标，macOS 无公开跨进程窗口嵌入 API，
  Windows 仅留编译桩。详见 [dock.md](dock.md)。
- **webview（M6/T5）**：原生子视图不走 GPUI 渲染管线——其 bounds 内一切 GPUI
  内容（弹层/tooltip/对话框）压不住网页且不可裁剪；页面持键盘时窗口报
  inactive；GTK 整数缩放由上游 page zoom 补偿；Wayland 不支持（走 XWayland，
  缩放发虚）；无 `filter:blur` 类合成效果、圆角不裁剪网页。详见
  `webview/src/lib.rs` 上游五条硬规则与 `docs/portability.md` 定制入口节。

## 5. 验收与 CI 含义

- 本地验收（Linux）：`cargo check --workspace --all-targets && cargo metadata
  --format-version 1 >/dev/null`。
- CI 硬门禁（T3）：三平台 `cargo check --workspace --all-targets` + `cargo test
  --workspace`；macOS/Windows 不跑需要 X11/窗口的集成用例。
- 交叉编译冒烟（可选增强）：`cargo check --target x86_64-pc-windows-gnu` 需要
  mingw 工具链，CI 上直接用原生 runner，不本地交叉。

## 6. 风险与后续任务映射

| 风险 | 消解任务 |
|---|---|
| `$HOME` 直接读取（gallery app.rs、icons lookup.rs） | T2 目录抽象 / T11 图标开关 |
| `GPUI_X11_SCALE_FACTOR` 作为缩放源 | T14 dpr 唯一真值 |
| 硬编码 Noto 字体族在无该字体的系统显示退化 | T5–T7 FontConfig/系统字体 |
| 文案只有中文硬编码 | T18–T20 i18n |
| Windows manifest 由宿主提供 | T22 gallery 打包冒烟 |
