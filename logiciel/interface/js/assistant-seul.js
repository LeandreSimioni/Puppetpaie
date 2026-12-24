/* La petite fenêtre de l'assistant, quand elle sort du logiciel (assistant.html) : le plan des routes, puis la conversation ;
   sa croix ferme la fenêtre. */
"use strict";
(async () => {
  try {
    const plan = await appelerMoteur("plan-des-routes", {});
    CATALOGUE = Object.fromEntries(plan.routes.map((f) => [f.nom, f]));
    PORTES = plan.portes;
    await poserLaConversation(document.getElementById("assistant"), JSON.parse(document.getElementById("bouton").textContent),
      () => (window.fenetrePuppetPaie ? window.fenetrePuppetPaie.fermer() : window.close()));
  } catch (e) { dire(e, "erreur"); }
})();
