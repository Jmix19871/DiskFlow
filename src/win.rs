#![allow(non_snake_case, clippy::too_many_arguments)]
use std::{
    ffi::{OsStr, c_void},
    os::windows::ffi::OsStrExt,
};
pub type H = isize;
pub type S = *const u16;
#[derive(Default, Clone, Copy)]
#[repr(C)]
pub struct R {
    pub x: i32,
    pub y: i32,
    pub r: i32,
    pub b: i32,
}
#[derive(Default)]
#[repr(C)]
pub struct Msg {
    pub h: H,
    pub m: u32,
    pub w: usize,
    pub l: H,
    pub time: u32,
    pub x: i32,
    pub y: i32,
    pub p: u32,
}
#[repr(C)]
pub struct Wc {
    pub style: u32,
    pub proc: extern "system" fn(H, u32, usize, H) -> H,
    pub a: i32,
    pub b: i32,
    pub instance: H,
    pub icon: H,
    pub cursor: H,
    pub bg: H,
    pub menu: S,
    pub name: S,
}
#[repr(C)]
pub struct Paint {
    pub dc: H,
    pub erase: i32,
    pub rect: R,
    pub restore: i32,
    pub update: i32,
    pub data: [u8; 32],
}
#[repr(C)]
#[derive(Default)]
pub struct Date {
    pub year: u16,
    pub month: u16,
    pub dow: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub ms: u16,
}
#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn GetModuleHandleW(s: S) -> H;
    pub fn GetLogicalDrives() -> u32;
    pub fn GetDriveTypeW(s: S) -> u32;
    pub fn GetDiskFreeSpaceExW(s: S, avail: *mut u64, total: *mut u64, free: *mut u64) -> i32;
    pub fn FileTimeToLocalFileTime(t: *const u64, p: *mut u64) -> i32;
    pub fn FileTimeToSystemTime(t: *const u64, p: *mut Date) -> i32;
    pub fn LoadLibraryW(s: S) -> H;
    pub fn GetProcAddress(m: H, n: *const u8) -> H;
}
#[link(name = "user32")]
unsafe extern "system" {
    pub fn SetProcessDPIAware() -> i32;
    pub fn RegisterClassW(w: *const Wc) -> u16;
    pub fn CreateWindowExW(
        ex: u32,
        class: S,
        title: S,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: H,
        menu: H,
        instance: H,
        param: *const c_void,
    ) -> H;
    pub fn ShowWindow(h: H, n: i32) -> i32;
    pub fn MoveWindow(h: H, x: i32, y: i32, w: i32, b: i32, paint: i32) -> i32;
    pub fn LoadCursorW(h: H, n: usize) -> H;
    pub fn GetClientRect(h: H, r: *mut R) -> i32;
    pub fn GetSystemMetrics(n: i32) -> i32;
    pub fn SetFocus(h: H) -> H;
    pub fn GetFocus() -> H;
    pub fn GetKeyState(n: i32) -> i16;
    pub fn DefWindowProcW(h: H, m: u32, w: usize, l: H) -> H;
    pub fn GetMessageW(msg: *mut Msg, h: H, a: u32, b: u32) -> i32;
    pub fn TranslateMessage(msg: *const Msg) -> i32;
    pub fn DispatchMessageW(msg: *const Msg) -> H;
    pub fn PostQuitMessage(n: i32);
    pub fn SetTimer(h: H, id: usize, ms: u32, cb: H) -> usize;
    pub fn KillTimer(h: H, id: usize) -> i32;
    pub fn SetWindowTextW(h: H, s: S) -> i32;
    pub fn GetWindowTextW(h: H, s: *mut u16, len: i32) -> i32;
    pub fn SendMessageW(h: H, m: u32, w: usize, l: H) -> H;
    pub fn InvalidateRect(h: H, r: *const R, erase: i32) -> i32;
    pub fn BeginPaint(h: H, p: *mut Paint) -> H;
    pub fn EndPaint(h: H, p: *const Paint) -> i32;
    pub fn FillRect(dc: H, r: *const R, b: H) -> i32;
    pub fn DrawTextW(dc: H, text: S, count: i32, r: *mut R, format: u32) -> i32;
    pub fn GetDC(h: H) -> H;
    pub fn ReleaseDC(h: H, d: H) -> i32;
    pub fn CreatePopupMenu() -> H;
    pub fn AppendMenuW(m: H, flags: u32, id: usize, s: S) -> i32;
    pub fn TrackPopupMenu(m: H, f: u32, x: i32, y: i32, z: i32, h: H, r: *const R) -> i32;
    pub fn DestroyMenu(m: H) -> i32;
    pub fn ClientToScreen(h: H, p: *mut [i32; 2]) -> i32;
    pub fn SetCapture(h: H) -> H;
    pub fn ReleaseCapture() -> i32;
    fn LoadIconW(inst: H, name: usize) -> H;
}
#[link(name = "gdi32")]
unsafe extern "system" {
    pub fn CreateSolidBrush(col: u32) -> H;
    pub fn GetStockObject(n: i32) -> H;
    pub fn GetDeviceCaps(d: H, n: i32) -> i32;
    pub fn CreateFontW(
        height: i32,
        w: i32,
        e: i32,
        o: i32,
        weight: i32,
        it: u32,
        u: u32,
        s: u32,
        c: u32,
        op: u32,
        cp: u32,
        q: u32,
        f: u32,
        name: S,
    ) -> H;
    pub fn SelectObject(dc: H, o: H) -> H;
    pub fn DeleteObject(o: H) -> i32;
    pub fn SetBkMode(dc: H, m: i32) -> i32;
    pub fn SetBkColor(dc: H, col: u32) -> u32;
    pub fn SetTextColor(dc: H, col: u32) -> u32;
    pub fn RoundRect(dc: H, x: i32, y: i32, r: i32, b: i32, rx: i32, ry: i32) -> i32;
    pub fn CreateCompatibleDC(dc: H) -> H;
    pub fn CreateCompatibleBitmap(dc: H, w: i32, b: i32) -> H;
    pub fn BitBlt(dc: H, x: i32, y: i32, w: i32, b: i32, src: H, xx: i32, yy: i32, rop: u32)
    -> i32;
    pub fn DeleteDC(d: H) -> i32;
    pub fn SaveDC(d: H) -> i32;
    pub fn RestoreDC(d: H, n: i32) -> i32;
    pub fn IntersectClipRect(d: H, x: i32, y: i32, r: i32, b: i32) -> i32;
}
#[link(name = "shell32")]
unsafe extern "system" {
    pub fn DragAcceptFiles(h: H, on: i32);
    pub fn DragQueryFileW(drop: H, id: u32, s: *mut u16, n: u32) -> u32;
    pub fn DragFinish(drop: H);
    pub fn SHGetKnownFolderPath(
        guid: *const [u8; 16],
        flags: u32,
        user: H,
        s: *mut *mut u16,
    ) -> i32;
}
#[link(name = "ole32")]
unsafe extern "system" {
    pub fn CoTaskMemFree(p: *mut u16);
}
pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
pub fn color(c: u32) -> u32 {
    (c & 0xff00) | ((c & 255) << 16) | (c >> 16)
}
pub fn get_text(h: H) -> String {
    unsafe {
        let mut s = vec![0; 32768];
        let n = GetWindowTextW(h, s.as_mut_ptr(), 32768);
        String::from_utf16_lossy(&s[..n as usize])
    }
}
pub fn date(t: u64) -> String {
    unsafe {
        let mut local = 0;
        let mut d = Date::default();
        if t == 0
            || FileTimeToLocalFileTime(&t, &mut local) == 0
            || FileTimeToSystemTime(&local, &mut d) == 0
        {
            return "—".into();
        }
        format!(
            "{:02}.{:02}.{}  {:02}:{:02}",
            d.day, d.month, d.year, d.hour, d.minute
        )
    }
}
pub fn font(k: f64, n: i32, w: i32, name: &str) -> H {
    unsafe {
        CreateFontW(
            -(k * n as f64).round() as i32,
            0,
            0,
            0,
            w,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide(name).as_ptr(),
        )
    }
}
pub fn icon(inst: H) -> H {
    unsafe { LoadIconW(inst, 1) }
}
pub struct Canvas {
    pub d: H,
    pub k: f64,
    pub fonts: [H; 8],
}
impl Canvas {
    pub fn p(&self, x: i32) -> i32 {
        (x as f64 * self.k).round() as i32
    }
    pub fn rect(&self, x: i32, y: i32, w: i32, h: i32, c: u32, r: i32) {
        unsafe {
            if w < 1 || h < 1 {
                return;
            }
            let brush = CreateSolidBrush(color(c));
            if r == 0 {
                FillRect(
                    self.d,
                    &R {
                        x: self.p(x),
                        y: self.p(y),
                        r: self.p(x + w),
                        b: self.p(y + h),
                    },
                    brush,
                );
            } else {
                let old = SelectObject(self.d, brush);
                SelectObject(self.d, GetStockObject(8));
                RoundRect(
                    self.d,
                    self.p(x),
                    self.p(y),
                    self.p(x + w),
                    self.p(y + h),
                    self.p(r * 2),
                    self.p(r * 2),
                );
                SelectObject(self.d, old);
            }
            DeleteObject(brush);
        }
    }
    pub fn text(&self, x: i32, y: i32, w: i32, h: i32, s: &str, f: usize, c: u32, a: u32) {
        unsafe {
            if w < 1 {
                return;
            }
            SelectObject(self.d, self.fonts[f]);
            SetTextColor(self.d, color(c));
            let mut r = R {
                x: self.p(x),
                y: self.p(y),
                r: self.p(x + w),
                b: self.p(y + h),
            };
            DrawTextW(self.d, wide(s).as_ptr(), -1, &mut r, 0x8824 | a);
        }
    }
    pub fn clip(&self, x: i32, y: i32, w: i32, h: i32) {
        unsafe {
            SaveDC(self.d);
            IntersectClipRect(self.d, self.p(x), self.p(y), self.p(x + w), self.p(y + h));
        }
    }
    pub fn unclip(&self) {
        unsafe {
            RestoreDC(self.d, -1);
        }
    }
}

