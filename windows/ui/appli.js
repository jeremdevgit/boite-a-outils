/* SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE */
'use strict';
/* Page « Application » : réglages de l'interface elle-même (thème, …). Chaque carte est ajoutée à window.appCards. */
window.appCards.push((v, box) => {
  const cur = getTheme();
  box.insertAdjacentHTML('beforeend', `<h2>Apparence</h2><div class="card glass"><div class="row"><span class="grow">Thème</span>${filterSelect('theme-pick', 'Thème', [['auto', 'Suivre Windows'], ['light', 'Clair'], ['dark', 'Sombre']])}</div></div>`);
  const sel = $('#theme-pick', box); sel.value = cur;
  sel.onchange = () => setTheme(sel.value);
});
