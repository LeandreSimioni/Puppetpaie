#!/usr/bin/env node
/* LA DÉMO S'OUVRE ET SE PARCOURT (Léandre, 17/12/2026 : « Pourquoi on est pas capable de faire un truc fonctionnel »).
 *
 * La démo de puppetpaie.fr (`atelier/site/demo/`) fait tourner le moteur compilé pour le navigateur (`wasm32-wasip1`),
 * où il n'y a qu'un fil. Les tests ne vérifient que les types de cette cible : le 17/12/2026, la démo s'arrêtait dès
 * l'accueil (un geste de la fenêtre attendait un autre fil, « condvar wait not supported »), et rien ne l'avait vu.
 *
 * Ce garde sert `atelier/site/` comme le serveur le sert (la démo sous `/demo/`, ses archives prises dans le dossier
 * donné), ouvre la démo dans Chromium puis dans Firefox, sans réseau, entre dans la compagnie fictive du Fil de Fer depuis l'accueil, et
 * ouvre chaque onglet. Une faute : la démo qui s'arrête (`#arret`), un moteur qui tombe (`panicked`), une erreur de la
 * page, ou l'accueil, la compagnie, un onglet qui n'arrivent pas. Firefox, parce que la démo s'y arrêtait seule le
 * 18/12/2026 (la barre restait à 0 %, sans erreur : le relais attendait le travailleur qui l'attendait).
 *
 * Usage : node atelier/outils/garde/demo.js <dossier des archives>
 *   le dossier porte `onglet.wasm.gz`, `demo.tar.gz` et `<fictive>.tar.gz`, tels que « Publier » les fabrique
 *   (`publier.yml`, « La démo du navigateur ») et que `atelier/site/demo/LISEZ-MOI.md` les décrit.
 */
"use strict";
const fs = require("fs");
const http = require("http");
const path = require("path");
const { execSync } = require("child_process");
// Playwright, local ou global (comme `atelier/outils/banc/banc.js`).
const { chromium, firefox } = (() => {
  try { return require("playwright"); } catch (e) { /* le global */ }
  return require(path.join(execSync("npm root -g").toString().trim(), "playwright"));
})();

const SORTES = {
  ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml", ".json": "application/json", ".png": "image/png",
  ".woff2": "font/woff2", ".gz": "application/octet-stream",
};
const CSP_DE_LA_DEMO = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'unsafe-inline'; font-src 'self'; img-src 'self'; connect-src 'self' https://filet.puppetpaie.fr; frame-src 'self' blob:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
// Le temps que la démo se télécharge, se déballe et démarre (7 s dans le nuage, le 17/12/2026), puis celui de chaque
// geste : au-delà, elle est en panne.
const DEMARRAGE_MS = 60000;
const GESTE_MS = 30000;

