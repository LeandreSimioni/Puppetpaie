/* La configuration : la liste, l'importation, metiers, AT/MP, sante ; les écrans qu'une route rend (`js/avance.js`). */
"use strict";

/* =======================================================================
   CONFIGURATION
   ===================================================================== */
let FICHE_ACTIVE = "entreprise";
let CLE_ACTIVE = null;
/* Une fiche neuve est ouverte : `dessinerConfig` ne l'efface pas. */
let FICHE_NEUVE = false;

document.querySelectorAll(".sous-onglets button[data-fiche]").forEach((b) => {
  b.onclick = async (ev) => {
    if (!(await quitterLEcran())) return;
    if (ev.isTrusted) lacherLeRetour();
    document.querySelectorAll(".sous-onglets button[data-fiche]").forEach((x) => x.classList.remove("actif"));
    b.classList.add("actif");
    if (FICHE_ACTIVE !== b.dataset.fiche) FICHE_NEUVE = false;
    FICHE_ACTIVE = b.dataset.fiche;
    CLE_ACTIVE = null;
    dessinerConfig();
  };
});

/* L'onglet « Configuration » s'ouvre toujours sur l'Employeur (js/tuyau.js, la navigation) : le sous-onglet qui se
 * dessine ensuite. */
function revenirALEmployeur() {
  document.querySelectorAll(".sous-onglets button[data-fiche]").forEach((x) => x.classList.toggle("actif", x.dataset.fiche === "entreprise"));
  FICHE_ACTIVE = "entreprise";
  CLE_ACTIVE = null;
  FICHE_NEUVE = false;
}

/* La place du sous-onglet ouvert (`data-place`), telle que les fiches des routes la nomment. */
function placeDuSousOnglet() {
  return document.querySelector(`.sous-onglets button[data-fiche="${FICHE_ACTIVE}"]`).dataset.place;
}

function dessinerConfig() {
  // Une fiche que la route `fiche` n'a pas encore rendue ne se pose plus : c'est ce dessin qui occupe l'écran.
  FICHE_COURANTE = null;
  const liste = document.getElementById("config-liste");
  // Un sous-onglet dont une route rend l'écran (sa fiche : `affichage: "rendu"`, la place du sous-onglet, `data-place`) :
  // le dessinateur le pose ; la liste des salariés ou des spectacles ouvre sa fiche dessous (`quandOuvre`). La fiche
  // ouverte reste.
  const rendu = routeQuiRend(placeDuSousOnglet());
  if (rendu) {
    if (!CLE_ACTIVE && !FICHE_NEUVE) document.getElementById("config-formulaire").innerHTML = "";
    liste.quandOuvre = ouvrirDeLaListe;
    liste.quandPose = () => marquerLaListe(liste);
    dessinerLEcranRendu(liste, rendu);
    return;
  }
  oublierLEcranRendu(liste);
  peindreDemarrage(liste);
  CLE_ACTIVE = null;
  // La fiche de l'Employeur, telle que la route `fiche` la rend.
  dessinerFormulaire({});
}

/* CE QUE LA LISTE OUVRE (`ouvre` d'un rang, `ouvrir` de l'écran : la route `fiche` et sa charge) : la fiche, sous la
 * liste, telle que la route la rend sur cette charge, après avoir demandé de quitter celle qui est ouverte. */
async function ouvrirDeLaListe(o) {
  const cle = o.charge.cle || null;
  if ((cle !== CLE_ACTIVE || !cle) && !(await quitterLEcran())) return;
  CLE_ACTIVE = cle;
  FICHE_NEUVE = !cle;
  marquerLaListe(document.getElementById("config-liste"));
  dessinerFormulaire({ cle, charge: o.charge });
  document.getElementById("config-formulaire").scrollIntoView({ behavior: "smooth" });
}

/* La ligne de la liste qui ouvre la fiche `cle` (ce que le rang ouvre : `ouvre`, posé par le dessinateur). */
const ligneDeLaFiche = (liste, cle) => [...liste.querySelectorAll(".rang")].find((r) => r.ouvre && r.ouvre.charge.cle === cle);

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
   « Importer » reprend d'un geste, et se rejoue ; l'aperçu (sous « Avancé »)
   dit, sans rien écrire, ce qui serait créé et ce que les DSN disaient
   autrement que les fiches. Une fiche existante reçoit seulement ce qui y est vide ou « A COMPLETER »
   (`import::completer`) ; tout champ rempli fait foi, l'écart
   est signalé, un changement se date à la main.

   L'écran se rend par sa route (`importation-etat`), que le dessinateur pose. */


/* Ouvrir, dans Configuration, la fiche `nom` (`cle` : laquelle ; l'Employeur n'en a pas). */
async function ouvrirFicheImportee(nom, cle) {
  if (!(await quitterLEcran())) return;
  document.querySelectorAll(".sous-onglets button[data-fiche]").forEach((x) => x.classList.toggle("actif", x.dataset.fiche === nom));
  FICHE_ACTIVE = nom;
  CLE_ACTIVE = nom === "entreprise" ? null : cle;
  FICHE_NEUVE = false;
  // Un numéro que l'import a lu peut être archivé : la liste s'ouvre cette fois avec les archivées montrées.
  document.getElementById("config-liste").lectureUnique = { archives: true };
  dessinerConfig();
  // La fiche ouverte arrive par sa route : qui l'a demandée attend qu'elle soit posée (`allerAuManque`).
  const posee = nom !== "entreprise" ? dessinerFormulaire({ cle }) : null;
  document.getElementById("config-formulaire").scrollIntoView({ behavior: "smooth" });
  await posee;
}

/* La fiche que le formulaire montre en ce moment : une réponse de la route `fiche` qui arrive pour une autre ne se
 * dessine pas (`ouvrirLaFicheRendue`). */
let FICHE_COURANTE = null;

