/* Ce qui part : les étapes du mois, et les boîtes qui déposent, envoient et font signer. */
"use strict";

/* =======================================================================
   LES ÉTAPES DU MOIS
   =======================================================================
   Le moteur rend (`etat-du-mois`) les colonnes du mois et, étape par étape
   (DPAE, Contrats, DSN, Documents), les groupes à dessiner : chacun son état
   (`fait`, `a_faire`, `en_attente`, `refuse`), les colonnes qu'il couvre, ce
   qu'il écrit (`compte_texte` en gras, `quoi`, `echeance.court`) et le geste
   qu'ouvre un clic. La page en fait des cases alignées sur les colonnes — la
   première, la grande, porte ce qui est fait ; ce qui reste sort à côté — et
   relie les cases d'une étape à la suivante par des traits droits (l'arbre).
   Elle ne choisit ni une couleur hors de l'état, ni une phrase, ni un geste.

   RIEN NE PART D'UN CLIC : une case ouvre un récapitulatif, qui demande le
   mot de passe DU LOGICIEL, jamais celui de l'organisme (le moteur va le
   chercher lui-même au coffre). C'est le moteur qui refuse un acte, et lui
   seul : un garde-fou posé dans un front se contourne par l'autre.
*/

/** LES VUES D'UNE ROUTE QUI EN A DEUX : la boîte de chacune, que l'action nomme (`vue`, `etapes::VueDuGeste`). */
const VUES_DU_GESTE = {
  "embauches-a-choisir": (action) => boiteDpae(action.charge.mois),
  "depot": (action) => boiteDepot(action.charge, { testerDabord: !!action.tester }),
  "contrats-a-envoyer": (action) => boiteSignature(action.charge),
};

/** Le geste d'un groupe ou d'un carré : la boîte de la route que le moteur nomme (`route`, avec sa `charge` ; `puis` :
 *  l'acte qui suit), ou de la vue qu'il nomme quand la route en a deux (`vue`). Un dossier à ouvrir porte son `chemin`.
 *  `sur` : le rappel dont vient le geste (la fin de contrat à compléter : son `objet`). */
function ouvrirGeste(action, mois, sur) {
  if (!action) return;
  if (action.chemin) return ouvrirEtDire(action.chemin, action.phrase, true);
  const c = action.charge;
  const m = c.mois || mois;
  switch (action.route) {
    case "depot-apercu":
    case "signature-apercu":
      return VUES_DU_GESTE[action.vue](action);
    case "envoi-apercu": return boiteEnvoi(m);
    case "historique-mois": return ouvrirMoisHistorique(m);
    // Une pièce partie dont le fichier manque : la route la refait et rend son chemin, qui s'ouvre.
    case "piece-partie": return api(action.route, c).then((r) => ouvrirEtDire(r.chemin), (e) => dire(e, "erreur"));
    case "contrat-recu": return noterRecu(m, c);
    case "avenant-apercu": return boiteAvenant(m, c.salarie, c.debut, c.numero);
    // La carte du contrat, sur la première case qui manque (`objet.a_saisir`) ; elle s'écrit par `puis`.
    case "saisie": {
      const f = sur.objet;
      return f.a_saisir.length ? allerALaCase({ ...f, mois: f.mois || m }, f.a_saisir[0].champ) : null;
    }
    case "etat-du-mois": return null;   // le mois, déjà ouvert
    case "cloture": return boiteCloture(action);
    case "export-compta": return lancerExportCompta(c.annee);
  }
}

/** La classe d'une case : la couleur que le moteur donne au groupe (`couleur`) ; une attente se dessine en deux moitiés. */
const classeDeCase = (g) => g.coupee ? "en-attente" : g.couleur;

/** Les colonnes déjà dessinées pour un mois : une colonne qui apparaît entre en glissant. */
const COLONNES_VUES = new Map();

/** Une case : un groupe d'une étape (`k`, son rang), placé sur ses colonnes. */
function dessinerCase(et, k, g, colonnes, neuves, gestes) {
  const de = colonnes.indexOf(g.colonnes[0]) + 1;
  const a = colonnes.indexOf(g.colonnes[g.colonnes.length - 1]) + 2;
  const classe = classeDeCase(g);
  const fini = g.etat === "fait";
  const cote = g.colonnes[0] !== colonnes[0];
  const neuf = g.colonnes.some((c) => neuves.has(c));
  const ech = g.echeance && g.echeance.court;
  const titre = [g.phrase || et.nom, et.phrase].filter(Boolean).join(" — ");
  let bouton = "";
  if (g.action) {
    gestes.push(g.action);
    bouton = `data-geste="${gestes.length - 1}" tabindex="0" role="button"`;
  }
  const quoi = `<span class="quoi">${g.compte_texte
    ? `<span class="compte">${echapper(g.compte_texte)}</span> ` : ""}${echapper(g.quoi)}</span>`;
  const limite = ech ? `<span class="ech">${echapper(ech)}</span>` : "";
  const corps = g.coupee ? `
      <span class="moitie faite"><span class="etape-rond">✓</span>${cote ? "" : `<b>${echapper(et.nom)}</b>`}</span>
      <span class="moitie attend"><span class="kase-texte">${quoi}${limite}</span></span>` : `
      <span class="etape-rond">${fini ? "✓" : k + 1}</span>
      <span class="kase-texte">
        <span class="ligne1"><b>${echapper(et.nom)}</b></span>${fini && !g.quoi ? "" : quoi}${limite}
      </span>`;
  return `<div class="kase ${classe}${cote ? " cote" : ""}${neuf ? " neuf" : ""}${bouton ? " cliquable" : ""}"
      data-k="${k}" style="grid-column:${de} / ${a}" title="${echapper(titre)}" ${bouton}>${corps}</div>`;
}

