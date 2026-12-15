/* « Un probleme, une idee ? », les captures, le filet. */
"use strict";

/* SIGNALER UN PROBLÈME. Le bouton de la page (`#signaler` : le bandeau d'une compagnie, le haut à droite de
 * l'accueil), sur tous ses écrans : la même boîte, celle du poste, que la route `signalements` rend (son titre, la case
 * du message, celle des captures, le geste qui l'envoie, et « Vos messages ») et que le dessinateur commun pose
 * (`poserLEcranRendu`). Ce que la page garde est le confort de la main : réduire la boîte dans une pastille le temps de
 * prendre l'écran qu'elle cachait, la capture de l'écran, et la relecture tant qu'un message part. */
let SIGNALEMENT_REDUIT = null;             // rouvre la boîte rangée dans sa pastille

/* L'écran où l'on était ; sans onglet (l'accueil), aucun : la case reste vide, et rien ne part pour elle. */
function ecranCourant() {
  const b = document.querySelector(".onglets button.actif");
  if (!b) return undefined;
  const nom = b.textContent.trim();
  const mois = document.getElementById("mois");
  return nom === "Engagements" && mois && mois.value ? `${nom} > ${mois.value}` : nom || undefined;
}

let SG_OUVERTURE = false;
async function boiteSignalement() {
  if (SIGNALEMENT_REDUIT) return SIGNALEMENT_REDUIT();
  // Déjà ouverte, ou en train de s'ouvrir. Fermée, elle reste dans le nid de la boîte sous le voile
  // caché : ce n'est pas « ouverte ».
  if (SG_OUVERTURE || (document.getElementById("sg-boite")
      && !document.getElementById("voile").classList.contains("cachee"))) return;
  const ou = ecranCourant();
  const charge = ou ? { ecran: ou } : {};
  SG_OUVERTURE = true;
  let r;
  try { r = await api(PORTES.signalements, charge); } catch (e) { dire(e.message, "erreur"); return; } finally { SG_OUVERTURE = false; }
  // L'outil de capture se charge dès l'ouverture, pas au clic.
  chargerHtml2canvas().catch((e) => dire(e.message, "erreur"));
  // La boîte déjà ouverte (une DPAE, un dépôt) attend dessous, et revient quand celle-ci se ferme ou se réduit.
  let dessous = mettreDeCote();
  const rendreDessous = () => { const d = dessous; dessous = null; if (d) d(); };
  ouvrirBoite(`<div id="sg-boite">
    <h3>${echapper(r.titre)}</h3>
    <div id="sg-ecran"></div>
    <div class="actions">
      <button class="secondaire" id="sg-fermer">${echapper(r.fermer)}</button>
      <button class="secondaire" id="sg-reduire">${echapper(r.reduire)}</button>
    </div></div>`);
  // Les éléments se tiennent par la boîte, pas par le document : réduite, elle est hors de la page, et ses gestes en
  // cours doivent la trouver. Ce qu'elle recouvrait figure sur la capture de l'écran, à sa place (`_dessous`).
  const boite = document.getElementById("sg-boite");
  boite._dessous = () => dessous && dessous.noeuds;
  const cible = boite.querySelector("#sg-ecran");
  const cases = () => cible.querySelector("[data-ecran-cases]");
  const premiere = () => { const t = cible.querySelector("textarea"); if (t) t.focus(); };
  // Chaque fois que l'écran se pose (l'ouverture, l'envoi) : le bouton du bandeau dit les réponses, et tant qu'un
  // message part, « Vos messages » se relit.
  cible.quandPose = (x) => {
    dessinerPastilleReponses(x);
    if (x.en_cours) suivreLesMessages(boite, cible, charge, Date.now());
  };
  const relire = async () => {
    try { poserLEcranRendu(cible, await api(PORTES.signalements, charge), relire); } catch (e) { dire(e.message, "erreur"); }
  };
  // VOS MESSAGES, et leurs réponses : l'écran les rend lues en se montrant (`en_se_montrant`) ; le bouton du bandeau
  // le dit ensuite.
  cible.quandVu = () => dessinerPastilleReponses();
  poserLEcranRendu(cible, r, relire);

  // RÉDUIRE : la boîte sort de la page, intacte, et une pastille la rappelle. Le bouton « Un problème, une idée ? » du
  // bandeau la rappelle aussi.
  const surCetteBoite = () => {
    FERMETURE_BOITE = rendreDessous;
    // Un clic à côté range la boîte quand une de ses cases dit quelque chose (lue dans les cases mêmes : réduite, la
    // boîte a quitté la page, et ce que l'écran retenait avec elle) ; sinon, il la ferme.
    const saisie = () => cases() && lesCasesLues(cases()).some(([, v]) => v != null && v !== "");
    CLIC_DEHORS = () => (saisie() ? boite.querySelector("#sg-reduire").click() : fermerBoite());
  };
  boite.querySelector("#sg-fermer").onclick = () => fermerBoite();
  boite.querySelector("#sg-reduire").onclick = () => {
    const pastille = document.createElement("button");
    pastille.type = "button";
    pastille.className = "sg-pastille";
    pastille.textContent = r.reprendre;
    SIGNALEMENT_REDUIT = () => {
      SIGNALEMENT_REDUIT = null;
      pastille.remove();
      dessous = mettreDeCote();
      ouvrirBoite("");
      document.getElementById("boite").appendChild(boite);
      surCetteBoite();
      premiere();
    };
    pastille.onclick = SIGNALEMENT_REDUIT;
    // Réduite, la saisie reste : la fermeture de la boîte ne l'oublie pas.
    boite.remove();
    fermerBoite();                          // rend la boîte de dessous, s'il y en a une
    document.body.appendChild(pastille);
  };
  surCetteBoite();
  premiere();
}
document.getElementById("signaler").onclick = boiteSignalement;
document.getElementById("signaler-voile").onclick = boiteSignalement;

