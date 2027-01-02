//! Halaman utama, bagian 2: tab, daftar Interaksi/Aktivitas, Link Overlay
use js_sys::{Array, Function, Reflect};
use serde_json::{json, Value};
use std::{cell::RefCell, collections::HashSet};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Document, Element, HtmlElement};

#[derive(Default)]
struct View { tab: String, sel: Option<HashSet<String>> }
thread_local! { static V: RefCell<View> = RefCell::default(); }
fn win() -> web_sys::Window { web_sys::window().unwrap() }
fn doc() -> Document { win().document().unwrap() }
fn id(x: &str) -> HtmlElement { doc().get_element_by_id(x).unwrap().unchecked_into() }
fn get(o: &JsValue, k: &str) -> JsValue { Reflect::get(o, &k.into()).unwrap_or_default() }
fn set(o: &JsValue, k: &str, v: impl Into<JsValue>) { let _ = Reflect::set(o, &k.into(), &v.into()); }
fn call(o: &JsValue, k: &str, args: &[JsValue]) -> JsValue {
    let a: Array = args.iter().collect();
    get(o, k).dyn_into::<Function>().ok().and_then(|f| f.apply(o, &a).ok()).unwrap_or_default()
}
fn text(v: &Value) -> String { v.as_str().map(String::from).unwrap_or_else(|| if v.is_null() { String::new() } else { v.to_string() }) }
fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn arr(v: &Value) -> &[Value] { v.as_array().map_or(&[], |a| a) }
fn el(tag: &str, class: &str, content: &str) -> HtmlElement {
    let x: HtmlElement = doc().create_element(tag).unwrap().unchecked_into();
    if !class.is_empty() { x.set_class_name(class) }
    if !content.is_empty() { x.set_text_content(Some(content)) }
    x
}
fn add(to: &Element, c: &Element) { let _ = to.append_child(c); }
fn button(label: &str, title: &str, act: &str, key: &str) -> HtmlElement {
    let b = el("button", if act == "del" { "del" } else { "" }, label);
    if !title.is_empty() { b.set_title(title) }
    let _ = b.set_attribute("data-a", act);
    let _ = b.set_attribute("data-id", key);
    b
}
fn checkbox(act: &str, key: &str, title: &str, checked: bool) -> HtmlElement {
    let c = button("", title, act, key);
    let i = el("input", "", "");
    for n in ["data-a", "data-id", "title"] { let _ = i.set_attribute(n, &c.get_attribute(n).unwrap_or_default()); }
    set(&i, "type", "checkbox");
    set(&i, "checked", checked);
    i
}
const TR: [(&str, &str); 7] = [("follow", "[TikTok] Orang follow kamu"), ("like", "[TikTok] Orang like/sukai kamu (tap-tap)"), ("ytlike", "[YouTube] Orang like/sukai video/live kamu"), ("gift", "[TikTok] Orang gift kamu"), ("coin", "[TikTok] Kirim Gift Dengan Jumlah Tertentu"), ("ytgift", "[YouTube] Orang memberi kamu hadiah"), ("ytjewel", "[YouTube] Kirim hadiah dengan jumlah tertentu")];
const WHO: [(&str, &str); 4] = [("all", "Semua Orang"), ("follower", "Hanya Follower"), ("subscriber", "Hanya Subscriber"), ("both", "Hanya Follower dan Subscriber")];
fn label(t: &[(&str, &str)], k: &str) -> String { t.iter().find(|x| x.0 == k).map_or(t[0].1, |x| x.1).into() }
fn data() -> Option<Value> { Some(crate::store::data()).filter(|d| d["C"].is_object()) }
fn commit(c: &Value) { crate::store::commit(c.clone()) }
fn gift_of<'a>(d: &'a Value, a: &Value) -> Option<&'a Value> {
    if a["trigger"] == "ytgift" { arr(&d["Y"]).iter().find(|g| s(g, "name").to_lowercase() == s(a, "ytGift").to_lowercase()) }
    else { arr(&d["G"]).iter().find(|g| g["id"] == a["giftId"]) }
}
fn linked(a: &Value) -> impl Iterator<Item = &Value> { arr(&a["actions"]).iter().chain(arr(&a["random"])) }

