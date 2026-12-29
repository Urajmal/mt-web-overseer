// Steps for ui-check.ps1. Text above the first step is shared by all steps.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (what, f) => { for (let i = 0; i < 80; i++) { const v = f(); if (v) return v; await sleep(100); } throw new Error(`timeout: ${what}`); };
const all = (q, root = document) => [...root.querySelectorAll(q)];
const top = () => all('dialog').at(-1);
const btn = (text, root = document) => { const seen = all("button", root).filter((b) => !b.hidden); return seen.find((b) => b.textContent.trim() === text) ?? seen.find((b) => b.textContent.trim().startsWith(text) || b.title === text); };
const click = async (text, root) => (await until(`button ${text}`, () => { const b = btn(text, root?.() ?? document); return b && !b.disabled && b; })).click();
const field = (label) => all('.field', top()).find((f) => f.textContent.startsWith(label))?.querySelector('input,select,textarea');
const set = (label, value) => { const el = field(label); if (!el) throw new Error(`no field ${label}`); el.value = value; el.dispatchEvent(new Event('input', { bubbles: true })); };
const go = async (hash, text) => { location.hash = hash; await until(text, () => document.getElementById('view').textContent.includes(text)); };
const row = (text) => until(`row ${text}`, () => all('tbody tr').find((r) => r.textContent.includes(text)));
const check = (ok, what) => { if (!ok) throw new Error(what); };
// Every visible text in the cards has the size of the DNS cards. Headings, badges and code are apart.
const sameText = () => { const odd = all('#view .part :is(p, small, label, dt, dd, input, select, .btn, .choice strong, .where, .banner)').filter((x) => x.checkVisibility() && !x.closest('.mono, .badge, table') && getComputedStyle(x).fontSize !== '13.5px'); check(!odd.length, 'other text size: ' + odd.slice(0, 5).map((x) => `${x.textContent.slice(0, 30)} ${getComputedStyle(x).fontSize}`)); };
// Basic settings: a card by its title, and an Enable or Disable button by its full name.
const part = (title) => all('.part').find((p) => p.querySelector('h2').textContent === title);
const flip = (label) => document.querySelector(`#view button[aria-label="${label}"]`).click();
// Upload, Users and the states in Basic settings.
const give = (name, data) => { const d = new DataTransfer(); d.items.add(new File([data], name)); const p = document.getElementById('upload-file'); p.files = d.files; p.dispatchEvent(new Event('change')); };
const lineOf = (...words) => all('tbody tr').find((r) => words.every((w) => r.textContent.includes(w)));
const usable = (n) => ['Enable', 'Disable'].filter((x) => !document.querySelector(`#view button[aria-label="${x} ${n}"]`).disabled).join();
const status = (n) => { const b = all('.settings tbody tr').find((r) => r.cells[0].textContent === n).cells[1].firstChild; return `${b.textContent} ${b.className}`; };
const allBytes = Uint8Array.from({ length: 200000 }, (_, i) => i % 256);
const closed = () => until('dialogs closed', () => !top());
// How many routers the demo has now: the steps before add one.
const routerCount = () => all('#device option').length - 1;

//# 00-login
await until("login", () => document.getElementById("login-user"));
check(getComputedStyle(document.querySelector("aside")).display === "none", "nothing but the login");
check(document.title === 'Log in - MikroTik Web Overseer', 'login tab title: ' + document.title);
check(document.querySelector('#login h1')?.textContent === 'MikroTik Web Overseer', 'login heading');
const type = (id, v) => { document.getElementById(id).value = v; };
type("login-user", "demo"); type("login-password", "wrong-password");
await click("Log in");
await until("refused", () => document.getElementById("login").textContent.includes("Wrong username or password"));

//# 01-overview
await until("login", () => document.getElementById("login-user"));
document.getElementById("login-user").value = "demo"; document.getElementById("login-password").value = "__PASSWORD__";
await click("Log in");
// The browser remembers the size of the cards from the last run: start with large, the size a new browser gets.
const large = await until('sizes', () => btn('Large'));
if (large.getAttribute('aria-pressed') !== 'true') large.click();
await until('cards', () => all(".meter").length === 12);
check(!document.getElementById('demo').hidden, 'DEMO badge');
check(document.title.endsWith(' - MikroTik Web Overseer'), 'tab title: ' + document.title);
const brand = document.querySelector('aside .brand span');
check(brand.textContent === 'MikroTik Web Overseer', 'sidebar name');
check(brand.offsetHeight <= 3.2 * parseFloat(getComputedStyle(brand).fontSize), 'sidebar name at most two lines, as the old name: ' + brand.offsetHeight + 'px');
await until('offline', () => document.querySelector('.device.offline'));
await until('update checks', () => /\d|!/.test(document.querySelector('#nav a.pinned .count')?.textContent ?? ''));
await sleep(1000);
// 0.8.0: the cards show no connection label and no update state; the Updates page does.
check(all('.device').every((d) => !/available|up to date|not checked|WireGuard/.test(d.textContent)), 'no label and no update state on the cards');
check(all('.device .wg').map((x) => x.closest('.device').querySelector('h2').textContent).join() === 'Office,Workshop', 'WG only on the routers behind WireGuard: ' + all('.device .wg').length);
const broken = await until('red number next to Overview', () => { const b = document.querySelector('#nav a[data-key=overview] .count.broken'); return b && !b.hidden && b; });
check(broken.textContent === String(all('.device.offline, .device.problem').length) && broken.title.includes('Pool house'), `red number ${broken.textContent}: ${broken.title}`);
const tools = all('.device')[0].querySelector('.actions');
check(['Connect', 'Restart', 'Shutdown', 'Device settings', 'Copy address', 'Rename', 'Remove'].every((x) => tools.textContent.includes(x) || tools.querySelector(`[aria-label="${x}"],[title="${x}"]`)), 'Rename and Remove next to Connect: ' + tools.textContent);

check(all('.device').length === 5 && !all('.client').length && !btn('Rename client Example Bakery'), 'five cards in one grid, no heading with icons above them');
const same = (cards) => new Set(cards.map((d) => { const b = d.getBoundingClientRect(); return `${Math.round(b.width)}x${Math.round(b.height)}`; }));
check(same(all('.device')).size === 1, 'all cards have the same size: ' + [...same(all('.device'))].join());
const nameSize = (q) => parseFloat(getComputedStyle(all('.device')[0].querySelector(q)).fontSize);
check(nameSize('.of') <= 12 && nameSize('.of') < nameSize('h2'), 'small client name');
for (const x of ['Example Bakery', 'Town', 'RB5009UG+S+', '7.26', 'Uptime', 'Temperature', 'CPU', 'Memory', 'Disk']) check(all('.device')[0].textContent.includes(x), x);
check(document.querySelector('.device.offline').textContent.includes('Last seennever'), 'last seen');
// Cloud address and Public IP from IP Cloud, right after RouterOS, inside the card.
const fact = (card, k) => { const dt = all('dt', card).find((x) => x.textContent === k); return dt?.nextElementSibling; };
for (const [name, cloud, ip] of [['Branch', 'demob7a1.sn.mynetname.net', '203.0.113.24'], ['Reception', 'demob7a2.sn.mynetname.net', '203.0.113.57'], ['Office', 'off', 'unknown'], ['Workshop', 'off', 'unknown']]) {
  const card = all('.device').find((d) => d.querySelector('h2').textContent === name);
  const [c, p] = [fact(card, 'Cloud address'), fact(card, 'Public IP')];
  check(c?.textContent === cloud && p?.textContent === ip, `${name}: Cloud address ${c?.textContent}, Public IP ${p?.textContent}`);
  check(c.previousElementSibling.previousElementSibling.previousElementSibling.textContent === 'RouterOS', `${name}: after RouterOS`);
  for (const x of [c, p]) check(x.getBoundingClientRect().right <= card.getBoundingClientRect().right + 0.5, `${name}: ${x.textContent} inside the card`);
}
check(!fact(document.querySelector('.device.offline'), 'Cloud address'), 'never reached: no Cloud lines');
document.getElementById('theme').title === 'Use light theme' && document.getElementById('theme').click();
return all('.badge.good').length + ' online';

//# 01ab-cloud-search
const find = document.querySelector('#view input[type=search]');
const typeSearch = (v) => { find.value = v; find.dispatchEvent(new Event('input', { bubbles: true })); };
typeSearch('203.0.113');
const visible = () => all('.device').filter((d) => d.offsetParent).map((d) => d.querySelector('h2').textContent).sort().join();
await until('search by public IP', () => visible() === 'Branch,Reception');
typeSearch('demob7a1');
await until('search by Cloud address', () => visible() === 'Branch');
typeSearch('');
await until('all again', () => all('.device').filter((d) => d.offsetParent).length === 5);
return visible();

//# 01ac-online-offline
const names = () => all('.device').filter((d) => d.offsetParent).map((d) => d.querySelector('h2').textContent).sort().join();
const answers = (k) => document.querySelector(`.answers-${k}`);
const pick = (id, text) => { const el = document.getElementById(id); el.value = [...el.options].find((o) => o.textContent.startsWith(text)).value; el.dispatchEvent(new Event('change')); };
const total = names();
check(total.split(',').length === 5 && answers('offline').querySelector('.n').textContent === '1' && answers('online').querySelector('.n').textContent === '4', 'counts on the buttons');
answers('offline').click();
check(names() === 'Pool house' && answers('offline').getAttribute('aria-pressed') === 'true', 'only offline: ' + names());
answers('online').click();
check(names() === 'Branch,Office,Reception,Workshop' && answers('offline').getAttribute('aria-pressed') === 'false', 'only online: ' + names());
// Together with the filter at the top right.
pick('type', 'Switch');
await until('no online switch', () => names() === '' && document.getElementById('view').textContent.includes('No router is online here.'));
answers('offline').click();
check(names() === 'Pool house', 'the offline switch: ' + names());
pick('type', 'All');
await until('all offline', () => names() === 'Pool house' && all('.device').length === 5);
// Every 3 seconds the states are read again. The choice stays.
await sleep(3500);
check(names() === 'Pool house', 'stays after a refresh');

//# 01ad-online-offline-off
document.querySelector('.answers-offline').click();
await until('all again', () => all('.device').filter((d) => d.offsetParent).length === 5);

//# 01aa-nav-pinned
const first = document.querySelector('#nav a');
check(first.textContent.trim().startsWith('Updates and backups') && first.classList.contains('pinned'), `first entry: ${first.textContent}`);
check(first.parentElement.classList.contains('pinned-group') && document.querySelectorAll('#nav a')[1].querySelector('.grow').textContent.trim() === 'Overview', 'own block, Overview next');
check(getComputedStyle(first).borderTopStyle === 'solid' && getComputedStyle(first).fontWeight >= 600, 'marked');
// The cut-off queue from ui-check.ps1 is not dismissed yet, so the count says "!".
await until('count', () => first.querySelector('.count')?.textContent === '!');
check(first.getAttribute('aria-label').includes('interrupted'), first.getAttribute('aria-label'));

//# 01a-cut-notice
const notice = await until('notice of the cut queue', () => document.getElementById('cut-notice'));
check(notice.textContent.includes('because this program stopped. Not continued.'), 'says why it stopped');
check(notice.textContent.includes('1 updated, 1 result unknown, 1 not started'), `counts: ${notice.textContent}`);

