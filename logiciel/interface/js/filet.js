/* « Un probleme, une idee ? », les captures, le filet. */
"use strict";

/* SIGNALER UN PROBLÈME. Le bouton de la page (`#signaler` : le bandeau d'une compagnie, le haut à droite de
 * l'accueil), sur tous ses écrans : la même boîte, celle du poste.
 *
 * PAS SEULEMENT UN PROBLÈME : on peut aussi
 * émettre une envie, une idée : le bouton s'appelle « Un problème, une
 * idée ? ».
 *
 * L'UTILISATEUR ÉCRIT, JOINT SES CAPTURES ET ENVOIE :
 * les gens veulent que l'on règle leur problème. Cinq captures au plus,
 * collées ou choisies. « Réduire » range la boîte dans une pastille, le temps
 * de prendre une capture de l'écran qu'elle cachait, sans rien perdre.
 * « Voir ce qui part » reste là pour qui veut regarder, mais n'est plus une
 * étape : l'aperçu est le corps exact de l'envoi
 *, la page ne décide de rien. */
let SIGNALEMENT_REDUIT = null;             // rouvre la boîte rangée dans sa pastille
/* Ce que la boîte dit, tel que le moteur le rend (`ecran` de `signalements`), retenu à chaque lecture des messages :
 * ses mots, et les limites du message (le texte, le nombre, le poids et le type des captures). */
