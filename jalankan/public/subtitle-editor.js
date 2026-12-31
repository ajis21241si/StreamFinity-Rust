// Menu Live Subtitle di halaman utama: mikrofon, pengaturan, template, preview
import { DEFAULT, TEMPLATES, ANIMS, FONTS, FONT_URL, createStage, listen } from "/subtitle.js";

const root = document.getElementById("sub");
const $ = (id) => root.querySelector("#sb-" + id);
const opts = (list) => list.map(([v, l]) => `<option value="${v}">${l}</option>`).join("");
const anims = Object.entries(ANIMS).map(([k, v]) => [k, v[0]]);
const LANGS = [["auto", "Deteksi otomatis"], ["id", "Indonesia"], ["en", "Inggris"], ["ms", "Melayu"], ["ja", "Jepang"], ["ko", "Korea"], ["zh", "Mandarin"], ["yue", "Kanton"], ["th", "Thailand"], ["vi", "Vietnam"], ["tl", "Filipina"], ["hi", "Hindi"], ["ar", "Arab"], ["es", "Spanyol"], ["pt", "Portugis"], ["fr", "Prancis"], ["de", "Jerman"], ["ru", "Rusia"], ["tr", "Turki"], ["it", "Italia"]];
const SESSION = { speed: ["instant", [["instant", "⚡ Instan (8 bahasa)"], ["whisper", "Whisper (bahasa lain, per kalimat)"]]], model: ["base", [["tiny", "Whisper Tiny (unduh 116 MB)"], ["base", "Whisper Base (unduh 208 MB)"], ["small", "Whisper Small (unduh 639 MB)"]]], lang: ["id", LANGS], translate: ["off", [["off", "Tanpa terjemahan"], ["en", "Terjemahkan ke Inggris"], ["id", "Ke Indonesia (Gemini)"], ["ja", "Ke Jepang (Gemini)"], ["ko", "Ke Korea (Gemini)"], ["zh", "Ke Mandarin (Gemini)"], ["ar", "Ke Arab (Gemini)"]]], display: ["both", [["both", "Asli + terjemahan"], ["orig", "Bahasa asli saja"], ["tr", "Terjemahan saja"]]] };

// [kunci, label, min, max, langkah] = slider; [kunci, label, "color"|"check"|daftar]
const GROUPS = {
  "Teks": [["per", "Cara muncul", [["word", "Per kata"], ["sentence", "Per kalimat"]]], ["font", "Font", FONTS.map((f) => [f, f])], ["size", "Ukuran", 16, 140], ["weight", "Ketebalan", 300, 900, 100], ["color", "Warna", "color"], ["color2", "Gradasi ke", "color"], ["opacity", "Kejelasan %", 10, 100], ["spacing", "Jarak huruf", -2, 20], ["line", "Jarak baris", 0.9, 2, 0.05], ["align", "Perataan", [["left", "Kiri"], ["center", "Tengah"], ["right", "Kanan"]]], ["upper", "Huruf kapital", "check"], ["lines", "Maks. baris", 1, 5], ["width", "Lebar maks. %", 20, 100], ["trColor", "Warna terjemahan", "color"], ["trSize", "Ukuran terjemahan %", 40, 100]],
  "Outline": [["outline", "Aktif", "check"], ["outlineColor", "Warna", "color"], ["outlineWidth", "Tebal", 0, 14], ["outlineOpacity", "Kejelasan %", 0, 100]],
  "Bayangan": [["shadow", "Aktif", "check"], ["shadowColor", "Warna", "color"], ["shadowX", "Geser X", -20, 20], ["shadowY", "Geser Y", -20, 20], ["shadowBlur", "Blur", 0, 30], ["shadowOpacity", "Kejelasan %", 0, 100]],
  "Latar": [["bg", "Aktif", "check"], ["bgColor", "Warna", "color"], ["bgOpacity", "Kejelasan %", 0, 100], ["padding", "Padding", 0, 60], ["radius", "Sudut", 0, 60], ["bgFixed", "Lebar tetap", "check"], ["bgBlur", "Blur latar", 0, 30]],
  "Cahaya": [["glow", "Aktif", "check"], ["glowColor", "Warna", "color"], ["glowIntensity", "Intensitas", 1, 4], ["glowSpread", "Jarak", 2, 40], ["glowOpacity", "Kejelasan %", 0, 100]],
  "Posisi": [["x", "X %", 0, 100], ["y", "Y %", 0, 100]],
  "Animasi": [["anim", "Masuk", anims], ["exit", "Keluar", anims], ["duration", "Durasi masuk (ms)", 50, 1500, 10], ["fade", "Durasi keluar (ms)", 0, 2000, 50], ["delay", "Delay (ms)", 0, 1000, 10], ["easing", "Easing", [["ease-out", "Ease out"], ["ease-in-out", "Ease in-out"], ["linear", "Linear"], ["cubic-bezier(.34,1.56,.64,1)", "Membal"]]], ["intensity", "Intensitas", 0.2, 2, 0.1], ["hold", "Tampil (detik)", 1, 20], ["reveal", "Kata bertahap", "check"], ["spoken", "Sorot kata diucapkan", "check"], ["highlightColor", "Warna sorot", "color"]],
};
const control = ([k, label, a, b, step]) => {
  const attr = `data-k="${k}" aria-label="${label}"`;
  const input = Array.isArray(a) ? `<select ${attr}>${opts(a)}</select>`
    : a === "color" ? `<input type="color" ${attr}>${k === "color2" ? '<button data-act="nograd">Tanpa</button>' : ""}`
    : a === "check" ? `<input type="checkbox" ${attr}>` : `<input type="range" min="${a}" max="${b}" step="${step || 1}" ${attr}><output></output>`;
  return `<label><span>${label}</span>${input}</label>`;
};