//# 01a2-cut-queue
await go('#/updates', 'Saved backups');
const q = await until('queue', () => document.getElementById('queue'));
check(document.getElementById('queue-counts').textContent.includes('1 of 3 done: 1 updated, 1 result unknown, 1 not started'), 'counts in the heading');
check(q.textContent.includes('because this program stopped. Not continued.') && q.textContent.includes('Nothing is resumed by itself'), 'stopped, not continued');
const workshop = all('#queue tr').find((r) => r.textContent.includes('Workshop'));
check(workshop.textContent.includes('result unknown') && all('#queue tr').find((r) => r.textContent.includes('Reception')).textContent.includes('not started'), 'unknown and not started');
for (let i = 0; i < 30 && !document.querySelector('#queue .now'); i++) await sleep(500);
check(document.querySelector('#queue .now')?.textContent.includes('now 6.49.18, checked'), 'the version of the last check');

//# 01a3-dismiss
await go('#/overview', 'Branch');
await click('Dismiss', () => document.getElementById('cut-notice'));
await until('gone', () => !document.getElementById('cut-notice'));
await go('#/interfaces', 'vlan30');
await go('#/overview', 'Branch');
await sleep(1500);
check(!document.getElementById('cut-notice'), 'stays dismissed');
// Now the count shows the routers with an update waiting, as the cards do.
const waiting = 4;  // as at the start: the cards no longer show it
const count = await until('number', () => /^\d+$/.test(document.querySelector('#nav a.pinned .count').textContent) && document.querySelector('#nav a.pinned .count'));
check(Number(count.textContent) === waiting && waiting > 0 && !count.hidden, `count ${count.textContent}, cards ${waiting}`);
check(getComputedStyle(count).backgroundColor !== getComputedStyle(document.querySelector('.badge.bad') ?? document.body).backgroundColor, 'not red');
return `${waiting} with updates`;

//# 01b-filters
const seen = () => all('.device').filter((d) => d.offsetParent).map((d) => d.querySelector('h2').textContent).join();
const pick = (id, text) => { const el = document.getElementById(id); el.value = [...el.options].find((o) => o.textContent === text).value; el.dispatchEvent(new Event('change')); };
const find = (v) => { const el = document.querySelector('main input[type=search]'); el.value = v; el.dispatchEvent(new Event('input')); };
find('rb952'); check(seen() === 'Workshop,Reception', `by model: ${seen()}`);
find('lake recep'); check(seen() === 'Reception', `by two words: ${seen()}`);
find('nothing like this'); check(document.body.textContent.includes('No router matches'), 'nothing found');
find('');
pick('client', 'Example Hotel'); await until('one client', () => seen() === 'Reception,Pool house');
await sleep(500);
check(document.querySelector('#nav a.pinned .count').textContent === '4', 'the updates of all routers are counted, also behind a filter: ' + document.querySelector('#nav a.pinned .count').textContent);
check(!document.getElementById('place') && !document.querySelector('header').textContent.includes('All locations'), 'no filter for the location');
pick('client', 'All clients'); await until('all', () => all('.device').length === 5);

//# 01c-test-selected
all('.pick-one')[0].click(); all('.pick-one')[4].click();
await click('Test selected (2)');
await until('results', () => top().textContent.includes('Finished.'));
check(all('tr', top()).length === 2 && top().querySelector('.good') && top().querySelector('.bad'), 'one good and one bad');

//# 01d-router-page
await click('Close', top);
await closed();
all('.pick-one').filter((x) => x.checked).forEach((x) => x.click());
all('.device a.open')[2].click();
await until('router page', () => all('.tile').length === 16 && document.querySelector('.device.online'));
check(document.getElementById('title').textContent === 'Overview' && document.getElementById('selected').textContent.includes('Workshop \u00b7 Example Garage') && document.title.startsWith('Workshop - ') && document.body.textContent.includes('encrypted only by the tunnel'), 'title and warning');

//# 01d2-router-tile
const tile = all('.tile')[0];
check(tile.textContent.trim() === 'Updates and backups' && !all('.tile.pinned').length, `first tile: ${tile.textContent}`);
check(new Set(all('.tile').map((t) => getComputedStyle(t).backgroundColor + getComputedStyle(t).borderColor)).size === 1, 'no tile is marked');
check(all('.tile').every((t) => t.offsetHeight <= 34), 'small tiles: ' + tile.offsetHeight);
for (const [hash, text] of [['#/log', 'Only problems'], ['#/files?device=demo3', 'daily.backup'], ['#/site', 'In use now']]) {
  await go(hash, text);
  const chip = document.getElementById('selected');
  check(hash.includes('demo3') ? !chip.hidden && chip.textContent.includes('Workshop') : chip.hidden, `selected router on ${hash}: ${chip.textContent}`);
}

//# 01d3-cert-v6
await go('#/overview?device=demo4', 'Reception');
await until('online', () => document.querySelector('.device.online'));
const v6 = await until('button', () => document.getElementById('router-cert'));
check(v6.disabled && document.getElementById('router-cert-why').textContent.includes('RouterOS 6'), 'disabled with its reason');

//# 01d4-cert-dialog
await go('#/overview?device=demo1', 'Office');
await until('online', () => document.querySelector('.device.online'));
await click('Replace HTTPS certificate');
await until('dialog', () => document.getElementById('cert-file'));
const put = (id, text, name) => { const dt = new DataTransfer(); dt.items.add(new File([text], name)); const el = document.getElementById(id); el.files = dt.files; el.dispatchEvent(new Event('change')); };
put('cert-file', __CERT__, 'router.pem');
put('key-file', __KEY__, 'router.key');
await click('Check files', top);
const print = await until('fingerprint', () => document.getElementById('cert-print'));
check(/^[0-9a-f]{64}$/.test(print.textContent), print.textContent);
check(top().textContent.includes('mt-overseer will report a changed certificate'), 'warns about other programs');
return print.textContent.slice(0, 16);

//# 01d5-cert-done
await click('Replace on Office', top);
const log = await until('steps', () => all('#cert-steps li', top()).length > 4 && document.getElementById('cert-steps'));
const lines = all('li', log).map((l) => l.textContent);
check(lines.some((l) => l.includes('serves the new certificate \u2714')) && lines.at(-1).includes('trusts the new fingerprint'), lines.join(' | '));
await click('Close', top);
await closed();
await sleep(3500);
await until('still online', () => document.querySelector('.device.online') && !document.querySelector('.device.problem'));
return lines.length + ' steps';

//# 01d6-cert-log
await go('#/log', 'HTTPS certificate replaced');
const search = document.querySelector('main input[type=search]');
search.value = 'certificate replaced'; search.dispatchEvent(new Event('input'));
const entry = await row('HTTPS certificate replaced');
check(entry.textContent.includes('Office') && entry.textContent.includes('serves the new certificate') && !entry.textContent.includes('BEGIN'), entry.textContent);

//# 01e-cannot-connect
await go('#/overview', 'Pool house');
await click('Connect', () => document.querySelector('.device.offline'));
await until('reason', () => top()?.textContent.includes('cannot be reached'));
await click('Close', top);

//# 01e2-type-filter
const names = () => all('.device').map((d) => d.querySelector('h2').textContent).join();
const pick = (id, text) => { const el = document.getElementById(id); el.value = [...el.options].find((o) => o.textContent === text).value; el.dispatchEvent(new Event('change')); };
await closed();
check([...document.getElementById('type').options].map((o) => o.textContent).join() === 'All types,Router,Access point,Switch', 'the types');
pick('type', 'Access point'); await until('access points', () => names() === 'Branch,Reception');
pick('type', 'Switch'); await until('switches', () => names() === 'Pool house');
pick('type', 'All types'); await until('all', () => all('.device').length === 5);

//# 01e3-equal-names
await click('Add device');
await until('form', top);
set('Device type', 'ap'); set('Device name', 'branch'); set('Client', 'Example Garage'); set('Location', 'Town'); set('IP address', '127.0.0.1'); set('Port', '2'); set('Router username', 'x'); set('Password', 'y');
await click('Save', top);
await click('Save anyway', top);
await closed();

//# 01e4-equal-names-filter
const pick = (id, text) => { const el = document.getElementById(id); el.value = [...el.options].find((o) => o.textContent === text).value; el.dispatchEvent(new Event('change')); };
const options = () => [...document.getElementById('device').options].map((o) => o.textContent);
await until('six', () => all('.device').length === 6);
check(options().join() === 'All devices,Office,Branch (2),Workshop,Reception,Pool house', 'equal names once: ' + options());
pick('device', 'Branch (2)');
await until('both', () => all('.device').length === 2);
check(document.getElementById('selected').textContent.includes('Branch (2)') && document.getElementById('device').selectedOptions[0].textContent === 'Branch (2)', 'the group is shown');
await go('#/interfaces', 'lte1');
check(!document.querySelector('tbody').textContent.includes('Office'), 'the group is also the choice on the other pages');
await go('#/overview?device=demo2', 'Router name');
await until('one of them', () => document.getElementById('device').selectedOptions[0].textContent === 'Branch, Example Bakery, Harbour');
pick('device', 'All devices');
await until('all six', () => all('.device').length === 6);
await click('Remove', () => all('.device').find((d) => d.querySelector('h2').textContent === 'branch'));
await click('Remove device', top);
await closed();

//# 01e5-fold-menu
await until('five', () => all('.device').length === 5);
const aside = document.querySelector('aside');
const fold = document.getElementById('fold');
const wide = aside.offsetWidth;
check(fold.getBoundingClientRect().bottom > innerHeight - 20 && fold.getBoundingClientRect().bottom <= innerHeight, 'the button is at the bottom');
// The menu slides: there are widths between open and folded.
const slide = async () => { const seen = []; for (const t = performance.now(); performance.now() - t < 400;) { await sleep(15); seen.push(aside.offsetWidth); } return seen; };
const lines = () => all('.brand span, #nav .grow').map((x) => Math.round(x.getBoundingClientRect().height)).join();
const linesBefore = lines();
fold.click();
check(lines() === linesBefore, `names wrap in another way while folding: ${linesBefore} / ${lines()}`);
const seen = await slide();
check(seen.some((w) => w > 60 && w < wide - 10), 'the menu slides: ' + seen);
check(!document.body.classList.contains('folding'), 'the animation has ended');
check(aside.offsetWidth <= 56 && aside.offsetWidth < wide && all('#nav a svg').every((i) => i.getBoundingClientRect().width > 10), 'only icons: ' + aside.offsetWidth);
check(!all('#nav .grow').some((x) => x.checkVisibility()) && document.querySelector('#nav a[data-key=dhcp]').title === 'DHCP, DNS & Routes', 'names as tooltips');
await go('#/dhcp', 'lan-pool');
check(aside.offsetWidth <= 56 && localStorage.getItem('menu') === 'folded', 'stays folded');

//# 01e6-unfold-menu
document.getElementById('fold').click();
await sleep(60);
check(document.querySelector('aside').offsetWidth < 200, 'the menu slides open');
await until('open', () => !document.body.classList.contains('folding'));
check(document.querySelector('aside').offsetWidth > 150 && all('#nav .grow').every((x) => x.checkVisibility()), 'open again');
check(document.querySelector('#nav').scrollHeight <= document.querySelector('#nav').clientHeight, 'the whole menu fits a window of 900 pixels');

//# 01f-clients
await go('#/overview', 'Branch');
await click('List');
await click('Rename client Example Garage');
set('Client name', 'Example Mill');
await click('Save', top);
await closed();
await until('renamed', () => document.body.textContent.includes('Example Mill'));
await click('Remove client Example Hotel');
check(top().textContent.includes('Reception, Pool house') && top().textContent.includes('Nothing changes on the routers'), 'says what will happen');
await click('Cancel', top);
await closed();
await click('Large');

