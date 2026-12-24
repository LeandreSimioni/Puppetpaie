/* UN SEUL LOGICIEL : ce que l'autre main fait se voit ici, comme d'un clic. */
"use strict";

/** LES ROUTES QUE LA LIGNE DE COMMANDE FAIT SERVIR PAR LA FENÊTRE (`servies`), qu'elles lisent ou qu'elles écrivent. La
 *  fenêtre rend celles d'après la dernière vue quand il y en a (la première fois, le dernier numéro seul) ; la page les
 *  montre, l'une après l'autre (`montrerLaRouteServie`), puis attend les suivantes. Une page neuve prend la suite (son
 *  nom, `page`). Un refus de `servies` veut toujours dire que cette page ne suit plus (une page neuve a pris la suite, la
 *  compagnie s'est fermée) : elle le dit et s'arrête. */
async function suivreLesRoutesServies() {
  const page = `${Date.now()}-${Math.random()}`;
  let vues = "";
  for (;;) {
    let r;
    try { r = await fenetre("servies", page, vues); } catch (e) { dire(e, "erreur"); return; }
    vues = String(r.dernier);
    for (const x of r.servies) {
      try { await montrerLaRouteServie(x); } catch (e) { dire(e, "erreur"); }
    }
  }
}

/** CE QU'UNE RÉPONSE MONTRE, selon la sorte d'écran que sa fiche déclare (`affichage`, `routes::catalogue::Ecran`) : une
 *  entrée par sorte, sans défaut ; une route d'une autre sorte se dit en erreur. Ce que chacune pose, le clic le pose par
 *  la même fonction. `x` : la route servie (`montrerLaRouteServie`), sa fiche et son résultat (`r`). La page ne fait que
 *  montrer : elle n'enchaîne aucun geste à la place de qui a appelé la route. */
const MONTRER = {
  rendu: async (x) => {
    if (await quitterPourLaPage(x)) await deplierJusquA(x);
  },
  deplie: async (x) => {
    if (await quitterPourLaPage(x)) await deplierJusquA(x);
  },
  // DÉJÀ OUVERTE, ON Y REVIENT : ce qui est posé sur elle se ferme (une saisie s'y demande), et elle dit la réponse
  // neuve. Mise de côté sans rien dessus (un lien suivi depuis elle), elle s'ouvre de nouveau.
  boite: async (x) => {
    const lecture = lectureDuRang(x);
    const elle = BOITES_OUVERTES.findLast((b) => b.lecture === lecture);
    if (!elle) return ouvrirLEcranEnBoite({ route: x.route, charge: x.charge }, { lu: x.r });
    if (!(await quitterLesBoites(() => elle.cible.isConnected))) return;
    if (elle.cible.isConnected) return elle.poser(x.r);
    await ouvrirLEcranEnBoite({ route: x.route, charge: x.charge }, { lu: x.r });
  },
  piece: async (x) => {
    if (!(await quitterPourLaPage(x))) return;
    await ouvrirLaCarteLue(x.charge);
    // « Pour démarrer », en tête de la première catégorie de l'Employeur.
    const zone = document.querySelector(`main [data-dessous="${x.route}"]`);
    if (zone && !zone.checkVisibility()) document.querySelector("#menu-categories button").click();
    if (zone) zone.scrollIntoView({ block: "nearest" });
  },
  geste: async (x) => {
    // Un brouillon se voit sur sa carte ; ce que la page note pour elle ne se dit pas.
    if (!["brouillon", "note"].includes(x.fiche.acte)) await direCeQuiEstFait(x.r);
  },
  // La demande d'une valeur à saisir de nouveau ; quand toutes se lisent, elle n'a rien à demander.
  demande: async (x) => { if (x.r.valeurs.length) await montrerLaDemande({ route: x.route, charge: x.charge }); },
  // Une lecture qui nourrit une case ou une liste n'a rien à montrer seule ; une pièce qu'elle fait regarder s'ouvre.
  lecture: async (x) => { if (x.r.a_regarder) await direCeQuiEstFait(x.r); },
  "sans-ecran": async () => {},
};

/** UNE ROUTE SERVIE SE MONTRE (`x` : sa route, sa charge sans secrets, sa réponse), comme après un clic : la page va où sa
 *  fiche la place, relit ce que la route a écrit, puis pose ce qu'elle a rendu (`MONTRER`) ; un refus se dit. Rien de ce
 *  qu'on saisit ne se perd : quitter une saisie se demande, et rester, c'est ne rien montrer. */
