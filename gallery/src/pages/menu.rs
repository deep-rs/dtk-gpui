//! menu 页（控件陈列）。

use crate::app::Gallery;
use crate::assets::load_scaled_picture_smooth;
use crate::prelude::*;

/// collections 的 DMenu 示例图片（0..3 = DMenuPicture_1..4，4 = DMenu.png）。
///
/// 资源为 Qt 官方 `examples/collections/images/example/` 原图（含透明边距），
/// 显示尺寸照 menuexample.cpp 的 `setFixedSize`：182×400 / 182×391 / 162×211 /
/// 350×113 / 550×373（`ScaledContents` → 忽略宽高比拉伸）。
/// T35：静态图按 `scale`（逻辑→物理像素）CPU 预缩放；`--scale` 会写
/// `GPUI_X11_SCALE_FACTOR`（gpui-pre X11 后端唯一认的缩放），Wayland/自动缩放
/// 则由窗口 `scale_factor()` 提供——见 [`crate::assets::init_ui_scale`]。
fn dmenu_picture(index: usize, dark: bool) -> Arc<gpui_kit::RenderImage> {
    use std::sync::OnceLock;
    // 两种主题各一套缓存（透明边距按页面底色合成，切主题后必须重算）
    static IMAGES: OnceLock<[Vec<Arc<gpui_kit::RenderImage>>; 2]> = OnceLock::new();
    let all = IMAGES.get_or_init(|| {
        const SOURCES: [&[u8]; 5] = [
            include_bytes!("../../assets/dmenu-picture-1.png"),
            include_bytes!("../../assets/dmenu-picture-2.png"),
            include_bytes!("../../assets/dmenu-picture-3.png"),
            include_bytes!("../../assets/dmenu-picture-4.png"),
            include_bytes!("../../assets/dmenu.png"),
        ];
        // 显示尺寸 = Menu 页四卡 + DMenu.png（T30）
        const DISPLAY: [(f64, f64); 5] = [
            (182., 400.),
            (182., 391.),
            (162., 211.),
            (350., 113.),
            (550., 373.),
        ];
        let bg = |dark: bool| {
            if dark {
                [0x25, 0x25, 0x25]
            } else {
                [0xF8, 0xF8, 0xF8]
            }
        };
        [
            SOURCES
                .iter()
                .enumerate()
                .map(|(i, bytes)| {
                    load_scaled_picture_smooth(
                        bytes,
                        DISPLAY[i].0,
                        DISPLAY[i].1,
                        bg(false),
                        "collections DMenu 图片",
                    )
                })
                .collect(),
            SOURCES
                .iter()
                .enumerate()
                .map(|(i, bytes)| {
                    load_scaled_picture_smooth(
                        bytes,
                        DISPLAY[i].0,
                        DISPLAY[i].1,
                        bg(true),
                        "collections DMenu 图片",
                    )
                })
                .collect(),
        ]
    });
    all[usize::from(dark)][index].clone()
}

/// 右键命中区（menuexample.cpp）：`QRect(278,136,259,100) ∪ QRect(76,236,461,109)`。
fn dmenu_region_contains(x: f64, y: f64) -> bool {
    (278.0..537.0).contains(&x) && (136.0..236.0).contains(&y)
        || (76.0..537.0).contains(&x) && (236.0..345.0).contains(&y)
}

/// 描边 alpha 往返曲线：QPropertyAnimation 1000ms 255→0，finished 后再 0→255。
/// `t` 为 2000ms 归一化时间。
fn dmenu_stroke_opacity(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        1.0 - 2.0 * t
    } else {
        2.0 * t - 1.0
    }
}

