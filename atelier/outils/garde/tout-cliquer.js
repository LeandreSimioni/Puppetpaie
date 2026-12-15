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
 *   - un téléchargement que l'adresse rendue ne sert pas.
 * Les actes réels (`acte` : `engage`) ne se cliquent jamais.
 *
 *   PUPPETPAIE_ATELIER=<moteur-atelier> node atelier/outils/garde/tout-cliquer.js <dossier de travail neuf> */
"use strict";
const path = require("path");
const fs = require("fs");
const { execFileSync } = require("child_process");
const banc = require("../banc/banc.js");

const JOUR = "2026-12-12";

/** Les classes d'un refus qui disent que la page a mal demandé ou que le moteur a failli (`socle::echec::Classe`). */
const FAUTES = new Set(["MalFormee", "DemandeIllisible", "DefautDuLogiciel", "Panique"]);

/** Les boutons qui ne sont pas des gestes : la navigation que le garde fait lui-même, et la boîte du bandeau. */
const PAS_UN_GESTE = "button[data-vue], [data-place], .avance-ouvrir, #signaler, .v-reduire";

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
  const fautes = [];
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
      await page.click(".tuiles-bloc summary");
      await page.locator(".tuile", { hasText: "Fil de Fer" }).first().click();
      await page.waitForSelector("button[data-vue]", { timeout: 60000 });
      await posee(page);
      for (let i = 0; i < 3 && await page.isVisible("#voile"); i++) await page.click("#voile", { position: { x: 5, y: 5 } });
    };
    await page.waitForSelector(".tuile.ajouter");
    await ouvrirLaCompagnie();

    const onglets = await page.$$eval("button[data-vue]", (b) => b.map((x) => x.dataset.vue));
    for (const vue of onglets) {
      // Arriver à une place : l'onglet, puis sa porte (rangée sous « Avancé ▾ » s'il le faut).
      const aller = async (p) => {
        if (!(await page.isVisible("button[data-vue]"))) await ouvrirLaCompagnie();
        await fermerLesBoites(page);
        await page.click(`button[data-vue="${vue}"]`, { timeout: 5000 }).catch(() => {});
        if (p) {
          const porte = page.locator(`[data-fiche="${p.fiche}"][data-place="${p.place}"]`).first();
          if (!(await porte.isVisible())) {
            const g = page.locator(".sous-onglets-avance:visible .avance-ouvrir").first();
            if (await g.count()) await g.click().catch(() => {});
          }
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
        // Les boutons de la place, relevés à l'arrivée : chacun se retrouve par son libellé et son rang parmi ceux qui
        // portent le même.
        const boutons = await page.$$eval(`#vue-${vue} button`, (b, [pas]) => {
          const vus = new Map();
          return b.filter((x) => x.checkVisibility() && !x.disabled && !x.matches(pas)).map((x) => {
            const libelle = x.innerText.trim();
            const rang = vus.get(libelle) || 0;
            vus.set(libelle, rang + 1);
            return { libelle, rang, route: x.dataset.route || null };
          });
        }, [PAS_UN_GESTE]);
        process.stderr.write(`— ${lieu} : ${boutons.length} bouton(s)\n`);
        if (!boutons.length && process.env.TOUT_CLIQUER_IMAGES) {
          await page.screenshot({ path: path.join(process.env.TOUT_CLIQUER_IMAGES, `${lieu.replace(/[^\p{L}\d]+/gu, "-")}.png`) }).catch(() => {});
        }
        for (const b of boutons) {
          if (!b.libelle || (b.route && engage.has(b.route))) continue;
          await aller(p);
          ou = `${lieu} › « ${b.libelle} »`;
          process.stderr.write(`${ou}\n`);
          const cible = page.locator(`#vue-${vue} button:visible`, { hasText: b.libelle }).nth(b.rang);
          if (!(await cible.count())) continue;
          await cible.click({ timeout: 3000 }).catch(() => {});
          await posee(page);
          if (!(await suivreLaBoite(page, engage, ou, (x) => { ou = x; }))) fautes.push(`${ou} : sa boîte ne se ferme pas d'un clic à côté`);
        }
      }
    }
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

async function fermerLesBoites(page) {
  // Une liste ouverte se ferme par Échap ; une boîte, d'un clic à côté, sur le voile (`js/boites.js`), comme la personne.
  for (let i = 0; i < 4 && (await page.isVisible("#voile:not(.cachee)") || await page.isVisible(".liste-ouverte")); i++) {
    if (await page.isVisible(".liste-ouverte")) await page.keyboard.press("Escape");
    else await page.click("#voile", { position: { x: 5, y: 5 }, timeout: 2000 }).catch(() => {});
    // Quitter une saisie demande : on jette (`demanderSiEnregistrer`).
    const jeter = page.locator("#boite button", { hasText: /^Jeter/ }).first();
    if (await jeter.isVisible().catch(() => false)) await jeter.click().catch(() => {});
    await posee(page);
  }
  // Une boîte qu'un clic à côté ne ferme pas retient la personne : c'est une faute, et le garde la ferme pour continuer.
  if (!(await page.isVisible("#voile:not(.cachee)"))) return true;
  await page.evaluate(() => fermerBoite()).catch(() => {});
  return false;
}

principal().catch((e) => { process.stderr.write(String(e && e.stack || e) + "\n"); process.exit(1); });
