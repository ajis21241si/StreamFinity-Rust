//! Port instagram.js: memakai sesi login pengguna sendiri; kata sandi tidak pernah dibaca aplikasi
use crate::App;
use regex::Regex;
use reqwest::blocking::Client;
use serde_json::{json, Value};
use std::{path::Path, process::{Command, Stdio}, sync::{atomic::Ordering::SeqCst, Arc}, thread, time::Duration};

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";

pub fn parse_user(input: &str) -> Result<String, String> {
    let s = input.trim();
    let link = Regex::new(r"(?i)instagram\.com/([\w.]+)").unwrap().captures(s).map(|c| c[1].to_string())
        .filter(|u| { let after = s.to_lowercase().contains(&format!("{}/", u.to_lowercase())); !(after && ["p", "reel", "reels", "stories", "explore", "accounts", "live"].contains(&u.to_lowercase().as_str())) });
    link.or_else(|| Regex::new(r"^@?([\w.]+)$").unwrap().captures(s).map(|c| c[1].to_string()))
        .map(|u| u.to_lowercase()).ok_or("Link atau username Instagram tidak dikenali".into())
}

/// Proses terpisah (--ig-login): jendela login resmi, lalu cetak cookie sesi ke stdout
#[cfg(windows)]
pub fn login_window(profile: &Path) -> ! {
    use tao::{event::{Event, StartCause, WindowEvent}, event_loop::{ControlFlow, EventLoop}, window::WindowBuilder};
    let lp = EventLoop::new();
    let win = WindowBuilder::new().with_title("Login Instagram").with_inner_size(tao::dpi::LogicalSize::new(460.0, 700.0)).with_visible(false).build(&lp).expect("jendela");
    let mut ctx = wry::WebContext::new(Some(profile.to_path_buf()));
    let view = wry::WebViewBuilder::with_web_context(&mut ctx).with_url("https://www.instagram.com/accounts/login/")
        .with_new_window_req_handler(|_| false).build(&win).expect("WebView2");
    let mut checks = 0;
    lp.run(move |event, _, flow| {
        *flow = ControlFlow::WaitUntil(std::time::Instant::now() + Duration::from_secs(1));
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => std::process::exit(1),
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                let jar = view.cookies_for_url("https://www.instagram.com").unwrap_or_default();
                if jar.iter().any(|c| c.name() == "sessionid" && !c.value().is_empty()) {
                    println!("{}", jar.iter().map(|c| format!("{}={}", c.name(), c.value())).collect::<Vec<_>>().join("; "));
                    std::process::exit(0);
                }
                checks += 1;
                if checks == 2 { win.set_visible(true) }
            }
            _ => {}
        }
    })
}
#[cfg(not(windows))]
pub fn login_window(_: &Path) -> ! { std::process::exit(1) }

struct Fail { msg: String, fatal: bool, limited: bool }
impl From<String> for Fail { fn from(msg: String) -> Self { Fail { msg, fatal: false, limited: false } } }
struct Api { c: Client, cookie: String, profile: std::path::PathBuf }
impl Api {
    fn get(&self, path: &str) -> Result<Value, Fail> {
        let r = self.c.get(format!("https://www.instagram.com/api/v1/{path}")).header("user-agent", UA).header("cookie", &self.cookie)
            .header("x-ig-app-id", "936619743392459").header("x-requested-with", "XMLHttpRequest").send().map_err(|e| e.to_string())?;
        let status = r.status().as_u16();
        let j: Option<Value> = r.json().ok();
        let message = j.as_ref().and_then(|j| j["message"].as_str()).unwrap_or("").to_string();
        if status == 401 || message == "login_required" {
            let _ = std::fs::remove_dir_all(&self.profile);
            return Err(Fail { msg: "Sesi Instagram habis. Klik Connect lagi untuk login".into(), fatal: true, limited: false });
        }
        match j {
            Some(j) if (200..300).contains(&status) => Ok(j),
            j => Err(Fail { msg: format!("Instagram menjawab {status}{}", if message.is_empty() { String::new() } else { format!(" ({message})") }), fatal: false,
                limited: status == 429 || message == "feedback_required" || j.is_some_and(|j| j["spam"] == true) }),
        }
    }
}
fn id(v: &Value) -> String { v.as_str().map(String::from).unwrap_or_else(|| if v.is_null() { String::new() } else { v.to_string() }) }

