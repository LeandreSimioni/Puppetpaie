/* La configuration : la liste, l'importation, metiers, AT/MP, sante ; les écrans qu'une route rend (`js/avance.js`). */
"use strict";

/* =======================================================================
   CONFIGURATION
   ===================================================================== */
let FICHE_ACTIVE = "entreprise";
let CLE_ACTIVE = null;
/* Une fiche neuve est ouverte : `dessinerConfig` ne l'efface pas. */
let FICHE_NEUVE = false;

/* La catégorie de la fiche Employeur qu'on regarde ; aucune : la première. */
let CATEGORIE = null;

/* LE MENU, tel que `plan-des-routes` le rend (`menu`) : chaque groupe son titre et ses pages ; sous l'Employeur, la place
 * de ses catégories (`poserLesCategories`). */
function poserLeMenuDeLaConfiguration(groupes) {
  replierLeMenu(menuReplie());
  const porte = (p) => `<button data-fiche="${echapper(p.cle)}" data-place="${echapper(p.place)}" data-noms="${echapper(JSON.stringify(p.noms))}">${echapper(p.titre)}</button>${
    p.cle === "entreprise" ? `<span id="menu-categories"></span>` : ""}`;
  document.querySelector(".menu-configuration").innerHTML = groupes
    .map((g) => `<h3>${echapper(g.titre)}</h3>${g.pages.map(porte).join("")}`).join("");
  marquerLaPage(FICHE_ACTIVE);
}

/* LE MENU SE REPLIE (Léandre, 24/12/2026 : « qu'il y ait un bouton pour réduire le menu ») : un clic le cache, un clic le
 * rouvre ; la page s'en souvient sur ce poste. */
const CLE_DU_MENU = "menu-replie";
function menuReplie() {
  try { return localStorage.getItem(CLE_DU_MENU) === "1"; } catch (e) { return false; /* ce navigateur ne garde rien */ }
}
function replierLeMenu(replie) {
  document.querySelector(".configuration").classList.toggle("sans-menu", replie);
  const b = document.getElementById("replier-le-menu");
  b.innerHTML = ICONES.menu;
  b.title = motDe(replie ? "menu_rouvrir" : "menu_replier");
  b.setAttribute("aria-label", b.title);
  b.setAttribute("aria-expanded", String(!replie));
}
document.getElementById("replier-le-menu").onclick = () => {
  const replie = !document.querySelector(".configuration").classList.contains("sans-menu");
  replierLeMenu(replie);
  try { localStorage.setItem(CLE_DU_MENU, replie ? "1" : "0"); } catch (e) { /* il vaut pour cette page */ }
};

const marquerLaPage = (fiche) => document.querySelectorAll(".menu-configuration button[data-fiche]")
  .forEach((x) => x.classList.toggle("actif", x.dataset.fiche === fiche));

/* OUVRIR UNE PAGE DU MENU (`fiche` : la clé de sa porte ; `categorie` : celle de l'Employeur). L'Employeur déjà ouvert
 * change de catégorie sans se relire : la fiche est une, ce qu'on y a tapé y reste. */
async function ouvrirUnePage(fiche, categorie, deLaMain) {
  if (fiche === "entreprise" && FICHE_ACTIVE === "entreprise" && casesDeLaFicheOuverte()) { montrerLaCategorie(categorie); return; }
  if (!(await quitterLEcran())) return;
  // Une page s'ouvre par son haut.
  document.querySelector("main").scrollTop = 0;
  if (deLaMain) lacherLeRetour();
  if (FICHE_ACTIVE !== fiche) FICHE_NEUVE = false;
  FICHE_ACTIVE = fiche;
  CLE_ACTIVE = null;
  CATEGORIE = categorie;
  marquerLaPage(fiche);
  marquerLaCategorie();
  dessinerConfig();
}
document.querySelector(".menu-configuration").addEventListener("click", (ev) => {
  const b = ev.target.closest("button");
  if (b) ouvrirUnePage(b.dataset.fiche || "entreprise", b.dataset.categorie || null, ev.isTrusted);
});

