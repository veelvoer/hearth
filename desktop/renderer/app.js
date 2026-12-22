'use strict';
const $ = (s, e = document) => e.querySelector(s);
/** Puts new children into an element; empty ones (null, false) are left out instead of showing up as the word "null". */
function fill(el, ...kids) { el.replaceChildren(...kids.flat(Infinity).filter((k) => k != null && k !== false)); }
function h(tag, props, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (k === 'class') e.className = v;
    else if (k === 'style') e.style.cssText = v;
    else if (k === 'html') e.innerHTML = v;
    else if (k.startsWith('on')) e[k] = v;
    else if (v !== false && v != null) e.setAttribute(k, v === true ? '' : v);
  }
  for (const k of kids.flat(Infinity)) { if (k == null || k === false) continue; e.append(k.nodeType ? k : document.createTextNode(k)); }
  // icon-only buttons: screen readers get the hover label as their name
  if (tag === 'button' && e.title && !e.hasAttribute('aria-label') && !e.textContent.trim()) e.setAttribute('aria-label', e.title);
  return e;
}
/** Popup cards (updates, new projects, phones asking to connect) stack in one corner instead of covering each other. */
function cardHost() { let c = document.getElementById('cardhost'); if (!c) { c = h('div', { id: 'cardhost' }); document.body.append(c); } return c; }
const clean = (e) => String((e && e.message) || e).replace(/^Error invoking remote method '[^']+': (Error: )?/, '');
const css = (v) => getComputedStyle(document.documentElement).getPropertyValue(v).trim();
/** Icon-only button with a hover label. */
const ibtn = (name, title, fn, cls = 'ghost') => h('button', { class: cls + ' ib', title, 'aria-label': title, onclick: (e) => { const s = e.currentTarget.querySelector('svg'); if (s) { s.classList.remove('ibpop'); void s.getBoundingClientRect(); s.classList.add('ibpop'); } return fn(e); } }, icon(name));
/** The little (i): explains a setting in a popover instead of a paragraph of text. */
function info(text) {
  const b = h('button', { class: 'infob', title: 'More info', 'aria-label': 'More info', onclick: (e) => {
    e.stopPropagation(); const open = document.querySelector('.infopop'); if (open) { const same = open.dataset.for === text; open.remove(); if (same) return; }
    const r = b.getBoundingClientRect(), pop = h('div', { class: 'infopop', 'data-for': text }, text); document.body.append(pop);
    const w = Math.min(300, innerWidth - 24); pop.style.width = w + 'px'; pop.style.left = Math.max(12, Math.min(innerWidth - w - 12, r.left - w / 2 + 9)) + 'px';
    const below = r.bottom + pop.offsetHeight + 12 < innerHeight; pop.style.top = (below ? r.bottom + 8 : r.top - pop.offsetHeight - 8) + 'px';
    setTimeout(() => document.addEventListener('click', function close() { pop.remove(); document.removeEventListener('click', close); }, { once: true }), 0);
  } }, icon('info'));
  return b;
}
/** window.prompt() does not exist in Electron, so a line of text is asked for in the app's own dialog. Resolves to the text, or null on cancel. */
function askText(title, message, opts = {}) {
  return new Promise((resolve) => {
    const input = h('input', { type: opts.type || 'text', value: opts.value || '', placeholder: opts.placeholder || '', style: 'width:100%;box-sizing:border-box' });
    const done = (v) => { over.remove(); resolve(v); };
    const over = h('div', { class: 'overlay', onclick: (e) => { if (e.target === over) done(null); } },
      h('div', { class: 'card', role: 'dialog', 'aria-label': title, style: 'width:min(440px,92vw);display:flex;flex-direction:column;gap:12px' },
        h('h3', { style: 'margin:0' }, title), message ? h('div', { class: 'small muted', style: 'white-space:pre-wrap' }, message) : null, input,
        h('div', { class: 'row', style: 'justify-content:flex-end;gap:8px' }, h('button', { class: 'ghost', onclick: () => done(null) }, 'Cancel'), h('button', { class: 'primary', onclick: () => done(input.value) }, opts.ok || 'OK'))));
    input.onkeydown = (e) => { if (e.key === 'Enter') done(input.value); if (e.key === 'Escape') done(null); };
    document.body.append(over); input.focus(); input.select();
  });
}
/** A small menu that opens under the button that was pressed: [icon, label, action] rows. Closes on a click elsewhere or Escape. */
function popMenu(anchor, items) {
  document.querySelectorAll('.popmenu').forEach((m) => m.remove());
  const r = anchor.getBoundingClientRect();
  const close = () => { menu.remove(); document.removeEventListener('mousedown', away, true); document.removeEventListener('keydown', esc, true); };
  const away = (e) => { if (!menu.contains(e.target) && e.target !== anchor && !anchor.contains(e.target)) close(); };
  const esc = (e) => { if (e.key === 'Escape') { e.stopPropagation(); close(); anchor.focus(); } };
  const menu = h('div', { class: 'popmenu', role: 'menu' }, ...items.filter(Boolean).map(([ic, label, fn]) => h('button', { class: 'popitem', role: 'menuitem', onclick: () => { close(); fn(); } }, icon(ic), h('span', {}, label))));
  document.body.append(menu);
  const w = menu.offsetWidth;
  menu.style.top = Math.round(r.bottom + 6) + 'px';
  menu.style.left = Math.round(Math.max(8, Math.min(window.innerWidth - w - 8, r.right - w))) + 'px';
  setTimeout(() => { document.addEventListener('mousedown', away, true); document.addEventListener('keydown', esc, true); const f = menu.querySelector('button'); if (f) f.focus(); }, 0);
}
const chip = (label, on, fn) => h('button', { class: 'chip' + (on ? ' on' : ''), onclick: fn }, label);
const toggle = (on, fn) => h('button', { class: 'toggle' + (on ? ' on' : ''), role: 'switch', 'aria-checked': String(!!on), onclick: fn });

let S = { signedIn: false, settings: {}, history: [] };
let tab = 'sessions';
const content = $('#content');
const ICONS = {   // Lucide icons (lucide.dev, ISC license)
  terminal: '<path d="m7 11 2-2-2-2"/><path d="M11 13h4"/><rect width="18" height="18" x="3" y="3" rx="2" ry="2"/>',
  dashboard: '<rect width="7" height="9" x="3" y="3" rx="1"/><rect width="7" height="5" x="14" y="3" rx="1"/><rect width="7" height="9" x="14" y="12" rx="1"/><rect width="7" height="5" x="3" y="16" rx="1"/>',
  now: '<path d="m12 14 4-4"/><path d="M3.34 19a10 10 0 1 1 17.32 0"/>',
  sessions: '<path d="M22 17a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 21.286V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2z"/>',
  shared: '<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><path d="M16 3.128a4 4 0 0 1 0 7.744"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><circle cx="9" cy="7" r="4"/>',
  history: '<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/>',
  panel: '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M15 3v18"/>',
  settings: '<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"/><circle cx="12" cy="12" r="3"/>',
  refresh: '<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>',
  mic: '<path d="M12 19v3"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><rect x="9" y="2" width="6" height="13" rx="3"/>',
  addons: '<path d="M10 22V7a1 1 0 0 0-1-1H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-5a1 1 0 0 0-1-1H2"/><rect x="14" y="2" width="8" height="8" rx="1"/>',
  sliders: '<path d="M10 5H3"/><path d="M12 19H3"/><path d="M14 3v4"/><path d="M16 17v4"/><path d="M21 12h-9"/><path d="M21 19h-5"/><path d="M21 5h-7"/><path d="M8 10v4"/><path d="M8 12H3"/>',
  close: '<path d="M18 6 6 18"/><path d="m6 6 12 12"/>',
  back: '<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>',
  plus: '<path d="M5 12h14"/><path d="M12 5v14"/>',
  check: '<path d="M20 6 9 17l-5-5"/>',
  info: '<circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/>',
  devices: '<path d="M18 8V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h8"/><path d="M10 19v-3.96 3.15"/><path d="M7 19h5"/><rect width="6" height="10" x="16" y="12" rx="2"/>',
  sync: '<path d="M8 3 4 7l4 4"/><path d="M4 7h16"/><path d="m16 21 4-4-4-4"/><path d="M20 17H4"/>',
  support: '<circle cx="12" cy="12" r="10"/><path d="m4.93 4.93 4.24 4.24"/><path d="m14.83 9.17 4.24-4.24"/><path d="m14.83 14.83 4.24 4.24"/><path d="m9.17 14.83-4.24 4.24"/><circle cx="12" cy="12" r="4"/>',
  paint: '<path d="M12 22a1 1 0 0 1 0-20 10 9 0 0 1 10 9 5 5 0 0 1-5 5h-2.25a1.75 1.75 0 0 0-1.4 2.8l.3.4a1.75 1.75 0 0 1-1.4 2.8z"/><circle cx="13.5" cy="6.5" r=".5" fill="currentColor"/><circle cx="17.5" cy="10.5" r=".5" fill="currentColor"/><circle cx="6.5" cy="12.5" r=".5" fill="currentColor"/><circle cx="8.5" cy="7.5" r=".5" fill="currentColor"/>',
  bell: '<path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326"/>',
  phone: '<rect width="14" height="20" x="5" y="2" rx="2" ry="2"/><path d="M12 18h.01"/>',
  server: '<rect width="20" height="8" x="2" y="2" rx="2" ry="2"/><rect width="20" height="8" x="2" y="14" rx="2" ry="2"/><line x1="6" x2="6.01" y1="6" y2="6"/><line x1="6" x2="6.01" y1="18" y2="18"/>',
  folder: '<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>',
  send: '<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>',
  stop: '<rect width="18" height="18" x="3" y="3" rx="2"/>',
  git: '<path d="M15 6a9 9 0 0 0-9 9V3"/><circle cx="18" cy="6" r="3"/><circle cx="6" cy="18" r="3"/>',
  cloud: '<path d="M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z"/>',
  bulb: '<path d="M15 14c.2-1 .7-1.7 1.5-2.5 1-.9 1.5-2.2 1.5-3.5A6 6 0 0 0 6 8c0 1 .2 2.2 1.5 3.5.7.7 1.3 1.5 1.5 2.5"/><path d="M9 18h6"/><path d="M10 22h4"/>',
  pizza: '<path d="m12 14-1 1"/><path d="m13.75 18.25-1.25 1.42"/><path d="M17.775 5.654a15.68 15.68 0 0 0-12.121 12.12"/><path d="M18.8 9.3a1 1 0 0 0 2.1 7.7"/><path d="M21.964 20.732a1 1 0 0 1-1.232 1.232l-18-5a1 1 0 0 1-.695-1.232A19.68 19.68 0 0 1 15.732 2.037a1 1 0 0 1 1.232.695z"/>',
  coin: '<path d="M13.744 17.736a6 6 0 1 1-7.48-7.48"/><path d="M15 6h1v4"/><path d="m6.134 14.768.866-.5 2 3.464"/><circle cx="16" cy="8" r="6"/>',
  shield: '<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/>',
  lock: '<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>',
  drop: '<path d="M12 22a7 7 0 0 0 7-7c0-2-1-3.9-3-5.5s-3.5-4-4-6.5c-.5 2.5-2 4.9-4 6.5C6 11.1 5 13 5 15a7 7 0 0 0 7 7z"/>',
  bolt: '<path d="M15.914 4a1.5 1.5 0 00-2.474-1.561l-9 9A1.5 1.5 0 005.5 14h4.002a.5.5 0 01.471.666L8.086 20a1.5 1.5 0 002.475 1.56l9-9A1.5 1.5 0 0018.5 10h-3.997a.5.5 0 01-.472-.667z"/>',
  cup: '<path d="M10 2v2"/><path d="M14 2v2"/><path d="M16 8a1 1 0 0 1 1 1v8a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1h14a4 4 0 1 1 0 8h-1"/><path d="M6 2v2"/>',
  book: '<path d="M12 5v16"/><path d="M20.001 19A2 2 0 0022 17V5a2 2 0 00-1.999-2L16 3.002A5 5 0 0012 5a5 5 0 00-4-2H4a2 2 0 00-2 2v12a2 2 0 001.999 2H8a5 5 0 014 2 5 5 0 014-2z"/>',
  fire: '<path d="M12 3q1 4 4 6.5t3 5.5a1 1 0 0 1-14 0 5 5 0 0 1 1-3 1 1 0 0 0 5 0c0-2-1.5-3-1.5-5q0-2 2.5-4"/>',
  sparkle: '<path d="M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594z"/><path d="M20 2v4"/><path d="M22 4h-4"/><circle cx="4" cy="20" r="2"/>',
  chip: '<path d="M12 20v2"/><path d="M12 2v2"/><path d="M17 20v2"/><path d="M17 2v2"/><path d="M2 12h2"/><path d="M2 17h2"/><path d="M2 7h2"/><path d="M20 12h2"/><path d="M20 17h2"/><path d="M20 7h2"/><path d="M7 20v2"/><path d="M7 2v2"/><rect x="4" y="4" width="16" height="16" rx="2"/><rect x="8" y="8" width="8" height="8" rx="1"/>',
  party: '<path d="M5.8 11.3 2 22l10.7-3.79"/><path d="M4 3h.01"/><path d="M22 8h.01"/><path d="M15 2h.01"/><path d="M22 20h.01"/><path d="m22 2-2.24.75a2.9 2.9 0 0 0-1.96 3.12c.1.86-.57 1.63-1.45 1.63h-.38c-.86 0-1.6.6-1.76 1.44L14 10"/><path d="m22 13-.82-.33c-.86-.34-1.82.2-1.98 1.11c-.11.7-.72 1.22-1.43 1.22H17"/><path d="m11 2 .33.82c.34.86-.2 1.82-1.11 1.98C9.52 4.9 9 5.52 9 6.23V7"/><path d="M11 13c1.93 1.93 2.83 4.17 2 5-.83.83-3.07-.07-5-2-1.93-1.93-2.83-4.17-2-5 .83-.83 3.07.07 5 2Z"/>',
  volume: '<path d="M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z"/><path d="M16 9a5 5 0 0 1 0 6"/><path d="M19.364 18.364a9 9 0 0 0 0-12.728"/>',
  heart: '<path d="M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5"/>',
  globe: '<circle cx="12" cy="12" r="10"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/>',
  flask: '<path d="M14 2v6a2 2 0 0 0 .245.96l5.51 10.08A2 2 0 0 1 18 22H6a2 2 0 0 1-1.755-2.96l5.51-10.08A2 2 0 0 0 10 8V2"/><path d="M6.453 15h11.094"/><path d="M8.5 2h7"/>',
  tour: '<circle cx="12" cy="12" r="10"/><path d="m16.24 7.76-1.804 5.411a2 2 0 0 1-1.265 1.265L7.76 16.24l1.804-5.411a2 2 0 0 1 1.265-1.265z"/>',
  tool: '<path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.106-3.105c.32-.322.863-.22.983.218a6 6 0 0 1-8.259 7.057l-7.91 7.91a1 1 0 0 1-2.999-3l7.91-7.91a6 6 0 0 1 7.057-8.259c.438.12.54.662.219.984z"/>',
  copy: '<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>',
  trash: '<path d="M10 11v6"/><path d="M14 11v6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M3 6h18"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>',
  share: '<circle cx="18" cy="5" r="3"/><circle cx="6" cy="12" r="3"/><circle cx="18" cy="19" r="3"/><line x1="8.59" x2="15.42" y1="13.51" y2="17.49"/><line x1="15.41" x2="8.59" y1="6.51" y2="10.49"/>',
  undo: '<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1-5.5 5.5H11"/>',
  more: '<circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="12" r="1"/>',
  file: '<path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"/><path d="M14 2v5a1 1 0 0 0 1 1h5"/>',
  camera: '<path d="M13.997 4a2 2 0 0 1 1.76 1.05l.486.9A2 2 0 0 0 18.003 7H20a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2h1.997a2 2 0 0 0 1.759-1.048l.489-.904A2 2 0 0 1 10.004 4z"/><circle cx="12" cy="13" r="3"/>',
  clip: '<path d="m16 6-8.414 8.586a2 2 0 0 0 2.829 2.829l8.414-8.586a4 4 0 1 0-5.657-5.657l-8.379 8.551a6 6 0 1 0 8.485 8.485l8.379-8.551"/>',
  diff: '<path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"/><path d="M9 10h6"/><path d="M12 13V7"/><path d="M9 17h6"/>',
  clock: '<circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/>'
};
const icon = (n) => h('span', { class: 'ic', html: `<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${ICONS[n]}</svg>` });
const TABS = [['sessions', 'Chats'], ['dashboard', 'Home'], ['history', 'History'], ['settings', 'Settings']];