fn item_row(row: &Element, x: &Value) {
    let key = text(&x["id"]);
    let audio = s(x, "audio");
    let has = |k: &str| !matches!(&x[k], Value::Null | Value::Bool(false)) && x[k] != "";
    let mut info = vec![format!("Screen {}", text(&x["screen"])), format!("{} detik", text(&x["duration"]))];
    if !audio.is_empty() { info.push(audio.strip_prefix("sfx-").map_or("Suara".into(), |a| format!("SFX {}", a.strip_suffix(".mp3").unwrap_or(a)))) }
    if has("video") { info.push("Video".into()) }
    if has("image") { info.push("Gambar".into()) }
    if has("alert") { info.push(format!("Alert \"{}\"", s(x, "alert"))) }
    if has("tts") { info.push(format!("TTS \"{}\"", s(x, "tts"))) }
    let keys = s(&x["keys"], "text");
    if !keys.is_empty() { info.push(format!("Tombol {}", keys.replace('\n', ", "))) }
    let box_ = el("div", "grow", "");
    add(&box_, &el("b", "", s(x, "name")));
    add(&box_, &el("br", "", ""));
    add(&box_, &el("small", "", &info.join(" \u{2022} ")));
    add(row, &box_);
    add(row, &button("\u{25b6}", "Tes", "test", &key));
    add(row, &button("\u{29c9}", "Duplikat", "dup", &key));
}
fn activity_row(row: &Element, d: &Value, a: &Value) {
    let key = text(&a["id"]);
    let t = s(a, "trigger");
    add(row, &checkbox("enable", &key, "Aktif", a["enabled"] == true));
    let box_ = el("div", "grow", "");
    add(&box_, &el("b", "", &format!("{} ", label(&TR, t))));
    let g = gift_of(d, a);
    if let Some(icon) = g.map(|g| s(g, "icon")).filter(|i| !i.is_empty() && (t == "gift" || t == "ytgift")) {
        let img = el("img", "", "");
        set(&img, "referrerPolicy", "no-referrer");
        set(&img, "src", icon);
        add(&box_, &img);
    }
    let what = match t {
        "gift" => format!(" {}", g.map(|g| s(g, "name")).filter(|n| !n.is_empty()).map_or_else(|| text(&a["giftId"]), String::from)),
        "ytgift" => format!(" {}", if a["ytGift"] == "*" { "Gift apa saja" } else { s(a, "ytGift") }),
        "coin" => format!("\u{2265} {} koin", text(&a["minCoins"])),
        "ytjewel" => format!("\u{2265} {} jewel (kristal)", text(&a["minJewels"])),
        _ => String::new(),
    };
    let _ = box_.append_with_str_1(&what);
    add(&box_, &el("br", "", ""));
    let names: Vec<&str> = linked(a).filter_map(|i| arr(&d["C"]["interactions"]).iter().find(|x| &x["id"] == i)).map(|x| s(x, "name")).filter(|n| !n.is_empty()).collect();
    let names = if names.is_empty() { "\u{26a0} BELUM ADA AKSI, tidak akan jalan".into() } else { names.join(", ") };
    add(&box_, &el("small", "", &format!("{} \u{2022} {names}", label(&WHO, s(a, "who")))));
    add(row, &box_);
    add(row, &button("\u{25b6}", "Tes aktivitas", "test", &key));
}
pub(crate) fn draw() {
    let Some(d) = data() else { return };
    let (c, online) = (&d["C"], arr(&d["S"]["online"]));
    V.with_borrow(|v| {
        let tab = v.tab.as_str();
        let tabs = id("tabs");
        tabs.set_text_content(None);
        for (k, t) in [("i", format!("Interaksi {}", arr(&c["interactions"]).len())), ("a", format!("Aktivitas {}", arr(&c["activities"]).len())), ("o", format!("Link Overlay {}/10", online.len()))] {
            let b = el("button", if tab == k { "on" } else { "" }, &t);
            let _ = b.set_attribute("data-tab", k);
            add(&tabs, &b);
        }
        for x in ["new", "sort", "find", "pick"] { id(x).set_hidden(tab == "o") }
        id("pick").set_text_content(Some(if v.sel.is_some() { "Batal pilih" } else { "Pilih" }));
        id("rm").set_hidden(v.sel.is_none());
        id("rm").set_text_content(Some(&format!("Hapus terpilih ({})", v.sel.as_ref().map_or(0, |x| x.len()))));
        id("new").set_text_content(Some(if tab == "i" { "+ Interaksi" } else { "+ Aktivitas" }));
        let list = id("list");
        list.set_text_content(None);
        if tab == "o" {
            let origin = "http://localtest.me:3777"; // diterima OBS dan TikTok LIVE Studio
            for n in 1..=10 {
                let row = el("div", "row", "");
                let url = format!("{origin}/overlay?screen={n}");
                add(&row, &el("b", "", &format!("Screen {n}")));
                add(&row, &el("small", "", if online.iter().any(|x| x == n) { "Online" } else { "Offline" }));
                let i = el("input", "grow", "");
                set(&i, "value", url.as_str());
                set(&i, "readOnly", true);
                add(&row, &i);
                add(&row, &button("Salin", "", "copy", &url));
                add(&list, &row);
            }
            return;
        }
        let find = get(&id("find"), "value").as_string().unwrap_or_default().to_lowercase();
        for x in arr(&c[if tab == "i" { "interactions" } else { "activities" }]) {
            let key = text(&x["id"]);
            let row = el("div", "row", "");
            if let Some(sel) = &v.sel {
                let pick = checkbox("select", &key, "Pilih untuk dihapus", sel.contains(&key));
                let _ = pick.set_attribute("style", "accent-color:#f55");
                add(&row, &pick);
            }
            if tab == "i" { item_row(&row, x) } else { activity_row(&row, &d, x) }
            add(&row, &button("\u{270f}\u{fe0f}", "Edit", "edit", &key));
            add(&row, &button("\u{1f5d1}", "Hapus", "del", &key));
            row.set_hidden(!row.text_content().unwrap_or_default().to_lowercase().contains(&find));
            add(&list, &row);
        }
    })
}
fn confirm(m: &str) -> bool { call(&win(), "confirm", &[m.into()]).is_truthy() }
fn action(act: &str, key: &str, target: &JsValue) {
    if act == "copy" { call(&get(&get(&win(), "navigator"), "clipboard"), "writeText", &[key.into()]); return }
    let Some(mut d) = data() else { return };
    let tab = V.with_borrow(|v| v.tab.clone());
    let list = if tab == "i" { "interactions" } else { "activities" };
    let Some(i) = arr(&d["C"][list]).iter().position(|x| text(&x["id"]) == key) else { return };
    let x = d["C"][list][i].clone();
    match act {
        "edit" => { if tab == "i" { crate::interaction::open(Some(key)) } else { crate::dialog::activity(Some(key)) } }
        "del" => if confirm("Hapus?") { if let Some(a) = d["C"][list].as_array_mut() { a.remove(i); } commit(&d["C"]) },
        "dup" => {
            let mut copy = x.clone();
            copy["id"] = call(&get(&win(), "crypto"), "randomUUID", &[]).as_string().unwrap_or_default().into();
            copy["name"] = format!("{} (salinan)", s(&x, "name")).into();
            if let Some(a) = d["C"][list].as_array_mut() { a.push(copy) }
            commit(&d["C"])
        }
        "enable" => { d["C"][list][i]["enabled"] = get(target, "checked").is_truthy().into(); commit(&d["C"]) }
        "select" => {
            V.with_borrow_mut(|v| if let Some(sel) = &mut v.sel { if get(target, "checked").is_truthy() { sel.insert(key.into()); } else { sel.remove(key); } });
            draw()
        }
        "test" => {
            let has_keys = |it: &Value| !s(&it["keys"], "text").is_empty();
            let (url, keys) = if tab == "i" { ("/api/test", has_keys(&x)) } else { ("/api/testact", linked(&x).any(|id| arr(&d["C"]["interactions"]).iter().any(|it| &it["id"] == id && has_keys(it)))) };
            crate::store::run_test(url, json!({"id": x["id"]}), keys);
        }
        _ => {}
    }
}
fn delegate(on: &str, event: &str, f: impl FnMut(web_sys::Event) + 'static) -> Result<(), JsValue> {
    let c = Closure::<dyn FnMut(web_sys::Event)>::new(f);
    id(on).add_event_listener_with_callback(event, c.as_ref().unchecked_ref())?;
    c.forget();
    Ok(())
}
fn attr(e: &web_sys::Event, name: &str) -> Option<(String, Element)> {
    let t: Element = e.target()?.dyn_into().ok()?;
    let t = t.closest(&format!("[{name}]")).ok()??;
    Some((t.get_attribute(name)?, t))
}
pub fn start() -> Result<(), JsValue> {
    V.with_borrow_mut(|v| v.tab = "i".into());
    delegate("tabs", "click", |e| if let Some((tab, _)) = attr(&e, "data-tab") {
        V.with_borrow_mut(|v| { v.tab = tab; v.sel = None });
        draw()
    })?;
    delegate("list", "click", |e| if let Some((act, t)) = attr(&e, "data-a") {
        if act != "enable" && act != "select" { action(&act, &t.get_attribute("data-id").unwrap_or_default(), &t) }
    })?;
    delegate("list", "change", |e| if let Some((act, t)) = attr(&e, "data-a") {
        action(&act, &t.get_attribute("data-id").unwrap_or_default(), &t)
    })?;
    delegate("find", "input", |_| draw())?;
    delegate("pick", "click", |_| { V.with_borrow_mut(|v| v.sel = if v.sel.is_some() { None } else { Some(HashSet::new()) }); draw() })?;
    delegate("rm", "click", |_| {
        let (tab, sel) = V.with_borrow(|v| (v.tab.clone(), v.sel.clone().unwrap_or_default()));
        if sel.is_empty() || !confirm(&format!("Hapus {} item?", sel.len())) { return }
        let Some(mut d) = data() else { return };
        if let Some(a) = d["C"][if tab == "i" { "interactions" } else { "activities" }].as_array_mut() { a.retain(|x| !sel.contains(&text(&x["id"]))) }
        V.with_borrow_mut(|v| v.sel = None);
        commit(&d["C"])
    })?;
    delegate("new", "click", |_| { if V.with_borrow(|v| v.tab == "i") { crate::interaction::open(None) } else { crate::dialog::activity(None) } })?;
    delegate("sort", "click", |_| {
        let Some(mut d) = data() else { return };
        let tab = V.with_borrow(|v| v.tab.clone());
        let list = if tab == "i" { "interactions" } else { "activities" };
        let key = |x: &Value| -> String {
            if tab == "i" { return text(&x["name"]) }
            let g = arr(&d["G"]).iter().find(|g| g["id"] == x["giftId"]).map(|g| s(g, "name").to_string());
            let extra = [Some(text(&x["ytGift"])), g, Some(text(&x["minJewels"])), Some(text(&x["minCoins"]))].into_iter().flatten().find(|v| !v.is_empty()).unwrap_or_default();
            format!("{}{extra}", label(&TR, s(x, "trigger")))
        };
        let mut items = arr(&d["C"][list]).to_vec();
        let o = js_sys::Object::new();
        set(&o, "numeric", true);
        let collator = js_sys::Intl::Collator::new(&Array::of1(&"id".into()), &o).compare();
        items.sort_by(|a, b| collator.call2(&JsValue::NULL, &key(a).into(), &key(b).into()).ok().and_then(|n| n.as_f64()).unwrap_or(0.0).total_cmp(&0.0));
        d["C"][list] = items.into();
        commit(&d["C"])
    })?;
    draw();
    Ok(())
}
