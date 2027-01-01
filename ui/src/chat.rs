//! Halaman chat (chat.html) dalam Rust
use crate::{roll, table, Row};
use js_sys::{Array, Function, Object, Reflect};
use serde_json::{json, Value};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Document, Element, EventSource, HtmlElement, MessageEvent};

#[derive(Default)]
struct State {
    stats: Value, live: Value, show: Value, gifts: Vec<Value>,
    all: Vec<Rc<Value>>, view: Vec<Rc<Value>>, start: usize, end: usize, stick: bool, filter: Option<String>,
    app: bool, queued: bool, z: bool, shown: usize, armed: i32, pending: bool, rows: Vec<Row>,
}
thread_local! { static C: RefCell<State> = RefCell::default(); }
const COLORS: [&str; 9] = ["#ff9e9e", "#ffc26b", "#ffe66d", "#a6ea7b", "#6ee7c8", "#7cd4ff", "#aab8ff", "#d8a8ff", "#ff9ed8"];

fn win() -> web_sys::Window { web_sys::window().unwrap() }
fn doc() -> Document { win().document().unwrap() }
fn id(x: &str) -> HtmlElement { doc().get_element_by_id(x).unwrap().unchecked_into() }
fn get(o: &JsValue, k: &str) -> JsValue { Reflect::get(o, &k.into()).unwrap_or_default() }
fn set(o: &JsValue, k: &str, v: impl Into<JsValue>) { let _ = Reflect::set(o, &k.into(), &v.into()); }
fn call(o: &JsValue, k: &str, args: &[JsValue]) -> JsValue {
    let a: Array = args.iter().collect();
    get(o, k).dyn_into::<Function>().ok().and_then(|f| f.apply(o, &a).ok()).unwrap_or_default()
}
fn func(f: impl FnMut(JsValue) + 'static) -> Function { Closure::<dyn FnMut(JsValue)>::new(f).into_js_value().unchecked_into() }
fn on(e: &JsValue, name: &str, f: impl FnMut(JsValue) + 'static) { call(e, "addEventListener", &[name.into(), func(f).into()]); }
fn later(ms: i32, f: impl FnOnce() + 'static) -> i32 {
    win().set_timeout_with_callback_and_timeout_and_arguments_0(Closure::once_into_js(f).unchecked_ref(), ms).unwrap_or(0)
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn f(v: &Value) -> f64 { v.as_f64().unwrap_or(0.0) }
fn text(v: &Value) -> String { v.as_str().map(String::from).unwrap_or_else(|| v.to_string()) }
fn locale(n: f64) -> String { js_sys::Number::from(n).to_locale_string("id-ID").into() }
fn fmt(v: &Value) -> String {
    let Some(n) = v.as_f64() else { return "\u{2013}".into() };
    if n < 10000.0 { return locale(n) }
    let o = Object::new();
    set(&o, "notation", "compact");
    set(&o, "maximumFractionDigits", 1);
    let nf = js_sys::Intl::NumberFormat::new(&Array::of1(&"id-ID".into()), &o);
    nf.format().call1(&nf, &n.into()).ok().and_then(|x| x.as_string()).unwrap_or_default()
}
fn el(tag: &str, class: &str, content: &str) -> HtmlElement {
    let x: HtmlElement = doc().create_element(tag).unwrap().unchecked_into();
    if !class.is_empty() { x.set_class_name(class) }
    if !content.is_empty() { x.set_text_content(Some(content)) }
    x
}
fn add(to: &Element, c: &Element) { let _ = to.append_child(c); }
fn img(src: &str, class: &str, alt: &str) -> HtmlElement {
    let i = el("img", class, "");
    set(&i, "referrerPolicy", "no-referrer");
    set(&i, "decoding", "async");
    set(&i, "alt", alt);
    if class == "av" || class == "gi" { let x = i.clone(); on(&i, "error", move |_| x.remove()) }
    set(&i, "src", src);
    i
}
fn color(n: &str) -> &'static str { COLORS[n.chars().fold(7u32, |h, c| h.wrapping_mul(31).wrapping_add(c as u32)) as usize % COLORS.len()] }
fn allowed(show: &Value, m: &Value) -> bool { show[s(m, "kind")] != false }
fn node(m: &Value) -> Element {
    let e = el("div", &format!("m {} z{}", s(m, "kind"), m["z"].as_u64().unwrap_or(0)), "");
    add(&e, &img(&format!("/{}.png", s(m, "platform")), "", ""));
    if !s(m, "avatar").is_empty() { add(&e, &img(s(m, "avatar"), "av", "")) }
    if f(&m["level"]) > 0.0 { add(&e, &el("span", "lv", &format!("\u{2665} {}", m["level"]))) }
    let name = el("b", "", s(m, "name"));
    let _ = name.style().set_property("color", color(s(m, "name")));
    add(&e, &name);
    let plain = [m["text"].clone()];
    for p in m["parts"].as_array().map_or(&plain[..], |a| a) {
        if let Some(t) = p.as_str() { let _ = e.append_with_str_1(t); }
        else if !s(p, "img").is_empty() { add(&e, &img(s(p, "img"), if m["sticker"] == true { "em big" } else { "em" }, s(p, "alt"))) }
        else { let _ = e.append_with_str_1(s(p, "alt")); }
    }
    if !s(m, "image").is_empty() { let _ = e.append_with_str_1(" "); add(&e, &img(s(m, "image"), "", "")) }
    e.into()
}
/// salinan pesan dengan warna baris; disimpan di pesan agar tidak bertukar saat pesan lama dibuang
fn striped(m: &Value, z: &mut bool) -> Rc<Value> {
    *z = !*z;
    let mut m = m.clone();
    m["z"] = u64::from(*z).into();
    Rc::new(m)
}
fn to_bottom() { let c = id("chat"); c.set_scroll_top(c.scroll_height()) }
impl State {
    fn draw(&self) {
        for r in &self.rows {
            for c in &r.cells {
                c.bx.set_hidden(false); // aplikasi selalu menampilkan semua statistik
                let _ = roll(&doc(), &c.num, &fmt(&self.stats[r.p][c.key]));
            }
            r.row.set_hidden(self.live[r.p] != true);
        }
    }
    fn latest(&mut self) {
        self.end = self.view.len();
        self.start = self.end.saturating_sub(100);
        self.stick = true;
        let c = id("chat");
        c.set_text_content(None);
        for m in &self.view[self.start..] { add(&c, &node(m)) }
        to_bottom();
        id("down").set_hidden(true);
    }
    fn rebuild(&mut self) {
        let key = format!("{}{}{}", self.show["member"], self.show["follow"], self.show["share"]);
        if self.filter.as_ref() == Some(&key) { return }
        self.filter = Some(key);
        let mut z = false;
        self.view = self.all.iter().filter(|m| allowed(&self.show, m)).map(|m| striped(m, &mut z)).collect();
        self.z = z;
        self.latest()
    }
    fn drop_first(&mut self, c: &Element) { if let Some(x) = c.first_element_child() { x.remove(); self.start += 1 } }
    /// muat pesan lama/baru tanpa menggeser posisi baca
    fn scroll(&mut self) {
        if !self.app { return }
        let c = id("chat");
        let bottom = c.scroll_height() - c.scroll_top() - c.client_height();
        let older = c.scroll_top() < 300 && self.start > 0;
        if older || (bottom < 300 && self.end < self.view.len()) {
            let Some(anchor) = (if older { c.first_element_child() } else { c.last_element_child() }) else { return };
            let anchor: HtmlElement = anchor.unchecked_into();
            let y = anchor.offset_top() - c.scroll_top();
            if older {
                let from = self.start.saturating_sub(40);
                let first = c.first_child();
                for m in &self.view[from..self.start] { let _ = c.insert_before(&node(m), first.as_ref()); }
                self.start = from;
                while self.end - self.start > 200 { if let Some(x) = c.last_element_child() { x.remove() } self.end -= 1 }
            } else {
                let to = self.view.len().min(self.end + 40);
                for m in &self.view[self.end..to] { add(&c, &node(m)) }
                self.end = to;
                while self.end - self.start > 200 { self.drop_first(&c) }
            }
            c.set_scroll_top(anchor.offset_top() - y);
        }
        self.stick = self.end == self.view.len() && c.scroll_height() - c.scroll_top() - c.client_height() < 40;
        id("down").set_hidden(self.stick);
    }
    fn chat(&mut self, m: Value) {
        let m = Rc::new(m);
        self.all.push(m.clone());
        if self.all.len() > if self.app { 400 } else { 60 } { self.all.remove(0); }
        if self.app && self.view.len() > 400 {
            let cut = self.view.len() - 300;
            self.view.drain(..cut);
            self.start = self.start.saturating_sub(cut);
            self.end = self.end.saturating_sub(cut);
        }
        if !allowed(&self.show, &m) { return }
        let m = striped(&m, &mut self.z);
        self.view.push(m);
        if !self.app {
            self.stick = true;
            if self.view.len() > 60 { self.view.remove(0); self.end = self.end.saturating_sub(1); }
        }
        // pesan digambar berkelompok agar chat ramai tidak memaksa hitung ulang tiap pesan
        if !self.stick || self.queued { return }
        self.queued = true;
        later(200, || C.with_borrow_mut(State::flush));
    }
    fn flush(&mut self) {
        self.queued = false;
        if !self.stick { return }
        let c = id("chat");
        if self.view.len().saturating_sub(self.end) >= 100 { return self.latest() }
        for m in &self.view[self.end.min(self.view.len())..] { add(&c, &node(m)) }
        self.end = self.view.len();
        let keep = if self.app { 100 } else { 60 };
        while c.child_element_count() > keep { self.drop_first(&c) }
        self.start = self.end.saturating_sub(c.child_element_count() as usize);
        to_bottom();
    }
    fn draw_gifts(&self) {
        if id("hist").hidden() { return }
        let filter = get(&id("gfilter"), "value").as_string().unwrap_or("all".into());
        let mut list: Vec<&Value> = self.gifts.iter().filter(|g| filter == "all" || s(g, "platform") == filter).collect();
        let sum = |p: &str| list.iter().filter(|g| g["platform"] == p).fold(0.0, |n, g| n + f(&g["amount"]));
        let mut total = vec![];
        if filter != "yt" { total.push(format!("TikTok: {} koin", locale(sum("tt")))) }
        if filter != "tt" { total.push(format!("YouTube: {} jewels", locale(sum("yt")))) }
        id("gtotal").set_text_content(Some(&total.join("  \u{2022}  ")));
        list.sort_by(|a, b| (f(&b["at"]), f(&b["id"])).partial_cmp(&(f(&a["at"]), f(&a["id"]))).unwrap_or(std::cmp::Ordering::Equal));
        let g = id("glist");
        let y = g.scroll_top();
        g.set_text_content(None);
        // warna dihitung dari gift terlama, agar tidak bertukar saat ada gift baru
        for (i, x) in list.iter().take(self.shown).enumerate() {
            let row = gift_row(x);
            let _ = row.class_list().add_1(if (list.len() - i) % 2 == 0 { "z0" } else { "z1" });
            add(&g, &row)
        }
        if list.is_empty() { add(&g, &el("small", "", "Belum ada gift.")) }
        if list.len() > self.shown {
            let more = el("button", "", "Tampilkan lebih banyak");
            on(&more, "click", |_| C.with_borrow_mut(|c| { c.shown += 100; c.draw_gifts() }));
            add(&g, &more);
        }
        g.set_scroll_top(y);
    }
    /// gift beruntun cukup digambar sekali
    fn redraw(&mut self) {
        if self.pending { return }
        self.pending = true;
        later(100, || C.with_borrow_mut(|c| { c.pending = false; c.draw_gifts() }));
    }
    fn event(&mut self, name: &str, v: Value) {
        let p = s(&v, "platform").to_string();
        match name {
            "stats" => {
                let mut v = v;
                if !v["likes"].is_null() { v["likes"] = json!(f(&v["likes"]).max(f(&self.stats[&p]["likes"])) as i64) } // like tidak boleh turun
                if let (Some(to), Some(from)) = (self.stats[&p].as_object_mut(), v.as_object()) { to.extend(from.clone()) }
                self.draw()
            }
            "reset" => { self.stats[&p] = json!({}); self.draw() }
            "status" => { id(&format!("s-{p}")).set_text_content(Some(s(&v, "text"))); self.live[&p] = (v["connected"] == true).into(); self.draw() }
            "style" => {
                let st = id("chat").style();
                let _ = st.set_property("font-size", &format!("{}px", v["size"]));
                let _ = st.set_property("font-weight", &if v["weight"].is_null() { "400".into() } else { text(&v["weight"]) });
                if self.app { let _ = doc().body().unwrap().style().set_property("--a", &f(&v["bg"]).max(0.02).to_string()); }
                // selang-seling: jendela chat pakai appStripe, overlay pakai ovStripe; stroke hanya overlay
                let classes = doc().body().unwrap().class_list();
                let _ = classes.toggle_with_force("stripe", if self.app { v["appStripe"] != false } else { v["ovStripe"] == true });
                let _ = classes.toggle_with_force("stroke", !self.app && v["ovStroke"] == true);
                id("speak").set_text_content(Some(if v["ttsOn"] == true { "\u{1f50a}" } else { "\u{1f507}" }));
                self.show = v;
                self.draw();
                self.rebuild()
            }
            "chat" => self.chat(v),
            "gifthistory" => { self.gifts = v.as_array().cloned().unwrap_or_default(); self.redraw() }
            _ => {
                match self.gifts.iter().position(|x| x["id"] == v["id"]) { Some(i) => self.gifts[i] = v, None => self.gifts.push(v) }
                if self.gifts.len() > 2000 { self.gifts.remove(0); }
                self.redraw()
            }
        }
    }
}
fn gift_row(g: &Value) -> Element {
    let (row, who, name) = (el("div", "gr", ""), el("div", "who", ""), el("b", "", s(g, "from")));
    add(&row, &img(&format!("/{}.png", s(g, "platform")), "", ""));
    if !s(g, "image").is_empty() { add(&row, &img(s(g, "image"), "gi", "")) }
    let _ = name.style().set_property("color", color(s(g, "from")));
    if !s(g, "user").is_empty() && g["user"] != g["from"] { name.set_title(&format!("@{}", s(g, "user"))) }
    let o = Object::new();
    for (k, v) in [("day", "2-digit"), ("month", "short"), ("hour", "2-digit"), ("minute", "2-digit"), ("second", "2-digit")] { set(&o, k, v) }
    let date = js_sys::Date::new(&f(&g["at"]).into());
    let when = String::from(date.to_locale_string("id-ID", &o));
    let money = s(g, "money");
    add(&who, &name);
    add(&who, &el("div", "", &if money.is_empty() { format!("{} x{}", s(g, "name"), locale(f(&g["count"]))) } else { s(g, "name").into() }));
    add(&who, &el("small", "", &when));
    let n = f(&g["amount"]);
    let amt = el("div", "amt", &if !money.is_empty() { money.into() } else if n != 0.0 { format!("{} {}", locale(n), s(g, "unit")) } else { format!("? {}", s(g, "unit")) });
    if money.is_empty() && n == 0.0 { amt.set_title("Harga gift ini belum diketahui") }
    add(&row, &who);
    add(&row, &amt);
    row.into()
}
fn post(url: &str, body: &Value) {
    let o = Object::new();
    set(&o, "method", "POST");
    set(&o, "body", body.to_string());
    call(&win(), "fetch", &[url.into(), o.into()]);
}
fn stats_open(open: bool) {
    id("stats").set_hidden(!open);
    let b = id("stbtn");
    let _ = b.set_attribute("aria-expanded", &open.to_string());
    b.set_text_content(Some(if open { "\u{25b2} Tutup statistik" } else { "\u{25bc} Lihat statistik" }));
    set(&get(&win(), "localStorage"), "statsOpen", if open { "1" } else { "" });
}
fn click(x: &str, f: impl FnMut(JsValue) + 'static) { on(&id(x), "click", f) }
pub fn start() -> Result<(), JsValue> {
    let app = win().location().search()?.contains("app=1");
    let body = doc().body().unwrap();
    body.class_list().toggle_with_force("app", app)?;
    let rows = table(&doc(), &id("stats"))?;
    C.with_borrow_mut(|c| { c.app = app; c.rows = rows; c.stick = true; c.shown = 100; c.show = json!({}); c.stats = json!({"yt":{},"tt":{},"ig":{}}); c.live = json!({}) });
    let es = EventSource::new("/chat-events")?;
    for name in ["stats", "reset", "status", "style", "chat", "gifthistory", "gifthist"] {
        let h = Closure::<dyn FnMut(MessageEvent)>::new(move |e: MessageEvent| {
            if let Some(v) = e.data().as_string().and_then(|t| serde_json::from_str(&t).ok()) { C.with_borrow_mut(|c| c.event(name, v)) }
        });
        es.add_event_listener_with_callback(name, h.as_ref().unchecked_ref())?;
        h.forget();
    }
    on(&id("chat"), "scroll", |_| C.with_borrow_mut(State::scroll));
    click("down", |_| C.with_borrow_mut(State::latest));
    let stick = || if C.with_borrow(|c| c.stick) { to_bottom() };
    call(&id("chat"), "addEventListener", &["load".into(), func(move |_| stick()).into(), true.into()]);
    if let Ok(ro) = get(&win(), "ResizeObserver").dyn_into::<Function>() {
        if let Ok(o) = Reflect::construct(&ro, &Array::of1(&func(move |_| stick()))) { call(&o, "observe", &[id("chat").into()]); }
    }
    // tepi jendela untuk mengubah ukuran
    let native = get(&win(), "native");
    if native.is_truthy() {
        for d in ["n", "s", "e", "w", "ne", "nw", "se", "sw"] {
            let h = el("div", "rz", "");
            let st = h.style();
            let corner = d.len() > 1;
            for x in d.chars() { st.set_property(match x { 'n' => "top", 's' => "bottom", 'e' => "right", _ => "left" }, "0")?; }
            st.set_property("width", if corner { "12px" } else if "ew".contains(d) { "6px" } else { "100%" })?;
            st.set_property("height", if corner { "12px" } else if "ns".contains(d) { "6px" } else { "100%" })?;
            st.set_property("cursor", &format!("{d}-resize"))?;
            st.set_property("z-index", if corner { "10" } else { "9" })?;
            let (h2, n) = (h.clone(), native.clone());
            on(&h, "pointerdown", move |e| { call(&h2, "setPointerCapture", &[get(&e, "pointerId")]); call(&n, "resize", &[d.into()]); });
            // lepas tombol mouse = berhenti mengubah ukuran
            for name in ["pointerup", "lostpointercapture"] { let n = native.clone(); on(&h, name, move |_| { call(&n, "resize", &[JsValue::NULL]); }); }
            add(&body, &h);
        }
    }
    click("gbtn", |_| {
        let open = id("hist").hidden();
        id("hist").set_hidden(!open);
        let _ = doc().body().unwrap().class_list().toggle_with_force("hist", open);
        let b = id("gbtn");
        let _ = b.set_attribute("aria-expanded", &open.to_string());
        b.set_text_content(Some(if open { "\u{1f4ac} Kembali ke chat" } else { "\u{1f381} Riwayat gift" }));
        C.with_borrow_mut(|c| if open { c.shown = 100; c.draw_gifts() } else if c.stick { to_bottom() });
    });
    on(&id("gfilter"), "change", |_| C.with_borrow_mut(|c| { c.shown = 100; id("glist").set_scroll_top(0); c.draw_gifts() }));
    click("gclear", |_| { // klik dua kali agar tidak terhapus tidak sengaja
        let reset = || { C.with_borrow_mut(|c| { win().clear_timeout_with_handle(c.armed); c.armed = 0 }); id("gclear").set_text_content(Some("Hapus riwayat")) };
        if C.with_borrow(|c| c.armed != 0) { reset(); post("/api/gifts/clear", &json!({})); return }
        id("gclear").set_text_content(Some("Klik lagi untuk hapus"));
        let t = later(3000, reset);
        C.with_borrow_mut(|c| c.armed = t);
    });
    stats_open(get(&get(&win(), "localStorage"), "statsOpen").as_string().as_deref() == Some("1"));
    click("stbtn", |_| stats_open(id("stats").hidden()));
    click("speak", |_| { let on = C.with_borrow(|c| c.show["ttsOn"] == true); post("/api/chat/style", &json!({"ttsOn": !on})) });
    for (b, action) in [("lock", "lock"), ("min", "minimize"), ("close", "close")] { click(b, move |_| post("/api/window", &json!({"action": action}))) }
    Ok(())
}
