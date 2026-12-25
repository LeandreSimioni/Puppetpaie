/* CE QUE LE MOTEUR ENVOIE ET QUE LA PAGE N'EMPLOIE JAMAIS (Léandre, 25/12/2026 : « si jamais il y a une information du
 * moteur qui n'est pas pertinente, on l'enlève pour les deux ») : une phrase, un mot, un nombre, une date, un oui ou non.
 * Ce qu'une route rend est l'écran : ce que la page reçoit et ne lit jamais n'est vu de personne, et un agent, lui, le lit
 * encore. Il s'ôte du moteur, pas de la page. Cherché par `tout-cliquer.js`, qui ouvre et clique tout.
 * Le garde n'accuse que ce qui est sûr : une valeur que la page n'a pas lue, et dont aucun de ses scripts ne nomme la clé. Une
 * clé qu'un script nomme se montre peut-être dans un cas que la compagnie de l'essai n'a pas. */
"use strict";

const fs = require("fs");
const path = require("path");

/** Dans la page, avant ses scripts : chaque réponse d'une route se note valeur par valeur (`recus`, sous sa route et sa
 *  place), et chaque valeur que la page lit se note au moment où elle la lit (`lus`). Une valeur vide n'en est pas une. Ce
 *  que porte une charge non plus : c'est ce que le geste renvoie ; ni les choix d'une liste, qu'on lit en l'ouvrant. Ce que dit un
 *  acte réel (`engage`), que le garde ne clique pas, ne se note pas : sa boîte ne s'ouvre pas. Le relevé passe d'un chargement de la page au suivant. */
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
    if (v === null || v === undefined || v === "") return;
    if (typeof v !== "object") { noter(garde.recus, route, place, String(v).slice(0, 80)); return; }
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
        if (x !== null && typeof x !== "object") noter(garde.lus, route, ici, "lu");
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

/** Chaque mot que les scripts de la page `page` (son dossier) écrivent, leurs commentaires ôtés ; et, sous « nom[ », chaque table
 *  qu'ils lisent par une clé calculée (`propose[nature]`). */
function motsDeLaPage(page) {
  const js = path.join(page, "js");
  const lire = (d, fin) => fs.readdirSync(d).filter((f) => f.endsWith(fin)).map((f) => fs.readFileSync(path.join(d, f), "utf8"));
  const code = lire(js, ".js").concat(lire(page, ".html")).join("\n").replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|\s)\/\/.*$/gm, "");
  return new Set([...code.match(/[\p{L}_$][\p{L}\w$]*/gu), ...(code.match(/\.[\p{L}_$][\p{L}\w$]*\[(?=[\p{L}_$])/gu) || []).map((t) => t.slice(1))]);
}

/** Ce que le relevé de la page dit : une ligne par morceau reçu (une valeur, ou la table qui la porte) où la page n'a jamais
 *  rien lu, le premier de son chemin dont aucun script ne nomme la clé (`mots`) : sa route, sa place dans la réponse, son début. Une table qui se
 *  lit par une clé calculée (les aides des cases) n'est pas accusée : un script l'écrit ainsi, ou une autre de ses clés que rien ne nomme a été lue. Un
 *  relevé vide est une faute : il ne prouve rien. `montrees` : les routes que la page montre ; le catalogue des routes se lit
 *  en ligne de commande. */
function jamaisLus({ recus, lus }, montrees, mots) {
  if (!Object.keys(recus).length || !Object.keys(lus).length) return ["le garde de ce qui ne se lit jamais n'a rien relevé : il ne prouve rien"];
  const cleDe = (place) => place.replace(/\[\]/g, "").split(".").pop();
  const parent = (place) => place.slice(0, place.lastIndexOf("."));
  // Chaque morceau qui mène à une place, de la réponse à elle : `.paies[]`, `.paies[].net`.
  const chemin = (place) => [...place.matchAll(/\.[^.]+/g)].map((m) => place.slice(0, m.index + m[0].length));
  const fautes = new Map();
  for (const [route, textes] of Object.entries(recus)) {
    if (!montrees.has(route)) continue;
    const lues = new Set(Object.keys(lus[route] || {}).flatMap(chemin));
    const tables = new Set([...lues].filter((p) => !mots.has(cleDe(p))).map(parent));
    for (const [place, texte] of Object.entries(textes)) {
      const morceau = chemin(place).find((p) => !lues.has(p) && !mots.has(cleDe(p)) && !tables.has(parent(p)) && !mots.has(parent(p).split(".").pop() + "["));
      if (morceau) fautes.set(`${route}, ${morceau.slice(1)}`, texte);
    }
  }
  return [...fautes].map(([ou, texte]) => `${ou} : la page le reçoit et ne s'en sert jamais, « ${texte} »`);
}

module.exports = { noterCeQuiSeLit, jamaisLus, motsDeLaPage };
