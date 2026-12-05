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
let SAISIE = null;          // le mois en cours d'edition
let MINUTEUR = null;        // anti-rebond de l'apercu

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
 * Une route qui écrit le dit dans sa réponse (`ecrit`) : ce qui a été lu part
 * alors — on n'affiche jamais un état qu'on aurait pu changer soi-même. */
const LECTURES_DU_MOIS = new Set();
function retenirLesLectures(lectures) { Object.keys(lectures).forEach((k) => LECTURES_DU_MOIS.add(k)); }
/* LE CATALOGUE DES ROUTES (`routes`), lu au démarrage : la fiche de chaque route, son acte (`lit`, `ecrit`, `engage`) et ce
 * qui est « avancé ». Le même que `moteur routes --json`. */
let CATALOGUE = {};
const acteDe = (route) => CATALOGUE[route].acte;
/** « AVANCÉ » EST LE MÊME POUR LES DEUX ACTEURS : une porte de l'écran (`data-route`, la route qu'elle ouvre) dont la fiche
 *  est marquée avancée va dans la liste « Avancé ▾ » de sa barre, dans l'ordre de la barre. */
function rangerLAvance() {
  document.querySelectorAll("[data-route]").forEach((porte) => {
    const groupe = porte.parentElement && porte.parentElement.querySelector(":scope > .sous-onglets-avance");
    if (!groupe || !CATALOGUE[porte.dataset.route].avance) return;
    porte.setAttribute("role", "menuitem");
    groupe.querySelector(":scope > .avance-liste").appendChild(porte);
    groupe.hidden = false;
  });
  document.querySelectorAll(".sous-onglets-avance").forEach((groupe) => {
    new MutationObserver(() => montrerLaPorteAvancee(groupe))
      .observe(groupe.querySelector(":scope > .avance-liste"), { subtree: true, attributes: true, attributeFilter: ["class"] });
    montrerLaPorteAvancee(groupe);
  });
}
/** LA PORTE DE « AVANCÉ ▾ » QU'ON REGARDE se montre dans sa barre, juste avant « Avancé ▾ », sous le nom que la liste
 *  lui donne : c'est elle qui est soulignée. Aucune ouverte (on regarde une porte de la barre) : rien ne se montre. */
function montrerLaPorteAvancee(groupe) {
  const montree = groupe.parentElement.querySelector(":scope > .avance-montree");
  const ouverte = groupe.querySelector(":scope > .avance-liste > button.actif");
  montree.hidden = !ouverte;
  montree.textContent = ouverte ? ouverte.textContent : "";
}
/* La liste « Avancé ▾ » : son mot l'ouvre ou la ferme ; tout autre clic (une porte de la liste comprise) ou Échap la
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
let LU = null;            // { mois, lectures, perime } : la dernière lecture `mois`
let LU_EN_COURS = null;   // { mois, promesse, perimeAdmis } : celle qui est en route
let LU_GENERATION = 0;

/** Une réponse du moteur (l'enveloppe des routes) : son résultat, ou son refus levé, qu'on garde entier (`detail` : sa
 *  `classe`, sa `phrase`, ce qu'il porte `a_part`). */
function lireReponse(d) {
  if (!d) throw new Error(PHRASES_FENETRE.lecture_absente);
  if (!d.ok) {
    const e = new Error(d.refus.phrase); e.detail = d.refus; throw e;
  }
  return d.resultat;
}

/** LE REFUS D'UNE ROUTE (`refus` de sa réponse, ou l'erreur que `lireReponse` lève, qui le porte en `detail`), tel que
 *  tout endroit qui le montre le dessine : sa phrase, puis la case à remplir qu'il porte (`a_part.remplir`), s'il en
 *  porte une (`htmlDeLaCaseARemplir`). Une erreur qui n'est pas un refus de route : sa phrase seule. */
function refusDe(e) {
  if (e instanceof Error) return e.detail && typeof e.detail === "object" ? { ...e.detail, phrase: e.message } : { phrase: e.message };
  return e;
}
function htmlDuRefus(e) {
  const r = refusDe(e);
  return echapper(r.phrase) + htmlDeLaCaseARemplir(r.a_part ? r.a_part.remplir : null);
}

/** LA CASE À REMPLIR qu'un manque nomme (`remplir`, du moteur : où elle vit, sa case, l'endroit en mots et le libellé du
 *  lien) : l'endroit, puis le lien qui ouvre la fiche ou la page sur la case (`allerAuManque`, `js/rappels.js`). Sous la
 *  phrase d'un refus (`dire`) comme sous « À compléter » sur la carte. */
