use crate::{language::Language, layout::*, usage::*};
use windows_sys::{
    Win32::{Foundation::*, Graphics::Gdi::*},
    core::w,
};

const BG: u32 = 0x141920;
const CARD: u32 = 0x202731;
const LIGHT: u32 = 0xF2F6FC;
const DIM: u32 = 0xACB9C9;
const LINE: u32 = 0x34404F;
const ACCENTS: [u32; 4] = [0x61E2C7, 0xFFA788, 0x8EC9FF, 0xC7A6FF];

fn rgb(n: u32) -> u32 {
    n.swap_bytes() >> 8
}
struct Canvas {
    dc: HDC,
    bar: Bar,
}
impl Canvas {
    fn px(&self, n: i32) -> i32 {
        self.bar.px(n)
    }
    fn rect(&self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        RECT {
            left: self.px(x),
            top: self.px(y),
            right: self.px(x + w),
            bottom: self.px(y + h),
        }
    }
    fn fill(&self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        unsafe {
            let brush = CreateSolidBrush(rgb(color));
            FillRect(self.dc, &self.rect(x, y, w, h), brush);
            DeleteObject(brush);
        }
    }
    fn round(&self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        unsafe {
            let brush = CreateSolidBrush(rgb(color));
            let old = SelectObject(self.dc, brush);
            let pen = SelectObject(self.dc, GetStockObject(NULL_PEN));
            let r = self.rect(x, y, w, h);
            let corner = self.px(14.min(h));
            RoundRect(
                self.dc,
                r.left,
                r.top,
                r.right + 1,
                r.bottom + 1,
                corner,
                corner,
            );
            SelectObject(self.dc, pen);
            SelectObject(self.dc, old);
            DeleteObject(brush);
        }
    }
    // y is the text baseline area's center. Negative width aligns the text to the right.
    fn text(&self, x: i32, y: i32, width: i32, s: &str, size: i32, color: u32) {
        if s.is_empty() {
            return;
        }
        let mut r = self.rect(x + width.min(0), y - 14, width.abs(), 28);
        let chars: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let font = CreateFontW(
                -self.px(size),
                0,
                0,
                0,
                if size >= 13 { 600 } else { 400 },
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                0,
                w!("Segoe UI"),
            );
            let old = SelectObject(self.dc, font);
            SetTextColor(self.dc, rgb(color));
            DrawTextW(
                self.dc,
                chars.as_ptr(),
                chars.len() as i32,
                &mut r,
                DT_SINGLELINE
                    | DT_VCENTER
                    | DT_NOPREFIX
                    | DT_END_ELLIPSIS
                    | if width < 0 { DT_RIGHT } else { 0 },
            );
            SelectObject(self.dc, old);
            DeleteObject(font);
        }
    }
    fn meter(&self, x: i32, y: i32, w: i32, p: f64, color: u32) {
        self.fill(x, y, w, 3, LINE);
        if p > 0. {
            self.fill(
                x,
                y,
                ((w as f64 * p / 100.).round() as i32).max(1),
                3,
                color,
            )
        }
    }
    fn rail(&self, b: Box2, c: Config, data: &Snapshot) {
        let lang = c.language;
        let at = now();
        let col = self.bar.column(c);
        let dips = |n: i32| (n * 96 + self.bar.dpi as i32 / 2) / self.bar.dpi as i32;
        let w = dips(b.w) / if col { 1 } else { 4 };
        let h = dips(b.h) / if col { 4 } else { 1 };
        for (i, r) in data.iter().enumerate() {
            let (x, y) = if col {
                (0, i as i32 * h)
            } else {
                (i as i32 * w, 0)
            };
            let color = ACCENTS[i];
            let limit = r.preferred(c.metric);
            let minutes = limit.and_then(|l| l.minutes_left(at));
            let value = limit.map_or_else(|| compact(r.tokens), |v| format!("{:.0}%", v.percent));
            let label = limit.map_or("tok", |v| lang.period(v.label));
            let label = if r.tokens.is_none() && limit.is_none() {
                ""
            } else {
                label
            };
            let name = NAMES[i];
            if i > 0 {
                if col {
                    self.fill(x + 8, y, w - 16, 1, LINE)
                } else {
                    self.fill(x, y + 6, 1, h - 12, LINE)
                }
            }
            if w >= 124 {
                self.round(x + 10, y + 10, 4, 24, color);
                self.text(x + 21, y + 15, w - 69, name, 13, LIGHT);
                if let Some(m) = minutes {
                    let remaining = if w < 130 && m >= 1440 && lang == Language::Korean {
                        format!("{}일 {}시간", m / 1440, m / 60 % 24)
                    } else {
                        lang.countdown(m, false)
                    };
                    self.text(x + 21, y + 29, w - 48, &remaining, 11, DIM);
                    self.text(x + w - 10, y + 29, -18, label, 11, DIM);
                } else {
                    self.text(
                        x + 21,
                        y + 30,
                        w - 33,
                        if label == "tok" {
                            lang.pick("오늘 토큰", "Today's tokens")
                        } else {
                            label
                        },
                        11,
                        DIM,
                    );
                }
                self.text(
                    x + w - 10,
                    y + if minutes.is_some() { 14 } else { 21 },
                    -(w - 70),
                    &value,
                    16,
                    color,
                );
                if let Some(l) = limit {
                    self.meter(x + 21, y + h - 6, w - 31, l.percent, color)
                }
            } else if let (Some(l), Some(m)) = (limit, minutes) {
                if w >= 84 {
                    let top = y + h / 2 - 8;
                    self.text(x + 5, top, w - 44, name, 12, color);
                    self.text(x + w - 5, top, -39, &value, 13, LIGHT);
                    let remaining = format!("{} / {label}", lang.countdown(m, true));
                    self.text(x + 5, top + 15, w - 10, &remaining, 12, DIM);
                } else {
                    // Slim vertical taskbars have room for three lines.
                    self.text(x + 3, y + 10, w - 6, name, 11, color);
                    let size = if w < 55 && value == "100%" { 11 } else { 13 };
                    self.text(x + 3, y + 25, w - 6, &value, size, LIGHT);
                    if w >= 62 {
                        self.text(x + w - 3, y + 10, -18, label, 10, DIM);
                    } else {
                        self.text(x + w - 2, y + 25, -13, label, 9, DIM);
                    }
                    self.text(x + 3, y + 40, w - 6, &lang.countdown(m, true), 11, DIM);
                }
                if h >= 40 {
                    self.meter(x + 5, y + h - 5, w - 10, l.percent, color)
                }
            } else {
                let pad = if w >= 66 { 7 } else { 3 };
                self.text(x + pad, y + h / 2 - 8, w - pad * 2, name, 12, color);
                if w >= 73 {
                    self.text(x + w - pad, y + h / 2 - 8, -23, label, 10, DIM)
                }
                self.text(
                    x + pad,
                    y + h / 2 + 7,
                    w - pad * 2,
                    &value,
                    if w >= 66 { 15 } else { 13 },
                    LIGHT,
                );
                if let Some(l) = limit
                    && h >= 40
                {
                    self.meter(x + pad, y + h - 5, w - pad * 2, l.percent, color)
                }
            }
        }
    }
    fn panel(&self, c: Config, data: &Snapshot, busy: bool, updated: i64) {
        let lang = c.language;
        let at = now();
        for (i, h) in [14, 23, 18, 10].into_iter().enumerate() {
            self.round(19 + 6 * i as i32, 40 - h, 4, h, ACCENTS[i]);
        }
        self.text(52, 28, 114, "AI Usage Bar", 17, LIGHT);
        self.text(
            166,
            30,
            40,
            concat!("v", env!("CARGO_PKG_VERSION")),
            11,
            DIM,
        );
        self.text(
            300,
            29,
            -142,
            &if busy {
                lang.pick("조회 중…", "Refreshing…").into()
            } else {
                let time = date(updated, "%H:%M:%S");
                match lang {
                    Language::Korean => format!("{time} 갱신"),
                    Language::English => format!("Updated {time}"),
                }
            },
            12,
            DIM,
        );
        self.round(312, 13, 32, 31, LINE);
        self.text(319, 28, 23, "↻", 21, LIGHT);
        self.text(361, 28, 24, "×", 22, DIM);
        self.text(
            18,
            64,
            150,
            lang.pick("서비스  /  한도 사용률", "Service  /  Limit used"),
            12,
            DIM,
        );
        self.text(
            378,
            64,
            -130,
            lang.pick("오늘 토큰", "Today's tokens"),
            12,
            DIM,
        );
        for (i, r) in data.iter().enumerate() {
            let y = 80 + i as i32 * 85;
            let a = ACCENTS[i];
            self.round(12, y, 374, 78, CARD);
            self.round(24, y + 10, 5, 15, a);
            self.text(
                37,
                y + 17,
                124,
                if i == 3 { "AGY · Gemini" } else { NAMES[i] },
                16,
                LIGHT,
            );
            self.text(373, y + 17, -146, &grouped(r.tokens), 16, LIGHT);
            if r.active().next().is_some() {
                let fmt = if date(r.sampled, "%F") == date(now(), "%F") {
                    "%H:%M"
                } else {
                    "%m/%d %H:%M"
                };
                self.text(
                    154,
                    y + 17,
                    110,
                    &{
                        let time = date(r.sampled, fmt);
                        match lang {
                            Language::Korean => format!("{time} 기준"),
                            Language::English => format!("As of {time}"),
                        }
                    },
                    11,
                    DIM,
                );
                for (j, v) in r.active().take(2).enumerate() {
                    let x = 24 + j as i32 * 180;
                    self.text(
                        x,
                        y + 38,
                        78,
                        &format!("{}  {:.0}%", lang.period(v.label), v.percent),
                        13,
                        a,
                    );
                    if let (Some(t), Some(m)) = (v.reset, v.minutes_left(at)) {
                        self.text(x + 166, y + 38, -94, &lang.countdown(m, false), 12, LIGHT);
                        self.text(
                            x,
                            y + 54,
                            166,
                            &{
                                let time = date(t, "%m/%d %H:%M");
                                match lang {
                                    Language::Korean => format!("{time} 초기화"),
                                    Language::English => format!("Resets {time}"),
                                }
                            },
                            11,
                            DIM,
                        );
                    } else {
                        self.text(
                            x,
                            y + 54,
                            166,
                            lang.pick("초기화 시각 미제공", "Reset time unavailable"),
                            11,
                            DIM,
                        );
                    }
                    self.meter(x, y + 65, 166, v.percent, a);
                }
            } else {
                self.text(24, y + 52, 194, lang.status(r.status), 12, DIM);
                if r.last > 0 {
                    self.text(
                        373,
                        y + 52,
                        -153,
                        &format!(
                            "{}  {}",
                            lang.pick("최근", "Last"),
                            date(r.last, "%m/%d %H:%M")
                        ),
                        12,
                        DIM,
                    )
                }
            }
        }
        self.text(18, 445, 102, lang.pick("작업표시줄", "Taskbar"), 13, DIM);
        for (j, label) in lang
            .pick(
                ["5시간 우선", "주간 우선", "오늘 토큰"],
                ["5-hour", "Weekly", "Tokens"],
            )
            .iter()
            .enumerate()
        {
            let x = 112 + j as i32 * 91;
            let active = j == c.metric as usize;
            self.round(x, 429, 86, 32, if active { ACCENTS[0] } else { CARD });
            self.text(
                x + lang.pick(13, 23),
                445,
                70,
                label,
                12,
                if active { BG } else { LIGHT },
            );
        }
    }
}
fn compact(n: Option<u64>) -> String {
    let Some(n) = n else { return "—".into() };
    for (unit, s) in [(1_000_000_000, "B"), (1_000_000, "M"), (1000, "K")] {
        if n >= unit {
            let v = n as f64 / unit as f64;
            return if v < 100. {
                format!("{v:.1}{s}")
            } else {
                format!("{v:.0}{s}")
            };
        }
    }
    n.to_string()
}
fn grouped(n: Option<u64>) -> String {
    let Some(n) = n else { return "—".into() };
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i != 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',')
        }
        out.push(c)
    }
    out
}
pub fn paint(h: HWND, panel: bool, bar: Bar, c: Config, data: &Snapshot, busy: bool, updated: i64) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dest = BeginPaint(h, &mut ps);
        let b = rect(h);
        let dc = CreateCompatibleDC(dest);
        let bmp = CreateCompatibleBitmap(dest, b.w, b.h);
        let old = SelectObject(dc, bmp);
        SetBkMode(dc, TRANSPARENT as i32);
        let canvas = Canvas { dc, bar };
        canvas.fill(0, 0, b.w + 1, b.h + 1, BG);
        if panel {
            canvas.panel(c, data, busy, updated)
        } else {
            canvas.rail(b, c, data)
        }
        BitBlt(dest, 0, 0, b.w, b.h, dc, 0, 0, SRCCOPY);
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        EndPaint(h, &ps);
    }
}
