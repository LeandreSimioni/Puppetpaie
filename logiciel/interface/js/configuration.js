/* La configuration : la liste, l'importation, metiers, AT/MP, sante ; les écrans qu'une route rend (`js/avance.js`). */
"use strict";

/* =======================================================================
   CONFIGURATION
   ===================================================================== */
let FICHE_ACTIVE = "entreprise";
let CLE_ACTIVE = null;
/* Une fiche neuve est ouverte : `dessinerConfig` ne l'efface pas. */
let FICHE_NEUVE = false;

document.querySelectorAll(".sous-onglets button[data-fiche]").forEach((b) => {
  b.onclick = async () => {
    if (!(await quitterLEcran())) return;
    document.querySelectorAll(".sous-onglets button[data-fiche]").forEach((x) => x.classList.remove("actif"));
    b.classList.add("actif");
    if (FICHE_ACTIVE !== b.dataset.fiche) FICHE_NEUVE = false;
    FICHE_ACTIVE = b.dataset.fiche;
    CLE_ACTIVE = null;
    dessinerConfig();
  };
});

/* L'onglet « Configuration » s'ouvre toujours sur l'Employeur (js/tuyau.js, la navigation) : le sous-onglet qui se
 * dessine ensuite. */
function revenirALEmployeur() {
  document.querySelectorAll(".sous-onglets button[data-fiche]").forEach((x) => x.classList.toggle("actif", x.dataset.fiche === "entreprise"));
  FICHE_ACTIVE = "entreprise";
  CLE_ACTIVE = null;
  FICHE_NEUVE = false;
}

const ARCHIVES_VISIBLES = { salarie: false, spectacle: false };
/* Ce qu'on cherche dans chaque liste ; gardé quand la liste se redessine. */
const RECHERCHE = { salarie: "", spectacle: "" };

function fichesDe(nom) {
  const c = ETAT.configuration;
  if (nom === "entreprise") return [c.entreprise];
  return nom === "salarie" ? c.salaries : c.spectacles;
}

/* L'ordre de deux cases facultatives : une case vide vient avant une case remplie. */
function comparerCases(x, y, ...options) {
  if (x == null || y == null) return (y == null) - (x == null);
  return String(x).localeCompare(String(y), ...options);
}

