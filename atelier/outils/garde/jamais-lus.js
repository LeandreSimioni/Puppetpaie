/* LES TEXTES QUE LE MOTEUR ENVOIE ET QUE LA PAGE N'EMPLOIE JAMAIS (Léandre, 24/12/2026 : « si c'est pas utile pour
 * l'humain, c'est pas utile pour l'agent »). Ce qu'une route rend est l'écran : un texte que la page reçoit et ne lit
 * jamais n'est vu de personne, et un agent, lui, le lit encore. Il s'ôte du moteur, pas de la page. Cherchés par
 * `tout-cliquer.js`, qui ouvre et clique tout. */
"use strict";

/** Dans la page, avant ses scripts : chaque réponse d'une route se note texte par texte (`recus`, sous sa route et sa
 *  place), et chaque texte que la page lit se note au moment où elle le lit (`lus`). Un texte : trois mots au moins. Ce
 *  que porte une charge n'en est pas un : c'est ce que le geste renvoie ; ni les choix d'une liste, qu'on lit en l'ouvrant. Ce que dit un acte réel (`engage`), que le garde
 *  ne clique pas, ne se note pas : sa boîte ne s'ouvre pas. Le relevé passe d'un chargement de la page au suivant. */
function noterCeQuiSeLit(engage) {
  const CLE = "garde-jamais-lus";
  const vide = { recus: {}, lus: {} };
  let garde = vide;
  try { garde = JSON.parse(sessionStorage.getItem(CLE)) || vide; } catch { /* une page sans origine n'a pas de relevé */ }
  window.__garde_textes = garde;
  window.addEventListener("pagehide", () => { try { sessionStorage.setItem(CLE, JSON.stringify(garde)); } catch { /* idem */ } });
  const actes = new Set(engage);
  // Une réponse qui en porte d'autres (`lectures` : l'ouverture, le mois) : chacune se note sous sa propre route.
  const noter = (sac, sous, ici, texte) => {
    const portee = ici.match(/^.*\.lectures\.([\w-]+)\.resultat(.*)$/);
    const [route, place] = portee ? [portee[1], portee[2]] : [sous, ici];
    (sac[route] = sac[route] || {})[place] = sac[route][place] || texte;
  };
  const recevoir = (route, place, v) => {
    if (typeof v === "string") { if (/\S\s+\S+\s+\S/.test(v)) noter(garde.recus, route, place, v); return; }
    if (!v || typeof v !== "object") return;
    if (Array.isArray(v)) { v.forEach((x) => recevoir(route, place + "[]", x)); return; }
    if (typeof v.route === "string" && actes.has(v.route)) return;
    for (const k of Object.keys(v)) if (k !== "charge" && k !== "choix") recevoir(route, `${place}.${k}`, v[k]);
  };
  const suivies = new WeakMap(), sources = new WeakMap();
  const suivre = (route, place, v) => {
    if (!v || typeof v !== "object") return v;
    if (suivies.has(v)) return suivies.get(v);
    const p = new Proxy(v, {
      get(o, k, r) {
        const x = Reflect.get(o, k, r);
        if (typeof k !== "string" || typeof x === "function") return x;
        const ici = Array.isArray(o) && /^\d+$/.test(k) ? `${place}[]` : `${place}.${k}`;
        if (typeof x === "string") noter(garde.lus, route, ici, "lu");
        return suivre(route, ici, x);
      },
    });
    suivies.set(v, p);
    sources.set(p, { route, place, v });
    return p;
  };
  // Une copie que la page fait d'une réponse se suit comme elle.
  const copier = window.structuredClone.bind(window);
  window.structuredClone = (v, ...reste) => {
    const s = sources.get(v);
    return s ? suivre(s.route, s.place, copier(s.v)) : copier(v, ...reste);
  };
  document.addEventListener("DOMContentLoaded", () => {
    const appeler = window.appelerMoteur;
    if (typeof appeler !== "function") return;
    window.appelerMoteur = async (route, ...reste) => {
      const r = await appeler(route, ...reste);
      recevoir(route, "", r);
      return suivre(route, "", r);
    };
  });
}

/** Ce que le relevé de la page dit : une ligne par texte reçu et jamais lu, sa route, sa place dans la réponse, son début.
 *  `montrees` : les routes que la page montre ; le catalogue des routes se lit en ligne de commande. */
function jamaisLus({ recus, lus }, montrees) {
  const fautes = [];
  for (const [route, textes] of Object.entries(recus)) {
    if (!montrees.has(route)) continue;
    for (const [place, texte] of Object.entries(textes)) {
      if (!(lus[route] || {})[place]) fautes.push(`${route}, ${place.slice(1)} : la page reçoit ce texte et ne s'en sert jamais, « ${texte.slice(0, 80)} »`);
    }
  }
  return fautes;
}

module.exports = { noterCeQuiSeLit, jamaisLus };
