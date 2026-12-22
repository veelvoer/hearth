// The QR code maker of the desktop app (renderer/qr.js): exact matches with reference codes made by libqrencode 4.1.1
// (qrencode -l M -8 -m 0), the fixed patterns, and a small decoder that reads every code back. Run: node desktop/test/qr.test.js
const { qrMatrix, qrSVG, _rsRemainder, _formatBits, _dataCells, _base, _masks } = require('../renderer/qr.js');
let pass = 0, fail = 0;
const ok = (cond, what) => { if (cond) pass++; else { fail++; console.log('FAIL', what); } };
const toRows = (m) => m.map((r) => r.map((d) => (d ? '#' : '.')).join(''));

// reference codes from libqrencode; the mask is read from their format bits, so the comparison does not depend on how each picks a mask
const REF = {
  "HELLO": [
      '#######.#..#..#######',
      '#.....#.####..#.....#',
      '#.###.#...#.#.#.###.#',
      '#.###.#.#.#.#.#.###.#',
      '#.###.#....#..#.###.#',
      '#.....#....##.#.....#',
      '#######.#.#.#.#######',
      '........#..##........',
      '#.##.###.#.##.#..#.##',
      '.##.##.#.######..##..',
      '#...#.#..#.#.......##',
      '#.##...#...#..####.#.',
      '.#.######...#..#..#.#',
      '........####..#...#.#',
      '#######.#..##..#.....',
      '#.....#.#.#....#####.',
      '#.###.#.....######.##',
      '#.###.#.#.##..#.####.',
      '#.###.#.##..#.##..#..',
      '#.....#...#..#.##...#',
      '#######.#.#..#.#.....',
  ],
  "hearth://pair?url=http%3A%2F%2F192.168.1.23%3A47601&code=123456&name=xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx": [
      '#######..#.#.#..###..#.#######..#.#.....#.#######',
      '#.....#..#.##.#######.#.#...#.####.#..###.#.....#',
      '#.###.#.###..#.#.##..##.##..#.####.#...##.#.###.#',
      '#.###.#.#....#..###..#.#..#...##.#####.#..#.###.#',
      '#.###.#.###.#..#..##########..#.....##....#.###.#',
      '#.....#.#.###..#..#.#.#...###...###...#...#.....#',
      '#######.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#######',
      '........#....#.#.####.#...###.###.#..#.#.........',
      '#.#####...##.#....###.#####..#....#####.#.#####..',
      '##.###.####.#...#..#.##....##.#.#..#.....##..###.',
      '##...####.##.#....#..#.#..#.##...##.####.#..##..#',
      '##..#...#....#.####.#..#...#...#####..###..##....',
      '.....#####...#..#..#..####....##.#.##...#.##..##.',
      '.##..#.#.#.#.##..#...#..##.####....###....#..##..',
      '#..#..#..#.##..#####......##.#.#..######.#..##.##',
      '#..#.#..##.....#.#...#.#..#...##.#..#.#####.#...#',
      '..#.#.##......###.###..##..#.##.....#...###...#..',
      '#...#...#...#.#.#..#.#####....##.#..##.#..###..#.',
      '#.#..##....#..#..#.....#.###.##......###.#.....##',
      '#......##..#..###.#.##.#....#####.##........#...#',
      '#.#####.##..####...##.#.##...###.#.###..#.##.##..',
      '.....#.#.##.##..#..#.##....#..#..#..##...##..#.#.',
      '#.#.#####..#.#...##..#########..#.#...#.#####..##',
      '..#.#...#..###.###..###...#######....#..#...##..#',
      '..#.#.#.##.##..#..#####.#.#...#..#.##.#.#.#.###..',
      '....#...#.#.#.....#...#...###.##........#...###..',
      '.##.#####..###.#.###..#####..#...######.######..#',
      '#..#...####.#....#....####..#..#####..#.##.#....#',
      '###..###########.....#.###.#..##.#.##..#...##.#..',
      '###.##...#.####.##.###..##...##....#.#.#..##.##..',
      '#..##.####.#..##....#.###....#.#..##.##.###..#.##',
      '.##.#..#.###.###.####.#.####.#....##..#.##..#..##',
      '.#.####..##....###.##.##.##.#..######..#...##.#.#',
      '#.####..#.#.##.###.#...###.###..#.#.##.#...#.#.#.',
      '#.#####.#.##.#....#..##.##..#.####...##.#.#....##',
      '..#.#..#.#..#.##.##.##....#.#.###.##..#.....#...#',
      '##.#.######.##..#####..#..#..#.#...###.##.###.#..',
      '.#.###..#.##.#..#.##.#..#..#.##.....##.#.#....##.',
      '.#...###..###..#.......###.##.#.###..###.##.#####',
      '.###......#.##...##.#..##########.........#..#..#',
      '###...##.##...##.###########.##.....#..######.#..',
      '........#...#.####...##...###.##.#.##...#...####.',
      '#######.....##..#.#.###.#.#..#.##.#.###.#.#.##..#',
      '#.....#.####.#..#..####...###..#####..#.#...#....',
      '#.###.#.##.....##..#..######..##.#..#...#####.###',
      '#.###.#.#.....###.#...#.###..##......#..#..####.#',
      '#.###.#.##..#..##.##.####.##.#..#.#.###...##.#...',
      '#.....#.....####.##..#...##...##.#.#..##.##.#...#',
      '#######.#.#.#...#..##...#..#.##....##..###....###',
  ],
};

