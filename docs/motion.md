# 动效语义（M13 起）

M13 的动效层：在不改 DTK 像素 oracle 的前提下，提供 presence / selection
indicator / animated number / collapse 四类可组合的动效语义，并接入 ToolTip、
Floating、TabBar、Progress。实现全部建立在 gpui-pre 0.3.14 的
`with_animation` / `with_spring` 之上，不引入逐帧定时器，也不 fork 上游。

M6 收口时本契约覆盖到全部 Fluent 扩展控件：选择器微动效（T39）与视图指示器
（T40）见 §3.3，控件全量清单见 §3.2。

## 1. 契约（所有组件共同遵守）

| 契约 | 实现方式 |
|---|---|
| **静止不耗帧** | 动画元素只在未收敛时 `request_animation_frame`；弹簧收敛或一次性动画结束后停帧。组件本身不挂常驻 tick。 |
| **可中断** | 目标变化直接改写 spring 的 target（保留当前位置/速度）或点亮一次性动画的新代次；不排队、不重置到起点。典型：退场中重新显示 → 从当前透明度回弹。 |
| **reduce_motion** | `App::reduce_motion()` 为真时，gpui 动画层对 `with_spring` / `with_animation` 直接渲染终态（一次性动画取末态、循环动画取首帧），且不再排帧；不经过动画层的纯逻辑用 `motion::effective_ms()` 把时长归零。 |
| **截图冻结** | gallery 在 `--screenshot` 启动时调用 `App::set_reduce_motion(true)`，所有页面的有限动效落到终态，回归截图逐像素可复现。 |
| **不破坏 oracle** | 动效只在交互模式生效；TabBar 的滑动选中底在 `reduce_motion` 下自动退回“每个标签自绘选中底”的静态路径（见 §4）。 |

时长与弹簧是 DTK 观感的近似值，不参与逐像素 oracle：

```rust
pub const DURATION_FAST_MS: u64 = 120;   // hover / press 反馈
pub const DURATION_NORMAL_MS: u64 = 180; // 常规进出场
pub const DURATION_SLOW_MS: u64 = 240;   // 较大位移 / 展开收起
pub fn spring_standard() -> SpringConfig; // 临界阻尼 k=400 c=40（无过冲）
pub fn spring_fast() -> SpringConfig;     // 临界阻尼 k=600（短距离移动）
```

控件也可自带专用弹簧（不进 motion 模块）：选择器族
`selectors::spring_micro()`（k=1600 c=80，临界阻尼，≈150ms 感知）与
`selectors::spring_drag()`（k=10000 c=200，拖动跟随），见 §3.3。

## 2. 组件

### Presence（`widgets/src/motion/presence.rs`）

挂载/卸载的“在场”语义：

- **组件本身必须始终渲染**（不要在 `if visible` 里包它，否则状态与退场动画都会丢）；
- `visible = true`：内容挂载，透明度从 `initial_opacity`（默认 0）弹到 1；
- `visible = false`：内容继续渲染，透明度弹回 0；弹簧收敛后一次性卸载超时
  （`presence_exit_ms()` 上界）触发 `finish_exit`，内容才从树里移除；
- 退场中重新显示直接改回目标 1，弹簧保留速度；
- `reduce_motion` 下隐藏立即卸载，不排定时器。

```rust
Presence::new("dialog-presence", visible, card)
    .initial_opacity(0.0) // 可选：只做退场淡出
```

`PresenceState` 同时是可单测的纯状态机：`set_visible` / `take_exit_deadline` /
`finish_exit`。

### SelectionIndicator（`widgets/src/motion/selection_indicator.rs`）

选中项背后的滑动指示条（下划线 / 高亮胶囊）：

- 放在 `relative` 容器里、作为**第一个子元素**（位于内容之下）；
- `IndicatorRect { x, y, width, height }` 是选中项相对该容器的矩形；
- x / y / width / height 各由一条 spring 驱动，选中变化时四维重定向，可中途改选；
- **首个目标无动画**：gpui spring 缺省 initial = target，元素首次挂载即落位；
  元素卸载后弹簧状态随之丢弃，再次选中从新位置原地出现；
- `IndicatorRect` 提供 `right/bottom/center_x/is_empty`，`lerp_rect` /
  `rect_for_selected` 是纯几何辅助；
- 目前接入：TabBar、Segmented、ListView、TreeView（后两者见 §3.3 T40）。

```rust
SelectionIndicator::new(id, IndicatorRect::new(x, y, w, h), highlight)
    .radius(8.0)
```

### AnimatedNumber（`widgets/src/motion/animated_number.rs`）

数值变化的平滑过渡：