function dessinerConfig() {
  // La configuration se lit quand on l'ouvre : sa lecture redessine.
  if (!ETAT.configuration) { relireLaConfiguration(true).catch((e) => dire(e, "erreur")); return; }
  // Une fiche que la route `fiche` n'a pas encore rendue ne se pose plus : c'est ce dessin qui occupe l'écran.
  FICHE_COURANTE = null;
  const liste = document.getElementById("config-liste");
  // L'encart de suppression suit la fiche Employeur : il ne se pose qu'avec elle (`ouvrirLaFicheRendue`), sinon il
  // s'affiche seul en haut le temps que la route `fiche` réponde.
  const suppression = document.getElementById("config-suppression");
  if (suppression) suppression.innerHTML = "";
  // Avancé : la place du sous-onglet ouvert (`data-place`), ses routes sans écran dessiné.
  const avance = document.getElementById("config-avance");
  avance.dataset.auto = document.querySelector(`.sous-onglets button[data-fiche="${FICHE_ACTIVE}"]`).dataset.place;
  dessinerAvance(avance);
  // Un sous-onglet dont une route rend l'écran (sa fiche : `affichage: "rendu"`, sa place) : le dessinateur le pose.
  const rendu = routeQuiRend(avance.dataset.auto);
  if (rendu) {
    document.getElementById("config-formulaire").innerHTML = "";
    dessinerLEcranRendu(liste, rendu);
    return;
  }
  if (FICHE_ACTIVE === "metiers") {
    document.getElementById("config-formulaire").innerHTML = "";
    dessinerMetiers(liste);
    return;
  }
  if (FICHE_ACTIVE === "rubriques") {
    document.getElementById("config-formulaire").innerHTML = "";
    dessinerRubriques(liste);
    return;
  }
  // Les modèles de contrat et les clauses particulières : `modeles-contrat.js`.
  if (FICHE_ACTIVE === "contrats") {
    document.getElementById("config-formulaire").innerHTML = "";
    dessinerModelesContrat(liste);
    return;
  }
  const fiches = fichesDe(FICHE_ACTIVE);
  if (FICHE_ACTIVE === "entreprise") {
    liste.innerHTML = "";
    peindreDemarrage(liste);
    CLE_ACTIVE = null;
    dessinerFormulaire(fiches[0]);
    return;
  }
  // Les archives en dernier, jamais melangees aux courantes. Elles restent
  // trouvables : une fiche qu'on ne voit plus passe pour perdue, et on la
  // ressaisit -- avec un deuxieme code salarie, ce qui serait pire.
  const courantes = fiches.filter((f) => f.donnees.actif === true);
  // Les spectacles par titre.
  if (FICHE_ACTIVE === "spectacle") {
    courantes.sort((a, b) => comparerCases(a.donnees.titre, b.donnees.titre, "fr", { sensitivity: "base" }));
  }
  // Les numéros d'objet archivés, du plus récent au plus ancien.
  const archivees = fiches.filter((f) => f.donnees.actif === false)
    .sort((a, b) => comparerCases(b.donnees.numero_objet, a.donnees.numero_objet));
  const rangees = [...courantes, ...archivees];
  const salarie = FICHE_ACTIVE === "salarie";
  // Les mots de la liste, tels que le moteur les dit pour cette sorte de fiche (`configuration.ecran`).
  const ecran = ETAT.configuration.ecran;
  const mots = ecran[FICHE_ACTIVE];

  // UN SPECTACLE, PAS UNE FICHE PAR NUMÉRO. Une fiche archivée du
  // même titre qu'un spectacle actif (un ancien numéro) se montre sous lui,
  // pas dans les archives. Sans titre, la fiche n'a pas de titre à rapprocher (`null`).
  const titreDe = (d) => d.titre == null ? null : d.titre.normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "").toLowerCase().replace(/\s+/g, " ").trim();
  const sansTitre = (f) => !!f.sans_titre;
  const passees = {};
  const sousUnActif = new Set();
  if (!salarie) {
    const titresActifs = new Set(courantes.map((f) => titreDe(f.donnees)));
    archivees.forEach((f) => {
      const t = titreDe(f.donnees);
      if (sansTitre(f) || !titresActifs.has(t)) return;
      (passees[t] ||= []).push(f);
      sousUnActif.add(f.cle);
    });
  }
  // Les archives qui restent : les spectacles qui ne se jouent plus, par
  // titre ; puis les numéros sans titre, groupés -- à nommer si on le sait.
  const archiveesSeules = archivees.filter((f) => !sousUnActif.has(f.cle))
    .sort((a, b) => (sansTitre(a) - sansTitre(b))
      || comparerCases(titreDe(a.donnees), titreDe(b.donnees))
      || comparerCases(b.donnees.numero_objet, a.donnees.numero_objet));

  // UNE LIGNE PAR FICHE : le nom, ce qui
  // l'identifie, son état, puis les gestes -- « Archiver » dit en toutes
  // lettres, là où le clic sur toute la carte archivait sans prévenir.
  const rangHtml = (f, trouve) => {
    const d = f.donnees;
    const archive = d.actif === false;
    const nom = d.nom_affichage || d.nom;
    const titre = (salarie ? [nom == null ? null : nom.toUpperCase(), d.prenom_affichage || d.prenom] : [d.titre])
      .filter((x) => x != null).join(" ").trim();
    // Un numéro d'objet importé sans titre : le moteur le dit (`sans_titre`),
    // la ligne le dit en minuscules.
    const aCompleter = !salarie && sansTitre(f);
    const anciens = !salarie && !archive && !trouve ? passees[titreDe(d)] : undefined;
    const autresNumeros = anciens ? anciens.slice()
      .sort((a, b) => comparerCases(b.donnees.numero_objet, a.donnees.numero_objet)) : [];
    const etat = pastilleDeLEtat(f.pastille);
    return `<div class="rang fiche${archive ? " archivee" : ""}${f.cle === CLE_ACTIVE ? " selectionnee" : ""}"
        data-cle="${echapper(f.cle)}">
      <div class="rang-infos">
        <b class="rang-nom">${aCompleter ? `<span class="a-completer">titre à compléter</span>`
          : echapper(titre || f.cle)}</b>
        ${echapper(f.quoi_dit)}
        ${trouve ? `<span class="trouve">${echapper(trouve.ou)} : ${echapper(trouve.quoi)}${
          trouve.ancienne ? ` <span class="discret">${echapper(ecran.ancienne)}</span>` : ""}</span>` : ""}
        ${autresNumeros.length ? `<span class="annees"><span>anciens numéros</span>
          ${autresNumeros.map((p) => `<button class="lien" data-ouvrir="${echapper(p.cle)}">${
            echapper(p.donnees.numero_objet || p.cle)}</button>`).join(" · ")}</span>` : ""}
      </div>
      <div class="rang-etat">${etat}</div>
      <div class="rang-actions">
        <button class="lien" data-activer="${archive ? "oui" : "non"}">${echapper(f.geste_dit)}</button>
      </div>
    </div>`;
  };

  // CACHÉES PAR DÉFAUT : un spectacle archivé ne
  // se joue plus. Une case les montre ; elle reste
  // cochée tant qu'on ne la décoche pas, et une fiche archivée ouverte les
  // montre d'office.
  const voirArchives = ARCHIVES_VISIBLES[FICHE_ACTIVE]
    || archivees.some((f) => f.cle === CLE_ACTIVE);
  // UNE BARRE, DEUX GESTES : chercher, ajouter. Le titre qui répétait le
  // sous-onglet (« SALARIÉS » sous Salariés) est parti.
  liste.innerHTML = `<div class="barre-liste">
      <input type="search" id="config-recherche" class="recherche" autocomplete="off"
        value="${echapper(RECHERCHE[FICHE_ACTIVE])}"
        placeholder="Rechercher">
      <button class="secondaire petit" id="config-nouvelle">${echapper(mots.nouvelle)}</button>
    </div>
    <div id="config-rangs"></div>`
    + (salarie ? `<div id="fiches-attendues">${fichesAttenduesHtml()}</div>` : "");

  // LA RECHERCHE DANS TOUS LES CHAMPS. Chaque valeur
  // de la fiche, les anciennes valeurs datées comprises (un courriel changé
  // retrouve encore la personne), sans accents, sans majuscules, sans
  // espaces (« 2 93 08 » trouve le NIR) ; une date se cherche aussi comme
  // on l'écrit (23/07/1990). Plusieurs mots : chacun doit se trouver
  // quelque part dans la fiche. Elle fouille les archivées aussi -- c'est
  // souvent là qu'on cherche.
  const libelles = {};
  ETAT.configuration.description[FICHE_ACTIVE].forEach((c) => { libelles[c.cle] = c.libelle; });
  // Les cases du nom que la ligne lit déjà : une trouvaille dedans ne se redit pas.
  const CASES_DU_NOM = new Set(["nom", "nom_affichage", "prenom", "prenom_affichage", "titre"]);
  // Une case sans libellé n'a pas d'endroit à dire (`ou` absent) : la ligne ne cite pas où l'on a trouvé.
  const libelleDe = (cle) => libelles[cle] || libelles[cle.replace(/_affichage$/, "")];
  const plat = (t) => String(t).normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
  const valeurs = (f) => {
    const out = [];
    const ajouter = (ou, v, champ, ancienne = false) => {
      if (v === null || v === undefined || v === "" || typeof v === "boolean") return;
      if (typeof v === "object") {
        Object.entries(v).forEach(([k, x]) => { if (!k.startsWith("_")) ajouter(ou, x, champ, ancienne); });
        return;
      }
      const t = String(v);
      out.push({ ou, champ, quoi: t, ancienne });
      if (/^\d{4}-\d{2}-\d{2}$/.test(t)) out.push({ ou, champ, quoi: jjmmaaaa(t), ancienne });
    };
    // La forme lisible d'abord (« Avallon »), la forme déclarée ensuite
    // (« AVALLON ») : c'est la première trouvée que la ligne cite.
    Object.entries(f.donnees)
      .sort(([a], [b]) => b.endsWith("_affichage") - a.endsWith("_affichage"))
      .forEach(([k, v]) => {
        if (k.startsWith("_") || k === "historique" || k === "actif") return;
        ajouter(libelleDe(k), v, k);
      });
    const autresDates = (h) => h.valeurs.filter((e) => !e.en_vigueur)
      .forEach((e) => ajouter(libelleDe(h.champ), e.valeur, h.champ, true));
    f.donnees.historique.forEach((h) => {
      autresDates(h);
      h.lignes.forEach((l) => l.cases.forEach((c) => autresDates({ ...c, champ: h.champ })));
    });
    return out.map((x) => ({ ...x, cle: plat(x.quoi), serre: plat(x.quoi).replace(/\s+/g, "") }));
  };
  const chercher = (f, mots) => {
    const vs = valeurs(f);
    let premier = null;
    for (const m of mots) {
      const serre = m.replace(/\s+/g, "");
      const v = vs.find((x) => x.cle.includes(m) || x.serre.includes(serre));
      if (!v) return null;
      premier = premier || v;
    }
    return premier;
  };

  // Les numéros sans titre (importés des DSN, « A COMPLETER ») en un groupe,
  // sous une phrase qui dit d'où ils viennent et ce qu'on peut en faire.
  const archivesHtml = () => {
    const nommees = archiveesSeules.filter((f) => salarie || !sansTitre(f));
    const anonymes = salarie ? [] : archiveesSeules.filter((f) => sansTitre(f));
    return `${nommees.length ? `<div class="rangs">${nommees.map((f) => rangHtml(f)).join("")}</div>` : ""}
      ${anonymes.length ? `<p class="note">${echapper(ETAT.configuration.numeros_sans_titre)}</p>
        <div class="rangs">${anonymes.map((f) => rangHtml(f)).join("")}</div>` : ""}`;
  };

  const peindre = () => {
    const q = plat(RECHERCHE[FICHE_ACTIVE]).trim();
    const cible = document.getElementById("config-rangs");
    if (q) {
      const mots = q.split(/\s+/);
      const trouvees = rangees.map((f) => ({ f, t: chercher(f, mots) })).filter((x) => x.t);
      // Où l'on a trouvé, sauf si c'est le nom même qu'on lit sur la ligne.
      cible.innerHTML = trouvees.length
        ? `<div class="rangs">${trouvees.map(({ f, t }) =>
            rangHtml(f, t.ou && !CASES_DU_NOM.has(t.champ) ? t : null)).join("")}</div>`
        : `<p class="discret">Aucune fiche trouvée</p>`;
    } else {
      cible.innerHTML = `${courantes.length
          ? `<div class="rangs">${courantes.map((f) => rangHtml(f)).join("")}</div>`
          : `<p class="discret">${echapper(mots.aucun)}</p>`}
        ${archiveesSeules.length ? `${coche(`<input type="checkbox" id="config-archives"${voirArchives ? " checked" : ""}>`,
            `${echapper(mots.archives)} <span class="discret">(${archiveesSeules.length})</span>`, { classe: "montrer-archives" })}
          ${voirArchives ? archivesHtml() : ""}` : ""}`;
      const caseArchives = document.getElementById("config-archives");
      if (caseArchives) caseArchives.onchange = () => {
        ARCHIVES_VISIBLES[FICHE_ACTIVE] = caseArchives.checked;
        dessinerConfig();
      };
    }
    cible.querySelectorAll(".rang.fiche").forEach((r) => {
      const cle = r.dataset.cle;
      r.querySelector("[data-activer]").onclick = async (e) => {
        const activer = e.currentTarget.dataset.activer === "oui";
        try {
          const rep = await api("activer-fiche", { nom: FICHE_ACTIVE, cle, actif: activer });
          poserEtat(rep.etat);
          dire(rep.phrase);
          dessinerConfig();
        } catch (err) { dire(err, "erreur"); }
      };
      const ouvrir = async (c) => {
        if (c !== CLE_ACTIVE && !(await quitterLEcran())) return;
        CLE_ACTIVE = c;
        FICHE_NEUVE = false;
        dessinerConfig();
        dessinerFormulaire(rangees.find((f) => f.cle === c));
        document.getElementById("config-formulaire").scrollIntoView({ behavior: "smooth" });
      };
      // LA LIGNE S'OUVRE D'UN CLIC SUR ELLE.
      rendreOuvrable(r, () => ouvrir(cle), "Ouvrir la fiche");
      r.querySelectorAll("[data-ouvrir]").forEach((b) => { b.onclick = () => ouvrir(b.dataset.ouvrir); });
    });
  };
  peindre();
  const recherche = document.getElementById("config-recherche");
  recherche.oninput = () => { RECHERCHE[FICHE_ACTIVE] = recherche.value; peindre(); };
  document.getElementById("config-nouvelle").onclick = () => nouvelleFiche(FICHE_ACTIVE);
  brancherFichesAttendues();
  if (!CLE_ACTIVE && !FICHE_NEUVE) document.getElementById("config-formulaire").innerHTML = "";
}

