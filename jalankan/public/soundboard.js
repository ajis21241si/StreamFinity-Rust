import { N, FRAMES, bands, similarity } from "/soundmatch.js";
const $ = (i) => document.getElementById(i);
const el = (tag, props = {}, ...kids) => { const e = Object.assign(document.createElement(tag), props); e.append(...kids); return e; };
const uid = () => Math.random().toString(36).slice(2, 10);
const BONKYO = "Reverb Delay,Pitch,Elimination,Crack,MC,Voice Over,Cheer,Din,Gunshot,9277,Yell,Kiss,Laughter,Applause,Dindin,Giggle,Slash,PUBG".split(",");
const make = (name) => ({ id: uid(), name, icon: "🔊", color: "#0b111c", volume: 1, rate: 1, mode: "stop" });
const playing = new Map();
let cfg, page = 0, sel = null, learning = null;

const tab = el("button", { id: "m-sb", textContent: "🎛️ StreamDeck" });
$("m-sub").after(tab);
const root = el("section", { id: "sb-deck", hidden: true });
$("sub").after(root);
tab.onclick = () => {
  for (const i of ["int", "sc", "sub"]) $(i).hidden = true;
  for (const i of ["m-int", "m-chat", "m-sub"]) $(i).className = "";
  root.hidden = false; tab.className = "on";
};
for (const i of ["m-int", "m-chat", "m-sub"]) $(i).addEventListener("click", () => { root.hidden = true; tab.className = ""; });

root.innerHTML = `<style>
#sbg{display:grid;grid-template-columns:repeat(auto-fill,minmax(105px,1fr));gap:10px;margin:12px 0}
#sbg button{aspect-ratio:1;border-radius:18px;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:4px;padding:6px}
#sbg b{font-size:34px}#sbg .play{outline:3px solid var(--blue);box-shadow:0 0 18px var(--blue)}#sbg .sel{border-color:#fff}</style>
<div class="bar"><input id="sbq" class="grow" placeholder="Cari suara..."><button id="sbstop" class="del">■ Matikan semua suara</button>
<label>Volume <input id="sbvol" type="range" min="0" max="1" step="0.05"></label></div>
<div class="bar" id="sbpages"></div><div id="sbg"></div><div class="card" id="sbedit" hidden></div>
<div class="card"><h3>Soundcard (deteksi lewat suara)</h3>
<div class="bar"><select id="sbin"></select><button id="sbcon">Hubungkan</button><b id="sbstat">⚪ Belum terhubung</b></div>
<meter id="sbmeter" min="0" max="0.5" value="0" style="width:100%"></meter>
<label>Ambang suara <input id="sbgate" type="range" min="0.01" max="0.3" step="0.01"></label>
<label>Kemiripan minimal <input id="sbthr" type="range" min="0.6" max="0.98" step="0.01"></label>
<label><input type="checkbox" id="sbguard"> Abaikan soundcard saat StreamFinity memutar suara (mencegah nyala sendiri)</label>
<small>Pilih input yang menerima suara efek soundcard. Meter harus bergerak saat tombol fisik ditekan.</small></div>
<div class="card"><h3>Perangkat (keyboard / MIDI)</h3><small>Tekan tombol fisik saat halaman ini aktif. Kalau tidak ada baris baru di bawah, tombol itu tidak mengirim sinyal keyboard atau MIDI.</small>
<div class="bar"><button id="sbscan">Periksa perangkat</button><select id="sbout"><option value="">Output: default</option></select></div>
<h3>Cadangan pengaturan</h3><small>Menyimpan susunan tombol dan hotkey, tanpa file audio. Tidak perlu dipakai untuk memasukkan suara.</small>
<div class="bar"><button id="sbexp">Simpan cadangan ke Downloads</button><label>Pulihkan dari cadangan (.json) <input type="file" id="sbimp" accept=".json"></label></div>
<pre id="sblog" style="white-space:pre-wrap;max-height:200px;overflow:auto"></pre></div>`;

const note = (t) => { $("sblog").textContent = `${t}\n${$("sblog").textContent}`.slice(0, 3000); };
const all = () => cfg.pages.flatMap((p) => p.buttons);
const save = () => fetch("/api/soundboard", { method: "POST", body: JSON.stringify(cfg) }).then((r) => { if (!r.ok) note("Gagal menyimpan"); });

