/* L'INDICATEUR DE LA MISE A JOUR, a gauche du pied, des l'ecran d'accueil :
   « Recherche de mise a jour » / « Logiciel a jour » / « Mise a jour en
   cours » (avec la barre) / « Redemarrer pour mettre a jour ».

   Le moteur cherche la mise a jour au lancement, en fond, et tient ou il en
   est (`maj::Recherche`) ; lance sans reseau, il reprend de lui-meme, et a
   jour, il recherche toutes les 5 minutes tant qu'il tourne. Cette page le
   lui demande par la route que le plan lui donne (`PORTES.maj`, la route
   `maj-recherche` : la meme sur l'accueil et dans la page d'une compagnie)
   et affiche ce qu'elle rend : la phrase, la bulle, la barre, et deux phrases
   qui se lisent sans survol : `exigee` (la version prete est indispensable
   avant de declarer) et `installee` (ce que la version en place, installee
   juste avant ce lancement, change d'un calcul de paie). Elle relit quand le
   moteur le dit (`relire_ms`), puis se tait. Une lecture ne fait que lire ou
   en est le moteur.

   « Redemarrer pour mettre a jour » est un clic quand le moteur l'offre
   (`redemarrer`) : le geste `redemarrer` passe la version prete au relais et
   ferme le logiciel ; le relais l'installe et rouvre la fenetre neuve. Dans la
   page d'une compagnie, la saisie s'enregistre d'abord
   (`window.avantDeQuitter`, js/demarrage.js) : si elle ne s'enregistre pas,
   on reste. */
(function () {
  let boite = null;

  function construire() {
    boite = document.createElement("div");
    boite.className = "maj";
    boite.id = "mise-a-jour";
    boite.hidden = true;
    boite.setAttribute("aria-live", "polite");
    boite.innerHTML = '<span class="maj-installee" hidden></span>'
      + '<span class="maj-texte"></span>'
      + '<button type="button" class="maj-redemarrer" hidden></button>'
      + '<span class="maj-exigee" hidden></span>'
      + '<span class="maj-barre" hidden><span></span></span>'
      + '<span class="maj-refus"></span>';
    // La fenetre se tire par son corps (accueil) : l'indicateur n'est pas une poignee.
    boite.addEventListener("mousedown", (e) => e.stopPropagation());
    boite.querySelector(".maj-redemarrer").addEventListener("click", redemarrer);
    // Au pied, a gauche : l'auteur, s'il y est deja, reste a droite.
    document.getElementById("pied").prepend(boite);
  }

  function phrase(classe, t) {
    const el = boite.querySelector(classe);
    el.hidden = !t;
    // `textContent` est nullable : un texte absent laisse l'élément vide.
    el.textContent = t;
  }

  function montrer(e) {
    if (!e || (!e.texte && !e.installee)) { boite.hidden = true; return; }
    boite.hidden = false;
    if (e.detail) boite.title = e.detail;
    else boite.removeAttribute("title");
    phrase(".maj-installee", e.installee);
    phrase(".maj-exigee", e.exigee);
    const texte = boite.querySelector(".maj-texte");
    const bouton = boite.querySelector(".maj-redemarrer");
    texte.hidden = !!e.redemarrer || !e.texte;
    bouton.hidden = !e.redemarrer;
    texte.textContent = e.texte;
    bouton.textContent = e.texte;
    const barre = boite.querySelector(".maj-barre");
    barre.hidden = !e.barre;
    barre.classList.toggle("sans-fin", e.barre && e.progression == null);
    barre.firstElementChild.style.width = e.progression == null ? "" : (e.progression * 100).toFixed(1) + "%";
  }

  // Un refus de la route se dit dans l'indicateur, a la place de ce qu'il montrait.
  function montrerLeRefus(texte) {
    boite.hidden = false;
    boite.removeAttribute("title");
    for (const c of [".maj-installee", ".maj-texte", ".maj-redemarrer", ".maj-exigee", ".maj-barre"]) boite.querySelector(c).hidden = true;
    boite.querySelector(".maj-refus").textContent = texte;
  }

  // Le rythme de relecture que le moteur a dit en dernier (`relire_ms`), et la relecture prévue : une seule à la fois.
  let relire_ms = null;
  let prevue = null;
  // Une relecture attend-elle déjà le retour de la fenêtre au premier plan ?
  let auPremierPlan = false;
  function relireDans(ms) {
    clearTimeout(prevue);
    prevue = setTimeout(lire, ms);
  }

  async function lire() {
    clearTimeout(prevue);
    prevue = null;
    // A l'accueil, le plan arrive pendant que la page se pose (`PLAN_LU`, dont le refus se dit deja : cadre_bas.html) ;
    // dans une compagnie, il est lu avant que la page demande l'indicateur (js/demarrage.js).
    if (typeof PLAN_LU !== "undefined") { try { await PLAN_LU; } catch (e) { return; } }
    let r = await window.appel(PORTES.maj, {});
    // Une lecture restée sans réponse (`injoignable` : la connexion du poste a coupé celle-là) se redemande une fois ;
    // si elle reste sans réponse, l'indicateur garde ce qu'il montrait, et relit au rythme que le moteur a dit en
    // dernier, et quand la fenêtre revient au premier plan : il ne fait qu'informer, et ne se fige pas.
    if (!r.ok && r.injoignable && !r.arrete) r = await window.appel(PORTES.maj, {});
    if (!r.ok && r.injoignable && !r.arrete) {
      if (relire_ms) relireDans(relire_ms);
      if (!auPremierPlan) {
        auPremierPlan = true;
        window.addEventListener("focus", () => { auPremierPlan = false; lire(); }, { once: true });
      }
      return;
    }
    if (!r.ok) { montrerLeRefus(r.refus.phrase); return; }
    boite.querySelector(".maj-refus").textContent = "";
    montrer(r.resultat);
    relire_ms = r.resultat.relire_ms;
    if (relire_ms) relireDans(relire_ms);
  }

  async function redemarrer() {
    const api = window.pywebview && window.pywebview.api;
    const bouton = boite.querySelector(".maj-redemarrer");
    const refus = boite.querySelector(".maj-refus");
    refus.textContent = "";
    if (typeof window.avantDeQuitter === "function" && !(await window.avantDeQuitter())) return;
    bouton.disabled = true;
    const r = await api.redemarrer();
    if (r && r.ok) {
      bouton.textContent = "Redémarrage…";
      return;
    }
    bouton.disabled = false;
    refus.textContent = r.refus.phrase;
  }

  /* Dans la page d'une compagnie, la page demande l'indicateur une fois son
     plan lu (js/demarrage.js) ; la relecture suit le moteur comme ailleurs. */
  window.miseAJourLire = () => {
    if (!boite) construire();
    return lire();
  };

  function demarrer() {
    if (!boite) construire();
    // La page d'une compagnie (son voile de demarrage) le demande une fois son plan lu.
    if (!document.getElementById("chargement")) lire();
  }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", demarrer);
  else demarrer();
})();
