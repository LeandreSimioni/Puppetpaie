/* LE FILM DE BASE : « Et si faire ses paies devenait gratuit ? ».
 * Chaque phrase dit sa durée en secondes ; avec une voix, on donne la durée dite et le reste suit. */
"use strict";
const PHRASES = {
  accroche: { texte: "Et si faire ses paies devenait gratuit ?", duree: 3.3 },
  presente: { texte: "PuppetPaie, le logiciel de paie du spectacle.", duree: 3.0 },
  choisir: { texte: "On choisit la personne,\nle spectacle, les jours.", duree: 5.4 },
  cachet: { texte: "On tape le cachet.\nLe net est là, tout de suite.", duree: 3.8 },
  verifie: { texte: "Chaque taux est vérifié\ndans les textes.", duree: 3.0 },
  lire: { texte: "Un clic, et on lit la source.", duree: 3.6 },
  conventions: { texte: "Deux conventions collectives,\nprises en entier.", duree: 3.4 },
  valider: { texte: "On valide : DPAE, contrat,\nbulletin et DSN suivent.", duree: 4.6 },
  equipe: { texte: "Permanents et intermittents,\ndans le même mois.", duree: 3.4 },
  site: { texte: "Et sur puppetpaie.fr,\non simule une paie en ligne.", duree: 6.4 },
  fin: { texte: "Gratuit. Et libre.", duree: 3.6 },
};

