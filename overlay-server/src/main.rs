//! Port server overlay StreamFinity (127.0.0.1:3777).
//! Jalankan: overlay-server [folder_app] [folder_data]
#![cfg_attr(windows, windows_subsystem = "windows")]
mod gui;
mod actions;
mod keys;
mod trigger;
mod instagram;
mod youtube;
mod tts;
mod tiktok;
mod subtitle;
mod gemini;
mod obs;
mod soundboard;
mod block;
mod roles;
mod songrequest;
/// bingkai alert dan hurufnya, ikut di dalam exe
const ASSETS: [(&str, &[u8]); 23] = [
    ("alert2r.png", include_bytes!("../../jalankan/public/alert2r.png")),
    ("alert3r.png", include_bytes!("../../jalankan/public/alert3r.png")),
    ("alert4r.png", include_bytes!("../../jalankan/public/alert4r.png")),
    ("alert5r.png", include_bytes!("../../jalankan/public/alert5r.png")),
    ("alert6r.png", include_bytes!("../../jalankan/public/alert6r.png")),
    ("alert7r.png", include_bytes!("../../jalankan/public/alert7r.png")),
    ("alert8r.png", include_bytes!("../../jalankan/public/alert8r.png")),
    ("alert9r.png", include_bytes!("../../jalankan/public/alert9r.png")),
    ("alert2.png", include_bytes!("../../jalankan/public/alert2.png")), ("alert3.png", include_bytes!("../../jalankan/public/alert3.png")),
    ("alert4.png", include_bytes!("../../jalankan/public/alert4.png")), ("alert5.png", include_bytes!("../../jalankan/public/alert5.png")),
    ("alert6.png", include_bytes!("../../jalankan/public/alert6.png")), ("alert7.png", include_bytes!("../../jalankan/public/alert7.png")), ("alert8.png", include_bytes!("../../jalankan/public/alert8.png")), ("alert9.png", include_bytes!("../../jalankan/public/alert9.png")), ("font-fredoka7.woff2", include_bytes!("../../jalankan/public/font-fredoka7.woff2")),
    ("font-fredoka6.woff2", include_bytes!("../../jalankan/public/font-fredoka6.woff2")), ("font-exo.woff2", include_bytes!("../../jalankan/public/font-exo.woff2")),
    ("font-saira.woff2", include_bytes!("../../jalankan/public/font-saira.woff2")), ("font-serif.woff2", include_bytes!("../../jalankan/public/font-serif.woff2")),
    ("font-nunito8.woff2", include_bytes!("../../jalankan/public/font-nunito8.woff2")), ("font-nunito6.woff2", include_bytes!("../../jalankan/public/font-nunito6.woff2")),
];
use gifthist::{History, YtGift};
use serde_json::{json, Map, Value};
use std::{collections::{HashSet, VecDeque}, fs, io::{BufRead, BufReader, Read, Write}, net::{TcpListener, TcpStream}, path::{Path, PathBuf}, sync::{mpsc, Arc, Mutex}, thread, time::Duration};

#[derive(Default)]
struct Hub {
    chat: Vec<mpsc::Sender<String>>,
    screens: Vec<(u64, i64, mpsc::Sender<String>)>,
    /// penonton subtitle: (overlay OBS?, pengirim)
    subs: Vec<(bool, mpsc::Sender<String>)>, sub_status: Value,
    log: VecDeque<Value>, seen: HashSet<String>, seen_order: VecDeque<String>, seq: i64, next: u64,
    stats: Map<String, Value>, status: Map<String, Value>, style: Map<String, Value>,
}
struct App { hub: Mutex<Hub>, gifts: History, root: PathBuf, data: PathBuf, keys: Mutex<actions::Keys>, tt: Mutex<(String, bool, bool)>, gen: std::sync::atomic::AtomicU64, yt: Mutex<(String, bool, bool)>, yt_gen: std::sync::atomic::AtomicU64, ig: Mutex<(String, bool, bool)>, ig_gen: std::sync::atomic::AtomicU64, rt: tokio::runtime::Runtime, mic: Mutex<Option<mpsc::SyncSender<Vec<f32>>>>, sub_log: Mutex<VecDeque<String>> }

