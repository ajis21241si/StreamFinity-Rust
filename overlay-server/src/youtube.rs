//! Port YouTube: parser link, chat, statistik (ytstats.js), gift (extra.js)
use crate::App;
use regex::Regex;
use reqwest::blocking::Client;
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet, VecDeque}, fs, sync::{atomic::Ordering::SeqCst, Arc}, thread, time::{Duration, Instant}};

type R<T> = Result<T, String>;
fn e<T: std::fmt::Display>(x: T) -> String { x.to_string() }
fn cap(re: &str, s: &str) -> Option<String> { Regex::new(re).unwrap().captures(s).map(|c| c[1].to_string()) }
/// e.simpleText atau gabungan runs
pub(crate) fn kn(v: &Value) -> String {
    if let Some(s) = v["simpleText"].as_str() { return s.into() }
    v["runs"].as_array().into_iter().flatten().map(|r| r["text"].as_str().or_else(|| if r["emoji"]["isCustomEmoji"] == true { r["emoji"]["shortcuts"][0].as_str() } else { r["emoji"]["emojiId"].as_str() }).unwrap_or("")).collect()
}
fn w8(v: &Value) -> String { v.as_str().or_else(|| v["text"].as_str()).or_else(|| v["content"].as_str()).unwrap_or("").into() }
fn or(a: String, b: String) -> String { if a.is_empty() { b } else { a } }
fn thumb(v: &Value) -> String {
    let u = v["thumbnails"].as_array().or_else(|| v["sources"].as_array()).and_then(|a| a.last()).and_then(|x| x["url"].as_str()).unwrap_or("");
    if u.starts_with("//") { format!("https:{u}") } else { u.into() }
}
pub fn num(s: &str) -> i64 {
    let s = s.replace(',', "");
    let Some(c) = Regex::new(r"(?i)(\d+(?:\.\d+)?)\s*([KMB])?").unwrap().captures(&s) else { return 0 };
    let m = match c.get(2).map(|x| x.as_str().to_lowercase()).as_deref() { Some("k") => 1e3, Some("m") => 1e6, Some("b") => 1e9, _ => 1.0 };
    (c[1].parse::<f64>().unwrap_or(0.0) * m).round() as i64
}
/// (videoId, halaman channel)
pub fn parse_link(input: &str) -> R<(Option<String>, String)> {
    let n = input.trim();
    if let Some(id) = cap(r"(?:[?&]v=|youtu\.be/|youtube\.com/(?:live|shorts)/|studio\.youtube\.com/video/)([\w-]{11})", n) { return Ok((Some(id), String::new())) }
    let r = cap(r"youtube\.com/((?:@|channel/|c/|user/)[^/?#]+)", n).or_else(|| (!n.contains('/')).then(|| format!("@{}", n.trim_start_matches('@').split_whitespace().collect::<String>())));
    r.map(|r| (None, format!("https://www.youtube.com/{r}/live"))).ok_or("Link atau username YouTube tidak dikenali".into())
}
pub fn parse_item(item: &Value) -> Option<Value> {
    let (kind, t) = item.as_object()?.iter().next()?;
    let head = &t["header"]["liveChatSponsorshipsHeaderRenderer"];
    let pick = |k: &str| if t[k].is_null() { &head[k] } else { &t[k] };
    let msg = kn(&t["message"]);
    let mut o = json!({"platform":"yt","kind":"chat","name":or(or(kn(pick("authorName")), w8(&t["authorName"]["content"])), "Penonton".into()),"avatar":thumb(pick("authorPhoto")),"text":msg,"level":0});
    let money = kn(&t["purchaseAmountText"]);
    let roles: Vec<&str> = t["authorBadges"].as_array().into_iter().flatten().filter_map(|b| {
        let b = &b["liveChatAuthorBadgeRenderer"];
        match b["icon"]["iconType"].as_str() { Some("OWNER") => Some("broadcaster"), Some("MODERATOR") => Some("moderator"), _ => (!b["customThumbnail"].is_null()).then_some("member") }
    }).collect();
    o["roles"] = json!(roles);
    match kind.as_str() {
        "liveChatTextMessageRenderer" => {}
        "liveChatPaidMessageRenderer" | "liveChatPaidStickerRenderer" => {
            let sticker = kind.contains("Sticker");
            let what = if sticker { "Super Sticker" } else { "Super Chat" };
            o["money"] = money.clone().into(); o["moneyKind"] = what.into(); o["gid"] = t["id"].clone(); o["kind"] = "gift".into();
            o["text"] = if sticker { format!("{what} {money}") } else { format!("{what} {money} {msg}") }.into();
            if sticker { o["image"] = thumb(&t["sticker"]).into() }
        }
        "liveChatMembershipItemRenderer" => { o["kind"] = "sub".into(); o["text"] = [or(kn(&t["headerPrimaryText"]), kn(&t["headerSubtext"])), msg.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(": ").into() }
        "liveChatSponsorshipsGiftPurchaseAnnouncementRenderer" => { o["kind"] = "sub".into(); o["text"] = or(kn(&head["primaryText"]), "menghadiahkan membership".into()).into() }
        "liveChatSponsorshipsGiftRedemptionAnnouncementRenderer" => o["kind"] = "sub".into(),
        "giftMessageViewModel" => {
            let text = w8(&t["text"]);
            o["gid"] = t["id"].clone(); o["kind"] = "gift".into(); o["image"] = thumb(&t["giftImage"]).into(); o["giftText"] = text.clone().into();
            o["text"] = or(text, "mengirim gift".into()).into();
            o["giftLabel"] = or(w8(&t["giftImageA11yLabel"]), w8(&t["giftImage"]["accessibility"]["accessibilityData"]["label"])).into();
        }
        _ => return None,
    }
    // emoji khusus jadi gambar
    let runs = t["message"]["runs"].as_array().cloned().unwrap_or_default();
    if runs.iter().any(|r| r["emoji"]["isCustomEmoji"] == true) {
        let text = o["text"].as_str().unwrap_or("").to_string();
        let prefix = text.strip_suffix(msg.as_str()).map_or(format!("{text} "), String::from);
        let mut parts = vec![json!(prefix)];
        parts.extend(runs.iter().map(|r| if r["emoji"]["isCustomEmoji"] == true { json!({"img":thumb(&r["emoji"]["image"]),"alt":r["emoji"]["shortcuts"][0].as_str().unwrap_or("")}) } else { json!(r["text"].as_str().or(r["emoji"]["emojiId"].as_str()).unwrap_or("")) }));
        o["parts"] = parts.into();
    }
    Some(o)
}
// ---- daftar gift ----
fn key(s: &str) -> String { s.to_lowercase().trim_end_matches(|c: char| c == '.' || c == '!' || c.is_whitespace()).split_whitespace().collect::<Vec<_>>().join(" ") }
/// "sent X for 10 Jewels" atau "comboed x3 X for 6 Jewels" -> (nama, jumlah, total, combo)
pub fn parse_gift(text: &str, label: &str) -> (String, i64, i64, bool) {
    let mut s = or(text.into(), label.into()).trim().trim_end_matches(['.', '!']).to_string();
    let (mut total, mut count, mut combo) = (0, 1, false);
    if let Some(c) = Regex::new(r"(?i)\s+for\s+([\d,.]+)\s+jewels?$").unwrap().captures(&s) {
        total = c[1].replace([',', '.'], "").parse().unwrap_or(0);
        s.truncate(c.get(0).unwrap().start());
    }
    if let Some(c) = Regex::new(r"(?i)combo(?:ed)?\s+x\s*(\d+)\s+(.+)$").unwrap().captures(&s) {
        count = c[1].parse().unwrap_or(1); combo = true; s = c[2].to_string();
    } else { s = Regex::new(r"(?i)^.*?\b(?:sent|gifted)\s+(?:(?:a|an)\s+)?").unwrap().replace(&s, "").into_owned() }
    let name = or(or(s.trim().into(), label.trim().into()), "Gift".into());
    (name, count, total, combo)
}
pub struct Catalog { base: Vec<Value>, own: Vec<Value>, alias: Vec<(String, String)> }
fn name_of(g: &Value) -> &str { g["name"].as_str().unwrap_or("") }
impl Catalog {
    pub fn load(app: &App) -> Self {
        let read = |p| fs::read(p).ok().and_then(|b| serde_json::from_slice::<Vec<Value>>(&b).ok()).unwrap_or_default();
        let base = read(app.root.join("yt-default.json"));
        let alias = base.iter().filter_map(|g| { let en = key(g["en"].as_str()?); (!en.is_empty() && !base.iter().any(|b| key(name_of(b)) == en)).then(|| (en, key(name_of(g)))) }).collect();
        Catalog { base, own: read(app.data.join("yt-gifts.json")), alias }
    }
    pub fn alias(&self) -> &[(String, String)] { &self.alias }
    fn canon(&self, s: &str) -> String { let k = key(s); self.alias.iter().find(|a| a.0 == k).map_or(k, |a| a.1.clone()) }
    fn find<'a>(l: &'a [Value], n: &str) -> Option<&'a Value> { l.iter().find(|g| key(name_of(g)) == key(n)) }
    pub fn info(&self, name: &str) -> Value {
        let d = Self::find(&self.base, &self.canon(name));
        let o = Self::find(&self.own, name).or_else(|| d.and_then(|d| Self::find(&self.own, name_of(d))));
        let jewels = o.and_then(|o| o["jewels"].as_i64()).filter(|j| *j != 0).or_else(|| d.and_then(|d| d["jewels"].as_i64())).unwrap_or(0);
        let text = |g: Option<&Value>, k: &str| g.and_then(|g| g[k].as_str()).unwrap_or("").to_string();
        json!({"name":or(or(text(d,"name"), text(o,"name")), name.into()),"jewels":jewels,"icon":or(text(o,"icon"), text(d,"icon"))})
    }
    pub fn list(&self) -> Vec<Value> {
        let mut seen = HashSet::new();
        let mut v: Vec<Value> = self.base.iter().chain(&self.own).filter(|g| seen.insert(self.canon(name_of(g)))).map(|g| self.info(name_of(g))).collect();
        v.sort_by_key(|g| (g["jewels"].as_i64(), name_of(g).to_lowercase()));
        v
    }
    /// saveGift: hasil = info + changed
    pub fn save(&mut self, app: &App, name: &str, jewels: f64, icon: &str) -> R<Value> {
        let name: String = name.trim().chars().take(60).collect();
        if name.is_empty() { return Err("Isi nama gift".into()) }
        let before = self.info(&name);
        let price = if jewels > 0.0 && jewels.round() as i64 != before["jewels"].as_i64().unwrap_or(0) { jewels.round() as i64 } else { 0 };
        let image = if icon.starts_with("https://") && before["icon"] != icon { icon } else { "" };
        let is_new = Self::find(&self.base, &self.canon(&name)).is_none() && Self::find(&self.own, &name).is_none();
        let name = name_of(&before).to_string();
        if price != 0 || !image.is_empty() || is_new {
            let i = self.own.iter().position(|g| key(name_of(g)) == key(&name)).unwrap_or_else(|| { self.own.push(json!({"name":name,"jewels":0,"icon":""})); self.own.len() - 1 });
            if price != 0 { self.own[i]["jewels"] = price.into() }
            if !image.is_empty() { self.own[i]["icon"] = image.into() }
            fs::write(app.data.join("yt-gifts.json"), Value::from(self.own.clone()).to_string()).map_err(e)?;
        }
        let mut out = self.info(&name);
        out["changed"] = (!image.is_empty() || is_new).into();
        Ok(out)
    }
}
// ---- jaringan ----
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";
pub(crate) fn page(c: &Client, url: &str) -> R<String> {
    // coba lagi sekali jika jaringan macet
    fetch_page(c, url).or_else(|m| if m.starts_with("YouTube menjawab") { Err(m) } else { fetch_page(c, url) })
}
fn fetch_page(c: &Client, url: &str) -> R<String> {
    let r = c.get(url).header("user-agent", UA).header("accept-language", "en-US,en;q=0.9").header("cookie", "SOCS=CAI; PREF=hl=en").send().map_err(e)?;
    let s = r.status().as_u16();
    if !r.status().is_success() { return Err(format!("YouTube menjawab {s}{}", if s == 404 { " (channel tidak ditemukan)" } else { "" })) }
    r.text().map_err(e)
}
#[derive(Clone)]
struct Api { c: Client, key: String, version: String }
impl Api {
    fn call(&self, path: &str, mut body: Value) -> R<Value> {
        body["context"] = json!({"client":{"clientName":"WEB","clientVersion":self.version,"hl":"en"}});
        let r = self.c.post(format!("https://www.youtube.com/youtubei/v1/{path}?key={}&prettyPrint=false", self.key)).header("user-agent", UA).header("cookie", "SOCS=CAI; PREF=hl=en").json(&body).send().map_err(e)?;
        if !r.status().is_success() { return Err(format!("YouTube {}", r.status().as_u16())) }
        r.json().map_err(e)
    }
}
fn find<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    match v {
        Value::Object(o) => o.iter().find_map(|(n, x)| if n == k { Some(x) } else { find(x, k) }),
        Value::Array(a) => a.iter().find_map(|x| find(x, k)),
        _ => None,
    }
}
fn likes_of(v: &Value) -> Option<i64> {
    let x = find(v, "likeCountIfIndifferentNumber").cloned().or_else(|| find(v, "likeCountIfIndifferent").map(|x| x["content"].clone()))?;
    x.as_i64().or_else(|| x.as_str()?.replace(',', "").parse().ok())
}
impl App {
    fn yt_status(&self, text: &str, connected: bool, busy: bool) {
        *self.yt.lock().unwrap() = (text.into(), connected, busy);
        self.emit("status", json!({"platform":"yt","text":text,"connected":connected,"busy":busy}));
    }
    fn yt_gift(self: &Arc<Self>, v: &Value, combos: &mut HashMap<String, (i64, Instant)>) {
        let s = |k: &str| v[k].as_str().unwrap_or("");
        if s("giftText").is_empty() && s("giftLabel").is_empty() { return }
        let (pname, pcount, total, combo) = parse_gift(s("giftText"), s("giftLabel"));
        let saved = match Catalog::load(self).save(self, &pname, if total > 0 { total as f64 / pcount.max(1) as f64 } else { 0.0 }, s("image")) { Ok(x) => x, Err(m) => return self.log(&format!("Gift YouTube: {m}")) };
        let id = format!("{}|{}", s("name"), key(&pname));
        let prev = combos.get(&id).copied();
        let count = match prev { Some((c, at)) if combo && at.elapsed() < Duration::from_secs(60) && pcount >= c => pcount - c, _ if combo => pcount, _ => 1 };
        if combos.len() > 500 { combos.clear() }
        combos.insert(id, (pcount, Instant::now()));
        let (name, jewels) = (name_of(&saved).to_string(), saved["jewels"].as_i64().unwrap_or(0));
        let user = s("name").trim_start_matches('@').to_string();
        self.log(&format!("[YouTube] {user} kirim {name} x{count}{}", if jewels > 0 { format!(" ({jewels} jewel/gift)") } else { " (harga jewel belum diisi)".into() }));
        let sub = self.config()["ytSubsChat"] == true;
        self.event_with(json!({"type":"ytgift","name":name,"jewels":jewels,"subscriber":sub,"follower":false}), json!({"nickname":user,"username":user,"giftname":name,"coins":jewels * count,"repeatcount":count,"avatar":s("avatar"),"gifticon":saved["icon"]}), count.max(0) as u64, !combo || prev.is_none());
    }
    fn yt_likes(self: &Arc<Self>, added: i64, taps: &mut HashMap<String, i64>) {
        for a in self.config()["activities"].as_array().into_iter().flatten() {
            let who = a["who"].as_str().unwrap_or("");
            if a["enabled"] != true || a["trigger"] != "ytlike" || !matches!(who, "" | "all") { continue }
            let every = a["every"].as_i64().or_else(|| a["every"].as_str()?.parse().ok()).unwrap_or(1).max(1);
            let t = taps.entry(a["id"].to_string()).or_insert(0);
            let total = *t + added;
            *t = total % every;
            if total >= every {
                self.log(&format!("[YouTube] like bertambah {added}"));
                self.act(a, json!({"nickname":"Penonton","username":"penonton","giftname":"","coins":0,"repeatcount":added}), 1, true);
            }
        }
    }
    fn yt_stats(self: Arc<Self>, api: Api, video: String, gen: u64) {
        let (mut tick, mut mark, mut taps) = (0u32, None::<(i64, Instant)>, HashMap::new());
        while self.yt_gen.load(SeqCst) == gen {
            let start = Instant::now();
            let id = json!({"videoId": video});
            let meta = api.call("updated_metadata", id.clone()).ok();
            let player = if tick % 2 == 0 { api.call("player", id.clone()).ok() } else { None };
            let mut out = serde_json::Map::new();
            let mut ended_total = 0;
            for a in meta.iter().flat_map(|m| m["actions"].as_array().into_iter().flatten()) {
                let r = &a["updateViewershipAction"]["viewCount"]["videoViewCountRenderer"];
                let v = or(r["originalViewCount"].as_str().unwrap_or("").into(), kn(&r["viewCount"]));
                if v.is_empty() { continue }
                if r["isLive"] == true { out.insert("viewers".into(), num(&v).into()); } else { ended_total = num(&v) }
            }
            let mut likes = meta.as_ref().and_then(likes_of);
            if likes.is_none() && tick % 2 == 0 { likes = api.call("next", id).ok().as_ref().and_then(likes_of) }
            let total = player.as_ref().and_then(|p| p["videoDetails"]["viewCount"].as_str()?.parse::<i64>().ok());
            let best = total.unwrap_or(0).max(ended_total);
            if best > 0 { out.insert("total".into(), best.into()); }
            if tick % 12 == 0 {
                if let Ok(h) = page(&api.c, &format!("https://www.youtube.com/watch?v={video}")) {
                    if best == 0 { if let Some(x) = cap(r#"(?s)"videoDetails":\{.*?"viewCount":"(\d+)""#, &h) { out.insert("total".into(), num(&x).into()); } }
                    if likes.is_none() { likes = cap(r#""likeCount(?:IfIndifferentNumber)?":"(\d+)""#, &h).map(|x| num(&x)) }
                    if let Some(x) = cap(r#""subscriberCountText":\{.{0,300}?"simpleText":"([^"]+)""#, &h) { out.insert("subs".into(), num(&x).into()); }
                }
            }
            if self.yt_gen.load(SeqCst) != gen { break }
            if let Some(n) = likes {
                out.insert("likes".into(), n.into());
                if mark.is_none_or(|(m, at): (i64, Instant)| n >= m || at.elapsed() > Duration::from_secs(120)) {
                    if let Some((m, _)) = mark { if n > m { self.yt_likes(n - m, &mut taps) } }
                    mark = Some((n, Instant::now()));
                }
            }
            if !out.is_empty() { out.insert("platform".into(), "yt".into()); self.emit("stats", out.into()) }
            tick += 1;
            thread::sleep(Duration::from_secs(5).saturating_sub(start.elapsed()).max(Duration::from_secs(1)));
        }
    }
    fn yt_run(self: &Arc<Self>, input: &str, gen: u64) -> R<()> {
        let live = || self.yt_gen.load(SeqCst) == gen;
        let c = Client::builder().connect_timeout(Duration::from_secs(5)).timeout(Duration::from_secs(12)).build().map_err(e)?;
        let start = Instant::now();
        let (id, channel) = parse_link(input)?;
        let video = match id {
            Some(i) => i,
            None => { let h = page(&c, &channel)?; cap(r#"<link rel="canonical" href="https://www\.youtube\.com/watch\?v=([\w-]{11})""#, &h).or_else(|| cap(r#""videoDetails":\{"videoId":"([\w-]{11})""#, &h)).ok_or("Channel sedang tidak live. Coba tempel link video live-nya")? }
        };
        let h = page(&c, &format!("https://www.youtube.com/live_chat?is_popout=1&v={video}"))?;
        let api = Api { c: c.clone(), key: cap(r#""INNERTUBE_API_KEY":"([^"]+)""#, &h).unwrap_or_default(), version: cap(r#""INNERTUBE_CLIENT_VERSION":"([^"]+)""#, &h).unwrap_or_default() };
        let data: Value = Regex::new(r#"(?:window\["ytInitialData"\]|var ytInitialData)\s*=\s*"#).unwrap().find(&h).and_then(|m| serde_json::Deserializer::from_str(&h[m.end()..]).into_iter::<Value>().next()?.ok()).unwrap_or_default();
        let chat = &data["contents"]["liveChatRenderer"];
        let first = chat["continuations"][0]["reloadContinuationData"]["continuation"].as_str().or_else(|| chat["continuations"][0].as_object()?.values().next()?["continuation"].as_str()).map(String::from);
        let menu = &chat["header"]["liveChatHeaderRenderer"]["viewSelector"]["sortFilterSubMenuRenderer"]["subMenuItems"];
        let mode = || self.hub.lock().unwrap().style["ytMode"].as_str().unwrap_or("live").to_string();
        let cont = |m: &str| menu[if m == "top" { 0 } else { 1 }]["continuation"]["reloadContinuationData"]["continuation"].as_str().map(String::from).or_else(|| first.clone());
        let mut current = mode();
        let mut next = cont(&current).filter(|_| !api.key.is_empty()).ok_or("Live chat tidak ditemukan (live belum mulai, sudah selesai, atau chat dimatikan)")?;
        if !live() { return Ok(()) }
        self.yt_status("", true, false);
        self.log(&format!("[YouTube] terhubung dalam {:.1} detik", start.elapsed().as_secs_f32()));
        let (app, a2, v2) = (self.clone(), api.clone(), video.clone());
        thread::spawn(move || app.yt_stats(a2, v2, gen));
        let (app, v3) = (self.clone(), video.clone());
        thread::spawn(move || {
            let author = c.get("https://www.youtube.com/oembed").query(&[("format", "json"), ("url", &format!("https://www.youtube.com/watch?v={v3}"))]).send().and_then(|r| r.json::<Value>()).ok().and_then(|j| cap(r"/(@[^/?#]+)", j["author_url"].as_str()?));
            if let Some(a) = author.filter(|_| app.yt_gen.load(SeqCst) == gen) {
                let mut conf = app.config();
                conf["youtube"] = a.into();
                let _ = app.save_config(&conf);
            }
        });
        let (mut seen, mut order, mut combos, mut history, mut miss) = (HashSet::new(), VecDeque::new(), HashMap::new(), true, 0);
        while live() {
            let mut wait = 5000;
            if mode() != current { current = mode(); if let Some(x) = cont(&current) { next = x } history = true }
            match api.call("live_chat/get_live_chat", json!({"continuation": next})) {
                Err(m) => eprintln!("YouTube chat: {m}"),
                Ok(r) => {
                    if !live() { break }
                    let page = &r["continuationContents"]["liveChatContinuation"];
                    if page.is_null() {
                        miss += 1;
                        if miss >= 3 { self.yt_status("Live berakhir", false, false); self.yt_gen.fetch_add(1, SeqCst); break }
                    } else {
                        miss = 0;
                        for a in page["actions"].as_array().into_iter().flatten() {
                            let item = if a["addChatItemAction"]["item"].is_null() { &a["replaceChatItemAction"]["replacementItem"] } else { &a["addChatItemAction"]["item"] };
                            let Some(g) = item.as_object().and_then(|o| o.values().next()) else { continue };
                            let k = g["id"].as_str().map(|i| format!("{i}|{}", g["text"]["content"].as_str().unwrap_or("")));
                            if k.as_ref().is_some_and(|k| seen.contains(k)) { continue }
                            let Some(mut m) = parse_item(item) else { continue };
                            if let Some(k) = k { seen.insert(k.clone()); order.push_back(k); if order.len() > 2000 { if let Some(o) = order.pop_front() { seen.remove(&o); } } }
                            m["history"] = history.into();
                            if !history { self.yt_gift(&m, &mut combos) }
                            self.emit("chat", m);
                        }
                        history = false;
                        if let Some(d) = page["continuations"][0].as_object().and_then(|o| o.values().next()) {
                            if let Some(x) = d["continuation"].as_str() { next = x.into() }
                            wait = d["timeoutMs"].as_u64().unwrap_or(2000).clamp(1000, 5000);
                        }
                    }
                }
            }
            thread::sleep(Duration::from_millis(wait));
        }
        Ok(())
    }
    /// input kosong = putuskan
    pub fn yt_connect(self: &Arc<Self>, input: String) {
        let gen = self.yt_gen.fetch_add(1, SeqCst) + 1;
        {
            let mut h = self.hub.lock().unwrap();
            h.log.retain(|m| m["platform"] != "yt");
            h.seen.retain(|k| !k.starts_with("yt:"));
            h.stats.remove("yt");
            h.all(crate::ev("reset", &json!({"platform":"yt"})));
        }
        if input.is_empty() { return self.yt_status("", false, false) }
        self.yt_status("Menghubungkan ke YouTube\u{2026}", false, true);
        let app = self.clone();
        thread::spawn(move || if let Err(m) = app.yt_run(&input, gen) { if app.yt_gen.load(SeqCst) == gen { app.yt_status(&format!("Gagal: {m}"), false, false) } });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parser() {
        assert_eq!(parse_link("https://youtu.be/abcdefghijk").unwrap().0.unwrap(), "abcdefghijk");
        assert_eq!(parse_link("nama ku").unwrap().1, "https://www.youtube.com/@namaku/live");
        assert_eq!(parse_gift("sent Rose for 1,000 Jewels", ""), ("Rose".into(), 1, 1000, false));
        assert_eq!(parse_gift("comboed x3 Heart for 6 Jewels.", ""), ("Heart".into(), 3, 6, true));
        assert_eq!(num("1.2K watching"), 1200);
        let m = parse_item(&json!({"liveChatPaidMessageRenderer":{"id":"a","authorName":{"simpleText":"@x"},"purchaseAmountText":{"simpleText":"Rp10.000"},"message":{"runs":[{"text":"hai"}]}}})).unwrap();
        assert_eq!(m["text"], "Super Chat Rp10.000 hai");
    }
}
