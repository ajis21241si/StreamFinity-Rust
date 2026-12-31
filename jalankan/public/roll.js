// Angka bergulir: tiap digit adalah kolom 0-9 yang digeser
function roll(el, text) {
  const shape = text.replace(/\d/g, '0'), fresh = el.dataset.shape !== shape;
  if (fresh) {
    el.dataset.shape = shape;
    el.replaceChildren(...[...text].map(c => {
      const s = document.createElement('span');
      if (/\d/.test(c)) { s.className = 'd'; s.appendChild(document.createElement('i')).textContent = '0\n1\n2\n3\n4\n5\n6\n7\n8\n9'; }
      else s.textContent = c;
      return s;
    }));
    el.offsetHeight; // paksa layout agar gulirannya terlihat
  }
  [...text].forEach((c, i) => { if (/\d/.test(c)) el.children[i].firstChild.style.transform = `translateY(${-c * 1.2}em)`; });
}

// Tabel statistik per platform; elemen dibuat sekali lalu hanya angkanya yang berubah
function statTable(root, platforms, fmt) {
  const rows = platforms.map(p => {
    const row = document.createElement('div'); row.className = 'st';
    const logo = new Image(); logo.className = 'ico'; logo.src = `/${p}.png`; row.append(logo);
    const cols = [['viewers', 'Penonton', 'showViewers'], ['likes', 'Like', 'showLikes'], ['total', 'Total views', 'showTotal'],
      [p === 'yt' ? 'subs' : 'followers', p === 'yt' ? 'Subscriber' : 'Followers', 'showFans']];
    const cells = cols.map(([key, label, flag]) => {
      const box = document.createElement('div'), num = document.createElement('span'), cap = document.createElement('span');
      num.className = 'num'; cap.className = 'cap'; cap.textContent = label; box.append(num, cap); row.append(box);
      return { key, flag, box, num };
    });
    root.append(row);
    return { p, row, cells };
  });
  return (stats, live, style = {}) => {
    for (const { p, row, cells } of rows) {
      for (const c of cells) { c.box.hidden = style[c.flag] === false; roll(c.num, fmt(stats[p][c.key])); }
      row.hidden = !live[p] || cells.every(c => c.box.hidden); // jangan sisakan logo saja
    }
  };
}
