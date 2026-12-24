/* LA CARTE D'UN ENGAGEMENT, dessinée par le dessinateur seul (`js/avance.js`), depuis ce que les routes rendent.
 *
 * Ce que la carte montre et fait saisir : les cases de sa nature (`cartes_des_natures` de la route saisie), chacune sa forme et
 * son libellé, la valeur que la carte écrit (la saisie du mois, route `saisie` ; puis le brouillon que rend chaque
 * écriture, route `enregistrer-saisie`). Les cases ouvertes et leur place, la route les dit pour chaque carte (`carte`
 * de sa paie dans l'aperçu : `cases`, chacune `base`, `avance`, `imprevu` ou `rendue`) ; avant tout aperçu, celles de
 * toute carte de sa nature (`ouverte` : « toujours »). Ce qu'offrent les cases qui se choisissent : `choix` de l'état, de
 * sa nature, de l'écran du mois (`nouvelle_carte` de la route saisie, relu quand on ouvre la case) et de sa paie, sous la
 * clé de leur case ; ce que le moteur prend pour une case vide :
 * `prerempli`. Sous les lignes et « Avancé », ce que l'aperçu dit du contrat ; puis sa paie, dont les montants qui se
 * visent ouvrent la boîte du montant visé (route `ajuster`), son état (`etat-par-engagement`) et ses gestes.
 *
 * Chaque case changée part seule à la route (`enregistrer-saisie`, `changements`) ; la carte se redessine de ce que la
 * route rend. Un engagement validé se montre en une ligne ; ouvert, ses changements partent à « Modifier l'engagement »
 * (`modifier-engagement`). La carte ne calcule, ne compte ni ne décide rien : la route le fait. */
"use strict";

/** La nature de clé `cle`, telle que la trousse des cartes la décrit (`natures`). */
function natureDe(cle) {
  return TROUSSE.natures.find((n) => n.cle === cle);
}

/** Les cases d'une carte de nature `cle`, telles que la route saisie les rend pour le mois (`cartes_des_natures`). */
function carteDeLaNature(cle) {
  return CARTES_DES_NATURES.find((n) => n.nature === cle);
}

/** Les cases de natures qu'une autre route rend (`cartes_des_natures` : celles d'un contrat à reprendre), avec celles
 *  du mois. */
function connaitreLesNatures(cartes) {
  cartes.filter((c) => !carteDeLaNature(c.nature)).forEach((c) => CARTES_DES_NATURES.push(c));
}

/** UNE CARTE QUI S'OUVRE SUR UNE NATURE QUE LE MOIS N'A PAS RENDUE (une carte validée qu'on ouvre, une carte neuve passée
 *  en CDI) : la route `cases-de-la-nature` rend les cases de sa nature, et elle se dessine. */
async function lireLaNatureDeLaCarte(div) {
  const mois = MOIS_AFFICHE;
  let r;
  try { r = await api(ROUTES_DES_CARTES.nature, { nature: div._carte.nature }); } catch (e) { dire(e, "erreur"); return; }
  if (mois !== MOIS_AFFICHE) return;
  connaitreLesNatures(r.cartes_des_natures);
  if (carteDeLaNature(div._carte.nature)) dessinerCarte(div);
}

/** UNE CARTE QUI S'OUVRE AVEC DES LIGNES DONT LA PAGE N'A PAS LU LA RUBRIQUE (une carte validée : le mois ne rend que
 *  celles des cartes en saisie) : la route `formes-des-rubriques` les rend, et elle se dessine. */
function lireLesRubriquesDeLaCarte(div, codes) {
  lireLesRubriques(codes).then(() => dessinerCarte(div), (e) => dire(e, "erreur"));
}

/** Une valeur dite : ni absente, ni vide. */
const dite = (v) => v != null && v !== "" && !(Array.isArray(v) && !v.length);

/* ------------------------------------------------ ce que les cases offrent */

/** La carte que la route rend pour cette carte (`carte` de sa paie dans l'aperçu), ou rien avant tout aperçu. */
function rendueDe(div) {
  return (div._paie && div._paie.carte) || null;
}

/** CE QUE LES CASES DE LA CARTE QUI SE CHOISISSENT OFFRENT, sous la clé de leur case, tel que les routes le rendent :
 *  `choix` de l'état (la transaction, le type d'un préavis), de sa nature (ses motifs de recours), de l'écran du mois
 *  (`nouvelle_carte` de la route saisie : les salariés, les spectacles, les métiers sous leur famille, les
 *  établissements ; la nature quand elle se choisit), et de sa paie (le motif de la fin, les modèles de contrat). Une
 *  liste longue (les métiers) n'y est que son nom et ce qui y est choisi : ses choix se lisent quand on l'ouvre. */
function choixDeLaCarte(div) {
  const n = natureDe(div._carte.nature);
  const r = rendueDe(div);
  return { ...TROUSSE.choix, ...(n ? n.choix : {}), ...NOUVELLE_CARTE.choix, ...(r ? r.choix : {}) };
}

/** UNE CASE QUI SE CHOISIT DANS CE QUE REND LA TROUSSE DES CARTES (`nouvelle_carte.choix`) relit cette route quand on
 *  l'ouvre, et montre la liste qu'elle rend : une fiche créée depuis s'y trouve. */
async function relireLesChoix(div, x, cle) {
  const mois = MOIS_AFFICHE;
  let r;
  try { r = await api(ROUTES_DES_CARTES.trousse, { mois }); } catch (e) { dire(e, "erreur"); return; }
  if (mois !== MOIS_AFFICHE || !x.isConnected) return;
  poserLaTrousse(r);
  const rendue = rendueDe(div);
  x.innerHTML = optionsDuChoix(div._carte[cle], NOUVELLE_CARTE.choix[cle], rendue ? rendue.prerempli[cle] : null);
}

/** La liste où chaque ligne de la carte choisit sa rubrique, telle que la route la nomme (`propose.liste`) : ses choix se
 *  lisent quand on l'ouvre (route `liste`). */
function choixDesLignes(div) {
  const p = proposeDe(div);
  return { rubrique: p ? { liste: p.liste } : [] };
}

/** Ce que la carte propose de rubriques (`propose` : de sa paie dans l'aperçu ; avant, de la carte neuve de sa nature). */
function proposeDe(div) {
  return (div._paie && div._paie.propose) || NOUVELLE_CARTE.propose[div._carte.nature] || null;
}

/* ------------------------------------------------ les cases, à leur place */

/** Les cases d'une carte, telles que les routes les décrivent : celles qu'une carte neuve montre en plus
 *  (`nouvelle_carte.cases` : la nature, quand elle se choisit), celles de sa nature, puis celles que son motif de recours
 *  porte. */
function casesDeLaCarte(div) {
  const c = div._carte;
  const n = carteDeLaNature(c.nature);
  const m = n.motifs_recours.find((x) => x.code === c.motif_recours);
  return [...NOUVELLE_CARTE.cases, ...n.cases, ...(m ? m.cases : [])];
}

/** CE QUE LA ROUTE DIT DES CASES DE LA CARTE (`cases`, et `ajouter_une_ligne`, le geste qui ajoute une ligne), la
 *  dernière réponse d'abord : ce que la route qui l'a ouverte ou écrite en dit (`ouvertes` de la route saisie, d'une
 *  copie, d'enregistrer-saisie), jusqu'à ce que l'aperçu rende sa paie (`poserLesPaies` l'oublie alors), puis sa carte
 *  rendue (`carte` de sa paie) ; rien pour une carte neuve jamais écrite. */
function ceQueDitLaRoute(div) {
  return div._ouvertes || rendueDe(div) || null;
}

/** LA PLACE DE CHAQUE CASE, telle que la route la dit : pour une case de sa nature, celle que la route donne
 *  (`ceQueDitLaRoute` : une case qu'elle ne rend pas est fermée) ; sans elle, et pour une case qui n'est pas de sa
 *  nature (la nature, ce qu'un motif de recours porte), celle de sa description quand elle est de toute carte
 *  (`ouverte` : « toujours »). Les lignes, par leur forme, ont leur rangée. Une case `rendue` ne se dessine pas dans la
 *  grille : elle se lit au-dessus des montants, dans ce que l'aperçu dit du contrat (`peindreLeContrat`). */
function placesDesCases(div) {
  const dite = ceQueDitLaRoute(div);
  const dites = dite ? dite.cases : null;
  const ouvertes = new Map((dites || []).map((x) => [x.cle, x.place]));
  const deSaNature = new Set(carteDeLaNature(div._carte.nature).cases.map((d) => d.cle));
  const places = { base: [], lignes: [], avance: [], imprevu: [], rendue: [] };
  casesDeLaCarte(div).forEach((d) => {
    const place = dites && deSaNature.has(d.cle) ? ouvertes.get(d.cle) : d.ouverte === "toujours" ? d.place : undefined;
    if (!place) return;
    if (d.forme === "lignes") places.lignes.push(d);
    else places[place].push(d);
  });
  // Les cases de sa nature, dans chaque place, dans l'ordre que la route rend (`carte.cases`) : une case qu'elle fait
  // passer à une autre place y vient où elle la met.
  const rang = new Map((dites || []).map((x, i) => [x.cle, i]));
  Object.values(places).forEach((l) => {
    const rendues = l.filter((d) => rang.has(d.cle)).sort((a, b) => rang.get(a.cle) - rang.get(b.cle));
    l.forEach((d, i) => { if (rang.has(d.cle)) l[i] = rendues.shift(); });
  });
  // Les cases d'une autre fiche que la route montre sur la carte (`d_une_fiche`), à la place qu'elle leur donne.
  const r = rendueDe(div);
  ((r && r.d_une_fiche) || []).forEach((x) => places[x.place].push({ cle: x.case.cle, deFiche: x }));
  return places;
}

/* ------------------------------------------------ une case d'une autre fiche */

/** UNE CASE D'UNE AUTRE FICHE MONTRÉE SUR LA CARTE (`d_une_fiche` de sa carte rendue : la première représentation prévue
 *  du spectacle) : la route la dessine comme dans sa fiche (`case`) et dit ce qui l'enregistre dans sa fiche
 *  (`enregistrer` : la route et la part fixe de sa charge, la case dans ses `changements`). La carte n'écrit que son
 *  engagement : cette case ne part jamais avec ses changements. */
function caseDUneFiche(div, cle) {
  const r = rendueDe(div);
  return ((r && r.d_une_fiche) || []).find((x) => x.case.cle === cle) || null;
}

/** UNE CASE D'UNE AUTRE FICHE A CHANGÉ : elle s'écrit dans sa fiche tout de suite, comme toute case de la carte.
 *  Le mois se relit, comme après tout geste (`appelerMoteur`) : chaque carte du même spectacle montre la valeur écrite. */
async function changerLaFiche(div, x, valeur) {
  fermerLaVisee(div);
  noteSaisie("Enregistrement…");
  let r;
  try {
    r = await aSonTour(() => ecrireDansUneFiche(x.enregistrer, { [x.case.cle]: valeur }));
  } catch (e) {
    noteSaisie(`${motDe("non_enregistre")} ${e.message}`);
    dire(e, "erreur");
    dessinerCarte(div);
    return;
  }
  // Annulé : rien n'est écrit, `ecrireDansUneFiche` l'a dit, et la case garde ce qu'on y a tapé ; « Enregistrement… »
  // s'efface.
  if (!r) { noteSaisie(""); return; }
  noteSaisie(r.phrase);
  relireLEtat();
}

/** LE GESTE QUI OUVRE « AVANCÉ », son libellé tel que la route le rend (`avance` de la carte rendue ; avant tout aperçu,
 *  celui de sa nature). */
function titreDeLAvance(div) {
  const r = rendueDe(div);
  return r ? r.avance : carteDeLaNature(div._carte.nature).avance;
}

/** Ce que la carte pré-remplit (`prerempli` de sa carte rendue ; avant tout aperçu, celui d'une carte neuve,
 *  `nouvelle_carte` de la route saisie). */
function ceQuiPreremplit(div) {
  const r = rendueDe(div);
  return r ? r.prerempli : NOUVELLE_CARTE.prerempli;
}

/** Une case de la carte, dessinée comme toute case de route (`caseDeRoute`) de ce que la carte en sait : l'aide que la
 *  route etat en donne (`aides`, sous la clé de la case), sa valeur, ses choix, ce que le moteur prend pour elle quand
 *  elle est vide (`prerempli`) et ses parties ; ses lignes, en rangées (`lignesDePaie`). */
function caseDeLaCarte(div, d, choix) {
  if (d.deFiche) return caseDeRoute(d.deFiche.case);
  const v = div._carte[d.cle];
  if (d.forme === "lignes") {
    // Des lignes de paie se dessinent en rangées titrées colonne par colonne : leur case n'a pas d'autre titre. Ses
    // gestes, la route les dit (`gestes_des_lignes` : « + une ligne », la croix de chacune).
    const dite = ceQueDitLaRoute(div);
    const gestes = dite ? dite.gestes_des_lignes : null;
    return `<div class="case case-lignes" data-cle="${d.cle}">
      ${lignesDePaie(v || [], lignesChoixDe(div), { poignees: true, choix: choixDesLignes(div), mois: MOIS_AFFICHE, salarie: salarieDuBloc(div) || null,
        bulles: bullesDeLaCarte(div), aides: div._paie && div._paie.aides_de_ligne ? div._paie.aides_de_ligne : [],
        ouvertes: bullesOuvertes(div), rendues: rendueDe(div) ? rendueDe(div).lignes : [],
        parJour: joursOuverts(div), ajout: gestes && gestes.ajouter, retirer: gestes ? gestes.retirer : [] })}</div>`;
  }
  const r = rendueDe(div);
  return caseDeRoute({ cle: d.cle, libelle: d.libelle, forme: d.forme, aide: TROUSSE.aides[d.cle], valeur: v, choix: choix[d.cle],
    prerempli: r ? r.prerempli[d.cle] : null, parties: TROUSSE.parties[d.cle] });
}

