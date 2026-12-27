// LA PAGE D'UN CONTRAT (puppetpaie.fr/contrat/). Une personne y dépose un ou plusieurs contrats ; la page demande la
// route `relecture-des-contrats` au moteur, qui tourne dans l'onglet (le worker de la démo, /demo/moteur.js, comme la
// page des droits), et montre ce qu'elle rend : la réponse, le dépôt, une ligne par contrat (ce qui s'en lit, chaque
// ligne de travail face au minimum de sa convention et le lien vers l'article, ce qui ne se lit pas et sa case), et sous
// « Avancé » ce que la convention fixe à chaque métier. Elle ne calcule rien : phrases, chiffres, cases et choix sont
// ceux de la route ; la mise en page est la sienne. Les contrats déposés vont dans le dossier que le dépôt nomme
// (`dossier`), sur le disque en mémoire du moteur ; un contrat en image s'y lit par les mots qu'on y reconnaît, comme
// une pièce en image de la page des droits. Ce qui est déposé et dit se garde dans l'onglet seul
// (`sessionStorage`) : recharger la page le reprend, fermer l'onglet l'efface ; rien ne part ailleurs.
"use strict";

// « UN PROBLÈME, UNE IDÉE ? » : la boîte du logiciel elle-même, servie sous /droits/logiciel/ (droits/LISEZ-MOI.md),
// à qui la page donne ce que l'accueil des compagnies lui donne : le catalogue des routes, l'état
// d'une compagnie (aucune), `api` (une route du moteur : son résultat, ou son refus levé) et `dire` (une phrase à
// montrer). `api` se pose quand le moteur est prêt, avec le bouton.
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

  dire = function (texte) { avis(texte); };

  function texteDErreur(e) {
    return String((e && e.message) || e);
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
    worker.onerror = function () { avis("Le calcul n'a pas pu démarrer : le logiciel ne s'est pas chargé."); };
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
        calculer();
      } else if (m.quoi === "pose") {
        var f = poses.shift();
        if (f) f(m.ok);
      } else if (m.quoi === "refus") {
        avis("Le logiciel refuse de démarrer : " + m.phrase);
      } else if (m.quoi === "echec") {
        avis("Le calcul n'a pas pu démarrer : " + m.phrase);
      } else if (m.quoi === "tombe") {
        pret = false;
        avis("Le logiciel s'est arrêté sur une erreur. C'est un défaut du logiciel, pas une erreur de votre part.");
      }
    };
    worker.postMessage({ quoi: "demarrer" });
  }

  // La route `nom`, sa charge : la réponse du moteur, lue ({ ok, resultat, refus }). Une réponse qui ne se lit pas est
  // une faute technique : elle remonte telle quelle.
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

  // Les contrats déposés, dans le dossier que le dépôt nomme.
  function poser(dossier) {
    return new Promise(function (rendre) {
      poses.push(rendre);
      worker.postMessage({ quoi: "poser", chemin: dossier, fichiers: fichiers.map(function (f) { return { nom: f.nom, octets: f.octets.slice(0) }; }) });
    });
  }

  // ---------------------------------------------------------------- ce qu'on dépose et ce qu'on dit

  var fichiers = [];
  var aPoser = false;
  // Les contrats déposés que la route n'a pas encore lus : leur ligne dit « lecture… » jusqu'à sa réponse.
  var enLecture = [];
  var dossier = null;
  // CE QUE LA PERSONNE DIT DES CONTRATS, tel que la charge le porte : `dits`, par contrat (le nom de son fichier) ;
  // `prix`, par contrat et par travail. Chaque entrée part de la valeur que la route donne à sa case (le contrat et le
  // travail qu'elle nomme, une date déjà sue), et prend ce qui est saisi dans ses parties.
  var dits = {};
  var prix = {};

  // LES CONTRATS EN IMAGE (`sur_image` : une photo, un scan, un PDF sans texte) se lisent par la reconnaissance du site
  // (/droits/reconnaissance.js, `Reconnaissance`, celle de la page des droits) : leurs mots reconnus partent tels quels à
  // la route (`lu_sur_image`), qui seule les lit. Par fichier : ses mots reconnus ; ceux qu'on reconnaît encore ; ceux où
  // la reconnaissance a échoué (elle ne se relance pas d'elle-même). Une reconnaissance à la fois : chaque page prend la
  // mémoire d'une grande image.
  var luesSurImage = {};
  var enReconnaissance = {};
  var reconnaissanceRatee = {};
  var fileDesImages = Promise.resolve();

  function clePrix(v) {
    return v.contrat + "\u0001" + v.travail;
  }

  function ajouterFichiers(liste) {
    var lus = Array.prototype.map.call(liste, function (f) {
      return f.arrayBuffer().then(
        function (o) { return { nom: f.name, octets: o }; },
        function (e) { avis("Le fichier " + f.name + " ne se lit pas : " + texteDErreur(e)); return null; }
      );
    });
    Promise.all(lus).then(function (neufs) {
      neufs.forEach(function (n) {
        if (!n) return;
        // Deux fichiers du même nom restent deux fichiers.
        var nom = n.nom, k = 2;
        var point = nom.lastIndexOf(".");
        var base = point > 0 ? nom.slice(0, point) : nom, ext = point > 0 ? nom.slice(point) : "";
        while (fichiers.some(function (f) { return f.nom === nom; })) nom = base + " (" + k++ + ")" + ext;
        fichiers.push({ nom: nom, octets: n.octets });
        enLecture.push(nom);
      });
      aPoser = true;
      garderFichiers();
      redessiner();
      calculer();
    }).catch(function (e) { avis("Défaut du logiciel : les contrats déposés ne se posent pas (" + texteDErreur(e) + ")."); });
  }

  function retirerFichier(nom) {
    fichiers = fichiers.filter(function (f) { return f.nom !== nom; });
    enLecture = enLecture.filter(function (n) { return n !== nom; });
    delete dits[nom];
    Object.keys(prix).forEach(function (k) { if (prix[k].contrat === nom) delete prix[k]; });
    delete luesSurImage[nom];
    delete reconnaissanceRatee[nom];
    aPoser = true;
    garderFichiers();
    calculer();
  }

  // ---------------------------------------------------------------- ce que l'onglet garde

  // Recharger la page par mégarde ne perd rien : ce qui est dit et les contrats se gardent dans l'onglet
  // (`sessionStorage`, que le navigateur efface avec lui). Des contrats trop lourds pour lui restent tant que la page
  // est ouverte, et la page le dit.
  var GARDE = "puppetpaie-contrat-saisie";
  var GARDE_FICHIERS = "puppetpaie-contrat-fichiers";
  var gardeRatee = null;

  function garder() {
    try {
      sessionStorage.setItem(GARDE, JSON.stringify({ dits: dits, prix: prix }));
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
      gardeRatee = "Si vous rechargez la page, redéposez vos contrats.";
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
        var x = JSON.parse(g);
        dits = x.dits || {};
        prix = x.prix || {};
      }
      if (f) {
        fichiers = JSON.parse(f).map(function (y) { return { nom: y.nom, octets: deBase64(y.octets) }; });
        enLecture = fichiers.map(function (y) { return y.nom; });
        aPoser = fichiers.length > 0;
      }
    } catch (e) {
      dits = {};
      prix = {};
      fichiers = [];
      enLecture = [];
      aPoser = false;
      try { sessionStorage.removeItem(GARDE); sessionStorage.removeItem(GARDE_FICHIERS); } catch (e2) { /* rien à effacer */ }
      avis("Ce que la page gardait de votre dernière visite ne se relit pas : elle repart vide (" + texteDErreur(e) + ").");
    }
  }

  // Un fichier lâché hors de la zone de dépôt ne fait pas quitter la page (le navigateur l'ouvrirait à sa place).
  ["dragover", "drop"].forEach(function (t) {
    document.addEventListener(t, function (e) { e.preventDefault(); });
  });

  // Une entrée sans ses valeurs vides.
  function rempli(o) {
    var r = {};
    Object.keys(o).forEach(function (k) { if (o[k] !== "" && o[k] !== null && o[k] !== undefined) r[k] = o[k]; });
    return r;
  }

  // LA CHARGE : ce que la personne a dit des contrats encore déposés, et rien d'autre ; une entrée qui ne dit rien de
  // plus que son contrat (et son travail) n'y est pas.
  function charge() {
    var depose = function (nom) { return fichiers.some(function (f) { return f.nom === nom; }); };
    var c = {};
    var d = Object.keys(dits).map(function (k) { return rempli(dits[k]); }).filter(function (x) {
      return depose(x.contrat) && Object.keys(x).length > 1;
    });
    if (d.length) c.dits = d;
    var p = Object.keys(prix).map(function (k) { return rempli(prix[k]); }).filter(function (x) {
      return depose(x.contrat) && x.prix !== undefined;
    });
    if (p.length) c.prix = p;
    var lues = fichiers.filter(function (f) { return luesSurImage[f.nom]; }).map(function (f) { return luesSurImage[f.nom]; });
    if (lues.length) c.lu_sur_image = lues;
    return c;
  }

  // Les contrats que la route dit en image et que la page n'a pas encore lus : leurs mots se reconnaissent, l'un après
  // l'autre, et chacun lu fait relire. Pendant ce temps, sa ligne dit « lecture… » et le témoin se voit.
  function lireLesImages(d) {
    d.contrats.contrats.forEach(function (x) {
      var nom = x.fichier;
      if (!x.sur_image || luesSurImage[nom] || enReconnaissance[nom] || reconnaissanceRatee[nom]) return;
      var f = fichiers.filter(function (y) { return y.nom === nom; })[0];
      if (!f) return;
      enReconnaissance[nom] = true;
      if (enLecture.indexOf(nom) < 0) enLecture.push(nom);
      redessiner();
      fileDesImages = fileDesImages.then(function () { return Reconnaissance.reconnaitre(f); }).then(function (lu) {
        if (fichiers.indexOf(f) >= 0) luesSurImage[nom] = { fichier: nom, pages: lu.pages };
      }, function (e) {
        reconnaissanceRatee[nom] = true;
        avis("Le texte de " + nom + " n'a pas pu être reconnu dans ce navigateur : " + texteDErreur(e));
      }).then(function () {
        delete enReconnaissance[nom];
        enLecture = enLecture.filter(function (n) { return n !== nom; });
        calculer();
      });
    });
  }

  // ---------------------------------------------------------------- le calcul

  var enCours = false;
  var encore = false;
  var repondu = false;

  function aJour() {
    return repondu && !enCours && !encore && !enLecture.length && !Object.keys(enReconnaissance).length;
  }

  // LE TÉMOIN DE LA RÉPONSE : le signe d'attente, tant que la page attend le moteur ; à jour, il ne se voit pas.
  function temoin() {
    var t = $("temoin");
    if (!t) return;
    t.className = aJour() ? "cache" : "temoin";
  }

  // Les contrats de `postes` sont lus (ou refusés) : ils quittent « lecture… », sauf une image dont les mots se
  // reconnaissent encore.
  function lus(postes) {
    enLecture = enLecture.filter(function (n) { return postes.indexOf(n) < 0 || enReconnaissance[n]; });
  }

  function calculer() {
    garder();
    if (!pret) return;
    if (enCours) { encore = true; temoin(); return; }
    enCours = true;
    encore = false;
    temoin();
    var suite = Promise.resolve();
    var postes = [];
    if (aPoser && dossier !== null) {
      aPoser = false;
      postes = enLecture.slice();
      suite = poser(dossier).then(function (ok) {
        if (!ok) avis("Les contrats ne se sont pas posés sur le disque du logiciel : le dossier " + dossier + " n'est pas mes-contrats de l'installation, ou n'existe pas. C'est un défaut du logiciel.");
      });
    }
    suite.then(function () {
      return route("relecture-des-contrats", charge());
    }).then(function (r) {
      lus(postes);
      repondu = true;
      if (r.ok && r.resultat) {
        montrer(r.resultat);
        lireLesImages(r.resultat);
      } else if (r.refus) {
        redessiner();
        montrerRefus(r.refus.phrase);
      } else {
        throw new Error("réponse du moteur sans résultat ni refus : " + JSON.stringify(r));
      }
    }).catch(function (e) {
      lus(postes);
      redessiner();
      avis("Défaut du logiciel : " + texteDErreur(e));
    }).then(function () {
      enCours = false;
      paraitre();
      // Des contrats déposés avant que la route ait nommé leur dossier se posent maintenant.
      if (encore || (aPoser && dossier !== null)) calculer();
      else temoin();
    });
  }

  // ---------------------------------------------------------------- les cases que la route rend

  function texteDe(v) {
    return v === null || v === undefined ? "" : String(v);
  }

  // UNE DATE se lit JJ/MM/AAAA ; la toucher au doigt ouvre le calendrier du navigateur, gardé caché derrière elle ; elle
  // se tape aussi. La valeur saisie reste celle que la route lit, AAAA-MM-JJ ; un texte qui n'est pas une date part tel
  // quel, et la route dit quoi corriger.
  function enClair(iso) {
    var m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
    return m ? m[3] + "/" + m[2] + "/" + m[1] : iso;
  }

  function enIso(texte) {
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
    i.inputMode = "numeric";
    i.value = enClair(valeur);
    if (id) i.id = id;
    var cal = el("input", "natif");
    cal.type = "date";
    cal.tabIndex = -1;
    cal.setAttribute("aria-hidden", "true");
    var auDoigt = window.matchMedia && window.matchMedia("(pointer: coarse)").matches;
    if (auDoigt && typeof cal.showPicker === "function") {
      i.addEventListener("click", function () {
        cal.value = /^\d{4}-\d{2}-\d{2}$/.test(enIso(i.value)) ? enIso(i.value) : "";
        try { cal.showPicker(); } catch (e) { /* le clavier reste */ }
      });
    }
    cal.addEventListener("change", function () {
      i.value = enClair(cal.value);
      changer(cal.value);
    });
    i.addEventListener("change", function () { changer(enIso(i.value.trim())); });
    s.append(i, cal);
    return s;
  }

  // UNE PARTIE D'UNE CASE, par sa forme : un choix dans une liste déroulante (les choix que la route rend, rangés sous
  // leur groupe), une date, un montant ou un texte tapé. Une liste porte son libellé dans sa première ligne ; une case
  // tapée, au-dessus d'elle.
  function partie(p, valeur, changer, id) {
    var cellule = el("div", "partie");
    if (p.forme === "choix_rendu" || p.forme === "choix") {
      var s = el("select");
      s.id = id;
      s.setAttribute("aria-label", p.libelle);
      s.append(el("option", null, p.libelle + " : choisir…"));
      s.firstChild.value = "";
      var groupes = {};
      (p.choix || []).forEach(function (x) {
        var o = el("option", null, x.libelle);
        o.value = x.code;
        if (x.groupe) {
          if (!groupes[x.groupe]) {
            groupes[x.groupe] = el("optgroup");
            groupes[x.groupe].label = x.groupe;
            s.append(groupes[x.groupe]);
          }
          groupes[x.groupe].append(o);
        } else {
          s.append(o);
        }
      });
      s.value = valeur;
      s.addEventListener("change", function () { changer(s.value); });
      cellule.append(s);
      return cellule;
    }
    var l = el("label", null, p.libelle);
    l.htmlFor = id;
    cellule.append(l);
    if (p.forme === "date") {
      cellule.append(champDate(valeur, changer, id));
      return cellule;
    }
    var i = el("input");
    i.type = "text";
    i.id = id;
    if (p.forme === "montant" || p.forme === "nombre") i.inputMode = "decimal";
    i.value = valeur;
    i.addEventListener("change", function () { changer(i.value.trim()); });
    cellule.append(i);
    return cellule;
  }

  // UNE CASE D'UN CONTRAT (`dits` : ce que dit le contrat ; `prix` : le prix d'une sorte de travail) : ses parties,
  // chacune avec ce qui y est saisi, sinon ce que la route y dit. Son libellé se voit quand une partie se tape.
  function dessinerCase(c, rang) {
    var v = c.valeur || {};
    var store = c.cle === "prix" ? prix : dits;
    var cle = c.cle === "prix" ? clePrix(v) : v.contrat;
    var bloc = el("div", "case");
    var tapee = c.parties.some(function (p) { return p.forme !== "choix_rendu" && p.forme !== "choix"; });
    bloc.append(el("div", tapee ? "libelle" : "pour-lecteur", c.libelle));
    var parties = el("div", "parties");
    c.parties.forEach(function (p) {
      var entree = store[cle];
      var valeur = entree && entree[p.cle] !== undefined ? entree[p.cle] : texteDe(v[p.cle]);
      parties.append(partie(p, valeur, function (x) {
        store[cle] = Object.assign({}, v, store[cle] || {});
        store[cle][p.cle] = x;
        calculer();
      }, "case-" + rang + "-" + c.cle + "-" + p.cle));
    });
    bloc.append(parties);
    (c.dit || []).forEach(function (d) { bloc.append(el("p", "aide", d)); });
    return bloc;
  }

  // ---------------------------------------------------------------- ce que la route dit

  // Un lien vers un texte que la route rend (`libelle`, `adresse`), dans un nouvel onglet ; sans adresse, son libellé.
  function lien(t) {
    if (!t.adresse) return el("span", null, t.libelle);
    var a = el("a", null, t.libelle);
    a.href = t.adresse;
    a.target = "_blank";
    a.rel = "noopener";
    return a;
  }

  function leTemoin() {
    var t = el("span", "cache");
    t.id = "temoin";
    t.setAttribute("aria-hidden", "true");
    return t;
  }

  // UNE RÉPONSE QUI DEMANDE DE DÉPOSER SES CONTRATS, et rien d'autre, est dite dans la boîte où on les dépose.
  function demandeLeDepot(r) {
    return /^déposez vos contrats/i.test(r.titre) && !r.manque && !r.attend && !r.sans_contrat;
  }

  // LA RÉPONSE, en tête : combien de contrats sont sous le minimum (ou qu'ils l'atteignent), ce qui manque, en orange ce
  // qui attend la personne, et les fichiers dont elle parle et qui ne sont pas déposés. Dans son coin, le témoin.
  function reponse(r) {
    var s = el("section", "reponse");
    s.append(leTemoin());
    if (r) {
      s.append(el("p", "titre", r.titre));
      if (r.manque) s.append(el("p", "sous", r.manque));
      if (r.attend) s.append(el("p", "attend", r.attend));
      if (r.sans_contrat) s.append(el("p", "attend", r.sans_contrat));
    }
    return s;
  }

  // LE DÉPÔT : glisser les contrats, ou cliquer pour les choisir ; un ou plusieurs, c'est le même geste.
  function depot(d, dite) {
    var zone = el("label", "depot");
    var entree = el("input");
    entree.type = "file";
    entree.multiple = true;
    entree.addEventListener("change", function () {
      ajouterFichiers(entree.files);
      entree.value = "";
    });
    zone.append(el("strong", null, dite ? dite.titre : d.libelle), el("span", null, d.aide), entree);
    if (dite) zone.append(leTemoin());
    ["dragenter", "dragover"].forEach(function (t) {
      zone.addEventListener(t, function (e) { e.preventDefault(); zone.classList.add("survol"); });
    });
    ["dragleave", "drop"].forEach(function (t) {
      zone.addEventListener(t, function (e) { e.preventDefault(); zone.classList.remove("survol"); });
    });
    zone.addEventListener("drop", function (e) { if (e.dataTransfer && e.dataTransfer.files.length) ajouterFichiers(e.dataTransfer.files); });
    var s = el("section", "bloc");
    s.append(zone);
    if (gardeRatee) s.append(el("p", "aide", gardeRatee));
    return s;
  }

  // LA MARQUE D'UN CONTRAT : ! quand il y a à faire (sous le minimum, une chose à dire, un fichier qui ne se lit pas),
  // ✓ au minimum, – quand rien ne s'y compare.
  var MARQUES = { sous: "!", a_faire: "!", non_lu: "!", au_minimum: "✓", sans_minimum: "–", hors_convention: "–" };

  // CE QUI EST DÛ EN DÉPLACEMENT, sous un contrat : chaque frais, son article et ce qui en est payé, puis quand et comment.
  function deplacement(d) {
    var b = el("div", "deplacement");
    b.append(el("p", "titre", d.titre));
    var dl = el("dl");
    d.frais.forEach(function (f) {
      var rang = el("div");
      var quoi = el("dt", null, f.quoi);
      quoi.append(" ", lien(f.lire));
      rang.append(quoi, el("dd", null, f.paye));
      dl.append(rang);
    });
    b.append(dl);
    d.aide.forEach(function (p) { b.append(el("p", "aide", p)); });
    return b;
  }

  // VOS CONTRATS, une ligne chacun : la marque, le fichier, ce qui s'en lit, chaque ligne de travail et le lien vers
  // l'article, ce qu'il demande et ses cases, ce qui est dû en déplacement, et « Retirer ». Un contrat que la route n'a
  // pas encore lu dit « lecture… ».
  function contrats(c) {
    var rendus = {};
    c.contrats.forEach(function (x) { rendus[x.fichier] = true; });
    var neufs = enLecture.filter(function (n) { return !rendus[n]; });
    if (!c.contrats.length && !neufs.length) return null;
    var s = el("section", "bloc");
    s.append(el("h2", null, c.titre));
    var ul = el("ul", "contrats");
    c.contrats.forEach(function (x, rang) {
      var li = el("li");
      var lit = enLecture.indexOf(x.fichier) >= 0;
      li.append(el("span", "marque " + (lit ? "lecture" : x.marque), lit ? "" : MARQUES[x.marque]));
      var quoi = el("div", "quoi");
      quoi.append(el("div", "nom", x.fichier));
      if (lit) {
        quoi.append(el("div", "aide", "lecture…"));
      } else {
        if (x.dit) quoi.append(el("div", "aide", x.dit));
        (x.lignes || []).forEach(function (l) {
          var d = el("div", "aide", l.phrase);
          if (l.lire) d.append(" ", lien(l.lire));
          quoi.append(d);
        });
        if (x.demande) quoi.append(el("div", "aide", x.demande));
        (x.cases || []).forEach(function (k) { quoi.append(dessinerCase(k, rang)); });
        if (x.deplacement) quoi.append(deplacement(x.deplacement));
      }
      var r = el("button", "lien", c.retirer);
      r.type = "button";
      r.setAttribute("aria-label", c.retirer + " " + x.fichier);
      r.addEventListener("click", function () { retirerFichier(x.fichier); });
      li.append(quoi, r);
      ul.append(li);
    });
    neufs.forEach(function (n) {
      var li = el("li");
      var quoi = el("div", "quoi");
      quoi.append(el("div", "nom", n), el("div", "aide", "lecture…"));
      li.append(el("span", "marque lecture"), quoi);
      ul.append(li);
    });
    s.append(ul);
    return s;
  }

  // ---------------------------------------------------------------- « Avancé »
  //
  // Ce que la convention fixe à chaque métier des contrats, tel que la route `convention-du-metier` le dit (la même aide
  // que la bulle « i » du logiciel), l'argent d'abord : chaque rubrique, ce que la convention fixe à tout le personnel,
  // chaque annexe et son minimum, puis chacune de ses règles, avec le lien vers le passage qui la fixe.

  // Un montant de l'aide : celui de la convention, barré quand le SMIC passe par-dessus, puis le SMIC.
  function montant(m) {
    var s = el("span", "montant");
    if (m.smic) {
      s.append(el("s", null, m.convention), " " + m.smic);
      if (m.apres) s.append(" " + m.apres);
    } else {
      s.append(m.convention);
    }
    return s;
  }

  // Une règle : ce qu'elle dit, son montant, et un lien par passage qu'elle cite.
  function regle(l) {
    var li = el("li", null, l.dit);
    if (l.minimum) li.append(" ", montant(l.minimum));
    (l.lire || []).forEach(function (t) { li.append(" ", lien(t)); });
    return li;
  }

  function regles(lignes) {
    var ul = el("ul", "regles");
    lignes.forEach(function (l) { ul.append(regle(l)); });
    return ul;
  }

  // Ce qu'un texte fixe à tout un personnel : à qui, et ses règles.
  function duPersonnel(g) {
    var d = el("div", "personnel");
    d.append(el("p", "a-qui", g.libelle), regles(g.lignes));
    return d;
  }

  function annexe(a) {
    var d = el("div", "annexe");
    var t = el("p", "tete", a.tete);
    if (a.minimum) t.append(" ", montant(a.minimum));
    d.append(t);
    if (a.dit) d.append(el("p", "aide", a.dit));
    if (a.detail && a.detail.length) d.append(regles(a.detail));
    (a.personnel || []).forEach(function (g) { d.append(duPersonnel(g)); });
    return d;
  }

  function rubrique(r) {
    var d = el("div", "rubrique");
    if (r.tete) d.append(el("p", "aide", r.tete));
    if (r.manque) d.append(el("p", "aide", r.manque));
    (r.convention || []).forEach(function (g) { d.append(duPersonnel(g)); });
    r.annexes.forEach(function (a) { d.append(annexe(a)); });
    if (r.autres) {
      var o = r.autres;
      var enfants = [];
      if (o.tete) enfants.push(el("p", "aide", o.tete));
      if (o.manque) enfants.push(el("p", "aide", o.manque));
      o.annexes.forEach(function (a) { enfants.push(annexe(a)); });
      d.append(replie("autres-" + o.libelle, enfants, o.libelle, "autres"));
    }
    return d;
  }

  // UN REPLI : ouvert, il le reste d'un calcul à l'autre (le confort de la main).
  var replisOuverts = {};
  function replie(nom, enfants, titre, classe) {
    var d = el("details", classe);
    d.open = replisOuverts[nom] === true;
    d.addEventListener("toggle", function () { replisOuverts[nom] = d.open; });
    d.append(el("summary", null, titre));
    enfants.forEach(function (x) { d.append(x); });
    return d;
  }

  function avance(a) {
    var enfants = [];
    a.metiers.forEach(function (m) {
      var s = el("section", "metier");
      s.append(el("h3", null, m.titre));
      if (m.aide.manque) s.append(el("p", "aide", m.aide.manque));
      m.aide.rubriques.forEach(function (r) { s.append(rubrique(r)); });
      enfants.push(s);
    });
    return replie("avance", enfants, a.libelle, "avance");
  }

  // ---------------------------------------------------------------- l'écran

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

  function montrer(d) {
    dernier = d;
    dossier = d.depot.dossier;
    $("refus").classList.add("cache");
    annoncer(d.phrase);
    redessiner();
  }

  // Redessine le dernier écran rendu, en gardant la case où l'on était, ce qu'on y tapait sans l'avoir quittée, et
  // l'endroit de la page qu'on regardait.
  function redessiner() {
    var actif = document.activeElement;
    var ici = actif && actif.id;
    var tape = actif && actif.tagName === "INPUT" && actif.type !== "file" ? actif.value : null;
    var ecran = $("ecran");
    var x = window.scrollX, y = window.scrollY;
    ecran.style.minHeight = ecran.offsetHeight + "px";
    var dite = dernier && demandeLeDepot(dernier.reponse) ? dernier.reponse : null;
    var blocs = dite ? [] : [reponse(dernier && dernier.reponse)];
    if (dernier) {
      blocs.push(depot(dernier.depot, dite));
      var c = contrats(dernier.contrats);
      if (c) blocs.push(c);
      if (dernier.avance) blocs.push(avance(dernier.avance));
    }
    ecran.replaceChildren.apply(ecran, blocs);
    temoin();
    if (ici && $(ici)) {
      if (tape !== null) $(ici).value = tape;
      $(ici).focus({ preventScroll: true });
    }
    window.scrollTo(x, y);
    ecran.style.minHeight = "";
  }

  reprendre();
  redessiner();
  demarrer();
})();
