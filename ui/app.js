/* Pare UI. Vanilla DOM, no framework, no build step. */
'use strict';

const $ = (sel, root = document) => root.querySelector(sel);
const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

function fmt(n) {
  if (!n) return '0 B';
  const u = ['B', 'KB', 'MB', 'GB', 'TB'];
  let v = n, i = 0;
  while (v >= 1000 && i < u.length - 1) { v /= 1000; i++; }
  return `${i === 0 ? v : v.toFixed(1)} ${u[i]}`;
}
const pct = (a, b) => (b ? Math.min(100, Math.round((a / b) * 100)) : 0);
const rel = (ts) => {
  const d = Math.floor(Date.now() / 1000) - ts;
  if (d < 60) return 'just now';
  if (d < 3600) return `${Math.floor(d / 60)} min ago`;
  if (d < 86400) return `${Math.floor(d / 3600)} h ago`;
  return `${Math.floor(d / 86400)} d ago`;
};

const ICONS = {
  spark: '<path d="M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594z" /><path d="M20 2v4" /><path d="M22 4h-4" /><circle cx="4" cy="20" r="2" />',
  broom: '<path d="m16 22-1-4" /><path d="M19 14a1 1 0 0 0 1-1v-1a2 2 0 0 0-2-2h-3a1 1 0 0 1-1-1V4a2 2 0 0 0-4 0v5a1 1 0 0 1-1 1H6a2 2 0 0 0-2 2v1a1 1 0 0 0 1 1" /><path d="M19 14H5l-1.973 6.767A1 1 0 0 0 4 22h16a1 1 0 0 0 .973-1.233z" /><path d="m8 22 1-4" />',
  shield: '<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z" /><path d="m9 12 2 2 4-4" />',
  gauge: '<path d="m12 14 4-4" /><path d="M3.34 19a10 10 0 1 1 17.32 0" />',
  apps: '<rect width="7" height="7" x="3" y="3" rx="1" /><rect width="7" height="7" x="14" y="3" rx="1" /><rect width="7" height="7" x="14" y="14" rx="1" /><rect width="7" height="7" x="3" y="14" rx="1" />',
  layers: '<path d="M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83z" /><path d="M2 12a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 12" /><path d="M2 17a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 17" />',
  map: '<path d="M14.106 5.553a2 2 0 0 0 1.788 0l3.659-1.83A1 1 0 0 1 21 4.619v12.764a1 1 0 0 1-.553.894l-4.553 2.277a2 2 0 0 1-1.788 0l-4.212-2.106a2 2 0 0 0-1.788 0l-3.659 1.83A1 1 0 0 1 3 19.381V6.618a1 1 0 0 1 .553-.894l4.553-2.277a2 2 0 0 1 1.788 0z" /><path d="M15 5.764v15" /><path d="M9 3.236v15" />',
  wrench: '<path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.106-3.105c.32-.322.863-.22.983.218a6 6 0 0 1-8.259 7.057l-7.91 7.91a1 1 0 0 1-2.999-3l7.91-7.91a6 6 0 0 1 7.057-8.259c.438.12.54.662.219.984z" />',
  chat: '<path d="M22 17a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 21.286V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2z" />',
  gear: '<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915" /><circle cx="12" cy="12" r="3" />',
  search: '<path d="m21 21-4.34-4.34" /><circle cx="11" cy="11" r="8" />',
  chev: '<path d="m9 18 6-6-6-6" />',
  check: '<path d="M20 6 9 17l-5-5" />',
  alert: '<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3" /><path d="M12 9v4" /><path d="M12 17h.01" />',
  trash: '<path d="M10 11v6" /><path d="M14 11v6" /><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6" /><path d="M3 6h18" /><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />',
  folder: '<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />',
  cpu: '<path d="M12 20v2" /><path d="M12 2v2" /><path d="M17 20v2" /><path d="M17 2v2" /><path d="M2 12h2" /><path d="M2 17h2" /><path d="M2 7h2" /><path d="M20 12h2" /><path d="M20 17h2" /><path d="M20 7h2" /><path d="M7 20v2" /><path d="M7 2v2" /><rect x="4" y="4" width="16" height="16" rx="2" /><rect x="8" y="8" width="8" height="8" rx="1" />',
  memory: '<path d="M12 12v-2" /><path d="M12 18v-2" /><path d="M16 12v-2" /><path d="M16 18v-2" /><path d="M2 11h1.5" /><path d="M20 18v-2" /><path d="M20.5 11H22" /><path d="M4 18v-2" /><path d="M8 12v-2" /><path d="M8 18v-2" /><rect x="2" y="6" width="20" height="10" rx="2" />',
  disk: '<path d="M10 16h.01" /><path d="M2.212 11.577a2 2 0 0 0-.212.896V18a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-5.527a2 2 0 0 0-.212-.896L18.55 5.11A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z" /><path d="M21.946 12.013H2.054" /><path d="M6 16h.01" />',
  bolt: '<path d="M15.914 4a1.5 1.5 0 0 0-2.474-1.561l-9 9A1.5 1.5 0 0 0 5.5 14h4.002a.5.5 0 0 1 .471.666L8.086 20a1.5 1.5 0 0 0 2.475 1.56l9-9A1.5 1.5 0 0 0 18.5 10h-3.997a.5.5 0 0 1-.472-.667z" />',
  lock: '<rect width="18" height="11" x="3" y="11" rx="2" ry="2" /><path d="M7 11V7a5 5 0 0 1 10 0v4" />',
  refresh: '<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8" /><path d="M21 3v5h-5" /><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16" /><path d="M8 16H3v5" />',
};

const icon = (name, cls = '') => `<svg class="ico ${cls}" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[name] || ''}</svg>`;
const hydrateIcons = (root) => $$('[data-ico]', root).forEach((n) => (n.innerHTML = icon(n.dataset.ico)));

/* ---------- ipc ---------- */
let seq = 0;
const pending = new Map();
window.__ipc = {
  resolve(id, payload) {
    const p = pending.get(id);
    if (!p) return;
    pending.delete(id);
    p.done(payload);
  },
  progress(id, data) {
    const p = pending.get(id);
    if (p && p.progress) p.progress(data);
  },
};
function call(cmd, args = {}, progress) {
  const id = ++seq;
  return new Promise((done) => {
    pending.set(id, { done, progress });
    window.ipc.postMessage(JSON.stringify({ id, cmd, args }));
  });
}
const drag = () => window.ipc.postMessage(JSON.stringify({ id: 0, cmd: 'drag' }));

/* ---------- state ---------- */
const MODULES = [
  { id: 'smart', group: 'Start', label: 'Overview', icon: 'spark' },
  { id: 'cleanup', group: 'Clean', label: 'Junk', icon: 'broom' },
  { id: 'protection', group: 'Clean', label: 'Security', icon: 'shield' },
  { id: 'performance', group: 'Tune', label: 'Speed', icon: 'gauge' },
  { id: 'clutter', group: 'Files', label: 'Big Files', icon: 'layers' },
  { id: 'spacelens', group: 'Files', label: 'Storage', icon: 'map' },
  { id: 'applications', group: 'Files', label: 'Apps', icon: 'apps' },
  { id: 'tools', group: 'More', label: 'Tools', icon: 'wrench' },
];

const S = {
  view: 'smart',
  boot: null,
  settings: {},
  stats: null,
  sel: new Set(),
  junk: null,
  dev: null,
  shredFiles: [],
  tab: 'caches',
  clutterTab: 'large',
  apps: null,
  appQuery: '',
  appTab: 'apps',
  packages: [],
  appRequest: 0,
  removing: false,
  appSel: null,
  leftovers: null,
  privacy: null,
  malware: null,
  perf: null,
  spacePath: '',
  spaceTree: null,
  busy: null,
  progress: null,
};

/* ---------- shell ---------- */
function renderNav() {
  const groups = {};
  for (const m of MODULES) (groups[m.group] ||= []).push(m);
  $('#nav').innerHTML = Object.entries(groups)
    .map(([g, items]) => `<div class="nav-group">${g}</div>` +
      items.map((m) => `<button class="nav-item ${S.view === m.id ? 'active' : ''}" data-go="${m.id}">
        <span class="ico" data-ico="${m.icon}"></span>${m.label}
        ${badgeFor(m.id)}
      </button>`).join(''))
    .join('');
  hydrateIcons($('#nav'));
  $$('.nav-item').forEach((b) => b.addEventListener('click', () => go(b.dataset.go)));
}

function badgeFor(id) {
  if (id === 'cleanup' && S.junk) {
    const n = S.junk.groups.reduce((a, g) => a + g.size, 0);
    return n > 0 ? `<span class="badge">${fmt(n)}</span>` : '';
  }
  if (id === 'protection' && S.malware) {
    const n = S.malware.findings.length;
    return n > 0 ? `<span class="badge">${n}</span>` : '';
  }
  return '';
}

function go(id) {
  S.view = id;
  S.sel.clear();
  renderNav();
  render();
}

function head({ eyebrow, title, sub, actions = '' }) {
  return `<div class="page-head"><div>
    <div class="eyebrow">${esc(eyebrow)}</div><h1>${esc(title)}</h1>
    ${sub ? `<p>${sub}</p>` : ''}
  </div>${actions ? `<div class="page-actions">${actions}</div>` : ''}</div>`;
}

function render() {
  const v = $('#view');
  const views = {
    smart: viewSweep, cleanup: viewDebris, protection: viewWatch, performance: viewPulse,
    applications: viewApps, clutter: viewBulk, spacelens: viewMap, tools: viewKit,
  };
  v.innerHTML = `<div class="view-inner">${(views[S.view] || viewSweep)()}</div>`;
  hydrateIcons(v);
  wire();
}

/* ---------- shared ---------- */
const isDup = (g) => g.id.startsWith('dup_');