root.innerHTML = `<style>
#sub .bar select{max-width:230px}#sub .card .bar select{flex:none}#sub .cols{display:grid;grid-template-columns:230px minmax(0,1fr) 300px;gap:12px;align-items:start}
@media(max-width:1000px){#sub .cols{grid-template-columns:minmax(0,1fr)}}
#sub .card{padding:12px}#sub .tpl{display:grid;grid-template-columns:1fr 1fr;gap:6px}#sub .tpl button{height:52px;padding:2px;font-size:12px;line-height:1.2}
#sub details{border-top:1px solid var(--line);padding:6px 0}#sub summary{cursor:pointer;font-weight:800}#sub .card label span{width:105px;flex:none}#sub output{width:38px;text-align:right;font-size:12px}
#sub input[type=color]{width:52px;height:32px;padding:2px}#sb-view{position:relative;overflow:auto;border:1px solid var(--line);border-radius:14px}
#sb-fit{position:relative;overflow:hidden}#sb-stage{position:absolute;left:0;top:0;transform-origin:0 0;cursor:move;touch-action:none}
.sb-checker{background:repeating-conic-gradient(#555 0 25%,#777 0 50%) 0 0/48px 48px}.sb-live{background:linear-gradient(160deg,#283b6b,#6b2d5c 55%,#1b1b22)}
#sb-safe{position:absolute;inset:5%;border:3px dashed #ffd60a;pointer-events:none}#sb-meter{width:120px}
#sub .pos{display:grid;grid-template-columns:repeat(3,36px);gap:4px;margin:6px 0}#sub .pos button{padding:4px}
#sub textarea{width:100%;height:70px}
</style>
<div class="row"><select id="sb-mic" aria-label="Mikrofon"></select><button id="sb-go" class="add">🎙️ Mulai mendengarkan</button><button id="sb-mute" disabled>Mute</button><button id="sb-test">Tes mikrofon</button><meter id="sb-meter" min="0" max="1" value="0" aria-label="Volume"></meter>
<small id="sb-status" class="grow" role="status">Mikrofon mati</small><small id="sb-info"></small></div>
<div class="bar">${Object.entries(SESSION).map(([k, [, list]]) => `<select data-c="${k}" aria-label="${k}">${opts(list)}</select>`).join("")}
<label><input type="checkbox" id="sb-ns" checked> Noise suppression</label><label><input type="checkbox" id="sb-ec" checked> Echo cancel</label><label><input type="checkbox" id="sb-agc" checked> Auto gain</label></div>
<div class="card" id="sb-testbox" hidden style="margin-bottom:12px"><h3>Tes Subtitle</h3>
<p>Klik Rekam, lalu baca dengan suara dan jarak mikrofon seperti saat live:<br><b>“Halo semuanya, selamat datang di livestream. Hari ini kita akan bermain game bersama sampai jam sembilan malam.”</b></p>
<div class="bar"><button id="sb-rec" class="add">● Rekam 10 detik</button><button id="sb-repcopy">Salin laporan</button><small id="sb-repstat" role="status"></small></div>
<textarea id="sb-report" readonly aria-label="Laporan tes" style="height:260px"></textarea></div>
<div class="card" style="margin-bottom:12px"><div class="bar"><label><input type="checkbox" id="sb-gemini"> <b>Rapikan dengan Gemini (opsional)</b></label>
<input type="password" id="sb-key" class="grow" placeholder="Tempel API key Gemini" aria-label="API key Gemini" autocomplete="off"><button id="sb-keysave" class="add">Simpan kunci</button><button id="sb-keydel" class="del">Hapus kunci</button></div>
<small id="sb-keystat" role="status"></small><br><small>Buat kunci gratis di <b>aistudio.google.com/apikey</b>. Saat aktif, suara tiap kalimat dikirim ke Google; di paket gratis Google boleh memakainya untuk mengembangkan produk.</small>
<div class="bar"><label>Model <input id="sb-gmodel" value="gemini-3.5-flash-lite"></label></div></div>
<div class="row"><input id="sb-link" class="grow" readonly aria-label="Link overlay subtitle"><button id="sb-copy" class="add">Salin link</button><button id="sb-open">Buka overlay</button><small id="sb-clients">0 Browser Source terhubung</small></div>
<div class="cols">
<div class="card"><h3>Template</h3><div class="tpl" id="sb-tpl"></div>
<input id="sb-name" placeholder="Nama template" aria-label="Nama template" style="width:100%;margin:8px 0">
<div class="bar"><button data-act="savetpl">Simpan baru</button><button data-act="rename">Ganti nama</button><button data-act="dup">Duplikat</button><button data-act="del" class="del">Hapus</button><button data-act="reset">Reset</button></div>
<details><summary>Ekspor / impor JSON</summary><textarea id="sb-json" aria-label="JSON konfigurasi"></textarea><div class="bar"><button data-act="export">Ekspor</button><button data-act="import">Impor</button></div></details></div>
<div class="card"><div class="bar"><select id="sb-res" aria-label="Resolusi">${opts([["1920x1080", "1920 × 1080"], ["1080x1920", "1080 × 1920"], ["1080x1080", "1080 × 1080"]])}</select><select id="sb-bg" aria-label="Latar preview">${opts([["sb-checker", "Transparan"], ["sb-live", "Simulasi live"]])}</select><label><input type="checkbox" id="sb-safeon"> Batas aman</label><label>Zoom <input type="range" id="sb-zoom" min="0.5" max="2.5" step="0.1" value="1"></label></div>
<div id="sb-view"><div id="sb-fit"><div id="sb-stage" class="sb-checker"><div id="sb-safe" hidden></div></div></div></div>
<div class="bar" style="margin-top:10px"><input id="sb-sample" class="grow" value="Halo semuanya, selamat datang di livestream!" aria-label="Teks contoh"><button data-act="play">▶ Coba animasi</button><button data-act="send">Kirim ke overlay</button></div>
<small>Geser subtitle langsung di preview. Saat mikrofon aktif, preview menampilkan suara asli.</small></div>
<div class="card">${Object.entries(GROUPS).map(([name, list], i) => `<details ${i ? "" : "open"}><summary>${name}</summary>${name === "Posisi" ? `<div class="pos">${[8, 50, 92].flatMap((y) => [5, 50, 95].map((x) => `<button data-pos="${x},${y}" aria-label="Posisi ${x}% ${y}%">▪</button>`)).join("")}</div>` : ""}${list.map(control).join("")}</details>`).join("")}</div>
</div>`;