fn ev(name: &str, v: &Value) -> String { format!("event: {name}\ndata: {v}\n\n") }
fn chat_msg(m: &Value) -> String { format!("id: {}\nevent: chat\ndata: {m}\n\n", m["seq"]) }
/// Teks yang dibacakan untuk satu komentar; None = tidak dibaca
fn speech(m: &Value, style: &Map<String, Value>) -> Option<Value> {
    if style.get("ttsOn") != Some(&Value::Bool(true)) || m["kind"] != "chat" || m["history"] == true { return None }
    let get = |k: &str| style.get(k).unwrap_or(&Value::Null);
    if !roles::allowed(m, get("ttsWho"), get("ttsLevel"), get("ttsVip")) { return None }
    let list = style.get("ttsBlock").and_then(Value::as_str).unwrap_or("");
    // emote dan stiker tidak dibaca
    let text = match m["parts"].as_array() { Some(p) => p.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "), None => m["text"].as_str().unwrap_or("").into() };
    let text = block::filter(&text, list);
    if !text.chars().any(char::is_alphanumeric) { return None }
    let name = block::filter(&trigger::speakable(m["name"].as_str().unwrap_or("")), list);
    let text = if style.get("ttsName") != Some(&Value::Bool(false)) && !name.is_empty() { format!("{name}, {text}") } else { text };
    let voice = style.get("ttsVoice").and_then(Value::as_str).unwrap_or("gtranslate");
    Some(json!({"text": text, "voice": voice}))
}
fn merge(to: &mut Value, from: &Value) {
    if !to.is_object() { *to = json!({}) }
    if let (Some(t), Some(f)) = (to.as_object_mut(), from.as_object()) { t.extend(f.clone()) }
}
impl Hub {
    fn all(&mut self, s: String) { self.chat.retain(|c| c.send(s.clone()).is_ok()) }
    fn subtitle(&mut self, s: String) { self.subs.retain(|c| c.1.send(s.clone()).is_ok()) }
    fn overlays(&mut self) {
        let n = self.subs.iter().filter(|c| c.0).count();
        self.subtitle(ev("clients", &json!(n)))
    }
    fn online(&self) -> Value {
        let mut v: Vec<i64> = vec![];
        for s in &self.screens { if s.1 != 0 && !v.contains(&s.1) { v.push(s.1) } }
        json!(v)
    }
    /// screen 0 = jendela utama
    fn to_screen(&mut self, screen: i64, v: &Value) {
        let s = format!("data: {v}\n\n");
        self.screens.retain(|c| c.1 != screen || c.2.send(s.clone()).is_ok())
    }
}
impl App {
    /// Dipakai modul TikTok/YouTube/Instagram nanti
    fn emit(&self, event: &str, mut v: Value) {
        let mut h = self.hub.lock().unwrap();
        let platform = v["platform"].as_str().unwrap_or("").to_string();
        if event == "chat" {
            let id = v["id"].as_str().unwrap_or("");
            if !id.is_empty() && id != "0" {
                let key = format!("{platform}:{id}");
                if !h.seen.insert(key.clone()) { return }
                h.seen_order.push_back(key);
                if h.seen_order.len() > 3000 { if let Some(old) = h.seen_order.pop_front() { h.seen.remove(&old); } }
            }
            h.seq += 1;
            v["seq"] = h.seq.into();
            h.log.push_back(v.clone());
            if h.log.len() > 400 { h.log.pop_front(); }
            h.all(chat_msg(&v));
            songrequest::on_chat(&v);
            if let Some(say) = speech(&v, &h.style) { h.to_screen(0, &json!({"say": say})) }
                        let parse = |text: &str, label: &str| {
                let (name, count, total, combo) = youtube::parse_gift(text, label);
                let i = youtube::Catalog::load(self).info(&name);
                YtGift { name: i["name"].as_str().unwrap_or("").into(), count, total, jewels: i["jewels"].as_i64().unwrap_or(0), combo, icon: i["icon"].as_str().unwrap_or("").into() }
            };
            if let Some(row) = self.gifts.add(&v, parse) { h.all(ev("gifthist", &row)) }
            return;
        }
        if event == "stats" { merge(h.stats.entry(platform).or_insert(json!({})), &v) }
        else if event == "status" { self.note_status(&platform, &v); let s = h.status.entry(platform).or_insert(json!({})); merge(s, &v); v = s.clone() }
        h.all(ev(event, &v));
        drop(h);
        if event == "status" { self.state() }
    }
}

fn mime(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "wasm" => "application/wasm", "html" => "text/html; charset=utf-8", "js" => "text/javascript; charset=utf-8", "mp3" => "audio/mpeg", "wav" => "audio/wav",
        "ogg" => "audio/ogg", "mp4" => "video/mp4", "webm" => "video/webm", "png" => "image/png", "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif", "webp" => "image/webp", "svg" => "image/svg+xml", "woff2" => "font/woff2", _ => "application/octet-stream",
    }
}
fn reply(c: &mut TcpStream, code: u16, kind: &str, body: &[u8]) -> std::io::Result<()> {
    write!(c, "HTTP/1.1 {code} OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\nCache-Control: {}\r\nConnection: close\r\n\r\n", body.len(), if code == 200 && kind.starts_with("image/") { "max-age=3600" } else { "no-cache" })?;
    c.write_all(body)
}
fn file(c: &mut TcpStream, p: PathBuf) -> std::io::Result<()> {
    match fs::read(&p) { Ok(b) => reply(c, 200, mime(&p), &b), Err(_) => reply(c, 404, mime(&p), b"") }
}
fn decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        if b[i] == b'%' { if let Some(n) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { out.push(n); i += 3; continue } }
        out.push(b[i]); i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