/** The dot in the top bar: green when the last request reached the server, red (with since when) when it did not. */
let NET = { ok: null, since: 0 };
function netDot() {
  const f = $('#nav .navfoot'); if (!f) return;
  const hasD = typeof D !== 'undefined', bad = NET.ok === false, ok = !bad && (NET.ok === true || !!(hasD && D.stats));
  const since = bad ? new Date(NET.since).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) : '';
  f.classList.toggle('ok', ok); f.classList.toggle('bad', bad);
  f.title = bad ? 'Cannot reach the server since ' + since : ok ? 'Server online' : 'Connecting…';
  f.querySelector('.lbl').textContent = ok ? 'Server online' : bad || (hasD && D.err) ? 'Server unreachable' : 'Connecting…';
}
if (cm.netStatus) cm.netStatus().then((n) => { if (n) { NET = n; netDot(); } }).catch(() => {});
cm.on('net', (n) => { NET = n; netDot(); });
function renderNav() {
  const nav = $('#nav');
  const built = (S.signedIn ? 'in' : 'out') + TABS.length;
  const navStatus = netDot;
  if (nav.dataset.built === built) {   // same bar: only move the highlight (rebuilding it would cut the glide short)
    nav.querySelectorAll('button[data-tab]').forEach((b) => b.classList.toggle('on', b.dataset.tab === tab));
    navStatus();
    return;
  }
  nav.dataset.built = built;
  nav.innerHTML = '';
  nav.className = '';
  const tabs = h('div', { class: 'tabs' });
  nav.append(h('div', { class: 'brand' }, h('span', { class: 'logo', html: sparkSVG(18, '#fff') }), h('span', { class: 'lbl' }, 'Hearth')));
  if (!S.signedIn) return;
  const TAB_ICON = { sessions: 'sessions', dashboard: 'dashboard', history: 'history', settings: 'settings' };
  for (const [id, label] of TABS) tabs.append(h('button', { class: tab === id ? 'on' : '', 'data-tab': id, title: label, onclick: () => setTab(id) }, icon(TAB_ICON[id]), h('span', { class: 'lbl' }, label)));
  nav.append(tabs, h('div', { class: 'navfoot' }, h('i'), h('span', { class: 'lbl' }, '')),
    h('button', { class: 'newchat', title: 'New chat', onclick: () => { setTab('sessions'); newChat(); } }, h('span', {}, '+'), h('span', { class: 'lbl' }, ' New chat')));
  navStatus();
}
/** Runs a change of screen as one morphing transition (shared elements glide, the rest cross-fades). */
function morph(fn) {
  if (!document.startViewTransition || document.documentElement.classList.contains('noanim') || matchMedia('(prefers-reduced-motion: reduce)').matches) return fn();
  try {
    const t = document.startViewTransition(async () => { await fn(); });
    for (const p of [t.ready, t.finished, t.updateCallbackDone]) p.catch(() => {});   // a skipped transition is fine, not an error
    return t;
  } catch { return fn(); }
}
const TAB_ORDER = ['sessions', 'dashboard', 'now', 'history', 'settings'];
function setTab(t) {
  if (t === tab) return;
  slideDir = TAB_ORDER.indexOf(t) >= TAB_ORDER.indexOf(tab) ? ' fwd' : ' back'; tab = t;
  renderNav();   // the menu highlight starts gliding at once; the heavy part (building the screen) follows a moment later
  clearTimeout(window.__tabT); window.__tabT = setTimeout(() => requestAnimationFrame(() => render()), 70);
}
let slideDir = '';
/** The first-run setup. Also tried again once every script has loaded: the state can arrive before onboarding.js has run. */
function maybeTutorial() { if (S && S.settings && !S.settings.onboarded && typeof startTutorial === 'function') startTutorial(); }
window.addEventListener('load', () => { if (S && S.settings) render(); });
let lastTab = null;
function render() {
  lastSig = sigOf();
  const keepScroll = lastTab === tab ? content.scrollTop : 0, prevH = content.scrollHeight;   // changing a setting must not move the page
  renderNav();
  content.className = (tab === 'sessions' && S.signedIn ? 'flush' : '') + (lastTab !== tab ? ' entering' + slideDir : ''); lastTab = tab;   // only a new screen glides in, not every refresh
  content.innerHTML = '';
  maybeTutorial();
  const v = { dashboard: dashboardView, now: nowView, sessions: sessionsView, history: historyView, settings: settingsView }[tab]();
  content.append(v);
  if (keepScroll) holdScroll(keepScroll, prevH, v);
  if (tab === 'history') requestAnimationFrame(drawHistory);
}
/** Keeps the page exactly where it was while the cards below load and change height, until the person scrolls themselves. */
let holdTimer = 0;
function holdScroll(top, prevH, v) {
  cancelAnimationFrame(holdTimer);
  if (v && prevH) v.style.minHeight = Math.max(0, prevH - 62) + 'px';   // the page cannot get shorter than it was, so the scroll position is never clamped
  let user = false; const stop = () => { user = true; };
  ['wheel', 'touchstart', 'keydown', 'mousedown'].forEach((e) => content.addEventListener(e, stop, { once: true, passive: true }));
  const t0 = performance.now();
  const tick = () => {
    if (user) { if (v) v.style.minHeight = ''; return; }
    if (Math.abs(content.scrollTop - top) > 0.5) content.scrollTop = top;
    if (performance.now() - t0 < 2500) holdTimer = requestAnimationFrame(tick); else if (v) v.style.minHeight = '';
  };
  content.scrollTop = top; holdTimer = requestAnimationFrame(tick);
}
const page = (...k) => h('div', { class: 'page' }, ...k);
const head = (title, sub, action) => h('div', { class: 'head' }, h('div', { class: 'grow' }, h('h1', {}, title), sub ? h('div', { class: 'muted small' }, sub) : null), action);

// ───────────────────────── Now ─────────────────────────
const at = (ms, week) => { const d = new Date(ms); const t = d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }); return week ? d.toLocaleDateString([], { weekday: 'short' }) + ' ' + t : t; };
const ago = (t, now) => (now - t) < 60000 ? 'just now' : CMW.dur(now - t) + ' ago';

function limitCard(name, window, l, ms) {
  const now = Date.now();
  const c = h('div', { class: 'card' }, h('div', { class: 'row' }, h('div', { class: 'label grow' }, name), h('div', { class: 'label' }, window)));
  if (!l) { c.append(h('p', { class: 'muted' }, 'No data')); return c; }
  const p = CMW.usedAt(l, now), pc = CMW.pace(l, ms, now), r = l.resetsAt;
  c.append(h('div', { class: 'big', style: 'margin-top:6px' }, String(Math.floor(p)), h('small', {}, '%')),
    h('div', { class: 'meter' }, h('i', { style: `width:${Math.min(100, p)}%` }), pc ? h('b', { style: `left:${pc.elapsed * 100}%` }) : null));
  c.append(r && r > now ? h('div', { class: 'row' }, h('span', { class: 'grow' }, 'Resets in ' + CMW.dur(r - now)), h('span', { class: 'muted small' }, at(r, ms === CMW.WEEK_MS)))
    : h('div', { class: 'muted small' }, 'Fresh window. Starts on your next message.'));
  const w = CMW.paceWord(l, pc);
  if (w) {
    const detail = pc.hitsAt ? `At this rate you hit the limit in ${CMW.dur(pc.hitsAt - now)}.` : pc.projected > 0 ? `Heading for about ${Math.min(100, Math.floor(pc.projected))}% by reset.` : '';
    c.append(h('div', { class: 'small muted', style: 'margin-top:10px' }, `${w}. ${detail}`));
  }
  return c;
}
function nowView() {
  const u = S.usage, now = Date.now();
  const refresh = h('button', { class: 'link', onclick: async (e) => { e.target.textContent = 'Updating…'; S = await cm.refresh(); render(); } }, 'Refresh');
  const p = page(head('Now', S.profile ? [S.profile.plan, S.profile.email].filter(Boolean).join(' · ') : '', refresh));
  if (S.error) p.append(h('div', { class: 'card err small' }, S.error));
  p.append(limitCard('Session', '5-hour window', u && u.session, CMW.SESSION_MS), limitCard('Week', '7-day window', u && u.week, CMW.WEEK_MS));
  if (u && (u.opus || u.sonnet)) {
    const c = h('div', { class: 'card' }, h('div', { class: 'label' }, 'Weekly by model'));
    for (const [n, l] of [['Opus', u.opus], ['Sonnet', u.sonnet]]) if (l) {
      const v = CMW.usedAt(l, now);
      c.append(h('div', { class: 'row', style: 'margin-top:12px' }, h('span', { class: 'grow' }, n), h('span', { class: 'muted' }, Math.floor(v) + '%')), h('div', { class: 'meter thin' }, h('i', { style: `width:${v}%` })));
    }
    p.append(c);
  }
  if (u && u.extra) p.append(h('div', { class: 'card' }, h('div', { class: 'label' }, 'Extra usage'), h('h2', { style: 'margin:8px 0' }, '$' + u.extra.used.toFixed(2), h('span', { class: 'muted small' }, '  of $' + u.extra.limit.toFixed(2))), h('div', { class: 'meter thin' }, h('i', { style: `width:${u.extra.pct}%` }))));
  if (u) p.append(h('div', { class: 'small muted' }, `Updated ${ago(u.at, now)}. Same limits as /usage in Claude Code.`));
  return p;
}

// ───────────────────────── History ─────────────────────────
let histRange = 0;
const SPANS = [864e5, 7 * 864e5, 30 * 864e5];
let chatQ = '', chatF = 'all';
const modelLabel = (id) => { const m = /(opus|sonnet|haiku)-(\d+)(?:-(\d{1,2}))?(?!\d)/i.exec(id || ''); return m ? m[1][0].toUpperCase() + m[1].slice(1).toLowerCase() + ' ' + m[2] + (m[3] ? '.' + m[3] : '') : ''; };
/** Every chat, grouped by day (design: History), with search, This week, By project and Costliest, and the numbers beside it. */
function chatHistory() {
  const box = h('div', { class: 'histgrid' });
  const draw = () => {
    box.innerHTML = '';
    const all = allSessions(), day = 864e5, q = chatQ.trim().toLowerCase();
    const startToday = new Date().setHours(0, 0, 0, 0);
    let list = all.filter((x) => (!q || (x.title + ' ' + (x.cwd || '') + ' ' + modelLabel(x.model)).toLowerCase().includes(q)) && (chatF !== 'week' || x.mtime >= Date.now() - 7 * day));
    list = chatF === 'costly' ? list.sort((x, y) => (y.cost || y.tokens || 0) - (x.cost || x.tokens || 0)).slice(0, 30) : list.sort((x, y) => y.mtime - x.mtime);
    const bucket = (x) => chatF === 'project' ? folderName(x.cwd) : chatF === 'costly' ? 'Costliest' : x.mtime >= startToday ? 'Today' : x.mtime >= startToday - day ? 'Yesterday' : x.mtime >= Date.now() - 7 * day ? 'This week' : 'Earlier';
    const groups = new Map(); list.slice(0, 300).forEach((x) => { const k = bucket(x); if (!groups.has(k)) groups.set(k, []); groups.get(k).push(x); });
    const left = h('div', { class: 'stack' }, h('div', { class: 'row' }, h('input', { id: 'hist-q', placeholder: 'Search chats, projects and models…', value: chatQ, oninput: (e) => { chatQ = e.target.value; const pos = e.target.selectionStart; draw(); const i = $('#hist-q'); if (i) { i.focus(); i.setSelectionRange(pos, pos); } } })));
    for (const [k, items] of groups) {
      left.append(h('div', { class: 'label hgroup' }, k));
      items.forEach((x) => left.append(h('div', { class: 'hitem', onclick: () => { setTab('sessions'); setTimeout(() => openSession(x), 0); } },
        h('i', { class: 'hdot' + (x.running || x.busy ? ' on' : '') }),
        h('div', { class: 'grow', style: 'min-width:0' }, h('div', { class: 'ellip', style: 'font-weight:600' }, x.title),
          h('div', { class: 'small muted ellip' }, [folderName(x.cwd), modelLabel(x.model), x.running || x.busy ? 'working now' : (relTime(x.mtime) === 'now' ? 'now' : relTime(x.mtime) + ' ago')].filter(Boolean).join(' · '))),
        h('div', { class: 'small muted' }, x.tokens ? fmtN(x.tokens) + ' tokens' : ''))));
    }
    if (!list.length) left.append(h('p', { class: 'muted small' }, all.length ? 'No chats match.' : 'No chats yet.'));
    const recent = all.filter((x) => x.mtime >= Date.now() - 30 * day), days = new Set(recent.map((x) => new Date(x.mtime).toDateString())), tok = recent.reduce((a, x) => a + (x.tokens || 0), 0);
    const byModel = {}; recent.forEach((x) => { const l = modelLabel(x.model).split(' ')[0] || 'Other'; byModel[l] = (byModel[l] || 0) + (x.tokens || 0); });
    const tot = Object.values(byModel).reduce((a, b) => a + b, 0) || 1, COL = { Sonnet: 'var(--sonnet, #D9A441)', Opus: 'var(--opus, #C15F3C)', Haiku: 'var(--haiku, #6A9BCC)', Other: '#9C9A92' };
    const right = h('div', { class: 'stack' },
      h('div', { class: 'card' }, h('div', { class: 'label' }, 'Active days'), h('div', { style: 'margin:6px 0 10px' }, h('span', { class: 'bignum' }, String(days.size)), h('span', { class: 'muted', style: 'margin-left:8px;font-size:20px' }, 'of 30')), h('div', { class: 'meter thin', style: 'margin:0' }, h('i', { style: `width:${days.size / 30 * 100}%` }))),
      h('div', { class: 'card' }, h('div', { class: 'label', style: 'margin-bottom:8px' }, 'Averages and records'),
        h('div', { class: 'kv' }, h('span', {}, 'Per active day'), h('b', {}, days.size ? fmtN(tok / days.size) + ' tokens' : '–')), h('div', { class: 'kv' }, h('span', {}, 'Chats in 30 days'), h('b', {}, String(recent.length))), h('div', { class: 'kv' }, h('span', {}, 'All chats'), h('b', {}, String(all.length)))),
      h('div', { class: 'card' }, h('div', { class: 'label', style: 'margin-bottom:10px' }, 'Where it went'),
        h('div', { class: 'splitbar' }, Object.entries(byModel).sort((a, b) => b[1] - a[1]).map(([k, v]) => h('i', { style: `width:${v / tot * 100}%;background:${COL[k] || COL.Other}`, title: k }))),
        h('div', { class: 'small muted', style: 'margin-top:8px' }, Object.entries(byModel).sort((a, b) => b[1] - a[1]).map(([k, v]) => k + ' ' + Math.round(v / tot * 100) + '%').join(' · ') || 'No chats yet.')));
    box.append(left, right);
  };
  const wrap = h('div', { class: 'stack' }, h('div', { class: 'row', style: 'justify-content:flex-end' }, [['all', 'All'], ['week', 'This week'], ['project', 'By project'], ['costly', 'Costliest']].map(([k, l]) => chip(l, chatF === k, () => { chatF = k; draw(); wrap.querySelectorAll('.chip').forEach((c) => c.classList.toggle('on', c.textContent === l)); }))), box);
  draw();
  if (!SS.machines.length || !Object.keys(SS.live).length) (async () => { try { SS.machines = await cm.machines(); if (!SS.mid || !SS.machines.some((m) => m.id === SS.mid)) SS.mid = defaultMachineId(); await pollLive(); } catch { /* shown empty */ } if (tab === 'history' && box.isConnected) draw(); })();
  return wrap;
}
function historyView() {
  const now = Date.now(), from = now - SPANS[histRange];
  const data = S.history.filter((s) => s.t >= from);
  const p = page(head('History', 'Every chat across your computers and server'));
  p.classList.add('wide');
  p.append(chatHistory());
  p.append(h('div', { class: 'row', style: 'margin-top:10px;align-items:baseline' }, h('h3', { class: 'grow' }, 'Limits over time'), h('span', { class: 'small muted' }, 'Sampled every time usage refreshes')));
  p.append(h('div', { class: 'row' }, ['24h', '7d', '30d'].map((l, i) => chip(l, histRange === i, () => { histRange = i; render(); }))));
  p.append(h('div', { class: 'card' }, h('div', { class: 'row small muted', style: 'gap:16px;margin-bottom:8px' },
    h('span', {}, h('span', { class: 'dot' }), 'Session'), h('span', {}, h('span', { class: 'dot', style: 'background:var(--ink)' }), 'Week')),
    data.length < 2 ? h('p', { class: 'muted small', style: 'padding:36px 0' }, 'Not enough samples yet. Come back after a few refreshes.') : h('canvas', { id: 'chart', style: 'width:100%;height:210px;display:block' })));
  if (data.length) {
    let hits = 0;
    for (let i = 1; i < data.length; i++) if (data[i - 1].s < 90 && data[i].s >= 90) hits++;
    p.append(h('div', { class: 'row' }, [['Peak session', Math.floor(Math.max(...data.map((d) => d.s))) + '%'], ['Peak week', Math.floor(Math.max(...data.map((d) => d.w))) + '%'], ['Hit 90%+', hits + '×']]
      .map(([k, v]) => h('div', { class: 'card grow' }, h('div', { class: 'label' }, k), h('h2', { style: 'margin-top:6px' }, v)))));
    const days = histRange === 2 ? 14 : 7, byDay = {};
    for (const s of S.history) { const k = new Date(s.t).toDateString(); byDay[k] = Math.max(byDay[k] || 0, s.s); }
    const bars = h('div', { class: 'bars' });
    for (let i = days - 1; i >= 0; i--) {
      const d = new Date(now - i * 864e5), pk = byDay[d.toDateString()] || 0;
      bars.append(h('div', {}, h('i', { class: pk ? '' : 'zero', style: `height:${Math.max(2, pk)}%` }), h('span', { class: 'label', style: 'margin-top:4px' }, d.toLocaleDateString([], { weekday: 'narrow' }))));
    }
    p.append(h('div', { class: 'card' }, h('div', { class: 'label', style: 'margin-bottom:12px' }, 'Daily session peak'), bars));
  }
  return p;
}
function drawHistory() {
  const cv = $('#chart');
  if (!cv) return;
  const now = Date.now(), from = now - SPANS[histRange], data = S.history.filter((s) => s.t >= from);
  const dpr = devicePixelRatio || 1, W = cv.clientWidth, H = cv.clientHeight;
  cv.width = W * dpr; cv.height = H * dpr;
  const c = cv.getContext('2d'); c.setTransform(dpr, 0, 0, dpr, 0, 0);
  const L = 30, T = 8, B = H - 18, R = W, line = css('--line'), muted = css('--muted');
  const x = (t) => L + (R - L) * (t - from) / (now - from), y = (v) => B - (B - T) * v / 100;
  c.font = '10px system-ui'; c.fillStyle = muted; c.strokeStyle = line; c.lineWidth = 1;
  for (const v of [0, 50, 100]) { c.beginPath(); c.moveTo(L, y(v)); c.lineTo(R, y(v)); c.stroke(); c.textAlign = 'left'; c.fillText(String(v), 0, y(v) + 4); }
  c.textAlign = 'left'; c.fillText(SPANS[histRange] <= 864e5 ? '24h ago' : Math.round(SPANS[histRange] / 864e5) + 'd ago', L, H - 3);
  c.textAlign = 'right'; c.fillText('now', R, H - 3);
  const series = (sel, col, w) => {
    c.strokeStyle = col; c.lineWidth = w; c.lineJoin = 'round'; c.lineCap = 'round'; c.beginPath();
    let prev = null;
    for (const s of data) { const v = sel(s); if (!prev || v < sel(prev) - 5) c.moveTo(x(s.t), y(v)); else c.lineTo(x(s.t), y(v)); prev = s; }
    c.stroke();
    const l = data[data.length - 1];
    if (l) { c.fillStyle = col; c.beginPath(); c.arc(x(l.t), y(sel(l)), 3.5, 0, Math.PI * 2); c.fill(); }
  };
  series((s) => s.w, css('--ink'), 1.5);
  series((s) => s.s, css('--clay'), 2);
}

