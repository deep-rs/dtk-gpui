//! DTK 控件库（T10-T28 逐族实现）。
//!
//! 实现三分法：A=gpui-kit 组件+DTK 主题覆盖；B=gpui base 原语拼装；
//! C=纯自研 custom element。像素规格见 `.relay/PLAN.md` 关键规格速查。

mod flags;

// i18n! 须在 crate root 展开（生成 _rust_i18n_t 后端）；目录 widgets/locales/。
rust_i18n::i18n!("locales", fallback = "en");

pub mod a11y;
pub mod about;
pub mod alert;
pub mod border_beam;
pub mod breadcrumbbar;
pub mod buttons;
pub mod carousel;
pub mod audio_meter;
pub mod infobar;
pub mod timerdial;
pub mod timeline;
pub mod calendar;
pub mod colorpicker;
pub mod combobox;
pub mod comet;
pub mod dial;
pub mod dialogs;
pub mod dock;
pub mod drawer;
pub mod edits;
pub mod effects;
pub mod expander;
pub mod filedialog;
pub mod fileview_statusbar;
pub mod floating;
pub mod i18n;
pub mod iconview;
pub mod imageviewer;
pub mod inputs;
pub mod listview;
pub mod lyrics;
pub mod menu;
pub mod motion;
pub mod moments;
pub mod multiprogress;
pub mod navigationview;
pub mod platform_paths;
pub mod progress;
pub mod radialgauge;
pub mod scrollbar;
pub mod segmented;
pub mod selectors;
pub mod sizemode;
pub mod spectrum;
pub mod stackedwidget;
pub mod splitter;
pub mod tableview;
pub mod range_slider;
pub mod teachingtip;
pub mod tour;
pub mod tabwidget;
pub mod toolbar;
pub mod tabbar;
pub mod tooltip;
pub mod treeview;
pub mod window;
pub mod window_effects;
#[cfg(target_os = "linux")]
pub mod window_shape;

// a11y 语义层（M12）：控件用 `A11yExt` 统一设置 role/id/label。
pub use a11y::A11yExt;

// 动效语义组件（M13）：presence / selection_indicator / animated_number / collapse。
pub use motion::{
    AnimatedNumber, Collapse, IndicatorRect, Presence, PresenceState, SelectionIndicator,
    collapse_height, format_number, format_percent, lerp_rect, rect_for_selected,
};

// 互动动效组件（M14，ui-moments 风格）：墨滴开关 / 点赞爆发 / 复制按钮 /
// 长按确认 / 涟漪画板 / 潮汐进度；共享 motion 全局开关。
pub use moments::{
    CopyButton, HoldConfirm, InkSwitch, LikeBurst, RipplePad, TideProgress,
};
// 全局动效开关便捷导出（等价 widgets::motion::*）。
pub use motion::{
    enabled as motion_enabled, is_enabled as motion_switch_enabled,
    set_enabled as set_motion_enabled, set_enabled_global as set_motion_enabled_global,
};

// ABOUT_*_TIP 已 deprecated（T19 key 化）；兼容期保留 re-export。
#[allow(deprecated)]
pub use about::{
    ABOUT_ACKNOWLEDGEMENT_TEXT, ABOUT_ACKNOWLEDGEMENTS_TIP, ABOUT_COLUMN_GAP, ABOUT_COMPANY_GAP,
    ABOUT_CONTENT_MARGIN, ABOUT_DESCRIPTION_TIP, ABOUT_DIALOG_HEIGHT, ABOUT_DIALOG_WIDTH,
    ABOUT_FEATURE_GAP, ABOUT_FEATURE_TEXT, ABOUT_HOMEPAGE_TIP, ABOUT_LABEL_FONT_SIZE,
    ABOUT_LABEL_LINE_HEIGHT, ABOUT_LEFT_STRETCH, ABOUT_LEFT_TOP, ABOUT_LICENSE_TIP,
    ABOUT_LINK_ALPHA, ABOUT_LINK_B, ABOUT_LINK_G, ABOUT_LINK_R, ABOUT_LOGO_GAP, ABOUT_LOGO_SIZE,
    ABOUT_LOGO_SLOT_HEIGHT, ABOUT_MAIN_HEIGHT, ABOUT_OPEN_SOURCE_WORDS, ABOUT_PRODUCT_FONT_SIZE,
    ABOUT_PRODUCT_GAP, ABOUT_PRODUCT_LINE_HEIGHT, ABOUT_PRODUCT_NAME_HEIGHT,
    ABOUT_RED_DOT_DIAMETER, ABOUT_RED_DOT_SIZE, ABOUT_RIGHT_MARGIN, ABOUT_RIGHT_STRETCH,
    ABOUT_SECTION_GAP, ABOUT_TEXT_WIDTH, ABOUT_TIP_FONT_SIZE, ABOUT_TIP_LINE_HEIGHT,
    ABOUT_TITLE_ALPHA, ABOUT_TITLE_FONT_SIZE, ABOUT_TITLE_LINE_HEIGHT, ABOUT_TITLEBAR_HEIGHT,
    ABOUT_VERSION_TIP, AboutDialog, LICENSE_BACK_BUTTON_SIZE, LICENSE_BACK_BUTTON_TOP,
    LICENSE_BACK_GLYPH_H, LICENSE_BACK_GLYPH_W, LICENSE_BODY_FONT_SIZE, LICENSE_BODY_GAP,
    LICENSE_BODY_LINE_HEIGHT, LICENSE_DETAIL_MARGIN, LICENSE_DIALOG_HEIGHT, LICENSE_DIALOG_WIDTH,
    LICENSE_LINE_SLOT_HEIGHT, LICENSE_META_FONT_SIZE, LICENSE_META_LINE_HEIGHT,
    LICENSE_NAME_FONT_SIZE, LICENSE_NAME_GAP, LICENSE_NAME_LINE_HEIGHT, LICENSE_ROW_ARROW_H,
    LICENSE_ROW_ARROW_RIGHT, LICENSE_ROW_ARROW_SLOT, LICENSE_ROW_ARROW_W, LICENSE_ROW_FONT_SIZE,
    LICENSE_ROW_HEIGHT, LICENSE_ROW_LINE_HEIGHT, LICENSE_ROW_TEXT_LEFT, LICENSE_TITLE,
    LICENSE_TITLEBAR_GAP, LICENSE_TITLEBAR_HEIGHT, LICENSE_TITLEBAR_MARGIN, LicenseComponent,
    LicenseDialog, LicenseInfo, LicenseInfoError, LicensePage, about_acknowledgement_text,
    about_columns, about_label_color, about_link_color, about_red_dot_color, about_title_color,
    license_back_button_color, license_back_button_hover, license_line_color, license_row_hover,
    license_row_is_alternate, license_row_layers, license_text_color, license_text_width,
};

pub use alert::{
    ALERT_COLOR, ALERT_DEFAULT_DURATION_MS, ALERT_FONT_SIZE, ALERT_MAX_WIDTH_INSET, AlertControl,
    AlertMessageAlignment, AlertState, alert_background, alert_box_shadow, alert_color,
    alert_line_edit, alert_message_color, alert_message_gap_for, alert_message_max_width,
    alert_shadow_margins_for, alert_shadow_offset_y_for, alert_shadow_radius_for, alert_spin_box,
    alert_tooltip_background, alert_tooltip_border, alert_tooltip_radius_for, hide_alert_message,
    set_alert, show_alert_message,
};

