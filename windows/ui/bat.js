/* SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE */
'use strict';
/* Usure de la batterie : capacité d'origine et actuelle, cycles. Portables uniquement ; lecture seule
   sous jeton utilisateur, et administrateur seulement si Windows refuse la lecture. */
TITLES.battery = 'Batterie';
views.battery = async (v, live) => {
  v.innerHTML = `<h1>Batterie</h1><p class="lead">L'usure d'une batterie se mesure en comparant sa capacité actuelle à sa capacité d'origine. Lecture seule.</p><div id="bat-body"><div class="spinner big"></div></div>`;
  const body = $('#bat-body', v);
  let raw;
  try {
    raw = await ps('battery');
    if (raw.present && raw.denied && state.elevated) raw = await ps('battery', { admin: true });
  } catch (e) { if (live()) body.innerHTML = `<div class="note warn">${esc(trad(String(e.message || e)))}</div>`; return; }
  if (!live()) return;
  const b = Amelio.batteryReport(raw);
  if (!b.present) { body.innerHTML = `<div class="note info">${esc(trad("Ce PC n'a pas de batterie (PC de bureau) : rien à mesurer."))}</div>`; return; }
  if (b.wear == null) {
    body.innerHTML = `<div class="note warn">${esc(trad(raw.denied ? "Windows refuse la lecture de la capacité de la batterie sans droits administrateur. Relancez la Boîte à outils en administrateur." : "Ce PC ne fournit pas la capacité d'origine de la batterie : l'usure ne peut pas être calculée."))}</div>
      <div class="card glass">${raw.charge != null ? `${esc(trad('Charge actuelle'))} : <b>${raw.charge} %</b>` : ''}</div>`;
    return;
  }
  const wh = x => nf1.format(x / 1000) + ' Wh';
  const BADGE = { good: ['ok', 'Bon état'], fair: ['info', 'Usure normale'], worn: ['warn', 'Usée'], bad: ['bad', 'Très usée'] };
  const [cls, label] = BADGE[b.health];
  const TIP = { good: 'La batterie a gardé presque toute sa capacité.', fair: "Perte de capacité normale avec l'âge.", worn: "L'autonomie a nettement baissé : un remplacement peut se justifier si elle vous gêne.", bad: "La batterie ne tient plus qu'une partie de sa charge d'origine : envisagez de la remplacer." };
  body.innerHTML = `<div class="cards"><div class="card glass"><h3>Usure</h3><div style="font-size:34px;font-weight:650">${nf1.format(b.wear)} %</div><span class="badge ${cls}">${esc(trad(label))}</span>
      <div class="bar${b.wear >= 40 ? ' hot' : ''}"><i style="width:${Math.min(100, b.wear)}%"></i></div></div>
    <div class="card glass"><h3>Capacité</h3><div class="row"><span class="grow">Capacité d'origine</span><b>${wh(b.design)}</b></div><div class="row"><span class="grow">Capacité actuelle (pleine charge)</span><b>${wh(b.full)}</b></div>
      <div class="bar"><i style="width:${Math.min(100, b.full / b.design * 100).toFixed(1)}%"></i></div></div>
    <div class="card glass"><h3>Utilisation</h3><div class="row"><span class="grow">Cycles de charge</span><b>${b.cycles ?? '—'}</b></div>${raw.charge != null ? `<div class="row"><span class="grow">Charge actuelle</span><b>${raw.charge} %</b></div>` : ''}</div></div>
    <p class="muted">${esc(trad(TIP[b.health]))}</p>`;
};
