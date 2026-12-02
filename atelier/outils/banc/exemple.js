/* LE MODÈLE D'UNE PARTIE AU BANC (#236, phase 2) : le petit scénario de la preuve, joué dans la page comme un testeur, du
 * « + » à la DSN de novembre. Il a donné `moteur/tests/donnees/scenarios/treteaux-du-banc/`.
 *
 *   PUPPETPAIE_ATELIER=<cible>/essais/moteur-atelier node atelier/outils/banc/exemple.js /tmp/banc-treteaux
 *
 * Les captures vont dans `<banc>/captures/`. */
const path = require("path");
const banc = require("./banc.js");
const B = path.resolve(process.argv[2] || "/tmp/banc-treteaux");
const C = path.join(B, "captures") + "/";
const NOM = "Les Tréteaux du Banc";

async function voile(page) {
  for (let i = 0; i < 3; i++) if (await page.isVisible("#voile")) { await page.click("#voile", { position: { x: 5, y: 5 } }); await page.waitForTimeout(400); }
}
async function ouvrir() {
  const o = await banc.ouvrir(B, { compagnie: NOM });
  await o.page.waitForTimeout(2500);
  await voile(o.page);
  return o;
}
// Une case de fiche (toutes passent par la route) porte sa clé sur sa `.case`, son contrôle dedans (`[data-case]`).
async function remplir(page, s, v) {
  const tag = await page.$eval(s, (e) => e.tagName);
  if (tag === "SELECT") await page.selectOption(s, String(v));
  else if (await page.$eval(s, (e) => e.type) === "checkbox") { if (v) await page.check(s); else await page.uncheck(s); }
  else await page.fill(s, String(v));
}
async function champ(page, cle, v) {
  await remplir(page, `#config-formulaire .case[data-cle="${cle}"] > [data-case]`, v);
}
// Une partie d'une case faite de cases (`[data-partie]`).
async function sous(page, de, cle, v) {
  await remplir(page, `#config-formulaire .case[data-cle="${de}"] [data-partie="${cle}"] [data-case]`, v);
}
const texte = (page) => page.$eval("body", (b) => b.innerText);
function etape(t) { console.log(`\n== ${t}`); }