/** Reads a code back: format bits (checked against the BCH code), unmask, codewords in order, de-interleave, check the error correction, parse byte mode. */
const BLOCKS = [null, [10, [1, 16]], [16, [1, 28]], [26, [1, 44]], [18, [2, 32]], [24, [2, 43]], [16, [4, 27]], [18, [4, 31]], [22, [2, 38], [2, 39]], [22, [3, 36], [2, 37]], [26, [4, 43], [1, 44]]];
function decode(m) {
  const n = m.length, v = (n - 17) / 4;
  const pos = [[8, 0], [8, 1], [8, 2], [8, 3], [8, 4], [8, 5], [8, 7], [8, 8], [7, 8], [5, 8], [4, 8], [3, 8], [2, 8], [1, 8], [0, 8]];
  let fb = 0; pos.forEach(([r, c], i) => { if (m[r][c]) fb |= 1 << (14 - i); });
  let fb2 = 0; for (let i = 0; i < 8; i++) if (m[8][n - 1 - i]) fb2 |= 1 << i;
  for (let i = 8; i < 15; i++) if (m[n - 15 + i][8]) fb2 |= 1 << i;
  if (fb !== fb2) throw new Error('the two copies of the format bits differ');
  const raw = fb ^ 0x5412;
  if (raw >> 13 !== 0) throw new Error('not level M');
  const mask = (raw >> 10) & 7;
  if (_formatBits(mask) !== fb) throw new Error('format bits fail their BCH check');
  const { fn } = _base(v), cells = _dataCells(n, fn);
  const bits = cells.map(([r, c]) => (m[r][c] !== _masks[mask](r, c) ? 1 : 0));
  const total = BLOCKS[v].slice(1).reduce((s, [k, d]) => s + k * (d + BLOCKS[v][0]), 0), cw = [];
  for (let i = 0; i < total; i++) cw.push(bits.slice(i * 8, i * 8 + 8).reduce((a, b) => (a << 1) | b, 0));
  const ecn = BLOCKS[v][0], blocks = [];
  for (const [k, d] of BLOCKS[v].slice(1)) for (let i = 0; i < k; i++) blocks.push({ d: [], e: [], len: d });
  let at = 0; const maxD = Math.max(...blocks.map((b) => b.len));
  for (let i = 0; i < maxD; i++) blocks.forEach((b) => { if (i < b.len) b.d.push(cw[at++]); });
  for (let i = 0; i < ecn; i++) blocks.forEach((b) => b.e.push(cw[at++]));
  blocks.forEach((b, i) => { if (_rsRemainder(b.d, ecn).join() !== b.e.join()) throw new Error('error correction of block ' + i + ' does not match'); });
  const data = blocks.flatMap((b) => b.d), db = data.flatMap((x) => Array.from({ length: 8 }, (_, i) => (x >> (7 - i)) & 1));
  const read = (p, l) => db.slice(p, p + l).reduce((a, b) => (a << 1) | b, 0);
  if (read(0, 4) !== 4) throw new Error('not byte mode');
  const cl = v < 10 ? 8 : 16, len = read(4, cl), out = [];
  for (let i = 0; i < len; i++) out.push(read(4 + cl + i * 8, 8));
  return { text: new TextDecoder().decode(Uint8Array.from(out)), mask, version: v };
}

