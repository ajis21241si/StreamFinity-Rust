//! Port bindTikTok, q8, rce dan pemicu TikTok
use crate::App;
use serde_json::{json, Value};
use std::{collections::HashMap, sync::{atomic::Ordering::SeqCst, Arc}, time::Duration};
use tiktok_live_connector::{Event, TikTokLiveConnection};

fn s(v: &Value) -> String { v.as_str().map_or_else(|| if v.is_null() { String::new() } else { v.to_string() }, String::from) }
fn num(v: &Value) -> i64 { v.as_i64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(0) }
fn first(v: &[&Value]) -> String { v.iter().map(|x| s(x)).find(|x| !x.is_empty() && x != "0").unwrap_or_default() }

#[derive(Default)]
pub struct Session { combos: HashMap<String, i64>, taps: HashMap<String, i64> }

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";
/// Angka dari room/info maupun api-live; nol tidak pernah ditampilkan
fn read_stats(d: &Value) -> serde_json::Map<String, Value> {
    let live = if d["liveRoom"]["liveRoomStats"].is_null() { &d["liveRoomStats"] } else { &d["liveRoom"]["liveRoomStats"] };
    let pick = |v: &[&Value]| v.iter().map(|x| num(x)).find(|n| *n > 0);
    [("viewers", pick(&[&d["user_count"], &live["userCount"]])), ("likes", pick(&[&d["like_count"], &d["stats"]["like_count"], &live["likeCount"]])),
     ("total", pick(&[&d["stats"]["total_user"], &live["enterCount"]])), ("followers", pick(&[&d["owner"]["follow_info"]["follower_count"], &d["stats"]["followerCount"]]))]
        .into_iter().filter_map(|(k, v)| Some((k.to_string(), v?.into()))).collect()
}
async fn get_json(url: &str, query: &[(&str, &str)]) -> Result<Value, String> {
    let c = reqwest::Client::builder().timeout(Duration::from_secs(15)).build().map_err(|e| e.to_string())?;
    let r = c.get(url).query(query).header("user-agent", UA).send().await.map_err(|e| e.to_string())?;
    let code = r.status();
    r.json().await.map_err(|_| format!("balasan bukan data (kode {})", code.as_u16()))
}
impl App {
    /// statistik langsung saat connect, lalu tiap 20 detik
    async fn tt_stats(self: Arc<Self>, name: String, conn: Arc<TikTokLiveConnection>, gen: u64) {
        let mut got = std::collections::HashSet::new();
        let mut round = 0u64;
        while self.gen.load(SeqCst) == gen {
            round += 1;
            let mut all = vec![];
            match get_json("https://www.tiktok.com/api-live/user/room/", &[("aid", "1988"), ("uniqueId", &name), ("sourceType", "54")]).await {
                Ok(j) => all.push(j["data"].clone()), Err(e) => eprintln!("TikTok statistik: {e}"),
            }
            if let Ok(j) = conn.fetch_room_info(None).await {
                let v = serde_json::to_value(&j).unwrap_or_default();
                all.push(if v["data"].is_null() { v } else { v["data"].clone() });
            }
            for d in all {
                let mut st = read_stats(&d);
                if round > 4 { st.remove("viewers"); }
                if st.is_empty() || self.gen.load(SeqCst) != gen { continue }
                got.extend(st.keys().cloned());
                st.insert("platform".into(), "tt".into());
                self.emit("stats", st.into());
            }
            tokio::time::sleep(Duration::from_millis(if round < 5 && got.len() < 4 { 700 * round } else { 20000 })).await;
        }
    }
    /// daftar gift terbaru digabung ke gifts.json
    pub(crate) async fn tt_gift_list(self: Arc<Self>, conn: Option<Arc<TikTokLiveConnection>>) {
        let room = conn.map(|c| c.room_id()).unwrap_or_default();
        let mut query = vec![("aid", "1988"), ("app_language", "id-ID"), ("device_platform", "web")];
        if !room.is_empty() { query.push(("room_id", &room)) }
        let got = get_json("https://webcast.tiktok.com/webcast/gift/list/", &query).await;
        let j = match got { Ok(j) => j, Err(e) => return self.log(&format!("Daftar gift terbaru gagal dimuat: {e}")) };
        let file = self.data.join("gifts.json");
        let mut list: Vec<Value> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        for g in [&j["data"]["gifts"], &j["gifts"], &j].iter().find_map(|x| x.as_array()).into_iter().flatten() {
            let item = json!({"id":s(&g["id"]),"name":g["name"],"coins":g["diamond_count"],"type":g["type"],"icon":first(&[&g["image"]["url_list"][0], &g["icon"]["url_list"][0]])});
            match list.iter_mut().find(|x| x["id"] == item["id"]) { Some(x) => *x = item, None => list.push(item) }
        }
        let _ = std::fs::write(file, Value::from(list).to_string());
    }
    /// koneksi kedua khusus komentar; pesan kembar disaring lewat id di emit
    async fn tt_backup(self: Arc<Self>, name: String, gen: u64) {
        let mut fails = 0u32;
        let live = || self.gen.load(SeqCst) == gen;
        while live() {
            let options = tiktok_live_connector::ConnectionOptions { fetch_room_info_on_connect: false, ..Default::default() };
            if let Ok(conn) = TikTokLiveConnection::with_options(&name, options) {
                let mut events = conn.subscribe();
                match conn.connect().await {
                    Ok(_) => {
                        fails = 0;
                        while live() {
                            match tokio::time::timeout(Duration::from_secs(1), events.recv()).await {
                                Err(_) => continue,
                                Ok(Some(Event::Chat(m))) => if let Ok(v) = serde_json::to_value(&*m) {
                                    let r = chat("chat", &v);
                                    if !r["id"].as_str().is_none_or(|i| i.is_empty() || i == "0") { self.emit("chat", r) }
                                },
                                Ok(None) | Ok(Some(Event::Disconnected(_))) => break,
                                _ => {}
                            }
                        }
                        let _ = conn.disconnect().await;
                    }
                    Err(e) => eprintln!("TikTok cadangan: {e}"),
                }
            }
            if live() { tokio::time::sleep(Duration::from_millis((2000u64 << fails.min(5)).min(60000))).await; fails += 1; }
        }
    }
}
/// cari data orang di mana pun letaknya (share / posting ulang kadang tidak menaruhnya di "user")
fn find_user(v: &Value) -> Option<&Value> {
    let named = |k: &str| v[k].as_str().is_some_and(|x| !x.is_empty());
    if named("nickname") || named("displayId") { return Some(v) }
    match v {
        Value::Object(o) => o.values().find_map(find_user),
        Value::Array(a) => a.iter().find_map(find_user),
        _ => None,
    }
}
fn chat(kind: &str, m: &Value) -> Value {
    let u = find_user(&m["user"]).or_else(|| if kind == "share" { find_user(&m["common"]["displayText"]) } else { None }).unwrap_or(&m["user"]);
    let name = first(&[&u["nickname"], &u["displayId"]]);
    let mut r = json!({"platform":"tt","kind":kind,"id":s(&m["common"]["msgId"]),"name":if name.is_empty() { "Penonton".into() } else { name },
        "avatar":first(&[&u["avatarThumb"]["urlList"][0], &u["avatarMedium"]["urlList"][0], &u["avatarLarge"]["urlList"][0]]),"text":"","level":num(&u["fansClub"]["data"]["level"])});
    let who = &m["userIdentity"];
    let mut roles = vec![];
    if who["isFollowerOfAnchor"] == true || num(&u["followInfo"]["followStatus"]) > 0 { roles.push("follower") }
    if who["isSubscriberOfAnchor"] == true || u["isSubscribe"] == true { roles.push("subscriber") }
    if who["isModeratorOfAnchor"] == true { roles.push("moderator") }
    if who["isAnchor"] == true { roles.push("broadcaster") }
    r["roles"] = json!(roles);
    r["user"] = s(&u["displayId"]).into();
    let text = match kind { "member" => "bergabung", "follow" => "mulai mengikuti", "share" if format!("{}{}", m["common"]["displayText"]["key"], m["common"]["displayText"]["displayType"]).to_lowercase().contains("repost") => "memposting ulang LIVE", "share" => "membagikan LIVE", "sub" => "berlangganan (membership)", _ => "" };
    r["text"] = text.into();
    if kind == "chat" {
        r["text"] = m["content"].clone();
        if let Some(em) = m["emotes"].as_array().filter(|e| !e.is_empty()) {
            let c: Vec<char> = s(&m["content"]).chars().collect();
            let mut em: Vec<&Value> = em.iter().collect();
            em.sort_by_key(|e| num(&e["index"]));
            let (mut parts, mut i) = (vec![], 0);
            for e in em {
                let at = (num(&e["index"]).max(0) as usize).clamp(i, c.len());
                parts.push(json!(c[i..at].iter().collect::<String>()));
                parts.push(json!({"img":e["emote"]["image"]["urlList"][0],"alt":"emot"}));
                i = at;
            }
            parts.push(json!(c[i..].iter().collect::<String>()));
            r["parts"] = parts.into();
        }
    }
    if kind == "emote" {
        r["kind"] = "chat".into();
        r["sticker"] = true.into();
        r["parts"] = m["emoteList"].as_array().into_iter().flatten().map(|e| json!({"img":e["image"]["urlList"][0],"alt":"[stiker]"})).collect();
    }
    r
}