const fonts = document.createElement("link");
fonts.rel = "stylesheet"; fonts.href = FONT_URL; document.head.append(fonts);

let cfg = { style: { ...DEFAULT }, custom: {}, selected: "", ...Object.fromEntries(Object.entries(SESSION).map(([k, v]) => [k, v[0]])) };
const stageEl = $("stage"), stage = createStage(stageEl);
let saveTimer = 0, live = false;
const post = (url, body) => fetch(url, { method: "POST", body: body instanceof ArrayBuffer ? body : JSON.stringify(body || {}) });
const save = () => post("/api/subtitle/config", cfg).then((r) => { if (!r.ok) throw 0; }).catch(() => status("Pengaturan gagal disimpan"));
const status = (text) => { $("status").textContent = text; };

function sample() { stage.clear(); stage.show({ id: "contoh" + Date.now(), text: $("sample").value, tr: "Hello everyone, welcome to the livestream!", final: false }); }
function changed(now) {
  stage.style(cfg.style, cfg.display);
  clearTimeout(saveTimer);
  now ? save() : (saveTimer = setTimeout(save, 250));
}
function sync() {
  root.querySelectorAll("[data-c]").forEach((e) => { e.value = cfg[e.dataset.c]; });
  root.querySelectorAll("[data-k]").forEach((e) => {
    const v = cfg.style[e.dataset.k];
    if (e.type === "checkbox") e.checked = v; else e.value = v || (e.type === "color" ? "#000000" : v);
    if (e.type === "range") e.nextElementSibling.value = v;
  });
}
function templates() {
  $("tpl").textContent = "";
  for (const [name, style] of [...Object.entries(TEMPLATES), ...Object.entries(cfg.custom)]) {
    const s = { ...DEFAULT, ...style }, b = document.createElement("button");
    b.textContent = name;
    b.className = name === cfg.selected ? "on" : "";
    Object.assign(b.style, { fontFamily: s.font, fontWeight: s.weight, color: s.color, textShadow: s.glow ? `0 0 8px ${s.glowColor}` : "0 1px 3px #000" });
    b.onclick = () => { cfg.selected = name; cfg.style = { ...s }; $("name").value = name; sync(); templates(); changed(); sample(); };
    $("tpl").append(b);
  }
}
function fit() {
  const [w, h] = $("res").value.split("x").map(Number), zoom = +$("zoom").value;
  const room = $("view").clientWidth || 500, k = Math.min(room / w, 520 / h) * zoom;
  Object.assign(stageEl.style, { width: w + "px", height: h + "px", transform: `scale(${k})` });
  Object.assign($("fit").style, { width: w * k + "px", height: h * k + "px", margin: "0 auto" });
}

