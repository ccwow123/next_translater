//! 窗口行为：置顶对齐、贴边自动收起成窄条、启动还原几何。
//!
//! 全部在 Rust 侧完成——`capabilities/default.json` 只放开 `core:default`，
//! 前端没有 `set-always-on-top` / `set-size` 的权限，窗口写操作一律走这里。
//!
//! 坐标语义（写错会每次收起漂移）：
//! - `set_size` 是**内尺寸**（client area）
//! - `set_position` / `outer_position` / `outer_size` 是**外框**（含边框）
//! - 左/上边收起完全不调 `set_position`，让左上角原地不动；右边收起先把外框
//!   右沿对齐到屏幕右沿再缩内尺寸（`set_size` 不会移动左上角）。

use crate::state::AppState;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Size, WebviewWindow,
};

/// 与 `tauri.conf.json` 的 minWidth / minHeight 保持一致（逻辑像素）。
/// 收起时临时放开，展开时恢复；改 conf 必须同步这里。
const MIN_W: f64 = 980.0;
const MIN_H: f64 = 640.0;
/// 贴边判定容差（物理像素）
const SNAP_PX: i32 = 4;
/// 条带命中容差：鼠标偏离条带几个像素也算进去
const HIT_SLACK: i32 = 4;
/// 外框小于这个尺寸就不参与收起（说明已经是条带）
const COLLAPSE_GUARD: u32 = 120;
/// 轮询间隔
const TICK: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    fn right(&self) -> i32 {
        self.x + self.w as i32
    }
    fn bottom(&self) -> i32 {
        self.y + self.h as i32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub edge: Edge,
    /// 收起后的**内尺寸**（`set_size` 的语义）
    pub inner: (u32, u32),
    /// 收起后需要显式设置的外位置；`None` 表示左上角原地不动
    pub pos: Option<(i32, i32)>,
}

/// 贴着左/右/上边 → 给出收起计划；不贴边、或已经是条带 → `None`。
///
/// 纯几何，不碰 tauri 类型，便于单测。优先左右（竖条更符合工具栏直觉），其次上边。
pub fn plan_collapse(outer: Rect, mon: Rect, inner: (u32, u32), strip: u32) -> Option<Plan> {
    if outer.w <= COLLAPSE_GUARD || outer.h <= COLLAPSE_GUARD {
        return None;
    }
    let strip = strip.clamp(4, 200);
    // 内尺寸已经不宽于条带，说明正在收起态，别重复收
    if inner.0 <= strip || inner.1 <= strip {
        return None;
    }

    let d_left = (outer.x - mon.x).abs();
    let d_right = (mon.right() - outer.right()).abs();
    let d_top = (outer.y - mon.y).abs();

    if d_left <= SNAP_PX {
        return Some(Plan {
            edge: Edge::Left,
            inner: (strip, inner.1),
            // 显式吸附到工作区左沿：贴边判定有 4px 容差，不吸附会有一条挂在屏幕外
            pos: Some((mon.x, outer.y)),
        });
    }
    if d_right <= SNAP_PX {
        return Some(Plan {
            edge: Edge::Right,
            inner: (strip, inner.1),
            // 条带右沿压屏幕右沿；缩内尺寸时左上角不动，多出来的边框自然落到屏幕外
            pos: Some((mon.right() - strip as i32, outer.y)),
        });
    }
    if d_top <= SNAP_PX {
        return Some(Plan {
            edge: Edge::Top,
            inner: (inner.0, strip),
            pos: Some((outer.x, mon.y)),
        });
    }
    None
}

/// 光标是否落在给定矩形（含容差）内；容差 0 即「鼠标在窗口上」
pub fn hit_strip(outer: Rect, cursor: (i32, i32), slack: i32) -> bool {
    cursor.0 >= outer.x - slack
        && cursor.0 <= outer.right() + slack
        && cursor.1 >= outer.y - slack
        && cursor.1 <= outer.bottom() + slack
}

/// 记录的位置是否与任一显示器有足够重叠（拔掉副屏后启动不该把窗口放到不存在的坐标上）
pub fn intersects_enough(saved: Rect, monitors: &[Rect], min_overlap: i32) -> bool {
    monitors.iter().any(|m| {
        let w = saved.right().min(m.right()) - saved.x.max(m.x);
        let h = saved.bottom().min(m.bottom()) - saved.y.max(m.y);
        w >= min_overlap && h >= min_overlap
    })
}