/* ---------------------------------------------------- reprendre l'historique
   « Importer » reprend d'un geste, et se rejoue ; l'aperçu (sous « Avancé »)
   dit, sans rien écrire, ce qui serait créé et ce que les DSN disaient
   autrement que les fiches. Une fiche existante reçoit seulement ce qui y est vide ou « A COMPLETER »
   (`import::completer`) ; tout champ rempli fait foi, l'écart
   est signalé, un changement se date à la main.

   LA BOÎTE AUX LETTRES. Une seule
   entrée : le dossier `import/` de la compagnie, où l'on met tout ce que
   l'ancien logiciel a laissé — DSN, AEM, bulletins de paie en PDF, archives
   zip. Le moteur trie par le contenu (`importation-apercu`) et
   rend un compte rendu par fichier : la page le montre en tableau, le sort en
   pastille, la raison en clair. Elle ne décide rien : ce qui est repris, ce
   qui ne l'est pas et pourquoi, c'est le moteur qui le dit. */

/* Le sort d'un fichier ou d'une page (`import::bulletins::SORTS`) : sa pastille,
   telle que la réponse du moteur la donne (`pastilles`). */
function pastilleSort(sort, pastilles) {
  return pastilleDeLEtat(pastilles[sort]);
}

/* « Ouvrir le dossier » n'a de sens que si la page tourne sur le poste,
   servie par sa fenêtre : c'est elle qui ouvre l'explorateur (`ouvrir`, `interface/poste.rs`). Sans elle, le bouton
   n'apparaît pas. */
