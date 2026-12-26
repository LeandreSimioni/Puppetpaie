#!/usr/bin/env node
/* CHAQUE BOUTON VA JUSQU'AU BOUT (Léandre, 15/12/2026 : « on peut pas verifier tous les boutons ? »).
 *
 * Le 14/12/2026, « Préparer les virements » écrivait bien son fichier, puis la page demandait à la fenêtre d'ouvrir un
 * chemin vide : la personne voyait « Les arguments d'un geste de la fenêtre sont une liste de textes et de oui-non. »
 * (ticket #938). Le garde « chaque route se clique » (`cliquable.js`) regarde que tout se voit et reçoit le clic, sans
 * rien écrire ; celui-ci, sur une copie du Fil de Fer, clique chaque bouton de chaque place et regarde ce qui revient :
 * le geste, sa boîte telle qu'elle est pré-remplie, puis la boîte du fichier qu'il a écrit (« Télécharger »,
 * « Ouvrir le dossier »).
 *
 * Une faute :
 *   - une erreur du JavaScript de la page ;
 *   - un geste de la fenêtre (`/lanceur/<nom>`) que la fenêtre ne sait pas lire (400) : la page lui a mal parlé ;
 *   - une route (`/api/<route>`) qui répond 500, ou dont le refus est d'une classe qui dit que la page ou le moteur a
 *     failli (`FAUTES`) ; un refus ordinaire (une case à remplir, un manque de la compagnie) n'en est pas une ;
 *   - un téléchargement que l'adresse rendue ne sert pas ;
 *   - sur la paie, après un clic, un écran qui ne suit pas le moteur (`ecranSuit`) : une carte ouverte sans « Retirer
 *     cet engagement », ou des étapes qui ne disent pas ce que la route `etat-du-mois` rend ;
 *   - MÊME LOGICIEL (Léandre, 24/12/2026 : « même logiciel, c'est même logiciel ») : ce qu'un clic ouvre (une boîte, un
 *     rang déplié, une carte), et que la même route, servie à la ligne de commande par la fenêtre, n'ouvre pas de même,
 *     avec le même texte (les heures, les blancs et ce qu'une carte ouverte porte de saisie mis à part), depuis un autre onglet (`seMontreServi`) ; une boîte ouverte sous une autre, où l'agent ne revient
 *     pas ; un refus servi que la page ne dit pas ;
 *   - LA MÊME CHOSE LUE (Léandre, 25/12/2026 : « j'aurais bien aimé que ça soit la même chose que je vois que l'agent ») :
 *     un mot ou un nombre de ce qu'un clic ouvre, que `moteur route --texte` ne dit pas de la même route (`ceQuiSeTait`) ;
 *   - un texte coupé dans ce qu'une ouverture (une carte, un repli) ou une boîte montre (`coupes.js`) : le garde
 *     « chaque route se clique » ne regarde que ce qui se voit sans rien ouvrir ;
 *   - ce qu'une route envoie et que la page n'emploie jamais (`jamais-lus.js`) : personne ne le voit, il s'ôte du
 *     moteur.
 * Les actes réels (`acte` : `engage`) ne se cliquent jamais.
 *
 *   PUPPETPAIE_ATELIER=<moteur-atelier> node atelier/outils/garde/tout-cliquer.js <dossier de travail neuf> */
"use strict";
const path = require("path");
const fs = require("fs");
const { execFileSync } = require("child_process");
const banc = require("../banc/banc.js");
const { coupes } = require("./coupes.js");
const { noterCeQuiSeLit, jamaisLus, motsDeLaPage } = require("./jamais-lus.js");

const JOUR = "2026-12-12";

/** Les classes d'un refus qui disent que la page a mal demandé ou que le moteur a failli (`socle::echec::Classe`). */
const FAUTES = new Set(["MalFormee", "DemandeIllisible", "DefautDuLogiciel", "Panique"]);

/** Combien d'ouvertures (un repli, une carte) un chemin traverse au plus avant son clic. */
const PROFONDEUR = 3;

/** Les boutons qui ne sont pas des gestes : la navigation que le garde fait lui-même, et la boîte du bandeau. */
const PAS_UN_GESTE = "button[data-vue], [data-place], [data-categorie], #signaler";