/* ------------------------------------------------ ce que la convention fixe au métier */

/** Ce que la route `convention-du-metier` a rendu, par mois, par carte, par métier, par salarié et par rubrique : elle
 *  ne s'appelle que quand on ouvre la bulle d'une ligne, une fois pour eux, jamais à chaque frappe. `null` : sa réponse
 *  est attendue. Il
 *  s'oublie quand un mois se lit, au retour sur Engagements, et quand un engagement se valide ou se modifie (`oublierLesBulles`) :
 *  le palier des cartes de son salarié a pu changer. Une touche sur une carte ne la redemande pas. */
const CONVENTION_DU_METIER = new Map();

/** Oublie ce que la route a rendu : la carte qui se redessine la redemande. */
function oublierLesBulles() {
  CONVENTION_DU_METIER.clear();
}

/** La carte que vise la route (`CarteVisee`) : celle d'un engagement écrit, par son identité, sinon une carte neuve, par
 *  sa nature. */
function carteVisee(div) {
  return div.dataset.engagement ? { ecrite: JSON.parse(div.dataset.engagement) } : { neuve: div._carte.nature };
}

/** Le métier d'une carte : celui qu'elle écrit, sinon celui que sa case montre (`prerempli`). */
function metierDeLaCarte(div) {
  return div._carte.metier || ceQuiPreremplit(div).metier || null;
}

/** Les rangs des lignes de la carte dont la bulle est ouverte. */
function bullesOuvertes(div) {
  return div._bulles || (div._bulles = new Set());
}

/** Les rangs des lignes de la carte dont « par jour » est ouverte. */
function joursOuverts(div) {
  return div._parJour || (div._parJour = new Set());
}

/** L'AIDE DES LIGNES DE LA CARTE DONT LA BULLE EST OUVERTE, sous le code de leur rubrique (`rubriques` de la route : sa
 *  tête et ce qui manque, quand la route les dit, ce que la convention fixe à tout le personnel, ses annexes), chacune
 *  avec le nom du « i » (`etiquette`), tels que la route les rend. La route ne se lit que pour la rubrique d'une bulle
 *  ouverte ; avant sa réponse, rien : elle redessine la carte quand elle arrive avec quelque chose à dire. */
function bullesDeLaCarte(div) {
  const metier = metierDeLaCarte(div);
  const d = caseDesLignes(div);
  if (!metier || !d) return {};
  const mois = MOIS_AFFICHE;
  const salarie = salarieDuBloc(div);
  // Le spectacle de la carte : une émission de télévision change la convention du contrat.
  const spectacle = div._carte.spectacle || undefined;
  // Le niveau du métier, que la carte dit quand le catalogue ne le sait pas : le minimum en dépend.
  const niveau = div._carte.niveau || undefined;
  // La carte elle-même : ses représentations écrites comptent avec celles des cartes validées du salarié.
  const carte = carteVisee(div);
  const lignes = div._carte[d.cle] || [];
  const rubriques = [...new Set([...bullesOuvertes(div)].map((i) => lignes[i] && lignes[i].rubrique).filter(Boolean))];
  const bulles = {};
  rubriques.forEach((rubrique) => {
    const cle = `${mois} ${metier} ${niveau || ""} ${salarie || ""} ${spectacle || ""} ${JSON.stringify(carte)} ${rubrique}`;
    if (CONVENTION_DU_METIER.has(cle)) { Object.assign(bulles, CONVENTION_DU_METIER.get(cle) || {}); return; }
    CONVENTION_DU_METIER.set(cle, null);
    api(ROUTES_DES_CARTES.convention, { mois, carte, metier, niveau, salarie, spectacle, rubrique }).then((r) => {
      CONVENTION_DU_METIER.set(cle, Object.fromEntries(r.rubriques.map((x) => [x.rubrique, { ...x, etiquette: r.etiquette }])));
      if (!r.rubriques.length || !div.isConnected || CALENDRIER_OUVERT) return;
      // Le « i » qu'on vient de cliquer garde la main ; une autre case sous les doigts, la carte ne se redessine pas.
      const i = document.activeElement && document.activeElement.closest(".bulle-i[data-bulle]");
      if (div.contains(document.activeElement) && !i) return;
      dessinerCarte(div);
      if (i) { const b = div.querySelector(`.bulle-i[data-bulle="${i.dataset.bulle}"]`); if (b) b.focus(); }
    }, (e) => {
      CONVENTION_DU_METIER.set(cle, {});
      dire(e, "erreur");
    });
  });
  return bulles;
}

/** Ce que les cases d'une ligne de frais offrent, le moteur le dit (`cases` de sa paie, ligne par ligne) ; sans aperçu,
 *  rien ne s'offre et rien ne se coche. */
function lignesChoixDe(div) {
  return (i) => (div._paie && div._paie.cases
    ? { cases: div._paie.cases.filter((x) => x.ligne === i).map((x) => ({ code: x.case, libelle: x.libelle, aide: x.aide && x.aide.aide })) } : {});
}

/** UNE CARTE NEUVE OU LUE : son élément, sa carte (`c`, ce qu'elle écrit), son identité (`id`, absente : jamais écrite),
 *  les cases qu'elle ouvre tant qu'elle n'a pas de paie, quand la route qui l'ouvre les dit (`ouvertes`), et ce que la
 *  route `saisie` dit d'elle (`dit` : fermée, à compléter, se revalide en partant), su avant qu'elle se dessine : une
 *  carte validée et fermée n'est que sa ligne, sans nature à lire. */
function carteDEngagement(c, id, ouvertes, dit = {}) {
  const div = document.createElement("div");
  div.className = "engagement";
  div._carte = c;
  div._ouvertes = ouvertes;
  Object.assign(div, dit);
  if (id) div.dataset.engagement = JSON.stringify(id);
  dessinerCarte(div);
  return div;
}

/** Un engagement validé, montré en une ligne tant qu'on ne l'ouvre pas d'un clic (`_ouverte`) : la route `saisie` ne
 *  rend de lui que son adresse. */
function carteFermee(div) {
  return !!(div._fermee && !div._ouverte);
}

/** Une carte validée dont le brouillon vient d'être écrit ou jeté n'a plus de brouillon : la route `saisie` la dira
 *  fermée. Elle se referme avant que le mois se relise : `poserLesCartes` ne rouvre que les autres cartes modifiées. */
function refermerLaCarte(div) {
  div._ouverte = false;
  div._fermee = true;
}

/** UN ENGAGEMENT VALIDÉ QU'ON OUVRE SE LIT SEUL, avec son `engagement` : ses cases et sa paie entière
 *  (`ROUTES_DES_CARTES.paie` : `saisie`, sa carte ; `brouillon`, modifié entre-temps), sa ligne ouverte et ses gestes
 *  (`ROUTES_DES_CARTES.ligne`, qui refuse quand le mois ne la montre plus). Rend faux quand le mois affiché a changé, ou qu'il n'est plus dans le mois. */
async function lireLaCarteOuverte(div) {
  const mois = MOIS_AFFICHE;
  const engagement = JSON.parse(div.dataset.engagement);
  let a, l;
  try {
    [a, l] = await aSonTour(() => Promise.all([api(ROUTES_DES_CARTES.paie, { mois, engagement, details: [...joursOuverts(div)] }), api(ROUTES_DES_CARTES.ligne, { mois, engagement })]));
  } catch (e) { dire(e, "erreur"); return false; }
  if (MOIS_AFFICHE !== mois) return false;
  const p = a.paies.find((x) => JSON.stringify(x.engagement) === div.dataset.engagement);
  const carte = p && (p.brouillon || p.saisie);
  if (!carte) return false;
  div._paie = p;
  div._carte = carte;
  poserLaCarteRendue(div, l.carte);
  return true;
}

/** UN « DÉTAIL » QU'ON OUVRE SE LIT : la carte, sa paie et ses « Détail » ouverts (`details`), puis elle se redessine. */
async function lireLesDetails(div) {
  const mois = MOIS_AFFICHE;
  let a;
  try {
    a = await aSonTour(() => api(ROUTES_DES_CARTES.paie, { mois, engagement: JSON.parse(div.dataset.engagement), details: [...joursOuverts(div)] }));
  } catch (e) { dire(e, "erreur"); return; }
  if (MOIS_AFFICHE !== mois || !div.isConnected) return;
  const p = a.paies.find((x) => JSON.stringify(x.engagement) === div.dataset.engagement);
  if (!p) return;
  div._paie = p;
  redessinerSousLeCurseur(div);
}

/** DESSINE LA CARTE `div` depuis ce qu'elle sait : sa carte, sa paie, son état. Une carte qui ne se dessine pas dit
 *  pourquoi, garde ses gestes, et ne ferme pas les autres. */
function dessinerCarte(div) {
  try {
    dessinerLaCarte(div);
  } catch (e) {
    div.innerHTML = `<div class="encart erreur">${erreurEnClair(e)}</div><div class="e-imprevus"></div><div class="etats"></div>`;
    try { peindreLesEtats(div); } catch (x) { dire(x, "erreur"); }
  }
}

/** LA CARTE EST-ELLE VALIDÉE ? Ce que la dernière route qui l'a rendue en dit (`validee`), jamais ses carrés, même quand
 *  ses états refusent ; une carte neuve ne l'est pas. */
function carteValidee(div) {
  return div._validee === true;
}

/** L'ÉTAT QUE LA CARTE MONTRE, tel que les routes le disent, jamais par ce qu'elles taisent. Validée (le liseré vert) :
 *  `carteValidee`. En saisie (le liseré bleu) : la carte rendue la dit non validée, ou c'est la carte neuve que la
 *  route rend en brouillon (`nouvelle_carte.brouillon`, une copie, une reprise : `_enSaisie`). Ni l'un ni l'autre tant
 *  qu'aucune ne l'a dit. Un engagement validé qu'on modifie reste validé : son brouillon ne compte qu'écrit. */
function poserLEtatDeLaCarte(div) {
  const validee = carteValidee(div);
  const enSaisie = !validee && (div._enSaisie === true || div._validee === false);
  div.classList.toggle("validee", validee);
  div.classList.toggle("brouillon", enSaisie);
  div.classList.toggle("en-modification", validee && !carteFermee(div));
}

function dessinerLaCarte(div) {
  poserLEtatDeLaCarte(div);
  if (carteFermee(div)) { dessinerLaLigne(div); return; }
  if (!trousseDuMois()) { lireLaTrousse().then((lue) => lue && div.isConnected && dessinerCarte(div), (e) => dire(e, "erreur")); return; }
  if (!carteDeLaNature(div._carte.nature)) { lireLaNatureDeLaCarte(div); return; }
  const sansForme = (div._carte.lignes || []).map((l) => l.rubrique).filter((c) => c && (!RUBRIQUES_DEMANDEES.has(c) || RUBRIQUES_EN_LECTURE.has(c)));
  if (sansForme.length) { lireLesRubriquesDeLaCarte(div, sansForme); return; }
  const choix = choixDeLaCarte(div);
  const places = placesDesCases(div);
  const r = rendueDe(div);
  const rupture = ruptureDuBloc(div);
  const cases = (liste) => liste.map((d) => caseDeLaCarte(div, d, choix)).join("");
  // La fin du contrat (les cases « imprevu ») s'ouvre par la porte « Imprévu… », ou d'elle-même quand la route le dit
  // (`fin_ouverte`) ; « Avancé » s'ouvre à la main, ou de lui-même quand la route le dit (`avance_ouverte`).
  const finOuverte = !!rupture && places.imprevu.length > 0 && (!!div._finOuverte || !!(r && r.fin_ouverte));
  const ditParLaRoute = ceQueDitLaRoute(div);
  const avanceOuvert = div._avance != null ? div._avance : !!(ditParLaRoute && ditParLaRoute.avance_ouverte);
  div.innerHTML = `
    ${r && r.faute ? `<div class="encart erreur">${echapper(r.faute)}</div>` : ""}
    <div class="e-cases">${cases(places.base)}</div>
    ${cases(places.lignes)}
    ${finOuverte ? `<div class="branche e-fin">
      <h3>${echapper(rupture.porte)}</h3>
      <p class="discret">${echapper(rupture.dit)}</p>
      <div class="e-cases">${cases(places.imprevu)}</div></div>` : ""}
    <div class="e-bas"><p class="e-montre discret"></p><div class="e-paie"></div></div>
    <div class="e-imprevus"></div>
    ${places.avance.length ? `<details class="e-avance"${avanceOuvert ? " open" : ""}><summary>${echapper(titreDeLAvance(div))}</summary>
      <div class="e-cases">${cases(places.avance)}</div></details>` : ""}
    <div class="etats"></div>`;
  poserLeTiret(div);
  brancherLesCases(div, { passes: (mois, salarie) => api(ROUTES_DES_CARTES.contrats_passes, { mois, salarie }) });
  brancherLesBulles(div, bullesOuvertes(div));
  // Une bulle qu'on ouvre lit ce que la convention fixe à sa rubrique.
  div.querySelectorAll(".bulle-i[data-bulle]").forEach((b) => b.addEventListener("click", () => bullesDeLaCarte(div)));
  brancherLesJoursDesLignes(div, joursOuverts(div), () => lireLesDetails(div));
  div.querySelectorAll(".case[data-cle] > select[data-case]").forEach((x) => {
    const cle = x.parentElement.dataset.cle;
    if (Array.isArray(NOUVELLE_CARTE.choix[cle]) && !(r && cle in r.choix)) x.onfocus = () => relireLesChoix(div, x, cle);
  });
  const avance = div.querySelector(".e-avance");
  if (avance) avance.ontoggle = () => {
    div._avance = avance.open;
    const b = div.querySelector(".e-avance-btn");
    if (b) b.setAttribute("aria-expanded", String(avance.open));
  };
  div.onchange = (ev) => caseChangee(div, ev.target);
  // Un montant qui se vise (`se_vise` de son montant ou de sa ligne) ouvre la boîte qui le vise, sous lui.
  div.onclick = (ev) => {
    const b = ev.target.closest && ev.target.closest(".montant-vise");
    if (!b || !div.contains(b)) return;
    ev.preventDefault();
    ouvrirLaVisee(div, b, b.dataset.viserLigne != null ? +b.dataset.viserLigne : null);
  };
  // « + une ligne », la croix d'une ligne ou d'un jour : chacun envoie le changement que la route lui a rendu
  // (`boutonDeLigne`), et le moteur le fait sur les lignes telles qu'elles sont.
  div.querySelectorAll(".ajouter-ligne, .retirer-jour").forEach((b) => {
    b.onclick = () => changer(div, [JSON.parse(b.dataset.changement)]);
  });
  div.querySelectorAll(".retirer-ligne").forEach((b) => {
    b.onclick = () => {
      const retiree = +b.closest(".ligne-paie").dataset.ligne;
      // Une bulle ou « par jour » ouverte reste sur sa ligne : celles d'après remontent d'un rang.
      [bullesOuvertes(div), joursOuverts(div)].forEach((ouvertes) => {
        const restees = [...ouvertes].filter((i) => i !== retiree).map((i) => (i > retiree ? i - 1 : i));
        ouvertes.clear();
        restees.forEach((i) => ouvertes.add(i));
      });
      changer(div, [JSON.parse(b.dataset.changement)]);
    };
  });
  brancherLesPoignees(div);
  peindreLaPaie(div);
  peindreLesEtats(div);
  peindreImprevusDesCartes();
}