/* -------------------------------------------- le panneau des quatre étapes */
async function dessinerActions(mois) {
  const cible = document.getElementById("actions-mois");
  if (!mois) { cible.innerHTML = ""; return; }
  cible.innerHTML = `<p class="discret">Lecture…</p>`;
  let e;
  try {
    e = await api("etat-du-mois", { mois });
  } catch (err) {
    cible.innerHTML = `<p class="discret">${htmlDuRefus(err)}</p>`;
    return;
  }
  const colonnes = e.colonnes.length ? e.colonnes : ["G"];
  const vues = COLONNES_VUES.get(mois);
  const neuves = new Set(vues ? colonnes.filter((c) => !vues.includes(c)) : []);
  COLONNES_VUES.set(mois, colonnes);
  const gabarit = colonnes.map((c, i) => i === 0 ? "minmax(0, 1.4fr)" : "minmax(0, 1fr)").join(" ");
  const gestes = [];
  const rangees = e.etapes.map((et, k) => {
    const cases = et.groupes.map((g) => dessinerCase(et, k, g, colonnes, neuves, gestes)).join("");
    return `<li class="rangee"><div class="kases" style="grid-template-columns:${gabarit}">${cases}</div></li>`;
  }).join("");
  cible.innerHTML = `<ol class="etapes">${rangees}<svg class="arbre" aria-hidden="true"></svg></ol>`;
  dessinerOuEnEst(e, mois);

  cible.querySelectorAll("[data-geste]").forEach((d) => {
    const ouvrir = (ev) => { ev.preventDefault(); ouvrirGeste(gestes[Number(d.dataset.geste)], mois); };
    d.addEventListener("click", ouvrir);
    if (d.getAttribute("role") === "button") {
      d.addEventListener("keydown", (ev) => { if (ev.key === "Enter" || ev.key === " ") ouvrir(ev); });
    }
  });
  dessinerArbre(cible.querySelector(".etapes"));
  if (!dessinerActions.observe) {
    // L'arbre suit la largeur du panneau (fenêtre redimensionnée, colonne qui réapparaît).
    dessinerActions.observe = new ResizeObserver(() => dessinerArbre(cible.querySelector(".etapes")));
    dessinerActions.observe.observe(cible);
  }
}

/* L'ARBRE : un trait droit relie une case d'une étape à une case de la suivante. Chaque case du haut a le sien vers le
 * bas si son milieu tombe dans une case ; chaque case du bas qu'aucun trait n'atteint a le sien vers le haut. Un trait
 * est orange si ses deux bouts restent à faire (le rouge compte comme l'orange, l'attente aussi), vert sinon. */
function dessinerArbre(liste) {
  const svg = liste && liste.querySelector(".arbre");
  if (!svg) return;
  const base = liste.getBoundingClientRect();
  if (!base.width) return;
  const rangs = [...new Set([...liste.querySelectorAll(".kase")].map((el) => el.dataset.k))];
  const boites = (k) => [...liste.querySelectorAll(`.kase[data-k="${k}"]`)].map((el) => {
    // Le trait d'une case coupée tombe dans sa moitié qui attend.
    const r = el.getBoundingClientRect();
    const attend = el.querySelector(".moitie.attend");
    const a = attend ? attend.getBoundingClientRect() : r;
    return { el, r, x: a.left + a.width / 2 };
  });
  const ouvert = (el) => !el.classList.contains("vert") && !el.classList.contains("gris");
  const couleur = (h, b) => ouvert(h) && ouvert(b) ? "orange" : "vert";
  const traits = [];
  for (let i = 0; i < rangs.length - 1; i++) {
    const dessus = boites(rangs[i]), dessous = boites(rangs[i + 1]);
    const dedans = (x, b) => x >= b.r.left && x <= b.r.right;
    dessous.forEach((d) => {
      const haut = dessus.find((h) => dedans(d.x, h));
      const deja = dessus.some((h) => dedans(h.x, d));
      if (haut && !deja) traits.push({ c: couleur(haut.el, d.el), x: d.x, y1: haut.r.bottom, y2: d.r.top });
    });
    dessus.forEach((h) => {
      const bas = dessous.find((d) => dedans(h.x, d));
      if (bas) traits.push({ c: couleur(h.el, bas.el), x: h.x, y1: h.r.bottom, y2: bas.r.top });
    });
  }
  const ordre = { vert: 1, orange: 2 };
  svg.innerHTML = traits.sort((a, b) => ordre[a.c] - ordre[b.c]).map((t) =>
    `<path class="${t.c}" d="M${t.x - base.left},${t.y1 - base.top} V${t.y2 - base.top}"/>`).join("");
}

/* Ce qu'il faut relire après avoir déposé ou envoyé : l'état du mois affiché, l'état de chaque engagement, et ses
 * chiffres (un acte peut refaire une paie : le taux de PAS revenu avec la DPAE), lus dans la même lecture du mois.
 * Les chiffres ne s'attendent pas : appelée pendant un enregistrement, l'aperçu prend son tour après lui. */
async function rafraichirActions() {
  const mois = document.getElementById("mois").value;
  await dessinerActions(mois);
  await dessinerEtatsDesEngagements(mois);
  if (mois && toutEstEcrit()) lireLeMois(mois).then((lu) => calculerApercu(lu.lectures.apercu)).catch((e) => dire(e, "erreur"));
}

/* ---------------------------------------- le récapitulatif d'un dépôt */

/** CE QUE LA DSN DÉCLARE, contrat par contrat, LU DANS LE FICHIER
 *  (ce que l'utilisateur veut voir et vérifier : que tous les contrats sont dans la DSN). Comparé aux contrats
 *  saisis du mois : un contrat absent du fichier, ou que l'engagement dit
 *  autrement, se dit en tête. */
