/* SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE */
'use strict';
/* Mise à jour des logiciels : liste « winget upgrade », cases à cocher, mise à jour une par une
   (chaque réussite inscrite dans l'Historique). winget est trouvé comme partout ailleurs : uniquement
   dans le paquet Microsoft protégé (voir src/winget.rs). */
TITLES.swupdates = 'Mises à jour des logiciels';
views.swupdates = async (v, live) => {
  v.innerHTML = `<h1>Mises à jour des logiciels</h1><p class="lead">Les logiciels installés qui ont une version plus récente, d'après winget (le gestionnaire de paquets de Microsoft). Cochez ceux à mettre à jour ; fermez-les d'abord, un logiciel ouvert peut refuser.</p>
    <div id="sw-body"><div class="spinner big"></div></div>`;
  let r;
  try { r = await bao.call('winget.upgrades'); } catch (e) { if (live()) $('#sw-body', v).innerHTML = `<div class="note warn">${esc(trad(String(e.message || e)))}</div>`; return; }
  if (!live()) return;
  const items = (r.items || []).filter(p => winget_ok(p.id));
  Amelio.cachePut(localStorage, 'swupdates', { count: items.length }, Date.now());
  if (!items.length) { $('#sw-body', v).innerHTML = `<div class="note ok">${esc(trad('Tous vos logiciels sont à jour.'))}</div>`; return; }
  const chosen = new Set(items.map(p => p.id)), state_ = new Map();
  v.innerHTML = `<h1>Mises à jour des logiciels</h1><p class="lead">Les logiciels installés qui ont une version plus récente, d'après winget (le gestionnaire de paquets de Microsoft). Cochez ceux à mettre à jour ; fermez-les d'abord, un logiciel ouvert peut refuser.</p>
    <div class="row" style="margin-bottom:12px"><span class="muted" id="sw-count"></span><span class="grow"></span>${checkAll('.sw-chk', '#sw-list')}<button class="btn primary" id="sw-go">Mettre à jour la sélection</button></div>
    <div id="sw-run"></div><div class="list" id="sw-list"></div>`;
  const vl = virtualList($('#sw-list', v), { est: 64 });
  const row = p => `<label class="item glass"><input type="checkbox" class="sw-chk" data-id="${esc(p.id)}"${chosen.has(p.id) ? ' checked' : ''}><div class="grow"><div class="title">${esc(p.name)} <span class="muted small">${esc(p.id)}</span></div><div class="sub">${esc(p.version)} → <b>${esc(p.available)}</b></div></div><div class="side" data-st="${esc(p.id)}">${state_.get(p.id) || ''}</div></label>`;
  const draw = () => { vl.set(items.map(row)); $('#sw-count', v).textContent = plural(chosen.size, 'logiciel sélectionné', 'logiciels sélectionnés'); $('#sw-go', v).disabled = !chosen.size; };
  v.addEventListener('change', e => { const c = e.target.closest('.sw-chk'); if (!c) return; c.checked ? chosen.add(c.dataset.id) : chosen.delete(c.dataset.id); $('#sw-count', v).textContent = plural(chosen.size, 'logiciel sélectionné', 'logiciels sélectionnés'); $('#sw-go', v).disabled = !chosen.size; });
  // « Tout sélectionner » agit sur les cases affichées : on reporte sur toute la liste
  v.addEventListener('click', e => { const b = e.target.closest('[data-check-all]'); if (!b) return; setTimeout(() => { if (b.dataset.checkAll === '1') items.forEach(p => chosen.add(p.id)); else chosen.clear(); draw(); }, 0); });
  draw();
  $('#sw-go', v).onclick = async () => {
    const list = items.filter(p => chosen.has(p.id));
    if (!list.length || !await confirmAction('Mettre à jour ces logiciels ?', `<p>${esc(plural(list.length, 'logiciel va être mis à jour', 'logiciels vont être mis à jour'))}. ${esc(trad("Fermez-les d'abord : un logiciel ouvert peut refuser la mise à jour."))}</p>`, 'Mettre à jour')) return;
    const box = $('#sw-run', v); let cur = null, stop = false, ok = 0; const failed = [];
    box.innerHTML = `<div class="card glass"><div class="progress" style="padding:0"><div class="spinner"></div><div class="grow"><b data-t></b><div class="muted small ellipsis" data-l></div></div><button class="btn danger" data-stop>Arrêter</button></div></div>`;
    $('[data-stop]', box).onclick = () => { stop = true; bao.cancel(cur); };
    $('#sw-go', v).disabled = true;
    for (const [i, p] of list.entries()) {
      if (stop || !live()) break;
      $('[data-t]', box).textContent = `${i + 1}/${list.length} : ${p.name}`;
      state_.set(p.id, '<span class="badge info">En cours</span>'); draw();
      cur = bao.call('winget.upgrade', { id: p.id, name: p.name }, x => { const l = $('[data-l]', box); if (l) l.textContent = x.line; });
      try {
        const res = await cur;
        state_.set(p.id, res.ok ? '<span class="badge ok">À jour</span>' : '<span class="badge bad">Échec</span>');
        if (res.ok) { ok++; chosen.delete(p.id); } else failed.push(`${p.name} : ${res.message}`);
      } catch (err) { state_.set(p.id, ''); if (!stop) failed.push(`${p.name} : ${err.message}`); }
    }
    if (!live()) return;
    localStorage.removeItem('cache:swupdates');
    box.innerHTML = `<div class="note ${failed.length ? 'warn' : 'ok'}">${esc(trad('{0} sur {1} mis à jour.', { 0: ok, 1: list.length }))}${failed.length ? '<br>' + failed.map(f => esc(trad(f))).join('<br>') : ''}</div>`;
    draw();
  };
};
/** Identifiant de paquet plausible (le même contrôle existe côté natif : src/winget.rs). */
function winget_ok(id) { return /^[A-Za-z0-9._+-]{1,127}$/.test(String(id)) && !String(id).startsWith('-'); }
