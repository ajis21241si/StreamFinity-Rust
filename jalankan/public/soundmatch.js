// Sidik suara sederhana untuk mengenali efek tombol soundcard. Diproses lokal.
export const N = 1024, BANDS = 24, FRAMES = 40;

/** energi (skala log) 24 pita frekuensi dari satu potongan suara */
export function bands(x) {
  const re = Float64Array.from(x, (v, i) => v * (0.5 - 0.5 * Math.cos((2 * Math.PI * i) / N))), im = new Float64Array(N);
  for (let i = 1, j = 0; i < N; i++) {
    let bit = N >> 1;
    for (; j & bit; bit >>= 1) j ^= bit;
    j ^= bit;
    if (i < j) [re[i], re[j]] = [re[j], re[i]];
  }
  for (let len = 2; len <= N; len <<= 1) {
    for (let i = 0; i < N; i += len) {
      for (let k = 0; k < len / 2; k++) {
        const c = Math.cos((-2 * Math.PI * k) / len), s = Math.sin((-2 * Math.PI * k) / len), a = i + k, b = a + len / 2;
        const tr = re[b] * c - im[b] * s, ti = re[b] * s + im[b] * c;
        re[b] = re[a] - tr; im[b] = im[a] - ti; re[a] += tr; im[a] += ti;
      }
    }
  }
  return Array.from({ length: BANDS }, (_, n) => {
    const from = Math.round(2 * (N / 4) ** (n / BANDS)), to = Math.max(from + 1, Math.round(2 * (N / 4) ** ((n + 1) / BANDS)));
    let e = 0;
    for (let k = from; k < to; k++) e += re[k] ** 2 + im[k] ** 2;
    return Math.log(e + 1e-6);
  });
}

/** kemiripan 0..1 dua urutan frame, boleh bergeser 2 frame */
export function similarity(a, b) {
  let best = 0;
  for (let shift = -2; shift <= 2; shift++) {
    const x = [], y = [];
    for (let i = 0; i < b.length; i++) if (a[i + shift]) { x.push(...a[i + shift]); y.push(...b[i]); }
    if (x.length < b.length * BANDS * 0.8) continue;
    const mx = x.reduce((s, v) => s + v, 0) / x.length, my = y.reduce((s, v) => s + v, 0) / y.length;
    let xy = 0, xx = 0, yy = 0;
    x.forEach((v, i) => { xy += (v - mx) * (y[i] - my); xx += (v - mx) ** 2; yy += (y[i] - my) ** 2; });
    best = Math.max(best, xy / Math.sqrt(xx * yy || 1));
  }
  return best;
}
