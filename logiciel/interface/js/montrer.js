/* CE QUE LES PAGES MONTRENT PAREIL : la page d'une compagnie (`index.html`), l'accueil des compagnies
 * (`accueil.html`, servi par le moteur) et la page de la convention (`convention.html`). Avant `js/avance.js`, qui en
 * dessine les écrans que les routes rendent (`poserLEcranRendu`), et `js/convention.js` : l'échappement, le bouton d'un
 * acte en cours, la pastille d'un état, l'encart, les phrases d'une réponse. Rien ici ne décide : chaque couleur et
 * chaque mot vient de la route. */
"use strict";

/* Une valeur absente ne s'échappe pas : elle lève (`toString` d'un absent), et le filet la voit. Ce qui peut manquer se
 * teste avant d'être dessiné. */
const echapper = (s) => s.toString().replace(/[&<>"]/g,
  (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

/* LA TAILLE DU TEXTE choisie sur ce poste (Configuration › Taille du texte), en pour cent, posée dès que la page se charge :
 * les tailles et le pas de la charte la suivent (`--taille`, `interface.css`). Un navigateur qui ne garde rien montre la
 * taille ordinaire. */
const CLE_DE_LA_TAILLE = "taille-du-texte";
function tailleDuTexte() {
  let t = null;
  try { t = Number(localStorage.getItem(CLE_DE_LA_TAILLE)); } catch (e) { /* ce navigateur ne garde rien */ }
  return t >= 80 && t <= 120 ? t : 100;
}
const poserLaTaille = (t) => document.documentElement.style.setProperty("--taille", String(t / 100));
function garderLaTaille(t) {
  poserLaTaille(t);
  try { localStorage.setItem(CLE_DE_LA_TAILLE, t); } catch (e) { /* ce navigateur ne garde rien : elle vaut pour cette page */ }
}
poserLaTaille(tailleDuTexte());

/* UN ENDROIT QU'UNE PHRASE NOMME EST UN LIEN vers lui : une page de la Configuration, l'Historique, les Exports. Chaque porte
 * dit les noms qu'une phrase lui donne (`data-noms` ; ceux de la Configuration viennent du moteur, `droit::page`) ; une
 * page sans onglets (l'accueil) n'en a aucun. */
const nomsDesPages = () => [...document.querySelectorAll("[data-noms]")].flatMap((b) => JSON.parse(b.dataset.noms).map((nom) => [nom, b]));
const porteOuverte = (b) => (b.dataset.fiche ? b.dataset.place === pageOuverte() : b.classList.contains("actif"));
/** La page de la Configuration ouverte à l'écran, par son nom ; aucune ailleurs. */
function pageOuverte() {
  const vue = document.getElementById("vue-configuration");
  const b = vue && !vue.classList.contains("cachee") && document.querySelector(".menu-configuration button[data-fiche].actif");
  return b ? b.dataset.place : null;
}
/** Une phrase du moteur, échappée, chaque endroit qu'elle nomme en lien (`js/rappels.js`), sauf celui où l'on est. */
function enPhrase(s) {
  // Un guillemet, un deux-points ne se séparent pas de leur mot en bout de ligne.
  let html = echapper(s).replace(/« /g, "«\u00a0").replace(/ (?=[»:;?!])/g, "\u00a0");
  for (const [nom, b] of nomsDesPages()) {
    const ecrit = echapper(nom);
    if (!html.includes(ecrit) || porteOuverte(b)) continue;
    const vers = b.dataset.fiche ? `data-manque-onglet="${b.dataset.fiche}"` : `data-aller-a="${echapper(b.dataset.place)}"`;
    html = html.split(ecrit).join(`<a href="#" class="lien" ${vers}>${ecrit}</a>`);
  }
  return html;
}

/* LES TEXTES QU'UNE PHRASE RENVOIE À LIRE, tels que la route les rend (`lire` : chacun son `libelle` et son `adresse`) : un
 * lien qui s'ouvre à côté. L'aide d'une ligne et un avis de la paie les montrent ainsi ; la page n'écrit ni le libellé
 * ni l'adresse. */
const textesALire = (lire) => lire.map((p) => `<a class="lien" href="${echapper(p.adresse)}" target="_blank" rel="noopener">${echapper(p.libelle)}</a>`).join(" ");

/* LE MOTEUR TRAVAILLE : une demande qui dure se voit, la marque du logiciel au milieu de la page éclaircie, dont le rond
 * tourne autour de la barre du P, jusqu'à la réponse ; on clique au travers. Une demande courte ne montre rien. Chaque page passe ses demandes par ici, à sa seule
 * porte (`appelerMoteur`, js/tuyau.js ; `api`, la page d'accueil). */
const TRAVAIL_VISIBLE_MS = 200;
let DEMANDES_EN_COURS = 0;
let TRAVAIL_BIENTOT = null;
let SIGNE_DU_TRAVAIL = null;

/* LA MARQUE AU TRAVAIL, le seul signe d'attente du logiciel : au milieu de la page, dans un bouton occupé, dans une liste ou
 * un écran qui se lit (`.au-travail`, interface.css). */
const MARQUE_AU_TRAVAIL = '<svg class="au-travail" viewBox="70 125 455 515" aria-hidden="true"><g class="rond"><path d="M262 164C186 156 124 218 126 300C128 382 188 446 266 438"/><path d="M92 268C130 264 176 265 214 269"/><path d="M98 332C134 329 172 331 208 334"/><path d="M340 170C420 132 504 196 504 298C504 398 424 466 338 432"/></g><path d="M301 146C298 280 305 450 297 618"/></svg>';

function montrerLeTravail() {
  SIGNE_DU_TRAVAIL = document.createElement("div");
  SIGNE_DU_TRAVAIL.id = "travail";
  SIGNE_DU_TRAVAIL.setAttribute("role", "progressbar");
  SIGNE_DU_TRAVAIL.innerHTML = MARQUE_AU_TRAVAIL;
  document.body.appendChild(SIGNE_DU_TRAVAIL);
  document.body.classList.add("travaille");
}

/** Ce que rend la demande `faire`, le travail montré tant qu'une demande au moins attend sa réponse. */
async function auTravail(faire) {
  DEMANDES_EN_COURS += 1;
  if (DEMANDES_EN_COURS === 1) TRAVAIL_BIENTOT = setTimeout(montrerLeTravail, TRAVAIL_VISIBLE_MS);
  try { return await faire(); } finally {
    DEMANDES_EN_COURS -= 1;
    if (!DEMANDES_EN_COURS) {
      clearTimeout(TRAVAIL_BIENTOT);
      document.body.classList.remove("travaille");
      if (SIGNE_DU_TRAVAIL) SIGNE_DU_TRAVAIL.remove();
      SIGNE_DU_TRAVAIL = null;
    }
  }
}

/** UN ACTE EN COURS SE VOIT. Le bouton cliqué s'éteint et dit ce qui se passe, là où l'on
 *  regarde — dans la boîte, que le bandeau du bas ne traverse pas. Rend
 *  la fonction qui le rallume (une erreur : on peut réessayer). */
function occupe(bouton, texte) {
  if (!bouton) return () => {};
  const avant = bouton.innerHTML;
  bouton.disabled = true;
  bouton.classList.add("occupe");
  bouton.innerHTML = MARQUE_AU_TRAVAIL + echapper(texte ?? bouton.dataset.occupe ?? bouton.textContent);
  // Aussi quand sa boîte est mise de côté (`mettreDeCote`) : elle revient avec un bouton qui marche.
  return () => {
    bouton.disabled = false;
    bouton.classList.remove("occupe");
    bouton.innerHTML = avant;
  };
}

/* LA PASTILLE D'UN ÉTAT : le moteur dit la couleur (`vert` fait, `bleu` à
 * faire, `orange` en retard, `rouge` refusé ou en erreur, `gris` une information) et les mots ; la page
 * les dessine, sans choisir. */
const CLASSE_DE_COULEUR = { vert: "bien", bleu: "faire", orange: "alerte", rouge: "erreur", gris: "info" };
const pastilleDeLEtat = (p, ouvre, marque) => !p || !p.mots ? ""
  : ouvre ? `<button class="pastille ${CLASSE_DE_COULEUR[p.couleur]}" ${marque}>${echapper(p.mots)}</button>`
    : `<span class="pastille ${CLASSE_DE_COULEUR[p.couleur]}">${echapper(p.mots)}</span>`;
/* Un encart de la même couleur : `.encart` a ses propres classes. */
const ENCART_DE_COULEUR = { vert: "bien", bleu: "faire", orange: "attention", rouge: "erreur", gris: "info" };

/* Un encart que le moteur rend (`routes::encart` : titre, phrase, son « i », `detail`, couleur, les textes qu'il cite, `lire`, et la case
 * qui règle ce qu'il dit, `remplir`, dessinée comme sous un refus, `htmlDeLaCaseARemplir`) ; rien s'il n'y en a pas. La
 * page n'écrit aucune phrase : ce qu'une boîte dit d'un cas lui vient ainsi de la route. */
const encart = (e) => e && (e.titre || e.phrase)
  ? `<div class="encart ${ENCART_DE_COULEUR[e.couleur]}">${e.titre ? `<b>${echapper(e.titre)}</b> ` : ""}${e.phrase ? enPhrase(e.phrase) : ""}${e.detail ? ` ${infoDuChamp(e.detail)}` : ""}${e.lire ? ` ${textesALire(e.lire)}` : ""}${e.remplir ? htmlDeLaCaseARemplir(e.remplir) : ""}</div>` : "";
const encarts = (l) => l.map(encart).join("");

/** Ce que la réponse dit à lire : sa phrase, puis ses lignes (un geste rend la sienne ; un écran n'en a pas). */
function phrasesDe(r) {
  const p = [];
  if (r && r.phrase) p.push(r.phrase);
  if (r && Array.isArray(r.phrases)) p.push(...r.phrases);
  return p;
}

/** UN MOT COMMUN DE LA PAGE (`MOTS`, que la fenêtre pose avec sa cale, l'accueil compris : « Annuler », « Avancé »), tel
 *  quel pour un texte ; un mot qu'elle n'a pas est un défaut de la page, qui se lève. */
function motDe(k) {
  if (!(k in MOTS)) throw new Error(`motDe : aucun mot « ${k} »`);
  return MOTS[k];
}

/* LES SIGNES QUI SE CLIQUENT (Léandre, 24/12/2026 : « unifier toutes les croix, unifier tous les retours, unifier toutes les
 * réduire ») : une croix grise ferme, une croix rouge enlève
 * (« Ça veut pas dire la même chose, enlever et fermer »), un chevron revient, un tiret réduit. Un seul dessin chacun (`.bouton-signe`), partout ;
 * ce qu'il fait ici se lit au survol (`mot`). */
const SIGNES_DES_BOUTONS = { croix: "×", enlever: "×", recul: "‹", reduire: "—" };
const boutonSigne = (nom, mot, attributs = "", classe = "") => `<button type="button" class="bouton-signe ${nom}${classe ? ` ${classe}` : ""}" title="${
  echapper(mot)}" aria-label="${echapper(mot)}"${attributs ? ` ${attributs}` : ""}>${SIGNES_DES_BOUTONS[nom]}</button>`;