async function montrerLaRouteServie(x) {
  const fiche = CATALOGUE[x.route];
  const montrer = MONTRER[fiche.affichage];
  if (!montrer) throw new Error(`${x.route} : ${fiche.affichage}`);
  const ecrit = fiche.acte !== "lit";
  if (ecrit) oublierLeMois();
  const change = fiche.ecran ? await allerALaPlace(fiche.ecran, x.charge) : false;
  if (change === null) return;
  if (ecrit) relireLEtat();
  const r = lireReponse(x.reponse);
  await lireLesFiches(routesDesGestes([r], []));
  if (ecrit && !change && !(await relireCeQuiEstOuvert(x))) return;
  await montrer({ ...x, fiche, r });
}

/** Ce qu'une route a écrit se relit là où l'on est : la boîte ouverte, sauf si l'on y saisit ; le mois, ou l'écran de
 *  l'onglet, sauf si l'on choisit d'y rester avec sa saisie. Rend faux si l'on reste. */
async function relireCeQuiEstOuvert(x) {
  const boite = document.querySelector("#voile:not(.cachee) #boite [data-ecran]");
  if (boite && boite.relire && !ecranModifie(boite)) await boite.relire();
  const vue = document.querySelector(".onglets button.actif").dataset.vue;
  if (vue === "paie") { await apresUneEcritureDuMois(x); return true; }
  if (!(await quitterLEcran())) return false;
  if (vue === "configuration") dessinerConfig();
  if (vue === "historique") dessinerHistorique();
  if (vue === "exports") dessinerExports();
  return true;
}

/** LA PORTE D'UNE PLACE (`data-place`, le nom que la fiche de la route donne à son écran) : l'onglet ou la page du
 *  menu qui l'ouvre. Les trois fiches (« Configuration › Employeur, Salariés, Spectacles ») : celle que la charge nomme
 *  (`nom`), sinon celle qui est ouverte. */
function porteDeLaPlace(place, charge) {
  const toutes = [...document.querySelectorAll("[data-place]")];
  const portes = toutes.filter((p) => place.startsWith(p.dataset.place));
  const nommee = portes.some((p) => p.dataset.fiche) && toutes.find((p) => charge.nom && p.dataset.fiche === charge.nom);
  return nommee || portes.find((p) => p.classList.contains("actif")) || portes[0];
}

/** Cette porte mène à une page (un onglet, une page du menu) ; le bandeau et « Un problème, une idée ? » sont toujours là. */
const meneAUnePage = (porte) => !!porte && !!(porte.dataset.vue || porte.dataset.fiche);

/** Un mois tel qu'une charge l'écrit ; un autre texte se refuse par la route, et la page reste à son mois. */
const MOIS_ECRIT = /^\d{4}-(0[1-9]|1[0-2])$/;

/** ALLER À LA PLACE D'UNE ROUTE, comme d'un clic sur son onglet, puis sur sa page du menu ; le mois que la charge nomme
 *  (`mois`), comme d'un choix dans le mois ; la fiche qu'elle nomme (`nom`, `cle`), comme d'un clic dans sa liste. Les
 *  boîtes ouvertes se quittent d'abord. Rend vrai si l'écran où l'on arrive se dessine de lui-même (le mois affiché, où
 *  l'on revient, garde ses cartes) ; `null` si l'on a choisi de rester avec sa saisie. */
async function allerALaPlace(place, charge) {
  const porte = porteDeLaPlace(place, charge);
  if (!meneAUnePage(porte)) return false;
  const partir = async () => (await quitterLesBoites()) && quitterLEcran();
  if (porte.dataset.fiche) {
    const enConfiguration = !document.getElementById("vue-configuration").classList.contains("cachee");
    const autreFiche = ["entreprise", "salarie", "spectacle"].includes(charge.nom) && (charge.nom !== FICHE_ACTIVE || (charge.cle ?? null) !== CLE_ACTIVE);
    const autrePage = !porte.classList.contains("actif");
    if (enConfiguration && !autreFiche && !autrePage) return false;
    if (!(await partir())) return null;
    if (!enConfiguration) document.querySelector('.onglets button[data-vue="configuration"]').click();
    if (autreFiche) await ouvrirFicheImportee(charge.nom, charge.cle ?? null);
    else if (!porte.classList.contains("actif")) porte.click();
    return true;
  }
  const autreOnglet = !porte.classList.contains("actif");
  const autreMois = porte.dataset.vue === "paie" && typeof charge.mois === "string" && charge.mois !== MOIS_AFFICHE && MOIS_ECRIT.test(charge.mois);
  if (!autreOnglet && !autreMois) return false;
  if (!(await partir())) return null;
  if (autreOnglet) porte.click();
  if (autreMois) allerAuMois(charge.mois);
  return autreMois || porte.dataset.vue !== "paie";
}

/** LIRE CE QU'UNE PAGE MONTRE, C'EST Y REVENIR : les boîtes ouvertes sur elle se quittent. Rend faux si l'on reste dans
 *  l'une d'elles avec sa saisie. */
