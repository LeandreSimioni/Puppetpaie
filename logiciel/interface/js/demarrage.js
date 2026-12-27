/* Le demarrage : demarrer, finir le chargement ; la fenetre PuppetPaie, le bouton Accueil. Charge en dernier. */
"use strict";

/* =======================================================================
   DEMARRAGE
   =======================================================================
   LA PAGE SE VOIT TOUT DE SUITE, éclaircie, le signe du travail dessus et la
   boîte de bienvenue devant ; elle se remplit d'un coup. UNE demande,
   `demarrage`, une route comme les autres (`etat_garde`) : tout ce que la page lit en
   s'ouvrant, juste — l'accueil, le mois à ouvrir et son écran,
   les rappels, ce qui manque pour démarrer, les conseils, les signalements. Ce qu'elle lit est écrit : chaque geste qui écrit l'a
   tenu à jour avant de rendre la main. La veille se lit à la fenêtre. */

/** Une lecture de l'ouverture : son résultat, ou son refus levé (comme `api`). */
function lectureDe(o, route) {
  return structuredClone(lireReponse(o.lectures[route]));
}

/** L'état lu (`etat`), et le bandeau qui le dit : le seul endroit où la page
 *  le pose, pour que le bandeau ne parle jamais d'un état d'avant. */
function poserEtat(etat) {
  ETAT = etat;
  // Une compagnie fictive : ses boutons qui envoient disent « simulé » (interface.css, `.envoi`).
  document.body.classList.toggle("fictive", !!(etat && etat.simulation));
  peindreEtatGlobal();
  poserLeRondDeLAssistant(etat.assistant);
  return ETAT;
}
/** APRÈS UNE ÉCRITURE, ET D'ELLE SEULE (`appelerMoteur`, la seule porte qui l'appelle) : l'état relu, une fois. Un
 *  clic qui lit ne relit rien. */
async function relireEtatApresUneEcriture() {
  poserEtat(await appelerMoteur(PORTES.etat));
}

/** Le bandeau : le nom de la compagnie ouverte (`compagnie` de la route etat), et rien d'autre ; qui en gère
 *  plusieurs sait dans laquelle il est. */
function peindreEtatGlobal() {
  const c = ETAT.bandeau;
  const html = c.compagnie ? `<div><strong>${echapper(c.compagnie)}</strong></div>` : "";
  const el = document.getElementById("etat-global");
  if (el.dataset.peint !== html) { el.dataset.peint = html; el.innerHTML = html; }
}


async function demarrer() {
  const plan = await appelerMoteur("plan-des-routes", {});
  CATALOGUE = Object.fromEntries(plan.routes.map((f) => [f.nom, f]));
  PORTES = plan.portes;
  poserLeMenuDeLaConfiguration(plan.menu);
  const compagnie = appelerMoteur(PORTES.demarrage, {});
  const bienvenue = await souhaiterLaBienvenue(compagnie);
  const o = await compagnie;
  AUJOURDHUI = o.aujourdhui;
  poserEtat(lectureDe(o, PORTES.etat));
  if (window.poserAuteur) window.poserAuteur(ETAT.auteur);
  try { dessinerVeille((await fenetre("veille")).etat); } catch (e) { direLeRefusDuSuivi("veille", e); }
  try { dessinerPastilleReponses(lireReponse(o.signalements)); } catch (e) { dire(e, "erreur"); }
  if (window.miseAJourLire) window.miseAJourLire();
  // Le conseil du jour, quand la compagnie a coché l'option : il ne retient rien.
  // Une lecture refusée se dit, et les conseils ne se montrent pas.
  try { dessinerConseils(lectureDe(o, PORTES.conseil_du_jour)); } catch (e) { dire(e, "erreur"); }

  // LE MOIS À OUVRIR, le moteur le dit (`mois-a-ouvrir`, et le mois du jour
  // sans lui) : le mois en cours, sauf un mois passé dont une étape n'est pas
  // verte. Son écran est arrivé avec l'ouverture. La page rechargée revient au mois où l'on travaillait (`moisRetenu`),
  // qui se lit par la route `mois`.
  const mois = moisRetenu() || o.mois;
  if (mois === o.mois) poserLeMois(o.mois, o.ecran);
  await chargerMois(mois);
  finirChargement();

  ouvrirCeQuiAttend(o, bienvenue);

  // Le travail de fond : on le regarde toutes les minutes. C'est une lecture
  // d'etat en memoire cote serveur, elle ne coute rien -- surtout pas un
  // appel a Google ou a net-entreprises, qui n'ont lieu que dans le fil de
  // la veille, a son rythme a lui.
  setInterval(suivreVeille, 60000);
  // Les routes que la ligne de commande fait servir par la fenêtre (`suivreLesRoutesServies`), à mesure qu'elle les
  // sert ; la démo n'a pas de ligne de commande.
  if (window.pywebview.api.servies) suivreLesRoutesServies();
}