// INPUT_DIALOG_*_TEXT / input_dialog_button_specs 已 deprecated（T19 key 化）；
// 兼容期保留 re-export（#[allow] 必须挂在整条 use 上，花括号内不允许属性）。
#[allow(deprecated)]
pub use audio_meter::{
    AUDIO_METER_CHANNEL_SPACING, AUDIO_METER_CLIP_DB, AUDIO_METER_DECAY_RATE,
    AUDIO_METER_INPUT_TIMEOUT_MS, AUDIO_METER_LABEL_FONT_SIZE, AUDIO_METER_MAX_CHANNELS,
    AUDIO_METER_MAX_DB, AUDIO_METER_MIN_DB, AUDIO_METER_PEAK_DECAY_RATE, AUDIO_METER_PEAK_HOLD_MS,
    AUDIO_METER_SEGMENT_COUNT, AUDIO_METER_SEGMENT_RADIUS, AUDIO_METER_SEGMENT_SPACING,
    AUDIO_METER_SCALE_INTERVAL, AUDIO_METER_SCALE_TICK_COUNT, AUDIO_METER_SCALE_TICK_LENGTH,
    AUDIO_METER_TICK_MAX_MS, AUDIO_METER_TICK_MS, AUDIO_METER_WARNING_DB, AudioLevelMeter,
    AudioMeterColorMode, AudioMeterCustomColors, AudioMeterLayout, AudioMeterRect,
    AudioMeterScaleMode, AudioMeterScalePosition, AudioMeterState,
    AudioMeterThemeColors, audio_meter_bounded_level, audio_meter_color_for_level,
    audio_meter_decay_step, audio_meter_disabled_alpha, audio_meter_has_motion,
    audio_meter_apply_input, audio_meter_layout, audio_meter_level_ratio,
    audio_meter_linear_to_db, audio_meter_minimum_size, audio_meter_mix_color,
    audio_meter_normalize_custom_scale, audio_meter_scale_label, audio_meter_scale_values,
    audio_meter_segment_geometry, audio_meter_theme_colors,
};
pub use infobar::{
    INFO_BAR_ACTION_BUTTON_HEIGHT, INFO_BAR_ACTION_BUTTON_H_PADDING,
    INFO_BAR_ACTION_BUTTON_MIN_WIDTH, INFO_BAR_ACTION_FONT_PX, INFO_BAR_ANIMATION_MS,
    INFO_BAR_CLOSE_BUTTON_MARGIN, INFO_BAR_CLOSE_BUTTON_SIZE, INFO_BAR_CLOSE_PEN,
    INFO_BAR_CONTENT_LEFT_PADDING, INFO_BAR_CORNER_RADIUS, INFO_BAR_ELEMENT_POSITION_MS,
    INFO_BAR_ELEMENT_TRANSITION_MS, INFO_BAR_FLYOUT_SHADOW_BORDER, INFO_BAR_HOST_DEFAULT_TIMEOUT_MS,
    INFO_BAR_HOST_MARGIN, INFO_BAR_HOST_MAXIMUM_WIDTH, INFO_BAR_HOST_MINIMUM_WIDTH,
    INFO_BAR_HOST_SPACING, INFO_BAR_HOST_TICK_MS, INFO_BAR_HORIZONTAL_ACTION_LEADING,
    INFO_BAR_HORIZONTAL_ACTION_TOP, INFO_BAR_HORIZONTAL_MESSAGE_LEADING,
    INFO_BAR_HORIZONTAL_TITLE_TOP, INFO_BAR_ICON_SIZE, INFO_BAR_ICON_TOP_MARGIN,
    INFO_BAR_ICON_TRAILING_MARGIN, INFO_BAR_MESSAGE_FONT_PX, INFO_BAR_MIN_HEIGHT,
    INFO_BAR_POPUP_MAX_HEIGHT, INFO_BAR_POPUP_MESSAGE_MAX_LINES, INFO_BAR_TITLE_FONT_PX,
    INFO_BAR_VERTICAL_ACTION_TOP, INFO_BAR_VERTICAL_BOTTOM_PADDING, INFO_BAR_VERTICAL_MESSAGE_TOP,
    INFO_BAR_VERTICAL_TOP_PADDING, InfoBar, InfoBarHost, InfoBarHostState, InfoBarPosition,
    InfoBarSeverity, InfoBarState, info_bar_border_color, info_bar_element_ease,
    info_bar_enter_direction, info_bar_fit_count, info_bar_horizontal_height,
    info_bar_inverse_text_is_white, info_bar_natural_width, info_bar_pause_remaining,
    info_bar_position_x, info_bar_popup_info_background, info_bar_resolve_timeout,
    info_bar_severity_background, info_bar_severity_color, info_bar_stack_positions,
    info_bar_surface_height, info_bar_surface_width, info_bar_use_horizontal,
    info_bar_vertical_height,
};
pub use dock::{
    dock_area_thickness, dock_clamp_size, dock_content_rect, dock_floating_rect, dock_hit_zone,
    dock_panel_rects, dock_title_button_rects, DockAllowedAreas, DockArea, DockFeatures,
    DockPanel, DockState, DockWidget, DOCK_BUTTON_MARGIN, DOCK_BUTTON_SIZE,
    DOCK_DEFAULT_PANEL_SIZE, DOCK_EDGE_MARGIN, DOCK_FLOAT_CASCADE, DOCK_MIN_PANEL_SIZE,
    DOCK_SEPARATOR, DOCK_TITLE_BAR_HEIGHT,
};
// 兼容性再导出：这些旧符号已标记 deprecated，保留给旧调用方，不再提示。
#[allow(deprecated)]
pub use dialogs::{
    CONTENTS_MARGINS, CONTENTS_SPACING, CONTENT_DIALOG_BODY_FONT_SIZE, CONTENT_DIALOG_BODY_LINE_HEIGHT,
    CONTENT_DIALOG_BUTTON_MARGIN_V, CONTENT_DIALOG_BUTTON_MIN_WIDTH, CONTENT_DIALOG_BUTTON_SPACING,
    CONTENT_DIALOG_CONTENT_BUTTON_GAP, CONTENT_DIALOG_DEFAULT_WIDTH, CONTENT_DIALOG_MAX_WIDTH,
    CONTENT_DIALOG_MIN_WIDTH, CONTENT_DIALOG_PADDING, CONTENT_DIALOG_RADIUS, CONTENT_DIALOG_SHADOW_MARGIN,
    CONTENT_DIALOG_TITLE_CONTENT_GAP, CONTENT_DIALOG_TITLE_FONT_SIZE, CONTENT_DIALOG_TITLE_LINE_HEIGHT,
    DIALOG_BORDER_RADIUS, DIALOG_BUTTON_MARGIN,
    DIALOG_BUTTON_SPACING, DIALOG_CLOSE_ICON_SIZE, DIALOG_CLOSE_RADIUS, DIALOG_CLOSE_SIZE,
    DIALOG_CONTENT_MARGIN, DIALOG_CONTENT_SPACING, DIALOG_DEFAULT_HEIGHT, DIALOG_DEFAULT_WIDTH,
    DIALOG_ICON_SIZE, DIALOG_ICON_SIZE_COMPACT, DIALOG_MESSAGE_ALPHA, DIALOG_MESSAGE_FONT_SIZE,
    DIALOG_SEPARATOR_HEIGHT, DIALOG_SEPARATOR_HEIGHT_COMPACT, DIALOG_SEPARATOR_WIDTH,
    DIALOG_TEXT_LINE_HEIGHT, DIALOG_TEXT_SPACING, DIALOG_TITLE_ALPHA, DIALOG_TITLE_FONT_SIZE,
    DIALOG_TITLEBAR_HEIGHT, DIALOG_TITLEBAR_HEIGHT_COMPACT, ContentDialog, ContentDialogButton,
    ContentDialogResult, ContentDialogSlot, Dialog, DialogButton, DialogButtonKind,
    Frame, HorizontalLine, INPUT_DIALOG_CANCEL_TEXT, INPUT_DIALOG_OK_TEXT, InputDialog,
    LINE_SLOT_SIZE, MESSAGE_BOX_BUTTON_SPACING, MESSAGE_BOX_GRID_SPACING, MESSAGE_BOX_ICON_SIZE,
    MESSAGE_BOX_ICON_TEXT_GAP, MESSAGE_BOX_INFO_MARGINS_V, MESSAGE_BOX_MARGIN,
    MESSAGE_BOX_NOICON_TEXT_INDENT, MessageBox, MessageBoxIcon, StandardButton, StandardButtons,
    VerticalLine, content_dialog_border_color, content_dialog_button_order, dialog_button_gap,
    content_dialog_shadow_layers, content_dialog_width_for, dialog_frame_color, dialog_height_for,
    dialog_icon_size_for, dialog_line_color, dialog_message_color, dialog_separator_height_for,
    dialog_title_color, dialog_titlebar_height_for, dialog_width_for, input_dialog_button_spec_keys,
    input_dialog_button_specs, line_offset_in_slot, message_box_button_order,
    message_box_buttons_gap,
};

