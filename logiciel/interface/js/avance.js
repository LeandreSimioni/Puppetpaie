/* LE DESSINATEUR DE LA PAGE : il dessine ce qu'une route rend et fait saisir ce qu'une route attend, depuis la forme que
 * le moteur dit de chaque case (`forme`), et rien d'autre. Une table, une case par forme (`CASES`) ; les lignes de paie
 * (`lignes`), chacune les clés de sa rubrique ; les gestes, un bouton chacun.
 *
 * Il sert partout de même : les champs d'une fiche de route sous « Avancé » de chaque place, la boîte d'un geste qu'une
 * route rend, la carte d'un engagement (`js/carte.js`). La page ne compose ni ne décide rien : chaque mot, chaque forme,
 * chaque liste où l'on choisit viennent de la fiche ou de la réponse. */
"use strict";

/** La valeur de départ d'une case, pour un attribut. */
const valeurDeDepart = (v) => (v == null ? "" : ` value="${echapper(String(v))}"`);

/** Un texte tapé, ou `null` pour une case vide. */
const tape = (x) => (x.value.trim() === "" ? null : x.value.trim());

/** Les options d'un choix : une case vide d'abord (rien de choisi ne part ; son libellé est celui de la valeur offerte
 *  de code vide, quand la route en offre une : « à son terme », « modèle de base »), puis chaque valeur offerte, sous
 *  son groupe quand elle en dit un (`groupe`, dans l'ordre où ils viennent) ; une valeur posée que la liste n'offre pas
 *  reste offerte telle quelle (une fiche mise de côté). Une case vide que le moteur pré-remplit (`prerempli`) porte
 *  le libellé de ce qu'il prend : rien n'est choisi, et choisir cette valeur dans la liste l'écrit. Une case que la
 *  charge exige (`obligatoire` : son type n'est pas `Option`) n'offre pas le vide, qui n'est pas une de ses valeurs : tant
 *  que rien n'est choisi, une invite (`inviteDuChoix`), et plus rien une fois un choix fait. */
function optionsDuChoix(v, choix, prerempli, obligatoire = false) {
  if (estUneListeLongue(choix)) return optionsDUneListeLongue(v, choix, obligatoire);
  const offerts = choix || [];
  const vide = offerts.find((o) => o.code === "");
  const pleins = offerts.filter((o) => o.code !== "");
  const garde = v != null && v !== "" && !pleins.some((o) => o.code === String(v)) ? [{ code: String(v), libelle: String(v) }] : [];
  const montre = v == null && prerempli != null
    ? (pleins.find((o) => o.code === String(prerempli)) || { libelle: String(prerempli) }).libelle : null;
  const option = (o) => `<option value="${echapper(o.code)}"${o.code === String(v) ? " selected" : ""}${o.trait_avant ? " data-trait" : ""}${o.dit ? ` data-dit="${echapper(o.dit)}"` : ""}>${echapper(o.libelle)}</option>`;
  const groupes = [...new Set(pleins.map((o) => o.groupe))];
  const corps = groupes.map((g) => (g == null ? pleins.filter((o) => o.groupe == null).map(option).join("")
    : `<optgroup label="${echapper(g)}">${pleins.filter((o) => o.groupe === g).map(option).join("")}</optgroup>`)).join("");
  const libelleDuVide = montre != null ? montre : vide ? vide.libelle : "";
  // Un choix au code vide que la route offre est une de ses valeurs : il reste, obligatoire ou non.
  const tete = obligatoire && !vide ? inviteDuChoix(v, montre) : `<option value="">${echapper(libelleDuVide)}</option>`;
  return `${tete}${corps}${garde.map(option).join("")}`;
}

/** L'INVITE D'UNE LISTE QUE LA CHARGE EXIGE, tant que rien n'y est choisi (`v` vide) : ce que le moteur prend pour elle
 *  (`montre`), sinon « — à choisir — » ; elle n'est pas une valeur et ne se choisit pas (la zone où l'on tape la montre en
 *  filigrane, la liste ouverte ne l'offre pas). Un choix fait, plus d'invite. */
function inviteDuChoix(v, montre) {
  if (v != null && v !== "") return "";
  return `<option value="" disabled selected>${echapper(montre != null ? montre : motDe("choisir"))}</option>`;
}

/** UNE LISTE LONGUE (`liste` : son nom, `choisi` : ce qui y est choisi, la valeur de la case, sinon ce que le moteur
 *  prend pour elle) : la case ne porte que ce qui est choisi ; ses choix se lisent par la route `liste` quand on
 *  l'ouvre (`lireLaListeLongue`). */
const estUneListeLongue = (choix) => !!(choix && !Array.isArray(choix) && choix.liste);

/** Les options d'une liste longue fermée : la case vide (son libellé : ce que le moteur prend pour elle, quand rien
 *  n'est choisi), et ce qui est choisi. */
function optionsDUneListeLongue(v, choix, obligatoire = false) {
  const c = choix.choisi;
  const vide = v == null && c ? c.libelle : "";
  // Le libellé de ce qui est choisi : celui que la case dit, sinon celui de la liste déjà lue (`LISTES_LUES`).
  const lu = v != null && v !== "" ? (LISTES_LUES.get(JSON.stringify(choix.liste)) || []).find((x) => x.code === String(v)) : null;
  const libelle = c && c.code === String(v) ? c.libelle : (lu ? lu.libelle : String(v));
  const choisi = v != null && v !== "" ? `<option value="${echapper(String(v))}" selected>${echapper(libelle)}</option>` : "";
  const tete = obligatoire ? inviteDuChoix(v, vide || null) : `<option value="">${echapper(vide)}</option>`;
  return `${tete}${choisi}`;
}

/** Ce qu'une liste porte en plus de ses options : le nom de sa liste longue, que `lireLaListeLongue` lit ; exigée par
 *  la charge (`obligatoire`), de quoi garder son invite quand ses choix se lisent (`poserLaListeLongue`). */
const attributsDuChoix = (choix, obligatoire) => `${estUneListeLongue(choix) ? ` data-liste="${echapper(JSON.stringify(choix.liste))}"` : ""}${
  obligatoire ? " data-obligatoire" : ""}`;

/** Les choix des listes longues, tels que leur dernière lecture les a rendus, sous le nom de leur liste : un geste dont
 *  une case en prend une sait, une fois qu'on l'a ouverte, ce que chacun de ses choix ouvre (`choixDeLaCase`). */
const LISTES_LUES = new Map();

/** LIT LES CHOIX D'UNE LISTE LONGUE chaque fois qu'on l'ouvre (une fiche créée depuis s'y trouve ; `fermerLaListe`) : la route `liste` les rend ; le `<select>` les prend,
 *  sa case vide et ce qui y est choisi gardés, et sa liste ouverte les suit. */
function lireLaListeLongue(select) {
  if (!select.dataset.liste) return Promise.resolve();
  if (!select._lecture) select._lecture = poserLaListeLongue(select);
  return select._lecture;
}
async function poserLaListeLongue(select) {
  let r;
  const nom = select.dataset.liste;
  try { r = await api(PORTES.liste, { liste: JSON.parse(nom) }); }
  catch (e) {
    select._lecture = null;
    if (LISTE_OUVERTE && LISTE_OUVERTE.select === select) fermerLaListe();
    dire(e, "erreur");
    return;
  }
  select._lue = true;
  LISTES_LUES.set(nom, r.choix);
  if (!select.isConnected) return;
  const v = select.value;
  // La case vide garde son libellé, sauf si la liste le nomme (son choix au code vide).
  const nomme = r.choix.find((c) => c.code === "");
  const vide = nomme ? nomme.libelle : select.options[0] ? select.options[0].text : "";
  const garde = v !== "" && !r.choix.some((c) => c.code === v) ? [{ code: v, libelle: select.options[select.selectedIndex].text }] : [];
  // Une case que la charge exige garde son invite tant que rien n'est choisi, et n'offre pas le vide (`optionsDuChoix`).
  const exigee = select.dataset.obligatoire != null && !nomme;
  select.innerHTML = optionsDuChoix(v === "" ? null : v, exigee ? [...r.choix, ...garde] : [{ code: "", libelle: vide }, ...r.choix, ...garde], null, exigee);
  // L'invite dit ce qu'elle disait (ce que le moteur prend pour la case, s'il le disait).
  if (exigee && v === "" && select.options[0]) select.options[0].text = vide;
  select.value = v;
}

/** UNE LISTE QUI SE CHERCHE EN TAPANT, le seul dessin d'une liste où l'on choisit : devant le `<select>` (ses
 *  `attributs`, ses `options`), qui reste la case lue et ne se montre pas, une zone où l'on tape. Taper cherche dans le
 *  libellé entier, sans tenir compte des accents ni des majuscules ; les flèches parcourent, Entrée ou un clic choisit,
 *  Échap referme sans rien changer ; les groupes restent des titres. Choisir règle le `<select>` et déclenche son
 *  `change` : ce qui lit la case ne change pas, et l'on ne choisit qu'une valeur offerte. Rien ne se décide ici. */
function listeQuiSeCherche(attributs, options) {
  return `<input type="text" class="liste-tape" autocomplete="off" spellcheck="false" role="combobox" aria-autocomplete="list" aria-expanded="false"><select data-cherchee ${attributs}>${options}</select>`;
}

/** Ce qui prend le curseur pour la case `x` : la zone où l'on tape d'une liste qui se cherche, sinon la case. */
const zoneDeLaCase = (x) => (x.matches && x.matches("select[data-cherchee]") ? x.previousElementSibling : x);

/** LE REFUS D'UNE ROUTE (`refus` de sa réponse, ou l'erreur que `lireReponse` lève, qui le porte en `detail`), tel que
 *  tout endroit qui le montre le dessine : sa phrase, le texte qui le fonde (`selon` : son « i » et son lien), puis la case à remplir qu'il porte (`a_part.remplir`), s'il en
 *  porte une (`htmlDeLaCaseARemplir`). Une erreur qui n'est pas un refus de route : sa phrase seule. */
function refusDe(e) {
  if (e instanceof Error) return e.detail && typeof e.detail === "object" ? { ...e.detail, phrase: e.message } : { phrase: e.message };
  return e;
}
function htmlDuRefus(e) {
  const r = refusDe(e);
  return avisAvecLien({ texte: r.phrase, ...r.selon }) + htmlDeLaCaseARemplir(r.a_part ? r.a_part.remplir : null) + htmlDeLaDemande(r.a_part ? r.a_part.redire : null)
    + htmlDuRelire(r.a_part ? r.a_part.relire : null);
}

/** LE GESTE QUI RELIT LE MOIS (`relire` : son libellé, sa route, sa charge `{mois}`), sous le refus d'un geste qui
 *  désignait ce que l'écran de ce mois montrait et que le mois n'a plus tel quel : un bouton, qui porte la route et la
 *  charge que la réponse donne ; son clic la joue comme tout geste rendu (`js/saisie-mois.js`). */
function htmlDuRelire(g) {
  return g ? ` ${unBouton(g, `data-relire data-route="${echapper(g.route)}" data-charge="${echapper(JSON.stringify(g.charge))}"`)}` : "";
}

/** LE GESTE QUI OUVRE LA DEMANDE d'une valeur à saisir de nouveau (`redire` : son libellé, sa route, sa charge), que le
 *  moteur pose sur ce qui l'attend (la pièce à part d'un refus, une carte à compléter, un rang) : un bouton, qui porte
 *  la route et la charge que la réponse donne, que `montrerLaDemande` (`js/demarrage.js`) entend, et lui seul ouvre la
 *  demande. */
function htmlDeLaDemande(g) {
  return g ? ` ${unBouton(g, `data-redire data-route="${echapper(g.route)}" data-charge="${echapper(JSON.stringify(g.charge))}"`)}` : "";
}

/** LA CASE À REMPLIR qu'un manque nomme (`remplir`, du moteur : où elle vit, sa case, la case de sa structure qui
 *  manque, et l'endroit en mots) : l'endroit, en lien, qui ouvre la fiche ou la page sur la case (`allerAuManque`,
 *  `js/rappels.js`), un lien par case quand la phrase en nomme plusieurs (`autres`). Sous la phrase d'un refus (`htmlDuRefus`), sous « À compléter » sur la carte, dans un rang. Sur la
 *  page même, il ne redit pas son nom ; et sans case, il n'y a nulle part où aller. */
function htmlDeLaCaseARemplir(r) {
  return r ? [r, ...(r.autres || [])].map(lienDeLaCase).join("") : "";
}
function lienDeLaCase(r) {
  const ici = pageOuverte();
  const sur_place = r.endroit === ici ? "" : ici && r.endroit.startsWith(`${ici} › `) ? r.endroit.slice(ici.length + 3) : r.endroit;
  if (!sur_place) return "";
  const cle = r.ou.cle ? ` data-manque-fiche="${echapper(r.ou.fiche)}" data-manque-cle="${echapper(r.ou.cle)}"` : "";
  const champ = r.case ? ` data-manque-champ="${echapper(r.case)}"` : "";
  const partie = r.dans ? ` data-manque-partie="${echapper(r.dans)}"` : "";
  return `<span class="case-a-remplir"><a href="#" class="lien"${champ}${partie}
    data-manque-onglet="${echapper(r.ou.fiche)}"${cle}>${echapper(sur_place)}</a></span>`;
}

/** Un libellé tel qu'on le cherche : sans accents ni majuscules. */
const commeCherche = (s) => s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();

/** La liste ouverte sous sa zone : `{ tape, select, el, rangs, actif, filtre }`. Une à la fois. */
let LISTE_OUVERTE = null;

/** Le `<select>` d'une zone où l'on tape. */
const selectDeLaListe = (tape) => (tape.nextElementSibling && tape.nextElementSibling.matches("select[data-cherchee]")
  ? tape.nextElementSibling : null);

/** La zone montre ce que le `<select>` porte (son option choisie, le libellé de la case vide compris), et prend son
 *  état (désactivé, en faute) ; pas pendant qu'on y tape. */
function accorderLaListe(select) {
  const tape = select.previousElementSibling;
  if (!tape || !tape.classList.contains("liste-tape")) return;
  const o = select.options[select.selectedIndex];
  if (!LISTE_OUVERTE || LISTE_OUVERTE.tape !== tape) {
    // La zone qu'on vient de prendre (tout son texte choisi) le reste quand ses choix se relisent : la frappe remplace.
    const toutChoisi = document.activeElement === tape && tape.selectionStart === 0 && tape.selectionEnd === tape.value.length;
    // L'invite d'une case exigée (`inviteDuChoix`) n'est pas une valeur : elle se montre en filigrane.
    const invite = !!(o && o.disabled);
    tape.value = o && !invite ? o.text : "";
    // Seule l'invite pose le filigrane, et le retire quand un choix est fait : la zone n'en a pas d'autre.
    if (invite) { tape.placeholder = o.text; tape.dataset.invite = ""; }
    else if (tape.dataset.invite != null) { tape.removeAttribute("placeholder"); delete tape.dataset.invite; }
    if (toutChoisi) tape.select();
  }
  tape.disabled = select.disabled;
  ["faute", "suspect"].forEach((c) => tape.classList.toggle(c, select.classList.contains(c)));
}

/** Ouvre (ou repeint) la liste de `tape`, ses options dont le libellé contient `filtre`. */
function ouvrirLaListe(tape, filtre) {
  const select = selectDeLaListe(tape);
  if (!select || select.disabled) return;
  lireLaListeLongue(select);
  if (!LISTE_OUVERTE || LISTE_OUVERTE.tape !== tape) {
    fermerLaListe();
    const el = document.createElement("div");
    el.className = "liste-ouverte";
    el.setAttribute("role", "listbox");
    el.onmousedown = (ev) => ev.preventDefault();
    el.onclick = (ev) => {
      // La liste est dans le `<label>` de sa case : sans cela, le clic l'active et la zone rouvre la liste.
      ev.preventDefault();
      const r = ev.target.closest("[data-rang]");
      if (r && LISTE_OUVERTE) choisirDansLaListe(LISTE_OUVERTE.rangs[+r.dataset.rang]);
    };
    // Posée à côté de sa case, et non à part : un clic dans la liste reste un clic dans la boîte ou la carte.
    select.after(el);
    LISTE_OUVERTE = { tape, select, el };
    tape.setAttribute("aria-expanded", "true");
  }
  const l = LISTE_OUVERTE;
  l.filtre = filtre;
  const q = commeCherche(filtre.trim());
  l.rangs = [];
  const rang = (o) => {
    // L'invite d'une case exigée ne se choisit pas.
    if (o.disabled) return "";
    // Le vide sans libellé sert à effacer un choix : rien n'étant choisi, il n'efface rien.
    if (o.value === "" && !o.text.trim() && o.selected) return "";
    if (q && (o.value === "" || !commeCherche(o.text).includes(q))) return "";
    // Un choix que la route sépare des précédents (`trait_avant`) : un trait, quand quelque chose le précède.
    const trait = o.dataset.trait != null && l.rangs.length ? `<div class="liste-trait"></div>` : "";
    l.rangs.push(o);
    return `${trait}<div class="liste-rang${o.selected ? " choisi" : ""}" data-rang="${l.rangs.length - 1}" role="option">${echapper(o.text) || "&nbsp;"}</div>`;
  };
  l.el.innerHTML = [...select.children].map((x) => {
    if (x.tagName !== "OPTGROUP") return rang(x);
    const dedans = [...x.children].map(rang).join("");
    return dedans ? `<div class="liste-groupe">${echapper(x.label)}</div>${dedans}` : "";
  }).join("");
  const choisi = l.rangs.findIndex((o) => o.selected);
  // Rien de choisi ni de tapé : aucun rang actif, et Entrée ne choisit rien ; la flèche descend au premier.
  // Ce qu'on tape vise d'abord le choix de ce nom (« CDD », avant CDDU), puis celui qui commence ainsi : « fran » est
  // Française, avant Terres australes françaises.
  const noms = q ? l.rangs.map((o) => commeCherche(o.text).trim()) : [];
  const commence = noms.includes(q) ? noms.indexOf(q) : noms.findIndex((n) => n.startsWith(q));
  l.actif = !l.rangs.length ? null : q ? Math.max(commence, 0) : choisi < 0 ? null : choisi;
  // Une liste longue ne répond qu'une fois lue (`lireLaListeLongue`) : elle se repeint alors.
  if (select.dataset.liste && !select._lue) l.el.innerHTML = `<div class="liste-groupe">${MARQUE_AU_TRAVAIL}</div>`;
  else if (q && !l.rangs.length) l.el.innerHTML = `<div class="liste-groupe">Aucun choix ne correspond à « ${echapper(filtre.trim())} ».</div>`;
  const r = tape.getBoundingClientRect();
  l.el.style.left = `${r.left}px`;
  l.el.style.minWidth = `${r.width}px`;
  // Sous sa zone, ou au-dessus quand la fenêtre n'a plus la place dessous.
  l.el.style.top = `${r.bottom + 2}px`;
  const h = l.el.offsetHeight;
  if (r.bottom + 2 + h > window.innerHeight && r.top - 2 - h >= 0) l.el.style.top = `${r.top - 2 - h}px`;
  marquerLActif();
}

/** Le rang actif de la liste ouverte, marqué et montré. */
function marquerLActif() {
  const l = LISTE_OUVERTE;
  l.el.querySelectorAll(".liste-rang.actif").forEach((x) => x.classList.remove("actif"));
  const x = l.actif == null ? null : l.el.querySelector(`[data-rang="${l.actif}"]`);
  if (!x) return;
  x.classList.add("actif");
  // Montré dans la liste seule, sans faire défiler la page.
  if (x.offsetTop < l.el.scrollTop) l.el.scrollTop = x.offsetTop;
  else if (x.offsetTop + x.offsetHeight > l.el.scrollTop + l.el.clientHeight) l.el.scrollTop = x.offsetTop + x.offsetHeight - l.el.clientHeight;
}

/** Referme la liste ouverte ; sa zone reprend ce que le `<select>` porte. */
function fermerLaListe() {
  const l = LISTE_OUVERTE;
  if (!l) return;
  LISTE_OUVERTE = null;
  l.select._lecture = null;
  l.el.remove();
  l.tape.setAttribute("aria-expanded", "false");
  accorderLaListe(l.select);
}

/** Choisit l'option `o` de la liste ouverte : le `<select>` la prend et le dit (`change`), s'il ne la portait pas. */
function choisirDansLaListe(o) {
  const select = LISTE_OUVERTE.select;
  const change = select.value !== o.value;
  select.value = o.value;
  fermerLaListe();
  if (change) select.dispatchEvent(new Event("change", { bubbles: true }));
}

// Ce qu'on fait dans la zone où l'on tape ne regarde qu'elle : la frappe cherche (`input`), et ni la frappe ni sa
// validation (`change`) ne vont plus loin ; c'est le `<select>` qui dit le choix.
window.addEventListener("input", (ev) => {
  if (!ev.target.classList || !ev.target.classList.contains("liste-tape")) return;
  ev.stopImmediatePropagation();
  ouvrirLaListe(ev.target, ev.target.value);
  // La zone vidée : le choix vide de la liste (celle d'une case facultative en a un) devient l'actif, et Entrée ou la
  // quitter le prend (`videe`). Une case exigée n'en a pas : elle garde ce qui y était choisi.
  const l = LISTE_OUVERTE && LISTE_OUVERTE.tape === ev.target ? LISTE_OUVERTE : null;
  if (!l) return;
  const vide = ev.target.value.trim() === "" ? l.rangs.findIndex((o) => o.value === "") : -1;
  l.videe = vide >= 0;
  if (l.videe) { l.actif = vide; marquerLActif(); }
}, true);
window.addEventListener("change", (ev) => {
  if (ev.target.classList && ev.target.classList.contains("liste-tape")) ev.stopImmediatePropagation();
  else if (ev.target.matches && ev.target.matches("select[data-cherchee]")) accorderLaListe(ev.target);
}, true);
window.addEventListener("keydown", (ev) => {
  const tape = ev.target;
  if (!tape.classList || !tape.classList.contains("liste-tape")) return;
  const l = LISTE_OUVERTE && LISTE_OUVERTE.tape === tape ? LISTE_OUVERTE : null;
  if (ev.key === "ArrowDown" || ev.key === "ArrowUp") {
    // La flèche ouvre la liste sur son premier rang quand rien n'y est choisi.
    if (!l) {
      ouvrirLaListe(tape, "");
      if (LISTE_OUVERTE && LISTE_OUVERTE.actif == null && LISTE_OUVERTE.rangs.length) { LISTE_OUVERTE.actif = 0; marquerLActif(); }
    } else if (l.rangs.length) {
      l.actif = l.actif == null ? (ev.key === "ArrowDown" ? 0 : l.rangs.length - 1) : Math.min(l.rangs.length - 1, Math.max(0, l.actif + (ev.key === "ArrowDown" ? 1 : -1)));
      marquerLActif();
    }
  } else if (ev.key === "Enter" && l) {
    if (l.actif != null) choisirDansLaListe(l.rangs[l.actif]);
    else fermerLaListe();
  } else if (ev.key === "Escape" && l) {
    fermerLaListe();
  } else return;
  ev.preventDefault();
  ev.stopImmediatePropagation();
}, true);
// Un clic dans la zone ouvre la liste entière, ou la referme ; la quitter la referme, sans rien changer.
window.addEventListener("click", (ev) => {
  const tape = ev.target;
  if (!tape.classList || !tape.classList.contains("liste-tape")) return;
  if (LISTE_OUVERTE && LISTE_OUVERTE.tape === tape) fermerLaListe();
  else ouvrirLaListe(tape, "");
}, true);
window.addEventListener("focusin", (ev) => {
  const tape = ev.target;
  if (!tape.classList || !tape.classList.contains("liste-tape")) return;
  tape.select();
}, true);
// UN CLIC QUI ENTRE DANS UNE CASE DE CHIFFRES choisit ce qu'elle porte, comme la tabulation : taper le remplace (« 5 »
// devant « 10 » ferait 510). Un clic de plus y pose le curseur.
let CHIFFRES_OU_L_ON_ENTRE = null;
window.addEventListener("pointerdown", (ev) => {
  const x = ev.target;
  CHIFFRES_OU_L_ON_ENTRE = x.matches && x.matches('input[inputmode="decimal"], input[inputmode="numeric"]') && document.activeElement !== x ? x : null;
}, true);
window.addEventListener("click", (ev) => {
  const x = CHIFFRES_OU_L_ON_ENTRE;
  CHIFFRES_OU_L_ON_ENTRE = null;
  if (x && ev.target === x && document.activeElement === x && x.selectionStart === x.selectionEnd) x.select();
}, true);
window.addEventListener("focusout", (ev) => {
  if (!LISTE_OUVERTE || LISTE_OUVERTE.tape !== ev.target) return;
  // Quitter une zone qu'on a vidée prend le choix vide ; sinon rien ne change.
  const vide = LISTE_OUVERTE.videe ? LISTE_OUVERTE.rangs.find((o) => o.value === "") : null;
  if (vide) choisirDansLaListe(vide);
  else fermerLaListe();
}, true);
// La liste se pose sous sa zone à l'écran : la page qui défile la referme (pas la liste qui défile en elle-même).
window.addEventListener("scroll", (ev) => {
  if (LISTE_OUVERTE && ev.target !== LISTE_OUVERTE.el) fermerLaListe();
}, true);
// Chaque `<select>` d'une liste qui se cherche, posé, regarni ou changé d'état, se montre dans sa zone ; sa liste
// ouverte suit ses options.
new MutationObserver((ms) => {
  const vus = new Set();
  ms.forEach((m) => {
    const t = m.target instanceof Element ? m.target.closest("select[data-cherchee]") : null;
    if (t) vus.add(t);
    m.addedNodes.forEach((n) => {
      if (!(n instanceof Element)) return;
      if (n.matches("select[data-cherchee]")) vus.add(n);
      n.querySelectorAll("select[data-cherchee]").forEach((s) => vus.add(s));
    });
  });
  if (LISTE_OUVERTE && !LISTE_OUVERTE.tape.isConnected) fermerLaListe();
  vus.forEach(accorderLaListe);
  if (LISTE_OUVERTE && vus.has(LISTE_OUVERTE.select)) ouvrirLaListe(LISTE_OUVERTE.tape, LISTE_OUVERTE.filtre);
}).observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ["class", "disabled"] });

/** UN TEXTE LIBRE QUI SE PROPOSE PENDANT QU'ON TAPE (la forme `texte_propose`, `data-propose` : la clé de sa case) : à
 *  chaque frappe, la route `propositions` dit ce que la compagnie a déjà écrit qui ressemble à ce qu'on tape (elle juge la
 *  ressemblance, la page ne la refait pas), et la liste s'ouvre sous la case, son titre puis chaque proposition, la partie
 *  qui ressemble en gras ; rien ne s'ouvre tant qu'on ne tape pas, ni quand rien ne ressemble. Les flèches parcourent,
 *  Entrée ou un clic écrit la proposition telle qu'elle est écrite et le dit (`change`), Échap referme ; la case reste un
 *  texte libre. Une liste à la fois. */
let PROPOSITIONS_OUVERTES = null;
let FRAPPE_PROPOSEE = 0;

/** Referme la liste des propositions. */
function fermerLesPropositions() {
  const l = PROPOSITIONS_OUVERTES;
  if (!l) return;
  PROPOSITIONS_OUVERTES = null;
  l.el.remove();
  l.x.setAttribute("aria-expanded", "false");
}

/** Écrit la proposition `p` dans sa case, et le dit. */
function prendreLaProposition(p) {
  const x = PROPOSITIONS_OUVERTES.x;
  fermerLesPropositions();
  if (x.value === p.ecrit) return;
  x.value = p.ecrit;
  x.dispatchEvent(new Event("change", { bubbles: true }));
}

/** Le rang actif de la liste des propositions, marqué. */
function marquerLaProposition() {
  const l = PROPOSITIONS_OUVERTES;
  l.el.querySelectorAll(".liste-rang").forEach((r, i) => r.classList.toggle("actif", i === l.actif));
}

/** Ouvre sous la case `x` ce que la route propose (`r` : son titre, ses propositions), ou la referme quand rien ne se
 *  propose. */
function montrerLesPropositions(x, r) {
  if (!r.propositions.length) { fermerLesPropositions(); return; }
  if (!PROPOSITIONS_OUVERTES || PROPOSITIONS_OUVERTES.x !== x) {
    fermerLesPropositions();
    const el = document.createElement("div");
    el.className = "liste-ouverte";
    el.setAttribute("role", "listbox");
    el.onmousedown = (ev) => ev.preventDefault();
    el.onclick = (ev) => {
      ev.preventDefault();
      const rang = ev.target.closest("[data-rang]");
      if (rang && PROPOSITIONS_OUVERTES) prendreLaProposition(PROPOSITIONS_OUVERTES.propositions[+rang.dataset.rang]);
    };
    x.after(el);
    PROPOSITIONS_OUVERTES = { x, el };
    x.setAttribute("aria-expanded", "true");
  }
  const l = PROPOSITIONS_OUVERTES;
  l.propositions = r.propositions;
  l.actif = null;
  l.el.innerHTML = `<div class="liste-groupe liste-titre">${echapper(r.titre)}</div>${r.propositions.map((p, i) => `<div class="liste-rang" data-rang="${i}" role="option">${
    echapper(p.avant)}<b>${echapper(p.tape)}</b>${echapper(p.apres)}</div>`).join("")}`;
  const b = x.getBoundingClientRect();
  l.el.style.left = `${b.left}px`;
  l.el.style.minWidth = `${b.width}px`;
  l.el.style.top = `${b.bottom + 2}px`;
  const h = l.el.offsetHeight;
  if (b.bottom + 2 + h > window.innerHeight && b.top - 2 - h >= 0) l.el.style.top = `${b.top - 2 - h}px`;
}

window.addEventListener("input", async (ev) => {
  const x = ev.target;
  if (!x.dataset || x.dataset.propose == null) return;
  const frappe = ++FRAPPE_PROPOSEE;
  // Seule la réponse à la dernière frappe se montre, et seulement si la case a encore le curseur.
  const derniere = () => frappe === FRAPPE_PROPOSEE && document.activeElement === x;
  let r;
  try { r = await api(PORTES.propositions, { cle: x.dataset.propose, tape: x.value || null }); } catch (e) { if (derniere()) dire(e, "erreur"); return; }
  if (derniere()) montrerLesPropositions(x, r);
}, true);
window.addEventListener("keydown", (ev) => {
  const l = PROPOSITIONS_OUVERTES;
  if (!l || ev.target !== l.x) return;
  if (ev.key === "ArrowDown" || ev.key === "ArrowUp") {
    const n = l.propositions.length;
    l.actif = l.actif == null ? (ev.key === "ArrowDown" ? 0 : n - 1) : Math.min(n - 1, Math.max(0, l.actif + (ev.key === "ArrowDown" ? 1 : -1)));
    marquerLaProposition();
  } else if (ev.key === "Enter" && l.actif != null) {
    prendreLaProposition(l.propositions[l.actif]);
  } else if (ev.key === "Escape") {
    fermerLesPropositions();
  } else return;
  ev.preventDefault();
  ev.stopImmediatePropagation();
}, true);
window.addEventListener("focusout", (ev) => {
  if (PROPOSITIONS_OUVERTES && PROPOSITIONS_OUVERTES.x === ev.target) fermerLesPropositions();
}, true);
window.addEventListener("scroll", (ev) => {
  if (PROPOSITIONS_OUVERTES && ev.target !== PROPOSITIONS_OUVERTES.el) fermerLesPropositions();
}, true);

/** Une valeur composée, en lecture : ses parties dites, « clé : valeur », ou une ligne par élément d'une liste. */
function objetEnClair(v) {
  if (v == null) return "—";
  if (Array.isArray(v)) return v.length ? v.map(objetEnClair).join(" ; ") : "—";
  if (typeof v === "object") {
    return Object.entries(v).filter(([, x]) => x != null && x !== "").map(([k, x]) => `${k} : ${objetEnClair(x)}`).join(" · ") || "—";
  }
  return String(v);
}

/** Les formes qui se tapent ou se choisissent d'une valeur simple : une valeur composée ne s'y écrit pas. */
const FORMES_SIMPLES = new Set(["texte", "texte_propose", "texte_long", "nombre", "montant", "taux", "oui_non", "mois", "date", "choix", "choix_rendu"]);

/** Ce que le moteur prend pour une case vide (`o.prerempli`), montré dans la case sans y être écrit ; sans lui, l'exemple
 *  que la route donne d'une case vide (`o.exemple`), grisé. */
const prerempliDe = (o, enClair = String) => (o.prerempli != null ? ` placeholder="${echapper(enClair(o.prerempli))}"`
  : o.exemple ? ` placeholder="ex. ${echapper(o.exemple)}"` : "");

/** Une valeur dans un objet, par son chemin (« taux.t1_cadre »). */
const auChemin = (o, chemin) => chemin.split(".").reduce((x, k) => (x && typeof x === "object" ? x[k] : undefined), o);

/** Pose `v` dans l'objet `o` au bout de son chemin. */
function poserAuChemin(o, chemin, v) {
  const ks = chemin.split(".");
  ks.slice(0, -1).forEach((k) => { if (!o[k] || typeof o[k] !== "object") o[k] = {}; o = o[k]; });
  o[ks[ks.length - 1]] = v;
}

/** Une valeur qui ne dit rien, à quelque profondeur que ce soit. */
const rienDit = (v) => v == null || v === "" || (typeof v === "object" && Object.values(v).every(rienDit));

/** UNE PARTIE EST-ELLE OUVERTE : ce qui l'ouvre (`ouverte_par`, que la route dit) l'est aussi, et dit l'une de ses valeurs
 *  (`""`, vide ; « * », remplie). Sans rien qui l'ouvre, elle est toujours là. `parties` : toutes ; `dite` : ce que dit
 *  la partie de cette clé. */
function partieOuverte(p, parties, dite) {
  return (p.ouverte_par || []).every((o) => {
    const v = dite(o.de);
    const mot = v == null ? "" : String(v).trim();
    return partieOuverte(parties.find((x) => x.cle === o.de), parties, dite)
      && (o.quand.includes(mot) || (o.quand.includes("*") && mot !== "" && mot !== "false"));
  });
}

