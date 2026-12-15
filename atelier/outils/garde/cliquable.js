#!/usr/bin/env node
/* CHAQUE ROUTE SE CLIQUE (le plan « Un seul logiciel, un seul dessin », étape 1).
 *
 * Le 11/12/2026, le voile du téléchargement de l'accueil s'est posé par-dessus les choix du « + » : la route existait,
 * son bouton se voyait, et on ne pouvait plus créer de compagnie. Aucun test ne cliquait. Ce garde-ci parcourt la
 * vraie fenêtre comme une personne : l'accueil et les choix du « + », puis, dans une compagnie fictive, chaque onglet,
 * chaque place (`data-place`), son « Avancé ». À chaque arrêt, tout ce qui se clique et se voit (bouton, lien, case,
 * liste) doit recevoir le clic : le point au centre de la chose (`elementFromPoint`) est elle, ou dedans. Et chaque
 * route dont la fiche dit qu'elle se voit à une place (`rendu` : sa porte ; `auto` : son bouton sous « Avancé ») y
 * est trouvée et cliquable. Et tout ce qui s'y voit suit la charte (le plan, étape 2) : chaque couleur,
 * taille de texte et arrondi est une valeur que `:root` déclare (`horsCharte`).
 *
 * ET UN CLIC QUI LIT N'APPELLE QUE SA ROUTE (Léandre, 13/12/2026 : « si c'est ta tendance naturelle de me faire ça, on
 * est foutu ») : la page avait repris l'habitude de relire l'état et la configuration après chaque geste, même
 * « Ouvrir » ou « Modifier ». Le garde compte ce que la page demande au moteur : rien n'étant écrit, l'état de la
 * compagnie ne se relit jamais une fois ouverte ; et sur chaque place, chaque geste visible dont la route lit
 * (`acte` : `lit`, un bouton qui ne demande rien) se clique, et n'appelle que sa route (`lecturesDeLaPlace`).
 *
 * ET LA PAGE N'APPELLE QUE CE QU'UNE RÉPONSE LUI DONNE (Léandre, 14/12/2026 : « ça a l'air léger et solide ») : la page
 * ne nomme qu'une route, `plan-des-routes` ; ses portes (`portes`), les pièces du mois, les routes des cartes, chaque
 * geste et chaque lecture lui viennent d'une réponse. Le garde relève chaque nom de route que les réponses portent
 * (hors de la liste des fiches du catalogue, qui les nomme toutes) et refuse un appel qu'aucune n'a donné ; seule une
 * route `rendu` ou `auto` se trouve sans cela, par sa place.
 *
 *   PUPPETPAIE_ATELIER=<moteur-atelier> node atelier/outils/garde/cliquable.js <dossier de travail neuf>
 *
 * Rien ne s'écrit dans une compagnie : le garde ne clique que les onglets, les places et les gestes qui lisent, et
 * regarde le reste. */
"use strict";
const path = require("path");
const fs = require("fs");
const { execFileSync } = require("child_process");
const banc = require("../banc/banc.js");

const JOUR = "2026-12-12";

const CLIQUABLES = "button, a[href], input:not([type=hidden]), select, textarea, summary, [role=button]";

/** Dans la page : chaque chose cliquable visible de `racine` qui ne reçoit pas le clic, décrite en une ligne. */
function couvertes([racine, sel]) {
  const dire = (e) => {
    const t = (e.innerText || e.value || e.getAttribute("aria-label") || e.getAttribute("title") || "").trim().replace(/\s+/g, " ");
    return `<${e.tagName.toLowerCase()}${e.id ? "#" + e.id : ""}> « ${t.slice(0, 60)} »`;
  };
  const r = document.querySelector(racine) || document.body;
  const fautes = [];
  for (const e of r.querySelectorAll(sel)) {
    if (!e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) continue;
    if (e.disabled) continue;
    e.scrollIntoView({ block: "center", inline: "center" });
    const b = e.getBoundingClientRect();
    if (b.width < 1 || b.height < 1) continue;
    const x = Math.min(Math.max(b.left + b.width / 2, 0), innerWidth - 1);
    const y = Math.min(Math.max(b.top + b.height / 2, 0), innerHeight - 1);
    const h = document.elementFromPoint(x, y);
    if (!h) continue;
    if (h === e || e.contains(h)) continue;
    const etiquette = h.closest("label");
    if (etiquette && (etiquette.control === e || etiquette.contains(e))) continue;
    fautes.push(`${dire(e)} est sous ${dire(h)}`);
  }
  return fautes;
}

