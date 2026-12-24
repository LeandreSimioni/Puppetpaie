/* Ce qui part : les étapes du mois, et les boîtes qui déposent, envoient et font signer. */
"use strict";

/* =======================================================================
   LES ÉTAPES DU MOIS
   =======================================================================
   Le moteur rend (`etat-du-mois`) les colonnes du mois et, étape par étape
   (DPAE, Contrats, DSN, Documents), les groupes à dessiner : chacun son état
   (`fait`, `a_faire`, `en_attente`, `refuse`), les colonnes qu'il couvre, ce
   qu'il écrit (`compte_texte` en gras, `quoi`, `echeance.court`) et le geste
   qu'ouvre un clic. La page en fait des cases alignées sur les colonnes — la
   première, la grande, porte ce qui est fait ; ce qui reste sort à côté — et
   relie les cases d'une étape à la suivante par des traits droits (l'arbre).
   Elle ne choisit ni une couleur hors de l'état, ni une phrase, ni un geste.

   RIEN NE PART D'UN CLIC : une case ouvre un récapitulatif, qui demande le
   mot de passe DU LOGICIEL, jamais celui de l'organisme (le moteur va le
   chercher lui-même au coffre). C'est le moteur qui refuse un acte, et lui
   seul : un garde-fou posé dans un front se contourne par l'autre.
*/

/** Le geste d'un groupe ou d'un carré : la boîte de la route que le moteur nomme (`route`, avec sa `charge` ; `puis` :
 *  l'acte qui suit). Un dossier à ouvrir porte son `chemin`.
 *  `sur` : le rappel dont vient le geste (la fin de contrat à compléter : sa `fin`). */
function ouvrirGeste(action, mois, sur) {
  if (!action) return;
  // Le dossier d'un contrat signé ailleurs (`DossierDuRang`) : il s'ouvre, et ce qu'on y dépose se dit.
  if (action.chemin) return ouvrirEtDire(action.chemin, action.dit, true);
  // Un écran qui s'ouvre en boîte : la fiche de sa route le dit (`affichage`), la page le pose ; ce qu'il écrit fait se
  // relire le mois, comme tout geste (`appelerMoteur`).
  if (CATALOGUE[action.route].affichage === "boite") return ouvrirLEcranEnBoite(action);
  const m = action.charge.mois || mois;
  // CE QUE L'ACTION FAIT, la route qui la rend le dit (`fait`) : la page suit ce mot.
  switch (action.fait) {
    // La carte du contrat, sur la case où le geste mène (`case`) ; elle s'écrit par `puis`.
    case "aller_a_la_case": return allerALaCase(action.case);
    case "aller_au_mois": return null;   // le mois, déjà ouvert
    case "bilan_du_mois": return ouvrirMoisHistorique(action.charge);
    case "cloture": return boiteCloture(action);
    // SA ROUTE, appelée : sa phrase dite, le fichier qu'elle a écrit proposé (`fichier_ecrit`), le document qu'elle fait
    // regarder ouvert (`a_regarder`) ; une route qui écrit fait se relire le mois (`appelerMoteur`).
    case "appeler":
      return api(action.route, action.charge).then(direCeQuiEstFait, (e) => dire(e, "erreur"));
  }
}

/** CE QU'UN GESTE FAIT, DIT : le fichier qu'il a écrit proposé, le document qu'il fait regarder ouvert, celui qu'il
 *  imprime imprimé, sa phrase. */
function direCeQuiEstFait(r) {
  if (r.fichier_ecrit) proposerLeFichier(r.fichier_ecrit);
  if (r.a_regarder) return ouvrirEtDire(r.a_regarder, r.phrase);
  if (r.phrase) dire(r.phrase, r.couleur);
  if (r.a_imprimer) return imprimerLePdf(r.a_imprimer);
}

/** La classe d'une case : la couleur que le moteur donne au groupe (`couleur`) ; une attente se dessine en deux moitiés,
 *  l'attendue de cette couleur. */
const classeDeCase = (g) => g.coupee ? `en-attente ${g.couleur}` : g.couleur;

/** Les colonnes déjà dessinées pour un mois : une colonne qui apparaît entre en glissant. */
const COLONNES_VUES = new Map();

