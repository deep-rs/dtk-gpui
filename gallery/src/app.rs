//! gallery app 模块。

use crate::assets::{init_ui_scale, load_sample_image};
use crate::capture::SCREENSHOT_MODE;
use crate::pages::dialog::{demo_license_info, demo_license_texts};
use crate::pages::demo_table_rows;
use crate::pages::{EFFECTS_PAGE, IMAGEVIEWER_PAGE};
use crate::prelude::*;
use std::path::PathBuf;

/// gallery 主题模式（对应 DTK DConfig `themeType`：0 跟随系统 / 1 浅色 / 2 深色）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ThemeMode {
    Light,
    Dark,
    System,
}

impl ThemeMode {
    pub(crate) fn name(self) -> &'static str {
        match self {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
            ThemeMode::System => "system",
        }
    }

    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "light" => Some(ThemeMode::Light),
            "dark" => Some(ThemeMode::Dark),
            "system" => Some(ThemeMode::System),
            _ => None,
        }
    }

    pub(crate) fn color_type(self) -> ColorType {
        match self {
            ThemeMode::Light => ColorType::Light,
            ThemeMode::Dark => ColorType::Dark,
            ThemeMode::System => {
                if crate::system_theme::prefers_dark() {
                    ColorType::Dark
                } else {
                    ColorType::Light
                }
            }
        }
    }
}

