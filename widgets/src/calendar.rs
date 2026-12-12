//! CalendarWidget（QCalendarWidget 语义直译）——月网格/年月切换/日期选中/今日
//! （T14/A11）。
//!
//! 真值来源（**DTK6 oracle 探针 `/tmp/probe-calendar/` 亮/暗双跑 + 截图**，
//! Qt 6.8.0+dfsg-0deepin31 真机 QCalendarWidget；源码链本地 qt5.15
//! qcalendarwidget.cpp + dde-qt6integration 6.7.52 chameleonstyle.cpp
//! calendar 分支）：
//! - **窗口结构**（qcalendarwidget.cpp createNavigationBar）：导航条 + 月视图
//!   两段纵向布局（spacing 0、contents margins 0）。导航条 autoFillBackground
//!   背景角色 Qt 缺省 Highlight，**chameleon polish 覆写为 Base**（白/#282828
//!   探针实测），导航条布局 margins = PM_TopLevelWindowRadius(18)/2 = **9**。
//! - **导航条**（探针 nav geo 392×58，children 几何逐位）：高 58 = 9 + 40 + 9；
//!   布局 `[prev][stretch][monthButton][spaceHolder(0,0)][yearButton][stretch]
//!   [next]`，月/年按钮紧邻成组、组居中（两侧 stretch 等宽实测 82/82）。
//!   prev/next = QPrevNextCalButton（SP_ArrowLeft/Right、autoRaise、Fixed 宽）
//!   **36×40**（PM_ButtonMinimizedSize 36 + CT_ToolButton +radius 8）；
//!   month/year = QCalToolButton（InstantPopup 文本钮），宽 = 文本宽 + 22
//!   （PM_MenuButtonIndicator 12 + margin 4 + 6，"十二月" 76、"2026" 62 实测
//!   吻合），高同 40；chameleon 给 yearbutton 特制 **文本+箭头整体居中** 且
//!   无 HasMenu 也画 PE_IndicatorArrowDown（chevron 11-12px 右随文本，间隙 4
//!   ——CC_ToolButton `_d_calendarToolBtn`/yearbutton 分支）；按钮无底色
//!   （PE_PanelButtonTool 绘制被注释，探针 btn 内像素=nav 底）。
//! - **月视图**：7 列 × 6 周日网格（RowCount 6/ColumnCount 7）+ 首行日名
//!   （HeaderRow 0），**无网格线**（QCalendarView setShowGrid(false)）、无
//!   纵横表头、无滚动条；QHeaderView Stretch → **56×32**（392×282 sizeHint
//!   实测，行高 32 = 竖表头 minimumSectionSize）。
//! - **日名行分隔线**（chameleon CE_ItemViewItem `qt_calendar_calendarview`
//!   分支）：row 0 底部 2px pen（FrameBorder **α5%**），首列左端内缩
//!   PM_ContentsMargins(10)、末列右端内缩 10，中列通宽（探针 y=30..31、
//!   #f3f3f3/#323232）。
//! - **文本**：day/month 格 `Qt::AlignCenter`；墨 = palette Text——
//!   **chameleon 按钮文本 α0.70**（QCalToolButton 把 ButtonText 换成
//!   HighlightedText 后被 `label.palette = applicationPalette` 还原；探针
//!   最深 #4d4d4d/#bebebe = 窗口 Inactive 组 Text；DTK 文本惯例 α0.7，与
//!   T13 表格同值）；**跨月日 = Disabled 组 Text**（formatForCell
//!   `m_shownMonth != date.month` → 前景 Disabled/Text，#b8b8b8/#646464）；
//!   **周末整列（周六/周日）= Highlight**（chameleon `updateWeekendTextFormat`
//!   覆写 Qt 缺省红色；含日名行——m_dayFormats 不排除 header）。
//! - **选中**（chameleon PE_PanelItemViewItem calendar 分支）：以格高为边长
//!   的正方形 moveCenter 到格中心后 `adjusted(1,1,-1,-1)` → **Highlight 圆
//!   直径 = 行高−2 = 30** 居中（探针 bbox x=12..43 y=0..31 ⊂ 56×32 格）；
//!   选中文本 = HighlightedText（白）。**今日无任何特殊绘制**（Qt6 无 today
//!   高亮，探针今日格 bg=普通格）。
//! - **禁用格**：超 min/max 范围的日期背景 = Window（chameleon disabled 分支
//!   整格 Window 填充）；本月/跨月视觉区分只有墨色深浅。
//! - **模型语义**（QCalendarModel）：42 格 = 参考日（当月 1 日）所在周首列起
//!   连续 42 天；首列 = firstDayOfWeek（zh_CN=周一）；**点跨月格 = 选中并
//!   切月**（`changeDate(date, true)` → `_q_slotChangeDate` showMonth 跟随）；
//!   min/max 钳制（setDate/updateCurrentPage）。
//! - **键盘**（QCalendarView::moveCursor）：Up/Down ±7 天、Left/Right ±1 天、
//!   Home/End 当月首/末日、PageUp/PageDown ±1 月；页面跟随选中的月。
//! - **导航语义**（_q_prev/nextMonthClicked、_q_monthChanged、
//!   _q_yearEditingFinished）：翻页基准 = **当前选中日期 ±1 月**（非独立
//!   光标）→ updateCurrentPage 钳制到 min/max → showMonth（currentPageChanged
//!   信号）；选中不变。月按钮菜单 = 12 月 QAction（超 min/max 范围的月
//!   disabled）；年按钮点击 → 无框 QSpinBox 原位替换（`qt_calendar_yearedit`
//!   宽 = "9999" 推进 ×3、_d_dtk_spinBox），提交 = addYears(新−旧) 后
//!   updateCurrentPage。
//! - 简化在案：文字导航（QCalendarTextNavigator 键入日期）、autoRepeat 翻页
//!   长按、isRightToLeft 布局镜像、非公历 QCalendar（ QSql 等）不移植；
//!   弹出窗圆角/阴影归宿主窗口层（gallery 直接内嵌页面）；prev/next 悬停底
//!   按 crate hover 角色呈现（chameleon MouseOver 分支 Button 刷子，直调
//!   渲染色不可靠、grab 无悬停态——视觉对齐 DDE 按钮 hover）。

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ElementId, Entity, FocusHandle, IntoElement, KeyDownEvent, RenderOnce,
    SharedString, Window, canvas, div, point, px,
};

