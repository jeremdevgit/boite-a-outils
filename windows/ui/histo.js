/* SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE */
'use strict';
/* Historique de l'espace disque sur 90 jours (relevé à chaque lancement, stocké localement :
   %LOCALAPPDATA%\BoiteAOutils\espace-disque.json). Graphique SVG vectoriel : net sur écran haute densité. */
async function diskHistory(v, live) {
  const box = $('#dk-hist', v);
  if (!box) return;
  let r;
  try { r = await bao.call('disk.history'); } catch { box.hidden = true; return; }
  if (!live()) return;
  const drives = (r.drives || []).filter(d => Amelio.safeDrive(d.drive) && Array.isArray(d.points) && d.points.length);
  if (!drives.length) { box.innerHTML = `<h3>Espace disque (90 jours)</h3><div class="muted small">${esc(trad('Le suivi commence aujourd\'hui : revenez dans quelques jours.'))}</div>`; return; }
  box.innerHTML = `<div class="row"><h3 class="grow" style="margin:0">Espace disque (90 jours)</h3>${drives.length > 1 ? filterSelect('dk-pick', 'Disque', drives.map(d => [d.drive, d.drive])) : `<b>${esc(drives[0].drive)}</b>`}</div><div id="dk-chart"></div><div class="small" id="dk-note"></div>`;
  const draw = name => {
    const d = drives.find(x => x.drive === name) || drives[0];
    const pts = d.points, W = 300, H = 90, t0 = pts[0][0], t1 = Math.max(pts[pts.length - 1][0], t0 + 1);
    const x = t => ((t - t0) / (t1 - t0) * W).toFixed(1), y = p => (H - Math.min(1, p[1] / p[2]) * H).toFixed(1);
    const line = pts.length > 1 ? pts.map(p => `${x(p[0])},${y(p)}`).join(' ') : `0,${y(pts[0])} ${W},${y(pts[0])}`;
    const last = pts[pts.length - 1], pct = last[1] / last[2] * 100;
    $('#dk-chart', box).innerHTML = `<svg viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" style="width:100%;height:96px;display:block;margin:8px 0 2px" role="img" aria-label="${esc(trad('Espace utilisé au fil du temps'))}">
      <line x1="0" x2="${W}" y1="${H / 2}" y2="${H / 2}" stroke="var(--line)" stroke-width="1" vector-effect="non-scaling-stroke"/>
      <polygon points="0,${H} ${line} ${W},${H}" fill="var(--accent)" opacity=".16"/>
      <polyline points="${line}" fill="none" stroke="${pct > 90 ? 'var(--bad)' : 'var(--accent)'}" stroke-width="2" vector-effect="non-scaling-stroke" stroke-linejoin="round"/></svg>
      <div class="row small muted"><span>${esc(fmtDate(t0))}</span><span class="grow"></span><span>${esc(fmtDate(t1))}</span></div>`;
    const first = pts[0], delta = last[1] - first[1];
    const note = [`${esc(trad('Utilisé'))} : <b>${nf1.format(pct)} %</b> (${esc(fmtSize(last[1]))} / ${esc(fmtSize(last[2]))})`];
    if (pts.length > 1) note.push(`${delta >= 0 ? '+' : '−'}${esc(fmtSize(Math.abs(delta)))} ${esc(trad('depuis le premier relevé'))}`);
    else note.push(esc(trad('Un seul relevé pour l\'instant.')));
    if (last[2] - last[1] <= 0) note.push(`<span style="color:var(--bad)">${esc(trad('Disque plein.'))}</span>`);
    else if (d.daysToFull != null && d.daysToFull <= 365) note.push(`<span style="color:var(--${d.daysToFull <= 30 ? 'warn' : 'soft'})">${esc(trad('Plein dans environ {0} jours si la tendance continue.', { 0: d.daysToFull }))}</span>`);
    $('#dk-note', box).innerHTML = note.join(' · ');
  };
  const pick = $('#dk-pick', box);
  if (pick) pick.onchange = () => draw(pick.value);
  draw(drives[0].drive);
}