async function principal() {
  const archives = process.argv[2] && path.resolve(process.argv[2]);
  if (!archives || !fs.existsSync(path.join(archives, "onglet.wasm.gz"))) {
    process.stderr.write("usage : demo.js <dossier qui porte onglet.wasm.gz, demo.tar.gz et les archives des fictives>\n");
    process.exit(2);
  }
  const depot = path.join(__dirname, "..", "..", "..");
  const site = path.join(depot, "atelier", "site");
  const serveur = http.createServer((q, r) => {
    const chemin = decodeURIComponent(new URL(q.url, "http://127.0.0.1").pathname);
    let fichier;
    if (chemin === "/logo-anime.svg") fichier = path.join(depot, "logiciel", "interface", "logo-anime.svg");
    else if (/^\/demo\/[^/]+\.(wasm|tar)\.gz$/.test(chemin)) fichier = path.join(archives, path.basename(chemin));
    else fichier = path.join(site, chemin.endsWith("/") ? chemin + "index.html" : chemin);
    if (!fichier.startsWith(site) && !fichier.startsWith(archives) && !fichier.endsWith("logo-anime.svg")) {
      r.writeHead(403).end();
      return;
    }
    fs.readFile(fichier, (e, corps) => {
      if (e) { r.writeHead(404).end(); return; }
      const entetes = { "Content-Type": SORTES[path.extname(fichier)] || "application/octet-stream", "Cache-Control": "no-store" };
      // Sous `/demo/`, les en-têtes du serveur (`infra/nginx.conf` d'ueueue-site, `location /demo/`,
      // `atelier/site/demo/LISEZ-MOI.md`) : la politique de sécurité, et le relais qui sert la racine.
      if (chemin.startsWith("/demo/")) Object.assign(entetes, { "Content-Security-Policy": CSP_DE_LA_DEMO, "Service-Worker-Allowed": "/", "X-Frame-Options": "DENY" });
      r.writeHead(200, entetes);
      r.end(corps);
    });
  });
  await new Promise((ok) => serveur.listen(0, "127.0.0.1", ok));
  const adresse = `http://127.0.0.1:${serveur.address().port}`;

  // Chaque navigateur, sans réseau : rien que le serveur local (le filet ne reçoit rien d'un garde).
  const NAVIGATEURS = [
    ["Chromium", () => chromium.launch({ args: ["--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1", "--no-proxy-server"] })],
    ["Firefox", () => firefox.launch({ firefoxUserPrefs: {
      "network.proxy.type": 1, "network.proxy.http": "127.0.0.1", "network.proxy.http_port": 9,
      "network.proxy.ssl": "127.0.0.1", "network.proxy.ssl_port": 9, "network.proxy.no_proxies_on": "127.0.0.1",
    } })],
  ];
  let enPanne = false;
  for (const [nom, lancer] of NAVIGATEURS) {
    process.stderr.write(`${nom} :\n`);
    if (!await parcourir(nom, lancer, adresse, archives)) enPanne = true;
  }
  serveur.close();
  if (enPanne) process.exit(1);
  process.stdout.write("La démo s'ouvre et se parcourt, dans Chromium et dans Firefox.\n");
}

