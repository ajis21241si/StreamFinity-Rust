// Dijalankan di halaman chat saat Tes Performa: tahap 1 digeser mouse, tahap 2 menguji fitur satu per satu
addEventListener('pointerdown', e => { if (e.button === 0) window.ipc.postMessage('drag') }, true);
addEventListener('load', async () => {
  const frame = () => new Promise(requestAnimationFrame), sleep = ms => new Promise(r => setTimeout(r, ms));
  const note = document.createElement('div');
  note.style.cssText = 'pointer-events:none;position:fixed;top:40%;left:8%;right:8%;padding:16px;background:#c00;color:#fff;font:bold 18px sans-serif;text-align:center;z-index:99';
  note.textContent = 'Tes performa (sekitar 40 detik): jangan sentuh mouse. Esc = batal';
  document.body.append(note);
  // tahap 1: jeda gambar selama jendela digeser
  const gaps = [], t0 = performance.now();
  for (let last = t0; last - t0 < 13000;) { const t = await frame(); gaps.push(t - last); last = t }
  gaps.sort((a, b) => a - b);
  let gpu = 'tidak diketahui';
  try { const g = document.createElement('canvas').getContext('webgl'); gpu = g.getParameter(g.getExtension('WEBGL_debug_renderer_info').UNMASKED_RENDERER_WEBGL) } catch (e) {}
  const out = ['saat digeser: jeda gambar terburuk ' + gaps.at(-1).toFixed(0) + ' ms, macet (>50ms) ' + gaps.filter(x => x > 50).length + 'x', 'grafis: ' + gpu, '', 'Waktu menggambar 20 komentar sekaligus (makin kecil makin ringan):'];
  // tahap 2
  const chat = document.getElementById('chat'), body = document.body;
  const scenes = [
    ['Dasar tanpa hiasan', {}], ['Warna selang-seling', { stripe: 1 }], ['Bayangan teks', { shadow: 1 }], ['Garis tepi teks (stroke)', { stroke: 1 }],
    ['Foto profil dan emoji', { img: 1 }], ['Ukuran huruf 24', { big: 1 }], ['Latar tidak tembus pandang', { solid: 1 }]];
  const results = [];
  for (const [name, o] of scenes) {
    note.textContent = 'Menguji: ' + name;
    body.classList.toggle('stripe', !!o.stripe); body.classList.toggle('stroke', !!o.stroke);
    body.style.setProperty('--a', o.solid ? '1' : '0.7');
    chat.style.textShadow = o.shadow ? '0 1px 3px #000' : '';
    chat.style.fontSize = o.big ? '24px' : '15px';
    chat.textContent = '';
    await sleep(300);
    const times = [];
    for (let round = 0; round < 30; round++) {
      const start = performance.now();
      for (let i = 0; i < 20; i++) {
        const m = document.createElement('div');
        m.className = 'm chat z' + (i % 2);
        if (o.img) for (let k = 0; k < 3; k++) { const im = document.createElement('img'); im.src = '/tt.png'; m.append(im) }
        const b = document.createElement('b'); b.textContent = 'Penonton ' + i; b.style.color = '#7cd4ff';
        m.append(b, 'halo bang, ini komentar percobaan nomor ' + round);
        chat.append(m);
      }
      while (chat.childElementCount > 100) chat.firstElementChild.remove();
      chat.scrollTop = chat.scrollHeight;
      await frame(); await frame();
      times.push(performance.now() - start);
    }
    times.sort((a, b) => a - b);
    results.push([name, times[15]]);
    out.push('  ' + name + ': ' + times[15].toFixed(0) + ' ms (terburuk ' + times[29].toFixed(0) + ' ms)');
  }
  const base = results[0][1], worst = results.slice(1).sort((a, b) => b[1] - a[1])[0];
  out.push('', worst[1] - base > 3 ? 'PALING MEMBERATKAN: ' + worst[0] + ' (+' + (worst[1] - base).toFixed(0) + ' ms dari dasar). Matikan kalau masih terasa lag.' : 'Tidak ada fitur tampilan yang menonjol beratnya.');
  window.ipc.postMessage('hasil:' + out.join('\r\n  '));
});
