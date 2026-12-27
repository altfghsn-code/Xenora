# Xenora Live Wallpaper

Live wallpaper untuk Windows 10/11, ditulis dengan Rust (tao + wry/WebView2).

## Menjalankan dari source

1. Pasang Rust (https://rustup.rs) beserta "Desktop development with C++" (Visual Studio Build Tools).
2. Di folder proyek ini:

       cargo run --release

Hasilnya ada di `target\release\xenora.exe`.
WebView2 Runtime sudah terpasang di Windows 11 dan sebagian besar Windows 10.

## Fitur

- Wallpaper di belakang ikon desktop, satu per monitor (suara dari monitor utama)
- Tipe: scene bawaan, video, gambar/GIF, web (HTML)
- Impor video & web dari Wallpaper Engine (Steam). Tipe "scene" WE tidak didukung (format tertutup)
- UI dengan sidebar, grid, panel detail, favorit, ganti nama, 7 tema
- Latar jendela Transparan / Acrylic / Mica / Solid, pencarian, volume, jeda, acak, ikon tray
- Jeda otomatis saat aplikasi fullscreen/maximize, autostart Windows

Efek kaca butuh "Transparency effects" aktif (Settings > Personalization > Colors).
Mica/Acrylic penuh butuh Windows 11; di Windows 10 tampilannya bisa berbeda.

## Data

Pengaturan: `%APPDATA%\Xenora\config.json`. Cache WebView: `%LOCALAPPDATA%\Xenora`.
Wallpaper web adalah kode pihak ketiga: hanya tambahkan dari sumber yang Anda percaya,
dan simpan file HTML di foldernya sendiri (seluruh folder itu bisa dibaca wallpaper).

## Struktur

    src/main.rs      aplikasi, UI, tray, perintah
    src/desktop.rs   tempel ke desktop, deteksi fullscreen
    src/library.rs   daftar wallpaper, impor, config
    src/server.rs    protokol file internal (mendukung streaming video)
    src/win.rs       registry, autostart, single instance
    assets/          ui.html, player.html, scenes.js