pub(crate) struct Gallery {
    pub(crate) selected: usize,
    pub(crate) handle: gpui_kit::WeakEntity<Self>,
    /// WebView 演示页实体（M6/T5，feature 门控）：惰性创建，重渲染复用——
    /// 原生视图生命周期归 DtkWebView，不能随渲染重建。
    #[cfg(feature = "webview")]
    pub(crate) webview: Option<gpui_kit::Entity<dtk_gpui::webview::DtkWebView>>,
    // gallery 窗口壳：侧边栏开合 / 标题栏菜单 / 关于弹窗
    pub(crate) sidebar_visible: bool,
    pub(crate) menu_open: bool,
    pub(crate) about_modal: bool,
    /// 标题栏「主题」子菜单当前展开的顶级项（None = 收起）。
    pub(crate) menu_submenu: Option<usize>,
    /// Window 演示页菜单的展开子菜单（演示状态，与壳层分开）。
    pub(crate) win_submenu: Option<usize>,
    pub(crate) theme_mode: ThemeMode,
    /// 全局 UI 动效开关（标题栏菜单「动效」/ Moments 页开关；同步 widgets::motion）。
    pub(crate) motion_enabled: bool,
    // 输入族状态（T11；窗口级保留实体）
    pub(crate) line_state: gpui_kit::Entity<InputState>,
    pub(crate) underline_state: gpui_kit::Entity<InputState>,
    pub(crate) password_state: gpui_kit::Entity<InputState>,
    pub(crate) password_echo: std::rc::Rc<std::cell::Cell<widgets::EchoMode>>,
    pub(crate) search_state: gpui_kit::Entity<InputState>,
    pub(crate) chooser_state: gpui_kit::Entity<InputState>,
    pub(crate) spin_state: gpui_kit::Entity<InputState>,
    // T6：四排布 demo 各自独立内核实体——同一 focus handle 挂多个编辑器时，
    // 聚焦帧多节点声明 a11y 焦点会触发 gpui「set_focus more than once」panic。
    pub(crate) spin_v_state: gpui_kit::Entity<InputState>,
    pub(crate) spin_sides_state: gpui_kit::Entity<InputState>,
    pub(crate) spin_right_state: gpui_kit::Entity<InputState>,
    pub(crate) spin_pm_state: gpui_kit::Entity<InputState>,
    pub(crate) text_state: gpui_kit::Entity<TextareaState>,
    pub(crate) slider_state: gpui_kit::Entity<SliderState>,
    pub(crate) slider_state2: gpui_kit::Entity<SliderState>,
    // 表盘（T2/A2）：Ring / Dots / Thumb / Thumb 禁用
    pub(crate) dial_ring: gpui_kit::Entity<widgets::DialState>,
    pub(crate) dial_ring_wrap: gpui_kit::Entity<widgets::DialState>,
    pub(crate) dial_dots: gpui_kit::Entity<widgets::DialState>,
    pub(crate) dial_dots_wrap: gpui_kit::Entity<widgets::DialState>,
    pub(crate) dial_thumb: gpui_kit::Entity<widgets::DialState>,
    pub(crate) dial_thumb_disabled: gpui_kit::Entity<widgets::DialState>,
    // 范围滑块（T21/B1）：basic / 气泡 / snap / 松手 snap / 无刻度 /
    // tracking 关 / 垂直（禁用共享 basic 态；各启用实例独立实体 = 独占焦点）
    pub(crate) range_basic: gpui_kit::Entity<widgets::RangeSliderState>,
    pub(crate) range_tip: gpui_kit::Entity<widgets::RangeSliderState>,
    pub(crate) range_snap: gpui_kit::Entity<widgets::RangeSliderState>,
    pub(crate) range_release: gpui_kit::Entity<widgets::RangeSliderState>,
    pub(crate) range_plain: gpui_kit::Entity<widgets::RangeSliderState>,
    pub(crate) range_notrack: gpui_kit::Entity<widgets::RangeSliderState>,
    pub(crate) range_vert: gpui_kit::Entity<widgets::RangeSliderState>,
    /// Range 页状态行（最后一次回调文本；tabw_last 同款）。
    pub(crate) range_last: Option<SharedString>,
    // 教学提示族（T23/B7）：基本/四角×4/方位/轻关闭/无尾巴/无目标/
    // 自定义内容/无动画。
    pub(crate) tip_basic: gpui_kit::Entity<widgets::TeachingTipState>,
    pub(crate) tip_corner_tl: gpui_kit::Entity<widgets::TeachingTipState>,
    pub(crate) tip_corner_tr: gpui_kit::Entity<widgets::TeachingTipState>,
    pub(crate) tip_corner_bl: gpui_kit::Entity<widgets::TeachingTipState>,
    pub(crate) tip_corner_br: gpui_kit::Entity<widgets::TeachingTipState>,
    pub(crate) tip_dir: gpui_kit::Entity<widgets::TeachingTipState>,
    pub(crate) tip_light: gpui_kit::Entity<widgets::TeachingTipState>,
    pub(crate) tip_notail: gpui_kit::Entity<widgets::TeachingTipState>,
    pub(crate) tip_notarget: gpui_kit::Entity<widgets::TeachingTipState>,
    pub(crate) tip_custom: gpui_kit::Entity<widgets::TeachingTipState>,
    pub(crate) tip_noanim: gpui_kit::Entity<widgets::TeachingTipState>,
    pub(crate) tip_last: Option<SharedString>,
    pub(crate) tour_main: gpui_kit::Entity<widgets::TourState>,
    pub(crate) tour_mask: gpui_kit::Entity<widgets::TourState>,
    pub(crate) tour_last: Option<SharedString>,
    // AudioLevelMeter（T25/B3）：单声道/立体声/属性预览三实例 + 电平源开关。
    pub(crate) audio_mono: gpui_kit::Entity<widgets::AudioMeterState>,
    // InfoBar 族（T26/B6）：8 内联实体 + Host 覆盖层。
    pub(crate) ib_info: gpui_kit::Entity<widgets::InfoBarState>,
    pub(crate) ib_success: gpui_kit::Entity<widgets::InfoBarState>,
    pub(crate) ib_warning: gpui_kit::Entity<widgets::InfoBarState>,
    pub(crate) ib_error: gpui_kit::Entity<widgets::InfoBarState>,
    pub(crate) ib_variant: gpui_kit::Entity<widgets::InfoBarState>,
    pub(crate) ib_noclose: gpui_kit::Entity<widgets::InfoBarState>,
    pub(crate) ib_narrow: gpui_kit::Entity<widgets::InfoBarState>,
    pub(crate) ib_noanim: gpui_kit::Entity<widgets::InfoBarState>,
    pub(crate) infobar_host: gpui_kit::Entity<widgets::InfoBarHostState>,
    pub(crate) infobar_last: Option<SharedString>,
    // Carousel 族（T27/B10）：自动播放/OnHover 淡入/动态页数三实例。
    pub(crate) carousel_basic: gpui_kit::Entity<widgets::CarouselState>,
    pub(crate) carousel_hover: gpui_kit::Entity<widgets::CarouselState>,
    pub(crate) carousel_dynamic: gpui_kit::Entity<widgets::CarouselState>,
    pub(crate) carousel_count: usize,
    pub(crate) carousel_last: Option<SharedString>,
    // TimerDial 族（T28/B12）：单状态实体 + 多尺寸只读渲染 + 状态行。
    pub(crate) timer_dial: gpui_kit::Entity<widgets::TimerDialState>,
    pub(crate) timer_last: Option<SharedString>,
    pub(crate) timeline_v: gpui_kit::Entity<widgets::TimelineState>,
    pub(crate) timeline_h: gpui_kit::Entity<widgets::TimelineState>,
    pub(crate) timeline_anim: gpui_kit::Entity<widgets::TimelineState>,
    pub(crate) timeline_last: Option<SharedString>,
    pub(crate) audio_stereo: gpui_kit::Entity<widgets::AudioMeterState>,
    pub(crate) audio_preview: gpui_kit::Entity<widgets::AudioMeterState>,
    pub(crate) audio_playing: bool,
    // Spectrum（T32/B18）：彩虹主表 + 单色对照两实例。
    pub(crate) spectrum: gpui_kit::Entity<widgets::SpectrumState>,
    pub(crate) spectrum_plain: gpui_kit::Entity<widgets::SpectrumState>,
    // RadialGauge（T31/B17）：单表盘 + 多环仪表。
    pub(crate) radial_gauge: gpui_kit::Entity<widgets::RadialGaugeState>,
    pub(crate) multi_gauge: gpui_kit::Entity<widgets::MultiRadialGaugeState>,
    // BorderBeam（T34/B2）：边框光束容器 + 按钮共用一份配置。
    pub(crate) border_beam: gpui_kit::Entity<widgets::BorderBeamState>,
    // Lyrics（T37/B12）：滚动歌词 + 播放位置。
    pub(crate) lyrics: gpui_kit::Entity<widgets::LyricsState>,
    pub(crate) lyrics_playing: bool,
    pub(crate) lyrics_position: i64,
    // Dock（T38/A15）：三面板停靠演示。
    pub(crate) dock: gpui_kit::Entity<widgets::DockState>,
    /// 跨进程窗口磁吸：本窗口的 DockController（host + guest 状态）。
    pub(crate) window_dock: gpui_kit::Entity<dock::DockController>,
    // 取色器族（T22/B4）：对话框/内嵌/按钮三实例。
    pub(crate) cp_dialog: gpui_kit::Entity<widgets::ColorPickerState>,
    pub(crate) cp_inline: gpui_kit::Entity<widgets::ColorPickerState>,
    pub(crate) cp_button: gpui_kit::Entity<widgets::ColorPickerState>,
    /// ColorPicker 页状态行。
    pub(crate) cp_last: Option<SharedString>,
    // 选择器受控状态（T12）
    pub(crate) switch_on: bool,
    pub(crate) check_on: bool,
    pub(crate) radio_idx: usize,
    // 组合框（T9/M14）：下拉/选中/键盘
    pub(crate) combo_state: gpui_kit::Entity<widgets::ComboBoxState>,
    // 分段控件（T10/M14）：互斥段 + 滑动高亮
    pub(crate) seg_state: gpui_kit::Entity<widgets::SegmentedControlState>,
    // 列表选中项 + 滚动列表状态（T15）
    pub(crate) list_sel: Option<usize>,
    pub(crate) list_state: gpui_kit::Entity<widgets::ListViewState>,
    // 树视图族状态（T16）
    pub(crate) tree_state: gpui_kit::Entity<widgets::TreeViewState>,
    pub(crate) header_sorts: Vec<widgets::SortIndicator>,
    // 滚动条族状态（T17）
    pub(crate) scroll_state: gpui_kit::Entity<widgets::ScrollAreaState>,
    // 告警控制状态（T19）
    pub(crate) alert_line: gpui_kit::Entity<widgets::AlertState>,
    /// 告警 demo 的独立输入态（T6 教训：一态一可见编辑器，与 line_state 分离）
    pub(crate) alert_line_state: gpui_kit::Entity<InputState>,
    pub(crate) alert_spin: gpui_kit::Entity<widgets::AlertState>,
    // 标签条 / 图片浏览器状态（T18）
    pub(crate) tabbar_state: gpui_kit::Entity<widgets::TabBarState>,
    // Fluent TabBar 九样式（T3）：每种样式独立状态，陈列互不干扰
    pub(crate) fluent_tab_states: Vec<gpui_kit::Entity<widgets::TabBarState>>,
    pub(crate) viewer_state: gpui_kit::Entity<widgets::ImageViewerState>,
    // 悬停提示状态（T20）
    pub(crate) tooltip_state: gpui_kit::Entity<widgets::ToolTipState>,
    // 浮动消息栈（T21）
    pub(crate) message_state: gpui_kit::Entity<widgets::MessageManagerState>,
    // 抽屉族（T22）：DHeaderLine 内容开关 + 各 DDrawer 变体 + 互斥组
    pub(crate) header_switch_on: bool,
    pub(crate) drawer_generic: gpui_kit::Entity<widgets::DrawerState>,
    pub(crate) drawer_switch: gpui_kit::Entity<widgets::DrawerState>,
    pub(crate) drawer_arrow: gpui_kit::Entity<widgets::DrawerState>,
    pub(crate) drawer_group_a: gpui_kit::Entity<widgets::DrawerState>,
    pub(crate) drawer_group_b: gpui_kit::Entity<widgets::DrawerState>,
    pub(crate) drawer_group: gpui_kit::Entity<widgets::DrawerGroupState>,
    // 进度特效族（T23）：水波进度（动画/冻结相位）、慧光进度、圆环点击值、跑马灯
    pub(crate) water_state: gpui_kit::Entity<widgets::WaterProgressState>,
    // LiquidGauge（T33/B14）：水波图（四形状/双层波/双色文本）。
    pub(crate) liquid_gauge: gpui_kit::Entity<widgets::LiquidGaugeState>,
    pub(crate) water_frozen: gpui_kit::Entity<widgets::WaterProgressState>,
    pub(crate) water_done: gpui_kit::Entity<widgets::WaterProgressState>,
    pub(crate) comet_state: gpui_kit::Entity<widgets::CometProgressState>,
    pub(crate) circle_value: i32,
    pub(crate) tick_playing: bool,
    pub(crate) tick_direction: TickDirection,
    // 动效语义演示（M13/T6）：presence 显隐 / collapse 展开 / 数值弹簧 / 滑动选中条
    pub(crate) motion_present: bool,
    pub(crate) motion_expanded: bool,
    pub(crate) motion_value: i32,
    pub(crate) motion_selected: usize,
    // 主窗口/标题栏（T25）：菜单、最大化/全屏、全屏自动隐藏、侧边栏、关闭演示
    pub(crate) win_menu_open: bool,
    pub(crate) win_maximized: bool,
    pub(crate) win_fullscreen: bool,
    pub(crate) win_tb_visible: bool,
    pub(crate) win_sidebar: bool,
    pub(crate) win_separator: bool,
    pub(crate) win_closed: bool,
    pub(crate) win_status: SharedString,
    // 编辑族（T24）：面包屑（可编辑 / 只读 tag 色）、快捷键录制、IPv4 四段
    pub(crate) crumb_state: gpui_kit::Entity<widgets::CrumbEditState>,
    pub(crate) crumb_tag_state: gpui_kit::Entity<widgets::CrumbEditState>,
    pub(crate) keyseq_state: gpui_kit::Entity<widgets::KeySequenceEditState>,
    pub(crate) ipv4_state: gpui_kit::Entity<widgets::Ipv4LineEditState>,
    // 关于/许可对话框（T26）：显示开关 + 许可页/选中组件（组件无状态，状态在此）
    pub(crate) about_open: bool,
    pub(crate) license_open: bool,
    pub(crate) license_detail: bool,
    pub(crate) license_selected: usize,
    pub(crate) license_info: LicenseInfo,
    pub(crate) license_texts: Vec<SharedString>,
    // MessageBox（T10）：最近点击的标准按钮（交互冒烟）
    pub(crate) msgbox_last: Option<SharedString>,
    // ContentDialog（T15）：自定义内容区输入态（一态一可见编辑器）+ 最近一次
    // 结果（交互冒烟）
    pub(crate) cd_input_state: gpui_kit::Entity<InputState>,
    pub(crate) content_dlg_last: Option<SharedString>,
    // Splitter（T11）：水平三栏 / 垂直两栏 / 折叠演示 + 最近拖动（交互冒烟）
    pub(crate) splitter_h: gpui_kit::Entity<widgets::SplitterState>,
    pub(crate) splitter_v: gpui_kit::Entity<widgets::SplitterState>,
    pub(crate) splitter_collapse: gpui_kit::Entity<widgets::SplitterState>,
    pub(crate) splitter_last: Option<SharedString>,
    // ToolBar/StatusBar（T12）：状态栏实体 + 最近工具条点击（交互冒烟）
    pub(crate) status_bar: gpui_kit::Entity<widgets::StatusBarState>,
    pub(crate) toolbar_last: Option<SharedString>,
    // TableView（T13）：主表（排序/选中/列宽）+ 宽表滚动状态 + 数据 + 交互冒烟行
    pub(crate) table_state: gpui_kit::Entity<widgets::TableViewState>,
    pub(crate) table_scroll: gpui_kit::Entity<widgets::TableViewState>,
    pub(crate) table_rows: Vec<Vec<SharedString>>,
    pub(crate) table_last: Option<SharedString>,
    // Calendar（T14）：主日历 + 范围钳制日历 + 周日首列日历 + 交互冒烟行
    pub(crate) cal_main: gpui_kit::Entity<widgets::CalendarState>,
    pub(crate) cal_range: gpui_kit::Entity<widgets::CalendarState>,
    pub(crate) cal_sunday: gpui_kit::Entity<widgets::CalendarState>,
    pub(crate) cal_last: Option<SharedString>,
    // Expander（T16）：Down 基础 / Up 方向 / 多面板 + 最近切换（交互冒烟）
    pub(crate) expander_basic: gpui_kit::Entity<widgets::ExpanderState>,
    pub(crate) expander_up: gpui_kit::Entity<widgets::ExpanderState>,
    pub(crate) expander_multi: gpui_kit::Entity<widgets::ExpanderState>,
    pub(crate) expander_last: Option<SharedString>,
    // BreadcrumbBar（T17）：路径导航 / 窄容器溢出 / 动态 setItems + 最近点击
    pub(crate) breadcrumb_nav: gpui_kit::Entity<widgets::BreadcrumbBarState>,
    pub(crate) breadcrumb_overflow: gpui_kit::Entity<widgets::BreadcrumbBarState>,
    pub(crate) breadcrumb_dynamic: gpui_kit::Entity<widgets::BreadcrumbBarState>,
    pub(crate) breadcrumb_last: Option<SharedString>,
    // NavigationView（T18）：基础导航 / 层级导航 + 最近页切换
    pub(crate) nav_basic: gpui_kit::Entity<widgets::NavigationViewState>,
    pub(crate) nav_tree: gpui_kit::Entity<widgets::NavigationViewState>,
    // T19：基础导航内容面板升级为 StackWidget（on_page_change → 滑动切换）
    pub(crate) nav_stack: gpui_kit::Entity<widgets::StackWidgetState>,
    pub(crate) nav_tree_content: SharedString,
    pub(crate) nav_last: Option<SharedString>,
    // StackWidget（T19）：水平基础（速度档/排队）/ 垂直模式 + 最近交互
    pub(crate) stack_basic: gpui_kit::Entity<widgets::StackWidgetState>,
    pub(crate) stack_vertical: gpui_kit::Entity<widgets::StackWidgetState>,
    pub(crate) stack_last: Option<SharedString>,
    // TabWidget（T20）：水平基础（中止起新）/ 垂直模式 / Fluent Pill 条 + 最近交互
    pub(crate) tabw_basic: gpui_kit::Entity<widgets::TabWidgetState>,
    pub(crate) tabw_vertical: gpui_kit::Entity<widgets::TabWidgetState>,
    pub(crate) tabw_fluent: gpui_kit::Entity<widgets::TabWidgetState>,
    pub(crate) tabw_last: Option<SharedString>,
    // 菜单页（T30）：DMenu.png 悬停描边动画 + 右键弹出菜单
    // （坐标：image/root 为 window 坐标，popup 为内容区局部坐标）
    pub(crate) menu_hovered: bool,
    pub(crate) menu_painted_once: bool,
    pub(crate) menu_popup: Option<(f64, f64)>,
    pub(crate) menu_image_origin: (f64, f64),
    pub(crate) menu_root_origin: (f64, f64),
    pub(crate) menu_root_size: (f64, f64),
    // RubberBand 页（T31）：拖拽框选（Qt QRubberBand::Rectangle）
    pub(crate) rb_dragging: bool,
    pub(crate) rb_origin: (f64, f64),
    pub(crate) rb_current: (f64, f64),
    pub(crate) rb_area_origin: (f64, f64),
    /// 当前主题是否深色（RubberBand 描边色 light accent / dark #024CCA 分流用）。
    pub(crate) dark: bool,
    // Widget 页：日历组件状态（初始 2026-11-29，与 golden 同日，不读系统时钟）。
    pub(crate) widget_calendar: gpui_kit::Entity<widgets::CalendarState>,
    // 文件对话框（T27）：真实目录列表 + 返回/前进历史 + 侧栏/视图/格式状态
    pub(crate) fd_open: bool,
    pub(crate) fd_mode: FileDialogMode,
    pub(crate) fd_view: FileViewMode,
    pub(crate) fd_home: PathBuf,
    pub(crate) fd_entries: Vec<FileEntry>,
    pub(crate) fd_sidebar: usize,
    pub(crate) fd_selected: Option<usize>,
    pub(crate) fd_hist: FileHistory,
    pub(crate) fd_filter: usize,
    pub(crate) fd_status: SharedString,
    pub(crate) fd_filename: gpui_kit::Entity<InputState>,
}