const uniqueName = (base) => { let n = base, i = 2; while (TEMPLATES[n] || Object.hasOwn(cfg.custom, n)) n = `${base} ${i++}`; return n; };
const ACTIONS = {
  nograd() { cfg.style.color2 = ""; },
  reset() { cfg.style = { ...DEFAULT }; cfg.selected = ""; },
  savetpl() { const n = uniqueName($("name").value.trim().slice(0, 40) || "Template saya"); cfg.custom[n] = { ...cfg.style }; cfg.selected = n; },
  dup() { const n = uniqueName((cfg.selected || "Template") + " salinan"); cfg.custom[n] = { ...cfg.style }; cfg.selected = n; },
  rename() {
    if (!Object.hasOwn(cfg.custom, cfg.selected)) return status("Pilih template buatan sendiri dulu");
    const v = cfg.custom[cfg.selected]; delete cfg.custom[cfg.selected];
    const n = uniqueName($("name").value.trim().slice(0, 40) || "Template saya"); cfg.custom[n] = v; cfg.selected = n;
  },
  del() { if (!Object.hasOwn(cfg.custom, cfg.selected)) return status("Template bawaan tidak bisa dihapus"); delete cfg.custom[cfg.selected]; cfg.selected = ""; },
  export() { $("json").value = JSON.stringify({ style: cfg.style, custom: cfg.custom }, null, 1); $("json").select(); },
  import() {
    try {
      const v = JSON.parse($("json").value);
      if (typeof v?.style !== "object") throw 0;
      // hanya kunci yang dikenal dengan tipe yang sama (isi impor masuk ke innerHTML/CSS)
      const clean = (s) => Object.fromEntries(Object.entries(DEFAULT).map(([k, d]) => [k, typeof s?.[k] === typeof d ? s[k] : d]));
      cfg.style = clean(v.style);
      for (const [n, s] of Object.entries(v.custom || {})) cfg.custom[uniqueName(n.slice(0, 40))] = clean(s);
    } catch { status("JSON tidak valid"); }
  },
};

