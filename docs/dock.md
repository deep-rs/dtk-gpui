# 跨进程窗口磁吸整合（`dock`）

`dock` crate 为所有基于 `dtk-gpui` 的桌面应用提供跨进程窗口磁吸合并：拖一个应用窗口
到另一个窗口**上/下/左/右四边外围（默认 30px 磁吸区，可按窗口配置）**，宿主在自身**外侧**
显示 30px 落点预览带；松手后只合并**客人内容区**（不含其标题栏）：宿主（A）内容尺寸与
屏幕位置保持不变、合并窗外框向外扩展，横向拼接时 A 的标题栏背景横向扩展覆盖整条顶边
（A 的图标/标题/三/X 仍锚定在 A 区域右上）；客人（B）的「三」菜单与「X」关闭按钮**浮在
B 内容右上角并默认隐藏**，鼠标移到右上角顶点时抽屉式滑出（菜单也在 B 自己窗口内展开，
不再隐藏/遮挡 B）。拖动区域间吸附缝可实时拉伸 B 区域尺寸；长按吸附缝拖出可解除吸附，
B 恢复独立窗口（含原标题栏与完整窗口尺寸）；宿主退出/被强杀时 B 自动摘出回到自己的
窗口。桌面壳可用 `DockSurface` 声明/编辑任意槽位供小组件类窗口吸入。

> 平台范围：**Linux X11 / XWayland**（应用须以 `gpui_kit::platform::linux(WindowingModes::X11)`
> 启动，与 `webview` 的硬规则一致）。原生 Wayland、macOS 不支持跨进程窗口嵌入；
> Windows 仅保留抽象后端 trait 与编译桩。后端不可用或窗口非 X11 时自动退化为普通
> 窗口（`DockController` inactive），不影响普通使用。

## 1. 结构

```
dock/src/
  protocol.rs     版本化消息（NDJSON）+ WindowMeta/MenuItem/SlotSpec/DockEdge/CloseRequest
  layout.rs       固定尺寸外扩区域树（PaneSizes/insert_edge/remove_pane/compute/seams）
  target.rs       30px 默认四边/槽位命中与策略（纯函数，支持按窗口覆盖/指针就近）
  menu.rs         MenuItem → widgets::TitlebarMenuItem + 菜单锚点几何
  backend/mod.rs  DockBackend trait（窗口 token/几何/bounds/嵌入/摘出/焦点/指针/hide-show）
  backend/x11.rs  Linux X11 实现（独立 x11rb 连接，不 fork gpui-fast）
  transport.rs    runtime 目录 Unix socket 发现/连接/NDJSON 收发（非 unix 为桩）
  manager.rs      App 全局 DockManager（传输事件循环、窗口注册表、消息路由）
  controller.rs   每窗口 DockController（内容-only 布局/bounds 锚定/预览/缝拉伸/吸附/解吸附/菜单/槽位编辑）
  ui.rs           DockWindow / DockHost / DockSurface 组件与多区域渲染
```

`dtk-gpui` facade 提供可选 feature `dock`（`pub use dock;`）；也可直接依赖 workspace
成员 `dock`。gallery 已切换到 `dock::DockWindow` 作为标准窗口壳。

## 2. 接入步骤

