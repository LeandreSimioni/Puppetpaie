/* L'HISTORIQUE : l'écran que rend la route `historique-ecran`, posé par le dessinateur commun (js/avance.js). On y
   voit ce que chaque mois a produit, envoyé et reçu ; la page Engagements est l'endroit où on le fait. */
"use strict";

/** L'écran de l'Historique, posé ou en train de l'être. */
let HISTORIQUE_POSE = Promise.resolve();

function dessinerHistorique() {
  HISTORIQUE_POSE = dessinerLEcranRendu(document.getElementById("historique-ecran"), routeQuiRend("Historique"));
  return HISTORIQUE_POSE;
}

/** Le mois `mois` déplié dans l'Historique : depuis l'étape d'un mois (« voir les envois et leurs retours »). */
async function ouvrirMoisHistorique(mois) {
  document.querySelector('.onglets button[data-vue="historique"]').click();
  await HISTORIQUE_POSE;
  ouvrirLeRang(document.getElementById("historique-ecran"), PORTES.historique_mois, { mois }, { annee: Number(mois.slice(0, 4)) });
}