/** Une case a changé : sa valeur, lue par sa forme, part à la route. Une case des lignes : toutes les lignes, telles que
 *  la route les lit ; la rubrique d'une ligne, par le geste `rubrique` sur ses lignes, que le moteur fait (la ligne
 *  repart à neuf dans sa rubrique, ses jours compris) ; ses jours, par le geste `jours` (sa quantité les suit). Une case qui n'est pas de la carte (le
 *  montant visé) n'écrit rien. */
async function caseChangee(div, x) {
  const bloc = x.closest(".case-lignes");
  if (bloc) {
    if (x.dataset.cle === "rubrique") {
      changer(div, [{ case: "ligne", valeur: { geste: "rubrique", ligne: +x.closest(".ligne-paie").dataset.ligne, rubrique: x.value } }]);
      return;
    }
    if (x.matches(".jours-case")) {
      changer(div, [{ case: "ligne", valeur: { geste: "jours", ligne: +x.closest(".ligne-paie").dataset.ligne, jours: lireLaCase(x).map(jourDe) } }]);
      return;
    }
    changer(div, [{ case: bloc.dataset.cle, valeur: lireLesLignes(bloc) }]);
    return;
  }
  const c = x.closest(".case[data-cle]");
  if (!c) return;
  const v = lireLaCase(c.querySelector("[data-case]"));
  if (v === undefined) return;
  const deFiche = caseDUneFiche(div, c.dataset.cle);
  if (deFiche) { changerLaFiche(div, deFiche, v); return; }
  changer(div, [{ case: c.dataset.cle, valeur: v }]);
}

/** LA CASE DE LA CARTE `div` QU'UN REFUS NOMME (`a_part.cle` : `changements[i].valeur`, ou `changements[i].valeur[k].cle`
 *  pour la case `cle` de la ligne `k` d'un bloc de lignes ; `avant` : le rang dans la charge du premier de
 *  `changements`) : elle garde ce qu'on a tapé, se marque, et dit pourquoi (sous sa ligne, ou sous la case). La page ne
 *  vérifie rien : elle montre la case que le moteur a nommée. Rend faux quand le refus ne nomme aucune case de la carte. */
function marquerLaCaseRefuseeDeLaCarte(div, changements, avant, e) {
  const a = refusDe(e).a_part;
  const m = a && a.cle && a.detail ? /^changements\[(\d+)\]\.valeur(?:\[(\d+)\]\.([a-z_]+))?/.exec(a.cle) : null;
  const ch = m ? changements[+m[1] - avant] : null;
  if (!ch || typeof ch.case !== "string") return false;
  if (m[2] === undefined) {
    const bloc = div.querySelector(`.case[data-cle="${CSS.escape(ch.case)}"]`);
    if (!bloc || !bloc.querySelector(":scope > [data-case]")) return false;
    fautesDesCases(div, [{ cle: ch.case, anomalie: { gravite: "erreur", message: a.detail } }]);
    const x = bloc.querySelector(":scope > [data-case]");
    if (x.focus) x.focus();
    return true;
  }
  const lignes = div.querySelector(`.case-lignes[data-cle="${CSS.escape(ch.case)}"]`);
  const rangee = lignes ? [...lignes.querySelectorAll(".ligne-paie[data-ligne]")][+m[2]] : null;
  const x = rangee ? [...rangee.querySelectorAll("[data-case][data-cle]")].find((c) => (c.dataset.cles || c.dataset.cle).split(" ")[0] === m[3]) : null;
  if (!x) return false;
  x.classList.add("faute");
  const avantLui = rangee.querySelector(":scope > .ligne-sous[data-refus]");
  if (avantLui) avantLui.remove();
  x.closest(".ligne-paie").insertAdjacentHTML("beforeend", `<div class="ligne-sous" data-refus><span class="avis-ligne">${enPhrase(a.detail)}</span></div>`);
  if (x.focus) x.focus();
  return true;
}

/** LES CHANGEMENTS D'UNE CARTE, ÉCRITS : la route écrit son brouillon (`enregistrer-saisie`) ; sur un engagement validé,
 *  le brouillon posé par-dessus lui, qui reste validé. La carte se redessine de ce qu'elle rend. */
async function changer(div, changements) {
  const mois = MOIS_AFFICHE;
  // Ce que la boîte du montant visé disait d'où l'on part ne vaut plus.
  fermerLaVisee(div);
  noteSaisie("Enregistrement…");
  let r;
  // Le rang du premier de ces changements dans la charge envoyée (après ceux d'une carte proposée).
  let avant = 0;
  try {
    // La carte visée se lit à son tour : une carte neuve écrite par l'appel d'avant a désormais son identité. Une carte
    // proposée pas encore écrite s'écrit par le geste que sa route a rendu (`enregistrer`), ses changements d'abord.
    r = await aSonTour(() => {
      const g = !div.dataset.engagement && div._proposee;
      avant = g ? g.charge.changements.length : 0;
      if (g) return api(g.route, { ...g.charge, changements: g.charge.changements.concat(changements) });
      return api(ROUTES_DES_CARTES.enregistrer, { mois, changements, carte: carteVisee(div), details: [...joursOuverts(div)] });
    });
  } catch (e) {
    noteSaisie(`${motDe("non_enregistre")} ${e.message}`);
    dire(e, "erreur");
    // Une valeur que la route refuse reste telle qu'on l'a tapée, sur la case qu'elle nomme, avec ce qui ne va pas :
    // illisible n'est pas vide. Sans case nommée, la carte revient à ce qui est écrit.
    if (!marquerLaCaseRefuseeDeLaCarte(div, changements, avant, e)) dessinerCarte(div);
    return;
  }
  poserLaCarteEcrite(div, r);
  // Ses dates l'ont fait passer dans un autre mois : l'écran le suit (`suivreLaCarte`).
  if (r.mois !== mois) {
    await relireLEtat();
    try { await suivreLaCarte(div, r); } catch (e) { dire(e, "erreur"); }
    noteSaisie(r.enregistre_dit);
    return;
  }
  // Un engagement auquel il manque un fait s'enregistre aussi : sa carte dit ce qui manque, et la ligne d'état le rappelle.
  // La note est celle de la route (`enregistre_dit`), l'heure ou que rien n'a changé.
  noteSaisie(r.enregistre_dit);
  redessinerSousLeCurseur(div);
  // Le mois tel que la route l'a écrit (`apercu`) : le net de la carte et les nombres du mois se montrent de sa réponse.
  await calculerApercu(r.apercu, true);
  peindreCeQuiSuitLaCarte(mois, r);
}

/** CE QUI DÉPEND D'UNE CARTE QU'ON VIENT D'ÉCRIRE, tel que la réponse de son écriture le rend (`r`) : son état est sur
 *  sa carte (`carte`, posée par `poserLaCarteRendue`), les étapes du mois dans `etat_du_mois` (une carte qui se complète
 *  n'est plus « à compléter », une carte de plus compte dans la DSN), quand l'écriture les change ; absentes, rien ne
 *  change ; rien ne se relit. Les imprévus et l'historique ne
 *  dépendent pas d'un brouillon : ils se relisent à la validation, ou quand le mois s'affiche. */
function peindreCeQuiSuitLaCarte(mois, r) {
  if (MOIS_AFFICHE !== mois || !r.etat_du_mois) return;
  dessinerActions(mois, r.etat_du_mois);
}

/** LA CARTE `div` ÉCRITE, telle que `enregistrer-saisie` la rend (`r`) : son identité, son brouillon, ce qu'elle montre. */
function poserLaCarteEcrite(div, r) {
  div.dataset.engagement = JSON.stringify(r.engagement);
  div._proposee = null;
  div._carte = r.brouillon;
  // Quand l'écriture a fait naître sa première ligne, la route rend ce que la carte montre (`ouvertes`) : il vaut
  // jusqu'à la paie que l'aperçu rendra. Sinon (`null`), la carte garde ce qu'elle montrait.
  if (r.ouvertes) div._ouvertes = r.ouvertes;
  div._aCompleter = r.a_completer;
  // LA CARTE TELLE QUE CETTE ÉCRITURE L'A LAISSÉE (`carte`), gestes compris : celle qu'elle fait naître les montre
  // aussitôt ; validée, ceux que son brouillon laisse (« Annuler » et « Modifier l'engagement » avec lui).
  poserLaCarteRendue(div, r.carte);
  // Validée, on y travaille : elle reste ouverte, même revenue telle qu'elle est validée.
  if (carteValidee(div)) div._ouverte = true;
}

/** UN SEUL LOGICIEL : LES ROUTES QUE LA LIGNE DE COMMANDE FAIT SERVIR PAR LA FENÊTRE (`servies`), qu'elles lisent ou
 *  qu'elles écrivent, se montrent comme après un clic sur ce geste (`montrerLaRouteServie`). La fenêtre rend celles
 *  d'après la dernière vue quand il y en a (la première fois, le dernier numéro seul) ; la page les montre, puis attend
 *  les suivantes. Une page neuve prend la suite (son nom, `page`). Un refus de `servies` veut toujours dire que cette
 *  page ne suit plus (une page neuve a pris la suite, la compagnie s'est fermée) : elle le dit et s'arrête. */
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

/** LA PORTE D'UNE PLACE (`data-place`, le nom que la fiche de la route donne à son écran) : l'onglet ou la page du
 *  menu qui l'ouvre. Les trois fiches (« Configuration › Employeur, Salariés, Spectacles ») : celle que la charge nomme (`nom`), sinon celle qui est ouverte. */
function porteDeLaPlace(place, charge) {
  const portes = [...document.querySelectorAll("[data-place]")].filter((p) => place.startsWith(p.dataset.place));
  return portes.find((p) => charge.nom && p.dataset.fiche === charge.nom) || portes.find((p) => p.classList.contains("actif")) || portes[0];
}

/** ALLER À LA PLACE D'UNE ROUTE, comme d'un clic sur son onglet, puis sur sa page du menu ; le mois que la charge nomme
 *  (`mois`), comme d'un choix dans le mois ; la fiche qu'elle nomme (`nom`, `cle`), comme d'un clic dans sa liste. Rend
 *  vrai si la page a changé d'écran : il se dessine alors lui-même. Le bandeau et la boîte « Un problème, une idée ? »
 *  sont toujours là : rien à ouvrir. */
async function allerALaPlace(place, charge) {
  const porte = porteDeLaPlace(place, charge);
  if (!porte || !(porte.dataset.vue || porte.dataset.fiche)) return false;
  let change = false;
  if (porte.dataset.fiche) {
    if (document.getElementById("vue-configuration").classList.contains("cachee")) {
      document.querySelector('.onglets button[data-vue="configuration"]').click();
      change = true;
    }
    if (["entreprise", "salarie", "spectacle"].includes(charge.nom) && (charge.nom !== FICHE_ACTIVE || (charge.cle ?? null) !== CLE_ACTIVE)) {
      await ouvrirFicheImportee(charge.nom, charge.cle ?? null);
      return true;
    }
    if (!porte.classList.contains("actif")) { porte.click(); change = true; }
    return change;
  }
  if (!porte.classList.contains("actif")) { porte.click(); change = true; }
  if (porte.dataset.vue === "paie" && typeof charge.mois === "string" && charge.mois !== MOIS_AFFICHE) {
    allerAuMois(charge.mois);
    change = true;
  }
  return change;
}

/** UNE ROUTE SERVIE SE MONTRE (`x` : sa route, sa charge sans secrets, sa réponse) : la page va où sa fiche la place,
 *  comme d'un clic. Ce qu'elle a écrit se montre comme après le clic de la page sur ce geste : une carte écrite (la
 *  réponse d'`enregistrer-saisie`) se repeint seule ; toute autre écriture sur le mois affiché le relit ; ailleurs,
 *  l'écran se redessine (s'il porte une saisie non enregistrée, la boîte le demande, `quitterLEcran`). Une lecture
 *  sur l'écran déjà ouvert n'y change rien. */
async function montrerLaRouteServie(x) {
  const fiche = CATALOGUE[x.route];
  const ecrit = !!fiche && fiche.acte !== "lit";
  if (ecrit) oublierLeMois();
  const change = fiche && fiche.ecran ? await allerALaPlace(fiche.ecran, x.charge) : false;
  if (!ecrit) return;
  relireLEtat();
  if (change || !x.reponse.ok) return;
  const vue = document.querySelector(".onglets button.actif").dataset.vue;
  if (vue === "paie") { await apresUneEcritureDuMois(x); return; }
  if (!(await quitterLEcran())) return;
  if (vue === "configuration") dessinerConfig();
  if (vue === "historique") dessinerHistorique();
  if (vue === "exports") dessinerExports();
}