/** LES PARTIES D'UNE VALEUR (`o.parties`), chacune sa case dans un `[data-partie]` : toutes sont dessinées, celles qui ne
 *  sont pas ouvertes cachées (`partieOuverte`) ; remplir celle qui les ouvre les montre (`montrerLesPartiesOuvertes`).
 *  Une partie dit ses choix (`choix`, sinon ceux de la valeur, `o.choix`), son pré-rempli, son exemple et son aide (la
 *  bulle) ; un oui-non qui se choisit dans une liste (ses `choix` « true »,
 *  « false »). */
function partiesDe(val, o) {
  const parties = o.parties || [];
  const seChoisit = (p) => p.forme === "choix_rendu" || p.forme === "choix";
  return parties.map((p) => {
    const choix = p.choix || (seChoisit(p) ? o.choix : undefined);
    const forme = p.forme === "oui_non" && choix ? "choix_oui_non" : p.forme;
    const ouverte = partieOuverte(p, parties, (k) => auChemin(val, k));
    return `<label class="partie" data-partie="${echapper(p.cle)}"${ouverte ? "" : " hidden"}${
      p.ouverte_par ? ` data-ouverte-par="${echapper(JSON.stringify(p.ouverte_par))}"` : ""}${p.aide ? ` title="${echapper(p.aide)}"` : ""}><span class="partie-libelle">${echapper(p.libelle)}${infoDeLaCase(p.i)}</span> ${
      caseDeForme(forme, auChemin(val, p.cle), { choix, prerempli: p.prerempli, exemple: p.exemple })}</label>`;
  }).join("");
}

/** CE QUE DISENT LES PARTIES de `x` (un élément qui porte `data-valeur`, la valeur telle qu'elle était, et `data-parties`,
 *  les chemins des parties que la route décrit) : la valeur d'avant, chaque partie montrée par-dessus, une partie décrite
 *  mais fermée vidée : elle n'a pas de sens pour ce qu'on
 *  saisit ; une clé que la route ne décrit pas se garde. `sur` : la valeur que d'autres cases de la même clé ont déjà
 *  dite dans l'écran (« Pour démarrer » pose une ligne par partie qui manque), sur laquelle ses parties se posent à la
 *  place de la valeur d'avant (la route ne décrit, dans chacune, que sa partie). */
function lireLesParties(x, sur) {
  const lu = sur != null ? JSON.parse(JSON.stringify(sur)) : JSON.parse(x.dataset.valeur || "null") || {};
  const montrees = new Map([...x.querySelectorAll(":scope > [data-partie]")].filter((p) => !p.hidden).map((p) => [p.dataset.partie, p]));
  (x.dataset.parties ? x.dataset.parties.split(" ") : []).forEach((k) => {
    const p = montrees.get(k);
    poserAuChemin(lu, k, p ? lireLaCase(p.querySelector("[data-case]")) : null);
  });
  return lu;
}

/** LES PARTIES DE `x` QU'UNE AUTRE OUVRE (`data-ouverte-par`) : montrées ou cachées selon ce que l'écran dit à l'instant. */
function montrerLesPartiesOuvertes(x) {
  const parties = [...x.querySelectorAll(":scope > [data-partie]")]
    .map((el) => ({ el, cle: el.dataset.partie, ouverte_par: el.dataset.ouvertePar ? JSON.parse(el.dataset.ouvertePar) : null }));
  const dite = (k) => lireLaCase(parties.find((p) => p.cle === k).el.querySelector("[data-case]"));
  parties.filter((p) => p.ouverte_par).forEach((p) => { p.el.hidden = !partieOuverte(p, parties, dite); });
}

/** Les attributs d'un élément de parties : sa valeur d'avant et les chemins de ses parties. */
const attributsDesParties = (v, o) => ` data-valeur="${echapper(JSON.stringify(v == null ? null : v))}" data-parties="${
  echapper((o.parties || []).map((p) => p.cle).join(" "))}"`;

/** LES JOURS D'UNE CARTE, puis son mois : une suite de jours (« 12–14 ») ne se coupe pas. */
const quandDeLaCarte = (q) => `<div class="carte-quand"${q && q.titre ? ` title="${echapper(q.titre)}"` : ""}>${
  q ? `<b class="${q.epars ? "epars" : ""}">${echapper(q.jours || "").replace(/–/g, "\u2060–\u2060")}</b><span>${echapper(q.mois)}</span>` : ""}</div>`;

/** UN MONTANT DANS SA CASE s'écrit comme la page écrit un montant (`euros`, « 1 053,08 »), sans l'euro (la ligne le dit
 *  après lui) ; il se tape avec une virgule ou un point, et le moteur le lit. */
const montantEcrit = (v) => (v == null || v === "" ? null : enEuros(v));

/** UN NOMBRE DANS SA CASE (des heures, un taux en pourcent) s'écrit avec la virgule de la page. */
const nombreEcrit = (v) => (v == null || v === "" ? null : String(v).replace(".", ","));

/** UNE COCHE ET SON TEXTE, le seul dessin de toutes : `champ`, son <input> ; `texte`, ce qu'il dit (du HTML
 *  déjà échappé) ; `classe` et `titre` (son survol) s'il en a. Rien entre la coche et son texte : sa marge fait l'écart,
 *  et la deuxième ligne d'un texte long s'aligne sur la première (`label.coche`, interface.css). */
function coche(champ, texte, { classe, titre } = {}) {
  return `<label class="coche${classe ? " " + classe : ""}"${titre ? ` title="${echapper(titre)}"` : ""}>${champ.trim()}${texte.trim()}</label>`;
}

/** Des cases à cocher, une par choix (`choix` : code, libellé, aide), cochées pour les codes de `v`. */
function casesACocher(v, choix) {
  return `<span data-case data-liste="coches">${choix.length >= 3 ? cocheTout() : ""}${choix.map((c) => coche(`<input type="checkbox" value="${echapper(c.code)}"${(v || []).includes(c.code) ? " checked" : ""}>`,
    echapper(c.libelle), { titre: c.aide })).join("")}</span>`;
}

/** LA CASE D'UN CHIFFRE, montré tel que la page l'écrit (`ecrit`) ; laissé tel quel, il repart tel que le moteur l'a écrit. */
const chiffreLu = (x, ecrit) => (x.dataset.ecrit != null && tape(x) === ecrit(x.dataset.ecrit) ? x.dataset.ecrit : tape(x));
const caseDeChiffre = (ecrit) => ({
  html: (v, o) => `<input type="text" inputmode="decimal" data-case${valeurDeDepart(ecrit(v))}${
    v == null ? "" : ` data-ecrit="${echapper(String(v))}"`}${prerempliDe({ ...o, exemple: nombreEcrit(o.exemple) }, ecrit)}>`,
  lire: (x) => chiffreLu(x, ecrit),
});

/** LA TABLE : à chaque forme, sa case (`html`, ce qu'elle montre de `v` ; `o.choix` : ce qu'un choix offre, `o.unite` :
 *  l'unité d'une quantité, `o.prerempli` : ce que le moteur prend pour elle vide, `o.parties` : les parties d'une valeur
 *  faite de parties) et sa lecture (`lire`, la valeur que la route lit ; `null` : une case vide). Chaque case porte
 *  `data-case`. Un jour et des jours s'ouvrent dans le calendrier (`js/calendrier.js`, `poserLesCalendriers`). */
const CASES = {
  texte: { html: (v, o) => `<input type="text" data-case${valeurDeDepart(v)}${prerempliDe(o)}>`, lire: tape },
  // UN TEXTE QUI SE PROPOSE PENDANT QU'ON TAPE (`o.cle` : la clé de sa case, que la route `propositions` lit) : le même
  // texte, sous lequel s'ouvre ce que la route propose.
  texte_propose: {
    html: (v, o) => `<input type="text" data-case data-propose="${echapper(o.cle)}" autocomplete="off" aria-autocomplete="list" aria-expanded="false"${
      valeurDeDepart(v)}${prerempliDe(o)}>`,
    lire: tape,
  },
  // UN TEXTE LONG, sur plusieurs lignes : une zone de texte, lue comme un texte.
  texte_long: { html: (v, o) => `<textarea rows="3" data-case${prerempliDe(o)}>${v == null ? "" : echapper(String(v))}</textarea>`, lire: tape },
  nombre: caseDeChiffre(nombreEcrit),
  montant: caseDeChiffre(montantEcrit),
  taux: caseDeChiffre(nombreEcrit),
  quantite: {
    html: (v, o) => `<input type="text" inputmode="numeric" data-case data-unite="${echapper(o.unite)}"${
      valeurDeDepart(v == null ? null : nombreEcrit(v[o.unite]))}${v == null || v[o.unite] == null ? "" : ` data-ecrit="${echapper(String(v[o.unite]))}"`}>`,
    lire: (x) => (tape(x) == null ? null : { [x.dataset.unite]: chiffreLu(x, nombreEcrit) }),
  },
  // UN OUI-NON PRÉ-REMPLI (`o.prerempli` : ce que le moteur prend sans lui) se montre tel que le moteur le prend, et se
  // change dans les deux sens : ce qui diffère du pré-rempli s'écrit, y revenir n'écrit rien. Sans pré-rempli, coché
  // s'écrit oui, décoché n'écrit rien. Un oui-non que la route exige (`o.obligatoire`) s'écrit toujours, oui ou non.
  oui_non: {
    html: (v, o) => `<input type="checkbox" data-case${(v == null ? o.prerempli : v) ? " checked" : ""}${
      o.prerempli == null ? "" : ` data-prerempli="${o.prerempli ? "oui" : "non"}"`}${o.obligatoire ? " data-obligatoire" : ""}>`,
    lire: (x) => (x.dataset.obligatoire != null ? x.checked
      : x.dataset.prerempli == null ? (x.checked ? true : null)
      : x.checked === (x.dataset.prerempli === "oui") ? null : x.checked),
  },
  mois: { html: (v) => `<input type="month" data-case${valeurDeDepart(v)}>`, lire: tape },
  date: {
    html: (v, o) => `<input type="text" data-case data-calendrier="jour" autocomplete="off"${
      o.prerempli == null ? ` placeholder="jj/mm/aaaa"` : prerempliDe(o, jjmmaaaa)}${valeurDeDepart(v == null ? null : jjmmaaaa(v))}>`,
    // Un jour part tel qu'il est tapé : le moteur le met en forme (`socle::date::Jour`, lu dans une saisie) et refuse sur
    // sa case, en le citant, ce qui n'est pas une date.
    lire: (x) => x.value.trim() || null,
  },
  // Des jours : le bouton qui les dit ouvre le calendrier où l'on coche ; chaque jour garde ce qu'il dit de lui-même (sa
  // quantité, son lieu, son détail : `{jour, quantite, lieu, detail}`) tant qu'il reste coché. `o.mois` : le mois dont les jours se cochent
  // ici (ceux d'avant se lisent, ceux d'après sont ceux des mois suivants) ; `o.salarie` : de qui le calendrier montre
  // les contrats passés.
  jours: {
    html: (v, o) => `<span class="jours-case" data-case data-valeur="${echapper(JSON.stringify(v || []))}"${
      o.mois ? ` data-mois="${echapper(o.mois)}"` : ""}${o.salarie ? ` data-salarie="${echapper(o.salarie)}"` : ""}>
      <button type="button" class="jours-coches" data-calendrier="jours">${echapper(joursDits(v || [], o.mois || null))}</button></span>`,
    lire: (x) => JSON.parse(x.dataset.valeur),
  },
  liste: {
    html: (v, o) => (o.choix
      ? casesACocher(v, o.choix)
      : `<span data-case data-liste="textes">${[...(v || []), ""].map((t) => `<input type="text"${valeurDeDepart(t)}>`).join("")}
          <button type="button" class="lien" data-plus>+</button></span>`),
    lire: (x) => [...x.querySelectorAll(x.dataset.liste === "coches" ? "input:checked:not([data-tout])" : "input")]
      .map((c) => c.value.trim()).filter(Boolean),
  },
  // Plusieurs valeurs d'une liste fermée : une case à cocher par choix, son libellé à côté ; les codes cochés, dans
  // l'ordre de la liste.
  plusieurs_choix: {
    html: (v, o) => casesACocher(v, o.choix || []),
    lire: (x) => [...x.querySelectorAll("input:checked:not([data-tout])")].map((c) => c.value),
  },
  // Plusieurs valeurs d'une liste que la route rend à côté (`choix` du geste, sous la clé de la case) : la même case.
  get plusieurs_choix_rendus() { return CASES.plusieurs_choix; },
  // Une période (un mois, une année, toutes les années) : une liste déroulante des périodes que la route offre, les
  // mois sous leur année.
  periode: { html: (v, o) => listeQuiSeCherche(`data-case${attributsDuChoix(o.choix, o.obligatoire)}`, optionsDuChoix(v, o.choix, null, o.obligatoire)), lire: (x) => x.value || null },
  // Un choix vide que le moteur pré-remplit (`o.prerempli` : le métier que la paie applique) montre ce qu'il prend dans
  // sa case vide ; choisir une valeur de la liste l'écrit, celle qui est montrée comprise ; le vide n'écrit aucune valeur : la carte n'en dit pas, et le pré-rempli se montre.
  // Une case que la charge exige (`o.obligatoire`) n'offre pas le vide (`optionsDuChoix`).
  choix: { html: (v, o) => listeQuiSeCherche(`data-case${attributsDuChoix(o.choix, o.obligatoire)}`, optionsDuChoix(v, o.choix, o.prerempli, o.obligatoire)), lire: (x) => x.value || null },
  choix_rendu: { html: (v, o) => listeQuiSeCherche(`data-case${attributsDuChoix(o.choix, o.obligatoire)}`, optionsDuChoix(v, o.choix, o.prerempli, o.obligatoire)), lire: (x) => x.value || null },
  // Une valeur composée que le moteur décrit par son sens : elle se lit, elle ne se saisit pas d'une case.
  objet: { html: (v) => `<span class="case-objet" data-case>${echapper(objetEnClair(v))}</span>`, lire: () => undefined },
  // UNE VALEUR FAITE DE PARTIES (`partiesDe`, `lireLesParties`). Vide de tout ce qu'elle dit, la valeur est vide.
  parties: {
    html: (v, o) => `<span class="case-parties" data-case${attributsDesParties(v, o)}>${partiesDe(v || {}, o)}</span>`,
    lire: (x) => { const lu = lireLesParties(x); return rienDit(lu) ? null : lu; },
  },
  // DES RANGÉES (les autres établissements) : chacune ses parties (`o.parties`), une croix qui la retire, et sous elle
  // ses temps (`o.temps.lignes`, par la clé de la rangée) ; le bouton que la route nomme en ajoute une (`o.ajouter`). Des
  // rangées que la route ne fait pas ajouter (aucun `ajouter` : l'avenant qu'un envoi fait partir) ne se retirent pas
  // non plus : seules leurs parties se saisissent. Une rangée qui ne dit rien ne part pas ; plus aucune rangée, la valeur
  // est vide.
  rangees: {
    html: (v, o) => {
      const tempsDe = (l) => {
        const t = o.temps && l && l.nic ? o.temps.lignes.find((x) => x.cle === l.nic) : null;
        return t ? t.cases.flatMap((c) => [c.avant, c.a_venir]).filter(Boolean)
          .map((x) => `<small class="case-dit">${echapper(x.valeur)} · ${echapper(x.dit)}</small>`).join("") : "";
      };
      const retirer = o.ajouter ? boutonSigne("enlever", "retirer", "", "retirer-rangee") : "";
      // DES PARAGRAPHES (`a_inserer` : ce qui s'insère dans leur texte) : une poignée pour les ranger, et sous le texte où
      // l'on écrit, ses listes (`equiperLesTextes`).
      const ins = o.a_inserer || [];
      const poignee = ins.length ? `<button type="button" class="poignee" aria-label="${echapper(motDe("deplacer"))}" title="${echapper(motDe("deplacer"))}"></button>` : "";
      const listes = ins.length ? `<span class="a-inserer">${ins.map((x) => `<button type="button" class="lien" data-inserer="${echapper(JSON.stringify(x.liste))}">${echapper(x.libelle)}</button>`).join("")}</span>` : "";
      const rangee = (l) => `<div class="rangee">${poignee}<span class="case-parties" data-rangee${attributsDesParties(l, o)}>${partiesDe(l || {}, o)}</span>
        ${retirer}${listes}${tempsDe(l)}</div>`;
      return `<div class="case-rangees${ins.length ? " paragraphes" : ""}" data-case>${(Array.isArray(v) ? v : []).map(rangee).join("")}${o.ajouter
        ? `<template>${rangee(null)}</template><button type="button" class="secondaire" data-rangee-plus>${echapper(o.ajouter)}</button>` : ""}</div>`;
    },
    lire: (x) => {
      const l = [...x.querySelectorAll(":scope > .rangee > [data-rangee]")].map((r) => lireLesParties(r)).filter((r) => !rienDit(r));
      // Des paragraphes tous retirés sont une liste vide, que la route juge ; ailleurs, aucune rangée est une case vide.
      return l.length || x.classList.contains("paragraphes") ? l : null;
    },
  },
  // UN OUI-NON QUI SE CHOISIT DANS UNE LISTE (« true », « false ») : il écrit vrai ou faux.
  choix_oui_non: {
    html: (v, o) => listeQuiSeCherche(`data-case${attributsDuChoix(o.choix, o.obligatoire)}`, optionsDuChoix(v == null ? null : String(v), o.choix, null, o.obligatoire)),
    lire: (x) => (x.value === "" ? null : x.value === "true"),
  },
  // DU HTML COLLÉ (la signature des courriels), tel que le moteur le rend, nettoyé ; vide, son exemple. Le navigateur
  // récrit le HTML qu'il montre : non touché (`data-rendu`, posé par `brancherLesCases`), il repart tel que la route l'a
  // rendu.
  html: {
    html: (v, o) => `<div class="case-html" contenteditable="true" data-case${o.exemple ? ` data-exemple="${echapper(o.exemple)}"` : ""}${
      v == null ? "" : ` data-valeur="${echapper(String(v))}"`}>${v == null ? "" : String(v)}</div>`,
    lire: (x) => {
      if (x.dataset.rendu != null && x.innerHTML === x.dataset.rendu) return x.dataset.valeur == null ? null : x.dataset.valeur;
      return x.textContent.trim() || x.querySelector("img") ? x.innerHTML.trim() : null;
    },
  },
  // UN FICHIER QUE LA PERSONNE CHOISIT SUR SON POSTE, des types que la fiche admet (`o.admis`) : ses octets partent en
  // base64, lus dès qu'il est choisi (`brancherLesCases`) ; rien de choisi, la case est vide.
  fichier: {
    html: (v, o) => `<input type="file" data-case${o.admis ? ` accept="${echapper(o.admis.join(","))}"` : ""}>`,
    lire: (x) => (x.dataset.contenu == null ? null : x.dataset.contenu),
  },
  // DES FICHIERS DU POSTE, chacun son nom et ses octets en base64 (`routes::import::FichierDuPoste`), lus dès qu'ils
  // sont choisis (`brancherLesCases`) ; rien de choisi, la case est vide.
  fichiers: {
    html: () => `<input type="file" multiple data-case>`,
    lire: (x) => (x.dataset.pieces == null ? null : JSON.parse(x.dataset.pieces)),
  },
  // UN MOT DE PASSE QU'UN HUMAIN TAPE : masqué, jamais pré-rempli, que le navigateur ne propose ni ne génère (la forme ne
  // dit pas si c'est l'actuel ou un neuf : `off`, comme la boîte du mot de passe) ; le journal des gestes de la page ne
  // dit que qu'il a été tapé (`js/tuyau.js`). Il part tel qu'il est tapé, blancs compris.
  mot_de_passe: { html: () => `<input type="password" autocomplete="off" data-case>`, lire: (x) => (x.value === "" ? null : x.value) },
  // DES CAPTURES QUE LA PERSONNE MONTRE (« Un problème, une idée ? ») : leurs vignettes, choisir des images, prendre
  // l'écran, et coller (`brancherLesCaptures`, js/filet.js) ; ses limites et ses mots viennent de la route (`o.captures`).
  // Chacune part avec son type et ses octets ; aucune, la case est vide.
  captures: {
    html: (v, o) => `<div class="case-captures" data-case data-captures="${echapper(JSON.stringify(o.captures))}"><div class="sg-vignettes"></div>
      <p class="sg-ajout"><label class="lien">${echapper(o.captures.choisir)}<input type="file" accept="${echapper(o.captures.types.join(","))}" multiple hidden></label>
      · <button type="button" class="lien" data-capturer>${echapper(o.captures.capturer)}</button></p></div>`,
    lire: (x) => (x._captures && x._captures.length ? x._captures.map((c) => ({ type: c.type, donnees: c.donnees })) : null),
  },
};
// UN DOSSIER DU POSTE, dit en entier, se tape comme un texte ; la fenêtre qui a le sélecteur du système le fait choisir
// avant d'ouvrir la boîte de son geste (`faireLeGeste`).
CASES.dossier = CASES.texte;

/** L'ADRESSE OÙ LA FENÊTRE SERT UN DOCUMENT QUE LA ROUTE NOMME (`adresse`, `routes::ouverture::DocumentMontre`), refaite à
 *  chaque fois : le document a pu changer depuis. */
const adresseDuDocument = (d) => `${d.adresse}${d.adresse.includes("?") ? "&" : "?"}jeton=${encodeURIComponent(JETON)}&t=${Date.now()}`;

/** Ce que dit le bouton des jours cochés : « 5–6, 9, 12–13 », sans mois quand tous sont dans celui de la case (`mois`,
 *  AAAA-MM), sinon chaque mois après ses jours (« 17–18 déc. · 9 janv. ») ; ou l'invitation. */
function joursDits(jours, mois) {
  if (!jours.length) return "— jours —";
  const parMois = new Map();
  jours.map(jourDe).sort().forEach((iso) => parMois.set(iso.slice(0, 7), [...(parMois.get(iso.slice(0, 7)) || []), iso]));
  if (parMois.size === 1 && parMois.has(mois)) return joursEnClair(parMois.get(mois));
  return [...parMois.values()].map((isos) => joursEnClair(isos) + " " + MOIS_ABR[+isos[0].slice(5, 7) - 1]).join(" · ");
}

/** LA CASE d'une forme, sans libellé ; une forme que la table n'a pas est une faute de la page : elle se dit. Une valeur
 *  composée que la route rend sous une forme simple (l'emploi d'une carte, un objet décrit « texte ») se montre en
 *  lecture, comme un objet : elle ne s'écrit pas dans une case de texte. */
function caseDeForme(forme, v, o = {}) {
  const f = v != null && typeof v === "object" && FORMES_SIMPLES.has(forme) ? "objet" : forme;
  const c = CASES[f];
  if (!c) throw new Error(`La forme « ${f} » n'a pas de case dans la page.`);
  return c.html(v, o).replace("data-case", `data-case data-forme="${f}"`);
}

/** La valeur d'une case (l'élément qui porte `data-case`), lue par sa forme. */
function lireLaCase(x) {
  return CASES[x.dataset.forme].lire(x);
}

/** UN FICHIER DÉPOSÉ SUR `zone` (glissé depuis le poste) : `preneur()`, au moment du glisser, rend ce qui le prend (une
 *  fonction des fichiers déposés), ou rien quand personne ne le prend ici. Un dépôt qui ne porte pas de fichier ne fait
 *  rien. La zone ne se branche qu'une fois (la boîte sert à toutes les boîtes). */
function recevoirLeFichier(zone, preneur) {
  if (zone.dataset.depot) return;
  zone.dataset.depot = "1";
  const porteUnFichier = (ev) => ev.dataTransfer && [...ev.dataTransfer.types].includes("Files");
  zone.addEventListener("dragover", (ev) => {
    if (!porteUnFichier(ev) || !preneur()) return;
    ev.preventDefault();
    zone.classList.add("depot-survole");
  });
  zone.addEventListener("dragleave", (ev) => { if (!zone.contains(ev.relatedTarget)) zone.classList.remove("depot-survole"); });
  zone.addEventListener("drop", (ev) => {
    zone.classList.remove("depot-survole");
    if (!porteUnFichier(ev) || !ev.dataTransfer.files.length) return;
    ev.preventDefault();
    const prendre = preneur();
    if (!prendre) return;
    ev.stopPropagation();
    prendre(ev.dataTransfer.files);
  });
}

/** LES FICHIERS `liste` (choisis ou lâchés), chacun son nom et ses octets en base64 : ce que porte une case `fichiers`. */
function lireLesFichiers(liste) {
  return Promise.all([...liste].map((f) => new Promise((ok, ko) => {
    const l = new FileReader();
    l.onload = () => ok({ nom: f.name, contenu: String(l.result).split(",").pop() });
    l.onerror = () => ko(l.error);
    l.readAsDataURL(f);
  })));
}

/** Le sélecteur de fichiers du poste, plusieurs à la fois : les fichiers choisis, ou rien s'il est annulé. */
function choisirDesFichiers() {
  return new Promise((ok) => {
    const x = document.createElement("input");
    x.type = "file";
    x.multiple = true;
    x.onchange = () => ok(x.files);
    x.oncancel = () => ok(null);
    x.click();
  });
}

/** UN GESTE QUI PREND DES FICHIERS DU POSTE (`lacher` ; sa seule case est ces fichiers) : `fichiers`, lâchés sur son
 *  écran, partent par lui ; sans eux, le sélecteur du poste les fait choisir d'abord. Il part sans boîte. */
async function prendreLesFichiers(g, entete, apres, bouton, fichiers) {
  const choisis = fichiers || await choisirDesFichiers();
  if (!choisis || !choisis.length) return;
  let pieces;
  try { pieces = await lireLesFichiers(choisis); } catch (e) { dire(String(e), "erreur"); return; }
  // La zone dit que les fichiers se lisent, le temps de la réponse.
  const rallumer = occupe(bouton || (entete.quitter && entete.quitter.querySelector(".depot")), g.bouton);
  await faireLeGeste({ ...g, lacher: null, cases: [], phrases: [], charge: { ...g.charge, [g.cases[0].cle]: pieces } }, entete, apres, null);
  rallumer();
}

/** LES ÉCRANS QUI PRENNENT CE QU'ON LÂCHE SUR LA PAGE (`data-lacher`) : pour chacun, son geste qui prend des fichiers
 *  (`lacher`), l'en-tête et la suite de ce geste. */
const PRENEURS_DE_LA_PAGE = new WeakMap();

/** Le preneur de ce qu'on lâche sur la page : celui de l'écran qui se voit, quand aucune boîte n'est ouverte. */
function preneurDeLaPage() {
  if (document.querySelector(".voile:not(.cachee):not(.voile-lacher)")) return null;
  for (const c of document.querySelectorAll("[data-lacher]")) {
    const p = PRENEURS_DE_LA_PAGE.get(c);
    if (p && c.offsetParent !== null) return p;
  }
  return null;
}

// DES FICHIERS GLISSÉS SUR LA PAGE, quand l'écran qui se voit en prend : le voile des boîtes la couvre, et dit ce que
// devient ce qu'on lâche (`lacher` du geste) ; lâchés, ils partent par son geste. Ailleurs, rien ne se passe.
{
  let voile = null;
  const porteDesFichiers = (ev) => ev.dataTransfer && [...ev.dataTransfer.types].includes("Files");
  const cacher = () => { if (voile) voile.classList.add("cachee"); };
  document.addEventListener("dragover", (ev) => {
    const p = porteDesFichiers(ev) && preneurDeLaPage();
    if (!p || ev.defaultPrevented) return;
    ev.preventDefault();
    if (!voile) {
      voile = document.createElement("div");
      voile.className = "voile voile-lacher";
      document.body.append(voile);
    }
    voile.innerHTML = `<div class="boite"><div class="boite-corps">${echapper(p.g.lacher)}</div></div>`;
    voile.classList.remove("cachee");
  });
  document.addEventListener("dragleave", (ev) => { if (!ev.relatedTarget) cacher(); });
  document.addEventListener("dragend", cacher);
  document.addEventListener("drop", (ev) => {
    cacher();
    const p = porteDesFichiers(ev) && ev.dataTransfer.files.length && preneurDeLaPage();
    if (!p || ev.defaultPrevented) return;
    ev.preventDefault();
    prendreLesFichiers(p.g, p.entete, p.apres, null, ev.dataTransfer.files);
  });
}

/** Ce qui pose un dépôt dans la case fichier `x` (`deposerLeFichier`), si elle est à l'écran. */
const dansLaCase = (x) => (x && x.isConnected ? (fichiers) => deposerLeFichier(x, fichiers) : null);

/** La case fichier de `bloc` quand il n'en a qu'une, sinon rien. */
function seuleCaseFichier(bloc) {
  const l = bloc.querySelectorAll('input[type="file"][data-case]');
  return l.length === 1 ? l[0] : null;
}

/** Pose `fichiers` (ceux d'un dépôt) dans la case fichier `x`, et la fait lire. */
function deposerLeFichier(x, fichiers) {
  x.files = fichiers;
  x.dispatchEvent(new Event("change", { bubbles: true }));
}

/** Branche ce qu'une case fait seule dans `bloc` : le « + » d'une liste, les calendriers (`o` : ce que le calendrier lit
 *  des mois passés, `o.passes(mois, salarie)`, quand l'écran qui l'appelle le sait). */
function brancherLesCases(bloc, o = {}) {
  bloc.querySelectorAll("[data-plus]").forEach((b) => {
    b.onclick = () => {
      const x = document.createElement("input");
      x.type = "text";
      b.before(x);
      x.focus();
    };
  });
  bloc.querySelectorAll(".case-html").forEach((x) => { if (x.dataset.rendu == null) x.dataset.rendu = x.innerHTML; });
  bloc.querySelectorAll('[data-forme="captures"]').forEach((x) => { if (!x._captures) brancherLesCaptures(x); });
  bloc.querySelectorAll("[data-tout]").forEach((m) => suivreLaCaseDeTete(m, casesSousTout(m)));
  // Une partie qu'une autre ouvre (`partiesDe`) se montre dès que celle-ci la dit, et se cache dès qu'elle dit autre chose.
  bloc.querySelectorAll(".case-parties").forEach((x) => {
    if (x._suitSesParties || !x.querySelector(":scope > [data-ouverte-par]")) return;
    x._suitSesParties = true;
    ["input", "change"].forEach((quoi) => x.addEventListener(quoi, () => montrerLesPartiesOuvertes(x)));
  });
  // Un fichier choisi se lit en base64 (sans l'en-tête de l'adresse data:) ; le moteur reconnaît son format à ses
  // premiers octets, pas à son extension.
  bloc.querySelectorAll('input[type="file"][multiple][data-case]').forEach((x) => {
    x.onchange = () => {
      delete x.dataset.pieces;
      if (!x.files || !x.files.length) return;
      lireLesFichiers(x.files).then((p) => {
        x.dataset.pieces = JSON.stringify(p);
        x.dispatchEvent(new Event("case-lue", { bubbles: true }));
      }, (e) => dire(String(e), "erreur"));
    };
  });
  bloc.querySelectorAll('input[type="file"]:not([multiple])[data-case]').forEach((x) => {
    x.onchange = () => {
      delete x.dataset.contenu;
      const f = x.files && x.files[0];
      if (!f) return;
      const l = new FileReader();
      // Lu, il le dit (`case-lue`) : l'aperçu d'un geste attend ses octets (`montrerLApercu`).
      l.onload = () => {
        x.dataset.contenu = String(l.result).split(",").pop();
        x.dispatchEvent(new Event("case-lue", { bubbles: true }));
      };
      l.onerror = () => dire(String(l.error), "erreur");
      l.readAsDataURL(f);
    };
    // Un fichier se dépose aussi sur sa case, ou sur la boîte quand elle n'en a qu'une : c'est le même choix.
    recevoirLeFichier(x.closest(".case") || x, () => dansLaCase(x));
    const boite = x.closest("#boite");
    if (boite) recevoirLeFichier(boite, () => dansLaCase(seuleCaseFichier(boite)));
  });
  // Les rangées : « + » en ajoute une (le modèle vide), la croix retire la sienne ; la case le dit comme une saisie, quand
  // ce qu'elle vaut a changé (une rangée encore vide ne dit rien).
  const changer = (x) => x.dispatchEvent(new Event("change", { bubbles: true }));
  bloc.querySelectorAll("[data-rangee-plus]").forEach((b) => {
    b.onclick = () => {
      const liste = b.parentElement;
      const avant = JSON.stringify(lireLaCase(liste));
      b.before(liste.querySelector(":scope > template").content.cloneNode(true));
      brancherLesCases(liste, o);
      if (JSON.stringify(lireLaCase(liste)) !== avant) changer(liste);
    };
  });
  bloc.querySelectorAll(".retirer-rangee").forEach((b) => {
    b.onclick = () => { const liste = b.closest(".case-rangees"); b.closest(".rangee").remove(); changer(liste); };
  });
  bloc.querySelectorAll(".case-rangees.paragraphes").forEach(equiperLesTextes);
  poserLesCalendriers(bloc, o);
}

/** Combien de rangées de `liste` ne disent encore rien. */
function rangeesVides(liste) {
  return [...liste.querySelectorAll(":scope > .rangee > [data-rangee]")].filter((r) => rienDit(lireLesParties(r))).length;
}

/* ------------------------------------------------ les lignes de paie */

/** LES RUBRIQUES QUE DES LIGNES ONT PRISES, telles que les routes les rendent (`rubriques` de la route saisie, la route
 *  `formes-des-rubriques`), sous leur code : seulement celles-là (AGENTS, « On ne charge que ce qu'on ouvre »). Une
 *  rubrique que le moteur pose n'y vient pas : sa ligne n'a pas de cases à saisir. */
const RUBRIQUES = new Map();
/** Les codes déjà demandés à la route : une rubrique qu'elle ne rend pas ne se redemande pas. */
const RUBRIQUES_DEMANDEES = new Set();
/** La lecture en cours de chaque code demandé, que ce qui en a besoin attend aussi. */
const RUBRIQUES_EN_LECTURE = new Map();

/** Retient les rubriques `rubriques` qu'une route rend. */
function connaitreLesRubriques(rubriques) {
  (rubriques || []).forEach((r) => { RUBRIQUES.set(r.code, r); RUBRIQUES_DEMANDEES.add(r.code); });
}

