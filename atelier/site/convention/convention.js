// LA PAGE D'UNE CONVENTION COLLECTIVE (puppetpaie.fr/convention/?idcc=…&article=…&passage=…). Elle ne décide rien :
// elle prend le texte de la convention là où GitHub le sert (`TEXTES_SERVIS`, la même adresse que le logiciel prend à
// son ouverture : droit::texte_de_convention::TEXTES_SERVIS), le pose dans la compagnie fictive du moteur du
// navigateur (le worker de la démo, /demo/moteur.js, comme la page des droits), et demande la route `convention`,
// celle du logiciel : le plan, l'article, le passage surligné, et les liens, sont ce que la route rend. Les clés de
// l'adresse sont celles de la route (droit::texte_de_convention::CLES_DE_L_ADRESSE) : un lien du logiciel ouvre ici
// la même page. Un lien du plan redemande la route, sans recharger le moteur.
"use strict";

(function () {
  // L'adresse où GitHub sert le texte de chaque convention (`<IDCC>.json`), celle de TEXTES_SERVIS.
  var TEXTES_SERVIS = "https://raw.githubusercontent.com/LeandreSimioni/PuppetPaie/main/conventions/";
  // Les clés de l'adresse d'une page de la convention, celles de CLES_DE_L_ADRESSE, dans leur ordre.
  var CLES = ["idcc", "article", "passage"];

  var $ = function (id) { return document.getElementById(id); };
  var echapper = function (s) {
    return String(s === undefined || s === null ? "" : s)
      .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");
  };

  // L'AVIS DE LA PAGE : chaque erreur s'y ajoute, au-dessus du bouton qui recharge.
  function avis(texte) {
    $("attente").classList.add("cache");
    var a = $("avis");
    var b = a.querySelector("button");
    if (!b) {
      b = document.createElement("button");
      b.type = "button";
      b.textContent = "Recharger la page";
      b.addEventListener("click", function () { location.reload(); });
      a.append(b);
    }
    var p = document.createElement("p");
    p.textContent = texte;
    a.insertBefore(p, b);
    a.classList.remove("cache");
  }
  var texteDErreur = function (e) { return String((e && e.message) || e); };

  // ---------------------------------------------------------------- le moteur

  var worker = null;
  var port = null;
  var prochain = 1;
  var attentes = {};
  var poses = [];

  // Une demande au moteur (`/api/<route>` ou `/lanceur/<geste>`) : sa réponse, lue ({ ok, resultat, refus }).
  function demander(adresse, corpsJson) {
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
      var corps = new TextEncoder().encode(JSON.stringify(corpsJson)).buffer;
      port.postMessage({ id: id, methode: "POST", adresse: adresse, entetes: { "content-type": "application/json" }, corps: corps }, [corps]);
    });
  }
  // Une route : son résultat, ou son refus levé.
  function route(nom, charge) {
    return demander("/api/" + nom, charge).then(function (r) {
      if (!r.ok) throw new Error(r.refus.phrase);
      return r.resultat;
    });
  }
  // Les fichiers posés dans un dossier du disque du moteur : vrai si le worker les a posés.
  function poser(chemin, fichiers) {
    return new Promise(function (rendre) {
      poses.push(rendre);
      worker.postMessage({ quoi: "poser", chemin: chemin, fichiers: fichiers });
    });
  }

  function demarrer() {
    return new Promise(function (pret, tombe) {
      if (typeof WebAssembly !== "object" || typeof DecompressionStream !== "function") {
        tombe(new Error("Ce navigateur ne peut pas montrer la convention. Essayez un navigateur à jour."));
        return;
      }
      try {
        worker = new Worker("/demo/moteur.js", { type: "module" });
      } catch (e) {
        tombe(new Error("Le logiciel ne peut pas démarrer dans ce navigateur."));
        return;
      }
      worker.onerror = function () { tombe(new Error("Le logiciel ne s'est pas chargé.")); };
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
          pret();
        } else if (m.quoi === "pose") {
          var f = poses.shift();
          if (f) f(m.ok);
        } else if (m.quoi === "refus") {
          tombe(new Error("Le logiciel refuse de démarrer : " + m.phrase));
        } else if (m.quoi === "echec") {
          tombe(new Error("Le logiciel n'a pas pu démarrer : " + m.phrase));
        } else if (m.quoi === "tombe") {
          avis("Le logiciel s'est arrêté sur une erreur. C'est un défaut du logiciel, pas une erreur de votre part.");
        }
      };
      worker.postMessage({ quoi: "demarrer" });
    });
  }

  // La compagnie fictive de la démo : la route `convention` lit le texte dans sa configuration. Le moteur l'ouvre
  // (le geste `choisir` de l'accueil) ; son dossier est le chemin que la route `compagnies` rend.
  function ouvrirLaFictive() {
    return route("compagnies", {}).then(function (liste) {
      var f = liste.compagnies.filter(function (t) { return !t.reelle; })[0];
      if (!f) throw new Error("La démo ne porte aucune compagnie fictive.");
      return demander("/lanceur/choisir", [f.id]).then(function (g) {
        if (!g.ok) throw new Error(g.refus.phrase);
        return f.chemin;
      });
    });
  }

  // ---------------------------------------------------------------- l'adresse de la page

  // La charge de la route, depuis l'adresse (`?idcc=…&article=…&passage=…`) : ce qui est écrit, rien de plus.
  function chargeDe(recherche) {
    var p = new URLSearchParams(recherche);
    var charge = {};
    CLES.forEach(function (k) {
      var v = p.get(k);
      if (v !== null && v !== "") charge[k] = v;
    });
    return charge;
  }

  // ---------------------------------------------------------------- le dessin (celui du logiciel, js/convention.js)

  function morceau(m) {
    var balise = { gras: "strong", italique: "em", souligne: "u", exposant: "sup", gris: "span", petit: "small" };
    return (m.styles || []).reduceRight(function (h, s) {
      var b = balise[s];
      return b === "span" ? '<span class="gris">' + h + "</span>" : "<" + b + ">" + h + "</" + b + ">";
    }, echapper(m.texte));
  }
  function lignes(a) {
    return a.lignes.map(function (l) { return l.map(morceau).join(""); }).join("<br>");
  }
  function alignement(a, prefixe) { return a ? " " + (prefixe || "al") + "-" + a : ""; }

  // Les blocs d'un article, chacun marqué de son endroit (ses rangs, joints d'un point), comme la route les compte.
  function blocs(liste, chemin) {
    return liste.map(function (b, k) {
      var ici = chemin.concat([k]);
      var e = 'data-endroit="' + ici.join(".") + '"';
      if (b.paragraphe) return "<p " + e + ' class="c-alinea' + alignement(b.paragraphe.alignement) + '">' + lignes(b.paragraphe) + "</p>";
      if (b.texte) return "<div " + e + ' class="c-alinea' + alignement(b.texte.alignement) + '">' + lignes(b.texte) + "</div>";
      if (b.division) return "<div " + e + ' class="c-division' + alignement(b.division.alignement) + '">' + blocs(b.division.blocs, ici) + "</div>";
      var t = b.tableau;
      var rangee = function (r, i) {
        return '<tr data-endroit="' + ici.concat([i]).join(".") + '" class="' + alignement(r.alignement).trim() + '">' + r.cases.map(function (c, j) {
          var entete = !!c.entete, x = c.entete || c.donnee, la = ici.concat([i, j]);
          var etendue = (x.colonnes ? ' colspan="' + x.colonnes + '"' : "") + (x.rangees ? ' rowspan="' + x.rangees + '"' : "");
          var classe = alignement(x.alignement).trim() + alignement(x.alignement_vertical, "va");
          var nom = entete ? "th" : "td";
          return "<" + nom + ' data-endroit="' + la.join(".") + '"' + etendue + ' class="' + classe + '">' + blocs(x.blocs, la) + "</" + nom + ">";
        }).join("") + "</tr>";
      };
      var n = (t.entete || []).length;
      return "<div " + e + ' class="c-cadre"><table class="c-tableau">' + (n ? "<thead>" + t.entete.map(rangee).join("") + "</thead>" : "")
        + "<tbody>" + t.rangees.map(function (r, i) { return rangee(r, n + i); }).join("") + "</tbody></table></div>";
    }).join("");
  }

  // Un lien vers un article : l'adresse que la route rend (une page de la convention).
  function lien(l, classe) {
    return '<a class="' + classe + '" data-route href="' + echapper(l.adresse) + '">' + echapper(l.libelle) + "</a>";
  }
  function plan(elements) {
    return elements.map(function (x) {
      if (x.section) {
        return '<details class="c-section"' + (x.section.ouvert ? " open" : "") + "><summary>" + echapper(x.section.titre) + "</summary>"
          + plan(x.section.contenu) + "</details>";
      }
      return lien(x.article, "c-article" + (x.article.ouvert === "ici" ? " ici" : ""));
    }).join("");
  }

  function dessiner(c) {
    var rubriques = c.plan.map(function (r) {
      return '<div class="c-rubrique"><b>' + echapper(r.titre) + "</b>" + r.textes.map(function (t) {
        return '<details class="c-texte"' + (t.ouvert ? " open" : "") + "><summary>" + echapper(t.titre)
          + (t.dit ? "<small>" + echapper(t.dit) + "</small>" : "") + "</summary>" + plan(t.contenu) + "</details>";
      }).join("") + "</div>";
    }).join("");
    var a = c.article;
    var voisin = function (l) { return l ? lien(l, "c-voisin") : "<span></span>"; };
    return '<div class="convention">'
      + '<nav class="c-plan"><p class="c-titre">' + echapper(c.titre) + "</p>" + rubriques + "</nav>"
      + '<article class="c-lecture"><header class="c-entete">'
      + '<p class="c-d-ou">' + echapper(a.texte) + "</p>"
      + "<h3>" + echapper(a.titre) + "</h3>"
      + (a.chemin ? '<p class="c-chemin">' + a.chemin.map(echapper).join(" › ") + "</p>" : "")
      + '<p class="c-etat">' + echapper(a.etat) + "</p></header>"
      + '<div class="c-corps">' + blocs(a.blocs, []) + "</div>"
      + (a.nota ? '<aside class="c-nota">' + blocs(a.nota, ["nota"]) + "</aside>" : "")
      + '<footer class="c-liens">' + voisin(a.precedent)
      + '<a href="' + echapper(a.legifrance.adresse) + '" target="_blank" rel="noopener">' + echapper(a.legifrance.libelle) + "</a>"
      + voisin(a.suivant) + "</footer>"
      + '<p class="c-source">' + echapper(c.source) + "</p></article></div>";
  }

  // La réponse de la route : ses phrases, et le texte qu'elle rend ; les endroits qu'elle nomme se marquent (le passage
  // surligné, sur lequel la page s'ouvre ; les cases d'un nombre).
  function montrer(r) {
    $("attente").classList.add("cache");
    var page = $("convention");
    var c = r.convention;
    if (c) document.title = c.titre + " — PuppetPaie";
    var phrases = [r.phrase].concat(r.phrases || []).filter(function (p) { return p; });
    page.innerHTML = phrases.map(function (p) { return "<p>" + echapper(p) + "</p>"; }).join("") + (c ? dessiner(c) : "");
    if (!c) return;
    var corps = page.querySelector(".c-corps");
    var marquer = function (endroits, classe) {
      (endroits || []).forEach(function (e) {
        var x = corps.querySelector('[data-endroit="' + e.join(".") + '"]');
        if (x) x.classList.add(classe);
      });
    };
    marquer(c.article.nombres, "nombre");
    marquer(c.article.surligne, "surligne");
    var ici = page.querySelector(".c-article.ici");
    if (ici) ici.scrollIntoView({ block: "nearest" });
    var premier = corps.querySelector(".surligne");
    if (premier) premier.scrollIntoView({ block: "center" });
  }

  // ---------------------------------------------------------------- la page

  var dossier = null;
  var posee = null;

  // L'IDCC de l'adresse : son texte, pris chez GitHub, posé dans la fictive (une fois par convention), puis la route.
  function ouvrir(recherche) {
    var charge = chargeDe(recherche);
    if (!charge.idcc) {
      avis("L'adresse ne nomme aucune convention : ajoutez ?idcc= suivi de son numéro (3090 par exemple).");
      return Promise.resolve();
    }
    var pret = posee === charge.idcc ? Promise.resolve() : fetch(TEXTES_SERVIS + encodeURIComponent(charge.idcc) + ".json").then(function (r) {
      if (r.status === 404) throw new Error("Le texte de la convention " + charge.idcc + " n'est pas publié.");
      if (!r.ok) throw new Error("Le texte de la convention ne se télécharge pas (code " + r.status + ").");
      return r.arrayBuffer();
    }).then(function (octets) {
      return poser(dossier + "/config/conventions", [{ nom: charge.idcc + ".json", octets: octets }]);
    }).then(function (ok) {
      if (!ok) throw new Error("Le texte de la convention ne se pose pas dans le logiciel.");
      posee = charge.idcc;
    });
    return pret.then(function () { return route("convention", charge); }).then(montrer);
  }

  // Un lien que la route rend (une autre page de la convention) redemande la route, sans recharger le moteur.
  document.addEventListener("click", function (e) {
    var a = e.target.closest && e.target.closest("a[data-route]");
    if (!a || e.ctrlKey || e.metaKey || e.shiftKey || e.button !== 0) return;
    e.preventDefault();
    var u = new URL(a.getAttribute("href"), location.href);
    history.pushState(null, "", location.pathname + u.search);
    ouvrir(u.search).catch(function (x) { avis(texteDErreur(x)); });
  });
  window.addEventListener("popstate", function () {
    ouvrir(location.search).catch(function (x) { avis(texteDErreur(x)); });
  });

  demarrer()
    .then(ouvrirLaFictive)
    .then(function (chemin) {
      dossier = chemin;
      return ouvrir(location.search);
    })
    .catch(function (e) { avis(texteDErreur(e)); });
})();