/** Ce qu'une écriture servie montre sur le mois affiché, comme après le clic de la page sur ce geste : la route servie
 *  par la ligne de commande, ou un brouillon (`retirerLeJour`), ne passe pas par `appelerMoteur` de cette page ; le mois
 *  se relit par la même fonction (`relireLeMoisAffiche`). */
async function apresUneEcritureDuMois(x) {
  const mois = MOIS_AFFICHE;
  if (!mois) return;
  const r = x.reponse.resultat;
  if (r.engagement && r.brouillon && r.apercu && r.mois === mois) {
    const id = JSON.stringify(r.engagement);
    const div = [...document.querySelectorAll("#engagements .engagement")].find((d) => d.dataset.engagement === id);
    if (div) {
      poserLaCarteEcrite(div, r);
      redessinerSousLeCurseur(div);
      await calculerApercu(r.apercu, true);
      peindreCeQuiSuitLaCarte(mois, r);
      return;
    }
  }
  if (x.charge.mois === mois || r.mois === mois) {
    oublierLesBulles();
    await relireLeMoisAffiche();
  }
}

/** UNE ÉCRITURE EST ENCORE EN ROUTE : la carte telle que la route vient de la rendre n'a pas ce qu'elle écrit, et se
 *  redessiner l'effacerait. Rend vrai, et la carte se redessine quand tout est écrit. */
function attendreLesEcritures(div) {
  if (toutEstEcrit()) return false;
  div._aRedessiner = true;
  if (div._attendTout) return true;
  div._attendTout = true;
  enregistrerSaisie().then(() => {
    div._attendTout = false;
    if (div.isConnected && div._aRedessiner) redessinerSousLeCurseur(div);
  });
  return true;
}

/** LE CURSEUR DANS UNE CASE DE TEXTE OÙ L'ON N'A RIEN TAPÉ (on y a cliqué en fermant le calendrier, on y est passé) : la
 *  carte se redessine et le curseur revient dans la même case. Rend faux quand on y tape : rien n'est redessiné. */
function redessinerEnGardantLeCurseur(div) {
  const a = document.activeElement;
  if (!curseurDansUneCase(div) || a.value !== a.defaultValue || PROPOSITIONS_OUVERTES) return false;
  const cases = () => [...div.querySelectorAll("input:not(.liste-tape), textarea")];
  // Sa ligne, son jour et sa clé : une colonne ou un jour qui s'ajoute ne déplace pas le curseur.
  const ou = (x) => {
    const d = (x.closest("[data-case], [data-cle]") || x).dataset;
    return JSON.stringify([x.closest(".ligne-paie")?.dataset.ligne, d.cle, d.jour, d.jourCle, d.jourCase, x.dataset.colonne]);
  };
  const place = ou(a);
  const rang = cases().filter((x) => ou(x) === place).indexOf(a);
  const [debut, fin] = [a.selectionStart, a.selectionEnd];
  div._aRedessiner = false;
  dessinerCarte(div);
  const b = cases().filter((x) => ou(x) === place)[rang];
  if (!b) return true;
  b.focus({ preventScroll: true });
  if (debut != null) b.setSelectionRange(debut, fin);
  return true;
}

/** UNE CARTE CHANGÉE SE REDESSINE, quand tout est écrit (`attendreLesEcritures`). Le curseur dans une case de texte où
 *  l'on tape : elle ne se redessine pas sous les doigts, seuls sa paie et ses états se repeignent, et elle se redessine
 *  quand le curseur la quitte (`focusout`). Un bouton ou une liste choisie qui garde le curseur ne retient rien. */
function redessinerSousLeCurseur(div) {
  const attend = attendreLesEcritures(div);
  if (!attend && !CALENDRIER_OUVERT && redessinerEnGardantLeCurseur(div)) return;
  if (attend || curseurDansUneCase(div)) {
    div._aRedessiner = true;
    peindreLaPaie(div);
    peindreLesEtats(div);
  } else if (CALENDRIER_OUVERT) { peindreLaPaie(div); peindreLesEtats(div); }
  else { div._aRedessiner = false; dessinerCarte(div); }
}

/** Le curseur est-il dans une case de texte de la carte (qu'on tape, qu'on colle) ? */
function curseurDansUneCase(div) {
  const a = document.activeElement;
  return div.contains(a) && a.matches("input:not(.liste-tape), textarea");
}

/** Une carte qui ne s'est pas redessinée sous le curseur (`changer`) se redessine quand il la quitte. */
document.addEventListener("focusout", (ev) => {
  const div = ev.target.closest && ev.target.closest("#engagements .engagement");
  if (!div || !div._aRedessiner || div.contains(ev.relatedTarget) || CALENDRIER_OUVERT || attendreLesEcritures(div)) return;
  div._aRedessiner = false;
  if (div.isConnected) dessinerCarte(div);
});

/** Après une écriture : l'historique des mois s'oublie ; il se relit quand on le montre. */
async function relireLEtat() {
  oublierLHistorique();
}

/** L'ÉCRAN SUIT LA CARTE ÉCRITE `div`, là où la route la montre (`r.mois`, et `r.engagement`, son identité dans cet
 *  écran) : tant qu'une de ses dates tombe dans le mois affiché, la route rend ce mois, et rien ne bouge. Sinon l'écran
 *  charge le mois qu'elle dit et y rouvre la carte comme elle était ouverte : ouverte d'un clic, sa fin, « Avancé », ses
 *  bulles et ses « par jour ». `refermer` : un engagement validé qu'on vient de modifier s'y montre fermé, comme au même
 *  mois (`chargerMois(mois, true)`). */
async function suivreLaCarte(div, r, refermer = false) {
  const modif = !!div._ouverte;
  const ouverte = commeElleEtaitOuverte(div);
  fermerLesCalendriers();
  await chargerMois(r.mois);
  if (MOIS_AFFICHE !== r.mois) return;
  const id = JSON.stringify(r.engagement);
  const la = [...document.querySelectorAll("#engagements .engagement")].find((d) => d.dataset.engagement === id);
  if (!la) return;
  Object.assign(la, ouverte);
  if (modif && !refermer) await ouvrirEnModification(la);
  else dessinerCarte(la);
  la.scrollIntoView({ block: "center" });
}

/* ------------------------------------------------ ce que l'aperçu dit de sa paie */

/** Les chevrons d'un contrat sur plusieurs mois (`ch` : le côté où il déborde du mois, ce qu'il en dit, et le mois où
 *  mène le clic). */
function chevronsDe(ch) {
  if (!ch) return "";
  const un = (sens, signe) => (ch[sens] ? `<button type="button" class="chevron-pluri ${sens}" data-vers="${echapper(ch[sens].vers)}"
    title="${echapper(ch[sens].dit)}" aria-label="${echapper(ch[sens].dit)}">${signe}</button>` : "");
  return un("avant", "&#x2039;") + un("apres", "&#x203A;");
}

/** LE TIRET « RÉDUIRE », celui de la fenêtre (son signe, son nom), en haut à droite de ce qui est ouvert : `faire` le
 *  réduit. */
function tiret(faire) {
  const deLaFenetre = document.getElementById("fenetre-reduire");
  const b = document.createElement("button");
  b.type = "button";
  b.className = "reduire";
  b.title = deLaFenetre.title;
  b.setAttribute("aria-label", deLaFenetre.title);
  b.textContent = deLaFenetre.textContent;
  b.onclick = (ev) => { ev.preventDefault(); ev.stopPropagation(); faire(); };
  return b;
}

/** CE QUI SE DÉPLIE EN BLOC et se réduit de son tiret ; un mot qui s'explique dans une phrase ou une bulle, une case qui
 *  s'ouvre à sa place dans une ligne se referment du mot qui les a ouverts. */
const SE_REDUIT = ".detail-contrat, .e-avance, .rangs-avances, .relire, .bloc-replie, .bloc.avance, .historique-fiche, .rang-deplie, .c-section, .c-texte";
document.addEventListener("toggle", (ev) => {
  const d = ev.target;
  if (!(d instanceof HTMLDetailsElement) || !d.open || !d.matches(SE_REDUIT) || d.querySelector(":scope > .reduire")) return;
  d.append(tiret(() => { d.open = false; }));
}, true);

/** LE TIRET D'UNE CARTE VALIDÉE OUVERTE, en haut à droite, celui de la fenêtre et son mot : il la réduit à sa ligne
 *  (`reduireLaCarte`), comme un clic hors de toute carte ou Échap. Une carte en saisie n'a pas de ligne où se réduire. */
function poserLeTiret(div) {
  if (!carteValidee(div)) return;
  div.append(tiret(() => reduireLaCarte(div)));
}

/** Pose les chevrons `ch` au bord de `div` : ceux de sa ligne fermée, ou de sa paie ouverte. */
function poserLesChevrons(div, ch) {
  div.querySelectorAll(":scope > .chevron-pluri").forEach((c) => c.remove());
  div.insertAdjacentHTML("beforeend", chevronsDe(ch));
  div.querySelectorAll(":scope > .chevron-pluri").forEach((b) => {
    b.onclick = (ev) => { ev.preventDefault(); ev.stopPropagation(); allerAuMois(b.dataset.vers); };
  });
}

/** AU-DESSUS DES MONTANTS : ce que l'aperçu dit du contrat (`contrat_dit` : ses bornes et ses jours travaillés, les cases que
 *  la carte rend sans les faire saisir, lues là seulement ; ce que le mois paye, son contrat, son bulletin, un mois sans
 *  paie), et son survol (`contrat_survol`). Une carte à compléter, ses bornes quand elle les sait. */
function peindreLeContrat(div) {
  const cible = div.querySelector(".e-montre");
  if (!cible) return;
  const p = div._paie;
  if (p && p.a_completer) { cible.innerHTML = p.contrat_dit ? echapper(p.contrat_dit) : ""; return; }
  if (!p) { cible.innerHTML = ""; return; }
  cible.innerHTML = `<span${p.contrat_survol ? ` title="${echapper(p.contrat_survol)}"` : ""}>${echapper(p.contrat_dit)}</span>`;
}

/** Sous les cases : ce que l'aperçu dit du contrat, puis ce qui manque à l'engagement, ou son net, son brut et son coût,
 *  et ce qu'il en dit (`apercu`, la paie de son identité) ; la boîte du montant visé, si elle est ouverte. */
function peindreLaPaie(div) {
  poserLesChevrons(div, div._paie?.contrat?.chevrons);
  peindreLeContrat(div);
  peindreLesMontants(div);
  peindreLesMontantsDesLignes(div);
  poserLaVisee(div);
}

/** LE MONTANT DE CHAQUE LIGNE, tel que la paie rendue le dit (`carte.lignes`), sous la colonne du montant : il suit la
 *  touche, même quand la carte ne se redessine pas sous les doigts (`onYTape`). Un montant `null` vide sa cellule ; un
 *  montant qui arrive s'y pose, là où la ligne a sa cellule (`montantDeLaLigne`). Une ligne au montant le tape sous la
 *  colonne (sa case `montant`) : il y est déjà. Une ligne sans montant dont des cases
 *  se posent sur la ligne n'en a pas (`cellule`, `avance.js`) : le montant qui lui arrive change sa mise en page, et la
 *  carte se redessine, tout de suite si le curseur n'est pas dans une de ses cases de texte, sinon quand il la quitte. */
function peindreLesMontantsDesLignes(div) {
  const r = rendueDe(div);
  if (!r) return;
  let sansCellule = false;
  div.querySelectorAll(".ligne-paie[data-ligne]").forEach((rangee) => {
    const i = +rangee.dataset.ligne;
    const rendue = r.lignes.find((x) => x.ligne === i);
    const cellule = rangee.querySelector(":scope > .colonne.montant-rendu");
    if (cellule) cellule.outerHTML = montantDeLaLigne(rendue, i);
    else if (rendue && rendue.montant != null && !rangee.querySelector('[data-case][data-cle="montant"]')) sansCellule = true;
  });
  if (!sansCellule) return;
  if (curseurDansUneCase(div) || CALENDRIER_OUVERT) div._aRedessiner = true;
  else dessinerCarte(div);
}

function peindreLesMontants(div) {
  const cible = div.querySelector(".e-paie");
  if (!cible) return;
  const p = div._paie;
  // La paie de la carte dit ce qui lui manque ; une carte sans paie (jamais calculée) garde ce que sa lecture en a dit.
  const manque = p ? p.a_completer : div._aCompleter;
  if (manque) {
    cible.innerHTML = `<div class="encart faire"><b>${echapper(manque.titre)}</b> ${erreurEnClair(manque.phrase)}${htmlDeLaCaseARemplir(manque.remplir)}${htmlDeLaDemande(manque.redire)}</div>`;
    return;
  }
  if (!p) { cible.innerHTML = ""; return; }
  // Les montants que la paie montre (`montants`, le net en tête) ; celui qui se vise (`se_vise`) se clique, et porte sa
  // cible.
  const montant = (m) => (m.se_vise
    ? `<button type="button" class="lien montant-vise" data-viser-cible="${echapper(m.se_vise)}"><b>${echapper(euros(m.montant))}</b></button>`
    : `<b>${echapper(euros(m.montant))}</b>`);
  const [tete, ...autres] = p.montants;
  cible.innerHTML = `
    <p class="e-net">${echapper(tete.libelle)} ${montant(tete)}
      ${autres.map((m) => `<span class="e-cout">${echapper(m.libelle)} ${montant(m)}</span>`).join("")}</p>
    ${p.avertissements.map((a) => `<div class="encart faire">${avisAvecLien(a)}</div>`).join("")}
    ${p.informations.map((a) => `<div class="encart info">${avisAvecLien(a)}</div>`).join("")}
    ${(p.a_dire || []).map((m) => `<div class="encart info">${echapper(m.trouver)}
      <button type="button" class="lien" data-manque-champ="${echapper(m.champ)}" data-manque-onglet="${echapper(m.onglet)}"
        data-manque-fiche="salarie" data-manque-cle="${echapper(m.salarie)}">${echapper(m.ou)}</button></div>`).join("")}
    ${tropPercuDuBloc(p.trop_percu)}
    ${conseilDuBloc([p])}`;
  brancherLeTropPercu(div, cible, p.trop_percu);
}

