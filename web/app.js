// Router data (host names, comments, file names) is untrusted: it only ever enters the page as text.
const $ = (id) => document.getElementById(id);
const SVG = 'http://www.w3.org/2000/svg';
const ICONS = {
  swap: 'M4 8h13M13 4l4 4-4 4M20 16H7M11 12l-4 4 4 4',
  server: 'M4 4h16v7H4zM4 13h16v7H4zM8 7.5h.01M8 16.5h.01M12 7.5h5M12 16.5h5',
  grid: 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z',
  power: 'M12 3v9M6.3 6.3a8 8 0 1 0 11.4 0',
  users: 'M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM2 21v-2a5 5 0 0 1 5-5h4a5 5 0 0 1 5 5v2M16 3.500a4 4 0 0 1 0 7M22 21v-2a5 5 0 0 0-3.500-4.700',
  user: 'M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21v-1a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v1',
  send: 'M12 15V4M7 9l5-5 5 5M5 20h14',
  home: 'M3 11l9-8 9 8M5 9.5V20h14V9.5M10 20v-6h4v6',
  plug: 'M4 8h16v9H4zM8 8v4M12 8v4M16 8v4M9 17v3h6v-3',
  pin: 'M12 21s7-6.2 7-11.5A7 7 0 0 0 5 9.500C5 14.800 12 21 12 21zM12 12a2.500 2.500 0 1 0 0-5 2.500 2.500 0 0 0 0 5z',
  bridge: 'M3 18V7M21 18V7M3 14h18M3 8c4 6 14 6 18 0M8 14v-2.500M16 14v-2.500M12 14v-1.500',
  layers: 'M12 3l9 5-9 5-9-5zM3 12.500l9 5 9-5M3 16.500l9 5 9-5',
  share: 'M9 3h6v5H9zM3 16h6v5H3zM15 16h6v5h-6zM12 8v4M6 16v-4h12v4',
  globe: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM3 12h18M12 3c3 3 3.500 6 3.500 9s-.5 6-3.500 9c-3-3-3.500-6-3.500-9S9 6 12 3z',
  shield: 'M12 3l8 3v6c0 5-3.500 8-8 9-4.500-1-8-4-8-9V6zM9 12l2 2 4-4',
  forward: 'M3 12h13M11 6l6 6-6 6M21 4v16',
  eye: 'M2 12s3.500-7 10-7 10 7 10 7-3.500 7-10 7S2 12 2 12zM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z',
  code: 'M8 7l-5 5 5 5M16 7l5 5-5 5M14 4l-4 16',
  clock: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 7v5l3.500 2',
  key: 'M8 19a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM11 12l8-8M16 7l3 3M13.500 9.500l2 2',
  gauge: 'M4 18a9 9 0 1 1 16 0M12 14l4-5M12 15a1 1 0 1 0 0-2 1 1 0 0 0 0 2z',
  folder: 'M3 6h6l2 2.500h10V19H3z',
  more: 'M6 9l6 6 6-6', less: 'M6 15l6-6 6 6',
  plus: 'M12 5v14M5 12h14', edit: 'M4 20h4L19 9l-4-4L4 16zM13 7l4 4', trash: 'M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5',
  up: 'M12 19V5M6 11l6-6 6 6', down: 'M12 5v14M6 13l6 6 6-6', power: 'M12 3v8M6.500 6.500a8 8 0 1 0 11 0',
  play: 'M7 4l12 8-12 8z', lock: 'M6 11h12v9H6zM8.500 11V8a3.500 3.500 0 0 1 7 0v3', get: 'M12 4v11M7 11l5 5 5-5M5 20h14',
  restart: 'M4 11a8 8 0 1 1 2 6M4 5v6h6', fold: 'M15 6l-6 6 6 6M20 4v16', unfold: 'M9 6l6 6-6 6M4 4v16',
  reload: 'M20 11a8 8 0 1 0-2 6M20 5v6h-6', sun: 'M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.500 1.500M17.500 17.500L19 19M5 19l1.500-1.500M17.500 6.500L19 5',
  moon: 'M20 14.500A8.500 8.500 0 0 1 9.500 4 8.500 8.500 0 1 0 20 14.500z', gear: 'M4 7h10M18 7h2M4 17h2M10 17h10M16 9.500a2.500 2.500 0 1 0 0-5 2.500 2.500 0 0 0 0 5zM8 19.500a2.500 2.500 0 1 0 0-5 2.500 2.500 0 0 0 0 5z',
  wifi: 'M2 9a15 15 0 0 1 20 0M5 12.500a10.500 10.500 0 0 1 14 0M8.500 16a5.500 5.500 0 0 1 7 0M12 19.500v.01',
  copy: 'M9 9h11v12H9zM5 15H4V3h11v2', list: 'M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01',
  exit: 'M10 4H5v16h5M14 8l4 4-4 4M18 12H9',
  alert: 'M12 4l9 16H3zM12 10v4M12 17v.01', info: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v5M12 8v.01', close: 'M6 6l12 12M18 6L6 18', check: 'M5 12l5 5 9-10',
};
const NAMES = {
  name: 'Name', type: 'Type', running: 'Link', mtu: 'MTU', 'mac-address': 'MAC address', comment: 'Comment', network: 'Network', pvid: 'PVID',
  since: 'Since', status: 'Status', size: 'Size', owner: 'Owner', 'host-name': 'Host name', 'expires-after': 'Expires in', 'last-modified': 'Changed',
  'creation-time': 'Created', 'dynamic-servers': 'Servers from provider', 'cache-size': 'Cache size (KiB)', 'cache-used': 'Cache used (KiB)',
  'last-started': 'Last started', 'run-count': 'Runs', 'next-run': 'Next run', packets: 'Packets', bytes: 'Traffic',
  band: 'Band', width: 'Width', mode: 'Mode', authentication: 'Authentication', 'master-interface': 'Virtual, on', 'current-operator': 'Operator', 'access-technology': 'Technology',
  'primary-band': 'Band', 'session-uptime': 'Connected for', rssi: 'RSSI', rsrp: 'RSRP', rsrq: 'RSRQ', sinr: 'SINR', ri: 'RI', problem: 'Problem',
  gateway: 'Gateway', 'dhcp-server': 'DHCP server', 'primary-dns': 'Primary DNS', 'secondary-dns': 'Secondary DNS', 'use-peer-dns': 'Use its DNS', 'add-default-route': 'Default route',
  'dst-address': 'Destination', distance: 'Distance', active: 'Active', 'routing-table': 'Routing table', 'routing-mark': 'Routing mark', 'pref-src': 'Preferred source',
  chain: 'Chain', action: 'Action', 'out-interface-list': 'Out interface list', 'out-interface': 'Out interface', interface: 'Interface', address: 'Address',
  'board-name': 'Model', version: 'RouterOS', uptime: 'Uptime', cpu: 'CPU type', 'cpu-count': 'CPU cores', 'cpu-frequency': 'CPU frequency', 'architecture-name': 'Architecture',
  'factory-software': 'Factory version', 'build-time': 'RouterOS built', 'bad-blocks': 'Bad blocks', 'write-sect-since-reboot': 'Sectors written since restart', 'write-sect-total': 'Sectors written in total',
  connected: 'Connection', 'tunnel-address': 'Tunnel address', 'public-key': 'Public key', 'last-handshake': 'Last handshake', 'current-endpoint-address': 'Connected from', rx: 'Received', tx: 'Sent',
  group: 'Group', policy: 'Rights', via: 'Through', when: 'Logged in since', 'last-logged-in': 'Last login',
  ssid: 'SSID', 'last-ip': 'Last IP address', signal: 'Signal', 'vlan-id': 'VLAN ID', 'tx-rate': 'Send rate', 'rx-rate': 'Receive rate',
  timeout: 'Expires in', 'current-tagged': 'Tagged now', 'current-untagged': 'Untagged now',
};
const NUMERIC = new Set(['distance', 'packets', 'bytes', 'rx', 'tx', 'size', 'run-count', 'pvid', 'vlan-id', 'mtu']);
const TIGHT = new Set(['mac-address', 'address', 'since', 'last-started', 'next-run', 'last-modified', 'creation-time', 'interval', 'name', 'last-handshake', 'last-logged-in', 'when', 'signal', 'uptime']);

const state = { full: false, admin: false, size: localStorage.getItem('cards') || 'large', user: '', sections: [], clients: [], devices: [], tab: {}, filter: '', answers: '', traffic: new Map(), polled: {}, v6: new Set(), picked: new Set(), client: '', needs: false, type: '', same: '', older: 0 };
let visit = 0; // grows with every navigation, so late answers for an old view are dropped

// ---- small helpers ----

function h(tag, props, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props ?? {})) {
    if (v === undefined || v === null || v === false) continue;
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k === 'class') el.className = v;
    else if (k in el && k !== 'list') el[k] = v;
    else el.setAttribute(k, v === true ? '' : v);
  }
  el.append(...kids.flat(9).filter((c) => c !== null && c !== undefined && c !== false));
  return el;
}
function s(tag, attrs, ...kids) {
  const el = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  el.append(...kids);
  return el;
}
const icon = (n) => s('svg', { class: 'i', viewBox: '0 0 24 24', 'aria-hidden': 'true' }, s('path', { d: ICONS[n] }));
const button = (label, ic, onclick, cls = '') => h('button', { type: 'button', class: `btn ${cls}`, onclick }, ic && icon(ic), label);
const iconButton = (label, ic, onclick, cls = '', disabled = false) =>
  h('button', { type: 'button', class: `btn ghost icon ${cls}`, title: label, 'aria-label': label, onclick, disabled }, icon(ic));
const badge = (label, cls = '', ic) => h('span', { class: `badge ${cls}` }, ic && icon(ic), label);
const banner = (kind, ...kids) => h('div', { class: `banner ${kind}` }, icon(kind === 'note' ? 'info' : 'alert'), h('div', null, ...kids));
const errorBanner = (e, prefix) => banner(e.kind === 'unsupported' ? 'note' : '', h('strong', null, prefix ? `${prefix}: ` : '', e.error ?? String(e)), e.hint && h('p', null, e.hint));
const toast = (text) => {
  const el = h('div', { class: 'toast' }, text);
  $('toasts').append(el);
  setTimeout(() => el.remove(), 5000);
};

// The server logs out after a time without a user action. Refreshing by itself does not count as one.
let acted = true;
for (const type of ['pointerdown', 'keydown', 'wheel']) addEventListener(type, () => { acted = true; }, { passive: true, capture: true });
setInterval(() => { if (acted && $('login').hidden) api('GET', 'session').catch(() => {}); }, 60000);

async function call(method, path, body) {
  // A file goes as it is, everything else as JSON.
  const headers = { 'X-MT-Web': '1' };
  if (acted) headers['X-MT-User'] = '1';
  acted = false;
  let res;
  try {
    res = await fetch(`/api/${path}`, { method, headers, body: body instanceof Blob ? body : body && JSON.stringify(body) });
  } catch {
    throw { kind: 'local', error: 'The server does not answer', hint: 'Is the program still running, and is this device still on the same network?' };
  }
  if (!res.ok) {
    const e = await res.json().catch(() => ({ error: `Error ${res.status}` }));
    if (e.kind === 'login' || e.kind === 'setup') showLogin(e.kind);
    throw e;
  }
  return res;
}
const api = async (...args) => (await call(...args)).json();

const deviceName = (id) => state.devices.find((d) => d.id === id)?.name ?? id;
const clientName = (d) => state.clients.find((c) => c.id === d.client)?.name ?? '';
const deviceOf = (id) => state.devices.find((d) => d.id === id) ?? {};
/** Name, location and client together, because many routers have the same name. */
const fullName = (d) => [d.name, d.location, clientName(d)].filter(Boolean).join(' - ');
/** The routers of one client next to each other, in the order of the clients. */
const byClient = (list) => {
  const at = new Map(state.clients.map((c, i) => [c.id, i]));
  return [...list].sort((a, b) => (at.get(a.client) ?? at.size) - (at.get(b.client) ?? at.size));
};
/** Sections that are tabs of another one since 0.10.0, so that old links still work. */
const MOVED = { dns: 'dhcp', scheduler: 'scripts' };
const section = () => state.sections.find((x) => x.key === location.hash.slice(2).split('?')[0]) ?? state.sections[0];
const chosen = () => {
  const id = new URLSearchParams(location.hash.split('?')[1]).get('device');
  return state.devices.some((d) => d.id === id) ? id : 'all';
};
/** The device types, as the server knows them. */
const TYPES = { router: 'Router', ap: 'Access point', switch: 'Switch' };
/** Routers with equal names are one entry in the device filter. */
const sameKey = (d) => d.name.trim().toLowerCase();
const link = (sec, device) => `#/${sec}${device === 'all' ? '' : `?device=${encodeURIComponent(device)}`}`;
const label = (t, name) => t.fields.find((f) => f.name === name)?.label ?? NAMES[name] ?? name;
const units = (n, base, names) => {
  let i = 0;
  while (n >= base && i < names.length - 1) { n /= base; i++; }
  return `${n >= 100 || i === 0 ? Math.round(n) : n.toFixed(1)} ${names[i]}`;
};
const bytes = (v) => (/^\d+$/.test(v) ? units(+v, 1024, ['B', 'KiB', 'MiB', 'GiB', 'TiB']) : v);
const rate = (v) => units(v, 1000, ['bps', 'kbps', 'Mbps', 'Gbps']);
const rowTitle = (t, r) => r.name || r.comment || r.address || r.host || r['vlan-ids'] || r.interface || [r.chain, r.action].filter(Boolean).join(' ') || t.title;

const plainWarning = (d) => banner('warn', h('strong', null, /wire\s*guard|vpn|tunnel/i.test(d.label) ? 'This connection is encrypted only by the tunnel.' : 'This connection is not encrypted.'),
  ' The router password and all data are sent as plain text.');

/** Whether this page reaches the router through a WireGuard tunnel, as its connection label says. */
const throughTunnel = (d) => /wire\s*guard/i.test(d?.label ?? '');
/** The small mark of such a router on the Overview. */
const wgBadge = (d) => throughTunnel(d) && h('span', { class: 'badge accent wg', title: 'This page reaches the router through WireGuard' }, 'WG');
/** Why a change in this table can end the tunnel, or this page's way through it. Other tables get a general sentence. */
const TUNNEL_RISK = {
  interface: 'Disabling or renaming the wrong interface ends the tunnel.',
  address: 'The tunnel needs its own address and the address of the uplink. Without them the router is no longer reached.',
  bridge: 'A change of the bridge can cut the uplink that carries the tunnel.', 'bridge-port': 'Moving the uplink port into or out of a bridge ends the tunnel.',
  vlan: 'If the uplink runs over this VLAN, the tunnel ends.', 'bridge-vlan': 'If the uplink runs over this VLAN, the tunnel ends.',
  wifi: 'If the uplink runs over WiFi, the tunnel ends.',
  pool: 'Do not hand out addresses of the tunnel network: two devices with the same address cut the connection.',
  'dhcp-server': 'Do not run a DHCP server on the WireGuard interface or on the uplink.',
  'dhcp-network': 'A network that overlaps with the tunnel network sends the traffic of this page the wrong way.',
  'dhcp-lease': 'Do not give a device an address of the tunnel network.',
  dns: 'If the WireGuard endpoint is a DNS name, the router needs working DNS servers to find it again.',
  nat: 'A rule that catches the WireGuard port or the tunnel network sends its traffic somewhere else.',
  route: 'A route for the tunnel network or the WireGuard endpoint can send the traffic of this page the wrong way.',
  wireguard: 'Disabling, renaming or removing the interface of the tunnel, or another port, ends it at once.',
  'wireguard-peer': 'If this is the peer that carries this page, a wrong key, address or endpoint ends the connection at once.',
  filter: 'A rule that drops the WireGuard port or the tunnel network ends the connection.',
  'address-list': 'Rules that use this list may let the tunnel network in, or keep it out.',
  forward: 'A forward of the WireGuard port to another device ends the tunnel.',
};
const isTunnel = (row, values) => row?.type === 'wg' || /wireguard/i.test(row?.type ?? '')
  || [row?.name, row?.interface, values?.interface, values?.['in-interface']].some((v) => /^(wg|wireguard)/i.test(v ?? ''));

/** The warning before a change on a router that is reached through WireGuard, or of a WireGuard interface itself. */
function tunnelWarning(t, device, row, values) {
  const d = state.devices.find((x) => x.id === device);
  const via = throughTunnel(d);
  const wg = t.key.startsWith('wireguard') || isTunnel(row, values);
  if (!d || t.key === 'file' || (!via && !wg)) return null;
  const hub = state.updates?.hub === d.id && ' It is the WireGuard hub: the routers behind it are cut off too.';
  const el = banner('warn', h('strong', null, wg ? 'This belongs to WireGuard. ' : `${d.name} is reached through WireGuard. `),
    wg && 'A mistake here ends the tunnel for everything behind it. ', via && (TUNNEL_RISK[t.key] ?? 'If the tunnel ends, this page cannot reach the router any more.'), hub,
    h('p', null, 'If the connection is lost, it can only be repaired at the router itself or over another way in.'));
  el.classList.add('tunnel');
  return el;
}

// ---- values in tables ----

/** The rights that a group has. RouterOS also lists the others, with a `!`. */
const granted = (v) => v.split(',').filter((x) => x && !x.startsWith('!'));

function cell(t, row, col) {
  const v = row[col] ?? '';
  const f = t.fields.find((x) => x.name === col);
  if (col === 'running') return v === 'true' ? badge('up', 'good', 'check') : row.disabled === 'true' ? '' : badge('down');
  if (col === 'connected') return row.disabled === 'true' ? '' : v === 'true' ? badge('connected', 'good', 'check') : badge('not connected');
  if (col === 'status') return ['up', 'bound'].includes(v) ? badge(v, 'good', 'check') : v === 'down' ? badge(v, 'bad', 'close') : v && badge(v);
  if (f?.type === 'flags') return h('div', { class: 'chips' }, granted(v).map((x) => h('span', null, x)));
  if (col === 'action') return badge(v, v === 'accept' ? 'good' : ['drop', 'reject', 'tarpit'].includes(v) ? 'bad' : '');
  if (f?.type === 'bool' || v === 'true' || v === 'false') return v === 'true' ? 'yes' : v === 'false' ? 'no' : '';
  if (v && (f?.type === 'list' || ['dynamic-servers', 'tunnel-address', 'current-tagged', 'current-untagged', 'connection-state'].includes(col))) {
    return h('div', { class: 'chips' }, v.split(',').map((x) => h('span', null, x)));
  }
  if ((col === 'endpoint-port' && v === '0') || (col === 'persistent-keepalive' && v === '0s')) return '';
  if (['bytes', 'rx', 'tx'].includes(col) || (col === 'size' && t.download)) return bytes(v);
  if (['tx-rate', 'rx-rate'].includes(col)) return /^\d+$/.test(v) ? rate(+v) : v;
  if (col === 'packets') return /^\d+$/.test(v) ? Number(v).toLocaleString('en') : v;
  return v;
}

// ---- dialogs ----

function dialog(title, build) {
  const body = h('div', { class: 'body' });
  const foot = h('div', { class: 'foot' });
  const el = h('dialog', { 'aria-label': title },
    h('div', { class: 'head' }, h('h2', null, title), h('div', { class: 'grow' }), iconButton('Close', 'close', () => el.close())), body, foot);
  el.addEventListener('close', () => el.remove());
  document.body.append(el);
  build(body, foot, () => el.close());
  el.showModal();
  return el;
}
const busy = async (btn, work) => {
  btn.disabled = true;
  try { return await work(); } finally { btn.disabled = false; }
};

/** Shows what will change on which device, and sends it only after a click. Resolves to true when done. */
function confirmChange({ t, device, title, lines, warn, verb, danger, row, values, send }) {
  return new Promise((resolve) => {
    let done = false;
    const el = dialog(title, (body, foot, close) => {
      const problem = h('div');
      body.append(...[
        h('p', null, 'On device ', h('strong', null, deviceName(device)), ` of ${clientName(state.devices.find((d) => d.id === device) ?? {})}.`),
        lines?.length && h('table', { class: 'diff' },
          h('thead', null, h('tr', null, h('th', null, 'Setting'), h('th', null, 'Now'), h('th', null, 'New'))),
          h('tbody', null, lines.map(([k, a, b]) => h('tr', null, h('td', null, k), h('td', { class: 'old' }, a || '(empty)'), h('td', { class: 'new' }, b || '(empty)'))))),
        warn && banner('warn', warn),
        t.key && tunnelWarning(t, device, row, values),
        t.danger && banner('warn', 'A mistake here can cut off your access to this router, and there is no automatic undo. For risky work use WinBox with Safe Mode.'),
        problem,
      ].filter(Boolean));
      const go = button(verb, null, () => busy(go, async () => {
        problem.replaceChildren();
        try {
          await send();
          done = true;
          close();
        } catch (e) {
          problem.append(errorBanner(e));
          if (e.kind === 'conflict') {
            if (e.current) problem.append(h('p', null, 'On the router now: ', e.fields.map((k) => `${label(t, k)} = ${e.current[k] || '(empty)'}`).join('; ')));
            go.hidden = true;
            foot.append(button('Load the new values', 'reload', () => { document.querySelectorAll('dialog').forEach((d) => d.close()); render(); }, 'primary'));
          }
        }
      }), danger ? 'danger' : 'primary');
      foot.append(button('Cancel', null, close), go);
    });
    el.addEventListener('close', () => resolve(done));
  });
}

// ---- forms ----

let nextId = 0;
/** One form control. Returns its element, and functions to read the value and fill in suggestions. */
function control(f, value) {
  const id = `f${nextId++}`;
  const help = f.help && h('small', null, f.help);
  const name = h('label', { htmlFor: id }, f.label, f.required && h('span', { class: 'muted' }, ' *'));
  const options = h('datalist', { id: `${id}-list` }, (f.suggest ?? []).map((v) => h('option', { value: v })));
  const suggest = (values) => options.replaceChildren(...[...new Set(values)].map((v) => h('option', { value: v })));
  if (f.type === 'bool') {
    const input = h('input', { type: 'checkbox', class: 'switch', id, checked: value === 'true' });
    return { el: h('div', { class: 'field check' }, input, name, help), read: () => String(input.checked), suggest };
  }
  if (f.type === 'select') {
    const all = value && !f.options.includes(value) ? [value, ...f.options] : f.options;
    const input = h('select', { id }, !value && h('option', { value: '' }, '(router default)'), all.map((o) => h('option', { value: o }, o)));
    input.value = value;
    return { el: h('div', { class: 'field' }, name, input, help), read: () => input.value, suggest };
  }
  if (f.type === 'secret') {
    const input = h('input', { type: 'password', id, autocomplete: 'new-password', spellcheck: false });
    return { el: h('div', { class: 'field' }, name, input, help), read: () => input.value.trim(), suggest };
  }
  if (f.type === 'flags') {
    // The names and the order of the router stay, so that a value without a change is the same text.
    const now = value.split(',').filter(Boolean);
    const extra = f.options.filter((o) => !now.some((x) => x.replace('!', '') === o));
    const tick = (n, on) => { const input = h('input', { type: 'checkbox', checked: on }); return [n, input, h('label', { class: 'tick' }, input, n)]; };
    const old = now.map((x) => tick(x.replace('!', ''), !x.startsWith('!')));
    const more = extra.map((x) => tick(x, false));
    const read = () => {
      if (!old.concat(more).some(([, i]) => i.checked)) return '';
      return [...old.map(([n, i]) => (i.checked ? n : `!${n}`)), ...more.filter(([, i]) => i.checked).map(([n]) => n)].join(',');
    };
    return { el: h('div', { class: 'field wide', role: 'group', 'aria-label': f.label }, h('span', { class: 'label' }, f.label, f.required && h('span', { class: 'muted' }, ' *')),
      h('div', { class: 'ticks flags' }, [...old, ...more].map(([, , el]) => el)), help), read, suggest };
  }
  if (f.type === 'code') {
    const input = h('textarea', { id, value, spellcheck: false });
    // A textarea turns line ends into \n. Without an edit the original text is kept exactly.
    let touched = false;
    input.addEventListener('input', () => { touched = true; });
    return { el: h('div', { class: 'field wide' }, name, input, help), read: () => (touched ? input.value : value), suggest };
  }
  if (f.type === 'list') {
    const items = h('div', { class: 'items' });
    const add = (v, focus) => {
      const input = h('input', { value: v, 'aria-label': f.label, list: options.id, autocomplete: 'off' });
      const line = h('div', null, input,
        iconButton('Move up', 'up', () => line.previousElementSibling?.before(line)),
        iconButton('Move down', 'down', () => line.nextElementSibling?.after(line)),
        iconButton('Remove', 'close', () => line.remove(), 'del'));
      items.append(line);
      if (focus) input.focus();
    };
    const fill = (values) => { items.replaceChildren(); (values.length ? values : ['']).forEach((v) => add(v)); };
    fill(value.split(',').filter(Boolean));
    const el = h('div', { class: 'field wide', role: 'group', 'aria-label': f.label },
      h('span', { class: 'label' }, f.label, f.required && h('span', { class: 'muted' }, ' *')), items, options,
      h('div', null, button('Add another', 'plus', () => add('', true), 'small')), help);
    return { el, read: () => [...items.querySelectorAll('input')].map((i) => i.value.trim()).filter(Boolean).join(','), suggest, fill };
  }
  const input = h('input', { id, value, list: options.id, autocomplete: 'off', spellcheck: false });
  return { el: h('div', { class: 'field' }, name, input, options, help), read: () => input.value.trim(), suggest };
}

const ARNES_DNS = ['193.2.1.66', '193.2.1.72'];

/** The static entries of IP > DNS > Static, one text box each, below the DNS settings. They are only shown. */
function staticAddresses(device) {
  const items = h('div', { class: 'items', id: 'dns-static' }, h('small', { class: 'muted' }, 'Loading…'));
  const say = (text) => items.replaceChildren(h('small', { class: 'muted' }, text));
  const entry = (r) => {
    const type = r.type && r.type !== 'A' ? `${r.type} ` : '';
    const to = r.address || r.cname || r['forward-to'] || r['mx-exchange'] || r.ns || r.text || r['srv-target'] || '';
    const notes = [r.comment, r.ttl && `TTL ${r.ttl}`, r.disabled === 'true' && 'disabled'].filter(Boolean).join(', ');
    return `${r.name || r.regexp || ''} = ${type}${to}${notes ? ` (${notes})` : ''}`;
  };
  api('GET', `dns-static?device=${encodeURIComponent(device)}`).then((v) => {
    const { rows, error } = v.results[0];
    if (!rows) return say(`Could not be read: ${error ?? 'no answer'}`);
    if (!rows.length) return say('None on this router');
    items.replaceChildren(...rows.map((r) => h('div', null, h('input', { value: entry(r), title: entry(r), readOnly: true, 'aria-label': 'Static address' }))));
  }).catch((e) => say(`Could not be read: ${e.error ?? e}`));
  return h('div', { class: 'field wide', role: 'group', 'aria-label': 'Static addresses' }, h('span', { class: 'label' }, 'Static addresses'), items,
    h('small', null, 'Only shown. Change them in WinBox under IP > DNS > Static'));
}

