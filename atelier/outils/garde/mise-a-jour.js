#!/usr/bin/env node
/*
 * LE GARDE DE LA MISE À JOUR : l'installation de la version d'avant, telle qu'une compagnie l'a, reçoit la neuve par
 * son propre code, la contrôle, l'applique, et ses compagnies s'ouvrent ensuite avec la neuve (Léandre, 21/11/2026 :
 * « il faut qu'elle puisse ouvrir le logiciel » ; 17/12/2026 : « il vaut mieux une version précédente qu'une nouvelle
 * version qui s'ouvre pas »). Rouge, « Publier » s'arrête avant la Release : toutes les installations gardent la
 * version d'avant.
 *
 *   node atelier/outils/garde/mise-a-jour.js <dépôt neuf> <installation d'avant.zip> <fictives d'avant.zip>
 *
 * Le dépôt neuf est un dossier qui porte ce que la Release portera : `derniere.json` signé et les archives qu'il nomme.
 * L'installation d'avant est l'archive d'installation de ce système de la dernière Release, et ses fictives celles qu'elle
 * livrait. Le chemin est celui d'une installation, sans rien de plus :
 *   - ses fictives posées, ouvertes une fois par son code (ce qu'il écrit dans une compagnie, la neuve devra le lire) ;
 *   - son réglage de mise à jour (`maj/reglage.json`) nomme le dépôt neuf, au lieu du dépôt public ;
 *   - `moteur maj` : son code lit `derniere.json`, télécharge, vérifie la signature, contrôle la neuve sur chaque compagnie
 *     (`compagnie::maj::controler`), la pose prête (`maj/prete.json`) ;
 *   - `moteur maj --appliquer` : la bascule ; `logiciel/VERSION` dit la neuve ;
 *   - la neuve sert l'accueil et ouvre chaque compagnie que l'ancienne avait ouverte ;
 *   - l'ancienne a d'abord ouvert sa fenêtre (`moteur interface`) : ce qu'elle a écrit à la racine de l'installation, la
 *     neuve le lit, et son serveur d'outils (`moteur mcp`, l'agent) sert une route sur chaque compagnie (Léandre,
 *     21/12/2026 : l'agent tournait en boucle sur le `.fenetre.json` d'une version d'avant).
 * Rien ne sort de la machine (`PUPPETPAIE_ESSAIS_HORS_RESEAU`, `disque::garde_reseau`).
 */
"use strict";
const fs = require("fs");
const os = require("os");
const path = require("path");
const { execFileSync, spawn } = require("child_process");

const SYSTEME = process.platform === "darwin" ? "mac" : "linux";

const env = { ...process.env, PUPPETPAIE_ESSAIS_HORS_RESEAU: "1" };
for (const v of ["PUPPETPAIE_CODE", "PUPPETPAIE_DONNEES", "PUPPETPAIE_MOTDEPASSE"]) delete env[v];

function lancer(programme, args, entree) {
  try {
    return execFileSync(programme, args, { env, input: entree ?? "", timeout: 600000, maxBuffer: 1 << 28 }).toString();
  } catch (e) {
    throw new Error(`« ${path.basename(programme)} ${args.join(" ")} » s'arrête (${e.status ?? e.signal ?? e.code}) : ${String(e.stdout || "").trim()} ${String(e.stderr || e.message).trim().split("\n").slice(-3).join(" ")}`);
  }
}

function route(programme, nom, racine) {
  const args = ["route"];
  if (racine) args.push("--racine", racine);
  const r = JSON.parse(lancer(programme, args, JSON.stringify({ route: nom, charge: {} })));
  if (!r.ok) throw new Error(`la route « ${nom} »${racine ? ` sur ${path.basename(racine)}` : ""} refuse : ${JSON.stringify(r).slice(0, 300)}`);
  return r.resultat;
}

// LA FENÊTRE DE L'INSTALLATION D'AVANT, ouverte puis fermée : elle écrit à la racine ce qu'une fenêtre y écrit. On
// attend qu'elle soit arrêtée : la mise à jour ne part jamais pendant qu'elle tourne.
function ouvrirLaFenetre(moteur, inst) {
  return new Promise((ok, ko) => {
    const p = spawn(moteur, ["interface", "--sans-navigateur", "--veille", "0"], {
      env: { ...env, PUPPETPAIE_CLE: path.join(inst, ".cle-du-garde"), XDG_DATA_HOME: path.join(inst, ".local-du-garde") },
      stdio: ["ignore", "pipe", "pipe"],
    });
    let t = "";
    let erreurs = "";
    let faute = null;
    const arreter = (f) => {
      if (faute !== null) return;
      faute = f;
      p.kill();
      setTimeout(() => p.kill("SIGKILL"), 5000).unref();
    };
    const delai = setTimeout(() => arreter(new Error("la fenêtre d'avant ne dit pas son adresse")), 60000);
    p.stderr.on("data", (m) => { erreurs += m; });
    p.stdout.on("data", (m) => {
      t += m;
      if (t.split("\n").some((l) => l.startsWith("http"))) arreter(false);
    });
    p.on("exit", (c) => {
      clearTimeout(delai);
      if (faute === false) ok();
      else ko(faute || new Error(`la fenêtre d'avant s'arrête (${c}) : ${erreurs.trim().slice(-500)}`));
    });
  });
}

