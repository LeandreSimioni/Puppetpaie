/* L'état des engagements du mois (`etat-par-engagement`) : ses trois carrés, ses pièces, ses versions, le non actif, et
   les boîtes qu'il ouvre (la DPAE, l'avertissement d'une modification). La carte qui les montre est `js/carte.js`.

   L'état est celui des engagements enregistrés : un engagement qu'on vient d'ajouter n'en a pas encore, et sa carte n'en
   montre pas. Les carrés, leurs phrases et leurs gestes viennent du moteur ; un clic ouvre l'envoi que le moteur nomme,
   rien ne part d'un clic sans sa boîte. */
"use strict";

let ETATS_ENGAGEMENTS = null;      // les lignes d'`etat-par-engagement`, par identité d'engagement ; null = pas lu
let ETATS_REFUS = null;            // son refus (`refusDe`), quand `etat-par-engagement` a refusé ; null sinon

/* LES TROIS CARRÉS DE LA LIGNE VALIDÉE : DPAE, Contrat, Documents. Le moteur
   rend chacun (`etat-par-engagement`, `carres`) : son nom, sa couleur, ce qui
   reste en un mot, sa phrase et le geste qu'ouvre un clic. La page les
   dessine ; un carré qui a un geste est un bouton, sauf sur la carte d'un
   engagement validé, qui s'ouvre toute entière sur son détail. */

/** Le bandeau d'une ligne : un carré par acte. Sur la carte ouverte (`pieces`), un carré qui a des pièces parties le dit
 *  par son lien (`lien` : « DPAE partie », « Contrat signé »), à la place de son nom, et ce lien ouvre ses pièces ; ce qui
 *  lui reste (`reste`) ouvre alors son geste. */
function bandeauEtats(ligne, gestes = true, pieces = false) {
  return `<div class="etats-actes">` + ligne.carres.map((c, i) => {
    const clic = gestes && !!c.action;
    const classe = c.coupee ? "en-attente" : c.couleur;
    const titre = `title="${echapper(c.phrase + (clic ? " — " + c.action.libelle : ""))}"`;
    const geste = `data-carre="${i}" tabindex="0" role="button"`;
    if (pieces && c.lien) {
      const reste = c.reste ? ` <span class="reste${clic ? " cliquable" : ""}"${clic ? ` ${geste}` : ""}>${echapper(c.reste)}</span>` : "";
      return `<span class="etat-acte ${classe}" ${titre}><i class="carre"></i><button type="button" class="lien v-pieces" data-acte="${
        echapper(c.cle)}">${echapper(c.lien)}</button>${reste}</span>`;
    }
    return `<span class="etat-acte ${classe}${clic ? " cliquable" : ""}"
        ${clic ? geste : ""} ${titre}>
      <i class="carre"></i>${echapper(c.nom)}${c.reste ? ` <span class="reste">${echapper(c.reste)}</span>` : ""}</span>`;
  }).join("") + `</div>`;
}

/** Le clic sur un carré (ou sur ce qui lui reste, quand son lien ouvre ses pièces) : le geste que le moteur lui donne.
 *  Le contrat ou l'avenant parti et pas revenu se note signé d'un clic, et le message permet de revenir. */
function brancherRecu(div) {
  div.querySelectorAll(".cliquable[data-carre]").forEach((s) => {
    const agir = (ev) => {
      ev.preventDefault();
      ev.stopPropagation();
      const ligne = (s.closest(".engagement") || div)._ligne;
      const c = ligne && ligne.carres[+s.dataset.carre];
      if (!c || !c.action) return;
      const mois = document.getElementById("mois").value;
      ouvrirGeste(c.action, mois);
    };
    s.onclick = agir;
    s.onkeydown = (ev) => { if (ev.key === "Enter" || ev.key === " ") agir(ev); };
  });
}

/** « Reçu signé » (`contrat-recu`) du contrat, ou de l'avenant que la charge
 *  nomme (`avenant`). Le message est la phrase du moteur. */