/** Add form when `row` is missing, otherwise edit form. */
function openForm(t, device, row) {
  const noun = t.noun ?? t.title.toLowerCase();
  dialog(row ? (t.single ? t.title : `Edit ${noun}`) : t.addLabel ?? `Add ${noun}`, (body, foot, close) => {
    let controls;
    const problem = h('div');
    const start = (f) => row?.[f.name] ?? (row ? (f.type === 'bool' ? 'false' : '') : f.default ?? (f.type === 'bool' ? 'false' : ''));
    const load = () => {
      const cache = {};
      const target = device;
      for (const [f, c] of controls) {
        if (!f.from) continue;
        const [table, col] = f.from;
        cache[table] ??= api('GET', `rows/${table}?device=${encodeURIComponent(target)}`).then((v) => v.results[0].rows ?? []).catch(() => []);
        cache[table].then((rows) => target === device && c.suggest(rows.map((r) => r[col]).filter(Boolean)));
      }
    };
    const missing = state.v6.has(device) ? t.fields.filter((f) => f.v7) : [];
    controls = t.fields.filter((f) => !missing.includes(f)).map((f) => [f, control(f.type === 'flags' && state.v6.has(device) ? { ...f, options: f.options.filter((o) => o !== 'rest-api') } : f, start(f))]);
    if (!row && chosen() === 'all' && state.devices.length > 1) {
      const pick = h('select', { id: 'form-device', onchange: () => { device = pick.value; load(); } }, byClient(inView()).map((d) => h('option', { value: d.id }, fullName(d))));
      pick.value = device;
      body.append(h('div', { class: 'field' }, h('label', { htmlFor: 'form-device' }, 'Device'), pick));
    } else {
      body.append(h('p', { class: 'muted' }, 'Device: ', deviceName(device)));
    }
    if (missing.length) body.append(banner('note', `Not available on RouterOS 6: ${missing.map((f) => f.label).join(', ')}.`));
    if (!row && t.note) body.append(banner('note', t.note));
    body.append(h('div', { class: 'fields' }, controls.map(([, c]) => c.el)));
    if (t.key === 'dns') {
      // Only fills the boxes. Own servers can still be added or changed, and nothing is sent before the review.
      const servers = controls.find(([f]) => f.name === 'servers')[1];
      servers.el.append(h('div', { class: 'line', id: 'arnes' }, button('Apply Arnes DNS Servers', 'check', () => servers.fill(ARNES_DNS), 'small'), h('small', null, ARNES_DNS.join(', then '))));
    }
    if (t.key === 'dns' && row) body.querySelector('.fields').append(staticAddresses(device));
    const shown = new Set([...t.fields.map((f) => f.name), ...t.columns, ...Object.keys(t.fixed ?? {}), '.id', 'disabled', 'dynamic', 'bytes', 'packets']);
    const other = row && Object.entries(row).filter(([k, v]) => !shown.has(k) && v !== '' && v !== 'false');
    if (other?.length) {
      body.append(h('details', null, h('summary', null, 'Other settings of this entry (not changed here)'),
        h('p', { class: 'mono' }, other.map(([k, v]) => `${k}=${v}`).join('  '))));
    }
    body.append(problem);
    load();
    const save = button('Review change', 'check', async () => {
      problem.replaceChildren();
      const values = {};
      for (const [f, c] of controls) {
        const v = c.read();
        // A setting that the router has without this value, such as a blackhole route without a gateway, may stay so.
        if (f.required && !v && (!row || start(f))) return problem.append(errorBanner({ error: `${f.label} is required` }));
        if (row ? v !== start(f) : v && !(f.type === 'bool' && v === (f.default ?? 'false'))) values[f.name] = v;
      }
      if (row && !Object.keys(values).length) return problem.append(errorBanner({ error: 'Nothing was changed' }));
      const ok = await confirmChange({
        t, device, row, values, title: row ? 'Apply this change?' : `Add this ${noun}?`, verb: `Apply on ${deviceName(device)}`,
        lines: Object.entries(values).map(([k, v]) => (t.secrets?.includes(k) ? [label(t, k), row && '(not shown)', k === 'password' ? '(the new password)' : '(the new key)']
          : t.fields.find((f) => f.name === k)?.type === 'flags' ? [label(t, k), granted(row?.[k] ?? '').join(', '), granted(v).join(', ')] : [label(t, k), row?.[k], v])),
        send: () => api('POST', `rows/${t.key}/${row ? 'edit' : 'add'}`, { device, id: row?.['.id'], original: row, values }),
      });
      if (!ok) return;
      close();
      toast(`Saved on ${deviceName(device)}`);
      refreshDevices();
      render();
    }, 'primary');
    foot.append(button('Cancel', null, close), save);
  });
}

async function rowChange(t, device, row, op, extra, options) {
  const ok = await confirmChange({ t, device, row, ...options, send: () => api('POST', `rows/${t.key}/${op}`, { device, id: row['.id'], original: row, ...extra }) });
  if (!ok) return;
  toast(`${options.done} on ${deviceName(device)}`);
  render();
}

const saveFile = (device, row, btn) => saveBlob(`download?device=${encodeURIComponent(device)}&id=${encodeURIComponent(row['.id'])}`, row.name.split('/').pop(), btn);

/** The passphrase is fetched when this opens, and forgotten when it closes. */
function passphraseWindow(device, row) {
  dialog(`Passphrase of ${row.name}`, (body, foot, close) => {
    const note = h('p', { class: 'muted' }, 'Loading…');
    body.append(note);
    api('GET', `passphrase?device=${encodeURIComponent(device)}&id=${encodeURIComponent(row['.id'])}`).then((v) => {
      const where = [h('p', null, 'On device ', h('strong', null, deviceName(device)), `, network ${row.ssid || '(no name)'}. Set in: ${v.source}.`),
        v.shared && banner('warn', `Also used by ${v.shared}. A new passphrase changes it there too.`)].filter(Boolean);
      const now = h('input', { id: 'pass-now', type: 'password', readOnly: true, value: v.passphrase ?? '', autocomplete: 'off', placeholder: v.passphrase ? '' : 'Not set, or hidden from this router user' });
      const show = button('Show', 'eye', () => { const hide = now.type === 'text'; now.type = hide ? 'password' : 'text'; show.lastChild.textContent = hide ? 'Show' : 'Hide'; });
      const next = control({ label: 'New passphrase', help: '8 to 63 characters without accents' }, '');
      const problem = h('div');
      note.replaceWith(...where, h('div', { class: 'field' }, h('label', { htmlFor: 'pass-now' }, 'Passphrase now'), h('div', { class: 'line' }, now, v.passphrase && show)), v.changeable ? next.el : '', problem);
      if (!v.changeable) return;
      foot.append(button('Change passphrase', 'check', async () => {
        problem.replaceChildren();
        const passphrase = next.el.querySelector('input').value;
        if (!(/^[\x20-\x7e]{8,63}$/.test(passphrase) || /^[0-9a-f]{64}$/i.test(passphrase))) return problem.append(errorBanner({ error: 'The passphrase needs 8 to 63 characters without accents' }));
        const ok = await confirmChange({
          t: {}, device, title: `Change the passphrase of ${row.name}?`, verb: `Change on ${deviceName(device)}`,
          warn: `All devices on ${[row.name, v.shared].filter(Boolean).join(', ')} are cut off until they get the new passphrase.`,
          send: () => api('POST', 'passphrase', { device, id: row['.id'], source: v.source, shared: v.shared, passphrase }),
        });
        if (!ok) return;
        close();
        toast(`Passphrase changed on ${deviceName(device)}`);
      }, 'primary'));
    }).catch((e) => note.replaceWith(errorBanner(e)));
    foot.append(button('Close', null, close));
  });
}

// ---- tables ----

/** Why a row cannot be disabled or removed: the user of this page on the router, and the groups of RouterOS itself. The server checks it too. */
function lockedRow(t, device, row) {
  if (t.key === 'router-user' && row.name === state.devices.find((d) => d.id === device)?.user) return 'This page itself logs in with this user';
  if (t.key === 'router-group' && ['full', 'write', 'read'].includes(row.name)) return 'This group belongs to RouterOS';
  return '';
}

function tools(t, device, row, rows) {
  if (!state.full) return [];
  const can = (c) => t.can.includes(c);
  const what = rowTitle(t, row);
  const out = [];
  const locked = lockedRow(t, device, row);
  if (t.download && !['directory', 'disk'].includes(row.type)) out.push(button('Download', 'get', (e) => saveFile(device, row, e.currentTarget), 'small'));
  for (const a of t.actions ?? []) {
    if (a.dynamic ? row.dynamic !== 'true' : row.dynamic === 'true') continue;
    out.push(button(a.label, a.key === 'run' ? 'play' : 'lock', () => rowChange(t, device, row, a.key, {},
      { title: `${a.label}: ${what}?`, warn: a.warn, verb: `${a.label} on ${deviceName(device)}`, done: `${a.label} done` }), 'small'), ' ');
  }
  if (t.passphrase) out.push(button('Passphrase', 'lock', () => passphraseWindow(device, row), 'small'), ' ');
  if (row.dynamic === 'true') return out;
  if (can('move')) {
    const at = rows.indexOf(row);
    for (const [dir, n] of [['up', at - 1], ['down', at + 1]]) {
      const other = rows[n];
      out.push(iconButton(`Move ${dir}`, dir, () => rowChange(t, device, row, 'move', { direction: dir, neighbour: other['.id'] }, {
        title: `Move rule ${at + 1} ${dir}?`, verb: `Move on ${deviceName(device)}`, done: 'Rule moved',
        lines: [['Position', `${at + 1}`, `${n + 1}, ${dir === 'up' ? 'before' : 'after'} "${rowTitle(t, other)}"`]],
      }), '', !other || other.dynamic === 'true'));
    }
  }
  if (can('disable')) {
    const off = row.disabled === 'true';
    out.push(iconButton(off ? 'Enable' : 'Disable', 'power', () => rowChange(t, device, row, 'disable', { disabled: !off }, {
      title: `${off ? 'Enable' : 'Disable'} ${what}?`, verb: `${off ? 'Enable' : 'Disable'} on ${deviceName(device)}`, danger: !off && t.danger, done: off ? 'Enabled' : 'Disabled',
      lines: [['State', off ? 'disabled' : 'enabled', off ? 'enabled' : 'disabled']],
    }), '', !!locked));
  }
  if (can('edit')) out.push(iconButton('Edit', 'edit', () => openForm(t, device, row)));
  if (can('remove') && !(t.download && ['directory', 'disk'].includes(row.type))) {
    const verb = t.removeLabel ?? 'Remove';
    out.push(iconButton(verb, t.removeLabel ? 'exit' : 'trash', () => rowChange(t, device, row, 'remove', {}, {
      title: `${verb} ${what}?`, verb: `${verb} from ${deviceName(device)}`, danger: true, done: t.removeLabel ? 'Logged out' : 'Removed',
      warn: h('span', null, t.download && 'The file is deleted on the router. This cannot be undone. ', t.columns.filter((c) => row[c] && !NUMERIC.has(c)).map((c) => `${label(t, c)}: ${t.fields.find((f) => f.name === c)?.type === 'flags' ? granted(row[c]).join(', ') : row[c]}`).join(', ')),
    }), 'del', !!locked));
  }
  if (locked) for (const b of out) if (b.disabled) b.title = locked;
  return out;
}

/** Splits a list into one list for each client, in the order in which the clients first appear. */
function perClient(list, client) {
  const groups = new Map();
  for (const x of list) groups.set(client(x), [...(groups.get(client(x)) ?? []), x]);
  return [...groups.values()];
}

function tableView(t, results) {
  const several = chosen() === 'all' && state.devices.length > 1;
  // Tables with `each` have one table for every router, with its name above it instead of in every line.
  const merged = several && !t.each;
  const good = results.filter((r) => r.rows && !(t.each && r.missing));
  const owner = (id) => clientName(deviceOf(id));
  const place = (id) => deviceOf(id).location ?? '';
  const all = good.flatMap((r) => r.rows.map((row, i) => ({ device: r.device, row, rows: r.rows, i })));
  // Columns that are empty everywhere only take space.
  const used = (rows) => t.columns.filter((c, i) => i < (t.always ?? 2) || rows.some((x) => x.row[c]));
  const allCols = used(all);
  const right = (c) => (NUMERIC.has(c) ? (t.even ? 'num tight' : 'r num') : TIGHT.has(c) ? 'tight' : '');
  const lines = all.map(({ device, row, rows, i }) => {
    const live = t.live && liveCells(device, row.name);
    const tr = h('tr', { class: row.disabled === 'true' ? 'off' : row.connected === 'true' ? 'connected' : '' },
      t.left && state.full && h('td', { class: 'tools left' }, tools(t, device, row, rows)),
      merged && [h('td', { class: 'muted' }, place(device)), h('td', { class: 'tight' }, badge(deviceName(device), 'accent'))],
      t.ordered && h('td', { class: 'r num muted' }, i + 1),
      allCols.map((c, n) => h('td', { class: right(c) }, cell(t, row, c),
        n === 0 && row.disabled === 'true' && [' ', badge('disabled')],
        n === 0 && row.dynamic === 'true' && [' ', h('span', { class: 'badge', title: 'Created by the router itself' }, 'dynamic')])),
      live, !t.left && h('td', { class: 'tools' }, tools(t, device, row, rows)));
    const text = [several ? `${owner(device)} ${place(device)} ${deviceName(device)}` : '', ...t.columns.map((c) => row[c] ?? '')].join(' ').toLowerCase();
    return { tr, text, device, client: deviceOf(device).client };
  });
  const none = h('td', { class: 'empty', colSpan: 30 });
  const noneRow = h('tr', null, none);
  const table = (rows) => h('div', { class: 'card scroll' }, h('table', { class: `tint ${allCols.length > 10 ? 'many' : ''}` },
    h('thead', null, h('tr', null, t.left && state.full && h('th', { 'aria-label': 'Buttons' }), merged && [h('th', null, 'Location'), h('th', null, 'Device')], t.ordered && h('th', { class: 'r' }, '#'),
      allCols.map((c) => h('th', { class: NUMERIC.has(c) && !t.even ? 'r' : '' }, label(t, c))),
      t.live && [h('th', { class: 'r' }, h('span', { class: 'key rx' }), 'Receive'), h('th', { class: 'r' }, h('span', { class: 'key tx' }), 'Transmit'), h('th', null, 'Last 2 minutes')],
      !t.left && h('th', null, h('span', { class: 'muted' }, '')))),
    h('tbody', null, rows)));
  // The tables of all clients stand on the same columns, so that everything is exactly below each other.
  // `even`: all columns are equally wide where there is room. Otherwise text columns share the free room; numbers of rules, live values and buttons take only what they need.
  const share = t.even ? 'minmax(min-content, 1fr)' : 'auto';
  const tracks = [t.left && state.full && 'max-content', merged && `${share} ${share}`, t.ordered && 'max-content', ...allCols.map(() => share), t.live && 'minmax(84px, max-content) minmax(84px, max-content) max-content', !t.left && 'max-content'];
  const aligned = h('div', { class: 'aligned' });
  aligned.style.gridTemplateColumns = tracks.filter(Boolean).join(' ');
  // Every client has a table of its own with its name above it. A search hides the tables without a match.
  const ofDevice = ({ device }) => {
    const own = lines.filter((l) => l.device === device);
    const rows = own.length ? own.map((l) => l.tr) : h('tr', null, h('td', { class: 'empty', colSpan: 30 }, t.none));
    return { own, name: fullName(deviceOf(device)).toLowerCase(), el: h('section', { class: 'client-table device-table' }, several && h('h2', null, fullName(deviceOf(device)), ' ', badge(own.length)), table(rows)) };
  };
  // The routers of one location are next to each other, with a thin line before the next location.
  const byPlace = (own) => (t.places ? perClient(own, (l) => place(l.device)).flat() : own);
  const tables = t.each ? good.map(ofDevice) : perClient(lines, (l) => l.client).map(byPlace).map((own) => ({ own,
    el: h('section', { class: 'client-table' }, several && h('h2', null, owner(own[0].device), ' ', badge(own.length)), table(own.map((l) => l.tr))) }));
  aligned.append(...tables.map((x) => x.el));
  const empty = table(noneRow);
  const apply = () => {
    let left = 0;
    for (const { own, name, el } of tables) {
      let before;
      for (const { tr, text, device } of own) {
        tr.hidden = !text.includes(state.filter.toLowerCase());
        if (tr.hidden || !t.places || !merged) continue;
        // Between the lines that are seen, so that a search never leaves a line at the top or two together.
        tr.classList.toggle('new-place', before !== undefined && before !== place(device));
        before = place(device);
      }
      // A router without entries is found by its name.
      const seen = own.length ? own.filter((l) => !l.tr.hidden).length : Number(name?.includes(state.filter.toLowerCase()) ?? false);
      el.hidden = !seen;
      left += seen;
    }
    empty.hidden = noneRow.hidden = left > 0;
    none.textContent = tables.length ? 'Nothing matches the search' : good.length ? t.none ?? 'Nothing here yet' : 'No data';
  };
  const search = h('input', { type: 'search', placeholder: 'Search', 'aria-label': 'Search', value: state.filter, oninput: () => { state.filter = search.value; apply(); } });
  apply();
  const add = state.full && t.can.includes('add') && good.length > 0 && button(t.addLabel ?? `Add ${t.noun}`, 'plus', () => openForm(t, good[0].device), 'primary');
  return [
    h('div', { class: 'bar' }, search, h('span', { class: 'muted' }, `${all.length} ${all.length === 1 ? 'entry' : 'entries'}${t.columns.includes('connected') ? `, ${all.filter((x) => x.row.connected === 'true').length} connected` : ''}`), h('div', { class: 'grow' }), add),
    t.note && banner('note', t.note),
    ...(tables.length ? [aligned] : []), empty,
  ];
}

/** System > Resources of each router: load, memory and disk as bars, the rest as text. */
function resourceView(t, results) {
  const n = (v) => Number(v);
  const part = (name, free, total) => /^\d+$/.test(free) && n(total) > 0 && meter(name, n(total) - n(free), n(total), `${bytes(String(n(total) - n(free)))} of ${bytes(total)}`);
  const show = (c, v) => (c === 'cpu-frequency' && /^\d+$/.test(v) ? `${v} MHz` : c === 'bad-blocks' ? `${v.replace('%', '')} %` : c.startsWith('write-sect') && /^\d+$/.test(v) ? n(v).toLocaleString('en') : v);
  return h('div', { class: 'cards' }, results.filter((r) => r.rows).map(({ device, rows: [row] }) =>
    h('section', { class: 'card device' },
      h('div', { class: 'top' }, h('h2', null, fullName(deviceOf(device)))),
      row['cpu-load'] && meter('CPU', n(row['cpu-load']), 100, `${row['cpu-load']} %`),
      part('Memory', row['free-memory'], row['total-memory']), part('Disk', row['free-hdd-space'], row['total-hdd-space']),
      h('dl', null, t.columns.filter((c) => row[c]).map((c) => [h('dt', null, label(t, c)), h('dd', null, show(c, row[c]))])))));
}

function singleView(t, results) {
  if (t.key === 'resource') return resourceView(t, results);
  const good = results.filter((r) => r.rows);
  const clients = perClient(good, (r) => deviceOf(r.device).client);
  const cards = (list) => h('div', { class: 'cards' }, list.map(({ device, rows: [row] }) =>
    h('section', { class: 'card device' },
      h('div', { class: 'top' }, h('h2', null, fullName(deviceOf(device)))),
      h('dl', null, t.columns.map((c) => [h('dt', null, label(t, c)), h('dd', null, cell(t, row, c) || h('span', { class: 'muted' }, 'none'))])),
      state.full && h('div', { class: 'actions' }, button('Edit', 'edit', () => openForm(t, device, row), 'primary')))));
  return clients.length < 2 ? cards(good) : clients.map((own) =>
    h('section', { class: 'client-cards' }, h('h2', null, clientName(deviceOf(own[0].device))), cards(own)));
}

// ---- live traffic ----

const POINTS = 60;
const history = (device, name) => {
  const key = JSON.stringify([device, name]);
  if (!state.traffic.has(key)) state.traffic.set(key, { points: [] });
  return state.traffic.get(key);
};

function liveCells(device, name) {
  const track = history(device, name);
  const rx = h('td', { class: 'r num tight' }, '…');
  const tx = h('td', { class: 'r num tight' }, '…');
  const lines = { rx: s('polyline', { class: 'rx' }), tx: s('polyline', { class: 'tx' }) };
  const cross = s('line', { y1: 0, y2: 34, visibility: 'hidden' });
  const chart = s('svg', { class: 'spark', viewBox: '0 0 150 34', preserveAspectRatio: 'none', role: 'img', 'aria-label': `Traffic of ${name}` }, cross, lines.tx, lines.rx);
  const x = (i, n) => 149 - (n - 1 - i) * (148 / (POINTS - 1));
  track.draw = () => {
    const p = track.points;
    if (!p.length) return;
    const last = p.at(-1);
    rx.textContent = last ? rate(last[0]) : '-';
    tx.textContent = last ? rate(last[1]) : '-';
    const top = Math.max(1, ...p.flatMap((v) => v ?? []));
    ['rx', 'tx'].forEach((k, n) => lines[k].setAttribute('points', p.map((v, i) => `${x(i, p.length).toFixed(1)},${(32 - ((v?.[n] ?? 0) / top) * 30).toFixed(1)}`).join(' ')));
  };
  chart.addEventListener('pointermove', (e) => {
    const box = chart.getBoundingClientRect();
    const n = track.points.length;
    const i = Math.max(0, Math.min(n - 1, Math.round(n - 1 - (149 - ((e.clientX - box.left) / box.width) * 150) / (148 / (POINTS - 1)))));
    const p = track.points[i];
    if (!p) return;
    for (const a of ['x1', 'x2']) cross.setAttribute(a, x(i, n));
    cross.setAttribute('visibility', 'visible');
    const tip = $('tip');
    tip.replaceChildren(h('div', null, h('span', { class: 'key rx' }), `Receive ${rate(p[0])}`), h('div', null, h('span', { class: 'key tx' }), `Transmit ${rate(p[1])}`),
      h('div', { class: 'muted' }, i === n - 1 ? 'now' : `about ${(n - 1 - i) * 2} s ago`));
    tip.hidden = false;
    tip.style.left = `${Math.min(e.clientX + 14, innerWidth - tip.offsetWidth - 8)}px`;
    tip.style.top = `${e.clientY - tip.offsetHeight - 12}px`;
  });
  chart.addEventListener('pointerleave', () => { $('tip').hidden = true; cross.setAttribute('visibility', 'hidden'); });
  track.draw();
  return [rx, tx, h('td', null, chart)];
}

async function pollTraffic(device) {
  const r = (await api('GET', `traffic?device=${encodeURIComponent(device)}`)).results[0];
  // After a pause the old points no longer fit the time axis.
  const stale = Date.now() - (state.polled[device] ?? 0) > 20000;
  state.polled[device] = Date.now();
  for (const [key, track] of state.traffic) {
    const [owner, name] = JSON.parse(key);
    if (owner !== device) continue;
    if (stale) track.points = [];
    track.points.push(r.rates?.[name] ?? null);
    if (track.points.length > POINTS) track.points.shift();
    track.draw?.();
  }
}

/** Repeats `work` now and then every `ms`, while this view stays open and the window is visible. */
async function repeat(ms, work) {
  const mine = visit;
  while (mine === visit) {
    if (!document.hidden) await work().catch(() => {});
    await new Promise((resolve) => setTimeout(resolve, ms));
  }
}

/** The devices this view is about. */
const inGroup = (d) => (!state.client || d.client === state.client) && (!state.type || d.type === state.type);
const passes = (d) => inGroup(d) && (!state.same || sameKey(d) === state.same);
const filtered = () => !!(state.client || state.type || state.same);
const inView = () => (chosen() === 'all' ? state.devices.filter(passes) : state.devices.filter((d) => d.id === chosen()));
/** Asks one device, so that a slow or offline one never holds up the others. Errors become a result too. */
const ask = (path, device) => api('GET', `${path}?device=${encodeURIComponent(device)}`).then((v) => v.results[0]).catch((e) => ({ ...e, device }));

// ---- overview and devices ----

function meter(name, used, total, text) {
  const part = total > 0 ? Math.min(100, Math.max(0, (used / total) * 100)) : 0;
  const fill = h('div', { class: 'fill' });
  fill.style.width = `${part}%`;
  return h('div', { class: `meter ${part >= 90 ? 'bad' : part >= 75 ? 'warn' : ''}` }, h('span', { class: 'muted' }, name), h('div', { class: 'track' }, fill), h('span', { class: 'num' }, text));
}

const ago = (s) => (s < 60 ? 'less than a minute ago' : s < 3600 ? `${Math.floor(s / 60)} min ago` : s < 172800 ? `${Math.floor(s / 3600)} h ago` : `${Math.floor(s / 86400)} days ago`);
const shortTime = (t) => (t ?? '').match(/\d+[wdhms]/g)?.slice(0, 2).join(' ') ?? '';
/** waiting: nobody knows yet. Otherwise online, offline, or problem when something answers but not as it should. */
const stateOf = (c) => (!c || c.checked === null ? 'waiting' : !c.error ? 'online' : c.error.kind === 'offline' ? 'offline' : 'problem');

async function copyAddress(d) {
  try {
    await navigator.clipboard.writeText(d.host);
    toast(`Copied ${d.host}`);
  } catch {
    dialog(`Address of ${d.name}`, (body, foot, close) => {
      const input = h('input', { value: d.host, readOnly: true, 'aria-label': 'Address' });
      body.append(h('p', null, 'The browser did not allow copying. Press Ctrl+C.'), input);
      foot.append(button('Close', null, close));
      setTimeout(() => input.select(), 50);
    });
  }
}

/** Asks the router now instead of waiting for the next check, and opens it when it answers. */
const connect = (d, btn) => busy(btn, async () => {
  try {
    await api('POST', 'check', { device: d.id });
    if (chosen() === d.id) { toast(`${d.name} answers`); render(); } else location.hash = link('overview', d.id);
  } catch (e) {
    dialog(`${d.name} cannot be reached`, (body, foot, close) => {
      body.append(errorBanner(e));
      if (state.full) foot.append(button('Device settings', 'gear', () => { close(); deviceForm(d); }));
      foot.append(button('Close', null, close, 'primary'));
    });
  }
});

/** Turns on HTTPS or API-SSL on a router that is reached without encryption. */
function makeSecure(d) {
  const [name, target, plain, port] = d.proto === 'http' ? ['HTTPS', 'www-ssl', 'www', 443] : ['API-SSL', 'api-ssl', 'api', 8729];
  dialog(`Enable ${name} on ${d.name}?`, (body, foot, close) => {
    const note = h('div');
    body.append(h('p', null, 'On device ', h('strong', null, d.name), ` of ${clientName(d)}, this will:`),
      h('ol', null, [
        'Create a certificate authority and a certificate, mt-overseer-ca and mt-overseer-https. Existing ones are used again.',
        `Turn on the service ${target}, normally on port ${port}. It gets the same address limit as ${plain} or WinBox.`,
        `Connect over ${name} and compare the certificate. Only if that works, this page uses it from now on.`,
        `Turn off plain ${d.proto === 'http' ? 'HTTP' : 'API'} (${plain}). Other programs that use it lose their connection.`,
      ].map((x) => h('li', null, x))),
      banner('note', `The router's firewall must allow the port. It is not changed here. Small routers may need a minute.`), note);
    const go = button(`Enable ${name} on ${d.name}`, 'lock', () => busy(go, async () => {
      note.replaceChildren(h('p', { class: 'muted' }, 'Working. This can take a minute…'));
      try {
        const r = await api('POST', `devices/${d.id}/secure`);
        go.hidden = true;
        note.replaceChildren(banner('note', h('strong', null, `${d.name} is now reached over ${name}.`), r.notes.map((x) => h('p', null, x))));
        foot.querySelector('button').textContent = 'Close';
        await refreshDevices();
        render();
      } catch (e) {
        note.replaceChildren(errorBanner(e));
      }
    }), 'primary');
    foot.append(button('Cancel', null, close), go);
  });
}

/** The button on a router's own page. Disabled with a reason where it cannot work. */
function certButton(d, r) {
  const v6 = String(r.version ?? '').startsWith('6.');
  const why = !d.encrypted ? 'Enable HTTPS first: the key is only sent encrypted' : v6 ? 'RouterOS 6: import it in WinBox (System > Certificates), then choose it under IP > Services > www-ssl' : '';
  const b = button('Replace HTTPS certificate', 'lock', () => routerCert(d), 'small');
  b.id = 'router-cert';
  if (!why) return b;
  b.disabled = true;
  b.title = why;
  return [b, h('span', { class: 'muted note', id: 'router-cert-why' }, why)];
}