function recapitulatifDsn(r) {
  if (!r) return "";
  if (r.erreur) return `<div class="encart attention"><b>Récapitulatif illisible</b>
    ${echapper(r.erreur)}</div>`;
  // Un nombre du fichier, à la française ; une correction le signe d'un vrai
  // moins (« −184 h » : ce qui s'ajoute à ce qui a déjà été déclaré).
  const signe = (x) => String(x).replace(/^-/, "−");
  const lignes = r.salaries.map((s) => s.contrats.map((c, i) => `
    <tr class="${c.ecarts.length ? "ecart" : ""}${c.correction ? " correction" : ""}">
      <td>${i === 0 ? `<b>${echapper(s.nom)}</b> ${echapper(s.prenoms)}` : ""}</td>
      <td>${echapper(c.numero)}</td>
      <td class="dates">${echapper(c.dates_dit)}</td>
      <td>${echapper(c.emploi)}</td>
      <td class="num">${echapper(c.activite_dit)}</td>
      <td class="num">${c.remunere && c.brut != null ? echapper(signe(euros(c.brut))) : "—"}</td>
      <td class="fin">${echapper(c.fin_dit)}</td>
    </tr>
    ${c.ecarts.length ? `<tr class="ecart"><td></td><td colspan="6">
      ${pastilleDeLEtat(c.pastille_ecarts)}</td></tr>` : ""}`).join("")).join("");
  return `
    <div class="encart ${ENCART_DE_COULEUR[r.couleur]}">
      <b>${echapper(r.titre)}</b> ${echapper(r.phrase)}
    </div>
    ${r.absents.length ? `<ul class="absents">${r.absents.map((x) =>
      `<li>${pastilleDeLEtat(x.pastille)} ${echapper(x.dit)}</li>`).join("")}</ul>` : ""}
    <table class="recap-dsn">
      <tr><th>Salarié</th><th>Contrat</th><th>Dates</th><th>Emploi</th>
        <th class="num">Activité</th><th class="num">Brut</th><th>Fin</th></tr>
      ${lignes}
    </table>`;
}

function corpsDsn(a) {
  const v = a.ordres;
  return `
    <p class="discret">${echapper(a.description)}</p>
    ${recapitulatifDsn(a.recapitulatif)}
    <details class="replie">
      <summary>${echapper(a.ordres_titre)}</summary>
      <div class="encart ${ENCART_DE_COULEUR[a.couleur_ordres]}">
      ${a.ordres_erreur ? `<p><b>${echapper(a.ordres_erreur)}</b></p>` : ""}
      ${v.length
        ? `<table class="ordres">
             <tr><th>À qui</th><th>Pour quoi</th><th class="nombre">Montant</th><th>Prélevé</th></tr>
             ${v.map((x) => `<tr>
               <td><b>${echapper(x.organisme)}</b></td>
               <td>${echapper(x.objet)}</td>
               <td class="nombre"><b>${echapper(euros(x.montant))}</b></td>
               <td title="${echapper(x.source)}">${echapper(x.quand)}</td></tr>
             ${x.credit ? `<tr class="credit"><td></td><td colspan="3">
               <div class="encart" title="${echapper(x.credit.source)}">
               <b>${echapper(x.credit.titre)}</b>
               ${echapper(x.credit.que_faire)}</div></td></tr>` : ""}`).join("")}
           </table>` : ""}
      ${echapper(a.ordres_phrase)}
      </div>
    </details>`;
}

function corpsDpae(a) {
  return `
    <p class="discret">${echapper(a.description)}</p>
    <table>
      <tr><th>Salarié</th><th>Contrat</th><th>Du</th><th>Au</th>
        <th>Trace d'envoi</th></tr>
      ${a.embauches.map((x) => `
        <tr>
          <td>${echapper(x.nom)}</td>
          <td>${x.type_contrat ? echapper(x.type_contrat) : ""}</td>
          <td>${echapper(jjmmaaaa(x.contrat.du))}</td>
          <td>${x.contrat.au ? echapper(jjmmaaaa(x.contrat.au))
                      : `<span class="discret">sans terme</span>`}</td>
          <td>${pastilleDeLEtat(x.pastille)}</td>
        </tr>`).join("")}
    </table>`;
}

/** LA DÉCLARATION SE DÉSIGNE, ELLE NE SE NOMME PAS PAR SON FICHIER : `charge`
 *  est ce que le moteur rend pour elle (`{quoi, mois, etablissement?,
 *  engagements?}`, ou le signalement écrit). Le moteur l'écrit ou la reprend
 *  (`depot-apercu`), et ce qu'il en dit se lit sous la barre. */
