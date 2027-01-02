//! Live Subtitle: audio 16 kHz dari halaman utama -> sherpa-onnx lokal -> preview dan overlay OBS
use crate::{ev, gemini, tts, App};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OnlineRecognizer, OnlineRecognizerConfig, OnlineStream};
use std::{collections::VecDeque, fs, path::{Path, PathBuf}, sync::{mpsc, Arc, Mutex}, thread, time::{Duration, Instant}};

pub const RATE: usize = 16_000;
const FRAME: usize = 480; // 30 ms
const END: usize = RATE * 6 / 10; // jeda yang menutup kalimat (mode Whisper)
const MAX: usize = RATE * 12;
const LIVE_MAX: usize = RATE * 20; // batas satu kalimat di mode Instan
const PRE: usize = RATE; // suara terakhir yang diulang setelah reset saat hening
const URL: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/";
static DOWNLOAD: Mutex<()> = Mutex::new(());

// model streaming 8 bahasa (ar en id ja ru th vi zh): kata keluar selagi diucapkan
const STREAM: &str = "sherpa-onnx-streaming-zipformer-ar_en_id_ja_ru_th_vi_zh-2025-02-10";
const STREAM_SHA1: &str = "cf7027eef72e08ef9de21047a47e89b9ec981932";
const PARTS: [&str; 4] = ["encoder-epoch-75-avg-11-chunk-16-left-128.int8.onnx", "decoder-epoch-75-avg-11-chunk-16-left-128.onnx", "joiner-epoch-75-avg-11-chunk-16-left-128.int8.onnx", "tokens.txt"];

/// (nama di pengaturan, SHA-1 arsip)
const WHISPER: [(&str, &str); 3] = [
    ("tiny", "6b79d8a065251a9656964a4af7780c63fa2ac4d4"),
    ("base", "9d8f4a54b84917f55a8d23ed0dde6b7f47b4c9b0"),
    ("small", "b44ba60194ad218e7e8f4d6d1d5d59b8eb79d0ab"),
];

fn recognizer(dir: &std::path::Path, threads: i32) -> Result<OnlineRecognizer, String> {
    let f = |i: usize| Some(dir.join(PARTS[i]).to_string_lossy().into_owned());
    let mut c = OnlineRecognizerConfig::default();
    c.model_config.transducer.encoder = f(0);
    c.model_config.transducer.decoder = f(1);
    c.model_config.transducer.joiner = f(2);
    c.model_config.tokens = f(3);
    c.model_config.num_threads = threads;
    c.decoding_method = Some("modified_beam_search".into());
    c.enable_endpoint = true;
    c.rule1_min_trailing_silence = 2.4;
    c.rule2_min_trailing_silence = 1.0; // jeda sependek ini menutup kalimat
    c.rule3_min_utterance_length = 20.0;
    OnlineRecognizer::create(&c).ok_or_else(|| "Model streaming gagal dimuat".into())
}