/** Puts your own certificate on the router's HTTPS service: choose, check, confirm, then the step log. */
function routerCert(d) {
  dialog(`Replace the HTTPS certificate of ${d.name}`, (body, foot, close) => {
    let source = state.webpageCert ? 'webpage' : 'upload';
    let checked = null;
    const field = (label, input, help) => h('div', { class: 'field' }, h('label', { htmlFor: input.id }, label), input, help && h('small', null, help));
    const certIn = h('input', { type: 'file', id: 'cert-file', accept: '.pem,.crt,.cer,.txt' });
    const keyIn = h('input', { type: 'file', id: 'key-file', accept: '.pem,.key,.txt' });
    const pass = h('input', { type: 'password', id: 'cert-pass', autocomplete: 'off' });
    const upload = h('div', { class: 'fields', hidden: source !== 'upload' },
      field('Certificate (PEM)', certIn, 'With its chain, if it has one'), field('Private key (PEM)', keyIn, 'Empty when the key is in the certificate file'),
      field('Key passphrase', pass, 'Only for an encrypted key'));
    const review = h('div', { class: 'stack', id: 'cert-review' });
    const problem = h('div');
    const go = button('Check files', 'check', () => busy(go, () => (checked ? send() : check())), 'primary');
    const reset = () => { checked = null; review.replaceChildren(); problem.replaceChildren(); go.className = 'btn primary'; go.lastChild.textContent = 'Check files'; };
    for (const el of [certIn, keyIn, pass]) el.addEventListener('input', reset);
    for (const el of [certIn, keyIn]) el.addEventListener('change', reset);
    const choice = state.webpageCert && h('div', { class: 'ticks', role: 'radiogroup', 'aria-label': 'Where the certificate comes from' },
      [['webpage', 'The certificate this webpage uses'], ['upload', 'Upload PEM files']].map(([v, t]) => h('label', { class: 'tick' },
        h('input', { type: 'radio', name: 'cert-source', value: v, checked: v === source, onchange: () => { source = v; upload.hidden = v !== 'upload'; reset(); } }), t)));
    const payload = async () => {
      if (source !== 'upload') return { source };
      const cert = await certIn.files[0]?.text();
      if (!cert) throw { error: 'Choose the certificate file' };
      return { source, cert, key: (await keyIn.files[0]?.text()) ?? '', passphrase: pass.value };
    };
    const stepList = (steps) => h('ol', { id: 'cert-steps' }, (steps ?? []).map((x) => h('li', null, x)));
    const check = async () => {
      problem.replaceChildren();
      try {
        checked = await payload();
        const v = await api('POST', `devices/${d.id}/router-cert`, { ...checked, check: true });
        review.replaceChildren(
          h('div', null, h('strong', null, 'New SHA-256 fingerprint'), h('p', { class: 'mono', id: 'cert-print' }, v.fingerprint)),
          ...v.warnings.map((w) => banner('warn', w)),
          h('div', null, h('strong', null, `On ${d.name} of ${clientName(d)}, this will:`), h('ol', null, [
            `Import the certificate${v.chain ? ` and ${v.chain} chain certificate${v.chain === 1 ? '' : 's'}` : ''} and its key, named custom-…, with key export blocked.`,
            'Check that the router lists it with its key (K) and the same fingerprint.',
            'Point the HTTPS service (www-ssl) at it. The old certificate stays on the router.',
            'Connect again and check that the router really serves it. If not, the old certificate is put back.',
            d.proto === 'https' && 'Trust the new fingerprint on this page.',
          ].filter(Boolean).map((x) => h('li', null, x)))),
          banner('warn', 'Browsers that open the router see the new certificate. mt-overseer will report a changed certificate until you accept the new fingerprint there.'));
        go.className = 'btn danger';
        go.lastChild.textContent = `Replace on ${d.name}`;
      } catch (e) {
        checked = null;
        problem.replaceChildren(errorBanner(e));
      }
    };
    const send = async () => {
      problem.replaceChildren(h('p', { class: 'muted' }, 'Working. This can take a minute…'));
      for (const el of [certIn, keyIn, pass, ...body.querySelectorAll('input[type=radio]')]) el.disabled = true;
      try {
        const v = await api('POST', `devices/${d.id}/router-cert`, checked);
        review.replaceChildren(banner('note', h('strong', null, `${d.name} now uses ${v.new}.`), h('p', null, `The old certificate ${v.old || ''} is still on the router.`)), stepList(v.steps));
        problem.replaceChildren();
        go.hidden = true;
        foot.querySelector('button').textContent = 'Close';
        await refreshDevices();
        render();
      } catch (e) {
        review.replaceChildren(stepList(e.steps));
        problem.replaceChildren(errorBanner(e));
        go.hidden = true;
        foot.querySelector('button').textContent = 'Close';
      }
    };
    body.append(...[h('p', null, 'On device ', h('strong', null, d.name), ` of ${clientName(d)}. The router's HTTPS service switches to your certificate. RouterOS 7 only.`),
      !state.webpageCert && banner('note', 'To use the certificate of this webpage, set it on the server first with mt-web use-cert.'),
      choice, upload, review, problem].filter(Boolean));
    foot.append(button('Cancel', null, close), go);
  });
}

function testDevices(devices) {
  dialog(`Test ${devices.length} router${devices.length === 1 ? '' : 's'}`, (body, foot, close) => {
    const left = h('p', { class: 'muted' });
    let open = devices.length;
    const count = () => { left.textContent = open ? `Waiting for ${open}…` : 'Finished.'; };
    count();
    body.append(left, h('table', { class: 'results' }, h('tbody', null, devices.map((d) => {
      const mark = h('td', { class: 'tight' }, badge('testing…'));
      const text = h('td', { class: 'muted' });
      api('POST', 'check', { device: d.id }).then((r) => {
        mark.replaceChildren(badge('ok', 'good', 'check'));
        text.textContent = `RouterOS ${r.version ?? '?'}, ${r.model ?? ''}`;
      }).catch((e) => {
        mark.replaceChildren(badge('failed', 'bad', 'close'));
        text.textContent = [e.error, e.hint].filter(Boolean).join('. ');
      }).finally(() => { open--; count(); });
      return h('tr', null, h('td', null, h('strong', null, d.name), h('div', { class: 'muted' }, clientName(d))), mark, text);
    }))));
    foot.append(button('Close', null, close, 'primary'));
  });
}

/** One router. `c` is what the server knows about it, `now` the clock of the server. `size`: small, medium or large; the page of one router always shows everything. */
function deviceCard(d, c, now, full, size = 'large') {
  const big = full || size === 'large';
  const mid = big || size === 'medium';
  const how = stateOf(c);
  const r = c?.last ?? {};
  const use = ([free, total]) => [total - free, total, `${bytes(String(Math.max(0, total - free)))} of ${bytes(String(total))}`];
  const seen = c?.seen ? h('span', { title: new Date(c.seen * 1000).toLocaleString() }, ago(now - c.seen)) : 'never';
  // IP Cloud of the router; hidden when it could not be read. `off`: DDNS off, `not yet`: on but no answer yet.
  const cloud = r.cloud;
  const facts = [mid && ['Model', r.model], ['RouterOS', r.version],
    mid && cloud && ['Cloud address', cloud.name || (cloud.ddns ? 'not yet' : 'off')],
    mid && cloud && ['Public IP', cloud.ip || (cloud.ddns ? 'not yet' : 'unknown')], how === 'online' && ['Uptime', shortTime(r.uptime)],
    big && how === 'online' && ['Temperature', r.temperature && `${r.temperature} °C`], how !== 'online' && how !== 'waiting' && ['Last seen', seen],
    mid && ['Last backup', c && (c.backup ? when(c.backup) : 'none on this server')],
    big && ['Type', TYPES[d.type]], big && ['Router name', r.name], big && ['Address', `${d.host}:${d.port}`], big && ['Protocol', PROTOCOLS[d.proto][0]]];
  return [
    h('div', { class: 'top' },
      !full && h('input', { type: 'checkbox', class: 'pick-one', 'aria-label': `Select ${d.name}`, checked: state.picked.has(d.id),
        onchange: (e) => { state.picked[e.target.checked ? 'add' : 'delete'](d.id); state.onPick?.(); } }),
      h('div', { class: 'names' }, h('h2', { title: d.name }, full ? d.name : h('a', { class: 'open', href: link('overview', d.id) }, d.name)),
        h('div', { class: 'muted of', title: [clientName(d), d.location].filter(Boolean).join(' · ') }, [clientName(d), d.location].filter(Boolean).join(' · '))),
      h('div', { class: 'grow' }), wgBadge(d),
      how === 'waiting' ? badge('checking…') : how === 'online' ? badge('online', 'good', 'check') : badge(how, 'bad', 'close')),
    h('div', { class: 'chips' },
      full && d.label && badge(d.label, 'accent'),
      !d.encrypted && h('span', { class: 'badge warn', title: 'The password and all data cross the network unencrypted' }, 'not encrypted'),
      full && updateBadges(c?.update)),
    h('dl', null, facts.filter((f) => f && f[1]).map(([k, v]) => [h('dt', null, k), h('dd', null, v)])),
    how === 'online' && mid && [
      meter('CPU', r.cpu ?? 0, 100, `${r.cpu ?? '?'} %`),
      big && r.memory?.[1] && meter('Memory', ...use(r.memory)),
      big && r.disk?.[1] && meter('Disk', ...use(r.disk)),
    ],
    c?.error && (full ? errorBanner(c.error) : h('p', { class: 'why', title: c.error.error }, c.error.error)),
    full ? h('div', { class: 'actions' },
      button('Connect', 'plug', (e) => connect(d, e.currentTarget), 'small'),
      !state.full ? button('Copy address', 'copy', () => copyAddress(d), 'small') : [
        !d.encrypted && button(d.proto === 'http' ? 'Enable HTTPS' : 'Enable API-SSL', 'lock', () => makeSecure(d), 'small'),
        certButton(d, r),
        how === 'online' && button('Rename router', 'edit', (e) => renameRouter(d, e.currentTarget), 'small'),
        button('Copy address', 'copy', () => copyAddress(d), 'small'), button('Device settings', 'gear', () => deviceForm(d), 'small'),
        POWER.map(([action, title, ic]) => { const b = button(title, ic, () => powerDialog(d, action), 'small'); b.disabled = how !== 'online'; return b; }),
      ]) : cardActions(d, how, size),
  ];
}

const POWER = [['restart', 'Restart', 'restart'], ['shutdown', 'Shutdown', 'power']];
/** Restart and Shutdown as icons. A router that does not answer cannot take the command. */
const powerButtons = (d, how) => POWER.map(([action, title, ic]) => iconButton(title, ic, () => powerDialog(d, action), action === 'shutdown' ? 'quiet-danger' : '', how !== 'online'));

/** Restarts a router or switches it off, after a question. */
function powerDialog(d, action) {
  const off = action === 'shutdown';
  dialog(off ? `Shut down ${d.name}?` : `Restart ${d.name}?`, (body, foot, close) => {
    const problem = h('div');
    body.append(...[h('p', null, 'On device ', h('strong', null, d.name), ` of ${clientName(d)}${d.location ? `, ${d.location}` : ''}.`),
      off ? banner('warn', h('strong', null, 'It cannot be switched on again from here. '), 'Somebody has to unplug its power and plug it in again. Until then everything behind it has no network.')
        : banner('warn', 'Everything behind it has no network until it is back, usually after one to three minutes.'),
      state.updates?.hub === d.id && banner('warn', 'It is the WireGuard hub: the routers behind it cannot be reached while it is off.'), problem].filter(Boolean));
    const go = button(off ? `Shut down ${d.name}` : `Restart ${d.name}`, off ? 'power' : 'restart', () => busy(go, async () => {
      problem.replaceChildren();
      try {
        const r = await api('POST', `devices/${d.id}/power`, { action });
        close();
        toast(`${d.name} ${off ? 'is shutting down' : 'restarts'}${r.confirmed ? '' : '. It did not confirm the command, so check its state'}`);
      } catch (e) { problem.replaceChildren(errorBanner(e)); }
    }), off ? 'danger' : 'primary');
    foot.append(button('Cancel', null, close), go);
  });
}

/** The buttons of a card on the Overview, all in one row. Small cards have only icons. */
function cardActions(d, how, size) {
  const one = (title, ic, go, kind) => iconButton(title, ic, go, kind);
  return h('div', { class: `actions card-actions ${size}` },
    size === 'small' ? one('Connect', 'plug', (e) => connect(d, e.currentTarget)) : button('Connect', 'plug', (e) => connect(d, e.currentTarget), 'small'), h('div', { class: 'grow' }),
    state.full && [powerButtons(d, how), one('Device settings', 'gear', () => deviceForm(d))],
    one('Copy address', 'copy', () => copyAddress(d)),
    state.full && how === 'online' && one('Rename', 'edit', (e) => renameRouter(d, e.currentTarget)),
    state.full && one('Remove', 'trash', () => removeDevice(d), 'quiet-danger'));
}

/** Renames the router itself (System > Identity), as on the router's page. */
async function renameRouter(d, btn) {
  const t = state.sections[0].tables[0];
  const answer = await busy(btn, () => ask(`rows/${t.key}`, d.id));
  if (answer.rows) openForm(t, d.id, answer.rows[0]); else toast(answer.error);
}

/** Removes the router from this page after a question. Nothing changes on the router. */
function removeDevice(d, done = () => {}) {
  dialog(`Remove ${d.name} from this page?`, (b, f, shut) => {
    b.append(h('p', null, 'Nothing changes on the router. Its saved address and password are deleted here.'));
    f.append(button('Cancel', null, shut), button('Remove device', 'trash', async () => {
      try {
        await api('DELETE', `devices/${d.id}`);
        shut();
        done();
        await refreshDevices();
        render();
        toast(`${d.name} removed`);
      } catch (e) {
        b.append(errorBanner(e));
      }
    }, 'danger'));
  });
}


/** One router as a line of the list. */
function deviceRow(d, c, now) {
  const how = stateOf(c);
  const r = c?.last ?? {};
  const seen = c?.seen ? h('span', { title: new Date(c.seen * 1000).toLocaleString() }, ago(now - c.seen)) : 'never';
  return [
    h('td', { class: 'tight' }, h('input', { type: 'checkbox', class: 'pick-one', 'aria-label': `Select ${d.name}`, checked: state.picked.has(d.id),
      onchange: (e) => { state.picked[e.target.checked ? 'add' : 'delete'](d.id); state.onPick?.(); } })),
    h('td', null, h('a', { class: 'open', href: link('overview', d.id) }, h('strong', null, d.name)), throughTunnel(d) && [' ', wgBadge(d)],
      !d.encrypted && [' ', h('span', { class: 'badge warn', title: 'The password and all data cross the network unencrypted' }, 'not encrypted')]),
    h('td', null, d.location),
    h('td', { class: 'tight' }, how === 'waiting' ? badge('checking…') : how === 'online' ? badge('online', 'good', 'check') : h('span', { title: c?.error?.error ?? '' }, badge(how, 'bad', 'close'))),
    h('td', null, r.version ?? ''),
    h('td', { class: 'mono' }, r.cloud?.ip ?? ''),
    h('td', { class: 'mono cloud' }, r.cloud?.name ?? ''),
    h('td', { class: 'num' }, how === 'online' && r.cpu !== undefined ? `${r.cpu} %` : ''),
    h('td', null, how === 'online' ? shortTime(r.uptime) : how === 'waiting' ? '' : ['seen ', seen]),
    h('td', { class: 'tools' }, iconButton('Connect', 'plug', (e) => connect(d, e.currentTarget)), state.full && powerButtons(d, how), state.full && iconButton('Device settings', 'gear', () => deviceForm(d)),
      iconButton('Copy address', 'copy', () => copyAddress(d)), state.full && how === 'online' && iconButton('Rename', 'edit', (e) => renameRouter(d, e.currentTarget)),
      state.full && iconButton('Remove', 'trash', () => removeDevice(d))),
  ];
}
const LIST_COLS = ['pick', 'name', 'place', 'state', 'os', 'ip', 'cloud', 'cpu', 'up', 'tools'];
const LIST_HEAD = ['', 'Router', 'Location', 'State', 'RouterOS', 'Public IP', 'Cloud address', 'CPU', 'Uptime', ''];
const SIZES = [['small', 'Small', 'grid'], ['medium', 'Medium', 'grid'], ['large', 'Large', 'grid'], ['list', 'List', 'list']];

/** The heading of a client in the list. Its Rename and Remove are only here, not above the cards. */
function clientHeading(c, devices, count) {
  return h('div', { class: 'group' }, h('h2', null, c.name), count, h('div', { class: 'grow' }),
    state.admin && [iconButton(`Rename client ${c.name}`, 'edit', () => dialog(`Rename client ${c.name}`, (body, foot, close) => {
      const name = control({ label: 'Client name', required: true }, c.name);
      const problem = h('div');
      const go = button('Save', 'check', () => busy(go, async () => {
        try {
          await api('PUT', `clients/${c.id}`, { name: name.read() });
          close();
          await refreshDevices();
          render();
        } catch (e) { problem.replaceChildren(errorBanner(e)); }
      }), 'primary');
      body.append(name.el, problem);
      foot.append(button('Cancel', null, close), go);
    })),
    iconButton(`Remove client ${c.name}`, 'trash', () => dialog(`Remove client ${c.name} from this page?`, (body, foot, close) => {
      const problem = h('div');
      const n = devices.length;
      body.append(banner('warn', n ? `This also removes ${n === 1 ? 'its device' : `its ${n} devices`} from this page: ${devices.map((d) => d.name).join(', ')}. The saved addresses and passwords are deleted here.` : 'This client has no devices.'),
        h('p', null, 'Nothing changes on the routers.'), problem);
      const go = button('Remove client', 'trash', () => busy(go, async () => {
        try {
          await api('DELETE', `clients/${c.id}`);
          close();
          await refreshDevices();
          render();
        } catch (e) { problem.replaceChildren(errorBanner(e)); }
      }), 'danger');
      foot.append(button('Cancel', null, close), go);
    }), 'del')]);
}

/** Draws a card again only when something on it changed, and keeps the keyboard focus where it was. */
function paintCard(slot, d, c, now, full) {
  const { now: _, ...rest } = { ...c, checked: c?.checked === null ? null : 1, busy: 0 };
  const size = full ? 'large' : state.size;
  const key = JSON.stringify([d, rest, c?.error && c.seen && ago(now - c.seen), clientName(d), size, c?.seen && ago(now - c.seen)]);
  if (slot.dataset.key === key) return;
  slot.dataset.key = key;
  const focus = slot.contains(document.activeElement) && (document.activeElement.ariaLabel || document.activeElement.textContent);
  slot.className = size === 'list' ? `device-row ${stateOf(c)}` : `card device ${stateOf(c)} ${full ? 'full' : size}`;
  slot.replaceChildren(...(size === 'list' ? deviceRow(d, c, now) : deviceCard(d, c, now, full, size)).flat(9).filter(Boolean));
  if (focus) [...slot.querySelectorAll('a,button,input')].find((e) => (e.ariaLabel || e.textContent) === focus)?.focus();
}

function overview(view, mine) {
  if (!state.devices.length) {
    if (!state.full) return view.replaceChildren(h('div', { class: 'card empty-state' }, h('h2', null, 'No routers yet'), h('p', { class: 'muted' }, 'A user of the group full can add them.')));
    view.replaceChildren(h('div', { class: 'card empty-state' }, h('h2', null, 'Add your first router'),
      h('p', { class: 'muted' }, 'RouterOS 7.1 and newer work over HTTPS, RouterOS 6 over API-SSL. README.md shows how to prepare a router.'),
      button('Add device', 'plus', () => deviceForm(), 'primary')));
    return;
  }
  const full = chosen() !== 'all';
  const devices = inView();
  const listed = !full && state.size === 'list';
  const slots = new Map(devices.map((d) => [d.id, h(listed ? 'tr' : 'section', { 'aria-label': d.name })]));
  // Starts with what the last visit knew, so that the filter Online or Offline works at once.
  const known = new Map(state.known);
  let now = 0;
  let after = () => {};
  const refresh = async () => {
    const v = await api('GET', 'cards');
    if (mine !== visit) return;
    now = v.now;
    for (const c of v.cards) known.set(c.device, c);
    state.cardList = v.cards;
    paintBroken();
    for (const d of devices) paintCard(slots.get(d.id), d, known.get(d.id), now, full);
    after();
  };
  for (const d of devices) paintCard(slots.get(d.id), d, state.known?.get(d.id), state.now ?? 0, full);
  state.known = known;

  if (full) {
    const [d] = devices;
    view.replaceChildren(h('div', { class: 'bar' }, h('a', { class: 'btn', href: '#/overview' }, 'All routers')),
      ...(d.encrypted ? [] : [plainWarning(d)]), slots.get(d.id),
      h('div', { class: 'tiles' }, [...pinnedSections(), ...state.sections.slice(1).filter((x) => x.key !== 'log' && !x.page && !PINNED.includes(x.key))]
        .map((x) => h('a', { class: 'card tile', href: link(x.key, d.id) }, icon(x.icon), x.title))));
  } else {
    const count = h('strong');
    const none = h('p', { class: 'empty muted' });
    // The cards of all clients are in one grid, so that every card has the same size. Only the list has a heading per client.
    const groups = !listed ? [] : state.clients.map((c) => {
      const own = devices.filter((d) => d.client === c.id);
      const n = h('span', { class: 'muted' });
      const body = h('div', { class: 'card scroll' }, h('table', { class: 'router-list tint' }, h('colgroup', null, LIST_COLS.map((k) => h('col', { class: `c-${k}` }))), h('thead', null, h('tr', null, LIST_HEAD.map((x) => h('th', null, x)))), h('tbody', null, own.map((d) => slots.get(d.id)))));
      return { own, n, el: h('section', { class: 'client' }, clientHeading(c, state.devices.filter((d) => d.client === c.id), n), own.length ? body : '') };
    });
    const search = h('input', { type: 'search', placeholder: 'Search name, client, location, model', 'aria-label': 'Search routers', value: state.filter, oninput: () => { state.filter = search.value; after(); } });
    const matches = (d) => {
      const r = known.get(d.id)?.last;
      const text = [d.name, clientName(d), d.location, TYPES[d.type], d.label, d.host, r?.model, r?.version, r?.name, r?.cloud?.name, r?.cloud?.ip].join(' ').toLowerCase();
      return state.filter.toLowerCase().split(/\s+/).every((w) => text.includes(w));
    };
    const shown = () => devices.filter((d) => !slots.get(d.id).hidden);
    // Offline is every router with the red badge, also one that answers with an error. One that is still being checked is in neither.
    const isOn = (d) => stateOf(known.get(d.id)) === 'online';
    const isOff = (d) => ['offline', 'problem'].includes(stateOf(known.get(d.id)));
    const answers = [['online', 'Online', isOn], ['offline', 'Offline', isOff]].map(([k, title, test]) => {
      const n = h('span', { class: 'n' });
      const el = h('button', { type: 'button', class: `btn small answers-${k}`, onclick: () => { state.answers = state.answers === k ? '' : k; after(); } }, h('i', { class: 'dot' }), title, n);
      return { k, test, n, el };
    });
    const test = button('Test all', 'plug', () => testDevices(state.picked.size ? devices.filter((d) => state.picked.has(d.id)) : shown()));
    state.onPick = () => { test.lastChild.textContent = state.picked.size ? `Test selected (${state.picked.size})` : 'Test all'; };
    after = () => {
      const found = devices.filter(matches);
      const only = answers.find((a) => a.k === state.answers);
      for (const d of devices) slots.get(d.id).hidden = !matches(d) || !!(only && !only.test(d));
      for (const a of answers) {
        a.n.textContent = found.filter(a.test).length;
        a.el.setAttribute('aria-pressed', String(a === only));
        a.el.title = a === only ? 'Click again to show all routers' : `Show only the routers that are ${a.k}`;
      }
      for (const g of groups) {
        const list = g.own.filter((d) => !slots.get(d.id).hidden);
        g.el.hidden = !list.length && (g.own.length > 0 || state.filter !== '' || !!only || filtered());
        g.n.textContent = `${g.own.length} ${g.own.length === 1 ? 'router' : 'routers'}`;
      }
      none.hidden = shown().length > 0;
      none.textContent = only && found.length ? `No router is ${only.k} here.` : 'No router matches the search and the filters.';
      // Counted before Online or Offline is applied, so the figure stays the same.
      count.textContent = `${found.filter(isOn).length} of ${found.length} online`;
    };
    for (const id of state.picked) if (!slots.has(id)) state.picked.delete(id);
    state.onPick();
    after();
    const notice = h('div');
    api('GET', 'updates').then((v) => {
      const q = v.queue;
      if (mine === visit && q?.cut && !q.seen) notice.replaceChildren(cutNotice(q, () => notice.replaceChildren()));
    }).catch(() => {});
    const sizes = h('div', { class: 'segmented', role: 'group', 'aria-label': 'Size of the cards' }, SIZES.map(([k, title, ic]) =>
      h('button', { type: 'button', class: `btn small ${k}`, 'aria-pressed': String(state.size === k), title: k === 'list' ? 'One line per router' : `${title} cards`,
        onclick: () => { state.size = k; localStorage.setItem('cards', k); render(); } }, icon(ic), title)));
    view.replaceChildren(h('div', { class: 'bar' }, search, h('div', { class: 'segmented answers', role: 'group', 'aria-label': 'Show online or offline routers' }, answers.map((a) => a.el)), count, h('div', { class: 'grow' }), sizes, test, state.full ? button('Add device', 'plus', () => deviceForm(), 'primary') : ''),
      notice,
      ...(listed ? groups.map((g) => g.el) : [h('div', { class: `cards ${state.size}` }, byClient(devices).map((d) => slots.get(d.id)))]), none);
  }
  repeat(3000, refresh);
}

// ---- updates and backups ----

/** What the last update check said, as small labels. */
function updateBadges(u) {
  if (!u || (!u.error && !u.state)) return badge('updates not checked');
  const says = {
    available: () => badge(`RouterOS ${u.latest} available`, 'warn', 'up'), current: () => badge('up to date', 'good', 'check'),
    major: () => badge('up to date in this major version', 'good', 'check'), unknown: () => badge('newest version unknown'),
  };
  // A state this page does not know, for example saved by another version in state.json, is shown as unknown.
  const out = u.error ? badge('update check failed') : (says[u.state] ?? says.unknown)();
  out.title = `Checked ${new Date(u.time * 1000).toLocaleString()}${u.error || u.note ? `. ${u.error ?? u.note}` : ''}`;
  return [out, u['firmware-available'] && badge(u.firmware?.[1] ? `firmware ${u.firmware[1]} available` : 'new firmware available', 'warn', 'up')];
}

/** Whether a RouterOS or firmware update waits. The count in the menu and the button Needs update use the same rule. */
const needsUpdate = (u) => !!u && !u.error && (u.state === 'available' || !!u['firmware-available']);

/** Shows exactly what will happen, in which order, and starts it after a click. The server makes the plan. */
async function updateDialog(ids, kind, started) {
  const firmware = kind === 'firmware';
  const many = ids.length > 1;
  const one = !many && state.devices.find((d) => d.id === ids[0]);
  let hub = (await api('GET', 'updates')).hub;
  dialog(many ? `Update RouterOS on ${ids.length} routers?` : `${firmware ? 'Upgrade the firmware of' : 'Update RouterOS on'} ${one.name}?`, (body, foot, close) => {
    let test = '';
    let plan;
    let asked = 0;
    const shown = h('div', { class: 'stack' });
    const problem = h('div');
    const go = button('Start', 'up', async () => {
      problem.replaceChildren();
      go.disabled = true;
      try {
        await api('POST', 'queue', { devices: ids, kind, test, steps: plan.steps });
        close();
        started();
      } catch (e) {
        problem.replaceChildren(errorBanner(e));
        if (e.kind === 'conflict') await load(); else go.disabled = false;
      }
    }, 'danger');
    const load = async () => {
      const me = ++asked;
      go.disabled = true;
      try {
        const p = await api('POST', 'plan', { devices: ids, kind, test });
        if (me !== asked) return;
        plan = p;
      } catch (e) { shown.replaceChildren(errorBanner(e)); return; }
      const n = plan.steps.length;
      const roles = { test: 'first, as the test', hub: 'last, as the hub' };
      const old = plan.steps.filter((x) => !x.copied);
      shown.replaceChildren(...[
        n > 0 && h('table', { class: 'diff', id: 'plan' }, h('thead', null, h('tr', null, ['', 'Router', 'Now', 'New'].map((x) => h('th', null, x)))),
          h('tbody', null, plan.steps.map((x, i) => h('tr', null, h('td', null, many ? i + 1 : ''), h('td', null, h('strong', null, x.name), ` of ${x.client}`, many && roles[x.role] && h('div', { class: 'muted' }, roles[x.role])), h('td', { class: 'old' }, x.from), h('td', { class: 'new' }, x.to))))),
        plan.excluded.length > 0 && h('div', null, h('strong', null, 'Not updated:'), h('ul', null, plan.excluded.map((x) => h('li', null, h('strong', null, x.name), ` of ${x.client}: ${x.why}`)))),
        plan.warnings.map((w) => banner('warn', w)),
        n > 0 && h('div', null, h('strong', null, many ? 'For each router, one after another:' : 'This will happen:'), h('ol', null, [
          'Save BACKUP and RSC. If one of them fails, nothing is updated.',
          firmware ? 'Write the new RouterBOARD firmware.' : 'Download the new version.',
          'Restart the router. Everything behind it is offline for a few minutes.',
          'Check every 10 seconds, for up to 10 minutes, until it answers with the new version.',
        ].map((x) => h('li', null, x)))),
        n > 1 && h('p', null, 'The first failure stops everything, and the routers after it are not started.'),
        old.length > 0 && banner('note', `The backups stay only on the router, because RouterOS is older than 7.13: ${old.map((x) => x.name).join(', ')}. Copy them with WinBox first if you want them in a second place.`),
        plan.problem && banner('warn', plan.problem),
      ].flat().filter(Boolean));
      go.lastChild.textContent = n === 1 ? `${firmware ? 'Upgrade and restart' : 'Update and restart'} ${plan.steps[0].name}` : `Update ${n} routers`;
      go.disabled = !!plan.problem || !n;
    };
    if (many) {
      const select = (id, text, options, value, change) => {
        const el = h('select', { id, onchange: () => change(el.value) }, options.map(([v, t]) => h('option', { value: v }, t)));
        el.value = value;
        return h('div', { class: 'field' }, h('label', { htmlFor: id }, text), el);
      };
      const named = (list) => list.map((d) => [d.id, `${d.name} (${clientName(d)})`]);
      body.append(h('div', { class: 'fields' },
        select('bulk-test', 'Test router, updated first', [['', 'Choose…'], ...named(state.devices.filter((d) => ids.includes(d.id)))], '', (v) => { test = v; load(); }),
        select('bulk-hub', 'WireGuard hub, updated last' + (state.admin ? '' : ' (chosen by a user with the webpage settings)'), [['', 'Choose…'], ['none', 'Not in this list'], ...named(state.devices)], hub, async (v) => {
          go.disabled = true;
          try { if (v) { await api('PUT', 'hub', { hub: v }); hub = v; } await load(); } catch (e) { problem.replaceChildren(errorBanner(e)); }
        })));
    }
    body.append(shown, problem);
    foot.append(button('Cancel', null, close), go);
    load();
  });
}