/* LES CATÉGORIES DE L'EMPLOYEUR, sous lui dans le menu, telles que la route `fiche` les rend (`categories`) ; celle qui
 * tient des champs à corriger en dit le nombre. Connues, elles restent. */
function poserLesCategories(r) {
  const nommees = r.categories.filter((k) => k.nom);
  if (!nommees.length) return;
  const faute = new Set(r.cases.filter((c) => c.anomalie && c.anomalie.gravite === "erreur").map((c) => c.cle));
  document.getElementById("menu-categories").innerHTML = nommees.map((k) => {
    const n = k.cases.filter((c) => faute.has(c)).length;
    return `<button data-categorie="${echapper(k.nom)}">${echapper(k.nom)}${n ? ` <b class="a-corriger">${n}</b>` : ""}</button>`;
  }).join("");
  marquerLaCategorie();
}
function marquerLaCategorie() {
  const portes = [...document.querySelectorAll("#menu-categories button")];
  const ouverte = FICHE_ACTIVE === "entreprise" && (portes.find((b) => b.dataset.categorie === CATEGORIE) || portes[0]);
  portes.forEach((b) => b.classList.toggle("actif", b === ouverte));
}
/* Montrer la catégorie `nom` de la fiche ouverte (aucune : la première), et elle seule. */
function montrerLaCategorie(nom) {
  CATEGORIE = nom;
  marquerLaCategorie();
  const parts = [...document.querySelectorAll("#config-formulaire [data-fiche-cases] > section")];
  const montree = parts.find((s) => s.dataset.categorie === nom) || parts[0];
  parts.forEach((s) => { s.hidden = s !== montree; });
  // « Pour démarrer » ouvre la première catégorie, et elle seule.
  document.getElementById("config-liste").hidden = montree !== parts[0];
  suivreLaPlace();
}
/* La catégorie qui tient l'élément `el` se montre : un lien, une faute y mènent. */
function montrerLaCategorieDe(el) {
  const s = el.closest("[data-fiche-cases] > section");
  if (s && s.hidden) montrerLaCategorie(s.dataset.categorie);
}

/* L'onglet « Configuration » s'ouvre toujours sur l'Employeur (js/tuyau.js, la navigation) : la page qui se dessine
 * ensuite. */
function revenirALEmployeur() {
  FICHE_ACTIVE = "entreprise";
  CLE_ACTIVE = null;
  CATEGORIE = null;
  FICHE_NEUVE = false;
  marquerLaPage("entreprise");
  marquerLaCategorie();
}

/* La place de la page ouverte (`data-place`), telle que les fiches des routes la nomment. */
function placeDeLaPage() {
  return document.querySelector(`.menu-configuration button[data-fiche="${FICHE_ACTIVE}"]`).dataset.place;
}

/* Son nom, celui du menu. */
function nomDeLaPage() {
  return document.querySelector(`.menu-configuration button[data-fiche="${FICHE_ACTIVE}"]`).textContent;
}

function dessinerConfig() {
  // Une fiche que la route `fiche` n'a pas encore rendue ne se pose plus : c'est ce dessin qui occupe l'écran.
  FICHE_COURANTE = null;
  suivreLaPlace();
  const liste = document.getElementById("config-liste");
  liste.hidden = false;
  // La tête de la page (`teteDeLaPage`) ; chaque catégorie de l'Employeur a la sienne, dans sa fiche.
  liste.nomDeLaPage = FICHE_ACTIVE === "entreprise" ? null : nomDeLaPage();
  if (FICHE_ACTIVE === "taille") { dessinerLaTaille(liste); return; }
  // Une page dont une route rend l'écran (sa fiche : `affichage: "rendu"`, sa place, `data-place`) :
  // le dessinateur le pose ; la liste des salariés ou des spectacles ouvre sa fiche dessous (`quandOuvre`). La fiche
  // ouverte reste.
  const rendu = routeQuiRend(placeDeLaPage());
  if (rendu) {
    if (!CLE_ACTIVE && !FICHE_NEUVE) document.getElementById("config-formulaire").innerHTML = "";
    liste.quandOuvre = ouvrirDeLaListe;
    liste.quandPose = () => marquerLaListe(liste);
    liste.pose = dessinerLEcranRendu(liste, rendu);
    return;
  }
  oublierLEcranRendu(liste);
  CLE_ACTIVE = null;
  // La fiche de l'Employeur, telle que la route `fiche` la rend, sous « Pour démarrer » : posée quand les deux le sont.
  liste.pose = Promise.all([peindreDemarrage(liste), dessinerFormulaire({})]);
  // Le menu attend les catégories de l'Employeur la première fois : il se montre entier, et rien n'y descend.
  if (document.getElementById("menu-categories").childElementCount) return;
  const menu = document.querySelector(".menu-configuration");
  const montrer = () => menu.classList.remove("attend");
  menu.classList.add("attend");
  liste.pose.then(montrer, montrer);
}

