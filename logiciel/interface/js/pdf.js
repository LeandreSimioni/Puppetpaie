/* L'afficheur de PDF du logiciel. Un PDF s'ouvre dans le programme de l'ordinateur ; quand il n'y en a pas, ou qu'il ne
 * l'ouvre pas, le logiciel l'affiche lui-même (Léandre, 24/12/2026 : « une logique pareille partout. S'il n'y a pas
 * d'afficheur de PDF, ça l'affiche quand même »). */
"use strict";

/** CETTE FENÊTRE SAIT-ELLE AFFICHER UN PDF ELLE-MÊME ? La démo répond non : le lecteur du navigateur ne s'ouvre dans la
 *  page d'aucun téléphone (atelier/site/demo/demo.js). */
function lecteurDePdf() { return navigator.pdfViewerEnabled === true; }

/** pdf.js, livré avec le logiciel (`pdf/`) et chargé au premier PDF seulement : un poste sans Internet affiche aussi. */
let PDF_JS = null;
function chargerPdfJs() {
  PDF_JS = PDF_JS || new Promise((ok, non) => {
    const s = document.createElement("script");
    s.src = "/pdf/pdf.min.js";
    s.onload = () => {
      window.pdfjsLib.GlobalWorkerOptions.workerSrc = "/pdf/pdf.worker.min.js";
      ok(window.pdfjsLib);
    };
    s.onerror = () => { PDF_JS = null; s.remove(); non(new Error(s.src)); };
    document.head.append(s);
  });
  return PDF_JS;
}

/** Chaque page d'un PDF (`octets`, un ArrayBuffer), dessinée l'une après l'autre dans une toile, à l'échelle
 *  `echelle(page)`, et donnée à `poser` ; `encore` faux, le dessin s'arrête. */
async function dessinerChaquePage(octets, echelle, poser, encore) {
  const lecteur = await chargerPdfJs();
  // Une copie : pdf.js passe les octets à son travailleur, et qui les a donnés garde les siens.
  const pdf = await lecteur.getDocument({ data: new Uint8Array(octets.slice(0)), isEvalSupported: false }).promise;
  try {
    for (let n = 1; n <= pdf.numPages && encore(); n++) {
      const page = await pdf.getPage(n);
      const vue = page.getViewport({ scale: echelle(page) });
      // Dessinée dans la page qui a chargé les polices du PDF, puis posée : la démo la pose dans une autre page, qui ne les a pas.
      const toile = document.createElement("canvas");
      toile.width = Math.round(vue.width);
      toile.height = Math.round(vue.height);
      await page.render({ canvasContext: toile.getContext("2d"), viewport: vue }).promise;
      await poser(toile);
    }
  } finally { pdf.destroy(); }
}

/** Dessine un PDF (`octets`, un ArrayBuffer) dans `zone`, page après page ; `zone` vidée ou retirée entre-temps, le dessin
 *  s'arrête. */
async function dessinerLePdf(octets, zone) {
  const pages = zone.ownerDocument.createElement("div");
  zone.append(pages);
  try {
    const largeur = () => Math.min(pages.clientWidth, 900);
    // Deux points par point de l'écran au moins : un bulletin se lit encore quand on l'agrandit du doigt.
    const echelle = (page) => (largeur() * Math.max(2, window.devicePixelRatio)) / page.getViewport({ scale: 1 }).width;
    await dessinerChaquePage(octets, echelle, (toile) => {
      toile.style.cssText = `display:block;width:${largeur()}px;margin:0 auto 8px`;
      pages.append(toile);
    }, () => pages.isConnected);
  } catch (e) {
    console.error("le PDF ne se dessine pas :", e);
    if (!pages.isConnected) return;
    const p = zone.ownerDocument.createElement("p");
    p.textContent = motDe("pdf_pas_affiche");
    pages.replaceChildren(p);
  }
}

/** Les octets du PDF que le moteur sert à `adresse` ; ce qui ne se sert pas lève sa phrase. */
async function octetsDuPdf(adresse) {
  const r = await fetch(adresse);
  if (!r.ok) throw new Error(await r.text() || String(r.status));
  return r.arrayBuffer();
}