// Dans la fenêtre PuppetPaie (Tauri, `cadre.js`), et non dans un navigateur : le poste peut ouvrir son dossier.
const fenetreDuPoste = () => !!window.fenetrePuppetPaie;

/* Ouvrir, dans Configuration, la fiche `nom` (`cle` : laquelle ; l'Employeur n'en a pas). */
async function ouvrirFicheImportee(nom, cle) {
  if (!(await quitterLEcran())) return;
  document.querySelectorAll(".sous-onglets button[data-fiche]").forEach((x) => x.classList.toggle("actif", x.dataset.fiche === nom));
  FICHE_ACTIVE = nom;
  CLE_ACTIVE = nom === "entreprise" ? null : cle;
  FICHE_NEUVE = false;
  dessinerConfig();
  if (nom !== "entreprise") {
    const f = fichesDe(nom).find((x) => x.cle === cle);
    if (f) dessinerFormulaire(f);
  }
  document.getElementById("config-formulaire").scrollIntoView({ behavior: "smooth" });
}

/* La fiche que le formulaire montre en ce moment : une réponse de la route `fiche` qui arrive pour une autre ne se
 * dessine pas (`ouvrirLaFicheRendue`). */
let FICHE_COURANTE = null;

/* CE QU'UN SPECTACLE, OU UN SALARIÉ, A COÛTÉ DANS L'ANNÉE.
 * L'éditeur : « si un administrateur veut savoir combien un de ses
 * spectacles lui a coûté dans l'année, il faut qu'il le trouve
 * facilement ». La réponse était dans Exports, un état parmi vingt-deux ;
 * elle est en tête de la fiche. Le calcul est celui du livre de
 * paie (route « couts ») : une fois par année et par séance, oublié dès
 * qu'une saisie s'enregistre. */