```rust
// Cargo.toml: dock = { path = "../dock" }  （或 dtk-gpui = { ..., features = ["dock"] }）
use gpui_kit::prelude::*;

// 1) 启动：Linux 须显式 X11 后端（XWayland 下可用）
let app = gpui_kit::platform::linux(gpui_kit::WindowingModes::X11)
    .with_assets(gpui_kit::assets::Assets);
app.run(move |cx| {
    gpui_kit::init(cx);
    dtk_gpui::theme::DtkTheme::init(cx);
    let _ = dock::init(cx); // 幂等；也可省略（首个 DockController 自动创建）

    cx.spawn(async move |cx| {
        cx.open_window(options, |window, cx| {
            // 2) 每窗口一个 DockController（保存为 root 实体字段）
            let window_dock = cx.new(|cx| dock::DockController::new(window, cx));
            cx.observe(&window_dock, |_, _, cx| cx.notify()).detach();
            window_dock.update(cx, |d, cx| {
                d.set_kind("file-manager", cx);       // 用于槽位/accept_kinds 策略
                d.set_min_size(420.0, 300.0, cx);     // 逻辑像素
                d.set_accept(dock::DockEdges::ALL, vec![]); // 允许四边（默认 ALL）
                let weak = cx.entity().downgrade();
                d.set_menu_handler(move |action, cx| {
                    // 本窗口菜单动作（标题栏点击 / 被拼接后宿主区域菜单经 IPC 回传）
                    let _ = weak.update(cx, |this, cx| { /* 处理 action */ });
                });
            });
            cx.new(|cx| MyRoot { window_dock })
        })
        .await
        .expect("open window");
    })
    .detach();
});

// 3) Root::render 里用 DockWindow 替代手拼的 WindowFrame + Titlebar：
impl Render for MyRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        dock::DockWindow::new("my-window", &self.window_dock)
            .icon(icon)
            .title("文件管理器")
            .buttons(widgets::default_window_buttons(true))
            .menu(vec![
                dock::MenuItem::new("关于").action(1),
                dock::MenuItem::new("退出").separator_before().action(2),
            ])
            .on_min(|w, _| w.minimize_window())
            .on_max(|w, _| w.zoom_window())
            .on_close(|w, _| w.remove_window())
            .overlays(optional_modal_overlay) // 可选：窗口级覆盖层
            .content(my_content)
    }
}
```

要点：

- `MyRoot` 必须 `cx.observe(&window_dock, |_, _, cx| cx.notify())`，否则 Dock 状态变化
  （预览、拼接/解吸附、菜单展开、远端菜单更新）不会触发重绘。
- 使用 `DockWindow` 时应用无需自己写 `WindowFrame`/`Titlebar`；正常态自动绘制标准
  DTK 壳（A 区域完整原标题栏，三/X 固定在 A 区域右上角），嵌入态绘制 `content`
  （+ `overlays`）并在内容右上角提供默认隐藏的浮动三/X 抽屉（悬停右上角顶点滑出，
  菜单在本窗口内展开）。`DockWindow` 自动把标题栏拖动接到
  `DockController::begin_window_drag`（四边磁吸只对库标题栏拖动的窗口生效）。
- **自定义窗口壳**：用 `DockHost::new("id", &controller).content(main)` 作为内容区，
  并调用 `controller.set_titlebar_height(h)` 告知顶栏高度（用于客人内容顶对齐与解吸附
  补回标题栏）；客人浮动三/X 与菜单由客人自己的 `DockWindow` 绘制。
- 标题栏菜单模型为 `dock::MenuItem`（支持子菜单、复选、禁用、分隔线、动作 id）。
  A 区域保留宿主自己的标题栏菜单（宿主 GPUI 内绘制，不隐藏客人）；嵌入客人右上角
  浮动抽屉里的「三」打开客人自己的菜单（在客人窗口内绘制，动作直接执行本进程
  `set_menu_handler`），「X」关闭客人窗口；菜单打开期间不再 unmap 客人，避免副窗口
  变白。
- 桌面槽位：宿主 Controller 调用
  `d.set_slots(dock::DockSurface::new().slot("clock", rect).slot_with_kinds("todo", rect, ["widget"]).into_slots(), cx)`；
  `rect` 为宿主窗口本地设备像素。小组件窗口 `set_kind("widget")` 后拖近槽位（默认 30px
  内，可按窗口配置）优先于边吸附；吸附后按槽位内缩 4px gutter 落位。槽位是宿主窗口内
  固定区域，不参与外扩拼接。多个槽位重叠时按**鼠标指针就近**选择（先指针到槽位矩形
  距离、再槽位中心距离），并用置顶高亮边框（X11 override-redirect、输入穿透）标出
  目标区域，即使被拖拽窗口覆盖也可见。
- **可配置吸附距离**：30px 是全局默认（`SnapConfig::distance`）。应用可在窗口上调用
  `DockController::set_snap_distance(logical_px, cx)` 写入 `WindowMeta::snap_distance`
  （`clear_snap_distance` 恢复默认）；命中规则为「拖拽源窗口配置优先，其次宿主窗口
  配置，最后全局默认」，四边吸附与槽位吸附都生效。`--snap-distance <px>` 是 gallery
  的演示入口。
