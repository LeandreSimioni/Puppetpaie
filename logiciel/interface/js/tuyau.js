/* L'interface : elle affiche et elle demande, elle ne calcule jamais.
 *
 * Tout chiffre visible ici vient du moteur, par /api. Pas un brut, pas un
 * net, pas un plafond n'est recalcule en JavaScript -- c'est la meme regle
 * que pour Claude : le calcul est du code Rust teste et cale au centime,
 * et deux calculateurs, c'est deux resultats le jour ou l'un derive.
 *
 * Un refus du moteur arrive avec sa `classe` : c'est sur elle qu'on branche,
 * jamais sur le texte de sa phrase.
 */
"use strict";

const JETON = document.body.dataset.jeton;
let ETAT = null;            // configuration + historique, rafraichis a la demande

/* ------------------------------------------------------------- le tuyau */

/* « Failed to fetch » : le serveur ne répond plus.
 *
 * Le message du navigateur n'apprend rien : une fiche en cours d'édition n'a pas été enregistrée, sans qu'on sache
 * pourquoi. La page survit à son serveur : elle a l'air de marcher, les
 * champs se remplissent, et seul l'enregistrement échoue.
 *
 * On le dit donc en toutes lettres, et on le dit de façon PERSISTANTE : un
 * message qui s'efface au bout de six secondes n'aide pas quelqu'un qui
 * était en train de taper. */
let SERVEUR_PERDU = false;
/* Ce que la page dit quand le moteur ne répond plus : la fenêtre le pose dans la page qu'elle sert (`{{PHRASES}}`). */
const PHRASES_FENETRE = JSON.parse(document.getElementById("phrases-fenetre").textContent);

/* PuppetPaie répond-il encore ? `serveurRepond`, la seule vérification de toutes les pages, est dans la cale que la
 * fenêtre pose avant ce script (`CALE`, `moteur/src/interface/mod.rs`). */

function serveurPerdu() {
  if (SERVEUR_PERDU) return;
  SERVEUR_PERDU = true;
  const zone = document.getElementById("veille");
  zone.hidden = false;
  zone.classList.add("souci");
  document.getElementById("veille-texte").innerHTML = `<b>${echapper(PHRASES_FENETRE.perdu)}</b>`;
  document.getElementById("veille-maintenant").hidden = true;
}

/* L'ÉCRAN D'UN MOIS SE LIT D'UN COUP : juste de la
 * lecture. Les lectures d'un mois (la saisie, les
 * contrats en cours, les états, les embauches, les fins, les imprévus,
 * l'aperçu) ne partent pas une à une au moteur : une
 * seule demande `mois` les rend toutes, gardées en mémoire
 * par la fenêtre elle-même, sans calcul. Le calcul s'est fait avant, quand
 * quelque chose a changé. Chaque lecture garde sa forme (résultat ou refus) :
 * les fonctions qui dessinent n'ont pas changé. Les routes que la demande `mois` sert sont celles qu'elle rend (les
 * clés de `lectures`), retenues à chaque lecture.
 *
 * Une route qui a pu changer la compagnie le dit dans sa réponse (`relire`) : ce qui a été lu part
 * alors — on n'affiche jamais un état qu'on aurait pu changer soi-même. */
const LECTURES_DU_MOIS = new Set();
function retenirLesLectures(lectures) { Object.keys(lectures).forEach((k) => LECTURES_DU_MOIS.add(k)); }
/* LE PLAN DES ROUTES (`plan-des-routes`), lu au démarrage : où chaque route se voit, son acte (`lit`, `ecrit`,
 * `engage`) et ce qui est « avancé ». La fiche entière d'une route (sa charge, son exemple), la même que
 * `moteur routes NOM --json`, s'y ajoute quand un geste l'appelle (`lireLesFiches`). */
let CATALOGUE = {};
/** LES PORTES DE LA PAGE : les routes qu'elle appelle d'elle-même, que `plan-des-routes` lui donne (`portes`). C'est
 *  la seule route qu'elle nomme ; toute autre lui vient d'une réponse. */
let PORTES = null;
const acteDe = (route) => CATALOGUE[route].acte;
/** LE GROUPE DES PORTES HORS DU CHEMIN SIMPLE, tel que `plan-des-routes` le rend (`reglages` : son nom, ses routes) : une
 *  porte de l'écran (`data-route`, la route qu'elle ouvre) que le groupe porte va dans sa liste, sous son nom, dans
 *  l'ordre de la barre. */
