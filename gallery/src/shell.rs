//! gallery 主窗口壳。
//!
//! 直接复用库里的 DTK 窗口壳与跨进程 Dock 机制：`dock::DockWindow`（内部组合
//! `widgets::WindowFrame` + `Titlebar` + `DockHost` 布局/预览/缝/菜单迁移）。
//! 主题切换、关于、退出放进标题栏菜单模型（`dock::MenuItem`），吸附到其他窗口
//! 后菜单按钮自动迁移到宿主标题栏。

use crate::app::{Gallery, ThemeMode};
use crate::capture::WIN_TITLE;
use crate::pages::{self, build_placeholder_page, EXTRA_PAGES, PAGES};
use crate::prelude::*;
use gpui_kit::div;

/// T35 字重标定（沿用旧壳）：Noto Sans CJK SC Medium 500 对齐 Qt 观感。
fn t35_weight() -> gpui_kit::FontWeight {
    match std::env::var("DTK_T35_WEIGHT").as_deref() {
        Ok("normal") => gpui_kit::FontWeight::NORMAL,
        Ok("bold") => gpui_kit::FontWeight::BOLD,
        _ => gpui_kit::FontWeight::MEDIUM,
    }
}

/// 菜单动作 id（与菜单位置解耦；子菜单项必须显式设置）。
const ACTION_LIGHT: usize = 10;
const ACTION_DARK: usize = 11;
const ACTION_SYSTEM: usize = 12;
const ACTION_MOTION: usize = 13;
const ACTION_ABOUT: usize = 20;
const ACTION_QUIT: usize = 21;

/// 标题栏菜单模型（DTK 应用惯例）：主题 >（浅色 / 深色 / ✓跟随系统）、
/// ✓动效、关于、退出。串行化为 `dock::MenuItem` 随窗口元数据广播，吸附后由
/// 宿主标题栏渲染并把动作经 IPC 回传本进程执行。
fn shell_menu_model(mode: ThemeMode, motion_enabled: bool) -> Vec<dock::MenuItem> {
    vec![
        dock::MenuItem::new("主题").children(vec![
            dock::MenuItem::new("浅色")
                .action(ACTION_LIGHT)
                .checked(mode == ThemeMode::Light),
            dock::MenuItem::new("深色")
                .action(ACTION_DARK)
                .checked(mode == ThemeMode::Dark),
            dock::MenuItem::new("跟随系统")
                .action(ACTION_SYSTEM)
                .checked(mode == ThemeMode::System),
        ]),
        dock::MenuItem::new("动效")
            .action(ACTION_MOTION)
            .checked(motion_enabled),
        dock::MenuItem::new("关于")
            .separator_before()
            .action(ACTION_ABOUT),
        dock::MenuItem::new("退出")
            .separator_before()
            .action(ACTION_QUIT),
    ]
}

