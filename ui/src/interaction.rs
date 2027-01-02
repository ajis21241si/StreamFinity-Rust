//! Dialog Interaksi dan Keystroke dalam Rust
use crate::dialog::*;
use js_sys::{Array, Object};
use serde_json::{json, Value};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::prelude::*;

const HTML: &str = r##"<h3 id="i-title"></h3><div class="body">
<div><label>Nama</label><input id="i-name"></div>
<div><label>Show Image</label><div><input type="file" id="f-image" accept="image/*"><small id="n-image"></small><button id="x-image">✕</button></div></div>
<div><label>Play Video</label><div><input type="file" id="f-video" accept="video/*"><small id="n-video"></small><button id="x-video">✕</button></div></div>
<div><label>Play Audio</label><div><select id="i-src"><option value="sfx">Audio yang disediakan</option><option value="own">Audio sendiri</option></select><div id="i-sfx" class="sfx"></div><div id="i-own"><input type="file" id="f-audio" accept="audio/*"><small id="n-audio"></small><button id="x-audio">✕</button></div></div></div>
<div><label>Show Alert (contoh: THANKS {nickname})</label><input id="i-alert"></div>
<div><label>Desain Show Alert</label><select id="i-design"><option value="1">1. Sederhana (teks saja)</option><option value="2">2. Biru</option><option value="3">3. Emas mahkota</option><option value="4">4. Ungu bintang</option><option value="5">5. Cyan hati</option><option value="6">6. Pink hati</option><option value="7">7. Hitam perak</option><option value="8">8. Hijau bintang</option><option value="9">9. Merah hati</option></select><img id="i-prev" alt="" style="width:260px;height:auto;display:block;margin-top:8px"></div>
<div><label>Posisi foto profil (desain 2-9)</label><select id="i-side"><option value="left">Di kiri</option><option value="right">Di kanan</option></select></div>
<label><input type="checkbox" id="i-showgift"> Tampilkan nama gift yang dikirim</label>
<div><label>Warna nama (desain 1)</label><input type="color" id="i-color"></div>
<div><label>Read Teks / TTS (contoh: {nickname} hadir)</label><input id="i-tts"></div>
<div><div><label>Suara AI</label><select id="i-voice"><option value="gemini">Gemini AI (pakai API key)</option><option value="piper">Suara offline (Piper) - tanpa API key</option><option value="gtranslate">Google Translate (perempuan)</option></select></div>
<button id="i-dl" class="white">⬇ Unduh suara offline (sekitar 90 MB, sekali saja)</button>
<div id="i-gem"><div><label>API Key Gemini</label><input type="password" id="i-gkey" placeholder="Tempel API key Gemini di sini"></div><p><small>Buat key di <a href="https://aistudio.google.com/app/apikey" target="_blank">aistudio.google.com/app/apikey</a>. Key disimpan di PC ini dan dikirim hanya ke Google.</small></p>
<div><label>Karakter suara</label><select id="i-gender"><option value="pria">Pria</option><option value="wanita">Wanita</option></select></div>
<div><label>Gaya &amp; emosi</label><select id="i-mood"><option value="ceria">Ceria</option><option value="sedih">Sedih</option><option value="tegas">Tegas</option><option value="puitis">Puitis</option><option value="berwibawa">Berwibawa</option><option value="seram">Seram</option></select></div>
<div><label>Kecepatan</label><select id="i-speed"><option value="0.8">Lambat</option><option value="1">Normal</option><option value="1.2">Cepat</option></select></div></div>
<small>Jika suara yang dipilih gagal atau kena batas, dipakai suara cadangan. Kalimat yang sama disimpan, jadi tidak memakai kuota lagi.</small><p><button id="i-listen">🔊 Dengarkan suara</button></p></div>
<div><label>Simulate Keystrokes</label><div><button id="i-kb" class="white">⌨ Select Keystroke</button> <small id="i-summary"></small></div></div>
<div><label>Volume</label><div><b id="i-pct"></b><input type="range" id="i-vol"></div></div>
<div><label>Durasi (detik)</label><input type="number" id="i-dur"></div>
<div><label>Screen</label><select id="i-screen"></select></div>
<label><input type="checkbox" id="i-combo"> Ulangi sebanyak combo gift (jika tidak, sekali di awal combo)</label>
<h4>Fitur Lanjutan</h4><label><input type="checkbox" id="i-keyaudio"> Putar audio ketika keystroke dijalankan</label><small>Audio diputar dari aplikasi desktop (bukan overlay) saat keystroke jalan.</small>
</div><div class="foot"><button id="i-ok" class="on">Simpan</button><button id="i-no">Batal</button></div>"##;