pub use drawer::{
    add_expand,
    arrow_icon_name,
    collapse_targets,
    drawer_bottom_separator_visible,
    drawer_content_height,
    drawer_frame_color,
    drawer_height,
    drawer_radius_for,
    drawer_separator_blended,
    drawer_separator_color,
    ease_in_quad,
    header_height_for,
    next_expand_id,
    remove_expand,
    set_animation_duration,
    set_animation_enabled,
    set_expand,
    set_expanded_separator_visible,
    set_id,
    set_separator_visible,
    switch_slot_size,
    switch_slot_top,
    toggle_expand,
    ArrowLineDrawer,
    Drawer,
    DrawerGroupState,
    DrawerState,
    HeaderLine,
    SwitchLineExpand,
    CONTENT_HEADER_HEIGHT,
    DRAWER_ANIMATION_MS,
    DRAWER_ARROW_ICON_SIZE,
    DRAWER_ARROW_POINTS,
    DRAWER_ARROW_STROKE_WIDTH,
    DRAWER_BORDER_WIDTH,
    DRAWER_HEADER_BLEED,
    DRAWER_HEADER_FONT_SIZE,
    DRAWER_HEADER_LINE_HEIGHT,
    DRAWER_SEPARATOR_HEIGHT,
    EXPAND_HEADER_HEIGHT,
    HEADER_LEFT_MARGIN,
    HEADER_RIGHT_MARGIN,
    SWITCH_FOCUS_MARGIN,
};
pub use edits::{
    append_crumbs,
    crumb_frame_margins,
    crumb_gradient,
    crumb_intrinsic_size,
    crumb_panel_margin,
    crumb_radius_for,
    crumb_visual_size,
    ipv4_focus,
    ipv4_from_text,
    ipv4_masked_text,
    ipv4_segment_is_valid,
    ipv4_text,
    key_label_background,
    key_label_min_height_for,
    key_label_shadow,
    key_sequence_parts,
    key_sequence_start_recording,
    key_sequence_text,
    parse_key_sequence,
    qt_key_name,
    qt_modifier_names,
    remove_crumb_at,
    replace_writing,
    set_ipv4_masked,
    simplify_text,
    split_crumb_text,
    Crumb,
    CrumbEdit,
    CrumbEditState,
    CrumbTagColor,
    Ipv4LineEdit,
    Ipv4LineEditState,
    KeySequenceEdit,
    KeySequenceEditState,
    KeySequenceEvent,
    CRUMB_DEFAULT_SPLITTER,
    CRUMB_EDIT_FONT_SIZE,
    CRUMB_EDIT_LINE_HEIGHT,
    CRUMB_GRADIENTS,
    CRUMB_GRADIENT_COUNT,
    CRUMB_OBJECT_LEFT_MARGIN,
    CRUMB_OBJECT_TOP_MARGIN,
    IPV4_SEGMENT_COUNT,
    IPV4_SEGMENT_PATTERN,
    KEY_SEQUENCE_FONT_SIZE,
    KEY_SEQUENCE_HINT,
    KEY_SEQUENCE_HINT_FONT_SIZE,
    KEY_SEQUENCE_LINE_HEIGHT,
    KEY_SEQUENCE_MAX_KEYS,
};
pub use inputs::{
    EchoMode,
    FileDialogMode,
    SpinBoxLogic,
    SuggestSideButton,
    file_chooser_edit,
    file_chooser_edit_with,
    line_edit,
    line_edit_height_for,
    line_edit_with,
    new_echo,
    password_edit,
    password_edit_with,
    search_edit,
    search_edit_sized,
    search_edit_with,
    side_button_width_for,
    spin_box,
    spin_box_with,
    sync_password_masked,
    text_edit,
    text_edit_with,
    ICON_FOLDER_OPEN,
    ICON_PASSWORD_HIDE,
    ICON_PASSWORD_SHOW,
    ICON_SEARCH,
    SEARCH_ICON_EDITING_X,
    SPIN_BOX_DEFAULT_WIDTH,
    SPIN_BOX_FONT_HEIGHT,
    SPIN_BOX_FRAME_WIDTH,
    SpinBox,
    SpinBoxArrangement,
    SpinBoxGlyph,
    SpinBoxRects,
    UNDERLINE_DEFAULT_HEIGHT,
    UNDERLINE_FOCUSED_HEIGHT,
    line_edit_underline,
    line_edit_underline_with,
    spin_box_button_size,
    spin_box_rects,
    spin_box_step,
    spin_box_step_text,
    spin_box_vertical_button_height,
};
pub use effects::{
    TickDirection,
    TickEffect,
    WaterProgressState,
    start_water_progress,
    stop_water_progress,
    tick_duration_ms,
    tick_offsets,
    water_back_offset,
    water_box_shadow,
    water_front_offset,
    water_gradient_end,
    water_gradient_start,
    water_image_size,
    water_level_y,
    water_percent_font,
    water_pop_color,
    water_pop_x,
    water_pop_y,
    water_progress,
    water_text_font,
    water_wave_color,
    wave_y_at,
    TICK_DEFAULT_SPEED,
    WATER_ANIMATION_CYCLE_S,
    WATER_BACK_SPEED,
    WATER_FRONT_SPEED,
    WATER_IMAGE_HEIGHT_RATIO,
    WATER_IMAGE_WIDTH_RATIO,
    WATER_MIN_SIZE,
    WATER_POPS,
    WATER_POP_SPEED,
    WATER_SVG_HEIGHT,
    WATER_SVG_WIDTH,
    WATER_TIMER_MS,
    WAVE_Y_TABLE,
    liquid_gauge,
    liquid_gauge_amplitude,
    liquid_gauge_baseline,
    liquid_gauge_display_text,
    liquid_gauge_edge_attenuation,
    liquid_gauge_inner_bounds,
    liquid_gauge_outer_bounds,
    liquid_gauge_phase_step,
    liquid_gauge_text_pixel_size,
    liquid_gauge_value_fraction,
    liquid_gauge_wavelength,
    liquid_shape_points,
    liquid_shape_span_at,
    liquid_wave_polygon,
    liquid_wave_y,
    set_liquid_gauge_playing,
    LiquidGaugeRect,
    LiquidGaugeShape,
    LiquidGaugeState,
    LIQUID_GAUGE_DEFAULT_AMPLITUDE,
    LIQUID_GAUGE_DEFAULT_DURATION_MS,
    LIQUID_GAUGE_DEFAULT_OUTLINE_DISTANCE,
    LIQUID_GAUGE_DEFAULT_OUTLINE_WIDTH,
    LIQUID_GAUGE_DEFAULT_SECONDARY_OPACITY,
    LIQUID_GAUGE_DEFAULT_SIZE,
    LIQUID_GAUGE_DEFAULT_WAVE_COUNT,
    LIQUID_GAUGE_DISABLED_ALPHA,
    LIQUID_GAUGE_FRAME_MS,
    LIQUID_GAUGE_MIN_SIZE,
    LIQUID_GAUGE_WAVE_HEIGHT_RATIO,
};
pub use comet::{
    comet_particle,
    comet_particle_count,
    comet_playhead_x,
    comet_ratio_at,
    comet_track_inset,
    start_comet_progress,
    stop_comet_progress,
    CometParticle,
    CometProgress,
    CometProgressState,
    COMET_DEFAULT_HEIGHT,
    COMET_DEFAULT_WIDTH,
    COMET_DOT_GAP,
    COMET_DRAG_PARTICLES_PER_SECOND,
    COMET_MAX_PARTICLES,
    COMET_PARTICLES_PER_SECOND,
    COMET_TIMER_MS,
    COMET_TRACK_INSET_RATIO,
};
pub use filedialog::{
    FileDialog,
    FileDialogMetrics,
    FileEntry,
    FileEntryKind,
    FileFilter,
    FileGlyph,
    FileHistory,
    FileSidebarKey,
    FileViewMode,
    entry_icon_name,
    file_accept_text,
    file_count_text,
    file_dialog_accept_colors,
    file_dialog_border,
    file_dialog_button_bg,
    file_dialog_chrome_bg,
    file_dialog_clear_circle,
    file_dialog_content_bg,
    file_dialog_edit_bg,
    file_dialog_footer_bg,
    file_dialog_metrics,
    file_dialog_selected_color,
    file_dialog_selection_bg,
    file_dialog_separator,
    file_dialog_sidebar_bg,
    file_dialog_slider_track,
    file_dialog_text_color,
    file_dialog_tile_bg,
    file_dialog_title,
    file_dialog_title_color,
    file_grid_card_rect,
    file_grid_columns,
    file_grid_index_at,
    file_name_label,
    file_sidebar_index_at,
    filter_entry_indices,
    format_size,
    glob_match,
    glyph_paths,
    joined_path,
    scan_directory,
    sort_file_entries,
    xdg_user_dir,
    DialogRect,
    FD_HEIGHT,
    FD_WIDTH,
    FD_RADIUS,
};
pub use selectors::{
    CheckBox,
    RadioButton,
    Slider,
    SliderOrientation,
    SwitchButton,
    TriState,
    CHECKBOX_CHECKED_RADIUS,
    CHECKBOX_CHECKED_SIZE,
    CHECKBOX_INDICATOR_SIZE,
    RADIO_INDICATOR_SIZE,
    SELECTOR_DISABLED_OPACITY,
    SELECTOR_LEFT_INSET,
    SELECTOR_ROW_HEIGHT,
    SELECTOR_SPACING,
    SLIDER_GROOVE_HEIGHT,
    SLIDER_HANDLE_LENGTH,
    SLIDER_HANDLE_THICKNESS,
    SLIDER_ICON_SIZE,
    SLIDER_MARGIN,
    SLIDER_ROW_HEIGHT,
    SLIDER_TICK_LENGTH,
    SLIDER_TICK_STRIP_HEIGHT,
    SWITCH_FOCUS_RESERVE,
    slider,
    slider_handle_offset,
    slider_handle_size,
    slider_ratio,
    slider_snap,
    slider_tick_positions,
    slider_tick_x,
    switch_button_size_for,
    switch_groove_color,
    switch_groove_size_for,
    switch_handle_off_color,
    switch_handle_size_for,
};
pub use listview::{
    BackgroundType,
    CornerRadii,
    ItemPosition,
    ListView,
    ListViewState,
    BOUNCE_BACK_MS,
    BOUNCE_FORWARD_MS,
    LIST_ICON_SIZE,
    LIST_ITEM_HEIGHT,
    LIST_ITEM_WIDTH,
    bounce_delta,
    delegate_margins,
    in_quart,
    item_background_hover,
    item_corner_radii,
    item_position,
};
pub use iconview::{
    IconItemState, IconRect, IconView, IconViewItem, IconViewState, DEFAULT_ICON_GRID_WIDTH_LEVEL,
    DEFAULT_ICON_SIZE_LEVEL, ICON_GRID_DENSITY_MAX, ICON_GRID_DENSITY_MIN, ICON_GRID_DENSITY_STEP,
    ICON_HORIZONTAL_MARGIN, ICON_MODE_BACK_RADIUS_COEFFICIENT, ICON_MODE_COLUMN_PADDING,
    ICON_MODE_ICON_SPACING, ICON_MODE_RECT_RADIUS, ICON_MODE_TEXT_PADDING, ICON_SIZE_LARGE_STEP,
    ICON_SIZE_MAX, ICON_SIZE_MIDDLE, ICON_SIZE_MIN, ICON_SIZE_NORMAL_STEP, ICON_TEXT_LINE_HEIGHT,
    ICON_TEXT_SIZE, ICON_VIEW_SPACING, icon_background_radius, icon_column_count,
    icon_column_margin, icon_grid_densities, icon_grid_pitch, icon_grid_width_for_level,
    icon_horizontal_margin, icon_item_background_color, icon_item_background_rect,
    icon_item_base_height, icon_item_height, icon_item_icon_rect, icon_item_label_rect,
    icon_item_rect, icon_item_width, icon_size_for_level, icon_size_levels,
    icon_vertical_top_margin, qcolor_lighter,
};
pub use fileview_statusbar::{
    count_message, fill_template, selection_message, size_string, FileViewStatusBar,
    FileViewStatusBarState, StatusBarStrings, STATUS_BAR_BOTTOM_MARGIN,
    STATUS_BAR_CENTER_SPACING, STATUS_BAR_CONTENT_HEIGHT, STATUS_BAR_HEIGHT,
    STATUS_BAR_RIGHT_MARGIN, STATUS_BAR_SCALING_INITIAL_MAX, STATUS_BAR_SCALING_SLIDER_WIDTH,
    STATUS_BAR_SCALING_STRETCH_HEIGHT, STATUS_BAR_SCALING_STRETCH_MAX_WIDTH,
    STATUS_BAR_SPINNER_SIZE, STATUS_BAR_TIP_FONT_SIZE, STATUS_BAR_TIP_MIN_WIDTH,
};
pub use progress::{
    ColoredProgressBar,
    IndeterminateProgressBar,
    ProgressBar,
    Spinner,
    SpinnerSize,
    INDETERMINATE_BLOCK_WIDTH,
    INDETERMINATE_SPOT_MS,
    INDETERMINATE_SPOT_WIDTH,
    INDETERMINATE_SPEED,
    PROGRESS_HEIGHT,
    PROGRESS_RADIUS,
    PROGRESS_WIDTH,
    SPINNER_TRAIL_OPACITIES,
    colored_progress_color,
    indeterminate_block_cycle_ms,
    indeterminate_block_x,
    indeterminate_block_border_color,
    indeterminate_radius,
    indeterminate_spot_color,
    indeterminate_spot_x,
    indeterminate_track_color,
    progress_fill_ratio,
    progress_gradient_color,
    progress_shadow_color,
    progress_track_color,
    spinner_circle_positions,
    spinner_cycle_ms,
    spinner_geometry,
    CIRCLE_DEFAULT_LINE_WIDTH,
    CIRCLE_DEFAULT_VALUE,
    CircleProgress,
    circle_auto_title_size,
    circle_auto_value_size,
    circle_center_inset,
    circle_chunk_sweep_deg,
    circle_default_background_color,
    circle_default_chunk_color,
    circle_format_text,
    circle_progress_geometry,
    circle_progress_ratio,
    circle_title_text_color,
};
pub use buttons::{
    BrushRole, BrushState, ButtonBox, ButtonBoxButton, ButtonColors, ButtonGlyph, ButtonKind,
    CommandLinkButton, FloatingButton, IconButton, PushButton, SuggestButton, ToolButton,
    ToolButtonStyle, WarningButton, button_box_alphas, button_geometry,
    button_minimized_size_for, disabled_color, frame_radius_for, generated_brush,
    resolve_button_colors, tool_button_checked_bg, tool_button_overlay_bg,
};
pub use colorpicker::{
    checker_cell_blank, checker_color, flyout_shadow_layers, flyout_stroke_color,
    flyout_surface_color, fluent_palette_colors, gradient_handle_center,
    gradient_inner_radius_target, gradient_value_at, hex_for_picker, palette_cell_rects,
    parse_hex_digits, picker_fallback_page, picker_visible_pages, rgba_from_hsv, hsv_from_rgba,
    spectrum_image, strip_gradient_image, ColorChangeCb, ColorPicker, ColorPickerButton,
    ColorPickerDialog, ColorPickerState, GradientSlider, GradientSliderState, GradientSpec,
    PickerHsv, PickerPage, PickerRgba, PickerRepresentation, SpectrumShape,
    PICKER_ALPHA_THICKNESS, PICKER_BUTTON_ARROW_WIDTH, PICKER_BUTTON_HEIGHT,
    PICKER_BUTTON_SWATCH_RADIUS, PICKER_BUTTON_WIDTH, PICKER_CHANNEL_INPUT_WIDTH,
    PICKER_CHANNEL_LABEL_WIDTH, PICKER_CHANNEL_THICKNESS, PICKER_CHECKER_SIZE,
    PICKER_DIALOG_BUTTON_GAP, PICKER_DIALOG_BUTTON_HEIGHT, PICKER_DIALOG_MIN_WIDTH,
    PICKER_DIALOG_PADDING, PICKER_DIALOG_TITLE_FONT, PICKER_FLYOUT_RADIUS, PICKER_FLYOUT_WIDTH,
    PICKER_MARKER_RADIUS, PICKER_PALETTE_COLUMNS, PICKER_PALETTE_GAP, PICKER_PALETTE_PAGE_HEIGHT,
    PICKER_PALETTE_ROWS, PICKER_SHADOW_MARGIN, PICKER_SHADE_RADIUS, PICKER_SHADE_STRIP_HEIGHT,
    PICKER_SPECTRUM_HEIGHT, PICKER_SPECTRUM_PAGE_TOP, PICKER_SPECTRUM_RADIUS,
    GRADIENT_GROOVE_INSET, GRADIENT_GROOVE_RADIUS, GRADIENT_GROOVE_THICKNESS,
    GRADIENT_HANDLE_DIAMETER, GRADIENT_HANDLE_RADIUS, GRADIENT_HANDLE_SHADOW_WIDTH,
    GRADIENT_INNER_HOVERED, GRADIENT_INNER_NORMAL, GRADIENT_INNER_PRESSED, GRADIENT_PAGE_STEP,
    GRADIENT_WHEEL_LINES,
};
pub use combobox::{
    COMBO_ARROW_WIDTH, COMBO_DEFAULT_WIDTH, COMBO_ITEM_HEIGHT, COMBO_MAX_VISIBLE_ITEMS,
    COMBO_POPUP_GAP, COMBO_POPUP_PADDING, COMBO_POPUP_RADIUS, COMBO_TEXT_LEFT, COMBO_TEXT_RIGHT,
    ComboBox, ComboBoxModel, ComboBoxState, EditableComboBox, EditableComboBoxState,
    combo_popup_shadow,
};

