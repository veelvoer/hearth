'use strict';
/* Chats: Claude Code sessions as a chat app. Projects on the left, conversation on the right. */
/** Mode, model and effort belong to a chat and are remembered (also after a restart). The last choice is the start of the next new chat. */
const chatPrefs = () => { try { return JSON.parse(localStorage.getItem('cm.chatprefs') || '{}'); } catch { return {}; } };
function loadChatPrefs(id) { const all = chatPrefs(), p = (id && all[id]) || all._ || {}; SS.mode = p.mode || 'acceptEdits'; SS.model = p.model || ''; SS.effort = p.effort || ''; }
/** Tells the server what you picked for this chat, so your phone and watch run it the same way. */
function pushRunPrefs(s) { if (s && s.id && !isGuestMid(s.mid)) cm.relay(s.mid, 'POST', `/sessions/${s.id}/prefs`, { mode: SS.mode, model: SS.model, effort: SS.effort }).catch(() => {}); }
function saveChatPrefs(id) { const all = chatPrefs(), p = { mode: SS.mode, model: SS.model, effort: SS.effort }; all._ = id && p.effort === 'ultracode' ? { ...p, effort: 'xhigh' } : p; if (id) all[id] = p; const keys = Object.keys(all).filter((k) => k !== '_'); if (keys.length > 300) for (const k of keys.slice(0, keys.length - 300)) delete all[k]; try { localStorage.setItem('cm.chatprefs', JSON.stringify(all)); } catch { /* full */ } }
const SS = { machines: [], mid: null, live: {}, list: [], err: null, sel: null, msgs: [], parts: [], sending: false, mode: 'acceptEdits', model: '',
  search: '', closed: {}, found: [], pairing: false, voice: null, timers: [], chatErr: null, open: new Set(), lastCwd: '', projects: {}, effort: '', call: 'off', perms: [], queue: [], lastRun: null, opts: false, files: [], status: {} };
const chatHandlers = {};
cm.on('stream', (ev) => { const f = chatHandlers[ev.sid] || voiceHandlers[ev.sid]; if (f) f(ev); });

const short = (p) => (p || '').replace(/\/$/, '').split('/').slice(-2).join('/');
const folderName = (p) => (p || '').replace(/\/$/, '').split('/').pop() || p || 'Unknown';
/** When something happened: the time today, weekday + time this week, else the date. */
const clockTime = (ms) => { if (!ms) return ''; const t = new Date(ms), n = new Date(), hm = t.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }); if (t.toDateString() === n.toDateString()) return hm; return Date.now() - ms < 6 * 864e5 ? t.toLocaleDateString([], { weekday: 'short' }) + ' ' + hm : t.toLocaleDateString([], { day: 'numeric', month: 'short' }) + ' ' + hm; };
const tsEl = (ms) => ms ? h('span', { class: 'ts', title: new Date(ms).toLocaleString() }, clockTime(ms)) : null;
const relTime = (ms) => { const d = Date.now() - ms; if (d < 90e3) return 'now'; if (d < 3600e3) return Math.round(d / 60e3) + 'm'; if (d < 86400e3) return Math.round(d / 3600e3) + 'h'; if (d < 7 * 86400e3) return Math.round(d / 86400e3) + 'd'; return new Date(ms).toLocaleDateString([], { day: 'numeric', month: 'short' }); };
const rand = () => Math.random().toString(36).slice(2);

// ───────── sidebar ─────────
function projects() {
  const seen = new Map();
  for (const s of SS.list) if (s.cwd && !seen.has(s.cwd)) seen.set(s.cwd, s.mtime);
  return [...seen.entries()].sort((a, b) => b[1] - a[1]).map((e) => e[0]);
}

/** Sessions from every connected computer in one list, newest project first. */
/** One entry per chat. A chat that exists on several computers (synced) is shown once, on the one that is working on it,
 *  else the one with the newest copy, and on a tie your own computer over the server. */
function allSessions() {
  // The server holds every chat (synced), so when it answers its list is the list, identical on every device.
  // A computer's own list only fills in what the server doesn't have (while it is unreachable or not yet synced).
  const hub = SS.machines.find((m) => m.secure && Array.isArray(SS.live[m.id]));
  const out = new Map();
  if (hub) for (const x of SS.live[hub.id]) out.set(x.id, { ...x, mid: hub.id, secure: true });
  for (const m of SS.machines) {
    if (hub && m.id === hub.id) continue;
    for (const x of (SS.live[m.id] || (m.id === SS.mid ? SS.list : []) || [])) {
      const cur = out.get(x.id);
      if (!cur || (!cur.running && x.running) || (!hub && x.mtime - cur.mtime > 2500)) out.set(x.id, { ...x, mid: m.id, secure: !!m.secure });
    }
  }
  for (const g of SS.guests || []) for (const x of SS.live[g.id] || []) out.set('guest:' + g.share, { ...x, mid: g.id, secure: !!g.secure, guest: true, guestHost: g.hostName || '' });   // shared chats of friends
  return [...out.values()].map((s) => { const p = chatTag(s.id); return p.name ? { ...s, title: p.name } : s; });
}
/** Which computer should answer in this chat right now? Re-checked on every send, so it follows you when your laptop comes online. */
function machineFor(id, fallback) {
  const hit = allSessions().find((x) => x.id === id);
  return hit ? hit.mid : fallback;
}
const machineName = (mid) => (SS.machines.find((m) => m.id === mid) || {}).name || '';
const multi = () => SS.machines.length > 1;

/** Pinned chats stay on top and a chosen name replaces the title. Both are kept on the server (/chat-tags), so every device shows the same;
 *  what is here is only a copy of the server's list, which wins on every look. */
const chatTagsAll = () => { try { return JSON.parse(localStorage.getItem('cm.chattags') || '{}'); } catch { return {}; } };
const chatTag = (id) => chatTagsAll()[id] || {};
function setChatTag(id, patch) {
  const o = chatTagsAll(); o[id] = { ...(o[id] || {}), ...patch }; if (!o[id].pin) delete o[id].pin; if (!o[id].name) delete o[id].name; if (!Object.keys(o[id]).length) delete o[id];
  localStorage.setItem('cm.chattags', JSON.stringify(o));
  const hub = SS.machines.find((x) => x.secure) || SS.machines[0];
  if (hub) cm.relay(hub.id, 'POST', '/chat-tags', { id, ...patch }).then((r) => { if (r && r.tags && typeof r.tags === 'object') { localStorage.setItem('cm.chattags', JSON.stringify(r.tags)); if (tab === 'sessions') drawSide(); } }).catch(() => {});
  if (SS.sel && SS.sel.id === id && 'name' in patch) { SS.sel.title = patch.name || SS.sel.title; drawPane(); }
  drawSide();
}
function chatMenu(e, s) {
  e.preventDefault(); document.querySelectorAll('.projpop').forEach((x) => x.remove());
  const pop = h('div', { class: 'projpop', style: 'width:200px' }), pin = !!chatTag(s.id).pin;
  const close = () => { pop.remove(); document.removeEventListener('mousedown', away, true); };
  const away = (ev) => { if (!pop.contains(ev.target)) close(); };
  pop.append(
    h('button', { class: 'ghost sm', style: 'text-align:left', onclick: () => { close(); setChatTag(s.id, { pin: !pin }); } }, pin ? 'Unpin' : 'Pin to top'),
    h('button', { class: 'ghost sm', style: 'text-align:left', onclick: async () => { close(); const n = await askText('Rename chat', 'The new name shows on all your devices. Leave it empty to use the original name.', { value: s.title, ok: 'Save' }); if (n !== null) setChatTag(s.id, { name: n.trim() }); } }, 'Rename…'));
  document.body.append(pop);
  pop.style.left = Math.min(e.clientX, innerWidth - 210) + 'px'; pop.style.top = Math.min(e.clientY, innerHeight - 110) + 'px';
  setTimeout(() => document.addEventListener('mousedown', away, true), 0);
}
/** Words inside the chats are looked for a moment after you stop typing, on every computer, and shown under the matching titles. */
let SEARCH_T = null;
function scheduleContentSearch() {
  clearTimeout(SEARCH_T); const q = SS.search.trim(); SS.hits = []; SS.hitsQ = '';
  if (q.length < 2) return;
  SEARCH_T = setTimeout(async () => {
    const res = [];
    await Promise.all(SS.machines.map(async (m) => { try { for (const r of (await cm.relay(m.id, 'GET', '/search?q=' + encodeURIComponent(q))).results || []) res.push({ ...r, mid: m.id }); } catch { /* that computer is off */ } }));
    if (SS.search.trim() !== q) return;
    const seen = new Set(); SS.hits = res.filter((r) => !seen.has(r.id) && seen.add(r.id)).slice(0, 20); SS.hitsQ = q; if (tab === 'sessions') drawSide();
  }, 450);
}
/** Pins and names are kept on the server, so the phone and this computer show the same. What was set here before goes up once. */
let TAGSYNC = false;
async function syncTags() {
  const m = SS.machines.find((x) => x.secure) || SS.machines[0]; if (!m) return;
  try {
    let t = (await cm.relay(m.id, 'GET', '/chat-tags')).tags || {};
    if (!TAGSYNC && !localStorage.getItem('cm.tagsSynced')) {
      for (const [id, v] of Object.entries(chatTagsAll())) if (!t[id]) await cm.relay(m.id, 'POST', '/chat-tags', { id, pin: v.pin ? true : undefined, name: v.name });
      localStorage.setItem('cm.tagsSynced', '1'); t = (await cm.relay(m.id, 'GET', '/chat-tags')).tags || {};
    }
    TAGSYNC = true;
    if (JSON.stringify(t) !== JSON.stringify(chatTagsAll())) { localStorage.setItem('cm.chattags', JSON.stringify(t)); if (tab === 'sessions') drawSide(); }
  } catch { /* offline: keep what is here */ }
}
const PIN_SVG = (n) => '<svg width="' + n + '" height="' + n + '" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/></svg>';
function chatItem(s) {
  const on = SS.sel && SS.sel.id === s.id, pinned = !!chatTag(s.id).pin;
  const pinBtn = s.guest ? null : h('button', { class: 'pinbtn' + (pinned ? ' on' : ''), title: pinned ? 'Unpin' : 'Pin to top', 'aria-label': (pinned ? 'Unpin ' : 'Pin ') + s.title, 'aria-pressed': String(pinned), html: PIN_SVG(14), onclick: (e) => { e.stopPropagation(); setChatTag(s.id, { pin: !pinned }); } });
  return h('div', { class: 'item' + (on ? ' on' : ''), style: 'view-transition-name: ci-' + String(s.id).replace(/[^a-zA-Z0-9]/g, '').slice(0, 24), onclick: () => openSession(s), oncontextmenu: (e) => chatMenu(e, s), title: 'Right-click to pin or rename' },
    h('div', { class: 'ititle' }, (s.running || s.busy) ? h('span', { class: 'dot', title: 'Working now' }) : null, pinned ? h('span', { class: 'ic pinic', 'aria-label': 'Pinned', html: PIN_SVG(13) }) : null, h('span', { class: 'ellip grow' }, s.title), pinBtn),
    h('div', { class: 'small muted' }, (SS.projKey === '__all' && !s.guest ? ((s.talk || s.kind === 'talk') ? 'Talk' : folderName(s.cwd || 'Other')) + ' · ' : '') + ((s.running || s.busy) ? 'working now' : s.interrupted ? 'interrupted · ' + relTime(s.mtime) : relTime(s.mtime)) + (s.guest ? ' · shared by ' + (s.guestHost || 'a friend') : s.shared > 0 ? ' · shared' + (s.shared ? ' with ' + s.shared : '') : '') + (s.elsewhere ? ' · only on ' + s.elsewhere : '')));
}

const groupKey = (s) => (s.guest || s.shared > 0 ? 'Shared' : (s.talk || s.kind === 'talk') ? 'Talks' : (s.cwd || 'Other'));   // shared chats are kept apart from the others
/** The projects as tabs along the top, and the chats of the open project in the column beside the chat. Searching looks through every project. */
let SIDE_SIG = '';
/** Redraws the chat list. When the order or the set of chats changed, the rows glide to their new places instead of jumping. */
function drawSide() {
  const sig = allSessions().map((s) => s.id + (s.running || s.busy ? '*' : '') + (chatTag(s.id).pin ? 'p' : '')).join(',') + '|' + SS.projKey + '|' + SS.search;
  const changed = sig !== SIDE_SIG && SIDE_SIG !== ''; SIDE_SIG = sig;
  if (changed && SS.side && SS.side.isConnected && tab === 'sessions') return morph(() => drawSideNow());
  return drawSideNow();
}
function drawSideNow() {
  const side = SS.side;
  if (!side) return;
  const keep = side.scrollTop, hadFocus = document.activeElement && document.activeElement.id === 'chat-search';
  const q = SS.search.toLowerCase();
  const all = allSessions();
  const groups = new Map();
  for (const s of all) { const k = groupKey(s); if (!groups.has(k)) groups.set(k, []); groups.get(k).push(s); }
  const ordered = [...groups.entries()].sort((a, b) => Math.max(...b[1].map((x) => x.mtime)) - Math.max(...a[1].map((x) => x.mtime)));
  if (SS.projKey !== '__all' && SS.sel && !SS.sel.isNew && SS.sel.cwd && groups.has(SS.sel.cwd) && SS.projFor !== SS.sel) { SS.projKey = SS.sel.cwd; SS.projFor = SS.sel; }   // opening a chat shows its project
  if (SS.projKey !== '__all' && !groups.has(SS.projKey)) SS.projKey = '__all';
  if (SS.tabsEl) {   // one project filter instead of a row of tabs: "All chats" or one project, and the rest of the actions behind a small menu
    SS.tabsEl.innerHTML = '';
    const label = SS.projKey === '__all' ? 'All chats' : folderName(SS.projKey), busy = SS.projKey === '__all' ? all.some((x) => x.running || x.busy) : (groups.get(SS.projKey) || []).some((x) => x.running || x.busy);
    SS.tabsEl.append(h('button', { class: 'ptab on', title: 'Show the chats of one project, or all of them', onclick: (e) => projectPicker(e.currentTarget, ordered) }, h('span', { class: 'ellip', style: 'max-width:240px' }, label), busy ? h('i', { class: 'pdot' }) : null, h('span', { style: 'opacity:.6;margin-left:6px' }, '▾')),
      ibtn('more', 'More', (e) => popMenu(e.currentTarget, [['plus', 'New chat in a project', newChat], ['shared', 'Join a shared chat', shJoinDialog]]), 'ghost sm ptabmore'));
  }
  side.innerHTML = '';
  side.append(h('input', { id: 'chat-search', placeholder: 'Search chats', value: SS.search, oninput: (e) => { SS.search = e.target.value; scheduleContentSearch(); drawSide(); } }));
  const list = (q ? all.filter((s) => s.title.toLowerCase().includes(q) || (s.cwd || '').toLowerCase().includes(q)) : (SS.projKey === '__all' ? all : (groups.get(SS.projKey) || []))).sort((a, b) => (Number(!!chatTag(b.id).pin) - Number(!!chatTag(a.id).pin)) || b.mtime - a.mtime);   // a running chat keeps its place (it gets a live dot)
  const dayHead = (s) => { if (chatTag(s.id).pin) return 'Pinned'; const d = new Date(s.mtime), n = new Date(), a0 = new Date(n.getFullYear(), n.getMonth(), n.getDate()).getTime(), t = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime(), days = Math.round((a0 - t) / 86400000); return days <= 0 ? 'Today' : days === 1 ? 'Yesterday' : days < 7 ? 'This week' : 'Older'; };   // the same groups as the phone
  let lastHead = '';
  list.forEach((s) => { const hd = q ? '' : dayHead(s); if (hd && hd !== lastHead) { lastHead = hd; side.append(h('div', { class: 'small muted', style: 'margin:12px 6px 4px;text-transform:uppercase;letter-spacing:.06em;font-size:11px' }, hd)); } side.append(chatItem(s)); });
  const hits = q && SS.hitsQ === SS.search.trim() ? (SS.hits || []) : [];
  if (hits.length) {
    side.append(h('div', { class: 'small muted', style: 'margin:12px 4px 4px;text-transform:uppercase;letter-spacing:.06em' }, 'In messages'));
    hits.forEach((r) => side.append(h('div', { class: 'item', onclick: () => openSession({ id: r.id, title: (chatTag(r.id).name || r.title), cwd: r.cwd, mid: r.mid, mtime: r.mtime, live: false }) }, h('div', { class: 'ititle' }, h('span', { class: 'ellip' }, chatTag(r.id).name || r.title)), h('div', { class: 'small muted', style: 'display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden' }, r.snippet))));
  }
  const own = !q && SS.projKey && SS.projKey !== '__all' && SS.projKey !== 'Shared' && SS.projKey !== 'Talks' ? (groups.get(SS.projKey) || []).filter((x) => !x.guest && x.mid) : [];
  if (own.length) side.append(h('div', { class: 'small muted', style: 'margin-top:14px' }, h('button', { class: 'link', style: 'opacity:.7', onclick: () => deleteChats(own, folderName(SS.projKey), true) }, own.length === 1 ? 'Delete this chat…' : 'Delete all ' + own.length + ' chats of this project…')));
  if (!list.length && !hits.length && !SS.err) side.append(h('div', { class: 'emptyside' }, h('div', { class: 'emptyflame', html: sparkSVG(44) }), h('b', {}, q ? 'No chat matches' : SS.machines.length ? 'No chats yet' : 'No computer yet'), h('div', { class: 'small muted' }, q ? 'Try other words.' : SS.machines.length ? 'Start one with “New chat”.' : 'Add one in Settings.')));
  if (SS.err) { const sv = SS.machines.find((m) => m.secure), box = h('div', { class: 'stack', style: 'gap:6px' }, h('div', { class: 'small err' }, SS.err), h('div', { class: 'small muted' }, 'A stuck server restarts itself within a couple of minutes.'));
    if (sv) { const note = h('span', { class: 'small muted' }); box.append(h('div', { class: 'row' }, h('button', { class: 'ghost sm', onclick: async () => { note.textContent = 'Restarting…'; try { await cm.relay(sv.id, 'POST', '/admin/restart', { force: true }); note.textContent = 'Restarting. It is back in a few seconds.'; setTimeout(() => { pollLive(); }, 8000); } catch (e) { note.textContent = clean(e); } } }, 'Restart ' + (sv.name || 'server')), note)); }
    side.append(box); }
  side.scrollTop = keep;
  if (hadFocus) { const i = $('#chat-search'); if (i) { i.focus(); i.setSelectionRange(i.value.length, i.value.length); } }
}

