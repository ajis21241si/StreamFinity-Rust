//! Data halaman utama, simpan, notifikasi kecil, tes interaksi (tidak ada lagi JavaScript buatan tangan)
use crate::dialog::{call, func, get, id, set, win};
use js_sys::{Array, Object, Reflect};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use wasm_bindgen::prelude::*;

thread_local! {
    static DATA: RefCell<Value> = RefCell::default();
    static TIMER: Cell<i32> = Cell::new(0);
    static TESTING: Cell<bool> = Cell::new(false);
}
pub fn data() -> Value { DATA.with_borrow(Clone::clone) }
pub fn set_piper(ok: bool) { DATA.with_borrow_mut(|d| d["PIPER"] = ok.into()) }
fn then(p: &JsValue, f: impl FnMut(JsValue) + 'static) { call(p, "then", &[func(f).into()]); }
fn post(url: &str, body: &str) -> JsValue {
    let o = Object::new();
    set(&o, "method", "POST");
    set(&o, "body", body);
    call(&win(), "fetch", &[url.into(), o.into()])
}
fn parse(j: &JsValue) -> Value { js_sys::JSON::stringify(j).ok().and_then(|t| t.as_string()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn later(ms: i32, f: impl FnOnce() + 'static) -> i32 {
    win().set_timeout_with_callback_and_timeout_and_arguments_0(wasm_bindgen::JsCast::unchecked_ref(&Closure::once_into_js(f)), ms).unwrap_or(0)
}
pub fn commit(c: Value) {
    let body = c.to_string();
    DATA.with_borrow_mut(|d| d["C"] = c);
    then(&post("/api/config", &body), |r| if get(&r, "ok") == false {
        then(&call(&r, "text", &[]), |t| { call(&win(), "alert", &[t]); })
    });
    crate::list::draw()
}
pub fn toast(kind: &str, text: &str) {
    let t = id("toast");
    win().clear_timeout_with_handle(TIMER.get());
    t.set_class_name(kind);
    t.set_text_content(Some(text));
    // popover: tetap terlihat di atas dialog
    let el: JsValue = t.into();
    if call(&el, "matches", &[":popover-open".into()]).is_truthy() { call(&el, "hidePopover", &[]); }
    call(&el, "showPopover", &[]);
    if kind != "wait" { TIMER.set(later(5000, move || { call(&el, "hidePopover", &[]); })) }
}
fn send(url: String, body: Value) {
    let done = |kind: &str, m: &str| { TESTING.set(false); toast(kind, m) };
    let ok = func(move |r: JsValue| {
        let good = get(&r, "ok") == true;
        then(&call(&r, if good { "json" } else { "text" }, &[]), move |x| {
            if good { done("ok", &get(&x, "msg").as_string().unwrap_or_default()) } else { done("fail", &format!("Gagal: {}", x.as_string().unwrap_or_default())) }
        })
    });
    let err = func(move |_| done("fail", "Gagal: aplikasi tidak merespons. Tutup lalu buka lagi StreamFinity."));
    call(&post(&url, &body.to_string()), "then", &[ok.into(), err.into()]);
}
/// jeda agar pengguna sempat klik jendela tujuan
fn countdown(s: u32, url: String, body: Value) {
    if s == 0 { toast("wait", "Keystroke Pending (Only for testing)"); return send(url, body) }
    toast("wait", &format!("Keystroke Pending (Only for testing) - klik Notepad atau game... {s}"));
    later(1000, move || countdown(s - 1, url, body));
}
pub fn run_test(url: &str, body: Value, has_keys: bool) {
    if TESTING.replace(true) { return }
    if has_keys { countdown(3, url.into(), body) } else { send(url.into(), body) }
}
fn fetch_data(f: impl Fn(Value) + Clone + 'static) {
    then(&call(&win(), "fetch", &["/api/data".into()]), move |r| {
        let f = f.clone();
        then(&call(&r, "json", &[]), move |j| f(parse(&j)))
    })
}
pub fn start() -> Result<(), JsValue> {
    let dlg: JsValue = id("dlg").into();
    let d = dlg.clone();
    call(&dlg, "addEventListener", &["close".into(), func(move |_| { call(&d, "replaceChildren", &[]); }).into()]);
    fetch_data(|d| {
        DATA.with_borrow_mut(|x| *x = json!({"C":d["config"],"G":d["gifts"],"Y":d["ytGifts"],"S":d["state"],"SFX":d["sfx"],"PIPER":d["piper"]}));
        crate::list::draw()
    });
    let es = web_sys::EventSource::new("/events")?;
    let f = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(|e: web_sys::MessageEvent| {
        let m: Value = e.data().as_string().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        if let Some(sound) = m["sound"].as_str() {
            let audio: js_sys::Function = get(&win(), "Audio").into();
            let a = Reflect::construct(&audio, &Array::of1(&format!("/media/{}", String::from(js_sys::encode_uri_component(sound))).into())).unwrap_or_default();
            set(&a, "volume", m["volume"].as_f64().unwrap_or(60.0) / 100.0);
            let fail = func(|_| toast("fail", "Audio diblokir: klik sekali di jendela aplikasi"));
            call(&call(&a, "play", &[]), "catch", &[fail.into()]);
        }
        if m["say"].is_object() { crate::say::push(&m["say"]) }
        if m["state"].is_object() {
            let state = m["state"].clone();
            DATA.with_borrow_mut(|d| d["S"] = state);
            fetch_data(|n| {
                DATA.with_borrow_mut(|d| { d["G"] = n["gifts"].clone(); d["Y"] = n["ytGifts"].clone() });
                crate::list::draw()
            });
            crate::list::draw()
        }
    });
    es.set_onmessage(Some(wasm_bindgen::JsCast::unchecked_ref(f.as_ref())));
    f.forget();
    Ok(())
}
