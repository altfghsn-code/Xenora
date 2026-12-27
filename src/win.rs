//! Pembungkus kecil Win32: registry, autostart, single instance, buka URL.
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn reg_read(key: &str, value: &str) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    let rc = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(value).as_ptr(), RRF_RT_REG_SZ,
            null_mut(), buf.as_mut_ptr().cast(), &mut len)
    };
    (rc == 0).then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
}

pub fn autostart_enabled() -> bool {
    reg_read(RUN_KEY, "Xenora").is_some()
}

pub fn set_autostart(on: bool) {
    let (key, name) = (wide(RUN_KEY), wide("Xenora"));
    unsafe {
        if on {
            let Ok(exe) = std::env::current_exe() else { return };
            let cmd = wide(&format!("\"{}\" --tray", exe.display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ,
                cmd.as_ptr().cast(), (cmd.len() * 2) as u32);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
        }
    }
}

pub fn open_url(url: &str) {
    unsafe {
        ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(url).as_ptr(), null(), null(), SW_SHOWNORMAL);
    }
}

/// Mengembalikan `false` jika Xenora sudah berjalan (instance lama diminta menampilkan UI).
/// Jika ini instance pertama, `on_show` dipanggil setiap kali ada yang membuka Xenora lagi.
pub fn single_instance(on_show: impl Fn() + Send + 'static) -> bool {
    unsafe {
        let event = CreateEventW(null(), 0, 0, wide("Local\\XenoraShowUi").as_ptr());
        CreateMutexW(null(), 0, wide("Local\\XenoraMutex").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            SetEvent(event);
            return false;
        }
        let handle = event as usize;
        std::thread::spawn(move || {
            while WaitForSingleObject(handle as _, INFINITE) == 0 {
                on_show();
            }
        });
    }
    true
}

/// Memaksa Windows menggambar ulang wallpaper asli setelah Xenora keluar.
pub fn restore_desktop() {
    let mut path = [0u16; 520];
    unsafe {
        if SystemParametersInfoW(SPI_GETDESKWALLPAPER, path.len() as u32, path.as_mut_ptr().cast(), 0) != 0 {
            SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, path.as_mut_ptr().cast(), SPIF_SENDCHANGE);
        }
    }
}
