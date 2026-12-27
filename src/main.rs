#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(not(windows))]
compile_error!("Xenora hanya untuk Windows 10/11.");

mod desktop;
mod library;
mod server;
mod win;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use desktop::Area;
use library::{Config, Item, Kind};
use serde_json::{Value, json};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Theme, Window, WindowBuilder};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder};

const ORIGIN: &str = "http://xen.localhost/";
const WORKSHOP: &str = "https://steamcommunity.com/app/431960/workshop/";

/// Skrip yang disuntikkan ke setiap wallpaper: volume, jeda, dan kompatibilitas WE.
const WALLPAPER_JS: &str = r#"
window.wallpaperRegisterAudioListener = () => {};
window.__xen = { volume: 0, paused: false };
window.__xenApply = (volume, paused) => {
  window.__xen = { volume, paused };
  for (const m of document.querySelectorAll('video,audio')) {
    m.volume = volume; m.muted = volume === 0;
    if (paused && !m.paused) { m.pause(); m.dataset.xen = '1'; }
    else if (!paused && m.paused && (m.dataset.xen || m.autoplay)) { m.play().catch(() => {}); delete m.dataset.xen; }
  }
};
addEventListener('load', () => {
  if (!location.pathname.startsWith('/wp/')) return;
  fetch('/wp/' + location.pathname.split('/')[2] + '/project.json')
    .then(r => r.ok ? r.json() : null)
    .then(p => p?.general?.properties && window.wallpaperPropertyListener?.applyUserProperties?.(p.general.properties))
    .catch(() => {});
});
"#;

enum UserEvent {
    Ipc(String),
    Tray(TrayIconEvent),
    Menu(MenuEvent),
    Add(Vec<Item>),
    ShowUi,
    Tick,
}

struct Wallpaper {
    // Urutan field penting: webview harus di-drop sebelum window.
    view: WebView,
    window: Window,
    area: Area,
    primary: bool,
    hidden: bool,
}

struct App {
    config: Config,
    shared: Arc<Mutex<Vec<Item>>>,
    web_context: WebContext,
    wallpapers: Vec<Wallpaper>,
    ui: WebView,
    ui_window: Window,
    notice: String,
    layout: Vec<Area>,
    ticks: u32,
    proxy: EventLoopProxy<UserEvent>,
}

/// Builder webview dengan protokol internal dan navigasi yang dikunci.
fn webview<'a>(context: &'a mut WebContext, items: Arc<Mutex<Vec<Item>>>) -> WebViewBuilder<'a> {
    WebViewBuilder::new_with_web_context(context)
        .with_custom_protocol("xen".into(), move |_, request| {
            let items = items.lock().map(|i| i.clone()).unwrap_or_default();
            server::handle(&request, &items)
        })
        .with_navigation_handler(|url| url.starts_with(ORIGIN) || url == "about:blank")
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
}

fn monitors(target: &EventLoopWindowTarget<UserEvent>) -> Vec<(Area, bool)> {
    let primary = target.primary_monitor().map(|m| m.position());
    target.available_monitors()
        .map(|m| {
            let (p, s) = (m.position(), m.size());
            let area = Area { x: p.x, y: p.y, w: s.width as i32, h: s.height as i32 };
            (area, primary == Some(p))
        })
        .collect()
}

impl App {
    fn current(&self) -> Item {
        let mut all = self.config.all_items();
        let index = all.iter().position(|i| i.id == self.config.current).unwrap_or(0);
        all.swap_remove(index)
    }

    fn url_for(item: &Item) -> String {
        match item.kind {
            Kind::Scene => format!("{ORIGIN}player.html?kind=scene&src={}", item.file),
            Kind::Web => format!("{ORIGIN}wp/{}/{}", item.id, server::encode(&item.file)),
            Kind::Video | Kind::Image => format!(
                "{ORIGIN}player.html?kind={}&src=/wp/{}/{}",
                if item.kind == Kind::Video { "video" } else { "image" },
                item.id,
                // Di-encode dua kali karena berada di dalam query string.
                server::encode(&server::encode(&item.file)),
            ),
        }
    }