const QUEUE_STATES = { waiting: ['waiting', ''], running: ['running', 'accent'], updated: ['updated', 'good', 'check'], failed: ['failed', 'bad', 'close'], unknown: ['result unknown', 'bad', 'alert'], cancelled: ['not started', 'warn'] };

/** "2 updated, 1 failed, 1 result unknown, 1 not started": every outcome that happened, in this order. */
function queueCounts(q) {
  const order = ['updated', 'failed', 'unknown', 'cancelled', 'running', 'waiting'];
  return order.map((s) => [s, (q.steps ?? []).filter((x) => x.state === s).length]).filter(([, n]) => n).map(([s, n]) => `${n} ${QUEUE_STATES[s][0]}`).join(', ');
}
const whenCut = (q) => `Stopped at ${new Date(q.cut * 1000).toLocaleString()} because this program stopped. Not continued.`;

/** On the Overview, while the last queue was cut off by a restart and nobody pressed Dismiss. */
function cutNotice(q, gone) {
  const what = q.kind === 'firmware' ? 'firmware upgrade' : 'RouterOS update';
  const el = banner('warn', h('strong', null, `The last ${what} was interrupted. ${whenCut(q)}`),
    h('p', null, queueCounts(q), '. Check the routers that failed or whose result is unknown. '),
    h('div', { class: 'bar' }, h('a', { class: 'btn', href: '#/updates' }, 'Open Updates and backups'),
      state.full && button('Dismiss', 'close', (e) => busy(e.currentTarget, async () => {
        try { await api('POST', 'queue/dismiss'); gone(); } catch (err) { toast(err.error); }
      }))));
  el.id = 'cut-notice';
  return el;
}

/** The running queue, or how the last one ended. */
function queueView(q, changed) {
  const steps = q.steps ?? [];
  const n = steps.filter((x) => x.state === 'updated').length;
  const what = q.kind === 'firmware' ? 'Firmware upgrade' : 'RouterOS update';
  const waiting = steps.filter((x) => x.state === 'waiting').length;
  return h('section', { class: 'card part', id: 'queue' },
    h('div', { class: 'bar' }, h('h2', null, q.active ? `${what} is running` : `Last ${what}`), h('span', { class: 'muted', id: 'queue-counts' }, `${n} of ${steps.length} done${queueCounts(q) ? `: ${queueCounts(q)}` : ''}`, !q.active && [', ', when(q.ended)]), h('div', { class: 'grow' }),
      q.active && (waiting > 0 && state.full ? button('Stop after this router', 'close', (e) => busy(e.currentTarget, async () => {
        try { await api('POST', 'queue/stop'); } catch (err) { toast(err.error); }
        await changed();
      }), 'danger') : q.stopped && h('span', { class: 'muted' }, 'Stopped. The current router finishes first.'))),
    q.cut && banner('warn', h('strong', null, whenCut(q)), h('p', null, 'Nothing is resumed by itself. Check each router that failed or whose result is unknown, then start a new update for those that need one.')),
    h('div', { class: 'scroll' }, h('table', null, h('tbody', null, (q.steps ?? []).map((x, i) => {
      // A state this page does not know is shown by its name, not as an error of the whole page.
      const [text, cls, ic] = QUEUE_STATES[x.state] ?? [x.state ?? 'result unknown', 'bad', 'alert'];
      return h('tr', null, h('td', { class: 'r num muted' }, i + 1), h('td', { class: 'tight' }, h('strong', null, x.name), h('div', { class: 'muted' }, x.client)), h('td', { class: 'tight' }, `${x.from ?? '?'} → ${x.to ?? '?'}`),
        h('td', { class: 'tight' }, badge(text, cls, ic)), h('td', { class: 'wide' }, x.state === 'updated' ? '' : x.text,
        x.now && h('div', { class: 'muted now' }, `now ${String(x.now).split(' ')[0]}`, x.checked && [', checked ', when(x.checked)]), x.state === 'running' && h('span', { class: 'muted' }, ` (since ${new Date(x.since * 1000).toLocaleTimeString()})`)));
    })))));
}

const when = (t) => h('span', { title: new Date(t * 1000).toLocaleString() }, ago(Date.now() / 1000 - t));

async function saveBlob(path, name, btn) {
  await busy(btn, async () => {
    try {
      const url = URL.createObjectURL(await (await call('GET', path)).blob());
      const a = h('a', { href: url, download: name });
      document.body.append(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 60000);
      toast(`Downloaded ${name}`);
    } catch (e) {
      dialog('Download failed', (body, foot, close) => { body.append(errorBanner(e)); foot.append(button('Close', null, close)); });
    }
  });
}

/** Ticks all routers shown, or clears them when all are ticked. */
const tickAll = (which) => button('Tick all', 'check', () => {
  const boxes = [...document.querySelectorAll(which)].filter((x) => !x.disabled && !x.closest('[hidden]'));
  const to = boxes.some((x) => !x.checked);
  for (const x of boxes) if (x.checked !== to) x.click();
});

/** Deletes one saved backup on this server after a question. The copy on the router stays. */
function removeBackup(f, done) {
  dialog('Remove this backup?', (body, foot, close) => {
    const problem = h('div');
    body.append(h('p', null, h('strong', null, f.name), ` of ${f['device-name']}, saved ${when(f.time).textContent ?? ''}.`),
      banner('warn', 'It is deleted on this server, and this cannot be undone. A copy on the router stays there: delete it under Files.'), problem);
    const go = button('Remove backup', 'trash', () => busy(go, async () => {
      try {
        await api('DELETE', `backups/${f.id}`);
        close();
        toast(`${f.name} removed`);
        await done();
      } catch (e) { problem.replaceChildren(errorBanner(e)); }
    }), 'danger');
    foot.append(button('Cancel', null, close), go);
  });
}

/** The list of saved backups starts with the newest ones. Each click on the arrow shows some older ones. */
const NEWEST = 15;
const OLDER = 35;

async function updatesView(view, mine) {
  const devices = inView();
  const files = h('div');
  const age = new Map(devices.map((d) => [d.id, h('span')]));
  const queue = h('div');
  const parts = new Map(); // per router: the cells that change, and its update buttons
  let last = '';
  let wasActive = null;
  const loadUpdates = async () => {
    const v = await api('GET', 'updates');
    if (mine !== visit) return;
    state.updates = v;
    paintNavCount();
    paintNeeds();
    const key = JSON.stringify([v, Math.floor(Date.now() / 60000)]);
    if (key === last) return;
    last = key;
    const q = v.queue;
    queue.replaceChildren(...(q ? [queueView(q, loadUpdates)] : []));
    const held = new Set(q?.active ? (q.steps ?? []).filter((x) => ['waiting', 'running'].includes(x.state)).map((x) => x.device) : []);
    for (const d of devices) {
      const p = parts.get(d.id);
      const u = v.checks?.[d.id];
      p.version.replaceChildren(...[h('div', { class: 'chips' }, updateBadges(u)), h('div', { class: 'muted' }, Number.isFinite(u?.time) && [u.installed && `now ${u.installed}, `, 'checked ', when(u.time)], v.hub === d.id && [' ', badge('hub', 'accent')])].flat());
      p.install.disabled = !!q?.active || u?.state !== 'available' || u.self === false;
      p.firmware.disabled = !!q?.active || !u?.['firmware-available'];
      p.check.disabled = held.has(d.id);
    }
    // The backups made before an update belong into the list below.
    if (wasActive && !q?.active) loadFiles().catch(() => {});
    wasActive = !!q?.active;
  };
  const check = async (d) => {
    const { note } = parts.get(d.id);
    note.replaceChildren(h('div', { class: 'muted' }, 'Checking for updates…'));
    try {
      const u = await api('POST', 'updates/check', { device: d.id });
      note.replaceChildren(...(u.note ? [h('div', null, u.note)] : []));
    } catch (e) {
      note.replaceChildren(h('div', null, badge('failed', 'bad', 'close'), ' ', [e.error, e.hint].filter(Boolean).join('. ')));
    }
    await loadUpdates().catch(() => {});
  };
  // Needs update: only the routers with an update, or all of them. What is hidden is not checked or updated either, also when it is ticked.
  const waits = (d) => needsUpdate(state.updates?.checks?.[d.id]);
  const listed = () => devices.filter((d) => !state.needs || waits(d));
  const needsCount = h('span', { class: 'n' });
  const needs = h('button', { type: 'button', class: 'btn small answers-update', onclick: () => { state.needs = !state.needs; paintNeeds(); } }, h('i', { class: 'dot' }), 'Needs update', needsCount);
  const allCurrent = h('tr', null, h('td', { class: 'empty', colSpan: 6 }, 'No router here needs an update'));
  function paintNeeds() {
    const on = new Set(listed());
    for (const d of devices) for (const tr of parts.get(d.id).lines) tr.hidden = !on.has(d);
    needsCount.textContent = devices.filter(waits).length;
    needs.setAttribute('aria-pressed', String(state.needs));
    needs.title = state.needs ? 'Click again to show all routers' : 'Show only the routers with a RouterOS or firmware update';
    allCurrent.hidden = !devices.length || on.size > 0;
    onTick();
  }
  const picked = () => listed().filter((d) => state.picked.has(d.id));
  const checkAll = button('Check all', 'reload', () => busy(checkAll, async () => {
    const todo = picked().length ? picked() : listed();
    // Not too many at once, because every router asks MikroTik.
    await Promise.all(Array.from({ length: 10 }, async () => { for (let d = todo.shift(); d; d = todo.shift()) await check(d); }));
  }));
  const open = (ids, kind) => updateDialog(ids, kind, () => { loadUpdates(); queue.scrollIntoView({ block: 'nearest' }); }).catch((e) => toast(e.error));
  const updateAll = button('Update selected', 'up', () => open(picked().map((d) => d.id), 'routeros'), 'primary');
  const onTick = () => {
    const n = picked().length;
    checkAll.lastChild.textContent = n ? `Check selected (${n})` : 'Check all';
    updateAll.lastChild.textContent = n ? `Update selected (${n})` : 'Update selected';
    updateAll.disabled = !n;
  };
  const loadFiles = async () => {
    const v = await api('GET', 'backups');
    if (mine !== visit) return;
    v.files ??= [];
    const shown = v.files.filter((f) => chosen() === f.device || (chosen() === 'all' && (devices.some((d) => d.id === f.device) || !state.devices.some((d) => d.id === f.device) && !filtered())));
    for (const [id, el] of age) {
      const last = v.files.find((f) => f.device === id);
      el.replaceChildren(last ? when(last.time) : h('span', { class: 'muted' }, 'none on this server'));
    }
    const body = h('tbody');
    const more = h('div', { class: 'older' });
    const line = (f) => h('tr', null, h('td', { class: 'tight' }, badge(deviceName(f.device) === f.device ? f['device-name'] : deviceName(f.device), 'accent')), h('td', null, f['client-name']),
      h('td', { class: 'tight' }, when(f.time)), h('td', null, f.kind === 'rsc' ? 'RSC' : 'BACKUP', f.timer && [' ', badge('automatic')]), h('td', null, f.name), h('td', { class: 'num tight' }, bytes(String(f.size))),
      h('td', { class: 'tools' }, state.full && [iconButton(`Download ${f.name}`, 'get', (e) => saveBlob(`backups/${f.id}`, f.name, e.currentTarget)), iconButton(`Remove ${f.name}`, 'trash', () => removeBackup(f, loadFiles), 'del')]));
    const paintFiles = () => {
      const seen = Math.min(shown.length, NEWEST + state.older);
      const left = shown.length - seen;
      body.replaceChildren(...(shown.length ? shown.slice(0, seen).map(line) : [h('tr', null, h('td', { class: 'empty', colSpan: 7 }, 'No backups on this server yet'))]));
      const go = (n) => () => { state.older = n; paintFiles(); };
      more.hidden = shown.length <= NEWEST;
      more.replaceChildren(...[left > 0 && button(`Show ${Math.min(left, OLDER)} older`, 'more', go(state.older + OLDER), 'ghost'), state.older > 0 && button('Hide older', 'less', go(0), 'ghost'),
        h('span', { class: 'muted' }, `newest ${seen} of ${shown.length}`)].filter(Boolean));
    };
    paintFiles();
    files.replaceChildren(
      h('div', { class: 'bar' }, h('h2', null, 'Saved backups'), h('span', { class: 'muted' }, `All backups use ${bytes(String(v.bytes))} on this server, in ${v.folder}. Only automatic backups delete their own oldest copies.`)),
      h('div', { class: 'card scroll' }, h('table', { id: 'saved', class: 'tint' }, h('thead', null, h('tr', null, ['Device', 'Client', 'Saved', 'Kind', 'File', 'Size', ''].map((x) => h('th', null, x)))),
        body), more));
  };
  const row = (d) => {
    const note = h('div', { class: 'stack' });
    const p = { note, version: h('td'), check: button('Check', 'reload', (e) => busy(e.currentTarget, () => check(d)), 'small'),
      install: button('Install', 'up', () => open([d.id], 'routeros'), 'small'), firmware: button('Firmware', 'up', () => open([d.id], 'firmware'), 'small') };
    parts.set(d.id, p);
    const save = async (btn, kinds) => {
      await busy(btn, async () => {
        const lines = [];
        for (const kind of kinds) {
          note.replaceChildren(...lines, h('div', { class: 'muted' }, kind === 'rsc' ? 'Exporting RSC…' : 'Saving BACKUP…'));
          try {
            const r = await api('POST', 'backup', { device: d.id, kind });
            lines.push(h('div', null, badge('ok', 'good', 'check'), ' ', r.text));
          } catch (e) {
            lines.push(h('div', null, badge(e.kind === 'unknown' ? 'unknown' : 'failed', 'bad', 'close'), ' ', [e.error, e.hint].filter(Boolean).join('. ')));
          }
        }
        note.replaceChildren(...lines);
        await loadFiles().catch(() => {});
      });
    };
    p.lines = [h('tr', null, h('td', { class: 'tight' }, h('label', { class: 'tick' }, h('input', { type: 'checkbox', 'aria-label': d.name, checked: state.picked.has(d.id), onchange: (e) => { state.picked[e.target.checked ? 'add' : 'delete'](d.id); onTick(); } }),
        h('span', null, h('strong', null, clientName(d)), h('div', null, d.name)))),
      h('td', { class: 'place' }, d.location), p.version, h('td', { class: 'tight' }, h('div', { class: 'row-buttons' }, p.check, state.full && [p.install, p.firmware])),
      h('td', { class: 'tight' }, age.get(d.id)),
      h('td', { class: 'tight' }, state.full && h('div', { class: 'row-buttons' }, button('RSC', 'get', (e) => save(e.currentTarget, ['rsc']), 'small'), button('BACKUP', 'get', (e) => save(e.currentTarget, ['backup']), 'small'),
        button('Both', null, (e) => save(e.currentTarget, ['backup', 'rsc']), 'small')))),
      h('tr', { class: 'said' }, h('td', { class: 'wide', colSpan: 6 }, note))];
    return p.lines;
  };
  const rows = devices.map(row);
  paintNeeds();
  view.replaceChildren(
    queue,
    h('div', { class: 'bar' }, h('span', { class: 'muted' }, state.full ? 'Tick routers to update several, one after another.' : 'Tick routers to check only these.'), h('div', { class: 'grow' }), h('div', { class: 'segmented answers' }, needs), tickAll('#routers input[type=checkbox]'), checkAll, state.full ? updateAll : ''),
    h('p', { class: 'muted' }, 'RSC is a readable export of the settings. BACKUP is a full copy for the same router. Both stay on the router, and from RouterOS 7.13 on they are also copied to this server.'),
    h('div', { class: 'card scroll' }, h('table', { id: 'routers', class: 'tint' }, h('thead', null, h('tr', null, ['Device', 'Location', 'Updates', '', 'Last backup here', ''].map((x) => h('th', null, x)))),
      h('tbody', null, rows.length ? [rows, allCurrent] : h('tr', null, h('td', { class: 'empty', colSpan: 6 }, state.devices.length ? 'No routers in this choice of filters' : 'No routers yet. Add them on the Overview'))))), files);
  await Promise.all([loadUpdates(), loadFiles()]);
  repeat(2000, loadUpdates);
}

/** One tab bar for a section. `list` has the tables, and `t` is the open one. */
const tabBar = (sec, list, t) => list.length > 1 && h('div', null, h('div', { class: 'tabs', role: 'tablist' }, list.map((x) =>
  h('button', { type: 'button', role: 'tab', class: x.risky ? 'risky' : null, 'aria-selected': String(x === t), onclick: () => { state.tab[sec.key] = x.key; state.filter = ''; render(); } }, x.title))));

// ---- upload ----

/** As in src/upload.rs. */
const MAX_UPLOAD = 64 * 1024 * 1024;
const UPLOAD_TAB = { key: 'upload', title: 'Upload' };

/** The tab Upload of Files: a file of this computer goes to one router. */
function uploadView(tabs) {
  const devices = byClient(inView());
  if (!devices.length) return [tabs, noRouters()];
  let file = null;
  const problem = h('div', { class: 'stack' });
  const pick = h('select', { id: 'upload-device', onchange: () => folders() }, devices.length > 1 && h('option', { value: '' }, 'Choose a router'),
    devices.map((d) => h('option', { value: d.id }, fullName(d))));
  if (devices.length === 1) pick.value = devices[0].id;
  const folder = h('select', { id: 'upload-folder' });
  const name = h('input', { id: 'upload-name', autocomplete: 'off', spellcheck: false, oninput: () => paint() });
  const picker = h('input', { type: 'file', id: 'upload-file', hidden: true, onchange: () => {
    [file] = picker.files;
    if (file) name.value = file.name;
    problem.replaceChildren();
    paint();
  } });
  const said = h('span', { class: 'muted', id: 'upload-said' });
  const go = button('Upload', 'send', () => busy(go, async () => {
    const [device, sent] = [pick.value, file];
    const to = `${folder.value}${name.value.trim()}`;
    const fixed = [pick, folder, name, choose];
    problem.replaceChildren(h('p', { class: 'muted' }, `Uploading ${sent.name} to ${deviceName(device)}. A large file can take a few minutes…`));
    for (const x of fixed) x.disabled = true;
    try {
      const v = await api('POST', `upload?device=${encodeURIComponent(device)}&name=${encodeURIComponent(to)}`, sent);
      problem.replaceChildren(h('div', { class: 'banner good' }, icon('check'), h('div', null, h('strong', null, `${v.name} is on ${deviceName(device)}. `), `${bytes(String(v.size))}. ${v.text}.`)));
      file = null;
      picker.value = '';
      name.value = '';
    } catch (e) {
      problem.replaceChildren(errorBanner(e));
    } finally {
      for (const x of fixed) x.disabled = false;
    }
  }).then(paint), 'primary');
  const choose = button('Choose file', 'folder', () => picker.click());
  function paint() {
    const large = file && file.size > MAX_UPLOAD;
    said.textContent = file ? `${file.name}, ${bytes(String(file.size))}${large ? '. Too large: at most 64 MiB' : file.size ? '' : '. This file is empty'}` : 'No file chosen';
    go.disabled = !file || !file.size || large || !pick.value || !name.value.trim();
    go.lastChild.textContent = pick.value ? `Upload to ${deviceName(pick.value)}` : 'Upload';
  }
  async function folders() {
    const device = pick.value;
    folder.replaceChildren(h('option', { value: '' }, 'Main folder'));
    problem.replaceChildren();
    paint();
    if (!device) return;
    const answer = await ask('rows/file', device);
    if (device !== pick.value) return;
    if (answer.error) return problem.replaceChildren(errorBanner(answer, deviceName(device)));
    const names = answer.rows.filter((r) => ['directory', 'disk'].includes(r.type)).map((r) => r.name).sort((a, b) => a.localeCompare(b));
    folder.append(...names.map((n) => h('option', { value: `${n}/` }, n)));
    // Where there is a folder flash, everything outside of it is lost at a restart.
    if (names.includes('flash')) folder.value = 'flash/';
  }
  folders();
  const field = (text, el, help) => h('div', { class: 'field' }, h('label', { htmlFor: el.id }, text), el, help && h('small', null, help));
  return [tabs, h('section', { class: 'card part upload' }, h('div', { class: 'bar' }, h('h2', null, 'Upload a file to a router')),
    h('div', { class: 'fields' },
      field('Router', pick), field('Folder on the router', folder, 'On a router with a folder flash, files outside of it are gone after a restart'),
      h('div', { class: 'field' }, h('span', { class: 'label' }, 'File on this computer'), h('div', { class: 'line pick-file' }, choose, picker, said)),
      field('Name on the router', name)),
    problem, h('div', { class: 'actions' }, go)),
  h('p', { class: 'muted' }, 'A file that is already on the router is never replaced. Short text files are sent directly. The router fetches other files from this server, so it must be able to reach this webpage.')];
}

/** A router next to its tick: the name, then location and client. */
const routerName = (d) => h('span', null, d.name, h('span', { class: 'muted' }, fullName({ ...d, name: '' }) && ` - ${fullName({ ...d, name: '' })}`));
const noRouters = () => h('div', { class: 'card empty-state' }, h('h2', null, state.devices.length ? 'No routers in this choice of filters' : 'No devices yet'));

// ---- push of an admin user ----

const ADMIN_TAB = { key: 'push-admin', title: 'Push admin user' };
const REPLACE_TAB = { key: 'replace-admin', title: 'Replace admin user', risky: true };
/** As in src/api.rs: every password has at least one character of each kind. */
const PASSWORD_KINDS = ['abcdefghijklmnopqrstuvwxyz', 'ABCDEFGHIJKLMNOPQRSTUVWXYZ', '0123456789', '$%#!?_-'];
const [PASSWORD_MIN, PASSWORD_MAX] = [12, 30];

