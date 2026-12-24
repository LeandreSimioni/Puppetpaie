// LA PAGE DE LA DÉMO : elle vérifie que le navigateur peut, installe le relais (relais.js), garde vivant le worker du
// moteur (moteur.js), montre l'avancement en mots simples, puis tient la page du logiciel dans un cadre plein écran.
// Elle ne garde rien : ni IndexedDB, ni localStorage, ni cache.
"use strict";

const $ = (id) => document.getElementById(id);

let worker = null;
let enMarche = false;
let remplacee = false;

// L'ANIMATION DE L'ACCUEIL, posée dans la page (le fichier lui-même, pour que la page en tienne les animations CSS) :
// elle se joue pour de vrai, à sa vitesse, une fois, une demi-seconde après le début du téléchargement, et reste sur sa
// dernière image (le titre) jusqu'à ce que le logiciel paraisse. Seule la barre dit l'avancement (Léandre, 05/12/2026 :
// « c'est une vraie animation, pas un truc saccadé », « ça peut rester comme ça 3 secondes »).
const ATTENTE_DE_L_ANIMATION = 500; // ms
let animationLancee = false;

function poserLaScene() {
  $("scene").getAnimations({ subtree: true }).forEach((a) => {
    a.currentTime = 0;
    if (animationLancee) a.play();
    else a.pause();
  });
}

function lancerLaScene() {
  animationLancee = true;
  poserLaScene();
}

function avancer(part) {
  const p = Math.min(1, part);
  const barre = $("barre");
  barre.classList.remove("sans-total");
  barre.firstElementChild.style.width = (100 * p).toFixed(1) + "%";
  barre.setAttribute("aria-valuenow", Math.round(100 * p));
}

fetch("/logo-anime.svg?v=20261126")
  .then((r) => (r.ok ? r.text() : Promise.reject(new Error("HTTP " + r.status))))
  .then((svg) => {
    $("scene").innerHTML = svg;
    poserLaScene();
  })
  .catch((e) => console.error("L'animation de la démo ne se charge pas :", e));

function etape(nom) {
  // Après le téléchargement, la préparation et l'ouverture : tout est reçu.
  if (nom !== "telecharger") avancer(1);
  performance.mark("demo:" + nom);
}

function impossible(phrase) {
  $("etapes").hidden = true;
  $("impossible-phrase").textContent = phrase;
  $("impossible").hidden = false;
}

function arret(phrase) {
  enMarche = false;
  fermerLaMontre();
  document.querySelectorAll("iframe.logiciel").forEach((c) => c.remove());
  if (worker) worker.terminate();
  worker = null;
  $("arret-phrase").textContent = phrase;
  $("arret").hidden = false;
  $("relancer").focus();
}

// CE QUE LE LOGICIEL « OUVRE » (un PDF, un fichier, un dossier) : sur un poste, un programme du poste le montre ; ici,
// le moteur le passe à la page (moteur.js, `montrer`), qui le montre par-dessus le logiciel. Un PDF s'affiche ; tout
// fichier s'ouvre dans un autre onglet ou se télécharge ; un dossier liste ce qu'il contient.
const TYPES = { pdf: "application/pdf", txt: "text/plain;charset=utf-8", csv: "text/csv;charset=utf-8", json: "application/json", xml: "text/xml", html: "text/html;charset=utf-8", png: "image/png", jpg: "image/jpeg", svg: "image/svg+xml" };
let adresseMontree = null;
let dossierOuvert = null;

// UN PDF SE DESSINE ICI, page après page, par le pdf.js de la page des droits (`/droits/ocr/`) : le lecteur du navigateur
// ne s'ouvre dans la page d'aucun téléphone. `zone` : où il se pose ; vidée ou retirée entre-temps, le dessin s'arrête.
const PDF_JS = "/droits/ocr/pdf.min.js";
let pdfJs = null;

function chargerPdfJs() {
  pdfJs = pdfJs || new Promise((ok, non) => {
    const s = document.createElement("script");
    s.src = PDF_JS;
    s.onload = () => {
      pdfjsLib.GlobalWorkerOptions.workerSrc = "/droits/ocr/pdf.worker.min.js";
      ok(pdfjsLib);
    };
    s.onerror = () => { pdfJs = null; non(new Error(PDF_JS)); };
    document.head.append(s);
  });
  return pdfJs;
}