    fn sync_library(&self) {
        if let Ok(mut shared) = self.shared.lock() {
            *shared = self.config.all_items();
        }
    }

    fn build_wallpapers(&mut self, target: &EventLoopWindowTarget<UserEvent>) {
        self.wallpapers.clear();
        let url = Self::url_for(&self.current());
        let found = monitors(target);
        self.layout = found.iter().map(|m| m.0).collect();
        for (area, primary) in found {
            let Ok(window) = WindowBuilder::new()
                .with_title("Xenora Wallpaper")
                .with_decorations(false)
                .with_undecorated_shadow(false)
                .with_skip_taskbar(true)
                .with_focused(false)
                .with_visible(false)
                .build(target)
            else { continue };
            if !desktop::attach(window.hwnd(), area) {
                continue;
            }
            let view = webview(&mut self.web_context, self.shared.clone())
                .with_initialization_script(WALLPAPER_JS)
                .with_focused(false)
                .with_url(&url)
                .build(&window);
            if let Ok(view) = view {
                self.wallpapers.push(Wallpaper { view, window, area, primary, hidden: false });
            }
        }
        self.apply_playback();
    }

    fn load_current(&mut self) {
        let url = Self::url_for(&self.current());
        for w in &self.wallpapers {
            let _ = w.view.load_url(&url);
        }
    }

    /// Kirim volume & status jeda ke tiap monitor. Aman dipanggil berulang.
    fn apply_playback(&mut self) {
        let covered = if self.config.pause_fullscreen { desktop::covered_area() } else { None };
        let web = self.current().kind == Kind::Web;
        for w in &mut self.wallpapers {
            let under_app = covered == Some(w.area);
            let paused = self.config.paused || under_app;
            // Suara hanya dari monitor utama supaya tidak dobel.
            let volume = if w.primary { self.config.volume } else { 0.0 };
            let _ = w.view.evaluate_script(&format!("window.__xenApply?.({volume},{paused})"));
            // Animasi web tidak bisa dijeda lewat JS, jadi sembunyikan saat tertutup.
            let hide = web && under_app;
            if hide != w.hidden {
                let _ = w.view.set_visible(!hide);
                w.hidden = hide;
            }
        }
    }

