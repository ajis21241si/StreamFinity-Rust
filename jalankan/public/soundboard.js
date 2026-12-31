const $ = (i) => document.getElementById(i);
const el = (tag, props = {}, ...kids) => { const e = Object.assign(document.createElement(tag), props); e.append(...kids); return e; };
const uid = () => Math.random().toString(36).slice(2, 10);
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
#sbg b{font-size:34px}#sbg .play{outline:3px solid var(--blue);box-shadow:0 0 18px var(--blue)}#sbg .sel{border-color:#fff}
#sb-deck .card{margin:0 0 16px}#sb-deck .bar{margin-bottom:12px}#sblog{display:block;margin-bottom:12px}</style>
<div class="bar"><input id="sbq" class="grow" placeholder="Cari suara...">
<label>Volume <input id="sbvol" type="range" min="0" max="1" step="0.05"></label></div>
<div class="bar" id="sbpages"></div><div id="sbg"></div><div class="card" id="sbedit" hidden></div>
<small id="sblog"></small>
<div class="card"><h3>Cadangan pengaturan</h3><small>Menyimpan susunan tombol dan hotkey, tanpa file audio. Tidak perlu dipakai untuk memasukkan suara.</small>
<div class="bar"><button id="sbexp">Simpan cadangan ke Downloads</button><label>Pulihkan dari cadangan (.json) <input type="file" id="sbimp" accept=".json"></label></div>
</div>`;

const note = (t) => { $("sblog").textContent = t; };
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
    if (list.has(a)) await a.play();
  } catch (e) { note(`Gagal memutar: ${e.message}`); a.onended(); }
}

const label = (b) => [b.file && "♪", b.key?.label, b.midi && `MIDI ${b.midi}`].filter(Boolean).join(" · ");
function draw() {
  const q = $("sbq").value.toLowerCase();
  $("sbpages").replaceChildren(
    ...cfg.pages.map((p, i) => el("button", { textContent: p.name, className: i === page ? "on" : "", onclick: () => { page = i; sel = null; draw(); edit(); } })),
    el("button", { textContent: "+ Halaman", onclick: () => { const name = prompt("Nama halaman"); if (name) { page = cfg.pages.push({ name, buttons: [] }) - 1; save(); draw(); } } }),
    el("button", { textContent: "🗑 Hapus halaman", className: "del", disabled: cfg.pages.length < 2, onclick: () => {
      const p = cfg.pages[page];
      if (!confirm(`Hapus halaman "${p.name}" beserta ${p.buttons.length} tombolnya?`)) return;
      for (const b of p.buttons) stop(b.id);
      cfg.pages.splice(page, 1); page = Math.max(0, page - 1); sel = learning = null; save(); draw(); edit();
    } }),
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
      button(learning === b ? "Tekan tombol... (batal)" : "Masukan Hotkey", () => {
        clearTimeout(edit.timer);
        learning = learning === b ? null : b; edit();
        if (learning) edit.timer = setTimeout(() => { learning = null; edit(); note("Waktu habis, tidak ada sinyal tombol"); }, 10000);
      }),
      button("Hapus binding", () => { delete b.key; delete b.midi; save(); draw(); }),
      button("▶ Putar", () => { stop(b.id); play(b); }),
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
  if (!learning || [16, 17, 18].includes(e.keyCode) || !e.keyCode) return;
  e.preventDefault();
  bind("key", { k: e.keyCode, m, label: name }, (k) => k.k === e.keyCode && k.m === m, name);
});

async function midi() {
  try {
    const access = await navigator.requestMIDIAccess();
    for (const input of access.inputs.values()) {
      input.onmidimessage = ({ data: [status, n, v] }) => {
        const type = status & 0xf0;
        if ((type !== 0x90 && type !== 0xb0) || !v) return;
        const sig = `${type === 0x90 ? "note" : "cc"} ${n} ch${(status & 15) + 1}`;
        if (learning) bind("midi", sig, (x) => x === sig, sig);
        else all().filter((b) => b.midi === sig).forEach(play);
      };
    }
    } catch {}
}
$("sbq").oninput = draw;
$("sbvol").oninput = () => { cfg.volume = +$("sbvol").value; for (const l of playing.values()) for (const a of l) a.volume = a.base * cfg.volume; };
$("sbvol").onchange = save;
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
if (!cfg.pages) cfg = { volume: 1, output: "", pages: [{ name: "Halaman 1", buttons: [] }] };
cfg = { volume: 1, ...cfg };
delete cfg.output; // suara selalu ke output default Windows
for (const p of cfg.pages) if (p.name === "Bonkyo V8 Pro") p.name = "Halaman 1";
// pengaturan lama: klik = putar, klik lagi = stop
if (!cfg.v2) { for (const b of all()) if (b.mode === "restart") b.mode = "stop"; cfg.v2 = true; save(); }
$("sbvol").value = cfg.volume;
for (const b of all()) delete b.audio; // sisa deteksi suara lama
save();
for (const b of all()) if (b.file) load(b.file).catch((e) => note(`${b.name}: ${e.message}`));
draw();
new EventSource("/soundboard-events").onmessage = (e) => { const b = !learning && Date.now() - boundAt > 600 && all().find((x) => x.id === e.data); if (b) play(b); };
midi();
