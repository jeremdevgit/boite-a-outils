/* SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE */
// Thème clair / sombre : suit Windows par défaut ("auto"), réglable à la main (page Application).
// Chargé dans <head> avant le style : aucune image sombre qui clignote au démarrage.
(function () {
  var t = 'auto';
  try { var s = localStorage.getItem('theme'); if (s === 'light' || s === 'dark') t = s; } catch (e) {}
  var mq = window.matchMedia ? matchMedia('(prefers-color-scheme: light)') : null;
  function light() { return t === 'light' || (t === 'auto' && !!mq && mq.matches); }
  function apply() {
    document.documentElement.dataset.theme = light() ? 'light' : 'dark';
    // barre de titre de la fenêtre (fournie par Windows) assortie au thème
    if (window.ipc) window.ipc.postMessage(JSON.stringify({ cmd: 'theme', dark: !light() }));
    window.dispatchEvent(new Event('themechange'));
  }
  window.getTheme = function () { return t; };
  window.setTheme = function (x) {
    t = x === 'light' || x === 'dark' ? x : 'auto';
    try { if (t === 'auto') localStorage.removeItem('theme'); else localStorage.setItem('theme', t); } catch (e) {}
    apply();
  };
  if (mq && mq.addEventListener) mq.addEventListener('change', function () { if (t === 'auto') apply(); });
  document.documentElement.dataset.theme = light() ? 'light' : 'dark';
  document.addEventListener('DOMContentLoaded', function () { if (light() && window.ipc) apply(); });
})();
