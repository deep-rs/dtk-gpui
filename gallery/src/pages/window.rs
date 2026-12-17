//! window 页（控件陈列）。

use crate::prelude::*;
use crate::app::Gallery;
use crate::assets::{ui_scale, load_scaled_picture_smooth};

/// titlebar2 的背景图：550×70 从 (-10,-5) 铺在 530×50 的标题栏后。
/// 本仓自绘的 1098×140 极光半透明渐变条（对应 collections 的 background.png
/// 语义，object-fit cover）。
fn movie_titlebar_background(dark: bool) -> Arc<gpui_kit::RenderImage> {
    use std::sync::OnceLock;
    static IMAGES: OnceLock<[Arc<gpui_kit::RenderImage>; 2]> = OnceLock::new();
    // QLabel 550×70 setScaledContents：源 1098×140 → 2:1 平滑缩放。T54 已证明
    // Qt SmoothTransformation = Hamming 窗 sinc（此处 2:1 近似 2×2 box），且透明
    // 图必须先合成到页面底色再重采样。
    let bg = |dark: bool| if dark { [0x25, 0x25, 0x25] } else { [0xF8, 0xF8, 0xF8] };
    IMAGES.get_or_init(|| {
        [
            load_scaled_picture_smooth(
                include_bytes!("../../assets/movie-background.png"),
                550.0,
                70.0,
                bg(false),
                "movie-background.png",
            ),
            load_scaled_picture_smooth(
                include_bytes!("../../assets/movie-background.png"),
                550.0,
                70.0,
                bg(true),
                "movie-background.png",
            ),
        ]
    })[usize::from(dark)]
    .clone()
}

/// collections 的 `QIcon::fromTheme(name)`：Qt 走 XDG 图标主题引擎，**不是** DTK 的
/// DCI 优先查找链。T55 探针：bloom/apps/32/preferences-system.svg 栅格化到 32 与
/// golden 逐像素 mean 2.3，而 DCI（bloom 96→32 层）mean 62（齿轮细节/色阶不同）。
fn xdg_theme_icon(name: &str, size: f64, dark: bool) -> gpui_kit::AnyElement {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static IMGS: OnceLock<Mutex<HashMap<(String, u32), Option<Arc<gpui_kit::RenderImage>>>>> =
        OnceLock::new();
    let target = ((size * ui_scale()).round() as u32).max(1);
    let theme = icons::lookup::icon_theme_name(dark);
    let map = IMGS.get_or_init(|| Mutex::new(HashMap::new()));
    let image = map
        .lock()
        .unwrap()
        .entry((format!("{theme}/{name}"), target))
        .or_insert_with(|| {
            let path = icons::lookup::find_xdg_icon(name, theme, size.round() as u32)?;
            let bytes = std::fs::read(path).ok()?;
            icons::render::rasterize_svg(&bytes, None, target).map(|frame| {
                Arc::new(gpui_kit::RenderImage::new(vec![
                    icons::render::to_gpui_frame(frame),
                ]))
            })
        })
        .clone();
    match image {
        Some(img) => gpui_kit::img(img)
            .w(px(size as f32))
            .h(px(size as f32))
            .into_any_element(),
        None => DtkIcon::from_theme(name)
            .size(px(size as f32))
            .into_any_element(),
    }
}