(async () => {
  etape("lancer au 02/11/2026");
  const l = await banc.lancer(B, { jour: "2026-11-02" });
  console.log(l.url, l.jour);

  etape("« + » : ajouter la compagnie");
  let { page, fermer } = await banc.ouvrir(B);
  await page.click(".tuile.ajouter .invite");
  await page.waitForTimeout(300);
  await banc.capture(page, C + "p01-avis-ajouter.png");
  if (await page.isVisible("#avis-continuer")) await page.click("#avis-continuer");
  await page.click("#choix-venue .venue[data-venue=neuve]");
  await page.fill("#choix-venue-nom input", NOM);
  await page.click("#choix-venue-nom button[type=submit]");
  await page.waitForLoadState("load");
  await page.waitForTimeout(3000);
  await banc.capture(page, C + "p02-compagnie-ajoutee.png");
  await voile(page);

  etape("la fiche Entreprise (convention 3090)");
  await page.click("button[data-vue=configuration]");
  await page.click("button[data-fiche=entreprise]"); await page.waitForTimeout(1500);
  await champ(page, "idcc", "3090"); await page.waitForTimeout(800);
  for (const [k, v] of Object.entries({ siret: "32520440200011", naf: "9001Z", licence_spectacle: "PLATESV-D-2024-000352",
    premiere_embauche: "2026-11-20", adresse_affichage: "12 quai de la Fosse", code_postal: "44000", commune_affichage: "Nantes",
    urssaf_compte: "5200000000", congesspectacles_adherent: "0000052000F" })) await champ(page, k, v);
  // Sous « Avancé » : le tiroir s'ouvre.
  await page.$eval('#config-formulaire .case[data-cle="affiliation_france_travail"]', (c) => { const d = c.closest("details"); if (d) d.open = true; });
  await champ(page, "affiliation_france_travail", "80000052008");
  for (const [k, v] of Object.entries({ prenom_affichage: "Adolphe", nom_affichage: "Appia", fonction: "Gérant", tel: "0100000052", email: "direction@les-treteaux.invalid" })) await sous(page, "signataire", k, v);
  await sous(page, "declarant_dsn", "civilite", "01");
  for (const [k, v] of Object.entries({ nom_prenom_affichage: "Appia Adolphe", tel: "0100000052", email: "direction@les-treteaux.invalid" })) await sous(page, "declarant_dsn", k, v);
  await sous(page, "banque", "iban", "FR7612345007943252044000023"); await sous(page, "banque", "bic", "BANQFRPPXXX");
  await sous(page, "taux_atmp", "valeur", "1,10"); await sous(page, "taux_atmp", "code_risque", "923AD");
  await sous(page, "taux_atmp", "depuis", "01/01/2027");
  await banc.capture(page, C + "p03-entreprise-remplie.png");
  await page.click("#config-enregistrer"); await page.waitForTimeout(2500);
  let t = await texte(page);
  console.log(t.includes("Pour démarrer") ? t.slice(t.indexOf("Pour démarrer"), t.indexOf("Pour démarrer") + 400) : "plus rien ne manque");

  // Ce qui manque encore, la page le dit (« Pour démarrer ») : on suit ses liens, comme un testeur, jusqu'à la case.
  etape("« Pour démarrer » mène à ce qui manque");
  const manques = await page.$$eval("[data-manque-champ]", (bs) => bs.filter((b) => b.offsetParent).map((b) => b.dataset.manqueChamp));
  console.log("  manques :", manques.join(", ") || "aucun");
  if (manques.some((m) => /qualite/.test(m))) throw new Error("« Pour démarrer » demande la qualité du déclarant");
  const suivre = async (cle) => {
    await page.locator(`[data-manque-champ="${cle}"]`).filter({ visible: true }).first().click(); await page.waitForTimeout(1500);
    const vu = await page.$eval(`#config-formulaire .case[data-cle="${cle}"] > [data-case]`, (e) => ({
      visible: !!(e.offsetWidth || e.offsetHeight), focus: document.activeElement === e, tiroir: !!e.closest("details:not([open])") }));
    console.log(`  ${cle} :`, JSON.stringify(vu));
    if (!vu.visible || vu.tiroir) throw new Error(`« Pour démarrer » mène à ${cle}, qui n'est pas visible`);
  };
  if (manques.includes("medecine_travail")) {
    await suivre("medecine_travail");
    await banc.capture(page, C + "p03b-sante-au-travail.png");
    await champ(page, "medecine_travail", "MT952");
  }
  if (manques.includes("taxe_sur_les_salaires")) {
    await suivre("taxe_sur_les_salaires");
    await sous(page, "taxe_sur_les_salaires", "tva", "assujettie"); await page.waitForTimeout(1000);
    await sous(page, "taxe_sur_les_salaires", "part_tva", "100"); await page.waitForTimeout(1000);
    await banc.capture(page, C + "p03c-taxe-sur-les-salaires.png");
  }
  await page.click("#config-enregistrer"); await page.waitForTimeout(2500);

  etape("les organismes et contrats de la DSN");
  await page.click("button[data-vue=configuration]");
  await page.click("#vue-configuration .avance-ouvrir");
  await page.click("button[data-fiche=organismes]"); await page.waitForTimeout(1500);
  // Un écran dont les textes donnent tout n'a pas de bouton : il n'y a rien à enregistrer.
  const enregistrerOrganismes = page.locator("#config-liste [data-enregistrer]");
  if (await enregistrerOrganismes.count()) { await enregistrerOrganismes.click(); await page.waitForTimeout(2000); }
  await page.click("button[data-fiche=entreprise]"); await page.waitForTimeout(1500);
  t = await texte(page);
  console.log(t.includes("Pour démarrer") ? t.slice(t.indexOf("Pour démarrer"), t.indexOf("Pour démarrer") + 300) : "plus rien ne manque");
  if (await page.locator("[data-manque-champ]").filter({ visible: true }).count()) throw new Error("« Pour démarrer » demande encore quelque chose");
  if (await page.isVisible("#etat-global .pastille.erreur")) throw new Error("la configuration se dit en erreur : " + await page.textContent("#etat-global"));
  await banc.capture(page, C + "p04-configuration-complete.png");

  etape("une salariée : Loïe Fuller, comédienne");
  await page.click("button[data-fiche=salarie]"); await page.waitForTimeout(1000);
  await page.click("text=+ un salarié"); await page.waitForTimeout(1500);
  for (const [k, v] of Object.entries({ prenom_affichage: "Loïe", nom_affichage: "Fuller", nir: "2820144999002", nir_cle: "46",
    date_naissance: "1982-01-15", lieu_naissance_affichage: "Villeneuve-sur-Loire", departement_naissance: "44", pays_naissance: "FR",
    code_nationalite_dsn: "01", adresse_affichage: "7 rue de la Paix", code_postal: "44000", commune_affichage: "Nantes",
    email: "loie.fuller@exemple.invalid" })) await champ(page, k, v);
  // Un testeur enregistre sans avoir vu le métier : la page dit lequel manque et où il se choisit.
  await page.click("#config-enregistrer"); await page.waitForTimeout(2000);
  t = await texte(page);
  console.log("  sans métier :", t.includes("Enregistrement refusé") ? t.slice(t.indexOf("Enregistrement refusé"), t.indexOf("Enregistrement refusé") + 200).replace(/\s+/g, " ") : "enregistré ?");
  await banc.capture(page, C + "p05a-sans-metier.png");
  if (await page.isVisible("text=Corriger")) await page.click("text=Corriger");
  await page.waitForTimeout(500);
  // Le métier se choisit dans la liste que la route rend ; à la relecture, elle remplit l'intitulé de l'emploi.
  await champ(page, "code_emploi_ft", "COM010"); await page.waitForTimeout(1500);
  console.log("  intitulé d'emploi prérempli :", await page.$eval('#config-formulaire .case[data-cle="emploi_affichage"] > [data-case]', (e) => e.value));
  await page.click("#config-enregistrer"); await page.waitForTimeout(2500);
  await banc.capture(page, C + "p05-salariee.png");

  etape("un spectacle");
  await page.click("button[data-fiche=spectacle]"); await page.waitForTimeout(1000);
  await page.click("text=+ un spectacle"); await page.waitForTimeout(1500);
  await champ(page, "titre", "Le Banc des menteurs");
  await champ(page, "numero_objet", "266Z00952011");
  await page.click("#config-enregistrer"); await page.waitForTimeout(2500);

  etape("l'engagement : deux cachets, les 20 et 21/11/2026");
  await page.click("button[data-vue=paie]"); await page.waitForTimeout(1500);
  await page.click("text=+ un engagement"); await page.waitForTimeout(1500);
  // La carte se redessine de ce que la route rend après chaque case : chaque geste la relit.
  const bloc = page.locator(".engagement").last();
  const ligne = (cle) => bloc.locator(`.ligne-paie [data-cle="${cle}"]`).first();
  await bloc.locator('[data-cle="salarie"] select').selectOption({ index: 1 }); await page.waitForTimeout(1500);
  await bloc.locator('[data-cle="spectacle"] select').selectOption({ index: 1 }); await page.waitForTimeout(1500);
  if (!await bloc.locator(".ligne-paie").count()) { await bloc.locator(".ajouter-ligne").click(); await page.waitForTimeout(1500); }
  await ligne("rubrique").selectOption("cachet"); await page.waitForTimeout(1500);
  // Les jours de la ligne (ceux du mois et ceux des mois suivants) : une case, son bouton ouvre le calendrier.
  await ligne("dates").locator(".jours-coches").click(); await page.waitForTimeout(400);
  await page.click(".cal .c-jour[data-jour$='-20']"); await page.click(".cal .c-jour[data-jour$='-21']");
  await page.mouse.click(5, 300); await page.waitForTimeout(1500);
  await ligne("quantite").fill("2"); await ligne("quantite").press("Tab"); await page.waitForTimeout(1500);
  await ligne("taux").fill("150"); await ligne("taux").press("Tab"); await page.waitForTimeout(1500);
  await ligne("lieu").fill("Salle fictive de Rezé");
  await ligne("lieu").press("Tab");
  await page.waitForTimeout(3000);
  await banc.capture(page, C + "p06-engagement.png");
  t = await texte(page);
  console.log(t.slice(t.indexOf("NET À VIRER"), t.indexOf("NET À VIRER") + 120));

  etape("la boîte « Envoyer les DPAE » de la fictive ajoutée (rien n'y part)");
  await page.click("text=Envoyer les DPAE…").catch(() => {});
  await page.waitForTimeout(1500);
  await banc.capture(page, C + "p07-envoyer-les-dpae.png");
  await fermer();

  etape("geste d'atelier : la compagnie devient une fictive aux envois simulés");
  await banc.simuler(B);
  for (const j of ["2026-11-20", "2026-12-01", "2026-12-16"]) {
    etape(`le calendrier avance au ${j}`);
    const r = await banc.jour(B, j);
    for (const p of (r.veille && r.veille.dernier && r.veille.dernier.horloge) || []) console.log("  " + p);
  }

  etape("relever les retours (« relever maintenant »)");
  ({ page, fermer } = await ouvrir());
  await page.waitForTimeout(7000);
  await page.click("#veille-maintenant"); await page.waitForTimeout(6000);
  await banc.capture(page, C + "p08-apres-releve.png");
  await page.click("button[data-vue=historique]").catch(() => {}); await page.waitForTimeout(2500);
  await banc.capture(page, C + "p09-historique.png");
  await fermer();
  banc.arreter(B);
  console.log("\nbanc arrêté ; scénario :", B + "/scenario");
})().catch((e) => { console.error(e); try { banc.arreter(B); } catch (x) {} process.exit(1); });