function rangerLAvance(reglages) {
  document.querySelectorAll("[data-route]").forEach((porte) => {
    const groupe = porte.parentElement && porte.parentElement.querySelector(":scope > .sous-onglets-avance");
    if (!groupe || !reglages.routes.includes(porte.dataset.route)) return;
    porte.setAttribute("role", "menuitem");
    groupe.querySelector(":scope > .avance-liste").appendChild(porte);
    groupe.hidden = false;
  });
  document.querySelectorAll(".sous-onglets-avance").forEach((groupe) => {
    groupe.querySelector(":scope > .avance-ouvrir").textContent = `${reglages.nom} ▾`;
    new MutationObserver(() => montrerLaPorteAvancee(groupe))
      .observe(groupe.querySelector(":scope > .avance-liste"), { subtree: true, attributes: true, attributeFilter: ["class"] });
    montrerLaPorteAvancee(groupe);
  });
}
/** LA PORTE DU GROUPE QU'ON REGARDE se montre dans sa barre, juste avant le nom du groupe, sous le nom que la liste
 *  lui donne : c'est elle qui est soulignée. Aucune ouverte (on regarde une porte de la barre) : rien ne se montre. */
function montrerLaPorteAvancee(groupe) {
  const montree = groupe.parentElement.querySelector(":scope > .avance-montree");
  const ouverte = groupe.querySelector(":scope > .avance-liste > button.actif");
  montree.hidden = !ouverte;
  montree.textContent = ouverte ? ouverte.textContent : "";
}
/* La liste du groupe : son nom l'ouvre ou la ferme ; tout autre clic (une porte de la liste comprise) ou Échap la
 * ferme. */
function fermerLesListesAvancees(sauf) {
  document.querySelectorAll(".sous-onglets-avance").forEach((groupe) => {
    if (groupe === sauf) return;
    groupe.querySelector(":scope > .avance-liste").hidden = true;
    groupe.querySelector(":scope > .avance-ouvrir").setAttribute("aria-expanded", "false");
  });
}
document.addEventListener("click", (e) => {
  // La porte montrée dans la barre est la porte ouverte : la cliquer, c'est cliquer la porte.
  const montree = e.target instanceof Element && e.target.closest(".avance-montree");
  if (montree) {
    const ouverte = montree.parentElement.querySelector(":scope > .sous-onglets-avance > .avance-liste > button.actif");
    if (ouverte) ouverte.click();
  }
  const mot = e.target instanceof Element && e.target.closest(".sous-onglets-avance > .avance-ouvrir");
  if (mot) {
    const liste = mot.parentElement.querySelector(":scope > .avance-liste");
    liste.hidden = !liste.hidden;
    mot.setAttribute("aria-expanded", String(!liste.hidden));
  }
  fermerLesListesAvancees(mot ? mot.parentElement : null);
});
document.addEventListener("keydown", (e) => { if (e.key === "Escape") fermerLesListesAvancees(null); });
let LU = null;            // { mois, pieces, lectures } : la dernière lecture `mois`
let LU_EN_COURS = null;   // { mois, promesse } : celle qui est en route
let LU_GENERATION = 0;

/** Une réponse du moteur (l'enveloppe des routes) : son résultat, ou son refus levé, qu'on garde entier (`detail` : sa
 *  `classe`, sa `phrase`, ce qu'il porte `a_part`). */
function lireReponse(d) {
  if (!d) throw new Error(PHRASES_FENETRE.lecture_absente);
  if (!d.ok) throw erreurDuRefus(d.refus);
  return d.resultat;
}

/** UN REFUS QU'UNE RÉPONSE REND (`refus` : sa classe, sa phrase, ce qu'il dit à part), tel que la page le dit : une erreur
 *  qui le porte (`detail`). */
function erreurDuRefus(refus) {
  const e = new Error(refus.phrase); e.detail = refus; return e;
}

/** Tout ce que l'écran de `mois` lit, en une demande (partagée si elle est déjà en route) : ce qui est écrit, que
 *  chaque geste qui écrit a tenu à jour avant de rendre la main. */
function lireLeMois(mois) {
  if (LU && LU.mois === mois) return Promise.resolve(LU);
  if (LU_EN_COURS && LU_EN_COURS.mois === mois) return LU_EN_COURS.promesse;
  const generation = LU_GENERATION;
  const promesse = appelerMoteur(PORTES.mois, { mois }).then((r) => {
    const lu = { mois, pieces: r.pieces, lectures: r.lectures };
    retenirLesLectures(lu.lectures);
    if (generation === LU_GENERATION) LU = lu;
    if (LU_EN_COURS && LU_EN_COURS.promesse === promesse) LU_EN_COURS = null;
    return lu;
  }, (e) => {
    if (LU_EN_COURS && LU_EN_COURS.promesse === promesse) LU_EN_COURS = null;
    throw e;
  });
  LU_EN_COURS = { mois, promesse };
  return promesse;
}

