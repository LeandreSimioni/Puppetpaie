/* Le mois : le choisir, le lire, ses cartes (`js/carte.js`), ce que l'aperçu en dit, ses engagements importés. */
"use strict";

/* UNE ERREUR DU MOTEUR, LISIBLE : la première ligne du message dit quoi faire ; le reste — la règle, la commande — se
 * déplie si on le veut. */
function erreurEnClair(e) {
  const lignes = String(e.message || e).split("\n").map((l) => l.trim()).filter(Boolean);
  const tete = lignes.shift() || "Erreur";
  // Le refus d'une route (`refusDe`) dit dessous la case à remplir qu'il porte.
  const refus = e !== null && typeof e === "object" ? refusDe(e) : null;
  return `${enPhrase(tete)}${lignes.length ? `<details class="discret"><summary>${echapper(motDe("en_savoir_plus"))}</summary>
    ${lignes.map((l) => `<div>${enPhrase(l)}</div>`).join("")}</details>` : ""}${
    htmlDeLaCaseARemplir(refus && refus.a_part ? refus.a_part.remplir : null)}${
    htmlDeLaDemande(refus && refus.a_part ? refus.a_part.redire : null)}${
    htmlDuRelire(refus && refus.a_part ? refus.a_part.relire : null)}`;
}

/** Un net payé : vide tant que le prélèvement à la source ne l'est pas (la paie n'est pas encore validée). */
function netPaye(v) {
  return v == null ? "—" : euros(v);
}

/* LE MOIS, EN DEUX NOMBRES : ce qu'on vire (le net) et ce que le mois coûte à la compagnie, puis une ligne par salarié,
 * son net, le coût et le brut au survol. Le moteur les somme (`total_net`, `total_cout`, `par_salarie` de l'aperçu). */
function vueApercu(a) {
  const groupes = a.par_salarie;
  // Ce que les chiffres ne comptent pas (un engagement à compléter, ou aucun), le moteur le dit (`phrase_du_mois`).
  const phrase = a.phrase_du_mois ? `<p class="discret">${echapper(a.phrase_du_mois)}</p>` : "";
  const gestes = `<div class="mois-gestes">${boutonsDesGestes(a.gestes)}</div>`;
  if (!groupes.length) return phrase + gestes;
  return `
    <div class="mois-chiffres">
      <div><span>${echapper(a.total_net_dit)}</span><b>${netPaye(a.total_net)}</b></div>
      <div><span>${echapper(a.total_cout_dit)}</span><b>${euros(a.total_cout)}</b></div>
    </div>
    <ul class="mois-salaries">${groupes.map((g) => `
      <li title="${echapper(g.survol_dit)}">
        <span>${echapper(g.nom)}
          <span class="discret">· ${echapper(g.engagements_dit)}</span></span>
        <b>${netPaye(g.net_paye)}</b>
      </li>`).join("")}
    </ul>${phrase}${gestes}`;
}

/** Les gestes du mois sous ses nombres (`gestes` : « Préparer les virements ») ; le fichier qu'un geste écrit
 *  (`fichier_ecrit`) se propose comme partout (`proposerLeFichier`), sinon sa phrase se dit. */
function brancherLesGestesDuMois(cible, a) {
  const zone = cible.querySelector(".mois-gestes");
  if (zone) brancherLesGestes(zone, a.gestes, {}, (r) => (r.fichier_ecrit ? proposerLeFichier(r.fichier_ecrit) : dire(r.phrase)));
}

/** L'APERÇU DU MOIS (`apercu`), et la paie de chaque carte (`poserLesPaies`). `lu` : l'aperçu tel que la lecture du
 *  mois le porte, ou la réponse d'une écriture ; sans lui, on le demande au moteur. Rend le refus
 *  du moteur (l'erreur qui le porte, `refusDe`), s'il refuse (il se lit aussi à la place de l'aperçu). `seule` : `lu`
 *  est la réponse d'une écriture (`enregistrer-saisie`), qui ne rend que la carte écrite avec les chiffres du mois. */
