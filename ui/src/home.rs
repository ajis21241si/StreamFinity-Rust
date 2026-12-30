//! Halaman utama, bagian 1: koneksi, status, tombol Stream Chat, Log aktivitas
use js_sys::{Array, Function, Object, Reflect};
use serde_json::{json, Value};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Document, EventSource, HtmlElement, MessageEvent};

/// (platform, kolom input, tombol, teks status)
const CONN: [(&str, &str, &str, &str); 3] = [("tt", "user", "con", "st"), ("yt", "yt", "ycon", "yst"), ("ig", "ig", "icon", "ist")];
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

/// POST; pesan error dari server ditampilkan sebagai alert
fn api(url: &str, body: Value) {
    let o = Object::new();
    set(&o, "method", "POST");
    set(&o, "body", body.to_string());
    let show = func(|text| {
        call(&win(), "alert", &[text]);
        call(&get(&win(), "native"), "refocus", &[]);
    });
    let check = func(move |r: JsValue| if get(&r, "ok") == false { call(&call(&r, "text", &[]), "then", &[show.clone().into()]); });
    call(&call(&win(), "fetch", &[url.into(), o.into()]), "then", &[check.into()]);
}
fn part<'a>(s: &'a Value, p: &str) -> &'a Value { if p == "tt" { s } else { &s[p] } }
fn draw(s: &Value) {
    for (p, input, button, status) in CONN {
        let c = part(s, p);
        let (connected, busy) = (c["connected"] == true, c["busy"] == true);
        let text = c[if p == "tt" { "status" } else { "text" }].as_str().unwrap_or("");
        id(status).set_text_content(Some(if text == "Belum terhubung" { "" } else { text }));
        let field: JsValue = id(input).into();
        let saved = s[match p { "tt" => "user", "yt" => "ytUser", _ => "igUser" }].as_str().unwrap_or("");
        if connected || get(&field, "value").as_string().unwrap_or_default().is_empty() { set(&field, "value", saved) }
        set(&field, "disabled", connected || busy);
        let b = id(button);
        b.set_class_name(if connected { "off" } else { "on" });
        b.set_text_content(Some(if connected { "Disconnect" } else if busy { "Batalkan" } else { "Connect" }));
    }
    let any = CONN.iter().any(|c| part(s, c.0)["connected"] == true);
    let chat: JsValue = id("chatbtn").into();
    set(&chat, "disabled", !any);
    set(&chat, "title", if any { "Tampilkan chat mengambang" } else { "Hubungkan TikTok atau YouTube dulu" });
}
pub fn start() -> Result<(), JsValue> {
    let state = Rc::new(RefCell::new(json!({})));
    for (p, input, button, _) in CONN {
        let s = state.clone();
        on(&id(button), "click", move |_| {
            let v = s.borrow();
            let c = part(&v, p);
            if c["connected"] == true || c["busy"] == true { api("/api/disconnect", json!({"platform": p})) }
            else { api("/api/connect", json!({"platform": p, "input": get(&id(input), "value").as_string().unwrap_or_default()})) }
        });
        on(&id(input), "keydown", move |e| if get(&e, "key") == "Enter" { id(button).click() });
    }
    on(&id("perfbtn"), "click", |_| {
        if call(&win(), "confirm", &["Tes otomatis sekitar 40 detik. Mouse akan bergerak sendiri, jangan disentuh (Esc = batal). Jangan dijalankan saat live. Lanjut?".into()]).is_truthy() { api("/api/perf", json!({})) }
    });
    on(&id("chatbtn"), "click", |_| api("/api/window", json!({"action":"chat"})));
    crate::list::start()?;
    crate::settings::start()?;
    crate::store::start()?;
    let es = EventSource::new("/events")?;
    let f = Closure::<dyn FnMut(MessageEvent)>::new(move |e: MessageEvent| {
        let m: Value = e.data().as_string().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        if let Some(line) = m["log"].as_str() {
            let log = id("log");
            if let Ok(d) = doc().create_element("div") {
                d.set_text_content(Some(line));
                let _ = log.insert_before(&d, log.first_child().as_ref());
            }
            while log.child_element_count() > 50 { if let Some(x) = log.last_element_child() { x.remove() } }
        }
        if m["state"].is_object() {
            draw(&m["state"]);
            *state.borrow_mut() = m["state"].clone();
        }
    });
    es.set_onmessage(Some(f.as_ref().unchecked_ref()));
    f.forget();
    Ok(())
}
