//! Soundboard: simpan konfigurasi dan hotkey global (Windows). Suara diputar di dashboard.
use serde_json::Value;
use std::{fs, path::Path, sync::{mpsc, Mutex}};

static SUBS: Mutex<Vec<mpsc::Sender<String>>> = Mutex::new(Vec::new());
static KEYS: Mutex<Vec<(i32, u8, String)>> = Mutex::new(Vec::new()); // (kode tombol, ctrl|alt|shift, id)

pub fn load(data: &Path) -> String { fs::read_to_string(data.join("soundboard.json")).unwrap_or_else(|_| "{}".into()) }
pub fn save(data: &Path, v: &Value) -> std::io::Result<()> {
    let tmp = data.join("soundboard.json.tmp");
    fs::write(&tmp, v.to_string())?;
    fs::rename(tmp, data.join("soundboard.json"))?;
    apply(v);
    Ok(())
}
fn apply(v: &Value) {
    *KEYS.lock().unwrap() = v["pages"].as_array().into_iter().flatten().flat_map(|p| p["buttons"].as_array().into_iter().flatten())
        .filter_map(|b| Some((b["key"]["k"].as_i64()? as i32, b["key"]["m"].as_u64().unwrap_or(0) as u8, b["id"].as_str()?.to_string()))).collect();
}
pub fn subscribe() -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel();
    SUBS.lock().unwrap().push(tx);
    rx
}
#[cfg(windows)]
pub fn start(data: &Path) {
    #[link(name = "user32")]
    extern "system" { fn GetAsyncKeyState(key: i32) -> i16; }
    apply(&serde_json::from_str(&load(data)).unwrap_or_default());
    std::thread::spawn(|| {
        let down = |k: i32| unsafe { GetAsyncKeyState(k) } < 0;
        let mut held = std::collections::HashSet::new();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(15));
            let mods = down(0x11) as u8 | (down(0x12) as u8) << 1 | (down(0x10) as u8) << 2;
            for (k, m, id) in KEYS.lock().unwrap().iter() {
                if !down(*k) { held.remove(id); }
                // sekali per tekan, walau tombol ditahan
                else if *m == mods && held.insert(id.clone()) {
                    SUBS.lock().unwrap().retain(|t| t.send(format!("data: {id}\n\n")).is_ok());
                }
            }
        }
    });
}
#[cfg(not(windows))]
pub fn start(data: &Path) { apply(&serde_json::from_str(&load(data)).unwrap_or_default()) }