#[derive(Clone, Copy, Debug)]
struct Saved {
    outer_pos: (i32, i32),
    inner_size: (u32, u32),
    prev_topmost: bool,
}

struct Ctl {
    collapsed: Option<Saved>,
    /// 鼠标离开窗口的起始时刻（未贴边时保持 None）
    away_since: Option<Instant>,
    applied_topmost: Option<bool>,
    /// 上一 tick 的焦点态；只在 false→true 的跳变时展开，
    /// 否则「刚收起时窗口本来就还有焦点」会立刻弹回来
    prev_focused: bool,
}

impl Default for Ctl {
    fn default() -> Self {
        Self {
            collapsed: None,
            away_since: None,
            applied_topmost: None,
            prev_focused: true,
        }
    }
}

fn ctl() -> &'static Mutex<Ctl> {
    static CTL: OnceLock<Mutex<Ctl>> = OnceLock::new();
    CTL.get_or_init(|| Mutex::new(Ctl::default()))
}

fn outer_rect(win: &WebviewWindow) -> Option<Rect> {
    let p = win.outer_position().ok()?;
    let s = win.outer_size().ok()?;
    Some(Rect {
        x: p.x,
        y: p.y,
        w: s.width,
        h: s.height,
    })
}

fn inner_size(win: &WebviewWindow) -> Option<(u32, u32)> {
    let s = win.inner_size().ok()?;
    Some((s.width, s.height))
}

/// 用**工作区**而不是整块显示器：任务栏在左/右/上时，条带不该压在任务栏上
fn monitor_rect(win: &WebviewWindow) -> Option<Rect> {
    let m = win.current_monitor().ok()??;
    let a = m.work_area();
    Some(Rect {
        x: a.position.x,
        y: a.position.y,
        w: a.size.width,
        h: a.size.height,
    })
}

fn monitor_rects(win: &WebviewWindow) -> Vec<Rect> {
    win.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let a = m.work_area();
            Rect {
                x: a.position.x,
                y: a.position.y,
                w: a.size.width,
                h: a.size.height,
            }
        })
        .collect()
}

/// 启动时按配置还原几何与置顶。尺寸/位置缺失（0/None）就沿用 tauri.conf 的中置默认值。
/// 启动还原。**必须在 `setup()` 里、`spawn()` 之前调用**：
/// ① 主线程上窗口 setter 才是同步内联执行的；② 顺序反了会先闪一下中置再跳走。
pub fn restore(app: &AppHandle) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let cfg = app.state::<AppState>().config();
    let w = &cfg.window;

    if w.w > 0 && w.h > 0 {
        if let (Some(x), Some(y)) = (w.x, w.y) {
            let saved = Rect {
                x,
                y,
                w: w.w,
                h: w.h,
            };
            if intersects_enough(saved, &monitor_rects(&win), 80) {
                let _ = win.set_position(PhysicalPosition::new(x, y));
            }
        }
        let _ = win.set_size(PhysicalSize::new(w.w, w.h));
    }
    let _ = win.set_always_on_top(w.always_on_top);

    if let Ok(mut st) = ctl().lock() {
        st.applied_topmost = Some(w.always_on_top);
        st.prev_focused = true;
    }
}

/// 图钉 / 设置页开关点下去后的即时反馈（不等 400ms 防抖落盘）。
///
/// 收起态不在这里处理：条带期间置顶由轮询循环强制打开，交由它维护，
/// 且用 `try_lock` 避免和循环互相等。
pub fn apply_now(app: &AppHandle) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let collapsed = ctl()
        .try_lock()
        .map(|g| g.collapsed.is_some())
        .unwrap_or(true);
    if collapsed {
        return;
    }
    let b = app.state::<AppState>().behavior();
    let _ = win.set_always_on_top(b.always_on_top);
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut tick = tokio::time::interval(TICK);
        loop {
            tick.tick().await;
            step(&app);
        }
    });
}