/** Dans la page : chaque valeur vue (une couleur, une taille de texte, un arrondi) que la charte ne connaît pas. La
 *  charte est ce que `:root` déclare (`interface.css`) : ses couleurs, ses tailles (`--t-…`), son arrondi
 *  (`--rayon`) ; un rond (50 %) et l'angle droit sont des formes, pas des arrondis. Une seule ligne par valeur. */
function horsCharte(racine) {
  const rac = getComputedStyle(document.documentElement);
  // L'accueil et une compagnie déclarent chacun leur charte dans `:root` (`pages/accueil.html`, `interface.css`).
  const sonde = document.createElement("span");
  document.body.appendChild(sonde);
  const couleur = (v) => { sonde.style.color = ""; sonde.style.color = v; return sonde.style.color ? getComputedStyle(sonde).color : null; };
  const couleurs = new Set(["rgba(0, 0, 0, 0)"]);
  const tailles = new Set();
  const rayons = new Set(["0px", "50%"]);
  for (const feuille of document.styleSheets) {
    let regles; try { regles = feuille.cssRules; } catch (e) { continue; }
    for (const r of regles) {
      if (r.selectorText !== ":root") continue;
      for (const nom of r.style) {
        const v = rac.getPropertyValue(nom).trim();
        if (nom.startsWith("--t-")) tailles.add(v);
        else if (nom === "--rayon") rayons.add(v);
        else { const c = couleur(v); if (c) couleurs.add(c); }
      }
    }
  }
  sonde.remove();
  const fautes = new Map();
  const dire = (e) => e.tagName.toLowerCase() + (e.id ? "#" + e.id : "") + (e.classList.length ? "." + [...e.classList].join(".") : "");
  const r = document.querySelector(racine) || document.body;
  for (const e of [r, ...r.querySelectorAll("*")]) {
    if (e.closest("svg") || !e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) continue;
    const b = e.getBoundingClientRect();
    if (b.width < 1 || b.height < 1) continue;
    // La chose, puis ce que son `::before` et son `::after` dessinent (une coche, un rond).
    for (const pseudo of [null, "::before", "::after"]) {
    const st = getComputedStyle(e, pseudo);
    if (pseudo && (st.content === "none" || st.content === "normal" || st.display === "none")) continue;
    const ou = dire(e) + (pseudo || "");
    const voir = (quoi, v, ok) => { if (!ok) { const k = quoi + " " + v; if (!fautes.has(k)) fautes.set(k, ou); } };
    // Un texte : celui de la chose, ce qu'une case porte, ou ce qu'un pseudo-élément écrit.
    const texte = e.matches("input, select, textarea") || (pseudo ? st.content.replace(/"/g, "").trim() !== ""
      : [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()));
    if (texte) {
      voir("couleur", st.color, couleurs.has(st.color));
      voir("taille", st.fontSize, tailles.has(st.fontSize));
    }
    voir("fond", st.backgroundColor, couleurs.has(st.backgroundColor));
    for (const c of ["Top", "Right", "Bottom", "Left"]) {
      if (parseFloat(st["border" + c + "Width"]) > 0 && st["border" + c + "Style"] !== "none") {
        voir("trait", st["border" + c + "Color"], couleurs.has(st["border" + c + "Color"]));
      }
    }
    for (const c of ["TopLeft", "TopRight", "BottomRight", "BottomLeft"]) {
      const v = st["border" + c + "Radius"];
      // Un rond peut s'écrire en pixels : un arrondi d'au moins la moitié du petit côté.
      voir("arrondi", v, v.split(" ").every((x) => rayons.has(x) || (x.endsWith("px") && parseFloat(x) >= Math.min(b.width, b.height) / 2)));
    }
    }
  }
  return [...fautes].map(([k, ou]) => `${k} (${ou})`);
}

/** Dans la page : chaque texte visible qui est coupé (Léandre : « on ne coupe jamais un texte : mieux vaut laid que
 *  tronqué »). Un mot est coupé quand il sort, à gauche ou à droite, de ce qui le contient sans le montrer (tout ce qui
 *  n'a pas `overflow: visible` : une boîte qui défile, une case à `hidden`) ou de la fenêtre ; ou par le bas de ce qui le
 *  cache (`hidden`, `clip`) : défiler de haut en bas n'est pas couper. Une case ou une liste est coupée quand ce qu'elle
 *  montre est plus large qu'elle. Une ligne par chose qui coupe. */
function coupes(racine) {
  const r = document.querySelector(racine) || document.body;
  const dire = (e) => e.tagName.toLowerCase() + (e.id ? "#" + e.id : "") + (e.classList.length ? "." + [...e.classList].join(".") : "");
  const visible = (e) => e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true });
  const fautes = new Map();
  const noter = (ou, texte) => { if (!fautes.has(ou)) fautes.set(ou, texte.trim().replace(/\s+/g, " ").slice(0, 50)); };
  const marcheur = document.createTreeWalker(r, NodeFilter.SHOW_TEXT);
  for (let n; (n = marcheur.nextNode());) {
    const e = n.parentElement;
    if (!n.textContent.trim() || !e || e.closest("svg, option, script, style, select") || !visible(e)) continue;
    const rg = document.createRange(); rg.selectNodeContents(n);
    const morceaux = [...rg.getClientRects()].filter((q) => q.width > 1 && q.height > 1);
    if (!morceaux.length) continue;
    let coupe = null;
    for (let a = e; a && a !== document.documentElement && !coupe; a = a.parentElement) {
      const st = getComputedStyle(a);
      const cote = st.overflowX !== "visible", bas = st.overflowY === "hidden" || st.overflowY === "clip";
      if (!cote && !bas) continue;
      const b = a.getBoundingClientRect();
      const g = b.left + a.clientLeft, d = g + a.clientWidth, h = b.top + a.clientTop, f = h + a.clientHeight;
      if (morceaux.some((q) => (cote && (q.left < g - 1 || q.right > d + 1)) || (bas && (q.top < h - 1 || q.bottom > f + 1)))) coupe = dire(a);
      // Ce qui est posé sur la fenêtre (`position: fixed`, une liste ouverte) échappe à ce qui le contient.
      if (st.position === "fixed") break;
    }
    if (!coupe && morceaux.some((q) => q.left < -1 || q.right > innerWidth + 1)) coupe = "la fenêtre";
    if (coupe) noter(`texte coupé par ${coupe}`, n.textContent);
  }
  // Une case, une liste : ce qu'elle montre (sa valeur, le choix pris) tient dans sa largeur.
  const sonde = document.createElement("span");
  sonde.style.cssText = "position:absolute;visibility:hidden;white-space:pre";
  document.body.appendChild(sonde);
  // Une case de texte : une date, un nombre, un mot de passe ne s'affichent pas comme leur valeur.
  for (const e of r.querySelectorAll("select, input:not([type]), input[type=text], input[type=email], input[type=tel], input[type=search], input[type=url]")) {
    if (!visible(e)) continue;
    const montre = e.matches("select") ? (e.selectedOptions[0] || {}).text || "" : e.value || e.placeholder || "";
    if (!montre.trim()) continue;
    const st = getComputedStyle(e);
    sonde.style.font = st.font; sonde.style.letterSpacing = st.letterSpacing; sonde.textContent = montre;
    // Une liste garde à droite la place de sa flèche (son `padding-right`) : le choix tient avant.
    const place = e.clientWidth - parseFloat(st.paddingLeft) - parseFloat(st.paddingRight);
    if (sonde.getBoundingClientRect().width > place + 1) noter(`${e.matches("select") ? "liste" : "case"} coupée (${dire(e)})`, montre);
  }
  sonde.remove();
  return [...fautes].map(([ou, texte]) => [ou, `${ou} : « ${texte} »`]);
}