pub use dial::{
    DIAL_DEFAULT_SIZE, DIAL_DOT_RADIUS, DIAL_DOTS_SEGMENTS, DIAL_HANDLE_SHADOW_WIDTH,
    DIAL_THUMB_INNER_HOVER, DIAL_THUMB_INNER_PRESSED, DIAL_THUMB_INNER_REST, DIAL_VALUE_FONT_SIZE,
    Dial, DialState, DialStyle, dial_angle_for_value, dial_clamp_value, dial_dot_active,
    dial_dot_angle, dial_format_value_default, dial_knob_radius, dial_point_in_thumb, dial_polar,
    dial_radius, dial_shadow_radius, dial_span_angle, dial_start_angle, dial_thumb_inner_factor,
    dial_thumb_outer_radius, dial_thumb_track_radius, dial_track_radius, dial_value_at_point,
};

pub use expander::{
    EXPANDER_CARD_FILL_ALPHA_DARK, EXPANDER_CARD_FILL_ALPHA_LIGHT, EXPANDER_CHEVRON_BUTTON_SIZE,
    EXPANDER_CHEVRON_CONTENT_SPACING, EXPANDER_CHEVRON_GLYPH_HH, EXPANDER_CHEVRON_GLYPH_HW,
    EXPANDER_CHEVRON_TRAILING_MARGIN, EXPANDER_COLLAPSE_MS, EXPANDER_CONTENT_PADDING,
    EXPANDER_CORNER_RADIUS, EXPANDER_EXPAND_MS, EXPANDER_FOCUS_INSET, EXPANDER_HEADER_MIN_HEIGHT,
    EXPANDER_MIN_WIDTH, EXPANDER_TEXT_TRAILING, ExpandDirection, Expander, ExpanderState,
    expander_animation_ms, expander_card_background, expander_card_border, expander_chevron_angle,
    expander_chevron_hover, expander_chevron_points, expander_chevron_press,
    expander_header_radii, expander_stack_top, expander_viewport_height, set_expander_animation_enabled,
    set_expander_direction, set_expander_expanded, toggle_expander,
};
pub use border_beam::{
    border_beam_inset, border_beam_lighter, border_beam_mix_color, border_beam_point_at,
    border_beam_progress_step, border_beam_radius, border_beam_round_rect_length,
    border_beam_segment_color, border_beam_segment_count, border_beam_segments,
    border_beam_visible_length, set_border_beam_playing, BorderBeam, BorderBeamButton,
    BorderBeamDirection, BorderBeamSegment, BorderBeamState, BorderBeamTheme, BorderBeamThemeMode,
    BORDER_BEAM_BUTTON_MIN_HEIGHT, BORDER_BEAM_BUTTON_MIN_WIDTH, BORDER_BEAM_DEFAULT_DURATION_MS,
    BORDER_BEAM_DEFAULT_LENGTH, BORDER_BEAM_DEFAULT_RADIUS, BORDER_BEAM_DEFAULT_SIZE_HEIGHT,
    BORDER_BEAM_DEFAULT_SIZE_WIDTH, BORDER_BEAM_DEFAULT_WIDTH, BORDER_BEAM_DISABLED_ALPHA,
    BORDER_BEAM_FRAME_MS, BORDER_BEAM_MAX_BEAMS, BORDER_BEAM_MIN_SIZE, BORDER_BEAM_SEGMENT_PX,
};
pub use breadcrumbbar::{
    BREADCRUMB_BAR_MIN_HEIGHT, BREADCRUMB_FOCUS_INSET, BREADCRUMB_FONT_SIZE,
    BREADCRUMB_HOVER_INSET, BREADCRUMB_ITEM_CORNER_RADIUS, BREADCRUMB_ITEM_H_PADDING,
    BREADCRUMB_ITEM_HEIGHT, BREADCRUMB_OVERFLOW_MIN_WIDTH, BREADCRUMB_SECONDARY_ALPHA,
    BREADCRUMB_SEPARATOR_ALPHA, BREADCRUMB_SEPARATOR_WIDTH, BreadcrumbBar, BreadcrumbBarState,
    BreadcrumbNavKey, BreadcrumbPlacement, breadcrumb_chevron_points, breadcrumb_hover_bg,
    breadcrumb_item_text_color, breadcrumb_item_width, breadcrumb_layout, breadcrumb_nav_step,
    breadcrumb_overflow_first, breadcrumb_press_bg, breadcrumb_separator_color,
    breadcrumb_size_hint_width, set_breadcrumb_bar_items,
};
pub use navigationview::{
    nav_arrow_angle, nav_arrow_zone_hit, nav_chevron_points, nav_find_id, nav_find_page,
    nav_flip_selection, nav_hamburger_color, nav_hamburger_length, nav_indicator_inset,
    nav_indicator_segments, nav_subtle_hover, nav_subtle_pressed, nav_text_left,
    nav_text_switch_width, nav_top_ancestor, flatten_nav, NavDirection, NavIndicatorPhase,
    NavIndicatorState, NavItem, NavPaneState, NavRow, NavSeg, NavigationView,
    NavigationViewState,
    NAV_ARROW_BOX_W, NAV_ARROW_GLYPH_HH, NAV_ARROW_GLYPH_HW, NAV_ARROW_RESERVE,
    NAV_ARROW_RIGHT_INSET, NAV_ARROW_ZONE, NAV_BRANCH_MS, NAV_CARD_INSET, NAV_CARD_RADIUS,
    NAV_COMPACT_WIDTH, NAV_EXPANDED_WIDTH, NAV_FOOTER_MARGINS, NAV_HAMBURGER_GAP,
    NAV_HAMBURGER_PRESSED, NAV_HAMBURGER_PRESS_ALPHA, NAV_HAMBURGER_REST,
    NAV_HAMBURGER_THICKNESS, NAV_ICON_SIZE, NAV_ICON_SLOT_W, NAV_INDENT, NAV_INDICATOR_INSET_DIV,
    NAV_INDICATOR_RADIUS, NAV_INDICATOR_W, NAV_INDICATOR_X, NAV_MAIN_MARGINS, NAV_MAIN_SPACING,
    NAV_ROW_HEIGHT, NAV_TEXT_INSET, NAV_TEXT_LEFT_ICON, NAV_TOGGLE_PRESS_MS,
    NAV_TOGGLE_RELEASE_MS, NAV_WIDTH_MS,
};