async function calculerApercu(lu, seule = false) {
  const cible = document.getElementById("apercu");
  const mois = MOIS_AFFICHE;
  if (!mois) return;
  cible.classList.add("attente");
  try {
    const rendueSeule = seule && !!lu;
    const a = lu ? lireReponse(lu) : await aSonTour(() => lirePiece(mois, "apercu"));
    if (MOIS_AFFICHE !== mois) return;
    // Un mois sans aucune carte d'ici : ce que la route `saisie` en dit (`vide_dit`), jusqu'à la première qu'on écrit.
    cible.innerHTML = a.paies.length || !VIDE_DIT ? vueApercu(a) : `<p class="discret">${echapper(VIDE_DIT)}</p>`;
    brancherLesGestesDuMois(cible, a);
    poserLesPaies(a, rendueSeule);
    return null;
  } catch (e) {
    cible.innerHTML = `<div class="encart erreur">${erreurEnClair(e)}</div>`;
    return e;
  } finally {
    cible.classList.remove("attente");
  }
}

/* ------------------------------------------------------- charger un mois */
let MOIS_AFFICHE = null;        // le mois REELLEMENT charge dans l'ecran
let DEMANDE_MOIS = null;

/** Lit le mois et le dessine : ses cartes, ses importés, ses contrats repris, l'aperçu, les étapes, les imprévus, l'état
 *  de chaque engagement. `repeint` : l'état frais d'un mois déjà affiché, après une écriture. Rend la fin des lectures
 *  (le démarrage l'attend pour montrer la page peinte). */
async function chargerMois(mois, repeint = false) {
  DEMANDE_MOIS = mois;
  const cible = document.getElementById("engagements");
  let lu;
  try { lu = await lireLeMois(mois); } catch (e) { if (DEMANDE_MOIS === mois) cible.classList.remove("en-lecture"); throw e; }
  if (DEMANDE_MOIS !== mois) return;
  let r;
  // Sans la réponse de `saisie`, le mois ne dit pas ce qu'une carte neuve peut être : « + un engagement » se cache.
  try { r = await lirePiece(mois, "cartes"); } catch (e) {
    if (DEMANDE_MOIS === mois) { cible.classList.remove("en-lecture"); document.getElementById("ajouter-engagement").hidden = true; }
    throw e;
  }
  // Un mois plus récent a été demandé pendant que celui-ci arrivait : on le laisse tomber.
  if (DEMANDE_MOIS !== mois) return;
  return poserLaSaisieDuMois(mois, r, lu, repeint);
}

/** LE MOIS `mois` POSÉ DEPUIS LA RÉPONSE `r` DE SA ROUTE DES CARTES (`saisie`) : ses cartes, ses importés, sa phrase,
 *  puis ses autres pièces. `lu` : la lecture du mois qui porte déjà l'aperçu, ou rien (il se lit par sa pièce). Rend la
 *  fin des lectures. */
async function poserLaSaisieDuMois(mois, r, lu, repeint) {
  const cible = document.getElementById("engagements");
  IMPORTES = r.importes || [];
  ROUTES_DES_CARTES = r.routes_des_cartes;
  // `ajouter` : null quand le mois ne reçoit pas d'engagement neuf (importé, exercice clôturé) ; la phrase dit pourquoi.
  const ajouter = document.getElementById("ajouter-engagement");
  ajouter.textContent = r.ajouter || "";
  ajouter.hidden = !r.ajouter;
  CARTES_DES_NATURES = r.cartes_des_natures;
  connaitreLesRubriques(r.rubriques);
  VIDE_DIT = r.vide_dit;
  // Le mois que l'écran montrait : s'il se redessine, ses cartes modifiées et neuves restent (`poserLesCartes`).
  const quitte = MOIS_AFFICHE;
  MOIS_AFFICHE = mois;
  retenirLeMois(mois);
  if (!repeint) oublierLesBulles();
  document.getElementById("mois").value = mois;
  afficherMoisChoisi();
  const defilement = window.scrollY;
  poserLesCartes(r, quitte, mois);
  cible.classList.remove("en-lecture");
  if (repeint) window.scrollTo(0, defilement);
  await poserContratsEnCours(mois);
  if (DEMANDE_MOIS !== mois) return;
  majAvisDuMois(r.demo, r.ferme_aux_neufs ? "" : r.phrase);
  // Les gestes sur le mois, sous sa phrase (`gestes` : rouvrir l'exercice clôturé) ; leur réponse relit le mois.
  const surLeMois = document.getElementById("gestes-saisie");
  surLeMois.innerHTML = boutonsDesGestes(r.gestes || []);
  brancherLesGestes(surLeMois, r.gestes || [], {}, (x) => dire(x.phrase));
  dessinerMoisImporte(r.ferme_aux_neufs, r);
  document.getElementById("resultat").innerHTML = "";
  calculerApercu(lu ? lectureDeLaPiece(lu, "apercu") : null);
  return Promise.allSettled([dessinerActions(mois), dessinerImprevus(mois), dessinerEtatsDesEngagements(mois)]);
}

