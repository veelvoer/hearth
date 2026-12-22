'use strict';
/* A small QR code maker with no dependencies: byte mode, error correction level M, versions 1 to 10 (up to 213 bytes, plenty for a pairing link).
   Follows ISO/IEC 18004. qrMatrix(text) gives the modules (true = dark), qrSVG(text) an SVG string. Tested in desktop/test/qr.test.js. */
(function () {
  // level M, per version: [EC codewords per block, [blocks, data codewords per block], ...]
  const BLOCKS = [null,
    [10, [1, 16]], [16, [1, 28]], [26, [1, 44]], [18, [2, 32]], [24, [2, 43]],
    [16, [4, 27]], [18, [4, 31]], [22, [2, 38], [2, 39]], [22, [3, 36], [2, 37]], [26, [4, 43], [1, 44]]];
  const ALIGN = [null, [], [6, 18], [6, 22], [6, 26], [6, 30], [6, 34], [6, 22, 38], [6, 24, 42], [6, 26, 46], [6, 28, 50]];
  const MASKS = [
    (r, c) => (r + c) % 2 === 0, (r) => r % 2 === 0, (r, c) => c % 3 === 0, (r, c) => (r + c) % 3 === 0,
    (r, c) => (Math.floor(r / 2) + Math.floor(c / 3)) % 2 === 0, (r, c) => (r * c) % 2 + (r * c) % 3 === 0,
    (r, c) => ((r * c) % 2 + (r * c) % 3) % 2 === 0, (r, c) => ((r + c) % 2 + (r * c) % 3) % 2 === 0];

  // GF(256) with the QR polynomial x^8 + x^4 + x^3 + x^2 + 1
  const EXP = new Uint8Array(512), LOG = new Uint8Array(256);
  for (let i = 0, x = 1; i < 255; i++) { EXP[i] = x; LOG[x] = i; x <<= 1; if (x & 0x100) x ^= 0x11d; }
  for (let i = 255; i < 512; i++) EXP[i] = EXP[i - 255];
  const mul = (a, b) => (a && b ? EXP[LOG[a] + LOG[b]] : 0);
  /** The error correction bytes for one block: the remainder of data * x^n divided by the generator (x - a^0)...(x - a^(n-1)). */
  function rsRemainder(data, n) {
    let gen = [1];
    for (let i = 0; i < n; i++) { const g = new Array(gen.length + 1).fill(0); gen.forEach((v, j) => { g[j] ^= v; g[j + 1] ^= mul(v, EXP[i]); }); gen = g; }
    const rem = new Array(n).fill(0);
    for (const b of data) { const f = b ^ rem.shift(); rem.push(0); for (let j = 0; j < n; j++) rem[j] ^= mul(gen[j + 1], f); }
    return rem;
  }
  const dataCap = (v) => BLOCKS[v].slice(1).reduce((s, [n, k]) => s + n * k, 0);

  /** The codewords (data and error correction, interleaved) for these bytes at version v. */
  function codewords(bytes, v) {
    const bits = [], put = (val, len) => { for (let i = len - 1; i >= 0; i--) bits.push((val >>> i) & 1); };
    put(4, 4); put(bytes.length, v < 10 ? 8 : 16); bytes.forEach((b) => put(b, 8));
    const cap = dataCap(v) * 8;
    put(0, Math.min(4, cap - bits.length)); while (bits.length % 8) bits.push(0);
    const data = []; for (let i = 0; i < bits.length; i += 8) data.push(bits.slice(i, i + 8).reduce((a, b) => (a << 1) | b, 0));
    for (let p = 0; data.length < cap / 8; p ^= 1) data.push(p ? 0x11 : 0xec);
    const ecn = BLOCKS[v][0], blocks = []; let at = 0;
    for (const [n, k] of BLOCKS[v].slice(1)) for (let i = 0; i < n; i++) { const d = data.slice(at, at + k); at += k; blocks.push({ d, e: rsRemainder(d, ecn) }); }
    const out = [], maxK = Math.max(...blocks.map((b) => b.d.length));
    for (let i = 0; i < maxK; i++) blocks.forEach((b) => { if (i < b.d.length) out.push(b.d[i]); });
    for (let i = 0; i < ecn; i++) blocks.forEach((b) => out.push(b.e[i]));
    return out;
  }

  /** 15 format bits for level M (bits 00) and this mask: BCH(15,5), then the fixed XOR mask. */
  function formatBits(mask) { const d = mask; let r = d; for (let i = 0; i < 10; i++) r = (r << 1) ^ ((r >>> 9) * 0x537); return ((d << 10) | r) ^ 0x5412; }
  function versionBits(v) { let r = v; for (let i = 0; i < 12; i++) r = (r << 1) ^ ((r >>> 11) * 0x1f25); return (v << 12) | r; }

  /** Everything but the data: finders, timing, alignment, dark module; and which cells those are (fn). */
  function base(v) {
    const n = 17 + 4 * v, m = [], fn = [];
    for (let i = 0; i < n; i++) { m.push(new Array(n).fill(false)); fn.push(new Array(n).fill(false)); }
    const set = (r, c, d) => { m[r][c] = d; fn[r][c] = true; };
    for (let i = 0; i < n; i++) { set(6, i, i % 2 === 0); set(i, 6, i % 2 === 0); }
    for (const [fr, fc] of [[3, 3], [3, n - 4], [n - 4, 3]]) {
      for (let dr = -4; dr <= 4; dr++) for (let dc = -4; dc <= 4; dc++) {
        const r = fr + dr, c = fc + dc, d = Math.max(Math.abs(dr), Math.abs(dc));
        if (r >= 0 && r < n && c >= 0 && c < n) set(r, c, d !== 2 && d !== 4);
      }
    }
    const al = ALIGN[v], last = al.length - 1;
    al.forEach((r, i) => al.forEach((c, j) => {
      if ((i === 0 && j === 0) || (i === 0 && j === last) || (i === last && j === 0)) return;   // the finder corners
      for (let dr = -2; dr <= 2; dr++) for (let dc = -2; dc <= 2; dc++) set(r + dr, c + dc, Math.max(Math.abs(dr), Math.abs(dc)) !== 1);
    }));
    placeFormat(m, fn, 0);   // reserves the cells; the real bits go in once the mask is chosen
    if (v >= 7) {
      const b = versionBits(v);
      for (let i = 0; i < 18; i++) { const d = ((b >>> i) & 1) === 1, a = n - 11 + (i % 3), c = Math.floor(i / 3); set(c, a, d); set(a, c, d); }
    }
    return { n, m, fn };
  }
  function placeFormat(m, fn, mask) {
    const n = m.length, b = formatBits(mask), bit = (i) => ((b >>> i) & 1) === 1;
    const set = (r, c, d) => { m[r][c] = d; fn[r][c] = true; };
    for (let i = 0; i <= 5; i++) set(i, 8, bit(i));
    set(7, 8, bit(6)); set(8, 8, bit(7)); set(8, 7, bit(8));
    for (let i = 9; i < 15; i++) set(8, 14 - i, bit(i));
    for (let i = 0; i < 8; i++) set(8, n - 1 - i, bit(i));
    for (let i = 8; i < 15; i++) set(n - 15 + i, 8, bit(i));
    set(n - 8, 8, true);   // the dark module
  }
  /** The data cells in reading order: two columns at a time from the right, up then down, skipping the vertical timing column. */
  function dataCells(n, fn) {
    const out = [];
    for (let right = n - 1; right >= 1; right -= 2) {
      if (right === 6) right = 5;
      const up = ((right + 1) & 2) === 0;
      for (let k = 0; k < n; k++) for (let j = 0; j < 2; j++) { const c = right - j, r = up ? n - 1 - k : k; if (!fn[r][c]) out.push([r, c]); }
    }
    return out;
  }
  function penalty(m) {
    const n = m.length; let p = 0, dark = 0;
    const line = (get) => {
      for (let i = 0; i < n; i++) {
        let run = 1;
        for (let j = 1; j <= n; j++) {
          if (j < n && get(i, j) === get(i, j - 1)) run++;
          else { if (run >= 5) p += run - 2; run = 1; }
        }
        for (let j = 0; j + 11 <= n; j++) {
          const s = Array.from({ length: 11 }, (_, k) => (get(i, j + k) ? 1 : 0)).join('');
          if (s === '10111010000' || s === '00001011101') p += 40;
        }
      }
    };
    line((i, j) => m[i][j]); line((i, j) => m[j][i]);
    for (let r = 0; r < n; r++) for (let c = 0; c < n; c++) {
      if (m[r][c]) dark++;
      if (r < n - 1 && c < n - 1 && m[r][c] === m[r + 1][c] && m[r][c] === m[r][c + 1] && m[r][c] === m[r + 1][c + 1]) p += 3;
    }
    return p + 10 * Math.floor(Math.abs(dark * 100 / (n * n) - 50) / 5);
  }

  /** The QR code for text: { version, mask, size, modules } with modules[row][col] true for dark. opts.mask forces a mask (0 to 7). */
  function qrMatrix(text, opts) {
    const bytes = Array.from(new TextEncoder().encode(String(text)));
    let v = 1;
    while (v <= 10 && 4 + (v < 10 ? 8 : 16) + bytes.length * 8 > dataCap(v) * 8) v++;
    if (v > 10) throw new Error('Too long for a QR code (' + bytes.length + ' bytes, at most 213)');
    const cw = codewords(bytes, v), { n, m, fn } = base(v), cells = dataCells(n, fn);
    cells.forEach(([r, c], i) => { m[r][c] = i < cw.length * 8 ? ((cw[i >>> 3] >>> (7 - (i & 7))) & 1) === 1 : false; });
    const apply = (mask) => {
      const t = m.map((row) => row.slice()), f = fn.map((row) => row.slice());
      for (const [r, c] of cells) if (MASKS[mask](r, c)) t[r][c] = !t[r][c];
      placeFormat(t, f, mask);
      return t;
    };
    let best = opts && opts.mask != null ? opts.mask : -1, mods = null;
    if (best >= 0) mods = apply(best);
    else { let low = Infinity; for (let k = 0; k < 8; k++) { const t = apply(k), s = penalty(t); if (s < low) { low = s; best = k; mods = t; } } }
    return { version: v, mask: best, size: n, modules: mods };
  }

  /** An SVG of the QR code, with a quiet zone of `border` modules (4 by the standard). */
  function qrSVG(text, opts) {
    const o = opts || {}, q = qrMatrix(text), b = o.border == null ? 4 : o.border, w = q.size + 2 * b;
    let d = '';
    q.modules.forEach((row, r) => row.forEach((on, c) => { if (on) d += 'M' + (c + b) + ' ' + (r + b) + 'h1v1h-1z'; }));
    return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ' + w + ' ' + w + '" shape-rendering="crispEdges"' + (o.size ? ' width="' + o.size + '" height="' + o.size + '"' : '') + ' role="img" aria-label="QR code">' +
      '<rect width="' + w + '" height="' + w + '" fill="' + (o.light || '#fff') + '"/><path d="' + d + '" fill="' + (o.dark || '#000') + '"/></svg>';
  }

  const api = { qrMatrix, qrSVG, _rsRemainder: rsRemainder, _formatBits: formatBits, _dataCells: dataCells, _base: base, _masks: MASKS };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else { globalThis.qrMatrix = qrMatrix; globalThis.qrSVG = qrSVG; }
})();