/// Model menulis huruf besar semua; jadikan huruf kalimat
fn sentence(t: &str) -> String {
    let low = t.trim().to_lowercase();
    let mut c = low.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

fn feed(r: &OnlineRecognizer, s: &OnlineStream, audio: &[f32]) -> String {
    s.accept_waveform(RATE as i32, audio);
    while r.is_ready(s) { r.decode(s) }
    r.get_result(s).map_or(String::new(), |x| sentence(&x.text))
}

/// Gerbang suara: hening dan bising kecil dijadikan nol agar tidak keluar teks sendiri
#[derive(Default)]
struct Gate { pre: VecDeque<f32>, loud: usize, open: usize }
impl Gate {
    fn push(&mut self, data: &[f32]) -> Vec<f32> {
        let mut out = Vec::with_capacity(data.len());
        for f in data.chunks(RATE / 50) { // 20 ms
            let rms = (f.iter().map(|x| x * x).sum::<f32>() / f.len() as f32).sqrt();
            self.loud = if rms > 0.015 { self.loud + 1 } else { 0 };
            // minimal 60 ms keras, agar klik keyboard/mouse tidak dianggap bicara
            if self.loud >= 3 { if self.open == 0 { out.extend(self.pre.drain(..)) } self.open = RATE }
            if self.open > 0 { out.extend_from_slice(f); self.open = self.open.saturating_sub(f.len()) }
            else {
                out.resize(out.len() + f.len(), 0.0);
                self.pre.extend(f);
                while self.pre.len() > RATE * 3 / 10 { self.pre.pop_front(); }
            }
        }
        out
    }
}

/// language "" = deteksi otomatis; task "transcribe" atau "translate" (ke Inggris)
fn whisper((dir, name): &(PathBuf, String), language: &str, task: &str) -> Result<OfflineRecognizer, String> {
    let f = |end: &str| Some(dir.join(format!("{name}-{end}")).to_string_lossy().into_owned());
    let mut c = OfflineRecognizerConfig::default();
    c.model_config.whisper.encoder = f("encoder.int8.onnx");
    c.model_config.whisper.decoder = f("decoder.int8.onnx");
    c.model_config.whisper.language = Some(language.into());
    c.model_config.whisper.task = Some(task.into());
    c.model_config.tokens = f("tokens.txt");
    c.model_config.num_threads = 2; // sisakan CPU untuk game dan encoder live
    OfflineRecognizer::create(&c).ok_or_else(|| "Model Whisper gagal dimuat".into())
}

/// Koreksi hanya dipakai bila masih mirip teks instan, agar tidak mengganti dengan kalimat ngawur
fn similar(draft: &str, fixed: &str) -> bool {
    let words = |t: &str| t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect::<std::collections::HashSet<_>>();
    let (a, b) = (words(draft), words(fixed));
    !b.is_empty() && a.intersection(&b).count() * 3 >= a.len().max(b.len())
}

/// Buang huruf asing (mis. Mandarin) saat bahasa Indonesia/Inggris, dan serpihan seperti "B" atau "♪"
fn clean(text: &str, lang: &str) -> String {
    let latin = lang == "id" || lang == "en";
    let kept: String = text.chars().filter(|&c| c != '♪' && !(latin && c.is_alphabetic() && c >= '\u{370}')).collect();
    let kept = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    let letters = kept.chars().filter(|c| c.is_alphabetic()).count();
    let short = !kept.contains(' ') && letters <= 2 && !["ya", "ok", "hi", "no"].contains(&kept.to_lowercase().trim_matches(|c: char| !c.is_alphabetic()));
    if letters == 0 || short { String::new() } else { kept }
}

/// (teks, kode bahasa)
fn run(r: &OfflineRecognizer, audio: &[f32]) -> (String, String) {
    let s = r.create_stream();
    s.accept_waveform(RATE as i32, audio);
    r.decode(&s);
    s.get_result().map_or_else(Default::default, |x| (tidy(&x.text), x.lang.trim_matches(['<', '|', '>']).to_string()))
}

/// Pemotong kalimat berdasarkan kekerasan suara (VAD energi)
#[derive(Default)]
struct Segmenter { rest: Vec<f32>, pre: VecDeque<f32>, utt: Vec<f32>, silence: usize, voiced: usize, recent: VecDeque<f32> }
impl Segmenter {
    /// Mengembalikan kalimat yang selesai; None di dalamnya = terlalu pendek, buang
    fn push(&mut self, pcm: &[f32]) -> Vec<Option<Vec<f32>>> {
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
            if self.silence >= END || self.utt.len() >= MAX {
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
        let (tx, rx) = mpsc::sync_channel(100); // paling banyak sekitar 10 detik antrean
        *self.mic.lock().unwrap() = Some(tx); // sesi lama berhenti karena pengirimnya hilang
        let app = self.clone();
        thread::spawn(move || if let Err(e) = app.listen(rx) { app.sub_status("error", &e); app.log(&format!("Live Subtitle: {e}")) });
    }
    fn polish(&self, id: u64, key: &str, model: &str, target: &str, audio: &[f32], draft: String) {
        let t = Instant::now();
        let (text, tr) = match gemini::refine(key, model, audio, target) {
            Ok((text, tr)) if !text.is_empty() => (text, tr),
            other => {
                let why = other.err().unwrap_or_else(|| "jawaban kosong".into());
                self.sub_note(format!("gemini gagal: {why}"));
                self.sub_status("listening", &format!("Mendengarkan. Gemini: {why}, memakai teks lokal"));
                (draft, String::new())
            }
        };
        self.sub_note(format!("gemini {} ms: {text}", t.elapsed().as_millis()));
        self.sub_text(json!({"id": id, "text": text, "final": true}));
        if !tr.is_empty() { self.sub_text(json!({"id": id, "tr": tr, "final": true})) }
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
        {
            let mut seg = Segmenter::default();
            let mut parts: Vec<String> = seg.push(&audio).iter().flatten().map(|u| format!("{:.1}", sec(u.len()))).collect();
            if !seg.utt.is_empty() { parts.push(format!("sisa {:.1}", sec(seg.utt.len()))) }
            out += &format!("  {} dtk\n", parts.join(", "));
        }
        let dir = self.stream_model()?;
        for threads in [1, 2, 4] {
            let t = Instant::now();
            let r = recognizer(&dir, threads)?;
            let load = t.elapsed().as_millis();
            let stream = r.create_stream();
            let (mut first, mut slowest, mut text, mut done) = (None, 0, String::new(), Vec::new());
            let t = Instant::now();
            for (i, chunk) in audio.chunks(RATE / 10).enumerate() {
                let c = Instant::now();
                text = feed(&r, &stream, chunk);
                slowest = slowest.max(c.elapsed().as_millis());
                if !text.is_empty() { first.get_or_insert((i + 1) as f32 / 10.0); }
                if r.is_endpoint(&stream) { if !text.is_empty() { done.push(std::mem::take(&mut text)) } r.reset(&stream) }
            }
            let total = t.elapsed().as_millis();
            done.push(text);
            out += &format!("\nInstan {threads} thread: muat {load} ms, total proses {total} ms, potongan terlama {slowest} ms, kata pertama di detik {:.1}\n  {}\n", first.unwrap_or(0.0), done.join(" / "));
        }
        out += &format!("\nSesi live terakhir:\n{}\n", self.sub_log.lock().unwrap().iter().cloned().collect::<Vec<_>>().join("\n"));
        let _ = fs::write(self.data.join("tes-subtitle.txt"), &out);
        Ok(out)
    }
    /// Unduh dan ekstrak sekali; hanya file yang diperlukan
    fn fetch(&self, root: &str, name: &str, sha: &str, parts: &[String], label: &str) -> Result<PathBuf, String> {
        let root = self.data.join(root);
        let dir = root.join(name);
        let _one = DOWNLOAD.lock().map_err(|e| e.to_string())?;
        if parts.iter().all(|p| dir.join(p).exists()) { return Ok(dir) }
        let fail = |e: std::io::Error| e.to_string();
        fs::create_dir_all(&dir).map_err(fail)?;
        let archive = root.join("model.tar.bz2");
        tts::download(&format!("{URL}{name}.tar.bz2"), &archive, &|m| self.sub_status("loading", m), label)?;
        let mut hash = Sha1::new();
        std::io::copy(&mut fs::File::open(&archive).map_err(fail)?, &mut hash).map_err(fail)?;
        if hash.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>() != sha { let _ = fs::remove_file(archive); return Err("File model rusak, coba lagi".into()) }
        self.sub_status("loading", "Mengekstrak model...");
        unpack(&archive, &dir, parts).map_err(fail)?;
        let _ = fs::remove_file(archive);
        Ok(dir)
    }
    fn stream_model(&self) -> Result<PathBuf, String> {
        // SF_STREAM_DIR: folder model sendiri (juga untuk tes)
        if let Some(p) = std::env::var_os("SF_STREAM_DIR") { return Ok(p.into()) }
        self.fetch("stream", STREAM, STREAM_SHA1, &PARTS.map(String::from), "model streaming (sekali saja)")
    }
    fn whisper_model(&self, name: &str) -> Result<(PathBuf, String), String> {
        let (name, sha) = *WHISPER.iter().find(|m| m.0 == name).unwrap_or(&WHISPER[1]);
        if let Some(p) = std::env::var_os("SF_WHISPER_DIR") { return Ok((p.into(), name.into())) }
        let parts = ["encoder.int8.onnx", "decoder.int8.onnx", "tokens.txt"].map(|p| format!("{name}-{p}"));
        Ok((self.fetch("whisper", &format!("sherpa-onnx-whisper-{name}"), sha, &parts, "model Whisper (sekali saja)")?, name.into()))
    }
    /// Terjemahan di thread sendiri agar pengenalan suara tidak pernah menunggu
    fn translator(self: &Arc<Self>, model: (PathBuf, String), language: String, english: bool, correct: bool) -> Result<mpsc::Sender<(u64, Vec<f32>, Option<String>)>, String> {
        // tiap model Whisper memakan ratusan MB: muat hanya yang benar-benar dipakai
        let fix = if correct { Some(whisper(&model, &language, "transcribe")?) } else { None };
        let r = if english { Some(whisper(&model, &language, "translate")?) } else { None };
        let (tx, rx) = mpsc::channel::<(u64, Vec<f32>, Option<String>)>(); // (id, suara, teks instan bila kalimat selesai)
        let app = self.clone();
        thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                let mut jobs = vec![first];
                jobs.extend(rx.try_iter());
                let n = jobs.len();
                for (i, (id, audio, draft)) in jobs.into_iter().enumerate() {
                    // cuplikan yang sudah basi dilewati; kalimat selesai selalu diterjemahkan
                    let done = draft.is_some();
                    if !done && i + 1 < n { continue }
                    if let (Some(draft), Some(fix)) = (draft, &fix) {
                        // Whisper mengoreksi teks instan, terutama untuk bicara cepat
                        let text = run(fix, &audio).0;
                        if similar(&draft, &text) { app.sub_text(json!({"id": id, "text": text, "final": true})) }
                    }
                    let Some(r) = &r else { continue };
                    let tr = run(r, &audio).0;
                    if !tr.is_empty() { app.sub_text(json!({"id": id, "tr": tr, "final": done})) }
                }
            }
        });
        Ok(tx)
    }
    /// Satu thread per sesi: model dimuat sekali dan dilepas saat sesi selesai
    fn listen(self: &Arc<Self>, rx: mpsc::Receiver<Vec<f32>>) -> Result<(), String> {
        let c = self.sub_config();
        let instant = c["speed"] != "whisper";
        let lang = c["lang"].as_str().unwrap_or("id");
        let lang = if lang == "auto" { "" } else { lang };
        let name = c["model"].as_str().unwrap_or("base");
        self.sub_status("loading", "Menyiapkan model...");
        // Gemini (opsional) hanya untuk mode Instan; kalau aktif, terjemahan juga dikerjakan Gemini
        let ai = gemini::key(&self.data).filter(|_| instant && c["gemini"] == true);
        let ai_model = c["geminiModel"].as_str().unwrap_or(gemini::MODEL).to_string();
        let target = c["translate"].as_str().unwrap_or("off").to_string();
        // Whisper dimuat hanya untuk terjemahan Inggris, atau koreksi bila "correct" dinyalakan di config.json.
        // Ukuran modelnya mengikuti pilihan pengguna (bawaan Base), bukan selalu Small
        let english = target == "en";
        let correct = instant && c["correct"] == true;
        let translator = if ai.is_none() && (english || correct) { Some(self.translator(self.whisper_model(name)?, lang.to_string(), english, correct)?) } else { None };
        let stream = if instant { Some(recognizer(&self.stream_model()?, 2)?) } else { None };
        let sentence_model = if instant { None } else { Some(whisper(&self.whisper_model(name)?, lang, "transcribe")?) };
        let s = stream.as_ref().map(|r| r.create_stream());
        while rx.try_recv().is_ok() {} // suara selama memuat sudah basi
        self.sub_status("listening", "Mendengarkan");
        // id unik antar sesi, agar overlay tidak menganggapnya kalimat lama
        let mut id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        let (mut seg, mut last, mut utt, mut slowest) = (Segmenter::default(), String::new(), Vec::new(), 0);
        let mut pre: VecDeque<f32> = VecDeque::new();
        let mut gate = Gate::default();
        let mut translated = 0; // panjang suara pada cuplikan terjemahan terakhir
        let translate = |id: u64, audio: &[f32], done: Option<&str>| if let Some(t) = &translator {
            let _ = t.send((id, audio.to_vec(), done.map(String::from)));
        };
        loop {
            let mut data = match rx.recv_timeout(Duration::from_secs(60)) {
                Ok(x) => x,
                Err(e) => { if e == mpsc::RecvTimeoutError::Timeout { self.sub_stop() } return Ok(()) }
            };
            while let Ok(x) = rx.try_recv() { data.extend(x) }
            if let (Some(r), Some(s)) = (&stream, &s) {
                // mode Instan: kata dikirim selagi diucapkan
                data = gate.push(&data);
                let t = Instant::now();
                let raw = feed(r, s, &data);
                let text = clean(&raw, lang);
                let ms = t.elapsed().as_millis() as u64;
                slowest = slowest.max(ms);
                pre.extend(&data);
                while pre.len() > PRE { pre.pop_front(); }
                if translator.is_some() || ai.is_some() { utt.extend(data) }
                if utt.len() > LIVE_MAX { utt.drain(..utt.len() - LIVE_MAX); }
                let end = r.is_endpoint(s);
                if !text.is_empty() && (end || text != last) {
                    // dengan Gemini, "final" dikirim setelah kalimat dirapikan
                    self.sub_text(json!({"id": id, "text": text, "final": end && ai.is_none(), "ms": ms}));
                    last.clone_from(&text);
                }
                // terjemahan sementara selagi masih bicara, paling sering tiap 3 detik suara baru
                if !end && !text.is_empty() && utt.len() >= translated + RATE * 3 {
                    translate(id, &utt, None);
                    translated = utt.len();
                }
                if end {
                    if !text.is_empty() {
                        self.sub_note(format!("instan: proses terlama {slowest} ms per potongan: {text}"));
                        translate(id, &utt, Some(&text));
                        if let Some(key) = &ai {
                            let (app, key, model, target, audio, draft) = (self.clone(), key.clone(), ai_model.clone(), target.clone(), utt.clone(), text.clone());
                            // di thread lain: kata berikutnya tidak ikut menunggu internet
                            thread::spawn(move || app.polish(id, &key, &model, &target, &audio, draft));
                        }
                    }
                    r.reset(s);
                    utt.clear(); translated = 0; slowest = 0;
                    if raw.is_empty() {
                        // reset saat hening bisa memotong awal kata: ulangi suara terakhir
                        let again: Vec<f32> = pre.iter().copied().collect();
                        feed(r, s, &again);
                        if translator.is_some() || ai.is_some() { utt = again }
                    } else {
                        pre.clear();
                        id += 1; last.clear();
                    }
                }
            } else if let Some(r) = &sentence_model {
                for u in seg.push(&data).into_iter().flatten() {
                    let t = Instant::now();
                    let (text, detected) = run(r, &u);
                    let ms = t.elapsed().as_millis() as u64;
                    self.sub_note(format!("whisper: kalimat {:.1} dtk, diproses {ms} ms: {text}", u.len() as f32 / RATE as f32));
                    self.sub_text(json!({"id": id, "text": text, "lang": detected, "final": true, "ms": ms}));
                    if !text.is_empty() { translate(id, &u, Some(&text)) }
                    id += 1;
                }
            }
        }
    }
}