root.addEventListener("input", (e) => {
  const { k, c } = e.target.dataset;
  if (k) {
    const t = typeof DEFAULT[k];
    cfg.style[k] = e.target.type === "checkbox" ? e.target.checked : t === "number" ? +e.target.value : e.target.value;
    if (e.target.type === "range") e.target.nextElementSibling.value = e.target.value;
    changed();
    if (["anim", "duration", "delay", "easing", "intensity", "reveal"].includes(k)) sample();
  } else if (c) {
    cfg[c] = e.target.value;
    changed(true);
    if (live && ["speed", "model", "lang", "translate"].includes(c)) clearTimeout(saveTimer), save().then(() => post("/api/subtitle/start"));
  }
});
root.addEventListener("click", (e) => {
  const { act, pos } = e.target.dataset;
  if (pos) { [cfg.style.x, cfg.style.y] = pos.split(",").map(Number); sync(); changed(); }
  if (act === "play") sample();
  else if (act === "send") post("/api/subtitle/test", { id: "tes" + Date.now(), text: $("sample").value, final: true });
  else if (act) { e.preventDefault(); ACTIONS[act](); if (act !== "export") { sync(); templates(); changed(); } }
});
stageEl.addEventListener("pointerdown", (e) => {
  stageEl.setPointerCapture(e.pointerId);
  if (!stageEl.querySelector("span")) sample();
  const move = (ev) => {
    const r = stageEl.getBoundingClientRect(), pct = (v) => Math.round(Math.max(0, Math.min(100, v * 100)));
    cfg.style.x = pct((ev.clientX - r.left) / r.width); cfg.style.y = pct((ev.clientY - r.top) / r.height); sync(); changed();
  };
  move(e);
  stageEl.onpointermove = move;
  stageEl.onpointerup = stageEl.onpointercancel = () => { stageEl.onpointermove = null; };
});
$("res").onchange = $("zoom").oninput = fit;
$("bg").onchange = () => { stageEl.className = $("bg").value; };
$("safeon").onchange = () => { $("safe").hidden = !$("safeon").checked; };
new ResizeObserver(fit).observe($("view"));

const link = location.origin + "/subtitle-overlay";
$("link").value = link;
$("copy").onclick = () => navigator.clipboard.writeText(link).then(() => { $("copy").textContent = "Tersalin"; });
// jendela aplikasi menolak membuka tab http baru, jadi preview overlay ditampilkan di sini
$("open").onclick = () => {
  const old = $("frame");
  if (old) return old.remove();
  const f = document.createElement("iframe");
  f.id = "sb-frame"; f.src = "/subtitle-overlay"; f.title = "Overlay";
  f.style.cssText = "width:100%;aspect-ratio:16/9;border:1px solid var(--blue);border-radius:14px;margin-bottom:12px";
  root.querySelector(".cols").before(f);
};