/* « RELIRE LE MOIS » (`htmlDuRelire`, js/avance.js), sous un refus : le clic joue la route et la charge que le refus
 * porte, comme tout geste rendu (`faireLeGeste`), après avoir demandé quoi faire d'une saisie pas encore enregistrée
 * (`quitterLEcran`) ; le mois se pose depuis sa réponse (`poserLaSaisieDuMois`). */
document.addEventListener("click", async (e) => {
  const b = e.target.closest && e.target.closest("[data-relire]");
  if (!b) return;
  e.preventDefault();
  e.stopPropagation();
  const g = { route: b.dataset.route, charge: JSON.parse(b.dataset.charge), libelle: b.textContent, cases: [], phrases: [] };
  quitterLeRefus(b);
  if (!(await quitterLEcran())) return;
  const mois = g.charge.mois;
  await faireLeGeste(g, {}, async (r) => {
    const repeint = mois === MOIS_AFFICHE;
    DEMANDE_MOIS = mois;
    await poserLaSaisieDuMois(mois, r, null, repeint);
  }, b);
}, true);

/** LE MOIS AFFICHÉ SE RELIT APRÈS UN GESTE RENDU (`appelerMoteur`, js/tuyau.js, la seule porte de tout geste ; et une
 *  route servie par la ligne de commande, `apresUneEcritureDuMois`) : s'il est à l'écran, chaque pièce que la route
 *  `mois` donne, par sa route (`chargerMois`). Un refus se dit. */
async function relireLeMoisAffiche() {
  if (!MOIS_AFFICHE || !engagementsALEcran()) return;
  try { await chargerMois(MOIS_AFFICHE, true); } catch (e) { dire(e, "erreur"); }
}

/** Ce que l'écran dit d'un mois, au-dessus de ses engagements : la mention d'un mois saisi en démo et la phrase que le
 *  moteur rend (`saisie`), rien pour un mois importé. */
function majAvisDuMois(demo, phrase) {
  majAvisDemo(demo);
  noteSaisie(phrase);
}

/** UN MOIS SAISI EN DÉMO, dans une compagnie créée en démo, puis gardée : la mention du moteur (route `saisie`, `demo`). */
function majAvisDemo(demo) {
  const avis = document.getElementById("avis-demo");
  avis.hidden = !demo;
  if (demo) avis.textContent = demo;
}

/* LES ENGAGEMENTS IMPORTÉS QUI TOUCHENT LE MOIS (`importes` de la route `saisie`, `import::mois::cartes`) : une carte
 * fermée par engagement, comme celle d'un engagement validé : quand, qui et pour quoi, ses états, son net ; un clic sur
 * la carte montre chaque case remplie de ce que l'import a lu, avec d'où elle vient. Ce que l'import n'a pas pu lire
 * se dit sur la carte, case par case, et pourquoi. La page n'en décide rien : elle affiche. */
let IMPORTES = [];

