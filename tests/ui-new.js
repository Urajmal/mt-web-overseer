Steps for ui-check.ps1 -Steps ui-new: the aligned tables, Automatic backups and Security check. The helpers are those of ui-check.js.

//# 00-login
await until("login", () => document.getElementById("login-user"));
document.getElementById("login-user").value = "demo"; document.getElementById("login-password").value = "__PASSWORD__";
await click("Log in");
await until('cards', () => all(".meter").length === 12);

//# 01-tables
// Every table page: the client above each table, no column Client, and every column at the same place in all tables.
const pages = [['interfaces', []], ['wifi', ['WiFi', 'Registered devices', 'LTE']], ['addresses', []], ['bridge', ['Bridges', 'Ports']], ['vlans', ['VLAN interfaces', 'Bridge VLAN table']],
  ['dhcp', ['Pools', 'Servers', 'Networks', 'Leases', 'DHCP client', 'Routes']], ['firewall', ['Filter rules', 'NAT', 'Address lists']], ['forwarding', []],
  ['wireguard', ['WireGuard', 'Peers']], ['netwatch', []], ['scripts', ['Scripts', 'Scheduler']], ['router-users', ['Create & Edit Users', 'Create & Edit Groups', 'Active Users']], ['files', ['Files on device']]];
const said = [];
const probe = document.createElement('i'); probe.style.background = 'var(--accent-soft)'; document.body.append(probe);
const tint = getComputedStyle(probe).backgroundColor; probe.remove();
for (const [key, tabs] of pages) {
  location.hash = `#/${key}`;
  for (const tab of tabs.length ? tabs : ['']) {
    await until(`page ${key}`, () => document.getElementById('view').dataset.section === key);
    if (tab) { await click(tab); await until(`tab ${tab}`, () => all('.tabs [aria-selected=true]')[0]?.textContent === tab); }
    const tables = await until(`tables of ${key} ${tab}`, () => { const t = all('.client-table'); return t.length && !document.getElementById('view').textContent.includes('Waiting for') && t; });
    const where = `${key} ${tab}`;
    const each = tab === 'Registered devices';
    check(all('#view thead th').every((x) => getComputedStyle(x).backgroundColor === tint), `${where}: the first line has a colour`);
    check(tables.every((x) => (each || /^Example /.test(x.querySelector('h2').textContent)) && all('table', x).length === 1), `${where}: a client above each table`);
    check(new Set(tables.map((x) => x.querySelector('h2').firstChild.textContent)).size === tables.length, `${where}: each client once`);
    check(!all('.client-table th').some((x) => x.textContent === 'Client'), `${where}: no column Client`);
    const edges = new Set(all('.client-table tr').filter((r) => !r.hidden).map((r) => [...r.cells].map((c) => { const b = c.getBoundingClientRect(); return `${Math.round(b.left)}-${Math.round(b.right)}`; }).slice(0, -1).join()));
    check(edges.size === 1, `${where}: the columns are not below each other: ${[...edges].join(' | ')}`);
    const row = all('.client-table tbody tr')[0];
    check(Math.abs(row.getBoundingClientRect().right - row.lastElementChild.getBoundingClientRect().right) < 2, `${where}: the row ends with its last cell`);
    check(document.documentElement.scrollWidth <= innerWidth, `${where}: the page is not wider than the window`);
    const cut = all('.client-table td').filter((x) => x.scrollWidth > x.clientWidth + 1).map((x) => x.textContent);
    check(!cut.length, `${where}: text runs into the next column: ${cut.slice(0, 5).join()}`);
    const box = document.querySelector('.aligned');
    if (box.scrollWidth > box.clientWidth) said.push(`${where} +${box.scrollWidth - box.clientWidth}px`);
  }
}
return `scrolls sideways: ${said.join(', ') || 'none'}`;

//# 01b-interfaces
await go('#/interfaces', 'vlan30');
await until('rates', () => /bps/.test(document.querySelector('.client-table tbody').textContent));
await sleep(2500);