/** LES RUBRIQUES `codes`, lues de la route `formes-des-rubriques` pour celles qu'on n'a pas encore demandées. */
async function lireLesRubriques(codes) {
  const manquent = [...new Set(codes.filter((c) => c && !RUBRIQUES_DEMANDEES.has(c)))];
  if (manquent.length) {
    manquent.forEach((c) => RUBRIQUES_DEMANDEES.add(c));
    const lecture = api(PORTES.formes_des_rubriques, { codes: manquent })
      .then((r) => connaitreLesRubriques(r.rubriques), (e) => { manquent.forEach((c) => RUBRIQUES_DEMANDEES.delete(c)); throw e; })
      .finally(() => manquent.forEach((c) => RUBRIQUES_EN_LECTURE.delete(c)));
    manquent.forEach((c) => RUBRIQUES_EN_LECTURE.set(c, lecture));
  }
  await Promise.all([...new Set(codes.map((c) => RUBRIQUES_EN_LECTURE.get(c)).filter(Boolean))]);
}

/** La rubrique de code `code`, telle qu'une route l'a rendue ; aucune tant qu'on ne l'a pas lue. */
function rubriqueDe(code) {
  return RUBRIQUES.get(code);
}

/** LA LIGNE QUE LA ROUTE LIT, depuis la ligne `l` telle qu'elle est écrite : sa rubrique et chacune des clés que sa rubrique
 *  dit (`cles`), rien d'autre ; une clé qu'elle ne porte pas encore est vide (`null`, `[]` pour des jours ou une liste). */
function ligneDonnee(l, rubrique) {
  const vide = (c) => (c.forme === "jours" || c.forme === "liste" ? [] : null);
  return Object.fromEntries(rubrique.cles.map((c) => [c.cle, l[c.cle] === undefined ? vide(c) : l[c.cle]]));
}

/** Les clés d'une ligne : celles que sa rubrique dit (`cles`) ; une ligne sans rubrique ne dit que les clés dont les
 *  valeurs sont offertes à toutes les lignes (`communs` : la rubrique, parmi celles que la carte propose). */
function clesDeLaLigne(r, communs) {
  return r ? r.cles : TROUSSE.cles_sans_rubrique.filter((c) => communs[c.cle]);
}

/** LES COLONNES DES LIGNES : les colonnes fixes que la route rend (`colonnes_de_ligne` de la trousse des cartes : « Rubrique, Jours,
 *  Quantité, Taux, Montant »), toutes, sur toutes les lignes, même vides ; sous chacune, les clés de base que les
 *  rubriques des lignes y rangent (`colonne`). Les jours du mois et ceux des mois suivants s'y cochent dans un seul
 *  calendrier. Une clé sans colonne (`colonne` vide), une liste à cocher et une clé que la route place ailleurs
 *  (`place`) se posent sous leur ligne ou dans son détail. Le montant que la route rend d'une ligne se montre sous la
 *  colonne du montant (sa clé, `montant`) ; il se clique quand la route le dit (`se_vise`). Une ligne au montant y a sa case. */
function colonnesDesLignes(lignes, communs) {
  const colonnes = TROUSSE.colonnes_de_ligne.map((x) => ({ ...x, cles: [] }));
  (lignes.length ? lignes : [{}]).forEach((l) => clesDeLaLigne(rubriqueDe(l.rubrique), communs).forEach((c) => {
    if (c.colonne == null || c.forme === "liste" || c.place !== "base") return;
    const col = colonnes.find((x) => x.colonne === c.colonne);
    if (col && !col.cles.includes(c.cle)) col.cles.push(c.cle);
  }));
  return colonnes;
}

/** LE TITRE D'UNE CASE TEL QUE LA ROUTE LE REND (`t` : `titre`, `obligatoire`, `survol`, `aide`) : son nom, son étoile
 *  rouge quand elle est obligatoire, son survol sur le nom, et son « ? » quand elle a une aide (`porte` : ce qui
 *  l'ouvre). */
function titreDeCase(t, porte = "") {
  const survol = t.survol ? ` class="survol" title="${echapper(t.survol)}"` : "";
  return `<span${survol}>${echapper(t.titre || "")}</span>${t.obligatoire ? `<span class="etoile" aria-hidden="true">*</span>` : ""}${porte}`;
}

/** La largeur d'une colonne, par sa forme : une liste où l'on choisit prend au moins celle de son choix (on ne coupe
 *  jamais un texte), un texte s'élargit, un nombre reste court. */
const LARGEUR_DE_COLONNE = {
  choix_rendu: "minmax(max-content, 1.4fr)", choix: "minmax(max-content, 1.4fr)", texte: "minmax(8rem, 2fr)",
  quantite: "minmax(4rem, .5fr)", nombre: "minmax(4.5rem, .6fr)", taux: "minmax(4.5rem, .6fr)", montant: "minmax(5rem, .7fr)", jours: "minmax(10rem, 2fr)",
};

/** LE DÉTAIL DES JOURS D'UNE LIGNE (`p` : `par_jour` de ce que la route rend de la ligne) : replié, son titre (`titre`)
 *  et son étoile (`obligatoire`) ; ouvert, les titres de ses colonnes une fois (`tetes` : autant que la route en rend,
 *  chacun son nom, son étoile, son survol et son « ? », `titreDeCase`), puis une rangée par jour : sa date, une case par
 *  colonne (`cases`, dans l'ordre des titres ; son nom est sur sa colonne, celui d'une coche à côté d'elle), et sa croix (`retirer`, son libellé),
 *  qui le retire de la ligne. Les aides des colonnes (`aide` : ce qu'elle demande, sa référence, ses textes à lire) se
 *  posent sous le détail, cachées, et le « ? » de leur titre les ouvre. `ouverte` : on l'avait ouvert (le seul confort de
 *  la page : il ne décide rien). Replié, la route n'en rend que le titre et l'étoile (sans `jours`) : l'ouvrir fait lire
 *  le reste (`data-a-lire`, `brancherLesJoursDesLignes`). Une case d'un jour montre ce que la route en
 *  rend (`valeur`, `prerempli`), sous sa clé : celle du jour, celle de la ligne quand la route le dit (`de_la_ligne` :
 *  le lieu du premier jour est celui de la ligne), ou, pour une case qu'il coche, son code dans les cases du jour
 *  (`code`). `i` : le rang de la ligne. Sous les jours, son pied (`pied` : les cases de la ligne que la route y place,
 *  repliées). */
function joursDeLaLigne(p, ouverte, unite, i, pied = "", tete = "") {
  if (!p.jours) {
    return `<details class="detail-contrat" data-a-lire${ouverte ? " open" : ""}><summary>${echapper(p.titre)}${
      p.obligatoire ? `<span class="etoile" aria-hidden="true">*</span>` : ""}</summary></details>`;
  }
  const croix = (j) => croixDeLigne("retirer-jour", j.retirer);
  const marque = (j, c) => (c.code ? `data-case data-jour="${echapper(j.jour)}" data-jour-coche="${echapper(c.cle)}" data-jour-case="${echapper(c.code)}"`
    : c.de_la_ligne ? `data-case data-cle="${echapper(c.cle)}"`
    : `data-case data-jour="${echapper(j.jour)}" data-jour-cle="${echapper(c.cle)}"`);
  // LES COCHES D'UNE COLONNE DE JOURS, la pièce de la charte : chaque jour a la sienne, son nom à côté (`libelle`), et la
  // colonne, au-dessus d'elles, « Tout », qui les coche ou les décoche toutes (`suivreLaCaseDeTete`). Celle qui envoie son
  // propre changement (la facture, à droite de son montant) le porte.
  const caseQuiChange = (c, quoi) => `<input type="checkbox" ${quoi} data-changement="${echapper(JSON.stringify(c.changement))}"${c.cochee ? " checked" : ""}>`;
  const caseDuJourNue = (j, c) => caseDeForme(c.forme, c.valeur, { unite, prerempli: c.prerempli, cle: c.cle }).replace("data-case", marque(j, c));
  const caseDuJour = (j, c, k) => `<span class="detail-case${c.manque ? " requise" : ""}" data-colonne="${k}">${
    c.code ? coche(caseDuJourNue(j, c), echapper(c.libelle)) : caseDuJourNue(j, c)}${
    c.coche ? coche(caseQuiChange(c.coche, `data-jour="${echapper(j.jour)}"`), echapper(c.coche.libelle)) : ""}${etoileDeLaCase(c.manque)}</span>`;
  // Une colonne à sa largeur, sauf celle d'un texte qui se propose (le lieu) : elle prend la place qui reste.
  const forme = (k) => (p.jours.length ? p.jours[0].cases[k].forme : null);
  const souple = p.tetes.some((t, k) => forme(k) === "texte_propose");
  const gabarit = ["6.5rem", ...p.tetes.map((t, k) => (forme(k) === "texte_propose" ? "minmax(9rem, 1fr)" : "auto")),
    souple ? "1.2rem" : "minmax(1.2rem, 1fr)"].join(" ");
  // La tête d'une colonne : son titre, qu'une colonne de coches n'a pas (chaque jour dit son nom) ; « Tout », au-dessus de
  // ses coches ; et ce qui l'explique, son « ? » ou son « i ».
  const deCoches = (k) => p.jours.length > 0 && p.jours.every((j) => j.cases[k].code);
  const tout = (k, libelle, c) => coche(c ? caseQuiChange(c, `class="coche-colonne" data-colonne="${k}"`)
    : `<input type="checkbox" class="coche-colonne" data-colonne="${k}">`, libelle);
  const porte = (t, k) => (t.aide ? porteDeLAide(t.aide, `${i}-${k}`, t.chiffre && { route: t.chiffre, ligne: i }) : "");
  const teteDe = (t, k) => (deCoches(k) ? tout(k, titreDeCase({ ...t, titre: motDe("tout_cocher") })) + porte(t, k)
    : t.toutes ? `<span class="detail-titre">${titreDeCase(t, porte(t, k))}</span>${tout(k, echapper(t.toutes.libelle), t.toutes)}${infoDuChamp(t.toutes.info)}`
    : titreDeCase(t, porte(t, k)));
  const aides = p.tetes.map((t, k) => (t.aide ? aideSousLaCase(t.titre, t.aide, `${i}-${k}`, t.chiffre) : "")).join("");
  // Le titre commun de colonnes voisines (`groupe`), une fois, au-dessus d'elles.
  const groupes = [];
  p.tetes.forEach((t) => {
    const dernier = groupes[groupes.length - 1];
    if (dernier && t.groupe && dernier.groupe === t.groupe) dernier.n += 1;
    else groupes.push({ groupe: t.groupe || null, n: 1 });
  });
  const rangeeDesGroupes = groupes.some((g) => g.groupe) ? `<div class="detail-jour groupe"><span></span>${groupes.map((g) => (g.groupe
    ? `<span class="detail-groupe" style="grid-column: span ${g.n}">${echapper(g.groupe)}</span>` : "<span></span>".repeat(g.n))).join("")}<span></span></div>` : "";
  return `<details class="detail-contrat"${ouverte ? " open" : ""}><summary>${echapper(p.titre)}${
    p.obligatoire ? `<span class="etoile" aria-hidden="true">*</span>` : ""}</summary>${
      tete ? `<div class="detail-tete-de-ligne">${tete}</div>` : ""}${p.jours.length ? `<div class="detail-grille" style="--jours: ${gabarit}">
    ${rangeeDesGroupes}<div class="detail-jour tete"><span></span>${p.tetes.map((t, k) => `<span class="detail-tete">${teteDe(t, k)}</span>`).join("")}<span></span></div>
    ${p.jours.map((j) => `<div class="detail-jour"><span class="detail-date">${echapper(j.dates)}</span>${
      j.cases.map((c, k) => caseDuJour(j, c, k)).join("")}${croix(j)}</div>`).join("")}</div>` : ""}${
      pied ? `<div class="detail-pied">${pied}</div>` : ""}</details>${aides}`;
}

/** « TOUT » (Léandre, 13/12/2026 : « j'aime bien ton truc, c'est simple ») : en tête d'une liste d'au moins trois coches,
 *  une coche de plus, dessinée comme elles ; un clic les coche toutes, un second les décoche (`suivreLaCaseDeTete`).
 *  La même pour une liste d'une page et pour une liste de choix d'une boîte (`ajouterToutCocher`). */
const cocheTout = () => coche(`<input type="checkbox" data-tout>`, echapper(motDe("tout_cocher")));

/** Les coches que tient `maitre` (`data-tout`) : les autres de sa liste, hors les grisées. */
const casesSousTout = (maitre) => [...(maitre.closest("[data-case]") || maitre.parentElement.nextElementSibling || document.createElement("i"))
  .querySelectorAll('input[type="checkbox"]:not([data-tout]):not(:disabled)')];

// Un clic sur « Tout » coche ou décoche sa liste, et chacune dit son changement ; une coche de la liste le fait suivre.
document.addEventListener("change", (ev) => {
  const x = ev.target;
  if (!(x instanceof HTMLInputElement) || x.type !== "checkbox") return;
  if (x.dataset.tout != null) {
    // Retenu avant : chaque coche qui change fait suivre « Tout ».
    const voulu = x.checked;
    casesSousTout(x).forEach((c) => {
      if (c.checked !== voulu) { c.checked = voulu; c.dispatchEvent(new Event("change", { bubbles: true })); }
    });
    return;
  }
  const liste = x.closest("[data-case]");
  const maitre = liste && liste.querySelector(":scope > label > [data-tout]");
  if (maitre) suivreLaCaseDeTete(maitre, casesSousTout(maitre));
});

/** UNE CASE EN TÊTE DE CASES À COCHER (`maitre`, `cases` : celles qu'elle tient, hors les grisées) : cochée quand elles
 *  le sont toutes, à moitié quand certaines le sont. La même pour une colonne de jours et pour une liste de choix
 *  (`ajouterToutCocher`). */
function suivreLaCaseDeTete(maitre, cases) {
  const n = cases.filter((x) => x.checked).length;
  maitre.checked = cases.length > 0 && n === cases.length;
  maitre.indeterminate = n > 0 && n < cases.length;
}

// LA CASE EN TÊTE D'UNE COLONNE DE JOURS (`joursDeLaLigne`) coche ou décoche toute sa colonne d'un clic ; une case d'un
// jour la fait suivre. Écoutée avant tout autre : la carte qui lit ensuite le changement lit la colonne entière, et
// l'écrit d'un seul geste.
document.addEventListener("change", (ev) => {
  const x = ev.target;
  const grille = x.closest && x.closest(".detail-grille");
  if (!grille || x.type !== "checkbox") return;
  const jour = x.closest(".detail-case[data-colonne]");
  const maitre = x.classList.contains("coche-colonne") ? x : jour && grille.querySelector(`.coche-colonne[data-colonne="${jour.dataset.colonne}"]`);
  if (!maitre) return;
  const cases = casesDeLaColonne(maitre);
  if (x === maitre) cases.forEach((c) => { c.checked = maitre.checked; });
  suivreLaCaseDeTete(maitre, cases);
}, true);

/** Les cases d'une colonne de jours que tient sa case de tête (`maitre`), hors les grisées. */
function casesDeLaColonne(maitre) {
  return [...maitre.closest(".detail-grille").querySelectorAll(`.detail-case[data-colonne="${maitre.dataset.colonne}"] input[type="checkbox"]:not(:disabled)`)];
}

/** LE « i » (Léandre, 13/12/2026 : « un i à côté de regroupement ») : un petit rond gris pâle après un libellé ; ce qu'il
 *  dit se lit au survol. `texte` : une phrase courte que la réponse porte (l'aide d'un rang, ce que dit un choix) ; `i` :
 *  où lire le reste (sa route et sa charge), qui ne se demande que quand on y va. Un seul dessin pour tout le logiciel. */
function infoDuChamp(texte, i) {
  return `<span class="bulle-i info-du-champ" tabindex="0" title=""${texte ? ` aria-label="${echapper(texte)}"` : ""}${
    i ? ` data-i="${echapper(JSON.stringify(i))}"` : ""}>i</span>`;
}

/** Ce que dit le « i » `i`, sa route et sa charge en JSON : il se demande à chaque fois, une fiche enregistrée peut le changer. */
async function lireLeI(i) {
  const { route, charge } = JSON.parse(i);
  return (await api(route, charge)).rangs.flatMap((g) => g.dit).join("\n");
}

/** LE TEXTE D'UN « i », DÈS QU'ON Y VA (la souris ou le clavier) : posé sur la page, au-dessus de tout, sous le « i » ;
 *  il part quand on en sort. Une bulle du système attendrait une demi-seconde. */
let BULLE_DU_I = null, LE_I_VISE = null;
async function montrerLaBulleDuI(i) {
  cacherLaBulleDuI();
  const demande = (LE_I_VISE = i);
  let texte = i.getAttribute("aria-label") || "";
  if (i.dataset.i) {
    try {
      texte = [texte, await lireLeI(i.dataset.i)].filter(Boolean).join("\n");
    } catch (e) {
      texte = e.message;
    }
    if (LE_I_VISE !== demande || !i.isConnected) return;   // on en est déjà sorti
  }
  if (!texte) return;
  const b = document.createElement("div");
  b.className = "bulle-du-i";
  b.textContent = texte;
  document.body.appendChild(b);
  const r = i.getBoundingClientRect();
  const largeur = b.offsetWidth;
  b.style.left = `${Math.max(4, Math.min(r.left, window.innerWidth - largeur - 4))}px`;
  const dessous = r.bottom + 4;
  b.style.top = `${dessous + b.offsetHeight > window.innerHeight ? Math.max(4, r.top - b.offsetHeight - 4) : dessous}px`;
  BULLE_DU_I = b;
}
function cacherLaBulleDuI() {
  if (BULLE_DU_I) BULLE_DU_I.remove();
  BULLE_DU_I = LE_I_VISE = null;
}
for (const [entre, sort] of [["mouseover", "mouseout"], ["focusin", "focusout"]]) {
  document.addEventListener(entre, (ev) => {
    const i = ev.target instanceof Element && ev.target.closest(".info-du-champ");
    if (i) montrerLaBulleDuI(i);
  });
  document.addEventListener(sort, (ev) => {
    if (ev.target instanceof Element && ev.target.closest(".info-du-champ")) cacherLaBulleDuI();
  });
}

/** LE « ? » D'UNE CASE QUI A UNE AIDE (`aide` : ce qu'elle demande, sa référence, ses textes à lire) : il ouvre son aide,
 *  posée cachée sous la ligne (`aideSousLaCase`, de même `cle`) ; quand la route dit ce qui la chiffre (`chiffre` : sa
 *  route et la ligne), il l'appelle à chaque ouverture (`brancherLesBulles`). */
function porteDeLAide(aide, cle, chiffre) {
  const lit = chiffre ? ` data-chiffre="${echapper(chiffre.route)}" data-chiffre-ligne="${chiffre.ligne}"` : "";
  return `<button type="button" class="lien bulle-i aide-i" data-aide-case="${echapper(cle)}"${lit} aria-expanded="false" title="${
    echapper(aide.aide)}">?</button>`;
}

/** L'AIDE D'UNE CASE, cachée sous sa ligne jusqu'à ce que son « ? » l'ouvre (`porteDeLAide`) : son titre, ce qu'elle
 *  demande, la phrase de ce qui la chiffre quand elle en a (`chiffre`), sa référence et ses textes à lire. */
function aideSousLaCase(titre, aide, cle, chiffre) {
  return `<div class="aide-case" data-aide="${echapper(cle)}" hidden><b>${echapper(titre)}</b><div>${
    enPhrase(aide.aide)}</div>${chiffre ? `<div class="aide-chiffre"></div>` : ""}<div>${enPhrase(aide.reference)} ${textesALire(aide.lire)}</div></div>`;
}

/** CE QUI CHIFFRE UNE AIDE (`porteDeLAide`) : sa route, appelée avec la carte et la ligne (`contexteDuVise`), dit sa
 *  phrase sous l'aide ; un refus se dit comme ailleurs. */
async function chiffrerLAide(b, ou) {
  const carte = b.closest("[data-engagement]");
  try {
    const r = await aSonTour(() => api(b.dataset.chiffre, contexteDuVise(carte, +b.dataset.chiffreLigne)));
    ou.textContent = r.phrase;
  } catch (e) {
    ou.textContent = "";
    dire(e, "erreur");
  }
}

/** L'ÉTOILE ROUGE D'UNE CASE QUI MANQUE (`manque` : la route le dit, `manque` d'une case d'un jour, `a_remplir` d'une
 *  ligne), à côté d'elle : elle s'efface quand on la remplit (`brancherLesEtoiles`). */
function etoileDeLaCase(manque) {
  return manque ? `<span class="etoile etoile-case" aria-hidden="true">*</span>` : "";
}

/** Chaque case de `bloc` que la route dit manquer (`.requise`) montre son étoile, la perd quand on la remplit, et la
 *  retrouve vidée : le seul confort de la saisie, la route a dit laquelle manque. */
function brancherLesEtoiles(bloc) {
  bloc.querySelectorAll(".requise").forEach((z) => {
    const x = z.querySelector("[data-case]");
    if (!x) return;
    const voir = () => {
      const v = lireLaCase(x);
      const vide = v == null || v === "" || (Array.isArray(v) && !v.length);
      z.classList.toggle("remplie", !vide);
    };
    voir();
    x.addEventListener("input", voir);
    x.addEventListener("change", voir);
  });
}

/** UN GESTE DE LA CARTE SUR SES LIGNES, tel que la route le rend (`GesteSurLesLignes` : son libellé, et le changement
 *  qu'il ajoute à ceux d'`enregistrer-saisie`) : un bouton de la classe `classe`, qui porte son changement
 *  (`data-changement`) ; celui qui retire est la croix rouge (`boutonSigne`), qui dit son libellé au survol. */
const boutonDeLigne = (classe, g) =>
  `<button type="button" class="lien ${classe}" data-changement="${echapper(JSON.stringify(g.changement))}">${echapper(g.libelle)}</button>`;
const croixDeLigne = (classe, g) => boutonSigne("enlever", g.libelle, `data-changement="${echapper(JSON.stringify(g.changement))}"`, classe);

/** DES LIGNES DE PAIE, une par rangée, aux colonnes fixes et titrées une fois : chaque clé que sa rubrique dit, chacune
 *  sa case, puis la croix qui retire la ligne, au bout. Sous la ligne : ses cases à cocher (une liste, quand des valeurs
 *  sont offertes : sans elles, rien ne se coche et la valeur reste), ce que sa rubrique dit d'elle-même (`dit`), puis,
 *  à part, l'avis que la route rend de la ligne (`avis` : un abonnement pris en charge à moins de la moitié). Les
 *  mots de la rubrique (`mots` : « à », « € ») suivent ses nombres. `o.choix` : ce que les choix offrent à toutes les
 *  lignes (la rubrique) ; `choixDe(i)` et `choix` de ce que la route rend de la ligne (`o.rendues`) : ce qu'ils offrent
 *  en plus à la ligne `i` ; `o.mois`, `o.salarie` : ceux de ses
 *  jours (la case des jours). `o.bulles` : ce qu'une route dit d'une rubrique (`bulleDeLaLigne`), sous son code ;
 *  `o.aides` : ce qu'une ligne dit d'elle-même (`aides_de_ligne` de sa paie : son rang, son aide). Une ligne qui a l'une
 *  ou l'autre porte un « ? » à côté de sa rubrique, qui ouvre sa bulle sous elle (`o.ouvertes` : les rangs des lignes dont la bulle
 *  est ouverte). `o.poignees` : chaque ligne porte devant elle sa poignée (six points), qui la fait glisser ou la copie
 *  (`js/carte.js`, `brancherLesPoignees`). Une ligne qui a un « Détail » (`par_jour`) en porte le bouton à côté
 *  de ses jours. `o.ajout` : le geste qui ajoute une ligne (`boutonDeLigne`), au pied du tableau ; `o.retirer` : la croix de chaque
 *  ligne, dans leur ordre. */
function lignesDePaie(lignes, choixDe, o) {
  const rendues = o.rendues || [];
  const colonnes = colonnesDesLignes(lignes, o.choix);
  // L'aide de la ligne `i` (`aides_de_ligne` : son aide, et sa référence quand elle en a une), ou celle de ce que le moteur
  // pose sous elle (`aide` de la ligne rendue).
  const aideDe = (i) => (o.aides || []).find((x) => x.ligne === i) || (rendues.find((x) => x.ligne === i) || {}).aide || null;
  const conventionDe = (l) => (o.bulles && l.rubrique ? o.bulles[l.rubrique] : null);
  // D'où vient la rubrique, sous le « ? » de chaque ligne qui en a une (`a_son_fondement`) : lu quand on ouvre sa bulle
  // (`lireLeFondement`).
  const fondementDe = (l) => {
    const r = l.rubrique ? rubriqueDe(l.rubrique) : null;
    return r && r.a_son_fondement ? (FONDEMENTS.get(r.code) || { code: r.code, libelle: r.libelle, a_lire: true }) : null;
  };
  const bulleDe = (l, i) => (fondementDe(l) || conventionDe(l) || aideDe(i) ? { fondement: fondementDe(l), convention: conventionDe(l), aide: aideDe(i) } : null);
  const avecBulles = lignes.some(bulleDe);
  const avecDetail = rendues.some((x) => x.par_jour);
  const poignee = o.poignees ? ["0.9rem"] : [];
  const gabarit = poignee.concat(colonnes.map((c) => LARGEUR_DE_COLONNE[c.forme] || "minmax(6rem, 1fr)"), "2rem").join(" ");
  const tete = `<div class="ligne-paie tete">${o.poignees ? "<span class=\"place-poignee\"></span>" : ""}${colonnes.map((c) => `<span${
    c.cle === "montant" ? " class=\"tete-montant\"" : ""}>${titreDeCase(c)}</span>`).join("")}<span></span></div>`;
  const ajout = o.ajout ? `<div class="ajout">${boutonDeLigne("ajouter-ligne", o.ajout)}</div>` : "";
  return `<div class="lignes-paie" style="--colonnes: ${gabarit}">${lignes.length ? tete : ""}${lignes.map((l, i) => {
    const r = rubriqueDe(l.rubrique);
    const cles = clesDeLaLigne(r, o.choix);
    const rendue = rendues.find((x) => x.ligne === i);
    // Les choix que la route rend pour cette ligne seule (`choix` de ce qu'elle rend d'elle : les mois qu'un rappel de
    // salaire peut corriger).
    // La rubrique de la ligne se choisit dans la liste que la carte nomme ; ce qui y est choisi, sa rubrique.
    const deLaRubrique = estUneListeLongue(o.choix.rubrique) ? { rubrique: { ...o.choix.rubrique, choisi: r ? { code: r.code, libelle: r.libelle } : null } } : {};
    const choix = { ...o.choix, ...deLaRubrique, ...(r ? r.choix : {}), ...choixDe(i), ...((rendue && rendue.choix) || {}) };
    // Une case de la ligne qui manque, comme la route le dit (`a_remplir`) : son étoile à côté d'elle.
    const manque = (c) => !!(rendue && rendue.a_remplir && rendue.a_remplir.includes(c.cle));
    // Les mots de sa rubrique autour de ses nombres (`mots`) : après le premier ; avant et après le second ; après le
    // seul.
    const nombres = cles.filter((c) => c.forme === "quantite" || c.forme === "nombre" || c.forme === "montant" || c.forme === "taux").map((c) => c.cle);
    const mot = (k, sorte = "") => (k ? `<span class="mot${sorte}">${echapper(k)}</span>` : "");
    const mots = (cle) => {
      const k = nombres.indexOf(cle);
      if (!r || k < 0 || k > 1) return ["", ""];
      // Après le seul nombre (« km »), le mot se pose dans l'écart qui suit la colonne : la case garde sa largeur.
      if (nombres.length === 1) return ["", mot(r.mots[2], " apres-seul")];
      return k === 0 ? ["", mot(r.mots[0])] : [mot(r.mots[1]), mot(r.mots[2])];
    };
    // Le taux qu'une ligne prend sans qu'il soit une case à elle (l'heure qu'une majoration majore, le barème d'une
    // indemnité kilométrique) : la route l'écrit (`taux_ecrit.taux`, après son mot, `taux_ecrit.mot`), sous la colonne
    // qu'elle dit (`taux_ecrit.colonne`), et rend la case qui le choisit quand il se choisit (`taux_ecrit.case` : sa clé,
    // ses choix, sa valeur).
    const maj = rendue && rendue.taux_ecrit;
    const majoration = (col) => {
      if (!maj || col.colonne !== maj.colonne) return "";
      const m = maj.case;
      const choisir = m ? `<label class="colonne"><span class="colonne-libelle">${echapper(m.libelle)}</span>${caseDeForme(m.forme, m.valeur, { choix: m.choix })
        .replace("data-case", `data-case data-cle="${echapper(m.cle)}" data-cles="${echapper(m.cle)}"`)}</label>` : "";
      return `${maj.mot ? mot(maj.mot) : ""}${choisir}${maj.taux ? `<span class="taux-rendu">${echapper(maj.taux)}</span>` : ""}`;
    };
    // Le « ? » de la rubrique, à côté de sa case : il ouvre sous la ligne sa bulle. Une ligne sans bulle garde sa place.
    const bulle = bulleDe(l, i);
    const ouverte = !!(bulle && o.ouvertes && o.ouvertes.has(i));
    const titre = bulle ? (bulle.convention && bulle.convention.tete) || (bulle.aide && bulle.aide.aide) || (bulle.fondement && bulle.fondement.d_ou) || "" : "";
    const porte = !avecBulles ? "" : bulle
      ? `<button type="button" class="lien bulle-i" data-bulle="${i}" aria-expanded="${ouverte}" data-titre="${echapper(titre)}" title="${ouverte ? "" : echapper(titre)}"${
        bulle.convention ? ` aria-label="${echapper(bulle.convention.etiquette)}"` : ""}>?</button>`
      : `<span class="bulle-place"></span>`;
    // Le bouton du « Détail », à côté de la case des jours, ouvre et ferme les jours sous la rangée, sans bouger lui-même ;
    // son étoile dit qu'un jour attend une case (`obligatoire`).
    const pj = rendue && rendue.par_jour;
    const ouvert = !!(pj && ((o.parJour && o.parJour.has(i)) || (pj.s_ouvre && !(o.parJourFermes && o.parJourFermes.has(i)))));
    const detail = !avecDetail ? "" : pj
      ? `<button type="button" class="lien detail-bouton" aria-expanded="${ouvert}">${echapper(pj.titre)}${
        pj.obligatoire ? ` <span class="etoile" aria-hidden="true">*</span>` : ""}</button>`
      : `<span class="detail-place"></span>`;
    // Les clés de la ligne sous une colonne : celles de son rang (une même clé peut se ranger ailleurs sur une autre forme
    // de ligne : la part remboursée d'un abonnement sous la quantité, le pourcentage d'une majoration sous le taux).
    const deLaColonne = (c, col) => col.cles.includes(c.cle) && (col.forme === "jours" || c.colonne === col.colonne);
    const cellule = (col) => {
      const siennes = cles.filter((c) => deLaColonne(c, col));
      // Sans montant rendu, la cellule reste vide à sa place, où le montant qui arrive se pose ; sauf quand des cases se
      // posent sur la ligne (`sur_la_ligne`) : la colonne vide est alors à elles, comme toute colonne vide.
      if (!siennes.length && col.cle === "montant") {
        return (rendue && rendue.montant != null) || !cles.some((c) => c.place === "sur_la_ligne") ? montantDeLaLigne(rendue, i) : null;
      }
      // Sous la colonne de la majoration, la case de la ligne qui la partage, puis ce que la route en écrit (« [10] % de
      // 10,00 € »).
      const ecrit = majoration(col);
      if (!siennes.length && ecrit) return `<span class="colonne colonne-majoree">${ecrit}</span>`;
      if (!siennes.length) return null;
      const c = siennes[0];
      const marque = (h) => h.replace("data-case", `data-case data-cle="${c.cle}" data-cles="${siennes.map((x) => x.cle).join(" ")}"`);
      // La quantité que la ligne ne dit pas (ses jours disent la leur) : celle que la route rend, leur somme.
      const v = c.forme === "jours" ? siennes.flatMap((x) => l[x.cle] || [])
        : c.forme === "quantite" && l[c.cle] == null && rendue ? rendue.quantite : l[c.cle];
      // Les choix de la rubrique s'expliquent au survol, quand elle dit l'aide de la clé (`aides_des_choix`).
      const aide = r && r.aides_des_choix[c.cle] ? ` title="${echapper(r.aides_des_choix[c.cle])}"` : "";
      const [avant, apres] = mots(c.cle);
      // Le nombre de ses jours cochés ne se tape pas : la route le compte (`quantite_comptee`).
      if (c.forme === "quantite" && rendue && rendue.quantite_comptee) {
        return `<span class="colonne"${aide}><span class="colonne-libelle">${echapper(c.libelle)}</span>${avant}<span class="taux-rendu" data-comptee>${echapper(nombreEcrit(rendue.quantite[r.quantite]))}</span>${apres}</span>`;
      }
      const saisie = `<label class="colonne${manque(c) ? " requise" : ""}"${aide}><span class="colonne-libelle">${echapper(c.libelle)}</span>${avant}${marque(caseDeForme(c.forme, v, {
        cle: c.cle, unite: r ? r.quantite : null, choix: choix[c.cle], mois: siennes.length > 1 ? o.mois : null, salarie: o.salarie,
        prerempli: c.cle === "taux" && rendue ? rendue.taux_pris : null }))}${apres}${etoileDeLaCase(manque(c))}</label>`;
      // La case de la majoration garde sa largeur, ce que la route écrit la suit (« [10] % de 10,00 € »).
      return ecrit ? `<span class="colonne colonne-majoree">${saisie}${ecrit}</span>` : saisie;
    };
    // Les clés que la route pose sur la ligne (`sur_la_ligne` : le genre d'un avantage en nature), son nom devant, dans
    // les colonnes vides qui suivent la rubrique, comme une seule case.
    // (Une zone, pas un `label` : le « ? » de son nom est un bouton, que le nom ne doit pas actionner.)
    const surLaLigne = cles.filter((c) => c.place === "sur_la_ligne").map((c, k) => `<span class="colonne sur-la-ligne${manque(c) ? " requise" : ""}"><span>${
      titreDeCase({ titre: c.libelle, survol: c.survol }, c.aide ? porteDeLAide(c.aide, `${i}-l${k}`) : "")} : </span>${
      caseDeForme(c.forme, l[c.cle], { choix: choix[c.cle] }).replace("data-case", `data-case data-cle="${c.cle}"`)}${etoileDeLaCase(manque(c))}</span>`);
    const aidesSurLaLigne = cles.filter((c) => c.place === "sur_la_ligne").map((c, k) => (c.aide ? aideSousLaCase(c.libelle, c.aide, `${i}-l${k}`) : "")).join("");
    // Chaque colonne sa case, une vide gardant sa place ; les cases sur la ligne prennent les premières colonnes vides qui
    // se suivent.
    const cellules = [];
    // La case de la rubrique porte son « ? » à côté d'elle, celle des jours son « Détail ».
    const voisin = (col) => (col.cle === "rubrique" ? porte : col.forme === "jours" ? detail : "");
    colonnes.forEach((col) => {
      const seule = cellule(col), v = voisin(col);
      // Une colonne vide n'a de voisin que s'il se clique (le « Détail » d'une ligne qui n'a pas de jours à elle).
      const h = v && (seule != null || (col.forme === "jours" && pj)) ? `<span class="colonne avec-voisin">${seule || ""}${v}</span>` : seule;
      const derniere = cellules[cellules.length - 1];
      if (h != null) cellules.push({ h });
      else if (surLaLigne.length && derniere && !cellules.some((x) => x.vides)) cellules.push({ vides: 1 });
      else if (derniere && derniere.vides) derniere.vides += 1;
      else cellules.push({ h: `<span class="colonne vide"></span>` });
    });
    const rangee = cellules.map((x) => (x.vides ? `<span class="colonne sur-la-ligne-place" style="grid-column: span ${x.vides}">${surLaLigne.join("")}</span>` : x.h)).join("");
    const coches = cles.filter((c) => c.forme === "liste" && choix[c.cle] && choix[c.cle].length);
    // Au pied du « Détail », les cases que la route y rend (`par_jour.pied` : sa clé, sa place, son nom, sa forme, son
    // survol), dans son ordre : visible, son nom devant (le pays d'une journée à l'étranger, des heures), ou repliée sous
    // son nom, ouverte d'elle-même quand elle dit quelque chose (le territoire et le palier d'un frais).
    const dit = (x) => x != null && x !== "" && !(Array.isArray(x) && !x.length);
    const repliee = (c) => `<details class="ligne-avance"${dit(l[c.cle]) ? " open" : ""}><summary>${echapper(c.libelle)}</summary><label class="colonne"${
      r && r.aides_des_choix[c.cle] ? ` title="${echapper(r.aides_des_choix[c.cle])}"` : ""}><span class="colonne-libelle">${
        echapper(c.libelle)}</span>${caseDeForme(c.forme, l[c.cle], { choix: choix[c.cle] }).replace("data-case", `data-case data-cle="${c.cle}"`)}</label></details>`;
    const visible = (c) => `<label class="colonne${manque(c) ? " requise" : ""}"><span>${titreDeCase({ titre: c.libelle, survol: c.survol })} : </span>${
      caseDeForme(c.forme, l[c.cle], { choix: choix[c.cle] }).replace("data-case", `data-case data-cle="${c.cle}"`)}${etoileDeLaCase(manque(c))}</label>`;
    const cles_du_detail = (rendue && rendue.par_jour && rendue.par_jour.pied) || [];
    const tete = cles_du_detail.filter((x) => x.place === "tete_du_detail_visible").map(visible).join("");
    const pied = cles_du_detail.filter((x) => x.place !== "tete_du_detail_visible")
      .map((x) => (x.place === "pied_du_detail_visible" ? visible(x) : repliee(x))).join("");
    const sous = [
      ...coches.map((c) => `<span class="colonne">${caseDeForme(c.forme, l[c.cle], { choix: choix[c.cle] })
        .replace("data-case", `data-case data-cle="${c.cle}"`)}</span>`),
      r && r.dit ? `<span class="discret">${enPhrase(r.dit)}</span>` : "",
    ].filter(Boolean);
    return `<div class="ligne-paie" data-ligne="${i}" data-valeur="${echapper(JSON.stringify(l))}">
      ${o.poignees ? `<span class="poignee" tabindex="0" title="${echapper(motDe("poignee_dit"))}" aria-label="${echapper(motDe("poignee_dit"))}"></span>` : ""}
      ${rangee}
      ${o.retirer && o.retirer[i] ? croixDeLigne("retirer-ligne", o.retirer[i]) : ""}
      ${aidesSurLaLigne}
      ${pj ? joursDeLaLigne(pj, ouvert, r ? r.quantite : null, i, pied, tete) : ""}
      ${sous.length ? `<div class="ligne-sous">${sous.join("")}</div>` : ""}
      ${rendue && rendue.posees ? rendue.posees.map((p) => `<div class="ligne-posee"><span>${echapper(p.dit)}</span><span class="montant-rendu">${echapper(euros(p.montant))}</span></div>`).join("") : ""}
      ${rendue && rendue.avis ? `<div class="ligne-sous"><span class="avis-ligne">${avisAvecLien(rendue.avis)}</span></div>` : ""}
      ${rendue && rendue.ailleurs ? `<div class="ligne-sous"><span class="avis-ligne">${enPhrase(rendue.ailleurs)}</span></div>` : ""}
      ${bulle ? bulleDeLaLigne(bulle, ouverte) : ""}
    </div>`;
  }).join("")}${ajout}</div>`;
}