async function dessinerLePdf(octets, zone) {
  const pages = zone.ownerDocument.createElement("div");
  zone.append(pages);
  try {
    const lecteur = await chargerPdfJs();
    // Une copie : pdf.js passe les octets à son travailleur, et le lien « Télécharger » garde les siens.
    const pdf = await lecteur.getDocument({ data: new Uint8Array(octets.slice(0)), isEvalSupported: false }).promise;
    for (let n = 1; n <= pdf.numPages && pages.isConnected; n++) {
      const page = await pdf.getPage(n);
      const largeur = Math.min(pages.clientWidth, 900);
      // Deux points par point de l'écran au moins : un bulletin se lit encore quand on l'agrandit du doigt.
      const vue = page.getViewport({ scale: (largeur * Math.max(2, window.devicePixelRatio)) / page.getViewport({ scale: 1 }).width });
      const toile = zone.ownerDocument.createElement("canvas");
      toile.width = Math.round(vue.width);
      toile.height = Math.round(vue.height);
      toile.style.cssText = `display:block;width:${largeur}px;margin:0 auto 8px`;
      pages.append(toile);
      await page.render({ canvasContext: toile.getContext("2d"), viewport: vue }).promise;
    }
    pdf.destroy();
  } catch (e) {
    console.error("le PDF ne se dessine pas :", e);
    if (!pages.isConnected) return;
    const p = zone.ownerDocument.createElement("p");
    p.textContent = "Ce PDF ne s'affiche pas ici : ouvrez-le dans un autre onglet, ou téléchargez-le.";
    pages.replaceChildren(p);
  }
}

function fermerLaMontre() {
  $("montre").hidden = true;
  $("montre-corps").replaceChildren();
  $("montre-liens").replaceChildren();
  if (adresseMontree) URL.revokeObjectURL(adresseMontree);
  adresseMontree = null;
  const cadre = $("cadre");
  if (cadre) cadre.focus();
}

function quitterLaMontre() {
  dossierOuvert = null;
  fermerLaMontre();
}

function montrer(m) {
  const dejaMontre = !$("montre").hidden;
  fermerLaMontre();
  const nom = m.chemin.split("/").pop();
  $("montre-nom").textContent = nom;
  const corps = $("montre-corps");
  if (m.noms) {
    if (!m.noms.length) {
      const p = document.createElement("p");
      p.textContent = "Ce dossier est vide.";
      corps.append(p);
    }
    const ul = document.createElement("ul");
    const ligne = (texte, chemin) => {
      const b = document.createElement("button");
      b.type = "button";
      b.textContent = texte;
      b.addEventListener("click", () => worker.postMessage({ quoi: "montrer", chemin }));
      const li = document.createElement("li");
      li.append(b);
      ul.append(li);
    };
    // Dans un dossier du dossier ouvert par le logiciel, on remonte ; pas plus haut que lui.
    if (dossierOuvert !== null && m.chemin !== dossierOuvert && m.chemin.startsWith(dossierOuvert + "/")) {
      ligne("‹ " + m.chemin.split("/").slice(-2)[0], m.chemin.split("/").slice(0, -1).join("/"));
    } else {
      dossierOuvert = m.chemin;
    }
    for (const x of m.noms) ligne(x.nom + (x.dossier ? "/" : ""), m.chemin + "/" + x.nom);
    corps.append(ul);
  } else {
    const ext = nom.includes(".") ? nom.split(".").pop().toLowerCase() : "";
    // Un type que le navigateur n'exécute pas : une page HTML écrite par le logiciel se lit en texte.
    const type = ext === "html" ? "text/plain;charset=utf-8" : TYPES[ext] || "application/octet-stream";
    adresseMontree = URL.createObjectURL(new Blob([m.octets], { type }));
    const lien = (texte, pose) => {
      const a = document.createElement("a");
      a.href = adresseMontree;
      a.textContent = texte;
      pose(a);
      $("montre-liens").append(a);
    };
    lien("Ouvrir dans un autre onglet", (a) => { a.target = "_blank"; a.rel = "noopener"; });
    lien("Télécharger", (a) => { a.download = nom; });
    if (ext === "pdf") {
      dessinerLePdf(m.octets, corps);
    } else {
      const p = document.createElement("p");
      p.textContent = "Ce fichier ne s'affiche pas ici : ouvrez-le dans un autre onglet, ou téléchargez-le.";
      corps.append(p);
    }
  }
  if (!dejaMontre) unPasDePlus();
  $("montre").hidden = false;
  $("montre-fermer").focus();
}