/** LES PIÈCES DE LA CHARTE, et ce qui les reconnaît : chaque bouton, case ou titre visible est d'une seule pièce, la
 *  première qui le reconnaît. Une pièce n'a qu'un dessin (Léandre, 13/12/2026 : « pourquoi y a encore des vieilles
 *  règles ») : ses formes mesurées (`piecesVues`) sont les mêmes partout ; deux formes d'une pièce sont une faute. */
const PIECES = [
  ["onglet", ".onglets button, .sous-onglets button:not(.avance-liste button)"],
  ["choix d'un menu", ".avance-liste button, .menu-ligne button, .menu-imprevu button"],
  ["lien", ".lien, button.signaler, .montant-vise, a"],
  ["flèche du mois", ".choix-mois-pas"],
  ["nom du mois", ".choix-mois-nom"],
  ["mois de l'année", ".choix-mois-douze button"],
  ["jour du calendrier", ".cal button"],
  ["bouton de la fenêtre", ".fenetre-boutons button, .engagement > .v-reduire, .retour-accueil"],
  ["tuile", ".tuile[data-tuile]"],
  ["fil : message", ".fil-message"],
  ["fil : réponse", ".fil-reponse:not(.attente)"],
  ["fil : en attente", ".fil-reponse.attente"],
  ["pastille", ".pastille"],
  ["petit bouton", "button.petit"],
  ["bouton", "button"],
  ["liste", "select, .liste-tape"],
  ["texte long", "textarea"],
  ["case", "input:not([type=checkbox]):not([type=radio]):not([type=hidden]):not([type=range]):not([type=file]), select, textarea"],
  ["titre d'un message", ".encart h3"],
  ["titre de partie", "h2, h3"],
  ["tableau d'un texte", ".c-tableau th"],
  ["tête de colonne", "th"],
];
const SANS_MESURE = new Set(["lien"]);

