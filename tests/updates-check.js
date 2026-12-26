// Steps for updates-check.ps1. Text above the first step is shared by all steps.
// A step starts with "//# PATTERN NAME": it runs in every state whose name matches the regular expression PATTERN.
// A step may return "RELOAD" (open the page again) or "RESTART {files}" (stop the program, write files, start it again).
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (what, f, ms = 8000) => { for (let i = 0; i < ms / 100; i++) { const v = f(); if (v) return v; await sleep(100); } throw new Error(`timeout: ${what}`); };
const all = (q, root = document) => [...root.querySelectorAll(q)];
const btn = (text, root = document) => { const seen = all('button', root).filter((b) => !b.hidden); return seen.find((b) => b.textContent.trim() === text) ?? seen.find((b) => b.textContent.trim().startsWith(text)); };
const check = (ok, what) => { if (!ok) throw new Error(what); };
const view = () => document.getElementById('view');
const api = async (method, path, body) => {
  const r = await fetch(`/api/${path}`, { method, headers: { 'X-MT-Web': '1' }, body: body && JSON.stringify(body) });
  const v = await r.json().catch(() => null);
  if (!r.ok) throw new Error(`${method} ${path}: ${r.status} ${JSON.stringify(v)}`);
  return v;
};
// A documentation address (TEST-NET-1): nothing answers there, so nothing real is ever touched.
const router = (name, client, location) => api('POST', 'devices', { name, client, location, label: 'Public IP', host: '192.0.2.1', port: 8729, proto: 'api-ssl', user: 'x', password: 'y' });
const login = async (user, password) => {
  await until('login form', () => !document.getElementById('login').hidden && document.getElementById('login-user'));
  document.getElementById('login-user').value = user;
  document.getElementById('login-password').value = password;
  btn('Log in').click();
  await until('logged in', () => document.getElementById('login').hidden && document.querySelector('#nav a'));
};
const loggedIn = () => document.getElementById('login').hidden;
const page = async () => {
  if (!location.hash.startsWith('#/updates')) location.hash = '#/updates';
  await until('Updates and backups', () => view().dataset.section === 'updates' && (document.getElementById('routers') || view().querySelector('.banner')));
  await until('saved backups', () => document.getElementById('saved') || view().querySelector('.banner'));
  await sleep(300);
  check(document.getElementById('routers'), `no routers table: ${view().textContent.slice(0, 300)}`);
};
const rows = () => all('#routers > tbody > tr:not(.said)').filter((r) => r.querySelector('input[type=checkbox]'));
const names = () => rows().map((r) => r.querySelector('input').getAttribute('aria-label')).join(',');
const navCount = () => { const c = document.querySelector('#nav a.pinned .count'); return c && !c.hidden ? c.textContent : ''; };
const available = () => rows().filter((r) => /available/.test(r.textContent)).length;
const countFits = () => until('nav count = rows with an update', () => navCount() === (available() ? String(available()) : ''), 15000)
  .catch(() => { throw new Error(`nav count "${navCount()}", rows with an update ${available()}`); });
const pick = async (id, value) => { const el = document.getElementById(id); el.value = value; el.dispatchEvent(new Event('change')); await sleep(400); await page(); };
const saved = () => all('#saved tbody tr').map((r) => r.textContent);

//# ^[a-h]- 0-login
await login('__USER__', '__PASSWORD__');
return document.getElementById('who').textContent;

//# ^a-empty 1-page
await page();
check(rows().length === 0, `rows: ${names()}`);
check(document.querySelector('#routers td.empty')?.textContent.includes('No routers'), 'a "No routers" line in the empty table');
check(saved().join() === 'No backups on this server yet', `saved: ${saved()}`);
check(navCount() === '', `count ${navCount()}`);
check(!document.getElementById('queue'), 'no queue shown');
return 'empty page shown';

//# ^b-first-router 1-add
await router('Test router', 'Test client', 'Hall');
return 'RELOAD';

//# ^b-first-router 2-check
await page();
check(names() === 'Test router', `rows: ${names()}`);
check(rows()[0].textContent.includes('updates not checked'), rows()[0].textContent);
check(rows()[0].textContent.includes('none on this server'), 'no backup yet');
btn('Check', rows()[0]).click();
const said = rows()[0].nextElementSibling;
await until('check result', () => /failed/.test(said.textContent) && !/Checking/.test(said.textContent), 90000);
await until('badge', () => rows()[0].textContent.includes('update check failed'), 10000);
check(said.textContent.replace('failed', '').trim().length > 5, `a reason: ${said.textContent}`);
await countFits();
return said.textContent.trim();

