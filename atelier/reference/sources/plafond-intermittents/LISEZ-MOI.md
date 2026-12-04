# Le plafond d'un intermittent : vieillesse plafonnée, FNAL, chômage (point 22, vague 1i, 10/10/2026)

Ce dossier rassemble les textes sur lesquels le moteur assied, pour un intermittent, la vieillesse plafonnée, le FNAL
et la contribution chômage sur **son** plafond, celui que le bas du bulletin imprime (`droit/src/plafond.rs`,
`calcul::plafond_de_l_engagement`). Les articles de code et l'arrêté de 1975 ne sont pas copiés ici : ils sont relevés
dans la base LEGI de la DILA par `atelier/outils/relever_les_codes.py` (rubrique `plafond` du code de la sécurité
sociale, texte `artistes-1975`), et déposés à côté.

## Les textes, et ce qu'on en lit

### Code de la sécurité sociale (`../code-de-la-securite-sociale/`, relevé LEGI du 10/10/2026, `xml/` et `articles-20261010.md`)

- **L. 241-3** (`LEGIARTI000051289018`, en vigueur depuis le 01/01/2026) : la vieillesse est assise sur les revenus
  d'activité « dans la limite d'un plafond fixé annuellement ».
- **D. 242-4** (`LEGIARTI000053302465`, 01/01/2026) : 8,55 % / 6,90 % « sur la part de la rémunération dans la limite
  du plafond prévu au premier alinéa de l'article L. 241-3 » ; 2,11 % / 0,40 % sur la totalité.
- **R. 242-2** (`LEGIARTI000039222466`, 01/01/2020), I : calcul « chaque mois, dans la limite de la valeur mensuelle
  du plafond » ; al. 2, plafond « ajusté prorata temporis, en fonction de la périodicité de la paie, pour les salariés
  mentionnés aux articles L. 3242-3 » (intermittents, temporaires) ; al. 3 : « Lorsque le contrat de travail d'un
  salarié ne couvre pas l'intégralité des périodes [...], les plafonds [...] sont réduits à due proportion du nombre de
  jours de la période pendant laquelle les personnes sont employées. » C'est le prorata calendaire de `plafond.rs`.
