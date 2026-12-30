/* Les boites : ouvrir, fermer, le voile, mettre de cote. */
"use strict";

/* ---------------------------------------------------------- la boite */
/*  `auFermer` est appele QUOI QU'IL ARRIVE, y compris quand on clique a cote
 *  de la boite. Sans lui, une boite qui repond par une promesse resterait en
 *  attente pour toujours : le clic a cote passerait pour un « annuler » a
 *  l'ecran, et l'enregistrement qui attendait sa reponse ne viendrait jamais. */
let FERMETURE_BOITE = null;
/* LE CLIC À CÔTÉ ferme la boîte, sauf celle qui pose ici un autre geste
 * (dans la boîte de signalement, cliquer à côté réduit : le message tapé ne
 * doit pas se perdre). */
let CLIC_DEHORS = null;
/* UNE BOÎTE A UN HAUT QUI NE BOUGE PAS, le même pour toutes : le « ‹ », son `titre` (du HTML), puis les signes et la croix à
 * droite ; ce qu'elle montre (`html`) défile dessous (`.boite-haut`, `.boite-corps`, filet.css). `croix` : ce que dit sa croix
 * (`croixDeLaBoite`) ; `null` : elle n'en a pas, on lui répond (enregistrer, jeter, rester). `signes` : ses autres boutons
 * d'en haut. */
function ouvrirBoite(titre, html, auFermer, { croix = motDe("fermer"), signes = "" } = {}) {
  document.getElementById("boite").innerHTML = `<div class="boite-haut">${chevronDeLaBoite()}<h3>${titre}</h3>${signes}${croix ? croixDeLaBoite(croix) : ""}</div>
    <div class="boite-corps">${html}</div>`;
  document.getElementById("voile").classList.remove("cachee");
  FERMETURE_BOITE = auFermer || null;
  CLIC_DEHORS = null;
  direUnPasDePlus();
  ajouterToutCocher(document.getElementById("boite"));
}

/* METTRE DE CÔTÉ LA BOÎTE OUVERTE, le temps d'en ouvrir une autre par-dessus
 * (signaler un problème depuis la DPAE ne quitte pas la DPAE). Ses nœuds sortent de la page tels
 * quels -- cases cochées, champs tapés, gestes attachés --, et reviennent
 * quand la boîte du dessus se ferme. Rend la fonction qui les remet, ou
 * null s'il n'y avait rien d'ouvert. */
function mettreDeCote() {
  const voile = document.getElementById("voile"), boite = document.getElementById("boite");
  if (voile.classList.contains("cachee") || !boite.childNodes.length) return null;
  const noeuds = [...boite.childNodes];
  const retenus = ECRANS_RETENUS.filter((e) => boite.contains(e.bloc));
  const fermeture = FERMETURE_BOITE, clic = CLIC_DEHORS, defile = boite.querySelector(".boite-corps").scrollTop;
  noeuds.forEach((n) => n.remove());
  FERMETURE_BOITE = null;
  const rendre = () => {
    document.getElementById("boite").innerHTML = "";
    document.getElementById("boite").append(...noeuds);
    document.querySelector("#boite > .boite-corps").scrollTop = defile;
    voile.classList.remove("cachee");
    // Sa saisie non enregistrée se demande encore quand on la quitte.
    ECRANS_RETENUS = [...ECRANS_RETENUS.filter((e) => !retenus.includes(e)), ...retenus];
    FERMETURE_BOITE = fermeture;
    CLIC_DEHORS = clic;
  };
  // Ce qui attend, pour la capture d'écran du message, qui le photographie à sa place sans le remettre.
  rendre.noeuds = noeuds;
  return rendre;
}

/* « TOUT », en tête de chaque liste de choix d'au moins trois cases d'une boîte (renvoyer tous les contrats, par
 * exemple) : le même que sur une page (`cocheTout`, js/avance.js). Chaque case qu'il coche dit son changement : ce que
 * la boîte en déduit (le libellé du bouton, un avenant) suit comme au clic. Une case grisée (une DPAE déjà passée)
 * n'est pas touchée. */
function ajouterToutCocher(racine) {
  racine.querySelectorAll(".liste-choix").forEach((liste) => {
    const cases = () => [...liste.querySelectorAll('.rang input[data-coche]:not(:disabled), .rang input[data-coche-papier]:not(:disabled)')];
    // Un rang est une ligne, qu'il ait sa case ou celles de ses papiers. Un Firefox d'avant le 121 ne lit pas
    // `:has` : la boîte s'arrêterait là.
    const rangs = [...liste.querySelectorAll(".rang")].filter((r) => r.querySelector(":scope > input[data-coche], [data-coche-papier]"));
    if (rangs.length < 3) return;
    liste.insertAdjacentHTML("beforebegin", cocheTout());
    const maitre = liste.previousElementSibling.querySelector("[data-tout]");
    liste.addEventListener("change", () => suivreLaCaseDeTete(maitre, cases()));
    suivreLaCaseDeTete(maitre, cases());
  });
}

