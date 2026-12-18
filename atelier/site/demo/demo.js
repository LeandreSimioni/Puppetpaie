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
  const cadre = $("cadre");
  if (cadre) cadre.remove();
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

function fermerLaMontre() {
  $("montre").hidden = true;
  $("montre-corps").replaceChildren();
  $("montre-liens").replaceChildren();
  if (adresseMontree) URL.revokeObjectURL(adresseMontree);
  adresseMontree = null;
  const cadre = $("cadre");
  if (cadre) cadre.focus();
}

function montrer(m) {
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
      const f = document.createElement("iframe");
      f.title = nom;
      f.src = adresseMontree;
      corps.append(f);
    } else {
      const p = document.createElement("p");
      p.textContent = "Ce fichier ne s'affiche pas ici : ouvrez-le dans un autre onglet, ou téléchargez-le.";
      corps.append(p);
    }
  }
  $("montre").hidden = false;
  $("montre-fermer").focus();
}

// UN PORT NEUF ENTRE LE RELAIS ET LE MOTEUR : un bout au worker, l'autre au service worker.
function confierUnPort(versLeRelais) {
  const c = new MessageChannel();
  worker.postMessage({ quoi: "port" }, [c.port1]);
  versLeRelais.postMessage({ quoi: "port" }, [c.port2]);
}

function ouvrirLeCadre() {
  const cadre = document.createElement("iframe");
  cadre.id = "cadre";
  cadre.title = "PuppetPaie (démo)";
  cadre.src = "/";
  cadre.hidden = true;
  cadre.addEventListener("load", () => {
    // Le cadre n'est le logiciel que si le relais l'a servi ; sinon (le navigateur a passé le relais, par exemple à
    // un rechargement forcé), c'est une autre page du site : on ne la montre pas.
    let tenu = false;
    try {
      tenu = !!cadre.contentWindow.navigator.serviceWorker.controller;
    } catch (e) {
      tenu = false;
    }
    if (!tenu) {
      cadre.remove();
      impossible("La démo ne s'est pas mise en place dans cette page. Rechargez la page, sans forcer le rechargement.");
      return;
    }
    if (!cadre.hidden) return;
    performance.mark("demo:affiche");
    etape("fin");
    // Le logiciel apparaît en fondu par-dessus l'animation, puis l'accueil se retire.
    cadre.classList.add("entre");
    cadre.hidden = false;
    cadre.getBoundingClientRect();
    cadre.classList.replace("entre", "fondu");
    const fini = () => { $("accueil").hidden = true; };
    if (getComputedStyle(cadre).transitionDuration === "0s") fini();
    else cadre.addEventListener("transitionend", fini, { once: true });
    cadre.focus();
  }, { once: false });
  document.body.appendChild(cadre);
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
      if (enMarche && !$("cadre")) ouvrirLeCadre();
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

$("montre-fermer").addEventListener("click", () => { dossierOuvert = null; fermerLaMontre(); });

$("relancer").addEventListener("click", () => {
  remplacee = false;
  lancerLeMoteur();
});

lancer();