/// Long paths get the home folder folded to ~, then the head is clipped so the
/// end (which is the part that tells you where the file lives) stays readable.
function shortPath(p, clip = true) {
  const h = S.boot?.home || '';
  let s = h && p.startsWith(h) ? '~' + p.slice(h.length) : p;
  if (clip && s.length > 62) s = '…' + s.slice(s.length - 61);
  return s;
}

function groupRows(groups, expandAll = false) {
  if (!groups.length) return emptyState('Nothing here', 'This category is already tidy.');
  return groups.map((g) => {
    const keep = isDup(g) ? g.items[0] : null;
    const selectable = keep ? g.items.slice(1) : g.items;
    const on = selectable.length > 0 && selectable.every((i) => S.sel.has(i.path));
    const part = selectable.some((i) => S.sel.has(i.path));
    const sub = keep
      ? `${shortPath(keep.path.split('/').slice(0, -1).join('/'))} · ${g.items.length} copies`
      : `${g.hint}${g.items.length ? ` · ${g.items.length} item${g.items.length > 1 ? 's' : ''}` : ''}`;
    return `
    <div class="group ${expandAll ? 'open' : ''}" data-group="${esc(g.id)}">
      <div class="group-head">
        <button class="check ${on ? 'on' : part ? 'part' : ''}" data-toggle-group="${esc(g.id)}" aria-label="Select ${esc(g.title)}"></button>
        <div class="row-main"><div class="row-title">${esc(g.title)}</div>
          <div class="row-sub">${esc(sub)}</div></div>
        <span class="row-size">${fmt(g.size)}</span>
        <button class="row-chev" data-expand="${esc(g.id)}" aria-label="Expand ${esc(g.title)}">${icon('chev')}</button>
      </div>
      <div class="items">
        ${(expandAll ? g.items : g.items.slice(0, 60)).map((i, idx) => {
          const locked = keep && idx === 0;
          const label = isDup(g) ? i.path.split('/').pop() : i.name;
          return `<div class="row" ${locked ? '' : `data-path="${esc(i.path)}"`} data-dup="${locked ? 'keep' : ''}">
            <button class="check ${locked ? 'locked' : S.sel.has(i.path) ? 'on' : ''}" ${locked ? 'disabled title="Original, kept by default"' : ''} aria-label="Select ${esc(label)}"></button>
            <div class="row-main"><div class="row-title">${esc(label)}${locked ? ' <span class="tag">keep</span>' : ''}${!isDup(g) && i.sub && i.age_days != null ? ` <span class="tag age">${urgency(i.age_days)}</span>` : ''}</div>
              ${isDup(g) ? `<div class="row-sub">${esc(i.path)}</div>` : i.sub ? `<div class="row-sub">${esc(i.sub)}</div>` : ''}</div>
            <span class="row-size">${fmt(i.size)}</span>
          </div>`;
        }).join('')}
        ${g.items.length > 60 && !expandAll ? `<div class="row-sub" style="padding:8px 12px">and ${g.items.length - 60} more…</div>` : ''}
      </div>
    </div>`;
  }).join('');
}

function emptyState(title, sub) {
  return `<div class="empty"><div class="big">${esc(title)}</div><div>${esc(sub)}</div></div>`;
}

function selectionBar(allItems) {
  const chosen = allItems.filter((i) => S.sel.has(i.path));
  const size = chosen.reduce((a, i) => a + i.size, 0);
  return `<div class="actionbar">
    <span class="summary">${chosen.length ? `<b>${chosen.length}</b> selected · <b>${fmt(size)}</b>` : 'Nothing selected'}</span>
    <div class="spacer"></div>
    <button class="btn small" data-act="select-all">Select all</button>
    <button class="btn primary small" data-act="clean" ${chosen.length ? '' : 'disabled'}>${icon('broom')} Remove</button>
  </div>`;
}

/* ---------- sweep ---------- */
function viewSweep() {
  const junk = S.junk?.groups?.reduce((a, g) => a + g.size, 0) || 0;
  const threats = S.malware?.findings?.length || 0;
  const scanning = S.busy === 'smart';
  const ring = 2 * Math.PI * 68;
  const share = S.stats ? pct(junk, S.stats.disk.total - S.stats.disk.free || 1) : 0;
  const label = junk ? 'reclaimable' : 'ready';
  return head({
    eyebrow: 'Start',
    title: 'Overview',
    sub: 'One pass over caches, threats and upkeep. Nothing leaves without your approval.',
    actions: `<button class="btn primary" data-act="smart">${icon(scanning ? 'refresh' : 'spark')} ${scanning ? 'Working…' : 'Scan now'}</button>`,
  }) + `
  <div class="card hero">
    <div class="ring">
      <svg width="168" height="168" viewBox="0 0 168 168">
        <circle class="track" cx="84" cy="84" r="68" fill="none" stroke-width="8"/>
        <circle class="fill" cx="84" cy="84" r="68" fill="none" stroke-width="8"
          stroke-dasharray="${ring}" stroke-dashoffset="${ring - (ring * Math.max(share, 3)) / 100}"/>
      </svg>
      <div class="ring-center"><b>${junk ? fmt(junk) : '—'}</b><span>${label}</span></div>
    </div>
    <div class="hero-copy">
      <h2>${junk ? `${fmt(junk)} you can take back` : 'Look before you delete'}</h2>
      <p>${junk ? 'Every group can be unchecked first. Nothing is removed without your approval.' : 'Caches, logs, trash, duplicates, threat signals and maintenance state, measured in one run.'}</p>
      <div class="hero-actions">
        <button class="btn primary" data-act="smart">${icon('spark')} ${junk ? 'Scan again' : 'Start'}</button>
        ${junk ? `<button class="btn" data-go="cleanup">See junk</button>` : ''}
        <span class="hint">${S.stats ? `${fmt(S.stats.disk.free)} free of ${fmt(S.stats.disk.total)}` : ''}</span>
      </div>
      ${scanning ? '<div class="progress-line"><i></i></div>' : ''}
    </div>
  </div>
  <div class="grid three" style="margin-top:14px">
    <div class="card stat"><div class="label">${icon('broom')} Reclaimable</div><div class="value">${junk ? fmt(junk) : '—'}</div><div class="foot">${S.junk ? 'Caches, logs, trash, leftovers' : 'Run a sweep to measure'}</div></div>
    <div class="card stat"><div class="label">${icon('shield')} Signals</div><div class="value">${S.malware ? threats : '—'}</div><div class="foot">${S.malware ? (threats ? 'Look before removing' : 'Nothing suspicious') : 'Startup items and downloads'}</div></div>
    <div class="card stat"><div class="label">${icon('gauge')} Chores</div><div class="value">${S.perf ? S.perf.tasks.length : '—'}</div><div class="foot">DNS, RAM, snapshots, index</div></div>
  </div>
  <div class="card" style="margin-top:14px">
    <div class="card-head"><h2>What one pass covers</h2><span class="meta">read-only until you confirm</span></div>
    <div class="scope">
      ${[
        ['App debris', 'Caches, logs, window state, Xcode data, iOS backups', 'broom'],
        ['Trash', 'The main bin and every mounted volume', 'trash'],
        ['Big & old files', 'Large files nobody opened in months', 'folder'],
        ['Threat signals', 'Startup items, unsigned binaries, known adware', 'shield'],
        ['Browser traces', 'History, cookies, autofill', 'lock'],
        ['Chores', 'DNS, Spotlight, snapshots, RAM, Mail index', 'gauge'],
      ].map(([t, d, i]) => `<div class="scope-item">${icon(i)}<div><b>${t}</b><span>${d}</span></div></div>`).join('')}
    </div>
  </div>`;
}

/* ---------- debris ---------- */
const DEBRIS_TABS = [
  { id: 'caches', label: 'Caches', groups: ['user_cache', 'system_cache'] },
  { id: 'logs', label: 'Logs & state', groups: ['user_logs', 'system_logs', 'saved_state', 'xcode', 'ios_backup'] },
  { id: 'trash', label: 'Trash', groups: ['trash'] },
  { id: 'mail', label: 'Mail', groups: ['mail'] },
  { id: 'ai', label: 'AI tools', groups: ['ai_clutter'] },
  { id: 'dev', label: 'Project junk', groups: ['dev_node', 'dev_php', 'dev_go', 'dev_rust', 'dev_java', 'dev_py', 'dev_ruby', 'dev_pods', 'dev_elixir', 'dev_web', 'dev_pyc'] },
];

function debrisItems() {
  const tab = DEBRIS_TABS.find((t) => t.id === S.tab) || DEBRIS_TABS[0];
  if (tab.id === 'dev') return S.dev?.groups || [];
  return (S.junk?.groups || []).filter((g) => tab.groups.includes(g.id));
}

function urgency(days) {
  if (days == null) return '';
  if (days < 1) return 'touched today';
  if (days < 31) return `idle ${days} d`;
  if (days < 365) return `idle ${Math.round(days / 30)} mo`;
  return `idle ${(days / 365).toFixed(1)} y`;
}

function viewDebris() {
  const dev = S.tab === 'dev';
  const loaded = dev ? S.dev : S.junk;
  const busy = S.busy === (dev ? 'dev' : 'junk');
  const visible = debrisItems();
  const all = visible.flatMap((g) => g.items);
  const label = dev ? 'Project junk' : 'Junk';
  return head({
    eyebrow: 'Clean',
    title: label,
    sub: dev
      ? 'Dependency and build folders inside your own projects. Nothing here is source code — every item rebuilds with one command.'
      : 'Caches, logs and leftovers that apps rebuild or never read again.',
    actions: `<button class="btn" data-act="scan-debris" ${busy ? 'disabled' : ''}>${icon('refresh')} ${busy ? 'Working…' : loaded ? 'Rescan' : 'Scan'}</button>`,
  }) + `
  <div class="tabs" style="margin-bottom:14px">
    ${DEBRIS_TABS.map((t) => `<button class="tab ${S.tab === t.id ? 'active' : ''}" data-tab="${t.id}">${t.label}</button>`).join('')}
  </div>
  ${busy ? `<div class="card pad"><div class="row-title">${dev ? 'Looking through your projects…' : 'Reading caches and logs…'}</div><div class="progress-line"><i></i></div></div>` : ''}
  ${loaded ? `<div class="card"><div class="card-body">${groupRows(visible, dev)}</div></div>` : (!busy ? emptyState('No scan yet', dev ? 'Scan once to find dependency folders you no longer need.' : 'Scan once to see what can be cleared.') : '')}
  ${loaded && all.length ? selectionBar(all) : ''}`;
}