/// Menu 页：DMenu 静态菜单卡 + DMenu.png 描边动画 + 右键 QMenu（T30）。
///
/// 对照 Qt collections 的 Menu 页（golden/03-Menu.png）：
/// - 四张静态卡片照 menuexample.cpp 的固定尺寸；三图底部对齐、等距分布
///   （Qt `HBoxLayout` 对固定宽项在剩余空间内均分 → 首尾也有间距），
///   中间 30、DMenu.png 前 70、末尾 30。
/// - DMenu.png 悬停：`QPropertyAnimation` 以 `QColor(15,207,255)` 沿
///   (76,236)→(278,236)→(278,136)→(537,136)→(537,345)→(76,345) 描边，
///   255→0→255 循环（周期 2s），并在 (370,218) 画「右键点击空白区域」；
///   离开后恢复满 alpha 静态描边（paintRegion 语义）。
/// - 在描边区域右键弹出 QMenu（9 项 + 2 分隔线 + 3 个子菜单箭头），
///   点击菜单项或菜单外关闭；子菜单不展开（与标题栏菜单一致）。
pub(crate) fn build_menu_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{
        Animation, AnimationExt as _, IntoElement, MouseButton, ObjectFit, PathBuilder, Styled,
        div, img, point, px,
    };

    let dark = g.dark;
    let picture = |index: usize, w: f64, h: f64| -> gpui_kit::AnyElement {
        img(dmenu_picture(index, dark))
            .flex_shrink_0()
            .w(px(w as f32))
            .h(px(h as f32))
            .object_fit(ObjectFit::Fill)
            .into_any_element()
    };

    const IMG_W: f64 = 550.0;
    const IMG_H: f64 = 373.0;
    let stroke_color: gpui_kit::Hsla = gpui_kit::rgba(0x0FCFFFFF).into();

    // DMenu.png：悬停描边动画 + 右键弹出菜单的宿主。
    let mut pane = div()
        .id("dmenu-image")
        .relative()
        .flex_shrink_0()
        .w(px(IMG_W as f32))
        .h(px(IMG_H as f32))
        .child(
            img(dmenu_picture(4, dark))
                .absolute()
                .left(px(0.))
                .top(px(0.))
                .w(px(IMG_W as f32))
                .h(px(IMG_H as f32))
                .object_fit(ObjectFit::Fill),
        );

    pane = pane
        .on_hover({
            let h = g.handle.clone();
            move |entered: &bool, _window, cx| {
                let entered = *entered;
                let _ = h.update(cx, |g, cx| {
                    if g.menu_hovered != entered {
                        g.menu_hovered = entered;
                        if entered {
                            g.menu_painted_once = true;
                        }
                        cx.notify();
                    }
                });
            }
        })
        .on_mouse_down(MouseButton::Right, {
            let h = g.handle.clone();
            move |event, _window, cx| {
                let pos = (f64::from(event.position.x), f64::from(event.position.y));
                let _ = h.update(cx, |g, cx| {
                    let local = (pos.0 - g.menu_image_origin.0, pos.1 - g.menu_image_origin.1);
                    if dmenu_region_contains(local.0, local.1) {
                        g.menu_painted_once = true;
                        g.menu_popup =
                            Some((pos.0 - g.menu_root_origin.0, pos.1 - g.menu_root_origin.1));
                        cx.notify();
                    }
                });
            }
        });

    // 图片原点（右键坐标 / 描边 canvas 的绝对坐标基准）：prepaint 写入。
    pane = pane.child(
        gpui_kit::canvas(
            {
                let h = g.handle.clone();
                move |bounds, _window, cx| {
                    let origin = (f64::from(bounds.origin.x), f64::from(bounds.origin.y));
                    let _ = h.update(cx, |g, _| g.menu_image_origin = origin);
                }
            },
            |_, _, _, _| (),
        )
        .absolute()
        .left(px(0.))
        .top(px(0.))
        .w(px(IMG_W as f32))
        .h(px(IMG_H as f32)),
    );

    // 描边层：菜单打开时 alpha=0（不可见）；悬停时动画往返；离开后满 alpha。
    if g.menu_popup.is_none() && g.menu_painted_once {
        let outline = move |bounds: gpui_kit::Bounds<gpui_kit::Pixels>,
                            _: (),
                            window: &mut gpui_kit::Window,
                            _cx: &mut gpui_kit::App| {
            let ox = f64::from(bounds.origin.x);
            let oy = f64::from(bounds.origin.y);
            let at = |x: f64, y: f64| point(px((ox + x) as f32), px((oy + y) as f32));
            // Qt 的 paintRegion 不开抗锯齿：1px 折线精确覆盖像素列/行
            // （探针实测 x=76 列、y=236 行的单像素线条），gpui 需 +0.5 半像素
            // 对齐（T31/T33 教训）。
            let mut path = PathBuilder::stroke(px(1.));
            path.move_to(at(76.5, 236.5));
            path.line_to(at(278.5, 236.5));
            path.line_to(at(278.5, 136.5));
            path.line_to(at(537.5, 136.5));
            path.line_to(at(537.5, 345.5));
            path.line_to(at(76.5, 345.5));
            path.line_to(at(76.5, 236.5));
            if let Ok(path) = path.build() {
                window.paint_path(path, stroke_color);
            }
        };
        let overlay = div()
            .absolute()
            .left(px(0.))
            .top(px(0.))
            .w(px(IMG_W as f32))
            .h(px(IMG_H as f32))
            .child(gpui_kit::canvas(|_, _, _| (), outline))
            .child(
                // Qt `p.drawText(QPoint(370, 218), "右键点击空白区域")`：应用字体
                // 16px，基线 218 → 墨迹 (371,204)-(496,219)（探针实测）。
                div()
                    .absolute()
                    .left(px(370.))
                    .top(px(199.))
                    .text_size(px(16.))
                    .line_height(px(24.))
                    .text_color(stroke_color)
                    .child("右键点击空白区域"),
            );
        pane = pane.child(if g.menu_hovered {
            overlay
                .with_animation(
                    "dmenu-stroke",
                    Animation::new(Duration::from_millis(2000)).repeat(),
                    |el, t| el.opacity(dmenu_stroke_opacity(t)),
                )
                .into_any_element()
        } else {
            overlay.into_any_element()
        });
    }

    let content = div()
        .flex()
        .flex_col()
        .items_center()
        .flex_shrink_0()
        .p(px(16.))
        .child(
            div()
                .w_full()
                .text_size(px(20.))
                .text_color(p.text_title().to_hsla())
                .child("DMenu"),
        )
        .child(
            div()
                .w_full()
                .mt(px(6.))
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(p.text_tips().to_hsla())
                .child(
                    "DTK上经常用到的控件，主要出现在右\n键，DCombobox弹出，主菜单，搜索\n\
                     框的补全等一些地方。带尖角的菜单有\n明确的指向，告诉用户这个菜单对应的\n\
                     是哪个地方的。",
                ),
        )
        .child(
            div()
                .w_full()
                .mt(px(4.))
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(p.text_tips().to_hsla())
                .child(
                    "交互：悬停大图播放 1s 渐隐描边循环；在蓝色描边区域右键弹出菜单",
                ),
        )
        .child(div().h(px(16.)))
        // Qt：三图 HBox（spacing 10、AlignBottom；固定宽项在剩余空间内均分）。
        .child(
            div()
                .flex()
                .flex_row()
                .items_end()
                .justify_evenly()
                .w_full()
                .child(picture(0, 182.0, 400.0))
                .child(picture(1, 182.0, 391.0))
                .child(picture(2, 162.0, 211.0)),
        )
        .child(div().h(px(30.)))
        .child(picture(3, 350.0, 113.0))
        .child(div().h(px(70.)))
        .child(pane)
        .child(div().h(px(30.)))
        // T1/A1：通用弹出菜单组件（widgets::menu）——Menu/MenuBar 实机演示。
        .child(build_menu_component_section(p));

    // 内容区根：滚动内容 + 根几何（popup 坐标换算）+ 弹出菜单。
    let mut root = div().flex_1().min_w(px(0.)).h_full().relative();
    root = root.child(
        gpui_kit::canvas(
            {
                let h = g.handle.clone();
                move |bounds, _window, cx| {
                    let origin = (f64::from(bounds.origin.x), f64::from(bounds.origin.y));
                    let size = (f64::from(bounds.size.width), f64::from(bounds.size.height));
                    let _ = h.update(cx, |g, _| {
                        g.menu_root_origin = origin;
                        g.menu_root_size = size;
                    });
                }
            },
            |_, _, _, _| (),
        )
        .absolute()
        .left(px(0.))
        .top(px(0.))
        .w_full()
        .h_full(),
    );
    root = root.child(
        div()
            .id("menu-page")
            .absolute()
            .left(px(0.))
            .top(px(0.))
            .w_full()
            .h_full()
            .overflow_y_scroll()
            .child(content),
    );

    if let Some((click_x, click_y)) = g.menu_popup {
        // 点击菜单外任意处关闭（QMenu popup 语义；第一下只负责关菜单）。
        let close_left = {
            let h = g.handle.clone();
            move |_: &gpui_kit::MouseDownEvent, _: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                let _ = h.update(cx, |g, cx| g.close_menu_popup(cx));
            }
        };
        let close_right = {
            let h = g.handle.clone();
            move |_: &gpui_kit::MouseDownEvent, _: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                let _ = h.update(cx, |g, cx| g.close_menu_popup(cx));
            }
        };
        root = root.child(
            div()
                .absolute()
                .left(px(0.))
                .top(px(0.))
                .w_full()
                .h_full()
                .on_mouse_down(MouseButton::Left, close_left)
                .on_mouse_down(MouseButton::Right, close_right),
        );

        // QMenu 从鼠标点向右下展开；越界时回拉到内容区内（Qt 的屏幕内收）。
        // T54 探针：面板 188×308（文本最宽 128 + 60 = 188；8×2 + 9×32 + 2×2）。
        const POPUP_W: f64 = 188.0;
        const POPUP_H: f64 = 308.0;
        let (root_w, root_h) = g.menu_root_size;
        let mut x = click_x;
        let mut y = click_y;
        if root_w > 0.0 {
            x = x.min((root_w - POPUP_W - 8.0).max(8.0));
        }
        if root_h > 0.0 {
            y = y.min((root_h - POPUP_H - 8.0).max(8.0));
        }
        x = x.max(8.0);
        y = y.max(8.0);

        let items = vec![
            TitlebarMenuItem::new("新建文件夹"),
            TitlebarMenuItem::new("新建文档").submenu(),
            TitlebarMenuItem::new("显示方式").submenu(),
            TitlebarMenuItem::new("排序方式").submenu(),
            TitlebarMenuItem::new("以管理员身份打开"),
            TitlebarMenuItem::new("在终端中打开"),
            TitlebarMenuItem::new("粘贴").separator_before(),
            TitlebarMenuItem::new("全选"),
            TitlebarMenuItem::new("属性").separator_before(),
        ];
        let popup = TitlebarMenu::new("dmenu-popup").items(items).on_item({
            let h = g.handle.clone();
            move |_index, _window, cx| {
                let _ = h.update(cx, |g, cx| g.close_menu_popup(cx));
            }
        });
        root = root.child(
            div()
                .absolute()
                .left(px(x as f32))
                .top(px(y as f32))
                .child(popup),
        );
    }

    root.into_any_element()
}