pub use lyrics::{
    parse_lrc, lyrics_distance_alpha, lyrics_edge_alpha, lyrics_estimated_text_width,
    lyrics_font_px, lyrics_is_meta_line, lyrics_layout, lyrics_level_metrics,
    lyrics_line_index_at, lyrics_line_progress, lyrics_line_y, lyrics_out_cubic,
    lyrics_single_line_index, lyrics_target_scroll, lyrics_wrapped_height, LyricLine,
    LyricsLayout, LyricsState, LyricsViewMode, LyricsWidget, LYRICS_DEFAULT_FONT_LEVEL,
    LYRICS_DEFAULT_KARAOKE, LYRICS_DEFAULT_SCROLL_MS, LYRICS_FADE_DISTANCE, LYRICS_TICK_MS,
    LYRICS_USER_SCROLL_RESET_MS, LYRICS_WHEEL_STEP,
};

pub use menu::{
    ContextMenuArea, DropdownMenuArea, MENU_REVEAL_MS, MENU_SNAP_MARGIN, MENUBAR_HEIGHT,
    MENUBAR_HIGHLIGHT_INSET, MENUBAR_HIGHLIGHT_RADIUS, MENUBAR_TEXT_PADDING, MenuBar, MenuBarItem,
    MenuBuilder, PopupMenu, PopupMenuItem, reveal_height, reveal_upward,
};
pub use radialgauge::{
    radial_gauge_endpoint_extension, radial_gauge_label_font_size, radial_gauge_label_value,
    radial_gauge_major_tick_count, radial_gauge_minor_tick_count, radial_gauge_mix_color,
    radial_gauge_point_at, radial_gauge_position_from_point, radial_gauge_scale_radius,
    radial_gauge_section_arc, radial_gauge_sweep_angle, radial_gauge_tick_angle,
    radial_gauge_title_font_size, radial_gauge_title_offset, radial_gauge_value_center_y,
    radial_gauge_value_font_size, radial_gauge_value_fraction, radial_gauge_value_text,
    multi_radial_item_radius, multi_radial_label_font_size, multi_radial_needle_center,
    multi_radial_progress_order, multi_radial_scale_radius, multi_radial_short_number,
    multi_radial_tick_outer_radius, multi_radial_value_text, MultiRadialGauge,
    MultiRadialGaugeItem, MultiRadialGaugeState,
    RadialCap, RadialGauge, RadialGaugeRange, RadialGaugeState, RadialNeedleStyle,
    RadialScaleMode, RadialValuePosition, RADIAL_GAUGE_DEFAULT_SIZE,
    RADIAL_GAUGE_ENDPOINT_EXTENSION, RADIAL_GAUGE_MAX_MAJOR_TICKS, RADIAL_GAUGE_MAX_TICKS,
    RADIAL_GAUGE_MIN_SIZE, RADIAL_GAUGE_TICK_MS,
};

