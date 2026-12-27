//! Daftar wallpaper, pengaturan, dan impor (file, folder, Wallpaper Engine).
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Scene,
    Video,
    Web,
    Image,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    #[serde(default)]
    pub root: PathBuf,
    /// Relatif terhadap `root`. Untuk scene: nama scene.
    pub file: String,
    #[serde(default)]
    pub thumb: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    pub current: String,
    pub volume: f64,
    pub pause_fullscreen: bool,
    pub paused: bool,
    pub material: String,
    pub theme: String,
    pub opacity: f64,
    pub favorites: Vec<String>,
    /// 0 = config dari versi UI lama.
    #[serde(default)]
    pub ui_version: u32,
    pub items: Vec<Item>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            current: "scene-ocean".into(),
            volume: 0.6,
            pause_fullscreen: true,
            paused: false,
            material: "transparent".into(),
            theme: "midnight".into(),
            opacity: 0.84,
            favorites: Vec::new(),
            ui_version: 2,
            items: Vec::new(),
        }
    }
}

pub fn data_dir(var: &str) -> PathBuf {
    let base = std::env::var_os(var).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Xenora")
}

fn config_path() -> PathBuf {
    data_dir("APPDATA").join("config.json")
}

impl Config {
    pub fn load() -> Self {
        let path = config_path();
        let Ok(text) = std::fs::read_to_string(&path) else { return Self::default() };
        let mut config: Config = serde_json::from_str(&text).unwrap_or_else(|_| {
            // Jangan timpa config rusak tanpa cadangan.
            let _ = std::fs::copy(&path, path.with_extension("json.bak"));
            Self::default()
        });
        if config.ui_version < 2 {
            // Default lama (acrylic) tampak keputihan di sebagian PC.
            config.material = "transparent".into();
            config.ui_version = 2;
        }
        config
    }

    pub fn save(&self) {
        let path = config_path();
        let _ = std::fs::create_dir_all(data_dir("APPDATA"));
        let tmp = path.with_extension("tmp");
        if let Ok(text) = serde_json::to_string_pretty(self) {
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
    }

    pub fn all_items(&self) -> Vec<Item> {
        let mut all = builtin();
        all.extend(self.items.iter().cloned());
        all
    }

    /// Menambah item baru; yang sudah ada (root + file sama) dilewati.
    pub fn add(&mut self, new: Vec<Item>) -> usize {
        let mut seen: HashSet<(PathBuf, String)> =
            self.items.iter().map(|i| (i.root.clone(), i.file.clone())).collect();
        let before = self.items.len();
        for item in new {
            if seen.insert((item.root.clone(), item.file.clone())) {
                self.items.push(item);
            }
        }
        self.items.len() - before
    }
}

pub fn builtin() -> Vec<Item> {
    [("ocean", "Langit & Laut"), ("aurora", "Aurora Malam"), ("smoke", "Black Smoke"), ("stars", "Hujan Bintang"),
        ("wave", "Network Wave"), ("synth", "Synthwave"), ("matrix", "Matrix Rain"), ("hexes", "Infinite Hexes")]
        .into_iter()
        .map(|(key, name)| Item {
            id: format!("scene-{key}"),
            name: name.into(),
            kind: Kind::Scene,
            root: PathBuf::new(),
            file: key.into(),
            thumb: None,
        })
        .collect()
}

fn id_for(path: &Path) -> String {
    // FNV-1a: ID stabil antar sesi.
    let hash = path.to_string_lossy().bytes()
        .fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("u{hash:016x}")
}

fn kind_of(path: &Path) -> Option<Kind> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "mp4" | "webm" | "m4v" | "mov" | "ogv" => Some(Kind::Video),
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "avif" => Some(Kind::Image),
        "html" | "htm" => Some(Kind::Web),
        _ => None,
    }
}

pub fn from_file(path: &Path) -> Option<Item> {
    Some(Item {
        id: id_for(path),
        name: path.file_stem()?.to_string_lossy().into_owned(),
        kind: kind_of(path)?,
        root: path.parent()?.to_path_buf(),
        file: path.file_name()?.to_string_lossy().into_owned(),
        thumb: None,
    })
}

/// Proyek Wallpaper Engine (project.json). Tipe "scene"/"application" tidak didukung.
fn from_project(dir: &Path) -> Option<Item> {
    let text = std::fs::read_to_string(dir.join("project.json")).ok()?;
    let json: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let kind = match json["type"].as_str()?.to_ascii_lowercase().as_str() {
        "video" => Kind::Video,
        "web" => Kind::Web,
        _ => return None,
    };
    let file = json["file"].as_str()?.replace('\\', "/");
    if !dir.join(&file).is_file() {
        return None;
    }
    Some(Item {
        id: id_for(&dir.join(&file)),
        name: json["title"].as_str().unwrap_or("Tanpa judul").to_string(),
        kind,
        root: dir.to_path_buf(),
        file,
        thumb: json["preview"].as_str().filter(|p| dir.join(p).is_file()).map(String::from),
    })
}

/// Pindai folder sampai kedalaman 3.
pub fn scan(dir: &Path, depth: u32, out: &mut Vec<Item>) {
    if dir.join("project.json").is_file() {
        out.extend(from_project(dir));
        return;
    }
    if dir.join("index.html").is_file() {
        if let Some(mut item) = from_file(&dir.join("index.html")) {
            item.name = dir.file_name().map_or_else(|| "Web".into(), |n| n.to_string_lossy().into_owned());
            out.push(item);
        }
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for path in entries.flatten().map(|e| e.path()) {
        if path.is_dir() {
            if depth < 3 {
                scan(&path, depth + 1, out);
            }
        } else if let Some(item) = from_file(&path) {
            out.push(item);
        }
    }
}

/// Folder workshop Wallpaper Engine (app id 431960) di semua library Steam.
pub fn wallpaper_engine_dirs(steam: &Path) -> Vec<PathBuf> {
    let mut libs = vec![steam.to_path_buf()];
    if let Ok(vdf) = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")) {
        for line in vdf.lines() {
            let parts: Vec<&str> = line.split('"').collect();
            if parts.get(1) == Some(&"path") {
                if let Some(p) = parts.get(3) {
                    libs.push(PathBuf::from(p.replace("\\\\", "\\")));
                }
            }
        }
    }
    let mut dirs: Vec<PathBuf> = libs.iter()
        .map(|l| l.join("steamapps/workshop/content/431960"))
        .filter(|d| d.is_dir())
        .collect();
    dirs.sort();
    dirs.dedup();
    dirs
}