impl App {
    fn ig_status(&self, text: &str, connected: bool, busy: bool) {
        *self.ig.lock().unwrap() = (text.into(), connected, busy);
        self.emit("status", json!({"platform":"ig","text":text,"connected":connected,"busy":busy}));
    }
    fn ig_stats(&self, mut v: Value) { v["platform"] = "ig".into(); self.emit("stats", v) }
    fn ig_run(self: &Arc<Self>, input: &str, gen: u64) -> Result<(), Fail> {
        let live = || self.ig_gen.load(SeqCst) == gen;
        let name = parse_user(input)?;
        let profile = self.data.join("ig-profile");
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut child = Command::new(exe).arg("--ig-login").arg(&profile).stdout(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        // dibatalkan pengguna: tutup jendela login
        while child.try_wait().map_err(|e| e.to_string())?.is_none() {
            if !live() { let _ = child.kill(); return Ok(()) }
            thread::sleep(Duration::from_millis(300));
        }
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        let cookie = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !out.status.success() || cookie.is_empty() { return Err("Jendela login Instagram ditutup sebelum selesai".to_string().into()) }
        let api = Arc::new(Api { c: Client::builder().timeout(Duration::from_secs(15)).build().map_err(|e| e.to_string())?, cookie, profile });
        let user = api.get(&format!("users/web_profile_info/?username={name}"))?["data"]["user"].clone();
        if user.is_null() { return Err("akun tidak ditemukan".to_string().into()) }
        let uid = id(&user["id"]);
        let mut bid = match api.get(&format!("live/web_info/?target_user_id={uid}")) { Ok(w) => id(&w["id"]), Err(e) if e.fatal || e.limited => return Err(e), Err(_) => String::new() };
        if bid.is_empty() { bid = id(&api.get(&format!("feed/user/{uid}/story/"))?["broadcast"]["id"]) }
        if bid.is_empty() { return Err("akun tidak sedang live".to_string().into()) }
        if !live() { return Ok(()) }
        self.ig_status("", true, false);
        let followers = |u: &Value| if let Some(n) = u["edge_followed_by"]["count"].as_i64() { self.ig_stats(json!({"followers": n})) };
        followers(&user);
        let (mut since, mut tick, mut errors) = (0i64, 0u32, 0);
        while live() {
            let mut wait = 2;
            match api.get(&format!("live/{bid}/get_comment/?last_comment_ts={since}")) {
                Ok(c) => {
                    if !live() { break }
                    let old = since == 0; // komentar lama saat baru terhubung
                    let mut list: Vec<&Value> = ["system_comments", "comments"].iter().flat_map(|k| c[*k].as_array().into_iter().flatten()).collect();
                    list.sort_by_key(|m| m["created_at"].as_i64());
                    for m in list {
                        since = since.max(m["created_at"].as_i64().unwrap_or(0));
                        let text = m["text"].as_str().unwrap_or("");
                        if !text.is_empty() {
                            self.emit("chat", json!({"platform":"ig","kind":"chat","id":id(&m["pk"]),"name":m["user"]["username"].as_str().unwrap_or("Penonton"),"avatar":m["user"]["profile_pic_url"].as_str().unwrap_or(""),"text":text,"level":0,"avatar":m["user"]["profile_pic_url"],"history":old}));
                        }
                    }
                    if errors > 0 { self.ig_status("", true, false) }
                    errors = 0;
                }
                Err(e) => {
                    if !live() { break }
                    errors += 1;
                    if e.fatal || errors >= 10 { self.ig_gen.fetch_add(1, SeqCst); self.ig_status(&format!("Terputus: {}", e.msg), false, false); break }
                    wait = if e.limited { 60 } else { 5 };
                    self.ig_status(if e.limited { "Instagram membatasi permintaan, mencoba lagi 1 menit\u{2026}" } else { "Komentar tertunda, mencoba lagi\u{2026}" }, true, false);
                }
            }
            // statistik tidak menghambat komentar
            if tick % 3 == 0 && errors == 0 {
                let (app, api, bid, name) = (self.clone(), api.clone(), bid.clone(), name.clone());
                let profile_too = tick > 0 && tick % 30 == 0;
                thread::spawn(move || {
                    let live = || app.ig_gen.load(SeqCst) == gen;
                    if let Ok(i) = api.get(&format!("live/{bid}/info/")) {
                        if !live() { return }
                        for (from, to) in [("viewer_count", "viewers"), ("total_unique_viewer_count", "total")] {
                            if let Some(n) = i[from].as_f64() { let mut v = json!({}); v[to] = (n.round() as i64).into(); app.ig_stats(v) }
                        }
                        let s = i["broadcast_status"].as_str().unwrap_or("");
                        if ["stopped", "hard_stop", "post_live"].iter().any(|x| s.contains(x)) { app.ig_gen.fetch_add(1, SeqCst); return app.ig_status("Live berakhir", false, false) }
                    }
                    if let Ok(l) = api.get(&format!("live/{bid}/get_like_count/?like_ts=0")) { if live() && !l["likes"].is_null() { app.ig_stats(json!({"likes": l["likes"]})) } }
                    if profile_too { if let Ok(j) = api.get(&format!("users/web_profile_info/?username={name}")) { if let Some(n) = j["data"]["user"]["edge_followed_by"]["count"].as_i64() { if live() { app.ig_stats(json!({"followers": n})) } } } }
                });
            }
            tick += 1;
            thread::sleep(Duration::from_secs(wait));
        }
        Ok(())
    }
    /// input kosong = putuskan
    pub fn ig_connect(self: &Arc<Self>, input: String) {
        let gen = self.ig_gen.fetch_add(1, SeqCst) + 1;
        {
            let mut h = self.hub.lock().unwrap();
            h.log.retain(|m| m["platform"] != "ig");
            h.seen.retain(|k| !k.starts_with("ig:"));
            h.stats.remove("ig");
            h.all(crate::ev("reset", &json!({"platform":"ig"})));
        }
        if input.is_empty() { return self.ig_status("", false, false) }
        self.ig_status("Menghubungkan ke Instagram\u{2026}", false, true);
        let app = self.clone();
        thread::spawn(move || if let Err(e) = app.ig_run(&input, gen) { if app.ig_gen.load(SeqCst) == gen { app.ig_status(&format!("Gagal: {}", e.msg), false, false) } });
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn username() {
        assert_eq!(super::parse_user("@Budi.ku").unwrap(), "budi.ku");
        assert_eq!(super::parse_user("https://instagram.com/Abc?x=1").unwrap(), "abc");
        assert!(super::parse_user("https://instagram.com/p/xyz").is_err());
    }
}