/** CE QUE LE SALARIÉ DOIT D'UNE PAIE VERSÉE EN TROP (`trop_percu` de sa paie), un encart par chose que la route dit : sa
 *  phrase, le geste qui pose la ligne de la retenue (`retenir`), et ceux qui notent (`gestes`). */
function tropPercuDuBloc(liste) {
  return (liste || []).map((t) => `<div class="encart faire trop-percu">${enPhrase(t.phrase)} ${t.retenir ? boutonDeLigne("retenir-trop-percu", t.retenir) : ""}${boutonsDesGestes(t.gestes)}</div>`).join("");
}

function brancherLeTropPercu(div, cible, liste) {
  cible.querySelectorAll(".trop-percu").forEach((zone, i) => {
    zone.querySelectorAll(".retenir-trop-percu").forEach((b) => { b.onclick = () => changer(div, [JSON.parse(b.dataset.changement)]); });
    brancherLesGestes(zone, liste[i].gestes, {}, (r) => dire(r.phrase));
  });
}

/** Une case de la carte où l'on tape a le curseur : la carte ne se redessine pas sous les doigts. Une case qu'on coche
 *  ne retient rien en cours : la carte se redessine. */
const onYTape = (div) => div.contains(document.activeElement) && document.activeElement.type !== "checkbox";

/** Ce que l'aperçu rend pour chaque carte ouverte : la paie de son identité (une carte jamais écrite n'en a pas ; celle
 *  d'une carte fermée est sur sa ligne, `dessinerLaLigne`). `seule` : la
 *  réponse d'une écriture, qui ne rend que la carte écrite ; les autres n'ont pas changé et restent telles qu'elles sont. */
function poserLesPaies(a, seule = false) {
  document.querySelectorAll("#engagements .engagement").forEach((div) => {
    const p = div.dataset.engagement ? a.paies.find((x) => JSON.stringify(x.engagement) === div.dataset.engagement) : null;
    if (!p && (seule || carteFermee(div))) return;
    // Validée et ouverte d'un clic, le mois ne rend pas sa paie : elle se relit seule.
    if (!p && div._ouverte) { lireLaCarteOuverte(div).then((lue) => { if (lue) dessinerCarte(div); }); return; }
    const avant = div._paie;
    div._paie = p || null;
    // Sa paie rendue, ce que la route disait de ses cases avant elle (`ouvertes`) ne vaut plus : la carte se redessine.
    const oubliees = !!(p && p.carte && div._ouvertes);
    if (oubliees) div._ouvertes = null;
    // Un engagement validé modifié : sa carte est son brouillon, que le moteur calcule à sa place.
    if (p && p.brouillon) div._carte = p.brouillon;
    // Ce que la carte propose, ce qui ouvre ses branches et ce qu'elle offre de choisir viennent de sa paie : la carte se
    // redessine quand ils changent, sinon seule sa paie se repeint (une case qu'on tape ne se redessine pas sous les
    // doigts).
    const forme = (x) => JSON.stringify(x ? [x.propose, x.contrat, x.cases, x.aides_de_ligne, x.carte, x.brouillon, !x.a_completer] : null);
    try {
      const change = (oubliees || forme(avant) !== forme(div._paie)) && !CALENDRIER_OUVERT;
      const pret = change && !attendreLesEcritures(div);
      if (pret && !onYTape(div)) dessinerCarte(div);
      else if (pret && redessinerEnGardantLeCurseur(div)) return;
      else if (carteFermee(div)) dessinerLaLigne(div);
      else peindreLaPaie(div);
    } catch (e) {
      dessinerCarte(div);
    }
  });
}

/* ------------------------------------------------ viser un montant */

/** Ce que la carte dit d'elle-même à la route du montant visé : le mois, son identité, et la ligne visée (`null` : la
 *  carte). */
function contexteDuVise(div, ligne) {
  const c = { mois: MOIS_AFFICHE, engagement: JSON.parse(div.dataset.engagement) };
  return ligne == null ? c : { ...c, ligne };
}

/** Le montant cliqué que la boîte suit : celui de la ligne `ligne`, ou celui du bas qu'on a cliqué (`ancre` : sa cible). */
function ancreDeLaVisee(div, v) {
  return div.querySelector(v.ligne != null ? `.montant-vise[data-viser-ligne="${v.ligne}"]` : `.e-net .montant-vise[data-viser-cible="${v.ancre}"]`);
}

/** VISER UN MONTANT (`ajuster`) : un montant qui se vise, cliqué, ouvre sous lui une petite boîte, choisie sur la cible
 *  que la route lui donne (`data-viser-cible` : `se_vise` d'un des `montants` de la paie, ou de la ligne). La route, appelée sans
 *  montant, dit d'où l'on part (sa phrase, et `depart` : ce qui s'offre à viser, chacun son libellé et ce qu'il fait ;
 *  elle offre toujours au moins un montant). Un second clic sur le même montant la ferme. */
async function ouvrirLaVisee(div, b, ligne) {
  const ancre = ligne == null ? b.dataset.viserCible : null;
  const v = div._visee;
  if (v && v.ligne === ligne && v.ancre === ancre) { fermerLaVisee(div); return; }
  let r;
  try {
    r = await aSonTour(() => api(ROUTES_DES_CARTES.viser, contexteDuVise(div, ligne)));
  } catch (e) {
    dire(e, "erreur");
    return;
  }
  fermerLaVisee(div);
  const cible = b.dataset.viserCible;
  const choisi = r.depart.find((d) => d.cible === cible);
  div._visee = { ligne, ancre, phrase: r.phrase, depart: r.depart, mots: r.viser, cible, valeur: enEuros(choisi.montant, 2), erreur: null };
  poserLaVisee(div);
}

function fermerLaVisee(div) {
  div._visee = null;
  oterLaBoiteVisee(div);
}

/** Ôte la boîte du montant visé. Sa case a souvent le focus (« Entrée » valide) : il la quitte d'abord, car ôter une
 *  case qui a le focus déclenche la perte du focus pendant le retrait, et un second retrait. */
function oterLaBoiteVisee(div) {
  div.querySelectorAll(":scope > .boite-viser").forEach((x) => {
    if (x.contains(document.activeElement)) document.activeElement.blur();
    if (x.isConnected) x.remove();
  });
}

/** LA BOÎTE DU MONTANT VISÉ, en deux lignes : d'où l'on part (la phrase de la route), puis ses mots (`viser`) autour
 *  de sa case et de sa liste, « Viser [ ] € de [ ▾ ] [OK] » ; la case porte d'abord ce que fait le choix, et le reprend quand le choix change. Posée sous son montant,
 *  elle reste ouverte quand la carte se repeint ; son montant parti, elle se ferme. */
function poserLaVisee(div) {
  const v = div._visee;
  const ancre = v ? ancreDeLaVisee(div, v) : null;
  if (!v || !ancre) { if (v) fermerLaVisee(div); return; }
  let boite = div.querySelector(":scope > .boite-viser");
  if (!boite) {
    boite = document.createElement("div");
    boite.className = "boite-viser";
    boite.innerHTML = `<p class="visee-depart">${echapper(v.phrase)}</p>
      <p class="visee-cases">${echapper(v.mots.avant)}
        <input type="text" inputmode="decimal" class="visee-montant" value="${echapper(v.valeur)}"> ${echapper(v.mots.entre)}
        <select class="visee-cible">${v.depart.map((d) => `<option value="${echapper(d.cible)}"${d.cible === v.cible ? " selected" : ""}>${
          echapper(d.libelle)}</option>`).join("")}</select>
        <button type="button" class="secondaire visee-ok">${echapper(v.mots.bouton)}</button></p>
      ${v.erreur ? `<p class="erreur">${htmlDuRefus(v.erreur)}</p>` : ""}`;
    // Ses cases ne sont pas celles de la carte : leur changement n'écrit rien, un clic dedans ne la ferme pas.
    boite.onchange = (ev) => ev.stopPropagation();
    boite.onclick = (ev) => ev.stopPropagation();
    const montant = boite.querySelector(".visee-montant");
    montant.oninput = () => { v.valeur = montant.value; };
    boite.querySelector(".visee-cible").onchange = (ev) => {
      ev.stopPropagation();
      v.cible = ev.target.value;
      v.valeur = enEuros(v.depart.find((d) => d.cible === v.cible).montant, 2);
      montant.value = v.valeur;
    };
    montant.onkeydown = (ev) => { if (ev.key === "Enter") viserLeMontant(div); if (ev.key === "Escape") fermerLaVisee(div); };
    boite.querySelector(".visee-ok").onclick = () => viserLeMontant(div);
    div.appendChild(boite);
  }
  // Sous son montant, son bord droit sous le sien, sans sortir de la carte.
  const a = ancre.getBoundingClientRect(), c = div.getBoundingClientRect();
  boite.style.top = `${a.bottom - c.top + 4}px`;
  boite.style.left = `${Math.max(0, Math.min(a.right - c.left - boite.offsetWidth, c.width - boite.offsetWidth))}px`;
}

/** Un clic hors de la boîte et de son montant la ferme. */
document.addEventListener("click", (ev) => {
  document.querySelectorAll("#engagements .engagement").forEach((div) => {
    const dedans = ev.target.closest && div.contains(ev.target) && (ev.target.closest(".boite-viser") || ev.target.closest(".montant-vise"));
    if (div._visee && !dedans) fermerLaVisee(div);
  });
});

/** « OK » : la route trouve le taux qu'il faudrait (`trouve`), et la carte l'écrit comme si on le tapait. Un refus se dit
 *  dans la boîte. */
async function viserLeMontant(div) {
  const v = div._visee;
  if (!v) return;
  let r;
  try {
    r = await aSonTour(() => api(ROUTES_DES_CARTES.viser, { ...contexteDuVise(div, v.ligne), cible: v.cible, montant: v.valeur }));
  } catch (e) {
    v.erreur = e;
    oterLaBoiteVisee(div);
    poserLaVisee(div);
    return;
  }
  fermerLaVisee(div);
  dire(r.phrase);
  // Ce qui a été trouvé s'écrit par les changements que la route rend (`trouve.changements` : le taux de chaque ligne,
  // le salaire du mois).
  if (r.trouve.changements.length) await changer(div, r.trouve.changements);
}

/* ------------------------------------------------ l'état de l'engagement et ses gestes */

/** LA LIGNE D'UN ENGAGEMENT VALIDÉ (`_resume`, sa ligne fermée d'`etat-par-engagement`) : quand (ses jours travaillés du
 *  mois), qui et pour quoi (son spectacle, ce qu'il paie, un contrat repris), au survol son bulletin, son contrat et sa
 *  validation, ses trois carrés, son net payé. Un clic l'ouvre, toutes ses cases modifiables : rien ne s'écrit avant
 *  « Modifier l'engagement ». */
function dessinerLaLigne(div) {
  // Sa ligne pas encore lue, la carte attend : `peindreEtats` la dessine quand elle arrive ; refusée, la carte dit le
  // refus (`peindreLesEtats`).
  // Validée, elle s'ouvre encore d'un clic : sa carte se lit seule (`ouvrirEnModification`).
  if (!div._resume) {
    div.innerHTML = '<div class="e-imprevus"></div><div class="etats"></div>';
    peindreLesEtats(div);
    if (carteValidee(div)) rendreOuvrable(div.querySelector(".etats"), () => ouvrirEnModification(div));
    return;
  }
  const ligne = div._resume, q = ligne.quand;
  const copier = { ...DES_FERMEES.copier, charge: { ...DES_FERMEES.copier.charge, engagement: ligne.engagement } };
  const pourquoi = [ligne.pour_quoi, ligne.paye_dit, ligne.repris_dit].filter(Boolean).join(" · ");
  const detail = [ligne.bulletin_dit, ligne.numero_dit, ligne.validee_dit].filter(Boolean).join(" · ");
  div.innerHTML = `
    <div class="e-resume">
      <div class="carte-quand"${q && q.titre ? ` title="${echapper(q.titre)}"` : ""}>
        ${q ? `<b class="${q.epars ? "epars" : ""}">${echapper(q.jours || "")}</b><span>${echapper(q.mois)}</span>` : ""}</div>
      <div class="carte-qui" title="${echapper(detail)}"><span class="carte-nom"><b>${echapper(ligne.nom)}</b></span>
        <span class="discret">${echapper(pourquoi)}</span></div>
      <div class="carte-actes">${bandeauEtats(ligne, false)}</div>
      <div class="carte-net" title="${echapper(DES_FERMEES.net_paye_dit)}">${echapper(netPaye(ligne.net_paye))}</div>
      <span class="carte-modifier"><button class="lien carte-imprevu" title="${echapper(copier.libelle)}" aria-label="${echapper(copier.libelle)}">&hellip;</button></span>
    </div>
    <div class="e-imprevus"></div>`;
  poserLesChevrons(div, ligne.chevrons);
  const resume = div.querySelector(".e-resume");
  rendreOuvrable(resume, () => ouvrirEnModification(div), DES_FERMEES.voir);
  const porte = div.querySelector(".carte-imprevu");
  porte.onclick = (ev) => { ev.preventDefault(); ev.stopPropagation(); menuDeLaLigne(porte, copier); };
  peindreImprevusDesCartes();
}

/** Sous une carte ouverte : son état (`etat-par-engagement`) et ses gestes ; validée, quand (`valide_dit`), ses pièces et
 *  ses versions. */
