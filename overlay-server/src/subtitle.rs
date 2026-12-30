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
        "accurate" => Mode { step: RATE * 2, end: RATE * 8 / 10, max: RATE * 15, threads: 6 },
        "fast" => Mode { step: RATE, end: RATE / 2, max: RATE * 7, threads: 4 },
        _ => Mode { step: usize::MAX, end: RATE * 6 / 10, max: RATE * 7, threads: 2 }, // ringan
    }
}

/// Pemotong kalimat berdasarkan kekerasan suara (VAD energi)
#[derive(Default)]
struct Segmenter { rest: Vec<f32>, pre: VecDeque<f32>, utt: Vec<f32>, silence: usize, voiced: usize, noise: f32 }
impl Segmenter {
    /// Mengembalikan kalimat yang selesai; None di dalamnya = terlalu pendek, buang
    fn push(&mut self, pcm: &[f32], m: &Mode) -> Vec<Option<Vec<f32>>> {
        let mut done = vec![];
        self.rest.extend_from_slice(pcm);
        while self.rest.len() >= FRAME {
            let f: Vec<f32> = self.rest.drain(..FRAME).collect();
            let rms = (f.iter().map(|x| x * x).sum::<f32>() / FRAME as f32).sqrt();
            let voiced = rms > (self.noise * 3.0).max(0.008);
            if !voiced { self.noise = self.noise * 0.95 + rms * 0.05 }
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
        let lang = c["lang"].as_str().filter(|l| *l != "auto" && whisper_rs::get_lang_id(l).is_some()).unwrap_or("auto").to_string();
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
        assert_eq!(tidy(" [Musik] halo (tertawa) semua ♪"), "halo semua");
    }
}
