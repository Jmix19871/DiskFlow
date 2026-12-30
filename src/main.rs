#![windows_subsystem = "windows"]
#![allow(clippy::too_many_arguments)]
mod delete;
mod scan;
mod ui;
mod win;
use scan::{Entry, Event, Size};
use std::{
    cell::RefCell,
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    process::Command,
    ptr::null,
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};
use ui::*;
use win::*;

struct Place {
    label: String,
    icon: &'static str,
    path: PathBuf,
    space: Option<(u64, u64)>,
}
fn places() -> Vec<Place> {
    let mut p = Vec::new();
    for (id, label, icon) in [
        (
            0x5e6c858f0e2247609afeea3317b67173,
            "Мой профиль",
            "\u{e77b}",
        ),
        (
            0xb4bfcc3adb2c424cb0297fe99a87c641,
            "Рабочий стол",
            "\u{e7f4}",
        ),
        (0x374de290123f4565916439c4925e467b, "Загрузки", "\u{e896}"),
        (0xfdd39ad0238f46afadb46c85480369c7, "Документы", "\u{e8a5}"),
        (
            0x33e281304e1e4676835a98395c3bc3bb,
            "Изображения",
            "\u{eb9f}",
        ),
        (0x18989b1d99b5455b841cab7c74e4ddfc, "Видео", "\u{e714}"),
        (0x4bd8d5716d1948d3be97422220080e43, "Музыка", "\u{e8d6}"),
    ] {
        if let Some(path) = known(id) {
            p.push(Place {
                label: label.into(),
                icon,
                path,
                space: None,
            })
        }
    }
    unsafe {
        let mask = GetLogicalDrives();
        for i in 0..26 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let drive = (65 + i) as u8 as char;
            let path = PathBuf::from(format!("{drive}:\\"));
            let s = wide(&path);
            if !matches!(GetDriveTypeW(s.as_ptr()), 2 | 3) {
                continue;
            }
            let (mut a, mut t, mut f) = (0, 0, 0);
            GetDiskFreeSpaceExW(s.as_ptr(), &mut a, &mut t, &mut f);
            p.push(Place {
                label: format!("Диск {drive}:"),
                icon: "\u{eda2}",
                path,
                space: Some((a, t)),
            });
        }
    }
    p
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum Hit {
    None,
    Back,
    Forward,
    Up,
    Reload,
    Pick,
    Place(usize),
    Scale,
    Reveal,
    Delete,
    Sort(u8),
    Row(usize),
    Scroll,
    Clear,
    Stop,
}
struct App {
    h: H,
    addr: H,
    search: H,
    k: f64,
    fonts: [H; 8],
    w: i32,
    b: i32,
    root: PathBuf,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    places: Vec<Place>,
    rx: Option<Receiver<Event>>,
    entries: Vec<Entry>,
    order: Vec<usize>,
    total: Size,
    missed: u64,
    selected: Option<usize>,
    hover: Hit,
    offset: usize,
    side_scroll: usize,
    drag: Option<i32>,
    query: String,
    sort: u8,
    desc: bool,
    scale: usize,
    error: String,
    stopped: bool,
    notice: String,
    dirty: bool,
    last: Instant,
}
impl App {
    fn redraw(&self) {
        unsafe {
            InvalidateRect(self.h, null(), 0);
        }
    }
    fn px(&self, x: i32) -> i32 {
        (x as f64 * self.k).round() as i32
    }
    fn logical(&self, x: i32) -> i32 {
        (x as f64 / self.k).round() as i32
    }
    fn layout(&mut self) {
        let mut r = R::default();
        unsafe {
            GetClientRect(self.h, &mut r);
        }
        self.w = self.logical(r.r);
        self.b = self.logical(r.b);
        unsafe {
            let x = SIDE + 172;
            MoveWindow(
                self.addr,
                self.px(x),
                self.px(23),
                self.px((self.w - 250 - x).max(20)),
                self.px(21),
                1,
            );
            MoveWindow(
                self.search,
                self.px(self.w - 191),
                self.px(23),
                self.px(138),
                self.px(21),
                1,
            );
        }
        self.clamp();
        self.redraw();
    }
    fn navigate(&mut self, path: PathBuf, remember: bool) {
        if remember && self.root != path && !self.root.as_os_str().is_empty() {
            self.back.push(self.root.clone());
            self.forward.clear();
        }
        self.root = path;
        self.selected = None;
        self.offset = 0;
        self.hover = Hit::None;
        self.error.clear();
        self.notice.clear();
        self.entries.clear();
        self.order.clear();
        self.total = Size::default();
        self.missed = 0;
        self.stopped = false;
        self.query.clear();
        self.dirty = false;
        self.rx = Some(scan::start(self.root.clone()));
        unsafe {
            SetWindowTextW(self.addr, wide(&self.root).as_ptr());
            SetWindowTextW(self.search, wide("").as_ptr());
            SetFocus(self.h);
            SetTimer(self.h, 1, 55, 0);
        }
        self.redraw();
    }
    fn poll(&mut self) {
        let start = Instant::now();
        while let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(Event::Add(mut v)) => {
                    self.entries.append(&mut v);
                    self.dirty = true;
                }
                Ok(Event::Update(i, s, done)) => {
                    self.entries[i].size = s;
                    self.entries[i].done = done;
                    self.dirty = true;
                }
                Ok(Event::Done(n)) => {
                    self.rx = None;
                    self.missed = n;
                    self.dirty = true;
                }
                Ok(Event::Fail(msg)) => {
                    self.rx = None;
                    self.error = msg;
                    self.dirty = true;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(_) => {
                    self.rx = None;
                    self.stopped = true;
                    self.dirty = true;
                }
            }
            if start.elapsed() > Duration::from_millis(16) {
                break;
            }
        }
        if self.rx.is_none() {
            unsafe {
                KillTimer(self.h, 1);
            }
        }
        if self.dirty && (self.rx.is_none() || self.last.elapsed() > Duration::from_millis(260)) {
            self.rebuild();
        }
    }
    fn rebuild(&mut self) {
        self.dirty = false;
        self.last = Instant::now();
        self.total = Size::default();
        self.order.clear();
        for (i, e) in self.entries.iter().enumerate() {
            self.total.add(e.size);
            if self.query.is_empty() || e.name.to_lowercase().contains(&self.query) {
                self.order.push(i);
            }
        }
        let entries = &self.entries;
        let desc = self.desc;
        let col = self.sort;
        self.order.sort_unstable_by(|&i, &j| {
            let (a, b) = (&entries[i], &entries[j]);
            let ord = match col {
                0 => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                1 => a.size.bytes.cmp(&b.size.bytes),
                2 => a.size.files.cmp(&b.size.files),
                _ => a.time.cmp(&b.time),
            };
            (if desc { ord.reverse() } else { ord }).then_with(|| a.name.cmp(&b.name))
        });
        self.clamp();
        self.redraw();
    }
    fn clamp(&mut self) {
        self.offset = self
            .offset
            .min(self.order.len().saturating_sub(self.visible()));
        self.side_scroll = self.side_scroll.min(self.max_side());
    }
    fn reveal(&self) {
        let path = self
            .selected
            .map(|i| &self.entries[i].path)
            .unwrap_or(&self.root);
        let mut exe =
            PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()));
        exe.push("explorer.exe");
        let mut arg = OsString::new();
        if self.selected.is_some() {
            arg.push("/select,");
        }
        arg.push(path);
        let _ = Command::new(exe).arg(arg).spawn();
    }
    fn delete_selected(&mut self, mode: delete::Mode) {
        let Some(i) = self.selected else { return };
        let Some(entry) = self.entries.get(i) else {
            return;
        };
        if !matches!(entry.tag, 'D' | 'F') || !self.order.contains(&i) {
            return;
        }
        let result = delete::request(self.h, &self.root, entry, mode);
        let msg = match result {
            Ok(false) => {
                self.redraw();
                return;
            }
            Ok(true) if mode == delete::Mode::Permanent => "Удалено безвозвратно",
            Ok(true) => "Удалено. Для освобождения места проверьте Корзину",
            Err(e) => {
                delete::notify(self.h, &e);
                "Список обновлён"
            }
        };
        let search = get_text(self.search);
        self.places = places();
        self.navigate(self.root.clone(), false);
        self.query = search.to_lowercase();
        unsafe {
            SetWindowTextW(self.search, wide(search).as_ptr());
        }
        self.notice = msg.to_string();
    }
    fn row_menu(&mut self, x: i32, y: i32) {
        let Hit::Row(i) = self.hit(x, y) else { return };
        if self.selected != Some(i) {
            return;
        }
        self.notice.clear();
        let enabled = matches!(self.entries[i].tag, 'D' | 'F');
        let choice = unsafe {
            SetFocus(self.h);
            let m = CreatePopupMenu();
            AppendMenuW(m, 0, 1, wide("Показать в Проводнике").as_ptr());
            AppendMenuW(m, 0x800, 0, null());
            let flags = if enabled { 0 } else { 1 };
            AppendMenuW(m, flags, 2, wide("В Корзину…\tDel").as_ptr());
            AppendMenuW(
                m,
                flags,
                3,
                wide("Удалить безвозвратно…\tShift+Del").as_ptr(),
            );
            let mut p = [self.px(x), self.px(y)];
            ClientToScreen(self.h, &mut p);
            let n = TrackPopupMenu(m, 0x102, p[0], p[1], 0, self.h, null());
            DestroyMenu(m);
            n
        };
        match choice {
            1 => self.reveal(),
            2 => self.delete_selected(delete::Mode::Recycle),
            3 => self.delete_selected(delete::Mode::Permanent),
            _ => (),
        }
        self.redraw();
    }
    fn open(&mut self, i: usize) {
        if self.entries[i].tag == 'D' {
            self.navigate(self.entries[i].path.clone(), true);
        } else {
            self.selected = Some(i);
            self.reveal();
        }
    }
    fn act(&mut self, hit: Hit, double: bool, y: i32) {
        unsafe {
            SetFocus(self.h);
        }
        match hit {
            Hit::Back => {
                if let Some(p) = self.back.pop() {
                    self.forward.push(self.root.clone());
                    self.navigate(p, false);
                }
            }
            Hit::Forward => {
                if let Some(p) = self.forward.pop() {
                    self.back.push(self.root.clone());
                    self.navigate(p, false);
                }
            }
            Hit::Up => {
                if let Some(p) = self.root.parent() {
                    self.navigate(p.to_owned(), true);
                }
            }
            Hit::Reload => {
                self.places = places();
                self.navigate(self.root.clone(), false);
            }
            Hit::Pick => {
                if let Some(p) = choose(self.h) {
                    self.navigate(p, true);
                }
            }
            Hit::Place(i) => self.navigate(self.places[i].path.clone(), true),
            Hit::Row(i) => {
                self.notice.clear();
                if double && self.selected == Some(i) {
                    self.open(i);
                } else {
                    self.selected = Some(i);
                }
            }
            Hit::Reveal => self.reveal(),
            Hit::Delete => self.delete_selected(delete::Mode::Recycle),
            Hit::Clear => {
                self.query.clear();
                unsafe {
                    SetWindowTextW(self.search, wide("").as_ptr());
                }
                self.offset = 0;
                self.rebuild();
            }
            Hit::Stop => {
                self.rx = None;
                self.stopped = true;
                self.rebuild();
            }
            Hit::Scale => unsafe {
                let m = CreatePopupMenu();
                for (i, &n) in LIMITS.iter().enumerate() {
                    let s = if n == 0 {
                        "По самой большой папке".into()
                    } else {
                        format!("Полная строка — {}", bytes(n))
                    };
                    AppendMenuW(
                        m,
                        if i == self.scale { 8 } else { 0 },
                        i + 1,
                        wide(s).as_ptr(),
                    );
                }
                let mut pos = [self.px(18), self.px(self.b - 76)];
                ClientToScreen(self.h, &mut pos);
                let n = TrackPopupMenu(m, 0x122, pos[0], pos[1], 0, self.h, null());
                DestroyMenu(m);
                if n > 0 {
                    self.scale = n as usize - 1;
                }
            },
            Hit::Sort(c) => {
                self.desc = if self.sort == c { !self.desc } else { c != 0 };
                self.sort = c;
                self.offset = 0;
                self.rebuild();
            }
            Hit::Scroll => {
                let (top, len) = self.thumb();
                self.drag = Some(if y >= top && y <= top + len {
                    y - top
                } else {
                    len / 2
                });
                unsafe {
                    SetCapture(self.h);
                }
                self.scroll_drag(y);
            }
            Hit::None => {
                self.selected = None;
            }
        }
        self.redraw();
    }
    fn scroll_drag(&mut self, y: i32) {
        if let Some(d) = self.drag {
            let track = (self.visible() as i32 * ROW - self.thumb().1).max(1);
            self.offset = (y - TOP - d).clamp(0, track) as usize
                * self.order.len().saturating_sub(self.visible())
                / track as usize;
            self.redraw();
        }
    }
    fn key(&mut self, key: usize) -> bool {
        let focus = unsafe { GetFocus() };
        let ctrl = unsafe { GetKeyState(17) < 0 };
        if ctrl && matches!(key, 76 | 70) {
            let h = if key == 76 { self.addr } else { self.search };
            unsafe {
                SetFocus(h);
                SendMessageW(h, 0xb1, 0, -1);
            }
        } else if key == 116 {
            self.act(Hit::Reload, false, 0);
        } else if key == 27 {
            if !self.query.is_empty() {
                self.act(Hit::Clear, false, 0);
            }
            unsafe {
                SetWindowTextW(self.addr, wide(&self.root).as_ptr());
                SetFocus(self.h);
            }
        } else if focus == self.addr || focus == self.search {
            if key == 13 {
                if focus == self.addr {
                    let text = get_text(self.addr);
                    let mut s = text.trim().trim_matches('"').to_owned();
                    if s.len() == 2 && s.ends_with(':') {
                        s.push('\\');
                    }
                    if !s.is_empty() {
                        self.navigate(self.root.join(s), true);
                    }
                } else {
                    unsafe {
                        SetFocus(self.h);
                    }
                    self.selected = self.order.first().copied();
                    self.redraw();
                }
            } else if ctrl && key == 65 {
                unsafe {
                    SendMessageW(focus, 0xb1, 0, -1);
                }
            } else {
                return false;
            }
        } else {
            match key {
                46 if focus == self.h && !ctrl => {
                    let permanent = unsafe { GetKeyState(16) < 0 };
                    self.delete_selected(if permanent {
                        delete::Mode::Permanent
                    } else {
                        delete::Mode::Recycle
                    });
                }
                8 => self.act(Hit::Up, false, 0),
                13 => {
                    if let Some(i) = self.selected {
                        self.open(i);
                    }
                }
                37 => self.act(Hit::Back, false, 0),
                39 => self.act(Hit::Forward, false, 0),
                33..=36 | 38 | 40 if !self.order.is_empty() => {
                    let cur = self.order.iter().position(|v| Some(*v) == self.selected);
                    let i = cur.unwrap_or(0);
                    let n = match key {
                        36 => 0,
                        35 => self.order.len() - 1,
                        38 => i.saturating_sub(1),
                        40 => cur.map_or(0, |i| i + 1),
                        33 => i.saturating_sub(self.visible()),
                        _ => i + self.visible(),
                    }
                    .min(self.order.len() - 1);
                    self.selected = Some(self.order[n]);
                    self.offset = self.offset.clamp((n + 1).saturating_sub(self.visible()), n);
                    self.redraw();
                }
                _ => return false,
            }
        }
        true
    }
}

thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
extern "system" fn proc(h: H, m: u32, w: usize, l: H) -> H {
    unsafe {
        match m {
            2 => {
                PostQuitMessage(0);
                return 0;
            }
            20 => return 1,
            0x133 => {
                SetBkColor(w as H, color(EDIT));
                SetTextColor(w as H, color(TEXT));
                static BRUSH: std::sync::OnceLock<H> = std::sync::OnceLock::new();
                return *BRUSH.get_or_init(|| CreateSolidBrush(color(EDIT)));
            }
            0x24 if l != 0 => {
                let p = l as *mut i32;
                let d = GetDC(h);
                let dpi = GetDeviceCaps(d, 88);
                ReleaseDC(h, d);
                *p.add(6) = 895 * dpi / 96;
                *p.add(7) = 545 * dpi / 96;
                return 0;
            }
            _ => (),
        }
        let handled = APP.with(|cell| {
            let Ok(mut guard) = cell.try_borrow_mut() else {
                return false;
            };
            let Some(a) = guard.as_mut() else {
                return false;
            };
            let x = a.logical(l as i16 as i32);
            let y = a.logical((l >> 16) as i16 as i32);
            match m {
                5 => {
                    if w != 1 {
                        a.layout();
                    }
                }
                15 => {
                    let mut ps: Paint = std::mem::zeroed();
                    let dc = BeginPaint(h, &mut ps);
                    let d = CreateCompatibleDC(dc);
                    let mut r = R::default();
                    GetClientRect(h, &mut r);
                    let bm = CreateCompatibleBitmap(dc, r.r, r.b);
                    let old = SelectObject(d, bm);
                    SetBkMode(d, 1);
                    a.paint(&Canvas {
                        d,
                        k: a.k,
                        fonts: a.fonts,
                    });
                    BitBlt(dc, 0, 0, r.r, r.b, d, 0, 0, 0xcc0020);
                    SelectObject(d, old);
                    DeleteObject(bm);
                    DeleteDC(d);
                    EndPaint(h, &ps);
                }
                0x111 if l == a.search && w >> 16 == 0x300 => {
                    a.query = get_text(l).to_lowercase();
                    a.offset = 0;
                    a.selected = None;
                    a.rebuild();
                }
                0x113 if w == 1 => a.poll(),
                0x200 => {
                    if a.drag.is_some() {
                        a.scroll_drag(y);
                    } else {
                        let hit = a.hit(x, y);
                        if hit != a.hover {
                            a.hover = hit;
                            a.redraw();
                        }
                    }
                }
                0x201 | 0x203 => {
                    let hit = a.hit(x, y);
                    a.act(hit, m == 0x203, y);
                }
                0x204 => {
                    if let Hit::Row(i) = a.hit(x, y) {
                        a.selected = Some(i);
                        a.notice.clear();
                        SetFocus(a.h);
                        a.redraw();
                    }
                }
                0x205 => a.row_menu(x, y),
                0x202 | 0x215 => {
                    if a.drag.take().is_some() {
                        ReleaseCapture();
                    }
                }
                0x20a => {
                    let delta = (w >> 16) as i16;
                    let mut p = [0, 0];
                    ClientToScreen(h, &mut p);
                    if x < a.logical(p[0]) + SIDE {
                        a.side_scroll =
                            a.side_scroll
                                .saturating_add_signed(if delta > 0 { -48 } else { 48 });
                    } else {
                        a.offset = a
                            .offset
                            .saturating_add_signed(if delta > 0 { -3 } else { 3 });
                    }
                    a.clamp();
                    a.hover = Hit::None;
                    a.redraw();
                }
                0x20b => a.act(
                    if w >> 16 == 1 {
                        Hit::Back
                    } else {
                        Hit::Forward
                    },
                    false,
                    0,
                ),
                0x233 => {
                    let mut path = vec![0; 32768];
                    let n = DragQueryFileW(w as H, 0, path.as_mut_ptr(), 32768);
                    DragFinish(w as H);
                    if n > 0 {
                        let mut p = PathBuf::from(OsString::from_wide(&path[..n as usize]));
                        if p.is_file() {
                            p.pop();
                        }
                        a.navigate(p, true);
                    }
                }
                _ => return false,
            }
            true
        });
        if handled {
            0
        } else {
            DefWindowProcW(h, m, w, l)
        }
    }
}
fn main() {
    unsafe {
        SetProcessDPIAware();
        OleInitialize(0);
        let inst = GetModuleHandleW(null());
        let class = wide("DiskFlow.Rust.View");
        let wc = Wc {
            style: 11,
            proc,
            a: 0,
            b: 0,
            instance: inst,
            icon: icon(inst),
            cursor: LoadCursorW(0, 32512),
            bg: 0,
            menu: null(),
            name: class.as_ptr(),
        };
        RegisterClassW(&wc);
        let dc = GetDC(0);
        let k = GetDeviceCaps(dc, 88) as f64 / 96.;
        ReleaseDC(0, dc);
        let (sw, sh) = (GetSystemMetrics(0), GetSystemMetrics(1));
        let (w, b) = (
            ((1140. * k) as i32).min(sw - 36),
            ((750. * k) as i32).min(sh - 90),
        );
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            wide(concat!(
                "DiskFlow ",
                env!("CARGO_PKG_VERSION"),
                "  •  Размеры папок"
            ))
            .as_ptr(),
            0x02cf0000,
            (sw - w) / 2,
            (sh - b) / 2 - 16,
            w,
            b,
            0,
            0,
            inst,
            null(),
        );
        if h == 0 {
            return;
        }
        let dwm = LoadLibraryW(wide("dwmapi.dll").as_ptr());
        if dwm != 0 {
            let p = GetProcAddress(dwm, c"DwmSetWindowAttribute".as_ptr().cast());
            if p != 0 {
                let set: unsafe extern "system" fn(H, u32, *const u32, u32) -> i32 =
                    std::mem::transmute(p);
                set(h, 20, &1, 4);
                set(h, 35, &color(BG), 4);
            }
        }
        let fonts = [
            font(k, 14, 400, "Segoe UI"),
            font(k, 14, 600, "Segoe UI"),
            font(k, 12, 400, "Segoe UI"),
            font(k, 12, 600, "Segoe UI"),
            font(k, 24, 600, "Segoe UI"),
            font(k, 18, 600, "Segoe UI"),
            font(k, 16, 400, "Segoe Fluent Icons"),
            font(k, 18, 400, "Segoe Fluent Icons"),
        ];
        let edit = |id: H| {
            let child = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                wide("").as_ptr(),
                0x50800080 & !0x800000,
                0,
                0,
                10,
                10,
                h,
                id,
                inst,
                null(),
            );
            SendMessageW(child, 0x30, fonts[0] as usize, 0);
            child
        };
        let addr = edit(1);
        let search = edit(2);
        SendMessageW(search, 0x1501, 0, wide("Поиск").as_ptr() as H);
        DragAcceptFiles(h, 1);
        let ps = places();
        let root = std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .or_else(|| {
                ps.iter()
                    .find(|p| p.label == "Загрузки")
                    .map(|p| p.path.clone())
            })
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let mut a = App {
            h,
            addr,
            search,
            k,
            fonts,
            w: 0,
            b: 0,
            places: ps,
            root: PathBuf::new(),
            back: vec![],
            forward: vec![],
            entries: vec![],
            order: vec![],
            rx: None,
            total: Size::default(),
            missed: 0,
            selected: None,
            hover: Hit::None,
            offset: 0,
            side_scroll: 0,
            drag: None,
            query: String::new(),
            sort: 1,
            desc: true,
            scale: 4,
            error: String::new(),
            stopped: false,
            notice: String::new(),
            dirty: false,
            last: Instant::now(),
        };
        a.layout();
        a.navigate(root, false);
        APP.with(|cell| *cell.borrow_mut() = Some(a));
        ShowWindow(h, 5);
        let mut msg = Msg::default();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            if msg.m == 0x100 && APP.with(|c| c.borrow_mut().as_mut().unwrap().key(msg.w)) {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