function oublierLeMois() { LU = null; LU_EN_COURS = null; LU_GENERATION++; }

/** L'écran de `mois` arrivé avec l'ouverture (js/demarrage.js) : c'est la lecture `mois` que la page
 *  aurait faite. */
function poserLeMois(mois, ecran) {
  LU = { mois, pieces: ecran.pieces, lectures: ecran.lectures };
  retenirLesLectures(LU.lectures);
  LU_EN_COURS = null;
}

/** LA PIÈCE `sorte` DE L'ÉCRAN DE `mois`, lue par la route et la charge que la route `mois` lui donne (`pieces`) : sa
 *  réponse est dans la lecture du mois, sinon sa route la rend. */
/** La réponse de la pièce `sorte` dans la lecture d'un mois `lu` (`lireLeMois`), telle que la route `mois` l'a rendue ;
 *  rien quand elle n'y est pas. */
function lectureDeLaPiece(lu, sorte) {
  const p = lu.pieces.find((x) => x.piece === sorte);
  return p && lu.lectures[p.route];
}

async function lirePiece(mois, sorte) {
  const lu = await lireLeMois(mois);
  const p = lu.pieces.find((x) => x.piece === sorte);
  if (!p) throw new Error(`L'écran du mois n'a pas de pièce « ${sorte} ».`);
  return api(p.route, p.charge);
}

/** Le mois dont `route` est une lecture, ou `null` : `{mois}` pour une lecture du mois. */
function moisDeLaLecture(route, charge) {
  const cles = Object.keys(charge);
  if (LECTURES_DU_MOIS.has(route) && cles.length === 1 && cles[0] === "mois" && charge.mois) return charge.mois;
  return null;
}

async function api(route, charge = {}) {
  const mois = moisDeLaLecture(route, charge);
  if (mois) {
    const lu = await lireLeMois(mois);
    if (route in lu.lectures) return structuredClone(lireReponse(lu.lectures[route]));
  }
  // Un brouillon ne touche rien autour de lui : il n'attend pas le mois (`Acte::Brouillon`).
  const ecrit = ["ecrit", "engage"].includes(acteDe(route));
  if (ecrit) oublierLeMois();
  const r = await appelerMoteur(route, charge);
  // Une route qui avertit d'abord (la date d'un changement se demande) n'a rien écrit.
  if (ecrit && !(r && r.avertissement)) direEnregistreAuRetour(route);
  return r;
}

/* LES GESTES DE LA PAGE : un petit historique des actions sur la machine,
 * joint au signalement, les 3 minutes d'avant. La
 * page note ce qu'on y fait — un clic (sur quel bouton, lien, carte), un champ
 * modifié (son nom et ce qu'on y a mis), une boîte qui s'ouvre, ce que la
 * console dit d'une erreur — et le joint à sa prochaine demande au moteur
 * (l'en-tête `X-Gestes`). C'est le moteur qui le met en forme (`diagnostic.rs` :
 * rien qui désigne une personne ne passe) et qui le garde trois minutes, en
 * mémoire : ce fil part avec un retour et avec chaque incident. La page ne
 * garde que ce qui n'est pas encore parti. */
const GESTES = [];
let GESTES_PERDUS = 0;
let PAGE_DITE = false;
const GESTES_MAX = 80;

function noterGeste(g) {
  if (GESTES.length >= GESTES_MAX) { GESTES.shift(); GESTES_PERDUS += 1; }
  GESTES.push({ t: Date.now(), ...g });
}

/** Ce que la page dit d'elle-même, une fois : l'écran, l'échelle, la langue, le fuseau, le moteur de rendu (WebView2). */
function ditDeLaPage() {
  // `deviceMemory` et `hardwareConcurrency` n'existent pas dans tous les navigateurs : absents, ils ne partent pas.
  return {
    ecran: `${screen.width}×${screen.height}`, fenetre: `${innerWidth}×${innerHeight}`,
    echelle: window.devicePixelRatio, langue: navigator.language,
    langues: navigator.languages.join(" "), fuseau: Intl.DateTimeFormat().resolvedOptions().timeZone,
    decalage_minutes: -new Date().getTimezoneOffset(), agent: navigator.userAgent,
    memoire_go: navigator.deviceMemory, coeurs: navigator.hardwareConcurrency,
  };
}