function peindreLesEtats(div) {
  const cible = div.querySelector(".etats");
  if (!cible) return;
  const ligne = div._ligne;
  // LES GESTES DE LA CARTE, tels que la dernière réponse qui l'a portée les rend (`poserLaCarteRendue`), toujours ; le
  // refus de ses états se dit à côté d'eux, à la place de ses carrés. La porte des imprévus (`imprevu` : son mot, et la
  // charge de la boîte qu'elle ouvre) : celle d'un engagement validé.
  const g = div._gestes;
  const imprevu = g && g.imprevu ? `<button type="button" class="lien e-imprevu-btn">${echapper(g.imprevu.libelle)}</button>` : "";
  // « Avancé » (`titreDeLAvance`) s'ouvre par un geste de cette rangée, à côté des autres ; ses cases viennent au-dessus
  // d'elle.
  const replie = div.querySelector(":scope > .e-avance");
  const avance = replie ? `<button type="button" class="lien e-avance-btn" aria-expanded="${replie.open}">${echapper(titreDeLAvance(div))}</button>` : "";
  const bouton = (a, classe) => (a ? `<button class="${classeDuGeste(a)} ${classe}">${echapper(a.libelle)}</button>` : "");
  // Validé et ouvert : il se réduit d'un clic à côté (`reduireLaCarte`) ;
  // avec un brouillon, « Annuler » et « Modifier l'engagement », en bas.
  const refus = div._refusDeLaCarte ? `<span class="encart erreur">${htmlDuRefus(div._refusDeLaCarte)}</span>` : "";
  const gestes = refus + (g
    ? [bouton(g.attestation, "e-attestation"), bouton(g.retirer, "retirer-engagement"), bouton(g.annuler, "v-annuler"), bouton(g.modifier, "v-modifier"),
      bouton(g.valider, "v-valider")].join("")
    : "");
  const valide = carteValidee(div);
  // Les pièces parties s'ouvrent par leur carré (`lien`, `bandeauEtats`) : la ligne de la validation ne les redit pas,
  // ni le nom et le spectacle, que les cases de la carte disent.
  const fait = valide && ligne ? [ligne.valide_dit ? `<b>${echapper(ligne.valide_dit)}</b>` : "", versionsDe(ligne)]
    .filter(Boolean).join(" · ") : "";
  cible.innerHTML = `${ligne && ligne.carres ? bandeauEtats(ligne, true, valide) : ""}
    <div class="validation${valide ? " faite" : ""}">${fait ? `<span>${fait}</span>` : ""}<span class="boutons">${avance}${imprevu}${gestes}</span></div>`;
  brancherRecu(div);
  const sur = (s, f) => { const b = cible.querySelector(s); if (b) b.onclick = (ev) => { ev.preventDefault(); f(ev); }; };
  sur(".v-valider", () => validerLaCarte(div, g.valider));
  sur(".v-modifier", () => modifierLaCarte(div, g.modifier));
  sur(".v-annuler", () => annulerLaCarte(div, g.annuler));
  sur(".retirer-engagement", () => retirerLaCarte(div, g.retirer));
  sur(".e-imprevu-btn", (ev) => { ev.stopPropagation(); menuImprevu(ev.currentTarget, { div, charge: g.imprevu.charge }); });
  sur(".e-attestation", () => ouvrirGeste(g.attestation));
  sur(".e-avance-btn", () => { if (replie) replie.open = !replie.open; });
  sur(".carte-versions", (ev) => { ev.stopPropagation(); ouvrirGeste(ligne.versions.ouvrir); });
  cible.querySelectorAll(".v-pieces").forEach((b) => { b.onclick = () => ouvrirGeste(ligne.carres[+b.dataset.carreLien].lien); });
}

/** LA CARTE `div` TELLE QUE LA DERNIÈRE RÉPONSE QUI LA PORTE LA REND (`carte` : sa `sorte`, ses `gestes`, toujours, et
 *  ses `etats`, sa ligne entière, ou le `refus` de leur calcul, qui ne remplace que ses carrés), comme
 *  `etat-par-engagement` la rend et chaque route qui pose ou change une carte. Elle remplace ce que la carte montrait ;
 *  rien d'une réponse plus ancienne ne reste. Retirée, elle n'a plus rien ; neuve, elle est en saisie ; écrite, elle
 *  dit si elle est validée (`validee`). */
function poserLaCarteRendue(div, carte) {
  div._gestes = carte.sorte === "retiree" ? null : carte.gestes;
  div._validee = { ecrite: carte.validee, neuve: false }[carte.sorte] ?? null;
  div._ligne = carte.etats || null;
  div._refusDeLaCarte = carte.refus ? erreurDuRefus(carte.refus) : null;
}

/** LA LIGNE OUVERTE D'UNE CARTE, telle qu'`etat-par-engagement` la rend (`validee`, et ses `etats` ou le `refus` de leur
 *  calcul) : la carte garde les gestes que la route `saisie` lui a rendus, et prend ceux que sa ligne porte (une carte en
 *  saisie, une carte fermée dont la ligne refuse). */
function poserLaLigneOuverte(div, ligne) {
  if (ligne.gestes) div._gestes = ligne.gestes;
  div._validee = ligne.validee;
  div._ligne = ligne.etats || null;
  div._refusDeLaCarte = ligne.refus ? erreurDuRefus(ligne.refus) : null;
}

/** LES LIGNES DES ENGAGEMENTS DU MOIS (`lu` : `{ lignes }`, par identité d'engagement, ou `{ refus }`), posées sur leurs
 *  cartes écrites : une carte qui change d'état (validée, ou plus) se redessine, une autre ne repeint que son état. Une
 *  ligne ouverte se pose sur sa carte (`sorte`, `poserLaLigneOuverte`). Le mois refusé, la carte dit le refus à
 *  la place de ses carrés ; fermée, un clic l'ouvre avec ses gestes ; une carte écrite que le mois ne rend plus perd sa ligne d'avant, et garde ses
 *  gestes. Une carte neuve n'a pas d'engagement dans le mois : seules ses propres réponses la portent. Une carte ouverte
 *  d'un clic que le mois ne rend que fermée (validée, rien de changé) reste telle que sa dernière réponse entière l'a
 *  rendue, et retient sa ligne fermée (`_resume`) pour quand elle se réduira. */
function peindreEtats(lu) {
  document.querySelectorAll("#engagements .engagement").forEach((div) => {
    if (!div.dataset.engagement) return;
    const ligne = lu.lignes ? lu.lignes.get(div.dataset.engagement) : null;
    div._resume = ligne && !ligne.sorte ? ligne : null;
    if (div._resume && div._ouverte) return;
    const avant = carteValidee(div);
    if (ligne && ligne.sorte) poserLaLigneOuverte(div, ligne);
    // Une ligne fermée est celle d'une carte validée, telle quelle.
    else if (ligne) { div._ligne = null; div._validee = true; div._refusDeLaCarte = null; }
    else { div._ligne = null; div._refusDeLaCarte = lu.refus || null; }
    const valide = carteValidee(div);
    poserLEtatDeLaCarte(div);
    try {
      if (avant !== valide) dessinerCarte(div);
      else if (carteFermee(div)) dessinerLaLigne(div);
      else peindreLesEtats(div);
    } catch (e) {
      dessinerCarte(div);
    }
  });
}

/** « Valider l'engagement » (`geste`, de la ligne de la carte) : ce qui s'écrit encore s'écrit d'abord ; puis la route
 *  valide le brouillon écrit, ou dit le fait qui lui manque sans rien écrire. Validé, le mois se relit
 *  (`appelerMoteur`) : la carte se referme en sa ligne. */
async function validerLaCarte(div, geste) {
  try {
    await enregistrerSaisie();
    // Une carte validée compte au palier des autres cartes de son salarié : leur aide se redemande.
    oublierLesBulles();
    const r = await aSonTour(() => api(geste.route, geste.charge));
    poserLaCarteRendue(div, r.carte);
    dire(r.phrase);
    // Validée, elle compte dans l'historique des mois.
    relireLEtat();
  } catch (e) { dire(e, "erreur"); }
}

/** « Annuler » (`geste`, de la carte validée `div`), et « Retirer cet engagement » d'une carte neuve
 *  jamais écrite : la route du geste joue (« Annuler » efface le brouillon, la carte validée reste telle qu'elle est,
 *  et le mois se relit, `appelerMoteur` ; une carte neuve relit le mois, qui ne la montre pas). */
async function annulerLaCarte(div, geste) {
  try {
    const r = await aSonTour(() => api(geste.route, geste.charge));
    // Écrite, la carte telle que le geste l'a laissée ; jamais écrite, elle n'existait que sur l'écran : elle part.
    if (!div.dataset.engagement) { div.remove(); return; }
    poserLaCarteRendue(div, r.carte);
    refermerLaCarte(div);
  } catch (e) { dire(e, "erreur"); }
}

/** « Retirer cet engagement » (`geste`, de la carte `div`) : la route décide (rien de parti, il s'efface ; un envoi parti,
 *  elle avertit, et la page propose de le rendre non actif) ; le mois se relit (`appelerMoteur`). */
async function retirerLaCarte(div, geste) {
  const charge = geste.charge;
  try {
    await enregistrerSaisie();
    let r = await api(geste.route, charge);
    if (r.avertissement) {
      const oui = await confirmerLeGeste(r.avertissement);
      if (!oui) return;
      r = await api(geste.route, { ...charge, ...oui });
    }
    poserLaCarteRendue(div, r.carte);
    dire(r.phrase);
    div._ouverte = false;
  } catch (e) { dire(e, "erreur"); }
}

/** UN CLIC SUR UN ENGAGEMENT VALIDÉ L'OUVRE, toutes ses cases modifiables ; ce qu'on y change s'écrit dans son
 *  brouillon, et l'engagement validé ne change qu'à « Modifier l'engagement ». Fermé, il n'est que sa ligne (`saisie`,
 *  `apercu` et `etat-par-engagement` du mois) : le reste se lit à l'ouverture (`lireLaCarteOuverte`). */
async function ouvrirEnModification(div) {
  // Les autres restent comme elles sont : on en ouvre plusieurs pour les comparer.
  if (carteFermee(div)) {
    if (!(await lireLaCarteOuverte(div))) return null;
  } else if (!carteValidee(div)) return null;
  div._ouverte = true;
  dessinerCarte(div);
  return div;
}

/** Une carte qu'on regardait, que la relecture du mois a posée fermée, se rouvre ; réduite avant d'être lue
 *  (`_seRouvre` effacé par `reduireLesCartes`), elle reste fermée. */
async function rouvrirLaCarte(div) {
  div._seRouvre = true;
  const lue = await lireLaCarteOuverte(div);
  const voulue = div._seRouvre;
  div._seRouvre = false;
  if (!lue || div._ouverte) return;
  if (voulue) div._ouverte = true;
  else refermerLaCarte(div);
  dessinerCarte(div);
}

/** Les cartes validées ouvertes (`carteFermee` faux) : d'un clic, ou avec un brouillon par-dessus elles. Celles qui se
 *  réduisent. */
function cartesOuvertes() {
  return [...document.querySelectorAll("#engagements .engagement")].filter((d) => carteValidee(d) && !carteFermee(d));
}

/** RÉDUIRE UNE CARTE VALIDÉE OUVERTE (de son tiret, d'un clic hors de toute carte, ou d'Échap) : ce qui s'écrit encore
 *  s'écrit d'abord ; modifiée, elle se quitte comme tout écran retenu (`quitterLEcran` : « Modifier l'engagement »,
 *  « Annuler », ou rester, et elle reste ouverte) ; puis elle n'est plus que sa ligne. Rien ne s'écrit pour la réduire.
 *  `sansBoite` : le clic qui la réduit fait aussi un geste, qui peut ouvrir sa boîte ; modifiée, elle ne demande rien
 *  et reste ouverte (deux boîtes ne se posent jamais l'une sur l'autre). Une carte qui se réduit déjà ne se réduit pas
 *  une seconde fois (deux clics à côté, ou un clic puis Échap, n'ouvrent qu'une boîte). Rend vrai quand elle est
 *  réduite. */
async function reduireLaCarte(div, sansBoite = false) {
  if (div._seReduit) return false;
  div._seReduit = true;
  try {
    // La case où l'on tape encore dit son changement (`caseChangee`) avant que la carte se quitte.
    if (div.contains(document.activeElement)) document.activeElement.blur();
    await enregistrerSaisie();
    const modifiee = ecranModifie(div);
    if (modifiee && sansBoite) return false;
    if (!(await quitterLEcran(div))) return false;
    // « Modifier l'engagement » ou « Annuler » a relu le mois (`appelerMoteur`), qui l'a posée fermée.
    if (!div.isConnected) return true;
    // Non modifiée, ses gestes n'ont ni « Annuler » ni « Modifier l'engagement » : elle n'a pas de brouillon (revenue
    // telle qu'elle est validée, la route l'a effacé) ; la route `saisie` la dirait fermée.
    refermerLaCarte(div);
    dessinerCarte(div);
    // Ouverte par son brouillon, le mois ne lui a pas rendu sa ligne fermée : il se relit.
    if (!div._resume) { await enregistrerSaisie(); await relireLeMoisAffiche(); }
    return true;
  } finally {
    div._seReduit = false;
  }
}

/** CE QUI S'OUVRE DEPUIS UNE CARTE MAIS VIT HORS D'ELLE dans la page : les boîtes, les menus, les listes, la bulle d'un
 *  « i », le calendrier, une ligne qu'on porte, une image en grand. Un clic là n'est pas à côté de la carte. */
const HORS_DE_LA_CARTE_MAIS_A_ELLE = ".voile, #voile, #voile-mdp, .liste-ouverte, .menu-ligne, .menu-imprevu, .bulle-du-i, .cal, .flottante, .image-en-grand";

