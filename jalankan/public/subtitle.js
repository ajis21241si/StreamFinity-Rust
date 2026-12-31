// Perender subtitle: dipakai bersama oleh preview di aplikasi dan overlay OBS/TikTok
export const DEFAULT = {
  font: "Plus Jakarta Sans", size: 48, weight: 800, color: "#ffffff", opacity: 100, spacing: 0, line: 1.25, align: "center", upper: false, lines: 2, width: 80,
  outline: true, outlineColor: "#000000", outlineWidth: 4, outlineOpacity: 100,
  shadow: true, shadowColor: "#000000", shadowX: 0, shadowY: 4, shadowBlur: 8, shadowOpacity: 60,
  bg: false, bgColor: "#000000", bgOpacity: 60, padding: 14, radius: 14, bgFixed: false, bgBlur: 0,
  glow: false, glowColor: "#1d6bff", glowIntensity: 2, glowSpread: 12, glowOpacity: 90,
  x: 50, y: 88,
  hold: 4, fade: 400, reveal: false, per: "word", spoken: true, highlightColor: "#ffd60a", color2: "", trColor: "#cfe0ff", trSize: 70,
  anim: "fade", exit: "fade", duration: 250, delay: 0, easing: "ease-out", intensity: 1,
};
export const TEMPLATES = {
  "Minimal White": { outline: false, shadowBlur: 6 },
  "Bold Streamer": { size: 60, upper: true, outlineWidth: 7, spoken: true, anim: "pop" },
  "Gaming Neon": { color: "#e8fbff", outlineColor: "#0a1a40", glow: true, glowColor: "#00e5ff", anim: "neon" },
  "TikTok Modern": { size: 56, spoken: true, highlightColor: "#fe2c55", outlineWidth: 5, anim: "word", y: 72 },
  "YouTube Clean": { font: "Roboto", weight: 500, size: 40, outline: false, shadow: false, bg: true, bgOpacity: 75, radius: 4, padding: 8, anim: "none" },
  "Glassmorphism": { outline: false, bg: true, bgColor: "#ffffff", bgOpacity: 16, bgBlur: 14, radius: 22, padding: 20 },
  "Black Outline": { outlineWidth: 9, shadow: false },
  "Gold Premium": { font: "Poppins", color: "#fff1a8", color2: "#d99a00", outline: false, shadowOpacity: 90, anim: "cinematic" },
  "Blue Cyber": { font: "Rajdhani", upper: true, spacing: 2, bg: true, bgColor: "#04122e", bgOpacity: 80, radius: 2, glow: true, anim: "slideLeft" },
  "Cinematic": { font: "Merriweather", weight: 400, size: 40, spacing: 1, outline: false, anim: "cinematic", duration: 700, y: 92 },
  "Gradient Glow": { color: "#38bdf8", color2: "#c084fc", outline: false, glow: true, glowColor: "#7c3aed", anim: "elastic" },
  "Minimal Transparent": { weight: 600, opacity: 80, outline: false, shadowOpacity: 40, bg: true, bgOpacity: 25 },
};
export const FONTS = ["Plus Jakarta Sans", "Poppins", "Roboto", "Montserrat", "Rajdhani", "Merriweather", "Noto Sans", "Arial", "Impact"];
export const FONT_URL = "https://fonts.googleapis.com/css2?family=Plus+Jakarta+Sans:wght@400;600;800&family=Poppins:wght@400;600;800&family=Roboto:wght@400;500;700&family=Montserrat:wght@400;600;800&family=Rajdhani:wght@500;700&family=Merriweather:wght@400;700&family=Noto+Sans:wght@400;700&display=swap";