/** A random number below n, from the random source of the browser, each one equally likely. */
function randomBelow(n) {
  const box = new Uint32Array(1);
  const end = Math.floor(2 ** 32 / n) * n;
  do crypto.getRandomValues(box); while (box[0] >= end);
  return box[0] % n;
}
function makePassword(length) {
  const pick = (from) => from[randomBelow(from.length)];
  const out = PASSWORD_KINDS.map(pick);
  while (out.length < length) out.push(pick(PASSWORD_KINDS.join('')));
  for (let i = out.length - 1; i > 0; i--) {
    const j = randomBelow(i + 1);
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out.join('');
}

/** The tab Push admin user of Users: one new user of the group full on every ticked router, each with its own password.
 *  With `replace` it is the tab Replace admin user: the new user also becomes the login of this page in the device settings. */
function adminView(tabs, replace = false) {
  const devices = byClient(inView());
  if (!devices.length) return [tabs, noRouters()];
  // Replacing never starts with ticks from another page.
  const ticks = replace ? new Set() : state.picked;
  const picked = () => devices.filter((d) => chosen() === d.id || ticks.has(d.id));
  const verb = replace ? 'Replace login' : 'Create user';
  const name = h('input', { id: 'admin-name', autocomplete: 'off', spellcheck: false, maxLength: 64, oninput: () => paint() });
  const size = h('output', { htmlFor: 'admin-length' });
  const length = h('input', { id: 'admin-length', type: 'range', min: PASSWORD_MIN, max: PASSWORD_MAX, step: 1, value: 16, oninput: () => paint() });
  // The browser moves a value into the range only when the limits are set first.
  length.value = 16;
  const problem = h('p', { class: 'muted', id: 'admin-problem' });
  const count = h('strong');
  const go = button(verb, 'send', () => ask(), replace ? 'danger' : 'primary');
  let working = false;
  // The passwords are only here, on this page. Every push adds its own block at the top, with a table for each client.
  const results = h('div', { id: 'admin-results' });
  const made = [];
  const copy = async (text, said) => {
    try { await navigator.clipboard.writeText(text); toast(said); } catch { toast('The browser did not allow copying. Select the text instead'); }
  };
  const box = h('section', { class: 'card part', hidden: true }, h('div', { class: 'bar' }, h('h2', null, 'Passwords'), h('div', { class: 'grow' }),
    button('Copy list', 'copy', () => copy(made.map((x) => [x.d.name, x.d.location, clientName(x.d), x.d.host, x.user, x.password].join('\t')).join('\n'), 'List copied'))),
  banner('warn', h('strong', null, 'Copy these passwords now. '), replace ? 'This page keeps them only for its own login and never shows them again. They are gone from here when you leave or reload this page.' : 'They are shown only here and are not saved anywhere. They are gone when you leave or reload this page.'),
  results);

  const wrong = () => {
    const user = name.value.trim();
    if (!user) return 'Enter a username';
    if (!/^[A-Za-z0-9][A-Za-z0-9._@*-]*$/.test(user)) return 'The username starts with a letter or digit, and may have letters, digits and . _ @ * -';
    if (replace && user.toLowerCase() === 'admin') return 'Choose a completely different username, not admin';
    const now = replace && picked().find((d) => d.user?.toLowerCase() === user.toLowerCase());
    if (now) return `${now.name} already uses the login ${user}. Choose a different username`;
    return picked().length ? '' : 'Tick at least one router';
  };
  function paint() {
    const n = picked().length;
    count.textContent = `${n} ticked`;
    size.textContent = `${length.value} characters`;
    problem.textContent = wrong();
    go.disabled = working || !!wrong();
    go.lastChild.textContent = n ? `${verb} on ${n} router${n === 1 ? '' : 's'}` : verb;
  }
  function ask() {
    const [list, user, size] = [picked(), name.value.trim(), Number(length.value)];
    if (replace) return askReplace(list, user, size);
    dialog(`Create ${user} on ${list.length} router${list.length === 1 ? '' : 's'}?`, (body, foot, close) => {
      body.append(h('p', null, 'A new user ', h('strong', null, user), ' of the group ', h('strong', null, 'full'), `, with its own password of ${size} characters on each of these routers:`),
        h('ul', null, list.map((d) => h('li', null, fullName(d)))),
        banner('warn', 'This user may do everything on the router. A router that already has a user with this name is skipped, and nothing changes there.'));
      foot.append(button('Cancel', null, close), button('Create user', 'check', () => { close(); push(list, user, size); }, 'primary'));
    });
  }
  function askReplace(list, user, size) {
    dialog(`Replace the login on ${list.length} router${list.length === 1 ? '' : 's'}?`, (body, foot, close) => {
      const sure = h('input', { type: 'checkbox', id: 'replace-sure', onchange: () => { yes.disabled = !sure.checked; } });
      const yes = button('Replace login', 'check', () => { close(); push(list, user, size); }, 'danger');
      yes.disabled = true;
      body.append(h('p', null, 'This page will log in as ', h('strong', null, user), `, with a new password of ${size} characters for each router, instead of:`),
        h('ul', null, list.map((d) => h('li', null, fullName(d), d.user && h('span', { class: 'muted' }, `, now ${d.user}`)))),
        banner('', h('strong', null, 'This can lock you out. '), 'Stay on this page until every router has a result, and save the new passwords at once.'),
        h('label', { class: 'tick' }, sure, 'I have another way into these routers, such as WinBox, and I will save the new passwords'));
      foot.append(button('Cancel', null, close), yes);
    });
  }
  async function push(list, user, size) {
    working = true;
    box.hidden = false;
    const jobs = list.map((d) => {
      const password = makePassword(size);
      const secret = h('td', { class: 'mono tight' });
      const tool = h('td', { class: 'tight' });
      const said = h('td', { class: 'wide' }, 'Working…');
      const tr = h('tr', null, h('td', { class: 'tight muted' }, clientName(d)), h('td', { class: 'tight muted' }, d.location),
        h('td', { class: 'tight' }, badge(d.name, 'accent')), h('td', { class: 'tight' }, user), secret, tool, said);
      const show = () => {
        made.push({ d, user, password });
        secret.textContent = password;
        tool.append(iconButton(`Copy the password of ${d.name}`, 'copy', () => copy(password, 'Password copied')));
      };
      return { d, password, tr, said, show };
    });
    results.prepend(h('div', { class: 'push' }, perClient(jobs, (j) => j.d.client).map((own) => h('div', { class: 'card scroll' }, h('table', null,
      h('thead', null, h('tr', null, ['Client', 'Location', 'Device', 'User', 'Password', '', 'Result'].map((x) => h('th', null, x)))),
      h('tbody', null, own.map((j) => j.tr)))))));
    box.scrollIntoView({ block: 'nearest' });
    go.disabled = true;
    if (replace) {
      // One router after the other. After the first problem the rest stays as it is.
      let stop = false;
      for (const { d, password, said, show } of jobs) {
        if (stop) {
          said.replaceChildren(badge('not started'), ' Nothing was changed, because of the problem before');
          continue;
        }
        said.textContent = 'Creating the user and testing the login…';
        try {
          const v = await api('POST', 'replace-admin', { device: d.id, user, password });
          show();
          said.replaceChildren(badge('login works', 'good', 'check'), ` ${v.text}`);
        } catch (e) {
          stop = true;
          const unsure = !e.kind || e.keep || ['unknown', 'local'].includes(e.kind);
          if (unsure) show();
          said.replaceChildren(badge(unsure ? 'unknown' : 'failed', 'bad', 'close'), ` ${[e.error ?? String(e), e.hint].filter(Boolean).join('. ')}`);
        }
      }
      working = false;
      await refreshDevices();
      return paint();
    }
    await Promise.all(jobs.map(async ({ d, password, said, show }) => {
      try {
        const v = await api('POST', 'admin-user', { device: d.id, user, password });
        if (v.skipped) return said.replaceChildren(badge('skipped', 'warn'), ' This user already exists. Nothing was changed');
        show();
        said.replaceChildren(badge('created', 'good', 'check'));
      } catch (e) {
        // When nobody knows whether the router did it, the password may be needed.
        const unsure = !e.kind || ['unknown', 'local'].includes(e.kind);
        if (unsure) show();
        said.replaceChildren(badge(unsure ? 'unknown' : 'failed', 'bad', 'close'), ` ${[e.error ?? String(e), e.hint].filter(Boolean).join('. ')}`);
      }
    }));
    working = false;
    paint();
  }

  const boxes = devices.map((d) => h('label', { class: 'tick' }, h('input', { type: 'checkbox', checked: picked().includes(d), disabled: chosen() === d.id,
    onchange: (e) => { ticks[e.target.checked ? 'add' : 'delete'](d.id); paint(); } }), routerName(d)));
  const field = (text, el, help) => h('div', { class: 'field' }, h('label', { htmlFor: el === name ? el.id : length.id }, text), el, h('small', null, help));
  paint();
  const danger = replace && h('section', { class: 'card part replace-warning' }, h('div', { class: 'bar' }, icon('alert'), h('h2', null, 'Be very careful: this can lock you out')),
    h('p', null, 'This replaces the login that this page uses on a router, such as the default user admin, with a new administrator that has a completely different username and password. For each ticked router, one after the other:'),
    h('ol', null, ['The new user is created, with the group full and a new password.', 'This page logs in with it and tests that it can read and change the router. If a test fails, the new user is removed again and nothing else changes.',
      'Only then the username and password are changed in the device settings of this page.', 'The password is shown to you below, so that you can save it.'].map((x) => h('li', null, x))),
    h('p', null, h('strong', null, 'The old user is not removed or disabled. '), 'It is your way back. First save the new password and log in with it in WinBox. After that, disable the old user yourself in the tab Create & Edit Users.'),
    h('p', null, h('strong', null, 'Before you start: '), 'have another way into the router, such as WinBox. Begin with one router. Do not close or reload this page until the result is there. If you lose both passwords, only a reset of the router helps.'));
  return [tabs, danger || '',
    h('section', { class: 'card part' }, h('div', { class: 'bar' }, h('h2', null, replace ? 'Routers' : 'Push to'), h('span', { class: 'muted' }, replace ? 'Tick the routers that get a new login' : 'Tick the routers that get the user'), h('div', { class: 'grow' }), count, tickAll('#admin-to input')),
      h('div', { class: 'ticks', id: 'admin-to' }, boxes)),
    h('section', { class: 'card part admin-user' }, h('h2', null, replace ? 'New administrator' : 'New user of the group full'),
      h('div', { class: 'fields' }, field('Username', name, replace ? 'Completely different from the login of now, and not admin' : 'The same on all ticked routers'),
        field('Password length', h('div', { class: 'slider', id: 'admin-slider' }, length, size), `${PASSWORD_MIN} to ${PASSWORD_MAX}. Every router gets its own password, made of a-z, A-Z, 0-9 and $%#!?_-`)),
      problem, h('div', { class: 'actions' }, go)),
    box];
}

// ---- who reaches WinBox ----

/** The addresses that get in, for each rule or address list. A long list is folded. */
const openTo = (groups) => (groups ?? []).map((g) => {
  const where = [g.list && `Address list ${g.list}`, g.rule ? `input rule ${g.rule}` : 'no rule stops them'].filter(Boolean).join(', ');
  const all = h('div', { class: 'chips' }, g.items.map((x) => h('span', { title: x.comment || '' }, x.address, x.comment && h('small', null, ` ${x.comment}`))),
    g.total > g.items.length && h('span', null, `and ${g.total - g.items.length} more`));
  const count = `${g.total} ${g.total === 1 ? 'entry' : 'entries'}`;
  return h('div', { class: 'open-to' }, g.total > 12 ? h('details', null, h('summary', null, `${where}: ${count}`), all) : [h('small', { class: 'muted' }, where), all]);
});
const plainAddress = (a) => a.trim().replace(/\/32$/, '');
/** The same as a table, one address in each line: address, name or comment, and the button that names it. All of them have equal columns. */
const openTable = (groups, names, rename) => (groups ?? []).map((g) => {
  const where = [g.list && `Address list ${g.list}`, g.rule ? `input rule ${g.rule}` : 'no rule stops them'].filter(Boolean).join(', ');
  const line = (x) => {
    const name = names[plainAddress(x.address)];
    return h('tr', null, h('td', { class: 'mono' }, x.address), h('td', null, name && h('strong', null, name), x.comment && h('small', { class: 'muted' }, name ? ` ${x.comment}` : x.comment)),
      h('td', { class: 'give' }, rename && iconButton(`Name ${x.address}`, 'edit', () => rename(plainAddress(x.address)))));
  };
  const all = h('div', { class: 'ip-scroll' }, h('table', { class: 'ips', 'aria-label': where }, h('tbody', null, g.items.map(line))),
    g.total > g.items.length && h('p', { class: 'muted' }, `and ${g.total - g.items.length} more`));
  return h('div', { class: 'open-to' }, g.total > 12 ? h('details', null, h('summary', null, `${where}: ${g.total} entries`), all) : [h('small', { class: 'muted' }, where), all]);
});
const WINBOX = { all: ['Open to all', 'bad', 'alert'], some: ['Open to some', 'warn', 'alert'], unsure: ['Not certain', 'warn', 'alert'], none: ['Not open', 'good', 'check'], off: ['WinBox is off', '', null] };

// ---- Basic settings ----

// In pairs: each service next to its encrypted one, then the two terminals.
const BASIC_SERVICES = ['api', 'api-ssl', 'www', 'www-ssl', 'telnet', 'ssh', 'ftp', 'reverse-proxy'];
/** The service that this page itself uses on a router. */
const OWN_SERVICE = { https: 'www-ssl', http: 'www', 'api-ssl': 'api-ssl', api: 'api' };

async function basicView(view, mine) {
  const saved = await api('GET', 'basic');
  if (mine !== visit) return;
  const form = saved.form;
  const devices = inView();
  const picked = () => devices.filter((d) => chosen() === d.id || state.picked.has(d.id));
  const input = (name, value) => h('input', { 'aria-label': name, value, autocomplete: 'off', spellcheck: false });
  const ntp = [input('Server 1', form.ntp[0] ?? ''), input('Server 2', form.ntp[1] ?? '')];
  const interval = input('Update interval', form.interval || '5m');
  interval.title = 'Set by Enable, removed by Disable. At least 1m';
  const kept = h('select', { 'aria-label': 'Lines kept in memory' }, [...new Set(['1000', '2000', '3000', '5000', '10000', String(form.lines)])].map((n) => h('option', { value: n }, n)));
  kept.value = String(form.lines);
  const script = control({ label: 'Script', type: 'code' }, form.script || saved.script);
  const source = script.el.querySelector('textarea');
  const edited = () => source.value.trim() !== saved.script.trim();
  const read = () => ({ ntp: ntp.map((x) => x.value.trim()).filter(Boolean), interval: interval.value.trim(), lines: Number(kept.value), script: source.value });

  // What each button does, in the words of the confirmation.
  const says = {
    ntp: () => `NTP client: on, with ${read().ntp.join(' and ')}`,
    drift: () => 'NTP client: reset the frequency drift',
    logging: () => `Logging: keep ${read().lines} lines in memory, with critical, info, error and warning`,
    dns: () => 'Block DNS from the internet: drop UDP and TCP port 53 from the interface list WAN, above the other input rules',
    script: () => `SI address list: add or replace the script si_ipv4_update${edited() ? ' with your edited text' : ''}, and a job that runs it every 7 days at 03:00`,
  };
  const warns = {
    dns: 'Devices in your own networks can still use the router as their DNS server. Anyone who asks it from the internet gets no answer any more.',
    script: 'The original script downloads the list from https://plitw.github.io/ros-country-ips/. It empties the old list first, so after a failed download the list stays empty. The job runs your text on the router every week.',
  };
  const missing = { ntp: () => !read().ntp.length, script: () => !source.value.trim() };

  const results = h('tbody', { id: 'results' });
  const box = h('div', { class: 'card scroll', hidden: true }, h('table', null, h('thead', null, h('tr', null, ['Device', 'Setting', 'Result', ''].map((x) => h('th', null, x)))), results));
  // One after the other: a router takes only one change at a time.
  let last = Promise.resolve();
  const send = (list, body) => {
    box.hidden = false;
    const jobs = list.map((d) => {
      const wait = h('tr', null, h('td', { class: 'tight' }, badge(d.name, 'accent')), h('td', { colSpan: 3 }, 'Working…'));
      results.prepend(wait);
      return [d, wait];
    });
    const before = last;
    last = before.then(() => Promise.all(jobs.map(async ([d, wait]) => {
      const lines = await api('POST', 'basic', { device: d.id, ...body }).then((v) => v.results).catch((e) => [{ title: '', ...e }]);
      wait.replaceWith(...lines.map((r) => h('tr', null, h('td', { class: 'tight' }, badge(d.name, 'accent')), h('td', { class: 'tight' }, r.title),
        h('td', { class: 'tight' }, r.error ? badge(r.kind === 'unsupported' ? 'not available' : r.kind === 'unknown' ? 'unknown' : 'failed', r.kind === 'unsupported' ? '' : 'bad', r.kind === 'unsupported' ? null : 'close') : badge('ok', 'good', 'check')),
        h('td', { class: 'wide' }, r.text ?? [r.error, r.hint].filter(Boolean).join('. ')))));
      return [d, lines];
    })));
    return last.then((done) => { if (mine === visit) loadNow(list); return done; });
  };
  /** Enable or Disable: runs at once, without a question. The message says how it went, the table below has the details. */
  const flip = (name, what, on, more) => send(picked(), { switch: what, on, ...more?.() }).then((done) => {
    const bad = done.filter(([, lines]) => lines.some((r) => r.error));
    if (!bad.length) toast(`${name} ${on ? 'enabled' : 'disabled'} on ${done.map(([d]) => d.name).join(', ')}`);
    else toast(`${name}: ${bad.map(([d, lines]) => `${d.name}: ${lines.find((r) => r.error).error}`).join('. ')}`);
  });
  const run = (what) => {
    const list = picked();
    dialog(`Push to ${list.length} router${list.length === 1 ? '' : 's'}?`, (inner, foot, close) => {
      inner.append(h('p', null, h('strong', null, 'On these routers:')), h('ul', null, list.map((d) => h('li', null, h('strong', null, d.name), ` of ${clientName(d)}`))),
        h('p', null, h('strong', null, 'This will be set:')), h('ul', null, what.map((w) => h('li', null, says[w]()))), ...what.filter((w) => warns[w]).map((w) => banner('warn', warns[w])),
        ...(list.some(throughTunnel) ? [banner('warn', h('strong', null, `Reached through WireGuard: ${list.filter(throughTunnel).map((d) => d.name).join(', ')}. `), 'If a setting ends the tunnel, this page cannot reach them any more.')] : []));
      foot.append(button('Cancel', null, close), button(list.length === 1 ? `Push to ${list[0].name}` : `Push to ${list.length} routers`, 'check', () => {
        close();
        send(list, { what, form: read() });
        box.scrollIntoView({ block: 'nearest' });
      }, 'primary'));
    });
  };

  // Square buttons with only an icon. What they do is in the tooltip and for screen readers.
  const buttons = [];
  const square = (label, ic, onclick, cls = '') => h('button', { type: 'button', class: `btn icon square ${cls}`, title: label, 'aria-label': label, onclick }, icon(ic));
  const pushes = (what) => {
    const bad = what.filter((w) => missing[w]?.());
    const rest = what.filter((w) => !bad.includes(w));
    // Push all leaves out what is not filled in, and says so.
    if (bad.length) toast(`Not filled in: ${bad.map((w) => ({ ntp: 'NTP', script: 'SI address list' })[w]).join(', ')}`);
    if (rest.length) run(rest);
  };
  const push = (label, what, ic = 'send') => { const b = square(label, ic, () => pushes(what), 'push'); buttons.push(b); return b; };

  // What each router has now, by its ID: undefined was not asked, null is asked now. Asked when it is ticked, and again after a change.
  const now = new Map();
  // Who reaches WinBox comes by itself and later: it can need long address lists.
  const reach = new Map();
  const NOW = { identity: 'Identity', ntp: 'NTP client', lines: 'Logging', cloud: 'Cloud', leds: 'LEDs', romon: 'RoMON', syncookies: 'TCP SynCookies', dns: 'Block DNS from the internet' };
  const painters = [];
  const paintNow = () => { const list = picked(); for (const p of painters) p(list); };
  const loadNow = (list) => Promise.all(list.map(async (d) => {
    now.set(d.id, null);
    reach.set(d.id, null);
    const v = await ask('basic/now', d.id);
    // What the router did not answer is left out, so it is shown as unknown, and the reason is at the top.
    v.failed = Object.keys(NOW).filter((k) => v[k]?.error).map((k) => { const why = v[k].error; delete v[k]; return [NOW[k], why]; });
    now.set(d.id, v);
    if (mine !== visit) return;
    paintNow();
    reach.set(d.id, v.error ? v : await ask('basic/winbox', d.id));
    if (mine === visit) paintNow();
  }));
  const blank = () => h('span', { class: 'muted' }, '–');
  /** The status of something that is on or off, over all ticked routers. `get` gives true, false, or null where a router does not have it. */
  const onOff = (list, get) => {
    const all = list.map((d) => (now.get(d.id) && !now.get(d.id).error ? get(now.get(d.id)) : undefined));
    const known = all.filter((x) => typeof x === 'boolean');
    const on = known.filter(Boolean).length;
    const unsure = all.includes(undefined);
    const el = !list.length ? blank()
      : unsure ? (known.length ? badge(`On: ${on} of ${known.length} known`, 'warn') : badge(list.some((d) => now.get(d.id) === null) ? '…' : 'Unknown'))
        : !known.length ? badge('Not available') : on === known.length ? badge('On', 'good') : on ? badge(`On: ${on} of ${known.length}`, 'warn') : badge('Off', 'bad');
    return { el, unsure, none: !unsure && !known.length, allOn: !unsure && on === known.length, allOff: !unsure && !on };
  };
  /** One line with Enable and Disable. Only a button that would change something can be clicked: both, when the ticked routers differ. */
  const switchLine = (name, what, get, { more, cells, own, title = name } = {}) => {
    const status = h('td');
    const enable = square(`Enable ${title}`, 'check', () => flip(title, what, true, more), 'on');
    const disable = square(`Disable ${title}`, 'close', () => flip(title, what, false, more), 'off');
    painters.push((list) => {
      const s = onOff(list, get);
      const kept = !!own?.(list) && !s.unsure;
      status.replaceChildren(s.el);
      enable.disabled = !state.full || !list.length || s.none || s.allOn;
      disable.disabled = !state.full || !list.length || s.none || s.allOff || kept;
      disable.title = kept ? 'This page uses the service on this router, so it stays on' : `Disable ${title}`;
    });
    return h('tr', null, h('td', { class: 'name' }, name), status, cells ?? h('td', { colSpan: 2 }), h('td', { class: 'do' }, h('div', null, enable, disable)));
  };
  /** Every table has the same columns: name, status, two values and the buttons. */
  const block = (title, where, heads, lines, ...notes) => h('section', { class: 'block' },
    h('div', { class: 'card' }, h('div', { class: 'block-title' }, h('h2', null, title), h('span', { class: 'muted' }, where)),
      h('div', { class: 'scroll' }, h('table', { class: 'settings', 'aria-label': title }, h('colgroup', null, ['name', 'status', 'value', 'value', 'do'].map((x) => h('col', { class: `s-${x}` }))),
        h('thead', null, h('tr', null, heads.map((x) => (Array.isArray(x) ? h('th', { colSpan: 2 }, x[0]) : h('th', null, x))), h('th', { 'aria-label': 'Buttons' }))), h('tbody', null, lines)))), notes);
  const about = (text) => h('td', { colSpan: 2, class: 'muted' }, text);

  const services = BASIC_SERVICES.map((n) => {
    const used = h('td', { colSpan: 2, class: 'muted' });
    painters.push((list) => {
      const own = list.filter((d) => OWN_SERVICE[d.proto] === n);
      used.textContent = !own.length ? '' : `Used by this page${own.length < list.length ? ` on ${own.map((d) => d.name).join(', ')}` : ''}`;
    });
    return switchLine(n, 'service', (v) => v.services?.[n] ?? null, { more: () => ({ service: n }), cells: used, own: (list) => list.length > 0 && list.every((d) => OWN_SERVICE[d.proto] === n) });
  });

  const answers = (list, get) => list.map((d) => [d, now.get(d.id)]).filter(([, v]) => v && !v.error).map(([d, v]) => [d, get(v)]).filter(([, x]) => x !== null && x !== undefined);
  /** One value for all ticked routers, or one for each. */
  const values = (list, get) => {
    const all = answers(list, get);
    return new Set(all.map(([, x]) => x)).size === 1 ? all[0][1] || 'none' : all.map(([d, x]) => `${d.name}: ${x || 'none'}`).join('; ');
  };
  const ntpStatus = h('td');
  const ntpNow = h('p', { class: 'muted' });
  const logStatus = h('td');
  const dnsStatus = h('td');
  const cloudName = h('td', { class: 'cloud-name' });
  painters.push((list) => {
    ntpStatus.replaceChildren(onOff(list, (v) => v.ntp && v.ntp.on).el);
    const servers = values(list, (v) => v.ntp?.servers);
    ntpNow.textContent = servers ? `Servers on the router now: ${servers.replaceAll(',', ', ')}` : 'Push also turns the NTP client on.';
    dnsStatus.replaceChildren(onOff(list, (v) => v.dns).el);
    const lines = values(list, (v) => v.lines);
    logStatus.replaceChildren(!list.length ? blank() : lines ? badge(/^\d+$/.test(lines) ? `${lines} lines` : 'Different') : badge(list.some((d) => now.get(d.id) === null) ? '…' : 'Unknown'));
    logStatus.title = lines;
    cloudName.replaceChildren(...answers(list, (v) => v.cloud?.name).filter(([, x]) => x).map(([d, x]) => h('div', { title: `${d.name}: ${x}` }, x)));
    if (!cloudName.childNodes.length) cloudName.append(blank());
  });

  // Identity is different on every router, so each ticked one has its own line.
  const nameRows = h('tbody', null);
  const nameLines = new Map();
  const nameLine = (d) => {
    const current = h('td');
    const next = input(`New identity of ${d.name}`, '');
    next.placeholder = 'New identity';
    next.disabled = !state.full;
    const identity = () => now.get(d.id)?.identity;
    const go = square(`Push the identity to ${d.name}`, 'send', async () => {
      const t = state.sections[0].tables[0];
      const [row, value] = [{ name: identity() }, next.value.trim()];
      const ok = await confirmChange({ t, device: d.id, row, values: { name: value }, title: `Change the identity of ${d.name}?`, verb: `Push to ${d.name}`, lines: [['Identity', row.name, value]],
        send: () => api('POST', `rows/${t.key}/edit`, { device: d.id, original: row, values: { name: value } }) });
      if (!ok) return;
      next.value = '';
      toast(`${d.name} has the identity ${value} now`);
      if (mine === visit) loadNow([d]);
    }, 'push');
    const paint = () => {
      const v = now.get(d.id);
      current.replaceChildren(v === null || v === undefined ? badge('…') : v.error || v.identity === undefined ? badge('Unknown') : h('strong', null, v.identity ?? ''));
      go.disabled = !state.full || typeof identity() !== 'string' || !next.value.trim() || next.value.trim() === identity();
    };
    next.addEventListener('input', paint);
    next.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !go.disabled) go.click(); });
    return { tr: h('tr', null, h('td', { class: 'name' }, d.name), current, h('td', { colSpan: 2 }, next), h('td', { class: 'do' }, h('div', null, go))), paint };
  };
  let nameKey;
  painters.push((list) => {
    for (const d of list) if (!nameLines.has(d.id)) nameLines.set(d.id, nameLine(d));
    const key = list.map((d) => d.id).join();
    // The lines stay in place while somebody types into one of them.
    if (key !== nameKey) nameRows.replaceChildren(...(list.length ? list.map((d) => nameLines.get(d.id).tr) : [h('tr', null, h('td', { class: 'name' }, blank()), h('td', null, blank()), about('Tick a router at the top'), h('td', { class: 'do' }))]));
    nameKey = key;
    for (const d of list) nameLines.get(d.id).paint();
  });
  const identityBlock = block('Identity', 'System > Identity', ['Router', 'Identity now', ['New identity']], []);
  identityBlock.querySelector('tbody').replaceWith(nameRows);

  // Who on the internet reaches WinBox, with a line for each ticked router.
  const winboxBlock = block('Winbox port (8291)', 'IP > Services and Firewall', ['Router', 'Status', ['Open to these addresses on the internet']], [],
    h('p', { class: 'muted' }, 'Only shown, nothing is changed here. Worked out from IP > Services, the firewall rules and the address lists, for IPv4. Port forwards to other devices are not included.'));
  const winboxLines = winboxBlock.querySelector('tbody');
  let names = saved.names ?? {};
  const winboxSeen = new Map();
  /** Asks for the name of an address. It is kept on this server and is the same for all routers. */
  const rename = state.full && ((address) => dialog(`Name ${address}`, (body, foot, close) => {
    const field = control({ label: 'Name', help: 'Shown beside this address for every router. Empty removes the name. Nothing is changed on the routers' }, names[address] ?? '');
    const problem = h('div');
    const save = button('Save name', 'check', () => busy(save, async () => {
      try {
        names = (await api('POST', 'basic/name', { address, name: field.read() })).names;
      } catch (e) { return problem.replaceChildren(errorBanner(e)); }
      close();
      winboxSeen.clear();
      paintNow();
    }), 'primary');
    field.el.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !save.disabled) save.click(); });
    body.append(field.el, problem);
    foot.append(button('Cancel', null, close), save);
  }));
  const winboxCell = (v) => {
    if (v.error) return [badge('Unknown'), [v.error]];
    const w = v.winbox;
    if (!w) return [badge('Not available'), [h('span', { class: 'muted' }, 'The router does not show its services or firewall rules')]];
    const text = {
      all: () => h('strong', null, `Every IP address${w.except ? ', except some that are blocked' : ''}. ${w.by ? `Input rule ${w.by} lets them in` : 'No input rule drops them'}`),
      unsure: () => `Conditions of these input rules cannot be judged here: ${w.unclear.join(', ')}`,
      none: () => h('span', { class: 'muted' }, 'Nobody on the internet'),
      off: () => h('span', { class: 'muted' }, 'The service is turned off'),
    }[w.state]?.();
    const inner = w.local.length > 0 && w.state !== 'off' && h('details', null, h('summary', { class: 'muted' }, 'Private addresses that are allowed too'), openTable(w.local, names, rename));
    return [badge(...WINBOX[w.state]), [w.port !== '8291' && w.state !== 'off' && h('div', null, `WinBox uses port ${w.port} on this router`), text && h('div', null, text), openTable(w.open, names, rename),
      w.limit && w.state !== 'off' && h('div', { class: 'muted' }, `The service accepts only ${w.limit.replaceAll(',', ', ')}`), inner]];
  };
  painters.push((list) => {
    const lines = list.map((d) => {
      const v = reach.get(d.id);
      // A line is drawn again only for a new answer, so that an opened list stays open.
      if (winboxSeen.get(d.id)?.v !== v || !winboxSeen.has(d.id)) {
        const [status, cell] = v ? winboxCell(v) : [badge('…'), []];
        winboxSeen.set(d.id, { v, tr: h('tr', null, h('td', { class: 'name' }, d.name), h('td', null, status), h('td', { colSpan: 3, class: 'reach' }, cell)) });
      }
      return winboxSeen.get(d.id).tr;
    });
    winboxLines.replaceChildren(...(lines.length ? lines : [h('tr', null, h('td', { class: 'name' }, blank()), h('td', null, blank()), h('td', { colSpan: 3, class: 'muted' }, 'Tick a router at the top'))]));
  });

  // Why something is unknown, for each router.
  const problems = h('div', { class: 'stack', id: 'unread', hidden: true });
  painters.push((list) => {
    const lines = list.map((d) => [d, now.get(d.id)]).filter(([, v]) => v?.error || v?.failed?.length);
    problems.hidden = !lines.length;
    problems.replaceChildren(...lines.map(([d, v]) => banner('warn', h('strong', null, `${fullName(d)}: `),
      v.error ? [v.error, v.hint].filter(Boolean).join('. ') : `Could not be read: ${v.failed.map(([what, why]) => `${what} (${why})`).join(', ')}`,
      ' ', button('Try again', 'restart', () => { const again = loadNow([d]); paintNow(); return again; }, 'small'))));
  });

  const reset = button('Original', null, () => { source.value = saved.script; source.dispatchEvent(new Event('input')); }, 'small');
  reset.title = 'Puts the original script back into the box';
  const wordy = (text, what, cls) => { const b = button(text, 'send', () => pushes(what), cls); buttons.push(b); return b; };
  const count = h('strong');
  const paint = () => {
    const list = picked();
    count.textContent = `${list.length} ticked`;
    for (const b of buttons) b.disabled = !state.full || !list.length;
    paintNow();
    loadNow(list.filter((d) => !now.has(d.id)));
  };
  const boxes = devices.map((d) => h('label', { class: 'tick' }, h('input', { type: 'checkbox', checked: picked().includes(d), disabled: chosen() === d.id,
    onchange: (e) => { state.picked[e.target.checked ? 'add' : 'delete'](d.id); paint(); } }), routerName(d)));
  view.replaceChildren(
    h('section', { class: 'card part', id: 'which' }, h('div', { class: 'bar' }, h('h2', null, 'Push to'), h('span', { class: 'muted' }, 'Tick the routers to change'), h('div', { class: 'grow' }), count, tickAll('#push-to input')), h('div', { class: 'ticks', id: 'push-to' }, boxes)),
    problems,
    h('div', { class: 'blocks' },
      h('div', { class: 'column' },
        block('IP services', 'IP > Services', ['Name', 'Status', ['']], services,
          h('p', { class: 'muted' }, 'The service this page uses on a router is never turned off. api-ssl and www-ssl get a certificate if they have none. reverse-proxy uses port 443 like www-ssl, so only one of them can be on, unless you change a port.')),
        winboxBlock,
        block('RoMON', 'Tools > RoMON', ['Name', 'Status', ['']], switchLine('RoMON', 'romon', (v) => v.romon, { cells: about('Reach routers through other routers with WinBox') })),
        block('TCP SynCookies', 'IP > Settings', ['Name', 'Status', ['']], switchLine('SynCookies', 'syncookies', (v) => v.syncookies, { title: 'TCP SynCookies', cells: about('Protect the router itself against SYN floods') }))),
      h('div', { class: 'column' },
        block('NTP client', 'System > NTP Client', ['Name', 'Status', 'Server 1', 'Server 2'],
          h('tr', null, h('td', { class: 'name' }, 'NTP client'), ntpStatus, ntp.map((x) => h('td', null, x)), h('td', { class: 'do' }, h('div', null, push('Reset drift', ['drift'], 'restart'), push('Push NTP client', ['ntp'])))), ntpNow),
        block('Logging', 'System > Logging', ['Name', 'Status', 'Lines kept', ''],
          h('tr', null, h('td', { class: 'name' }, 'Memory log'), logStatus, h('td', null, kept), h('td'), h('td', { class: 'do' }, h('div', null, push('Push Logging', ['logging']))))),
        block('Block DNS from the internet', 'IP > Firewall', ['Name', 'Status', ['']],
          h('tr', null, h('td', { class: 'name' }, 'DNS from WAN'), dnsStatus, about('On when a firewall rule drops UDP port 53, from any interface'), h('td', { class: 'do' }, h('div', null, push('Push Block DNS', ['dns']))))),
        block('Cloud', 'IP > Cloud', ['Name', 'Status', 'Update interval', 'DNS name'], switchLine('Cloud DDNS', 'cloud', (v) => v.cloud && v.cloud.on, { title: 'Cloud', more: () => ({ interval: interval.value.trim() }), cells: [h('td', null, interval), cloudName] })),
        block('LEDs', 'System > LEDs', ['Name', 'Status', ['']], switchLine('All LEDs', 'leds', (v) => v.leds, { title: 'all LEDs', cells: about('Disable turns them off at once. Some models keep a few on') })),
        identityBlock)),
    h('section', { class: 'card part titled' }, h('div', { class: 'bar block-title' }, h('h2', null, 'SI address list'), h('span', { class: 'muted' }, 'System > Scripts and Scheduler'), h('div', { class: 'grow' }), reset, wordy('Push', ['script'], 'small')),
      h('p', { class: 'muted' }, 'Fills the firewall list si_ipv4 every 7 days at 03:00.'), script.el),
    h('div', { class: 'bar' }, h('span', { class: 'muted' }, 'Push all: NTP client, Logging and SI address list'), h('div', { class: 'grow' }), wordy('Push all', ['ntp', 'logging', 'script'], 'primary')), box);
  if (!state.full) view.prepend(banner('note', 'Your user has the group read, so nothing can be changed here. Tick a router to see its settings.'));
  paint();
  if (!state.full) {
    for (const x of view.querySelectorAll('input, select, textarea, button')) if (!x.closest('#which, #unread')) x.disabled = true;
  }
}

