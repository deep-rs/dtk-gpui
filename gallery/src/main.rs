//! gallery —— Qt `collections` 示例的 1:1 复刻（验收基准）。
//!
//! 壳层直接复用 widgets 库的窗口实现（`WindowFrame` + `Titlebar`，即
//! DMainWindow 那套）；主题切换、关于、退出放在标题栏菜单里。页面按组件
//! 拆分到 `pages/`（一页一模块），本文件只负责启动参数与应用装配。
//!
//! 用法：
//!   cargo run -p gallery
//!   cargo run -p gallery -- --page Slider [--dark|--system] [--compact]
//!   cargo run -p gallery -- --page SizeMode --scale 2   # HiDPI 2x
//!   cargo run -p gallery -- --screenshot /tmp/out.png   # 渲染后离屏截图并退出

mod app;
mod assets;
#[cfg(feature = "webview")]
mod bitfun_host;
mod capture;
mod desktop;
mod lcd_raster;
mod pages;
mod prelude;
mod shell;
mod system_theme;
mod ui;

use crate::capture::{capture_and_exit, WIN_TITLE, SCREENSHOT_MODE};
use crate::pages::{EXTRA_PAGES, PAGES};
use app::{Gallery, ThemeMode};
use gpui_kit::prelude::*;
use gpui_kit::{
    px, size, Bounds, SharedString, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowDecorations, WindowOptions,
};
use icons::DtkIconState;
use theme::{DtkTheme, FontConfig};

/// T21：locale 决策链（纯函数便于测试）：
/// `--locale` > `DTK_LOCALE` > 系统探测 > zh-CN 基线；空值跳过。
fn resolve_locale(cli: Option<String>, env: Option<String>, detected: String) -> String {
    if let Some(l) = cli.filter(|s| !s.trim().is_empty()) {
        return l;
    }
    if let Some(e) = env.filter(|s| !s.trim().is_empty()) {
        return e;
    }
    if detected == "en" {
        // 无系统 locale 信息时保住中文视觉基线。
        "zh-CN".to_string()
    } else {
        detected
    }
}

/// T22：CLI 参数（可测试的纯解析；`--smoke`/`--system-icons` 为跨平台冒烟项）。
#[derive(Debug, Default, PartialEq)]
struct Cli {
    dark: bool,
    system: bool,
    compact: bool,
    scale: Option<f64>,
    screenshot: Option<String>,
    page: Option<String>,
    locale: Option<String>,
    /// 冒烟：创建窗口渲染数秒后退出（退出码 = 冒烟结果；不依赖 X11 工具链）。
    smoke: bool,
    /// Linux 系统图标链开关（其他平台 set_system_icons(true) 是 no-op + warn）。
    system_icons: bool,
    /// 关闭全部 UI 动效（等价标题栏菜单「动效」取消勾选；静态终态渲染）。
    no_motion: bool,
    /// 桌面场景：打开可编辑槽位的桌面宿主窗口（配合 --widget 使用）。
    desktop: bool,
    /// 小组件场景：打开指定名称的小组件窗口（clock / todo / weather）。
    widget: Option<String>,
    /// 应用自定义磁吸距离（逻辑像素；覆盖默认 60px）。
    snap_distance: Option<f64>,
}