/** L'en-tête qui emporte les gestes en attente (et les vide), ou `null`. */
function enteteGestes() {
  if (!GESTES.length && PAGE_DITE && !GESTES_PERDUS) return null;
  const lot = { gestes: GESTES.splice(0) };
  if (!PAGE_DITE) { lot.page = ditDeLaPage(); PAGE_DITE = true; }
  if (GESTES_PERDUS) { lot.perdus = GESTES_PERDUS; GESTES_PERDUS = 0; }
  return encodeURIComponent(sansJeton(JSON.stringify(lot)));
}

/** Ce sur quoi on a cliqué : la balise, l'identifiant, la classe, le texte lisible, l'écran ouvert. */
function cibleDuClic(el) {
  const c = el.closest("button, a, summary, label, select, input, textarea, [role=button], [data-vue], .carte, .choix, tr, li") || el;
  // Un élément SVG n'a ni `title` ni `innerText` : son `textContent`, que tout élément a.
  const texte = String(c.getAttribute("aria-label") || c.title || c.textContent).replace(/\s+/g, " ").trim();
  const etiquette = c.closest("label");
  return {
    balise: c.tagName.toLowerCase(), id: c.id, classe: String(c.className).split(/\s+/).slice(0, 2).join("."),
    texte: c.matches("input, textarea, select")
      ? (c.name || c.id || (etiquette ? etiquette.innerText.replace(/\s+/g, " ").trim() : "")).slice(0, 80) : texte.slice(0, 80),
  };
}

document.addEventListener("click", (e) => {
  if (!(e.target instanceof Element)) return;
  noterGeste({ quoi: "clic", cible: cibleDuClic(e.target), vue: ouDansLaPage() });
}, true);

document.addEventListener("change", (e) => {
  const el = e.target;
  if (!(el instanceof HTMLInputElement || el instanceof HTMLSelectElement || el instanceof HTMLTextAreaElement)) return;
  // Le nom du champ : la clé de fiche qu'il remplit (`data-cle` : `nir`, `adresse`… ; celle d'une case de route, sur son libellé), son `name`, son `id`, son libellé, sinon sa première classe (`e-spectacle`, `r-taux`).
  const nom = el.dataset.cle || el.closest(".case[data-cle]")?.dataset.cle || el.name || el.id || el.getAttribute("aria-label") || el.placeholder || el.className.split(/\s+/)[0];
  const type = el.type || el.tagName.toLowerCase();
  // Un mot de passe ne voyage jamais, même jusqu'au moteur : seulement qu'il a été tapé.
  if (type === "password") return noterGeste({ quoi: "champ", nom, type, secret: true });
  const valeur = type === "checkbox" || type === "radio" ? el.checked
    : type === "file" ? el.files.length : String(el.value).slice(0, 300);
  // Une case dit aussi ce qu'elle coche (sa `value` : un salarié, un jour) ; le moteur le met en forme.
  noterGeste({ quoi: "champ", nom, type, valeur, ...(type === "checkbox" || type === "radio" ? { de: String(el.value).slice(0, 80) } : {}) });
}, true);

// Une boîte qui s'ouvre (`ouvrirBoite`) : son titre.
let BOITE_DITE = "";
new MutationObserver(() => {
  const voile = document.getElementById("voile");
  if (!voile || voile.classList.contains("cachee")) { BOITE_DITE = ""; return; }
  const h = voile.querySelector("h3, h2");
  const titre = h ? h.textContent.trim().slice(0, 100) : "";
  if (titre && titre !== BOITE_DITE) { BOITE_DITE = titre; noterGeste({ quoi: "boite", titre }); }
}).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["class"] });

// Ce que la console dit d'une erreur ou d'un avertissement.
for (const niveau of ["error", "warn"]) {
  const avant = console[niveau].bind(console);
  console[niveau] = (...args) => {
    noterGeste({ quoi: "console", niveau, message: args.map((a) => (a instanceof Error ? `${a.name}: ${a.message}` : String(a))).join(" ").slice(0, 300) });
    avant(...args);
  };
}

