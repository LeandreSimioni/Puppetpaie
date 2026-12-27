// LA PAGE DES DROITS D'UN INTERMITTENT (puppetpaie.fr/droits/). Elle s'ouvre tout de suite ; le moteur se charge
// derrière, dans le worker de la démo (/demo/moteur.js : les deux mêmes fichiers, onglet.wasm.gz et demo.tar.gz).
// Elle ne décide rien : elle demande la route `droits-des-pieces` et pose son écran, bloc par bloc dans l'ordre où la
// route le rend (`ecran` : la réponse, les paies, le dépôt, les pièces, « Avancé »). Avant que le moteur soit prêt, elle
// pose ce que la route rend sans charge (`premier-ecran.json`) ; le moteur prêt, elle fait le premier calcul seule, puis
// chaque changement (une pièce déposée ou retirée, une case) redemande la route. Tant que des pièces se lisent, la
// case de la réponse dit, sous le compteur, la lecture en cours et ses étapes (le confort de la main : la page sait
// seule ce qu'elle a ouvert, envoyé et reconnu ; ce que sont les pièces, seule la route le dit). Les pièces déposées vont
// dans le dossier que le dépôt nomme (`dossier`), sur le disque en mémoire du moteur. Ce qui est saisi et déposé se
// garde dans l'onglet seul (`sessionStorage`) : recharger la page le reprend, fermer l'onglet l'efface ; rien ne part
// ailleurs.
"use strict";

// « UN PROBLÈME, UNE IDÉE ? » : la boîte du logiciel elle-même (logiciel/js/filet.js et ce qu'elle prend, servis sous
// logiciel/ par le déploiement depuis demo.tar.gz : droits/LISEZ-MOI.md). Ce qu'elle attend de la page qui la porte,
// la page le lui donne comme l'accueil des compagnies : le catalogue des routes, l'état d'une
// compagnie (aucune), `api` (une route du moteur : son résultat, ou son refus levé) et `dire` (une phrase à montrer).
// `api` se pose quand le moteur est prêt, avec le bouton.
var CATALOGUE = {};
// Les routes que la boîte appelle d'elle-même : `plan-des-routes` les donne, avec le catalogue, quand le moteur est prêt.
var PORTES = null;
var ETAT = null;
// Les mots communs de la boîte (« Annuler », « Avancé ») : la route `mots-de-la-page` les dit, quand le moteur est prêt.
var MOTS = null;
var api = null;
var dire = null;

