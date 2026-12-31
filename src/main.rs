#![windows_subsystem = "windows"]
mod agy;
mod draw;
mod language;
mod layout;
mod startup;
mod usage;

use language::Language;
use layout::*;
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
    sync::mpsc,
    thread,
    time::Duration,
};
use usage::*;
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

const TRAY: u32 = WM_APP + 1;
const DATA: u32 = WM_APP + 2;
const DETAILS: u32 = WM_APP + 3;

#[derive(Clone, Copy)]
struct Drag {
    start: i32,
    origin: i32,
    moved: bool,
}

struct App {
    rail: HWND,
    panel: HWND,
    bar: Cell<Bar>,
    config: Cell<Config>,
    drag: Cell<Option<Drag>>,
    data: RefCell<Snapshot>,
    busy: Cell<bool>,
    updated: Cell<i64>,
    last_tick: Cell<i64>,
    request: mpsc::SyncSender<()>,
    result: mpsc::Receiver<(Snapshot, bool)>,
    taskbar_created: u32,
}
thread_local! {static APP:std::cell::OnceCell<App>=const{std::cell::OnceCell::new()};}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

// The worker owns the file cache. Window callbacks never wait for disk or CLI I/O.
fn worker(hwnd: usize, rx: mpsc::Receiver<()>, tx: mpsc::Sender<(Snapshot, bool)>) {
    let mut logs = Logs::default();
    let mut codex = Reading::default();
    let mut plans: [Reading; 2] = Default::default();
    let mut refresh = true;
    let mut queried = 0;
    let send = |data: Snapshot, busy| {
        if tx.send((data, busy)).is_ok() {
            unsafe {
                PostMessageW(hwnd as HWND, DATA, 0, 0);
            }
        }
    };
    loop {
        let mut data = logs.read();
        let query = refresh || now() - queried >= 300;
        let combine = |data: &mut Snapshot, codex: &Reading, plans: &[Reading; 2]| {
            data[0].adopt_newer(codex);
            for (r, p) in data[2..].iter_mut().zip(plans) {
                r.sampled = p.sampled;
                r.limits.clone_from(&p.limits);
                r.status = if p.sampled == 0 && p.status == Status::Ready {
                    Status::Loading
                } else {
                    p.status
                };
            }
        };
        combine(&mut data, &codex, &plans);
        send(data.clone(), query);
        if query {
            let live = thread::spawn(usage::query_codex);
            let grok = thread::spawn(|| usage::query(2));
            let agy = usage::query(3);
            plans = [grok.join().unwrap_or_default(), agy];
            // After a failed query, keep the last live limits. Newer local records still win.
            if let Ok(live) = live.join()
                && !live.limits.is_empty()
            {
                codex = live;
            }
            queried = now();
            combine(&mut data, &codex, &plans);
            send(data, false);
        }
        refresh = match rx.recv_timeout(Duration::from_secs(60)) {
            Ok(()) => true,
            Err(mpsc::RecvTimeoutError::Timeout) => false,
            Err(_) => break,
        }
    }
}