/** Une case : un groupe d'une étape (`k`, son rang), placé sur ses colonnes. */
function dessinerCase(et, k, g, colonnes, neuves, gestes) {
  const de = colonnes.indexOf(g.colonnes[0]) + 1;
  const a = colonnes.indexOf(g.colonnes[g.colonnes.length - 1]) + 2;
  const classe = classeDeCase(g);
  const fini = g.etat === "fait";
  const cote = g.colonnes[0] !== colonnes[0];
  const neuf = g.colonnes.some((c) => neuves.has(c));
  const ech = g.echeance && g.echeance.court;
  let bouton = "";
  if (g.action) {
    gestes.push(g.action);
    bouton = `data-geste="${gestes.length - 1}" tabindex="0" role="button"`;
  }
  const quoi = `<span class="quoi">${g.compte_texte
    ? `<span class="compte">${echapper(g.compte_texte)}</span> ` : ""}${echapper(g.quoi)}</span>`;
  // Une case coupée posée à côté n'écrit pas le nom de son étape : sa phrase entière le dit au survol.
  const survol = g.coupee && cote ? g.phrase : et.phrase;
  const limite = ech ? `<span class="ech">${echapper(ech)}</span>` : "";
  const corps = g.coupee ? `
      <span class="moitie faite"><span class="etape-rond">✓</span>${cote ? "" : `<b>${echapper(et.nom)}</b>`}</span>
      <span class="moitie attend"><span class="kase-texte">${quoi}${limite}</span></span>` : `
      <span class="etape-rond">${fini ? "✓" : k + 1}</span>
      <span class="kase-texte">
        <span class="ligne1"><b>${echapper(et.nom)}</b></span>${fini && !g.quoi ? "" : quoi}${limite}
      </span>`;
  return `<div class="kase ${classe}${cote ? " cote" : ""}${neuf ? " neuf" : ""}${bouton ? " cliquable" : ""}"
      data-k="${k}" style="grid-column:${de} / ${a}"${survol ? ` title="${echapper(survol)}"` : ""} ${bouton}>${corps}</div>`;
}

/* -------------------------------------------- le panneau des quatre étapes */
/* `lu` : la réponse d'`etat-du-mois` qu'une écriture a déjà rendue (`etat_du_mois` d'`enregistrer-saisie`) ; elle se
 * peint telle quelle, sans relire le mois. */
async function dessinerActions(mois, lu) {
  const cible = document.getElementById("actions-mois");
  if (!mois) { cible.innerHTML = ""; return; }
  if (!lu) {
    cible.innerHTML = "";
    attendreLaLecture(cible);
  }
  let e;
  try {
    e = lu ? lireReponse(lu) : await lirePiece(mois, "etat_du_mois");
  } catch (err) {
    cible.innerHTML = `<p class="discret">${htmlDuRefus(err)}</p>`;
    return;
  }
  const colonnes = e.colonnes;
  const vues = COLONNES_VUES.get(mois);
  const neuves = new Set(vues ? colonnes.filter((c) => !vues.includes(c)) : []);
  COLONNES_VUES.set(mois, colonnes);
  const gabarit = colonnes.map((c, i) => i === 0 ? "minmax(0, 1.4fr)" : "minmax(0, 1fr)").join(" ");
  const gestes = [];
  const rangees = e.etapes.map((et, k) => {
    const cases = et.groupes.map((g) => dessinerCase(et, k, g, colonnes, neuves, gestes)).join("");
    return `<li class="rangee"><div class="kases" style="grid-template-columns:${gabarit}">${cases}</div></li>`;
  }).join("");
  cible.innerHTML = `<ol class="etapes">${rangees}<svg class="arbre" aria-hidden="true"></svg></ol>`;
  dessinerOuEnEst(e, mois);

  cible.querySelectorAll("[data-geste]").forEach((d) => {
    const ouvrir = (ev) => { ev.preventDefault(); ouvrirGeste(gestes[Number(d.dataset.geste)], mois); };
    d.addEventListener("click", ouvrir);
    if (d.getAttribute("role") === "button") {
      d.addEventListener("keydown", (ev) => { if (ev.key === "Enter" || ev.key === " ") ouvrir(ev); });
    }
  });
  dessinerArbre(cible.querySelector(".etapes"));
  if (!dessinerActions.observe) {
    // L'arbre suit la largeur du panneau (fenêtre redimensionnée, colonne qui réapparaît).
    dessinerActions.observe = new ResizeObserver(() => dessinerArbre(cible.querySelector(".etapes")));
    dessinerActions.observe.observe(cible);
  }
}

/* L'ARBRE : un trait droit relie une case d'une étape à une case de la suivante. Chaque case du haut a le sien vers le
 * bas si son milieu tombe dans une case ; chaque case du bas qu'aucun trait n'atteint a le sien vers le haut. Un trait
 * qui touche une case grise est gris, celui qui touche une case faite est vert ; entre deux cases ouvertes, il prend la
 * couleur de la plus pressée. */