//# 01c-nat
await go('#/firewall', 'Address lists');
await click('NAT');
await until('nat', () => document.getElementById('view').textContent.includes('Internet access'));

//# 01d-dhcp
await go('#/dhcp', 'Pools');
await click('Leases');
await until('leases', () => document.getElementById('view').textContent.includes('laptop'));

//# 01e-registered
await go('#/wifi', 'WiFi');
await click('Registered devices');
await row('02:00:5E:20:00:31');

//# 01f-lte
await click('LTE');
await row('Example Mobile');

//# 01g-overview-list
await go('#/overview', 'Branch');
await click('List');
await until('list', () => all('.router-list').length > 1);
await sleep(500);

//# 01h-other-heads
await click('Large');
for (const [key, text, n] of [['updates', 'Saved backups', 2], ['log', 'Only problems', 1], ['users', 'These users can log in', 2]]) {
  await go(`#/${key}`, text);
  const heads = await until(`heads of ${key}`, () => { const x = all('#view thead tr'); return x.length === n && x; });
  check(heads.every((r) => [...r.cells].every((c) => getComputedStyle(c).backgroundColor === tintNow())), key);
}
function tintNow() { const i = document.createElement('i'); i.style.background = 'var(--accent-soft)'; document.body.append(i); const c = getComputedStyle(i).backgroundColor; i.remove(); return c; }

//# 01i-address-list-title
await go('#/basic', 'SI address list');
part('SI address list').scrollIntoView({ block: 'center' });
check(getComputedStyle(part('SI address list').querySelector('.bar')).backgroundColor === getComputedStyle(document.querySelector('.block-title')).backgroundColor, 'the same colour as IP services');

//# 02-timers-empty
await go('#/timers', 'No automatic backups yet');
check(document.getElementById('nav').querySelector('[aria-current]').textContent.trim() === 'Automatic backups', 'in the menu');
check(/0 of 10 used. Time of the server: \d{4}-\d\d-\d\d \d\d:\d\d/.test(document.getElementById('view').textContent), 'the time of the server');

//# 03-timer-form
await click('Add automatic backup');
await until('form', top);
const shownFields = () => all('dialog .field').filter((x) => x.checkVisibility()).map((x) => x.firstChild.textContent.replace(' *', '').trim()).join();
check(shownFields() === 'Name,Repeat,Time of the day,Repeat every,Files and copies for each router,Routers', shownFields());
const every = document.querySelector('.timer-every');
const pickEvery = (v) => { every.value = v; every.dispatchEvent(new Event('input')); };
pickEvery('once');
check(shownFields().includes('Date') && !shownFields().includes('Repeat every'), 'once: ' + shownFields());
pickEvery('month');
check(shownFields().includes('Day of the month'), 'month: ' + shownFields());
pickEvery('week');
check(shownFields().includes('Days of the week') && !shownFields().includes('Date'), 'week: ' + shownFields());
await click('Save', top);
await until('refused', () => top().textContent.includes('Enter a name'));
set('Name', 'Weekly, everything');
for (const box of all('dialog .ticks input')) box.checked = ['Monday', 'Friday'].includes(box.parentElement.textContent);

//# 04-timer-saved
await click('Save', top);
await closed();
const card = await until('card', () => document.querySelector('.timer'));
for (const x of ['Weekly, everything', 'Every week on Monday, Friday at 03:00', 'all, also new ones', 'last 7 .rsc and last 7 .backup of each router', 'Last runnone']) check(card.textContent.includes(x), x);
await click('Add automatic backup');
await until('form', top);
set('Name', 'Office, every night');
const which = all('dialog select')[1];
which.value = 'some'; which.dispatchEvent(new Event('input'));
check(document.querySelector('dialog .picker').checkVisibility(), 'ticks for routers');
all('dialog .pick-routers label').find((x) => x.textContent === 'Office').click();
all('dialog .keep input[type=number]')[0].value = 2;
all('dialog .keep input[type=number]')[1].value = 1;
await click('Save', top);
await closed();
await until('two', () => all('.timer').length === 2);

