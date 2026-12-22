'use strict';
/* Looks for a newer Hearth on GitHub and, on a server, replaces its own program files with the newer ones.
   Only ever talks to github.com/veelvoer/hearth. The new files are checked before they replace the old ones. */
const https = require('https');
const crypto = require('crypto');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');

const REPO = 'veelvoer/hearth';
const UA = 'Hearth-updater';

function get(url, { json = false, redirects = 5, ms = 20000 } = {}) {
  return new Promise((resolve, reject) => {
    const u = new URL(url);
    if (u.protocol !== 'https:' || !/(^|\.)(github\.com|githubusercontent\.com|api\.github\.com)$/.test(u.hostname)) return reject(new Error('refusing to fetch ' + u.hostname));
    const r = https.get(url, { headers: { 'User-Agent': UA, Accept: json ? 'application/vnd.github+json' : '*/*' }, timeout: ms }, (rs) => {
      if (rs.statusCode >= 300 && rs.statusCode < 400 && rs.headers.location && redirects > 0) { rs.resume(); return resolve(get(new URL(rs.headers.location, url).toString(), { json, redirects: redirects - 1, ms })); }
      if (rs.statusCode !== 200) { rs.resume(); return reject(new Error('GitHub said ' + rs.statusCode)); }
      if (!json) return resolve(rs);
      let b = ''; rs.on('data', (d) => { b += d; }); rs.on('end', () => { try { resolve(JSON.parse(b)); } catch (e) { reject(e); } });
    });
    r.on('error', reject); r.on('timeout', () => r.destroy(new Error('GitHub did not answer')));
  });
}
const readAll = async (rs) => { const c = []; for await (const d of rs) c.push(d); return Buffer.concat(c); };
const parse = (v) => String(v || '').replace(/^v/, '').split('.').map((n) => parseInt(n, 10) || 0);
const newer = (a, b) => { const x = parse(a), y = parse(b); for (let i = 0; i < 3; i++) { if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0); } return false; };

/** The newest release: { tag, version, notes, assets: [{ name, url, size }] } */
async function latest() {
  const r = await get(`https://api.github.com/repos/${REPO}/releases/latest`, { json: true });
  return { tag: r.tag_name, version: String(r.tag_name || '').replace(/^v/, ''), notes: String(r.body || '').slice(0, 1500), assets: (r.assets || []).map((a) => ({ name: a.name, url: a.browser_download_url, size: a.size, digest: a.digest || "" })) };
}

const run = (cmd, args, o = {}) => new Promise((resolve) => { const p = spawn(cmd, args, o); let out = ''; p.stdout && p.stdout.on('data', (d) => { out += d; }); p.stderr && p.stderr.on('data', (d) => { out += d; }); p.on('error', (e) => resolve({ ok: false, out: e.message })); p.on('close', (c) => resolve({ ok: c === 0, out })); });

/** Replaces the program files in relayDir with the ones of release `tag`. Returns the new version. The caller restarts the program. */
// The public half of the release signing key (ed25519). Releases sign their checksum files with the private half, which is not in this repository.
const UPDATE_KEY = 'dZTMd5saqTDjzPFdEvqco6AWIk70VZmD+BG5Q7WJzQQ=';
/** A release that carries a signature must match it; an older release without one is still taken (checksum only). */
async function checkSignature(data, sigUrl) {
  let sig; try { sig = await readAll(await get(sigUrl)); } catch (e) { if (/GitHub said 404/.test(String(e.message))) return false; throw e; }
  const key = crypto.createPublicKey({ key: Buffer.concat([Buffer.from('302a300506032b6570032100', 'hex'), Buffer.from(UPDATE_KEY, 'base64')]), format: 'der', type: 'spki' });
  if (!crypto.verify(null, data, key, sig)) throw new Error('the update is not signed by Hearth, so it was not installed');
  return true;
}

async function apply(tag, relayDir) {
  if (!/^v\d+\.\d+\.\d+$/.test(tag)) throw new Error('bad version');
  try { fs.accessSync(relayDir, fs.constants.W_OK); } catch { throw new Error('This installation cannot update itself. On the server run: hearth-server update'); }
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'hearth-update-'));
  try {
    // A release carries its program files with a checksum, and the files are only unpacked when they match it. Older releases do not: they are taken from the source archive of the tag.
    const rel = `https://github.com/${REPO}/releases/download/${tag}`;
    let bundle = null;
    try {
      const sumFile = await readAll(await get(rel + '/hearth-relay-js.sha256'));
      await checkSignature(sumFile, rel + '/hearth-relay-js.sha256.sig');
      const sum = sumFile.toString().trim().split(/\s+/)[0];
      if (!/^[0-9a-f]{64}$/.test(sum)) throw new Error('the checksum of the update is not readable');
      const data = await readAll(await get(rel + '/hearth-relay-js.tar.gz', { ms: 60000 }));
      if (crypto.createHash('sha256').update(data).digest('hex') !== sum) throw new Error('the update does not match its checksum, so it was not installed');
      bundle = data;
    } catch (e) { if (!/GitHub said 404/.test(String(e.message))) throw e; }
    const tar = bundle
      ? spawn('tar', ['-xz', '-C', tmp, '--wildcards', 'desktop/relay/*.js', 'server/hearth-server.js'])
      : spawn('tar', ['-xz', '-C', tmp, '--strip-components=1', '--wildcards', '*/desktop/relay/*.js', '*/server/hearth-server.js']);
    let err = ''; tar.stderr.on('data', (d) => { err += d; });
    if (bundle) tar.stdin.end(bundle); else (await get(`https://github.com/${REPO}/archive/${tag}.tar.gz`, { ms: 60000 })).pipe(tar.stdin);
    const code = await new Promise((res) => tar.on('close', res));
    if (code !== 0) throw new Error('could not unpack the update: ' + err.trim().slice(0, 120));
    const src = path.join(tmp, 'desktop', 'relay');
    const files = fs.readdirSync(src).filter((f) => f.endsWith('.js') && f !== 'embedded.js');
    for (const need of ['server.js', 'standalone.js', 'version.js', 'selfupdate.js']) if (!files.includes(need)) throw new Error('the update is incomplete (' + need + ' is missing)');
    const want = tag.replace(/^v/, '');
    if (require(path.join(src, 'version.js')) !== want) throw new Error('the update says it is another version than ' + want);
    for (const f of files) { const c = await run(process.execPath, ['--check', path.join(src, f)]); if (!c.ok) throw new Error('the update did not pass a check (' + f + ')'); }
    fs.rmSync(path.join(relayDir, '.prev'), { recursive: true, force: true });   // no copy of the old version is kept: every version is on GitHub, and a full disk must never block an update
    for (const f of files) { const t = path.join(relayDir, f + '.new'); fs.copyFileSync(path.join(src, f), t); fs.renameSync(t, path.join(relayDir, f)); }
    const inst = path.join(tmp, 'server', 'hearth-server.js'), instDest = path.join(relayDir, '..', 'installer', 'hearth-server.js');
    try { if (fs.existsSync(inst) && fs.existsSync(path.dirname(instDest))) fs.copyFileSync(inst, instDest); } catch { /* the installer is optional */ }
    try { const f = require(path.join(relayDir, 'front.js')); const r = await f.install(tag, relayDir); if (r !== 'installed') { try { fs.rmSync(path.join(relayDir, 'hearth-relay'), { force: true }); } catch { /* none */ } } } catch { /* the fast part is optional */ }   // an older one would not match this version and is ignored anyway
    return want;
  } finally { fs.rmSync(tmp, { recursive: true, force: true }); }
}
module.exports = { latest, apply, newer, get };