/** RÉDUIT TOUTES LES CARTES OUVERTES, une après l'autre. Une modifiée qu'on quitte fait relire le mois : la suivante est
 *  alors celle de même identité qu'il a posée. « Rester » arrête là ; `sansBoite`, les modifiées restent ouvertes et les
 *  autres se réduisent. */
async function reduireLesCartes(sansBoite = false) {
  const cartes = () => [...document.querySelectorAll("#engagements .engagement")];
  for (const id of cartes().filter((d) => d._seRouvre || cartesOuvertes().includes(d)).map((d) => d.dataset.engagement)) {
    // Celle que la relecture du mois rouvre encore reste fermée.
    cartes().filter((d) => d.dataset.engagement === id).forEach((d) => { d._seRouvre = false; });
    const div = cartesOuvertes().find((d) => d.dataset.engagement === id);
    if (div && !(await reduireLaCarte(div, sansBoite)) && !sansBoite) return;
  }
}

/** L'onglet des engagements est-il à l'écran ? Ailleurs, ses cartes ne se réduisent pas. */
function engagementsALEcran() {
  return !document.getElementById("vue-paie").classList.contains("cachee");
}

/** Le clic sur `cible` est-il hors de toute carte ? */
function horsDesCartes(cible) {
  return cible instanceof Element && cible.isConnected && !cible.closest(`#engagements .engagement, ${HORS_DE_LA_CARTE_MAIS_A_ELLE}`);
}

/** QUELQUE CHOSE EST OUVERT AU-DESSUS DES CARTES : une boîte, le mot de passe, une liste, ses propositions, le
 *  calendrier, un menu, une ligne qu'on porte, une image en grand, un montant visé, les portes « Avancé », les douze
 *  mois. Un clic à côté ou Échap le ferme, lui, et ne réduit pas la carte. */
function quelqueChoseDessus() {
  return !document.getElementById("voile").classList.contains("cachee")
    || !document.getElementById("voile-mdp").classList.contains("cachee")
    || !!(LISTE_OUVERTE || PROPOSITIONS_OUVERTES || CALENDRIER_OUVERT || MENU_DE_LIGNE || MENU_IMPREVU || LIGNE_PORTEE)
    || !!document.querySelector(".image-en-grand, .boite-viser")
    || !document.getElementById("mois-grille").hidden;
}

/* UN CLIC HORS DE TOUTE CARTE RÉDUIT CELLES QUI SONT OUVERTES, comme une boîte se ferme d'un clic à côté : il compte s'il
 * commence et finit hors d'elles (un glissé qui sélectionne du texte et sort d'une carte ne la réduit pas), et rien n'est
 * ouvert au-dessus quand il commence. Un clic dans une autre carte les laisse ouvertes, pour les comparer.
 * Un clic qui tombe sur un geste (un bouton, un lien, un carré) la réduit sans rien demander : modifiée,
 * elle reste ouverte, et la boîte du geste s'ouvre seule (`reduireLaCarte`, `sansBoite`). */
{
  // L'appui a commencé hors de toute carte (`debut`), puis s'y est aussi relâché
  // (`relache`) : la fin se juge sous le pointeur au relâcher, et non sur la cible du `click`, qui est le parent commun
  // d'un appui relâché ailleurs (une ligne qu'on porte, du texte qu'on sélectionne). Un clic du clavier n'a ni l'un ni
  // l'autre : il ne réduit rien.
  let debut = false;
  let relache = false;
  document.addEventListener("pointerdown", (ev) => {
    relache = false;
    debut = !quelqueChoseDessus() && engagementsALEcran() && horsDesCartes(ev.target);
  }, true);
  document.addEventListener("pointerup", (ev) => {
    const fin = document.elementFromPoint(ev.clientX, ev.clientY);
    relache = debut && horsDesCartes(fin);
    debut = false;
  }, true);
  document.addEventListener("pointercancel", () => { debut = false; relache = false; }, true);
  document.addEventListener("keydown", () => { relache = false; }, true);
  document.addEventListener("click", (ev) => {
    const aReduire = relache;
    relache = false;
    const cible = ev.target;
    if (!aReduire) return;
    // Ce qui, sous le clic, fait un geste : ce que `rendreOuvrable` laisse à son geste (`AUTRE_GESTE`, js/boites.js,
    // chargé après ce fichier : lu ici, au clic) et ce qui s'ouvre.
    const sansBoite = !!cible.closest(`${AUTRE_GESTE}, .ouvrable`);
    reduireLesCartes(sansBoite);
  }, true);
}

/* ÉCHAP RÉDUIT LES CARTES OUVERTES, sauf quand quelque chose est ouvert au-dessus (`quelqueChoseDessus`) : c'est lui qui
 * se ferme. */
window.addEventListener("keydown", (ev) => {
  if (ev.key !== "Escape" || !engagementsALEcran() || quelqueChoseDessus()) return;
  reduireLesCartes();
}, true);

/** « MODIFIER L'ENGAGEMENT » : la route écrit le brouillon de la carte à la place de l'engagement validé, dit que rien
 *  n'a changé, ou rend son avertissement quand ce qui est parti le demande. Rend vrai quand c'est écrit (ou que rien
 *  n'avait changé). Le mois se relit (`appelerMoteur`). */
async function modifierLaCarte(div, geste) {
  const mois = geste.charge.mois;
  try {
    await enregistrerSaisie();
    // L'engagement modifié change le palier des autres cartes de son salarié : leur aide se redemande.
    oublierLesBulles();
    const charge = geste.charge;
    let r = await api(geste.route, charge);
    while (r && r.avertissement) {
      const oui = await confirmerLeGeste(r.avertissement);
      if (!oui) return false;
      r = await api(geste.route, { ...charge, ...oui });
    }
    poserLaCarteRendue(div, r.carte);
    if (r.change) dire(r.phrase);
    // Écrite, elle se referme ; les autres cartes modifiées restent ouvertes (leur brouillon).
    refermerLaCarte(div);
    // Ses dates l'ont fait passer dans un autre mois : l'écran le suit (`suivreLaCarte`).
    if (r && r.mois !== mois) await suivreLaCarte(div, r, true);
    return true;
  } catch (e) { dire(e, "erreur"); return false; }
}

/* ------------------------------------------------ ce que les imprévus font sur une carte */

/** LA FIN D'UN CONTRAT, OUVERTE DEPUIS UN IMPRÉVU (la porte de la rupture, ou la case d'un manque de fin) : la carte
 *  s'ouvre (rouverte à la modification si elle est validée), sa branche de fin aussi, et la case `champ` (sinon la
 *  première de la fin) vient sous le curseur ; une case que la carte n'ouvre pas ne se trouve pas (rend `false`). */
async function ouvrirLaFin(div, champ) {
  if (carteFermee(div)) div = await ouvrirEnModification(div);
  if (!div) return false;
  div._finOuverte = true;
  dessinerCarte(div);
  const cas = champ ? div.querySelector(`.case[data-cle="${champ}"]`) : div.querySelector(".e-fin .case");
  if (!cas) return false;
  const repli = cas.closest("details");
  if (repli) repli.open = true;
  const x = cas.querySelector("[data-case]");
  cas.scrollIntoView({ block: "center" });
  if (x && x.focus) zoneDeLaCase(x).focus();
  return true;
}

/** La case des lignes de paie de la carte : celle que sa nature décrit de forme `lignes`. */
function caseDesLignes(div) {
  return casesDeLaCarte(div).find((d) => d.forme === "lignes");
}

/* ------------------------------------------------ ce que d'autres écrans lisent d'une carte */

/** Le salarié d'une carte, absent quand elle n'en dit pas. */
function salarieDuBloc(div) {
  return div._carte.salarie || undefined;
}


/** La fin du contrat d'une carte, quand l'aperçu dit qu'elle a un sens ici (`contrat.rupture`) ; aucune sinon, ni quand
 *  elle ne se lit pas (`illisible` : la carte le dit, `faute`). */
function ruptureDuBloc(div) {
  const r = div._paie && div._paie.contrat && div._paie.contrat.rupture;
  return r && !r.illisible ? r : null;
}


/* ------------------------------------------------ les cartes du mois */

/** UNE CARTE VALIDÉE MODIFIÉE SANS ÊTRE ÉCRITE (sa ligne offre « Annuler » et « Modifier l'engagement »,
 *  `GestesDuValideModifie`) SE QUITTE COMME TOUT ÉCRAN RETENU (`quitterLEcran`) : la boîte demande (enregistrer :
 *  « Modifier l'engagement » ; jeter : « Annuler » ; rester) ; celle que la route dit se revalider d'elle-même
 *  (`se_revalide_en_partant` de la route saisie : un contrat payé au mois) passe par « Modifier l'engagement » sans rien
 *  demander, et la boîte ne s'ouvre que s'il refuse. */
function retenirLaCarte(div) {
  const modifiee = () => (div._gestes?.modifier ? div._gestes : null);
  retenirLEcran(div, {
    change: () => !!modifiee(),
    seul: () => !!div._seRevalide,
    enregistrer: () => { const g = modifiee(); return g ? modifierLaCarte(div, g.modifier) : false; },
    // Jeter efface le brouillon ; l'écran qu'on rejoint se lit ensuite.
    jeter: async () => {
      const g = modifiee();
      if (!g) return;
      await aSonTour(() => api(g.annuler.route, g.annuler.charge));
      refermerLaCarte(div);
    },
  });
}

/** Comment une carte était ouverte : sa fin, « Avancé », ses bulles, ses « par jour ». Un redessin la rouvre ainsi
 *  (`poserLesCartes`, `suivreLaCarte`). */
function commeElleEtaitOuverte(div) {
  return { _finOuverte: div._finOuverte, _avance: div._avance, _bulles: div._bulles, _parJour: div._parJour };
}

/** LES CARTES DU MOIS LU (`cartes` de la route `saisie`, le mois `pose`) : une par engagement, dans leur ordre, chacune
 *  son identité, et ses cases quand elle est ouverte (`saisie`). Quand le mois que
 *  l'écran montrait (`quitte`) se redessine, ses cartes validées modifiées s'y rouvrent comme elles étaient ouvertes,
 *  tant que la route les rend ouvertes (leur brouillon est encore là ; écrit ou effacé par le geste qui fait relire le
 *  mois, elle les rend fermées), celles qu'on n'a pas modifiées se rouvrent d'elles-mêmes, et ses cartes neuves ou copiées pas encore écrites (`_proposee`) restent, après
 *  les autres. Une carte dont l'engagement n'est plus dans le mois (retiré, passé dans un autre mois) ne se rouvre pas. */
function poserLesCartes(r, quitte, pose) {
  const cible = document.getElementById("engagements");
  const gardees = new Map();
  const regardees = new Map();
  const neuves = [];
  if (quitte === pose) {
    cible.querySelectorAll(".engagement").forEach((div) => {
      if (div.dataset.engagement && div._gestes?.modifier && !carteFermee(div)) {
        gardees.set(div.dataset.engagement, { _ouverte: true, ...commeElleEtaitOuverte(div) });
      } else if (div.dataset.engagement && carteValidee(div) && (div._seRouvre || !carteFermee(div))) {
        regardees.set(div.dataset.engagement, commeElleEtaitOuverte(div));
      } else if (!div.dataset.engagement && div._proposee) {
        neuves.push(div);
      }
    });
  }
  cible.innerHTML = "";
  r.cartes.forEach((c) => {
    const garde = c.saisie ? gardees.get(JSON.stringify(c.engagement)) : null;
    const div = carteDEngagement(c.saisie || {}, c.engagement, c.ouvertes || null, {
      _fermee: !c.saisie, _validee: c.validee, _aCompleter: c.a_completer || null, _seRevalide: !!c.se_revalide_en_partant, _gestes: c.gestes || null });
    if (garde) {
      Object.assign(div, garde);
      dessinerCarte(div);
    }
    cible.appendChild(div);
    retenirLaCarte(div);
    const vue = c.validee && !c.saisie ? regardees.get(JSON.stringify(c.engagement)) : null;
    if (vue) { Object.assign(div, vue); rouvrirLaCarte(div); }
  });
  neuves.forEach((div) => cible.appendChild(div));
}

/* UNE CARTE NEUVE s'ouvre telle que la route la rend (`nouvelle_carte.brouillon` de la trousse des cartes, lue au clic :
 * sa nature, sans ligne avant son salarié) ; elle s'écrit à sa première case remplie, avec ce qu'elle montrait
 * (`enregistrer`), comme une carte copiée. */
document.getElementById("ajouter-engagement").onclick = async () => {
  let lue;
  try { lue = await lireLaTrousse(); } catch (e) { dire(e, "erreur"); return; }
  if (!lue) return;
  const div = carteDEngagement(NOUVELLE_CARTE.brouillon, null, undefined, { _enSaisie: true });
  div._proposee = NOUVELLE_CARTE.enregistrer;
  poserLaCarteRendue(div, NOUVELLE_CARTE.carte);
  peindreLesEtats(div);
  document.getElementById("engagements").appendChild(div);
};

/** « COPIER POUR UN AUTRE SALARIÉ » (`copier` de la ligne d'un engagement, route `etat-par-engagement`) : la route du
 *  geste rend la carte proposée, sans son salarié, et le geste qui l'écrit (`enregistrer`) ; une carte neuve s'ouvre,
 *  remplie de ce qu'elle rend, et rien ne s'écrit avant sa première case changée, qui part avec ce geste. Le mois quitté
 *  pendant la lecture : la carte ne s'ouvre pas dans un autre mois, et la page le dit. */
async function copierLEngagement(geste) {
  let r;
  try { r = await api(geste.route, geste.charge); } catch (e) { dire(e, "erreur"); return; }
  if (MOIS_AFFICHE !== geste.charge.mois) {
    dire(`${r.phrase} ${motDe("copie_ailleurs")}`, "erreur");
    return;
  }
  const div = carteDEngagement(r.brouillon, null, r.ouvertes, { _enSaisie: true });
  div._proposee = r.enregistrer;
  poserLaCarteRendue(div, r.carte);
  peindreLesEtats(div);
  document.getElementById("engagements").appendChild(div);
  noteSaisie(r.phrase);
  div.scrollIntoView({ block: "center" });
}

