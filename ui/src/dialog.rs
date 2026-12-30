//! Dialog Edit Aktivitas dalam Rust
use js_sys::{Array, Function, Object, Reflect};
use serde_json::{json, Value};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Document, Element, HtmlElement};

pub(crate) fn win() -> web_sys::Window { web_sys::window().unwrap() }
pub(crate) fn doc() -> Document { win().document().unwrap() }
pub(crate) fn id(x: &str) -> HtmlElement { doc().get_element_by_id(x).unwrap().unchecked_into() }
pub(crate) fn get(o: &JsValue, k: &str) -> JsValue { Reflect::get(o, &k.into()).unwrap_or_default() }
pub(crate) fn set(o: &JsValue, k: &str, v: impl Into<JsValue>) { let _ = Reflect::set(o, &k.into(), &v.into()); }
pub(crate) fn call(o: &JsValue, k: &str, args: &[JsValue]) -> JsValue {
    let a: Array = args.iter().collect();
    get(o, k).dyn_into::<Function>().ok().and_then(|f| f.apply(o, &a).ok()).unwrap_or_default()
}
pub(crate) fn func(f: impl FnMut(JsValue) + 'static) -> Function { Closure::<dyn FnMut(JsValue)>::new(f).into_js_value().unchecked_into() }
pub(crate) fn on(x: &str, event: &str, f: impl FnMut(JsValue) + 'static) { call(&id(x).into(), "addEventListener", &[event.into(), func(f).into()]); }
pub(crate) fn val(x: &str) -> String { get(&id(x), "value").as_string().unwrap_or_default() }
pub(crate) fn put(x: &str, v: &str) { set(&id(x), "value", v) }
pub(crate) fn checked(x: &str) -> bool { get(&id(x), "checked").is_truthy() }
pub(crate) fn alert(m: &str) { call(&win(), "alert", &[m.into()]); }
pub(crate) fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
pub(crate) fn text(v: &Value) -> String { v.as_str().map(String::from).unwrap_or_else(|| if v.is_null() { String::new() } else { v.to_string() }) }
pub(crate) fn arr(v: &Value) -> &[Value] { v.as_array().map_or(&[], |a| a) }
pub(crate) fn data() -> Value { crate::store::data() }
pub(crate) fn el(tag: &str, class: &str) -> Element {
    let x = doc().create_element(tag).unwrap();
    if !class.is_empty() { x.set_class_name(class) }
    x
}
fn img(src: &str) -> Element {
    let i = el("img", "");
    let _ = i.set_attribute("referrerpolicy", "no-referrer");
    let _ = i.set_attribute("loading", "lazy");
    let _ = i.set_attribute("src", src);
    i
}
fn put_nodes(to: &str, icon: &str, label: &str) {
    let e = id(to);
    e.set_text_content(None);
    if !icon.is_empty() { let _ = e.append_child(&img(icon)); }
    let _ = e.append_with_str_1(label);
}

const HTML: &str = r#"<h3 id="a-title"></h3><div class="body">
<div><label>Siapa yang bisa menggunakan ini?</label><select id="a-who"><option value="all">Semua Orang</option><option value="follower">Hanya Follower</option><option value="subscriber">Hanya Subscriber</option><option value="both">Hanya Follower dan Subscriber</option></select></div>
<div id="a-whonote"><p><small>Follower hanya ada di TikTok. Untuk YouTube, data siapa yang subscribe tidak dibagikan ke aplikasi: "Hanya Subscriber" baru bisa lolos jika live Anda membatasi chat untuk subscriber dan kotak di bawah dicentang. Di TikTok, "Subscriber" berarti pelanggan berbayar TikTok.</small></p><label><input type="checkbox" id="a-subs"> Live YouTube saya memakai mode chat "Subscriber", jadi anggap semua pengirim adalah subscriber</label></div>
<div><label>Ketika apa ini akan dijalankan?</label><select id="a-tr"><option value="follow">[TikTok] Orang follow kamu</option><option value="like">[TikTok] Orang like/sukai kamu (tap-tap)</option><option value="ytlike">[YouTube] Orang like/sukai video/live kamu</option><option value="gift">[TikTok] Orang gift kamu</option><option value="coin">[TikTok] Kirim Gift Dengan Jumlah Tertentu</option><option value="ytgift">[YouTube] Orang memberi kamu hadiah</option><option value="ytjewel">[YouTube] Kirim hadiah dengan jumlah tertentu</option></select></div>
<div id="a-lb"><div><label>Jalankan setiap berapa like?</label><input type="number" id="a-every"></div><p><small>TikTok: dihitung per orang; tap-tap datang berkelompok, jadi 1 berarti setiap kelompok. Isi lebih besar (misalnya 50) supaya tidak terlalu sering. YouTube: dihitung dari total like yang naik; nama orangnya tidak diketahui, jadi pilih Semua Orang.</small></p></div>
<div id="a-gb"><label>Pilih Gift</label><div><div id="a-chosen"></div><input id="a-q" placeholder="Cari gift..."><div id="gl"></div></div></div>
<div id="a-mb"><label>Minimal koin per gift</label><input type="number" id="a-min"></div>
<div id="a-yb"><label>Pilih Gift</label><div id="a-ychosen"></div></div>
<div id="a-jb"><div><label>Minimal jewel (kristal) per gift</label><input type="number" id="a-jew"></div><p><small>Harga diambil dari daftar di bawah. Jika ada harga yang berbeda, pilih gift-nya, ubah harganya, lalu Simpan gift.</small></p></div>
<div id="a-ybox"><label>Daftar gift YouTube &amp; harga jewel</label><input id="a-yq" placeholder="Cari gift atau harga..."><div id="a-ylist" class="keys" style="max-height:260px;overflow:auto"></div><input id="a-nm" placeholder="Nama gift (contoh: Bintang)"><input type="number" id="a-pr" placeholder="Harga jewel (opsional)"><button id="a-add">Simpan gift</button><p><small>Daftar nama dan harga untuk Indonesia; gambar dimuat dari stogia.jp (bukan situs resmi). Gift lain yang dikirim penonton otomatis ditambahkan; bisa juga diketik sendiri.</small></p></div>
<div><label>Akan memicu aksi apa?</label><div id="a-act" class="checks"></div></div>
<div><label>Picu salah satu aksi secara acak</label><div id="a-rnd" class="checks"></div></div>
</div><div class="foot"><button id="a-ok" class="on">Simpan</button><button id="a-no">Batal</button></div>"#;

struct Dlg { d: Value, gifts: Vec<Value>, yt: Vec<Value> }
type Shared = Rc<RefCell<Dlg>>;

fn show_gifts(st: &Shared) {
    let st = st.borrow();
    match st.gifts.iter().find(|g| g["id"] == st.d["giftId"]) {
        Some(g) => put_nodes("a-chosen", s(g, "icon"), &format!(" {} \u{2014} {} koin", s(g, "name"), text(&g["coins"]))),
        None => put_nodes("a-chosen", "", "Belum memilih gift"),
    }
    let list = id("gl");
    list.set_text_content(None);
    if st.gifts.is_empty() { list.set_text_content(Some("Daftar gift kosong. Periksa internet lalu buka ulang aplikasi.")); return }
    let q = val("a-q").to_lowercase();
    for (i, g) in st.gifts.iter().enumerate().filter(|(_, g)| s(g, "name").to_lowercase().contains(&q)) {
        let b = el("button", "");
        let _ = b.set_attribute("data-g", &i.to_string());
        let _ = b.append_child(&img(s(g, "icon")));
        let _ = b.append_with_str_1(&format!(" {} \u{2014} {} koin", s(g, "name"), text(&g["coins"])));
        let _ = list.append_child(&b);
    }
}
fn yt_find(yt: &[Value], name: &str) -> Option<Value> { yt.iter().find(|g| s(g, "name").to_lowercase() == name.to_lowercase()).cloned() }
fn show_yt(st: &Shared) {
    let st = st.borrow();
    let yg = s(&st.d, "ytGift");
    let g = yt_find(&st.yt, yg);
    let label = match yg { "*" => "Gift apa saja".into(), "" => "Belum memilih gift".into(), n => format!(" {n}") };
    put_nodes("a-ychosen", g.as_ref().map_or("", |g| s(g, "icon")), &label);
    if let Some(g) = &g { put("a-nm", s(g, "name")); put("a-pr", &if g["jewels"] == 0 { String::new() } else { text(&g["jewels"]) }) }
    let list = id("a-ylist");
    list.set_text_content(None);
    let add = |label: &str, icon: Option<&str>, key: &str, active: bool| {
        let b = el("button", if active { "on" } else { "" });
        let _ = b.set_attribute("data-y", key);
        match icon { Some("") => { let _ = b.append_with_str_1("\u{1f381}"); } Some(src) => { let _ = b.append_child(&img(src)); } None => {} }
        let _ = b.append_with_str_1(label);
        let _ = list.append_child(&b);
    };
    add("\u{2605} Gift apa saja", None, "*", yg == "*");
    let q = val("a-yq").to_lowercase();
    for g in st.yt.iter().filter(|g| format!("{} {}", s(g, "name"), text(&g["jewels"])).to_lowercase().contains(&q)) {
        let price = if g["jewels"] == 0 || g["jewels"].is_null() { String::new() } else { format!(" \u{2014} {} jewel", text(&g["jewels"])) };
        add(&format!(" {}{price}", s(g, "name")), Some(s(g, "icon")), s(g, "name"), s(g, "name") == yg);
    }
}
fn toggle() {
    let t = val("a-tr");
    for (x, show) in [("a-gb", t == "gift"), ("a-mb", t == "coin"), ("a-yb", t == "ytgift"), ("a-jb", t == "ytjewel"), ("a-lb", t == "like" || t == "ytlike"), ("a-ybox", t == "ytgift" || t == "ytjewel"), ("a-whonote", val("a-who") != "all")] {
        id(x).set_hidden(!show)
    }
}
fn boxes(to: &str, items: &[Value], chosen: &Value) {
    let e = id(to);
    if items.is_empty() { e.set_text_content(Some("Buat interaksi dulu di tab Interaksi.")) }
    for i in items {
        let (label, b) = (el("label", ""), el("input", ""));
        let _ = b.set_attribute("type", "checkbox");
        let _ = b.set_attribute("value", &text(&i["id"]));
        set(&b, "checked", arr(chosen).contains(&i["id"]));
        let _ = label.append_child(&b);
        let _ = label.append_with_str_1(s(i, "name"));
        let _ = e.append_child(&label);
    }
}
fn picked(from: &str) -> Vec<Value> {
    let Ok(list) = id(from).query_selector_all("input") else { return vec![] };
    (0..list.length()).filter_map(|i| list.item(i)).filter(|b| get(b, "checked").is_truthy()).map(|b| get(&b, "value").as_string().unwrap_or_default().into()).collect()
}
pub(crate) fn close() { let d = id("dlg"); call(&d.into(), "close", &[]); }
pub(crate) fn attr(e: &JsValue, name: &str) -> Option<String> {
    let t: Element = get(e, "target").dyn_into().ok()?;
    t.closest(&format!("[{name}]")).ok()??.get_attribute(name)
}

pub fn activity(key: Option<&str>) {
    let all = data();
    let c = &all["C"];
    let old = key.and_then(|k| arr(&c["activities"]).iter().find(|a| text(&a["id"]) == k).cloned());
    let edit = old.is_some();
    let d = old.unwrap_or_else(|| json!({"id": call(&get(&win(), "crypto"), "randomUUID", &[]).as_string(), "enabled":true,"trigger":"gift","actions":[],"random":[],"minCoins":1,"minJewels":1,"who":"all"}));
    id("dlg").set_inner_html(HTML);
    id("a-title").set_text_content(Some(if edit { "Edit Aktivitas" } else { "Aktivitas Baru" }));
    put("a-who", if s(&d, "who").is_empty() { "all" } else { s(&d, "who") });
    put("a-tr", s(&d, "trigger"));
    for (x, k) in [("a-min", "minCoins"), ("a-jew", "minJewels"), ("a-every", "every")] { put(x, &if d[k].is_null() || d[k] == 0 { "1".into() } else { text(&d[k]) }) }
    set(&id("a-subs"), "checked", c["ytSubsChat"] == true);
    boxes("a-act", arr(&c["interactions"]), &d["actions"]);
    boxes("a-rnd", arr(&c["interactions"]), &d["random"]);
    let st: Shared = Rc::new(RefCell::new(Dlg { d, gifts: arr(&all["G"]).to_vec(), yt: arr(&all["Y"]).to_vec() }));
    toggle();
    show_gifts(&st);
    show_yt(&st);
    on("a-tr", "change", |_| toggle());
    on("a-who", "change", |_| toggle());
    let x = st.clone();
    on("a-q", "input", move |_| show_gifts(&x));
    let x = st.clone();
    on("a-yq", "input", move |_| show_yt(&x));
    let x = st.clone();
    on("gl", "click", move |e| {
        let Some(i) = attr(&e, "data-g").and_then(|i| i.parse::<usize>().ok()) else { return };
        { let mut st = x.borrow_mut(); let gid = st.gifts[i]["id"].clone(); st.d["giftId"] = gid; }
        show_gifts(&x)
    });
    let x = st.clone();
    on("a-ylist", "click", move |e| {
        let Some(name) = attr(&e, "data-y") else { return };
        if name == "*" { put("a-nm", ""); put("a-pr", "") }
        x.borrow_mut().d["ytGift"] = name.into();
        show_yt(&x)
    });
    let x = st.clone();
    on("a-add", "click", move |_| {
        let name = val("a-nm").trim().to_string();
        if name.is_empty() { return alert("Isi nama gift") }
        let o = Object::new();
        set(&o, "method", "POST");
        set(&o, "body", json!({"name": name, "jewels": val("a-pr").parse::<f64>().unwrap_or(0.0)}).to_string());
        let x = x.clone();
        // simpan, lalu ambil daftar terbaru
        let loaded = func(move |j: JsValue| {
            let text = js_sys::JSON::stringify(&j).ok().and_then(|t| t.as_string()).unwrap_or_default();
            let n: Value = serde_json::from_str(&text).unwrap_or_default();
            {
                let mut st = x.borrow_mut();
                st.yt = arr(&n["ytGifts"]).to_vec();
                if let Some(g) = yt_find(&st.yt, &name) { st.d["ytGift"] = g["name"].clone() }
            }
            show_yt(&x)
        });
        let json = func(move |r: JsValue| { call(&call(&r, "json", &[]), "then", &[loaded.clone().into()]); });
        let saved = func(move |r: JsValue| {
            if get(&r, "ok") == false { call(&call(&r, "text", &[]), "then", &[func(|t| { call(&win(), "alert", &[t]); }).into()]); }
            else { call(&call(&win(), "fetch", &["/api/data".into()]), "then", &[json.clone().into()]); }
        });
        call(&call(&win(), "fetch", &["/api/ytgift".into(), o.into()]), "then", &[saved.into()]);
    });
    on("a-no", "click", |_| close());
    on("a-ok", "click", move |_| {
        let st = st.borrow();
        let mut d = st.d.clone();
        let t = val("a-tr");
        if (t == "gift" && text(&d["giftId"]).is_empty()) || (t == "ytgift" && s(&d, "ytGift").is_empty()) { return alert("Pilih gift") }
        let (act, rnd) = (picked("a-act"), picked("a-rnd"));
        if act.is_empty() && rnd.is_empty() { return alert("Centang minimal satu aksi di \"Akan memicu aksi apa?\"") }
        let num = |x: &str| (val(x).parse::<f64>().unwrap_or(1.0).round() as i64).max(1);
        d["trigger"] = t.into();
        d["who"] = val("a-who").into();
        d["minCoins"] = num("a-min").into();
        d["minJewels"] = num("a-jew").into();
        d["every"] = num("a-every").into();
        d["actions"] = act.into();
        d["random"] = rnd.into();
        // ambil data terbaru supaya gift yang baru disimpan tidak tertimpa
        let mut c = data()["C"].clone();
        c["ytSubsChat"] = checked("a-subs").into();
        if let Some(list) = c["activities"].as_array_mut() {
            match list.iter().position(|a| a["id"] == d["id"]) { Some(i) => list[i] = d, None => list.push(d) }
        }
        close();
        crate::store::commit(c);
    });
    call(&id("dlg").into(), "showModal", &[]);
}