// ---------------------------------------------------------------------------
// T1/A1：通用弹出菜单（widgets::menu）演示区
// ---------------------------------------------------------------------------

/// 400ms 揭示动效 + DTK 主题的 Menu/MenuBar/ContextMenu/DropdownMenu 实机：
/// 菜单条目走 gpui-kit PopupMenu（子菜单/键盘导航/勾选/禁用项），
/// 打开动画与方向翻折由 widgets::menu 承担。
fn build_menu_component_section(p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::component::menu::PopupMenuItem;
    use gpui_kit::{IntoElement, Styled, div, px};
    use widgets::{ContextMenuArea, DropdownMenuArea, MenuBar, MenuBarItem};

    // 无副作用的条目处理器：PopupMenu 在点击后自行 dismiss。
    fn noop(_: &gpui_kit::ClickEvent, _: &mut gpui_kit::Window, _: &mut gpui_kit::App) {}

    let menubar = MenuBar::new("demo-menubar").items(vec![
        MenuBarItem::new("文件", |menu, _, _| {
            menu.item(PopupMenuItem::new("新建").on_click(
                noop as fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App),
            ))
            .item(PopupMenuItem::new("打开…").on_click(
                noop as fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App),
            ))
            .separator()
            .item(PopupMenuItem::new("灰掉的项").disabled(true))
            .separator()
            .item(PopupMenuItem::new("退出").on_click(
                noop as fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App),
            ))
        }),
        MenuBarItem::new("编辑", |menu, window, cx| {
            menu.item(PopupMenuItem::new("自动换行").checked(true).on_click(
                noop as fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App),
            ))
            .separator()
            .submenu("导出为", window, cx, |sub, _, _| {
                sub.item(PopupMenuItem::new("PDF").on_click(
                    noop as fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App),
                ))
                .item(PopupMenuItem::new("图片").on_click(
                    noop as fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App),
                ))
            })
        }),
    ]);

    let dropdown =
        DropdownMenuArea::new("demo-dropdown", |menu, _, _| {
            menu.item(PopupMenuItem::new("刷新").on_click(
                noop as fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App),
            ))
            .item(PopupMenuItem::new("重命名").on_click(
                noop as fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App),
            ))
            .separator()
            .item(PopupMenuItem::new("删除").on_click(
                noop as fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App),
            ))
        })
        .child(widgets::PushButton::new("demo-dd-btn", "下拉菜单"));

    let ctx =
        ContextMenuArea::new("demo-ctx", |menu, _, _| {
            menu.item(PopupMenuItem::new("复制").on_click(
                noop as fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App),
            ))
            .item(PopupMenuItem::new("粘贴").on_click(
                noop as fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App),
            ))
            .separator()
            .item(PopupMenuItem::new("在终端中打开").on_click(
                noop as fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App),
            ))
        })
        .child(
            div()
                .id("demo-ctx-target")
                .w(px(320.))
                .h(px(88.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .border_1()
                .border_color(p.frame_border().to_hsla())
                .bg(p.item_background().to_hsla())
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("在此区域右键（ContextMenu）"),
        );

    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(
            div()
                .w_full()
                .text_size(px(20.))
                .text_color(p.text_title().to_hsla())
                .child("Menu 组件（菜单栏 / 下拉菜单 / 右键菜单）"),
        )
        .child(
            div()
                .w_full()
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(p.text_tips().to_hsla())
                .child(
                    "打开动效：400ms OutCubic 揭示（Fluent MenuPopupAnimator 口径），\
                     贴窗底放不下自动向上翻折；打开时悬停其它菜单栏标题直接切换。",
                ),
        )
        .child(menubar)
        .child(dropdown)
        .child(ctx)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// RubberBand 页（T31）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod menu_page_tests {
    use super::{dmenu_region_contains, dmenu_stroke_opacity};

    #[test]
    fn region_matches_qt_rect_union() {
        // QRect(278,136,259,100) ∪ QRect(76,236,461,109)
        assert!(dmenu_region_contains(300.0, 150.0));
        assert!(dmenu_region_contains(100.0, 250.0));
        assert!(dmenu_region_contains(76.0, 236.0));
        assert!(!dmenu_region_contains(270.0, 150.0)); // 上矩形左侧
        assert!(!dmenu_region_contains(540.0, 300.0)); // 下矩形右侧
        assert!(!dmenu_region_contains(100.0, 100.0)); // 区域上方
        assert!(!dmenu_region_contains(400.0, 350.0)); // 区域下方
    }

    #[test]
    fn stroke_opacity_is_triangle_wave() {
        assert_eq!(dmenu_stroke_opacity(0.0), 1.0);
        assert_eq!(dmenu_stroke_opacity(0.25), 0.5);
        assert_eq!(dmenu_stroke_opacity(0.5), 0.0);
        assert_eq!(dmenu_stroke_opacity(0.75), 0.5);
        assert_eq!(dmenu_stroke_opacity(1.0), 1.0);
        // 与 Qt 一致：前 1s 255→0、后 1s 0→255。
        assert!(dmenu_stroke_opacity(0.1) > dmenu_stroke_opacity(0.4));
        assert!(dmenu_stroke_opacity(0.6) < dmenu_stroke_opacity(0.9));
    }
}