/** La page posée : plus rien ne bouge depuis 300 ms (au plus 3 s), comme dans `cliquable.js`. */
async function posee(page) {
  await page.evaluate(() => new Promise((fini) => {
    let t = setTimeout(arret, 300);
    const o = new MutationObserver(() => { clearTimeout(t); t = setTimeout(arret, 300); });
    const fin = setTimeout(arret, 3000);
    function arret() { o.disconnect(); clearTimeout(fin); fini(); }
    o.observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true });
  })).catch(() => {});
}

async function principal() {
  const dossier = process.argv[2];
  if (!dossier) { process.stderr.write("usage : tout-cliquer.js <dossier de travail neuf>\n"); process.exit(2); }
  if (fs.existsSync(dossier)) fs.rmSync(dossier, { recursive: true });
  const depot = path.join(__dirname, "..", "..", "..");
  const atelier = (args, input) => execFileSync(process.env.PUPPETPAIE_ATELIER, args,
    { input, env: { ...process.env, PUPPETPAIE_CODE: path.join(depot, "logiciel", "donnees") }, stdio: ["pipe", "pipe", "ignore"] });
  await banc.lancer(dossier, { jour: JOUR });
  const fil = path.join(dossier, "installation", "fictives", "fictive-fil-de-fer");
  if (!fs.existsSync(fil)) atelier(["scenario", "livrer", path.join(depot, "atelier", "fictives", "fictive-fil-de-fer"), fil, "--jusqu-au", JOUR]);
  const plan = JSON.parse(atelier(["route", "--racine", fil, "--date", JOUR], JSON.stringify({ route: "plan-des-routes", charge: {} }))).resultat.routes;
  const engage = new Set(plan.filter((f) => f.acte && f.acte.startsWith("engage")).map((f) => f.nom));
  // Les routes que la page montre : toutes, sauf les lectures avancées (le catalogue), faites pour la ligne de commande.
  const montrees = new Set(plan.filter((f) => f.ecran || !f.avance).map((f) => f.nom));
  const fautes = [];
  // Ce que le moteur dit, à l'instant, de la compagnie que la page montre : la même route, par la ligne de commande.
  const lire = (d) => JSON.parse(atelier(["route", "--racine", fil, "--date", JOUR], JSON.stringify(d)));
  // Les cartes validées ouvertes de leur ligne, puis réduites d'un clic à côté (`seReduitDUnClicACote`).
  let cartesVerifiees = 0;
  // Les textes coupés de ce qu'une ouverture ou une boîte montre (`coupes`), une fois chacun.
  const coupesVues = new Set();
  const chercherLesCoupes = async (ou) => {
    for (const [cle, f] of await page.evaluate(coupes, "body")) if (!coupesVues.has(cle + f)) { coupesVues.add(cle + f); fautes.push(`${ou} : ${f}`); }
  };
  // Ce qu'un clic a ouvert et que la ligne de commande a rouvert (`seMontreServi`), une fois par lecture.
  const servies = new Map();
  // Ce que lit l'agent : la même route, en texte ; et les mots que la page écrit d'elle-même, qu'aucune réponse ne porte.
  const ecrit = (d) => atelier(["route", "--racine", fil, "--date", JOUR, "--texte"], JSON.stringify(d)).toString();
  const deLaPage = JSON.stringify(lire({ route: "mots-de-la-page", charge: {} }));
  const servir = (d) => banc.appeler(banc.lireEtat(dossier), "/ligne-de-commande", { racine: fil, entree: JSON.stringify(d) });
  let ou = "l'ouverture";
  let page, fermer;
  try {
    ({ page, fermer } = await banc.ouvrir(dossier));
    page.on("pageerror", (e) => fautes.push(`${ou} : erreur de la page, ${e.message}`));
    page.on("response", (r) => {
      const chemin = new URL(r.url()).pathname;
      const lanceur = chemin.match(/^\/lanceur\/([^/]+)$/);
      const api = chemin.match(/^\/api\/([^/]+)$/);
      if (!lanceur && !api) {
        if (chemin.startsWith("/fichier-ecrit") && r.status() >= 400) fautes.push(`${ou} : le téléchargement répond ${r.status()} (${chemin})`);
        return;
      }
      const nom = (lanceur || api)[1];
      const ici = ou;
      r.json().then((d) => {
        const refus = d && d.ok === false ? d.refus || {} : null;
        if (lanceur && (r.status() === 400 || (refus && refus.classe === "DemandeIllisible"))) {
          fautes.push(`${ici} : la fenêtre ne sait pas lire le geste « ${nom} » que la page lui envoie (${(refus && refus.phrase) || r.status()})`);
        } else if (api && (r.status() >= 500 || (refus && FAUTES.has(refus.classe)))) {
          fautes.push(`${ici} : la route ${nom} refuse en ${refus ? refus.classe : r.status()}, « ${refus ? refus.phrase : ""} »`);
        }
      }, () => { if (r.status() >= 500) fautes.push(`${ici} : ${nom} répond ${r.status()}`); });
    });

    const ouvrirLaCompagnie = async () => {
      await page.goto(new URL("/", page.url()).href);
      await page.locator(".tuile", { hasText: "Fil de Fer" }).first().click();
      await page.waitForSelector("button[data-vue]", { timeout: 60000 });
      await posee(page);
      for (let i = 0; i < 3 && await page.isVisible("#voile"); i++) await page.click("#voile", { position: { x: 5, y: 5 } });
    };
    await page.addInitScript(noterCeQuiSeLit, [...engage]);
    await page.waitForSelector(".tuile.ajouter");
    await ouvrirLaCompagnie();

    const onglets = await page.$$eval("button[data-vue]", (b) => b.map((x) => x.dataset.vue));
    for (const vue of onglets) {
      // Arriver à une place : l'onglet, puis sa porte.
      const aller = async (p) => {
        if (!(await page.isVisible("button[data-vue]"))) await ouvrirLaCompagnie();
        await fermerLesBoites(page);
        await page.click(`button[data-vue="${vue}"]`, { timeout: 5000 }).catch(() => {});
        if (p) {
          const porte = page.locator(`[data-fiche="${p.fiche}"][data-place="${p.place}"]`).first();
          await porte.click({ timeout: 3000 }).catch(() => {});
        }
        await posee(page);
      };
      await aller(null);
      const places = await page.$$eval(`#vue-${vue} [data-place]`, (b) => b.map((x) => ({ place: x.dataset.place, fiche: x.dataset.fiche })))
        .catch(() => []);
      const nomDeLOnglet = (await page.textContent(`button[data-vue="${vue}"]`)).trim();
      for (const p of [null, ...places]) {
        await aller(p);
        const lieu = p ? p.place : nomDeLOnglet;
        // CE QUI SE CLIQUE, ET CE QUI S'OUVRE : un bouton va jusqu'au bout ; un repli (« Avancé », un état des Exports) et
        // une ligne qui s'ouvre (une carte) s'ouvrent, et ce qu'ils montrent de neuf se clique à son tour, jusqu'à
        // `PROFONDEUR` ouvertures. Un chemin se rejoue depuis la place à chaque clic : la place, puis chaque ouverture.
        const depart = await releve(page, vue);
        process.stderr.write(`— ${lieu} : ${depart.length} chose(s) à cliquer\n`);
        if (!depart.length && process.env.TOUT_CLIQUER_IMAGES) {
          await page.screenshot({ path: path.join(process.env.TOUT_CLIQUER_IMAGES, `${lieu.replace(/[^\p{L}\d]+/gu, "-")}.png`) }).catch(() => {});
        }
        const file = depart.map((c) => ({ chemin: [], cible: c, connus: depart }));
        while (file.length) {
          const { chemin, cible, connus } = file.shift();
          if (!cible.libelle || (cible.route && engage.has(cible.route))) continue;
          await aller(p);
          let perdu = null;
          for (const c of chemin) if (!perdu && !(await cliquer(page, vue, c))) perdu = c;
          if (perdu) {
            // La ligne d'une carte qu'on a déjà ouverte une fois ne se perd pas en chemin.
            // Un geste déjà cliqué (« Retirer cet engagement ») a pu l'ôter : il y a alors moins de lignes qu'au départ.
            const lignes = (await releve(page, vue)).filter((c) => c.carte).length;
            if (perdu.carte && lignes >= depart.filter((c) => c.carte).length) {
              fautes.push(`${lieu} › « ${perdu.libelle} » : la ligne de la carte n'est plus là pour l'ouvrir`);
            }
            continue;
          }
          ou = [lieu, ...chemin.map((c) => `« ${c.libelle} »`), `« ${cible.libelle} »`].join(" › ");
          process.stderr.write(`${ou}\n`);
          if (!(await cliquer(page, vue, cible))) {
            if (cible.carte) fautes.push(`${ou} : la ligne de la carte n'est plus là pour l'ouvrir`);
            continue;
          }
          if (cible.ouvre) {
            const vus = chemin.length + 1 < PROFONDEUR ? await releve(page, vue) : null;
            await chercherLesCoupes(ou);
            if (vue === "paie") for (const e of await ecranSuit(page, lire)) fautes.push(`${ou} : ${e}`);
            if (cible.carte) {
              const faute = await seReduitDUnClicACote(page);
              if (faute) fautes.push(`${ou} : ${faute}`);
              else cartesVerifiees += 1;
            }
            const autrement = await seMontreServi(page, vue, servir, servies, (d) => ecrit(d) + deLaPage);
            if (autrement) fautes.push(`${ou} : ${autrement}`);
            if (!vus) continue;
            const cle = (c) => `${c.sorte}|${c.libelle}|${c.rang}`;
            const deja = new Set(connus.map(cle));
            for (const n of vus.filter((c) => !deja.has(cle(c)))) file.push({ chemin: [...chemin, cible], cible: n, connus: vus });
            continue;
          }
          await posee(page);
          await chercherLesCoupes(ou);
          const autrement = await seMontreServi(page, vue, servir, servies, (d) => ecrit(d) + deLaPage);
          if (autrement) fautes.push(`${ou} : ${autrement}`);
          if (!(await suivreLaBoite(page, engage, ou, (x) => { ou = x; }))) fautes.push(`${ou} : sa boîte ne se ferme pas d'un clic à côté`);
          else if (vue === "paie") {
            await posee(page);
            for (const e of await ecranSuit(page, lire)) fautes.push(`${ou} : ${e}`);
          }
        }
      }
    }
    ou = "l'agent revient à la boîte d'avant";
    const boites = [...servies].filter(([, s]) => s === "boite").map(([l]) => l);
    if (boites.length < 2 || ![...servies.values()].includes("deplie") || ![...servies.values()].includes("carte")) {
      fautes.push(`même logiciel : le garde n'a pas vu deux boîtes, un rang déplié et une carte (${JSON.stringify([...servies])})`);
    } else {
      await fermerLesBoites(page);
      for (const l of [boites[0], boites[1], boites[0]]) {
        await servir(demandeDe(l));
        if (!(await vientAuDessus(page, l))) fautes.push(`${ou} : ${l} ne se montre pas`);
      }
      await fermerLesBoites(page);
      const refus = await servir({ route: "etat-du-mois", charge: { mois: "pas un mois" } });
      await posee(page);
      const dit = await page.innerText("#message").catch(() => "");
      if (refus.ok || !dit.includes(refus.refus.phrase.slice(0, 30))) fautes.push(`un refus servi à la ligne de commande ne se dit pas à l'écran (« ${dit} »)`);
    }
    fautes.push(...jamaisLus(await page.evaluate(() => window.__garde_textes), montrees, motsDeLaPage(path.join(depot, "logiciel", "interface"))));
    // Le Fil de Fer a des engagements validés : aucune carte ouverte puis réduite d'un clic à côté, c'est que le garde ne
    // l'a pas vérifié.
    if (onglets.includes("paie") && !cartesVerifiees) fautes.push("Engagements : aucune carte validée ouverte puis réduite d'un clic à côté");
  } finally {
    if (fermer) await fermer();
    banc.arreter(dossier);
  }
  if (fautes.length) {
    process.stdout.write(`${fautes.length} bouton(s) à revoir :\n${fautes.map((f) => "  - " + f).join("\n")}\n`);
    process.exit(1);
  }
  process.stdout.write("Chaque bouton va jusqu'au bout.\n");
}