async function boiteDepot(charge, { testerDabord = false } = {}) {
  const quoi = charge.quoi;
  let a;
  try {
    a = await api("depot-apercu", charge);
  } catch (e) { dire(e, "erreur"); return; }
  const dit = [a.phrase, ...a.avertissements, ...a.informations].filter(Boolean);
  if (dit.length) direLesAvis(dit);
  rafraichirActions();

  ouvrirBoite(`
    <h3>${echapper(a.titre)}</h3>
    ${moisEnGros(a.mois)}
    ${quoi === "dsn" ? corpsDsn(a) : corpsDpae(a)}
    ${encarts(a.encarts)}
    <div id="d-bilan">${encartRepetition(a.repetition)}</div>
    ${noteFictive()}
    <div id="d-depots"></div>`);

  // LES DÉPÔTS QUE LA ROUTE OUVRE (`gestes`, le principal par son rang ; `sans_test`), et pourquoi le réel ne l'est
  // pas (`reel_ferme`) : chacun un geste de `deposer`, qui demande lui-même le mot de passe du réel (`faireLeGeste`).
  // Un geste qui ouvre une boîte (le renvoi, le réel sans test) l'ouvre par-dessus celle-ci.
  const poserLesDepots = (x) => {
    const el = document.getElementById("d-depots");
    if (!el) return;
    const gestes = [...x.gestes, ...(x.sans_test ? [x.sans_test] : [])];
    el.innerHTML = `
      <div class="actions">
        <button class="secondaire" onclick="fermerBoite()">Annuler</button>
        ${boutonsDesGestes(gestes, (g) => g !== x.sans_test)}
      </div>
      ${x.reel_ferme ? `<p class="discret">${echapper(x.reel_ferme)}</p>` : ""}
      ${x.sans_test ? `<p class="discret">${boutonsDesGestes(gestes, (g) => g === x.sans_test)}</p>` : ""}`;
    brancherLesGestes(el, gestes, enteteDuDepot, apresLeDepot);
  };
  // Le refus d'un réel déjà parti pour ce mois ouvre son avertissement ; le renvoi, voulu, repart avec `forcer` (le
  // mot de passe se redemande).
  const enteteDuDepot = {
    pardessus: true,
    refus: (e, g) => {
      if (!e.detail || e.detail.classe !== "DsnDejaDeposee") return false;
      boiteRenvoiDsn(e.message, () => faireLeGeste({ ...g, charge: { ...g.charge, forcer: true } }, enteteDuDepot, apresLeDepot));
      return true;
    },
  };
  const apresLeDepot = async (r) => {
    if (r.mode === "test") {
      // LE TEST GARDE LA BOÎTE OUVERTE : on attend son compte rendu, et le réel s'ouvre ici même, sans avoir à revenir.
      dire(r.phrase, "envoye");
      rafraichirActions();
      await attendreBilan();
      return;
    }
    fermerBoite();
    dire(r.phrase, "envoye");
    await rafraichirActions();
    suivreDepot(quoi, r.flux, r.mois);
  };
  // LE COMPTE RENDU DU TEST, ATTENDU DANS LA BOÎTE. Toutes les dix secondes,
  // cinq minutes au plus : il arrive le plus souvent dans la minute. Arrivé,
  // la boîte relit les dépôts que la route ouvre (conforme : le réel ; refusé :
  // toujours le test). Passé cinq minutes, on cesse de demander (chaque tour
  // relève les retours chez l'organisme : rien ne doit tourner sans fin) ; le
  // relevé ordinaire rangera le compte rendu, et l'étape du mois ouvrira alors
  // le réel.
  // La boîte peut se fermer pendant l'attente : l'écoute continue, et le dit
  // en bas de page quand le compte rendu arrive (« après un test aussi »).
  // `el` est CETTE boîte : une autre ouverte entre-temps n'est pas touchée.
  const attendreBilan = async () => {
    const el = document.getElementById("d-bilan");
    const ici = () => el && el.isConnected;
    const ecrire = (html) => { if (ici()) el.innerHTML = html; };
    // Seul le bilan du test (le certificat, ou le bilan d'anomalies) ouvre le
    // réel ou le ferme ; l'accusé d'enregistrement dit « envoi reçu », pas
    // « conforme » (le moteur refuse le réel sans lui, DSN comme DPAE).
    suiviRepris("bilan-repetition");
    for (let tour = 0; tour < 30; tour++) {
      let r = null;
      try {
        r = await api("bilan-repetition", charge);
        suiviRepris("bilan-repetition");
      } catch (e) { direLeRefusDuSuivi("bilan-repetition", e); }
      if (r && (r.etat === "testee" || r.etat === "test_refuse")) {
        ecrire(encartRepetition(r));
        if (!ici()) dire(`${r.titre} · ${r.phrase}`, r.couleur);
        else {
          try { poserLesDepots(await api("depot-apercu", charge)); } catch (e) { dire(e, "erreur"); }
        }
        rafraichirActions();
        return;
      }
      if (r) ecrire(encartRepetition(r) + phrasesDuReleve(r.a_dire).map((p) => `<p class="discret">${echapper(p)}</p>`).join(""));
      await new Promise((ok) => setTimeout(ok, enFictive() ? 3000 : 10000));
    }
  };

  poserLesDepots(a);
  // Un test déjà fait pour ce contenu qui attend encore son compte rendu : on l'attend ici.
  const rep = a.repetition;
  if (rep && rep.etat === "en_test") attendreBilan();
  // LE MOIS QU'ON VIENT DE FERMER PART EN TEST TOUT SEUL (l'action le dit, `tester`) :
  // « on produit la DSN de test complète et on attend le retour du test,
  // ensuite on propose d'envoyer la DSN réelle ». Un test n'engage rien.
  // Seul un test part ainsi : le principal que la route rend (son rang), quand c'en est un (jamais le réel).
  else if (testerDabord) {
    const principal = a.gestes.find((g) => g.rang === "principal");
    if (principal && principal.charge.mode === "test") await faireLeGeste(principal, enteteDuDepot, apresLeDepot);
  }
}

/** UNE DSN RÉELLE DÉJÀ PARTIE POUR CE MOIS (le refus `DsnDejaDeposee` de `deposer`, sa phrase) : « on attend le retour,
 *  et si vraiment on y tient, après un avertissement, on peut renvoyer ». Ne pas renvoyer est le choix par défaut. */
function boiteRenvoiDsn(phrase, renvoyer) {
  ouvrirBoite(`
    <h3>DSN déjà partie</h3>
    ${encart({ couleur: "orange", phrase })}
    <div class="actions">
      <button class="primaire" onclick="fermerBoite()">Ne pas renvoyer</button>
      <button class="secondaire envoi" id="d-renvoyer">Renvoyer quand même</button>
    </div>`);
  document.getElementById("d-renvoyer").onclick = () => { fermerBoite(); renvoyer(); };
}

/** L'ÉCOUTE DES RETOURS, JUSTE APRÈS UN DÉPÔT RÉEL. Toutes les quinze secondes,
 *  dix minutes au plus, sans attendre la veille de vingt minutes ; l'écran
 *  se repeint dès que le dépôt est tranché. */
async function suivreDepot(quoi, flux, mois) {
  if (!flux) return;
  suiviRepris("suivre-depot");
  for (let tour = 0; tour < 40; tour++) {
    await new Promise((ok) => setTimeout(ok, enFictive() ? 4000 : 15000));
    let r = null;
    try {
      r = await api("suivre-depot", { quoi, flux, mois });
      suiviRepris("suivre-depot");
    } catch (e) { direLeRefusDuSuivi("suivre-depot", e); continue; }
    const phrases = phrasesDuReleve(r.a_dire);
    if (r.fini) {
      dire([r.phrase, ...phrases].join(" "), r.couleur);
      await rafraichirActions();
      return;
    }
    if (phrases.length) dire(phrases.join(" "), "orange");
  }
}

/** Ce que le relevé d'un suivi a à dire (`a_dire` du moteur) : ses incidents, puis ce qu'il reste à faire. */
function phrasesDuReleve(aDire) {
  return [...aDire.incidents, ...aDire.a_faire, ...aDire.conduites];
}