/** Dans la page : chaque pièce visible et sa forme mesurée, [pièce, forme, où] ; et chaque coche qui n'a pas sa taille
 *  (la hauteur des majuscules à côté d'une ligne, 1,5 fois son texte devant une rangée d'une liste où l'on choisit). */
function piecesVues([racine, pieces, sansMesure]) {
  const r = document.querySelector(racine) || document.body;
  const dire = (e) => e.tagName.toLowerCase() + (e.id ? "#" + e.id : "") + (e.classList.length ? "." + [...e.classList].join(".") : "");
  const px = (v) => Math.round(parseFloat(v) * 10) / 10;
  const vues = [], coches = [];
  const tout = [r, ...r.querySelectorAll("*")].filter((e) => e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })
    && e.getBoundingClientRect().width >= 1);
  for (const e of tout) {
    // Une coche ou un rond devant son texte est sur la même ligne que lui, pas au-dessus (Léandre, 13/12/2026 : « pourquoi
    // il serait pas à côté ? À gauche, quoi »).
    if (e.matches("label input[type=checkbox], label input[type=radio]")) {
      const t = [...e.closest("label").childNodes].find((n) => n.nodeType === 3 && n.textContent.trim());
      if (t) {
        const r = document.createRange(); r.selectNodeContents(t); const l = r.getClientRects()[0]; const b = e.getBoundingClientRect();
        if (l && (b.bottom <= l.top || b.top >= l.bottom)) coches.push(`${e.type === "radio" ? "rond" : "coche"} pas à côté de son texte (${dire(e)})`);
      }
      // Un texte de deux lignes passe à la ligne sous lui, pas sous la coche : chaque ligne commence au même bord.
      const lignes = new Map();
      for (const n of [...e.closest("label").querySelectorAll("*"), e.closest("label")].flatMap((x) => [...x.childNodes]).filter((n) => n.nodeType === 3 && n.textContent.trim())) {
        const r = document.createRange(); r.selectNodeContents(n); r.setStart(n, n.textContent.search(/\S/));
        for (const q of r.getClientRects()) if (q.width > 1) { const k = Math.round(q.top); lignes.set(k, Math.min(lignes.get(k) ?? Infinity, q.left)); }
      }
      const bords = [...lignes.values()];
      if (e.closest("label.coche") && bords.length > 1 && Math.max(...bords) - Math.min(...bords) > 1) coches.push(`texte d'une coche qui ne s'aligne pas d'une ligne à l'autre (${dire(e)})`);
    }
    if (e.matches("input[type=checkbox]")) {
      const st = getComputedStyle(e);
      // Petite : la hauteur des majuscules de son texte (`1cap`) ; grande : 1,5 fois son texte.
      const sonde = document.createElement("span"); sonde.style.cssText = "position:absolute;height:1cap;width:0;font:inherit";
      e.parentElement.appendChild(sonde); const cap = sonde.getBoundingClientRect().height; sonde.remove();
      const [voulu, dit] = e.closest(".liste-choix .choix") ? [1.5 * parseFloat(st.fontSize), "1,5 fois son texte"] : [cap, "la hauteur de ses majuscules"];
      if (Math.abs(parseFloat(st.height) - voulu) > 0.3) coches.push(`coche de ${parseFloat(st.height)} px au lieu de ${dit} (${dire(e)})`);
      continue;
    }
    const p = pieces.find(([, sel]) => e.matches(sel));
    if (!p || sansMesure.includes(p[0])) continue;
    const st = getComputedStyle(e);
    const h = px(e.getBoundingClientRect().height);
    let forme;
    if (/^(titre|tête)/.test(p[0])) forme = `taille ${px(st.fontSize)}, ${st.color}, graisse ${st.fontWeight}, casse ${st.textTransform}, trait ${st.borderBottomWidth}, dedans ${px(st.paddingTop)}`;
    else forme = `taille ${px(st.fontSize)}${["bouton", "petit bouton", "liste", "case"].includes(p[0]) && !e.matches("textarea") ? `, hauteur ${h}` : ""}, dedans ${px(st.paddingTop)}/${px(st.paddingRight)}/${px(st.paddingBottom)}/${px(st.paddingLeft)}, arrondi ${st.borderTopLeftRadius}`;
    vues.push([p[0], forme, dire(e)]);
  }
  return { vues, coches };
}