/* CE QUI DESSINE UNE CARTE OUVERTE (la route `trousse` des cartes du mois : les aides, les natures, les colonnes des
 * lignes…) et CE QU'UNE CARTE NEUVE DU MOIS PEUT ÊTRE (`nouvelle_carte` : sa nature d'ouverture, les natures que le mois
 * propose, ce que ses cases offrent). On ne charge que ce qu'on ouvre : la page la lit à la première carte qui s'ouvre,
 * ou au clic de « + un engagement », une fois par mois affiché. */
let TROUSSE = null;
let NOUVELLE_CARTE = null;
let TROUSSE_EN_LECTURE = null;

/** La trousse des cartes, si elle est celle du mois affiché ; rien sinon. */
function trousseDuMois() {
  return TROUSSE && TROUSSE.mois === MOIS_AFFICHE ? TROUSSE : null;
}

/** Retient la trousse `r` que la route rend. */
function poserLaTrousse(r) {
  TROUSSE = r;
  NOUVELLE_CARTE = r.nouvelle_carte;
}

/** LIT LA TROUSSE DES CARTES du mois affiché, une fois : ce qui en a besoin attend la même lecture. Rend faux quand le
 *  mois affiché a changé pendant qu'elle arrivait. */
async function lireLaTrousse() {
  if (trousseDuMois()) return true;
  const mois = MOIS_AFFICHE;
  if (!TROUSSE_EN_LECTURE || TROUSSE_EN_LECTURE.mois !== mois) {
    const lecture = api(ROUTES_DES_CARTES.trousse, { mois }).finally(() => { if (TROUSSE_EN_LECTURE && TROUSSE_EN_LECTURE.lecture === lecture) TROUSSE_EN_LECTURE = null; });
    TROUSSE_EN_LECTURE = { mois, lecture };
  }
  const r = await TROUSSE_EN_LECTURE.lecture;
  if (MOIS_AFFICHE !== mois) return false;
  poserLaTrousse(r);
  return true;
}
// Les routes que les cartes du mois appellent (`routes_des_cartes` de la route qui les rend) : la page ne les nomme pas.
let ROUTES_DES_CARTES = null;
let CARTES_DES_NATURES = [];   // les cases de chaque nature que le mois montre (route saisie, `cartes_des_natures`)

/* CE QUE DIT UN MOIS SANS CARTE D'ICI (`vide_dit` de la route `saisie`) ; rien pour un mois qui en a. */
let VIDE_DIT = null;

/** `ferme` : la phrase du moteur quand le mois porte des paies importées (`ferme_aux_neufs` de la route `saisie`),
 *  lue sous elles. `r` : la réponse de `saisie` (son en-tête, `importes_titre`
 *  et `importes_dit`). */
function dessinerMoisImporte(ferme, r) {
  const cible = document.getElementById("mois-importe");
  if (!IMPORTES.length) { cible.hidden = true; cible.innerHTML = ""; return; }
  cible.innerHTML = `
    <p class="mi-tete"><b>${echapper(r.importes_titre)}</b> <span class="discret">— ${echapper(r.importes_dit)}</span></p>
    ${IMPORTES.map(carteImportee).join("")}
    <p class="discret mi-ferme"></p>`;
  // `textContent` est nullable : un mois ouvert aux engagements neufs ne dit rien ici.
  cible.querySelector(".mi-ferme").textContent = ferme;
  ouvrirLesCartesImportees(cible);
  cible.hidden = false;
}

/** La carte s'ouvre d'un clic sur elle (`rendreOuvrable`) : ses cases se déplient, un second clic les replie. */
function ouvrirLesCartesImportees(cible) {
  cible.querySelectorAll(".carte-importee").forEach((div) => {
    const cases = div.querySelector(".ci-cases");
    rendreOuvrable(div.querySelector(".e-resume"), () => {
      cases.hidden = !cases.hidden;
      div.classList.toggle("ouverte", !cases.hidden);
    }, motDe("ses_cases"));
  });
}

