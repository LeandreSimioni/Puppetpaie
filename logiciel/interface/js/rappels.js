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
  return poserLEcranDessous(conteneur, { route: PORTES.pour_demarrer, charge: {} });
}

/** Aller à ce qui manque : l'onglet, puis la case (son tiroir ouvert, le
 *  curseur dedans). Les organismes ont leur onglet ; ce qui se dit sur la
 *  fiche d'un salarié ou d'un spectacle (`salarie`, `spectacle`, du moteur)
 *  ouvre sa fiche. `partie` : la case de sa structure qui manque, quand le
 *  moteur la nomme ; le curseur y va. `lien` : ce qu'on a cliqué pour partir ; le retour ramène là où il est
 *  (`poserLeRetour`). */
async function allerAuManque(champ, onglet, nom, cle, partie, lien) {
  const configurationCachee = document.getElementById("vue-configuration").classList.contains("cachee");
  const fiche = nom || onglet;
  const surPlace = !configurationCachee && fiche === FICHE_ACTIVE && (!nom || (cle || null) === CLE_ACTIVE);
  // La page qu'on quitte se demande avant de partir ; la boîte, elle, se garde telle qu'on l'a laissée.
  if (!surPlace && !(await quitterLEcran(document.querySelector("main")))) return;
  quitterLeRefus(lien);
  prendreLeRetour(lien, surPlace);
  // Le message suivi par son lien a fait son travail.
  if (lien.closest("#message")) lien.closest("#message").classList.add("cachee");
  // Déjà dans la configuration : on n'y retourne pas. Recliquer l'onglet
  // redessinait la fiche et, sur une fiche en cours de saisie, ouvrait « Vous
  // avez modifié cette fiche » — suivre un manque après l'autre sans
  // enregistrer entre deux ne doit rien demander.
  if (configurationCachee) document.querySelector('.onglets button[data-vue="configuration"]').click();
  if (!surPlace && nom) await ouvrirFicheImportee(nom, cle);
  else if (!surPlace) {
    const sous = document.querySelector(`.menu-configuration button[data-fiche="${fiche}"]`);
    if (sous && !sous.classList.contains("actif")) sous.click();
  }
  if (RETOUR) { RETOUR.laCase = null; RETOUR.fait = false; }
  poserLeRetour();
  if (!champ) return;
  const trouver = () => document.querySelector(`#config-formulaire .case[data-cle="${CSS.escape(champ)}"]`);
  // La fiche arrive par sa route (`fiche`), aussi longue qu'elle soit à répondre : on attend que la case soit posée.
  // La fiche d'un salarié ou d'un spectacle est déjà posée (`ouvrirFicheImportee` l'attend) ; celle de l'Employeur,
  // que l'onglet redessine, se pose quand sa route répond.
  if (!(await attendre(trouver, 15000))) return;
  // Ce qui se pose au-dessus de la fiche (la liste, « Pour démarrer ») la pousserait hors de l'écran : on l'attend.
  await document.getElementById("config-liste").pose;
  // Une case de route porte sa clé sur son libellé : le curseur va dans sa case.
  const caseDuManque = trouver();
  if (!caseDuManque) return;
  montrerLaCategorieDe(caseDuManque);
  const dans = partie ? caseDuManque.querySelector(`[data-partie="${CSS.escape(partie)}"]`) : null;
  const x = (dans || caseDuManque).querySelector("[data-case]");
  const c = (x && zoneDeLaCase(x)) || caseDuManque;
  const libelle = caseDuManque.querySelector(".case-libelle");
  if (RETOUR) RETOUR.laCase = libelle && libelle.firstChild && libelle.firstChild.textContent.trim();
  poserLeRetour();
  // Une case peut être dans un tiroir d'un tiroir : tous s'ouvrent.
  for (let d = c.closest("details"); d; d = d.parentElement.closest("details")) d.open = true;
  // Une case étalée dans la grille de sa fiche, ou faite de plusieurs, ne prend pas le curseur : son premier champ qui se voit.
  const champs = "input, select, textarea, button, [contenteditable]";
  const vise = c.matches(champs) && c.getClientRects().length ? c : [...(dans || caseDuManque).querySelectorAll(champs)].find((x) => x.getClientRects().length) || c;
  vise.scrollIntoView({ block: "center" });
  vise.focus({ preventScroll: true });
}
document.addEventListener("click", (e) => {
  const b = e.target.closest && e.target.closest("[data-manque-onglet]");
  if (!b) return;
  e.preventDefault();
  allerAuManque(b.dataset.manqueChamp, b.dataset.manqueOnglet, b.dataset.manqueFiche, b.dataset.manqueCle, b.dataset.manquePartie, b);
});

