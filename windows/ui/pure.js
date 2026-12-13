/* SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE */
// Fonctions pures de l'interface (sans DOM) : Wi-Fi, débit, batterie, santé globale, cache daté,
// fenêtrage des longues listes. Testées par tests/ameliorations.cjs.
(function (root) {
  // --- Wi-Fi : sortie de « netsh wlan show interfaces », localisée selon Windows ---
  // Les libellés changent d'une langue à l'autre : on se fie à la structure (« clé : valeur »),
  // « SSID » (nom propre, jamais traduit) et à la valeur « 87% » du signal.
  function parseWlan(text) {
    const out = { connected: false, ssid: '', signal: null, bssid: '', channel: null };
    let section = null;
    for (const raw of String(text || '').split(/\r?\n/)) {
      const m = /^\s*([^:]+?)\s*:\s(.*)$/.exec(raw);
      if (!m) continue;
      const key = m[1].trim(), val = m[2].trim();
      if (key === 'SSID' && val) { out.ssid = out.ssid || val; out.connected = true; }
      else if (key === 'BSSID' && val) out.bssid = out.bssid || val;
      else if (/^\d{1,3}\s?%$/.test(val) && out.signal === null) out.signal = Math.min(100, parseInt(val, 10));
      else if (/^(Channel|Canal|Kanal|Canale|Canal|信道|チャネル)$/i.test(key) && /^\d+$/.test(val)) out.channel = +val;
      section = key;
    }
    if (!out.connected) out.signal = null;
    return out;
  }
  function signalLevel(pct) {
    if (pct == null || !isFinite(pct)) return 'unknown';
    return pct >= 75 ? 'excellent' : pct >= 50 ? 'good' : pct >= 30 ? 'fair' : 'weak';
  }
  // --- débit : octets reçus pendant `ms` millisecondes → Mb/s (mégabits, 10^6) ---
  function mbps(bytes, ms) {
    if (!(bytes > 0) || !(ms > 0)) return 0;
    return bytes * 8 / 1e6 / (ms / 1000);
  }
  // --- batterie ---
  // raw : { present, design, full, cycles } en mWh (0 ou absent = inconnu). Un PC de bureau n'a pas de batterie.
  function batteryReport(raw) {
    if (!raw || !raw.present) return { present: false };
    const design = +raw.design || 0, full = +raw.full || 0;
    const known = design > 0 && full > 0;
    const wear = known ? Math.max(0, Math.min(100, Math.round((1 - full / design) * 1000) / 10)) : null;
    const cycles = raw.cycles > 0 ? +raw.cycles : null;
    const health = wear == null ? 'unknown' : wear < 10 ? 'good' : wear < 25 ? 'fair' : wear < 40 ? 'worn' : 'bad';
    // la charge vient d'un script exécuté sous jeton utilisateur : entier de 0 à 100, sinon rien
    const charge = Number.isInteger(raw.charge) && raw.charge >= 0 && raw.charge <= 100 ? raw.charge : null;
    return { present: true, design: known ? design : null, full: known ? full : null, wear, cycles, health, charge };
  }
  // --- nom de disque : « C: » seulement (l'historique est un fichier modifiable par l'utilisateur) ---
  const safeDrive = d => typeof d === 'string' && /^[A-Z]:$/.test(d);
  // --- santé globale : alertes { level: bad|warn|info|ok } → note sur 100 ---
  function healthScore(alerts) {
    const cost = { bad: 25, warn: 10, info: 3, ok: 0 };
    let s = 100;
    for (const a of alerts || []) s -= cost[a.level] ?? 0;
    s = Math.max(0, s);
    return { score: s, level: s >= 85 ? 'good' : s >= 60 ? 'fair' : 'bad' };
  }
  // --- cache daté (stocké dans localStorage) : { t, v } ---
  function cacheGet(store, key, maxAgeMs, now) {
    try {
      const o = JSON.parse(store.getItem('cache:' + key));
      if (!o || typeof o.t !== 'number' || o.t > now) return null;
      return { value: o.v, age: now - o.t, fresh: now - o.t <= maxAgeMs };
    } catch (e) { return null; }
  }
  function cachePut(store, key, value, now) {
    try { store.setItem('cache:' + key, JSON.stringify({ t: now, v: value })); } catch (e) {}
  }
  // --- cache du tableau de bord : relu depuis le dossier de données de WebView2, modifiable par
  // l'utilisateur. Niveau dans une liste fermée, textes en chaînes, vue = identifiant simple.
  const LEVELS = ['bad', 'warn', 'info', 'ok'];
  function dashCache(value) {
    if (!value || !Array.isArray(value.recos) || !Number.isFinite(value.at) || value.recos.length > 100) return null;
    const str = (x) => (typeof x === 'string' ? x.slice(0, 500) : '');
    return {
      at: value.at,
      recos: value.recos.filter((r) => r && typeof r === 'object').map((r) => ({
        level: LEVELS.includes(r.level) ? r.level : 'info',
        title: str(r.title), text: str(r.text), btn: str(r.btn),
        view: typeof r.view === 'string' && /^[a-z]{1,30}$/.test(r.view) ? r.view : null,
      })),
    };
  }
  // --- fenêtrage : lignes à rendre pour une liste de hauteurs variables ---
  // heights[i] = hauteur mesurée ou 0 si inconnue (estimée par `est`). Renvoie
  // { start, end, before, after, total } : lignes [start, end) à afficher, espaceurs avant et après.
  function windowRange(heights, est, scrollTop, viewport, overscan) {
    const n = heights.length;
    let y = 0, start = 0;
    const h = (i) => heights[i] > 0 ? heights[i] : est;
    while (start < n && y + h(start) <= scrollTop) { y += h(start); start++; }
    let from = Math.max(0, start - overscan), before = 0;
    for (let i = 0; i < from; i++) before += h(i);
    let end = start, yy = y;
    while (end < n && yy < scrollTop + viewport) { yy += h(end); end++; }
    end = Math.min(n, end + overscan);
    let after = 0;
    for (let i = end; i < n; i++) after += h(i);
    return { start: from, end, before, after, total: before + after };
  }
  // --- confirmation native en mode administrateur : un refus n'est pas une panne ---
  const CANCELLED = "annulé par l'utilisateur"; // message de l'hôte (guard.rs)
  const CANCELLED_TEXT = 'Action annulée : confirmation refusée.';
  const isCancelled = (e) => String(e && e.message !== undefined ? e.message : e == null ? '' : e).trim() === CANCELLED;
  // « Échec : annulé par l'utilisateur » devient un simple « Action annulée »
  const toastText = (m) => (String(m == null ? '' : m).includes(CANCELLED) || String(m).includes(CANCELLED_TEXT) ? CANCELLED_TEXT : m);
  const api = { CANCELLED, CANCELLED_TEXT, isCancelled, toastText, parseWlan, signalLevel, mbps, batteryReport, safeDrive, healthScore, cacheGet, cachePut, dashCache, windowRange };
  if (typeof module !== 'undefined' && module.exports) module.exports = api; else root.Amelio = api;
})(typeof window !== 'undefined' ? window : globalThis);