/** LA BOÎTE DE BIENVENUE (la route `bienvenue`), le seul endroit où l'éditeur parle : elle s'ouvre tout de suite quand il a
 *  quelque chose à dire, devant la page qui se remplit et le signe du travail ; ce que la compagnie a à faire se pose
 *  dessous quand elle est prête (`compagnie`, la promesse de `demarrage`). Rend ce qui l'ouvre ensuite ; rien, elle s'est
 *  ouverte. */
async function souhaiterLaBienvenue(compagnie) {
  let r;
  try { r = await appelerMoteur(PORTES.bienvenue, {}); } catch (e) { dire(e, "erreur"); }
  const ouvrir = () => {
    LUES_D_AVANCE.set(PORTES.rappels, compagnie.then((o) => {
      const rappels = lectureDe(o, PORTES.rappels);
      // Ce que l'écran pose sous lui, lu avec lui ; un refus, il le redemande et le dit à sa place.
      for (const { route } of rappels.dessous || []) if (o.lectures[route]) try { LUES_D_AVANCE.set(route, lectureDe(o, route)); } catch (e) { /* redemandé dessous */ }
      return rappels;
    }));
    ouvrirLEcranEnBoite({ route: PORTES.bienvenue, charge: {} }, { lu: r });
  };
  if (!r || !r.ouvrir_a_l_ouverture || dejaMontre("bienvenue-montree", r)) return ouvrir;
  ouvrir();
  return null;
}

/** Ce qui s'ouvre avec la compagnie `o` (`demarrage`) ; `bienvenue` : ce qui ouvre la boîte de bienvenue, si elle ne s'est
 *  pas déjà ouverte. */
function ouvrirCeQuiAttend(o, bienvenue) {
  // UNE COMPAGNIE QUI COMMENCE PAR L'IMPORT (`commencer_par_l_import`, du
  // moteur) : la page s'ouvre sur lui et son guide ; ce qui manque pour
  // démarrer n'ouvre pas la boîte : cela se dit après lui, sous ce qu'il a repris.
  if (ETAT.commencer_par_l_import) {
    document.querySelector('.onglets button[data-vue="configuration"]').click();
    const sous = document.querySelector('.menu-configuration button[data-fiche="importer"]');
    if (sous) sous.click();
    return;
  }
  // Ce que la compagnie a à faire ouvre la boîte : la DSN du mois d'avant, la clôture en janvier.
  let r;
  try { r = lectureDe(o, PORTES.rappels); } catch (e) { dire(e, "erreur"); return; }
  if (r.ouvrir_a_l_ouverture && !dejaMontre("rappels-montres", r) && bienvenue) bienvenue();
}

/** La page est prête : on la touche (index.html, #chargement). En cas d'échec aussi : elle dit pourquoi. */
function finirChargement() {
  const v = document.getElementById("chargement");
  if (v) v.remove();
  window.direPeinte();
}

demarrer().catch((e) => {
  finirChargement();
  dire(e, "erreur");
});