// ───────── data ─────────
async function loadList() {
  if (!SS.mid) return;
  try { SS.list = await cm.relay(SS.mid, 'GET', '/sessions'); SS.err = null; } catch (e) { SS.err = clean(e); }
  drawSide();
}
async function pollLive() {
  try { SS.guests = await cm.guests(); } catch { SS.guests = SS.guests || []; }
  // every computer is asked at once and none can hold up the others (one that hangs used to keep all chats from loading)
  await Promise.all([...SS.machines, ...(SS.guests || [])].map(async (m) => {
    try {
      const list = await Promise.race([cm.relay(m.id, 'GET', '/sessions'), new Promise((_, no) => setTimeout(() => no(new Error('no answer from ' + (m.name || 'the computer'))), 15000))]);
      SS.live[m.id] = list; if (m.id === SS.mid) { SS.list = list; SS.err = null; }
    } catch (e) { SS.live[m.id] = null; if (m.id === SS.mid) SS.err = clean(e); }
    if (tab === 'sessions') drawSide();
  }));
  if (tab === 'sessions') drawSide();
  syncTags();
}
/** Messages you sent that the computer's copy of the chat does not show yet (still travelling, or queued for a laptop that is off). They stay visible until they show up. */
function withUnsent(list, sel) {
  const norm = (t) => String(t || '').replace(/\s+/g, ' ').trim();
  const seen = list.filter((x) => x.role === 'user').slice(-40).map((x) => norm(x.text));
  SS.unsent = (SS.unsent || []).filter((u) => (u.sel === sel || (u.id && u.id === sel.id)) && Date.now() - u.at < 30 * 60e3 && !seen.some((t) => t === norm(u.text) || (u.text.length > 24 && (t.includes(norm(u.text)) || norm(u.text).includes(t) && t.length > 24))));
  return SS.unsent.length ? [...list, ...SS.unsent.map((u) => ({ role: 'user', text: u.text, pending: true }))] : list;
}
/** A chat opens with its last messages only (fast even for a huge chat); "Show earlier messages" fetches more. A check never starts while the last one is still on its way. */
const FIRST_TAIL = 80;
async function loadMsgs(quiet) {
  const s = SS.sel;
  if (!s || !s.id) return;
  if (quiet && SS.loadingMsgs) return;
  if (SS.tailFor !== s.id) { SS.tailFor = s.id; SS.tail = FIRST_TAIL; }
  SS.loadingMsgs = true;
  try {
    const raw = await cm.relay(s.mid, 'GET', `/sessions/${s.id}/messages?tail=${SS.tail}`);
    SS.lastLoad = Date.now();
    if (SS.sel !== s) return;
    SS.more = Array.isArray(raw) && raw.length >= SS.tail;   // there is more before what is shown
    const m = withUnsent(raw, s);
    const last = (a) => a.length ? a[a.length - 1] : {};
    if (!quiet || m.length !== SS.msgs.length || last(m).text !== last(SS.msgs).text || last(m).result !== last(SS.msgs).result) { SS.msgs = m; renderMsgs(); }
    SS.chatErr = null;
  } catch (e) { SS.chatErr = clean(e); } finally { SS.loadingMsgs = false; }
}
/** Older messages: three times as many, keeping the place you were reading. */
async function loadEarlier() {
  const box = $('#msgs'), fromEnd = box ? box.scrollHeight - box.scrollTop : 0;
  SS.tail = Math.min((SS.tail || FIRST_TAIL) * 3, 3000);
  await loadMsgs(false);
  const b = $('#msgs'); if (b) b.scrollTop = b.scrollHeight - fromEnd;
}

/** Your own computers come first; a server is only preselected if nothing else is connected. */
function defaultMachineId() {
  const own = SS.machines.filter((m) => !m.secure);
  const last = localStorage.getItem('cm.lastMachine');
  return (own.find((m) => m.id === last) || own.find((m) => m.local) || own[0] || SS.machines[0] || {}).id || null;
}

function sessionsView() {
  SS.timers.forEach(clearInterval); SS.timers = [];
  const root = h('div', { class: 'chatwrap' }), split = h('div', { class: 'split' });
  SS.tabsEl = h('div', { class: 'ptabs' }); SS.side = h('div', { class: 'side' }); SS.pane = h('div', { class: 'pane' });
  split.append(SS.side, SS.pane); root.append(SS.tabsEl, split);
  drawSide(); drawPane();
  (async () => {
    SS.machines = await cm.machines(); try { SS.guests = await cm.guests(); } catch { SS.guests = []; }
    if (!SS.mid || !SS.machines.some((m) => m.id === SS.mid)) SS.mid = defaultMachineId();
    drawSide(); await loadList(); await pollLive();
  })();
  setTimeout(() => { if (SS.sel) { renderMsgs(); renderPerms(); renderFiles(); } }, 0);  // the pane is in the document now
  SS.timers.push(setInterval(shLoadGuestInfo, 3000), setInterval(pollLive, 8000), setInterval(() => { if (SS.sel && SS.sel.id && !SS.sending && !SS.voice && (remoteWorking() || Date.now() - (SS.lastLoad || 0) > 15000)) loadMsgs(true); }, 3000), setInterval(refreshBusy, 4000));
  return root;
}

function swapPane() { if (!SS.pane) return; SS.pane.classList.remove('swap'); void SS.pane.offsetWidth; SS.pane.classList.add('swap'); }
function openSession(s, voice) {
  if (document.startViewTransition && !matchMedia('(prefers-reduced-motion: reduce)').matches && SS.pane) { try { const t = document.startViewTransition(() => openSessionNow(s, voice)); [t.ready, t.finished, t.updateCallbackDone].forEach((x) => x.catch(() => {})); return; } catch { /* plain */ } }
  openSessionNow(s, voice);
}
/** Runs that are going on, by chat. Switching to another chat never stops or mixes them up. */
const RUNS = new Map(), QUEUES = new Map();
const qOf = (s) => { const k = (s && s.id) || 'new'; let q = QUEUES.get(k); if (!q) { q = []; QUEUES.set(k, q); } return q; };
const sameChat = (a, b) => !!a && !!b && (a === b || (!!a.id && a.id === b.id));
/** Claude is working on the chat I am looking at, started somewhere else (the phone, the terminal, another computer). */
function remoteWorking() {
  const s = SS.sel;
  if (!s || !s.id || SS.sending) return false;
  const x = allSessions().find((y) => y.id === s.id);
  return !!(x && (x.running || x.busy));
}
const remoteRunning = () => { const s = SS.sel, x = s && s.id && allSessions().find((y) => y.id === s.id); return !!(x && x.running); };
/** Keeps "working" honest while a chat is open: asks the computer, and starts a queued message once Claude is free. */
async function refreshBusy() {
  const s = SS.sel;
  if (!s || !s.id || SS.sending || tab !== 'sessions') return;
  const before = remoteWorking();
  try { SS.live[s.mid] = await cm.relay(s.mid, 'GET', '/sessions'); } catch { return; }
  if (!sameChat(SS.sel, s)) return;
  const now = remoteWorking();
  if (before !== now) {
    const had = document.activeElement && document.activeElement.id === 'composer-text';
    renderLive(); drawSide(); drawPane();
    if (had) { const t = $('#composer-text'); if (t) { t.focus(); t.setSelectionRange(t.value.length, t.value.length); } }
    if (!now) loadMsgs(false);
  }
  if (!now && SS.queue.length) sendMsg(SS.queue.shift());
}
function openSessionNow(s, voice) {
  document.querySelector('.chatwrap .split')?.classList.remove('listopen');
  SS.call = 'off';
  loadChatPrefs(s.id);
  SS.sel = { id: s.id, title: s.title, cwd: s.cwd, mid: s.mid || SS.mid, live: s.live }; SS.mid = SS.sel.mid; SS.msgs = []; SS.shared = null; SS.shareInfo = null; SS.sharedPeople = [];
  const run = SS.sel.id && RUNS.get(SS.sel.id); SS.parts = run ? run.parts : []; SS.sending = !!run; SS.queue = qOf(SS.sel);   // a run that is still going shows up again
  if (tab !== 'sessions') setTab('sessions');
  drawSide(); drawPane(); swapPane();
  loadMsgs(false).then(() => { if (voice) startVoice(); });
  loadCall();
}
async function loadCall() {
  const s = SS.sel;
  if (!s || !s.id) return;
  try {
    const pr = await cm.relay(s.mid, 'GET', `/sessions/${s.id}/prefs`); SS.call = pr.call || 'off'; SS.run = pr.run || 'auto';
    // the chat's mode, model and effort are kept on the server for all your devices: what was picked on the phone or watch wins
    if (SS.sel === s && !isGuestMid(s.mid) && ('mode' in pr || 'model' in pr || 'effort' in pr)) { if (pr.mode) SS.mode = pr.mode; if ('model' in pr) SS.model = pr.model || ''; if ('effort' in pr) SS.effort = pr.effort || ''; saveChatPrefs(s.id); refreshModelBtns(); }
    else if (SS.sel === s && !isGuestMid(s.mid) && chatPrefs()[s.id]) pushRunPrefs(s);   // a chat from before: what this computer remembers becomes the chat's
  } catch { SS.call = null; }  // null: this relay has no call preferences
  if (SS.sel === s) drawPane();
}
async function setRun(v) {
  const s = SS.sel;
  if (!s || !s.id) return;
  SS.run = v; drawPane();
  try { await cm.relay(s.mid, 'POST', `/sessions/${s.id}/prefs`, { run: v }); } catch (e) { SS.chatErr = clean(e); }
}
async function setCall(v) {
  const s = SS.sel;
  if (!s || !s.id) return;
  const nv = SS.call === v ? 'off' : v;
  SS.call = nv; drawPane();
  try { await cm.relay(s.mid, 'POST', `/sessions/${s.id}/prefs`, { call: nv }); } catch (e) { SS.chatErr = clean(e); }
}
function newChat() {
  if (SS.sel && !SS.sel.isNew) SS.prevSel = SS.sel;   // so the back button can return to it
  const mid = defaultMachineId() || SS.mid;
  SS.sel = { id: null, isNew: true, title: 'New chat', cwd: '', mid }; SS.runOn = 'vps';
  SS.mid = mid; SS.perms = [];
  const own = (SS.live[mid] || []).filter((x) => x.cwd).sort((a, b) => b.mtime - a.mtime)[0];
  SS.sel.cwd = (SS.lastCwdBy && SS.lastCwdBy[mid]) || (own && own.cwd) || '';
  SS.msgs = []; SS.parts = []; SS.sending = false; SS.chatErr = null; SS.queue = qOf(SS.sel);
  if (tab !== 'sessions') setTab('sessions');
  drawSide(); drawPane(); swapPane();
  const t = $('#composer-text'); if (t) t.focus();
}
document.addEventListener('keydown', (e) => { if (tab === 'sessions' && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'n') { e.preventDefault(); newChat(); } });
/** Ctrl/⌘ K jumps to the search box; Ctrl/⌘ 1 to 4 switch between Chats, Home, History and Settings. */
document.addEventListener('keydown', (e) => {
  if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey) return;
  if (e.key.toLowerCase() === 'k') { e.preventDefault(); if (tab !== 'sessions') setTab('sessions'); setTimeout(() => { const i = $('#chat-search'); if (i) { i.focus(); i.select(); } }, 60); }
  else if (/^[1-4]$/.test(e.key) && TABS[Number(e.key) - 1]) { e.preventDefault(); setTab(TABS[Number(e.key) - 1][0]); }
});

// ───────── pane ─────────
SS.rightOff = localStorage.getItem('cm.rightOff') !== '0';   // the side panel is closed until you ask for it: the chat is what you came for
const GUIDED = [['Write an email', 'Help me write an email. Ask me who it is for and what I want to say, one question at a time.'], ['Plan a trip', 'Help me plan a trip. Ask me where, when, the budget and what I like, one question at a time, then make a day by day plan.'],
  ['Fix my computer', 'Something is wrong with my computer. Ask me what happens, step by step, and guide me to fix it in plain words.'], ['Explain an error', 'I will paste an error. Explain what it means in plain words and tell me how to fix it.']];
