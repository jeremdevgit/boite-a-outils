/* SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE */
'use strict';
/* Listes virtualisées : seules les lignes visibles (plus une marge) existent dans la page ; des espaceurs
   gardent la hauteur et le défilement. Les lignes sont des chaînes HTML déjà échappées ; les clics restent
   gérés par délégation sur la page, donc rien ne change pour les appelants. Calcul : Amelio.windowRange. */
function virtualList(host, { rows = false, est = 72, overscan = 6 } = {}) {
  const scroller = $('#main');
  let items = [], heights = [], last = '', raf = 0, avg = est;
  const spacer = px => rows ? `<tr class="vspace" aria-hidden="true"><td colspan="99" style="height:${px}px;padding:0;border:0"></td></tr>` : `<div class="vspace" aria-hidden="true" style="height:${px}px"></div>`;
  function draw(force) {
    raf = 0;
    if (!host.isConnected || !items.length) return;
    const top = Math.max(0, scroller.getBoundingClientRect().top - host.getBoundingClientRect().top);
    const r = Amelio.windowRange(heights, avg, top, scroller.clientHeight, overscan);
    const key = r.start + ':' + r.end;
    if (!force && key === last) return;
    last = key;
    host.innerHTML = spacer(r.before) + items.slice(r.start, r.end).join('') + spacer(r.after);
    const rowsEl = [...host.children].slice(1, -1);
    // hauteurs réelles (marges comprises) : écart entre le haut de deux lignes consécutives
    const bottom = host.lastElementChild;
    let sum = 0, n = 0;
    rowsEl.forEach((el, i) => {
      const h = (rowsEl[i + 1] || bottom).offsetTop - el.offsetTop;
      if (h > 0) { heights[r.start + i] = h; sum += h; n++; }
    });
    if (n) avg = Math.round((avg * 3 + sum / n) / 4);
  }
  const schedule = () => { if (!raf) raf = requestAnimationFrame(() => draw(false)); };
  scroller.addEventListener('scroll', schedule, { passive: true });
  addEventListener('resize', schedule);
  router.cleanup.push(() => { scroller.removeEventListener('scroll', schedule); removeEventListener('resize', schedule); });
  return {
    /** Remplace le contenu (nouvelle liste de lignes HTML). */
    set(list, empty = '') {
      items = list; heights = new Array(list.length).fill(0); last = '';
      if (!list.length) { host.innerHTML = empty; return; }
      draw(true);
    },
    get count() { return items.length; },
  };
}
