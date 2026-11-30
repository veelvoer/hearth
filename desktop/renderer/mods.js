'use strict';
/* Mods: small add-ons, one `.hearthmod` file each (CSS and/or JavaScript). They live on this computer, next to the Hearth relay.
   This file does three things: loads the enabled mods into the page, draws Settings → Mods (switch on/off, export, import,
   delete) and the mod AI: a chat that writes mod files for you. Its chats never show up in the list of chats. */
const MODS = { sel: new Set(), selecting: false, sig: '', list: [], problems: [], mid: null, js: {}, css: new Set(), at: 0, ai: { sid: localStorage.getItem('cm.modChat') || '', log: [], busy: false, status: '' } };

const modMachine = async () => { try { const ms = await cm.machines(); return ms.find((m) => m.local) || null; } catch { return null; } };

function modStyle(id, css) {
  let el = document.getElementById('mod-css-' + id);
  if (!css) { if (el) el.remove(); MODS.css.delete(id); return; }
  if (!el) { el = document.createElement('style'); el.id = 'mod-css-' + id; document.head.append(el); }
  if (el.textContent !== css) el.textContent = css;
  MODS.css.add(id);
}
const modHash = (s) => { let x = 5381; for (let i = 0; i < s.length; i++) x = ((x << 5) + x + s.charCodeAt(i)) | 0; return String(x); };

/** Runs a mod's JavaScript once. A blob script is what the page's security policy allows; an error in a mod never stops the app. */
function modRun(m) {
  const code = `try {\n${m.js}\n} catch (e) { console.error('Hearth mod ${m.id}:', e); }`;
  const url = URL.createObjectURL(new Blob([code], { type: 'text/javascript' }));
  const s = document.createElement('script'); s.src = url; s.dataset.mod = m.id; s.onload = s.onerror = () => { URL.revokeObjectURL(url); };
  document.head.append(s);
}

/** Brings the page in line with the mod files: CSS at once, JavaScript after a reload (what a mod's script did cannot be undone). */
async function loadMods(first) {
  const m = await modMachine(); if (!m) return;
  let r; try { r = await cm.relay(m.id, 'GET', '/mods?full=1'); } catch { return; }   // an older relay has no mods
  MODS.mid = m.id; MODS.list = r.mods || []; MODS.problems = r.problems || []; MODS.at = Date.now();
  const on = MODS.list.filter((x) => x.enabled);
  for (const id of [...MODS.css]) if (!on.some((x) => x.id === id && x.css)) modStyle(id, '');
  on.forEach((x) => modStyle(x.id, x.css));
  const want = {}; on.filter((x) => x.js).forEach((x) => { want[x.id] = modHash(x.js); });
  if (first) { for (const x of on) if (x.js) { MODS.js[x.id] = want[x.id]; modRun(x); } }
  else if (JSON.stringify(want) !== JSON.stringify(MODS.js)) {
    const sig = JSON.stringify(want);
    if (sessionStorage.getItem('cm.modReload') === sig) return;   // already reloaded for exactly this: never a reload loop
    sessionStorage.setItem('cm.modReload', sig); toast('Mods changed. Reloading the page…'); setTimeout(() => location.reload(), 900);
  }
  // redraw the card only when the mods really changed, and never while you are typing in it (that took the cursor away)
  const sig = JSON.stringify(MODS.list.map((x) => [x.id, x.version, x.enabled, x.name])) + JSON.stringify(MODS.problems);
  const typing = MODS.cardEl && MODS.cardEl.contains(document.activeElement) && /^(TEXTAREA|INPUT)$/.test(document.activeElement.tagName);
  if (sig !== MODS.sig && !typing && typeof tab !== 'undefined' && tab === 'settings' && MODS.cardEl && MODS.cardEl.isConnected) { MODS.sig = sig; drawModsCard(); }
}
window.addEventListener('load', () => { loadMods(true); setInterval(() => loadMods(false), 5000); });
window.addEventListener('hearth-shown', () => loadMods(false));

// ───────── Settings → Mods ─────────
const modsRelay = (method, path, body) => cm.relay(MODS.mid, method, path, body);

async function modExport(mod) {
  let t; try { t = (await modsRelay('GET', '/mods/' + encodeURIComponent(mod.id))).text; } catch (e) { toast(clean(e)); return; }
  try { const a = document.createElement('a'); a.href = URL.createObjectURL(new Blob([t], { type: 'text/plain' })); a.download = mod.id + '.hearthmod'; document.body.append(a); a.click(); setTimeout(() => { URL.revokeObjectURL(a.href); a.remove(); }, 4000); } catch { /* the copy below still works */ }
  try { if (cm.copy) cm.copy(t); else await navigator.clipboard.writeText(t); toast(mod.id + '.hearthmod saved, and its text copied: send either to a friend.'); } catch { toast(mod.id + '.hearthmod saved.'); }
}