pub use multiprogress::{
    MULTI_RING_DEFAULT_ANIMATION_MS, MULTI_RING_DEFAULT_MAXIMUM, MULTI_RING_DEFAULT_PADDING,
    MULTI_RING_DEFAULT_SIZE, MULTI_RING_DEFAULT_SPACING, MULTI_RING_DEFAULT_WIDTH,
    MULTI_RING_LINE_HEIGHT, MULTI_RING_MIN_SIZE, MultiProgressRing, MultiProgressRingItem, RingCap,
    ring_arc_start_deg, ring_badge_width, ring_content_half_width, ring_detail_font_size,
    ring_details_height, ring_fraction, ring_is_visible, ring_outer_radius, ring_radius,
    ring_row_height, ring_row_spacing, ring_row_top, ring_sweep_deg, ring_text_height,
    ring_value_text,
};
pub use scrollbar::{
    SCROLLBAR_FADE_DURATION_MS, SCROLLBAR_FADE_PAUSE_MS, SCROLLBAR_FADE_TICK_MS,
    SCROLLBAR_FADE_TOTAL_MS, SCROLLBAR_HANDLE_MARGIN, SCROLLBAR_HANDLE_SPACING,
    SCROLLBAR_HOVER_TRANSITION_MS, SCROLLBAR_MIN_HANDLE, SCROLLBAR_STRIP_WIDTH, ScrollArea,
    ScrollAreaState, ScrollBar, ScrollBarPhase, ScrollDrag, fade_opacity, handle_cross_offset,
    handle_length, handle_offset, handle_thickness, handle_thickness_progress, pos_ratio,
    reveal_scrollbar, scrollbar_fill, scrollbar_fill_progress, scrollbar_inside_border,
    scrollbar_outside_border, view_ratio,
};
pub use segmented::{
    SEGMENT_GAP, SEGMENT_HEIGHT, SEGMENT_MIN_WIDTH, SEGMENT_RADIUS, SEGMENT_TEXT_PADDING,
    SegmentedControl, SegmentedControlState, SegmentedModel,
};
pub use stackedwidget::{
    stack_clamp_index, stack_is_forward, stack_layer_offset, stack_layer_tracks,
    stack_queue_pending, stack_slide_action, StackAction, StackEdge, StackLayerTrack, StackSlide,
    StackTracks, StackWidget, StackWidgetState, STACK_DEFAULT_DURATION_MS,
};
pub use carousel::{
    carousel_banner_height, carousel_go_action, carousel_layer_offset,
    carousel_layer_tracks, carousel_next_button_pos, carousel_next_index, carousel_pip_color,
    carousel_pip_diameter, carousel_pip_index_at, carousel_pips_pos, carousel_pips_width,
    carousel_pending_duration, carousel_prev_button_pos, carousel_resolve_direction,
    carousel_wrap_index, carousel_image_banner, Carousel, CarouselGoAction, CarouselLayerEdge,
    CarouselLayerTrack, CarouselNavTrigger, CarouselState, CarouselSlide, CarouselTracks,
    CAROUSEL_BANNER_HEIGHT, CAROUSEL_BANNER_HEIGHT_WITH_SUBTITLE, CAROUSEL_BUTTON_ALPHA,
    CAROUSEL_BUTTON_FADE_MS, CAROUSEL_BUTTON_HOVER_ALPHA, CAROUSEL_BUTTON_MARGIN,
    CAROUSEL_BUTTON_PRESS_ALPHA, CAROUSEL_BUTTON_SIZE, CAROUSEL_DEFAULT_BORDER_RADIUS,
    CAROUSEL_DEFAULT_DURATION_MS, CAROUSEL_DEFAULT_HEIGHT, CAROUSEL_DEFAULT_INTERVAL_MS,
    CAROUSEL_DEFAULT_WIDTH, CAROUSEL_MIN_HEIGHT, CAROUSEL_MIN_INTERVAL_MS, CAROUSEL_MIN_WIDTH,
    CAROUSEL_PENDING_DURATION_MS, CAROUSEL_PIP_HOVER_DIAMETER, CAROUSEL_PIP_NORMAL_DIAMETER,
    CAROUSEL_PIP_SELECTED_DIAMETER, CAROUSEL_PIP_SHADOW_ALPHA, CAROUSEL_PIP_SHADOW_OFFSET,
    CAROUSEL_PIP_SLOT_WIDTH, CAROUSEL_PIPS_BOTTOM, CAROUSEL_PIPS_HEIGHT, CAROUSEL_TICK_MS,
};
pub use timerdial::{
    timerdial_clamp_remaining, timerdial_clamp_total, timerdial_finish_hhmm,
    timerdial_format_duration, timerdial_pill_width,
    timerdial_ring_fraction, timerdial_ring_geometry, timerdial_ring_thickness,
    timerdial_show_progress, timerdial_time_font_size, TimerDial, TimerDialState,
    TIMERDIAL_DEFAULT_MS, TIMERDIAL_MIN_SIZE, TIMERDIAL_PILL_ALPHA, TIMERDIAL_PILL_CENTER_OFFSET_Y,
    TIMERDIAL_PILL_FONT_SIZE, TIMERDIAL_PILL_HEIGHT, TIMERDIAL_PILL_ICON_ADVANCE,
    TIMERDIAL_PILL_PADDING, TIMERDIAL_PILL_RADIUS, TIMERDIAL_PROGRESS_RESOLUTION,
    TIMERDIAL_RING_INSET, TIMERDIAL_RING_THICKNESS_MIN, TIMERDIAL_RING_THICKNESS_RATIO, TIMERDIAL_SIZE,
    TIMERDIAL_TEXT_LIFT, TIMERDIAL_TICK_MS, TIMERDIAL_TIME_FONT_MAX, TIMERDIAL_TIME_FONT_MIN,
    TIMERDIAL_TIME_FONT_RATIO, TIMERDIAL_TRACK_ALPHA,
};
pub use timeline::{
    timeline_blend, timeline_clamp_animation_duration, timeline_clamp_content_padding,
    timeline_clamp_font_pixel_size, timeline_clamp_horizontal_item_width,
    timeline_clamp_item_spacing, timeline_clamp_line_width, timeline_clamp_node_size,
    timeline_clamp_timestamp_width, timeline_event_time_text, timeline_format_timestamp,
    timeline_is_content_right, timeline_node_outline, timeline_pulse_alpha, timeline_pulse_ease,
    timeline_pulse_radius, timeline_rail_color, timeline_resolved_event_color,
    timeline_symbol_pen_width, timeline_top_padding, Timeline, TimelineEvent, TimelineLayoutMode,
    TimelineOrientation, TimelinePlacement, TimelineState, TimelineStatus,
    TIMELINE_ANIMATION_DURATION_MS, TIMELINE_AXIS_GAP, TIMELINE_BASE_FONT_SIZE,
    TIMELINE_COLOR_COMPLETED, TIMELINE_COLOR_ERROR, TIMELINE_COLOR_WARNING,
    TIMELINE_CONTENT_PADDING, TIMELINE_DESC_ALPHA, TIMELINE_DESC_ALPHA_DISABLED,
    TIMELINE_HOVER_ALPHA, TIMELINE_HOVER_RADIUS, TIMELINE_HORIZONTAL_ITEM_WIDTH,
    TIMELINE_ITEM_SPACING, TIMELINE_LINE_WIDTH, TIMELINE_MIN_EVENT_HEIGHT, TIMELINE_NODE_SIZE,
    TIMELINE_PULSE_ALPHA, TIMELINE_PULSE_INSET, TIMELINE_PULSE_PEN_WIDTH, TIMELINE_PULSE_SPREAD,
    TIMELINE_PULSE_TICK_MS, TIMELINE_RAIL_BLEND, TIMELINE_RAIL_BLEND_DISABLED,
    TIMELINE_SECONDARY_FONT_DELTA, TIMELINE_SIZE_HORIZONTAL, TIMELINE_SIZE_VERTICAL,
    TIMELINE_TS_ALPHA, TIMELINE_TS_ALPHA_DISABLED, TIMELINE_TS_FORMAT, TIMELINE_TS_WIDTH,
    TIMELINE_TEXT_GAP,
};
pub use tabwidget::{
    tab_slide_action, TabSlideAction, TabWidget, TabWidgetState, TABWIDGET_CONTENTS_INSET,
    TABWIDGET_DEFAULT_DURATION_MS, TABWIDGET_FRAME_WIDTH,
};
pub use spectrum::{
    spectrum_band_definitions, spectrum_band_energy, spectrum_band_tilt_gain, spectrum_bar_height,
    spectrum_bar_layout, spectrum_clamp_bar_count, spectrum_clamp_bar_gap,
    spectrum_clamp_bar_radius, spectrum_clamp_channel_count, spectrum_clamp_gravity,
    spectrum_clamp_max_frequency, spectrum_clamp_min_frequency, spectrum_clamp_peak_height,
    spectrum_clamp_peak_hold_ms, spectrum_clamp_refresh_ms, spectrum_clamp_reflection_opacity,
    spectrum_clamp_sample_rate, spectrum_demo_chunk, spectrum_downmix_frame, spectrum_fft_magnitudes,
    spectrum_hann_window, spectrum_interpolated_mag, spectrum_level_from_gain, spectrum_lighter,
    spectrum_darker, spectrum_peak_color, spectrum_peak_hold_frames, spectrum_physics_step,
    spectrum_rainbow_color, SpectrumBarLayout, SpectrumBarPhysics, SpectrumBand, SpectrumState,
    SpectrumWidget, SPECTRUM_ATTACK_SPEED, SPECTRUM_DEFAULT_BAR_COUNT, SPECTRUM_DEFAULT_BAR_GAP,
    SPECTRUM_DEFAULT_BAR_RADIUS, SPECTRUM_DEFAULT_CHANNEL_COUNT, SPECTRUM_DEFAULT_GRAVITY,
    SPECTRUM_DEFAULT_HEIGHT, SPECTRUM_DEFAULT_MAX_FREQUENCY, SPECTRUM_DEFAULT_MIN_FREQUENCY,
    SPECTRUM_DEFAULT_PEAK_HEIGHT, SPECTRUM_DEFAULT_PEAK_HOLD_MS, SPECTRUM_DEFAULT_RAINBOW,
    SPECTRUM_DEFAULT_REFLECTION_OPACITY, SPECTRUM_DEFAULT_REFRESH_MS, SPECTRUM_DEFAULT_WIDTH,
    SPECTRUM_EMPTY_CHUNKS, SPECTRUM_FFT_SIZE, SPECTRUM_MAX_BUFFER, SPECTRUM_MAX_DB,
    SPECTRUM_MIN_DB, SPECTRUM_MIN_DISPLAY_LEVEL, SPECTRUM_MIN_HEIGHT, SPECTRUM_MIN_WIDTH,
    SPECTRUM_PEAK_DROP_FACTOR,
};
pub use range_slider::{
    range_slider_available_length, range_slider_handle_center, range_slider_handle_hit,
    range_slider_inner_radius_target, range_slider_key_action, range_slider_node_value,
    range_slider_pair_clamp, range_slider_pick_nearest, range_slider_position,
    range_slider_range_clamp, range_slider_snap_value, range_slider_tick_values,
    range_slider_track_band, range_slider_value_at, RangeHandle, RangeKeyAction, RangeSlider,
    RangeSliderOrientation, RangeSliderSnapMode, RangeSliderState, RANGE_SLIDER_CROSS_EXTENT,
    RANGE_SLIDER_DEFAULT_LENGTH, RANGE_SLIDER_GAP_ABOVE_HANDLE, RANGE_SLIDER_GROOVE_OFFSET,
    RANGE_SLIDER_GROOVE_THICKNESS, RANGE_SLIDER_HANDLE_PAINT_RADIUS, RANGE_SLIDER_HANDLE_PM_HALF,
    RANGE_SLIDER_INNER_ALPHA_HOVERED, RANGE_SLIDER_INNER_ALPHA_PRESSED, RANGE_SLIDER_INNER_HOVERED,
    RANGE_SLIDER_INNER_NORMAL, RANGE_SLIDER_INNER_PRESSED, RANGE_SLIDER_MIN_EXTENT,
    RANGE_SLIDER_TICK_GAP, RANGE_SLIDER_TICK_THICKNESS,
};
pub use teachingtip::{
    teaching_tip_candidate_rect, teaching_tip_choose_placement, teaching_tip_desired_height,
    teaching_tip_footer_visible, teaching_tip_placement_side, teaching_tip_reveal_origin,
    teaching_tip_tail_geometry, TeachingTip, TeachingTipCallback, TeachingTipCloseReason,
    TeachingTipTail,
    TeachingTipContentSlot, TeachingTipHeroPlacement, TeachingTipMargins, TeachingTipPlacement,
    TeachingTipPlacementResult, TeachingTipRect, TeachingTipState, TeachingTipTailVisibility,
    TIP_ANCHOR_INSET, TIP_CORNER_RADIUS, TIP_GAP, TIP_MIN_BOUNDS, TIP_MIN_CONTENT_HEIGHT,
    TIP_OPEN_ANIMATION_MS, TIP_PREFERRED_WIDTH, TIP_SHADOW, TIP_SURFACE_INSET, TIP_TAIL,
    TIP_TAIL_HALF_WIDTH, TIP_WINDOW_MARGIN,
};
pub use tour::{
    tour_card_body, tour_card_placement, tour_card_width, tour_content_padding, tour_dots_cx,
    tour_dots_width, tour_hole_rect, tour_shadow_layers, tour_tail_tri, Tour, TourArrow,
    TourCardPlacement, TourState, TourStep, TourStepPlacement, TourTailTri, TourTargetMargin,
    TOUR_CARD_MIN_WIDTH, TOUR_CARD_RADIUS, TOUR_CARD_WIDTH, TOUR_CLOSE_SIZE, TOUR_DESC_PX,
    TOUR_DOTS_ACTIVE_SIZE, TOUR_DOTS_HEIGHT, TOUR_DOTS_PADDING_H, TOUR_DOTS_SIZE,
    TOUR_DOTS_SPACING, TOUR_FOOTER_SPACING, TOUR_FOOTER_TOP_GAP, TOUR_HEADER_SPACING,
    TOUR_HOLE_STROKE_ALPHA, TOUR_LAYOUT_SPACING, TOUR_MARGIN_H, TOUR_MARGIN_V, TOUR_MASK_ALPHA,
    TOUR_PLACE_GAP, TOUR_PLACE_MARGIN, TOUR_TWEEN_MS, TOUR_TITLE_PX, TOUR_TRI_H, TOUR_TRI_W,
};