// ---- certificate and port of this webpage ----

const fullTime = (seconds) => new Date(seconds * 1000).toLocaleString();
const daysLeft = (seconds) => Math.max(0, Math.floor((seconds - Date.now() / 1000) / 86400));

async function siteView(view, mine) {
  let now = await api('GET', 'site');
  if (mine !== visit) return;
  const radio = (name, value, title, text, picked) => {
    const input = h('input', { type: 'radio', name, value, checked: picked });
    input.addEventListener('change', () => paint());
    return h('label', { class: 'choice' }, input, h('span', null, h('strong', null, title), h('small', null, text)));
  };
  const value = (name) => form.querySelector(`input[name=${name}]:checked`)?.value;
  const c = {
    domain: control({ label: 'DNS name', help: 'The name you type in the browser, for example routers.example.com' }, now.domain),
    port: control({ label: 'HTTPS port', help: 'The page answers here, also on the LAN. Usually 8480' }, String(now.port)),
    httpPort: control({ label: 'Port on this server for the check', help: 'Usually 80. From the internet it is always port 80, so forward port 80 of the router to this port' }, String(now.http_port)),
    token: control({ label: 'Cloudflare API token', help: now.token ? 'Empty uses the saved one' : 'With the permission Zone > DNS > Edit for this domain. Saved encrypted on this server' }, ''),
  };
  const secret = c.token.el.querySelector('input');
  secret.type = 'password';
  secret.autocomplete = 'off';
  const file = (label, help) => {
    const input = h('input', { type: 'file', accept: '.pem,.crt,.cer,.key', id: `f${nextId++}` });
    return { el: h('div', { class: 'field' }, h('label', { htmlFor: input.id }, label), input, h('small', null, help)), read: async () => (input.files[0] ? input.files[0].text() : '') };
  };
  const certFile = file('Certificate (PEM)', 'With the whole chain, often called fullchain.pem');
  const chainFile = file('Intermediate certificates (PEM), optional', 'Only if your provider gave them as a separate file, often called ca-bundle.crt or chain.pem');
  const keyFile = file('Private key (PEM)', 'Not encrypted, often called privkey.pem');
  const staging = h('input', { type: 'checkbox', checked: now.staging });
  const terms = h('input', { type: 'checkbox', id: 'terms', checked: now.mode === 'letsencrypt' });

  const names = h('div', { class: 'fields' }, c.domain.el, c.port.el);
  const uploadBox = h('div', { class: 'fields' }, certFile.el, keyFile.el, chainFile.el);
  const httpBox = h('div', { class: 'stack' }, h('div', { class: 'fields' }, c.httpPort.el),
    banner('note', 'This server opens the port only while a certificate is being ordered, usually for less than a minute. The automatic renewal needs it too, about every two months. So leave port 80 forwarded in the router. Between the checks nothing answers there.'));
  const dnsBox = h('div', { class: 'stack' }, h('div', { class: 'fields' }, c.token.el), h('p', { class: 'muted' }, 'No port has to be open. A temporary TXT record is made at Cloudflare and deleted afterwards.'));
  const acmeBox = h('div', { class: 'stack sub' },
    h('div', { class: 'choices', role: 'radiogroup', 'aria-label': 'How Let\'s Encrypt checks the name' },
      radio('check', 'http', 'HTTP check, port 80', 'Port 80 must reach this server from the internet during the check', now.check === 'http'),
      radio('check', 'dns', 'DNS check via Cloudflare', 'No open port needed. The domain must be at Cloudflare', now.check === 'dns')),
    httpBox, dnsBox,
    h('label', { class: 'tick' }, staging, 'Use the test system of Let\'s Encrypt (browsers do not trust its certificates)'),
    h('label', { class: 'tick' }, terms, h('span', null, 'I accept the ', h('a', { href: 'https://letsencrypt.org/repository/', target: '_blank', rel: 'noreferrer' }, 'terms of Let\'s Encrypt'))));
  const form = h('div', { class: 'stack' },
    h('div', { class: 'choices', role: 'radiogroup', 'aria-label': 'Certificate' },
      radio('mode', 'plain', 'Only the server\'s own certificate', 'Browsers show a warning once', now.mode === 'plain'),
      radio('mode', 'letsencrypt', 'Let\'s Encrypt', 'Free, trusted by browsers, renewed automatically', now.mode === 'letsencrypt'),
      radio('mode', 'upload', 'Upload your own certificate', 'Certificate and key files from your company or another provider', now.mode === 'upload')),
    names, uploadBox, acmeBox);
  const state_ = h('div', { class: 'stack', id: 'site-state' });
  const problem = h('div');

  const paint = () => {
    const mode = value('mode');
    c.domain.el.hidden = mode === 'plain';
    uploadBox.hidden = mode !== 'upload';
    acmeBox.hidden = mode !== 'letsencrypt';
    httpBox.hidden = value('check') !== 'http';
    dnsBox.hidden = value('check') !== 'dns';
    save.lastChild.textContent = mode === 'letsencrypt' ? 'Save and get certificate' : mode === 'upload' ? 'Upload and use this certificate' : 'Save';
  };
  const show = () => {
    const x = now.cert;
    const address = now.domain && now.mode !== 'plain' ? `https://${now.domain}${now.port === 443 ? '' : `:${now.port}`}` : null;
    const line = (k, ...v) => [h('dt', null, k), h('dd', null, v)];
    state_.replaceChildren(...[
      h('dl', { class: 'left' },
        address && line('Address', h('a', { href: address }, address)),
        line('Answers on port', now.ports.join(' and ')),
        x ? [line('Certificate', `${x.domain}, issued by ${x.issuer}`, x.staging && [' ', badge('test system', 'warn')]),
          line('Expires', `${fullTime(x.until)}, in ${daysLeft(x.until)} days`), x.renew && line('Next renewal', `about ${new Date(x.renew * 1000).toLocaleDateString()}, automatic`),
          line('Fingerprint', h('span', { class: 'mono' }, x.fingerprint))] : line('Certificate', 'the server\'s own')),
      now.step && banner('note', h('strong', null, 'Getting the certificate: '), now.step, '…'),
      now.error && banner('', h('strong', null, 'No new certificate. '), now.error, x && h('p', null, 'The certificate from before stays in use.')),
      now.ports.length > 1 && banner('note', `The page answers on ports ${now.ports.join(' and ')}. After the next restart of the service only ${now.port} is left. Change your port forwarding and firewall to it first.`),
    ].flat().filter(Boolean));
    again.hidden = now.mode !== 'letsencrypt';
    save.disabled = again.disabled = !!now.step;
  };
  const follow = async () => {
    const before = now.step;
    now = await api('GET', 'site');
    if (mine !== visit) return;
    if (before && !now.step) {
      if (!now.error) toast('The new certificate is in use.');
      refreshWarning();
    }
    show();
  };
  const act = (btn, work) => busy(btn, async () => {
    problem.replaceChildren();
    try {
      now = await work();
      secret.value = '';
      show();
    } catch (e) {
      problem.replaceChildren(errorBanner(e));
    }
  }).then(show);
  const save = button('Save', 'check', () => act(save, async () => {
    const v = await api('POST', 'site', {
      mode: value('mode'), domain: c.domain.read(), port: Number(c.port.read()), check: value('check'), http_port: Number(c.httpPort.read()),
      staging: staging.checked, terms: terms.checked, token: secret.value, cert: [await certFile.read(), await chainFile.read()].filter(Boolean).join('\n'), key: await keyFile.read(),
    });
    toast('Saved.');
    refreshWarning();
    return v;
  }), 'primary');
  const again = button('Get a new certificate now', 'reload', () => dialog('Get a new certificate now?', (body, foot, close) => {
    body.append(h('p', null, 'Normally this is not needed, because the renewal is automatic. Let\'s Encrypt gives at most 5 certificates a week for the same name.'),
      now.check === 'http' && h('p', null, 'Port 80 must be forwarded to this server now.') || '');
    foot.append(button('Cancel', null, close), button('Get certificate', 'check', () => { close(); act(again, () => api('POST', 'site/order')); }, 'primary'));
  }));

  view.replaceChildren(
    h('section', { class: 'card part' }, h('h2', null, 'In use now'), state_),
    h('section', { class: 'card part' }, h('h2', null, 'Certificate and port'),
      h('p', { class: 'muted' }, 'The chosen certificate is used for the DNS name. The IP address keeps the server\'s own certificate, so you can always get in on the LAN.'),
      form, problem, h('div', { class: 'bar' }, h('div', { class: 'grow' }), again, save)));
  paint();
  show();
  repeat(2000, async () => { if (now.step) await follow(); });
}

/** A certificate that expires soon is shown above every section. */
function paintWarning(text) {
  $('cert-warning').hidden = !text;
  $('cert-warning').replaceChildren(...(text ? [banner('warn', `${text}. `, h('a', { href: '#/site' }, 'Open the certificate settings'))] : []));
}
const refreshWarning = () => api('GET', 'info').then((i) => paintWarning(i['cert-warning'])).catch(() => {});

// ---- users of this webpage ----

const GROUPS = { full: ['Full', 'Change the routers ticked below: settings, updates, backups, downloads'], read: ['Read', 'See and reload the routers ticked below, change nothing. No downloads of files and backups, no WiFi passphrases'] };
const ADMIN_TEXT = 'Webpage settings: all routers, also new ones, and the sections of This webpage: users, certificate, export and import, OS Update and program updates';

/** Ticks for routers, grouped by client and location. `chosen`: ids, or null for all. */
function routerPicker(chosen, title = 'Routers this user may use ') {
  const boxes = new Map();
  const count = h('span', { class: 'muted' });
  const parts = [];
  const sync = () => {
    for (const { box, ids } of parts) {
      const on = ids.filter((id) => boxes.get(id).checked).length;
      box.checked = on === ids.length;
      box.indeterminate = on > 0 && on < ids.length;
    }
    const on = [...boxes.values()].filter((b) => b.checked).length;
    count.textContent = `${on} of ${boxes.size} routers ticked`;
  };
  const group = (ids, label, cls) => {
    const box = h('input', { type: 'checkbox', onchange: () => { ids.forEach((id) => { boxes.get(id).checked = box.checked; }); sync(); } });
    parts.push({ box, ids });
    return h('label', { class: cls }, box, label);
  };
  for (const d of state.devices) boxes.set(d.id, h('input', { type: 'checkbox', value: d.id, checked: !chosen || chosen.includes(d.id), onchange: sync }));
  const clients = state.clients.map((c) => {
    const own = state.devices.filter((d) => d.client === c.id);
    if (!own.length) return '';
    const places = [...new Set(own.map((d) => d.location))].sort((a, b) => a.localeCompare(b));
    return h('div', { class: 'pick-client' }, group(own.map((d) => d.id), h('strong', null, c.name), 'pick-head'),
      places.map((p) => {
        const here = own.filter((d) => d.location === p);
        return h('div', { class: 'pick-place' }, group(here.map((d) => d.id), p || 'No location', 'pick-head'),
          h('div', { class: 'pick-routers' }, here.map((d) => h('label', null, boxes.get(d.id), d.name))));
      }));
  });
  const el = h('fieldset', { class: 'picker' }, h('legend', null, title, count),
    state.devices.length ? clients : h('p', { class: 'muted' }, 'There are no routers yet.'));
  sync();
  return { el, read: () => [...boxes].filter(([, b]) => b.checked).map(([id]) => id) };
}

async function usersView(view, mine) {
  let now = await api('GET', 'users');
  if (mine !== visit) return;
  const list = h('tbody');
  const secret = (label, help) => {
    const c = control({ label, help }, '');
    const input = c.el.querySelector('input');
    input.type = 'password';
    input.autocomplete = 'new-password';
    return { el: c.el, read: () => input.value };
  };
  const groupChoice = (name, value) => {
    const el = h('div', { class: 'choices', role: 'radiogroup', 'aria-label': 'Group' }, Object.entries(GROUPS).map(([k, [title, text]]) =>
      h('label', { class: 'choice' }, h('input', { type: 'radio', name, value: k, checked: k === value }), h('span', null, h('strong', null, title), h('small', null, text)))));
    return { el, read: () => el.querySelector('input:checked')?.value ?? '' };
  };
  /** A form in a dialog. `read` gives what is sent, or throws { error }. */
  const form = (title, verb, kids, path, read, said, danger) => dialog(title, (body, foot, close) => {
    const problem = h('div');
    const go = button(verb, 'check', () => busy(go, async () => {
      problem.replaceChildren();
      try {
        now = await api('POST', `users/${path}`, read());
        close();
        toast(said);
        show();
        log.load();
      } catch (e) { problem.replaceChildren(errorBanner(e)); }
    }), danger ? 'danger' : 'primary');
    body.append(...kids, problem);
    foot.append(button('Cancel', null, close), go);
  });
  const twice = (a, b) => { if (a.read() !== b.read()) throw { error: 'The two passwords are not the same' }; return a.read(); };
  /** Group, webpage settings and routers. The routers are hidden while the webpage settings are ticked. */
  const rights = (prefix, u) => {
    const group = groupChoice(`${prefix}-group`, u?.group ?? 'read');
    const admin = h('input', { type: 'checkbox', class: 'switch', id: `${prefix}-admin`, checked: !!u?.admin });
    const adminField = h('div', { class: 'field check' }, admin, h('label', { for: `${prefix}-admin` }, ADMIN_TEXT));
    const picker = routerPicker(u ? u.routers : []);
    const none = banner('note', 'No router is ticked: this user can log in, but sees no router until you tick some.');
    const sync = () => {
      const full = group.read() === 'full';
      adminField.hidden = !full;
      if (!full) admin.checked = false;
      picker.el.hidden = admin.checked;
      none.hidden = admin.checked || picker.read().length > 0;
    };
    group.el.addEventListener('change', sync);
    admin.addEventListener('change', sync);
    picker.el.addEventListener('change', sync);
    sync();
    return { el: [group.el, adminField, picker.el, none], read: () => ({ group: group.read(), admin: admin.checked, routers: picker.read() }) };
  };
  const add = () => {
    const name = control({ label: 'Username', required: true }, '');
    const p1 = secret('Password', 'At least 12 characters');
    const p2 = secret('The same password again');
    const r = rights('new', null);
    form('Add a webpage user', 'Add user', [h('div', { class: 'fields' }, name.el, h('span'), p1.el, p2.el), ...r.el], 'add',
      () => ({ user: name.read(), password: twice(p1, p2), ...r.read() }), 'User added');
  };
  const password = (u) => {
    const p1 = secret('New password', 'At least 12 characters');
    const p2 = secret('The same password again');
    form(`New password for ${u.user}`, 'Set password', [h('div', { class: 'fields' }, p1.el, p2.el), banner('note', u.you ? 'You are logged out, and log in again with the new password.' : `${u.user} is logged out, and needs the new password.`)], 'change',
      () => { const v = twice(p1, p2); if (!v) throw { error: 'Enter the new password' }; return { user: u.user, password: v }; }, 'Password changed');
  };
  const group = (u) => {
    const r = rights('edit', u);
    form(`Rights of ${u.user}`, 'Save', [...r.el, banner('note', `${u.user} is logged out and can log in again at once.`)], 'change', () => ({ user: u.user, ...r.read() }), 'Rights changed');
  };
  const routersOf = (u) => {
    if (u.admin) return h('span', null, 'all, ', badge('webpage settings', 'accent'));
    if (!u.routers) return 'all';
    const names = u.routers.map(deviceName);
    return h('span', { title: names.join(', ') }, u.routers.length ? `${u.routers.length} of ${state.devices.length}: ${names.slice(0, 3).join(', ')}${names.length > 3 ? ', …' : ''}` : 'none');
  };
  const remove = (u) => form(`Remove ${u.user}?`, 'Remove user', [h('p', null, h('strong', null, u.user), ' is logged out at once and can no longer open this webpage. Nothing changes on the routers.')], 'remove',
    () => ({ user: u.user }), 'User removed', true);
  const show = () => list.replaceChildren(...now.users.map((u) => h('tr', null,
    h('td', null, h('strong', null, u.user), u.you && [' ', badge('you', 'accent')], u.main && [' ', badge('main login')]),
    h('td', { class: 'tight' }, badge(GROUPS[u.group][0], u.group === 'full' ? 'warn' : 'good')),
    h('td', null, routersOf(u)),
    h('td', { class: 'tools' }, button('Password', 'lock', () => password(u), 'small'), ' ',
      button('Log', 'list', () => log.of(u.user), 'small'), ' ',
      !u.main && !u.you && [button('Rights', 'users', () => group(u), 'small'), ' ', iconButton(`Remove ${u.user}`, 'trash', () => remove(u), 'del')]))));
  const log = userLog(mine);
  show();
  repeat(10000, log.load);
  view.replaceChildren(
    h('div', { class: 'bar' }, h('span', { class: 'muted' }, 'These users can log in to this webpage. They are not users of your routers.'), h('div', { class: 'grow' }), button('Add user', 'plus', add, 'primary')),
    h('div', { class: 'card scroll' }, h('table', { id: 'users', class: 'tint' }, h('thead', null, h('tr', null, ['Username', 'Group', 'Routers', ''].map((x) => h('th', null, x)))), list)),
    log.el,
    h('div', { class: 'card part' }, h('dl', { class: 'left' }, Object.values(GROUPS).map(([k, v]) => [h('dt', null, k), h('dd', null, v)]),
      h('dt', null, 'Webpage settings'), h('dd', null, `${ADMIN_TEXT}. Only for the group full`),
      h('dt', null, 'New user'), h('dd', null, 'Gets no router by itself: tick the routers when you add the user. A router that a user without the webpage settings adds is given to that user'),
      h('dt', null, 'Main login'), h('dd', null, 'Set on the server with ', h('span', { class: 'mono' }, 'sudo -u mt-web mt-web set-login'), '. It always has everything and cannot be removed, so you can always get in'))));
  return log.load();
}

const USER_LOG = { '': 'Everything', login: 'Logins and logouts', users: 'Users and rights', routers: 'Changes on routers', webpage: 'Settings of this webpage' };

/** What a user did, in words. */
function userDid(e) {
  if (e.action === 'login') return e.result === 'ok' ? 'logged in' : 'login refused';
  if (e.action === 'logout') return 'logged out';
  return logAction(e);
}

/** The section "Log of the users": who logged in and out, and what each user changed, day by day. */
function userLog(mine) {
  const body = h('tbody');
  const count = h('span', { class: 'muted' });
  const problem = h('div');
  const who = h('select', { id: 'user-log-who' }, h('option', { value: '' }, 'All users'));
  const kind = h('select', { id: 'user-log-kind' }, Object.entries(USER_LOG).map(([k, v]) => h('option', { value: k }, v)));
  const from = h('input', { type: 'date', id: 'user-log-from' });
  const to = h('input', { type: 'date', id: 'user-log-to' });
  /** The start of a chosen day on this computer, `days` later, as the UTC time of the log. */
  const day = (input, days) => {
    const [y, m, d] = input.value.split('-').map(Number);
    return y ? `${new Date(y, m - 1, d + days).toISOString().slice(0, 19)}Z` : '';
  };
  let asked = 0;
  let shown = '';
  const load = async () => {
    const me = ++asked;
    try {
      const v = await api('GET', `users/log?${new URLSearchParams({ user: who.value, kind: kind.value, from: day(from, 0), to: day(to, 1) })}`);
      if (mine !== visit || me !== asked) return;
      problem.replaceChildren();
      const text = JSON.stringify(v);
      if (text === shown) return;
      shown = text;
      const names = [...new Set([...v.names, who.value])].filter(Boolean).sort((a, b) => a.localeCompare(b));
      const chosen = who.value;
      who.replaceChildren(h('option', { value: '' }, 'All users'), ...names.map((n) => h('option', { value: n }, n)));
      who.value = chosen;
      count.textContent = v.count > v.lines.length ? `newest ${v.lines.length} of ${v.count}, choose days to see older ones` : `${v.count} ${v.count === 1 ? 'entry' : 'entries'}`;
      let last = '';
      body.replaceChildren(...v.lines.flatMap((e) => {
        const [date, time] = localTime(e.time).split(' ');
        const head = date !== last && h('tr', { class: 'day' }, h('th', { colSpan: 6, scope: 'rowgroup' }, new Date(e.time).toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })));
        last = date;
        return [head, h('tr', null, h('td', { class: 'tight' }, time), h('td', null, e.user ? h('strong', null, e.user) : h('span', { class: 'muted' }, e.action === 'login' ? 'unknown' : 'server')),
          h('td', null, userDid(e)), h('td', null, [e.client, e.device].filter(Boolean).join(' / ')), h('td', null, logDetails(e)),
          h('td', null, e.result === 'ok' ? badge('ok', 'good', 'check') : h('span', { class: 'bad-text' }, e.result)))].filter(Boolean);
      }));
      if (!v.lines.length) body.append(h('tr', null, h('td', { class: 'empty', colSpan: 6 }, 'Nothing found')));
    } catch (e) {
      if (mine === visit) problem.replaceChildren(errorBanner(e));
    }
  };
  for (const x of [who, kind, from, to]) x.addEventListener('change', load);
  const pick = (label, input) => h('label', { class: 'pick', htmlFor: input.id }, label, input);
  const el = h('section', { class: 'card part', id: 'user-log' },
    h('div', { class: 'bar' }, h('h2', null, 'Log of the users'), count, h('div', { class: 'grow' }),
      pick('User', who), pick('Show', kind), pick('From', from), pick('To', to),
      button('Show all', null, () => { for (const x of [who, kind, from, to]) x.value = ''; return load(); }, 'small')),
    problem,
    h('div', { class: 'scroll' }, h('table', { class: 'log tint' }, h('thead', null, h('tr', null, ['Time', 'User', 'What', 'Router', 'Details', 'Result'].map((x) => h('th', null, x)))), body)),
    h('p', { class: 'muted' }, 'Times are in the time zone of this computer. These lines are part of the Log of this webpage, and the number of lines it keeps is chosen there.'));
  /** Only one user: what this user did, and what others did to this user. */
  const of = (name) => {
    if (![...who.options].some((o) => o.value === name)) who.append(h('option', { value: name }, name));
    who.value = name;
    el.scrollIntoView({ block: 'start' });
    return load();
  };
  return { el, load, of };
}

// ---- export and import of all routers ----

const cleanKey = (k) => k.toUpperCase().replace(/[^A-Z0-9]/g, '');

function download(text, name, type = 'application/json') {
  const a = h('a', { href: URL.createObjectURL(new Blob([text], { type })), download: name });
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 60000);
}

async function exportView(view, mine) {
  const n = state.devices.length;
  const exportDialog = () => dialog('Export all routers', async (body, foot, close) => {
    const problem = h('div');
    let key;
    try { key = (await api('POST', 'export')).key; } catch (e) { body.append(errorBanner(e)); return; }
    const again = control({ label: 'Type the export key again', required: true, help: 'So you know you have it. Small letters, spaces and dashes do not matter' }, '');
    again.el.querySelector('input').id = 'export-again';
    body.append(
      h('p', null, 'This is the key of the file. It is made now and is not saved anywhere: without it, nobody can open the file, also you.'),
      h('div', { class: 'export-key' }, h('span', { class: 'mono', id: 'export-key' }, key), iconButton('Copy the key', 'copy', async () => { await navigator.clipboard?.writeText(key).catch(() => {}); toast('Key copied'); })),
      banner('warn', 'Write it down, or keep it in your password manager. Keep it apart from the file.'),
      again.el, problem);
    const go = button('Export and download', 'get', () => busy(go, async () => {
      problem.replaceChildren();
      if (cleanKey(again.read()) !== cleanKey(key)) return problem.replaceChildren(banner('', 'The typed key is not the same. Look at it again.'));
      try {
        const v = await api('POST', 'export', { key });
        download(v.file, v.name);
        close();
        toast(`Exported ${v.routers} routers to ${v.name}`);
      } catch (e) { problem.replaceChildren(errorBanner(e)); }
    }), 'primary');
    foot.append(button('Cancel', null, close), go);
  });

  const file = h('input', { type: 'file', id: 'import-file', hidden: true, accept: '.mtwo,.json,application/json', onchange: () => {
    const [f] = file.files;
    said.textContent = f ? `${f.name}, ${bytes(String(f.size))}` : 'No file chosen';
  } });
  const said = h('span', { class: 'muted', id: 'import-said' }, 'No file chosen');
  const key = control({ label: 'Export key', required: true, help: 'The key that was shown when the file was made, like ABCDE-FGHJK-MNPQR-STUVW-XYZ23' }, '');
  key.el.querySelector('input').id = 'import-key';
  key.el.querySelector('input').autocomplete = 'off';
  const mode = h('div', { class: 'choices', role: 'radiogroup', 'aria-label': 'How to import' }, [
    ['merge', 'Add and update', 'Routers of the file are added. A router that is here already (same address and port) gets the settings and password of the file. Other routers here stay.'],
    ['replace', 'Replace all', 'All routers and clients here are removed and replaced by the ones in the file, also the Basic settings and the hub.'],
  ].map(([k, title, text]) => h('label', { class: 'choice' }, h('input', { type: 'radio', name: 'import-mode', value: k, checked: k === 'merge' }), h('span', null, h('strong', null, title), h('small', null, text)))));
  const result = h('div', { class: 'stack' });
  const problem = h('div');
  const send = async (check) => {
    const f = file.files[0];
    if (!f) throw { error: 'Choose the export file first' };
    if (f.size > 3 * 1024 * 1024) throw { error: 'This file is too large for an export file' };
    return api('POST', 'import', { file: await f.text(), key: key.read(), mode: mode.querySelector('input:checked').value, check });
  };
  const checkButton = button('Check the file', 'check', () => busy(checkButton, async () => {
    problem.replaceChildren();
    result.replaceChildren();
    try {
      const v = await send(true);
      const replace = mode.querySelector('input:checked').value === 'replace';
      const go = button(`Import ${v.routers.length} routers`, 'down', () => busy(go, async () => {
        try {
          await send(false);
          result.replaceChildren(banner('note', h('strong', null, 'Imported. '), 'Every router is asked again with the imported settings.'));
          toast('Imported');
          await refreshDevices();
          fillDevices();
        } catch (e) { problem.replaceChildren(errorBanner(e)); }
      }), replace ? 'danger' : 'primary');
      result.replaceChildren(
        h('p', null, `Made ${v.made ?? '?'} by ${v.program ?? '?'}. The key is right.`),
        h('div', { class: 'card scroll' }, h('table', { id: 'import-list' }, h('thead', null, h('tr', null, ['Router', 'Client', 'Location', 'Address', 'Here'].map((x) => h('th', null, x)))),
          h('tbody', null, v.routers.map((r) => h('tr', null, h('td', null, h('strong', null, r.name)), h('td', null, r.client), h('td', null, r.location), h('td', { class: 'mono' }, `${r.host}:${r.port}`),
            h('td', null, r.replaces === 'new' ? badge('new', 'good') : badge(`replaces ${r.replaces}`, 'warn'))))))),
        ...(v.removed.length ? [banner('warn', h('strong', null, 'Removed from this page: '), v.removed.join(', '))] : []),
        h('div', { class: 'bar' }, h('div', { class: 'grow' }), go));
    } catch (e) { problem.replaceChildren(errorBanner(e)); }
  }));
  view.replaceChildren(
    h('section', { class: 'card part' }, h('h2', null, 'Export'),
      h('p', null, `One file with all ${n} routers of ${state.clients.length} clients: names, clients, locations, connection labels, addresses, ports, protocols, usernames, `,
        h('strong', null, 'passwords'), ', accepted certificates, the hub and the Basic settings.'),
      h('p', { class: 'muted' }, 'The file is encrypted (Argon2id and ChaCha20-Poly1305) with a key that the page makes and shows before the download. Not in the file: webpage users, the log and the router backups.'),
      h('div', { class: 'bar' }, h('div', { class: 'grow' }), button('Export all routers', 'get', exportDialog, 'primary'))),
    h('section', { class: 'card part' }, h('h2', null, 'Import'),
      h('p', null, 'Reads a file made with Export, here or on another server. First it only shows what would change.'),
      h('div', { class: 'fields' }, h('div', { class: 'field' }, h('span', { class: 'label' }, 'Export file (.mtwo)'), h('div', { class: 'line pick-file' }, button('Choose file', 'folder', () => file.click()), file, said)), key.el), mode, problem,
      h('div', { class: 'bar' }, h('div', { class: 'grow' }), checkButton), result));
}

