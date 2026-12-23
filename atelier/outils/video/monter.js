/* MONTER UNE VIDÉO (1080 × 1920, 30 images par seconde) depuis les images de `filmer.js`.
 *
 *   node atelier/outils/video/monter.js <film> <dossier des images> <sortie.mp4> --polices <dossier> [--voix voix.m4a] [--durees durees.json] [--a 3.2]
 *
 * `--durees` donne la durée de chaque phrase, en secondes, quand la voix les dit ; `--a` ne rend qu'une image, pour regarder.
 * `--polices` porte les deux polices du site (`/assets/fonts/` de puppetpaie.fr). À côté du film, les sous-titres en `.srt`. */
"use strict";
const fs = require("fs");
const http = require("http");
const path = require("path");
const os = require("os");
const { spawnSync } = require("child_process");
const { chromium } = require("playwright");

const libres = [], options = {};
for (let i = 2; i < process.argv.length; i++) { const m = process.argv[i]; if (m.startsWith("--")) options[m.slice(2)] = process.argv[++i]; else libres.push(m); }
const [NOM, IMAGES, SORTIE] = libres;
const DEPOT = path.join(__dirname, "..", "..", "..");
const IPS = 30, FILS = 4;
const etats = JSON.parse(fs.readFileSync(path.join(IMAGES, "etats.json")));
const site = JSON.parse(fs.readFileSync(path.join(IMAGES, "site.json")));
const film = require(path.join(__dirname, "films", NOM + ".js"))(etats, site, options.durees ? JSON.parse(fs.readFileSync(options.durees)) : {});
const lireInterface = (f) => fs.readFileSync(path.join(DEPOT, "logiciel", "interface", f), "utf8");

// Le bruit des clics et des touches : une courte percussion, tirée d'une suite fixe (le même film rend le même son).
function bruits(fichier) {
  const F = 48000, n = Math.ceil(film.duree * F), s = new Float32Array(n);
  let g = 7; const hasard = () => { g = (g * 16807) % 2147483647; return g / 1073741823.5 - 1; };
  const coup = (t, f, force, tenue) => { const d = Math.round(t * F); for (let i = 0; i < tenue * F * 6 && d + i < n; i++) { const x = i / F; s[d + i] += force * Math.exp(-x / tenue) * (.65 * Math.sin(2 * Math.PI * f * x) + .35 * hasard()); } };
  for (const t of film.clics) { coup(t, 1500, .22, .006); coup(t + .07, 2100, .12, .005); }
  for (const t of film.frappes) coup(t, 900, .2, .009);
  const b = Buffer.alloc(44 + n * 2);
  b.write("RIFF", 0); b.writeUInt32LE(36 + n * 2, 4); b.write("WAVEfmt ", 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22);
  b.writeUInt32LE(F, 24); b.writeUInt32LE(F * 2, 28); b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34); b.write("data", 36); b.writeUInt32LE(n * 2, 40);
  for (let i = 0; i < n; i++) b.writeInt16LE(Math.round(Math.max(-1, Math.min(1, s[i])) * 32767), 44 + i * 2);
  fs.writeFileSync(fichier, b);
}
const horaire = (t) => new Date(Math.round(t * 1000)).toISOString().slice(11, 23).replace(".", ",");

(async () => {
  const POLICES = { "eb-garamond": "eb-garamond-v33-latin-variable.woff2", "libre-franklin": "libre-franklin-v20-latin-variable.woff2" };
  const serveur = http.createServer((q, r) => {
    const [, quoi, nom] = q.url.split("/");
    const f = quoi === "image" ? path.join(IMAGES, path.basename(nom)) : quoi === "police" ? path.join(options.polices, POLICES[nom]) : path.join(__dirname, "film.html");
    r.writeHead(200, { "Content-Type": quoi === "image" ? "image/jpeg" : quoi === "police" ? "font/woff2" : "text/html; charset=utf-8" }); r.end(fs.readFileSync(f));
  });
  await new Promise((ok) => serveur.listen(0, "127.0.0.1", ok));
  const nav = await chromium.launch();
  const ouvrir = async () => {
    const p = await nav.newPage({ viewport: { width: 1080, height: 1920 } });
    p.on("pageerror", (e) => { throw e; });
    await p.goto(`http://127.0.0.1:${serveur.address().port}/`);
    // La taille et le nom d'une page : un écran du logiciel, ou une page du site.
    await p.evaluate(([f, e, s, l, m]) => {
      f.tailles = (n) => n.startsWith("site-") ? [s.largeur, s.site[n.slice(5)].hauteur] : [e.largeur, e.hauteur];
      f.lieu = (n) => n.startsWith("site-") ? "puppetpaie.fr" : (n === "equipe" ? "Compagnie de l'Hôtel de Bourgogne" : "Compagnie du Fil de Fer") + " · compagnie fictive";
      return preparer(f, e, l, m);
    }, [film, etats, site, lireInterface("logo-anime.svg"), lireInterface("puppetpaie.svg")]);
    return p;
  };
  if (options.a) {
    const p = await ouvrir();
    for (const t of options.a.split(",")) { await p.evaluate((x) => rendre(x), +t); await p.screenshot({ path: SORTIE.replace(/\.\w+$/, `-${t}.png`) }); }
  } else {
    const dossier = fs.mkdtempSync(path.join(os.tmpdir(), "film-")), total = Math.round(film.duree * IPS);
    let suivante = 0;
    await Promise.all(Array.from({ length: FILS }, async () => {
      const p = await ouvrir();
      while (suivante < total) { const i = suivante++; await p.evaluate((x) => rendre(x), i / IPS); await p.screenshot({ path: path.join(dossier, String(i).padStart(5, "0") + ".jpg"), type: "jpeg", quality: 95 }); }
    }));
    const son = path.join(dossier, "bruits.wav"); bruits(son);
    const entrees = ["-framerate", IPS, "-i", path.join(dossier, "%05d.jpg"), "-i", son];
    if (options.voix) entrees.push("-i", options.voix);
    const mixage = options.voix ? ["-filter_complex", "[1:a]volume=.5[b];[2:a]loudnorm=I=-15:TP=-1.5[v];[b][v]amix=inputs=2:duration=first:normalize=0[a]", "-map", "0:v", "-map", "[a]"] : [];
    const r = spawnSync("ffmpeg", ["-v", "error", "-y", ...entrees, ...mixage, "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-c:v", "libx264", "-preset", "medium", "-crf", "17",
      "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-t", film.duree, "-movflags", "+faststart", SORTIE].map(String), { stdio: "inherit" });
    fs.rmSync(dossier, { recursive: true });
    if (r.status !== 0) throw new Error("ffmpeg a refusé le montage");
    fs.writeFileSync(SORTIE.replace(/\.\w+$/, ".srt"), film.phrases.map((q, i) => `${i + 1}\n${horaire(q.t)} --> ${horaire(q.t + q.duree)}\n${q.texte}\n`).join("\n"));
  }
  await nav.close(); serveur.close();
  process.stdout.write(film.phrases.map((q) => `${q.t.toFixed(1)} s  ${q.texte.replace("\n", " ")}`).join("\n") + `\n${film.duree.toFixed(1)} s en tout\n`);
})().catch((e) => { process.stderr.write(String(e.stack || e) + "\n"); process.exit(1); });
