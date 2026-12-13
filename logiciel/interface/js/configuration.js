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
  b.onclick = async () => {
    if (!(await quitterLEcran())) return;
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

function dessinerConfig() {
  // Une fiche que la route `fiche` n'a pas encore rendue ne se pose plus : c'est ce dessin qui occupe l'écran.
  FICHE_COURANTE = null;
  const liste = document.getElementById("config-liste");
  // L'encart de suppression suit la fiche Employeur : il ne se pose qu'avec elle (`ouvrirLaFicheRendue`), sinon il
  // s'affiche seul en haut le temps que la route `fiche` réponde.
  const suppression = document.getElementById("config-suppression");
  if (suppression) suppression.innerHTML = "";
  // Avancé : la place du sous-onglet ouvert (`data-place`), ses routes sans écran dessiné.
  const avance = document.getElementById("config-avance");
  avance.dataset.auto = document.querySelector(`.sous-onglets button[data-fiche="${FICHE_ACTIVE}"]`).dataset.place;
  dessinerAvance(avance);
  // Un sous-onglet dont une route rend l'écran (sa fiche : `affichage: "rendu"`, sa place) : le dessinateur le pose ; la
  // liste des salariés ou des spectacles ouvre sa fiche dessous (`quandOuvre`). La fiche ouverte reste.
  const rendu = routeQuiRend(avance.dataset.auto);
  if (rendu) {
    if (!CLE_ACTIVE && !FICHE_NEUVE) document.getElementById("config-formulaire").innerHTML = "";
    liste.quandOuvre = ouvrirDeLaListe;
    liste.quandPose = () => marquerLaListe(liste);
    dessinerLEcranRendu(liste, rendu);
    return;
  }
  liste.innerHTML = "";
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
  // Un numéro que l'import a lu peut être archivé : la liste s'ouvre avec les archivées, comme si on avait coché la case.
  const liste = document.getElementById("config-liste");
  const rendu = routeQuiRend(document.querySelector(`.sous-onglets button[data-fiche="${nom}"]`).dataset.place);
  if (rendu) (liste.lectures ||= {})[rendu.nom] = { ...(liste.lectures[rendu.nom] || {}), archives: true };
  dessinerConfig();
  if (nom !== "entreprise") dessinerFormulaire({ cle });
  document.getElementById("config-formulaire").scrollIntoView({ behavior: "smooth" });
}

/* La fiche que le formulaire montre en ce moment : une réponse de la route `fiche` qui arrive pour une autre ne se
 * dessine pas (`ouvrirLaFicheRendue`). */
let FICHE_COURANTE = null;

/* CE QU'UN SPECTACLE, OU UN SALARIÉ, A COÛTÉ DANS L'ANNÉE.
 * L'éditeur : « si un administrateur veut savoir combien un de ses
 * spectacles lui a coûté dans l'année, il faut qu'il le trouve
 * facilement ». La réponse était dans Exports, un état parmi vingt-deux ;
 * elle est en tête de la fiche. Le calcul est celui du livre de
 * paie (route « couts ») : une fois par année et par séance, oublié dès
 * qu'une saisie s'enregistre. */
const COUTS = {};
function coutsDe(annee) {
  if (!COUTS[annee]) COUTS[annee] = api("couts", { annee });
  return COUTS[annee];
}
function oublierCouts() { Object.keys(COUTS).forEach((k) => delete COUTS[k]); }

async function peindreCoutAnnee() {
  const el = document.querySelector("#config-formulaire .cout-annee");
  if (!el) return;
  const an = anneeDuJour();
  const ligne = (r, annee) => {
    const d = r[el.dataset.cote][el.dataset.coutDe];
    // La route ne rend que les lignes qui disent quelque chose.
    if (!d) return "";
    return `<div><b>${annee}</b> : ${echapper(d.phrase)}</div>`;
  };
  el.innerHTML = `<span class="discret">${aideDe("cout_attente")}</span>`;
  // Chaque année répond pour elle : un refus se dit à la place de son coût, sans cacher l'autre, et cette année se
  // redemande à la prochaine fiche ouverte.
  const lues = await Promise.allSettled([coutsDe(an), coutsDe(an - 1)]);
  if (!el.isConnected) return;
  el.innerHTML = [an, an - 1].map((annee, i) => {
    const l = lues[i];
    if (l.status === "fulfilled") return ligne(l.value, annee);
    delete COUTS[annee];
    return `<div><b>${annee}</b> : <span class="discret">${echapper(l.reason.message)}</span></div>`;
  }).join("");
}

/* SUPPRIMER LA COMPAGNIE , sous la fiche Employeur. Le moteur dit si elle se supprime
   (`supprimable` de la route `etat` : jamais une fictive livrée, qui se remet à zéro) et ce que la boîte demande
   (`compagnie-supprimer`, sans `confirme`) : ce qui sera effacé ; une compagnie réelle, le rappel de la conservation des
   bulletins, la sauvegarde si un Drive est lié, puis le mot de passe du logiciel (le popup de chaque acte qui engage,
   `demanderMotDePasse`). La même route, confirmée, supprime ; la page revient à l'accueil. */
function dessinerSuppression() {
  const zone = document.getElementById("config-suppression");
  if (!zone) return;
  if (FICHE_ACTIVE !== "entreprise" || !ETAT || !ETAT.supprimable) { zone.innerHTML = ""; return; }
  zone.innerHTML = `<div class="encart attention suppression-compagnie">
      <b>Supprimer la compagnie</b>
      ${echapper(ETAT.suppression)}
      <div class="actions"><button type="button" class="secondaire alerte" id="supprimer-compagnie">Supprimer la compagnie</button></div>
    </div>`;
  document.getElementById("supprimer-compagnie").onclick = boiteSuppression;
}

async function boiteSuppression() {
  let q;
  try { q = await api("compagnie-supprimer"); }
  catch (e) { dire(e, "erreur"); return; }
  // Une compagnie qui ne se supprime pas : le moteur dit pourquoi.
  if (!q.genre) { dire(q.phrase, "erreur"); return; }
  const reelle = q.genre === "reelle";
  const s = q.sauvegarde;
  const sauvegarde = reelle && s && s.liee
    ? `<p>${echapper(s.phrase)}</p>
       <p><button type="button" class="secondaire" id="sup-sauvegarder">Sauvegarder maintenant</button>
       <span class="discret" id="sup-sauvegarde-etat"></span></p>`
    : "";
  ouvrirBoite(`<h3>${echapper(q.titre_dit)}</h3>
    <p>${echapper(q.avertissement)}</p>
    ${reelle ? `<p>${echapper(q.conservation)}</p>` : ""}
    ${sauvegarde}
    <p class="erreur" id="sup-erreur"></p>
    <div class="actions">
      <button type="button" class="secondaire" id="sup-annuler">Annuler</button>
      <button type="button" class="secondaire alerte" id="sup-confirmer">Supprimer définitivement</button>
    </div>`);
  document.getElementById("sup-annuler").onclick = fermerBoite;
  const bSauve = document.getElementById("sup-sauvegarder");
  if (bSauve) bSauve.onclick = async () => {
    const etat = document.getElementById("sup-sauvegarde-etat");
    bSauve.disabled = true;
    etat.textContent = "…";
    try {
      const v = await api("sauvegarde-maintenant");
      etat.textContent = v.phrase;
    } catch (e) { etat.innerHTML = htmlDuRefus(e); }
    bSauve.disabled = false;
  };
  document.getElementById("sup-confirmer").onclick = async () => {
    let mdp = "";
    if (q.demande) {
      mdp = await demanderMotDePasse(q.demande);
      if (mdp === null) return;
    }
    try {
      await api("compagnie-supprimer", { confirme: true, ...(mdp ? { motdepasse: mdp } : {}) });
      location.replace("/");
    } catch (e) { document.getElementById("sup-erreur").innerHTML = htmlDuRefus(e); }
  };
}