module.exports = function film(etats, site, durees = {}) {
  const D = {}, A = {}; let t = 0;
  for (const [k, p] of Object.entries(PHRASES)) { D[k] = durees[k] || p.duree; A[k] = t; t += D[k]; }
  // Un moment d'une phrase, en part de sa durée.
  const a = (k, part) => A[k] + D[k] * part;
  const E = etats.etats, mil = (r) => ({ x: r[0] + r[2] / 2, y: r[1] + r[3] / 2 });
  const ecrans = [{ t: 0, etat: "mois" }], souris = [{ t: 0, x: 420, y: 760, d: 0 }], clics = [], camera = [{ t: 0, x: 400, y: 470, z: 1.225, d: 0 }];
  // Un clic : la souris y va, clique, et l'écran suivant arrive.
  const cliquer = (quand, r, etat, trajet = .42) => { const m = mil(r); souris.push({ t: quand - trajet, d: trajet * .92, x: m.x, y: m.y + 3 }); clics.push(quand); ecrans.push({ t: quand + .09, etat }); };
  const cadrer = (quand, x, y, z, d = .8) => camera.push({ t: quand, x, y, z: z * 1.1, d });

  // Choisir : la caméra suit la main.
  cadrer(a("choisir", .02), 210, 560, 1.9, .9);
  cliquer(a("choisir", .18), E.mois.plus, "vide");
  cadrer(a("choisir", .19), 230, 650, 2.45, .55);
  cliquer(a("choisir", .29), E.vide.salarie, "salaries");
  cliquer(a("choisir", .39), E.salaries.delmas, "salarie");
  cadrer(a("choisir", .42), 370, 660, 2.45, .6);
  cliquer(a("choisir", .52), E.salarie.spectacle, "spectacles");
  cliquer(a("choisir", .62), E.spectacles.fil, "spectacle");
  cadrer(a("choisir", .64), 440, 790, 2.15, .6);
  cliquer(a("choisir", .74), E.spectacle.jours, "calendrier");
  cliquer(a("choisir", .86), E.calendrier.j29, "jour1");
  cliquer(a("choisir", .95), E.jour1.j30, "jour2", .2);

  // Taper le cachet : la caméra plonge sur la case, puis sur le net.
  cadrer(a("cachet", 0), 590, 680, 3.1, .65);
  cliquer(a("cachet", .18), E.dates.taux, "dates");
  const frappes = [.25, .31, .37].map((p) => a("cachet", p));
  frappes.forEach((q, i) => ecrans.push({ t: q, etat: "taux" + (i + 1) }));
  ecrans.push({ t: a("cachet", .46), etat: "net" });
  { const m = mil(E.net.net); cadrer(a("cachet", .46), m.x + 30, m.y, 4.4, .7); }
  const halos = [{ t: a("cachet", .66), d: D.cachet * .33, r: E.net.net }];

  cadrer(a("verifie", 0), 300, 690, 2.5, .7);
  cliquer(a("verifie", .3), E.net.aide, "aide", .5);
  cadrer(a("verifie", .36), 400, 850, 1.3, .8);
  cadrer(a("lire", 0), 240, 780, 2.5, .6);
  cliquer(a("lire", .24), E.aide.lire, "convention", .5);
  const p = E.convention.passage;
  camera.push({ t: a("lire", .24) + .09, d: .001, x: 400, y: 400, z: 1.225 });
  cadrer(a("lire", .4), p[0] + p[2] / 2, p[1] + 190, 2.25, 1);

  ecrans.push({ t: a("conventions", .5), etat: "net" });
  camera.push({ t: a("conventions", .5), d: .001, x: 480, y: 740, z: 1.4 });
  souris.push({ t: a("conventions", .5), d: .001, x: 420, y: 960 });
  cadrer(a("valider", .02), 600, 800, 2.3, .65);
  cliquer(a("valider", .17), E.net.valider, "valide", .5);
  cadrer(a("valider", .2), 400, 660, 1.35, .6);
  ecrans.push({ t: a("valider", .4), etat: "etapes" });
  cadrer(a("valider", .36), 330, 1200, 1.6, .7);
  // Les étapes s'éclairent l'une après l'autre.
  ["DPAE", "Contrats", "DSN", "Documents"].forEach((k, i) => halos.push({ t: a("valider", .46) + i * .24, d: .24, r: E.etapes[k] }));

  // Les permanents, puis les intermittents, sur le même écran.
  const sauter = (quand, etat, x, y, z) => { ecrans.push({ t: quand, etat }); camera.push({ t: quand, d: .001, x, y, z }); };
  const autour = (r, s) => [r[0], r[1], r[2], s[1] + s[3] - r[1]];
  sauter(a("equipe", .02), "equipe", 400, 420, 1.3);
  cadrer(a("equipe", .06), 270, 440, 1.95, .8);
  cadrer(a("equipe", .5), 270, 760, 1.6, .9);
  halos.push({ t: a("equipe", .16), d: D.equipe * .34, r: autour(E.equipe.cdi1, E.equipe.cdi2) }, { t: a("equipe", .56), d: D.equipe * .43, r: autour(E.equipe.cachet1, E.equipe.cachet2) });

  // Le site : l'accueil défile jusqu'au simulateur, où l'on tape un cachet.
  const P = site.site, lien = P.accueil.simuler;
  sauter(a("site", 0), "site-accueil", 280, 286, 1.75);
  souris.push({ t: a("site", 0), d: .001, x: 430, y: 480 });
  cadrer(a("site", .1), 280, lien[1] - 60, 1.75, D.site * .2);
  cliquer(a("site", .36), [lien[0], lien[1] + lien[3] - 30, 150, 22], "site-simulateur", D.site * .08);
  // La main reste où elle était sur la vitre.
  souris.push({ t: a("site", .36) + .09, d: .001, x: lien[0] + 75, y: 286 + lien[3] - 16 + 60 });
  camera.push({ t: a("site", .36) + .09, d: .001, x: 280, y: 286, z: 1.75 });
  cadrer(a("site", .4), 280, 260, 2.05, .5);
  cliquer(a("site", .46), P.simulateur.rubrique, "site-rubrique", .4);
  cliquer(a("site", .54), P.simulateur.quantite, "site-quantite", .32);
  cliquer(a("site", .62), P.simulateur.montant, "site-montant", .32);
  frappes.push(a("site", .56), a("site", .64), a("site", .67));
  ecrans.push({ t: a("site", .67), etat: "site-simulation" });
  cadrer(a("site", .7), 280, P.simulation.resultat[1] + 130, 1.8, .8);
  halos.push({ t: a("site", .8), d: D.site * .19, r: [16, P.simulation.resultat[1] + 14, 528, 84] });
  const T = { logoPret: A.presente + 1.1, presente: A.presente + .7, entree: A.choisir - .45, conventions: A.conventions, valider: A.valider, feuille: a("valider", .68), equipe: A.equipe, fin: A.fin };
  const sous = Object.entries(PHRASES).filter(([k]) => !["accroche", "presente", "fin"].includes(k)).map(([k, q]) => ({ t: A[k] + .05, f: A[k] + D[k], texte: q.texte }));
  sous[0].t += .15;
  return {
    duree: t, T, ecrans: ecrans.sort((x, y) => x.t - y.t), camera, souris, clics, halos,
    // Les écrans qui sont un autre lieu : on y plonge.
    plongees: ["convention", "etapes", "equipe", "site-accueil", "site-simulateur"],
    frappes, sous,
    sansSouris: [[a("lire", .3), a("conventions", .6)], [a("valider", .36), a("site", .05)], [a("site", .74), 1e9]],
    accroche: PHRASES.accroche.texte, presente: "Le logiciel de paie du spectacle.", gratuit: PHRASES.fin.texte,
    phrases: Object.entries(PHRASES).map(([k, q]) => ({ nom: k, texte: q.texte, t: A[k], duree: D[k] })),
  };
};