fn step(app: &AppHandle) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let b = app.state::<AppState>().behavior();
    let Ok(mut st) = ctl().lock() else {
        return;
    };

    if let Some(saved) = st.collapsed {
        let focused = win.is_focused().unwrap_or(false);
        let regained = focused && !st.prev_focused;
        st.prev_focused = focused;
        let expand = !b.auto_hide
            || win.is_minimized().unwrap_or(false)
            || regained
            || outer_rect(&win)
                .zip(cursor::get())
                .map(|(o, c)| hit_strip(o, c, HIT_SLACK))
                .unwrap_or(false);
        if expand {
            expand_now(&win, saved, &mut st);
        }
        return;
    }

    // 置顶对齐（未收起时才由用户配置决定）
    if st.applied_topmost != Some(b.always_on_top) {
        let _ = win.set_always_on_top(b.always_on_top);
        st.applied_topmost = Some(b.always_on_top);
    }

    // 关闭收起时走最省事路径：一次窗口查询都不做
    if !b.auto_hide {
        st.away_since = None;
        return;
    }
    // 窗口被「关闭到托盘」隐藏后不参与贴边收起：看不见的窗口被收成 8px 条带，
    // 之后从托盘叫回来尺寸就是错的
    if !win.is_visible().unwrap_or(true) {
        st.away_since = None;
        return;
    }
    if win.is_minimized().unwrap_or(false)
        || win.is_maximized().unwrap_or(false)
        || win.is_fullscreen().unwrap_or(false)
    {
        st.away_since = None;
        return;
    }
    // 只为让 `prev_focused` 跟上真实状态；展开判定在上面那个分支
    st.prev_focused = win.is_focused().unwrap_or(true);

    let (Some(outer), Some(inner), Some(mon), Some(cursor)) = (
        outer_rect(&win),
        inner_size(&win),
        monitor_rect(&win),
        cursor::get(),
    ) else {
        st.away_since = None;
        return;
    };

    if hit_strip(outer, cursor, 0) {
        st.away_since = None;
        return;
    }
    let Some(plan) = plan_collapse(outer, mon, inner, b.auto_hide_strip_px) else {
        st.away_since = None;
        return;
    };

    match st.away_since {
        None => st.away_since = Some(Instant::now()),
        Some(t) => {
            if t.elapsed() >= Duration::from_millis(b.auto_hide_delay_ms as u64) {
                collapse_now(&win, plan, outer, inner, &mut st);
            }
        }
    }
}

fn collapse_now(win: &WebviewWindow, plan: Plan, outer: Rect, inner: (u32, u32), st: &mut Ctl) {
    // 整段操作必须回主线程执行：工作线程上 `set_decorations` 走 PostMessageW（异步），
    // 而 `set_size` 是同步的，两者顺序会反过来——条带宽度会随边框厚度漂移。
    let w = win.clone();
    let _ = win.run_on_main_thread(move || {
        // 先摘标题栏：8px 宽的标题栏既丑，也容易被系统最小跟踪尺寸拦
        if w.set_decorations(false).is_err() {
            return;
        }
        let _ = w.set_min_size(Some(Size::Physical(PhysicalSize::new(1, 1))));
        if let Some((x, y)) = plan.pos {
            let _ = w.set_position(PhysicalPosition::new(x, y));
        }
        if w.set_size(PhysicalSize::new(plan.inner.0, plan.inner.1)).is_err() {
            // 缩不下就把装饰与最小尺寸还回去，避免留下一个没标题栏的大窗口
            let _ = w.set_decorations(true);
            let _ = w.set_min_size(Some(Size::Logical(LogicalSize::new(MIN_W, MIN_H))));
            return;
        }
        let _ = w.set_always_on_top(true);
    });

    st.collapsed = Some(Saved {
        outer_pos: (outer.x, outer.y),
        inner_size: inner,
        prev_topmost: st.applied_topmost.unwrap_or(false),
    });
    st.applied_topmost = Some(true);
    st.away_since = None;
    crate::logging::info(&format!(
        "窗口贴边收起：{:?} {}px",
        plan.edge,
        plan.inner.0.min(plan.inner.1)
    ));
}

fn expand_now(win: &WebviewWindow, saved: Saved, st: &mut Ctl) {
    // 与收起同理：先还原装饰与最小尺寸，再落位置与内尺寸，整段在主线程按序执行
    let w = win.clone();
    let _ = win.run_on_main_thread(move || {
        let _ = w.set_min_size(Some(Size::Logical(LogicalSize::new(MIN_W, MIN_H))));
        let _ = w.set_decorations(true);
        let _ = w.set_position(PhysicalPosition::new(saved.outer_pos.0, saved.outer_pos.1));
        let _ = w.set_size(PhysicalSize::new(saved.inner_size.0, saved.inner_size.1));
        let _ = w.set_always_on_top(saved.prev_topmost);
    });

    st.applied_topmost = Some(saved.prev_topmost);
    st.collapsed = None;
    st.away_since = None;
    crate::logging::info("窗口从边缘条带展开");
}