const quitterPourLaPage = async (x) => !meneAUnePage(porteDeLaPlace(x.fiche.ecran, x.charge)) || quitterLesBoites();

/** L'écran de la place `place`, où ses rangs se déplient : celui de son onglet, la page de la Configuration, ou la boîte
 *  « Un problème, une idée ? », qui s'ouvre. */
async function ecranDeLaPlace(place, charge) {
  const porte = porteDeLaPlace(place, charge);
  if (porte.id === "signaler") { await boiteSignalement(); return document.getElementById("sg-ecran"); }
  return document.getElementById({ historique: "historique-ecran", exports: "exports-ecran" }[porte.dataset.vue] || "config-liste");
}

/** OUVRIR LE RANG QUI MÈNE À CETTE LECTURE, et ceux qui sont au-dessus de lui (une année, son mois, sa partie) : un rang y
 *  mène quand ce que dit sa charge, la lecture le dit aussi (le mois dit son année), ou quand la réponse le nomme (`sous`). Le dernier ouvert, s'il se déplie sur
 *  la même route pour moins que ce qu'elle demande (une période choisie, une recherche), dit la réponse. Aucun rang n'y
 *  mène : l'écran de la place dit la réponse, si c'est lui que la route rend ; sinon, elle s'ouvre en boîte. */
async function deplierJusquA(x) {
  const cible = await ecranDeLaPlace(x.fiche.ecran, x.charge);
  const voulue = lectureDuRang(x);
  const elle = lectureDuRang({ route: x.route });
  if (x.fiche.affichage === "rendu" && voulue === elle) return;
  const dit = (cle, v) => JSON.stringify(x.charge[cle] ?? (cle === "annee" && x.charge.mois ? Number(x.charge.mois.slice(0, 4)) : null)) === JSON.stringify(v);
  const lue = (d) => [d.dataset.lecture.split(" ", 1)[0], JSON.parse(d.dataset.lecture.slice(d.dataset.lecture.indexOf(" ")))];
  const leNomme = (d) => {
    const [route, charge] = lue(d);
    return !!x.r.sous && route === x.route && Object.entries(x.r.sous).every(([k, v]) => charge[k] === v);
  };
  const mene = (d) => {
    if (leNomme(d)) return true;
    const [route, charge] = [lue(d)[0], Object.entries(lue(d)[1])];
    return (charge.length > 0 || route === x.route) && charge.every(([k, v]) => dit(k, v));
  };
  const suivants = (ou) => [...ou.querySelectorAll("details.rang-deplie")].filter(mene);
  // L'écran de la place se pose quand sa route a répondu : celui d'avant, resté sous les yeux, va s'effacer.
  await cible.pose;
  await attendre(() => cible.querySelector(".rang, .case, .encart, table, p:not(.discret)"), 5000);
  let dernier = null;
  for (let ou = cible; ou; ou = dernier.querySelector(":scope > .rang-dedans")) {
    const d = suivants(ou).find((y) => y.dataset.lecture === voulue) || suivants(ou)[0];
    if (!d) break;
    await ouvrirLeDepliant(d);
    dernier = d;
  }
  // La réponse est un rang de celui-ci qui ne se déplie pas (un envoi sans retour) : il s'y voit déjà.
  if (dernier && (dernier.dataset.lecture === voulue || leNomme(dernier))) { dernier.scrollIntoView({ block: "start" }); return; }
  if (dernier && dernier.dataset.lecture.split(" ", 1)[0] === x.route) {
    const dedans = dernier.querySelector(":scope > .rang-dedans");
    dedans.lectures = { [x.route]: x.charge };
    poserLEcranRendu(dedans, x.r, dedans.relire);
    dernier.scrollIntoView({ block: "start" });
    return;
  }
  if (x.fiche.affichage === "rendu") {
    (cible.lectures ||= {})[x.route] = x.charge;
    poserLEcranRendu(cible, x.r, () => dessinerLEcranRendu(cible, x.fiche));
    return;
  }
  await ouvrirLEcranEnBoite({ route: x.route, charge: x.charge }, { lu: { titre: x.fiche.geste, fermer: motDe("fermer"), ...x.r } });
}

/** LA CARTE QU'UNE LECTURE DÉSIGNE (`engagement`, son adresse dans le mois affiché) s'ouvre, comme d'un clic sur sa ligne. */
async function ouvrirLaCarteLue(charge) {
  if (!charge.engagement || !engagementsALEcran()) return;
  const id = JSON.stringify(charge.engagement);
  const div = await attendre(() => !document.getElementById("engagements").classList.contains("en-lecture")
    && [...document.querySelectorAll("#engagements .engagement")].find((d) => d.dataset.engagement === id), 5000);
  if (!div) return;
  if (carteFermee(div)) await ouvrirEnModification(div);
  div.scrollIntoView({ block: "nearest" });
}
