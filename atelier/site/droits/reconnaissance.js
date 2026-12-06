// LA RECONNAISSANCE DES PIÈCES EN IMAGE, la seule du site : la page des droits (/droits/, droits.js) et celle d'un
// contrat (/contrat/, contrat.js) la chargent toutes deux. Une pièce que la route dit en image (`sur_image` : un PDF
// scanné, une photo) se lit dans l'onglet, comme on rend une image : chaque page est dessinée (pdf.js pour un PDF, le
// navigateur pour une photo), ses mots sont reconnus (tesseract.js), et la page les envoie tels quels à la route
// (`lu_sur_image` : la taille de l'image, chaque mot et sa boîte). C'est la route qui les lit : rien n'en est tiré ici.
// Les fichiers de la reconnaissance, servis par le site sous /droits/ocr/ (droits/LISEZ-MOI.md), ne se chargent qu'à la
// première pièce en image ; rien ne se garde ailleurs que dans l'onglet (ni cache, ni IndexedDB).
"use strict";

var Reconnaissance = (function () {
  // Le dossier des fichiers de la reconnaissance, à côté de ce fichier, quelle que soit la page qui le charge.
  var OCR = new URL("ocr/", document.currentScript.src).href;
  var tesseract = null;
  var pdfjs = null;

  function chargerScript(adresse) {
    return new Promise(function (ok, ko) {
      var s = document.createElement("script");
      s.src = adresse;
      s.onload = ok;
      s.onerror = function () { ko(new Error(adresse + " ne se charge pas")); };
      document.head.append(s);
    });
  }

  // Le lecteur des mots (tesseract.js, le modèle français), chargé une fois, sans cache.
  function lecteurDeMots() {
    if (!tesseract) {
      tesseract = chargerScript(OCR + "tesseract.min.js").then(function () {
        return Tesseract.createWorker("fra", 1, {
          workerPath: OCR + "worker.min.js",
          corePath: OCR + "tesseract-core-simd-lstm.js",
          langPath: OCR.replace(/\/$/, ""),
          workerBlobURL: false,
          cacheMethod: "none",
          gzip: true
        });
      }).then(function (w) {
        // La page entière, ses blocs trouvés par tesseract (les en-têtes d'un tableau compris).
        return w.setParameters({ tessedit_pageseg_mode: "3" }).then(function () { return w; });
      });
      tesseract.catch(function () { tesseract = null; });
    }
    return tesseract;
  }

  function lecteurDePdf() {
    if (!pdfjs) {
      pdfjs = chargerScript(OCR + "pdf.min.js").then(function () {
        pdfjsLib.GlobalWorkerOptions.workerSrc = OCR + "pdf.worker.min.js";
        return pdfjsLib;
      });
      pdfjs.catch(function () { pdfjs = null; });
    }
    return pdfjs;
  }

  // Un PDF porte « %PDF- » dans ses premiers octets (ISO 32000-1, annexe H) ; sinon, c'est une image.
  function estUnPdf(octets) {
    var o = new Uint8Array(octets, 0, Math.min(1024, octets.byteLength));
    return new TextDecoder("latin1").decode(o).indexOf("%PDF-") >= 0;
  }

  // Les pages du fichier `f` ({ octets }), chacune dessinée dans un canevas, l'une après l'autre (`faire`, pour
  // chacune) : un PDF à `largeur` pixels de large (2480, environ 300 points par pouce pour une page A4, pour en
  // reconnaître les mots), une photo telle qu'elle est.
  function chaquePage(f, faire, largeur) {
    if (estUnPdf(f.octets)) {
      return lecteurDePdf().then(function (lib) {
        return lib.getDocument({ data: new Uint8Array(f.octets.slice(0)), isEvalSupported: false }).promise;
      }).then(function (doc) {
        var suite = Promise.resolve(), sortie = [];
        for (var n = 1; n <= doc.numPages; n++) {
          suite = suite.then((function (n) {
            return function () {
              return doc.getPage(n).then(function (page) {
                var vue = page.getViewport({ scale: (largeur || 2480) / page.getViewport({ scale: 1 }).width });
                var c = document.createElement("canvas");
                c.width = Math.round(vue.width);
                c.height = Math.round(vue.height);
                return page.render({ canvasContext: c.getContext("2d"), viewport: vue }).promise.then(function () { return faire(c); });
              }).then(function (r) { sortie.push(r); });
            };
          })(n));
        }
        return suite.then(function () { doc.destroy(); return sortie; });
      });
    }
    return createImageBitmap(new Blob([f.octets])).then(function (i) {
      var c = document.createElement("canvas");
      c.width = i.width;
      c.height = i.height;
      c.getContext("2d").drawImage(i, 0, 0);
      i.close();
      return faire(c).then(function (r) { return [r]; });
    });
  }

  // Les mots reconnus sur le fichier `f`, page par page, tels que la route les lit (`pages` : la taille de chaque image
  // et ses mots) ; et l'image de chaque page, réduite de moitié (`images` : la mémoire d'une page entière est grande),
  // pour qui veut en montrer un bout. `apresChaquePage` (facultatif) est appelé à chaque page reconnue, pour qui montre
  // où en est la lecture.
  function reconnaitre(f, apresChaquePage) {
    var images = [];
    return lecteurDeMots().then(function (w) {
      return chaquePage(f, function (c) {
        var petite = document.createElement("canvas");
        petite.width = Math.max(1, Math.round(c.width / 2));
        petite.height = Math.max(1, Math.round(c.height / 2));
        petite.getContext("2d").drawImage(c, 0, 0, petite.width, petite.height);
        images.push({ image: petite, echelle: petite.width / c.width });
        return w.recognize(c).then(function (r) {
          if (apresChaquePage) apresChaquePage();
          return {
            largeur: c.width,
            hauteur: c.height,
            mots: r.data.words.map(function (m) { return { texte: m.text, boite: [m.bbox.x0, m.bbox.y0, m.bbox.x1, m.bbox.y1] }; })
          };
        });
      });
    }).then(function (pages) {
      return { pages: pages, images: images };
    });
  }

  return { chaquePage: chaquePage, reconnaitre: reconnaitre };
})();