- spring 追踪目标值；默认渲染 `format_number(value, decimals)` 文本；
- `render_with(|v| ...)` 可把插值值画进自定义图形（进度条填充、仪表等）；
- `initial(v)` 指定首次挂载的起始值（默认从目标值开始，不做开场滚动）；
- `format_number` 抑制 `-0`，`format_percent` 追加 `%`。

```rust
AnimatedNumber::new("progress-text", value)
    .decimals(0)
    .render_with(move |v| bar(v / 100.0))
```

### Collapse（`widgets/src/motion/collapse.rs`）

高度过渡：

- 高度 spring 追踪 `0 ↔ content_height`，展开中改主意直接反向；
- 内容始终在树里，由外层 `overflow_hidden` 裁剪；需要“收起后卸载”时再配
  `Presence`；
- **gpui 拿不到内容自然高度**，`content_height` 必须由调用方给出（固定行数/
  行高时是常量；动态内容先测量）。`collapse_height(content_height, progress)`
  是纯函数，Floating 的消息宽高插值也复用它。

## 3. 接入点

### 3.1 动效语义组件（M13 首批）

| 控件 | 接入 | 行为 |
|---|---|---|
| ToolTip | `Presence` | 悬停出现淡入；移出后淡出，播完才卸载提示卡片。 |
| Floating | `collapse_height` + 共用 `ease_out_cubic` | 消息宽高 0↔目标的 400ms OutCubic 保持不变（DTK 真值），仅复用 motion 的曲线/插值数学。 |
| TabBar | `SelectionIndicator` | 交互模式下选中底由独立指示条绘制，切换标签时四维滑动；`reduce_motion` 下退回每标签自绘静态底。 |
| ProgressBar | `SpringAnimation`（填充宽度） | 值变化时填充宽度与内置文本切换点一起从当前宽度过渡；`reduce_motion` 下直接落目标，绘制与静态路径一致。 |

gallery 的 Effects 页有“M13 动效语义（motion）”演示：Presence 显隐、
Collapse 展开、AnimatedNumber 数值弹簧（自定义进度填充）、SelectionIndicator
三项滑动。

### 3.2 控件动效清单（M6 收口）

只列经 motion 契约（`with_spring` / `with_animation` / motion 组件）驱动的控件；
数据驱动的 tick 循环（AudioLevelMeter、TimerDial、Lyrics 滚动、BorderBeam 等）
不在此表。

| 控件 | 机制 | 行为 |
|---|---|---|
| ToolTip | `Presence` | 悬停淡入；移出淡出后卸载 |
| Floating | `collapse_height` + `ease_out_cubic` | 消息宽高 400ms |
| TabBar | `SelectionIndicator`；九样式 `with_animation` | 选中底四维滑动；Fluent 九样式按各自时长推进（线性 + 复合缓动，见 tabbar 模块文档） |
| Segmented | `SelectionIndicator` | 选中胶囊滑动 |
| ListView / TreeView | `SelectionIndicator` | 选中条滑动（§3.3 T40） |
| CheckBox / RadioButton / SwitchButton | `spring_micro` / `spring_drag` | 勾选揭示、单选孔、开关拇指（§3.3 T39） |
| Slider / RangeSlider / Dial | `with_spring` | 手柄内圆半径（hover/press 缩放） |
| ScrollBar | `with_spring` | hover 相位进度（厚度/圆角/α 连续插值） |
| ProgressBar / Indeterminate | `with_spring`；`with_animation` 循环 | 定值填充；不确定/循环动画 `repeat()` |
| MultiProgressRing | `with_spring` | 各环进度 |
| ComboBox | `with_animation` 300ms OutCubic | 弹层揭示高度 + 箭头旋转/下划线展开 |
| line_edit（下划线模式） | `with_spring` | 聚焦下划线从中心展开/收起 |
| NavigationView | `with_animation` | 窗格 44↔200 280ms OutCubic；指示器 550ms；chevron 200ms；汉堡线 100/160ms |
| Expander | `with_animation` | 展开 333ms / 收起 167ms OutCubic；chevron 角度同步 |
| TeachingTip | `with_animation` | 裁剪揭示 167ms OutCubic |
| Tour | `with_animation` | 聚光灯/卡片 260ms OutCubic 补间 |
| Carousel | `with_animation`；`with_spring` | 双层轮播 550ms OutCubic；切换按钮淡入 |
| InfoBar / InfoBarHost | `with_animation` | 展开 167ms；进出场 300ms；补位 400/300ms（cubic-bezier(0.25,0.1,0.25,1)） |
| StackWidget | `with_animation` | 250ms OutCubic 双页滑动 |
| TabWidget | `with_animation` | 250ms OutCubic 双页滑动（在途中止起新） |
| Menu | `with_animation` | 面板揭示 400ms OutCubic |
| Drawer | `with_animation` | 内容高度（调用方时长，`ease_in_quad`） |
| ColorPicker（渐变手柄） | `with_spring` | `spring_standard` 跟踪手柄值 |
| IconButton（hover 图标） | `with_animation` | 150ms 图标放大 |