//# 05-timer-run
const office = () => all('.timer').find((x) => x.textContent.includes('Office, every night'));
for (let n = 0; n < 3; n++) {
  const before = office().textContent;
  await click('Run now', office);
  await until('running', () => office().textContent !== before);
  for (let i = 0; i < 60 && !(office().textContent.includes('1 saved') && !office().textContent.includes('of 1)') && !office().textContent.includes('Starting')); i++) await sleep(500);
  check(office().textContent.includes('1 saved'), 'saved: ' + office().textContent);
}
await until('three copies', () => office().textContent.includes('Copies here3'));

//# 05b-timer-log
const book = () => document.getElementById('timer-log');
check(all('tbody tr', book()).length === 3 && book().textContent.includes('3 made, 0 not made') && book().textContent.includes('BACKUP and RSC saved'), book().textContent);
// All routers: one of them is offline. It is written down once, and not tried again.
const weekly = () => all('.timer').find((x) => x.textContent.includes('Weekly, everything'));
await click('Run now', weekly);
for (let i = 0; i < 100 && !weekly().textContent.includes('failed'); i++) await sleep(500);
for (let i = 0; i < 100 && weekly().querySelector('.bar .badge'); i++) await sleep(500);
check(/\d of \d failed/.test(weekly().textContent) && weekly().textContent.includes('The reason is in the Log below'), weekly().textContent);
const poor = all('tbody tr', book()).filter((r) => r.textContent.includes('Pool house'));
check(poor.length === 1 && poor[0].textContent.includes('not made') && poor[0].cells[5].textContent.length > 10, poor.map((r) => r.textContent).join());
book().scrollIntoView({ block: 'end' });

//# 05c-timer-forget
const log2 = () => document.getElementById('timer-log');
const shut = () => !log2().querySelector('table').checkVisibility();
await click('Close the log', log2);
check(shut(), 'closed');
await click('Open the log', log2);
check(!shut(), 'open again');
await click('Forget', log2);
await until('forgotten', () => shut() && log2().textContent.includes('Empty') && all('.timer').every((x) => x.textContent.includes('Last runnone')));
await sleep(2500);
check(shut() && btn('Forget', log2()).disabled, 'it stays closed');

//# 06-timer-saved-backups
await go('#/updates', 'Saved backups');
await until('files', () => all('#saved tbody tr').filter((r) => r.textContent.includes('Office')).length >= 3);
check(all('#saved tbody tr').every((r) => r.textContent.includes('automatic')), 'marked as automatic');
await go('#/files', 'daily.backup');
check(!document.getElementById('view').textContent.includes('.rsc'), 'nothing stays on the router');

//# 07-timer-change
await go('#/timers', 'Office, every night');
const mine = () => all('.timer').find((x) => x.textContent.includes('Office, every night'));
mine().querySelector('.switch').click();
await until('off', () => mine()?.classList.contains('paused') && mine().textContent.includes('Nextnone'));
await click('Change Office, every night');
await until('form', top);
check(field('Name').value === 'Office, every night' && all('dialog .keep input[type=number]').map((x) => x.value).join() === '2,1', 'filled in');
const rep = document.querySelector('.timer-every');
rep.value = 'month'; rep.dispatchEvent(new Event('input'));
await click('Save', top);
await closed();
await until('changed', () => mine().textContent.includes('Every month on day 1 at 03:00') && mine().classList.contains('paused'));
await click('Remove Office, every night');
check(top().textContent.includes('3 copies stay'), top().textContent);
await click('Remove', () => top().querySelector('.foot'));
await closed();
await until('gone', () => all('.timer').length === 1);

//# 07b-older-backups
// 15 lines, then 35 more with each click on the arrow.
// Two routers at the same time, and in two steps, because a step may take one minute.
window.saveMany = (n) => Promise.all(['demo1', 'demo2'].map(async (device) => {
  for (let i = 0; i < n; i++) {
    const r = await fetch('/api/backup', { method: 'POST', headers: { 'X-MT-Web': '1', 'Content-Type': 'application/json' }, body: JSON.stringify({ device, kind: 'rsc' }) });
    check(r.ok, `backup ${i} of ${device}: ${r.status}`);
  }
}));
await window.saveMany(14);