/* LA CASE DES CAPTURES (`forme` « captures », dessinée par `CASES.captures`, js/avance.js) : les images collées
 * (Ctrl+V dans sa carte), choisies sur le poste, ou prises de l'écran. Ses limites et ses mots viennent de la route
 * (`captures`) ; le moteur les tient (son refus les redit). Une place « capture… » tient celle d'une image qui se
 * dessine encore ; le bouton qui enregistre attend qu'elle soit posée. */
function brancherLesCaptures(x) {
  const m = JSON.parse(x.dataset.captures);
  const captures = [];                      // { type, donnees (data URL) }
  const enCours = new Set();                // les captures d'écran qui se dessinent encore (promesses)
  x._captures = captures;
  // Le collage se prend dans la carte de la case : l'écran rendu la pose toujours dans une carte.
  const carte = x.closest(".carte");
  if (!carte) throw new Error("Défaut de la page : une case de captures hors d'une carte.");
  const vignettes = x.querySelector(".sg-vignettes"), ajout = x.querySelector(".sg-ajout");
  const signaler = (msg) => dire(msg, "erreur");
  const changer = () => x.dispatchEvent(new Event("change", { bubbles: true }));
  const dessiner = () => {
    vignettes.innerHTML = captures.map((c, i) => `
      <span class="sg-vignette"><img src="${c.donnees}" alt="Capture">
        <button type="button" class="sg-retirer" data-i="${i}" title="${echapper(m.retirer)}">×</button></span>`).join("")
      + `<span class="sg-vignette sg-en-cours">${echapper(m.en_capture)}</span>`.repeat(enCours.size);
    vignettes.querySelectorAll(".sg-retirer").forEach((b) => {
      b.onclick = () => { captures.splice(+b.dataset.i, 1); dessiner(); changer(); };
    });
    ajout.hidden = captures.length + enCours.size >= m.nombre;
    const enregistrer = carte.querySelector("[data-enregistrer]");
    if (enregistrer) enregistrer.disabled = enCours.size > 0;
  };
  /** Pose une image parmi les captures ; rend une promesse tenue quand elle y est, ou dit pourquoi elle n'y est pas
   *  (ce que le moteur refuserait à l'envoi, dans ses mots). */
  const poser = (fichier) => new Promise((fini) => {
    if (captures.length >= m.nombre) return fini(signaler(m.trop));
    if (!m.types.includes(fichier.type)) return fini(signaler(m.format));
    if (fichier.size > m.poids) return fini(signaler(m.taille));
    const lecteur = new FileReader();
    lecteur.onload = () => {
      if (captures.length >= m.nombre) return fini(signaler(m.trop));
      captures.push({ type: fichier.type, donnees: lecteur.result });
      dessiner();
      changer();
      fini();
    };
    lecteur.onerror = () => fini(signaler(m.ratee));
    lecteur.readAsDataURL(fichier);
  });
  const fichier = x.querySelector('input[type="file"]');
  fichier.onchange = () => {
    [...fichier.files].forEach(poser);
    fichier.value = "";
  };
  // Sur la carte de CETTE case : elle disparaît avec elle, l'écouteur aussi. Un presse-papiers peut annoncer une image
  // sans en donner le fichier (une page web copiée) : elle ne se colle pas.
  carte.addEventListener("paste", (e) => {
    const images = [...(e.clipboardData ? e.clipboardData.items : [])]
      .filter((i) => i.type.startsWith("image/"))
      .map((i) => i.getAsFile())
      .filter((f) => f);
    if (!images.length) return;
    e.preventDefault();
    images.forEach(poser);
  });
  // CAPTURER L'ÉCRAN, PAR LE LOGICIEL : la page telle qu'on la voyait, SANS la boîte où est la case, et avec la boîte
  // qu'elle recouvrait (une DPAE, un dépôt), dessinée par html2canvas (`photographierLaPage`) ; ce qui est hors de
  // PuppetPaie n'y est pas. La boîte reste à l'écran : tout se fait dans la copie de la page.
  x.querySelector("[data-capturer]").onclick = () => {
    if (captures.length + enCours.size >= m.nombre) return signaler(m.trop);
    const boite = x.closest("#boite > *");
    const tour = photographierLaPage(boite && boite._dessous ? boite._dessous() : null, m.poids)
      .then(poser, (e) => signaler(m.ratee + " " + e.message))
      .finally(() => { enCours.delete(tour); dessiner(); });
    enCours.add(tour);
    dessiner();
  };
}
/** html2canvas, chargé au premier usage seulement (servi par le moteur). */
let HTML2CANVAS = null;
function chargerHtml2canvas() {
  if (window.html2canvas) return Promise.resolve(window.html2canvas);
  if (!HTML2CANVAS) {
    HTML2CANVAS = new Promise((ok, ko) => {
      const sc = document.createElement("script");
      sc.src = "/html2canvas.min.js";
      sc.onload = () => ok(window.html2canvas);
      sc.onerror = () => { HTML2CANVAS = null; ko(new Error("outil de capture introuvable")); };
      document.head.appendChild(sc);
    });
  }
  return HTML2CANVAS;
}

