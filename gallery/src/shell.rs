//! gallery 主窗口壳。
//!
//! 直接复用 widgets 库里的 DMainWindow 实现（`WindowFrame` + `Titlebar` +
//! `TitlebarMenu`），不再自己拼 gpui-kit 的 TitleBar。主题切换、关于、退出
//! 都收进标题栏菜单；侧边栏是 gallery 的页面导航。

use crate::app::{Gallery, ThemeMode};
use crate::capture::WIN_TITLE;
use crate::pages::{self, build_placeholder_page, EXTRA_PAGES, PAGES};
use crate::prelude::*;
use theme::font::DtkThemeFontExt;
use gpui_kit::div;

/// T35 字重标定：gpui（swash）无 hinting+gamma，Regular 笔画比 Qt 细一档；
/// 系统补装 Noto Sans CJK SC Medium（fonts-noto-cjk-extra）后全局 500 对齐 Qt
/// 观感（Bold 过冲，见 /tmp 标定对比）。DTK_T35_WEIGHT=normal|bold 可覆盖。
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
/// 「主题」在顶级菜单中的下标（唯一带子菜单的项）。
const SUBMENU_THEME: usize = 0;

/// 标题栏菜单（DTK 应用惯例）：主题 >（浅色 / 深色 / ✓跟随系统）、
/// ✓动效、关于、退出。
fn shell_menu_items(mode: ThemeMode, motion_enabled: bool) -> Vec<TitlebarMenuItem> {
    vec![
        TitlebarMenuItem::new("主题").children(vec![
            TitlebarMenuItem::new("浅色")
                .action(ACTION_LIGHT)
                .checked(mode == ThemeMode::Light),
            TitlebarMenuItem::new("深色")
                .action(ACTION_DARK)
                .checked(mode == ThemeMode::Dark),
            TitlebarMenuItem::new("跟随系统")
                .action(ACTION_SYSTEM)
                .checked(mode == ThemeMode::System),
        ]),
        TitlebarMenuItem::new("动效")
            .action(ACTION_MOTION)
            .checked(motion_enabled),
        TitlebarMenuItem::new("关于")
            .separator_before()
            .action(ACTION_ABOUT),
        TitlebarMenuItem::new("退出")
            .separator_before()
            .action(ACTION_QUIT),
    ]
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_is_dark();
        self.dark = dark;
        let size_mode = cx.dtk_theme().size_mode();
        let tb_h = titlebar_height_for(size_mode);
        // 最大化判定走库里的统一入口（状态位 + 几何兜底），窗口按钮的
        // 最大化/还原字形与 WindowFrame 的方角/圆角保持一致。
        let maximized = widgets::window_is_screen_filled(window, cx);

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

        // ---- 标题栏（widgets::Titlebar：DTitlebar 50/40 + 窗口三键）
        let sidebar_toggle_handle = self.handle.clone();
        let menu_handle = self.handle.clone();
        let titlebar = Titlebar::new("gallery-titlebar")
            .icon(DtkIcon::from_theme("preferences-system").size(px(
                widgets::titlebar_icon_size_for(size_mode) as f32,
            )))
            .title(WIN_TITLE)
            .sidebar_toggle(true)
            .on_sidebar_toggle(move |_, cx| {
                let _ = sidebar_toggle_handle.update(cx, |g, cx| {
                    g.sidebar_visible = !g.sidebar_visible;
                    cx.notify();
                });
            })
            .buttons(default_window_buttons(true))
            .maximized(maximized)
            .separator_visible(true)
            .sidebar_strip(sidebar_visible.then_some(200.0))
            .on_menu(move |_, cx| {
                let _ = menu_handle.update(cx, |g, cx| {
                    if !g.menu_open {
                        // 上次关闭时指针停在菜单项上会留下 hover 标志，先清掉。
                        let id: gpui_kit::ElementId = "gallery-titlebar-menu".into();
                        widgets::TitlebarMenu::reset_hover_flags(
                            &id,
                            &shell_menu_items(g.theme_mode, g.motion_enabled),
                            cx,
                        );
                    }
                    g.menu_open = !g.menu_open;
                    g.menu_submenu = None;
                    cx.notify();
                });
            })
            .on_min(|window, _| window.minimize_window())
            .on_max(|window, _| window.zoom_window())
            .on_close(|window, _| window.remove_window())
            .on_double_click(|window, _| window.zoom_window());

        let mut root = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.window().to_hsla())
            .text_color(p.text().to_hsla())
            .font_family(cx.dtk_font().effective_family())
            .font_weight(t35_weight())
            .child(titlebar)
            .child(body);

        // ---- 标题栏菜单：主题 >（浅色/深色/跟随系统）/ 关于 / 退出
        if self.menu_open {
            let items = shell_menu_items(self.theme_mode, self.motion_enabled);
            // TitlebarMenu 自己量宽；锚点 = 菜单钮左下角（右区宽 − 菜单宽）。
            let menu_width = widgets::menu_width_for_items_for(
                size_mode,
                items.iter().map(|item| (item.label().as_ref(), item.is_submenu())),
                |text| {
                    widgets::measure_text_width(
                        window,
                        text,
                        &cx.dtk_font().effective_family(),
                        widgets::MENU_FONT_SIZE,
                    )
                },
            );
            let right_width = widgets::titlebar_right_width(
                default_window_buttons(true).len(),
                widgets::window_button_size_for(size_mode),
                0.0,
            );

            let dismiss_handle = self.handle.clone();
            root = root
                .child(
                    // 点击空白处收起菜单（Qt popup 抓取鼠标的等价物）
                    div()
                        .id("gallery-menu-dismiss")
                        .absolute()
                        .inset_0()
                        .on_click(move |_, _, cx| {
                            let _ = dismiss_handle.update(cx, |g, cx| {
                                g.menu_open = false;
                                g.menu_submenu = None;
                                cx.notify();
                            });
                        }),
                )
                .child(gpui_kit::deferred(
                    div()
                        .absolute()
                        // QMenu::popup(optionButton.bottomLeft)：y = 标题栏底 − 1。
                        .top(px((tb_h - 1.0) as f32))
                        .right(px((right_width - menu_width) as f32))
                        .child(
                            TitlebarMenu::new("gallery-titlebar-menu")
                                .items(items)
                                .open_submenu(self.menu_submenu)
                                // 菜单钮在窗口右端：子菜单向左展开，避免出界。
                                .submenu_left(true)
                                .on_hover_item({
                                    let handle = self.handle.clone();
                                    move |index, _, cx| {
                                        // 悬停「主题」展开二级菜单；其余顶级项收起。
                                        let next =
                                            (index == SUBMENU_THEME).then_some(SUBMENU_THEME);
                                        let _ = handle.update(cx, |g, cx| {
                                            if g.menu_submenu != next {
                                                g.menu_submenu = next;
                                                cx.notify();
                                            }
                                        });
                                    }
                                })
                                // 指针离开「主题」与二级菜单 200ms 后自动收回
                                //（移入二级菜单时父项 leave 已被面板悬停抵消）。
                                .on_close_submenu({
                                    let handle = self.handle.clone();
                                    move |_, cx| {
                                        let _ = handle.update(cx, |g, cx| {
                                            if g.menu_submenu.take().is_some() {
                                                cx.notify();
                                            }
                                        });
                                    }
                                })
                                .on_item({
                                    let handle = self.handle.clone();
                                    move |action, _, cx| {
                                        if action == ACTION_QUIT {
                                            cx.quit();
                                            return;
                                        }
                                        let _ = handle.update(cx, |g, cx| {
                                            g.menu_open = false;
                                            g.menu_submenu = None;
                                            match action {
                                                ACTION_LIGHT => {
                                                    g.apply_theme_mode(ThemeMode::Light, cx)
                                                }
                                                ACTION_DARK => {
                                                    g.apply_theme_mode(ThemeMode::Dark, cx)
                                                }
                                                ACTION_SYSTEM => {
                                                    g.apply_theme_mode(ThemeMode::System, cx)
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
                                }),
                        ),
                ));
        }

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
            root = root.child(gpui_kit::deferred(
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

        WindowFrame::new("gallery-window", root).top_level()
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