### 3.3 Fluent 扩展控件（T39 / T40）

**T39 选择器微动效（CheckBox / RadioButton / SwitchButton）**，落地
`widgets/src/selectors.rs`：

- **真值 = Fluent `fluentui3style.cpp`** 的 QNumberStyleAnimation 时长
  （复选 Off→On 150ms、单选内半径 150ms、开关 thumb 150 / scale 180 /
  stretch 120ms）。本仓按 motion 契约统一改弹簧：
  `spring_micro`（k=1600 c=80，临界阻尼，≈150ms 感知）驱动视觉量；
  `spring_drag`（k=10000 c=200）只在开关拖动期间跟随指针，松手交还
  `spring_micro`。
- **复选框**：未选静态指示器恒为底；勾选时弹簧覆盖层从 16×16@1 r2 生长到
  17×17@0.5 r5（相对盒体），对勾按 `x_max = 1 + 16t` 水平裁剪揭示
  （Fluent `setClipRect` 语义）。取消勾选即时回未选态——Fluent 只对
  Off→On 起动画。
- **单选按钮**：选中盘静态绘制，内圆（白/黑孔）半径弹簧；悬停/按下经元素
  键控 flags 跟踪，未选不画孔。
- **开关按钮**：拇指位置弹簧 + `SwitchDragState` 键控实体（phase /
  press_x / press_pos / position / hovered）。按下命中拇指才武装，拖动更新
  position，松手 position ≥ 0.5 经 `on_change` 提交。
- **reduce_motion**：动画层直接落终态（勾选满、孔半径终值、拇指端点），
  不排帧；静止收敛即停帧（gate-perf 空闲 0.5% 实证）。
- **本仓适配**：Fluent 的 hover scale / press stretch 在 DTK 同高轨道上会
  溢出，改为拇指宽 +2/+5 居中并钳回轨道；弹簧只驱动视觉，提交值用指针
  原始映射（快甩时拇指略滞后，在案）。

**T40 视图指示器（ListView / TreeView）**，落地
`widgets/src/{listview,treeview}.rs`：

- 选中条从「行内静态子元素」迁为容器级 `SelectionIndicator` 绝对定位层：
  放在 `relative` 容器内、行之下（第一个子元素）。四维（x/y/宽/高）由
  `spring_fast` 驱动，切换选中时重定向、可中途改选、收敛即停帧。
- **几何纯函数**：`list_selection_rect(selected, count, width)`（x=0、
  y=行下标×40、宽=列表宽、高=背景带 30）；
  `tree_selection_rect(rows, selected, row_h, width)`（选中 id → 可见行
  下标 → y=下标×行高、宽=内容宽）。越界/无选中/被折叠隐藏 → `None`，
  指示器不挂载。
- **裁剪语义**：ListView 的指示器位于滚动内容内，随滚动/回弹一起位移并
  被视口裁剪；TreeView 指示器在树容器内、宽度 = 内容宽。
- **首个目标无动画**（spring 缺省 initial = target）；元素卸载后弹簧状态
  丢弃，再次选中原地出现。
- `reduce_motion` 下直接落到新矩形。
- **在案简化**：滑动途中 hover 覆盖层可能瞬时压过指示条（行在指示器之上、
  仅悬停其它行时；Qt 无滑动无此态）；选中被折叠隐藏时指示器直接卸载
  （无退场动画）。TreeView 展开/收起导致可见行下标变化时，指示条平滑滑到
  新位置（Qt 静态带是瞬移，此为增强语义）。

## 4. 截图模式与 oracle

`gallery/src/main.rs` 在 `--screenshot` 时：

```rust
if SCREENSHOT_MODE {
    cx.set_reduce_motion(true);
}
```

效果：

- 一次性动画（TabBar 闪烁、Floating 消息）直接渲染末态；
- 循环动画（跑马灯、Spinner、不确定进度条）渲染首帧，不再随截图时刻漂移；
- 弹簧（Presence / Collapse / Progress / Indicator）直接落目标值；
- 选择器与视图指示器（T39/T40）的弹簧同样落终态：勾选满、单选孔半径终值、
  开关拇指端点、列表/树指示条落到目标矩形；
