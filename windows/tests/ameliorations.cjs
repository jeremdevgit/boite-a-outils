// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit
const assert = require('node:assert/strict');
const path = require('node:path');
const A = require(path.join(__dirname, '..', 'ui', 'pure.js'));

// Wi-Fi : sorties localisées, sans adaptateur, déconnecté
const fr = `
Il y a 1 interface sur le système :

    Nom                    : Wi-Fi
    Description            : Intel(R) Wi-Fi 6 AX201 160MHz
    État                   : connecté
    SSID                   : MaBox-5G
    BSSID                  : aa:bb:cc:dd:ee:ff
    Type de réseau         : Infrastructure
    Canal                  : 44
    Réception (Mbits/s)    : 866,7
    Signal                 : 87%
    Profil                 : MaBox-5G
`;
let w = A.parseWlan(fr);
assert.deepEqual([w.connected, w.ssid, w.signal, w.channel], [true, 'MaBox-5G', 87, 44]);
w = A.parseWlan(fr.replace('État                   : connecté', 'État : déconnecté').replace(/    SSID.*\n/, '').replace(/    BSSID.*\n/, '').replace(/    Signal.*\n/, ''));
assert.deepEqual([w.connected, w.signal], [false, null]);
assert.equal(A.parseWlan('Aucune interface sans fil sur le système.').connected, false);
assert.equal(A.parseWlan('The Wireless AutoConfig Service (wlansvc) is not running.').connected, false);
assert.equal(A.parseWlan('').connected, false);
assert.equal(A.parseWlan(null).connected, false);
w = A.parseWlan('    SSID                   : Café WiFi: invités\n    Signal                 : 100%\n    Signal2                : 5%');
assert.deepEqual([w.ssid, w.signal], ['Café WiFi: invités', 100]);
assert.equal(A.parseWlan('SSID : x\nSignal : 250%').signal, 100, 'valeur bornée');
assert.equal(A.parseWlan('    SSID : réseau\n    Signal : 55%').signal, 55);
// un BSSID ne vaut pas un SSID
assert.equal(A.parseWlan('    BSSID : aa:bb\n    Signal : 80%').connected, false);

assert.deepEqual([90, 60, 35, 10, null, NaN].map(A.signalLevel), ['excellent', 'good', 'fair', 'weak', 'unknown', 'unknown']);

// débit
assert.equal(A.mbps(12_500_000, 1000), 100);
assert.equal(A.mbps(0, 1000), 0);
assert.equal(A.mbps(1000, 0), 0);
assert.equal(A.mbps(-5, 10), 0);

// batterie : portable, bureau (aucune), valeurs inconnues, batterie neuve plus grande que prévu
assert.deepEqual(A.batteryReport(null), { present: false });
assert.deepEqual(A.batteryReport({ present: false, design: 50000, full: 40000 }), { present: false });
let b = A.batteryReport({ present: true, design: 50000, full: 40000, cycles: 312 });
assert.deepEqual([b.wear, b.cycles, b.health, b.design, b.full], [20, 312, 'fair', 50000, 40000]);
b = A.batteryReport({ present: true, design: 50000, full: 52000, cycles: 0 });
assert.deepEqual([b.wear, b.cycles, b.health], [0, null, 'good']);
b = A.batteryReport({ present: true, design: 0, full: 0 });
assert.deepEqual([b.wear, b.health, b.design], [null, 'unknown', null]);
b = A.batteryReport({ present: true, design: 50000, full: 20000 });
assert.deepEqual([b.wear, b.health], [60, 'bad']);
assert.equal(A.batteryReport({ present: true, design: 50000, full: 0 }).wear, null);

// santé globale
assert.deepEqual(A.healthScore([]), { score: 100, level: 'good' });
assert.deepEqual(A.healthScore([{ level: 'bad' }, { level: 'warn' }, { level: 'info' }, { level: 'ok' }]), { score: 62, level: 'fair' });
assert.equal(A.healthScore(Array(10).fill({ level: 'bad' })).score, 0);
assert.equal(A.healthScore([{ level: 'inconnu' }]).score, 100);
assert.equal(A.healthScore(null).score, 100);

// cache daté
const mem = (() => { const m = {}; return { getItem: k => (k in m ? m[k] : null), setItem: (k, v) => { m[k] = v; } }; })();
A.cachePut(mem, 'x', { a: 1 }, 1000);
assert.deepEqual(A.cacheGet(mem, 'x', 500, 1400), { value: { a: 1 }, age: 400, fresh: true });
assert.equal(A.cacheGet(mem, 'x', 500, 1600).fresh, false);
assert.equal(A.cacheGet(mem, 'x', 500, 900), null, 'horloge reculée : cache ignoré');
assert.equal(A.cacheGet(mem, 'absent', 500, 1), null);
mem.setItem('cache:bad', '{pas du json');
assert.equal(A.cacheGet(mem, 'bad', 1, 1), null);
assert.equal(A.cacheGet({ getItem() { throw new Error('quota'); } }, 'x', 1, 1), null);