const KEY_HTML: &str = r#"<h3>Konfigurasi Keystroke</h3><div class="body"><p>Masukkan tombol, huruf, atau angka yang ingin disimulasikan ke keyboard.</p>
<div class="bar"><button id="k-s1" class="white">Contoh Keystroke</button><button id="k-s2" class="white">Contoh untuk Game</button></div>
<textarea id="k-text" rows="5" placeholder="HOLD 300 A"></textarea><div><label>Repeat</label><input type="number" id="k-rep"></div>
<p>Pisahkan dengan spasi: ditekan berurutan. CTRL, SHIFT, ALT, WIN menempel ke tombol berikutnya. Pakai + untuk bersamaan (W+SPACE). Perintah: DELAY &lt;milidetik&gt;, HOLD &lt;milidetik&gt; &lt;tombol&gt;.</p>
<div id="k-keys" class="keys"></div><p><small>Jika tidak berfungsi di game, jalankan aplikasi dengan Run as administrator.</small></p></div>
<div class="foot"><button id="k-ok" class="on">Simpan</button><button id="k-test" class="white">⌨ Test Keystroke</button><button id="k-no">Batal</button></div>"#;

#[derive(Default)]
struct St { d: Value, media: [String; 3], picked: String, playing: String, player: JsValue, sfx: Vec<Value> }
type Shared = Rc<RefCell<St>>;
const KINDS: [&str; 3] = ["image", "video", "audio"];

