/* SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE */
// Rapport de santé : un fichier HTML autonome (sans script ni ressource externe).
// Fonctions pures, testées par tests/rapport.cjs.
(function (root) {
  const tr = (s, v) => (typeof root.trad === 'function' ? root.trad(s, v) : v ? s.replace(/\{(\w+)\}/g, (m, k) => (k in v ? v[k] : m)) : s);
  const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const isWord = (c) => !!c && /[\p{L}\p{N}_]/u.test(c);

  // Minuscules par point de code (indices de l'original conservés : certaines minuscules changent de longueur).
  function fold(text) {
    let low = '';
    const at = [];
    for (let i = 0; i < text.length;) {
      const cp = text.codePointAt(i), n = cp > 0xffff ? 2 : 1;
      const l = text.slice(i, i + n).toLowerCase();
      for (let k = 0; k < l.length; k++) at.push(i);
      low += l;
      i += n;
    }
    at.push(text.length);
    return { low, at };
  }

  // Remplace `needle` sans tenir compte de la casse (Unicode) ; avec `bounded`, seulement comme mot entier.
  function replaceAll(text, needle, by, bounded) {
    if (!needle) return text;
    const h = fold(text), n = fold(needle).low;
    if (!n) return text;
    let out = '', i = 0, from = 0;
    for (;;) {
      const j = h.low.indexOf(n, from);
      if (j < 0) break;
      const s = h.at[j], e = h.at[j + n.length];
      from = j + 1;
      if (s < i || (j > 0 && h.at[j - 1] === s) || (j + n.length < h.low.length && h.at[j + n.length - 1] === e)) continue; // au milieu d'une lettre
      const ok = !bounded || (!isWord(text[s - 1]) && !isWord(text[e]));
      if (!ok) continue;
      out += text.slice(i, s) + by;
      i = e;
      from = j + n.length;
    }
    return out + text.slice(i);
  }

  // Masque le dossier personnel (d'abord) puis le nom d'utilisateur et le nom de l'ordinateur.
  function redact(text, who) {
    let s = String(text ?? '');
    const home = (who.home || '').replace(/[\\/]+$/, '');
    if (home) {
      s = replaceAll(s, home, '%USERPROFILE%', false);
      s = replaceAll(s, home.replace(/\\/g, '/'), '%USERPROFILE%', false);
    }
    // le dernier composant du dossier personnel peut différer du nom de session (compte Microsoft)
    const profile = home.split(/[\\/]/).pop();
    for (const w of new Set([who.user, profile])) if (w && w.length >= 2) s = replaceAll(s, w, tr('utilisateur'), true);
    if (who.computer && who.computer.length >= 2) s = replaceAll(s, who.computer, tr('ordinateur'), true);
    return s;
  }

  // d : { date, version, computer, user, home, os, cpu, memory:{total,available}, uptime, drives:[{drive,total,free}],
  //       startup:[{name,enabled,command}], sensors:[{name,items:[{l,v,unit}]}] }  ·  opts : { redact, fmtSize, fmtDuration }
  function render(d, opts) {
    const who = { user: d.user, home: d.home, computer: d.computer };
    const m = (s) => (opts.redact ? redact(s, who) : String(s ?? ''));
    const e = (s) => esc(m(s));
    const size = opts.fmtSize || ((b) => b + ' B');
    const dur = opts.fmtDuration || ((s) => s + ' s');
    const row = (k, v) => (v === '' || v == null ? '' : `<tr><th>${esc(k)}</th><td>${v}</td></tr>`);
    const mem = d.memory || {};
    const hw = [
      row(tr('Ordinateur'), e(d.computer)),
      row(tr('Utilisateur'), e(d.user)),
      row(tr('Système'), e(d.os)),
      row(tr('Processeur'), e(d.cpu)),
      row(tr('Mémoire'), mem.total ? esc(tr('{a} disponibles sur {b}', { a: size(mem.available), b: size(mem.total) })) : ''),
      row(tr('Allumé depuis'), d.uptime != null ? esc(dur(d.uptime)) : ''),
    ].join('');
    const drives = (d.drives || []).map((x) => {
      const used = x.total ? Math.round(((x.total - x.free) / x.total) * 100) : 0;
      return `<tr><th>${e(x.drive)}</th><td>${esc(tr('{a} libres sur {b}', { a: size(x.free), b: size(x.total) }))} (${used} %)<div class="bar"><i style="width:${used}%"></i></div></td></tr>`;
    }).join('');
    const startup = (d.startup || []).map((s) => `<tr><th>${e(s.name)}</th><td>${esc(s.enabled ? tr('Actif') : tr('Coupé'))}<div class="cmd">${e(s.command)}</div></td></tr>`).join('');
    const sensors = (d.sensors || []).filter((g) => (g.items || []).length).map((g) =>
      `<h3>${esc(g.name)}</h3><table>${g.items.map((i) => row(i.l, esc(`${Math.round(i.v * 10) / 10}${i.unit ? ' ' + i.unit : ''}`))).join('')}</table>`).join('');
    const none = `<p class="muted">${esc(tr('Aucune donnée'))}</p>`;
    const sec = (title, body, table = true) => `<h2>${esc(title)}</h2>${body ? (table ? `<table>${body}</table>` : body) : none}`;
    const privacy = opts.redact ? tr('Nom d\'utilisateur et chemins personnels masqués.') : tr('Ce rapport contient votre nom d\'utilisateur et vos chemins personnels.');
    return `<!DOCTYPE html>
<html lang="${esc(root.LANG || 'fr')}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<title>${esc(tr('Rapport de santé'))} — ${esc(d.date)}</title>
<style>body{font:15px/1.5 system-ui,sans-serif;max-width:860px;margin:2rem auto;padding:0 1rem;color:#1d2330}h1{margin-bottom:0}h2{margin-top:2rem;border-bottom:1px solid #d5d9e2;padding-bottom:.2rem}h3{margin:1rem 0 .2rem}table{border-collapse:collapse;width:100%}th,td{text-align:left;padding:.3rem .5rem;border-bottom:1px solid #eceff4;vertical-align:top}th{width:32%;font-weight:600}.muted,.cmd{color:#6b7385;font-size:.85em;word-break:break-all}.bar{height:6px;background:#e3e7ee;border-radius:3px;margin-top:3px}.bar i{display:block;height:100%;background:#3b82f6;border-radius:3px}@media(prefers-color-scheme:dark){body{background:#12151c;color:#e6e9f0}h2,th,td{border-color:#2a3040}.bar{background:#2a3040}}</style></head><body>
<h1>${esc(tr('Rapport de santé'))}</h1>
<p class="muted">${esc(tr('Généré le'))} ${esc(d.date)} · ${esc(tr('Boîte à outils'))} ${esc(d.version)}<br>${esc(privacy)}</p>
${sec(tr('Matériel'), hw)}${sec(tr('Espace disque'), drives)}${sec(tr('Démarrage'), startup)}${sec(tr('Capteurs'), sensors, false)}
</body></html>`;
  }

  const api = { redact, render, esc };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.Rapport = api;
})(typeof window !== 'undefined' ? window : globalThis);