fn parse_cli<I: IntoIterator<Item = String>>(args: I) -> Result<Cli, String> {
    let mut c = Cli::default();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--dark" => c.dark = true,
            "--system" => c.system = true,
            "--compact" => c.compact = true,
            "--scale" => {
                let v: f64 = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or("--scale 需要数值参数")?;
                // 边界：dpr 合法域 (0, 8]；库侧另有 sanitize_dpr 兜底 clamp[0.5,4]。
                if !v.is_finite() || v <= 0.0 || v > 8.0 {
                    return Err(format!("--scale 非法值 {v}（需 0 < scale ≤ 8）"));
                }
                c.scale = Some(v);
            }
            "--screenshot" => {
                c.screenshot = Some(it.next().ok_or("--screenshot 需要路径参数")?);
            }
            "--page" => c.page = Some(it.next().ok_or("--page 需要页名参数")?),
            "--locale" => c.locale = Some(it.next().ok_or("--locale 需要语言参数")?),
            "--smoke" => c.smoke = true,
            "--system-icons" => c.system_icons = true,
            "--no-motion" => c.no_motion = true,
            "--desktop" => c.desktop = true,
            "--widget" => c.widget = Some(it.next().ok_or("--widget 需要名称参数")?),
            "--snap-distance" => {
                let v: f64 = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or("--snap-distance 需要数值参数")?;
                if !v.is_finite() || v < 0.0 || v > 2000.0 {
                    return Err(format!("--snap-distance 非法值 {v}（需 0 ≤ px ≤ 2000）"));
                }
                c.snap_distance = Some(v);
            }
            other => {
                return Err(format!(
                    "未知参数 {other}（--page <Name> / --desktop / --widget <name> / --snap-distance <px> / --dark / --system / --compact / --scale <dpr> / --locale <l> / --system-icons / --no-motion / --smoke / --screenshot <path>）"
                ))
            }
        }
    }
    Ok(c)
}

