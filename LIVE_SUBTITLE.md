# Live Subtitle

## Cara pakai
1. Jalankan StreamFinity.exe, buka menu **Live Subtitle**.
2. Pilih mikrofon, klik **Mulai mendengarkan**, izinkan akses mikrofon.
   Pertama kali, model diunduh otomatis (sekitar 260 MB, sekali saja) ke `%APPDATA%\StreamFinity\stream`.
3. **OBS**: Sources > Browser > URL `http://localhost:3777/subtitle-overlay`, ukuran sama dengan kanvas (mis. 1920x1080).
4. **TikTok Live Studio**: tambah sumber **Link**, tempel URL yang sama, atur ukuran 1080x1920.

StreamFinity harus tetap terbuka, dan OBS/TikTok Live Studio harus di PC yang sama.

## Mesin
- **Instan** (bawaan): model streaming, kata muncul selagi diucapkan. Bahasa: Arab, Inggris, Indonesia, Jepang, Rusia, Thailand, Vietnam, Mandarin (dikenali otomatis).
- **Whisper**: per kalimat, untuk bahasa lain. Lebih lambat.
- Terjemahan ke Inggris memakai Whisper dan muncul selagi bicara (diperbarui tiap sekitar 1 detik), lalu dipastikan setelah kalimat selesai (unduhan tambahan 116-639 MB).

"Cara muncul": per kata atau per kalimat. Sorot kata hanya berlaku pada per kata.

## Gemini (opsional)
Buat kunci di https://aistudio.google.com/apikey, tempel di panel Live Subtitle, klik **Simpan kunci**. Hanya untuk mesin Instan.
Kata tetap muncul dari model lokal; setelah kalimat selesai, Gemini memberi tanda baca, merapikan, dan menerjemahkan. Kalau gagal atau kuota habis, teks lokal dipakai.
Pada "Per kata", rapian yang terlambat dibuang kalau kalimat berikutnya sudah tampil. Pakai "Per kalimat" agar semuanya rapi (lebih lambat).
Kunci disimpan di `%APPDATA%\StreamFinity\gemini.key`. Di paket gratis, Google boleh memakai data untuk mengembangkan produknya.

## Overlay di OBS
Sources > Browser > centang **Local file** > pilih file di `%APPDATA%\StreamFinity\obs\` (tombol **Overlay OBS** membuka folder ini). Urutan membuka OBS dan StreamFinity bebas.
Overlay interaksi, statistik, dan logo butuh folder `public` lama (overlay.html, stats.html, roll.js, gambar) di samping StreamFinity.exe.
TikTok Live Studio memakai link biasa, jadi buka StreamFinity dulu.

## Tes Subtitle
Tombol **Tes Subtitle** di kanan atas merekam 10 detik, lalu membuat laporan (CPU, suara, pemotongan kalimat, waktu proses, hasil teks, catatan sesi live). Salin dan kirim laporannya. Juga tersimpan di `%APPDATA%\StreamFinity\tes-subtitle.txt`.
Tes Performa lama sudah dihapus. File `overlay-server/src/perf.rs` tidak dipakai lagi dan boleh dihapus.

## File
Ditambahkan: `overlay-server/src/subtitle.rs`, `jalankan/public/subtitle.html`, `subtitle.js`, `subtitle-editor.js`, `subtitle-mic.js`, `LIVE_SUBTITLE.md`.
Diubah: `overlay-server/Cargo.toml`, `overlay-server/src/main.rs`, `overlay-server/src/tts.rs`, `jalankan/public/index.html`, `.github/workflows/build.yml`.

## Teknologi
- `sherpa-onnx` 2.0.4 (Apache-2.0), tertanam di exe; `tar` dan `bzip2` untuk ekstrak model.
- Model streaming zipformer 8 bahasa (PengChengStarling); Whisper tiny/base/small ONNX. SHA-1 arsip diperiksa. Periksa lisensi model sebelum dipakai komersial.
- Audio 16 kHz per 100 ms lewat POST lokal, teks lewat SSE.
- Tanpa Gemini, semuanya lokal. Audio tidak disimpan. Riwayat 20 kalimat terakhir hanya di memori, untuk laporan tes.

## Kebutuhan
- CPU 64-bit; GPU tidak dipakai. RAM perkiraan 0,5-1 GB (belum diukur di Windows).

## Keterbatasan
- Mode Instan tidak memberi tanda baca, dan bisa salah mengira bahasa (suara robot Indonesia pernah terbaca sebagai Thai).
- Terjemahan hanya ke Inggris dan kualitas model Base sedang saja.
- Tidak ada terjemahan Jepang ke Indonesia atau bahasa tujuan lain.

## Pengujian
Di Linux 1 core dengan model asli dan suara sintetis bahasa Indonesia:
- Kata muncul sekitar tiap 0,3 detik; proses terlama per potongan 61-156 ms; kalimat uji tepat.
- Mode Whisper dan terjemahan ke Inggris berjalan.
- `cargo test`: 6 lulus.

Belum diuji: build Windows, mikrofon dan suara asli, OBS, TikTok Live Studio.