async function noterRecu(mois, charge) {
  let r;
  try {
    r = await api("contrat-recu", charge);
  } catch (e) { dire(e, "erreur"); return; }
  await dessinerEtatsDesEngagements(mois);
  await rafraichirActions();
  dire(r.phrase);
}

/** LES PIÈCES PARTIES, telles que `pieces-parties` les rend : chacune son geste quand son fichier est là (`ouvrir`), la
 *  phrase qui dit qu'il n'y est plus sinon ; `vide` : ce qui se dit sans pièce. Le seul dessin de ces pièces. */
function listeDesPieces(pieces, vide) {
  return pieces.length
    ? `<ul class="liste-pieces">${pieces.map((p, i) => `<li>
        <span><b>${echapper(p.quoi)}</b> — ${echapper(p.quand_dit)}
          ${p.absente ? `<br><span class="discret">${echapper(p.absente)}</span>` : ""}</span>
        ${p.ouvrir ? `<button class="${classeDuGeste(p.ouvrir)} p-ouvrir" data-i="${i}">${echapper(p.ouvrir.libelle)}</button>` : ""}
      </li>`).join("")}</ul>`
    : vide ? `<p class="discret">${echapper(vide)}</p>` : "";
}
/** Le geste de chaque pièce dessinée par `listeDesPieces` : le moteur rend son chemin, la fenêtre l'ouvre. */
function brancherLesPieces(pieces, mois) {
  document.querySelectorAll(".p-ouvrir").forEach((b) => {
    b.onclick = () => ouvrirGeste(pieces[+b.dataset.i].ouvrir, mois);
  });
}

/** Les pièces parties d'un engagement pour un acte (`dpae`, `contrat-signature` : la clé de son carré). */
async function boitePieces(ligne, acte) {
  const mois = document.getElementById("mois").value;
  let r, lu;
  try {
    r = await api("pieces-parties", { salarie: ligne.salarie, numero: ligne.numero });
    lu = await api("etat-par-engagement", { mois, detail: ligne.engagement });
  } catch (e) { dire(e, "erreur"); return; }
  // Le moteur rend, avec les carrés de l'engagement ouvert (`detail` ; `carres[].pieces`), ce que le détail montre : la
  // phrase sans pièce, l'encart d'un contrat qui n'est plus le bon, et les gestes.
  // Le carré d'un acte qui a des pièces (la DPAE, la signature du contrat) les porte toujours.
  const sienne = lu.engagements.find((l) => l.salarie === ligne.salarie && l.bornes?.du === ligne.bornes?.du) || ligne;
  const carre = sienne.carres.find((c) => c.cle === acte);
  const montre = carre.pieces;
  const titre = carre.titre;
  const pieces = acte === "dpae" ? r.dpae : r.contrat;
  const liste = listeDesPieces(pieces, montre.vide);
  ouvrirBoite(`
    <h3>${echapper([titre, ligne.nom].filter(Boolean).join(" — "))}</h3>
    <p class="discret">${echapper([pourQuoi(ligne), ligne.periode_dit].filter(Boolean).join(", "))}</p>
    ${carre.phrase ? `<p>${echapper(carre.phrase)}</p>` : ""}
    ${montre.encart ? `<div class="encart attention"><b>${echapper(montre.encart.titre)}</b>
      ${echapper(montre.encart.texte)}</div>` : ""}
    ${liste}
    <div class="actions">
      <button class="secondaire" onclick="fermerBoite()">Fermer</button>
      ${montre.gestes.map((g, i) => `<button class="${classeDuGeste(g)} p-geste" data-i="${i}"
        ${g.titre ? `title="${echapper(g.titre)}"` : ""}>${echapper(g.libelle)}</button>`).join("")}
    </div>`);
  document.querySelectorAll(".p-geste").forEach((b) => {
    const a = montre.gestes[+b.dataset.i].action;
    b.onclick = () => {
      fermerBoite();
      ouvrirGeste(a, mois);
    };
  });
  brancherLesPieces(pieces, mois);
}

