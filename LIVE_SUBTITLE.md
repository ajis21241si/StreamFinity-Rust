# Live Subtitle

## Cara pakai
1. Jalankan StreamFinity.exe, buka menu **Live Subtitle**.
2. Pilih mikrofon, klik **Mulai mendengarkan**, izinkan akses mikrofon.
   Pertama kali, model diunduh otomatis (Base 142 MB) ke `%APPDATA%\StreamFinity\whisper`.
3. **OBS**: Sources > Browser > URL `http://localhost:3777/subtitle-overlay`, ukuran sama dengan kanvas (mis. 1920x1080).
4. **TikTok Live Studio**: tambah sumber **Link**, tempel URL yang sama, atur ukuran 1080x1920.

StreamFinity harus tetap terbuka, dan OBS/TikTok Live Studio harus di PC yang sama.

## Mode
- **Ringan** (bawaan): teks muncul setelah jeda bicara, maksimal 4 thread. CPU paling hemat.
- **Cepat**: ada teks sementara sekitar tiap 1 detik (lebih jarang kalau CPU lambat), maksimal 6 thread.
- **Akurat**: kalimat lebih panjang, maksimal 8 thread.

Kalau masih berat, pilih model Tiny (lebih ringan, tetapi lebih sering salah).

## Tes Subtitle
Tombol **Tes Subtitle** di kanan atas merekam 10 detik, lalu membuat laporan (CPU, suara, pemotongan kalimat, waktu proses, hasil teks, catatan sesi live). Salin dan kirim laporannya. Juga tersimpan di `%APPDATA%\StreamFinity\tes-subtitle.txt`.
Tes Performa lama sudah dihapus. File `overlay-server/src/perf.rs` tidak dipakai lagi dan boleh dihapus.

## File
Ditambahkan: `overlay-server/src/subtitle.rs`, `jalankan/public/subtitle.html`, `subtitle.js`, `subtitle-editor.js`, `subtitle-mic.js`, `LIVE_SUBTITLE.md`.
Diubah: `overlay-server/Cargo.toml`, `overlay-server/src/main.rs`, `overlay-server/src/tts.rs`, `jalankan/public/index.html`, `.github/workflows/build.yml`.

## Teknologi
- Dependensi baru: `whisper-rs` 0.16 (whisper.cpp, lisensi MIT), tertanam di dalam exe.
- Model: Whisper ggml (MIT): tiny, base (bawaan), small, medium, large-v3-turbo q5. SHA-1 diperiksa setelah diunduh.
- Audio: PCM 16 kHz per 250 ms lewat POST lokal; teks dikirim lewat SSE (mengikuti sistem yang sudah ada).
- Tidak ada API berbayar, kuota, atau audio/riwayat teks yang disimpan. Internet hanya untuk mengunduh model dan font.

## Kebutuhan (perkiraan, belum diukur)
- CPU 64-bit dengan AVX2. Disarankan 4 core atau lebih, apalagi sambil game dan OBS.
- RAM untuk model (angka dari whisper.cpp): tiny ~270 MB, base ~390 MB, small ~850 MB, medium ~2,1 GB; large bisa sampai ~4 GB.
- GPU tidak dipakai.

## Keterbatasan
- Terjemahan hanya **ke Inggris** (bawaan Whisper) dan muncul setelah kalimat selesai.
  Terjemahan ke Indonesia/bahasa lain belum ada: perlu model tambahan (NLLB tidak boleh untuk komersial; MarianMT perlu integrasi terpisah).
- Subtitle sementara diproses ulang dari awal kalimat, jadi bukan streaming per kata. Target 300-1000 ms belum terbukti.
- "Sorot kata terbaru" menyorot kata terakhir, bukan sinkron dengan suara.
- Deteksi bahasa dan campuran Indonesia-Inggris tidak selalu tepat.
- VAD berdasarkan kekerasan suara; suara latar yang keras bisa ikut ditangkap.

## Pengujian
Dilakukan (Linux, 1 core):
- `cargo test`: 6 lulus, termasuk pemotong kalimat.
- Browser Chromium dengan mikrofon tiruan: mulai, proses whisper, berhenti, kirim teks ke overlay, simpan template, pengaturan tetap ada setelah menyimpan interaksi, hitungan Browser Source.
  Memakai **model uji kosong**, jadi ketepatan transkripsi belum diuji.

Belum dilakukan: build Windows, izin mikrofon di jendela aplikasi (WebView2), OBS, TikTok Live Studio, model asli, latensi, CPU/RAM, terjemahan.
