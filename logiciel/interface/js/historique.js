/* L'HISTORIQUE : l'écran que rend la route `historique-ecran`, posé par le dessinateur commun (js/avance.js). On y
   voit ce que chaque mois a produit, envoyé et reçu ; la page Engagements est l'endroit où on le fait. */
"use strict";

/** L'écran de l'Historique, posé ou en train de l'être (`pose`). */
function dessinerHistorique() {
  const cible = document.getElementById("historique-ecran");
  cible.pose = dessinerLEcranRendu(cible, routeQuiRend("Historique"));
}

/** Le mois de `charge` (celle de la route `historique-mois`) déplié dans l'Historique, puis la partie qu'elle dit : depuis
 *  l'étape d'un mois (« Voir le bilan… »). */
async function ouvrirMoisHistorique(charge) {
  const onglet = document.querySelector('.onglets button[data-vue="historique"]');
  // Le clic demande d'abord si l'on quitte sa saisie : on attend sa fin, puis l'écran qu'il pose.
  await onglet.onclick({ isTrusted: false });
  if (!onglet.classList.contains("actif")) return;
  const cible = document.getElementById("historique-ecran");
  await cible.pose;
  const mois = charge.mois;
  await ouvrirLeRang(cible, PORTES.historique_mois, { mois }, { annee: Number(mois.slice(0, 4)) });
  if (charge.partie) await ouvrirLeRang(cible, PORTES.historique_mois, charge);
}