- TabBar 在 `reduce_motion` 下不绘制 `SelectionIndicator`，选中底仍由标签
  自绘——像素基线不因动效层改变。

交互模式（无 `--screenshot`）保留全部动效。`gate-perf` 的空闲 CPU 采样验证
收敛后没有残余帧：本机实测 0.0%（阈值 8%）。

## 5. 测试

```bash
cargo test -p widgets motion    # 17 个单测：状态机 / 曲线 / 弹簧收敛 / 几何 / 格式化
cargo test -p widgets selectors # 24：T39 弹簧参数 / 几何 / 拖动状态机
cargo test -p widgets listview  # 8：含 T40 指示器几何
cargo test -p widgets treeview  # 12：含 T40 指示器几何
cargo test -p widgets           # 全量回归
bash scripts/gate-perf.sh       # 空闲 CPU + 回归绊线
```

单测覆盖的是纯逻辑（状态机、插值、spring 收敛界、格式化）；gpui 动画元素
本身在 TestPlatform 下不渲染，运行时行为靠 gallery 截图/交互抽查（见 §4）。

## 6. 已知限制

- **Collapse 需要已知内容高度**：动态内容（富文本、异步加载）要先测量再把
  `content_height` 传进来；未测量前不要用 Collapse 猜。
- **Presence 必须常驻渲染**：组件被条件移除时退场动画无法播放，状态也会丢。
- **SelectionIndicator 只覆盖矩形**：标签形状非矩形（圆形 tab、箭头 tab）需要
  扩展为路径/形状插值，本批不做。
- **AnimatedNumber 的自定义内容按帧重建**：`render_with` 闭包在每帧渲染时重建
  元素，复杂子树建议内部用 `Entity` 状态，避免重复测量。
- **弹簧时长不是精确值**：`spring_settle_ms` 是收敛上界（epsilon 1e-3），
  用于超时/卸载判断，不作为视觉时长承诺。
- **T39 开关**：弹簧只驱动视觉，提交值用指针原始映射，快速甩动时拇指位置
  略滞后于判定（在案）。
- **T40 视图指示器**：首个目标无动画（spring initial = target）；滑动途中
  hover 覆盖层可能瞬时压过指示条；选中被折叠隐藏时指示器直接卸载，无退场
  动画。
- **上游缺口**：gpui-pre 0.3.14 的 div 没有 transform，Presence 只做透明度
  （缩放/位移需等上游 transform 或 layout 动画）；`with_animation` 无
  on-animation-end 回调，Presence 用“弹簧收敛上界 + 一次性定时器”卸载。


## 7. 全局动效开关与 Moments 互动动效（M14）

### 7.1 全局开关

`widgets::motion` 提供进程级开关（默认开启）：

```rust
pub fn set_enabled(enabled: bool) -> bool;       // 返回旧值
pub fn is_enabled() -> bool;
pub fn toggle_enabled() -> bool;                 // 返回新值
pub fn set_enabled_global(cx: &mut App, enabled: bool) -> bool; // 一键：库开关 + reduce_motion
pub fn enabled(cx: &App) -> bool;                // 全局开关 && !reduce_motion
```

宿主推荐调用 `set_enabled_global(&mut cx, on)`（crate 根亦导出
`widgets::set_motion_enabled_global`）：一次性同步库级开关与
`App::set_reduce_motion(!on)`，让基础控件既有的 `with_animation` /
`with_spring` 与 M14 自研节拍动效一起启停。

- `effective_ms()` 在 `enabled(cx)` 为假时返回 0；`Presence` 立即落到终态并不
  挂 spring；`SelectionIndicator` 直接绘制目标矩形；`moments` 组件的节拍
  在关闭时停机并渲染终态。
- gallery 标题栏菜单「动效」（`ACTION_MOTION`）与 Moments 页的「全局动效」
  `SwitchButton` 同步改写 `motion::set_enabled` 与 `App::set_reduce_motion`，
  因此既有控件的 `with_animation` / `with_spring` 也一起冻结/恢复；状态由
  `Gallery::motion_enabled` 统一持有。
- 启动参数 `--no-motion` 等价于从关闭态启动（同时关闭 `reduce_motion`）。
- `--screenshot` 仍只设置 `reduce_motion`；所有新组件在两种关闭源下均渲染
  确定的静态终态，回归截图不受影响。

### 7.2 Moments 组件（`widgets/src/moments.rs`）

参考 UI Moments 的互动微交互，全部自包含状态 + 交互触发的本地 `16ms`
节拍（有物理量未收敛才运行，收敛即停；无全局定时器）：

