// LA PAGE D'UNE CONVENTION COLLECTIVE (puppetpaie.fr/convention/?…). Elle ne décide rien : elle démarre le moteur du
// navigateur (le worker de la démo, /demo/moteur.js, comme la page des droits), passe à la route `convention`, celle du
// logiciel, les paramètres de son adresse que la fiche de la route déclare ; la route dit où le texte est servi et où il
// se pose (`servi`) : à la première ouverture d'une convention, la page le télécharge, le pose dans la compagnie fictive
// et redemande la route, et montre ainsi toujours le texte servi. Le plan, l'article,
// le passage surligné et les liens sont ce que la route rend ; un lien du logiciel ouvre ici la même page. Un lien du
// plan redemande la route, sans recharger le moteur.
"use strict";

(function () {
  var $ = function (id) { return document.getElementById(id); };
  var echapper = function (s) {
    return String(s === undefined || s === null ? "" : s)
      .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");
  };

  // L'AVIS DE LA PAGE : chaque erreur s'y ajoute, au-dessus du bouton qui recharge.
  function avis(texte) {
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
    paraitre();
  }

  // LA PAGE PARAÎT, d'un coup : son premier écran dessiné et ses polices là, ou l'avis qui dit pourquoi elle n'en a pas.
  function paraitre() {
    document.fonts.ready.then(function () { $("attente").classList.add("cache"); });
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
  // Une fictive livrée qui n'est pas encore là (`a_telecharger`) : la route `fictives-telecharger` la pose ; elle se
  // relit, dans le délai qu'elle dit, jusqu'à ce qu'elle soit finie.
  function venir(f) {
    if (!f.a_telecharger) return Promise.resolve();
    return route("fictives-telecharger", { compagnie: f.id }).then(function (a) {
      if (a.fini) return null;
      return new Promise(function (ok) { setTimeout(ok, a.relire_ms); }).then(function () { return venir(f); });
    });
  }

  function ouvrirLaFictive() {
    return route("compagnies", {}).then(function (liste) {
      var f = liste.compagnies.filter(function (t) { return !t.reelle; })[0];
      if (!f) throw new Error("La démo ne porte aucune compagnie fictive.");
      return venir(f).then(function () { return demander("/lanceur/choisir", [f.id]); }).then(function (g) {
        if (!g.ok) throw new Error(g.refus.phrase);
        return f.chemin;
      });
    });
  }

  // ---------------------------------------------------------------- l'adresse de la page

  // Les clés de la charge de la route `convention`, telles que sa fiche les déclare (le catalogue du moteur, la route
  // `routes`), et parmi elles celles sans lesquelles la route ne se fait pas : la page n'en écrit aucune.
  var CLES = null;
  var EXIGEES = null;
  function lireLesCles() {
    return route("routes", { avance: true }).then(function (c) {
      var f = c.routes.filter(function (x) { return x.nom === "convention"; })[0];
      if (!f) throw new Error("Le logiciel ne porte pas la route de la convention.");
      CLES = f.charge.map(function (x) { return x.nom; });
      EXIGEES = f.charge.filter(function (x) { return x.obligatoire; }).map(function (x) { return x.nom; });
    });
  }

  // La charge de la route : les paramètres de l'adresse que sa fiche déclare, tels qu'écrits ; un autre paramètre (celui
  // qu'un réseau social ajoute à un lien) ne part pas.
  function chargeDe(recherche) {
    var charge = {};
    new URLSearchParams(recherche).forEach(function (v, k) {
      if (v !== "" && CLES.indexOf(k) >= 0) charge[k] = v;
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
  // Un titre du plan (un texte, une section) : déplié quand il porte l'article ouvert, sinon un lien vers son premier article.
  function titre(x, classe) {
    var t = echapper(x.titre) + (x.dit ? "<small>" + echapper(x.dit) + "</small>" : "");
    if (!x.contenu) return '<a class="' + classe + ' c-ferme" data-route href="' + echapper(x.adresse) + '">' + t + "</a>";
    return '<details class="' + classe + '" open><summary>' + t + "</summary>" + plan(x.contenu) + "</details>";
  }
  function plan(elements) {
    return elements.map(function (x) {
      return x.section ? titre(x.section, "c-section") : lien(x.article, "c-article" + (x.article.ouvert === "ici" ? " ici" : ""));
    }).join("");
  }

  function dessiner(c) {
    var rubriques = c.plan.map(function (r) {
      return '<div class="c-rubrique">' + (r.contenu
        ? "<b>" + echapper(r.titre) + "</b>" + r.contenu.map(function (t) { return titre(t, "c-texte"); }).join("")
        : '<b><a class="c-ferme" data-route href="' + echapper(r.adresse) + '">' + echapper(r.titre) + "</a></b>") + "</div>";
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

  // L'ADRESSE NE DIT PAS QUELLE CONVENTION : celles dont le texte est servi (la route `conventions-prises`), chacune un lien
  // vers sa page, fait des clés que la route `convention` exige.
  function choisir(r) {
    paraitre();
    document.title = "Convention collective — PuppetPaie";
    $("convention").innerHTML = "<p>Choisissez votre convention.</p><ul class=\"choix\">" + r.conventions.map(function (c) {
      var adresse = "?" + EXIGEES.map(function (k) { return encodeURIComponent(k) + "=" + encodeURIComponent(c[k]); }).join("&");
      return '<li><a data-route href="' + echapper(adresse) + '"><span class="gris">' + echapper(c.idcc) + "</span><span>" + echapper(c.nom) + "</span></a></li>";
    }).join("") + "</ul>";
  }

  // La réponse de la route : ses phrases, et le texte qu'elle rend ; les endroits qu'elle nomme se marquent (le passage
  // surligné, sur lequel la page s'ouvre ; les cases d'un nombre).
  function montrer(r) {
    paraitre();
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
  // Les conventions dont le texte servi est posé dans la fictive, depuis l'ouverture de l'onglet.
  // (chacune son fichier, `{ nom, octets }`) : le worker vide le dossier avant d'y poser, tous s'y reposent ensemble.
  var posees = {};

  // La route ; à la première ouverture d'une convention dans l'onglet, son texte se prend là où la route dit qu'il est
  // servi, se pose là où elle dit (à la place de celui que la fictive porterait), et la route se redemande : la page
  // montre toujours le texte servi.
  function ouvrir(recherche) {
    var charge = chargeDe(recherche);
    if (EXIGEES.some(function (k) { return !(k in charge); })) return route("conventions-prises", {}).then(choisir);
    return route("convention", charge).then(function (r) {
      var s = r.servi;
      if (posees[charge.idcc] || !s.adresse) return r;
      return fetch(s.adresse).then(function (reponse) {
        if (reponse.status === 404) throw new Error("Le texte de cette convention n'est pas publié.");
        if (!reponse.ok) throw new Error("Le texte de la convention ne se télécharge pas (code " + reponse.status + ").");
        return reponse.arrayBuffer();
      }).then(function (octets) {
        posees[charge.idcc] = { nom: s.nom, octets: octets };
        return poser(dossier + "/" + s.dossier, Object.keys(posees).map(function (k) { return posees[k]; }));
      }).then(function (ok) {
        if (!ok) {
          delete posees[charge.idcc];
          throw new Error("Le texte de la convention ne se pose pas dans le logiciel.");
        }
        return route("convention", charge);
      }).catch(function (x) {
        // Sans le texte servi, la page montre ce que la route vient de rendre (le texte que la fictive porte, ou sa
        // phrase), et l'avis dit pourquoi au-dessus.
        montrer(r);
        throw x;
      });
    }).then(montrer);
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
      return lireLesCles();
    })
    .then(function () {
      return ouvrir(location.search);
    })
    .catch(function (e) { avis(texteDErreur(e)); });
})();