- **桌面槽位编辑（任意区域 / 拖动缩放 / 保存锁定）**：宿主调用
  `d.set_slot_edit_enabled(true, cx)` 开启桌面编辑能力；通过
  `set_slot_save_handler(|slots, cx| ...)` 接收保存事件（应用自行持久化 `SlotSpec`
  列表）。长按已吸附的组件 3 秒（`SnapConfig::edit_hold_ms`，默认 3000ms）或长按槽位
  边框 3 秒进入编辑态（客人侧检测长按后发 `SlotEditRequest`；宿主侧槽位手势同样支持）。
  编辑态下宿主临时 unmap 已嵌入客人，渲染半透明可编辑卡片：拖动空白处绘制新区域
  （`begin_slot_draw` → `finish_slot_edit_pointer`）、拖动卡片移动
  （`begin_slot_move`）、拖动 8 向手柄缩放（`begin_slot_resize`）、点 × 删除
  （`remove_slot`，槽内有客人时先请求解吸附）、点「保存并锁定」调用
  `save_slot_layout`（退出编辑态、按最终区域尺寸 configure 并恢复客人窗口、触发保存
  回调）。锁定态（非编辑态）禁止拖动/缩放/删除与右键分离，避免误操作；再次长按组件
  3 秒或点宿主「编辑桌面布局」可重新进入编辑。编辑态中新建/移动/缩放只在松手时广播
  `WindowUpsert`；客人 X 子窗口在保存时按新槽位内缩矩形重新 configure。
- 应用菜单/模态弹层可见性：宿主菜单/客人菜单都在各自窗口内绘制，不隐藏对方窗口；
  宿主菜单面板/一级子菜单覆盖已拼接客人区域时，控制器上报各面板矩形并在重叠客人
  X 子窗口上用 XShape bounding 挖出透明洞（`set_guest_shape_holes`，支持多个洞网格
  分解），主菜单与子菜单都完整显示且客人其余区域保持可见；菜单关闭/客人解吸附时恢复
  完整形状。仅宿主 `DockWindow::overlays`
  （模态覆盖层）或桌面槽位编辑态出现时，控制器临时 `unmap` 已嵌入客人 X 子窗口，
  关闭/保存后恢复。
- 焦点：`DockWindow` 根节点捕获鼠标按下时调用 `backend.set_focus(本窗口)`；点击宿主
  内容焦点回宿主，点击嵌入客人焦点进客人。X11 焦点为 `XSetInputFocus`；输入法使用
  各进程自己的 XIM 连接（与独立窗口一致）。
- 调试：`DTK_DOCK_DEBUG=1` 时 `dock_trace!` 输出 `[dock <pid>] ...` 到 stderr（消息、
  嵌入/摘出/bounds 变更、拒绝原因等）。

## 3. 行为与边界

- **外扩拼接（固定区域尺寸）**：拖动窗口须完全位于目标窗口某边外侧，间隙
  0..=`distance * source_scale`（默认 30 逻辑像素），且投影有重叠；取最近边。命中后
  在宿主窗口**外侧**显示 30px 预览带（宿主窗口 bounds 临时向外扩 30px，预览取消/提交
  时恢复/按最终布局重设）。松手后客人窗口作为完整区域拼在宿主外侧，区域树叶子保持
  各自固定逻辑尺寸（宿主本地区域 = 宿主原窗口尺寸，客人区域 = 客人原完整窗口尺寸），
  合并窗总尺寸 = 区域树并集（左右拼接求和宽取最大高、上下拼接求和高取最大宽），不做
  内部比例分割/压缩。宿主本地区域的屏幕原点与尺寸保持不变（合并窗原点按本地区域在
  区域树中的偏移反推），可多次嵌套拼接。