// L'AGENT, PAR LE SERVEUR D'OUTILS DE LA NEUVE : la route `nom` sur la compagnie `racine`, par l'outil `route`.
function parLAgent(moteur, nom, racine) {
  const messages = [
    { jsonrpc: "2.0", id: 1, method: "initialize", params: { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "garde", version: "1" } } },
    { jsonrpc: "2.0", method: "notifications/initialized" },
    { jsonrpc: "2.0", id: 2, method: "tools/call", params: { name: "route", arguments: { route: nom, charge: {}, compagnie: racine } } },
  ];
  const lignes = lancer(moteur, ["mcp"], messages.map((m) => JSON.stringify(m)).join("\n") + "\n").trim().split("\n");
  const r = lignes.map((l) => JSON.parse(l)).find((m) => m.id === 2);
  if (!r || !r.result || r.result.isError) throw new Error(`l'agent ne sert pas « ${nom} » sur ${path.basename(racine)} : ${JSON.stringify(r || lignes).slice(0, 300)}`);
}

const version = (inst) => fs.readFileSync(path.join(inst, "logiciel", "VERSION"), "utf8").trim();

async function principal() {
  const [depot, ancienne, fictives] = process.argv.slice(2).map((p) => p && path.resolve(p));
  if (!depot || !ancienne || !fictives || ![depot, ancienne, fictives].every((p) => fs.existsSync(p))) {
    process.stderr.write("usage : mise-a-jour.js <dépôt neuf> <installation d'avant.zip> <fictives d'avant.zip>\n");
    process.exit(2);
  }
  const neuve = JSON.parse(fs.readFileSync(path.join(depot, "derniere.json"), "utf8")).version;
  const inst = fs.mkdtempSync(path.join(os.tmpdir(), "garde-maj-"));
  execFileSync("unzip", ["-q", ancienne, "-d", inst]);
  execFileSync("unzip", ["-q", "-o", fictives, "-d", inst]);
  const dossier = path.join(inst, "logiciel", SYSTEME);
  for (const p of fs.readdirSync(dossier)) fs.chmodSync(path.join(dossier, p), 0o755);
  const moteur = path.join(dossier, "moteur");
  const avant = version(inst);
  if (avant === neuve) throw new Error(`l'installation d'avant est déjà en ${neuve}`);

  // Les compagnies de l'installation d'avant, ouvertes par son code.
  const compagnies = fs.readdirSync(path.join(inst, "fictives"), { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => path.join(inst, "fictives", d.name));
  if (compagnies.length < 2) throw new Error(`l'installation d'avant n'a pas ses deux fictives`);
  // Une version d'avant qui ne démarre pas ici ne se met à jour nulle part : ce garde n'a rien à éprouver, et la
  // bloquer retiendrait aussi la version qui la corrige. Il le dit, sans arrêter « Publier » ; tout ce qui suit est rouge.
  try {
    for (const c of compagnies) route(moteur, "configuration", c);
  } catch (e) {
    process.stdout.write(`::warning::La ${avant} ne démarre pas ici : sa mise à jour n'est pas éprouvée (${e.message.slice(0, 300)}).\n`);
    return;
  }
  for (const c of compagnies) route(moteur, "ouverture", c);
  process.stderr.write(`— la ${avant} ouvre ses ${compagnies.length} compagnies\n`);
  await ouvrirLaFenetre(moteur, inst);
  process.stderr.write(`— la ${avant} a ouvert sa fenêtre\n`);

  // Elle reçoit du dépôt neuf, par son propre code.
  fs.mkdirSync(path.join(inst, "maj"), { recursive: true });
  fs.writeFileSync(path.join(inst, "maj", "reglage.json"), JSON.stringify({ depot }) + "\n");
  const dit = lancer(moteur, ["maj"]).trim();
  const prete = path.join(inst, "maj", "prete.json");
  const v = fs.existsSync(prete) ? JSON.parse(fs.readFileSync(prete, "utf8")).version : null;
  if (v !== neuve) throw new Error(`la ${avant} ne prépare pas la ${neuve} : « ${dit} »`);
  process.stderr.write(`— la ${avant} a reçu, vérifié et contrôlé la ${neuve}\n`);

  const applique = lancer(moteur, ["maj", "--appliquer"]).trim();
  if (version(inst) !== neuve) throw new Error(`la bascule ne pose pas la ${neuve} : « ${applique} »`);
  process.stderr.write(`— la ${neuve} est en place\n`);

  // La neuve, à la place de l'ancienne : l'accueil, puis chaque compagnie que l'ancienne a ouverte.
  for (const p of fs.readdirSync(dossier)) fs.chmodSync(path.join(dossier, p), 0o755);
  // L'installation d'avant n'a pas accepté les conditions d'utilisation de la neuve : son accueil ne montre qu'elles,
  // et rien ne se ferme d'autre ; acceptées, il rend ses compagnies.
  if (!fs.existsSync(path.join(inst, ".conditions.json")) && !route(moteur, "compagnies").conditions) {
    throw new Error(`la ${neuve} ne montre pas les conditions d'utilisation à l'installation d'avant`);
  }
  route(moteur, "conditions-accepter");
  if (route(moteur, "compagnies").conditions) throw new Error(`la ${neuve} redemande les conditions d'utilisation acceptées`);
  for (const c of compagnies) {
    route(moteur, "ouverture", c);
    route(moteur, "configuration", c);
    parLAgent(moteur, "ouverture", c);
  }
  process.stdout.write(`La mise à jour de la ${avant} à la ${neuve} passe, et ses ${compagnies.length} compagnies s'ouvrent, l'agent compris.\n`);
}

principal().catch((e) => {
  process.stdout.write(`La mise à jour ne passe pas : ${e.message}\n`);
  process.exit(1);
});