/* ---------- watch ---------- */
function viewWatch() {
  const m = S.malware;
  const p = S.privacy;
  return head({
    eyebrow: 'Clean',
    title: 'Security',
    sub: 'What starts itself on this Mac, and what your browsers still remember.',
    actions: `<button class="btn" data-act="scan-malware">${icon('refresh')} Check</button>`,
  }) + `
  <div class="grid two">
    <div class="card">
      <div class="card-head"><h2>Threat signals</h2><span class="meta">${m ? `${m.scanned} checked` : 'heuristics'}</span>
        <span class="tag ${m ? (m.findings.length ? 'bad' : 'ok') : ''}">${m ? (m.findings.length ? 'review' : 'clean') : 'not run'}</span></div>
      <div class="card-body">
        ${!m ? '<div class="row"><div class="row-main"><div class="row-title">Run a check</div><div class="row-sub">Startup items, daemons, downloads and unsigned binaries.</div></div></div>' :
          m.findings.length ? m.findings.map((f) => `<div class="group open"><div class="group-head">
            <span class="row-main"><span class="row-title">${esc(f.name)} <span class="tag ${f.severity === 'high' ? 'bad' : 'warn'}">${esc(f.severity)}</span></span>
            <span class="row-sub">${esc(f.kind)} · ${esc(f.detail)}</span></span>
            <button class="btn small" data-reveal="${esc(f.path)}">Show</button>
            <button class="btn danger small" data-act="malware-remove" data-path="${esc(f.path)}">Remove</button>
          </div></div>`).join('') : emptyState('Nothing suspicious', 'Startup items, downloads and unsigned executables came back clean.')}
      </div>
    </div>
    <div class="card">
      <div class="card-head"><h2>Browser traces</h2><span class="meta">${S.boot?.fullDiskAccess ? 'full disk access' : 'limited access'}</span></div>
      <div class="card-body">
        ${!p ? '<div class="row"><div class="row-main"><div class="row-title">Look for stored traces</div><div class="row-sub">History, cookies, autofill and saved logins.</div></div><button class="btn small" data-act="scan-privacy">Scan</button></div>' :
          p.browsers.map((b) => `<div class="group open">
            <div class="group-head"><span class="row-main"><span class="row-title">${esc(b.name)}</span>
              <span class="row-sub">${b.items.length} categories</span></span></div>
            <div class="items">${b.items.map((i) => `<div class="row">
              <span class="row-main"><span class="row-title">${esc(i.title)}</span>
              <span class="row-sub">${esc(i.detail || (i.available ? `${i.count} entries` : 'missing or locked'))}</span></span>
              <button class="btn small" data-clear="${esc(b.id)}" data-cat="${esc(i.category)}" ${i.removable ? '' : 'disabled'}>Clear</button>
            </div>`).join('')}</div>
          </div>`).join('')}
        ${S.boot && !S.boot.fullDiskAccess ? `<div class="row"><div class="row-main"><div class="row-sub">Safari needs Full Disk Access for history and cookies.</div></div>
          <button class="btn small" data-act="open-fda">Open</button></div>` : ''}
      </div>
    </div>
  </div>`;
}

/* ---------- pulse ---------- */
function viewPulse() {
  const st = S.stats;
  const p = S.perf;
  const cpu = st?.cpu || 0;
  const memPct = st ? pct(st.mem.used, st.mem.total) : 0;
  const diskPct = st ? pct(st.disk.total - st.disk.free, st.disk.total) : 0;
  return head({
    eyebrow: 'Tune',
    title: 'Speed',
    sub: 'Live load, then the upkeep jobs that quietly rot.',
    actions: `<button class="btn" data-act="scan-perf">${icon('refresh')} ${p ? 'Rescan' : 'Scan'}</button>`,
  }) + `
  <div class="grid three">
    <div class="card stat"><div class="label">${icon('cpu')} CPU</div><div class="value" id="perfCpu">${cpu}<small>%</small></div>
      <div class="meter" style="margin-top:12px"><div class="track"><i class="${cpu > 80 ? 'bad' : cpu > 45 ? 'warn' : 'ok'}" id="perfCpuBar" style="width:${cpu}%"></i></div></div></div>
    <div class="card stat"><div class="label">${icon('memory')} Memory</div><div class="value" id="perfMem">${st ? Math.round(st.mem.used / 1073741824 * 10) / 10 : '—'}<small> GB</small></div>
      <div class="meter" style="margin-top:12px"><div class="track"><i class="${memPct > 85 ? 'bad' : memPct > 65 ? 'warn' : 'ok'}" id="perfMemBar" style="width:${memPct}%"></i></div></div></div>
    <div class="card stat"><div class="label">${icon('disk')} Startup disk</div><div class="value" id="perfDisk">${st ? fmt(st.disk.free) : '—'}</div>
      <div class="meter" style="margin-top:12px"><div class="track"><i class="${diskPct > 90 ? 'bad' : diskPct > 75 ? 'warn' : 'ok'}" id="perfDiskBar" style="width:${diskPct}%"></i></div></div></div>
  </div>

  <div class="grid two" style="margin-top:14px;align-items:start">
    <div class="card">
      <div class="card-head"><h2>Upkeep</h2><span class="meta">${S.boot?.adminHelper ? 'runs without a password' : 'one password prompt, then silent'}</span></div>
      <div class="card-body">
        ${(p?.tasks || []).map((t) => `<div class="row">
          <div class="row-main"><div class="row-title">${esc(t.title)} ${t.admin ? '<span class="tag">admin</span>' : ''}</div><div class="row-sub">${esc(t.desc)}</div></div>
          <button class="btn small" data-task="${esc(t.id)}">Run</button>
        </div>`).join('') || '<div class="row"><div class="row-sub">Scan to load the task list.</div></div>'}
      </div>
    </div>
    <div class="card">
      <div class="card-head"><h2>Busiest processes</h2><span class="meta">live</span></div>
      <div class="card-body">
        <table class="table"><thead><tr><th>Process</th><th>CPU</th><th>Mem</th></tr></thead><tbody id="perfProcs">
        ${(st?.processes || []).map((x) => `<tr><td>${esc(x.name)}</td><td class="num">${x.cpu.toFixed(1)}%</td><td class="num">${x.mem.toFixed(1)}%</td></tr>`).join('') || '<tr><td colspan="3">Loading…</td></tr>'}
        </tbody></table>
      </div>
    </div>
  </div>

  <div class="grid two" style="margin-top:14px;align-items:start">
    <div class="card">
      <div class="card-head"><h2>Opens at login</h2><span class="meta">${p?.login?.length ?? 0}</span></div>
      <div class="card-body">
        ${(p?.login || []).map((i) => `<div class="row"><div class="row-main"><div class="row-title">${esc(i.name)}</div></div>
          <button class="btn danger small" data-act="login-remove" data-name="${esc(i.name)}">Remove</button></div>`).join('') || '<div class="row"><div class="row-sub">Nothing found, or System Events access was denied.</div></div>'}
      </div>
    </div>
    <div class="card">
      <div class="card-head"><h2>Runs in the background</h2><span class="meta">${p?.agents?.length ?? 0}</span></div>
      <div class="card-body" style="max-height:300px;overflow:auto">
        ${(p?.agents || []).slice(0, 40).map((a) => `<div class="row"><div class="row-main"><div class="row-title">${esc(a.name)}</div>
          <div class="row-sub">${esc(a.kind)} · ${esc(a.program || a.path)}</div></div>
          <button class="btn danger small" data-act="agent-remove" data-path="${esc(a.path)}">Disable</button></div>`).join('') || '<div class="row"><div class="row-sub">Scan to list launch agents.</div></div>'}
      </div>
    </div>
  </div>

  <div class="card" style="margin-top:14px">
    <div class="card-head"><h2>Local snapshots</h2><span class="meta">${p?.snapshots?.length ?? 0}</span></div>
    <div class="card-body">
      ${(p?.snapshots || []).map((s) => `<div class="row"><div class="row-main"><div class="row-title mono">${esc(s.name)}</div></div>
        <button class="btn danger small" data-act="snap-remove" data-name="${esc(s.name)}">Delete</button></div>`).join('') || '<div class="row"><div class="row-sub">No local snapshots.</div></div>'}
    </div>
  </div>`;
}

function paintPulse() {
  const st = S.stats;
  if (!st) return;
  const cpu = st.cpu || 0;
  const memPct = pct(st.mem.used, st.mem.total);
  const diskPct = pct(st.disk.total - st.disk.free, st.disk.total);
  const set = (id, html) => { const n = document.getElementById(id); if (n) n.innerHTML = html; };
  const bar = (id, v) => {
    const n = document.getElementById(id);
    if (!n) return;
    n.style.width = `${v}%`;
    n.className = v > 80 ? 'bad' : v > 45 ? 'warn' : 'ok';
  };
  set('perfCpu', `${cpu}<small>%</small>`);
  set('perfMem', `${Math.round(st.mem.used / 1073741824 * 10) / 10}<small> GB</small>`);
  set('perfDisk', fmt(st.disk.free));
  bar('perfCpuBar', cpu);
  bar('perfMemBar', memPct);
  bar('perfDiskBar', diskPct);
  const procs = document.getElementById('perfProcs');
  if (procs && st.processes) {
    procs.innerHTML = st.processes.map((x) => `<tr><td>${esc(x.name)}</td><td class="num">${x.cpu.toFixed(1)}%</td><td class="num">${x.mem.toFixed(1)}%</td></tr>`).join('') || '<tr><td colspan="3">No data</td></tr>';
  }
}