// LE « PRÉCÉDENT » DU NAVIGATEUR RECULE DANS LE LOGICIEL, comme son « ‹ » (`reculer`, js/boites.js), et ne ramène pas
// d'un coup à puppetpaie.fr (Léandre, 24/12/2026). Chaque pas en avant du logiciel (une boîte, une page, une compagnie, un
// fichier montré) pose une entrée dans l'historique du navigateur ; « précédent » en reprend une et fait un pas en arrière :
// le fichier montré, puis le logiciel, puis l'accueil des compagnies. De là, il quitte la démo.
let pas = 0;
function unPasDePlus() {
  pas += 1;
  history.pushState({ pas }, "");
}

async function reculer() {
  if (!$("montre").hidden) { quitterLaMontre(); return true; }
  const page = $("cadre") && $("cadre").contentWindow;
  return !!page && !!page.reculer && page.reculer();
}

window.addEventListener("popstate", async (e) => {
  const ou = (e.state && e.state.pas) || 0;
  const enArriere = ou < pas;
  pas = ou;
  // « Suivant » ne rejoue rien.
  if (enArriere && enMarche && !(await reculer())) history.go(-(ou + 1));
});

// UN PORT NEUF ENTRE LE RELAIS ET LE MOTEUR : un bout au worker, l'autre au service worker.
function confierUnPort(versLeRelais) {
  const c = new MessageChannel();
  worker.postMessage({ quoi: "port" }, [c.port1]);
  versLeRelais.postMessage({ quoi: "port" }, [c.port2]);
}

// LA PAGE DU LOGICIEL, dans un cadre plein écran. UN ÉCRAN, PUIS L'AUTRE, SANS RIEN DE BLANC ENTRE LES DEUX (Léandre,
// 23/12/2026 : « j'aurais bien aimé que ça soit un écran, après l'autre écran. Pas de flash ») : chaque page se charge dans
// un cadre neuf, transparent, par-dessus l'écran d'avant (l'animation, l'accueil des compagnies, une compagnie), qui reste
// tel quel ; elle paraît quand elle se dit peinte (`direPeinte`, moteur/src/interface/mod.rs), et le cadre d'avant s'en va.
// Quand le logiciel passe à une autre page (`rouvrirLaPage`), c'est donc un cadre neuf qui la prend.
function ouvrirLeCadre() {
  // Un cadre qui n'a pas encore paru ne paraîtra pas : celui-ci le remplace.
  document.querySelectorAll("iframe.logiciel:not(#cadre)").forEach((c) => c.remove());
  const avant = $("cadre");
  if (avant) avant.inert = true;
  const cadre = document.createElement("iframe");
  cadre.className = "logiciel";
  cadre.title = "PuppetPaie (démo)";
  cadre.src = "/";
  cadre.addEventListener("load", () => {
    const page = cadre.contentWindow;
    // Le cadre n'est le logiciel que si le relais l'a servi ; sinon (le navigateur a passé le relais, par exemple à
    // un rechargement forcé), c'est une autre page du site : on ne la montre pas.
    let tenu = false;
    try {
      tenu = !!page.navigator.serviceWorker.controller;
    } catch (e) {
      tenu = false;
    }
    if (!tenu) {
      cadre.remove();
      if (avant) avant.remove();
      $("accueil").hidden = false;
      impossible("La démo ne s'est pas mise en place dans cette page. Rechargez la page, sans forcer le rechargement.");
      return;
    }
    // Une page se remplace une fois : l'écran d'avant, encore là le temps que la suivante se peigne, peut le redemander.
    let quittee = false;
    page.rouvrirLaPage = () => {
      if (quittee) return;
      quittee = true;
      ouvrirLeCadre();
    };
    page.unPasDePlus = unPasDePlus;
    // La pièce jointe d'un courriel simulé (js/fictives.js) se dessine comme les autres PDF.
    page.dessinerUnPdf = async (adresse, zone) => dessinerLePdf(await (await page.fetch(adresse)).arrayBuffer(), zone);
    // Une réponse qui n'est pas une page du logiciel (un refus en texte) ne se dira pas peinte : elle paraît telle quelle.
    if (!page.direPeinte || page.document.documentElement.dataset.peinte) faireParaitre(cadre, avant);
    else page.addEventListener("page-peinte", () => faireParaitre(cadre, avant), { once: true });
  });
  document.body.appendChild(cadre);
}