- **D. 242-17 à D. 242-19** : valeurs journalière (IV de D. 242-17) et horaire (D. 242-19 : « la valeur horaire est
  égale à la valeur mensuelle multipliée par 12 et divisée par le nombre d'heures annuelles de travail »), arrondies à
  l'euro. Le plafond horaire 2026 (30 €) est dans `logiciel/donnees/baremes/2026.json`, `plafond_securite_sociale`.

### Arrêté du 24 janvier 1975 (`../arrete-1975-artistes-du-spectacle/`, JORFTEXT000000310494, relevé LEGI du 10/10/2026)

- **art. 1** : taux des artistes à 70 % du régime général ; **art. 2** : FNAL et versement transport à 70 %.
- **art. 3, al. 2** (`LEGIARTI000006782866`, en vigueur depuis le 30/12/2006) : « Pour les périodes d'engagement
  continu inférieures à cinq jours, le plafond mentionné à l'article L. 241-3 du code de la sécurité sociale applicable
  à chaque journée de travail accomplie par un artiste du spectacle pour un même employeur est égal à douze fois le
  plafond horaire, quels que soient le nombre d'heures et la nature du travail effectués dans ladite journée. »
- art. 3 bis : les utilisations secondaires (rediffusions) ; hors champ du moteur.

### Annexes VIII et X du 15/11/2024 au règlement d'assurance chômage (ce dossier)

- `unedic-annexe8-convention-20241115.pdf` (et `.txt`), `unedic-annexe10-convention-20241115.pdf` (et `.txt`) :
  https://unedic.org/ged/documents/regulatory_texts/pdf/TXT-ANX-RG-Annexe_8_2024.pdf et `..._10_2024.pdf`, relevés le
  10/10/2026. **Art. 49, al. 2** (annexe VIII p. 23, `.txt` l. 1203-1204 ; annexe X `.txt` l. 1181-1182) : « Les
  rémunérations mentionnées au premier alinéa sont comprises dans l'assiette des contributions dans la limite d'un
  plafond fixé à quatre fois le plafond mentionné à l'article L. 241-3 du code de la sécurité sociale. » Art. 50 : les
  taux (4 % + 5 % employeur, 2,40 % salarié ; 4,50 % pour certains CDD). **Art. 3 §1** (annexe X `.txt` l. 124-136 ;
  annexe VIII l. 134-146) : les actions de formation, sauf celles que l'assurance chômage rémunère, « sont assimilées à
  des heures de travail dans la limite des deux tiers du nombre d'heures fixé par le présent article » ; les heures
  d'enseignement retenues « sont imputées sur le contingent des actions de formation ». Le même §1 (annexe VIII `.txt`
  l. 124-131 ; annexe X l. 116-121) dit la limite mensuelle des heures (« dans les limites prévues à l'article L.
  3121-21 », majorée de 20 % « lorsque le salarié a travaillé pour plusieurs employeurs au cours du mois considéré,
  soit 250 heures »), les 28 cachets d'un mois, et leur prorata d'un mois que la période de référence ne couvre qu'en
  partie (divisés par 20,8, fois ses jours dans la période) : le moteur s'en sert dans `droit::cumul` (`Position::mois`,
  `MoisCompte`), pour les routes `droits` et `droits-des-pieces` et les conseils `historique:cachets-perdus` et
  `historique:heures-perdues` (`conseils.json`) ; les valeurs sont dans `rubriques-base.json`
  (`annexes.limite_mensuelle`, et `plafond_mensuel` du cachet). **Art. 12 §2** (annexe X `.txt` l. 513-516) exclut du
  salaire de référence les rémunérations des heures et des cachets au-delà de ces limites, sans dire comment les
  séparer : l'estimation de l'allocation de `droits-des-pieces` compte le brut entier, et le dit pour chaque mois qui
  dépasse, avec l'ordre de grandeur de ce qui sortirait, au prorata des heures (`routes/src/accueil/droits_des_pieces.rs`,
  `estimer`). Le moteur s'en sert pour les
  heures de formation d'une ligne prévue de `droits-des-pieces` (`droit::cumul::Position::heures_formation_retenues`,
  le plafond de 338 h dans `rubriques-base.json`, `annexes`, que le guide de France Travail dit en chiffres :
  `../chomage-intermittents/francetravail-guide-intermittents-20261020.txt`, l. 333-336). **Art. 65 §9** (annexe X
  `.txt` l. 1545-1549 ; annexe VIII l. 1509-1513) : quand les activités relèvent des deux annexes, « la condition
  d'affiliation est déterminée en totalisant les heures de travail accomplies au titre des annexes VIII et X », et
  « la réglementation applicable est celle de l'annexe qui correspond aux activités ayant permis de constater
  l'affiliation la plus importante ». Le moteur s'en sert dans `droits-des-pieces` (`AnnexesDesPaies`, l'annexe qui a
  le plus d'heures s'applique) ; la circulaire Unédic 2016-25 (`../unedic-circulaire-2016-25-annexes-8-10.txt`, fiche
  1, § 2.3.1) en donne les exemples.
- `unedic-circulaire-2025-05-contributions-20250501.pdf` (et `.txt`) : https://www.unedic.org/ged/documents/circulars/pdf/PRE-CIRC-Circulaire_n_2025-05_du_1er_mai_2025.pdf.
  Fiche technique 1.1 : « Les rémunérations dépassant 4 fois le plafond [...] demeurent exclues de l'assiette des
  contributions [...]. Cette règle est également applicable aux salariés relevant des annexes ». Vaut aussi pour les
  permanents (règlement général, art. 49, déposé depuis dans `../chomage-permanents/`, lot V2e).
