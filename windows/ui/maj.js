/* SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE */
'use strict';
/* Mise à jour automatique. Le programme natif ne contacte que GitHub, vérifie la signature du
   fichier téléchargé et refuse tout le reste (voir src/update.rs) : cette page ne fait que
   l'afficher. Vérification 10 s après le lancement, puis toutes les 24 h. Silencieuse hors ligne. */
(function () {
  const KEY = 'majAuto';
  const auto = () => { try { return localStorage.getItem(KEY) !== '0'; } catch { return true; } };
  const box = $('#maj');
  let found = null, later = null, busy = false, checking = false, failure = '';

  const hide = () => { box.hidden = true; box.replaceChildren(); };
  function render(status) {
    if (!found) return hide();
    box.hidden = false;
    const notes = found.notes ? `<details class="maj-notes"><summary>${esc(trad('Nouveautés'))}</summary><pre></pre></details>` : '';
    box.innerHTML = `<div class="row maj-row"><b>${esc(trad('Version {v} disponible', { v: found.version }))}</b>
      <span class="grow muted small" id="maj-status">${esc(status || '')}</span>
      <button class="btn small primary" id="maj-go"${busy ? ' disabled' : ''}>${esc(trad('Installer'))}</button>
      <button class="btn small" id="maj-later"${busy ? ' disabled' : ''}>${esc(trad('Plus tard'))}</button></div>
      ${failure ? `<div class="note warn">${esc(failure)}</div>` : ''}${notes}`;
    const pre = $('pre', box);
    if (pre) pre.textContent = found.notes; // texte brut, jamais du HTML
    $('#maj-go', box).onclick = install;
    $('#maj-later', box).onclick = () => { later = found.version; hide(); };
  }

  async function check(manual) {
    if (checking || busy) return null;
    checking = true;
    try {
      const r = await bao.call('update.check');
      if (r.available) {
        found = r; failure = '';
        if (manual || later !== r.version) render();
      } else {
        found = null; hide();
        if (manual) toast(trad('Vous utilisez déjà la dernière version.'));
      }
      return r;
    } catch (e) {
      if (manual) toast(trad(String(e.message || e)));
      return null;
    } finally { checking = false; }
  }

  async function install() {
    if (!found || busy) return;
    busy = true; failure = '';
    render(trad('Téléchargement…'));
    try {
      await bao.call('update.install', {}, p => {
        const s = $('#maj-status', box);
        if (!s) return;
        s.textContent = p.phase === 'verify' ? trad('Vérification de la signature…')
          : p.total ? trad('Téléchargement… {p} %', { p: Math.min(100, Math.floor(p.done * 100 / p.total)) }) : trad('Téléchargement…');
      });
      render(trad('Installation en cours : la Boîte à outils va redémarrer…'));
    } catch (e) {
      busy = false;
      failure = trad(String(e.message || e));
      render();
    }
  }

  // mise à jour lancée au démarrage précédent mais version inchangée : installateur échoué
  bao.call('update.outcome').then(r => {
    if (!r.failed || !/^[0-9.]+$/.test(r.version)) return;
    const a = document.createElement('a');
    a.href = 'https://github.com/jeremdevgit/boite-a-outils/releases/tag/v' + r.version;
    a.target = '_blank'; a.rel = 'noopener'; a.textContent = trad('Voir la version');
    box.hidden = false;
    box.innerHTML = `<div class="row maj-row"><span class="note warn grow">${esc(trad("La mise à jour n'a pas pu être installée."))}</span></div>`;
    $('.row', box).append(a);
  }).catch(() => {});

  setTimeout(() => { if (auto()) check(false); }, 10000);
  setInterval(() => { if (auto()) check(false); }, 24 * 3600 * 1000);

  window.appCards = [];
  TITLES.appsettings = 'Application';
  views.appsettings = async (v) => {
    v.innerHTML = `<h1>Application</h1><p class="lead">Réglages de la Boîte à outils elle-même.</p>
      <h2>Mises à jour</h2>
      <div class="card glass"><div class="row"><span>Version installée</span><b>${esc(state.info?.version || '')}</b></div>
        <label class="row"><input type="checkbox" id="maj-auto"${auto() ? ' checked' : ''}> <span>Rechercher les mises à jour automatiquement</span></label>
        <p class="muted small">Seule connexion : GitHub (api.github.com, github.com, objects.githubusercontent.com, release-assets.githubusercontent.com). Chaque mise à jour est signée : sans signature valide, elle n'est jamais installée.</p>
        <div class="row"><button class="btn" id="maj-now">Rechercher maintenant</button><span class="muted small" id="maj-res"></span></div></div>
      <div id="app-more"></div>`;
    for (const card of window.appCards) card(v, $('#app-more', v));
    $('#maj-auto', v).onchange = e => { try { localStorage.setItem(KEY, e.target.checked ? '1' : '0'); } catch {} };
    $('#maj-now', v).onclick = async () => {
      const b = $('#maj-now', v); b.disabled = true;
      await check(true);
      b.disabled = false;
    };
  };
})();