- **内容-only 合并与各自三/X**：区域树中 B 的尺寸 = B 内容区尺寸（完整窗口高度减标题栏
  高度），B 的 X 子窗口直接覆盖内容区域；横向拼接时 A 标题栏背景横向扩展覆盖整条顶边，
  B 内容顶边与 A 内容顶边对齐；纵向拼接时 B 内容紧贴 A 完整窗口上下（无额外控制条）。
  A 区域保留完整原标题栏（合一标题栏：背景/标题/拖动覆盖整条顶边，右侧三/最小化/
  最大化/X 锚定合并窗最右缘，左侧图标/侧栏开关锚定 A 区域左缘）；
  B 的「三」与「X」浮在 B 内容右上角（缩小版按钮），默认隐藏，鼠标移到右上角顶点时
  滑出动画抽屉（悬停热区悬停后立即扩为抽屉宽，按钮点击稳定）；B 的菜单在 B 窗口内展开
  并直接执行本进程动作，B 的 X 关闭 B 窗口。
  宿主收到 `WindowClosed` 后移除
  区域、折叠区域树并收缩合并窗口（A 位置不变）。
- **拖动吸附边界拉伸（dock 式分栏）**：直接拖动宿主侧拼接缝命中带（横向缝在宿主本地
  区域侧整高，纵向缝在宿主可绘制侧整宽）实时移动缝两侧边界：缝两侧区域（A 与 B）
  按指针增量此消彼长（`adjust_subtree_extent`，支持嵌套/交叉轴子树），合并窗总外框
  保持不变（delta 按两侧最小尺寸双向钳制，拖超范围也不会让合并窗外扩/留空白）；拖动
  期间临时隐藏客人 X 子窗口、宿主 GPUI 实时绘制**灰度遮罩**占位分栏（不 configure
  客人/不调 EWMH/不广播 IPC，避免拖影），松手按最终尺寸 configure 并恢复客人；
  缝命中带光标为左右/上下双向拉伸箭头。长按缝 400ms 后拖出仍为解吸附。
- **提交**：`DockRequest` → 宿主 `plan_dock` 计算外扩区域与客人子窗落点 →
  `prepare_embed`（X11 直接 mapped 状态 reparent，不先 unmap，避免窗管异步 withdraw
  竞态）→ `embed`（reparent + configure + map，带 X error check）→ 更新区域树并用
  `set_window_bounds`（EWMH `_NET_MOVERESIZE_WINDOW`）把合并窗扩展到新 bounds →
  `DockAccept`/`DockCommitted`/`PaneConfigure`；guest 收 `DockAccept` 切嵌入态
  （内容-only），原窗口从窗管/任务栏退出。
- **长按解吸附**：缝的命中带与 1px 分隔线画在宿主可绘制区域（顶条带内），避免被 guest
  X 子窗口覆盖；在缝/槽位环带按下，按住 ≥400ms 进入 Armed（提起高亮），移动 ≥24px
  进入 Detaching（显示跟随指针的 ghost 矩形），松手发 `DetachRequest`（目标屏幕矩形
  按指针位置与抓取偏移计算，尺寸 = 区域完整尺寸）；guest reparent 回 root、定位到目标
  屏幕矩形（含 `_NET_MOVERESIZE_WINDOW` 请求）、map/激活并恢复自身标题栏；宿主收
  `Detached` 移除区域、折叠区域树并收缩合并窗口。`controller.detach_pane(guest, cx)`
  可供菜单/键盘快捷入口调用（目标矩形 = 该区域内容矩形向上补回标题栏高度）。
- **主题同步（可选）**：宿主调用 `controller.sync_theme("dark"|"light"|"system", cx)`
  记录当前主题并向所有已拼接/已吸附客人发 `ThemeSync`；客人通过
  `set_theme_handler(|theme, cx| ...)` 应用主题（gallery 已接入，选择主窗口菜单
  「主题」后副窗口同步切换）；客人可调用 `set_theme_sync_enabled(false)` 拒绝跟随，
  不设置 handler 也会忽略。新客人拼接完成时宿主自动补发当前主题。
- **整体窗口缩放**：宿主合并窗口被窗管/边框整体拉伸（含最大化/还原）时，
  `sync_geometry` 调 `fit_layout_to_size` 按比例缩放各区域并把残差吸收到本地区域；
  横向并排的客人共享整窗高度（本地完整高=新窗高、客人内容高=新窗高-标题栏），纵向
  堆叠的客人共享整窗宽度（两者宽=新窗宽），标题栏宽度/菜单位置/隐藏浮动按钮随新窗口
  尺寸更新，客人子窗口同步 configure，任意放大/还原都不再出现未铺满/空白条/菜单截断。