/* ---------- apps ---------- */
function appRows() {
  return S.appTab === 'apps' ? S.apps : S.packages.filter(p => p.key.kind === S.appTab);
}

function brewPanel(app) {
  const { key } = app;
  const pkg = S.brewPlan?.package || S.packages.find(p => p.key.token === key?.token && p.key.kind === key.kind && p.key.prefix === key.prefix);
  const files = S.brewPlan?.leftovers || [];
  return `<div class="card brew-panel">
    <div class="card-head"><h2>${esc(key?.token || app.name)}</h2><span class="meta">${esc(pkg?.version || app.version)}</span></div>
    <div class="card-body">
    ${key ? `<div class="row"><div class="row-main"><div class="row-title">Homebrew ${key.kind}</div>
      <div class="row-sub">${esc(key.prefix)}</div>${(pkg?.apps || []).map(path => `<div class="row-sub">${esc(shortPath(path))}</div>`).join('')}</div></div>` : ''}
    ${S.appError ? `<div class="row"><div class="row-main"><div class="row-title">Uninstall unavailable</div><div class="row-sub">${esc(S.appError)}</div></div></div>` :
      S.checkingBrew ? '<div class="row"><div class="row-sub">Checking Homebrew…</div></div><div class="progress-line"><i></i></div>' :
      !S.brewPlan ? '<div class="row"><div class="row-sub">Preview runs Homebrew to check what would be removed. Homebrew may download package metadata.</div></div>' :
      `<div class="row"><div class="row-main"><div class="row-title">${icon('check')} ${key.kind === 'formula' ? 'No installed dependents' : 'One package to remove'}</div>
        <div class="row-sub">${files.length ? 'Choose what to remove after uninstall. Folders can contain saved data.' : 'Tidy will keep your settings and data.'}</div></div></div>
      ${files.map(i => `<label class="row"><input class="brew-file" type="checkbox" value="${esc(i.path)}"><span class="row-main row-sub" title="${esc(i.path)}">${esc(shortPath(i.path, false))}</span><span class="row-size">${fmt(i.size)}</span></label>`).join('')}`}
    </div>
    <div class="brew-footer">${!S.brewPlan && !S.appError ? `<button class="btn" data-act="brew-preview" ${S.checkingBrew ? 'disabled' : ''}>Preview uninstall</button>` :
      `<button class="btn danger" data-act="brew-remove" ${!S.brewPlan || S.removing ? 'disabled' : ''}>${S.removing ? 'Uninstalling…' : 'Uninstall via Homebrew'}</button>`}</div>
  </div>`;
}

function viewApps() {
  if (!S.apps) {
    if (S.busy !== 'apps') loadApps();
    return head({ eyebrow: 'Files', title: 'Apps', sub: 'What is installed, how much room it takes, and what it leaves behind.' }) +
      '<div class="card pad"><div class="row-title">Reading application bundles…</div><div class="progress-line"><i></i></div></div>';
  }
  const apps = appRows();
  const tabs = { apps: 'Apps', cask: 'Casks', formula: 'Formulae' };
  return head({
    eyebrow: 'Files',
    title: 'Apps',
    sub: `${apps.length} installed. Choose ${S.appTab === 'apps' ? 'an app' : 'a package'} to see what it includes.`,
    actions: `<button class="btn" data-act="scan-apps">${icon('refresh')} Refresh</button>`,
  }) + `
  <div class="split" style="margin-bottom:14px">
    ${S.packages.length ? `<div class="tabs">${Object.entries(tabs).map(([id, name]) => `<button class="tab ${S.appTab === id ? 'active' : ''}" data-app-tab="${id}" aria-pressed="${S.appTab === id}">${name}</button>`).join('')}</div>` : ''}
    <label class="search-trigger" style="flex:1;max-width:320px">${icon('search')}
      <input id="appSearch" class="input" style="border:0;background:none;height:26px;padding:0" placeholder="Filter ${tabs[S.appTab].toLowerCase()}" value="${esc(S.appQuery)}">
    </label>
  </div>
  <div class="grid two" style="align-items:start">
    <div class="card"><div class="card-body" id="appList">
      ${apps.map((a, i) => `<button class="row ${S.appSel === a ? 'selected' : ''}" data-app="${i}" data-name="${esc([a.name, a.bundle_id, a.key?.token, ...(a.apps || [])].join(' ').toLowerCase())}">
        ${a.icon ? `<img width="30" height="30" alt="" src="data:image/png;base64,${a.icon}">` : icon(a.key ? 'layers' : 'apps')}
        <div class="row-main"><div class="row-title">${esc(a.name)} ${a.version ? `<span class="tag">${esc(a.version)}</span>` : ''}</div>
        <div class="row-sub">${a.key ? `Homebrew ${esc(a.key.kind)} · ${esc(a.path ? a.key.token : a.key.prefix)}` : `${esc(a.bundle_id || 'no bundle id')} · ${a.last_used ? esc(a.last_used.slice(0, 16)) : 'never opened'}`}</div></div>
        <span class="row-size">${fmt(a.size)}</span>
      </button>`).join('')}
      <div id="noApps" class="row-sub" hidden>No matching items.</div>
    </div></div>
    ${S.appSel?.key || S.appSel?.blocked ? brewPanel(S.appSel) : `
    <div class="card"><div class="card-head"><h2>${S.appSel ? esc(S.appSel.name) : 'Leftovers'}</h2>
      <span class="meta">${S.leftovers ? fmt(S.leftovers.reduce((x, i) => x + i.size, 0)) : ''}</span></div>
      <div class="card-body" style="max-height:520px;overflow:auto">
      ${!S.appSel ? '<div class="row"><div class="row-sub">Choose an item on the left.</div></div>' :
        !S.leftovers ? '<div class="row"><div class="row-sub">Collecting related files…</div></div>' :
        S.leftovers?.length ? S.leftovers.map((i) => `<div class="row">
          <div class="row-main"><div class="row-title">${esc(i.name)}</div><div class="row-sub">${esc(i.path)}</div></div>
          <span class="row-size">${fmt(i.size)}</span></div>`).join('') :
        '<div class="row"><div class="row-sub">Nothing left behind for this app.</div></div>'}
      </div>
      ${S.appSel && S.leftovers ? `<div style="padding:12px 16px;border-top:1px solid var(--line-soft);display:flex;gap:8px;justify-content:flex-end">
        <button class="btn danger" data-act="uninstall">Uninstall ${esc(S.appSel.name)}</button></div>` : ''}
    </div>`}
  </div>`;
}

function applyAppFilter() {
  const q = S.appQuery.trim().toLowerCase();
  $$('#appList .row').forEach((row) => {
    row.hidden = q !== '' && !row.dataset.name.includes(q);
  });
  $('#noApps').hidden = !!$('#appList .row:not([hidden])');
}

/* ---------- bulk ---------- */
const BULK_TABS = [
  { id: 'large', label: 'Big & old' },
  { id: 'dups', label: 'Duplicates' },
  { id: 'installers', label: 'Installers' },
  { id: 'downloads', label: 'Downloads' },
];

function bulkItems() {
  return (S[S.clutterTab]?.groups || []).flatMap((g) => (isDup(g) ? g.items.slice(1) : g.items));
}

function viewBulk() {
  const data = S[S.clutterTab];
  const all = bulkItems();
  return head({
    eyebrow: 'Files',
    title: 'Big Files',
    sub: 'Files that eat space without earning it. Duplicates keep one original, always.',
    actions: `<button class="btn" data-act="scan-clutter">${icon('refresh')} ${data ? 'Rescan' : 'Scan'}</button>`,
  }) + `
  <div class="tabs" style="margin-bottom:14px">
    ${BULK_TABS.map((t) => `<button class="tab ${S.clutterTab === t.id ? 'active' : ''}" data-clutter="${t.id}">${t.label}</button>`).join('')}
  </div>
  ${S.busy === 'clutter' ? `<div class="card pad"><div class="row-title">Scanning…</div>${S.progress ? `<div class="row-sub">${esc(S.progress.phase || '')} ${S.progress.total ? `${S.progress.done}/${S.progress.total}` : ''}</div>` : ''}<div class="progress-line"><i></i></div></div>` : ''}
  ${data ? `<div class="card"><div class="card-body">${groupRows(data.groups)}</div></div>` : (!S.busy ? emptyState('No scan yet', 'Pick a category and scan.') : '')}
  ${data && all.length ? selectionBar(all) : ''}`;
}

/* ---------- map ---------- */
function viewMap() {
  const tree = S.spaceTree;
  const path = S.spacePath || S.boot?.home || '/';
  const parent = path.split('/').slice(0, -1).join('/') || '/';
  return head({
    eyebrow: 'Files',
    title: 'Storage',
    sub: 'Where the space actually went. Click a block to step inside.',
    actions: path !== '/' ? `<button class="btn" data-drill="${esc(parent)}">Up</button>` : '',
  }) + `
  <div class="split" style="margin-bottom:14px">
    <input id="spacePath" class="input mono" style="max-width:520px" value="${esc(path)}" aria-label="Folder to map">
    <button class="btn primary" data-act="space-scan" ${S.busy === 'space' ? 'disabled' : ''}>${S.busy === 'space' ? 'Mapping…' : 'Map'}</button>
  </div>
  <div class="card" style="padding:16px">
    ${S.busy === 'space' ? '<div style="padding:20px"><div class="row-sub">Reading folders…</div><div class="progress-line"><i></i></div></div>' : tree ? `<div id="treemap" style="position:relative;height:380px;border-radius:12px;overflow:hidden"></div>
      <div class="rows" style="margin-top:12px">${(tree.children || []).slice(0, 12).map((c) => `<div class="row">
        <div class="row-main"><div class="row-title">${esc(c.name)}</div><div class="row-sub">${fmt(c.size)}</div></div>
        <span class="row-size">${pct(c.size, tree.size)}%</span>
        ${c.children?.length ? `<button class="btn small" data-drill="${esc(c.path)}">Open</button>` : `<button class="btn small" data-reveal="${esc(c.path)}">Show</button>`}
      </div>`).join('')}</div>` : '<div class="row-sub" style="padding:20px">Map a folder to draw it.</div>'}
  </div>`;
}