/** Lit `etat-par-engagement` et le pose sur les cartes (`peindreEtats`, `js/carte.js`). Un refus se dit, et chaque
 *  carte écrite le redit à la place de ses gestes. */
async function dessinerEtatsDesEngagements(mois) {
  if (!mois) { ETATS_ENGAGEMENTS = null; ETATS_REFUS = null; peindreEtats(); return; }
  try {
    const r = await api("etat-par-engagement", { mois });
    ETATS_ENGAGEMENTS = new Map();
    r.engagements.forEach((l) => { ETATS_ENGAGEMENTS.set(JSON.stringify(l.engagement), l); });
    ETATS_REFUS = null;
    peindreNonActifs(r.non_actifs);
  } catch (e) {
    ETATS_ENGAGEMENTS = null;
    ETATS_REFUS = e;
    dire(e, "erreur");
  }
  peindreEtats();
}

/* UN ENGAGEMENT MODIFIÉ APRÈS UN ENVOI : la ligne que le moteur écrit (« Modifié le 12/11, après l'envoi du contrat »,
 * `versions.phrase` d'`etat-par-engagement`) ouvre la frise de ses versions. Jamais modifié après un envoi : rien. */
function versionsDe(ligne) {
  return ligne && ligne.versions
    ? `<button class="lien carte-versions">${echapper(ligne.versions.phrase)}</button>` : "";
}

/** La frise : par version, sa date, ce qui a changé depuis la précédente, et ce qui est parti sur elle. */
function boiteFrise(ligne) {
  const vs = ligne.versions.versions;
  ouvrirBoite(`
    <h3>${echapper(ligne.nom)}</h3>
    <p class="discret">${echapper([pourQuoi(ligne), ligne.periode_dit].filter(Boolean).join(", "))}</p>
    <ol class="frise">${vs.map((v) => `
      <li>
        <b>${echapper(v.titre_dit)}</b> <span class="discret">— ${echapper(v.jour_dit)}</span>
        ${v.changements.length ? `<ul class="frise-changements">${v.changements.map((c) =>
          `<li>${echapper(c)}</li>`).join("")}</ul>` : ""}
        ${v.partis_dit ? `<p class="frise-partis">${echapper(v.partis_dit)}</p>` : ""}
      </li>`).join("")}
    </ol>
    <div class="actions"><button class="secondaire" onclick="fermerBoite()">Fermer</button></div>`);
}

/** L'avertissement du moteur (`retirer-engagement`) : sa phrase, et le choix qu'il nomme : rendre l'engagement non
 *  actif, ou le garder. */
function boiteNonActif(a) {
  return new Promise((resoudre) => {
    ouvrirBoite(`
      <h3>${echapper(a.titre)}</h3>
      <div class="encart attention">${echapper(a.phrase)}</div>
      <div class="actions">
        <button class="secondaire" id="r-garder">${echapper(a.garder)}</button>
        <button class="primaire" id="r-non-actif">${echapper(a.confirmer)}</button>
      </div>`, () => resoudre(false));
    document.getElementById("r-garder").onclick = () => { fermerBoite(); resoudre(false); };
    document.getElementById("r-non-actif").onclick = () => { resoudre(true); fermerBoite(); };
  });
}

/** Les engagements non actifs du mois (`etat-par-engagement`, `non_actifs`) : une
 *  carte qui se lit, qui ne s'ouvre pas, et ce que leur désactivation rend à faire. */
function peindreNonActifs(liste) {
  const cible = document.getElementById("engagements");
  if (!cible) return;
  cible.querySelectorAll(".engagement-non-actif").forEach((d) => d.remove());
  liste.forEach((n) => {
    const d = document.createElement("div");
    d.className = "engagement-non-actif";
    d.innerHTML = `<div class="na-ligne">
        <span><b>${echapper(n.nom)}</b>
          <span class="discret">· ${echapper(n.dit)}</span></span>
        <span class="mot-etat" title="${echapper(n.non_actif_dit)}">${echapper(n.mot)}</span>
      </div>
      ${n.a_faire?.length ? `<div class="etats-actes">${n.a_faire.map((x) =>
        `<span class="etat-acte orange"><i class="carre"></i>${echapper(x)}</span>`).join("")}</div>` : ""}`;
    cible.appendChild(d);
  });
}