// Le cadre `cadre`, peint, paraît. À la place d'un autre (`avant`), d'un coup : deux écrans pleins de texte ne se mêlent
// pas. Le premier, en fondu par-dessus l'animation, qui se retire ensuite.
function faireParaitre(cadre, avant) {
  if (!cadre.isConnected || cadre.id === "cadre") return;
  if (avant) avant.remove();
  // Une compagnie qui s'ouvre est un pas de plus ; revenir à l'accueil n'en est pas un.
  if (avant && cadre.contentWindow.document.getElementById("fenetre-accueil")) unPasDePlus();
  cadre.id = "cadre";
  if (!avant) cadre.classList.add("premier");
  cadre.classList.add("paru");
  const fondu = cadre.getAnimations().map((a) => a.finished);
  cadre.focus();
  if (avant) return;
  performance.mark("demo:affiche");
  etape("fin");
  Promise.allSettled(fondu).then(() => { if (cadre.isConnected) $("accueil").hidden = true; });
}

function lancerLeMoteur() {
  $("arret").hidden = true;
  $("accueil").hidden = false;
  $("etapes").hidden = false;
  avancer(0);
  etape("telecharger");
  animationLancee = false;
  poserLaScene();
  setTimeout(lancerLaScene, ATTENTE_DE_L_ANIMATION);
  worker = new Worker("moteur.js", { type: "module" });
  worker.onerror = (e) => {
    console.error("Le worker du moteur :", e.message);
    arret(enMarche ? "Le logiciel s'est arrêté sur une erreur. C'est un défaut du logiciel, pas une erreur de votre part." : "La démo n'a pas pu démarrer : le logiciel ne s'est pas chargé.");
  };
  worker.onmessage = (e) => {
    const m = e.data;
    if (m.quoi === "avance") {
      if (m.total) {
        avancer(m.recus / m.total);
      } else {
        // Sans total connu, la barre va et vient.
        $("barre").classList.add("sans-total");
      }
    } else if (m.quoi === "etape") {
      etape(m.etape);
    } else if (m.quoi === "pret") {
      enMarche = true;
      // Le relais du moment : il a pu être remplacé depuis l'ouverture de la page.
      navigator.serviceWorker.ready.then((r) => { if (enMarche) confierUnPort(r.active); });
    } else if (m.quoi === "montrer") {
      montrer(m);
    } else if (m.quoi === "refus") {
      arret("Le logiciel refuse de démarrer : " + m.phrase);
    } else if (m.quoi === "echec") {
      arret("La démo n'a pas pu démarrer : " + m.phrase);
    } else if (m.quoi === "tombe") {
      arret("Le logiciel s'est arrêté sur une erreur. C'est un défaut du logiciel, pas une erreur de votre part.");
    }
  };
  worker.postMessage({ quoi: "demarrer" });
}

async function lancer() {
  if (typeof WebAssembly !== "object" || !("serviceWorker" in navigator) || typeof DecompressionStream !== "function") {
    // Il manque WebAssembly, les service workers ou la décompression en flux.
    impossible("Ce navigateur ne peut pas faire tourner la démo. Essayez un navigateur à jour, dans une fenêtre ordinaire (pas en navigation privée), ou téléchargez la démo.");
    return;
  }
  navigator.serviceWorker.addEventListener("message", (e) => {
    const m = e.data;
    if (m.quoi === "port?") {
      if (enMarche && !remplacee) confierUnPort(e.source);
    } else if (m.quoi === "port pose") {
      if (enMarche && !document.querySelector("iframe.logiciel")) ouvrirLeCadre();
    } else if (m.quoi === "remplacee") {
      remplacee = true;
      arret("La démo s'est ouverte dans un autre onglet : celle-ci s'est arrêtée.");
    }
  });
  try {
    const inscription = await navigator.serviceWorker.register("relais.js", { scope: "/" });
    // Le relais d'une visite d'avant sert encore cette page tant que le nouveau n'a pas pris sa place : le moteur lancé
    // trop tôt passe par l'ancien (le 18/12/2026, celui qui retenait les modules du moteur dans Firefox). Le relais du
    // serveur se lit d'abord, et s'il est neuf, la page attend qu'il soit en service.
    await inscription.update();
    const neuf = inscription.installing || inscription.waiting;
    if (neuf) {
      await new Promise((ok) => {
        const fini = () => ["activated", "redundant"].includes(neuf.state);
        if (fini()) ok();
        else neuf.addEventListener("statechange", () => { if (fini()) ok(); });
      });
    }
  } catch (e) {
    console.error("Le relais de la démo ne s'installe pas :", e);
    impossible("La démo ne peut pas s'installer dans cette page (en navigation privée, certains navigateurs la refusent). Essayez une fenêtre ordinaire, ou téléchargez la démo.");
    return;
  }
  await navigator.serviceWorker.ready;
  lancerLeMoteur();
}

$("montre-fermer").addEventListener("click", quitterLaMontre);

$("relancer").addEventListener("click", () => {
  remplacee = false;
  lancerLeMoteur();
});

lancer();
