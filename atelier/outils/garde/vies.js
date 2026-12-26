#!/usr/bin/env node
/* DES VIES DE COMPAGNIE AU HASARD (Léandre, 23/12/2026 : « avec des milliers de test ici pour éviter que ça soit
 * l'utilisateur qui chute ») : sur des copies d'une compagnie fictive, des gestes que personne n'a écrits d'avance, dans
 * un ordre tiré au sort (un taux, un repas, un jour, une rupture, une date de paiement, valider, imprimer un contrat, le
 * noter signé, une paie laissée par une version d'avant), et le mois relu après chacun. Une seule règle : LE LOGICIEL NE
 * SE FERME JAMAIS, et aucun calcul ne tourne en rond. Un refus est une réponse, jamais une faute.
 *
 *     PUPPETPAIE_ATELIER=<moteur-atelier> node vies.js <dossier de travail neuf> [secondes] [graine]
 *
 * Une minute de base. La graine se dit au début : la même refait les mêmes vies. Une faute laisse les gestes qui l'ont
 * faite dans le dossier (`faute-<graine>.json`), de quoi les rejouer, et ce que le moteur en a dit (`.txt`). */
"use strict";
const fs = require("fs"), os = require("os"), path = require("path");
const { spawn, execFileSync } = require("child_process");

const JOUR = "2026-12-15", MOIS = "2026-12", VOISINS = ["2026-11", "2027-01"];
const GESTES_PAR_VIE = 8;
const DEPOT = path.join(__dirname, "..", "..", "..");
const MOTEUR = process.env.PUPPETPAIE_ATELIER;
const [dossier, secondes = "60", graineDite] = process.argv.slice(2);
if (!dossier || !MOTEUR) { process.stderr.write("usage : PUPPETPAIE_ATELIER=<moteur-atelier> vies.js <dossier de travail neuf> [secondes] [graine]\n"); process.exit(2); }
if (fs.existsSync(dossier)) { process.stderr.write(`${dossier} existe déjà : un dossier neuf.\n`); process.exit(2); }
const travail = path.resolve(dossier);
const graine = graineDite ? Number(graineDite) : Math.floor(Date.now() / 1000);
const fin = Date.now() + Number(secondes) * 1000;

