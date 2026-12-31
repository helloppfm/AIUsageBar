use crate::language::Language;
use serde_json::{Value, json};
use std::{env, fs, path::PathBuf, ptr::null};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::w,
};

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Config {
    pub language: Language,
    pub direction: u8, // 0 auto, 1 horizontal, 2 vertical
    pub metric: u8,    // 0 short quota, 1 weekly, 2 today
    pub offset: [Option<f64>; 2],
}
fn path(app: &str) -> Option<PathBuf> {
    Some(
        PathBuf::from(env::var_os("LOCALAPPDATA")?)
            .join(app)
            .join("settings.json"),
    )
}
fn read(path: Option<PathBuf>) -> Option<Value> {
    serde_json::from_slice(&fs::read(path?).ok()?).ok()
}
impl Config {
    pub fn load() -> Self {
        if let Some(v) = read(path("AIUsageBar")) {
            return Self::from_json(&v);
        }
        // Before the rename, settings lived in the UsageRail folder. Copy them once.
        let Some(v) = read(path("UsageRail")) else {
            return Self::default();
        };
        let config = Self::from_json(&v);
        config.save();
        config
    }
    fn from_json(v: &Value) -> Self {
        Self {
            language: match v["language"].as_str() {
                Some("ko") => Language::Korean,
                Some("en") => Language::English,
                _ => Language::default(),
            },
            direction: v["direction"].as_u64().unwrap_or(0).min(2) as u8,
            metric: v["metric"].as_u64().unwrap_or(0).min(2) as u8,
            offset: std::array::from_fn(|i| v["offset"][i].as_f64().map(|n| n.clamp(0., 1.))),
        }
    }
    fn to_json(self) -> Value {
        json!({
            "language": self.language.pick("ko", "en"),
            "direction": self.direction,
            "metric": self.metric,
            "offset": self.offset
        })
    }
    pub fn save(&self) {
        if let Some(p) = path("AIUsageBar") {
            let _ = fs::create_dir_all(p.parent().unwrap());
            let _ = fs::write(p, self.to_json().to_string());
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Box2 {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl From<RECT> for Box2 {
    fn from(r: RECT) -> Self {
        Self {
            x: r.left,
            y: r.top,
            w: r.right - r.left,
            h: r.bottom - r.top,
        }
    }
}
pub fn rect(h: HWND) -> Box2 {
    unsafe {
        let mut r = RECT::default();
        GetWindowRect(h, &mut r);
        r.into()
    }
}
// Both windows are topmost, so the shell can raise `other` over `h` while `h` still counts as visible.
pub fn covered(h: HWND, other: HWND) -> bool {
    let mut above = h;
    // The order can change while we walk it, so bound the loop.
    for _ in 0..4096 {
        above = unsafe { GetWindow(above, GW_HWNDPREV) };
        if above.is_null() {
            return false;
        }
        if above == other {
            return true;
        }
    }
    false
}
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Bar {
    pub bounds: Box2,
    pub work: Box2,
    pub screen: Box2,
    pub tray: i32,
    pub dpi: u32,
}
impl Bar {
    pub fn get() -> Option<Self> {
        unsafe {
            let h = FindWindowW(w!("Shell_TrayWnd"), null());
            if h.is_null() {
                return None;
            }
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY), &mut info);
            let mut b = Self {
                bounds: rect(h),
                work: info.rcWork.into(),
                screen: info.rcMonitor.into(),
                tray: 0,
                dpi: GetDpiForWindow(h).max(96),
            };
            let notify = FindWindowExW(h, std::ptr::null_mut(), w!("TrayNotifyWnd"), null());
            let t = rect(notify);
            b.tray = if b.vertical() { t.h } else { t.w };
            Some(b)
        }
    }
    pub fn vertical(self) -> bool {
        self.bounds.h > self.bounds.w
    }
    pub fn column(self, c: Config) -> bool {
        c.direction == 2 || (c.direction == 0 && self.vertical())
    }
    pub fn px(self, n: i32) -> i32 {
        (n * self.dpi as i32 + 48) / 96
    }
    pub fn hidden(self) -> bool {
        let (b, s) = (self.bounds, self.screen);
        b.x + b.w <= s.x + 3 || b.x >= s.x + s.w - 3 || b.y + b.h <= s.y + 3 || b.y >= s.y + s.h - 3
    }
    pub fn span(self, widget: Box2) -> i32 {
        if self.vertical() {
            self.bounds.h - widget.h
        } else {
            self.bounds.w - widget.w
        }
    }
    pub fn widget(self, c: Config) -> Box2 {
        let b = self.bounds;
        let col = self.column(c);
        let vert = self.vertical();
        let mut r = if col {
            Box2 {
                w: if vert {
                    (b.w - self.px(6)).clamp(self.px(46), self.px(132))
                } else {
                    self.px(132)
                },
                h: self.px(if vert && b.w < self.px(90) && c.metric != 2 {
                    224
                } else {
                    184
                }),
                ..Default::default()
            }
        } else {
            Box2 {
                w: self.px(if c.metric == 2 { 308 } else { 352 }),
                h: if vert {
                    self.px(44)
                } else {
                    (b.h - self.px(4)).clamp(self.px(32), self.px(48))
                },
                ..Default::default()
            }
        };
        let span = self.span(r).max(0);
        let tray = if self.tray > 0 {
            self.tray
        } else {
            self.px(if vert { 174 } else { 256 })
        };
        let default = if !vert && self.screen.w >= self.px(1280) {
            // Keep clear of centered task buttons on Windows 11.
            self.px(148).min(span / 5)
        } else {
            span - tray - self.px(12)
        };
        let pos = c.offset[vert as usize]
            .map_or(default, |n| (span as f64 * n).round() as i32)
            .clamp(0, span);
        r.x = b.x + if vert { (b.w - r.w) / 2 } else { pos };
        r.y = b.y + if vert { pos } else { (b.h - r.h) / 2 };
        r.fit(self.screen)
    }
    pub fn panel(self, r: Box2) -> Box2 {
        let (w, h, g) = (self.px(398), self.px(476), self.px(10));
        let mut p = Box2 {
            x: r.x + (r.w - w) / 2,
            y: r.y + (r.h - h) / 2,
            w,
            h,
        };
        if self.vertical() {
            p.x = if r.x < self.screen.x + self.screen.w / 2 {
                r.x + r.w + g
            } else {
                r.x - w - g
            }
        } else {
            p.y = if r.y < self.screen.y + self.screen.h / 2 {
                r.y + r.h + g
            } else {
                r.y - h - g
            }
        }
        let a = self.work;
        p.fit(Box2 {
            x: a.x + g,
            y: a.y + g,
            w: a.w - 2 * g,
            h: a.h - 2 * g,
        })
    }
}
impl Box2 {
    fn fit(mut self, s: Box2) -> Self {
        self.x = self.x.clamp(s.x, s.x + (s.w - self.w).max(0));
        self.y = self.y.clamp(s.y, s.y + (s.h - self.h).max(0));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn english_is_the_default_without_a_valid_language() {
        assert_eq!(Config::default().language, Language::English);
        for v in [Value::Null, json!({}), json!({"language":"unknown"})] {
            assert_eq!(Config::from_json(&v).language, Language::English);
        }
    }
    #[test]
    fn language_setting_preserves_existing_preferences() {
        let mut c = Config::from_json(&json!({"direction":2,"metric":1,"offset":[0.45,null]}));
        assert_eq!(c.language, Language::English);
        assert_eq!(c.offset, [Some(0.45), None]);
        assert_eq!((c.direction, c.metric), (2, 1));
        for language in [Language::English, Language::Korean] {
            c.language = language;
            assert_eq!(Config::from_json(&c.to_json()), c);
        }
    }
    #[test]
    fn all_edges() {
        for dpi in [96, 144, 192] {
            for (x, y, w, h) in [
                (0, 0, 1920, 48),
                (0, 1032, 1920, 48),
                (0, 0, 80, 1080),
                (1840, 0, 80, 1080),
            ] {
                let screen = Box2 {
                    x: 0,
                    y: 0,
                    w: 1920,
                    h: 1080,
                };
                let b = Bar {
                    bounds: Box2 { x, y, w, h },
                    screen,
                    work: screen,
                    dpi,
                    tray: 120,
                };
                for direction in 0..=2 {
                    let c = Config {
                        direction,
                        ..Default::default()
                    };
                    let r = b.widget(c);
                    assert_eq!(r.h > r.w, b.column(c));
                    assert_eq!(r, r.fit(screen));
                    assert_eq!(b.panel(r), b.panel(r).fit(screen));
                }
            }
        }
    }
    #[test]
    fn detects_a_window_raised_above() {
        unsafe {
            let window = || {
                CreateWindowExW(
                    WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                    w!("STATIC"),
                    null(),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    null(),
                )
            };
            let raise = |h| {
                SetWindowPos(
                    h,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                )
            };
            let (rail, bar) = (window(), window());
            assert!(!rail.is_null() && !bar.is_null());
            raise(bar);
            assert!(covered(rail, bar));
            raise(rail);
            assert!(!covered(rail, bar));
            DestroyWindow(rail);
            DestroyWindow(bar);
        }
    }
    #[test]
    #[ignore]
    fn desktop() {
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        println!("{:?}", Bar::get());
    }
}