//# 02-interfaces
await go('#/interfaces', 'vlan30');
await until('rates', () => /bps/.test(document.querySelector('tbody').textContent));
check(all('thead th').slice(0, 3).map((x) => x.textContent).join() === 'Location,Device,Name', 'location and device, without the client');
// Every client has a table of its own with the whole head, also while a search hides lines.
const shown = () => all('#view table').filter((x) => x.checkVisibility());
const owners = () => all('.client-table').filter((x) => x.checkVisibility()).map((x) => x.querySelector('h2').firstChild.textContent);
const heads = () => new Set(shown().map((x) => [...x.tHead.rows[0].cells].map((c) => c.textContent).join())).size;
check(owners().join() === [...new Set(owners())].join() && owners().length === 3 && !owners().some((x) => x.includes('+')) && heads() === 1, 'a table for each client: ' + owners());
check(shown()[0].tHead.textContent.includes('Last 2 minutes') && !all('.client-start').length, 'with the whole head, and no border line');
const look = document.querySelector('#view input[type=search]');
look.value = 'ether2'; look.dispatchEvent(new Event('input'));
check(owners().length > 0 && owners().length === shown().length, 'also in a search');
look.value = 'no such text'; look.dispatchEvent(new Event('input'));
check(shown().length === 1 && shown()[0].textContent.includes('Nothing matches the search'), 'one empty table when nothing matches');
look.value = 'town'; look.dispatchEvent(new Event('input'));
check(all('tbody tr:not([hidden])').every((r) => r.cells[0].textContent === 'Town'), 'the search finds a location');
look.value = ''; look.dispatchEvent(new Event('input'));
const before = document.querySelector('polyline.rx').getAttribute('points');
await sleep(9000);
check(before !== document.querySelector('polyline.rx').getAttribute('points'), 'graph moves');
return all('tbody tr').length + ' rows';

//# 02b-wifi
await go('#/wifi', 'Branch guests');
await row('Open guests');
check((await row('Branch guests')).textContent.includes('2.4 GHz ax'), 'band of the master');
check(!document.body.textContent.includes('Pass-word'), 'no passphrase in the list');

//# 02c-wifi-edit
await click('Edit', () => all('tbody tr').find((r) => r.textContent.includes('Branch guests')));
await until('form', top);
set('SSID', 'Summer guests'); set('Country', 'Austria');
await click('Review change', top);
await click('Apply on Branch', top);
await closed();
await row('Summer guests');

//# 02d-passphrase
await click('Passphrase', () => all('tbody tr').find((r) => r.textContent.includes('wifi2')));
await until('loaded', () => document.getElementById('pass-now'));
check(document.getElementById('pass-now').type === 'password', 'hidden first');
await click('Show', top);
check(document.getElementById('pass-now').value === 'home-Pass-word' && top().textContent.includes('Also used by wifi1'), 'passphrase and who shares it');

//# 02e-passphrase-change
set('New passphrase', 'another-Pass-word');
await click('Change passphrase', top);
await until('confirm', () => all('dialog').length === 2);
check(top().textContent.includes('wifi2, wifi1 are cut off') && !top().textContent.includes('another-Pass'), 'says what happens');
await click('Change on Branch', top);
await closed();

//# 02f-registered
await click('Registered devices');
await row('02:00:5E:10:00:21');
await row('02:00:5E:20:00:31');
await until('all routers asked', () => !document.getElementById('view').textContent.includes('Waiting for'));
await until('the last message is gone', () => !document.querySelector('.toast'));
{
  const own = all('.device-table');
  check(own.length >= 2 && own.every((x) => x.querySelector('h2') && all('table', x).length === 1), 'every router has a table of its own');
  const branch = own.find((x) => x.querySelector('h2').textContent.startsWith('Branch'));
  check(branch.textContent.includes('1.2 Gbps') && branch.textContent.includes('-52 dBm') && !branch.textContent.includes('02:00:5E:20'), 'only its own devices');
  check(new Set(own.map((x) => [...x.querySelector('thead tr').cells].map((c) => c.textContent).join())).size === 1 && !branch.textContent.includes('Last activity'), 'the same columns for every router');
  check(!own.some((x) => x.querySelector('h2').textContent.startsWith('Office')), 'a router without WiFi has no table');
  const search = document.querySelector('#view input[type=search]');
  const find = (v) => { search.value = v; search.dispatchEvent(new Event('input', { bubbles: true })); return own.filter((x) => x.checkVisibility()).length; };
  check(find('5E:10:00:22') === 1 && find('nobody has this') === 0 && document.getElementById('view').textContent.includes('Nothing matches'), 'search');
  check(find('') === own.length, 'all again');
}

//# 02g-lte
await click('LTE');
await row('Example Mobile');
check(document.body.textContent.includes('-67 dBm'), 'signal');

//# 03-addresses
await go('#/addresses', '10.30.20.1/24');

//# 04-bridge
await go('#/bridge', 'rstp');

//# 05-vlans
await go('#/vlans', 'Guests');
await click('Bridge VLAN table');
await until('vlan table', () => all('th').some((t) => t.textContent === 'Tagged ports'));

//# 06-pool-form
await go('#/dhcp?device=demo1', 'lan-pool');
await click('Edit', () => document.querySelector('tbody tr'));
await until('form', top);
check(field('Ranges').value === '192.168.10.100-192.168.10.199', 'old range');
set('Ranges', '192.168.10.50-192.168.10.199');

//# 07-pool-confirm
await click('Review change', top);
await until('confirm', () => all('dialog').length === 2);
check(/192\.168\.10\.100-192\.168\.10\.199.*192\.168\.10\.50-192\.168\.10\.199/.test(top().textContent), 'old and new');

check(top().querySelector('.tunnel')?.textContent.includes('Office is reached through WireGuard') && top().textContent.includes('addresses of the tunnel network'), 'warning for a router behind WireGuard');

//# 08-pool-saved
await click('Apply on Office', top);
await closed();
await row('192.168.10.50-192.168.10.199');
const r = await (await fetch('/api/rows/pool?device=demo1', { headers: { 'X-MT-Web': '1' } })).json();
check(r.results[0].rows[0].ranges === '192.168.10.50-192.168.10.199', 'kept on the router');

//# 09-leases
await go('#/dhcp', 'Branch');
await click('Leases');
await click('Make static');
await click('Make static on Office', top);
await closed();

//# 10-dns
check(all('[role=tab]').map((t) => t.textContent).join() === 'Pools,Servers,Networks,Leases,DHCP client,DNS,Routes', 'tabs: ' + all('[role=tab]').map((t) => t.textContent));
check(!document.querySelector('#nav a[data-key=dns], #nav a[data-key=scheduler]'), 'no menu entries of their own any more');
await go('#/dns', '1.1.1.1');
check(location.hash === '#/dhcp' && document.querySelector('[role=tab][aria-selected=true]').textContent === 'DNS', 'an old link opens the tab: ' + location.hash);
check(all('.client-cards').length === 3 && all('.client-cards h2').some((x) => x.textContent === 'Office - Town - Example Bakery'), 'the cards of each client together');
check(getComputedStyle(document.querySelector('#view .device dt')).fontSize === '13.5px', 'the text size that other pages follow');

//# 10b-dns-static
await click('Edit', () => all('.device').find((d) => d.textContent.includes('Office')));
await until('form', top);
const fixed = await until('static', () => { const x = all('#dns-static input', top()); return x.length && x; });
check(fixed.length === 3 && fixed.every((x) => x.readOnly) && fixed[0].value.startsWith('router.lan = 192.168.'), 'static addresses: ' + fixed.map((x) => x.value));
check(document.querySelector('#dns-static').getBoundingClientRect().top > all('label', top()).find((x) => x.textContent.includes('Answer requests')).getBoundingClientRect().bottom, 'below Answer requests');
top().querySelector('#dns-static').scrollIntoView({ block: 'center' });

//# 10b-dns-arnes
const boxes = () => all('.items:not(#dns-static) input', top()).map((x) => x.value).join();
await click('Apply Arnes DNS Servers', top);
check(boxes() === '193.2.1.66,193.2.1.72', 'both servers: ' + boxes());
await click('Add another', top);
all('.items:not(#dns-static) input', top()).at(-1).value = '9.9.9.9';
await click('Review change', top);
await until('review', () => top().textContent.includes('193.2.1.66,193.2.1.72,9.9.9.9'));
all('dialog').forEach((d) => d.close());

//# 10c-location-line
const placeLines = () => all('tbody tr.new-place').filter((r) => !r.hidden);
location.hash = '#/interfaces';
await until('a line', () => placeLines().length);
check(placeLines().length === 1 && getComputedStyle(placeLines()[0].cells[0]).borderTopColor !== getComputedStyle(placeLines()[0].nextElementSibling.cells[0]).borderTopColor, 'one line, between Town and Harbour of the same client: ' + placeLines().length);
const search = document.querySelector('input[type=search]');
search.value = 'branch'; search.dispatchEvent(new Event('input'));
check(!placeLines().length, 'no line above the only location');
search.value = ''; search.dispatchEvent(new Event('input'));
check(placeLines().length === 1, 'the line is back');
await go('#/firewall', 'Guests stay out');
check(!placeLines().length, 'not in the filter rules');
await go('#/dhcp', 'Pools');
await click('DNS');
await until('cards', () => document.querySelector('.device') && btn('Edit'));

//# 11-dns-error
await click('Edit', () => document.querySelector('.device'));
await until('form', top);
await click('Add another', top);
all('.items input', top()).at(-1).value = 'not-an-ip';
await click('Review change', top);
await click('Apply on Office', top);
await until('router error', () => top().textContent.includes('invalid value for argument servers'));

//# 11b-dhcp-client
all('dialog').reverse().forEach((d) => d.close());
await click('DHCP client');
await row('100.64.10.7/24');
check(['DHCP server', 'Primary DNS', 'Default route'].every((x) => all('th').some((t) => t.textContent === x)), 'named columns');
check(!all('tbody button').length, 'only shown');

//# 11c-routes
await click('Routes');
await row('Warehouse');
check(all('th').some((t) => t.textContent === 'Destination'), 'named columns');
check(!all('tbody tr').filter((r) => r.textContent.includes('dynamic')).some((r) => r.querySelector('button')), 'routes of the router itself stay');
const add = btn('Add route');
check(add.classList.contains('primary') && add.getBoundingClientRect().right > innerWidth - 40, 'blue button on the right');
add.click();
await until('form', top);
set('Destination', '172.20.0.0/16'); set('Gateway', '192.168.10.9'); set('Comment', 'Branch office');
await click('Review change', top);
await until('confirm', () => top().textContent.includes('wrong way'));
await click('Apply on Office', top);
await closed();

//# 11c2-route-edited
await row('Branch office');
await click('Edit', () => all('tbody tr').find((r) => r.textContent.includes('Branch office')));
await until('form', top);
set('Distance', '20');
await click('Review change', top);
await click('Apply on Office', top);
await closed();
await until('edited', () => /172\.20\.0\.0\/16.*20/.test(all('tbody tr').find((r) => r.textContent.includes('Branch office'))?.textContent));
await click('Remove', () => all('tbody tr').find((r) => r.textContent.includes('Branch office')));
await click('Remove from Office', top);
await closed();
await until('gone', () => !document.querySelector('tbody').textContent.includes('Branch office'));

//# 11d-resources
await go('#/resources', 'RB5009UG+S+');
check(all('.device h2').some((x) => x.textContent === 'Office - Town - Example Bakery'), 'name, location and client');
await until('all routers', () => all('#view .device').length >= 3);
const box = all('#view .device')[0];
check(box.querySelectorAll('.meter').length === 3, 'CPU, memory and disk as bars');
for (const x of ['RouterOS', 'Uptime', 'CPU cores', '1400 MHz', 'Architecture', '2,381,920', 'MiB']) check(box.textContent.includes(x), x);
check(!btn('Edit'), 'nothing to change');