function htmlDeLaCaseARemplir(r) {
  if (!r) return "";
  const cle = r.ou.cle ? ` data-manque-fiche="${echapper(r.ou.fiche)}" data-manque-cle="${echapper(r.ou.cle)}"` : "";
  const champ = r.case ? ` data-manque-champ="${echapper(r.case)}"` : "";
  const partie = r.dans ? ` data-manque-partie="${echapper(r.dans)}"` : "";
  return `<div class="discret">${echapper(r.endroit)} <button type="button" class="lien"${champ}${partie}
    data-manque-onglet="${echapper(r.ou.fiche)}"${cle}>${echapper(r.aller)}</button></div>`;
}

/** Tout ce que l'écran de `mois` lit, en une demande (partagée si elle est déjà en route).
 *  `perimeAdmis` (le changement de mois) : le dernier état connu, même périmé — il arrive tout de suite,
 *  marqué `perime`, et `verifierLeMois` le remplace par l'état frais. Sans lui (une relecture après une écriture) :
 *  l'état frais seulement. */
function lireLeMois(mois, perimeAdmis = false) {
  if (LU && LU.mois === mois) return Promise.resolve(LU);
  if (LU_EN_COURS && LU_EN_COURS.mois === mois && (perimeAdmis || !LU_EN_COURS.perimeAdmis)) return LU_EN_COURS.promesse;
  const generation = LU_GENERATION;
  const promesse = appelerMoteur("mois", perimeAdmis ? { mois } : { mois, attendre: true }).then((r) => {
    const lu = { mois, lectures: r.lectures, perime: r.perime };
    retenirLesLectures(lu.lectures);
    if (generation === LU_GENERATION) LU = lu;
    if (LU_EN_COURS && LU_EN_COURS.promesse === promesse) LU_EN_COURS = null;
    return lu;
  }, (e) => {
    if (LU_EN_COURS && LU_EN_COURS.promesse === promesse) LU_EN_COURS = null;
    throw e;
  });
  LU_EN_COURS = { mois, promesse, perimeAdmis };
  return promesse;
}

function oublierLeMois() { LU = null; LU_EN_COURS = null; LU_GENERATION++; }

/** L'écran de `mois` arrivé avec l'ouverture (js/demarrage.js) : c'est la lecture `mois` que la page
 *  aurait faite, servie de même (dernier état connu, `perime` s'il l'est). */
function poserLeMois(mois, ecran) {
  LU = { mois, lectures: ecran.lectures, perime: ecran.perime };
  retenirLesLectures(LU.lectures);
  LU_EN_COURS = null;
}

/* L'ÉTAT AFFICHÉ SE VÉRIFIE DERRIÈRE : changer de mois est
 * instantané. Un mois s'affiche avec
 * son dernier état connu, même périmé ; le moteur le refait en fond, et
 * `verifierLeMois` attend l'état frais (`attendre`) pour repeindre l'écran,
 * s'il a changé, sans toucher à une saisie en cours (`repeindreLeMois`). Tant
 * que ce n'est pas fait, la case du mois dit « mise à jour… », et les gestes
 * qui écrivent ou engagent (l'acte de leur fiche, `CATALOGUE`) attendent : on ne valide, ne fabrique,
 * ne dépose ni n'envoie sur un écran que le moteur n'a pas confirmé. */
let VERIF = null;         // { mois, promesse } : la vérification en route

function marquerMiseAJour(oui) {
  const el = document.getElementById("mois-maj");
  if (el) el.hidden = !oui;
}

/** L'état frais de `mois`, puis l'écran repeint s'il a changé. `peint` : la fin de la peinture en cours (on ne repeint
 *  pas par-dessus un écran qui se dessine). Rend une promesse qui ne lève jamais. */
function verifierLeMois(mois, peint) {
  marquerMiseAJour(true);
  const generation = LU_GENERATION;
  const promesse = appelerMoteur("mois", { mois, attendre: true }).then(async (r) => {
    await peint;
    // Le mois a été quitté, une écriture de la page l'a relu depuis, ou une vérification plus récente est partie (après
    // une écriture) : rien à repeindre ici.
    if (generation !== LU_GENERATION || MOIS_AFFICHE !== mois || DEMANDE_MOIS !== mois) return;
    if (!VERIF || VERIF.promesse !== promesse) return;
    const ancien = LU && LU.mois === mois ? LU : null;
    const frais = { mois, lectures: r.lectures, perime: false };
    retenirLesLectures(frais.lectures);
    LU = frais;
    if (ancien) await repeindreLeMois(mois, ancien, frais);
  }).catch((e) => {
    if (MOIS_AFFICHE === mois) dire(e, "erreur");
  }).finally(() => {
    if (VERIF && VERIF.promesse === promesse) { VERIF = null; marquerMiseAJour(false); }
  });
  VERIF = { mois, promesse };
  return promesse;
}

/** Le mois affiché est confirmé : plus rien à attendre (on a changé de mois vers un état juste). */
function moisConfirme(mois) {
  if (VERIF && VERIF.mois !== mois) { VERIF = null; marquerMiseAJour(false); }
}