/** L'ÉCRAN SUIT CE QUE LE MOTEUR DIT, après un clic (tickets #1005, #1006, #1008) : chaque carte qui n'est pas une
 *  ligne fermée (en saisie, validée et rouverte, ou dont la page ne sait pas dire l'état) montre « Retirer cet
 *  engagement » (`retirer`, ou `annuler` d'une carte neuve) : une carte rendue a toujours ses gestes, et dit si elle est
 *  validée, même quand ses états refusent ; les étapes du mois affiché disent ce que la route `etat-du-mois` rend à cet
 *  instant (`lire`). Rend les écarts, en phrases. */
async function ecranSuit(page, lire) {
  const ecarts = [];
  const sansRetirer = await page.$$eval("#engagements .engagement:not(.validee), #engagements .engagement.en-modification",
    (cartes) => cartes.filter((d) => !d.querySelector(".etats .retirer-engagement, .etats .v-annuler")).length)
    .catch(() => 0);
  if (sansRetirer) ecarts.push(`${sansRetirer} carte(s) ouverte(s) sans « Retirer cet engagement »`);
  const mois = await page.inputValue("#mois").catch(() => "");
  if (!mois || !(await page.isVisible("#actions-mois .etapes"))) return ecarts;
  const montre = await page.$$eval("#actions-mois .kase .quoi", (q) => q.map((x) => x.textContent.replace(/\s+/g, " ").trim()));
  const r = lire({ route: "etat-du-mois", charge: { mois } });
  if (!r.ok) return ecarts;
  // Ce que chaque case d'étape dit (`dessinerCase`, js/actes.js) : son compte et son mot ; une étape faite sans mot n'en
  // dit pas.
  const attendus = r.resultat.etapes.flatMap((et) => et.groupes)
    .filter((g) => g.coupee || g.etat !== "fait" || g.quoi)
    .map((g) => [g.compte_texte, g.quoi].filter(Boolean).join(" ").replace(/\s+/g, " ").trim()).filter(Boolean);
  const vus = montre.filter(Boolean);
  if (JSON.stringify(vus) !== JSON.stringify(attendus)) {
    ecarts.push(`les étapes de ${mois} montrent ${JSON.stringify(vus)}, le moteur dit ${JSON.stringify(attendus)}`);
  }
  return ecarts;
}

