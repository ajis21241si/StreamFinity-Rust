//! Port act() dan lB(): jalankan interaksi, plus data halaman utama
use crate::{trigger, App};
use serde_json::{json, Value};
use std::{fs, io::{BufRead, BufReader, Write}, process::{Child, ChildStdin, ChildStdout, Command, Stdio}, sync::Arc, thread, time::{SystemTime, UNIX_EPOCH}};

pub type Keys = Option<(Child, ChildStdin, BufReader<ChildStdout>)>;
fn read_json(p: std::path::PathBuf) -> Option<Value> { fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()) }
fn text(v: &Value) -> String { v.as_str().map_or_else(|| if v.is_null() { String::new() } else { v.to_string() }, String::from) }
/// Ganti {nama} dengan isi kejadian
fn fill(t: &str, f: impl Fn(&str) -> Option<String>) -> String {
    let mut parts = t.split('{');
    let mut out = parts.next().unwrap_or("").to_string();
    for p in parts {
        match p.split_once('}') {
            Some((k, rest)) if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => { out += &f(k).unwrap_or(format!("{{{k}}}")); out += rest }
            _ => { out.push('{'); out += p }
        }
    }
    out
}
impl App {
    fn write_log(&self, m: &str) {
        let file = self.data.join("streamfinity-rust.log");
        if fs::metadata(&file).is_ok_and(|x| x.len() > 1_000_000) { let _ = fs::rename(&file, self.data.join("streamfinity-rust.lama.log")); }
        let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(file) { let _ = writeln!(f, "{t} {m}"); }
    }
    pub fn note_status(&self, platform: &str, v: &Value) {
        let t = v["text"].as_str().unwrap_or("");
        if !t.is_empty() { self.write_log(&format!("[{platform}] {t}")) }
    }
    pub fn log(&self, m: &str) {
        self.write_log(m); self.hub.lock().unwrap().to_screen(0, &json!({"log": m})) }
    pub fn config(&self) -> Value { read_json(self.data.join("config.json")).unwrap_or(json!({"username":"","youtube":"","interactions":[],"activities":[],"queue":{}})) }
    pub fn save_config(&self, c: &Value) -> std::io::Result<()> {
        let tmp = self.data.join("config.json.tmp");
        fs::write(&tmp, c.to_string())?;
        fs::rename(tmp, self.data.join("config.json"))
    }
    pub fn state_json(&self, online: Value) -> Value {
        let c = self.config();
        let (ig_text, ig_on, ig_busy) = self.ig.lock().unwrap().clone();
        let ig = json!({"text":ig_text,"connected":ig_on,"busy":ig_busy});
        let (status, connected, busy) = self.tt.lock().unwrap().clone();
        let (yt_text, yt_on, yt_busy) = self.yt.lock().unwrap().clone();
        let yt = json!({"text":yt_text,"connected":yt_on,"busy":yt_busy});
        let status = if status.is_empty() && !connected { "Belum terhubung".to_string() } else { status };
        json!({"user":c["username"],"ytUser":c["youtube"],"igUser":c["instagram"],"ig":ig,"yt":yt,"status":status,"connected":connected,"busy":busy,"online":online})
    }
    pub fn gift_list(&self) -> Vec<Value> {
        let mut gifts: Vec<Value> = vec![];
        for p in [self.root.join("gifts-default.json"), self.data.join("gifts.json")] {
            for g in read_json(p).and_then(|v| v.as_array().cloned()).unwrap_or_default() {
                match gifts.iter_mut().find(|x| text(&x["id"]) == text(&g["id"])) { Some(x) => *x = g, None => gifts.push(g) }
            }
        }
        gifts.sort_by_key(|g| (g["coins"].as_i64(), text(&g["name"]).to_lowercase()));
        gifts
    }
    pub fn data_json(&self) -> Value {
        let gifts = self.gift_list();
        let yt = crate::youtube::Catalog::load(self).list();
        let mut sfx: Vec<String> = fs::read_dir(self.root.join("sfx")).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
        sfx.sort();
        let sfx: Vec<Value> = sfx.iter().filter_map(|f| Some(json!({"file":f,"name":f.strip_prefix("sfx-")?.strip_suffix(".mp3")?}))).collect();
        let online = self.hub.lock().unwrap().online();
        json!({"config":self.config(),"gifts":gifts,"ytGifts":yt,"sfx":sfx,"piper":crate::tts::piper_ready(&self.data),"state":self.state_json(online)})
    }
    pub fn press(&self, keys: &Value) -> Result<String, String> {
        let lines = trigger::parse_keys(&text(&keys["text"]))?;
        let mut guard = self.keys.lock().unwrap();
        if guard.is_none() {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name(if cfg!(windows) { "keys.exe" } else { "keys" });
            let mut cmd = Command::new(exe);
            #[cfg(windows)]
            std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
            let mut ch = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|e| format!("keys.exe: {e}"))?;
            let (i, o) = (ch.stdin.take().unwrap(), BufReader::new(ch.stdout.take().unwrap()));
            *guard = Some((ch, i, o));
        }
        let (_, i, o) = guard.as_mut().unwrap();
        let mut title = String::new();
        for _ in 0..keys["repeat"].as_u64().unwrap_or(1).clamp(1, 50) {
            for l in &lines {
                let mut r = String::new();
                if writeln!(i, "{l}").is_err() || o.read_line(&mut r).unwrap_or(0) == 0 { *guard = None; return Err("keys.exe berhenti".into()) }
                match r.trim_end().split_once('|') { Some(("ok", t)) => if !t.is_empty() { title = t.into() }, Some((_, e)) => return Err(e.into()), None => return Err(r) }
            }
        }
        Ok(title)
    }
    pub fn run(&self, id: &Value, ev: &Value) -> Result<String, String> {
        let c = self.config();
        let it = c["interactions"].as_array().and_then(|a| a.iter().find(|x| &x["id"] == id)).ok_or("Interaksi tidak ditemukan, simpan dulu")?;
        let has = |k: &str| !matches!(&it[k], Value::Null | Value::Bool(false)) && it[k] != "";
        let keys = !text(&it["keys"]["text"]).is_empty();
        let early = keys && has("keyAudio") && has("audio");
        let play = has("image") || has("video") || (has("audio") && !early) || has("alert") || has("tts");
        let screen = it["screen"].as_i64().or_else(|| it["screen"].as_str()?.parse().ok()).filter(|x| *x != 0).unwrap_or(1);
        let mut offline = false;
        if play {
            let mut p = it.clone();
            if early { p["audio"] = "".into() }
            p["prio"] = (ev["gift"] == true).into();
            p["alert"] = fill(&text(&it["alert"]), |k| ev.get(k).map(text)).into();
            p["tts"] = fill(&text(&it["tts"]), |k| {
                let mut v = trigger::speakable(&ev.get(k).map(text).unwrap_or_default());
                if v.is_empty() && k == "nickname" { v = trigger::speakable(&text(&ev["username"])); if v.is_empty() { v = "penonton".into() } }
                Some(v)
            }).into();
            p["user"] = ev["nickname"].clone();
            let max = c["queue"][screen.to_string()].as_i64().filter(|x| *x != 0).unwrap_or(10);
            let mut h = self.hub.lock().unwrap();
            offline = !h.screens.iter().any(|s| s.1 == screen);
            h.to_screen(screen, &json!({"play":p,"max":max}));
        }
        if early { self.hub.lock().unwrap().to_screen(0, &json!({"sound":it["audio"],"volume":it["volume"]})) }
        let title = if keys { Some(self.press(&it["keys"])?) } else { None };
        if offline { return Err(format!("Screen {screen} offline: pasang link overlay-nya dulu{}", if keys { " (tombol sudah ditekan)" } else { "" })) }
        Ok(title.map_or("Berhasil dijalankan".into(), |t| format!("Berhasil. Tombol dikirim ke jendela: {}", if t.is_empty() { "(tanpa judul)".into() } else { t })))
    }
    pub fn act(self: &Arc<Self>, a: &Value, mut ev: Value, count: u64, once: bool) {
        ev["gift"] = matches!(a["trigger"].as_str(), Some("gift" | "coin" | "ytgift" | "ytjewel")).into();
        let mut ids = a["actions"].as_array().cloned().unwrap_or_default();
        if let Some(r) = a["random"].as_array().filter(|r| !r.is_empty()) {
            let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.subsec_nanos() as usize / 100);
            ids.push(r[t % r.len()].clone());
        }
        if ids.is_empty() { self.log("GAGAL: aktivitas cocok, tetapi belum dihubungkan ke interaksi mana pun (edit aktivitas, centang aksinya)") }
        for id in ids {
            let c = self.config();
            let Some(it) = c["interactions"].as_array().and_then(|l| l.iter().find(|x| x["id"] == id)).cloned() else { self.log("GAGAL: interaksi yang dipilih di aktivitas sudah dihapus. Edit aktivitas, pilih ulang."); continue };
            let times = if it["combo"] == true { count.min(200) } else { once as u64 };
            for n in 0..times {
                let (app, id, ev, name) = (self.clone(), id.clone(), ev.clone(), text(&it["name"]));
                thread::spawn(move || match app.run(&id, &ev) { Ok(m) => if n == 0 { app.log(&format!("{name}: {m}")) }, Err(e) => app.log(&format!("GAGAL {name}: {e}")) });
            }
        }
    }
    /// match = data pencocokan, who = isi {nickname} dkk
    pub fn event_with(self: &Arc<Self>, m: Value, who: Value, count: u64, once: bool) {
        let acts = self.config()["activities"].as_array().cloned().unwrap_or_default();
        let hit = trigger::matches(&acts, &m, crate::youtube::Catalog::load(self).alias());
        if hit.is_empty() && once { self.log(&format!("Tidak jalan untuk {}: {}", text(&who["nickname"]), trigger::why(&acts, &m))) }
        for a in hit { self.act(a, who.clone(), count, once) }
    }
}
