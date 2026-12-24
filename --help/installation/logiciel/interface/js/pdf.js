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

/** Dessine un PDF (`octets`, un ArrayBuffer) dans `zone`, page après page ; `zone` vidée ou retirée entre-temps, le dessin
 *  s'arrête. */
async function dessinerLePdf(octets, zone) {
  const pages = zone.ownerDocument.createElement("div");
  zone.append(pages);
  try {
    const lecteur = await chargerPdfJs();
    // Une copie : pdf.js passe les octets à son travailleur, et qui les a donnés garde les siens.
    const pdf = await lecteur.getDocument({ data: new Uint8Array(octets.slice(0)), isEvalSupported: false }).promise;
    for (let n = 1; n <= pdf.numPages && pages.isConnected; n++) {
      const page = await pdf.getPage(n);
      const largeur = Math.min(pages.clientWidth, 900);
      // Deux points par point de l'écran au moins : un bulletin se lit encore quand on l'agrandit du doigt.
      const vue = page.getViewport({ scale: (largeur * Math.max(2, window.devicePixelRatio)) / page.getViewport({ scale: 1 }).width });
      // Dessinée dans la page qui a chargé les polices du PDF, puis posée : la démo la pose dans une autre page, qui ne les a pas.
      const toile = document.createElement("canvas");
      toile.width = Math.round(vue.width);
      toile.height = Math.round(vue.height);
      toile.style.cssText = `display:block;width:${largeur}px;margin:0 auto 8px`;
      await page.render({ canvasContext: toile.getContext("2d"), viewport: vue }).promise;
      pages.append(toile);
    }
    pdf.destroy();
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