// ───────────────────────── Settings ─────────────────────────
const ch = (ic, title, tip, ...right) => h('div', { class: 'row chead' }, icon(ic), h('div', { class: 'label grow' }, title), tip ? info(tip) : null, ...right);
const SETTINGS_LIVE = [5, 6, 7, 11];   // the cards that show a setting: they are replaced in place when something changes
function settingsView(only) {
  const st = S.settings;
  /** A setting changed: swap only the cards that show settings. The rest of the page (and the scroll position) is not touched. */
  const set = async (patch) => {
    S.settings = await cm.setSettings(patch); applyPerf(); if ('palette' in patch || 'customAccent' in patch) await applyPalette();
    const top = content.scrollTop; await render(); content.scrollTop = top;   // the page is rebuilt, and you stay where you were
    lastSig = sigOf();
  };
  const p = page(head('Settings'));
  p.append(only ? h('div') : updatesCard());
  p.append(only ? h('div') : syncCard());
  p.append(h('div', { class: 'card' }, ch('tour', 'Help', 'The tour lights up each button and explains it. The setup walks you through server, projects, voice, colors and phone again.',
    ibtn('tour', 'Take the tour', () => startTour()), h('button', { class: 'ghost sm', onclick: () => { OB.step = 0; startTutorial(); } }, 'Setup'))));
  const SW = [['#C15F3C', 'Hearth clay'], ['#3A86E8', 'Blue'], ['#2E9A4E', 'Green'], ['#8E3FA8', 'Purple'], ['#6B8299', 'Slate']];
  const cur = (st.palette || 'claude') === 'claude' ? SW[0][0] : st.palette === 'custom' ? (st.customAccent || '') : '';
  p.append(h('div', { class: 'card stack appearance' }, ch('paint', 'Appearance', 'Auto follows your desktop and switches between light and dark by itself. “My desktop” uses your desktop’s accent color (found automatically on Windows, macOS, GNOME, KDE and Hyprland). The app icon follows the color you choose.'),
    h('div', { class: 'subtitle' }, 'Mode'),
    h('div', { class: 'modebtns' }, [['light', 'Light'], ['system', 'Auto'], ['dark', 'Dark']].map(([v, l]) => h('button', { class: 'modebtn' + ((st.theme || 'system') === v ? ' on' : ''), onclick: () => set({ theme: v }) }, l))),
    h('div', { class: 'subtitle' }, 'Style'),
    h('div', { class: 'modebtns' }, [['calm', 'Hearth'], ['material', 'Material 3']].map(([v, l]) => h('button', { class: 'modebtn' + ((st.style || 'calm') === v ? ' on' : ''), onclick: () => set({ style: v }) }, l))),
    h('div', { class: 'small muted' }, 'Material 3 Expressive is Google’s design language: a floating dock, tonal surfaces, springy motion and round buttons. The accent color below becomes its color scheme.'),
    h('div', { class: 'subtitle' }, 'Accent color'),
    h('div', { class: 'row wrap swatches' }, SW.map(([c, n]) => h('button', { class: 'swatch' + (cur.toLowerCase() === c.toLowerCase() ? ' on' : ''), title: n, style: 'background:' + c, onclick: () => set(c === SW[0][0] ? { palette: 'claude' } : { palette: 'custom', customAccent: c }) })),
      chip('My desktop', st.palette === 'system', () => set({ palette: 'system' })),
      h('input', { type: 'color', title: 'Pick your own color', value: st.customAccent || '#F0643C', style: 'width:44px;height:36px;padding:2px', onchange: (e) => set({ palette: 'custom', customAccent: e.target.value }) })),
    h('div', { class: 'small muted' }, 'Hearth clay, or pick your own color.'),
    h('div', { class: 'subtitle' }, 'Preview'),
    h('div', { class: 'previewbox' }, h('div', { class: 'previewbubble' }, 'Can you fix the tests?'), h('div', { class: 'previewdone' }, 'Done — all 48 pass.'), h('div', {}, h('button', { class: 'primary sm', tabindex: '-1' }, 'Primary button'))),
    h('div', { class: 'row' }, h('div', { class: 'grow' }, st.style === 'material' ? 'Frosted glass dock' : 'Frosted glass', h('div', { class: 'small muted' }, st.style === 'material' ? 'The floating dock turns to frosted glass: the page shows through it, blurred. Turn off if the app feels slow.' : 'Blurred, see-through panels. Turn off if the app feels slow.')), toggle(st.glass === true, () => set({ glass: st.glass !== true }))),
    h('div', { class: 'row' }, h('div', { class: 'grow' }, 'Animations', h('div', { class: 'small muted' }, 'Gliding highlights, fades and counting numbers. Turn off for the lightest, fastest app.')), toggle(st.motion !== false, () => set({ motion: st.motion === false }))),
    h('div', { class: 'row' }, h('div', { class: 'grow' }, 'Simple view in chats', h('div', { class: 'small muted' }, 'Hides the tool and command details, so a chat only shows the conversation.')), toggle(st.simpleView === true, () => set({ simpleView: st.simpleView !== true })))));
  p.append(h('div', { class: 'card stack' }, ch('bell', 'Alerts', 'You get a notification when your usage crosses these levels. “Session reset” tells you when a heavy 5-hour session rolls over and you have a fresh one.'),
    h('div', { class: 'row' }, [50, 75, 90, 100].map((v) => chip(v + '%', st.thresholds.includes(v), () => set({ thresholds: st.thresholds.includes(v) ? st.thresholds.filter((x) => x !== v) : [...st.thresholds, v] })))),
    h('div', { class: 'row' }, h('div', { class: 'grow' }, 'Session reset'), toggle(st.notifyReset, () => set({ notifyReset: !st.notifyReset })))));
  p.append(h('div', { class: 'card stack' }, ch('phone', 'Call me', 'A call window and sound when Claude finishes a task, asks a question or needs permission. It follows the relay’s “away” switch, shared with your phone: turn it on while you are away from the keyboard. Needs relay/install_hooks.py run once.'),
    h('div', { class: 'row' }, h('div', { class: 'grow' }, 'Ring on this computer'), toggle(st.callMe, () => set({ callMe: !st.callMe })))));
  p.append(h('div', { class: 'card stack' }, ch('bell', 'Notifications', 'Hearth asks for your OK inside the app, like a terminal agent. A desktop notification tells you when Claude needs you, so you can answer without watching the window. Clicking it opens the chat.'),
    ...[['notifyPerm', 'Needs your OK', 'A tool wants to run and you have to allow it.'], ['notifyRequest', 'A friend wants to use your Claude', 'Someone you shared a chat with sent a prompt that waits for you to run it.'], ['notifyQuestion', 'Claude asks a question', 'A question with choices waits for you.'], ['notifyDone', 'Claude is done or hit an error', 'A chat finished while you were elsewhere.']]
      .map(([k, t, d]) => h('div', { class: 'row' }, h('div', { class: 'grow' }, t, h('div', { class: 'small muted' }, d)), toggle(st[k] !== false, () => set({ [k]: st[k] === false })))),
    h('div', { class: 'row' }, h('div', { class: 'grow' }, 'Small window for a friend’s request', h('div', { class: 'small muted' }, 'A window on top of everything, with Run it and Deny, when the app is not in front.')), toggle(st.requestPopup !== false, () => set({ requestPopup: st.requestPopup === false }))),
    h('div', { class: 'row' }, h('div', { class: 'grow' }, 'Also while the app is open', h('div', { class: 'small muted' }, 'Normally you only get a notification when Hearth is in the background.')), toggle(st.notifyFocused === true, () => set({ notifyFocused: st.notifyFocused !== true }))),
    h('div', { class: 'row' }, h('div', { class: 'grow' }, 'Pop-up window on top of everything', h('div', { class: 'small muted' }, 'The old always-on-top window, used with “Call me”. Off by default: questions are answered in the app.')), toggle(st.popup === true, () => set({ popup: st.popup !== true }))),
    h('div', {}, h('button', { class: 'ghost sm', onclick: () => cm.testNotify() }, 'Send a test notification'))));
  p.append(...(only ? [h('div'), h('div'), h('div')] : [devicesCard(), computersCard(), hooksCard()]));
  p.append(h('div', { class: 'card stack' }, ch('settings', 'Startup', 'Closing the window keeps your phone connected. Quit from the tray icon.'),
    h('div', { class: 'row' }, h('div', { class: 'grow' }, 'Keep running in the background'), toggle(st.background !== false, () => set({ background: st.background === false }))),
    h('div', { class: 'row' }, h('div', { class: 'grow' }, 'Start when I log in'), toggle(!!st.autostart, async () => { await cm.setAutostart(!st.autostart); S = await cm.state(); set({}); }))));
  const v = h('div', { class: 'card stack' }, ch('mic', 'Voice', 'Talk to Claude and hear it answer. Local voices (Whisper and Piper) run on your own computer; run relay/install_voice.sh to add them.'), h('div', { class: 'row' }, h('span', { class: 'pill' }, h('i'), h('span', { id: 'vstat' }, 'Checking…'))));
  if (!only) cm.machines().then((ms) => ms[0] ? cm.voiceStatus(ms[0].id).then((s) => { const e = $('#vstat'); if (e) { e.textContent = s.stt && s.tts ? 'Ready' : 'Not installed'; e.parentElement.className = 'pill ' + (s.stt && s.tts ? 'ok' : ''); } }).catch(() => { const e = $('#vstat'); if (e) e.textContent = 'Not reachable'; }) : null);
  p.append(v);
  p.append(only ? h('div') : memoryCard());
  p.append(only ? h('div') : usageOutCard());
  p.append(only ? h('div') : apiKeysCard());
  p.append(only ? h('div') : permsCard());
  p.append(h('div', { class: 'card stack' }, ch('support', 'Support', 'Found a bug, have a question or an idea? Write to us. We answer by email. If sending from here does not work, write to hearth.support1@gmail.com yourself.', h('button', { class: 'primary sm', onclick: () => openSupport() }, 'Contact')),
    h('div', { class: 'warnnote' }, h('b', {}, 'If support does not work from here: '), 'write an email yourself to ', h('a', { href: '#', onclick: (e) => { e.preventDefault(); cm.openExternal('mailto:hearth.support1@gmail.com'); } }, 'hearth.support1@gmail.com'), '. Say what you did and what you saw.')));
  p.append(only ? h('div') : doctorCard());
  p.append(only ? h('div') : toolCatalogCard());
  p.append(only ? h('div') : routinesCard());
  p.append(only ? h('div') : notesCard());
  p.append(only ? h('div') : safetyCard());
  p.append(only ? h('div') : rulesCard());
  p.append(only ? h('div') : modsCard());
  [4, 5, 6, 7, 11].forEach((i, n) => { if (p.children[i]) p.children[i].dataset.live = 'l' + n; });   // the cards that show a setting
  if (only) return p;
  return withSettingsMenu(p);
}
const hubMachine = async () => { const ms = await cm.machines(); return ms.find((x) => x.secure) || ms[0]; };
const tooOld = (e) => /404|unknown|not found/i.test(clean(e));
/** Ready-made tools for Claude, added with one tap. */
function toolCatalogCard() {
  const body = h('div', { class: 'stack', style: 'gap:8px' });
  (async () => {
    const m = await hubMachine(); if (!m) { fill(body, h('div', { class: 'small muted' }, 'Connect a server first.')); return; }
    let tools; try { tools = (await cm.relay(m.id, 'GET', '/mcp/catalog')).tools || []; } catch (e) { fill(body, h('div', { class: 'small err' }, tooOld(e) ? 'This server is too old for this. Update it first.' : clean(e))); return; }
    fill(body, ...tools.map((t) => { const btn = h('button', { class: 'ghost sm', onclick: async () => {
      let secret = ''; if (t.needs) { secret = await askText(t.name, 'This tool needs ' + t.needs + '. It is kept on your server, in the settings of Claude Code.', { placeholder: 'Paste it here', ok: 'Add' }); if (!secret || !secret.trim()) return; }
      btn.disabled = true; btn.textContent = 'Adding…';
      try { const r = await cm.relay(m.id, 'POST', '/mcp/install', { id: t.id, secret: (secret || '').trim() }); toast(r.text || 'Added.'); btn.textContent = 'Added'; } catch (e) { toast(clean(e)); btn.disabled = false; btn.textContent = 'Add'; }
    } }, 'Add');
      return h('div', { class: 'row' }, h('div', { class: 'grow' }, h('div', {}, t.name), h('div', { class: 'small muted' }, t.about)), btn); }));
  })();
  return h('div', { class: 'card stack' }, ch('tool', 'Add a tool for Claude', 'Ready-made tools that you add with one tap. New chats can use them. Some need a key from the service.'), body);
}
const ROUTINES_READY = [['Daily digest', 'Look at what changed in my projects in the last 24 hours (commits, files, chats) and summarise it in 5 short lines.', { type: 'daily', at: '08:00' }], ['Server check', 'Check this server: disk space, memory, failed services and the Hearth health. Report only what is wrong, in plain words.', { type: 'daily', at: '07:00' }],
  ['Weekly security look', 'Look through my projects for secrets, outdated dependencies and urgent TODOs. Report what you find. Do not change anything.', { type: 'interval', minutes: 10080 }]];