/* ---------- kit ---------- */
function viewKit() {
  return head({
    eyebrow: 'More',
    title: 'Tools',
    sub: 'Small jobs that do not need their own module.',
  }) + `
  <div class="grid two" style="align-items:start">
    <div class="card">
      <div class="card-head"><h2>Shredder</h2><span class="meta">overwrite, then delete</span></div>
      <div class="pad" style="display:grid;gap:12px">
        <div class="field"><label>Files</label>${shredList()}</div>
        <div class="split">
          <div class="field" style="flex:1"><label>Passes</label><select id="shredPasses" class="select"><option>1</option><option>3</option><option>7</option></select></div>
          <button class="btn" data-act="shred-pick" style="align-self:end">Choose files…</button>
          <button class="btn danger" data-act="shred" style="align-self:end">Shred</button>
        </div>
        <div class="row-sub">On SSDs overwriting is best effort; the file is removed either way.</div>
      </div>
    </div>
    <div class="card">
      <div class="card-head"><h2>Shortcuts</h2><span class="meta">${S.boot?.adminHelper ? 'no password needed' : 'one password prompt'}</span></div>
      <div class="card-body">
        ${[['dns', 'Flush DNS cache'], ['ram', 'Free up RAM'], ['snapshots', 'Thin local snapshots'], ['spotlight', 'Reindex Spotlight'], ['mail', 'Vacuum Mail index'], ['verify', 'Verify startup disk']]
          .map(([id, label]) => `<div class="row"><div class="row-main"><div class="row-title">${label}</div></div>
            <button class="btn small" data-task="${id}">Run</button></div>`).join('')}
      </div>
    </div>
  </div>
  <div class="card" style="margin-top:14px">
    <div class="card-head"><h2>Access</h2><span class="meta">${S.boot?.fullDiskAccess ? 'granted' : 'limited'}</span></div>
    <div class="card-body">
      <div class="row"><div class="row-main"><div class="row-title">Full Disk Access</div>
        <div class="row-sub">${S.boot?.fullDiskAccess ? 'Safari history, Mail data and some system caches can be read.' : 'Needed for Safari history, Mail attachments and some system caches.'}</div></div>
        ${S.boot?.fullDiskAccess ? '<span class="tag ok">active</span>' : '<button class="btn small" data-act="open-fda">Open settings</button>'}</div>
      <div class="row"><div class="row-main"><div class="row-title">Admin helper</div>
        <div class="row-sub">${S.boot?.adminHelper ? 'Installed. System cleanup and upkeep run without a password.' : 'Not installed. The first admin job asks for your password once.'}</div></div>
        ${S.boot?.adminHelper ? '<span class="tag ok">ready</span>' : '<button class="btn small" data-act="helper-setup">Set up</button>'}</div>
    </div>
  </div>`;
}

/* ---------- wiring ---------- */
function wire() {
  const v = $('#view');
  v.onclick = async (e) => {
    const t = e.target.closest('button, .row');
    if (!t) return;
    if (t.dataset.go) return go(t.dataset.go);
    if (t.dataset.tab) {
      S.tab = t.dataset.tab;
      S.sel.clear();
      render();
      if (S.tab === 'dev' && !S.dev) loadDev();
      return;
    }
    if (t.dataset.clutter) { S.clutterTab = t.dataset.clutter; S.sel.clear(); render(); loadBulk(); return; }
    if (t.dataset.expand) { t.closest('.group').classList.toggle('open'); return; }
    if (t.dataset.toggleGroup) return toggleGroup(t.dataset.toggleGroup);
    if (t.classList.contains('check') && t.closest('.group-head')) return;
    if (t.classList.contains('check')) {
      const row = t.closest('.row');
      if (!row || !row.dataset.path) return;
      S.sel.has(row.dataset.path) ? S.sel.delete(row.dataset.path) : S.sel.add(row.dataset.path);
      render();
      return;
    }
    if (t.dataset.path && t.classList.contains('row')) {
      const p = t.dataset.path;
      S.sel.has(p) ? S.sel.delete(p) : S.sel.add(p);
      render(); return;
    }
    if (t.dataset.appTab) {
      S.appTab = t.dataset.appTab; S.appSel = null; S.appQuery = ''; S.appRequest++;
      return render();
    }
    if (t.dataset.app) return selectApp(appRows()[Number(t.dataset.app)]);
    if (t.dataset.drill) return loadSpace(t.dataset.drill);
    if (t.dataset.reveal) return call('reveal', { path: t.dataset.reveal });
    if (t.dataset.clear) return clearPrivacy(t.dataset.clear, t.dataset.cat);
    if (t.dataset.task) return runTask(t.dataset.task);

    const act = t.dataset.act;
    if (!act) return;
    if (act === 'smart') return runSweep();
    if (act === 'scan-junk') return loadJunk();
    if (act === 'scan-debris') return S.tab === 'dev' ? loadDev(true) : loadJunk();
    if (act === 'scan-malware') return loadMalware();
    if (act === 'scan-privacy') return loadPrivacy();
    if (act === 'scan-perf') return loadPerf();
    if (act === 'scan-apps') { S.appRequest++; S.apps = null; S.appSel = null; S.leftovers = null; render(); return; }
    if (act === 'scan-clutter') return loadBulk(true);
    if (act === 'space-scan') return loadSpace($('#spacePath').value.trim());
    if (act === 'select-all') return selectAll();
    if (act === 'clean') return cleanSelected();
    if (act === 'malware-remove') return cleanPaths([t.dataset.path], 'Remove');
    if (act === 'login-remove') return removeLogin(t.dataset.name);
    if (act === 'agent-remove') return removeAgent(t.dataset.path);
    if (act === 'snap-remove') return removeSnapshot(t.dataset.name);
    if (act === 'uninstall') return uninstall();
    if (act === 'brew-remove') return uninstallBrew();
    if (act === 'brew-preview') return selectApp(S.appSel, true);
    if (act === 'shred') return shred();
    if (act === 'shred-pick') return pickShredFiles();
    if (act === 'shred-drop') {
      S.shredFiles = (S.shredFiles || []).filter((_, i) => i !== Number(t.dataset.index));
      return render();
    }
    if (act === 'helper-setup') {
      const r = await call('helper', { action: 'setup' });
      if (!r.ok) return toast(r.error, true);
      S.boot.adminHelper = r.data.installed;
      toast('Admin access ready');
      return render();
    }
    if (act === 'open-fda') { call('open-url', { url: 'x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles' }); return; }
  };

  const search = $('#appSearch');
  if (search) {
    applyAppFilter();
    search.oninput = () => { S.appQuery = search.value; applyAppFilter(); };
  }
  if (S.view === 'spacelens' && S.spaceTree) requestAnimationFrame(drawTreemap);
}

/* ---------- selection ---------- */
function currentGroups() {
  if (S.view === 'cleanup') return debrisItems();
  if (S.view === 'clutter') return S[S.clutterTab]?.groups || [];
  return [];
}

function currentItems() {
  if (S.view === 'cleanup') return debrisItems().flatMap((g) => g.items);
  if (S.view === 'clutter') return bulkItems();
  return [];
}

function selectableItems() {
  return currentGroups().flatMap((g) => (isDup(g) ? g.items.slice(1) : g.items));
}

function toggleGroup(id) {
  const g = currentGroups().find((x) => x.id === id);
  if (!g) return;
  const items = isDup(g) ? g.items.slice(1) : g.items;
  const allOn = items.length > 0 && items.every((i) => S.sel.has(i.path));
  items.forEach((i) => (allOn ? S.sel.delete(i.path) : S.sel.add(i.path)));
  render();
}

function selectAll() {
  const items = selectableItems();
  const allOn = items.length > 0 && items.every((i) => S.sel.has(i.path));
  S.sel.clear();
  if (!allOn) items.forEach((i) => S.sel.add(i.path));
  render();
}

/* ---------- loaders ---------- */
async function loadJunk() {
  S.busy = 'junk'; render();
  const r = await call('scan', { kind: 'junk' });
  S.busy = null;
  if (r.ok) S.junk = r.data;
  else toast(r.error, true);
  renderNav(); render();
}

async function loadDev(force) {
  if (S.dev && !force) { render(); return; }
  S.busy = 'dev';
  S.sel.clear();
  render();
  const r = await call('scan', { kind: 'dev' });
  S.busy = null;
  if (r.ok) S.dev = r.data;
  else toast(r.error, true);
  renderNav(); render();
  if (r.ok) {
    const total = r.data.groups.reduce((a, g) => a + g.size, 0);
    toast(total ? `${fmt(total)} in project folders` : 'No dependency folders found');
  }
}

async function runSweep() {
  S.busy = 'smart'; render();
  const [junk, malware, perf] = await Promise.all([
    call('scan', { kind: 'junk' }),
    call('scan', { kind: 'malware' }),
    call('scan', { kind: 'perf' }),
  ]);
  if (junk.ok) S.junk = junk.data;
  if (malware.ok) S.malware = malware.data;
  if (perf.ok) S.perf = perf.data;
  S.busy = null;
  const total = S.junk?.groups.reduce((a, g) => a + g.size, 0) || 0;
  const signals = S.malware?.findings.length || 0;
  toast(`Sweep done · ${fmt(total)} reclaimable${signals ? ` · ${signals} signals` : ''}`);
  renderNav(); render();
}