/** LE MONTANT QUE LA ROUTE REND D'UNE LIGNE (`rendue`, la ligne de rang `i`), sous la colonne du montant. Un montant que
 *  la route dit se viser (`se_vise`, sa cible) se clique : la carte ouvre sous lui la boîte qui le vise, sur cette cible.
 *  Sans montant rendu (`null`, ou pas de ligne rendue), la cellule est là, vide : le montant qui arrive s'y pose (sauf
 *  sur une ligne qui pose des cases sur elle, `lignesDePaie`). Ce qu'il dit au survol (`survol_du_montant` : la part d'un
 *  frais qui entre dans le brut), la pièce « survol » de la charte le porte. */
function montantDeLaLigne(rendue, i) {
  if (!rendue || rendue.montant == null) return `<span class="colonne montant-rendu"></span>`;
  const montant = rendue.survol_du_montant
    ? `<span class="survol" title="${echapper(rendue.survol_du_montant)}">${echapper(euros(rendue.montant))}</span>`
    : echapper(euros(rendue.montant));
  return rendue.se_vise
    ? `<span class="colonne montant-rendu"><button type="button" class="lien montant-vise" data-viser-ligne="${i}" data-viser-cible="${echapper(rendue.se_vise)}">${montant}</button></span>`
    : `<span class="colonne montant-rendu">${montant}</span>`;
}

/** Le « Détail » ouvert ou fermé à la main : `ouverts` et `fermes` gardent les rangs des lignes, pour qu'il le reste quand
 *  les lignes se redessinent (sans la main, il s'ouvre quand la route le dit, `s_ouvre`) ; `lire` : ce qui fait lire celui dont la route n'a rendu que le titre. */
function brancherLesJoursDesLignes(bloc, ouverts, fermes, lire) {
  brancherLesEtoiles(bloc);
  bloc.querySelectorAll(".coche-colonne").forEach((m) => suivreLaCaseDeTete(m, casesDeLaColonne(m)));
  bloc.querySelectorAll(".detail-contrat").forEach((d) => {
    const ligne = d.closest(".ligne-paie");
    const b = ligne.querySelector(":scope > .avec-voisin > .detail-bouton");
    d.ontoggle = () => {
      const i = +ligne.dataset.ligne;
      (d.open ? ouverts : fermes).add(i);
      (d.open ? fermes : ouverts).delete(i);
      if (d.open && d.dataset.aLire !== undefined) lire();
      if (!b) return;
      b.setAttribute("aria-expanded", String(d.open));
    };
    if (b) b.onclick = () => { d.open = !d.open; };
  });
}

/** UN MONTANT DE L'AIDE, tel que la route le rend : le minimum de la convention (`convention`), barré quand la route dit
 *  le SMIC qui passe par-dessus (`smic`), puis ce qui le suit (`apres`). Le SMIC n'est en gras que sur la ligne « à
 *  partir de » (`gras`), comme dans la maquette. */
function montantDeLAide(m, gras = false) {
  if (!m) return "";
  const smic = m.smic ? (gras ? `<b>${echapper(m.smic)}</b>` : echapper(m.smic)) : "";
  return m.smic
    ? ` <s>${echapper(m.convention)}</s> ${smic}${m.apres ? ` ${echapper(m.apres)}` : ""}`
    : ` ${echapper(m.convention)}`;
}

/** UNE LIGNE DE L'AIDE QUI CITE SES TEXTES : ce qu'elle dit (`dit`), son `minimum` quand elle en a un, et chaque passage
 *  qu'elle cite (`lire`, `textesALire`). */
function ligneDeLAide(d) {
  return `${enPhrase(d.dit)}${montantDeLAide(d.minimum)} ${textesALire(d.lire)}`;
}

/** CE QU'UN TEXTE FIXE À TOUT UN PERSONNEL, tel que la route le rend : son `libelle` (à qui), puis ses `lignes`. */
function reglesDuPersonnel(p) {
  return `<li class="bulle-niveau">${echapper(p.libelle)}</li>${p.lignes.map((d) => `<li>${ligneDeLAide(d)}</li>`).join("")}`;
}

/** L'AIDE D'UNE ANNEXE, telle que la route la rend : ses deux lignes (`tete` et son `minimum`, `dit`), et, quand elle
 *  en a, « voir plus » (`voir_plus`), qui déplie sur place chaque ligne de `detail` (ce que l'annexe fixe au métier),
 *  puis ce qu'elle fixe à tout un personnel (`personnel`) ; sans `voir_plus`, ces lignes se lisent d'emblée. */
function aideDeLAnnexe(a) {
  const lignes = (a.detail || []).map((d) => `<li>${ligneDeLAide(d)}</li>`).join("") + (a.personnel || []).map(reglesDuPersonnel).join("");
  const dit = a.dit ? enPhrase(a.dit) : "";
  return `<div class="bulle-annexe"><div class="bulle-tete">${echapper(a.tete)}${montantDeLAide(a.minimum, true)}</div>${a.voir_plus
    ? `<details class="bulle-plus"><summary>${dit} <span class="lien">${echapper(a.voir_plus)}</span></summary><ul>${lignes}</ul></details>`
    : `${dit ? `<div>${dit}</div>` : ""}${lignes ? `<ul>${lignes}</ul>` : ""}`}</div>`;
}

/** D'OÙ VIENT LA RUBRIQUE, dans la bulle : son libellé, `d_ou`, ses `citations`, ses textes à `lire`, tels que la route
 *  `d-ou-vient-la-rubrique` les rend ; tant qu'elle ne les a pas rendus (`a_lire`), son libellé seul, que
 *  `lireLesFondements` remplit quand la bulle s'ouvre. */
function fondementDansLaBulle(f) {
  if (f.a_lire) return `<div class="bulle-fondement" data-fondement="${echapper(f.code)}"><div><b>${echapper(f.libelle)}</b></div></div>`;
  return `<div class="bulle-fondement${f.d_une_autre_convention ? " autre-convention" : ""}"><div><b>${echapper(f.libelle)}</b>${f.d_ou ? ` · ${echapper(f.d_ou)}` : ""}</div>${(f.citations || []).map((x) => `<div>${echapper(x)}</div>`).join("")}<div>${textesALire(f.lire)}</div></div>`;
}

/** CE QUE LA ROUTE `d-ou-vient-la-rubrique` A DIT de chaque rubrique, sous son code : lu à la première bulle ouverte. */
const FONDEMENTS = new Map();

/** Remplit, dans les bulles ouvertes de `bloc`, d'où vient chaque rubrique qu'on n'a pas encore lue. */
function lireLesFondements(bloc) {
  bloc.querySelectorAll(".ligne-bulle:not([hidden]) .bulle-fondement[data-fondement]").forEach(async (el) => {
    const code = el.dataset.fondement;
    if (!FONDEMENTS.has(code)) {
      const r = await api(PORTES.d_ou_vient_la_rubrique, { code });
      FONDEMENTS.set(code, { code, libelle: r.libelle, ...(r.d_ou_elle_vient || {}) });
    }
    if (el.isConnected) el.outerHTML = fondementDansLaBulle(FONDEMENTS.get(code));
  });
}

/** LA BULLE D'UNE LIGNE : d'où vient sa rubrique (`fondement` : son libellé, `d_ou`, ses `citations`, ses textes à
 *  `lire`, tels que la route etat les rend ; en bleu quand la route les dit d'une autre convention,
 *  `d_une_autre_convention`),ce que la ligne dit d'elle-même (`aide` : son `aide`, puis, dessous, sa
 *  `reference`), puis ce que la route dit de sa rubrique
 *  (`convention` : sa `tete` et ce qui `manque`, quand la route les dit ; ce que la convention fixe à tout un personnel,
 *  `convention`, une fois, sous son libellé ; ses `annexes`, et les `autres`, à déplier sous leur `libelle`, avec leur
 *  `tete` et ce qui `manque` quand la route les dit), tels que les routes les
 *  rendent. Elle n'est pas une case : elle n'écrit rien. Fermée, elle est cachée. */
function bulleDeLaLigne(b, ouverte) {
  const c = b.convention;
  const f = b.fondement;
  return `<div class="ligne-bulle"${ouverte ? "" : " hidden"}>
    ${f ? fondementDansLaBulle(f) : ""}
    ${b.aide ? `<div>${enPhrase(b.aide.aide)}</div>${b.aide.reference || b.aide.lire.length ? `<div>${b.aide.reference ? echapper(b.aide.reference) + " " : ""}${textesALire(b.aide.lire)}</div>` : ""}` : ""}
    ${c ? `${c.tete ? `<div><b>${echapper(c.tete)}</b></div>` : ""}
    ${c.manque ? `<div>${enPhrase(c.manque)}</div>` : ""}
    ${c.convention && c.convention.length ? `<ul>${c.convention.map(reglesDuPersonnel).join("")}</ul>` : ""}
    ${c.annexes.map(aideDeLAnnexe).join("")}
    ${c.autres ? `<details class="bulle-autres"><summary>${echapper(c.autres.libelle)}</summary>${c.autres.tete ? `<div><b>${echapper(c.autres.tete)}</b></div>` : ""}${c.autres.manque ? `<div>${enPhrase(c.autres.manque)}</div>` : ""}${c.autres.annexes.map(aideDeLAnnexe).join("")}</details>` : ""}` : ""}
  </div>`;
}

/** Le « ? » d'une ligne ouvre sa bulle, un second clic la ferme ; `ouvertes` garde les rangs des bulles ouvertes, pour
 *  qu'elles le restent quand les lignes se redessinent. */
function brancherLesBulles(bloc, ouvertes) {
  // L'aide d'une colonne du détail : son « ? » l'ouvre sous le détail, un second clic la ferme.
  bloc.querySelectorAll(".aide-i[data-aide-case]").forEach((b) => {
    b.onclick = (ev) => {
      ev.preventDefault();
      const aide = b.closest(".ligne-paie").querySelector(`.aide-case[data-aide="${b.dataset.aideCase}"]`);
      aide.hidden = !aide.hidden;
      b.setAttribute("aria-expanded", String(!aide.hidden));
      if (!aide.hidden && b.dataset.chiffre) chiffrerLAide(b, aide.querySelector(".aide-chiffre"));
    };
  });
  bloc.querySelectorAll(".bulle-i[data-bulle]").forEach((b) => {
    b.onclick = () => {
      const i = +b.dataset.bulle;
      const bulle = b.closest(".ligne-paie").querySelector(".ligne-bulle");
      bulle.hidden = !bulle.hidden;
      b.setAttribute("aria-expanded", String(!bulle.hidden));
      // Ouverte, la bulle dit déjà ce que dit le survol.
      b.title = bulle.hidden ? b.dataset.titre : "";
      if (bulle.hidden) ouvertes.delete(i); else ouvertes.add(i);
      lireLesFondements(bulle.parentElement);
    };
  });
  lireLesFondements(bloc);
}

/** Les lignes que montrent les rangées de `bloc`, telles que la route les lit : ce que chaque case dit, par-dessus la
 *  ligne telle qu'elle était écrite (une clé qui ne se dessine pas garde sa valeur). Les jours d'une colonne partent tous
 *  dans sa première clé, les autres vides : la route les range par mois (`ligne::ranger`). Une ligne dont on vient de
 *  changer la rubrique garde les clés que la nouvelle dit aussi. Un jour qui a sa rangée sous la ligne (le détail inscrit
 *  au contrat) dit ce que ses cases disent (sa quantité, son lieu, son détail : `{jour, quantite, lieu, detail}`), un jour
 *  qui n'en dit rien est nu ; une case du jour que la route dit de la ligne (le lieu du premier jour) écrit la ligne. La
 *  route tient ensemble la quantité de la ligne et celle de ses jours (`LignePaie::jours_tenus`). */
function lireLesLignes(bloc) {
  return [...bloc.querySelectorAll(".ligne-paie[data-ligne]")].map((rangee) => {
    const lu = JSON.parse(rangee.dataset.valeur);
    rangee.querySelectorAll("[data-case][data-cle]").forEach((x) => {
      const v = lireLaCase(x);
      if (v === undefined) return;
      const [premiere, ...autres] = (x.dataset.cles || x.dataset.cle).split(" ");
      lu[premiere] = v;
      autres.forEach((k) => { lu[k] = []; });
    });
    const r = rubriqueDe(lu.rubrique);
    if (r) {
      r.cles.filter((c) => c.forme === "jours" && Array.isArray(lu[c.cle])).forEach((c) => {
        lu[c.cle] = lu[c.cle].map((d) => {
          const iso = jourDe(d);
          const cases = rangee.querySelectorAll(`[data-jour="${iso}"][data-jour-cle]`);
          const cochees = rangee.querySelectorAll(`[data-jour="${iso}"][data-jour-case]`);
          if (!cases.length && !cochees.length) return d;
          const jour = typeof d === "object" ? { ...d } : { jour: iso };
          cases.forEach((x) => {
            const v = lireLaCase(x);
            if (v == null) delete jour[x.dataset.jourCle]; else jour[x.dataset.jourCle] = v;
          });
          // Les cases que le jour coche s'écrivent par leur code sous la clé que la route leur donne ; aucune cochée, elle ne
          // s'écrit pas.
          if (cochees.length) {
            const cle = cochees[0].dataset.jourCoche;
            // Lue par sa forme (`oui_non`) : un jour que le moteur coche de base (`prerempli`) ne s'écrit pas.
            const codes = [...cochees].filter((x) => lireLaCase(x) === true).map((x) => x.dataset.jourCase);
            if (codes.length) jour[cle] = codes; else delete jour[cle];
          }
          return Object.keys(jour).length > 1 ? jour : iso;
        });
      });
    }
    if (!r) return lu;
    const donnee = ligneDonnee(lu, r);
    // La quantité de la ligne ne part que si l'on a touché à sa case (le seul confort de la saisie : quelle case a
    // bougé) ; sinon la route prend la somme des jours (`LignePaie::jours_tenus`), et la quantité changée d'un jour compte.
    const q = rangee.querySelector('[data-case][data-cle="quantite"]');
    const desJours = q ? q.value === q.defaultValue && rangee.querySelector('[data-jour-cle="quantite"]') : rangee.querySelector("[data-comptee]");
    if (desJours) delete donnee.quantite;
    return donnee;
  });
}

/* ------------------------------------------------ une case qu'une route décrit */

/** UNE CASE QU'UNE ROUTE DÉCRIT, et la seule façon d'en dessiner une (la carte d'un engagement, une fiche, la boîte d'un
 *  geste, les champs d'une route) : `c.cle`, `c.libelle`, `c.forme`, `c.aide` (la bulle au survol), `c.valeur`,
 *  `c.prerempli` (ce que le moteur prend pour elle vide), `c.choix`, `c.parties` (`caseDeForme`), `c.temps` (la valeur
 *  d'avant et celle à venir, en mots), `c.fermee` (fermée pour l'instant, et pourquoi). Sous la case : ce que la valeur choisie dit d'elle-même (`dit` d'un choix : un
 *  motif de rupture), puis ses temps ; sa faute se pose à part (`fautesDesCases`), à chaque réponse. */
function caseDeRoute(c) {
  // Ce qui est choisi, dans ses choix ; ceux d'une liste longue une fois lue (`LISTES_LUES`), avant elle ce que la case en dit.
  const offerts = estUneListeLongue(c.choix) ? LISTES_LUES.get(JSON.stringify(c.choix.liste)) : c.choix;
  const dUneListe = estUneListeLongue(c.choix) ? (offerts || [c.choix.choisi]).filter(Boolean) : offerts;
  const choisi = Array.isArray(dUneListe) ? dUneListe.find((o) => o.code !== "" && o.code === String(c.valeur)) : null;
  const temps = c.temps ? [c.temps.avant, c.temps.a_venir].filter(Boolean).map((l) => `<small class="case-dit">${
    echapper(l.valeur)} · ${echapper(l.dit)}</small>`).join("") : "";
  const forme = c.forme;
  // Une case faite de plusieurs contrôles n'est pas un <label> : un clic n'y vise pas le premier.
  const balise = c.voir || ["parties", "rangees", "html", "plusieurs_choix", "plusieurs_choix_rendus", "captures"].includes(forme) ? "div" : "label";
  // UNE CASE FERMÉE POUR L'INSTANT (`fermee` : pourquoi) se montre grisée, ne se coche pas, et dit pourquoi sous elle.
  const bulle = c.aide;
  const dessin = caseDeForme(forme, c.valeur, { cle: c.cle, choix: c.choix, prerempli: c.prerempli, exemple: c.exemple, parties: c.parties, ajouter: c.ajouter, temps: c.temps, admis: c.admis, obligatoire: c.obligatoire, captures: c.captures, a_inserer: c.a_inserer });
  return `<${balise} class="case${c.largeur === "pleine" ? " pleine" : ""}${c.fermee ? " fermee" : ""}" data-cle="${echapper(c.cle)}"${bulle ? ` title="${echapper(bulle)}"` : ""}><span class="case-libelle"${c.i ? ` data-le-i="${echapper(JSON.stringify(c.i))}"` : ""}>${echapper(c.libelle)}${
    infoDeLaCase(c.i, choisi && choisi.dit)}</span>
    ${c.fermee ? dessin.replace("data-case", "data-case disabled") : dessin}${c.fermee ? `<small class="case-dit">${echapper(c.fermee)}</small>` : ""}${temps}<span class="case-dits" data-dits>${ditsDe(c)}</span>${
    c.geste ? unBouton(c.geste, 'data-geste="0"', "case-renvoi") : ""}${
    c.renvoi ? `<button type="button" class="lien case-renvoi" data-renvoi="${echapper(JSON.stringify(c.renvoi))}">${echapper(c.renvoi.libelle)}</button>` : ""}${
    c.voir ? `<button type="button" class="lien case-renvoi" data-voir="${echapper(JSON.stringify(c.voir))}">${echapper(c.voir.libelle)}</button><div data-voir-rendu></div>` : ""}</${balise}>`;
}

/* CE QU'UNE CASE FAIT LIRE AVEC LES CASES DE SON ÉCRAN (`voir` : sa route, sa charge, son libellé) : la route, appelée
 * avec sa charge et ce que les cases de l'écran disent, pose son écran sous la case ; un second clic le referme. Un refus
 * se dit là, et sur la case qu'il nomme. */
document.addEventListener("click", async (e) => {
  const b = e.target instanceof Element && e.target.closest("[data-voir]");
  if (!b) return;
  e.preventDefault();
  const zone = b.parentElement.querySelector(":scope > [data-voir-rendu]");
  if (zone.innerHTML) { zone.innerHTML = ""; return; }
  const voir = JSON.parse(b.dataset.voir);
  const bloc = b.closest("[data-ecran-cases]") || b.closest(".case");
  try {
    poserLEcranRendu(zone, await api(voir.route, { ...voir.charge, ...lireLesCases(bloc) }), null);
  } catch (x) {
    zone.innerHTML = `<div class="encart erreur">${htmlDuRefus(x)}</div>`;
    marquerLaCaseRefusee(bloc, x);
  }
});

/** LE « i » D'UNE CASE : ce que dit son choix (`dit` d'un choix), et où lire le reste (`i` : la route et sa charge) ; jamais
 *  sous la case, qui décalerait les cases de sa rangée ; il suit le choix quand il change. */
const infoDeLaCase = (i, dit) => (i || dit ? ` ${infoDuChamp(dit, i)}` : "");
document.addEventListener("change", (ev) => {
  const x = ev.target;
  if (!(x instanceof HTMLSelectElement)) return;
  const lib = x.closest(".case") && x.closest(".case").querySelector(":scope > .case-libelle");
  if (!lib) return;
  const o = x.selectedOptions[0];
  const avant = lib.querySelector(":scope > .info-du-champ");
  if (avant) avant.remove();
  lib.insertAdjacentHTML("beforeend", infoDeLaCase(lib.dataset.leI && JSON.parse(lib.dataset.leI), o && o.dataset.dit));
});

/** Ce que le moteur dit sous une case (`dit`), une ligne chacune ; au bout de la dernière, en liens, les pages qu'elle fait
 *  lire (`lire`) et les documents qui montrent ses choix (`exemple` : le bulletin de chaque modèle). */
function ditsDe(c) {
  const exemples = (Array.isArray(c.choix) ? c.choix : []).filter((x) => x.exemple).map((x) => `<a class="lien" href="${
    echapper(adresseDuDocument(x.exemple))}" data-pdf="${echapper(x.exemple.libelle)}" target="_blank" rel="noopener">${echapper(x.exemple.libelle)}</a>`);
  const liens = [c.lire ? textesALire(c.lire) : "", exemples.join(" · ")].filter(Boolean).join(" ");
  const lignes = (c.dit || []).map(enPhrase);
  if (liens) lignes.push([lignes.pop(), liens].filter(Boolean).join(" "));
  return lignes.map((l) => `<small class="case-dit">${l}</small>`).join("");
}

/** Une case d'une chose qui existe (une fiche, la boîte qui modifie) : un oui-non y montre comme un pré-rempli sa valeur
 *  d'avant la saisie (`depart`, par défaut celle qu'elle montre) : le changer l'écrit, y revenir n'écrit rien
 *  (`CASES.oui_non`, `lireLesCases`). */
const modifiable = (c, depart = c.valeur) => (c.forme === "oui_non" && depart != null
  ? { ...c, valeur: c.valeur === depart ? null : c.valeur, prerempli: depart } : c);

/** Les cases en grille, comme sur la carte (`.e-cases` ; `classe` : celle d'une fiche, deux par ligne) : celles de base,
 *  puis celles que la route place sous « Avancé », repliées, ouvertes d'elles-mêmes quand `ouvert` ; sous elles, dans
 *  le même tiroir, ce qui y va encore (`aussi` : la place des gestes de l'« Avancé » d'une fiche, #986). */
function grilleDesCases(base, avancees, ouvert, classe = "", aussi = "") {
  return `<div class="e-cases ${classe}">${base}</div>${avancees || aussi ? `<details class="e-avance"${ouvert ? " open" : ""}><summary>${echapper(motDe("avance"))}</summary>
    ${avancees ? `<div class="e-cases ${classe}">${avancees}</div>` : ""}${aussi}</details>` : ""}`;
}

/** CE QUE LES CASES DE `bloc` DISENT, sous la clé de chacune (une case vidée : `null`). Comme sur la carte, une case qui
 *  ne dit rien de plus que ce qu'elle montrait ne se nomme pas, et la route garde sa valeur : un oui-non qu'on n'a pas
 *  changé (`modifiable`), une valeur composée qui ne se saisit pas. */
function lireLesCases(bloc) {
  return Object.fromEntries(lesCasesLues(bloc));
}

/** Chaque case de `bloc` qui dit quelque chose, dans l'ordre de l'écran : `[clé, valeur]`, une paire par case, même
 *  quand deux cases ont la même clé (« Pour démarrer » en pose une par fiche). */
function lesCasesLues(bloc) {
  return [...bloc.querySelectorAll(".case[data-cle]")].flatMap((c) => {
    const x = c.querySelector(":scope > [data-case]");
    const v = lireLaCase(x);
    if (v === undefined || (v === null && x.dataset.prerempli != null)) return [];
    return [[c.dataset.cle, v]];
  });
}

/** LES FAUTES DES CASES de `cible`, telles que la route les rend (`anomalie` de chaque case de `cases`) : la case marquée,
 *  le message dessous ; une case sans faute n'en dit rien. Un tiroir « Avancé » qui tient une erreur s'ouvre de lui-même. */
function fautesDesCases(cible, cases) {
  cases.forEach((c) => {
    const bloc = cible.querySelector(`.case[data-cle="${CSS.escape(c.cle)}"]`);
    if (!bloc) return;
    const a = c.anomalie;
    const x = bloc.querySelector(":scope > [data-case]");
    x.classList.toggle("faute", !!a && a.gravite === "erreur");
    x.classList.toggle("suspect", !!a && a.gravite === "avertissement");
    const avant = bloc.querySelector(":scope > .anomalie");
    if (avant) avant.remove();
    if (a) bloc.insertAdjacentHTML("beforeend", `<small class="anomalie ${echapper(a.gravite)}">${enPhrase(a.message)}${a.lire ? ` ${textesALire(a.lire)}` : ""}</small>`);
    const tiroir = a && a.gravite === "erreur" ? bloc.closest("details") : null;
    if (tiroir) tiroir.open = true;
  });
}

/** LA CASE QU'UN REFUS NOMME (`a_part.cle` : la case de la charge, `detail` : pourquoi, `socle::forme::refus_a_la_case`),
 *  quand elle est dans `bloc` : marquée comme une case qui manque, la raison dessous, et le curseur y va. La page ne
 *  vérifie rien : elle montre la case que le moteur a nommée. */
