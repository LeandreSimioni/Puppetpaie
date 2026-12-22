#!/usr/bin/env node
/*
 * LE GARDE « CE QUI PART S'OUVRE » : chaque installation qu'une compagnie recevra, posée comme elle la pose, lancée
 * comme elle la lance, avant que la version ne parte (Léandre, 17/12/2026 : « il vaut mieux une version précédente qu'une
 * nouvelle version qui s'ouvre pas »). Rouge, « Publier » s'arrête avant la Release : toutes les installations gardent
 * la version d'avant.
 *
 *   node atelier/outils/garde/installations.js <dossier>
 *
 * Le dossier porte ce que « Publier » joindra à la Release : les archives d'installation
 * (`puppetpaie-<v>-<système>-installation.zip`), l'archive des fictives (`puppetpaie-<v>-fictives.zip`, ou leur
 * dossier `fictives/` tel que `fabriquer` le rassemble) et, sous Windows, l'installeur
 * (`PuppetPaie-<date>-installeur.exe`). Il faut, sous Linux, l'archive de Linux et le dossier portable (tous les
 * systèmes) ; sous Windows, l'installeur ; le reste s'essaie s'il est là. Chacune :
 *   - posée : décompressée dans un dossier neuf (sous Windows : l'installeur, sans clic, `/S`) ;
 *   - la route `compagnies` (l'accueil), par le programme que la compagnie lance (sous Windows, la fenêtre elle-même,
 *     comme l'installeur le fait) : les conditions d'utilisation seules, puis, acceptées (`conditions-accepter`), les
 *     compagnies ;
 *   - chaque fictive du catalogue livré, posée depuis son archive, ouverte (`ouverture`) ;
 *   - la fenêtre lancée sans argument tient vingt secondes sans s'arrêter (Windows ; ailleurs, il faudrait un écran).
 * Rien ne sort de la machine (`PUPPETPAIE_ESSAIS_HORS_RESEAU`, `disque::garde_reseau`).
 */
"use strict";
const fs = require("fs");
const os = require("os");
const path = require("path");
const { execFileSync, spawn } = require("child_process");

const WINDOWS = process.platform === "win32";
// Le dossier du programme dans `logiciel/`, et son nom, sur ce système ; la fenêtre de Windows sert aussi les routes.
const PROGRAMME = WINDOWS ? ["puppetpaie.exe"] : process.platform === "darwin" ? ["mac", "moteur"] : ["linux", "moteur"];
const SYSTEME = WINDOWS ? "windows" : process.platform === "darwin" ? "mac" : "linux";
// La fenêtre qui démarre doit tenir ce temps sans s'arrêter.
const TENUE_MS = 20000;

// Décompresser : `unzip`, ou sous Windows le `tar` du système, qui lit le zip (par son chemin : celui de Git, devant
// dans le PATH d'un `bash`, ne le lit pas).
const TAR_DE_WINDOWS = path.join(process.env.SystemRoot || "C:\\Windows", "System32", "tar.exe");
const deballer = (archive, dans) => (WINDOWS ? execFileSync(TAR_DE_WINDOWS, ["-xf", archive, "-C", dans]) : execFileSync("unzip", ["-q", "-o", archive, "-d", dans]));

const env = { ...process.env, PUPPETPAIE_ESSAIS_HORS_RESEAU: "1" };
for (const v of ["PUPPETPAIE_CODE", "PUPPETPAIE_MOTDEPASSE"]) delete env[v];

function route(programme, nom, racine) {
  const args = ["route"];
  if (racine) args.push("--racine", racine);
  let sortie;
  try {
    sortie = execFileSync(programme, args, { env, input: JSON.stringify({ route: nom, charge: {} }), timeout: 300000, maxBuffer: 1 << 28 }).toString();
  } catch (e) {
    throw new Error(`la route « ${nom} »${racine ? ` sur ${path.basename(racine)}` : ""} : le programme s'arrête (${e.status ?? e.signal ?? e.code}) ${String(e.stderr || e.stdout || e.message).trim().split("\n")[0]}`);
  }
  const r = JSON.parse(sortie);
  if (!r.ok) throw new Error(`la route « ${nom} »${racine ? ` sur ${path.basename(racine)}` : ""} refuse : ${JSON.stringify(r).slice(0, 300)}`);
  return r.resultat;
}

