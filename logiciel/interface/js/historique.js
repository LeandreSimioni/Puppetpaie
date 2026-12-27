/* L'HISTORIQUE : l'écran que rend la route `historique-ecran`, posé par le dessinateur commun (js/avance.js) : tout ce
   qui est parti et revenu, ligne par ligne, du plus récent au plus ancien. */
"use strict";

/** Le signe de chaque catégorie d'un fait, le même dans sa case et sur ses lignes (la charte : un trait de 1,7, la couleur
 *  du texte). Un départ sort du plateau, un retour y entre. */
const SIGNES = {
  "contrats": '<path d="M4 20l1.2-4.6L16.4 4.2a1.9 1.9 0 0 1 2.7 0l.7.7a1.9 1.9 0 0 1 0 2.7L8.6 18.8z"/><path d="M14 6.6l3.4 3.4"/>',
  "bulletins": '<path d="M6 3h8l4 4v14H6z"/><path d="M14 3v4h4"/><path d="M14.6 11.2a3 3 0 1 0 0 5M8.6 12.9h4M8.6 14.6h4"/>',
  "dpae-et-dsn": '<path d="M12 13V3M8 7l4-4 4 4"/><path d="M4 14v6h16v-6"/>',
  "retours": '<path d="M12 3v10M8 9.5l4 4 4-4"/><path d="M4 14v6h16v-6"/>',
  "validations": '<path d="M4 4h16v16H4z"/><path d="M8 12.2l2.8 2.8L16 9.4"/>',
  "essais": '<path d="M9.5 3h5M10.5 3v6L5 19a1.4 1.4 0 0 0 1.3 2h11.4A1.4 1.4 0 0 0 19 19l-5.5-10V3M7.6 15h8.8"/>',
};
const signe = (categorie) => `<svg class="signe" viewBox="0 0 24 24" aria-hidden="true">${SIGNES[categorie]}</svg>`;

/** LE CHOIX DES CATÉGORIES (leur ordre, celles qu'on montre) se garde sur ce navigateur, comme la taille du texte : la
 *  charge de la route, telle qu'on la lui a envoyée. */
const CLE_DES_CATEGORIES = "puppetpaie.historique";
function choixGarde() {
  try { return JSON.parse(localStorage.getItem(CLE_DES_CATEGORIES)); } catch { return null; }   // ce navigateur ne garde rien
}
function garderLeChoix(choix) {
  try {
    if (choix) localStorage.setItem(CLE_DES_CATEGORIES, JSON.stringify(choix));
    else localStorage.removeItem(CLE_DES_CATEGORIES);
  } catch { /* ce navigateur ne garde rien */ }
}

/** L'écran de l'Historique, posé ou en train de l'être (`pose`), avec le choix gardé ; un choix que la route refuse
 *  s'oublie, et l'écran se lit sans lui. */
function dessinerHistorique() {
  const cible = document.getElementById("historique-ecran");
  const f = routeQuiRend("Historique");
  const choix = choixGarde();
  if (choix && !(cible.lectures || {})[f.nom]) cible.lectures = { [f.nom]: choix };
  cible.quandRefus = () => {
    if (!choixGarde()) return false;
    garderLeChoix(null);
    cible.lectures = {};
    return true;
  };
  cible.pose = dessinerLEcranRendu(cible, f);
  return cible.pose;
}

/** LES CASES DES CATÉGORIES (`categories` d'un écran), en tête : bleue, on les voit ; noire, non. */
const casesDesCategories = (categories) => `<div class="categories">${categories.map((c) =>
  `<button type="button" class="categorie${c.montree ? " montree" : ""}" data-categorie="${echapper(c.categorie)}" aria-pressed="${c.montree}">${signe(c.categorie)}${echapper(c.libelle)}</button>`).join("")}</div>`;

/** Un clic montre ou cache une catégorie, un glissé la change de place (les flèches du clavier aussi) : la route relit l'écran
 *  avec ce choix, qui se garde. */
function brancherLesCategories(cible) {
  const bloc = cible.querySelector(":scope > .categories");
  const cases = () => [...bloc.querySelectorAll(".categorie")];
  const relire = async () => {
    const nom = (b) => b.dataset.categorie;
    const choix = { ordre: cases().map(nom), montrees: cases().filter((b) => b.classList.contains("montree")).map(nom) };
    garderLeChoix(choix);
    cible.lectures = { ...cible.lectures, [cible.routeDeLEcran]: choix };
    await dessinerLEcranRendu(cible, CATALOGUE[cible.routeDeLEcran]);
  };
  cases().forEach((b) => {
    let depart = null, tenue = false, avant = "";
    const ordre = () => cases().map((x) => x.dataset.categorie).join();
    const suivre = (e) => {
      if (!tenue && Math.hypot(e.clientX - depart.clientX, e.clientY - depart.clientY) < 6) return;
      tenue = true;
      b.classList.add("tenue");
      const sous = document.elementsFromPoint(e.clientX, e.clientY).find((x) => x !== b && x.classList.contains("categorie") && x.parentElement === bloc);
      if (!sous) return;
      const milieu = sous.getBoundingClientRect();
      // Passé le milieu de sa voisine, elle prend sa place : sans quoi deux cases de largeurs différentes s'échangent sans fin.
      if (e.clientX > milieu.left + milieu.width / 2) sous.after(b); else sous.before(b);
    };
    const lacher = () => {
      document.removeEventListener("pointermove", suivre);
      document.removeEventListener("pointerup", lacher);
      document.removeEventListener("pointercancel", lacher);
      b.classList.remove("tenue");
      if (tenue && ordre() !== avant) relire();
    };
    // Le document suit le geste : déplacée dans la page, la case perdrait le pointeur.
    b.onpointerdown = (e) => {
      if (e.button) return;
      depart = e; tenue = false; avant = ordre();
      document.addEventListener("pointermove", suivre);
      document.addEventListener("pointerup", lacher);
      document.addEventListener("pointercancel", lacher);
    };
    b.onclick = () => {
      if (tenue) { tenue = false; return; }
      b.classList.toggle("montree");
      relire();
    };
    b.onkeydown = async (e) => {
      const voisine = e.key === "ArrowLeft" ? b.previousElementSibling : e.key === "ArrowRight" ? b.nextElementSibling : null;
      if (!voisine) return;
      e.preventDefault();
      if (e.key === "ArrowLeft") voisine.before(b); else voisine.after(b);
      await relire();
      const elle = cible.querySelector(`[data-categorie="${b.dataset.categorie}"]`);
      if (elle) elle.focus();
    };
  });
}

/** LES REPÈRES D'UN FAIT, devant sa ligne : son jour, dit une fois ; son heure ; son signe, dans la colonne de sa catégorie. */
function reperesDuFait(fait, colonnes) {
  return `<span class="fait-jour">${fait.meme_jour ? "" : echapper(fait.jour)}</span><span class="fait-heure">${echapper(fait.heure || "")}</span><span class="damier">${
    colonnes.map((c) => `<span>${c === fait.categorie ? signe(c) : ""}</span>`).join("")}</span>`;
}