use theme::ActiveDtkTheme;
use theme::palette::{ColorGroup, Role};

use crate::a11y::{self, A11yExt as _};
use crate::buttons::child_id;
use crate::i18n;
use crate::menu::{DropdownMenuArea, PopupMenuItem};

// ---------------------------------------------------------------------------
// 真值常量（单测锚点）
// ---------------------------------------------------------------------------

/// 单元格宽（QHeaderView Stretch：392/7；探针 columnWidth=[56×7]）。
pub const CALENDAR_CELL_WIDTH: f64 = 56.0;
/// 单元格高（含日名行；探针 rowHeight=[32×7]）。
pub const CALENDAR_CELL_HEIGHT: f64 = 32.0;
/// 导航条高（9 + 40 + 9；探针 nav 392×58）。
pub const CALENDAR_NAV_HEIGHT: f64 = 58.0;
/// 导航条内距（PM_TopLevelWindowRadius 18 / 2，chameleon polish 设定）。
pub const CALENDAR_NAV_MARGIN: f64 = 9.0;
/// 导航按钮高（prev/next/月/年一致；探针 36×40、76×40、62×40）。
pub const CALENDAR_BUTTON_HEIGHT: f64 = 40.0;
/// prev/next 按钮宽（PM_ButtonMinimizedSize 36）。
pub const CALENDAR_NAV_BTN_WIDTH: f64 = 36.0;
/// 月/年按钮宽 = 文本宽 + [`CALENDAR_BTN_TEXT_EXTRA`]（indicator 12 + margin 4 + 6）。
pub const CALENDAR_BTN_TEXT_EXTRA: f64 = 22.0;
/// 月名按钮菜单指示 chevron 边长（PM_MenuButtonIndicator 12）。
pub const CALENDAR_INDICATOR_SIZE: f64 = 12.0;
/// 日名行底分隔线厚（pen width 2，chameleon calendar 分支）。
pub const CALENDAR_SEPARATOR_HEIGHT: f64 = 2.0;
/// 分隔线首/末列端内缩（PM_ContentsMargins）。
pub const CALENDAR_SEPARATOR_INSET: f64 = 10.0;
/// 选中圆直径 = 行高 − 2（adjusted(1,1,-1,-1)；探针 30）。
pub const CALENDAR_SELECTION_DIAMETER: f64 = CALENDAR_CELL_HEIGHT - 2.0;
/// 墨 α（窗口 Inactive 组 Text 探针 #4d4d4d/#bebebe = α0.70）。
pub const CALENDAR_INK_ALPHA: f32 = 0.70;
/// 跨月墨 α（Disabled 组 Text 探针 #b8b8b8/#646464 ≈ α0.275）。
pub const CALENDAR_DIM_ALPHA: f32 = 0.275;
/// 分隔线 α（chameleon 255×0.05）。
pub const CALENDAR_SEPARATOR_ALPHA: f32 = 0.05;
/// 日历整体（默认字体 392×282 探针 sizeHint）。
pub const CALENDAR_WIDTH: f64 = CALENDAR_CELL_WIDTH * 7.0;
pub const CALENDAR_HEIGHT: f64 = CALENDAR_NAV_HEIGHT + CALENDAR_CELL_HEIGHT * 7.0;

// ---------------------------------------------------------------------------
// 纯函数（单测锚点）—— 公历日期算术（QDate 语义直译）
// ---------------------------------------------------------------------------

/// 日期（年, 月 1-12, 日 1-31）。
pub type Ymd = (i32, u32, u32);

/// 公历 → 天数（Howard Hinnant `days_from_civil`；1970-01-01 = 0）。
pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as i64; // [0, 399]
    let m = m as i64;
    let d = d as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146097 + doe - 719468
}

/// 天数 → 公历（[`days_from_civil`] 逆）。
pub fn civil_from_days(z: i64) -> Ymd {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32; // [1, 12]
    ((y + if m <= 2 { 1 } else { 0 }) as i32, m, d)
}

/// 星期（0=周一 .. 6=周日；Qt::DayOfWeek 枚举同序。1970-01-01 = 周四）。
pub fn day_of_week(y: i32, m: u32, d: u32) -> u32 {
    ((days_from_civil(y, m, d) + 3).rem_euclid(7)) as u32
}

/// 闰年（公历）。
pub fn is_leap_year(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// 月天数（公历）。
pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(y) => 29,
        2 => 28,
        _ => 30,
    }
}

/// 日期合法（QDate::isValid）。
pub fn is_valid_ymd(y: i32, m: u32, d: u32) -> bool {
    (1..=12).contains(&m) && d >= 1 && d <= days_in_month(y, m)
}

/// 日期加 n 天。
pub fn add_days(date: Ymd, n: i64) -> Ymd {
    civil_from_days(days_from_civil(date.0, date.1, date.2) + n)
}

/// 日期加 n 月（日钳到月末，QDate::addMonths 语义）。
pub fn add_months(date: Ymd, n: i32) -> Ymd {
    let (y, m, d) = date;
    let total = y * 12 + m as i32 - 1 + n as i32;
    let ny = total.div_euclid(12);
    let nm = (total.rem_euclid(12) + 1) as u32;
    (ny, nm, d.min(days_in_month(ny, nm)))
}

/// 日期先后比较。
pub fn cmp_ymd(a: Ymd, b: Ymd) -> std::cmp::Ordering {
    days_from_civil(a.0, a.1, a.2).cmp(&days_from_civil(b.0, b.1, b.2))
}

/// 钳制日期到 [min, max]。
pub fn clamp_ymd(date: Ymd, min: Ymd, max: Ymd) -> Ymd {
    if cmp_ymd(date, min) == std::cmp::Ordering::Less {
        min
    } else if cmp_ymd(date, max) == std::cmp::Ordering::Greater {
        max
    } else {
        date
    }
}

/// 42 格月网格：当月 1 日所在周首列起连续 42 天（QCalendarModel 语义）。
///
/// `first_col_day`：首列星期（0=周一 .. 6=周日）。索引 0 = 网格左上格。
pub fn month_grid(shown: (i32, u32), first_col_day: u32) -> Vec<Ymd> {
    let first = (shown.0, shown.1, 1);
    let col_first = (day_of_week(first.0, first.1, first.2) + 7 - first_col_day % 7) % 7;
    let start = add_days(first, -(col_first as i64));
    (0..42).map(|i| add_days(start, i)).collect()
}