impl Gallery {
    pub(crate) fn new(
        selected: usize,
        theme_mode: ThemeMode,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) -> Self {
        init_ui_scale(window);
        let mk_input = |ph: &str, window: &mut gpui_kit::Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(ph))
        };
        let text_state = cx.new(|cx| TextareaState::new(window, cx));
        let password_state = mk_input("密码", window, cx);
        let password_echo = widgets::new_echo();
        widgets::sync_password_masked(&password_state, &password_echo, window, cx);
        let slider_state = cx.new(|_| {
            gpui_kit::component::slider::SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
        });
        let slider_state2 = cx.new(|_| {
            gpui_kit::component::slider::SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
        });
        // 表盘初始值（Ring 40 / Dots 3 / Thumb 25 / Thumb 禁用 60）
        let dial_ring = cx.new(|cx| widgets::DialState::new(cx));
        dial_ring.update(cx, |s, _| s.value = 40.0);
        let dial_ring_wrap = cx.new(|cx| widgets::DialState::new(cx));
        dial_ring_wrap.update(cx, |s, _| s.value = 0.35);
        let dial_dots = cx.new(|cx| widgets::DialState::new(cx));
        dial_dots.update(cx, |s, _| s.value = 3.0);
        // 同页第二个 Dots 表盘必须独立实体：FocusHandle 按实体唯一，
        // 两个元素共用同一 handle 会在同帧 set_focus 两次而 panic。
        let dial_dots_wrap = cx.new(|cx| widgets::DialState::new(cx));
        dial_dots_wrap.update(cx, |s, _| s.value = 3.0);
        let dial_thumb = cx.new(|cx| widgets::DialState::new(cx));
        dial_thumb.update(cx, |s, _| s.value = 25.0);
        let dial_thumb_disabled = cx.new(|cx| widgets::DialState::new(cx));
        dial_thumb_disabled.update(cx, |s, _| s.value = 60.0);
        // 取色器族（T22/B4；对话框 #0078D4、内嵌 #944E9B、按钮 #FFB900——
        // pagecolor.cpp 用法对齐）。
        let cp_dialog = cx.new(|cx| widgets::ColorPickerState::new(window, cx));
        cp_dialog.update(cx, |s, cx| {
            s.apply_color([0x00, 0x78, 0xD4, 0xFF], false, window, cx)
        });
        let cp_inline = cx.new(|cx| widgets::ColorPickerState::new(window, cx));
        let cp_button = cx.new(|cx| widgets::ColorPickerState::new(window, cx));
        cp_button.update(cx, |s, cx| {
            s.apply_color([0xFF, 0xB9, 0x00, 0xFF], false, window, cx)
        });
        // 范围滑块初值（T21/B1；set_values 换位+钳制语义）。
        let range_basic = cx.new(|cx| widgets::RangeSliderState::new(cx));
        range_basic.update(cx, |s, _| s.set_values(20, 80));
        let range_tip = cx.new(|cx| widgets::RangeSliderState::new(cx));
        range_tip.update(cx, |s, _| s.set_values(30, 70));
        let range_snap = cx.new(|cx| widgets::RangeSliderState::new(cx));
        range_snap.update(cx, |s, _| {
            s.set_values(25, 75);
            s.single_step = 5;
        });
        let range_release = cx.new(|cx| widgets::RangeSliderState::new(cx));
        range_release.update(cx, |s, _| {
            s.set_values(35, 65);
            // 松手吸附用 singleStep（刻度 7 只管显示——两套系数解耦的真值语义）。
            s.single_step = 10;
        });
        let range_plain = cx.new(|cx| widgets::RangeSliderState::new(cx));
        range_plain.update(cx, |s, _| s.set_values(10, 90));
        let range_notrack = cx.new(|cx| widgets::RangeSliderState::new(cx));
        range_notrack.update(cx, |s, _| s.set_values(10, 90));
        let range_vert = cx.new(|cx| widgets::RangeSliderState::new(cx));
        range_vert.update(cx, |s, _| s.set_values(30, 70));
        // 告警控制初值：进入 Edit 页即可对照（定时消失由按钮演示）
        let alert_line = cx.new(|_| {
            widgets::AlertState::new()
                .with_alert(true)
                .with_message("日期格式不正确，请重新输入")
        });
        let alert_spin = cx.new(|_| {
            widgets::AlertState::new()
                .with_alert(true)
                .with_message("数值超出允许范围")
        });
        // 定时器只 notify AlertState 自身；Gallery 观察后重渲染。
        cx.observe(&alert_line, |_, _, cx| cx.notify()).detach();
        cx.observe(&alert_spin, |_, _, cx| cx.notify()).detach();
        let tooltip_state = cx.new(|_| widgets::ToolTipState::new());
        cx.observe(&tooltip_state, |_, _, cx| cx.notify()).detach();
        // 教学提示族（T23/B7）：11 实体（基本/四角×4/方位/轻关闭/无尾巴/
        // 无目标/自定义内容/无动画）；on_closed 统一写 tip_last 状态行
        // （Gallery 弱句柄经 mk_tip 闭包捕获）。
        let gallery_weak = cx.entity().downgrade();
        let mut mk_tip = |name: &'static str,
                      build: &dyn Fn(&mut widgets::TeachingTipState)|
         -> gpui_kit::Entity<widgets::TeachingTipState> {
            let weak = gallery_weak.clone();
            cx.new(move |_| {
                let mut s = widgets::TeachingTipState::new();
                build(&mut s);
                s.on_closed(move |reason, _window, cx| {
                    if let Some(g) = weak.upgrade() {
                        let _ = g.update(cx, |g, cx| {
                            g.tip_last =
                                Some(format!("{name} closed → {reason:?}").into());
                            cx.notify();
                        });
                    }
                });
                s
            })
        };
        let tip_basic = mk_tip("basic", &|s| {
            s.set_title("画笔快速样式");
            s.set_subtitle(
                "按住工具栏的画笔按钮，可以在不离开画布的情况下快速切换笔刷粗细与颜色。",
            );
            s.set_action_content("了解更多");
        });
        let tip_corner_build = |s: &mut widgets::TeachingTipState| {
            s.set_title("自动换边");
            s.set_subtitle("气泡按可见面积最大的一侧展开（候选 Top/Bottom/Left/Right）。");
        };
        let tip_corner_tl = mk_tip("corner-tl", &tip_corner_build);
        let tip_corner_tr = mk_tip("corner-tr", &tip_corner_build);
        let tip_corner_bl = mk_tip("corner-bl", &tip_corner_build);
        let tip_corner_br = mk_tip("corner-br", &tip_corner_build);
        let tip_dir = mk_tip("dir", &|s| {
            s.set_title("显式方位");
            s.set_subtitle("preferred 仅把该候选排到首位；可见面积仍优先。");
        });
        let tip_light = mk_tip("light", &|s| {
            s.set_title("轻关闭");
            s.set_subtitle("点击气泡外任意位置或按 Esc 关闭；footer 关闭钮启用时 header X 隐藏。");
            s.set_action_content("了解更多");
            s.set_close_content("知道了");
            s.set_light_dismiss_enabled(true);
        });
        let tip_notail = mk_tip("notail", &|s| {
            s.set_title("无尾巴");
            s.set_subtitle("TailVisibility::Collapsed：气泡不画指向目标的三角。");
            s.set_tail_visibility(widgets::TeachingTipTailVisibility::Collapsed);
        });
        let tip_notarget = mk_tip("notarget", &|s| {
            s.set_title("无目标提示");
            s.set_subtitle("未设置目标：气泡落窗口右下角，缺省不画尾巴。");
        });
        let tip_custom = mk_tip("custom", &|s| {
            s.set_title("自定义内容");
            s.set_subtitle("content 槽接受任意元素。");
            s.set_content(Some(std::rc::Rc::new(|| {
                use gpui_kit::{div, px, rgb, IntoElement, ParentElement, Styled};
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .id("tip-custom-swatch-row")
                            .flex()
                            .gap(px(6.))
                            .child(
                                div()
                                    .w(px(20.))
                                    .h(px(20.))
                                    .rounded(px(4.))
                                    .bg(rgb(0x1F6EE7)),
                            )
                            .child(
                                div()
                                    .w(px(20.))
                                    .h(px(20.))
                                    .rounded(px(4.))
                                    .bg(rgb(0xE7A21F)),
                            )
                            .child(
                                div()
                                    .w(px(20.))
                                    .h(px(20.))
                                    .rounded(px(4.))
                                    .bg(rgb(0x3FA34D)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .child("画布主题预览（content 槽）"),
                    )
                    .into_any_element()
            })));
            s.set_action_content("应用");
        });
        let tip_noanim = mk_tip("noanim", &|s| {
            s.set_title("无动画");
            s.set_subtitle("animationEnabled = false：打开即终态。");
            s.set_animation_enabled(false);
        });
        // 漫游引导族（T24/B8）：主引导（3 步：Auto/Right/Left，步进/完成/
        // 取消路径写 tour_last 状态行）+ 轻关闭·无动画变体（2 步）。
        let mut mk_tour = |name: &'static str,
                      build: &dyn Fn(&mut widgets::TourState)|
         -> gpui_kit::Entity<widgets::TourState> {
            let weak = gallery_weak.clone();
            cx.new(move |_| {
                let mut s = widgets::TourState::new();
                build(&mut s);
                s.on_step_change({
                    let weak = weak.clone();
                    move |i, _window, cx| {
                        if let Some(g) = weak.upgrade() {
                            let _ = g.update(cx, |g, cx| {
                                g.tour_last =
                                    Some(format!("{name} step → {i}").into());
                                cx.notify();
                            });
                        }
                    }
                });
                s.on_finished({
                    let weak = weak.clone();
                    move |_window, cx| {
                        if let Some(g) = weak.upgrade() {
                            let _ = g.update(cx, |g, cx| {
                                g.tour_last = Some(format!("{name} finished").into());
                                cx.notify();
                            });
                        }
                    }
                });
                s.on_cancelled({
                    let weak = weak.clone();
                    move |_window, cx| {
                        if let Some(g) = weak.upgrade() {
                            let _ = g.update(cx, |g, cx| {
                                g.tour_last = Some(format!("{name} cancelled").into());
                                cx.notify();
                            });
                        }
                    }
                });
                s
            })
        };
        let tour_main = mk_tour("main", &|s| {
            s.add_step_to(
                "tour-target-a",
                "第一步：选择目标",
                "遮罩把「目标 A」聚光到中央，卡片按可见空间自动选边（Auto）。",
                widgets::TourStepPlacement::Auto,
            );
            s.add_step_to(
                "tour-target-b",
                "第二步：显式方位",
                "这一步 preferred Right：卡片优先落目标右侧（空间不足时对侧翻转）。",
                widgets::TourStepPlacement::Right,
            );
            s.add_step_to(
                "tour-target-c",
                "第三步：完成",
                "最后一步——「下一步」按钮变为「完成」，点击结束引导（finished）。",
                widgets::TourStepPlacement::Left,
            );
        });
        let tour_mask = mk_tour("mask", &|s| {
            s.set_close_on_mask_click(true);
            s.set_animated(false);
            s.add_step_to(
                "tour-target-b",
                "轻关闭 + 无动画",
                "点击镂空外任意位置或按 Esc 退出（cancelled）；补间关闭 → 步进即时贴位。",
                widgets::TourStepPlacement::Auto,
            );
            s.add_step_to(
                "tour-target-c",
                "变体第二步",
                "再按一次「下一步」结束（finished）；26×26 关闭钮同样走 cancelled。",
                widgets::TourStepPlacement::Bottom,
            );
        });
        cx.observe(&tour_main, |_, _, cx| cx.notify()).detach();
        cx.observe(&tour_mask, |_, _, cx| cx.notify()).detach();
        // 消息页常驻样例（与 Qt collections 的 DMessageManager 示例一致，
        // 截图可对照 oracle；临时消息由页面按钮触发）。
        let message_state = cx.new(|_| widgets::MessageManagerState::new());
        widgets::send_message(
            &message_state,
            widgets::MessageSpec::resident("磁盘中的原文件已被修改，是否重新输入？")
                .icon("dialog-warning")
                .action("重新载入"),
            cx,
        );
        cx.observe(&message_state, |_, _, cx| cx.notify()).detach();
        // 抽屉族（T22）：初次渲染不播动画；组 A 展开、组 B 收起。
        let drawer_generic = cx.new(|_| widgets::DrawerState::new());
        let drawer_switch = cx.new(|_| widgets::DrawerState::new().expanded(true));
        let drawer_arrow = cx.new(|_| widgets::DrawerState::new().expanded(true));
        let drawer_group_a = cx.new(|_| widgets::DrawerState::new().expanded(true));
        let drawer_group_b = cx.new(|_| widgets::DrawerState::new());
        let drawer_group = cx.new(|_| widgets::DrawerGroupState::new());
        widgets::add_expand(&drawer_group, &drawer_group_a, Some(0), cx);
        widgets::add_expand(&drawer_group, &drawer_group_b, Some(1), cx);
        for st in [
            &drawer_generic,
            &drawer_switch,
            &drawer_arrow,
            &drawer_group_a,
            &drawer_group_b,
        ] {
            cx.observe(st, |_, _, cx| cx.notify()).detach();
        }
        // 进度特效族（T23）：主水波 60%。**只在 Effects 页可见时运行**（见
        // `sync_effects_playing`）：33ms 定时器会驱动整个画廊 30fps 全窗重绘，
        // 长期驻留会让空闲 CPU 与弱 GPU 带宽白白消耗。第二只冻结在 183 tick
        // 相位（双波层可见，截图可复现）；第三只 100% 静态（35% 字号）。相位取
        // 33ms 的整数倍（6039 / 9009ms），与 C++ 探针的 tick 数一致（T53）。
        let water_state = if SCREENSHOT_MODE.load(std::sync::atomic::Ordering::Relaxed) {
            cx.new(|_| {
                widgets::WaterProgressState::new()
                    .with_value(60)
                    .with_elapsed_ms(3003.0)
            })
        } else {
            cx.new(|_| widgets::WaterProgressState::new().with_value(60))
        };
        cx.observe(&water_state, |_, _, cx| cx.notify()).detach();
        let water_frozen = cx.new(|_| {
            widgets::WaterProgressState::new()
                .with_value(99)
                .with_elapsed_ms(6039.0)
        });
        let water_done = cx.new(|_| {
            widgets::WaterProgressState::new()
                .with_value(100)
                .with_elapsed_ms(9009.0)
        });
        // LiquidGauge（T33/B14）：缺省 60%、相位固定在 0.25 便于截图核对。
        let liquid_gauge = cx.new(|_| widgets::LiquidGaugeState::new().with_phase(0.25));
        liquid_gauge.update(cx, |s, cx| s.set_value(60.0, cx));
        cx.observe(&liquid_gauge, |_, _, cx| cx.notify()).detach();
        // 慧光进度条：截图模式固定相位，正常模式在 Effects 页可见时播放。
        let comet_state = cx.new(|_| {
            let state = widgets::CometProgressState::new().with_value(0.62);
            if SCREENSHOT_MODE.load(std::sync::atomic::Ordering::Relaxed) {
                state.with_elapsed_ms(1600.0)
            } else {
                state
            }
        });
        cx.observe(&comet_state, |_, _, cx| cx.notify()).detach();
        // 编辑族（T24）：面包屑用 "/" 分隔（路径演示）；只读样例展示 tagColor
        // 圆点；快捷键从 Ctrl+Shift+S 起录；IPv4 预填 192.168.1.10。
        let crumb_state = cx.new(|cx| {
            widgets::CrumbEditState::new(window, cx)
                .with_crumbs(["主目录", "文档", "项目", "dtk-gpui"])
                .with_splitter("/")
                .with_placeholder("输入路径片段后回车（/ 分隔）")
        });
        let crumb_tag_state = cx.new(|cx| {
            widgets::CrumbEditState::new(window, cx)
                .with_read_only(true)
                .with_tag_crumb("Red", widgets::CrumbTagColor::Red)
                .with_tag_crumb("Green", widgets::CrumbTagColor::Green)
                .with_tag_crumb("Blue", widgets::CrumbTagColor::Blue)
                .with_tag_crumb("Dark Cyan", widgets::CrumbTagColor::DarkCyan)
        });
        let keyseq_state = cx
            .new(|cx| widgets::KeySequenceEditState::new(window, cx).with_sequence("Ctrl+Shift+S"));
        let ipv4_state = cx.new(|cx| widgets::Ipv4LineEditState::new(cx).with_text("192.168.1.10"));
        cx.observe(&crumb_state, |_, _, cx| cx.notify()).detach();
        cx.observe(&crumb_tag_state, |_, _, cx| cx.notify())
            .detach();
        cx.observe(&keyseq_state, |_, _, cx| cx.notify()).detach();
        cx.observe(&ipv4_state, |_, _, cx| cx.notify()).detach();
        // 文件对话框（T27）：真实家目录（跳过隐藏项）+ 返回/前进历史；
        // 文件名输入预填 deepin_V20.jpg（与 collections 截图一致，便于对照清除钮）。
        // T2：家目录走跨平台抽象，不再直接读 $HOME。
        // Widget 页日历：与 Calendar 页共用同一个库组件，不再在 gallery 内手绘。
        let widget_calendar = cx.new(|cx| widgets::CalendarState::new(cx));
        widget_calendar.update(cx, |c, _| {
            c.set_selected((2026, 11, 29));
        });
        cx.observe(&widget_calendar, |_, _, cx| cx.notify()).detach();
        let fd_home = widgets::platform_paths::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let fd_entries = scan_directory(&fd_home, false).unwrap_or_default();
        let fd_status = SharedString::from(format!(
            "{} · {} 项（单击选中 / 双击文件夹进入 / 双击文件选择）",
            fd_home.display(),
            fd_entries.len()
        ));
        let fd_filename = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("文件名")
                .default_value("deepin_V20.jpg")
        });
        cx.observe(&fd_filename, |_, _, cx| cx.notify()).detach();
        let alert_line_state = mk_input("日期", window, cx);
        // Splitter（T11）：尺寸总和 = 盒宽 − 柄宽 ×(n−1)；min 在模型上直接给
        // （pane1 min 80 / 折叠演示 pane0 min 60）。
        let splitter_h = cx.new(|_| {
            let mut m = widgets::SplitterModel::with_sizes(&[200.0, 150.0, 200.0]);
            m.set_pane_min(1, 80.0);
            widgets::SplitterState::new(m)
        });
        let splitter_v = cx.new(|_| {
            let mut m = widgets::SplitterModel::with_sizes(&[160.0, 160.0]);
            m.set_orientation(widgets::SplitterOrientation::Vertical);
            widgets::SplitterState::new(m)
        });
        let splitter_collapse = cx.new(|_| {
            let mut m = widgets::SplitterModel::with_sizes(&[300.0, 256.0]);
            m.set_pane_min(0, 60.0);
            widgets::SplitterState::new(m)
        });
        // ToolBar/StatusBar（T12）。
        let status_bar = cx.new(|_| widgets::StatusBarState::new());
        // TableView（T13）：主表数据（文件清单）+ 两份交互状态。
        let table_rows: Vec<Vec<SharedString>> = demo_table_rows();
        let table_state = cx.new(|_| widgets::TableViewState::default());
        let table_scroll = cx.new(|_| widgets::TableViewState::default());
        // Calendar（T14）：主 = 今日；范围 = 2026-12-01..25（跨月格禁用/翻页钉住）；
        // 周日首列 = 预设选中日。
        let cal_main = cx.new(|cx| widgets::CalendarState::new(cx));
        let cal_range = cx.new(|cx| {
            let mut s = widgets::CalendarState::new(cx);
            s.set_date_range((2026, 12, 1), (2026, 12, 25));
            s
        });
        let cal_sunday = cx.new(|cx| {
            let mut s = widgets::CalendarState::new(cx);
            s.first_day_of_week = 6;
            let _ = s.set_selected((2026, 12, 31));
            s
        });
        // Expander（T16）：Down 基础 / Up 方向 / 多面板。
        let expander_basic = cx.new(|cx| widgets::ExpanderState::new(cx));
        let expander_up = cx.new(|cx| {
            let mut s = widgets::ExpanderState::new(cx);
            s.direction = widgets::ExpandDirection::Up;
            s
        });
        let expander_multi = cx.new(|cx| widgets::ExpanderState::new(cx));
        // BreadcrumbBar（T17）：三个 demo 实体同源 7 段路径（独立实体——同一
        // FocusHandle 一帧只能一个节点 track，T14 教训）。
        let breadcrumb_nav = cx.new(|cx| widgets::BreadcrumbBarState::new(cx));
        let breadcrumb_overflow = cx.new(|cx| widgets::BreadcrumbBarState::new(cx));
        let breadcrumb_dynamic = cx.new(|cx| widgets::BreadcrumbBarState::new(cx));
        let crumb_path: Vec<SharedString> = [
            "主页", "文档", "deepin", "项目", "dtk-gpui", "widgets", "src",
        ]
        .iter()
        .map(|s| SharedString::from(*s))
        .collect();
        widgets::set_breadcrumb_bar_items(&breadcrumb_nav, crumb_path.clone(), cx);
        widgets::set_breadcrumb_bar_items(&breadcrumb_overflow, crumb_path.clone(), cx);
        widgets::set_breadcrumb_bar_items(&breadcrumb_dynamic, crumb_path, cx);
        // NavigationView（T18）：Qt addMainNavigationItem「首个顶层条目自动
        // 选中」语义 → 初始选中 id 0；层级 demo 初始展开「项目」分支。
        let nav_basic = cx.new(|_| widgets::NavigationViewState {
            main: widgets::NavPaneState { selected: Some(0), ..Default::default() },
            expanded_wide: true,
            ..Default::default()
        });
        let nav_tree = cx.new(|_| widgets::NavigationViewState {
            main: widgets::NavPaneState {
                selected: Some(0),
                expanded: {
                    let mut m = std::collections::HashSet::new();
                    // 项目 = 前序 id 0（树首项即分支；概览/文件/历史 = 1/2/3）
                    m.insert(0);
                    m
                },
                ..Default::default()
            },
            expanded_wide: true,
            ..Default::default()
        });
        // StackWidget（T19）：ExStackedWidget 缺省（水平 250ms OutCubic）；
        // 垂直 demo 初始即 setVerticalMode(true)；nav_stack 承接 NavigationView
        // demo1 的内容面板（on_page_change 联动）。
        let stack_basic = cx.new(|_| widgets::StackWidgetState::new());
        let stack_vertical = cx.new(|_| {
            let mut s = widgets::StackWidgetState::new();
            s.set_vertical_mode(true);
            s
        });
        let nav_stack = cx.new(|_| widgets::StackWidgetState::new());
        // TabWidget（T20）：ExTabWidget 缺省（水平 250ms OutCubic）；垂直
        // demo 初始即 setVerticalMode(true)；Fluent demo 用 Pill 标签条。
        let tabw_basic = cx.new(|cx| {
            widgets::TabWidgetState::with_tabs(
                vec![
                    widgets::TabItem::new("主页"),
                    widgets::TabItem::new("文档"),
                    widgets::TabItem::new("音乐"),
                    widgets::TabItem::new("图片"),
                ],
                cx,
            )
        });
        let tabw_vertical = cx.new(|cx| {
            widgets::TabWidgetState::with_tabs(
                vec![
                    widgets::TabItem::new("上升"),
                    widgets::TabItem::new("持平"),
                    widgets::TabItem::new("下降"),
                ],
                cx,
            )
        });
        tabw_vertical.update(cx, |s, cx| {
            s.set_vertical_mode(true, cx);
        });
        let tabw_fluent = cx.new(|cx| {
            widgets::TabWidgetState::with_tabs(
                vec![
                    widgets::TabItem::new("概览"),
                    widgets::TabItem::new("明细"),
                    widgets::TabItem::new("设置"),
                ],
                cx,
            )
        });
        // AudioLevelMeter（T25/B3）：三实例（mono 无标签 1 声道；preview =
        // CenterScale + 自定义刻度 + dBFS 单位 + 短刻度线，参照 ExGallery demo）。
        let audio_mono = cx.new(|_| widgets::AudioMeterState::new());
        audio_mono.update(cx, |s, cx| {
            s.set_channel_count(1, cx);
            s.set_channel_labels_visible(false, cx);
        });
        let audio_stereo = cx.new(|_| widgets::AudioMeterState::new());
        let audio_preview = cx.new(|_| widgets::AudioMeterState::new());
        audio_preview.update(cx, |s, cx| {
            s.set_scale_position(widgets::AudioMeterScalePosition::CenterScale, cx);
            s.set_scale_mode(widgets::AudioMeterScaleMode::CustomScale, cx);
            s.set_custom_scale_values(
                &[0.0, -3.0, -6.0, -12.0, -24.0, -36.0, -48.0, -60.0],
                cx,
            );
            s.set_scale_unit("dBFS", cx);
            s.set_scale_unit_visible(true, cx);
            s.set_scale_tick_marks_visible(true, cx);
        });
        for audio in [&audio_mono, &audio_stereo, &audio_preview] {
            cx.observe(audio, |_, _, cx| cx.notify()).detach();
        }
        // Spectrum（T32/B18）：主表缺省形态；对照 = 单色/无倒影/无峰值帽/32 柱。
        let spectrum = cx.new(|_| widgets::SpectrumState::new());
        let spectrum_plain = cx.new(|_| widgets::SpectrumState::new());
        spectrum_plain.update(cx, |s, cx| {
            s.set_rainbow_enabled(false, cx);
            s.set_reflection_enabled(false, cx);
            s.set_peak_cap_enabled(false, cx);
            s.set_bar_count(32, cx);
        });
        for sp in [&spectrum, &spectrum_plain] {
            cx.observe(sp, |_, _, cx| cx.notify()).detach();
        }
        // RadialGauge（T31/B17）：单表盘 65%（三色区间）+ 多环三项。
        let radial_gauge = cx.new(|_| widgets::RadialGaugeState::new());
        radial_gauge.update(cx, |s, cx| {
            s.set_value(65, cx);
            s.set_title("CPU", cx);
            s.set_unit("%", cx);
            let warning = theme::DtkColor::from_rgba8(255, 159, 45, 255).to_hsla();
            let danger = theme::DtkColor::from_rgba8(196, 43, 28, 255).to_hsla();
            s.add_range(0, 60, None, cx);
            s.add_range(60, 85, Some(warning), cx);
            s.add_range(85, 100, Some(danger), cx);
        });
        let multi_gauge = cx.new(|_| widgets::MultiRadialGaugeState::new());
        multi_gauge.update(cx, |s, cx| {
            s.add("CPU", 72.0, cx);
            s.add("内存", 48.0, cx);
            s.add("磁盘", 31.0, cx);
            // 三项名称/数值徽标错开摆放，避免同一缺省偏移互相覆盖。
            let offsets = [
                ((0.0, 0.24), (0.0, 0.40)),
                ((-0.46, 0.48), (-0.46, 0.66)),
                ((0.46, 0.48), (0.46, 0.66)),
            ];
            for (item, (title, detail)) in s.items.iter_mut().zip(offsets) {
                item.title_offset = title;
                item.detail_offset = detail;
            }
        });
        cx.observe(&radial_gauge, |_, _, cx| cx.notify()).detach();
        cx.observe(&multi_gauge, |_, _, cx| cx.notify()).detach();
        // BorderBeam（T34/B2）：Effects 页可见时由 sync_effects_playing 启停。
        let border_beam = cx.new(|_| widgets::BorderBeamState::new());
        cx.observe(&border_beam, |_, _, cx| cx.notify()).detach();
        // Lyrics（T37/B12）：演示歌词 + 520 宽布局（折行按控件宽−32）。
        let lyrics = cx.new(|_| widgets::LyricsState::new());
        lyrics.update(cx, |s, cx| {
            s.set_layout_width(520.0, cx);
            s.set_lyrics(crate::pages::DEMO_LRC, cx);
        });
        cx.observe(&lyrics, |_, _, cx| cx.notify()).detach();
        // Dock（T38/A15）：左导航 / 右属性 / 底输出。
        let dock = cx.new(|_| widgets::DockState::new());
        dock.update(cx, |s, cx| {
            s.add_panel(
                widgets::DockPanel::new("nav", "导航")
                    .area(widgets::DockArea::Left)
                    .size(160.0),
                cx,
            );
            s.add_panel(
                widgets::DockPanel::new("props", "属性")
                    .area(widgets::DockArea::Right)
                    .size(180.0),
                cx,
            );
            s.add_panel(
                widgets::DockPanel::new("out", "输出")
                    .area(widgets::DockArea::Bottom)
                    .size(120.0),
                cx,
            );
        });
        cx.observe(&dock, |_, _, cx| cx.notify()).detach();
        // InfoBar 族（T26/B6）：四级 + 变体 + 窄容器 + 无动画，初始全开
        // （动作/关闭钮点击写 infobar_last 状态行，弱句柄捕获）。
        let gallery_weak = cx.entity().downgrade();
        let mut mk_bar = |build: &dyn Fn(&mut widgets::InfoBarState, &mut gpui_kit::Context<widgets::InfoBarState>)| -> gpui_kit::Entity<widgets::InfoBarState> {
            let weak = gallery_weak.clone();
            let weak2 = gallery_weak.clone();
            cx.new(move |inner| {
                let mut s = widgets::InfoBarState::new();
                build(&mut s, inner);
                s.on_action(move |cb_cx| {
                    if let Some(g) = weak.upgrade() {
                        let _ = g.update(cb_cx, |g, cx| {
                            g.infobar_last = Some("动作按钮点击（actionTriggered）".into());
                            cx.notify();
                        });
                    }
                });
                s.on_close_click(move |cb_cx| {
                    if let Some(g) = weak2.upgrade() {
                        let _ = g.update(cb_cx, |g, cx| {
                            g.infobar_last = Some("关闭钮点击（closeButtonClicked）".into());
                            cx.notify();
                        });
                    }
                });
                s
            })
        };
        let ib_info = mk_bar(&|s, cx| {
            s.set_severity(widgets::InfoBarSeverity::Informational, cx);
            s.set_title("提示", cx);
            s.set_message("这是一条普通提示消息，标题 + 消息 + 操作按钮 + 关闭钮齐全。", cx);
            s.set_action_button_text("查看详情", cx);
        });
        let ib_success = mk_bar(&|s, cx| {
            s.set_severity(widgets::InfoBarSeverity::Success, cx);
            s.set_title("成功", cx);
            s.set_message("操作已成功完成。", cx);
            s.set_action_button_text("知道了", cx);
        });
        let ib_warning = mk_bar(&|s, cx| {
            s.set_severity(widgets::InfoBarSeverity::Warning, cx);
            s.set_title("警告", cx);
            s.set_message("磁盘空间即将耗尽，请及时清理。", cx);
            s.set_action_button_text("立即清理", cx);
        });
        let ib_error = mk_bar(&|s, cx| {
            s.set_severity(widgets::InfoBarSeverity::Error, cx);
            s.set_title("错误", cx);
            s.set_message("网络连接失败，请检查网络设置后重试。", cx);
            s.set_action_button_text("重试", cx);
        });
        let ib_variant = mk_bar(&|s, cx| {
            s.set_message("仅消息文本的轻量通知条（无标题、无图标）。", cx);
            s.set_icon_visible(false, cx);
        });
        let ib_noclose = mk_bar(&|s, cx| {
            s.set_title("不可关闭", cx);
            s.set_message("closable = false 的通知条（无关闭钮，宽度让给内容）。", cx);
            s.set_closable(false, cx);
        });
        let ib_narrow = mk_bar(&|s, cx| {
            s.set_severity(widgets::InfoBarSeverity::Success, cx);
            s.set_title("自适应布局", cx);
            s.set_message("320px 窄容器里横排放不下标题、消息与动作按钮，AdaptivePanel 自动切换为纵排并逐条换行（14/4/12 间隔 + 18 底距）。", cx);
            s.set_action_button_text("了解了", cx);
        });
        let ib_noanim = mk_bar(&|s, cx| {
            s.set_severity(widgets::InfoBarSeverity::Error, cx);
            s.set_title("无动画", cx);
            s.set_message("animationEnabled = false：打开与关闭都是直切。", cx);
            s.set_action_button_text("收到", cx);
            s.set_animation_enabled(false, cx);
        });
        for ib in [&ib_info, &ib_success, &ib_warning, &ib_error, &ib_variant, &ib_noclose, &ib_narrow, &ib_noanim] {
            ib.update(cx, |s, cx| s.open(cx));
            cx.observe(ib, |_, _, cx| cx.notify()).detach();
        }
        // Host（T26/B6）：on_shown/on_closed 写状态行（无 window 参回调）。
        let infobar_host = cx.new(|_| widgets::InfoBarHostState::new());
        // Carousel 族（T27/B10）：demo1 自动播放（1200ms 演示节奏）、demo2
        // OnHover 淡入 + 无循环 + 圆角 16、demo3 动态页数。
        let carousel_basic = cx.new(|cx| {
            let mut st = widgets::CarouselState::new(cx);
            st.set_interval(1200, cx);
            st
        });
        let carousel_hover = cx.new(|cx| {
            let mut st = widgets::CarouselState::new(cx);
            st.set_nav_trigger(widgets::CarouselNavTrigger::OnHover);
            let _ = st.set_wrap(false, cx);
            st.set_border_radius(16.0);
            st
        });
        let carousel_dynamic = cx.new(|cx| widgets::CarouselState::new(cx));
        // TimerDial（T28/B12）：缺省 60s；tick/状态变化驱动页面重渲染。
        let timer_dial = cx.new(|_| widgets::TimerDialState::new());
        cx.observe(&timer_dial, |_, _, cx| cx.notify()).detach();
        let (timeline_v, timeline_h, timeline_anim) = (
            cx.new(|_| widgets::TimelineState::new()),
            cx.new(|_| widgets::TimelineState::new()),
            cx.new(|_| widgets::TimelineState::new()),
        );
        for e in [&timeline_v, &timeline_h, &timeline_anim] {
            cx.observe(e, |_, _, cx| cx.notify()).detach();
        }
        timeline_v.update(cx, |s, _| s.events = crate::pages::timeline_page::status_events());
        timeline_h.update(cx, |s, _| {
            s.orientation = widgets::TimelineOrientation::Horizontal;
            s.events = crate::pages::timeline_page::status_events();
        });
        timeline_anim.update(cx, |s, _| s.events = crate::pages::timeline_page::anim_events());
        {
            let weak = gallery_weak.clone();
            infobar_host.update(cx, |h, _| {
                h.on_shown(move |bar, position, cx| {
                    let _ = bar;
                    if let Some(g) = weak.upgrade() {
                        let _ = g.update(cx, |g, cx| {
                            g.infobar_last = Some(format!("host shown @ {position:?}").into());
                            cx.notify();
                        });
                    }
                });
            });
            let weak = gallery_weak.clone();
            infobar_host.update(cx, |h, _| {
                h.on_closed(move |bar, position, cx| {
                    let _ = bar;
                    if let Some(g) = weak.upgrade() {
                        let _ = g.update(cx, |g, cx| {
                            g.infobar_last = Some(format!("host closed @ {position:?}").into());
                            cx.notify();
                        });
                    }
                });
            });
        }
        cx.observe(&infobar_host, |_, _, cx| cx.notify()).detach();
        // 跨进程窗口磁吸（T8）：DockWindow 标准壳 + 标题栏菜单模型迁移。
        let window_dock = cx.new(|cx| dock::DockController::new(window, cx));
        cx.observe(&window_dock, |_, _, cx| cx.notify()).detach();
        window_dock.update(cx, |d, cx| {
            d.set_kind("gallery", cx);
            d.set_min_size(420.0, 300.0, cx);
        });
        let dock_menu_weak = cx.entity().downgrade();
        let theme_weak = cx.entity().downgrade();
        window_dock.update(cx, |d, cx| {
            d.set_menu_handler(move |action, cx| {
                crate::shell::handle_dock_menu_action(dock_menu_weak.clone(), action, cx);
            });
            d.set_theme_handler(move |theme, cx| {
                if let Some(mode) = ThemeMode::from_name(theme) {
                    let _ = theme_weak.update(cx, |g, cx| g.apply_theme_mode(mode, cx));
                }
            });
            // 记录初始主题：后续吸附进来的客人会在 DockAccept 时补发同步。
            d.sync_theme(theme_mode.name(), cx);
        });
        let gallery = Self {
            selected,
            handle: cx.entity().downgrade(),
            #[cfg(feature = "webview")]
            webview: None,
            sidebar_visible: true,
            menu_open: false,
            about_modal: false,
            menu_submenu: None,
            win_submenu: None,
            theme_mode,
            motion_enabled: widgets::motion::is_enabled(),
            line_state: mk_input("普通输入", window, cx),
            underline_state: mk_input("下划线输入", window, cx),
            password_state,
            password_echo,
            search_state: mk_input("搜索", window, cx),
            chooser_state: mk_input("/path/to/file", window, cx),
            spin_state: mk_input("0", window, cx),
            spin_v_state: mk_input("0", window, cx),
            spin_sides_state: mk_input("0", window, cx),
            spin_right_state: mk_input("0", window, cx),
            spin_pm_state: mk_input("0", window, cx),
            text_state,
            slider_state,
            slider_state2,
            dial_ring,
            dial_ring_wrap,
            dial_dots,
            dial_dots_wrap,
            dial_thumb,
            dial_thumb_disabled,
            cp_dialog,
            cp_inline,
            cp_button,
            cp_last: None,
            range_basic,
            range_tip,
            range_snap,
            range_release,
            range_plain,
            range_notrack,
            range_vert,
            range_last: None,
            tip_basic,
            tip_corner_tl,
            tip_corner_tr,
            tip_corner_bl,
            tip_corner_br,
            tip_dir,
            tip_light,
            tip_notail,
            tip_notarget,
            tip_custom,
            tip_noanim,
            tip_last: None,
            tour_main,
            tour_mask,
            tour_last: None,
            switch_on: true,
            check_on: false,
            radio_idx: 0,
            combo_state: cx.new(|cx| {
                widgets::ComboBoxState::with_items(
                    vec!["选项一", "选项二", "选项三", "选项四（较长文本项）"],
                    cx,
                )
            }),
            seg_state: cx
                .new(|cx| widgets::SegmentedControlState::new(vec!["无", "手动", "自动"], cx)),
            list_sel: Some(1),
            list_state: cx.new(|_| widgets::ListViewState::default()),
            tree_state: cx.new(|_| widgets::TreeViewState {
                // 前序编号：0 新的朋友 / 1 群 / 2 Deepin 开发群 / 3 好友 /
                // 4 张三 / 5 安吉 / 6 工作 / 7 Barbara / 8 同学 / 9 Mae
                // （初始无焦点 = Inactive 组选中色，与示例 setCurrentIndex 后
                // 视图未获焦的实机态一致；点击行获焦切 Active 色）
                expanded: [3usize, 6].into_iter().collect(),
                selected: Some(5),
                focused: false,
            }),
            header_sorts: vec![
                widgets::SortIndicator::Up,
                widgets::SortIndicator::None,
                widgets::SortIndicator::Down,
                widgets::SortIndicator::None,
            ],
            scroll_state: {
                let st = cx.new(|_| widgets::ScrollAreaState::default());
                cx.observe(&st, |_, _, cx| cx.notify()).detach();
                st
            },
            alert_line,
            alert_line_state,
            alert_spin,
            tabbar_state: cx.new(|_| widgets::TabBarState::demo()),
            fluent_tab_states: widgets::TabBarStyle::ALL
                .iter()
                .map(|_| {
                    cx.new(|_| {
                        widgets::TabBarState::new(vec![
                            widgets::TabItem::new("常规"),
                            widgets::TabItem::new("文档"),
                            widgets::TabItem::new("汇总视图"),
                            widgets::TabItem::new("设置"),
                        ])
                    })
                })
                .collect(),
            viewer_state: cx.new(|_| {
                let mut state = widgets::ImageViewerState::new();
                if let Some(image) = load_sample_image() {
                    state.set_image(image);
                }
                // collections 示例：setImage 后显式 fitToWidget()。
                state.fit_to_widget();
                state
            }),
            tooltip_state,
            message_state,
            header_switch_on: true,
            drawer_generic,
            drawer_switch,
            drawer_arrow,
            drawer_group_a,
            drawer_group_b,
            drawer_group,
            water_state,
            liquid_gauge,
            water_frozen,
            water_done,
            comet_state,
            circle_value: 40,
            tick_playing: true,
            tick_direction: TickDirection::LeftToRight,
            motion_present: true,
            motion_expanded: true,
            motion_value: 40,
            motion_selected: 1,
            // 主窗口演示初值：菜单收起、普通态、侧边栏展开、分隔线显示
            win_menu_open: false,
            win_maximized: false,
            win_fullscreen: false,
            win_tb_visible: true,
            win_sidebar: true,
            win_separator: true,
            win_closed: false,
            win_status: SharedString::from("窗口状态：普通"),
            crumb_state,
            crumb_tag_state,
            keyseq_state,
            ipv4_state,
            about_open: true,
            license_open: true,
            license_detail: false,
            license_selected: 0,
            license_info: demo_license_info(),
            license_texts: demo_license_texts(),
            msgbox_last: None,
            cd_input_state: mk_input("版本说明", window, cx),
            content_dlg_last: None,
            splitter_h,
            splitter_v,
            splitter_collapse,
            splitter_last: None,
            expander_basic,
            expander_up,
            expander_multi,
            expander_last: None,
            breadcrumb_nav,
            breadcrumb_overflow,
            breadcrumb_dynamic,
            breadcrumb_last: None,
            nav_basic,
            nav_tree,
            nav_stack,
            nav_tree_content: "页 0：项目".into(),
            nav_last: None,
            stack_basic,
            stack_vertical,
            stack_last: None,
            tabw_basic,
            tabw_vertical,
            tabw_fluent,
            tabw_last: None,
            audio_mono,
            audio_stereo,
            audio_preview,
            audio_playing: true,
            spectrum,
            spectrum_plain,
            radial_gauge,
            multi_gauge,
            border_beam,
            lyrics,
            lyrics_playing: false,
            lyrics_position: 0,
            dock,
            window_dock,
            ib_info,
            ib_success,
            ib_warning,
            ib_error,
            ib_variant,
            ib_noclose,
            ib_narrow,
            ib_noanim,
            infobar_host,
            infobar_last: None,
        carousel_basic,
        carousel_hover,
        carousel_dynamic,
        timer_dial,
        timer_last: None,
        timeline_v,
        timeline_h,
        timeline_anim,
        timeline_last: None,
        carousel_count: 3,
        carousel_last: None,
            status_bar,
            toolbar_last: None,
            table_state,
            table_scroll,
            table_rows,
            table_last: None,
            cal_main,
            cal_range,
            cal_sunday,
            cal_last: None,
            menu_hovered: false,
            menu_painted_once: false,
            menu_popup: None,
            menu_image_origin: (0.0, 0.0),
            menu_root_origin: (0.0, 0.0),
            menu_root_size: (0.0, 0.0),
            rb_dragging: false,
            rb_origin: (0.0, 0.0),
            rb_current: (0.0, 0.0),
            rb_area_origin: (0.0, 0.0),
            dark: matches!(theme_mode.color_type(), ColorType::Dark),
            widget_calendar,
            fd_open: true,
            fd_mode: FileDialogMode::SaveFile,
            fd_view: FileViewMode::Icon,
            fd_hist: FileHistory::new(fd_home.clone()),
            fd_home,
            fd_entries,
            fd_sidebar: 1,
            fd_selected: None,
            fd_filter: 2,
            fd_status,
            fd_filename,
        };
        // 电平源（参照 ExGallery demo 的 45ms QTimer 公式）：仅 AudioMeter 页
        // 激活且播放中才喂正弦+伪噪声电平，离页静默不烧帧（页面门控同 GIF）。
        {
            let audio_page = crate::pages::AUDIO_METER_PAGE;
            let spectrum_page = crate::pages::SPECTRUM_PAGE;
            let lyrics_page = crate::pages::LYRICS_PAGE;
            let feed_mono = gallery.audio_mono.clone();
            let feed_stereo = gallery.audio_stereo.clone();
            let feed_preview = gallery.audio_preview.clone();
            let feed_spectrum = gallery.spectrum.clone();
            let feed_spectrum_plain = gallery.spectrum_plain.clone();
            cx.spawn(async move |this, cx| {
                let mut phase = 0.0_f64;
                let mut spectrum_frame = 0u64;
                let mut seed = 0x853C_49E6_748F_EA9B_u64;
                let mut noise = move || {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    (seed >> 11) as f64 / 9007199254740992.0
                };
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(45))
                        .await;
                    let Ok((active, spectrum_active)) = this.update(cx, |g, _| {
                        (
                            g.selected == audio_page && g.audio_playing,
                            g.selected == spectrum_page,
                        )
                    }) else {
                        continue;
                    };
                    if spectrum_active {
                        spectrum_frame += 1;
                        let chunk =
                            crate::pages::spectrum_page::spectrum_feed_chunk(spectrum_frame);
                        let _ = feed_spectrum.update(cx, |s, cx| s.push_pcm_i16(&chunk, 1, cx));
                        let _ = feed_spectrum_plain.update(cx, |s, cx| s.push_pcm_i16(&chunk, 1, cx));
                    }
                    let lyrics_active = matches!(
                        this.update(cx, |g, _| g.selected == lyrics_page && g.lyrics_playing),
                        Ok(true)
                    );
                    if lyrics_active {
                        let _ = this.update(cx, |g, cx| {
                            g.lyrics_position += 45;
                            let position = g.lyrics_position;
                            g.lyrics.update(cx, |s, cx| s.set_position(position, cx));
                        });
                    }
                    if !active {
                        continue;
                    }
                    phase += 0.16;
                    let left =
                        (-35.0 + 29.0 * (0.5 + 0.5 * phase.sin()) + noise() * 5.0)
                            .clamp(-60.0, -0.5);
                    let right = (-38.0
                        + 31.0 * (0.5 + 0.5 * (phase * 0.83 + 1.2).sin())
                        + noise() * 7.0)
                        .clamp(-60.0, -0.5);
                    let _ = feed_mono.update(cx, |s, cx| s.set_level(left, cx));
                    let _ = feed_stereo.update(cx, |s, cx| s.set_stereo_levels(left, right, cx));
                    let channels = feed_preview.update(cx, |s, _| s.channel_count);
                    let mut levels = Vec::with_capacity(channels);
                    for channel in 0..channels {
                        let offset = channel as f64 * 0.71;
                        levels.push(
                            (-40.0
                                + 34.0
                                    * (0.5
                                        + 0.5
                                            * (phase * (0.75 + channel as f64 * 0.04) + offset)
                                                .sin())
                                + noise() * 4.0)
                                .clamp(-60.0, -0.5),
                        );
                    }
                    let _ = feed_preview.update(cx, |s, cx| s.set_levels(&levels, cx));
                }
            })
            .detach();
        }
        gallery.sync_effects_playing(cx);
        gallery.sync_imageviewer_gif(cx);
        gallery
    }

    /// 切页：更新选中页并同步依赖页面可见性的状态。
    ///
    /// WebView 页的原生子视图离树后不会自动消失（gpui-webview 的 prepaint 对
    /// 隐藏实体跳过几何同步），必须显式 hide，否则它会停在旧位置盖住新页面；
    /// 切回时再 show。
    pub(crate) fn select_page(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index;
        #[cfg(feature = "webview")]
        if let Some(web) = &self.webview {
            if index == crate::pages::WEBVIEW_PAGE {
                web.read(cx).show(cx);
            } else {
                web.read(cx).hide(cx);
            }
        }
        self.sync_effects_playing(cx);
        self.sync_imageviewer_gif(cx);
        cx.notify();
    }

    /// 进度特效只在 Effects 页可见时运行。
    ///
    /// `DWaterProgress::start()` 的 33ms 循环与慧光进度条的 16ms 循环都会
    /// `cx.notify()`，gpui 随即重绘整个窗口——与当前页无关。把启停绑到页面
    /// 可见性，避免其它页空闲时仍以 30/60fps 空转（弱 GPU 上这是切页卡顿与
    /// CPU 占用的主要来源之一）。
    pub(crate) fn sync_effects_playing(&self, cx: &mut Context<Self>) {
        if SCREENSHOT_MODE.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let on_effects = self.selected == EFFECTS_PAGE;
        let water_playing = self.water_state.read(cx).is_playing();
        if on_effects && !water_playing {
            widgets::start_water_progress(&self.water_state, cx);
        } else if !on_effects && water_playing {
            widgets::stop_water_progress(&self.water_state, cx);
        }
        let comet_playing = self.comet_state.read(cx).is_playing();
        if on_effects && !comet_playing {
            widgets::start_comet_progress(&self.comet_state, cx);
        } else if !on_effects && comet_playing {
            widgets::stop_comet_progress(&self.comet_state, cx);
        }
        let liquid_playing = self.liquid_gauge.read(cx).is_running();
        if on_effects && !liquid_playing {
            widgets::set_liquid_gauge_playing(&self.liquid_gauge, true, cx);
        } else if !on_effects && liquid_playing {
            widgets::set_liquid_gauge_playing(&self.liquid_gauge, false, cx);
        }
        let beam_playing = self.border_beam.read(cx).is_running();
        if on_effects && !beam_playing {
            widgets::set_border_beam_playing(&self.border_beam, true, cx);
        } else if !on_effects && beam_playing {
            widgets::set_border_beam_playing(&self.border_beam, false, cx);
        }
    }

    /// GIF 动图只在 ImageViewer 页可见时播放（截图模式冻结，避免基线抖动）。
    pub(crate) fn sync_imageviewer_gif(&self, cx: &mut Context<Self>) {
        if SCREENSHOT_MODE.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let on_viewer = self.selected == IMAGEVIEWER_PAGE;
        widgets::sync_gif_playing(&self.viewer_state, on_viewer, cx);
    }
    ///
    /// `record` 为 true 时写入返回/前进历史（侧栏/双击进入/Home 钮）；
    /// 历史回放传 false。读目录失败只更新状态，不动列表与历史。
    pub(crate) fn fd_navigate(&mut self, path: PathBuf, record: bool, cx: &mut Context<Self>) {
        match scan_directory(&path, false) {
            Ok(entries) => {
                if record {
                    self.fd_hist.push(path.clone());
                }
                self.fd_entries = entries;
                self.fd_selected = None;
                // 目录能对应侧栏项时回填高亮（返回/前进/双击进入后仍有归属感）。
                self.fd_sidebar = FileSidebarKey::ALL
                    .iter()
                    .filter(|k| **k != FileSidebarKey::Recent)
                    .find(|k| k.resolve_path(&self.fd_home).as_deref() == Some(path.as_path()))
                    .map(|k| k.index())
                    .unwrap_or(usize::MAX);
                self.fd_status = SharedString::from(format!(
                    "{} · {} 项（单击选中 / 双击文件夹进入 / 双击文件选择）",
                    path.display(),
                    self.fd_entries.len()
                ));
                cx.notify();
            }
            Err(err) => {
                self.fd_status = SharedString::from(format!("无法打开 {}：{err}", path.display()));
                cx.notify();
            }
        }
    }

    /// 应用主题模式（浅色 / 深色 / 跟随系统），对应 DTK `themeType`。
    pub(crate) fn apply_theme_mode(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        self.theme_mode = mode;
        let color = mode.color_type();
        self.dark = matches!(color, ColorType::Dark);
        DtkTheme::set_color_type(cx, color);
        cx.notify();
    }

    /// 设置全局 UI 动效开关：同步库级开关 + gpui 的 reduce_motion（既有控件
    /// 的 with_animation / with_spring 一并冻结/恢复），并刷新窗口。
    pub(crate) fn set_motion_enabled(&mut self, on: bool, cx: &mut Context<Self>) {
        self.motion_enabled = on;
        widgets::motion::set_enabled_global(cx, on);
        cx.notify();
    }

    /// T30：关闭 DMenu 右键菜单（QMenu::aboutToHide：恢复满 alpha 描边）。
    pub(crate) fn close_menu_popup(&mut self, cx: &mut Context<Self>) {
        if self.menu_popup.take().is_some() {
            self.menu_hovered = false;
            self.menu_painted_once = true;
            cx.notify();
        }
    }
}