const COUTS = {};
function coutsDe(annee) {
  if (!COUTS[annee]) COUTS[annee] = api("couts", { annee });
  return COUTS[annee];
}
function oublierCouts() { Object.keys(COUTS).forEach((k) => delete COUTS[k]); }

async function peindreCoutAnnee() {
  const el = document.querySelector("#config-formulaire .cout-annee");
  if (!el) return;
  const an = anneeDuJour();
  const ligne = (r, annee) => {
    const d = r[el.dataset.cote][el.dataset.coutDe];
    // La route ne rend que les lignes qui disent quelque chose.
    if (!d) return "";
    return `<div><b>${annee}</b> : ${echapper(d.phrase)}</div>`;
  };
  el.innerHTML = `<span class="discret">${aideDe("cout_attente")}</span>`;
  // Chaque année répond pour elle : un refus se dit à la place de son coût, sans cacher l'autre, et cette année se
  // redemande à la prochaine fiche ouverte.
  const lues = await Promise.allSettled([coutsDe(an), coutsDe(an - 1)]);
  if (!el.isConnected) return;
  el.innerHTML = [an, an - 1].map((annee, i) => {
    const l = lues[i];
    if (l.status === "fulfilled") return ligne(l.value, annee);
    delete COUTS[annee];
    return `<div><b>${annee}</b> : <span class="discret">${echapper(l.reason.message)}</span></div>`;
  }).join("");
}