/** UNE CARTE IMPORTÉE, telle que la route la rend (`import::mois::CarteImportee`) : son résumé (la carte fermée), ce que
 *  l'import n'a pas lu (`non_lu`), ses cases en lecture et les lignes de son bulletin ; chaque mot vient de la route. */
function carteImportee(p, i) {
  const r = p.resume;
  const pastille = (x) => `<span class="etat-acte ${x.couleur}" title="${echapper(x.phrase)}">
      <i class="carre"></i>${echapper(x.titre)}</span>`;
  const montant = r.montant == null ? "" : r.montant_mot
    ? `<span class="discret">${echapper(r.montant_mot)}</span> ${echapper(r.montant)}` : echapper(r.montant);
  const nonLu = p.non_lu ? `
    <div class="ci-manque"><b>${echapper(p.non_lu.titre)}</b> ${echapper(p.non_lu.quoi)}
      <span class="discret">— ${echapper(p.non_lu.dit)}</span></div>` : "";
  const caseLue = (c) => `<div class="ci-case${c.valeur == null ? " vide" : ""}${c.non_lu ? " non-lu" : ""}"><span class="champ">${echapper(c.libelle)}</span>
      <span class="ci-valeur">${c.valeur != null ? echapper(c.valeur) : `<i>${echapper(c.vide_dit)}</i>`}</span>${
      c.source != null ? `<span class="ci-source">${echapper(c.source)}</span>` : ""}${
      c.pourquoi != null ? `<span class="ci-pourquoi">${echapper(c.pourquoi)}</span>` : ""}</div>`;
  const lignes = p.lignes ? dessinerUnTableau(p.lignes) : "";
  return `
    <div class="carte-importee${p.non_lu ? " incomplete" : ""}" data-rang="${i}">
      <div class="e-resume">
        <div class="carte-quand"${r.quand.titre ? ` title="${echapper(r.quand.titre)}"` : ""}>
          <b class="${r.quand.epars ? "epars" : ""}">${echapper(r.quand.jours || "")}</b><span>${echapper(r.quand.mois)}</span></div>
        <div class="carte-qui"${r.origine_dit ? ` title="${echapper(r.origine_dit)}"` : ""}>
          <span class="carte-nom">${r.nom != null ? `<b>${echapper(r.nom)}</b> ` : ""}<span class="mot-etat">${echapper(r.mot)}</span></span>
          <span class="discret">${echapper(r.quoi_dit)}</span></div>
        <div class="carte-actes"><div class="etats-actes">${r.pastilles.map(pastille).join("")}</div></div>
        <div class="carte-net" title="${echapper(r.montant_titre)}">${montant}</div>
      </div>
      ${nonLu}
      <div class="ci-cases" hidden>
        <div class="ci-grille">${p.cases.map(caseLue).join("")}</div>
        ${lignes}
      </div>
    </div>`;
}

/* Changer de mois : un écran qui porte une saisie non enregistrée se quitte d'abord (`quitterLEcran` : rester garde le
 * mois montré) ; les écritures en route finissent (chaque case changée part tout de suite), le nouveau mois se lit. */
document.getElementById("mois").onchange = async (e) => {
  if (!(await quitterLEcran())) {
    e.target.value = MOIS_AFFICHE;
    afficherMoisChoisi();
    document.getElementById("engagements").classList.remove("en-lecture");
    return;
  }
  fermerLesCalendriers();
  chargerMois(e.target.value);
};

/* LE CHOIX DU MOIS. « Un truc simple, qu'on puisse cliquer sur
 * toute la case pour arriver aux choix, et que le défilement soit plus
 * rapide. » Une case : ‹ Octobre 2026 ›. Un clic sur une flèche charge le mois
 * TOUT DE SUITE, sans attendre de voir si un autre clic
 * suit) ; un clic qui arrive pendant le chargement le fait abandonner
 * (`DEMANDE_MOIS`, chargerMois), et c'est le dernier mois demandé qui se
 * peint. Un clic sur le nom ouvre l'année : douze mois, un clic pour y
 * aller. Un point marque les mois qui ont une saisie.
 *
 * La valeur reste dans le champ caché #mois et passe par son événement
 * « change ». */