/** Edit a mod's file by hand, or hand the change to the mod maker. */
async function modEdit(mod) {
  let t; try { t = (await modsRelay('GET', '/mods/' + encodeURIComponent(mod.id))).text; } catch (e) { toast(clean(e)); return; }
  const ta = h('textarea', { spellcheck: false, style: 'width:100%;box-sizing:border-box;height:46vh;font:12.5px/1.5 ui-monospace,Menlo,Consolas,monospace;white-space:pre;tab-size:2' }); ta.value = t;
  const err = h('div', { class: 'small err' });
  const close = () => over.remove();
  const save = async () => {
    err.textContent = '';
    const v = ta.value; if (!/^id:\s*/m.test(v)) { err.textContent = 'Keep the header with the id line.'; return; }
    try { await modsRelay('POST', '/mods', { id: mod.id, save: v }); toast('Saved. CSS changes show at once; code reloads the page.'); close(); await loadMods(false); drawModsCard(); } catch (e) { err.textContent = clean(e); }
  };
  const ask = h('input', { placeholder: 'Or tell the mod maker what to change…', style: 'flex:1' });
  const askGo = () => { const v = ask.value.trim(); if (!v) return; close(); const box = MODS.cardEl && MODS.cardEl.querySelector('textarea'); if (box) { box.value = 'Change the mod “' + mod.name + '” (' + mod.id + '.hearthmod): ' + v; box.scrollIntoView({ block: 'center' }); box.focus(); } };
  ask.onkeydown = (e) => { if (e.key === 'Enter') askGo(); };
  ta.onkeydown = (e) => { if ((e.ctrlKey || e.metaKey) && e.key === 's') { e.preventDefault(); save(); } if (e.key === 'Tab') { e.preventDefault(); const p = ta.selectionStart; ta.setRangeText('  ', p, ta.selectionEnd, 'end'); } };
  const over = h('div', { class: 'overlay', onclick: (e) => { if (e.target === over) close(); } },
    h('div', { class: 'card', role: 'dialog', 'aria-label': 'Edit ' + mod.name, style: 'width:min(820px,94vw);display:flex;flex-direction:column;gap:10px' },
      h('div', { class: 'row' }, h('h3', { class: 'grow', style: 'margin:0' }, 'Edit “' + mod.name + '”'), h('span', { class: 'small muted' }, mod.id + '.hearthmod')),
      ta, err,
      h('div', { class: 'row' }, ask, h('button', { class: 'ghost sm', onclick: askGo }, 'Ask the AI')),
      h('div', { class: 'row', style: 'justify-content:flex-end;gap:8px' }, h('button', { class: 'ghost', onclick: close }, 'Cancel'), h('button', { class: 'primary', onclick: save }, 'Save'))));
  document.body.append(over); ta.focus();
}

async function modImport(text) {
  let mod; try {
    const head = /^---\n([\s\S]*?)\n---/.exec(String(text).replace(/\r\n/g, '\n')); if (!head) throw new Error('This is not a mod file.');
    const f = (k) => ((new RegExp('^' + k + ':\\s*(.*)$', 'm')).exec(head[1]) || [])[1] || '';
    mod = { name: f('name') || f('id'), description: f('description'), author: f('author'), js: /=== js ===/.test(text) };
  } catch (e) { toast(clean(e)); return; }
  const ok = confirm(`Add the mod “${mod.name}”?\n\n${mod.description || ''}${mod.author ? '\nBy ' + mod.author : ''}\n\n${mod.js ? 'It contains code that runs inside Hearth, with the same access as Hearth itself. ' : ''}Only add mods from people you trust. It is added switched off: you switch it on yourself.`);
  if (!ok) return;
  try { await modsRelay('POST', '/mods', { import: text }); toast('Added, switched off. Switch it on when you are ready.'); await loadMods(false); drawModsCard(); } catch (e) { toast(clean(e)); }
}