impl App {
    pub fn handle_tt(self: &Arc<Self>, st: &mut Session, kind: &str, m: &Value) {
        let u = &m["user"];
        let base = chat(kind, m);
        let (nick, user) = (s(&base["name"]), first(&[&u["displayId"], &u["idStr"]]));
        let id = &m["userIdentity"];
        let follower = id["isFollowerOfAnchor"] == true || num(&u["followInfo"]["followStatus"]) > 0;
        let subscriber = id["isSubscriberOfAnchor"] == true || u["isSubscribe"] == true;
        match kind {
            "roomUser" => {
                let mut v = json!({"platform":"tt","viewers":num(&m["total"])});
                if num(&m["totalUser"]) > 0 { v["total"] = num(&m["totalUser"]).into() }
                self.emit("stats", v)
            }
            "like" => {
                if num(&m["total"]) > 0 { self.emit("stats", json!({"platform":"tt","likes":num(&m["total"])})) }
                let k = num(&m["count"]).max(1);
                let conf = self.config();
                for a in conf["activities"].as_array().into_iter().flatten() {
                    let who = s(&a["who"]);
                    let ok = matches!(who.as_str(), "" | "all") || (who == "follower" && follower) || (who == "subscriber" && subscriber) || (who == "both" && (follower || subscriber));
                    if a["enabled"] != true || a["trigger"] != "like" || !ok { continue }
                    let every = num(&a["every"]).max(1);
                    let t = st.taps.entry(format!("{}|{user}", s(&a["id"]))).or_insert(0);
                    let total = *t + k;
                    *t = total % every;
                    if total >= every {
                        self.log(&format!("{nick} tap-tap ({k} like)"));
                        self.act(a, json!({"nickname":nick,"username":user,"giftname":"","coins":0,"repeatcount":k,"avatar":base["avatar"]}), 1, true);
                    }
                }
            }
            "gift" => {
                let g = &m["gift"];
                let g = if g.is_null() { &m["extendedGiftInfo"] } else { g };
                let gid = s(&m["giftId"]);
                let gname = first(&[&g["name"], &m["extendedGiftInfo"]["name"], &m["giftId"]]);
                let (coin, y) = (num(&g["diamondCount"]).max(num(&m["extendedGiftInfo"]["diamond_count"])), num(&m["repeatCount"]).max(1));
                let streak = num(&g["type"]) == 1;
                let end = !streak || num(&m["repeatEnd"]) != 0;
                let key = format!("{user}|{gid}|{}", s(&m["groupId"]));
                let once = !st.combos.contains_key(&key);
                let add = (y - st.combos.get(&key).copied().unwrap_or(0)).max(0);
                if end { st.combos.remove(&key); } else { st.combos.insert(key, y); }
                let same: Vec<Value> = self.gift_list().iter().filter(|w| s(&w["name"]) == gname).map(|w| w["id"].clone()).collect();
                let image = first(&[&g["image"]["urlList"][0], &g["icon"]["urlList"][0]]);
                let who = json!({"nickname":nick,"username":user,"giftname":gname,"coins":coin * y,"repeatcount":y,"avatar":base["avatar"],"gifticon":image});
                if end {
                    let mut r = base.clone();
                    r["text"] = format!("mengirim {gname} x{y} ({} koin)", coin * y).into();
                    r["image"] = image.into();
                    r["user"] = user.clone().into();
                    r["gift"] = json!({"name":gname,"count":y,"coins":coin * y});
                    self.emit("chat", r);
                    self.log(&format!("{nick} kirim {gname} x{y} ({} koin)", coin * y));
                }
                self.event_with(json!({"type":"gift","giftId":gid,"coins":coin,"same":same,"follower":follower,"subscriber":subscriber}), who, add as u64, once);
            }
            _ => {
                self.emit("chat", base.clone());
                if kind == "follow" {
                    if num(&m["followCount"]) > 0 { self.emit("stats", json!({"platform":"tt","followers":num(&m["followCount"])})) }
                    self.log(&format!("{nick} follow"));
                    self.event_with(json!({"type":"follow","follower":true,"subscriber":subscriber}), json!({"nickname":nick,"username":user,"avatar":base["avatar"]}), 1, true);
                }
            }
        }
    }
    fn tt_status(&self, text: &str, connected: bool, busy: bool) {
        *self.tt.lock().unwrap() = (text.into(), connected, busy);
        self.emit("status", json!({"platform":"tt","text":text,"connected":connected,"busy":busy}));
    }
    pub fn tt_disconnect(&self) {
        self.gen.fetch_add(1, SeqCst);
        self.tt_status("", false, false);
    }
    pub fn tt_connect(self: &Arc<Self>, name: String) {
        let gen = self.gen.fetch_add(1, SeqCst) + 1;
        let app = self.clone();
        self.rt.spawn(async move {
            let live = || app.gen.load(SeqCst) == gen;
            let mut st = Session::default();
            let mut fails = 0;
            let mut extras = false;
            let options = tiktok_live_connector::ConnectionOptions { ws_connect_timeout: Duration::from_secs(8), ..Default::default() };
            let mut conn = match TikTokLiveConnection::with_options(&name, options.clone()) { Ok(c) => Arc::new(c), Err(e) => return app.tt_status(&format!("Gagal: {e}"), false, false) };
            let mut start = std::time::Instant::now();
            app.tt_status("Menghubungkan ke TikTok\u{2026}", false, true);
            while live() {
                let mut events = conn.subscribe();
                // jangan menunggu lama pada satu percobaan yang macet
                let tried = tokio::time::timeout(Duration::from_secs(15), conn.connect()).await;
                if let Some(e) = match tried { Ok(r) => r.err().map(|e| e.to_string()), Err(_) => Some("waktu habis".into()) } {
                    if !live() { break }
                    let msg = e;
                    app.log(&format!("[TikTok] percobaan gagal ({:.1} detik): {msg}", start.elapsed().as_secs_f32()));
                    if msg.to_lowercase().contains("offline") { return app.tt_status("Gagal: akun tidak sedang live atau username salah", false, false) }
                    fails += 1;
                    if fails == 2 { if let Ok(c) = TikTokLiveConnection::with_options(&name, options.clone()) { conn = Arc::new(c) } }
                    if fails >= 3 { return app.tt_status(&format!("Gagal terhubung: {msg}. Coba ganti jaringan (hotspot/VPN) atau tunggu beberapa menit."), false, false) }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    app.tt_status(&format!("Menghubungkan ke TikTok\u{2026} (percobaan {})", fails + 1), false, true);
                    continue;
                }
                // sambungan lama yang baru selesai setelah pengguna menekan Connect lagi
                if !live() { let _ = conn.disconnect().await; break }
                fails = 0;
                app.tt_status("", true, false);
                app.log(&format!("[TikTok] terhubung dalam {:.1} detik", start.elapsed().as_secs_f32()));
                start = std::time::Instant::now();
                if !extras {
                    extras = true;
                    tokio::spawn(app.clone().tt_stats(name.clone(), conn.clone(), gen));
                    tokio::spawn(app.clone().tt_backup(name.clone(), gen));
                    tokio::spawn(app.clone().tt_gift_list(Some(conn.clone())));
                }
                while live() {
                    let ev = match tokio::time::timeout(Duration::from_millis(500), events.recv()).await { Err(_) => continue, Ok(None) => break, Ok(Some(e)) => e };
                    let (kind, v) = match &ev {
                        Event::Chat(m) => ("chat", serde_json::to_value(&**m)),
                        Event::Member(m) => ("member", serde_json::to_value(&**m)),
                        Event::Follow(m) => ("follow", serde_json::to_value(&**m)),
                        Event::Share(m) => ("share", serde_json::to_value(&**m)),
                        Event::Like(m) => ("like", serde_json::to_value(&**m)),
                        Event::RoomUser(m) => ("roomUser", serde_json::to_value(&**m)),
                        Event::Emote(m) => ("emote", serde_json::to_value(&**m)),
                        Event::SubNotify(m) => ("sub", serde_json::to_value(&**m)),
                        Event::Gift(g) => ("gift", serde_json::to_value(g)),
                        Event::StreamEnd(_) => return app.tt_status("Live berakhir", false, false),
                        Event::Disconnected(_) => break,
                        _ => continue,
                    };
                    if let Ok(v) = v { app.handle_tt(&mut st, kind, &v) }
                }
                let _ = conn.disconnect().await;
                if let Ok(c) = TikTokLiveConnection::with_options(&name, options.clone()) { conn = Arc::new(c) }
                if live() { app.tt_status("Terputus, mencoba lagi\u{2026}", true, true); tokio::time::sleep(Duration::from_secs(2)).await; }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn emote_disisipkan() {
        let r = chat("chat", &json!({"content":"ab","emotes":[{"index":1,"emote":{"image":{"urlList":["u"]}}}],"user":{"nickname":"N"}}));
        assert_eq!(r["parts"], json!(["a",{"img":"u","alt":"emot"},"b"]));
        assert_eq!(r["name"], "N");
    }
}