    fn push_state(&self) {
        let items: Vec<Value> = self.config.all_items().iter()
            .map(|i| {
                let meta = (i.kind != Kind::Scene).then(|| std::fs::metadata(i.root.join(&i.file)).ok()).flatten();
                json!({
                "favorite": self.config.favorites.contains(&i.id),
                "size": meta.as_ref().map(|m| m.len()),
                "modified": meta.and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs()),
                "id": i.id, "name": i.name, "kind": i.kind,
                "scene": (i.kind == Kind::Scene).then_some(&i.file),
                "media": format!("/wp/{}/{}", i.id, server::encode(&i.file)),
                "thumb": i.thumb.as_ref().map(|_| format!("/thumb/{}", i.id)),
            })
            })
            .collect();
        let state = json!({
            "items": items,
            "current": self.current().id,
            "volume": self.config.volume,
            "paused": self.config.paused,
            "pauseFullscreen": self.config.pause_fullscreen,
            "autostart": win::autostart_enabled(),
            "material": self.config.material,
            "theme": self.config.theme,
            "opacity": self.config.opacity,
            "notice": self.notice,
        });
        let _ = self.ui.evaluate_script(&format!("window.setState?.({state})"));
    }

    fn apply_material(&self) {
        let w = &self.ui_window;
        let _ = window_vibrancy::clear_mica(w);
        let _ = window_vibrancy::clear_acrylic(w);
        let ok = match self.config.material.as_str() {
            // Tanpa efek DWM: tembus pandang murni lewat alpha CSS.
            "transparent" | "solid" => true,
            "mica" => window_vibrancy::apply_mica(w, Some(true)).is_ok(),
            _ => window_vibrancy::apply_acrylic(w, Some((12, 16, 24, 150))).is_ok(),
        };
        // Windows lama tanpa efek: UI memakai latar pekat.
        let _ = self.ui.evaluate_script(&format!("document.body.classList.toggle('solid', {})",
            !ok || self.config.material == "solid"));
    }

    fn show_ui(&mut self) {
        self.notice.clear();
        self.push_state();
        let _ = self.ui.set_visible(true);
        self.ui_window.set_visible(true);
        self.ui_window.set_minimized(false);
        self.ui_window.set_focus();
    }

    /// Menyembunyikan webview juga, supaya animasi pratinjau berhenti.
    fn hide_ui(&self) {
        self.ui_window.set_visible(false);
        let _ = self.ui.set_visible(false);
    }

    fn select(&mut self, id: &str) {
        if self.config.all_items().iter().any(|i| i.id == id) {
            self.config.current = id.to_string();
            self.config.paused = false;
            self.load_current();
        }
    }

    fn random(&mut self) {
        let all = self.config.all_items();
        let others: Vec<&Item> = all.iter().filter(|i| i.id != self.config.current).collect();
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos() / 100);
        if let Some(item) = others.get(seed as usize % others.len().max(1)) {
            let id = item.id.clone();
            self.select(&id);
        }
    }

    /// Dialog file berjalan di thread lain agar event loop tidak macet.
    fn pick(&self, what: &str) {
        let proxy = self.proxy.clone();
        let what = what.to_string();
        std::thread::spawn(move || {
            let mut found = Vec::new();
            match what.as_str() {
                "files" => {
                    let picked = rfd::FileDialog::new()
                        .set_title("Tambah wallpaper")
                        .add_filter("Video, gambar, web", &[
                            "mp4", "webm", "m4v", "mov", "ogv", "jpg", "jpeg", "png", "gif",
                            "webp", "bmp", "avif", "html", "htm",
                        ])
                        .pick_files();
                    let Some(files) = picked else { return };
                    found.extend(files.iter().filter_map(|f| library::from_file(f)));
                }
                "folder" => {
                    let Some(dir) = rfd::FileDialog::new().set_title("Tambah folder").pick_folder() else { return };
                    library::scan(&dir, 0, &mut found);
                }
                _ => {
                    let steam = win::reg_read(r"Software\Valve\Steam", "SteamPath")
                        .unwrap_or_else(|| r"C:\Program Files (x86)\Steam".into());
                    for dir in library::wallpaper_engine_dirs(steam.as_ref()) {
                        library::scan(&dir, 0, &mut found);
                    }
                }
            }
            let _ = proxy.send_event(UserEvent::Add(found));
        });
    }

    fn handle_ipc(&mut self, body: &str) {
        let Ok(msg) = serde_json::from_str::<Value>(body) else { return };
        let value = &msg["value"];
        match msg["cmd"].as_str().unwrap_or("") {
            "ready" => self.apply_material(),
            "select" => self.select(value.as_str().unwrap_or("")),
            "random" => self.random(),
            "volume" => self.config.volume = value.as_f64().unwrap_or(0.0).clamp(0.0, 1.0),
            "save" => self.config.save(),
            "paused" => self.config.paused = value.as_bool().unwrap_or(false),
            "pauseFullscreen" => self.config.pause_fullscreen = value.as_bool().unwrap_or(true),
            "autostart" => win::set_autostart(value.as_bool().unwrap_or(false)),
            "material" => {
                self.config.material = value.as_str().unwrap_or("acrylic").into();
                self.apply_material();
            }
            "theme" => self.config.theme = value.as_str().unwrap_or("midnight").into(),
            "opacity" => self.config.opacity = value.as_f64().unwrap_or(0.84).clamp(0.4, 1.0),
            "favorite" => {
                let id = value.as_str().unwrap_or("").to_string();
                match self.config.favorites.iter().position(|f| *f == id) {
                    Some(index) => { self.config.favorites.remove(index); }
                    None => self.config.favorites.push(id),
                }
            }
            "rename" => {
                let name = value["name"].as_str().unwrap_or("").trim().to_string();
                if let Some(item) = self.config.items.iter_mut().find(|i| value["id"] == i.id.as_str()) {
                    if !name.is_empty() {
                        item.name = name;
                    }
                }
                self.sync_library();
            }
            "remove" => {
                let id = value.as_str().unwrap_or("");
                self.config.items.retain(|i| i.id != id);
                self.config.favorites.retain(|f| f != id);
                self.sync_library();
                if self.config.current == id {
                    self.select("scene-ocean");
                }
            }
            "add" => return self.pick(value.as_str().unwrap_or("files")),
            "workshop" => return win::open_url(WORKSHOP),
            "drag" => return { let _ = self.ui_window.drag_window(); },
            "minimize" => return self.ui_window.set_minimized(true),
            "hide" => return self.hide_ui(),
            _ => return,
        }
        self.apply_playback();
        // Saat slider digeser, simpan belakangan (lewat "save").
        if msg["cmd"] != "volume" && msg["cmd"] != "opacity" {
            self.config.save();
            self.push_state();
        }
    }
}

