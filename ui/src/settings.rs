//! Halaman utama, bagian 3: menu Fitur Interaksi / Fitur Stream Chat dan pengaturan Stream Chat
use crate::dialog::{call, func, get, id, set, win};
use js_sys::Object;
use serde_json::{json, Map, Value};
use wasm_bindgen::JsValue;

/// Centang yang aktif bila belum pernah disimpan
const ON: [&str; 9] = ["ttsName", "member", "follow", "share", "showViewers", "showLikes", "showTotal", "showFans", "appStripe"];
/// Centang yang mati bila belum pernah disimpan
const OFF: [&str; 3] = ["ttsOn", "ovStroke", "ovStripe"];
const VALUES: [&str; 5] = ["ttsVoice", "bg", "size", "weight", "ytMode"];

fn on(x: &str, name: &str, f: impl FnMut(JsValue) + 'static) {
    let e: JsValue = id(x).into();
    call(&e, "addEventListener", &[name.into(), func(f).into()]);
}
fn menu(chat: bool) {
    id("int").set_hidden(chat);
    id("sc").set_hidden(!chat);
    id("m-int").set_class_name(if chat { "" } else { "on" });
    id("m-chat").set_class_name(if chat { "on" } else { "" });
}
/// tampilkan pengaturan yang tersimpan di server
fn show(v: &Value) {
    for k in ON { set(&id(k), "checked", v[k] != false) }
    for k in OFF { set(&id(k), "checked", v[k] == true) }
    for k in VALUES {
        let text = match &v[k] { Value::Null => continue, Value::String(s) => s.clone(), x => x.to_string() };
        set(&id(k), "value", text)
    }
    if let Some(t) = v["ttsBlock"].as_str() {
        if get(&get(&win(), "document"), "activeElement") != JsValue::from(id("ttsBlock")) { set(&id("ttsBlock"), "value", t) }
    }
    if v["ttsOn"] != true { crate::say::stop() }
    voice_extras();
}
/// tombol unduh hanya untuk suara offline, kotak key hanya untuk Gemini
fn voice_extras() {
    let voice = get(&id("ttsVoice"), "value").as_string().unwrap_or_default();
    id("ttsGem").set_hidden(!voice.starts_with("gemini"));
    id("ttsDl").set_hidden(voice != "piper");
    let field: JsValue = id("ttsKey").into();
    let saved = crate::store::data()["C"]["geminiKey"].as_str().unwrap_or("").to_string();
    if get(&field, "value").as_string().unwrap_or_default().is_empty() { set(&field, "value", saved.as_str()) }
}
fn post(url: &str, body: &str) -> JsValue {
    let o = Object::new();
    set(&o, "method", "POST");
    set(&o, "body", body);
    call(&win(), "fetch", &[url.into(), o.into()])
}
fn save() {
    let mut v = Map::new();
    for k in ON.iter().chain(&OFF) { v.insert(k.to_string(), get(&id(k), "checked").is_truthy().into()); }
    for k in VALUES {
        let x = get(&id(k), "value").as_string().unwrap_or_default();
        v.insert(k.into(), match x.parse::<f64>() { Ok(n) if n.fract() == 0.0 => json!(n as i64), Ok(n) => json!(n), Err(_) => json!(x) });
    }
    v.insert("ttsBlock".into(), get(&id("ttsBlock"), "value").as_string().unwrap_or_default().into());
    post("/api/chat/style", &Value::from(v).to_string());
    voice_extras();
}
pub fn start() -> Result<(), JsValue> {
    on("m-int", "click", |_| menu(false));
    on("m-chat", "click", |_| menu(true));
    for k in ON.iter().chain(&OFF).chain(&VALUES).copied() { on(k, "input", |_| save()) }
    on("ttsBlock", "change", |_| save());
    on("ttsKey", "focus", |_| voice_extras());
    on("ttsKey", "change", |_| {
        let mut c = crate::store::data()["C"].clone();
        if !c.is_object() { return }
        c["geminiKey"] = get(&id("ttsKey"), "value").as_string().unwrap_or_default().trim().into();
        crate::store::commit(c);
    });
    on("ttsTest", "click", |_| {
        let voice = get(&id("ttsVoice"), "value").as_string().unwrap_or_default();
        crate::say::push(&json!({"text": "Budi, halo, ini tes suara komentar", "voice": voice}));
    });
    on("ttsDl", "click", |_| {
        crate::store::toast("wait", "Mengunduh suara offline, sekitar 90 MB...");
        let done = func(|r: JsValue| if get(&r, "ok") == true { crate::store::set_piper(true); crate::store::toast("ok", "Suara offline siap") } else { crate::store::toast("fail", "Unduhan gagal, lihat Log aktivitas") });
        call(&post("/api/piper", "{}"), "then", &[done.into()]);
    });
    let origin = "http://localtest.me:3777"; // diterima OBS dan TikTok LIVE Studio
    for (input, button, path) in [("link", "copy", "/chat-overlay"), ("link2", "copy2", "/live-stats")] {
        let url = format!("{origin}{path}");
        set(&id(input), "value", url.as_str());
        on(button, "click", move |_| {
            let clip = get(&get(&win(), "navigator"), "clipboard");
            let done = func(move |_| id(button).set_text_content(Some("Tersalin")));
            call(&call(&clip, "writeText", &[url.as_str().into()]), "then", &[done.into()]);
        });
    }
    let es = web_sys::EventSource::new("/chat-events")?;
    let es: JsValue = es.into();
    let style = func(|e: JsValue| {
        if let Some(v) = get(&e, "data").as_string().and_then(|t| serde_json::from_str::<Value>(&t).ok()) { show(&v) }
    });
    call(&es, "addEventListener", &["style".into(), style.into()]);
    Ok(())
}
