/* LE FILM DE BASE : « En 2027, faire des paies devient gratuit ! » (le texte est de Léandre).
 * Chaque phrase dit sa durée en secondes ; avec une voix, on donne la durée dite et le reste suit. */
"use strict";
const PHRASES = {
  accroche: { texte: "En 2027, faire des paies devient gratuit !", duree: 3.6 },
  cadeau: { texte: "Nous avons un cadeau pour vous 😉", duree: 3 },
  presente: { texte: "PuppetPaie !", duree: 2.6 },
  choisir: { texte: "On choisit la personne,\nle spectacle, les jours.", duree: 8 },
  cachet: { texte: "On tape le cachet.\nLe net est là, tout de suite.", duree: 5.4 },
  verifie: { texte: "Chaque taux est vérifié\ndans les textes.", duree: 7 },
  rubriques: { texte: "Toutes les rubriques sont là :\ndéfraiement, nuitée, repas…", duree: 9 },
  conventions: { texte: "Deux conventions collectives,\nprises en entier.", duree: 3.8 },
  valider: { texte: "On valide, et les étapes\nsont toutes indiquées\nsur le tableau de bord.", duree: 6 },
  documents: { texte: "DPAE, contrat, bulletin\net DSN suivent.", duree: 4.4 },
  equipe: { texte: "Permanents et intermittents :\nil n'y a aucune limite.", duree: 9 },
  fin: { texte: "Gratuit. Et libre.", duree: 4.2 },
};