/* UNE VALEUR D'UNE FICHE QUI NE SE LIT PLUS : ce qui la demande refuse là où il tombe, avec le geste qui ouvre la
   demande (`redire` : la pièce à part d'un refus, une carte à compléter, un rang), et ce geste seul l'ouvre.
   La boîte lit la route et la charge que ce geste porte (`redire.route`, `redire.charge`), et montre la première valeur
   qu'elle rend — sa phrase, sa case dessinée comme dans sa fiche (`caseDeRoute`) — et la redit par `enregistrer-fiche`,
   avec la charge que la route donne : la case saisie, ou vide exprès. Puis la suivante ; quand il n'en reste aucune, la
   page se recharge. Elle se pose par-dessus la boîte ouverte, qui revient quand elle se ferme (`mettreDeCote`). Elle se
   ferme comme toute boîte : on continue de regarder ; une case saisie et pas enregistrée se demande d'abord
   (`demanderSiEnregistrer`, par `retenirLEcran`). */
let DEMANDE_MONTREE = false;
document.addEventListener("click", (e) => {
  const b = e.target.closest && e.target.closest("[data-redire]");
  if (!b) return;
  e.preventDefault();
  e.stopPropagation();
  quitterLeRefus(b);
  montrerLaDemande({ route: b.dataset.route, charge: JSON.parse(b.dataset.charge) });
}, true);
async function montrerLaDemande(geste) {
  if (DEMANDE_MONTREE) return;
  DEMANDE_MONTREE = true;
  let d;
  try { d = await appelerMoteur(geste.route, geste.charge); } catch (e) { DEMANDE_MONTREE = false; dire(e, "erreur"); return; }
  if (!d.valeurs.length) { window.rouvrirLaPage(); return; }
  const v = d.valeurs[0];
  const dessous = mettreDeCote();
  ouvrirBoite(`
    <h3>${echapper(d.titre)}</h3>
    <p>${enPhrase(v.phrase)}</p>
    <div id="redire-case">${v.case ? caseDeRoute(v.case) : ""}</div>
    <div id="redire-dit"></div>
    <div class="actions">
      <button class="secondaire" id="redire-vide">${echapper(d.vide)}</button>
      ${v.case ? `<button class="primaire" id="redire-ok">${echapper(d.enregistrer)}</button>` : ""}
    </div>`, () => { DEMANDE_MONTREE = false; if (dessous) dessous(); });
  const boite = document.getElementById("boite");
  const bloc = document.getElementById("redire-case");
  brancherLesCases(bloc);
  const dit = document.getElementById("redire-dit");
  let confirme = false;
  const redire = async (valeur) => {
    const charge = { ...v.enregistrer, changements: [{ case: v.cle, valeur }] };
    if (confirme) charge.confirme = true;
    let r;
    try { r = await appelerMoteur(PORTES.enregistrer_fiche, charge); } catch (e) {
      // Son refus, sans le geste qui ouvre la demande : c'est elle qui est ouverte.
      const refus = refusDe(e);
      dit.innerHTML = `<div class="encart erreur">${htmlDuRefus(refus)}</div>`;
      return false;
    }
    // Un avertissement (une phrase à confirmer) : rien n'est écrit ; « Confirmer » renvoie la même charge, confirmée.
    if (r.avertissement) {
      dit.innerHTML = r.phrases.map((p) => `<p class="note">${enPhrase(p)}</p>`).join("");
      confirme = true;
      const ok = document.getElementById("redire-ok");
      if (ok) ok.textContent = d.confirmer;
      return false;
    }
    fermerBoite();
    montrerLaDemande(geste);
    // La demande suivante est ouverte : quitter ne la referme pas.
    return ENREGISTRE_PUIS_SUITE;
  };
  const saisie = () => {
    const x = bloc.querySelector("[data-case]");
    // Une case à cocher dit oui ou non telle qu'elle est ; toute autre, ce que sa forme lit.
    const lu = x.dataset.forme === "oui_non" ? x.checked : lireLaCase(x);
    return lu === undefined ? null : lu;
  };
  document.getElementById("redire-vide").onclick = () => redire(null);
  const ok = document.getElementById("redire-ok");
  if (ok) {
    ok.onclick = () => redire(saisie());
    // QUITTER SANS ENREGISTRER SE DEMANDE : la case saisie est un écran retenu ; « enregistrer » la redit.
    retenirLEcran(bloc, { enregistrer: () => redire(saisie()) });
  }
}

