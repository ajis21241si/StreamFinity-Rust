const $ = (i) => document.getElementById(i);
const el = (tag, props = {}, ...kids) => { const e = Object.assign(document.createElement(tag), props); e.append(...kids); return e; };
const uid = () => Math.random().toString(36).slice(2, 10);
const BONKYO = "Reverb Delay,Pitch,Elimination,Crack,MC,Voice Over,Cheer,Din,Gunshot,9277,Yell,Kiss,Laughter,Applause,Dindin,Giggle,Slash,PUBG".split(",");
const make = (name) => ({ id: uid(), name, icon: "🔊", color: "#0b111c", volume: 1, rate: 1, mode: "restart" });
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
<div class="bar"><input id="sbq" class="grow" placeholder="Cari suara..."><button id="sbstop" class="del">■ Stop semua</button>
<label>Volume <input id="sbvol" type="range" min="0" max="1" step="0.05"></label></div>
<div class="bar" id="sbpages"></div><div id="sbg"></div><div class="card" id="sbedit" hidden></div>
<div class="card"><h3>Perangkat (Bonkyo V8 Pro dll.)</h3><small>Tekan tombol fisik saat halaman ini aktif. Kalau tidak ada baris baru di bawah, tombol itu tidak mengirim sinyal keyboard atau MIDI.</small>
<div class="bar"><button id="sbscan">Periksa perangkat</button><select id="sbout"><option value="">Output: default</option></select><button id="sbexp">Export</button><label>Import <input type="file" id="sbimp" accept=".json"></label></div>
<pre id="sblog" style="white-space:pre-wrap;max-height:200px;overflow:auto"></pre></div>`;

const note = (t) => { $("sblog").textContent = `${t}\n${$("sblog").textContent}`.slice(0, 3000); };
const all = () => cfg.pages.flatMap((p) => p.buttons);
const save = () => fetch("/api/soundboard", { method: "POST", body: JSON.stringify(cfg) }).then((r) => { if (!r.ok) note("Gagal menyimpan"); });

function stop(id) { for (const a of playing.get(id) ?? []) a.pause(); playing.delete(id); draw(); }
async function play(b) {
  if (!b.file) return note(`"${b.name}" belum punya file audio`);
  if (playing.has(b.id)) {
    if (b.mode === "stop") return stop(b.id);
    if (b.mode === "restart") stop(b.id);
  }
  const a = new Audio(`/media/${encodeURIComponent(b.file)}`);
  Object.assign(a, { volume: b.volume * cfg.volume, playbackRate: b.rate, loop: !!b.loop, base: b.volume });
  const list = playing.get(b.id) ?? new Set();
  playing.set(b.id, list.add(a));
  a.onended = () => { list.delete(a); if (!list.size && playing.get(b.id) === list) playing.delete(b.id); draw(); };
  try {
    if (cfg.output && a.setSinkId) await a.setSinkId(cfg.output);
    if (list.has(a)) await a.play();
  } catch (e) { note(`Gagal memutar: ${e.message}`); a.onended(); }
  draw();
}

const label = (b) => [b.key?.label, b.midi && `MIDI ${b.midi}`].filter(Boolean).join(" · ");
function draw() {
  const q = $("sbq").value.toLowerCase();
  $("sbpages").replaceChildren(
    ...cfg.pages.map((p, i) => el("button", { textContent: p.name, className: i === page ? "on" : "", onclick: () => { page = i; sel = null; draw(); edit(); } })),
    el("button", { textContent: "+ Halaman", onclick: () => { const name = prompt("Nama halaman"); if (name) { page = cfg.pages.push({ name, buttons: [] }) - 1; save(); draw(); } } }),
  );
  $("sbg").replaceChildren(
    ...cfg.pages[page].buttons.filter((b) => b.name.toLowerCase().includes(q)).map((b) => {
      const c = el("button", { className: `${playing.has(b.id) ? "play" : ""} ${sel === b ? "sel" : ""}`, onclick: () => { sel = b; if (b.file) play(b); else draw(); edit(); } },
        el("b", { textContent: b.icon }), el("span", { textContent: b.name }), el("small", { textContent: label(b) }));
      c.style.background = b.color;
      return c;
    }),
    el("button", { textContent: "+ Tombol", onclick: () => { sel = make("Baru"); cfg.pages[page].buttons.push(sel); save(); draw(); edit(); } }),
  );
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
    b.file = (await r.json()).name; save(); edit();
  };
  const mode = el("select", {}, ...[["restart", "Ulang dari awal"], ["stop", "Tekan lagi = stop"], ["overlap", "Boleh menumpuk"]].map(([value, t]) => el("option", { value, textContent: t })));
  mode.value = b.mode;
  mode.onchange = () => { b.mode = mode.value; save(); };
  const button = (textContent, onclick) => el("button", { textContent, onclick });
  box.replaceChildren(
    el("h3", { textContent: `Pengaturan: ${b.name}` }),
    field("Nama", "name", {}), field("Ikon", "icon", { size: 3 }), field("Warna", "color", { type: "color" }),
    el("label", {}, b.file ? "Ganti audio " : "Upload audio ", file),
    field("Volume", "volume", { type: "range", min: 0, max: 1, step: 0.05 }), field("Kecepatan", "rate", { type: "range", min: 0.5, max: 2, step: 0.1 }),
    field("Loop", "loop", { type: "checkbox" }), mode,
    el("div", { className: "bar" },
      button(learning === b ? "Tekan tombol... (batal)" : "Pelajari tombol (keyboard / perangkat)", () => {
        clearTimeout(edit.timer);
        learning = learning === b ? null : b; edit();
        if (learning) edit.timer = setTimeout(() => { learning = null; edit(); note("Waktu habis, tidak ada sinyal tombol"); }, 10000);
      }),
      button("Hapus binding", () => { delete b.key; delete b.midi; save(); draw(); }),
      button("▶ Tes", () => play(b)),
      button("Hapus tombol", () => { stop(b.id); for (const p of cfg.pages) p.buttons = p.buttons.filter((x) => x !== b); sel = null; save(); draw(); edit(); })),
  );
}

function bind(prop, value, same, text) {
  const other = all().find((x) => x !== learning && x[prop] && same(x[prop]));
  if (other) { note(`${text} dipindahkan dari "${other.name}"`); delete other[prop]; }
  learning[prop] = value; note(`${text} → ${learning.name}`);
  learning = null; clearTimeout(edit.timer); save(); draw(); edit();
}

addEventListener("keydown", (e) => {
  if (root.hidden) return;
  const m = (e.ctrlKey ? 1 : 0) | (e.altKey ? 2 : 0) | (e.shiftKey ? 4 : 0);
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

$("sbq").oninput = draw;
$("sbstop").onclick = () => [...playing.keys()].forEach(stop);
$("sbvol").oninput = () => { cfg.volume = +$("sbvol").value; for (const l of playing.values()) for (const a of l) a.volume = a.base * cfg.volume; };
$("sbvol").onchange = save;
$("sbscan").onclick = scan;
$("sbout").onchange = () => { cfg.output = $("sbout").value; save(); };
$("sbexp").onclick = () => note(`Export: salin isi file %APPDATA%\\StreamFinity\\soundboard.json, atau teks ini:\n${JSON.stringify(cfg)}`.slice(0, 2900));
$("sbimp").onchange = async () => {
  try {
    const v = JSON.parse(await $("sbimp").files[0].text());
    if (!v.pages?.[0]?.buttons) throw new Error("bukan konfigurasi soundboard");
    cfg = v; page = 0; sel = null; save(); draw(); edit();
  } catch (e) { note(`Import gagal: ${e.message}`); }
};

cfg = await (await fetch("/api/soundboard")).json();
if (!cfg.pages) cfg = { volume: 1, output: "", pages: [{ name: "Bonkyo V8 Pro", buttons: BONKYO.map(make) }] };
draw();
new EventSource("/soundboard-events").onmessage = (e) => { const b = !learning && all().find((x) => x.id === e.data); if (b) play(b); };
midi();