async function loadMalware() {
  S.busy = 'malware'; render();
  const r = await call('scan', { kind: 'malware' });
  S.busy = null;
  if (r.ok) S.malware = r.data;
  else toast(r.error, true);
  renderNav(); render();
  if (r.ok) toast(r.data.findings.length ? `${r.data.findings.length} signals to review` : 'Nothing suspicious');
}

async function loadPrivacy() {
  const r = await call('scan', { kind: 'privacy' });
  if (r.ok) { S.privacy = r.data; render(); } else toast(r.error, true);
}

async function loadPerf() {
  const r = await call('scan', { kind: 'perf' });
  if (r.ok) { S.perf = r.data; render(); } else toast(r.error, true);
}

async function loadApps() {
  S.busy = 'apps';
  const r = await call('scan', { kind: 'apps', icons: true });
  S.busy = null;
  S.apps = r.ok ? r.data.apps : [];
  if (!r.ok) toast(r.error, true);
  S.packages = (r.data?.packages || []).map(p => ({ ...p, name: p.key.token, icon: S.apps.find(a => p.apps.includes(a.path))?.icon }))
    .sort((a, b) => a.name.localeCompare(b.name));
  if (!S.packages.length) S.appTab = 'apps';
  render();
}

async function selectApp(app, preview = false) {
  if (!app || S.removing) return;
  const request = ++S.appRequest;
  const scroll = $('#appList').scrollTop;
  S.appSel = app; S.leftovers = null; S.brewPlan = null; S.appError = app.blocked;
  S.checkingBrew = preview;
  render();
  $('#appList').scrollTop = scroll;
  if (app.blocked || (app.key && !preview)) return;
  const r = app.key ? await call('brew_preview', { key: app.key }) :
    await call('leftovers', { bundle_id: app.bundle_id, app_name: app.name });
  if (request !== S.appRequest || S.appSel !== app) return;
  if (app.key) {
    S.checkingBrew = false;
    if (r.ok) S.brewPlan = r.data; else S.appError = r.error;
  } else if (r.ok) S.leftovers = r.data.items;
  else { S.appSel = null; toast(r.error, true); }
  if (S.view === 'applications') {
    const top = $('#appList').scrollTop;
    render(); $('#appList').scrollTop = top;
  }
}

async function uninstallBrew() {
  const plan = S.brewPlan;
  if (!plan || S.removing || !S.appSel?.key) return;
  const { key, version, apps } = plan.package;
  const selected = $$('.brew-file:checked').map(el => el.value);
  const permanent = !!S.settings.permanent_delete;
  const body = [
    `${key.prefix} · ${key.kind} · ${version}`,
    apps.length ? `Tidy will ask these apps to quit: ${apps.map(p => p.split('/').pop()).join(', ')}.` : '',
    'Homebrew checked that only this package will be removed. Its uninstall steps may permanently delete files.',
    selected.length ? `Tidy will then ${permanent ? 'permanently delete' : 'move'} ${selected.length} selected item${selected.length === 1 ? '' : 's'}${permanent ? '' : ' to the Trash'}.` : 'Tidy will keep related files.',
  ].filter(Boolean).join('\n\n');
  if (!await confirmDialog({ title: `Uninstall ${key.token} via Homebrew?`, body, confirm: 'Uninstall' })) return;
  if (S.removing || S.brewPlan !== plan) return;
  S.removing = true; render();
  const r = await call('brew_uninstall', { plan, selected, permanent });
  S.removing = false; S.appSel = null; S.brewPlan = null; S.apps = null;
  render();
  const history = await call('history');
  if (history.ok) S.boot.history = history.data;
  if (!r.ok) return toast(r.error, true);
  const status = r.data.removed ? `Removed ${key.token}` : `Could not verify removal of ${key.token}`;
  toast([status, ...r.data.errors].join(' · '), !!r.data.errors.length);
}

const BULK_KIND = { large: 'large', dups: 'dups', installers: 'installers', downloads: 'downloads' };

async function loadBulk(force) {
  if (S[S.clutterTab] && !force) { render(); return; }
  S.busy = 'clutter'; S.progress = null; render();
  const r = await call('scan', { kind: BULK_KIND[S.clutterTab] }, (p) => { S.progress = p; render(); });
  S.busy = null; S.progress = null;
  if (r.ok) S[S.clutterTab] = r.data; else toast(r.error, true);
  render();
}

async function loadSpace(path) {
  if (!path) return;
  S.spacePath = path;
  S.busy = 'space';
  render();
  const r = await call('space', { path });
  S.busy = null;
  if (r.ok) S.spaceTree = r.data.tree; else toast(r.error, true);
  render();
}

/* ---------- actions ---------- */
async function cleanSelected() {
  const paths = [...S.sel];
  if (!paths.length) return;
  const items = currentItems().filter((i) => S.sel.has(i.path));
  const size = items.reduce((a, i) => a + i.size, 0);
  const ok = await confirmDialog({
    title: `Remove ${paths.length} item${paths.length > 1 ? 's' : ''}?`,
    body: `About ${fmt(size)} will be ${S.settings.permanent_delete ? 'deleted permanently' : 'moved to the Trash'}.${
      paths.some((p) => !p.startsWith('/Users/')) ? ' System items ask macOS for admin access once.' : ''
    }`,
    confirm: 'Remove',
    danger: true,
  });
  if (!ok) return;
  await cleanPaths(paths, 'Removed');
}

async function cleanPaths(paths, label) {
  const r = await call('delete', { paths, permanent: !!S.settings.permanent_delete, allow_admin: !!S.settings.system_cleanup });
  if (!r.ok) return toast(r.error, true);
  if (r.data.errors.length) toast(`${r.data.errors.length} item(s) failed`, true);
  else toast(`${label} · ${fmt(r.data.freed)} freed${r.data.admin ? ' · system items cleared' : ''}`);
  S.sel.clear();
  refreshCurrent();
}

function refreshCurrent() {
  if (S.view === 'smart') loadJunk();
  else if (S.view === 'cleanup') S.tab === 'dev' ? loadDev(true) : loadJunk();
  else if (S.view === 'clutter') loadBulk(true);
  else render();
}

async function clearPrivacy(browser, category) {
  const r = await call('privacy_clear', { browser, category });
  if (!r.ok) return toast(r.error, true);
  if (r.data.errors.length) toast(r.data.errors[0], true);
  else toast('Cleared');
  loadPrivacy();
}

async function runTask(id) {
  toast('Running…');
  const r = await call('maint', { task: id });
  if (!r.ok) return toast(r.error, true);
  toast(`${r.data.ok ? 'Done' : 'Failed'}${r.data.message ? ` · ${r.data.message.split('\n')[0].slice(0, 80)}` : ''}`, !r.data.ok);
  loadPerf();
}

async function removeLogin(name) {
  const ok = await confirmDialog({ title: 'Remove login item?', body: `${name} will stop opening at login.`, confirm: 'Remove', danger: true });
  if (!ok) return;
  const r = await call('login_remove', { name });
  if (!r.ok) return toast(r.error, true);
  toast(r.data.ok ? 'Removed' : r.data.message, !r.data.ok);
  loadPerf();
}

async function removeAgent(path) {
  const ok = await confirmDialog({ title: 'Disable background item?', body: 'The launch agent file moves to the Trash and stops loading at the next login.', confirm: 'Disable', danger: true });
  if (!ok) return;
  const r = await call('background_remove', { path });
  if (!r.ok) return toast(r.error, true);
  toast(r.data.ok ? 'Disabled' : r.data.message, !r.data.ok);
  loadPerf();
}

async function removeSnapshot(name) {
  const ok = await confirmDialog({ title: 'Delete local snapshot?', body: 'Time Machine backups stay untouched. Only the local copy goes.', confirm: 'Delete', danger: true });
  if (!ok) return;
  const r = await call('snapshot_remove', { name });
  if (!r.ok) return toast(r.error, true);
  toast(r.data.ok ? 'Snapshot deleted' : r.data.message, !r.data.ok);
  loadPerf();
}

async function uninstall() {
  const app = S.appSel;
  if (!app || app.key || app.blocked || !S.leftovers) return;
  const permanent = !!S.settings.permanent_delete;
  const leftovers = (S.leftovers || []).map((i) => i.path);
  const system = leftovers.filter((p) => p.startsWith('/Library/')).length;
  const body = [
    'The app is closed first, and nothing is removed if it stays open.',
    S.settings.permanent_delete
      ? `Then it and ${leftovers.length} related item(s) are deleted permanently.`
      : `Then it and ${leftovers.length} related item(s) move to the Trash.`,
    system
      ? `${system} of those items live in /Library, where the Trash cannot hold them, so they are deleted outright.`
      : '',
  ].filter(Boolean).join(' ');
  const ok = await confirmDialog({
    title: `Uninstall ${app.name}?`,
    body,
    confirm: 'Uninstall',
    danger: true,
  });
  if (!ok || S.appSel !== app || permanent !== !!S.settings.permanent_delete) return;
  const r = await call('uninstall', { app_path: app.path, leftovers, permanent });
  if (!r.ok) return toast(r.error, true);
  toast(r.data.errors.length ? `${r.data.errors.length} item(s) could not be moved` : `Uninstalled · ${fmt(r.data.freed)} freed`, r.data.errors.length > 0);
  S.appSel = null; S.leftovers = null; S.apps = null; render();
}