(function () {
  var $ = function (id) { return document.getElementById(id); };
  var el = function (nom, classe, texte) {
    var e = document.createElement(nom);
    if (classe) e.className = classe;
    if (texte !== undefined && texte !== null) e.textContent = texte;
    return e;
  };

  // ---------------------------------------------------------------- le moteur

  var worker = null;
  var port = null;
  var pret = false;
  // Le moteur a refusé, échoué ou s'est arrêté : il ne répondra plus, et aucune lecture ne part avant qu'on recharge.
  var perdu = false;
  var prochain = 1;
  var attentes = {};
  var poses = [];

  // L'AVIS DE LA PAGE : chaque erreur s'y ajoute (aucune n'en efface une autre), au-dessus du bouton qui recharge.
  function avis(texte) {
    var a = $("avis");
    var b = a.querySelector("button");
    if (!b) {
      b = el("button", null, "Recharger la page");
      b.type = "button";
      b.addEventListener("click", function () { location.reload(); });
      a.append(b);
    }
    a.insertBefore(el("p", null, texte), b);
    a.classList.remove("cache");
    paraitre();
  }

  // LA PAGE PARAÎT, d'un coup : son premier écran dessiné et ses polices là, ou l'avis qui dit pourquoi elle n'en a pas.
  function paraitre() {
    document.fonts.ready.then(function () { $("attente").classList.add("cache"); });
  }

  // Une phrase, ou le refus d'une route (`refusDe`, logiciel/js/avance.js), dont la phrase se dit.
  dire = function (texte) { avis(texte !== null && typeof texte === "object" ? refusDe(texte).phrase : texte); };

  // Le texte d'une erreur attrapée, tel qu'elle le porte.
  function texteDErreur(e) {
    return String((e && e.message) || e);
  }

  // Le moteur ne répondra pas : la lecture en cours s'arrête, l'avis dit pourquoi.
  function sansMoteur(texte) {
    perdu = true;
    lecture = null;
    demande = false;
    dessinerLaReponse();
    avis(texte);
  }

  function demarrer() {
    if (typeof WebAssembly !== "object" || typeof DecompressionStream !== "function") {
      avis("Ce navigateur ne peut pas faire tourner le calcul. Essayez un navigateur à jour.");
      return;
    }
    try {
      worker = new Worker("/demo/moteur.js", { type: "module" });
    } catch (e) {
      avis("Le calcul ne peut pas démarrer dans ce navigateur.");
      return;
    }
    // Les pièces que l'onglet gardait attendent le moteur : la case de la réponse le dit.
    lecture = nouvelleLecture();
    worker.onerror = function () { sansMoteur("Le calcul n'a pas pu démarrer : le logiciel ne s'est pas chargé."); };
    worker.onmessage = function (e) {
      var m = e.data;
      if (m.quoi === "pret") {
        var c = new MessageChannel();
        worker.postMessage({ quoi: "port" }, [c.port1]);
        port = c.port2;
        port.onmessage = function (r) {
          var f = attentes[r.data.id];
          delete attentes[r.data.id];
          if (f) f(r.data);
        };
        pret = true;
        api = function (nom, charge) {
          return route(nom, charge || {}).then(function (r) {
            if (!r.ok) throw new Error(r.refus.phrase);
            return r.resultat;
          });
        };
        Promise.all([api("mots-de-la-page"), api("plan-des-routes")]).then(function (r) {
          MOTS = r[0].mots_communs;
          CATALOGUE = Object.fromEntries(r[1].routes.map(function (f) { return [f.nom, f]; }));
          PORTES = r[1].portes;
          $("signaler").classList.remove("cache");
        }, function (e) {
          $("refus").textContent = e.message;
          $("refus").classList.remove("cache");
        });
        // LE PREMIER CALCUL, DÈS QUE LE MOTEUR EST PRÊT, sans bouton (la maquette de Léandre, 04/12/2026), et sans rien
        // montrer : personne ne l'a demandé, et il redit d'ordinaire le premier écran.
        partir();
      } else if (m.quoi === "pose") {
        var f = poses.shift();
        if (f) f(m.ok);
      } else if (m.quoi === "refus") {
        sansMoteur("Le logiciel refuse de démarrer : " + m.phrase);
      } else if (m.quoi === "echec") {
        sansMoteur("Le calcul n'a pas pu démarrer : " + m.phrase);
      } else if (m.quoi === "tombe") {
        pret = false;
        sansMoteur("Le logiciel s'est arrêté sur une erreur. C'est un défaut du logiciel, pas une erreur de votre part.");
      }
    };
    worker.postMessage({ quoi: "demarrer" });
    // LE PREMIER ÉCRAN, SANS ATTENDRE LE MOTEUR (Léandre, 27/11/2026 : « Il suffit de précharger juste ça ») : le moteur
    // met quelques secondes à se charger ; en attendant, la page pose ce que la route rend sans charge (la réponse vide,
    // le tableau vide, la date anniversaire, le dépôt), figé dans `premier-ecran.json` (un test de structure le tient
    // égal à la route : moteur/tests/fichiers/structure.rs), avec les mêmes fonctions que toute réponse. Ce qu'on y
    // saisit ou dépose attend le moteur.
    fetch("premier-ecran.json").then(function (r) {
      if (!r.ok) throw new Error("premier-ecran.json : code " + r.status);
      return r.json();
    }).then(function (d) {
      if (dernier === null) montrer(d, {}, true);
    }).catch(function (e) {
      avis("Défaut du logiciel : " + texteDErreur(e));
    });
  }

  // La route `nom`, sa charge : la réponse du moteur, lue ({ ok, resultat, refus }). Une réponse qui ne se lit pas est
  // une faute technique : elle remonte telle quelle (son code, son texte), sans phrase de plus.
  function route(nom, charge) {
    return new Promise(function (rendre, rejeter) {
      var id = prochain++;
      attentes[id] = function (r) {
        var texte = new TextDecoder().decode(r.corps);
        try {
          rendre(JSON.parse(texte));
        } catch (e) {
          rejeter(new Error("réponse illisible du moteur (code " + r.code + ") : « " + texte + " » (" + texteDErreur(e) + ")"));
        }
      };
      var corps = new TextEncoder().encode(JSON.stringify(charge)).buffer;
      port.postMessage({ id: id, methode: "POST", adresse: "/api/" + nom, entetes: { "content-type": "application/json" }, corps: corps }, [corps]);
    });
  }

  // Les pièces déposées, dans le dossier que le dépôt nomme.
  function poser(dossier) {
    return new Promise(function (rendre) {
      poses.push(rendre);
      worker.postMessage({ quoi: "poser", chemin: dossier, fichiers: fichiers.map(function (f) { return { nom: f.nom, octets: f.octets.slice(0) }; }) });
    });
  }

  // ---------------------------------------------------------------- ce qu'on dépose et ce qu'on saisit

  var fichiers = [];
  // Les pièces trop anciennes que la personne demande de compter quand même (`compter_quand_meme`), par leur nom.
  var quandMeme = [];
  var aPoser = false;
  // Des pièces viennent d'être déposées (ou reprises de l'onglet) : la lecture qui part les ouvre et les trie.
  var deposees = false;
  // Ce qui est saisi dans chaque case, sous sa clé : un texte, oui-non, ou des rangées (chacune ses parties).
  var saisie = {};
  var dossier = null;
  // Les clés des cases que la route a rendues en dernier : les seules que la charge porte.
  var rendues = [];
  // Ce que la route cherche sans qu'on le lui dise (le premier écran) : cela ne part pas dans la charge. LE MOTEUR EST CELUI DE
  // LA DERNIÈRE VERSION PUBLIÉE : celui d'avant ne connaît pas cette case, et refuserait tout.
  var chercheSansDire = null;
  // Ce que la réponse du premier écran dit de faire (« Déposez vos bulletins… ») : tant que la route le redit, rien n'est compté.
  var aFaire = null;

  // UN ZIP, CE SONT SES FICHIERS : la page l'ouvre comme la personne l'ouvrirait à la main (le format : APPNOTE de
  // PKWARE, 4.3 : le répertoire central à la fin, puis l'en-tête local de chaque entrée ; méthode 0, stockée, ou 8,
  // deflate). Ce qu'elle n'ouvre pas (chiffré, autre méthode, ZIP64, abîmé, navigateur sans `DecompressionStream`) se
  // pose tel quel : la route le lit avec le lecteur de l'import (`import::tri`) et dit ce qu'elle en sait.
  // Un zip est ce qui commence comme un zip, comme à l'import (`import::tri::est_un_zip`).
  function estUnZip(octets) {
    var o = new Uint8Array(octets, 0, Math.min(4, octets.byteLength));
    return o.length === 4 && o[0] === 0x50 && o[1] === 0x4b && ((o[2] === 3 && o[3] === 4) || (o[2] === 5 && o[3] === 6));
  }

  // Le nom d'une entrée : en UTF-8 quand le bit 11 le dit (APPNOTE, 4.4.4) ; sinon en UTF-8 s'il en est (ce qu'écrit un
  // Mac sans le dire), et en CP437 (APPNOTE, annexe D).
  var CP437 = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■ ";
  function nomDEntree(o, utf8) {
    try {
      return new TextDecoder("utf-8", { fatal: true }).decode(o);
    } catch (e) {
      if (utf8) throw e;
    }
    return Array.prototype.map.call(o, function (b) { return b < 0x80 ? String.fromCharCode(b) : CP437[b - 0x80]; }).join("");
  }

  // Les fichiers du zip `octets`, chacun sous son nom sans ses dossiers ; `null` si la page ne l'ouvre pas, ou s'il n'en
  // sort aucun fichier.
  function ouvrirLeZip(octets) {
    var entrees = [];
    try {
      var v = new DataView(octets), n = octets.byteLength, fin = -1;
      for (var k = n - 22; k >= Math.max(0, n - 22 - 0xffff); k--) {
        if (v.getUint32(k, true) === 0x06054b50) { fin = k; break; }
      }
      if (fin < 0) return Promise.resolve(null);
      var nombre = v.getUint16(fin + 10, true), pos = v.getUint32(fin + 16, true);
      if (nombre === 0xffff || pos === 0xffffffff) return Promise.resolve(null);
      for (var i = 0; i < nombre; i++) {
        if (v.getUint32(pos, true) !== 0x02014b50) return Promise.resolve(null);
        var drapeaux = v.getUint16(pos + 8, true), methode = v.getUint16(pos + 10, true);
        var taille = v.getUint32(pos + 20, true), local = v.getUint32(pos + 42, true);
        var crc = v.getUint32(pos + 16, true), decompresse = v.getUint32(pos + 24, true);
        var ln = v.getUint16(pos + 28, true);
        var nom = nomDEntree(new Uint8Array(octets, pos + 46, ln), (drapeaux & 0x800) !== 0);
        pos += 46 + ln + v.getUint16(pos + 30, true) + v.getUint16(pos + 32, true);
        // Un dossier (son nom finit par sa barre ; `\` : le Compress-Archive de PowerShell) ne se pose pas.
        if (/[\/\\]$/.test(nom)) continue;
        // Le nom tel qu'un Mac l'écrit (décomposé) et tel qu'un fichier déposé seul le porte (composé) est le même nom.
        var seul = nom.split(/[\/\\]/).pop().normalize("NFC");
        // Ce que le Finder du Mac et l'Explorateur de Windows ajoutent seuls, que la personne ne voit pas dans son
        // dossier (les métadonnées du Mac sous `__MACOSX/`, `.DS_Store`, `Thumbs.db` ; un `._<nom>` à côté de son
        // fichier, reconnu à sa signature AppleDouble, plus bas) : rien à poser.
        if (/^__MACOSX[\/\\]/.test(nom) || seul === ".DS_Store" || seul === "Thumbs.db") continue;
        if (seul === "" || seul === "." || seul === ".." || (drapeaux & 1) || (methode !== 0 && methode !== 8) || taille === 0xffffffff || decompresse === 0xffffffff || local === 0xffffffff) return Promise.resolve(null);
        if (v.getUint32(local, true) !== 0x04034b50) return Promise.resolve(null);
        var debut = local + 30 + v.getUint16(local + 26, true) + v.getUint16(local + 28, true);
        if (debut + taille > n) return Promise.resolve(null);
        entrees.push({ nom: seul, methode: methode, donnees: octets.slice(debut, debut + taille), crc: crc, decompresse: decompresse });
      }
    } catch (e) {
      // Un en-tête qui sort du fichier (DataView le refuse) ou un nom dit UTF-8 qui n'en est pas : un zip abîmé.
      return Promise.resolve(null);
    }
    // Chaque entrée sortie, l'une après l'autre (une seule grande image en mémoire à la fois), vérifiée par sa taille et
    // son CRC-32 (APPNOTE, 4.4.7 et 4.4.9), comme le lecteur de l'import le fait. Une entrée qui ne se décompresse pas
    // ou ne se vérifie pas, ou un navigateur qui ne sait pas décompresser : le zip se pose tel quel.
    var sortis = [];
    var suite = Promise.resolve();
    entrees.forEach(function (e) {
      suite = suite.then(function () {
        if (e.methode === 0 || e.donnees.byteLength === 0) return e.donnees;
        return new Response(new Blob([e.donnees]).stream().pipeThrough(new DecompressionStream("deflate-raw"))).arrayBuffer();
      }).then(function (o) {
        if (o.byteLength !== e.decompresse || crc32(o) !== e.crc) throw new Error("entrée abîmée : " + e.nom);
        // Un `._<nom>` du Mac (signature AppleDouble 00 05 16 07, RFC 1740) ne se pose pas ; un vrai fichier de ce nom, si.
        var d = new Uint8Array(o, 0, Math.min(4, o.byteLength));
        if (/^\._/.test(e.nom) && d.length === 4 && d[0] === 0 && d[1] === 5 && d[2] === 0x16 && d[3] === 7) return;
        sortis.push({ nom: e.nom, octets: o });
      });
    });
    return suite.then(function () { return sortis.length ? sortis : null; }, function () { return null; });
  }

  // Le CRC-32 d'un zip (APPNOTE, 4.4.7 : le polynôme 0xEDB88320).
  var TABLE_CRC = null;
  function crc32(octets) {
    if (!TABLE_CRC) {
      TABLE_CRC = new Uint32Array(256);
      for (var n = 0; n < 256; n++) {
        var c = n;
        for (var k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
        TABLE_CRC[n] = c >>> 0;
      }
    }
    var o = new Uint8Array(octets), r = 0xffffffff;
    for (var i = 0; i < o.length; i++) r = TABLE_CRC[(r ^ o[i]) & 0xff] ^ (r >>> 8);
    return (r ^ 0xffffffff) >>> 0;
  }

  // Ce que le fichier déposé `nom` pose : ses fichiers si c'est un zip que la page ouvre (un zip dedans de même, sur
  // quatre niveaux ; plus profond, il se pose tel quel et la route l'ouvre avec le lecteur de l'import), sinon lui-même.
  var PROFONDEUR_DES_ZIPS = 4;
  function sortir(nom, octets, profondeur) {
    var lui = [{ nom: nom, octets: octets }];
    if (profondeur >= PROFONDEUR_DES_ZIPS || !estUnZip(octets)) return Promise.resolve(lui);
    return ouvrirLeZip(octets).then(function (dedans) {
      if (dedans === null) return lui;
      return Promise.all(dedans.map(function (d) { return sortir(d.nom, d.octets, profondeur + 1); })).then(function (l) { return [].concat.apply([], l); });
    });
  }

  function ajouterFichiers(liste) {
    // Un fichier qui ne se lit pas se dit dans l'avis ; les autres se posent, chacun à sa place. Déposer un zip, c'est
    // déposer ses fichiers (`sortir`) : chacun a sa ligne, comme s'il avait été glissé seul ; le zip ne se pose pas.
    // Pendant qu'ils s'ouvrent, la case de la réponse le dit (sauf si une lecture est déjà en cours : celle-ci
    // continue, et les pièces se lisent à sa suite).
    if (lecture === null && !enCours && !perdu) {
      lecture = { titre: "Lecture de vos pièces en cours", ouverture: "encours", tri: "avenir", calcul: "avenir" };
      dessinerLaReponse();
    }
    var lus = Array.prototype.map.call(liste, function (f) {
      return f.arrayBuffer().then(
        function (o) { return sortir(f.name, o, 0); },
        function (e) { avis("Le fichier " + f.name + " ne se lit pas : " + texteDErreur(e)); return []; }
      );
    });
    Promise.all(lus).then(function (neufs) {
      [].concat.apply([], neufs).forEach(function (n) {
        // Deux fichiers du même nom (deux employeurs) restent deux fichiers.
        var nom = n.nom, k = 2;
        var point = nom.lastIndexOf(".");
        var base = point > 0 ? nom.slice(0, point) : nom, ext = point > 0 ? nom.slice(point) : "";
        while (fichiers.some(function (f) { return f.nom === nom; })) nom = base + " (" + k++ + ")" + ext;
        fichiers.push({ nom: nom, octets: n.octets });
      });
      aPoser = true;
      deposees = true;
      garderFichiers();
      calculer();
    }).catch(function (e) {
      if (!enCours) {
        lecture = null;
        dessinerLaReponse();
      }
      avis("Défaut du logiciel : les pièces déposées ne se posent pas (" + texteDErreur(e) + ").");
    });
  }

  function retirerFichier(nom) {
    fichiers = fichiers.filter(function (f) { return f.nom !== nom; });
    quandMeme = quandMeme.filter(function (n) { return n !== nom; });
    delete luesSurImage[nom];
    delete imagesDesPages[nom];
    delete reconnaissanceRatee[nom];
    if (pieceDemandee === nom) pieceDemandee = null;
    aPoser = true;
    garderFichiers();
    calculer();
  }

  // ---------------------------------------------------------------- ce que l'onglet garde

  // Recharger la page par mégarde (sur un téléphone, d'un geste) ne perd rien (Léandre, 27/11/2026 : « tu fais
  // actualiser sans faire exprès et hop, tu perds tout ») : la saisie et les pièces se gardent dans l'onglet
  // (`sessionStorage`, que le navigateur efface avec lui). Des pièces trop lourdes pour lui restent tant que la page
  // est ouverte, et le dépôt le dit. La saisie garde la forme de la charge de la route : quand cette forme change, le nom
  // change, et une saisie gardée sous l'ancienne forme n'est plus reprise (la route la refuserait en bloc).
  var GARDE = "puppetpaie-droits-saisie";
  var GARDE_FICHIERS = "puppetpaie-droits-bulletins";
  var gardeRatee = null;

  function garder() {
    try {
      sessionStorage.setItem(GARDE, JSON.stringify({ saisie: saisie, quandMeme: quandMeme }));
    } catch (e) {
      gardeRatee = "Si vous rechargez la page, ce que vous avez saisi sera perdu.";
    }
  }

  function enBase64(octets) {
    var o = new Uint8Array(octets), s = "";
    for (var k = 0; k < o.length; k += 0x8000) s += String.fromCharCode.apply(null, o.subarray(k, k + 0x8000));
    return btoa(s);
  }

  function deBase64(texte) {
    var s = atob(texte), o = new Uint8Array(s.length);
    for (var k = 0; k < s.length; k++) o[k] = s.charCodeAt(k);
    return o.buffer;
  }

  function garderFichiers() {
    try {
      sessionStorage.setItem(GARDE_FICHIERS, JSON.stringify(fichiers.map(function (f) { return { nom: f.nom, octets: enBase64(f.octets) }; })));
      gardeRatee = null;
    } catch (e) {
      try { sessionStorage.removeItem(GARDE_FICHIERS); } catch (e2) { /* le message ci-dessous le dit déjà */ }
      gardeRatee = "Si vous rechargez la page, redéposez vos bulletins.";
    }
  }

  // Ce que l'onglet gardait, repris au chargement de la page. Ce qui ne se relit pas se dit, et la page repart vide.
  function reprendre() {
    var g, f;
    try {
      g = sessionStorage.getItem(GARDE);
      f = sessionStorage.getItem(GARDE_FICHIERS);
    } catch (e) {
      return;
    }
    try {
      if (g) {
        saisie = JSON.parse(g).saisie || {};
        quandMeme = JSON.parse(g).quandMeme || [];
      }
      if (f) {
        fichiers = JSON.parse(f).map(function (x) { return { nom: x.nom, octets: deBase64(x.octets) }; });
        aPoser = fichiers.length > 0;
        deposees = aPoser;
      }
    } catch (e) {
      saisie = {};
      fichiers = [];
      aPoser = false;
      deposees = false;
      try { sessionStorage.removeItem(GARDE); sessionStorage.removeItem(GARDE_FICHIERS); } catch (e2) { /* rien à effacer */ }
      avis("Ce que la page gardait de votre dernière visite ne se relit pas : elle repart vide (" + texteDErreur(e) + ").");
    }
  }

  // DÉPOSER N'IMPORTE OÙ (la maquette de Léandre, 06/12/2026) : pendant qu'on glisse des fichiers au-dessus de la page,
  // toute la fenêtre devient la zone de dépôt (le voile `#lacher`), et les lâcher n'importe où les ajoute, comme la zone
  // du dépôt. Un fichier lâché ne fait donc jamais quitter la page (le navigateur l'ouvrirait à sa place). Le voile ne
  // vient que pour un glisser qui porte des fichiers, et ne part que quand le glisser quitte la fenêtre ou s'annule (une
  // sortie vers aucun élément : `relatedTarget` vide) : passer d'un élément de la page à un autre, ou un élément
  // redessiné sous le curseur, ne le fait ni clignoter ni rester.
  function porteDesFichiers(e) {
    return !!e.dataTransfer && Array.prototype.indexOf.call(e.dataTransfer.types || [], "Files") >= 0;
  }
  function voileDeDepot(montre) {
    var v = $("lacher");
    if (v) v.classList.toggle("visible", montre);
  }
  document.addEventListener("dragenter", function (e) {
    if (!porteDesFichiers(e)) return;
    e.preventDefault();
    voileDeDepot(true);
  });
  document.addEventListener("dragleave", function (e) {
    if (!e.relatedTarget) voileDeDepot(false);
  });
  document.addEventListener("dragover", function (e) {
    e.preventDefault();
    if (porteDesFichiers(e)) e.dataTransfer.dropEffect = "copy";
  });
  document.addEventListener("drop", function (e) {
    e.preventDefault();
    voileDeDepot(false);
    if (e.dataTransfer && e.dataTransfer.files.length) ajouterFichiers(e.dataTransfer.files);
  });

  // La charge : ce qui est saisi dans les cases que la route a rendues, et rien d'autre ; une case vide n'y est pas, une
  // rangée vide non plus (chaque rangée, ses parties remplies). `envoi` : pour chaque case en rangées, la rangée saisie
  // que porte chaque rang envoyé (la route nomme une rangée par son rang dans la charge).
  function charge() {
    var c = {}, envoi = {};
    rendues.forEach(function (cle) {
      var v = saisie[cle];
      if (cle === "cherche" && v === chercheSansDire) return;
      if (Array.isArray(v)) {
        var rangees = [], rangs = [];
        v.forEach(function (r, n) {
          var o = {};
          Object.keys(r).forEach(function (k) { if (r[k] !== "" && r[k] !== null && r[k] !== false) o[k] = r[k]; });
          if (Object.keys(o).length) { rangees.push(o); rangs.push(n); }
        });
        if (rangees.length) c[cle] = rangees;
        envoi[cle] = rangs;
      } else if (v !== "" && v !== null && v !== undefined) {
        c[cle] = v;
      }
    });
    // Les mots reconnus sur les pièces en image encore déposées (`lu_sur_image`).
    var lues = fichiers.filter(function (f) { return luesSurImage[f.nom]; }).map(function (f) { return luesSurImage[f.nom]; });
    if (lues.length) c.lu_sur_image = lues;
    var aCompter = quandMeme.filter(function (n) { return fichiers.some(function (f) { return f.nom === n; }); });
    if (aCompter.length) c.compter_quand_meme = aCompter;
    return { charge: c, envoi: envoi };
  }

  // ---------------------------------------------------------------- les pièces en image
  //
  // UNE PIÈCE QUE LA ROUTE DIT EN IMAGE (`sur_image` : un PDF scanné, une photo) se lit dans l'onglet, comme on rend une
  // image : chaque page est dessinée (pdf.js pour un PDF, le navigateur pour une photo), ses mots sont reconnus
  // (tesseract.js), et la page les envoie tels quels à la route (`lu_sur_image` : la taille de l'image, chaque mot et sa
  // boîte). C'est la route qui les lit, et qui seule en prend quelque chose (droits_des_pieces.rs) : la page n'en tire
  // rien. La reconnaissance est celle du site (reconnaissance.js, `Reconnaissance`), que la page d'un contrat prend aussi.

  // Les mots reconnus, par fichier déposé : { fichier, pages: [{ largeur, hauteur, mots }] } ; et l'image de ses pages,
  // réduite (`reconnaitre`).
  var luesSurImage = {};
  var imagesDesPages = {};
  // Les fichiers où la reconnaissance a échoué (elle ne se relance pas d'elle-même).
  var reconnaissanceRatee = {};

  // Les mots reconnus sur le fichier, page par page, tels que la route les lit (`Reconnaissance.reconnaitre`), `page`
  // appelé à chaque page reconnue. L'image de chaque page se garde, réduite de moitié, pour en montrer les bouts que la
  // route dit à vérifier.
  function reconnaitre(f, page) {
    return Reconnaissance.reconnaitre(f, page).then(function (lu) {
      imagesDesPages[f.nom] = lu.images;
      return lu.pages;
    });
  }

  // LE BOUT D'UNE PAGE EN IMAGE que la route dit à vérifier (`a_verifier` d'une pièce : la page, la boîte en pixels de
  // l'image reconnue) : découpé de l'image gardée, dans un canevas ; aucun quand la page n'est pas gardée.
  function boutDImage(fichier, page, boite) {
    var p = (imagesDesPages[fichier] || [])[page - 1];
    if (!p || !boite) return null;
    var e = p.echelle;
    var x = Math.round(boite[0] * e), y = Math.round(boite[1] * e);
    var l = Math.max(1, Math.round((boite[2] - boite[0]) * e)), h = Math.max(1, Math.round((boite[3] - boite[1]) * e));
    var c = el("canvas");
    c.width = l;
    c.height = h;
    c.getContext("2d").drawImage(p.image, x, y, l, h, 0, 0, l, h);
    return c;
  }

  // Les pièces de la réponse `d` que la route dit en image (`sur_image`, leur nombre de pages) et que la page n'a pas
  // encore reconnues, ni échoué à reconnaître : { f, pages }.
  function imagesALire(d) {
    var a = [];
    piecesDe(d).forEach(function (p) {
      if (!p.sur_image || luesSurImage[p.fichier] || reconnaissanceRatee[p.fichier]) return;
      var f = fichiers.filter(function (x) { return x.nom === p.fichier; })[0];
      if (f) a.push({ f: f, pages: p.sur_image });
    });
    return a;
  }

  // Les pièces que la route rend, dans son ordre.
  function piecesDe(d) {
    var l = [];
    d.ecran.forEach(function (b) { if (b.est === "pieces") l = l.concat(b.pieces); });
    return l;
  }

  // Les images `a` se reconnaissent toutes, l'une après l'autre (une à la fois : chaque page prend la mémoire d'une
  // grande image), sans rappeler la route entre deux ; la case de la réponse suit les pièces et les pages faites. Une
  // reconnaissance qui échoue se dit dans l'avis et ne se relance pas ; les autres continuent.
  function lireLesImages(a) {
    var im = lecture.images;
    var suite = Promise.resolve(), faites = 0;
    a.forEach(function (x) {
      suite = suite.then(function () {
        if (fichiers.indexOf(x.f) < 0) return;
        var dansLaPiece = 0;
        return reconnaitre(x.f, function () {
          dansLaPiece++;
          im.page = Math.min(faites + dansLaPiece, im.pages);
          dessinerLaReponse();
        }).then(function (pages) {
          if (fichiers.indexOf(x.f) >= 0) luesSurImage[x.f.nom] = { fichier: x.f.nom, pages: pages };
        }, function (e) {
          reconnaissanceRatee[x.f.nom] = true;
          avis("Le texte de " + x.f.nom + " n'a pas pu être reconnu dans ce navigateur : " + texteDErreur(e));
        });
      }).then(function () {
        faites += x.pages;
        im.faites++;
        im.page = Math.min(faites, im.pages);
        dessinerLaReponse();
      });
    });
    return suite;
  }

  // ---------------------------------------------------------------- le calcul

  var enCours = false;
  var encore = false;
  // La pièce dont on vient de demander « Compter quand même » : la lecture qui part la nomme.
  var pieceDemandee = null;

  // LA LECTURE EN COURS (la maquette de Léandre, 06/12/2026) : tant que des pièces se lisent, la case de la réponse
  // la dit sous le compteur, à la place de ce qui reste à remplir ; aucune : rien n'est en cours. Chacune de ses étapes a
  // son état (`fait`, `encours`, `avenir`) : `titre`, `ouverture` (les fichiers
  // déposés qui s'ouvrent, puis leur nombre), `tri` (la route trie les pièces, puis { lues, aLire }), `piece` (la pièce
  // qu'on demande de compter quand même : { nom, etat }), `images` (les pièces scannées qui se reconnaissent : { n,
  // faites, pages, page }), `calcul` (le calcul des heures).
  var lecture = null;
  // Un calcul que la personne a demandé se fait attendre : le signe d'attente, dans le coin de la réponse.
  var demande = false;
  // La réponse d'un premier appel de la lecture : le compteur la montre pendant que les images se reconnaissent.
  var reponseProvisoire = null;

  // La lecture qui part, d'après ce qui l'a demandée : des pièces déposées, une pièce à compter quand même ; aucune pour
  // un simple calcul.
  function nouvelleLecture() {
    if (deposees) return { titre: "Lecture de vos pièces en cours", ouverture: fichiers.length, tri: "encours", calcul: "avenir" };
    if (pieceDemandee !== null) return { titre: "Lecture de la pièce en cours", piece: { nom: pieceDemandee, etat: "encours" }, calcul: "avenir" };
    return null;
  }

  function nombreDe(n, un, plusieurs) {
    return n + " " + (n > 1 ? plusieurs : un);
  }

  // Les étapes de la lecture `l`, dans l'ordre : chacune son texte, son état, et la barre de ce qui en est fait quand
  // elle en a une.
  function etapesDeLaLecture(l) {
    var e = [];
    if (l.ouverture !== undefined) {
      e.push(typeof l.ouverture === "number"
        ? { texte: "Ouverture des fichiers : " + nombreDe(l.ouverture, "pièce", "pièces"), etat: "fait" }
        : { texte: "Ouverture des fichiers", etat: l.ouverture });
    }
    if (l.tri !== undefined) {
      e.push(typeof l.tri === "object"
        ? { texte: "Tri : " + nombreDe(l.tri.lues, "pièce lue", "pièces lues") + ", " + nombreDe(l.tri.aLire, "scannée à lire", "scannées à lire"), etat: "fait" }
        : { texte: "Tri", etat: l.tri });
    }
    if (l.piece) e.push({ texte: l.piece.nom, etat: l.piece.etat });
    if (l.images) {
      var im = l.images;
      e.push({
        texte: l.piece && im.n === 1 ? "Lecture des pages" : "Lecture des pièces scannées : " + im.faites + " sur " + im.n,
        etat: im.etat,
        barre: im.etat === "encours" ? { part: im.pages ? 100 * im.page / im.pages : 0, texte: "page " + im.page + " sur " + im.pages } : null
      });
    }
    e.push({ texte: "Calcul", etat: l.calcul });
    return e;
  }

  // Après le premier appel d'une lecture, les images `a` à reconnaître : le tri (ou la pièce demandée) est fait, et la
  // lecture des images commence.
  function lireEnsuite(d, a) {
    if (lecture === null) lecture = {};
    if (lecture.tri !== undefined && typeof lecture.tri !== "object") lecture.tri = { lues: piecesDe(d).length - a.length, aLire: a.length };
    if (lecture.piece) lecture.piece.etat = "fait";
    lecture.images = { n: a.length, faites: 0, pages: a.reduce(function (s, x) { return s + x.pages; }, 0), page: 0, etat: "encours" };
    lecture.calcul = "avenir";
  }

  // UN TOUR DE LA LECTURE : la route ; si elle dit des pièces en image que la page n'a pas encore reconnues, elles se
  // reconnaissent toutes, puis la route encore, tant qu'elle en dit (les mots d'une image ne changent pas quelles pièces
  // sont en image : un seul tour, d'ordinaire). Rendu : la dernière réponse, et la charge qui l'a demandée.
  function tour() {
    var x = charge();
    return route("droits-des-pieces", x.charge).then(function (r) {
      if (!(r.ok && r.resultat)) return { r: r, x: x };
      var a = imagesALire(r.resultat);
      if (!a.length) return { r: r, x: x };
      reponseProvisoire = r.resultat.ecran.filter(function (b) { return b.est === "reponse"; })[0] || null;
      lireEnsuite(r.resultat, a);
      dessinerLaReponse();
      return lireLesImages(a).then(function () {
        // Le moteur perdu pendant la reconnaissance, ou aucune image reconnue (échouées, retirées) : la route n'a rien
        // de neuf à lire, sa réponse est celle-ci.
        if (perdu || !a.some(function (y) { return luesSurImage[y.f.nom]; })) return { r: r, x: x };
        lecture.images.etat = "fait";
        lecture.calcul = "encours";
        dessinerLaReponse();
        return tour();
      });
    });
  }

  // LE CALCUL : une lecture, le moins d'appels possible. Pendant qu'elle court, seule la case de la réponse bouge (le
  // compteur, la lecture) ; le reste de l'écran reste tel qu'il était, et tout se redessine d'un coup quand elle finit.
  // Elle finit toujours : sur la réponse, un refus ou une erreur. Ce qui change pendant ce temps (une case, une pièce)
  // fait repartir une lecture à sa suite.
  function calculer() {
    garder();
    if (perdu) return;
    demande = true;
    if (enCours) { encore = true; dessinerLaReponse(); return; }
    if (!pret) {
      lecture = nouvelleLecture();
      dessinerLaReponse();
      return;
    }
    partir();
  }

  function partir() {
    enCours = true;
    encore = false;
    lecture = nouvelleLecture();
    // Des pièces déposées avant que la route nomme leur dossier attendent : la lecture qui les posera les ouvre encore.
    if (dossier !== null) deposees = false;
    pieceDemandee = null;
    reponseProvisoire = null;
    dessinerLaReponse();
    var suite = Promise.resolve();
    if (aPoser && dossier !== null) {
      aPoser = false;
      suite = poser(dossier).then(function (ok) {
        if (!ok) avis("Les pièces ne se sont pas posées sur le disque du logiciel : le dossier " + dossier + " n'est pas mes-pieces de l'installation, ou n'existe pas. C'est un défaut du logiciel.");
      });
    }
    var finir = function () {
      lecture = null;
      reponseProvisoire = null;
      demande = encore;
    };
    // Une erreur, où qu'elle tombe, se dit dans l'avis et ne fige rien : la lecture finit, le calcul suivant part.
    suite.then(tour).then(function (fin) {
      var r = fin.r;
      finir();
      if (r.ok && r.resultat) {
        montrer(r.resultat, fin.x.envoi, false, fin.x.charge);
      } else if (r.refus) {
        redessiner();
        montrerRefus(r.refus.phrase);
      } else {
        throw new Error("réponse du moteur sans résultat ni refus : " + JSON.stringify(r));
      }
    }).catch(function (e) {
      finir();
      redessiner();
      avis("Défaut du logiciel : " + texteDErreur(e));
    }).then(function () {
      enCours = false;
      // Des pièces déposées avant que la route ait nommé leur dossier se posent maintenant.
      if (encore || (aPoser && dossier !== null)) calculer();
    });
  }

  // ---------------------------------------------------------------- les cases que la route rend

  // Une valeur que la route rend, telle qu'elle l'écrit ; vide, rien.
  function texteDe(v) {
    return v === null || v === undefined ? "" : String(v);
  }

  // Une rangée vide d'une case : chaque partie vide.
  function rangeeVide(c) {
    var o = {};
    c.parties.forEach(function (p) { o[p.cle] = p.forme === "oui_non" ? false : ""; });
    return o;
  }

  // La valeur de départ d'une case, quand rien n'est encore saisi : celle que la route y dit.
  function depart(c) {
    if (c.forme === "rangees") {
      return (c.valeur || []).map(function (r) {
        var o = {};
        c.parties.forEach(function (p) { o[p.cle] = p.forme === "oui_non" ? r[p.cle] === true : texteDe(r[p.cle]); });
        return o;
      });
    }
    return texteDe(c.valeur);
  }

  // UNE CASE SIMPLE, par sa forme : une date, un montant ou un nombre tapé, oui-non coché, un choix dans une liste
  // déroulante (une liste fermée, `choix`, ou des choix que la route rend, `choix_rendu`). `propose` : ce que la route
  // prend pour la case vide (`prerempli`), montré tant que rien n'est choisi.
  function champ(forme, choix, valeur, changer, id, propose) {
    var i;
    if (forme === "choix_rendu" || forme === "choix") {
      i = el("select");
      i.append(el("option", null, ""));
      (choix || []).forEach(function (x) {
        var o = el("option", null, x.libelle);
        o.value = x.code;
        i.append(o);
      });
      i.value = valeur === "" && propose ? propose : valeur;
      i.addEventListener("change", function () { changer(i.value); });
    } else if (forme === "oui_non") {
      i = el("input");
      i.type = "checkbox";
      i.checked = valeur === true;
      i.addEventListener("change", function () { changer(i.checked); });
    } else if (forme === "date" || forme === "date_ou_jour_et_mois") {
      return champDate(valeur, changer, id);
    } else {
      i = el("input");
      i.type = "text";
      if (forme === "montant" || forme === "nombre") i.inputMode = "decimal";
      i.value = valeur;
      i.addEventListener("change", function () { changer(i.value.trim()); });
    }
    if (id) i.id = id;
    return i;
  }

  // UNE DATE se lit JJ/MM/AAAA, comme en France, quelle que soit la langue du téléphone (retour R-BD9FBD : le calendrier
  // « s'affiche à l'envers ») ; la toucher ouvre le calendrier du navigateur, gardé caché derrière elle, et elle se tape
  // aussi (là où le navigateur ne sait pas ouvrir son calendrier). La valeur saisie reste celle que la route lit, AAAA-MM-JJ ;
  // un texte qui n'est pas une date part tel quel, et la route dit quoi corriger.
  function enClair(iso) {
    var m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
    return m ? m[3] + "/" + m[2] + "/" + m[1] : iso;
  }

  function enIso(texte) {
    // « 15/03/2026 », « 15.3.2026 », ou les huit chiffres seuls, « 15032026 » (un clavier de chiffres n'a pas de barre).
    var m = /^(\d{1,2})[\/.\- ](\d{1,2})[\/.\- ](\d{4})$/.exec(texte) || /^(\d{2})(\d{2})(\d{4})$/.exec(texte);
    if (!m) return texte;
    var deux = function (x) { return x.length === 1 ? "0" + x : x; };
    return m[3] + "-" + deux(m[2]) + "-" + deux(m[1]);
  }

  function champDate(valeur, changer, id) {
    var s = el("span", "date");
    var i = el("input");
    i.type = "text";
    i.placeholder = "JJ/MM/AAAA";
    i.autocomplete = "off";
    i.value = enClair(valeur);
    if (id) i.id = id;
    var cal = el("input", "natif");
    cal.type = "date";
    cal.tabIndex = -1;
    cal.setAttribute("aria-hidden", "true");
    // Avec une souris, la case se tape : un calendrier ouvert au clic prendrait les touches, et ce qu'on tape après un
    // clic se perdrait (le rapport d'essai du 04/12/2026, reproduit en Playwright). Au doigt, le toucher ouvre le
    // calendrier ; refermé sans date, le toucher suivant ouvre le clavier (des chiffres), et la case se tape. Une date
    // prise ou tapée rend le calendrier au toucher suivant. Un navigateur qui n'ouvre pas le calendrier rend le clavier.
    var auDoigt = window.matchMedia && window.matchMedia("(pointer: coarse)").matches;
    if (auDoigt && typeof cal.showPicker === "function") {
      i.inputMode = "none";
      var calendrierOuvert = false;
      // Le clavier ne s'ouvre qu'en reprenant la case avec sa nouvelle forme de saisie.
      var auClavier = function () {
        i.inputMode = "numeric";
        i.blur();
        i.focus();
      };
      i.addEventListener("click", function () {
        if (i.inputMode !== "none") return;
        if (calendrierOuvert) {
          auClavier();
          return;
        }
        cal.value = /^\d{4}-\d{2}-\d{2}$/.test(enIso(i.value)) ? enIso(i.value) : "";
        try {
          cal.showPicker();
          calendrierOuvert = true;
        } catch (e) {
          auClavier();
        }
      });
      // Une date prise au calendrier, ou tapée : le toucher suivant rouvre le calendrier.
      var rendreLeCalendrier = function () {
        calendrierOuvert = false;
        i.inputMode = "none";
      };
      cal.addEventListener("change", rendreLeCalendrier);
      i.addEventListener("change", rendreLeCalendrier);
    } else {
      i.inputMode = "numeric";
    }
    cal.addEventListener("change", function () {
      i.value = enClair(cal.value);
      changer(cal.value);
    });
    i.addEventListener("change", function () { changer(enIso(i.value.trim())); });
    s.append(i, cal);
    return s;
  }

  // Le bouton qui retire la rangée `n` de la case `cle` (`libelle`, celui de la route ; son nom, avec le rang). Les rangs
  // envoyés qui la suivent reculent d'un cran, pour que chaque rangée rendue retrouve la sienne.
  function boutonRetirer(cle, libelle, n, signe) {
    var b = el("button", signe ? "croix" : "lien retirer", signe || libelle);
    if (signe) b.title = libelle;
    b.type = "button";
    b.setAttribute("aria-label", libelle + " " + (n + 1));
    b.addEventListener("click", function () {
      saisie[cle].splice(n, 1);
      paieOuverte = null;
      if (envoiRendu[cle]) {
        envoiRendu[cle] = envoiRendu[cle].map(function (k) { return k === n ? -1 : k > n ? k - 1 : k; });
      }
      redessiner();
      calculer();
    });
    return b;
  }

  // Le bouton qui ajoute une rangée vide à la case `c` (`libelle`, celui de la route).
  function boutonAjouter(c, libelle) {
    var b = el("button", null, libelle);
    b.type = "button";
    b.addEventListener("click", function () {
      saisie[c.cle].push(rangeeVide(c));
      redessiner();
    });
    return b;
  }

  // LE « i » (la maquette de Léandre, 26/12/2026 : « Les gens, s'ils veulent plus d'informations, ils en ont plus. Sinon, ils
  // peuvent lire rapidement ») : le bouton, et la boîte qu'il ouvre dessous et referme (`contenu`, ses enfants). Ouvert, il
  // le reste d'un calcul à l'autre.
  var iOuverts = {};
  function leI(nom, sujet, contenu) {
    var boite = el("div", "bulle" + (iOuverts[nom] ? "" : " cache"));
    boite.id = "i-" + nom;
    contenu.forEach(function (x) { boite.append(x); });
    var b = el("button", "i", "i");
    b.type = "button";
    b.id = "ouvre-" + boite.id;
    b.setAttribute("aria-label", "En savoir plus : " + sujet);
    b.setAttribute("aria-controls", boite.id);
    b.setAttribute("aria-expanded", iOuverts[nom] ? "true" : "false");
    b.addEventListener("click", function () {
      iOuverts[nom] = !iOuverts[nom];
      boite.classList.toggle("cache", !iOuverts[nom]);
      b.setAttribute("aria-expanded", iOuverts[nom] ? "true" : "false");
    });
    return { bouton: b, boite: boite };
  }

  // CE QUE LA PERSONNE CHERCHE, en tête : ses choix côte à côte, celui qu'on lit en bleu. Ce qui est saisi pour l'autre se
  // garde ; une rangée restée vide ne le suit pas.
  function choixEnTete(c) {
    var g = el("div", "choix-en-tete");
    g.setAttribute("role", "group");
    g.setAttribute("aria-label", c.libelle);
    c.choix.forEach(function (x) {
      var b = el("button", null, x.libelle);
      b.type = "button";
      b.id = "case-" + c.cle + "-" + x.code;
      b.setAttribute("aria-pressed", saisie[c.cle] === x.code ? "true" : "false");
      b.addEventListener("click", function () {
        if (saisie[c.cle] === x.code) return;
        saisie[c.cle] = x.code;
        paieOuverte = null;
        iOuverts = {};
        if (saisie.periodes) {
          saisie.periodes = saisie.periodes.filter(remplie);
          envoiRendu.periodes = [];
        }
        redessiner();
        calculer();
      });
      g.append(b);
    });
    return g;
  }

  // Une rangée où quelque chose est saisi.
  function remplie(r) {
    return Object.keys(r).some(function (k) { return r[k] !== "" && r[k] !== null && r[k] !== false; });
  }

  function dessinerCase(c) {
    if (c.cle === "cherche") return choixEnTete(c);
    var bloc = el("div", "case");
    var id = "case-" + c.cle;
    if (c.forme !== "rangees") {
      var l = el("label", null, c.libelle);
      l.htmlFor = id;
      bloc.append(l);
      if (c.aide) {
        var i = leI(c.cle, c.libelle, c.aide.split("\n").map(function (p) { return el("p", null, p); }).concat(c.lire ? [liens(c.lire)] : []));
        var tete = el("div", "tete");
        tete.append(l, i.bouton);
        bloc.append(tete, i.boite);
      }
      bloc.append(champ(c.forme, c.choix, saisie[c.cle], function (v) { saisie[c.cle] = v; calculer(); }, id, texteDe(c.prerempli)));
      (c.dit || []).forEach(function (d) { bloc.append(el("p", "aide", d)); });
      return bloc;
    }
    bloc.append(el("div", "libelle", c.libelle));
    (c.dit || []).forEach(function (d) { bloc.append(el("p", "aide", d)); });
    saisie[c.cle].forEach(function (r, n) {
      var ligne = el("div", "rangee");
      c.parties.forEach(function (p) {
        var cellule = el("div", p.forme === "oui_non" ? "oui-non" : null);
        var idp = id + "-" + n + "-" + p.cle;
        var lp = el("label", null, p.libelle);
        lp.htmlFor = idp;
        var i = champ(p.forme, p.choix, r[p.cle], function (v) { r[p.cle] = v; calculer(); }, idp);
        if (p.forme === "oui_non") { cellule.append(i, lp); } else { cellule.append(lp, i); }
        ligne.append(cellule);
      });
      if (c.retirer) ligne.append(boutonRetirer(c.cle, c.retirer, n));
      bloc.append(ligne);
    });
    if (c.ajouter) bloc.append(boutonAjouter(c, c.ajouter));
    return bloc;
  }

  // ---------------------------------------------------------------- ce que la route dit

  // UN TABLEAU QUE LA ROUTE REND (`socle::ecran::TableauRendu`) : ses colonnes (à droite), ses rangées de cellules déjà
  // dites (vide : rien), les totaux en gras.
  function tableau(t) {
    var table = el("table");
    var classe = function (c) { return c.a_droite ? "n" : null; };
    var tr = el("tr");
    t.colonnes.forEach(function (c) { tr.append(el("th", classe(c), c.libelle)); });
    var tete = el("thead");
    tete.append(tr);
    table.append(tete);
    var corps = el("tbody");
    t.rangees.forEach(function (g) {
      var r = el("tr", g.sorte === "ligne" ? null : "total");
      g.cellules.forEach(function (v, i) { r.append(el("td", classe(t.colonnes[i]), v)); });
      corps.append(r);
    });
    table.append(corps);
    var d = el("div", "tableau");
    d.append(table);
    return d;
  }

  function liste(phrases) {
    var ul = el("ul", "phrases");
    phrases.forEach(function (p) { ul.append(el("li", null, p)); });
    return ul;
  }

  // LA RÉPONSE, en tête, la même boîte dès l'ouverture : son nom, quand la route le dit (les pièces portent plusieurs
  // personnes), les heures (ou ce qu'il y a à faire, ou ce qui manque, ou le droit à une indemnité), le montant, en petit
  // ce qui les explique, la barre de la part faite quand la route la dit ; sa couleur, celle que la route dit ; son « i » : le
  // calcul et ses textes. Dessous, ce qui reste à remplir
  // (`attend`), ou, pendant une lecture, la lecture en cours : rien d'orange n'arrive avant qu'elle finisse. Dans son coin,
  // le signe d'attente d'un calcul demandé.
  // TANT QUE RIEN N'EST COMPTÉ, la réponse et le dépôt disent la même chose : une seule boîte, celle où l'on dépose
  // (`depot`), porte la phrase de la réponse (`reuni`).
  var caseReponse = null, reuni = false;
  function seReunit(blocs) {
    return !lecture && blocs.some(function (b) { return b.est === "reponse" && b.heures === aFaire; })
      && blocs.some(function (b) { return b.est === "depot"; }) && !blocs.some(function (b) { return b.est === "pieces"; });
  }
  function leSigne() { return demande && !lecture ? el("span", "temoin") : null; }
  function reponse(p) {
    var r = el("section", "reponse " + p.couleur);
    caseReponse = r;
    if (p.nom) r.append(el("h2", null, p.nom));
    var heures = el("p", "heures", p.heures), montant = p.allocation ? el("p", "allocation", p.allocation) : null;
    // Les bulletins sont déposés, et rien n'est encore compté : la lecture seule, sans redire de les déposer.
    if (!lecture || p.heures !== aFaire) {
      r.append(heures);
      if (montant) r.append(montant);
      if (p.sous) r.append(el("p", "sous", p.sous));
    }
    if (p.part !== undefined && p.part !== null) {
      var b = el("div", "barre");
      var f = el("i");
      f.style.width = Math.max(0, Math.min(100, parseFloat(p.part))) + "%";
      b.append(f);
      r.append(b);
    }
    if (p.i) {
      var i = leI("reponse", "le calcul", [liste(p.i.dit)].concat(p.i.textes ? [textes(p.i.textes)] : []));
      (montant || heures).append(" ", i.bouton);
      r.append(i.boite);
    }
    if (leSigne()) r.append(leSigne());
    if (lecture) r.append(laLecture(lecture));
    else if (p.attend) r.append(el("p", "attend", p.attend));
    return r;
  }

  // LA LECTURE EN COURS, dans la case de la réponse : son titre, puis chaque étape (faite : sa coche ; en cours : le
  // signe d'attente, et sa barre quand elle en a une ; à venir : un point).
  function laLecture(l) {
    var d = el("div", "lecture");
    if (l.titre) d.append(el("p", "titre", l.titre));
    var ul = el("ul");
    etapesDeLaLecture(l).forEach(function (e) {
      var li = el("li", e.etat);
      li.append(el("i"), el("span", null, e.texte));
      if (e.barre) {
        var a = el("div", "avancee");
        var b = el("div", "barre");
        var f = el("i");
        f.style.width = Math.max(0, Math.min(100, e.barre.part)) + "%";
        b.append(f);
        a.append(b, el("span", null, e.barre.texte));
        li.append(a);
      }
      ul.append(li);
    });
    d.append(ul);
    return d;
  }

  // La case de la réponse seule, redessinée (le compteur, la lecture) : le reste de l'écran ne bouge pas.
  function dessinerLaReponse() {
    if (!dernier || !caseReponse || !caseReponse.isConnected) return;
    var b = dernier.ecran.filter(function (x) { return x.est === "reponse"; })[0];
    if (!b) return;
    if (reuni !== seReunit(blocsMontres())) { redessiner(); return; }
    if (reuni) {
      var signe = caseReponse.querySelector(".temoin");
      if (!signe && leSigne()) caseReponse.append(leSigne());
      if (signe && !leSigne()) signe.remove();
      return;
    }
    var avant = caseReponse;
    avant.replaceWith(bloc(b));
  }

  // L'ALLOCATION VISÉE : sa case sur une ligne (son libellé, la case, son unité), le bouton qui la vide quand la route
  // le rend, et la réponse de la route quand elle est remplie.
  function visee(b) {
    var c = b.case, id = "case-" + c.cle;
    var s = el("section", "visee");
    var ligne = el("div", "ligne");
    var l = el("label", null, c.libelle);
    l.htmlFor = id;
    ligne.append(l, champ(c.forme, c.choix, saisie[c.cle], function (v) { saisie[c.cle] = v; calculer(); }, id), el("span", null, b.unite));
    if (b.reinitialiser) {
      var vider = el("button", "lien", b.reinitialiser);
      vider.type = "button";
      vider.addEventListener("click", function () { saisie[c.cle] = ""; redessiner(); calculer(); });
      ligne.append(vider);
    }
    s.append(ligne);
    if (b.reponse) s.append(el("p", null, b.reponse));
    return s;
  }

  // LES TEXTES D'UN CALCUL, repliés : les mots de chacun, et son lien.
  function textes(t) {
    return replie("textes", t.lire.map(function (x) {
      var p = el("p", "aide", x.mots + " ");
      p.append(lienDehors(x.libelle, x.adresse));
      return p;
    }), t.libelle);
  }

  // Des textes à lire, l'un après l'autre.
  function liens(lire) {
    var p = el("p", "aide");
    lire.forEach(function (x, i) { p.append(i ? ", " : "", x.adresse ? lienDehors(x.libelle, x.adresse) : x.libelle); });
    return p;
  }

  // Un lien vers un texte, dans un nouvel onglet.
  function lienDehors(libelle, adresse) {
    var a = el("a", null, libelle);
    a.href = adresse;
    a.target = "_blank";
    a.rel = "noopener";
    return a;
  }

  // UN CALCUL EN LIGNES que la route rend : chaque ligne [quoi, valeur], puis le total, en gras.
  function calcul(c) {
    var g = el("div", "calcul");
    c.lignes.forEach(function (l) { g.append(el("span", null, l[0]), el("span", "n", l[1])); });
    g.append(el("span", "tot", c.total[0]), el("span", "n tot", c.total[1]));
    return g;
  }

  // LES BARRES DES MOIS : le salaire brut (vert) sous le chômage (bleu), chaque mois. L'échelle est celle du dessin :
  // la plus haute barre touche le haut.
  function barres(liste) {
    var NS = "http://www.w3.org/2000/svg";
    var svg = document.createElementNS(NS, "svg");
    svg.setAttribute("viewBox", "0 0 640 250");
    svg.setAttribute("class", "barres");
    svg.setAttribute("role", "img");
    svg.setAttribute("aria-label", "Chômage et salaire brut, mois par mois");
    var n = function (nom, a, t) {
      var x = document.createElementNS(NS, nom);
      Object.keys(a).forEach(function (k) { x.setAttribute(k, a[k]); });
      if (t !== undefined) x.textContent = t;
      svg.append(x);
    };
    var nombre = function (v) { return v === null || v === undefined ? 0 : parseFloat(v); };
    var haut = 1;
    liste.forEach(function (m) { haut = Math.max(haut, nombre(m.chomage) + nombre(m.salaire)); });
    var G = { g: 10, d: 630, h: 10, b: 220 }, w = (G.d - G.g) / Math.max(liste.length, 1);
    var Y = function (v) { return G.b - (G.b - G.h) * v / haut; };
    n("line", { x1: G.g, x2: G.d, y1: G.b, y2: G.b, stroke: "#E6E5E2" });
    liste.forEach(function (m, i) {
      var x = G.g + i * w + w * 0.15, l = w * 0.7, s = nombre(m.salaire), c = nombre(m.chomage);
      n("rect", { x: x, y: Y(s), width: l, height: G.b - Y(s), fill: "#1E7A46" });
      n("rect", { x: x, y: Y(s + c), width: l, height: Y(s) - Y(s + c), fill: "#2350C4" });
      n("text", { x: x + l / 2, y: G.b + 20, "text-anchor": "middle", "font-size": 13, fill: "#6E6B66" }, m.mois);
    });
    return svg;
  }

  // UN REPLI (« Le détail », « Avancé », la liste des pièces) : ouvert, il le reste d'un calcul à l'autre (le confort
  // de la main).
  var replisOuverts = {};
  function replie(nom, enfants, titre, classe) {
    var d = el("details", classe || "replie");
    d.open = replisOuverts[nom] === true;
    d.addEventListener("toggle", function () { replisOuverts[nom] = d.open; });
    d.append(typeof titre === "object" && titre ? titre : el("summary", null, titre || "Le détail"));
    enfants.forEach(function (x) { d.append(x); });
    return d;
  }

  // L'ANNÉE DE CHÔMAGE. Se voient : le chiffre sans aucun travail, la case du taux de CSG quand la route la rend, ce que
  // rapporte chaque exemple de travail (quand la route en rend), et, quand la fenêtre a du travail, les barres de
  // l'année comme la dernière et son bilan. Se replie : le compte des jours, les phrases d'aide, le détail de chaque
  // exemple, le tableau des mois et les notes. Tout est dit par la route ; la page ne choisit que ce qu'elle replie.
  function annee(b) {
    var s = el("section", "bloc annee");
    s.append(el("h2", null, b.titre));
    var st = b.sans_travail;
    s.append(el("h3", null, st.titre));
    var ch = el("div", "chiffre");
    ch.append(el("b", null, st.chiffre), el("span", null, st.sous));
    s.append(ch);
    s.append(replie("sans-travail", st.calculs.map(calcul).concat(st.aide.map(function (a) { return el("p", "aide", a); }))));
    if (b.case) s.append(dessinerCase(b.case));
    if (b.rapporte) {
      var ra = b.rapporte;
      s.append(el("h3", null, ra.titre));
      // Chaque exemple, et sous lui son détail replié : ce que son calcul ne montre pas.
      ra.exemples.forEach(function (x, i) {
        var e = el("div", "exemple");
        e.append(el("p", null, x.titre), calcul(x.calcul), replie("rapporte-" + i, [liste(x.detail)]));
        s.append(e);
      });
    }
    if (b.comme) {
      var cm = b.comme;
      s.append(el("h3", null, cm.titre));
      s.append(barres(cm.barres));
      var lg = el("div", "legende");
      var p1 = el("span"), p2 = el("span");
      p1.append(el("i", "pastille salaire"), "salaire brut");
      p2.append(el("i", "pastille chomage"), "chômage");
      lg.append(p1, p2);
      s.append(lg);
      var e = el("div", "exemple");
      e.append(calcul(cm.calcul));
      e.append(el("p", "aide", cm.bilan));
      s.append(e);
      var dedans = [el("p", "aide", cm.aide), tableau(cm.tableau)].concat(cm.dit.map(function (d) { return el("p", "aide", d); }));
      if (b.notes.length) dedans.push(liste(b.notes));
      s.append(replie("comme", dedans));
    } else if (b.notes.length) {
      s.append(replie("notes", [liste(b.notes)]));
    }
    return s;
  }

  // CE QUE COÛTE VOTRE TRAVAIL À L'EMPLOYEUR : trois graphiques (le coude, la balance, le prochain euro), dessinés des
  // points que la route rend, chacun avec la phrase que la route dit du point choisi. Le point bleu est celui des
  // bulletins (`ici`) ; toucher un graphique et glisser choisit un autre point, le même pour les trois (le confort de la
  // main : la page ne calcule rien, elle prend le point rendu le plus proche). Se replie : les notes.
  var pointDuCout = null;
  function cout(b) {
    var NS = "http://www.w3.org/2000/svg";
    var s = el("section", "bloc cout");
    s.append(el("h2", null, b.titre));
    s.append(el("p", "aide", b.suppose));
    var pts = b.points, nombre = function (v) { return v === null || v === undefined ? null : parseFloat(v); };
    if (pointDuCout === null || pointDuCout >= pts.length) pointDuCout = b.ici;
    var G = { g: 10, d: 630, h: 14, b: 220 };
    var bas = nombre(pts[0].brut), haut = nombre(pts[pts.length - 1].brut);
    var X = function (v) { return G.g + (G.d - G.g) * (v - bas) / Math.max(haut - bas, 1); };
    var dessins = [];
    var regler = function (n) { pointDuCout = n; dessins.forEach(function (f) { f(); }); };
    // Le point le plus proche de l'endroit touché.
    var proche = function (svg, e) {
      var r = svg.getBoundingClientRect();
      var x = (e.clientX - r.left) / Math.max(r.width, 1) * 640;
      var meilleur = 0, ecart = Infinity;
      pts.forEach(function (p, i) { var d = Math.abs(X(nombre(p.brut)) - x); if (d < ecart) { ecart = d; meilleur = i; } });
      return meilleur;
    };
    var graphique = function (g, legendes, classes, dessiner, phrase) {
      s.append(el("h3", null, g.titre));
      s.append(el("p", "aide", g.aide));
      var svg = document.createElementNS(NS, "svg");
      svg.setAttribute("viewBox", "0 0 640 250");
      svg.setAttribute("class", "barres glisse");
      svg.setAttribute("role", "img");
      svg.setAttribute("aria-label", g.titre);
      var n = function (nom, a, t) {
        var x = document.createElementNS(NS, nom);
        Object.keys(a).forEach(function (k) { x.setAttribute(k, a[k]); });
        if (t !== undefined) x.textContent = t;
        svg.append(x);
        return x;
      };
      var dit = el("p", "dit-du-point");
      var touche = false;
      svg.addEventListener("pointerdown", function (e) { touche = true; svg.setPointerCapture(e.pointerId); regler(proche(svg, e)); });
      svg.addEventListener("pointermove", function (e) { if (touche) regler(proche(svg, e)); });
      ["pointerup", "pointercancel"].forEach(function (t) { svg.addEventListener(t, function () { touche = false; }); });
      dessins.push(function () {
        svg.replaceChildren();
        n("line", { x1: G.g, x2: G.d, y1: G.b, y2: G.b, stroke: "#E6E5E2" });
        dessiner(n, pts[pointDuCout]);
        n("text", { x: G.d, y: G.b + 22, "text-anchor": "end", "font-size": 13, fill: "#6E6B66" }, g.axe);
        dit.textContent = phrase(pts[pointDuCout]);
      });
      s.append(svg);
      var lg = el("div", "legende");
      legendes.forEach(function (l, i) {
        var p = el("span");
        p.append(el("i", "pastille " + (classes[i] || "")), l);
        lg.append(p);
      });
      s.append(lg, dit);
    };
    var courbe = function (n, valeurs, couleur, Y) {
      var d = "";
      pts.forEach(function (p, i) {
        var v = valeurs(p);
        if (v === null) return;
        d += (d ? " L " : "M ") + X(nombre(p.brut)).toFixed(1) + " " + Y(v).toFixed(1);
      });
      if (d) n("path", { d: d, fill: "none", stroke: couleur, "stroke-width": 2.5 });
    };
    var curseur = function (n, p, Y, v) {
      var x = X(nombre(p.brut));
      n("line", { x1: x, x2: x, y1: G.h, y2: G.b, stroke: "#6E6B66", "stroke-dasharray": "3 3" });
      if (v !== null) n("circle", { cx: x, cy: Y(v), r: 6, fill: "#FFFFFF", stroke: "#141413", "stroke-width": 2 });
    };
    var leurs = function (est) { return b.graphiques.filter(function (g) { return g.est === est; })[0]; };
    // LE COUDE : l'allocation par jour ; les repères en traits fins, avec leur titre.
    var gc = leurs("coude");
    if (gc) {
      var hc = 1;
      pts.forEach(function (p) { hc = Math.max(hc, nombre(p.allocation)); });
      var Yc = function (v) { return G.b - (G.b - G.h) * v / hc; };
      graphique(gc, gc.legendes, ["chomage"], function (n, p) {
        b.reperes.forEach(function (r) {
          var x = X(nombre(r.brut));
          n("line", { x1: x, x2: x, y1: G.h, y2: G.b, stroke: "#E6E5E2" });
          n("text", { x: x + 4, y: G.h + 12, "font-size": 12, fill: "#6E6B66" }, r.titre);
        });
        courbe(n, function (q) { return nombre(q.allocation); }, "#2350C4", Yc);
        var ici = pts[b.ici];
        n("circle", { cx: X(nombre(ici.brut)), cy: Yc(nombre(ici.allocation)), r: 6, fill: "#2350C4" });
        curseur(n, p, Yc, nombre(p.allocation));
      }, function (p) { return p.coude; });
    }
    // LA BALANCE : au point choisi, ce que l'employeur verse, et en dessous ce que la personne reçoit (le net, les
    // congés, le chômage) ; l'échelle est celle du point le plus haut, pour que les barres grandissent en glissant.
    var gb = leurs("balance");
    if (gb) {
      var hb = 1;
      pts.forEach(function (p) { hb = Math.max(hb, nombre(p.verse), nombre(p.recu)); });
      var L = function (v) { return (G.d - 150) * v / hb; };
      // Les deux premières légendes nomment les rangées ; les trois suivantes, les parts de ce que la personne reçoit.
      graphique(gb, gb.legendes.slice(2), ["salaire", "conges", "chomage"], function (n, p) {
        var rang = function (y, titre, parts) {
          n("text", { x: G.g, y: y + 26, "font-size": 14, fill: "#141413" }, titre);
          var x = 150;
          parts.forEach(function (q) {
            var l = L(q[0]);
            n("rect", { x: x, y: y, width: Math.max(l, 0), height: 40, fill: q[1] });
            x += l;
          });
        };
        rang(40, gb.legendes[0], [[nombre(p.verse), "#141413"]]);
        rang(130, gb.legendes[1], [[nombre(p.net), "#1E7A46"], [nombre(p.conges), "#8DBF9F"], [nombre(p.chomage), "#2350C4"]]);
      }, function (p) { return p.balance; });
    }
    // LE PROCHAIN EURO : ce que 100 € de plus rapportent, pour 100 € de brut et pour 100 € dépensés ; le trait fin, 100 €.
    var gp = leurs("prochain_euro");
    if (gp) {
      var hp = 100;
      pts.forEach(function (p) { [p.pour_100_de_brut, p.pour_100_verses].forEach(function (v) { if (v !== null) hp = Math.max(hp, nombre(v)); }); });
      var Yp = function (v) { return G.b - (G.b - G.h) * Math.max(v, 0) / hp; };
      graphique(gp, gp.legendes, ["chomage", "employeur"], function (n, p) {
        n("line", { x1: G.g, x2: G.d, y1: Yp(100), y2: Yp(100), stroke: "#E6E5E2", "stroke-dasharray": "4 4" });
        courbe(n, function (q) { return nombre(q.pour_100_de_brut); }, "#2350C4", Yp);
        courbe(n, function (q) { return nombre(q.pour_100_verses); }, "#141413", Yp);
        curseur(n, p, Yp, nombre(p.pour_100_de_brut));
      }, function (p) { return p.prochain; });
    }
    regler(pointDuCout);
    var dedans = b.reperes.map(function (r) { return el("p", "aide", r.dit); });
    if (b.notes.length) dedans.push(liste(b.notes));
    if (dedans.length) s.append(replie("cout", dedans));
    return s;
  }

  // LE TABLEAU DES PAIES : les paies lues, et les lignes prévues qui s'y saisissent (`tableau.saisie` : la case, ses
  // boutons). Une rangée qui se saisit (`saisie`, son rang dans la charge envoyée) pose, sous chaque colonne qui tient
  // des parties, leurs cases ; ailleurs, ses cellules dites. Une rangée saisie que le tableau ne place pas (vide, ou qui
  // ne se compte pas) se pose après les autres. Sur un téléphone (la maquette de Léandre, 26/12/2026), chaque
  // paie est une ligne (`enCourt`) ; la toucher l'ouvre en carte, chaque cellule son libellé au-dessus (la colonne,
  // `data-libelle`), et « + une paie » ouvre la ligne vide : le dessin seul change (le style de la page). Sous le tableau,
  // les arrêts et congés, quand la route les rend ; la date anniversaire se pose au-dessus du dépôt (`redessiner`).
  var paieOuverte = null;
  function paies(b) {
    var t = b.tableau, c = b.lignes, cle = t.saisie.case;
    var parties = {};
    c.parties.forEach(function (p) { parties[p.cle] = p; });
    var rangs = saisie[cle], envoi = envoiRendu[cle] || [], placees = {};
    // UNE LIGNE VIDE ATTEND TOUJOURS EN BAS (Léandre, 27/11/2026 : « il n'y a pas de bouton pour ajouter une ligne. Il y
    // a déjà une ligne dans le tableau, et si on la remplit, il y a une autre ligne qui apparaît toute seule, vide »).
    // Une rangée vide ne part pas dans la charge (`charge`) : elle ne compte rien.
    if (!rangs.length || remplie(rangs[rangs.length - 1])) rangs.push(rangeeVide(c));
    // L'AFFICHAGE EST CELUI DE LA PAGE (Léandre, 27/11/2026 : « les calculs, ça doit être les mêmes, il ne doit y avoir
    // aucun calcul dans la page. Mais sinon, tout le reste, on le sort comme on veut ») : la colonne de l'allocation
    // visée, que la route marque (`visee`), est verte.
    var classe = function (col) {
      var k = [];
      if (col.a_droite) k.push("n");
      if (col.discrete) k.push("discret");
      if (col.visee) k.push("vise");
      return k.length ? k.join(" ") : null;
    };
    var cellule = function (col) {
      var td = el("td", classe(col));
      td.setAttribute("data-libelle", col.libelle);
      return td;
    };
    var s = el("section", "bloc");
    if (t.titre) s.append(el("h2", null, t.titre));
    (c.dit || []).forEach(function (d) { s.append(el("p", "aide", d)); });
    var table = el("table", "saisie");
    var tr = el("tr");
    t.colonnes.forEach(function (col) { tr.append(el("th", classe(col), col.libelle)); });
    tr.append(el("th"));
    var tete = el("thead");
    tete.append(tr);
    table.append(tete);
    var corps = el("tbody");
    // LA PAIE EN UNE LIGNE, sur un téléphone : sa fin, ce qu'elle compte et sa nature, son brut (et le brut visé) ; un
    // toucher ouvre sa carte, et la referme. `nom` : la sienne. Une rangée que la route ne place pas reste ouverte.
    var dansLaColonne = function (cellules, k) {
      var i = t.colonnes.findIndex(function (col) { return (col.parties || []).indexOf(k) >= 0; });
      return i >= 0 ? cellules[i] || "" : "";
    };
    // L'année se dit quand les paies couvrent plus de douze mois : le jour et le mois ne suffisent plus.
    var fins = t.rangees.filter(function (g) { return g.sorte === "ligne"; }).map(function (g) { return dansLaColonne(g.cellules, "fin").split("/").reverse().join(""); }).filter(Boolean).sort();
    var plusDUnAn = fins.length > 1 && fins[fins.length - 1] - fins[0] >= 10000;
    var enCourt = function (r, nom, cellules) {
      var fin = cellules ? dansLaColonne(cellules, "fin") : "";
      if (!fin) return;
      r.classList.add(paieOuverte === nom ? "ouverte" : "pliee");
      var td = el("td", "court");
      var b = el("button");
      b.type = "button";
      b.id = "paie-" + corps.children.length;
      b.setAttribute("aria-expanded", paieOuverte === nom ? "true" : "false");
      var cachets = dansLaColonne(cellules, "cachets"), heures = dansLaColonne(cellules, "heures");
      var quoi = [cachets && nombreDe(cachets, "cachet", "cachets"), heures && heures + " h", court(dansLaColonne(cellules, "nature"))];
      b.append(el("b", null, fin.slice(0, 5) + (plusDUnAn ? fin.slice(5, 6) + fin.slice(8) : "")), el("span", "quoi", quoi.filter(Boolean).join(" · ")), el("span", null, dansLaColonne(cellules, "brut").replace(",00", "")));
      t.colonnes.forEach(function (col, i) { if (col.visee && cellules[i]) b.append(el("span", "vise", cellules[i])); });
      b.addEventListener("click", function () {
        paieOuverte = paieOuverte === nom ? null : nom;
        redessiner();
      });
      td.append(b);
      r.prepend(td);
    };
    // Dans le tableau, la nature se dit court (« Technicien », « Artiste ») : l'annexe est dite en haut.
    var court = function (x) { return x.replace(/ \(annexe \d+\)$/, ""); };
    // Sous chaque colonne qui tient des parties ouvertes, leurs cases ; ailleurs, la cellule que la route dit.
    var ligneSaisie = function (n, cellules) {
      placees[n] = true;
      var r = el("tr", "prevue"), nom = "prevue-" + n, vide = n === rangs.length - 1;
      if (vide && paieOuverte !== nom) r.classList.add("attente");
      t.colonnes.forEach(function (col, i) {
        var td = cellule(col);
        if (col.parties && col.parties.length) {
          col.parties.filter(function (k) { return parties[k] && parties[k].ouverte; }).forEach(function (k) {
            var p = parties[k];
            var i2 = champ(p.forme, p.choix, rangs[n][k], function (v) {
              rangs[n][k] = v;
              // La ligne vide qu'on remplit en fait paraître une autre, même avant que le moteur soit prêt. Le redessin
              // attend que la case quittée ait rendu le focus (Tab : la case suivante) : refaite pendant ce passage, la
              // ligne perdrait la case où il allait, et ce qui s'y tape.
              if (n === rangs.length - 1) setTimeout(redessiner, 0);
              calculer();
            }, "case-" + cle + "-" + n + "-" + k, texteDe(p.prerempli));
            (i2.querySelector("input") || i2).setAttribute("aria-label", p.libelle + " " + (n + 1));
            td.append(i2);
            // L'unité que la route dit de la partie (« € » après un brut).
            if (t.saisie.unites[k]) td.append(el("span", "unite", t.saisie.unites[k]));
          });
        } else if (cellules && cellules[i]) {
          td.textContent = cellules[i];
        } else {
          td.classList.add("vide");
        }
        r.append(td);
      });
      var fin = el("td", "geste");
      if (!vide) fin.append(boutonRetirer(cle, t.saisie.retirer, n, "×"));
      r.append(fin);
      if (!vide) enCourt(r, nom, cellules);
      corps.append(r);
      // Sous la ligne, ce que la route en dit pour le rang envoyé qui la porte (ce qui lui manque pour compter).
      var k = envoi.indexOf(n), sous = b.sous_les_lignes || [];
      if (k >= 0 && sous[k]) {
        var tr2 = el("tr", "dit-de-la-ligne");
        var td2 = el("td", "aide", sous[k]);
        td2.colSpan = t.colonnes.length + 1;
        tr2.append(td2);
        corps.append(tr2);
      }
    };
    // UNE PAIE DES PIÈCES QUI SE CORRIGE (`corrige`) se modifie dans sa rangée : fermée, ses cellules et le bouton qui
    // l'ouvre (sa rangée se pose dans la case des corrections, remplie de ce que la route dit lu) ; ouverte, les parties
    // que la route laisse sous leur colonne (`corrige.sous_leur_colonne`), puis, depuis la première colonne qui en tient
    // une, une petite grille des autres (`corrige.en_grille`, dans son ordre), chacune sous son libellé et suivie de
    // l'unité que la route lui donne, et la croix qui la referme.
    var co = t.saisie.corrige, cc = b.corrections;
    var cparties = {};
    if (cc) cc.parties.forEach(function (p) { cparties[p.cle] = p; });
    var caseCorrigee = function (cr, n, k) {
      var p = cparties[k];
      var i2 = champ(p.forme, p.choix, cr[n][k], function (v) { cr[n][k] = v; calculer(); }, "case-" + co.case + "-" + n + "-" + k);
      (i2.querySelector("input") || i2).setAttribute("aria-label", p.libelle + " " + (n + 1));
      return i2;
    };
    var ligneCorrigee = function (g) {
      var cr = saisie[co.case] || (saisie[co.case] = []);
      var n = cr.findIndex(function (r) { return r.paie === g.corrige.valeur.paie; });
      var r = el("tr", n >= 0 ? "corrigee" : null);
      var ouverte = function (k) { return n >= 0 && cparties[k] && cparties[k].ouverte; };
      var colonne = g.corrige.sous_leur_colonne.filter(ouverte);
      var grille = g.corrige.en_grille.filter(ouverte);
      // La grille commence à la première colonne qui tient une de ses parties.
      var debut = grille.length ? t.colonnes.findIndex(function (col) {
        return (col.parties || []).some(function (k) { return grille.indexOf(k) >= 0; });
      }) : -1;
      t.colonnes.forEach(function (col, i) {
        if (debut >= 0 && i > debut) return;
        var td = cellule(col);
        if (i === debut) {
          td.colSpan = t.colonnes.length - debut;
          td.className = "grille";
          var gr = el("div", "grille");
          grille.forEach(function (k) {
            var l = el("label");
            l.append(el("span", "partie", cparties[k].libelle), caseCorrigee(cr, n, k));
            if (co.unites[k]) l.append(el("span", "unite", co.unites[k]));
            gr.append(l);
          });
          td.append(gr);
        } else if ((col.parties || []).some(function (k) { return colonne.indexOf(k) >= 0; })) {
          col.parties.filter(function (k) { return colonne.indexOf(k) >= 0; }).forEach(function (k) {
            td.append(caseCorrigee(cr, n, k));
            if (co.unites[k]) td.append(el("span", "unite", co.unites[k]));
          });
        } else {
          td.textContent = g.cellules[i] || "";
          if (!g.cellules[i]) td.classList.add("vide");
        }
        r.append(td);
      });
      var fin = el("td", "geste");
      if (n >= 0) {
        fin.append(boutonRetirer(co.case, co.retirer, n, "×"));
      } else {
        var ouvrir = el("button", "lien", co.ouvrir);
        ouvrir.type = "button";
        ouvrir.addEventListener("click", function () {
          var o = {};
          Object.keys(cparties).forEach(function (k) { o[k] = texteDe(g.corrige.valeur[k]); });
          cr.push(o);
          redessiner();
          calculer();
        });
        fin.append(ouvrir);
      }
      r.append(fin);
      enCourt(r, "piece-" + g.corrige.valeur.paie, g.cellules);
      corps.append(r);
    };
    t.rangees.forEach(function (g) {
      if (g.corrige && co && cc) {
        ligneCorrigee(g);
        return;
      }
      var n = g.saisie === undefined ? undefined : envoi[g.saisie];
      if (n !== undefined && n >= 0 && rangs[n] && !placees[n]) {
        ligneSaisie(n, g.cellules);
        return;
      }
      if (g.saisie !== undefined) return;
      var r = el("tr", g.sorte === "ligne" ? null : "total");
      g.cellules.forEach(function (v, i) {
        var td = cellule(t.colonnes[i]);
        td.textContent = v || "";
        if (!v) td.classList.add("vide");
        r.append(td);
      });
      r.append(el("td", "geste"));
      if (g.sorte === "ligne") enCourt(r, "lue-" + g.cellules.join("|"), g.cellules);
      corps.append(r);
    });
    rangs.forEach(function (r, n) { if (!placees[n]) ligneSaisie(n, null); });
    corps.querySelectorAll("option").forEach(function (o) { o.textContent = court(o.textContent); });
    corps.querySelectorAll("td:not(.court)").forEach(function (td) { if (!td.children.length) td.textContent = court(td.textContent); });
    table.append(corps);
    var d = el("div", "tableau");
    d.append(table);
    s.append(d);
    var ajouts = el("div", "ajouts");
    if (paieOuverte !== "prevue-" + (rangs.length - 1)) {
      var une = el("button", "lien une-paie", "+ une paie");
      une.type = "button";
      une.addEventListener("click", function () {
        var n = rangs.length - 1;
        paieOuverte = "prevue-" + n;
        redessiner();
        $("case-" + cle + "-" + n + "-fin").focus();
      });
      ajouts.append(une);
    }
    if (b.periodes) ajouts.append(ajouterUnePeriode(b.periodes));
    s.append(ajouts);
    if (b.periodes) s.append(periodes(b.periodes, b.periodes_dit || [], false));
    return s;
  }

  // VOTRE ARRÊT, pour qui cherche son indemnité : une rangée y attend toujours ; une autre s'ajoute quand la dernière est
  // remplie (un arrêt d'avant, une prolongation).
  function arret(b) {
    var s = el("section", "case arret"), rangs = saisie[b.periodes.cle];
    if (!rangs.length) rangs.push(rangeeVide(b.periodes));
    s.append(el("div", "libelle", b.titre), periodes(b.periodes, b.periodes_dit || [], true));
    if (remplie(rangs[rangs.length - 1])) s.append(ajouterUnePeriode(b.periodes));
    return s;
  }

  // Le lien qui ouvre une rangée d'arrêt ou de congé (son libellé, celui de la route).
  function ajouterUnePeriode(c) {
    var ajouter = el("button", "lien", "+ " + c.ajouter.charAt(0).toLowerCase() + c.ajouter.slice(1));
    ajouter.type = "button";
    ajouter.addEventListener("click", function () {
      saisie[c.cle].push(rangeeVide(c));
      redessiner();
    });
    return ajouter;
  }

  // LES ARRÊTS ET CONGÉS : chaque rangée (ses parties, le bouton qui la retire) et, dessous, la phrase que la route rend pour
  // le rang envoyé qui la porte (`dit`, dans l'ordre de la charge). `seule` : la rangée vide qui attend n'a rien à retirer.
  function periodes(c, dit, seule) {
    var bloc = el("div", "periodes");
    var id = "case-" + c.cle;
    var envoi = envoiRendu[c.cle] || [];
    saisie[c.cle].forEach(function (r, n) {
      var ligne = el("div", "rangee");
      c.parties.forEach(function (p) {
        var cellule = el("div");
        var idp = id + "-" + n + "-" + p.cle;
        var lp = el("label", null, p.libelle);
        lp.htmlFor = idp;
        // La ligne vide de l'arrêt, commencée, offre d'en ajouter une autre : le redessin attend que la case ait rendu le
        // focus, comme dans les paies.
        cellule.append(lp, champ(p.forme, p.choix, r[p.cle], function (v) {
          var vide = !remplie(r);
          r[p.cle] = v;
          if (seule && vide !== !remplie(r)) setTimeout(redessiner, 0);
          calculer();
        }, idp));
        ligne.append(cellule);
      });
      if (!seule || saisie[c.cle].length > 1 || remplie(r)) ligne.append(boutonRetirer(c.cle, c.retirer, n));
      bloc.append(ligne);
      var k = envoi.indexOf(n);
      if (k >= 0 && dit[k]) bloc.append(el("p", "aide", dit[k]));
    });
    return bloc;
  }

  // LE DÉPÔT : la zone où l'on choisit ses pièces (son libellé et son aide, ceux de la route) ; les glisser se fait
  // n'importe où dans la page (`#lacher`).
  function depot(b, dite) {
    dossier = b.dossier;
    var s = el("section", "bloc");
    var zone = el("label", "depot");
    var entree = el("input");
    entree.type = "file";
    entree.id = "choisir";
    entree.multiple = true;
    entree.addEventListener("change", function () {
      ajouterFichiers(entree.files);
      entree.value = "";
    });
    zone.title = b.aide;
    zone.append(el("strong", null, dite ? dite.heures : b.libelle), entree);
    if (dite) {
      if (dite.sous) zone.append(el("span", "sous", dite.sous));
      if (leSigne()) zone.append(leSigne());
      caseReponse = zone;
    }
    s.append(zone);
    if (gardeRatee) s.append(el("p", "aide", gardeRatee));
    return s;
  }

  // LES PIÈCES DÉPOSÉES, une ligne chacune (la maquette de Léandre, 04/12/2026) : la marque (✓ lue, ! à faire, – non
  // prise), le fichier, la phrase de la route, « Remplir à la main » quand la route l'offre, et le bouton qui retire la
  // pièce. Quand aucune n'a rien à faire, la liste se replie (`replie` : ce qu'elle compte, et le bouton qui l'ouvre).
  var MARQUES = { lue: "✓", a_faire: "!", non_prise: "–" };
  function pieces(b) {
    var s = el("section", "bloc");
    s.append(el("h2", null, b.titre));
    var ul = el("ul", "fichiers");
    b.pieces.forEach(function (p) {
      var li = el("li");
      li.append(el("span", "marque " + p.marque, MARQUES[p.marque]));
      var quoi = el("div");
      quoi.append(el("span", "nom", p.fichier), el("div", "aide", p.phrase));
      // Une paie sous le minimum de sa convention : la phrase de la route, et son lien vers l'article, dans un nouvel
      // onglet.
      (p.minimums || []).forEach(function (m) {
        var d = el("div", "minimum", m.phrase + " ");
        if (m.lire.adresse) d.append(lienDehors("▸ " + m.lire.libelle, m.lire.adresse));
        quoi.append(d);
      });
      (p.remplir || []).forEach(function (r) {
        var bouton = el("button", "remplir", r.libelle);
        bouton.type = "button";
        bouton.addEventListener("click", function () { remplirALaMain(p.fichier, r); });
        quoi.append(bouton);
      });
      // Trop ancienne : le bouton que la route nomme la fait lire quand même ; une lecture la nomme.
      if (p.compter) {
        var compter = el("button", "remplir", p.compter);
        compter.type = "button";
        compter.addEventListener("click", function () {
          if (quandMeme.indexOf(p.fichier) < 0) quandMeme.push(p.fichier);
          pieceDemandee = p.fichier;
          calculer();
        });
        quoi.append(compter);
      }
      var x = el("button", "lien", b.retirer);
      x.type = "button";
      x.setAttribute("aria-label", b.retirer + " " + p.fichier);
      x.addEventListener("click", function () { retirerFichier(p.fichier); });
      li.append(quoi, x);
      ul.append(li);
    });
    if (!b.replie) {
      s.append(ul);
      return s;
    }
    var titre = el("summary");
    titre.append(el("span", "marque " + b.replie.marque, MARQUES[b.replie.marque]), el("span", null, b.replie.resume), el("span", "voir", b.replie.voir));
    s.append(replie("pieces", [ul], titre, "pieces-repliees"));
    return s;
  }

  // CE QUE DIT CHAQUE PIÈCE, sous « Avancé » : ce que la route en lit, et ce qui reste à vérifier d'une image, avec le
  // bout de l'image où la route dit que chaque valeur se lit, ce qui est lu, pourquoi, et la question.
  function luDesPieces(b) {
    var s = el("section", "bloc");
    s.append(el("h3", null, b.titre));
    var ul = el("ul", "fichiers");
    b.pieces.forEach(function (p) {
      var li = el("li");
      var quoi = el("div");
      quoi.append(el("span", "nom", p.fichier));
      if (p.dit.length) quoi.append(liste(p.dit));
      (p.a_verifier || []).forEach(function (a) {
        var d = el("div", "bout");
        var image = boutDImage(p.fichier, a.page, a.boite);
        if (image) d.append(image);
        d.append(el("p", null, "Page " + a.page + " : « " + a.lu + " » (" + a.pourquoi + ")."), el("p", null, a.question));
        quoi.append(d);
      });
      li.append(quoi);
      ul.append(li);
    });
    s.append(ul);
    return s;
  }

  // « AVANCÉ », replié en bas : son libellé et ses blocs, dessinés comme les autres.
  function avance(b) {
    var titre = el("summary");
    titre.append(el("span", "titre", b.libelle));
    return replie("avance", b.blocs.map(bloc).filter(Boolean), titre, "avance");
  }

  // ---------------------------------------------------------------- « Remplir à la main »
  //
  // LA PIÈCE À CÔTÉ DE SA PAIE (la maquette de Léandre, 04/12/2026) : sur tout l'écran, en haut la pièce déposée telle
  // quelle (chaque page dessinée ; un toucher l'agrandit, et elle défile), en bas, fixes, ce que les pièces disent déjà
  // (la route : l'employeur, la fin, la nature), les cases à saisir et les deux boutons. « Enregistrer » pose la paie
  // dans la case des corrections, remplie de ce que la route dit (`valeur`), comme « Modifier » dans les paies : un seul
  // chemin, et la route recalcule.

  function remplirALaMain(fichier, r) {
    var cc = null;
    dernier.ecran.forEach(function (x) { if (x.est === "paies" && x.corrections && x.corrections.cle === r.case) cc = x.corrections; });
    var formes = {};
    if (cc) cc.parties.forEach(function (p) { formes[p.cle] = p; });
    var valeurs = {};
    Object.keys(r.valeur).forEach(function (k) { valeurs[k] = texteDe(r.valeur[k]); });
    var cr = saisie[r.case] || [];
    var deja = cr.filter(function (x) { return x.paie === r.valeur.paie; })[0];
    if (deja) Object.keys(deja).forEach(function (k) { valeurs[k] = deja[k]; });

    var voile = el("div", "a-la-main");
    voile.setAttribute("role", "dialog");
    voile.setAttribute("aria-modal", "true");
    voile.setAttribute("aria-label", r.libelle + " : " + fichier);
    var tete = el("div", "tete");
    tete.append(el("strong", null, fichier));
    var doc = el("div", "document");
    doc.append(el("div", "attend"));
    doc.addEventListener("click", function () { doc.classList.toggle("agrandi"); });
    var bas = el("div", "bas");
    bas.append(el("p", "dit", r.dit));
    var cases = el("div", "cases");
    r.parties.forEach(function (k) {
      // Chaque partie a sa forme dans la case des corrections que la route rend ; une partie sans forme est un défaut de
      // la route : il se dit, la page n'invente pas la case.
      var p = formes[k];
      if (!p) {
        console.error("Défaut du logiciel : la route ne donne pas la forme de la partie « " + k + " » (" + r.case + ").");
        return;
      }
      var c = el("div");
      var id = "a-la-main-" + k;
      var l = el("label", null, p.libelle);
      l.htmlFor = id;
      c.append(l, champ(p.forme, p.choix, valeurs[k], function (v) { valeurs[k] = v; }, id));
      cases.append(c);
    });
    bas.append(cases);
    var gestes = el("div", "gestes");
    var enregistrer = el("button", "primaire", r.enregistrer);
    enregistrer.type = "button";
    var annuler = el("button", "lien", r.annuler);
    annuler.type = "button";
    gestes.append(enregistrer, annuler);
    bas.append(gestes);
    voile.append(tete, doc, bas);
    document.body.append(voile);
    document.body.classList.add("sans-defilement");
    // Sur un ordinateur, la boîte s'ouvre là où la paie se remplit : ses cases en vue, le curseur dans la première (sur
    // un téléphone, le clavier ne s'ouvre qu'au toucher de la case).
    if (window.matchMedia && window.matchMedia("(pointer: fine)").matches) {
      var premiere = cases.querySelector("input, select, textarea");
      bas.scrollIntoView({ block: "nearest" });
      if (premiere) premiere.focus({ preventScroll: true });
    }

    var clore = function () {
      voile.remove();
      document.body.classList.remove("sans-defilement");
    };
    annuler.addEventListener("click", clore);
    voile.addEventListener("keydown", function (e) { if (e.key === "Escape") clore(); });
    enregistrer.addEventListener("click", function () {
      // Une valeur tapée et pas encore quittée compte : la case perd le focus avant.
      if (document.activeElement && voile.contains(document.activeElement)) document.activeElement.blur();
      var liste = saisie[r.case] || (saisie[r.case] = []);
      var n = liste.findIndex(function (x) { return x.paie === r.valeur.paie; });
      if (n >= 0) liste[n] = valeurs; else liste.push(valeurs);
      clore();
      redessiner();
      calculer();
    });

    var f = fichiers.filter(function (x) { return x.nom === fichier; })[0];
    if (!f) {
      doc.replaceChildren(el("p", "aide", "Cette pièce n'est plus dans l'onglet : redéposez-la pour la voir ici."));
      return;
    }
    var pages = [];
    Reconnaissance.chaquePage(f, function (c) { pages.push(c); return Promise.resolve(); }, 1400).then(function () {
      doc.replaceChildren.apply(doc, pages);
    }, function (e) {
      doc.replaceChildren(el("p", "aide", "Cette pièce ne se dessine pas dans ce navigateur (" + texteDErreur(e) + ")."));
    });
  }

  // ---------------------------------------------------------------- l'écran

  // La phrase du résultat, que les lecteurs d'écran annoncent (seule à l'être) : celle que la route rend.
  function annoncer(phrase) {
    $("annonce").textContent = phrase;
  }

  // Un refus de la route se dit au-dessus de l'écran, qui reste tel qu'il était : on corrige la case qu'il nomme.
  function montrerRefus(phrase) {
    var r = $("refus");
    r.textContent = phrase;
    r.classList.remove("cache");
    annoncer(phrase);
  }

  var dernier = null;
  // Pour le dernier écran rendu : la rangée saisie que porte chaque rang envoyé, par case (`charge`).
  var envoiRendu = {};

  // Les cases d'un bloc, et celles des blocs qu'il range (« Avancé »).
  function casesDe(b, cases) {
    if (b.est === "case") cases.push(b);
    if (b.est === "visee") cases.push(b.case);
    if (b.est === "annee" && b.case) cases.push(b.case);
    if (b.est === "arret") cases.push(b.periodes);
    if (b.est === "paies") {
      cases.push(b.lignes);
      if (b.corrections) cases.push(b.corrections);
      if (b.anniversaire) cases.push(b.anniversaire);
      if (b.periodes) cases.push(b.periodes);
    }
    if (b.est === "avance") b.blocs.forEach(function (x) { casesDe(x, cases); });
  }

  // L'ÉCRAN : les blocs que la route rend, dans son ordre. Une case que la route ne rend plus perd ce qui y était saisi
  // (rendue de nouveau, elle repart de ce que la route dit) ; ce qui est saisi dans les autres reste, et dans celles de
  // l'autre recherche (`cherche`), qui les retrouve quand on y revient.
  // Le premier écran (`premier`) ne retire rien de la saisie : ce que l'onglet gardait d'un calcul (une case que seul un
  // calcul rend) attend la réponse de la route. Une case gardée qui reparaît, remplie, sans être partie dans la charge,
  // fait recalculer une fois. Une date que la route complète (`completees` des paies : une fin tapée sans année) se
  // montre entière dans sa case, quand la case porte encore ce qui est parti dans la charge (`envoyee`).
  function chercheDe(d) {
    var c = d && d.ecran.filter(function (b) { return b.est === "case" && b.cle === "cherche"; })[0];
    return c ? c.valeur : null;
  }

  function montrer(d, envoi, premier, envoyee) {
    var meme = chercheDe(dernier) === chercheDe(d);
    dernier = d;
    if (premier) {
      chercheSansDire = chercheDe(d);
      aFaire = d.ecran.filter(function (b) { return b.est === "reponse"; })[0].heures;
    }
    envoiRendu = envoi;
    $("refus").classList.add("cache");
    annoncer(d.phrase);
    var cases = [];
    d.ecran.forEach(function (b) { casesDe(b, cases); });
    var avant = rendues;
    rendues = cases.map(function (c) { return c.cle; });
    if (!premier) {
      if (meme) avant.forEach(function (cle) { if (rendues.indexOf(cle) < 0) delete saisie[cle]; });
      rendues.forEach(function (cle) {
        var v = saisie[cle];
        if (avant.indexOf(cle) < 0 && v !== undefined && v !== "" && !(Array.isArray(v) && !v.length)) encore = true;
      });
    }
    cases.forEach(function (c) { if (!(c.cle in saisie)) saisie[c.cle] = depart(c); });
    d.ecran.forEach(function (b) {
      if (b.est !== "paies" || !b.completees || !envoyee) return;
      b.completees.forEach(function (x) {
        var r = (saisie[x.case] || [])[(envoi[x.case] || [])[x.rang]];
        var partie = ((envoyee[x.case] || [])[x.rang] || {})[x.partie];
        if (r && partie !== undefined && r[x.partie] === partie) r[x.partie] = x.date;
      });
    });
    redessiner();
  }

  // Un bloc de l'écran, dessiné.
  function bloc(b) {
    if (b.est === "case") return dessinerCase(b);
    // Pendant une lecture, le compteur est celui de sa dernière réponse.
    if (b.est === "reponse") return reponse(lecture && reponseProvisoire ? reponseProvisoire : b);
    if (b.est === "arret") return arret(b);
    if (b.est === "visee") return visee(b);
    if (b.est === "annee") return annee(b);
    if (b.est === "cout") return cout(b);
    if (b.est === "paies") return paies(b);
    if (b.est === "pieces") return pieces(b);
    if (b.est === "lu_des_pieces") return luDesPieces(b);
    if (b.est === "avance") return avance(b);
    // LE MOTEUR EST CELUI DE LA DERNIÈRE VERSION PUBLIÉE, et la page part en ligne avant lui : un bloc de l'autre version ne
    // se dessine pas, et le reste de l'écran se lit.
    return null;
  }

  // Les blocs qui se montrent. Quand le moteur se charge encore et que le premier écran est celui de l'autre recherche : le
  // choix et la réponse seuls.
  function blocsMontres() {
    var autre = !pret && saisie.cherche !== chercheDe(dernier);
    return dernier.ecran.filter(function (b) { return !autre || b.cle === "cherche" || b.est === "reponse"; });
  }

  // Redessine le dernier écran rendu, en gardant la case où l'on était, ce qu'on y tapait sans l'avoir quittée, et
  // l'endroit de la page qu'on regardait : l'écran garde sa hauteur le temps d'être refait, et rien ne fait défiler,
  // pour qu'on lise les heures monter sans que chaque calcul déplace la page. Quand la réponse prend sa boîte, ou la rend,
  // la page suit la case où l'on est, pour qu'elle reste sous le doigt.
  function redessiner() {
    if (!dernier) return;
    var actif = document.activeElement;
    var ici = actif && actif.id;
    var tape = actif && actif.tagName === "INPUT" && actif.type !== "checkbox" && actif.type !== "file" ? actif.value : null;
    var ecran = $("ecran");
    var x = window.scrollX, y = window.scrollY;
    ecran.style.minHeight = ecran.offsetHeight + "px";
    var blocs = blocsMontres(), avant = reuni, haut = ici ? actif.getBoundingClientRect().top : 0;
    reuni = seReunit(blocs);
    var dite = reuni ? blocs.filter(function (b) { return b.est === "reponse"; })[0] : null;
    // La date anniversaire, que la route rend avec les paies, se pose juste au-dessus du dépôt.
    var paiesDites = blocs.filter(function (b) { return b.est === "paies" && b.anniversaire; })[0];
    var poses = [];
    blocs.forEach(function (b) {
      if (b.est === "depot" && paiesDites) poses.push(dessinerCase(paiesDites.anniversaire));
      if (b !== dite) poses.push(b.est === "depot" ? depot(b, dite) : bloc(b));
    });
    ecran.replaceChildren.apply(ecran, poses.filter(Boolean));
    if (ici && $(ici)) {
      if (tape !== null) $(ici).value = tape;
      $(ici).focus({ preventScroll: true });
    }
    window.scrollTo(x, y);
    ecran.style.minHeight = "";
    if (avant !== reuni && ici && $(ici)) window.scrollBy(0, $(ici).getBoundingClientRect().top - haut);
    paraitre();
  }

  reprendre();
  demarrer();
})();
