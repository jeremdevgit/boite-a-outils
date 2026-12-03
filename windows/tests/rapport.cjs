// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit
// Rapport de santé : masquage des données personnelles, échappement, contenu autonome.
const assert = require('node:assert/strict');
const { redact, render } = require('../ui/rapport.js');

const who = { user: 'Jérémie', home: 'C:\\Users\\Jérémie', computer: 'PC-JEREMIE' };
assert.equal(redact('C:\\Users\\Jérémie\\AppData\\x.exe', who), 'C:\\Users\\Jérémie\\AppData\\x.exe'.replace('C:\\Users\\Jérémie', '%USERPROFILE%'));
assert.equal(redact('c:\\users\\jérémie\\a', who), '%USERPROFILE%\\a'); // casse ASCII ignorée
assert.equal(redact('JÉRÉMIE', { user: 'Jérémie', home: '' }), 'JÉRÉMIE'); // casse non ASCII : exact
assert.equal(redact('C:\\USERS\\bob\\a', { user: 'Bob', home: 'C:\\Users\\Bob' }), '%USERPROFILE%\\a');
assert.equal(redact('C:/Users/Bob/a', { user: 'Bob', home: 'C:\\Users\\Bob\\' }), '%USERPROFILE%/a');
// mot entier seulement : « Bob » dans « Bobby » reste
assert.equal(redact('Bobby et Bob', { user: 'Bob', home: '' }), 'Bobby et utilisateur');
// nom trop court ou vide : ignoré
assert.equal(redact('a b c', { user: 'a', home: '' }), 'a b c');
assert.equal(redact('texte', { user: '', home: '', computer: '' }), 'texte');
assert.equal(redact('', who), '');
assert.equal(redact(null, who), '');
// très long
assert.equal(redact('x'.repeat(1e6) + ' Bob', { user: 'Bob', home: '' }).endsWith(' utilisateur'), true);

const data = {
  date: '2026-12-03 10:00', version: '2.3.2', computer: 'PC-BOB', user: 'Bob', home: 'C:\\Users\\Bob', os: 'Windows 11', cpu: 'CPU <b>x</b>',
  memory: { total: 16e9, available: 8e9 }, uptime: 3600,
  drives: [{ drive: 'C:', total: 500e9, free: 100e9 }, { drive: 'D:', total: 0, free: 0 }],
  startup: [{ name: 'App "Évil"', enabled: true, command: '"C:\\Users\\Bob\\app.exe" --x' }, { name: 'Autre', enabled: false, command: '' }],
  sensors: [{ name: 'CPU', items: [{ l: 'Température', v: 51.234, unit: '°C' }] }, { name: 'Vide', items: [] }],
};
const on = render(data, { redact: true });
assert.ok(!on.includes('Bob') && !on.includes('PC-BOB'), 'données personnelles masquées');
assert.ok(on.includes('%USERPROFILE%'));
assert.ok(on.includes('&lt;b&gt;x&lt;/b&gt;') && !on.includes('<b>x</b>'), 'échappement HTML');
assert.ok(on.includes('&quot;Évil&quot;'));
assert.ok(on.includes('51.2 °C') && on.includes('2026-12-03 10:00'));
assert.ok(!/<script|src=|href=|https?:/i.test(on.replace(/<meta[^>]*>/g, '')), 'autonome : ni script ni ressource externe');
const off = render(data, { redact: false });
assert.ok(off.includes('Bob') && off.includes('PC-BOB'));
// données vides ou partielles : pas d'exception
assert.ok(render({ date: 'd', version: 'v' }, { redact: true }).includes('</html>'));
assert.ok(render({ date: 'd', version: 'v', drives: [{ drive: 'C:', total: 0, free: 0 }] }, { redact: false }).includes('0 %'));
console.log('rapport.cjs : OK');
