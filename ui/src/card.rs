//! Kartu "show alert" desain 2-8: bingkai gambar, foto penonton, dan teks yang selalu muat
use serde_json::Value;
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Document, HtmlElement};

/// ukuran gambar, lingkaran foto (x, y, diameter), kotak teks (x, y, lebar, tinggi), dalam piksel gambar
struct Frame { size: (f64, f64), face: (f64, f64, f64), text: (f64, f64, f64, f64) }
const FRAMES: [Frame; 7] = [
    Frame { size: (1800.0, 480.0), face: (44.0, 34.0, 396.0), text: (510.0, 40.0, 1090.0, 390.0) },
    Frame { size: (718.0, 324.0), face: (58.0, 77.0, 211.0), text: (310.0, 98.0, 352.0, 170.0) },
    Frame { size: (722.0, 339.0), face: (62.0, 100.0, 202.0), text: (310.0, 122.0, 355.0, 170.0) },
    Frame { size: (716.0, 305.0), face: (70.0, 69.0, 186.0), text: (305.0, 80.0, 350.0, 170.0) },
    Frame { size: (718.0, 301.0), face: (67.0, 76.0, 183.0), text: (300.0, 85.0, 335.0, 170.0) },
    Frame { size: (713.0, 309.0), face: (67.0, 89.0, 183.0), text: (305.0, 97.0, 360.0, 170.0) },
    Frame { size: (716.0, 339.0), face: (76.0, 111.0, 174.0), text: (305.0, 115.0, 350.0, 170.0) },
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
    let design = design.clamp(2, 8);
    let f = &FRAMES[design - 2];
    let (w, h) = f.size;
    let pct = |v: f64, of: f64| format!("{:.3}%", v / of * 100.0);
    let card = make(d, parent, "div", &format!("card d{design}"))?;
    let bg = make(d, &card, "img", "bg")?;
    bg.set_attribute("src", &format!("/alert{design}.{}", if design == 2 { "svg" } else { "png" }))?;
    // ukuran dipesan dulu agar teks bisa langsung diukur
    bg.style().set_property("aspect-ratio", &format!("{w}/{h}"))?;
    if !s(p, "avatar").is_empty() {
        let a = make(d, &card, "img", "av")?;
        a.set_attribute("referrerpolicy", "no-referrer")?;
        a.set_attribute("onerror", "this.remove()")?;
        a.set_attribute("src", s(p, "avatar"))?;
        for (k, v) in [("left", pct(f.face.0, w)), ("top", pct(f.face.1, h)), ("width", pct(f.face.2, w))] { a.style().set_property(k, &v)?; }
    }
    let tx = make(d, &card, "div", "tx")?;
    for (k, v) in [("left", pct(f.text.0, w)), ("top", pct(f.text.1, h)), ("width", pct(f.text.2, w)), ("height", pct(f.text.3, h))] { tx.style().set_property(k, &v)?; }
    make(d, &tx, "div", "ln nm")?.set_text_content(Some(s(p, "user")));
    if !s(p, "alert").is_empty() { make(d, &tx, "div", if p["alert"].as_str().is_some_and(|a| a.chars().count() > 26) { "ln al long" } else { "ln al" })?.set_text_content(Some(s(p, "alert"))); }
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
