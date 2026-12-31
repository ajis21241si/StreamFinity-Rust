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
/// cadangan pengaturan ke folder Downloads (tanpa file audio)
pub fn export(data: &Path) -> std::io::Result<()> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
    fs::copy(data.join("soundboard.json"), Path::new(&home).join("Downloads").join("streamfinity-soundboard.json")).map(|_| ())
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
            std::thread::sleep(std::time::Duration::from_millis(5));
            let mods = down(0x11) as u8 | (down(0x12) as u8) << 1 | (down(0x10) as u8) << 2;
            let keys = KEYS.lock().unwrap();
            for (k, m, id) in keys.iter() {
                if !down(*k) { held.remove(id); continue }
                // tombol tanpa Ctrl/Alt/Shift tetap jalan walau Shift ditahan (lari di game)
                let matched = *m == mods || (*m == 0 && !keys.iter().any(|x| x.0 == *k && x.1 == mods));
                // sekali per tekan, walau tombol ditahan
                if held.insert(id.clone()) && matched {
                    SUBS.lock().unwrap().retain(|t| t.send(format!("data: {id}\n\n")).is_ok());
                }
            }
        }
    });
}
#[cfg(not(windows))]
pub fn start(data: &Path) { apply(&serde_json::from_str(&load(data)).unwrap_or_default()) }