/** Ce qui se clique dans la vue `vue`, visible : chacun par sa sorte (`bouton`, ou ce qui s'ouvre : `repli`, `ligne`),
 *  son libellé (sa première ligne) et son rang parmi ceux de même sorte et de même libellé. */
async function releve(page, vue) {
  return page.evaluate(([vue, pas]) => {
    const vus = new Map();
    const sorte = (x) => (x.matches("summary") ? "repli" : x.matches(".ouvrable") ? "ligne" : "bouton");
    return [...document.querySelectorAll(`#vue-${vue} :is(button, summary, .ouvrable)`)]
      .filter((x) => x.checkVisibility() && !x.disabled && !x.matches(pas) && !(x.matches("summary") && x.parentElement.open))
      .map((x) => {
        const s = sorte(x);
        const libelle = (x.innerText.trim().split("\n")[0] || "").trim();
        const cle = `${s}|${libelle}`;
        const rang = vus.get(cle) || 0;
        vus.set(cle, rang + 1);
        // La ligne d'un engagement validé : son clic ouvre sa carte, qu'un clic à côté réduit (`seReduitDUnClicACote`).
        const carte = s === "ligne" && !!x.closest("#engagements .engagement");
        return { sorte: s, libelle, rang, route: x.dataset.route || null, ouvre: s !== "bouton", carte };
      });
  }, [vue, PAS_UN_GESTE]);
}