#[repr(C)]
struct Browse {
    owner: H,
    root: H,
    name: *mut u16,
    title: S,
    flags: u32,
    callback: H,
    param: H,
    image: i32,
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn SHBrowseForFolderW(b: *const Browse) -> *mut u16;
    fn SHGetPathFromIDListW(id: *mut u16, s: *mut u16) -> i32;
}
#[link(name = "ole32")]
unsafe extern "system" {
    pub fn OleInitialize(p: H) -> i32;
}
pub fn choose(h: H) -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    unsafe {
        let mut s = [0; 32768];
        let title = wide("Выберите папку для подсчёта размера");
        let b = Browse {
            owner: h,
            root: 0,
            name: s.as_mut_ptr(),
            title: title.as_ptr(),
            flags: 0x51,
            callback: 0,
            param: 0,
            image: 0,
        };
        let id = SHBrowseForFolderW(&b);
        if id.is_null() {
            return None;
        }
        let ok = SHGetPathFromIDListW(id, s.as_mut_ptr());
        CoTaskMemFree(id);
        if ok == 0 {
            return None;
        }
        Some(std::ffi::OsString::from_wide(s.split(|&x| x == 0).next()?).into())
    }
}
pub fn known(id: u128) -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut guid = id.to_be_bytes();
    guid[..4].reverse();
    guid[4..6].reverse();
    guid[6..8].reverse();
    let mut p = std::ptr::null_mut();
    unsafe {
        if SHGetKnownFolderPath(&guid, 0, 0, &mut p) != 0 {
            return None;
        }
        let mut len = 0;
        while *p.add(len) != 0 {
            len += 1;
        }
        let path = std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, len));
        CoTaskMemFree(p);
        Some(path.into())
    }
}