async function appelerMoteur(route, charge = {}) {
  let r;
  try {
    const entetes = { "Content-Type": "application/json", "X-Jeton": JETON };
    const gestes = enteteGestes();
    if (gestes) entetes["X-Gestes"] = gestes;
    r = await fetch("/api/" + route + "?jeton=" + encodeURIComponent(JETON), {
      method: "POST",
      headers: entetes,
      body: JSON.stringify(charge),
    });
  } catch (e) {
    // `fetch` ne rejette que sur un échec réseau. Une demande sans réponse ne dit pas que PuppetPaie s'est arrêté (une
    // connexion du poste qui coupe emporte parfois celle-là seule) : on le lui demande, et seul un PuppetPaie qui ne
    // répond plus du tout se dit arrêté.
    if (!(await serveurRepond())) serveurPerdu();
    const perdu = new Error(window.phraseSansReponse(route));
    // Ce n'est pas un défaut de la page, et de toute façon le journal des
    // incidents vit derrière ce serveur-là : le rapport n'arriverait nulle
    // part. Voir `noterIncident`.
    perdu.reseau = true;
    throw perdu;
  }
  // UN CORPS QUI N'EST PAS DU JSON : un refus du serveur avant la
  // route (corps trop gros) le dit en JSON, mais une réponse vide
  // ou coupée ne doit pas lever une SyntaxError sans phrase.
  const texte = await r.text();
  let d;
  try { d = JSON.parse(texte); } catch (e) {
    const vide = new Error(`${PHRASES_FENETRE.illisible} (${r.status}, ${route})`);
    vide.detail = { phrase: vide.message };
    throw vide;
  }
  // Une route qui a pu écrire (toute route qui écrit, même refusée ; une lecture qui a rangé des retours) : ce qui a été
  // lu part.
  if (d.relire) oublierLeMois();
  // ET L'ÉTAT SE RELIT ICI, ET NULLE PART AILLEURS : après une route qui a écrit dans la compagnie, une fois. Pas après un
  // brouillon (la touche du piano ne touche rien autour d'elle), ni après une lecture. Le garde « chaque route se
  // clique » compte les appels de chaque clic.
  if (d.relire && route !== PORTES?.etat && !["brouillon", "note"].includes(acteDe(route)) && typeof relireEtatApresUneEcriture === "function") {
    await relireEtatApresUneEcriture();
  }
  if (!d.ok && d.refus.classe === "EnvoiDeDemo") montrerEnvoiRefuse(d.refus);
  // Les gestes que la réponse porte arrivent avec la fiche de leur route : leurs cases se dessinent depuis elle.
  if (d.ok && route !== PORTES?.routes) await lireLesFiches(routesDesGestes([d.resultat], []));
  // APRÈS UN GESTE RENDU QUI ÉCRIT OU ENGAGE, ICI ET NULLE PART AILLEURS : le mois affiché se relit, s'il est à l'écran
  // (`relireLeMoisAffiche`). Toute route passe par cette porte, qu'un bouton de la page, une carte ou une boîte l'appelle ;
  // le geste a déjà refait, dans sa marche, ce qui ne disait plus vrai : relire ne calcule rien. Pas après un brouillon,
  // ni après une lecture.
  if (d.ok && d.relire && ["ecrit", "engage"].includes(acteDe(route)) && typeof relireLeMoisAffiche === "function") await relireLeMoisAffiche();
  return lireReponse(d);
}

/* L'ENVOI REFUSÉ D'UNE FICTIVE AJOUTÉE : le moteur refuse tout
 * geste qui ferait partir quelque chose (demo::branchement) et rend sa
 * phrase, toujours la même, et sa boîte à part (`a_part` : son titre, le
 * bouton qui la ferme) ; la page la montre dans une seule boîte, au-dessus
 * de tout, quel que soit le geste. L'adresse de la phrase devient un lien
 * mailto:. Le geste qui l'a demandé reçoit aussi le refus (il rallume son
 * bouton) : sa ligne d'erreur ne répète pas la phrase (`dire`). */
let ENVOI_REFUSE_MONTRE = null;
function montrerEnvoiRefuse(refus) {
  ENVOI_REFUSE_MONTRE = refus.phrase;
  const voile = document.getElementById("voile-envoi-refuse");
  if (!voile) return;
  const texte = String(refus.phrase).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  document.getElementById("envoi-refuse-texte").innerHTML = texte.replace(/([\w.+-]+@[\w-]+(\.[\w-]+)+)/g,
    (a) => `<a href="mailto:${a}">${a}</a>`);
  document.getElementById("envoi-refuse-titre").textContent = refus.a_part.titre;
  document.getElementById("envoi-refuse-ok").textContent = refus.a_part.fermer;
  voile.classList.remove("cachee");
  const fermer = () => { voile.classList.add("cachee"); voile.onclick = null; };
  document.getElementById("envoi-refuse-ok").onclick = fermer;
  voile.onclick = (e) => { if (e.target === voile) fermer(); };
  setTimeout(() => document.getElementById("envoi-refuse-ok").focus(), 30);
}