/** La boîte ouverte (un voile visible), s'il y en a une : alors seul ce qu'elle porte se regarde. */
async function racineOuverte(page) {
  return page.evaluate(() => {
    const v = [...document.querySelectorAll(".voile, [role=dialog]")].find((e) => e.checkVisibility() && !e.classList.contains("cachee"));
    return v ? (v.id ? "#" + v.id : null) : "body";
  });
}

/** On attend un état, pas une durée : la page n'a plus bougé depuis 300 ms (au plus 3 s). La fenêtre interroge le
 *  moteur sans cesse : « le réseau au repos » n'arrive jamais. */
async function posee(page) {
  await page.evaluate(() => new Promise((fini) => {
    let t = setTimeout(arret, 300);
    const o = new MutationObserver(() => { clearTimeout(t); t = setTimeout(arret, 300); });
    const fin = setTimeout(arret, 3000);
    function arret() { o.disconnect(); clearTimeout(fin); fini(); }
    o.observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true });
  }));
}

/** Dans la page : chaque ligne visible qui est une erreur du JavaScript de la page, que la page attrape et montre (une
 *  carte qui ne se dessine pas le dit à sa place, `dessinerCarte`) : la personne la voit, c'est une faute de la page. */
function erreursDeLaPage(racine) {
  const r = document.querySelector(racine) || document.body;
  return r.innerText.split("\n").map((l) => l.trim())
    .filter((l) => /^(TypeError|ReferenceError|SyntaxError)\b|Cannot read properties of|is not a function|is not defined/.test(l));
}

async function regarder(page, ou, fautes, boite, charte, formes) {
  await posee(page);
  const racine = boite || (await racineOuverte(page)) || "body";
  for (const l of await page.evaluate(erreursDeLaPage, racine)) if (!charte.has(ou + l)) { charte.add(ou + l); fautes.push(`${ou} : la page montre une erreur de son JavaScript, « ${l} »`); }
  // Avant `couvertes`, qui fait défiler chaque chose jusqu'au milieu de l'écran.
  // Une ligne par chose qui coupe, à chaque place où elle coupe.
  for (const [cle, f] of await page.evaluate(coupes, racine)) if (!charte.has(ou + cle)) { charte.add(ou + cle); fautes.push(`${ou} : ${f}`); }
  for (const f of await page.evaluate(couvertes, [racine, CLIQUABLES])) fautes.push(`${ou} : ${f}`);
  for (const f of await page.evaluate(horsCharte, racine)) if (!charte.has(f.split(" (")[0])) { charte.add(f.split(" (")[0]); fautes.push(`${ou} : hors de la charte, ${f}`); }
  const { vues, coches } = await page.evaluate(piecesVues, [racine, PIECES, [...SANS_MESURE]]);
  for (const f of coches) if (!charte.has(f.split(" (")[0])) { charte.add(f.split(" (")[0]); fautes.push(`${ou} : ${f}`); }
  for (const [piece, forme, ou_] of vues) {
    if (!formes.has(piece)) formes.set(piece, new Map());
    if (!formes.get(piece).has(forme)) formes.get(piece).set(forme, `${ou} › ${ou_}`);
  }
}