function marquerLaCaseRefusee(bloc, e) {
  const a = refusDe(e).a_part;
  if (!a || !a.cle || !a.detail) return;
  const cle = a.cle.split(/[.[]/)[0];
  fautesDesCases(bloc, [{ cle, anomalie: { gravite: "erreur", message: a.detail } }]);
  const x = bloc.querySelector(`.case[data-cle="${CSS.escape(cle)}"] [data-case]`);
  if (x && x.focus) x.focus();
}

/* ------------------------------------------------ les champs d'une fiche de route */

/** Ce que les cases `cases` disent, dans `bloc`, sous leur clé : une case vide ne part pas, sauf celle que la route dit
 *  s'effacer quand on la vide (`se_vide`), qui part `null`. */
function lireLesDites(bloc, cases) {
  const lu = lireLesCases(bloc);
  const vide = (v) => v == null || (Array.isArray(v) && !v.length);
  return Object.fromEntries(cases.filter((c) => c.se_vide || !vide(lu[c.cle])).map((c) => [c.cle, vide(lu[c.cle]) ? null : lu[c.cle]]));
}

/** LES CASES QUE LA ROUTE EXIGE ET QUE `charge` NE DIT PAS (`obligatoire` de chaque case) : chacune marquée dans
 *  `bloc`, son tiroir « Avancé » ouvert ; les autres, démarquées. Vrai s'il en manque : la charge ne part pas. */
function marquerLesManquantes(bloc, cases, charge) {
  const manque = (c) => c.obligatoire && charge[c.cle] == null;
  fautesDesCases(bloc, cases.map((c) => ({ cle: c.cle, anomalie: manque(c) ? { gravite: "erreur", message: motDe("a_remplir") } : null })));
  return cases.some(manque);
}

/** LES FICHES DES ROUTES `noms`, lues de la route `routes` pour celles dont la page n'a que le plan (`plan-des-routes`) :
 *  la page ne les lit qu'à l'arrivée d'un geste qui les appelle. */
async function lireLesFiches(noms) {
  const manquent = [...new Set(noms)].filter((n) => CATALOGUE[n] && !CATALOGUE[n].charge);
  if (!manquent.length) return;
  const r = await api(PORTES.routes, { noms: manquent });
  r.routes.forEach((f) => { CATALOGUE[f.nom] = f; });
}

/** Les routes des gestes qu'une réponse porte (un geste : sa `route` et ses `cases` ; son `apercu`). */
function routesDesGestes(v, noms) {
  if (Array.isArray(v)) { v.forEach((x) => routesDesGestes(x, noms)); return noms; }
  if (!v || typeof v !== "object") return noms;
  if (typeof v.route === "string" && Array.isArray(v.cases)) {
    noms.push(v.route);
    if (typeof v.apercu === "string") noms.push(v.apercu);
  }
  Object.values(v).forEach((x) => routesDesGestes(x, noms));
  return noms;
}

/* ------------------------------------------------ les gestes qu'une route rend */

/** LA FORME DU BOUTON D'UN GESTE, depuis ce que la route en dit, et rien d'autre : le geste principal de son écran (son
 *  `page_rang`) est un bouton principal, un geste second un lien, un geste « secondaire » un bouton secondaire ; celui qui
 *  exige le mot de passe (`demande`) est un envoi (une fictive le dit simulé). */
function classeDuGeste(g) {
  const forme = { principal: "primaire", second: "lien", secondaire: "secondaire" }[g.page_rang];
  return `${forme}${g.demande ? " envoi" : ""}`;
}

/** UN BOUTON QU'UNE ROUTE REND, la seule façon d'en dessiner un (un geste, une étape, ce qu'un écran ouvre à côté, ce
 *  qu'un refus propose) : son libellé, sa forme (`classeDuGeste`) et ce qu'il dit au survol (`titre`). `attributs` : ce
 *  par quoi la page le retrouve pour le brancher ; `classe` : sa place, s'il en a une à elle. */
const unBouton = (b, attributs = "", classe = "") => `<button type="button" class="${classeDuGeste(b)}${classe ? ` ${classe}` : ""}"${
  attributs ? ` ${attributs}` : ""}${b.titre ? ` title="${echapper(b.titre)}"` : ""}>${echapper(b.libelle)}</button>`;

/** Les boutons des gestes, chacun son libellé et sa forme (`classeDuGeste`) ; `garde` : ceux-là seulement (chacun garde
 *  son rang dans `gestes`). */
// Un geste qui se dessine en sa case (`en_case` : une coche, une liste) n'est pas un bouton : `casesDesGestes` le dessine.
function boutonsDesGestes(gestes, garde = () => true) {
  return gestes.map((g, k) => (garde(g) && !g.en_case ? boutonDuGeste(g, k) : "")).join("");
}
/** L'icône d'un geste (`icone`), du même trait que les signes de l'Historique. */
const ICONES = {
  menu: '<svg class="signe" viewBox="0 0 24 24" aria-hidden="true"><path d="M3.5 4.5h17v15h-17zM9.5 4.5v15"/></svg>',
  archiver: '<svg class="signe" viewBox="0 0 24 24" aria-hidden="true"><path d="M3 4.5h18v4H3zM4.5 8.5v11h15v-11M9.5 12.5h5"/></svg>',
  desarchiver: '<svg class="signe" viewBox="0 0 24 24" aria-hidden="true"><path d="M3 4.5h18v4H3zM4.5 8.5v11h15v-11M12 17v-5.5M9.5 14 12 11.5 14.5 14"/></svg>',
};
const boutonDuGeste = (g, k) => g.lacher ? zoneDeDepot(g, k) : g.icone ? `<button class="geste-icone" data-icone="${g.icone}" data-geste="${k}" data-route="${echapper(g.route)}" title="${echapper(g.libelle)}" aria-label="${echapper(g.libelle)}">${ICONES[g.icone]}</button>` : unBouton(g, `data-geste="${k}" data-route="${echapper(g.route)}"`);

/** LA ZONE OÙ L'ON DÉPOSE DES FICHIERS (`lacher`), la même que sur puppetpaie.fr : on clique dedans pour les choisir. */
const zoneDeDepot = (g, k) => `<button class="depot" data-geste="${k}" data-route="${echapper(g.route)}"><strong>${echapper(g.libelle)}</strong>${
  g.phrases.map((p) => `<span>${enPhrase(p)}</span>`).join("")}</button>`;

/** Une liste qui fait son geste est la ligne d'une fiche. */
const EN_LIGNES = { lignes: true };
/** LES GESTES QUI SE DESSINENT EN LEUR CASE (`en_case`) : une case à cocher (`coche` : cochée ou non), leur libellé à
 *  côté, ou la liste de leur seule case (`liste`), dessinée comme dans sa boîte. Un clic sur la coche, un choix dans la
 *  liste fait le geste (`brancherLesGestes`), et c'est sa réponse qui dit ce que la case dit ensuite. */
function casesDesGestes(gestes) {
  return gestes.map((g, k) => (!g.en_case ? "" : caseDuGeste(g, k))).join("");
}
// La couleur qu.on choisit (`couleur`) : son libellé, un lien, ouvre le choix de la couleur ; sa case montre celle d.avant.
const caseDuGeste = (g, k) => (g.en_case === "couleur" ? `<label class="lien geste-couleur">${echapper(g.libelle)}<input type="color" data-geste-couleur="${k}" ${g.cases[0].valeur ? ` value="${echapper(g.cases[0].valeur)}"` : ""}></label>`
  : g.en_case === "liste" ? `<div class="geste-en-liste" data-geste-liste="${k}">${casesDuGeste(g, EN_LIGNES)}</div>`
  : g.en_case === "recherche" ? `<div data-geste-recherche="${k}">${casesDuGeste({ ...g, cases: [{ ...g.cases[0], prerempli: g.libelle }] })}</div>`
  : coche(`<input type="checkbox" data-geste="${k}"${g.en_case.coche ? " checked" : ""}>`, echapper(g.libelle), { classe: "espace-haut" }));

/** LES GESTES DE L'ÉCRAN ENTIER, dans l'ordre où la route les rend, boutons et cases ensemble (choisir l'état avant de
 *  l'exporter) ; ceux dont la route est avancée, sous « Avancé », sauf dans un écran où l'on est arrivé par lui. Un écran
 *  posé dans le tiroir « Avancé » d'une chose (`dansUnTiroir` : les gestes de l'« Avancé » d'une fiche) n'en ouvre pas un
 *  second : tous ses gestes s'y dessinent comme sous « Avancé ». */
function gestesDansLOrdre(gestes, dansLAvance, garder = () => true, dansUnTiroir = false) {
  if (dansUnTiroir) return gestesEnTiroir(gestes, (g) => garder(g) && !g.en_case) + gestes.map((g, k) => (garder(g) && g.en_case ? caseDuGeste(g, k) : "")).join("");
  const range = (g) => garder(g) && !dansLAvance && !g.en_case && gesteAvance(g);
  return gestes.map((g, k) => (!garder(g) ? "" : g.en_case ? caseDuGeste(g, k) : range(g) ? "" : boutonDuGeste(g, k))).join("")
    + gestesSousLAvance(gestes, range);
}

/** LES GESTES RANGÉS SOUS « AVANCÉ » (#982), repliés sous leur « Avancé » (`gestesEnTiroir`). Rien si aucun geste n'y va. */
function gestesSousLAvance(gestes, range) {
  if (!gestes.some(range)) return "";
  return `<details class="ligne-avance"><summary>${echapper(motDe("avance"))}</summary>${gestesEnTiroir(gestes, range)}</details>`;
}

/** LES GESTES D'UN « AVANCÉ » : chacun la pièce de la charte du bouton secondaire, à part des autres, avec son « i » qui
 *  dit ce qu'il fait, la phrase de la fiche de sa route (`geste`, lue avec la réponse qui le porte, `routesDesGestes`). */
function gestesEnTiroir(gestes, range) {
  const un = (g, k) => `<span class="colonne">${unBouton({ ...g, page_rang: "secondaire" }, `data-geste="${k}" data-route="${echapper(g.route)}"`)}${infoDuChamp(CATALOGUE[g.route].geste)}</span>`;
  return `<div class="actions">${gestes.map((g, k) => (range(g) && !g.en_case ? un(g, k) : "")).join("")}</div>`;
}

/** Un geste dont la route est avancée (sa fiche : `avance`) se range sous « Avancé ». */
/* « Ouvrir le dossier » n'a de sens que si la page tourne sur le poste, servie par sa fenêtre (Tauri, `cadre.js`) : c'est
   elle qui ouvre l'explorateur (`ouvrir`, `interface/poste.rs`). Sans elle, le bouton n'apparaît pas. Ici, que
   l'accueil lit aussi. */
const fenetreDuPoste = () => !!window.fenetrePuppetPaie;

const gesteAvance = (g) => !!CATALOGUE[g.route].avance;

/** Les boutons des gestes, ceux dont la route est avancée rangés sous « Avancé » ; tous à la suite dans un écran où l'on
 *  est déjà arrivé par « Avancé » (`dansLAvance`) : on n'y cache rien une seconde fois. */
function boutonsRanges(gestes, dansLAvance = false) {
  if (dansLAvance) return boutonsDesGestes(gestes);
  return `${boutonsDesGestes(gestes, (x) => !gesteAvance(x))}${gestesSousLAvance(gestes, gesteAvance)}`;
}

/** Les choix d'une case du geste, ceux d'une liste longue une fois lue (`LISTES_LUES`) ; aucun, une liste vide. */
const choixDeLaCase = (c) => (estUneListeLongue(c.choix) ? LISTES_LUES.get(JSON.stringify(c.choix.liste)) : c.choix) || [];

/** Les clés des cases du geste dont un choix ouvre d'autres cases (`ouvre` d'un choix) ; une liste longue peut en
 *  ouvrir, ce que ses choix disent quand on la lit. */
const clesQuiOuvrent = (g) => g.cases.filter((c) => estUneListeLongue(c.choix) || choixDeLaCase(c).some((x) => x.ouvre)).map((c) => c.cle);

/** LES CASES DU GESTE QUI SONT OUVERTES, telles qu'elles sont remplies : une case
 *  qu'aucun choix n'ouvre est toujours là ; une case que des choix ouvrent (`ouvre`) n'est là que quand chaque case dont
 *  des choix l'ouvrent a choisi l'un d'eux. */
function casesOuvertes(g) {
  const choisis = g.cases.map((c) => choixDeLaCase(c).find((x) => x.code !== "" && c.valeur != null && x.code === String(c.valeur))).filter(Boolean);
  return g.cases.filter((c) => g.cases.every((d) => {
    const ouvrent = choixDeLaCase(d).filter((x) => (x.ouvre || []).includes(c.cle));
    return !ouvrent.length || choisis.some((x) => ouvrent.includes(x));
  }));
}

/** Le même geste, ses cases remplies de ce que `dites` en dit (sous leur clé) ; une case qu'il ne dit pas garde la sienne. */
const rempli = (g, dites) => ({ ...g, cases: g.cases.map((c) => (c.cle in dites ? { ...c, valeur: dites[c.cle] } : c)) });

/** Les gestes dont un choix ouvre des cases, sous le numéro de leur bloc (`data-ouvre-geste`), pour le redessiner. */
const GESTES_QUI_OUVRENT = new Map();
let NUMERO_DES_GESTES = 0;

/** Le dessin des cases ouvertes du geste `g` (`casesOuvertes`), chacune entière telle que la route la rend (`caseDeRoute`) ;
 *  `o.modifie` : la boîte modifie une chose qui existe (`modifiable`) ; `o.lignes` : chaque case est la ligne d'une fiche ;
 *  sans lui, elles se suivent (la recherche d'un écran). */
const dessinDesCases = (g, o) => (!g.cases.length ? "" : grilleDesCases(casesOuvertes(g).map((c) => caseDeRoute(o.modifie ? modifiable(c) : c)).join(""), "", false, o.lignes ? "fiche-cases" : ""));

/** Ce que la boîte d'un geste dit (`phrases`), puis ses cases ouvertes (`dessinDesCases`). Quand un choix du geste ouvre des cases, elles sont dans un bloc qui se redessine quand ce choix
 *  change (`data-ouvre-geste`). */
function casesDuGeste(g, o = {}) {
  const phrases = g.phrases.map((p) => `<p class="note">${enPhrase(p)}</p>`).join("") + (g.avis || []).map((a) => `<p class="note">${avisAvecLien(a)}</p>`).join("");
  const cases = dessinDesCases(g, o);
  if (!clesQuiOuvrent(g).length) return `${phrases}
    ${cases}`;
  // Les blocs d'une boîte fermée ne sont plus dans la page : leur geste s'oublie.
  GESTES_QUI_OUVRENT.forEach((_, k) => { if (!document.querySelector(`[data-ouvre-geste="${k}"]`)) GESTES_QUI_OUVRENT.delete(k); });
  const n = String(++NUMERO_DES_GESTES);
  GESTES_QUI_OUVRENT.set(n, { g, o, tape: {} });
  return `${phrases}
    <div data-ouvre-geste="${n}">${cases}</div>`;
}

// Un choix qui ouvre des cases change : son bloc se redessine avec les cases que le choix fait ouvre, chaque case
// gardant ce qu'on y a tapé, même fermée puis rouverte (`tape`) ; une case fermée n'est pas dans la page, et ne part
// donc pas dans la charge. Une case fichier ne se redessine pas avec son fichier : elle reste telle quelle, choisie.
document.addEventListener("change", (ev) => {
  const bloc = ev.target.closest && ev.target.closest("[data-ouvre-geste]");
  const geste = bloc && GESTES_QUI_OUVRENT.get(bloc.dataset.ouvreGeste);
  const c = geste && ev.target.closest(".case[data-cle]");
  if (!c || !clesQuiOuvrent(geste.g).includes(c.dataset.cle)) return;
  geste.tape = { ...geste.tape, ...lireLesCases(bloc) };
  const fichiers = [...bloc.querySelectorAll(".case[data-cle]")].filter((x) => x.querySelector(':scope > input[type="file"][data-case]'));
  bloc.innerHTML = dessinDesCases(rempli(geste.g, geste.tape), geste.o);
  fichiers.forEach((x) => {
    const neuve = bloc.querySelector(`.case[data-cle="${CSS.escape(x.dataset.cle)}"]`);
    if (neuve) neuve.replaceWith(x);
  });
  brancherLesCases(bloc);
});

/** L'APERÇU D'UN GESTE (`apercu` : la lecture que la route nomme avec lui) : à chaque case changée de `bloc` (un
 *  fichier, une fois lu), la lecture reçoit la charge en cours, celle que le geste enverrait, et ce qu'elle rend se
 *  pose dans `cible`, sous les cases : ses phrases, puis l'image qu'elle montre (`media`, `image` en base64), qui
 *  s'ouvre en grand d'un clic ; un refus s'y dit. Tant qu'une case que la lecture exige (sa fiche) est vide, rien ne se
 *  montre ; seule la dernière réponse se pose. */
function montrerLApercu(bloc, g, cible) {
  let numero = 0;
  const montrer = async () => {
    const n = ++numero;
    // Aucune case lue : rien ne s'appelle.
    const charge = chargeDuGeste(bloc, g);
    if (!charge || CATALOGUE[g.apercu].charge.some((c) => c.obligatoire && charge[c.nom] == null)) { cible.innerHTML = ""; return; }
    let r;
    try { r = await api(g.apercu, charge); } catch (e) {
      if (n === numero) cible.innerHTML = `<div class="encart erreur">${htmlDuRefus(e)}</div>`;
      return;
    }
    if (n !== numero) return;
    cible.innerHTML = `${phrasesDe(r).map((p) => `<p class="note">${enPhrase(p)}</p>`).join("")}${r.image && r.media
      ? `<img src="data:${echapper(r.media)};base64,${echapper(r.image)}" alt="">` : ""}`;
    const img = cible.querySelector("img");
    if (img) img.onclick = () => montrerEnGrand(img.src, img.alt);
  };
  // Après le changement entier : le bloc des cases qu'un choix ouvre se redessine d'abord (plus haut, sur `document`).
  const ensuite = () => setTimeout(montrer);
  bloc.addEventListener("change", ensuite);
  bloc.addEventListener("case-lue", ensuite);
  montrer();
}

/** Ce que les cases du geste disent, dans `bloc`, ajouté à sa charge ; `null` si aucune ne dit rien. */
function chargeDuGeste(bloc, g) {
  const lu = lireLesDites(bloc, g.cases);
  return Object.keys(lu).length ? { ...g.charge, ...lu } : null;
}

/** Branche les boutons des gestes de `cible` : un geste qui n'a ni case ni phrase part avec sa charge ; un autre ouvre sa
 *  boîte (sans case, elle dit ses phrases et part par le bouton du geste : une confirmation). Un geste qui exige le mot
 *  de passe du logiciel (`demande`, rendue par la route) le fait taper dans la boîte du mot de passe avant de partir ; il
 *  part dans la charge, et la page ne le garde pas.
 *  `entete` : ce que la boîte dit de quoi il s'agit (`titre`, à la suite du libellé ; `dit`, dessous) ; `modifie` : la boîte modifie une
 *  chose qui existe (`dessinDesCases`) ; `quitter` : le bloc dont les écrans retenus se quittent avant le geste, qui
 *  les redessinera (`quitterLEcran` : enregistrer, jeter ou rester). `apres` : après la réponse. */
function brancherLesGestes(cible, gestes, entete, apres) {
  cible.querySelectorAll("[data-geste]").forEach((b) => {
    const g = gestes[+b.dataset.geste];
    b.onclick = async () => {
      // Une case à cocher ne change pas d'un clic : elle dit ce que la réponse du geste dira.
      if (g.en_case) b.checked = g.en_case.coche;
      if (entete.quitter && !(await quitterLEcran(entete.quitter))) return;
      await faireLeGeste(g, entete, apres, b);
    };
  });
  // Une liste qui fait son geste : le choix part dans la charge, sans boîte ; quitter des cases non enregistrées se
  // demande d'abord, et rester remet la liste sur ce qu'elle disait.
  cible.querySelectorAll("[data-geste-liste]").forEach((d) => {
    const g = gestes[+d.dataset.gesteListe];
    const avant = lireLesCases(d);
    d.addEventListener("change", async () => {
      const charge = chargeDuGeste(d, g) || g.charge;
      if (entete.quitter && !(await quitterLEcran(entete.quitter))) { d.innerHTML = casesDuGeste(rempli(g, avant), EN_LIGNES); return; }
      await faireLeGeste({ ...g, cases: [], phrases: [], charge }, entete, apres, null);
    });
  });
  // LA COULEUR QU'ON CHOISIT (`couleur`) : choisie, elle part dans la charge, sans boîte.
  cible.querySelectorAll("[data-geste-couleur]").forEach((c) => {
    const g = gestes[+c.dataset.gesteCouleur];
    c.addEventListener("change", () => faireLeGeste({ ...g, cases: [], phrases: [], charge: { ...g.charge, [g.cases[0].cle]: c.value } }, entete, apres, null));
  });
  // LA CASE OÙ L'ON CHERCHE (`recherche`) : ce qu'on tape part à sa route un instant après la dernière frappe, sans
  // phrase ; sa réponse est l'écran, qui se pose, et la case garde ce qu'on y a tapé entre-temps, le curseur où il était.
  // Une réponse qu'une recherche plus récente a dépassée ne se pose pas.
  cible.querySelectorAll("[data-geste-recherche]").forEach((d) => {
    const k = d.dataset.gesteRecherche;
    d.querySelector("input").type = "search";
    const g = gestes[+k];
    let attente = null;
    d.addEventListener("input", () => {
      clearTimeout(attente);
      attente = setTimeout(async () => {
        // Le bloc a été reposé entre-temps (une autre lecture de l'écran) : ce qu'on y avait tapé passe au neuf, qui cherche.
        if (!d.isConnected) {
          const neuf = (entete.quitter || document).querySelector(`[data-geste-recherche="${k}"] input`);
          const tape = d.querySelector("input").value;
          if (neuf && neuf.value !== tape) { neuf.value = tape; neuf.dispatchEvent(new Event("input", { bubbles: true })); }
          return;
        }
        const n = ++RECHERCHES_DEMANDEES;
        const envoye = d.querySelector("input").value;
        const charge = chargeDuGeste(d, g) || g.charge;
        let r;
        try { r = await api(g.route, charge); } catch (e) { dire(e, "erreur"); return; }
        const champ = d.querySelector("input");
        if (n !== RECHERCHES_DEMANDEES || !champ || !champ.isConnected) return;
        const tape = champ.value, debut = champ.selectionStart, fin = champ.selectionEnd;
        const avaitLeCurseur = document.activeElement === champ;
        await apres(r, { route: g.route, charge });
        const neuf = (entete.quitter || document).querySelector(`[data-geste-recherche="${k}"] input`);
        if (!neuf) return;
        // Ce qu'on a tapé reste tel quel ; ce qu'on a tapé pendant la réponse part à son tour.
        neuf.value = tape;
        if (tape !== envoye) neuf.dispatchEvent(new Event("input", { bubbles: true }));
        if (avaitLeCurseur) { neuf.focus(); neuf.setSelectionRange(debut, fin); }
      }, 300);
    });
  });
}

/** Le numéro de la dernière recherche partie (`data-geste-recherche`). */
let RECHERCHES_DEMANDEES = 0;

/** LA RÉPONSE D'UN ENVOI PARTI EN FOND (`en_fond`, routes/src/envois_en_fond.rs) : la boîte se ferme, la phrase se
 *  dit, et le bandeau suit l'envoi (`suivreVeille`, js/veille.js : seule une compagnie ouverte en reçoit). Vrai si c'en
 *  est une : ce qui suivrait un envoi attendu (ce qui est parti, l'avis) se dit dans le bandeau. */
function partiEnFond(r) {
  if (!r || !r.en_fond) return false;
  fermerBoite();
  dire(r.phrase);
  // Vu en cours dès sa réponse : s'il est au bout avant que le bandeau le lise, sa place se repeint quand même.
  ENVOIS_VUS_EN_COURS.add(r.en_fond);
  suivreVeille();
  return true;
}

/** LES PIÈCES À LIRE AVANT QU'UN GESTE PARTE (`lire`, routes/src/import.rs, `LectureDesImages`) : le lecteur que la
 *  route nomme se charge (la fenêtre le sert), puis chaque pièce, prise à son adresse, se lit sur cet ordinateur ; la
 *  phrase de la route dit où en est la lecture. Rend les mots reconnus de chaque pièce, sous son nom, tels que la route
 *  les lit ; une pièce ou un lecteur qui ne se charge pas arrête tout, et sa phrase se dit. */
async function lireLesPieces(lire) {
  if (!window.Reconnaissance) {
    await new Promise((ok, ko) => {
      const s = document.createElement("script");
      s.src = lire.lecteur;
      s.onload = ok;
      s.onerror = () => ko(new Error(lire.injoignable));
      document.head.append(s);
    });
  }
  const lues = [];
  for (const [i, p] of lire.pieces.entries()) {
    dire(lire.en_cours.replace("{}", i + 1).replace("{}", lire.pieces.length));
    const reponse = await fetch(p.adresse);
    if (!reponse.ok) throw new Error(await reponse.text());
    // Une pièce qui ne se lit pas dit la phrase de la route, pas celle du lecteur.
    const lu = await window.Reconnaissance.reconnaitre({ octets: await reponse.arrayBuffer() }).catch(() => { throw new Error(lire.pas_lue.replace("{}", p.fichier)); });
    lues.push({ fichier: p.fichier, pages: lu.pages });
  }
  return lues;
}

/** `bouton` : celui du geste, éteint le temps de la réponse quand le geste part sans boîte. `apres` reçoit la réponse.
 *  Un geste dont la route engage (sa fiche : `acte`) est un envoi pour la boîte du mot de passe (`envoi`) ; le bouton de
 *  sa boîte a la forme que lui donne la route (`classeDuGeste`), en bouton principal. */
/** UN GESTE QUI SE CONFIRME (`ConfirmerLeGeste` : un dépôt réel anormal ; un engagement dont un envoi est parti,
 *  qu'on retire ou qu'on modifie) : sa boîte, ce qu'elle dit (`encarts`), la case du jour quand
 *  un terme vaut d'un autre jour, et ses deux réponses. Rend ce qui s'ajoute à la charge du geste pour « oui » (la case
 *  `cle` vraie, ou portant `valeur`, le jour tapé), `null` pour « non ». */
async function confirmerLeGeste(c) {
  const rendre = mettreDeCote();
  const oui = await new Promise((resoudre) => {
    let repondu = false;
    const repondre = (v) => { if (!repondu) { repondu = true; resoudre(v); } };
    const j = c.jour;
    ouvrirBoite(echapper(c.titre), `
      ${encarts(c.encarts || [])}
      ${j ? `<p>${echapper(j.dit)}</p><label>${echapper(j.libelle)} <input data-jour class="jour-du-mois" type="text" inputmode="numeric" value="${echapper(j.propose)}"></label>` : ""}
      ${c.mot_de_passe ? `<label class="champ-boite">${echapper(c.mot_de_passe)}<input data-mdp type="password" autocomplete="current-password"></label>` : ""}
      <div class="actions">
        <button class="secondaire" data-non>${echapper(c.non)}</button>
        <button class="primaire" data-oui>${echapper(c.oui)}</button>
      </div>`, () => repondre(null));
    // « NON » QUI REFAIT LE GESTE (`non_refait` : le message urgent part en ticket normal), la case `cle` fausse ; sinon rien.
    document.querySelector("#boite [data-non]").onclick = () => { repondre(c.non_refait ? { [c.cle]: false } : null); fermerBoite(); };
    document.querySelector("#boite [data-oui]").onclick = () => {
      const x = document.querySelector("#boite [data-jour]");
      // LE MOT DE PASSE QUE « OUI » DEMANDE (`mot_de_passe`) : sans lui, rien ne part, la case le redemande.
      const m = document.querySelector("#boite [data-mdp]");
      if (m && !m.value) { m.focus(); return; }
      repondre({ [c.cle]: c.valeur || true, ...(j ? { [j.cle]: x && x.value.trim() ? x.value.trim() : null } : {}), ...(m ? { motdepasse: m.value } : {}) });
      fermerBoite();
    };
    // Entrée dans la case du mot de passe vaut « oui », comme dans la boîte du mot de passe.
    const mdp = document.querySelector("#boite [data-mdp]");
    if (mdp) { mdp.focus(); mdp.onkeydown = (ev) => { if (ev.key === "Enter") document.querySelector("#boite [data-oui]").click(); }; }
  });
  if (rendre) rendre();
  return oui;
}

async function faireLeGeste(g, entete, apres, bouton) {
  // UN GESTE DONT LA ROUTE S'OUVRE EN BOÎTE (sa fiche : `affichage` boîte ; « Voir la DSN ») :
  // sans case à saisir, il ouvre l'écran qu'elle rend, par-dessus, avec le même dessinateur.
  if (CATALOGUE[g.route].affichage === "boite" && !g.cases.length) return ouvrirLEcranEnBoite({ route: g.route, charge: g.charge }, { apres });
  if (g.cases_de_fiche && g.cases_de_fiche.length) return corrigerLaFiche(g, entete, apres);
  if (g.lacher) return prendreLesFichiers(g, entete, apres, bouton);
  // UN DOSSIER À CHOISIR (une case de forme `dossier`, et la question que la route rend, `g.dossier`) : quand la fenêtre a
  // le sélecteur de dossier du système (`choisir_dossier`), il s'ouvre d'abord ; annulé, rien ne s'ouvre ; choisi, la
  // boîte le confirme par la question de la route, et la case part remplie. Sans sélecteur, la case se tape.
  const caseDossier = g.dossier && g.cases.find((c) => c.forme === "dossier");
  const selecteur = window.pywebview && window.pywebview.api && window.pywebview.api.choisir_dossier;
  let question = "";
  if (caseDossier && selecteur) {
    const choisi = await selecteur(caseDossier.valeur || "");
    if (!choisi.ok) { dire(choisi.refus, "erreur"); return; }
    if (!choisi.chemin) return;
    question = g.dossier.replace("{}", choisi.chemin);
    g = { ...g, cases: g.cases.filter((c) => c !== caseDossier), charge: { ...g.charge, [caseDossier.cle]: choisi.chemin } };
  }
  // Le bouton de la boîte qui fait partir le geste : celui que la route dit (`bouton`), sinon son libellé.
  const libelleOk = (g.bouton || g.libelle).replace(/…$/, "");
  const envoi = CATALOGUE[g.route].acte === "engage";
  const partir = async (charge, boite) => {
    // Un geste confirmé (`confirmerLeGeste`) repart avec le mot de passe déjà tapé pour lui.
    const motdepasse = g.motdepasse || (g.demande ? await demanderMotDePasse(g.demande, { envoi }) : null);
    if (g.demande && !motdepasse) return false;
    // Le bouton qui fait partir le geste s'éteint le temps de la réponse (lier le Drive attend qu'on accepte chez
    // Google) : on ne clique pas deux fois.
    // Un acte en cours se voit : le bouton dit son geste suivi de « … » le temps de la réponse.
    const rallumer = occupe(boite ? document.getElementById("geste-ok") : bouton, `${boite ? libelleOk : g.icone ? "" : g.libelle.replace(/…$/, "")}…`);
    // Un geste qui envoie des courriels (`courriels`) : dans une compagnie fictive, ce qu'il envoie se montre ensuite.
    const repere = g.courriels ? await repereCourrielsFictifs() : null;
    let r;
    try {
      // Des pièces à lire d'abord (`g.lire`) : leurs mots reconnus partent dans la charge.
      if (g.lire) charge = { ...charge, lu_sur_image: await lireLesPieces(g.lire) };
      r = await api(g.route, motdepasse ? { ...charge, motdepasse } : charge);
      // UN GESTE QUI N'A PAS FINI (`page_ensuite` : « attendre », une fictive qui se télécharge) se refait dans le délai que la
      // route dit (`relire_ms`), jusqu'à ce qu'il ait fini ; ce qui suit l'avancement (`entete.avance`) le montre.
      let attendu = false;
      while (r.page_ensuite === "attendre") {
        attendu = true;
        if (entete.avance) entete.avance(r);
        await new Promise((ok) => setTimeout(ok, r.relire_ms));
        r = await api(g.route, charge);
      }
      if (attendu && entete.avance) await entete.avance(r);
    } catch (e) {
      rallumer();
      if (entete.avance) entete.avance(null);
      // UN REFUS QUI SE CONFIRME (`a_part.confirmer` : un dépôt réel anormal) : sa question, et « oui » refait le geste, la
      // case que le refus nomme (`cle`) cochée.
      const confirmer = (refusDe(e).a_part || {}).confirmer;
      if (confirmer) {
        if (boite && bloc.isConnected) fermerBoite();
        const oui = await confirmerLeGeste(confirmer);
        if (oui) return faireLeGeste({ ...g, cases: [], phrases: [], motdepasse, charge: { ...charge, ...oui } }, entete, apres, bouton);
        return false;
      }
      // Un refus que l'écran sait reprendre (`entete.refus` rend vrai) ne se dit pas deux fois.
      if (!(entete.refus && entete.refus(e, g))) dire(e, "erreur");
      if (boite) marquerLaCaseRefusee(bloc, e);
      return false;
    }
    // Parti en fond : le bandeau dit la suite (`partiEnFond`).
    if (partiEnFond(r)) { rallumer(); return ENREGISTRE_PUIS_SUITE; }
    // Annulée le temps de la réponse, elle a pu laisser la place à une autre, qui reste.
    if (boite && bloc.isConnected) fermerBoite();
    // Une compagnie qui s'ouvre se voit : rien ne se dit sur l'écran qu'on quitte. Un fichier écrit a sa boîte, qui le dit.
    if (r.page_ensuite !== "ouvrir" && !r.fichier_ecrit) dire(r.phrase, r.couleur);
    // La compagnie s'est fermée le temps du geste et revient changée (`page_ensuite` : `rouvrir`, routes/src/ecran.rs) : la
    // page la relit entière.
    if (r.page_ensuite === "rouvrir") { window.rouvrirLaPage(); return ENREGISTRE_PUIS_SUITE; }
    // Ce qui a répondu (sa route, sa charge) suit la réponse : l'écran qu'elle pose se relit ensuite ainsi.
    await apres(r, { route: g.route, charge });
    rallumer();
    if (g.courriels) fenetreCourrielsFictifs(g.courriels, repere);
    // La sauvegarde que la route dit suivre (`ensuite`, sa route et sa charge), la fenêtre la fait par sa veille : le
    // bandeau la suit.
    if (r.ensuite) suivreVeille();
    // Ce que la route dit qui suit (`suite` : le dépôt d'un signalement écrit) s'ouvre ensuite.
    if (r.suite) ouvrirGeste(r.suite);
    // Écrit, et la boîte déjà fermée par lui : quitter ne la referme pas (elle peut être la suite).
    return ENREGISTRE_PUIS_SUITE;
  };
  if (!g.cases.length && !g.phrases.length && !question) { await partir(g.charge, false); return; }
  // Le geste d'un écran posé dans une boîte ouvre la sienne par-dessus : l'autre revient quand elle se ferme.
  const dou = bouton || entete.quitter;
  const rendre = dou && dou.closest("#boite") ? mettreDeCote() : null;
  ouvrirBoite(titreDuGeste(g, entete), `
    ${entete.dit ? `<p class="discret">${enPhrase(entete.dit)}</p>` : ""}
    ${question ? `<p>${enPhrase(question)}</p>` : ""}
    <div id="geste-cases">${casesDuGeste(g, { modifie: entete.modifie, lignes: true })}</div>
    ${g.apercu ? `<div id="geste-apercu" class="geste-apercu"></div>` : ""}
    <div class="actions">
      <button class="secondaire" onclick="fermerBoite()">${echapper(g.fermer || motDe("fiche_annuler"))}</button>
      <button class="${classeDuGeste({ ...g, page_rang: "principal" })}" id="geste-ok">${echapper(libelleOk)}</button>
    </div>`, rendre);
  const bloc = document.getElementById("geste-cases");
  brancherLesCases(bloc);
  if (g.apercu) montrerLApercu(bloc, g, document.getElementById("geste-apercu"));
  // Une case vidée ne part pas : la route dit ce qu'une case absente fait (une reprise absente s'efface) ; une case que
  // la route exige, vide, retient le geste et le dit sur elle.
  const enregistrer = async () => {
    const charge = chargeDuGeste(bloc, g) || g.charge;
    // Seules les cases ouvertes se marquent : une case qu'un autre choix ouvrirait ne manque pas.
    if (marquerLesManquantes(bloc, casesOuvertes(rempli(g, lireLesCases(bloc))), charge)) return false;
    return partir(charge, true);
  };
  document.getElementById("geste-ok").onclick = enregistrer;
  // Quitter la boîte d'un clic à côté avec une saisie non enregistrée se demande (`retenirLEcran`) ; « Annuler » la
  // ferme sans rien garder.
  if (g.cases.length) retenirLEcran(bloc, { enregistrer });
}

/** Le titre de la boîte d'un geste : ce que dit son bouton, sans les « … » qui annonçaient la boîte, puis ce qu'il touche. */
const titreDuGeste = (g, entete) => echapper([g.libelle.replace(/…$/, ""), entete.titre].filter(Boolean).join(" — "));

/** DES CASES DE FICHES À REMPLIR OU CORRIGER SANS QUITTER L'ÉCRAN (`cases_de_fiche` d'un geste :
 *  `GesteDeRoute::corrigeant`) : sa boîte dessine chaque case comme dans sa fiche (`caseDeRoute`), remplie de ce
 *  qu'elle écrit, et son bouton écrit chaque fiche, une fois, avec ses cases (`ecrireDansUneFiche`, ce qui enregistre
 *  chaque case : `enregistrer`). Un refus se dit, et les anomalies que la fiche porte se posent sur leurs cases ; la
 *  boîte reste. Tout écrit : la boîte se ferme, et `apres` reçoit la dernière réponse. */
async function corrigerLaFiche(g, entete, apres) {
  ouvrirBoite(titreDuGeste(g, entete), `
    <div id="geste-cases">${g.cases_de_fiche.map((c, i) => `<div class="e-cases fiche-cases" data-de-fiche="${i}">${caseDeRoute(modifiable(c.case))}</div>`).join("")}</div>
    <div class="actions">
      <button class="secondaire" onclick="fermerBoite()">${echapper(motDe("fiche_annuler"))}</button>
      <button class="${classeDuGeste({ ...g, page_rang: "principal" })}" id="geste-ok">${echapper(g.bouton || g.libelle)}</button>
    </div>`);
  const bloc = document.getElementById("geste-cases");
  brancherLesCases(bloc);
  // Chaque case part telle qu'elle est : celle que le moteur a remplie de ce qu'il propose, « Remplir » la valide ; une
  // case vide qu'on n'a pas touchée ne change rien (enregistrer sans rien changer n'est jamais une faute).
  const enregistrer = async () => {
    const rallumer = occupe(document.getElementById("geste-ok"), `${g.bouton || g.libelle}…`);
    let r;
    // Une écriture par fiche, ses cases ensemble. LES PARTIES D'UNE MÊME CASE (« Pour démarrer » pose une ligne par
    // partie qui manque : le prénom, le nom et la fonction du signataire) se posent l'une sur l'autre (`lireLesParties`,
    // `sur`), et partent ensemble.
    const parFiche = new Map();
    bloc.querySelectorAll("[data-de-fiche]").forEach((d) => {
      const c = g.cases_de_fiche[+d.dataset.deFiche];
      const cle = JSON.stringify(c.enregistrer);
      const e = parFiche.get(cle) || { geste: c.enregistrer, donnees: {} };
      parFiche.set(cle, e);
      lesCasesLues(d).forEach(([k, v]) => {
        const x = d.querySelector(`.case[data-cle="${CSS.escape(k)}"] > .case-parties[data-case]`);
        e.donnees[k] = x && e.donnees[k] != null ? lireLesParties(x, e.donnees[k]) : v;
      });
    });
    try {
      for (const { geste, donnees } of parFiche.values()) {
        r = await ecrireDansUneFiche(geste, donnees);
        if (!r) break;
      }
    }
    catch (e) {
      rallumer();
      dire(e, "erreur");
      const anomalies = (refusDe(e).a_part || {}).anomalies;
      if (anomalies) fautesDesCases(bloc, anomalies.map((a) => ({ cle: a.champ, anomalie: a })));
      else marquerLaCaseRefusee(bloc, e);
      return false;
    }
    if (!r) { rallumer(); return false; }
    if (bloc.isConnected) fermerBoite();
    dire(r.phrase);
    await apres(r);
    return ENREGISTRE_PUIS_SUITE;
  };
  document.getElementById("geste-ok").onclick = enregistrer;
  retenirLEcran(bloc, { enregistrer });
}

/* ------------------------------------------------ écrire des cases dans une fiche */

/** ÉCRIRE DES CASES DANS UNE FICHE, par le geste que la route en dit (`geste` : sa `route` et sa `charge`, comme
 *  `EnregistrerLaCase` d'une case rendue hors de sa fiche) : les cases `donnees` partent dans ses changements
 *  (`casesDeLaCharge`), avec `en_plus` (une date déjà choisie, `forcer`). Quand le moteur demande une date d'effet
 *  (`avertissement`), la boîte la demande (`demanderDateDEffet`) et la même charge, datée et confirmée, repart. Annuler
 *  n'écrit rien et le dit (`rien_enregistre`) : rend `null`. Sinon, la réponse. Un refus remonte, avec la date choisie
 *  (`daté`) pour qui veut la redonner. Le seul code de page de ce geste : la fiche, « Pour démarrer » et la carte. */
async function ecrireDansUneFiche(geste, donnees, en_plus = {}) {
  const charge = { ...geste.charge, ...casesDeLaCharge(donnees), ...en_plus };
  let r = await api(geste.route, charge);
  if (r.avertissement) {
    const rendre = mettreDeCote();
    const reponse = await demanderDateDEffet(r.avertissement);
    if (rendre) rendre();
    if (!reponse) {
      dire(motDe("rien_enregistre"));
      return null;
    }
    const daté = { ...reponse, confirme: true };
    try {
      r = await api(geste.route, { ...charge, ...daté });
    } catch (e) {
      e.daté = daté;
      throw e;
    }
  }
  return r;
}

/* ------------------------------------------------ quitter un écran posé */

/** LES ÉCRANS QUI SE SAISISSENT, tels qu'ils sont posés (une fiche, « Pour démarrer », un écran rendu) : chacun le bloc
 *  de ses cases, ce qu'elles disaient à l'ouverture (`lesCasesLues`), ce qui l'enregistre (`enregistrer` : vrai quand
 *  c'est écrit), ce qui le reprend tel qu'il est enregistré quand on jette (`jeter`, s'il en a), et ce qui montre, à
 *  chaque frappe, s'il a changé (`quandChange`, s'il en a). Plusieurs peuvent être à l'écran ensemble : la fiche
 *  Employeur et « Pour démarrer » au-dessus d'elle. */
let ECRANS_RETENUS = [];

/** Ce qui suit les écrans retenus : appelé dès que l'un s'ouvre, s'oublie ou change (la barre du retour,
 *  `js/rappels.js`). L'accueil, qui n'a pas de barre, n'y met rien. */
const SUIVEURS_DES_ECRANS = [];
const lesEcransOntChange = () => SUIVEURS_DES_ECRANS.forEach((f) => f());

/** Ce que disent les cases d'un bloc, tel qu'on le compare. */
const casesDuBloc = (bloc) => JSON.stringify(lesCasesLues(bloc));

/** Un écran retenu a changé : il est à l'écran et ses cases ne disent plus ce qu'elles disaient à l'ouverture. */
const aChange = (e) => e.bloc.isConnected && (e.change ? e.change() : casesDuBloc(e.bloc) !== e.depart);

/** Retient l'écran dont les cases sont dans `bloc`, tel qu'il s'ouvre (`o` : `enregistrer`, `jeter`, `quandChange`).
 *  `change` : ce qui dit qu'il a changé, quand ce ne sont pas ses cases (une carte validée : ses changements gardés) ;
 *  `seul` : il s'enregistre sans rien demander quand on le quitte (`quitterLEcran`). */
function retenirLEcran(bloc, o) {
  ECRANS_RETENUS = ECRANS_RETENUS.filter((e) => e.bloc !== bloc && e.bloc.isConnected);
  ECRANS_RETENUS.push({
    bloc, depart: o.change ? null : casesDuBloc(bloc), change: o.change || null, seul: o.seul || null,
    enregistrer: o.enregistrer, jeter: o.jeter || null, quandChange: o.quandChange || null,
  });
  lesEcransOntChange();
}

/** Oublie l'écran de `bloc` : ce qu'il porte vient d'être écrit, ou abandonné d'un geste (« Annuler »). */
function oublierLEcran(bloc) {
  ECRANS_RETENUS = ECRANS_RETENUS.filter((e) => e.bloc !== bloc);
  lesEcransOntChange();
}

/** L'écran de `bloc` porte une saisie qui n'est pas enregistrée. */
function ecranModifie(bloc) {
  const e = ECRANS_RETENUS.find((x) => x.bloc === bloc);
  return !!e && aChange(e);
}

// Chaque frappe dans un écran retenu lui dit s'il a changé (la mention « modifié » d'une fiche).
["input", "change"].forEach((type) => document.addEventListener(type, (ev) => {
  ECRANS_RETENUS.filter((e) => e.quandChange && e.bloc.contains(ev.target)).forEach((e) => e.quandChange(aChange(e)));
  lesEcransOntChange();
}));

/** Une saisie de l'écran attend qu'on l'enregistre (un écran qui s'enregistre seul n'attend rien). */
const saisieEnAttente = () => ECRANS_RETENUS.some((e) => aChange(e) && !(e.seul && e.seul()));

/** LA BOÎTE DES CHANGEMENTS NON ENREGISTRÉS, la même pour tout écran retenu : « enregistrer », « jeter », ou « rester » (son
 *  bouton, ou un clic à côté). La boîte ouverte dessous (celle de l'ouverture) est mise de côté, et revient sauf
 *  si l'on jette. */
async function demanderSiEnregistrer() {
  const rendre = mettreDeCote();
  const choix = await new Promise((resoudre) => {
    let repondu = false;
    const repondre = (v) => { if (!repondu) { repondu = true; resoudre(v); } };
    ouvrirBoite(echapper(motDe("non_enregistres_titre")), `
      <p>${echapper(motDe("non_enregistres"))}</p>
      <div class="actions">
        <button class="primaire" id="q-enregistrer">${echapper(motDe("garder_changements"))}</button>
        <button class="secondaire" id="q-jeter">${echapper(motDe("jeter_changements"))}</button>
        <button class="secondaire" id="q-rester">${echapper(motDe("rester"))}</button>
      </div>`, () => repondre("rester"), { croix: null });
    // Répondre d'abord, fermer ensuite : dans l'autre ordre, `fermerBoite` appellerait le rappel de fermeture
    // (« rester ») avant le bouton.
    document.getElementById("q-enregistrer").onclick = () => { repondre("enregistrer"); fermerBoite(); };
    document.getElementById("q-jeter").onclick = () => { repondre("jeter"); fermerBoite(); };
    document.getElementById("q-rester").onclick = () => { repondre("rester"); fermerBoite(); };
  });
  // La boîte mise de côté revient, quel que soit le choix, avec son rappel de fermeture : celui qui la quitte la ferme
  // ensuite (`fermerBoite`), et ce qui attendait sa fermeture reçoit sa réponse.
  if (rendre) rendre();
  return choix;
}

/** LES DEUX GESTES D'UN FICHIER ÉCRIT (`socle::ecran::FichierEcrit`), tels que la route les rend : le télécharger (la
 *  fenêtre le sert à son adresse) et ouvrir son dossier, sur le poste seulement (c'est sa fenêtre qui ouvre
 *  l'explorateur). Ils se branchent par `brancherLeFichier`. */
function gestesDuFichier(f) {
  return `<button class="primaire" data-fichier-telecharger>${echapper(f.telecharger)}</button>${
    (f.avec || []).map((a, i) => `<button class="primaire" data-fichier-avec="${i}">${echapper(a.telecharger)}</button>`).join("")}${
    fenetreDuPoste() ? `<button class="secondaire" data-fichier-dossier>${echapper(f.ouvrir)}</button>` : ""}`;
}

/** Télécharger : la page prend le fichier à son adresse (celle que la route rend), avec le jeton (la démo ne relaie que
 *  ce qui le porte), et le donne au navigateur sous son nom ; une adresse qui ne le sert pas dit pourquoi. */
async function telechargerLeFichier(adresse, nom) {
  let r;
  try { r = await fetch(adresseDuDocument({ adresse })); } catch (e) { dire(e, "erreur"); return; }
  if (!r.ok) { dire(await r.text() || String(r.status), "erreur"); return; }
  const a = document.createElement("a");
  a.href = URL.createObjectURL(await r.blob());
  a.download = nom;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 60000);
}