/** La page telle qu'on la voit (la partie affichée), SANS la boîte du message, en JPEG sous `poids` octets. `dessous` : les
 *  nœuds de la boîte qu'elle recouvre (`mettreDeCote`), qui figurent sur la photo à sa place ; sans eux, le voile part.
 *  L'écran, lui, ne change pas : tout se fait dans la copie de la page que html2canvas dessine (`onclone`).
 *
 *  UN SEUL DESSIN : la page se dessine une fois, à l'échelle 1 ; une image trop lourde se réduit depuis ce dessin
 * , au lieu de redessiner la page. */
async function photographierLaPage(dessous, poids) {
  const h2c = await chargerHtml2canvas();
  await new Promise((ok) => requestAnimationFrame(() => requestAnimationFrame(ok)));
  const toile = await h2c(document.body, {
    scale: 1, logging: false, backgroundColor: "#ffffff",
    x: window.scrollX, y: window.scrollY,
    width: window.innerWidth, height: window.innerHeight,
    windowWidth: document.documentElement.clientWidth,
    ignoreElements: (el) => el.id === "signaler-voile"
      || (el.classList && el.classList.contains("sg-pastille")),
    onclone: (copie) => {
      const nid = copie.getElementById("boite");
      if (!nid) return;
      nid.innerHTML = "";
      if (dessous && dessous.length) dessous.forEach((n) => nid.appendChild(copieAvecSaisie(n, copie)));
      else copie.getElementById("voile").classList.add("cachee");
    },
  });
  const essais = [[1, 0.85], [1, 0.6], [0.75, 0.6], [0.5, 0.6]];
  for (const [echelle, qualite] of essais) {
    let t = toile;
    if (echelle !== 1) {
      t = document.createElement("canvas");
      t.width = Math.round(toile.width * echelle);
      t.height = Math.round(toile.height * echelle);
      t.getContext("2d").drawImage(toile, 0, 0, t.width, t.height);
    }
    const blob = await new Promise((ok) => t.toBlob(ok, "image/jpeg", qualite));
    if (blob && blob.size <= poids) {
      const quand = new Date().toTimeString().slice(0, 8).replace(/:/g, "");
      return new File([blob], `ecran-${quand}.jpg`, { type: "image/jpeg" });
    }
  }
  throw new Error("image trop lourde");
}

