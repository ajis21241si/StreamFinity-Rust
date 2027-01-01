//! Overlay notifikasi (overlay.html) dalam Rust: tampil satu per satu, gift didahulukan
use serde_json::Value;
use std::{cell::RefCell, collections::VecDeque, rc::Rc};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Document, EventSource, HtmlAudioElement, HtmlElement, HtmlMediaElement, MessageEvent};

struct Current { id: u32, p: Value, el: HtmlElement, media: Vec<HtmlMediaElement>, time_up: bool, spoken: bool, timer: i32 }
#[derive(Default)]
struct State { gifts: VecDeque<Value>, others: VecDeque<Value>, current: Option<Current>, speech: VecDeque<(Value, Option<u32>)>, talking: bool, id: u32 }
thread_local! { static S: RefCell<State> = RefCell::default(); }

fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn has(v: &Value, k: &str) -> bool { !s(v, k).is_empty() }
fn num(v: &Value) -> Option<f64> { v.as_f64().or_else(|| v.as_str()?.parse().ok()) }
fn win() -> web_sys::Window { web_sys::window().unwrap() }
fn doc() -> Document { win().document().unwrap() }
fn later(ms: i32, f: impl FnOnce() + 'static) -> i32 {
    win().set_timeout_with_callback_and_timeout_and_arguments_0(Closure::once_into_js(f).unchecked_ref(), ms).unwrap_or(0)
}
fn sound(m: HtmlMediaElement, p: &Value) -> HtmlMediaElement {
    m.set_volume((num(&p["volume"]).unwrap_or(60.0) / 100.0).clamp(0.0, 1.0));
    if let Ok(pr) = m.play() {
        let ignore = Closure::<dyn FnMut(JsValue)>::new(|_| {});
        let _ = pr.catch(&ignore);
        ignore.forget();
    }
    m
}
fn audio(src: &str) -> Option<HtmlMediaElement> { HtmlAudioElement::new_with_src(src).ok().map(Into::into) }

