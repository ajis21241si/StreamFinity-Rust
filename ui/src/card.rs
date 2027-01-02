//! Kartu "show alert" desain 2-9: bingkai warna, foto penonton, dan teks yang selalu muat
use serde_json::Value;
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Document, HtmlElement};

const BASE: &str = r##"<div class="bar"><svg class="ghost" viewBox="0 0 100 100"><path d="M8 40h84v18H8zM14 60h72v38H14zM50 38C20 40 14 8 34 10c10 1 15 16 16 22 1-6 6-21 16-22 20-2 14 30-16 28z"/></svg><b>✦</b></div><div class="pf"><svg viewBox="0 0 100 100"><path d="M8 40h84v18H8zM14 60h72v38H14z"/><path d="M50 38C20 40 14 8 34 10c10 1 15 16 16 22 1-6 6-21 16-22 20-2 14 30-16 28zM43 40h14v58H43z" fill="var(--c)" stroke="#fff" stroke-width="3"/></svg></div>"##;
const DECO: [&str; 6] = [
    r##"<svg class="deco" viewBox="0 0 300 100"><g transform="translate(60 0)"><g transform="scale(.55) translate(-238 0)"><path d="M238 8l14-4-8 34-7 1zM262 22l11 8-24 22-5-5zM272 52l3 12-31 5-2-7z" fill="#ffd829" stroke="#101018" stroke-width="3"/></g></g></svg>"##,
    r##"<svg class="deco" viewBox="0 0 300 100"><g transform="scale(.55)"><path d="M10 48L4 8l24 16L44 0l16 24 24-14-8 40z" fill="#ffc414" stroke="#5a3200" stroke-width="4"/></g><g transform="translate(72 0)"><g transform="scale(.55) translate(-262 0)"><path d="M262 4Q262 26 284 26Q262 26 262 48Q262 26 240 26Q262 26 262 4Z" fill="#ffd84a"/></g></g><g transform="translate(78 0)"><g transform="scale(.55) translate(-274 0)"><path d="M274 54Q274 66 286 66Q274 66 274 78Q274 66 262 66Q274 66 274 54Z" fill="#ffd84a"/></g></g></svg>"##,
    r##"<svg class="deco" viewBox="0 0 300 100"><g transform="translate(68 0)"><g transform="scale(.55) translate(-256 0)"><path d="M256 8l8 17 19 2-14 13 4 19-17-10-17 10 4-19-14-13 19-2z" fill="var(--sub)" stroke="#3a0a6e" stroke-width="3"/></g></g><g transform="translate(78 0)"><g transform="scale(.55) translate(-274 0)"><path d="M274 69Q274 80 285 80Q274 80 274 91Q274 80 263 80Q274 80 274 69Z" fill="#fff"/></g></g></svg>"##,
    r##"<svg class="deco" viewBox="0 0 300 100"><g transform="scale(.55)"><path transform="translate(24 26) scale(2.0)" d="M0 9C-16-1-7-14 0-5C7-14 16-1 0 9Z" fill="var(--sub)" stroke="#101018" stroke-width="1.5"/></g><g transform="translate(70 0)"><g transform="scale(.55) translate(-258 0)"><path transform="translate(258 30) scale(1.6)" d="M0 9C-16-1-7-14 0-5C7-14 16-1 0 9Z" fill="var(--sub)" stroke="#101018" stroke-width="1.5"/></g></g><g transform="translate(74 0)"><g transform="scale(.55) translate(-268 0)"><path transform="translate(268 68) scale(0.9)" d="M0 9C-16-1-7-14 0-5C7-14 16-1 0 9Z" fill="var(--sub)" stroke="#101018" stroke-width="1.5"/></g></g></svg>"##,
    r##"<svg class="deco" viewBox="0 0 300 100"><g transform="scale(.55)"><path transform="translate(20 34) scale(1.9)" d="M0 9C-16-1-7-14 0-5C7-14 16-1 0 9Z" fill="var(--sub)" stroke="#101018" stroke-width="1.5"/></g><g transform="translate(70 0)"><g transform="scale(.55) translate(-258 0)"><path transform="translate(258 28) scale(2.0)" d="M0 9C-16-1-7-14 0-5C7-14 16-1 0 9Z" fill="var(--sub)" stroke="#101018" stroke-width="1.5"/></g></g><g transform="translate(76 0)"><g transform="scale(.55) translate(-270 0)"><path transform="translate(270 70) scale(0.9)" d="M0 9C-16-1-7-14 0-5C7-14 16-1 0 9Z" fill="var(--sub)" stroke="#101018" stroke-width="1.5"/></g></g></svg>"##,
    r##"<svg class="deco" viewBox="0 0 300 100"><g transform="scale(.55)"><path transform="translate(20 32) scale(1.3)" d="M0 9C-16-1-7-14 0-5C7-14 16-1 0 9Z" fill="var(--sub)" stroke="#101018" stroke-width="1.5"/></g><g transform="translate(70 0)"><g transform="scale(.55) translate(-258 0)"><path d="M258 0Q258 24 282 24Q258 24 258 48Q258 24 234 24Q258 24 258 0Z" fill="#fff"/></g></g><g transform="translate(78 0)"><g transform="scale(.55) translate(-276 0)"><path d="M276 53Q276 64 287 64Q276 64 276 75Q276 64 265 64Q276 64 276 53Z" fill="#fff"/></g></g></svg>"##,
];

