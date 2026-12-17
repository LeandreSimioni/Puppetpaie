# Arrêté du 24 mai 1971 (mannequins)

« Calcul des cotisations de sécurité sociale dues pour les mannequins et conditions d'attribution aux intéressés des
prestations des assurances maladie, maternité, invalidité et décès », Journal officiel du 8 juin 1971, page 5532.
Légifrance refuse le nuage (403) : Léandre a relevé la page du JORF le 17/12/2026 ; elle est déposée entière, telle
que servie (`jorf-arrete-mannequins-19710524.pdf`), et l'arrêté transcrit (`jorf-arrete-mannequins-19710524.md`). Le
BOSS le cite parmi ses textes de référence (`../boss/boss-assiette-generale-20260801.txt`, l. 1536).

« L'article L. 242-1 » qu'il vise est l'ancienne numérotation du code de la sécurité sociale ; les mannequins sont
aujourd'hui au 16° de L. 311-3 (INFERENCE : l'article n'est pas déposé ; la page de l'Urssaf et le BOSS ci-dessous
disent la même règle pour « les mannequins » sans autre condition).

## Où le moteur s'en sert

- **art. 1** (les taux, les plafonds de rémunération et les vignettes des artistes du spectacle, applicables aux
  mannequins) : le métier `CAT-MANNEQUIN` porte le statut `artiste` (`logiciel/donnees/emplois-base.json`) ; le moteur
  lui applique donc
  - les taux des artistes, 70 % du régime général (arrêté du 24/01/1975, art. 1 et 2,
    `../arrete-1975-artistes-du-spectacle/`), cuits dans les taux du statut `artiste` du barème et dans
    `droit::bareme::PART_DES_TAUX_D_UN_ARTISTE` (versement mobilité, AT/MP) ;
  - le plafond d'un artiste engagé moins de cinq jours continus, douze fois le plafond horaire par journée de travail
    (arrêté du 24/01/1975, art. 3, al. 2), et l'absence de régularisation annuelle du plafond : `droit/src/plafond.rs`
    (`engagement_court`, `se_regularise`), qui lit le statut `artiste`.
  Deux autres émetteurs disent la même chose : BOSS, assiette générale, § 1090 (« Sont notamment visés les artistes du
  spectacle, les mannequins ») et § 1100 (« Pour les artistes du spectacle et les mannequins dont la période
  d'engagement est inférieure à 5 jours consécutifs, le plafond applicable à cette période est égal à 12 fois le
  plafond horaire par jour d'engagement ») ; Urssaf, taux réduits (`../urssaf-taux-reduits-artistes/`,
  `urssaf-taux-reduits-cas-particuliers-20261123.txt`, l. 179 : « Les mannequins bénéficient de taux de cotisations
  dérogatoires égaux à 70 % des taux de droit commun »).
  Les vignettes (arrêté du 17 juillet 1964) : le moteur déclare par la DSN ; il n'en fait rien.
- **art. 2** (les conditions d'attribution des prestations maladie, maternité, invalidité et décès des artistes) : elles
  regardent la caisse d'assurance maladie qui sert les prestations, pas l'employeur ; le moteur n'en calcule rien.

## Empreintes

- `jorf-arrete-mannequins-19710524.pdf` : `e24a1649c1ddac51c20c4047b8d68582974b4c534b941eda291c905c4abb4d2f`
- `jorf-arrete-mannequins-19710524.md` : `9b9e3ac96d1158877993ce881d0c0f9cbddc437d8f2cdb450d1637773f8d58d0`
