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
  // reconnaître les mots), une photo telle qu'elle est. `faire` sait aussi si la page porte du texte (`aDuTexte`).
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
                return page.render({ canvasContext: c.getContext("2d"), viewport: vue }).promise.then(function () {
                  return page.getTextContent();
                }).then(function (t) {
                  return faire(c, t.items.some(function (i) { return i.str && i.str.trim(); }));
                });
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
      return faire(c, false).then(function (r) { return [r]; });
    });
  }

  // LA FEUILLE, REMISE DROITE. Sur une photo, la feuille penche, fuit vers le fond et la table se voit autour ; le lecteur
  // de la route, lui, tient la largeur de l'image pour celle de la feuille et ses lignes pour droites. La page repère donc
  // les quatre bords de la feuille et la remet à plat, puis tourne l'image de l'angle de ses lignes de texte.

  // La mémoire d'un canevas dont on n'a plus besoin, rendue tout de suite : un téléphone en a peu, et chaque étape en
  // dessine un autre.
  function rendre(c) { c.width = c.height = 0; }

  // Une petite copie du canevas `c`, large de `l` pixels : ses points, assez pour y mesurer, vite.
  function enPetit(c, l) {
    var p = document.createElement("canvas");
    p.width = l;
    p.height = Math.max(1, Math.round(c.height * l / c.width));
    var x = p.getContext("2d", { willReadFrequently: true });
    x.imageSmoothingQuality = "high";
    x.drawImage(c, 0, 0, p.width, p.height);
    return x.getImageData(0, 0, p.width, p.height);
  }

  // Le seuil qui sépare au mieux deux populations de points (la méthode d'Otsu), dans une image de gris.
  function seuil(g) {
    var h = new Float64Array(256), n = g.length, i, somme = 0;
    for (i = 0; i < n; i++) { h[g[i]]++; somme += g[i]; }
    var nb = 0, s = 0, mieux = 0, t = 128;
    for (i = 0; i < 256; i++) {
      nb += h[i];
      if (!nb || nb === n) continue;
      s += i * h[i];
      var e = s / nb - (somme - s) / (n - nb), v = nb * (n - nb) * e * e;
      if (v > mieux) { mieux = v; t = i; }
    }
    return t;
  }

  // Le plus grand ou le plus petit voisin de chaque point, à `r` points à la ronde : boucher les lettres, puis revenir.
  function voisins(m, l, h, r, plein) {
    function passe(de, pas, long, nb, saut) {
      var vers = new Uint8Array(de.length);
      for (var a = 0; a < nb; a++) {
        var vu = -1e9;
        for (var i = 0; i < long + r; i++) {
          if (i < long && de[a * saut + i * pas] === plein) vu = i;
          if (i >= r) vers[a * saut + (i - r) * pas] = vu >= i - 2 * r ? plein : 1 - plein;
        }
      }
      return vers;
    }
    return passe(passe(m, 1, l, h, l), l, h, l, 1);
  }

  // Le contour convexe de la plus grande tache du masque `m`, et l'aire de la tache.
  function plusGrandeTache(m, l, h) {
    var vus = new Uint8Array(m.length), pile = new Int32Array(m.length), mieux = null;
    for (var d = 0; d < m.length; d++) {
      if (!m[d] || vus[d]) continue;
      var n = 0, aire = 0, gauche = {}, droite = {}, y;
      pile[n++] = d; vus[d] = 1;
      while (n) {
        var p = pile[--n], x = p % l;
        y = (p - x) / l; aire++;
        if (gauche[y] === undefined || x < gauche[y]) gauche[y] = x;
        if (droite[y] === undefined || x > droite[y]) droite[y] = x;
        if (x > 0 && m[p - 1] && !vus[p - 1]) { vus[p - 1] = 1; pile[n++] = p - 1; }
        if (x < l - 1 && m[p + 1] && !vus[p + 1]) { vus[p + 1] = 1; pile[n++] = p + 1; }
        if (y > 0 && m[p - l] && !vus[p - l]) { vus[p - l] = 1; pile[n++] = p - l; }
        if (y < h - 1 && m[p + l] && !vus[p + l]) { vus[p + l] = 1; pile[n++] = p + l; }
      }
      if (!mieux || aire > mieux.aire) mieux = { aire: aire, gauche: gauche, droite: droite };
    }
    if (!mieux) return null;
    var pts = [];
    Object.keys(mieux.gauche).forEach(function (k) { pts.push([mieux.gauche[k], +k], [mieux.droite[k] + 1, +k]); });
    pts.sort(function (a, b) { return a[0] - b[0] || a[1] - b[1]; });
    function cote(liste) {
      var s = [];
      liste.forEach(function (p) {
        while (s.length > 1 && croix(s[s.length - 2], s[s.length - 1], p) <= 0) s.pop();
        s.push(p);
      });
      s.pop();
      return s;
    }
    return { aire: mieux.aire, contour: cote(pts).concat(cote(pts.slice().reverse())) };
  }

  function croix(o, a, b) { return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]); }

  function airePolygone(p) {
    var s = 0;
    for (var i = 0; i < p.length; i++) { var a = p[i], b = p[(i + 1) % p.length]; s += a[0] * b[1] - a[1] * b[0]; }
    return Math.abs(s) / 2;
  }

  // Le contour ramené à quatre côtés : on retire, un a un, le côté dont l'absence agrandit le moins la forme.
  function aQuatreCotes(p) {
    p = p.slice();
    while (p.length > 4) {
      var mieux = null;
      for (var i = 0; i < p.length; i++) {
        var a = p[(i + p.length - 1) % p.length], b = p[i], c = p[(i + 1) % p.length], d = p[(i + 2) % p.length];
        var ux = b[0] - a[0], uy = b[1] - a[1], vx = c[0] - d[0], vy = c[1] - d[1], det = ux * vy - uy * vx;
        if (Math.abs(det) < 1e-9) continue;
        var t = ((c[0] - b[0]) * vy - (c[1] - b[1]) * vx) / det, s = ((c[0] - b[0]) * uy - (c[1] - b[1]) * ux) / det;
        if (t < 0 || s < 0) continue;
        var q = [b[0] + t * ux, b[1] + t * uy], plus = Math.abs(croix(b, q, c)) / 2;
        if (!mieux || plus < mieux.plus) mieux = { plus: plus, i: i, q: q };
      }
      if (!mieux) return null;
      p[mieux.i] = mieux.q;
      p.splice((mieux.i + 1) % p.length, 1);
    }
    return p.length === 4 ? p : null;
  }

  // Les quatre coins de la feuille dans le canevas `c`, du haut à gauche en tournant, ou rien : elle se cherche par sa
  // couleur (le papier est gris ou blanc, même a l'ombre), puis par sa clarté.
  function coinsDeLaFeuille(c) {
    var d = enPetit(c, 400), l = d.width, h = d.height, n = l * h, k = c.width / l, trouve = null;
    ["couleur", "clarte"].forEach(function (par) {
      if (trouve) return;
      var g = new Uint8Array(n), m = new Uint8Array(n), i;
      for (i = 0; i < n; i++) {
        var r = d.data[4 * i], v = d.data[4 * i + 1], b = d.data[4 * i + 2], bas = Math.min(r, v, b), haut = Math.max(r, v, b);
        g[i] = par === "couleur" ? Math.round(255 * (bas + 12) / (haut + 12)) : bas;
      }
      var t = seuil(g);
      for (i = 0; i < n; i++) m[i] = g[i] > t ? 1 : 0;
      m = voisins(voisins(voisins(voisins(m, l, h, 5, 1), l, h, 5, 0), l, h, 4, 0), l, h, 4, 1);
      var tache = plusGrandeTache(m, l, h);
      if (!tache || tache.aire < n * 0.12) return;
      var q = aQuatreCotes(tache.contour);
      // Une forme qui remplit mal ses quatre côtés, ou qui sort de l'image, n'est pas une feuille entière.
      if (!q || tache.aire < 0.9 * airePolygone(q)) return;
      if (q.some(function (p) { return p[0] < -0.03 * l || p[0] > 1.03 * l || p[1] < -0.03 * h || p[1] > 1.03 * h; })) return;
      // Un côté le long du bord de l'image peut être celui de l'image : la feuille est coupée, ou la tache n'en est qu'un
      // morceau (une ombre, un bandeau de couleur), et la remettre à plat couperait des chiffres. Elle n'est entière que
      // si elle a les proportions d'une feuille A4.
      var pres = 0.012 * l, cote = [0, 1, 2, 3].map(function (i) { var s = q[(i + 1) % 4]; return Math.hypot(s[0] - q[i][0], s[1] - q[i][1]); });
      var un = cote[0] + cote[2], deux = cote[1] + cote[3], forme = Math.max(un, deux) / Math.min(un, deux);
      var auBord = q.some(function (p, i) {
        var s = q[(i + 1) % 4];
        return (p[0] < pres && s[0] < pres) || (p[0] > l - pres && s[0] > l - pres) || (p[1] < pres && s[1] < pres) || (p[1] > h - pres && s[1] > h - pres);
      });
      if (auBord && Math.abs(forme - Math.SQRT2) > 0.08 * Math.SQRT2) return;
      trouve = q;
    });
    if (!trouve) return null;
    var debut = 0;
    trouve.forEach(function (p, i) { if (p[0] + p[1] < trouve[debut][0] + trouve[debut][1]) debut = i; });
    return [0, 1, 2, 3].map(function (i) { var p = trouve[(debut + i) % 4]; return [p[0] * k, p[1] * k]; });
  }

  // La feuille de coins `q`, remise à plat : une page A4 (ISO 216), couchée si la feuille l'est. Son pourtour, la tranche
  // du papier et un peu de table, reste blanc : le lecteur des mots y verrait un cadre.
  function aPlat(c, q) {
    function long(a, b) { return Math.hypot(a[0] - b[0], a[1] - b[1]); }
    var large = long(q[0], q[1]) + long(q[3], q[2]), haute = long(q[0], q[3]) + long(q[1], q[2]);
    var L = large > haute ? 3508 : 2480, H = large > haute ? 2480 : 3508;
    var dx1 = q[1][0] - q[2][0], dx2 = q[3][0] - q[2][0], sx = q[0][0] - q[1][0] + q[2][0] - q[3][0];
    var dy1 = q[1][1] - q[2][1], dy2 = q[3][1] - q[2][1], sy = q[0][1] - q[1][1] + q[2][1] - q[3][1];
    var det = dx1 * dy2 - dx2 * dy1, g = (sx * dy2 - dx2 * sy) / det, i = (dx1 * sy - sx * dy1) / det;
    var a = q[1][0] - q[0][0] + g * q[1][0], b = q[3][0] - q[0][0] + i * q[3][0];
    var e = q[1][1] - q[0][1] + g * q[1][1], f = q[3][1] - q[0][1] + i * q[3][1];
    var de = c.getContext("2d").getImageData(0, 0, c.width, c.height), s = de.data, w = c.width;
    var r = document.createElement("canvas");
    r.width = L; r.height = H;
    var x = r.getContext("2d"), vers = x.createImageData(L, H), o = vers.data, j = 0;
    for (var y = 0; y < H; y++) {
      var vv = (y + 0.5) / H, bordY = vv < 0.008 || vv > 0.992;
      for (var u = 0; u < L; u++, j += 4) {
        var uu = (u + 0.5) / L;
        if (bordY || uu < 0.01 || uu > 0.99) { o[j] = o[j + 1] = o[j + 2] = o[j + 3] = 255; continue; }
        var z = g * uu + i * vv + 1;
        var px = (a * uu + b * vv + q[0][0]) / z - 0.5, py = (e * uu + f * vv + q[0][1]) / z - 0.5;
        px = px < 0 ? 0 : px > w - 1.001 ? w - 1.001 : px;
        py = py < 0 ? 0 : py > c.height - 1.001 ? c.height - 1.001 : py;
        var x0 = px | 0, y0 = py | 0, fx = px - x0, fy = py - y0, k = 4 * (y0 * w + x0), k2 = k + 4 * w;
        for (var n = 0; n < 3; n++) o[j + n] = (s[k + n] * (1 - fx) + s[k + 4 + n] * fx) * (1 - fy) + (s[k2 + n] * (1 - fx) + s[k2 + 4 + n] * fx) * fy;
        o[j + 3] = 255;
      }
    }
    x.putImageData(vers, 0, 0);
    return r;
  }

  // L'angle des lignes de texte de l'image de gris `g`, en degrés : celui où, additionnés le long des lignes, les bords des
  // lettres se rangent le plus nettement ; et cette netteté, pour comparer deux sens de la même image.
  function lignesDeTexte(g, l, h) {
    var xs = [], ys = [], poids = [], somme = 0;
    // Le pourtour ne compte pas : le bord de la feuille y ferait une ligne plus nette que son texte.
    var bx = Math.round(l * 0.04), by = Math.round(h * 0.04);
    for (var y = by; y < h - by; y++) for (var x = bx; x < l - bx; x++) {
      var v = g[(y + 1) * l + x] - g[(y - 1) * l + x];
      if (v > 40) { v = Math.min(v, 120); xs.push(x - l / 2); ys.push(y); poids.push(v); somme += v; }
    }
    var mieux = { angle: 0, nettete: 0 };
    function essayer(de, a, pas) {
      for (var t = de; t <= a + 1e-9; t += pas) {
        var pente = Math.tan(t * Math.PI / 180), s = new Float64Array(h + l + 2), q = 0, i;
        for (i = 0; i < xs.length; i++) {
          var r = ys[i] - xs[i] * pente + l / 2, e = Math.floor(r);
          if (e < 0 || e > h + l) continue;
          s[e] += poids[i] * (1 - r + e);
          s[e + 1] += poids[i] * (r - e);
        }
        for (i = 1; i < s.length; i++) q += (s[i] - s[i - 1]) * (s[i] - s[i - 1]);
        if (somme && q / somme / somme > mieux.nettete) mieux = { angle: t, nettete: q / somme / somme };
      }
    }
    essayer(-20, 20, 0.25);
    essayer(mieux.angle - 0.2, mieux.angle + 0.2, 0.025);
    return mieux;
  }

  // De combien tourner le canevas `c` pour que ses lignes soient droites, en degrés. Une photo prise à plat au-dessus d'une
  // table arrive souvent couchée : ses lignes se lisent alors de haut en bas, et un quart de tour s'ajoute.
  function angleDesLignes(c) {
    var d = enPetit(c, 1000), l = d.width, h = d.height, g = new Float32Array(l * h), t = new Float32Array(l * h);
    for (var y = 0; y < h; y++) for (var x = 0; x < l; x++) {
      var i = 4 * (y * l + x);
      // La même image, tournée d'un quart de tour, dans `t`.
      g[y * l + x] = t[(l - 1 - x) * h + y] = (3 * d.data[i] + 6 * d.data[i + 1] + d.data[i + 2]) / 10;
    }
    var droite = lignesDeTexte(g, l, h), couchee = lignesDeTexte(t, h, l);
    return couchee.nettete > 2 * droite.nettete ? 90 + couchee.angle : droite.angle;
  }

  // Le canevas `c`, tourné de `angle` degrés, le fond laissé blanc.
  function tourne(c, angle) {
    var a = angle * Math.PI / 180, couche = Math.abs(Math.sin(a)) > 0.7;
    var r = document.createElement("canvas");
    r.width = couche ? c.height : c.width;
    r.height = couche ? c.width : c.height;
    var x = r.getContext("2d");
    x.fillStyle = "#fff";
    x.fillRect(0, 0, r.width, r.height);
    x.imageSmoothingQuality = "high";
    x.translate(r.width / 2, r.height / 2);
    x.rotate(-a);
    x.drawImage(c, -c.width / 2, -c.height / 2);
    return r;
  }

  // L'ombre, les plis : chaque point est éclairci de ce qui manque de lumière au papier autour de lui, pour que toute la
  // feuille ait la même clarté. Le papier est ce qu'il y a de plus clair à la ronde, plus loin que la hauteur d'une ligne.
  function eclaircie(c) {
    var d = enPetit(c, 400), l = d.width, h = d.height, n = l * h, g = new Float32Array(n), i, x, y;
    for (i = 0; i < n; i++) g[i] = Math.max(d.data[4 * i], d.data[4 * i + 1], d.data[4 * i + 2]);
    // Pour chaque point, le plus clair (`max`) ou la moyenne de ses voisins, à `r` points à la ronde.
    function ronde(de, r, max) {
      function passe(de, pas, long, nb, saut) {
        var vers = new Float32Array(n);
        for (var a = 0; a < nb; a++) for (var i = 0; i < long; i++) {
          var v = 0, debut = Math.max(0, i - r), fin = Math.min(long - 1, i + r);
          for (var j = debut; j <= fin; j++) v = max ? Math.max(v, de[a * saut + j * pas]) : v + de[a * saut + j * pas];
          vers[a * saut + i * pas] = max ? v : v / (fin - debut + 1);
        }
        return vers;
      }
      return passe(passe(de, 1, l, h, l), l, h, l, 1);
    }
    var papier = ronde(ronde(g, 6, true), 3, false), haut = 0, bas = 255;
    for (i = 0; i < n; i++) { if (papier[i] > haut) haut = papier[i]; if (papier[i] < bas) bas = papier[i]; }
    if (bas > 0.45 * haut) return c;
    var X = c.getContext("2d", { willReadFrequently: true }), im = X.getImageData(0, 0, c.width, c.height), o = im.data, j = 0;
    for (y = 0; y < c.height; y++) {
      var py = Math.min(h - 1.001, Math.max(0, (y + 0.5) * h / c.height - 0.5)), y0 = py | 0, fy = py - y0;
      for (x = 0; x < c.width; x++, j += 4) {
        var px = Math.min(l - 1.001, Math.max(0, (x + 0.5) * l / c.width - 0.5)), x0 = px | 0, fx = px - x0, k = y0 * l + x0;
        var p = (papier[k] * (1 - fx) + papier[k + 1] * fx) * (1 - fy) + (papier[k + l] * (1 - fx) + papier[k + l + 1] * fx) * fy;
        var gain = Math.min(4, 235 / Math.max(p, 1));
        o[j] *= gain; o[j + 1] *= gain; o[j + 2] *= gain;
      }
    }
    X.putImageData(im, 0, 0);
    return c;
  }

  // Un papier qui gondole courbe ses lignes : bande par bande, de gauche à droite, on mesure de combien les lignes
  // montent ou descendent, et chaque colonne revient d'autant.
  function deployee(c) {
    var B = 20, d = enPetit(c, 1000), l = d.width, h = d.height, larg = l / B, profils = [], b, y, x;
    for (b = 0; b < B; b++) {
      var p = new Float32Array(h);
      for (y = 2; y < h - 2; y++) for (x = Math.floor(b * larg); x < Math.floor((b + 1) * larg); x++) {
        var a = 4 * ((y - 1) * l + x), z = 4 * ((y + 1) * l + x), v = d.data[z + 1] - d.data[a + 1];
        if (v > 40) p[y] += v;
      }
      profils.push(p);
    }
    // De quoi se ressemblent deux bandes voisines, la seconde décalée de `e` points.
    function accord(p, q, e) {
      var s = 0, pp = 0, qq = 0;
      for (var y = 8; y < h - 8; y++) { var u = p[y], v = q[y + e]; s += u * v; pp += u * u; qq += v * v; }
      return pp && qq ? s / Math.sqrt(pp * qq) : 0;
    }
    // La hauteur des lignes dans chaque bande, comptée depuis la première ; une bande sans texte garde celle d'avant.
    var pos = [0];
    for (b = 1; b < B; b++) {
      var note = [], m = 0, pas = 0;
      for (var e = -7; e <= 7; e++) {
        note.push(accord(profils[b - 1], profils[b], e));
        if (note[e + 7] > note[m]) m = e + 7;
      }
      if (note[m] > 0.35 && m > 0 && m < 14) {
        var creux = note[m - 1] - 2 * note[m] + note[m + 1];
        pas = m - 7 + (creux ? (note[m - 1] - note[m + 1]) / (2 * creux) : 0);
      }
      pos.push(pos[b - 1] + pas);
    }
    var milieu = pos[B / 2], pire = 0;
    pos = pos.map(function (v) { pire = Math.max(pire, Math.abs(v - milieu)); return v - milieu; });
    if (pire < 2) return c;
    // Les lignes de toute la page doivent en sortir nettement mieux rangées ; sinon, elle était droite.
    function rangees(decalage) {
      var s = 0;
      for (var y = 0; y < h; y++) {
        var t = 0;
        for (var b = 0; b < B; b++) t += profils[b][y + Math.round(decalage[b])] || 0;
        s += t * t;
      }
      return s;
    }
    if (rangees(pos) < 1.1 * rangees(pos.map(function () { return 0; }))) return c;
    var r = document.createElement("canvas"), k = c.width / l;
    r.width = c.width; r.height = c.height;
    var X = r.getContext("2d");
    X.fillStyle = "#fff"; X.fillRect(0, 0, r.width, r.height);
    for (x = 0; x < c.width; x += 4) {
      var t = Math.min(B - 1.001, Math.max(0, (x + 2) / c.width * B - 0.5)), n = t | 0;
      X.drawImage(c, x, 0, 4, c.height, x, -k * (pos[n] * (1 - t + n) + pos[n + 1] * (t - n)), 4, c.height);
    }
    rendre(c);
    return r;
  }

  // Le canevas `c` : sa feuille à plat quand ses bords se voient, ses lignes droites, sa lumière égale.
  function redressee(c) {
    var q = coinsDeLaFeuille(c), plate = q ? aPlat(c, q) : c;
    if (plate !== c) rendre(c);
    var angle = angleDesLignes(plate), droite = plate;
    if (Math.abs(angle) >= 0.05) { droite = tourne(plate, angle); rendre(plate); }
    return deployee(eclaircie(droite));
  }

  // Les mots du canevas `c`, et le canevas où ils sont. Une page à l'envers se reconnaît à ce que ses mots se lisent mal
  // (une confiance de 41 sur 100 sur les photos essayées, contre 85 et plus à l'endroit) : elle se relit retournée, et la
  // meilleure des deux lectures reste.
  function lue(w, c) {
    return w.recognize(c).then(function (r) {
      if (r.data.confidence >= 60) return { c: c, data: r.data };
      var retournee = tourne(c, 180);
      return w.recognize(retournee).then(function (e) {
        var mieux = e.data.confidence > r.data.confidence;
        rendre(mieux ? c : retournee);
        return mieux ? { c: retournee, data: e.data } : { c: c, data: r.data };
      });
    });
  }

  // Les mots reconnus sur le fichier `f`, page par page, tels que la route les lit (`pages` : la taille de chaque image
  // et ses mots) ; et l'image de chaque page, réduite de moitié (`images` : la mémoire d'une page entière est grande),
  // pour qui veut en montrer un bout. `apresChaquePage` (facultatif) est appelé à chaque page reconnue, pour qui montre
  // où en est la lecture.
  function reconnaitre(f, apresChaquePage) {
    var images = [];
    return lecteurDeMots().then(function (w) {
      return chaquePage(f, function (c, aDuTexte) {
        // La route pose les mots du texte d'un PDF sur son image, à leur place dans la page : l'image reste telle quelle.
        var lecture = aDuTexte ? w.recognize(c).then(function (r) { return { c: c, data: r.data }; }) : lue(w, redressee(c));
        return lecture.then(function (lu) {
          var petite = document.createElement("canvas");
          petite.width = Math.max(1, Math.round(lu.c.width / 2));
          petite.height = Math.max(1, Math.round(lu.c.height / 2));
          petite.getContext("2d").drawImage(lu.c, 0, 0, petite.width, petite.height);
          images.push({ image: petite, echelle: petite.width / lu.c.width });
          if (apresChaquePage) apresChaquePage();
          var page = {
            largeur: lu.c.width,
            hauteur: lu.c.height,
            // Un mot que le bord de l'image coupe se lirait à moitié (« 234,56 » pour « 1 234,56 ») : il ne se lit pas.
            mots: lu.data.words.filter(function (m) {
              return m.bbox.x0 > 1 && m.bbox.x1 < lu.c.width - 1;
            }).map(function (m) { return { texte: m.text, boite: [m.bbox.x0, m.bbox.y0, m.bbox.x1, m.bbox.y1] }; })
          };
          rendre(lu.c);
          return page;
        });
      });
    }).then(function (pages) {
      return { pages: pages, images: images };
    });
  }

  return { chaquePage: chaquePage, reconnaitre: reconnaitre };
})();
