//! Bacakan komentar: satu per satu, antrean pendek agar tidak tertinggal jauh
use serde_json::Value;
use std::{cell::RefCell, collections::VecDeque};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::HtmlAudioElement;

#[derive(Default)]
struct State { queue: VecDeque<(String, String)>, current: Option<HtmlAudioElement>, turn: u32 }
thread_local! { static S: RefCell<State> = RefCell::default(); }

pub fn push(v: &Value) {
    let get = |k: &str| v[k].as_str().unwrap_or("").to_string();
    S.with_borrow_mut(|s| {
        s.queue.push_back((get("text"), get("voice")));
        while s.queue.len() > 30 { s.queue.pop_front(); }
    });
    play()
}
pub fn stop() {
    let old = S.with_borrow_mut(|s| { s.queue.clear(); s.turn += 1; s.current.take() });
    if let Some(a) = old { let _ = a.pause(); }
}
fn done(turn: u32) {
    let ours = S.with_borrow_mut(|s| if s.turn == turn { s.turn += 1; s.current.take() } else { None });
    if let Some(a) = ours { let _ = a.pause(); play() }
}
fn play() {
    let Some((audio, turn)) = S.with_borrow_mut(|s| {
        if s.current.is_some() { return None }
        let (text, voice) = s.queue.pop_front()?;
        let enc = |x: &str| String::from(js_sys::encode_uri_component(x));
        let a = HtmlAudioElement::new_with_src(&format!("/tts?v={}&q={}", enc(&voice), enc(&text))).ok()?;
        s.current = Some(a.clone());
        Some((a, s.turn))
    }) else { return };
    let end = Closure::<dyn FnMut(JsValue)>::new(move |_| done(turn));
    let f: js_sys::Function = end.into_js_value().unchecked_into();
    audio.set_onended(Some(&f));
    audio.set_onerror(Some(&f));
    if let Ok(p) = audio.play() {
        let fail = Closure::<dyn FnMut(JsValue)>::new(move |_| done(turn));
        let _ = p.catch(&fail);
        fail.forget();
    }
    // jaga-jaga bila suara macet
    let late = Closure::once_into_js(move || done(turn));
    let _ = web_sys::window().unwrap().set_timeout_with_callback_and_timeout_and_arguments_0(late.unchecked_ref(), 30000);
}
