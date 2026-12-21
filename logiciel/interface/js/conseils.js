/* LES CONSEILS « LE SAVIEZ-VOUS ? ». Une option de
 * la fiche Employeur, décochée par défaut : sans elle, le moteur ne rend
 * rien, et rien ne s'affiche. Tout se décide dans le moteur
 * (moteur/src/compagnie/conseils.rs, la banque dans donnees/conseils.json) ; la page
 * affiche :
 *   - en tête d'Engagements, l'écran que rend `conseil-du-jour` : ce que les
 *     contrats de la compagnie ont fait pour les droits de ses salariés, le
 *     conseil du jour et « un autre » ;
 *   - sous la carte d'un engagement, le conseil que la saisie appelle
 *     (le champ `conseil` de la vue d'une paie, route `apercu`) ;
 *   - dans la fiche d'un salarié, ce que la compagnie a fait pour lui
 *     (`conseils-salarie`).
 * Chaque conseil finit par la référence de son texte. Sous une carte, un
 * conseil tient en une phrase : son détail (les deux faces, les chiffres)
 * et sa référence se déplient derrière « pourquoi ? » ;
 * la phrase et le détail viennent tous deux du moteur (`texte`, `detail`). */
"use strict";

/** Un conseil, en gris, tel que la route le rend (son titre, son texte, sa référence, le mot qui déplie son détail).
 * `replie` : la phrase seule, le détail et la référence derrière `pourquoi` ; sinon la référence suit le texte. */
function conseilHtml(c, replie) {
  if (!c || !c.texte) return "";
  // Sa reference, et les textes qu'il cite, en lien (`lire`).
  const source = c.reference ? `<span class="conseil-source">(${echapper(c.reference)}) ${textesALire(c.lire)}</span>` : "";
  const suite = replie && (c.detail || source)
    ? `<details class="conseil-pourquoi"><summary>${echapper(c.pourquoi)}</summary>${
        c.detail ? echapper(c.detail) + " " : ""}${source}</details>`
    : (source ? " " + source : "");
  return `<div class="encart conseil"><span class="conseil-titre">${echapper(c.titre)}</span> ${echapper(c.texte)}${suite}</div>`;
}

/** Le conseil d'un bloc d'engagement : le premier que le moteur a posé sur l'une de ses paies (au plus un par carte),
 * replié. */
function conseilDuBloc(part) {
  const p = part.find((x) => x && x.conseil);
  return p ? conseilHtml(p.conseil, true) : "";
}

/** EN TÊTE D'ENGAGEMENTS : l'écran des conseils, tel que la route `conseil-du-jour` le rend (ce que la compagnie a fait
 *  pour ses salariés, le conseil du jour, « un autre ») ; vide quand l'option est décochée. `lu` : la lecture de
 *  l'ouverture (js/demarrage.js) ; sans elle, l'écran se relit comme on l'a laissé (`dessinerLEcranRendu`). */
function dessinerConseils(lu) {
  const cible = document.getElementById("conseils-accueil");
  const f = CATALOGUE[PORTES.conseil_du_jour];
  if (!lu) return dessinerLEcranRendu(cible, f);
  cible.routeDeLEcran = f.nom;
  cible.lectures ||= {};
  poserLEcranRendu(cible, lu, () => dessinerLEcranRendu(cible, f));
}