/** Redraws the pane without losing what is typed in the message box. */
function redrawKeepText() { const ta = $('#composer-text'), t = ta ? ta.value : ''; drawPane(); if (t) setTimeout(() => { const n = $('#composer-text'); if (n) n.value = t; }, 0); }
/** Keeps the text in the message box as a template on the server. */
async function saveTemplate() {
  const ta = $('#composer-text'); const text = ta ? ta.value.trim() : ''; if (!text) { toast('Write the message first, then save it.'); return; }
  const name = await askText('Save as a template', 'Your message is kept as a starting point for new chats on this server.', { placeholder: 'Name, e.g. Review', ok: 'Save' }); if (!name || !name.trim()) return;
  const m = SS.machines.find((x) => x.secure) || SS.machines[0]; if (!m) return;
  try { SS.templates = (await cm.relay(m.id, 'POST', '/templates', { add: { name: name.trim(), text } })).templates || []; toast('Template saved.'); redrawKeepText(); } catch (e) { toast(/404|unknown|not found/i.test(clean(e)) ? 'Update your server first.' : clean(e)); }
}
/** The templates you saved on the server: loaded once, then shown as chips on a new chat. */
let TPL_LOADED = false;
async function loadTemplates() {
  if (TPL_LOADED) return; TPL_LOADED = true;
  const m = SS.machines.find((x) => x.secure) || SS.machines[0]; if (!m) return;
  try { SS.templates = (await cm.relay(m.id, 'GET', '/templates')).templates || []; if (SS.templates.length && SS.sel && SS.sel.isNew) redrawKeepText(); } catch { /* an older server: no templates */ }
}
const SUGGEST = ['Explain how this project is organized', 'Find and fix bugs in the recent changes', 'Write tests for the most important code', 'Review my uncommitted changes'];

function drawPane() {
  const pane = SS.pane;
  if (!pane) return;
  pane.innerHTML = '';
  const s = SS.sel;
  if (!s) {
    pane.append(h('div', { class: 'empty' }, h('div', { html: sparkSVG(54) }), h('h2', {}, 'Chat with Claude Code'),
      h('p', { class: 'muted' }, 'Pick a chat on the left, or start a new one in any project.'), h('button', { class: 'primary', onclick: newChat }, 'New chat')));
    return;
  }
  const guest = isGuestMid(s.mid), mach = SS.machines.find((x) => x.id === s.mid) || (guest ? { guest: true, ...((SS.guests || []).find((g) => g.id === s.mid) || {}) } : {});
  const me = allSessions().find((x) => x.id === s.id) || {};
  const working = SS.sending || remoteWorking() || !!(me.running || me.busy);
  const main = h('div', { class: 'chatmain' });
  if (s.isNew) main.append(h('button', { class: 'ghost sm backbtn', onclick: backToChats }, '← All chats'));
  else main.append(h('button', { class: 'ghost sm backbtn narrowonly', onclick: () => document.querySelector('.chatwrap .split')?.classList.add('listopen') }, '← All chats'));
  main.append(h('div', { class: 'chat-head' }, h('div', { class: 'grow', style: 'min-width:0' }, h('h3', { class: 'ellip' }, s.title),
    h('div', { class: 'small muted ellip', title: s.cwd }, [s.cwd ? folderName(s.cwd) : '', modelLabel(me.model), me.root || s.root ? 'root' : '', multi() ? mach.name : '', SS.call && SS.call !== 'off' ? 'will call you' : '', working ? 'working now' : ''].filter(Boolean).join(' · '))),
    working ? h('i', { class: 'pdot big', title: 'Claude is working' }) : null,
    s.id && (guest || me.shared >= 0) ? h('button', { class: 'ghost sm', title: 'Whose usage do I use in this chat?', onclick: () => shOptions(s) }, 'Options') : null,
    s.id && !guest ? ibtn('mic', 'Talk with your voice', startVoice, 'ghost sm') : null,
    s.id && !guest ? ibtn('more', 'More', (e) => popMenu(e.currentTarget, [
      ['shared', me.shared >= 0 ? 'Who can open this chat' : 'Share with a friend', () => shOpenShare(s)],
      ['diff', 'What changed', () => showChanges(s)],
      ['undo', 'Undo the last run', () => undoRun(s)],
      ['addons', 'Skills, plugins and connections', () => openTools(s, 'skills')]]), 'ghost sm') : null,
    s.id ? ibtn('panel', SS.rightOff ? 'Show the side panel: phone calls, where it runs, folder' : 'Hide the side panel', () => { SS.rightOff = !SS.rightOff; localStorage.setItem('cm.rightOff', SS.rightOff ? '1' : '0'); drawPane(); }, 'ghost sm') : null));
  main.append(h('div', { class: 'msgs', id: 'msgs' }, h('div', { class: 'col', id: 'col' })));
  if (guest || me.shared >= 0) main.append(h('div', { id: 'shin', class: 'shin' }), h('div', { id: 'shstatus', class: 'shstatus' }));
  main.append(h('div', { id: 'plan', class: 'planbar' }));
  main.append(h('div', { id: 'perms', class: 'perms' }));
  main.append(composer());
  pane.append(main);
  if (s.id && !SS.rightOff) {
    const OPEN_RC = new Set(['This chat', 'Shared chat']);   // the rest of the side panel is closed until you open it, so it stays short
    SS.rcOpen = SS.rcOpen || new Set();
    const rc = (title, ...kids) => { const k = kids.filter(Boolean); if (!k.length) return null; const d = h('details', { class: 'rcard fold' }, h('summary', { class: 'label' }, title), ...k); d.open = OPEN_RC.has(title) || SS.rcOpen.has(title); d.ontoggle = () => { if (d.open) SS.rcOpen.add(title); else SS.rcOpen.delete(title); }; return d; };
    const runRow = SS.call !== null && (SS.machines.find((m) => m.id === s.mid) || {}).secure ? h('div', { class: 'row wrap' }, ...runChips((SS.run || 'auto'), setRun),
      h('span', { class: 'small muted' }, 'Auto: the computer that is online, else the server.')) : null;
    const callRow = SS.call !== null ? h('div', { class: 'stack', style: 'gap:8px' }, h('div', { class: 'row wrap' }, chip("When it's done", SS.call === 'done', () => setCall('done')), chip('If it needs me', SS.call === 'attention', () => setCall('attention'))),
      h('span', { class: 'small muted' }, 'You always get a message. Calls only if you pick one.')) : null;
    const tools = SS.msgs.filter((m) => m.role === 'tool').length;
    if (guest) pane.append(h('div', { class: 'rightcol' }, rc('Shared chat', h('div', { class: 'small' }, `This chat belongs to ${mach.hostName || 'a friend'}. You can read everything.`), h('div', { class: 'small muted' }, `What you send is not run at once: ${mach.hostName || 'they'} gets a notification, can change it and runs it on their account, or says no.`),
      SS.shared && SS.shared.grant && SS.shared.grant.auto ? h('div', { class: 'small', style: 'color:var(--clay)' }, 'You have full permission: what you send runs at once.') : null,
      h('div', {}, h('button', { class: 'ghost sm', onclick: () => { if (!confirm('Leave this shared chat?')) return; rsSet('g:' + mach.share, null); SS.sel = null; shApply().then(() => { pollLive(); drawSide(); drawPane(); }); } }, 'Leave'))))); else
    pane.append(h('div', { class: 'rightcol' },
      rc('Phone call', callRow), rc('Run on', runRow), s.id ? rc('Workflow', workflowBox(s)) : null,
      rc('Folder', mach.local && s.cwd ? h('div', { class: 'stack', style: 'gap:8px' }, h('div', { class: 'mono small ellip', title: s.cwd }, s.cwd), h('div', {}, h('button', { class: 'ghost sm', onclick: () => cm.openPath(s.cwd) }, 'Open folder'))) : (s.cwd ? h('div', { class: 'mono small', style: 'overflow-wrap:anywhere' }, s.cwd) : null)),
      rc('Move to server', moveBox(s, mach)), rc('Continue here', continueBox(s, mach)),
      s.id && !guest && (me.root || s.root || (SS.sopts && SS.sopts[s.mid] && SS.sopts[s.mid].root)) ? rc('Root rights', h('div', { class: 'small' }, me.root ? 'This chat runs as root. Claude knows it has full administrator rights.' : 'This chat runs without root rights.'),
        h('div', {}, h('button', { class: 'ghost sm', onclick: async () => { try { await cm.relay(s.mid, 'POST', `/sessions/${s.id}/root`, { on: !me.root }); await pollLive(); drawPane(); toast(me.root ? 'Root rights removed.' : 'This chat runs as root now.'); } catch (e) { toast(clean(e)); } } }, me.root ? 'Take root rights away' : 'Run this chat as root'))) : null,
      me.shared >= 0 ? rc('Sharing', h('div', { class: 'small' }, me.shared ? `Shared with ${me.shared} ${me.shared === 1 ? 'person' : 'people'}. They send, you decide.` : 'Shared, nobody has joined yet.'), h('div', {}, h('button', { class: 'ghost sm', onclick: () => shOpenShare(s) }, 'Manage'))) : null,
      s.id ? rc('Delete', h('div', { class: 'small muted' }, 'Moves this chat to the trash for 30 days.'), h('div', {}, h('button', { class: 'ghost sm', onclick: () => deleteChats([{ id: s.id, mid: s.mid, title: s.title }], '', false) }, 'Delete this chat…'))) : null,
      rc('This chat', h('div', { class: 'kv' }, h('span', {}, 'Tokens'), h('b', {}, me.tokens ? fmtN(me.tokens) : '–')), h('div', { class: 'kv' }, h('span', {}, 'Tool calls'), h('b', {}, String(tools))),
        h('div', { class: 'kv' }, h('span', {}, 'Cost at API prices'), h('b', {}, me.cost ? '$' + me.cost.toFixed(2) : '–')))));
  }
  pane.classList.toggle('isnew', !!(s.isNew && !SS.msgs.length));
  renderPerms();
  renderPlan();
  renderMsgs();
  if (SS.voice && SS.voice.el) pane.append(SS.voice.el);
  if (guest || me.shared >= 0) { shDrawStatus(); shLoadGuestInfo(); }
}

/** Leaves the new-chat screen: back to the chat you came from, or to the list of chats. */
/** What is different in the project right now (git): the files, and the lines that changed, with an undo button. */
async function showChanges(s) {
  let r; try { r = await cm.relay(s.mid, 'GET', '/sessions/' + s.id + '/changes'); } catch (e) { toast(tooOld(e) ? 'This server is too old for this. Update it first.' : clean(e)); return; }
  const close = () => over.remove();
  const line = (l) => h('div', { style: 'white-space:pre;color:' + (/^\+(?!\+\+)/.test(l) ? 'var(--ok)' : /^-(?!--)/.test(l) ? 'var(--clay)' : /^@@/.test(l) ? 'var(--muted)' : 'inherit') }, l);
  const over = h('div', { class: 'overlay', onclick: (e) => { if (e.target === over) close(); } },
    h('div', { class: 'card', role: 'dialog', 'aria-label': 'What changed', style: 'width:min(760px,94vw);max-height:84vh;display:flex;flex-direction:column;gap:10px' },
      h('h3', { style: 'margin:0' }, 'What changed'),
      !r.git ? h('div', { class: 'small muted' }, 'This project does not use git, so there is nothing to compare with. You can still undo the last run.')
        : !r.files.length ? h('div', { class: 'small muted' }, 'Nothing is different from the last commit.')
        : h('div', { class: 'small' }, r.files.map((f) => h('div', {}, h('b', {}, f.status === 'new' ? '+ ' : f.status === 'deleted' ? '− ' : '~ '), f.path))),
      r.diff ? h('div', { class: 'mono small', style: 'overflow:auto;border:1px solid var(--line);border-radius:8px;padding:8px;min-height:80px' }, ...r.diff.split('\n').map(line)) : null,
      h('div', { class: 'row', style: 'justify-content:flex-end;gap:8px' }, h('button', { class: 'ghost', onclick: () => { close(); undoRun(s); } }, 'Undo the last run'), h('button', { class: 'primary', onclick: close }, 'Close'))));
  document.body.append(over);
}
/** Puts the project folder back the way it was before Claude's last run (a copy of how it is now is kept, so the undo can be undone). */
async function undoRun(s) {
  if (!confirm('Undo the last run?\n\nEvery file of this project goes back to how it was before Claude’s last run: changed files come back, new files are removed. A copy of how it is now is kept, so you can undo the undo.')) return;
  try { const r = await cm.relay(s.mid, 'POST', '/sessions/' + s.id + '/undo', {}); toast(r.ok ? 'The project is back to before the last run.' : (r.error || 'Could not undo.')); } catch (e) { toast(/404|no snapshot/i.test(clean(e)) ? 'There is no snapshot of this project to go back to.' : clean(e)); }
}
function backToChats() {
  const prev = SS.prevSel; SS.prevSel = null;
  if (prev && prev.id) { openSession(prev); return; }
  SS.sel = null; SS.msgs = []; SS.parts = [];
  drawSide(); drawPane(); swapPane();
}
/** What you typed in a chat stays when you leave it (and when the app closes). */
const draftKey = (s) => s.id || ('new|' + (s.mid || ''));
const drafts = () => { try { return JSON.parse(localStorage.getItem('cm.drafts') || '{}'); } catch { return {}; } };
function saveDraft(s, text) { const d = drafts(); if (text) d[draftKey(s)] = text; else delete d[draftKey(s)]; try { localStorage.setItem('cm.drafts', JSON.stringify(d)); } catch { /* full */ } }
/** Full auto switched on or off while Claude is working: the server allows every approval of this chat (and the ones waiting) at once. A chat that does not exist yet starts in the chosen mode. */
async function setChatAuto(on) {
  const s = SS.sel; if (!s || !s.id) return;
  try { await cm.relay(s.mid, 'POST', `/sessions/${s.id}/auto`, { on }); if (on) { toast('Full auto is on for this chat. Claude asks for nothing now.'); SS.perms = SS.perms.filter((p) => p.ev.session !== s.id); renderPerms(); } }
  catch (e) { toast(clean(e)); }
}
/** The Stop button: ends the run (also one that was started from another device) and says so when there is nothing to stop. */
async function stopClaude() {
  const s = SS.sel; if (!s) return;
  SS.queue.length = 0;
  if (!s.id) { toast('Claude is still starting. Press Stop again in a second.'); return; }
  try {
    const r = await cm.stop(s.mid, s.id);
    if (r && r.ok === false) toast('Nothing to stop here: this chat is not running on ' + (machineName(s.mid) || 'this computer') + '.');
  } catch (e) { toast(clean(e)); }
  setTimeout(() => { if (typeof refreshBusy === 'function') refreshBusy(); }, 700);
}
/** /clear, as in Claude Code: a fresh start with no memory of this chat, in the same project, on the same computer. The old chat stays in the list. */
function clearChat() {
  const s = SS.sel; if (!s) return;
  const keep = { cwd: s.cwd, mid: s.mid, kind: s.kind };
  newChat();
  if (SS.sel) { SS.sel.cwd = keep.cwd; SS.sel.mid = keep.mid; if (keep.kind) SS.sel.kind = keep.kind; SS.mid = keep.mid; drawSide(); drawPane(); }
  toast('Fresh start. The earlier chat is still in your list.');
}
/* The model picker: one button that shows the exact choice ("Opus 5.5 · High") and opens a popover with every model, older ones too,
   and the effort. The list comes from GET /models of the chat's computer; an older relay gets the built-in copy (aliases only: it would not take exact ids). */