let ECRAN_MESSAGE = null;
function retenirSignalements(r) {
  ECRAN_MESSAGE = r.ecran;
  return r;
}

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
  // Ce que la boîte dit, et vos messages : la route d'abord.
  SG_OUVERTURE = true;
  let lus;
  try { lus = retenirSignalements(await api("signalements")); } catch (e) { dire(e.message, "erreur"); return; } finally { SG_OUVERTURE = false; }
  const m = ECRAN_MESSAGE;
  const ecran = ecranCourant();
  const captures = [];                      // { type, donnees (data URL), octets }
  const enCours = new Set();                // les captures d'écran qui se dessinent encore (promesses)
  // L'outil de capture se charge dès l'ouverture, pas au clic.
  chargerHtml2canvas().catch((e) => dire(e.message, "erreur"));
  // La boîte déjà ouverte (une DPAE, un dépôt) attend dessous, et revient
  // quand celle-ci se ferme ou se réduit.
  let dessous = mettreDeCote();
  const rendreDessous = () => { const d = dessous; dessous = null; if (d) d(); };
  ouvrirBoite(`<div id="sg-boite">
    <h3>${echapper(m.titre)}</h3>
    <label class="champ-boite"><span>${echapper(m.question)}</span>
      <textarea id="sg-texte" rows="6" maxlength="${m.texte_max}"></textarea></label>
    <div class="sg-vignettes" id="sg-vignettes"></div>
    <p class="discret" id="sg-ajout"><span>${echapper(m.captures)}</span>
      <label class="lien">choisir des images<input type="file" id="sg-fichier"
      accept="${echapper(m.types.join(","))}" multiple hidden></label>
      <button type="button" class="lien" id="sg-capturer">capturer l'écran</button></p>
    ${m.ce_qui_part ? `<p class="note">${echapper(m.ce_qui_part)}</p>` : ""}
    <p class="encart erreur" id="sg-erreur" hidden></p>
    <p id="sg-resultat" hidden></p>
    <div class="actions">
      <button type="button" class="lien sg-voir" id="sg-voir">voir ce qui part</button>
      <button class="secondaire" id="sg-fermer">Fermer</button>
      <button class="secondaire" id="sg-reduire">Réduire</button>
      <button class="primaire" id="sg-envoyer">Envoyer</button>
    </div>
    <pre class="d-pre" id="sg-pre" hidden></pre>
    <div id="sg-messages">${vosMessages(lus.signalements)}</div>
    <details class="avance-auto" hidden><summary>Avancé</summary>
      <div id="sg-avance" data-auto="Un problème, une idée ?"></div></details></div>`);
  // Les éléments se tiennent par la boîte, pas par le document : réduite,
  // elle est hors de la page, et ses gestes en cours doivent la trouver.
  const boite = document.getElementById("sg-boite");
  dessinerAvance(boite.querySelector("#sg-avance"));
  const $ = (id) => boite.querySelector("#" + id);
  const texte = $("sg-texte"), envoyer = $("sg-envoyer");
  const montrerErreur = (m) => { $("sg-erreur").textContent = m; $("sg-erreur").hidden = !m; };
  const charge = () => ({ texte: texte.value, ecran,
    captures: captures.map((c) => ({ type: c.type, donnees: c.donnees })) });
  const changement = () => { $("sg-pre").hidden = true; };   // l'aperçu montré n'est plus le bon

  const dessinerVignettes = () => {
    $("sg-vignettes").innerHTML = captures.map((c, i) => `
      <span class="sg-vignette"><img src="${c.donnees}" alt="Capture">
        <button type="button" class="sg-retirer" data-i="${i}" title="${echapper(m.retirer)}">×</button></span>`).join("")
      + `<span class="sg-vignette sg-en-cours">${echapper(m.en_capture)}</span>`.repeat(enCours.size);
    $("sg-vignettes").querySelectorAll(".sg-retirer").forEach((b) => {
      b.onclick = () => { captures.splice(+b.dataset.i, 1); dessinerVignettes(); };
    });
    $("sg-ajout").hidden = captures.length + enCours.size >= m.captures_max;
    changement();
  };
  /** Pose une image parmi les captures ; rend une promesse tenue quand elle y est (ou refusée). */
  const poser = (fichier) => new Promise((fini) => {
    montrerErreur("");
    if (captures.length >= m.captures_max) return fini(montrerErreur(m.trop));
    if (!m.types.includes(fichier.type)) return fini(montrerErreur(m.format));
    if (fichier.size > m.capture_max) return fini(montrerErreur(m.taille));
    const lecteur = new FileReader();
    lecteur.onload = () => {
      if (captures.length >= m.captures_max) return fini(montrerErreur(m.trop));
      captures.push({ type: fichier.type, donnees: lecteur.result, octets: fichier.size });
      dessinerVignettes();
      fini();
    };
    lecteur.onerror = () => fini();
    lecteur.readAsDataURL(fichier);
  });
  $("sg-fichier").onchange = () => {
    [...$("sg-fichier").files].forEach(poser);
    $("sg-fichier").value = "";
  };
  // Sur le contenu de CETTE boite : il disparait avec elle, l'ecouteur aussi.
  boite.addEventListener("paste", (e) => {
    // Un presse-papiers peut annoncer une image sans en donner le fichier (une page web copiée) : elle ne se colle pas.
    const images = [...(e.clipboardData ? e.clipboardData.items : [])]
      .filter((i) => i.type.startsWith("image/"))
      .map((i) => i.getAsFile())
      .filter((f) => f);
    if (!images.length) return;
    e.preventDefault();
    images.forEach(poser);
  });
  texte.addEventListener("input", changement);

  // VOS MESSAGES, et leurs réponses : ouvrir la boîte rend lues celles que la route dit non lues.
  if (lus.non_lues) {
    api("signalements-lus").then(() => dessinerPastilleReponses(), (e) => montrerErreur(e.message));
  }

  // RÉDUIRE : la boîte sort de la page, intacte, et une pastille la rappelle.
  // Le bouton « Un problème, une idée ? » du bandeau la rappelle aussi.
  const surCetteBoite = () => {
    FERMETURE_BOITE = rendreDessous;
    // Un clic à côté range la boîte ; une fois le message parti, il la ferme.
    // Rien d'écrit ni de capturé : rien à garder, il la ferme aussi
    // Rien de modifié : on laisse partir.
    const vide = () => !texte.value.trim() && !captures.length;
    CLIC_DEHORS = () => ($("sg-reduire").hidden || vide() ? fermerBoite() : $("sg-reduire").click());
  };
  $("sg-fermer").onclick = () => fermerBoite();

  // CAPTURER L'ÉCRAN, PAR LE LOGICIEL : un bouton,
  // capturer l'écran actuel, une espèce d'imprime-écran. La photo est la
  // page SANS cette boîte -- et avec la fenêtre qu'elle recouvrait (une DPAE,
  // un dépôt) --, celle de la PAGE, dessinée par html2canvas : ce qui est hors
  // de PuppetPaie (une autre fenêtre, le bureau) n'y est pas.
  //
  // LA BOÎTE RESTE À L'ÉCRAN : capturer l'écran est
  // instantané, en arrière-plan discret. C'est dans la COPIE de la page
  // que html2canvas dessine qu'on retire la boîte et qu'on remet la fenêtre d'en dessous
  // (`photographierLaPage`). Une place « capture… » tient celle de l'image
  // pendant le dessin ; Envoyer attend qu'elle soit posée. L'image est
  // la page telle qu'on la voyait, en JPEG sous 1,5 Mo.
  $("sg-capturer").onclick = () => {
    montrerErreur("");
    if (captures.length + enCours.size >= m.captures_max) return montrerErreur(m.trop);
    // La place « capture… » d'abord : elle se peint avant que la copie de la page ne prenne la main.
    const tour = photographierLaPage(dessous && dessous.noeuds)
      .then(poser, (e) => montrerErreur(ECRAN_MESSAGE.ratee + " " + e.message))
      .finally(() => { enCours.delete(tour); dessinerVignettes(); });
    enCours.add(tour);
    dessinerVignettes();
  };
  $("sg-reduire").onclick = () => {
    const pastille = document.createElement("button");
    pastille.type = "button";
    pastille.className = "sg-pastille";
    pastille.textContent = m.reduite;
    SIGNALEMENT_REDUIT = () => {
      SIGNALEMENT_REDUIT = null;
      pastille.remove();
      dessous = mettreDeCote();
      ouvrirBoite("");
      document.getElementById("boite").appendChild(boite);
      surCetteBoite();
      texte.focus();
    };
    pastille.onclick = SIGNALEMENT_REDUIT;
    boite.remove();
    fermerBoite();                          // rend la boîte de dessous, s'il y en a une
    document.body.appendChild(pastille);
  };
  surCetteBoite();

  $("sg-voir").onclick = async () => {
    if (!$("sg-pre").hidden) { $("sg-pre").hidden = true; return; }
    montrerErreur("");
    try {
      await Promise.all([...enCours]);      // une capture qui se dessine encore part avec le reste
      const a = await api("signalement-apercu", charge());
      $("sg-pre").textContent = JSON.stringify(a.corps, null, 2);
      $("sg-pre").hidden = false;
    } catch (e) { montrerErreur(e.message); }
  };
  // ENVOYER REND LA MAIN TOUT DE SUITE : le moteur
  // enregistre le message sur l'ordinateur et le fait partir en fond ; ce qui
  // ne part pas tout de suite, la veille le renvoie. La page ne fait que
  // montrer où il en est, dans « Vos messages ».
  envoyer.onclick = async () => {
    montrerErreur("");
    const rendre = occupe(envoyer, m.envoi);
    try {
      await Promise.all([...enCours]);      // une capture qui se dessine encore part avec le reste
      const r = retenirSignalements(await api("signalement-envoyer", charge()));
      $("sg-pre").hidden = true;
      $("sg-resultat").hidden = false;
      // D'ABORD MERCI, puis où en est l'envoi, dit par le moteur (« envoi en cours » puis
      // « message envoyé »). La réponse revient dans « Vos messages ».
      SG_ENVOI = { id: r.id, deja: !!r.deja };
      $("sg-resultat").innerHTML = departDuMessage(r.signalements.find((s) => s.id === r.id));
      $("sg-messages").innerHTML = vosMessages(r.signalements);
      // PARTI, IL EST DANS « VOS MESSAGES » : la case se vide pour un message neuf, et le merci s'efface dès qu'on écrit.
      rendre();
      texte.value = "";
      captures.length = 0;
      dessinerVignettes();
      texte.addEventListener("input", () => { $("sg-resultat").hidden = true; }, { once: true });
      texte.focus();
      suivreLesMessages(boite, Date.now());
    } catch (e) { rendre(); montrerErreur(e.message); }
  };
  texte.focus();
}
document.getElementById("signaler").onclick = boiteSignalement;
document.getElementById("signaler-voile").onclick = boiteSignalement;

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

