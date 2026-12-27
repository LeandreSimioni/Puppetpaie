#!/usr/bin/env node
/* LÉANDRE A LA CLÉ (AGENTS.md, « La preuve d'un lot » ; Léandre, 24/12/2026 : « Moi, je choisis ») : une compilation du binaire ou
 * d'une suite se refuse tant qu'il n'a pas écrit « compile » en tête d'un message ; ce message en ouvre une, et une seule.
 * « Compile pendant 8 heures » laisse l'agent autonome ce temps-là (12 heures au plus), une compilation par heure ; « ne compile
 * plus » referme. Lu avant chaque commande, scripts compris. Passent toujours : `cargo check`, un test appelé par son nom, et le petit programme
 * `textes`, sans lequel aucun commit ne part (`-p textes` seul, jamais en `--release`). Aucune variable ne l'ouvre. */
const fs = require("fs"), path = require("path"), os = require("os");
const HEURE = 60 * 60 * 1000;
const NOMBRES = ["zéro", "une", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze"];
const SERVIE = path.join(os.homedir(), ".puppetpaie-cle-de-compilation.json");
const AVEC_VALEUR = new Set(["-p", "--package", "--profile", "--target", "--features", "-F", "-j", "--jobs", "--test", "--bin", "--manifest-path", "--target-dir", "--exclude",
  "--cargo-profile", "--color", "--message-format", "--test-threads", "--skip", "-E", "--filter-expr"]);

/* « Compile », seul ou avec un de ces mots, jusqu'à la ponctuation ; toute autre suite (« compile ce soir ») n'ouvre rien. */
const OUVRE = /^\W*((oui|ok|allez|vas[- ]y)\W+)*compile(\s+(maintenant|tout|le moteur|le logiciel|stp|pendant\s+\S+\s*h(eures?)?|si\s+(tu veux|(t['’]|tu )as envie)|quand\s+(tu as|tu auras|c['’]est|tout est)\s+(tout\s+)?(fini|terminé|prêt|vert|bon)))*\s*([^\p{L}\p{N}\s?'’-]|\n|$)[^?]*$/iu;
const REFERME = /(^|[^\p{L}])(n[e']\s*(\p{L}+\s+)?compile[sz]?|compile[sz]?\s+(\p{L}+\s+)?(pas|plus|rien|jamais)|pas\s+(maintenant|encore|tout de suite)|arrête[sz]?\s+(de\s+(tout\s+)?compiler|la|les|tout))(?![\p{L}])/iu;

/* Le petit programme des textes, et lui seul : tout autre mot (un profil, un paquet, des cibles) en fait une compilation comme les autres. */
const LES_TEXTES = /^(?=.*-p textes( |$))((-p textes|--profile essais|--locked|--target-dir [^\s-]\S*|-j ?\d+)( |$))+(\d*[<>].*)?$/;

/* Ce morceau de commande fait-il le binaire, ou une suite entière ? */
function compile(morceau) {
  const mots = morceau.trim().split(/\s+/);
  const c = mots.findIndex((m) => ["cargo", "cargo-nextest"].includes(path.basename(m)));
  if (c < 0) return false;
  const g = mots.findIndex((m, i) => i > c && ["build", "b", "run", "r", "test", "t", "rustc", "bench", "install"].includes(m));
  if (g < 0 || mots.slice(c + 1, g).includes("check")) return false;
  if (mots.slice(c + 1, g).length === 0 && ["build", "b"].includes(mots[g]) && LES_TEXTES.test(mots.slice(g + 1).join(" "))) return false;
  if (!["test", "t"].includes(mots[g]) && !mots.slice(c + 1, g).includes("nextest")) return true;
  for (let i = g + 1; i < mots.length; i++) {
    if (/^\d*[<>]/.test(mots[i])) break;
    if (AVEC_VALEUR.has(mots[i])) i++;
    else if (mots[i] !== "--" && !mots[i].startsWith("-") && mots[i].length > 3) return false; // le nom d'un test ; une lettre ou deux en prendraient toute une suite
  }
  return true;
}

/* Ce qui regarde ou écrit un script sans le lancer (« cat tout.sh ») ne compile rien (Léandre, 27/12/2026 : « C'est pas normal que
 * le verrou t'empêche de faire un script ») ; tout autre mot devant un script compte, et un texte envoyé à un shell aussi. */
const REGARDE = new Set(["cat", "head", "tail", "sed", "grep", "less", "wc", "ls", "stat", "diff", "chmod", "rm", "touch", "tee"]);
const VERS_UN_SHELL = /\|\s*(\S+\s+)*?(\S*\/)?(ba|z)?sh(\s|$)/;

/* La commande entière : ce qu'elle lance, et ce que disent les scripts qu'elle lance, ceux qu'elle vient d'écrire compris. */
function lance(commande, dossier, vus = new Set(), ecrits = new Map()) {
  let suite = commande.replace(/\\\n/g, " ");
  // Un document en ligne n'est une commande que s'il se donne au shell ; écrit dans un script, il se lit si on lance ce script.
  suite = suite.replace(/^([^\n]*)<<-?\s*(['"]?)(\w+)\2([^\n]*)\n([\s\S]*?)\n\s*\3(?=\n|$)/gm, (_, avant, _g, _f, apres, corps) => {
    const script = />>?\s*['"]?[^\s'";|&]*?([^\s'"/;|&]+\.sh)\b|\btee\s[^;|&]*?([^\s'"/;|&]+\.sh)\b/.exec(avant + apres);
    if (script) ecrits.set(script[1] ?? script[2], corps + "\n" + (ecrits.get(script[1] ?? script[2]) ?? ""));
    return !script && /\b(ba|z)?sh\b/.test(avant + apres) || /\|\s*\S*(ba|z)?sh\b/.test(apres) ? `${avant}${apres}\n${corps}` : `${avant}${apres}`;
  });
  // Ce qu'on cherche dans des fichiers (`grep 'cargo test'`) n'est pas une commande.
  if (!VERS_UN_SHELL.test(suite)) suite = suite.replace(/\b(grep|rg)((?:\s+-[\w-]+)*)\s+(?:'[^']*'|"[^"$`]*")/g, "$1$2 texte");
  // Un texte entre guillemets n'en est une que derrière `-c`, ou s'il commence par cargo (`T="cargo test …"`).
  suite = suite.replace(/(-\w*c\s+|eval\s+)?(?:'([^']*)'|"((?:\\.|[^"\\])*)")/g, (_, c, a, b) => {
    const texte = a ?? b;
    return c || /^\s*(\S+=\S*\s+)*cargo\b/.test(texte) ? `;${texte};` : /^[\w./$~-]+$/.test(texte) ? texte : "texte";
  });
  const variables = {};
  for (let ligne of suite.split(/&&|\|\||[;|&\n()]/)) {
    ligne = ligne.trim().replace(/\$\{?(\w+)\}?/g, (tel, nom) => variables[nom] ?? tel);
    for (const [, nom, valeur] of ligne.matchAll(/(?:^|\s)(\w+)=(\S*)/g)) variables[nom] = valeur;
    const mots = ligne.split(/\s+/);
    if (mots[0] === "cd" && mots[1]) dossier = path.resolve(dossier, mots[1]);
    if (compile(ligne)) return true;
    if (REGARDE.has(path.basename(mots[0])) && !VERS_UN_SHELL.test(suite)) continue;
    for (const mot of mots.filter((m, i) => m.endsWith(".sh") || /^(ba|z)?sh$/.test(path.basename(mots[i - 1] || "")))) {
      const p = path.resolve(dossier, mot), neuf = ecrits.get(path.basename(mot));
      if (neuf !== undefined) {
        ecrits.delete(path.basename(mot));
        if (lance(neuf, dossier, vus, ecrits)) return true;
      }
      if (vus.has(p) || !fs.existsSync(p) || !fs.statSync(p).isFile()) continue;
      vus.add(p);
      if (lance(fs.readFileSync(p, "utf8"), dossier, vus, ecrits)) return true;
    }
  }
  return false;
}

/* Les lignes d'un fichier de la dernière à la première, lues par morceaux : une conversation de plusieurs jours pèse un gigaoctet. */
function* depuisLaFin(fichier) {
  const fd = fs.openSync(fichier, "r");
  try {
    let fin = fs.fstatSync(fd).size, reste = Buffer.alloc(0);
    while (fin > 0) {
      const debut = Math.max(0, fin - 4 * 1024 * 1024), morceau = Buffer.alloc(fin - debut);
      if (fs.readSync(fd, morceau, 0, morceau.length, debut) !== morceau.length) throw new Error(`${fichier} ne se lit pas en entier`);
      fin = debut;
      let bloc = Buffer.concat([morceau, reste]);
      for (let i; (i = bloc.lastIndexOf(10)) >= 0; bloc = bloc.subarray(0, i)) yield bloc.subarray(i + 1);
      reste = bloc;
    }
    yield reste;
  } finally { fs.closeSync(fd); }
}

/* LE DERNIER MOT DE LÉANDRE, écrit de sa main, sur les compilations : « compile », en tête et sans question (`cle`, ou `jusqu_a`, la fin
 * des heures données), ou « ne compile plus ». Cherché depuis la fin (Léandre, 25/12/2026 : « Pourquoi il lit pas que la fin ? »),
 * douze heures en arrière au plus. */
function laCle(conversation) {
  const rien = { cle: null, jusqu_a: 0 };
  for (const ligne of depuisLaFin(conversation)) {
    if (!ligne.includes('"human"')) continue;
    let o;
    try { o = JSON.parse(ligne.toString("utf8")); } catch { continue; } // la dernière ligne, en cours d'écriture
    const m = o.type === "user" ? { de: o.origin, dit: o.message?.content } : o.type === "attachment" ? { de: o.attachment?.origin, dit: o.attachment?.prompt } : {};
    if (m.de?.kind !== "human") continue;
    if (Date.parse(o.timestamp) < Date.now() - 12 * HEURE) return rien;
    const texte = typeof m.dit === "string" ? m.dit : (m.dit || []).map((x) => x.text || "").join(" ");
    if (REFERME.test(texte)) return rien;
    if (!OUVRE.test(texte)) continue;
    const duree = /pendant\s+(\d+|\p{L}+)\s*h(eures?)?(?![\p{L}\d])/iu.exec(texte);
    const heures = duree && (/^\d/.test(duree[1]) ? Number(duree[1]) : NOMBRES.indexOf(duree[1].toLowerCase()));
    return heures > 0 ? { cle: null, jusqu_a: Date.parse(o.timestamp) + Math.min(heures, 12) * HEURE } : { cle: o.uuid, jusqu_a: 0 };
  }
  return rien;
}

/* Un verrou en panne refuse : tout autre code de sortie que 2 laisserait passer la commande. */
process.on("uncaughtException", (e) => {
  console.error(`Refusé : le verrou des compilations est en panne (${e.message}). Dis-le à Léandre et répare-le (.claude/hooks/compiler-peu.js) ; ne le contourne pas.`);
  process.exit(2);
});

const geste = JSON.parse(fs.readFileSync(0, "utf8"));
if (lance(String(geste.tool_input?.command || ""), geste.cwd || process.cwd())) {
  const servie = fs.existsSync(SERVIE) ? JSON.parse(fs.readFileSync(SERVIE, "utf8")) : {};
  const { cle, jusqu_a } = laCle(geste.transcript_path);
  const maintenant = Date.now(), relu = Boolean(geste.tool_use_id) && servie.geste === geste.tool_use_id;
  const parLeMot = cle && servie.cle !== cle;
  const parLesHeures = maintenant < jusqu_a && !(maintenant - servie.quand < HEURE);
  if (!relu && !parLeMot && !parLesHeures) {
    if (maintenant < jusqu_a) console.error(`Refusé : dernière compilation il y a ${Math.floor((maintenant - servie.quand) / 60000)} min. Une par heure pendant les heures que Léandre a données : continue à coder et à relire.`);
    else console.error("Refusé : Léandre n'a pas écrit « compile ». Finis de coder et de relire, demande-lui s'il a encore quelque chose à changer, et attends son mot. `cargo check` et un test appelé par son nom passent.");
    process.exit(2);
  }
  fs.writeFileSync(SERVIE, JSON.stringify({ cle: parLeMot ? cle : servie.cle, geste: geste.tool_use_id, quand: relu ? servie.quand : maintenant }));
}