//# ^c-filters 1-add
const a = await router('Router A', 'Client A', 'Hall');
await router('Router B', 'Client B', 'Yard');
localStorage.setItem('check-client-a', a.client);
return 'RELOAD';

//# ^c-filters 2-filter
await page();
check(names() === 'Router A,Router B', `all: ${names()}`);
await pick('client', localStorage.getItem('check-client-a'));
await until('client A only', () => names() === 'Router A');
await countFits();
check(!document.getElementById('place'), 'no filter for the location since 0.14.0');
await pick('type', 'switch');
await until('nothing in this filter', () => rows().length === 0);
check(document.querySelector('#routers td.empty')?.textContent.includes('No routers'), 'a "No routers" line');
await countFits();
await pick('type', '');
await pick('client', '');
await until('all again', () => names() === 'Router A,Router B');
await countFits();
return names();

//# ^d-deleted-choice 1-add
const a = await router('Router A', 'Client A', 'Hall');
await router('Router B', 'Client A', 'Hall');
localStorage.setItem('check-router-a', a.id);
return 'RELOAD';

//# ^d-deleted-choice 2-delete-while-open
await page();
const id = localStorage.getItem('check-router-a');
location.hash = `#/updates?device=${id}`;
await until('only router A', () => names() === 'Router A');
await api('DELETE', `devices/${id}`);
// The page asks for updates every 2 seconds and must live with a router that is gone.
await sleep(4500);
check(document.getElementById('routers'), 'table still there');
return 'RELOAD';

//# ^d-deleted-choice 3-after-reload
await page();
await until('falls back to all devices', () => names() === 'Router B');
check(document.getElementById('device').value === 'all', `device choice ${document.getElementById('device').value}`);
return names();

//# ^e-read 1-add
await router('Test router', 'Test client', 'Hall');
// Since 0.7.0 a user sees only the routers ticked for them.
const info = await (await fetch('/api/info', { headers: { 'X-MT-Web': '1' } })).json();
await api('POST', 'users/add', { user: 'viewer', password: 'viewer-Only-2026', group: 'read', routers: info.devices.map((d) => d.id) });
await api('POST', 'logout');
return 'RELOAD';

//# ^e-read 2-as-reader
await login('viewer', 'viewer-Only-2026');
await page();
check(document.getElementById('who').textContent.includes('read only'), document.getElementById('who').textContent);
check(names() === 'Test router', `rows: ${names()}`);
for (const b of ['Install', 'Firmware', 'RSC', 'BACKUP', 'Both', 'Update selected']) check(!btn(b, view()), `no ${b} for a reader`);
check(btn('Check', rows()[0]) && btn('Check all'), 'Check and Check all are there');
check(all('#saved button').length === 0, 'no downloads');
return 'reader sees the page';

//# ^f-queue 1-page
await page();
check(rows().length === 0, `rows: ${names()}`);
const q = await api('GET', 'updates');
check(q.queue === null || Array.isArray(q.queue.steps), `queue from the server: ${JSON.stringify(q.queue)}`);
return `queue ${q.queue ? `with ${q.queue.steps.length} steps` : 'none'}, ${document.getElementById('queue') ? 'shown' : 'not shown'}`;

//# ^f-queue-odd-step 2-shown
const box = document.getElementById('queue');
check(box && box.textContent.includes('Old router'), 'the old queue is shown');
return box.textContent.slice(0, 120);

//# ^g-backups 1-page
await page();
return saved().join(' / ');

//# ^g-backups-missing 2-only-real
const s = saved();
check(s.length === 1 && s[0].includes('real.rsc') && !s.join().includes('missing.rsc'), `saved: ${s}`);
return 'only the file that is there';

//# ^g-backups-empty 2-none
check(saved().join() === 'No backups on this server yet', `saved: ${saved()}`);
return 'none';