/* ------------------------------ ce qui casse ICI, et qui mourait en silence
 *
 * Cinq mille lignes de JavaScript dont les exceptions s'imprimaient dans la
 * console du navigateur — que personne n'ouvre, et surtout pas une compagnie
 * à trois cents kilomètres. Le moteur, lui, note tout ce qui casse chez lui ; la page était le dernier endroit d'où une erreur
 * pouvait disparaître sans laisser de trace.
 *
 * Elle poste donc ce qui casse à `/api/incident-navigateur`, et c'est
 * `incidents.depuis_navigateur` qui décide de la nature, regroupe et
 * caviarde. La page n'écrit pas le journal : elle le nourrit.
 *
 * DEUX GUETTEURS, PARCE QU'IL EN FAUT DEUX. `window.onerror` ne voit pas le
 * rejet d'une promesse, et cette page est asynchrone de bout en bout : un
 * `await` qui lève dans un gestionnaire de bouton non attendu ne passe QUE
 * par `unhandledrejection`.
 *
 * TROIS CHOSES NE REMONTENT PAS, et chacune pour sa raison :
 *   - une erreur métier venue de `/api` (elle porte `detail`) — le serveur
 *     l'a déjà notée, du côté où elle est née ; la reposter la compterait
 *     deux fois ;
 *   - le serveur parti (`reseau`) — ce n'est pas un défaut, et le journal
 *     vit derrière ce serveur-là ;
 *   - le même défaut deux fois, et au-delà de vingt en tout : une boucle qui
 *     lève à chaque image remplirait le journal d'une seule erreur. */
const INCIDENTS_VUS = new Set();
let INCIDENTS_POSTES = 0;
const INCIDENTS_MAX = 20;

/* Le jeton ouvre le serveur local : il ne voyage pas, même dans une pile
 * d'appels qui cite l'adresse d'un `fetch`. Le moteur le caviarde aussi —
 * deux serrures, comme pour le NIR. */