/** Un tirage qui se refait : la même graine rend la même suite, de 0 à 1 (mulberry32). */
function tirage(g) {
  return () => {
    g = (g + 0x6D2B79F5) | 0;
    let t = Math.imul(g ^ (g >>> 15), 1 | g);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const env = { ...process.env, PUPPETPAIE_CODE: path.join(DEPOT, "logiciel", "donnees"), PUPPETPAIE_ESSAIS_HORS_RESEAU: "1", XDG_DATA_HOME: path.join(travail, "local") };
const lire = (f) => JSON.parse(fs.readFileSync(f, "utf8"));
const jourDe = (mois, n) => `${mois}-${String(n).padStart(2, "0")}`;

/** Une route, dans son propre moteur : sa réponse, et comment il a fini. */
function demander(racine, incidents, date, route, charge) {
  return new Promise((rendre) => {
    const p = spawn(MOTEUR, ["route", "--racine", racine, "--date", date], { env: { ...env, PUPPETPAIE_INCIDENTS: incidents } });
    let sortie = "", erreurs = "";
    p.stdout.on("data", (d) => { sortie += d; });
    p.stderr.on("data", (d) => { erreurs += d; });
    const delai = setTimeout(() => p.kill("SIGKILL"), 30000);
    p.on("close", (code, signal) => {
      clearTimeout(delai);
      let reponse = null;
      try { reponse = JSON.parse(sortie); } catch (e) { /* pas de réponse : le moteur est tombé, c'est la faute cherchée */ }
      rendre({ code, signal, sortie, erreurs, reponse });
    });
    p.stdin.end(JSON.stringify({ route, charge }));
  });
}

const EN_ROND = /tourne en rond/;
const bilan = { vies: 0, gestes: 0, acceptes: 0, fautes: [] };

async function vivre(modele, g) {
  const h = tirage(g), un = (liste) => liste[Math.floor(h() * liste.length)];
  const racine = path.join(travail, `vie-${g}`), incidents = path.join(travail, `incidents-${g}`);
  fs.cpSync(modele, racine, { recursive: true });
  // Aucune année close : une année close ne se modifie plus.
  fs.rmSync(path.join(racine, "config", "exercices.json"), { force: true });
  fs.mkdirSync(incidents);
  const recit = [];
  let jour = 20, tombee = false;

  const geste = async (route, charge) => {
    if (tombee) return null;
    const date = jourDe(MOIS, Math.min(jour, 28));
    recit.push({ date, route, charge });
    const r = await demander(racine, incidents, date, route, charge);
    bilan.gestes++;
    const notes = fs.readdirSync(incidents).map((f) => fs.readFileSync(path.join(incidents, f), "utf8")).join("\n");
    const faute = r.signal || !r.reponse || /panicked|overflow/.test(r.erreurs) ? `le moteur est tombé (${r.signal || r.code})`
      : EN_ROND.test(r.sortie) || EN_ROND.test(notes) ? "un calcul tourne en rond" : null;
    if (faute) {
      tombee = true;
      fs.writeFileSync(path.join(travail, `faute-${g}.json`), JSON.stringify(recit, null, 1) + "\n");
      // Ce que le moteur en a dit : une chute qui ne revient pas ne se cherche que là.
      const dit = [r.erreurs, notes].join("\n").trim();
      fs.writeFileSync(path.join(travail, `faute-${g}.txt`), dit + "\n");
      bilan.fautes.push(`vie ${g}, geste ${recit.length} (${route}) : ${faute}\n${dit.slice(0, 1500)}`);
    }
    if (!r.reponse || !r.reponse.ok) return null;
    bilan.acceptes++;
    return r.reponse.resultat;
  };

  /** Ce qui est à signer ce mois : imprimé, puis noté signé. */
  const aSigner = async (mois) => {
    const b = await geste("signature-apercu", { mois });
    return ((b && b.rangs) || []).flatMap((x) => x.papiers || [])
      .map((p) => ({ ...(p.coche && p.coche.part), ...(p.change && p.change.charge) }))
      .filter((p) => p.recus || p.contrats || p.avenants);
  };
  const signer = (mois, part) => (part.recus ? geste("contrat-recu", { mois, recus: part.recus })
    : geste("contrats-imprimer", { mois, ...(part.contrats && { contrats: part.contrats }), ...(part.avenants && { avenants: part.avenants }) }));

  /** Une paie telle qu'une version d'avant la payait : le montant de sa première ligne n'est plus celui du calcul. */
  const uneVersionDAvant = (mois) => {
    const f = path.join(racine, "paies", `${mois}.json`);
    if (!fs.existsSync(f)) return;
    const page = lire(f);
    const lignes = page.paies.map((p) => p.presente && p.presente.paie && p.presente.paie.remuneration).filter((l) => l && l.length);
    if (!lignes.length) return;
    un(lignes)[0].montant = "1";
    recit.push({ page: `paies/${mois}.json`, d_avant: true });
    fs.writeFileSync(f, JSON.stringify(page));
  };

  /** Les lignes de l'engagement d'adresse `a`, telles qu'il les porte (la saisie ne les rend qu'à la carte ouverte), sans
   *  l'étiquette de leur forme (`forme`), que le moteur écrit lui-même et que la porte ne prend pas. */
  const lignesDe = (a) => {
    const d = path.join(racine, "engagements");
    for (const f of fs.readdirSync(d).filter((x) => /^\d{4}-\d\d\.json$/.test(x))) {
      const o = lire(path.join(d, f)).engagements.find((e) => e.numero_d_engagement && a.engagement
        && e.numero_d_engagement.annee === a.engagement.annee && e.numero_d_engagement.rang === a.engagement.rang);
      if (o) return ((o.saisie.carte || o.saisie).lignes || []).map(({ forme, ...l }) => JSON.parse(JSON.stringify(l)));
    }
    return [];
  };

  const modifier = async (mois, quoi) => {
    const s = await geste("saisie", { mois });
    const cartes = (s && s.cartes) || [];
    if (!cartes.length) return;
    const carte = un(cartes), a = carte.engagement;
    const lignes = lignesDe(a);
    const premiere = lignes[0];
    let change;
    if (quoi === "taux" && premiere) {
      premiere.taux = un([120, 150, 160, 180, 250]);
      change = { case: "lignes", valeur: lignes };
    } else if (quoi === "frais") {
      const dates = ((premiere && premiere.dates) || []).slice(0, 2);
      lignes.push({ rubrique: un(["nuitee", "repas"]), quantite: { unites: dates.length || 1 }, taux: un([null, 20, 80, 150]), lieu: null, dates: dates.length ? dates : [jourDe(mois, 20)], planning: [] });
      change = { case: "lignes", valeur: lignes };
    } else if (quoi === "jours" && premiere) {
      const dates = [...(premiere.dates || [])];
      if (h() < 0.5 && dates.length > 1) dates.pop(); else dates.push(jourDe(mois, 1 + Math.floor(h() * 27)));
      premiere.dates = [...new Set(dates)].sort();
      for (const q of Object.keys(premiere.quantite || {})) premiere.quantite[q] = premiere.dates.length;
      change = { case: "lignes", valeur: lignes };
    } else if (quoi === "versement") {
      change = { case: "date_paiement", valeur: jourDe(mois, 20 + Math.floor(h() * 9)) };
    } else {
      change = un([{ case: "motif_rupture", valeur: "031" }, { case: "debut", valeur: jourDe(mois, 1 + Math.floor(h() * 9)) }, { case: "date_modification", valeur: jourDe(mois, 22) }]);
    }
    if (await geste("enregistrer-saisie", { mois, carte: { ecrite: a }, changements: [change] })) {
      await geste(carte.validee ? "modifier-engagement" : "valider-engagement", { mois, engagement: a, ...(carte.validee && { confirme: true, jour: null }) });
    }
  };

  // Presque toujours, une compagnie dont les contrats sont signés ; une fois sur deux, elle vient d'une version d'avant.
  if (h() < 0.8) for (let tour = 0; tour < 2; tour++) for (const part of await aSigner(MOIS)) await signer(MOIS, part);
  if (h() < 0.5) uneVersionDAvant(MOIS);
  for (let i = 0; i < GESTES_PAR_VIE && !tombee && Date.now() < fin; i++) {
    const mois = h() < 0.9 ? MOIS : un(VOISINS);
    const quoi = un(["taux", "taux", "frais", "frais", "jours", "terme", "versement", "versement", "signer", "lire", "jour", "ouvrir"]);
    if (["taux", "frais", "jours", "terme", "versement"].includes(quoi)) await modifier(mois, quoi);
    else if (quoi === "signer") { const parts = await aSigner(mois); if (parts.length) await signer(mois, un(parts)); }
    else if (quoi === "jour") jour++;
    else if (quoi === "ouvrir") for (const r of ["ouverture", "demarrage", "rappels"]) await geste(r, {});
    else await geste(un(["signature-apercu", "embauches-du-mois"]), { mois });
    await geste("mois", { mois });
  }
  bilan.vies++;
  for (const d of [racine, incidents]) fs.rmSync(d, { recursive: true, force: true });
}

(async () => {
  fs.mkdirSync(travail, { recursive: true });
  const modele = path.join(travail, "modele");
  execFileSync(MOTEUR, ["scenario", "livrer", path.join(DEPOT, "atelier", "fictives", "fictive-fil-de-fer"), modele, "--jusqu-au", JOUR], { env, stdio: ["ignore", "ignore", "inherit"] });
  console.log(`graine ${graine}, ${secondes} secondes`);
  let suivante = graine * 1000;
  const mains = Array.from({ length: Math.max(1, Math.min(4, os.cpus().length)) }, async () => { while (Date.now() < fin) await vivre(modele, suivante++); });
  await Promise.all(mains);
  console.log(`${bilan.vies} vies, ${bilan.gestes} gestes, dont ${bilan.acceptes} acceptés.`);
  for (const f of bilan.fautes) console.log(`FAUTE : ${f}`);
  // Des vies où presque tout se refuse n'éprouvent rien.
  if (bilan.acceptes * 2 < bilan.gestes) { console.log("FAUTE : plus d'un geste sur deux se refuse, ces vies n'éprouvent plus le logiciel."); process.exit(1); }
  process.exit(bilan.fautes.length ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