const MODELS_BUILTIN = {
  aliases: [{ id: '', name: 'Default', note: 'What Claude Code uses' }, { id: 'opus', name: 'Opus (latest)' }, { id: 'sonnet', name: 'Sonnet (latest)' }, { id: 'haiku', name: 'Haiku (latest)' }, { id: 'fable', name: 'Fable (latest)' }],
  families: [
    { family: 'fable', name: 'Fable', note: 'Most capable, slowest, most usage', models: [{ id: 'claude-fable-5-2', name: 'Fable 5.2' }, { id: 'claude-fable-5-1', name: 'Fable 5.1' }, { id: 'claude-fable-5', name: 'Fable 5' }] },
    { family: 'opus', name: 'Opus', note: 'Strong all-rounder for hard work', models: [{ id: 'claude-opus-5-6', name: 'Opus 5.6' }, { id: 'claude-opus-5-5', name: 'Opus 5.5' }, { id: 'claude-opus-5', name: 'Opus 5' }, { id: 'claude-opus-4-8', name: 'Opus 4.8' }, { id: 'claude-opus-4-7', name: 'Opus 4.7' }, { id: 'claude-opus-4-6', name: 'Opus 4.6' }, { id: 'claude-opus-4-5', name: 'Opus 4.5', note: 'Retires Jan 2027' }] },
    { family: 'sonnet', name: 'Sonnet', note: 'Fast, good for everyday coding', models: [{ id: 'claude-sonnet-5-6', name: 'Sonnet 5.6' }, { id: 'claude-sonnet-5-5', name: 'Sonnet 5.5' }, { id: 'claude-sonnet-5', name: 'Sonnet 5' }, { id: 'claude-sonnet-4-6', name: 'Sonnet 4.6' }] },
    { family: 'haiku', name: 'Haiku', note: 'Fastest and lightest', models: [{ id: 'claude-haiku-5-5', name: 'Haiku 5.5' }, { id: 'claude-haiku-4-5', name: 'Haiku 4.5' }] }],
  efforts: [{ id: '', name: 'Default' }, { id: 'low', name: 'Low', note: 'Quick answers, least usage' }, { id: 'medium', name: 'Medium' }, { id: 'high', name: 'High' }, { id: 'xhigh', name: 'Extra high', note: 'Best for most coding' }, { id: 'max', name: 'Max', note: 'Hardest problems, most usage' }],
  extra: [],
};
const MODEL_CAT = {};   // per computer: { at, data, old }
function modelCatalog(mid) {
  const c = MODEL_CAT[mid];
  if (!c || (Date.now() - c.at > 300000 && !c.loading)) {
    MODEL_CAT[mid] = { at: Date.now(), data: (c && c.data) || MODELS_BUILTIN, old: c ? c.old : false, loading: true };
    cm.relay(mid, 'GET', '/models').then((d) => { MODEL_CAT[mid] = { at: Date.now(), data: d && Array.isArray(d.families) ? d : MODELS_BUILTIN, old: !(d && Array.isArray(d.families)) }; refreshModelBtns(); })
      .catch(() => { MODEL_CAT[mid] = { at: Date.now(), data: MODELS_BUILTIN, old: true }; refreshModelBtns(); });   // an older relay: only the aliases work there
  }
  return MODEL_CAT[mid];
}
/** "Opus 4.7" for an exact id, "Opus (latest)" for an alias, a readable guess for anything else. */
function modelName(id, cat) {
  if (!id) return 'Default model';
  const d = cat || MODELS_BUILTIN;
  const hit = [...(d.aliases || []), ...(d.families || []).flatMap((f) => f.models || []), ...(d.extra || [])].find((m) => m.id === id);
  if (hit) return hit.name;
  const x = /(opus|sonnet|haiku|fable)-(\d+)(?:-(\d{1,2}))?(?!\d)/i.exec(id);
  return x ? x[1][0].toUpperCase() + x[1].slice(1) + ' ' + x[2] + (x[3] ? '.' + x[3] : '') : id.replace(/^claude-/, '');
}
const effortName = (e, cat) => ((cat || MODELS_BUILTIN).efforts.find((x) => x.id === e) || { name: e }).name;
const runChoiceLabel = (mid) => { const d = modelCatalog(mid).data; return modelName(SS.model, d) + (SS.effort ? ' · ' + effortName(SS.effort, d) : ''); };
function refreshModelBtns() { document.querySelectorAll('.modelbtn').forEach((b) => { const l = b.querySelector('.mlabel'); if (l && SS.sel) l.textContent = runChoiceLabel(SS.sel.mid); }); }
function setRunChoice(s, patch) { Object.assign(SS, patch); saveChatPrefs(s.id); pushRunPrefs(s); refreshModelBtns(); }
function modelButton(s) {
  const b = h('button', { class: 'ghost sm modelbtn', 'aria-haspopup': 'dialog', 'aria-expanded': 'false', title: 'Model and effort', onclick: () => openModelPicker(b, s) },
    h('span', { class: 'mlabel' }, runChoiceLabel(s.mid)), h('span', { class: 'mcaret', 'aria-hidden': 'true' }, '▾'));
  return b;
}
function openModelPicker(anchor, s) {
  document.querySelectorAll('.modelpop').forEach((x) => x.remove());
  const cat = modelCatalog(s.mid), d = cat.data;
  const pop = h('div', { class: 'modelpop', role: 'dialog', 'aria-label': 'Model and effort' });
  const close = (back) => { pop.remove(); anchor.setAttribute('aria-expanded', 'false'); document.removeEventListener('mousedown', away, true); if (back) anchor.focus(); };
  const away = (e) => { if (!pop.contains(e.target) && !anchor.contains(e.target)) close(false); };
  const opt = (m, cls) => h('button', { class: cls, role: 'menuitemradio', 'aria-checked': String(SS.model === m.id), 'data-id': m.id,
    onclick: () => { setRunChoice(s, { model: m.id }); draw(); const f = pop.querySelector('[data-id="' + CSS.escape(m.id) + '"]'); if (f) f.focus(); } },
  h('span', { class: 'mcheck', 'aria-hidden': 'true' }, SS.model === m.id ? '✓' : ''), h('span', { class: 'grow' }, m.name), m.note && !/chip/.test(cls) ? h('span', { class: 'small muted' }, m.note) : null);
  const draw = () => {
    pop.innerHTML = '';
    const models = h('div', { class: 'mlist', role: 'menu', 'aria-label': 'Model' });
    models.append(h('div', { class: 'mhead' }, h('b', {}, 'Latest of each')),
      h('div', { class: 'mchips' }, ...d.aliases.map((a) => opt(a, 'chip mchip' + (SS.model === a.id ? ' on' : '')))));
    const fdesc = (d.aliases.find((a) => a.id === SS.model) || {}).note; if (fdesc) models.append(h('div', { class: 'small muted mnote' }, fdesc));
    if (cat.old) models.append(h('div', { class: 'small muted mnote' }, 'Update Hearth on this computer to pick exact and older models.'));
    else {
      for (const f of d.families) models.append(h('div', { class: 'mhead' }, h('b', {}, f.name), f.note ? h('span', { class: 'small muted' }, ' · ' + f.note) : null), ...f.models.map((m) => opt(m, 'popitem mitem')));
      if ((d.extra || []).length) models.append(h('div', { class: 'mhead' }, h('b', {}, 'Used before')), ...d.extra.map((m) => opt(m, 'popitem mitem')));
    }
    const eff = d.efforts.find((x) => x.id === SS.effort) || d.efforts[0];
    const seg = h('div', { class: 'mseg', role: 'radiogroup', 'aria-label': 'Effort' }, ...d.efforts.map((x) => h('button', { role: 'radio', 'aria-checked': String(x.id === SS.effort), class: x.id === SS.effort ? 'on' : '', tabindex: x.id === SS.effort ? '0' : '-1', 'data-eff': x.id,
      onclick: () => { setRunChoice(s, { effort: x.id }); draw(); const f = pop.querySelector('[data-eff="' + x.id + '"]'); if (f) f.focus(); } }, x.name)));
    seg.onkeydown = (e) => { if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return; e.preventDefault(); const i = d.efforts.findIndex((x) => x.id === SS.effort), n = d.efforts[(i + (e.key === 'ArrowRight' ? 1 : d.efforts.length - 1)) % d.efforts.length]; setRunChoice(s, { effort: n.id }); draw(); const f = pop.querySelector('[data-eff="' + n.id + '"]'); if (f) f.focus(); };
    pop.append(models, h('div', { class: 'meff' }, h('div', { class: 'mhead' }, h('b', {}, 'Effort')), seg, h('div', { class: 'small muted mnote', 'aria-live': 'polite' }, eff.note || (eff.id ? '' : 'What Claude Code uses'))));
    const cur = models.querySelector('.mitem[aria-checked="true"]'); if (cur) requestAnimationFrame(() => { if (cur.offsetTop > models.clientHeight - 40) models.scrollTop = cur.offsetTop - models.clientHeight / 2; });
  };
  pop.onkeydown = (e) => {
    if (e.key === 'Escape') { e.stopPropagation(); close(true); return; }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    const all = [...pop.querySelectorAll('[role="menuitemradio"]')], i = all.indexOf(document.activeElement); if (!all.length) return;
    e.preventDefault(); all[(i < 0 ? 0 : i + (e.key === 'ArrowDown' ? 1 : all.length - 1)) % all.length].focus();
  };
  draw(); document.body.append(pop); anchor.setAttribute('aria-expanded', 'true');
  const r = anchor.getBoundingClientRect(), w = pop.offsetWidth, ht = pop.offsetHeight;
  pop.style.left = Math.round(Math.max(8, Math.min(innerWidth - w - 8, r.left))) + 'px';
  pop.style.top = Math.round(r.top - ht - 8 > 8 ? r.top - ht - 8 : Math.min(innerHeight - ht - 8, r.bottom + 8)) + 'px';
  setTimeout(() => { document.addEventListener('mousedown', away, true); const f = pop.querySelector('[aria-checked="true"]') || pop.querySelector('button'); if (f) f.focus(); }, 0);
}
function composer() {
  const s = SS.sel;
  const ta = h('textarea', { id: 'composer-text', rows: 1, placeholder: isGuestMid(s.mid) ? 'Ask the host’s Claude… they approve it first' : SS.sending || remoteWorking() ? 'Claude is working. Type to queue a follow-up…' : s.isNew ? 'Describe what you want to do…' : 'Message Claude' });
  ta.value = drafts()[draftKey(s)] || '';
  const grow = () => { ta.style.height = 'auto'; ta.style.height = Math.min(220, ta.scrollHeight) + 'px'; };
  const menu = h('div', { class: 'slashmenu', hidden: true });
  const APP = [
    ['clear', 'Start fresh in this project, like /clear (this chat stays in the list)', () => clearChat()], ['new', 'Start a new chat', () => newChat()], ['changes', 'See and save what changed', () => openTools(s, 'changes')], ['notes', 'Edit the project notes (CLAUDE.md)', () => openTools(s, 'notes')],
    ['skills', 'Find and use skills', () => openTools(s, 'skills')], ['plugins', 'Add plugins', () => openTools(s, 'plugins')], ['connections', 'Connect Claude to other tools', () => openTools(s, 'connections')], ['plan', 'Plan only: Claude suggests, changes nothing', () => { SS.mode = 'plan'; drawPane(); }],
    ['opus', 'Use the latest Opus', () => { setRunChoice(s, { model: 'opus' }); toast('Model: Opus (latest)'); }], ['sonnet', 'Use the latest Sonnet', () => { setRunChoice(s, { model: 'sonnet' }); toast('Model: Sonnet (latest)'); }], ['haiku', 'Use the latest Haiku', () => { setRunChoice(s, { model: 'haiku' }); toast('Model: Haiku (latest)'); }],
    ['model', 'Pick the model and effort', () => { const b = document.querySelector('.modelbtn'); if (b) openModelPicker(b, s); }],
    ['talk', 'Talk with your voice', () => startVoice()]].filter(([n]) => s.id || n === 'skills' || n === 'plugins' || n === 'connections' || n === 'plan' || n === 'opus' || n === 'sonnet' || n === 'haiku' || n === 'model' || n === 'new');
  const pick = (n, fn) => { if (fn) { ta.value = ''; menu.hidden = true; grow(); fn(); return; } ta.value = '/' + n + ' '; menu.hidden = true; ta.focus(); grow(); };
  const showMenu = async () => {
    const m = /^\/(\S*)$/.exec(ta.value);
    if (!m) { menu.hidden = true; return; }
    if (!SS.cmds || SS.cmds.key !== s.mid + '|' + s.cwd) { SS.cmds = { key: s.mid + '|' + s.cwd, list: [] }; try { SS.cmds.list = await cm.relay(s.mid, 'GET', '/commands?cwd=' + encodeURIComponent(s.cwd || '')); } catch { /* none */ } }
    const q = m[1].toLowerCase(), hits = [...APP.map(([name, desc, fn]) => ({ name, desc, fn })), ...SS.cmds.list.filter((x) => !APP.some((a) => a[0] === x.name))].filter((x) => x.name.toLowerCase().includes(q)).slice(0, 9);
    menu.innerHTML = ''; hits.forEach((x) => menu.append(h('div', { class: 'sitem', onmousedown: (e) => { e.preventDefault(); pick(x.name, x.fn); } }, h('b', {}, '/' + x.name), h('span', { class: 'small muted' }, ' ' + (x.desc || '')))));
    menu.hidden = !hits.length;
  };
  ta.oninput = () => { grow(); showMenu(); saveDraft(s, ta.value); };
  ta.onkeydown = (e) => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); submit(); } };
  const submit = () => {
    const refs = SS.files.map((f) => '\n@' + f.path).join('');
    const t = (ta.value.trim() + refs).trim();
    if (!t || SS.uploading) return;
    if (shIsShared(s) && shChoice(s) !== 'mine' || isGuestMid(s.mid)) { ta.value = ''; saveDraft(s, ''); grow(); if (shRoute(s, t)) return; ta.value = t; return; }
    if (/^\/clear\s*$/i.test(t)) { ta.value = ''; saveDraft(s, ''); grow(); clearChat(); return; }
    ta.value = ''; saveDraft(s, ''); SS.files = []; renderFiles(); grow();
    if (SS.sending || remoteWorking()) { SS.queue.push(t); renderLive(); if (!SS.sending) refreshBusy(); } else sendMsg(t);
  };
  const sel = (opts, cur, fn) => h('select', { class: 'sel', onchange: (e) => fn(e.target.value) }, opts.map(([v, l]) => h('option', { value: v, selected: v === cur }, l)));
  const box = h('div', { class: 'composer' }, h('div', { class: 'cbox' }, menu, h('div', { id: 'files', class: 'files' }), ta,
    h('div', { class: 'row cfoot' },
      ...(isGuestMid(s.mid) ? [] : [sel([['auto', 'Auto'], ['acceptEdits', 'Edits'], ['plan', 'Plan only'], ['manual', 'Ask me'], ['bypassPermissions', 'Full auto']], SS.mode, (v) => { SS.mode = v; saveChatPrefs(s.id); pushRunPrefs(s); drawPane(); setChatAuto(v === 'bypassPermissions'); }),
      modelButton(s)]),
      h('div', { class: 'grow' }),
      improveBtn(s, ta, grow),
      SS.sending || remoteRunning() ? ibtn('stop', 'Stop Claude', stopClaude, 'ghost sm') : null,
      (() => { const b = ibtn('send', SS.sending || remoteWorking() ? 'Queue this message' : 'Send (Enter)', submit, 'primary sm'); b.id = 'send'; return b; })())));
  if (SS.mode === 'bypassPermissions') box.append(h('div', { class: 'small err', style: 'margin-top:6px' }, 'Full auto lets Claude run any command on this computer without asking.'));
  box.ondragover = (e) => e.preventDefault();
  box.ondrop = (e) => { e.preventDefault(); for (const f of e.dataTransfer.files) addFile(f); ta.focus(); };
  ta.onpaste = (e) => { const imgs = [...(e.clipboardData ? e.clipboardData.files : [])].filter((f) => f.type.startsWith('image/')); if (imgs.length) { e.preventDefault(); imgs.forEach(addFile); } };
  setTimeout(renderFiles, 0);
  return box;
}