// ---- mikrofon ----
let tape = null, media = null, queue = [], sending = false, muted = false, testing = false, retry = 0, wanted = false;
async function open() {
  close();
  const id = $("mic").value;
  const stream = await navigator.mediaDevices.getUserMedia({ audio: { deviceId: id ? { exact: id } : undefined, noiseSuppression: $("ns").checked, echoCancellation: $("ec").checked, autoGainControl: $("agc").checked } });
  const ctx = new AudioContext({ sampleRate: 16000 });
  media = { stream, ctx };
  ctx.onstatechange = () => { if (ctx.state === "suspended") ctx.resume(); };
  await ctx.resume();
  await ctx.audioWorklet.addModule("/subtitle-mic.js");
  const node = new AudioWorkletNode(ctx, "sf-mic");
  node.port.onmessage = ({ data }) => {
    $("meter").value = data.peak;
    tape?.push(data.pcm);
    if (!live || muted) return;
    queue.push(data.pcm);
    if (queue.length > 50) queue.shift();
    pump();
  };
  ctx.createMediaStreamSource(stream).connect(node);
  stream.getAudioTracks()[0].onended = lost;
  devices();
}
function close() {
  clearTimeout(retry);
  media?.stream.getTracks().forEach((t) => { t.onended = null; t.stop(); });
  media?.ctx.close();
  media = null; queue = []; $("meter").value = 0;
}
function lost() {
  close();
  status("Mikrofon terputus, menyambung ulang...");
  retry = setTimeout(() => wanted && open().then(() => status("Mendengarkan")).catch(lost), 2000);
}
async function pump() {
  if (sending) return;
  sending = true;
  while (queue.length && live) {
    try {
      const r = await post("/api/subtitle/audio", queue.shift());
      if (r.status === 409 && live) { await post("/api/subtitle/start"); queue = []; }
    } catch { status("Server tidak menjawab, mencoba lagi..."); await new Promise((r) => setTimeout(r, 1000)); }
  }
  sending = false;
}
async function devices() {
  const list = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === "audioinput");
  const now = $("mic").value;
  $("mic").textContent = "";
  list.forEach((d, i) => $("mic").add(new Option(d.label || `Mikrofon ${i + 1}`, d.deviceId)));
  if (list.some((d) => d.deviceId === now)) $("mic").value = now;
}
function buttons() {
  $("go").textContent = live ? "⏹ Berhenti mendengarkan" : "🎙️ Mulai mendengarkan";
  $("go").className = live ? "off" : "add";
  $("mute").disabled = !live;
  $("mute").textContent = muted ? "Unmute" : "Mute";
}
async function stop() {
  wanted = live = testing = muted = false;
  close(); buttons();
  await post("/api/subtitle/stop");
  status("Mikrofon mati");
}
const fail = (e) => { stop(); status("Mikrofon tidak bisa dipakai: " + (e.name === "NotAllowedError" ? "izin ditolak" : e.message)); };
$("go").onclick = async () => {
  if (live) return stop();
  try {
    wanted = true; testing = false;
    await open();
    clearTimeout(saveTimer); await save();
    await post("/api/subtitle/start");
    live = true; stage.clear(); buttons();
  } catch (e) { fail(e); }
};
$("test").onclick = () => {
  if (live) return;
  testing = !testing; wanted = testing;
  if (!testing) { close(); return status("Mikrofon mati"); }
  open().then(() => status("Tes mikrofon: bicara dan lihat indikator volume")).catch(fail);
};
$("mute").onclick = () => { muted = !muted; queue = []; buttons(); };
$("mic").onchange = () => media && open().catch(fail);
["ns", "ec", "agc"].forEach((k) => { $(k).onchange = () => media && open().catch(fail); });
navigator.mediaDevices?.addEventListener("devicechange", () => devices());

// ---- Gemini ----
const hasKey = (yes) => { $("keystat").textContent = yes ? "Kunci tersimpan di PC ini." : "Belum ada kunci: memakai mode gratis lokal."; };
async function saveKey(key) {
  $("keystat").textContent = "Memeriksa...";
  const r = await post("/api/subtitle/key", { key, model: cfg.geminiModel });
  if (!r.ok) { $("keystat").textContent = "Gagal: " + (await r.text()); return; }
  $("key").value = ""; hasKey(!!key);
  cfg.gemini = !!key; $("gemini").checked = cfg.gemini; await save();
  if (live) await post("/api/subtitle/start");
}
$("keysave").onclick = () => $("key").value.trim() && saveKey($("key").value.trim());
$("keydel").onclick = () => saveKey("");
for (const [id, k] of [["gemini", "gemini"], ["gmodel", "geminiModel"]]) $(id).onchange = async () => {
  cfg[k] = id === "gemini" ? $(id).checked : $(id).value.trim();
  await save();
  if (live) await post("/api/subtitle/start");
};