/// 日期在 42 格网格中的索引（跨月格也返回 0..41；QCalendarModel::cellForDate）。
pub fn grid_index(shown: (i32, u32), first_col_day: u32, date: Ymd) -> Option<usize> {
    let grid = month_grid(shown, first_col_day);
    let target = days_from_civil(date.0, date.1, date.2);
    grid.iter()
        .position(|g| days_from_civil(g.0, g.1, g.2) == target)
}

// ---------------------------------------------------------------------------
// CalendarState（QCalendarWidget 语义直译）
// ---------------------------------------------------------------------------

/// 日历状态：显示页 / 选中日期 / 范围钳制 / 首列星期 / 年编辑中。
///
/// 页面导航（prev/next/菜单/年编辑）以**选中日期**为基准钳制翻页，选中不动；
/// 点格与键盘移动改选中期并跟随切月（Qt `_q_slotChangeDate` 语义）。
pub struct CalendarState {
    /// 显示页（年, 月 1-12）。
    pub shown: (i32, u32),
    /// 选中日期（QCalendarWidget selectedDate；缺省 = 今日）。
    pub selected: Ymd,
    /// 最小日期（缺省 2000-01-01，Qt 缺省无限制取实用界）。
    pub min: Ymd,
    /// 最大日期（缺省 2099-12-31）。
    pub max: Ymd,
    /// 首列星期（0=周一 .. 6=周日；Qt firstDayOfWeek，zh_CN 缺省 0）。
    pub first_day_of_week: u32,
    /// 年按钮处于内联编辑态（qt_calendar_yearedit 替换中）。
    pub year_editing: bool,
    /// 年编辑缓冲（进入编辑态 = 当前显示年，selectAll 语义）。
    pub year_buffer: String,
    /// 焦点句柄（网格/年编辑共用；[`CalendarState::new`] 创建，纯数据构造为 None）。
    focus: Option<FocusHandle>,
}

impl CalendarState {
    /// 今日日历（selectedDate = QDate::currentDate() 语义；无焦点句柄）。
    pub fn today() -> Self {
        let (y, m, d) = today_ymd();
        Self {
            shown: (y, m),
            selected: (y, m, d),
            min: (2000, 1, 1),
            max: (2099, 12, 31),
            first_day_of_week: 0,
            year_editing: false,
            year_buffer: String::new(),
            focus: None,
        }
    }

    /// 今日日历 + 焦点句柄（键盘交互用；实体构造推荐入口）。
    pub fn new(cx: &mut App) -> Self {
        let mut s = Self::today();
        s.focus = Some(cx.focus_handle());
        s
    }

    /// 焦点句柄（网格/年编辑 track_focus；未创建时为 None）。
    pub fn focus_handle(&self) -> Option<FocusHandle> {
        self.focus.clone()
    }

    /// 选中日期（钳制）并跟随切月（`_q_slotChangeDate(date, true)`）。返回是否变化。
    pub fn set_selected(&mut self, date: Ymd) -> bool {
        if !is_valid_ymd(date.0, date.1, date.2) {
            return false;
        }
        let next = clamp_ymd(date, self.min, self.max);
        let changed = next != self.selected;
        self.selected = next;
        self.shown = (next.0, next.1);
        changed
    }

    /// 选中日期 ±n 天（键盘；钳制 + 页面跟随）。返回是否变化。
    pub fn move_days(&mut self, n: i64) -> bool {
        let next = clamp_ymd(add_days(self.selected, n), self.min, self.max);
        let changed = next != self.selected;
        self.selected = next;
        self.shown = (next.0, next.1);
        changed
    }

    /// 选中日期 ±n 月（PageUp/PageDown；钳制 + 页面跟随）。返回是否变化。
    pub fn move_months(&mut self, n: i32) -> bool {
        let next = clamp_ymd(add_months(self.selected, n), self.min, self.max);
        let changed = next != self.selected;
        self.selected = next;
        self.shown = (next.0, next.1);
        changed
    }

    /// Home/End：当月首/末日（QCalendarView MoveHome/MoveEnd）。
    pub fn page_edge(&mut self, end: bool) -> bool {
        let (y, m) = self.shown;
        let d = if end { days_in_month(y, m) } else { 1 };
        self.set_selected((y, m, d))
    }

    /// 导航翻页：以**光标**（显示月 + 选中日，钳到月长）±n 月为基准钳制翻页，
    /// 选中不动（`_q_prev/nextMonthClicked`：`getCurrentDate().addMonths(±1)`，
    /// 光标 = currentIndex 所在格 = updateCurrentPage 持续对齐的页内日期）。
    /// 返回页是否变化。
    pub fn navigate_months(&mut self, n: i32) -> bool {
        let day = self
            .selected
            .2
            .min(days_in_month(self.shown.0, self.shown.1));
        let base = (self.shown.0, self.shown.1, day);
        let target = clamp_ymd(add_months(base, n), self.min, self.max);
        let next = (target.0, target.1);
        if next == self.shown {
            return false;
        }
        self.shown = next;
        true
    }

    /// 月菜单选择（`_q_monthChanged`：基准 = 选中日期换到该月，钳制翻页）。
    pub fn select_month(&mut self, month: u32) -> bool {
        if !(1..=12).contains(&month) {
            return false;
        }
        let base = clamp_ymd((self.shown.0, month, self.selected.2), self.min, self.max);
        let next = (base.0, base.1);
        if next == self.shown {
            return false;
        }
        self.shown = next;
        true
    }

    /// 年编辑提交（`_q_yearEditingFinished`：选中日期换年，钳制翻页）。
    pub fn select_year(&mut self, year: i32) -> bool {
        let base = clamp_ymd((year, self.shown.1, self.selected.2), self.min, self.max);
        let next = (base.0, base.1);
        if next == self.shown {
            return false;
        }
        self.shown = next;
        true
    }

    /// 显示页钳制（min/max 变化后调用）。
    pub fn set_date_range(&mut self, min: Ymd, max: Ymd) {
        self.min = min;
        self.max = max;
        self.selected = clamp_ymd(self.selected, min, max);
        let page = clamp_ymd((self.shown.0, self.shown.1, 1), min, max);
        self.shown = (page.0, page.1);
    }