fn tray_image() -> Icon {
    let size = 32u32;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size as i32 {
        for x in 0..size as i32 {
            let (dx, dy) = (x - 15, y - 15);
            let inside = dx * dx + dy * dy <= 15 * 15;
            let cross = inside && ((dx - dy).abs() <= 2 || (dx + dy).abs() <= 2) && dx.abs() <= 8;
            let color = if cross { [255, 255, 255] } else { [60 + x as u8 * 3, 120, 240 - y as u8 * 2] };
            rgba.extend_from_slice(&color);
            rgba.push(if inside { 255 } else { 0 });
        }
    }
    Icon::from_rgba(rgba, size, size).expect("ikon tray")
}

fn build_tray() -> Result<TrayIcon, Box<dyn std::error::Error>> {
    let menu = Menu::new();
    menu.append_items(&[
        &MenuItem::with_id("open", "Buka Xenora", true, None),
        &MenuItem::with_id("random", "Wallpaper acak", true, None),
        &MenuItem::with_id("pause", "Jeda / lanjutkan", true, None),
        &PredefinedMenuItem::separator(),
        &MenuItem::with_id("quit", "Keluar", true, None),
    ])?;
    Ok(TrayIconBuilder::new()
        .with_icon(tray_image())
        .with_tooltip("Xenora Live Wallpaper")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()?)
}