fn post(url: &str, body: JsValue) -> JsValue {
    let o = Object::new();
    set(&o, "method", "POST");
    set(&o, "body", body);
    call(&win(), "fetch", &[url.into(), o.into()])
}
fn then(p: &JsValue, f: impl FnMut(JsValue) + 'static) { call(p, "then", &[func(f).into()]); }
use crate::store::toast;
fn play(src: &str, vol: f64) -> JsValue {
    let audio: js_sys::Function = get(&win(), "Audio").into();
    let p = js_sys::Reflect::construct(&audio, &Array::of1(&src.into())).unwrap_or_default();
    set(&p, "volume", vol);
    let fail = func(|_| toast("fail", "Audio tidak bisa diputar"));
    call(&call(&p, "play", &[]), "catch", &[fail.into()]);
    p
}
fn enc(x: &str) -> String { js_sys::encode_uri_component(x).into() }
fn volume() -> f64 { val("i-vol").parse::<f64>().unwrap_or(60.0) / 100.0 }
fn stop(st: &Shared) {
    let mut s = st.borrow_mut();
    if !s.player.is_undefined() { call(&s.player, "pause", &[]); }
    s.player = JsValue::UNDEFINED;
    s.playing.clear();
}
fn show_sfx(st: &Shared) {
    let s_ = st.borrow();
    let list = id("i-sfx");
    list.set_text_content(None);
    let none = json!({"file":"","name":"Tanpa audio"});
    for x in std::iter::once(&none).chain(&s_.sfx) {
        let (row, label, radio) = (el("div", ""), el("label", ""), el("input", ""));
        let file = s(x, "file");
        for (k, v) in [("type", "radio"), ("name", "sfx"), ("data-pick", file)] { let _ = radio.set_attribute(k, v); }
        set(&radio, "checked", s_.picked == file);
        let _ = label.append_child(&radio);
        let _ = label.append_with_str_1(&format!(" {}", s(x, "name")));
        let _ = row.append_child(&label);
        if !file.is_empty() {
            let b = el("button", "");
            b.set_text_content(Some(if s_.playing == file { "\u{23f9}" } else { "\u{25b6}" }));
            let _ = b.set_attribute("data-play", file);
            let _ = b.set_attribute("title", "Tes audio");
            let _ = row.append_child(&b);
        }
        let _ = list.append_child(&row);
    }
}
fn voice_value() -> String {
    let v = val("i-voice");
    if v == "gemini" { format!("gemini:{}:{}:{}", val("i-gender"), val("i-mood"), val("i-speed")) } else { v }
}
fn show_voice() {
    id("i-gem").set_hidden(val("i-voice") != "gemini");
    id("i-dl").set_hidden(val("i-voice") != "piper" || data()["PIPER"] == true);
}
fn show_design() {
    let n: u32 = val("i-design").parse().unwrap_or(1);
    id("i-prev").set_hidden(n < 2);
    if n > 1 { let _ = id("i-prev").set_attribute("src", &format!("/alert{}{}.png", n.min(9), if val("i-side") == "right" { "r" } else { "" })); }
}
fn show_src() {
    id("i-sfx").set_hidden(val("i-src") != "sfx");
    id("i-own").set_hidden(val("i-src") != "own");
}
fn summary(keys: &Value) {
    let t = s(keys, "text").replace('\n', ", ");
    id("i-summary").set_text_content(Some(if t.is_empty() { " belum diatur" } else { &t }));
}
fn edit_keys(st: Shared) {
    id("kd").set_inner_html(KEY_HTML);
    let cur = st.borrow().d["keys"].clone();
    put("k-text", s(&cur, "text"));
    put("k-rep", &if cur["repeat"].is_null() || cur["repeat"] == 0 { "1".into() } else { text(&cur["repeat"]) });
    let names = ["MOUSE LEFT", "MOUSE RIGHT"].into_iter().chain("WIN CTRL ALT SHIFT ENTER SPACE ESC TAB BACKSPACE BREAK CAPSLOCK DELETE UP RIGHT LEFT DOWN END HOME INSERT".split(' ')).map(String::from)
        .chain(('A'..='Z').map(String::from)).chain(('0'..='9').map(String::from)).chain((1..=12).map(|n| format!("F{n}"))).chain((0..=9).map(|n| format!("NUMPAD{n}")));
    for k in names {
        let b = el("button", "");
        b.set_text_content(Some(&k));
        let _ = b.set_attribute("data-k", &k);
        let _ = id("k-keys").append_child(&b);
    }
    on("k-s1", "click", |_| put("k-text", "HOLD 300 A\nDELAY 500\nSPACE\nCTRL C"));
    on("k-s2", "click", |_| put("k-text", "HOLD 80 ESC R ENTER"));
    // sisipkan di posisi kursor
    on("k-keys", "click", |e| {
        let Some(k) = attr(&e, "data-k") else { return };
        let t: JsValue = id("k-text").into();
        let (at, end) = (get(&t, "selectionStart"), get(&t, "selectionEnd"));
        let before: String = js_sys::JsString::from(val("k-text")).slice(0, at.as_f64().unwrap_or(0.0) as u32).into();
        let sp = if before.is_empty() || before.ends_with(char::is_whitespace) { "" } else { " " };
        call(&t, "setRangeText", &[format!("{sp}{k}").into(), at, end, "end".into()]);
        call(&t, "focus", &[]);
    });
    on("k-test", "click", |_| {
        crate::store::run_test("/api/keytest", json!({"text": val("k-text"), "repeat": val("k-rep").parse::<i64>().unwrap_or(1)}), true);
    });
    on("k-ok", "click", move |_| {
        let keys = json!({"text": val("k-text").trim(), "repeat": val("k-rep").parse::<i64>().unwrap_or(1).max(1)});
        summary(&keys);
        st.borrow_mut().d["keys"] = keys;
        call(&id("kd").into(), "close", &[]);
    });
    on("k-no", "click", |_| { call(&id("kd").into(), "close", &[]); });
    call(&id("kd").into(), "showModal", &[]);
}

pub fn open(key: Option<&str>) {
    let all = data();
    let c = &all["C"];
    let old = key.and_then(|k| arr(&c["interactions"]).iter().find(|a| text(&a["id"]) == k).cloned());
    let edit = old.is_some();
    let d = old.unwrap_or_else(|| json!({"id": call(&get(&win(), "crypto"), "randomUUID", &[]).as_string(), "name":"","screen":1,"duration":5,"volume":60,"combo":true,"fade":true,"keys":{}}));
    id("dlg").set_inner_html(HTML);
    id("i-title").set_text_content(Some(if edit { "Edit Interaksi" } else { "Interaksi Baru" }));
    for n in 1..=10 {
        let o = el("option", "");
        let _ = o.set_attribute("value", &n.to_string());
        o.set_text_content(Some(&format!("Screen {n}")));
        let _ = id("i-screen").append_child(&o);
    }
    let or = |k: &str, def: &str| if d[k].is_null() || d[k] == "" { def.to_string() } else { text(&d[k]) };
    for (x, k, def) in [("i-name", "name", ""), ("i-alert", "alert", ""), ("i-tts", "tts", ""), ("i-color", "color", "#1d6bff"), ("i-vol", "volume", "60"), ("i-dur", "duration", "5"), ("i-screen", "screen", "1")] { put(x, &or(k, def)) }
    put("i-gkey", s(c, "geminiKey"));
    id("i-pct").set_text_content(Some(&format!("{}%", val("i-vol"))));
    let voice: Vec<&str> = s(&d, "voice").split(':').collect();
    put("i-voice", if matches!(voice[0], "gemini" | "gtranslate") { voice[0] } else { "piper" });
    for (i, x, def) in [(1, "i-gender", "pria"), (2, "i-mood", "ceria"), (3, "i-speed", "1")] { put(x, voice.get(i).copied().unwrap_or(def)) }
    set(&id("i-combo"), "checked", d["combo"] == true);
    set(&id("i-showgift"), "checked", d["showGift"] != false);
    put("i-design", &or("design", "1"));
    put("i-side", &or("side", "left"));
    show_design();
    on("i-design", "change", |_| show_design());
    on("i-side", "change", |_| show_design());
    set(&id("i-keyaudio"), "checked", d["keyAudio"] == true);
    let audio = s(&d, "audio").to_string();
    let is_sfx = audio.starts_with("sfx-");
    put("i-src", if !audio.is_empty() && !is_sfx { "own" } else { "sfx" });
    let st: Shared = Rc::new(RefCell::new(St {
        media: [s(&d, "image").into(), s(&d, "video").into(), if is_sfx { String::new() } else { audio.clone() }],
        picked: if is_sfx { audio } else { String::new() }, sfx: arr(&all["SFX"]).to_vec(), d, ..Default::default()
    }));
    for (i, k) in KINDS.into_iter().enumerate() {
        let name = st.borrow().media[i].clone();
        id(&format!("n-{k}")).set_text_content(Some(if name.is_empty() { "belum ada" } else { &name }));
        let x = st.clone();
        on(&format!("x-{k}"), "click", move |_| {
            x.borrow_mut().media[i].clear();
            put(&format!("f-{k}"), "");
            id(&format!("n-{k}")).set_text_content(Some("belum ada"));
        });
        let x = st.clone();
        on(&format!("f-{k}"), "change", move |_| {
            let file = get(&get(&id(&format!("f-{k}")), "files"), "0");
            if file.is_undefined() { return }
            let url = format!("/api/upload?name={}", enc(&get(&file, "name").as_string().unwrap_or_default()));
            let x = x.clone();
            then(&post(&url, file), move |r| {
                if get(&r, "ok") == false { return then(&call(&r, "text", &[]), |t| alert(&t.as_string().unwrap_or_default())) }
                let x = x.clone();
                then(&call(&r, "json", &[]), move |j| {
                    let name = get(&j, "name").as_string().unwrap_or_default();
                    id(&format!("n-{k}")).set_text_content(Some(&name));
                    x.borrow_mut().media[i] = name;
                })
            })
        });
    }
    summary(&st.borrow().d["keys"]);
    show_sfx(&st);
    show_src();
    show_voice();
    on("i-voice", "change", |_| show_voice());
    let x = st.clone();
    on("i-src", "change", move |_| { stop(&x); show_sfx(&x); show_src() });
    let x = st.clone();
    on("i-vol", "input", move |_| {
        id("i-pct").set_text_content(Some(&format!("{}%", val("i-vol"))));
        let p = x.borrow().player.clone();
        if !p.is_undefined() { set(&p, "volume", volume()) }
    });
    let x = st.clone();
    on("i-sfx", "change", move |e| if let Some(f) = attr(&e, "data-pick") { x.borrow_mut().picked = f });
    let x = st.clone();
    on("i-sfx", "click", move |e| {
        let Some(f) = attr(&e, "data-play") else { return };
        let again = x.borrow().playing == f;
        stop(&x);
        if !again {
            let p = play(&format!("/media/{}", enc(&f)), volume());
            let y = x.clone();
            set(&p, "onended", func(move |_| { stop(&y); show_sfx(&y) }));
            let mut s = x.borrow_mut();
            s.player = p;
            s.playing = f;
        }
        show_sfx(&x)
    });
    let x = st.clone();
    let closed = func(move |_| stop(&x));
    let once = Object::new();
    set(&once, "once", true);
    call(&id("dlg").into(), "addEventListener", &["close".into(), closed.into(), once.into()]);
    on("i-listen", "click", |_| {
        let mut c = data()["C"].clone();
        c["geminiKey"] = val("i-gkey").trim().into();
        let line = val("i-tts");
        let mut line = if line.is_empty() { "{nickname} hadir".into() } else { line }.replace("{nickname}", "Budi");
        while let Some((a, b)) = line.find('{').and_then(|a| Some((a, a + line[a..].find('}')?))) { line.replace_range(a..=b, "") }
        then(&post("/api/config", c.to_string().into()), move |_| {
            play(&format!("/tts?v={}&q={}&t={}", enc(&voice_value()), enc(&line), js_sys::Date::now()), 1.0);
        })
    });
    on("i-dl", "click", |_| {
        let b: JsValue = id("i-dl").into();
        set(&b, "disabled", true);
        set(&b, "textContent", "Mengunduh... lihat Log aktivitas");
        then(&post("/api/piper", "{}".into()), |r| {
            let ok = get(&r, "ok") == true;
            crate::store::set_piper(ok);
            if ok { toast("ok", "Suara offline siap") } else { then(&call(&r, "text", &[]), |t| toast("fail", &t.as_string().unwrap_or_default())) }
            let b: JsValue = id("i-dl").into();
            set(&b, "disabled", false);
            set(&b, "textContent", "\u{2b07} Unduh suara offline (sekitar 90 MB, sekali saja)");
            show_voice()
        })
    });
    let x = st.clone();
    on("i-kb", "click", move |_| edit_keys(x.clone()));
    on("i-no", "click", |_| close());
    on("i-ok", "click", move |_| {
        let name = val("i-name").trim().to_string();
        if name.is_empty() { return alert("Isi nama") }
        let s_ = st.borrow();
        let mut d = s_.d.clone();
        let num = |x: &str| { let n = val(x).parse::<f64>().unwrap_or(0.0); if n.fract() == 0.0 { json!(n as i64) } else { json!(n) } };
        d["name"] = name.into();
        d["image"] = s_.media[0].clone().into();
        d["video"] = s_.media[1].clone().into();
        d["audio"] = if val("i-src") == "sfx" { s_.picked.clone() } else { s_.media[2].clone() }.into();
        for (k, x) in [("alert", "i-alert"), ("tts", "i-tts"), ("color", "i-color")] { d[k] = val(x).into() }
        d["voice"] = voice_value().into();
        for (k, x) in [("volume", "i-vol"), ("duration", "i-dur"), ("screen", "i-screen")] { d[k] = num(x) }
        d["combo"] = checked("i-combo").into();
        d["showGift"] = checked("i-showgift").into();
        d["side"] = val("i-side").into();
        d["design"] = val("i-design").parse::<u64>().unwrap_or(1).into();
        d["keyAudio"] = checked("i-keyaudio").into();
        drop(s_);
        let mut c = data()["C"].clone();
        c["geminiKey"] = val("i-gkey").trim().into();
        if let Some(l) = c["interactions"].as_array_mut() {
            match l.iter().position(|a| a["id"] == d["id"]) { Some(i) => l[i] = d, None => l.push(d) }
        }
        close();
        crate::store::commit(c);
    });
    call(&id("dlg").into(), "showModal", &[]);
}