/** La page telle qu'on la voit (la partie affichée), SANS la boîte du message, en JPEG sous 1,5 Mo. `dessous` : les
 *  nœuds de la boîte qu'elle recouvre (`mettreDeCote`), qui figurent sur la photo à sa place ; sans eux, le voile part.
 *  L'écran, lui, ne change pas : tout se fait dans la copie de la page que html2canvas dessine (`onclone`).
 *
 *  UN SEUL DESSIN : la page se dessine une fois, à l'échelle 1 ; une image trop lourde se réduit depuis ce dessin
 * , au lieu de redessiner la page. */
async function photographierLaPage(dessous) {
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
    if (blob && blob.size <= ECRAN_MESSAGE.capture_max) {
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

/* LES RÉPONSES DE L'ÉDITEUR : chaque message a le droit à une
 * réponse. Le moteur les relève à chaque veille (`relever_reponses`) ; une
 * réponse non lue se voit sur le bouton du bandeau, et se lit dans la boîte. */
function vosMessages(liste) {
  if (!liste.length) return "";
  return `<h4 class="sg-titre-messages">${echapper(ECRAN_MESSAGE.vos_messages)}</h4><ul class="sg-messages">${liste.map((s) => `
    <li${s.nouvelle_reponse ? ' class="nouveau"' : ""}><span class="discret">${echapper(s.quand_dit)} ·</span>
      <b class="discret">${echapper(s.de)}</b> ${echapper(s.texte)}
      ${s.reponse ? `<p class="sg-reponse">${echapper(s.reponse)}</p>` : etatDuMessage(s)}</li>`).join("")}</ul>`;
}

/** CE QUE DIT LA BOÎTE DU MESSAGE QU'ON VIENT D'ENVOYER, d'après son état dans le moteur : en cours, envoyé, ou pas
 *  encore parti (et pourquoi). Un message déjà enregistré (un second clic) le dit : il ne part qu'une fois. */
let SG_ENVOI = null;
function departDuMessage(s) {
  const m = ECRAN_MESSAGE;
  const deja = SG_ENVOI && SG_ENVOI.deja ? ` <span class="discret">${echapper(m.deja)}</span>` : "";
  // Où en est son départ, et son merci : le moteur les dit (`depart`, `merci`, `pas_parti`) ; tant qu'il ne l'a pas lu,
  // l'envoi est en cours.
  if (!s) return `<b>${echapper(m.merci)}</b> <span class="sg-envoi">${echapper(m.envoi)}</span>${deja}`;
  return `<b>${echapper(s.merci)}</b> ${pastilleDeLEtat(s.depart)}${s.pas_parti ? ` — ${echapper(s.pas_parti)}` : ""}${deja}`;
}

/** Où en est un message (l'état vient du moteur, `problemes::signalements`). */
function etatDuMessage(s) {
  return ` ${pastilleDeLEtat(s.pastille)}${s.raison ? ` <span class="discret">— ${echapper(s.raison)}</span>` : ""}`;
}

/** Tant qu'un message est en cours d'envoi et la boîte ouverte, la liste se
 *  relit (toutes les trois secondes, deux minutes au plus). */
function suivreLesMessages(boite, depuis) {
  setTimeout(async () => {
    if (!boite.isConnected && !SIGNALEMENT_REDUIT) return;
    if (Date.now() - depuis > 2 * 60 * 1000) return;
    let l;
    try { l = retenirSignalements(await api("signalements")).signalements; } catch (e) { dire(e.message, "erreur"); return; }
    const nid = boite.querySelector("#sg-messages");
    if (nid) nid.innerHTML = vosMessages(l);
    const res = boite.querySelector("#sg-resultat");
    if (res && SG_ENVOI) res.innerHTML = departDuMessage(l.find((s) => s.id === SG_ENVOI.id));
    if (l.some((s) => s.etat === "en-cours")) suivreLesMessages(boite, depuis);
  }, 3000);
}

/** La pastille des réponses. `lus` : les signalements déjà lus (l'ouverture d'un coup, js/demarrage.js), sinon on
 *  les demande. */
async function dessinerPastilleReponses(lus) {
  let s;
  try { s = retenirSignalements(lus || await api("signalements")); } catch (e) { dire(e.message, "erreur"); return; }
  document.getElementById("signaler").innerHTML = echapper(ECRAN_MESSAGE.titre)
    + (s.reponses_dit ? ` <span class="sg-nouvelles">· ${echapper(s.reponses_dit)}</span>` : "");
}