/* The prompt improver: a button next to Send that rewrites what you typed with more structure (Haiku). You read it, and send it yourself.
   Settings → Safety: Off (no button), Button (this), or Always (the server improves every prompt as it is sent). */
const IMP = { mode: {}, at: {} };
async function improveMode(mid) {
  if (IMP.mode[mid] && Date.now() - IMP.at[mid] < 60000) return IMP.mode[mid];
  try { const d = await cm.relay(mid, 'GET', '/admin/safety'); IMP.mode[mid] = d.improve || 'button'; } catch { IMP.mode[mid] = IMP.mode[mid] || 'off'; }   // an older server has no improver
  IMP.at[mid] = Date.now(); return IMP.mode[mid];
}
function improveBtn(s, ta, grow) {
  if (isGuestMid(s.mid)) return null;
  let before = null;
  const b = h('button', { class: 'ghost sm improve', hidden: true, title: 'Rewrite your prompt with more structure so Claude understands it better. You still send it yourself.' }, icon('sparkle'), h('span', {}, 'Improve'));
  const label = (t) => { b.lastChild.textContent = t; };
  improveMode(s.mid).then((m) => { b.hidden = m !== 'button'; });
  ta.addEventListener('input', () => { if (before !== null && ta.value !== before.improved) { before = null; label('Improve'); } });   // you edited it: the undo is gone
  b.onclick = async () => {
    if (before) { ta.value = before.text; before = null; label('Improve'); grow(); ta.focus(); return; }
    const text = ta.value.trim(); if (!text) { toast('Write a prompt first, then improve it.'); return; }
    b.disabled = true; label('Improving…');
    try { const r = await cm.relay(s.mid, 'POST', '/improve', { text }); before = { text: ta.value, improved: r.text }; ta.value = r.text; grow(); saveDraft(s, ta.value); label('Undo'); ta.focus(); }
    catch (e) { label('Improve'); toast(clean(e)); }
    b.disabled = false;
  };
  return b;
}

async function loadProjects(mid) {
  try { SS.projects[mid] = await cm.relay(mid, 'GET', '/projects'); } catch { SS.projects[mid] = { root: null, projects: [] }; }
  if (SS.sel && SS.sel.isNew && SS.sel.mid === mid) renderMsgs();
}
/** Where should this chat run? Your own computers first; a server only when you pick it. */
function computerPicker(s) {
  if (SS.machines.length < 2) return null;
  const pick = (m) => { s.mid = m.id; SS.mid = m.id; s.cwd = ''; if (!m.secure) localStorage.setItem('cm.lastMachine', m.id); SS.projects[m.id] = SS.projects[m.id] || null; const own = (SS.live[m.id] || []).filter((x) => x.cwd).sort((a, b) => b.mtime - a.mtime)[0]; if (!m.secure && own) s.cwd = own.cwd; renderMsgs(); };
  return h('div', { class: 'stack', style: 'align-items:center;gap:8px' }, h('div', { class: 'muted small' }, 'Where should it run?'),
    h('div', { class: 'row wrap', style: 'justify-content:center' }, [...SS.machines].sort((a, b) => Number(!!a.secure) - Number(!!b.secure)).map((m) => chip(m.name, s.mid === m.id, () => pick(m)))),
    (SS.machines.find((m) => m.id === s.mid) || {}).secure ? h('div', { class: 'small muted' }, 'Runs on the server, so it keeps going when your computer is off.') : null);
}
const TALK_IDEAS = ['Help me think through an idea', 'Explain something to me simply', 'What should I learn next?', 'Brainstorm names for a project'];
/** New chat: pick "Coding" (a project folder, full model) or "Talk" (no project, cheap Haiku model, cannot edit files). */
function newChatIntro() {
  const s = SS.sel;
  const kindRow = h('div', { class: 'row', style: 'justify-content:center' },
    chip('Coding', s.kind !== 'talk', () => { s.kind = 'code'; renderMsgs(); }), chip('Talk', s.kind === 'talk', () => { s.kind = 'talk'; renderMsgs(); }));
  if (s.kind === 'talk') {
    return h('div', { class: 'intro' }, h('div', { html: sparkSVG(46) }), h('h2', {}, "What's on your mind?"), kindRow, computerPicker(s),
      h('div', { class: 'muted small', style: 'max-width:460px' }, 'Just a conversation. It uses the cheaper Haiku model and cannot change files, so it costs far fewer tokens.'),
      h('div', { class: 'row wrap', style: 'justify-content:center;max-width:640px;margin-top:10px' }, TALK_IDEAS.map((t) => h('button', { class: 'chip', onclick: () => { const ta = $('#composer-text'); ta.value = t; ta.focus(); } }, t))));
  }
  const body = codingIntro();
  body.insertBefore(kindRow, body.children[2] || null);
  return body;
}
function codingIntro() {
  const s = SS.sel;
  const info = SS.projects[s.mid];
  if (!info) loadProjects(s.mid);
  if (info && info.root) return serverIntro(s, info);
  const picker = computerPicker(s);
  const path = h('input', { value: s.cwd, placeholder: '/path/to/project', oninput: (e) => { s.cwd = e.target.value.trim(); SS.lastCwd = s.cwd; (SS.lastCwdBy = SS.lastCwdBy || {})[s.mid] = s.cwd; }, style: 'font-family:ui-monospace,monospace' });
  const m = SS.machines.find((x) => x.id === s.mid);
  const row = h('div', { class: 'row', style: 'width:100%;max-width:560px' }, h('div', { class: 'grow' }, path),
    m && m.local ? h('button', { class: 'ghost', onclick: async () => { const p = await cm.pickFolder(); if (p) { s.cwd = p; SS.lastCwd = p; path.value = p; } } }, 'Browse…') : null);
  return h('div', { class: 'intro' }, h('div', { html: sparkSVG(46) }), h('h2', {}, 'What should we work on?'), picker,
    h('div', { class: 'muted small' }, 'Project folder'), row,
    branchPicker(s),
    h('div', { class: 'row wrap', style: 'justify-content:center;max-width:560px' }, projects().slice(0, 4).map((p) => chip(folderName(p), s.cwd === p, () => { s.cwd = p; SS.lastCwd = p; path.value = p; }))),
    h('div', { class: 'row wrap', style: 'justify-content:center;max-width:640px;margin-top:10px' }, [...SUGGEST.map((t) => [t, t]), ...GUIDED, ...(SS.templates || []).map((x) => [x.name, x.text])].map(([n, t]) => h('button', { class: 'chip', title: t, onclick: () => { const ta = $('#composer-text'); ta.value = t; ta.focus(); } }, n)).concat([h('button', { class: 'chip ghost', title: 'Keep what is in the message box as a starting point for new chats', onclick: saveTemplate }, '+ Save the message as a template')])));
  loadTemplates();
}

/** "Separate branch": the new chat works in its own git worktree on a new branch, so several chats can change one project at once. */
function branchPicker(s) {
  const nameIn = h('input', { value: s.wtBranch || '', placeholder: 'Branch name (optional)', style: 'font-family:ui-monospace,monospace', oninput: (e) => { s.wtBranch = e.target.value; } });
  return h('div', { class: 'stack', style: 'align-items:center;gap:6px;max-width:560px;width:100%' },
    h('div', { class: 'row', style: 'gap:10px;align-items:center' }, toggle(!!s.worktree, () => { s.worktree = !s.worktree; renderMsgs(); }), h('b', {}, 'Separate branch')),
    h('div', { class: 'muted small', style: 'text-align:center' }, 'Claude works in its own copy of the project on a new branch, so several chats can work at once. Merge it when done.'),
    s.worktree ? nameIn : null);
}
/** A server that manages one projects folder: pick a project in it, or create a new one. */
/** The computers linked to the server, as buttons: Auto, the Server, and each of your own computers (with a dot when it is online). */
function loadComputers(mid) { if (SS.computersFor === mid && Date.now() - (SS.computersAt || 0) < 15000) return; SS.computersFor = mid; SS.computersAt = Date.now(); cm.relay(mid, 'GET', '/computers').then((l) => { SS.computers = l || []; if (SS.sel && SS.sel.mid === mid && (!SS.rightOff || (SS.sel && SS.sel.isNew))) drawPane(); }).catch(() => { SS.computers = []; }); }
function runChips(cur, pick, withAuto = true) {
  if (SS.sel) loadComputers(SS.sel.mid);
  const pcs = (SS.computers || []).filter((c) => c.kind === 'computer');
  return [withAuto ? chip('Auto', cur === 'auto', () => pick('auto')) : null, chip('Server', cur === 'vps', () => pick('vps')), ...pcs.map((c) => chip((c.online ? '● ' : '○ ') + c.name, cur === c.id || (cur === 'laptop' && false), () => pick(c.id)))].filter(Boolean);
}
function runOnPicker(s) {
  const mm = SS.machines.find((x) => x.id === s.mid); if (!mm || !mm.secure) return null;
  loadComputers(s.mid);
  if (!(SS.computers || []).some((c) => c.kind === 'computer')) return null;
  return h('div', { class: 'stack', style: 'align-items:center;gap:6px' }, h('div', { class: 'muted small' }, 'Which computer should work on it?'), h('div', { class: 'row wrap', style: 'justify-content:center' }, runChips(SS.runOn || 'vps', (v) => { SS.runOn = v; renderMsgs(); }, false)));
}
/** Server options (root chats, working outside the projects folder), asked once per server. */
function serverOpts(mid) {
  SS.sopts = SS.sopts || {};
  if (SS.sopts[mid] === undefined) { SS.sopts[mid] = null; cm.relay(mid, 'GET', '/admin/options').then((o) => { SS.sopts[mid] = o; if (SS.sel && SS.sel.isNew && SS.sel.mid === mid) renderMsgs(); }).catch(() => { SS.sopts[mid] = false; }); }
  return SS.sopts[mid] || null;
}
/** Browse the folders of the server, pick one to work in, or make a new one. */
function openServerBrowser(s) {
  const mid = s.mid, over = h('div', { class: 'overlay' }), box = h('div', { class: 'modal browser' });
  let cur = null, hidden = false;
  const close = () => over.remove();
  const err = h('div', { class: 'small err' }), list = h('div', { class: 'blist' }), where = h('div', { class: 'mono small ellip' }), nameIn = h('input', { placeholder: 'New folder name' });
  const load = async (p) => {
    try {
      const r = await cm.relay(mid, 'GET', '/fs?path=' + encodeURIComponent(p || '') + (hidden ? '&hidden=1' : '')); cur = r; err.textContent = '';
      where.textContent = r.path; where.title = r.path; list.innerHTML = '';
      if (r.parent) list.append(h('button', { class: 'bitem up', onclick: () => load(r.parent) }, '↑ ..'));
      for (const d of r.dirs) list.append(h('button', { class: 'bitem', onclick: () => load(d.path) }, h('span', {}, '📁 ' + d.name), d.git ? h('span', { class: 'small muted' }, 'git') : null));
      if (!r.dirs.length) list.append(h('div', { class: 'small muted', style: 'padding:10px' }, 'No folders in here.'));
    } catch (e) { err.textContent = clean(e); }
  };
  const mk = async () => {
    const n = nameIn.value.trim(); if (!n || !cur) return;
    try { const r = await cm.relay(mid, 'POST', '/fs/mkdir', { path: cur.path, name: n }); nameIn.value = ''; await load(r.path); } catch (e) { err.textContent = clean(e); }
  };
  nameIn.onkeydown = (e) => { if (e.key === 'Enter') mk(); };
  box.append(h('div', { class: 'row' }, h('h3', { class: 'grow' }, 'Pick a folder on the server'), h('button', { class: 'ghost sm', onclick: close }, 'Close')), where, list,
    h('div', { class: 'row' }, h('div', { class: 'grow' }, nameIn), h('button', { class: 'ghost sm', onclick: mk }, 'Make folder')),
    h('div', { class: 'row wrap' }, chip('Show hidden folders', hidden, () => { hidden = !hidden; load(cur && cur.path); }), h('div', { class: 'grow' }),
      h('button', { class: 'primary', onclick: () => { if (!cur) return; s.cwd = cur.path; SS.lastCwd = cur.path; close(); renderMsgs(); } }, 'Work in this folder')), err);
  over.append(box); over.onclick = (e) => { if (e.target === over) close(); }; document.body.append(over);
  load(s.cwd || '');
}
function serverIntro(s, info) {
  const so = serverOpts(s.mid);
  const nameIn = h('input', { placeholder: 'New project name, e.g. budget-app' }), err = h('div', { class: 'small err' });
  const go = async () => {
    try { const r = await cm.relay(s.mid, 'POST', '/projects', { name: nameIn.value.trim() }); s.cwd = r.path; SS.lastCwd = r.path; SS.projects[s.mid] = null; SS.newProj = false; err.textContent = ''; const t = $('#composer-text'); if (t) t.focus(); renderMsgs(); }
    catch (e) { err.textContent = clean(e); }
  };
  nameIn.onkeydown = (e) => { if (e.key === 'Enter') go(); };
  const listed = info.projects.slice(0, 8), known = listed.some((p) => p.path === s.cwd);
  return h('div', { class: 'intro' }, h('div', { html: sparkSVG(46) }), h('h2', {}, 'What should we build?'), computerPicker(s), runOnPicker(s),
    h('div', { class: 'row wrap', style: 'justify-content:center;max-width:620px' }, ...listed.map((p) => chip(p.name, s.cwd === p.path && !SS.newProj, () => { s.cwd = p.path; SS.lastCwd = p.path; SS.newProj = false; renderMsgs(); })),
      chip('+ New project', !!SS.newProj, () => { SS.newProj = !SS.newProj; renderMsgs(); if (SS.newProj) setTimeout(() => nameIn.focus(), 0); }),
      so && so.outside !== false ? chip('Other folder…', !!s.cwd && !known, () => openServerBrowser(s)) : null,
      so && so.root && so.rootReady && so.rootReady.ok ? chip('Run as root', !!s.root, () => { s.root = !s.root; renderMsgs(); }) : null),
    SS.newProj ? h('div', { class: 'row', style: 'width:100%;max-width:460px' }, h('div', { class: 'grow' }, nameIn), h('button', { class: 'primary', onclick: go }, 'Create')) : null, err,
    branchPicker(s),
    s.cwd && !known ? h('div', { class: 'small muted mono ellip', style: 'max-width:560px', title: s.cwd }, s.cwd) : null,
    !s.cwd && !listed.length ? h('div', { class: 'small muted' }, 'Make a project first, then describe what you want.') : null,
    so && so.root && so.rootReady && !so.rootReady.ok ? h('div', { class: 'small err', style: 'max-width:520px;text-align:center' }, 'Root chats are switched on, but not possible yet: ' + so.rootReady.why) : null,
    s.root ? h('div', { class: 'small err' }, 'Root chat: Claude gets full administrator rights on this server and knows it. Be sure of what you ask.') : null);
}