// fenêtrage des listes
const hs = Array(1000).fill(0);
let r = A.windowRange(hs, 50, 0, 500, 3);
assert.deepEqual([r.start, r.end, r.before], [0, 13, 0]);
assert.equal(r.before + (r.end - r.start) * 50 + r.after, 1000 * 50, 'hauteur totale conservée');
r = A.windowRange(hs, 50, 25000, 500, 3);
assert.deepEqual([r.start, r.end], [497, 513]);
assert.equal(r.before + (r.end - r.start) * 50 + r.after, 50000);
r = A.windowRange([], 50, 0, 500, 3);
assert.deepEqual([r.start, r.end, r.total], [0, 0, 0]);
r = A.windowRange(Array(5).fill(30), 50, 99999, 500, 2);
assert.equal(r.end, 5);
assert.ok(r.start >= 0 && r.start <= 5);
const mixed = [100, 0, 20, 0, 40];
r = A.windowRange(mixed, 50, 120, 60, 0);
assert.deepEqual([r.start, r.end], [1, 4]);
console.log('ameliorations.cjs : OK');

// --- Non-régression sécurité : données non fiables dans l'interface (WebView élevée) ---
{
  const fs = require('node:fs'), vm = require('node:vm');
  const ui = path.join(__dirname, '..', 'ui');
  // filterSelect échappe la valeur ET le texte (nom de disque venu d'un fichier modifiable)
  const app = fs.readFileSync(path.join(ui, 'app.js'), 'utf8').split('\n');
  const grab = start => app.find(l => l.startsWith(start));
  const ctx = {};
  vm.runInNewContext(`${grab('const esc =')}\n${grab('const filterSelect =')}\nout = filterSelect('x', 'L', [['"><img src=x onerror=alert(1)>', '<b>t</b>'], [0, 'ok']]);`, ctx);
  assert.ok(!/<img|<b>/.test(ctx.out), ctx.out);
  assert.ok(ctx.out.includes('value="&quot;&gt;&lt;img src=x onerror=alert(1)&gt;"'));
  // nom de disque : « C: » seulement
  for (const ok of ['C:', 'z:'.toUpperCase()]) assert.equal(A.safeDrive(ok), true);
  for (const bad of ['', 'c:', 'C:\\', '"><img src=x onerror=alert(1)>', 'CC:', null, 5, { toString: () => 'C:' }]) assert.equal(A.safeDrive(bad), false, String(bad));
  // batterie : la charge n'est acceptée que comme entier de 0 à 100
  assert.equal(A.batteryReport({ present: true, design: 5e4, full: 4e4, charge: 87 }).charge, 87);
  for (const bad of ['<img src=x onerror=alert(1)>', '87', 87.5, -1, 101, NaN, null, undefined, {}]) assert.equal(A.batteryReport({ present: true, design: 5e4, full: 4e4, charge: bad }).charge, null, String(bad));
  // bat.js n'utilise plus la charge brute dans un gabarit HTML
  assert.ok(!/\$\{raw\.charge\}/.test(fs.readFileSync(path.join(ui, 'bat.js'), 'utf8')));
  // CSP : pas de script inline ni de gestionnaire d'événement inline, pas de 'unsafe-inline' pour les scripts
  const html = fs.readFileSync(path.join(ui, 'index.html'), 'utf8');
  const csp = /Content-Security-Policy" content="([^"]+)"/.exec(html)[1];
  const scriptSrc = /(?:^|; )script-src ([^;]+)/.exec(csp)[1];
  assert.equal(scriptSrc, "'self'");
  assert.ok(!/<script(?![^>]*\ssrc=)[^>]*>/i.test(html), 'script inline');
  assert.ok(!/\son[a-z]+\s*=/i.test(html), 'gestionnaire inline');
  // le stockage de l'historique et des étiquettes USB suit le dossier privé en mode administrateur
  const src = n => fs.readFileSync(path.join(__dirname, '..', 'src', n), 'utf8');
  for (const f of ['disk_history_store.rs', 'usb.rs']) {
    const code = src(f).split('\n').filter(l => !l.trim().startsWith('//')).join('\n');
    assert.ok(!/win::data_dir\(\)/.test(code), f + ' écrit dans %LOCALAPPDATA% en mode élevé');
    assert.ok(/operation_data_dir\(\)/.test(code), f);
  }
}