/** Ce que le certificat de conformité (nature 41) dit de chaque personne. */
function certificatParPersonne(ligne) {
  // Le test conforme (`conforme`, sa ligne du journal) ; seul un certificat de conformité nomme des personnes (`dpae`).
  if (!ligne) return "";
  const dpae = ligne.retours.filter((x) => x.dpae).flatMap((x) => x.dpae);
  if (!dpae.length) return "";
  return `<ul class="liste-certificat">${dpae.map((x) => `
    <li>${echapper([x.nom, x.prenom].filter(Boolean).join(" "))} :
      ${pastilleDeLEtat(x.pastille)}</li>`).join("")}</ul>`;
}

/** Où en est le test de CE contenu, tel que le moteur le dit (`titre`, `phrase`, `couleur` de la répétition). */
function encartRepetition(r) {
  if (!r) return "";
  return `<div class="encart ${ENCART_DE_COULEUR[r.couleur]}"><b>${echapper(r.titre)}</b>
    ${echapper(r.phrase)}${r.etat === "testee" ? certificatParPersonne(r.conforme) : ""}</div>`;
}

/* ------------------------------------------ les documents aux salariés */
/** LES DOCUMENTS DU MOIS : la liste des messages, et la case `salaries` de leurs départs, en colonne ; on
 *  décoche. Deux gestes : Imprimer (un seul PDF, salarié par salarié : bulletin,
 *  certificat, AER) et Envoyer par courriel quand une boîte est posée. Les deux
 *  sont un départ : le moteur numérote et fige la paie. */
async function boiteEnvoi(mois) {
  let a;
  try {
    a = await api("envoi-apercu", { mois });
  } catch (e) { dire(e, "erreur"); return; }

  // LES DÉPARTS QUE LA ROUTE OUVRE (`gestes`, le principal par son rang), chacun un geste dont la case `salaries` (ses
  // choix, ce qu'elle montre d'abord : `valeurs`) est la colonne cochée de la liste ; celui qui exige le mot de passe
  // (`demande`) le fait taper. La liste n'a de messages que si un départ est ouvert.
  const gestes = a.gestes;
  const coches = (cle) => gestes.some((g) => g.valeurs.salaries.includes(cle));
  ouvrirBoite(`
    <h3>${echapper(a.titre)}</h3>
    ${moisEnGros(mois)}
    ${a.boite_liee && a.expediteur_dit ? `<p class="discret">${echapper(a.expediteur_dit)}</p>` : ""}
    ${a.empechements.map((x) =>
      `<div class="encart attention">${echapper(x)}</div>`).join("")}
    ${a.avertissements.concat(a.informations).map((x) =>
      `<div class="encart info">${echapper(x)}</div>`).join("")}
    ${!a.messages.length ? "" : `<table class="table-envoi">
      <colgroup><col class="c-coche"><col class="c-salarie">${a.boite_liee ? `<col class="c-adresse">` : ""}<col class="c-pieces"></colgroup>
      <tr><th></th>${a.colonnes.map((c) => `<th>${echapper(c)}</th>`).join("")}</tr>
      ${a.messages.map((m) => `
        <tr>
          <td><input type="checkbox" class="e-qui" value="${echapper(m.cle)}" ${coches(m.cle) ? "checked" : ""}
                     aria-label="${echapper(m.nom)}"></td>
          <td>${echapper(m.nom)}${m.pastille ? `<br>${pastilleDeLEtat(m.pastille)}` : ""}</td>
          ${a.boite_liee ? `<td>${echapper(m.destinataire)}</td>` : ""}
          <td class="pieces">${m.sortes.map((x) => `<div>${echapper(x)}</div>`).join("")}</td>
        </tr>
        ${m.renvoi ? `<tr><td></td><td colspan="${a.colonnes.length}" class="discret">${echapper(a.changements_titre)}
          <ul>${m.changements.map((c) => `<li>${echapper(c)}</li>`).join("")}</ul></td></tr>` : ""}`).join("")}
    </table>`}
    ${a.deja ? `<div class="encart attention"><b>${echapper(a.deja.titre)}</b>
      ${echapper(a.deja.quand_dit)}</div>` : ""}
    ${gestes.some((g) => g.demande) ? noteFictive() : ""}
    <div class="actions" id="e-departs">
      <button class="secondaire" onclick="fermerBoite()">Fermer</button>
      ${boutonsDesGestes(gestes)}
    </div>`);

  document.querySelectorAll("#e-departs [data-geste]").forEach((b) => {
    const g = gestes[+b.dataset.geste];
    b.onclick = async () => {
      const charge = { ...g.charge, [g.cases[0]]: [...document.querySelectorAll(".e-qui:checked")].map((c) => c.value) };
      const mdp = g.demande ? await demanderMotDePasse(g.demande, { envoi: true }) : null;
      if (g.demande && !mdp) return;
      const rendre = occupe(b);
      const repere = g.demande ? await repereCourrielsFictifs() : null;
      try {
        const r = await api(g.route, mdp ? { ...charge, motdepasse: mdp } : charge);
        if (partiEnFond(r)) return;
        fermerBoite();
        // L'impression rend le PDF, qui s'ouvre ; l'envoi par courriel, ce qui est parti.
        if (!g.demande) await ouvrirEtDire(r.chemin, r.phrase);
        else {
          dire(r.phrase, "envoye");
          fenetreCourrielsFictifs("documents", repere);
        }
        await rafraichirActions();
      } catch (e) {
        rendre();
        dire(e, "erreur");
      }
    };
  });
}

/* --------------------------------------------- les contrats à faire signer */

/** LES CONTRATS DU MOIS, UNE SEULE LISTE (`contrats`) : chacun son état
 *  (`pastille`) et ses gestes. Celui qui a une part (`part` : jamais parti, ou
 *  changé depuis) se coche, comme le disent les cases de ses départs (`coche`)
 *  ; un contrat signé qui a changé part en avenant. Celui qui est parti se
 *  regarde (`voir_parti`, `pieces`), se note reçu signé (`recu`), se relance
 *  (`relancer`) ; signé, son avenant se regarde (`avenant_a_faire`). Les
 *  départs (Imprimer, Envoyer à la signature) prennent les cochés. `charge` :
 *  celle de `signature-apercu` ; `fait` : la note qu'on vient de poser, et de
 *  quoi la défaire. */