/* CE QUI S'OUVRE S'OUVRE D'UN CLIC SUR LUI-MÊME. Une carte d'engagement, la ligne d'une fiche : aucun bouton « Voir le détail » ni « Modifier » pour
 * les ouvrir, la ligne entière est le geste. UN SEUL MÉCANISME pour toute la
 * page : `rendreOuvrable(el, ouvrir)` pose la fonction, l'écoute ci-dessous
 * la joue. Ce qui, dans la ligne, fait autre chose (un bouton, un lien, une
 * case, un formulaire, une pastille qui ouvre ses pièces) garde son geste. */
const AUTRE_GESTE = "button, a, input, select, textarea, label, summary, details, form, .cliquable, [data-pas-ouvrir]";
function rendreOuvrable(el, ouvrir, titre) {
  if (!el) return;
  el._ouvrir = ouvrir;
  el.classList.add("ouvrable");
  el.tabIndex = 0;
  el.setAttribute("role", "button");
  if (titre) el.title = titre;
}
function ouvrableDe(ev) {
  const el = ev.target.closest && ev.target.closest(".ouvrable");
  if (!el || !el._ouvrir) return null;
  const autre = ev.target.closest(AUTRE_GESTE);
  return autre && autre !== el && el.contains(autre) ? null : el;
}
document.addEventListener("click", (ev) => {
  const el = ouvrableDe(ev);
  // Du texte qu'on sélectionne à la souris n'ouvre rien.
  if (!el || String(window.getSelection ? window.getSelection() : "").trim()) return;
  el._ouvrir(ev);
});
document.addEventListener("keydown", (ev) => {
  const el = ev.target;
  if ((ev.key !== "Enter" && ev.key !== " ") || !el.classList || !el.classList.contains("ouvrable") || !el._ouvrir) return;
  ev.preventDefault();
  el._ouvrir(ev);
});

function fermerBoite() {
  document.getElementById("voile").classList.add("cachee");
  // Un mot de passe tapé ne reste pas dans une boîte fermée.
  document.querySelectorAll("#boite input[type=password]").forEach((i) => { i.value = ""; });
  // Les cases d'une boîte fermée ne se quittent plus : rien n'y reste à enregistrer.
  const boite = document.getElementById("boite");
  ECRANS_RETENUS.filter((e) => boite.contains(e.bloc)).forEach((e) => oublierLEcran(e.bloc));
  const f = FERMETURE_BOITE;
  FERMETURE_BOITE = null;
  if (f) f();
}
/* QUITTER LA BOÎTE, un clic à côté, Échap ou son « ‹ » : une saisie non enregistrée se demande d'abord (`quitterLEcran`) ;
 * celle de dessous revient, s'il y en a une. Un de ses gestes attend sa réponse (`occupe`) : elle reste jusque-là, et le
 * geste ne repart pas. */
async function quitterLaBoite() {
  const boite = document.getElementById("boite");
  if (boite.querySelector(".occupe")) return;
  if (CLIC_DEHORS) { CLIC_DEHORS(); return; }
  // Enregistrer en partant a pu la refermer déjà : celle qui a repris sa place reste.
  const tete = boite.firstElementChild;
  if (await quitterLEcran(boite) && boite.firstElementChild === tete) fermerBoite();
}
/* QUITTER TOUTES LES BOÎTES posées l'une sur l'autre (la croix), jusqu'à la page, ou jusqu'à celle où `arrivee` dit vrai ;
 * celle où l'on choisit de rester reste, et cela rend faux. */
async function quitterLesBoites(arrivee = () => false) {
  const boite = document.getElementById("boite"), voile = document.getElementById("voile");
  while (!voile.classList.contains("cachee") && !arrivee()) {
    const tete = boite.firstElementChild;
    await quitterLaBoite();
    // Une boîte qui attendait une réponse remet la sienne une fois répondue.
    await new Promise((ok) => setTimeout(ok));
    if (boite.firstElementChild === tete && !voile.classList.contains("cachee")) return false;
    // Ce qu'on enregistrait en partant est refusé : son refus se lit.
    if (boite.querySelector("[data-refus]")) return false;
  }
  return true;
}
document.getElementById("voile").onclick = (e) => { if (e.target.id === "voile") quitterLaBoite(); };