/// Dock 菜单动作处理（宿主标题栏点击本窗口菜单、或本窗口吸附后被宿主
/// 点击后经 IPC 回传都在这里执行）。
pub(crate) fn handle_dock_menu_action(
    weak: gpui_kit::WeakEntity<Gallery>,
    action: usize,
    cx: &mut gpui_kit::App,
) {
    if action == ACTION_QUIT {
        cx.quit();
        return;
    }
    let _ = weak.update(cx, |g, cx| {
        let dock = g.window_dock.clone();
        let sync_theme = |mode: ThemeMode, cx: &mut gpui_kit::Context<Gallery>| {
            let dock = dock.clone();
            let name = mode.name();
            // 菜单 handler 由 DockController 更新栈内触发，不能重入 update 同一个
            // controller；延迟到本帧末尾再广播主题同步。
            cx.defer(move |cx| {
                dock.update(cx, |d, cx| d.sync_theme(name, cx));
            });
        };
        match action {
            ACTION_LIGHT => {
                g.apply_theme_mode(ThemeMode::Light, cx);
                sync_theme(ThemeMode::Light, cx);
            }
            ACTION_DARK => {
                g.apply_theme_mode(ThemeMode::Dark, cx);
                sync_theme(ThemeMode::Dark, cx);
            }
            ACTION_SYSTEM => {
                g.apply_theme_mode(ThemeMode::System, cx);
                sync_theme(ThemeMode::System, cx);
            }
            ACTION_MOTION => {
                let on = !g.motion_enabled;
                g.set_motion_enabled(on, cx);
            }
            ACTION_ABOUT => {
                g.about_modal = true;
                cx.notify();
            }
            _ => cx.notify(),
        }
    });
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_is_dark();
        self.dark = dark;

        // ---- 侧边导航：DTK 列表选中条（Highlight 圆角底 + HighlightedText）
        let sidebar_visible = self.sidebar_visible;
        let sel = self.selected;
        let nav_handle = self.handle.clone();
        let sidebar = div()
            .id("gallery-sidebar")
            .flex()
            .flex_col()
            .w(px(200.))
            .flex_shrink_0()
            .h_full()
            .min_h_0()
            .overflow_y_scroll()
            .py(px(6.))
            // DMainWindow 的侧边栏背景 = DBlurEffectWidget；无模糊合成器时回退
            // #D2D2D2/#202020（与标题栏侧栏条带同源）。
            .bg(widgets::titlebar_sidebar_strip_color(&p).to_hsla())
            .children(
                PAGES
                    .iter()
                    .chain(EXTRA_PAGES.iter())
                    .enumerate()
                    .map(|(i, name)| {
                        let is_sel = i == sel;
                        let name = *name;
                        // M6/T5：WebView 页 feature 门控——无 feature 时侧边栏灰置
                        // （不可点击），内容区路由到灰置说明页。
                        let gated = !pages::WEBVIEW_ENABLED && name == "WebView";
                        let h = nav_handle.clone();
                        div()
                            .id(SharedString::from(format!("page-{name}")))
                            .flex()
                            .items_center()
                            .flex_shrink_0()
                            .h(px(36.))
                            .px(px(12.))
                            .mx(px(8.))
                            .mb(px(2.))
                            .rounded(px(6.))
                            .text_size(px(14.))
                            .bg(if is_sel {
                                p.highlight().to_hsla()
                            } else {
                                gpui_kit::transparent_black()
                            })
                            .when(gated, |d| {
                                d.cursor_default()
                                    .text_color(p.text_tips().to_hsla())
                            })
                            .when(!gated, |d| {
                                d.cursor_pointer()
                                    .text_color(if is_sel {
                                        p.highlighted_text().to_hsla()
                                    } else {
                                        p.text().to_hsla()
                                    })
                                    .hover(|s| s.bg(p.item_background().to_hsla()))
                                    .on_click(move |_, _, cx| {
                                        let _ = h.update(cx, |g, cx| {
                                            g.select_page(i, cx);
                                        });
                                    })
                            })
                            .child(name)
                    }),
            );

        // ---- 内容区：按 sel 路由到对应组件页
        let page = build_page(self, sel, window, cx, &p);

        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_row()
            .when(sidebar_visible, |d| {
                d.child(sidebar).child(
                    div()
                        .w(px(1.))
                        .flex_shrink_0()
                        .bg(widgets::fg_overlay(&p, 0.10).to_hsla()),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(page),
            );

        // ---- 标题栏回调（菜单/菜单按钮由 dock::DockWindow 管理与迁移）
        let sidebar_toggle_handle = self.handle.clone();
        let menu = shell_menu_model(self.theme_mode, self.motion_enabled);
        let mut dock_window = dock::DockWindow::new("gallery-window", &self.window_dock)
            .icon(DtkIcon::from_theme("preferences-system").size(px(
                widgets::titlebar_icon_size_for(cx.dtk_theme().size_mode()) as f32,
            )))
            .title(WIN_TITLE)
            .sidebar_toggle(sidebar_visible)
            .on_sidebar_toggle(move |_, cx| {
                let _ = sidebar_toggle_handle.update(cx, |g, cx| {
                    g.sidebar_visible = !g.sidebar_visible;
                    cx.notify();
                });
            })
            .buttons(default_window_buttons(true))
            .font_weight(t35_weight())
            .menu(menu)
            .sidebar_strip(sidebar_visible.then_some(200.0))
            .on_min(|window, _| window.minimize_window())
            .on_max(|window, _| window.zoom_window())
            .on_close(|window, _| window.remove_window())
            .on_double_click(|window, _| window.zoom_window())
            .content(body);

        // ---- 关于弹窗（菜单「关于」）：DAboutDialog 居中 + 半透明遮罩
        if self.about_modal {
            let close_handle = self.handle.clone();
            let dialog = AboutDialog::new("gallery-about")
                .title("关于 dtk-gpui gallery")
                .product_icon(DtkIcon::from_theme("preferences-system").size(px(128.)))
                .product_name("dtk-gpui gallery")
                .version(env!("CARGO_PKG_VERSION"))
                .description(
                    "基于 GPUI 的 DTK 控件库陈列应用：逐页对照 Qt collections 示例，\
                     覆盖 theme / icons / widgets 三层，并提供截图回归入口。",
                )
                .website_name("deepin.org")
                .website_link("https://www.deepin.org/")
                .license("本程序遵循 GPL-3.0-or-later 授权协议发布。")
                .on_close(move |_, _, cx| {
                    let _ = close_handle.update(cx, |g, cx| {
                        g.about_modal = false;
                        cx.notify();
                    });
                });
            dock_window = dock_window.overlays(gpui_kit::deferred(
                div()
                    .id("gallery-about-overlay")
                    .absolute()
                    .inset_0()
                    .bg(gpui_kit::rgba(0x0000_004D))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(dialog),
            ));
        }

        dock_window.into_any_element()
    }
}

/// 页面路由：一页一组件模块。
fn build_page(
    g: &mut Gallery,
    sel: usize,
    window: &mut Window,
    cx: &mut Context<Gallery>,
    p: &theme::Palette,
) -> gpui_kit::AnyElement {
    if sel == 0 {
        pages::build_buttons_page(p)
    } else if sel == 1 {
        pages::build_edit_page(g, window, cx, p)
    } else if sel == 2 {
        pages::build_selectors_page(g, cx, p)
    } else if sel == 3 {
        pages::build_menu_page(g, p)
    } else if sel == 4 {
        pages::build_listview_page(g, p)
    } else if sel == 5 {
        pages::build_window_page(g, window, cx, p)
    } else if sel == 6 {
        pages::build_tooltip_page(g, p)
    } else if sel == 7 {
        pages::build_spinner_page(p)
    } else if sel == 8 {
        pages::build_dialog_page(g, window, cx, p)
    } else if sel == 9 {
        pages::build_progress_page(p)
    } else if sel == 10 {
        pages::build_layout_page(p)
    } else if sel == 11 {
        pages::build_scrollbar_page(g, p)
    } else if sel == 12 {
        pages::build_rubberband_page(g, p)
    } else if sel == 13 {
        pages::build_widget_page(g, p)
    } else if sel == 14 {
        pages::build_lcdnumber_page(p)
    } else if sel == 15 {
        pages::build_imageviewer_page(g, p)
    } else if sel == PAGES.len() {
        pages::build_icons_page(p)
    } else if sel == PAGES.len() + 1 {
        pages::build_tree_page(g, p)
    } else if sel == PAGES.len() + 2 {
        pages::build_tabbar_page(g, p)
    } else if sel == PAGES.len() + 3 {
        pages::build_message_page(g, cx, p)
    } else if sel == PAGES.len() + 4 {
        pages::build_drawer_page(g, cx, p)
    } else if sel == PAGES.len() + 5 {
        pages::build_effects_page(g, window, cx, p)
    } else if sel == PAGES.len() + 6 {
        pages::build_edits_page(g, cx, p)
    } else if sel == PAGES.len() + 7 {
        pages::build_filedialog_page(g, p)
    } else if sel == PAGES.len() + 8 {
        pages::build_sizemode_page(g, window, cx, p)
    } else if sel == pages::WEBVIEW_PAGE {
        pages::build_webview_page_or_notice(g, window, cx, p)
    } else if sel == PAGES.len() + 10 {
        pages::build_dial_page(g, p)
    } else if sel == PAGES.len() + 11 {
        pages::build_splitter_page(g, p)
    } else if sel == PAGES.len() + 12 {
        pages::build_toolbar_page(g, p)
    } else if sel == PAGES.len() + 13 {
        pages::build_tableview_page(g, p)
    } else if sel == PAGES.len() + 14 {
        pages::build_calendar_page(g, p)
    } else if sel == PAGES.len() + 15 {
        pages::build_expander_page(g, p)
    } else if sel == PAGES.len() + 16 {
        pages::build_breadcrumb_page(g, p)
    } else if sel == PAGES.len() + 17 {
        pages::build_navigation_page(g, p)
    } else if sel == PAGES.len() + 18 {
        pages::build_stack_page(g, p)
    } else if sel == PAGES.len() + 19 {
        pages::build_tabwidget_page(g, p)
    } else if sel == PAGES.len() + 20 {
        pages::build_range_slider_page(g, p)
    } else if sel == PAGES.len() + 21 {
        pages::build_colorpicker_page(g, cx, p)
    } else if sel == PAGES.len() + 22 {
        pages::build_teachingtip_page(g, p)
    } else if sel == PAGES.len() + 23 {
        pages::build_tour_page(g, p)
    } else if sel == PAGES.len() + 24 {
        pages::build_audio_meter_page(g, p)
    } else if sel == PAGES.len() + 25 {
        pages::build_infobar_page(g, cx, p)
    } else if sel == PAGES.len() + 26 {
        pages::build_carousel_page(g, p)
    } else if sel == pages::TIMERDIAL_PAGE {
        pages::build_timerdial_page(g, cx, p)
    } else if sel == pages::TIMELINE_PAGE {
        pages::build_timeline_page(g, cx, p)
    } else if sel == pages::SPECTRUM_PAGE {
        pages::build_spectrum_page(g, p)
    } else if sel == pages::RADIAL_GAUGE_PAGE {
        pages::build_radialgauge_page(g, p)
    } else if sel == pages::LYRICS_PAGE {
        pages::build_lyrics_page(g, p)
    } else if sel == pages::DOCK_PAGE {
        pages::build_dock_page(g, p)
    } else if sel == pages::MOMENTS_PAGE {
        pages::build_moments_page(g, window, cx, p)
    } else {
        build_placeholder_page(sel, p)
    }
}