fn build_ui(
    target: &EventLoopWindowTarget<UserEvent>,
    context: &mut WebContext,
    items: Arc<Mutex<Vec<Item>>>,
    proxy: EventLoopProxy<UserEvent>,
) -> Result<(Window, WebView), Box<dyn std::error::Error>> {
    let window = WindowBuilder::new()
        .with_title("Xenora")
        .with_decorations(false)
        .with_transparent(true)
        .with_undecorated_shadow(true)
        .with_theme(Some(Theme::Dark))
        .with_inner_size(LogicalSize::new(1140.0, 700.0))
        .with_min_inner_size(LogicalSize::new(900.0, 560.0))
        .with_visible(false)
        .build(target)?;
    if let Some(m) = target.primary_monitor() {
        let (pos, screen) = (m.position(), m.size());
        let size = window.outer_size();
        let x = pos.x + (screen.width as i32 - size.width as i32) / 2;
        let y = pos.y + (screen.height as i32 - size.height as i32) / 2;
        window.set_outer_position(PhysicalPosition::new(x.max(pos.x), y.max(pos.y)));
    }
    let view = webview(context, items)
        .with_transparent(true)
        .with_url(format!("{ORIGIN}ui.html"))
        .with_ipc_handler(move |request| {
            // Hanya halaman UI yang boleh mengendalikan aplikasi.
            if request.uri().to_string().starts_with(&format!("{ORIGIN}ui.html")) {
                let _ = proxy.send_event(UserEvent::Ipc(request.into_body()));
            }
        })
        .build(&window)?;
    view.set_visible(false)?;
    Ok((window, view))
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let p = proxy.clone();
    if !win::single_instance(move || { let _ = p.send_event(UserEvent::ShowUi); }) {
        return Ok(());
    }

    let p = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |e| { let _ = p.send_event(UserEvent::Tray(e)); }));
    let p = proxy.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |e| { let _ = p.send_event(UserEvent::Menu(e)); })));
    let p = proxy.clone();
    std::thread::spawn(move || {
        while p.send_event(UserEvent::Tick).is_ok() {
            std::thread::sleep(Duration::from_secs(1));
        }
    });

    let config = Config::load();
    let shared = Arc::new(Mutex::new(config.all_items()));
    let mut web_context = WebContext::new(Some(library::data_dir("LOCALAPPDATA").join("webview")));
    let (ui_window, ui) = build_ui(&event_loop, &mut web_context, shared.clone(), proxy.clone())?;

    let mut app = App {
        config, shared, web_context, wallpapers: Vec::new(), ui, ui_window,
        notice: String::new(), layout: Vec::new(), ticks: 0, proxy,
    };
    let start_hidden = std::env::args().any(|a| a == "--tray");
    let mut tray: Option<TrayIcon> = None;

    event_loop.run(move |event, target, control_flow| {
        if *control_flow != ControlFlow::Exit {
            *control_flow = ControlFlow::Wait;
        }
        match event {
            Event::NewEvents(StartCause::Init) => {
                tray = build_tray().ok();
                app.build_wallpapers(target);
                if !start_hidden || tray.is_none() {
                    app.show_ui();
                }
            }
            Event::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. }
                if window_id == app.ui_window.id() => app.hide_ui(),
            Event::UserEvent(event) => match event {
                UserEvent::Ipc(body) => app.handle_ipc(&body),
                UserEvent::ShowUi => app.show_ui(),
                UserEvent::Tray(TrayIconEvent::Click {
                    button: MouseButton::Left, button_state: MouseButtonState::Up, ..
                }) => app.show_ui(),
                UserEvent::Tray(_) => {}
                UserEvent::Menu(e) => match e.id.0.as_str() {
                    "open" => app.show_ui(),
                    "random" => {
                        app.random();
                        app.config.save();
                        app.push_state();
                    }
                    "pause" => {
                        app.config.paused = !app.config.paused;
                        app.apply_playback();
                        app.config.save();
                        app.push_state();
                    }
                    "quit" => {
                        app.config.save();
                        app.wallpapers.clear();
                        win::restore_desktop();
                        tray.take();
                        *control_flow = ControlFlow::Exit;
                    }
                    _ => {}
                },
                UserEvent::Add(items) => {
                    let found = items.len();
                    let added = app.config.add(items);
                    app.notice = if found == 0 {
                        "Tidak ada video, gambar, atau web yang bisa dipakai.".into()
                    } else {
                        format!("{added} wallpaper ditambahkan ({} sudah ada).", found - added)
                    };
                    app.sync_library();
                    app.config.save();
                    app.push_state();
                }
                UserEvent::Tick => {
                    if *control_flow == ControlFlow::Exit {
                        return;
                    }
                    let layout: Vec<Area> = monitors(target).iter().map(|m| m.0).collect();
                    app.ticks = app.ticks.wrapping_add(1);
                    // Monitor berubah, Explorer restart, atau ada monitor yang gagal (dicoba tiap 5 dtk).
                    let stale = layout != app.layout
                        || app.wallpapers.iter().any(|w| !desktop::alive(w.window.hwnd()))
                        || (app.wallpapers.len() < layout.len() && app.ticks % 5 == 0);
                    if stale {
                        app.build_wallpapers(target);
                    } else {
                        app.apply_playback();
                    }
                }
            },
            _ => {}
        }
    })
}

fn main() {
    if let Err(error) = run() {
        rfd::MessageDialog::new()
            .set_title("Xenora gagal dijalankan")
            .set_description(format!("{error}\n\nPastikan WebView2 Runtime terpasang."))
            .show();
    }
}