const sansJeton = (t) => t.replace(/jeton=[^&\s"']+/gi, "jeton=[retiré]");

/** L'onglet ouvert : ce que l'utilisatrice était en train de faire. */
function ouDansLaPage() {
  const b = document.querySelector(".onglets button.actif");
  return b.dataset.vue;
}

function noterIncident(rapport) {
  if (INCIDENTS_POSTES >= INCIDENTS_MAX) return;
  // Le message entre dans la clé, et pas seulement l'endroit : un rejet
  // de promesse n'a ni fichier ni ligne, et deux défauts différents s'y
  // confondraient. Le regroupement, lui, se fait à la lecture du journal.
  const cle = [rapport.genre, rapport.fichier, rapport.ligne, rapport.message.slice(0, 80)].join("|");
  if (INCIDENTS_VUS.has(cle)) return;
  INCIDENTS_VUS.add(cle);
  INCIDENTS_POSTES += 1;
  // `fetch` nu, et non `api()` : `api()` lève, et une exception levée
  // depuis le guetteur d'exceptions rentrerait dans sa propre bouche.
  // Un fichier, une ligne, une pile que la page ne sait pas restent absents.
  fetch("/api/incident-navigateur?jeton=" + encodeURIComponent(JETON), {
    method: "POST",
    headers: (() => { const h = { "Content-Type": "application/json", "X-Jeton": JETON }; const g = enteteGestes(); if (g) h["X-Gestes"] = g; return h; })(),
    body: JSON.stringify({
      genre: rapport.genre,
      message: sansJeton(rapport.message),
      fichier: rapport.fichier,
      ligne: rapport.ligne,
      colonne: rapport.colonne,
      pile: typeof rapport.pile === "string" ? sansJeton(rapport.pile) : undefined,
      canal: rapport.canal,
      ou_dans_la_page: ouDansLaPage(),
    }),
  // Le rapport ne part pas : le serveur est parti, et la page le dit.
  }).catch(() => serveurRepond().then((oui) => { if (!oui) serveurPerdu(); }));
}

/** Ce qu'on ne remonte pas : voir l'en-tête. */
function incidentAIgnorer(e) {
  return !!(e && (e.detail || e.reseau));
}

window.addEventListener("error", (ev) => {
  // Une ressource qui ne se charge pas (image, feuille de style) déclenche
  // le même événement, sans `error` : ce n'est pas une exception, et
  // `ev.target` est l'élément fautif.
  if (!ev.error && ev.target && ev.target !== window) {
    return noterIncident({
      genre: "RessourceAbsente",
      message: String(ev.target.tagName || "?"),
      fichier: ev.target.src || ev.target.href,
      canal: "ressource",
    });
  }
  if (incidentAIgnorer(ev.error)) return;
  noterIncident({
    genre: (ev.error && ev.error.name) || "Erreur",
    message: ev.message || String(ev.error),
    fichier: ev.filename, ligne: ev.lineno, colonne: ev.colno,
    pile: ev.error && ev.error.stack, canal: "erreur",
  });
// `true` — la PHASE DE CAPTURE. Une ressource qui ne se charge pas émet un
// événement qui NE REMONTE PAS : sans capture, `window` ne le voit jamais.
}, true);

/* D'OÙ VIENT UN REJET. L'événement d'une promesse rejetée ne dit
 * ni fichier ni ligne ; une Error, si : le premier script que cite sa pile,
 * là où elle a été levée. Chromium (WebView2) écrit « at f (http://hôte/js/
 * x.js?v=…:12:5) », WebKit « f@http://hôte/js/x.js?v=…:12:5 ». La requête
 * reste derrière (le moteur la coupe aussi, `fichier_court`). Sans pile
 * lisible, rien : le moteur écrit alors « interface ». */
function sourceDeLaPile(pile) {
  const m = typeof pile === "string" && pile.match(/(https?:\/\/[^\s()]+?\.js)(?:\?[^\s():]*)?:(\d+):(\d+)/);
  return m ? { fichier: m[1], ligne: +m[2], colonne: +m[3] } : {};
}

window.addEventListener("unhandledrejection", (ev) => {
  const r = ev.reason;
  if (incidentAIgnorer(r)) return;
  // Une promesse peut être rejetée avec n'importe quoi — une chaîne, un
  // objet. Seule une vraie Error porte une pile et un nom.
  const estErreur = r instanceof Error;
  noterIncident({
    genre: estErreur ? (r.name || "Erreur") : "RejetNonRattrape",
    message: estErreur ? r.message : String(r),
    ...(estErreur ? sourceDeLaPile(r.stack) : {}),
    pile: estErreur ? r.stack : undefined, canal: "promesse",
  });
});

/** LES GESTES DE LA FENÊTRE : ouvrir, la veille. Ce ne sont pas des routes du moteur mais l'outil qui
 *  regarde (`interface/poste.rs`, servi par la fenêtre : `window.pywebview.api`) ; une route rend le chemin, la fenêtre
 *  l'ouvre. Rend la réponse de la fenêtre, ou lève son refus. */
async function fenetre(geste, ...args) {
  const f = window.pywebview && window.pywebview.api;
  if (!f || !f[geste]) throw new Error("geste inconnu — " + geste);
  const r = await f[geste](...args);
  if (!r || !r.ok) throw new Error((r && r.refus && r.refus.phrase) || "Refusé.");
  return r;
}

/** Ouvre dans l'explorateur ce qu'une route a rendu (un chemin), et dit lequel : l'explorateur peut s'ouvrir derrière la
 *  fenêtre. `quoi` : ce que le message dit d'abord. `creer` : un dossier de la compagnie qui manque se crée. */
async function ouvrirEtDire(chemin, quoi = "", creer = false) {
  try {
    const r = await fenetre("ouvrir", chemin, creer);
    dire([quoi, r.phrase].filter(Boolean).join(" "), quoi ? "envoye" : undefined);
  } catch (e) { dire(e, "erreur"); }
}

/** `type` : "erreur" (en rouge, un refus du moteur), "envoye" (ce qui est parti : en vert, coché), rien pour une simple
 *  nouvelle ; ou la couleur que le moteur donne au message (`couleur` : vert, bleu, orange, rouge, gris). */
const TON_DE_COULEUR = { vert: "envoye", bleu: "faire", orange: "alerte", rouge: "erreur", gris: "" };
function dire(quoi, type) {
  const ton = type in TON_DE_COULEUR ? TON_DE_COULEUR[type] : type;
  // `quoi` : une phrase, ou le refus d'une route (`refusDe`), dessiné avec sa case à remplir (`htmlDuRefus`).
  const unRefus = quoi !== null && typeof quoi === "object";
  const texte = unRefus ? refusDe(quoi).phrase : quoi;
  // Le refus d'un envoi d'une fictive ajoutée est déjà dans sa boîte (`montrerEnvoiRefuse`).
  if (ton === "erreur" && ENVOI_REFUSE_MONTRE !== null && texte === ENVOI_REFUSE_MONTRE) return;
  const el = document.getElementById("message");
  if (unRefus) el.innerHTML = htmlDuRefus(quoi);
  else el.innerHTML = enPhrase(texte);
  poserLeMessage(el, ton);
}

/** DIRE DES AVIS (`AvisVu`, ou une phrase seule) sur la même ligne que `dire`, séparés par « · » : chacun sa phrase, et
 *  son lien à part quand le moteur en rend un, qui s'ouvre à côté. */
function direLesAvis(avis, type) {
  const ton = type in TON_DE_COULEUR ? TON_DE_COULEUR[type] : type;
  const el = document.getElementById("message");
  el.innerHTML = avis.map((a) => typeof a === "string" ? enPhrase(a) : avisAvecLien(a)).join("  ·  ");
  poserLeMessage(el, ton);
}

/** La ligne du message, de son ton, qui se cache d'elle-même. */
function poserLeMessage(el, ton) {
  el.className = "message" + (ton ? " " + ton : "");
  clearTimeout(dire._t);
  dire._t = setTimeout(() => el.classList.add("cachee"), 6000);
}

/* UN SUIVI QUI TOURNE (le bilan d'un test, l'écoute d'un dépôt, la veille) redemande à chaque tour : un refus se dit
 * une fois, et un même refus déjà montré ne se remontre pas tant qu'il n'a pas changé. Chaque suivi a son nom ; un tour
 * qui passe (`suiviRepris`) l'oublie, et le prochain refus se dit de nouveau. */
const REFUS_DES_SUIVIS = new Map();
function direLeRefusDuSuivi(suivi, e) {
  const message = refusDe(e).phrase;
  if (REFUS_DES_SUIVIS.get(suivi) === message) return;
  REFUS_DES_SUIVIS.set(suivi, message);
  dire(e, "erreur");
}
function suiviRepris(suivi) { REFUS_DES_SUIVIS.delete(suivi); }

/* L'échappement, le bouton d'un acte en cours, la pastille d'un état et l'encart : `js/montrer.js`, que l'accueil prend
 * aussi. */

/* L'aide d'une case, telle que le moteur la dit (`aides` de la route `etat`), échappée pour un attribut. */

/* UN AVIS DE LA PAIE que le moteur rend (`AvisVu` : `texte`, et `lire` à part) : la phrase, puis ses textes à lire
 * (`textesALire`, `js/montrer.js`). */
const avisAvecLien = (a) => `${enPhrase(a.texte)}${a.lire ? ` ${textesALire(a.lire)}` : ""}`;

/* ------------------------------------------------------------ navigation */
document.querySelectorAll(".onglets button").forEach((b) => {
  b.onclick = async (ev) => {
    // Quitter un écran en cours de saisie sans rien dire, c'est perdre ce qui vient d'être tapé : la boîte ne s'ouvre
    // que si quelque chose a changé (`quitterLEcran`).
    // La Configuration s'ouvre toujours sur l'Employeur. Cachée, elle y revient tout de suite : un geste qui l'ouvre sur
    // un autre sous-onglet le clique juste après, et c'est lui qui reste. Regardée, elle n'y revient qu'une fois l'écran
    // quitté.
    const configuration = b.dataset.vue === "configuration";
    const configurationCachee = document.getElementById("vue-configuration").classList.contains("cachee");
    if (configuration && configurationCachee) revenirALEmployeur();
    if (!(await quitterLEcran())) return;
    // Un onglet cliqué à la main (`isTrusted` : un clic du logiciel n'en est pas un) : il n'y a plus où revenir.
    if (ev.isTrusted) lacherLeRetour();
    if (configuration && !configurationCachee) revenirALEmployeur();
    document.querySelectorAll(".onglets button").forEach((x) => x.classList.remove("actif"));
    b.classList.add("actif");
    document.querySelectorAll(".vue").forEach((v) => v.classList.add("cachee"));
    document.getElementById("vue-" + b.dataset.vue).classList.remove("cachee");
    if (b.dataset.vue === "historique") dessinerHistorique();
    if (b.dataset.vue === "configuration") dessinerConfig();
    if (b.dataset.vue === "exports") dessinerExports();
    if (b.dataset.vue === "paie") {
      dessinerConseils();
      // REVENIR SUR PAIE REPREND CE QUI N'A PAS PU S'ÉCRIRE : une saisie
      // que le moteur a refusée faute d'une fiche (le taux AT/MP, l'effectif…)
      // restait à l'écran, « PAS enregistré », jusqu'à une frappe. La fiche
      // vient peut-être d'être corrigée : on la redonne au moteur tout de
      // suite ; c'est lui qui dit si elle passe. Rien d'autre à écrire : on
      // relit seulement ce que le moteur dit du mois.
      if (MOIS_AFFICHE) {
        // La convention ou l'annexe ont pu changer dans Configuration : une carte qui se redessine redemande sa bulle.
        oublierLesBulles();
        const enAttente = !toutEstEcrit();
        if (enAttente) await enregistrerSaisie();
        else await rafraichirActions();
      }
    }
  };
});

