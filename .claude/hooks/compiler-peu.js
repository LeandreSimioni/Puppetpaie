#!/usr/bin/env node
/* ON COMPILE PEU (AGENTS.md, « La preuve d'un lot ») : au moins une heure de code entre deux compilations du binaire ou
 * d'une suite. Lu avant chaque commande : `cargo build`, `cargo run`, et `cargo test` sans nom de test se refusent moins
 * d'une heure après la fin des précédents : le temps où la machine tourne n'est pas du temps de code. Passent toujours : `cargo check`, et un test appelé par son nom. Quand Léandre le
 * demande (la fusion, un correctif urgent) : `LEANDRE_LE_DEMANDE=oui` devant la commande. */
const fs = require("fs"), path = require("path"), os = require("os");
const HEURE = 60 * 60 * 1000;
const MARQUE = path.join(os.tmpdir(), "puppetpaie-derniere-compilation");

const commande = String((JSON.parse(fs.readFileSync(0, "utf8")).tool_input || {}).command || "");
// Le texte entre guillemets ou d'un document en ligne n'est pas une commande.
const nue = commande
  .replace(/<<-?\s*(['"]?)(\w+)\1[^\n]*\n[\s\S]*?\n\s*\2(?=\n|$)/g, " ")
  .replace(/'[^']*'|"(?:\\.|[^"\\])*"/g, "texte");
const AVEC_VALEUR = new Set(["-p", "--package", "--profile", "--target", "--features", "-F", "-j", "--jobs", "--test", "--bin", "--manifest-path", "--target-dir", "--exclude"]);

/* La commande fait-elle le binaire, ou une suite entière ? */
function compile(morceau) {
  const mots = morceau.trim().split(/\s+/);
  const c = mots.findIndex((m) => m === "cargo" || m.endsWith("/cargo"));
  if (c < 0) return false;
  const g = mots.findIndex((m, i) => i > c && ["build", "b", "run", "r", "test", "t"].includes(m));
  if (g < 0 || mots.slice(c + 1, g).includes("check")) return false;
  if (!["test", "t"].includes(mots[g])) return true;
  for (let i = g + 1; i < mots.length; i++) {
    if (/^\d*[<>]/.test(mots[i])) break;
    if (AVEC_VALEUR.has(mots[i])) i++;
    else if (mots[i] !== "--" && !mots[i].startsWith("-")) return false; // le nom d'un test
  }
  return true;
}

/* Une compilation tourne-t-elle ? L'heure ne part qu'à sa fin. */
function tourne() {
  return fs.existsSync("/proc") && fs.readdirSync("/proc").filter((p) => /^\d+$/.test(p)).some((p) => {
    let args;
    try { args = fs.readFileSync(`/proc/${p}/cmdline`, "utf8").split("\0"); } catch { return false; } // fini entre-temps
    return path.basename(args[0]) === "cargo" && compile(args.join(" "));
  });
}
if (tourne()) fs.writeFileSync(MARQUE, "");

if (nue.split(/&&|\|\||[;|&\n()]/).some(compile)) {
  const passees = fs.existsSync(MARQUE) ? Date.now() - fs.statSync(MARQUE).mtimeMs : HEURE;
  if (passees < HEURE && !/\bLEANDRE_LE_DEMANDE=oui\b/.test(nue)) {
    console.error(`Refusé : dernière compilation il y a ${Math.floor(passees / 60000)} min. Au moins une heure de code entre deux (AGENTS.md, « La preuve d'un lot »). Continue à coder et à relire ; \`cargo check\` et un test appelé par son nom passent.`);
    process.exit(2);
  }
  fs.writeFileSync(MARQUE, "");
}