- `unedic-fiche-assiette-des-contributions-20261010.html` (et `.txt`) :
  https://www.unedic.org/la-reglementation/fiches-thematiques/assiette-des-contributions, mise à jour du 05/10/2026 :
  l'AGS suit la même assiette ; « Intermittents du spectacle et VRP multicartes : Le plafond est appliqué employeur
  par employeur. »

### Norme DSN 2026.1 (`../../norme-dsn/texte/`)

- `bloc-S21.G00.78.txt` l. 209-213 (p. 294) : « 02 - Assiette brute plafonnée », « 03 - Assiette brute
  déplafonnée », « 07 - Assiette des contributions d'Assurance Chômage ».
- `bloc-S21.G00.23.txt` l. 35-36 (p. 168) : « 920 - Autre assiette », « 921 - Assiette plafonnée ».

## Où le moteur s'en sert

- `unedic-annexe8-convention-20241115.txt`, les listes des fonctions de l'annexe VIII (listes 1 à 10, jusqu'à « Liste
  des entreprises et établissements publics ») : `moteur-atelier extraire emplois` (`atelier/src/extraire/emplois.rs`)
  range en annexe 8 un code de la table ART que la liste France Travail de 2016 n'a pas, quand une de ces fonctions le
  nomme, ou quand les listes 6 et 7 en nomment l'emploi de base dont il est le chef, l'assistant ou l'adjoint (elles
  seules le disent, l. 2964 et 3146 ; un chef, un assistant ou un adjoint qu'aucune liste ne nomme et dont l'emploi de
  base n'est que dans une autre liste n'est pas relevé) ; `logiciel/donnees/nomenclature-emplois-ft.json`.
- `paie/src/calcul.rs`, `calculer` (7.6) : pour un intermittent, `brut_plafonne` = min(brut, plafond),
  `brut_x115_plafonne`, `brut_chomage` = min(brut, 4 × plafond) ; `plafond_de_l_engagement` (la seule source du
  plafond, celle du bas de bulletin).
- `logiciel/donnees/baremes/2026.json` : `vieil_plaf` sur `brut_plafonne`, `autres_2` (FNAL) sur
  `brut_x115_plafonne`, `chomage` sur `brut_chomage` (artiste et technicien) ; DSN : base 02 = `brut_plafonne`, 049 sur
  `brut_x115_plafonne`, base 07 et 040/048/041 sur `brut_chomage`.
- `paie/src/dsn.rs`, `assiettes_ctp` / `valeur_ctp` : sous le qualifiant 921, l'assiette plafonnée de la population
  (312/921, 334/921, 100/921, 332/921) ; `assiette_declaree` pour une régularisation.
- `logiciel/donnees/conseils.json` et `paie/src/conseils.rs` (ticket 224) : les articles 3 §1 (507 heures, 12 heures par
  cachet, 28 cachets par mois, l'enseignement plafonné), 3 §2 (5 heures par jour de suspension), 12 §2 et 30 (jours de
  travail, coefficient, seuil sans allocation, plafond de cumul) fondent les conseils de saisie et d'historique ; les
  constantes de l'article 30 sont dans `allocation-intermittents.json` (`activite_reprise`), que les conseils lisent.
