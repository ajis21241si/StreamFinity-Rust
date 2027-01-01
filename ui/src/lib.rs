//! Halaman statistik (stats.html + roll.js) dalam Rust
use serde_json::{json, Value};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Document, Element, EventSource, HtmlElement, MessageEvent};
mod overlay;
mod card;
mod say;
mod chat;
mod home;
mod list;
mod dialog;
mod store;
mod interaction;
mod settings;

const PLATFORMS: [&str; 3] = ["tt", "yt", "ig"];
struct Cell { key: &'static str, flag: &'static str, bx: HtmlElement, num: HtmlElement }
struct Row { p: &'static str, row: HtmlElement, cells: Vec<Cell> }

fn el(d: &Document, tag: &str, class: &str) -> Result<HtmlElement, JsValue> {
    let e: HtmlElement = d.create_element(tag)?.unchecked_into();
    e.set_class_name(class);
    Ok(e)
}
/// Angka bergulir: tiap digit adalah kolom 0-9 yang digeser
fn roll(d: &Document, box_: &HtmlElement, text: &str) -> Result<(), JsValue> {
    let shape: String = text.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
    if box_.dataset().get("shape").as_deref() != Some(shape.as_str()) {
        box_.dataset().set("shape", &shape)?;
        box_.set_text_content(None);
        for c in text.chars() {
            let s = el(d, "span", "")?;
            if c.is_ascii_digit() {
                s.set_class_name("d");
                let i = el(d, "i", "")?;
                i.set_text_content(Some("0\n1\n2\n3\n4\n5\n6\n7\n8\n9"));
                s.append_child(&i)?;
            } else { s.set_text_content(Some(&c.to_string())) }
            box_.append_child(&s)?;
        }
        let _ = box_.offset_height(); // paksa layout agar gulirannya terlihat
    }
    for (i, c) in text.chars().enumerate() {
        let Some(n) = c.to_digit(10) else { continue };
        if let Some(col) = box_.children().item(i as u32).and_then(|s: Element| s.first_element_child()) {
            col.unchecked_into::<HtmlElement>().style().set_property("transform", &format!("translateY({}em)", -f64::from(n) * 1.2))?;
        }
    }
    Ok(())
}
fn format(v: &Value) -> String {
    v.as_f64().map_or("\u{2013}".into(), |n| js_sys::Number::from(n).to_locale_string("id-ID").into())
}
fn table(d: &Document, root: &Element) -> Result<Vec<Row>, JsValue> {
    let mut rows = vec![];
    for p in PLATFORMS {
        let row = el(d, "div", "st")?;
        let logo = el(d, "img", "ico")?;
        logo.set_attribute("src", &format!("/{p}.png"))?;
        row.append_child(&logo)?;
        let fans = if p == "yt" { ("subs", "Subscriber") } else { ("followers", "Followers") };
        let mut cells = vec![];
        for (key, label, flag) in [("viewers", "Penonton", "showViewers"), ("likes", "Like", "showLikes"), ("total", "Total views", "showTotal"), (fans.0, fans.1, "showFans")] {
            let (bx, num, cap) = (el(d, "div", "")?, el(d, "span", "num")?, el(d, "span", "cap")?);
            cap.set_text_content(Some(label));
            bx.append_child(&num)?;
            bx.append_child(&cap)?;
            row.append_child(&bx)?;
            cells.push(Cell { key, flag, bx, num });
        }
        root.append_child(&row)?;
        rows.push(Row { p, row, cells });
    }
    Ok(rows)
}
#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let w = web_sys::window().unwrap();
    if w.document().unwrap().get_element_by_id("con").is_some() { return home::start() }
    if w.document().unwrap().get_element_by_id("chat").is_some() { return chat::start() }
    if w.document().unwrap().get_element_by_id("box").is_some() { return overlay::start() }
    let d = web_sys::window().unwrap().document().unwrap();
    let root = d.get_element_by_id("stats").unwrap();
    let rows = table(&d, &root)?;
    let state = Rc::new(RefCell::new(json!({"stats":{"yt":{},"tt":{},"ig":{}},"live":{},"style":{}})));
    let rows = Rc::new(rows);
    let es = EventSource::new("/chat-events")?;
    for name in ["stats", "reset", "status", "style"] {
        let (state, rows, d) = (state.clone(), rows.clone(), d.clone());
        let f = Closure::<dyn FnMut(MessageEvent)>::new(move |e: MessageEvent| {
            let Some(v) = e.data().as_string().and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { return };
            let mut s = state.borrow_mut();
            let p = v["platform"].as_str().unwrap_or("").to_string();
            match name {
                "stats" => if let (Some(to), Some(from)) = (s["stats"][&p].as_object_mut(), v.as_object()) { to.extend(from.clone()) },
                "reset" => s["stats"][&p] = json!({}),
                "status" => s["live"][&p] = (v["connected"] == true).into(),
                _ => s["style"] = v,
            }
            for r in rows.iter() {
                for c in &r.cells {
                    c.bx.set_hidden(s["style"][c.flag] == false);
                    let _ = roll(&d, &c.num, &format(&s["stats"][r.p][c.key]));
                }
                r.row.set_hidden(s["live"][r.p] != true || r.cells.iter().all(|c| c.bx.hidden()));
            }
        });
        es.add_event_listener_with_callback(name, f.as_ref().unchecked_ref())?;
        f.forget();
    }
    Ok(())
}