/** UN PDF DANS SA BOÎTE, sous son nom ; son « ‹ » ramène à la boîte d'avant, sa croix ferme tout. */
function montrerUnPdf(octets, nom) {
  const dessous = mettreDeCote();
  ouvrirBoite(`${croixDeLaBoite(motDe("fermer"))}<h3>${echapper(nom)}</h3><div class="pdf-montre"></div>`, () => { if (dessous) dessous(); });
  return dessinerLePdf(octets, document.querySelector("#boite .pdf-montre"));
}

/** L'IMPRESSION S'EST-ELLE OUVERTE ? Le navigateur l'annonce (`beforeprint`) ; la fenêtre du Mac ne dit rien, mais la page y
 *  perd la main (`blur`). Ni l'un ni l'autre dans les cinq secondes : elle ne s'est pas ouverte. */
function impressionOuverte() {
  return new Promise((ok) => {
    const rendre = (oui) => {
      clearTimeout(attente);
      ["beforeprint", "blur"].forEach((e) => window.removeEventListener(e, vue));
      ok(oui);
    };
    const vue = () => rendre(true);
    const attente = setTimeout(() => rendre(false), 5000);
    ["beforeprint", "blur"].forEach((e) => window.addEventListener(e, vue));
  });
}

/** IMPRIMER UN PDF (`a_imprimer` d'une réponse : son `adresse` et son `chemin`) : ses pages, posées dans la page et vues de
 *  la seule impression (`.impression`, interface.css), et la fenêtre d'impression du système. Elles s'en vont au premier
 *  clic d'après. Ce qui rate se note au journal des incidents, avec l'étape et le navigateur (personne n'essaie ici sur un
 *  Mac), et le PDF s'ouvre dans le programme du poste : on imprime de là. */
async function imprimerLePdf(a) {
  document.querySelectorAll(".impression").forEach((x) => x.remove());
  const pages = document.createElement("div");
  pages.className = "impression";
  document.body.append(pages);
  let etape = "lire le PDF";
  try {
    const octets = await octetsDuPdf(adresseDuDocument(a));
    etape = "dessiner les pages";
    // Trois points par point du PDF : 216 par pouce sur le papier.
    await dessinerChaquePage(octets, () => 3, async (toile) => {
      const image = new Image();
      image.src = toile.toDataURL("image/png");
      await image.decode();
      pages.append(image);
    }, () => pages.isConnected);
    etape = "lancer l'impression";
    const ouverte = impressionOuverte();
    await window.print();
    etape = "ouvrir la fenêtre d'impression";
    if (!(await ouverte)) throw new Error("rien ne dit qu'elle s'est ouverte");
    document.addEventListener("pointerdown", () => pages.remove(), { once: true, capture: true });
  } catch (e) {
    pages.remove();
    const erreur = e instanceof Error ? e : new Error(String(e));
    noterIncident({
      genre: "ImpressionRatee",
      message: `${etape} : ${erreur.message} (${navigator.userAgent})`,
      ...sourceDeLaPile(erreur.stack), pile: erreur.stack, canal: "erreur",
    });
    await ouvrirEtDire(a.chemin);
    dire(motDe("impression_ratee"), "alerte");
  }
}

/** Le PDF d'une adresse, posé dans la page (`zone`, vide) : par le lecteur de la fenêtre, ou dessiné ici. */
async function poserUnPdf(adresse, zone, titre) {
  if (lecteurDePdf()) {
    const cadre = document.createElement("iframe");
    cadre.title = titre;
    cadre.src = adresse + "#page=1";
    zone.append(cadre);
    return;
  }
  try { await dessinerLePdf(await octetsDuPdf(adresse), zone); } catch (e) { dire(e, "erreur"); }
}

/* UN LIEN VERS UN PDF (`data-pdf` : son nom) s'ouvre à côté, dans le lecteur de la fenêtre ; sans lecteur, ici. */
document.addEventListener("click", async (e) => {
  const lien = e.target.closest && e.target.closest("a[data-pdf]");
  if (!lien || lecteurDePdf()) return;
  e.preventDefault();
  try { await montrerUnPdf(await octetsDuPdf(lien.href), lien.dataset.pdf); } catch (x) { dire(x, "erreur"); }
});