/** L'avertissement du moteur : chaque engagement nommé une fois, une ligne par ce que le changement entraîne, et,
 *  quand un terme change dans le mois de la carte, d'où il vaut (`jour`) avec la case du jour et ce qu'elle montre
 *  d'abord (`jour_libelle`, `jour_propose`). Rend la réponse (`{jour}`) à la confirmation, `null` à « Annuler ». */
function boiteAvertissement(a) {
  return new Promise((repondre) => {
    ouvrirBoite(`<h3>${echapper(a.titre)}</h3>
      ${a.engagements.map((e) => `<div class="encart attention"><b>${echapper(e.qui)}</b>
        ${e.consequences.length ? `<ul>${e.consequences.map((c) => `<li>${echapper(c)}</li>`).join("")}</ul>` : ""}</div>`).join("")}
      ${a.jour ? `<p>${echapper(a.jour)}</p>
        <label>${echapper(a.jour_libelle)} <input id="av-jour" class="jour-du-mois" type="text" inputmode="numeric"
          value="${echapper(a.jour_propose)}"></label>` : ""}
      <div class="actions">
        <button class="secondaire" id="av-non">${echapper(a.annuler)}</button>
        <button class="primaire" id="av-oui">${echapper(a.confirmer)}</button>
      </div>`, () => repondre(null));
    document.getElementById("av-non").onclick = () => fermerBoite();
    document.getElementById("av-oui").onclick = () => {
      const jour = document.getElementById("av-jour");
      repondre({ jour: jour && jour.value.trim() ? jour.value : null });
      fermerBoite();
    };
  });
}

/* LA BOÎTE DPAE, comme celle des signatures : une liste déroulante.
 * Chaque contrat du mois enregistré, une case ; cochée
 * d'avance si aucune DPAE n'est partie, ou si elle a été refusée. Un contrat
 * en cours depuis un mois précédent n'a pas de DPAE ce mois-ci : il se voit,
 * grisé, avec le mois où elle a été faite.
 *
 * LES EMBAUCHES COCHÉES SE DÉSIGNENT : le récapitulatif de dépôt habituel
 * (`boiteDepot`) écrit leur DPAE, ou reprend celle qui dit la même chose,
 * à côté du fichier complet du mois, jamais par-dessus. Écrire n'envoie rien ;
 * le dépôt reste le même geste, avec la même relecture et le même mot de passe. */
/** LES DÉPÔTS D'UNE EMBAUCHE (`dpae-partie`) : chacun en frise, sa pastille, son fichier et ses retours (la pièce de
 *  chacun s'ouvre) ; les gestes que la route rend (redemander le taux), et le retour à la boîte des DPAE. */
async function boiteDpaePartie(g) {
  let a;
  try {
    a = await api(g.route, g.charge);
  } catch (e) { dire(e, "erreur"); return; }
  const t = a.taux;
  ouvrirBoite(`
    <h3>${echapper(a.titre)}</h3>
    ${moisEnGros(a.retour.charge.mois)}
    ${friseDesDepots(a, `
      <li>
        <b>${echapper(t.titre)}</b> <span class="discret">— ${echapper(t.jour)}</span>${t.pastille ? ` ${pastilleDeLEtat(t.pastille)}` : ""}
        <div class="frise-gestes" id="dp-gestes">${boutonsDesGestes(t.gestes)}</div>
      </li>`)}
    <div class="actions">
      <button class="secondaire" id="dp-retour">${echapper(a.retour.libelle)}</button>
    </div>`);
  document.getElementById("dp-retour").onclick = () => boiteDpae(a.retour.charge.mois);
  brancherLesGestes(document.getElementById("dp-gestes"), t.gestes, { pardessus: true }, (r) => dire(r.phrase, "envoye"));
  brancherLaFrise(a);
}

