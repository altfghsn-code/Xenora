//! Protokol internal `xen://` (di Windows: http://xen.localhost/) untuk UI dan file wallpaper.
use std::borrow::Cow;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use wry::http::{Request, Response, header};

use crate::library::{Item, Kind};

const CHUNK: u64 = 4 * 1024 * 1024;
type Reply = Response<Cow<'static, [u8]>>;

fn text(status: u16, mime: &str, body: &'static str) -> Reply {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        .body(Cow::Borrowed(body.as_bytes()))
        .unwrap()
}

pub fn handle(request: &Request<Vec<u8>>, items: &[Item]) -> Reply {
    let path = decode(request.uri().path());
    let path = path.trim_start_matches('/');
    const HTML: &str = "text/html; charset=utf-8";
    match path {
        "ui.html" => return text(200, HTML, include_str!("../assets/ui.html")),
        "player.html" => return text(200, HTML, include_str!("../assets/player.html")),
        "scenes.js" => return text(200, "text/javascript; charset=utf-8", include_str!("../assets/scenes.js")),
        _ => {}
    }
    let mut parts = path.splitn(3, '/');
    let (route, id, rest) = (parts.next(), parts.next(), parts.next());
    let Some(item) = id.and_then(|id| items.iter().find(|i| i.id == id)) else {
        return text(404, "text/plain", "not found");
    };
    let relative = match (route, rest) {
        (Some("thumb"), _) => item.thumb.clone(),
        (Some("wp"), Some(rest)) if item.kind == Kind::Web => Some(rest.to_string()),
        // Video/gambar: hanya file yang dipilih, bukan seluruh foldernya.
        (Some("wp"), Some(rest)) if rest == item.file => Some(item.file.clone()),
        _ => None,
    };
    match relative.and_then(|r| safe_join(&item.root, &r)) {
        Some(file) => serve(&file, request).unwrap_or_else(|_| text(404, "text/plain", "not found")),
        None => text(403, "text/plain", "forbidden"),
    }
}

/// Menolak `..`, path absolut, dan drive letter.
fn safe_join(root: &Path, relative: &str) -> Option<PathBuf> {
    let rel = Path::new(relative);
    rel.components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
        .then(|| root.join(rel))
}

fn serve(file: &Path, request: &Request<Vec<u8>>) -> std::io::Result<Reply> {
    let mut f = std::fs::File::open(file)?;
    let len = f.metadata()?.len();
    let range = request.headers().get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| parse_range(v, len));
    let mut builder = Response::builder()
        .header(header::CONTENT_TYPE, mime(file))
        .header(header::ACCEPT_RANGES, "bytes");
    let mut body = Vec::new();
    if let Some((start, end)) = range {
        f.seek(SeekFrom::Start(start))?;
        f.take(end - start + 1).read_to_end(&mut body)?;
        builder = builder.status(206)
            .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{len}"));
    } else {
        f.read_to_end(&mut body)?;
    }
    builder = builder.header(header::CONTENT_LENGTH, body.len());
    Ok(builder.body(Cow::Owned(body)).unwrap())
}

fn parse_range(value: &str, len: u64) -> Option<(u64, u64)> {
    let (a, b) = value.strip_prefix("bytes=")?.split(',').next()?.split_once('-')?;
    let last = len.checked_sub(1)?;
    let (start, end) = if a.is_empty() {
        (len.saturating_sub(b.parse().ok()?), last)
    } else {
        (a.parse().ok()?, b.parse().unwrap_or(last).min(last))
    };
    (start <= end).then(|| (start, end.min(start.saturating_add(CHUNK - 1))))
}

fn mime(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html",
        "js" | "mjs" => "text/javascript",
        "css" => "text/css",
        "json" => "application/json",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "ogv" => "video/ogg",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        _ => "application/octet-stream",
    }
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Encode path untuk URL, mempertahankan `/`.
pub fn encode(s: &str) -> String {
    s.replace('\\', "/").bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'/' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
