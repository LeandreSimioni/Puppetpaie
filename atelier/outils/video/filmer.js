/* FILMER LE LOGICIEL pour une vidéo : la démo publiée (les archives de la Release), ouverte dans un Chromium sans réseau,
 * où l'on fait un engagement comme une personne. Chaque état de l'écran est une image, avec la place de ce qui s'y clique ;
 * `monter.js` en fait le film. Rien n'est dessiné : ce qu'on voit est l'écran du logiciel.
 *
 *   node atelier/outils/video/filmer.js <dossier des archives> <dossier des images>
 *
 * Le dossier des archives porte `onglet.wasm.gz`, `demo.tar.gz`, `fictive-fil-de-fer.tar.gz` et
 * `fictive-hotel-de-bourgogne.tar.gz` de la Release. */
"use strict";
const fs = require("fs");
const http = require("http");
const path = require("path");
const { execFileSync } = require("child_process");
const { chromium } = require("playwright");

const [ARCHIVES, IMAGES] = process.argv.slice(2).map((d) => path.resolve(d));
const DEPOT = path.join(__dirname, "..", "..", "..");
const SITE = path.join(DEPOT, "atelier", "site");
const SORTES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".svg": "image/svg+xml" };
const LARGEUR = 800, HAUTEUR = 1500;