/** LES DOCUMENTS D'UN SALARIÉ PARTIS POUR UN MOIS (`documents-partis`) : chaque envoi en frise, chaque fichier
 *  s'ouvre ; le retour à la boîte des documents. */
async function boiteDocumentsPartis(g) {
  let a;
  try {
    a = await api(g.route, g.charge);
  } catch (e) { dire(e, "erreur"); return; }
  ouvrirBoite(`
    <h3>${echapper(a.titre)}</h3>
    ${moisEnGros(a.mois)}
    ${friseDesDepots(a)}
    <div class="actions"><button class="secondaire" id="dp-retour">${echapper(a.retour.libelle)}</button></div>`);
  document.getElementById("dp-retour").onclick = () => boiteEnvoi(a.retour.charge.mois);
  brancherLaFrise(a);
}

/** LES DSN PARTIES D'UN MOIS (`dsn-partie`) : son échéance, le jour où elle se dépose si ce n'est pas encore le cas,
 *  et chacun de ses dépôts en frise. */
async function boiteDsnPartie(g) {
  let a;
  try {
    a = await api(g.route, g.charge);
  } catch (e) { dire(e, "erreur"); return; }
  ouvrirBoite(`
    <h3>${echapper(a.titre)}</h3>
    ${moisEnGros(a.mois)}
    <p>${echapper(a.echeance)}${a.a_partir_du ? ` ${echapper(a.a_partir_du)}` : ""}</p>
    ${friseDesDepots(a)}
    <div class="actions"><button class="secondaire" onclick="fermerBoite()">Fermer</button></div>`);
  brancherLaFrise(a);
}

/** La frise des dépôts que rend une route (`depots`, `depots_dit`) : chacun, sa pastille et celles de ses retours, le
 *  bouton de son fichier et de la pièce de chaque retour ; `fin` : une étape de plus, en dernier. */
function friseDesDepots(a, fin = "") {
  let v = 0;
  // Une pièce : ce qu'elle est, son nom (qui l'ouvre, s'il y a de quoi), sa pastille.
  const piece = (p) => {
    const nom = p.ouvrir ? `<a href="#" class="lien" data-v="${v++}">${echapper(p.nom)}</a>`
      : p.chemin ? `<a href="#" class="lien" data-piece="${echapper(p.chemin)}">${echapper(p.nom)}</a>`
      : echapper(p.nom);
    return `<div class="frise-papier">${p.dit ? `<span class="discret">${echapper(p.dit)}</span> ` : ""}${nom}${p.pastille ? ` ${pastilleDeLEtat(p.pastille)}` : ""}</div>`;
  };
  return `
    ${a.depots_dit ? `<p class="discret">${echapper(a.depots_dit)}</p>` : ""}
    <ol class="frise">${a.depots.map((d) => `
      <li>
        <b>${echapper(d.titre)}</b> <span class="discret">— ${echapper(d.jour)}</span> ${pastilleDeLEtat(d.pastille)}
        ${d.pieces.map(piece).join("")}
      </li>`).join("")}${fin}
    </ol>`;
}

/** Branche la frise de `friseDesDepots` : le fichier d'un dépôt, la pièce d'un retour. */
function brancherLaFrise(a) {
  // Dans l'ordre où `friseDesDepots` les numérote.
  const fichiers = a.depots.flatMap((d) => d.pieces).filter((p) => p.ouvrir).map((p) => p.ouvrir);
  document.querySelectorAll("#boite [data-piece]").forEach((b) => { b.onclick = (ev) => { ev.preventDefault(); ouvrirEtDire(b.dataset.piece); }; });
  document.querySelectorAll("#boite [data-v]").forEach((b) => {
    const x = fichiers[+b.dataset.v];
    b.onclick = async (ev) => {
      ev.preventDefault();
      const rendre = occupe(b, "…");
      try {
        const r = await api(x.route, x.charge);
        rendre();
        if (r.chemin) await ouvrirEtDire(r.chemin);
      } catch (e) { rendre(); dire(e, "erreur"); }
    };
  });
}