async function principal() {
  const dossier = process.argv[2];
  if (!dossier) { process.stderr.write("usage : cliquable.js <dossier de travail neuf>\n"); process.exit(2); }
  if (fs.existsSync(dossier)) fs.rmSync(dossier, { recursive: true });
  // LA FICTIVE DU FIL DE FER, refaite de son scénario dans l'installation du banc (un clone n'a pas `fictives/`).
  const depot = path.join(__dirname, "..", "..", "..");
  const atelier = (args, input) => execFileSync(process.env.PUPPETPAIE_ATELIER, args,
    { input, env: { ...process.env, PUPPETPAIE_CODE: path.join(depot, "logiciel", "donnees") }, stdio: ["pipe", "pipe", "ignore"] });
  await banc.lancer(dossier, { jour: JOUR });
  const fil = path.join(dossier, "installation", "fictives", "fictive-fil-de-fer");
  if (!fs.existsSync(fil)) atelier(["scenario", "livrer", path.join(depot, "atelier", "fictives", "fictive-fil-de-fer"), fil, "--jusqu-au", JOUR]);
  const plan = JSON.parse(atelier(["route", "--racine", fil, "--date", JOUR], JSON.stringify({ route: "plan-des-routes", charge: {} }))).resultat.routes;
  const fautes = [];
  const vues = new Set();
  let page, fermer;
  try {
    ({ page, fermer } = await banc.ouvrir(dossier));
    page.on("pageerror", (e) => fautes.push(`erreur de la page : ${e.message}`));
    // Chaque demande de la page au moteur, par le nom de sa route (`/api/<route>`), dans l'ordre.
    const appels = [];
    page.on("request", (r) => { const m = new URL(r.url()).pathname.match(/^\/api\/([^/]+)$/); if (m) appels.push(m[1]); });
    // Chaque nom de route qu'une réponse donne à la page (`donnees`), relevé à mesure que les réponses arrivent.
    const noms = new Set(plan.map((f) => f.nom));
    const donnees = new Set();
    const releves = [];
    page.on("response", (r) => {
      const m = new URL(r.url()).pathname.match(/^\/api\/([^/]+)$/);
      // Une réponse qui n'est pas du JSON (un fichier servi) ne donne aucune route. Celle dont le corps se perd (la page
      // est partie) n'en donne pas non plus : ce qu'elle aurait donné et que la page appelle se dit en faute, jamais tu.
      if (m) releves.push(r.json().then((d) => relever(d, noms, donnees, m[1] === "plan-des-routes" || m[1] === "routes"), () => {}));
    });
    const actes = new Map(plan.map((f) => [f.nom, f.acte]));
    const charte = new Set();
    const formes = new Map();
    const regarde = (ou, boite) => regarder(page, ou, fautes, boite, charte, formes);

    // L'ACCUEIL, puis l'écran du « + », pour chaque provenance de sa liste.
    await page.waitForSelector(".tuile.ajouter");
    await regarde("L'accueil");
    await page.click(".tuile.ajouter").catch((e) => fautes.push(`L'accueil : « + » ne se clique pas (${e.message.split("\n")[0]})`));
    // La liste « D'où vient-elle ? » se choisit comme la personne le fait : elle s'ouvre, on clique un choix.
    const provenance = "#ajout-ecran [data-geste-liste] .liste-tape";
    await page.waitForSelector(provenance, { state: "visible", timeout: 10000 })
      .catch(() => fautes.push("L'accueil : l'écran du « + » ne se montre pas"));
    await regarde("L'accueil › « + »", "#ajout");
    await page.click(provenance).catch((e) => fautes.push(`L'accueil › « + » : la liste « D'où vient-elle ? » ne s'ouvre pas (${e.message.split("\n")[0]})`));
    const provenances = await page.$$eval(".liste-ouverte .liste-rang", (r) => r.map((x) => x.textContent.trim()).filter(Boolean)).catch(() => []);
    await page.keyboard.press("Escape");
    if (!provenances.length) fautes.push("L'accueil › « + » : la liste « D'où vient-elle ? » n'offre aucun choix");
    for (const p of provenances) {
      await page.click(provenance);
      await page.locator(".liste-ouverte .liste-rang", { hasText: p }).first().click()
        .catch((e) => fautes.push(`L'accueil › « + » : « ${p} » ne se clique pas (${e.message.split("\n")[0]})`));
      await page.waitForFunction((v) => document.querySelector("#ajout-ecran [data-geste-liste] .liste-tape")?.value === v
        && ![...document.querySelectorAll("#ajout-ecran .discret")].some((x) => x.textContent.startsWith("Lecture")), p, { timeout: 10000 })
        .catch(() => fautes.push(`L'accueil › « + » : « ${p} » ne se pose pas`));
      await regarde(`L'accueil › « + » › ${p}`, "#ajout");
    }
    for (const f of plan.filter((f) => (f.ecran || "").startsWith("L'accueil") && f.affichage === "rendu")) vues.add(f.nom);

    // UNE COMPAGNIE FICTIVE, ouverte comme une personne.
    await page.reload();
    await page.click(".tuiles-bloc summary");
    await page.locator(".tuile", { hasText: "Fil de Fer" }).first().click();
    await page.waitForSelector("button[data-vue]", { timeout: 60000 });
    await posee(page);
    for (let i = 0; i < 3 && await page.isVisible("#voile"); i++) await page.click("#voile", { position: { x: 5, y: 5 } });
    // La compagnie est ouverte : à partir d'ici, le garde n'écrit rien, et l'état ne se relit plus.
    const ouverte = appels.length;

    const onglets = await page.$$eval("button[data-vue]", (b) => b.map((x) => x.dataset.vue));
    for (const vue of onglets) {
      await page.click(`button[data-vue="${vue}"]`).catch((e) => fautes.push(`Onglet ${vue} : ne se clique pas (${e.message.split("\n")[0]})`));
      // La ligne du message (`#message`, js/tuyau.js) passe au-dessus de l'écran et s'efface d'elle-même : on attend
      // qu'elle soit partie, comme la personne qui la lit avant de cliquer dessous.
      await page.waitForSelector("#message", { state: "hidden", timeout: 8000 })
        .catch(() => fautes.push(`Onglet ${vue} : la ligne du message reste à l'écran`));
      await regarde(`Onglet ${vue}`);
      const places = await page.$$eval(`#vue-${vue} [data-place]`, (b) => b.map((x) => ({ place: x.dataset.place, fiche: x.dataset.fiche, route: x.dataset.route || null })))
        .catch(() => []);
      for (const p of places) {
        const porte = page.locator(`[data-fiche="${p.fiche}"][data-place="${p.place}"]`).first();
        const parLAvance = !(await porte.isVisible());
        if (parLAvance) {
          // Une porte rangée sous « Avancé ▾ » : on ouvre la liste.
          const groupe = page.locator(".sous-onglets-avance:visible .avance-ouvrir").first();
          if (await groupe.count()) await groupe.click();
        }
        await porte.click({ timeout: 2000 }).catch((e) => fautes.push(`${p.place} : sa porte ne se clique pas (${e.message.split("\n")[0]})`));
        if (p.route) vues.add(p.route);
        // Une route `rendu` n'a pas de porte à son nom : la page la trouve par sa place (`js/avance.js`).
        for (const f of plan.filter((f) => f.affichage === "rendu" && f.ecran === p.place)) vues.add(f.nom);
        await regarde(p.place);
        // Arrivé par « Avancé », on n'y cache rien une seconde fois : chaque geste de l'écran se voit.
        if (parLAvance && await page.locator(`#vue-${vue} details.ligne-avance:visible`).count()) {
          fautes.push(`${p.place} : on y arrive par « Avancé », et des gestes s'y cachent encore sous un second « Avancé »`);
        }
        await lecturesDeLaPlace(page, `#vue-${vue}`, p.place, porte, actes, appels, fautes);
        for (const f of plan.filter((f) => f.affichage === "auto" && f.ecran === p.place)) await bouton(page, f, fautes, vues);
      }
      // Les places qui sont l'onglet lui-même (Historique, Exports) : leur « Avancé » est dans l'onglet, et l'écran que
      // leur route rend s'y pose (`poserLEcranRendu`).
      await page.click(`button[data-vue="${vue}"]`).catch(() => {});
      const nomDeLOnglet = (await page.textContent(`button[data-vue="${vue}"]`)).trim();
      const rendues = plan.filter((f) => f.affichage === "rendu" && f.ecran === nomDeLOnglet);
      if (rendues.length && await page.locator(`#vue-${vue} :is(.rangs, table.tableau, [data-ecran-cases], [data-gestes-ecran])`).first()
        .waitFor({ state: "visible", timeout: 10000 }).then(() => true, () => false)) rendues.forEach((f) => vues.add(f.nom));
      for (const f of plan.filter((f) => f.affichage === "auto" && !places.some((p) => p.place === f.ecran))) {
        await bouton(page, f, fautes, vues);
      }
    }
    // « UN PROBLÈME, UNE IDÉE ? », la boîte du bandeau.
    await page.click("#signaler").catch((e) => fautes.push(`Un problème, une idée ? : ne se clique pas (${e.message.split("\n")[0]})`));
    await page.waitForSelector("#sg-boite", { state: "visible", timeout: 10000 }).catch(() => fautes.push("Un problème, une idée ? : sa boîte ne s'ouvre pas"));
    await regarde("Un problème, une idée ?", "#sg-boite");
    // La boîte est l'écran que sa route rend.
    if (await page.locator("#sg-boite [data-ecran-cases]:visible").count()) {
      for (const f of plan.filter((f) => f.affichage === "rendu" && f.ecran === "Un problème, une idée ?")) vues.add(f.nom);
    }
    for (const f of plan.filter((f) => f.affichage === "auto" && f.ecran === "Un problème, une idée ?")) await bouton(page, f, fautes, vues);
    await page.click("#sg-fermer").catch(() => {});
    // Chaque relecture se dit avec ce que la page a demandé juste avant : c'est là qu'est le clic qui l'a faite.
    await Promise.all(releves);
    const parSaPlace = new Set(plan.filter((f) => f.affichage === "rendu" || f.affichage === "auto").map((f) => f.nom));
    for (const r of new Set(appels)) {
      if (r !== "plan-des-routes" && !donnees.has(r) && !parSaPlace.has(r)) fautes.push(`${r} : la page l'appelle sans qu'aucune réponse la lui donne`);
    }
    appels.slice(ouverte).forEach((r, i, l) => {
      if (r === "etat") fautes.push(`l'état de la compagnie s'est relu sans que rien ne soit écrit, après ${l.slice(Math.max(0, i - 3), i).join(", ") || "l'ouverture"}`);
    });

    for (const [piece, f] of formes) if (f.size > 1) {
      fautes.push(`« ${piece} » a ${f.size} dessins :${[...f].map(([forme, ou]) => `\n      ${forme} (${ou})`).join("")}`);
    }
    for (const f of plan.filter((f) => (f.affichage === "rendu" || f.affichage === "auto") && !vues.has(f.nom))) {
      fautes.push(`${f.nom} (${f.affichage}, ${f.ecran}) : on ne la trouve nulle part dans la fenêtre`);
    }
  } finally {
    if (fermer) await fermer();
    banc.arreter(dossier);
  }
  if (fautes.length) {
    process.stdout.write(`${fautes.length} chose(s) à revoir :\n${fautes.map((f) => "  - " + f).join("\n")}\n`);
    process.exit(1);
  }
  process.stdout.write("Tout ce qui se voit se clique, et suit la charte.\n");
}