let ANNEE_GRILLE = null;

/** Le nom dans la case — appelé partout où la valeur change. */
function afficherMoisChoisi() {
  const x = moisLu(document.getElementById("mois").value);
  const nom = document.getElementById("mois-nom");
  nom.textContent = x ? `${MOIS_FR[x[1] - 1].replace(/^./, (c) => c.toUpperCase())} ${x[0]}` : "—";
}

/* LE MOIS OÙ L'ON TRAVAILLE, retenu par la fenêtre (`sessionStorage`) : la page rechargée y revient. Il s'oublie
 * quand on quitte la compagnie (`avantDeQuitter`) ; le logiciel lancé a une mémoire neuve : ouverte ainsi, la
 * compagnie s'ouvre sur le mois que le moteur dit (`mois-a-ouvrir`). */
const MOIS_RETENU = "mois-ouvert";
function retenirLeMois(mois) {
  try { sessionStorage.setItem(MOIS_RETENU, mois); } catch (e) { dire(e, "erreur"); }
}
function moisRetenu() {
  try { return sessionStorage.getItem(MOIS_RETENU); } catch (e) { dire(e, "erreur"); return null; }
}
function oublierLeMoisRetenu() {
  try { sessionStorage.removeItem(MOIS_RETENU); } catch (e) { dire(e, "erreur"); }
}

/** Aller à un mois : le nom et le chargement, tout de suite. */
function allerAuMois(v) {
  const c = document.getElementById("mois");
  c.value = v;
  afficherMoisChoisi();
  // LE NOM ET LES CARTES DISENT LE MÊME MOIS : dès que le nom change,
  // les cartes de
  // l'ancien mois s'effacent ; elles reviennent si l'on revient dessus.
  document.getElementById("engagements").classList.toggle("en-lecture", v !== MOIS_AFFICHE);
  // Revenir au mois affiché pendant qu'un autre se charge, c'est aussi le
  // demander : sans quoi l'autre finirait de se peindre sous ce nom-ci.
  if (v !== MOIS_AFFICHE || DEMANDE_MOIS !== MOIS_AFFICHE) c.dispatchEvent(new Event("change"));
}

function moisVoisin(pas) {
  const x = moisLu(document.getElementById("mois").value);
  if (!x) return;
  const d = new Date(x[0], x[1] - 1 + pas, 1);
  allerAuMois(moisEnTexte(d.getFullYear(), d.getMonth() + 1));
}

/** LES MOIS DE LA COMPAGNIE, tels que la route `historique` les rend : lus quand on ouvre la grille des mois, oubliés
 *  après une écriture (`oublierLHistorique`). */
let HISTORIQUE = null;
const oublierLHistorique = () => { HISTORIQUE = null; };
async function lireLHistorique() {
  if (!HISTORIQUE) HISTORIQUE = await api(PORTES.historique);
  return HISTORIQUE;
}

function dessinerGrilleMois() {
  const grille = document.getElementById("mois-grille");
  const choisi = document.getElementById("mois").value;
  const ceMois = aujourdhuiIso().slice(0, 7);   // le mois du moteur
  const saisis = new Map((HISTORIQUE ? HISTORIQUE.historique : []).map((h) => [h.mois, h.saisi_dit]));
  grille.innerHTML = `
    <div class="choix-mois-annee">
      <button type="button" class="choix-mois-pas" data-annee="-1" aria-label="${echapper(motDe("annee_avant"))}">&lsaquo;</button>
      <b>${ANNEE_GRILLE}</b>
      <button type="button" class="choix-mois-pas" data-annee="1" aria-label="${echapper(motDe("annee_apres"))}">&rsaquo;</button>
    </div>
    <div class="choix-mois-douze">${MOIS_ABR.map((n, i) => {
      const v = moisEnTexte(ANNEE_GRILLE, i + 1);
      const classes = [v === choisi ? "choisi" : "", v === ceMois ? "maintenant" : "",
                       saisis.has(v) ? "saisi" : ""].join(" ");
      return `<button type="button" class="${classes}" data-mois="${v}"
                title="${MOIS_FR[i]} ${ANNEE_GRILLE}${saisis.has(v) ? " — " + saisis.get(v) : ""}">${n}</button>`;
    }).join("")}</div>`;
  grille.querySelectorAll("[data-annee]").forEach((b) => {
    b.onclick = (e) => { e.stopPropagation(); ANNEE_GRILLE += +b.dataset.annee; dessinerGrilleMois(); };
  });
  grille.querySelectorAll("[data-mois]").forEach((b) => {
    b.onclick = () => { fermerGrilleMois(); allerAuMois(b.dataset.mois); };
  });
}