- **宿主退出/崩溃恢复**：宿主 `prepare_host_close`（标题栏关闭按钮、`on_window_should_close`）
  在宿主 X 窗口销毁前同步把客人窗口摘出回 root 并恢复完整窗口尺寸；X11 `embed` 还把
  客人加入宿主连接的 save-set，宿主进程被 `kill -9`/异常断开时 X 服务器会把客人窗口
  reparent 回 root，客人收到断连后恢复标题栏与独立窗口（不再是僵尸/消失）。
- **窗口关闭/断连**：`DockController` 释放时广播 `HostClosing`/`DetachRequest` 并
  `unregister`；对端 `WindowClosed`/断连会移除相关区域或让被嵌入 guest 恢复独立窗口。
- **平台限制**：仅 X11/XWayland；Wayland 原生无全局坐标/跨 client 嵌入；macOS 无公开
  跨进程窗口嵌入 API；Windows 未实现后端。槽位只支持窗口级桌面壳（同一进程内共享
  `DockManager` 的窗口同样走 X11 reparent；跨进程靠 Unix socket 发现）。
- **已知限制**：不保存跨重启布局；不合并 AT-SPI 树（宿主只提供区域/缝/菜单按钮的
  基础 a11y 名称）；宿主模态覆盖层/桌面槽位编辑态打开时嵌入式客人会暂时隐藏（保存后
  恢复）；中文输入法组合行为与独立窗口一致，受系统 XIM/fcitx 配置影响；外扩拼接在
  靠近屏幕边缘的一侧可能使合并窗口部分超出屏幕；合并窗手动 WM 缩放后的区域再布局未做。

## 4. 验收

```bash
cargo test -p dock                         # 全部 dock 单测（core/transport/ui/flow/menu/slots/x11）
cargo test -p dock --test x11_backend      # 有 X11 时跑真实嵌入/摘出往返
cargo test -p gallery                      # gallery 单测
cargo run -p gallery -- --smoke            # X11 窗口创建 + 渲染冒烟
bash scripts/gate-all.sh --skip-release    # 全量门禁
```

实机双进程（X11）：

```bash
cargo run -p gallery -- --page Button &    # 宿主 A
cargo run -p gallery -- --page Edit &      # 客人 B（含输入框）
# 拖 B 标题栏到 A 四边外围 30px 内：A 外侧临时扩出 30px 蓝色预览带 →
# 松手拼接（A 尺寸/位置不变，合并窗向外扩展；B 区域顶部只有三+X，内容在条下方）→
# 鼠标移到 B 内容右上角顶点：B 的浮动三/X 抽屉滑出；点三在 B 内展开菜单（不隐藏 B）→
# 点击 B 浮动 X 关闭 B，宿主收缩回 A 原尺寸 →
# 拖动 A/B 缝可实时拉伸 B 区域宽度 → 长按缝 400ms 提起拖出 → B 恢复独立窗口与标题栏。
```

桌面场景（任意区域 + 编辑态 + 保存锁定）：

```bash
# 桌面宿主（默认 3 个区域；DTK_DESKTOP_LAYOUT 指定持久化 JSON 路径）
DTK_DESKTOP_LAYOUT=/tmp/desktop-slots.json cargo run -p gallery -- --desktop &
# 小组件进程（--snap-distance 自定义该组件吸附阈值；不传时按组件类型默认）
cargo run -p gallery -- --widget clock --snap-distance 100 &
# 拖小组件到桌面区域上吸附（区域高亮预览，松手后按槽位内缩落位）
# 长按已吸附组件 3 秒（或点桌面「编辑桌面布局」）进入编辑态：
#   拖动空白处新建任意矩形区域、拖动区域移动、拖 8 向手柄缩放、点 × 删除
# 点「保存并锁定」→ 退出编辑态、客人按新区域尺寸恢复、布局写入 JSON；
# 重启桌面进程后自动加载保存的 4 个区域。
```

验证记录与截图见 `.relay/notes/dock-e2e.md`。