/// titlebar2 图标 `movie-logo.svg`（本仓自绘 130×131 Aurora 播放标识：
/// 深空底 + 极光环 + 渐变播放三角）。
fn movie_logo(size: f64) -> gpui_kit::AnyElement {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    // T35：按实际显示尺寸栅格化（原固定 128px 再 GPU 缩小会锯齿），按尺寸缓存
    static IMGS: OnceLock<Mutex<HashMap<u32, Option<Arc<gpui_kit::RenderImage>>>>> = OnceLock::new();
    let target = ((size * ui_scale()).round() as u32).max(1);
    let map = IMGS.get_or_init(|| Mutex::new(HashMap::new()));
    let image = map
        .lock()
        .unwrap()
        .entry(target)
        .or_insert_with(|| {
            let bytes = include_bytes!("../../assets/movie-logo.svg");
            icons::render::rasterize_svg(bytes, None, target).map(|frame| {
                Arc::new(gpui_kit::RenderImage::new(vec![
                    icons::render::to_gpui_frame(frame),
                ]))
            })
        })
        .clone();
    match image {
        Some(image) => gpui_kit::img(image.clone())
            .w(px(size as f32))
            .h(px(size as f32))
            .object_fit(gpui_kit::ObjectFit::Contain)
            .into_any_element(),
        None => gpui_kit::div()
            .w(px(size as f32))
            .h(px(size as f32))
            .into_any_element(),
    }
}

/// Window 演示页的 DTitlebarMenu 项表（主题含一级子菜单，用于演示库能力）。
fn demo_menu_items() -> Vec<TitlebarMenuItem> {
    vec![
        TitlebarMenuItem::new("dfm-settings"),
        TitlebarMenuItem::new("dt-settings"),
        TitlebarMenuItem::new("testPrinter"),
        TitlebarMenuItem::new("SizeMode/Normal"),
        TitlebarMenuItem::new("sub-menu").submenu(),
        TitlebarMenuItem::new("主题").children(vec![
            TitlebarMenuItem::new("浅色").action(100),
            TitlebarMenuItem::new("深色").action(101),
            TitlebarMenuItem::new("跟随系统").action(102).checked(true),
        ]),
        TitlebarMenuItem::new("关于").separator_before(),
        TitlebarMenuItem::new("退出").separator_before(),
    ]
}