async function boiteDpae(mois) {
  if (!mois) return;
  let r;
  try {
    r = await api("etat-par-engagement", { mois });
  } catch (e) {
    // Un mois sans engagement rend une liste vide (plus bas) ; un refus est un refus, et il se dit tel quel.
    dire(e, "erreur");
    return;
  }
  const lignes = r.engagements;
  if (!lignes.length) { dire(r.phrase); return; }
  // Le moteur dit, par engagement (`dpae_choix`), s'il se coche, s'il est coché
  // d'avance, son état en mots, sa couleur et ce qu'il ajoute coché (`part`) ; et
  // le geste qui envoie (`dpae_envoyer`), aucun quand rien ne se coche.
  const g = r.dpae_envoyer;

  ouvrirBoite(`
    <h3>${echapper(r.dpae_titre)}</h3>
    ${moisEnGros(mois)}
    <p class="note">${echapper(r.dpae_note)}</p>
    <div class="liste-choix">
      ${lignes.map((l, i) => {
        const e = l.etats.dpae;
        const c = l.dpae_choix;
        const etat = `<br>${pastilleDeLEtat({ couleur: c.couleur, mots: c.phrase })}`;
        // Ce qui ne se coche pas n'a pas de case ; grisé, sauf ce qui est parti (il s'ouvre).
        return `<label class="choix ${c.cochable || c.parti ? "" : "grise"}">
          ${c.cochable ? `<input type="checkbox" class="d-qui" data-i="${i}" ${c.cochee ? "checked" : ""}>` : ""}
          <span><b>${echapper(l.nom)}</b> — ${echapper(l.embauche_dit)}${l.numero_dit
              ? ` <span class="discret">(${echapper(l.numero_dit)})</span>` : ""}
            ${etat}
            ${c.parti ? `<button class="lien d-parti" data-i="${i}">${echapper(c.parti.libelle)}</button>` : ""}
            ${e.date_changee ? `<br><span class="note">${echapper(e.date_changee.phrase)}</span>` : ""}</span></label>`;
      }).join("")}
    </div>
    ${r.dpae_heure ? `<p class="note">${echapper(r.dpae_heure)}</p>` : ""}
    <div class="actions">
      <button class="secondaire" onclick="fermerBoite()">Fermer</button>
      ${g ? `<button class="primaire" id="d-ecrire">${echapper(g.libelle)}</button>` : ""}
    </div>`);
  // CE QUI EST PARTI POUR UNE EMBAUCHE (`parti`, le geste de la route) : la boîte de ses dépôts, par-dessus celle-ci.
  document.querySelectorAll(".d-parti").forEach((b) => {
    b.onclick = (ev) => { ev.preventDefault(); boiteDpaePartie(lignes[+b.dataset.i].dpae_choix.parti); };
  });
  if (!g) return;

  // Le bouton dit le geste tant qu'une embauche est cochée, la phrase du moteur sinon.
  const bouton = document.getElementById("d-ecrire");
  const parts = () => [...document.querySelectorAll(".d-qui:checked")].map((c) => lignes[+c.dataset.i].dpae_choix.part);
  const majBouton = () => {
    const n = parts().length;
    bouton.disabled = !n;
    bouton.textContent = n ? g.libelle : r.dpae_rien;
  };
  document.querySelectorAll(".d-qui").forEach((c) => { c.onchange = majBouton; });
  majBouton();
  bouton.onclick = async () => {
    const choisies = parts();
    if (!choisies.length) return;
    const rendre = occupe(bouton);
    await ouvrirGeste({ ...g, charge: { ...g.charge, engagements: choisies } }, mois);
    rendre();
  };
}
