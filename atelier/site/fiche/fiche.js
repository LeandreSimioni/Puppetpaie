// La page « Remplir ma fiche » (puppetpaie.fr/fiche/). Elle ne connaît aucune question à l'avance : le lien du
// courriel dit, dans son fragment (que le navigateur n'envoie jamais au serveur), l'empreinte du formulaire (f), les
// questions à poser (q), le code de la demande (code), l'adresse de la compagnie (a) et l'objet de la réponse (s).
// Elle charge le formulaire que le moteur publie (formulaires/<f>.js, qui appelle ficheFormulaire), dessine les
// questions que le lien nomme, vérifie ce que leur forme dit (une politesse : le logiciel revérifie tout à la relève),
// puis compose la réponse selon la grammaire du formulaire et ouvre la messagerie du salarié. Après un code postal, elle
// charge ses communes (communes/<deux premiers chiffres>.js, qui appelle ficheCommunes) ; après un numéro de sécurité
// sociale, la commune de naissance qu'il dit (naissance/<deux caractères>.js, qui appelle ficheNaissances). Elle ne garde rien :
// ni stockage, ni requête.
"use strict";

(function () {
  var $ = function (id) { return document.getElementById(id); };

  function avis(texte) {
    var a = $("avis");
    a.textContent = texte;
    a.classList.remove("cache");
  }

  var REPONDRE_AU_COURRIEL = "Réponds directement au courriel que tu as reçu : recopie les lignes qu'il donne, chacune suivie de ta réponse.";

  // Le fragment du lien : f, q, code, a, s.
  function lireLeLien() {
    var parties = {};
    var fragment = location.hash.replace(/^#/, "");
    if (!fragment) return null;
    var morceaux = fragment.split("&");
    for (var i = 0; i < morceaux.length; i++) {
      var k = morceaux[i].indexOf("=");
      if (k < 0) return null;
      try {
        parties[morceaux[i].slice(0, k)] = decodeURIComponent(morceaux[i].slice(k + 1));
      } catch (e) {
        return null;
      }
    }
    if (!/^[0-9a-f]{16}$/.test(parties.f || "")) return null;
    if (!/^FIC-[A-Z0-9]{6}$/.test(parties.code || "")) return null;
    if (!/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(parties.a || "")) return null;
    if (typeof parties.q !== "string" || typeof parties.s !== "string") return null;
    return { formulaire: parties.f, questions: parties.q.split(",").filter(Boolean), code: parties.code, adresse: parties.a, objet: parties.s };
  }

  // ---------------------------------------------------------------- ce que la page vérifie

  function chiffres(t) { return t.replace(/[\s.\-]/g, ""); }

  // Le reste par 97 d'un nombre écrit en chiffres, de toute longueur.
  function reste97(t) {
    var r = 0;
    for (var i = 0; i < t.length; i++) r = (r * 10 + (t.charCodeAt(i) - 48)) % 97;
    return r;
  }

  // JJ/MM/AAAA, ou AAAA-MM-JJ, que le remplissage automatique du navigateur peut écrire : les deux que la relève lit.
  function dateJuste(t) {
    var m = /^\s*(\d{1,2})[\/.\- ](\d{1,2})[\/.\- ](\d{4})\s*$/.exec(t);
    var iso = /^\s*(\d{4})-(\d{1,2})-(\d{1,2})\s*$/.exec(t);
    if (!m && !iso) return false;
    var j = m ? +m[1] : +iso[3], mo = m ? +m[2] : +iso[2], a = m ? +m[3] : +iso[1];
    var d = new Date(a, mo - 1, j);
    return d.getFullYear() === a && d.getMonth() === mo - 1 && d.getDate() === j;
  }

  // La clé du NIR : 97 moins le reste du NIR par 97 (la Corse, 2A et 2B, se compte 19 et 18). Même règle que la relève.
  function nirJuste(t) {
    var n = chiffres(t).toUpperCase();
    if (!/^\d{5}(\d{2}|2A|2B)\d{8}$/.test(n)) return false;
    var treize = n.slice(0, 13).replace("2A", "19").replace("2B", "18");
    return 97 - reste97(treize) === +n.slice(13);
  }

  // La clé d'un IBAN : les quatre premiers signes à la fin, chaque lettre en nombre (A = 10), le reste par 97 vaut 1.
  function ibanJuste(t) {
    var i = t.replace(/\s/g, "").toUpperCase();
    if (!/^[A-Z]{2}\d{2}[A-Z0-9]{11,30}$/.test(i)) return false;
    var tourne = (i.slice(4) + i.slice(0, 4)).replace(/[A-Z]/g, function (c) { return String(c.charCodeAt(0) - 55); });
    return reste97(tourne) === 1;
  }

  var VERIFIER = {
    date: function (t) { return dateJuste(t) ? null : "Écris-la JJ/MM/AAAA, par exemple 14/07/1990."; },
    nir: function (t) { return nirJuste(t) ? null : "Ce numéro ne semble pas juste : vérifie ses 15 chiffres."; },
    code_postal: function (t) { return /^\d{5}$/.test(t.replace(/\s/g, "")) ? null : "Cinq chiffres."; },
    departement: function (t) { return /^(0[1-9]|[1-9]\d|2A|2B)$/i.test(t.trim()) ? null : "Deux caractères, comme 75 ou 2A."; },
    iban: function (t) { return ibanJuste(t) ? null : "Cet IBAN ne semble pas juste : vérifie-le sur ton RIB."; },
    bic: function (t) { return /^[A-Z]{6}[A-Z0-9]{2}([A-Z0-9]{3})?$/i.test(t.replace(/\s/g, "")) ? null : "8 ou 11 caractères, sur ton RIB."; }
  };

  // ---------------------------------------------------------------- le dessin

  var lien = null;
  var formulaire = null;
  // Par clé : { question, bloc, champ, liste (les communes d'un code postal), cpDeLaListe, aucun, choix, faute }.
  // Sans prototype : une clé du lien comme « constructor » n'y trouve rien.
  var cases = Object.create(null);

  function element(nom, classe, texte) {
    var e = document.createElement(nom);
    if (classe) e.className = classe;
    if (texte) e.textContent = texte;
    return e;
  }

  // Le lien qui ouvre la messagerie vers l'adresse de la réponse.
  function versLAdresse() {
    var a = element("a", null, lien.adresse);
    a.href = "mailto:" + encodeURIComponent(lien.adresse).replace(/%40/g, "@");
    return a;
  }

  // Une phrase où l'adresse de la réponse est un lien : `avant`, l'adresse, `apres`.
  function phraseAvecLAdresse(nom, avant, apres) {
    var e = element(nom, null, avant);
    e.appendChild(versLAdresse());
    e.appendChild(document.createTextNode(apres));
    return e;
  }

  function dessinerQuestion(q) {
    var id = "q-" + q.cle;
    var bloc = element(q.forme === "choix" ? "fieldset" : "div", "question");
    var titre = element(q.forme === "choix" ? "legend" : "label", null, q.libelle);
    if (q.forme !== "choix") titre.htmlFor = id;
    if (q.facultative) titre.appendChild(element("span", "facultatif", " (facultatif)"));
    bloc.appendChild(titre);
    var c = { question: q, bloc: bloc, champ: null, liste: null, cpDeLaListe: null, aucun: null, choix: [], faute: element("p", "faute cache") };
    if (q.forme === "choix") {
      var liste = element("div", "choix");
      (q.choix || []).forEach(function (ch) {
        var l = element("label");
        var r = document.createElement("input");
        r.type = "radio";
        r.name = id;
        r.value = ch.valeur;
        l.appendChild(r);
        l.appendChild(element("span", null, ch.libelle));
        liste.appendChild(l);
        c.choix.push(r);
      });
      bloc.appendChild(liste);
    } else if (q.forme === "liste") {
      // Une longue liste (les pays) : une liste déroulante, ses choix tels que le formulaire les déclare.
      var menu = document.createElement("select");
      menu.id = id;
      menu.autocomplete = q.autocomplete || "off";
      (q.choix || []).forEach(function (ch) {
        var o = document.createElement("option");
        o.value = ch.valeur;
        o.textContent = ch.libelle;
        menu.appendChild(o);
      });
      menu.addEventListener("change", function () { c.faute.classList.add("cache"); });
      bloc.appendChild(menu);
      c.champ = menu;
    } else {
      var champ = document.createElement("input");
      champ.type = "text";
      champ.id = id;
      // Le jeton que la question déclare : le navigateur propose ce qu'il sait ; sans jeton, rien.
      champ.autocomplete = q.autocomplete || "off";
      champ.spellcheck = false;
      if (q.forme === "date") { champ.inputMode = "numeric"; champ.placeholder = "JJ/MM/AAAA"; }
      if (q.forme === "nir" || q.forme === "code_postal") champ.inputMode = "numeric";
      champ.addEventListener("blur", function () { verifier(c); });
      champ.addEventListener("input", function () { c.faute.classList.add("cache"); });
      bloc.appendChild(champ);
      c.champ = champ;
      // Une commune : la liste de son code postal, qui remplace la case quand La Poste le connaît (poserLesCommunes).
      if (q.forme === "commune") {
        var communesDuCp = document.createElement("select");
        communesDuCp.className = "cache";
        communesDuCp.autocomplete = q.autocomplete || "off";
        communesDuCp.addEventListener("change", function () { c.faute.classList.add("cache"); });
        bloc.appendChild(communesDuCp);
        c.liste = communesDuCp;
      }
    }
    if (q.aide) bloc.appendChild(element("p", "aide", q.aide));
    // L'explication longue que le formulaire déclare : derrière « En savoir plus », sans script.
    if (q.explication) {
      var plus = element("details", "plus");
      plus.appendChild(element("summary", null, "En savoir plus"));
      plus.appendChild(element("p", null, q.explication));
      // L'exemple chiffré que le moteur a calculé : une ligne par chiffre, telles qu'il les compose.
      if (q.exemple && q.exemple.length) {
        var exemple = element("div", "exemple");
        q.exemple.forEach(function (ligne) { exemple.appendChild(element("p", null, ligne)); });
        plus.appendChild(exemple);
      }
      bloc.appendChild(plus);
    }
    if (q.aucun) {
      var l = element("label", "aucun");
      var coche = document.createElement("input");
      coche.type = "checkbox";
      l.appendChild(coche);
      l.appendChild(element("span", null, q.aucun));
      coche.addEventListener("change", function () { basculer(c); montrerLesConditions(); });
      bloc.appendChild(l);
      c.aucun = coche;
      // Cochée d'avance quand le formulaire le déclare (c'est l'usage) : comme si la personne l'avait cochée.
      if (q.aucun_coche) { coche.checked = true; basculer(c); }
    }
    bloc.appendChild(c.faute);
    return c;
  }

  // « Je n'en ai pas » coché : la case se vide et se ferme.
  function basculer(c) {
    var ferme = c.aucun && c.aucun.checked;
    if (c.champ) { c.champ.disabled = ferme; if (ferme) c.champ.value = ""; }
    c.choix.forEach(function (r) { r.disabled = ferme; if (ferme) r.checked = false; });
    if (ferme) c.faute.classList.add("cache");
  }

  // Une question qui dépend d'une autre ne se montre que si cette autre a pour réponse « aucun ».
  function montrerLesConditions() {
    Object.keys(cases).forEach(function (cle) {
      var c = cases[cle];
      var p = c.question.si_aucun;
      if (!p) return;
      var parent = cases[p];
      var ouverte = !!(parent && parent.aucun && parent.aucun.checked && montree(parent));
      c.bloc.classList.toggle("cache", !ouverte);
    });
  }

  function montree(c) { return !c.bloc.classList.contains("cache"); }

  function valeur(c) {
    if (c.aucun && c.aucun.checked) return formulaire.reponse.aucun;
    if (c.liste && !c.liste.classList.contains("cache")) return c.liste.value;
    if (c.champ) return c.champ.value.trim();
    for (var i = 0; i < c.choix.length; i++) if (c.choix[i].checked) return c.choix[i].value;
    return "";
  }

  function verifier(c) {
    var v = valeur(c);
    var f = VERIFIER[c.question.forme];
    var faute = (!v || v === formulaire.reponse.aucun || !f) ? null : f(v);
    c.faute.textContent = faute || "";
    c.faute.classList.toggle("cache", !faute);
    return !faute;
  }

  // ---------------------------------------------------------------- les communes de La Poste

  // Par les deux premiers chiffres d'un code postal : ses codes postaux et leurs communes, tels que communes/<deux>.js
  // les donne (il appelle ficheCommunes) ; null tant qu'il se charge ; vide s'il ne se charge pas (la commune s'écrit).
  var communes = Object.create(null);

  window.ficheCommunes = function (debut, parCodePostal) {
    communes[debut] = parCodePostal;
    poserLesCommunes();
  };

  // Le code postal qu'une question « commune » suit, cinq chiffres, ou "".
  function codePostalDe(c) {
    var q = cases[c.question.communes_du];
    var cp = q && q.champ ? q.champ.value.replace(/\s/g, "") : "";
    return /^\d{5}$/.test(cp) ? cp : "";
  }

  function chargerLesCommunes(cp) {
    var debut = cp.slice(0, 2);
    if (debut in communes) return;
    communes[debut] = null;
    var s = document.createElement("script");
    s.src = "communes/" + debut + ".js";
    s.onerror = function () { communes[debut] = Object.create(null); poserLesCommunes(); };
    document.body.appendChild(s);
  }

  // Comme le moteur compare un nom à celui de La Poste (droit::communes) : capitales sans accents, « SAINT » en « ST ».
  function comparable(t) {
    return t.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toUpperCase().replace(/[^A-Z0-9]+/g, " ").trim()
      .split(" ").map(function (m) { return m === "SAINT" ? "ST" : m === "SAINTE" ? "STE" : m; }).join(" ");
  }

  // Une commune se choisit dans la liste de son code postal quand La Poste la connaît ; sinon (un CEDEX, une adresse à
  // l'étranger, la liste pas encore chargée), elle s'écrit.
  function poserLesCommunes() {
    Object.keys(cases).forEach(function (cle) {
      var c = cases[cle];
      if (!c.liste) return;
      var cp = codePostalDe(c);
      var parCp = cp ? communes[cp.slice(0, 2)] : null;
      var liste = parCp && parCp[cp];
      if (liste && liste.length) {
        if (c.cpDeLaListe !== cp) {
          var ecrite = comparable(c.champ.value);
          c.liste.textContent = "";
          if (liste.length > 1) {
            var vide = document.createElement("option");
            vide.value = "";
            vide.textContent = "— à choisir —";
            c.liste.appendChild(vide);
          }
          // Chaque commune : ce que la liste en montre, son acheminement (ce que la réponse écrit), son nom.
          liste.forEach(function (commune) {
            var o = document.createElement("option");
            o.value = commune[1];
            o.textContent = commune[0];
            if (ecrite && (comparable(commune[1]) === ecrite || comparable(commune[2]) === ecrite)) o.selected = true;
            c.liste.appendChild(o);
          });
          c.cpDeLaListe = cp;
        }
        c.champ.classList.add("cache");
        c.champ.removeAttribute("id");
        c.liste.id = "q-" + cle;
        c.liste.classList.remove("cache");
      } else {
        if (c.cpDeLaListe && c.liste.value) c.champ.value = c.liste.value;
        c.cpDeLaListe = null;
        c.liste.classList.add("cache");
        c.liste.removeAttribute("id");
        c.champ.id = "q-" + cle;
        c.champ.classList.remove("cache");
      }
    });
  }

  function quandLeCodePostalChange() {
    Object.keys(cases).forEach(function (cle) {
      var c = cases[cle];
      if (!c.liste) return;
      var cp = codePostalDe(c);
      if (cp) chargerLesCommunes(cp);
    });
    poserLesCommunes();
  }

  // ---------------------------------------------------------------- la commune de naissance

  // Par les deux premiers caractères d'un code commune : chaque code et ses noms datés, [nom, début AAAAMMJJ, fin
  // AAAAMMJJ ou ""], tels que naissance/<deux>.js les donne (il appelle ficheNaissances) ; null tant qu'il se charge ;
  // vide s'il ne se charge pas (la commune s'écrit).
  var naissances = Object.create(null);

  window.ficheNaissances = function (debut, parCode) {
    naissances[debut] = parCode;
    poserLesNaissances();
  };

  // Le code commune que porte un numéro de sécurité sociale juste (ses caractères 6 à 10), ou "" : comme le moteur
  // (declarations::champs::commune_du_nir), celui d'une personne née, premier chiffre 1 ou 2, d'un département autre que 00.
  function communeDuNir(c) {
    var q = cases[c.question.naissance_du.nir];
    var t = q && q.champ ? q.champ.value : "";
    var n = chiffres(t).toUpperCase();
    return nirJuste(t) && /^[12]/.test(n) && n.slice(5, 7) !== "00" ? n.slice(5, 10) : "";
  }

  // La date de naissance en AAAAMMJJ, ou "".
  function naissanceDe(c) {
    var q = cases[c.question.naissance_du.date];
    var t = q && q.champ ? q.champ.value : "";
    if (!dateJuste(t)) return "";
    var m = /^\s*(\d{1,2})[\/.\- ](\d{1,2})[\/.\- ](\d{4})\s*$/.exec(t);
    var iso = /^\s*(\d{4})-(\d{1,2})-(\d{1,2})\s*$/.exec(t);
    var deux = function (n) { return (n.length < 2 ? "0" : "") + n; };
    return m ? m[3] + deux(m[2]) + deux(m[1]) : iso[1] + deux(iso[2]) + deux(iso[3]);
  }

  // Comme le moteur (droit::communes_de_naissance) : le nom que la commune portait le jour de la naissance, quand un
  // seul de ses noms couvre ce jour ; sans date, le seul nom que le code a porté ; sinon rien.
  function nomDeNaissance(noms, jour) {
    if (jour) {
      var couvrent = noms.filter(function (n) { return n[1] <= jour && (n[2] === "" || jour < n[2]); });
      return couvrent.length === 1 ? couvrent[0][0] : "";
    }
    var distincts = noms.map(function (n) { return n[0]; }).filter(function (nom, i, tous) { return tous.indexOf(nom) === i; });
    return distincts.length === 1 ? distincts[0] : "";
  }

  // Comme le moteur : seule une case vide reçoit la commune que dit le numéro ; ce qui y est écrit ne change pas.
  function poserLesNaissances() {
    Object.keys(cases).forEach(function (cle) {
      var c = cases[cle];
      if (!c.question.naissance_du || !c.champ) return;
      if (c.champ.value.trim() !== "") return;
      var code = communeDuNir(c);
      var parCode = code ? naissances[code.slice(0, 2)] : null;
      var noms = parCode && parCode[code];
      var nom = noms ? nomDeNaissance(noms, naissanceDe(c)) : "";
      c.champ.value = nom;
    });
  }

  function quandLeNirChange() {
    Object.keys(cases).forEach(function (cle) {
      var c = cases[cle];
      if (!c.question.naissance_du) return;
      var code = communeDuNir(c);
      var debut = code.slice(0, 2);
      if (code && !(debut in naissances)) {
        naissances[debut] = null;
        var s = document.createElement("script");
        s.src = "naissance/" + debut + ".js";
        s.onerror = function () { naissances[debut] = Object.create(null); poserLesNaissances(); };
        document.body.appendChild(s);
      }
    });
    poserLesNaissances();
  }

  // ---------------------------------------------------------------- la réponse

  function composer() {
    var g = formulaire.reponse;
    var lignes = [];
    lien.questions.forEach(function (cle) {
      var c = cases[cle];
      if (!c || !montree(c)) return;
      var v = valeur(c);
      if (!v) return;
      if (c.question.forme === "nir" || c.question.forme === "iban" || c.question.forme === "bic" || c.question.forme === "code_postal") {
        if (v !== g.aucun) v = v.replace(/\s/g, "").toUpperCase();
      }
      lignes.push(cle + g.separateur + v);
    });
    lignes.push("");
    lignes.push(g.code + g.separateur + lien.code);
    return lignes.join("\n");
  }

  // Ce qui reste sans réponse, et ce qui ne semble pas juste : la page le dit, et n'empêche rien.
  function bilan() {
    var vides = [], fausses = [];
    lien.questions.forEach(function (cle) {
      var c = cases[cle];
      if (!c || !montree(c)) return;
      if (!valeur(c)) { if (!c.question.facultative) vides.push(c.question.libelle); }
      else if (!verifier(c)) fausses.push(c.question.libelle);
    });
    var m = $("manque");
    var phrases = [];
    if (vides.length) phrases.push("Sans réponse : " + vides.join(", ") + ".");
    if (fausses.length) phrases.push("À vérifier : " + fausses.join(", ") + ".");
    m.textContent = phrases.length ? phrases.join(" ") + " Tu peux envoyer quand même : ton employeur te redemandera ce qui manque." : "";
    m.classList.toggle("cache", !phrases.length);
  }

  function envoyer() {
    bilan();
    var corps = composer();
    location.href = "mailto:" + encodeURIComponent(lien.adresse).replace(/%40/g, "@") +
      "?subject=" + encodeURIComponent(lien.objet) + "&body=" + encodeURIComponent(corps);
  }

  function copier() {
    bilan();
    var corps = composer();
    var boite = $("copie");
    boite.textContent = "";
    var fait = function (ok) {
      boite.appendChild(phraseAvecLAdresse("p", (ok ? "Ta réponse est copiée. " : "Copie ta réponse ci-dessous. ") +
        "Envoie-la par courriel à ", ", avec pour objet « " + lien.objet + " »."));
      boite.appendChild(element("pre", null, corps));
      boite.classList.remove("cache");
    };
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(corps).then(function () { fait(true); }, function () { fait(false); });
    } else {
      fait(false);
    }
  }

  // ---------------------------------------------------------------- le formulaire publié

  // Appelée par formulaires/<empreinte>.js quand il se charge.
  window.ficheFormulaire = function (f) {
    formulaire = f;
    var parCle = Object.create(null);
    f.questions.forEach(function (q) { parCle[q.cle] = q; });
    var inconnues = lien.questions.filter(function (cle) { return !parCle[cle]; });
    if (inconnues.length || !lien.questions.length) {
      avis("Ce lien ne correspond pas au formulaire. " + REPONDRE_AU_COURRIEL);
      return;
    }
    var zone = $("questions");
    // Dans l'ordre du formulaire.
    f.questions.forEach(function (q) {
      if (lien.questions.indexOf(q.cle) < 0) return;
      var c = dessinerQuestion(q);
      cases[q.cle] = c;
      zone.appendChild(c.bloc);
    });
    montrerLesConditions();
    // Le code postal que suit une commune : à chaque chiffre, la liste de ses communes.
    Object.keys(cases).forEach(function (cle) {
      var cp = cases[cle].liste && cases[cases[cle].question.communes_du];
      if (cp && cp.champ) cp.champ.addEventListener("input", quandLeCodePostalChange);
    });
    // Le numéro de sécurité sociale et la date que suit une commune de naissance : à chaque chiffre, la commune qu'ils disent.
    Object.keys(cases).forEach(function (cle) {
      var d = cases[cle].question.naissance_du;
      if (!d) return;
      [d.nir, d.date].forEach(function (k) { if (cases[k] && cases[k].champ) cases[k].champ.addEventListener("input", quandLeNirChange); });
    });
    // Ce que le navigateur a déjà mis dans les cases compte aussi.
    quandLeNirChange();
    var chapeau = $("chapeau");
    chapeau.textContent = "";
    chapeau.appendChild(document.createTextNode("Ta réponse ira à "));
    chapeau.appendChild(versLAdresse());
    chapeau.appendChild(document.createTextNode(". Cette page ne garde rien : elle prépare le courriel, que tu envoies toi-même, de ta messagerie."));
    $("formulaire").classList.remove("cache");
    // L'adresse où part la réponse se dit sur les deux boutons : un lien forgé vers une autre adresse se voit.
    $("envoyer").textContent = "Envoyer à " + lien.adresse;
    $("copier").textContent = "Copier ma réponse, à envoyer à " + lien.adresse;
    // La touche Entrée dans une case ne soumet rien : seuls les boutons agissent.
    $("formulaire").addEventListener("submit", function (e) { e.preventDefault(); });
    $("envoyer").addEventListener("click", envoyer);
    $("copier").addEventListener("click", copier);
  };

  lien = lireLeLien();
  if (!lien) {
    avis("Ce lien est incomplet. " + REPONDRE_AU_COURRIEL);
    return;
  }
  var s = document.createElement("script");
  s.src = "formulaires/" + lien.formulaire + ".js";
  s.onerror = function () { avis("Le formulaire de ce lien n'est pas encore en ligne. " + REPONDRE_AU_COURRIEL); };
  document.body.appendChild(s);
})();