/* L'ONGLET MÉTIERS. L'éditeur : « les métiers, c'est vraiment
 * un onglet à part : on a les métiers de base de notre convention, on peut
 * en rajouter » — et les cocher ou les décocher. Ce qui est coché se
 * propose dans la fiche d'un salarié et dans un engagement ; rien d'autre
 * ne change, aucun calcul. Par famille, repliée, avec son compte ; la
 * recherche ouvre ce qu'elle trouve. Les métiers des autres conventions, la
 * route ne les rend que si on le demande (`autres_conventions`). Un métier qui manque se crée en en
 * copiant un, et un métier créé se modifie : ce sont les gestes que la
 * route rend (`gestes`, et `modifier` de chaque métier créé), que le
 * dessinateur commun dessine (`js/avance.js`). */
let METIERS_TOUS = false;
let METIERS_FILTRE = "";

async function dessinerMetiers(cible) {
  let r;
  try { r = await api("metiers-catalogue", { autres_conventions: METIERS_TOUS }); }
  catch (e) { cible.innerHTML = `<p class="discret">${htmlDuRefus(e)}</p>`; return; }
  const sansAccent = (t) => String(t).normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  const peindre = () => {
    const filtre = sansAccent(METIERS_FILTRE.trim());
    const vus = r.metiers.filter((m) => !filtre || sansAccent(m.libelle).includes(filtre) || sansAccent(m.code).includes(filtre));
    const familles = [...new Set(vus.map((m) => m.famille))];
    const retenus = r.metiers.filter((m) => m.retenu).length;
    document.getElementById("metiers-compte").innerHTML =
      `<span>Métiers cochés</span> <b>${retenus}</b>`;
    document.getElementById("metiers-liste").innerHTML = familles.length ? familles.map((f) => {
      const dedans = vus.filter((m) => m.famille === f);
      const n = dedans.filter((m) => m.retenu).length;
      return `<details class="metiers-famille" data-famille="${echapper(f)}"${filtre ? " open" : ""}>
        <summary><b>${echapper(f)}</b> <span class="discret">${n} / ${dedans.length}</span></summary>
        <div class="metiers-colonnes">${dedans.map((m) => `
          <span>${coche(`<input type="checkbox" data-code="${echapper(m.code)}"${m.retenu ? " checked" : ""}>`,
            `${echapper(m.libelle)}${m.de ? ` <span class="discret">· autre convention</span>` : ""}`, { titre: m.code + (m.de ? " — " + m.de : "") })}${m.modifier ? ` <span data-gestes-du="${echapper(m.code)}">${boutonsDesGestes([m.modifier])}</span>` : ""}</span>`).join("")}</div>
      </details>`;
    }).join("") : `<p class="discret">Aucun métier</p>`;
    // Les gestes d'un métier créé : chacun dans sa place, branché seul.
    r.metiers.filter((m) => m.modifier).forEach((m) => {
      const place = document.querySelector(`[data-gestes-du="${CSS.escape(m.code)}"]`);
      if (place) brancherLesGestes(place, [m.modifier], { titre: m.libelle, modifie: true }, apresUnGeste);
    });
    document.querySelectorAll("#metiers-liste input[data-code]").forEach((c) => {
      c.onchange = async () => {
        try {
          await api("metier-retenu", { code: c.dataset.code, retenu: c.checked });
          const m = r.metiers.find((y) => y.code === c.dataset.code);
          if (m) m.retenu = c.checked;
          const garde = [...document.querySelectorAll("#metiers-liste details[open]")].map((d) => d.dataset.famille);
          peindre();
          document.querySelectorAll("#metiers-liste details").forEach((d) => {
            if (garde.includes(d.dataset.famille)) d.open = true;
          });
        } catch (e) { c.checked = !c.checked; dire(e, "erreur"); }
      };
    });
  };
  cible.innerHTML = `
    <div class="carte">
      <h2>Métiers de la compagnie</h2>
      <p class="note">${echapper(r.phrase)}</p>
      <div class="metiers-outils">
        <input type="search" id="metiers-filtre" placeholder="Chercher"
               value="${echapper(METIERS_FILTRE)}">
        ${coche(`<input type="checkbox" id="metiers-tous"${METIERS_TOUS ? " checked" : ""}>`, "autres conventions aussi")}
        <span id="metiers-compte" class="discret"></span>
      </div>
      <p id="metiers-gestes">${boutonsDesGestes(r.gestes)}</p>
      <div id="metiers-liste"></div>
    </div>`;
  // Après un geste, l'état relu (la carte propose les métiers de la route etat), puis l'onglet redessiné.
  const apresUnGeste = async () => {
    try { await relireEtat(); } catch (e) { dire(e, "erreur"); }
    await dessinerMetiers(cible);
  };
  brancherLesGestes(document.getElementById("metiers-gestes"), r.gestes, {}, apresUnGeste);
  document.getElementById("metiers-filtre").oninput = (e) => { METIERS_FILTRE = e.target.value; peindre(); };
  document.getElementById("metiers-tous").onchange = (e) => { METIERS_TOUS = e.target.checked; dessinerMetiers(cible); };
  peindre();
}


