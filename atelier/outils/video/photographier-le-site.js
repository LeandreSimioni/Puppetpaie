/* PHOTOGRAPHIER puppetpaie.fr pour une vidéo : l'accueil, le simulateur qui a calculé un cachet, la page des droits,
 * tels qu'ils sont en ligne, à la largeur d'une tablette étroite.
 *
 *   node atelier/outils/video/photographier-le-site.js <dossier des images> */
"use strict";
const fs = require("fs");
const path = require("path");
const { chromium } = require("playwright");
const IMAGES = path.resolve(process.argv[2]);
const LARGEUR = 560;
(async () => {
  const nav = await chromium.launch();
  const ctx = await nav.newContext({ viewport: { width: LARGEUR, height: 1000 }, deviceScaleFactor: 3, locale: "fr-FR" });
  const site = {};
  const photo = async (p, nom, reperes = {}) => {
    await p.screenshot({ path: path.join(IMAGES, `site-${nom}.jpg`), type: "jpeg", quality: 94, fullPage: true });
    const r = { hauteur: await p.evaluate(() => document.documentElement.scrollHeight) };
    for (const [k, l] of Object.entries(reperes)) { const b = await l.boundingBox(); r[k] = [b.x, b.y, b.width, b.height].map(Math.round); }
    site[nom] = r;
  };
  const ouvrir = async (chemin) => { const p = await ctx.newPage(); await p.goto("https://puppetpaie.fr" + chemin); return p; };
  await Promise.all([
    (async () => { const p = await ouvrir("/"); await p.waitForTimeout(11000); await photo(p, "accueil", { simuler: p.locator('a[href*="simulateur"]').first(), droits: p.locator('a[href*="droits"]').first(), conventions: p.locator(".conventions") }); })(),
    (async () => {
      const p = await ouvrir("/simulateur/");
      await p.getByText("Montant d'une unité").first().waitFor({ timeout: 30000 }); await p.waitForTimeout(1500);
      await photo(p, "simulateur", { rubrique: p.locator("#case-rubrique"), quantite: p.locator("#case-quantite"), montant: p.locator("#case-montant") });
      await p.locator("#case-rubrique").selectOption({ label: "Cachet de représentation" });
      await p.waitForTimeout(500); await photo(p, "rubrique");
      await p.locator("#case-quantite").fill("2"); await p.waitForTimeout(300); await photo(p, "quantite");
      await p.locator("#case-montant").pressSequentially("15"); await p.waitForTimeout(100); await photo(p, "montant");
      await p.locator("#case-montant").pressSequentially("0"); await p.locator("#case-montant").press("Tab"); await p.evaluate(() => document.activeElement.blur());
      await p.waitForTimeout(4000);
      await photo(p, "simulation", { resultat: p.locator("#resultat") });
    })(),
    (async () => { const p = await ouvrir("/droits/"); await p.waitForTimeout(14000); await photo(p, "droits"); })(),
  ]);
  fs.writeFileSync(path.join(IMAGES, "site.json"), JSON.stringify({ largeur: LARGEUR, site }, null, 1));
  process.stdout.write(JSON.stringify(site) + "\n");
  await nav.close();
})().catch((e) => { process.stderr.write(String(e.stack) + "\n"); process.exit(1); });
