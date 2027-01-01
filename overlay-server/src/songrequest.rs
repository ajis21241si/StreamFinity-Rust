//! Song Request: perintah chat, antrean, moderasi. Lagu diputar pemutar resmi YouTube di /song-overlay
use crate::{roles, App};
use serde_json::{json, Value};
use std::{collections::HashMap, fs, sync::{mpsc, Arc, Mutex, OnceLock}, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

static CHAT: OnceLock<mpsc::Sender<Value>> = OnceLock::new();
static STATE: Mutex<Value> = Mutex::new(Value::Null);
static LAST: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);

fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }
fn defaults() -> Value {
    json!({"cfg":{"on":false,"cmd":"!sr,!song,!request","who":["everyone"],"level":1,"vip":"","maxQueue":0,"maxUser":0,"cooldown":0,"maxMinutes":0,"duplicate":false,"approve":false,"block":"","key":""},
        "queue":[],"pending":[],"history":[],"now":null,"paused":false,"volume":60,"notice":null})
}
fn list<'a>(s: &'a mut Value, k: &str) -> &'a mut Vec<Value> {
    if !s[k].is_array() { s[k] = json!([]) }
    s[k].as_array_mut().unwrap()
}
fn notice(s: &mut Value, title: &str, item: &Value) { s["notice"] = json!({"id":now_ms(),"title":title,"item":item}) }
/// lagu berikutnya; yang lama masuk riwayat
fn next(s: &mut Value) {
    let old = s["now"].take();
    if !old.is_null() { let h = list(s, "history"); h.insert(0, old); h.truncate(50) }
    if !list(s, "queue").is_empty() { s["now"] = list(s, "queue").remove(0) }
}
pub fn video_id(q: &str) -> Option<String> {
    let re = regex::Regex::new(r"(?:[?&]v=|youtu\.be/|youtube\.com/(?:shorts|embed)/)([\w-]{11})").unwrap();
    re.captures(q).map(|c| c[1].to_string())
}
/// "PT1H2M3S" -> detik
fn seconds(iso: &str) -> u64 {
    let (mut total, mut n) = (0, 0);
    for c in iso.chars() {
        if let Some(d) = c.to_digit(10) { n = n * 10 + u64::from(d); continue }
        total += n * match c { 'D' => 86400, 'H' => 3600, 'M' => 60, 'S' => 1, _ => 0 };
        n = 0;
    }
    total
}
fn get(url: &str, query: &[(&str, &str)]) -> Result<Value, String> {
    let c = reqwest::blocking::Client::builder().timeout(Duration::from_secs(12)).build().map_err(|e| e.to_string())?;
    let r = c.get(url).query(query).send().map_err(|_| "YouTube tidak bisa dihubungi".to_string())?;
    if !r.status().is_success() { return Err(format!("YouTube menolak ({}): cek link, API key, atau kuota", r.status().as_u16())) }
    r.json().map_err(|e| e.to_string())
}
/// Cari metadata lewat layanan resmi: Data API (pakai key) atau oEmbed (link saja, tanpa key)
fn lookup(q: &str, key: &str) -> Result<Value, String> {
    let api = "https://www.googleapis.com/youtube/v3";
    let mut id = video_id(q);
    if key.is_empty() {
        let id = id.ok_or("Cari lewat judul butuh YouTube API key. Tanpa key, kirim link YouTube")?;
        let j = get("https://www.youtube.com/oembed", &[("format", "json"), ("url", &format!("https://www.youtube.com/watch?v={id}"))])?;
        return Ok(json!({"video":id,"title":j["title"],"channel":j["author_name"],"seconds":0}));
    }
    if id.is_none() {
        let j = get(&format!("{api}/search"), &[("part", "snippet"), ("type", "video"), ("videoEmbeddable", "true"), ("maxResults", "1"), ("q", q), ("key", key)])?;
        id = j["items"][0]["id"]["videoId"].as_str().map(String::from);
    }
    let id = id.ok_or("Lagu tidak ditemukan")?;
    let j = get(&format!("{api}/videos"), &[("part", "snippet,contentDetails,status"), ("id", &id), ("key", key)])?;
    let v = &j["items"][0];
    if v.is_null() || v["status"]["embeddable"] == false { return Err("Video tidak tersedia untuk diputar".into()) }
    if v["snippet"]["liveBroadcastContent"] != "none" { return Err("Video live tidak bisa direquest".into()) }
    if v["contentDetails"]["contentRating"]["ytRating"] == "ytAgeRestricted" { return Err("Video dibatasi usia".into()) }
    Ok(json!({"video":id,"title":v["snippet"]["title"],"channel":v["snippet"]["channelTitle"],"seconds":seconds(v["contentDetails"]["duration"].as_str().unwrap_or(""))}))
}
fn blocked(cfg: &Value, texts: &[&Value]) -> bool {
    let all = texts.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join("\n").to_lowercase();
    cfg["block"].as_str().unwrap_or("").split([',', '\n']).map(|w| w.trim().to_lowercase()).any(|w| !w.is_empty() && all.contains(&w))
}
/// manual = ditambahkan streamer dari dashboard (tanpa batasan penonton)
fn add(s: &mut Value, mut item: Value, manual: bool) -> Result<(), String> {
    let cfg = s["cfg"].clone();
    let num = |k: &str| cfg[k].as_u64().unwrap_or(0) as usize;
    if !manual {
        if blocked(&cfg, &[&item["title"], &item["channel"], &item["video"], &item["by"]]) { return Err("Diblokir".into()) }
        if num("maxMinutes") > 0 && item["seconds"].as_u64().unwrap_or(0) as usize > num("maxMinutes") * 60 { return Err("Lagu terlalu panjang".into()) }
        let waiting: Vec<Value> = ["queue", "pending"].iter().flat_map(|k| s[*k].as_array().cloned().unwrap_or_default()).collect();
        if num("maxQueue") > 0 && waiting.len() >= num("maxQueue") { return Err("Antrean penuh".into()) }
        if num("maxUser") > 0 && waiting.iter().filter(|x| x["by"] == item["by"] && x["platform"] == item["platform"]).count() >= num("maxUser") { return Err("Batas request kamu sudah penuh".into()) }
        if cfg["duplicate"] != true && (s["now"]["video"] == item["video"] || waiting.iter().any(|x| x["video"] == item["video"])) { return Err("Lagu sudah ada di antrean".into()) }
    }
    item["id"] = now_ms().into();
    if !manual && cfg["approve"] == true { notice(s, "Menunggu persetujuan", &item); list(s, "pending").push(item) }
    else {
        notice(s, "Song Requested!", &item);
        list(s, "queue").push(item);
        if s["now"].is_null() && s["paused"] != true { next(s) }
    }
    Ok(())
}
impl App {
    fn song<R>(&self, f: impl FnOnce(&mut Value) -> R) -> R {
        let path = self.data.join("song.json");
        let mut s = STATE.lock().unwrap();
        if s.is_null() {
            *s = defaults();
            if let Some(Value::Object(old)) = fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
                for (k, v) in old { if k == "cfg" { crate::merge(&mut s["cfg"], &v) } else { s[k.as_str()] = v } }
            }
        }
        let before = s.to_string();
        let out = f(&mut s);
        let after = s.to_string();
        if after != before { let _ = fs::write(path, after); }
        out
    }
    /// dikirim ke dashboard dan overlay; API key tidak ikut
    pub fn song_state(&self) -> Value {
        self.song(|s| { let mut v = s.clone(); v["hasKey"] = (v["cfg"]["key"] != "").into(); v["cfg"]["key"] = "".into(); v })
    }
    fn song_request(&self, q: &str, by: &str, platform: &str, manual: bool) -> Result<(), String> {
        let key = self.song(|s| s["cfg"]["key"].as_str().unwrap_or("").to_string());
        let mut item = lookup(q, &key)?; // jaringan di luar kunci
        item["by"] = by.into();
        item["platform"] = platform.into();
        self.song(|s| add(s, item, manual))
    }
    fn song_chat(self: &Arc<Self>, m: Value) {
        let text = m["text"].as_str().unwrap_or("").trim();
        let (cmd, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
        let cmd = cmd.to_lowercase();
        let cfg = self.song(|s| s["cfg"].clone());
        if cfg["on"] != true { return }
        let role = |r: &str| m["roles"].as_array().is_some_and(|l| l.iter().any(|x| x == r));
        let boss = role("broadcaster") || role("moderator");
        match cmd.as_str() {
            "!skip" if boss => return self.song(next),
            "!queue" | "!currentsong" => return self.song(|s| {
                let item = if cmd == "!queue" { s["queue"][0].clone() } else { s["now"].clone() };
                let title = if cmd == "!queue" { format!("Antrean: {} lagu", list(s, "queue").len()) } else { "Sedang diputar".into() };
                notice(s, &title, &item)
            }),
            _ => {}
        }
        let mine = cfg["cmd"].as_str().unwrap_or("").split(',').any(|c| c.trim().to_lowercase() == cmd);
        if !mine || rest.trim().is_empty() { return }
        if !(role("broadcaster") || roles::allowed(&m, &cfg["who"], &cfg["level"], &cfg["vip"])) { return }
        let (by, platform) = (m["name"].as_str().unwrap_or("Penonton").to_string(), m["platform"].as_str().unwrap_or("").to_string());
        let wait = cfg["cooldown"].as_u64().unwrap_or(0);
        if !boss && LAST.lock().unwrap().get_or_insert_with(Default::default).get(&format!("{platform}:{by}")).is_some_and(|t| t.elapsed().as_secs() < wait) { return }
        match self.song_request(rest.trim(), &by, &platform, false) {
            Ok(()) => { LAST.lock().unwrap().get_or_insert_with(Default::default).insert(format!("{platform}:{by}"), Instant::now()); }
            Err(e) => { self.log(&format!("Request {by}: {e}")); self.song(|s| notice(s, &e, &json!({"by":by}))) }
        }
    }
    pub fn song_action(&self, v: &Value) -> Result<(), String> {
        let action = v["action"].as_str().unwrap_or("");
        if action == "add" { return self.song_request(v["q"].as_str().unwrap_or("").trim(), "Streamer", "app", true) }
        let id = &v["id"];
        self.song(|s| {
            let take = |s: &mut Value, k: &str| { let l = list(s, k); l.iter().position(|x| &x["id"] == id).map(|i| l.remove(i)) };
            match action {
                "play" => { s["paused"] = false.into(); if s["now"].is_null() { next(s) } }
                "pause" => s["paused"] = true.into(),
                "stop" => { let old = s["now"].take(); if !old.is_null() { list(s, "queue").insert(0, old) } s["paused"] = true.into() }
                "skip" => next(s),
                "prev" => if !list(s, "history").is_empty() {
                    let old = s["now"].take();
                    if !old.is_null() { list(s, "queue").insert(0, old) }
                    s["now"] = list(s, "history").remove(0);
                },
                // hanya dari pemutar, dan hanya untuk lagu yang sedang jalan
                "ended" => if &s["now"]["id"] == id { next(s) },
                "duration" => if &s["now"]["id"] == id {
                    let (sec, max) = (v["seconds"].as_u64().unwrap_or(0), s["cfg"]["maxMinutes"].as_u64().unwrap_or(0) * 60);
                    s["now"]["seconds"] = sec.into();
                    if max > 0 && sec > max && s["now"]["platform"] != "app" { next(s) }
                },
                "approve" => if let Some(x) = take(s, "pending") { list(s, "queue").push(x); if s["now"].is_null() && s["paused"] != true { next(s) } },
                "reject" => { take(s, "pending"); }
                "remove" => { take(s, "queue"); }
                "up" | "down" => {
                    let l = list(s, "queue");
                    if let Some(i) = l.iter().position(|x| &x["id"] == id) {
                        let j = if action == "up" { i.saturating_sub(1) } else { (i + 1).min(l.len() - 1) };
                        l.swap(i, j)
                    }
                }
                "shuffle" => { let l = list(s, "queue"); let mut r = now_ms(); for i in (1..l.len()).rev() { r = r.wrapping_mul(6364136223846793005).wrapping_add(1); l.swap(i, (r >> 33) as usize % (i + 1)) } }
                "clear" => { s["queue"] = json!([]); s["pending"] = json!([]) }
                "volume" => s["volume"] = v["volume"].as_u64().unwrap_or(60).min(100).into(),
                "config" => {
                    let mut c = v["cfg"].clone();
                    // kolom key kosong = pakai key yang sudah tersimpan
                    if c["key"] == "" { if let Some(o) = c.as_object_mut() { o.remove("key"); } }
                    crate::merge(&mut s["cfg"], &c)
                }
                _ => return Err("Perintah tidak dikenal".to_string()),
            }
            Ok(())
        })
    }
}
/// dipanggil dari emit (yang sedang memegang kunci hub), jadi hanya antre
pub fn on_chat(m: &Value) {
    if m["kind"] == "chat" && m["history"] != true && m["text"].as_str().is_some_and(|t| t.trim_start().starts_with('!')) {
        if let Some(tx) = CHAT.get() { let _ = tx.send(m.clone()); }
    }
}
pub fn start(app: Arc<App>) {
    let (tx, rx) = mpsc::channel();
    let _ = CHAT.set(tx);
    thread::spawn(move || for m in rx { app.song_chat(m) });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn antrean() {
        assert_eq!(seconds("PT1H2M3S"), 3723);
        assert_eq!(video_id("https://youtu.be/abcdefghijk").unwrap(), "abcdefghijk");
        let mut s = defaults();
        let song = json!({"video":"a","title":"t","by":"Budi","platform":"tt"});
        add(&mut s, song.clone(), false).unwrap();
        assert_eq!(s["now"]["video"], "a");
        assert!(add(&mut s, song, false).is_err()); // dobel
    }
}