pub use treeview::{
    BackgroundGroup, ChevronDir, FlatRow, GROUPBOX_LABEL_HEIGHT, GROUPBOX_LABEL_X, GROUPBOX_RADIUS,
    GroupBox, HEADER_ARROW_MARGIN, HEADER_ARROW_W, HEADER_ARROW_ZONE, HEADER_SECTION_BG_DARK,
    HEADER_SECTION_HEIGHT, HEADER_SEPARATOR_DARK, HEADER_SEPARATOR_H, HEADER_SEPARATOR_LIGHT,
    HEADER_SEPARATOR_TOP, HeaderView, SortIndicator, TREE_INDENT, TREE_ROW_HEIGHT, TREE_TEXT_INSET,
    TreeNode, TreeView, TreeViewState, branch_arrow, chevron_points, flatten_tree,
    group_corner_radii, group_item_spacing, group_margins_default, groupbox_background_y,
    groupbox_top_padding, header_sort_arrow, layout_spacing_for,
};
// TAB_FONT_FAMILY 已 deprecated（T7 系统字体默认）；兼容期保留 re-export。
#[allow(deprecated)]
pub use floating::{
    FLOATING_BORDER_ALPHA_DARK, FLOATING_BORDER_ALPHA_LIGHT, FLOATING_SHADOW_ALPHA,
    FLOATING_WINDOW_RADIUS, FloatingWidget, MESSAGE_ACTION_HEIGHT, MESSAGE_ANIMATED_SPACING,
    MESSAGE_ANIMATION_MS, MESSAGE_BOTTOM_GAP_ANIMATED, MESSAGE_CLOSE_SIZE, MESSAGE_CONTENT_MARGIN,
    MESSAGE_EXTRA_TEXT_WIDTH, MESSAGE_FONT_FAMILY, MESSAGE_FONT_SIZE, MESSAGE_ICON_SIZE,
    MESSAGE_LINE_HEIGHT, MESSAGE_MAX_TRANSIENT, MESSAGE_PADDING, MESSAGE_RADIUS_EXTRA,
    MESSAGE_SPACING, MESSAGE_TIMER_MS, MessageManager, MessageManagerState, MessageSpec,
    MessageType, clear_messages, close_message, ease_out_cubic, floating_border_color,
    floating_box_shadow, floating_frame_radius_for, floating_shadow_margins_for,
    floating_shadow_offset_y_for, floating_shadow_radius_for, floating_size_for,
    manager_bottom_offset_for, manager_content_width_for, message_action_height_for,
    message_action_width_for, message_cap_allows, message_close_size_for,
    message_content_height_for, message_height_for, message_icon_gap_for, message_icon_size_for,
    message_radius_extra_allocation, message_spacing_for, message_width_for, remove_message,
    send_message, send_message_with_cap,
};
pub use imageviewer::{
    CROP_MASK_ALPHA, FitMode, GIF_MAX_DELAY_MS, GIF_MIN_DELAY_MS, GIF_ZERO_DELAY_MS, GifAnimation,
    ImageRect, ImageViewer, ImageViewerState, MAX_SCALE_FACTOR, MIN_SCALE_FACTOR,
    VIEWER_DEFAULT_HEIGHT, VIEWER_DEFAULT_WIDTH, WHEEL_ANGLE_DIVISOR, WHEEL_ANGLE_PER_LINE,
    WHEEL_ANGLE_PER_NOTCH, WHEEL_ZOOM_BASE, auto_fit_is_widget, clamp_pan, clamp_scale,
    crop_pixels, decode_gif, display_rect, effective_scale, fit_scale, lines_to_angle,
    next_rotation, normalize_crop_rect, resize_nearest, rotated_dims, snap_origin,
    start_gif_animation, stop_gif_animation, sync_gif_playing, wheel_zoom_factor, zoom_pan,
    zoom_pan_from_rect,
};
#[allow(deprecated)]
pub use tabbar::{
    DFM_ADD_BUTTON_SIZE, DFM_ADD_GAP, DFM_HOVER_BOTTOM_INSET, DFM_TAB_JOIN_RADIUS, DFM_TAB_MAX_WIDTH,
    DFM_TAB_MIN_WIDTH, DFM_TAB_TOP_INSET,
    CAPSULE_BOTTOM_FLARE, CAPSULE_EXTRA_WIDTH, CAPSULE_RADIUS, DragEnd, FLUENT_TAB_HEIGHT,
    FLUENT_TEXT_LINE_HEIGHT, FluentTabColors, NAV_CONTENT_LEADING, NAV_CONTENT_TRAILING,
    NAV_INDICATOR_INSET, NAV_INDICATOR_MS, NAV_INDICATOR_WIDTH, NAV_ITEM_HEIGHT, NAV_ITEM_SPACING,
    PILL_RADIUS, PIVOT_GROW_MS, PIVOT_INDICATOR_HEIGHT, PIVOT_INDICATOR_MARGIN,
    PIVOT_INDICATOR_WIDTH, PIVOT_SLIDE_MS, PIVOT_STRETCH_INDICATOR_MARGIN, PIVOT_STRETCH_MS,
    PathSeg, SEGMENTED_BAR_HEIGHT, SEGMENTED_FADE_MS, SEGMENTED_INNER_HALF, SEGMENTED_MARGIN_V,
    SEGMENTED_OUTER_MARGIN_H, SEGMENTED_RADIUS, SEGMENTED_SLIDE_MS, TAB_ADD_BUTTON_SIZE,
    TAB_ADD_GAP, TAB_BAR_HEIGHT, TAB_CLOSE_CIRCLE, TAB_CLOSE_EXTRA, TAB_CLOSE_RIGHT_MARGIN,
    TAB_CLOSE_SIZE, TAB_DRAG_DISTANCE, TAB_DRAG_OUT_MARGIN, TAB_FLASH_LOOP_MS, TAB_FLASH_MS,
    TAB_FONT_FAMILY, TAB_FONT_SIZE, TAB_HIT_HEIGHT, TAB_HIT_TOP, TAB_ICON_GAP, TAB_ICON_SIZE,
    TAB_ITEM_MAX_WIDTH, TAB_ITEM_MIN_WIDTH, TAB_PAINT_INSET_X, TAB_PAINT_INSET_Y, TAB_WIDTH_BASE,
    TabBar, TabBarState, TabBarStyle, TabItem, WINUI3_HOVER_INSET, WINUI3_INDICATOR_BOTTOM_GAP,
    WINUI3_INDICATOR_HEIGHT, WINUI3_INDICATOR_WIDTH, WINUI3_SELECT_MS, capsule_hover_points,
    capsule_selected_points, drag_out_of_bar, drag_preview_order, ease_out_back, flash_opacity,
    fluent_bar_height, fluent_delayed_progress, fluent_release_progress, fluent_settle_progress,
    fluent_tab_colors, layout_tab_rects, measure_text_width, moved_tab_index,
    navigation_indicator_rect, navigation_item_rects, pill_tab_rect, pivot_grow_rect,
    pivot_indicator_target, pivot_slide_rect, pivot_stretch_rect, remap_index, rounded_polyline,
    segmented_tab_rect, selected_after_remove, smooth_step, tab_close_rect, tab_close_visible,
    tab_index_at, tab_insert_index, tab_mask_color, tab_paint_rect, tab_width,
    winui3_indicator_rect,
};
pub use tooltip::{
    ARROW_BORDER_ALPHA, ARROW_BORDER_ALPHA_EFFECTIVE, ARROW_BORDER_WIDTH, ARROW_HEIGHT,
    ARROW_MARGIN, ARROW_RADIUS, ARROW_ROUND_STYLE_HEIGHT, ARROW_ROUND_STYLE_WIDTH,
    ARROW_SHADOW_ALPHA, ARROW_SHADOW_BLEED, ARROW_SHADOW_BLUR, ARROW_SHADOW_OFFSET_Y,
    ARROW_SIDE_SIZE, ARROW_WIDTH, ArrowDirection, ArrowRectangle, ArrowSpec, HoverToolTip, PathCmd,
    TOOLTIP_FONT_SIZE, TOOLTIP_FRAME_RADIUS, TOOLTIP_LINE_HEIGHT, TOOLTIP_MAX_WIDTH,
    TOOLTIP_PADDING_X, TOOLTIP_PADDING_Y, TOOLTIP_SHADOW_ALPHA, TOOLTIP_SHADOW_BLEED,
    TOOLTIP_SHADOW_BLUR, TOOLTIP_SHADOW_OFFSET_Y, TOOLTIP_SHOW_DELAY_MS, ToolTip, ToolTipState,
    arrow_content_offset, arrow_cross, arrow_path, arrow_rectangle, arrow_shadow_layers,
    arrow_shadow_layers_with_alpha, arrow_size, arrow_tip, hide_tooltip, schedule_tooltip,
    show_tooltip, tooltip_size,
};