    /// 42 格网格（含跨月日）。
    pub fn grid(&self) -> Vec<Ymd> {
        month_grid(self.shown, self.first_day_of_week)
    }

    /// 月菜单某项是否可选（超 min/max 范围 disabled，`updateMonthMenu`）。
    pub fn month_enabled(&self, month: u32) -> bool {
        let (y, _) = self.shown;
        if y == self.min.0 {
            if month < self.min.1 {
                return false;
            }
        }
        if y == self.max.0 && month > self.max.1 {
            return false;
        }
        true
    }
}

/// 系统今日（**本地时区**，QDate::currentDate 语义；UTC 天数会差一天）。
fn today_ymd() -> Ymd {
    use chrono::Datelike as _;
    let d = chrono::Local::now().date_naive();
    (d.year(), d.month(), d.day())
}

// ---------------------------------------------------------------------------
// Calendar
// ---------------------------------------------------------------------------

/// α 覆写（Hsla 字段直改；comet.rs 同款）。
fn with_alpha(color: gpui_kit::Hsla, alpha: f32) -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        a: alpha.clamp(0.0, 1.0),
        ..color
    }
}

/// chevron 折线（combobox 同款 stroke 1.5；dir：<0 左尖、>0 右尖、0 下尖）。
fn paint_chevron(
    window: &mut Window,
    cx: f32,
    cy: f32,
    half_w: f32,
    half_h: f32,
    dir: i8,
    color: gpui_kit::Hsla,
) {
    let (x0, y0, x1, y1, x2, y2) = match dir {
        d if d < 0 => (
            cx + half_w,
            cy - half_h,
            cx - half_w,
            cy,
            cx + half_w,
            cy + half_h,
        ),
        d if d > 0 => (
            cx - half_w,
            cy - half_h,
            cx + half_w,
            cy,
            cx - half_w,
            cy + half_h,
        ),
        _ => (
            cx - half_w,
            cy - half_h,
            cx,
            cy + half_h,
            cx + half_w,
            cy - half_h,
        ),
    };
    let mut path = gpui_kit::PathBuilder::stroke(px(1.5));
    path.move_to(point(px(x0), px(y0)));
    path.line_to(point(px(x1), px(y1)));
    path.line_to(point(px(x2), px(y2)));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// 选中圆路径（progress.rs `circle_path` 同款四段三次贝塞尔，绝对坐标）。
fn circle_path(cx: f32, cy: f32, r: f32) -> gpui_kit::Path {
    let k = r * 0.552_284_8;
    let mut b = gpui_kit::PathBuilder::fill();
    b.move_to(point(px(cx + r), px(cy)));
    b.cubic_bezier_to(
        point(px(cx), px(cy + r)),
        point(px(cx + r), px(cy + k)),
        point(px(cx + k), px(cy + r)),
    );
    b.cubic_bezier_to(
        point(px(cx - r), px(cy)),
        point(px(cx - k), px(cy + r)),
        point(px(cx - r), px(cy + k)),
    );
    b.cubic_bezier_to(
        point(px(cx), px(cy - r)),
        point(px(cx - r), px(cy - k)),
        point(px(cx - k), px(cy - r)),
    );
    b.cubic_bezier_to(
        point(px(cx + r), px(cy)),
        point(px(cx + k), px(cy - r)),
        point(px(cx + r), px(cy - k)),
    );
    b.close();
    b.build().expect("circle path")
}

/// 选中日期回调（点格/键盘移动后触发，参数为钳制后的选中日期）。
type DateCb = Rc<dyn Fn(&Ymd, &mut Window, &mut App) + 'static>;
/// 翻页回调（prev/next/月菜单/年编辑后触发，参数为新显示页）。
type PageCb = Rc<dyn Fn(&(i32, u32), &mut Window, &mut App) + 'static>;

/// `QCalendarWidget`：导航条（上/下月、月菜单、年内联编辑）+ 7×6 月网格 +
/// 日期选中（今日缺省）。
///
/// 状态由调用方持有（[`CalendarState::new`] 即可）；日期数据与范围钳制全在
/// [`CalendarState`]，回调通知调用方。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct Calendar {
    id: ElementId,
    state: Entity<CalendarState>,
    on_selected: Option<DateCb>,
    on_page_changed: Option<PageCb>,
}

impl Calendar {
    /// 交互日历（state = 调用方持有的 [`CalendarState`] 实体）。
    pub fn new(id: impl Into<ElementId>, state: &Entity<CalendarState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            on_selected: None,
            on_page_changed: None,
        }
    }

    /// 选中日期变化回调。
    pub fn on_selected(mut self, cb: impl Fn(&Ymd, &mut Window, &mut App) + 'static) -> Self {
        self.on_selected = Some(Rc::new(cb));
        self
    }

    /// 显示页变化回调（翻页/选月/改年后）。
    pub fn on_page_changed(
        mut self,
        cb: impl Fn(&(i32, u32), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_page_changed = Some(Rc::new(cb));
        self
    }
}

/// 提交年内联编辑（Enter/点其它区域；Qt editingFinished 语义）。
fn commit_year_edit(
    state: &Entity<CalendarState>,
    on_page: Option<&PageCb>,
    window: &mut Window,
    cx: &mut App,
) {
    let (committed, page) = state.update(cx, |s, _| {
        if !s.year_editing {
            return (false, s.shown);
        }
        s.year_editing = false;
        let year: Option<i32> = s.year_buffer.trim().parse().ok();
        s.year_buffer.clear();
        if let Some(y) = year {
            s.select_year(y);
        }
        (true, s.shown)
    });
    if committed {
        if let Some(cb) = on_page {
            cb(&page, window, cx);
        }
    }
}

/// 月名文案（QCalendarModel::monthName → locale 长月名）。
fn month_label(month: u32) -> SharedString {
    i18n::t(&format!("dtk.calendar.month_{month}")).into()
}

/// 日名文案（QCalendarModel::dayName → locale 短日名；列序 = 首列星期起）。
fn day_label(col: usize, first_col_day: u32) -> SharedString {
    let dow = (first_col_day + col as u32) % 7; // 0=周一
    i18n::t(&format!("dtk.calendar.day_{dow}")).into()
}