/* LA TAILLE DU TEXTE (Léandre, 23/12/2026) : un curseur, tout l'écran suit pendant qu'on le glisse ; la page la garde sur ce
 * poste (`tailleDuTexte`, js/montrer.js). Ses mesures ne suivent pas la taille : le curseur ne bouge pas sous la main. */
function dessinerLaTaille(liste) {
  oublierLEcranRendu(liste);
  document.getElementById("config-formulaire").innerHTML = "";
  liste.innerHTML = `${teteDeLaPage(liste.nomDeLaPage)}
    <label class="taille"><span>${echapper(motDe("taille_dit"))}</span><span class="taille-curseur"><small>A</small>
      <input type="range" min="80" max="120" step="5" value="${tailleDuTexte()}"><big>A</big> <b></b></span></label>`;
  const curseur = liste.querySelector("input");
  const dire100 = () => { liste.querySelector("b").textContent = `${curseur.value} %`; };
  dire100();
  curseur.oninput = () => { garderLaTaille(curseur.value); dire100(); };
}

/* CE QUE LA LISTE OUVRE (`ouvre` d'un rang, `ouvrir` de l'écran : une route et sa charge) : la fiche, sous la
 * liste, telle que la route la rend sur cette charge, après avoir demandé de quitter celle qui est ouverte. Une fiche se
 * désigne par sa clé, ce que rend une autre route (un modèle de contrat) par sa lecture. */
async function ouvrirDeLaListe(o) {
  const liste = document.getElementById("config-liste");
  const cle = cleDeLaLecture(o);
  const neuve = !cle || o.charge.neuf === true;
  if ((cle !== CLE_ACTIVE || neuve) && !(await quitterLEcran())) return;
  CLE_ACTIVE = neuve ? null : cle;
  FICHE_NEUVE = neuve;
  marquerLaListe(liste);
  const posee = o.route === PORTES.fiche ? dessinerFormulaire({ cle, charge: o.charge }) : ouvrirParSaRoute(o);
  // La place retient la lecture qui vient de s'ouvrir (`FICHE_COURANTE`).
  suivreLaPlace();
  // Une fois la fiche posée : l'écran descend jusqu'à elle.
  await posee;
  document.getElementById("config-formulaire").scrollIntoView({ behavior: "smooth" });
}

/* Ce qui désigne une fiche dans sa liste. */
const cleDeLaLecture = (o) => (o.route === PORTES.fiche ? o.charge.cle || null : lectureDuRang(o));

/* LES GESTES D'UNE FICHE, à côté de son nom ; son geste principal (envoyer la demande qui la fait remplir) reste sous ce qui le dit. */
function gestesEnTete(form, gestes) {
  const zone = form.querySelector("[data-gestes-ecran]");
  if (zone && !(gestes || []).some((g) => g.page_rang === "principal")) form.querySelector(".entete-fiche").append(zone);
}

/* UNE FICHE QUE SA PROPRE ROUTE REND (un modèle de contrat) : son titre et ses gestes en tête, ses cases, « Annuler » et
 * « Enregistrer », par le dessinateur commun ; annulée, enregistrée ou supprimée, elle se referme et la liste se relit. */