//# 12-firewall
await go('#/firewall', 'Guests stay out');

//# 13-firewall-moved
await go('#/firewall?device=demo1', 'Guests stay out');
await until('one device', () => all('tbody tr:not([hidden])').length === 7);
check(all('tbody tr')[2].offsetHeight <= 30 && all('tbody tr')[0].offsetHeight <= 44, 'compact rows: ' + all('tbody tr').map((r) => r.offsetHeight));
await click('Move up', () => all('tbody tr')[2]);
await click('Move on Office', top);
await closed();
await until('moved', () => all('tbody tr')[1].textContent.includes('Ping'));

//# 13b-address-lists
check(all('[role=tab]').map((t) => t.textContent).length === 3, 'three tabs');
await click('Address lists');
await row('203.0.113.200');
await click('Add address list entry');
await until('form', top);
set('List', 'admins'); set('Address', '192.0.2.77'); set('Comment', 'New admin');
await click('Review change', top);
await until('confirm', () => top().textContent.includes('Rules that use this list'));
await click('Apply on Office', top);
await closed();
await click('Remove', () => all('tbody tr').find((r) => r.textContent.includes('192.0.2.77')));
await click('Remove from Office', top);
await closed();
await until('gone', () => !document.querySelector('tbody').textContent.includes('192.0.2.77'));
check(!btn('Remove', all('tbody tr').find((r) => r.textContent.includes('dynamic'))), 'dynamic entries stay');

//# 13b2-nat
await click('NAT');
await row('Internet access');
check(all('thead th').map((t) => t.textContent).filter(Boolean).join().startsWith('#,Comment,Chain,Out interface list,Out interface,Action,Protocol'), 'columns: ' + all('thead th').map((t) => t.textContent));
await click('New NAT Rule');
await until('form', top);
check(btn('New NAT Rule').classList.contains('primary') && top().textContent.includes('New NAT Rule'), 'blue button and title');
set('Chain', 'srcnat'); set('Out interface', 'ether1'); set('Source address', '10.30.10.0/24'); set('Comment', 'Guests out');

//# 13b3-nat-added
await click('Review change', top);
await click('Apply on Office', top);
await closed();
await row('Guests out');
await click('Move up', () => all('tbody tr').find((r) => r.textContent.includes('Guests out')));
await click('Move on Office', top);
await closed();
await until('moved', () => all('tbody tr')[1].textContent.includes('Guests out'));
await click('Disable', () => all('tbody tr')[1]);
await click('Disable on Office', top);
await closed();
await until('off', () => all('tbody tr')[1].classList.contains('off'));
await click('Remove', () => all('tbody tr')[1]);
await click('Remove from Office', top);
await closed();
await until('gone', () => !document.querySelector('tbody').textContent.includes('Guests out'));

//# 13c-filter-rules
await click('Filter rules');
await until('rules', () => all('tbody tr:not([hidden])').length === 7);

//# 14-rule-form
await click('Edit', () => all('tbody tr')[5]);
await until('form', top);
top().querySelector('details').open = true;
check(top().textContent.includes('connection-nat-state=!dstnat'), 'other matchers shown');

//# 15-forward-form
top().close();
await go('#/forwarding', 'NAS');
await click('Add port forward');
await until('form', top);
set('Name', 'Web server'); set('Outside port', '8080'); set('Inside address', '192.168.10.30'); set('Inside port', '80'); set('Incoming interface', 'ether1');

//# 16-forward-added
await click('Review change', top);
await click('Apply on Office', top);
await closed();
await row('Web server');

//# 16b-wireguard
await go('#/wireguard', 'wg-office');
check(all('[role=tab]').map((t) => t.textContent).join() === 'WireGuard,Peers' && btn('Add WireGuard interface'), 'two tabs');
check(document.getElementById('view').textContent.includes('10.200.10.1/24') && document.getElementById('view').textContent.includes('13231'), 'settings of the interface');
await click('Edit', () => document.querySelector('tbody tr'));
await until('form', top);
set('Listen port', '13232');
await click('Review change', top);
await until('confirm', () => top().textContent.includes('This belongs to WireGuard'));
await click('Apply on Office', top);
await closed();
await row('13232');

//# 16c-wireguard-peers
await click('Peers');
await row('Laptop at home');
const line = (t) => all('tbody tr').find((r) => r.textContent.includes(t));
const color = (r) => getComputedStyle(r.cells[4]).backgroundColor;
check(line('vpn.example.com').classList.contains('connected') && color(line('vpn.example.com')) === 'rgb(227, 246, 230)', 'connected is green: ' + color(line('vpn.example.com')));
check(!line('Laptop at home').classList.contains('connected') && color(line('Laptop at home')) === 'rgba(0, 0, 0, 0)' && line('Laptop at home').textContent.includes('not connected'), 'the others stay white');
check(/6 entries, 3 connected/.test(document.querySelector('.bar').textContent), document.querySelector('.bar').textContent);

check(all('.scroll').every((x) => x.scrollWidth <= x.clientWidth), 'the peers fit a window of 1440 pixels');

//# 16d-wireguard-peer-form
const line = (t) => all('tbody tr').find((r) => r.textContent.includes(t));
await click('Edit', () => line('Laptop at home'));
await until('form', top);
check(field('New preshared key').type === 'password' && field('New preshared key').value === '', 'the saved key is not shown');
set('New preshared key', 'bmV3IHByZXNoYXJlZCBrZXksIG5vdCBpbiBhIGxvZyE='); set('Keepalive', '25s');
await click('Review change', top);
await until('confirm', () => all('dialog').length === 2);
check(top().textContent.includes('(the new key)') && !top().textContent.includes('bmV3'), 'nor the new one');
await click('Apply on Office', top);
await closed();
await until('saved', () => line('Laptop at home')?.textContent.includes('25s'));

//# 17-netwatch
await go('#/netwatch', 'Internet');

//# 17b-version-6
await go("#/netwatch?device=demo3", "encrypted only by the tunnel");
await click("Edit", () => document.querySelector("tbody tr"));
await until("form", top);
check(top().textContent.includes("Not available on RouterOS 6: Check type, Port."), "missing fields are named");
check(!field("Check type"), "and not offered");
top().close();
await go("#/netwatch", "Internet");

//# 18-script-form
await go('#/scripts', 'daily-backup');
await click('Edit', () => document.querySelector('tbody tr'));
await until('form', top);

//# 19-script-run
top().close();
await click('Run', () => all('tbody tr')[1]);
await click('Run on Office', top);
await closed();

//# 20-scheduler
check(all('[role=tab]').map((t) => t.textContent).join() === 'Scripts,Scheduler', 'two tabs');
await click('Scheduler');
await until('jobs', () => all('th').some((t) => t.textContent === 'Next run'));

//# 21-files
await go('#/files', 'daily.backup');
await click('Download', () => all('tbody tr')[1]);
await until('downloaded', () => document.getElementById('toasts').textContent.includes('Downloaded daily.backup'));
await sleep(1000);

//# 21b-file-delete
const folder = await row('skins');
check(!btn('Remove', folder), 'no delete button for folders');
await click('Remove', () => all('tbody tr').find((r) => r.textContent.includes('Office') && r.textContent.includes('notes.txt')));
await until('question', () => top()?.textContent.includes('This cannot be undone'));

//# 21c-file-deleted
await click('Remove from Office', top);
await closed();
await until('gone', () => all('tbody tr').length && !all('tbody tr').some((r) => r.textContent.includes('Office') && r.textContent.includes('notes.txt')));
check(all('tbody tr').some((r) => r.textContent.includes('Branch') && r.textContent.includes('notes.txt')), 'only on that router');

//# 21d-upload
check(all('.tabs button').map((b) => b.textContent).join() === 'Files on device,Upload', 'two tabs');
await click('Upload');
await until('form', () => document.getElementById('upload-file'));
check(btn('Choose file') && btn('Upload', document.querySelector('.upload')).disabled, 'nothing to upload yet');
const target = document.getElementById('upload-device');
target.value = 'demo1'; target.dispatchEvent(new Event('change'));
await until('folders', () => [...document.getElementById('upload-folder').options].some((o) => o.textContent === 'skins'));
give('setup.rsc', '/ip address print\r\n');
await click('Upload to Office');
await until('there', () => document.querySelector('.upload .banner.good')?.textContent.includes('setup.rsc is on Office'));
check(document.querySelector('.upload .banner.good').textContent.includes('identical'), 'compared');
// Every byte value: the router fetches this one itself.
give('packet.npk', allBytes);
document.getElementById('upload-folder').value = 'skins/';
await click('Upload to Office');
await until('there', () => document.querySelector('.upload .banner.good')?.textContent.includes('skins/packet.npk is on Office'));

//# 21e-upload-twice
give('packet.npk', allBytes);
await click('Upload to Office');
await until('refused', () => document.querySelector('.upload .banner')?.textContent.includes('already on this router'));

//# 21f-uploaded
await click('Files on device');
await row('skins/packet.npk');
await row('setup.rsc');

//# 21g-router-users
await go('#/router-users', 'anna');
check(all('.tabs button').map((b) => b.textContent).join() === 'Create & Edit Users,Create & Edit Groups,Active Users,Push admin user,Replace admin user', 'five tabs');
check(btn('Replace admin user').classList.contains('risky') && getComputedStyle(btn('Replace admin user')).backgroundColor !== getComputedStyle(btn('Push admin user')).backgroundColor, 'the risky tab is red');
check(all('tbody tr:not([hidden])').filter((r) => r.cells.length > 1).every((r) => r.cells[0].querySelectorAll('button').length === 3), 'the buttons are in the first column');
const own = lineOf('Office', 'Login of this page');
check(btn('Edit', own) && all('button:disabled', own).length === 2, 'the login of this page cannot be disabled or removed');
await click('Disable', () => lineOf('Office', 'anna'));
await click('Disable on Office', top);
await closed();
await until('off', () => lineOf('Office', 'anna')?.classList.contains('off'));

//# 21h-router-user-form
await click('Add user');
await until('form', top);
set('Name', 'bob'); set('Group', 'read'); set('Password', 'only-a-test');
await click('Review change', top);
await until('question', () => top().textContent.includes('(the new password)'));
check(!top().textContent.includes('only-a-test'), 'the password is not shown');

//# 21i-router-groups
all('dialog').forEach((d) => d.close());
await click('Create & Edit Groups');
await row('backup');
check(!all('tbody .chips span').some((x) => x.textContent.startsWith('!')), 'only the rights that a group has');
await click('Edit', () => lineOf('Office', 'backup'));
await until('form', top);
check(all('.flags input', top()).length === 17 && all('.flags input:checked', top()).length === 6, 'one tick for each right');

//# 21j-router-group-change
all('.flags label', top()).find((l) => l.textContent === 'ftp').click();
await click('Review change', top);
await click('Apply on Office', top);
await closed();
await until('changed', () => lineOf('Office', 'backup')?.textContent.includes('ftp'));

//# 21k-active-users
await click('Active Users');
await row('winbox');
await until('login of anna', () => lineOf('Office', 'anna'));
await click('Log out', () => lineOf('Office', 'anna'));
await until('question', () => top()?.textContent.includes('Log out anna?'));
await click('Log out from Office', top);
await closed();
await until('gone', () => all('tbody tr').length && !lineOf('Office', 'anna'));