//# 07b2-older-backups
await window.saveMany(13);
await go('#/updates', 'Saved backups');
const lines = () => all('#saved tbody tr').length;
await until('fifteen', () => lines() === 15);
const total = Number(/newest 15 of (\d+)/.exec(document.querySelector('.older').textContent)[1]);
check(total > 50, 'all are counted: ' + total);
document.querySelector('.older').scrollIntoView({ block: 'end' });

//# 07c-older-backups-open
await click('Show 35 older');
check(all('#saved tbody tr').length === 50 && document.querySelector('.older').textContent.includes('newest 50 of'), 'fifty');
await click('Hide older');
check(all('#saved tbody tr').length === 15, 'fifteen again');
await click('Show 35 older');
document.querySelector('.older').scrollIntoView({ block: 'end' });

//# 08-security
await go('#/security', 'not checked yet');
check(all('.checked').length === 5 && all('.finding').length === 0, 'nothing runs by itself');
const of = (name) => all('.checked').find((x) => x.querySelector('h3').textContent.startsWith(name));
await click('Check', () => of('Branch'));
await until('findings', () => all('.finding', of('Branch')).length > 5);
check(!all('.finding', of('Office')).length, 'only the chosen router');
const text = of('Branch').textContent;
for (const x of ['TCP SynCookies are off', 'MAC WinBox also works on the internet side', 'UPnP is on', 'DNS from the internet (UDP and TCP) is blocked', 'in order', 'winbox is on, on its default port 8291, open to certain addresses', 'Address list admins', '198.51.100.0/24']) check(text.includes(x), x + ': ' + text);

//# 09-security-all
await click('Check all');
for (let i = 0; i < 60 && all('.checked').some((x) => /not checked yet|checking/.test(x.textContent)); i++) await sleep(500);
const pool = all('.checked').find((x) => x.querySelector('h3').textContent.startsWith('Pool house'));
check(pool.textContent.includes('failed') && all('.finding', pool).length === 0, 'an offline router: ' + pool.textContent);
check(all('.checked').filter((x) => all('.finding', x).length > 3).length === 4, 'the four others');
const winbox = all('.finding', all('.checked').find((x) => x.querySelector('h3').textContent.startsWith('Reception'))).find((f) => f.textContent.includes('winbox is on'));
check(winbox.textContent.startsWith('Danger') && winbox.textContent.includes('open to the whole internet'), winbox.textContent);
check(document.documentElement.scrollWidth <= innerWidth, 'not wider than the window');
const links = all('.finding a').map((a) => a.getAttribute('href'));
check(links.length && links.every((x) => x.includes('?device=demo')), links.join());

//# 09b-security-forget
const ofPool = () => all('.checked').find((x) => x.querySelector('h3').textContent.startsWith('Branch'));
await click('Forget', ofPool);
check(!all('.finding', ofPool()).length && ofPool().textContent.includes('not checked yet') && all('.finding').length > 5, 'one is closed, the others stay');
await click('Forget all');
check(!all('.finding').length && btn('Forget all').disabled && !btn('Forget', ofPool()), 'all are closed');
await click('Check', ofPool);
await until('checked again', () => all('.finding', ofPool()).length > 5);

//# 10-menu-fits
check(document.querySelector('#nav').scrollHeight <= document.querySelector('#nav').clientHeight, 'the whole menu fits a window of 900 pixels: ' + document.querySelector('#nav').scrollHeight + ' ' + document.querySelector('#nav').clientHeight);

//# 11-phone-security
await sleep(300);
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');

//# 12-phone-timers
await go('#/timers', 'Weekly, everything');
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');

//# 13-phone-interfaces
await go('#/interfaces', 'vlan30');
const cut = all('.client-table td').filter((x) => x.scrollWidth > x.clientWidth + 1).map((x) => x.textContent);
check(!cut.length, 'text runs into the next column: ' + cut.slice(0, 5).join());
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');