async function ouvrirParSaRoute(o) {
  FICHE_COURANTE = o;
  const form = document.getElementById("config-formulaire");
  let r;
  try { r = await api(o.route, o.charge); } catch (e) { if (FICHE_COURANTE === o) form.innerHTML = ""; dire(e, "erreur"); return; }
  if (FICHE_COURANTE !== o) return;
  form.innerHTML = `<div class="fiche-ouverte"><div class="entete-fiche"><h2>${echapper(r.titre)} <span class="discret">— ${echapper(r.sous_titre)}</span></h2></div>
    <div data-ecran-de-la-fiche></div></div>`;
  const ecran = form.querySelector("[data-ecran-de-la-fiche]");
  const refermer = () => {
    CLE_ACTIVE = null;
    FICHE_NEUVE = false;
    dessinerConfig();
  };
  ecran.refermer = refermer;
  ecran.quandEnregistre = (x) => {
    dire(x.phrase);
    FICHE_A_MARQUER = cleDeLaLecture({ route: o.route, charge: x.modele });
    refermer();
    return true;
  };
  poserLEcranRendu(ecran, r, refermer);
  gestesEnTete(form, r.gestes);
}

/* La ligne de la liste qui ouvre la fiche `cle` (ce que le rang ouvre : `ouvre`, posé par le dessinateur). */
const ligneDeLaFiche = (liste, cle) => [...liste.querySelectorAll(".rang")].find((r) => r.ouvre && cleDeLaLecture(r.ouvre) === cle);

/* LA FICHE QU'ON VIENT D'ENREGISTRER, que la liste marque un instant quand elle se repose (`ecrireFiche`). */
let FICHE_A_MARQUER = null;

/* La liste marque la fiche ouverte, et celle qu'on vient d'enregistrer, un instant. */
function marquerLaListe(liste) {
  liste.querySelectorAll(".rang.selectionnee").forEach((r) => r.classList.remove("selectionnee"));
  const ouverte = CLE_ACTIVE && ligneDeLaFiche(liste, CLE_ACTIVE);
  if (ouverte) ouverte.classList.add("selectionnee");
  const cle = FICHE_A_MARQUER;
  FICHE_A_MARQUER = null;
  const rang = cle && ligneDeLaFiche(liste, cle);
  if (!rang) return;
  rang.classList.add("vient-d-etre-enregistree");
  rang.scrollIntoView({ behavior: "smooth", block: "nearest" });
  setTimeout(() => rang.classList.remove("vient-d-etre-enregistree"), 2500);
}

/* ---------------------------------------------------- reprendre l'historique
   « Importer » reprend d'un geste, et se rejoue ; l'aperçu, la boîte d'où il part,
   dit, sans rien écrire, ce qui serait créé et ce que les DSN disaient
   autrement que les fiches. Une fiche existante reçoit seulement ce qui y est vide ou « A COMPLETER »
   (`import::completer`) ; tout champ rempli fait foi, l'écart
   est signalé, un changement se date à la main.

   L'écran se rend par sa route (`importation-etat`), que le dessinateur pose. */


/* Ouvrir, dans Configuration, la fiche `nom` (`cle` : laquelle ; l'Employeur n'en a pas). */
async function ouvrirFicheImportee(nom, cle) {
  if (!(await quitterLEcran())) return;
  FICHE_ACTIVE = nom;
  CATEGORIE = null;
  marquerLaPage(nom);
  marquerLaCategorie();
  CLE_ACTIVE = nom === "entreprise" ? null : cle;
  FICHE_NEUVE = false;
  // Un numéro que l'import a lu peut être archivé : la liste s'ouvre cette fois avec les archivées montrées.
  document.getElementById("config-liste").lectureUnique = { archives: true };
  dessinerConfig();
  // La fiche ouverte arrive par sa route : qui l'a demandée attend qu'elle soit posée (`allerAuManque`).
  const posee = nom !== "entreprise" ? dessinerFormulaire({ cle }) : null;
  // La liste, posée après elle, la pousserait plus bas : les deux s'attendent.
  await Promise.all([document.getElementById("config-liste").pose, posee]);
  // Sans glisser : un glissement qui dure passerait par-dessus celui qui mène ensuite à la case (`allerAuManque`).
  document.getElementById("config-formulaire").scrollIntoView();
}

/* La fiche que le formulaire montre en ce moment : une réponse de la route `fiche` qui arrive pour une autre ne se
 * dessine pas (`ouvrirLaFicheRendue`). */
let FICHE_COURANTE = null;