// ───────── messages ─────────
const base = (p) => String(p || '').split('/').pop();
function toolSummary(t) {
  const i = t.input || {};
  if (t.name === 'Bash') return i.description || String(i.command || '').split('\n')[0];
  if (i.file_path) return base(i.file_path);
  return String(t.text || '').replace(new RegExp('^' + t.name + '\\s*'), '');
}
const diffEl = (oldS, newS) => {
  const d = h('div', { class: 'diff' });
  if (oldS) oldS.split('\n').forEach((l) => d.append(h('div', { class: 'del' }, '- ' + l)));
  if (newS) newS.split('\n').forEach((l) => d.append(h('div', { class: 'add' }, '+ ' + l)));
  return d;
};
function toolBody(t) {
  const i = t.input || {}, b = h('div', { class: 'tbody' });
  if (t.name === 'TodoWrite') (i.todos || []).forEach((x) => b.append(h('div', { class: 'todo' + (x.status === 'completed' ? ' done' : '') }, (x.status === 'completed' ? '☑ ' : x.status === 'in_progress' ? '▶ ' : '☐ ') + (x.content || ''))));
  else if (t.name === 'Bash') b.append(h('pre', { class: 'cmd' }, '$ ' + (i.command || '')));
  else if (t.name === 'Edit') b.append(h('div', { class: 'small muted' }, i.file_path), diffEl(i.old_string, i.new_string));
  else if (t.name === 'MultiEdit') { b.append(h('div', { class: 'small muted' }, i.file_path)); (i.edits || []).forEach((e) => b.append(diffEl(e.old_string, e.new_string))); }
  else if (t.name === 'Write') b.append(h('div', { class: 'small muted' }, i.file_path), h('pre', { class: 'out' }, i.content || ''));
  else b.append(h('pre', { class: 'out' }, Object.entries(i).map(([k, v]) => k + ': ' + v).join('\n')));
  if (t.result) b.append(h('pre', { class: 'out' + (t.error ? ' bad' : '') }, t.result));
  return b;
}
function toolCard(t, key) {
  const d = h('details', { class: 'tool' + (t.error ? ' bad' : '') });
  d.open = SS.open.has(key);
  d.ontoggle = () => { if (d.open) SS.open.add(key); else SS.open.delete(key); };
  const status = t.result === undefined ? h('span', { class: 'spin', title: 'Running' }) : h('span', { class: t.error ? 'bad' : 'okc' }, t.error ? 'failed' : /^(Edit|MultiEdit|Write|NotebookEdit)$/.test(t.name || '') ? 'applied' : 'done');
  d.append(h('summary', {}, h('span', { class: 'tname' }, t.name || 'Tool'), h('span', { class: 'tsum ellip' }, toolSummary(t)), tsEl(t.ts), status), toolBody(t));
  return d;
}
const assistantEl = (text) => {
  const d = h('div', { class: 'md' }); d.append(md(text));
  d.append(h('button', { class: 'ghost sm readrep', title: 'Read this reply aloud', 'aria-label': 'Read this reply aloud', onclick: (e) => { const b = e.currentTarget; if (speechSynthesis.speaking) { speechSynthesis.cancel(); b.textContent = 'Read'; return; } const u = new SpeechSynthesisUtterance(String(text).replace(/```[\s\S]*?```/g, ' code block. ').replace(/[*_`#>]/g, '').slice(0, 3900)); u.onend = () => { b.textContent = 'Read'; }; b.textContent = 'Stop'; speechSynthesis.speak(u); } }, 'Read'));
  d.append(h('button', { class: 'ghost sm copyrep', title: 'Copy this reply', 'aria-label': 'Copy this reply', onclick: async (e) => { const b = e.currentTarget; try { await navigator.clipboard.writeText(text); b.textContent = 'Copied'; setTimeout(() => { b.textContent = 'Copy'; }, 1200); } catch { toast('Could not copy.'); } } }, 'Copy'));
  return d;
};

function renderMsgs() {
  const col = $('#col');
  if (!col) return;
  const box = $('#msgs'), stick = box.scrollHeight - box.scrollTop - box.clientHeight < 120;
  col.innerHTML = '';
  if (SS.sel && SS.sel.isNew && !SS.msgs.length && !SS.sending) col.append(newChatIntro());
  if (SS.more && SS.sel && SS.sel.id) col.append(h('button', { class: 'ghost sm earlier', onclick: (e) => { e.currentTarget.disabled = true; e.currentTarget.textContent = 'Loading…'; loadEarlier(); } }, 'Show earlier messages'));
  let tools = null;
  const key = SS.sel ? (SS.sel.id || 'new') : '', before = SS.shown && SS.shown.key === key ? SS.shown.n : -1;   // messages that are new since the last drawing glide in
  SS.msgs.forEach((m, i) => {
    const fresh = before >= 0 && i >= before ? ' fresh' : '';
    if (m.role === 'tool' && isPlanTool(m)) { loadPlan(); return; }   // the plan card above the message box shows these
    if (m.role === 'tool') { if (!tools) { tools = h('div', { class: 'tools' + fresh }); col.append(tools); } tools.append(toolCard(m, 'm' + i)); return; }
    tools = null;
    if (m.role === 'meta') { col.append(h('div', { class: 'meta' }, m.text)); return; }
    if (m.role === 'user') col.append(m.own ? h('div', { class: 'rmmsg' }, h('div', { class: 'small muted' }, m.name), h('div', { class: 'msg user' + fresh, style: 'align-self:auto;max-width:100%' }, m.text, tsEl(m.ts))) : h('div', { class: 'msg user' + (m.pending ? ' pending' : '') + fresh }, ...userBody(m.text), tsEl(m.ts)));
    else { const el = assistantEl(m.text); if (m.ts) el.append(tsEl(m.ts)); if (fresh) el.classList.add('fresh'); if (m.own) { const w = h('div', { class: 'rmmsg claude' }, h('div', { class: 'small muted' }, m.name + ' · own account'), el); col.append(w); } else col.append(el); }
  });
  SS.shown = { key, n: SS.msgs.length };
  col.append(h('div', { id: 'live' }));
  if (false) col.append(h('div', { class: 'small muted' }, (SS.lastRun.error ? 'Stopped' : 'Done') + (SS.lastRun.ms ? ' in ' + (SS.lastRun.ms >= 60000 ? Math.floor(SS.lastRun.ms / 60000) + 'm ' + Math.round(SS.lastRun.ms % 60000 / 1000) + 's' : Math.round(SS.lastRun.ms / 1000) + 's') : '')));
  if (SS.chatErr) col.append(h('div', { class: 'small err' }, SS.chatErr));
  renderLive();
  if (stick || SS.sending) box.scrollTop = box.scrollHeight;
}
let liveQueued = false;
function scheduleLive() { if (!liveQueued) { liveQueued = true; requestAnimationFrame(() => { liveQueued = false; renderLive(); }); } }
function renderLive() {
  const live = $('#live');
  if (!live) return;
  const box = $('#msgs'), stick = box.scrollHeight - box.scrollTop - box.clientHeight < 140;
  live.innerHTML = '';
  let tools = null;
  SS.parts.forEach((p, i) => {
    if (p.type === 'tool' && isPlanTool(p)) { loadPlan(); return; }   // a step changed: the plan card updates
    if (p.type === 'tool') { if (!tools) { tools = h('div', { class: 'tools' }); live.append(tools); } tools.append(toolCard(p, 'l' + (p.id || i))); }
    else { tools = null; live.append(assistantEl(p.text)); }
  });
  if ((SS.sending && !SS.parts.length) || remoteWorking()) live.append(workingEl());
  for (const q of SS.queue) live.append(h('div', { class: 'msg user queued' }, q, h('div', { class: 'small muted' }, 'queued')));
  if (SS.chatErr) live.append(h('div', { class: 'small err' }, SS.chatErr));
  if (stick) box.scrollTop = box.scrollHeight;
}

function sendMsg(text) {
  if (toyEgg(text)) return;
  if (toyOn('sounds')) toySound('send');
  const s = SS.sel, sid = rand();
  if (s.id) { const mid = machineFor(s.id, s.mid); if (mid !== s.mid) { s.mid = mid; SS.mid = mid; } }
  if (s.isNew && s.kind !== 'talk' && !s.cwd) { SS.chatErr = 'Choose a project folder first.'; renderMsgs(); return; }
  const mm = SS.machines.find((x) => x.id === s.mid);
  if (mm && !mm.secure) localStorage.setItem('cm.lastMachine', mm.id);
  const run = { parts: [] };
  if (s.id) RUNS.set(s.id, run);
  SS.sending = true; SS.parts = run.parts; SS.chatErr = null; SS.lastRun = null; SS.msgs.push({ role: 'user', text, pending: true });
  const mine = { text, sel: s, id: s.id || null, at: Date.now() };
  (SS.unsent = SS.unsent || []).push(mine);
  drawPane();
  const viewing = () => sameChat(SS.sel, s) && SS.sel.id === s.id;
  const unqueue = () => { SS.unsent = (SS.unsent || []).filter((u) => u !== mine); SS.msgs = SS.msgs.filter((m) => !(m.pending && m.text === text)); };
  let gotAny = false;
  /** It did not go through: the message leaves the chat, comes back into the box (when the box is empty) and the reason shows. */
  const giveBack = (why) => {
    unqueue();
    if (viewing()) { SS.chatErr = why; setTimeout(() => { const t = $('#composer-text'); if (t && !t.value) { t.value = text; t.dispatchEvent(new Event('input')); } }, 0); }
  };
  const finish = async (busy, failed) => {
    if (!chatHandlers[sid]) return;
    delete chatHandlers[sid];
    if (failed) giveBack(failed);
    if (s.id && RUNS.get(s.id) === run) RUNS.delete(s.id);
    if (busy) { qOf(s).unshift(text); unqueue(); }   // Claude is working on this chat from somewhere else: wait for it, then send
    if (viewing()) {
      SS.sending = false; SS.parts = [];
      toyDone();
      await loadMsgs(false);
      SS.perms = SS.perms.filter((p) => p.ev.session !== s.id);
      drawPane(); renderMsgs();
    }
    loadList();
    if (busy) { refreshBusy(); return; }
    const q = qOf(s);
    if (q.length && viewing()) sendMsg(q.shift());
  };
  chatHandlers[sid] = (ev) => {
    const live = viewing();
    if (ev.t !== 'end') gotAny = true;
    if (ev.t === 'queued') { toast(ev.online ? `Sent to ${ev.to}. It runs there now.` : 'Queued. It runs on your laptop when it is online.'); return; }
    if (ev.t === 'session') { if (!s.id) { s.id = ev.id; s.isNew = false; saveChatPrefs(ev.id); s.title = text.slice(0, 70); RUNS.set(ev.id, run); { const nq = QUEUES.get('new') || []; QUEUES.set(ev.id, nq); if (QUEUES.get('new') === nq) QUEUES.delete('new'); } (SS.unsent || []).forEach((u) => { if (u.sel === s) u.id = ev.id; }); drawSide(); } return; }
    if (ev.t === 'delta') { const last = run.parts[run.parts.length - 1]; if (last && last.type === 'text') last.text += ev.text; else run.parts.push({ type: 'text', text: ev.text }); }
    else if (ev.t === 'tool') run.parts.push({ type: 'tool', id: ev.id, name: ev.name, input: ev.input, text: ev.text });
    else if (ev.t === 'result') { const t = run.parts.find((p) => p.type === 'tool' && p.id === ev.id); if (t) { t.result = ev.text; t.error = ev.error; } }
    else if (ev.t === 'done') { if (live) { SS.lastRun = { sid: s.id, ms: ev.ms, error: ev.error }; if (ev.error && ev.text) SS.chatErr = ev.text; } }
    else if (ev.t === 'fail') { if (/still working on this chat/i.test(ev.text || '')) { finish(true); return; } finish(false, (ev.text || 'It did not go through.') + ' Your message is back in the box.'); return; }
    else if (ev.t === 'end') { finish(false, gotAny ? undefined : 'The server did not answer. Your message is back in the box, send it again.'); return; }
    if (live) scheduleLive();
  };
  cm.send(s.mid, s.id || null, text, SS.mode, false, sid, { run: s.isNew && SS.runOn && SS.runOn !== 'vps' && (SS.machines.find((x) => x.id === s.mid) || {}).secure ? SS.runOn : undefined, cwd: s.isNew && s.kind !== 'talk' ? s.cwd : undefined, kind: s.isNew && s.kind === 'talk' ? 'talk' : undefined, root: s.isNew && s.root ? true : undefined, worktree: s.isNew && s.kind !== 'talk' && s.worktree ? { branch: String(s.wtBranch || '').trim() || undefined } : undefined, model: SS.model || '', effort: SS.effort || '' })
    .catch((e) => { finish(false, clean(e) + ' Your message is back in the box.'); });
}

function startVoice() {
  if (SS.voice || !SS.sel || !SS.sel.id) return;
  SS.voice = new Voice(SS.pane, SS.sel.mid, SS.sel, SS.mode, { onClose: () => { SS.voice = null; loadMsgs(false); } });
  SS.voice.open();
}

// ───────── approvals and heads-ups ─────────
/* The plan: Claude's checklist for the newest message (made with its task tools), above the composer. A check for every
   step that is done, a turning ring for the one it works on now, an empty ring for what is still to come. Read again
   every 2 seconds while Claude works; folded to one line once everything is done (click to open it again). */
const PLAN = { sid: null, items: [], at: 0, open: null, busy: false };
const PLAN_TOOLS = new Set(['TaskCreate', 'TaskUpdate', 'TaskList', 'TaskGet', 'TodoWrite']);
/** The steps of the plan (and loading its tools) are shown in the plan card, not as tool calls in the chat. */
const isPlanTool = (t) => PLAN_TOOLS.has(t.name) || (t.name === 'ToolSearch' && /Task(Create|Update)|TodoWrite/.test(JSON.stringify(t.input || {}) + (t.text || '')));
async function loadPlan(force) {
  const s = SS.sel; if (!s || !s.id || isGuestMid(s.mid)) { if (PLAN.items.length) { PLAN.items = []; renderPlan(); } return; }
  if (PLAN.busy || (!force && PLAN.sid === s.id && Date.now() - PLAN.at < 1800)) return;
  PLAN.busy = true;
  try {
    const r = await cm.relay(s.mid, 'GET', `/sessions/${s.id}/plan`);
    const items = Array.isArray(r && r.items) ? r.items : [];
    if (SS.sel && SS.sel.id === s.id) { if (PLAN.sid !== s.id) PLAN.open = null; PLAN.sid = s.id; const changed = JSON.stringify(items) !== JSON.stringify(PLAN.items); PLAN.items = items; if (changed) renderPlan(); }
  } catch { /* an older server has no plans: nothing to show */ }
  PLAN.busy = false; PLAN.at = Date.now();
}
function renderPlan() {
  const box = $('#plan'); if (!box) return;
  const s = SS.sel, items = s && PLAN.sid === s.id ? PLAN.items : [];
  box.innerHTML = '';
  if (!items.length) return;
  const done = items.filter((x) => x.status === 'completed').length, all = done === items.length;
  const open = PLAN.open == null ? !all : PLAN.open;
  const step = (x) => h('li', { class: 'pstep ' + (x.status === 'completed' ? 'done' : x.status === 'in_progress' ? 'now' : 'todo') },
    h('span', { class: 'pmark', 'aria-hidden': 'true', html: x.status === 'completed' ? '<svg viewBox="0 0 16 16"><path d="M4 8.5l2.6 2.5L12 5.5"/></svg>' : '' }),
    h('span', { class: 'ptext' }, x.text), h('span', { class: 'sr' }, x.status === 'completed' ? ' (done)' : x.status === 'in_progress' ? ' (working on it)' : ''));
  const now = items.find((x) => x.status === 'in_progress');
  box.append(h('div', { class: 'plancard' + (open ? ' open' : '') },
    h('button', { class: 'planhead', 'aria-expanded': String(open), onclick: () => { PLAN.open = !open; renderPlan(); } },
      h('span', { class: 'label' }, 'Plan'), h('span', { class: 'small muted grow ellip' }, all ? 'All ' + items.length + ' steps done' : done + ' of ' + items.length + ' done' + (now && !open ? ' · ' + now.text : '')),
      h('span', { class: 'planbarfill', style: '--p:' + Math.round(done / items.length * 100) + '%' }), h('span', { class: 'chev' + (open ? ' up' : '') }, '⌄')),
    open ? h('ol', { class: 'plansteps' }, ...items.map(step)) : null));
}
setInterval(() => {
  if (typeof tab === 'undefined' || tab !== 'sessions' || !SS.sel || !SS.sel.id) return;
  const me = allSessions().find((x) => x.id === SS.sel.id) || {};
  const working = SS.sending || remoteWorking() || !!(me.running || me.busy);
  if (working || PLAN.sid !== SS.sel.id || Date.now() - PLAN.at > 20000) loadPlan();   // quick while Claude works, now and then otherwise
}, 2000);

function renderPerms() {
  const box = $('#perms');
  if (!box) return;
  box.innerHTML = '';
  const s = SS.sel;
  for (const p of SS.perms.filter((x) => s && x.ev.session === s.id)) {
    if (p.ev.kind === 'question') { box.append(questionCard(p)); continue; }
    if (p.ev.kind === 'request') { box.append(requestCard(p)); continue; }
    if (p.ev.kind === 'limit') { box.append(limitAskCard(p)); continue; }
    box.append(permCard(p));
  }
}
const diffLines = (a, b) => [...String(a || '').split('\n').map((l) => h('div', { class: 'dl del' }, '- ' + l)), ...String(b || '').split('\n').map((l) => h('div', { class: 'dl add' }, '+ ' + l))];
/** What Claude wants to do, shown like in a terminal: the command, or the lines that change. */
function permPreview(ev) {
  const i = ev.input || {}, t = ev.tool || '';
  if (t === 'Bash' && i.command) return h('pre', { class: 'pcode' }, '$ ' + i.command);
  if ((t === 'Edit' || t === 'NotebookEdit') && (i.old_string != null || i.new_string != null)) return h('div', { class: 'pcode' }, h('div', { class: 'dl file' }, i.file_path || ''), ...diffLines(i.old_string, i.new_string));
  if (t === 'MultiEdit' && i.edits) return h('div', { class: 'pcode' }, h('div', { class: 'dl file' }, i.file_path || ''), ...i.edits.flatMap((e) => diffLines(e.old_string, e.new_string)));
  if (t === 'Write') return h('div', { class: 'pcode' }, h('div', { class: 'dl file' }, i.file_path || ''), ...String(i.content || '').split('\n').slice(0, 14).map((l) => h('div', { class: 'dl add' }, '+ ' + l)));
  return h('pre', { class: 'pcode' }, ev.text || '');
}
/** The approval prompt, as in Claude Code: 1 Yes · 2 Yes, don't ask again · 3 No. Answer with the keys 1, 2, 3 (or Y / N, Esc) or by clicking. */
function permCard(p) {
  const ev = p.ev, tool = ev.tool || 'a tool';
  const again = ev.tool === 'Bash' ? (ev.suggest ? `Yes, and don’t ask again for “${ev.suggest.label}”` : null) : (ev.tool ? `Yes, and don’t ask again for ${tool} in this chat` : null);
  const opts = [['1', 'Yes', 'allow'], ...(again ? [['2', again, 'allow_always']] : []), [String(again ? 3 : 2), 'No', 'deny']];
  return h('div', { class: 'perm pc', tabindex: '0', 'data-req': ev.req },
    h('div', { class: 'label' }, ev.tool ? `Claude wants to use ${tool}` : 'Claude needs your OK'), permPreview(ev),
    h('div', { class: 'popts' }, opts.map(([k, l, b]) => h('button', { class: 'popt' + (b === 'deny' ? ' no' : ''), onclick: () => decide(p, b) }, h('kbd', {}, k), l))));
}
document.addEventListener('keydown', (e) => {
  if (tab !== 'sessions' || e.ctrlKey || e.metaKey || e.altKey) return;
  const t = e.target, typing = t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable);
  const s = SS.sel, mine = s && SS.perms.filter((x) => x.ev.session === s.id && x.ev.kind === 'permission');
  if (!mine || !mine.length || (typing && !(t.id === 'composer-text' && !t.value))) return;   // never steal keys while you are typing
  const p = mine[0], card = $(`.pc[data-req="${p.ev.req}"]`); if (!card) return;
  const keys = [...card.querySelectorAll('.popt')], k = e.key.toLowerCase();
  const pick = k === 'y' ? keys[0] : k === 'n' || k === 'escape' ? keys[keys.length - 1] : /^[1-9]$/.test(k) ? keys[Number(k) - 1] : null;
  if (pick) { e.preventDefault(); pick.click(); }
});
function questionCard(p) {
  const ev = p.ev, picked = new Set();
  const input = h('input', { placeholder: 'Or type your own answer…' });
  const answer = async (text) => {
    if (!text) return;
    try { await cm.relay(p.machine, 'POST', '/answer', { req: ev.req, answer: text }); } catch (e) { SS.chatErr = clean(e); }
    SS.perms = SS.perms.filter((x) => x !== p); renderPerms();
  };
  input.onkeydown = (e) => { if (e.key === 'Enter') answer(input.value.trim()); };
  const opts = h('div', { class: 'qopts' }, (ev.options || []).map((o) => {
    const b = h('button', { class: 'qopt', onclick: () => { if (ev.multi) { picked.has(o.label) ? picked.delete(o.label) : picked.add(o.label); b.classList.toggle('on', picked.has(o.label)); } else answer(o.label); } },
      h('div', { class: 'qlabel' }, o.label), o.description ? h('div', { class: 'small muted' }, o.description) : null);
    return b;
  }));
  return h('div', { class: 'perm q' }, h('div', { class: 'grow stack', style: 'gap:8px' }, h('div', { class: 'label' }, 'Claude asks'), h('div', { class: 'qtext' }, ev.question || ev.text), opts,
    h('div', { class: 'row' }, h('div', { class: 'grow' }, input), ev.multi ? h('button', { class: 'ghost sm', onclick: () => answer([...picked, input.value.trim()].filter(Boolean).join(', ')) }, 'Send choices') : h('button', { class: 'primary sm', onclick: () => answer(input.value.trim()) }, 'Send'))));
}
/** The plan limit stopped this chat: continue when usage is back, or leave it. */
function limitAskCard(p) {
  return h('div', { class: 'perm pc', 'data-req': p.ev.req },
    h('div', { class: 'label' }, 'Usage limit reached'), h('div', { class: 'small muted' }, p.ev.text || ''),
    h('div', { class: 'popts' }, h('button', { class: 'popt', onclick: () => decide(p, 'continue') }, 'Continue when my usage is back'), h('button', { class: 'popt no', onclick: () => decide(p, 'skip') }, 'Not now')));
}
async function decide(p, behavior) {
  try { await cm.relay(p.machine, 'POST', '/decision', { req: p.ev.req, behavior }); } catch (e) { SS.chatErr = clean(e); }
  SS.perms = SS.perms.filter((x) => x !== p);
  renderPerms();
}
function toast(text, onclick) {
  const t = h('div', { class: 'toast', role: onclick ? 'button' : 'status', 'aria-live': 'polite', tabindex: onclick ? '0' : null, onclick: () => { t.remove(); if (onclick) onclick(); }, onkeydown: (e) => { if (onclick && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); t.click(); } } }, text);   // read out by screen readers, and reachable by keyboard when it can be clicked
  document.body.append(t);
  setTimeout(() => t.remove(), 9000);
}
cm.on('event', ({ machine, ev }) => {
  const viewing = tab === 'sessions' && SS.sel && SS.sel.id === ev.session;
  const proj = folderName(ev.cwd);
  if (ev.forMember) {   // meant for you as a friend in someone else's shared chat: you decide, your own Claude runs it
    if (ev.kind === 'request' && !viewing) toast(`${ev.from || 'Someone'} wants to use your Claude`, () => { const hit = allSessions().find((x) => x.id === ev.session && x.mid === machine); openSession(hit || { id: ev.session, title: ev.title, cwd: ev.cwd, mid: machine, live: true }); });
    if (viewing) shLoadGuestInfo();
    return;
  }
  if (ev.kind === 'resolved') { SS.perms = SS.perms.filter((p) => p.ev.req !== ev.req); renderPerms(); return; }
  if ((ev.kind === 'permission' || ev.kind === 'question' || ev.kind === 'request' || ev.kind === 'limit') && ev.req) {
    if (!SS.perms.some((p) => p.ev.req === ev.req)) SS.perms.push({ machine, ev });
    renderPerms();
    if (viewing) { const card = $(`.pc[data-req="${ev.req}"]`); if (card) { card.scrollIntoView({ block: 'nearest' }); const ta = $('#composer-text'); if (!ta || !ta.value) card.focus({ preventScroll: true }); } }
    if (!viewing) toast(ev.kind === 'limit' ? `${proj}: usage limit reached` : ev.kind === 'request' ? `${ev.from || 'A friend'} wants to use your Claude` : `${proj}: ${ev.kind === 'question' ? 'Claude has a question' : 'Claude needs your OK'}`, () => openSession({ id: ev.session, title: ev.title, cwd: ev.cwd, mid: machine, live: true }));
  } else if (ev.kind === 'limit' && !viewing) {
    toast(`${proj}: usage limit reached`, () => openSession({ id: ev.session, title: ev.title, cwd: ev.cwd, mid: machine, live: false }));
  } else if ((ev.kind === 'done' || ev.kind === 'error') && !viewing) {
    toast(`${proj}: ${ev.kind === 'error' ? 'something went wrong' : 'Claude is done'}`, () => openSession({ id: ev.session, title: ev.title, cwd: ev.cwd, mid: machine, live: false }));
  }
});

// ───────── attachments ─────────
const THUMBS = new Map();   // path on the computer -> a small preview of a picture you attached (kept while the app is open)
/** A sent prompt without its "@/path" lines: the text, and the attachments as pictures or file names. */
function userBody(text) {
  const att = [], rest = [];
  for (const l of String(text || '').split('\n')) { const t = l.trim(); if (/^@\//.test(t) && !/\s/.test(t)) att.push(t.slice(1)); else rest.push(l); }
  if (!att.length) return [text];
  const said = rest.join('\n').trim();
  return [h('div', { class: 'attached' }, ...att.map((p) => THUMBS.has(p) ? h('img', { class: 'thumb', src: THUMBS.get(p), alt: p.split('/').pop(), title: p.split('/').pop() }) : h('span', { class: 'fchip' }, p.split('/').pop().slice(-28)))), said ? h('div', {}, said) : null];
}
function renderFiles() {
  const box = $('#files');
  if (!box) return;
  box.innerHTML = '';
  SS.files.forEach((f) => { const rm = h('button', { class: 'x', title: 'Remove', onclick: () => { SS.files = SS.files.filter((x) => x !== f); renderFiles(); } }, '×'); box.append(THUMBS.has(f.path) ? h('span', { class: 'fthumb' }, h('img', { class: 'thumb', src: THUMBS.get(f.path), alt: f.name, title: f.name }), rm) : h('span', { class: 'fchip' }, f.name, rm)); });
  if (SS.uploading) box.append(h('span', { class: 'small muted' }, 'Uploading…'));
}
/** Files on this computer are referenced in place; anything else (or any file for another computer) is uploaded into the project. */
async function addFile(f) {
  const s = SS.sel;
  if (!s) return;
  const mach = SS.machines.find((m) => m.id === s.mid) || {};
  const local = mach.local && cm.filePath(f);
  const thumb = (path) => { if (/^image\//.test(f.type || '')) { try { THUMBS.set(path, URL.createObjectURL(f)); } catch { /* no preview */ } } };
  if (local) { const lp = cm.filePath(f); thumb(lp); SS.files.push({ name: f.name, path: lp }); return renderFiles(); }
  if (!s.id && !s.cwd) { SS.chatErr = 'Choose the project folder first, then attach files.'; return renderMsgs(); }
  if (f.size > 25e6) { SS.chatErr = 'That file is over 25 MB.'; return renderMsgs(); }
  SS.uploading = true; renderFiles();
  try {
    const path = await cm.upload(s.mid, s.id || null, s.cwd, f.name && f.name !== 'image.png' ? f.name : 'pasted-' + Date.now() + '.png', await f.arrayBuffer());
    thumb(path); SS.files.push({ name: f.name || 'image.png', path });
  } catch (e) { SS.chatErr = clean(e); renderMsgs(); }
  SS.uploading = false; renderFiles();
}

// ───────── work on the go: move a project to the projects folder and put it on the server ─────────
async function loadStatus(mid) {
  try { SS.status[mid] = await cm.relay(mid, 'GET', '/status'); } catch { SS.status[mid] = {}; }
  if (SS.sel && SS.sel.mid === mid) drawPane();
}
function continueBox(s, mach) {
  const local = SS.machines.find((m) => m.local);
  if (!mach.secure || !local || !s.id || !s.cwd) return null;
  const busy = (SS.list.concat(...Object.values(SS.live).filter(Boolean)).find((x) => x.id === s.id) || {}).running;
  return h('div', { class: 'row wrap' }, h('div', { class: 'grow small muted' }, `Carry on with this chat on ${local.name}. The project files are already synced; the chat is copied over, and Claude then works on your computer with your tools.`),
    h('button', { class: 'primary sm', disabled: SS.sending || busy, onclick: () => continueHere(s, mach, local) }, 'Continue on this computer'));
}
async function continueHere(s, server, local) {
  if (SS.sending) return;
  const box = h('div', { class: 'moving' }, h('div', { class: 'card stack', style: 'max-width:440px;text-align:center' }, h('div', { html: sparkSVG(40) }), h('h3', {}, 'Moving to ' + local.name), h('div', { class: 'muted', id: 'move-text' }, 'Starting…')));
  document.body.append(box);
  const off = cm.on('move-progress', (p) => { const t = $('#move-text'); if (t) t.textContent = p.text; });
  try {
    const r = await cm.continueHere(server.id, local.id, s.cwd);
    box.remove(); off();
    if (r.session) openSession({ id: r.session.id, title: r.session.title, cwd: r.cwd, mid: local.id, live: false });
    else toast('Copied. The chat will appear on ' + local.name + ' shortly.');
    loadList(); pollLive();
  } catch (e) { box.remove(); off(); SS.chatErr = clean(e); renderMsgs(); }
}
function moveBox(s, mach) {
  const server = SS.machines.find((m) => m.secure);
  if (mach.local && s.id && s.cwd && !server) return h('div', { class: 'row wrap' }, h('div', { class: 'grow small muted' }, 'Want to carry on from your phone without this computer? Connect your server first.'), h('button', { class: 'ghost sm', onclick: () => setTab('settings') }, 'Add a server'));
  if (!mach.local || !server || !s.id || !s.cwd) return null;
  const st = SS.status[mach.id];
  if (!st) { loadStatus(mach.id); return null; }
  if (!st.moveRoot) return null;
  const inside = s.cwd === st.moveRoot || s.cwd.startsWith(st.moveRoot.replace(/\/$/, '') + '/');
  const name = folderName(s.cwd);
  const btn = h('button', { class: 'primary sm', disabled: SS.sending, onclick: () => moveProject(s, mach, server, st, inside, name) }, inside ? `Copy this chat to ${server.name}` : `Move to projects and ${server.name}`);
  return h('div', { class: 'row wrap' }, h('div', { class: 'grow small muted' }, inside
    ? `This project is already in your projects folder. Copy the chat to ${server.name} and carry on from your phone, without your computer.`
    : `Moves ${name} into ${st.moveRoot}, syncs it to ${server.name} and copies this chat there. Then you can work on it from anywhere, without your computer or a terminal.`), btn);
}
async function moveProject(s, mach, server, st, inside, name) {
  if (SS.sending) return;
  const ok = confirm(inside
    ? `Copy this chat to ${server.name}?\n\nThe project is already in ${st.moveRoot}, so it is on the server.`
    : `Move "${name}" to ${st.moveRoot} and put it on ${server.name}?\n\nThe folder changes from ${s.cwd} to ${st.moveRoot}/${name}. Any terminal that is open in the old folder will lose it.\nYour chats for this project move with it.`);
  if (!ok) return;
  const box = h('div', { class: 'moving' }, h('div', { class: 'card stack', style: 'max-width:440px;text-align:center' }, h('div', { html: sparkSVG(40) }), h('h3', {}, 'Moving to ' + server.name), h('div', { class: 'muted', id: 'move-text' }, 'Starting…')));
  document.body.append(box);
  const off = cm.on('move-progress', (p) => { const t = $('#move-text'); if (t) t.textContent = p.text; });
  try {
    const r = await cm.moveProject(mach.id, server.id, s.cwd, name);
    box.remove(); off();
    if (r.session) openSession({ id: r.session.id, title: r.session.title, cwd: r.cwd, mid: server.id, live: false });
    else toast('Moved. The chat will appear on ' + server.name + ' shortly.');
    loadList(); pollLive();
  } catch (e) { box.remove(); off(); SS.chatErr = clean(e); renderMsgs(); }
}

/** Every project in one list with a search, under the button that opened it. Pick one to switch; the ⋯ of an own project deletes it (to the trash for 30 days). */
function projectPicker(anchor, ordered) {
  document.querySelectorAll('.projpop').forEach((x) => x.remove());
  const pop = h('div', { class: 'projpop' }), list = h('div', { class: 'projlist' }), q = h('input', { placeholder: 'Search projects', autofocus: true });
  const close = () => { pop.remove(); document.removeEventListener('mousedown', away, true); };
  const away = (e) => { if (!pop.contains(e.target) && e.target !== anchor) close(); };
  const draw = () => {
    list.innerHTML = ''; const w = q.value.trim().toLowerCase();
    if (!w) list.append(h('div', { class: 'projrow' + (SS.projKey === '__all' ? ' on' : '') }, h('button', { class: 'projpick', onclick: () => { SS.projKey = '__all'; SS.search = ''; close(); drawSide(); } }, h('span', { class: 'grow ellip' }, 'All chats'))));
    ordered.filter(([k]) => !w || folderName(k).toLowerCase().includes(w) || k.toLowerCase().includes(w)).forEach(([k, items]) => {
      const own = items.filter((x) => !x.guest && x.mid), canDelete = k !== 'Shared' && k !== 'Talks' && own.length && SS.machines.some((m) => m.id === own[0].mid);
      list.append(h('div', { class: 'projrow' + (k === SS.projKey ? ' on' : '') }, h('button', { class: 'projpick', onclick: () => { SS.projKey = k; SS.search = ''; close(); drawSide(); } }, h('span', { class: 'grow ellip' }, folderName(k)), items.some((x) => x.running || x.busy) ? h('i', { class: 'pdot' }) : null, h('span', { class: 'small muted' }, String(items.length))),
        canDelete ? h('button', { class: 'ghost sm', title: 'Delete this project…', onclick: () => { close(); deleteProject(k, own); } }, '⋯') : null));
    });
    if (!list.children.length) list.append(h('div', { class: 'small muted', style: 'padding:8px' }, 'No project matches.'));
  };
  q.oninput = draw; q.onkeydown = (e) => { if (e.key === 'Escape') close(); if (e.key === 'Enter' && list.firstChild && list.firstChild.querySelector('.projpick')) list.firstChild.querySelector('.projpick').click(); };
  const trashBtn = h('button', { class: 'link small', style: 'opacity:.75;text-align:left', onclick: async () => {
    const mach = SS.machines.find((m) => m.secure) || SS.machines[0]; if (!mach) return;
    try {
      const tr = await cm.relay(mach.id, 'GET', '/projects/trash'); list.innerHTML = ''; trashBtn.remove();
      if (!tr.length) list.append(h('div', { class: 'small muted', style: 'padding:8px' }, 'The trash is empty.'));
      tr.forEach((t) => list.append(h('div', { class: 'projrow' }, h('span', { class: 'grow ellip', style: 'padding:8px 10px' }, `${t.name} · ${t.chats} chat${t.chats === 1 ? '' : 's'} · ${new Date(t.at).toLocaleDateString()}`),
        h('button', { class: 'ghost sm', onclick: async () => { try { await cm.relay(mach.id, 'POST', '/projects/restore', { stem: t.stem }); toast('Restored ' + t.name); close(); await pollLive(); drawSide(); } catch (e) { toast(clean(e)); } } }, 'Restore'))));
    } catch (e) { toast(clean(e)); }
  } }, 'Trash: restore a deleted project');
  pop.append(q, list, trashBtn); document.body.append(pop); draw();
  const r = anchor.getBoundingClientRect(); pop.style.left = Math.max(8, Math.min(r.left, innerWidth - 330)) + 'px'; pop.style.top = (r.bottom + 6) + 'px';
  setTimeout(() => { document.addEventListener('mousedown', away, true); q.focus(); }, 0);
}
/** A whole project (folder and chats) goes to the trash on the server for 30 days. You type its name first, so it never happens by accident. */
async function deleteProject(key, own) {
  const name = folderName(key), mid = own[0].mid;
  const t = await askText('Delete project “' + name + '”?', `This deletes the folder with its files and its ${own.length} chat${own.length === 1 ? '' : 's'}.\nIt stays in the trash on the server for 30 days.\nType the project name to confirm.`, { ok: 'Delete', placeholder: name });
  if (t === null) return; if (t.trim().toLowerCase() !== name.toLowerCase()) { toast('The name did not match. Nothing was deleted.'); return; }
  try {
    const r = await cm.relay(mid, 'POST', '/projects/delete', { cwd: key });
    if (SS.sel && SS.sel.cwd === key) SS.sel = null; SS.projKey = null; SS.projects[mid] = null; await pollLive(); drawSide(); drawPane();
    toast(`Deleted "${name}". Click here to undo.`, async () => { try { await cm.relay(mid, 'POST', '/projects/restore', { stem: r.stem }); await pollLive(); drawSide(); toast('Restored.'); } catch (e) { toast(clean(e)); } });
  } catch (e) { toast(clean(e)); }
}
/** Deleting goes to a trash folder on the server first (30 days), and the toast offers Undo. A whole project needs its name typed, so it can never happen by accident. */
async function deleteChats(list, label, many) {
  if (many) { const t = await askText('Delete all ' + list.length + ' chats?', `All chats of “${label}” go to the trash for 30 days.\nType the project name to confirm.`, { ok: 'Delete', placeholder: String(label) }); if (t === null) return; if (t.trim().toLowerCase() !== String(label).toLowerCase()) { toast('The name did not match. Nothing was deleted.'); return; } }
  else if (!confirm(`Delete "${list[0].title}"?\nIt stays in the trash for 30 days, so you can undo it.`)) return;
  const done = []; let bad = '';
  for (const x of list) { try { await cm.relay(x.mid, 'POST', `/sessions/${x.id}/delete`, {}); done.push(x); } catch (e) { bad = clean(e); } }
  if (SS.sel && done.some((x) => x.id === SS.sel.id)) { SS.sel = null; }
  await pollLive(); drawSide(); drawPane();
  if (done.length) toast(`Deleted ${done.length} chat${done.length > 1 ? 's' : ''}. Click here to undo.` + (bad ? ' Not all: ' + bad : ''), async () => { for (const x of done) { try { await cm.relay(x.mid, 'POST', `/sessions/${x.id}/restore`, {}); } catch { /* gone */ } } await pollLive(); drawSide(); toast('Restored.'); });
  else if (bad) toast(bad);
}

// ───────── workflow: Claude works through steps by itself, each for a set time ─────────
const WF_PRESETS = {
  'Bug test': { name: 'Bug test', minutes: 120, prompt: 'Test this project like a careful user. Run it, go through every screen and feature, try odd input, and look for bugs, crashes and confusing things. Write every bug you find in a file BUGS.md in the project (what you did, what happened, what should have happened). Do not fix anything yet.' },
  'Bug fix': { name: 'Bug fix', minutes: 180, prompt: 'Read BUGS.md and fix every bug on it, one by one. After every fix, build the project and test the build. If a debug phone is connected (check with adb devices), install the build on it and test the fix there. Tick off each bug in BUGS.md when it is fixed and tested.' },
  'Fix my bug list': { name: 'Fix my bug list', minutes: 180, prompt: "Call mcp__meter__bug_list and fix the open items one by one in the right project. After each fix, build and test it (on the debug phone if one is connected), then call mcp__meter__bug_fixed with the item's id." },
};
function workflowBox(s) {
  const box = h('div', { class: 'stack', style: 'gap:8px' }), url = `/sessions/${s.id}/workflow`;
  let steps = [{ ...WF_PRESETS['Bug test'] }, { ...WF_PRESETS['Bug fix'] }], auto = false, editing = false, st = null;
  const call = async (body) => { try { st = await cm.relay(s.mid, 'POST', url, body); if (st.autoBlocked) toast('Started. Full auto is off on this server, so Claude may wait for your OK.'); editing = false; } catch (e) { toast(clean(e)); } draw(); };
  const draw = () => {
    box.innerHTML = '';
    if (st && (st.state === 'running' || st.state === 'paused')) {
      const left = st.minutesLeft != null && st.minutesLeft >= 0 ? ' · ' + (st.minutesLeft >= 60 ? Math.floor(st.minutesLeft / 60) + 'h ' + (st.minutesLeft % 60) + 'm' : st.minutesLeft + 'm') + ' left' : '';
      box.append(h('div', { class: 'small' }, `Step ${st.idx + 1} of ${st.steps.length}: ${st.step}${st.state === 'paused' ? ' · paused' : left}`));
      if (st.note) box.append(h('div', { class: 'small err' }, st.note));
      box.append(h('div', { class: 'row wrap' }, st.state === 'running' ? h('button', { class: 'ghost sm', onclick: () => call({ action: 'pause' }) }, 'Pause') : h('button', { class: 'ghost sm', onclick: () => call({ action: 'resume' }) }, 'Resume'),
        h('button', { class: 'ghost sm', onclick: () => call({ action: 'skip' }) }, 'Skip step'), h('button', { class: 'ghost sm', onclick: () => confirm('Stop the workflow?') && call({ action: 'stop' }) }, 'Stop')));
      return;
    }
    if (!editing) { box.append(h('div', { class: 'small muted' }, st && st.state === 'done' ? 'The last workflow finished.' : 'Let Claude work through steps by itself, each for as long as you choose.'), h('div', {}, h('button', { class: 'ghost sm', onclick: () => { editing = true; draw(); } }, 'Set up a workflow'))); return; }
    steps.forEach((x, i) => {
      const name = h('input', { value: x.name, placeholder: 'Name', oninput: () => { x.name = name.value; } }), min = h('input', { type: 'number', min: '0', max: '1440', value: String(x.minutes), style: 'width:70px', oninput: () => { x.minutes = Number(min.value) || 0; } });
      const prompt = h('textarea', { rows: '3', placeholder: 'What should Claude do?', style: 'width:100%', oninput: () => { x.prompt = prompt.value; } }); prompt.value = x.prompt;
      box.append(h('div', { class: 'stack', style: 'gap:4px' }, h('div', { class: 'row' }, h('b', { class: 'small' }, 'Step ' + (i + 1)), name, min, h('span', { class: 'small muted' }, 'min'), steps.length > 1 ? h('button', { class: 'ghost sm', onclick: () => { steps.splice(i, 1); draw(); } }, '×') : null), prompt));
    });
    box.append(h('div', { class: 'row wrap' }, h('span', { class: 'small muted' }, 'Add:'), ...Object.keys(WF_PRESETS).map((k) => h('button', { class: 'ghost sm', onclick: () => { if (steps.length < 10) steps.push({ ...WF_PRESETS[k] }); draw(); } }, k)), h('button', { class: 'ghost sm', onclick: () => { if (steps.length < 10) steps.push({ name: 'Step ' + (steps.length + 1), minutes: 60, prompt: '' }); draw(); } }, 'Custom')));
    const cb = h('input', { type: 'checkbox' }); cb.checked = auto; cb.onchange = () => { auto = cb.checked; };
    box.append(h('label', { class: 'row small' }, cb, "Don't ask for permission (needs Full auto allowed on the server)"));
    box.append(h('div', { class: 'row' }, h('button', { class: 'primary sm', onclick: () => call({ steps: steps.filter((x) => x.prompt.trim()), auto }) }, 'Start'), h('button', { class: 'ghost sm', onclick: () => { editing = false; draw(); } }, 'Cancel')));
  };
  draw();
  const load = async () => { try { st = await cm.relay(s.mid, 'GET', url); if (!editing && box.isConnected) draw(); } catch { /* older server */ } };
  load(); const t = setInterval(() => { if (!box.isConnected) clearInterval(t); else load(); }, 15000);
  return box;
}