const t = (v) => ({ transform: v });
// [keadaan awal, (keadaan tengah)], tujuan akhirnya selalu tampilan normal
export const ANIMS = {
  none: ["Tanpa animasi"],
  fade: ["Fade", (i) => [{ opacity: 0 }]],
  slideUp: ["Slide Up", (i) => [{ opacity: 0, ...t(`translateY(${30 * i}px)`) }]],
  slideLeft: ["Slide Left", (i) => [{ opacity: 0, ...t(`translateX(${40 * i}px)`) }]],
  slideRight: ["Slide Right", (i) => [{ opacity: 0, ...t(`translateX(${-40 * i}px)`) }]],
  typewriter: ["Typewriter", () => [{ clipPath: "inset(-20% 100% -20% -5%)" }, { clipPath: "inset(-20% -5% -20% -5%)" }]],
  word: ["Word by Word", () => [{ opacity: 0 }]],
  pop: ["Pop In", (i) => [{ opacity: 0, ...t(`scale(${1 - 0.5 * i})`) }, { opacity: 1, ...t(`scale(${1 + 0.15 * i})`) }]],
  scale: ["Scale In", (i) => [{ opacity: 0, ...t(`scale(${1 + 0.6 * i})`) }]],
  bounce: ["Bounce", (i) => [{ opacity: 0, ...t(`translateY(${-35 * i}px)`) }, { opacity: 1, ...t(`translateY(${8 * i}px)`) }, t(`translateY(${-4 * i}px)`)]],
  blur: ["Blur to Clear", (i) => [{ opacity: 0, filter: `blur(${12 * i}px)` }]],
  karaoke: ["Karaoke Highlight", () => [{ opacity: 0.35 }]],
  neon: ["Neon Glow", (i) => [{ opacity: 0, filter: "brightness(1)" }, { opacity: 1, filter: `brightness(${1 + i}) drop-shadow(0 0 ${14 * i}px currentColor)` }]],
  elastic: ["Elastic", (i) => [{ ...t(`scaleX(${1 - 0.7 * i})`), opacity: 0 }, { ...t(`scaleX(${1 + 0.25 * i})`), opacity: 1 }, t(`scaleX(${1 - 0.1 * i})`)]],
  cinematic: ["Cinematic Fade", (i) => [{ opacity: 0, filter: `blur(${4 * i}px)`, ...t(`scale(${1 - 0.08 * i})`) }]],
};

const rgba = (hex, pct) => hex + Math.round(Math.max(0, Math.min(100, pct)) * 2.55).toString(16).padStart(2, "0");

