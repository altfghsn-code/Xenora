//! Menempelkan jendela di belakang ikon desktop, dan mendeteksi aplikasi layar penuh.
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::win::wide;

/// Area monitor dalam koordinat layar (piksel fisik).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

struct Desktop {
    parent: HWND,
    /// Windows 11 24H2+: kita jadi anak Progman, tepat di bawah daftar ikon.
    icons: HWND,
}

unsafe extern "system" fn find_worker(top: HWND, out: LPARAM) -> i32 {
    unsafe {
        if !FindWindowExW(top, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null()).is_null() {
            let worker = FindWindowExW(null_mut(), top, wide("WorkerW").as_ptr(), null());
            if !worker.is_null() {
                *(out as *mut HWND) = worker;
                return 0;
            }
        }
        1
    }
}

fn locate() -> Option<Desktop> {
    unsafe {
        let progman = FindWindowW(wide("Progman").as_ptr(), null());
        if progman.is_null() {
            return None;
        }
        // Pesan tak terdokumentasi: minta Explorer membuat WorkerW di belakang ikon.
        let mut result = 0usize;
        SendMessageTimeoutW(progman, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1000, &mut result);

        let raised = GetWindowLongPtrW(progman, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP != 0;
        if raised {
            let icons = FindWindowExW(progman, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null());
            if !icons.is_null() {
                return Some(Desktop { parent: progman, icons });
            }
        }
        let mut worker: HWND = null_mut();
        EnumWindows(Some(find_worker), &mut worker as *mut HWND as LPARAM);
        if worker.is_null() {
            worker = FindWindowExW(progman, null_mut(), wide("WorkerW").as_ptr(), null());
        }
        (!worker.is_null()).then_some(Desktop { parent: worker, icons: null_mut() })
    }
}

pub fn attach(hwnd: isize, area: Area) -> bool {
    let Some(desk) = locate() else { return false };
    let hwnd = hwnd as HWND;
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_STYLE, (WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS) as isize);
        let mut ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        if !desk.icons.is_null() {
            ex |= WS_EX_LAYERED;
        }
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex as isize);
        if !desk.icons.is_null() {
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
        }
        SetParent(hwnd, desk.parent);

        let mut origin = POINT { x: area.x, y: area.y };
        ScreenToClient(desk.parent, &mut origin);
        let after = if desk.icons.is_null() { HWND_TOP } else { desk.icons };
        SetWindowPos(hwnd, after, origin.x, origin.y, area.w, area.h,
            SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW);

        if !desk.icons.is_null() {
            // Lapisan wallpaper bawaan harus tetap paling bawah.
            let worker = FindWindowExW(desk.parent, null_mut(), wide("WorkerW").as_ptr(), null());
            if !worker.is_null() {
                SetWindowPos(worker, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }
    true
}

/// `false` jika Explorer restart dan jendela kita ikut hancur.
pub fn alive(hwnd: isize) -> bool {
    unsafe { IsWindow(hwnd as HWND) != 0 && !GetParent(hwnd as HWND).is_null() }
}

/// Area monitor yang sedang tertutup aplikasi aktif (maximized / fullscreen).
pub fn covered_area() -> Option<Area> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() || IsWindowVisible(fg) == 0 || IsIconic(fg) != 0 {
            return None;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(fg, class.as_mut_ptr(), class.len() as i32);
        let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
        if ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&class.as_str()) {
            return None;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(fg, DWMWA_CLOAKED as u32, (&mut cloaked as *mut u32).cast(), 4);
        if cloaked != 0 {
            return None;
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
            return None;
        }
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(fg, &mut r);
        let m = info.rcMonitor;
        let full = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
        (full || IsZoomed(fg) != 0).then_some(Area {
            x: m.left, y: m.top, w: m.right - m.left, h: m.bottom - m.top,
        })
    }
}
