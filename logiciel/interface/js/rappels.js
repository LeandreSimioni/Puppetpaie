/* Les rappels de l'ouverture, « Pour démarrer », aller à ce qui manque. */
"use strict";

/* LA BOÎTE DE L'OUVERTURE : la route `rappels` la rend, en boîte (les messages de l'éditeur, ce qui est dû, ce mois-ci,
 * l'année qui vient, et « Pour démarrer » dessous), et le dessinateur commun la pose. Elle ne s'ouvre que s'il y a
 * quelque chose à montrer (`ouvrir_a_l_ouverture`). `lu(route)` : la lecture de l'ouverture (js/demarrage.js : tout
 * arrive d'un coup) ; sans elle, on demande. */
async function montrerRappels(lu = api) {
  let r;
  try { r = await lu(PORTES.rappels); } catch (e) { dire(e, "erreur"); return; }
  if (!r.ouvrir_a_l_ouverture || dejaMontres(r)) return;
  // « Pour démarrer », dessous, lu avec l'ouverture ; son refus, il le redemande et le dit à sa place.
  if (lu !== api) try { LUES_D_AVANCE.set(PORTES.pour_demarrer, await lu(PORTES.pour_demarrer)); } catch (e) { /* redemandé dessous */ }
  ouvrirLEcranEnBoite({ route: PORTES.rappels, charge: {} }, { lu: r });
}

/* UNE FOIS, PUIS PLUS : la boîte s'ouvre à l'ouverture du logiciel ; la page rechargée pendant qu'il tourne ne la rouvre
 * pas tant qu'elle dirait la même chose. La mémoire est celle de la fenêtre (`sessionStorage`) : le logiciel rouvert la
 * montre de nouveau. */
function dejaMontres(r) {
  const cle = "rappels-montres";
  const empreinte = JSON.stringify(r);
  try {
    if (sessionStorage.getItem(cle) === empreinte) return true;
    sessionStorage.setItem(cle, empreinte);
  } catch (e) {
    // Le navigateur refuse sa mémoire : la boîte s'ouvre, et le refus se dit.
    dire(e, "erreur");
  }
  return false;
}

/* « POUR DÉMARRER », en tête de Configuration › Employeur : l'écran que sa route rend, posé par le dessinateur commun. */
function peindreDemarrage(conteneur) {
  poserLEcranDessous(conteneur, { route: PORTES.pour_demarrer, charge: {} });
}

/** Aller à ce qui manque : l'onglet, puis la case (son tiroir ouvert, le
 *  curseur dedans). Les organismes ont leur onglet ; ce qui se dit sur la
 *  fiche d'un salarié ou d'un spectacle (`salarie`, `spectacle`, du moteur)
 *  ouvre sa fiche. `partie` : la case de sa structure qui manque, quand le
 *  moteur la nomme ; le curseur y va. */
async function allerAuManque(champ, onglet, nom, cle, partie) {
  if (!document.getElementById("voile").classList.contains("cachee")) {
    if (!(await quitterLEcran(document.getElementById("boite")))) return;
    fermerBoite();
  }
  // Déjà dans la configuration : on n'y retourne pas. Recliquer l'onglet
  // redessinait la fiche et, sur une fiche en cours de saisie, ouvrait « Vous
  // avez modifié cette fiche » — suivre un manque après l'autre sans
  // enregistrer entre deux ne doit rien demander.
  if (document.getElementById("vue-configuration").classList.contains("cachee")) {
    document.querySelector('.onglets button[data-vue="configuration"]').click();
  }
  const fiche = nom || onglet || "entreprise";
  if (nom) await ouvrirFicheImportee(nom, cle);
  else {
    const sous = document.querySelector(`.sous-onglets button[data-fiche="${fiche}"]`);
    if (sous && !sous.classList.contains("actif")) sous.click();
  }
  if (!champ) return;
  const trouver = () => document.querySelector(`#config-formulaire .case[data-cle="${CSS.escape(champ)}"]`);
  // La fiche arrive par sa route (`fiche`), aussi longue qu'elle soit à répondre : on attend que la case soit posée.
  // La fiche d'un salarié ou d'un spectacle est déjà posée (`ouvrirFicheImportee` l'attend) ; celle de l'Employeur,
  // que l'onglet redessine, se pose quand sa route répond.
  if (!(await attendre(trouver, 15000))) return;
  // Une case de route porte sa clé sur son libellé : le curseur va dans sa case.
  const caseDuManque = trouver();
  if (!caseDuManque) return;
  const dans = partie ? caseDuManque.querySelector(`[data-partie="${CSS.escape(partie)}"]`) : null;
  const x = (dans || caseDuManque).querySelector("[data-case]");
  const c = (x && zoneDeLaCase(x)) || caseDuManque;
  const tiroir = c.closest("details");
  if (tiroir) tiroir.open = true;
  c.scrollIntoView({ block: "center" });
  c.focus({ preventScroll: true });
}
document.addEventListener("click", (e) => {
  const b = e.target.closest && e.target.closest("[data-manque-onglet]");
  if (!b) return;
  e.preventDefault();
  allerAuManque(b.dataset.manqueChamp, b.dataset.manqueOnglet, b.dataset.manqueFiche, b.dataset.manqueCle, b.dataset.manquePartie);
});

/* L'ÉTAPE D'UN RANG MÈNE AILLEURS (le geste d'un rappel : « Vérifier et envoyer ») : tout écran qui porte une saisie non
 * enregistrée se quitte d'abord (la boîte, et ce qui est dessous), avant d'ouvrir l'onglet Engagements sur son mois, dont
 * le gestionnaire ne redemande alors rien ; puis l'étape s'ouvre d'après sa route (`ouvrirGeste`). */
async function agirSurRappel(r) {
  if (!(await quitterLEcran())) return;
  fermerBoite();
  const mois = r.action && r.action.charge.mois;
  if (mois) {
    document.querySelector('.onglets button[data-vue="paie"]').click();
    await chargerMois(mois);
  }
  return ouvrirGeste(r.action, mois, r);
}