function dessinerArbre(liste) {
  const svg = liste && liste.querySelector(".arbre");
  if (!svg) return;
  const base = liste.getBoundingClientRect();
  if (!base.width) return;
  const rangs = [...new Set([...liste.querySelectorAll(".kase")].map((el) => el.dataset.k))];
  const boites = (k) => [...liste.querySelectorAll(`.kase[data-k="${k}"]`)].map((el) => {
    // Le trait d'une case coupée tombe dans sa moitié qui attend.
    const r = el.getBoundingClientRect();
    const attend = el.querySelector(".moitie.attend");
    const a = attend ? attend.getBoundingClientRect() : r;
    return { el, r, x: a.left + a.width / 2 };
  });
  const couleur = (...bouts) => ["gris", "vert", "rouge", "orange"].find((c) => bouts.some((el) => el.classList.contains(c))) || "bleu";
  const traits = [];
  for (let i = 0; i < rangs.length - 1; i++) {
    const dessus = boites(rangs[i]), dessous = boites(rangs[i + 1]);
    const dedans = (x, b) => x >= b.r.left && x <= b.r.right;
    dessous.forEach((d) => {
      const haut = dessus.find((h) => dedans(d.x, h));
      const deja = dessus.some((h) => dedans(h.x, d));
      if (haut && !deja) traits.push({ c: couleur(haut.el, d.el), x: d.x, y1: haut.r.bottom, y2: d.r.top });
    });
    dessus.forEach((h) => {
      const bas = dessous.find((d) => dedans(h.x, d));
      if (bas) traits.push({ c: couleur(h.el, bas.el), x: h.x, y1: h.r.bottom, y2: bas.r.top });
    });
  }
  const ordre = { gris: 0, vert: 1, bleu: 2, orange: 3, rouge: 4 };
  svg.innerHTML = traits.sort((a, b) => ordre[a.c] - ordre[b.c]).map((t) =>
    `<path class="${t.c}" d="M${t.x - base.left},${t.y1 - base.top} V${t.y2 - base.top}"/>`).join("");
}

/* Ce qu'il faut relire après avoir déposé ou envoyé : l'état du mois affiché, l'état de chaque engagement, et ses
 * chiffres (un acte peut refaire une paie : le taux de PAS revenu avec la DPAE), lus dans la même lecture du mois.
 * Les chiffres ne s'attendent pas : appelée pendant un enregistrement, l'aperçu prend son tour après lui. */
async function rafraichirActions() {
  const mois = document.getElementById("mois").value;
  await dessinerActions(mois);
  await dessinerEtatsDesEngagements(mois);
  if (mois && toutEstEcrit()) lireLeMois(mois).then((lu) => calculerApercu(lectureDeLaPiece(lu, "apercu"))).catch((e) => dire(e, "erreur"));
}

/** L'ÉCOUTE DES RETOURS, JUSTE APRÈS UN DÉPÔT RÉEL, sans attendre la veille : tant que la route le dit (`apres` :
 *  attendre, relue dans `relire_ms`) ; l'écran se repeint dès que le dépôt est tranché. */
async function suivreDepot(quoi, flux, mois) {
  if (!flux) return;
  suiviRepris("suivre-depot");
  for (;;) {
    let r;
    try {
      r = await api(PORTES.suivre_depot, { quoi, flux, mois });
      suiviRepris("suivre-depot");
    } catch (e) { direLeRefusDuSuivi("suivre-depot", e); return; }
    const phrases = phrasesDuReleve(r.a_dire);
    if (r.fini) {
      dire([r.phrase, ...phrases].join(" "), r.couleur);
      await rafraichirActions();
      return;
    }
    if (phrases.length) dire(phrases.join(" "), "bleu");
    if (r.apres !== "attendre") return;
    await new Promise((ok) => setTimeout(ok, r.relire_ms));
  }
}

/** Ce que le relevé d'un suivi a à dire (`a_dire` du moteur) : ses incidents, puis ce qu'il reste à faire. */
function phrasesDuReleve(aDire) {
  return [...aDire.incidents, ...aDire.a_faire, ...aDire.conduites];
}

/** OÙ EN EST LE MOIS, sous lui, tel que `etat-du-mois` le rend : son dernier fait (`ou_en_est.dernier`, un encart dans
 *  le ton que la route lui donne), ce qui en part en fond (`envois` : en cours, parti, ou échoué et le geste qui le
 *  refait, chacun dans la couleur que la route lui donne ; ce qu'il avertit, une fois au bout), et la prochaine étape. */
function dessinerOuEnEst(e, mois) {
  const cible = document.getElementById("resultat");
  const o = e.ou_en_est;
  const envois = e.envois || [];
  if (!o.dernier && !o.prochaine && !envois.length) { cible.innerHTML = ""; return; }
  cible.innerHTML = `
    <div class="carte" style="margin-top:20px">
      <h2>${echapper(o.titre)}</h2>
      ${encart(o.dernier)}
      ${envois.map((x, i) => `<div class="encart ${ENCART_DE_COULEUR[x.couleur]}">${enPhrase(x.phrase)}${x.refaire
        ? ` <button class="lien" data-refaire-mois="${i}">${echapper(x.refaire.libelle)}</button>` : ""}${
        x.avertissements.map((a) => `<div>${enPhrase(a)}</div>`).join("")}</div>`).join("")}
      ${o.prochaine ? `<p><b>${echapper(o.prochaine)}</b></p>` : ""}
    </div>`;
  cible.querySelectorAll("[data-refaire-mois]").forEach((b) => {
    b.onclick = () => ouvrirGeste(envois[+b.dataset.refaireMois].refaire, mois);
  });
}