/** `noeud` copié dans le document `doc`, avec ce qu'on y a tapé ou coché : une copie de nœud reprend les attributs,
 *  pas la valeur courante d'un champ (une case cochée à la main, un texte tapé). */
function copieAvecSaisie(noeud, doc) {
  const copie = doc.importNode(noeud, true);
  if (noeud.nodeType !== 1) return copie;
  const champs = (n) => [n, ...n.querySelectorAll("input, textarea, select")].filter((c) => /^(INPUT|TEXTAREA|SELECT)$/.test(c.tagName));
  const de = champs(noeud), vers = champs(copie);
  de.forEach((c, i) => {
    const v = vers[i];
    if (!v) return;
    if (c.type === "checkbox" || c.type === "radio") v.checked = c.checked;
    else v.value = c.value;
  });
  return copie;
}

/** Tant qu'un message part et que la boîte est ouverte (ou réduite), « Vos messages » se relit, toutes les trois
 *  secondes, deux minutes au plus ; ce qu'on y tape reste. */
function suivreLesMessages(boite, cible, charge, depuis) {
  // Une seule relecture à la fois : l'écran qui se pose de nouveau ne double pas la précédente.
  clearTimeout(boite._suivi);
  boite._suivi = setTimeout(async () => {
    if (!boite.isConnected && !SIGNALEMENT_REDUIT) return;
    if (Date.now() - depuis > 2 * 60 * 1000) return;
    let x;
    try { x = await api(PORTES.signalements, charge); } catch (e) { dire(e.message, "erreur"); return; }
    // Seul « Vos messages » change : la saisie, le merci et le reste de l'écran restent tels quels.
    const neuf = document.createElement("div");
    poserLEcranRendu(neuf, { fil: x.fil }, () => {});
    const avant = cible.querySelector(".fil"), apres = neuf.querySelector(".fil");
    if (avant && apres) avant.replaceWith(apres);
    else if (avant) avant.remove();
    else if (apres) {
      // Pas de fil avant le premier message : il se pose où l'écran le dessine (`dessinerLeFil`), sous le bouton qui envoie.
      const actions = cible.querySelector("[data-enregistrer]")?.closest(".actions");
      if (actions) actions.after(apres);
      else (cible.querySelector(".carte") || cible).append(apres);
    }
    dessinerPastilleReponses(x);
    if (x.en_cours) suivreLesMessages(boite, cible, charge, depuis);
  }, 3000);
}

/** Le titre du bouton du bandeau, et les réponses non lues. `lus` : les signalements déjà lus (l'ouverture d'un coup,
 *  js/demarrage.js ; la boîte qui se pose), sinon on les demande. */
async function dessinerPastilleReponses(lus) {
  let s;
  try { s = lus || await api(PORTES.signalements); } catch (e) { dire(e.message, "erreur"); return; }
  const bouton = document.getElementById("signaler");
  if (s.survol) bouton.title = s.survol;
  bouton.innerHTML = echapper(s.titre)
    + (s.reponses_dit ? ` <span class="sg-nouvelles">· ${echapper(s.reponses_dit)}</span>` : "");
}