/* LE RETOUR : parti par un lien remplir une case ailleurs, on revient d'un clic là d'où l'on vient, tel qu'on l'a laissé
 * (l'onglet, la fiche, la boîte ouverte et ce qu'on y avait saisi, l'endroit de la page). La barre prend la place du bandeau
 * tant qu'on n'est pas revenu ; la croix la referme et laisse où l'on est, comme un clic sur un onglet. Un lien suivi depuis
 * la page où l'on est arrivé garde le premier départ ; suivi depuis une boîte ouverte sur elle, il en ajoute un : on revient
 * à la boîte, puis au premier (`avant`). `{ nom, vue, fiche, cle, categorie, defile, boite, laCase, fait, ecrit, avant }`, ou `null` :
 * `fait`, ce qu'on est venu remplir est enregistré ; `ecrit`, quelque chose l'a été depuis le départ. */
let RETOUR = null;

function prendreLeRetour(lien, surPlace) {
  const voile = document.getElementById("voile");
  const enBoite = !voile.classList.contains("cachee");
  if (!enBoite && (RETOUR || surPlace)) return;
  const onglet = document.querySelector(".onglets button.actif");
  const vue = onglet.dataset.vue;
  const enConfiguration = vue === "configuration";
  RETOUR = {
    nom: nomDuDepart(lien, enBoite, onglet), vue, laCase: null, fait: false, ecrit: false, boite: null,
    defile: document.querySelector("main").scrollTop, avant: RETOUR,
    fiche: enConfiguration ? FICHE_ACTIVE : null, cle: enConfiguration ? CLE_ACTIVE : null, categorie: enConfiguration ? CATEGORIE : null,
  };
  if (enBoite) {
    RETOUR.boite = mettreDeCote();
    voile.classList.add("cachee");
  }
}

/** Le nom de là d'où l'on part : l'écran nommé où est le lien, sinon la boîte ; la carte, sinon son mois ; sinon l'onglet. */
function nomDuDepart(lien, enBoite, onglet) {
  const ecran = lien.closest("[data-nom-ecran]");
  if (ecran) return ecran.dataset.nomEcran;
  const titre = enBoite && document.querySelector("#boite h3");
  if (titre) return titre.textContent.trim();
  if (onglet.dataset.vue === "paie") {
    const carte = lien.closest(".engagement");
    const nom = carte && carte.querySelector(".carte-nom");
    return (nom || document.getElementById("mois-nom")).textContent.trim();
  }
  const sous = onglet.dataset.vue === "configuration" && document.querySelector(".menu-configuration button[data-fiche].actif");
  return (sous || onglet).textContent.trim();
}

/** Dessiner la barre : le bouton dit ce qu'il fait, « Enregistrer et revenir » dès qu'une saisie attend, « Revenir à… »
 *  sinon ; puis ce qu'on est venu remplir, ou « Enregistré ». */
function poserLeRetour() {
  const barre = document.getElementById("retour");
  barre.hidden = !RETOUR;
  if (!RETOUR) return;
  const attend = saisieEnAttente(), fait = RETOUR.fait && !attend;
  barre.classList.toggle("fait", fait);
  barre.querySelector("[data-revenir]").innerHTML = attend ? `‹ ${echapper(motDe("enregistrer_et_revenir"))}`
    : `‹ <span class="retour-mot">${echapper(motDe("revenir_a"))} </span>« ${echapper(RETOUR.nom)} »`;
  barre.querySelector(".retour-dit").innerHTML = fait ? `<b>${echapper(motDe("enregistre"))}</b>`
    : RETOUR.laCase ? `<span class="retour-mot">${echapper(motDe("a_remplir_ici"))} </span><b>${echapper(RETOUR.laCase)}</b>` : "";
  const croix = barre.querySelector("[data-rester]");
  croix.title = motDe("rester_ici");
  croix.setAttribute("aria-label", motDe("rester_ici"));
}
SUIVEURS_DES_ECRANS.push(poserLeRetour);

/** Une route de la Configuration a écrit : la barre le dit. */
function direEnregistreAuRetour(route) {
  if (!RETOUR || !CATALOGUE[route] || ![...nomsDesPages().keys()].some((nom) => (CATALOGUE[route].ecran || "").startsWith(nom))) return;
  RETOUR.fait = true;
  for (let r = RETOUR; r; r = r.avant) r.ecrit = true;
  poserLeRetour();
}

/** Rester où l'on est : les boîtes mises de côté se referment pour de bon, avec celles qu'elles recouvraient (une boîte qui
 *  attendait une réponse remet la sienne une fois répondue). */
function lacherLeRetour() {
  let r = RETOUR;
  RETOUR = null;
  poserLeRetour();
  const voile = document.getElementById("voile");
  for (; r; r = r.avant) {
    if (!r.boite) continue;
    r.boite();
    fermerBoite();
    setTimeout(() => { while (!voile.classList.contains("cachee")) fermerBoite(); });
  }
}

