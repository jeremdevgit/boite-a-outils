// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit
const assert = require('node:assert/strict');
const path = require('node:path');
const A = require(path.join(__dirname, '..', 'ui', 'pure.js'));

// Démarrage de l'interface après le chargement de tous les scripts (accueil : diskHistory vient de histo.js)
{
  const appSrc = require('node:fs').readFileSync(path.join(__dirname, '..', 'ui', 'app.js'), 'utf8');
  assert.ok(/document\.addEventListener\('DOMContentLoaded', boot\);\s*$/.test(appSrc), 'boot() après DOMContentLoaded');
  assert.ok(!/^boot\(\);/m.test(appSrc), 'pas d\'appel direct de boot()');
}

// Cache du tableau de bord (dossier modifiable par l'utilisateur) : rien de piégé n'en sort
{
  const evil = { at: 5, recos: [{ level: 'bad);background:url(x)"><img src=x onerror=alert(1)>', title: 't', text: 7, view: '"><img src=x>', btn: 'b' }, null, 'x'] };
  const d = A.dashCache(evil);
  assert.deepEqual(d, { at: 5, recos: [{ level: 'info', title: 't', text: '', btn: 'b', view: null }] });
  assert.equal(A.dashCache({ recos: 'x', at: 1 }), null);
  assert.equal(A.dashCache({ recos: [], at: 'x' }), null);
  assert.equal(A.dashCache(null), null);
  assert.deepEqual(A.dashCache({ at: 1, recos: [{ level: 'warn', title: 'a', text: 'b', view: 'large', btn: 'c' }] }).recos[0].view, 'large');
}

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
  const fs = require('node:fs');
  const ui = path.join(__dirname, '..', 'ui');
  // filterSelect échappe la valeur ET le texte (nom de disque venu d'un fichier modifiable)
  const app = fs.readFileSync(path.join(ui, 'app.js'), 'utf8');
  const fsel = app.split('\n').find(l => l.startsWith('const filterSelect ='));
  assert.ok(fsel.includes('value="${esc(String(value))}"') && fsel.includes('${esc(text)}'), fsel);
  assert.ok(!/value="\$\{value\}"/.test(fsel));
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
  // Aucun fichier lu ou écrit par le processus élevé dans %LOCALAPPDATA% (modifiable par l'utilisateur) :
  // tout passe par win::operation_data_dir() (magasin privé protégé en mode élevé). Liste blanche explicite.
  const srcDir = path.join(__dirname, '..', 'src');
  const ALLOWED = [
    ['win.rs', 'pub fn data_dir'],
    ['win.rs', 'return Ok(data_dir())'],                      // non élevé : même dossier
    ['win.rs', 'WebViewBrowser::Limited => Ok(data_dir().join(name))'], // WebView2 non élevé : même dossier
    ['install.rs', 'let data = crate::win::data_dir();'],     // désinstallation : suppression de nos données
    ['main.rs', 'win::data_dir().join("nettoyage-auto.log")'], // lecture d'affichage sous jeton utilisateur
    ['main.rs', '"dataDir": win::data_dir()'],                 // chemin affiché
    ['main.rs', 'win::data_dir().join("rapport-batterie.html")'], // rapport généré sous jeton utilisateur, ouvert en tant qu'utilisateur
    ['ps.rs', 'crate::win::data_dir()'],                       // opérations en lecture seule sous jeton utilisateur
    ['taskbar.rs', 'crate::win::data_dir().join("barre.json")'], // fichier de l'utilisateur, accédé sous jeton utilisateur (as_user)
  ];
  const src = n => fs.readFileSync(path.join(srcDir, n), 'utf8');
  const wholeWord = /(?<![A-Za-z_])data_dir\(\)/;
  for (const f of fs.readdirSync(srcDir).filter(n => n.endsWith('.rs'))) {
    const code = fs.readFileSync(path.join(srcDir, f), 'utf8').split('\n');
    code.forEach((l, i) => {
      if (l.trim().startsWith('//') || !wholeWord.test(l)) return;
      assert.ok(ALLOWED.some(([file, frag]) => file === f && l.includes(frag)), `${f}:${i + 1} utilise data_dir() hors liste blanche : ${l.trim()}`);
    });
  }
  // data_dir() ne crée jamais son dossier avec les droits administrateur ; l'ancien historique n'est jamais lu en mode élevé
  const dd = src('win.rs').split('pub fn data_dir')[1].split('pub fn operation_data_dir')[0];
  assert.ok(/is_elevated\(\)[\s\S]*as_standard_user[\s\S]*else[\s\S]*create_dir_all/.test(dd));
  assert.ok(!/^    let _ = std::fs::create_dir_all\(&d\);/m.test(dd));
  // WebView2 sous jeton scindé : le dossier de l'utilisateur de l'Explorateur n'est créé que sous le
  // jeton de l'Explorateur (prepare_user_dir + as_token), jamais avec les droits administrateur
  const wvFor = src('win.rs').split('pub fn webview_data_dir_for')[1].split('pub fn prepare_user_dir')[0];
  assert.ok(!/std::fs::|create_dir|File::/.test(wvFor), 'webview_data_dir_for : aucun accès disque');
  const wvDir = src('win.rs').split('pub fn webview_data_dir(')[1].split('pub fn webview_browser')[0];
  assert.ok(/prepare_user_dir\(&dir, \|op\| as_token\(token\.0, op\)\)/.test(wvDir) && !/std::fs::/.test(wvDir), 'création sous le jeton de l\'Explorateur');
  assert.ok(!/(?<![A-Za-z_])data_dir\(\)|legacy|read_capped/.test(src('journal.rs')), 'journal.rs ne lit jamais %LOCALAPPDATA% en mode élevé');
  // et ces fichiers-là passent bien par le dossier d'opération
  const must = { 'disk_history_store.rs': 'operation_data_dir', 'usb.rs': 'operation_data_dir', 'main.rs': 'plan_config_path' };
  for (const [f, frag] of Object.entries(must)) assert.ok(src(f).includes(frag), f);
  assert.ok(/fn plan_config_path\(\) -> Result<PathBuf, String> \{\s*win::operation_data_dir\(\)/.test(src('main.rs')));
  assert.ok(/fn auto_log_path\(\) -> Result<PathBuf, String> \{\s*win::operation_data_dir\(\)/.test(src('main.rs')));
  // Aucun chemin exécuté, chargé, écrit ou vérifié ne vient d'une variable d'environnement (SystemRoot,
  // windir, ProgramFiles, TEMP, LOCALAPPDATA, PATH… : modifiables par l'utilisateur, HKCU\Environment,
  // et héritées par le processus élevé). Dossiers lus par l'API : win::windows_dir, system_tool, known_folder.
  const ENV_OK = [
    ['runtime.rs', 'BAO_FAKE_NO_WV2'], ['win.rs', 'BAO_TEST'], ['main.rs', 'BAO_TEST'], ['main.rs', 'BAO_SHOW_AT'], ['disktree.rs', 'BAO_MFT_DIR'], // crochets de test
    ['backup.rs', 'std::env::var("COMPUTERNAME")'],
    ['win.rs', 'std::env::var_os(k).filter'],               // noms USERNAME/USERDOMAIN/COMPUTERNAME transmis aux enfants, sans séparateur de chemin          // nom affiché, nettoyé par component()
    ['main.rs', '"computer": std::env::var("COMPUTERNAME")'], ['main.rs', '"user": std::env::var("USERNAME")'], // affichage
    ['benchmark_file.rs', 'bao-bench-test-'], ['search.rs', 'bao-search-test-'], ['search.rs', 'bao-search-rank-'], // tests unitaires
  ];
  const envUse = /std::env::(var|var_os|vars_os|temp_dir)\b|GetEnvironmentVariable|ExpandEnvironmentStrings|GetTempPath/;
  for (const f of fs.readdirSync(srcDir).filter(n => n.endsWith('.rs'))) {
    src(f).split('\n').forEach((l, i) => {
      if (l.trim().startsWith('//') || !envUse.test(l)) return;
      assert.ok(ENV_OK.some(([file, frag]) => file === f && l.includes(frag)), `${f}:${i + 1} chemin tiré de l'environnement : ${l.trim()}`);
    });
  }
  for (const f of ['open_as_user', 'reveal']) {
    const body = src('win.rs').split(`pub fn ${f}(`)[1].split(/\r?\n\}\r?\n/)[0];
    assert.ok(body.includes('windows_dir().join("explorer.exe")'), `${f} : explorer.exe dans le dossier de Windows`);
  }
  assert.ok(/GetSystemWindowsDirectoryW/.test(src('win.rs').split('pub fn windows_dir()')[1].split(/\r?\n\}\r?\n/)[0]));
  // Tout programme lancé passe par win::command : en mode élevé, environnement vidé puis reconstruit
  // par l'API (SystemRoot, TEMP, PATH… ne viennent jamais de l'utilisateur). Exceptions : la
  // fonction elle-même, les tests d'install_security, et CreateProcessAsUserW sous jeton utilisateur.
  const SPAWN_OK = [['win.rs', 'let mut c = std::process::Command::new(exe);'], ['install_security.rs', 'assert!(std::process::Command::new(command)']];
  for (const f of fs.readdirSync(srcDir).filter(n => n.endsWith('.rs'))) {
    src(f).split('\n').forEach((l, i) => {
      if (l.trim().startsWith('//') || l.trim().startsWith('///')) return;
      if (/Command::new\(/.test(l)) assert.ok(SPAWN_OK.some(([file, frag]) => file === f && l.includes(frag)), `${f}:${i + 1} processus lancé hors de win::command : ${l.trim()}`);
      if (/CreateProcess\w*\(/.test(l)) assert.ok(f === 'user_context.rs' && /CreateProcessAsUserW\(/.test(l), `${f}:${i + 1} CreateProcess hors user_context`);
      if (/ShellExecute(Ex)?W\(/.test(l)) assert.ok(f === 'win.rs', `${f}:${i + 1} ShellExecute hors win.rs`);
    });
  }
  const cmdBody = src('win.rs').split('pub fn command(')[1].split(/\r?\n\}\r?\n/)[0];
  assert.ok(/if is_elevated\(\) \{\s*c\.env_clear\(\)\.envs\(elevated_env\(\)/.test(cmdBody), 'win::command vide l\'environnement en mode élevé');
  const envBody = src('win.rs').split('pub fn elevated_env()')[1].split(/\r?\n\}\r?\n/)[0];
  for (const k of ['SystemRoot', 'windir', 'SystemDrive', 'ComSpec', 'PATH', 'PSModulePath', 'TEMP', 'TMP', 'ProgramFiles', 'ProgramData', 'APPDATA', 'LOCALAPPDATA', 'USERPROFILE', 'PUBLIC'])
    assert.ok(envBody.includes(`put("${k}"`), `elevated_env : ${k}`);
  assert.ok(!/std::env::(var|var_os)\("(?!USERNAME|USERDOMAIN|COMPUTERNAME)/.test(envBody), 'elevated_env : aucun chemin hérité');
  // scripts : dossier de Windows par [Environment]::GetFolderPath('Windows') (prélude), jamais $env:SystemRoot
  assert.ok(src('ps.rs').includes("$WinDir=[Environment]::GetFolderPath('Windows')"));
  const psDir = path.join(__dirname, '..', 'ps');
  for (const f of fs.readdirSync(psDir).filter(n => n.endsWith('.ps1'))) {
    const t = fs.readFileSync(path.join(psDir, f), 'utf8');
    assert.ok(!/\$env:(SystemRoot|windir|SystemDrive)\b|\$\{env:(SystemRoot|windir|SystemDrive)\}/i.test(t), `${f} : $env:SystemRoot/windir/SystemDrive`);
  }
  // Enfants sous jeton utilisateur : environnement de l'utilisateur (CreateEnvironmentBlock), jamais
  // celui du processus élevé (TEMP du magasin privé) ; relance de l'application avec le TEMP utilisateur
  assert.ok(/let mut environment = user_environment\(token\.as_raw_handle\(\)\);/.test(src('user_context.rs')));
  assert.ok(/CreateEnvironmentBlock\(&mut block, token, 0\)/.test(src('user_context.rs')) && /DestroyEnvironmentBlock\(block\)/.test(src('user_context.rs')));
  const asUser = src('win.rs').split('pub fn open_as_user_args(')[1].split(/\r?\n\}\r?\n/)[0];
  // runas.exe tourne élevé : environnement reconstruit, seul TEMP/TMP pointe chez l'utilisateur ;
  // l'environnement de l'utilisateur (CreateEnvironmentBlock) ne sert qu'à CreateProcessAsUserW
  assert.ok(/let mut runas = command\(system_tool\("runas\.exe"\)\);\s*if let Some\(t\) = user_temp\(\) \{\s*runas\.env\("TEMP", &t\)\.env\("TMP", &t\);/.test(asUser), 'runas /trustlevel : elevated_env + TEMP utilisateur');
  assert.ok(!/env_clear|user_environment/.test(asUser), 'runas élevé sans environnement utilisateur');
  for (const f of fs.readdirSync(srcDir).filter(n => n.endsWith('.rs'))) {
    const t = src(f);
    assert.ok(!/standard_user_environment/.test(t), `${f} : standard_user_environment supprimé`);
    if (f !== 'user_context.rs') assert.ok(!/user_environment\(/.test(t), `${f} : environnement utilisateur hors de CreateProcessAsUserW`);
  }
  assert.equal((src('user_context.rs').match(/(?<!fn )user_environment\(/g) || []).length, 1, 'user_environment n\'alimente que CreateProcessAsUserW');
  assert.equal((src('setup.rs').match(/app_command\(&dir\)\.spawn\(\)/g) || []).length, 2, 'setup.rs : relance par app_command');
  assert.ok(/c\.env\("TEMP", &t\)\.env\("TMP", &t\)/.test(src('setup.rs').split('fn app_command')[1]));
  // Scripts : jamais d'ouverture d'URI ou de document par le shell (Start-Process, Invoke-Item, ii,
  // start, Process.Start) : ShellExecute élevé d'une association HKCU modifiable. Exécutables à
  // chemin complet seulement (liste blanche).
  const START_OK = [
    ['programs.ps1', 'Start-Process -FilePath "$WinDir\\System32\\cmd.exe"'],
    ['repair.ps1', 'Start-Process "$WinDir\\System32\\wsreset.exe"'],
    ['webview2.ps1', 'Start-Process -FilePath $f -ArgumentList'],
  ];
  for (const f of fs.readdirSync(psDir).filter(n => n.endsWith('.ps1'))) {
    fs.readFileSync(path.join(psDir, f), 'utf8').split(/\r?\n/).forEach((l, i) => {
      const code = l.replace(/#.*$/, '');
      if (/Start-Process/i.test(code)) assert.ok(START_OK.some(([file, frag]) => file === f && code.includes(frag)), `${f}:${i + 1} Start-Process hors liste blanche`);
      const bare = code.replace(/'[^']*'/g, "''");
      assert.ok(!/Invoke-Item|(?<![\w.$-])(ii|start)\s+(?![=\s])/i.test(bare) && !/Diagnostics\.Process\]::Start|ShellExecute/i.test(code), `${f}:${i + 1} ouverture par le shell`);
    });
  }
  assert.ok(/fn store_uri_ok/.test(src('ps.rs')) && /o\.remove\("__open"\)/.test(src('ps.rs')));
  // aucun « %VAR% » développé par l'environnement dans le nettoyage : liste fermée de dossiers connus
  assert.ok(/let val = known_var\(&after\[\.\.j\]\)\?;/.test(src('clean.rs')));
}

// ── Confirmations en mode administrateur (2.6) ─────────────────────────────
{
  const fs = require('node:fs');
  const root = path.join(__dirname, '..');
  const read = (...p) => fs.readFileSync(path.join(root, ...p), 'utf8').replace(/\r\n/g, '\n');
  const main = read('src', 'main.rs'), guard = read('src', 'guard.rs'), confirm = read('src', 'confirm.rs');

  // (g) message « annulé » : pas une panne
  assert.equal(A.isCancelled(new Error("annulé par l'utilisateur")), true);
  assert.equal(A.isCancelled("annulé par l'utilisateur"), true);
  assert.equal(A.isCancelled(new Error('autre')), false);
  assert.equal(A.isCancelled(null), false);
  assert.equal(A.toastText("Échec : annulé par l'utilisateur"), A.CANCELLED_TEXT);
  assert.equal(A.toastText(A.CANCELLED_TEXT), A.CANCELLED_TEXT);
  assert.equal(A.toastText('Échec : disque plein'), 'Échec : disque plein');
  assert.equal(A.CANCELLED, guard.match(/CANCELLED: &str = "([^"]+)"/)[1]);
  const app = read('ui', 'app.js');
  assert.ok(/e\.cancelled = Amelio\.isCancelled/.test(app) && /Amelio\.toastText\(msg\)/.test(app), 'interface : annulation traitée proprement');
  for (const l of ['en', 'es', 'de', 'it', 'pt', 'zh', 'ja']) assert.ok(read('ui', 'textes', l + '.js').includes('"Action annulée : confirmation refusée."'), 'traduction ' + l);

  // (f) table exhaustive : chaque bras de run_checked est classé, et inversement
  const body = main.slice(main.indexOf('fn run_checked'), main.indexOf('use host::is_protected_path'));
  const arms = new Set();
  for (const m of body.matchAll(/^        ((?:"[A-Za-z0-9_.]+"(?: \| )?)+) =>/gm)) for (const n of m[1].matchAll(/"([^"]+)"/g)) arms.add(n[1]);
  const table = new Map([...guard.slice(guard.indexOf('pub const COMMANDS'), guard.indexOf('/// Scripts `ps`')).matchAll(/\("([A-Za-z0-9_.]+)", (f\(R\)|f\(S\)|Rule::ByArgs)\)/g)].map(m => [m[1], m[2]]));
  assert.ok(arms.size > 60 && table.size > 60, `bras ${arms.size}, table ${table.size}`);
  for (const a of arms) assert.ok(table.has(a), `commande non classée : ${a}`);
  for (const t of table.keys()) assert.ok(arms.has(t), `classement sans commande : ${t}`);
  assert.ok(/_ => Err\(format!\("commande inconnue/.test(body), 'repli : commande inconnue refusée');
  assert.ok(/guard::check\(cmd, a\)\?/.test(confirm) && /confirm::guarded\(cmd, a,/.test(main), 'toute commande passe par la garde');
  // outils et consoles
  const toolNames = [...main.slice(main.indexOf('fn tool_line'), main.indexOf('fn run(')).matchAll(/^        "([a-z_]+)" =>/gm)].map(m => m[1]).sort();
  const guardTools = [...guard.matchAll(/\("([a-z_]+)", [RS], K::/g)].map(m => m[1]).sort();
  assert.deepEqual(guardTools, toolNames, 'outils de réparation classés');
  // scripts ps : chaque script intégré est classé ou réservé à l'hôte
  const scripts = [...read('src', 'ps.rs').matchAll(/^        "([a-z_0-9]+)" => include_str/gm)].map(m => m[1]);
  const classed = new Set([...guard.matchAll(/^    (?:\("([a-z_0-9]+)", ")/gm)].map(m => m[1]));
  for (const m of guard.matchAll(/\("([a-z_0-9]+)", "[A-Za-z]*", [RS]\)/g)) classed.add(m[1]);
  const internal = new Set([...guard.match(/PS_INTERNAL: &\[&str\] = &\[([^\]]*)\]/)[1].matchAll(/"([^"]+)"/g)].map(m => m[1]));
  for (const s of scripts) assert.ok(classed.has(s) || internal.has(s), `script ps non classé : ${s}`);

  // sysint : table Rust = SYSINT (kb.js), PsExec absent, préréglages cohérents
  const kbMod = require(path.join(root, 'ui', 'kb.js'));
  const kb = kbMod.SYSINT.flatMap(c => c.items).map(t => ({ id: t.id, f: t.f, gui: !!t.gui, hasArgs: 'args' in t, presets: (t.presets || []).map(p => p[0]) }));
  assert.ok(kb.length > 70, 'outils Sysinternals lus : ' + kb.length);
  const st = read('src', 'sysint_table.rs');
  const rsFiles = [...st.slice(st.indexOf('pub const FILES'), st.indexOf('pub const PRESETS')).matchAll(/\("([^"]+)", (true|false)\)/g)].map(m => [m[1], m[2] === 'true']);
  { const a = rsFiles.map(x => x[0]), b = kb.map(t => t.f); assert.equal(JSON.stringify([...a].sort()), JSON.stringify([...b].sort()), 'fichiers Sysinternals'); }
  for (const t of kb) assert.equal(rsFiles.find(x => x[0] === t.f)[1], !!t.gui, 'gui ' + t.f);
  assert.ok(!/psexec/i.test(st.replace(/PsExec est volontairement absent[^\n]*/, '')), 'PsExec absent de la table');
  assert.ok(!kb.some(t => /psexec/i.test(t.f)), 'PsExec absent de l\'interface');
  const presets = [...st.slice(st.indexOf('pub const PRESETS')).matchAll(/\("([^"]+)", "([^"]+)", "((?:[^"\\]|\\.)*)"\),/g)].map(m => [m[1], m[2]]);
  for (const t of kb) {
    const mine = presets.filter(p => p[0] === t.f).map(p => p[1]).sort();
    assert.equal(JSON.stringify([...t.presets].sort()), JSON.stringify(mine), 'préréglages ' + t.f);
    assert.ok(!t.hasArgs, 'plus d\'arguments libres : ' + t.id);
  }
  assert.ok(!/data-args|Arguments \(facultatif\)/.test(app) && !/args, eula/.test(app), 'champ d\'arguments libre retiré');

  // registre : table Rust = TWEAKS + pause de Windows Update
  const rt = read('src', 'reg_table.rs');
  const rsReg = new Set([...rt.slice(rt.indexOf('pub const ENTRIES'), rt.indexOf('pub fn find')).matchAll(/^    \((.*)\),$/gm)].map(m => { const a = JSON.parse('[' + m[1].replace(/&\[/, '[') + ']'); return a[0] + '|' + a[1]; }));
  const kbReg = new Set(kbMod.TWEAKS.flatMap(t => (t.reg || []).map(r => r.path + '|' + r.name)));
  for (const k of kbReg) assert.ok(rsReg.has(k), 'registre absent de la table : ' + k);
  const extra = [...rsReg].filter(k => !kbReg.has(k));
  assert.ok(extra.every(k => k.startsWith('HKLM:\\SOFTWARE\\Microsoft\\WindowsUpdate\\UX\\Settings|Pause')), 'entrées en trop : ' + extra);

  // DNS : liste fermée = DNS de l'interface
  const dns = [...app.slice(app.indexOf('const DNS = ['), app.indexOf('async function loadDns')).matchAll(/\['(\d+\.\d+\.\d+\.\d+)', '(\d+\.\d+\.\d+\.\d+)'\]/g)].flatMap(m => [m[1], m[2]]);
  const rsDns = [...guard.match(/DNS_SERVERS: &\[&str\] = &\[([^\]]*)\]/)[1].matchAll(/"([^"]+)"/g)].map(m => m[1]);
  assert.deepEqual([...new Set(dns)].sort(), rsDns.slice().sort(), 'serveurs DNS');
  // consoles ouvertes
  const rsOpen = [...guard.match(/OPEN_TOOLS: &\[&str\] = &\[([^\]]*)\]/)[1].matchAll(/"([^"]+)"/g)].map(m => m[1]);
  for (const m of app.matchAll(/data-open-target="([^"]+)"/g)) assert.ok(/^ms-settings:|^https:/.test(m[1]) || rsOpen.includes(m[1]), 'cible open : ' + m[1]);

  // le crochet de test n'existe jamais dans une version distribuée
  const cargo = read('Cargo.toml'), rel = read('tools', 'release.ps1');
  assert.ok(/^\[features\]\s*\n(?:#.*\n)*test-hooks = \[\]/m.test(cargo) && !/^default\s*=/m.test(cargo), 'test-hooks désactivé par défaut');
  assert.ok(!/test-hooks|--features|--all-features/.test(rel.replace(/#.*$/gm, '').replace(/\$TestMarkers[^\n]*\n/, '')), 'release.ps1 n\'active pas test-hooks');
  assert.ok(/'bao-confirm-hook'/.test(rel), 'marqueur du crochet recherché dans le binaire');
  assert.ok(!/env::var|var_os|getenv/.test(guard) && !/env::var|var_os|getenv/.test(confirm), 'aucune variable d\'environnement lue par la garde');
  const hookAt = confirm.indexOf('pub mod hook');
  assert.ok(confirm.slice(Math.max(0, hookAt - 80), hookAt).includes('#[cfg(feature = "test-hooks")]'), 'module hook sous cfg');
  { const l = confirm.split('\n'); const i = l.findIndex(x => x.includes('hook::current()')); assert.ok(i > 0 && l[i - 1].trim() === '#[cfg(feature = "test-hooks")]', 'appel du hook sous cfg');
    const users = l.map((x, n) => [x, n]).filter(([x, n]) => /hook::/.test(x) && n > l.findIndex(y => y.includes('pub fn ask'))); assert.ok(users.every(([, n]) => n >= i && n <= i + 3), 'hook utilisé seulement dans le bloc cfg'); }
  assert.ok(/bao-confirm-hook/.test(confirm), 'marqueur dans le code du crochet');
  assert.ok(/MB_DEFBUTTON2/.test(confirm) && /MB_ICONWARNING/.test(confirm) && /IsWindow\(/.test(confirm), 'dialogue : défaut Non, avertissement, fenêtre requise');
  console.log('confirmations : gardes statiques OK');
}