async function boiteSignature(charge, fait) {
  const mois = charge.mois;
  let a;
  try {
    a = await api("signature-apercu", charge);
  } catch (e) { dire(e, "erreur"); return; }

  const contrats = a.contrats;
  // LES DÉPARTS QUE LA ROUTE OUVRE (`gestes`, le principal par son rang), chacun un geste dont les cases (`contrats`,
  // `avenants`) se remplissent de la part de chaque contrat coché (`part`) ; celui qui exige le mot de passe (`demande`)
  // le fait taper. Un contrat est coché d'abord quand la route le dit (`coche`).
  const gestes = a.gestes;
  ouvrirBoite(`
    <h3>${echapper(a.titre)}</h3>
    ${moisEnGros(mois)}
    ${encart(a.signature)}
    ${a.boite_liee ? noteFictive() : ""}
    ${[...a.avertissements, ...(a.n_attend_plus || [])].map((x) => `<div class="encart info">${echapper(x)}</div>`).join("")}
    ${fait ? `<div class="encart info">${echapper(fait.texte)}
      <button class="lien" id="s-annuler">${echapper(fait.annuler.libelle)}</button></div>` : ""}
    ${!contrats.length ? (a.rien_a_envoyer ? `<p class="discret">${echapper(a.rien_a_envoyer)}</p>` : "") : `<div class="liste-choix">
      ${contrats.map((c, i) => {
        // Sa case : la route dit ce qui se coche (`se_coche`).
        const cochable = c.se_coche;
        const lien = (g, cls) => g ? `<button class="lien ${cls}" data-i="${i}">${echapper(g.libelle)}</button>` : "";
        return `
        <${cochable ? "label" : "div"} class="choix">
          ${cochable ? `<input type="checkbox" class="s-qui" value="${echapper(c.salarie)}" data-i="${i}"
                 ${c.coche ? "checked" : ""}>` : ""}
          <span><b>${echapper(c.nom)}</b> — ${echapper(c.spectacle)},
            ${echapper(c.periode_dit)}
            ${c.numero_dit ? `<span class="discret">(${echapper(c.numero_dit)})</span>` : ""}
            ${a.boite_liee && c.destinataire ? `<br><span class="discret">${echapper(c.destinataire)}</span>` : ""}
            ${c.courriel ? `<br><span class="s-courriel" data-i="${i}">${boutonsDesGestes([c.courriel])}</span>` : ""}
            ${c.pastille ? `<br>${pastilleDeLEtat(c.pastille)}` : ""}
            ${[lien(c.voir, "s-avenant"), lien(c.voir_parti, "s-voir"), lien(c.avenant_a_faire, "s-faire"), lien(c.pieces, "s-pieces")].filter(Boolean).join(" · ")}
            ${c.question ? `<div class="encart s-question" data-i="${i}"><b>${echapper(c.question.question)}</b>
              <div class="actions">${boutonsDesGestes(c.question.gestes)}</div></div>` : ""}</span>
          ${c.recu || c.relancer || c.renvoyer ? `<span class="gestes-contrat">
            ${c.recu ? `<button class="primaire petit s-recu" data-i="${i}">${echapper(c.recu.libelle)}</button>` : ""}
            ${c.relancer ? `<button class="secondaire petit s-relancer" data-i="${i}">${echapper(c.relancer.bouton)}</button>` : ""}
            ${c.renvoyer ? `<span class="s-renvoyer" data-i="${i}">${boutonsDesGestes([c.renvoyer])}</span>` : ""}
          </span>` : ""}
        </${cochable ? "label" : "div"}>`;
      }).join("")}
    </div>`}
    <div class="actions" id="s-departs">
      <button class="secondaire" onclick="fermerBoite()">Fermer</button>
      ${boutonsDesGestes(gestes)}
    </div>`);

  // UN DÉPART : la charge du geste, chacune de ses cases remplie de la part des contrats cochés ; l'impression ouvre le
  // PDF de tous les contrats cochés, l'envoi à la signature dit ce qui est parti.
  document.querySelectorAll("#s-departs [data-geste]").forEach((b) => {
    const g = gestes[+b.dataset.geste];
    b.onclick = async () => {
      const parts = [...document.querySelectorAll(".s-qui:checked")].map((x) => contrats[+x.dataset.i].part);
      const charge = { ...g.charge, ...Object.fromEntries(g.cases.map((k) => [k, parts.flatMap((p) => p[k] || [])])) };
      const mdp = g.demande ? await demanderMotDePasse(g.demande, { envoi: true }) : null;
      if (g.demande && !mdp) return;
      const rendre = occupe(b);
      const repere = g.demande ? await repereCourrielsFictifs() : null;
      try {
        const r = await api(g.route, mdp ? { ...charge, motdepasse: mdp } : charge);
        if (partiEnFond(r)) return;
        fermerBoite();
        if (!g.demande) await ouvrirEtDire(r.chemin, r.phrase);
        else {
          dire(r.phrase, "envoye");
          if (enFictive()) fenetreCourrielsFictifs("signature", repere);
        }
        await rafraichirActions();
      } catch (e) {
        rendre();
        dire(e, "erreur");
      }
    };
  });
  // LE COURRIEL QUI MANQUE : le geste que la route rend sur le contrat (`courriel`, `poser-courriel`), sa boîte par-dessus
  // celle-ci ; il s'enregistre dans la fiche du salarié, et la boîte se rouvre avec lui, les mêmes salariés cochés.
  document.querySelectorAll(".s-courriel").forEach((el) => {
    const c = contrats[+el.dataset.i];
    el.onclick = (ev) => ev.preventDefault();   // dans un <label> : ne pas cocher la case
    brancherLesGestes(el, [c.courriel], { titre: c.nom, pardessus: true }, async (pose) => {
      await relireEtat();
      const gardes = [...document.querySelectorAll(".s-qui:checked")].map((x) => x.value);
      fermerBoite();
      dire(pose.phrase, "envoye");
      boiteSignature({ mois, salaries: gardes });
    });
  });
  // LA QUESTION D'UN PAPIER IMPRIMÉ QUI SE REFAIT (`question`) : ses deux réponses sont des gestes de la route ; oui, il
  // se note reçu signé et la boîte se rouvre (l'avenant s'y propose) ; non, il se refait : imprimé, son PDF s'ouvre.
  document.querySelectorAll(".s-question").forEach((el) => {
    const c = contrats[+el.dataset.i];
    brancherLesGestes(el, c.question.gestes, { titre: c.nom }, async (r) => {
      fermerBoite();
      if (r.chemin) await ouvrirEtDire(r.chemin, r.phrase);
      else dire(r.phrase, "envoye");
      await rafraichirActions();
      boiteSignature({ mois });
    });
  });
  // Ce qui partirait, tel qu'il partirait (`voir`, un geste de la route) : son PDF s'ouvre à côté, la boîte reste telle
  // quelle.
  document.querySelectorAll(".s-avenant").forEach((b) => {
    b.onclick = (ev) => {
      ev.preventDefault();                 // le bouton est dans un <label>
      faireLeGeste(contrats[+b.dataset.i].voir, {}, (r) => ouvrirEtDire(r.chemin), b);
    };
  });
  // Ce qui est parti (`voir_parti`, le dernier papier) et l'avenant d'un contrat signé (`avenant_a_faire`) : les gestes
  // de la route, ouverts comme ceux d'une case.
  const ouvrirLe = (cls, cle) => document.querySelectorAll(cls).forEach((b) => {
    b.onclick = (ev) => { ev.preventDefault(); ouvrirGeste(contrats[+b.dataset.i][cle], mois); };
  });
  ouvrirLe(".s-voir", "voir_parti");
  ouvrirLe(".s-faire", "avenant_a_faire");
  // Les pièces parties pour ce contrat (`pieces`) : par-dessus cette boîte, qui revient quand on la ferme.
  document.querySelectorAll(".s-pieces").forEach((b) => {
    b.onclick = (ev) => { ev.preventDefault(); boitePiecesParties(contrats[+b.dataset.i].pieces); };
  });
  // NOTER REÇU SIGNÉ (`recu`) : la boîte se rouvre, la note dite, et de quoi la défaire (`annuler`).
  document.querySelectorAll(".s-recu").forEach((b) => {
    b.onclick = async (ev) => {
      ev.preventDefault();
      const c = contrats[+b.dataset.i];
      const rendre = occupe(b, "…");
      try {
        const r = await api(c.recu.route, c.recu.charge);
        await rafraichirActions();
        boiteSignature({ mois }, { texte: r.phrase, annuler: r.annuler });
      } catch (e) { rendre(); dire(e, "erreur"); }
    };
  });
  const annuler = document.getElementById("s-annuler");
  if (annuler) annuler.onclick = async () => {
    const rendre = occupe(annuler, "…");
    try {
      await api(fait.annuler.route, fait.annuler.charge);
      await rafraichirActions();
      boiteSignature({ mois });
    } catch (e) { rendre(); dire(e, "erreur"); }
  };
  // LE CONTRAT SIGNÉ RENVOYÉ AU SALARIÉ (`renvoyer`) : un geste de la route, son mot de passe compris ; la phrase dit
  // ce qui est parti.
  document.querySelectorAll(".s-renvoyer").forEach((el) => {
    const c = contrats[+el.dataset.i];
    el.onclick = (ev) => ev.preventDefault();   // dans un <label> : ne pas cocher la case
    brancherLesGestes(el, [c.renvoyer], { titre: c.nom }, (r) => {
      if (partiEnFond(r)) return;
      dire(r.phrase, "envoye");
    });
  });
  // RELANCER, ou envoyer par courriel ce qui n'est parti qu'imprimé (`relancer`) : le mot de passe, puis l'envoi.
  document.querySelectorAll(".s-relancer").forEach((b) => {
    b.onclick = async (ev) => {
      ev.preventDefault();
      const c = contrats[+b.dataset.i];
      const mdp = await demanderMotDePasse(c.relancer.demande, { envoi: true });
      if (!mdp) return;
      const rendre = occupe(b, "…");
      try {
        const r = await api(c.relancer.route, { ...c.relancer.charge, motdepasse: mdp });
        if (partiEnFond(r)) return;
        fermerBoite();
        dire(r.phrase, "envoye");
        await rafraichirActions();
      } catch (e) { rendre(); dire(e, "erreur"); }
    };
  });
}

