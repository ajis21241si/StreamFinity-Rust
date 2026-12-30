//! Halaman utama, bagian 3: menu Fitur Interaksi / Fitur Stream Chat dan pengaturan Stream Chat
use crate::dialog::{call, func, get, id, set, win};
use js_sys::Object;
use serde_json::{json, Map, Value};
use wasm_bindgen::JsValue;

/// Centang yang aktif bila belum pernah disimpan
const ON: [&str; 8] = ["member", "follow", "share", "showViewers", "showLikes", "showTotal", "showFans", "appStripe"];
/// Centang yang mati bila belum pernah disimpan
const OFF: [&str; 2] = ["ovStroke", "ovStripe"];
const VALUES: [&str; 4] = ["bg", "size", "weight", "ytMode"];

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
}
fn save() {
    let mut v = Map::new();
    for k in ON.iter().chain(&OFF) { v.insert(k.to_string(), get(&id(k), "checked").is_truthy().into()); }
    for k in VALUES {
        let x = get(&id(k), "value").as_string().unwrap_or_default();
        v.insert(k.into(), match x.parse::<f64>() { Ok(n) if n.fract() == 0.0 => json!(n as i64), Ok(n) => json!(n), Err(_) => json!(x) });
    }
    let o = Object::new();
    set(&o, "method", "POST");
    set(&o, "body", Value::from(v).to_string());
    call(&win(), "fetch", &["/api/chat/style".into(), o.into()]);
}
pub fn start() -> Result<(), JsValue> {
    on("m-int", "click", |_| menu(false));
    on("m-chat", "click", |_| menu(true));
    for k in ON.iter().chain(&OFF).chain(&VALUES).copied() { on(k, "input", |_| save()) }
    let origin = win().location().origin()?;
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