/** The files queued for the shredder, as a list the user can clear. */
function shredList() {
  const files = S.shredFiles || [];
  if (!files.length) {
    return '<div class="row-sub" style="padding:10px 0">No files chosen. The picker opens wherever you left it last.</div>';
  }
  return `<div style="display:grid;gap:6px">
    ${files.map((p, i) => `<div class="row" style="padding:6px 0">
      <div class="row-main"><div class="row-sub mono" style="word-break:break-all">${esc(p)}</div></div>
      <button class="btn small" data-act="shred-drop" data-index="${i}" aria-label="Remove ${esc(p)}">Remove</button>
    </div>`).join('')}
    <div class="row-sub">${files.length} file${files.length === 1 ? '' : 's'} queued.</div>
  </div>`;
}

async function pickShredFiles() {
  const r = await call('pick', { kind: 'file' });
  if (!r.ok) return toast(r.error, true);
  if (r.data.cancelled) return;
  const picked = r.data.paths || [];
  if (!picked.length) return;
  const seen = new Set(S.shredFiles || []);
  S.shredFiles = [...(S.shredFiles || []), ...picked.filter((p) => !seen.has(p))];
  render();
}

async function shred() {
  const files = S.shredFiles || [];
  if (!files.length) return toast('Choose at least one file', true);
  const body = files.length === 1
    ? `${files[0]}\nThis cannot be undone.`
    : `${files.length} files, including ${files[0]}\nThis cannot be undone.`;
  const ok = await confirmDialog({ title: files.length === 1 ? 'Shred this file?' : `Shred ${files.length} files?`, body, confirm: 'Shred', danger: true });
  if (!ok) return;
  const passes = Number($('#shredPasses').value || 1);
  const r = await call('shred', { paths: files, passes });
  if (!r.ok) return toast(r.error, true);
  S.shredFiles = [];
  r.data.errors.length ? toast(r.data.errors[0], true) : toast(`Shredded · ${fmt(r.data.freed)}`);
  render();
}

window.addEventListener('resize', () => { if (S.spaceTree) drawTreemap(); });

function openSettings() {
  const s = S.settings;
  const wrap = $('#modal');
  wrap.hidden = false;
  wrap.innerHTML = `<div class="modal" style="width:520px">
    <h3>Settings</h3>
    <div style="display:grid;grid-template-columns:minmax(0,1fr);gap:16px;margin-top:18px">
      <div class="row" style="padding:10px 0"><div class="row-main"><div class="row-title">Delete permanently</div>
        <div class="row-sub">Skips the Trash. Off by default because it cannot be undone.</div></div>
        <button class="switch ${s.permanent_delete ? 'on' : ''}" id="setPerm" aria-label="Toggle permanent delete"></button></div>
      <div class="row" style="padding:10px 0"><div class="row-main"><div class="row-title">Clean system files too</div>
        <div class="row-sub">Shared caches and logs in /Library. ${S.boot?.adminHelper ? 'Cleaned without a password.' : 'Needs admin access once.'}</div></div>
        <button class="switch ${s.system_cleanup ? 'on' : ''}" id="setSys" aria-label="Toggle system cleanup"></button></div>
      <div class="row" style="padding:10px 0"><div class="row-main"><div class="row-title">Menu bar monitor</div>
        <div class="row-sub">CPU, memory, disk and network in the menu bar, and it keeps sampling after you close the window.</div></div>
        <button class="switch ${s.menu_bar ? 'on' : ''}" id="setTray" aria-label="Toggle the menu bar monitor"></button></div>
      <div class="row" style="padding:10px 0"><div class="row-main"><div class="row-title">Check for updates when Tidy opens</div>
        <div class="row-sub">One request to GitHub, and only if you turn this on.</div></div>
        <button class="switch ${s.check_updates ? 'on' : ''}" id="setUpdates" aria-label="Toggle update checks"></button></div>
      <div class="row" style="padding:10px 0"><div class="row-main"><div class="row-title">Version ${esc(S.boot.version)}</div>
        <div class="row-sub">${S.updates && S.updates.updates.length ? `${S.updates.updates.length} newer release${S.updates.updates.length === 1 ? '' : 's'} found.` : 'Check what has changed since this build.'}</div></div>
        <button class="btn small" id="updateNow">Check now</button></div>
      <div class="row" style="padding:10px 0"><div class="row-main"><div class="row-title">Admin access</div>
        <div class="row-sub">${S.boot.adminHelper ? 'Installed. Nothing will ask for a password again.' : 'Ask macOS once, then this stops prompting.'}</div></div>
        ${S.boot.adminHelper ? '<button class="btn small" id="helperOff">Remove</button>' : '<button class="btn small" id="helperOn">Set up</button>'}</div>
      <div>
        <div class="row-title" style="margin-bottom:8px">Recent removals</div>
        ${(S.boot.history || []).slice(0, 6).map((h) => `<div class="row" style="padding:6px 0"><div class="row-sub">${rel(h.at)} · ${h.brew ? `Homebrew ${esc(h.brew.token)} · ${!h.removed ? 'Not verified' : h.partial ? 'Removed with errors' : 'Removed'}` : `${h.items} item${h.items === 1 ? '' : 's'} · ${fmt(h.freed)}`}</div></div>`).join('') || '<div class="row-sub">None yet.</div>'}
      </div>
    </div>
    <div class="actions"><button class="btn" id="setClose">Close</button><button class="btn primary" id="setSave">Save</button></div>
  </div>`;
  const close = () => { wrap.hidden = true; wrap.innerHTML = ''; };
  $('#setPerm').onclick = (e) => e.currentTarget.classList.toggle('on');
  $('#setSys').onclick = (e) => e.currentTarget.classList.toggle('on');
  $('#setUpdates').onclick = (e) => e.currentTarget.classList.toggle('on');
  $('#setTray').onclick = (e) => e.currentTarget.classList.toggle('on');
  $('#updateNow').onclick = () => { close(); checkUpdates(true); };
  const helperBtn = $('#helperOn') || $('#helperOff');
  if (helperBtn) helperBtn.onclick = async () => {
    const action = $('#helperOn') ? 'setup' : 'remove';
    helperBtn.disabled = true;
    const r = await call('helper', { action });
    if (!r.ok) { helperBtn.disabled = false; return toast(r.error, true); }
    S.boot.adminHelper = r.data.installed;
    close();
    openSettings();
    toast(r.data.installed ? 'Admin access ready' : 'Admin access removed');
  };
  $('#setClose').onclick = close;
  wrap.onclick = (e) => { if (e.target === wrap) close(); };
  $('#setSave').onclick = async () => {
    const trayBefore = !!S.settings.menu_bar;
    const value = {
      permanent_delete: $('#setPerm').classList.contains('on'),
      system_cleanup: $('#setSys').classList.contains('on'),
      check_updates: $('#setUpdates').classList.contains('on'),
      menu_bar: $('#setTray').classList.contains('on'),
    };
    if (value.menu_bar !== trayBefore) {
      const applied = await call('tray', { on: value.menu_bar });
      if (!applied.ok) return toast(applied.error, true);
    }
    const r = await call('settings', { action: 'set', value });
    if (!r.ok) {
      if (value.menu_bar !== trayBefore) await call('tray', { on: trayBefore });
      return toast(r.error, true);
    }
    S.settings = r.data;
    close();
    toast('Settings saved');
  };
}

/* ---------- updates ---------- */
async function checkUpdates(interactive) {
  if (S.updateBusy) return;
  S.updateBusy = true;
  if (interactive) toast('Checking GitHub…');
  const r = await call('update', {});
  S.updateBusy = false;
  if (!r.ok) return toast(r.error, true);
  if (!r.data.ok) return interactive ? toast(r.data.error, true) : undefined;
  S.updates = r.data;
  const count = r.data.updates.length;
  if (!count) return interactive ? toast(`Tidy ${r.data.current} is up to date`) : undefined;
  $('#version').classList.add('has-update');
  if (interactive) return openUpdates(r.data);
  toast(`Tidy ${r.data.updates[0].version} is available`);
}

/** Release notes arrive as Markdown. This renders the parts GitHub actually uses. */
function renderNotes(markdown) {
  const inline = (text) => text
    .replace(/`([^`]+)`/g, '<code>$1</code>')
    .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
  const lines = esc(markdown || '').split('\n');
  let out = '';
  let listing = false;
  for (const raw of lines) {
    const line = raw.trim();
    if (/^[-*] /.test(line)) {
      if (!listing) { out += '<ul style="margin:4px 0 4px 18px">'; listing = true; }
      out += `<li>${inline(line.slice(2))}</li>`;
      continue;
    }
    if (listing) { out += '</ul>'; listing = false; }
    if (!line) { out += '<div style="height:6px"></div>'; continue; }
    if (line.startsWith('#')) {
      out += `<div class="row-title" style="margin:10px 0 2px">${inline(line.replace(/^#+\s*/, ''))}</div>`;
      continue;
    }
    out += `<div class="row-sub" style="margin:2px 0">${inline(line)}</div>`;
  }
  if (listing) out += '</ul>';
  return out;
}

function openUpdates(data) {
  const updates = data.updates || [];
  const wrap = $('#modal');
  wrap.hidden = false;
  wrap.innerHTML = `<div class="modal" style="width:600px;max-height:82vh;display:flex;flex-direction:column">
    <h3>${updates.length ? 'Update available' : 'Tidy is up to date'}</h3>
    <div class="row-sub" style="margin-top:6px">You have ${esc(data.current)}.${updates.length ? ` The newest is ${esc(updates[0].version)}.` : ''}</div>
    <div style="overflow:auto;margin-top:14px;padding-right:4px">
      ${updates.map((u) => `<div style="margin-bottom:20px">
        <div class="row-title">${esc(u.version)}</div>
        <div class="row-sub" style="margin-bottom:6px">${esc((u.published || '').split('T')[0])}</div>
        ${renderNotes(u.notes)}
      </div>`).join('')}
      ${updates.length ? '' : '<div class="row-sub">Nothing newer has been released.</div>'}
    </div>
    <div class="actions">
      <button class="btn" id="upClose">Close</button>
      ${updates.length ? '<button class="btn primary" id="upGet">Open download page</button>' : ''}
    </div>
  </div>`;
  const close = () => { wrap.hidden = true; wrap.innerHTML = ''; };
  $('#upClose').onclick = close;
  wrap.onclick = (e) => { if (e.target === wrap) close(); };
  if (updates.length) {
    $('#upGet').onclick = () => call('open-url', { url: 'https://github.com/Juupeee/tidy/releases/latest' });
  }
}