const routineWhen = (s) => (!s ? '' : s.type === 'interval' ? (s.minutes >= 1440 ? 'Every ' + Math.round(s.minutes / 1440) + ' days' : s.minutes >= 60 ? 'Every ' + Math.round(s.minutes / 60) + ' hours' : 'Every ' + Math.round(s.minutes) + ' minutes') : 'Every day at ' + (s.at || '09:00'));
/** Routines: a goal that Claude works on by itself on a schedule, and a timeline of what it found. */
function routinesCard() {
  const body = h('div', { class: 'stack', style: 'gap:10px' });
  const load = async (patch) => {
    const m = await hubMachine(); if (!m) { fill(body, h('div', { class: 'small muted' }, 'Connect a server first.')); return; }
    let r, t; try { r = patch ? await cm.relay(m.id, 'POST', '/routines', patch) : await cm.relay(m.id, 'GET', '/routines'); t = (await cm.relay(m.id, 'GET', '/routines/timeline?tail=12')).runs || []; } catch (e) { fill(body, h('div', { class: 'small err' }, tooOld(e) ? 'This server is too old for routines. Update it first.' : clean(e))); return; }
    const custom = async () => {
      const name = await askText('A new routine', 'What should it be called?', { placeholder: 'e.g. Morning check', ok: 'Next' }); if (!name || !name.trim()) return;
      const goal = await askText('What should Claude do?', 'It works on its own and writes down what it found. It only reads, unless you change that later.', { placeholder: 'e.g. Look at my open pull requests and tell me which need me', ok: 'Add' }); if (!goal || !goal.trim()) return;
      load({ add: { name: name.trim(), goal: goal.trim(), schedule: { type: 'daily', at: '08:00' }, mode: 'plan' } });
    };
    fill(body, 
      ...(r.routines || []).map((x) => h('div', { class: 'spwrap stack', style: 'gap:4px;padding:10px 12px' }, h('div', { class: 'row' }, h('div', { class: 'grow' }, h('b', {}, x.name), h('div', { class: 'small muted' }, routineWhen(x.schedule) + (x.mode === 'plan' ? ' · reads only' : ' · can edit files'))), toggle(x.enabled, () => load({ update: { id: x.id, enabled: !x.enabled } }))),
        h('div', { class: 'small muted' }, x.goal), h('div', { class: 'row', style: 'gap:8px' }, h('button', { class: 'ghost sm', onclick: () => load({ run: x.id }) }, 'Run now'), h('button', { class: 'ghost sm', onclick: () => load({ remove: x.id }) }, 'Delete')))),
      h('div', { class: 'small muted', style: 'text-transform:uppercase;letter-spacing:.06em' }, 'Add a routine'),
      h('div', { class: 'row wrap' }, ...ROUTINES_READY.map(([n, g, s]) => chip('+ ' + n, false, () => load({ add: { name: n, goal: g, schedule: s, mode: 'plan' } }))), chip('My own…', false, custom)),
      t.length ? h('div', { class: 'small muted', style: 'margin-top:6px;text-transform:uppercase;letter-spacing:.06em' }, 'What it did') : null,
      ...t.map((x) => h('button', { class: 'spitem', style: 'text-align:left', onclick: () => { if (x.session) { setTab('sessions'); openSession({ id: x.session, title: x.name, cwd: '', mid: m.id, mtime: Date.now(), live: false }); } } },
        h('div', { class: 'row' }, h('i', { class: 'pdot', style: 'background:' + (x.status === 'done' ? 'var(--ok)' : x.status === 'failed' ? 'var(--clay)' : 'var(--muted)') }), h('b', { class: 'grow ellip', style: 'margin-left:8px' }, x.name), h('span', { class: 'small muted' }, new Date(x.at).toLocaleString())),
        h('div', { class: 'small muted' }, x.status === 'running' ? 'Working on it…' : (String(x.summary || '').replace(/\*\*|`/g, '').replace(/(^|\s)- /g, '$1· ').trim() || (x.status === 'failed' ? 'It did not finish.' : 'Done.'))))));
  };
  load(); const iv = setInterval(() => { if (body.isConnected) load(); else if (iv && body.dataset.seen) clearInterval(iv); else body.dataset.seen = '1'; }, 15000);   // stops by itself once the card is gone
  return h('div', { class: 'card stack' }, ch('clock', 'Routines', 'Claude works on a goal by itself, on a schedule, and writes down what it found. A new routine only reads, unless you let it edit files.'), body);
}
/** Short notes about you that Claude gets in every chat and routine. */
function notesCard() {
  const body = h('div', { class: 'stack', style: 'gap:8px' });
  const load = async (patch) => {
    const m = await hubMachine(); if (!m) { fill(body, h('div', { class: 'small muted' }, 'Connect a server first.')); return; }
    let r; try { r = await cm.relay(m.id, patch ? 'POST' : 'GET', '/memory', patch); } catch (e) { fill(body, h('div', { class: 'small err' }, tooOld(e) ? 'This server is too old for this. Update it first.' : clean(e))); return; }
    const add = async () => { const t = await askText('Something to remember', 'One short fact or preference. Claude sees it in every chat.', { placeholder: 'e.g. I use metric units and short answers', ok: 'Remember' }); if (t && t.trim()) load({ add: t.trim() }); };
    fill(body, 
      ...(r.notes || []).map((x) => h('div', { class: 'row noterow' }, h('div', { class: 'grow' }, x.text), h('button', { class: 'ghost sm', onclick: () => load({ remove: x.id }) }, 'Forget'))),
      (r.notes || []).length ? null : h('div', { class: 'small muted' }, 'Nothing yet. Add a note and Claude will know it from the next message on.'),
      h('div', { class: 'row' }, h('button', { class: 'ghost sm', onclick: add }, 'Add a note')));
  };
  load();
  return h('div', { class: 'card stack' }, ch('sparkle', 'What Claude remembers', 'Short notes about you or how you like things. Claude gets them in every chat and routine.'), body);
}
/** Your own Anthropic API key: Claude then runs on it (paid per use) instead of your Claude account. Only its last 4 characters ever come back. */
function apiKeyRows(k, load) {
  if (!k) return [];
  const set = async () => { const v = await askText('Anthropic API key', 'Claude runs on this key instead of your Claude account. You pay Anthropic per use; your plan\'s limits no longer apply. Make one at console.anthropic.com.', { placeholder: 'sk-ant-…', ok: 'Use this key', type: 'password' }); if (v && v.trim()) load({ apiKey: v.trim(), useApiKey: true }); };
  return [
    h('div', { class: 'row', title: 'Your Claude account (Pro or Max) or your own API key from console.anthropic.com.' }, h('div', { class: 'grow' }, 'Run Claude on my API key', h('div', { class: 'small muted' }, k.set ? 'Key ending in ' + k.ends + (k.use ? ' · in use' : ' · not in use: your account is used') : 'Off: Claude runs on your Claude account.')),
      k.set ? toggle(!!k.use, () => load({ useApiKey: !k.use })) : h('button', { class: 'ghost sm', onclick: set }, 'Add a key')),
    k.set ? h('div', { class: 'row' }, h('div', { class: 'grow' }), h('button', { class: 'ghost sm', onclick: set }, 'Change key'), h('button', { class: 'ghost sm', onclick: () => load({ apiKey: '' }) }, 'Remove key')) : null,
  ];
}
/** Safety: a snapshot before every run, a spending limit and nightly backups of the chats. */
function safetyCard() {
  const body = h('div', { class: 'stack', style: 'gap:10px' });
  const load = async (patch) => {
    const m = await hubMachine(); if (!m) { fill(body, h('div', { class: 'small muted' }, 'Connect a server first.')); return; }
    let d; try { d = patch ? await cm.relay(m.id, 'POST', '/admin/safety', patch) : await cm.relay(m.id, 'GET', '/admin/safety'); } catch (e) { fill(body, h('div', { class: 'small err' }, tooOld(e) ? 'This server is too old for this. Update it first.' : clean(e))); return; }
    const b = d.budget || {}, bk = d.backups || {}, last = (bk.list || [])[0];
    const chips = (vals, cur, key) => h('div', { class: 'row wrap' }, ...vals.map((v) => chip(v === 0 ? 'Off' : '$' + v, cur === v, () => load({ budget: { perDay: key === 'perDay' ? v : b.perDay, perChat: key === 'perChat' ? v : b.perChat } }))));
    fill(body, 
      h('div', { class: 'row', title: 'Claude explains in everyday words, without jargon or code unless you ask.' }, h('div', { class: 'grow' }, 'Plain language'), toggle(!!d.plain, () => load({ plain: !d.plain }))),
      h('div', { class: 'row', title: 'Claude makes a checklist before it starts on a task (not for a question). You follow it in the chat and on your watch. When this is off, start a message with /plan to get one anyway.' }, h('div', { class: 'grow' }, 'A plan with every task', h('div', { class: 'small muted' }, 'Off: start a message with /plan to get one anyway.')), toggle(d.plans !== false, () => load({ plans: d.plans === false }))),
      d.improve ? h('div', { class: 'stack', style: 'gap:6px' }, h('div', { class: 'grow' }, 'Improve my prompts', h('div', { class: 'small muted' }, 'Haiku rewrites a prompt with more structure so Claude understands it better.')),
        h('div', { class: 'row wrap' }, ...[['off', 'Off'], ['button', 'Button'], ['auto', 'Always']].map(([v, l]) => chip(l, d.improve === v, () => load({ improve: v }))),
          h('span', { class: 'small muted' }, d.improve === 'off' ? 'No button, nothing is rewritten.' : d.improve === 'auto' ? 'Every prompt is improved as you send it (not slash commands).' : 'A button next to Send; you send the improved prompt yourself.'))) : null,
      ...apiKeyRows(d.apiKey, load),
      h('div', { class: 'row', title: 'A copy of the project folder, kept for the last 8 runs. In a chat: the undo button at the top.' }, h('div', { class: 'grow' }, 'Snapshot before every run'), toggle(d.snapshots !== false, () => load({ snapshots: d.snapshots === false }))),
      h('div', { class: 'small muted' }, 'Spending limit per day · used $' + (b.usedDay || 0).toFixed(2)), chips([0, 5, 10, 25, 50, 100], b.perDay || 0, 'perDay'),
      h('div', { class: 'small muted' }, 'Limit per chat'), chips([0, 2, 5, 10, 25], b.perChat || 0, 'perChat'),
      h('div', { class: 'row', title: 'Between 2 and 5 at night, the last 7 are kept. Restoring never overwrites a chat that is newer.' }, h('div', { class: 'grow' }, 'Nightly backup of the chats'), toggle(!!bk.on, () => load({ backups: !bk.on }))),
      h('div', { class: 'row' }, h('div', { class: 'grow small muted' }, last ? 'Last: ' + new Date(last.at).toLocaleString() : 'No backup yet'), h('button', { class: 'ghost sm', onclick: () => load({ backupNow: true }) }, 'Back up now'), last ? h('button', { class: 'ghost sm', onclick: () => load({ restoreBackup: last.name }) }, 'Restore the last') : null));
  };
  load();
  return h('div', { class: 'card stack' }, ch('shield', 'Safety', 'Before every run Hearth keeps a copy of the project, so you can undo everything Claude did. A budget stops runs that would cost more than you want. Backups copy your chats every night.'), body);
}
/** Words that are refused at once without asking, and what was decided lately. */
function rulesCard() {
  const body = h('div', { class: 'stack', style: 'gap:8px' });
  const load = async (patch) => {
    const m = await hubMachine(); if (!m) { fill(body, h('div', { class: 'small muted' }, 'Connect a server first.')); return; }
    let o, lg; try { if (patch) await cm.relay(m.id, 'POST', '/admin/options', patch); o = await cm.relay(m.id, 'GET', '/admin/options'); lg = (await cm.relay(m.id, 'GET', '/admin/decisions?tail=12')).decisions || []; } catch (e) { fill(body, h('div', { class: 'small err' }, tooOld(e) ? 'This server is too old for this. Update it first.' : clean(e))); return; }
    const input = h('input', { placeholder: 'Command words, e.g. rm -rf', style: 'flex:1' }), add = () => { if (input.value.trim()) load({ addDeny: input.value.trim() }); };
    input.onkeydown = (e) => { if (e.key === 'Enter') add(); };
    fill(body, ...(o.denyRules || []).map((r) => h('div', { class: 'row' }, h('span', { class: 'mono grow' }, r.label), h('button', { class: 'ghost sm', 'aria-label': 'Remove ' + r.label, onclick: () => load({ removeDeny: r.id }) }, 'Remove'))),
      h('div', { class: 'row' }, input, h('button', { class: 'ghost sm', onclick: add }, 'Add')),
      lg.length ? h('div', { class: 'small muted', style: 'margin-top:6px;text-transform:uppercase;letter-spacing:.06em' }, 'Lately') : null,
      ...lg.map((x) => h('div', { class: 'row', style: 'align-items:flex-start;gap:8px' }, h('i', { class: 'pdot', style: 'margin-top:7px;background:' + (/^denied/.test(x.result) ? 'var(--clay)' : /^allowed/.test(x.result) ? 'var(--ok)' : 'var(--muted)') }), h('div', { class: 'grow', style: 'min-width:0' }, h('div', { class: 'mono ellip small' }, x.text), h('div', { class: 'small muted' }, x.result)))));
  };
  load();
  return h('div', { class: 'card stack' }, ch('lock', 'Never allow', 'Claude asks before it runs a command. A word you add here is refused at once, without asking: for example "rm -rf" or "sudo". Below you see what was allowed and refused lately.'), body);
}
/** A quick health check of the server: what works, what does not, and what to do about it. */
function doctorCard() {
  const list = h('div', { class: 'stack', style: 'gap:8px' }), btn = h('button', { class: 'ghost sm', onclick: () => run() }, 'Check now');
  const run = async () => {
    const m = (await cm.machines()).find((x) => x.secure) || (await cm.machines())[0]; if (!m) { fill(list, h('div', { class: 'small muted' }, 'Connect a server first.')); return; }
    btn.disabled = true; btn.textContent = 'Checking…'; fill(list);
    try { const r = await cm.relay(m.id, 'GET', '/admin/doctor'); (r.checks || []).forEach((c) => list.append(h('div', { class: 'row', style: 'align-items:flex-start;gap:10px' }, h('span', { class: 'pill ' + (c.ok ? 'ok' : 'warn'), style: 'padding:2px 9px;flex:none' }, h('i'), c.ok ? 'OK' : 'Check'), h('div', { class: 'grow' }, h('div', {}, c.name), h('div', { class: 'small muted' }, c.text), c.fix ? h('div', { class: 'small', style: 'margin-top:2px' }, c.fix) : null)))); }
    catch (e) { list.append(h('div', { class: 'small err' }, /404|unknown|not found/i.test(clean(e)) ? 'This server is too old for the health check. Update it first.' : clean(e))); }
    btn.disabled = false; btn.textContent = 'Check again';
  };
  return h('div', { class: 'card stack' }, ch('server', 'Health check', 'Looks at Claude Code, the projects folder, disk space and the chat files of this server, and says what to do about anything that is wrong.', btn), list);
}
/** Settings as pages: a list of groups on the left, the cards of the chosen group on the right, and About last. */
const SX = { tab: 'connection', find: '', taps: 0, last: 0, ver: '' };
const SX_TABS = [
  ['connection', 'devices', 'Devices', 'Connection', /your devices|computers and servers|^sync|connect your phone/i],
  ['updates', 'sync', 'Updates', 'Connection', /^updates/i],
  ['mods', 'sparkle', 'Mods', 'App', /^mods/i],
  ['notifications', 'bell', 'Notifications', 'App', /alerts|call me|notifications|calls from claude/i],
  ['look', 'paint', 'Appearance', 'App', /appearance|voice|startup/i],
  ['routines', 'clock', 'Routines', 'Server', /^routines|^what it did|^what claude remembers/i],
  ['server', 'server', 'Server', 'Server', /memory|usage runs out|health check|^safety|never allow/i],
  ['tools', 'tool', 'Keys and permissions', 'Server', /api keys|permissions|add a tool/i],
  ['help', 'support', 'Help', 'More', /help|support/i],
];
function sxTabOf(name) { const t = SX_TABS.find((x) => x[4].test(name)); return t ? t[0] : 'help'; }
const FUN_ICONS = {"co2": "cloud", "timesaved": "now", "bulb": "bulb", "bottles": "drop", "pizza": "pizza", "perprompt": "coin", "verbs": "sparkle", "water": "drop", "energy": "bolt", "coffee": "cup", "words": "book", "streak": "fire", "favorite": "sparkle", "busiest": "now", "weekend": "dashboard", "longest": "history", "cache": "chip", "confetti": "party", "sounds": "volume", "pep": "heart", "hello": "globe", "ember": "fire"};
const FUN_FEATURES = [
  ['water', 'Water used', 'A rough guess of the water that cooling the data centres took for what Claude wrote.'],
  ['energy', 'Energy used', 'The electricity behind your replies, shown as phone charges.'],
  ['coffee', 'Coffee money', 'What your Claude work would have cost at API prices, counted in cups of coffee.'],
  ['words', 'Words written', 'How much Claude wrote for you, in words and book pages.'],
  ['streak', 'Streak', 'How many days in a row you used Claude Code.'],
  ['favorite', 'Favourite model', 'The model that did most of your work.'],
  ['busiest', 'Busiest day', 'The day you used Claude the most.'],
  ['weekend', 'Weekend share', 'How much of your work happens on a Saturday or Sunday.'],
  ['longest', 'Longest chat', 'Your longest session in one go.'],
  ['cache', 'Cache savings', 'What caching saved you, at API prices.'],
  ['co2', 'CO₂', 'A rough guess of the CO₂ behind the electricity, shown as meters driven in a car.'],
  ['timesaved', 'Time saved', 'How long it would have taken to type what Claude wrote, at 40 words a minute.'],
  ['bulb', 'Light bulb', 'The energy used, as hours of a 10 watt LED bulb.'],
  ['bottles', 'Water bottles', 'The water estimate, as bottles of half a litre.'],
  ['pizza', 'Pizza money', 'What your Claude work would have cost at API prices, in pizzas of 15 dollars.'],
  ['perprompt', 'Cost per prompt', 'What one prompt of yours is worth on average, at API prices.'],
];
const FUN_TOYS = [
  ['confetti', 'Confetti', 'A burst of confetti when Claude finishes.'],
  ['sounds', 'Little sounds', 'A tiny beep when you send and when Claude is done.'],
  ['pep', 'Daily pep talk', 'A kind line on Home, a new one every day.'],
  ['hello', 'Hello, world', 'Home greets you in another language each day.'],
  ['ember', 'Ember', 'A little flame on Home. Poke it.'],
  ['verbs', 'Playful status words', 'Words like Pondering… and Flibbertigibbeting… while Claude is working.'],
];
const fmtBig = (v) => (v >= 1e9 ? (v / 1e9).toFixed(1) + 'B' : v >= 1e6 ? (v / 1e6).toFixed(1) + 'M' : v >= 1e3 ? (v / 1e3).toFixed(1) + 'k' : String(Math.round(v)));
/** What a beta feature says about the last 30 days: [value, small line], or null when there is nothing to say yet. */
function funLine(id, o) {
  const t = o && o.totals; if (!t) return null; const out = t.out || 0, days = o.days || [];
  if (id === 'water') return out > 0 ? ['≈ ' + (out / 1000 * 2 < 1000 ? Math.round(out / 1000 * 2) + ' ml' : (out / 1000 * 2 / 1000).toFixed(1) + ' L'), 'A rough guess: about 2 ml per 1,000 tokens written'] : null;
  if (id === 'energy') { const wh = out / 1000 * 0.3; return out > 0 ? ['≈ ' + (wh < 1000 ? Math.round(wh) + ' Wh' : (wh / 1000).toFixed(1) + ' kWh'), 'About ' + (wh / 15).toFixed(1) + ' phone charges'] : null; }
  if (id === 'coffee') return t.cost > 0 ? ['≈ ' + Math.round(t.cost / 4) + ' cups', 'At API prices of $' + Math.round(t.cost).toLocaleString() + ', a coffee at $4'] : null;
  if (id === 'words') return out > 0 ? ['≈ ' + fmtBig(out * 0.75) + ' words', 'About ' + Math.round(out * 0.75 / 300).toLocaleString() + ' book pages'] : null;
  if (id === 'streak') return [(t.currentStreak || 0) + ' day' + (t.currentStreak === 1 ? '' : 's'), 'Best streak: ' + (t.longestStreak || 0) + ' days'];
  if (id === 'favorite') return o.favorite ? [o.favorite, 'Did most of your work'] : null;
  if (id === 'busiest') { const d = days.reduce((m, x) => (x.tokens > (m ? m.tokens : 0) ? x : m), null); return d ? [new Date(d.date + 'T12:00:00').toLocaleDateString(undefined, { weekday: 'short', day: 'numeric', month: 'short' }), fmtBig(d.tokens) + ' tokens that day'] : null; }
  if (id === 'weekend') { let we = 0, all = 0; days.forEach((x) => { all += x.tokens; const dw = new Date(x.date + 'T12:00:00').getDay(); if (dw === 0 || dw === 6) we += x.tokens; }); return all > 0 ? [Math.round(we / all * 100) + '%', 'Of your work is on a Saturday or Sunday'] : null; }
  if (id === 'longest') { const m = Math.round((t.longestSessionMs || 0) / 60000); return m > 0 ? [m >= 60 ? Math.floor(m / 60) + 'h ' + (m % 60) + 'm' : m + 'm', 'Your longest session in one go'] : null; }
  if (id === 'co2') { const g = out / 1000 * 0.3 * 0.4; return out > 0 ? ['≈ ' + (g < 1000 ? Math.round(g) + ' g' : (g / 1000).toFixed(1) + ' kg'), 'Like driving ' + Math.round(g / 0.12).toLocaleString() + ' meters in a car'] : null; }
  if (id === 'timesaved') { const hr = out * 0.75 / 40 / 60; return out > 0 ? ['≈ ' + (hr < 1 ? Math.round(hr * 60) + ' min' : hr.toFixed(1) + ' hours'), 'Of typing, at 40 words a minute'] : null; }
  if (id === 'bulb') { const hr = out / 1000 * 0.3 / 10; return out > 0 ? ['≈ ' + (hr < 1 ? Math.round(hr * 60) + ' min' : hr.toFixed(1) + ' hours'), 'Of a 10 watt LED bulb'] : null; }
  if (id === 'bottles') return out > 0 ? ['≈ ' + (out / 1000 * 2 / 500).toFixed(1) + ' bottles', 'Of half a litre each'] : null;
  if (id === 'pizza') return t.cost > 0 ? ['≈ ' + (t.cost / 15).toFixed(1) + ' pizzas', 'At $15 a pizza'] : null;
  if (id === 'perprompt') return t.prompts > 0 && t.cost > 0 ? ['$' + (t.cost / t.prompts).toFixed(2), 'Per prompt, on average, at API prices'] : null;
  if (id === 'cache') return t.cacheSaved > 0 ? ['$' + Math.round(t.cacheSaved).toLocaleString(), 'Saved by caching, at API prices'] : null;
  return null;
}
function withSettingsMenu(p) {
  if (!SX.ver) cm.version().then((v) => { SX.ver = v; if (tab === 'settings') render(); });
  const st = S.settings, set = async (patch) => { S.settings = await cm.setSettings(patch); render(); };
  const cards = [...p.children].filter((c) => c.querySelector && c.querySelector('.chead .label'));
  const head = p.querySelector(':scope > .head');
  const pane = h('div', { class: 'spane' }), nav = h('nav', { class: 'snav', 'aria-label': 'Settings' });
  const beta = !!st.betaUnlocked;
  const tabs = [...SX_TABS.map((t) => ({ id: t[0], ic: t[1], label: t[2], group: t[3] })), ...(beta ? [{ id: 'beta', ic: 'tour', label: 'Beta features', group: 'More' }] : []), { id: 'about', ic: 'info', label: 'About', group: 'More' }];
  if (!tabs.some((t) => t.id === SX.tab)) SX.tab = 'connection';
  const aboutCard = () => {
    const logo = h('button', { class: 'about-logo', 'aria-label': 'Hearth logo', onclick: () => {
      const now = Date.now(); SX.taps = now - SX.last > 2500 ? 1 : SX.taps + 1; SX.last = now;
      if (SX.taps >= 10) { SX.taps = 0; if (st.betaUnlocked) toast('Beta features are already on.'); else { set({ betaUnlocked: true }).then(() => { SX.tab = 'beta'; render(); toast('Beta features unlocked. Find them in Settings.'); }); } }
      else if (SX.taps >= 5 && !st.betaUnlocked) toast((10 - SX.taps) + ' more taps…');
    }, html: sparkSVG(72) });
    const info = (label, val) => h('div', { class: 'row inforow' }, h('div', { class: 'grow' }, label), h('div', { class: 'small muted' }, val));
    const link = (ic, t, sub, url) => h('button', { class: 'row linkrow', onclick: () => cm.openExternal(url) }, icon(ic), h('div', { class: 'grow', style: 'text-align:left' }, t, h('div', { class: 'small muted' }, sub)), icon('back'));
    return h('div', { class: 'stack', style: 'gap:14px' },
      h('div', { class: 'card about' }, logo, h('h2', { style: 'margin:6px 0 0' }, 'Hearth'), h('div', { class: 'small muted' }, 'Version ' + (SX.ver)), h('div', { class: 'muted', style: 'max-width:380px' }, 'Claude Code, on your phone and your computer.')),
      h('div', { class: 'card stack', style: 'gap:0' }, info('Version', SX.ver), info('System', navigator.platform + ' · Electron ' + (navigator.userAgent.match(/Electron\/([\d.]+)/) || [])[1]), info('Made by', 'Warre and Claude')),
      h('div', { class: 'card stack', style: 'gap:0' }, link('support', 'Source code', 'github.com/veelvoer/hearth', 'https://github.com/veelvoer/hearth'), link('tour', 'Release notes', 'What changed in every version', 'https://github.com/veelvoer/hearth/releases'), link('support', 'Contact', 'hearth.support1@gmail.com', 'mailto:hearth.support1@gmail.com')),
      h('div', { class: 'small muted' }, 'Hearth is an independent app, not made by or affiliated with Anthropic. Your usage limits come from what Claude Code reports on your own computer or server; Hearth never sees your Claude login.'));
  };
  const betaCard = () => {
    const on = st.betaOn || {};
    const group = (list) => h('div', { class: 'card stack', style: 'gap:0' }, ...list.map(([id, title, about]) => h('div', { class: 'row inforow', title: about }, h('span', { class: 'ftile' }, icon(FUN_ICONS[id] || 'tour')), h('div', { class: 'grow' }, title), toggle(!!on[id], () => set({ betaOn: { ...on, [id]: !on[id] } })))));
    return h('div', { class: 'stack', style: 'gap:14px' }, h('div', { class: 'sgroup', style: 'margin:0 4px' }, 'Numbers'), group(FUN_FEATURES), h('div', { class: 'sgroup', style: 'margin:6px 4px 0' }, 'Just for fun'), group(FUN_TOYS),
      h('div', {}, h('button', { class: 'ghost sm', onclick: () => { SX.tab = 'about'; set({ betaUnlocked: false, betaOn: {} }); } }, 'Hide beta features')));
  };
  const draw = () => {
    nav.innerHTML = ''; pane.innerHTML = '';
    const q = SX.find.trim().toLowerCase();
    nav.append(h('input', { class: 'sfind', type: 'search', placeholder: 'Find a setting', 'aria-label': 'Find a setting', value: SX.find, oninput: (e) => { SX.find = e.target.value; draw(); const i = nav.querySelector('.sfind'); i.focus(); i.setSelectionRange(i.value.length, i.value.length); } }));
    let lastGroup = '';
    for (const t of tabs) {
      if (q && !(t.label + ' ' + cards.filter((c) => sxTabOf(c.querySelector('.chead .label').textContent) === t.id).map((c) => c.textContent).join(' ')).toLowerCase().includes(q)) continue;
      if (t.group !== lastGroup && !q) { lastGroup = t.group; nav.append(h('div', { class: 'sgroup' }, t.group)); }
      nav.append(h('button', { class: 'snavitem' + (t.id === SX.tab && !q ? ' on' : ''), onclick: () => { SX.tab = t.id; SX.find = ''; morph(() => { draw(); content.scrollTop = 0; }); } }, h('span', { class: 'ftile' }, icon(t.ic)), h('span', {}, t.label)));
    }
    const title = q ? 'Search results' : (tabs.find((t) => t.id === SX.tab) || tabs[0]).label;
    pane.append(h('h2', { class: 'spane-title' }, title));
    if (q) { const hit = cards.filter((c) => c.textContent.toLowerCase().includes(q)); hit.forEach((c) => pane.append(c)); if (!hit.length) pane.append(h('div', { class: 'muted' }, 'Nothing matches “' + SX.find + '”.')); return; }
    if (SX.tab === 'about') pane.append(aboutCard());
    else if (SX.tab === 'beta') pane.append(betaCard());
    else cards.filter((c) => sxTabOf(c.querySelector('.chead .label').textContent) === SX.tab).forEach((c) => pane.append(c));
    pane.querySelectorAll('.card > .small.muted, .card .stack > .small.muted').forEach((d) => { if (d.textContent.length > 70) { const card = d.closest('.card'); if (card && !card.title) card.title = d.textContent; d.classList.add('sx-tip'); } });
    pane.querySelectorAll('.card .row > .grow > .small.muted').forEach((d) => { const row = d.closest('.row'); if (row && d.textContent.length > 12 && !row.title) { row.title = d.textContent; d.classList.add('sx-tip'); } });   // the explaining words wait in a tooltip, so the page is the controls
  };
  draw();
  return h('div', { class: 'page sx' }, h('div', { class: 'snavwrap' }, h('h1', { class: 'sx-title' }, 'Settings'), nav), pane);
}

/** Which computers and servers this app talks to. Chats pick from these; the first own computer is the default. */
/** One place that shows how the server, this laptop, the synced projects folder and your phone fit together. */
function devicesCard() {
  const card = h('div', { class: 'card stack' }, ch('devices', 'Your devices', 'How the server, this computer, the synced projects folder and your phone fit together.'), h('div', { class: 'small muted' }, 'Checking…'));
  const dot = (ok) => h('span', { class: 'pill ' + (ok ? 'ok' : 'warn'), style: 'padding:2px 9px' }, h('i'), ok ? 'OK' : 'Check');
  const row = (name, ok, text) => h('div', { class: 'row' }, h('div', { class: 'grow' }, h('div', {}, name), h('div', { class: 'small muted' }, text)), dot(ok));
  let showing = false;
  const draw = async () => {
    let st; try { st = await cm.hubStatus(); } catch { st = null; }
    card.innerHTML = '';
    card.append(ch('devices', 'Your devices', 'How the server, this computer, the synced projects folder and your phone fit together.'));
    if (!st || !st.server) {
      card.append(h('div', { class: 'small muted' }, 'Connect your server below (paste the pairing link in “Computers and servers”). Then your laptop, the server and your phone work as one: chats and projects stay in sync, and work moves to your laptop whenever it is online.'));
      return;
    }
    const sv = st.server, sync = (x) => (!x || !x.available ? 'sync not running' : x.state === 'idle' && !x.needFiles ? 'up to date' : `syncing${x.needFiles ? ', ' + x.needFiles + ' files left' : ''}`);
    card.append(row('Server · ' + sv.name, sv.online, sv.online ? 'Online. ' + (sv.queued ? sv.queued + ' task(s) waiting for your laptop.' : 'Nothing waiting.') : 'Cannot be reached right now. It reconnects on its own.'));
    const linked = sv.online && sv.laptop && sv.laptop.toLowerCase() === String(st.me).toLowerCase();
    card.append(row('This laptop · ' + st.me, !!linked, linked ? 'Linked: the server hands work to it while it is online.' : sv.online ? 'Not linked yet (a moment after startup, or restart the app).' : 'Waiting for the server.'));
    const lsOk = st.local && st.local.sync && st.local.sync.available && st.local.sync.state === 'idle' && !st.local.sync.needFiles;
    card.append(row('Projects folder sync', !!(lsOk && sv.sync && sv.sync.available), `Laptop: ${sync(st.local && st.local.sync)} · Server: ${sync(sv.sync)}`));
    card.append(row('Phone', sv.listeners > 1, sv.listeners > 1 ? 'Connected devices are listening for updates.' : 'No phone is connected right now.'));
    const out = h('div', { class: 'stack', style: 'gap:6px' });
    out.append(h('button', { class: 'ghost sm', onclick: async () => {
      out.innerHTML = '';
      try {
        const r = await cm.phoneCode(); showing = true; setTimeout(() => { showing = false; }, 600000);
        out.append(h('div', { class: 'small muted' }, 'On your phone: Settings → Computers and servers → Add. Enter the address and this code (valid 10 minutes):'),
          h('div', { class: 'row' }, h('div', { style: 'font:600 30px ui-monospace,monospace;letter-spacing:.16em' }, r.code.replace(/(\d{3})(\d{3})/, '$1 $2')), h('div', { class: 'small muted' }, r.address)));
      } catch (e) { out.append(h('div', { class: 'small err' }, clean(e))); }
    } }, 'Add a phone'), );
    card.append(out);
  };
  draw();
  const t = setInterval(() => { if (!card.isConnected) return clearInterval(t); if (!showing) draw(); }, 15000);
  return card;
}

/** Is everything in sync? Files and chats, in plain words, with a button to sync right now. */
function syncCard() {
  const card = h('div', { class: 'card stack' }, ch('sync', 'Sync', 'Your project files and chats are kept the same on this computer, your server and your phone. “Sync now” checks right away.'), h('div', { class: 'small muted' }, 'Checking…'));
  const draw = async () => {
    let st = null; try { st = await cm.relay('local', 'GET', '/sync/status'); } catch { /* none */ }
    card.innerHTML = ''; card.append(ch('sync', 'Sync', 'Your project files and chats are kept the same on this computer, your server and your phone. “Sync now” checks right away.'));
    if (!st || st.role === 'single' || !st.linked) { card.append(h('div', { class: 'small muted' }, 'Not connected to a server yet. Connect one under “Computers and servers” and your files and chats will stay the same everywhere.')); return; }
    const f = st.files && st.files.last, c = st.last;
    const ago = (t) => (t ? ago2(t) : 'not yet');
    const ago2 = (t) => { const s = Math.round((Date.now() - t) / 1000); return s < 60 ? 'just now' : s < 3600 ? Math.round(s / 60) + ' min ago' : Math.round(s / 3600) + ' h ago'; };
    const row = (name, okk, text) => h('div', { class: 'row' }, h('div', { class: 'grow' }, h('div', {}, name), h('div', { class: 'small muted' }, text)), h('span', { class: 'pill ' + (okk ? 'ok' : 'warn'), style: 'padding:2px 9px' }, h('i'), okk ? 'OK' : 'Check'));
    card.append(row('Project files', !!(f && f.ok), f ? `${st.files.tracked || 0} files kept the same · last check ${ago(f.at)}` + (f.paused ? ' · ' + f.paused : '') + (f.errors && f.errors.length ? ' · ' + f.errors[0] : '') : 'Waiting for the first check'));
    card.append(row('Chats', !!(c && c.ok), c ? `${c.localChats || 0} chats · last check ${ago(c.at)}` + (c.errors && c.errors.length ? ' · ' + c.errors[0] : '') : 'Waiting for the first check'));
    if ((st.pending || []).length) card.append(h('div', { class: 'small' }, st.pending.length + ' project(s) from your server are waiting to be installed. Look for the card in the corner.'));
    const rej = (st.files && st.files.rejected) || [];
    if (rej.length) card.append(h('div', { class: 'stack', style: 'gap:6px' }, h('div', { class: 'small muted' }, 'Projects you said no to (they are not copied to this computer):'), rej.map((n) => h('div', { class: 'row' }, h('div', { class: 'grow' }, n), h('button', { class: 'ghost sm', onclick: async () => { try { await cm.relay('local', 'POST', '/sync/projects/allow', { names: [n] }); } catch { /* shown on next refresh */ } draw(); } }, 'Offer again')))));
    const b = h('button', { class: 'ghost sm', onclick: async () => { b.textContent = 'Syncing…'; try { await cm.relay('local', 'POST', '/sync/now', {}); } catch { /* shown below */ } draw(); } }, 'Sync now');
    card.append(b);
  };
  draw();
  const t = setInterval(() => { if (!card.isConnected) return clearInterval(t); draw(); }, 20000);
  return card;
}

function computersCard() {
  const card = h('div', { class: 'card stack' }, ch('server', 'Computers and servers'));   // the heading must be there at once: the settings menu sorts the cards by it before the list below has loaded
  let found = [], pairing = null;
  const draw = async () => {
    const ms = await cm.machines();
    SS.machines = ms;
    card.innerHTML = '';
    card.append(ch('server', 'Computers and servers', 'The computers and servers this app talks to. Chats run on whichever you pick. Add a server with its address and 6-digit code, or scan your Wi-Fi.', ibtn('refresh', 'Scan the Wi-Fi', async () => { found = await cm.discover(); draw(); }, 'ghost sm'), ibtn('plus', 'Add a computer or server', () => { pairing = pairing ? null : {}; draw(); }, 'ghost sm')));
    for (const m of ms) card.append(h('div', { class: 'row' }, h('div', { class: 'grow' }, h('div', {}, m.name), h('div', { class: 'small muted' }, (m.secure ? 'Server · ' : m.local ? 'This computer' : 'Computer · ') + (m.local ? '' : m.host))),
      m.local ? null : h('button', { class: 'link', onclick: async () => { SS.machines = await cm.removeMachine(m.id); if (SS.mid === m.id) SS.mid = null; draw(); } }, 'Remove')));
    for (const f of found.filter((x) => !ms.some((m) => m.host === x.host))) card.append(h('div', { class: 'row small' }, h('div', { class: 'grow' }, f.name + ' · found on your network'), h('button', { class: 'link', onclick: () => { pairing = f; draw(); } }, 'Pair')));
    if (pairing) {
      const f = pairing, name = h('input', { placeholder: 'Name (optional)', value: f.name || '' }), host = h('input', { placeholder: 'Pairing link, https://… or 192.168.1.20', value: f.host ? (f.port === 47601 ? f.host : f.host + ':' + f.port) : '' });
      const tok = h('input', { placeholder: 'Token (not needed with a link)', style: 'font-family:ui-monospace,monospace' }), err = h('div', { class: 'small err' });
      card.append(name, host, tok, err, h('button', { class: 'primary sm', onclick: async () => {
        try { await cm.addMachine({ name: name.value, host: host.value, token: tok.value }); pairing = null; found = []; draw(); } catch (e) { err.textContent = clean(e); }
      } }, 'Connect'));
    }
  };
  draw();
  return card;
}

/** Updates for this computer, your phone and the server, with a button to look for them right now. */
/** How much memory the server may use: a share of what is free when it starts. Default 75%. Applies when the server starts again. */
function memoryCard() {
  const card = h('div', { class: 'card stack' }, ch('server', 'Server memory', 'The most memory the server program may use, as a share of the memory that is free when it starts. 75% is the default. It takes effect when the server starts again.'));
  const body = h('div', { class: 'stack' }, h('div', { class: 'small muted' }, 'Loading…'));
  card.append(body);
  (async () => {
    let m;
    try { const ms = await cm.machines(); m = ms.find((x) => x.secure) || ms.find((x) => x.local) || ms[0]; if (!m) { body.innerHTML = ''; body.append(h('div', { class: 'small muted' }, 'No server connected.')); return; } }
    catch { return; }
    let info, picked = null;
    const draw = () => {
      body.innerHTML = '';
      const cur = picked == null ? info.pct : picked;
      body.append(h('div', { class: 'row wrap' }, [[25, '25%'], [50, '50%'], [75, '75% (default)'], [90, '90%'], [0, 'No limit']].map(([v, l]) => chip(l, cur === v, () => { picked = v; draw(); }))));
      const want = cur === 0 ? null : Math.max(256, Math.floor(Math.min(info.availableMb * cur / 100, info.totalMb * 0.9)));
      body.append(h('div', { class: 'small muted' }, `${m.name}: ${info.availableMb} MB free of ${info.totalMb} MB. Using ${info.usedMb} MB now. ` + (want ? `Limit for ${cur}%: about ${want} MB.` : 'No limit of its own.')));
      if (picked != null && picked !== info.pct) {
        body.append(h('div', { class: 'row wrap' }, h('button', { class: 'primary sm', onclick: () => save(info.canRestart) }, info.canRestart ? 'Save and restart the server' : 'Save'),
          h('button', { class: 'ghost sm', onclick: () => { picked = null; draw(); } }, 'Cancel')));
      }
    };
    const save = async (restart) => {
      try { await cm.relay(m.id, 'POST', '/admin/memory', { pct: picked, restart }); info = { ...info, pct: picked }; picked = null; toast(restart ? 'Saved. The server restarts now.' : 'Saved. It applies the next time the server starts.'); draw(); }
      catch (e) { toast(clean(e)); }
    };
    try { info = await cm.relay(m.id, 'GET', '/admin/memory'); draw(); }
    catch (e) { body.innerHTML = ''; body.append(h('div', { class: 'small muted' }, 'This server has no memory setting yet. Update it first.')); }
  })();
  return card;
}
/** When the plan limit stops a chat: carry on by itself once usage is back (on every connected computer), or ask each time. */
function usageOutCard() {
  const card = h('div', { class: 'card stack' }, ch('bell', 'When your usage runs out', 'A chat that hits your plan limit stops. Hearth can ask you if it should carry on when your usage is back, or carry on without asking.'));
  const body = h('div', { class: 'small muted' }, 'Loading…'); card.append(body);
  (async () => {
    let ms = [], on = false;
    try { ms = await cm.machines(); const first = ms.find((x) => x.secure) || ms[0]; if (first) on = !!(await cm.relay(first.id, 'GET', '/admin/options')).autoContinue; } catch { /* older server */ }
    const draw = () => {
      body.className = ''; body.innerHTML = '';
      body.append(h('div', { class: 'row' }, h('div', { class: 'grow' }, 'Continue by itself when I have usage again', h('div', { class: 'small muted' }, on ? 'The chat carries on after the limit resets, and you get a heads-up.' : 'You get a notification and choose whether to continue.')),
        toggle(on, async () => { const next = !on; let bad = 0; for (const m of ms) { try { await cm.relay(m.id, 'POST', '/admin/options', { autoContinue: next }); } catch { bad++; } } if (bad < ms.length) on = next; if (bad) toast(bad === ms.length ? 'Could not save. Update the server first.' : 'Saved on some computers only. Update the others.'); draw(); })));
    };
    draw();
  })();
  return card;
}
/** Hearth API keys: let your own apps use Claude through your server, on your plan's usage. */
function apiKeysCard() {
  const card = h('div', { class: 'card stack' }, ch('server', 'API keys', 'Keys for your own apps. They use your plan\'s usage instead of credits. Low usage keys may only use light models and effort, high usage keys the strong ones, general keys everything. Add a daily limit, a point of the weekly usage where the key stops, and an expiry date. The guide is in docs/API.md in the Hearth repository.'));
  const body = h('div', { class: 'stack' }, h('div', { class: 'small muted' }, 'Loading…')); card.append(body);
  (async () => {
    let m; try { const ms = await cm.machines(); m = ms.find((x) => x.secure) || ms.find((x) => x.local) || ms[0]; } catch { /* none */ }
    if (!m) { body.innerHTML = ''; body.append(h('div', { class: 'small muted' }, 'No server connected.')); return; }
    let data = null, fresh = null, kind = 'low'; const draft = { kind: '', models: [], efforts: [], session: 'none', sessionStopPct: 0, weekStopPct: 0 };
    const load = async () => { try { data = await cm.relay(m.id, 'GET', '/admin/apikeys'); } catch { data = null; } draw(); };
    const draw = () => {
      body.innerHTML = '';
      if (!data || !Array.isArray(data.keys) || !data.presets) { body.append(h('div', { class: 'small muted' }, 'This server has no API keys yet. Update it first.')); return; }
      if (fresh) body.append(h('div', { class: 'warnnote stack' }, h('b', {}, 'Copy your key now. It is shown only once.'), h('div', { class: 'mono small', style: 'word-break:break-all;user-select:all' }, fresh.key),
        h('div', { class: 'row' }, h('button', { class: 'primary sm', onclick: () => { cm.copy ? cm.copy(fresh.key) : navigator.clipboard.writeText(fresh.key); toast('Key copied'); } }, 'Copy'), h('button', { class: 'ghost sm', onclick: () => { fresh = null; draw(); } }, 'Done'))));
      data.keys.forEach((k) => body.append(h('div', { class: 'row crow' }, h('div', { class: 'grow', style: 'min-width:0' }, h('b', {}, k.name), h('div', { class: 'small muted' }, `${k.kind} · …${k.ends} · ${k.models.join('/')}${k.expiresAt ? ' · until ' + new Date(k.expiresAt).toLocaleDateString() : ''}${k.perDay ? ` · ${k.usedToday}/${k.perDay} today` : ` · ${k.usedToday} today`}${k.weekStopPct ? ` · stops at ${k.weekStopPct}% week` : ''}${k.sessionStopPct ? ` · ${k.sessionStopPct}% session` : ''}${k.session && k.session !== 'none' ? ' · remembers' : ''}${k.revoked ? ' · revoked' : ''}`)),
        !k.revoked ? h('button', { class: 'ghost sm', onclick: async () => { if (confirm('Revoke ' + k.name + '? Apps using it stop working.')) { try { await cm.relay(m.id, 'POST', '/admin/apikeys/revoke', { id: k.id }); } catch (e) { toast(clean(e)); } load(); } } }, 'Revoke') : null,
        h('button', { class: 'ghost sm', onclick: async () => { if (confirm('Delete ' + k.name + '?')) { try { await cm.relay(m.id, 'POST', '/admin/apikeys/delete', { id: k.id }); } catch (e) { toast(clean(e)); } load(); } } }, 'Delete'))));
      if (!data.keys.length) body.append(h('div', { class: 'small muted' }, 'No keys yet.'));
      const name = h('input', { placeholder: 'Name, e.g. my bot' }), days = h('input', { type: 'number', min: '0', placeholder: 'Expires in days (empty: never)', style: 'width:210px' }), perDay = h('input', { type: 'number', min: '0', placeholder: 'Requests a day (empty: no limit)', style: 'width:210px' });
      const preset = data.presets[kind]; if (draft.kind !== kind) { draft.kind = kind; draft.models = preset.models.slice(); draft.efforts = preset.efforts.slice(); }
      const multi = (all, picked) => h('div', { class: 'row wrap' }, ...all.map((v) => chip(v, picked.includes(v), () => { const i = picked.indexOf(v); if (i >= 0) { if (picked.length > 1) picked.splice(i, 1); } else picked.push(v); draw(); })));
      const slider = (label, key) => { const out = h('b', {}, draft[key] ? draft[key] + '%' : 'Never'), r = h('input', { type: 'range', min: '0', max: '100', step: '5', value: String(draft[key] || 0), style: 'flex:1', oninput: () => { draft[key] = Number(r.value); out.textContent = draft[key] ? draft[key] + '%' : 'Never'; } }); return h('div', { class: 'row' }, h('span', { class: 'small', style: 'width:170px' }, label), r, out); };
      body.append(h('div', { class: 'small muted' }, 'New key'), h('div', { class: 'row wrap' }, ...[['low', 'Low usage'], ['high', 'High usage'], ['general', 'General']].map(([v, l]) => chip(l, kind === v, () => { kind = v; draw(); }))),
        h('div', { class: 'small muted' }, 'Models it may use'), multi(data.models, draft.models), h('div', { class: 'small muted' }, 'Effort levels it may use'), multi(data.efforts, draft.efforts),
        h('div', { class: 'small muted' }, 'Memory'), h('div', { class: 'row wrap' }, ...[['none', 'None: every call is new'], ['key', 'One session: it remembers the code'], ['named', 'A session per name']].map(([v, l]) => chip(l, draft.session === v, () => { draft.session = v; draw(); }))),
        slider('Stop at this much of the 5-hour session', 'sessionStopPct'), slider('Stop at this much of the week', 'weekStopPct'),
        h('div', { class: 'row wrap' }, name, days, perDay),
        h('div', {}, h('button', { class: 'primary sm', onclick: async () => { try { fresh = await cm.relay(m.id, 'POST', '/admin/apikeys', { kind, name: name.value, models: draft.models, efforts: draft.efforts, session: draft.session, sessionStopPct: draft.sessionStopPct, weekStopPct: draft.weekStopPct, expiresInDays: Number(days.value) || 0, perDay: Number(perDay.value) || 0 }); } catch (e) { toast(clean(e)); } load(); } }, 'Make key')));
    };
    load();
  })();
  return card;
}
/** What the server may do for you: work in any folder, Full auto, chats with root rights, and the commands allowed for good. */
function permsCard() {
  const card = h('div', { class: 'card stack' }, ch('server', 'Server permissions', 'Choose how much Claude may do on your server. Nothing here applies to your own computers.'));
  const body = h('div', { class: 'stack' }, h('div', { class: 'small muted' }, 'Loading…')); card.append(body);
  (async () => {
    let m, o;
    try { const ms = await cm.machines(); m = ms.find((x) => x.secure) || ms.find((x) => x.local) || ms[0]; if (!m) { body.innerHTML = ''; body.append(h('div', { class: 'small muted' }, 'No server connected.')); return; } o = await cm.relay(m.id, 'GET', '/admin/options'); }
    catch { body.innerHTML = ''; body.append(h('div', { class: 'small muted' }, 'This server has no permission settings yet. Update it first.')); return; }
    const save = async (patch) => { try { o = { ...o, ...(await cm.relay(m.id, 'POST', '/admin/options', patch)) }; draw(); } catch (e) { toast(clean(e)); } };
    const sw = (title, sub, on, fn, disabled) => h('div', { class: 'row' }, h('div', { class: 'grow' }, title, h('div', { class: 'small muted' }, sub)), disabled ? h('span', { class: 'small muted' }, 'fixed') : toggle(on, fn));
    const draw = () => {
      body.innerHTML = '';
      if (o.outsideAvailable) body.append(sw('Work outside the projects folder', 'Browse the whole server and start a chat in any folder.', o.outside !== false, () => save({ outside: !o.outside })));
      body.append(sw('Allow Full auto', 'Claude may run anything in a chat that is set to Full auto, without asking.', !!o.bypass, () => save({ bypass: !o.bypass }), o.bypassFixed));
      body.append(sw('Allow chats with root rights', 'A chat can run as root through sudo, and Claude is told it is root. Friends’ prompts in a shared chat never run as root.', !!o.root, () => save({ root: !o.root })));
      if (o.root) {
        const rr = o.rootReady || {};
        const status = h('div', { class: rr.ok ? 'small' : 'warnnote' }, rr.ok ? h('span', {}, h('b', { style: 'color:var(--ok)' }, '● Ready. '), rr.how || '') : h('span', {}, h('b', {}, 'Not possible yet: '), rr.why || 'sudo is not available.'));
        const test = h('button', { class: 'ghost sm', onclick: async (e) => { e.target.disabled = true; e.target.textContent = 'Checking…'; try { o = { ...o, ...(await cm.relay(m.id, 'POST', '/admin/options', { recheck: true })) }; } catch (er) { toast(clean(er)); } draw(); } }, 'Check again');
        body.append(status, h('div', { class: 'row wrap' }, test, !rr.ok && rr.line ? h('button', { class: 'ghost sm', onclick: () => { try { navigator.clipboard.writeText(rr.line); toast('Copied. Add it with: sudo visudo'); } catch { toast(rr.line); } } }, 'Copy the sudoers line') : null));
      }
      body.append(h('div', { class: 'subtitle' }, 'Commands allowed for good'));
      if (!(o.rules || []).length) body.append(h('div', { class: 'small muted' }, 'None yet. When Claude asks to run a command, choose “Yes, and don’t ask again”.'));
      for (const r of (o.rules || [])) body.append(h('div', { class: 'row' }, h('span', { class: 'mono grow' }, r.label || r.prefix), h('button', { class: 'ghost sm', onclick: () => save({ removeRule: r.id }) }, 'Remove')));
      const inp = h('input', { placeholder: 'Add a command, e.g. npm test', style: 'max-width:280px' });
      const add = () => { const v = inp.value.trim(); if (v) save({ addPrefix: v }); };
      inp.onkeydown = (e) => { if (e.key === 'Enter') add(); };
      body.append(h('div', { class: 'row wrap' }, inp, h('button', { class: 'ghost sm', onclick: add }, 'Add')));
    };
    draw();
  })();
  return card;
}
function updatesCard() {
  const rows = h('div', { class: 'stack', style: 'gap:10px' });
  const checkBtn = h('button', { class: 'ghost sm' }, 'Check'), goBtn = h('button', { class: 'primary sm', style: 'display:none' }, 'Update now'), histBtn = h('button', { class: 'ghost sm', onclick: () => window.showPatchHistory && window.showPatchHistory() }, 'What changed');
  const note = h('div', { class: 'small muted' });
  const ver = h('span', { class: 'small muted' }); cm.version().then((v) => { ver.textContent = 'Hearth ' + v; }).catch(() => {});
  const card = h('div', { class: 'card stack' }, ch('sync', 'Updates', 'Hearth looks on GitHub for a newer version. The app, your server and (on the phone) the phone app update themselves; press Update when it shows.', ver), rows, h('div', { class: 'row' }, checkBtn, goBtn, histBtn, h('div', { class: 'grow' }), note));
  const NAMES = [['desktop', 'This computer', 'the app and its background service'], ['phone', 'Phone app', 'built here and installed over USB'], ['server', 'Server', 'your server']];
  let det = null;
  const draw = () => {
    rows.innerHTML = '';
    if (!det) { rows.append(h('div', { class: 'small muted' }, 'Checking…')); return; }
    if (det.unavailable) { rows.append(h('div', { class: 'small muted' }, det.unavailable)); return; }
    const names = det.mode === 'release' ? [['desktop', 'This app', 'downloads the new version from GitHub'], ['server', 'Server', 'your server'], ['phone', 'Phone app', 'updates itself']] : (det.github ? [['github', 'Code on GitHub', 'the newest version of Hearth'], ...NAMES] : NAMES);
    for (const [k, name, what] of names) {
      const r = det[k] || {};
      rows.append(h('div', { class: 'row' }, h('span', { class: 'pill ' + (r.need ? 'warn' : r.na && k !== 'phone' ? '' : 'ok') }, h('i')), icon(k === 'server' ? 'server' : k === 'phone' ? 'phone' : k === 'github' ? 'git' : 'devices'), h('div', { class: 'grow' }, h('div', {}, name), h('div', { class: 'small ' + (r.need ? '' : 'muted') }, r.text || '')), info(what)));
    }
    const any = ['github', ...NAMES.map((x) => x[0])].some((k) => det[k] && det[k].need);
    goBtn.style.display = any ? '' : 'none';
    if (rows.querySelector('.serverrow') === null && det.server && !det.server.na) rows.append(h('div', { class: 'row serverrow' }, h('div', { class: 'grow small muted' }, 'Server stuck or offline in Hearth? A stuck server also restarts itself within a couple of minutes.'), h('button', { class: 'ghost sm', onclick: async () => { if (!confirm('Restart your server? It is back in a few seconds.')) return; try { const ms = await cm.machines(), m = ms.find((x) => x.secure) || ms[0]; const r = await cm.relay(m.id, 'POST', '/admin/restart', {}).catch(async (e) => { if (/working|busy/i.test(clean(e)) && confirm('Claude is working on the server. Restart anyway? That stops it.')) return cm.relay(m.id, 'POST', '/admin/restart', { force: true }); throw e; }); toast(r && r.restarting ? 'Restarting… it is back in a few seconds.' : 'Done.'); } catch (e) { toast(clean(e)); } } }, 'Restart server')));
    note.textContent = det.checkedAt ? 'Checked ' + new Date(det.checkedAt).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) : '';
  };
  const check = async () => {
    checkBtn.disabled = true; checkBtn.textContent = 'Checking…';
    try { det = await cm.updateCheck(); } catch (e) { det = { unavailable: clean(e) }; }
    checkBtn.disabled = false; checkBtn.textContent = 'Check'; draw();
  };
  checkBtn.onclick = check;
  goBtn.onclick = () => { const want = {}; for (const k of ['github', ...NAMES.map((x) => x[0])]) want[k] = !!(det && det[k] && det[k].need); cm.updateRun(want); };
  draw(); check();
  return card;
}

function pairCard() {
  const card = h('div', { class: 'card stack' }, ch('phone', 'Connect your phone'), h('div', { class: 'small muted' }, 'Checking…'));
  cm.pairInfo().then(async (i) => {
    card.innerHTML = '';
    card.append(ch('phone', 'Connect your phone'));
    if (i.error) { card.append(h('div', { class: 'small err' }, 'The phone connection could not start: ' + i.error)); return; }
    if (!i.claude) card.append(h('div', { class: 'small err' }, 'Claude Code was not found on this computer. Install it from claude.com/claude-code, then restart this app.'));
    card.append(h('ol', { class: 'oblist small' }, h('li', {}, 'Put your phone on the same Wi-Fi as this computer.'), h('li', {}, 'Open Hearth on the phone and tap “Find my computer”.'), h('li', {}, 'A card appears here. Press Accept. Done!')));
    // quicker: scan this. It holds the address and the 6-digit code (used once, then a new one), never the key itself
    if (i.code && i.addresses.length && typeof globalThis.qrSVG === 'function') {
      const qrLink = (code) => 'hearth://pair?url=' + encodeURIComponent('http://' + i.addresses[0] + ':' + i.port) + '&code=' + encodeURIComponent(code) + '&name=' + encodeURIComponent(i.name || '');
      const box = h('div', { class: 'pairqr', style: 'background:#fff;padding:8px;border-radius:12px;width:184px;height:184px;flex:none', html: globalThis.qrSVG(qrLink(i.code), { size: 168 }) });
      card.append(h('div', { class: 'row', style: 'gap:16px;align-items:center' }, box,
        h('div', { class: 'small muted grow' }, 'Or scan this with the phone: in Hearth, tap “Scan QR code” and confirm. The code inside works once and only on this Wi-Fi.')));
      let shown = i.code;
      const tick = setInterval(async () => {   // the code changes once a phone used it: keep the picture current
        if (!box.isConnected) { clearInterval(tick); return; }
        const now = await cm.pairInfo().catch(() => null);
        if (now && now.code && now.code !== shown) { shown = now.code; box.innerHTML = globalThis.qrSVG(qrLink(now.code), { size: 168 }); }
      }, 4000);
    }
    card.append(h('div', { class: 'row' }, h('div', { class: 'grow' }, h('div', {}, 'Tell me when a phone wants to connect'), h('div', { class: 'small muted' }, 'A notification and a card. If you turn it off, requests still wait here for two minutes.')),
      toggle(S.settings.pairNotify !== false, async () => { S.settings = await cm.setSettings({ pairNotify: S.settings.pairNotify === false }); render(); })));
    const waiting = await cm.pairRequests().catch(() => []);
    waiting.forEach((r) => card.append(h('div', { class: 'row crow' }, h('div', { class: 'grow' }, h('b', {}, r.name), h('div', { class: 'small muted' }, 'wants to connect · ' + r.ip)),
      h('button', { class: 'ghost sm', onclick: async () => { await cm.decidePair(r.id, false); render(); } }, 'Decline'), h('button', { class: 'primary sm', onclick: async () => { await cm.decidePair(r.id, true); render(); } }, 'Accept'))));
    card.append(devicesList());
    if (i.external) card.append(h('div', { class: 'small muted' }, 'A background service on this computer handles your phone. Pair with the address and code below.'));
    card.append(h('details', { class: 'small muted' }, h('summary', {}, 'Other ways to connect (address and code)'),
      h('div', { class: 'stack', style: 'gap:6px;margin-top:8px' },
        h('div', {}, 'If your phone cannot find this computer, type this in the Hearth app under “Enter the address myself”:'),
        h('div', { class: 'row' }, h('div', { style: 'font:600 30px ui-monospace,monospace;letter-spacing:.18em' }, (i.code || '').replace(/(\d{3})(\d{3})/, '$1 $2')), h('button', { class: 'link', onclick: async () => { await cm.newPairCode(); render(); } }, 'New code')),
        h('div', {}, 'Address: ' + (i.addresses.length ? i.addresses.map((x) => x + (i.port === 47601 ? '' : ':' + i.port)).join(' or ') : 'check your network')),
        i.tailscale ? h('div', {}, 'Away from home with Tailscale: ' + i.tailscale + (i.port === 47601 ? '' : ':' + i.port)) : h('div', {}, 'Away from home? Install the free app Tailscale on this computer and your phone. Hearth then shows a second address here.'),
        i.platform === 'win32' ? h('div', {}, 'If Windows asks, allow Hearth through the firewall on private networks.') : null,
        h('div', { class: 'row' }, h('div', { class: 'grow' }, h('div', {}, 'Allow connections from the internet'), h('div', {}, 'Advanced. Only if you opened a port on your router. It is not encrypted, so Tailscale is the safer way.')),
          toggle(!!i.allowRemote, async () => { S.settings = await cm.setSettings({ allowRemote: !i.allowRemote }); toast('Restart Hearth to apply this', () => cm.relaunch()); render(); })))));
  }).catch(() => { card.append(h('div', { class: 'row' }, h('div', { class: 'small err grow' }, 'Could not read the connection status.'), h('button', { class: 'ghost sm', onclick: () => card.replaceWith(pairCard()) }, 'Try again'))); });
  return card;
}

/** Devices with access: each paired phone or computer has its own key, so a lost one can be cut off alone. */
function devicesList() {
  const box = h('div', { class: 'stack', style: 'gap:6px' });
  const seen = (ms) => { if (!ms) return 'not used yet'; const m = Math.round((Date.now() - ms) / 60000); return 'last seen ' + (m < 1 ? 'just now' : m < 60 ? m + ' min ago' : m < 2880 ? Math.round(m / 60) + ' h ago' : Math.round(m / 1440) + ' days ago'); };
  const draw = async () => {
    let r; try { r = await cm.relay('local', 'GET', '/keys'); } catch { box.innerHTML = ''; return; }   // an older relay has no device keys
    const devs = ((r && r.keys) || []).filter((k) => k.scope === 'device');
    box.innerHTML = '';
    box.append(h('div', { class: 'label' }, 'Devices with access'));
    if (!devs.length) { box.append(h('div', { class: 'small muted' }, 'No paired devices yet. Phones paired before this version use the main key.')); return; }
    devs.forEach((k) => box.append(h('div', { class: 'row crow' }, h('div', { class: 'grow' }, h('b', {}, k.name), h('div', { class: 'small muted' }, seen(k.lastSeen) + (k.lastIp ? ' · ' + k.lastIp : ''))),
      h('button', { class: 'ghost sm', onclick: async (e) => { e.target.disabled = true; try { await cm.relay('local', 'DELETE', '/keys?id=' + encodeURIComponent(k.id)); } catch (x) { toast('Could not remove it: ' + clean(x)); } draw(); } }, 'Remove'))));
    box.append(h('div', { class: 'row' }, h('div', { class: 'grow small muted' }, 'Lost a device? Remove all, then pair the ones you still have again.'),
      h('button', { class: 'ghost sm', onclick: async () => {
        if (!confirm('Remove all ' + devs.length + ' paired device(s)? Each one must pair again to get back in.')) return;
        try { await cm.relay('local', 'POST', '/keys/revoke-all-devices', {}); } catch (x) { toast('Could not remove them: ' + clean(x)); }
        draw();
      } }, 'Remove all')));
  };
  draw();
  return box;
}

function hooksCard() {
  const card = h('div', { class: 'card stack' }, h('div', { class: 'label' }, 'Calls from Claude Code'), h('div', { class: 'small muted' }, 'Checking…'));
  cm.pairInfo().then((i) => {
    card.innerHTML = '';
    card.append(h('div', { class: 'label' }, 'Calls from Claude Code'),
      h('div', { class: 'small muted' }, 'Lets Claude Code tell this app when it finishes a task, asks you a question, or needs permission, so your phone can ring. This adds three small hooks to your Claude Code settings (a backup is made first). Turn on “Call me” in the phone app to receive them.'),
      h('div', { class: 'row' }, h('span', { class: 'pill ' + (i.hooks ? 'ok' : '') }, h('i'), i.hooks ? 'Enabled' : 'Not enabled'), h('div', { class: 'grow' }),
        i.hooks ? h('button', { class: 'ghost sm', onclick: async () => { await cm.removeHooks(); render(); } }, 'Remove')
          : h('button', { class: 'primary sm', onclick: async () => { await cm.installHooks(); render(); } }, 'Enable')));
  });
  return card;
}

// system colors: follow the desktop's accent color
const FLAME_OUT = 'M256 96c10 52 78 86 78 170a78 78 0 0 1-156 0c0-34 18-58 34-76 2 24 14 38 28 44-8-50 4-98 16-138z';
const FLAME_IN = 'M256 262c6 26 38 40 38 72a38 38 0 0 1-76 0c0-20 10-30 20-42 2 12 8 18 14 20-4-24 0-38 4-50z';
const shade = (hex, f) => { const n = parseInt(hex.slice(1), 16); const c = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((x) => Math.max(0, Math.min(255, Math.round(f >= 0 ? x + (255 - x) * f : x * (1 + f))))); return '#' + c.map((x) => x.toString(16).padStart(2, '0')).join(''); };
/** The app's icon (window corner, taskbar, tray) in the colors you picked. */
function updateAppIcon(accent) {
  try {
    const c = document.createElement('canvas'); c.width = c.height = 256; const g = c.getContext('2d'), a = accent || '#F0643C';
    const grad = g.createLinearGradient(0, 0, 256, 256); grad.addColorStop(0, accent ? shade(a, .14) : '#FF8A4C'); grad.addColorStop(1, accent ? shade(a, -.18) : '#E5484D');
    g.fillStyle = grad; g.beginPath(); g.roundRect(0, 0, 256, 256, 56); g.fill();
    g.save(); g.scale(.5, .5); g.fillStyle = '#fff'; g.fill(new Path2D(FLAME_OUT)); g.fillStyle = '#FFD3A8'; g.fill(new Path2D(FLAME_IN)); g.strokeStyle = '#fff'; g.lineWidth = 24; g.lineCap = 'round'; g.beginPath(); g.moveTo(150, 392); g.lineTo(362, 392); g.stroke(); g.restore();
    cm.setIcon(c.toDataURL('image/png'));
  } catch { /* keep the default icon */ }
}
/** Colors: Hearth's own, the desktop's accent color, or one you pick. */
/** Frosted glass and animations are switches: off means plain solid panels and no motion, which is much lighter on weak graphics. */
function applyPerf() {
  const st = S.settings || {}, r = document.documentElement;
  const m3 = st.style === 'material';   // Material 3: flat tonal surfaces (see m3.css), so the frosted glass is off
  if (m3) r.dataset.style = 'm3'; else delete r.dataset.style;
  r.classList.toggle('noglass', st.glass !== true || m3);
  r.classList.toggle('dockglass', m3 && st.glass === true);   // in Material 3 the frosted glass is only the floating dock
  r.classList.toggle('noanim', st.motion === false);
  r.classList.toggle('simpleview', st.simpleView === true);   // the tool and command details are hidden: a chat only shows the conversation
}
const SURF_VARS = ['--bg', '--card', '--side', '--line', '--line-ctl', '--ink', '--muted', '--active', '--bubble', '--m3-surface', '--m3-surface-lowest', '--m3-surface-low', '--m3-surface-container', '--m3-surface-high', '--m3-surface-highest', '--m3-on-surface', '--m3-on-surface-variant', '--m3-outline', '--m3-outline-variant', '--m3-error', '--m3-primary-container', '--m3-on-primary-container', '--m3-secondary-container', '--m3-on-secondary-container'];
/** The desktop's own surfaces and text, mapped onto both looks (Hearth's names and the Material 3 roles). null puts back the app's own. */
function applySystemSurfaces(p) {
  const r = document.documentElement.style;
  SURF_VARS.forEach((v) => r.removeProperty(v));
  document.documentElement.toggleAttribute('data-syspal', !!p);
  if (!p) return;
  const mix = (a, b, pct) => `color-mix(in oklab, ${a} ${pct}%, ${b})`;
  const surface = p.surface || mix(p.text, p.bg, 6), raised = p.raised || mix(p.text, p.bg, 11), line = p.line || mix(p.text, p.bg, 18), muted = p.muted || mix(p.text, p.bg, 62);
  const set = { '--bg': p.bg, '--card': surface, '--side': p.bg, '--line': line, '--line-ctl': mix(muted, line, 50), '--ink': p.text, '--muted': muted, '--active': raised, '--bubble': raised,
    '--m3-surface': p.bg, '--m3-surface-lowest': mix(p.bg, '#000', 80), '--m3-surface-low': mix(surface, p.bg, 50), '--m3-surface-container': surface, '--m3-surface-high': raised, '--m3-surface-highest': mix(line, raised, 55),
    '--m3-on-surface': p.text, '--m3-on-surface-variant': muted, '--m3-outline': mix(muted, line, 50), '--m3-outline-variant': line };
  if (p.accent) Object.assign(set, { '--m3-primary-container': mix(p.accent, p.bg, 34), '--m3-on-primary-container': mix(p.accent, p.text, 35), '--m3-secondary-container': mix(p.accent, raised, 20), '--m3-on-secondary-container': mix(p.accent, p.text, 25) });
  if (p.error) set['--m3-error'] = p.error;
  for (const [k, v] of Object.entries(set)) r.setProperty(k, v);
}
async function applyPalette() {
  applyPerf();
  const root = document.documentElement, pal = (S.settings && S.settings.palette) || 'claude';
  let a = null;
  // a desktop that hands over its whole theme (the Oxide window manager): its surfaces and text too, not only the accent
  const sp = pal === 'system' && cm.systemPalette ? await cm.systemPalette().catch(() => null) : null;
  const mode = (S.settings && S.settings.theme) || 'system';
  applySystemSurfaces(sp && (mode === 'system' || (mode === 'dark') === !sp.light) ? sp : null);
  if (pal === 'system') a = (sp && sp.accent) || await cm.accent(); else if (pal === 'custom') a = (S.settings && S.settings.customAccent) || '#F0643C';
  if (!a) { root.removeAttribute('data-palette'); ['--accent', '--onclay'].forEach((v) => root.style.removeProperty(v)); updateAppIcon(null); return; }
  const n = parseInt(a.slice(1), 16), lum = (0.299 * ((n >> 16) & 255) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255)) / 255;
  root.dataset.palette = 'system';
  root.style.setProperty('--accent', a);
  root.style.setProperty('--onclay', lum > 0.62 ? '#111111' : '#ffffff');
  if (sp && sp.ink && sp.accent === a) root.style.setProperty('--onclay', sp.ink);   // the desktop's own text color on its accent
  updateAppIcon(a);
}
setInterval(() => { if (S.settings && S.settings.palette === 'system') applyPalette(); }, 20000);

// ───────────────────────── wiring ─────────────────────────
/** Redraws a screen only when what it shows has changed: no flicker on every refresh. */
let lastSig = '';
const sigOf = () => JSON.stringify([tab, S.signedIn, S.usage, S.error, S.settings, S.history && S.history.length, typeof D !== 'undefined' ? [D.err, D.stats && { ...D.stats, generated: 0 }, D.live && D.live.length, D.voice] : 0, typeof UR !== 'undefined' ? UR.data && { ...UR.data, generated: 0 } : 0]);
function softRender() { const sig = sigOf(); if (sig === lastSig) return; lastSig = sig; render(); }
cm.on('usage', (s) => { const pal = S.settings && S.settings.palette, accent0 = S.settings && S.settings.customAccent; S = s; applyPerf(); if (pal !== (S.settings || {}).palette || accent0 !== (S.settings || {}).customAccent) applyPalette(); if (tab === 'dashboard' || tab === 'now' || tab === 'history' || !S.signedIn) softRender(); else { lastSig = sigOf(); renderNav(); } });
cm.on('goto', (t) => setTab(t));
cm.on('open-session', async (o) => { SS.machines = await cm.machines(); SS.mid = o.machine; openSession({ id: o.session, title: o.title || 'Session', cwd: o.cwd, mid: o.machine, live: true }, o.voice); });
setInterval(() => { if (tab === 'now' || tab === 'history') render(); }, 30000);
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => render());
cm.state().then(async (s) => { S = s; await applyPalette(); render(); setTimeout(() => { if (S.signedIn && typeof loadDashboard === 'function') { loadDashboard(); setTimeout(() => typeof loadUsageReport === 'function' && loadUsageReport(), 1500); } }, 1500); });   // warm the dashboard so the first visit does not have to wait

/** The highlight of a selected chip or menu item is its own element that glides to the next one. The buttons never move. */
const HL = new Map();   // group number -> where its highlight was
function placeHighlights() {
  const groups = new Map();
  document.querySelectorAll('.chip.on, #nav .tabs button.on').forEach((on) => { const p = on.parentElement; if (p && !p.closest('.ttip, .infopop')) groups.set(p, on); });
  let g = 0;
  for (const [parent, on] of groups) {
    if (parent.querySelectorAll(':scope > .chip.on').length > 1) { const old = parent.querySelector(':scope > .hl'); if (old) old.remove(); parent.classList.remove('hlready'); continue; }   // several selected at once (alert levels): each keeps its own fill
    const key = g++, nav = parent.classList.contains('tabs');
    if (getComputedStyle(parent).position === 'static') parent.style.position = 'relative';
    let pill = parent.querySelector(':scope > .hl');
    const rect = { l: on.offsetLeft, t: on.offsetTop, w: on.offsetWidth, h: on.offsetHeight };
    const kids = [...parent.children].filter((x) => !x.classList.contains('hl')), sig = kids.length + ':' + (nav ? 'nav' : (kids[0] && kids[0].textContent));   // the highlight itself does not count
    if (!pill) {
      pill = document.createElement('i'); pill.className = 'hl' + (nav ? ' navhl' : ''); parent.prepend(pill); parent.classList.add('hlready');
      const old = HL.get(key);
      const from = old && old.sig === sig && matchMedia('(prefers-reduced-motion: no-preference)').matches ? old.rect : rect;
      pill.style.transition = 'none'; pill.style.cssText += `;left:${from.l}px;top:${from.t}px;width:${from.w}px;height:${from.h}px`;
      void pill.offsetWidth; pill.style.transition = '';
    }
    pill.style.left = rect.l + 'px'; pill.style.top = rect.t + 'px'; pill.style.width = rect.w + 'px'; pill.style.height = rect.h + 'px';
    HL.set(key, { rect, sig });
  }
}
let hlQueued = false;
new MutationObserver(() => { if (hlQueued) return; hlQueued = true; setTimeout(() => { hlQueued = false; placeHighlights(); }, 0); }).observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['class'] });
window.addEventListener('resize', () => placeHighlights());

/** Numbers count up (or down) to their new value, and rings fill to it, instead of jumping. Works on elements marked data-num / data-ring. */
const NUMS = new Map(), RINGS = new Map();
const FMT = { int: (n) => String(Math.round(n)), pct: (n) => String(Math.floor(n)), n: (n) => (typeof fmtN === 'function' ? fmtN(n) : String(Math.round(n))), money: (n) => (typeof money === 'function' ? money(n) : '$' + n.toFixed(2)) };
/** A number element that counts up to [value]. */
const num = (tag, cls, value, fmt, key) => h(tag, { class: cls || '', 'data-num': String(value), 'data-fmt': fmt, 'data-key': key }, FMT[fmt](value));
let numTimer = 0;
function animateNums() {
  const els = [...document.querySelectorAll('[data-num]')];
  const jobs = els.map((e) => { const key = e.dataset.key, to = Number(e.dataset.num), from = NUMS.has(key) ? NUMS.get(key) : 0; NUMS.set(key, to); return { e, from, to, f: FMT[e.dataset.fmt] }; }).filter((j) => j.from !== j.to);
  els.forEach((e) => { if (!jobs.some((j) => j.e === e)) e.textContent = FMT[e.dataset.fmt](Number(e.dataset.num)); });
  const rings = [...document.querySelectorAll('[data-ring]')];
  rings.forEach((c) => { const key = c.dataset.ring, to = c.dataset.dash, from = RINGS.get(key); RINGS.set(key, to); if (from && from !== to) { c.style.transition = 'none'; c.setAttribute('stroke-dasharray', from); void c.getBoundingClientRect(); c.style.transition = ''; requestAnimationFrame(() => c.setAttribute('stroke-dasharray', to)); setTimeout(() => c.setAttribute('stroke-dasharray', to), 30); } else if (!from) { const full = to.split(' ')[1]; c.style.transition = 'none'; c.setAttribute('stroke-dasharray', '0 ' + full); void c.getBoundingClientRect(); c.style.transition = ''; setTimeout(() => c.setAttribute('stroke-dasharray', to), 30); } });
  if (!jobs.length) return;
  const t0 = performance.now(), D = 700; clearInterval(numTimer);
  jobs.forEach((j) => { j.e.textContent = j.f(j.from); });
  numTimer = setInterval(() => { const k = Math.min(1, (performance.now() - t0) / D), ease = 1 - Math.pow(1 - k, 3); jobs.forEach((j) => { j.e.textContent = j.f(j.from + (j.to - j.from) * ease); }); if (k >= 1) clearInterval(numTimer); }, 33);
}
new MutationObserver(() => { clearTimeout(window.__nt); window.__nt = setTimeout(animateNums, 0); }).observe(document.getElementById('content'), { childList: true });