fn main() {
    let cli = match parse_cli(std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let Cli {
        dark,
        system,
        compact,
        scale,
        screenshot,
        page,
        locale,
        smoke,
        system_icons,
        no_motion,
        desktop,
        widget,
        snap_distance,
    } = cli;
    if screenshot.is_some() {
        SCREENSHOT_MODE.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    // HiDPI：gpui-pre 的 X11 后端在创建窗口前读 GPUI_X11_SCALE_FACTOR
    // （gpui-pre-linux client.rs:80；winit 的 WINIT_X11_SCALE_FACTOR 对 gpui 无效）。
    if let Some(scale) = scale {
        // SAFETY: 单线程启动阶段、尚无其他线程读取环境变量。
        unsafe {
            std::env::set_var("GPUI_X11_SCALE_FACTOR", scale.to_string());
        }
    }
    // 主题模式：--dark 优先；--system 跟随系统（DConfig/GNOME/GTK 回退）；
    // 缺省浅色，保证 oracle/回归截图可复现。
    let theme_mode = if dark {
        ThemeMode::Dark
    } else if system {
        ThemeMode::System
    } else {
        ThemeMode::Light
    };
    let color_type = theme_mode.color_type();
    // --compact 覆盖 D_DTK_SIZEMODE（与 DTK setSizeMode > 环境变量的优先级一致）
    let size_mode = if compact {
        theme::SizeMode::Compact
    } else {
        theme::SizeMode::from_env()
    };
    let selected = page
        .and_then(|p| {
            PAGES
                .iter()
                .chain(EXTRA_PAGES.iter())
                .position(|n| n.eq_ignore_ascii_case(&p))
        })
        .unwrap_or(0);

    // M6/T5：上游硬规则 4——webview 要求 X11/XWayland，feature 开启时（Linux）
    // 锁 X11 启动；默认构建维持原入口不变。
    #[cfg(all(feature = "webview", target_os = "linux"))]
    let app = gpui_kit::platform::linux(gpui_kit::WindowingModes::X11)
        .with_assets(gpui_kit::assets::Assets);
    #[cfg(not(all(feature = "webview", target_os = "linux")))]
    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);
    app.run(move |cx| {
            gpui_kit::init(cx);
            // M13：截图模式冻结动效最终态（with_animation / with_spring 直接渲染
            // 终态），保证回归截图逐像素可复现；交互模式保持动效。
            if no_motion {
                widgets::motion::set_enabled(false);
                cx.set_reduce_motion(true);
            } else if SCREENSHOT_MODE.load(std::sync::atomic::Ordering::Relaxed) {
                cx.set_reduce_motion(true);
            }
            DtkTheme::init_with_size_mode(cx, color_type, size_mode);
            // T7：视觉基准字体改为应用级注入（库默认系统字体，不再硬编码）。
            // Noto Sans CJK SC 是 Linux 逐像素基准的显式字体环境
            // （DTK_FIDELITY_FONT 语义；跨平台由 FontConfig.family 覆盖）。
            DtkTheme::set_font(
                cx,
                FontConfig {
                    family: Some(std::env::var("DTK_FIDELITY_FONT")
                        .unwrap_or_else(|_| "Noto Sans CJK SC".into())
                        .into()),
                    ..FontConfig::system()
                },
            );
            // T21：语言切换——--locale > DTK_LOCALE > 系统探测 > zh-CN 基线
            // （DTK 视觉 oracle）。set_locale 同时切换 gpui-kit component 目录。
            let locale = resolve_locale(
                locale,
                std::env::var("DTK_LOCALE").ok(),
                widgets::i18n::detect_locale(),
            );
            widgets::i18n::set_locale(&locale);
            DtkIconState::init(cx);

            let make_options = |title: String, w: f32, h: f32| WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Default::default(),
                    size: size(px(w), px(h)),
                })),
                titlebar: Some(TitlebarOptions {
                    title: Some(SharedString::from(title)),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                // 标题栏由 gallery 自己绘制（widgets::Titlebar），X11 上请求
                // 客户端装饰；无合成器时 gpui 会回退服务端装饰。
                window_decorations: Some(WindowDecorations::Client),
                // 客户端装饰的圆角靠 WindowFrame 的 rounded + overflow_hidden
                // 裁切实现；窗口表面本身必须透明，否则圆角外仍是窗口的默认
                // 不透明底色（看上去是"圆角里套了个方块"）。
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            };
            // 关键：直接用 `App::open_window` 而不是 `gpui_kit::open_window`。
            // 后者会再包一层 gpui-base `Root`，gpui-component 的 Root 插件会给
            // 窗口套上 `WindowBorder`（20px 透明边距 + 主题 18px 圆角 + 自己的
            // 边框/阴影）——对 DTK 窗口壳是多余的一层，四角会与
            // `widgets::WindowFrame` 的 12px 圆角叠成两道弧线（"叠加了多层"）。
            // DTK 的 DMainWindow 本身就是顶层壳，WindowFrame 直接作为根视图。
            let widget_name = widget.clone();
            cx.spawn(async move |cx| {
                if desktop {
                    let options = make_options(format!("{WIN_TITLE} — DTK 桌面"), 1280.0, 820.0);
                    cx.open_window(options, move |window, cx| {
                        cx.new(|cx| desktop::DesktopHost::new(window, cx))
                    })
                    .await
                    .expect("failed to open desktop window");
                } else if let Some(name) = widget_name {
                    let options = make_options(format!("小组件 · {name}"), 320.0, 220.0);
                    cx.open_window(options, move |window, cx| {
                        cx.new(|cx| desktop::WidgetApp::new(name, snap_distance, window, cx))
                    })
                    .await
                    .expect("failed to open widget window");
                } else {
                    let options = make_options(WIN_TITLE.to_string(), 1000.0, 760.0);
                    cx.open_window(options, move |window, cx| {
                        cx.new(|cx| Gallery::new(selected, theme_mode, window, cx))
                    })
                    .await
                    .expect("failed to open gallery window");
                }
            })
            .detach();

            // T22：--system-icons 开 Linux 系统图标链（其他平台 no-op + warn）。
            if system_icons {
                icons::set_system_icons(true);
            }
            // T22：--smoke 跨平台冒烟——窗口创建 + 渲染数秒后以 0 退出；
            // 崩溃/恐慌以非 0 退出码暴露，CI/无头环境可用。
            if smoke {
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_millis(2500));
                    println!("[gallery] smoke OK（窗口创建 + 渲染无崩溃）");
                    crate::capture::exit_immediately(0);
                });
            }
            if let Some(path) = screenshot {
                capture_and_exit(path);
            }
        });
}