// 1. exact matches with libqrencode
for (const [text, rows] of Object.entries(REF)) {
  const ref = rows.map((r) => [...r].map((ch) => ch === '#'));
  const d = decode(ref);
  ok(d.text === text, 'the decoder reads the reference code for ' + JSON.stringify(text.slice(0, 24)));
  const mine = qrMatrix(text, { mask: d.mask });
  ok(mine.size === rows.length, 'size ' + mine.size + ' = ' + rows.length + ' for ' + JSON.stringify(text.slice(0, 24)));
  const got = toRows(mine.modules), bad = got.filter((r, i) => r !== rows[i]).length;
  ok(bad === 0, 'module for module the same as libqrencode (version ' + mine.version + ', mask ' + d.mask + '): ' + bad + ' rows differ');
}

// 2. Reed-Solomon: a known block (ISO 18004 annex I, "01234567" at 1-M: 16 data codewords, 10 error correction codewords)
ok(_rsRemainder([0x10, 0x20, 0x0c, 0x56, 0x61, 0x80, 0xec, 0x11, 0xec, 0x11, 0xec, 0x11, 0xec, 0x11, 0xec, 0x11], 10).join() === [0xa5, 0x24, 0xd4, 0xc1, 0xed, 0x36, 0xc7, 0x87, 0x2c, 0x55].join(), 'error correction of the annex I example');
// format bits: level M mask 0 is 101010000010010 in the standard's table
ok(_formatBits(0) === 0b101010000010010, 'format bits for M, mask 0');

// 3. structure and round trip for every length, every version 1 to 10, every mask
const finder = ['#######', '#.....#', '#.###.#', '#.###.#', '#.###.#', '#.....#', '#######'];
const seenV = new Set();
for (let len = 0; len <= 213; len += (len < 30 ? 1 : 7)) {
  const text = Array.from({ length: len }, (_, i) => String.fromCharCode(33 + ((i * 7 + len) % 90))).join('') + (len % 3 === 0 && len < 200 ? 'é' : '');
  for (const mask of [undefined, len % 8]) {
    let q; try { q = qrMatrix(text, mask == null ? undefined : { mask }); } catch (e) { ok(false, 'length ' + len + ': ' + e.message); continue; }
    seenV.add(q.version);
    const n = q.size, m = q.modules, rows = toRows(m);
    const corners = [[0, 0], [0, n - 7], [n - 7, 0]].every(([r, c]) => finder.every((f, i) => rows[r + i].slice(c, c + 7) === f));
    const timing = Array.from({ length: n - 16 }, (_, i) => i + 8).every((i) => m[6][i] === (i % 2 === 0) && m[i][6] === (i % 2 === 0));
    let d; try { d = decode(m); } catch (e) { d = { text: 'ERR ' + e.message }; }
    if (!(corners && timing && m[n - 8][8] && d.text === text && (mask == null || d.mask === mask))) ok(false, `length ${len} mask ${mask}: finders ${corners}, timing ${timing}, dark module ${m[n - 8][8]}, read back ${JSON.stringify(d.text.slice(0, 30))}`);
    else pass++;
  }
}
ok([1, 2, 3, 4, 5, 6, 7, 8, 9, 10].every((v) => seenV.has(v)), 'all versions 1 to 10 were made: ' + [...seenV].sort((a, b) => a - b).join(','));
let threw = false; try { qrMatrix('x'.repeat(214)); } catch { threw = true; }
ok(threw, 'too long a text is refused instead of making a broken code');

// 4. the SVG
const svg = qrSVG('hearth://pair?url=http%3A%2F%2F10.0.0.2%3A47601&code=654321&name=pc', { size: 200 });
ok(/^<svg [^>]*viewBox="0 0 (\d+) \1"/.test(svg) && svg.includes('width="200"') && /<path d="M\d/.test(svg), 'the SVG has a square viewBox, a size and the dark modules');

console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