//# ^h-checks 1-add
const ids = [];
for (const n of ['Failed', 'Odd state', 'Empty check', 'Available']) ids.push((await router(n, 'Test client', 'Hall')).id);
const t = Math.floor(Date.now() / 1000) - 600;
const update = [{ time: t, error: 'The router did not answer' }, { time: t, state: 'beta-only', installed: '7.20' }, {}, { time: t, state: 'available', installed: '7.20', latest: '7.27', self: true, 'firmware-available': false }];
const devices = Object.fromEntries(ids.map((id, i) => [id, { last: null, seen: null, update: update[i] }]));
return 'RESTART ' + JSON.stringify({ 'state.json': { devices } });

//# ^h-checks 2-badges
if (!loggedIn()) await login('__USER__', '__PASSWORD__');
await page();
const text = (n) => rows().find((r) => r.textContent.includes(n))?.textContent ?? '';
check(text('Failed').includes('update check failed'), text('Failed'));
check(text('Odd state').includes('newest version unknown'), text('Odd state'));
check(text('Empty check').includes('updates not checked'), text('Empty check'));
check(text('Available').includes('RouterOS 7.27 available'), text('Available'));
await countFits();
check(navCount() === '1', `count ${navCount()}`);
return rows().map((r) => r.children[1].textContent).join(' | ');

//# ^demo 0-login
await login('__LOGIN__', '__LOGINPASS__');
await page();
check(rows().length === 5, `rows: ${names()}`);
return names();

//# ^demo 1-count
await until('update checks of the demo', () => available() === 4, 20000);
await countFits();
return `${available()} with an update, count ${navCount()}`;

//# ^demo 2-filters
const clients = [...document.getElementById('client').options].map((o) => o.value).filter(Boolean);
const seen = [];
for (const c of clients) {
  await pick('client', c);
  // Since 0.13.0 the filters do not change the count: it is about all routers.
  await sleep(300);
  check(navCount() === '4', `count ${navCount()} behind the filter`);
  seen.push(`${rows().length}/${navCount() || 0}`);
}
await pick('client', '');
await until('all again', () => rows().length === 5);
await countFits();
return seen.join(' ');

//# ^demo 2b-needs-update
const listed = () => rows().filter((r) => !r.hidden);
const only = document.querySelector('.answers-update');
check(only.querySelector('.n').textContent === '4' && only.getAttribute('aria-pressed') === 'false' && listed().length === 5, 'all are shown first');
only.click();
check(listed().length === 4 && listed().every((r) => /available/.test(r.textContent)) && only.getAttribute('aria-pressed') === 'true', `only with an update: ${listed().length}`);
// What is hidden is not ticked, checked or updated.
btn('Tick all').click();
check(btn('Update selected (4)') && rows().filter((r) => r.querySelector('input').checked).length === 4, 'only what is shown is ticked');
only.click();
check(listed().length === 5 && btn('Update selected (4)'), 'all again');
rows().find((r) => !r.querySelector('input').checked).querySelector('input').click();
check(btn('Update selected (5)'), 'all five ticked');
only.click();
check(btn('Update selected (4)') && btn('Check selected (4)'), 'the hidden one does not count');
await sleep(2500);
check(listed().length === 4, 'stays after a refresh');
await pick('client', [...document.getElementById('client').options].at(-1).value);
check(rows().filter((r) => !r.hidden).length === Number(document.querySelector('.answers-update .n').textContent), 'together with the client');
await pick('client', '');
document.querySelector('.answers-update').click();
btn('Tick all').click();
check(rows().every((r) => !r.hidden && !r.querySelector('input').checked), 'all shown, none ticked');
return 'only 4 of 5';

//# ^demo 3-tick-all
btn('Tick all').click();
await until('all ticked', () => rows().every((r) => r.querySelector('input').checked));
check(btn('Check selected (5)') && btn('Update selected (5)') && !btn('Update selected (5)').disabled, 'buttons count the ticks');
btn('Tick all').click();
await until('none ticked', () => rows().every((r) => !r.querySelector('input').checked));
check(btn('Check all') && btn('Update selected').disabled, 'buttons back');
return 'tick all and back';

//# ^demo 4-check-all
btn('Check all').click();
await sleep(300);
await until('checks done', () => !btn('Check all').disabled && !view().textContent.includes('Checking for updates'), 60000);
await countFits();
return `${available()} with an update after Check all`;