/** « Enregistrer sous » : la fenêtre du poste ouvre la boîte du système et le moteur y copie le fichier (Léandre,
 *  17/12/2026, #997 : le téléchargement le rangeait en silence dans « Téléchargements ») ; ce qu'il dit, ou rien si l'on
 *  a annulé. */
async function enregistrerLeFichier(chemin) {
  try {
    const r = await fenetre("enregistrer_sous", chemin);
    if (r.phrase) dire(r.phrase, "envoye");
  } catch (e) { dire(e, "erreur"); }
}

/** Les deux gestes d'un fichier écrit (`gestesDuFichier`), branchés : enregistrer sous, là où la fenêtre l'offre ;
 *  sinon, télécharger. */
function brancherLeFichier(bloc, f) {
  const t = bloc.querySelector("[data-fichier-telecharger]");
  const enregistrer = window.pywebview && window.pywebview.api && window.pywebview.api.enregistrer_sous;
  if (t) t.onclick = () => (enregistrer ? enregistrerLeFichier(f.chemin) : telechargerLeFichier(f.adresse, f.nom));
  // Les fichiers écrits avec lui (`avec`), chacun son bouton.
  bloc.querySelectorAll("[data-fichier-avec]").forEach((b) => {
    const a = f.avec[Number(b.dataset.fichierAvec)];
    b.onclick = () => (enregistrer ? enregistrerLeFichier(a.chemin) : telechargerLeFichier(a.adresse, a.nom));
  });
  const o = bloc.querySelector("[data-fichier-dossier]");
  if (o) o.onclick = () => ouvrirEtDire(f.dossier);
}

/** UN FICHIER QUE LE LOGICIEL VIENT D'ÉCRIRE, dans sa boîte (Léandre, 13/12/2026 : « un pop-up ou on télécharge le zip
 *  ou on ouvre le dossier ») : ce que la route en dit, ce qu'il faut en savoir, ce qui reste à régler et sa case
 *  (`encarts`), et ses deux gestes. */
function proposerLeFichier(f) {
  const dessous = mettreDeCote();
  ouvrirBoite(echapper(f.titre), `
    <p>${enPhrase(f.dit)}</p>
    ${(f.avec || []).map((a) => `<p>${enPhrase(a.dit)}</p>`).join("")}
    ${(f.a_savoir || []).map((a) => `<div class="encart info">${enPhrase(a)}</div>`).join("")}
    ${encarts(f.encarts || [])}
    <div class="actions">${gestesDuFichier(f)}</div>`, dessous);
  brancherLeFichier(document.getElementById("boite"), f);
}

/** QUITTER LES ÉCRANS RETENUS (ceux de `dans` : la page entière, ou une boîte qui se ferme) : rien à demander pour un
 *  écran qui n'est plus à l'écran, où l'on n'a rien changé ou où l'on est revenu à ce qui était ; pour chacun des autres,
 *  la boîte des changements non enregistrés (`demanderSiEnregistrer`) : enregistrer, jeter (l'écran se reprend tel
 *  qu'il est enregistré), ou rester. `dit` : ce que le geste a déjà dit (« Enregistrer et revenir »), rien ne se demande. Rend `true` si l'on
 *  peut partir. */
async function quitterLEcran(dans = document, dit = null) {
  ECRANS_RETENUS = ECRANS_RETENUS.filter((e) => e.bloc.isConnected);
  for (const e of ECRANS_RETENUS.filter((x) => dans.contains(x.bloc))) {
    if (!aChange(e)) continue;
    // Un écran qui s'enregistre seul (`seul`) ne demande que s'il refuse : on peut alors jeter, ou rester.
    const seul = !!(e.seul && e.seul());
    let choix = seul ? "enregistrer" : dit || await demanderSiEnregistrer();
    if (choix === "rester") return false;
    let fait = choix === "enregistrer" && await e.enregistrer();
    if (seul && !fait) {
      choix = await demanderSiEnregistrer();
      if (choix === "rester") return false;
      if (choix === "enregistrer") fait = await e.enregistrer();
    }
    if (choix === "jeter") {
      oublierLEcran(e.bloc);
      if (e.jeter) await e.jeter();
      continue;
    }
    if (!fait) return false;
    oublierLEcran(e.bloc);
    // L'enregistrement a ouvert la page qui le suit : on reste sur elle.
    if (fait === ENREGISTRE_PUIS_SUITE) return false;
  }
  return true;
}
/** Ce que rend l'`enregistrer` d'un écran retenu quand il a écrit et ouvert la page qui suit (les indemnités d'un arrêt,
 *  les jours payés) : la sortie ne la referme pas. Sinon il rend vrai (écrit) ou faux (refusé). */
const ENREGISTRE_PUIS_SUITE = "suite";

/* ------------------------------------------------ un écran que la route rend */

/** La route qui rend l'écran de la place `place` (sa fiche : `affichage: "rendu"`), s'il en est une. */
function routeQuiRend(place) {
  return Object.values(CATALOGUE).find((f) => f.affichage === "rendu" && f.ecran === place);
}

/** L'IMAGE `src` EN GRAND, par-dessus la page ; un clic ou Échap la referme. */
function montrerEnGrand(src, alt) {
  const voile = document.createElement("div");
  voile.className = "image-en-grand";
  voile.innerHTML = `<img src="${echapper(src)}" alt="${echapper(alt || "")}">`;
  const fermer = () => { voile.remove(); document.removeEventListener("keydown", echap, true); };
  const echap = (ev) => { if (ev.key === "Escape") { ev.stopPropagation(); fermer(); } };
  voile.onclick = fermer;
  document.addEventListener("keydown", echap, true);
  document.body.appendChild(voile);
}

/** `cible` attend une réponse : ce qu'elle montre reste ; vide, elle ne montre la marque au travail que si la réponse tarde (400 ms),
 *  pour qu'une lecture ordinaire ne clignote pas. */
function attendreLaLecture(cible) {
  clearTimeout(cible.lectureTarde);
  cible.lectureTarde = setTimeout(() => { if (!cible.childNodes.length) cible.innerHTML = `<p>${MARQUE_AU_TRAVAIL}</p>`; }, 400);
}

/** DESSINE DANS `cible` L'ÉCRAN QUE LA ROUTE `f` REND (`routeQuiRend`). Sa charge : le mois de l'écran quand sa fiche le
 *  prend (`mois`), celui de l'onglet Engagements ; sans lui, la route prend le sien. Un refus se dit à la place de l'écran.
 *  Pendant que la route répond, l'écran d'un autre ne reste pas affiché. */
async function dessinerLEcranRendu(cible, f) {
  await lireLesFiches([f.nom]);
  f = CATALOGUE[f.nom];
  const mois = f.charge.some((c) => c.nom === "mois" && c.forme === "mois") && typeof MOIS_AFFICHE === "string" && MOIS_AFFICHE
    ? { mois: MOIS_AFFICHE } : {};
  // L'ÉCRAN SE RELIT COMME ON L'A LAISSÉ : la charge du dernier geste de sa route qui l'a posé (ce qu'on y cherche, les
  // archivées montrées), le mois affiché par-dessus.
  // Un autre écran se lit à la place : celui d'avant s'efface ; le même, relu, reste sous les yeux jusqu'à sa réponse.
  if (cible.routeDeLEcran !== f.nom) cible.innerHTML = "";
  attendreLaLecture(cible);
  cible.routeDeLEcran = f.nom;
  cible.lectures ||= {};
  // Une lecture d'une fois (`lectureUnique` : la liste ouverte d'ailleurs sur une fiche) s'ajoute, et ne se garde pas.
  const charge = { ...(cible.lectures[f.nom] || {}), ...(cible.lectureUnique || {}), ...mois };
  cible.lectureUnique = null;
  cible.dataset.avance = f.avance ? "1" : "";
  // Seule la dernière lecture demandée se pose : une réponse qu'une autre a dépassée (un autre onglet ouvert entre-temps)
  // ne se pose pas.
  const n = (cible.lectureDemandee = (cible.lectureDemandee || 0) + 1);
  let r;
  try { r = await api(f.nom, charge); }
  catch (e) {
    if (n !== cible.lectureDemandee) return;
    // La page de sa place a une autre lecture à demander (un choix gardé que la route refuse : `quandRefus`).
    if (cible.quandRefus && cible.quandRefus()) return dessinerLEcranRendu(cible, f);
    cible.innerHTML = `<div class="encart erreur">${htmlDuRefus(e)}</div>`;
    return;
  }
  if (n !== cible.lectureDemandee) return;
  poserLEcranRendu(cible, r, () => dessinerLEcranRendu(cible, f));
}

/** `cible` ne montre plus d'écran rendu (la page de sa place y pose autre chose) : ce qu'une lecture partie avant
 *  rendrait ne s'y pose pas. Ce qu'on y cherchait reste. */
function oublierLEcranRendu(cible) {
  cible.lectureDemandee = (cible.lectureDemandee || 0) + 1;
  cible.routeDeLEcran = null;
  delete cible.dataset.nomEcran;
  cible.innerHTML = "";
}

/** Ce qui désigne une lecture (un rang qui se déplie, une boîte) : sa route et sa charge, ses clés dans l'ordre et sans les
 *  vides, qu'un rang ou la ligne de commande l'ait écrite. */
const lectureDuRang = (l) => `${l.route} ${JSON.stringify(Object.fromEntries(Object.entries(l.charge || {}).filter(([, v]) => v != null).sort(([a], [b]) => (a < b ? -1 : 1))))}`;

/** Ouvre, dans `cible`, le rang qui se déplie sur la lecture `route` `charge`, et l'amène sous les yeux ; rien
 *  s'il n'y est pas. */
async function ouvrirLeRang(cible, route, charge) {
  const d = [...cible.querySelectorAll("details.rang-deplie")].find((x) => x.dataset.lecture === lectureDuRang({ route, charge }));
  if (!d) return;
  await ouvrirLeDepliant(d);
  d.scrollIntoView({ block: "start" });
}

/** Ouvre le rang qui se déplie `d`, s'il ne l'est pas, et attend que sa lecture soit posée. */
async function ouvrirLeDepliant(d) {
  if (!d.open) {
    const ouvert = new Promise((r) => d.addEventListener("toggle", r, { once: true }));
    d.open = true;
    await ouvert;
  }
  await d.querySelector(":scope > .rang-dedans").lu;
}

/** LE RANG QUI SE DÉPLIE (`deplie` d'un rang) : ouvert, il lit sa route et pose dessous l'écran qu'elle rend, à
 *  chaque ouverture ; un geste de cet écran le relit, avec la charge du dernier geste de sa route qui l'a posé (le choix
 *  d'une liste), comme un écran de sa place (`dessinerLEcranRendu`). Un écran qui se relit à chaque case changée
 *  (`saisi` : ce que disent ses cases) se relit avec elles ; un refus de cette relecture se dit, et
 *  l'écran reste. Un clic sur un geste du rang fait le geste, sans déplier. */
function brancherLeDepliant(rang, lecture) {
  const d = rang.parentElement;
  const dedans = d.querySelector(":scope > .rang-dedans");
  dedans.routeDeLEcran = lecture.route;
  // Déplié sur une lecture avancée, il est dans l'Avancé : ses rangs et ses gestes y restent à leur place.
  dedans.dataset.avance = CATALOGUE[lecture.route].avance ? "1" : "";
  rang.addEventListener("click", (e) => { if (e.target.closest("button, a, input, select, label")) e.preventDefault(); });
  const lire = async (_, saisi, encore) => {
    if (!d.open) return null;
    attendreLaLecture(dedans);
    let r;
    try { r = await api(lecture.route, { ...dedans.lectures[lecture.route], ...saisi }); }
    catch (e) {
      const bloc = dedans.querySelector("[data-ecran-cases]");
      if (saisi) { dire(e, "erreur"); if (bloc) marquerLaCaseRefusee(bloc, e); }
      else dedans.innerHTML = `<div class="encart erreur">${htmlDuRefus(e)}</div>`;
      return null;
    }
    if (!dedans.isConnected || (encore && !encore())) return null;
    poserLEcranRendu(dedans, r, lire);
    return r;
  };
  dedans.relire = lire;
  // Chaque ouverture repart de la lecture du rang.
  d.addEventListener("toggle", () => { dedans.lectures = { [lecture.route]: lecture.charge }; dedans.lu = lire(); });
}

/** DES BLOCS DE COCHES (`coches_par_bloc` d'un écran rendu : les métiers par famille) : chaque bloc sous son titre, chaque
 *  coche dessinée comme partout (`caseDeRoute`), sa case à côté de son libellé, son « Avancé » au bout quand elle en a un (`a_lire`). Plusieurs blocs se replient ; un seul est un
 *  groupe comme un autre, sous son titre. */
function blocsDeCoches({ blocs, a_lire_sous }) {
  const coches = (b) => `<div class="coches">${b.coches.map((c) => caseDeRoute(modifiable({ ...c, forme: "oui_non", valeur: c.cochee, dit: c.dit ? [c.dit] : [],
    geste: c.a_lire ? { libelle: a_lire_sous, page_rang: "second" } : null }))).join("")}</div>`;
  return `<div class="blocs-replies">${blocs.length === 1 ? `<h3 class="bloc-titre">${echapper(blocs[0].titre)}</h3>${coches(blocs[0])}` : blocs.map((b) =>
    `<details class="bloc-replie"><summary>${echapper(b.titre)}</summary>${coches(b)}</details>`).join("")}</div>`;
}

/** La recherche des blocs repliés de `bloc` : une case qui ne contient pas ce qu'on tape se cache, un bloc sans case
 *  montrée aussi, et ceux qui en montrent s'ouvrent ; rien de tapé, tout se montre, replié. */
function chercherDansLesBlocs(champ, bloc) {
  if (!champ) return;
  const sansAccent = (t) => String(t).normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
  champ.oninput = () => {
    const tape = sansAccent(champ.value.trim());
    // Les rangs au-dessus (les métiers de la compagnie) sont aussi dans leur bloc, où l'on cherche.
    champ.closest(".carte").querySelectorAll(":scope > .rangs").forEach((r) => { r.hidden = Boolean(tape); });
    bloc.querySelectorAll(".bloc-replie").forEach((d) => {
      let vues = 0;
      d.querySelectorAll(".coches > .case").forEach((c) => {
        const vue = !tape || sansAccent(`${c.querySelector(".case-libelle").textContent} ${c.dataset.cle}`).includes(tape);
        c.hidden = !vue;
        vues += vue ? 1 : 0;
      });
      d.hidden = !vues;
      d.open = Boolean(tape) && vues > 0;
    });
  };
}

/** LE TABLEAU, la pièce de la charte (13/12/2026) : un tableau que la route rend (`TableauRendu`, `socle::ecran`), un
 *  seul dessin pour tout le logiciel. Le nom prend la largeur ; les nombres se serrent à droite, sans se couper, leur
 *  titre au-dessus d'eux ; une colonne discrète précise la ligne ; la colonne de l'état (`pastille`) dit sa cellule en
 *  pastille, de la couleur de sa rangée (`couleur`) ; un sous-total et le total général s'appuient ; une
 *  cellule qui ne dit rien (`null`) reste vide. La colonne d'un fichier (`fichier` : une déclaration en clair) le dit
 *  tel qu'il est écrit ; une partie (`partie`) s'ouvre sur son titre. */
function dessinerUnTableau(t) {
  const classe = (c) => (c.a_droite ? ' class="nombre"' : c.discrete ? ' class="discret"' : c.fichier ? ' class="fichier"' : "");
  const sorte = { sous_total: "sous-total", total_general: "total-general", detail: "detail", partie: "partie" };
  // Un morceau d'un fichier tel qu'il est écrit (`fichier`) : les blancs qui l'ouvrent ou le ferment, un point pâle
  // chacun, pour qu'on les voie sans qu'ils prennent une ligne.
  const blancs = (m) => `<span class="blanc">${"·".repeat(m.length)}</span>`;
  const duFichier = (v) => echapper(v).replace(/^ +| +$/g, blancs);
  // Un mot trop long pour une colonne (un chemin, une empreinte) peut passer à la ligne ; les autres restent entiers.
  const mots = (v) => String(v).split(/(\S{17,})/).map((m, i) => (i % 2 ? m.match(/.{1,16}/gu).map(echapper).join("<wbr>") : m.includes(" ") ? enPhrase(m) : echapper(m))).join("");
  // Ce que dit la cellule (`legendes`) la précède, la cellule en gras.
  const cellule = (x, v, k) => (t.colonnes[k].pastille && x.couleur ? pastilleDeLEtat({ couleur: x.couleur, mots: v })
    : t.colonnes[k].fichier ? duFichier(v)
    : x.legendes && x.legendes[k] ? `${echapper(x.legendes[k])} : <b>${mots(v)}</b>` : mots(v));
  // Replié (`replie`), il se montre fermé sous ce qu'il dit, comme un pli de l'écran.
  if (t.replie) return `<details class="relire"><summary>${echapper(t.replie)}</summary>${dessinerUnTableau({ ...t, replie: null })}</details>`;
  // Au-delà de dix colonnes, il se serre (`serre`) pour tenir dans la page sans couper un mot.
  return `<table class="tableau${t.colonnes.length > 10 ? " serre" : ""}">${t.titre ? `<caption>${echapper(t.titre)}</caption>` : ""}
    <thead><tr>${t.colonnes.map((c) => `<th${classe(c)}>${echapper(c.libelle)}</th>`).join("")}</tr></thead>
    <tbody>${t.rangees.map((x) => `<tr${sorte[x.sorte] ? ` class="${sorte[x.sorte]}"` : ""}>${x.sorte === "partie"
      // Le titre d'une partie (`partie`) prend toute la largeur.
      ? `<td colspan="${t.colonnes.length}">${echapper(x.cellules[0] || "")}</td>`
      : x.cellules.map((v, k) => `<td${classe(t.colonnes[k])}>${v == null ? "" : cellule(x, v, k)}${
      // Ce qui fonde la cellule (`infos`), dans son « i » : ses textes (`lire`) s'ouvrent sous la rangée, une phrase seule se lit au survol.
      !x.infos || !x.infos[k] ? "" : (x.lire || [])[k]?.length
        ? ` <button type="button" class="lien bulle-i info-du-champ" data-fonde="${echapper(JSON.stringify({ libelle: x.cellules[k], citations: x.infos[k].split("\n"), lire: x.lire[k] }))}" aria-expanded="false">i</button>`
        : ` ${infoDuChamp(x.infos[k])}`}${
      // D'où vient la rubrique de la rangée (`rubrique`) : son « i » l'ouvre sous elle (`ouvrirLeFondement`).
      x.rubrique && !k ? ` <button type="button" class="lien bulle-i info-du-champ" data-fondement-de="${echapper(x.rubrique)}" aria-expanded="false">i</button>` : ""}</td>`).join("")}</tr>`).join("")}</tbody></table>`;
}

/** D'OÙ VIENT LA RUBRIQUE D'UNE RANGÉE : la même bulle que sous une ligne de paie, dans une rangée sous elle ; un second
 *  clic la ferme. Elle se lit quand on l'ouvre (`lireLesFondements`). */
document.addEventListener("click", (ev) => {
  const b = ev.target.closest && ev.target.closest("[data-fondement-de], [data-fonde]");
  if (!b) return;
  const rangee = b.closest("tr");
  const ouverte = b.getAttribute("aria-expanded") === "true";
  b.setAttribute("aria-expanded", String(!ouverte));
  // Une rangée n'ouvre qu'une bulle : celle d'un autre « i » se ferme.
  const deja = rangee.nextElementSibling;
  if (deja && deja.classList.contains("rangee-bulle")) deja.remove();
  if (ouverte) return;
  rangee.querySelectorAll('[aria-expanded="true"]').forEach((x) => { if (x !== b) x.setAttribute("aria-expanded", "false"); });
  const code = b.dataset.fondementDe;
  const fondement = b.dataset.fonde ? JSON.parse(b.dataset.fonde)
    : FONDEMENTS.get(code) || { code, libelle: rangee.cells[0].firstChild.textContent.trim(), a_lire: true };
  rangee.insertAdjacentHTML("afterend", `<tr class="rangee-bulle"><td colspan="${rangee.cells.length}">${bulleDeLaLigne({ fondement }, true)}</td></tr>`);
  lireLesFondements(rangee.nextElementSibling);
});

/** LE FIL, la pièce de la charte (`routes::ecran::FilRendu` : « Vos messages ») : son intitulé, puis chaque message, sa
 *  question, son jour et ses gestes (« Supprimer »), et dessous ce qui lui répond. Une réponse (`sorte` : `reponse`) se pose en retrait, son libellé,
 *  son jour et la pastille « Nouvelle » que la route lui donne au-dessus de son texte ; ce qui en tient lieu (`attente`)
 *  s'écrit en discret. La page ne décide rien :
 *  ce qui est neuf, c'est la pastille rendue. */
function dessinerLeFil(f) {
  if (!f) return "";
  const le = (x) => (x ? `<span class="fil-le">${echapper(x)}</span>` : "");
  const reponse = (r) => r.sorte === "reponse"
    ? `<div class="fil-reponse${r.nouvelle ? " neuve" : ""}"><div class="fil-qui">${echapper(r.qui)}${pastilleDeLEtat(r.nouvelle)}${le(r.le)}</div><div>${enPhrase(r.texte)}</div></div>`
    : `<div class="fil-reponse attente">${echapper(r.texte)}</div>`;
  return `<div class="fil"><h3 class="bloc-titre">${echapper(f.intitule)}</h3>${f.messages.map((m, k) =>
    `<div class="fil-message" data-message="${k}"><div class="fil-question"><span>${echapper(m.question)}</span>${le(m.le)}${boutonsDesGestes(m.gestes || [])}</div>${reponse(m.reponse)}</div>`).join("")}</div>`;
}

/** Pose le fil `f` à sa place dans `cible` (`data-fil`), les gestes de chaque message branchés ; `apres` : après l'un d'eux. */
function poserLeFil(cible, f, apres) {
  const place = cible.querySelector(":scope [data-fil]");
  if (!place) return;
  place.innerHTML = dessinerLeFil(f);
  place.querySelectorAll("[data-message]").forEach((b) => brancherLesGestes(b, f.messages[+b.dataset.message].gestes || [], { quitter: cible }, apres));
}

/** POSE DANS `cible` L'ÉCRAN RENDU `r` (`routes::ecran::EcranRendu`) ; ce qu'il n'a pas, la route ne l'écrit pas.
 *  - Ce qu'il dit en tête : ses encarts.
 *  - Ses rangs : chacun ce qui s'y regarde (`montre`, le document que la route nomme : à gauche, la place gardée sur
 *    tous les rangs dès qu'un rang en a un), son titre, ce qu'il dit, sa pastille et son état, et ses gestes
 *    (`brancherLesGestes`, la boîte titrée du titre du rang ; ceux dont la route est avancée, sous « Avancé ») ; après
 *    un geste, `relire`.
 *  - Ses cases, dessinées comme celles d'une fiche (`casesDeLaFiche`, l'historique de ses cases datées compris), et le
 *    bouton de son geste (`enregistrer` : sa route, sa charge, le champ de la charge où vont les cases, `dans`, et son
 *    libellé). Enregistrer envoie ce que les cases disent et pose l'écran que la route rend en réponse ; un refus se
 *    dit, et les saisies restent. Quitter avec une saisie non enregistrée se demande (`retenirLEcran`). */
/** DES PARAGRAPHES QU'ON ÉCRIT (`a_inserer` d'une case : ceux d'un modèle de contrat) : `liste`, leurs rangées. Dans chaque
 *  texte, une donnée (`{{contrat.lieu}}`) et la condition d'une ligne (`[si contrat.lieu] `) sont une petite case grise qui
 *  dit son nom ; on ne l'écrit pas, on la choisit dans sa liste, sous le texte, et on l'efface d'un coup. Le texte lu
 *  reste celui du modèle : la case lue est le `<textarea>`, que l'éditeur tient à jour. Une rangée se tire par sa
 *  poignée. */
const CE_QUI_S_INSERE = /(\{\{[^{}]+\}\}|^\[si [^\]]+\] ?)/m;
async function equiperLesTextes(liste) {
  const neufs = [...liste.querySelectorAll(":scope > .rangee textarea[data-case]")].filter((x) => !x.nextElementSibling || !x.nextElementSibling.classList.contains("texte-marque"));
  neufs.forEach((x) => editeurDuTexte(x));
  liste.querySelectorAll(":scope > .rangee > .poignee").forEach((p) => { p.onpointerdown = (ev) => tirerLaRangee(liste, p.parentElement, ev); });
  liste.querySelectorAll(":scope > .rangee > .a-inserer > [data-inserer]").forEach((b) => {
    // Le clic ne prend pas le curseur au texte.
    b.onmousedown = (ev) => ev.preventDefault();
    b.onclick = () => choisirCeQuiSInsere(b);
  });
  // Le nom de chaque donnée, lu de ses listes : les puces le prennent.
  const noms = await nomsDeCeQuiSInsere(liste);
  liste.querySelectorAll("[data-marqueur]").forEach((x) => { x.textContent = noms.get(x.dataset.marqueur) || x.textContent; });
}