//# 21l-push-admin
await click('Push admin user');
await until('form', () => document.getElementById('admin-name'));
const put = (id, v) => { const x = document.getElementById(id); x.value = v; x.dispatchEvent(new Event('input')); };
const go2 = () => document.querySelector('.admin-user .actions button');
const wide = () => { const [a, b] = [document.querySelector('.admin-user'), document.getElementById('admin-to').closest('.part')].map((x) => x.getBoundingClientRect().width); check(a === b && a > 1000, `full width: ${a} ${b}`); };
wide();
check(document.getElementById('admin-length').type === 'range' && document.querySelector('.slider output').textContent === '16 characters', 'a slider that starts at 16');
check(go2().disabled && document.getElementById('admin-length').min === '12' && document.getElementById('admin-length').max === '30', 'nothing to push yet');
all('#admin-to input').forEach((x) => { if (x.checked !== /^(Office|Branch|Workshop) - /.test(x.closest('label').textContent)) x.click(); });
check(all('#admin-to label').some((x) => x.textContent === 'Office - Town - Example Bakery'), 'name, location and client');
put('admin-name', 'chief');
put('admin-length', '30'); check(!go2().disabled && document.querySelector('.slider output').textContent === '30 characters', '30 is allowed');
put('admin-name', 'a b'); check(go2().disabled, 'a space is refused');
put('admin-name', 'chief'); put('admin-length', '12');
go2().click();
check(top().textContent.includes('Office - Town - Example Bakery') && top().textContent.includes('full'), 'asks first');
await click('Create user', top);
await closed();
await until('created', () => all('#admin-results .badge.good').length === 3);
const words = all('#admin-results td.mono').map((x) => x.textContent);
check(new Set(words).size === 3 && words.every((w) => w.length === 12 && /[a-z]/.test(w) && /[A-Z]/.test(w) && /[0-9]/.test(w) && /[$%#!?_-]/.test(w) && /^[a-zA-Z0-9$%#!?_-]+$/.test(w)), 'a good password for each router');
check(all('#admin-results table').length === 2 && all('#admin-results thead').length === 2, 'a table for each client');
const log = await (await fetch('/api/log', { headers: { 'X-MT-Web': '1' } })).text();
check(log.includes('chief') && !words.some((w) => log.includes(w)), 'no password in the log');

//# 21m-push-admin-again
document.querySelector('.admin-user .actions button').click();
await click('Create user', top);
await closed();
await until('skipped', () => all('#admin-results .push')[0].textContent.split('already exists').length === 4);
check(all('#admin-results .push').length === 2 && all('#admin-results td.mono').filter((x) => x.textContent).length === 3, 'the first passwords stay');
all('#admin-to input:checked').forEach((x) => x.click());
await click('Create & Edit Users');
await until('there', () => all('tbody tr').filter((r) => r.textContent.includes('chief') && r.textContent.includes('full')).length === 3);
check(all('thead th').map((x) => x.textContent).slice(1, 4).join() === 'Location,Device,Name', 'columns after the buttons');

//# 21n-replace-admin
await click('Replace admin user');
await until('warning', () => document.querySelector('.replace-warning'));
check(!all('#admin-to input:checked').length, 'no router is ticked at the start');
check(document.querySelector('.replace-warning').getBoundingClientRect().width === document.querySelector('.admin-user').getBoundingClientRect().width, 'both cards have the full width');
const put = (id, v) => { const x = document.getElementById(id); x.value = v; x.dispatchEvent(new Event('input')); };
const go2 = () => document.querySelector('.admin-user .actions button');
all('#admin-to input').forEach((x) => { if (/^Office - /.test(x.closest('label').textContent)) x.click(); });
for (const n of ['admin', 'Admin', 'demo']) { put('admin-name', n); check(go2().disabled, `${n} is refused`); }
put('admin-name', 'keeper'); put('admin-length', '20');
go2().click();
check(btn('Replace login', top()).disabled, 'needs a tick first');

//# 21o-replaced-admin
document.getElementById('replace-sure').click();
await click('Replace login', top);
await closed();
await until('works', () => document.querySelector('#admin-results .badge.good')?.textContent === 'login works');
const word = document.querySelector('#admin-results td.mono').textContent;
check(word.length === 20, 'the password is shown');
check((await (await fetch('/api/info', { headers: { 'X-MT-Web': '1' } })).json()).devices.find((d) => d.name === 'Office').user === 'keeper', 'saved in the device settings');
check(!(await (await fetch('/api/log', { headers: { 'X-MT-Web': '1' } })).text()).includes(word), 'no password in the log');

//# 21p-replaced-users
await click('Create & Edit Users');
await until('own login', () => lineOf('Office', 'keeper') && btn('Edit', lineOf('Office', 'keeper')));
check(all('button:disabled', lineOf('Office', 'keeper')).length === 2 && !all('button:disabled', lineOf('Office', 'demo')).length, 'the new login is protected, and the old user can be disabled now');

//# 22-offline-device-form
await go("#/overview", "Office");
await click("Add device");
await until("form", top);
const labels = [...(field("Connection label").list?.options ?? [])].map((o) => o.value);
check(labels.slice(0, 4).join() === 'WireGuard,Public IP or Cloud address,LAN,Back To Home' && !labels.includes('Public IP'), `connection label suggestions: ${labels.join(' | ')}`);
check([...field("Device type").options].map((o) => o.textContent).join() === "Router,Access point,Switch", "device types");
set("Device type", "switch"); set("Device name", "Garage"); set("Client", "New Client"); set("Location", "Yard"); set("IP address", "127.0.0.1"); set("Port", "1"); set("Router username", "x"); set("Password", "y");
await click("Save", top);
await until("offline error", () => top().textContent.includes("Cannot connect to"));

//# 23-offline-card
await click("Save anyway", top);
await closed();
await until('six cards', () => all('.device').length === 6);
await until('answers', () => all('.meter').length === 12 && all('.device.offline').length === 2);
check(document.getElementById('view').textContent.includes('4 of 6 online'), 'count');
check(document.body.textContent.includes('New Client'), 'its client');
const garage = all('.device').find((d) => d.querySelector('h2').textContent === 'Garage');
check(garage.textContent.includes('TypeSwitch') && btn('Restart', garage).disabled && btn('Shutdown', garage).disabled, 'type on the card, no restart while it does not answer');

//# 24-certificate
await go('#/addresses', 'Garage');
await go('#/overview', 'Garage');
await until("answers", () => all(".meter").length === 12);
await click("Device settings", () => all(".device")[1]);
await until('form', top);
const port = field('Port').value;
set('Port', port);
await click('Test connection', top);
await until('fingerprint', () => top().textContent.includes('Is this your router?'));

//# 24-0-restart
all('dialog').forEach((d) => d.close());
const card = (n) => all('.device').find((d) => d.querySelector('h2').textContent === n);
await click('Shutdown', () => card('Reception'));
await until('question', () => top()?.textContent.includes('cannot be switched on again from here'));
await click('Cancel', top);
await closed();
await click('Restart', () => card('Reception'));
await until('question', () => top()?.textContent.includes('Restart Reception?'));

//# 24-1-restarted
await click('Restart Reception', top);
await closed();
await until('said', () => document.getElementById('toasts').textContent.includes('Reception restarts'));
for (let i = 0; i < 4 && !all('.device').find((d) => d.querySelector('h2').textContent === 'Reception').classList.contains('online'); i++) await sleep(4000);

//# 24a-enable-api-ssl
all('dialog').forEach((d) => d.close());
await go('#/overview?device=demo3', 'not encrypted');
await click('Enable API-SSL');
await until('confirm', () => top()?.textContent.includes('On device Workshop of Example Mill, this will:'));
check(top().textContent.includes('Turn off plain API (api)'), 'says that API is turned off');

//# 24a-enabled
await click('Enable API-SSL on Workshop', top);
await until('done', () => top().textContent.includes('is now reached over API-SSL'));
check(top().textContent.includes('Plain API (api) is off'), 'API is off');
await click('Close', top);
await until('encrypted', () => document.querySelector('.device.online') && !document.body.textContent.includes('not encrypted'));

//# 24a-basic-tables
all("dialog").forEach((d) => d.close());
await go("#/basic", "SI address list");
sameText();
const tables = all('.block');
check(tables.map((b) => b.querySelector('h2').textContent).join() === 'IP services,Winbox port (8291),RoMON,TCP SynCookies,NTP client,Logging,Block DNS from the internet,Cloud,LEDs,Identity', 'tables: ' + tables.map((b) => b.querySelector('h2').textContent));
check(all('.part h2').map((x) => x.textContent).join() === 'Push to,SI address list' && !part('User'), 'one card is left, and no User');
check(all('tbody tr', tables[0]).map((r) => r.cells[0].textContent).join() === 'api,api-ssl,www,www-ssl,telnet,ssh,ftp,reverse-proxy', 'eight services');
// In each of the two columns, all names, states and buttons are exactly below each other.
for (const column of all('.blocks .column')) {
  for (const n of [0, 1]) check(new Set(all('thead tr', column).map((r) => `${Math.round(r.cells[n].getBoundingClientRect().left)} ${Math.round(r.cells[n].getBoundingClientRect().width)}`)).size === 1, `column ${n + 1} has one place and width`);
  check(new Set(all('.do', column).filter((x) => x.querySelector('button')).map((x) => Math.round(all('button', x).at(-1).getBoundingClientRect().right))).size === 1, 'the last buttons are below each other');
}
check(all('.blocks .do button').every((b) => b.offsetWidth === 28 && b.offsetHeight === 28 && !b.textContent && b.title && b.getAttribute('aria-label')), 'square buttons with an icon and a tooltip');
check(!all('.blocks .scroll').some((x) => x.scrollWidth > x.clientWidth), 'every table fits');
check(document.querySelector('[aria-label="Server 1"]').value === 'ntp1.arnes.si' && document.querySelector('[aria-label="Server 2"]').value === 'ntp2.arnes.si', 'the servers are filled in');

//# 24a-basic
const tick = (name) => { const l = all(".ticks .tick").find((x) => x.textContent.startsWith(name)); if (!l.querySelector("input").checked) l.querySelector("input").click(); };
tick("Garage"); tick("Workshop");
document.querySelector('[aria-label="Server 1"]').value = "192.0.2.1";
await click("Push NTP client");
await until("confirm", () => top()?.textContent.includes("On these routers:"));
check(all("dialog li").some((l) => l.textContent.includes("Workshop")) && all("dialog li").some((l) => l.textContent.includes("Garage")), "both are named");

//# 24a-basic-pushed
await click("Push to", top);
await until("results", () => all("#results tr").length === 2 && !document.querySelector("#results").textContent.includes("Working"));
check(all("#results .good").length >= 1, "pushed");

//# 24a-basic-services
const only = (name) => all('#push-to .tick').forEach((l) => { const x = l.querySelector('input'); if (x.checked !== l.textContent.startsWith(name)) x.click(); });
only('Office');
await until('state', () => usable('telnet') === 'Enable');
check(usable('ssh') === 'Disable' && usable('www-ssl') === '', 'one button each, and the own service stays on');
check(status('telnet') === 'Off badge bad' && status('ssh') === 'On badge good', `red Off and green On: ${status('telnet')}, ${status('ssh')}`);
const paper = (n) => getComputedStyle(document.querySelector(`#view button[aria-label="${n}"]`)).backgroundColor;
check(paper('Enable telnet') !== paper('Disable telnet') && paper('Disable ssh') !== paper('Enable ssh'), 'the button that can be clicked is highlighted');
flip('Enable telnet');
await until('turned', () => usable('telnet') === 'Disable' && status('telnet') === 'On badge good');
flip('Disable telnet');
await until('turned back', () => usable('telnet') === 'Enable');

//# 24a-basic-winbox
const only = (...names) => all('#push-to .tick').forEach((l) => { const x = l.querySelector('input'); if (x.checked !== names.some((n) => l.textContent.startsWith(n))) x.click(); });
const reach = (name) => all('.block').find((b) => b.querySelector('h2').textContent.startsWith('Winbox port')).querySelector('tbody').innerText.includes(name);
await until('Office is closed', () => reach('Not open') && reach('Nobody on the internet'));
only('Branch');
await until('the list', () => reach('Open to some'));
check(reach('Address list admins') && reach('198.51.100.0/24') && !reach('203.0.113.200'), 'only the addresses of the list that is used');
const ips = () => all('[aria-label="Winbox port (8291)"] .ips tr');
check(ips().length > 0 && ips().every((r) => r.cells.length === 3), 'a table of addresses');
await click('Name 198.51.100.0/24');
await until('name', top);
top().querySelector('input').value = 'Head office';
await click('Save name', top);
await until('named', () => !top() && ips().some((r) => r.cells[0].textContent === '198.51.100.0/24' && r.cells[1].textContent.includes('Head office')));
only('Reception');
await until('everybody', () => reach('Open to all') && reach('Input rule 4'));
only('Office', 'Branch', 'Reception');
await until('all three', () => reach('Not open') && reach('Open to some') && reach('Open to all'));
check(all('[aria-label="Winbox port (8291)"] .badge').every((b) => b.getBoundingClientRect().right <= b.closest('td').getBoundingClientRect().right), 'the states fit their column');

//# 24a-basic-winbox-one
const only = (...names) => all('#push-to .tick').forEach((l) => { const x = l.querySelector('input'); if (x.checked !== names.some((n) => l.textContent.startsWith(n))) x.click(); });
only('Office');
await until('one line', () => document.querySelector('[aria-label="Winbox port (8291)"] tbody').innerText.includes('Not open') && !document.querySelector('[aria-label="Winbox port (8291)"] tbody').innerText.includes('Open to'));

//# 24a-basic-unread
// One setting that the router does not answer is unknown, with the reason at the top. The others stay.
const only = (...names) => all('#push-to .tick').forEach((l) => { const x = l.querySelector('input'); if (x.checked !== names.some((n) => l.textContent.startsWith(n))) x.click(); });
const real = window.fetch;
window.fetch = async (url, o) => {
  const res = await real(url, o);
  if (!String(url).includes('basic/now')) return res;
  const v = await res.json();
  v.results[0].romon = { error: 'The router did not answer in time' };
  return new Response(JSON.stringify(v), { status: 200 });
};
location.hash = '#/overview';
await until('left', () => !document.getElementById('push-to'));
await go('#/basic', 'SI address list');
only('Office');
const unread = () => document.getElementById('unread');
await until('the reason', () => !unread().hidden && unread().textContent.includes('RoMON (The router did not answer in time)'));
check(status('RoMON') === 'Unknown badge ' || status('RoMON').startsWith('Unknown'), `RoMON is unknown: ${status('RoMON')}`);
check(status('ssh') === 'On badge good' && status('SynCookies').startsWith('O'), 'the others are shown');
window.fetch = real;
await click('Try again', unread);
await until('all there', () => unread().hidden && /^O(n|ff)/.test(status('RoMON')));

//# 24a-basic-dns
await until('dns off', () => status('DNS from WAN') === 'Off badge bad');
await click('Push Block DNS');
await until('confirm', () => top()?.textContent.includes('UDP and TCP port 53'));
await click('Push to', top);
await until('dns on', () => status('DNS from WAN') === 'On badge good');

//# 24a-basic-leds
await until('leds on', () => status('All LEDs') === 'On badge good');
flip('Disable all LEDs');
await until('leds off', () => status('All LEDs') === 'Off badge bad' && usable('all LEDs') === 'Enable');
flip('Enable all LEDs');
await until('leds on again', () => status('All LEDs') === 'On badge good');

//# 24a-basic-picture
// The picture for README.md: from the top, without messages.
await until('messages gone', () => !document.querySelector('.toast'));
document.querySelector('[aria-label="Server 1"]').value = 'ntp1.arnes.si';
scrollTo(0, 0);

//# 24a-basic-identity
const box = document.querySelector('[aria-label="New identity of Office"]');
check(box.closest('tr').cells[1].textContent === 'Office', 'the identity now');
box.value = 'Office-2'; box.dispatchEvent(new Event('input'));
await click('Push the identity to Office');
await until('question', () => top()?.textContent.includes('Office-2'));
await click('Push to Office', top);
await closed();
await until('new identity', () => box.closest('tr').cells[1].textContent === 'Office-2' && box.value === '');
box.value = 'Office'; box.dispatchEvent(new Event('input'));
await click('Push the identity to Office');
await click('Push to Office', top);
await closed();
await until('old identity', () => box.closest('tr').cells[1].textContent === 'Office');

//# 24a-basic-switch
all('#push-to .tick').forEach((l) => { const x = l.querySelector('input'); if (x.checked !== /^(Garage|Workshop)/.test(l.textContent)) x.click(); });
const before = all('#results tr').length;
// Three clicks at once wait for each other: a router takes one change at a time.
flip('Enable api-ssl'); flip('Enable RoMON'); flip('Enable TCP SynCookies');
check(!top(), 'no question');
await until('done', () => all('#results tr').length === before + 6 && !document.querySelector('#results').textContent.includes('Working'));
check(!document.querySelector('#results').textContent.includes('is running on this router'), 'not busy');
check(/api-ssl (is|was already) on/.test(document.querySelector('#results').textContent) && document.querySelector('#results').textContent.includes('TCP SynCookies are on'), 'results');

//# 24a-basic-cloud
document.querySelector('[aria-label="Update interval"]').value = '5m';
flip('Enable Cloud');
await until('on', () => document.querySelector('#results').textContent.includes('DDNS is on: demo0000.sn.mynetname.net, every 5m'));
await until('its name', () => document.querySelector('.cloud-name').textContent.includes('demo0000.sn.mynetname.net'));
flip('Disable Cloud');
await until('off', () => document.querySelector('#results').textContent.includes('The update interval is removed'));

//# 24a-basic-script
const box = part('SI address list').querySelector('textarea');
const original = box.value;
check(original.includes('si_ipv4.rsc'), 'the script is shown');
box.value = ':log info "mine"'; box.dispatchEvent(new Event('input'));
await click('Push', () => part('SI address list'));
await until('confirm', () => top()?.textContent.includes('with your edited text'));
await click('Push to', top);
await until('pushed', () => document.querySelector('#results').textContent.includes('Script si_ipv4_update'));
await go('#/log', 'Basic settings');
await go('#/basic', 'SI address list');
await until('page', () => part('SI address list'));
check(part('SI address list').querySelector('textarea').value === ':log info "mine"', 'the edited script is remembered');
await click('Original');
check(part('SI address list').querySelector('textarea').value === original, 'the original is back in the box');

//# 24a-backup
all("dialog").forEach((d) => d.close());
await go("#/updates", "Saved backups");
check(all('#routers thead th').map((x) => x.textContent).join() === 'Device,Location,Updates,,Last backup here,', 'the location column');
check(!all('#saved thead th').some((x) => x.textContent === 'Location'), 'not in the saved backups');
const line = (name) => all("#routers tbody tr").find((r) => r.querySelector("input")?.getAttribute("aria-label") === name);
await click("Both", () => line("Office"));
await until("office saved", () => all("#saved tbody tr .badge").length === 2);
const said = (name) => line(name).nextElementSibling;
check(said("Office").querySelectorAll(".good").length === 2, "both worked");
await click("BACKUP", () => line("Workshop"));
await sleep(500);
for (let i = 0; i < 2 && !said("Workshop").querySelector(".badge"); i++) await sleep(5000);
check(/only on the router|RouterOS 7.13|on this server/.test(said("Workshop").textContent), "old router says where the file is");

//# 24b0-backup-remove
all('dialog').forEach((d) => d.close());
const files = () => all('#saved tbody tr');
const n = files().length;
const name = files()[0].cells[4].textContent;
check(files()[0].lastElementChild.querySelectorAll('button').length === 2, 'Download and Remove');
await click(`Remove ${name}`);
await until('question', () => top()?.textContent.includes(name));
await click('Remove backup', top);
await closed();
await until('one less', () => files().length === n - 1 && !document.getElementById('saved').textContent.includes(name));

//# 24c-install
all("dialog").forEach((d) => d.close());
const line = (name) => all("#routers tbody tr").find((r) => r.querySelector("input")?.getAttribute("aria-label") === name);
await click("Install", () => line("Office"));
await until("plan", () => top()?.querySelector("#plan"));
check(/Update RouterOS on Office\?/.test(top().textContent) && top().textContent.includes("If one of them fails, nothing is updated"), "names the router and what happens");
check(top().querySelector(".old").textContent === "7.26" && top().querySelector(".new").textContent === "7.27", "versions");

//# 24d-installing
await click("Update and restart Office", top);
await until("running", () => document.querySelector("#queue")?.textContent.includes("is running"));
check(all("#routers button").filter((b) => b.textContent === "Install").every((b) => b.disabled), "no second update meanwhile");

//# 24e-installed
for (let i = 0; i < 4 && !document.querySelector("#queue .good"); i++) await sleep(4000);
await until("updated", () => document.querySelector("#queue .good") && document.querySelector("#queue").textContent.includes("Last RouterOS update"));
const line = (name) => all("#routers tbody tr").find((r) => r.querySelector("input")?.getAttribute("aria-label") === name);
await until("new firmware is seen", () => line("Office").textContent.includes("firmware 7.27 available"));

//# 24f-bulk
const line = (name) => all("#routers tbody tr").find((r) => r.querySelector("input")?.getAttribute("aria-label") === name);
await click("Tick all");
for (const n of ["Office", "Garage"]) line(n).querySelector("input").click();
await click("Update selected (4)");
await until("plan", () => top()?.textContent.includes("Choose the WireGuard hub"));
check(btn("Update 3 routers", top()).disabled, "not before both are chosen");
const choose = (id, text) => { const el = document.getElementById(id); el.value = [...el.options].find((o) => o.textContent.startsWith(text)).value; el.dispatchEvent(new Event("change")); };
choose("bulk-hub", "Branch");
await until("hub saved", () => top().textContent.includes("Choose the test router"));
choose("bulk-test", "Reception");
await until("order", () => !btn("Update 3 routers", top()).disabled);
check(all("#plan tbody strong").map((x) => x.textContent).join() === "Reception,Workshop,Branch", "test first, hub last");
check(top().textContent.includes("Not updated:Pool house") && top().textContent.includes("stay only on the router"), "left out and local backups");

//# 24g-bulk-running
await click("Update 3 routers", top);
await until("first one", () => /Reception.*(Saving|Downloading|Waiting|Checking)/.test(document.querySelector("#queue")?.textContent ?? ""));
check(btn("Stop after this router"), "stop button");

//# 24h-stop
for (let i = 0; i < 4 && !/Workshop.*running/.test(document.querySelector("#queue").textContent); i++) await sleep(3000);
await until("second one runs", () => /Workshop.*running/.test(document.querySelector("#queue").textContent));
await click("Stop after this router");
await until("cancelled", () => document.querySelector("#queue").textContent.includes("Cancelled with Stop"));
for (let i = 0; i < 4 && document.querySelector("#queue").textContent.includes("is running"); i++) await sleep(4000);
await until("finished", () => document.querySelector("#queue").textContent.includes("2 of 3 done"));

//# 24b-log
all('dialog').forEach((d) => d.close());
await go('#/log', 'device added');
check(/lan-pool: ranges: 192\.168\.10\.100-192\.168\.10\.199 \S+ 192\.168\.10\.50-192\.168\.10\.199/.test(document.body.textContent), 'old and new value');
document.getElementById('only-problems').click();
await until('problems', () => all('tbody tr').length && !document.querySelector('tbody .good'));
check(document.querySelector('tbody').textContent.includes('invalid value for argument servers'), 'the refused change');

//# 24i-log-size
document.getElementById('only-problems').click();
const size = await until('size selection', () => document.getElementById('log-size'));
check(size.value === '1000' && [...size.options].map((o) => o.value).join() === '1000,2000,3000,5000,10000', 'default 1000 and five choices');
size.value = '2000'; size.dispatchEvent(new Event('change'));
await until('raised without a question', () => document.getElementById('log-size').value === '2000' && document.querySelector('tbody').textContent.includes('from 1000 to 2000 lines'));
check(!top(), 'no confirmation when raising');
document.getElementById('log-size').value = '1000'; document.getElementById('log-size').dispatchEvent(new Event('change'));
await until('confirmation', () => top()?.textContent.includes('The log keeps 1000 lines from now on'));
await click('Cancel', top);
await until('back to 2000', () => document.getElementById('log-size').value === '2000');
document.getElementById('log-size').value = '1000'; document.getElementById('log-size').dispatchEvent(new Event('change'));
await until('confirmation again', () => top()?.textContent.includes('The log keeps 1000 lines'));
await click('Keep 1000 lines', top);
await closed();
await until('lowered', () => document.querySelector('tbody').textContent.includes('from 2000 to 1000 lines'));

//# 25-dark
document.getElementById('theme').click();
await go('#/firewall', 'Guests stay out');

//# 26-dark-overview
await go('#/overview', 'Branch');
await until("answers", () => document.querySelectorAll(".meter").length === 12);

//# 26a-site-http
await go('#/site', 'In use now');
const pick = (name, value) => document.querySelector(`input[name=${name}][value=${value}]`).click();
const shown = (text) => all('label').find((l) => l.textContent.trim() === text)?.checkVisibility();
check(!shown('DNS name') && shown('HTTPS port') && !shown('Cloudflare API token') && !shown('Certificate (PEM)'), 'own certificate: only the port');
pick('mode', 'upload');
check(shown('DNS name') && shown('Certificate (PEM)') && shown('Private key (PEM)') && shown('Intermediate certificates (PEM), optional') && btn('Upload and use this certificate') && document.getElementById('view').textContent.includes('Upload your own certificate'), 'upload fields');
pick('mode', 'letsencrypt');
check(!shown('Certificate (PEM)') && shown('Port on this server for the check') && !shown('Cloudflare API token'), 'HTTP check fields');
document.querySelector('#view input[type=text], #view .field input').value = 'routers.example.com';
await click('Save and get certificate');
await until('demo refuses', () => document.getElementById('view').textContent.includes('The demo cannot change its certificate or port'));
document.getElementById('view').scrollIntoView();
sameText();

//# 26b-site-dns
document.querySelector('input[name=check][value=dns]').click();
check(all('label').find((l) => l.textContent.trim() === 'Cloudflare API token').checkVisibility(), 'token field');
check(document.querySelector('#view input[type=password]'), 'the token is hidden while typing');

//# 26c-page-group
const groupBox = document.querySelector('.page-group');
check(groupBox === document.getElementById('nav').lastElementChild && getComputedStyle(groupBox).borderTopWidth === '2px', 'last block, with a line above');
check(all('a', groupBox).map((a) => a.textContent.trim()).join() === 'Automatic backups,Security check,Webpage certificate,Webpage users,Export and import,OS Update,About and updates', groupBox.textContent);
check(document.getElementById('who').textContent === 'demo', 'the user is shown');

//# 26d-users
await go('#/users', 'These users can log in');
check(document.getElementById('device').hidden, 'no router selection here');
await click('Add user');
await until('form', top);
set('Username', 'viewer'); set('Password', 'viewer-password-1'); set('The same password again', 'something-else-1');
await click('Add user', top);
await until('refused', () => top().textContent.includes('not the same'));
check(top().querySelector('input[value=read]').checked, 'read is preselected');
check(all('.picker input[value]', top()).length === routerCount() && all('.picker input[value]', top()).every((x) => !x.checked), 'all routers, none ticked');
check(top().textContent.includes('No router is ticked'), 'note about no routers');
check(top().querySelector('#new-admin').closest('.field').hidden, 'no webpage settings for the group read');
top().querySelector('input[value=full]').click();
check(!top().querySelector('#new-admin').closest('.field').hidden, 'webpage settings for the group full');
top().querySelector('#new-admin').click();
check(top().querySelector('.picker').hidden, 'with the webpage settings: all routers, no ticks');
top().querySelector('#new-admin').click();
top().querySelector('input[value=read]').click();
// Two clients by their tick: Example Bakery (Office, Branch) and Example Hotel (Reception, Pool house). Not Example Mill.
for (const name of ['Example Bakery', 'Example Hotel']) all('.pick-client > label', top()).find((l) => l.textContent === name).querySelector('input').click();
check(top().querySelector('.picker legend').textContent.includes(`4 of ${routerCount()} routers ticked`), top().querySelector('.picker legend').textContent);
check(top().textContent.includes('No router is ticked') === false || top().querySelector('.banner.note').hidden, 'note gone');

//# 26e-user-added
set('The same password again', 'viewer-password-1');
await click('Add user', top);
await closed();
const added = await until('row viewer', () => all('#users tbody tr').find((r) => r.textContent.includes('viewer')));
check(added.textContent.includes('Read') && added.textContent.includes(`4 of ${routerCount()}`) && all('#users tbody tr').length === 2, added.textContent);

//# 26e2-user-log
const lines = () => all('#user-log tbody tr:not(.day)');
await until('added line', () => lines().some((r) => r.textContent.includes('webpage user added') && r.textContent.includes('viewer, group read')));
check(all('#user-log .day').length >= 1 && /\d{4}$/.test(document.querySelector('#user-log .day').textContent), 'a line with the date');
check(lines().every((r) => /^\d\d:\d\d:\d\d$/.test(r.cells[0].textContent)), 'every line has a time');
check(lines().some((r) => r.textContent.includes('demologged in')), 'the login of demo');
check(!all('#user-log td').some((c) => /router (answers again|does not answer)/.test(c.textContent)), 'only what users did');
const pickIn = (id, v) => { const s = document.getElementById(id); s.value = v; s.dispatchEvent(new Event('change', { bubbles: true })); };
pickIn('user-log-kind', 'routers');
await until('routers only', () => lines().length && !lines().some((r) => r.textContent.includes('logged in')) && lines().some((r) => r.cells[3].textContent));
pickIn('user-log-to', '2020-01-01');
await until('no such day', () => lines().length === 1 && lines()[0].textContent === 'Nothing found');
await click('Show all');
await until('everything again', () => lines().some((r) => r.textContent.includes('logged in')));
[...all('#users tbody tr').find((r) => r.textContent.includes('viewer')).querySelectorAll('button')].find((b) => b.textContent.trim() === 'Log').click();
await until('one user', () => lines().length === 1 && lines()[0].textContent.includes('viewer, group read'));
check(document.getElementById('user-log-who').value === 'viewer', 'the user is chosen');

//# 26f-about
await go('#/about', 'What is new');
const aboutText = document.getElementById('view').textContent;
check(document.querySelector('#nav a[aria-current]').getBoundingClientRect().bottom <= innerHeight, 'the open entry is in view');
for (const x of ['MikroTik Web Overseer', '0.20.1', 'Version 0.19.0', 'Urajmal', 'The demo cannot be updated', 'New section Users', 'MIT License', 'github.com/Urajmal/mt-web-overseer', '/usr/share/doc/mt-web/copyright']) check(aboutText.includes(x), x);

//# 26f2-red-dot
const dot = () => document.querySelector('#nav a[data-key=about] .news');
check(dot().hidden, 'no dot without an update');
const real = window.fetch;
window.fetch = async (url, o) => (url === '/api/updates' ? Response.json({ ...(await (await real(url, o)).json()), program: '99.0.0' }) : real(url, o));
await click('Reload');
await until('a dot', () => !dot().hidden);
window.fetch = real;
check(!dot().hidden && dot().getBoundingClientRect().width === 9 && dot().closest('a').getAttribute('aria-label').includes('99.0.0'), 'a red dot');

//# 26g-read-login
await click('Log out');
await until('login', () => document.getElementById('login-user'));
document.getElementById('login-user').value = 'viewer'; document.getElementById('login-password').value = 'viewer-password-1';
await click('Log in');
await until('about again', () => document.getElementById('who').textContent === 'viewer, read only' && document.getElementById('view').textContent.includes('What is new'));
check(!document.getElementById('update-state'), 'no updates for read');
check(all('.page-group a').map((a) => a.textContent.trim()).join() === 'Security check,About and updates', 'no users and certificate, no automatic backups');

//# 26h-read-overview
await go('#/overview', 'Branch');
await until('answers', () => document.querySelectorAll('.meter').length === 9);
check(all('.device').length === 4 && !document.getElementById('view').textContent.includes('Workshop'), 'only the ticked routers');
check(all('#device option').length === 5, 'the router list has only these');
check(!btn('Add device') && !btn('Device settings') && !all('button').some((b) => /^(Rename|Remove) client/.test(b.title)), 'nothing to change');

//# 26i-read-firewall
await go('#/firewall', 'Guests stay out');
check(!all('td.tools button').length && !btn('Add filter rule'), 'no buttons to change rules');

//# 26j-read-updates
await go('#/updates', 'Saved backups');
await until('routers', () => btn('Check all'));
check(!btn('Install') && !btn('Both') && !btn('Update selected') && !all('#saved button').length, 'only checking');

//# 26k-read-basic
await go('#/basic', 'nothing can be changed here');
check(all('#view button, #view input, #view textarea, #view select').filter((x) => !x.closest('#which')).every((x) => x.disabled), 'all switched off');
all('#push-to input').forEach((x) => { if (!x.checked) x.click(); });
await until('states', () => all('.settings .badge').some((x) => x.textContent === 'On: 3 of 3 known'));
check(all('#view button, #view input, #view textarea, #view select').filter((x) => !x.closest('#which')).every((x) => x.disabled), 'still switched off');

//# 26k2-read-router-users
await go('#/router-users', 'anna');
check(!all('td.tools').length && !btn('Add user'), 'no buttons to change users');
await go('#/files', 'daily.backup');
check(!all('.tabs').length && !btn('Upload'), 'no upload');

//# 26k3-read-tabs
await go('#/router-users', 'anna');
check(!btn('Push admin user'), 'no push for the group read');

//# 26l-owner-again
await click('Log out');
await until('login', () => document.getElementById('login-user'));
document.getElementById('login-user').value = 'demo'; document.getElementById('login-password').value = '__PASSWORD__';
await click('Log in');
await until('owner', () => document.getElementById('who').textContent === 'demo');
await go('#/users', 'viewer');
(await until('remove', () => btn('Remove viewer'))).click();
await click('Remove user', top);
await closed();
await until('gone', () => all('#users tbody tr').length === 1);
await until('all that viewer did', () => ['webpage user added', 'webpage user removed'].every((x) => document.getElementById('user-log').textContent.includes(x)));

//# 26l1-user-log-all
await until('toast gone', () => !document.querySelector('.toast')?.checkVisibility()).catch(() => {});
await click('Show all');
await until('all users', () => all('#user-log tbody tr:not(.day)').length > 5);
check(all('#user-log tbody tr').some((r) => r.textContent.includes('viewerlogged out')), 'the logout of viewer');
check(document.documentElement.scrollWidth <= innerWidth, 'fits the window');

//# 26l1b-log
await go('#/log', 'webpage user removed');

//# 26l2-log-download
let saved = null;
const make = URL.createObjectURL;
URL.createObjectURL = (b) => { saved = b; return make.call(URL, b); };
await click('Download the last 1000 lines as a text file');
await until('downloaded', () => document.getElementById('toasts').textContent.includes('Downloaded mt-web-log-'));
URL.createObjectURL = make;
const text = await saved.text();
const lines = text.trimEnd().split('\r\n');
check(saved.type.startsWith('text/plain') && lines[0].startsWith('Time | User | Client'), lines[0]);
check(lines.length > 10 && lines.length <= 1001 && lines.every((l) => l.split(' | ').length === 7), 'one line per entry, seven values: ' + lines.length);
check(lines.at(-1).includes('webpage user removed') || text.includes('webpage user removed'), 'the newest entries are there');

//# 26m-small
await go('#/overview', 'Branch');
await until('answers', () => all('.meter').length === 12);
await click('Small');
await until('small', () => all('.device.small').length === routerCount());
const same = (cards) => new Set(cards.map((d) => { const b = d.getBoundingClientRect(); return `${Math.round(b.width)}x${Math.round(b.height)}`; }));
check(same(all('.device')).size === 1, 'the same size, also in the last row: ' + [...same(all('.device'))].join());
check(all('.meter').length === 0 && !all('dt').some((x) => x.textContent === 'Model'), 'small: no meters, no model');
check(all('.device.small')[0].textContent.includes('RouterOS') && all('.device.small')[0].textContent.includes('Uptime'), 'small: version and uptime');
// The cards fill the window: Example Bakery (2) and the next client share the first row.
const tops = all('.device.small').slice(0, 4).map((d) => Math.round(d.getBoundingClientRect().top));
check(new Set(tops.slice(0, 3)).size === 1, 'cards of several clients share a row when there is room: ' + tops);
check(all('.device').every((d) => { const a = d.querySelector('.card-actions'); return a && a.scrollWidth <= a.clientWidth && new Set([...a.querySelectorAll('button')].map((b) => Math.round(b.getBoundingClientRect().top + b.offsetHeight / 2))).size === 1; }), 'the buttons of each card on one row');

//# 26n-medium
await click('Medium');
await until('medium', () => all('.device.medium').length === routerCount() && all('.meter').length === 4);
check(all('dt').some((x) => x.textContent === 'Public IP') && !all('dt').some((x) => x.textContent === 'Protocol'), 'medium: public IP, no protocol');

//# 26o-list
await click('List');
await until('list', () => all('table.router-list tbody tr').length === routerCount());
const listText = document.getElementById('view').textContent;
for (const x of ['Public IP', 'Cloud address', '203.0.113.24', 'demob7a1.sn.mynetname.net', 'online', 'offline']) check(listText.includes(x), `list: ${x}`);
document.querySelector('input[type=search]').value = 'Reception';
document.querySelector('input[type=search]').dispatchEvent(new Event('input'));
check(all('table.router-list tbody tr').filter((r) => !r.hidden).length === 1, 'the search works in the list');
document.querySelector('input[type=search]').value = '';
document.querySelector('input[type=search]').dispatchEvent(new Event('input'));
check(localStorage.getItem('cards') === 'list', 'the choice is saved in the browser');
// The columns have the same widths in the tables of all clients.
check(!all('table.router-list th').some((x) => ['Model', 'Last backup'].includes(x.textContent)) && all('table.router-list')[0].tHead.rows[0].cells.length === 10, 'without model and last backup');
const edges = all('table.router-list').map((tb) => [...tb.querySelectorAll('thead th')].map((th) => Math.round(th.getBoundingClientRect().left)).join());
check(all('.scroll').every((x) => x.scrollWidth <= x.clientWidth), 'the list fits a window of 1440 pixels');
const cut = all('table.router-list td:not(.tools)').filter((td) => td.scrollWidth > td.clientWidth).map((td) => td.textContent);
check(!cut.length, 'nothing in the list is cut off: ' + cut.join(' | '));
check(edges.length > 1 && new Set(edges).size === 1, 'same column widths in every client: ' + edges.join(' | '));
check(all('table.router-list tbody tr').every((r) => !/WireGuard|available|up to date/.test(r.textContent)), 'list: no label and no update state');
await go('#/log', 'device added');
await go('#/overview', 'Branch');
await until('remembered', () => all('table.router-list tbody tr').length === routerCount());
await sleep(800);

//# 26o2-large-again
await click('Large');
await until('large again', () => all('.device.large').length === routerCount() && all('.meter').length === 12);

//# 26p-export
await go('#/export', `with all ${routerCount()} routers`);
sameText();
const made = URL.createObjectURL;
URL.createObjectURL = (b) => { window.exported = b; return made(b); };
await click('Export all routers');
const shownKey = window.shownKey = (await until('key', () => document.getElementById('export-key'))).textContent;
check(/^[A-Z2-9]{5}(-[A-Z2-9]{5}){4}$/.test(shownKey), shownKey);
set('Type the export key again', 'ABCDE-FGHJK-MNPQR-STUVW-XYZ23');
await click('Export and download', top);
await until('refused', () => top().textContent.includes('not the same'));
set('Type the export key again', shownKey.toLowerCase().replaceAll('-', ' '));

//# 26q-exported
await click('Export and download', top);
await closed();
await until('file', () => window.exported);
window.exportedText = await window.exported.text();
check(window.exportedText.includes('mt-web-overseer-routers') && !window.exportedText.includes('Branch'), 'encrypted file');

//# 26r-import-check
const dt = new DataTransfer();
dt.items.add(new File([window.exportedText], 'routers.mtwo'));
const chooser = document.getElementById('import-file');
check(btn('Choose file') && !chooser.checkVisibility(), 'a button instead of the plain field');
chooser.files = dt.files; chooser.dispatchEvent(new Event('change'));
check(document.getElementById('import-said').textContent.startsWith('routers.mtwo, '), 'the chosen file: ' + document.getElementById('import-said').textContent);
document.getElementById('import-key').value = 'ABCDE-FGHJK-MNPQR-STUVW-XYZ23';
await click('Check the file');
await until('wrong key', () => document.getElementById('view').textContent.includes('Wrong export key'));
document.getElementById('import-key').value = window.shownKey;
await click('Check the file');
await until('list', () => all('#import-list tbody tr').length === routerCount());
check(all('#import-list tbody tr').every((r) => r.textContent.includes('replaces')), 'all routers are here already');
check(!/\bfalse\b/.test(document.getElementById('view').textContent), 'no stray text');

//# 26s-imported
await click(`Import ${routerCount()} routers`);
await until('imported', () => document.getElementById('view').textContent.includes('Imported.'));
await go('#/log', 'routers imported');

//# 26t-os
await go('#/os', 'This server');
for (const x of ['Ubuntu 26.10 (demo)', 'demo-server', 'Restart needed', 'sudo apt update', 'sudo apt upgrade', 'sudo apt full-upgrade', 'sudo apt autoremove', 'sudo apt clean', 'do-release-upgrade -c', 'sudo reboot', 'sudo shutdown now']) check(document.getElementById('view').textContent.includes(x), `OS Update: ${x}`);
await click('Look for new packages');
await until('running', () => document.getElementById('os-output').textContent.includes('$ sudo apt update'));
await until('done', () => document.getElementById('os-output').textContent.includes('Done.') && document.getElementById('view').textContent.includes('done'));

//# 26u-os-reboot
await click('Restart the server');
await until('form', () => top() && document.getElementById('os-confirm'));
set('Type the name of the server', 'wrong');
await click('Restart the server', top);
await until('refused', () => top().textContent.includes('Type the name of the server'));
set('Type the name of the server', 'demo-server');
await click('Restart the server', top);
await closed();
await until('restart', () => document.getElementById('os-output').textContent.includes('$ sudo reboot'));
await sleep(3500);

//# 27-dark-interfaces
await go('#/interfaces', 'vlan30');
await sleep(9000);

//# 28-phone
await go('#/overview', 'Branch');
await until("answers", () => document.querySelectorAll(".meter").length === 12);
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');

//# 28a-phone-nav
const chip = document.querySelector('#nav a');
check(chip.classList.contains('pinned') && chip.textContent.includes('Updates and backups'), 'first chip');
const box = chip.getBoundingClientRect();
check(box.left >= 0 && box.right <= innerWidth && box.top < 120, `visible at the top: ${JSON.stringify(box)}`);
// It stays in view when the chips scroll to the open section.
location.hash = '#/files';
await until('files open', () => document.querySelector('#nav a[aria-current]')?.textContent.includes('Files'));
await sleep(400);
const after = document.querySelector('#nav a.pinned').getBoundingClientRect();
check(after.left >= 0 && after.right <= innerWidth, `still visible: ${JSON.stringify(after)}`);
const open = document.querySelector('#nav a[aria-current]').getBoundingClientRect();
check(open.left >= after.right && open.right <= innerWidth, `the open chip is beside it: ${JSON.stringify(open)}`);

//# 29c-phone-site
await go('#/site', 'In use now');
document.querySelector('input[name=mode][value=letsencrypt]').click();
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');

//# 29d-phone-users
await go('#/users', 'These users can log in');
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');

//# 29d2-phone-router-users
await go('#/router-users', 'anna');
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');

//# 29d2b-phone-push-admin
await click('Push admin user');
await until('form', () => document.getElementById('admin-name'));
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');

//# 29d2c-phone-replace-admin
await click('Replace admin user');
await until('warning', () => document.querySelector('.replace-warning'));
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');

//# 29d3-phone-basic
await go('#/basic', 'SI address list');
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');

//# 29f-phone-export
await go('#/export', `with all ${routerCount()} routers`);
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');

//# 29g-phone-os
await go('#/os', 'This server');
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');

//# 29h-phone-list
await go('#/overview', 'Branch');
await click('List');
await until('list', () => all('table.router-list tbody tr').length === routerCount());
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');
await click('Large');

//# 29e-phone-about
await go('#/about', 'What is new');
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');

//# 29-phone-table
await go('#/firewall', 'Guests stay out');
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');

//# 29a-phone-updates
await go('#/updates', 'Saved backups');
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');

//# 29b-phone-log
await go('#/log', 'device added');
check(document.documentElement.scrollWidth <= innerWidth, 'page is wider than the phone');

//# 30-conflict
await go('#/dhcp?device=demo2', 'Pools');
await click('Pools');
await row('guest-pool');
await click('Edit', () => document.querySelector('tbody tr'));
await until('form', top);
set('Ranges', '192.168.20.60-192.168.20.199');
// Meanwhile somebody else changes the same pool.
const head = { 'X-MT-Web': '1' };
const pool = (await (await fetch('/api/rows/pool?device=demo2', { headers: head })).json()).results[0].rows[0];
const other = { device: 'demo2', id: pool['.id'], original: pool, values: { ranges: '192.168.20.70-192.168.20.80' } };
check((await fetch('/api/rows/pool/edit', { method: 'POST', headers: head, body: JSON.stringify(other) })).ok, 'other change');
await click('Review change', top);
await click('Apply on Branch', top);
await until('conflict', () => top().textContent.includes('Ranges = 192.168.20.70-192.168.20.80'));
await click('Load the new values', top);
await closed();
await row('192.168.20.70-192.168.20.80');


//# 30b-client-gone
await go('#/overview', 'Garage');
check(all('#client option').some((o) => o.textContent === 'New Client'), 'in the filter');
await click('Remove', () => all('.device').find((d) => d.querySelector('h2').textContent === 'Garage'));
await click('Remove device', top);
await closed();
await until('gone', () => !all('#client option').some((o) => o.textContent === 'New Client'));

//# 31-logged-out
await click("Log out");
await until("login", () => document.getElementById("login-user"));
check(!document.body.textContent.includes("Branch"), "no data left on the page");
check((await fetch("/api/info", { headers: { "X-MT-Web": "1" } })).status === 401, "session ended");