/* L'ONGLET RUBRIQUES (sous « Avancé »). La route du sous-onglet (`data-route`) rend le tableau des rubriques, le geste
 * qui en copie une et celui qui renomme une rubrique de la compagnie, et « Proposées en tête de liste » : les « Pour »
 * (tous les salariés, sans métier, puis chaque métier), et celui qu'elle lit (`choisi`), ses rubriques citées, cochées
 * ou non, et le geste de chaque case (`cocher`) ; choisir un autre « Pour » relit la route pour lui, et rien d'autre ne
 * s'y décide. */
let RUBRIQUES_POUR = null;

async function dessinerRubriques(cible) {
  const route = document.querySelector('.sous-onglets button[data-fiche="rubriques"]').dataset.route;
  let r;
  try { r = await api(route, { metier: RUBRIQUES_POUR }); }
  catch (e) { cible.innerHTML = `<p class="discret">${htmlDuRefus(e)}</p>`; return; }
  poserLesRubriques(cible, r);
}

function poserLesRubriques(cible, r) {
  const t = r.en_tete;
  const p = t.choisi;
  RUBRIQUES_POUR = p.metier;
  // Copier ou renommer rend l'onglet pour tous les salariés : on relit celui qu'on regardait.
  const apres = () => dessinerRubriques(cible);
  cible.innerHTML = `
    <div class="carte">
      <h2>${echapper(r.titre)}</h2>
      <p class="note">${echapper(r.phrase)}</p>
      <p id="rubriques-gestes">${boutonsDesGestes(r.gestes)}</p>
      <table class="rubriques">
        <thead><tr><th>${echapper(r.colonnes[0])}</th><th>${echapper(r.colonnes[1])}</th><th></th></tr></thead>
        <tbody>${r.rubriques.map((x, i) => `<tr>
          <td>${echapper(x.libelle)}</td><td>${echapper(x.unite)}</td>
          <td class="discret">${echapper(x.de)}${x.renommer ? ` <span data-renommer="${i}">${boutonsDesGestes([x.renommer])}</span>` : ""}</td>
        </tr>`).join("")}</tbody>
      </table>
    </div>
    <div class="carte">
      <h2>${echapper(t.titre)}</h2>
      <p class="note">${echapper(t.phrase)}</p>
      <label class="case">${echapper(t.pour)}
        ${listeQuiSeCherche(`id="rubriques-pour"${attributsDuChoix(t.choix)}`, optionsDuChoix(p.metier, t.choix))}
      </label>
      <div id="rubriques-citees"></div>
    </div>`;
  brancherLesGestes(document.getElementById("rubriques-gestes"), r.gestes, {}, apres);
  r.rubriques.forEach((x, i) => {
    const place = cible.querySelector(`[data-renommer="${i}"]`);
    if (place) brancherLesGestes(place, [x.renommer], { titre: x.libelle }, apres);
  });
  const peindre = () => {
    const zone = document.getElementById("rubriques-citees");
    zone.innerHTML = `<div class="metiers-colonnes">${p.rubriques.map((x, i) => `
        <span>${coche(`<input type="checkbox" data-citee="${i}"${x.proposee ? " checked" : ""}${x.cocher ? "" : " disabled"}>`, echapper(x.libelle))}${x.dit ? ` <span class="discret">${echapper(x.dit)}</span>` : ""}</span>`).join("")}</div>
      ${p.remettre ? `<p id="rubriques-remettre">${boutonsDesGestes([p.remettre])}</p>` : ""}`;
    zone.querySelectorAll("input[data-citee]").forEach((c) => {
      const x = p.rubriques[+c.dataset.citee];
      c.onchange = async () => {
        let y;
        try { y = await api(x.cocher.route, x.cocher.charge); }
        catch (e) { c.checked = !c.checked; dire(e, "erreur"); return; }
        dire(y.phrase);
        poserLesRubriques(cible, y);
      };
    });
    const remettre = document.getElementById("rubriques-remettre");
    if (remettre) brancherLesGestes(remettre, [p.remettre], {}, apres);
  };
  document.getElementById("rubriques-pour").onchange = (e) => { RUBRIQUES_POUR = e.target.value || null; dessinerRubriques(cible); };
  peindre();
}