fn stream(c: &mut TcpStream, rx: mpsc::Receiver<String>) -> std::io::Result<()> {
    c.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\n\r\n")?;
    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(s) => c.write_all(s.as_bytes())?,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // jangan pakai read timeout: di Windows soketnya jadi rusak setelah timeout
                c.set_nonblocking(true)?;
                let closed = matches!(c.peek(&mut [0]), Ok(0));
                c.set_nonblocking(false)?;
                if closed { return Ok(()) }
                c.write_all(b": ping\n\n")?
            }
            Err(_) => return Ok(()),
        }
    }
}

/// Nama aman untuk disimpan; None jika jenisnya tidak didukung
fn media_name(raw: &str) -> Option<String> {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let ext = base.rsplit_once('.').filter(|x| !x.0.is_empty())?.1.to_lowercase();
    if !["mp3", "wav", "ogg", "mp4", "webm", "png", "jpg", "jpeg", "gif", "webp"].contains(&ext.as_str()) { return None }
    Some(base.chars().map(|c| if c.is_ascii_alphanumeric() || "_.-".contains(c) { c } else { '_' }).collect())
}
/// Disalin langsung ke disk, jadi file besar tidak memenuhi RAM
fn upload(app: &App, c: &mut TcpStream, r: &mut impl Read, query: &str, len: usize) -> std::io::Result<()> {
    let raw = query.split('&').find_map(|q| q.strip_prefix("name=")).map(|v| decode(&v.replace('+', " "))).unwrap_or_default();
    let Some(name) = media_name(&raw) else { return reply(c, 400, "text/plain", b"Jenis file tidak didukung") };
    if len > 200_000_000 { return reply(c, 400, "text/plain", b"File terlalu besar") }
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let name = format!("{ms}_{name}");
    let path = app.data.join("media").join(&name);
    let mut out = fs::File::create(&path)?;
    let got = std::io::copy(&mut r.take(len as u64), &mut out);
    if !matches!(got, Ok(n) if n == len as u64) { drop(out); let _ = fs::remove_file(path); return reply(c, 400, "text/plain", b"Upload terputus") }
    reply(c, 200, "application/json", json!({"name": name}).to_string().as_bytes())
}
fn handle(app: &Arc<App>, mut c: TcpStream) -> std::io::Result<()> {
    let mut r = BufReader::new(c.try_clone()?);
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut it = line.split_whitespace();
    let (method, url) = (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").to_string());
    let (mut host, mut origin, mut len, mut last) = (String::new(), String::new(), 0usize, 0i64);
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h.trim().is_empty() { break }
        if let Some((k, v)) = h.split_once(':') {
            let v = v.trim();
            match k.to_lowercase().as_str() { "host" => host = v.into(), "origin" => origin = v.into(), "content-length" => len = v.parse().unwrap_or(0), "last-event-id" => last = v.parse().unwrap_or(0), _ => {} }
        }
    }
    let ok = ["localhost:3777", "127.0.0.1:3777"];
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    // TikTok LIVE Studio menolak "localhost". localtest.me menunjuk ke komputer ini juga,
    // tetapi lewat nama itu hanya overlay yang boleh dibaca: tanpa POST, dashboard, dan data pengaturan
    let studio = host == "localtest.me:3777" && method == "GET" && !matches!(path, "/" | "/index.html" | "/song" | "/song.html" | "/api/data");
    if !studio && (!ok.contains(&host.as_str()) || (!origin.is_empty() && !ok.iter().any(|h| origin == format!("http://{h}")))) { return reply(&mut c, 403, "text/plain", b"") }
    let public = app.root.join("public");
    let page = match path {
        "/" => Some("index.html"), "/overlay" => Some("overlay.html"), "/chat" | "/chat-overlay" => Some("chat.html"), "/live-stats" => Some("stats.html"), "/subtitle-overlay" => Some("subtitle.html"), "/song" => Some("song.html"), "/song-overlay" => Some("song-overlay.html"),
        "/soundboard.js" | "/subtitle.js" | "/subtitle-editor.js" | "/subtitle-mic.js" => Some(&path[1..]),
        "/roll.js" | "/ui-stats.js" | "/ui-stats_bg.wasm" | "/icon.png" | "/yt.png" | "/tt.png" | "/ig.png" => Some(&path[1..]),
        _ => ASSETS.iter().map(|a| a.0).find(|n| path.strip_prefix('/') == Some(*n)),
    };
    if let Some(p) = page {
        // beri tahu di layar, jangan kosong diam-diam
        if p.ends_with(".html") && !public.join(p).exists() {
            let msg = format!("<meta charset=utf-8><body style='font:24px sans-serif;color:#fff;background:#b00020;padding:20px'>StreamFinity: file <b>public/{p}</b> tidak ada di folder StreamFinity.exe</body>");
            return reply(&mut c, 200, "text/html; charset=utf-8", msg.as_bytes());
        }
        return file(&mut c, public.join(p));
    }
    if path == "/api/obs" {
        let missing: Vec<&str> = ["overlay.html", "stats.html", "roll.js", "icon.png", "tt.png", "yt.png", "ig.png"].into_iter().filter(|f| !public.join(f).exists()).collect();
        let v = json!({"dir": app.data.join("obs").display().to_string(), "missing": missing, "folder": public.display().to_string(), "key": gemini::key(&app.data).is_some()});
        return reply(&mut c, 200, "application/json", v.to_string().as_bytes());
    }
    if path.starts_with("/media/") {
        let d = decode(path);
        let name = d.rsplit(['/', '\\']).next().unwrap_or("");
        let dir = if name.starts_with("sfx-") { app.root.join("sfx") } else { app.data.join("media") };
        return file(&mut c, dir.join(name));
    }
    if path == "/events" {
        let screen = query.split('&').find_map(|q| q.strip_prefix("screen=")).and_then(|v| v.parse().ok()).unwrap_or(0);
        let (tx, rx) = mpsc::channel();
        let id = { let mut h = app.hub.lock().unwrap(); h.next += 1; let id = h.next; h.screens.push((id, screen, tx)); id };
        app.state();
        let res = stream(&mut c, rx);
        let mut h = app.hub.lock().unwrap(); h.screens.retain(|s| s.0 != id); drop(h); app.state();
        return res;
    }
    if path == "/chat-events" {
        let (tx, rx) = mpsc::channel();
        {
            let mut h = app.hub.lock().unwrap();
            let mut first = vec![ev("style", &Value::from(h.style.clone()))];
            for p in ["yt", "tt", "ig"] {
                let mut s = json!({"platform": p}); if let Some(v) = h.stats.get(p) { merge(&mut s, v) }
                let mut t = json!({"platform": p, "text": ""}); if let Some(v) = h.status.get(p) { merge(&mut t, v) }
                first.extend([ev("stats", &s), ev("status", &t)]);
            }
            first.extend(h.log.iter().filter(|m| m["seq"].as_i64() > Some(last)).map(chat_msg));
            first.push(ev("gifthistory", &json!(app.gifts.list())));
            for s in first { let _ = tx.send(s); }
            h.chat.push(tx);
        }
        return stream(&mut c, rx);
    }
    if path == "/subtitle-events" {
        let overlay = query != "editor=1";
        let (tx, rx) = mpsc::channel();
        {
            let style = app.sub_config();
            let mut h = app.hub.lock().unwrap();
            let _ = tx.send(ev("style", &style));
            let _ = tx.send(ev("status", &h.sub_status));
            h.subs.push((overlay, tx));
            h.overlays();
        }
        let res = stream(&mut c, rx);
        // ping terakhir gagal = penerima sudah dibuang, lalu hitung ulang
        let mut h = app.hub.lock().unwrap(); h.subtitle(": x\n\n".into()); h.overlays();
        return res;
    }
    if path == "/api/subtitle/config" && method == "GET" { return reply(&mut c, 200, "application/json", app.sub_config().to_string().as_bytes()) }
    if path == "/tts" {
        let param = |k: &str| query.split('&').find_map(|q| q.strip_prefix(k)).map(|v| decode(&v.replace('+', " "))).unwrap_or_default();
        let text: String = param("q=").chars().take(300).collect();
        let list = app.hub.lock().unwrap().style.get("ttsBlock").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let text = block::filter(&text, &list);
        if text.trim().is_empty() { return reply(&mut c, 400, "text/plain", b"Semua kata diblokir") }
        return match app.speak(&text, &param("v=")) { Ok((d, k)) => reply(&mut c, 200, k, &d), Err(e) => reply(&mut c, 400, "text/plain", e.as_bytes()) };
    }
    if path == "/soundboard-events" { return stream(&mut c, soundboard::subscribe()) }
    if path == "/api/soundboard" && method == "GET" { return reply(&mut c, 200, "application/json", soundboard::load(&app.data).as_bytes()) }
    if path == "/api/song" && method == "GET" { return reply(&mut c, 200, "application/json", app.song_state().to_string().as_bytes()) }
    if path == "/api/data" { return reply(&mut c, 200, "application/json", app.data_json().to_string().as_bytes()) }
    if method != "POST" { return reply(&mut c, 404, "text/plain", b"") }
    if origin.is_empty() { return reply(&mut c, 403, "text/plain", b"") }
    if path == "/api/upload" { return upload(app, &mut c, &mut r, query, len) }
    if len > 5_000_000 { return reply(&mut c, 400, "text/plain", b"File terlalu besar") }
    let mut body = vec![0; len];
    r.read_exact(&mut body)?;
    if path == "/api/subtitle/audio" {
        let ok = app.sub_audio(&body);
        return reply(&mut c, if ok { 200 } else { 409 }, "text/plain", b"");
    }
    if path == "/api/subtitle/selftest" {
        let client: String = decode(query).chars().take(500).collect();
        return match app.sub_selftest(&body, &client) { Ok(t) => reply(&mut c, 200, "text/plain; charset=utf-8", t.as_bytes()), Err(e) => reply(&mut c, 400, "text/plain; charset=utf-8", e.as_bytes()) };
    }
    let v: Value = match serde_json::from_slice(if body.is_empty() { b"{}" } else { &body }) { Ok(v) => v, Err(e) => return reply(&mut c, 400, "text/plain", e.to_string().as_bytes()) };
    if path == "/api/subtitle/key" {
        let model = v["model"].as_str().unwrap_or(gemini::MODEL);
        return match gemini::set_key(&app.data, v["key"].as_str().unwrap_or("").trim(), model) { Ok(()) => reply(&mut c, 200, "text/plain; charset=utf-8", b"ok"), Err(e) => reply(&mut c, 400, "text/plain; charset=utf-8", e.as_bytes()) };
    }
    if path == "/api/obs/open" {
        #[cfg(windows)]
        let _ = std::process::Command::new("explorer").arg(app.data.join("obs")).spawn();
        return reply(&mut c, 200, "application/json", b"{}");
    }
    if path == "/api/song" {
        return match app.song_action(&v) { Ok(()) => reply(&mut c, 200, "application/json", b"{}"), Err(e) => reply(&mut c, 400, "text/plain; charset=utf-8", e.as_bytes()) };
    }
    match path {
        "/api/soundboard/export" => soundboard::export(&app.data)?,
        "/api/soundboard" => soundboard::save(&app.data, &v)?,
        "/api/chat/style" => {
            let mut h = app.hub.lock().unwrap();
            if let Some(o) = v.as_object() { h.style.extend(o.clone()) }
            let style = Value::from(h.style.clone());
            let cfg = app.data.join("config.json");
            let mut conf: Value = fs::read(&cfg).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}));
            conf["chatStyle"] = style.clone();
            let tmp = app.data.join("config.json.tmp");
            fs::write(&tmp, conf.to_string())?; fs::rename(tmp, cfg)?;
            h.all(ev("style", &style));
        }
        "/api/connect" => {
            let mut input = v["input"].as_str().unwrap_or("").trim().trim_start_matches('@').to_string();
            if v["platform"] != "yt" && v["platform"] != "ig" { if let Some((_, rest)) = input.split_once("tiktok.com/@") { input = rest.split(['/', '?']).next().unwrap_or("").to_string() } }
            if input.is_empty() { return reply(&mut c, 400, "text/plain", b"Isi username atau link dulu") }
            if v["platform"] == "ig" {
                let link: String = v["input"].as_str().unwrap_or("").trim().chars().take(500).collect();
                let mut conf = app.config();
                conf["instagram"] = link.clone().into();
                app.save_config(&conf)?;
                app.ig_connect(link);
                return reply(&mut c, 200, "application/json", br#"{"ok":true}"#);
            }
            if v["platform"] == "yt" {
                let link: String = v["input"].as_str().unwrap_or("").trim().chars().take(500).collect();
                let mut conf = app.config();
                conf["youtube"] = link.clone().into();
                app.save_config(&conf)?;
                app.yt_connect(link);
                return reply(&mut c, 200, "application/json", br#"{"ok":true}"#);
            }
            let mut conf = app.config();
            conf["username"] = format!("@{input}").into();
            app.save_config(&conf)?;
            app.tt_connect(input);
        }
        "/api/disconnect" => if v["platform"] == "ig" { app.ig_connect(String::new()) } else if v["platform"] == "yt" { app.yt_connect(String::new()) } else { app.tt_disconnect() },
        "/api/ytgift" => {
            let jewels = v["jewels"].as_f64().or_else(|| v["jewels"].as_str()?.parse().ok()).unwrap_or(0.0);
            if let Err(m) = youtube::Catalog::load(app).save(app, v["name"].as_str().unwrap_or(""), jewels, v["icon"].as_str().unwrap_or("")) { return reply(&mut c, 400, "text/plain", m.as_bytes()) }
            app.state();
        }
        "/api/piper" => return match tts::install_piper(&app.data, &|m| app.log(m)) {
            Ok(()) => reply(&mut c, 200, "application/json", br#"{"msg":"Suara offline siap dipakai"}"#),
            Err(e) => reply(&mut c, 400, "text/plain", e.as_bytes()),
        },
        "/api/keytest" => return match app.press(&v) {
            Ok(t) => reply(&mut c, 200, "application/json", json!({"msg":format!("Berhasil. Tombol dikirim ke jendela: {}", if t.is_empty() { "(tanpa judul)".into() } else { t })}).to_string().as_bytes()),
            Err(m) => reply(&mut c, 400, "text/plain", m.as_bytes()),
        },
        "/api/window" => {
            let action = v["action"].as_str().unwrap_or("");
            let connected = app.tt.lock().unwrap().1 || app.yt.lock().unwrap().1 || app.ig.lock().unwrap().1;
            if action == "chat" && !connected { return reply(&mut c, 400, "text/plain", "Hubungkan TikTok, YouTube, atau Instagram dulu".as_bytes()) }
            gui::command(action);
        }
        "/api/subtitle/config" => app.sub_save(&v)?,
        "/api/subtitle/start" => app.sub_start(),
        "/api/subtitle/stop" => app.sub_stop(),
        "/api/subtitle/test" => app.sub_text(v),
        "/api/gifts/clear" => { app.gifts.clear(); app.hub.lock().unwrap().all(ev("gifthistory", &json!([]))) }
        "/api/config" => {
            if !v["interactions"].is_array() || !v["activities"].is_array() { return reply(&mut c, 400, "text/plain", b"Data tidak valid") }
            let (old, mut new) = (app.config(), v.clone());
            for k in ["username", "youtube", "instagram", "chatStyle", "subtitle"] { new[k] = old[k].clone() }
            app.save_config(&new)?;
        }
        "/api/test" => {
            let rose = app.gift_list().into_iter().find(|g| g["name"] == "Rose").unwrap_or_default();
            let who = json!({"nickname":"Tester","username":"tester","giftname":"Rose","coins":1,"repeatcount":1,"gift":true,"gifticon":rose["icon"]});
            return match app.run(&v["id"], &who) { Ok(m) => reply(&mut c, 200, "application/json", json!({"msg":m}).to_string().as_bytes()), Err(e) => reply(&mut c, 400, "text/plain", e.as_bytes()) };
        }
        "/api/testact" => {
            let conf = app.config();
            let Some(a) = conf["activities"].as_array().and_then(|l| l.iter().find(|a| a["id"] == v["id"])) else { return reply(&mut c, 400, "text/plain", b"Aktivitas tidak ditemukan") };
            if ["actions", "random"].iter().all(|k| a[*k].as_array().is_none_or(|x| x.is_empty())) { return reply(&mut c, 400, "text/plain", b"Aktivitas ini belum dihubungkan ke interaksi. Edit, lalu centang aksinya.") }
            let gift = a["ytGift"].as_str().filter(|g| !g.is_empty()).unwrap_or("Rose").to_string();
            app.act(a, json!({"nickname":"Tester","username":"tester","giftname":gift,"coins":1,"repeatcount":1}), 1, true);
            return reply(&mut c, 200, "application/json", br#"{"msg":"Aktivitas dijalankan, hasilnya ada di Log aktivitas"}"#);
        }
        _ => return reply(&mut c, 404, "text/plain", b""),
    }
    reply(&mut c, 200, "application/json", br#"{"ok":true}"#)
}

impl App {
    fn state(&self) {
        let online = self.hub.lock().unwrap().online();
        let mut v = json!({"state": self.state_json(online)});
        // daftar online diambil dan dikirim dalam satu kunci, agar status lama tidak menimpa yang baru
        let mut h = self.hub.lock().unwrap();
        v["state"]["online"] = h.online();
        h.to_screen(0, &v)
    }
}
fn accept(l: TcpListener, app: Arc<App>) {
    for c in l.incoming().flatten() { let app = app.clone(); thread::spawn(move || { let _ = handle(&app, c); }); }
}
fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1).peekable();
    if args.next_if(|a| a == "--chat").is_some() { let dir = PathBuf::from(args.next().unwrap_or_default()); gui::chat_window(&dir, args.next().is_some()) }
    if args.next_if(|a| a == "--ig-login").is_some() { instagram::login_window(&PathBuf::from(args.next().unwrap_or_default())) }
    let root = args.next().map(PathBuf::from).or_else(|| Some(std::env::current_exe().ok()?.parent()?.to_path_buf())).unwrap_or_else(|| ".".into());
    let data = args.next().map(PathBuf::from).or_else(|| std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("StreamFinity"))).unwrap_or_else(|| root.join("data"));
    fs::create_dir_all(data.join("media"))?;
    // halaman ikut di dalam exe: cukup ganti StreamFinity.exe untuk memperbarui tampilan
    let public = root.join("public");
    fs::create_dir_all(&public)?;
    // suara bawaan: ditulis ke folder sfx bila belum ada
    let sounds: [(&str, &[u8]); 28] = [
        ("sfx-angels.mp3", include_bytes!("../../jalankan/public/sfx-angels.mp3")),
        ("sfx-baby cry.mp3", include_bytes!("../../jalankan/public/sfx-baby cry.mp3")),
        ("sfx-bald smack.mp3", include_bytes!("../../jalankan/public/sfx-bald smack.mp3")),
        ("sfx-bonk.mp3", include_bytes!("../../jalankan/public/sfx-bonk.mp3")),
        ("sfx-boo-womp.mp3", include_bytes!("../../jalankan/public/sfx-boo-womp.mp3")),
        ("sfx-bruh.mp3", include_bytes!("../../jalankan/public/sfx-bruh.mp3")),
        ("sfx-cash register.mp3", include_bytes!("../../jalankan/public/sfx-cash register.mp3")),
        ("sfx-childern yay.mp3", include_bytes!("../../jalankan/public/sfx-childern yay.mp3")),
        ("sfx-discord leave.mp3", include_bytes!("../../jalankan/public/sfx-discord leave.mp3")),
        ("sfx-fah.mp3", include_bytes!("../../jalankan/public/sfx-fah.mp3")),
        ("sfx-fail.mp3", include_bytes!("../../jalankan/public/sfx-fail.mp3")),
        ("sfx-fart extra.mp3", include_bytes!("../../jalankan/public/sfx-fart extra.mp3")),
        ("sfx-fart.mp3", include_bytes!("../../jalankan/public/sfx-fart.mp3")),
        ("sfx-getout.mp3", include_bytes!("../../jalankan/public/sfx-getout.mp3")),
        ("sfx-mario death.mp3", include_bytes!("../../jalankan/public/sfx-mario death.mp3")),
        ("sfx-nope.mp3", include_bytes!("../../jalankan/public/sfx-nope.mp3")),
        ("sfx-pan hit.mp3", include_bytes!("../../jalankan/public/sfx-pan hit.mp3")),
        ("sfx-piw.mp3", include_bytes!("../../jalankan/public/sfx-piw.mp3")),
        ("sfx-prikitiw.mp3", include_bytes!("../../jalankan/public/sfx-prikitiw.mp3")),
        ("sfx-punch.mp3", include_bytes!("../../jalankan/public/sfx-punch.mp3")),
        ("sfx-quack.mp3", include_bytes!("../../jalankan/public/sfx-quack.mp3")),
        ("sfx-shock.mp3", include_bytes!("../../jalankan/public/sfx-shock.mp3")),
        ("sfx-spongebob dissapointed.mp3", include_bytes!("../../jalankan/public/sfx-spongebob dissapointed.mp3")),
        ("sfx-tada.mp3", include_bytes!("../../jalankan/public/sfx-tada.mp3")),
        ("sfx-tamatlah sudah alkisah kami.mp3", include_bytes!("../../jalankan/public/sfx-tamatlah sudah alkisah kami.mp3")),
        ("sfx-theet chattering.mp3", include_bytes!("../../jalankan/public/sfx-theet chattering.mp3")),
        ("sfx-vineboom.mp3", include_bytes!("../../jalankan/public/sfx-vineboom.mp3")),
        ("sfx-windows error.mp3", include_bytes!("../../jalankan/public/sfx-windows error.mp3")),
    ];
    let sfx = root.join("sfx");
    let _ = fs::create_dir_all(&sfx);
    for (name, bytes) in sounds {
        if !sfx.join(name).exists() { let _ = fs::write(sfx.join(name), bytes); }
    }
    let pages: [(&str, &[u8]); 18] = [
        ("song.html", include_bytes!("../../jalankan/public/song.html")), ("song-overlay.html", include_bytes!("../../jalankan/public/song-overlay.html")),
        ("overlay.html", include_bytes!("../../jalankan/public/overlay.html")), ("stats.html", include_bytes!("../../jalankan/public/stats.html")), ("roll.js", include_bytes!("../../jalankan/public/roll.js")), ("icon.png", include_bytes!("../../jalankan/public/icon.png")), ("tt.png", include_bytes!("../../jalankan/public/tt.png")), ("yt.png", include_bytes!("../../jalankan/public/yt.png")), ("ig.png", include_bytes!("../../jalankan/public/ig.png")),
        ("subtitle.html", include_bytes!("../../jalankan/public/subtitle.html")), ("subtitle.js", include_bytes!("../../jalankan/public/subtitle.js")), ("soundboard.js", include_bytes!("../../jalankan/public/soundboard.js")),
        ("subtitle-editor.js", include_bytes!("../../jalankan/public/subtitle-editor.js")), ("subtitle-mic.js", include_bytes!("../../jalankan/public/subtitle-mic.js")),
        ("index.html", include_bytes!("../../jalankan/public/index.html")), ("chat.html", include_bytes!("../../jalankan/public/chat.html")),
        ("ui-stats.js", include_bytes!("../../jalankan/public/ui-stats.js")), ("ui-stats_bg.wasm", include_bytes!("../../jalankan/public/ui-stats_bg.wasm")),
    ];
    for (name, body) in pages.into_iter().chain(ASSETS) { if let Err(e) = fs::write(public.join(name), body) { eprintln!("Gagal memperbarui {name}: {e}") } }
    obs::write(&data);
    let mut style = json!({"showViewers":true,"showLikes":true,"showTotal":true,"showFans":true,"weight":400,"ytMode":"live","bg":0.7,"size":15,"member":true,"follow":true,"share":true});
    if let Some(c) = fs::read(data.join("config.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) { merge(&mut style, &c["chatStyle"]) }
    let mut style = style.as_object().cloned().unwrap_or_default();
    for k in ["Viewers", "Likes", "Total", "Fans"] { if style.remove(&format!("hide{k}")) == Some(Value::Bool(true)) { style.insert(format!("show{k}"), false.into()); } }
    soundboard::start(&data);
    #[cfg(windows)]
    let data_dir = data.clone();
    let app = Arc::new(App { hub: Mutex::new(Hub { style, seq: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64), ..Default::default() }), gifts: History::open(data.clone()), root, data, keys: Mutex::new(()), tt: Default::default(), gen: Default::default(), yt: Default::default(), yt_gen: Default::default(), ig: Default::default(), ig_gen: Default::default(), rt: tokio::runtime::Runtime::new()?, mic: Default::default(), sub_log: Default::default() });
    let listener = TcpListener::bind("127.0.0.1:3777")?;
    songrequest::start(app.clone());
    app.rt.spawn(app.clone().tt_gift_list(None));
    println!("Overlay: http://localhost:3777/overlay?screen=1  Chat: http://localhost:3777/chat");
    if std::env::var_os("SF_DEMO").is_some() {
        let a = app.clone();
        thread::spawn(move || loop { thread::sleep(Duration::from_secs(1)); a.emit("chat", json!({"platform":"tt","kind":"chat","name":"Tester","text":"halo"})) });
    }
    if let Ok(v6) = TcpListener::bind("[::1]:3777") {
        let app = app.clone();
        thread::spawn(move || accept(v6, app));
    }
    let serve = move || accept(listener, app);
    #[cfg(windows)]
    { thread::spawn(serve); gui::run(data_dir) }
    #[cfg(not(windows))]
    { serve(); Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn komentar_dibacakan() {
        let mut style = json!({"ttsOn": true, "ttsBlock": "kasar", "ttsVoice": "piper"}).as_object().cloned().unwrap();
        let m = json!({"kind":"chat","name":"Budi","text":"halo kasar semua"});
        assert_eq!(speech(&m, &style), Some(json!({"text":"Budi, halo semua","voice":"piper"})));
        assert_eq!(speech(&json!({"kind":"chat","name":"Budi","text":"kasar"}), &style), None);
        assert_eq!(speech(&json!({"kind":"member","name":"Budi","text":"bergabung"}), &style), None);
        assert_eq!(speech(&json!({"kind":"chat","name":"Budi","text":"lama","history":true}), &style), None);
        style.insert("ttsOn".into(), false.into());
        assert_eq!(speech(&m, &style), None);
    }
}