/** LES PIÈCES PARTIES POUR UN CONTRAT (`pieces-parties`), par-dessus la boîte ouverte : chacune son jour, et son geste
 *  quand son fichier est là (`ouvrir`) ; la phrase qui dit qu'il n'y est plus sinon (`absente`). */
async function boitePiecesParties(action) {
  let r;
  try {
    r = await api(action.route, action.charge);
  } catch (e) { dire(e, "erreur"); return; }
  const pieces = [...r.dpae, ...r.contrat];
  const dessous = mettreDeCote();
  ouvrirBoite(`
    <h3>${echapper(r.titre)}</h3>
    ${listeDesPieces(pieces, r.phrase)}
    <div class="actions"><button class="secondaire" onclick="fermerBoite()">Fermer</button></div>`, dessous);
  brancherLesPieces(pieces, action.charge.mois);
}

/** L'AVENANT. Le contrat parti se lit (son PDF), l'engagement
 *  d'aujourd'hui s'y compare, article par article : ce qui a changé se
 *  montre, l'ancien texte à côté du nouveau. L'avenant part à la signature
 *  par le même circuit « Je signe » que le contrat. Un contrat qui n'a pas
 *  commencé peut aussi être refait en entier (« annule et remplace »). */
async function boiteAvenant(mois, salarie, debut, numero) {
  let a;
  try {
    // Le numéro et le mois disent QUEL contrat, si le salarié en a deux qui commencent le même jour (retours Windows, B).
    a = await api("avenant-apercu", { salarie, debut, numero, mois });
  } catch (e) { dire(e, "erreur"); return; }
  const mods = a.modifications;
  const cite = (textes) => textes.map((x) => `<p class="citation">« ${echapper(x)} »</p>`).join("");
  // LES ENVOIS QUE LA ROUTE OUVRE (`gestes` : annule et remplace, et l'avenant, le principal par son rang), chacun un
  // geste qui exige le mot de passe ; ceux qui ont des cases (l'avenant et sa date d'effet) les prennent dans celles que
  // la route rend.
  const gestes = a.gestes;
  ouvrirBoite(`
    <h3>${echapper(a.titre)}</h3>
    <p class="discret">${echapper(a.situation)}</p>
    ${a.avenants.map((x) => `<p class="discret">${echapper(x.phrase)}</p>`).join("")}
    ${encarts(a.encarts)}
    ${mods.length ? `
      ${mods.map((m) => m.phrase ? `<div class="modif-avenant">
        <b>${echapper(m.article)}</b>
        <p>${echapper(m.phrase)}</p>
      </div>` : `<div class="modif-avenant">
        <b>${echapper(m.titre_dit)}</b>
        <div class="discret">Avant</div>${cite(m.avant)}
        <div class="discret">Désormais</div>${cite(m.apres)}
      </div>`).join("")}` : ""}
    ${a.cases.length ? `<div id="av-cases">${grilleDesCases(a.cases.map(caseDeRoute).join(""), "", false)}</div>` : ""}
    ${a.contrat_signe ? `<div class="encart info">${echapper(a.contrat_signe.phrase)}
      <button class="lien" id="av-dossier">Ouvrir son dossier</button></div>` : ""}
    <p class="discret">${a.voir ? `<button class="lien" id="av-voir">${echapper(a.voir.libelle)}</button> · ` : ""}<a href="#" id="av-pieces">Ce qui est parti</a></p>
    <div class="actions" id="av-envois">
      <button class="secondaire" onclick="fermerBoite()">Fermer</button>
      ${boutonsDesGestes(gestes)}
    </div>`);
  const cases = document.getElementById("av-cases");
  if (cases) brancherLesCases(cases);
  // LE CONTRAT SIGNÉ HORS DU LOGICIEL : la route rend le chemin de son dossier, la fenêtre l'ouvre (et le crée).
  const dossier = document.getElementById("av-dossier");
  if (dossier) dossier.onclick = (ev) => {
    ev.preventDefault();
    ouvrirEtDire(a.contrat_signe.chemin, "", true);
  };
  // LA CHARGE D'UN GESTE DE LA BOÎTE : la sienne, et ce que disent les cases qu'il déclare, telles qu'elles sont ; une case
  // vidée part vide, et la route refuse en le disant.
  const sesCases = (g) => {
    const champs = champsDuGeste(g);
    if (!champs.length) return g.charge;
    const lu = lireLesCases(cases);
    return { ...g.charge, ...Object.fromEntries(champs.map((c) => [c.nom, lu[c.nom] ?? null])) };
  };
  // L'AVENANT TEL QU'IL PARTIRAIT (`voir`, un geste de la route) : son PDF s'ouvre à côté, la boîte reste telle quelle ;
  // la case qu'il déclare (la date d'effet tapée) se prend dans celles que la route rend, comme pour un envoi.
  const voir = document.getElementById("av-voir");
  if (voir) voir.onclick = () => faireLeGeste({ ...a.voir, charge: sesCases(a.voir), cases: [] }, {}, (r) => ouvrirEtDire(r.chemin), voir);
  document.getElementById("av-pieces").onclick = (ev) => {
    ev.preventDefault();
    fermerBoite();
    boitePieces({ salarie, numero, nom: a.nom, bornes: a.bornes, spectacle: a.spectacle,
                }, "contrat-signature");
  };
  // UN ENVOI : sa charge, que complète ce que disent ses cases (la date d'effet tapée), part sans autre boîte, après le
  // mot de passe (`faireLeGeste`) ; ce qui est parti se dit sous le mois, dans le cadre que rend `etat-du-mois`.
  const apres = async (r) => {
    fermerBoite();
    dire(r.phrase, "envoye");
    await rafraichirActions();
  };
  document.querySelectorAll("#av-envois [data-geste]").forEach((b) => {
    const g = gestes[+b.dataset.geste];
    b.onclick = () => faireLeGeste({ ...g, charge: sesCases(g), cases: [] }, {}, apres, b);
  });
}