function modsAiPanel() {
  const ai = MODS.ai;
  const log = h('div', { class: 'modlog stack', style: 'gap:8px;max-height:260px;overflow:auto' });
  const draw = () => {
    log.innerHTML = '';
    if (!ai.log.length) log.append(h('div', { class: 'small muted' }, 'Tell the AI what to change: “make the chat text bigger”, “add a clock to Home”, “hide the beta tab”. It writes a mod, you can switch it off any time.'));
    ai.log.forEach((m) => log.append(h('div', { class: m.role === 'user' ? 'modmsg you' : 'modmsg' }, m.text)));
    if (ai.busy) log.append(h('div', { class: 'small muted' }, ai.status || 'Working…'));
    log.scrollTop = log.scrollHeight;
  };
  const ta = h('textarea', { rows: 2, placeholder: 'What should the app do differently?', style: 'width:100%;box-sizing:border-box' });
  const send = async () => {
    const text = ta.value.trim(); if (!text || ai.busy || !MODS.mid) return;
    ta.value = ''; ai.log.push({ role: 'user', text }); ai.busy = true; ai.status = 'Working…'; draw();
    const sid = 'mod' + Math.random().toString(36).slice(2); let reply = '';
    const handler = (ev) => {
      if (ev.t === 'session' && ev.id) { ai.sid = ev.id; localStorage.setItem('cm.modChat', ai.sid); }
      else if (ev.t === 'delta') { reply += ev.text; ai.status = 'Writing…'; }
      else if (ev.t === 'tool') ai.status = /Write|Edit/.test(ev.name || '') ? 'Writing the mod…' : 'Looking at the app…';
      else if (ev.t === 'done' && ev.error && ev.text) reply = ev.text;
      else if (ev.t === 'fail') { reply = ev.text || 'It did not go through.'; }
      else if (ev.t === 'end') { delete chatHandlers[sid]; ai.busy = false; if (reply.trim()) ai.log.push({ role: 'assistant', text: reply.trim() }); loadMods(false); draw(); return; }
      draw();
    };
    chatHandlers[sid] = handler;
    cm.send(MODS.mid, ai.sid || null, text, 'acceptEdits', false, sid, ai.sid ? {} : { kind: 'mod' }).catch((e) => { delete chatHandlers[sid]; ai.busy = false; ai.log.push({ role: 'assistant', text: clean(e) }); draw(); });
  };
  ta.onkeydown = (e) => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); send(); } };
  draw();
  return h('div', { class: 'stack', style: 'gap:8px' }, h('div', { class: 'row' }, h('b', { class: 'grow' }, 'Mod maker (AI)'),
    ai.sid ? h('button', { class: 'ghost sm', title: 'Forget this conversation and start a new one', onclick: () => { ai.sid = ''; ai.log = []; localStorage.removeItem('cm.modChat'); drawModsCard(); } }, 'New conversation') : null),
    log, ta, h('div', { class: 'row' }, h('span', { class: 'small muted grow' }, 'Its chats stay out of your chat list. It uses your Claude like any chat.'), h('button', { class: 'primary sm', onclick: send }, 'Send')));
}