fn place(h: HWND, b: Box2, show: bool) {
    unsafe {
        if rect(h) != b {
            let radius = GetDpiForWindow(h) as i32 * 16 / 96;
            let region = CreateRoundRectRgn(0, 0, b.w + 1, b.h + 1, radius, radius);
            if SetWindowRgn(h, region, 0) == 0 {
                DeleteObject(region);
            }
        }
        SetWindowPos(
            h,
            HWND_TOPMOST,
            b.x,
            b.y,
            b.w,
            b.h,
            SWP_NOACTIVATE | if show { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW },
        );
    }
}
fn fullscreen(bar: Bar) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let r = rect(fg);
        let s = bar.screen;
        if r.x > s.x || r.y > s.y || r.x + r.w < s.x + s.w || r.y + r.h < s.y + s.h {
            return false;
        }
        let mut class = [0u16; 128];
        let n = GetClassNameW(fg, class.as_mut_ptr(), 128);
        !matches!(
            String::from_utf16_lossy(&class[..n as usize]).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd"
        )
    }
}
impl App {
    fn layout(&self, force: bool) {
        let Some(bar) = Bar::get() else { return };
        let changed = self.bar.replace(bar) != bar;
        let r = bar.widget(self.config.get());
        unsafe {
            let visible = IsWindowVisible(self.panel) != 0;
            let show = !bar.hidden() && (visible || !fullscreen(bar));
            if changed
                || force
                || show != (IsWindowVisible(self.rail) != 0)
                || (show && covered(self.rail, FindWindowW(w!("Shell_TrayWnd"), null())))
            {
                place(self.rail, r, show);
                if visible {
                    place(self.panel, bar.panel(r), true)
                }
                self.redraw();
            }
        }
    }
    fn redraw(&self) {
        unsafe {
            InvalidateRect(self.rail, null(), 0);
            InvalidateRect(self.panel, null(), 0);
        }
    }
    fn save(&self, c: Config) {
        let old = self.config.replace(c);
        if old.language != c.language {
            unsafe {
                SetWindowTextW(self.panel, wide(c.language.title()).as_ptr());
            }
            self.tray(NIM_MODIFY);
        }
        c.save();
        self.layout(true);
    }
    fn details(&self) {
        unsafe {
            if IsWindowVisible(self.panel) != 0 {
                ShowWindow(self.panel, SW_HIDE);
            } else {
                place(self.panel, self.bar.get().panel(rect(self.rail)), true);
                SetForegroundWindow(self.panel);
                SetFocus(self.panel);
                self.redraw();
            }
        }
    }
    fn refresh(&self) {
        if !self.busy.replace(true) {
            let _ = self.request.try_send(());
        }
        self.redraw();
    }
    fn tray(&self, action: u32) {
        unsafe {
            let mut info = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.rail,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: TRAY,
                hIcon: LoadIconW(GetModuleHandleW(null()), 1 as _),
                ..Default::default()
            };
            let tip = wide(self.config.get().language.pick(
                "AI Usage Bar  ·  클릭하여 사용량 보기",
                "AI Usage Bar  ·  Click to view usage",
            ));
            info.szTip[..tip.len()].copy_from_slice(&tip);
            Shell_NotifyIconW(action, &info);
        }
    }
    fn menu(&self) {
        unsafe {
            ShowWindow(self.panel, SW_HIDE);
            let mut c = self.config.get();
            let lang = c.language;
            let startup = startup::enabled();
            let menu = CreatePopupMenu();
            let item = |id: usize, s: &str, checked: bool| {
                AppendMenuW(
                    menu,
                    if id == 0 {
                        MF_SEPARATOR
                    } else if checked {
                        MF_CHECKED
                    } else {
                        MF_STRING
                    },
                    id,
                    wide(s).as_ptr(),
                );
            };
            item(
                1,
                lang.pick("사용량 자세히 보기", "View usage details"),
                false,
            );
            item(2, lang.pick("지금 새로 고침", "Refresh now"), false);
            item(0, "", false);
            for (j, s) in lang
                .pick(
                    ["작업표시줄 방향 따라가기", "가로 배치", "세로 배치"],
                    ["Follow taskbar orientation", "Horizontal", "Vertical"],
                )
                .iter()
                .enumerate()
            {
                item(j + 10, s, c.direction == j as u8);
            }
            item(0, "", false);
            for (j, s) in lang
                .pick(
                    ["5시간 사용률 우선", "주간 사용률 우선", "오늘 토큰 수"],
                    [
                        "Prefer 5-hour usage",
                        "Prefer weekly usage",
                        "Today's tokens",
                    ],
                )
                .iter()
                .enumerate()
            {
                item(j + 20, s, c.metric == j as u8);
            }
            item(0, "", false);
            let languages = CreatePopupMenu();
            AppendMenuW(languages, MF_STRING, 30, w!("한국어"));
            AppendMenuW(languages, MF_STRING, 31, w!("English"));
            CheckMenuRadioItem(languages, 30, 31, lang.pick(30, 31), MF_BYCOMMAND);
            AppendMenuW(menu, MF_POPUP, languages as usize, w!("언어 / Language"));
            item(
                5,
                lang.pick("Windows 로그인 시 자동 실행", "Start at Windows sign-in"),
                matches!(startup, Ok(true)),
            );
            item(3, lang.pick("기본 위치로 이동", "Reset position"), false);
            item(0, "", false);
            item(
                4,
                lang.pick("AI Usage Bar 종료", "Exit AI Usage Bar"),
                false,
            );
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.rail);
            let id = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                self.rail,
                null(),
            );
            DestroyMenu(menu);
            match id {
                1 => self.details(),
                2 => self.refresh(),
                3 => {
                    c.offset = [None; 2];
                    self.save(c)
                }
                4 => {
                    DestroyWindow(self.rail);
                }
                5 => {
                    if let Err(err) = startup.and_then(|active| startup::set(!active)) {
                        let text = lang.pick(
                            "자동 실행 설정을 변경할 수 없습니다.",
                            "Could not change the startup setting.",
                        );
                        MessageBoxW(
                            self.rail,
                            wide(&format!("{text}\n\n{err}")).as_ptr(),
                            w!("AI Usage Bar"),
                            MB_ICONERROR | MB_OK,
                        );
                    }
                }
                10..=12 => {
                    c.direction = id as u8 - 10;
                    self.save(c)
                }
                20..=22 => {
                    c.metric = id as u8 - 20;
                    self.save(c)
                }
                30 | 31 => {
                    c.language = if id == 31 {
                        Language::English
                    } else {
                        Language::Korean
                    };
                    self.save(c)
                }
                _ => {}
            }
        }
    }
    fn axis(&self) -> i32 {
        let mut pt = POINT::default();
        unsafe {
            GetCursorPos(&mut pt);
        }
        if self.bar.get().vertical() {
            pt.y
        } else {
            pt.x
        }
    }
    fn event(&self, h: HWND, m: u32, w: usize, l: isize) -> Option<isize> {
        let panel = h == self.panel;
        unsafe {
            match m {
                WM_PAINT => draw::paint(
                    h,
                    panel,
                    self.bar.get(),
                    self.config.get(),
                    &self.data.borrow(),
                    self.busy.get(),
                    self.updated.get(),
                ),
                WM_MOUSEACTIVATE if !panel => return Some(MA_NOACTIVATE as isize),
                WM_ERASEBKGND => return Some(1),
                WM_TIMER => {
                    self.layout(false);
                    let at = now();
                    let before = self.last_tick.replace(at);
                    if self
                        .data
                        .borrow()
                        .iter()
                        .any(|r| r.clock_changed(before, at))
                    {
                        self.redraw();
                    }
                }
                WM_DISPLAYCHANGE => self.layout(true),
                WM_KILLFOCUS if panel => {
                    ShowWindow(h, SW_HIDE);
                }
                WM_KEYDOWN if w == 27 && panel => {
                    ShowWindow(h, SW_HIDE);
                }
                WM_KEYDOWN if w == VK_F5 as usize => self.refresh(),
                WM_LBUTTONDOWN if !panel => {
                    SetCapture(h);
                    let b = self.bar.get().bounds;
                    let r = rect(h);
                    self.drag.set(Some(Drag {
                        start: self.axis(),
                        origin: if self.bar.get().vertical() {
                            r.y - b.y
                        } else {
                            r.x - b.x
                        },
                        moved: false,
                    }));
                }
                WM_MOUSEMOVE if !panel => {
                    if let Some(mut drag) = self.drag.get() {
                        let dy = self.axis() - drag.start;
                        if dy.abs() >= 4 || drag.moved {
                            drag.moved = true;
                            self.drag.set(Some(drag));
                            let bar = self.bar.get();
                            let mut c = self.config.get();
                            c.offset[bar.vertical() as usize] = Some(
                                ((drag.origin + dy) as f64 / bar.span(rect(h)).max(1) as f64)
                                    .clamp(0., 1.),
                            );
                            self.config.set(c);
                            place(h, bar.widget(c), true);
                        }
                    }
                }
                WM_CAPTURECHANGED => self.drag.set(None),
                WM_LBUTTONUP if !panel => {
                    let drag = self.drag.take();
                    ReleaseCapture();
                    if let Some(d) = drag {
                        if d.moved {
                            self.config.get().save()
                        } else {
                            self.details()
                        }
                    }
                }
                WM_LBUTTONUP => {
                    let dpi = self.bar.get().dpi as i32;
                    let x = (l as i16 as i32) * 96 / dpi;
                    let y = ((l >> 16) as i16 as i32) * 96 / dpi;
                    if (10..48).contains(&y) {
                        if (309..348).contains(&x) {
                            self.refresh()
                        } else if x >= 350 {
                            ShowWindow(h, SW_HIDE);
                        }
                    } else if (429..462).contains(&y) && (112..380).contains(&x) {
                        self.save(Config {
                            metric: ((x - 112) / 91) as u8,
                            ..self.config.get()
                        })
                    }
                }
                WM_RBUTTONUP => self.menu(),
                TRAY => match l as u32 {
                    WM_LBUTTONUP => self.details(),
                    WM_RBUTTONUP => self.menu(),
                    _ => {}
                },
                DATA => {
                    while let Ok((data, busy)) = self.result.try_recv() {
                        self.data.replace(data);
                        self.busy.set(busy);
                        self.updated.set(now());
                    }
                    self.redraw()
                }
                DETAILS => self.details(),
                WM_CLOSE if panel => {
                    ShowWindow(h, SW_HIDE);
                }
                WM_DESTROY if !panel => {
                    self.tray(NIM_DELETE);
                    PostQuitMessage(0);
                }
                _ if m == self.taskbar_created => {
                    self.tray(NIM_ADD);
                    self.layout(true)
                }
                _ => return None,
            }
        }
        Some(0)
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    APP.with(|a| a.get().and_then(|a| a.event(h, m, w, l)))
        .unwrap_or_else(|| unsafe { DefWindowProcW(h, m, w, l) })
}
fn main() {
    let arg = std::env::args_os().nth(1);
    let option = arg.as_deref().and_then(|s| s.to_str());
    if matches!(option, Some("--enable-startup" | "--disable-startup")) {
        let result = startup::set(option == Some("--enable-startup"));
        std::process::exit(if result.is_ok() { 0 } else { 1 });
    }
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let class = w!("AIUsageBar.Native.1");
        let old = FindWindowW(class, w!("AI Usage Bar"));
        if !old.is_null() {
            if option != Some("--startup") {
                PostMessageW(old, DETAILS, 0, 0);
            }
            return;
        }
        // Replace a running copy from before the rename, so two widgets never overlap.
        let legacy = FindWindowW(w!("UsageRail.Native.1"), w!("UsageRail"));
        if !legacy.is_null() {
            PostMessageW(legacy, WM_CLOSE, 0, 0);
        }
        let _ = startup::migrate();
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            hInstance: instance,
            lpszClassName: class,
            lpfnWndProc: Some(proc),
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            hIcon: LoadIconW(instance, 1 as _),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return;
        }
        let window = |name| {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                class,
                name,
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        };
        let rail = window(w!("AI Usage Bar"));
        let config = Config::load();
        let panel = window(wide(config.language.title()).as_ptr());
        if rail.is_null() || panel.is_null() {
            return;
        }
        let (request, rx) = mpsc::sync_channel(1);
        let (tx, result) = mpsc::channel();
        APP.with(|cell| {
            let app = cell.get_or_init(|| App {
                rail,
                panel,
                config: Cell::new(config),
                bar: Cell::new(Bar::default()),
                drag: Cell::new(None),
                data: RefCell::default(),
                busy: Cell::new(true),
                updated: Cell::new(0),
                last_tick: Cell::new(now()),
                request,
                result,
                taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
            });
            app.layout(true);
            app.tray(NIM_ADD);
        });
        let target = rail as usize;
        thread::spawn(move || worker(target, rx, tx));
        SetTimer(rail, 1, 1000, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
