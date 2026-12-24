/* LES EXPORTS : l'écran que rend la route `exports-ecran`, posé par le dessinateur commun (js/avance.js) : un rang par
   besoin de l'employeur (son comptable, les salaires, les caisses…, les papiers d'un salarié, les heures d'un
   intermittent) ; chacun se déplie sur la lecture qui le rend. Rien ne part d'ici sans son geste. */
"use strict";

/** L'écran des Exports ; venu d'une fiche salarié (« Exporter ses documents »), ses documents s'ouvrent, lui coché. */
function dessinerExports() {
  const cible = document.getElementById("exports-ecran");
  cible.pose = poserLesExports(cible);
}

async function poserLesExports(cible) {
  const venu = DOSSIER_PRECHOIX;
  DOSSIER_PRECHOIX = null;
  const charge = venu ? { salarie: venu } : {};
  let r;
  try { r = await api(PORTES.exports_ecran, charge); }
  catch (e) { cible.innerHTML = `<div class="encart erreur">${htmlDuRefus(e)}</div>`; return; }
  poserLEcranRendu(cible, r, () => dessinerExports());
  if (venu) ouvrirLeRang(cible, PORTES.dossier_formes, charge);
}

/** LA CLÔTURE D'UNE ANNÉE, depuis son rappel (`action` : la route et l'année) : le geste que l'Historique rend sur
 *  cette année (route `exercices`), dans sa boîte, comme depuis l'Historique. Une année que l'Historique ne dit plus à
 *  clore n'ouvre rien. */
async function boiteCloture(action) {
  let r;
  try { r = await api(PORTES.exercices); } catch (e) { dire(e, "erreur"); return; }
  const x = r.exercices.find((e) => String(e.annee) === String(action.charge.annee));
  const g = x && x.gestes.find((y) => y.route === action.route);
  // L'année n'est plus à clore (close entre-temps) : ce que l'Historique en dit se dit ici.
  if (!g) { dire(x ? `${x.annee} : ${x.infos_dit}` : r.exercices_dit); return; }
  await faireLeGeste(g, { titre: String(x.annee) }, async () => {});
}