/* SUPPRIMER LA COMPAGNIE , sous la fiche Employeur. Le moteur dit si elle se supprime
   (`supprimable` de la route `etat` : jamais une fictive livrée, qui se remet à zéro) et ce que la boîte demande
   (`compagnie-supprimer`, sans `confirme`) : ce qui sera effacé ; une compagnie réelle, le rappel de la conservation des
   bulletins, la sauvegarde si un Drive est lié, puis le mot de passe du logiciel (le popup de chaque acte qui engage,
   `demanderMotDePasse`). La même route, confirmée, supprime ; la page revient à l'accueil. */
function dessinerSuppression() {
  const zone = document.getElementById("config-suppression");
  if (!zone) return;
  if (FICHE_ACTIVE !== "entreprise" || !ETAT || !ETAT.supprimable) { zone.innerHTML = ""; return; }
  zone.innerHTML = `<div class="encart attention suppression-compagnie">
      <b>Supprimer la compagnie</b>
      ${echapper(ETAT.suppression)}
      <div class="actions"><button type="button" class="secondaire alerte" id="supprimer-compagnie">Supprimer la compagnie</button></div>
    </div>`;
  document.getElementById("supprimer-compagnie").onclick = boiteSuppression;
}

async function boiteSuppression() {
  let q;
  try { q = await api("compagnie-supprimer"); }
  catch (e) { dire(e, "erreur"); return; }
  // Une compagnie qui ne se supprime pas : le moteur dit pourquoi.
  if (!q.genre) { dire(q.phrase, "erreur"); return; }
  const reelle = q.genre === "reelle";
  const s = q.sauvegarde;
  const sauvegarde = reelle && s && s.liee
    ? `<p>${echapper(s.phrase)}</p>
       <p><button type="button" class="secondaire" id="sup-sauvegarder">Sauvegarder maintenant</button>
       <span class="discret" id="sup-sauvegarde-etat"></span></p>`
    : "";
  ouvrirBoite(`<h3>${echapper(q.titre_dit)}</h3>
    <p>${echapper(q.avertissement)}</p>
    ${reelle ? `<p>${echapper(q.conservation)}</p>` : ""}
    ${sauvegarde}
    <p class="erreur" id="sup-erreur"></p>
    <div class="actions">
      <button type="button" class="secondaire" id="sup-annuler">Annuler</button>
      <button type="button" class="secondaire alerte" id="sup-confirmer">Supprimer définitivement</button>
    </div>`);
  document.getElementById("sup-annuler").onclick = fermerBoite;
  const bSauve = document.getElementById("sup-sauvegarder");
  if (bSauve) bSauve.onclick = async () => {
    const etat = document.getElementById("sup-sauvegarde-etat");
    bSauve.disabled = true;
    etat.textContent = "…";
    try {
      const v = await api("sauvegarde-maintenant");
      etat.textContent = v.phrase;
    } catch (e) { etat.innerHTML = htmlDuRefus(e); }
    bSauve.disabled = false;
  };
  document.getElementById("sup-confirmer").onclick = async () => {
    let mdp = "";
    if (q.demande) {
      mdp = await demanderMotDePasse(q.demande);
      if (mdp === null) return;
    }
    try {
      await api("compagnie-supprimer", { confirme: true, ...(mdp ? { motdepasse: mdp } : {}) });
      location.replace("/");
    } catch (e) { document.getElementById("sup-erreur").innerHTML = htmlDuRefus(e); }
  };
}