// Ouvre la démo dans un navigateur et la parcourt ; dit si elle a marché.
async function parcourir(nom, lancer, adresse, archives) {
  const fautes = [];
  // Les derniers mots de la console, montrés si la démo ne marche pas : ils disent où elle s'est arrêtée.
  const derniers = [];
  const noter = (d, t) => { derniers.push(`${d} ${t.split("\n")[0].slice(0, 300)}`); if (derniers.length > 20) derniers.shift(); };
  let page;
  const navigateur = await lancer();
  try {
    const contexte = await navigateur.newContext();
    page = await contexte.newPage();
    // Le moteur écrit ses pannes dans la console du worker, que la page relaie.
    contexte.on("console", (m) => { if (/panicked|RuntimeError/.test(m.text())) fautes.push(`le moteur tombe : ${m.text().split("\n")[0]}`); });
    page.on("console", (m) => { if (/panicked|RuntimeError/.test(m.text())) fautes.push(`le moteur tombe : ${m.text().split("\n")[0]}`); });
    page.on("console", (m) => noter("[page]", m.text()));
    page.on("worker", (w) => w.on("console", (m) => noter("[worker]", m.text())));
    page.on("requestfailed", (r) => noter("[requête]", `${r.url()} ${r.failure() && r.failure().errorText}`));
    page.on("pageerror", (e) => fautes.push(`erreur de la page de la démo : ${e.message}`));
    // La démo arrêtée (`#arret`), ou qui ne peut pas démarrer (`#impossible`) : sa phrase.
    const arretee = async () => {
      if (await page.isVisible("#arret")) return (await page.innerText("#arret-phrase")).trim();
      if (await page.isVisible("#impossible")) return (await page.innerText("#impossible-phrase")).trim();
      return null;
    };
    const attendre = async (quoi, essai, ms) => {
      const fin = Date.now() + ms;
      while (Date.now() < fin) {
        const a = await arretee();
        if (a) throw new Error(`${quoi} : la démo s'est arrêtée (« ${a} »)`);
        if (await essai().catch(() => false)) return;
        await page.waitForTimeout(250);
      }
      throw new Error(`${quoi} : rien après ${ms / 1000} s`);
    };

    await page.goto(`${adresse}/demo/`);
    // La démo est une installation neuve à chaque visite : son accueil ne montre d'abord que les conditions
    // d'utilisation, et « J'accepte » mène aux tuiles (le cadre se relit ; le disque en mémoire reste).
    const accepter = page.frameLocator("#cadre").getByRole("button", { name: "J'accepte", exact: true });
    await attendre("les conditions d'utilisation de la démo", async () => (await page.isVisible("#cadre")) && (await accepter.count()) > 0, DEMARRAGE_MS);
    await accepter.click({ timeout: GESTE_MS });
    process.stderr.write("— les conditions d'utilisation de la démo sont acceptées\n");
    await attendre("l'accueil de la démo", async () => {
      const c = page.frameLocator("#cadre");
      return (await page.isVisible("#cadre")) && (await c.locator(".tuile", { hasText: "Fil de Fer" }).count()) > 0;
    }, DEMARRAGE_MS);
    process.stderr.write("— l'accueil de la démo est là\n");
    const cadre = page.frameLocator("#cadre");
    await cadre.locator(".tuile", { hasText: "Fil de Fer" }).first().click();
    await attendre("la compagnie du Fil de Fer", async () => (await cadre.locator("button[data-vue]").count()) > 0, DEMARRAGE_MS);
    process.stderr.write("— la compagnie du Fil de Fer est ouverte\n");
    const onglets = await cadre.locator("button[data-vue]").evaluateAll((b) => b.map((x) => x.dataset.vue));
    for (const vue of onglets) {
      // Une boîte posée à l'ouverture (« Pour démarrer ») se ferme d'un clic à côté, comme la personne.
      for (let i = 0; i < 3 && await cadre.locator("#voile:not(.cachee)").isVisible().catch(() => false); i++) {
        await cadre.locator("#voile").click({ position: { x: 5, y: 5 } }).catch(() => {});
      }
      await cadre.locator(`button[data-vue="${vue}"]`).click({ timeout: GESTE_MS });
      await attendre(`l'onglet « ${vue} »`, async () => cadre.locator(`#vue-${vue}`).isVisible(), GESTE_MS);
      process.stderr.write(`— l'onglet « ${vue} » s'ouvre\n`);
    }
    // Ce qu'un onglet a lancé en fond a le temps de faire tomber le moteur.
    await page.waitForTimeout(3000);
    const a = await arretee();
    if (a) fautes.push(`la démo s'est arrêtée : « ${a} »`);
  } catch (e) {
    fautes.push(e.message);
    // Ce que l'écran montrait alors : son texte, et une capture à côté des archives.
    const texte = async (f) => (await f.locator("body").innerText({ timeout: 2000 }).catch(() => "")).replace(/\s+/g, " ").trim().slice(0, 400);
    derniers.push(`[écran] ${await texte(page)}`);
    const cadre = page.frames().find((f) => f !== page.mainFrame());
    if (cadre) derniers.push(`[cadre] ${cadre.url()} : ${await texte(cadre)}`);
    await page.screenshot({ path: path.join(archives, `demo-echec-${nom}.png`) }).catch(() => {});
  } finally {
    await navigateur.close();
  }
  if (fautes.length) {
    process.stdout.write(`La démo ne marche pas dans ${nom} :\n${[...new Set(fautes)].map((f) => "  - " + f).join("\n")}\n`);
    if (derniers.length) process.stdout.write(`Les derniers mots de la console :\n${derniers.map((l) => "  " + l).join("\n")}\n`);
    return false;
  }
  return true;
}

principal().catch((e) => { process.stderr.write(String(e && e.stack || e) + "\n"); process.exit(1); });