/** LES ROUTES QU'UNE RÉPONSE DONNE : chaque texte de la réponse `x` qui est le nom d'une route. Le catalogue
 *  (`catalogue` : `plan-des-routes`, `routes`) nomme toutes les routes dans la liste de ses fiches : elle ne donne rien. */
function relever(x, noms, donnees, catalogue) {
  if (typeof x === "string") { if (noms.has(x)) donnees.add(x); return; }
  if (!x || typeof x !== "object") return;
  for (const [k, v] of Object.entries(x)) {
    if (catalogue && k === "routes" && Array.isArray(v)) continue;
    relever(v, noms, donnees, catalogue);
  }
}

/** LES GESTES QUI LISENT D'UNE PLACE : chaque route d'un geste visible de la place (`data-route`, posé par le dessinateur)
 *  dont l'acte est `lit`, une fois chacune. Le clic n'appelle que sa route : le catalogue (`routes`) et une liste longue
 *  (`liste`), qui se lisent quand ce qu'ils servent se montre, ne comptent pas. Un geste qui ouvre sa boîte (il demande
 *  quelque chose) ne part pas : la boîte se ferme. Après chaque clic, la place se rouvre par sa porte. */
async function lecturesDeLaPlace(page, vue, place, porte, actes, appels, fautes) {
  const routes = await page.$$eval(`${vue} button[data-route]`, (b) => b.filter((x) => x.checkVisibility()).map((x) => x.dataset.route));
  for (const route of [...new Set(routes)].filter((r) => actes.get(r) === "lit")) {
    const b = page.locator(`${vue} button[data-route="${route}"]:visible`).first();
    if (!(await b.count())) continue;
    const libelle = (await b.innerText()).trim();
    const avant = appels.length;
    await b.click({ timeout: 3000 }).catch((e) => fautes.push(`${place} › « ${libelle} » : ne se clique pas (${e.message.split("\n")[0]})`));
    await posee(page);
    if (await page.isVisible("#geste-ok")) { await page.click("#boite .actions button.secondaire").catch(() => page.keyboard.press("Escape")); continue; }
    const faits = appels.slice(avant).filter((r) => r !== "routes" && r !== "liste");
    if (faits.length !== 1 || faits[0] !== route) {
      fautes.push(`${place} › « ${libelle} » : un clic qui lit appelle ${faits.join(", ") || "rien"} au lieu de ${route} seule`);
    }
    // La porte rangée sous « Avancé ▾ » : on rouvre la liste.
    if (!(await porte.isVisible())) { const g = page.locator(".sous-onglets-avance:visible .avance-ouvrir").first(); if (await g.count()) await g.click(); }
    await porte.click({ timeout: 2000 }).catch(() => {});
    await posee(page);
  }
}

/** Le bouton d'une route `auto` sous « Avancé » de sa place : on ouvre « Avancé », il doit s'y voir et se cliquer. */
async function bouton(page, f, fautes, vues) {
  const tiroir = page.locator(`details.avance-auto:has([data-auto="${f.ecran}"])`).first();
  if (!(await tiroir.isVisible())) return;
  if (!(await tiroir.evaluate((d) => d.open))) await tiroir.locator("summary").click();
  const b = tiroir.getByRole("button", { name: f.bouton, exact: true });
  await b.waitFor({ state: "visible", timeout: 2000 }).catch(() => {});
  if (!(await b.count())) return;
  vues.add(f.nom);
  await b.click({ trial: true, timeout: 3000 }).catch((e) => fautes.push(`${f.nom} : « ${f.bouton} » ne se clique pas (${e.message.split("\n")[0]})`));
}

principal().catch((e) => { process.stderr.write(String(e && e.stack || e) + "\n"); process.exit(1); });