function ouvrirGrilleMois() {
  const x = moisLu(document.getElementById("mois").value);
  ANNEE_GRILLE = x ? x[0] : anneeDuJour();
  dessinerGrilleMois();
  // Les mois saisis se marquent quand l'historique est lu.
  if (!HISTORIQUE) lireLHistorique().then(() => { if (!document.getElementById("mois-grille").hidden) dessinerGrilleMois(); }, (e) => dire(e, "erreur"));
  document.getElementById("mois-grille").hidden = false;
  document.getElementById("mois-nom").setAttribute("aria-expanded", "true");
}
function fermerGrilleMois() {
  document.getElementById("mois-grille").hidden = true;
  document.getElementById("mois-nom").setAttribute("aria-expanded", "false");
}

document.getElementById("mois-avant").onclick = () => moisVoisin(-1);
document.getElementById("mois-apres").onclick = () => moisVoisin(1);
document.getElementById("mois-nom").onclick = () =>
  (document.getElementById("mois-grille").hidden ? ouvrirGrilleMois() : fermerGrilleMois());
// Les flèches du clavier sur la case font défiler, comme les boutons.
document.getElementById("mois-nom").onkeydown = (e) => {
  if (e.key === "ArrowLeft") { e.preventDefault(); moisVoisin(-1); }
  if (e.key === "ArrowRight") { e.preventDefault(); moisVoisin(1); }
};
document.addEventListener("click", (e) => {
  if (!e.target.closest("#choix-mois")) fermerGrilleMois();
});
document.addEventListener("keydown", (e) => { if (e.key === "Escape") fermerGrilleMois(); });

/* ------------------------------------------- l'enregistrement
   Ce qui est tapé dans une case EST la saisie : chaque case changée part tout de suite à sa route
   (`js/carte.js`), et la ligne d'état dit l'heure que le moteur a écrite (« Enregistré à 14:32 »). Rien ne part pour
   autant : enregistrer, c'est écrire les engagements, et rien d'autre. */

/** La ligne d'état de la saisie. */
function noteSaisie(texte) {
  document.getElementById("note-saisie").textContent = texte;
}

/** Ce que d'autres écrans arrêtent avant d'écrire (le démarrage, les imprévus) : rien n'attend plus une seconde. */
let MINUTEUR_SAISIE = null;

/** UN APPEL AU MOTEUR À LA FOIS pour les cartes du mois : les écritures et l'aperçu se suivent. Chacun attend la fin du
 *  précédent : une carte neuve dont l'écriture est en route n'est pas écrite deux fois. */
let ENREGISTREMENT = Promise.resolve(false);
let EN_ROUTE = 0;
function aSonTour(appel) {
  EN_ROUTE += 1;
  const tour = ENREGISTREMENT.then(appel).finally(() => { EN_ROUTE -= 1; });
  // La file continue après un échec : celui-ci revient à qui a demandé ce tour (`tour`), qui le dit.
  ENREGISTREMENT = tour.catch(() => false);
  return tour;
}

/** Attend que ce qui est en route soit écrit. */
function enregistrerSaisie() {
  return ENREGISTREMENT;
}

/** Tout ce qui est à l'écran est-il écrit ? */
function toutEstEcrit() {
  return EN_ROUTE === 0;
}

