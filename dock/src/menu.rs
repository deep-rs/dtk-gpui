//! 标题栏菜单模型转换与锚点几何（纯函数）。

use crate::protocol::MenuItem;

/// 把协议 `MenuItem` 转成 widgets 的 `TitlebarMenuItem`（供宿主渲染远端菜单）。
///
/// 叶子项的 `action` 若存在原样写入，`TitlebarMenu::on_item` 会直接回传这个
/// id；没有 action 的叶子回退到位置下标（调用方应保证协议叶子都带 action）。
pub fn to_titlebar_items(items: &[MenuItem]) -> Vec<widgets::TitlebarMenuItem> {
    items.iter().map(to_titlebar_item).collect()
}

fn to_titlebar_item(item: &MenuItem) -> widgets::TitlebarMenuItem {
    let mut out = widgets::TitlebarMenuItem::new(item.label.clone());
    if item.separator_before {
        out = out.separator_before();
    }
    if item.checked {
        out = out.checked(true);
    }
    if item.disabled {
        out = out.disabled(true);
    }
    if let Some(action) = item.action {
        out = out.action(action);
    }
    if !item.children.is_empty() {
        let children = item.children.iter().map(to_titlebar_item).collect::<Vec<_>>();
        out = out.children(children);
    }
    out
}

/// 宿主标题栏中某个菜单按钮的菜单面板 `right` 偏移（逻辑像素，相对窗口右缘）。
///
/// 标题栏右区布局顺序：`[菜单按钮0..n]`（host 在最左，随后是各远端面板）
/// `[窗口按钮...]`。宽度都为 `button_width`。菜单面板左缘对齐被点按钮左缘，
/// 即面板右偏移 = 该按钮左缘距窗口右缘的距离 − 菜单宽度。
pub fn menu_panel_right_inset(
    window_button_count: usize,
    menu_button_count: usize,
    menu_index: usize,
    button_width: f64,
    menu_width: f64,
) -> f64 {
    let idx = menu_index.min(menu_button_count.saturating_sub(1).max(0));
    let left_offset = (window_button_count + (menu_button_count - idx)) as f64 * button_width;
    left_offset - menu_width
}

/// 菜单按钮在右区中的左缘距窗口右缘的偏移（逻辑像素），用于 a11y/测试。
pub fn menu_button_left_inset(
    window_button_count: usize,
    menu_button_count: usize,
    menu_index: usize,
    button_width: f64,
) -> f64 {
    let idx = menu_index.min(menu_button_count.saturating_sub(1).max(0));
    (window_button_count + (menu_button_count - idx)) as f64 * button_width
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(label: &str, action: usize, checked: bool) -> MenuItem {
        MenuItem::new(label).action(action).checked(checked)
    }

    #[test]
    fn converts_submenu_checked_disabled_separator() {
        let model = vec![
            MenuItem::new("主题").children(vec![
                leaf("浅色", 10, false),
                leaf("深色", 11, true),
            ]),
            leaf("关于", 20, false).separator_before(),
            leaf("退出", 21, false).disabled(true),
        ];
        let items = to_titlebar_items(&model);
        assert_eq!(items.len(), 3);
        assert!(items[0].is_submenu());
        assert_eq!(items[0].children_items().len(), 2);
        assert_eq!(items[0].children_items()[1].action_id(), Some(11));
        assert!(items[0].children_items()[1].is_checked());
        assert_eq!(items[1].action_id(), Some(20));
        assert_eq!(items[2].action_id(), Some(21));
    }

    #[test]
    fn menu_anchor_aligns_panel_left_to_button_left() {
        // 3 window buttons + 1 host menu; width 50 each; menu 162 wide.
        // menu button left offset = 4*50 = 200; panel right inset = 200-162 = 38.
        assert_eq!(menu_panel_right_inset(3, 1, 0, 50.0, 162.0), 38.0);
        // 3 window buttons + host menu + one pane menu: pane menu index 1 is
        // immediately left of window buttons: left offset = 4*50 = 200.
        assert_eq!(menu_panel_right_inset(3, 2, 1, 50.0, 162.0), 38.0);
        // host menu index 0 shifts left by one more button: left = 5*50 = 250.
        assert_eq!(menu_panel_right_inset(3, 2, 0, 50.0, 162.0), 88.0);
        assert_eq!(menu_button_left_inset(3, 2, 0, 50.0), 250.0);
        assert_eq!(menu_button_left_inset(3, 2, 1, 50.0), 200.0);
    }
}