/** Ce qu'un geste qui engage attend : la vérification du mois affiché, s'il y en a une en route. */
function attendreLeMoisFrais() { return VERIF ? VERIF.promesse : Promise.resolve(); }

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
  if (acteDe(route) && acteDe(route) !== "lit") { await attendreLeMoisFrais(); oublierLeMois(); }
  return appelerMoteur(route, charge);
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
    // `fetch` ne rejette que sur un échec réseau — le serveur est parti.
    serveurPerdu();
    const perdu = new Error(PHRASES_FENETRE.perdu_court);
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
  if (d.ecrit) oublierLeMois();
  if (!d.ok && d.refus.classe === "EnvoiBride") montrerEnvoiRefuse(d.refus);
  // Une valeur d'une fiche à saisir de nouveau : la route refuse et renvoie à la demande, que la page montre (js/demarrage.js).
  if (!d.ok && d.refus.classe === "ValeurARedire") montrerLaDemande();
  return lireReponse(d);
}

/* L'ENVOI REFUSÉ D'UNE FICTIVE AJOUTÉE : le moteur refuse tout
 * geste qui ferait partir quelque chose (bridage::refus_d_envoi) et rend sa
 * phrase, toujours la même ; la page la montre dans une seule boîte, au-dessus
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
    (a) => `<a href="mailto:${a}">${a}</a>`) + htmlDeLaCaseARemplir(refus.a_part ? refus.a_part.remplir : null);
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
  }).catch(() => serveurPerdu());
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
 *  nouvelle ; ou la couleur que le moteur donne au message (`couleur` : vert, orange, rouge, gris). */
const TON_DE_COULEUR = { vert: "envoye", orange: "alerte", rouge: "erreur", gris: "" };
function dire(quoi, type) {
  const ton = type in TON_DE_COULEUR ? TON_DE_COULEUR[type] : type;
  // `quoi` : une phrase, ou le refus d'une route (`refusDe`), dessiné avec sa case à remplir (`htmlDuRefus`).
  const unRefus = quoi !== null && typeof quoi === "object";
  const texte = unRefus ? refusDe(quoi).phrase : quoi;
  // Le refus d'un envoi d'une fictive ajoutée est déjà dans sa boîte (`montrerEnvoiRefuse`).
  if (ton === "erreur" && ENVOI_REFUSE_MONTRE !== null && texte === ENVOI_REFUSE_MONTRE) return;
  const el = document.getElementById("message");
  if (unRefus) el.innerHTML = htmlDuRefus(quoi);
  else el.textContent = texte;
  poserLeMessage(el, ton);
}

/** DIRE DES AVIS (`AvisVu`, ou une phrase seule) sur la même ligne que `dire`, séparés par « · » : chacun sa phrase, et
 *  son lien à part quand le moteur en rend un, qui s'ouvre à côté. */
function direLesAvis(avis, type) {
  const ton = type in TON_DE_COULEUR ? TON_DE_COULEUR[type] : type;
  const el = document.getElementById("message");
  el.innerHTML = avis.map((a) => typeof a === "string" ? echapper(a) : avisAvecLien(a)).join("  ·  ");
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
const aideDe = (k) => echapper(ETAT.aides[k]);

/* UN AVIS DE LA PAIE que le moteur rend (`AvisVu` : `texte`, et `lire` à part) : la phrase, puis ses textes à lire
 * (`textesALire`, `js/montrer.js`). */
const avisAvecLien = (a) => `${echapper(a.texte)}${a.lire ? ` ${textesALire(a.lire)}` : ""}`;

/* ------------------------------------------------------------ navigation */
document.querySelectorAll(".onglets button").forEach((b) => {
  b.onclick = async () => {
    // Quitter un écran en cours de saisie sans rien dire, c'est perdre ce qui vient d'être tapé : la boîte ne s'ouvre
    // que si quelque chose a changé (`quitterLEcran`).
    // La Configuration s'ouvre toujours sur l'Employeur. Cachée, elle y revient tout de suite : un geste qui l'ouvre sur
    // un autre sous-onglet le clique juste après, et c'est lui qui reste. Regardée, elle n'y revient qu'une fois l'écran
    // quitté.
    const configuration = b.dataset.vue === "configuration";
    const configurationCachee = document.getElementById("vue-configuration").classList.contains("cachee");
    if (configuration && configurationCachee) revenirALEmployeur();
    if (!(await quitterLEcran())) return;
    if (configuration && !configurationCachee) revenirALEmployeur();
    document.querySelectorAll(".onglets button").forEach((x) => x.classList.remove("actif"));
    b.classList.add("actif");
    document.querySelectorAll(".vue").forEach((v) => v.classList.add("cachee"));
    document.getElementById("vue-" + b.dataset.vue).classList.remove("cachee");
    if (b.dataset.vue === "historique") { dessinerHistorique(); rafraichirHistorique(); }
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
        if (enAttente) await enregistrerSaisie(true);
        else await rafraichirActions();
      }
    }
  };
});

