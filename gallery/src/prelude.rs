//! gallery 公共导入前奏。
//!
//! 拆分前 `main.rs` 是单模块，所有页面共享同一份 `use`。拆成组件模块后
//! 统一经 `use crate::prelude::*;` 取用，避免每个页面重复长导入表。

#![allow(unused_imports)]

pub(crate) use std::path::PathBuf;
pub(crate) use std::process::Command;
pub(crate) use std::sync::Arc;
pub(crate) use std::time::Duration;

pub(crate) use gpui_kit::component::input::{InputState, TextareaState};
pub(crate) use gpui_kit::component::slider::SliderState;
pub(crate) use gpui_kit::prelude::*;
pub(crate) use gpui_kit::{
    Bounds, Context, IntoElement, Render, SharedString, Window, WindowBounds, WindowOptions, px,
    size,
};
pub(crate) use icons::{DtkIcon, DtkIconState};
pub(crate) use theme::{ActiveDtkTheme, ColorType, DtkTheme};
pub(crate) use widgets::{
    AboutDialog, ArrowLineDrawer, AudioLevelMeter, AudioMeterColorMode, AudioMeterScaleMode,
    InfoBar, InfoBarHost, InfoBarHostState, InfoBarPosition, InfoBarSeverity, InfoBarState,
    AudioMeterScalePosition, AudioMeterState, BackgroundType, BreadcrumbBar, BreadcrumbBarState, ButtonBox,
    ButtonBoxButton, CONTENTS_MARGINS,
    CONTENTS_SPACING, CheckBox, CircleProgress, ColoredProgressBar, ComboBox, CommandLinkButton,
    ContentDialog, ContentDialogButton, ContentDialogResult,
    CrumbEdit, Dial, DialStyle, Dialog, DialogButton, Drawer, Expander, ExpanderState, FileDialog,
    FileDialogMode,
    FileEntry, FileFilter, FileHistory, FileSidebarKey, FileViewMode, FloatingButton, Frame,
    HeaderLine, HorizontalLine, IconButton, ImageViewer, IndeterminateProgressBar, InputDialog,
    Ipv4LineEdit, KeySequenceEdit, LicenseDialog, LicenseInfo, LicensePage, ListView, MessageBox,
    MessageBoxIcon, MultiProgressRing, MultiProgressRingItem, NavigationView, NavigationViewState,
    ProgressBar, RingCap,
    ColorChangeCb, ColorPicker, ColorPickerButton, ColorPickerDialog, ColorPickerState,
    GradientSlider, GradientSliderState, GradientSpec, PickerPage, PickerRgba,
    PickerRepresentation, SpectrumShape,
    PushButton, RadioButton, RangeHandle, RangeSlider, RangeSliderOrientation,
    RangeSliderSnapMode, RangeSliderState, SegmentedControl, Slider, Spinner, SpinnerSize,
    TeachingTip, TeachingTipPlacement, TeachingTipState, TeachingTipTailVisibility,
    Tour, TourState, TourStep, TourStepPlacement,
    Splitter, SplitterModel,
    SplitterState, StatusBar, StatusBarState, SwitchButton,
    Carousel, CarouselNavTrigger, CarouselState,
    TimerDial, TimerDialState,
    Timeline, TimelineEvent, TimelineLayoutMode, TimelineOrientation, TimelinePlacement,
    TimelineState, TimelineStatus,
    SpectrumState, SpectrumWidget,
    MultiRadialGauge, MultiRadialGaugeState, RadialGauge, RadialGaugeState,
    LyricsState, LyricsViewMode, LyricsWidget,
    DockArea, DockPanel, DockState, DockWidget,
    Calendar, CalendarState,
    RadialNeedleStyle, RadialScaleMode,
    StandardButton, StandardButtons, StackWidget, StackWidgetState, SwitchLineExpand, TabBar,
    TabBarStyle, TabItem, TabWidget, TabWidgetState, TickDirection,
    TickEffect, Titlebar, TitlebarMenu, TitlebarMenuItem, ToolBar, ToolButton, VerticalLine,
    WindowButton,
    WindowFrame,
    default_window_buttons, file_accept_text, file_chooser_edit, filter_entry_indices, joined_path,
    line_edit, password_edit, scan_directory, search_edit, spin_box, text_edit,
    titlebar_height_for, titlebar_shadow_gradient,
};

pub(crate) use crate::ui::{label_caption, section};