/** Clique la chose `c` (relevée par `releve`) ; rend faux si elle n'est plus là. */
async function cliquer(page, vue, c) {
  const h = await page.evaluateHandle(([vue, c]) => {
    const sel = c.sorte === "repli" ? "summary" : c.sorte === "ligne" ? ".ouvrable" : "button";
    return [...document.querySelectorAll(`#vue-${vue} ${sel}`)]
      .filter((x) => x.checkVisibility() && (x.innerText.trim().split("\n")[0] || "").trim() === c.libelle)[c.rang] || null;
  }, [vue, c]);
  const el = h.asElement();
  if (!el) return false;
  await el.click({ timeout: 3000 }).catch(() => {});
  await posee(page);
  return true;
}

/** CE QU'UN CLIC A OUVERT : la boîte d'un geste qui demande ses cases se valide telle qu'elle est pré-remplie ; la
 *  boîte d'un fichier écrit se clique, « Télécharger » puis « Ouvrir le dossier » ; puis tout se ferme. */
async function suivreLaBoite(page, engage, ou, poser) {
  if (await page.isVisible("#geste-ok")) {
    poser(`${ou} › sa boîte validée`);
    await page.click("#geste-ok", { timeout: 3000 }).catch(() => {});
    await posee(page);
  }
  for (const sel of ["#boite [data-fichier-telecharger]", "#boite [data-fichier-dossier]"]) {
    if (await page.isVisible(sel)) {
      poser(`${ou} › ${(await page.innerText(sel)).trim()}`);
      await page.click(sel, { timeout: 3000 }).catch(() => {});
      await posee(page);
    }
  }
  return fermerLesBoites(page);
}