/* LE « ‹ » EN HAUT À GAUCHE (Léandre, 24/12/2026 : « en haut à gauche il faudrait toujours un bouton revenir », « dans les
 * flottants »), sur toute boîte : il recule d'un pas, un seul. */
const chevronDeLaBoite = () => boutonSigne("recul", motDe("revenir"), `onclick="quitterLaBoite()"`);

/* RECULER D'UN PAS, ce que fait le « précédent » du navigateur dans la démo : le refus d'un envoi, le mot de
 * passe demandé, la boîte ouverte, puis la page (`RECULER_LA_PAGE`, js/rappels.js ; l'accueil n'en a pas). Rend faux quand
 * il n'y a plus de pas à faire en arrière. */
let RECULER_LA_PAGE = async () => false;
/* Le bouton qui referme ce qui est posé sur la boîte : le refus d'un envoi, le mot de passe demandé. */
const boutonDuDessus = () => ["#voile-envoi-refuse:not(.cachee) #envoi-refuse-ok", "#voile-mdp:not(.cachee) #mdp-annuler"]
  .map((s) => document.querySelector(s)).find(Boolean);
document.addEventListener("keydown", (ev) => {
  const bouton = ev.key === "Escape" && boutonDuDessus();
  if (bouton) bouton.click();
});
async function reculer() {
  const bouton = boutonDuDessus();
  if (bouton) { bouton.click(); return true; }
  if (!document.getElementById("voile").classList.contains("cachee")) { await quitterLaBoite(); return true; }
  return RECULER_LA_PAGE();
}
/* Un pas de plus (une boîte, une page) : la démo le compte, pour le « précédent » du navigateur (site/demo/demo.js). */
function direUnPasDePlus() { if (window.unPasDePlus) window.unPasDePlus(); }

/* LA CROIX D'UNE BOÎTE, en haut à droite : elle ferme tout ce qui est ouvert,
 * jusqu'à la page ; `mot` : ce que la route dit qu'elle fait (fermer, annuler), au survol et pour qui ne la voit pas. */
function croixDeLaBoite(mot) {
  return boutonSigne("croix", mot, `data-fermer onclick="quitterLesBoites()"`);
}

/* LE MOT DE PASSE DU LOGICIEL : UN POPUP, TOUJOURS LE MÊME.
   Chaque acte qui engage — dépôt réel, envoi, signature, écrire dans le
   coffre — passe par ici : on clique le bouton de l'acte, le popup demande
   le mot de passe, Entrée, et l'acte part ; aucun écran n'a de champ à lui
   pour le mot de passe. Le popup vit dans index.html
   (`#voile-mdp`), au-dessus de la boîte courante, et rend une promesse :
   le mot de passe, ou null si on annule (Échap, Annuler, clic à côté).

   Ce qu'il dit est la demande que la route du geste rend (`demande` :
   `titre`, `de_qui`, `pour`) : quel mot de passe, de qui, pour quoi. La
   page n'en écrit aucun mot.

   Le navigateur ne retient pas le mot de passe : il se tape, à chaque
   fois, et c'est le but. */
function demanderMotDePasse(demande, { envoi = false } = {}) {
  // UN ENVOI SANS RIEN À PROUVER (le moteur le dit : `envoi_sans_mot_de_passe`, route `etat`) : le geste part sans
  // le popup, et la page montre ce que le moteur en rend (l'acte joué, ou son refus).
  if (envoi && ETAT && ETAT.envoi_sans_mot_de_passe) return Promise.resolve("sans-mot-de-passe");
  return new Promise((resoudre) => {
    const voile = document.getElementById("voile-mdp");
    const forme = document.getElementById("forme-mdp");
    const champ = document.getElementById("mdp-valeur");
    document.getElementById("mdp-titre").textContent = demande.titre;
    document.getElementById("mdp-de-qui").textContent = demande.de_qui;
    document.getElementById("mdp-pour").textContent = demande.pour;
    champ.value = "";
    voile.classList.remove("cachee");
    const finir = (valeur) => {
      voile.classList.add("cachee");
      forme.onsubmit = voile.onclick = null;
      document.getElementById("mdp-annuler").onclick = null;
      resoudre(valeur);
    };
    forme.onsubmit = (e) => {
      e.preventDefault();
      if (!champ.value) { champ.focus(); return; }
      finir(champ.value);
    };
    document.getElementById("mdp-annuler").onclick = () => finir(null);
    voile.onclick = (e) => { if (e.target === voile) finir(null); };
    setTimeout(() => champ.focus(), 30);
  });
}