module.exports = function film(etats, site, durees = {}) {
  const D = {}, A = {}; let t = 0;
  for (const [k, p] of Object.entries(PHRASES)) { D[k] = durees[k] || p.duree; A[k] = t; t += D[k]; }
  // Un moment d'une phrase, en part de sa durée.
  const a = (k, part) => A[k] + D[k] * part;
  const E = etats.etats, mil = (r) => ({ x: r[0] + r[2] / 2, y: r[1] + r[3] / 2 });
  const ecrans = [{ t: 0, etat: "mois" }], souris = [{ t: 0, x: 420, y: 760, d: 0 }], clics = [], camera = [{ t: 0, x: 400, y: 470, z: 1.225, d: 0 }];
  // Un clic : la souris y va, clique, et l'écran suivant arrive.
  const cliquer = (quand, r, etat, trajet = .6) => { const m = mil(r); souris.push({ t: quand - trajet, d: trajet * .92, x: m.x, y: m.y + 3 }); clics.push(quand); ecrans.push({ t: quand + .09, etat }); };
  const cadrer = (quand, x, y, z, d = .8) => camera.push({ t: quand, x, y, z: z * 1.1, d: d * 1.35 });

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
  cliquer(a("choisir", .95), E.jour1.j30, "jour2", .4);

  // Taper le cachet : la caméra plonge sur la case, puis sur le net.
  cadrer(a("cachet", 0), 590, 680, 3.1, .65);
  cliquer(a("cachet", .18), E.dates.taux, "dates");
  const frappes = [.25, .31, .37].map((p) => a("cachet", p));
  frappes.forEach((q, i) => ecrans.push({ t: q, etat: "taux" + (i + 1) }));
  ecrans.push({ t: a("cachet", .46), etat: "net" });
  { const m = mil(E.net.net); cadrer(a("cachet", .46), m.x + 30, m.y, 4.4, .7); }
  const halos = [{ t: a("cachet", .66), d: D.cachet * .33, r: E.net.net }];

  // La source d'un taux : la bulle d'aide, puis l'article de la convention.
  cadrer(a("verifie", 0), 300, 690, 2.5, .7);
  cliquer(a("verifie", .17), E.net.aide, "aide");
  cadrer(a("verifie", .2), 400, 850, 1.5, .7);
  cadrer(a("verifie", .38), 240, 780, 2.5, .6);
  cliquer(a("verifie", .52), E.aide.lire, "convention");
  const p = E.convention.passage;
  camera.push({ t: a("verifie", .52) + .09, d: .001, x: 400, y: 400, z: 1.35 });
  cadrer(a("verifie", .64), p[0] + p[2] / 2, p[1] + 190, 2.25, 1);

  // Les rubriques claquent l'une devant l'autre et s'entassent : trois posées, puis de plus en plus vite, jusqu'à la plus rare.
  const sauter = (quand, etat, x, y, z) => { ecrans.push({ t: quand, etat }); camera.push({ t: quand, d: .001, x, y, z }); };
  const R = E.rubriques, yr = mil(E["ligne-neuve"].rubrique).y;
  sauter(a("rubriques", 0), "lignes", 300, yr - 40, 2);
  souris.push({ t: a("rubriques", 0), d: .001, x: 330, y: yr + 120 });
  cliquer(a("rubriques", .09), E.lignes.ligne, "ligne-neuve");
  cadrer(a("rubriques", .1), 270, yr, 2.35, .7);
  const claques = [.23, .32, .41].map((k) => a("rubriques", k));
  let q = a("rubriques", .49);
  for (let i = 3; i < R.choix.length; i++) { claques.push(q); q += Math.max(.13, .34 * Math.pow(.87, i - 3)); }
  const cible = mil(E["ligne-neuve"].rubrique);
  souris.push({ t: claques[0] - .65, d: .5, x: cible.x, y: cible.y }); clics.push(claques[0] - .08);
  const pile = { fin: A.conventions, bande: R.bande, choix: R.choix.map((c, i) => ({ t: claques[i], r: c.r })) };

  ecrans.push({ t: a("conventions", .5), etat: "net" });
  camera.push({ t: a("conventions", .5), d: .001, x: 480, y: 740, z: 1.4 });
  souris.push({ t: a("conventions", .5), d: .001, x: 420, y: 960 });
  cadrer(a("valider", .02), 600, 800, 2.3, .65);
  cliquer(a("valider", .22), E.net.valider, "valide");
  cadrer(a("valider", .26), 400, 660, 1.35, .6);
  ecrans.push({ t: a("valider", .52), etat: "etapes" });
  cadrer(a("valider", .5), 400, 1180, 1.3, .7);
  // Les étapes s'éclairent l'une après l'autre.
  ["DPAE", "Contrats", "DSN", "Documents"].forEach((k, i) => halos.push({ t: a("valider", .68) + i * .4, d: .4, r: E.etapes[k] }));

  // Les permanents, puis les intermittents, sur le même écran.
  const autour = (r, s) => [r[0], r[1], r[2], s[1] + s[3] - r[1]];
  sauter(a("equipe", .02), "equipe", 400, 420, 1.3);
  cadrer(a("equipe", .04), 270, 440, 1.95, .8);
  cadrer(a("equipe", .22), 270, 760, 1.6, .9);
  halos.push({ t: a("equipe", .08), d: D.equipe * .14, r: autour(E.equipe.cdi1, E.equipe.cdi2) }, { t: a("equipe", .27), d: D.equipe * .12, r: autour(E.equipe.cachet1, E.equipe.cachet2) });
  // Le dernier geste : dans la configuration, la case des cinquante salariés.
  cadrer(a("equipe", .39), 270, 300, 1.8, .6);
  souris.push({ t: a("equipe", .38), d: .001, x: 330, y: 520 });
  cliquer(a("equipe", .49), E.equipe.onglet, "config", .7);
  const cc = mil(E.config.coche);
  camera.push({ t: a("equipe", .49) + .09, d: .001, x: 400, y: 540, z: 1.35 });
  cadrer(a("equipe", .57), 400, cc.y, 1.35, 1.2);
  cadrer(a("equipe", .74), 230, cc.y, 2.7, .7);
  souris.push({ t: a("equipe", .7), d: .001, x: 330, y: cc.y + 130 });
  cliquer(a("equipe", .87), E.config.coche, "config-coche", .8);
  souris.push({ t: a("equipe", .91), d: .5, x: 150, y: cc.y + 75 });
  const T = { logoPret: A.presente + .3, cadeau: A.cadeau, presente: A.presente + .5, entree: A.choisir - .45, conventions: A.conventions, valider: A.valider, feuille: a("documents", .12), equipe: A.equipe, fin: A.fin };
  const sous = Object.entries(PHRASES).filter(([k]) => !["accroche", "cadeau", "presente", "fin"].includes(k)).map(([k, q]) => ({ t: A[k] + .05, f: A[k] + D[k], texte: q.texte }));
  sous[0].t += .15;
  return {
    duree: t, T, ecrans: ecrans.sort((x, y) => x.t - y.t), camera, souris, clics, halos, pile, claques,
    // Les écrans qui sont un autre lieu : on y plonge.
    plongees: ["convention", "etapes", "equipe", "config"],
    frappes, sous,
    sansSouris: [[a("verifie", .52) + .2, a("rubriques", 0)], [a("rubriques", .24), a("conventions", .6)], [a("valider", .45), a("equipe", .4)], [a("equipe", .49) + .2, a("equipe", .76)]],
    accroche: PHRASES.accroche.texte, cadeau: PHRASES.cadeau.texte, presente: "Le logiciel de paie du spectacle.", gratuit: PHRASES.fin.texte,
    phrases: Object.entries(PHRASES).map(([k, q]) => ({ nom: k, texte: q.texte, t: A[k], duree: D[k] })),
  };
};