function stop(id) {
  const list = playing.get(id);
  for (const a of list ?? []) a.pause();
  list?.clear(); // membatalkan juga suara yang masih memuat
  playing.delete(id); draw();
}
const cache = new Map();
function load(file) {
  if (!cache.has(file)) cache.set(file, fetch(`/media/${encodeURIComponent(file)}`).then((r) => { if (!r.ok) throw new Error("file audio tidak ditemukan"); return r.blob(); })
    .then((b) => URL.createObjectURL(b)).catch((e) => { cache.delete(file); throw e; }));
  return cache.get(file);
}
async function play(b) {
  if (!b.file) return note(`"${b.name}" belum punya file audio`);
  if (playing.has(b.id)) {
    if (b.mode === "stop") return stop(b.id);
    if (b.mode === "restart") stop(b.id);
  }
  const a = new Audio();
  Object.assign(a, { volume: b.volume * cfg.volume, playbackRate: b.rate, loop: !!b.loop, base: b.volume });
  const list = playing.get(b.id) ?? new Set();
  playing.set(b.id, list.add(a));
  a.onended = () => { list.delete(a); if (!list.size && playing.get(b.id) === list) playing.delete(b.id); draw(); };
  draw();
  try {
    a.src = await load(b.file);
    a.playbackRate = b.rate;
    if (cfg.output && a.setSinkId) await a.setSinkId(cfg.output);
    if (list.has(a)) await a.play();
  } catch (e) { note(`Gagal memutar: ${e.message}`); a.onended(); }
}

const label = (b) => [b.file && "♪", b.key?.label, b.midi && `MIDI ${b.midi}`, b.audio && "🎚"].filter(Boolean).join(" · ");
function draw() {
  const q = $("sbq").value.toLowerCase();
  $("sbpages").replaceChildren(
    ...cfg.pages.map((p, i) => el("button", { textContent: p.name, className: i === page ? "on" : "", onclick: () => { page = i; sel = null; draw(); edit(); } })),
    el("button", { textContent: "+ Halaman", onclick: () => { const name = prompt("Nama halaman"); if (name) { page = cfg.pages.push({ name, buttons: [] }) - 1; save(); draw(); } } }),
  );
  $("sbg").replaceChildren(
    ...cfg.pages[page].buttons.filter((b) => b.name.toLowerCase().includes(q)).map((b) => {
      const c = el("button", { className: `${playing.has(b.id) ? "play" : ""} ${sel === b ? "sel" : ""}`, onclick: () => { document.activeElement?.blur(); sel = b; if (b.file) play(b); else draw(); edit(); } },
        el("b", { textContent: b.icon }), el("span", { textContent: b.name }), el("small", { textContent: label(b) }));
      c.style.background = b.color;
      return c;
    }),
    el("button", { textContent: "+ Tombol", onclick: () => { sel = make("Baru"); cfg.pages[page].buttons.push(sel); save(); draw(); edit(); } }),
  );
}

function info(b) {
  const p = el("p", { textContent: b.file ? `✅ Audio masuk: ${b.fileName || b.file.replace(/^\d+_/, "")}` : "❌ Belum ada file audio" });
  if (b.file) load(b.file).then((url) => { const a = new Audio(url); a.onloadedmetadata = () => { p.textContent += ` (${a.duration.toFixed(1)} detik)`; }; }).catch((e) => { p.textContent = `⚠️ ${e.message}`; });
  return p;
}

function edit() {
  const box = $("sbedit"), b = sel;
  box.hidden = !b;
  if (!b) return;
  const field = (text, key, props) => {
    const i = el("input", props);
    if (props.type === "checkbox") i.checked = !!b[key]; else i.value = b[key];
    i.onchange = () => { b[key] = props.type === "checkbox" ? i.checked : props.type === "range" ? +i.value : i.value; save(); draw(); };
    return el("label", {}, `${text} `, i);
  };
  const file = el("input", { type: "file", accept: ".mp3,.wav,.ogg" });
  file.onchange = async () => {
    const f = file.files[0];
    const r = await fetch(`/api/upload?name=${encodeURIComponent(f.name)}`, { method: "POST", body: f });
    if (!r.ok) return note(await r.text());
    b.file = (await r.json()).name; b.fileName = f.name; save(); draw(); edit();
  };
  const mode = el("select", {}, ...[["restart", "Ulang dari awal"], ["stop", "Tekan lagi = stop"], ["overlap", "Boleh menumpuk"]].map(([value, t]) => el("option", { value, textContent: t })));
  mode.value = b.mode;
  mode.onchange = () => { b.mode = mode.value; save(); };
  const button = (textContent, onclick) => el("button", { textContent, onclick });
  box.replaceChildren(
    el("h3", { textContent: `Pengaturan: ${b.name}` }),
    field("Nama", "name", {}), field("Ikon", "icon", { size: 3 }), field("Warna", "color", { type: "color" }),
    info(b),
    el("label", {}, b.file ? "Ganti audio " : "Upload audio ", file),
    field("Volume", "volume", { type: "range", min: 0, max: 1, step: 0.05 }), field("Kecepatan", "rate", { type: "range", min: 0.5, max: 2, step: 0.1 }),
    field("Loop", "loop", { type: "checkbox" }), mode,
    el("div", { className: "bar" },
      button(learning === b ? "Tekan tombol... (batal)" : "Pelajari tombol (keyboard / perangkat)", () => {
        clearTimeout(edit.timer);
        learning = learning === b ? null : b; edit();
        if (learning) edit.timer = setTimeout(() => { learning = null; edit(); note("Waktu habis, tidak ada sinyal tombol"); }, 10000);
      }),
      button(recording === b ? "Tekan tombol soundcard... (batal)" : "Rekam suara tombol soundcard", async () => {
        if (recording === b) recording = null; else if (await listen()) recording = b;
        edit();
      }),
      button("Hapus binding", () => { delete b.key; delete b.midi; delete b.audio; save(); draw(); }),
      button("▶ Tes", () => play(b)),
      button("Hapus tombol", () => { stop(b.id); for (const p of cfg.pages) p.buttons = p.buttons.filter((x) => x !== b); sel = null; save(); draw(); edit(); })),
  );
}