function drawModsCard() {
  const card = MODS.cardEl; if (!card) return;
  const keep = card.querySelector('textarea') ? card.querySelector('textarea').value : '';
  const hadFocus = card.querySelector('textarea') === document.activeElement;
  card.innerHTML = '';
  card.append(ch('sparkle', 'Mods', 'Mods change how Hearth looks or works. Each one is a single .hearthmod file you can share. They run on this computer only.'));
  if (!MODS.mid) { card.append(h('div', { class: 'small muted' }, 'Mods need the Hearth relay of this computer.')); return; }
  MODS.sel = new Set([...MODS.sel].filter((id) => MODS.list.some((m) => m.id === id)));
  const picked = MODS.list.filter((m) => MODS.sel.has(m.id));
  const bulk = async (what) => {
    try {
      if (what === 'delete') { if (!confirm('Delete ' + picked.length + ' mod' + (picked.length === 1 ? '' : 's') + '? Export them first if you want to keep them.')) return; for (const m of picked) await modsRelay('POST', '/mods', { id: m.id, delete: true }); MODS.sel.clear(); toast('Deleted.'); }
      else if (what === 'export') { const texts = []; for (const m of picked) texts.push((await modsRelay('GET', '/mods/' + encodeURIComponent(m.id))).text); const t = texts.join('\n\n'); const a = document.createElement('a'); a.href = URL.createObjectURL(new Blob([t], { type: 'text/plain' })); a.download = picked.length === 1 ? picked[0].id + '.hearthmod' : 'mods.hearthmod.txt'; document.body.append(a); a.click(); setTimeout(() => { URL.revokeObjectURL(a.href); a.remove(); }, 4000); try { if (cm.copy) cm.copy(t); else await navigator.clipboard.writeText(t); } catch { /* saved anyway */ } toast(picked.length + ' mod' + (picked.length === 1 ? '' : 's') + ' saved and copied.'); return; }
      else for (const m of picked) await modsRelay('POST', '/mods', { id: m.id, enabled: what === 'on' });
      await loadMods(false); drawModsCard();
    } catch (e) { toast(clean(e)); }
  };
  if (MODS.list.length > 1 || MODS.selecting) card.append(h('div', { class: 'row wrap' },
    h('button', { class: 'ghost sm' + (MODS.selecting ? ' on' : ''), onclick: () => { MODS.selecting = !MODS.selecting; if (!MODS.selecting) MODS.sel.clear(); drawModsCard(); } }, MODS.selecting ? 'Done selecting' : 'Select'),
    ...(MODS.selecting ? [h('button', { class: 'ghost sm', onclick: () => { if (picked.length === MODS.list.length) MODS.sel.clear(); else MODS.list.forEach((m) => MODS.sel.add(m.id)); drawModsCard(); } }, picked.length === MODS.list.length ? 'Select none' : 'Select all'),
      h('span', { class: 'small muted grow' }, picked.length + ' selected'),
      ...[['on', 'Switch on'], ['off', 'Switch off'], ['export', 'Export'], ['delete', 'Delete']].map(([k, l]) => h('button', { class: 'ghost sm', disabled: !picked.length, onclick: () => bulk(k) }, l))] : [])));
  const rows = MODS.list.map((m) => h('div', { class: 'row', style: 'align-items:flex-start;gap:10px' },
    MODS.selecting ? h('input', { type: 'checkbox', checked: MODS.sel.has(m.id), 'aria-label': 'Select ' + m.name, style: 'margin-top:4px', onchange: (e) => { if (e.target.checked) MODS.sel.add(m.id); else MODS.sel.delete(m.id); drawModsCard(); } }) : null,
    h('div', { class: 'grow', style: 'min-width:0' }, h('div', {}, h('b', {}, m.name), h('span', { class: 'small muted' }, ' v' + m.version + (m.author ? ' · ' + m.author : '') + (m.hasJs ? ' · code' : ' · look only'))), m.description ? h('div', { class: 'small muted' }, m.description) : null),
    toggle(!!m.enabled, async () => { try { await modsRelay('POST', '/mods', { id: m.id, enabled: !m.enabled }); await loadMods(false); drawModsCard(); } catch (e) { toast(clean(e)); } }),
    h('button', { class: 'ghost sm', title: 'Change the mod: edit its file, or tell the mod maker what to change', onclick: () => modEdit(m) }, 'Edit'),
    h('button', { class: 'ghost sm', title: 'Save it as a file (and copy it) to share', onclick: () => modExport(m) }, 'Export'),
    h('button', { class: 'ghost sm', onclick: async () => { if (!confirm('Delete the mod “' + m.name + '”? Export it first if you want to keep it.')) return; try { await modsRelay('POST', '/mods', { id: m.id, delete: true }); await loadMods(false); drawModsCard(); toast('Deleted.'); } catch (e) { toast(clean(e)); } } }, 'Delete')));
  card.append(rows.length ? h('div', { class: 'stack', style: 'gap:10px' }, ...rows) : h('div', { class: 'small muted' }, 'No mods yet. Ask the mod maker below, or add one from a friend.'));
  MODS.problems.forEach((p) => card.append(h('div', { class: 'small err' }, p.file + ': ' + p.error)));
  const file = h('input', { type: 'file', accept: '.hearthmod,.txt', hidden: true, onchange: async (e) => { const f = e.target.files[0]; if (f) modImport(await f.text()); e.target.value = ''; } });
  card.append(h('div', { class: 'row wrap' }, h('button', { class: 'ghost sm', onclick: () => file.click() }, 'Add a mod file…'),
    h('button', { class: 'ghost sm', onclick: async () => { const t = await askText('Add a mod', 'Paste the text of a .hearthmod file.', { placeholder: '---\nid: …', ok: 'Continue' }); if (t && t.trim()) modImport(t); } }, 'Paste a mod'), file));
  card.append(h('hr', { style: 'border:0;border-top:1px solid var(--line);margin:6px 0' }), modsAiPanel());
  const ta = card.querySelector('textarea'); if (ta && keep) ta.value = keep; if (ta && hadFocus) { ta.focus(); ta.setSelectionRange(ta.value.length, ta.value.length); }
}

function modsCard() {
  MODS.cardEl = h('div', { class: 'card stack' });
  MODS.cardEl.append(ch('sparkle', 'Mods', 'Mods change how Hearth looks or works.'), h('div', { class: 'small muted' }, 'Loading…'));
  loadMods(false).then(drawModsCard);
  return MODS.cardEl;
}