- `logiciel/donnees/allocation-intermittents.json` et `droit::annee_de_chomage` (la route `droits-des-pieces`, l'année
  de chômage qui vient) : art. 19 (participation de 0,93 % du salaire journalier moyen, à dix ou huit heures par jour),
  art. 21 et 23 (franchises de congés payés et de salaires, leur ordre et leur répartition), art. 22 (délai d'attente
  de sept jours), art. 30 (jours de travail du mois, coefficient, seuil, plafond du cumul de 1,18 fois le plafond
  mensuel, jours arrondis à l'entier supérieur sous ce plafond).

## Ce qui est une inférence, et ce qui manque

- **Plus une inférence depuis le lot V1n** : la majoration de 11,5 % du FNAL d'un intermittent s'applique à l'assiette
  plafonnée ; au-delà du plafond, c'est le plafond qu'elle majore (`brut_x115_plafonne` = plafond × 1,115) : lettre
  circulaire Acoss 2013-019, annexe 1, R2, et CSS L. 243-1-3, D. 243-0-2 (`../majoration-caisses-conges/LISEZ-MOI.md`).
- **Inférence** : « quatre fois le plafond mentionné à l'article L. 241-3 » se lit comme quatre fois le plafond de la
  période du contrat (R. 242-2, arrêté de 1975), et non quatre fois le plafond mensuel : l'annexe renvoie au plafond de
  L. 241-3, que R. 242-2 réduit ; la fiche Unédic dit « employeur par employeur » pour les intermittents.
- **`plafond.rs` suit l'arrêté à la lettre depuis la vague 1l** (10/10/2026, tranché par Léandre ;
  `prive/journal/archives/2026-10-08-lots/norme/corrections/PASSATION-V1l.md`) : un artiste engagé moins de cinq jours (du début à la fin du
  contrat) a 12 × le plafond horaire par journée de travail datée ; sinon, et pour un technicien, le prorata de
  R. 242-2. **Inférence** : la « période d'engagement continu » est le contrat (ses bornes `debut` et `fin`). Voir
  aussi le BOSS, assiette générale, § 680, 690, 1090 et 1100 (`../boss/`) et le modèle de l'Urssaf
  (`../urssaf-mon-entreprise/`).
- **Hors de l'arrêté de 1975** (artiste engagé cinq jours ou plus, technicien), le plafond est, **pour chaque paie**,
  le PSS mensuel au prorata des **jours calendaires du contrat dans la période de la paie**, mois par mois, les deux
  bornes incluses, quels que soient les jours travaillés : R. 242-2, I, al. 3, et le BOSS, assiette générale,
  § 690-750 (`../boss/boss-assiette-generale-20260801.txt`, l. 987-1025 : la formule du § 700, et le § 740, « ajusté
  en fonction de la période d'emploi à laquelle se rattache la paie »). Le même calcul que celui d'un permanent
  (`plafond_de_la_periode`), sans jour retiré : l'artiste « n'est pas éligible à la réduction du plafond » (§ 1090,
  première phrase), et le moteur ne connaît aucun jour d'absence sans rémunération d'un technicien intermittent. La
  tolérance du § 1090 (« le plafond soit proratisé pour ne tenir compte que des jours ayant donné lieu à
  rémunération ») n'est pas appliquée (Léandre, 24/11/2026 : « pas de tolérance, c'est la loi »).
- **Reste à déposer** : la page Urssaf « artistes du spectacle, assiette plafonnée » (le conteneur reçoit une
  réponse vide) ; le BOSS (refuse le conteneur) ; le règlement général annexé à la convention du 15/11/2024, art. 49
  (permanents), déposé depuis : `../chomage-permanents/` (lot V2e). Le texte de la majoration de 11,5 % est déposé depuis : `../majoration-caisses-conges/`.

## Relevé du 11/10/2026 (séance « documents », D11 : l'assiette chômage d'un temps partiel)

- `unedic-fiche-assiette-des-contributions-20260922.pdf` (+ `.txt`) : la version PDF de la fiche thématique « Assiette
  des contributions » que la page sert (`https://www.unedic.org/la-reglementation/fiches-thematiques/assiette-des-contributions`,
  PDF daté du 22/09/2026, mis en ligne le 05/10/2026), relevée par le conteneur (unedic.org répond). Deux pages : principe
  d'identité d'assiette avec la Sécurité sociale, « l'assiette des contributions ne peut dépasser 4 fois le plafond mensuel
  de la sécurité sociale, soit 16 020 € au 1er janvier 2026 » (l. 25), « Intermittents du spectacle et VRP multicartes : le
  plafond est appliqué employeur par employeur » (l. 82). **Pas un mot sur le temps partiel.**