async function revenir() {
  if (!RETOUR || !(await quitterLEcran(document, "enregistrer"))) return;
  const r = RETOUR;
  RETOUR = r.avant;
  poserLeRetour();
  await remontrerLaPage(r);
  if (r.boite) {
    r.boite();
    // Ce qu'on vient de remplir a pu changer ce que la boîte disait : elle se relit.
    const ecran = document.querySelector("#boite [data-ecran]");
    if (r.ecrit && ecran && ecran.relire) ecran.relire();
  }
  const page = document.querySelector("main");
  await attendre(() => page.scrollHeight >= r.defile + page.clientHeight, 3000);
  page.scrollTop = r.defile;
}

/* LES PAGES D'AVANT (`PLACES`, la dernière en dernier), et celle qu'on regarde (`PLACE`) : l'onglet et, dans la
 * Configuration, la page du menu, la fiche ouverte sous sa liste (`""` : une fiche neuve) et la catégorie de l'Employeur.
 * Une fiche que sa propre route rend y garde sa lecture (`ouvre`). Le « précédent » du navigateur y revient (`RECULER_LA_PAGE`). */
let PLACE = null;
const PLACES = [];
const memePlace = (a, b) => !!a && !!b && ["vue", "fiche", "cle", "categorie"].every((k) => a[k] === b[k]);

function placeOuverte() {
  const vue = document.querySelector(".onglets button.actif").dataset.vue;
  if (vue !== "configuration") return { vue, fiche: null, cle: null, categorie: null, ouvre: null };
  const categorie = document.querySelector("#menu-categories button.actif");
  return { vue, fiche: FICHE_ACTIVE, cle: FICHE_NEUVE ? "" : CLE_ACTIVE, categorie: categorie ? categorie.dataset.categorie : null,
    ouvre: CLE_ACTIVE && FICHE_COURANTE && FICHE_COURANTE.route ? FICHE_COURANTE : null };
}

/** Une page vient de s'ouvrir : celle d'avant se retient. Une fiche refermée sur sa liste n'est pas un pas en avant : le
 *  pas qui l'avait ouverte s'oublie. */
function suivreLaPlace() {
  const p = placeOuverte(), avant = PLACE;
  if (memePlace(p, avant)) return;
  PLACE = p;
  if (!avant) return;
  const memePage = avant.vue === p.vue && avant.fiche === p.fiche;
  // L'Employeur s'ouvre, puis sa route dit ses catégories : la même page.
  if (memePage && avant.cle === p.cle && !avant.categorie) return;
  if (memePage && avant.cle !== null && p.cle === null) {
    if (memePlace(PLACES.at(-1), p)) PLACES.pop();
  } else {
    // Une fiche neuve qu'on a quittée n'est plus là : on revient à sa liste.
    PLACES.push(avant.cle === "" ? { ...avant, cle: null } : avant);
    direUnPasDePlus();
  }
}

/** Montrer la page `p` (une `PLACE`, ou le départ d'un lien : `RETOUR`) ; les pages ouvertes après elle s'oublient. */
async function remontrerLaPage(p) {
  const rang = PLACES.findLastIndex((x) => memePlace(x, p));
  const vers = (vue) => {
    document.querySelector(`.onglets button[data-vue="${vue}"]`).click();
    return attendre(() => !document.getElementById(`vue-${vue}`).classList.contains("cachee"), 5000);
  };
  const enConfiguration = !document.getElementById("vue-configuration").classList.contains("cachee");
  if (p.vue !== "configuration") await vers(p.vue);
  else if (enConfiguration && p.fiche === FICHE_ACTIVE && p.cle === CLE_ACTIVE && !FICHE_NEUVE) { if (p.categorie) montrerLaCategorie(p.categorie); }
  else {
    if (!enConfiguration) await vers("configuration");
    if (p.ouvre) {
      await ouvrirUnePage(p.fiche, null, false);
      await ouvrirDeLaListe(p.ouvre);
    } else if (p.cle) await ouvrirFicheImportee(p.fiche, p.cle);
    else await ouvrirUnePage(p.fiche, p.categorie, false);
  }
  if (rang >= 0) PLACES.length = rang;
  PLACE = placeOuverte();
}

/** Reculer d'une page : le départ d'un lien suivi d'abord (`revenir`), puis la page d'avant, puis la liste des compagnies
 *  (le « précédent » du navigateur, dans la démo), par la maison du bandeau. Une saisie non enregistrée se
 *  demande ; rester, c'est avoir répondu. */
RECULER_LA_PAGE = async () => {
  if (RETOUR) { await revenir(); return true; }
  const p = PLACES.at(-1);
  if (!p) {
    if (!document.body.classList.contains("accueil-possible")) return false;
    document.getElementById("fenetre-accueil").click();
    return true;
  }
  if (await quitterLEcran()) await remontrerLaPage(p);
  return true;
};
suivreLaPlace();
document.querySelector("#retour [data-revenir]").onclick = revenir;
document.querySelector("#retour [data-rester]").onclick = lacherLeRetour;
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
