# Kontrak API — Frontend ↔ Backend

Status: **draft awal, wajib disetujui berdua sebelum ngoding.**
Setiap perubahan pada file ini harus disetujui `@kamu` dan `@temanmu` lewat PR.

Semua pemanggilan dari frontend lewat `src/lib/api.ts` — tidak ada `invoke()` di tempat lain.
Error dari backend dikirim sebagai `string` yang siap ditampilkan ke pengguna.

## Tipe data

```ts
export type Wallpaper = {
  id: string;
  name: string;
  path: string;
};

export type Settings = {
  autostart: boolean;
  muted: boolean;
  pauseOnFullscreen: boolean;
};

export type PlaybackState = {
  activeId: string | null;
  paused: boolean;
};
```

## Command Tauri

| Command | Input | Output | Catatan |
|---|---|---|---|
| `list_wallpapers` | — | `Wallpaper[]` | Urutan stabil; `[]` jika library kosong |
| `import_wallpaper` | `path: string` | `Wallpaper` | Validasi file ada & ekstensi video; error string jika tidak valid |
| `remove_wallpaper` | `id: string` | `void` | Jika `id` sedang aktif, hentikan pemutaran dulu |
| `apply_wallpaper` | `id: string` | `void` | Menempelkan window `wallpaper` ke desktop dan memutar video |
| `set_paused` | `paused: boolean` | `void` | Hanya berlaku jika ada wallpaper aktif |
| `stop_wallpaper` | — | `void` | Lepas video, kosongkan `activeId` |
| `get_settings` | — | `Settings` | Mengembalikan default jika config belum ada |
| `save_settings` | `settings: Settings` | `void` | Tulis config ke disk |

Signature Rust yang disepakati (di `src-tauri/src/commands.rs`):

```rust
#[tauri::command]
pub fn list_wallpapers() -> Result<Vec<Wallpaper>, String>;

#[tauri::command]
pub fn import_wallpaper(path: String) -> Result<Wallpaper, String>;

#[tauri::command]
pub fn remove_wallpaper(id: String) -> Result<(), String>;

#[tauri::command]
pub fn apply_wallpaper(id: String) -> Result<(), String>;

#[tauri::command]
pub fn set_paused(paused: bool) -> Result<(), String>;

#[tauri::command]
pub fn stop_wallpaper() -> Result<(), String>;

#[tauri::command]
pub fn get_settings() -> Result<Settings, String>;

#[tauri::command]
pub fn save_settings(settings: Settings) -> Result<(), String>;
```

## Event backend → frontend

Nama event: `playback-changed`

Payload:

```ts
type PlaybackChanged = {
  activeId: string | null;
  paused: boolean;
};
```

Dikirim setiap kali state berubah: `apply_wallpaper`, `set_paused`, `stop_wallpaper`,
`remove_wallpaper` pada item aktif, dan auto-pause (fullscreen / layar terkunci / baterai).

## Bentuk error

Selalu `Err(String)` berbahasa Indonesia, langsung bisa ditampilkan. Contoh:

- `"File tidak ditemukan: C:\\path\\video.mp4"`
- `"Format tidak didukung. Gunakan MP4, WebM, atau MKV."`
- `"Wallpaper dengan id tersebut tidak ada."`

## Dummy frontend

Sebelum backend selesai, frontend memakai implementasi palsu di balik `src/lib/api.ts`
dengan signature yang sama persis seperti tabel di atas.
