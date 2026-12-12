/* SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE */
'use strict';
/* Page « Application » : réglages de l'interface elle-même (thème, …). Chaque carte est ajoutée à window.appCards. */
window.appCards.push((v, box) => {
  const cur = getTheme();
  box.insertAdjacentHTML('beforeend', `<h2>Apparence</h2><div class="card glass"><div class="row"><span class="grow">Thème</span>${filterSelect('theme-pick', 'Thème', [['auto', 'Suivre Windows'], ['light', 'Clair'], ['dark', 'Sombre']])}</div></div>`);
  const sel = $('#theme-pick', box); sel.value = cur;
  sel.onchange = () => setTheme(sel.value);
});
window.appCards.push((v, box) => {
  const ms = state.info?.startMs;
  box.insertAdjacentHTML('beforeend', `<h2>Performances de démarrage</h2><div class="card glass"><p class="small" id="start-ms"></p><p class="muted small">Les analyses du tableau de bord ne se lancent qu'à l'ouverture de l'accueil, et leurs résultats sont gardés une heure.</p></div>`);
  $('#start-ms', box).textContent = ms ? trad("Fenêtre prête en {0} ms après le lancement du programme.", { 0: nf0.format(ms) }) : '';
});
