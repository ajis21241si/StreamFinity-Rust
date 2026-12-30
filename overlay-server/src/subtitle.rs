//! Live Subtitle: audio 16 kHz dari halaman utama -> whisper.cpp lokal -> preview dan overlay OBS
use crate::{ev, tts, App};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::{collections::VecDeque, fs, sync::{mpsc, Arc, Mutex}, thread, time::{Duration, Instant}};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState};

pub const RATE: usize = 16_000;
const FRAME: usize = 480; // 30 ms
const HF: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/";
/// (nama di pengaturan, file, SHA-1 dari models/README.md milik whisper.cpp)
const MODELS: [(&str, &str, &str); 5] = [
    ("tiny", "ggml-tiny.bin", "bd577a113a864445d4c299885e0cb97d4ba92b5f"),
    ("base", "ggml-base.bin", "465707469ff3a37a2b9b8d8f89f2f99de7299dac"),
    ("small", "ggml-small.bin", "55356645c2b361a969dfd0ef2c5a50d530afd8d5"),
    ("medium", "ggml-medium.bin", "fd9727b6e1217c2f614f9b698455c4ffd82463b4"),
    ("large", "ggml-large-v3-turbo-q5_0.bin", "e050f7970618a659205450ad97eb95a18d69c9ee"),
];
static DOWNLOAD: Mutex<()> = Mutex::new(());

/// step = jarak subtitle sementara (MAX = tidak ada), threads = batas core yang dipakai
struct Mode { step: usize, end: usize, max: usize, threads: usize }
fn mode(name: &str) -> Mode {
    match name {
        "accurate" => Mode { step: RATE * 2, end: RATE * 8 / 10, max: RATE * 15, threads: 8 },
        "fast" => Mode { step: RATE, end: RATE / 2, max: RATE * 7, threads: 6 },
        _ => Mode { step: usize::MAX, end: RATE * 6 / 10, max: RATE * 7, threads: 4 }, // ringan
    }
}

/// Pemotong kalimat berdasarkan kekerasan suara (VAD energi)
#[derive(Default)]
struct Segmenter { rest: Vec<f32>, pre: VecDeque<f32>, utt: Vec<f32>, silence: usize, voiced: usize, recent: VecDeque<f32> }
impl Segmenter {
    /// Mengembalikan kalimat yang selesai; None di dalamnya = terlalu pendek, buang
    fn push(&mut self, pcm: &[f32], m: &Mode) -> Vec<Option<Vec<f32>>> {
        let mut done = vec![];
        self.rest.extend_from_slice(pcm);
        while self.rest.len() >= FRAME {
            let f: Vec<f32> = self.rest.drain(..FRAME).collect();
            let rms = (f.iter().map(|x| x * x).sum::<f32>() / FRAME as f32).sqrt();
            // bising latar = bagian terpelan dalam 3 detik terakhir, juga dipelajari saat dianggap bersuara
            self.recent.push_back(rms);
            if self.recent.len() > 100 { self.recent.pop_front(); }
            let noise = if self.recent.len() < 10 { 0.0 } else { self.recent.iter().copied().fold(f32::MAX, f32::min) };
            let voiced = rms > (noise * 2.5).clamp(0.008, 0.08);
            if self.utt.is_empty() {
                if !voiced { self.pre.extend(&f); while self.pre.len() > RATE * 3 / 10 { self.pre.pop_front(); } continue }
                self.utt.extend(self.pre.drain(..));
            }
            self.utt.extend(&f);
            if voiced { self.voiced += FRAME; self.silence = 0 } else { self.silence += FRAME }
            if self.silence >= m.end || self.utt.len() >= m.max {
                let u = std::mem::take(&mut self.utt);
                done.push((self.voiced >= RATE / 5).then_some(u));
                self.voiced = 0; self.silence = 0;
            }
        }
        done
    }
}