/* LA FENETRE PUPPETPAIE, SANS BARRE NOIRE. La
   fenetre n'a pas de bordure systeme : le bandeau EST sa barre de titre. Son
   cadre (`fenetre/src/cadre.js`, pose par la fenetre dans chaque page) donne
   `window.fenetrePuppetPaie` : les trois boutons lui parlent, le bandeau se
   tire (`fenetre-tire`) et un double-clic agrandit. Dans un navigateur, il
   n'existe pas : `body` n'a pas la classe `fenetre` et rien ne s'affiche. */
function fenetreNative() {
  const api = window.pywebview && window.pywebview.api;
  // L'ACCUEIL DES COMPAGNIES : le serveur de la fenetre le
  // propose (`pywebview.api.accueil`, la cale du moteur), dans la fenetre
  // comme dans le navigateur.
  if (api && typeof api.accueil === "function" && !document.body.classList.contains("accueil-possible")) {
    boutonAccueil(api);
  }
  const f = window.fenetrePuppetPaie;
  if (!f || document.body.classList.contains("fenetre")) return;
  document.body.classList.add("fenetre");
  document.querySelector(".bandeau").classList.add("fenetre-tire");
  document.getElementById("fenetre-reduire").onclick = () => f.reduire();
  document.getElementById("fenetre-agrandir").onclick = () => f.agrandir();
  // Fermer, par ce bouton comme par le systeme (Alt+F4, la barre des
  // taches), passe par `avantDeQuitter` : la question d'une saisie non
  // enregistree, puis ce qui attend encore s'enregistre (la saisie
  // s'enregistre une seconde apres la derniere frappe).
  f.tenirLaFermeture(avantDeQuitter);
  document.getElementById("fenetre-fermer").onclick = () => f.fermer();
  // Agrandie, le bouton du milieu restaure : il le montre.
  const milieu = document.getElementById("fenetre-agrandir");
  const suivre = async () => {
    const agrandie = await f.agrandie();
    milieu.innerHTML = agrandie ? "&#x2750;" : "&#x25A1;";
    milieu.title = agrandie ? milieu.dataset.titreAgrandie : milieu.dataset.titre;
  };
  window.addEventListener("resize", suivre);
  suivre();
}
/* Avant de quitter la page (fermer la fenêtre, revenir aux compagnies,
   redémarrer pour mettre à jour : js/mise-a-jour.js) : un écran qui porte une
   saisie non enregistrée se quitte d'abord (`quitterLEcran` : enregistrer,
   jeter, ou rester), puis ce qui attend encore s'enregistre. Faux si l'on
   reste ou si l'enregistrement est refusé : le message est à l'écran, et
   partir perdrait ce qu'on vient de taper. */
async function avantDeQuitter() {
  if (!(await quitterLEcran())) return false;
  clearTimeout(MINUTEUR_SAISIE);
  await enregistrerSaisie();
  const ecrit = toutEstEcrit();
  // On quitte la compagnie : la prochaine ouverture prend le mois que le moteur dit.
  if (ecrit) oublierLeMoisRetenu();
  return ecrit;
}
window.avantDeQuitter = avantDeQuitter;
function boutonAccueil(api) {
  document.body.classList.add("accueil-possible");
  document.getElementById("fenetre-accueil").onclick = async () => {
    if (!(await avantDeQuitter())) return;
    api.accueil();
  };
}
window.addEventListener("pywebviewready", fenetreNative);
fenetreNative();