/** UNE CARTE VALIDÉE OUVERTE SE RÉDUIT D'UN CLIC À CÔTÉ (`js/carte.js`, `reduireLaCarte`), comme la personne, après
 *  un clic sur sa ligne : un clic sur le texte du titre « Les engagements », hors de toute carte et de tout geste ;
 *  ouverte d'un clic, rien n'y est modifié, et aucune boîte ne s'ouvre. Rend la faute : la ligne n'a pas ouvert sa
 *  carte, le clic à côté n'a pas pu se faire, une boîte s'est ouverte, ou la carte reste ouverte ; `null` quand elle
 *  s'est réduite. */
async function seReduitDUnClicACote(page) {
  const ouvertes = () => page.locator("#engagements .engagement.validee.en-modification").count();
  if (!(await ouvertes())) return "sa ligne n'ouvre pas sa carte";
  try {
    await page.click("#vue-paie .col-saisie > h2", { position: { x: 4, y: 4 }, timeout: 3000 });
  } catch (e) {
    return `le clic à côté de la carte ouverte ne se fait pas (${String(e.message).split("\n")[0]})`;
  }
  await posee(page);
  // Ouverte d'un clic, elle n'a rien de modifié : le clic à côté n'ouvre aucune boîte.
  if (await page.isVisible("#voile:not(.cachee)")) {
    await fermerLesBoites(page);
    return "le clic à côté d'une carte ouverte sans rien changer ouvre une boîte";
  }
  return (await ouvertes()) === 0 ? null : "la carte ouverte ne se réduit pas d'un clic à côté";
}

/** La demande que porte une lecture de la page (`lectureDuRang` : sa route, puis sa charge). */
const demandeDe = (l) => ({ route: l.split(" ", 1)[0], charge: JSON.parse(l.slice(l.indexOf(" "))) });

/** La boîte de cette lecture est-elle celle qu'on voit, au plus tard dans cinq secondes ? */
async function vientAuDessus(page, lecture) {
  const vue = await page.waitForFunction((l) => {
    const b = BOITES_OUVERTES.findLast((x) => x.cible.isConnected);
    return b && b.lecture === l && !document.getElementById("voile").classList.contains("cachee");
  }, lecture, { timeout: 5000 }).then(() => true, () => false);
  await posee(page);
  return vue;
}

/** LES LIGNES DE L'ÉCRAN `vu` DONT UN MOT OU UN NOMBRE MANQUE À CE QUE LIT L'AGENT (`lu`) : un montant s'y compare au chiffre
 *  (« 1 401,36 » et « 1401.36 »), un jour à sa date (« 29/12/2026 » ou « 29 », et « 2026-12-29 »), un titre au nom de sa case
 *  (« Quantité » et « quantite »). Deux nombres que sépare une tabulation, deux cases d'un tableau, en restent deux. */
function ceQuiSeTait(vu, lu) {
  const range = (t) => t.normalize("NFD").replace(/\p{M}/gu, "").replace(/(\d{4})-(\d\d)-(\d\d)/g, "$3/$2/$1").replace(/(\d)[ \u00a0\u202f](?=\d{3}(\D|$))/g, "$1").replace(/(\d),(?=\d)/g, "$1.").toLowerCase();
  const mots = (t) => range(t).match(/\d+(?:[./]\d+)*|\p{L}{3,}/gu) || [];
  const connus = new Set(mots(lu));
  const nombres = new Set([...connus].filter((m) => /^[\d./]+$/.test(m)).flatMap((m) => m.split("/")).map(Number));
  return vu.split("\n").map((l) => l.trim()).filter((l) => mots(l).some((m) => !connus.has(m) && !(/^[\d.]+$/.test(m) && nombres.has(Number(m)))));
}

/** CE QU'UN CLIC VIENT D'OUVRIR S'OUVRE DE MÊME QUAND L'AGENT LE DEMANDE : la boîte du dessus, le dernier rang déplié, ou la
 *  carte ouverte, son texte relevé ; puis la page part sur un autre onglet, la même route se sert par la fenêtre
 *  (`servir`), et le même écran doit revenir, le même texte dedans (les heures mises à part). Rend l'écart, ou `null`. */