(async () => {
  fs.mkdirSync(IMAGES, { recursive: true });
  const serveur = http.createServer((q, r) => {
    const c = decodeURIComponent(new URL(q.url, "http://x").pathname);
    const f = c === "/logo-anime.svg" ? path.join(DEPOT, "logiciel/interface/logo-anime.svg")
      : /^\/demo\/[^/]+\.gz$/.test(c) ? path.join(ARCHIVES, path.basename(c))
        : path.join(SITE, c.endsWith("/") ? c + "index.html" : c);
    fs.readFile(f, (e, corps) => {
      if (e) { r.writeHead(404).end(); return; }
      r.writeHead(200, { "Content-Type": SORTES[path.extname(f)] || "application/octet-stream", "Service-Worker-Allowed": "/" });
      r.end(corps);
    });
  });
  await new Promise((ok) => serveur.listen(0, "127.0.0.1", ok));
  const nav = await chromium.launch({ args: ["--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1", "--no-proxy-server"] });
  const ouvrir = async (compagnie) => {
    const ctx = await nav.newContext({ viewport: { width: LARGEUR, height: HAUTEUR }, deviceScaleFactor: 3, locale: "fr-FR", timezoneId: "Europe/Paris" });
    const p = await ctx.newPage();
    p.setDefaultTimeout(60000);
    await p.goto(`http://127.0.0.1:${serveur.address().port}/demo/`);
    const cadre = p.frameLocator("#cadre");
    await cadre.getByRole("button", { name: "J'accepte", exact: true }).click();
    await cadre.locator(".tuile", { hasText: compagnie }).first().click();
    await cadre.locator(".e-resume").first().waitFor();
    await p.waitForTimeout(2500);
    p.setDefaultTimeout(8000);
    return p;
  };
  // L'Hôtel de Bourgogne : ses permanents et ses intermittents, dans le même mois.
  let page = await ouvrir("Bourgogne");
  const jeu = () => page.mainFrame().childFrames()[0];
  const etats = {}, textes = {};
  // Un état : son image, et le rectangle de chaque chose qu'on y montrera, en points de la page.
  const etat = async (nom, reperes = {}) => {
    await page.mouse.move(LARGEUR - 2, HAUTEUR - 2);
    await page.waitForTimeout(350);
    await page.screenshot({ path: path.join(IMAGES, nom + ".jpg"), type: "jpeg", quality: 95 });
    const r = {};
    for (const [k, l] of Object.entries(reperes)) { const b = await l.boundingBox(); r[k] = [b.x, b.y, b.width, b.height].map(Math.round); }
    etats[nom] = r;
    process.stderr.write("— " + nom + " " + JSON.stringify(r) + "\n");
  };
  try {
    const cartes = jeu().locator(".e-resume");
    await etat("equipe", { cdi1: cartes.nth(0), cdi2: cartes.nth(1), cachet1: cartes.nth(2), cachet2: cartes.nth(6) });
    await page.close();
    page = await ouvrir("Fil de Fer");
    const c = jeu();
    const plus = c.getByRole("button", { name: "+ un engagement" });
    const liste = (cle) => c.locator(`[data-cle="${cle}"] .liste-tape`).last();
    const rang = (t) => c.locator(".liste-ouverte .liste-rang", { hasText: t }).first();
    const jour = (n) => c.locator("button.c-jour", { hasText: new RegExp(`^${n}$`) });

    await etat("mois", { plus });
    await plus.click(); await liste("salarie").waitFor();
    await etat("vide", { salarie: liste("salarie") });
    await liste("salarie").click(); await rang("DELMAS").waitFor();
    await etat("salaries", { delmas: rang("DELMAS") });
    await rang("DELMAS").click(); await c.locator("button.jours-coches").last().waitFor();
    await etat("salarie", { spectacle: liste("spectacle") });
    await liste("spectacle").click(); await rang("Le Grand Fil").waitFor();
    await etat("spectacles", { fil: rang("Le Grand Fil") });
    await rang("Le Grand Fil").click(); await page.waitForTimeout(1500);
    const jours = c.locator("button.jours-coches").last();
    await etat("spectacle", { jours });
    await jours.click(); await jour(29).waitFor();
    await etat("calendrier", { j29: jour(29) });
    await jour(29).click(); await page.waitForTimeout(400);
    await etat("jour1", { j30: jour(30) });
    await jour(30).click(); await page.waitForTimeout(400);
    const taux = c.locator('input[data-cle="taux"]').last();
    await etat("jour2");
    await page.keyboard.press("Escape"); await page.waitForTimeout(1500);
    await etat("dates", { taux });
    await taux.click(); await taux.pressSequentially("1"); await etat("taux1");
    await taux.pressSequentially("5"); await etat("taux2");
    await taux.pressSequentially("0"); await etat("taux3");
    await taux.press("Tab");
    const valider = c.locator("button.v-valider"), aide = c.locator("button.bulle-i").last();
    await valider.waitFor(); await page.waitForTimeout(2500);
    const net = c.locator("button.montant-vise").filter({ visible: true }).nth(1);
    textes.net = (await net.innerText()).trim();
    await etat("net", { net, aide, valider });
    await aide.click();
    const lire = c.locator("a:visible", { hasText: "lire dans la convention" }).first();
    await lire.waitFor(); await page.waitForTimeout(700);
    await etat("aide", { lire });
    const adresse = await lire.getAttribute("href");
    await aide.click(); await page.waitForTimeout(500);
    await valider.click(); await c.locator(".e-resume", { hasText: "DELMAS" }).waitFor(); await page.waitForTimeout(1200);
    await etat("valide", { carte: c.locator(".e-resume", { hasText: "DELMAS" }), dpae: c.locator(".kase", { hasText: "à déposer" }).first() });

    // La DPAE et les documents de la compagnie fictive : tout y est simulé, rien ne part.
    await c.locator(".kase", { hasText: "avant le 29/12" }).click();
    await c.getByRole("button", { name: "Préparer la DPAE…" }).click();
    await c.getByRole("button", { name: /Envoyer le test/ }).click();
    await c.getByRole("button", { name: /Envoyer le réel/ }).click(); await page.waitForTimeout(2500);
    const fermer = async () => { for (let i = 0; i < 4 && await c.locator("#voile:not(.cachee)").isVisible(); i++) { await c.locator("#voile").click({ position: { x: 5, y: 5 } }); await page.waitForTimeout(500); } };
    await fermer();
    await c.locator(".kase", { hasText: "Documents" }).first().click();
    await c.getByRole("button", { name: /réenvoyer par courriel/ }).click();
    const parti = c.locator("button:visible", { hasText: "Ce qui est parti…" }).first();
    await parti.waitFor(); await page.waitForTimeout(6000);
    await parti.click(); await c.locator("button:visible", { hasText: "Bulletin_MARCHETOT" }).first().click();
    await page.waitForTimeout(2500);
    const pdf = await page.evaluate(async () => {
      const f = [...document.querySelectorAll("iframe")].map((x) => x.src).find((x) => x.startsWith("blob:"));
      let s = ""; for (const o of new Uint8Array(await (await fetch(f)).arrayBuffer())) s += String.fromCharCode(o);
      return btoa(s);
    });
    fs.writeFileSync(path.join(IMAGES, "bulletin.pdf"), Buffer.from(pdf, "base64"));
    execFileSync("pdftoppm", ["-r", "200", "-jpeg", "-singlefile", path.join(IMAGES, "bulletin.pdf"), path.join(IMAGES, "bulletin")]);
    await page.evaluate(() => { for (const b of document.querySelectorAll("button")) if (/fermer/i.test(b.innerText) && b.offsetParent) b.click(); });
    await fermer(); await page.waitForTimeout(4500);
    await etat("etapes", Object.fromEntries(["DPAE", "Contrats", "DSN", "Documents"].map((k) => [k, c.locator(".kase", { hasText: k }).first()])));

    // La page de la convention, que le lien « lire dans la convention » ouvre.
    await c.evaluate((a) => { location.href = a; }, adresse); await page.waitForTimeout(5000);
    await etat("convention", { passage: jeu().locator("mark, .surligne, .passage").first() });
  } finally {
    fs.writeFileSync(path.join(IMAGES, "etats.json"), JSON.stringify({ largeur: LARGEUR, hauteur: HAUTEUR, etats, textes }, null, 1));
    await nav.close(); serveur.close();
  }
})().catch((e) => { process.stderr.write(String(e.stack) + "\n"); process.exit(1); });
