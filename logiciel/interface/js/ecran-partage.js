/* L'ÉCRAN PARTAGÉ (Léandre, 12/12/2026 : « Tout ce qui est visible par l'agent est visible par l'utilisateur. Et du
 * coup, tout ce que fait l'agent est visible par l'utilisateur. Tout ce que fait l'utilisateur est visible par
 * l'agent. ») : l'agent (le serveur d'outils, `moteur mcp`) regarde cette page, clique dedans et remplit ses cases,
 * comme la personne. Rien de spécial : son clic est un clic sur le même bouton, et ce qui s'ouvre s'ouvre ici.
 *
 * La fenêtre passe chaque geste de l'agent (`ecran_attendre`) ; la page le fait, attend que ce qu'il a lancé soit
 * rendu, et rend l'écran en texte (`ecran_rendre`) : ses lignes, et chaque bouton, lien ou case avec un repère (`[n]`).
 * Les repères valent jusqu'au regard suivant. Une case de mot de passe ne se remplit pas : seule la personne la tape. */
(function () {
  "use strict";

  /** Les requêtes en cours de la page : l'écran est rendu quand il n'y en a plus (le geste a fini ce qu'il lançait). */
  let EN_COURS = 0;
  const fetchDeLaPage = window.fetch.bind(window);
  window.fetch = (adresse, ...reste) => {
    // Ce qui attend la fenêtre (un geste de l'agent, les routes servies) n'est pas un travail de la page.
    if (window.ATTENTES_DE_LA_FENETRE.includes(String(adresse))) return fetchDeLaPage(adresse, ...reste);
    EN_COURS += 1;
    return fetchDeLaPage(adresse, ...reste).finally(() => { EN_COURS -= 1; });
  };

  const image = () => new Promise((ok) => requestAnimationFrame(() => setTimeout(ok, 0)));

  /** Attendre que la page ait fini ce que le geste a lancé : plus aucune requête, deux images de suite. */
  async function auRepos() {
    let calmes = 0;
    while (calmes < 2) {
      await image();
      calmes = EN_COURS === 0 ? calmes + 1 : 0;
    }
  }

  /** Visible à l'écran : ni caché, ni hors de la page. */
  function visible(el) {
    if (!(el instanceof Element)) return true;
    const s = getComputedStyle(el);
    if (s.display === "none" || s.visibility === "hidden") return false;
    if (el.closest(".cachee, [hidden]")) return false;
    return el.getClientRects().length > 0;
  }

  const net = (t) => (t || "").replace(/\s+/g, " ").trim();

  /** Ce qui se clique : un bouton, un lien, un élément qui se dit bouton, le titre d'un « Avancé ». */
  const cliquable = (el) => el.matches("button, a[href], [role=button], [onclick], summary, [data-geste]");

  /** Ce qui montre la main au survol sans être un bouton, et dont le parent ne la montre pas déjà. */
  const mainAuSurvol = (el) => el.tagName !== "LABEL" && getComputedStyle(el).cursor === "pointer" && !cliquable(el) && !remplissable(el)
    && !(el.parentElement && getComputedStyle(el.parentElement).cursor === "pointer");

  /** Ce qui se remplit : une case de texte, une liste, une case à cocher. */
  const remplissable = (el) => el.matches("input:not([type=hidden]), select, textarea");

  /** Ce que dit l'étiquette qui entoure une case, sans les boutons qu'elle porte aussi (ils ont leur repère). */
  function texteDeLEtiquette(l) {
    const c = l.cloneNode(true);
    c.querySelectorAll("button, a[href], [role=button], input, select, textarea").forEach((x) => x.remove());
    return net(c.textContent);
  }

  /** Une étiquette qui entoure sa case : son texte est le nom de la case, déjà dit avec elle. */
  const etiquetteDUneCase = (l) => l && !!l.querySelector("input:not([type=hidden]), select, textarea");

  /** Le nom d'une case : ce que la page en dit à côté d'elle. */
  function nomDeLaCase(el) {
    if (el.getAttribute("aria-label")) return el.getAttribute("aria-label");
    if (el.id) {
      const l = document.querySelector(`label[for="${CSS.escape(el.id)}"]`);
      if (l) return net(l.textContent);
    }
    const l = el.closest("label");
    if (l) return texteDeLEtiquette(l);
    const c = el.closest(".case");
    const titre = c && c.querySelector(":scope > label, :scope > .libelle, :scope > .titre");
    if (titre) return net(titre.textContent);
    return el.getAttribute("title") || el.getAttribute("placeholder") || el.name || el.dataset.case || el.dataset.cle || "";
  }

  /** La liste que l'agent vient d'ouvrir d'un clic : ses choix se lisent jusqu'au geste suivant, comme la personne les
   *  voit tant qu'elle la tient ouverte. */
  let OUVERTE = null;

  /** Les choix d'une liste ouverte, celui qui est fait en tête de flèche. */
  const choixDeLaListe = (select) => [...select.options].filter((o) => !o.disabled && (o.value !== "" || select.value === ""))
    .map((o) => `${o.value === select.value ? "▶ " : ""}${net(o.textContent)}${o.value !== net(o.textContent) && o.value !== "" ? ` (${o.value})` : ""}`).join(" ; ");

  /** Ce qu'une case porte : sa valeur, le choix fait dans sa liste, cochée ou non ; une liste ouverte, ses choix. */
  function valeurDeLaCase(el) {
    if (el.type === "password") return `mot de passe, ${el.value ? "tapé" : "vide"} : seule la personne le tape`;
    if (el.type === "file") return "un fichier, que la personne choisit";
    if (el.type === "checkbox" || el.type === "radio") return el.checked ? "cochée" : "pas cochée";
    if (el.classList.contains("liste-tape")) {
      if (el === OUVERTE) return `liste ouverte : ${choixDeLaListe(el.nextElementSibling)}`;
      // Rien de choisi dans une liste que la charge exige : son invite, comme la personne la voit (`inviteDuChoix`).
      return el.value ? `liste : « ${el.value} »` : el.placeholder ? `liste : vide, « ${net(el.placeholder)} »` : "liste : vide";
    }
    if (el.tagName === "SELECT") {
      if (el === OUVERTE) return `liste ouverte : ${choixDeLaListe(el)}`;
      const o = el.options[el.selectedIndex];
      return o && net(o.textContent) ? `liste : « ${net(o.textContent)} »` : "liste : vide";
    }
    return el.value ? `« ${el.value} »` : "vide";
  }

  /** L'écran en texte, ses repères dans `reperes`. Une boîte ouverte couvre la page : seule elle se lit. */
  function ecranEnTexte(reperes) {
    const lignes = [];
    let ligne = "";
    const finir = () => { if (net(ligne)) lignes.push(net(ligne)); ligne = ""; };
    const marcher = (n) => {
      if (n.nodeType === Node.TEXT_NODE) {
        if (!etiquetteDUneCase(n.parentElement && n.parentElement.closest("label"))) ligne += n.textContent;
        return;
      }
      if (n.nodeType !== Node.ELEMENT_NODE) return;
      if (["SCRIPT", "STYLE", "TEMPLATE", "NOSCRIPT"].includes(n.tagName) || !visible(n)) return;
      if (n.tagName === "OPTION") return;
      if (remplissable(n)) {
        reperes.push(n);
        const nom = nomDeLaCase(n);
        ligne += ` [${reperes.length}] case${nom ? ` « ${nom} »` : ""} : ${valeurDeLaCase(n)}${n.disabled ? " (fermée)" : ""} `;
        return;
      }
      if (n !== document.body && cliquable(n)) {
        reperes.push(n);
        const quoi = n.tagName === "SUMMARY" ? "ouvre" : (n.tagName === "A" ? "lien" : "bouton");
        const libelle = net(n.textContent) || n.getAttribute("aria-label") || n.getAttribute("title") || "";
        ligne += ` [${reperes.length}] ${quoi} « ${libelle} »${n.disabled ? " (éteint)" : ""} `;
        if (n.tagName !== "SUMMARY") return;
      }
      // Ce qui se pose en bloc (un paragraphe, une tuile, une ligne de flex) commence une ligne ; une cellule se sépare.
      const affichage = getComputedStyle(n).display;
      const bloc = n.tagName === "BR" || !(affichage.startsWith("inline") || affichage.startsWith("table-cell") || affichage === "contents");
      if (bloc) finir();
      // Ce qui montre la main au survol se clique (une tuile, une case du mois) : son repère, puis ce qu'il dit.
      if (n !== document.body && mainAuSurvol(n)) {
        reperes.push(n);
        ligne += ` [${reperes.length}] à cliquer : `;
      }
      if (affichage.startsWith("table-cell")) ligne += " | ";
      else if (affichage.startsWith("inline")) ligne += " ";
      for (const e of n.childNodes) marcher(e);
      if (bloc) finir();
    };
    // La boîte du dessus, comme la personne la voit : celle du mot de passe passe sur celle d'un geste.
    const voiles = [...document.querySelectorAll(".voile")].filter((v) => !v.classList.contains("cachee") && visible(v));
    const dessus = voiles.sort((x, y) => (+getComputedStyle(y).zIndex || 0) - (+getComputedStyle(x).zIndex || 0))[0];
    const message = document.getElementById("message");
    const messageVu = message && !message.classList.contains("cachee") && visible(message) && net(message.textContent);
    if (dessus) {
      lignes.push("— Une boîte est ouverte par-dessus l'écran —");
      marcher(dessus.querySelector(".boite") || dessus);
    } else {
      marcher(document.body);
    }
    finir();
    // Le message posé en bas de l'écran passe au-dessus de tout : il se lit aussi quand une boîte est ouverte.
    if (dessus && messageVu) {
      lignes.push("— Le message en bas de l'écran —");
      marcher(message);
      finir();
    }
    return lignes.join("\n");
  }

  let REPERES = [];

  /** L'écran rendu à l'agent : son texte, les repères pour la suite. */
  function regarder() {
    const reperes = [];
    const texte = ecranEnTexte(reperes);
    REPERES = reperes;
    return texte;
  }

  /** L'élément du repère `n`, tel que le dernier regard l'a nommé ; un repère qui n'est plus à l'écran se refuse. */
  function element(n) {
    const el = REPERES[Number(n) - 1];
    if (!el || !el.isConnected || !visible(el)) throw new Error(`Le repère [${n}] n'est plus à l'écran : regardez de nouveau.`);
    return el;
  }

  /** Un clic : sur une liste, elle s'ouvre (une liste longue lit ses choix) ; sur le reste, il fait ce qu'il fait. */
  async function cliquer(n) {
    const el = element(n);
    if (el.disabled) throw new Error(`[${n}] est éteint : il ne se clique pas maintenant.`);
    el.scrollIntoView({ block: "center" });
    if (el.tagName === "SELECT") { OUVERTE = el; return; }
    if (el.classList.contains("liste-tape")) { await lireLaListeLongue(el.nextElementSibling); OUVERTE = el; return; }
    el.focus();
    el.click();
  }

  /** CHOISIT DANS UNE LISTE QUI SE CHERCHE (`liste-tape`) comme la personne : ses choix lus (une liste longue se lit
   *  quand on y vient), le choix dont le code ou le libellé est `valeur`, sinon le seul dont le libellé la contient ;
   *  plusieurs, ou aucun, se disent. */
  async function choisirDansLaListeQuiSeCherche(n, el, valeur) {
    const select = el.nextElementSibling;
    await lireLaListeLongue(select);
    const offerts = [...select.options].filter((o) => o.value !== "");
    const q = commeCherche(net(valeur));
    const o = offerts.find((x) => x.value === valeur) || offerts.find((x) => commeCherche(net(x.text)) === q);
    const contiennent = o ? [o] : offerts.filter((x) => commeCherche(x.text).includes(q));
    if (!contiennent.length) throw new Error(`« ${valeur} » n'est pas un choix de [${n}] : cliquez-la pour voir ses choix.`);
    if (contiennent.length > 1) {
      throw new Error(`Plusieurs choix de [${n}] contiennent « ${valeur} » : ${contiennent.map((x) => `${net(x.text)} (${x.value})`).join(" ; ")}.`);
    }
    if (select.value !== contiennent[0].value) {
      select.value = contiennent[0].value;
      select.dispatchEvent(new Event("change", { bubbles: true }));
    }
  }

  async function remplir(n, valeur) {
    const el = element(n);
    if (el.type === "password") throw new Error("Un mot de passe ne se tape que par la personne, dans la fenêtre.");
    if (el.type === "file") throw new Error("Un fichier se choisit par la personne, dans la fenêtre.");
    if (el.disabled || el.readOnly) throw new Error(`[${n}] est fermée : elle ne se remplit pas.`);
    el.scrollIntoView({ block: "center" });
    if (el.classList.contains("liste-tape")) { await choisirDansLaListeQuiSeCherche(n, el, valeur); return; }
    el.focus();
    if (el.type === "checkbox" || el.type === "radio") {
      const voulu = ["oui", "cochée", "cochee", "true", "1"].includes(String(valeur).trim().toLowerCase());
      if (el.checked !== voulu) el.click();
    } else if (el.tagName === "SELECT") {
      const o = [...el.options].find((x) => x.value === valeur) || [...el.options].find((x) => net(x.textContent) === net(valeur));
      if (!o) throw new Error(`« ${valeur} » n'est pas un choix de [${n}] : cliquez-la pour voir ses choix.`);
      el.value = o.value;
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
    } else {
      el.value = valeur;
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
    }
    el.blur();
  }

  /** Le geste de l'agent fait ici, et l'écran qui en résulte ; un geste refusé dit pourquoi, avec l'écran. */
  async function faire(g) {
    let refus = null;
    OUVERTE = null;
    try {
      if (g.geste === "cliquer") await cliquer(g.repere);
      else if (g.geste === "remplir") await remplir(g.repere, g.valeur);
    } catch (e) { refus = e.message; }
    await auRepos();
    const ecran = regarder();
    return refus ? `${refus}\n\n${ecran}` : ecran;
  }

  /** La boucle : la fenêtre rend le geste suivant de l'agent (elle attend qu'il y en ait un), la page le fait et rend. */
  async function suivre() {
    const api = window.pywebview && window.pywebview.api;
    if (!api || !api.ecran_attendre) return;
    // Le nom de cette page : une page neuve prend la suite, celle d'avant cesse d'attendre.
    const page = `${Date.now()}-${Math.random()}`;
    for (;;) {
      const d = await api.ecran_attendre(page);
      // La fenêtre ne répond plus, ou une autre page suit l'écran : la page qui suit reprend la boucle.
      if (!d || !d.ok) return;
      // Aucun geste pendant l'attente : la page la redemande.
      if (d.numero === undefined) continue;
      // Tant qu'elle fait le geste, la page fait signe qu'elle est là : une page qui se tait est partie.
      const signe = setInterval(() => api.ecran_travaille(String(d.numero)), 2000);
      let ecran;
      try { ecran = await faire(d); } finally { clearInterval(signe); }
      await api.ecran_rendre(String(d.numero), ecran);
    }
  }

  if (document.readyState === "complete") suivre();
  else window.addEventListener("load", suivre);
})();
