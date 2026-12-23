# dtk-gpui

基于 **Rust + [GPUI Kit](https://gpui-kit.com)** 1:1 复刻 **DTK 6**（Deepin Tool Kit，dtkwidget 6.7）
的可见控件、图标机制与主题系统，产出「可复用组件库 + 复刻 Qt `collections` 示例的 gallery」。

- **行为层**继承 gpui-kit 0.13.0（gpui-fast，不 fork），**外观层** DTK 化：调色板真值、像素规格、
  图标主题逐项对齐 DTK 源码与本机实测。
- **验收基准**：gallery 与 Qt `collections` 示例逐页截图对照（几何、颜色、圆角、间距、
  字号、状态、图标主题行为），不做文本光栅化像素级要求。
- 回归结论见 [`regression-report.md`](regression-report.md)，已知差异见
  [`tools/regression-known-issues.md`](tools/regression-known-issues.md)。

## 当前状态

| 里程碑 | 内容 | 状态 |
|---|---|---|
| M0 | 骨架与主题管线（workspace、浅/深切换、gallery 壳） | ✅ |
| M1 | 图标子系统（DCI 解析 + 三级查找链 + 调色板着色） | ✅ |
| M2 | P0 基础控件（按钮/输入/选择器/进度/容器/对话框） | ✅ |
| M3 | 列表与视图（ListView/ScrollBar/TreeView/TabBar/ImageViewer） | ✅ |
| M4 | 反馈与特效（Alert/ToolTip/Floating/Message/Drawer/Water 等） | ✅ |
| M5 | 应用层与收尾（DMainWindow/About/License/FileDialog/SizeMode/回归/文档） | ✅ |
| M6 | 全局渲染质量与稳定性（锯齿修复 + 交互崩溃清零） | ✅ |
| M7 | 基础控件 1:1 校准（Button/Edit/Slider/ProgressBar/Spinner/Layout） | ✅ |
| M8 | 视图与导航 1:1 校准（ListView/ScrollBar/Tree/TabBar/ImageViewer/RubberBand） | ✅ |
| M9 | 浮层反馈与对话框 1:1 校准（ToolTip/Dialog/Message/Drawer/Effects/Menu/Window/Widget/FileDialog） | ✅ |
| M10 | 图标/模式复核与全量收尾（Icons/SizeMode/LCDNumber + 全量回归 + 深色 + 文档） | ✅ |
| M11 | 跨平台可移植性（24 任务：目录抽象/三平台 CI/系统字体/i18n/内嵌图标/HiDPI dpr/六项门禁，见 `docs/portability.md`） | ✅ |

- Qt `collections` 16 页：**已全部复刻并通过对照**（M10 收尾：T58 Icons、T59 SizeMode、
  T60 LCDNumber 逐像素复核后，`tools/oracle.sh --all` 报告 16 通过 / 0 占位 / 0 缺失）。
- gallery 另有 **9 个补充页**（Icons/Tree/TabBar/Message/Drawer/Effects/Edits/FileDialog/SizeMode），
  每页均有对应 Qt 探针/实机截图真值校准（详见 `tools/regression-pages.tsv`）。
- 跨进程窗口磁吸：`dock` crate（Linux X11/XWayland；抽象 `DockBackend` + 协议/外扩
  区域布局/命中/各自区域三+X/桌面槽位；gallery 已接入 `DockWindow`），见
  [docs/dock.md](docs/dock.md)。
- 测试：`cargo test --workspace` 全绿（新增 dock 各测试目标）；
  本地门禁 `bash scripts/gate-all.sh` 一键全收口（platform/icons/i18n/perf 四专项 + 全量测试 + release）。
- 跨平台：三平台 CI 矩阵（`.github/workflows/ci.yml`）+ 内嵌图标包（28 项 bloom GPL-2+）+
  系统字体默认 + en/zh-CN 双语；可移植性总入口见 `docs/portability.md`。

## 目录结构

```
dtk-gpui/
├── theme/       # DPalette 四张色表 + 派生规则、SizeMode、gpui-kit Theme JSON 映射
├── icons/       # DCI 容器/包内匹配/渲染、三级查找链（dsg DCI → built-in → XDG SVG）
├── widgets/     # DTK 控件（按族分模块，见「组件清单」）
├── dock/        # 跨进程窗口磁吸整合（抽象 DockBackend + Linux X11 后端；见 docs/dock.md）
├── gallery/     # 复刻 Qt collections 的陈列应用（25 页）+ 截图/回归入口
├── tools/       # oracle.sh 回归管线、golden 基准、回归结论表/已知差异
├── src/         # 根 facade crate（re-export theme/icons/widgets）
└── regression-report.md
```

## 环境要求

- Linux + X11（当前以本机 X11 会话为准；Wayland 专属效果未做）
- Rust 1.85+（edition 2024；本机 1.99.1）
- 系统字体 `Noto Sans CJK SC`；Vulkan 驱动（GPUI 渲染）
- 回归/截图工具：`wmctrl` `xdotool` `scrot` `file`
- 运行期图标：`/usr/share/dsg/icons/bloom/*.dci`、bloom SVG 主题（deepin 系默认在位）

## 构建与测试

```bash
cargo build --workspace          # 构建全部 crate
cargo run -p gallery             # 启动 gallery（默认 Button 页）
cargo test --workspace           # 全部单测
cargo test -p widgets            # 只跑控件单测
cargo test -p widgets sizemode   # 跑某个模块的单测（过滤命中模块名）
```

## gallery 用法

| 参数 | 说明 |
|---|---|
| `--page <Name>` | 直接打开指定页（大小写不敏感；25 页见下表） |
| `--dark` | 深色主题启动 |
| `--system` | 跟随系统亮暗启动（DConfig `Global_Theme` → GNOME color-scheme → GTK 回退） |
| `--compact` | 紧凑尺寸模式（等价 `D_DTK_SIZEMODE=1`，优先级高于环境变量） |
| `--scale <dpr>` | HiDPI 缩放（设置 `GPUI_X11_SCALE_FACTOR`，如 `1.5`/`2`） |
| `--screenshot <path>` | 渲染稳定后截图本窗口并退出（退出码 0；X11） |
| `--desktop` | 打开桌面场景宿主窗口（可编辑槽位区域；配合 `--widget` 使用） |
| `--widget <name>` | 打开小组件窗口（`clock` / `todo` / `weather`）用于吸附到桌面区域 |
| `--snap-distance <px>` | 应用自定义磁吸距离（逻辑像素；覆盖默认 30px） |

```bash
cargo run -p gallery -- --page SizeMode --dark
cargo run -p gallery -- --page SizeMode --compact
cargo run -p gallery -- --page SizeMode --scale 2 --screenshot /tmp/sizemode@2x.png
```

窗口壳由 `dock::DockWindow` 承载（内部复用 `widgets::WindowFrame` + `widgets::Titlebar`，
并接入跨进程窗口磁吸：双开 gallery 进程把窗口拖到另一窗口四边外围 30px 内可外扩拼接
（只合并内容区，A 标题栏横向扩展、位置/尺寸不变；B 三/X 隐藏浮在内容右上角悬停滑出；
拖动缝可拉伸 B；长按缝拖出/宿主退出自动恢复）；`--desktop` 桌面场景
支持划定任意槽位区域、拖动/缩放已吸附组件、长按组件 3 秒进入编辑态、保存后锁定；
详见 [docs/dock.md](docs/dock.md)）：
标题栏 ☰ 菜单按 DTK 应用惯例组织为「主题 ›（浅色 / 深色 / ✓跟随系统）、关于、退出」，
已选主题打勾；左侧图标后的按钮开合侧边栏；标题栏空白区按下拖动走窗管移动
（grab 光标），主题子菜单悬停展开、移开约 200ms 自动收回；页面组件按页拆分在
`gallery/src/pages/`。

四角圆角由 `widgets::window_shape` 在 X11 上给顶层窗口设置 XShape 实现（DTK DXcb
的 `windowRadius` 同款机制）：gpui-pre 的 `ContentMask` 只有矩形 bounds，
`rounded()` + `overflow_hidden()` 裁不出圆角，标题栏/窗口按钮的方形底色会盖住
四角；XShape 由服务端/合成器裁剪整窗后，四角才是真透明圆角。用
`WindowFrame::top_level()` 作根视图即自动生效。

圆角幅度跟随系统设置，与 DTK 一致：读 XSettings 的 `DTK/WindowRadius`（控制中心
的圆角滑杆，上限 18，非 DDE 桌面回退 12），后台每 500ms 探测一次，改滑杆后约
半秒内生效；**性能模式**（关闭窗口特效、没有合成器）自动变方角，打开特效后恢复。
最大化/全屏时形状显式设为整窗矩形（与 DXcb 的 `addRoundedRect(rect, 0, 0)` 相同，
不是撤销形状）；最大化/还原过渡结束后会补一帧，确保新尺寸的完整帧上屏。

页面：`Button` `Edit` `Slider` `Menu` `ListView` `Window` `ToolTip` `Spinner` `Dialog`
`ProgressBar` `Layout` `ScrollBar` `RubberBand` `Widget` `LCDNumber` `ImageViewer`
（以上为 Qt collections 的 16 页）+ `Icons` `Tree` `TabBar` `Message` `Drawer`
`Effects` `Edits` `FileDialog` `SizeMode`。

## 作为组件库使用

只依赖根 facade（或按需依赖单个 crate）：

```toml
[dependencies]
dtk-gpui = { path = "path/to/dtk-gpui" }
# 或 theme / icons / widgets 单独依赖
```

最小接线（完整窗口壳见 `gallery/src/shell.rs`，状态/页面拆分见 `gallery/src/app.rs`）：

```rust
use gpui_kit::prelude::*;
use dtk_gpui::theme::{ColorType, DtkTheme, SizeMode};
use dtk_gpui::icons::{DtkIcon, DtkIconState};
use dtk_gpui::widgets::{IconButton, PushButton};

gpui_kit::application()
    .with_assets(gpui_kit::assets::Assets)
    .run(|cx| {
        gpui_kit::init(cx);                                  // gpui-kit 组件主题
        DtkTheme::init_with_size_mode(cx, ColorType::Light, SizeMode::Normal);
        DtkIconState::init(cx);                              // 图标子系统（必须先于渲染）

        // 用 DTK 窗口壳（widgets::WindowFrame + Titlebar）作根视图时必须直接
        // `cx.open_window`：`gpui_kit::open_window` 会再包一层 gpui-base Root，
        // gpui-component 的 Root 插件会给窗口套上 WindowBorder（20px 透明边距
        // + 主题圆角 + 自己的边框/阴影），与 WindowFrame 的 12px 圆角叠成两层。
        cx.open_window(options, |window, cx| {
            cx.new(|cx| MyView { /* ... */ })
        })
        .expect("failed to open window");
    });

// 任意视图内：
//   PushButton::new("ok", "确定").on_click(|_, _, _| {})
//   IconButton::new("search", DtkIcon::from_theme("search"))
//   let p = cx.dtk_palette();                    // use theme::ActiveDtkTheme;
//   p.window().to_hsla(); p.text().to_hsla(); p.highlight().to_hsla();
```

### 主题 API

```rust
use dtk_gpui::theme::{ColorType, DtkTheme, SizeMode, ActiveDtkTheme};

DtkTheme::init(cx, ColorType::Light);                 // 浅色、普通模式
DtkTheme::init_with_size_mode(cx, ColorType::Dark, SizeMode::Compact);
DtkTheme::set_color_type(cx, ColorType::Dark);        // 运行时切换亮暗（含 gpui-kit 组件）
DtkTheme::set_size_mode(cx, SizeMode::Compact);       // 圆角 8→6、各控件指标按真值表切换

// 视图内取色（DPalette 20 角色 + DPalette 11 扩展角色，含 Disabled/Inactive 派生）
let p = cx.dtk_palette();
p.window().to_hsla();
p.button().to_hsla();
p.text_title().to_hsla();
p.frame_border().to_hsla();
```

- 环境变量 `D_DTK_SIZEMODE=1` 初始化紧凑模式（与 DTK 语义一致）。
- DTK 调色板会映射为 gpui-kit `ThemeConfig` JSON（`theme::theme_json`），因此 gpui-kit
  自带组件（Input/Menu 等）也呈 DTK 观感；`set_size_mode` 会重新 apply 主题 JSON，
  让 gpui-kit 组件的圆角同步切换。
- 颜色算法与 DTK 逐行对齐：`adjust_color` / `blend_color` / `to_color_type`
  （`Y = 0.299R + 0.587G + 0.114B`）。

## 图标使用说明

### 查找链（与 `dtkgui/src/util/dicontheme.cpp` 对齐）

`DtkIcon::from_theme(name)` 按以下顺序解析，结果全局缓存：

1. **运行时注册**：`register_icon` 显式提供的图标，最高优先级；
2. **系统图标**（仅 Linux；检测到 DSG/bloom 时默认开启，即 UOS/deepin）：
   DCI（`$XDG_DATA_HOME/dsg/icons` → `$DSG_DATA_DIRS/icons`）→ XDG 主题
   （bloom 等 SVG/Pixmap）。其他发行版没有 bloom，自动走内嵌集；
   可用 `set_system_icons(true/false)` 显式覆盖；
3. **内嵌 builtin**：本 crate 携带的 Aurora Line 原创 SVG 图标集（MIT，91 个），
   跨平台兜底；内嵌 SVG 统一 `stroke="currentColor"`，渲染时按 DTK 窗口
   前景色着色——浅色主题深字、深色主题浅字，单套资产两种观感。

**系统 XDG SVG 保持 DTK 语义**：本机 DTK 6.7.47 的
`XdgIconLoader::followColorScheme=false`，系统 SVG 默认按内嵌原色渲染；
显式 `.color()` 时才按 DTK 机制替换 `<style id="current-color-scheme">`
（仅 DCI/内嵌单色图默认走 SourceIn 着色）。

名字降级：`组/name.dci` → `name.dci`（无组）→ 无主题 → built-in 兜底。

```rust
use dtk_gpui::icons::{DtkIcon, DtkIconState, DciIconPalette};
use dtk_gpui::theme::DtkColor;

DtkIconState::init(cx);                                    // 每个应用一次

let plain   = DtkIcon::from_theme("search").size(px(16.));
let large   = DtkIcon::from_theme("folder").size(px(24.));
let tinted  = DtkIcon::from_theme("folder").size(px(24.))
                  .color(rgba(0x00, 0x81, 0xff, 1.0).into()); // 单色 DCI 前景覆盖
let paletted = DtkIcon::from_theme("app")
    .size(px(32.))
    .palette(DciIconPalette {
        foreground: Some(DtkColor::from_hex("#0081ff").unwrap()),
        background: None,
        highlight_foreground: None,
        highlight: None,
    });
// 直接作为元素使用：IconButton::new("search", plain) / .child(plain.into_any_element())
```

- **DCI 包内布局**：`/<size>/<mode.theme>/<scale>/<layer>.webp`；
  mode ∈ `normal|disabled|hover|pressed`，theme ∈ `light|dark`。
  匹配权重 `mode+2 / theme+1`，mode 可回退 normal，**theme 不跨亮暗回退**；
  当前亮暗由 `DtkTheme` 自动决定。
- **调色板**：DCI 图层可声明 4 个角色 `foreground / background /
  highlight_foreground / highlight`，渲染时做 SourceIn 着色 + DTK `adjustColor` 微调；
  默认按 `dciPalettle()`（windowText/window/highlight/highlightedText）派生，显式 `.palette()` 优先。
- **HiDPI**：节点匹配用**逻辑** iconSize（与 `DDciIcon::pixmap` 的 lower_bound 一致），
  画布 = `round((iconSize + 2×maxPaddings) × pixmapScale × dpr)`；缩放滤波 = Qt
  `SmoothTransformation` 语义（缩小面积平均 / 放大双线性）。
- **动画 DCI**：支持 webp 逐帧；静态陈列（如 gallery Icons 页）只取首帧。

### 自定义图标资源

把 DCI 包放到 `~/.local/share/dsg/icons/<组>/<name>.dci`（或 `$DSG_DATA_DIRS/icons`），
调用 `DtkIcon::from_theme("<name>")` 或 `"<组>/<name>"` 即可；无需重新编译。
单色 SVG 放 XDG 主题目录（如 `/usr/share/icons/bloom/actions/*.svg`）作为兜底。

## 组件清单

| 族 | 控件 / API |
|---|---|
| 按钮 | `PushButton` `SuggestButton` `WarningButton` `IconButton` `ToolButton` `ButtonBox`/`ButtonBoxButton` `FloatingButton` `CommandLinkButton`（`ButtonKind`/`ButtonColors`/`BrushRole`） |
| 输入 | `line_edit` `password_edit` `search_edit` `file_chooser_edit`（`EchoMode`/`SuggestSideButton`）、`SpinBox`（`SpinBoxLogic`）、`TextEdit` |
| 选择器 | `SwitchButton` `CheckBox`（`TriState`）`RadioButton`、Slider（gpui-kit 包装，DTK 行高/柄厚） |
| 进度/加载 | `ProgressBar` `ColoredProgressBar` `IndeterminateProgressBar` `Spinner`（`SpinnerSize`）`CircleProgress` `WaterProgressState` `CometProgress`（`CometProgressState`）`TickEffect`（`TickDirection`） |
| 列表/视图 | `ListView`（`ListViewState`/`BackgroundType`/`FlatRow`）`ScrollBar` `ScrollArea` `TreeView`（`TreeNode`/`SortIndicator`/`HeaderView`）`ImageViewer`（`ImageViewerState`/`FitMode`） |
| 容器 | `Frame` `HorizontalLine` `VerticalLine` `BackgroundGroup` `GroupBox` |
| 对话框 | `Dialog` `InputDialog` `DialogButton`（`DialogButtonKind`）`AlertControl` `AboutDialog` `LicenseDialog` `FileDialog` |
| 窗口 | `WindowFrame` `Titlebar` `TitlebarMenu`/`TitlebarMenuItem` `WindowButton` `WindowGlyph` `default_window_buttons` |
| 标签/抽屉 | `TabBar`（`TabBarState`/`TabItem`）`Drawer` `ArrowLineDrawer` `SwitchLineExpand` `HeaderLine` `DrawerState`/`DrawerGroupState` |
| 浮动反馈 | `ToolTip` `HoverToolTip` `ToolTipState` `ArrowRectangle`（`ArrowDirection`/`ArrowSpec`）`FloatingWidget` `MessageManager`/`MessageSpec`（`MessageType`） |
| 编辑族 | `CrumbEdit`（`Crumb`/`CrumbTagColor`）`KeySequenceEdit`（`KeySequenceEvent`）`Ipv4LineEdit` |
| 尺寸模式 | `sizemode`：`element`（`DSizeModeHelper` 等价）、`pixelMetric` 全表、HiDPI 辅助（`snap_to_device`/`icon_pixel_size`/`preview_px`） |

所有交互态（hover/press/disabled）由 `widgets/src/flags.rs` 的键控 Global 表驱动
（gpui-pre 的 `use_keyed_state` 在事件回调里会断言 `current_view()`，不能用于此场景）。

## 视觉回归（oracle）

`tools/oracle.sh` 是完整的对照管线：

```bash
bash tools/oracle.sh --all          # Qt 16 页 golden + gallery 25 页截图 + regression-report.md
bash tools/oracle.sh --golden       # 只重截 Qt collections 16 页（tools/golden/）
bash tools/oracle.sh --gallery      # 只截 gallery 全页（tools/regression-shots/）
bash tools/oracle.sh --page Window  # 只截 Qt 单页
bash tools/oracle.sh --report       # 按现有截图/结论表重生成报告
```

- **Qt golden**：启动 `.reference/` 下的 dtkwidget 6.7 `collections` 示例，用
  `wmctrl` 定位 + `xdotool` 点侧边栏（行高 40、首行 y=70）+ `scrot` 截 2064×828@1x。
- **gallery 截图**：`gallery --page <Page> --screenshot <png>` 自行置顶并截图 1000×760。
- **对照结论**：人工核对后写 `tools/regression-pages.tsv`；`--all` 汇总生成
  `regression-report.md`（含逐页结论、证据路径、占位缺口、已知差异）。
- 生成时间/代码基线会写入报告首页；截图证据随仓库提交。

## 已知差异

完整清单见 [`tools/regression-known-issues.md`](tools/regression-known-issues.md)。摘要：

- 文本光栅化、元素外阴影/模糊、缩放动画、`sizeHint` 缺失是 GPUI 平台边界，
  已用近似实现（`BoxShadow`、尺寸/透明度动画、显式高度）。
- gpui 的 `overflow_y_scroll` 需要显式高度；gallery 部分页面内容超过一屏时只显示首屏
  （组件级对照不受影响，T34 已统一页根滚动）。
- 其他既定边界：ScrollBar 条带固定 16（未按尺寸模式切换）、`DSearchEdit`
  图标 16px、DSpinBox stepper 布局受 gpui-kit 内核限制、FileDialog 无 popup 过滤器、
  菜单只支持一级子菜单（窗口右端的菜单向左展开，更深层级不展开）；逐项说明见
  known-issues。

## 参考与致谢

- DTK（[linuxdeepin/dtk](https://github.com/linuxdeepin/dtk)）：调色板、像素规格、
  DCI 图标与窗口行为真值；DTK 以 LGPL-3.0-or-later 发布，本项目为独立 Rust 实现，
  仅在源码层面参考规格并在注释中标注出处。
- [GPUI Kit](https://gpui-kit.com)：组件行为层与主题扩展点。
- Qt `collections` 示例：gallery 的视觉基准与页面组织来源。