function bind(prop, value, same, text) {
  const other = all().find((x) => x !== learning && x[prop] && same(x[prop]));
  if (other) { note(`${text} dipindahkan dari "${other.name}"`); delete other[prop]; }
  boundAt = Date.now();
  learning[prop] = value; note(`${text} → ${learning.name}`);
  learning = null; clearTimeout(edit.timer); save(); draw(); edit();
}

let boundAt = 0;
addEventListener("keydown", (e) => {
  const m = (e.ctrlKey ? 1 : 0) | (e.altKey ? 2 : 0) | (e.shiftKey ? 4 : 0);
  // hotkey (mis. F5, Ctrl+P) tidak boleh ikut memuat ulang atau mencetak halaman
  if (cfg && all().some((b) => b.key?.k === e.keyCode && b.key.m === m)) e.preventDefault();
  if (root.hidden) return;
  const name = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.code || e.key].filter(Boolean).join("+");
  if (!e.repeat) note(`Keyboard/HID: ${name} (kode ${e.keyCode})`);
  if (!learning || [16, 17, 18].includes(e.keyCode) || !e.keyCode) return;
  e.preventDefault();
  bind("key", { k: e.keyCode, m, label: name }, (k) => k.k === e.keyCode && k.m === m, name);
});

async function midi() {
  try {
    const access = await navigator.requestMIDIAccess();
    for (const input of access.inputs.values()) {
      note(`MIDI tersedia: ${input.name}`);
      input.onmidimessage = ({ data: [status, n, v] }) => {
        const type = status & 0xf0;
        if ((type !== 0x90 && type !== 0xb0) || !v) return;
        const sig = `${type === 0x90 ? "note" : "cc"} ${n} ch${(status & 15) + 1}`;
        note(`MIDI ${input.name}: ${sig}`);
        if (learning) bind("midi", sig, (x) => x === sig, sig);
        else all().filter((b) => b.midi === sig).forEach(play);
      };
    }
    if (!access.inputs.size) note("Tidak ada perangkat MIDI");
  } catch (e) { note(`MIDI tidak bisa diakses: ${e.message}`); }
}
async function scan() {
  await midi();
  try {
    (await navigator.mediaDevices.getUserMedia({ audio: true })).getTracks().forEach((t) => t.stop());
    const list = await navigator.mediaDevices.enumerateDevices();
    for (const d of list) if (d.kind !== "videoinput") note(`${d.kind === "audioinput" ? "Input" : "Output"} audio: ${d.label}`);
    $("sbout").replaceChildren(el("option", { value: "", textContent: "Output: default" }),
      ...list.filter((d) => d.kind === "audiooutput" && d.deviceId !== "default").map((d) => el("option", { value: d.deviceId, textContent: d.label })));
    $("sbout").value = cfg.output || "";
  } catch (e) { note(`Audio tidak bisa diperiksa: ${e.message}`); }
}

