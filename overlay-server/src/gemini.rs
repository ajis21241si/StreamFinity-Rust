//! Opsional: rapikan kalimat (tanda baca, ejaan, terjemahan) memakai Gemini API milik pengguna
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{fs, path::Path, time::Duration};

pub const MODEL: &str = "gemini-3.5-flash-lite";

/// Kunci disimpan terpisah dari config.json agar tidak pernah ikut terkirim ke overlay atau ekspor JSON
pub fn key(data: &Path) -> Option<String> { fs::read_to_string(data.join("gemini.key")).ok().map(|k| k.trim().to_string()).filter(|k| !k.is_empty()) }

fn url(model: &str) -> String {
    let base = std::env::var("SF_GEMINI_URL").unwrap_or_else(|_| "https://generativelanguage.googleapis.com/v1beta/models/".into());
    let safe = !model.is_empty() && model.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c));
    format!("{base}{}", if safe { model } else { MODEL })
}
fn client() -> Result<reqwest::blocking::Client, String> { reqwest::blocking::Client::builder().timeout(Duration::from_secs(12)).build().map_err(|e| e.to_string()) }
fn explain(code: u16) -> String {
    match code {
        400 | 401 | 403 => "kunci API ditolak".into(),
        404 => "nama model tidak ditemukan".into(),
        429 => "kuota gratis habis sementara".into(),
        c => format!("server Google error {c}"),
    }
}

/// Uji kunci lalu simpan; kunci kosong = hapus
pub fn set_key(data: &Path, key: &str, model: &str) -> Result<(), String> {
    let file = data.join("gemini.key");
    if key.is_empty() { let _ = fs::remove_file(file); return Ok(()) }
    let r = client()?.get(url(model)).header("x-goog-api-key", key).send().map_err(|_| "tidak bisa menghubungi Google, cek internet".to_string())?;
    if !r.status().is_success() { return Err(explain(r.status().as_u16())) }
    fs::write(file, key).map_err(|e| e.to_string())
}

fn wav(audio: &[f32]) -> Vec<u8> {
    let n = audio.len() as u32 * 2;
    let mut w = Vec::with_capacity(44 + n as usize);
    w.extend(b"RIFF"); w.extend((36 + n).to_le_bytes()); w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes()); w.extend(1u16.to_le_bytes()); w.extend(1u16.to_le_bytes());
    w.extend(16000u32.to_le_bytes()); w.extend(32000u32.to_le_bytes()); w.extend(2u16.to_le_bytes()); w.extend(16u16.to_le_bytes());
    w.extend(b"data"); w.extend(n.to_le_bytes());
    for x in audio { w.extend(((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()) }
    w
}

/// (teks bertanda baca, terjemahan atau "")
pub fn refine(key: &str, model: &str, audio: &[f32], target: &str) -> Result<(String, String), String> {
    let language = match target { "en" => "English", "id" => "Indonesian", "ja" => "Japanese", "ko" => "Korean", "zh" => "Chinese", "ar" => "Arabic", _ => "" };
    let mut prompt = "Transcribe this livestream speech exactly as spoken, in its original language (usually Indonesian, sometimes mixed with English and game names). Add correct punctuation and capitalization. Do not add, remove, or answer anything. Return JSON {\"text\": string, \"translation\": string}.".to_string();
    prompt += &if language.is_empty() { " Leave translation empty.".to_string() } else { format!(" Put a natural {language} translation in translation.") };
    let body = json!({"contents": [{"parts": [{"text": prompt}, {"inline_data": {"mime_type": "audio/wav", "data": STANDARD.encode(wav(audio))}}]}], "generationConfig": {"responseMimeType": "application/json"}});
    let r = client()?.post(format!("{}:generateContent", url(model))).header("x-goog-api-key", key).json(&body).send().map_err(|_| "tidak ada jawaban dari Google".to_string())?;
    if !r.status().is_success() { return Err(explain(r.status().as_u16())) }
    let v: Value = r.json().map_err(|e| e.to_string())?;
    parse(&v).ok_or_else(|| "jawaban tidak terbaca".into())
}

fn parse(v: &Value) -> Option<(String, String)> {
    let raw: String = v["candidates"][0]["content"]["parts"].as_array()?.iter().filter_map(|p| p["text"].as_str()).collect();
    let out: Value = serde_json::from_str(raw.trim()).ok()?;
    let get = |k: &str| out[k].as_str().unwrap_or("").trim().to_string();
    Some((get("text"), get("translation")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subtitle_gemini() {
        let v = json!({"candidates": [{"content": {"parts": [{"text": "{\"text\":\"Halo, semua!\",\"translation\":\"Hi all!\"}"}]}}]});
        assert_eq!(parse(&v), Some(("Halo, semua!".into(), "Hi all!".into())));
        assert_eq!(wav(&[0.0; 10]).len(), 64);
        assert!(url("../x?key=1").ends_with(MODEL));
    }
}
