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
  site: { texte: "Et sur puppetpaie.fr,\non simule une paie en ligne.", duree: 5.6 },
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
  const cadrer = (quand, x, y, z, d = .8) => camera.push({ t: quand, x, y, z, d });

  cadrer(a("choisir", .06), 262, 610, 1.95, .9);
  cliquer(a("choisir", .19), E.mois.plus, "vide");
  cliquer(a("choisir", .30), E.vide.salarie, "salaries");
  cliquer(a("choisir", .40), E.salaries.delmas, "salarie");
  cliquer(a("choisir", .52), E.salarie.spectacle, "spectacles");
  cliquer(a("choisir", .62), E.spectacles.fil, "spectacle");
  cadrer(a("choisir", .64), 420, 775, 1.95, .7);
  cliquer(a("choisir", .74), E.spectacle.jours, "calendrier");
  cliquer(a("choisir", .86), E.calendrier.j29, "jour1");
  cliquer(a("choisir", .95), E.jour1.j30, "jour2", .2);

  cadrer(a("cachet", 0), 560, 690, 2.1, .7);
  ecrans.push({ t: a("cachet", .06), etat: "dates" });
  cliquer(a("cachet", .18), E.dates.taux, "dates");
  const frappes = [.25, .31, .37].map((p) => a("cachet", p));
  frappes.forEach((q, i) => ecrans.push({ t: q, etat: "taux" + (i + 1) }));
  ecrans.push({ t: a("cachet", .47), etat: "net" });
  cadrer(a("cachet", .47), 240, 760, 2.3, .7);
  const halos = [{ t: a("cachet", .6), d: D.cachet * .38, r: E.net.net }];

  cadrer(a("verifie", 0), 330, 740, 1.9, .7);
  cliquer(a("verifie", .32), E.net.aide, "aide", .55);
  cadrer(a("verifie", .4), 400, 850, 1.27, .8);
  cadrer(a("lire", 0), 262, 775, 1.95, .6);
  cliquer(a("lire", .26), E.aide.lire, "convention", .5);
  // La page de la convention : l'article surligné.
  const p = E.convention.passage;
  camera.push({ t: a("lire", .26) + .09, d: .001, x: 400, y: 400, z: 1.225 });
  cadrer(a("lire", .36), p[0] + p[2] / 2, p[1] + 190, 2.2, 1);

  ecrans.push({ t: a("conventions", .5), etat: "net" });
  camera.push({ t: a("conventions", .5), d: .001, x: 480, y: 740, z: 1.6 });
  souris.push({ t: a("conventions", .5), d: .001, x: 420, y: 960 });
  cliquer(a("valider", .17), E.net.valider, "valide", .5);
  cadrer(a("valider", .24), 400, 700, 1.3, .6);
  ecrans.push({ t: a("valider", .44), etat: "etapes" });
  cadrer(a("valider", .38), 400, 1210, 1.3, .9);

  // Les permanents, puis les intermittents, sur le même écran.
  const sauter = (quand, etat, x, y, z) => { ecrans.push({ t: quand, etat }); camera.push({ t: quand, d: .001, x, y, z }); };
  const autour = (r, s) => [r[0], r[1], r[2], s[1] + s[3] - r[1]];
  sauter(a("equipe", .02), "equipe", 400, 560, 1.225);
  cadrer(a("equipe", .1), 400, 560, 1.32, 2.6);
  halos.push({ t: a("equipe", .1), d: D.equipe * .42, r: autour(E.equipe.cdi1, E.equipe.cdi2) }, { t: a("equipe", .54), d: D.equipe * .44, r: autour(E.equipe.cachet1, E.equipe.cachet2) });

  // Le site : l'accueil défile jusqu'au simulateur, qui calcule un cachet.
  const P = site.site;
  sauter(a("site", 0), "site-accueil", 280, 286, 1.75);
  souris.push({ t: a("site", 0), d: .001, x: 430, y: 480 });
  cadrer(a("site", .12), 280, P.accueil.simuler[1] - 60, 1.75, D.site * .2);
  const lien = P.accueil.simuler;
  cliquer(a("site", .43), [lien[0], lien[1] + lien[3] - 30, 150, 22], "site-simulateur", D.site * .1);
  camera.push({ t: a("site", .43) + .09, d: .001, x: 280, y: 286, z: 1.75 });
  cliquer(a("site", .57), P.simulateur.montant, "site-simulation");
  cadrer(a("site", .66), 280, P.simulation.resultat[1] + 200, 1.75, .9);
  const T = { logoPret: A.presente + 1.1, presente: A.presente + .7, bleu: A.choisir - .45, conventions: A.conventions, valider: A.valider, feuille: a("valider", .66), equipe: A.equipe, fin: A.fin };
  const sous = Object.entries(PHRASES).filter(([k]) => !["accroche", "presente", "fin"].includes(k)).map(([k, q]) => ({ t: A[k] + .05, f: A[k] + D[k], texte: q.texte }));
  sous[0].t += .15;
  return {
    duree: t, T, ecrans: ecrans.sort((x, y) => x.t - y.t), camera, souris, clics, halos, frappes, sous,
    sansSouris: [[a("lire", .36), a("conventions", .6)], [a("valider", .36), a("site", .12)], [a("site", .72), 1e9]],
    accroche: PHRASES.accroche.texte, presente: "Le logiciel de paie du spectacle.", gratuit: PHRASES.fin.texte,
    phrases: Object.entries(PHRASES).map(([k, q]) => ({ nom: k, texte: q.texte, t: A[k], duree: D[k] })),
  };
};