// ---- overlay OBS ----
const obsButton = document.createElement("button");
obsButton.textContent = "Overlay OBS"; obsButton.style.marginRight = "8px";
document.getElementById("subtest").before(obsButton);
const obsBox = document.createElement("div");
obsBox.className = "card"; obsBox.hidden = true; obsBox.style.marginBottom = "12px";
document.querySelector(".menu").before(obsBox);
fetch("/api/obs").then((r) => r.json()).then((o) => {
  hasKey(o.key);
  const line = (text, tag = "p") => { const el = document.createElement(tag); el.textContent = text; obsBox.append(el); };
  line("Agar overlay muncul walau OBS dibuka lebih dulu: di OBS tambah Browser, centang Local file, pilih file dari folder ini:");
  line(o.dir, "b");
  if (o.missing.length) { line(`Perhatian: file berikut tidak ada di ${o.folder}: ${o.missing.join(", ")}. Overlay interaksi, statistik, atau logo tidak akan tampil. Salin folder "public" lama ke samping StreamFinity.exe.`); obsBox.hidden = false; }
});
obsButton.onclick = () => { obsBox.hidden = !obsBox.hidden; if (!obsBox.hidden) post("/api/obs/open"); };

// ---- tes subtitle ----
document.getElementById("subtest").onclick = () => { tab.onclick(); $("testbox").hidden = false; $("testbox").scrollIntoView(); };
$("rec").onclick = async () => {
  const rec = $("rec"), note = (t) => { $("repstat").textContent = t; };
  rec.disabled = true;
  try {
    if (live || testing) await stop();
    tape = [];
    await open();
    for (let s = 10; s > 0; s--) { note(`Merekam... ${s} detik`); await new Promise((r) => setTimeout(r, 1000)); }
    const set = media.stream.getAudioTracks()[0].getSettings();
    const info = `Mikrofon: ${media.stream.getAudioTracks()[0].label} | noise ${set.noiseSuppression} echo ${set.echoCancellation} gain ${set.autoGainControl} | ${cfg.speed}, ${cfg.model}, ${cfg.lang}`;
    close();
    note("Menganalisis... bisa beberapa menit, jangan ditutup");
    const body = await new Blob(tape).arrayBuffer();
    const r = await post("/api/subtitle/selftest?" + encodeURIComponent(info), body);
    $("report").value = await r.text();
    note(r.ok ? "Selesai. Salin laporan dan kirim." : "Tes gagal");
  } catch (e) { close(); note("Tes gagal: " + e.message); }
  tape = null; rec.disabled = false;
};
$("repcopy").onclick = () => navigator.clipboard.writeText($("report").value).then(() => { $("repstat").textContent = "Tersalin"; });

// ---- tab menu (tombol Interaksi/Chat diurus ui-stats) ----
const tab = document.getElementById("m-sub");
tab.onclick = () => {
  document.getElementById("int").hidden = document.getElementById("sc").hidden = true;
  root.hidden = false; tab.className = "on";
  document.getElementById("m-int").className = document.getElementById("m-chat").className = "";
  fit(); devices().catch(() => {});
};
for (const id of ["m-int", "m-chat"]) document.getElementById(id).addEventListener("click", () => { root.hidden = true; tab.className = ""; });

fetch("/api/subtitle/config").then((r) => r.json()).then((c) => {
  cfg = { ...cfg, ...c, style: { ...DEFAULT, ...c.style }, custom: c.custom || {} };
  sync(); templates(); stage.style(cfg.style, cfg.display);
  $("gemini").checked = !!cfg.gemini;
  if (cfg.geminiModel) $("gmodel").value = cfg.geminiModel;
  const es = listen("/subtitle-events?editor=1", stage, {
    style: () => stage.style(cfg.style, cfg.display), // editor adalah sumber pengaturan
    status: (v) => { if (v.state) status(v.msg); if (v.state === "error") { wanted = live = false; close(); buttons(); } },
    clients: (n) => { $("clients").textContent = `${n} Browser Source terhubung`; },
  });
  es.addEventListener("text", (e) => {
    const m = JSON.parse(e.data);
    if (m.lang) $("info").textContent = `Bahasa: ${LANGS.find((l) => l[0] === m.lang)?.[1] || m.lang} · proses ${m.ms} ms`;
  });
}).catch(() => status("Gagal memuat pengaturan subtitle"));