async function seMontreServi(page, vue, servir, servies, lu) {
  const regarder = () => page.evaluate((vue) => {
    const boite = !document.getElementById("voile").classList.contains("cachee") && BOITES_OUVERTES.findLast((b) => b.cible.isConnected);
    if (boite) return { sorte: "boite", lecture: boite.lecture, texte: document.getElementById("boite").innerText };
    if (!document.getElementById("voile").classList.contains("cachee")) return null;
    const rang = [...document.querySelectorAll(`#vue-${vue} details.rang-deplie[open]`)].filter((d) => d.checkVisibility() && !d.querySelector("details.rang-deplie[open]")).at(-1);
    if (rang) return { sorte: "deplie", lecture: rang.dataset.lecture, texte: rang.querySelector(".rang-dedans").innerText };
    const carte = document.querySelector("#engagements .engagement.en-modification");
    if (!carte) return null;
    // La bulle d'un « ? » est la réponse d'une autre route : elle ne se compare pas à celle de la carte.
    const bulles = [...carte.querySelectorAll(".ligne-bulle:not([hidden])")];
    bulles.forEach((b) => { b.hidden = true; });
    const texte = carte.innerText;
    bulles.forEach((b) => { b.hidden = false; });
    return { sorte: "carte", lecture: lectureDuRang({ route: "apercu", charge: { mois: MOIS_AFFICHE, engagement: JSON.parse(carte.dataset.engagement) } }), texte };
  }, vue);
  const nu = (t) => t.replace(/\d\d ?[:h] ?\d\d(:\d\d)?/g, "").replace(/\s+/g, " ").trim();
  const clique = await regarder();
  if (!clique || servies.has(clique.lecture)) return null;
  servies.set(clique.lecture, clique.sorte);
  await fermerLesBoites(page);
  // Une carte se réduit d'abord : restée ouverte, elle serait là sans que la route n'ait rien montré.
  if (clique.sorte === "carte") {
    const faute = await seReduitDUnClicACote(page);
    if (faute) return faute;
  }
  await page.click(`button[data-vue="${vue === "exports" ? "historique" : "exports"}"]`, { timeout: 5000 });
  await posee(page);
  const r = await servir(demandeDe(clique.lecture));
  if (!r.ok) return `${clique.lecture}, demandée par la ligne de commande, refuse : ${r.refus && r.refus.phrase}`;
  const tus = ceQuiSeTait(clique.texte, lu(demandeDe(clique.lecture)));
  if (tus.length) return `${clique.lecture} montre ce que l'agent ne lit pas : ${tus.join(" · ")}`;
  let vu = null;
  for (let i = 0; i < 20; i++) {
    await posee(page);
    vu = await regarder();
    if (vu && vu.lecture === clique.lecture && nu(vu.texte) === nu(clique.texte)) return null;
  }
  return !vu || vu.lecture !== clique.lecture ? `${clique.lecture}, demandée par la ligne de commande, ne se montre pas (à l'écran : ${vu ? vu.lecture : "rien d'ouvert"})`
    : `${clique.lecture} dit autre chose à la ligne de commande : « ${nu(vu.texte).slice(0, 300)} », et d'un clic « ${nu(clique.texte).slice(0, 300)} »`;
}

async function fermerLesBoites(page) {
  // Une liste ouverte se ferme par Échap ; une boîte, d'un clic à côté, sur le voile (`js/boites.js`), comme la personne.
  for (let i = 0; i < 4 && (await page.isVisible("#voile:not(.cachee)") || await page.isVisible(".liste-ouverte")); i++) {
    // Quitter une saisie demande (`demanderSiEnregistrer`) : on jette ; un clic à côté y voudrait dire « rester ».
    const jeter = page.locator("#boite #q-jeter").first();
    if (await jeter.isVisible().catch(() => false)) await jeter.click().catch(() => {});
    else if (await page.isVisible(".liste-ouverte")) await page.keyboard.press("Escape");
    else await page.click("#voile", { position: { x: 5, y: 5 }, timeout: 2000 }).catch(() => {});
    await posee(page);
  }
  // Une boîte qu'un clic à côté ne ferme pas retient la personne : c'est une faute, et le garde la ferme pour continuer.
  if (!(await page.isVisible("#voile:not(.cachee)"))) return true;
  await page.evaluate(() => fermerBoite()).catch(() => {});
  return false;
}

principal().catch((e) => { process.stderr.write(String(e && e.stack || e) + "\n"); process.exit(1); });
