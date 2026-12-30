//! Port tts.js: Gemini TTS, Piper (offline), Google Translate, dengan cache di disk
use crate::App;
use base64::Engine;
use reqwest::blocking::Client;
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::{collections::HashMap, fs, io::Write, path::{Path, PathBuf}, process::{Command, Stdio}, sync::Mutex, thread, time::{Duration, Instant}};
use unicode_normalization::UnicodeNormalization;

type R<T> = Result<T, String>;
fn e<T: std::fmt::Display>(x: T) -> String { x.to_string() }
static PIPER: Mutex<()> = Mutex::new(()); // satu per satu agar CPU tidak terbebani
static INSTALL: Mutex<()> = Mutex::new(());
static WARNED: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);
const HF: &str = "https://huggingface.co/rhasspy/piper-voices/resolve/67265bba2397cfb86ff687cfc7ffe3a0e3c3aa55/id/id_ID/news_tts/medium/id_ID-news_tts-medium.onnx";

pub fn clean(t: &str) -> String {
    let t: String = t.nfkc().map(|c| if "_.-|".contains(c) { ' ' } else { c }).collect();
    // buang deret 4 angka atau lebih
    let (mut s, mut digits) = (String::new(), String::new());
    for c in t.chars().chain([' ']) {
        if c.is_ascii_digit() { digits.push(c); continue }
        if digits.len() < 4 { s += &digits }
        digits.clear();
        s.push(if c.is_alphanumeric() || c.is_whitespace() || ",!?'".contains(c) { c } else { ' ' });
    }
    // huruf yang sama 4x atau lebih jadi 2
    let v: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for run in v.chunk_by(|a, b| a == b) {
        out.extend(if run[0].is_alphabetic() && run.len() >= 4 { &run[..2] } else { run });
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn piper_dir(d: &Path) -> (PathBuf, PathBuf) { (d.join("piper/piper/piper.exe"), d.join("piper/id-news-v1.onnx")) }
pub fn piper_ready(d: &Path) -> bool {
    let (exe, model) = piper_dir(d);
    exe.exists() && model.exists() && model.with_extension("onnx.json").exists()
}
pub(crate) fn download(url: &str, file: &Path, log: &dyn Fn(&str), label: &str) -> R<()> {
    let mut r = Client::builder().timeout(None).build().map_err(e)?.get(url).send().map_err(e)?;
    if !r.status().is_success() { return Err(format!("Unduhan {label} gagal ({})", r.status().as_u16())) }
    let total = r.content_length().unwrap_or(0);
    let part = PathBuf::from(format!("{}.part", file.display()));
    let mut out = fs::File::create(&part).map_err(e)?;
    let (mut got, mut next, mut buf) = (0u64, 25u64, vec![0; 65536]);
    loop {
        let n = std::io::Read::read(&mut r, &mut buf).map_err(e)?;
        if n == 0 { break }
        out.write_all(&buf[..n]).map_err(e)?;
        got += n as u64;
        if total > 0 && got * 100 / total >= next { log(&format!("Mengunduh {label}: {next}%")); next += 25 }
    }
    if total > 0 && got < total { return Err(format!("Unduhan {label} terputus")) }
    drop(out);
    fs::rename(part, file).map_err(e)
}
pub fn install_piper(data: &Path, log: &dyn Fn(&str)) -> R<()> {
    if !cfg!(windows) { return Err("Hanya untuk Windows".into()) }
    let _one = INSTALL.lock().map_err(e)?;
    let dir = data.join("piper");
    let (exe, model) = piper_dir(data);
    fs::create_dir_all(&dir).map_err(e)?;
    if !exe.exists() {
        let z = dir.join("piper.zip");
        download("https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_windows_amd64.zip", &z, log, "mesin suara")?;
        zip::ZipArchive::new(fs::File::open(&z).map_err(e)?).map_err(e)?.extract(&dir).map_err(|_| "Gagal membuka file unduhan")?;
        fs::remove_file(z).map_err(e)?;
    }
    download(&format!("{HF}.json"), &model.with_extension("onnx.json"), log, "pengaturan suara")?;
    if !model.exists() { download(HF, &model, log, "suara Indonesia")? }
    log("Suara offline siap dipakai");
    Ok(())
}
fn piper(data: &Path, text: &str) -> R<Vec<u8>> {
    if !piper_ready(data) { return Err("Suara offline belum diunduh".into()) }
    let _one = PIPER.lock().map_err(e)?;
    let (exe, model) = piper_dir(data);
    let out = data.join("piper/out.wav");
    let mut cmd = Command::new(&exe);
    cmd.arg("--model").arg(model).arg("--output_file").arg(&out).current_dir(exe.parent().unwrap()).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000); // tanpa jendela
    let mut p = cmd.spawn().map_err(e)?;
    if let Some(mut i) = p.stdin.take() { let _ = writeln!(i, "{}", text.split_whitespace().collect::<Vec<_>>().join(" ")); }
    let start = Instant::now();
    let status = loop {
        if let Some(s) = p.try_wait().map_err(e)? { break s }
        if start.elapsed() > Duration::from_secs(20) { let _ = p.kill(); }
        thread::sleep(Duration::from_millis(50));
    };
    let res = if status.success() { fs::read(&out).map_err(e) } else { Err(format!("Suara offline gagal (kode {})", status.code().unwrap_or(-1))) };
    let _ = fs::remove_file(out);
    res
}
fn wav(pcm: &[u8], rate: u32) -> Vec<u8> {
    let mut h = b"RIFF".to_vec();
    h.extend((36 + pcm.len() as u32).to_le_bytes());
    h.extend(b"WAVEfmt ");
    for x in [16u32, 0x0001_0001, rate, rate * 2, 0x0010_0002] { h.extend(x.to_le_bytes()) }
    h.extend(b"data");
    h.extend((pcm.len() as u32).to_le_bytes());
    h.extend(pcm);
    h
}
fn gemini(text: &str, voice: &str, key: &str) -> R<Vec<u8>> {
    if key.is_empty() { return Err("API key Gemini belum diisi".into()) }
    let p: Vec<&str> = voice.split(':').collect();
    let (gender, emotion) = (*p.get(1).unwrap_or(&"pria"), *p.get(2).unwrap_or(&"ceria"));
    let speed: f64 = p.get(3).and_then(|x| x.parse().ok()).unwrap_or(1.0);
    let name = if gender == "pria" { if matches!(emotion, "berwibawa" | "seram") { "Charon" } else { "Orus" } } else if emotion == "tegas" { "Kore" } else { "Aoede" };
    let tempo = if speed < 0.9 { "tempo lambat dan jelas" } else if speed > 1.1 { "tempo cepat" } else { "tempo normal" };
    let style = match emotion {
        "sedih" => "nada sedih, lembut, penuh empati", "tegas" => "nada tegas, lantang, jelas dan lugas",
        "puitis" => "nada puitis, hangat, penuh penghayatan", "berwibawa" => "nada berwibawa, tenang dan dalam seperti narator dokumenter",
        "seram" => "nada seram, misterius, pelan seperti berbisik", _ => "nada ceria, antusias, ramah dan bersemangat",
    };
    let body = json!({"contents":[{"role":"user","parts":[{"text":text,"speech_metadata":{"style":format!("Bahasa Indonesia dengan logat Indonesia alami, {style}, {tempo}")}}]}],
        "generationConfig":{"responseModalities":["AUDIO"],"speechConfig":{"voiceConfig":{"prebuiltVoiceConfig":{"voiceName":name}}}}});
    let mut err = String::new();
    for model in ["gemini-3.8-flash-tts", "gemini-3.8-flash-lite-tts"] {
        let r = Client::new().post(format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent")).timeout(Duration::from_secs(20)).header("x-goog-api-key", key).json(&body).send().map_err(e)?;
        let status = r.status().as_u16();
        let j: Value = r.json().unwrap_or_default();
        if !(200..300).contains(&status) {
            err = if status == 429 { "batas pemakaian Gemini tercapai".into() } else { format!("Gemini {status}: {}", j["error"]["message"].as_str().unwrap_or("gagal")) };
            if status == 429 || status == 404 { continue }
            return Err(err);
        }
        let a = j["candidates"][0]["content"]["parts"].as_array().and_then(|x| x.iter().find_map(|p| p.get("inlineData"))).ok_or("Gemini tidak mengirim audio")?;
        let data = base64::engine::general_purpose::STANDARD.decode(a["data"].as_str().unwrap_or("")).map_err(e)?;
        let rate = a["mimeType"].as_str().and_then(|m| m.split("rate=").nth(1)).and_then(|r| r.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).unwrap_or(24000);
        return Ok(if data.starts_with(b"RIFF") { data } else { wav(&data, rate) });
    }
    Err(err)
}
fn translate(text: &str) -> R<Vec<u8>> {
    let short: String = text.chars().take(200).collect();
    let r = Client::new().get("https://translate.google.com/translate_tts").query(&[("ie", "UTF-8"), ("client", "tw-ob"), ("tl", "id"), ("q", &short)]).timeout(Duration::from_secs(5)).send().map_err(e)?;
    if !r.status().is_success() { return Err(format!("Google Translate {}", r.status().as_u16())) }
    r.bytes().map(|b| b.to_vec()).map_err(e)
}
impl App {
    fn warn(&self, m: String) {
        let mut w = WARNED.lock().unwrap();
        let w = w.get_or_insert_with(HashMap::new);
        if w.get(&m).is_none_or(|t| t.elapsed() > Duration::from_secs(30)) { w.insert(m.clone(), Instant::now()); self.log(&m) }
    }
    pub fn speak(&self, text: &str, voice: &str) -> R<(Vec<u8>, &'static str)> {
        let kind = |b: &[u8]| if b.starts_with(b"RIFF") { "audio/wav" } else { "audio/mpeg" };
        let text = Some(clean(text)).filter(|t| !t.is_empty()).unwrap_or("halo".into());
        let dir = self.data.join("tts-cache");
        let hash: String = Sha1::digest(format!("{voice}|{text}")).iter().map(|b| format!("{b:02x}")).collect();
        let file = dir.join(hash);
        if let Ok(d) = fs::read(&file) { let k = kind(&d); return Ok((d, k)) }
        let is_gemini = voice.starts_with("gemini");
        let main = if is_gemini { gemini(&text, voice, self.config()["geminiKey"].as_str().unwrap_or("")) } else if voice == "gtranslate" { translate(&text) } else { piper(&self.data, &text) };
        let primary = main.is_ok();
        let data = match main {
            Ok(d) => d,
            Err(m) => {
                self.warn(format!("Suara yang dipilih gagal ({m}), memakai suara cadangan"));
                let offline = if is_gemini && piper_ready(&self.data) { piper(&self.data, &text).map_err(|x| self.warn(x)).ok() } else { None };
                offline.or_else(|| translate(&text).map_err(|x| self.warn(x)).ok()).unwrap_or_default()
            }
        };
        if data.is_empty() { return Err("Suara gagal dibuat. Periksa internet.".into()) }
        if primary && fs::create_dir_all(&dir).is_ok() {
            let _ = fs::write(&file, &data);
            let mut all: Vec<_> = fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path()))).collect();
            if all.len() > 2000 { all.sort(); for f in all.iter().take(500) { let _ = fs::remove_file(&f.1); } }
        }
        let k = kind(&data);
        Ok((data, k))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rapikan_nama() {
        assert_eq!(clean("Budi_123456 haloooo!! 12 ★"), "Budi haloo!! 12");
        assert_eq!(wav(&[0, 0], 24000).len(), 46);
    }
}
