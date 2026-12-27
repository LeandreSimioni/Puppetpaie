// LE SIMULATEUR D'UNE PAIE (puppetpaie.fr/simulateur/). Une personne y dit une ligne de paie (la rubrique, la quantité,
// le montant) et, si elle veut, plus de précisions ; la page demande la route `simuler-une-paie` au moteur, qui tourne
// dans l'onglet (le worker de la démo, /demo/moteur.js, comme la page des droits et celle d'un contrat), et montre ce
// qu'elle rend : les cases, trois chiffres, deux barres, le détail par famille de cotisations, les droits, et ce que le
// calcul suppose. Elle ne calcule rien et ne décide rien : chaque case changée redemande la route. Ses bulles, ses
// titres et sa mise en page sont les siens. Rien ne se garde ni ne part ailleurs que dans cet onglet.
"use strict";

(function () {
  var ROUTE = "simuler-une-paie";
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
        calculer();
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

  // ---------------------------------------------------------------- ce qu'on dit

  // CE QUE LA PERSONNE A DIT, case par case, tel que la charge le porte : une case qu'elle n'a pas touchée n'y est pas,
  // une case vidée non plus ; la route prend alors la valeur qu'elle montre (`prerempli`) et le dit (`suppose`).
  var saisie = {};
  // La liste des métiers, ouverte une fois : la route rend alors tous ses choix (`ouvrir`), sinon le seul métier pris.
  var metiersOuverts = false;
  // Le bulletin en clair, ouvert ou non (`en_clair`, une case à cocher) : ouvert, la route le rend à chaque calcul.
  var enClairOuvert = false;
  // Le numéro de la dernière demande : une réponse plus ancienne ne se montre pas.
  var derniere = 0;

  function charge() {
    var c = {};
    Object.keys(saisie).forEach(function (k) {
      var v = saisie[k];
      if (v !== "" && v !== null && v !== undefined) c[k] = v;
    });
    if (metiersOuverts) c.ouvrir = "metiers";
    c.en_clair = enClairOuvert;
    return c;
  }

  function calculer() {
    if (!pret) return;
    var n = ++derniere;
    route(ROUTE, charge()).then(function (r) {
      if (n !== derniere) return;
      if (!r.ok) { avis(r.refus.phrase); return; }
      montrer(r.resultat);
      paraitre();
    }, function (e) { avis(texteDErreur(e)); });
  }

  function changer(cle, v) {
    saisie[cle] = v;
    calculer();
  }

  // ---------------------------------------------------------------- les cases

  function texteDe(v) {
    if (v === null || v === undefined) return "";
    return typeof v === "number" ? String(v).replace(".", ",") : String(v);
  }

  // LA VALEUR QUE LA CASE MONTRE : ce qui est dit, sinon ce que la route y lit, sinon ce qu'elle prend pour elle vide.
  function valeurMontree(c) {
    if (Object.prototype.hasOwnProperty.call(saisie, c.cle)) return saisie[c.cle];
    if (c.valeur !== null && c.valeur !== undefined) return c.valeur;
    return null;
  }

  // Le signe qui suit une case qui se tape : l'euro d'un montant, le pourcent d'un taux.
  function signe(c) {
    if (c.forme === "montant") return "€";
    if (c.forme === "taux") return "%";
    return null;
  }

  function dessinerCase(c) {
    var id = "case-" + c.cle;
    var bloc;
    if (c.forme === "oui_non") {
      bloc = el("div", "oui-non");
      var coche = el("input");
      coche.type = "checkbox";
      coche.id = id;
      var v = valeurMontree(c);
      coche.checked = v === null ? c.prerempli === true : v === true;
      coche.addEventListener("change", function () { changer(c.cle, coche.checked); });
      var lc = el("label", null, c.libelle);
      lc.htmlFor = id;
      bloc.append(coche, lc);
    } else {
      var liste = c.choix !== undefined;
      bloc = el("div", liste || c.forme === "mois" ? "large" : null);
      var l = el("label", null, c.libelle);
      l.htmlFor = id;
      bloc.append(l);
      var i;
      if (liste) {
        i = el("select");
        i.append(el("option", null, ""));
        c.choix.forEach(function (x) {
          var o = el("option", null, x.libelle);
          o.value = x.code;
          i.append(o);
        });
        var choisi = valeurMontree(c);
        i.value = texteDe(choisi === null || choisi === "" ? c.prerempli : choisi);
        i.addEventListener("change", function () { changer(c.cle, i.value); });
        if (c.cle === "metier") {
          i.addEventListener("focus", function () {
            if (metiersOuverts) return;
            metiersOuverts = true;
            calculer();
          });
        }
        i.id = id;
        bloc.append(i);
      } else {
        i = el("input");
        i.type = c.forme === "mois" ? "month" : "text";
        if (c.forme === "montant" || c.forme === "nombre" || c.forme === "taux") i.inputMode = "decimal";
        i.value = texteDe(valeurMontree(c));
        // Une case de mois n'a pas de texte d'exemple : la valeur prise s'y montre.
        if (c.forme === "mois" && i.value === "") i.value = texteDe(c.prerempli);
        else i.placeholder = texteDe(c.prerempli);
        i.id = id;
        i.addEventListener("change", function () { changer(c.cle, i.value.trim()); });
        var s = signe(c);
        if (s) {
          var u = el("div", "unite");
          u.append(i, el("span", null, s));
          bloc.append(u);
        } else {
          bloc.append(i);
        }
      }
    }
    (c.dit || []).forEach(function (d) { bloc.append(el("p", "faute", d)); });
    return bloc;
  }

  function poserLesCases(cases) {
    var actif = document.activeElement && document.activeElement.id;
    var base = $("base"), precisions = $("precisions");
    base.textContent = "";
    precisions.textContent = "";
    cases.forEach(function (c) {
      (c.place === "avance" ? precisions : base).append(dessinerCase(c));
      // Une phrase sous une case de « Plus de précisions » l'ouvre : elle ne se cache pas.
      if (c.place === "avance" && c.dit && c.dit.length) $("avance").open = true;
    });
    if (actif && $(actif)) $(actif).focus();
  }

  // ---------------------------------------------------------------- le résultat

  // LES LIGNES DU DÉTAIL : pour chaque famille du barème que la route rend, son nom court, sa bulle, et ce qui s'écrit
  // dessous ; une famille que la page ne connaît pas se montre sous son nom au barème.
  var NET = ["Salaire net", "Ce que la personne reçoit, une fois les retenues faites.", null];
  var FAMILLES = {
    "RETRAITE": ["Retraite", "Les cotisations aux retraites de base (Sécurité sociale) et complémentaire. Elles lui donnent des droits à la retraite.", "sécurité sociale et complémentaire"],
    "CONGÉS SPECTACLES": ["Congés payés", "Payé par la compagnie à la caisse des Congés Spectacles, qui verse ensuite ses congés à la personne.", "Congés Spectacles"],
    "ASSURANCE CHÔMAGE": ["Chômage", "L’assurance chômage.", null],
    "SANTÉ": ["Santé", "L’assurance maladie, maternité, invalidité et décès : la Sécurité sociale et la prévoyance.", "maladie, invalidité, décès"],
    "CSG / CRDS": ["CSG et CRDS", "Contribution sociale généralisée et contribution au remboursement de la dette sociale. Elles financent la Sécurité sociale et remboursent sa dette. Elles n’ouvrent pas de droits à son nom.", null],
    "FAMILLE": ["Famille", "Les allocations familiales, payées par la compagnie seule.", null],
    "AUTRES CONTRIBUTIONS DUES PAR L'EMPLOYEUR": ["Autres contributions", "D’autres contributions que la loi demande à la compagnie.", null],
    "ACCIDENTS DU TRAVAIL — MALADIES PROFESSIONNELLES": ["Accidents du travail", "L’assurance des accidents du travail et des maladies professionnelles. Son taux dépend de la compagnie.", null],
    "COTISATIONS STATUTAIRES OU PRÉVUES PAR LA CONVENTION COLLECTIVE": ["Convention collective", "La cotisation que la convention collective demande à la compagnie.", null],
    "EXONÉRATIONS ET ALLÈGEMENTS DE COTISATIONS": ["Allègements", "Ce que la loi retire des cotisations de la compagnie sur les bas salaires.", null]
  };

  function chiffre(nom, montant, dessous) {
    var d = el("div");
    d.append(el("span", null, nom), el("b", null, montant.dit));
    dessous.forEach(function (t) { d.append(el("small", null, t)); });
    return d;
  }

  function chiffres(c) {
    var r = el("div", "resultat");
    var sous = [];
    if (!c.impot) sous.push("avant l’impôt à la source");
    r.append(chiffre("Net", c.net, sous));
    if (c.net_apres_impot) r.append(chiffre("Net après impôt", c.net_apres_impot, ["impôt à la source : " + c.impot.dit]));
    r.append(chiffre("Brut", c.brut, []), chiffre("Coût pour la compagnie", c.cout, []));
    return r;
  }

  // LES DEUX BARRES : le coût en entier ; dessous, le net, les cotisations salariales et patronales, chaque
  // part à la mesure de son montant.
  var PARTS = [["net", "Net", "s-net"], ["salariales", "Cotisations salariales", "s-sal"], ["patronales", "Cotisations patronales", "s-pat"]];

  function barres(b) {
    var d = el("div", "deux-barres");
    var haut = el("div", "barre-pleine");
    var cout = el("div", "seg s-cout", "Coût employeur");
    cout.style.flex = "1";
    haut.append(cout);
    var bas = el("div", "barre-pleine parts");
    var montants = el("div", "montants");
    PARTS.forEach(function (p) {
      var m = b[p[0]];
      if (m.montant <= 0) return;
      var s = el("div", "seg " + p[2], p[1]);
      s.style.flex = String(m.montant);
      bas.append(s);
      var v = el("b", null, m.dit);
      v.style.flex = String(m.montant);
      montants.append(v);
    });
    d.append(haut, bas, montants, el("div", "dehors"));
    return d;
  }

  // Un nom ou un montant qui ne tient pas dans sa part passe sous les barres : jamais coupé.
  function placer() {
    document.querySelectorAll(".deux-barres").forEach(function (d) {
      var dehors = d.querySelector(".dehors");
      dehors.textContent = "";
      var segs = d.querySelectorAll(".parts .seg");
      var mts = d.querySelectorAll(".montants b");
      d.querySelectorAll(".etroit").forEach(function (e) { e.classList.remove("etroit"); });
      var deborde = function (e) { return e.scrollWidth > e.clientWidth + 1; };
      segs.forEach(function (s, i) {
        if (deborde(s) || deborde(mts[i])) {
          s.classList.add("etroit");
          mts[i].classList.add("etroit");
          var ligne = el("span");
          var carre = el("i");
          carre.style.background = getComputedStyle(s).backgroundColor;
          ligne.append(carre, document.createTextNode(s.textContent + " : " + mts[i].textContent));
          dehors.append(ligne);
        }
      });
    });
  }
  addEventListener("resize", placer);

  function cellule(libelle, montant) {
    var td = el("td", "n", montant ? montant.dit : "");
    td.setAttribute("data-libelle", libelle);
    return td;
  }

  function nomDeLigne(b) {
    var td = el("td");
    if (!b[1]) {
      td.textContent = b[0];
      return td;
    }
    var s = el("span", "bulle", b[0]);
    s.tabIndex = 0;
    s.setAttribute("data-bulle", b[1]);
    td.append(s);
    if (b[2]) td.append(el("span", "discret", b[2]));
    return td;
  }

  function detail(d) {
    var table = el("table");
    var tete = el("thead");
    var tr = el("tr");
    tr.append(el("th", null, "Pour quoi"), el("th", "n", "Cotisations salariales"), el("th", "n", "Cotisations patronales"), el("th", "n", "En tout"));
    tete.append(tr);
    var corps = el("tbody");
    var net = el("tr");
    net.append(nomDeLigne(NET), cellule("Salariales", null), cellule("Patronales", null), cellule("En tout", d.net));
    corps.append(net);
    d.familles.forEach(function (f) {
      var r = el("tr");
      r.append(nomDeLigne(FAMILLES[f.famille] || [f.famille, null, null]), cellule("Salariales", f.salariale), cellule("Patronales", f.patronale), cellule("En tout", f.total));
      corps.append(r);
    });
    var total = el("tr", "total");
    total.append(el("td", null, "En tout"), cellule("Salariales", d.en_tout.salariale), cellule("Patronales", d.en_tout.patronale), cellule("En tout", d.en_tout.total));
    corps.append(total);
    table.append(tete, corps);
    return table;
  }

  // LE BULLETIN EN CLAIR : le tableau que la route rend (`bulletin`), ses colonnes et ses rangées telles qu'elles sont ;
  // une partie sur toute la largeur, un total en gras, et dans la bulle d'une ligne le texte qui fonde son taux.
  function bulletin(t) {
    var table = el("table", "bulletin");
    var tete = el("thead");
    var tr = el("tr");
    t.colonnes.forEach(function (c) { tr.append(el("th", c.a_droite ? "n" : null, c.libelle)); });
    tete.append(tr);
    var corps = el("tbody");
    t.rangees.forEach(function (r) {
      var ligne = el("tr", r.sorte === "partie" ? "partie" : (r.sorte === "sous_total" || r.sorte === "total_general") ? "total" : null);
      if (r.sorte === "partie") {
        var td = el("td", null, r.cellules[0] || "");
        td.colSpan = t.colonnes.length;
        ligne.append(td);
      } else {
        t.colonnes.forEach(function (c, i) {
          var texte = r.cellules[i] || "";
          var info = r.infos && r.infos[i];
          var td = el("td", c.a_droite ? "n" : null);
          if (info) {
            var b = el("span", "bulle source", texte);
            b.tabIndex = 0;
            b.setAttribute("data-bulle", info);
            td.append(b);
          } else {
            td.textContent = texte;
          }
          if (c.a_droite) td.setAttribute("data-libelle", c.libelle);
          ligne.append(td);
        });
      }
      corps.append(ligne);
    });
    table.append(tete, corps);
    return table;
  }

  function montrer(r) {
    poserLesCases(r.cases);
    var out = $("resultat");
    out.textContent = "";
    if (r.chiffres) {
      out.append(chiffres(r.chiffres));
    } else if (r.refus) {
      out.append(el("p", "refus", r.refus));
    } else {
      out.append(el("p", "attente", r.phrase));
    }
    if (r.barres) out.append(barres(r.barres));
    if (r.detail) {
      out.append(el("h2", null, "Le détail"), detail(r.detail));
      // Le bulletin en clair se demande quand on l'ouvre : la route ne le fait pas sans cela.
      var repli = el("details", "avance");
      repli.append(el("summary", null, "Le bulletin en clair"));
      if (r.bulletin) repli.append(bulletin(r.bulletin));
      repli.open = enClairOuvert;
      repli.addEventListener("toggle", function () {
        if (repli.open === enClairOuvert) return;
        enClairOuvert = repli.open;
        if (enClairOuvert && !r.bulletin) calculer();
      });
      out.append(repli);
    }
    if (r.droits) {
      out.append(el("h2", null, "Droits"));
      var d = el("div", "droits");
      var p = el("p", null, r.droits.phrase + " ");
      var a = el("a", null, "Les compter avec les autres paies");
      a.href = "/droits/";
      p.append(a);
      d.append(p);
      out.append(d);
    }
    if (r.suppose && r.suppose.length) {
      out.append(el("h2", null, "Ce que le calcul suppose"));
      var ul = el("ul", "suppose");
      r.suppose.forEach(function (s) { ul.append(el("li", null, s)); });
      out.append(ul, el("p", "aide", "Chaque supposition se change sous « Plus de précisions »."));
    }
    placer();
  }

  demarrer();
})();