pub use sizemode::{
    DSizeMode, SizeMode, button_minimized_size, device_pixels, dialog_button_line_height,
    dialog_icon_size, element, floating_button_frame_margin, floating_button_icon_size,
    floating_button_size, floating_widget_radius, floating_widget_shadow_margins,
    floating_widget_shadow_offset_y, floating_widget_shadow_radius, frame_radius,
    icon_button_icon_size, icon_layer_ratio, icon_pixel_size, is_compact, key_label_min_height,
    layout_margin, layout_spacing, line_edit_icon_size, line_edit_side_button_width,
    menu_button_indicator, message_action_height, message_close_size, message_icon_size,
    normalize_device_scale, preview_px, slider_control_thickness, slider_length, snap_to_device,
    switch_button_groove_size, switch_button_handle_size, titlebar_height, titlebar_icon_size,
    titlebar_window_button_size, tooltip_frame_radius, top_level_window_radius,
};

pub use splitter::{
    SPLITTER_COLLAPSE_THRESHOLD, SPLITTER_HANDLE_WIDTH, Splitter, SplitterModel,
    SplitterOrientation, SplitterPane, SplitterState, splitter_adjust_pos, splitter_handle_range,
    splitter_handle_visible, splitter_layout, splitter_move,
};

pub use toolbar::{
    status_bar_grip_lines, status_bar_height, status_bar_message_right, status_bar_token_alive,
    toolbar_content_extent, toolbar_handle_strips, toolbar_item_starts, toolbar_separator_pair,
    StatusBar, StatusBarState, STATUS_BAR_BASE_HEIGHT, STATUS_BAR_BOTTOM_SPACING,
    STATUS_BAR_GRIP_SIZE, STATUS_BAR_ITEM_SPACING, STATUS_BAR_LEFT_INSET,
    STATUS_BAR_MESSAGE_INSET, STATUS_BAR_TEXT_LINE, STATUS_BAR_TOP_SPACING, ToolBar,
    ToolBarItem, ToolBarOrientation, TOOLBAR_HANDLE_EXTENT, TOOLBAR_ITEM_SPACING,
    TOOLBAR_MARGIN, TOOLBAR_SEPARATOR_EXTENT,
};

pub use tableview::{
    cell_content_size, clamp_col_width, column_at_boundary, header_label_rect,
    header_sort_indicators, next_sort, resize_grip_positions, scroll_clamp,
    separator_extent, sort_arrow_dir, visible_row_range, SortOrder, TableView, TableViewState,
    TABLE_CELL_TEXT_MARGIN, TABLE_DEFAULT_COL_WIDTH, TABLE_FRAME_LIGHT, TABLE_FRAME_DARK,
    TABLE_FRAME_WIDTH, TABLE_HEADER_HEIGHT, TABLE_MAX_COL_WIDTH, TABLE_MIN_COL_WIDTH,
    TABLE_ROW_HEIGHT, TABLE_TEXT_LINE_HEIGHT, TABLE_VHEADER_WIDTH,
};
pub use calendar::{
    add_days, add_months, civil_from_days, clamp_ymd, cmp_ymd, day_of_week,
    days_from_civil, days_in_month, grid_index, is_leap_year, is_valid_ymd, month_grid,
    Calendar, CalendarState, Ymd, CALENDAR_BTN_TEXT_EXTRA,
    CALENDAR_BUTTON_HEIGHT, CALENDAR_CELL_HEIGHT, CALENDAR_CELL_WIDTH, CALENDAR_DIM_ALPHA,
    CALENDAR_HEIGHT, CALENDAR_INK_ALPHA, CALENDAR_INDICATOR_SIZE, CALENDAR_NAV_BTN_WIDTH,
    CALENDAR_NAV_HEIGHT, CALENDAR_NAV_MARGIN, CALENDAR_SELECTION_DIAMETER,
    CALENDAR_SEPARATOR_ALPHA, CALENDAR_SEPARATOR_HEIGHT, CALENDAR_SEPARATOR_INSET, CALENDAR_WIDTH,
};

pub use window::{
    MENU_ARROW_HEIGHT, MENU_ARROW_TOP, MENU_ARROW_WIDTH, MENU_BORDER_ALPHA, MENU_FONT_SIZE,
    MENU_ITEM_HEIGHT, MENU_ITEM_MARGIN_X, MENU_ITEM_RADIUS, MENU_LINE_HEIGHT, MENU_MIN_WIDTH,
    menu_height_for_item_height,
    menu_metrics_for_font,
    MENU_PADDING_Y, MENU_PANEL_ALPHA, MENU_RADIUS, MENU_SEPARATOR_ALPHA, MENU_SEPARATOR_ALPHA_DARK,
    MENU_SEPARATOR_HEIGHT, MENU_SUBMENU_EXTRA, MENU_TEXT_INSET, MENU_TEXT_RIGHT, MENU_TEXT_TOP,
    MENU_WIDTH_PADDING, TITLEBAR_FONT_SIZE, TITLEBAR_FRAME_RADIUS, TITLEBAR_HEIGHT,
    TITLEBAR_HEIGHT_COMPACT, TITLEBAR_ICON_OFFSET, TITLEBAR_ICON_SIZE, TITLEBAR_ICON_SIZE_COMPACT,
    TITLEBAR_ICON_SLOT, TITLEBAR_LAYOUT_SPACING, TITLEBAR_LINE_HEIGHT, TITLEBAR_SEPARATOR_ALPHA,
    TITLEBAR_SHADOW_ALPHA_DARK, TITLEBAR_SHADOW_ALPHA_LIGHT, TITLEBAR_SHADOW_HEIGHT,
    TITLEBAR_SIDEBAR_BUTTON, Titlebar, TitlebarMenu, TitlebarMenuButton, TitlebarMenuItem, WINDOW_BORDER_ALPHA,
    WINDOW_BORDER_WIDTH, WINDOW_BUTTON_OVERLAY_ALPHA, WINDOW_RADIUS, WINDOW_SHADOW_ALPHA,
    WINDOW_SHADOW_ALPHA_ACTIVE, WINDOW_SHADOW_MARGIN, WINDOW_SHADOW_OFFSET_Y, WINDOW_SHADOW_RADIUS,
    WindowButton, WindowFrame, WindowGlyph, decode_glyph, default_window_buttons, fg_overlay,
    glyph_image, live_window_radius, menu_border_color, menu_box_shadow, menu_height_for,
    menu_panel_color, menu_rect, menu_separator_color, menu_text_color, menu_width_for_items,
    menu_width_for_items_for, menu_width_for_text, reset_titlebar_button_flags, tint_glyph,
    titlebar_center_insets, titlebar_height_for, titlebar_height_with_setting,
    titlebar_icon_size_for, titlebar_left_width, titlebar_right_width, titlebar_separator_color,
    titlebar_shadow_alpha, titlebar_shadow_color, titlebar_shadow_gradient,
    titlebar_sidebar_strip_color, window_border_color, window_box_shadow, window_button_background,
    window_button_glyph_color, window_button_size_for, window_is_screen_filled, window_radius_for,
    window_shell_metrics, with_quit_full,
};