/** host: elemen berukuran resolusi target (px asli). Mengembalikan pengendali subtitle. */
export function createStage(host) {
  let s = { ...DEFAULT }, done = false, id = null, trId = null, text = "", tr = "", display = "both", timer = 0, leaving = null;
  const box = document.createElement("div"), a = document.createElement("div"), b = document.createElement("div");
  box.append(a, b);
  host.append(box);
  box.hidden = true;

  function paint() {
    Object.assign(box.style, {
      position: "absolute", left: s.x + "%", top: s.y + "%", transform: `translate(${-s.x}%, ${-s.y}%)`, boxSizing: "border-box",
      width: s.bgFixed ? s.width + "%" : "max-content", maxWidth: s.width + "%", textAlign: s.align,
      font: `${s.weight} ${s.size}px/${s.line} '${s.font}', 'Noto Sans', sans-serif`, letterSpacing: s.spacing + "px",
      textTransform: s.upper ? "uppercase" : "none", opacity: s.opacity / 100, whiteSpace: "pre-wrap",
      background: s.bg ? rgba(s.bgColor, s.bgOpacity) : "none", padding: s.bg ? `${s.padding / 2}px ${s.padding}px` : "0",
      borderRadius: s.radius + "px", backdropFilter: s.bg && s.bgBlur ? `blur(${s.bgBlur}px)` : "none",
    });
    const fx = [];
    if (s.shadow) fx.push(`drop-shadow(${s.shadowX}px ${s.shadowY}px ${s.shadowBlur}px ${rgba(s.shadowColor, s.shadowOpacity)})`);
    if (s.glow) for (let i = 0; i < s.glowIntensity; i++) fx.push(`drop-shadow(0 0 ${s.glowSpread}px ${rgba(s.glowColor, s.glowOpacity)})`);
    for (const el of [a, b]) el.style.filter = fx.join(" ");
    b.style.fontSize = s.trSize + "%";
    box.querySelectorAll("span").forEach(colour);
  }
  function colour(w) {
    const second = w.parentNode === b;
    const last = s.spoken && !done && !second && w === a.lastElementChild; // kata yang sedang diucapkan
    const gradient = s.color2 && !second && !last;
    Object.assign(w.style, {
      display: "inline-block",
      color: gradient ? "transparent" : last ? s.highlightColor : second ? s.trColor : s.color,
      backgroundImage: gradient ? `linear-gradient(${s.color}, ${s.color2})` : "none",
      backgroundClip: "text", webkitBackgroundClip: "text",
      webkitTextStroke: s.outline && !gradient ? `${s.outlineWidth * 2}px ${rgba(s.outlineColor, s.outlineOpacity)}` : "0",
      paintOrder: "stroke fill",
    });
  }
  function enter(w, n) {
    const make = ANIMS[s.anim]?.[1];
    const staggered = s.reveal || s.anim === "word" || s.anim === "karaoke" || s.anim === "typewriter";
    const delay = +s.delay + (staggered ? n * s.duration * 0.6 : 0);
    if (!make) { if (s.reveal) w.animate([{ opacity: 0 }, { opacity: 0, offset: 0.99 }, { opacity: 1 }], { duration: 1, delay, fill: "backwards" }); return; }
    w.animate([...make(+s.intensity), {}], { duration: +s.duration, delay, easing: s.easing, fill: "backwards" });
  }
  // hanya kata yang berubah yang diganti dan dianimasikan, jadi teks tidak berkedip
  function fill(el, str) {
    const words = str.split(/\s+/).filter(Boolean);
    const skip = +el.dataset.skip || 0; // kata lama yang sudah dibuang karena melebihi jumlah baris
    let n = 0;
    words.slice(skip).forEach((word, i) => {
      let w = el.children[i];
      const old = w?.textContent.trimEnd();
      if (old === word) return;
      // kata yang baru setengah terdengar: lanjutkan tanpa animasi ulang agar tidak berkedip
      if (old && word.startsWith(old)) return void (w.textContent = word + " ");
      const fresh = document.createElement("span");
      fresh.textContent = word + " ";
      fresh.style.whiteSpace = "pre";
      w ? w.replaceWith(fresh) : el.append(fresh);
      enter(fresh, n++);
    });
    while (el.children.length > Math.max(0, words.length - skip)) el.lastElementChild.remove();
    [...el.children].forEach(colour);
    const max = s.lines * parseFloat(getComputedStyle(el).lineHeight) * 1.2;
    while (el.offsetHeight > max && el.children.length > 1) { el.firstElementChild.remove(); el.dataset.skip = (+el.dataset.skip || 0) + 1; }
  }
  function draw() {
    a.hidden = display === "tr" || !text;
    b.hidden = display === "orig" || !tr;
    box.hidden = a.hidden && b.hidden;
    if (!a.hidden) fill(a, text);
    if (!b.hidden) fill(b, tr);
  }
  function clear() {
    clearTimeout(timer);
    leaving?.cancel(); leaving = null;
    a.textContent = b.textContent = ""; delete a.dataset.skip; delete b.dataset.skip;
    text = tr = ""; box.hidden = true;
  }
  function leave() {
    const make = ANIMS[s.exit]?.[1];
    if (!make) return clear();
    const frames = make(+s.intensity);
    const run = box.animate([{ opacity: s.opacity / 100 }, { ...frames[0], opacity: 0, transform: `translate(${-s.x}%, ${-s.y}%) ${frames[0].transform || ""}` }], { duration: +s.fade || 1, easing: s.easing, fill: "forwards" });
    leaving = run;
    run.onfinish = () => { if (leaving === run) clear(); };
  }
  return {
    style(next, mode) { s = { ...DEFAULT, ...next }; display = mode || display; paint(); draw(); },
    show(m) {
      if (s.per === "sentence" && !m.final) return;
      const isText = m.text !== undefined;
      // teks dan terjemahan punya nomor urut sendiri: terjemahan yang agak terlambat tetap tampil
      if (m.id < (isText ? id : trId)) return;
      leaving?.cancel(); leaving = null; clearTimeout(timer);
      if (isText) {
        // terjemahan kalimat lama dibiarkan sampai terjemahan baru datang
        if (m.id !== id) { a.textContent = ""; delete a.dataset.skip; id = m.id; }
        text = m.text; done = !!m.final;
      }
      if (m.tr !== undefined) {
        if (m.id !== trId) { b.textContent = ""; delete b.dataset.skip; trId = m.id; }
        tr = m.tr;
      }
      if (!text && !tr) return clear();
      draw();
      if (done) timer = setTimeout(leave, s.hold * 1000);
    },
    clear,
  };
}
export const listen = (url, stage, more = {}) => {
  const es = new EventSource(url), on = (n, f) => es.addEventListener(n, (e) => f(JSON.parse(e.data)));
  on("style", (c) => { stage.style(c.style, c.display); more.style?.(c); });
  on("text", (m) => stage.show(m));
  on("status", (v) => { if (!v) return; if (v.state === "off") stage.clear(); more.status?.(v); });
  on("clients", (n) => more.clients?.(n));
  return es;
};