fn unpack(archive: &Path, dir: &Path, parts: &[String]) -> std::io::Result<()> {
    let mut tar = tar::Archive::new(bzip2::read::BzDecoder::new(fs::File::open(archive)?));
    for e in tar.entries()? {
        let mut e = e?;
        let name = e.path()?.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if parts.contains(&name) {
            // file setengah jadi tidak boleh dianggap lengkap
            let tmp = dir.join(format!("{name}.baru"));
            e.unpack(&tmp)?;
            fs::rename(tmp, dir.join(name))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn subtitle_bersih() {
        for junk in ["那么", "您", "♪", "N", "B", "Au", "Ih"] { assert_eq!(super::clean(junk, "id"), "") }
        assert_eq!(super::clean("那么 Apa kabar", "id"), "Apa kabar");
        assert_eq!(super::clean("Ya", "id"), "Ya");
    }
    #[test]
    fn gerbang_suara() {
        let mut g = super::Gate::default();
        assert!(g.push(&vec![0.005; 16000]).iter().all(|&x| x == 0.0)); // bising kecil dibuang
        assert!(g.push(&vec![0.5; 320]).iter().all(|&x| x == 0.0)); // klik pendek dibuang
        g.push(&vec![0.0; 1600]);
        assert!(g.push(&vec![0.2; 3200]).iter().filter(|&&x| x > 0.1).count() >= 3200); // awal kata tidak hilang
    }
    use super::*;
    #[test]
    fn potong_kalimat() {
        let mut s = Segmenter::default();
        let tone = |sec: usize| (0..sec).map(|i| if i % 2 == 0 { 0.2 } else { -0.2 }).collect::<Vec<f32>>();
        assert!(s.push(&vec![0.0; RATE]).is_empty() && s.utt.is_empty()); // hening diabaikan
        assert!(s.push(&tone(RATE)).is_empty());
        let done = s.push(&vec![0.0; RATE]);
        assert!(matches!(&done[..], [Some(u)] if u.len() > RATE));
        s.push(&tone(FRAME));
        assert!(matches!(&s.push(&vec![0.0; RATE])[..], [None])); // bunyi klik
        assert_eq!(s.push(&tone(MAX * 2 + RATE)).len(), 2); // bicara terus dipotong
        // kipas/AC berisik: jeda bicara tetap harus terdeteksi
        let fan = |sec: usize| tone(sec).iter().map(|x| x * 0.1).collect::<Vec<f32>>();
        let mut s = Segmenter::default();
        s.push(&fan(RATE * 4));
        s.utt.clear(); s.voiced = 0; s.silence = 0;
        assert!(s.push(&tone(RATE * 2)).is_empty());
        assert!(matches!(&s.push(&fan(RATE))[..], [Some(u)] if u.len() < RATE * 4));
        assert_eq!(sentence("HALO SEMUA "), "Halo semua");
        assert_eq!(tidy(" [Musik] halo (tertawa) semua ♪"), "halo semua");
    }
}