fn make(d: &Document, parent: &web_sys::Element, tag: &str, class: &str) -> Result<HtmlElement, JsValue> {
    let x: HtmlElement = d.create_element(tag)?.unchecked_into();
    if !class.is_empty() { x.set_class_name(class) }
    parent.append_child(&x)?;
    Ok(x)
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }

/// Baris hadiah: ikon + nama, ditambah urutan (2/4) atau jumlah (x4)
pub fn gift_line(d: &Document, parent: &web_sys::Element, p: &Value, class: &str) -> Result<(), JsValue> {
    let g = &p["gift"];
    if p["showGift"] == false || s(g, "name").is_empty() { return Ok(()) }
    let line = make(d, parent, "div", class)?;
    if !s(g, "icon").is_empty() {
        let i = make(d, &line, "img", "")?;
        i.set_attribute("referrerpolicy", "no-referrer")?;
        i.set_attribute("onerror", "this.remove()")?;
        i.set_attribute("src", s(g, "icon"))?;
    }
    let (nth, of, count) = (g["nth"].as_u64().unwrap_or(1), g["of"].as_u64().unwrap_or(1), g["count"].as_u64().unwrap_or(1));
    let tail = if of > 1 { format!(" {nth}/{of}") } else if count > 1 { format!(" x{count}") } else { String::new() };
    line.append_with_str_1(&format!("{}{tail}", s(g, "name")))?;
    Ok(())
}

pub fn build(d: &Document, parent: &web_sys::Element, p: &Value, design: usize) -> Result<(), JsValue> {
    // desain 2-9; 8 dan 9 = warna hijau dan merah
    let design = design.clamp(2, 9);
    let card = make(d, parent, "div", &format!("card d{design}{}", if s(p, "side") == "right" { " rt" } else { "" }))?;
    card.set_inner_html(&format!("{BASE}{}", DECO[if design > 7 { design - 6 } else { design - 2 }]));
    if !s(p, "avatar").is_empty() {
        if let Some(face) = card.query_selector(".pf")? {
            let a = make(d, &face, "img", "")?;
            a.set_attribute("referrerpolicy", "no-referrer")?;
            a.set_attribute("onerror", "this.remove()")?;
            a.set_attribute("src", s(p, "avatar"))?;
        }
    }
    let tx = make(d, &card, "div", "tx")?;
    make(d, &tx, "div", "ln nm")?.set_text_content(Some(s(p, "user")));
    let line = if s(p, "alert").is_empty() { "Sent a Gift" } else { s(p, "alert") };
    make(d, &tx, "div", if line.chars().count() > 26 { "ln al long" } else { "ln al" })?.set_text_content(Some(line));
    gift_line(d, &tx, p, "ln gl")?;
    fit(&tx);
    // ukur ulang setelah huruf dan gambar selesai dimuat
    for ms in [120, 500, 1500] {
        let t = tx.clone();
        let again = Closure::once_into_js(move || fit(&t));
        web_sys::window().unwrap().set_timeout_with_callback_and_timeout_and_arguments_0(again.unchecked_ref(), ms)?;
    }
    Ok(())
}
/// kecilkan huruf sampai muat; kalau masih kepanjangan diakhiri "..."
fn fit(tx: &HtmlElement) {
    let lines = tx.children();
    for i in 0..lines.length() {
        let Some(line) = lines.item(i).map(|x| x.unchecked_into::<HtmlElement>()) else { continue };
        let mut k = 1.0;
        let _ = line.style().set_property("--k", "1");
        while k > 0.55 && line.scroll_width() > line.client_width() + 1 {
            k -= 0.05;
            let _ = line.style().set_property("--k", &format!("{k:.2}"));
        }
    }
}