| 组件 | 交互 | 动效 | 静态终态 |
|---|---|---|---|
| `InkSwitch` | 点击切换 | 旋钮挤压弹簧 + 墨滴圆 ∩ 胶囊多边形从旋钮处晕开（`ink_clip_polygon`）+ 三枚飞溅水滴 | 开：满蓝胶囊 + 旋钮右；关：灰轨 + 旋钮左 |
| `LikeBurst` | 点击点赞 | 心形弹跳关键帧（`like_heart_scale`）+ 光环扩散 + 八向星火（`like_spark`）+ 计数弹簧 | 实心红心 + 129 |
| `CopyButton` | 点击复制 | 剪贴板缩小淡出、对勾描线揭示（`copy_check_fraction`）、文案上滑、边框/文字混色；1.6s 后自动复位 | 绿色对勾 + 「已复制」（1.6s 后回初始态） |
| `HoldConfirm` | 按住 1.1s | 填充推进（`hold_fill_ease`）、后段抖动、提前松手弹簧回退并提示；完成后收起为 50px 圆形 + 对勾揭示，1.8s 后复位 | 按住即满填充，按满 1.1s 后直接显示完成圆 |
| `RipplePad` | 点按/长按松开 | 按住种子点随蓄力放大；松手放三圈同心涟漪（`ripple_ring`，延迟 0/140/280ms） | 静态三圈底纹 + 提示文案 |
| `TideProgress` | 点击 +25%（满归零） | 液面欠阻尼弹簧 + 倾斜/振幅随速度衰减（`TidePhysics::step`）；前后双层波浪 + 水域分色百分比文本 | 水位直接落到目标比例（静态单帧波浪） |

交互细节：
- `InkSwitch` 的墨滴填充用「圆多边形 ∩ 胶囊凸多边形」做 Sutherland–Hodgman
  裁剪，不依赖 div transform / clip-path。
- `CopyButton` 的自动复位用异步定时器（点击刷新 token），不占常驻 tick。
- `RipplePad` 的按住种子与涟漪仅在节拍存在期间绘制，松手释放完即停。
- `TideProgress` 在 `level == target` 且速度归零后停拍，波浪停在当前相位；
  截图/关闭动效时相位归零，保证静态可复现。

### 7.3 基础控件接入（M14）

动效不只停留在 Moments 展示页，已接入基础控件；所有接入均**只在交互过程中
绘制**，静止/截图/reduce_motion/开关关闭时零额外像素，不破坏静态 oracle：

| 基础控件 | 接入动效 | 实现 |
|---|---|---|
| `PushButton`（Push / Suggest / Warning） | 按下水墨晕染：从指针位置扩散并裁剪在按钮圆角内（高亮色，Suggest 用白墨） | `moments::PressRipple`（`PressRippleState` 本地 16ms 节拍，0.42s 扩散） |
| `IconButton` | 同上（圆形/方形按钮按 `bg_size` 裁剪；flat 也生效） | `PressRipple` |
| `ToolButton` | 同上（工具条按钮，按圆角裁剪） | `PressRipple` |
| `FloatingButton` | 同上（圆形 FAB，白墨 α 0.32） | `PressRipple` |
| `CheckBox` | 勾选跃迁爆发：指示器外扩光环 + 四向星点 | `moments::SelectionBurstState` + `selection_burst_layer` |
| `RadioButton` | 选中跃迁爆发：同上 | `SelectionBurstState` + `selection_burst_layer` |
| `SwitchButton` | 切换墨晕：轨道内水墨从中心扩散（`clip_disc_round_rect` 裁剪到轨道圆角） | `SelectionBurstState` + `track_bloom_canvas` |

实现要点：
- 交互状态仍由各控件原有键控实体/回调承载，动效状态用独立 `use_keyed_state`
  键（`*-press-ink` / `*-burst` / `*-switch-bloom`），不改变受控 API。
- 按下坐标由覆盖层 canvas 的 prepaint bounds 换算；涟漪圆按「按下点到最远角」
  计算最大半径，结束时正好覆盖整个控件。
- 复选框/单选框/开关通过 `observe(checked, animate, cx)` 检测 false→true
  跃迁起播；`animate = motion::enabled(cx) && !disabled`。
- `PressRipple::layer` 在无脉冲时直接返回空绘制；覆盖层不参与布局，静态页面
  与 oracle 截图逐像素不变。

### 7.4 gallery 入口

- 侧边栏新增 `Moments` 页（`gallery/src/pages/moments.rs`，EXTRA 页第 34 项）。
- 单测：`cargo test -p widgets moments`（几何裁剪、缓动/关键帧端点、物理
  收敛、对勾揭示、涟漪扩散、弹簧/关键帧范围）。