// ---- OS Update of the server ----

const bigTime = (s) => (s >= 86400 ? `${Math.floor(s / 86400)} days ${Math.floor((s % 86400) / 3600)} h` : `${Math.floor(s / 3600)} h ${Math.floor((s % 3600) / 60)} min`);

async function osView(view, mine) {
  let now = await api('GET', 'os');
  if (mine !== visit) return;
  const facts = h('dl', { class: 'left' });
  const output = h('pre', { class: 'output', id: 'os-output', tabindex: 0 });
  const head = h('div', { class: 'bar' });
  const problem = h('div');
  const power = h('div');
  const buttons = new Map();
  const byKey = Object.fromEntries(now.commands.map((c) => [c.key, c]));
  const NOTES = {
    upgrade: 'Installs newer versions of the installed packages. Keeps your own changes in settings files.',
    'full-upgrade': 'Like Install updates, but may also install new packages or remove old ones, for example a new kernel.',
    autoremove: 'Removes packages that were installed as a need of others and are no longer needed, like old kernels.',
    clean: 'Frees disk space. Packages are downloaded again when needed.',
    'release-upgrade': 'Installs the next Ubuntu release, for example 26.10 to 27.04. Takes 20 to 60 minutes and restarts the server.',
    reboot: 'The webpage is gone for about a minute.',
    shutdown: 'Only somebody at the server can switch it on again.',
  };
  const run = (c) => dialog(c.title, (body, foot, close) => {
    const why = h('div');
    const typed = c.confirm && control({ label: `Type the name of the server, ${now.facts.host}, to confirm`, required: true }, '');
    if (typed) typed.el.querySelector('input').id = 'os-confirm';
    body.append(h('p', null, 'Runs on the server: ', h('span', { class: 'mono' }, c.shown)), NOTES[c.key] ? h('p', null, NOTES[c.key]) : '',
      c.key === 'release-upgrade' ? banner('warn', h('strong', null, 'Make a backup of the server first. '), 'It runs without questions and keeps your settings files. If it stops halfway, the server may not start again, and only SSH or a screen at the server can help. If you can, run it over SSH instead: sudo do-release-upgrade') : '',
      typed ? typed.el : '', why);
    const go = button(c.title, c.confirm ? 'power' : 'play', () => busy(go, async () => {
      try {
        now = await api('POST', 'os', { command: c.key, confirm: typed ? typed.read() : '' });
        close();
        show();
        output.focus();
      } catch (e) { why.replaceChildren(errorBanner(e)); }
    }), c.confirm ? 'danger' : 'primary');
    foot.append(button('Cancel', null, close), go);
  });
  const quick = (c) => busy(buttons.get(c.key), async () => {
    problem.replaceChildren();
    try { now = await api('POST', 'os', { command: c.key }); show(); } catch (e) { problem.replaceChildren(errorBanner(e)); }
  });
  const item = (key, ask, cls = '') => {
    const c = byKey[key];
    const b = button(c.title, key === 'reboot' ? 'reload' : key === 'shutdown' ? 'power' : ask ? 'play' : 'reload', () => (ask ? run(c) : quick(c)), cls);
    buttons.set(key, b);
    return h('div', { class: 'os-command' }, b, h('span', { class: 'mono muted' }, c.shown));
  };
  const show = () => {
    if (mine !== visit) return;
    const f = now.facts ?? {};
    facts.replaceChildren(...[
      ['System', f.name ?? 'unknown'], ['Kernel', f.kernel], ['Server name', f.host], ['Running for', f.uptime != null && bigTime(f.uptime)],
      ['Free disk space', f.disk && `${bytes(String(f.disk[0]))} of ${bytes(String(f.disk[1]))}`],
      ['Restart needed', f.reboot ? h('span', null, badge('yes', 'warn', 'alert'), ' ', h('span', { class: 'muted' }, f['reboot-packages'].join(', '))) : 'no'],
    ].filter(([, v]) => v).flatMap(([k, v]) => [h('dt', null, k), h('dd', null, v)]));
    const l = now.last;
    const running = now.pending || l?.state === 'running';
    for (const b of buttons.values()) b.disabled = running || !now.available;
    head.replaceChildren(h('h2', null, 'Output'), l?.shown ? h('span', { class: 'mono' }, l.shown) : '', h('div', { class: 'grow' }),
      now.pending ? badge('starting…', 'accent') : !l ? '' : l.state === 'running' ? badge('running…', 'accent') : l.state === 'ok' ? badge('done', 'good', 'check')
        : l.state === 'unknown' ? badge('result unknown', 'bad', 'alert') : badge(`failed (exit code ${l.exit})`, 'bad', 'close'),
      l?.started ? h('span', { class: 'muted' }, when(l.started)) : '');
    power.replaceChildren(...(['reboot', 'shutdown'].includes(l?.command) && !now.demo && Date.now() / 1000 - l.started < 600
      ? [banner('note', l.command === 'reboot' ? 'The server restarts. This webpage is back in about a minute: then press Reload.' : 'The server shuts down. Only somebody at the server can switch it on again.')] : []));
    const down = output.scrollTop + output.clientHeight >= output.scrollHeight - 30;
    output.textContent = l?.output || (now.pending ? 'Waiting for the server…' : 'Nothing was run yet.');
    if (down) output.scrollTop = output.scrollHeight;
  };
  view.replaceChildren(...[
    !now.available && banner('note', h('strong', null, 'Not available here. '), 'OS Update works on Ubuntu Server with the mt-web package, which installs its small helper (mt-web-os.path).'),
    now.demo && banner('note', 'This is the demo: the buttons only show how it looks. Nothing runs on this computer.'),
    h('section', { class: 'card part' }, h('h2', null, 'This server'), facts),
    h('section', { class: 'card part' }, h('h2', null, 'Packages'),
      h('p', { class: 'muted' }, 'Like typing the commands with sudo on the server. Start with Look for new packages.'),
      h('div', { class: 'os-commands' }, item('update'), item('upgradable'), item('upgrade', true, 'primary'), item('full-upgrade', true), item('autoremove', true), item('clean'))),
    h('section', { class: 'card part' }, h('h2', null, 'New Ubuntu release'),
      h('div', { class: 'os-commands' }, item('release-check'), item('release-upgrade', true, 'danger'))),
    h('section', { class: 'card part' }, h('h2', null, 'Power'),
      h('div', { class: 'os-commands' }, item('reboot', true, 'danger'), item('shutdown', true, 'danger'))),
    problem, power,
    h('section', { class: 'card part' }, head, output),
  ].filter(Boolean));
  show();
  output.scrollTop = output.scrollHeight;
  repeat(1500, async () => {
    if (!now.pending && now.last?.state !== 'running') return;
    now = await api('GET', 'os');
    show();
  });
}

// ---- automatic backups ----

const WEEKDAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];
const REPEATS = { day: ['Daily', 'day'], week: ['Weekly', 'week'], month: ['Monthly', 'month'], once: ['Only once', ''] };

/** A field with a label above it, for boxes that `control` does not have. */
const plainField = (label, input, help) => {
  input.id ||= `f${nextId++}`;
  return h('div', { class: 'field' }, h('label', { htmlFor: input.id }, label), input, help && h('small', null, help));
};
const numberBox = (value, min, max, name) => h('input', { type: 'number', value: String(value), min, max, step: 1, 'aria-label': name });

/** The form for a new timer, or for the timer `t`. */
function timerForm(t, now, done) {
  dialog(t ? `Change ${t.name}` : 'Add automatic backup', (body, foot, close) => {
    const name = control({ label: 'Name', required: true }, t?.name ?? '');
    const every = h('select', { class: 'timer-every' }, Object.entries(REPEATS).map(([k, [title]]) => h('option', { value: k }, title)));
    every.value = t?.every ?? 'day';
    const time = h('input', { type: 'time', value: t?.time ?? '03:00', required: true });
    const step = numberBox(t?.step ?? 1, 1, 30, 'Repeat every');
    const unit = h('span');
    const date = h('input', { type: 'date', value: t?.date ?? '', min: now.slice(0, 10) });
    const monthday = numberBox(t?.monthday ?? 1, 1, 31, 'Day of the month');
    const days = WEEKDAYS.map((d, i) => { const box = h('input', { type: 'checkbox', checked: (t?.days ?? [1]).includes(i + 1) }); return [box, h('label', { class: 'tick' }, box, d)]; });
    const stepField = h('div', { class: 'field' }, h('span', { class: 'label' }, 'Repeat every'), h('div', { class: 'with-unit' }, step, unit));
    const dateField = plainField('Date', date);
    const monthField = plainField('Day of the month', monthday, 'In a shorter month: its last day');
    const daysField = h('div', { class: 'field wide', role: 'group', 'aria-label': 'Days of the week' }, h('span', { class: 'label' }, 'Days of the week'), h('div', { class: 'ticks' }, days.map(([, el]) => el)));
    const keep = (kind, text, first) => {
      const n = t ? t[kind] : first;
      const on = h('input', { type: 'checkbox', checked: n > 0 });
      const count = numberBox(n || first, 1, 50, `Copies of .${kind} for each router`);
      const sync = () => { count.disabled = !on.checked; };
      on.addEventListener('change', sync);
      sync();
      return { el: h('div', { class: 'keep' }, h('label', { class: 'tick' }, on, h('strong', null, `.${kind}`), h('span', { class: 'muted' }, text)), h('span', { class: 'grow' }), h('span', null, 'keep the last'), count),
        read: () => (on.checked ? Number(count.value) || -1 : 0) };
    };
    const rsc = keep('rsc', 'readable export of the settings', 7);
    const backup = keep('backup', 'full copy for the same router', 7);
    const which = h('select', null, h('option', { value: 'all' }, 'All routers, also new ones'), h('option', { value: 'some' }, 'Only the ticked routers'));
    which.value = t?.routers ? 'some' : 'all';
    const picker = routerPicker(t?.routers ?? [], 'Routers to back up ');
    const problem = h('div');
    const sync = () => {
      const k = every.value;
      const n = Number(step.value);
      stepField.hidden = k === 'once';
      unit.textContent = `${REPEATS[k][1]}${n === 1 ? '' : 's'}`;
      step.max = k === 'day' ? 30 : 12;
      dateField.hidden = k !== 'once';
      monthField.hidden = k !== 'month';
      daysField.hidden = k !== 'week';
      picker.el.hidden = which.value === 'all';
    };
    for (const x of [every, step, which]) x.addEventListener('input', sync);
    sync();
    body.append(
      h('div', { class: 'fields' }, name.el, plainField('Repeat', every), plainField('Time of the day', time, `Time of the server, now ${now.slice(11)}`), stepField, dateField, monthField, daysField),
      h('div', { class: 'field' }, h('span', { class: 'label' }, 'Files and copies for each router'), rsc.el, backup.el,
        h('small', null, 'When a new copy has arrived, older ones of this automatic backup are deleted on the server. Backups made by hand or before an update always stay.')),
      plainField('Routers', which), picker.el, problem);
    const go = button('Save', 'check', () => busy(go, async () => {
      problem.replaceChildren();
      const k = every.value;
      const form = { name: name.read(), on: t?.on ?? true, every: k, time: time.value.slice(0, 5), rsc: rsc.read(), backup: backup.read() };
      if (k === 'once') { form.date = date.value; form.on = true; } else form.step = Number(step.value);
      if (k === 'week') form.days = days.flatMap(([box], i) => (box.checked ? [i + 1] : []));
      if (k === 'month') form.monthday = Number(monthday.value);
      if (which.value === 'some') form.routers = picker.read();
      try {
        const v = await api(t ? 'PUT' : 'POST', t ? `timers/${t.id}` : 'timers', form);
        close();
        toast('Saved');
        done(v);
      } catch (e) { problem.replaceChildren(errorBanner(e)); }
    }), 'primary');
    foot.append(button('Cancel', null, close), go);
  });
}

async function timersView(view, mine) {
  const head = h('div', { class: 'bar' });
  const list = h('div', { class: 'timers' });
  let shown = '';
  let clock = '';
  const load = async () => show(await api('GET', 'timers'));
  const act = (btn, method, path, body) => busy(btn, async () => {
    try { show(await api(method, path, body)); } catch (e) { toast(e.error); }
  });
  const remove = (t) => dialog(`Remove ${t.name}?`, (body, foot, close) => {
    const problem = h('div');
    body.append(h('p', null, 'It makes no more backups.'), banner('note', `Its ${t.copies === 1 ? 'copy stays' : `${t.copies} copies stay`} on this server and ${t.copies === 1 ? 'is' : 'are'} no longer deleted by itself. Remove what you do not need under Updates and backups.`), problem);
    const go = button('Remove', 'trash', () => busy(go, async () => {
      try { const v = await api('DELETE', `timers/${t.id}`); close(); show(v); } catch (e) { problem.replaceChildren(errorBanner(e)); }
    }), 'danger');
    foot.append(button('Cancel', null, close), go);
  });
  const result = (t) => {
    const l = t.last;
    if (!l?.time) return 'none';
    const total = l.ok + l.failed.length;
    return h('div', { class: 'stack' }, h('div', null, l.error ? badge('not finished', 'bad', 'alert') : l.failed.length ? badge(`${l.failed.length} of ${total} failed`, 'bad', 'close') : l.end ? badge(`${l.ok} saved`, 'good', 'check') : badge('running…', 'accent'),
      ' ', h('span', { class: 'muted' }, when(l.time)), l.error ? h('div', null, l.error) : l.failed.length > 0 && h('div', { class: 'muted' }, 'The reason is in the Log below')));
  };
  const card = (t) => {
    const names = t.routers?.map((id) => deviceOf(id)).filter((d) => d.id);
    const line = (k, ...v) => [h('dt', null, k), h('dd', null, v)];
    const copies = [['.rsc', t.rsc], ['.backup', t.backup]].filter(([, n]) => n).map(([k, n]) => `last ${n} ${k}`).join(' and ');
    return h('section', { class: `card part timer ${t.on ? '' : 'paused'}`, 'data-id': t.id },
      h('div', { class: 'bar' }, h('input', { type: 'checkbox', class: 'switch', checked: t.on, 'aria-label': `${t.name} is on`, title: t.on ? 'Turn off' : 'Turn on', onchange: (e) => act(e.currentTarget, 'POST', `timers/${t.id}/switch`, { on: e.currentTarget.checked }).then(() => { shown = ''; return load(); }) }),
        h('h2', null, t.name), t.running ? badge(t.running, 'accent') : !t.on && badge('off'), h('div', { class: 'grow' }),
        button('Run now', 'play', (e) => act(e.currentTarget, 'POST', `timers/${t.id}/run`), 'small'), iconButton(`Change ${t.name}`, 'edit', () => timerForm(t, clock, show)), iconButton(`Remove ${t.name}`, 'trash', () => remove(t), 'del')),
      h('dl', { class: 'left' }, line('When', t.plan), line('Next', t.on && t['next-text'] ? t['next-text'] : h('span', { class: 'muted' }, 'none')),
        line('Routers', names ? h('span', { title: names.map(fullName).join('\n') }, `${names.length}: ${names.slice(0, 4).map((d) => d.name).join(', ')}${names.length > 4 ? ', …' : ''}`) : 'all, also new ones'),
        line('Keeps', `${copies} of each router`), line('Copies here', String(t.copies)), line('Last run', result(t))));
  };
  // The log below the timers: for each router, whether its backup was made. Forget empties and closes it, and the next backup opens it again.
  const lines = h('tbody');
  const count = h('span', { class: 'muted' });
  const table = h('div', { class: 'scroll' }, h('table', { class: 'log tint' }, h('thead', null, h('tr', null, ['Time', 'Automatic backup', 'Client', 'Router', 'Backup', 'Details'].map((x) => h('th', null, x)))), lines));
  let open = true;
  let written = null;
  const fold = iconButton('Close the log', 'less', () => { open = !open; paintFold(); });
  const paintFold = () => {
    const some = lines.childNodes.length > 0;
    table.hidden = !open || !some;
    fold.disabled = !some;
    fold.replaceChildren(icon(table.hidden ? 'more' : 'less'));
    fold.title = table.hidden ? 'Open the log' : 'Close the log';
    fold.setAttribute('aria-label', fold.title);
    fold.setAttribute('aria-expanded', String(!table.hidden));
  };
  const forget = button('Forget', 'trash', () => act(forget, 'DELETE', 'timers/log').then(() => { forget.disabled = !lines.childNodes.length; }), 'small');
  forget.title = 'Empties this log and the last results. The backups and the timers stay';
  const log = h('section', { class: 'card', id: 'timer-log' }, h('div', { class: 'bar' }, fold, h('h2', null, 'Log'), count, h('div', { class: 'grow' }), forget), table);
  const paintLog = (all) => {
    const key = JSON.stringify(all);
    if (key === written) return;
    if (!lines.childNodes.length) open = true;
    written = key;
    const bad = all.filter((l) => !l.ok).length;
    count.textContent = all.length ? `${all.length - bad} made, ${bad} not made` : 'Empty. The next backup is written here';
    lines.replaceChildren(...all.map((l) => h('tr', null, h('td', { class: 'tight' }, new Date(l.time * 1000).toLocaleString()), h('td', null, l.name), h('td', null, l.client ?? ''),
      h('td', null, l.device ? [deviceOf(l.device).name ?? l['device-name'], deviceOf(l.device).location].filter(Boolean).join(' - ') : ''),
      h('td', { class: 'tight' }, l.ok ? badge('made', 'good', 'check') : badge('not made', 'bad', 'close')), h('td', { class: l.ok ? '' : 'bad-text' }, l.text))));
    forget.disabled = !all.length;
    paintFold();
  };
  function show(v) {
    if (mine !== visit) return;
    paintLog(v.log);
    const key = JSON.stringify(v.timers);
    if (key === shown && clock === v['now-text']) return;
    clock = v['now-text'];
    const add = button('Add automatic backup', 'plus', () => timerForm(null, clock, show), 'primary');
    add.disabled = v.timers.length >= v.max;
    head.replaceChildren(h('span', { class: 'muted' }, `${v.timers.length} of ${v.max} used. Time of the server: `, h('span', { class: 'num' }, `${clock} ${v.zone}`)), h('div', { class: 'grow' }), add);
    if (key === shown) return;
    shown = key;
    list.replaceChildren(...(v.timers.length ? v.timers.map(card) : [h('div', { class: 'card empty-state' }, h('h2', null, 'No automatic backups yet'),
      h('p', { class: 'muted' }, 'Add one, and this server saves the settings of your routers by itself, for example every night.'))]));
  }
  await load();
  if (mine !== visit) return;
  view.replaceChildren(head, list, log,
    h('div', { class: 'card part' }, h('ul', null,
      ['The copies are under Updates and backups > Saved backups. The files are deleted on the router again, so its memory does not fill up.',
        'A router that fails is written into the Log and not tried again until the next time of the plan, or Run now. A backup that this server missed while it was off is made as soon as it runs again.',
        'Routers need RouterOS 7.13 or newer. Older ones cannot hand over larger files.',
        'Wrong time? On the server: sudo timedatectl set-timezone Europe/Ljubljana, then sudo systemctl restart mt-web.'].map((x) => h('li', null, x)))));
  repeat(2000, load);
}

// ---- security check ----

const LEVELS = { bad: ['Danger', 'bad', 'alert'], warn: ['Weak', 'warn', 'alert'], note: ['Hint', 'accent', 'info'], good: ['Good', 'good', 'check'], skip: ['Not checked', '', null] };

/** Which router was checked, and what was found. Kept only until the page is loaded again. */
function securityView(view) {
  const devices = byClient(state.devices);
  if (!devices.length) return view.replaceChildren(noRouters());
  state.security ??= new Map();
  const parts = new Map(devices.map((d) => [d.id, { badges: h('span', { class: 'marks' }), body: h('div', { class: 'stack' }) }]));
  const say = (level, n) => badge(`${n} ${LEVELS[level][0].toLowerCase()}${level === 'note' && n > 1 ? 's' : ''}`, LEVELS[level][1], LEVELS[level][2]);
  const finding = (d, f) => h('div', { class: 'finding' }, badge(LEVELS[f.level][0], LEVELS[f.level][1], LEVELS[f.level][2]),
    h('div', null, h('strong', null, f.title), h('span', { class: 'muted' }, ` · ${f.area}`), f.why && h('p', null, f.why), openTo(f.open), f.fix && h('p', { class: 'muted' }, f.fix,
      f.go && [' ', h('a', { href: link(f.go, d.id) }, `Open ${state.sections.find((x) => x.key === f.go)?.title ?? f.go}`)])));
  const paint = (d) => {
    const { badges, body } = parts.get(d.id);
    const r = state.security.get(d.id);
    forgets.get(d.id).hidden = !r;
    forgetAll.disabled = !state.security.size;
    if (!r) {
      body.replaceChildren();
      return badges.replaceChildren(h('span', { class: 'muted' }, 'not checked yet'));
    }
    if (r.error) {
      badges.replaceChildren(badge('failed', 'bad', 'close'));
      return body.replaceChildren(errorBanner(r));
    }
    const of = (level) => r.findings.filter((f) => f.level === level);
    const [good, skip] = [of('good'), of('skip')];
    const todo = ['bad', 'warn', 'note'].flatMap(of);
    badges.replaceChildren(...['bad', 'warn', 'note', 'good'].filter((l) => of(l).length).map((l) => say(l, of(l).length)), h('span', { class: 'muted' }, 'checked ', when(r.time)));
    const open = body.querySelector('details')?.open;
    body.replaceChildren(...todo.map((f) => finding(d, f)), h('details', { open: open || !todo.length }, h('summary', null, `${good.length} in order${skip.length ? `, ${skip.length} not checked` : ''}`),
      h('div', { class: 'stack' }, [...good, ...skip].map((f) => finding(d, f)))));
  };
  const check = async (d, btn) => busy(btn, async () => {
    parts.get(d.id).badges.replaceChildren(badge('checking…', 'accent'));
    state.security.set(d.id, await api('POST', 'security', { device: d.id }).catch((e) => e));
    paint(d);
  });
  const buttons = new Map(devices.map((d) => [d.id, button('Check', 'shield', () => check(d, buttons.get(d.id)), 'small')]));
  const forgets = new Map(devices.map((d) => [d.id, button('Forget', 'close', () => { state.security.delete(d.id); paint(d); }, 'small')]));
  const forgetAll = button('Forget all', 'trash', () => { state.security.clear(); devices.forEach(paint); });
  const everything = button('Check all', 'shield', () => busy(everything, async () => {
    const todo = [...devices];
    await Promise.all(Array.from({ length: 6 }, async () => { for (let d = todo.shift(); d; d = todo.shift()) await check(d, buttons.get(d.id)); }));
  }), 'primary');
  view.replaceChildren(
    h('div', { class: 'bar' }, h('span', { class: 'muted' }, 'Reads the settings of a router and shows what is weak. It starts only with a button, and changes nothing.'), h('div', { class: 'grow' }), forgetAll, everything),
    ...perClient(devices, (d) => d.client).map((own) => h('section', { class: 'client-cards' }, h('h2', null, clientName(own[0])), own.map((d) =>
      h('section', { class: 'card part checked', 'data-id': d.id }, h('div', { class: 'bar' }, h('h3', null, [d.name, d.location].filter(Boolean).join(' - ')), parts.get(d.id).badges, h('div', { class: 'grow' }), forgets.get(d.id), buttons.get(d.id)), parts.get(d.id).body)))),
    h('p', { class: 'muted' }, 'A help, not a guarantee: conditions such as address lists (except for WinBox) and limits are not all followed, and services in containers or port forwards are not tested.'));
  devices.forEach(paint);
}

// ---- about this program, and its updates ----

async function aboutView(view, mine) {
  let now = await api('GET', 'about');
  if (mine !== visit) return;
  const outside = (href, text) => h('a', { href, target: '_blank', rel: 'noreferrer' }, text);
  const line = (k, ...v) => [h('dt', null, k), h('dd', null, v)];
  const changes = (c) => [h('strong', null, `Version ${c.version}`), h('ul', null, c.lines.map((x) => h('li', null, x)))];
  const updates = h('div', { class: 'stack', id: 'update-state' });
  const problem = h('div');
  const check = button('Check for updates', 'reload', () => act(check, () => api('POST', 'about/check')));
  const install = button('Update', 'up', () => {
    const f = now.update.found;
    dialog(`Update to version ${f.version}?`, (body, foot, close) => {
      body.append(h('ol', null, ['The server downloads the new version from GitHub and checks its signature.', 'It is installed, and the webpage restarts. This takes about a minute.', 'Log in again. Your routers, users, certificate and settings stay.'].map((x) => h('li', null, x))));
      foot.append(button('Cancel', null, close), button(`Update to ${f.version}`, 'up', () => { close(); act(install, () => api('POST', 'about/update', { version: f.version })); }, 'primary'));
    });
  }, 'primary');
  const act = (btn, work) => busy(btn, async () => {
    problem.replaceChildren();
    try { now = await work(); } catch (e) { problem.replaceChildren(errorBanner(e)); }
  }).then(show);
  const show = () => {
    const u = now.update;
    if (!u || mine !== visit) return;
    state.updating = !!u.step;
    const f = u.found;
    const ready = f?.newer && f.complete && !u['why-not'];
    updates.replaceChildren(...[
      h('dl', { class: 'left' }, line('Installed', now.version), u.checked ? line('Newest', f ? f.version : u.error ? 'unknown' : 'none published yet') : '', u.checked ? line('Checked', when(u.checked)) : '',
        u.last?.time && u.last.state !== 'running' ? line('Last update', `${u.last.text}, `, when(u.last.time)) : ''),
      u.step ? banner('note', h('strong', null, 'Updating: '), u.step, '…') : '',
      u.error && banner('', u.error),
      !u.step && u.checked && f && !f.newer && badge('up to date', 'good', 'check'),
      !u.step && f?.newer && h('div', { class: 'stack sub' }, h('div', null, badge(`Version ${f.version} is available`, 'warn', 'up')),
        f.notes && h('p', { class: 'notes' }, f.notes), f.page && h('p', null, outside(f.page, 'Open it on GitHub')), !f.complete && banner('warn', 'This release has no signed Ubuntu package, so it cannot be installed from here.')),
      u['why-not'] && banner('note', u['why-not']),
    ].filter(Boolean));
    install.hidden = !ready;
    check.disabled = install.disabled = !!u.step;
  };
  view.replaceChildren(...[
    h('section', { class: 'card part', id: 'about' }, h('div', { class: 'bar' }, h('img', { src: '/icon.svg', alt: '', width: 40, height: 40 }), h('h2', null, now.name)),
      h('p', null, 'One webpage to see and manage all your MikroTik routers, on RouterOS 6 and 7.'),
      h('dl', { class: 'left' }, line('Version', now.version), now.built ? line('Built', now.built) : '', line('System', now.system), line('Made by', outside(now['owner-page'], now.owner)),
        line('License', outside(now['license-page'], `${now.license} License`), h('div', { class: 'muted' }, 'On the server: ', h('span', { class: 'mono' }, now['license-files']))),
        line('Source', outside(now.source, now.source.replace('https://', ''))), line('Manual', outside(now.manual, 'PDF with this version on GitHub')),
        line('You are', `${state.user}, group ${state.full ? 'full' : 'read'}${state.admin ? ', with the webpage settings' : ''}`))),
    now.update && h('section', { class: 'card part' }, h('h2', null, 'Updates'), updates, problem, h('div', { class: 'bar' }, h('div', { class: 'grow' }), check, install)),
    h('section', { class: 'card part' }, h('h2', null, 'What is new'), h('div', { class: 'stack', id: 'changes' }, now.changes.map((c) => h('div', { class: 'stack' }, changes(c))))),
    h('p', { class: 'muted' }, 'Not made or supported by MikroTik. MikroTik and RouterOS are trademarks of SIA Mikrotikls.'),
  ].filter(Boolean));
  show();
  if (!now.update) return;
  // The server looks every hour. This is for a page that is opened before its first look.
  if (!now.update['why-not'] && !now.update.step && Date.now() / 1000 - (now.update.checked ?? 0) > 3600) act(check, () => api('POST', 'about/check'));
  repeat(2000, async () => {
    if (!state.updating) return;
    const version = now.version;
    now = await api('GET', 'about');
    if (now.version !== version) return location.reload();
    show();
  });
}

// ---- log ----

const ACTIONS = { add: 'added', edit: 'changed', remove: 'removed', disable: 'switched on or off', move: 'moved', run: 'run', 'make-static': 'made static' };