- Le règlement général annexé à la convention du 15/11/2024 (`../chomage-permanents/…txt`, l. 1778) et l'annexe VIII
  (`unedic-annexe8-convention-20241115.txt`, l. 1204) disent la même chose en droit : les contributions sont assises sur
  les rémunérations « dans la limite d'un plafond fixé à quatre fois le plafond mentionné à l'article L. 241-3 du code de
  la sécurité sociale ». **Il n'existe apparemment pas de circulaire Unédic propre au temps partiel** (recherche sur
  unedic.org le 11/10/2026 : rien sous ce titre ; la liste des circulaires n'est plus servie à l'ancienne adresse). Lecture :
  comme l'ANI Agirc-Arrco (`../agirc-arrco/`), l'Unédic renvoie au plafond de L. 241-3 *tel qu'appliqué* ; si l'employeur
  proratise le plafond d'un temps partiel (fiche net-entreprises 3369, règle par défaut), le plafond de 4 fois suit ;
  **inférence depuis le renvoi**, qu'aucun texte Unédic ne contredit. En pratique, pour un temps partiel sous 4 plafonds,
  la question ne change aucun montant.

## Dans le dépôt public (15/10/2026)

Ce dossier est dans le dépôt public de PuppetPaie. Les originaux suivants, d'un organisme privé, n'y sont pas : seule leur transcription y est (`pdftotext -layout` pour un PDF, une feuille de calcul en CSV, feuille par feuille, le texte d'une page HTML), et c'est elle que citent les renvois. Les condensats donnés plus haut sont ceux des originaux, gardés dans le dépôt privé (`reference-privee/sources/plafond-intermittents/`).

- `unedic-circulaire-2025-05-contributions-20250501.pdf` : transcription `unedic-circulaire-2025-05-contributions-20250501.txt`
- `unedic-fiche-assiette-des-contributions-20260922.pdf` : transcription `unedic-fiche-assiette-des-contributions-20260922.txt`
- `unedic-fiche-assiette-des-contributions-20261010.html` : transcription `unedic-fiche-assiette-des-contributions-20261010.txt`

## Le « i » de la rubrique `enseignement` (02/12/2026, lot « i »)

Annexes VIII et X, art. 3, § 1er : « Les heures d'enseignement dispensées par les ouvriers et techniciens » (annexe VIII)
et « par les artistes » (annexe X) « en exécution d'un contrat de travail », conclu avec un établissement d'enseignement
ou de formation. **Où le moteur s'en sert** : le `fondement` de la rubrique `enseignement` dans
`logiciel/donnees/rubriques-base.json`, que la route `etat` rend sous le « i » de sa ligne.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `unedic-annexe10-convention-20241115.pdf` : `3ccb4eae9860a4717f594a5b2b83c16233f62aa2eab5f47da5f090ef566b4ef5`
- `unedic-annexe10-convention-20241115.txt` : `afb816ca05c9bbdb2923efc99543829d27881d67f714e2fe6b8ca1605a52c49b`
- `unedic-annexe8-convention-20241115.pdf` : `ede7168a195123915b449fb4c30eaa4561cf974a56c24c920cf2256791866f5c`
- `unedic-annexe8-convention-20241115.txt` : `968a1f85171421cda0bbc76342aaaf72de4e4e4451d9a5bb87127875205eccd0`
- `unedic-circulaire-2025-05-contributions-20250501.txt` : `235885f15f12db9067f5723998e27a981afb7b78a0b2cdb7157e212a047c0c52`
- `unedic-fiche-assiette-des-contributions-20260922.txt` : `b837a3f3b55537d588bede6653b80e5140f90025c90fb43daad67262d48f76fc`
- `unedic-fiche-assiette-des-contributions-20261010.txt` : `8d3f1c70feaee2373e7c74715b724361b28a209134ecf524dcbbd8a4b3c7d960`