/// Window 页：DTitleBar 四种样式 + DMainWindow 窗口壳（T25）。
///
/// 对照 Qt collections 的 Window 页（golden/05-Window.png）：标题栏样式区
/// 是 530×50 的独立标题栏（上圆角 18 + 1px FrameBorder，ExampTitlebar 画法）
/// 四只；下方 DMainWindow 用实时窗口演示：12px 圆角窗口壳 + 客户端阴影、
/// 标题栏菜单、窗口三键（hover/press）、侧边栏开合、全屏自动隐藏标题栏。
pub(crate) fn build_window_page(
    g: &mut Gallery,
    _window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
    p: &theme::Palette,
) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};

    let handle = g.handle.clone();
    let size_mode = cx.dtk_theme().size_mode();
    let tb_h = titlebar_height_for(size_mode);
    let maximized = g.win_maximized;
    let fullscreen = g.win_fullscreen;
    let expanded = maximized || fullscreen;
    let sidebar_open = g.win_sidebar && !g.win_closed;
    let titlebar_shown = !g.win_closed && (!fullscreen || g.win_tb_visible);
    let menu_open = g.win_menu_open && titlebar_shown;

    // ---- 标题栏样式区（collections 的 ExampTitlebar：530×50）
    // 图标尺寸随尺寸模式：紧凑 24 / 普通 32（dtitlebar.cpp DefaultIconHeight）
    let titlebar_icon = widgets::titlebar_icon_size_for(size_mode);
    let dark_theme = p.color_type == ColorType::Dark;
    // collections 用 QIcon::fromTheme（XDG 图标引擎），不是 DTK DCI 链（T55 探针）。
    let app_icon = || xdg_theme_icon("preferences-system", titlebar_icon, dark_theme);
    let opaque = |id: &'static str, buttons: Vec<WindowButton>| {
        div().w(px(530.)).child(
            Titlebar::new(id)
                .icon(app_icon())
                .buttons(buttons)
                .framed(true),
        )
    };
    let bar1 = opaque("win-style-1", default_window_buttons(true));
    let bar3 = opaque("win-style-3", default_window_buttons(false));
    let bar4 = opaque("win-style-4", default_window_buttons(false));

    // 变体 2：透明标题栏 + 背景（collections 用剧照，这里用深色渐变近似），
    // 左侧自定义标题控件（标题在图标之后、居中区之外）。
    // collections：`addWidget(QLabel("avatar…"), Qt::AlignLeft)`；QLabel 用应用默认
    // 字体 Regular、不换行、超出自身 rect 截断（T55：左区 325 = 530 − 右 200 − 间距 5）。
    let movie_caption = div()
        .flex_shrink_0()
        .whitespace_nowrap()
        .font_weight(gpui_kit::FontWeight::NORMAL)
        .text_size(px(16.))
        .line_height(px(24.))
        .text_color(p.text().to_hsla())
        .child("avatar(2009)108...-ndi[Team DRSD].mkv");
    let bar2 = div()
        .relative()
        .w(px(530.))
        .rounded_tl(px(widgets::TITLEBAR_FRAME_RADIUS as f32))
        .rounded_tr(px(widgets::TITLEBAR_FRAME_RADIUS as f32))
        .overflow_hidden()
        // collections：QLabel 550×70 放在 (-10,-5)，setScaledContents(true)。
        .child(
            div()
                .absolute()
                .left(px(-10.))
                .top(px(-5.))
                .w(px(550.))
                .h(px(70.))
                .child(
                    gpui_kit::img(movie_titlebar_background(dark_theme))
                        .w_full()
                        .h_full()
                        .object_fit(gpui_kit::ObjectFit::Fill),
                ),
        )
        .child(
            Titlebar::new("win-style-2")
                .icon(movie_logo(titlebar_icon))
                .left(278.0, movie_caption)
                .buttons(default_window_buttons(true))
                .framed(true)
                .transparent(true),
        );

    // ---- DMainWindow 实时演示
    let stage_w = 748.0;
    let stage_h = 520.0;
    let normal_content = (700.0, 400.0);
    let inner_w = if expanded { stage_w } else { normal_content.0 };
    let (win_left, win_top, win_w, win_h) = if expanded {
        (0.0, 0.0, stage_w, stage_h)
    } else {
        (
            0.0,
            (stage_h - (normal_content.1 + 2.0 * widgets::WINDOW_SHADOW_MARGIN)) / 2.0,
            normal_content.0 + 2.0 * widgets::WINDOW_SHADOW_MARGIN,
            normal_content.1 + 2.0 * widgets::WINDOW_SHADOW_MARGIN,
        )
    };
    let sidebar_w = if sidebar_open { 200.0f64.min(inner_w) } else { 0.0 };
    let content_top = if titlebar_shown { tb_h } else { 0.0 };
    let button_count = if fullscreen {
        default_window_buttons(true).len() + 1
    } else {
        default_window_buttons(true).len()
    } as f64;
    let menu_left = inner_w - button_count * tb_h;

    // 侧边栏导航行（DListView 观感：32 高、左右 8、选中 Highlight 胶囊）
    let nav_rows = [
        ("folder", "最近访问"),
        ("folder-documents", "主目录"),
        ("folder-desktop", "桌面"),
        ("folder-documents-stack", "文档"),
        ("folder-images-stack", "图片"),
        ("folder-music", "音乐"),
        ("drive-harddisk", "系统盘"),
    ];
    let nav = div()
        .flex()
        .flex_col()
        .py(px(6.))
        .gap(px(1.))
        .children(nav_rows.iter().enumerate().map(|(i, (icon, label))| {
            let sel = i == 1;
            div()
                .h(px(32.))
                .mx(px(8.))
                .px(px(8.))
                .rounded(px(6.))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.))
                .text_size(px(14.))
                .bg(if sel {
                    p.highlight().to_hsla()
                } else {
                    gpui_kit::transparent_black()
                })
                .text_color(if sel {
                    p.highlighted_text().to_hsla()
                } else {
                    p.text().to_hsla()
                })
                .child(DtkIcon::from_theme(*icon).size(px(16.)))
                .child(*label)
        }));

    // 窗口内容区
    let content = div()
        .absolute()
        .left(px((if sidebar_open { sidebar_w } else { 0.0 }) as f32))
        .top(px(content_top as f32))
        .right(px(0.))
        .bottom(px(0.))
        .bg(p.window().to_hsla())
        .p(px(20.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            div()
                .text_size(px(18.))
                .text_color(p.text_title().to_hsla())
                .child("DMainWindow"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(
                    "窗口壳：12px 圆角 + 1px 8% 边框 + 客户端阴影（radius 20 / offset (0,4) / α .35）。\
                     标题栏：图标 32、侧边栏钮、中央标题、菜单与窗口三键（50×50）。",
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.))
                .child(PushButton::new("win-content-open", "打开").on_click({
                    let h = handle.clone();
                    move |_, _, cx| {
                        let _ = h.update(cx, |g, cx| {
                            g.win_status = SharedString::from("已触发「打开」（演示）");
                            cx.notify();
                        });
                    }
                }))
                .child(PushButton::new("win-content-props", "属性").on_click({
                    let h = handle.clone();
                    move |_, _, cx| {
                        let _ = h.update(cx, |g, cx| {
                            g.win_status = SharedString::from("已触发「属性」（演示）");
                            cx.notify();
                        });
                    }
                }))
                .child(
                    SwitchButton::new("win-content-switch")
                        .checked(true)
                        .on_change({
                            let h = handle.clone();
                            move |on, _, cx| {
                                let _ = h.update(cx, |g, cx| {
                                    g.win_status = SharedString::from(if *on {
                                        "演示开关：开"
                                    } else {
                                        "演示开关：关"
                                    });
                                    cx.notify();
                                });
                            }
                        }),
                ),
        )
        .child(div().flex_1())
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(g.win_status.clone()),
        );

    // 标题栏阴影（DShadowLine：20px 渐变，随标题栏显示）
    let titlebar = Titlebar::new("win-demo")
        .icon(app_icon())
        .title("documents — 文件管理器")
        .sidebar_toggle(true)
        .buttons(default_window_buttons(true))
        .maximized(maximized)
        .fullscreen(fullscreen)
        .separator_visible(g.win_separator)
        .sidebar_strip(if sidebar_open { Some(sidebar_w) } else { None })
        .on_sidebar_toggle({
            let h = handle.clone();
            move |_, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.win_sidebar = !g.win_sidebar;
                    cx.notify();
                });
            }
        })
        .on_menu({
            let h = handle.clone();
            move |_, cx| {
                let _ = h.update(cx, |g, cx| {
                    if !g.win_menu_open {
                        let id: gpui_kit::ElementId = "win-demo-menu".into();
                        widgets::TitlebarMenu::reset_hover_flags(&id, &demo_menu_items(), cx);
                    }
                    g.win_menu_open = !g.win_menu_open;
                    g.win_submenu = None;
                    cx.notify();
                });
            }
        })
        .on_min({
            let h = handle.clone();
            move |_, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.win_status = SharedString::from("最小化：真实窗口会收进任务栏（演示）");
                    cx.notify();
                });
            }
        })
        .on_max({
            let h = handle.clone();
            move |_, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.win_maximized = !g.win_maximized;
                    g.win_status = SharedString::from(if g.win_maximized {
                        "已最大化：圆角与阴影取消"
                    } else {
                        "已还原：12px 圆角 + 客户端阴影"
                    });
                    cx.notify();
                });
            }
        })
        .on_quit_full({
            let h = handle.clone();
            move |_, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.win_fullscreen = false;
                    g.win_tb_visible = true;
                    g.win_status = SharedString::from("已退出全屏");
                    cx.notify();
                });
            }
        })
        .on_close({
            let h = handle.clone();
            move |_, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.win_closed = true;
                    g.win_menu_open = false;
                    g.win_submenu = None;
                    // 标题栏随窗口销毁，清掉按钮的 hover/press 残留。
                    let tb_id: gpui_kit::ElementId = "win-demo".into();
                    widgets::reset_titlebar_button_flags(&tb_id, cx);
                    cx.notify();
                });
            }
        })
        .on_double_click({
            let h = handle.clone();
            move |_, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.win_maximized = !g.win_maximized;
                    if g.win_maximized {
                        g.win_fullscreen = false;
                    }
                    g.win_status = SharedString::from(if g.win_maximized {
                        "双击标题栏：已最大化（圆角与阴影取消）"
                    } else {
                        "双击标题栏：已还原"
                    });
                    cx.notify();
                });
            }
        });

    // 窗口根：侧边栏 / 内容 / 标题栏 / 阴影 / 菜单
    let mut win_root = div().relative().size_full();
    if sidebar_open {
        win_root = win_root.child(
            div()
                .absolute()
                .left(px(0.))
                .top(px(if titlebar_shown { tb_h as f32 } else { 0. }))
                .bottom(px(0.))
                .w(px(sidebar_w as f32))
                // DMainWindow 的侧边栏背景 = DBlurEffectWidget；无模糊合成器时回退
                // #D2D2D2/#202020（T55 探针标题栏条带 211 同源）
                .bg(widgets::titlebar_sidebar_strip_color(p).to_hsla())
                .child(nav),
        );
        win_root = win_root.child(
            div()
                .absolute()
                // DVerticalLine 是侧边栏的最后一列（探针 x=199 为 10% 前景，
                // 内容从 x=200 起）
                .left(px((sidebar_w - 1.0) as f32))
                .top(px(if titlebar_shown { tb_h as f32 } else { 0. }))
                .bottom(px(0.))
                .w(px(1.))
                .bg(widgets::fg_overlay(p, 0.10).to_hsla()),
        );
    }
    win_root = win_root.child(content);
    if titlebar_shown {
        win_root = win_root.child(
            div()
                .absolute()
                .left(px(0.))
                .right(px(0.))
                .top(px(0.))
                .child(titlebar),
        );
        win_root = win_root.child(
            div()
                .absolute()
                .left(px(if sidebar_open { sidebar_w } else { 0.0 } as f32))
                .right(px(0.))
                .top(px(tb_h as f32))
                .h(px(widgets::TITLEBAR_SHADOW_HEIGHT as f32))
                .bg(titlebar_shadow_gradient(p)),
        );
    }
    if menu_open {
        win_root = win_root
            .child(
                // 点击空白处收起菜单（Qt popup 抓取鼠标的等价物）
                div().id("win-menu-dismiss").absolute().inset_0().on_click({
                    let h = handle.clone();
                    move |_, _, cx| {
                        let _ = h.update(cx, |g, cx| {
                            g.win_menu_open = false;
                            g.win_submenu = None;
                            cx.notify();
                        });
                    }
                }),
            )
            .child(
                div()
                    .absolute()
                    // QMenu::popup(optionButton.bottomLeft) 实际落在标题栏底 −1
                    //（T55 探针 rel-to-window y=49）
                    .left(px(menu_left as f32))
                    .top(px((tb_h - 1.0) as f32))
                    .child(
                        TitlebarMenu::new("win-demo-menu")
                            .items(demo_menu_items())
                            .open_submenu(g.win_submenu)
                            .submenu_left(true)
                            .on_hover_item({
                                let h = handle.clone();
                                move |index, _, cx| {
                                    let next = (index == 5).then_some(5);
                                    let _ = h.update(cx, |g, cx| {
                                        if g.win_submenu != next {
                                            g.win_submenu = next;
                                            cx.notify();
                                        }
                                    });
                                }
                            })
                            // 指针移开后二级菜单自动收回（QMenu 行为）。
                            .on_close_submenu({
                                let h = handle.clone();
                                move |_, cx| {
                                    let _ = h.update(cx, |g, cx| {
                                        if g.win_submenu.take().is_some() {
                                            cx.notify();
                                        }
                                    });
                                }
                            })
                            .on_item({
                                let h = handle.clone();
                                move |action, _, cx| {
                                    let label = match action {
                                        100 => "浅色",
                                        101 => "深色",
                                        102 => "跟随系统",
                                        index => [
                                            "dfm-settings",
                                            "dt-settings",
                                            "testPrinter",
                                            "SizeMode/Normal",
                                            "sub-menu",
                                            "主题",
                                            "关于",
                                            "退出",
                                        ][index],
                                    };
                                    let _ = h.update(cx, |g, cx| {
                                        g.win_menu_open = false;
                                        g.win_submenu = None;
                                        g.win_status = SharedString::from(format!(
                                            "菜单项「{label}」已触发（演示）"
                                        ));
                                        cx.notify();
                                    });
                                }
                            }),
                    ),
            );
    }

    // 全屏自动隐藏（eventFilter 的 HoverMove 分支）：
    // - 顶部 2px 悬停条 → 展开标题栏（y<2）；
    // - 标题栏下方的 hover 区（默认在内容层之下，不挡按钮）→ 收起（y>标题栏高）。
    if fullscreen {
        // 隐藏态下 hide 区从 y=2 起（不与顶部 2px 触发条重叠——否则同一次
        // mousemove 里 hide 回调会把刚展开的标题栏又收起）。
        let hide_top = if titlebar_shown { tb_h } else { 2.0 };
        win_root = win_root.child(
            div()
                .id("win-hide-zone")
                .absolute()
                .left(px(0.))
                .right(px(0.))
                .top(px(hide_top as f32))
                .bottom(px(0.))
                .on_hover({
                    let h = handle.clone();
                    move |entered: &bool, _, cx| {
                        if !*entered {
                            return;
                        }
                        let _ = h.update(cx, |g, cx| {
                            if g.win_fullscreen && g.win_tb_visible {
                                g.win_tb_visible = false;
                                cx.notify();
                            }
                        });
                    }
                }),
        );
    }

    if fullscreen {
        win_root = win_root.child(
            div()
                .id("win-show-strip")
                .absolute()
                .left(px(0.))
                .right(px(0.))
                .top(px(0.))
                .h(px(2.))
                .on_hover({
                    let h = handle.clone();
                    move |entered: &bool, _, cx| {
                        if !*entered {
                            return;
                        }
                        let _ = h.update(cx, |g, cx| {
                            if g.win_fullscreen && !g.win_tb_visible {
                                g.win_tb_visible = true;
                                cx.notify();
                            }
                        });
                    }
                }),
        );
    }

    // 舞台：正常态窗口 700×400（含 24 阴影边距），最大化/全屏铺满 748×520
    let stage = if g.win_closed {
        div()
            .relative()
            .w(px(stage_w as f32))
            .h(px(stage_h as f32))
            .rounded(px(12.))
            .border_1()
            .border_dashed()
            .border_color(p.frame_border().to_hsla())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(p.text_tips().to_hsla())
                    .child("窗口已关闭（DMainWindow 已销毁的等价占位）"),
            )
            .child(PushButton::new("win-reopen", "重新打开窗口").on_click({
                let h = handle.clone();
                move |_, _, cx| {
                    let _ = h.update(cx, |g, cx| {
                        g.win_closed = false;
                        g.win_menu_open = false;
                        g.win_submenu = None;
                        g.win_maximized = false;
                        g.win_fullscreen = false;
                        g.win_tb_visible = true;
                        g.win_status = SharedString::from("窗口状态：普通");
                        cx.notify();
                    });
                }
            }))
    } else {
        div()
            .relative()
            .w(px(stage_w as f32))
            .h(px(stage_h as f32))
            .rounded(px(12.))
            .bg(p.obvious_background().to_hsla())
            .child(
                div()
                    .absolute()
                    .left(px(win_left as f32))
                    .top(px(win_top as f32))
                    .w(px(win_w as f32))
                    .h(px(win_h as f32))
                    .child(
                        WindowFrame::new("win-demo-frame", win_root)
                            .maximized(maximized)
                            .fullscreen(fullscreen),
                    ),
            )
    };

    // ---- 控制条：全屏 / 侧边栏 / 分隔线
    let fullscreen_btn = if fullscreen {
        PushButton::new("win-exit-full", "退出全屏").on_click({
            let h = handle.clone();
            move |_, _, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.win_fullscreen = false;
                    g.win_tb_visible = true;
                    g.win_status = SharedString::from("已退出全屏");
                    cx.notify();
                });
            }
        })
    } else {
        PushButton::new("win-enter-full", "全屏（标题栏自动隐藏）").on_click({
            let h = handle.clone();
            move |_, _, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.win_fullscreen = true;
                    g.win_tb_visible = false;
                    g.win_maximized = false;
                    g.win_menu_open = false;
                    g.win_submenu = None;
                    g.win_status = SharedString::from(
                        "全屏：标题栏已隐藏，鼠标移到窗口顶部 2px 内重新出现",
                    );
                    cx.notify();
                });
            }
        })
    };
    let sidebar_switch = SwitchButton::new("win-ctl-sidebar")
        .checked(sidebar_open)
        .on_change({
            let h = handle.clone();
            move |on, _, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.win_sidebar = *on;
                    cx.notify();
                });
            }
        });
    let separator_switch = SwitchButton::new("win-ctl-separator")
        .checked(g.win_separator)
        .on_change({
            let h = handle.clone();
            move |on, _, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.win_separator = *on;
                    cx.notify();
                });
            }
        });

    div()
        .id("window-page")
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(16.))
        .overflow_y_scroll()
        .child(
            div()
                .text_size(px(20.))
                .text_color(p.text_title().to_hsla())
                .child("DMainWindow / DTitleBar"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(
                    "主窗口：标题栏（50/40，图标 32/24，紧凑/普通）+ 内容区 + 可选侧边栏；\
                     窗口壳 12px 圆角、1px 8% 边框、客户端阴影 24px 边距。\
                     点菜单钮打开 QMenu；悬停/按下三键看状态；双击标题栏最大化；关闭后可重新打开。",
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.))
                .child(fullscreen_btn)
                .child(sidebar_switch)
                .child(div().text_size(px(13.)).text_color(p.text_tips().to_hsla()).child("侧边栏"))
                .child(separator_switch)
                .child(div().text_size(px(13.)).text_color(p.text_tips().to_hsla()).child("标题栏分隔线")),
        )
        .child(div().flex().justify_center().py(px(8.)).child(stage))
        .child(
            div()
                .text_size(px(20.))
                .text_color(p.text_title().to_hsla())
                .child("DTitleBar 四种样式"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(
                    "一、可最大化 + 不透明背景；二、可最大化 + 透明背景（左侧自定义标题）；\
                     三、不可最大化 + 不透明背景；四、不可最大化 + 透明背景（菜单 / 最小化 / 关闭）。",
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(20.))
                .child(div().text_size(px(13.)).text_color(p.text_tips().to_hsla()).child("一、可最大化 + 不透明背景"))
                .child(bar1)
                .child(div().text_size(px(13.)).text_color(p.text_tips().to_hsla()).child("二、可最大化 + 透明背景"))
                .child(bar2)
                .child(div().text_size(px(13.)).text_color(p.text_tips().to_hsla()).child("三、不可最大化 + 不透明背景"))
                .child(bar3)
                .child(div().text_size(px(13.)).text_color(p.text_tips().to_hsla()).child("四、不可最大化 + 透明背景"))
                .child(bar4),
        )
        .into_any_element()
}