/// 光标位置：与 `webview2.rs` 一样直接链 user32，不额外引 crate。
mod cursor {
    #[cfg(windows)]
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[cfg(windows)]
    #[link(name = "user32")]
    extern "system" {
        fn GetCursorPos(p: *mut Point) -> i32;
    }

    #[cfg(windows)]
    pub fn get() -> Option<(i32, i32)> {
        let mut p = Point { x: 0, y: 0 };
        // SAFETY: GetCursorPos 只写我们传入的 POINT，失败返回 0
        unsafe {
            if GetCursorPos(&mut p) != 0 {
                Some((p.x, p.y))
            } else {
                None
            }
        }
    }

    #[cfg(not(windows))]
    pub fn get() -> Option<(i32, i32)> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON: Rect = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };

    #[test]
    fn collapses_left_edge_in_place() {
        let outer = Rect {
            x: 0,
            y: 100,
            w: 1280,
            h: 840,
        };
        let plan = plan_collapse(outer, MON, (1264, 801), 8).expect("贴左边应收起");
        assert_eq!(plan.edge, Edge::Left);
        assert_eq!(plan.inner, (8, 801));
        // 显式吸附到工作区左沿，避免容差留下一条挂在屏幕外
        assert_eq!(plan.pos, Some((0, 100)));
    }

    #[test]
    fn snaps_left_edge_even_within_tolerance() {
        let outer = Rect {
            x: 3,
            y: 100,
            w: 1280,
            h: 840,
        };
        let plan = plan_collapse(outer, MON, (1264, 801), 8).expect("3px 内仍算贴边");
        assert_eq!(plan.pos, Some((0, 100)));
    }

    #[test]
    fn collapses_right_edge_and_pins_strip_to_screen_edge() {
        let outer = Rect {
            x: 640,
            y: 100,
            w: 1280,
            h: 840,
        };
        let plan = plan_collapse(outer, MON, (1264, 801), 8).expect("贴右边应收起");
        assert_eq!(plan.edge, Edge::Right);
        assert_eq!(plan.inner, (8, 801));
        assert_eq!(plan.pos, Some((1912, 100)));
    }

    #[test]
    fn collapses_top_edge() {
        let outer = Rect {
            x: 200,
            y: 0,
            w: 1280,
            h: 840,
        };
        let plan = plan_collapse(outer, MON, (1264, 801), 8).expect("贴上边应收起");
        assert_eq!(plan.edge, Edge::Top);
        assert_eq!(plan.inner, (1264, 8));
        assert_eq!(plan.pos, Some((200, 0)));
    }

    #[test]
    fn ignores_windows_away_from_edges() {
        let outer = Rect {
            x: 320,
            y: 120,
            w: 1280,
            h: 840,
        };
        assert!(plan_collapse(outer, MON, (1264, 801), 8).is_none());
    }

    #[test]
    fn ignores_windows_that_are_already_strips() {
        let outer = Rect {
            x: 0,
            y: 100,
            w: 8,
            h: 840,
        };
        assert!(plan_collapse(outer, MON, (0, 801), 8).is_none());
    }

    #[test]
    fn hit_strip_respects_slack() {
        let strip = Rect {
            x: 1912,
            y: 100,
            w: 8,
            h: 840,
        };
        assert!(hit_strip(strip, (1915, 500), 4));
        assert!(hit_strip(strip, (1910, 500), 4));
        assert!(!hit_strip(strip, (1900, 500), 4));
        assert!(!hit_strip(strip, (1915, 1200), 4));
    }

    #[test]
    fn rejects_saved_position_on_missing_monitor() {
        let saved = Rect {
            x: 3000,
            y: 200,
            w: 1280,
            h: 840,
        };
        assert!(!intersects_enough(saved, &[MON], 80));
        let saved = Rect {
            x: 100,
            y: 100,
            w: 1280,
            h: 840,
        };
        assert!(intersects_enough(saved, &[MON], 80));
    }
}