/** Les listes de ce qui s'insère dans `liste` (`data-inserer`), lues une fois chacune (`LISTES_LUES`) : le nom de chaque
 *  texte inséré, une condition « si … : ». */
async function nomsDeCeQuiSInsere(liste) {
  const noms = new Map();
  for (const cle of new Set([...liste.querySelectorAll("[data-inserer]")].map((b) => b.dataset.inserer))) {
    try { (await choixDeLaListe(cle)).forEach((c) => noms.set(c.code.trim(), c.code.startsWith("[") ? `si ${c.libelle} :` : c.libelle)); }
    catch (e) { dire(e, "erreur"); }
  }
  return noms;
}
async function choixDeLaListe(cle) {
  if (!LISTES_LUES.has(cle)) LISTES_LUES.set(cle, (await api(PORTES.liste, { liste: JSON.parse(cle) })).choix);
  return LISTES_LUES.get(cle);
}

/** L'éditeur du texte `ta`, posé après lui ; `ed.inserer(texte)` l'écrit au curseur (en tête de la ligne pour une
 *  condition), ou à la fin. */
function editeurDuTexte(ta) {
  const ed = document.createElement("div");
  ed.className = "texte-marque";
  ed.contentEditable = "true";
  ed.spellcheck = true;
  const puce = (m) => {
    const x = document.createElement("span");
    x.className = "marqueur";
    x.contentEditable = "false";
    x.dataset.marqueur = m.trim();
    x.textContent = m.trim().replace(/^\{\{|\}\}$|^\[|\]$/g, "");
    return x;
  };
  const noeuds = (texte) => texte.split(/(\{\{[^{}]+\}\}|^\[si [^\]]+\] ?)/m).filter((t) => t !== "" && t != null)
    .map((t) => (CE_QUI_S_INSERE.test(t) && (t.startsWith("{{") || t.startsWith("[si ")) ? puce(t) : document.createTextNode(t)));
  // Ce que l'éditeur montre, tel que le modèle l'écrit : une condition, un blanc après elle.
  const lire = (n) => [...n.childNodes].map((c) => (c.nodeType === 3 ? c.textContent
    : c.dataset && c.dataset.marqueur ? c.dataset.marqueur + (c.dataset.marqueur.startsWith("[") ? " " : "")
    : c.nodeName === "BR" ? "\n" : (c.nodeName === "DIV" || c.nodeName === "P" ? "\n" : "") + lire(c))).join("");
  let plage = null;
  const garder = () => {
    const sel = getSelection();
    if (sel.rangeCount && ed.contains(sel.anchorNode)) plage = sel.getRangeAt(0).cloneRange();
  };
  const suivre = () => { ta.value = lire(ed); ta.dispatchEvent(new Event("input", { bubbles: true })); };
  const poser = (r, texte) => {
    r.deleteContents();
    for (const n of noeuds(texte)) { r.insertNode(n); r.setStartAfter(n); }
    r.collapse(true);
    const sel = getSelection();
    sel.removeAllRanges();
    sel.addRange(r);
    plage = r.cloneRange();
    suivre();
  };
  // La tête de la ligne où est `r` : après la fin de ligne qui la précède.
  const teteDeLaLigne = (r) => {
    let n = r.startContainer, o = r.startOffset;
    if (n === ed) { n = ed.childNodes[o - 1] || null; o = n && n.nodeType === 3 ? n.length : 0; }
    const t = document.createRange();
    for (; n; n = n.previousSibling, o = n && n.nodeType === 3 ? n.length : 0) {
      const k = n.nodeType === 3 ? n.data.slice(0, o).lastIndexOf("\n") : -1;
      if (k >= 0) { t.setStart(n, k + 1); t.collapse(true); return t; }
    }
    t.setStart(ed, 0);
    t.collapse(true);
    return t;
  };
  ed.inserer = async (texte, noms) => {
    ed.focus();
    let r = plage && ed.contains(plage.startContainer) ? plage : null;
    if (!r) { r = document.createRange(); r.selectNodeContents(ed); r.collapse(false); }
    if (texte.startsWith("[")) {
      // Une ligne n'a qu'une condition : la neuve prend la place de celle qui y est.
      r = teteDeLaLigne(r);
      const n = r.startContainer;
      const apres = n === ed ? ed.childNodes[r.startOffset] : r.startOffset === n.length ? n.nextSibling : null;
      if (apres && apres.dataset && apres.dataset.marqueur && apres.dataset.marqueur.startsWith("[")) apres.remove();
    }
    poser(r, texte);
    ed.querySelectorAll("[data-marqueur]").forEach((x) => { x.textContent = noms.get(x.dataset.marqueur) || x.textContent; });
  };
  ed.replaceChildren(...noeuds(ta.value));
  ta.hidden = true;
  ta.after(ed);
  ed.addEventListener("input", suivre);
  ed.addEventListener("keydown", (ev) => {
    if (ev.key !== "Enter") return;
    ev.preventDefault();
    document.execCommand("insertLineBreak");
  });
  // Un texte collé se colle en texte, ses données en puces.
  ed.addEventListener("paste", (ev) => {
    ev.preventDefault();
    garder();
    const r = plage || (() => { const x = document.createRange(); x.selectNodeContents(ed); x.collapse(false); return x; })();
    poser(r, ev.clipboardData.getData("text").replace(/\r\n?/g, "\n"));
  });
  ["keyup", "mouseup", "focus", "blur"].forEach((e) => ed.addEventListener(e, garder));
}

/** Ouvre, sous le texte de sa rangée, la liste du bouton `b` (la liste de la charte, qui se cherche en tapant) ; ce qu'on y
 *  choisit s'insère, et la liste se referme. */
async function choisirCeQuiSInsere(b) {
  const zone = b.parentElement;
  const ouverte = zone.querySelector(".choix-a-inserer");
  if (ouverte) ouverte.remove();
  if (ouverte && ouverte.dataset.de === b.dataset.inserer) return;
  let choix;
  try { choix = await choixDeLaListe(b.dataset.inserer); } catch (e) { dire(e, "erreur"); return; }
  const boite = document.createElement("span");
  boite.className = "choix-a-inserer";
  boite.dataset.de = b.dataset.inserer;
  boite.innerHTML = listeQuiSeCherche("", optionsDuChoix(null, choix, null));
  zone.appendChild(boite);
  const select = boite.querySelector("select");
  const tape = boite.querySelector(".liste-tape");
  // Ce choix n'est pas une case de la fiche : il insère, et rien d'autre ne l'entend.
  select.addEventListener("change", async (ev) => {
    ev.stopPropagation();
    const code = select.value;
    boite.remove();
    const liste = zone.closest(".case-rangees");
    if (code) zone.parentElement.querySelector(".texte-marque").inserer(code, await nomsDeCeQuiSInsere(liste));
  });
  tape.addEventListener("blur", () => setTimeout(() => boite.isConnected && !boite.contains(document.activeElement) && boite.remove(), 0));
  tape.focus();
  ouvrirLaListe(tape, "");
}

/** TIRE LA RANGÉE `rangee` de `liste` par sa poignée : elle change de place sous la souris, et reste où on la lâche. */
function tirerLaRangee(liste, rangee, ev) {
  if (ev.button !== 0) return;
  ev.preventDefault();
  const rangees = () => [...liste.querySelectorAll(":scope > .rangee")];
  const depuis = rangees().indexOf(rangee);
  rangee.classList.add("tiree");
  document.body.classList.add("ligne-portee");
  const bouger = (e) => {
    const autres = rangees().filter((r) => r !== rangee);
    const avant = autres.find((r) => { const b = r.getBoundingClientRect(); return e.clientY < b.top + b.height / 2; });
    if (avant ? rangee.nextElementSibling !== avant : autres.length && autres[autres.length - 1].nextElementSibling !== rangee) {
      if (avant) avant.before(rangee); else autres[autres.length - 1].after(rangee);
    }
  };
  const fin = () => {
    window.removeEventListener("pointermove", bouger);
    window.removeEventListener("pointerup", fin);
    window.removeEventListener("pointercancel", fin);
    rangee.classList.remove("tiree");
    document.body.classList.remove("ligne-portee");
    if (rangees().indexOf(rangee) !== depuis) liste.dispatchEvent(new Event("change", { bubbles: true }));
  };
  window.addEventListener("pointermove", bouger);
  window.addEventListener("pointerup", fin);
  window.addEventListener("pointercancel", fin);
}

/** L'encre qui se lit sur la couleur `#RRGGBB` d'une compagnie : celle du texte sur une couleur claire, blanche sinon. */
function encreSur(couleur) {
  const [r, v, b] = [1, 3, 5].map((i) => parseInt(couleur.slice(i, i + 2), 16));
  return 0.299 * r + 0.587 * v + 0.114 * b > 165 ? "var(--texte)" : "var(--blanc)";
}

/** LES TUILES D'UN ÉCRAN RENDU (`tuiles`, l'accueil), la pièce de la charte qui montre une compagnie : sa tête, un rond
 *  (de la couleur de la compagnie, rayé si elle est fictive ; dedans, son logo, sinon son initiale), son nom, ce qu'elle
 *  dit et ses gestes, en liens, qui se montrent au survol ; ou le « + ». Celles d'un même bloc, plus petites, viennent
 *  sous son titre. Le logo est le fichier que la route nomme, que la fenêtre sert. */
function dessinDesTuiles(tuiles) {
  if (!tuiles.length) return "";
  const tete = (t) => {
    const c = t.tete.compagnie;
    if (!c) return `<div class="tuile-tete"><span class="tuile-plus" aria-hidden="true">+</span></div>`;
    const dedans = c.logo ? `<img src="/accueil/logo?f=${encodeURIComponent(c.logo)}" alt="">` : `<span class="initiale">${echapper(c.initiale)}</span>`;
    return `<div class="tuile-tete${c.couleur ? "" : " fictive"}${c.logo ? " logo-pose" : ""}"${c.couleur ? ` style="--cie:${echapper(c.couleur)};--encre:${encreSur(c.couleur)}"` : ""}>${dedans}</div>`;
  };
  const gestes = (t) => (!(t.gestes || []).length ? "" : `<span class="tuile-gestes">${t.gestes.map((g, k) => (g.en_case ? caseDuGeste(g, k) : boutonDuGeste(g, k))).join("")}</span>`);
  const une = (t, i) => `<div class="tuile${t.tete.compagnie ? "" : " ajouter"}" data-tuile="${i}">${tete(t)}<div class="tuile-corps">
    <b class="tuile-nom">${echapper(t.titre)}</b>${(t.dit || []).map((l) => `<span class="discret">${echapper(l)}</span>`).join("")}${gestes(t)}</div></div>`;
  const blocs = [];
  tuiles.forEach((t, i) => {
    const bloc = t.bloc || "";
    if (!blocs.length || blocs[blocs.length - 1].bloc !== bloc) blocs.push({ bloc, tuiles: [] });
    blocs[blocs.length - 1].tuiles.push(une(t, i));
  });
  return blocs.map((b) => (!b.bloc ? `<div class="tuiles">${b.tuiles.join("")}</div>`
    : `<div class="tuiles-bloc"><div class="discret">${echapper(b.bloc)}</div><div class="tuiles">${b.tuiles.join("")}</div></div>`)).join("");
}

/** Branche les tuiles de `cible` (`dessinDesTuiles`) : un clic sur une tuile fait son geste, ou ouvre à côté ce qu'elle
 *  ouvre (`ouvrirACote`) ; ses gestes se branchent comme ceux d'un rang. La couleur qu'on choisit se voit sur sa tête
 *  le temps de choisir. Ce qui suit l'avancement d'un geste qui n'a pas fini se lit sur l'écran (`quandAvance`). */
function brancherLesTuiles(cible, tuiles, ensuite, ouvrirACote) {
  cible.querySelectorAll("[data-tuile]").forEach((b) => {
    const t = tuiles[+b.dataset.tuile];
    const entete = { titre: t.titre, quitter: cible, avance: cible.quandAvance };
    rendreOuvrable(b, () => (t.clic.geste ? faireLeGeste(t.clic.geste, entete, ensuite, null) : ouvrirACote(t.clic.ouvre)));
    brancherLesGestes(b, t.gestes || [], entete, ensuite);
    // Un logo que la fenêtre ne sert pas (un fichier illisible) laisse l'initiale.
    const teteDe = b.querySelector(".tuile-tete");
    b.querySelectorAll(".tuile-tete img").forEach((img) => img.addEventListener("error", () => {
      teteDe.classList.remove("logo-pose");
      img.outerHTML = `<span class="initiale">${echapper(t.tete.compagnie.initiale)}</span>`;
    }));
    b.querySelectorAll("[data-geste-couleur]").forEach((c) => c.addEventListener("input", () => {
      teteDe.style.setProperty("--cie", c.value);
      teteDe.style.setProperty("--encre", encreSur(c.value));
    }));
  });
}

/** LA COMPAGNIE QU'UNE RÉPONSE NOMME S'OUVRE (`page_ensuite` : `ouvrir`) : la fenêtre la prend (`choisir`, à l'accueil). */
async function ouvrirLaCompagnie(x) {
  try {
    const o = await window.pywebview.api.choisir(x.ouvrir);
    if (!o.ok) dire(o.refus, "erreur");
  } catch (e) {
    dire(e, "erreur");
  }
}

/** CE QUE L'ÉCRAN POSE SOUS LUI (`dessous` : l'écran que rend une autre lecture), lu quand il se pose ; il se relit seul
 *  après ses gestes. */
/* UNE LECTURE DÉJÀ FAITE, ou partie (sa promesse), que l'écran posé dessous prend une fois au lieu de la redemander (l'ouverture lit
 * tout d'un coup : ce que la compagnie a à faire et « Pour démarrer », sous la boîte de bienvenue). */
const LUES_D_AVANCE = new Map();
function poserLEcranDessous(zone, lecture) {
  zone.dataset.dessous = lecture.route;
  const lire = async () => {
    if (!zone.isConnected) return;
    attendreLaLecture(zone);
    const partie = LUES_D_AVANCE.get(lecture.route);
    LUES_D_AVANCE.delete(lecture.route);
    let r;
    try { r = await (partie || api(lecture.route, lecture.charge)); }
    catch (e) { zone.innerHTML = `<div class="encart erreur">${htmlDuRefus(e)}</div>`; return; }
    poserLEcranRendu(zone, r, lire);
  };
  return lire();
}

/** UN ÉCRAN QUI S'OUVRE EN BOÎTE (la fiche de sa route : `affichage` boite ; elle rend son titre, le mot qui la referme et
 *  l'écran) : la boîte, l'écran posé dedans par le même dessinateur. Une étape d'un de ses rangs se fait sur le mois du
 *  geste (`ouvrirGeste`) ; si sa route écrit (son `acte`), la boîte, restée ouverte, se relit, et sa relecture rend
 *  l'écran relu. Ouverte depuis une autre boîte (les versions d'un contrat, depuis les contrats du mois), elle s'ouvre
 *  par-dessus : la refermer y revient, et celle de dessous se relit si quelque chose s'est écrit entre-temps ; sauf
 *  `aLaPlace` (le dépôt des embauches qu'on vient de cocher) : elle prend la place de l'autre, qui a fini son travail.
 *  `apres` : ce que l'écran qui l'ouvre d'un geste fait d'une réponse, celle qu'un geste de la boîte pose sur lui
 *  (`poser_sur_la_page` : le compte rendu de l'import) ; refermée sans, il se relit si l'ouvrir a écrit (les fichiers mis
 *  dans le dossier d'import). `quandFermee(ecrit)` : ce que la page fait quand elle se referme, `ecrit` si un de ses gestes a écrit.
 *  `BOITES_OUVERTES` : celles qui sont posées l'une sur l'autre, la dernière dessus, chacune sa lecture et son écran. */
const BOITES_OUVERTES = [];
async function ouvrirLEcranEnBoite(action, { quandEnregistre, lu, aLaPlace, quandFermee, apres } = {}) {
  // `lu` : sa première lecture, déjà faite (la boîte de bienvenue).
  let r = lu;
  if (!r) try { r = await api(action.route, action.charge); } catch (e) { dire(e, "erreur"); return; }
  if (aLaPlace) fermerBoite();
  const dessous = mettreDeCote();
  let ecrit = false;
  let posee_dessous = false;
  const posee = { lecture: lectureDuRang(action) };
  BOITES_OUVERTES.push(posee);
  ouvrirBoite("", `<div data-ecran></div>`, () => {
    BOITES_OUVERTES.splice(BOITES_OUVERTES.indexOf(posee), 1);
    if (quandFermee) quandFermee(ecrit);
    if (apres && !posee_dessous && CATALOGUE[action.route].acte === "ecrit") apres({ page_ensuite: "relire" });
    if (!dessous) return;
    dessous();
    const sous = document.querySelector("#boite [data-ecran]");
    if (ecrit && sous && sous.relire) sous.relire();
  }, { croix: r.fermer });
  const boite = document.getElementById("boite");
  const cible = boite.querySelector("[data-ecran]"), titre = boite.querySelector(".boite-haut > h3");
  const poser = (x) => {
    titre.textContent = x.titre;
    poserLEcranRendu(cible, x, relire);
  };
  // Une relecture suit une écriture : la boîte de dessous se relira aussi. Une boîte qui se ferme après son geste
  // (`se_ferme_apres_un_geste` : l'avenant parti) se ferme au lieu de se relire. Une relecture d'un écran qui se relit
  // à chaque case changée (`saisi` : ce que disent ses cases) n'écrit rien.
  const relire = async (_, saisi, encore) => {
    if (!saisi) ecrit = true;
    if (!saisi && r.se_ferme_apres_un_geste) { if (cible.isConnected) fermerBoite(); return null; }
    let x;
    try { x = await api(action.route, { ...action.charge, ...saisi }); } catch (e) { dire(e, "erreur"); return null; }
    if (!cible.isConnected || (encore && !encore())) return null;
    poser(x);
    return x;
  };
  cible.enFenetre = true;
  cible.relire = relire;
  if (apres) cible.poserDessous = (x) => { posee_dessous = true; fermerBoite(); return apres(x); };
  else delete cible.poserDessous;
  posee.poser = poser;
  posee.cible = cible;
  // Ce que la page de la boîte fait de ce qu'elle a enregistré (la suite d'un imprévu) ; sans elle, l'écran se repose.
  cible.quandEnregistre = quandEnregistre;
  // Ouverte d'un mois, l'étape d'un rang s'y fait, par-dessus ; sinon (la boîte de bienvenue), elle mène à son mois
  // (`agirSurRappel`).
  if (action.charge.mois) cible.agir = async (a) => {
    await ouvrirGeste(a, action.charge.mois);
    if (cible.isConnected && CATALOGUE[a.route].acte !== "lit") relire();
  };
  poser(r);
}

/** LES CASES D'UN ÉCRAN DONT DES RANGS SE COCHENT, celles des rangs et celles de leurs papiers, chacune avec ce que la route
 *  en dit (`coche`) ; une petite case que la grande remplace (grisée) n'en est pas. */
// Des papiers qui partent ensemble (la même `cle`) se cochent ensemble, avant que la liste ne lise ses cases.
document.addEventListener("change", (ev) => {
  const c = ev.target;
  if (!c.dataset || c.dataset.cochePapier === undefined) return;
  c.closest(".rang").querySelectorAll("[data-coche-papier]").forEach((x) => { if (x.dataset.cle === c.dataset.cle) x.checked = c.checked; });
}, true);
const casesDesRangs = (cible, rangs) => [...cible.querySelectorAll("[data-coche], [data-coche-papier]")].map((c) => ({
  c, coche: c.dataset.coche ? rangs[+c.dataset.coche].coche : rangs[+c.closest("[data-rang]").dataset.rang].papiers[+c.dataset.cochePapier].coche,
}));

/** L'ÉCRAN SE RELIT, ET LES CASES GARDENT CE QUE LA PERSONNE Y A COCHÉ OU DÉCOCHÉ, sauf celles de `sauf` (le papier qui vient
 *  de changer) ; une case neuve s'ouvre comme la route la dit. Rend l'écran relu. */
async function relireEnGardantLesCoches(cible, rangs, relire, sauf) {
  const avant = new Map(casesDesRangs(cible, rangs).filter((x) => !sauf.includes(x.coche.cle)).map((x) => [x.coche.cle, x.c.checked]));
  const neuf = await relire();
  if (neuf) {
    casesDesRangs(cible, neuf.rangs || []).filter((x) => avant.has(x.coche.cle) && avant.get(x.coche.cle) !== x.c.checked)
      .forEach((x) => { x.c.checked = !x.c.checked; x.c.dispatchEvent(new Event("change", { bubbles: true })); });
  }
  return neuf;
}

/** UN GESTE SUR CE QUI EST COCHÉ (des rangs, ou leurs papiers : les contrats à faire signer) : chaque champ que les coches donnent (`coches`)
 *  reçoit la part de chaque case cochée, et il part sans boîte (`faireLeGeste`), ou avec la sienne quand il a des cases (le
 *  motif d'un dépôt sans test). */
async function partirSurLesCoches(cible, rangs, g, b, ensuite) {
  const parts = casesDesRangs(cible, rangs).filter((x) => x.c.checked).map((x) => x.coche.part);
  const charge = { ...g.charge, ...Object.fromEntries(Object.keys(g.coches || {}).map((k) => [k, parts.flatMap((p) => p[k] || [])])) };
  await faireLeGeste({ ...g, phrases: g.cases.length ? g.phrases : [], charge }, { quitter: cible }, ensuite, b);
}

/** LA CASE DES ARCHIVES : un clic l'ouvre ou la ferme ; une carte qu'on y glisse s'archive, par le geste de son icône. La
 *  carte se suit au pointeur, comme les cases de l'Historique : la fenêtre du poste garde pour elle le glisser du
 *  navigateur. */
function brancherLesArchives(cible, arch, ensuite) {
  const zone = cible.querySelector("[data-archives]");
  const mot = zone.querySelector("span");
  if (arch.basculer) {
    zone.onclick = async () => { if (await quitterLEcran(cible)) await faireLeGeste(arch.basculer, { quitter: cible }, ensuite, null); };
  }
  cible.querySelectorAll(".rang").forEach((carte) => {
    const icone = carte.querySelector('[data-icone="archiver"]');
    if (!icone) return;
    carte.addEventListener("pointerdown", (e) => {
      if (e.button || e.pointerType === "touch" || e.target.closest(AUTRE_GESTE)) return;
      let prise = null;
      const dessus = (x) => { const z = zone.getBoundingClientRect(); return x.clientX >= z.left && x.clientX <= z.right && x.clientY >= z.top && x.clientY <= z.bottom; };
      const suivre = (x) => {
        if (!prise) {
          if (Math.hypot(x.clientX - e.clientX, x.clientY - e.clientY) < 6) return;
          const la = carte.getBoundingClientRect();
          prise = carte.cloneNode(true);
          prise.classList.add("prise");
          Object.assign(prise.style, { left: `${la.left}px`, top: `${la.top}px`, width: `${la.width}px`, height: `${la.height}px` });
          document.body.append(prise);
          document.body.classList.add("on-glisse");
          getSelection().removeAllRanges();
          carte.classList.add("partie");
          zone.classList.add("visee");
          mot.textContent = arch.lacher;
        }
        prise.style.transform = `translate(${x.clientX - e.clientX}px, ${x.clientY - e.clientY}px) rotate(-1.5deg)`;
        zone.classList.toggle("dessus", dessus(x));
      };
      const finir = (x) => {
        document.removeEventListener("pointermove", suivre);
        document.removeEventListener("pointerup", finir);
        document.removeEventListener("pointercancel", finir);
        if (!prise) return;
        // Le clic qui suit le lâcher n'ouvre ni la carte ni les archives.
        const taire = (c) => { c.stopPropagation(); c.preventDefault(); };
        document.addEventListener("click", taire, true);
        setTimeout(() => document.removeEventListener("click", taire, true));
        const archive = x.type === "pointerup" && dessus(x);
        prise.remove();
        document.body.classList.remove("on-glisse");
        carte.classList.remove("partie");
        zone.classList.remove("visee", "dessus");
        mot.textContent = arch.dit;
        if (archive) icone.onclick();
      };
      document.addEventListener("pointermove", suivre);
      document.addEventListener("pointerup", finir);
      document.addEventListener("pointercancel", finir);
    });
  });
}

/** LA TÊTE D'UNE PAGE DE LA CONFIGURATION : son nom, celui du menu, et son « i » quand sa route dit à quoi elle sert
 *  (`aide`) ou comment s'y prendre (`i`, lu à la demande) ; un écran posé ailleurs n'a pas de nom de page (`cible.nomDeLaPage`). */
const teteDeLaPage = (nom, aide, i, lire = []) => (nom ? `<h2 class="nom-de-page">${echapper(nom)}${aide || i ? ` ${infoDuChamp(aide, i)}` : ""}${lire.length ? ` <small>${textesALire(lire)}</small>` : ""}</h2>` : "");