/// Buang penanda bukan ucapan seperti [Musik], (tertawa), atau not balok
fn tidy(t: &str) -> String {
    let (mut out, mut depth) = (String::new(), 0i32);
    for c in t.chars() {
        match c { '[' | '(' => depth += 1, ']' | ')' => depth = (depth - 1).max(0), '♪' => {}, c if depth == 0 => out.push(c), _ => {} }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn run(state: &mut WhisperState, audio: &[f32], lang: &str, translate: bool, accurate: bool, max_threads: usize) -> Result<(String, String), String> {
    let mut a = audio.to_vec();
    a.resize(a.len().max(RATE * 11 / 10), 0.0); // whisper menolak audio di bawah 1 detik
    let threads = thread::available_parallelism().map_or(4, |n| n.get()).div_euclid(2).clamp(1, max_threads); // sisakan separuh core untuk game dan OBS
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_n_threads(threads as i32);
    p.set_language(Some(lang));
    p.set_translate(translate);
    p.set_no_context(true);
    p.set_no_timestamps(true);
    p.set_single_segment(true);
    p.set_suppress_blank(true);
    p.set_suppress_nst(true);
    p.set_print_special(false);
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_timestamps(false);
    // encoder hanya memproses sepanjang audio (bukan 30 detik penuh): jauh lebih cepat
    if !accurate { p.set_audio_ctx((a.len() * 50 / RATE + 64).clamp(512, 1500) as i32) }
    state.full(p, &a).map_err(|e| e.to_string())?;
    let mut text = String::new();
    for s in state.as_iter() {
        if s.no_speech_probability() < 0.6 { text += &s.to_str_lossy().map_err(|e| e.to_string())? }
    }
    let detected = whisper_rs::get_lang_str(state.full_lang_id_from_state()).unwrap_or("").to_string();
    Ok((tidy(&text), detected))
}

impl App {
    pub fn sub_config(&self) -> Value { let v = self.config()["subtitle"].clone(); if v.is_object() { v } else { json!({}) } }
    pub fn sub_save(&self, v: &Value) -> std::io::Result<()> {
        if !v.is_object() { return Ok(()) }
        let mut h = self.hub.lock().unwrap(); // satu kunci, agar penulisan tidak bertabrakan
        let mut conf = self.config();
        conf["subtitle"] = v.clone();
        self.save_config(&conf)?;
        h.subtitle(ev("style", v));
        Ok(())
    }
    pub fn sub_text(&self, v: Value) { self.hub.lock().unwrap().subtitle(ev("text", &v)) }
    fn sub_status(&self, state: &str, msg: &str) {
        let v = json!({"state": state, "msg": msg});
        let mut h = self.hub.lock().unwrap();
        h.sub_status = v.clone();
        h.subtitle(ev("status", &v));
    }
    pub fn sub_stop(&self) { *self.mic.lock().unwrap() = None; self.sub_status("off", "Berhenti") }
    /// false = sesi tidak ada (belum dimulai atau sudah mati)
    pub fn sub_audio(&self, pcm: &[u8]) -> bool {
        let data: Vec<f32> = pcm.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect();
        match self.mic.lock().unwrap().as_ref().map(|tx| tx.try_send(data)) {
            Some(Ok(())) | Some(Err(mpsc::TrySendError::Full(_))) => true, // penuh: potongan dibuang
            _ => false,
        }
    }
    pub fn sub_start(self: &Arc<Self>) {
        let (tx, rx) = mpsc::sync_channel(40); // paling banyak sekitar 10 detik antrean
        *self.mic.lock().unwrap() = Some(tx); // sesi lama berhenti karena pengirimnya hilang
        let app = self.clone();
        thread::spawn(move || if let Err(e) = app.listen(rx) { app.sub_status("error", &e); app.log(&format!("Live Subtitle: {e}")) });
    }
    fn sub_note(&self, line: String) {
        let mut h = self.sub_log.lock().unwrap();
        h.push_back(line);
        if h.len() > 20 { h.pop_front(); }
    }
    /// Rekaman contoh diproses dengan tiap pengaturan; hasilnya berupa laporan teks untuk dikirim ke pengembang
    pub fn sub_selftest(&self, pcm: &[u8], client: &str) -> Result<String, String> {
        static BUSY: Mutex<()> = Mutex::new(());
        let _one = BUSY.try_lock().map_err(|_| "Tes sedang berjalan")?;
        self.sub_stop();
        let audio: Vec<f32> = pcm.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect();
        if audio.len() < RATE * 3 { return Err("Rekaman terlalu pendek, cek mikrofon".into()) }
        let sec = |n: usize| n as f32 / RATE as f32;
        let cores = thread::available_parallelism().map_or(0, |n| n.get());
        let mut out = format!("TES LIVE SUBTITLE StreamFinity\nSistem: {} | CPU: {} | thread: {cores}\n{client}\n", std::env::consts::OS, std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_default());
        let mut rms: Vec<f32> = audio.chunks(FRAME).map(|f| (f.iter().map(|x| x * x).sum::<f32>() / f.len() as f32).sqrt()).collect();
        rms.sort_by(f32::total_cmp);
        let peak = audio.iter().fold(0.0f32, |a, x| a.max(x.abs()));
        out += &format!("Suara: {:.1} dtk, puncak {peak:.3}, latar {:.4}, bicara {:.4}\n\nPemotongan kalimat (jeda):\n", sec(audio.len()), rms[rms.len() / 10], rms[rms.len() * 9 / 10]);
        for name in ["light", "accurate"] {
            let mut seg = Segmenter::default();
            let mut parts: Vec<String> = seg.push(&audio, &mode(name)).iter().flatten().map(|u| format!("{:.1}", sec(u.len()))).collect();
            if !seg.utt.is_empty() { parts.push(format!("sisa {:.1}", sec(seg.utt.len()))) }
            out += &format!("  {name}: {} dtk\n", parts.join(", "));
        }
        whisper_rs::install_logging_hooks();
        let c = self.sub_config();
        let chosen = c["model"].as_str().unwrap_or("base");
        let mut names = vec!["tiny"];
        if chosen != "tiny" { names.push(chosen) }
        out += &format!("\nWhisper: {}\n", whisper_rs::print_system_info());
        // 5 detik pertama = panjang satu kalimat biasa
        let clip = &audio[..audio.len().min(RATE * 5)];
        for name in names {
            let t = Instant::now();
            let ctx = WhisperContext::new_with_params(self.model(name)?, WhisperContextParameters::default()).map_err(|e| format!("Model gagal dimuat: {e}"))?;
            let mut state = ctx.create_state().map_err(|e| format!("Memori tidak cukup: {e}"))?;
            out += &format!("\nModel {name} (muat {} ms)\n", t.elapsed().as_millis());
            // (bahasa, encoder penuh?, thread maks)
            for (lang, full, threads) in [("id", false, 2), ("id", false, 4), ("id", false, 8), ("auto", false, 4), ("id", true, 4)] {
                let t = Instant::now();
                let (text, detected) = run(&mut state, clip, lang, false, full, threads)?;
                let used = (cores / 2).clamp(1, threads);
                out += &format!("  bahasa {lang}{}, {used} thread: {} ms | {detected} | {text}\n", if full { ", penuh" } else { "" }, t.elapsed().as_millis());
            }
            if name == chosen {
                let (text, _) = run(&mut state, &audio, "id", false, true, 8)?;
                out += &format!("  seluruh rekaman: {text}\n");
            }
        }
        out += &format!("\nSesi live terakhir:\n{}\n", self.sub_log.lock().unwrap().iter().cloned().collect::<Vec<_>>().join("\n"));
        let _ = fs::write(self.data.join("tes-subtitle.txt"), &out);
        Ok(out)
    }
    fn model(&self, name: &str) -> Result<std::path::PathBuf, String> {
        // SF_WHISPER_MODEL: pakai file model sendiri (juga untuk tes)
        if let Some(p) = std::env::var_os("SF_WHISPER_MODEL") { return Ok(p.into()) }
        let (_, file, sha) = MODELS.iter().find(|m| m.0 == name).unwrap_or(&MODELS[1]);
        let dir = self.data.join("whisper");
        let path = dir.join(file);
        let _one = DOWNLOAD.lock().map_err(|e| e.to_string())?;
        if path.exists() { return Ok(path) }
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let new = dir.join(format!("{file}.baru"));
        tts::download(&format!("{HF}{file}"), &new, &|m| self.sub_status("loading", m), "model suara")?;
        let mut hash = Sha1::new();
        std::io::copy(&mut fs::File::open(&new).map_err(|e| e.to_string())?, &mut hash).map_err(|e| e.to_string())?;
        let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if got != *sha { let _ = fs::remove_file(new); return Err("File model rusak, coba lagi".into()) }
        fs::rename(new, &path).map_err(|e| e.to_string())?;
        Ok(path)
    }
    /// Satu thread per sesi: model dimuat sekali dan dilepas saat sesi selesai
    fn listen(&self, rx: mpsc::Receiver<Vec<f32>>) -> Result<(), String> {
        let c = self.sub_config();
        let accurate = c["mode"] == "accurate";
        let m = mode(c["mode"].as_str().unwrap_or("light"));
        whisper_rs::install_logging_hooks();
        let lang = Some(c["lang"].as_str().unwrap_or("id")).filter(|l| *l != "auto" && whisper_rs::get_lang_id(l).is_some()).unwrap_or("auto").to_string();
        let translate = c["translate"] == "en";
        let name = c["model"].as_str().unwrap_or("base").to_string();
        self.sub_status("loading", "Menyiapkan model suara...");
        let path = self.model(&name)?;
        let ctx = WhisperContext::new_with_params(&path, WhisperContextParameters::default()).map_err(|e| format!("Model gagal dimuat: {e}"))?;
        let mut state = ctx.create_state().map_err(|e| format!("Memori tidak cukup: {e}"))?;
        while rx.try_recv().is_ok() {} // suara selama memuat sudah basi
        self.sub_status("listening", "Mendengarkan");
        let (mut seg, mut id, mut seen) = (Segmenter::default(), 0u64, 0usize);
        let mut cost = 0; // lama proses terakhir, dalam jumlah sampel
        // id unik antar sesi, agar overlay tidak menganggapnya kalimat lama
        let base = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        loop {
            let first = match rx.recv_timeout(Duration::from_secs(60)) {
                Ok(x) => x,
                Err(e) => { if e == mpsc::RecvTimeoutError::Timeout { self.sub_stop() } return Ok(()) }
            };
            let mut finished = seg.push(&first, &m);
            while let Ok(x) = rx.try_recv() { finished.extend(seg.push(&x, &m)) }
            for u in finished {
                seen = 0;
                let n = base + id;
                id += 1;
                let Some(u) = u else { self.sub_text(json!({"id": n, "text": "", "final": true})); continue };
                let t = Instant::now();
                let (text, detected) = run(&mut state, &u, &lang, false, accurate, m.threads)?;
                self.sub_note(format!("kalimat {:.1} dtk, diproses {} ms, thread maks {}, model {name}, bahasa {detected}: {text}", u.len() as f32 / RATE as f32, t.elapsed().as_millis(), m.threads));
                self.sub_text(json!({"id": n, "text": text, "lang": detected, "final": true, "ms": t.elapsed().as_millis() as u64}));
                // terjemahan dikirim menyusul, jadi teks asli tidak menunggu
                if translate && !text.is_empty() {
                    let tr = if detected == "en" { text.clone() } else { run(&mut state, &u, &detected, true, accurate, m.threads)?.0 };
                    self.sub_text(json!({"id": n, "tr": tr, "final": true}));
                }
            }
            if !seg.utt.is_empty() && seg.voiced >= RATE / 5 && seg.utt.len() >= seen.saturating_add(m.step.max(cost * 2)) {
                seen = seg.utt.len();
                let t = Instant::now();
                let (text, detected) = run(&mut state, &seg.utt, &lang, false, accurate, m.threads)?;
                cost = (t.elapsed().as_millis() as usize) * RATE / 1000; // CPU lambat = lebih jarang
                if !text.is_empty() { self.sub_text(json!({"id": base + id, "text": text, "lang": detected, "final": false, "ms": t.elapsed().as_millis() as u64})) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn potong_kalimat() {
        let (mut s, m) = (Segmenter::default(), mode("light"));
        let tone = |sec: usize| (0..sec).map(|i| if i % 2 == 0 { 0.2 } else { -0.2 }).collect::<Vec<f32>>();
        assert!(s.push(&vec![0.0; RATE], &m).is_empty() && s.utt.is_empty()); // hening diabaikan
        assert!(s.push(&tone(RATE), &m).is_empty());
        let done = s.push(&vec![0.0; RATE], &m);
        assert!(matches!(&done[..], [Some(u)] if u.len() > RATE));
        s.push(&tone(FRAME), &m);
        assert!(matches!(&s.push(&vec![0.0; RATE], &m)[..], [None])); // bunyi klik
        assert_eq!(s.push(&tone(RATE * 15), &m).len(), 2); // bicara terus dipotong
        // kipas/AC berisik: jeda bicara tetap harus terdeteksi
        let fan = |sec: usize| tone(sec).iter().map(|x| x * 0.1).collect::<Vec<f32>>();
        let mut s = Segmenter::default();
        s.push(&fan(RATE * 4), &m);
        s.utt.clear(); s.voiced = 0; s.silence = 0;
        assert!(s.push(&tone(RATE * 2), &m).is_empty());
        assert!(matches!(&s.push(&fan(RATE), &m)[..], [Some(u)] if u.len() < RATE * 4));
        assert_eq!(tidy(" [Musik] halo (tertawa) semua ♪"), "halo semua");
    }
}
