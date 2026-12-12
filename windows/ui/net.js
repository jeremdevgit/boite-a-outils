/* SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE */
'use strict';
/* Page Réseau : cartes, Wi-Fi et force du signal, DNS en cours (lecture seule, jeton utilisateur).
   Test de débit : uniquement sur clic, après une confirmation qui nomme le service. Tout ce qui vient
   de Windows est affiché comme du texte (esc / textContent), jamais comme du HTML. */
TITLES.network = 'Réseau';
views.network = async (v, live) => {
  const SPEED_SERVICE = 'speed.cloudflare.com (Cloudflare)';
  v.innerHTML = `<h1>Réseau</h1><p class="lead">Vos cartes réseau, la connexion Wi-Fi et les serveurs DNS utilisés. Lecture seule : rien n'est modifié ici.</p>
    <div id="net-body"><div class="spinner big"></div></div>`;
  let r;
  try { r = await ps('network'); } catch (e) { if (live()) $('#net-body', v).innerHTML = `<div class="note warn">${esc(trad(String(e.message || e)))}</div>`; return; }
  if (!live()) return;
  const ads = (r.adapters || []).filter(a => a.status === 'Up' || !a.virtual);
  const wifiAdapters = (r.adapters || []).filter(a => /802\.11|wireless|wi-?fi/i.test(`${a.media} ${a.desc}`));
  const wl = Amelio.parseWlan(r.wlan);
  const speed = s => !s ? '' : s >= 1e9 ? nf1.format(s / 1e9) + ' Gb/s' : nf0.format(s / 1e6) + ' Mb/s';
  const stat = a => a.status === 'Up' ? '<span class="badge ok">Connecté</span>' : '<span class="badge plain">Déconnecté</span>';
  const dns = [...new Set((r.adapters || []).filter(a => a.status === 'Up').flatMap(a => a.dns))];
  const LEVEL = { excellent: 'Excellent', good: 'Bon', fair: 'Moyen', weak: 'Faible', unknown: '—' };
  let wifi;
  if (wl.connected) {
    const lv = Amelio.signalLevel(wl.signal);
    wifi = `<div class="row"><b class="ellipsis" id="wl-ssid"></b><span class="badge ${lv === 'weak' ? 'bad' : lv === 'fair' ? 'warn' : 'ok'}">${esc(trad(LEVEL[lv]))}</span></div>
      <div class="bar${lv === 'weak' ? ' hot' : ''}"><i style="width:${wl.signal ?? 0}%"></i></div>
      <div class="muted small">${esc(trad('Signal'))} : ${wl.signal ?? '—'} %${wl.channel ? ' · ' + esc(trad('Canal')) + ' ' + wl.channel : ''}</div>
      ${lv === 'weak' || lv === 'fair' ? `<p class="muted small">${esc(trad('Rapprochez-vous du routeur ou évitez les murs épais : un signal faible ralentit la connexion.'))}</p>` : ''}`;
  } else if (wifiAdapters.length) wifi = `<div class="muted">${esc(trad("Le Wi-Fi n'est connecté à aucun réseau."))}</div>`;
  else wifi = `<div class="muted">${esc(trad("Aucun adaptateur Wi-Fi sur ce PC (connexion par câble)."))}</div>`;
  $('#net-body', v).innerHTML = `<div class="cards">
      <div class="card glass"><h3>Wi-Fi</h3>${wifi}</div>
      <div class="card glass"><h3>DNS en cours</h3>${dns.length ? `<div class="mono small break" id="net-dns"></div>` : `<div class="muted">${esc(trad('Aucun serveur DNS actif (hors ligne ?).'))}</div>`}</div>
      <div class="card glass"><h3>Test de débit</h3><p class="muted small">${esc(trad('Optionnel, jamais automatique. Télécharge 25 Mo depuis {0} pour mesurer la vitesse de réception.', { 0: SPEED_SERVICE }))}</p>
        <div class="row"><button class="btn" id="net-test">Mesurer le débit</button></div><div id="net-res" class="small" style="margin-top:8px"></div></div></div>
    <h2>Cartes réseau</h2><div class="list" id="net-ads">${ads.length ? '' : `<div class="empty">${esc(trad('Aucune carte réseau détectée.'))}</div>`}</div>`;
  if (wl.connected) $('#wl-ssid', v).textContent = wl.ssid;
  if (dns.length) $('#net-dns', v).textContent = dns.join(' · ');
  const list = $('#net-ads', v);
  for (const a of ads) {
    const el = document.createElement('div'); el.className = 'item glass';
    el.innerHTML = `<div><div class="title"><span data-n></span> ${stat(a)} ${a.virtual ? `<span class="badge plain">${esc(trad('Virtuelle'))}</span>` : ''}</div><div class="sub" data-d></div><div class="what small" data-i></div></div>`;
    $('[data-n]', el).textContent = a.name; $('[data-d]', el).textContent = `${a.desc}${a.speed > 0 && a.status === 'Up' ? ' · ' + speed(a.speed) : ''}`;
    $('[data-i]', el).textContent = [a.ipv4.length ? 'IPv4 ' + a.ipv4.join(', ') : '', a.gateway.length ? trad('Passerelle') + ' ' + a.gateway.join(', ') : '', a.dns.length ? 'DNS ' + a.dns.join(', ') : ''].filter(Boolean).join(' · ');
    list.append(el);
  }
  $('#net-test', v).onclick = async () => {
    if (!await confirmAction('Mesurer le débit ?', `<p>${esc(trad('Cela télécharge environ 25 Mo depuis {0}. Ce service voit votre adresse IP, comme tout site visité. Rien n\'est conservé par la Boîte à outils.', { 0: SPEED_SERVICE }))}</p>`, 'Mesurer')) return;
    const btn = $('#net-test', v), out = $('#net-res', v); btn.disabled = true; out.innerHTML = '<div class="spinner"></div>';
    try {
      const m = await bao.call('net.speedtest', {}, p => { if (live() && p.total) out.dataset.pct = Math.floor(p.done * 100 / p.total); });
      if (!live()) return;
      const rate = Amelio.mbps(m.bytes, m.ms);
      out.innerHTML = `<div class="note ok"><b>${esc(nf1.format(rate))} Mb/s</b> · ${esc(trad('latence'))} ${esc(String(m.latency))} ms · ${esc(fmtSize(m.bytes))}</div>`;
    } catch (e) { if (live()) out.innerHTML = `<div class="note warn">${esc(trad(String(e.message || e)))}</div>`; }
    if (live()) btn.disabled = false;
  };
};
