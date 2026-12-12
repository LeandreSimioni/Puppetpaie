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

/** La nature de clé `cle`, telle que la route etat la décrit (`natures`). */
function natureDe(cle) {
  return ETAT.natures.find((n) => n.cle === cle);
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
  try { r = await api("cases-de-la-nature", { nature: div._carte.nature }); } catch (e) { dire(e, "erreur"); return; }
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
  return { ...ETAT.choix, ...(n ? n.choix : {}), ...NOUVELLE_CARTE.choix, ...(r ? r.choix : {}) };
}

/** UNE CASE QUI SE CHOISIT DANS CE QUE REND L'ÉCRAN DU MOIS (`nouvelle_carte.choix` de la route saisie) relit cette
 *  route quand on l'ouvre, et montre la liste qu'elle rend : une fiche créée depuis s'y trouve. */
async function relireLesChoix(div, x, cle) {
  const mois = MOIS_AFFICHE;
  let r;
  try { r = await api("saisie", { mois }); } catch (e) { dire(e, "erreur"); return; }
  if (mois !== MOIS_AFFICHE || !x.isConnected) return;
  NOUVELLE_CARTE = r.nouvelle_carte;
  connaitreLesNatures(r.cartes_des_natures);
  connaitreLesRubriques(r.rubriques);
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

/** La valeur que montre la case `d` de la carte : la sienne, ou celle d'une case d'une autre fiche. */
function valeurALEcran(div, d) {
  return d.deFiche ? d.deFiche.case.valeur : div._carte[d.cle];
}

/** UNE CASE D'UNE AUTRE FICHE A CHANGÉ : elle s'écrit dans sa fiche tout de suite, comme toute case de la carte.
 *  L'aperçu se relit : chaque carte du même spectacle montre la valeur écrite. */
async function changerLaFiche(div, x, valeur) {
  fermerLaVisee(div);
  noteSaisie("Enregistrement…");
  let r;
  try {
    r = await aSonTour(() => ecrireDansUneFiche(x.enregistrer, { [x.case.cle]: valeur }));
  } catch (e) {
    noteSaisie("Non enregistré — " + e.message);
    dire(e, "erreur");
    dessinerCarte(div);
    return;
  }
  // Annulé : rien n'est écrit, `ecrireDansUneFiche` l'a dit, et la case garde ce qu'on y a tapé ; « Enregistrement… »
  // s'efface.
  if (!r) { noteSaisie(""); return; }
  noteSaisie(r.phrase);
  await apresUneEcriture(MOIS_AFFICHE);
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

/** Ce qu'une ligne neuve de la rubrique `code` prend (`prerempli.lignes` : le taux d'un cachet), sous ses clés. */
function ligneNeuve(div, code) {
  return ceQuiPreremplit(div).lignes[code] || {};
}

/** Une case de la carte, dessinée comme toute case de route (`caseDeRoute`) de ce que la carte en sait : l'aide que la
 *  route etat en donne (`aides`, sous la clé de la case), sa valeur, ses choix, ce que le moteur prend pour elle quand
 *  elle est vide (`prerempli`) et ses parties ; ses lignes, en rangées (`lignesDePaie`). */
function caseDeLaCarte(div, d, choix) {
  if (d.deFiche) return caseDeRoute(d.deFiche.case);
  const v = div._carte[d.cle];
  if (d.forme === "lignes") {
    // Des lignes de paie se dessinent en rangées titrées colonne par colonne : leur case n'a pas d'autre titre. Le
    // geste qui en ajoute une, la route le dit (`ajouter_une_ligne`, seulement quand la carte nomme son salarié).
    const dite = ceQueDitLaRoute(div);
    const ajout = dite && dite.ajouter_une_ligne;
    return `<div class="case case-lignes" data-cle="${d.cle}">
      ${lignesDePaie(v || [], lignesChoixDe(div), { poignees: true, choix: choixDesLignes(div), mois: MOIS_AFFICHE, salarie: salarieDuBloc(div) || null,
        bulles: bullesDeLaCarte(div), aides: div._paie && div._paie.aides_de_ligne ? div._paie.aides_de_ligne : [],
        ouvertes: bullesOuvertes(div), rendues: rendueDe(div) ? rendueDe(div).lignes : [],
        parJour: joursOuverts(div), ajout: ajout || null })}</div>`;
  }
  const r = rendueDe(div);
  return caseDeRoute({ cle: d.cle, libelle: d.libelle, forme: d.forme, aide: ETAT.aides[d.cle], valeur: v, choix: choix[d.cle],
    prerempli: r ? r.prerempli[d.cle] : null, parties: ETAT.parties[d.cle] });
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
    api("convention-du-metier", { mois, carte, metier, niveau, salarie, spectacle, rubrique }).then((r) => {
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
 *  et les cases qu'elle ouvre tant qu'elle n'a pas de paie, quand la route qui l'ouvre les dit (`ouvertes`). */
function carteDEngagement(c, id, ouvertes) {
  const div = document.createElement("div");
  div.className = "engagement";
  div._carte = c;
  div._ouvertes = ouvertes;
  if (id) div.dataset.engagement = JSON.stringify(id);
  dessinerCarte(div);
  return div;
}

/** Un engagement validé, montré en une ligne : ni ouvert d'un clic (`_ouverte`), ni modifié (sa ligne offre alors
 *  « Annuler », `GestesDuValide::Modifiee`). */
function carteFermee(div) {
  return !!(div._ligne && div._ligne.valide && !div._ouverte && !div._ligne.gestes.annuler);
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

function dessinerLaCarte(div) {
  div.classList.toggle("validee", !!(div._ligne && div._ligne.valide));
  div.classList.toggle("en-modification", !!(div._ligne && div._ligne.valide && !carteFermee(div)));
  if (carteFermee(div)) { dessinerLaLigne(div); return; }
  if (!carteDeLaNature(div._carte.nature)) { lireLaNatureDeLaCarte(div); return; }
  const sansForme = (div._carte.lignes || []).map((l) => l.rubrique).filter((c) => c && (!RUBRIQUES_DEMANDEES.has(c) || RUBRIQUES_EN_LECTURE.has(c)));
  if (sansForme.length) { lireLesRubriquesDeLaCarte(div, sansForme); return; }
  const choix = choixDeLaCarte(div);
  const places = placesDesCases(div);
  const r = rendueDe(div);
  const rupture = ruptureDuBloc(div);
  const cases = (liste) => liste.map((d) => caseDeLaCarte(div, d, choix)).join("");
  // La fin du contrat (les cases « imprevu ») s'ouvre par la porte « Imprévu… », ou d'elle-même quand la route le dit
  // (`fin_ouverte`) ; « Avancé » s'ouvre de lui-même quand une de ses cases l'est : rien de saisi ne se cache.
  const finOuverte = !!rupture && places.imprevu.length > 0 && (!!div._finOuverte || !!(r && r.fin_ouverte));
  const avanceOuvert = div._avance != null ? div._avance : places.avance.some((d) => dite(valeurALEcran(div, d)));
  div.innerHTML = `
    ${r && r.faute ? `<div class="encart attention">${echapper(r.faute)}</div>` : ""}
    <div class="e-cases">${cases(places.base)}</div>
    ${cases(places.lignes)}
    ${finOuverte ? `<div class="branche e-fin">
      <h3>${echapper(rupture.porte)}</h3>
      <p class="discret">${echapper(ETAT.aides[rupture.signalee ? "fin_signalee" : "fin_derogatoire"])}</p>
      <div class="e-cases">${cases(places.imprevu)}</div></div>` : ""}
    <div class="e-bas"><p class="e-montre discret"></p><div class="e-paie"></div></div>
    <div class="e-imprevus"></div>
    ${places.avance.length ? `<details class="e-avance"${avanceOuvert ? " open" : ""}><summary>${echapper(titreDeLAvance(div))}</summary>
      <div class="e-cases">${cases(places.avance)}</div></details>` : ""}
    <div class="etats"></div>`;
  brancherLesCases(div, { passes: (mois, salarie) => api("contrats-passes", { mois, salarie }) });
  brancherLesBulles(div, bullesOuvertes(div));
  // Une bulle qu'on ouvre lit ce que la convention fixe à sa rubrique.
  div.querySelectorAll(".bulle-i[data-bulle]").forEach((b) => b.addEventListener("click", () => bullesDeLaCarte(div)));
  brancherLesJoursDesLignes(div, joursOuverts(div));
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
  // Un montant qui se vise (`se_visent` de sa paie, `se_vise` de sa ligne) ouvre la boîte qui le vise, sous lui.
  div.onclick = (ev) => {
    const b = ev.target.closest && ev.target.closest(".montant-vise");
    if (!b || !div.contains(b)) return;
    ev.preventDefault();
    ouvrirLaVisee(div, b, b.dataset.viserLigne != null ? +b.dataset.viserLigne : null);
  };
  div.querySelectorAll(".ajouter-ligne").forEach((b) => {
    b.onclick = async () => {
      const bloc = b.closest(".case-lignes");
      const p = proposeDe(div);
      const code = p && p.par_defaut;
      try { if (code) await lireLesRubriques([code]); } catch (e) { dire(e, "erreur"); return; }
      const r = rubriqueDe(code);
      const neuve = r ? ligneDonnee({ ...ligneNeuve(div, r.code), rubrique: r.code }, r) : {};
      changer(div, [{ case: bloc.dataset.cle, valeur: [...lireLesLignes(bloc), neuve] }]);
    };
  });
  div.querySelectorAll(".retirer-ligne").forEach((b) => {
    b.onclick = () => {
      const bloc = b.closest(".case-lignes");
      const retiree = +b.closest(".ligne-paie").dataset.ligne;
      const lignes = lireLesLignes(bloc).filter((_, i) => i !== retiree);
      // Une bulle ou « par jour » ouverte reste sur sa ligne : celles d'après remontent d'un rang.
      [bullesOuvertes(div), joursOuverts(div)].forEach((ouvertes) => {
        const restees = [...ouvertes].filter((i) => i !== retiree).map((i) => (i > retiree ? i - 1 : i));
        ouvertes.clear();
        restees.forEach((i) => ouvertes.add(i));
      });
      changer(div, [{ case: bloc.dataset.cle, valeur: lignes }]);
    };
  });
  brancherLesPoignees(div);
  // La croix d'un jour sous « par jour » : le jour quitte sa ligne, avec sa quantité et son lieu, et les lignes partent à
  // la route (`LignePaie::jours_tenus`).
  div.querySelectorAll(".retirer-jour").forEach((b) => {
    b.onclick = () => {
      const bloc = b.closest(".case-lignes");
      const i = +b.closest(".ligne-paie").dataset.ligne;
      const iso = b.dataset.retirerJour;
      const lignes = lireLesLignes(bloc);
      const l = lignes[i];
      ["dates", "planning"].forEach((k) => { if (Array.isArray(l[k])) l[k] = l[k].filter((d) => jourDe(d) !== iso); });
      changer(div, [{ case: bloc.dataset.cle, valeur: lignes }]);
    };
  });
  peindreLaPaie(div);
  peindreLesEtats(div);
  peindreImprevusDesCartes();
}

/** Une case a changé : sa valeur, lue par sa forme, part à la route. Une case des lignes : toutes les lignes, telles que
 *  la route les lit ; une ligne qui change de rubrique devient la ligne neuve que la route rend pour sa rubrique
 *  (`ligneNeuve`, comme « + une ligne »), qui ne garde de l'ancienne que ses jours et sa quantité. Une case qui n'est pas
 *  de la carte (le montant visé) n'écrit rien. */
async function caseChangee(div, x) {
  const bloc = x.closest(".case-lignes");
  if (bloc) {
    if (x.dataset.cle === "rubrique") {
      try { await lireLesRubriques([x.value]); } catch (e) { dire(e, "erreur"); return; }
    }
    const lignes = lireLesLignes(bloc);
    if (x.dataset.cle === "rubrique") {
      const i = +x.closest(".ligne-paie").dataset.ligne;
      const l = lignes[i];
      const r = rubriqueDe(l.rubrique);
      if (r) {
        const tapees = r.cles.filter((c) => (c.forme === "jours" || c.cle === "quantite") && c.cle in l).map((c) => [c.cle, l[c.cle]]);
        lignes[i] = ligneDonnee({ ...ligneNeuve(div, r.code), ...Object.fromEntries(tapees), rubrique: r.code }, r);
      }
    }
    changer(div, [{ case: bloc.dataset.cle, valeur: lignes }]);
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

/** LES CHANGEMENTS D'UNE CARTE, ÉCRITS : la route écrit son brouillon (`enregistrer-saisie`) ; sur un engagement validé,
 *  le brouillon posé par-dessus lui, qui reste validé. La carte se redessine de ce qu'elle rend. */
async function changer(div, changements) {
  const mois = MOIS_AFFICHE;
  // Ce que la boîte du montant visé disait d'où l'on part ne vaut plus.
  fermerLaVisee(div);
  noteSaisie("Enregistrement…");
  let r;
  try {
    // La carte visée se lit à son tour : une carte neuve écrite par l'appel d'avant a désormais son identité. Une carte
    // proposée pas encore écrite s'écrit par le geste que sa route a rendu (`enregistrer`), ses changements d'abord.
    r = await aSonTour(() => {
      const g = !div.dataset.engagement && div._proposee;
      if (g) return api(g.route, { ...g.charge, changements: g.charge.changements.concat(changements) });
      return api("enregistrer-saisie", { mois, changements, carte: carteVisee(div) });
    });
  } catch (e) {
    noteSaisie("Non enregistré — " + e.message);
    dire(e, "erreur");
    dessinerCarte(div);
    return;
  }
  poserLaCarteEcrite(div, r);
  // Ses dates l'ont fait passer dans un autre mois : l'écran le suit (`suivreLaCarte`).
  if (r.mois !== mois) {
    await relireLEtat();
    try { await suivreLaCarte(div, r); } catch (e) { dire(e, "erreur"); }
    noteSaisie(r.enregistre_dit + (r.a_completer ? " — " + ETAT.aides.a_completer : ""));
    return;
  }
  // Un engagement auquel il manque un fait s'enregistre aussi : sa carte dit ce qui manque, et la ligne d'état le rappelle.
  // La note est celle de la route (`enregistre_dit`), l'heure ou que rien n'a changé.
  noteSaisie(r.enregistre_dit + (r.a_completer ? " — " + ETAT.aides.a_completer : ""));
  redessinerSousLeCurseur(div);
  // Le mois tel que la route l'a écrit (`apercu`) : le net de la carte et les nombres du mois se montrent de sa réponse.
  // Un brouillon ne touche rien autour de lui : les étapes, l'état des engagements, les imprévus et l'historique se
  // relisent à la validation, ou quand le mois s'affiche.
  await calculerApercu(r.apercu, true);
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
  // Validée : ses gestes, tels que son brouillon les laisse (« Réduire », ou « Annuler » et « Modifier l'engagement »).
  // On y travaille : elle reste ouverte, même revenue telle qu'elle est validée.
  if (r.gestes && div._ligne) {
    div._ligne = { ...div._ligne, gestes: r.gestes };
    if (ETATS_ENGAGEMENTS) ETATS_ENGAGEMENTS.set(div.dataset.engagement, div._ligne);
    div._ouverte = true;
  }
}

/** UN SEUL LOGICIEL : LES ROUTES QUE LA LIGNE DE COMMANDE FAIT SERVIR PAR LA FENÊTRE (`servies`), qu'elles lisent ou
 *  qu'elles écrivent, se montrent comme après un clic sur ce geste (`montrerLaRouteServie`). */
let SERVIES_VUES = "";
async function suivreLesRoutesServies() {
  let r;
  try { r = await fenetre("servies", SERVIES_VUES); suiviRepris("servies"); } catch (e) { direLeRefusDuSuivi("servies", e); return; }
  SERVIES_VUES = String(r.dernier);
  for (const x of r.servies) {
    try { await montrerLaRouteServie(x); } catch (e) { dire(e, "erreur"); }
  }
}

/** LA PORTE D'UNE PLACE (`data-place`, le nom que la fiche de la route donne à son écran) : l'onglet ou le sous-onglet
 *  qui l'ouvre. Les trois fiches partagent leur place : celle que la charge nomme (`nom`), sinon celle qui est ouverte. */
function porteDeLaPlace(place, charge) {
  const portes = [...document.querySelectorAll("[data-place]")].filter((p) => p.dataset.place === place);
  return portes.find((p) => charge.nom && p.dataset.fiche === charge.nom) || portes.find((p) => p.classList.contains("actif")) || portes[0];
}

/** ALLER À LA PLACE D'UNE ROUTE, comme d'un clic sur son onglet, puis sur son sous-onglet ; le mois que la charge nomme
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
  if (vue === "historique") { dessinerHistorique(); rafraichirHistorique(); }
  if (vue === "exports") dessinerExports();
}

/** Ce qu'une écriture servie montre sur le mois affiché, comme après le clic de la page sur ce geste. */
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
      return;
    }
  }
  if (x.charge.mois === mois || r.mois === mois) {
    oublierLesBulles();
    await chargerMois(mois, true);
  }
}

/** UNE CARTE CHANGÉE SE REDESSINE. Le curseur dans une case de texte de la carte (qu'on tape, qu'on colle) : elle ne se
 *  redessine pas sous les doigts, seuls sa paie et ses états se repeignent, et elle se redessine quand le curseur la
 *  quitte (`redessinerEnQuittant`). Un bouton ou une liste choisie qui garde le curseur ne retient rien. */
function redessinerSousLeCurseur(div) {
  const a = document.activeElement;
  if (div.contains(a) && a.matches("input:not(.liste-tape), textarea")) {
    div._aRedessiner = true;
    peindreLaPaie(div);
    peindreLesEtats(div);
  } else if (CALENDRIER_OUVERT) { peindreLaPaie(div); peindreLesEtats(div); }
  else dessinerCarte(div);
}

/** Une carte qui ne s'est pas redessinée sous le curseur (`changer`) se redessine quand il la quitte. */
document.addEventListener("focusout", (ev) => {
  const div = ev.target.closest && ev.target.closest("#engagements .engagement");
  if (!div || !div._aRedessiner || div.contains(ev.relatedTarget) || CALENDRIER_OUVERT) return;
  div._aRedessiner = false;
  if (div.isConnected) dessinerCarte(div);
});

/** Après une écriture : ce qui se lit sur la saisie enregistrée se relit (l'historique des mois, les étapes, les
 *  imprévus, l'aperçu). */
async function apresUneEcriture(mois) {
  await relireLEtat();
  await rafraichirActions();
  await dessinerImprevus(mois);
  calculerApercu();
}

/** Après une écriture : les coûts et l'historique des mois s'oublient ; ils se relisent quand on les montre. */
async function relireLEtat() {
  oublierCouts();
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

/** Les chevrons d'un contrat sur plusieurs mois (`contrat.chevrons` de l'aperçu, le côté où il déborde du mois, et ce
 *  qu'il en dit) : un clic mène au mois voisin. */
function chevronsDe(p) {
  const ch = p && p.contrat && p.contrat.chevrons;
  if (!ch) return "";
  const un = (sens, pas, signe) => (ch[sens] ? `<button type="button" class="chevron-pluri ${sens}" data-pas="${pas}"
    title="${echapper(ch[sens])}" aria-label="${echapper(ch[sens])}">${signe}</button>` : "");
  return un("avant", -1, "&#x2039;") + un("apres", 1, "&#x203A;");
}

/** Pose les chevrons de la paie de `div` à son bord. */
function poserLesChevrons(div) {
  div.querySelectorAll(":scope > .chevron-pluri").forEach((c) => c.remove());
  div.insertAdjacentHTML("beforeend", chevronsDe(div._paie));
  div.querySelectorAll(":scope > .chevron-pluri").forEach((b) => {
    b.onclick = (ev) => { ev.preventDefault(); ev.stopPropagation(); moisVoisin(+b.dataset.pas); };
  });
}

/** AU-DESSUS DES MONTANTS : ce que l'aperçu dit du contrat (`contrat_dit` : ses bornes et ses jours travaillés, les cases que
 *  la carte rend sans les faire saisir, lues là seulement ; ce que le mois paye, son contrat, son bulletin), et, pour un mois sans paie, ce qu'il en dit
 *  (`contrat.sans_paie`). Une carte à compléter, ses bornes quand elle les sait. */
function peindreLeContrat(div) {
  const cible = div.querySelector(".e-montre");
  if (!cible) return;
  const p = div._paie;
  if (p && p.a_completer) { cible.innerHTML = p.contrat_dit ? echapper(p.contrat_dit) : ""; return; }
  if (!p) { cible.innerHTML = ""; return; }
  cible.innerHTML = `<span${p.numero_contrat ? ` title="${echapper(ETAT.aides.numero_contrat)}"` : ""}>${echapper(p.contrat_dit)}</span>${
    p.contrat.sans_paie ? ` · ${aideDe("sans_cachet")}` : ""}`;
}

/** Sous les cases : ce que l'aperçu dit du contrat, puis ce qui manque à l'engagement, ou son net, son brut et son coût,
 *  et ce qu'il en dit (`apercu`, la paie de son identité) ; la boîte du montant visé, si elle est ouverte. */
function peindreLaPaie(div) {
  poserLesChevrons(div);
  peindreLeContrat(div);
  peindreLesMontants(div);
  poserLaVisee(div);
}

function peindreLesMontants(div) {
  const cible = div.querySelector(".e-paie");
  if (!cible) return;
  const p = div._paie;
  // La paie de la carte dit ce qui lui manque ; une carte sans paie (jamais calculée) garde ce que sa lecture en a dit.
  const manque = p ? p.a_completer : div._aCompleter;
  if (manque) {
    cible.innerHTML = `<div class="encart attention"><b>À compléter</b> ${erreurEnClair(manque.phrase)}${htmlDeLaCaseARemplir(manque.remplir)}</div>`;
    return;
  }
  if (!p) { cible.innerHTML = ""; return; }
  // Un montant que la paie dit se viser (`se_visent`, sous son nom) se clique, et porte sa cible.
  const montant = (cle) => (p.se_visent[cle] && div.dataset.engagement
    ? `<button type="button" class="lien montant-vise" data-viser-montant="${cle}" data-viser-cible="${echapper(p.se_visent[cle])}"><b>${echapper(euros(p[cle]))}</b></button>`
    : `<b>${echapper(euros(p[cle]))}</b>`);
  cible.innerHTML = `
    <p class="e-net">Net ${montant("net_a_payer")}
      ${p.net_paye != null ? `<span class="e-cout">Net payé <b>${echapper(euros(p.net_paye))}</b></span>` : ""}
      <span class="e-cout">Brut ${montant("brut")}</span>
      <span class="e-cout">Coût employeur ${montant("cout_employeur")}</span></p>
    ${p.avertissements.map((a) => `<div class="encart attention">${avisAvecLien(a)}</div>`).join("")}
    ${p.informations.map((a) => `<div class="encart info">${avisAvecLien(a)}</div>`).join("")}
    ${(p.a_dire || []).map((m) => `<div class="encart info">${echapper(m.trouver)}
      <button type="button" class="lien" data-manque-champ="${echapper(m.champ)}" data-manque-onglet="${echapper(m.onglet)}"
        data-manque-fiche="salarie" data-manque-cle="${echapper(m.salarie)}">${echapper(m.ou)}</button></div>`).join("")}
    ${conseilDuBloc([p])}`;
}

/** Une case de la carte où l'on tape a le curseur : la carte ne se redessine pas sous les doigts. Une case qu'on coche
 *  ne retient rien en cours : la carte se redessine. */
const onYTape = (div) => div.contains(document.activeElement) && document.activeElement.type !== "checkbox";

/** Ce que l'aperçu rend pour chaque carte : la paie de son identité (une carte jamais écrite n'en a pas). `seule` : la
 *  réponse d'une écriture, qui ne rend que la carte écrite ; les autres n'ont pas changé et restent telles qu'elles sont. */
function poserLesPaies(a, seule = false) {
  document.querySelectorAll("#engagements .engagement").forEach((div) => {
    const p = div.dataset.engagement ? a.paies.find((x) => JSON.stringify(x.engagement) === div.dataset.engagement) : null;
    if (seule && !p) return;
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
      if ((oubliees || forme(avant) !== forme(div._paie)) && !onYTape(div) && !CALENDRIER_OUVERT) dessinerCarte(div);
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

/** Le montant cliqué que la boîte suit : celui de la ligne `ligne`, ou celui du bas qu'on a cliqué (`ancre` : son nom dans
 *  la paie). */
function ancreDeLaVisee(div, v) {
  return div.querySelector(v.ligne != null ? `.montant-vise[data-viser-ligne="${v.ligne}"]` : `.montant-vise[data-viser-montant="${v.ancre}"]`);
}

/** VISER UN MONTANT (`ajuster`) : un montant qui se vise, cliqué, ouvre sous lui une petite boîte, choisie sur la cible
 *  que la route lui donne (`data-viser-cible` : `se_visent` de la paie, `se_vise` de la ligne). La route, appelée sans
 *  montant, dit d'où l'on part (sa phrase, et `depart` : ce qui s'offre à viser, chacun son libellé et ce qu'il fait ;
 *  elle offre toujours au moins un montant). Un second clic sur le même montant la ferme. */
async function ouvrirLaVisee(div, b, ligne) {
  const ancre = b.dataset.viserMontant || null;
  const v = div._visee;
  if (v && v.ligne === ligne && v.ancre === ancre) { fermerLaVisee(div); return; }
  let r;
  try {
    r = await aSonTour(() => api("ajuster", contexteDuVise(div, ligne)));
  } catch (e) {
    dire(e, "erreur");
    return;
  }
  fermerLaVisee(div);
  const cible = b.dataset.viserCible;
  const choisi = r.depart.find((d) => d.cible === cible);
  div._visee = { ligne, ancre, phrase: r.phrase, depart: r.depart, cible, valeur: enEuros(choisi.montant, 2), erreur: null };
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

/** LA BOÎTE DU MONTANT VISÉ, en deux lignes : d'où l'on part (la phrase de la route), puis « Viser [ ] € de
 *  [ ▾ ] [OK] » ; la case porte d'abord ce que fait le choix, et le reprend quand le choix change. Posée sous son montant,
 *  elle reste ouverte quand la carte se repeint ; son montant parti, elle se ferme. */
function poserLaVisee(div) {
  const v = div._visee;
  const ancre = v ? ancreDeLaVisee(div, v) : null;
  if (!v || !ancre) { if (v) fermerLaVisee(div); return; }
  let boite = div.querySelector(":scope > .boite-viser");
  if (!boite) {
    const f = CATALOGUE.ajuster;
    boite = document.createElement("div");
    boite.className = "boite-viser";
    boite.innerHTML = `<p class="visee-depart">${echapper(v.phrase)}</p>
      <p class="visee-cases">Viser
        <input type="text" inputmode="decimal" class="visee-montant" value="${echapper(v.valeur)}"> € de
        <select class="visee-cible">${v.depart.map((d) => `<option value="${echapper(d.cible)}"${d.cible === v.cible ? " selected" : ""}>${
          echapper(d.libelle)}</option>`).join("")}</select>
        <button type="button" class="secondaire visee-ok">${echapper(f.bouton)}</button></p>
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
    r = await aSonTour(() => api("ajuster", { ...contexteDuVise(div, v.ligne), cible: v.cible, montant: v.valeur }));
  } catch (e) {
    v.erreur = e;
    oterLaBoiteVisee(div);
    poserLaVisee(div);
    return;
  }
  fermerLaVisee(div);
  dire(r.phrase);
  // Les taux trouvés s'écrivent sur leurs lignes (`rang`), et le salaire du mois s'il change : comme si on les tapait.
  const e = r.trouve.engagements[0];
  const changements = [];
  if (e.lignes.length) {
    const cle = caseDesLignes(div).cle;
    changements.push({ case: cle, valeur: (div._carte[cle] || []).map((l, i) => {
      const t = e.lignes.find((x) => x.rang === i);
      const ligne = t ? { ...l, taux: t.taux } : l;
      // La ligne s'écrit avec les seules clés de sa rubrique, comme une ligne tapée (`lireLesLignes`) : le brouillon
      // en porte d'autres, que la route ne lit pas.
      return rubriqueDe(ligne.rubrique) ? ligneDonnee(ligne, rubriqueDe(ligne.rubrique)) : ligne;
    }) });
  }
  if ("salaire_mensuel" in e) changements.push({ case: "salaire_mensuel", valeur: e.salaire_mensuel });
  if (changements.length) await changer(div, changements);
}

/* ------------------------------------------------ l'état de l'engagement et ses gestes */

/** LA LIGNE D'UN ENGAGEMENT VALIDÉ : quand (ses jours travaillés du mois, `dates_travail`), qui et pour quoi (son
 *  spectacle, ce qu'il paie, `paye_dit`, un contrat repris), au survol son bulletin, son contrat et sa validation, ses
 *  trois carrés, son net payé. Un clic l'ouvre, toutes ses cases modifiables : rien ne s'écrit avant « Modifier
 *  l'engagement ». */
function dessinerLaLigne(div) {
  const ligne = div._ligne, p = div._paie;
  const q = p ? p.quand : null;
  const pourquoi = [pourQuoi(ligne), p && p.paye_dit, ligne.repris_dit].filter(Boolean).join(" · ");
  const detail = [p && p.bulletin_dit, ligne.numero_dit, ligne.validee_dit].filter(Boolean).join(" · ");
  div.innerHTML = `
    <div class="e-resume">
      <div class="carte-quand"${q ? ` title="${echapper(q.titre)}"` : ""}>
        ${q ? `<b class="${q.epars ? "epars" : ""}">${echapper(q.jours)}</b><span>${echapper(q.mois)}</span>` : ""}</div>
      <div class="carte-qui" title="${echapper(detail)}"><span class="carte-nom"><b>${echapper(ligne.nom)}</b></span>
        <span class="discret">${echapper(pourquoi)}</span></div>
      <div class="carte-actes">${bandeauEtats(ligne, false)}</div>
      <div class="carte-net" title="net payé">${p ? echapper(netPaye(p.net_paye)) : ""}</div>
      <span class="carte-modifier"><button class="lien carte-imprevu" title="${echapper(ligne.copier.libelle)}" aria-label="${echapper(ligne.copier.libelle)}">&hellip;</button></span>
    </div>
    <div class="e-imprevus"></div>`;
  poserLesChevrons(div);
  const resume = div.querySelector(".e-resume");
  rendreOuvrable(resume, () => ouvrirEnModification(div), "Voir l'engagement");
  const porte = div.querySelector(".carte-imprevu");
  porte.onclick = (ev) => { ev.preventDefault(); ev.stopPropagation(); menuDeLaLigne(porte, ligne.copier); };
  peindreImprevusDesCartes();
}

/** Sous une carte ouverte : son état (`etat-par-engagement`) et ses gestes ; validée, quand (`valide_dit`), ses pièces et
 *  ses versions. */
function peindreLesEtats(div) {
  const cible = div.querySelector(".etats");
  if (!cible) return;
  const ligne = div._ligne;
  // LES GESTES DE LA CARTE, tels que sa ligne les rend (`gestes`) ; une carte neuve jamais écrite, ceux que la route
  // saisie rend pour elle (`nouvelle_carte.gestes`). Une carte écrite sans ligne : `etat-par-engagement` a refusé, et
  // sa phrase se dit à la place des gestes ; pas encore lu, rien. La porte des imprévus (`imprevu`, son mot) : celle
  // d'un engagement validé.
  const g = ligne ? ligne.gestes : !div.dataset.engagement ? NOUVELLE_CARTE.gestes : null;
  const imprevu = g && g.imprevu ? `<button type="button" class="lien e-imprevu-btn">${echapper(g.imprevu)}</button>` : "";
  // « Avancé » (`titreDeLAvance`) s'ouvre par un geste de cette rangée, à côté des autres ; ses cases viennent au-dessus
  // d'elle.
  const replie = div.querySelector(":scope > .e-avance");
  const avance = replie ? `<button type="button" class="lien e-avance-btn" aria-expanded="${replie.open}">${echapper(titreDeLAvance(div))}</button>` : "";
  const bouton = (a, classe) => (a ? `<button class="${classeDuGeste(a)} ${classe}">${echapper(a.libelle)}</button>` : "");
  // Validé et ouvert, sans brouillon (`reduire` rendu) : « Réduire », en bas et en trait en haut à droite de la carte ;
  // avec un brouillon, « Annuler » et « Modifier l'engagement », en bas.
  const rien = !!(g && g.reduire);
  const annuler = g ? (g.reduire || g.annuler) : null;
  div.querySelectorAll(":scope > .v-reduire").forEach((b) => b.remove());
  if (rien) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "v-reduire";
    b.textContent = "\u2014";
    b.title = g.reduire.libelle;
    b.setAttribute("aria-label", g.reduire.libelle);
    b.onclick = (ev) => { ev.preventDefault(); annulerLaCarte(div, g.reduire); };
    div.prepend(b);
  }
  const gestes = g
    ? [bouton(g.retirer, "retirer-engagement"), bouton(annuler, "v-annuler"), rien ? "" : bouton(g.modifier, "v-modifier"),
      bouton(g.valider, "v-valider")].join("")
    : div.dataset.engagement && ETATS_REFUS ? `<span class="encart erreur">${htmlDuRefus(ETATS_REFUS)}</span>` : "";
  const valide = !!(ligne && ligne.valide);
  // Les pièces parties s'ouvrent par leur carré (`lien`, `bandeauEtats`) : la ligne de la validation ne les redit pas,
  // ni le nom et le spectacle, que les cases de la carte disent.
  const fait = valide ? [`<b>Engagement validé</b> ${ligne.valide_dit ? echapper(ligne.valide_dit) : ""}`, versionsDe(ligne)]
    .filter(Boolean).join(" · ") : "";
  cible.innerHTML = `${ligne ? bandeauEtats(ligne, true, valide) : ""}
    <div class="validation${valide ? " faite" : ""}">${fait ? `<span>${fait}</span>` : ""}<span class="boutons">${avance}${imprevu}${gestes}</span></div>`;
  brancherRecu(div);
  const sur = (s, f) => { const b = cible.querySelector(s); if (b) b.onclick = (ev) => { ev.preventDefault(); f(ev); }; };
  sur(".v-valider", () => validerLaCarte(g.valider));
  sur(".v-modifier", () => modifierLaCarte(div, g.modifier));
  sur(".v-annuler", () => annulerLaCarte(div, annuler));
  sur(".retirer-engagement", () => retirerLaCarte(div, g.retirer));
  sur(".e-imprevu-btn", (ev) => { ev.stopPropagation(); menuImprevu(ev.currentTarget, { div }); });
  sur(".e-avance-btn", () => { if (replie) replie.open = !replie.open; });
  sur(".carte-versions", (ev) => { ev.stopPropagation(); boiteFrise(ligne); });
  cible.querySelectorAll(".v-pieces").forEach((b) => { b.onclick = () => boitePieces(ligne, b.dataset.acte); });
}

/** Les états des engagements lus (`ETATS_ENGAGEMENTS`), posés sur leurs cartes : une carte qui change d'état (validée,
 *  ou plus) se redessine, une autre ne repeint que son état. */
function peindreEtats() {
  document.querySelectorAll("#engagements .engagement").forEach((div) => {
    const ligne = ETATS_ENGAGEMENTS && div.dataset.engagement ? ETATS_ENGAGEMENTS.get(div.dataset.engagement) : undefined;
    const avant = !!(div._ligne && div._ligne.valide);
    div._ligne = ligne;
    try {
      if (avant !== !!(ligne && ligne.valide)) dessinerCarte(div);
      else if (carteFermee(div)) dessinerLaLigne(div);
      else peindreLesEtats(div);
    } catch (e) {
      dessinerCarte(div);
    }
  });
}

/** « Valider l'engagement » (`geste`, de la ligne de la carte) : ce qui s'écrit encore s'écrit d'abord ; puis la route
 *  valide le brouillon écrit, ou dit le fait qui lui manque sans rien écrire. Validé, le mois se relit : la carte se
 *  referme en sa ligne. */
async function validerLaCarte(geste) {
  const mois = geste.charge.mois;
  try {
    await enregistrerSaisie(true);
    const r = await aSonTour(() => api(geste.route, geste.charge));
    dire(r.phrase);
    // Une carte validée compte au palier des autres cartes de son salarié : leur aide se redemande.
    oublierLesBulles();
    await chargerMois(mois, true);
    // Validée, elle compte dans l'historique des mois.
    relireLEtat();
  } catch (e) { dire(e, "erreur"); }
}

/** « Annuler » et « Réduire » (`geste`, de la carte validée `div`), et « Retirer cet engagement » d'une carte neuve
 *  jamais écrite : la route du geste joue (« Annuler » efface le brouillon, la carte validée reste telle qu'elle est ;
 *  les autres relisent le mois), puis le mois se relit (`chargerMois`) : la carte validée se referme en sa ligne, la
 *  carte neuve n'y est plus. */
async function annulerLaCarte(div, geste) {
  try {
    await aSonTour(() => api(geste.route, geste.charge));
    div._ouverte = false;
    await chargerMois(geste.charge.mois, true);
  } catch (e) { dire(e, "erreur"); }
}

/** « Retirer cet engagement » (`geste`, de la carte `div`) : la route décide (rien de parti, il s'efface ; un envoi parti,
 *  elle avertit, et la page propose de le rendre non actif). */
async function retirerLaCarte(div, geste) {
  const mois = geste.charge.mois;
  const charge = geste.charge;
  try {
    await enregistrerSaisie(true);
    let r = await api(geste.route, charge);
    if (r.avertissement) {
      if (!await boiteNonActif(r.avertissement)) return;
      r = await api(geste.route, { ...charge, confirme: true });
    }
    dire(r.phrase);
    div._ouverte = false;
    await chargerMois(mois, true);
  } catch (e) { dire(e, "erreur"); }
}

/** UN CLIC SUR UN ENGAGEMENT VALIDÉ L'OUVRE, toutes ses cases modifiables ; ce qu'on y change s'écrit dans son
 *  brouillon, et l'engagement validé ne change qu'à « Modifier l'engagement ». Fermée, sa paie n'est que sa ligne
 *  (`apercu` du mois) : sa paie entière se lit à l'ouverture (`apercu` avec son `engagement`). */
async function ouvrirEnModification(div) {
  if (!div._ligne || !div._ligne.valide) return;
  if (div._paie && !div._paie.carte) {
    const mois = MOIS_AFFICHE;
    let a;
    try { a = await aSonTour(() => api("apercu", { mois, engagement: JSON.parse(div.dataset.engagement) })); } catch (e) { dire(e, "erreur"); return; }
    if (MOIS_AFFICHE !== mois) return;
    div._paie = a.paies.find((x) => JSON.stringify(x.engagement) === div.dataset.engagement) || null;
  }
  div._ouverte = true;
  dessinerCarte(div);
}

/** « MODIFIER L'ENGAGEMENT » : la route écrit le brouillon de la carte à la place de l'engagement validé, dit que rien
 *  n'a changé, ou rend son avertissement quand ce qui est parti le demande. Rend vrai quand c'est écrit (ou que rien
 *  n'avait changé). */
async function modifierLaCarte(div, geste) {
  const mois = geste.charge.mois;
  try {
    await enregistrerSaisie(true);
    const charge = { ...geste.charge, jour: null };
    let r = await api(geste.route, charge);
    while (r && r.avertissement) {
      const reponse = await boiteAvertissement(r.avertissement);
      if (!reponse) return false;
      r = await api(geste.route, { ...charge, confirme: true, jour: reponse.jour });
    }
    if (r && r.change) dire(r.phrase);
    // Écrite, elle se referme ; les autres cartes modifiées restent ouvertes (leur brouillon).
    div._ouverte = false;
    // Ses dates l'ont fait passer dans un autre mois : l'écran le suit (`suivreLaCarte`).
    if (r && r.mois !== mois) { await suivreLaCarte(div, r, true); return true; }
    // L'engagement modifié change le palier des autres cartes de son salarié : leur aide se redemande.
    oublierLesBulles();
    await chargerMois(mois, true);
    return true;
  } catch (e) { dire(e, "erreur"); return false; }
}

/* ------------------------------------------------ ce que les imprévus font sur une carte */

/** LA FIN D'UN CONTRAT, OUVERTE DEPUIS UN IMPRÉVU (la porte de la rupture, ou la case d'un manque de fin) : la carte
 *  s'ouvre (rouverte à la modification si elle est validée), sa branche de fin aussi, et la case `champ` (sinon la
 *  première de la fin) vient sous le curseur ; une case que la carte n'ouvre pas ne se trouve pas (rend `false`). */
async function ouvrirLaFin(div, champ) {
  if (carteFermee(div)) await ouvrirEnModification(div);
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

/** RETIRER DES JOURS PAYÉS PENDANT UN IMPRÉVU (`jours` : `{rubrique, iso}`, ce que la route `imprevus` nomme) : chaque
 *  jour quitte la ligne de sa rubrique qui le porte, et les lignes partent à la route, comme décochées au calendrier ; la
 *  route tient ensemble la quantité de la ligne et celle de ses jours (`LignePaie::jours_tenus`), et la carte se redessine
 *  de ce qu'elle rend. Rend le nombre de jours retirés : aucun quand la carte est validée et fermée, ou qu'aucune ligne ne
 *  les porte. */
async function retirerDesJours(div, jours) {
  if (carteFermee(div)) return 0;
  // Les lignes telles que la carte les montre, chaque jour avec la quantité que la route lui rend : le jour retiré part
  // avec la sienne (`lireLesLignes`, comme la croix d'un jour).
  const bloc = div.querySelector(".case-lignes");
  if (!bloc) return 0;
  const lignes = lireLesLignes(bloc);
  let retires = 0;
  // Les clés de jours d'une ligne : celles que sa rubrique dit de forme `jours`.
  const clesDeJours = (l) => (rubriqueDe(l.rubrique) ? rubriqueDe(l.rubrique).cles.filter((c) => c.forme === "jours").map((c) => c.cle) : []);
  jours.forEach(({ rubrique, iso }) => {
    for (const l of lignes.filter((x) => x.rubrique === rubrique)) {
      const k = clesDeJours(l).find((c) => (l[c] || []).some((d) => jourDe(d) === iso));
      if (!k) continue;
      l[k] = l[k].filter((d) => jourDe(d) !== iso);
      retires += 1;
      return;
    }
  });
  if (retires) await changer(div, [{ case: caseDesLignes(div).cle, valeur: lignes }]);
  return retires;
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

/** Le début du contrat d'une carte : celui qu'elle écrit, sinon celui que le moteur tire de ses jours (`prerempli`). */
function debutDuBloc(div) {
  const r = rendueDe(div);
  return div._carte.debut || (r && r.prerempli.debut) || undefined;
}

/** Le numéro du contrat d'une carte : celui que l'aperçu rend (`numero_contrat`), sinon celui qu'elle écrit. */
function numeroDuBloc(div) {
  return (div._paie && div._paie.numero_contrat) || div._carte.numero || undefined;
}

/** La fin du contrat d'une carte, quand l'aperçu dit qu'elle a un sens ici (`contrat.rupture`) ; aucune sinon, ni quand
 *  elle ne se lit pas (`illisible` : la carte le dit, `faute`). */
function ruptureDuBloc(div) {
  const r = div._paie && div._paie.contrat && div._paie.contrat.rupture;
  return r && !r.illisible ? r : null;
}

/** Ce qu'un engagement dit de lui-même en une ligne : son spectacle, ou la nature de son contrat. */
function pourQuoi(ligne) {
  return ligne.spectacle || ligne.nature;
}


/* ------------------------------------------------ les cartes du mois */

/** UNE CARTE VALIDÉE MODIFIÉE SANS ÊTRE ÉCRITE (sa ligne offre « Annuler » et « Modifier l'engagement »,
 *  `GestesDuValide::Modifiee`) SE QUITTE COMME TOUT ÉCRAN RETENU (`quitterLEcran`) : la boîte demande (enregistrer :
 *  « Modifier l'engagement » ; jeter : « Annuler » ; rester) ; celle que la route dit se revalider d'elle-même
 *  (`se_revalide_en_partant` de la route saisie : un contrat payé au mois) passe par « Modifier l'engagement » sans rien
 *  demander, et la boîte ne s'ouvre que s'il refuse. */
function retenirLaCarte(div) {
  const modifiee = () => (div._ligne && div._ligne.gestes.modifier ? div._ligne.gestes : null);
  retenirLEcran(div, {
    change: () => !!modifiee(),
    seul: () => !!div._seRevalide,
    enregistrer: () => { const g = modifiee(); return g ? modifierLaCarte(div, g.modifier) : false; },
    // Jeter efface le brouillon ; l'écran qu'on rejoint se lit ensuite.
    jeter: () => { const g = modifiee(); return g ? aSonTour(() => api(g.annuler.route, g.annuler.charge)) : null; },
  });
}

/** Comment une carte était ouverte : sa fin, « Avancé », ses bulles, ses « par jour ». Un redessin la rouvre ainsi
 *  (`poserLesCartes`, `suivreLaCarte`). */
function commeElleEtaitOuverte(div) {
  return { _finOuverte: div._finOuverte, _avance: div._avance, _bulles: div._bulles, _parJour: div._parJour };
}

/** LES CARTES DU MOIS LU (`saisie`, le mois `pose`) : une par engagement, sa carte et son identité. Quand le mois que
 *  l'écran montrait (`quitte`) se redessine, ses cartes validées modifiées s'y rouvrent comme elles étaient ouvertes (la
 *  route montre leur brouillon), et ses cartes neuves ou copiées pas encore écrites (`_proposee`) restent, après les
 *  autres. Une carte dont l'engagement n'est plus dans le mois (retiré, passé dans un autre mois) ne se rouvre pas. */
function poserLesCartes(r, quitte, pose) {
  const cible = document.getElementById("engagements");
  const gardees = new Map();
  const neuves = [];
  if (quitte === pose) {
    cible.querySelectorAll(".engagement").forEach((div) => {
      if (div.dataset.engagement && div._ligne && div._ligne.gestes.modifier) {
        gardees.set(div.dataset.engagement, { _ouverte: true, ...commeElleEtaitOuverte(div) });
      } else if (!div.dataset.engagement && div._proposee) {
        neuves.push(div);
      }
    });
  }
  cible.innerHTML = "";
  r.saisie.engagements.forEach((e, i) => {
    const garde = r.identites[i] ? gardees.get(JSON.stringify(r.identites[i])) : null;
    const div = carteDEngagement(e, r.identites[i], r.ouvertes[i]);
    div._aCompleter = r.a_completer[i];
    div._seRevalide = r.se_revalide_en_partant[i];
    if (garde) {
      Object.assign(div, garde);
      dessinerCarte(div);
    }
    cible.appendChild(div);
    if (div.dataset.engagement) retenirLaCarte(div);
  });
  neuves.forEach((div) => cible.appendChild(div));
}

/* UNE CARTE NEUVE s'ouvre telle que la route la rend (`nouvelle_carte.brouillon` de la route saisie : sa nature,
 * sans ligne avant son salarié) ; elle s'écrit à sa première case remplie, avec ce qu'elle montrait (`enregistrer`), comme une carte copiée. */
document.getElementById("ajouter-engagement").onclick = () => {
  const div = carteDEngagement(NOUVELLE_CARTE.brouillon, null);
  div._proposee = NOUVELLE_CARTE.enregistrer;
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
    dire(`${r.phrase} Elle ne s'ouvre pas ici : l'écran a quitté le mois de l'engagement. Revenez-y et copiez de nouveau.`, "erreur");
    return;
  }
  const div = carteDEngagement(r.brouillon, null, r.ouvertes);
  div._proposee = r.enregistrer;
  document.getElementById("engagements").appendChild(div);
  noteSaisie(r.phrase);
  div.scrollIntoView({ block: "center" });
}

/* LES CONTRATS REPRIS D'UN AUTRE LOGICIEL QUI COURENT ENCORE (`contrats-en-cours`) : chacun se montre avec ce que la route
 * en dit, et « Reprendre » écrit l'engagement qu'elle rend pour lui, case par case. */
async function poserContratsEnCours(mois) {
  let r;
  try { r = await api("contrats-en-cours", { mois }); } catch (e) { dire(e, "erreur"); return; }
  if (MOIS_AFFICHE !== mois) return;
  connaitreLesNatures(r.cartes_des_natures);
  const cible = document.getElementById("engagements");
  r.contrats.filter((c) => !c.deja_repris).forEach((c) => {
    const div = document.createElement("div");
    div.className = "a-reprendre";
    div.innerHTML = `<p><b>${echapper(c.nom)}</b> <span class="discret">— ${echapper(r.reprise || "")}</span></p>
      <p><button class="secondaire">Reprendre</button></p>`;
    div.querySelector("button").onclick = async () => {
      // Ce que la route rend s'écrit case par case : chaque clé qui est une case de sa nature (la nature, elle, est celle
      // de la carte neuve) ; ses lignes, telles que la route les lit.
      const e = c.engagement;
      const neuve = carteDEngagement({ nature: e.nature }, null);
      const cases = casesDeLaCarte(neuve);
      const changements = cases.filter((d) => d.cle in e).map((d) => ({ case: d.cle, valeur: d.forme === "lignes"
        ? e[d.cle].map((l) => (rubriqueDe(l.rubrique) ? ligneDonnee(l, rubriqueDe(l.rubrique)) : l)) : e[d.cle] }));
      div.replaceWith(neuve);
      await changer(neuve, changements);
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
  // Dans sa carte, `poserLaLigne` compte les rangs avec la ligne encore à sa place.
  if (p.dans === p.bloc) poserLaLigne(div, p.ligne, p.rang >= p.depuis ? p.rang + 1 : p.rang, p.depuis);
  else poserLaLigne(div, p.ligne, p.rang);
}

/** Pose la ligne `ligne` dans la carte `div`, au rang `rang` (au bout sans lui) ; venue de sa propre carte (`depuis`, son
 *  rang), elle y change de place. */
function poserLaLigne(div, ligne, rang, depuis = null) {
  if (carteFermee(div)) return;
  const bloc = div.querySelector(".case-lignes");
  if (!bloc) return;
  const lignes = lireLesLignes(bloc);
  let a = rang == null ? lignes.length : rang;
  if (depuis != null) {
    lignes.splice(depuis, 1);
    if (a > depuis) a -= 1;
    if (a === depuis) return;
    // Les bulles et « par jour » ouverts suivaient les rangs : la ligne déplacée les referme.
    bullesOuvertes(div).clear();
    joursOuverts(div).clear();
  }
  lignes.splice(a, 0, structuredClone(ligne));
  changer(div, [{ case: bloc.dataset.cle, valeur: lignes }]);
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
  if (rangee) choix.push(["Copier la ligne", () => copierLaLigne(rangee)]);
  if (LIGNE_COPIEE) choix.push(["Coller la ligne", () => poserLaLigne(div, LIGNE_COPIEE)]);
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