#[cfg(test)]
mod locale_tests {
    use super::*;

    /// T21 验收：语言切换决策链 + 切换后翻译跟随（共享全局 locale）。
    #[test]
    fn locale_switch() {
        // 优先级：--locale > DTK_LOCALE > 系统 > zh-CN 基线。
        assert_eq!(
            resolve_locale(Some("en".into()), Some("zh-CN".into()), "zh-CN".into()),
            "en"
        );
        assert_eq!(
            resolve_locale(None, Some("en".into()), "zh-CN".into()),
            "en"
        );
        assert_eq!(
            resolve_locale(None, None, "zh-CN".into()),
            "zh-CN"
        );
        // 无系统 locale 信息（en）→ 保住中文视觉基线。
        assert_eq!(resolve_locale(None, None, "en".into()), "zh-CN");
        // 空串参数视为未提供。
        assert_eq!(resolve_locale(Some("".into()), None, "en".into()), "zh-CN");
        // 切换后 widgets 双目录翻译跟随（zh-CN = 中文基线）。
        widgets::i18n::set_locale("zh-CN");
        assert_eq!(widgets::i18n::t("dtk.dialog.ok"), "确定");
        assert_eq!(widgets::i18n::locale(), "zh-CN");
        widgets::i18n::set_locale("en");
        assert_eq!(widgets::i18n::t("dtk.dialog.ok"), "OK");
        // 复位基线，避免影响其他测试。
        widgets::i18n::set_locale("zh-CN");
    }
}

#[cfg(test)]
mod cli_tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    /// T22 验收：CLI 解析（--page/--scale/--smoke/--locale/--system-icons 等）
    /// 与错误路径（未知参数/缺值）。
    #[test]
    fn cli_smoke() {
        // 全参数解析。
        let c = parse_cli(args(&[
            "--page", "Slider", "--dark", "--system", "--compact", "--scale", "1.5",
            "--locale", "en", "--system-icons", "--smoke",
            "--screenshot", "/tmp/x.png", "--snap-distance", "80",
        ]))
        .unwrap();
        assert!(c.dark && c.system && c.compact && c.smoke && c.system_icons);
        assert_eq!(c.snap_distance, Some(80.0));
        let d = parse_cli(args(&["--desktop", "--widget", "clock", "--snap-distance", "120"]))
            .unwrap();
        assert!(d.desktop);
        assert_eq!(d.widget.as_deref(), Some("clock"));
        assert_eq!(d.snap_distance, Some(120.0));
        assert_eq!(c.page.as_deref(), Some("Slider"));
        assert_eq!(c.scale, Some(1.5));
        assert_eq!(c.locale.as_deref(), Some("en"));
        assert_eq!(c.screenshot.as_deref(), Some("/tmp/x.png"));
        // 缺省值。
        let c = parse_cli(args(&[])).unwrap();
        assert_eq!(c, Cli::default());
        // 未知参数 / 缺值 → Err（冒烟退出码路径：main 以 2 退出）。
        assert!(parse_cli(args(&["--nope"])).is_err());
        assert!(parse_cli(args(&["--page"])).is_err());
        assert!(parse_cli(args(&["--scale", "abc"])).is_err());
        // 边界：scale 必须在 (0, 8]（渲染器环境变量不接受非法 dpr）。
        assert!(parse_cli(args(&["--scale", "0"])).is_err());
        assert!(parse_cli(args(&["--scale", "-2"])).is_err());
        assert!(parse_cli(args(&["--scale", "99"])).is_err());
        assert!(parse_cli(args(&["--widget"])).is_err());
        assert!(parse_cli(args(&["--snap-distance", "abc"])).is_err());
        assert!(parse_cli(args(&["--snap-distance", "-1"])).is_err());
        assert_eq!(parse_cli(args(&["--scale", "8"])).unwrap().scale, Some(8.0));
    }
}