/** OÙ EN EST LE MOIS, sous lui, tel que `etat-du-mois` le rend : son dernier fait (`ou_en_est.dernier`, un encart dans
 *  le ton que la route lui donne), ce qui en part en fond (`envois` : en cours, parti, ou échoué et le geste qui le
 *  refait, chacun dans la couleur que la route lui donne ; ce qu'il avertit, une fois au bout), et la prochaine étape. */
function dessinerOuEnEst(e, mois) {
  const cible = document.getElementById("resultat");
  const o = e.ou_en_est;
  const envois = e.envois || [];
  if (!o.dernier && !o.prochaine && !envois.length) { cible.innerHTML = ""; return; }
  cible.innerHTML = `
    <div class="carte" style="margin-top:20px">
      <h2>${echapper(o.titre)}</h2>
      ${encart(o.dernier)}
      ${envois.map((x, i) => `<div class="encart ${ENCART_DE_COULEUR[x.couleur]}">${echapper(x.phrase)}${x.refaire
        ? ` <button class="lien" data-refaire-mois="${i}">${echapper(x.refaire.libelle)}</button>` : ""}${
        x.avertissements.map((a) => `<div>${echapper(a)}</div>`).join("")}</div>`).join("")}
      ${o.prochaine ? `<p><b>${echapper(o.prochaine)}</b></p>` : ""}
    </div>`;
  cible.querySelectorAll("[data-refaire-mois]").forEach((b) => {
    b.onclick = () => ouvrirGeste(envois[+b.dataset.refaireMois].refaire, mois);
  });
}