let audio = null, recording = null, frames = null, levels = [], quiet = true, last = 0;
async function listen() {
  audio?.stream.getTracks().forEach((t) => t.stop()); await audio?.ctx.close(); audio = null;
  try {
    const stream = await navigator.mediaDevices.getUserMedia({ audio: { deviceId: cfg.input ? { exact: cfg.input } : undefined, echoCancellation: false, noiseSuppression: false, autoGainControl: false } });
    const ctx = new AudioContext(), node = ctx.createScriptProcessor(N, 1, 1);
    node.onaudioprocess = (e) => hear(e.inputBuffer.getChannelData(0));
    ctx.createMediaStreamSource(stream).connect(node); node.connect(ctx.destination); await ctx.resume();
    audio = { stream, ctx };
    const track = stream.getAudioTracks()[0];
    $("sbstat").textContent = `🟢 Terhubung: ${track.label}`;
    track.onended = () => { $("sbstat").textContent = "🔴 Terputus"; };
    const inputs = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === "audioinput");
    $("sbin").replaceChildren(...inputs.map((d) => el("option", { value: d.deviceId, textContent: d.label })));
    $("sbin").value = cfg.input || track.getSettings().deviceId;
    return true;
  } catch (e) { $("sbstat").textContent = `🔴 Gagal: ${e.message}`; return false; }
}
function hear(x) {
  const level = Math.sqrt(x.reduce((s, v) => s + v * v, 0) / x.length);
  $("sbmeter").value = level;
  if (!frames) {
    // satu bunyi = satu deteksi: tunggu hening dulu sebelum siap lagi
    if (level < cfg.gate / 2) quiet = true;
    else if (quiet && level > cfg.gate && Date.now() - last > 1000 && !(cfg.guard && playing.size && !recording)) { frames = []; levels = []; quiet = false; }
    if (!frames) return;
  }
  frames.push(bands(x).map((v) => Math.round(v * 100) / 100));
  levels.push(level);
  const ended = levels.length > 16 && levels.slice(-8).every((v) => v < cfg.gate / 2);
  if (frames.length < FRAMES + 2 && !ended) return;
  let length = levels.length;
  while (length > 8 && levels[length - 1] < cfg.gate / 2) length--;
  const heard = frames.slice(0, length); frames = null; last = Date.now();
  if (recording) {
    recording.audio = heard.slice(0, FRAMES);
    if (length < 8) note("Bunyinya sangat pendek, deteksi bisa kurang akurat"); note(`Suara tombol tersimpan untuk "${recording.name}". Tekan lagi untuk tes.`);
    recording = null; save(); draw(); edit(); return;
  }
  // panjang bunyi harus sebanding, agar ucapan panjang tidak dianggap efek pendek
  const [best, second] = all().filter((b) => b.audio && length > b.audio.length * 0.6 && (length < b.audio.length * 1.6 || b.audio.length >= FRAMES))
    .map((b) => [similarity(heard, b.audio), b]).sort((a, b) => b[0] - a[0]);
  if (!best) return;
  note(`Soundcard: paling mirip "${best[1].name}" ${(best[0] * 100).toFixed(0)}%`);
  if (second && best[0] - second[0] < 0.02) return note(`Ragu antara "${best[1].name}" dan "${second[1].name}", tidak diputar`);
  if (best[0] >= cfg.threshold) play(best[1]);
}
$("sbcon").onclick = listen;
$("sbin").onchange = () => { cfg.input = $("sbin").value; save(); listen(); };
$("sbgate").onchange = () => { cfg.gate = +$("sbgate").value; save(); };
$("sbthr").onchange = () => { cfg.threshold = +$("sbthr").value; save(); };
$("sbguard").onchange = () => { cfg.guard = $("sbguard").checked; save(); };

$("sbq").oninput = draw;
$("sbstop").onclick = () => [...playing.keys()].forEach(stop);
$("sbvol").oninput = () => { cfg.volume = +$("sbvol").value; for (const l of playing.values()) for (const a of l) a.volume = a.base * cfg.volume; };
$("sbvol").onchange = save;
$("sbscan").onclick = scan;
$("sbout").onchange = () => { cfg.output = $("sbout").value; save(); };
$("sbexp").onclick = async () => {
  await save();
  const r = await fetch("/api/soundboard/export", { method: "POST" });
  note(r.ok ? "Tersimpan: Downloads/streamfinity-soundboard.json" : "Gagal menyimpan cadangan");
};
$("sbimp").onchange = async () => {
  try {
    const v = JSON.parse(await $("sbimp").files[0].text());
    if (!v.pages?.[0]?.buttons) throw new Error("bukan konfigurasi soundboard");
    cfg = v; page = 0; sel = null; save(); draw(); edit();
  } catch (e) { note(`Import gagal: ${e.message}`); }
};

cfg = await (await fetch("/api/soundboard")).json();
if (!cfg.pages) cfg = { volume: 1, output: "", pages: [{ name: "Bonkyo V8 Pro", buttons: BONKYO.map(make) }] };
cfg = { gate: 0.05, threshold: 0.85, guard: true, ...cfg };
// pengaturan lama: klik = putar, klik lagi = stop
if (!cfg.v2) { for (const b of all()) if (b.mode === "restart") b.mode = "stop"; cfg.v2 = true; save(); }
$("sbgate").value = cfg.gate; $("sbthr").value = cfg.threshold; $("sbguard").checked = cfg.guard;
for (const b of all()) if (b.file) load(b.file).catch((e) => note(`${b.name}: ${e.message}`));
if (all().some((b) => b.audio)) listen();
draw();
new EventSource("/soundboard-events").onmessage = (e) => { const b = !learning && Date.now() - boundAt > 600 && all().find((x) => x.id === e.data); if (b) play(b); };
midi();