// Une installation posée dans `inst` : l'accueil, puis chaque fictive livrée, ouverte.
function essayer(inst, fictives, quoi) {
  const programme = path.join(inst, "logiciel", ...PROGRAMME);
  if (!fs.existsSync(programme)) throw new Error(`${quoi} : pas de programme ${path.join("logiciel", ...PROGRAMME)}`);
  if (!WINDOWS) fs.chmodSync(programme, 0o755);
  // Une installation neuve ne montre d'abord que les conditions d'utilisation ; acceptées, l'accueil rend ses compagnies.
  if (!route(programme, "compagnies").conditions) throw new Error(`${quoi} : l'accueil d'une installation neuve ne montre pas les conditions d'utilisation`);
  route(programme, "conditions-accepter");
  if (route(programme, "compagnies").conditions) throw new Error(`${quoi} : les conditions d'utilisation acceptées se redemandent`);
  if (fictives.endsWith(".zip")) deballer(fictives, inst);
  else fs.cpSync(fictives, path.join(inst, "fictives"), { recursive: true });
  const catalogue = JSON.parse(fs.readFileSync(path.join(inst, "logiciel", "donnees", "fictives-livrees.json"), "utf8")).fictives;
  if (catalogue.length < 2) throw new Error(`${quoi} : le catalogue des fictives n'en nomme pas deux`);
  for (const f of catalogue) {
    // `ouverture` ne refuse jamais ; `configuration` refuse si la compagnie ne se lit pas.
    route(programme, "ouverture", path.join(inst, "fictives", f.dossier));
    route(programme, "configuration", path.join(inst, "fictives", f.dossier));
    process.stderr.write(`— ${quoi} : ${f.dossier} s'ouvre\n`);
  }
  return programme;
}

// La fenêtre de Windows lancée comme d'un clic : elle doit tenir, pas s'arrêter au démarrage.
async function tenir(programme) {
  const p = spawn(programme, [], { env, cwd: path.dirname(programme), stdio: "ignore" });
  const fin = await new Promise((ok) => {
    const t = setTimeout(() => ok(null), TENUE_MS);
    p.on("exit", (c) => { clearTimeout(t); ok(`elle s'arrête (code ${c})`); });
    p.on("error", (e) => { clearTimeout(t); ok(`elle ne se lance pas (${e.message})`); });
  });
  if (fin) throw new Error(`la fenêtre de Windows : ${fin}`);
  // Tenir ne suffit pas : sans sa fenêtre, le programme ouvre le navigateur et attend. La fenêtre, c'est WebView2 qui
  // l'affiche (`msedgewebview2.exe`, lancé par elle).
  const vues = execFileSync("tasklist", ["/FI", "IMAGENAME eq msedgewebview2.exe", "/FO", "CSV", "/NH"]).toString();
  try { execFileSync("taskkill", ["/F", "/T", "/PID", String(p.pid)]); } catch (e) { /* déjà partie */ }
  if (!/msedgewebview2\.exe/i.test(vues)) throw new Error("la fenêtre de Windows : le programme tient, mais WebView2 n'affiche rien (pas de msedgewebview2.exe)");
  process.stderr.write(`— la fenêtre de Windows s'affiche et tient ${TENUE_MS / 1000} s\n`);
}

async function principal() {
  const dossier = process.argv[2];
  if (!dossier || !fs.existsSync(dossier)) {
    process.stderr.write("usage : installations.js <dossier des archives de la Release>\n");
    process.exit(2);
  }
  const noms = fs.readdirSync(dossier);
  const fictives = noms.find((n) => /^puppetpaie-.*-fictives\.zip$/.test(n)) || (noms.includes("fictives") ? "fictives" : null);
  if (!fictives) throw new Error("l'archive des fictives manque");
  const neuf = (n) => fs.mkdtempSync(path.join(os.tmpdir(), `garde-${n}-`));
  let essayees = 0;
  if (WINDOWS) {
    const installeur = noms.find((n) => /-installeur\.exe$/.test(n) && !/^PuppetPaie-installeur-windows/.test(n));
    if (!installeur) throw new Error("l'installeur Windows manque");
    const inst = path.join(neuf("windows"), "PuppetPaie");
    // `/D=` : le dossier, dernier argument de NSIS, sans guillemets.
    execFileSync(path.join(dossier, installeur), ["/S", `/D=${inst}`], { stdio: "inherit", timeout: 300000 });
    const programme = essayer(inst, path.join(dossier, fictives), "l'installeur Windows");
    await tenir(programme);
    essayees++;
  }
  // Les archives d'installation que ce système fait tourner : la sienne, et le dossier portable (tous les systèmes).
  for (const s of [SYSTEME, "tout-systeme"]) {
    const archive = noms.find((n) => n.endsWith(`-${s}-installation.zip`));
    if (!archive) {
      if (!WINDOWS) throw new Error(`l'archive d'installation ${s} manque`);
      continue;
    }
    const inst = neuf(s);
    deballer(path.join(dossier, archive), inst);
    essayer(inst, path.join(dossier, fictives), `l'archive ${s}`);
    essayees++;
  }
  process.stdout.write(`Ce qui part s'ouvre (${essayees} installation(s), ${SYSTEME}).\n`);
}

principal().catch((e) => {
  process.stdout.write(`Ce qui part ne s'ouvre pas : ${e.message}\n`);
  process.exit(1);
});