function poserLEcranRendu(cible, r, relire) {
  // Son nom, quand il en a un : le retour le dit à qui en est parti par un lien (`poserLeRetour`, `js/rappels.js`).
  if (r.titre) cible.dataset.nomEcran = r.titre;
  else delete cible.dataset.nomEcran;
  // Ce qui se pose dépasse les lectures de l'écran parties avant (`dessinerLEcranRendu`).
  cible.lectureDemandee = (cible.lectureDemandee || 0) + 1;
  // Un écran où l'on est arrivé par « Avancé » (sa route est avancée, `dessinerLEcranRendu`) montre tous ses gestes.
  const dansLAvance = cible.dataset.avance === "1";
  // Un écran posé dans le tiroir « Avancé » d'une chose (les gestes de l'« Avancé » d'une fiche) n'en ouvre pas un second.
  const dansUnTiroir = !!cible.closest("details.e-avance");
  const rangs = r.rangs || [];
  // Tous ses rangs, chacun à son rang (`data-rang`) : les siens, la suite d'une liste longue, ceux de ses archives ouvertes.
  const tousLesRangs = [...rangs, ...(r.suite || []), ...(r.archives ? r.archives.rangs : [])];
  // Ses cases en grille (rien ne le dit), ou en tableau ; ou ses blocs de coches.
  const disposition = r.disposition || {};
  const parBloc = r.coches_par_bloc;
  const seRemplit = !!(r.cases || parBloc);
  const images = rangs.some((g) => g.montre);
  const apercu = (g) => (!images ? "" : `<div class="rang-apercu">${g.montre
    ? `<img src="${echapper(adresseDuDocument(g.montre))}" alt="${echapper(g.montre.libelle)}">` : ""}</div>`);
  // Un titre quand le bloc change (`bloc`), comme celui des cases d'une fiche.
  const titreDuBloc = (g, i) => (g.bloc && (i === 0 || tousLesRangs[i - 1].bloc !== g.bloc) ? `<h3 class="bloc-titre">${echapper(g.bloc)}</h3>` : "");
  // UN RANG QUI OUVRE CE QU'IL DÉSIGNE À CÔTÉ (`ouvre` : sa fiche) d'un clic sur lui : sa lecture le désigne
  // (`data-ouvre`) ; ce qu'il ouvre aussi (les anciens numéros d'un spectacle), chacun son lien.
  const ouvreAussi = (g) => (!g.ouvre || !g.ouvre.aussi ? "" : `<div class="discret">${enPhrase(g.ouvre.aussi.dit)} ${g.ouvre.aussi.liens
    .map((o, j) => unBouton(o, `data-ouvrir-aussi="${j}"`)).join(" · ")}</div>`);
  // UN RANG QUI SE DÉPLIE (`deplie`) : le même rang, dans un dépliant ; dessous, l'écran que rend sa lecture, lue à
  // l'ouverture (`brancherLeDepliant`). Sa lecture le désigne (`data-lecture` : sa route et sa charge), pour qu'on
  // l'ouvre d'ailleurs (`ouvrirLeRang`).
  // DES RANGS QUI SE COCHENT (`coche`) : chacun sa case, cochée d'avance quand la route le dit ; « Tout » en tête dès trois
  // (`ajouterToutCocher`) ; les gestes de l'écran viennent dessous, et partent sur les rangs cochés (`partirSurLesCoches`).
  const cochables = rangs.some((g) => g.coche || (g.papiers || []).some((p) => p.coche));
  // Un dépliant qui dit son rang (`sous`) se lit sous lui ; les autres, après l'écran.
  const unDepliant = (d) => `<details class="relire"><summary>${echapper(d.titre)}</summary>${d.lignes.map((l) =>
    `<div class="depliant-ligne">${l.titre ? `<b>${echapper(l.titre)}</b>` : ""}${l.dit.map((x) => `<div>${enPhrase(x)}</div>`).join("")}${textesALire(l.lire || [])}</div>`).join("")}</details>`;
  const replisSous = (i) => (r.replis || []).filter((d) => d.sous === i).map(unDepliant).join("");
  // LA PASTILLE D'UN RANG : au bord droit de sa ligne, les unes sous les autres ; dans la boîte d'une fiche et sur un fait de
  // l'Historique, à droite du nom. Ce qui manque à une fiche la suit (`manque`).
  const laPastille = (g) => (!g.pastille ? "" : `<div class="rang-ou">${pastilleDeLEtat(g.pastille)}${g.manque ? ` <span class="discret">${enPhrase(g.manque)}</span>` : ""}</div>`);
  // SES PAPIERS, un par ligne : sa case, son nom, sa pastille au bord droit.
  const lesPapiers = (g) => (!(g.papiers || []).length ? "" : `<div class="rang-papiers">${g.papiers.map((p, k) => `<div class="rang-papier">${p.coche ? `<input type="checkbox" data-coche-papier="${k}" data-cle="${echapper(p.coche.cle)}" aria-label="${echapper(p.dit)}"${p.coche.cochee ? " checked" : ""}>` : ""}${p.ouvre
    ? `<button class="lien" data-papier="${k}">${echapper(p.dit)}</button>` : `<span>${echapper(p.dit)}</span>`}${infoDeLaCase(null, p.i)}${pastilleDeLEtat(p.pastille, p.change, `data-papier-change="${k}" title="${echapper(p.change ? p.change.libelle : "")}"`)}</div>`).join("")}</div>`);
  const unRang = (g, i) => `${titreDuBloc(g, i)}
      ${g.deplie ? `<details class="rang-deplie" data-lecture="${echapper(lectureDuRang(g.deplie))}">` : ""}<${g.deplie ? "summary" : "div"} class="rang${images ? " rang-image" : ""}${g.fait ? ` fait${g.fait.meme_jour ? " meme-jour" : ""}` : ""}" data-rang="${i}"${g.ouvre ? " data-ouvre" : ""}>
        ${g.fait ? reperesDuFait(g.fait, colonnes) : ""}
        ${g.coche ? `<input type="checkbox" class="coche-du-rang" data-coche="${i}"${g.coche.cochee ? " checked" : ""}>` : ""}
        ${apercu(g)}
        <div class="rang-infos">
          ${g.titre ? `<b class="rang-nom">${echapper(g.titre)}${g.aide ? ` ${infoDuChamp(g.aide)}` : ""}</b>` : ""}
          ${!(g.dossiers || []).length ? "" : `<span class="rang-dossiers">${g.dossiers.map((d, j) => `<span class="discret">${echapper(d.dit)} ${d.adresse
            ? `<a class="lien" href="${echapper(d.adresse)}" target="_blank" rel="noopener">${echapper(d.ouvrir)}</a>`
            : fenetreDuPoste() ? `<button class="lien" data-ouvrir-dossier="${j}">${echapper(d.ouvrir)}</button>`
            : d.telecharger_a ? `<button class="lien" data-telecharger-dossier="${j}">${echapper(d.telecharger)}</button>` : ""}</span>`).join("")}</span>`}
          ${g.fait ? lesPapiers(g) : ""}
          <div class="rang-dit">${g.dit.map((l) => `<div class="discret">${enPhrase(l)}</div>`).join("")}${(g.avis || []).map((a) => `<div class="discret">${avisAvecLien(a)}</div>`).join("")}${htmlDeLaCaseARemplir(g.remplir)}
          ${ouvreAussi(g)}${htmlDeLaDemande(g.redire)}</div>
          ${g.fait || g.ouvre ? laPastille(g) : ""}
          ${g.fait && g.fait.qui ? `<span class="fait-qui">${echapper(g.fait.qui)}</span>` : ""}
          ${casesDesGestes(g.gestes)}
        </div>
        <div class="rang-actions">${(g.actions || []).map((a, k) => unBouton(a, `data-etape="${k}"`)).join("")}${boutonsRanges(g.gestes, dansLAvance)}</div>
        ${g.fait || g.ouvre ? "" : `${laPastille(g)}${lesPapiers(g)}`}
      </${g.deplie ? "summary" : "div"}>${g.deplie ? `<div class="rang-dedans"></div></details>` : ""}${replisSous(i)}`;
  // UN RANG QUI SE DÉPLIE SUR UNE LECTURE AVANCÉE (sa fiche le dit, `Ecran::avance()`) se range sous « Avancé », à la fin
  // de l'écran ; dans un écran où l'on est arrivé par « Avancé », il reste à sa place.
  const rangAvance = (x) => !dansLAvance && !!x.deplie && !!CATALOGUE[x.deplie.route].avance;
  // DES FAITS DATÉS (`categories_au_choix`, et `fait` de chaque rang : l'Historique) : leurs repères devant (`js/historique.js`), une
  // colonne par catégorie montrée ; les cases des catégories, en tête de l'écran où l'on choisit.
  const colonnes = (r.categories_au_choix || []).filter((c) => c.montree).map((c) => c.categorie);
  const aChoisir = (r.categories_au_choix || []).length && !cible.classList.contains("rang-dedans");
  const styleDesFaits = colonnes.length ? ` style="--categories:${colonnes.length}"` : "";
  const lesRangs = (avances) => rangs.map((x, i) => (rangAvance(x) === avances ? unRang(x, i) : "")).join("");
  const dessinRangs = !rangs.some((x) => !rangAvance(x)) ? "" : `<div class="rangs${cochables ? " liste-choix" : ""}"${styleDesFaits}>${lesRangs(false)}</div>`;
  const dessinRangsAvances = !rangs.some(rangAvance) ? ""
    : `<details class="ligne-avance rangs-avances"><summary>${echapper(motDe("avance"))}</summary><div class="rangs">${lesRangs(true)}</div></details>`;
  // SA SUITE (`suite` : « Voir les autres » d'une liste longue, les autres états d'un besoin des Exports), sous ses tableaux.
  // SES ARCHIVES (`archives`) : une case grise, le triangle quand elle s'ouvre, puis ses rangs quand elle l'est.
  const arch = r.archives;
  const dessinArchives = !arch ? "" : `<button class="archives${arch.rangs.length ? " ouvertes" : ""}" data-archives${arch.basculer ? ` title="${echapper(arch.basculer.libelle)}"` : " data-vide"}>${ICONES.archiver}<span>${echapper(arch.dit)}</span></button>${
    arch.rangs.length ? `<div class="rangs">${arch.rangs.map((x, i) => unRang(x, tousLesRangs.length - arch.rangs.length + i)).join("")}</div>` : ""}`;
  const dessinSuite = r.suite ? `<div class="rangs">${r.suite.map((x, i) => unRang(x, rangs.length + i)).join("")}</div>` : "";
  const g = r.enregistrer;
  // LA CASE QUI DIT COMMENT LE BOUTON PART (`precise_par` : « Urgent », à côté de « Envoyer ») : hors de la grille des cases, dans la rangée du
  // bouton, et dans le bloc des cases, d'où elle part avec elles.
  const aCote = g && g.precise_par ? (r.cases || []).find((c) => c.cle === g.precise_par) : null;
  const lesAutres = aCote ? r.cases.filter((c) => c !== aCote) : r.cases;
  const lesCases = () => (parBloc ? blocsDeCoches(parBloc)
    : casesDeLaFiche({ cases: lesAutres, historique: r.historique }, {}, disposition.en_tableau));
  // « ANNULER », À CÔTÉ D'« ENREGISTRER », sur toute page et dans toute boîte qui se remplit : il reprend ce qui est
  // enregistré, referme la fiche ouverte sous sa liste (`refermer`), ou ferme la boîte sans rien garder.
  const enBoite = !!cible.enFenetre && !!cible.closest("#boite");
  const annuler = g && (enBoite || (!cible.enFenetre && (cible.refermer || relire)))
    ? `<button class="secondaire" data-annuler>${echapper(motDe("fiche_annuler"))}</button>` : "";
  const rangeeDuBouton = !g ? "" : `<div class="actions">${annuler}<button class="primaire" data-enregistrer>${echapper(g.libelle)}</button>${aCote ? `<div class="a-cote">${caseDeRoute(aCote)}</div>` : ""}</div>`;
  const dessinCases = `<div data-ecran-cases>${seRemplit ? lesCases() : ""}${aCote ? rangeeDuBouton : ""}</div>`;
  const cases = !seRemplit ? "" : `${dessinCases}
    ${aCote ? "" : rangeeDuBouton}`;
  // Les gestes de l'écran entier, sous ce qu'il dit en tête : la réponse d'un geste est l'écran, qui se pose.
  const gestes = r.gestes || [];
  // DES GESTES QUI PRENNENT LES CASES DE L'ÉCRAN (il n'a pas d'« Enregistrer » : l'avenant et sa date d'effet, l'état
  // qu'on exporte) : leurs boutons viennent sous elles, et chacun part avec ce qu'elles disent sous les clés qu'il
  // prend (`de_l_ecran`), sans autre boîte ; ses listes (choisir l'état) restent au-dessus d'elles. Ce qu'un geste rend pour se poser
  // sous eux (`page_ensuite` : `poser_dessous`) va dessous (`data-sous-les-gestes`).
  const prennent = seRemplit && !g && gestes.some((x) => x.de_l_ecran);
  // Ce que l'écran ouvre à côté de lui (`ouvrir` : une fiche neuve), chacun son bouton, avec ses gestes.
  const ouvrir = r.ouvrir || [];
  const sansListe = (x) => !prennent || !x.en_case;
  // LA LIGNE D'OUTILS D'UNE PAGE : la recherche, puis ses gestes et ce qu'elle ouvre. Plusieurs blocs repliés se cherchent.
  const chercher = parBloc && parBloc.page_chercher ? `<input type="search" data-chercher placeholder="${echapper(parBloc.page_chercher)}">` : "";
  const dessinGestes = chercher || gestes.length || ouvrir.length ? `<div data-gestes-ecran>${chercher}${gestesDansLOrdre(gestes, dansLAvance, sansListe, dansUnTiroir)}${ouvrir
    .map((o, k) => unBouton(o, `data-ouvrir-ecran="${k}"`)).join("")}</div><div data-sous-les-gestes></div>` : "";
  const dessinListes = !prennent ? "" : `<div data-gestes-listes>${gestesDansLOrdre(gestes, dansLAvance, (x) => !!x.en_case)}</div>`;
  // Ses tableaux (la pièce de la charte, `dessinerUnTableau`) et la place de son fil (`poserLeFil`), puis ce qui se lit replié (`unDepliant`, plus haut).
  // Elle y est même vide (`data-fil`) : une relecture qui ne change que le fil l'y redessine (`js/filet.js`).
  const dessinTableaux = (r.tableaux || []).map(dessinerUnTableau).join("") + "<div data-fil></div>";
  const dessinReplis = (r.replis || []).filter((d) => d.sous == null).map(unDepliant).join("");
  // Ses tuiles (`dessinDesTuiles`), sous ce qu.il dit en tête ; ce qu'il pose sous lui (`dessous`), à la fin.
  const tuiles = r.tuiles || [];
  // Ce qu'il pose d'une autre lecture (`dessous`) : à sa fin, ou en tête quand il y a quelque chose à y faire (`a_faire`).
  const zonesDessous = (enTete) => (r.dessous || []).map((d, k) => (!!d.a_faire === enTete ? `<div class="ecran-dessous" data-dessous="${k}"></div>` : "")).join("");
  // SES GESTES, à une place et une seule. DANS UNE FENÊTRE (`enFenetre` : une boîte, l'assistant) ET POUR UN TEXTE À
  // ACCEPTER (`conditions`), on lit, puis on agit : à la fin. Sur une page : sous ce qu'elle dit en tête.
  const gestesALaFin = !cochables && !prennent && !!(cible.enFenetre || r.conditions);
  const gestesEnTete = !cochables && !prennent && !gestesALaFin;
  // Où l'on cherche, ce qu'il dit répond à la recherche : sous elle, qui ne bouge pas pendant qu'on tape.
  const ceQuIlDit = encarts(r.encarts || []);
  const quandOnCherche = gestesEnTete && gestes.some((x) => x.en_case === "recherche");
  const dedans = `${aChoisir ? casesDesCategories(r.categories_au_choix) : ""}${zonesDessous(true)}${quandOnCherche ? dessinGestes + ceQuIlDit : ceQuIlDit + (gestesEnTete ? dessinGestes : "")}${dessinListes}${dessinDesTuiles(tuiles)}${dessinRangs}${cochables ? dessinGestes : ""}${cases}${prennent ? dessinGestes : ""}${dessinTableaux}${dessinSuite}${dessinArchives}${dessinReplis}${dessinRangsAvances}${gestesALaFin ? dessinGestes : ""}${zonesDessous(false)}`;
  cible.innerHTML = teteDeLaPage(cible.nomDeLaPage, r.aide, r.i, r.lire) + (seRemplit ? `<div class="carte">${dedans}</div>` : dedans);
  // Ce que la page fait chaque fois que cet écran se pose (le bouton du bandeau, la boîte du message : `quandPose`).
  if (cible.quandPose) cible.quandPose(r);
  if (aChoisir) brancherLesCategories(cible);
  const zoneGestes = cible.querySelector("[data-gestes-ecran]");
  // La zone sous ses gestes, ses rangs, ses cases, et leur bouton, pris avant que rien ne se
  // pose dans l'écran (les écrans de dessous, `dessous`, ont les leurs) : les siens.
  const sousLesGestes = cible.querySelector("[data-sous-les-gestes]");
  const lesRangsPoses = [...cible.querySelectorAll("[data-rang]")];
  const bloc = cible.querySelector("[data-ecran-cases]");
  const boutonEnregistrer = cible.querySelector("[data-enregistrer]");
  const boutonAnnuler = annuler && cible.querySelector("[data-annuler]");
  // Un geste de l'écran entier ou d'un rang dont la route dit que sa réponse est l'écran (`page_ensuite` : `poser_l_ecran`) le
  // pose ; un autre le relit. L'état de la compagnie, lui, ne se relit qu'à la porte (`appelerMoteur`), après une écriture.
  // Un geste qui a écrit un fichier le propose (`fichier_ecrit`) ; si l'écran reste (`garder`), rien d'autre.
  // Un geste de la route même de l'écran (`lu`) dit comment il se relit ensuite (`dessinerLEcranRendu`).
  const ensuite = (x, lu) => {
    if (x.fichier_ecrit) proposerLeFichier(x.fichier_ecrit);
    // Le document que la réponse fait regarder (`a_regarder` : un papier tel qu'il partirait, une pièce partie)
    // s'ouvre aussitôt.
    if (x.a_regarder) ouvrirEtDire(x.a_regarder, x.phrase);
    if (x.a_imprimer) imprimerLePdf(x.a_imprimer);
    if (x.page_ensuite === "garder") return;
    if (x.page_ensuite === "ouvrir") return ouvrirLaCompagnie(x);
    if (x.page_ensuite === "poser_sur_la_page") return cible.poserDessous ? cible.poserDessous(x) : poserLEcranRendu(cible, x, relire);
    if (x.page_ensuite === "poser_dessous" && sousLesGestes) return poserSousLesGestes(x, lu);
    if (x.page_ensuite === "poser_l_ecran" && lu && cible.lectures && lu.route === cible.routeDeLEcran) cible.lectures[lu.route] = lu.charge;
    return x.page_ensuite === "poser_l_ecran" ? poserLEcranRendu(cible, x, relire) : relire(x);
  };
  // CE QU'UN GESTE POSE SOUS LES GESTES (`page_ensuite` : `poser_dessous` : l'état exporté) : son écran, avec ses propres gestes.
  // Il se relit en refaisant la lecture qui l'a rendu (un aperçu) ; ce qu'un acte a écrit ne se refait pas : l'écran
  // entier se relit.
  const poserSousLesGestes = (x, lu) => {
    const relireDessous = !lu || CATALOGUE[lu.route].acte !== "lit" ? relire : async () => {
      let y;
      try { y = await api(lu.route, lu.charge); } catch (e) { dire(e, "erreur"); return null; }
      if (sousLesGestes.isConnected) poserLEcranRendu(sousLesGestes, y, relireDessous);
      return y;
    };
    return poserLEcranRendu(sousLesGestes, x, relireDessous);
  };
  // Le refus d'un geste qui prend les cases de l'écran se montre sous ses gestes, et sur la case qu'il nomme.
  const refusSousLesGestes = (e) => {
    if (!sousLesGestes) return false;
    sousLesGestes.innerHTML = `<div class="encart erreur">${htmlDuRefus(e)}</div>`;
    if (bloc) marquerLaCaseRefusee(bloc, e);
    return true;
  };
  // CE QUE L'ÉCRAN OUVRE À CÔTÉ, la page de sa place le pose (`quandOuvre`), avec la route et la charge que l'écran
  // rend. Un écran qui ouvre quelque chose sans page pour le poser est un défaut de la page : il se lève.
  if ((ouvrir.length || rangs.some((x) => x.ouvre) || tuiles.some((t) => t.clic.ouvre)) && !cible.quandOuvre) throw new Error(`poserLEcranRendu : aucune place ne pose ce que ${cible.routeDeLEcran} ouvre`);
  const ouvrirACote = (o) => cible.quandOuvre(o);
  if (cible.quandOuvre) cible.querySelectorAll("[data-ouvrir-ecran]").forEach((b) => { b.onclick = () => ouvrirACote(ouvrir[+b.dataset.ouvrirEcran]); });
  // Un geste quitte d'abord les cases de l'écran : une saisie non enregistrée se demande. Sur des rangs qui se cochent,
  // il part sur eux.
  if (zoneGestes && cochables) zoneGestes.querySelectorAll("[data-geste]").forEach((b) => { b.onclick = () => partirSurLesCoches(cible, rangs, gestes[+b.dataset.geste], b, ensuite, relire); });
  else if (zoneGestes && prennent) {
    zoneGestes.querySelectorAll("[data-geste]").forEach((b) => {
      const x = gestes[+b.dataset.geste];
      b.onclick = () => {
        const lu = lireLesCases(bloc);
        const charge = { ...x.charge, ...Object.fromEntries((x.de_l_ecran || []).map((k) => [k, lu[k] ?? null])) };
        return faireLeGeste({ ...x, charge, cases: [], phrases: [] }, { refus: refusSousLesGestes }, ensuite, b);
      };
    });
    // Ses listes (choisir l'état), au-dessus des cases, font leur geste comme partout.
    const zoneListes = cible.querySelector("[data-gestes-listes]");
    if (zoneListes) brancherLesGestes(zoneListes, gestes, { quitter: cible }, ensuite);
  }
  else if (zoneGestes) brancherLesGestes(zoneGestes, gestes, { quitter: cible }, ensuite);
  if (cochables) ajouterToutCocher(cible);
  poserLeFil(cible, r.fil, ensuite);
  if (arch) brancherLesArchives(cible, arch, ensuite);
  brancherLesTuiles(cible, tuiles, ensuite, ouvrirACote);
  cible.querySelectorAll(":scope [data-dessous]").forEach((z) => poserLEcranDessous(z, r.dessous[+z.dataset.dessous]));
  // Ce que l'écran fait en se montrant (`en_se_montrant` : lire les réponses de l'éditeur) ; fait, la place le sait
  // (`quandVu`).
  if (r.en_se_montrant) api(r.en_se_montrant).then(() => cible.quandVu && cible.quandVu(), (e) => dire(e, "erreur"));
  // UN ÉCRAN QUI ATTEND (`attendre` : le bilan d'un dépôt de test) : dans le délai qu'il dit, sa route d'attente se lit,
  // puis l'écran se relit, ses cases gardant ce que la personne y a coché ; un écran reposé entre-temps ne l'attend plus.
  if (r.attendre && relire) {
    const n = cible.lectureDemandee;
    setTimeout(async () => {
      if (!cible.isConnected || n !== cible.lectureDemandee) return;
      try { await api(r.attendre.route, r.attendre.charge); } catch (e) { dire(e, "erreur"); }
      if (cible.isConnected && n === cible.lectureDemandee) relireEnGardantLesCoches(cible, rangs, relire, []);
    }, r.attendre.relire_ms);
  }
  lesRangsPoses.forEach((b) => {
    const x = tousLesRangs[+b.dataset.rang];
    // La boîte d'un imprévu cache la carte de son salarié : elle dit pour qui (`qui`).
    brancherLesGestes(b, x.gestes, { titre: x.qui || x.titre, quitter: cible }, ensuite);
    if (x.deplie) brancherLeDepliant(b, x.deplie);
    if (x.ouvre && cible.quandOuvre) {
      // Le rang garde ce qu'il ouvre : la page de sa place le retrouve par là (`marquerLaListe`).
      b.ouvre = x.ouvre.fiche;
      rendreOuvrable(b, () => ouvrirACote(x.ouvre.fiche), x.ouvre.fiche.libelle);
      b.querySelectorAll("[data-ouvrir-aussi]").forEach((o) => { o.onclick = () => ouvrirACote(x.ouvre.aussi.liens[+o.dataset.ouvrirAussi]); });
    }
    // Une étape que le rang propose sur son mois (`actions`) se fait dans Engagements, sur ce
    // mois, comme celle d'un rappel ; dans une boîte qu'on a ouverte depuis ce mois, la page de la boîte la fait (`agir`).
    // Un papier s'ouvre d'un clic sur son nom (`papiers`), ou sur le rang
    // entier quand il n'en a qu'un (`ouvre_le_papier`).
    const faire = (a) => () => (cible.agir ? cible.agir(a) : agirSurRappel({ action: a }));
    if (x.ouvre_le_papier) rendreOuvrable(b, faire(x.ouvre_le_papier));
    b.querySelectorAll("[data-etape]").forEach((o) => { o.onclick = faire(x.actions[+o.dataset.etape]); });
    b.querySelectorAll("[data-papier]").forEach((o) => { o.onclick = faire(x.papiers[+o.dataset.papier].ouvre); });
    // La pastille d'un papier que la main change (`change` : signé, pas signé) : un clic le fait, et l'écran se relit.
    b.querySelectorAll("[data-papier-change]").forEach((o) => {
      o.onclick = async () => {
        const { change, coche } = x.papiers[+o.dataset.papierChange];
        o.disabled = true;
        try { await api(change.route, change.charge); } catch (e) { o.disabled = false; dire(e, "erreur"); return; }
        await relireEnGardantLesCoches(cible, rangs, relire, coche ? [coche.cle] : []);
      };
    });
    // Un dossier du rang sur ce poste s'ouvre dans l'explorateur, par le geste de la fenêtre `ouvrir`, qui le crée s'il
    // n'existe pas encore (la boîte de l'import) ; celui du Drive est un lien.
    // Un fichier de la compagnie s'ouvre tel qu'il est.
    b.querySelectorAll("[data-ouvrir-dossier]").forEach((o) => {
      const d = x.dossiers[+o.dataset.ouvrirDossier];
      o.onclick = () => (d.fichier ? ouvrirEtDire(d.fichier) : ouvrirEtDire(d.chemin, "", true));
    });
    // Sans la fenêtre, un document du mois se télécharge, à l'adresse que la route rend.
    b.querySelectorAll("[data-telecharger-dossier]").forEach((o) => {
      const d = x.dossiers[+o.dataset.telechargerDossier];
      o.onclick = () => telechargerLeFichier(d.telecharger_a, d.nom);
    });
    // Un fichier déposé sur le rang ouvre le geste du rang qui prend un fichier (quand il n'y en a qu'un), le fichier
    // déjà choisi dans sa case.
    const prenants = x.gestes.filter((g) => g.cases.some((c) => c.forme === "fichier"));
    if (prenants.length === 1) {
      recevoirLeFichier(b, () => (b.isConnected ? (fichiers) => {
        faireLeGeste(prenants[0], { titre: x.titre }, () => relire());
        const c = seuleCaseFichier(document.getElementById("geste-cases"));
        if (c) deposerLeFichier(c, fichiers);
      } : null));
    }
    // L'image du rang s'ouvre en grand d'un clic.
    const img = b.querySelector(".rang-apercu img");
    if (img) img.onclick = () => montrerEnGrand(img.src, img.alt);
  });
  // Ce qu'on lâche sur la page part par le geste de l'écran qui prend des fichiers (`lacher`), quand il en a un seul.
  const preneurs = gestes.map((g) => ({ g, entete: { quitter: cible } }))
    .concat(rangs.flatMap((x) => x.gestes.map((g) => ({ g, entete: { titre: x.titre, quitter: cible } }))))
    .filter((p) => p.g.lacher);
  if (preneurs.length === 1) {
    cible.dataset.lacher = "1";
    PRENEURS_DE_LA_PAGE.set(cible, { ...preneurs[0], apres: ensuite });
  } else {
    delete cible.dataset.lacher;
    PRENEURS_DE_LA_PAGE.delete(cible);
  }
  if (!seRemplit) return;
  rangerLesColonnes(bloc, disposition.en_tableau);
  if (zoneGestes) chercherDansLesBlocs(zoneGestes.querySelector("[data-chercher]"), bloc);
  // L'« Avancé » d'une coche (le code Insee d'un métier), à côté d'elle : lu quand on l'ouvre, et la coche lue seule porte son geste.
  if (parBloc) {
    const poses = [...bloc.querySelectorAll(".coches > .case")];
    parBloc.blocs.flatMap((b) => b.coches).forEach((c, i) => {
      if (!c.a_lire) return;
      const bouton = poses[i].querySelector("[data-geste]");
      bouton.onclick = async () => {
        if (!(await quitterLEcran(cible))) return;
        const rallumer = occupe(bouton);
        let seule;
        try { seule = await api(c.a_lire.route, c.a_lire.charge); } catch (e) { dire(e, "erreur"); return; } finally { rallumer(); }
        await faireLeGeste(seule.coches_par_bloc.blocs[0].coches[0].geste, { titre: c.libelle }, ensuite, bouton);
      };
    });
  }
  brancherLesCases(bloc);
  // UN ÉCRAN QUI SE RELIT À CHAQUE CASE CHANGÉE (`se_relit_a_chaque_case`) : sa route, avec ce que disent ses cases,
  // le rend de nouveau ; une réponse dépassée par une case changée depuis ne se pose pas. Rien n'en est enregistré : le
  // quitter le demande encore, contre ce que les cases disaient à l'ouverture.
  if (r.se_relit_a_chaque_case) {
    let tour = 0;
    bloc.addEventListener("change", async () => {
      const n = ++tour;
      // Un écran sans geste (rien à enregistrer encore) n'est pas retenu : son départ attend le suivant.
      const retenu = ECRANS_RETENUS.find((e) => e.bloc === bloc);
      if (retenu) cible.depart = retenu.depart;
      const saisi = Object.fromEntries(Object.entries(lireLesCases(bloc)).filter(([, v]) => v != null));
      if (!await relire(null, saisi, () => n === tour)) return;
      const relu = ECRANS_RETENUS.find((e) => cible.contains(e.bloc));
      if (relu && cible.depart) relu.depart = cible.depart;
    });
  }
  if (!g) return;
  const enregistrer = async () => {
    let x;
    // Les cases vont dans le champ `dans` de la charge, ou chacune sous sa clé dans la charge même.
    const lues = lireLesCases(bloc);
    const charge = g.dans ? { ...g.charge, [g.dans]: lues } : { ...g.charge, ...lues };
    try { x = await api(g.route, charge); }
    catch (e) {
      // UN REFUS QUI SE CONFIRME (`a_part.confirmer` : le message urgent) : sa boîte, et sa réponse refait l'envoi avec
      // ce qu'elle ajoute à la charge ; fermée sans réponse, rien ne part.
      const confirmer = (refusDe(e).a_part || {}).confirmer;
      if (!confirmer) { dire(e, "erreur"); marquerLaCaseRefusee(bloc, e); return false; }
      const reponse = await confirmerLeGeste(confirmer);
      if (!reponse) return false;
      try { x = await api(g.route, { ...charge, ...reponse }); }
      catch (e2) { dire(e2, "erreur"); marquerLaCaseRefusee(bloc, e2); return false; }
    }
    if (cible.quandEnregistre) { oublierLEcran(bloc); return cible.quandEnregistre(x); }
    dire(x.phrase);
    if (x.page_ensuite === "ouvrir") { await ouvrirLaCompagnie(x); return true; }
    poserLEcranRendu(cible, x, relire);
    return true;
  };
  // Le bouton se tient pendant que la route répond : un second clic ne refait pas le geste.
  boutonEnregistrer.onclick = async () => {
    const rallumer = occupe(boutonEnregistrer);
    try { await enregistrer(); } finally { rallumer(); }
  };
  if (boutonAnnuler) boutonAnnuler.onclick = () => { oublierLEcran(bloc); if (enBoite) return fermerBoite(); return cible.refermer ? cible.refermer() : relire(); };
  retenirLEcran(bloc, { enregistrer });
}

/** DES CASES QUI SONT UNE LISTE DE CHOSES PAREILLES (`disposition.en_tableau` d'un écran rendu : `nom`, la première colonne ;
 *  `colonnes`, une par partie) : le tableau de la charte, une rangée par case. Chaque case se dessine comme partout
 *  (`caseDeRoute`) et se lit de même ; seules ses cellules se rangent en colonnes (`rangerLesColonnes`), le nom d'une
 *  partie écrit une fois, en tête de sa colonne. Un titre quand le bloc change. `dessin` : ce qui dessine une case, celui
 *  de la fiche (`casesDeLaFiche`). */
function listeEnTableau(cases, t, dessin) {
  const tete = `<span class="liste-tete">${echapper(t.nom)}</span>${t.colonnes.map((c) => `<span class="liste-tete">${echapper(c.libelle)}</span>`).join("")}`;
  const blocs = [];
  cases.forEach((c) => {
    if (!blocs.length || blocs[blocs.length - 1].bloc !== c.bloc) blocs.push({ bloc: c.bloc, cases: [] });
    blocs[blocs.length - 1].cases.push(c);
  });
  return blocs.map((b) => `${b.bloc ? `<h3 class="bloc-titre">${echapper(b.bloc)}</h3>` : ""}
    <div class="liste-cases">${tete}${b.cases.map(dessin).join("")}</div>`).join("");
}

/** Range chaque partie d'une liste en tableau (`t`) dans sa colonne, et pose une cellule vide là où une rangée n'a pas la
 *  partie : les traits entre les rangées vont d'un bord à l'autre. */
function rangerLesColonnes(bloc, t) {
  if (!t) return;
  const cles = t.colonnes.map((c) => c.partie);
  bloc.querySelectorAll(".liste-cases").forEach((l) => l.style.setProperty("--colonnes", String(cles.length)));
  bloc.querySelectorAll(".liste-cases > .case").forEach((c) => {
    const parties = c.querySelector(":scope > .case-parties");
    if (!parties) return;
    cles.forEach((k, i) => {
      const p = parties.querySelector(`:scope > [data-partie="${CSS.escape(k)}"]`);
      if (p) p.style.gridColumn = String(i + 2);
      else {
        const vide = document.createElement("span");
        vide.className = "liste-vide";
        vide.style.gridColumn = String(i + 2);
        const suivante = cles.slice(i + 1).map((x) => parties.querySelector(`:scope > [data-partie="${CSS.escape(x)}"]`)).find(Boolean);
        parties.insertBefore(vide, suivante || null);
      }
    });
  });
}

/* ------------------------------------------------ une fiche que la route rend */

/** UN RANG QUI SE LIT, du dessin de toute liste : son nom (`titre`), ce qu'on en sait (`dits`, du HTML, une ligne chacun),
 *  puis, au bord droit, `ou` (sa date). */
const rangQuiSeLit = ({ titre, dits, ou = "" }) => `<div class="rang"><div class="rang-infos"><b class="rang-nom">${echapper(titre)}</b>
  <div class="rang-dit">${dits.filter(Boolean).map((d) => `<div class="discret">${d}</div>`).join("")}</div></div>${
  ou ? `<div class="rang-ou discret">${echapper(ou)}</div>` : ""}</div>`;

/** L'HISTORIQUE D'UNE FICHE (`historique` de la route `fiche`) : replié, un rang par valeur de chaque case datée, en
 *  mots, celle d'aujourd'hui en gras. Rien quand aucune case n'a changé. */
function historiqueDeLaFiche(h) {
  if (!h || !h.length) return "";
  return `<details class="historique-fiche">
    <summary>${echapper(motDe("historique_titre"))} ${infoDuChamp(motDe("historique_fiche"))}</summary>
    <div class="rangs">${h.map((t) => t.valeurs.map((e) => rangQuiSeLit({ titre: t.libelle, ou: e.dit,
      dits: [`<span${e.en_vigueur ? ' class="apres"' : ""}>${echapper(e.valeur)}</span>`, e.note && echapper(e.note)] })).join("")).join("")}</div>
  </details>`;
}

/** LES CASES D'UNE FICHE RENDUE (`f`), dans l'ordre où la route les rend, chacune une case de route d'une chose qui existe
 *  (`caseDeRoute`, `modifiable`) : la grille de base, puis celles qu'elle place sous « Avancé », ouvert quand la route le
 *  dit (`avance_ouvert` : une case s'écarte du cas ordinaire), puis l'historique. */
function casesDeLaFiche(f, depart = {}, enTableau = null) {
  const dessin = (c) => caseDeRoute(modifiable(c, depart[c.cle]));
  // Un titre quand le bloc change (`bloc`, rendu par la route ; un bloc sans titre n'en pose pas). Des cases que la
  // route dit pareilles (`enTableau`) se rangent en tableau (`listeEnTableau`), dessinées de même.
  const de = (place) => {
    const cases = f.cases.filter((c) => c.place === place);
    if (enTableau) return cases.length ? listeEnTableau(cases, enTableau, dessin) : "";
    let bloc = null;
    return cases.map((c) => {
      const titre = c.bloc !== bloc && c.bloc ? `<h3 class="bloc-titre">${echapper(c.bloc)}</h3>` : "";
      bloc = c.bloc;
      return titre + dessin(c);
    }).join("");
  };
  // Les gestes de l'« Avancé » de la fiche (`avance`, rendus par la route) ont leur place dans le même tiroir que ses
  // cases avancées : `poserLaFiche` les y pose.
  return grilleDesCases(de("base"), de("avance"), f.avance_ouvert, "fiche-cases", f.avance ? "<div data-avance-gestes></div>" : "")
    + historiqueDeLaFiche(f.historique);
}

/** CE QUI DESSINE UNE FICHE RENDUE, sans ce qui change en tapant : ses cases, leurs parties et leurs choix. */
const dessinDeLaFiche = (f) => JSON.stringify(f.cases.map((c) => [c.cle, c.choix,
  (c.parties || []).map((p) => [p.cle, p.choix])]));

/** FAIT `dessiner` SANS QUE BOUGE À L'ÉCRAN la case de `cible` où l'on tape : ce qui se pose, se montre ou se cache
 *  au-dessus d'elle fait défiler la page d'autant. */
function sansBougerLaCase(cible, dessiner) {
  const haut = () => (cible.contains(document.activeElement) ? document.activeElement.getBoundingClientRect().top : null);
  const avant = haut();
  dessiner();
  const apres = haut();
  if (avant != null && apres != null) document.querySelector("main").scrollBy(0, apres - avant);
}

/** POSE DANS `cible` LA FICHE RENDUE `f` : la première fois, quand la route rend un autre dessin (d'autres cases, d'autres
 *  parties, d'autres choix), ou quand elle a récrit des cases (`reecrites` : elles montrent ce qu'elle rend),
 *  elle se dessine (ce qui est déjà tapé reste dans sa case, et le curseur aussi ; un oui-non garde pour pré-rempli sa
 *  valeur d'avant la saisie : `modifiable`) ; sinon, seuls changent ses fautes (`fautesDesCases`) et ce que le moteur dit
 *  sous chaque case. Un tiroir « Avancé » ouvert à la main le reste. */
function poserLaFiche(cible, f) {
  const reecrites = new Set(f.reecrites);
  // Chaque contrôle par sa case, sa rangée et sa partie.
  const controles = () => [...cible.querySelectorAll("[data-case]")].map((x) => {
    const c = x.closest(".case[data-cle]");
    const r = x.closest(".rangee");
    const p = x.closest("[data-partie]");
    return [`${c ? c.dataset.cle : ""}|${r ? [...r.parentElement.children].indexOf(r) : ""}|${p ? p.dataset.partie : ""}`, x];
  });
  if (!cible.dataset.posee || cible.dataset.dessin !== dessinDeLaFiche(f) || reecrites.size) {
    if (!cible.dataset.posee) cible.depart = Object.fromEntries(f.cases.map((c) => [c.cle, c.valeur]));
    cible.dataset.posee = "1";
    cible.dataset.dessin = dessinDeLaFiche(f);
    const tapees = new Map(controles());
    // Le plus proche : une case à parties en contient d'autres.
    const actif = controles().findLast(([, x]) => zoneDeLaCase(x) === document.activeElement || x.contains(document.activeElement));
    // La case où l'on tape garde son curseur.
    const tapee = actif && zoneDeLaCase(actif[1]);
    const place = tapee && { debut: tapee.selectionStart, fin: tapee.selectionEnd };
    // Une section par catégorie (`categories`, rendues par la route), sous son nom quand elle en a un : ses cases, son
    // « Avancé », l'historique de ses valeurs datées.
    const avances = () => [...cible.querySelectorAll(":scope > section")].map((s) => s.querySelector(":scope > details.e-avance"));
    // Ouvert ou fermé à la main (autrement que la route ne l'a posé, `dela_route`), il le reste.
    const alaMain = avances().map((d) => (d && d.dataset.delaRoute !== undefined && String(d.open) !== d.dataset.delaRoute ? d.open : null));
    cible.innerHTML = f.categories.map((k) => {
      const cases = f.cases.filter((c) => k.cases.includes(c.cle));
      const historique = (f.historique || []).filter((h) => k.cases.includes(h.champ));
      return `<section${k.nom ? ` data-categorie="${echapper(k.nom)}"` : ""}>${k.nom ? `<h2>${echapper(k.nom)}</h2>` : ""}${casesDeLaFiche(
        { cases, historique, avance_ouvert: k.avance_ouvert, avance: k.avance }, cible.depart)}</section>`;
    }).join("");
    avances().forEach((d, i) => {
      if (!d) return;
      d.dataset.delaRoute = String(d.open);
      if (alaMain[i] != null) d.open = alaMain[i];
    });
    controles().forEach(([k, x]) => {
      const t = tapees.get(k);
      if (!t || reecrites.has(k.split("|")[0])) return;
      if (x.isContentEditable) x.innerHTML = t.innerHTML;
      else if (x.type === "checkbox") x.checked = t.checked;
      else if (x.tagName === "INPUT" || x.tagName === "SELECT" || x.tagName === "TEXTAREA") x.value = t.value;
    });
    cible.querySelectorAll(".case-parties").forEach(montrerLesPartiesOuvertes);
    brancherLesCases(cible);
    // Les gestes de son « Avancé », dans son tiroir, posés comme tout écran rendu ; après un geste, ce que la page de la
    // fiche dit (`apresUnGeste`).
    cible.querySelectorAll(":scope > section").forEach((s, i) => {
      const lieu = s.querySelector("[data-avance-gestes]");
      if (lieu) poserLEcranRendu(lieu, f.categories[i].avance, cible.apresUnGeste);
    });
    const garde = actif ? controles().find(([k]) => k === actif[0]) : null;
    if (garde) {
      const zone = zoneDeLaCase(garde[1]);
      zone.focus({ preventScroll: true });
      if (place.debut != null) zone.setSelectionRange(place.debut, place.fin);
    }
  } else {
    f.cases.forEach((c) => {
      const d = cible.querySelector(`.case[data-cle="${CSS.escape(c.cle)}"] > [data-dits]`);
      if (d) d.innerHTML = ditsDe(c);
    });
  }
  fautesDesCases(cible, f.cases);
}