/* ---------- overlays ---------- */
function toast(text, bad = false) {
  const host = $('#toasts');
  if (!host) return;
  const el = document.createElement('div');
  el.className = `toast${bad ? ' bad' : ''}`;
  el.innerHTML = `${icon(bad ? 'alert' : 'check')}<span>${esc(text)}</span>`;
  host.appendChild(el);
  setTimeout(() => { el.style.opacity = '0'; el.style.transform = 'translateY(6px)'; }, 2200);
  setTimeout(() => el.remove(), 2700);
}

function confirmDialog({ title, body, confirm = 'Remove', danger = true }) {
  return new Promise((resolve) => {
    const wrap = $('#modal');
    $('.app').inert = true;
    wrap.hidden = false;
    wrap.innerHTML = `<div class="modal">
      <h3>${esc(title)}</h3>
      <p style="white-space:pre-wrap">${esc(body)}</p>
      <div class="actions">
        <button class="btn" data-no>Cancel</button>
        <button class="btn ${danger ? 'danger' : 'primary'}" data-yes>${esc(confirm)}</button>
      </div></div>`;
    const done = (value) => {
      $('.app').inert = false;
      wrap.hidden = true;
      wrap.innerHTML = '';
      document.removeEventListener('keydown', onKey);
      resolve(value);
    };
    const onKey = (e) => { if (e.key === 'Escape') done(false); };
    document.addEventListener('keydown', onKey);
    wrap.querySelector('[data-no]').onclick = () => done(false);
    wrap.querySelector('[data-yes]').onclick = () => done(true);
    wrap.onclick = (e) => { if (e.target === wrap) done(false); };
    wrap.querySelector(danger ? '[data-no]' : '[data-yes]').focus();
  });
}

/* ---------- treemap ---------- */
function partition(list, x, y, w, h, out) {
  if (!list.length) return;
  if (list.length === 1) { out.push({ ...list[0], x, y, w, h }); return; }
  const total = list.reduce((a, c) => a + c.size, 0) || 1;
  let acc = 0;
  let cut = 1;
  for (let i = 0; i < list.length - 1; i++) {
    acc += list[i].size;
    cut = i + 1;
    if (acc >= total / 2) break;
  }
  const a = list.slice(0, cut);
  const b = list.slice(cut);
  const share = a.reduce((s, c) => s + c.size, 0) / total;
  if (w >= h) {
    partition(a, x, y, w * share, h, out);
    partition(b, x + w * share, y, w * (1 - share), h, out);
  } else {
    partition(a, x, y, w, h * share, out);
    partition(b, x, y + h * share, w, h * (1 - share), out);
  }
}

function drawTreemap() {
  const host = $('#treemap');
  const tree = S.spaceTree;
  if (!host || !tree) return;
  const w = host.clientWidth;
  const h = host.clientHeight;
  const kids = (tree.children || []).filter((c) => c.size > 0).slice(0, 12);
  if (!kids.length) { host.innerHTML = '<div class="row-sub" style="padding:20px">Nothing big enough to map here.</div>'; return; }
  const rects = [];
  partition(kids, 0, 0, w, h, rects);
  host.innerHTML = rects.map((r, i) => {
    const tone = Math.max(0.1, 0.62 - i * 0.07);
    const label = r.w > 96 && r.h > 46;
    const action = r.children?.length ? `data-drill="${esc(r.path)}"` : `data-reveal="${esc(r.path)}"`;
    return `<button class="tm" ${action} title="${esc(r.path)}"
      style="left:${r.x}px;top:${r.y}px;width:${Math.max(0, r.w - 2)}px;height:${Math.max(0, r.h - 2)}px;background:rgba(255,107,58,${tone})">
      ${label ? `<span class="tm-name">${esc(r.name)}</span><span class="tm-size">${fmt(r.size)}</span>` : ''}
    </button>`;
  }).join('');
}

/* ---------- palette ---------- */
function paletteItems() {
  return [
    ...MODULES.map((m) => ({ label: m.label, hint: m.group, icon: m.icon, run: () => go(m.id) })),
    { label: 'Scan for junk', hint: 'Action', icon: 'broom', run: () => { go('cleanup'); loadJunk(); } },
    { label: 'Check for threats', hint: 'Action', icon: 'shield', run: () => { go('protection'); loadMalware(); } },
    { label: 'Find duplicates', hint: 'Action', icon: 'layers', run: () => { go('clutter'); S.clutterTab = 'dups'; loadBulk(true); } },
    { label: 'Find big files', hint: 'Action', icon: 'folder', run: () => { go('clutter'); S.clutterTab = 'large'; loadBulk(true); } },
    { label: 'Map my storage', hint: 'Action', icon: 'map', run: () => { go('spacelens'); loadSpace(S.boot.home); } },
    { label: 'Settings', hint: 'Action', icon: 'gear', run: openSettings },
  ];
}

function openPalette() {
  const wrap = $('#palette');
  if (!wrap || !wrap.hidden) return;
  wrap.hidden = false;
  wrap.innerHTML = `<div class="palette">
    <div class="pal-row"><span class="ico">${icon('search')}</span>
      <input id="palInput" placeholder="Jump to a page or run a scan" autocomplete="off" spellcheck="false"></div>
    <div class="results" id="palResults"></div>
  </div>`;
  const input = $('#palInput');
  const results = $('#palResults');
  let active = 0;
  let shown = [];

  const paint = () => {
    const q = input.value.trim().toLowerCase();
    shown = paletteItems().filter((i) => !q || i.label.toLowerCase().includes(q));
    active = Math.min(active, Math.max(0, shown.length - 1));
    results.innerHTML = shown.map((i, n) => `<button class="palette-item ${n === active ? 'active' : ''}" data-n="${n}">
      ${icon(i.icon)}<span>${esc(i.label)}</span><span class="hint">${esc(i.hint)}</span></button>`).join('')
      || '<div class="row-sub" style="padding:12px">Nothing matches.</div>';
    results.querySelectorAll('[data-n]').forEach((b) => {
      b.onclick = () => runItem(Number(b.dataset.n));
    });
  };
  const close = () => { wrap.hidden = true; wrap.innerHTML = ''; };
  const runItem = (n) => { const item = shown[n]; if (!item) return; close(); item.run(); };
  window.__paletteKeys = (e) => {
    if (e.key === 'Escape') { close(); return true; }
    if (e.key === 'ArrowDown') { active = Math.min(active + 1, shown.length - 1); paint(); return true; }
    if (e.key === 'ArrowUp') { active = Math.max(active - 1, 0); paint(); return true; }
    if (e.key === 'Enter') { runItem(active); return true; }
    return false;
  };
  input.oninput = () => { active = 0; paint(); };
  wrap.onclick = (e) => { if (e.target === wrap) close(); };
  paint();
  input.focus();
}


/* ---------- boot ---------- */
function paintVitals() {
  const st = S.stats;
  if (!st) return;
  $('#vCpu').textContent = `${Math.round(st.cpu)}%`;
  $('#vRam').textContent = `${Math.round(st.mem.used / 1073741824 * 10) / 10}G`;
  $('#diskFree').textContent = `${fmt(st.disk.free)} free`;
  const used = st.disk.total ? ((st.disk.total - st.disk.free) / st.disk.total) * 100 : 0;
  $('#diskBar').style.width = `${Math.min(used, 100)}%`;
}

async function tick() {
  if (document.hidden) return;
  const r = await call('stats');
  if (!r.ok) return;
  S.stats = r.data;
  paintVitals();
  if (S.view === 'performance') paintPulse();
}

function chrome() {
  $$('[data-drag]').forEach((el) => el.addEventListener('mousedown', () => drag()));
  const settings = $('#settingsBtn');
  if (settings) settings.onclick = openSettings;
  const search = $('#searchBtn');
  if (search) search.onclick = openPalette;
  const version = $('#version');
  if (version) {
    version.style.cursor = 'pointer';
    version.title = 'Check for updates';
    version.onclick = () => checkUpdates(true);
  }
  document.addEventListener('keydown', (e) => {
    if ($('.app').inert) return;
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      openPalette();
      return;
    }
    if ((e.metaKey || e.ctrlKey) && e.key === ',') {
      e.preventDefault();
      openSettings();
      return;
    }
    if (window.__paletteKeys && $('#palette') && !$('#palette').hidden) {
      if (window.__paletteKeys(e)) e.preventDefault();
    }
  });
}

async function boot() {
  const r = await call('boot', {});
  if (!r.ok) {
    $('#view').innerHTML = `<div class="view-inner"><div class="card pad"><div class="row-title">Could not reach the backend</div><div class="row-sub">${esc(r.error || '')}</div></div></div>`;
    return;
  }
  S.boot = r.data;
  S.stats = r.data.stats;
  S.settings = r.data.settings || {};
  $('#version').textContent = `v${r.data.version}`;
  const q = new URLSearchParams(location.search);
  const wanted = q.get('view');
  if (wanted && MODULES.some((m) => m.id === wanted)) S.view = wanted;
  renderNav();
  render();
  paintVitals();
  chrome();
  setInterval(tick, 4000);
  if (S.settings.check_updates) setTimeout(() => checkUpdates(false), 1500);
}

window.__tidyScan = () => {
  if (S.busy) return;
  S.tab = 'caches';
  go('cleanup');
  loadJunk();
};
window.__tidyUpdate = () => checkUpdates(true);

boot();