impl RenderOnce for Calendar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let id = self.id.clone();
        let state = self.state.clone();

        // ---- 状态快照（read 借用期内拷出） ----
        let (shown, selected, min, max, first_col, year_editing, year_buffer, focus) = {
            let s = self.state.read(cx);
            (
                s.shown,
                s.selected,
                s.min,
                s.max,
                s.first_day_of_week,
                s.year_editing,
                s.year_buffer.clone(),
                s.focus_handle(),
            )
        };
        let grid = month_grid(shown, first_col);
        let on_selected = self.on_selected.clone();
        let on_page_changed = self.on_page_changed.clone();

        // ---- 真值色板 ----
        let base = p.base().to_hsla();
        let ink = with_alpha(p.window_text().to_hsla(), CALENDAR_INK_ALPHA);
        let dim = with_alpha(p.window_text().to_hsla(), CALENDAR_DIM_ALPHA);
        let disabled_text = with_alpha(ink, 0.9);
        let weekend = p.highlight().to_hsla();
        let sel_text = p.highlighted_text().to_hsla();
        let disabled_bg = p.q(ColorGroup::Normal, Role::Window).to_hsla();
        let hover_bg = p.item_background().to_hsla();
        let sep_color = with_alpha(p.frame_border().to_hsla(), CALENDAR_SEPARATOR_ALPHA);

        // ---- 公共判定 ----
        let sel_days = days_from_civil(selected.0, selected.1, selected.2);
        let is_weekend_col = |col: usize| -> bool {
            let dow = (first_col + col as u32) % 7; // 0=周一
            dow == 5 || dow == 6 // 周六/周日整列 Highlight（updateWeekendTextFormat）
        };

        // ---- 导航按钮（chevron canvas；hover = item_background 圆角 8） ----
        let prev_disabled = shown == (min.0, min.1);
        let next_disabled = shown == (max.0, max.1);
        let nav_btn = |bid: ElementId,
                       dir: i8,
                       disabled: bool,
                       ink: gpui_kit::Hsla,
                       hover_bg: gpui_kit::Hsla| {
            let mut b = div()
                .id(bid)
                .w(px(CALENDAR_NAV_BTN_WIDTH as f32))
                .h(px(CALENDAR_BUTTON_HEIGHT as f32))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .relative()
                .rounded(px(8.0))
                .a11y_role(a11y::Role::Button);
            b = if disabled {
                b.cursor_default()
            } else {
                b.cursor_pointer().hover(|s| s.bg(hover_bg))
            };
            b.child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let cx_ = f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.0;
                        let cy_ = f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.0;
                        // 探针：chevron 8×14 居中于 36×40 按钮
                        paint_chevron(window, cx_, cy_, 4.0, 7.0, dir, ink);
                    },
                )
                .absolute()
                .inset_0(),
            )
        };

        let prev_btn = nav_btn(
            child_id(&id, "prev"),
            -1,
            prev_disabled,
            if prev_disabled { disabled_text } else { ink },
            hover_bg,
        )
        .when(!prev_disabled, |b| {
            let st = state.clone();
            let cb_page = on_page_changed.clone();
            b.on_click(move |_, window, cx| {
                commit_year_edit(&st, cb_page.as_ref(), window, cx);
                let page = st.update(cx, |s, _| {
                    s.navigate_months(-1);
                    s.shown
                });
                if let Some(cb) = cb_page.as_ref() {
                    cb(&page, window, cx);
                }
            })
        })
        .a11y_id(a11y::id("calendar", &format!("{id}/prev")))
        .a11y_label(a11y::label(a11y::KEY_CALENDAR_PREV_MONTH));

        let next_btn = nav_btn(
            child_id(&id, "next"),
            1,
            next_disabled,
            if next_disabled { disabled_text } else { ink },
            hover_bg,
        )
        .when(!next_disabled, |b| {
            let st = state.clone();
            let cb_page = on_page_changed.clone();
            b.on_click(move |_, window, cx| {
                commit_year_edit(&st, cb_page.as_ref(), window, cx);
                let page = st.update(cx, |s, _| {
                    s.navigate_months(1);
                    s.shown
                });
                if let Some(cb) = cb_page.as_ref() {
                    cb(&page, window, cx);
                }
            })
        })
        .a11y_id(a11y::id("calendar", &format!("{id}/next")))
        .a11y_label(a11y::label(a11y::KEY_CALENDAR_NEXT_MONTH));

        // ---- 月名按钮（DropdownMenuArea 包裹 → 12 月菜单，超范围 disabled） ----
        let month_btn = div()
            .id(child_id(&id, "month-btn"))
            .h(px(CALENDAR_BUTTON_HEIGHT as f32))
            .flex()
            .items_center()
            .flex_shrink_0()
            .relative()
            .rounded(px(8.0))
            .cursor_pointer()
            .hover(|s| s.bg(hover_bg))
            .child(
                div()
                    .text_size(px(17.))
                    .text_color(ink)
                    .child(month_label(shown.1)),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let cx_ = f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.0;
                        let cy_ = f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.0;
                        // indicator 12×12 下尖 chevron（间隙 4 由 ml 承担）
                        paint_chevron(window, cx_, cy_, 5.0, 3.5, 0, ink);
                    },
                )
                .w(px(CALENDAR_INDICATOR_SIZE as f32))
                .h(px(CALENDAR_INDICATOR_SIZE as f32))
                .ml(px(4.0))
                .mr(px(6.0))
                .flex_shrink_0(),
            )
            .a11y_id(a11y::id("calendar", &format!("{id}/month")))
            .a11y_label(a11y::label(a11y::KEY_CALENDAR_SELECT_MONTH));

        let menu_state = state.clone();
        let menu_page_cb = on_page_changed.clone();
        let month_menu = DropdownMenuArea::new(child_id(&id, "month-menu"), move |menu, _, cx| {
            let mut menu = menu;
            for m in 1..=12u32 {
                let st = menu_state.clone();
                let cb = menu_page_cb.clone();
                let enabled = st.read(cx).month_enabled(m);
                menu = menu.item(
                    PopupMenuItem::new(month_label(m))
                        .disabled(!enabled)
                        .on_click(move |_, window, cx| {
                            let page = st.update(cx, |s, _| {
                                s.select_month(m);
                                s.shown
                            });
                            if let Some(cb) = cb.as_ref() {
                                cb(&page, window, cx);
                            }
                        }),
                );
            }
            menu
        })
        .child(month_btn);

        // ---- 年按钮 / 年内联编辑（qt_calendar_yearedit 原位替换 100×40） ----
        let year_area: AnyElement = if year_editing {
            // 无框行内编辑：数字/退格缓冲，Enter 提交、Escape 取消
            // （Qt = editingFinished；本编辑器失焦提交以「点其它区域先提交」近似）。
            let st = state.clone();
            let cb_page = on_page_changed.clone();
            let mut editor = div()
                .id(child_id(&id, "year-edit"))
                .w(px(100.0))
                .h(px(CALENDAR_BUTTON_HEIGHT as f32))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .text_size(px(17.))
                .text_color(if year_buffer.is_empty() { dim } else { ink })
                .child(if year_buffer.is_empty() {
                    SharedString::from(format!("{}", shown.0))
                } else {
                    year_buffer.clone().into()
                })
                .a11y_role(a11y::Role::Button)
                .a11y_id(a11y::id("calendar", &format!("{id}/year-edit")))
                .a11y_label(a11y::label(a11y::KEY_CALENDAR_SELECT_YEAR))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    let (done, page) = st.update(cx, |s, _| match key {
                        "enter" => {
                            let year: Option<i32> = s.year_buffer.trim().parse().ok();
                            s.year_editing = false;
                            s.year_buffer.clear();
                            if let Some(y) = year {
                                s.select_year(y);
                            }
                            (true, s.shown)
                        }
                        "escape" => {
                            s.year_editing = false;
                            s.year_buffer.clear();
                            (true, s.shown)
                        }
                        "backspace" => {
                            s.year_buffer.pop();
                            (false, s.shown)
                        }
                        k if k.len() == 1 && k.as_bytes()[0].is_ascii_digit() => {
                            if s.year_buffer.len() < 4 {
                                s.year_buffer.push_str(k);
                            }
                            (false, s.shown)
                        }
                        _ => (false, s.shown),
                    });
                    if done {
                        if let Some(cb) = cb_page.as_ref() {
                            cb(&page, window, cx);
                        }
                    }
                });
            if let Some(f) = focus.as_ref() {
                editor = editor.track_focus(f);
            }
            editor.into_any_element()
        } else {
            let st = state.clone();
            let focus_btn = focus.clone();
            div()
                .id(child_id(&id, "year-btn"))
                .h(px(CALENDAR_BUTTON_HEIGHT as f32))
                .flex()
                .items_center()
                .flex_shrink_0()
                .relative()
                .rounded(px(8.0))
                .cursor_pointer()
                .hover(|s| s.bg(hover_bg))
                .child(
                    div()
                        .text_size(px(17.))
                        .text_color(ink)
                        .child(SharedString::from(format!("{}", shown.0))),
                )
                .child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            let cx_ =
                                f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.0;
                            let cy_ =
                                f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.0;
                            paint_chevron(window, cx_, cy_, 5.0, 3.5, 0, ink);
                        },
                    )
                    .w(px(CALENDAR_INDICATOR_SIZE as f32))
                    .h(px(CALENDAR_INDICATOR_SIZE as f32))
                    .ml(px(4.0))
                    .mr(px(6.0))
                    .flex_shrink_0(),
                )
                .a11y_id(a11y::id("calendar", &format!("{id}/year")))
                .a11y_label(a11y::label(a11y::KEY_CALENDAR_SELECT_YEAR))
                .on_click(move |_, window, cx| {
                    // _q_yearClicked：进入编辑态；selectAll 语义 → 缓冲清空，
                    // 键入即整体替换（空缓冲显示当前年，暗色提示）
                    st.update(cx, |s, _| {
                        s.year_editing = true;
                        s.year_buffer.clear();
                    });
                    // [实验] 直接 focus
                    if let Some(f) = focus_btn.as_ref() {
                        window.focus(f, cx);
                    }
                })
                .into_any_element()
        };

        // ---- 导航条（Base 底、margins 9、月年紧邻组居中） ----
        let nav = div()
            .id(child_id(&id, "nav"))
            .w_full()
            .h(px(CALENDAR_NAV_HEIGHT as f32))
            .bg(base)
            .flex()
            .items_center()
            .px(px(CALENDAR_NAV_MARGIN as f32))
            .child(prev_btn)
            .child(div().flex_1())
            .child(month_menu)
            .child(year_area)
            .child(div().flex_1())
            .child(next_btn);

        // ---- 日名行 + 分隔线 ----
        let mut header_cells = Vec::with_capacity(7);
        for col in 0..7usize {
            let color = if is_weekend_col(col) { weekend } else { ink };
            header_cells.push(
                div()
                    .w(px(CALENDAR_CELL_WIDTH as f32))
                    .h(px(CALENDAR_CELL_HEIGHT as f32))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .text_size(px(15.))
                    .text_color(color)
                    .child(day_label(col, first_col)),
            );
        }
        let header = div()
            .id(child_id(&id, "header"))
            .relative()
            .w_full()
            .h(px(CALENDAR_CELL_HEIGHT as f32))
            .flex()
            .flex_shrink_0()
            .child(div().flex().children(header_cells))
            .child(
                div()
                    .absolute()
                    .left(px(CALENDAR_SEPARATOR_INSET as f32))
                    .right(px(CALENDAR_SEPARATOR_INSET as f32))
                    .bottom(px(0.0))
                    .h(px(CALENDAR_SEPARATOR_HEIGHT as f32))
                    .bg(sep_color),
            );

        // ---- 日网格（6 周 × 7 列；点格选中并切月） ----
        let mut week_rows = Vec::with_capacity(6);
        for week in 0..6usize {
            let mut cells = Vec::with_capacity(7);
            for col in 0..7usize {
                let idx = week * 7 + col;
                let date = grid[idx];
                let in_month = date.1 == shown.1;
                let is_sel = days_from_civil(date.0, date.1, date.2) == sel_days;
                let out_of_range = cmp_ymd(date, min) == std::cmp::Ordering::Less
                    || cmp_ymd(date, max) == std::cmp::Ordering::Greater;
                let color = if is_sel {
                    sel_text
                } else if is_weekend_col(col) {
                    weekend
                } else if !in_month {
                    dim
                } else {
                    ink
                };
                let mut cell = div()
                    .id(child_id(&id, format!("cell-{idx}")))
                    .relative()
                    .w(px(CALENDAR_CELL_WIDTH as f32))
                    .h(px(CALENDAR_CELL_HEIGHT as f32))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0();
                if is_sel {
                    // 选中圆先画（Qt：PE_PanelItemViewItem 圆 → 再画文字，白字压圆上）
                    let circle = weekend;
                    cell = cell.child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                let cx_ =
                                    f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.0;
                                let cy_ = f32::from(bounds.origin.y)
                                    + f32::from(bounds.size.height) / 2.0;
                                let r = (CALENDAR_SELECTION_DIAMETER / 2.0) as f32;
                                window.paint_path(circle_path(cx_, cy_, r), circle);
                            },
                        )
                        .absolute()
                        .inset_0(),
                    );
                }
                cell = cell
                    .text_size(px(15.))
                    .text_color(color)
                    .child(format!("{}", date.2));
                if out_of_range {
                    cell = cell.cursor_default().bg(disabled_bg);
                } else {
                    let st = state.clone();
                    let cb_sel = on_selected.clone();
                    let cb_page = on_page_changed.clone();
                    cell = cell.cursor_pointer().on_click(move |_, window, cx| {
                        commit_year_edit(&st, cb_page.as_ref(), window, cx);
                        let changed = st.update(cx, |s, _| s.set_selected(date));
                        if changed {
                            if let Some(cb) = cb_sel.as_ref() {
                                cb(&date, window, cx);
                            }
                        }
                        // 点跨月格 = 选中并切月（set_selected 内已跟随页面）
                        let page = st.read(cx).shown;
                        if let Some(cb) = cb_page.as_ref() {
                            cb(&page, window, cx);
                        }
                    });
                }
                cells.push(cell);
            }
            let row_sel = grid[week * 7..week * 7 + 7]
                .iter()
                .any(|d| days_from_civil(d.0, d.1, d.2) == sel_days);
            week_rows.push(
                div()
                    .id(child_id(&id, format!("row-{week}")))
                    .flex()
                    .flex_shrink_0()
                    .a11y_role(a11y::Role::Row)
                    .a11y_id(a11y::id("calendar_row", &format!("{id}/{week}")))
                    .when(row_sel, |d| d.a11y_selected(true))
                    .children(cells),
            );
        }
        let mut grid_div = div()
            .id(child_id(&id, "grid"))
            .w_full()
            .flex()
            .flex_col()
            .children(week_rows)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                let (moved, sel, page) = state.update(cx, |s, _| {
                    let moved = match key {
                        "left" => s.move_days(-1),
                        "right" => s.move_days(1),
                        "up" => s.move_days(-7),
                        "down" => s.move_days(7),
                        "home" => s.page_edge(false),
                        "end" => s.page_edge(true),
                        "pageup" => s.move_months(-1),
                        "pagedown" => s.move_months(1),
                        _ => false,
                    };
                    (moved, s.selected, s.shown)
                });
                if moved {
                    if let Some(cb) = on_selected.as_ref() {
                        cb(&sel, window, cx);
                    }
                    if let Some(cb) = on_page_changed.as_ref() {
                        cb(&page, window, cx);
                    }
                }
            });
        // 年编辑态：编辑器独占焦点句柄（同一 handle 一帧只能被一个节点
        // track——网格与编辑器同时 track 会把键派发给先注册的网格）。
        if let Some(f) = focus.as_ref() {
            if !year_editing {
                grid_div = grid_div.track_focus(f);
            }
        }

        // ---- 根容器 ----
        div()
            .id(child_id(&id, "root"))
            .w(px(CALENDAR_WIDTH as f32))
            .h(px(CALENDAR_HEIGHT as f32))
            .flex()
            .flex_col()
            .flex_shrink_0()
            .bg(base)
            .overflow_hidden()
            .a11y_role(a11y::Role::Table)
            .a11y_id(a11y::id("calendar", &format!("{id}")))
            .a11y_label(a11y::label(a11y::KEY_CALENDAR))
            .child(nav)
            .child(header)
            .child(grid_div)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_days_from_civil_roundtrip() {
        // 1970-01-01 = 0（周四）
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(day_of_week(1970, 1, 1), 3);
        // 2026-12-11 = 周五（oracle 截图：11 在周五列）
        assert_eq!(day_of_week(2026, 12, 11), 4);
        // 2026-12-15 = 周二（oracle 选中格 c1）
        assert_eq!(day_of_week(2026, 12, 15), 1);
        // 往返
        for &(y, m, d) in &[
            (2000, 2, 29),
            (2026, 12, 31),
            (1970, 1, 1),
            (2099, 12, 31),
            (2024, 1, 1),
        ] {
            let z = days_from_civil(y, m, d);
            assert_eq!(civil_from_days(z), (y, m, d));
        }
    }

    #[test]
    fn test_days_in_month() {
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2026, 12), 31);
        assert_eq!(days_in_month(2026, 4), 30);
        assert!(is_valid_ymd(2026, 12, 11));
        assert!(!is_valid_ymd(2026, 2, 29));
        assert!(!is_valid_ymd(2026, 13, 1));
        assert!(!is_valid_ymd(2026, 4, 31));
    }

    #[test]
    fn test_add_months_clamps_day() {
        // 月末加月钳制（QDate::addMonths）
        assert_eq!(add_months((2026, 1, 31), 1), (2026, 2, 28));
        assert_eq!(add_months((2024, 1, 31), 1), (2024, 2, 29));
        assert_eq!(add_months((2026, 3, 31), -1), (2026, 2, 28));
        assert_eq!(add_months((2026, 12, 15), 1), (2027, 1, 15));
        assert_eq!(add_months((2026, 1, 15), -1), (2025, 12, 15));
        // 4 年循环日不漂移
        assert_eq!(add_months((2026, 2, 28), 48), (2030, 2, 28));
    }

    #[test]
    fn test_month_grid_dec_2026() {
        // 2026-12，周一为首列（zh_CN）：oracle 截图 r0 = 30 1 2 3 4 5 6
        let grid = month_grid((2026, 12), 0);
        assert_eq!(grid[0], (2026, 11, 30));
        assert_eq!(grid[1], (2026, 12, 1));
        assert_eq!(grid[6], (2026, 12, 6));
        assert_eq!(grid[7], (2026, 12, 7));
        // Dec 15 = 周二 = 第 2 周（index 15）第 1 列
        assert_eq!(grid[15], (2026, 12, 15));
        assert_eq!(grid[41], (2027, 1, 10));
        // 逐格连续
        for w in 0..5 {
            assert_eq!(grid[w + 1], add_days(grid[w], 1));
        }
    }

    #[test]
    fn test_month_grid_sunday_first() {
        // 周日为首列：2026-12-01 = 周二 → col_first = 2 → 起始 = 11-29
        let grid = month_grid((2026, 12), 6);
        assert_eq!(grid[0], (2026, 11, 29));
        assert_eq!(grid[4], (2026, 12, 3)); // 周四 = col 4
    }

    #[test]
    fn test_grid_index() {
        assert_eq!(grid_index((2026, 12), 0, (2026, 12, 15)), Some(15));
        assert_eq!(grid_index((2026, 12), 0, (2026, 11, 30)), Some(0));
        assert_eq!(grid_index((2026, 12), 0, (2027, 1, 10)), Some(41));
        assert_eq!(grid_index((2026, 12), 0, (2026, 10, 1)), None);
    }

    #[test]
    fn test_clamp_ymd() {
        let min = (2020, 1, 1);
        let max = (2035, 12, 31);
        assert_eq!(clamp_ymd((2019, 5, 5), min, max), min);
        assert_eq!(clamp_ymd((2036, 1, 1), min, max), max);
        assert_eq!(clamp_ymd((2026, 12, 15), min, max), (2026, 12, 15));
        assert_eq!(
            cmp_ymd((2026, 12, 31), (2027, 1, 1)),
            std::cmp::Ordering::Less
        );
        assert_eq!(
            cmp_ymd((2026, 12, 31), (2026, 12, 31)),
            std::cmp::Ordering::Equal
        );
    }

    #[test]
    fn test_state_today_and_select() {
        let mut st = CalendarState::today();
        let today = st.selected;
        assert_eq!(st.shown, (today.0, today.1));
        // 选中跨月日 → 跟随切月
        assert!(st.set_selected((2025, 3, 8)));
        assert_eq!(st.selected, (2025, 3, 8));
        assert_eq!(st.shown, (2025, 3));
        // 同日重选 → no-op
        assert!(!st.set_selected((2025, 3, 8)));
        // 非法日期 → 拒绝
        assert!(!st.set_selected((2025, 2, 30)));
        assert_eq!(st.selected, (2025, 3, 8));
    }

    #[test]
    fn test_state_navigation() {
        let mut st = CalendarState::today();
        st.set_selected((2026, 12, 15));
        // prev/next 翻页：光标 = 显示月+选中日；选中不动
        assert!(st.navigate_months(-1));
        assert_eq!(st.shown, (2026, 11));
        assert_eq!(st.selected, (2026, 12, 15));
        assert!(st.navigate_months(1));
        assert_eq!(st.shown, (2026, 12));
        assert!(st.navigate_months(1));
        assert_eq!(st.shown, (2027, 1));
        assert!(st.navigate_months(-1));
        assert_eq!(st.shown, (2026, 12));
        // 边界钳制：选中已到界，再翻页 = 页面钉在界月（翻页基准 = 选中日期）
        st.set_date_range((2026, 10, 1), (2027, 2, 28));
        st.set_selected((2026, 10, 1));
        st.shown = (2026, 10);
        assert!(!st.navigate_months(-1));
        st.set_selected((2027, 2, 28));
        st.shown = (2027, 2);
        assert!(!st.navigate_months(1));
    }

    #[test]
    fn test_state_keyboard_moves() {
        let mut st = CalendarState::today();
        st.set_selected((2026, 12, 15));
        assert!(st.move_days(-1));
        assert_eq!(st.selected, (2026, 12, 14));
        assert!(st.move_days(-7));
        assert_eq!(st.selected, (2026, 12, 7));
        assert_eq!(st.shown, (2026, 12));
        // 跨月移动跟随页面
        st.set_selected((2026, 12, 1));
        st.move_days(-1);
        assert_eq!(st.selected, (2026, 11, 30));
        assert_eq!(st.shown, (2026, 11));
        // Home/End
        st.set_selected((2026, 12, 15));
        assert!(st.page_edge(false));
        assert_eq!(st.selected, (2026, 12, 1));
        assert!(st.page_edge(true));
        assert_eq!(st.selected, (2026, 12, 31));
        // PageUp/Down
        st.set_selected((2026, 12, 15));
        assert!(st.move_months(-1));
        assert_eq!(st.selected, (2026, 11, 15));
        // 边界钳制（移动到界外 = 停在界上，返回 false）
        st.set_date_range((2026, 11, 5), (2099, 12, 31));
        st.selected = (2026, 11, 5);
        st.shown = (2026, 11);
        assert!(!st.move_days(-1));
    }

    #[test]
    fn test_state_month_menu_and_year() {
        let mut st = CalendarState::today();
        st.set_selected((2026, 12, 15));
        assert!(st.select_month(3));
        assert_eq!(st.shown, (2026, 3));
        assert!(st.select_year(2030));
        assert_eq!(st.shown, (2030, 3));
        // 范围外月 disabled
        st.set_date_range((2026, 6, 1), (2027, 2, 28));
        st.shown = (2026, 8);
        assert!(!st.month_enabled(5));
        assert!(st.month_enabled(6));
        assert!(!st.month_enabled(3));
        st.shown = (2027, 1);
        assert!(!st.month_enabled(3));
        assert!(st.month_enabled(2));
    }

    #[test]
    fn test_constants_match_oracle() {
        // DTK6 oracle：392×282（7×56 + 58 + 7×32）
        assert_eq!(CALENDAR_WIDTH, 392.0);
        assert_eq!(CALENDAR_HEIGHT, 282.0);
        assert_eq!(CALENDAR_NAV_HEIGHT, 58.0);
        assert_eq!(CALENDAR_NAV_MARGIN, 9.0);
        assert_eq!(CALENDAR_SELECTION_DIAMETER, 30.0);
        assert_eq!(CALENDAR_SEPARATOR_HEIGHT, 2.0);
        assert_eq!(CALENDAR_SEPARATOR_INSET, 10.0);
        assert_eq!(CALENDAR_BTN_TEXT_EXTRA, 22.0);
    }
}