/// TTS bergantian, tidak saling tumpuk
fn talk() {
    let Some((p, owner)) = S.with_borrow_mut(|st| {
        if st.talking { return None }
        let job = st.speech.pop_front();
        st.talking = job.is_some();
        job
    }) else { return };
    let wanted = owner.is_none_or(|id| S.with_borrow(|st| st.current.as_ref().is_some_and(|c| c.id == id)));
    let enc = |x: &str| String::from(js_sys::encode_uri_component(x));
    let Some(v) = audio(&format!("/tts?v={}&q={}", enc(s(&p, "voice")), enc(s(&p, "tts")))).filter(|_| wanted) else { return spoke(owner) };
    let done = Rc::new(RefCell::new(false));
    let end: Rc<dyn Fn()> = {
        let v = v.clone();
        Rc::new(move || {
            if done.replace(true) { return }
            v.set_onended(None);
            v.set_onerror(None);
            v.set_onpause(None);
            spoke(owner)
        })
    };
    let (e, m) = (end.clone(), v.clone());
    later(25000, move || { let _ = m.pause(); e() });
    let f = Closure::<dyn FnMut()>::new(move || end());
    let f: js_sys::Function = f.into_js_value().unchecked_into();
    v.set_onended(Some(&f));
    v.set_onerror(Some(&f));
    v.set_onpause(Some(&f));
    let v = sound(v, &p);
    S.with_borrow_mut(|st| if let Some(c) = st.current.as_mut().filter(|c| Some(c.id) == owner) { c.media.push(v) });
}
fn spoke(owner: Option<u32>) {
    S.with_borrow_mut(|st| {
        st.talking = false;
        if let Some(c) = st.current.as_mut().filter(|c| Some(c.id) == owner) { c.spoken = true }
    });
    if let Some(id) = owner { finish(id) }
    talk()
}
fn finish(id: u32) {
    let ready = S.with_borrow(|st| st.current.as_ref().filter(|c| c.id == id && c.time_up && c.spoken).map(|c| c.el.clone()));
    let Some(el) = ready else { return };
    el.set_class_name("out");
    later(300, move || {
        if remove(id).is_some() { el.remove(); next() }
    });
}
/// Hentikan notifikasi yang sedang tampil
fn remove(id: u32) -> Option<Current> {
    let c = S.with_borrow_mut(|st| if st.current.as_ref().is_some_and(|c| c.id == id) { st.current.take() } else { None })?;
    win().clear_timeout_with_handle(c.timer);
    for m in &c.media { let _ = m.pause(); }
    Some(c)
}
fn next() {
    let p = S.with_borrow_mut(|st| if st.current.is_some() { None } else { st.gifts.pop_front().or_else(|| st.others.pop_front()) });
    if let Some(p) = p { let _ = show(p); }
}
fn show(p: Value) -> Result<(), JsValue> {
    let d = doc();
    let el: HtmlElement = d.create_element("div")?.unchecked_into();
    d.get_element_by_id("box").ok_or("box")?.append_child(&el)?;
    let add = |tag: &str| -> Result<HtmlElement, JsValue> {
        let x: HtmlElement = d.create_element(tag)?.unchecked_into();
        el.append_child(&x)?;
        Ok(x)
    };
    let src = |k: &str| format!("/media/{}", s(&p, k));
    let mut media = vec![];
    if has(&p, "image") { add("img")?.set_attribute("src", &src("image"))? }
    if has(&p, "video") {
        let v = add("video")?;
        v.set_attribute("src", &src("video"))?;
        media.push(sound(v.unchecked_into(), &p));
    }
    if has(&p, "audio") { media.extend(audio(&src("audio")).map(|m| sound(m, &p))) }
    let design = num(&p["design"]).unwrap_or(1.0) as usize;
    if design > 1 { crate::card::build(&d, &el, &p, design)? }
    else if has(&p, "alert") {
        let user = add("div")?;
        user.set_text_content(Some(s(&p, "user")));
        user.style().set_property("color", if has(&p, "color") { s(&p, "color") } else { "#1d6bff" })?;
        add("div")?.set_text_content(Some(s(&p, "alert")));
        crate::card::gift_line(&d, &el, &p, "gl")?;
    }
    let id = S.with_borrow_mut(|st| { st.id += 1; st.id });
    let ms = (num(&p["duration"]).filter(|x| *x != 0.0).unwrap_or(5.0) * 1000.0) as i32;
    let timer = later(ms, move || {
        S.with_borrow_mut(|st| if let Some(c) = st.current.as_mut().filter(|c| c.id == id) { c.time_up = true });
        finish(id)
    });
    let tts = has(&p, "tts");
    S.with_borrow_mut(|st| {
        if tts { st.speech.push_back((p.clone(), Some(id))) }
        st.current = Some(Current { id, p, el, media, time_up: false, spoken: !tts, timer });
    });
    talk();
    Ok(())
}
fn push(p: Value) {
    if !has(&p, "image") && !has(&p, "video") && !has(&p, "alert") && num(&p["design"]).unwrap_or(1.0) < 2.0 { // hanya suara: langsung
        if has(&p, "audio") { audio(&format!("/media/{}", s(&p, "audio"))).map(|m| sound(m, &p)); }
        if has(&p, "tts") { S.with_borrow_mut(|st| st.speech.push_back((p, None))); talk() }
        return;
    }
    let prio = p["prio"] == true;
    let cut = S.with_borrow_mut(|st| {
        let list = if prio { &mut st.gifts } else { &mut st.others };
        // gift yang sama persis (kirim 4 sekaligus) tetap ditampilkan satu per satu
        list.push_back(p);
        if list.len() > 500 { list.pop_front(); }
        st.current.as_ref().filter(|c| prio && c.p["prio"] != true).map(|c| c.id)
    });
    // disela gift; yang disela diulang penuh setelah gift
    if let Some(c) = cut.and_then(remove) {
        S.with_borrow_mut(|st| st.others.push_front(c.p));
        c.el.set_class_name("out");
        let el = c.el;
        later(300, move || el.remove());
    }
    next()
}
pub fn start() -> Result<(), JsValue> {
    let screen = web_sys::UrlSearchParams::new_with_str(&win().location().search()?)?.get("screen").filter(|x| !x.is_empty()).unwrap_or("1".into());
    let es = EventSource::new(&format!("/events?screen={screen}"))?;
    let f = Closure::<dyn FnMut(MessageEvent)>::new(|e: MessageEvent| {
        let v: Value = e.data().as_string().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        if v["play"].is_object() { push(v["play"].clone()) }
    });
    es.set_onmessage(Some(f.as_ref().unchecked_ref()));
    f.forget();
    Ok(())
}