/* LES CONTRATS REPRIS D'UN AUTRE LOGICIEL QUI COURENT ENCORE (`contrats-en-cours`) : chacun se montre avec ce que la route
 * en dit, et « Reprendre » écrit l'engagement qu'elle rend pour lui, case par case. */
async function poserContratsEnCours(mois) {
  let r;
  try { r = await lirePiece(mois, "contrats_en_cours"); } catch (e) { dire(e, "erreur"); return; }
  if (MOIS_AFFICHE !== mois) return;
  connaitreLesNatures(r.cartes_des_natures);
  const cible = document.getElementById("engagements");
  r.contrats.forEach((c) => {
    const div = document.createElement("div");
    div.className = "a-reprendre";
    div.innerHTML = `<p><b>${echapper(c.nom)}</b> <span class="discret">— ${echapper(r.reprise || "")}</span></p>
      <p><button class="secondaire">${echapper(c.reprendre.libelle)}</button></p>`;
    div.querySelector("button").onclick = async () => {
      // Le geste que la route rend écrit la carte neuve, ses changements d'abord (`_proposee`, comme une copie).
      const neuve = carteDEngagement({ nature: c.reprendre.charge.carte.neuve }, null, undefined, { _enSaisie: true });
      neuve._proposee = c.reprendre;
      div.replaceWith(neuve);
      await changer(neuve, []);
    };
    cible.appendChild(div);
  });
}

/* ------------------------------------------------ copier ou déplacer une ligne (ticket #875) */

/* LA POIGNÉE D'UNE LIGNE (`lignesDePaie`, `poignees`) : glissée dans une autre carte, la ligne s'y ajoute telle quelle,
 * ses jours et ses lieux compris ; glissée dans sa carte, elle y change de place. Ctrl+C sur la poignée la retient, et
 * Ctrl+V la pose au bout de la carte où l'on a cliqué depuis. Le clic droit fait de même (`MENU_DE_LIGNE`). La carte d'arrivée l'écrit comme « + une ligne » : par
 * son geste (`changer`), dans son seul engagement. */

/** La ligne retenue par Ctrl+C, telle que sa carte la lit ; `null` : aucune. */
let LIGNE_COPIEE = null;
/** La dernière carte où l'on a cliqué : Ctrl+V y pose la ligne retenue. */
let CARTE_CLIQUEE = null;

/** LA LIGNE QU'ON PORTE, de sa poignée au lâcher : son bloc, son rang, ce qu'elle est (`lireLesLignes`), sa rangée
 *  cachée tant que le creux est dans sa carte, la copie qui suit la souris, le creux où elle tombera et le bloc qui le
 *  tient. `null` : aucune. */
let LIGNE_PORTEE = null;

/** Les rangées d'un bloc entre lesquelles une ligne peut tomber : toutes, sauf celle qu'on porte. */
function rangeesOuTomber(bloc) {
  return [...bloc.querySelectorAll(".ligne-paie[data-ligne]")].filter((r) => !LIGNE_PORTEE || r !== LIGNE_PORTEE.rangee);
}

/** Le rang où une ligne lâchée en `y` (sur l'écran) tombe dans le bloc, parmi `rangeesOuTomber` : avant la première dont
 *  le milieu est plus bas. */
function rangDuLacher(bloc, y) {
  const rangees = rangeesOuTomber(bloc);
  const k = rangees.findIndex((r) => { const b = r.getBoundingClientRect(); return y < b.top + b.height / 2; });
  return k < 0 ? rangees.length : k;
}

/** Le creux de la ligne portée, dans le bloc `bloc` au rang `rang` : les autres lignes s'écartent pour lui. Dans sa
 *  propre carte, la ligne portée laisse sa place ; ailleurs (une copie), elle reste où elle est. */
function poserLeCreux(bloc, rang) {
  const p = LIGNE_PORTEE;
  p.rangee.classList.toggle("portee", bloc === p.bloc);
  p.dans = bloc;
  p.rang = rang;
  const rangees = rangeesOuTomber(bloc);
  if (rang < rangees.length) rangees[rang].before(p.creux);
  else if (rangees.length) rangees[rangees.length - 1].after(p.creux);
  else (bloc.querySelector(".lignes-paie .ajout") || bloc.querySelector(".lignes-paie")).before(p.creux);
}

/** Le bloc d'une carte ouverte sous le point (`x`, `y`) de l'écran, qui reçoit une ligne ; aucun : `null`. */
function blocSous(x, y) {
  const sous = document.elementFromPoint(x, y);
  const div = sous && sous.closest("#engagements .engagement");
  if (!div || carteFermee(div)) return null;
  return div.querySelector(".case-lignes");
}

/** Prend la ligne de la poignée `p` (rangée `rangee`, du bloc `bloc`) : elle se soulève, une copie suit la souris. */
function prendreLaLigne(bloc, rangee, ev) {
  const r = rangee.getBoundingClientRect();
  const grille = rangee.closest(".lignes-paie");
  const flottante = document.createElement("div");
  flottante.className = "lignes-paie flottante";
  flottante.style.width = `${r.width}px`;
  flottante.style.gridTemplateColumns = getComputedStyle(grille).gridTemplateColumns;
  const copie = rangee.cloneNode(true);
  copie.classList.add("soulevee");
  copie.querySelectorAll("[id]").forEach((x) => x.removeAttribute("id"));
  flottante.appendChild(copie);
  document.body.appendChild(flottante);
  const creux = document.createElement("div");
  creux.className = "creux";
  creux.style.height = `${r.height}px`;
  LIGNE_PORTEE = { bloc, rangee, ligne: lireLesLignes(bloc)[+rangee.dataset.ligne], depuis: +rangee.dataset.ligne,
    flottante, creux, dx: ev.clientX - r.left, dy: ev.clientY - r.top, dans: null, rang: null };
  document.body.classList.add("ligne-portee");
  suivreLaSouris(ev);
}

/** La copie suit la souris ; le creux va où la ligne tomberait, dans sa carte ou dans une autre. */
function suivreLaSouris(ev) {
  const p = LIGNE_PORTEE;
  p.flottante.style.left = `${ev.clientX - p.dx}px`;
  p.flottante.style.top = `${ev.clientY - p.dy}px`;
  const bloc = blocSous(ev.clientX, ev.clientY);
  if (!bloc) {
    // Hors de toute carte ouverte : la ligne retournerait à sa place.
    p.rangee.classList.remove("portee");
    p.creux.remove();
    p.dans = null;
    return;
  }
  const rang = rangDuLacher(bloc, ev.clientY);
  if (bloc !== p.dans || rang !== p.rang) poserLeCreux(bloc, rang);
}

/** Lâche la ligne portée : posée là où est le creux (`poserLaLigne`), ou rendue à sa place (`annuler`, ou hors d'une
 *  carte). */
function lacherLaLigne(annuler) {
  const p = LIGNE_PORTEE;
  LIGNE_PORTEE = null;
  document.body.classList.remove("ligne-portee");
  p.flottante.remove();
  p.creux.remove();
  p.rangee.classList.remove("portee");
  if (annuler || !p.dans) return;
  const div = p.dans.closest(".engagement");
  if (p.dans === p.bloc) deplacerLaLigne(div, p.depuis, p.rang);
  else poserLaLigne(div, p.ligne, p.rang);
}

/** Pose la ligne `ligne` (copiée d'une carte) dans la carte `div`, au rang `rang` (au bout sans lui) : le geste `poser`. */
function poserLaLigne(div, ligne, rang) {
  if (carteFermee(div) || !div.querySelector(".case-lignes")) return;
  changer(div, [{ case: "ligne", valeur: { geste: "poser", ligne, rang } }]);
}

/** Dans sa carte `div`, la ligne de rang `depuis` passe au rang `vers`, compté sans elle : le geste `deplacer`. */
function deplacerLaLigne(div, depuis, vers) {
  if (carteFermee(div) || vers === depuis) return;
  // Les bulles et « par jour » ouverts suivaient les rangs : la ligne déplacée les referme.
  bullesOuvertes(div).clear();
  joursOuverts(div).clear();
  changer(div, [{ case: "ligne", valeur: { geste: "deplacer", ligne: depuis, vers } }]);
}

/** Les poignées de la carte `div` : appuyer et tirer soulève la ligne, qui suit la souris ; la lâcher dans sa carte la
 *  déplace, dans une autre la copie ; Échap la rend à sa place. Ctrl+C sur la poignée la retient. */
function brancherLesPoignees(div) {
  const bloc = div.querySelector(".case-lignes");
  if (!bloc) return;
  bloc.querySelectorAll(".poignee").forEach((p) => {
    p.onpointerdown = (ev) => {
      if (ev.button !== 0 || LIGNE_PORTEE) return;
      ev.preventDefault();
      p.focus();
      const rangee = p.closest(".ligne-paie");
      const depart = { x: ev.clientX, y: ev.clientY };
      // La souris se suit sur toute la page : la rangée de la poignée se cache quand la ligne quitte sa place.
      // La ligne ne se soulève qu'une fois la souris partie de quelques pixels : un simple clic ne déplace rien.
      const bouge = (m) => {
        if (LIGNE_PORTEE) { suivreLaSouris(m); return; }
        if (Math.hypot(m.clientX - depart.x, m.clientY - depart.y) > 4) prendreLaLigne(bloc, rangee, m);
      };
      const fin = (annuler) => {
        removeEventListener("pointermove", bouge);
        removeEventListener("pointerup", lache);
        removeEventListener("pointercancel", rompt);
        removeEventListener("keydown", echap, true);
        if (LIGNE_PORTEE) lacherLaLigne(annuler);
      };
      const lache = () => fin(false);
      const rompt = () => fin(true);
      const echap = (k) => { if (k.key === "Escape" && LIGNE_PORTEE) { k.preventDefault(); k.stopPropagation(); fin(true); } };
      addEventListener("pointermove", bouge);
      addEventListener("pointerup", lache);
      addEventListener("pointercancel", rompt);
      addEventListener("keydown", echap, true);
    };
    p.onkeydown = (ev) => {
      if (!(ev.ctrlKey || ev.metaKey) || ev.key.toLowerCase() !== "c") return;
      ev.preventDefault();
      copierLaLigne(p.closest(".ligne-paie"));
    };
  });
}

/** LE MENU DU CLIC DROIT SUR UNE CARTE : « Copier la ligne » sur une ligne, « Coller la ligne » quand une ligne est
 *  retenue, comme Ctrl+C et Ctrl+V. Une case où l'on tape garde le menu du système (copier son texte). */
let MENU_DE_LIGNE = null;
function fermerLeMenuDeLigne() {
  if (MENU_DE_LIGNE) { MENU_DE_LIGNE.remove(); MENU_DE_LIGNE = null; }
}
function copierLaLigne(rangee) {
  const bloc = rangee.closest(".case-lignes");
  LIGNE_COPIEE = lireLesLignes(bloc)[+rangee.dataset.ligne];
  rangee.classList.add("copiee");
  setTimeout(() => rangee.classList.remove("copiee"), 600);
}
document.addEventListener("contextmenu", (ev) => {
  fermerLeMenuDeLigne();
  const t = ev.target;
  if (!t.closest || t.isContentEditable || /^(INPUT|TEXTAREA)$/.test(t.tagName)) return;
  const div = t.closest("#engagements .engagement");
  if (!div || carteFermee(div) || !div.querySelector(".case-lignes .poignee")) return;
  const rangee = t.closest(".case-lignes .ligne-paie[data-ligne]");
  const choix = [];
  if (rangee) choix.push([motDe("copier_la_ligne"), () => copierLaLigne(rangee)]);
  if (LIGNE_COPIEE) choix.push([motDe("coller_la_ligne"), () => poserLaLigne(div, LIGNE_COPIEE)]);
  if (!choix.length) return;
  ev.preventDefault();
  const menu = document.createElement("div");
  menu.className = "menu-ligne";
  menu.setAttribute("role", "menu");
  choix.forEach(([libelle, faire]) => {
    const b = document.createElement("button");
    b.type = "button";
    b.setAttribute("role", "menuitem");
    b.textContent = libelle;
    b.onclick = () => { fermerLeMenuDeLigne(); faire(); };
    menu.appendChild(b);
  });
  document.body.appendChild(menu);
  const l = menu.offsetWidth, h = menu.offsetHeight;
  menu.style.left = `${Math.min(ev.clientX, innerWidth - l - 4)}px`;
  menu.style.top = `${Math.min(ev.clientY, innerHeight - h - 4)}px`;
  MENU_DE_LIGNE = menu;
  menu.querySelector("button").focus();
});
document.addEventListener("mousedown", (ev) => { if (MENU_DE_LIGNE && !MENU_DE_LIGNE.contains(ev.target)) fermerLeMenuDeLigne(); }, true);
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape") fermerLeMenuDeLigne(); });
addEventListener("scroll", fermerLeMenuDeLigne, true);
addEventListener("blur", fermerLeMenuDeLigne);

// La carte où l'on clique reçoit Ctrl+V ; une case où l'on tape garde son coller à elle.
document.addEventListener("mousedown", (ev) => {
  CARTE_CLIQUEE = ev.target.closest ? ev.target.closest(".engagement") : null;
}, true);
document.addEventListener("keydown", (ev) => {
  if (!LIGNE_COPIEE || !(ev.ctrlKey || ev.metaKey) || ev.key.toLowerCase() !== "v") return;
  const ici = document.activeElement;
  if (ici && (ici.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(ici.tagName))) return;
  const div = (ici && ici.closest && ici.closest(".engagement")) || CARTE_CLIQUEE;
  if (!div || !div.isConnected) return;
  ev.preventDefault();
  poserLaLigne(div, LIGNE_COPIEE);
});