function logDetails(e) {
  if (e.notes) return e.notes.join('. ');
  if (e.to !== undefined && e.from !== undefined) return `from ${e.from} to ${e.to} lines${e.deleted ? `, ${e.deleted} old lines deleted` : ''}`;
  if (!e.table) return [e.from && `from ${e.from}`, e.client && !e.device && e.client].filter(Boolean).join(' ');
  const changes = Object.entries(e.new ?? {}).filter(([k]) => k !== '.id').map(([k, v]) => (e.old?.[k] !== undefined && e.old[k] !== v ? `${k}: ${e.old[k] || '(empty)'} → ${v || '(empty)'}` : `${k}: ${v || '(empty)'}`));
  return [e.row, changes.join(', ')].filter(Boolean).join(': ');
}

/** "Lines kept in this page's log": 1000 to 10000. Lowering it asks first, because the oldest lines go at once. */
function logSize(reload) {
  const select = h('select', { id: 'log-size', 'aria-label': "Lines kept in this page's log" });
  let now = { keep: 0, stored: 0 };
  const save = async (keep) => {
    try {
      const v = await api('PUT', 'settings', { log_lines: keep });
      toast(v.deleted ? `The log keeps ${keep} lines now. ${v.deleted} old lines were deleted.` : `The log keeps ${keep} lines now.`);
      return true;
    } catch (e) {
      toast(e.error ?? String(e));
      return false;
    }
  };
  select.addEventListener('change', async () => {
    const keep = Number(select.value);
    const gone = Math.max(0, now.stored - keep);
    let done = false;
    if (keep < now.keep) {
      await new Promise((resolve) => {
        const el = dialog('Keep fewer log lines', (body, foot, close) => {
          body.append(h('p', null, `The log keeps ${keep} lines from now on. `, gone > 0
            ? ['The oldest ', h('strong', null, `${gone} lines`), ' are deleted at once and cannot be brought back.']
            : `It has ${now.stored} lines now, so nothing is deleted yet. Older lines go as new ones come.`));
          const go = button(gone > 0 ? `Delete ${gone} lines` : `Keep ${keep} lines`, null, () => busy(go, async () => { done = await save(keep); close(); }), 'danger');
          foot.append(button('Cancel', null, close), go);
        });
        el.addEventListener('close', resolve);
      });
    } else {
      done = await save(keep);
    }
    if (!done) select.value = String(now.keep);
    reload();
  });
  const show = (v) => {
    now = { keep: v.keep, stored: v.stored };
    select.replaceChildren(...(v.sizes ?? []).map((n) => h('option', { value: String(n) }, `${n} lines`)));
    select.value = String(v.keep);
    select.disabled = !state.admin;
  };
  return { el: h('label', { class: 'pick', htmlFor: select.id }, "Lines kept in this page's log", select), show };
}

const localTime = (t) => { const d = new Date(t); const p = (n) => String(n).padStart(2, '0'); return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`; };
const logAction = (e) => (e.table ? `${e.table} ${ACTIONS[e.action] ?? e.action}` : e.action);

/** The newest 1000 lines as a text file, oldest first, whatever is typed in the search. */
async function saveLog() {
  try {
    const { lines } = await api('GET', 'log?last=1000');
    // One entry is one line, whatever a router put into a name or a message.
    const row = (cells) => cells.map((x) => String(x ?? '').replace(/[\s|]+/g, ' ').trim() || '-').join(' | ');
    const text = [row(['Time', 'User', 'Client', 'Device', 'Action', 'Details', 'Result']), ...lines.map((e) => row([localTime(e.time), e.user, e.client, e.device, logAction(e), logDetails(e), e.result]))].join('\r\n');
    const name = `mt-web-log-${localTime(Date.now()).replace(/[-:]/g, '').replace(' ', '-')}.txt`;
    download(`${text}\r\n`, name, 'text/plain;charset=utf-8');
    toast(`Downloaded ${name}, ${lines.length} ${lines.length === 1 ? 'line' : 'lines'}`);
  } catch (e) {
    toast(e.error ?? String(e));
  }
}

function logView(view, mine) {
  const body = h('tbody');
  const count = h('span', { class: 'muted' });
  const problem = h('div');
  const search = h('input', { type: 'search', placeholder: 'Search router, client, action', 'aria-label': 'Search the log' });
  const only = h('input', { type: 'checkbox', class: 'switch', id: 'only-problems' });
  const size = logSize(() => load());
  let asked = 0;
  const load = async () => {
    const me = ++asked;
    try {
      const v = await api('GET', `log?q=${encodeURIComponent(search.value)}${only.checked ? '&problems=1' : ''}`);
      if (mine !== visit || me !== asked) return;
      size.show(v);
      problem.replaceChildren();
      count.textContent = v.count > v.lines.length ? `newest ${v.lines.length} of ${v.count}` : `${v.count} ${v.count === 1 ? 'entry' : 'entries'}`;
      body.replaceChildren(...v.lines.map((e) => h('tr', null, h('td', { class: 'tight' }, new Date(e.time).toLocaleString()),
        h('td', null, e.user ?? ''), h('td', null, e.client ?? ''), h('td', null, e.device ?? ''),
        h('td', null, logAction(e)), h('td', null, logDetails(e)),
        h('td', null, e.result === 'ok' ? badge('ok', 'good', 'check') : h('span', { class: 'bad-text' }, e.result)))));
      if (!v.lines.length) body.append(h('tr', null, h('td', { class: 'empty', colSpan: 7 }, 'Nothing found')));
    } catch (e) {
      problem.replaceChildren(errorBanner(e));
    }
  };
  let timer;
  search.addEventListener('input', () => { clearTimeout(timer); timer = setTimeout(load, 250); });
  only.addEventListener('change', load);
  view.replaceChildren(h('div', { class: 'bar' }, search, h('label', { class: 'pick', htmlFor: only.id }, only, 'Only problems'), count, size.el, iconButton('Download the last 1000 lines as a text file', 'get', (e) => busy(e.currentTarget, saveLog))), problem,
    h('div', { class: 'card scroll' }, h('table', { class: 'log tint' }, h('thead', null, h('tr', null, ['Time', 'User', 'Client', 'Device', 'Action', 'Details', 'Result'].map((x) => h('th', null, x)))), body)));
  return load();
}

const PROTOCOLS = {
  https: ['HTTPS (REST), RouterOS 7.1 or newer', 443], http: ['HTTP (REST), not encrypted', 80],
  'api-ssl': ['API-SSL, RouterOS 6 and 7', 8729], api: ['API, not encrypted', 8728],
};
const secure = (proto) => proto === 'https' || proto === 'api-ssl';

function deviceForm(d) {
  dialog(d ? `Settings of ${d.name}` : 'Add device', (body, foot, close) => {
    let accepted = d?.fingerprint ?? null;
    const used = (k) => [...new Set(state.devices.map((x) => x[k]).filter(Boolean))];
    const c = {
      name: control({ label: 'Device name', help: 'Empty uses the address' }, d?.name ?? ''),
      client: control({ label: 'Client', required: true, help: 'A new name adds a new client', suggest: state.clients.map((x) => x.name) }, d ? clientName(d) : ''),
      type: control({ label: 'Device type', type: 'select', options: Object.keys(TYPES) }, d?.type ?? 'router'),
      location: control({ label: 'Location', suggest: used('location') }, d?.location ?? ''),
      label: control({ label: 'Connection label', suggest: [...new Set(['WireGuard', 'Public IP or Cloud address', 'LAN', 'Back To Home', ...used('label')])] }, d?.label ?? ''),
      proto: control({ label: 'Protocol', type: 'select', options: Object.keys(PROTOCOLS), help: 'RouterOS 6 needs API-SSL or API' }, d?.proto ?? 'https'),
      port: control({ label: 'Port' }, String(d?.port ?? 443)),
      host: control({ label: 'IP address or host name', required: true }, d?.host ?? ''),
      user: control({ label: 'Router username', required: true }, d?.user ?? ''),
      password: control({ label: 'Password', help: d && 'Empty keeps the saved password' }, ''),
    };
    const input = (k) => c[k].el.querySelector('input,select');
    for (const o of input('type').options) o.textContent = TYPES[o.value];
    for (const o of input('proto').options) o.textContent = PROTOCOLS[o.value][0];
    input('password').type = 'password';
    input('password').autocomplete = 'new-password';
    const note = h('div');
    const plain = banner('warn', h('strong', null, 'This connection is not encrypted.'), ' Anyone on the network path can read the router password and everything else. Use it only inside a tunnel such as WireGuard, or on a network you trust.');
    plain.hidden = secure(c.proto.read());
    input('proto').addEventListener('change', () => {
      plain.hidden = secure(c.proto.read());
      if (['', ...Object.values(PROTOCOLS).map((x) => String(x[1]))].includes(c.port.read())) input('port').value = PROTOCOLS[c.proto.read()][1];
    });
    // A certificate belongs to one address, so another address has to be accepted again.
    for (const k of ['host', 'port', 'proto']) input(k).addEventListener('input', () => { accepted = null; note.replaceChildren(); anyway.hidden = true; });
    const form = () => ({
      id: d?.id, ...Object.fromEntries(Object.entries(c).map(([k, x]) => [k, x.read()])),
      port: c.port.read() ? Number(c.port.read()) : undefined, password: input('password').value, fingerprint: accepted,
    });
    const test = async () => {
      note.replaceChildren(h('p', { class: 'muted' }, 'Connecting…'));
      try {
        const r = await api('POST', 'devices/test', form());
        note.replaceChildren(banner('note', `Connected to ${r.name ?? 'the router'}, RouterOS ${r.version ?? ''}`));
        return true;
      } catch (e) {
        if (e.kind !== 'certificate') {
          note.replaceChildren(errorBanner(e));
          anyway.hidden = e.kind === 'input';
          return false;
        }
        note.replaceChildren(banner(e.expected ? '' : 'warn',
          h('strong', null, e.expected ? 'The certificate of this router has changed' : 'Is this your router?'),
          h('p', null, 'Compare this SHA-256 fingerprint with the certificate under System > Certificates in WinBox. The password has not been sent yet.'),
          h('p', { class: 'mono' }, e.fingerprint),
          e.expected && [h('p', null, 'Accepted before:'), h('p', { class: 'mono' }, e.expected)],
          button('It matches, accept it', 'check', async () => { accepted = e.fingerprint; await test(); }, 'small')));
        return false;
      }
    };
    const store = async () => {
      try {
        await api(d ? 'PUT' : 'POST', d ? `devices/${d.id}` : 'devices', form());
        close();
        await refreshDevices();
        toast('Device saved');
        render();
      } catch (e) {
        note.replaceChildren(errorBanner(e));
      }
    };
    const anyway = button('Save anyway', null, () => busy(anyway, store));
    anyway.hidden = true;
    const save = button('Save', 'check', () => busy(save, async () => { if (await test()) await store(); }), 'primary');
    const tryIt = button('Test connection', 'plug', () => busy(tryIt, test));
    body.append(h('div', { class: 'fields' }, Object.values(c).map((x) => x.el)), plain, note);
    if (d) {
      foot.append(button('Remove device', 'trash', () => removeDevice(d, close)), h('div', { class: 'grow' }));
    }
    foot.append(tryIt, anyway, save);
  });
}

// ---- login ----

function showLogin(kind) {
  const form = $('login');
  if (!form.hidden) return;
  // After an update of this program, the page itself is an old one too.
  if (state.updating) return location.reload();
  visit++; // stops everything that refreshes by itself
  document.querySelectorAll('dialog').forEach((d) => d.close());
  $('view').replaceChildren();
  $('view').dataset.section = '';
  for (const id of ['nav', 'device', 'client', 'type', 'title', 'selected', 'toasts', 'cert-warning']) $(id).replaceChildren();
  $('tip').hidden = true;
  $('selected').hidden = true;
  $('who').hidden = true;
  Object.assign(state, { full: false, user: '', sections: [], clients: [], devices: [], filter: '', client: '', needs: false, type: '', same: '', known: null, updates: null });
  state.traffic.clear();
  state.picked.clear();
  document.title = 'Log in - MikroTik Web Overseer';
  document.body.classList.add('out');
  form.hidden = false;
  const head = [h('img', { src: '/icon.svg', alt: '', width: 44, height: 44 }), h('h1', null, 'MikroTik Web Overseer')];
  if (kind === 'setup') {
    form.replaceChildren(...head, banner('warn', h('strong', null, 'No login has been set yet'),
      h('p', null, 'On the server, run this command in a terminal and start the program again:'), h('p', { class: 'mono' }, 'mt-web set-login'),
      h('p', null, 'Until then, only the server itself can open this page.')));
    return;
  }
  const user = h('input', { id: 'login-user', autocomplete: 'username', required: true, autocapitalize: 'none', spellcheck: false });
  const password = h('input', { id: 'login-password', type: 'password', autocomplete: 'current-password', required: true });
  const problem = h('div', { role: 'alert' });
  const go = h('button', { type: 'submit', class: 'btn primary' }, icon('lock'), 'Log in');
  form.onsubmit = (e) => {
    e.preventDefault();
    busy(go, async () => {
      problem.replaceChildren();
      try {
        await api('POST', 'login', { user: user.value, password: password.value });
      } catch (err) {
        password.value = '';
        problem.replaceChildren(errorBanner(err));
        password.focus();
        return;
      }
      form.replaceChildren();
      form.hidden = true;
      document.body.classList.remove('out');
      await load();
    });
  };
  form.replaceChildren(...head, h('div', { class: 'field' }, h('label', { htmlFor: user.id }, 'Username'), user),
    h('div', { class: 'field' }, h('label', { htmlFor: password.id }, 'Password'), password), problem, go);
  user.focus();
}

// ---- the pinned "Updates and backups" entry ----

/** Sections drawn first in the sidebar, in their own marked block. schema.json keeps its order, because code relies on sections[0] being Overview. */
const PINNED = ['updates'];
const pinnedSections = () => PINNED.map((k) => state.sections.find((x) => x.key === k)).filter(Boolean);

/** How many of all routers have a RouterOS or firmware update waiting, whatever the filters show, and whether an update runs or was cut off. */
function navCount(v) {
  const ids = new Set(state.devices.map((d) => d.id));
  const n = Object.entries(v?.checks ?? {}).filter(([id, u]) => ids.has(id) && needsUpdate(u)).length;
  const q = v?.queue;
  return { n, running: !!q?.active, cut: !!(q?.cut && !q.seen) };
}

function paintNavCount() {
  paintBroken();
  // The red dot of "About and updates": a newer version of this program.
  for (const el of document.querySelectorAll('#nav a .news')) {
    const version = state.updates?.program;
    el.hidden = !version;
    el.title = version ? `Version ${version} is available` : '';
    el.closest('a').setAttribute('aria-label', version ? `About and updates: version ${version} is available` : 'About and updates');
  }
  const c = navCount(state.updates);
  for (const a of document.querySelectorAll('#nav a.pinned')) {
    const el = a.querySelector('.count');
    const title = state.sections.find((x) => x.key === a.dataset.key)?.title ?? '';
    const text = c.cut ? '!' : c.n ? String(c.n) : '';
    el.hidden = !text && !c.running;
    el.textContent = text;
    el.classList.toggle('running', c.running);
    const said = [c.n && `${c.n} router${c.n === 1 ? ' has' : 's have'} an update waiting`, c.running && 'an update is running', c.cut && 'the last update was interrupted'].filter(Boolean);
    el.title = said.join(', ');
    a.setAttribute('aria-label', said.length ? `${title}: ${said.join(', ')}` : title);
  }
}

let navAsked = 0;
async function refreshNavCount() {
  const me = ++navAsked;
  try {
    const [v, cards] = await Promise.all([api('GET', 'updates'), api('GET', 'cards')]);
    if (me !== navAsked) return;
    state.updates = v;
    state.cardList = cards.cards;
    paintNavCount();
  } catch { /* the count simply stays as it was */ }
}

/** The red number next to Overview: routers in the current filter that cannot be reached. Instead of a bar on every page. */
function paintBroken() {
  const ids = new Map(state.devices.filter(passes).map((d) => [d.id, d]));
  const bad = (state.cardList ?? []).filter((c) => ids.has(c.device) && c.error);
  for (const el of document.querySelectorAll('#nav a .count.broken')) {
    el.hidden = !bad.length;
    el.textContent = bad.length > 9 ? '9+' : String(bad.length);
    el.title = bad.map((c) => `${ids.get(c.device).name}: ${c.error.error}`).join('\n');
    el.closest('a').setAttribute('aria-label', bad.length ? `Overview: ${bad.length} router${bad.length === 1 ? '' : 's'} cannot be reached` : 'Overview');
  }
}

// ---- page ----

async function load() {
  try {
    const info = await api('GET', 'info');
    Object.assign(state, { sections: info.sections, clients: info.clients, devices: info.devices, webpageCert: !!info['webpage-cert'], full: info.group === 'full', admin: !!info.admin, user: info.user });
    $('who').hidden = false;
    $('who').textContent = state.full ? info.user : `${info.user}, read only`;
    $('who').title = state.admin ? 'Group full, with the webpage settings' : state.full ? 'Group full, for the routers of this user' : 'Group read';
    $('demo').hidden = !info.demo;
    paintWarning(info['cert-warning']);
    fillDevices();
    await render();
  } catch (e) {
    if ($('login').hidden) $('view').replaceChildren(errorBanner(e));
  }
}

async function refreshDevices() {
  const info = await api('GET', 'info').catch(() => null);
  if (!info) return;
  state.devices = info.devices;
  state.clients = info.clients;
  fillDevices();
}

function fillDevices() {
  const fill = (id, first, options, value) => {
    $(id).replaceChildren(h('option', { value: first[0] }, first[1]), ...options.map(([v, text]) => h('option', { value: v }, text)));
    $(id).value = value;
  };
  if (!state.clients.some((c) => c.id === state.client)) state.client = '';
  fill('client', ['', 'All clients'], state.clients.map((c) => [c.id, c.name]), state.client);
  fill('type', ['', 'All types'], Object.entries(TYPES), state.type);
  const one = chosen();
  const names = new Map();
  for (const d of state.devices.filter((x) => inGroup(x) || x.id === one)) names.set(sameKey(d), [...(names.get(sameKey(d)) ?? []), d]);
  if (one === 'all' && !(names.get(state.same)?.length > 1)) state.same = '';
  // Equal names are one entry that shows all of them. The one that is open is listed below it.
  const options = [...names].flatMap(([key, same]) => (same.length === 1 ? [[same[0].id, same[0].name]] : [[`same:${key}`, `${same[0].name} (${same.length})`],
    ...same.filter((d) => d.id === one).map((d) => [d.id, `${d.name}, ${[clientName(d), d.location].filter(Boolean).join(', ')}`])]));
  fill('device', ['all', 'All devices'], options, one !== 'all' ? one : state.same ? `same:${state.same}` : 'all');
}

async function render() {
  if (!$('login').hidden) return;
  const old = location.hash.slice(2).split('?')[0];
  if (MOVED[old]) {
    state.tab[MOVED[old]] = old;
    return location.replace(link(MOVED[old], chosen()));
  }
  const mine = ++visit;
  $('tip').hidden = true;
  const sec = section();
  const device = chosen();
  const view = $('view');
  $('title').textContent = sec.title;
  fillDevices();
  // Which router the page is about, next to the name of the section.
  const d = state.devices.find((x) => x.id === device);
  const group = !d && state.same && state.devices.filter(passes);
  const about = sec.page ? '' : d ? d.name : group ? `${group[0].name} (${group.length})` : '';
  $('selected').hidden = !about;
  $('selected').replaceChildren(...(about ? [icon('server'), h('span', null, h('strong', null, about), d && ` · ${[clientName(d), d.location].filter(Boolean).join(' · ')}`)] : []));
  document.title = `${about ? `${about} - ` : ''}${sec.title} - MikroTik Web Overseer`;
  const navLink = (x) => h('a', { href: link(x.key, device), 'aria-current': x === sec ? 'page' : null, class: PINNED.includes(x.key) ? 'pinned' : null, 'data-key': x.key },
    icon(x.icon), h('span', { class: 'grow' }, x.title), PINNED.includes(x.key) && h('span', { class: 'count', hidden: true }),
    x.key === 'about' && h('span', { class: 'news', hidden: true }),
    x.key === 'overview' && h('span', { class: 'count broken', hidden: true }));
  $('nav').replaceChildren(
    h('div', { class: 'pinned-group' }, pinnedSections().map(navLink)),
    ...state.sections.filter((x) => !PINNED.includes(x.key) && !x.page).map(navLink),
    h('div', { class: 'page-group', role: 'group', 'aria-labelledby': 'page-group' }, h('span', { class: 'group-title', id: 'page-group' }, 'This webpage'), state.sections.filter((x) => x.page).map(navLink)));
  // These choose routers, and the settings of the webpage are not about routers.
  for (const id of ['client', 'type', 'device']) $(id).hidden = !!sec.page;
  paintFold();
  paintNavCount();
  refreshNavCount();
  // On a low window the menu is longer than the window.
  if (innerWidth > 860) $('nav').querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest' });
  if (innerWidth <= 860) {
    // Centre the open chip in the room right of the marked one, which stays at the left edge.
    const nav = $('nav');
    const cur = nav.querySelector('[aria-current]:not(.pinned)');
    if (cur) {
      const box = nav.getBoundingClientRect();
      const pin = nav.querySelector('.pinned-group').getBoundingClientRect().width + 6;
      const at = cur.getBoundingClientRect();
      nav.scrollLeft += at.left - (box.left + pin) - (box.width - pin - at.width) / 2;
    }
  }
  if (view.dataset.section !== sec.key) {
    state.filter = '';
    view.dataset.section = sec.key;
    view.replaceChildren(h('p', { class: 'muted' }, 'Loading…'));
  }
  try {
    if (sec.key === 'overview') return overview(view, mine);
    if (sec.key === 'updates') return await updatesView(view, mine);
    if (sec.key === 'basic') return await basicView(view, mine);
    if (sec.key === 'site') return await siteView(view, mine);
    if (sec.key === 'users') return await usersView(view, mine);
    if (sec.key === 'about') return await aboutView(view, mine);
    if (sec.key === 'export') return await exportView(view, mine);
    if (sec.key === 'os') return await osView(view, mine);
    if (sec.key === 'timers') return await timersView(view, mine);
    if (sec.key === 'security') return securityView(view);
    if (sec.key === 'log') return await logView(view, mine);
    const more = state.full && { files: [UPLOAD_TAB], 'router-users': [ADMIN_TAB, REPLACE_TAB] }[sec.key];
    const list = more ? [...sec.tables, ...more] : sec.tables;
    const t = list.find((x) => x.key === state.tab[sec.key]) ?? list[0];
    if (t === UPLOAD_TAB) return view.replaceChildren(...uploadView(tabBar(sec, list, t)));
    if (t === ADMIN_TAB || t === REPLACE_TAB) return view.replaceChildren(...adminView(tabBar(sec, list, t), t === REPLACE_TAB));
    const devices = byClient(inView());
    const answers = new Map();
    const paint = () => {
      if (mine !== visit) return;
      if (t.live) state.traffic.forEach((x) => { x.draw = null; });
      const results = devices.map((d) => answers.get(d.id)).filter(Boolean);
      const waiting = devices.filter((d) => !answers.has(d.id));
      const tabs = tabBar(sec, list, t);
      const typing = document.activeElement?.type === 'search';
      view.replaceChildren(...[
        tabs,
        device !== 'all' && !devices[0].encrypted && plainWarning(devices[0]),
        !state.devices.length && h('div', { class: 'card empty-state' }, h('h2', null, 'No devices yet'), h('a', { class: 'btn primary', href: '#/overview' }, 'Go to Overview')),
        waiting.length > 0 && h('p', { class: 'muted' }, `Waiting for ${waiting.map((d) => d.name).join(', ')}…`),
        // A router that cannot be reached is counted by the red number next to Overview, not shown as a bar here.
        // With one router chosen, or for other errors, the bar stays.
        results.filter((r) => r.error && (device !== 'all' || r.kind !== 'offline')).map((r) => errorBanner(r, deviceName(r.device))),
        results.length > 0 && (t.single ? singleView(t, results) : tableView(t, results)),
      ].flat().filter(Boolean));
      if (typing) view.querySelector('input[type=search]')?.focus();
    };
    // Show everything together when it is quick. Otherwise show what is there and add late answers.
    let shown = false;
    const jobs = devices.map(async (d) => {
      const answer = await ask(`rows/${t.key}`, d.id);
      if (answer.v6) state.v6.add(d.id); else if (answer.v6 === false) state.v6.delete(d.id);
      answers.set(d.id, answer);
      if (shown) paint();
      if (t.live && mine === visit) repeat(2000, () => pollTraffic(d.id));
    });
    await Promise.race([Promise.all(jobs), new Promise((resolve) => setTimeout(resolve, 600))]);
    shown = true;
    paint();
    // The state of a connection gets old quickly. Nothing is drawn anew while somebody uses a form or the search.
    if (t.refresh) {
      const quiet = () => mine === visit && !document.querySelector('dialog') && document.activeElement?.type !== 'search';
      await new Promise((resolve) => setTimeout(resolve, t.refresh * 1000));
      if (mine === visit) repeat(t.refresh * 1000, async () => {
        if (!quiet()) return;
        const fresh = await Promise.all(devices.map(async (d) => [d.id, await ask(`rows/${t.key}`, d.id)]));
        if (!quiet()) return;
        for (const [id, answer] of fresh) answers.set(id, answer);
        paint();
      });
    }
  } catch (e) {
    if (mine === visit) view.replaceChildren(errorBanner(e));
  }
}

/** The menu shows only icons while it is folded. The choice is kept in this browser. */
function paintFold() {
  const folded = localStorage.getItem('menu') === 'folded';
  document.body.classList.toggle('folded', folded);
  const name = folded ? 'Unfold the menu' : 'Fold the menu';
  $('fold').replaceChildren(icon(folded ? 'unfold' : 'fold'), h('span', null, name));
  $('fold').title = name;
  $('fold').setAttribute('aria-expanded', String(!folded));
  for (const a of document.querySelectorAll('#nav a')) a.title = folded ? a.querySelector('.grow').textContent : '';
}

/** Folds or unfolds the menu with a short animation. The class `folding` is there only while it moves, so opening a page never animates. */
const FOLD_MS = 220;
let foldTimer;
function toggleFold() {
  const parts = () => document.querySelectorAll('.brand, #nav a, #nav .group-title');
  const before = [...parts()].map((x) => x.getBoundingClientRect().height);
  const move = innerWidth > 860 && !matchMedia('(prefers-reduced-motion: reduce)').matches;
  clearTimeout(foldTimer);
  document.body.classList.toggle('folding', move);
  localStorage.setItem('menu', document.body.classList.contains('folded') ? 'open' : 'folded');
  paintFold();
  if (!move) return;
  // Names on two lines take one line when folded: the entries below them slide instead of jumping.
  [...parts()].forEach((x, i) => {
    const after = x.getBoundingClientRect().height;
    if (Math.abs(after - before[i]) > 1) x.animate([{ height: `${before[i]}px` }, { height: `${after}px` }], { duration: FOLD_MS, easing: 'ease' });
  });
  foldTimer = setTimeout(() => document.body.classList.remove('folding'), FOLD_MS + 20);
}

function setTheme(dark) {
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  const name = dark ? 'Use light theme' : 'Use dark theme';
  $('theme').replaceChildren(icon(dark ? 'sun' : 'moon'));
  $('theme').title = name;
  $('theme').setAttribute('aria-label', name);
}

async function start() {
  const system = matchMedia('(prefers-color-scheme: dark)');
  const saved = () => localStorage.getItem('theme');
  const isDark = () => (saved() ? saved() === 'dark' : system.matches);
  setTheme(isDark());
  system.addEventListener('change', () => setTheme(isDark()));
  $('theme').addEventListener('click', () => { localStorage.setItem('theme', isDark() ? 'light' : 'dark'); setTheme(isDark()); });
  $('reload').append(icon('reload'), 'Reload');
  $('reload').addEventListener('click', render);
  $('fold').addEventListener('click', toggleFold);
  $('device').addEventListener('change', (e) => {
    const v = e.target.value;
    state.same = v.startsWith('same:') ? v.slice(5) : '';
    const to = link(section().key, v === 'all' || state.same ? 'all' : v);
    if (location.hash === to || (chosen() === 'all' && (v === 'all' || state.same))) render(); else location.hash = to;
  });
  for (const [id, key] of [['client', 'client'], ['type', 'type']]) {
    $(id).addEventListener('change', (e) => {
      state[key] = e.target.value;
      // A router outside the filter would hide what was just chosen.
      if (chosen() === 'all' || inView().every(passes)) render(); else location.hash = link(section().key, 'all');
    });
  }
  addEventListener('hashchange', render);
  // The count in the sidebar follows update checks made elsewhere, without a reload.
  setInterval(() => { if ($('login').hidden && !document.hidden) refreshNavCount(); }, 10000);
  $('logout').append(icon('exit'), 'Log out');
  $('logout').addEventListener('click', async () => { await api('POST', 'logout').catch(() => {}); await api('GET', 'session').catch(() => {}); });
  await load();
}
start();
