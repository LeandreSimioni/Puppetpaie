# Code du travail : le relevé LEGI

Les `articles-AAAAMMJJ.md`, `releve.json` et `xml/` de ce dossier sont **écrits par `atelier/outils/relever_les_codes.py`**
(`moissonner`, puis `rapport`) depuis la base LEGI de la DILA ; ils ne se retouchent pas à la main. Les articles voulus sont la
liste `TEXTES["travail"]["voulus"]` de l'outil ; le dernier relevé est le plus récent des `articles-*.md`. Ce fichier dit, par
sujet, ce qu'on en lit et où le moteur s'en sert.

## La fin d'un CDD : à son terme, ou avant (relevé du 13/10/2026, lot U5)

`articles-20261013.md`, section « La fin d'un CDD : a son terme, ou avant » (XML : `xml/L1243-1.xml`, `xml/L1243-2.xml`,
`xml/L1243-5.xml`), et, dans la section « Le preavis et l'indemnite de licenciement », L1234-1 (`xml/L1234-1.xml`).

- **L1234-1** (`LEGIARTI000006901112`, depuis le 01/05/2008) : « **Lorsque le licenciement n'est pas motivé par une faute
  grave**, le salarié a droit : 1° S'il justifie chez le même employeur d'une ancienneté de services continus inférieure à six
  mois, à un préavis dont la durée est déterminée par la loi, la convention ou l'accord collectif de travail ou, à défaut, par
  les usages […] ; 2° […] entre six mois et moins de deux ans, à un préavis d'un mois ; 3° […] d'au moins deux ans, à un préavis
  de deux mois. » C'est le préavis du **licenciement**, par la première phrase de l'article elle-même ;
  les mises et départs à la retraite y renvoient (L1237-6 et L1237-10, `articles-20261013.md` l. 325 et 345).
- **L1243-5** (`LEGIARTI000029946316`, depuis le 22/12/2014) : « Le contrat de travail à durée déterminée **cesse de plein droit
  à l'échéance du terme**. Lorsqu'il est conclu en application du 6° de l'article L. 1242-2, il prend fin avec la réalisation de
  l'objet pour lequel il a été conclu après un délai de prévenance au moins égal à deux mois. » Le texte ne donne **aucun
  préavis** à un CDD qui arrive à son terme ; le délai de prévenance de deux mois est celui du CDD **à objet défini**
  (L1242-2, 6°), que le moteur ne porte pas.
- **L1243-1** (`LEGIARTI000029946319`) : sauf accord des parties, le CDD ne peut être rompu avant l'échéance du terme qu'en cas
  de faute grave, de force majeure ou d'inaptitude ; **L1243-2** (`LEGIARTI000031087476`) : le salarié qui justifie d'un CDI
  peut le rompre avant le terme, avec un préavis d'« un jour par semaine », deux semaines au plus. Ce préavis-là est celui d'une
  **rupture anticipée à l'initiative du salarié** (motif de rupture 037 de la DSN, `bloc-S21.G00.62.txt` l. 265 ; le 036 est celui de l'employeur) ; le moteur ne le calcule pas.

**Où le moteur s'en sert** : `logiciel/donnees/permanents-base.json`, `preavis.motifs_sans_preavis["031"]` (fin de CDD arrivé à
son terme : aucun préavis, cite L1243-5) ; `atelier/sources/droit/src/permanents.rs` (`preavis_mois`, `raison_sans_preavis`) ;
la phrase de `routes/src/imprevus.rs` (`ce_qui_manque`) et `engagement/src/solde.rs` (`duree_du_preavis` : un préavis
déclaré non effectué sur un motif sans préavis). Le bloc S21.G00.63 d'un signalement de fin de CDD se
déclare avec le type « 90 - pas de clause de préavis applicable » (norme DSN, `atelier/reference/norme-dsn/texte/bloc-S21.G00.63.txt`).
Test : `droit/tests/droit/permanents.rs` (`preavis_mois`, contre `droit/tests/donnees/permanents/preavis_mois.json`).

**Inférence** : la lecture de « motif de rupture 031 » comme « CDD arrivé à son terme » est celle de la norme DSN
(`bloc-S21.G00.62.txt`, « 031 - fin de contrat à durée déterminée ou fin d'accueil occasionnel »).

## La rupture d'un CDD avant son terme, motif par motif (relevé du 13/10/2026, lot U7)

Ajoutés à `TEXTES["travail"]["voulus"]` (`fin_de_cdd`) et relevés par `moissonner` (0 livraison nouvelle sur 458, « manquants :
aucun »), puis `rapport travail` : **L1243-3**, **L1243-4**, **L1226-4-2**, **L1226-4-3**, **L1226-20** (`articles-20261013.md`,
même section ; `xml/`).

- **L1243-3** (`LEGIARTI000006901214`) : la rupture à l'initiative du salarié « en dehors des cas prévus aux articles L. 1243-1 et
  L. 1243-2 ouvre droit pour l'employeur à des dommages et intérêts ».
- **L1243-4** (`LEGIARTI000024026880`) : la rupture à l'initiative de l'employeur « en dehors des cas de faute grave, de force
  majeure ou d'inaptitude » ouvre au salarié des dommages et intérêts « d'un montant au moins égal aux rémunérations qu'il aurait
  perçues jusqu'au terme du contrat » ; al. 2 : la force majeure d'un sinistre donne « une indemnité compensatrice dont le montant
  est égal aux rémunérations qu'il aurait perçues jusqu'au terme du contrat ».
- **L1226-4-2**, **L1226-4-3**, **L1226-20** : l'inaptitude d'un salarié en CDD ; la rupture « ouvre droit [...] à une indemnité »
  (au moins celle de L1234-9, le double pour une inaptitude d'origine professionnelle), versée comme l'indemnité de précarité.

**Ce qu'ils tranchent, par motif de la nature 02** (`contrats-base.json`, CCH-11) : aucun de ces articles ne donne de préavis,
sauf L1243-2. 036 (employeur), 084 (accord, « Sauf accord des parties », L1243-1), 095 et 096 (faute grave ou lourde, L1243-1),
083 (force majeure, L1243-1 et L1243-4), 033 (inaptitude, L1243-1 et L1226-4-3) : **aucun préavis** ; ce qu'ils ouvrent est une
indemnité ou des dommages et intérêts, que le moteur ne calcule pas. 037 (salarié) : **le préavis de L1243-2** s'il justifie d'un
CDI, un jour par semaine de la durée totale du contrat, deux semaines au plus, sauf accord ; le moteur ne sait ni le CDI ni le
terme d'origine (un CDD rompu porte sa date de rupture en `fin`) : il dit la règle et demande la durée.

**Où le moteur s'en sert** : `permanents-base.json`, `preavis.rupture_anticipee_cdd` (`motifs_sans_preavis`, `motifs_a_dire`),
lue pour un contrat à durée déterminée seulement (083 finit aussi un CDI) ; `droit/src/permanents.rs` (`preavis_mois`,
`regle_du_preavis`, `raison_sans_preavis`, qui prennent `cdd`) ; `engagement/src/solde.rs` (`duree_du_preavis` : ni la loi du
licenciement ni la convention pour 037) ; `routes/src/imprevus.rs` (`ce_qui_manque`). Aucun test propre à la rupture d'un CDD
avant son terme.

**Lectures, écrites comme telles** : « aucun préavis » est l'absence de texte qui en donne un, L1234-1 ne visant que le
licenciement ; pour 084, la date de fin est celle que l'accord fixe. **Question ouverte**, close par le lot P1 (section « Le préavis
non effectué, motif par motif ») : le solde de tout compte payait un préavis non effectué au titre de L1234-5 (licenciement) pour
un 037 dont le préavis était saisi à la main ; aucun texte ne la donne côté CDD, il ne la paie plus.

## L1234-5, l'indemnité compensatrice de préavis : ce que le texte place où (lot T1, 13/10/2026)

**L1234-5 était déjà relevé** (`TEXTES["travail"]["voulus"]["rupture"]`, `articles-20261013.md` l. 250-254, `xml/L1234-5.xml`,
`LEGIARTI000006901118`, en vigueur depuis le 01/05/2008) ; l'entrepôt `../legi-entrepot/` est à jour au 13/10/2026 (dernière livraison
appliquée `20261012-212534`, la dernière du serveur le même jour) : `moissonner` n'a rien à ajouter, `rapport` ne ferait que
redoubler `articles-20261013.md`. Ce qui manquait n'était pas l'article, c'était sa place dans le code, que le XML donne
(`<CONTEXTE>`, `<TITRE_TM>`) : **Livre II, Titre III « Rupture du contrat de travail à durée indéterminée », Chapitre IV
« Conséquences du licenciement », Section 1 « Préavis et indemnité de licenciement », sous-section 1 « Préavis et indemnité
compensatrice de préavis ».**

- Le texte : « Lorsque le salarié n'exécute pas le préavis, il a droit, sauf s'il a commis une faute grave, à une indemnité
  compensatrice. L'inexécution du préavis, **notamment en cas de dispense par l'employeur**, n'entraîne aucune diminution des
  salaires et avantages que le salarié aurait perçus s'il avait accompli son travail jusqu'à l'expiration du préavis, indemnité de
  congés payés comprise. » Il ne nomme ni l'auteur de la rupture ni la nature du contrat ; il se lit dans son chapitre, celui du
  **licenciement d'un CDI**.
- **Un CDD n'y figure pas** : sa rupture avant terme est au Titre IV (L1243-1 à L1243-4, `xml/L1243-*.xml`), qui ne donne qu'un
  préavis (L1243-2, du salarié) et, à l'employeur fautif, des dommages et intérêts (L1243-4), jamais une « indemnité compensatrice
  de préavis ».
- **Pour un 037** (rupture anticipée du CDD à l'initiative du salarié, `bloc-S21.G00.62`), aucun texte déposé n'ouvre à l'employeur
  ni au salarié une indemnité de préavis : L1243-2 donne le préavis du salarié, L1243-3 des dommages et intérêts à l'employeur s'il
  le viole. **Lecture, écrite comme telle** : L1234-5 est un droit du salarié licencié (ou dispensé de préavis par l'employeur) ;
  l'appliquer à un 037 serait lui faire dire ce que son chapitre ne dit pas. Ce que le droit jurisprudentiel dit d'un salarié
  démissionnaire dispensé par l'employeur n'est **pas** un texte du dépôt (non lu, donc non écrit). Le démissionnaire d'un CDI
  relève de L1237-1 (« l'existence et la durée du préavis sont fixées par la loi, ou par convention ou accord collectif »,
  `LEGIARTI000006901174`, dans l'entrepôt, non relevé : aucun point du moteur ne le lit aujourd'hui).
- **Où le moteur s'en sert** : `atelier/sources/engagement/src/solde.rs` (`solde_de_tout_compte`, le préavis non effectué : la rubrique
  `indemnite_preavis`, mois × salaire, et l'avertissement « congés payés comprise »). Il s'appliquait à tout motif ; depuis le
  lot P1, motif par motif (section « Le préavis non effectué, motif par motif » ci-dessous) : plus rien pour un 037.

## Le préavis non effectué, motif par motif (relevé LEGI du 13/10/2026, lot P1)

Ajoutés à `TEXTES["travail"]["voulus"]` (`preavis_non_effectue`) et relevés par `moissonner` (0 livraison nouvelle sur 458,
« manquants : aucun », « périmés : aucun »), puis `rapport travail` : **L1237-1**, **L1237-2**, **L1226-4**, **L1226-12**,
**L1226-14**, **L1234-12**, **L1234-13**, **L1221-25**, **L1221-26** (`articles-20261013.md`, section « Le preavis non effectue :
ce que chaque fin de contrat en fait » ; `xml/`). Trouvés en cherchant dans l'entrepôt tous les articles du code du travail en
vigueur qui citent « L. 1234-5 » (L1226-14, L1226-4, L1234-13, et hors sujet L3253-3, L8252-2, L8254-2) ou le mot « préavis ».

Ce que chaque motif connu du moteur (`contrats-base.json`, natures `cdi` et `cdd`) fait d'un préavis non exécuté :

| motif | ce que dit le texte | le moteur |
|---|---|---|
| 020, 014 (licenciement) | **L1234-5** (chapitre « Conséquences du licenciement ») : « il a droit, sauf s'il a commis une faute grave, à une indemnité compensatrice » | paie `indemnite_preavis` (DSN 52 : 023) |
| 087, 088 (faute grave, lourde) | L1234-1 (« Lorsque le licenciement n'est pas motivé par une faute grave ») et L1234-5 (« sauf s'il a commis une faute grave ») | aucun préavis, rien à payer |
| 091 (inaptitude non professionnelle) | **L1226-4**, al. 3 : « Par dérogation à l'article L. 1234-5, l'inexécution du préavis ne donne pas lieu au versement d'une indemnité compensatrice » | **rien** (lot P1 ; payait avant) |
| 092 (inaptitude professionnelle) | **L1226-14**, al. 1 : « une indemnité compensatrice d'un montant égal à celui de l'indemnité compensatrice de préavis prévue à l'article L. 1234-5 » (cas du 2e al. de **L1226-12** ; pas due si refus abusif du reclassement, al. 2) | paie le même montant, sur sa rubrique `indemnite_preavis_inaptitude`, déclarée en « 032 » (lot P2 ; c'était 023) |
| 059 (démission) | **L1237-1** : « l'existence et la durée du préavis sont fixées par la loi, ou par convention ou accord collectif » ; **L1237-2** : dommages et intérêts à l'employeur si la rupture est abusive. Aucune indemnité au salarié | **rien** (lot P1) |
| 039 (départ à la retraite) | L1237-10 : le salarié « respecte un préavis » dont la durée suit L1234-1 ; aucun renvoi à L1234-5 | **rien** (lot P1 ; lecture : la même que pour la démission) |
| 037 (CDD rompu par le salarié) | L1243-2 (son préavis), L1243-3 (dommages et intérêts à l'employeur) ; rien au Titre IV ne donne d'indemnité compensatrice | **rien** (lot P1) |
| 036, 084, 095, 096, 083, 033 (CDD) ; 031 ; 043 | aucun préavis (sections ci-dessus) | rien à payer |
| 034 (fin d'essai, employeur) | **L1221-25** : un délai de prévenance (24 h, 48 h, deux semaines, un mois selon la présence) ; s'il n'est pas respecté, « une indemnité compensatrice [...] égale au montant des salaires et avantages que le salarié aurait perçus s'il avait accompli son travail jusqu'à l'expiration du délai de prévenance » | la calcule depuis le lot P2 (`preavis.delai_de_prevenance`) : ligne `indemnite_delai_prevenance`, DSN 52 « 017 » ; décompte : une lecture (ci-dessous) |
| 035 (fin d'essai, salarié) | **L1221-26** : un délai de prévenance que le salarié respecte ; aucune indemnité | rien à payer (prouvé par un test, lot P2) |
| 083 (CDI, force majeure) | **L1234-12** : la cessation de l'entreprise pour force majeure « libère l'employeur de l'obligation de respecter le préavis » ; **L1234-13** : un sinistre ouvre une indemnité « d'un montant égal » à L1234-5 + L1234-9 (DSN 52 : 018) | ne sait pas lequel : paie comme avant, et le dit (à trancher) |
| 038 (mise à la retraite) | L1237-6 : le préavis de L1234-1 ; aucun renvoi à L1234-5 | **à trancher** : paie comme avant, et le dit |
| 058 (prise d'acte), 065 (décès de l'employeur) | aucun article du code relevé | **à trancher** : paie comme avant, et le dit |

**L'indemnité spéciale de licenciement (092, inaptitude professionnelle)** : **L1226-14**, al. 1, « une indemnité spéciale de
licenciement qui, sauf dispositions conventionnelles plus favorables, est égale au double de l'indemnité prévue par
l'article L. 1234-9 », et **L1226-16** (`xml/L1226-16.xml`, domaine `indemnite_speciale` de `textes releve-codes`) :
« calculées sur la base du salaire moyen qui aurait été perçu par l'intéressé au cours des trois derniers mois s'il avait
continué à travailler au poste qu'il occupait avant la suspension ». Le moteur (`engagement::solde::indemnite_de_licenciement`)
compte le double de L1234-9 sur ce salaire, la case « Salaire reconstitué » de la fin du contrat ; vide, il prend le salaire
mensuel du contrat (`salaire_reconstitue_propose` ; choix de l'éditeur, Léandre, 21/12/2026 : « Proposé, puis validé »). La
rubrique `indemnite_speciale_licenciement` se déclare en « 009 ». L'indemnité compensatrice de préavis du 092 (032) se compte sur le même
salaire, L1226-16 nommant les deux indemnités de L1226-14. Elle est due sans condition d'ancienneté : L1226-14
ne renvoie à L1234-9 que pour le montant (Cass. soc. 10/11/1988 n° 86-41.100, 25/05/1994 n° 91-40.442,
`../cassation-indemnite-speciale/`).

**Lectures, écrites comme telles** : L1234-5 se lit dans son chapitre (le licenciement d'un CDI) ; un article qui renvoie à L1234-1
pour la **durée** (L1237-6, L1237-10) ne renvoie pas pour autant à L1234-5. Pour la démission, le départ à la retraite et le 037,
c'est le salarié qui doit le préavis : aucun texte ne lui paie celui qu'il n'exécute pas. Ce que la jurisprudence dit d'un
salarié démissionnaire **dispensé par l'employeur** n'est pas un texte du dépôt (non lu, non écrit) ; s'il y a lieu de payer, la
ligne se saisit à la main. Pour 038, 058, 065 et 083, aucun texte déposé ne tranche dans un sens ni dans l'autre : le moteur ne
change pas ce qu'il faisait, et son avertissement le dit.

**Où le moteur s'en sert** : `logiciel/donnees/permanents-base.json`, `preavis.indemnite_compensatrice` (`motifs_sans_indemnite`,
`motifs_par_un_autre_article`, `motifs_a_trancher`) et `preavis.motifs_sans_preavis["034"]`, `["035"]` ;
`atelier/sources/droit/src/permanents.rs` (`indemnite_de_preavis`, `IndemniteDePreavis`, et `rubrique_de_l_indemnite_de_preavis` : la rubrique, donc le
code du bloc 52, selon le motif, `preavis.indemnite_compensatrice.rubrique_par_motif`) ; `engagement/src/solde.rs`
(`solde_de_tout_compte`, « le préavis non effectué »). Tests : `moteur/tests/dsn/preavis.rs`
(`le_code_032_n_accompagne_qu_une_inaptitude`) ; `droit/tests/droit/permanents.rs`
(`chaque_indemnite_a_le_code_et_le_regime_de_sa_rubrique`).

### Le délai de prévenance d'une fin d'essai (lot P2, 13/10/2026)

**L1221-25** (déjà relevé, `articles-20261013.md`) : le délai (24 h sous huit jours de présence, 48 h de huit jours à un mois,
deux semaines après un mois, un mois après trois mois), « La période d'essai, renouvellement inclus, ne peut être prolongée du
fait de la durée du délai de prévenance », et l'indemnité compensatrice, « sauf s'il a commis une faute grave », « égale au
montant des salaires et avantages que le salarié aurait perçus s'il avait accompli son travail jusqu'à l'expiration du délai de
prévenance, indemnité compensatrice de congés payés comprise ». Pour un CDD : seulement s'il stipule « une période d'essai d'au
moins une semaine ». Le bloc 52 la nomme : « 017 - Dommages et intérêts dus à la non remise du contrat ou dus à un CDD ou à une
rupture de période d'essai (délai de prévenance) » (`../../norme-dsn/texte/bloc-S21.G00.52.txt`, p. 253).

**Lectures, écrites comme telles** (aucun texte déposé ne dit le décompte) : la présence va du premier jour du contrat au jour
de la notification, compris ; « un mois », « trois mois » se mesurent comme l'ancienneté du moteur, « après » voulant dire
au-delà ; le délai court du lendemain de la notification en jours entiers (24 h : un jour ; 48 h : deux ; deux semaines :
quatorze ; un mois : jusqu'au même quantième du mois suivant) ; la part du délai après la fin du contrat se paie au salaire
mensuel, chaque jour au prorata de son mois. Les « avantages » et les congés payés de ces jours ne sont pas ajoutés (le moteur
le dit). À confirmer par l'orchestrateur ou Léandre : une circulaire ou une jurisprudence sur le décompte n'est pas déposée.

**Où le moteur s'en sert** : `logiciel/donnees/permanents-base.json`, `preavis.delai_de_prevenance` (`tranches`,
`cdd_essai_minimum_jours`, `motif_rupture`, `rubrique`, `dsn_bloc52`) ; `rubriques-base.json`, `indemnite_delai_prevenance` ;
`droit/src/permanents.rs` (`regle_du_delai_de_prevenance`, `delai_de_prevenance`) ; `engagement/src/solde.rs`
(`delai_de_prevenance`). Test : `droit/tests/droit/permanents.rs` (`chaque_indemnite_a_le_code_et_le_regime_de_sa_rubrique`, la
rubrique du délai et son code du bloc 52).

## L'effectif de la formation professionnelle : L6331-1, L6331-1 A, L6331-3 (relevé LEGI du 13/10/2026, lot F1)

Relevés depuis l'entrepôt LEGI (`relever_les_codes.py`, `assujettissement_fiscal`), dans `articles-20261013.md` :
- **L6331-1** : « L'employeur de moins de onze salariés s'acquitte de la contribution à la formation professionnelle […] par
  le versement de 0,55 % » ; **L6331-3** : « L'employeur d'au moins onze salariés […] 1 % » ;
- **L6331-1 A** (`LEGIARTI000038610054`, depuis le 01/01/2020) : « Pour l'application du présent chapitre, l'effectif salarié
  et le franchissement d'un seuil d'effectif salarié sont déterminés selon les modalités prévues à l'article L. 130-1 du code de
  la sécurité sociale » — cinq années civiles consécutives pour franchir le seuil, et « le franchissement à la baisse d'un seuil
  d'effectif sur une année civile a pour effet de faire à nouveau courir » le délai (CSS L130-1, II, dans
  `../code-de-la-securite-sociale/articles-20261013.md`). Le guide Urssaf des contributions de formation du 12/03/2026
  (`../majoration-caisses-conges/urssaf-guide-contributions-formation-apprentissage-20260312.txt`, l. 568-586) le dit de la CFP.

**Où le moteur s'en sert** : `logiciel/donnees/bareme.json` (2025 et 2026), `seuils_effectif.valeurs[formation]`
(`source`, `sous_le_seuil`) ; `contexte::controler_effectif` refuse une surcouche qui porte la formation à une autre valeur que
0,55 % tant que le seuil n'est pas franchi (`EffectifsParAnnee::atteint`). Test : `tests/calcul/seuils_effectif.rs`.

## Le maintien de salaire d'un arrêt, et le congé payé suspendu : L1226-1, D1226-1 à D1226-5, L3142-2 (imprévus, 15/10/2026)

Rien de neuf relevé : les articles sont ceux de `articles-20261015.md` (L1226-1, D1226-1 à D1226-8) et de
`articles-20261010.md` (L3142-2). Ce qui change, c'est où le moteur s'en sert depuis qu'un arrêt de travail ou une suspension
est un **imprévu** saisi une fois sur le salarié (`paie/src/imprevus.rs`) :
- **L1226-1** (« incapacité résultant de maladie ou d'accident », pas pour les « salariés intermittents ») et **D1226-3** (pas de
  carence pour un accident du travail ou une maladie professionnelle, « à l'exclusion des accidents de trajet ») : le champ
  `origine` des motifs 01 (`maladie`), 04 (`trajet`), 05 (`maladie_professionnelle`) et 06 (`accident_du_travail`) de
  `logiciel/donnees/arrets-base.json` (une inférence, écrite comme telle), lu par `droit::maintien::Origine::du_motif` ; seul un
  motif qui la porte ouvre le maintien (`engagement::imprevus::lignes_du_mois`) — plus de case à remplir ;
- **D1226-4** (les jours déjà indemnisés dans les douze mois) : le champ `jours_deja_indemnises` de l'arrêt ;
- **L3142-2** (les congés de L3142-1 « n'entraînent pas de réduction de la rémunération ») : une suspension au motif 637 ne
  retire rien du salaire (`imprevus::lignes_du_mois`).
Tests : `tests/calcul/imprevus.rs`, `tests/routes/routes_imprevus.rs`.

## Le congé de deuil d'un enfant : L3142-1-1, D3142-1-1 (relevé LEGI du 15/10/2026, lot « le deuil »)

`articles-20261015.md`, section « Le conge de deuil d'un enfant » (`xml/L3142-1-1.xml`, `LEGIARTI000041976515`, depuis le
01/07/2020 ; `xml/D3142-1-1.xml`, `LEGIARTI000042411489`, depuis le 10/10/2020) ; domaine `conge_de_deuil` de
`paie/src/releve_codes/textes.rs`.

- **L3142-1-1** : « en cas de décès de son enfant âgé de moins de vingt-cinq ans ou d'une personne âgée de moins de vingt-cinq
  ans à sa charge effective et permanente, le salarié a droit, sur justification, à un congé de deuil de huit jours qui peuvent
  être fractionnés […]. **Le salarié informe l'employeur vingt-quatre heures au moins avant le début de chaque période
  d'absence.** Le congé de deuil peut être pris dans un délai d'un an à compter du décès de l'enfant. » C'est le motif d'arrêt
  « 19 - Deuil d'enfant » de la DSN (S21.G00.60.001) ; ses indemnités journalières sont celles de CSS L. 331-9
  (`../code-de-la-securite-sociale/`).
- **D3142-1-1** : deux périodes au plus, d'au moins une journée chacune.

**Où le moteur s'en sert** : `logiciel/donnees/obligations-base.json`, obligation `attestation_salaire` (ses `textes`, la
`connaissance_presumee` qui rappelle que le salarié prévient vingt-quatre heures avant, `a_avoir`) ; le calcul est dans
`atelier/sources/routes/src/obligations.rs` (`de_l_arret`).

## La déclaration préalable à l'embauche (21/10/2026)

Relevés le 21/10/2026 depuis l'entrepôt LEGI (`paie releve-codes moissonner`, puis `rapport` : `articles-20261021.md`,
section « La declaration prealable a l'embauche ») ; domaine `dpae` de `paie/src/releve_codes/textes.rs`.

- **L1221-10** (`xml/L1221-10.xml`, `LEGIARTI000006900849`) : « L'embauche d'un salarié ne peut intervenir qu'après
  déclaration nominative accomplie par l'employeur auprès des organismes de protection sociale désignés à cet effet. »
- **R1221-1** (`xml/R1221-1.xml`, `LEGIARTI000035492419`) : la DPAE comporte, 3°, la « Date et heure d'embauche ».
- **R1221-3** (`xml/R1221-3.xml`, `LEGIARTI000039809055`, relevé le 30/10/2026) : elle « est adressée par l'employeur [...]
  à l'organisme de recouvrement des cotisations du régime général de sécurité sociale dans le ressort territorial duquel
  est situé l'établissement devant employer le salarié ». **Où le moteur s'en sert** : `declarations/src/dpae.rs`
  (`urssaf_d_un_etablissement`) : la DPAE d'un salarié d'un autre établissement que le siège porte en C_URSSAF l'Urssaf du
  département de cet établissement (`logiciel/donnees/urssaf-dpae-base.json`, `par_departement`) ; celle du siège, le code
  de la fiche entreprise.
- **R1221-4** (`xml/R1221-4.xml`, `LEGIARTI000024214323`) : elle « est adressée au plus
  tôt dans les huit jours précédant la date prévisible de l'embauche ».

Ce qu'on en tire quand la date de début d'un contrat déjà déclaré change (inférence, écrite comme telle dans le code) :
avancée, l'embauche a eu lieu avant la date que la DPAE déclarait, la déclaration ne l'a pas précédée (L1221-10) — une DPAE à
la date vraie est à déposer ; reculée, la DPAE déposée a précédé l'embauche et portait sa date prévisible (R1221-4) — rien à
refaire. Le guide de l'API DPAE de l'Urssaf (`../../norme-dpae/5491-API-DPAE-Fonctionnement.pdf`, p. 3 et 9) : pas
d'annule-et-remplace en DPAE ; un doublon est rejeté (code 98).

**Où le moteur s'en sert** : `atelier/sources/routes/src/etapes.rs` (`embauches_a_declarer`, l'étape DPAE de
`bilan_du_mois`).

## L'entrepreneur de spectacles vivants et sa licence (relevé du 23/10/2026, #236)

Ajoutés à `TEXTES` (`licence_spectacles`, `paie/src/releve_codes/textes.rs`) et relevés par `paie releve-codes moissonner`
(2 livraisons nouvelles sur 472, « manquants : aucun ») puis `rapport travail` : **L7122-1** à **L7122-6**, **L7122-22**,
**L7122-23** (`articles-20261023.md`, section « L'entrepreneur de spectacles vivants et sa declaration » ; `xml/`).

- **L7122-2** : « Est entrepreneur de spectacles vivants toute personne qui exerce une activité d'exploitation de lieux de
  spectacles, de production ou de diffusion de spectacles [...] quel que soit le mode de gestion, public ou privé, à but
  lucratif ou non ».
- **L7122-3** : il exerce « sous réserve de [...] déclarer son activité » ; la déclaration « donne lieu à la délivrance d'un
  récépissé de déclaration d'entrepreneur de spectacles vivants, valant licence ».
- **L7122-22** et **L7122-23** : celui qui n'a pas pour activité principale l'exploitation de lieux, la production ou la
  diffusion de spectacles déclare ses artistes et techniciens auprès d'un organisme habilité (le guichet unique), pas en DSN.

La norme DSN (S21.G00.40.049, `../../norme-dsn/texte-2027/bloc-S21.G00.40.txt` l. 1418-1426) y renvoie (« L.7122-3 et
suivants ») et demande, à défaut de licence, la référence du récépissé.

**Où le moteur s'en sert** : `demarrage::licence_exigee` (qui doit la licence : la convention dont c'est le champ, 3090 et
1285, `exige_si` du champ `licence_spectacle` de `logiciel/donnees/champs-base.json` ; en 1790 et 3252, dès qu'un spectacle
est configuré, ou, dans la DSN, pour un contrat de spectacle), lu par « Pour démarrer » et par `dsn::licence_du_contrat`.
Tests : `tests/routes/demarrage.rs` (`aucun_manque_ne_pointe_vers_un_champ_masque_pour_aucune_convention`) et
`tests/dsn/licence.rs`.

**Inférence** : qu'un spectacle configuré (ou un contrat de spectacle, CDDU portant un objet spectacle) fasse de la
compagnie un entrepreneur de spectacles qui déclare en DSN : par L7122-1 (« s'assurent la présence physique d'au moins un
artiste du spectacle percevant une rémunération ») et L7122-22/23 (l'organisateur occasionnel ne déclare pas en DSN).

## Les échéances d'un engagement : la remise du contrat (L1242-13), le bulletin (L3243-2), le paiement (L3242-1) (28/10/2026, #257)

L1242-13 ajouté au domaine `precarite` de `paie/src/releve_codes/textes.rs` et relevé le 28/10/2026 (`paie releve-codes
moissonner`, puis `rapport travail` : `articles-20261028.md`, l. 216-218, `xml/L1242-13.xml`). L3243-2 (domaine
`bulletin`) et L3242-1 (domaine `mensualisation`) étaient déjà suivis ; le même relevé les porte (`articles-20261028.md`,
sections « Le bulletin de paie » et « La mensualisation » ; `xml/L3243-2.xml`, `xml/L3242-1.xml`).

- **L1242-13** (`LEGIARTI000006901207`) : « Le contrat de travail est transmis au salarié, au plus tard, dans les deux jours
  ouvrables suivant l'embauche. » Une convention plus exigeante l'avance : la 1285, titre XV (artistes musiciens), « au
  plus tard 15 jours ouvrables précédant l'engagement » (`../chomage-intermittents/kali-1285-organisation-travail-repetitions-representations-20261020.md`,
  l. 763), écrite dans la couche de la convention (`logiciel/donnees/clauses-conventionnelles-base.json`,
  `remise_du_contrat`, avec son inférence sur les métiers).
- **L3243-2** (`LEGIARTI000033024092`) : « Lors du paiement du salaire, l'employeur remet [...] une pièce justificative dite
  bulletin de paie. » Le bulletin accompagne le paiement ; le moteur n'en tire aucune échéance : la case Documents du
  mois n'en a pas, chaque compagnie envoie ses documents quand elle veut (souvent après la DSN, qui fait remonter l'AER).
- **L3242-1** (`LEGIARTI000006902858`) : « Le paiement de la rémunération est effectué une fois par mois » ; « ces
  dispositions ne s'appliquent pas [...] aux salariés intermittents ». Il ne donne donc aucun jour pour un cachet.

**Inférence** (écrite dans `droit/src/echeances.rs`) : un jour ouvrable va du lundi au samedi, moins les fériés chômés de la
compagnie (`conges::jours_ouvrables`, L3141-3) ; « dans les deux jours ouvrables suivant l'embauche » se compte depuis le
lendemain de l'embauche.

**Où le moteur s'en sert** : `atelier/sources/droit/src/echeances.rs` (`remise_du_contrat`), lu par
`routes/src/mois.rs` (`etat_par_engagement`, `echeances` de chaque engagement ; l'échéance de la case Contrats
de `bilan_du_mois`). Test : `droit/tests/droit/clauses.rs`
(`la_remise_du_contrat_suit_l1242_13_et_la_1285_pour_ses_musiciens`).

**R3243-1, R3243-2 et R3243-5 : ce que tout bulletin imprime.** R3243-1 dit les mentions du bulletin (1° le nom et
l'adresse de l'employeur ; 2° son code APE et son Siret ; 3° la convention ; 4° le nom et l'emploi du salarié ; 5° la
période ; 7° le brut ; 8° les cotisations, avec le taux de la part salariale ; 9° l'impôt prélevé ; 10° la somme reçue ;
11° la date du paiement ; 14° le total versé par l'employeur) ; R3243-2 renvoie leurs libellés et leur ordre au modèle de
l'arrêté du 25 février 2016 (`../montant-net-social/legi-arrete-20160225-bulletin/`). **Où le moteur s'en sert** :
`atelier/sources/import/src/bulletin_lu.rs`, le lecteur des bulletins importés : il trouve ces mentions par leurs
libellés (`logiciel/donnees/bulletins-lecture-base.json`, `mentions`), refuse une page où le salarié, la période, le brut
ou la somme reçue ne se trouvent pas, et lit un taux de colonne qui ne dit pas sa part comme celui du salarié, le seul que
le 8°, a, exige (**inférence**). Tests : `moteur/tests/fichiers/bulletin_lu.rs`. Le 5° dit aussi « le nombre d'heures
de travail auxquels se rapporte le salaire » : une ligne en heures l'imprime, un bulletin de salarié au mois peut
l'imprimer en en-tête (« Durée du travail : … h », la mention `duree_du_travail`) ; la comparaison d'une paie importée
d'un permanent y lit ses heures par mois quand aucune DSN ne déclare la quotité du contrat
(`atelier/sources/engagement/src/ecarts.rs`, `salaire_et_heures`). Le 1° dit aussi « le cas échéant, la
désignation de l'établissement dont dépend le salarié », et le 2° le code APE « de l'établissement d'emploi » :
`atelier/sources/documents/src/bulletin.rs` (`blocs_un`) imprime, pour un contrat d'un autre établissement que le siège,
« Établissement : » et le SIRET de cet établissement dans le cadre EMPLOYEUR (`droit::bareme::entreprise_du_salarie`).
Le 14° dit ce total : « la somme de la rémunération mentionnée au 7° et des cotisations et contributions à la charge de
l'employeur mentionnées au a du 8°, déduction faite des exonérations » : la route `droits-des-pieces`
(`atelier/sources/routes/src/accueil/droits_des_pieces.rs`, `CoutDUnePaie`) le lit comme ce que coûte une paie
(`cout_employeur` du bulletin lu), ou, quand le bulletin ne l'imprime pas, le brut et le total des cotisations
patronales qu'il imprime (`total_employeur`), sous « Avancé », « Ce que coûte votre travail à l'employeur ».

## Le « total versé par l'employeur » est une mention obligatoire de tout bulletin (contrôlé le 04/12/2026, ticket 737)

La question : le coût pour l'employeur se lit-il sur tout bulletin déposé sur la page publique des droits ? Les textes,
dans leur version en vigueur au 04/12/2026 :

- **L3243-2** (`LEGIARTI000033024092`, depuis le 01/01/2017 ; `articles-20261203.md` l. 487-489, `xml/L3243-2.xml`) :
  « Lors du paiement du salaire, l'employeur remet [...] une pièce justificative dite bulletin de paie » ; « Les mentions
  devant figurer sur le bulletin ou y être annexées sont déterminées par décret en Conseil d'Etat. »
- **R3243-1** (`LEGIARTI000048841718`, depuis le 01/01/2024 ; `articles-20261203.md` l. 502-527, `xml/R3243-1.xml`) :
  « Le bulletin de paie prévu à l'article L. 3243-2 comporte : » (l. 504) [...] « 14° Le montant total versé par
  l'employeur, c'est-à-dire la somme de la rémunération mentionnée au 7° et des cotisations et contributions à la
  charge de l'employeur mentionnées au a du 8°, déduction faite des exonérations et exemptions des mêmes cotisations et
  contributions mentionnées au 13° » (l. 522). Le 8°, a (l. 514) exige aussi le montant et l'assiette de chaque
  cotisation « à la charge de l'employeur et du salarié avant déduction des exonérations », et le 13° (l. 521) le
  montant total des exonérations.
- **R3243-2** (`LEGIARTI000048841713`, depuis le 01/01/2024 ; l. 529-531) : les informations des « 7°, 8°, 9°, 9° bis,
  10° 13° et 14° » sont « libellées et ordonnées [...] conformément à un modèle défini par arrêté ».
- **L'arrêté du 25 février 2016**, article 1, I (`LEGIARTI000049854119`, depuis le 30/06/2024,
  `../montant-net-social/legi-arrete-20160225-bulletin/LEGIARTI000049854119.xml`) : « Les informations mentionnées à
  l'article R. 3243-1 du code du travail sont présentées selon le modèle suivant » (l. 68), dont la dernière ligne est
  « TOTAL VERSÉ PAR L'EMPLOYEUR » (l. 571).

**La réponse : oui.** Tout bulletin porte le montant total versé par l'employeur (R3243-1, 14°), sous le libellé
« TOTAL VERSÉ PAR L'EMPLOYEUR » (le modèle de l'arrêté) ; ce montant est le brut plus les cotisations et contributions
patronales, exonérations déduites. Le texte ne fait d'exception ni pour un CDDU ni pour un salarié payé au cachet.

**Versions vérifiées le 04/12/2026** : L3243-2, R3243-1 et R3243-2 sont les versions en vigueur de l'entrepôt
`../legi-entrepot/` (à jour du 02/12/2026), et la livraison LEGI du 03/12/2026 n'en touche aucun. L'article 1 de
l'arrêté, lu dans l'archive globale LEGI du 08/11/2026 (`Freemium_legi_global_20261108-140000.tar.gz`,
`TNC_en_vigueur/JORF/TEXT/00/00/32/10/69/JORFTEXT000032106923/`), est octet pour octet celui qui est déposé, et aucune des
livraisons LEGI parues du 08/11 au 03/12/2026 (toutes celles que le serveur sert encore) ne touche ce texte.

**Ce qui reste ouvert** : un bulletin d'avant le modèle de 2016 (ou d'un logiciel qui ne le suit pas) peut ne pas
porter la ligne ; la date d'entrée en vigueur du 14° (le décret de 2016 qui l'a créé) n'est pas déposée ici.

## Le contrat écrit : L1242-12 (CDD), L1221-5-1 et R1221-34 à R1221-40 (tout salarié), L3123-6 (temps partiel) (relevé du 29/10/2026, #285)

Le domaine `information_ecrite` (L1221-5-1, R1221-34, R1221-35, R1221-38, R1221-39, R1221-40) et L3123-6 (domaine
`temps_partiel`) ajoutés à `textes/src/releve/codes/textes.rs`, relevés le 29/10/2026 (`textes releve-codes
moissonner`, une livraison nouvelle, puis `rapport`) : `articles-20261029.md`, l. 203-218 (L1242-12, L1242-13), l. 697
(L3123-6), l. 813-858 (L1221-5-1 à R1221-40) ; XML : `xml/L1242-12.xml`, `xml/L1221-5-1.xml`, `xml/R1221-34.xml`,
`xml/R1221-35.xml`, `xml/R1221-38.xml`, `xml/R1221-39.xml`, `xml/R1221-40.xml`, `xml/L3123-6.xml`. Ce sont les articles qui
transposent la directive (UE) 2019/1152 (loi n° 2023-171 du 9 mars 2023, décret n° 2023-1004 du 30 octobre 2023, que les
notes des articles citent).

- **L1242-12** (`LEGIARTI000006901206`) : le CDD « est établi par écrit et comporte la définition précise de son motif » ;
  1° la personne remplacée (nom et qualification) pour un remplacement (1°, 4° et 5° de L1242-2) ; 2° le terme ; 4° le
  poste ou l'emploi ; 5° la convention collective ; 6° la période d'essai éventuelle ; 7° la rémunération et ses
  composantes ; 8° le nom et l'adresse de la caisse de retraite complémentaire et, le cas échéant, de l'organisme de
  prévoyance.
- **L1221-5-1** (`LEGIARTI000047285930`) : l'employeur remet au salarié des documents écrits contenant les informations
  principales relatives à la relation de travail ; **R1221-34** (`LEGIARTI000048288642`) en donne la liste (1° les parties,
  2° le lieu de travail et l'adresse de l'employeur, 3° l'intitulé du poste et la catégorie, 4° la date d'embauche, 5° le
  terme d'un CDD, 7° la période d'essai, 8° le droit à la formation, 9° les congés payés, 10° la procédure de cessation, 11°
  la rémunération, sa périodicité et ses modalités de paiement, 12° la durée du travail, 13° les conventions, 14° les
  régimes obligatoires et la protection sociale complémentaire) ; **R1221-35** permet de dire les 7° à 12° et 14° par un
  renvoi aux textes ; **R1221-39** la forme (papier ou électronique, date certaine) ; **R1221-40** : ce qui change se dit
  dans un document au plus tard à sa prise d'effet (l'avenant) ; **R1221-38** : un arrêté fixe des modèles (non relevé :
  aucun texte de LEGI suivi ne le porte).
- **L3123-6** (`LEGIARTI000033020080`) : le contrat à temps partiel est écrit et mentionne la qualification, la
  rémunération, la durée hebdomadaire ou mensuelle et sa répartition entre les jours de la semaine ou les semaines du mois.

**Inférence** : le contrat d'usage du spectacle est un CDD (L1242-2, 3°) ; L1242-12 s'y applique comme à tout CDD, et
R1221-34 à tout salarié. Les phrases de renvoi (formation, congés, rupture) citent L6321-1, L3141-3, L1243-1, L1243-2,
L1243-5, L1234-1, L1237-1 et L1237-11. **L6321-1** (`LEGIARTI000052437104`, l. 859 ; `xml/L6321-1.xml`, relevé le 29/10/2026
au domaine `information_ecrite`) : « L'employeur assure l'adaptation des salariés à leur poste de travail » et veille
au maintien de leur capacité à occuper un emploi ; c'est ce que la phrase de renvoi sur la formation cite (R1221-34, 8°).

**Où le moteur s'en sert** : `logiciel/donnees/contrats-base.json`, `contrat_ecrit` de chaque nature (le modèle livré,
celui de l'avenant, les **mentions obligatoires**, chacune par son marqueur et le texte qui l'exige, les phrases de
renvoi) ; `atelier/sources/documents/src/contrat_ecrit.rs` (`marqueurs_au_mois`, `poser_les_mentions`,
`refuser_les_mentions_absentes`, `champs_des_modeles`) ; `documents/src/contrat.rs` (le contrat et l'avenant refusés si
leur modèle tait une mention) ; les modèles `logiciel/donnees/modeles/contrat-cdd.modele`, `contrat-cdi.modele`,
`avenant-permanent.modele`, `contrat-cddu.modele` ; `routes/src/modeles_contrat.rs` (le modèle de la compagnie
vérifié avant d'être posé) ; `routes/src/mois.rs` (`champs_du_contrat_ecrit` : la personne remplacée,
L1242-12 1°, et la répartition d'un temps partiel, L3123-6, que l'engagement appelle). Tests :
`documents/tests/documents/contrat_ecrit.rs`. Ce que L1242-12 dit qu'un CDD écrit (le terme, 2° ; l'emploi occupé, 4° ;
l'intitulé de la convention, 5° ; le montant de la rémunération et ses composantes, 7°) est aussi ce que le lecteur des
contrats déposés y cherche (`atelier/sources/import/src/contrat_lu.rs`, sa table `logiciel/donnees/contrats-lecture-base.json`,
la route `relecture-des-contrats`, ticket #844) ; test : `moteur/tests/routes/relecture_des_contrats.rs`.

## La modification du contrat : L1221-1, L1222-6, et l'avenant d'un contrat signé hors du logiciel (relevé du 02/11/2026, #338)

Le domaine `modification_du_contrat` (L1221-1, L1222-6) ajouté à `textes/src/releve/codes/textes.rs`, relevé le
02/11/2026 (`textes releve-codes moissonner`, aucune livraison nouvelle : les articles étaient dans l'entrepôt ; puis
`rapport`) : `articles-20261102.md`, l. 972-980 ; XML : `xml/L1221-1.xml`, `xml/L1222-6.xml`.

- **L1221-1** (`LEGIARTI000006900839`) : « Le contrat de travail est soumis aux règles du droit commun. » Le droit commun
  (code civil, article 1193 : « Les contrats ne peuvent être modifiés ou révoqués que du consentement mutuel des parties », relevé
  dans `../code-civil/` par `textes releve-codes`, `xml/1193.xml`) : un
  terme du contrat (salaire, durée du travail, emploi) qui change se fait signer
  par le salarié, d'où l'avenant envoyé à la signature.
- **L1222-6** (`LEGIARTI000028724382`) : la modification d'un élément essentiel pour motif économique se propose par lettre
  recommandée, et le salarié a un mois pour refuser. **Le moteur ne le porte pas** : il ne connaît pas le motif d'un
  changement.
- **R1221-40** (plus haut) fonde l'écrit : ce qui change se dit « dans un document indiquant ces modifications », au plus
  tard à sa prise d'effet. Il ne demande pas de citer le texte d'origine : pour un contrat signé hors du logiciel, dont le
  logiciel ne connaît pas le texte, l'avenant dit en clair chaque terme qui change, l'ancienne valeur, la nouvelle et à
  partir de quand.

**Où le moteur s'en sert** : `engagement::signe_ailleurs` (`engagement/src/lib.rs`) ; `engagement::etats::a_refaire`
(l'avenant à faire d'un contrat signé ailleurs) ; `engagement::versions::termes_changes` ;
`documents::avenant::changements_en_clair` ; `documents::contrat::ecrire_avenant` (`avenant.reference`,
`modification.phrase`) ; les modèles `avenant-permanent.modele` et `avenant-cddu.modele` (le paragraphe
`{{modification.phrase}}`) ; `routes/src/contrats.rs` (`avenant-apercu`, `signature-apercu`) ;
`routes/src/gestes/signature.rs` (le dossier du contrat signé, joint à l'envoi de l'avenant).

## La période d'essai et sa durée maximale : L1242-10 (CDD), L1221-19 à L1221-24 (CDI) (relevé du 29/10/2026)

Le domaine `periode_essai` ajouté à `textes/src/releve/codes/textes.rs`, relevé le 29/10/2026 (`moteur-atelier
releve-codes moissonner`, aucune livraison nouvelle : les articles étaient dans l'entrepôt ; puis `rapport`) :
`articles-20261029.md`, l. 869-912 ; XML : `xml/L1242-10.xml`, `xml/L1221-19.xml` à `xml/L1221-24.xml`.

- **L1242-10** (`LEGIARTI000006901204`) : le CDD « peut comporter une période d'essai » ; sauf usages ou stipulations
  conventionnelles prévoyant des durées moindres, elle « ne peut excéder une durée calculée à raison d'un jour par
  semaine, dans la limite de deux semaines lorsque la durée initialement prévue au contrat est au plus égale à six mois
  et d'un mois dans les autres cas » ; sans terme précis, elle se calcule sur la durée minimale du contrat.
- **L1221-19** (`LEGIARTI000019071113`) : la période d'essai d'un CDI a pour durée maximale deux mois (ouvriers et
  employés), trois mois (agents de maîtrise et techniciens), quatre mois (cadres). **L1221-21** : un renouvellement, si un
  accord de branche étendu le prévoit, jusqu'à quatre, six et huit mois. **L1221-22** : ces durées sont impératives, sauf
  des durées plus courtes fixées par un accord collectif postérieur à la loi du 25 juin 2008, ou par le contrat.
  **L1221-23** : la période d'essai et son renouvellement ne se présument pas, ils sont stipulés au contrat. L1221-20 (son
  objet) et L1221-24 (le stage déduit) sont relevés avec eux.
- La convention 3090 (`../kali-3090-titres-vii-x-xi-annexes-20260924.md`, art. 7.4 et 7.5, du 01/03/2020) : en CDI,
  « artistes interprètes : 2 mois de travail effectif », les autres catégories aux durées de la loi ; en CDD, les durées
  de L1242-10 ; « Toute période d'essai exprimée en jours se décompte en jours calendaires ».

**Inférences**, écrites comme telles dans le code : une semaine de contrat commencée compte pour un jour (le plafond le
plus large que la phrase permet) ; « six mois », « un mois », « n mois » se comptent du premier jour du contrat au même
quantième ; la catégorie de L1221-19 se lit dans le classement conventionnel (S21.G00.40.002 : 03 et 04 cadres, 05
profession intermédiaire, 06 employés, 07 ouvriers ; 01 et 02 ne sont dans aucune des trois, rien ne se juge). Le
renouvellement (L1221-21) n'est pas jugé : l'engagement ne porte que la période stipulée au contrat.

**Où le moteur s'en sert** : `atelier/sources/droit/src/essai.rs` (`plafond`, `au_dela`), appelé par
`engagement/src/calcul.rs` (`essai_trop_long`) : un engagement dont la période d'essai dépasse son plafond se calcule, et
sa paie le dit en citant le texte. Test :
`droit/tests/droit/essai.rs`. Et `atelier/sources/declarations/src/dpae.rs` (`enregistrement`, la zone N_JJ_ESSAI) :
la DPAE d'un CDDU porte, en jours, la période d'essai que sa carte stipule (L1242-10 le permet à tout CDD ; texte cité
depuis `articles-20261110.md`), `000` sans essai ; la zone : `../../norme-dpae/LISEZ-MOI.md`.

## La durée maximale du travail et le repos quotidien (relevé du 30/10/2026, séance 8, lot P2)

`articles-20261030.md`, section « La duree maximale du travail et le repos quotidien » (XML : `xml/L3121-18.xml`,
`xml/L3121-19.xml`, `xml/L3121-20.xml`, `xml/L3131-1.xml`, `xml/L3131-2.xml`), relevés par `textes releve-codes moissonner`
depuis l'entrepôt LEGI (domaine `duree_maximale` de `textes/src/releve/codes/textes.rs`).

- **L3121-18** (`LEGIARTI000033020428`, depuis le 10/08/2016) : « La durée quotidienne de travail effectif par salarié ne
  peut excéder dix heures, sauf : 1° En cas de dérogation accordée par l'inspecteur du travail […] ; 2° En cas d'urgence […] ;
  3° Dans les cas prévus à l'article L. 3121-19. »
- **L3121-19** (`LEGIARTI000033020422`) : une convention ou un accord (d'entreprise, d'établissement, à défaut de branche) peut
  prévoir le dépassement de la durée maximale quotidienne « à condition que ce dépassement n'ait pas pour effet de porter
  cette durée à plus de douze heures ».
- **L3121-20** (`LEGIARTI000033020414`) : 48 heures au plus dans une même semaine. **L3131-1** et **L3131-2** : onze heures
  consécutives de repos quotidien, sauf dérogation par convention ou accord.

**La convention 3090** (spectacle vivant privé), lue dans son texte envoyé avec le logiciel (`conventions/2/3090.json` à la racine du dépôt, par
`textes releve-conventions chercher conventions 3090 "durée quotidienne"`) : la durée quotidienne dépend de
l'annexe et de la filière. Par exemple : 10 heures, portées à 12 « dans les cas suivants » pour le personnel technique
(`KALIARTI000028157685`, titre III, III.3, art. 2) ; 10 heures, portées à 12 « selon les nécessités et spécificités des
tournées », dans une amplitude de 15 heures (`KALIARTI000028157839`, titre III, 3.2.6) ; 10 heures pour l'artiste-interprète
(`KALIARTI000028157888`, 3.3.3) ; 8 heures, portées à 12 pour les salariés directement liés au spectacle
(`KALIARTI000028157882`, 2.2.3) ; 12 heures pour la filière salle et restauration (`KALIARTI000028157805`, 7.1.2) ; 8 heures
pour un travailleur de nuit (`KALIARTI000028157401`, titre VIII, 8.14). Aucune ne dépasse les 12 heures de L3121-19.

La semaine civile : **L3121-35** (`articles-20261102.md`, l. 769-771) : « la semaine débute le lundi à 0 heure et se
termine le dimanche à 24 heures », sauf convention ou accord (L3121-32 ; aucune relevée ne le fait pour nos conventions).
La moyenne : **L3121-22** (`LEGIARTI000033020402`, depuis le 10/08/2016), relevé dans le domaine `duree_maximale`
(`articles-20261202.md`, `xml/L3121-22.xml`) : « La durée hebdomadaire de travail calculée sur une période quelconque de
douze semaines consécutives ne peut dépasser quarante-quatre heures, sauf dans les cas prévus aux articles L. 3121-23 à
L. 3121-25. »

Les exceptions, imprimées par Léandre sur Légifrance le 02/12/2026 (`legifrance-code-du-travail-l3121-20-a-26-20261202.pdf`
et sa transcription `.txt`, la sous-section « Durées hebdomadaires maximales », version en vigueur au 02/12/2026), en
attendant que `releve-codes` les relève : **L3121-21**, « En cas de circonstances exceptionnelles […] le dépassement de la
durée maximale définie à l'article L. 3121-20 peut être autorisé par l'autorité administrative […] sans toutefois que ce
dépassement puisse avoir pour effet de porter la durée du travail à plus de soixante heures par semaine » ;
**L3121-23**, une convention ou un accord d'entreprise, d'établissement ou à défaut de branche peut prévoir le
dépassement des 44 heures sur douze semaines, sans porter cette durée « à plus de quarante-six heures » ; **L3121-24**, à
défaut d'accord, le dépassement « est autorisé par l'autorité administrative […] dans la limite d'une durée totale
maximale de quarante-six heures » ; **L3121-25**, au-delà de 46 heures, « à titre exceptionnel » seulement.

**Où le moteur s'en sert** : `atelier/sources/engagement/src/duree.rs`, `au_dela_des_maximums`, appelé pour chaque carte
du mois (`engagement/src/lib.rs`, `charger_donnees`). Les heures comptées sont les heures réelles de chaque jour (les
lignes à l'heure, à la journée, au service, chaque jour avec sa quantité ; jamais le forfait d'un cachet), de toutes les
cartes du salarié : celles du mois saisi, et ses engagements validés des mois voisins. Trois avertissements, jamais un
refus (c'est l'employeur qui en répond) : un jour au-delà de 10 heures (la phrase cite L3121-18 et L3121-19 : une annexe
de sa convention peut la porter à 12 heures), et au-delà de 12 heures une autre phrase, qui ne cite que la dérogation de
l'inspection du travail et l'urgence (L3121-18) ; une semaine civile au-delà de 48 heures, sauf circonstances
exceptionnelles jusqu'à 60 heures (L3121-20, L3121-21) ; douze semaines de suite au-delà de 44 heures en moyenne, qu'un
accord ou l'administration peut porter à 46 heures (L3121-22 à L3121-24). Les phrases sont celles que Léandre a validées
le 02/12/2026. La semaine et les douze semaines se disent une fois, sur la carte qui travaille le
jour où leur cumul passe le seuil. Au-delà de 24 heures sur une seule carte, la saisie se refuse (`plus_d_une_journee` :
une journée n'en a que 24, aucun texte n'est nécessaire). Test : `moteur/tests/routes/duree_du_travail.rs`. L3131-1 (le
repos de 11 heures) n'est pas contrôlé : la saisie ne dit pas les heures de début et de fin d'une journée.

## Les jours fériés chômés d'un permanent : L3133-3, L3133-5 (relevé LEGI du 29/10/2026, séance 8, lot Q2)

Relevés par `textes releve-codes` : `articles-20261029.md`, l. 111-124 ; XML : `xml/L3133-3.xml`, `xml/L3133-5.xml`.

- **L3133-3** (`LEGIARTI000033020893`) : « Le chômage des jours fériés ne peut entraîner aucune perte de salaire pour les
  salariés totalisant au moins trois mois d'ancienneté dans l'entreprise ou l'établissement » ; les saisonniers cumulent
  leurs contrats ; ni les travailleurs à domicile, ni les intermittents, ni les temporaires.
- **L3133-5** (`LEGIARTI000033020881`) : « Le chômage du 1er mai ne peut être une cause de réduction de salaire. »

**Lecture** : a contrario, un férié que l'entreprise chôme n'est pas dû à un permanent qui n'a pas trois mois
d'ancienneté le jour du férié, sauf le 1er mai. Une convention peut faire mieux : celles de la 3090 et de la 1285 sur les
fériés ne sont pas relevées ici (la 3090, titre VII, dit seulement quand ils sont chômés).

**Où le moteur s'en sert** : `droit::conges::feries_non_payes` (les fériés chômés de l'entreprise, `feries::chomes_entre`,
qui tombent un jour travaillé du salarié, avant ses trois mois comptés depuis « Dans la compagnie depuis ») ;
`droit::periodes::part_du_mois` les retire des heures payées du mois, et l'aperçu le dit. Test :
`droit/tests/droit/mois_incomplet.rs`, `un_ferie_chome_ne_se_paie_qu_apres_trois_mois_d_anciennete`.

## Les heures supplémentaires et complémentaires d'un salarié au mois (relevé du 02/11/2026, séance 8, lot LONG7)

Domaine `heures_supplementaires` de `textes/src/releve/codes/textes.rs` : L3121-29 (le décompte par semaine),
L3121-30 (le contingent annuel), L3121-33 (l'accord fixe le taux, au moins 10 %, et le contingent), L3121-34, L3121-35,
L3121-36 (à défaut d'accord : 25 % pour les huit premières heures de la semaine, 50 % au-delà), L3123-22 (le complément
d'heures par avenant, qui n'est pas une heure complémentaire), L3123-29 (à défaut d'accord : 10 % dans le dixième des heures
du contrat, 25 % jusqu'au tiers) ; avec, déjà relevés, L3121-28, L3123-20, L3123-21 et L3123-28. Texte dans
`articles-20261102.md`. **Où le moteur s'en sert** : `logiciel/donnees/permanents-base.json` (`heures_en_plus`), lu par
`atelier/sources/droit/src/heures_en_plus.rs` ; la convention l'emporte quand elle fixe un taux
(`clauses-conventionnelles-base.json` : 1285, VI.9, VI.12 et VI.13 bis ; 3090, 8.6), `kali-1285-titre-vi-duree-du-travail-
20261102.md` et `kali-3090-titre-viii-duree-du-travail-20261102.md`, relevés le même jour par `textes releve-conventions`.
Les heures supplémentaires déjà payées dans l'année par un ancien logiciel, que le contingent annuel compte : la case
`cumuls_reprise.heures_supplementaires` de la fiche du salarié (`droit::fiche::CumulsReprise`, lue par
`engagement::conges::heures_supplementaires_des_mois_anterieurs`). L3121-30 dit le contingent « annuel » sans dire
l'année, que l'accord définit (L3121-33) ; le moteur le compte sur l'année civile, choix de l'éditeur (Léandre, 21/12/2026),
et une compagnie dont un accord fixe une autre année la dit dans Configuration › Employeur, sous « Avancé »
(`debut_annee_heures_supplementaires`, `engagement::variables::mois_de_l_annee_des_heures`).
La circulaire DGT n° 20 du 13/11/2008 (`../circulaire-dgt-2008-20/`, fiche 10) redit les 220 heures à défaut d'accord,
sans dire l'année ; ni la 3090 (art. 8.6 : « par salarié et par an ») ni la 1285 (VI.9.1 : « contingent annuel », le
décompte des heures suivant la période de VI.3) ne la fixent non plus. La circulaire DRT n° 94-4 du 21/04/1994, que des
documents de branche citent pour l'année civile, est « réputée abrogée » (non reprise sur le site des circulaires en 2009,
décret n° 2008-1281) : elle ne fonde rien.

## Ceux que l'effectif ne compte pas : L1111-3 (relevé par Léandre sur Légifrance le 18/11/2026, #489)

`legifrance-code-du-travail-L1111-3-20261118.pdf` : l'article tel que Légifrance l'imprime, « en vigueur au 18/11/2026 »
(`LEGIARTI000031565369`, en vigueur depuis le 01/01/2016, ordonnance n° 2015-1578 ; l'URL de la page n'est pas dans le
PDF) ; sa transcription, `legifrance-code-du-travail-L1111-3-20261118.txt` (`pdftotext -layout`). L'article est aussi
dans l'entrepôt LEGI (`../legi-entrepot/`, même identifiant, depuis le 2016-01-01) et dans la liste des articles voulus
(domaine `effectif_cse` de `textes/src/releve/codes/textes.rs`) : `moissonner` puis `rapport` l'écrivent dans
`articles-*.md` et `xml/L1111-3.xml` ; tant qu'un relevé d'après le 18/11/2026 ne l'y a pas mis, ce PDF est le dépôt.

« Ne sont pas pris en compte dans le calcul des effectifs de l'entreprise : 1° Les apprentis ; 2° Les titulaires d'un
contrat initiative-emploi, pendant la durée d'attribution de l'aide financière mentionnée à l'article L. 5134-72 ; […]
4° Les titulaires d'un contrat d'accompagnement dans l'emploi pendant la durée d'attribution de l'aide financière
mentionnée à l'article L. 5134-30 ; […] 6° Les titulaires d'un contrat de professionnalisation jusqu'au terme prévu par le
contrat lorsque celui-ci est à durée déterminée ou jusqu'à la fin de l'action de professionnalisation lorsque le contrat
est à durée indéterminée. » R. 130-1, III du code de la sécurité sociale y renvoie (1°, 2°, 4° et 6°) pour l'effectif
de L. 130-1 (`../code-de-la-securite-sociale/LISEZ-MOI.md`).

**Ce qu'une pièce en porte** : la DSN déclare le dispositif de politique publique du contrat (S21.G00.40.008,
`atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt`) : 64, 65 et 81, l'apprentissage ; 21, le CUI-CIE ; 41,
« Parcours Emploi Compétences / CUI - CAE » ; 61, la professionnalisation. Le 42 (contrat d'accès à l'emploi des DOM)
n'est pas un contrat que L1111-3 nomme. Une paie reprise d'un ancien logiciel n'en garde rien (l'import ne lit pas
40.008), et la nature d'un contrat repris (CDI, CDD, CDDU) ne le dit pas. **INFÉRENCE** : la DSN ne déclare ni la durée
de l'aide (2°, 4°) ni la fin de l'action de professionnalisation d'un CDI (6°) ; un contrat qui porte le dispositif est
tenu exclu tout entier.

**Où le moteur s'en sert** : `atelier/sources/droit/src/effectif.rs` (`exclu_par_l_1111_3`, appelé par
`ContratDansLEffectif::de`) ; l'Urssaf simulée le lit dans les DSN déposées (`envois/src/organismes_simules.rs`,
`contrats_du_mois`, 40.008 lu par `declarations/src/dsn_lue.rs`, `ContratDeclare::dispositif`) ; l'effectif proposé
d'après les paies reprises (`engagement/src/effectif_repris.rs`) ne peut pas l'appliquer et le dit dans sa phrase
(`SANS_L_1111_3`), puisque la compagnie confirme la valeur.

## La prise en charge de l'abonnement de transport : L3261-1 à L3261-5, R3261-1 à R3261-10 (01/12/2026, #349)

Ajoutés à `TEXTES` (domaine `frais_de_transport`, `textes/src/releve/codes/textes.rs`) et relevés le 02/12/2026
(`textes releve-codes moissonner`, puis `rapport travail`) : `articles-20261202.md`, `xml/L3261-1.xml` à
`xml/L3261-5.xml`, `xml/R3261-1.xml` à `xml/R3261-10.xml`. La rubrique cite L3261-2 (`LEGIARTI000019950566`), R3261-1
(`LEGIARTI000020080272`) et R3261-9 (`LEGIARTI000020080251`) dans ce relevé.

- **L3261-2** : l'employeur prend en charge, « dans une proportion et des conditions déterminées par voie
  réglementaire », le prix des titres d'abonnement du trajet entre la résidence habituelle et le lieu de travail, en
  transports publics ou location publique de vélos.
- **R3261-1** : 50 % du coût des titres pour le salarié ; **R3261-2** : les titres (abonnements à voyages illimités,
  annuels, mensuels, hebdomadaires ou à renouvellement tacite ; cartes à voyages limités des transporteurs nommés ;
  location publique de vélos), pas les billets ; **R3261-3** : tarif de deuxième classe, trajet le plus court.
- **R3261-4** : remboursement « dans les meilleurs délais et, au plus tard, à la fin du mois suivant celui pour lequel
  ils ont été validés » ; un titre annuel, réparti par mois. **R3261-5** : sur remise ou présentation du titre, qui
  identifie le titulaire. **R3261-6, R3261-7** : un accord collectif peut changer la preuve et le remboursement, pas
  allonger le délai ; un mois de prévenance.
- **R3261-8** : refus possible si le salarié touche déjà des indemnités pour ce trajet au moins égales aux 50 %.
- **R3261-9** : un temps partiel d'au moins la moitié de la durée légale (ou conventionnelle si moindre) a la prise en
  charge entière ; en dessous, « à due proportion du nombre d'heures travaillées par rapport à la moitié de la durée
  du travail à temps complet ». **R3261-10** : plusieurs lieux de travail.
- Un contrat court : aucun article ne le nomme. Le BOSS (`../boss/boss-frais-professionnels-20261013.txt`, § 660,
  l. 754-755) : une embauche ou un départ pendant la validité du titre limite la prise en charge « à la période
  couverte par le contrat de travail » ; § 650 : chaque employeur d'un salarié qui en a plusieurs doit la sienne.

**Où le moteur s'en sert** : le `fondement` et la `source` de la rubrique `abonnement_transport`
(`logiciel/donnees/rubriques-base.json`) ; le moteur ne calcule pas les 50 %, la compagnie saisit ce qu'elle rembourse.

## Le forfait mobilités durables : L3261-3-1, L3261-4, R3261-11 à R3261-13-2 (01/12/2026)

R3261-11 à R3261-13-2 ajoutés à `TEXTES` (domaine `frais_de_transport`) et relevés le 02/12/2026 (`moissonner`, puis
`rapport travail`) : `articles-20261202.md`, `xml/R3261-11.xml` à `xml/R3261-13-2.xml`. La rubrique
`forfait_mobilites_durables` cite L3261-3-1 (`LEGIARTI000042913106`) et R3261-13-2 (`LEGIARTI000041863015`) dans ce
relevé.

- **L3261-3-1** (depuis le 01/01/2022) : l'employeur « peut prendre en charge, dans les conditions prévues pour les
  frais de carburant à l'article L. 3261-4, tout ou partie des frais » du trajet entre la résidence habituelle et le
  lieu de travail à vélo (ou à vélo à assistance électrique, ou engin de déplacement personnel motorisé du salarié),
  en covoiturage (conducteur ou passager), en transports publics « à l'exception des frais d'abonnement mentionnés à
  l'article L. 3261-2 », ou par d'autres services de mobilité partagée, « sous la forme d'un “ forfait mobilités
  durables ” ».
- **L3261-4** : montant, modalités et critères par accord d'entreprise ou interentreprises, à défaut de branche ; à
  défaut, décision unilatérale de l'employeur après consultation du CSE s'il existe.
- **R3261-13-1** : les autres services de mobilité partagée, la location ou le libre-service d'engins sans moteur
  thermique, l'autopartage de véhicules à faibles émissions.
- **R3261-13-2** : l'employeur « en fait bénéficier, selon les mêmes modalités, l'ensemble des salariés de l'entreprise
  remplissant les conditions » ; l'allocation forfaitaire « est réputée utilisée conformément à son objet si
  l'employeur recueille auprès du salarié, pour chaque année civile, un justificatif de paiement ou une attestation sur
  l'honneur ». **R3261-11 à R3261-13** : la prise en charge des frais de carburant (L3261-3), à laquelle L3261-3-1
  renvoie ; le logiciel n'en a pas de rubrique.
- La limite de l'exonération n'est pas dans le code du travail : CGI art. 81, 19° ter, b (`../code-general-des-impots/`),
  CSS L. 136-1-1, III, 4°, e (`../code-de-la-securite-sociale/`), BOSS, Frais professionnels, § 1130-1170
  (`../boss/boss-frais-professionnels-20261013.txt`, l. 1289-1342).

**Où le moteur s'en sert** : le `fondement` et la `source` de la rubrique `forfait_mobilites_durables`
(`logiciel/donnees/rubriques-base.json`) ; la limite de l'année, `engagement::forfait_mobilites_au_dela`.

## Le « i » des rubriques : ce que chacune paie (02/12/2026, lot « i »)

Le `fondement` d'une rubrique de `logiciel/donnees/rubriques-base.json` est le passage qui dit ce qu'elle paie ; la route
le rend sous le « i » de sa ligne (`routes::ouverture::DOuVientLaRubrique`). Du relevé `articles-20261110.md` (cité avec
son article de Legifrance) : `heure_supplementaire` et `majoration` (L3121-28), `majoration` (L3123-8), `semaine`
(L3121-35), `mois` et `acompte` (L3242-1), `absence_deuil_enfant` (L3142-1-1), `maintien_salaire` (L1226-1),
`indemnite_compensatrice_conges` (L3141-28), `indemnite_precarite` (L1243-8), `indemnite_preavis` (L1234-5),
`indemnite_preavis_inaptitude` (L1226-14), `indemnite_delai_prevenance` (L1221-25), `indemnite_licenciement` (L1234-9),
`indemnite_rupture_conventionnelle` et sa jumelle imposable (L1237-13), `indemnite_mise_a_la_retraite` (L1237-7),
`indemnite_depart_retraite` (L1237-9). Du relevé `articles-20261202.md`, section « Ce que paie une rubrique » (le
domaine `rubriques` de `textes/src/releve/codes/textes.rs` ; `xml/`), cités de même avec leur article de Legifrance :
`heure` (L3121-1, `LEGIARTI000033020517`), `prime` (L3221-3, `LEGIARTI000006902819`), `absence_maternite` (L1225-17,
`LEGIARTI000018764596`), `absence_paternite` (L1225-35, `LEGIARTI000042685498`), `absence_adoption` (L1225-37,
`LEGIARTI000045205243`), `absence_dispense_grossesse` (L1225-14, `LEGIARTI000006900893` : la suspension du contrat et
sa garantie de rémunération ; L1225-12, `LEGIARTI000006900891`, que L1225-14 suppose, reste relevé),
`absence_conge_naissance` (L1225-46-2, `LEGIARTI000053271696`), `absence_conges_payes` (L3141-1,
`LEGIARTI000033020838`), `abonnement_transport` (L3261-2, R3261-1, R3261-9) et `forfait_mobilites_durables`
(L3261-3-1, R3261-13-2). La `semaine` cite aussi sa définition de la convention collective 3090 (art. 8.5,
`conventions/2/3090.json` à la racine du dépôt), que lit une compagnie de la 3090.

**Où le moteur s'en sert** : le `fondement` de ces rubriques, lu par la route `etat` (le « i ») et vérifié par le test
des sources ; aucun calcul ne le lit.

## Les conseils qui citent le relevé (lu le 02/12/2026)

Les conseils de `logiciel/donnees/conseils.json` dont l'article est relevé le citent dans `articles-20261202.md`, avec son
identifiant : D7121-41, L6331-55, L1221-10, L1221-13, R1221-1, R1221-4, L1242-2, L1242-12, L1242-13, L1243-1, L1243-8,
L3243-2, L3243-4, R3243-1, R3243-5, L7122-3. La route `conseils` les nomme par leur article (`droit::dila::CodeDeLoi`).
Ceux dont l'article n'est pas relevé citent encore `../legi-entrepot/`.

## Le temps partiel et le forfait en jours : L3123-5, L3121-53 à L3121-66 (relevé du 03/12/2026, #421, #327)

Relevés par `textes releve-codes moissonner --reconstruire` dans la base LEGI de la DILA (domaines
`temps_partiel` et `forfait_jours` de `textes/src/releve/codes/textes.rs`) ; XML : `xml/L3123-5.xml`,
`xml/L3121-53.xml` à `xml/L3121-66.xml`, versions dans `xml-versions/`.

- **L3123-5** (`LEGIARTI000033020084`, en vigueur depuis le 10/08/2016) : « la rémunération du salarié à temps partiel est
  proportionnelle à celle du salarié qui, à qualification égale, occupe à temps complet un emploi équivalent » ; « pour la
  détermination des droits liés à l'ancienneté, la durée de celle-ci est décomptée pour le salarié à temps partiel comme
  s'il avait été occupé à temps complet ».
- **L3121-53 à L3121-66** : les conventions de forfait ; L3121-58, qui peut conclure un forfait en jours sur l'année (les
  cadres autonomes, les salariés dont la durée du travail ne peut être prédéterminée), L3121-64, ce que l'accord collectif
  qui l'autorise doit prévoir.

**Où le moteur s'en sert** : L3123-5 fonde le prorata, à la quotité du contrat, du salaire conventionnel sur lequel se
calcule la prime d'ancienneté d'un technicien de la 3090 (annexe I, art. 3.11 ; `engagement/src/conges.rs`, note
`prime_anciennete` de `logiciel/donnees/clauses-conventionnelles-base.json`), et le minimum au mois d'un artiste de la 1285 à
temps partiel (`droit::minima::Convention::au_prix_compare`). Les articles du forfait en jours se
rapportent à la case `forfait_jours` de la fiche (`logiciel/donnees/champs-base.json`) ; aucun calcul ne les lit.

## La convention vaut pour le contrat qui n'en parle pas : L2254-1 (relevé le 26/12/2026, #845)

`code-du-travail-numerique-L2254-1-20261226.html` : la page du ministère du Travail telle que servie
(<https://code.travail.gouv.fr/code-du-travail/l2254-1>, « Mis à jour le : 01/05/2008 », `LEGIARTI000006901778`) ; sa
transcription, `code-du-travail-numerique-L2254-1-20261226.txt` (l'article seul).

**Où le moteur s'en sert** : `logiciel/donnees/minima-conventionnels.json`, `deplacement.quand` des conventions 3090 et
1285 (« même si votre contrat n'en parle pas »), que la route `relecture-des-contrats` dit sous chaque contrat.

## L'activité partielle, et le salaire minimum du mois : L5122-1 à L5122-5, R5122-1 à R5122-19, D5122-13, D5122-15, L3232-1 à L3232-5 (relevé LEGI du 26/12/2026, #1059)

L'indemnité d'une heure chômée (R5122-18, D5122-13 pour l'allocation que l'État rend, L5122-5 et D5122-15 pour le temps partiel et
l'alternance), les heures qu'elle paie (R5122-11, R5122-19), son régime social (L5122-4). Le moteur s'en sert dans `bareme.json`
(`activite_partielle`), `engagement::activite_partielle` et `engagement::imprevus` ; L3232-1, L3232-3 et L3232-5 disent le
salaire minimum du mois sous lequel sa CSG ne fait pas descendre la paie (`calcul::remplacement`). Les fiches des organismes
sont dans `../activite-partielle/`.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `articles-20260919.md` : `27e08f8e4dc71e9627e2223a0b89bbad3d95386d700516398b6c1f1168b3ba70`
- `articles-20260921.md` : `b012dbe94513122c5b001780193ff7868026cc714b29abd034ca6d6e7b37a5d7`
- `articles-20260923.md` : `3e2323c0a813690cb8b42d9e6e00c2b6de69cc965151717704b4e65351a6ca88`
- `articles-20260924.md` : `29afae77617bedd2397ad2e13853db0e7b6ec0e70e96293dfa165a9998f48d64`
- `articles-20261010.md` : `2543854fc3ff783e83e52f5ed045c2333ee8e4324b0cd0091308e405160e2ce7`
- `articles-20261013.md` : `95e4fc5a8798fcfd0485e9c1ea71f6e1542f1459627f0892a1bebc090aa560dc`
- `articles-20261015.md` : `435dd934687913f7b3df90b703eccd94692fd6f1cd3dd353edb61cdf8cbcafdf`
- `articles-20261021.md` : `c9bb44eea5524fe2282fff4444b80e8cc6c5c7cd69b563cd6f9ede96e346da6d`
- `articles-20261023.md` : `a47756476c0823b14c2f8b17e29d2e778249da78c7749d579cb073df912ba088`
- `articles-20261028.md` : `2dec7a1396defd3879876c9d68089f6debb0a0ffca581b40c849d8da6e481cf1`
- `articles-20261029.md` : `5907bec5055aecfe8028163431862ae9db64b1da99490e38dd5543a1b0f476d9`
- `articles-20261030.md` : `0200c8ae01fcf673c220d99a1e49064b1c65d45e9050a3a1067bf04e1aa05828`
- `articles-20261102.md` : `f6c01912b3f4ddb46598cf72eeba29b46779e7901fd8714e95a93caa1369d656`
- `articles-20261103.md` : `c8b8f90709205c049ad1e8185506d087d770172d9ac9639719e86b63c62be066`
- `articles-20261110.md` : `da26ce0e65042c9cccfac66b206ea04a07db366907647054f6aac1f43bc819c9`
- `articles-20261202.md` : `1cccb564ba81f88c081b576c808b978bd47b7c834ab9ca3b227c78c7e479887a`
- `articles-20261203.md` : `b13a6ec3d00c2db4ce4201b97af40d5d0b3403bdbd5865e73f1a544497846643`
- `code-du-travail-numerique-L2254-1-20261226.html` : `71845e51354fa58c1f1a9c3d3b8eed7d8ffc5420d0db5659eb15ae859b7db0d4`
- `code-du-travail-numerique-L2254-1-20261226.txt` : `67ebaa6fdfbc14e7b10432619df01dfda0f409dbd030b024dbec3da51c63a932`
- `legifrance-code-du-travail-L1111-3-20261118.pdf` : `6f877dd1a86df1c3c5aefe77b97ad0509e577321d701c52e32874258db68ad88`
- `legifrance-code-du-travail-L1111-3-20261118.txt` : `781049694678fefbeb8db30c7d356d3bf5fac544344df05bec8934b23128f8b8`
- `legifrance-code-du-travail-l3121-20-a-26-20261202.pdf` : `0c44e9a4518a4f7066abdf3c9f833c2586bb9a5ff875f1d0f875ff7fad050da9`
- `legifrance-code-du-travail-l3121-20-a-26-20261202.txt` : `864a3082dcf8e92febe04c4a3dce7c7da98370b0d710ab457de2e192b0204dda`
- `oeth-articles-20260925.md` : `b7c3fbab2052b29d6bd6f100635d754528af097d9dc3a323b38f89eb29e1b829`
- `permanents-articles-20260918.md` : `9fc9b957ab2332934faa6ce422d93f3d563b874a156378d4a4ef73f72cee60a6`
- `releve.json` : `455e13bd7980f794918064709fdf99d2a17cac0c00673d0982681885f119cba7`
- `xml/D1221-23.xml` : `5ed56c43915ba969ebe234b15ca834a0b71b106b70f16c36fba3e9a5d53658dc`
- `xml/D1221-24.xml` : `405da960d426fe170e51f4d7dc72e025181f749d465fe96c9a0954e387d8d833`
- `xml/D1226-1.xml` : `1e0cf72e52b00f522ccf9c835b46fcaf6fdb994a2ba33e3341ebad13160a2a8f`
- `xml/D1226-2.xml` : `da0eb032b3ed6901c054e829d7ec15f8eb3929a6360eae3e8e86a9a34ee6ae04`
- `xml/D1226-3.xml` : `9dcf983703f1581057e025360d17a2e11d18d3fc38854311cd2f57da00194e50`
- `xml/D1226-4.xml` : `35c6881582247696cfb996978873622c6c9d703e1734be41558771cc1ffab2db`
- `xml/D1226-5.xml` : `e64a41e1744e37e30c0c3f64fcda2088f0e229eed6b1df7505e463db13d7cc51`
- `xml/D1226-6.xml` : `282333ae20ebfd1d24990165221d1fcd87d6e9c517719dc5e681f98607af95f2`
- `xml/D1226-7.xml` : `b8f54be2995f1ba4f9ce74e7da7b3973599031da6766039bcc4ac303b2312b35`
- `xml/D1226-8.xml` : `fd64b8f950fedacb5f2069d8cc242660f67ad0d69657dc234088de30e0d73b7f`
- `xml/D1234-6.xml` : `534b33cb1bde77972c1166d83f572d23c29b6542f0270f4561e4d99f62b2b4f8`
- `xml/D1234-7.xml` : `3ecf2a09e36d12ee06de0c9a4d7eaeac8ce94b93a953778b67323d2d4218e700`
- `xml/D1234-8.xml` : `09a03749cda7fdedea8d639b6900139f7244346ce9009f950f0bde1280f6eee2`
- `xml/D1237-1.xml` : `178a49c316e1f639709c2d001b7ca770b41c5ddf2031013652e109fc46d9148a`
- `xml/D1237-2-1.xml` : `c940e7ccc13f28388837e7bafb6e78cf04d34dd9b498529f1f37b97dbb5889e1`
- `xml/D1237-2.xml` : `83c6e92d6c017aae34cb9d09848675c182542bd025dbc283143a7bec3f85a0e5`
- `xml/D1242-1.xml` : `dc68d9a63b7c7429e35debbf6ba9f9acc933f6e2ddb31776b6557d6e2940ff38`
- `xml/D3142-1-1.xml` : `83055eb00f86533621a35273d8cafbbf1d59cac58941021f2c6d41100c2a6a34`
- `xml/D5122-13.xml` : `0e7309d7b03fdca91750d5aba5f38309de69e5376c03bbbf39d1fdd3e2febb99`
- `xml/D5122-15.xml` : `66f47b647dd9da7eb637049c658348b9f6313f8657a94c955a8d596851ca27ad`
- `xml/D6222-26.xml` : `a9e290d6abf376c3bc3a4ae5fdd8c2fb9dd7544b0e9f943c570c2689ffeb79a0`
- `xml/D6243-5.xml` : `d7481810c46a36601ee230ce68337789ec69d1e6bc91f578bccf266ef1c546b5`
- `xml/D6325-15.xml` : `43f75a7ea455f18eeb35da204c1cf180e7388c11bea619ccfa03bd4bf343ebad`
- `xml/D6325-18.xml` : `6bebce2c8fcd66209e53efbf060afd00cea3db329716117f4eb9a1e78b078e63`
- `xml/D6331-72.xml` : `f8ddebe1e506509232b2a4558dbfdb3a4fa51856bec8f357c8d0b17b93f474ca`
- `xml/D7121-28.xml` : `d5c7303f26f88474e00e9da8d32c5dd4be1af6d6a8a4327b4e30e2114e31f646`
- `xml/D7121-37.xml` : `5d18c9f6e7989a24ea82165ec9bc4e029effc5dcbd6c03cf3f1f85fec4e123ec`
- `xml/D7121-38.xml` : `46abb6eebae7d2e435918c5944c40a6f94cb53d333a5e76bf3096997a6ed9c09`
- `xml/D7121-40.xml` : `daf61bd5cabfd63be8660bd96ce953fbd263ac2e3500abdb3e745c15e614d5f3`
- `xml/D7121-41.xml` : `8e60a383433b5ed708696677f3d877a474b39e398c77b1875d6da38e9e799f1e`
- `xml/L1111-2.xml` : `c3a6c2044053bf45a7f6679614b0256b2a80bd6bf04da28d2b82f10c1baacf96`
- `xml/L1111-3.xml` : `01a0523cfd4938cf3f7cfb2580bf7ad912176ba730cbc7b0a704383a655f6658`
- `xml/L1221-1.xml` : `dce6d47e87b2e615c820eb33413028e543e641bbcc2e4b741f0d1262c03beeca`
- `xml/L1221-10.xml` : `2d324fd131d637b1b69aa01a5e9f5019f8c7f06b1faa882cb1f142112fbee7f3`
- `xml/L1221-11.xml` : `8352e24eba24b256c49cabc78b7cb49762006964ac06a49d00c6584b9648b02f`
- `xml/L1221-13.xml` : `22e751cdc8879e4eb1ceed024b8725b9e903d690f000e9d53b90e86213d3f966`
- `xml/L1221-19.xml` : `f5fa9c106d6c42dcac00da489e69d441d909551c0f643a45613376fa38a3cf99`
- `xml/L1221-20.xml` : `37480db70f2df748719d7d1f895691e0162d1553c9ec64639162fd8ffb71a620`
- `xml/L1221-21.xml` : `df88b654f9e1ad1b03cf87aeaf706ac8ea88694b23bdad9ff95d252ff9d608af`
- `xml/L1221-22.xml` : `a74dea699377fbdcf9be2ad0a7b8f0ab52126d3d8ac94e1afa3e8865225e1ff5`
- `xml/L1221-23.xml` : `e6160ae12d08e659ea81e4b8a6b155f3382a0e9b859c9bdeaa0a3acf4eb9a385`
- `xml/L1221-24.xml` : `b9012c89b78b5edda144c0493108885f368a9e2072123820618ee36bf3a818b7`
- `xml/L1221-25.xml` : `e3fd725ad6a51fc310aff6a0d83f6b29da07ec60e1e0a602b1f5f4ec70e57fef`
- `xml/L1221-26.xml` : `2431c36cf1363d6004daec0ce6b13a3b0fbf951875be891c89a62cc32a3f18ba`
- `xml/L1221-5-1.xml` : `f36faa0aecfe4f31e1cdd051d588e468fc8fc21c9d24803624cb36bd406c2fa7`
- `xml/L1222-6.xml` : `2f9006f495c686ccc9800ce704770031b2bdd31109c2988c0654318bb4ece4b5`
- `xml/L1225-12.xml` : `b8a92de95adf93718899e04b7e6c8550ec73bc6cd84f2259e57d668b6478c9e1`
- `xml/L1225-14.xml` : `8e16858295c8acc41731db47b7de50a661bd848d5a42e743a7d9eb01016977f3`
- `xml/L1225-17.xml` : `3c232e9b2c2f723acd1713694e0615c66d8a300fd30ab83240cfa506a310fad1`
- `xml/L1225-35.xml` : `f7ec5f11809cafa30c43ef502a21e019ab7a0fba0f3735263349d1b6c1654296`
- `xml/L1225-37.xml` : `1f8114522f3866d15d92baae8769cc59f295be079364acd51bf31d155cedc23b`
- `xml/L1225-46-2.xml` : `bb52c4ebb86651e136627ab960ef55e1b953cb41776e1906beba8eb0c7e85b54`
- `xml/L1225-47.xml` : `dd9510b6f102be2bdbff9de425f4b97fcf7724b3bca35d65d045446e5f0e4ba3`
- `xml/L1225-48.xml` : `18763d70a2416f40e2beb79eb26801a6d19d7b1ac181631afe52f94855c1b6cc`
- `xml/L1225-49.xml` : `68132ab105b2ac6d2e93a2de221afea8a7f55d0a092038425b5a024b1f057ed6`
- `xml/L1225-50.xml` : `539071c295e061f329f0af28c65ff05ef88846cb9a64a7af3a4303e161a9ef6d`
- `xml/L1225-51.xml` : `8ed581f0aba5ffe59cfb10a41996c03ba3e159c069f6418c88305310f27226df`
- `xml/L1225-52.xml` : `b87cc631c03822d20150c0fbab0592f8843c681fc72966f67bfd496eeacdbddc`
- `xml/L1225-53.xml` : `034015fe39bb30d43400b3abf04c6ada8e57a88472b399361ed15291e98d6f2e`
- `xml/L1225-54.xml` : `481bf85771fa452d28ec1fb37a9a88796f49eeb2b4f027ae42bd0312f1f5d8fc`
- `xml/L1225-55.xml` : `e2768239e362fdd52d16d2ded27f53d6ebf7dbc8093e0ca4f89042c3da1bbd47`
- `xml/L1225-56.xml` : `2f26626108099c38c185cc54a753fd07a813345733dabe3b8e93286425b97d78`
- `xml/L1225-57.xml` : `5cc365f827234b604e911efda77f3c81ab7af87bd8edb705431f5a0daf277705`
- `xml/L1225-58.xml` : `3c4d4de2fc262a3dde5cff8ceaac294f3a465550536283cf0d302a29d9fe7c69`
- `xml/L1225-59.xml` : `04e716f9f0ad9bef4bb4c3ad0bfc5cf0eb927b7d41e4f49c9d11a4eef5afd94f`
- `xml/L1226-1.xml` : `c234ab9cbf01ab9d267bbbb1b36854730943f2c75b4ec211c7ba367aa15885d9`
- `xml/L1226-12.xml` : `ad41c3617cba47550f9811c41887fb9358d1e7dd1dc430c08e4b80f019598a2f`
- `xml/L1226-14.xml` : `12d0198938b76fd9fd9690c2efb0d89580c7f1e9851d23b8de144baef0310f21`
- `xml/L1226-16.xml` : `1cfa2027a6f32f4a9c8fb72e1de60152d8b9f5bb9bc5438fb97773c5d4816cd1`
- `xml/L1226-20.xml` : `b87dec053f6e2861300840623b5ca71ee7bc995ce3117da3da6b85da601db5a6`
- `xml/L1226-4-2.xml` : `ac041c248b4ac173499cf76208f8414566c4b5ae3a8d6c3f003adb160e71ba67`
- `xml/L1226-4-3.xml` : `5696e52a04ff9ffa8a91b6e16e414fbaa5c294838462c71bb20c70bd285d4835`
- `xml/L1226-4.xml` : `6bff848a1dd23f9186b5baf0829154496252dc54e9924df4e07f08466d0d3c82`
- `xml/L1234-1.xml` : `263c966f0220c97c9f469106826520c1ced2885992e1c7b97cad26a7a094252f`
- `xml/L1234-12.xml` : `9c75bed5a366dd83decd50eabb60b9343b440767eeedab79fa30247da0f16eda`
- `xml/L1234-13.xml` : `e6c54674b5c7a938a1b1877029033855348d3c63865f9ec9934c8525a851e482`
- `xml/L1234-19.xml` : `c7dc84b4126137c7391195a3b30efa0ee5c5b6e1e6e55363a1d2768e4128681b`
- `xml/L1234-20.xml` : `121563cc94cdb152250b8b9b0d709f1d3b6d208528fe8db8ed6c1c399b2ab66e`
- `xml/L1234-4.xml` : `33b58249b4f93d0a5926d352b32c3af96776385d4e586bfa178bc21346b0f07c`
- `xml/L1234-5.xml` : `60cc0ae42be35ccbf3fcbb6d76c726c7fb367baf6ced87066a7954dff0fdae09`
- `xml/L1234-7.xml` : `fdf21c1b564fe3fad32ab72f44b9e5d3581a5817146e17aeca8004faa78b1169`
- `xml/L1234-9.xml` : `95834004aa4d71b9ca7d6debacc5c3d87f67185a91938a103884df5e8f0e44fa`
- `xml/L1237-1.xml` : `23cf5f35120d37049b19ace2e9ee016d16ab339547206011c83d7474298df6b2`
- `xml/L1237-10.xml` : `57f0b9d38cbef6b04c1063504cbccae29f1b957b246ab411aab148a8a55cc50d`
- `xml/L1237-11.xml` : `f5a6ead7e5d5b82883ebf24bbbdbe1ec000411ef45556176ec5cc4a0b0f3173a`
- `xml/L1237-12.xml` : `e3e1766c42b94231b61e905548bb4ef0aac87feb0abd3785bd3aaf5b5ccd6a8a`
- `xml/L1237-13.xml` : `9b44e41d6ab3d92fce309eca93f20dedc18bdee196cd6374d5983c759305a4f6`
- `xml/L1237-14.xml` : `38c3272440db8f5468ddca64ee9625e0999c016891a0f66ca9dd31fc080d534e`
- `xml/L1237-15.xml` : `066c53a3a33a4a59174b060107ffa9f1e8ec1c334a12fb597321eed15a27aee1`
- `xml/L1237-16.xml` : `113b92c7539eb498b682fe863612d42b400de2bb69e3262a34833c86e5098dc1`
- `xml/L1237-2.xml` : `67a0f680c7e6d587cb85856bd381ae1f328e8c9ffd200b5328327068ac22a32c`
- `xml/L1237-5.xml` : `d6a00af2d2ba318480fa77b06b7dce8f2fe7a8a22459d97e38fd099ecf7d26a9`
- `xml/L1237-6.xml` : `5741192a4e87e7a258d84433461145a4b10497ebd2f97fcaa95df03383db55cf`
- `xml/L1237-7.xml` : `6e4281fc2296594955b168362aefff8681588037d1da5efd2248877dd714956d`
- `xml/L1237-8.xml` : `4bf36b8953d325687369a3419b743e9e110b89a0f34b44a22a48be7a30403fbc`
- `xml/L1237-9.xml` : `a496bc83a5fad778f95ea02432809db28f5e9d8a1ad92425fd2ec52ac040cf29`
- `xml/L1242-10.xml` : `3af96a0506991157a37524bc06daf0dd72377ab4bb5f47e09914f142d161ade2`
- `xml/L1242-12.xml` : `0e4319fc8cc39e17b86eb3b2af8ae4e92626a524851f80e29a7a7b794a8e768b`
- `xml/L1242-13.xml` : `c330d58743898dbb2176695aca67fc68ba88e75e252e01930ca330469f52f948`
- `xml/L1242-16.xml` : `87b2331f694e0883b261033b271a034a5426710fd2406067a25c1c82bdd5d068`
- `xml/L1242-2.xml` : `c599b609d7c2acf9b88d16773333c33b34a6a851779450ab7693e8499d35e56d`
- `xml/L1243-1.xml` : `ea811f57d108fb8cac37c3fe62593216ef95822ae1bb173086cd3b4a3274f706`
- `xml/L1243-10.xml` : `07ab94e99702f8da12cb45ebf969ff0824f1aa995c4db314ec92e8d34be004dc`
- `xml/L1243-2.xml` : `6e11e20e12907576807b288b8a520b615b467da8fe405da0a59e8b3aba6afe13`
- `xml/L1243-3.xml` : `6032ae88607210650a0bb99abc5f28f420193115e91b2bff770c672448ae4588`
- `xml/L1243-4.xml` : `38ff60584322327d10668c1308cfe4904633a30e72c115152c49646bd7ebdf3b`
- `xml/L1243-5.xml` : `b4589aa15a3d6eccadfc52ff761a068e02503bdd43824cf689898d680fd4ec86`
- `xml/L1243-8.xml` : `a1f310df3e628d980afef675c653ee0613af97dbafce8915c2b9686398717664`
- `xml/L1243-9.xml` : `e490b7dfacbba27a95719a1ab0b0423e2e9f2a755a8bdc41c01a84a8b1cbf2c4`
- `xml/L1245-1.xml` : `6af9ace8d02f9da93eaf4421a99cb2e7c5142138e995a423f1a8ea6514bdae40`
- `xml/L2254-1.xml` : `d4f44c904149520c4c820eb6a9b5456eee91c375d19412b9e3ba5706236ca485`
- `xml/L2311-2.xml` : `53b0781f96a7922292520ef9ffe34eb4b40c6c14ced328eb072fe79e0b2b1c36`
- `xml/L2313-10.xml` : `d7802aa832b23f785163275400c195159594bc7b65fa797f1bc9633550222844`
- `xml/L2314-33.xml` : `e23585c83a65d22344f2907d28b9803312704bea5a99d6d30f7be653fe83ffc4`
- `xml/L2314-34.xml` : `64ad3aca1b03efcb595fa7dc0bf0de64d57a9d2547b29b1f361726a4abfc9cf5`
- `xml/L2315-61.xml` : `3a810bcbe9da33b3efbca6ea332ff3a0b0f0fd4617f8872adf10566e5c28d45c`
- `xml/L3121-1.xml` : `d7ba33e405f43c0ad642e6e8f5bce9ec9bcca8510d48143213e097364b5e0a31`
- `xml/L3121-16.xml` : `292ab9410bb99442ef32c5f035d05b49c15b1b06a61d4fe6016a8097bbe558f5`
- `xml/L3121-18.xml` : `6dbc45ec65370c84b4bfb833493f41908befd054092df91b7f3f55bd8adf9778`
- `xml/L3121-19.xml` : `f09be13001185f9318b022e64cc4582e7a3425cd666dd772405008003771ac45`
- `xml/L3121-20.xml` : `9dabf085ba56f23bbe66d1ef9466a08b8f2090f7bb177911d20fc54a50aa15dd`
- `xml/L3121-22.xml` : `2f7a8a6858f13f7f967cd06f35592ba8e110c55fcfca615514e6cfa629735a6a`
- `xml/L3121-27.xml` : `eb0c7b6a4d37343b7ad1ab595de8c38379238b539b1c255b1c1f337d01c7af2d`
- `xml/L3121-28.xml` : `7e97ad9b8ec05fabeea5e1cff10cd14c8cbcfe81b1f8e473b75ac0d6720b9876`
- `xml/L3121-29.xml` : `4ba7be4f2d6ebdccc77f5625e1e178229c8e6179cbccc8adb3b071bde007d2d1`
- `xml/L3121-30.xml` : `19a26498737f17b44f9b7eb04223d40d54532c279bc75028991b9c70db83368d`
- `xml/L3121-33.xml` : `2c7ffb943921024a46a82433d16322bb4ea8cac58700612ee4b2e4ce52e7094b`
- `xml/L3121-34.xml` : `a9a3e693888ee1f57d42501c7c588f38d22039d533eff1a424aea00cb9c58dfa`
- `xml/L3121-35.xml` : `1568bf1f5ef54566058c0964d29a6ea7f2148453e4dc1e61c66bcdb5344863df`
- `xml/L3121-36.xml` : `b4fd29027e7af4182d0910e66b36fb6806f23fffc859574e44cb5e5690e4f9c5`
- `xml/L3121-53.xml` : `dcd81f4a990af344fed9874a98043aa614af4483a3bc85c2fb629ceee69705e9`
- `xml/L3121-54.xml` : `0f6cb8cf4ce27af9e26982826d643ac61728aba468bfd0ff69321e98f406aa65`
- `xml/L3121-55.xml` : `950efe140dc4ba6286145b6aaa19382ab61dfe686dd2d9ccf064fc47df0a3ed2`
- `xml/L3121-56.xml` : `b792f7e1382f8ef04270fb4602f5f077a85b22014598ea505ca336345b558dc8`
- `xml/L3121-57.xml` : `7790aa0be80eb775d692dd2bf1e1ef66a994679d6852e5d0f8b4e71c95741850`
- `xml/L3121-58.xml` : `74a8f97de141cee6a0bca72888f13f38d4ab9dcd035afe0b28b56d59e312d8af`
- `xml/L3121-59.xml` : `d12f6791b1c2c96d3dcde6b9bd42ec846c69f04a86f53792810ea3930a21b1fe`
- `xml/L3121-60.xml` : `43faeb426f5f5c53b1a2b2d097d21e5d393fff9519a6d42500f7f8a1da15968b`
- `xml/L3121-61.xml` : `c633050910240d78c58e44dce6ac23fb21c6d602d7f6f047a0ad378b1594a56b`
- `xml/L3121-62.xml` : `acb6fb36d171a2e566745a2ee65d1b12ac00f7b95993f73fe4cbf0a668f05d37`
- `xml/L3121-63.xml` : `2174d0bc2b2afd7b6a82da03961d46f74180f3a5508a18cccf993925cc2606ee`
- `xml/L3121-64.xml` : `5acbe6ae63be49ce41fe3f1da9a7a7b785095486eeb8b6caf73ff6a7c6b695a0`
- `xml/L3121-65.xml` : `23e3b26ef10bb08671ef47e203bb2a2fbccab06ff388b8339bcd3ba259aa7528`
- `xml/L3121-66.xml` : `b201d7c8c5dd2e807d5eb9c612dd8731f2f49b8d21e5c05951604612d9b23940`
- `xml/L3123-1.xml` : `037f7239280a8c594eb68e5cae044f199bc556ddfee1a70c50006706a5e5c4e1`
- `xml/L3123-20.xml` : `24024aef9a107fd43f5a0a743494691ba38049501389f779b5bd27ac85d0b069`
- `xml/L3123-21.xml` : `17c23ae095c9f14fa07fe145fae7e13704e2fc22a67e9daf3fb9c2084cb88d19`
- `xml/L3123-22.xml` : `931589f81089a564f8a2a0dc99bd0e49a386dbc23bad8104286764d293faa02f`
- `xml/L3123-28.xml` : `3acbce95f07f5caf0ddfe9c675fac5bbe39daa2e74a92e0fa3c47816b18cba5b`
- `xml/L3123-29.xml` : `183d532165a8f09146651249c97b6f875c923878dcb2ed900d83cc784e024fc9`
- `xml/L3123-5.xml` : `15310ef7f6a35b20ef4608282e316748718b9ce1f139e29e18871667a3c08a34`
- `xml/L3123-6.xml` : `fc40895dd277376a2a283993eacefc096718a7680af3801e757d461b878b3855`
- `xml/L3123-8.xml` : `028199bf0fff76301d63669762f083158d740b0ad413531c851a7fbeac5f0d7a`
- `xml/L3131-1.xml` : `79c46df27fd4e34641a1a749c5f576e2c46dea128e19173afa3f9464aec97a8e`
- `xml/L3131-2.xml` : `223e508ec1dbba2d3af791ab04b43003558e8b6185c1db3b04b8e7703621081e`
- `xml/L3133-1.xml` : `42dcbc2a7a965aa210eb720aa71d1bf0fd8a36f63020c167a77b22cad24c5bfd`
- `xml/L3133-2.xml` : `7f2e37460df209863284a61dc25f210cb0f3b441e8ed1b50e78dd69d93e1f5fc`
- `xml/L3133-3.xml` : `79689c51b67335942d1c8564cfee600a9a1ad776d1a3a572791667dfc695b667`
- `xml/L3133-4.xml` : `0ca882ca79c7cf5b6122f8f6edace09be13641828bb2ac41b687af68f7a43366`
- `xml/L3133-5.xml` : `5a30d5c372614a8f78298d10a01374a7c481aa87d6ea5fcecba67f07cf89e0c3`
- `xml/L3133-6.xml` : `959f85507c40fde5eda3253ed3ee0a0cb5348c084f0c0e8a0b327fef6f45187b`
- `xml/L3141-1.xml` : `476e5d7fd624daa0247f797546ffe382b4f5b4d533740ecd84a3ff2253a00742`
- `xml/L3141-10.xml` : `6ca93909c87061b3cff6e88512b6a3d57726ab902696ddac6ef814451ec457fb`
- `xml/L3141-24.xml` : `c9f63fe007813935be30e1fbc213b8de40370cdc2b8f742ba9e27b869cde9164`
- `xml/L3141-28.xml` : `cec6ec9122294009f082c8bf543ce627138f108abff00dbb822f214074f4de3e`
- `xml/L3141-3.xml` : `0b3e396ff4d9b09275e96386bd844a2647d3f06f7f4ab4a2e01bee5132a0667d`
- `xml/L3141-30.xml` : `fc17b2a84cb980f4b1f6b7018ce16f7675809143c4a630efcabae9aaa0a604b7`
- `xml/L3141-32.xml` : `86ec8f3527ec81ef0f2082555797e2eca21118d83ddc6e737c44e0db429c628d`
- `xml/L3141-4.xml` : `7aff750709e8251e4d2a45c28113fe9674c20cb547209f3e6e32061b37825193`
- `xml/L3141-5-1.xml` : `1b87d010c5fa22bc97e394cac9e693fc33d05f960a0d06015330442e8f1c6a59`
- `xml/L3141-5.xml` : `6febc78c0450665c1a054f3773ea11dc434df6d35b2c8e9b53c0371f572db8f2`
- `xml/L3141-6.xml` : `5841f15139066312989ea3acd0e1c6a34098676d77b54448d6c136bc397471ae`
- `xml/L3141-7.xml` : `cf817dec01769dbbe473b483eb00451523af4b50ca914b124853b5c10e1d9aa6`
- `xml/L3141-9.xml` : `89db9406c61b75408e9d3ef8d3545da273dff82bb84f3ce1549c7afce3aebcec`
- `xml/L3142-1-1.xml` : `51ca5cf06458ff9f554f3b8fe096a2e680631d0fd819afcf0283d6d3bd59f05b`
- `xml/L3142-1.xml` : `a7ceb4d9c00eef2b88f8c6c5c871d7e641612c81dc2f8cee30ea96d9f994c064`
- `xml/L3142-105.xml` : `810b29de74c0eea718f54de31af114974468cc4b639bf72f527e500a30267697`
- `xml/L3142-106.xml` : `82f1c61ce0c2bb9d6aada482272953acfa2f0abf98f9b0f10386852255c78933`
- `xml/L3142-107.xml` : `7a5488988b300b33393c15fb1ee34ad728fc1000768aee97c0f6f2ada2a87b55`
- `xml/L3142-108.xml` : `e83dc00a95ccfb5589c1cf5225f88df296314c0d600595a414b2f58ae4372581`
- `xml/L3142-109.xml` : `66761f7f3eeca545ef629871af0a7baf3d5b9a8a61494bbd8c996aa51ed73bdd`
- `xml/L3142-2.xml` : `8ee7de9196fafe2213f8cf8583a26911b28e2da752d19adfc2d6361c305ebcca`
- `xml/L3142-28.xml` : `e9a1d39f6528e429d1f34b737debfc06dc238961bfef48efb01d6e1fbf713974`
- `xml/L3142-29.xml` : `5bb816d10dd44949bc45ee47cfc11b1599cd1d1d8aeeef67a449fa246eb1a4b4`
- `xml/L3142-30.xml` : `cb5abc546b782eb11d8e5416ad83dbcca5abefa64c621933403495bab2d19b39`
- `xml/L3142-31.xml` : `31d0d8bb6376984b86e216a9b647579c82c04bd7e32202898e485052c99bd266`
- `xml/L3142-32.xml` : `9d1347b073dff8492e9e004a71d9233eb980afa3c62f58c4d5576ea58f835903`
- `xml/L3142-33.xml` : `91c518f524a8f3001fe45293a2cbac63583270928bb4514628698fb5fa94e4db`
- `xml/L3142-34.xml` : `ceba7c5590b7664d02459534b9a12044d0e9b607bb416eac749bfb75bde74fcf`
- `xml/L3221-3.xml` : `6ff1b034880a5c0591ea83a0647aba68cd87842c446ff19015cad9929c93e7ed`
- `xml/L3232-1.xml` : `7aa035b319492c3e4b1fefc7102eb6d923f3de2a8bb17da9e3881f10d4e7d7e8`
- `xml/L3232-3.xml` : `a03d014d2fd9c26788b1607cfa01b2cfe18e8cd21741e9e6a98b376c049d781a`
- `xml/L3232-5.xml` : `163c53aca69648459659e0716ca9e65e5c12cde5a831295aa3912bee7ee31e10`
- `xml/L3242-1.xml` : `2cd5f3961164d8360e43672dd5a2fae04fb5b0356207519400732ff1c7a58cbe`
- `xml/L3242-2.xml` : `38b82932c348b9e38aa3a241fdfcda7e584507d6ecd5f1d71aaa9f898c045e5c`
- `xml/L3242-3.xml` : `06e7d06c49fa8b612dddd3744a10968754caffcceb52c357f243d54f711409cf`
- `xml/L3243-1.xml` : `0e84a6d3a42d14e85affc2a1ff4d9d1f2068b4ef9e34f31fad108c915d58e73f`
- `xml/L3243-2.xml` : `55bf12bc42e9b2b6a6a78e16bc925cb13f34201b90e3ed6d1abb831d428dee65`
- `xml/L3243-3.xml` : `900847d398bebed5fc980338d446844a30d54bf72468e0880b5380b2779cc97a`
- `xml/L3243-4.xml` : `f50c9c6054835b0a31a11c2dd98455442d5b125c07e7e06fef31311ddbb03318`
- `xml/L3251-1.xml` : `19ba549c40def848950565af6cc66f4501a12e6e74a569c2e9a65c53c1c7d533`
- `xml/L3251-3.xml` : `539104d118237af4a223cd9506527dff24e78f04df10647357e5aefb07ab2f3c`
- `xml/L3253-18.xml` : `609ed8aa262333d6cc636407a80fbd93684f61782b6d3beac2d5803d84a9685f`
- `xml/L3261-1.xml` : `a92363ad95c2f57500818d740c7a3b2095622566f3751230dfeacd6c7aabb554`
- `xml/L3261-2.xml` : `4b4e1f30e0c44cfc1b556a0d91137354f67cf8ddcbdc4c3dca22b1b1853b7c2d`
- `xml/L3261-3-1.xml` : `03d6b8102a2a4e7f28fab2a1f61e6162f9755c98286a9ae2b4d524fed77025f1`
- `xml/L3261-3.xml` : `1ca100ab2556dfbbd2ab016c3f2048da6be60c903f5d958070d5269da356b051`
- `xml/L3261-4.xml` : `d4885f2eb28030763c0436902e668b32e3c12816eccbaeeb8ac44526020ba10b`
- `xml/L3261-5.xml` : `3012d48206c2b0a39f128a40826277293687a594bc43efd86911a0797cc58324`
- `xml/L4625-2.xml` : `97a714de4560d885b6b105855b475164419b90ea681879cebdb730898bc110c9`
- `xml/L5122-1.xml` : `af711c33a0aa7f8d84454d62d4393b5514b254ca809f7df08c08e811c71b26a4`
- `xml/L5122-2.xml` : `625e0b522907fa33119c1508c3a04c44ad33596e719a1366e0da00255ac18fcf`
- `xml/L5122-4.xml` : `6409c51da5dc324e075453baa46c43bf28cf666f0bfbdf9072a2479435a9c63f`
- `xml/L5122-5.xml` : `77f2dcced22365ca4a42e4c9c4421190669842f6e1a2d271dc61107aa253a462`
- `xml/L5422-14.xml` : `edfb4a0c63b1eedd5106c95eccc63b38aaa2288d3c6616708ed8534b22d20600`
- `xml/L5422-20.xml` : `6b627e69c2f72b2fa0a557bc2e63ba3a48891447fd13d22b0f7329740ac8de25`
- `xml/L5422-9.xml` : `35fc995ba54066bbbfa39598105923bdd7ad51d999bcd1d70648eea2618452bd`
- `xml/L5427-1.xml` : `af2e43756f925425062f12fd3a775f601d8de581661539029d19f5f473451c8f`
- `xml/L6131-1.xml` : `0b10f6802d9792c07c61fdc665fb4148c69c4f1c2ab8b29d4fb922e3dd8dee10`
- `xml/L6131-2.xml` : `536a98477648c4b07a9019e7d7cc0038aab0afd7ca712bf1d7252f64a88a539d`
- `xml/L6241-1-1.xml` : `a793ba0c38b1f025da07949c67782944c3d6483b0f195977e2ae240300d20d3d`
- `xml/L6241-1.xml` : `035415053f85df1c4bba9897adf2d4b6ac250633690d415aa041cc3ae8ed2fc3`
- `xml/L6242-1.xml` : `caf04ef96c6ca745ff9b1ca1131f354b196c3ca3470a4917fa813b8e828b6672`
- `xml/L6321-1.xml` : `893ca179f6bd568cce49c0a19b71ac686b1a0b01f6bfe2695531d4ffc9d3ae1b`
- `xml/L6321-9.xml` : `194917ba6f6f0b632a3f0777b131bccd149f4b20777d0462aa99d7cc8884d7b6`
- `xml/L6325-9.xml` : `fb13f98ba04ff50a0f02be22d3edcce3f5f4afd410059cf0f63d02c960df401e`
- `xml/L6331-1.xml` : `99d8a77b03ecc2f3a36ef54a1f5cceb2f94d8157944037a844dc96735a385163`
- `xml/L6331-1_A.xml` : `cce02e0dcb4b70c7abed1cf4b0a69a70cd2213669c94ba12722a4e0eb58a06b8`
- `xml/L6331-3.xml` : `e0224645080c06d1f0965ea61e9e1f677890ce49fd748d9734775fb307e00eaa`
- `xml/L6331-55.xml` : `80127d33f9ff67fc5840db82ffcbe7fb5f259d9a1396938bf9b44f6d74a9a690`
- `xml/L6331-6.xml` : `72ace87e6ebc4b3ba14afa7e3ffcb4a6e7e4e3a32449882c1e0a2ebf28a1eeba`
- `xml/L7121-3.xml` : `c26944fe6da513c7b78c4cbcb37e4eec0052552221a8467cd148ddf84c63e81d`
- `xml/L7121-6.xml` : `1819a0994a7b1165c82a24638b83f19e3d45f1d7ab285acd4a4f9de8c9321d69`
- `xml/L7122-1.xml` : `92e2a9881765c185e3767a5a0757cfb2c6f2e584147ff7c847bdea2639d7c9c7`
- `xml/L7122-2.xml` : `bec36cb1b81ae711c239efd91d4608e2b6b20ab8f4b9a11836e191257d88de88`
- `xml/L7122-22.xml` : `09c1cb919771d9c2b0cf2768c2c1749d5625a4b72d9e6990d98b43f3f4b8a503`
- `xml/L7122-23.xml` : `9582b664e203dc4c47cdb65229fc36acd2294bb5059b7e693b5af36a7cbcb476`
- `xml/L7122-24.xml` : `e2cd3d61020f798d50babfbf3671a3b4d2ba6d4ee4478c1de7baa544983854e9`
- `xml/L7122-3.xml` : `b223baa424694d372eede24382289c51844542fb924f72e5222df5c8b62e4e8c`
- `xml/L7122-4.xml` : `6d5c354d72ee21971bb7b0cc15e88d867e982fefa847ceac37e89da86c177a82`
- `xml/L7122-5.xml` : `26c361cef7aacf70d1cfdffa35ed00d678866ac5dc39d26af1f28e25a66de046`
- `xml/L7122-6.xml` : `09d0fa45e754c277cd786f4618847871bc0c9527bebb1bec9db90f5c49960aa8`
- `xml/R1221-1.xml` : `5cd2183259a6a4e2452f16be2679bb8e3ae33834597186d789874be4c0075b6a`
- `xml/R1221-2.xml` : `3db8f555bc6323daeea93170ee184d53fa7bbd423ede8015f6f6faa6d1700122`
- `xml/R1221-26.xml` : `b00b7dfa47ca6fd6040ef15f69f45f675b609b3f1d49216513ae42743dcc8474`
- `xml/R1221-3.xml` : `2dd33bc2eb5136b86f040d0502d8fbcbf7e91d23179d2cb802b34481b18bb2db`
- `xml/R1221-34.xml` : `0aab626d5146ce960cffef0898546243fb6eed82f70913169bf015dd79e9fd81`
- `xml/R1221-35.xml` : `243e95fdfdbaf24c176671eb6c12e1d0d3222bd9e7d78ef6239ab3ba1d64354e`
- `xml/R1221-38.xml` : `9184b530e7bbb7053f73008efae77363a255306d9a3eab0caf8216d0a89cc670`
- `xml/R1221-39.xml` : `cd139aeddcf756eb96b981a265aa40481f92e4de791af9f5db78bfeaf0ff3d1e`
- `xml/R1221-4.xml` : `54e30454f53685baf39d6b053f35017348b61ace3263d601b37763f6a4e18c3e`
- `xml/R1221-40.xml` : `e565d087b936e5fa64c98024d5e3975105e46a384a0533e39dc5820b7c9d0ef8`
- `xml/R1234-1.xml` : `5f6ec8ee58567e51e4541862b0ce1ec8526ce26b0217bc726dab423914bc0de1`
- `xml/R1234-2.xml` : `359d6afe6dad158feb91f7fbde85f0d87ee80a3a29203d9b2fc626ef3fc559a1`
- `xml/R1234-4.xml` : `23e4613af99f2827dfb89f4d3ee1d5dfb4a7445d1b62165c4ae1988e78045f79`
- `xml/R3141-4.xml` : `6f107f50e9f523fb662e08d957f95ddb0b9539cc4d1f1fa9e819e5008c99cf66`
- `xml/R3243-1.xml` : `d885ac5f9d30d3457ecf4828b0cfa67d2776b7b3d4003f2f3e03192a95f783cc`
- `xml/R3243-2.xml` : `22bb7943b3df0bf57df319725539696e51d019496c7c4d8a27ba1173abcef98b`
- `xml/R3243-4.xml` : `73a8132040c386d8b129f9d86b1bbcc8e31ac93e4ad45bb4328c4d05d131d3a8`
- `xml/R3243-5.xml` : `7f09b2c92709f3c274ac928c67263ebbaf99a65bc91c999d568c7fd6cf433d34`
- `xml/R3243-6.xml` : `3c404dc02d36decb3d39fbb77dcd6d32076f82d5361f7d24bd1cfd22f352de6c`
- `xml/R3252-2.xml` : `2971f128f30d46fe500fc3f9a17155edd50929d465efebf494d54eed349f4a75`
- `xml/R3261-1.xml` : `906ae050bb8980e3267ac54147b815bd1dd9945d03bb22e0064b570102b9a0e3`
- `xml/R3261-10.xml` : `a769056e978caea0d7e901ab50dcd7f9bb601daeb8d7790108451f3aabc05ab3`
- `xml/R3261-11.xml` : `36308e5a4509ce251e8998a9a22b9daae430117381d007158ae42cee5822085a`
- `xml/R3261-12.xml` : `7f79f1e9e5ac1427e3d1db8a19795490239f480269c7d1563665f2b84bd31463`
- `xml/R3261-13-1.xml` : `a22faa16f9e214067d0026eb1aa1329e83b7830319b78c0c4ae71c854a2f9b45`
- `xml/R3261-13-2.xml` : `4d5d5a6b0b2a18787cce4dba059d9e02063e56dcf3cd834ebce567ad53c6bd98`
- `xml/R3261-13.xml` : `e21dd069afca34d5358e1c194f03c6067fb78f6ccd5bbaa341c50a8e2e0a1759`
- `xml/R3261-2.xml` : `d84c67a8690a77f9afdaf3816a3a95f98c459eaf42efc00c35dd3423e193a555`
- `xml/R3261-3.xml` : `dff6a86e947d244af6b9f81e692b2b3860c1b5fdb9cc1917f35edd1112d0b909`
- `xml/R3261-4.xml` : `7949871997b489fb16a7de39ce6b1ad406182e936e00eac303bf2747341210ab`
- `xml/R3261-5.xml` : `4d9b0eea0874a9763ef3f64ab46fd7a1e13ac370588c7b1da62db2938383d4e9`
- `xml/R3261-6.xml` : `9f893b4a0f4d08df29720e7ada719cdde0f8c460078e94164d5698f01611de0e`
- `xml/R3261-7.xml` : `891ef3de66c03c02d8c7090e8e47532bcd582bfb5b2eccbbdfa2f8587a609d05`
- `xml/R3261-8.xml` : `9162b6cb52f07ca2fa962ce94577d11ff392325cc47443817959779b00f31cc3`
- `xml/R3261-9.xml` : `b72569acc291195e2d0fd76191743a26d297b1f5548d4180b2ed9cc9599f017c`
- `xml/R4624-10.xml` : `2f475752df5949ddf601e4f8c3721168fe8af8342814f8ed6f987ee68268aa02`
- `xml/R4624-15.xml` : `a5137edd5d0ce667bdc6a00b929b1290af4bc438ba6a0ec3b96cc623888e021b`
- `xml/R5122-1.xml` : `f210f286ba85c6c1a53d47118b407087aa4a63bebb9739d7687cfb7a734851be`
- `xml/R5122-11.xml` : `f2ad5a07720f8236275397adaade7f89bdc89704b426d3d4bf009f6145acc69e`
- `xml/R5122-18.xml` : `2f75f9ebec2ec0517a02b621b22941ffea6e9103e92a6bde0cea542fdab316d9`
- `xml/R5122-19.xml` : `df2aefd686299bf50f09a6d3d283182b7f60da4ca4cc4e0a7ae67031799b776b`
- `xml/R7122-12.xml` : `dba0617d846adac9ff073754a6d501bd8bc4831ebf9a79de41e99809383cbc91`
- `xml/R7122-13.xml` : `a25b9e09da1f4d3dd1a03fcae5848e865920a39ecea906e4bd146a33f3aab014`
- `xml/R7122-5.xml` : `4d4c2bcc91500cc67c36783845411439895802986b4cdce6dd2dc7e605a40f7a`
- `xml/R7122-6.xml` : `f41272af5957ac573183811007d71f2fabd8bf62a99ce1480d6d979ca2641cbd`
- `xml-anterieur/L1226-1.xml` : `c0e959addc9a726cb1d258ec5bc19c56c96a4b8310e20faa36b429a320152b4d`
- `xml-anterieur/L1237-5.xml` : `efb64290f25a78f5faa9f4ee403d599647073c1183acbedf7b65e6ba00f86752`
- `xml-anterieur/L1237-9.xml` : `b3f7236feb33793bed3c0197499ab02e794970cd2bd0419003a8178a45e40422`
- `xml-anterieur/L3141-5.xml` : `ff05a46c5697342baf78fe37e25b321027865ef8852cd40660fd7bc035566744`
- `xml-anterieur/L6241-1-anterieures-20261011.md` : `d6cf17f16d51d9e237ce0e6c7118a634673b938f5fc8c2dc0b4cc59fa9e49db4`
- `xml-anterieur/L6241-1-v20220101.xml` : `21d521337c1182e6e162d44a9ab896e795e38fde415efbce2507c914afc2d263`
- `xml-anterieur/L6241-1-v20250216.xml` : `e4f747026ba718694f93b5f876cfb302b6590e067c20e4f7e954aac8aa738513`
- `xml-versions/D1221-23-20080501.xml` : `5ed56c43915ba969ebe234b15ca834a0b71b106b70f16c36fba3e9a5d53658dc`
- `xml-versions/D1221-24-20180101.xml` : `405da960d426fe170e51f4d7dc72e025181f749d465fe96c9a0954e387d8d833`
- `xml-versions/D1226-1-20080501.xml` : `1e0cf72e52b00f522ccf9c835b46fcaf6fdb994a2ba33e3341ebad13160a2a8f`
- `xml-versions/D1226-2-20080720.xml` : `da0eb032b3ed6901c054e829d7ec15f8eb3929a6360eae3e8e86a9a34ee6ae04`
- `xml-versions/D1226-3-20080720.xml` : `9dcf983703f1581057e025360d17a2e11d18d3fc38854311cd2f57da00194e50`
- `xml-versions/D1226-4-20080501.xml` : `35c6881582247696cfb996978873622c6c9d703e1734be41558771cc1ffab2db`
- `xml-versions/D1226-5-20080501.xml` : `e64a41e1744e37e30c0c3f64fcda2088f0e229eed6b1df7505e463db13d7cc51`
- `xml-versions/D1226-6-20080501.xml` : `282333ae20ebfd1d24990165221d1fcd87d6e9c517719dc5e681f98607af95f2`
- `xml-versions/D1226-7-20080501.xml` : `b8f54be2995f1ba4f9ce74e7da7b3973599031da6766039bcc4ac303b2312b35`
- `xml-versions/D1226-8-20080501.xml` : `fd64b8f950fedacb5f2069d8cc242660f67ad0d69657dc234088de30e0d73b7f`
- `xml-versions/D1234-6-20150101.xml` : `534b33cb1bde77972c1166d83f572d23c29b6542f0270f4561e4d99f62b2b4f8`
- `xml-versions/D1234-7-20080501.xml` : `3ecf2a09e36d12ee06de0c9a4d7eaeac8ce94b93a953778b67323d2d4218e700`
- `xml-versions/D1234-8-20080501.xml` : `09a03749cda7fdedea8d639b6900139f7244346ce9009f950f0bde1280f6eee2`
- `xml-versions/D1237-1-20080501.xml` : `178a49c316e1f639709c2d001b7ca770b41c5ddf2031013652e109fc46d9148a`
- `xml-versions/D1237-2-1-20090101.xml` : `c940e7ccc13f28388837e7bafb6e78cf04d34dd9b498529f1f37b97dbb5889e1`
- `xml-versions/D1237-2-20080501.xml` : `83c6e92d6c017aae34cb9d09848675c182542bd025dbc283143a7bec3f85a0e5`
- `xml-versions/D1242-1-20091127.xml` : `4de8df722118c9216bad38a8da93900f4dc3265e483f2d2fa7d381b8f322f333`
- `xml-versions/D1242-1-20250324.xml` : `401dd04c291e734ac3bd4ec9ab26f5b366aa627886815d216b01396bf07a2a54`
- `xml-versions/D1242-1-20250621.xml` : `dc68d9a63b7c7429e35debbf6ba9f9acc933f6e2ddb31776b6557d6e2940ff38`
- `xml-versions/D3142-1-1-20201010.xml` : `83055eb00f86533621a35273d8cafbbf1d59cac58941021f2c6d41100c2a6a34`
- `xml-versions/D5122-13-20260131.xml` : `0e7309d7b03fdca91750d5aba5f38309de69e5376c03bbbf39d1fdd3e2febb99`
- `xml-versions/D5122-15-20220101.xml` : `66f47b647dd9da7eb637049c658348b9f6313f8657a94c955a8d596851ca27ad`
- `xml-versions/D6222-26-20190101.xml` : `a9e290d6abf376c3bc3a4ae5fdd8c2fb9dd7544b0e9f943c570c2689ffeb79a0`
- `xml-versions/D6243-5-20190101.xml` : `b5bb7892d953ba80598c74bd61f54b6e6486a0f6bf8c658c5e2ddb4992034a21`
- `xml-versions/D6243-5-20250331.xml` : `d7481810c46a36601ee230ce68337789ec69d1e6bc91f578bccf266ef1c546b5`
- `xml-versions/D6325-15-20080501.xml` : `43f75a7ea455f18eeb35da204c1cf180e7388c11bea619ccfa03bd4bf343ebad`
- `xml-versions/D6325-18-20080501.xml` : `6bebce2c8fcd66209e53efbf060afd00cea3db329716117f4eb9a1e78b078e63`
- `xml-versions/D6331-72-20220101.xml` : `f8ddebe1e506509232b2a4558dbfdb3a4fa51856bec8f357c8d0b17b93f474ca`
- `xml-versions/D7121-28-20170101.xml` : `d5c7303f26f88474e00e9da8d32c5dd4be1af6d6a8a4327b4e30e2114e31f646`
- `xml-versions/D7121-37-20080501.xml` : `5d18c9f6e7989a24ea82165ec9bc4e029effc5dcbd6c03cf3f1f85fec4e123ec`
- `xml-versions/D7121-38-20080501.xml` : `46abb6eebae7d2e435918c5944c40a6f94cb53d333a5e76bf3096997a6ed9c09`
- `xml-versions/D7121-40-20080501.xml` : `daf61bd5cabfd63be8660bd96ce953fbd263ac2e3500abdb3e745c15e614d5f3`
- `xml-versions/D7121-41-20080501.xml` : `8e60a383433b5ed708696677f3d877a474b39e398c77b1875d6da38e9e799f1e`
- `xml-versions/L1111-2-20080822.xml` : `c3a6c2044053bf45a7f6679614b0256b2a80bd6bf04da28d2b82f10c1baacf96`
- `xml-versions/L1111-3-20160101.xml` : `01a0523cfd4938cf3f7cfb2580bf7ad912176ba730cbc7b0a704383a655f6658`
- `xml-versions/L1221-1-20080501.xml` : `dce6d47e87b2e615c820eb33413028e543e641bbcc2e4b741f0d1262c03beeca`
- `xml-versions/L1221-10-20080501.xml` : `2d324fd131d637b1b69aa01a5e9f5019f8c7f06b1faa882cb1f142112fbee7f3`
- `xml-versions/L1221-11-20080501.xml` : `8352e24eba24b256c49cabc78b7cb49762006964ac06a49d00c6584b9648b02f`
- `xml-versions/L1221-13-20170129.xml` : `22e751cdc8879e4eb1ceed024b8725b9e903d690f000e9d53b90e86213d3f966`
- `xml-versions/L1221-19-20080627.xml` : `f5fa9c106d6c42dcac00da489e69d441d909551c0f643a45613376fa38a3cf99`
- `xml-versions/L1221-20-20080627.xml` : `37480db70f2df748719d7d1f895691e0162d1553c9ec64639162fd8ffb71a620`
- `xml-versions/L1221-21-20080627.xml` : `df88b654f9e1ad1b03cf87aeaf706ac8ea88694b23bdad9ff95d252ff9d608af`
- `xml-versions/L1221-22-20230909.xml` : `a74dea699377fbdcf9be2ad0a7b8f0ab52126d3d8ac94e1afa3e8865225e1ff5`
- `xml-versions/L1221-23-20080627.xml` : `e6160ae12d08e659ea81e4b8a6b155f3382a0e9b859c9bdeaa0a3acf4eb9a385`
- `xml-versions/L1221-24-20140712.xml` : `b9012c89b78b5edda144c0493108885f368a9e2072123820618ee36bf3a818b7`
- `xml-versions/L1221-25-20140628.xml` : `e3fd725ad6a51fc310aff6a0d83f6b29da07ec60e1e0a602b1f5f4ec70e57fef`
- `xml-versions/L1221-26-20080627.xml` : `2431c36cf1363d6004daec0ce6b13a3b0fbf951875be891c89a62cc32a3f18ba`
- `xml-versions/L1221-5-1-20230311.xml` : `f36faa0aecfe4f31e1cdd051d588e468fc8fc21c9d24803624cb36bd406c2fa7`
- `xml-versions/L1222-6-20140701.xml` : `2f9006f495c686ccc9800ce704770031b2bdd31109c2988c0654318bb4ece4b5`
- `xml-versions/L1225-12-20080501.xml` : `b8a92de95adf93718899e04b7e6c8550ec73bc6cd84f2259e57d668b6478c9e1`
- `xml-versions/L1225-14-20080501.xml` : `8e16858295c8acc41731db47b7de50a661bd848d5a42e743a7d9eb01016977f3`
- `xml-versions/L1225-17-20080501.xml` : `3c232e9b2c2f723acd1713694e0615c66d8a300fd30ab83240cfa506a310fad1`
- `xml-versions/L1225-35-20210701.xml` : `f7ec5f11809cafa30c43ef502a21e019ab7a0fba0f3735263349d1b6c1654296`
- `xml-versions/L1225-37-20220223.xml` : `1f8114522f3866d15d92baae8769cc59f295be079364acd51bf31d155cedc23b`
- `xml-versions/L1225-46-2-20251231.xml` : `bb52c4ebb86651e136627ab960ef55e1b953cb41776e1906beba8eb0c7e85b54`
- `xml-versions/L1225-47-20230311.xml` : `dd9510b6f102be2bdbff9de425f4b97fcf7724b3bca35d65d045446e5f0e4ba3`
- `xml-versions/L1225-48-20140806.xml` : `18763d70a2416f40e2beb79eb26801a6d19d7b1ac181631afe52f94855c1b6cc`
- `xml-versions/L1225-49-20080501.xml` : `68132ab105b2ac6d2e93a2de221afea8a7f55d0a092038425b5a024b1f057ed6`
- `xml-versions/L1225-50-20080501.xml` : `539071c295e061f329f0af28c65ff05ef88846cb9a64a7af3a4303e161a9ef6d`
- `xml-versions/L1225-51-20080501.xml` : `8ed581f0aba5ffe59cfb10a41996c03ba3e159c069f6418c88305310f27226df`
- `xml-versions/L1225-52-20080501.xml` : `b87cc631c03822d20150c0fbab0592f8843c681fc72966f67bfd496eeacdbddc`
- `xml-versions/L1225-53-20080501.xml` : `034015fe39bb30d43400b3abf04c6ada8e57a88472b399361ed15291e98d6f2e`
- `xml-versions/L1225-54-20230311.xml` : `481bf85771fa452d28ec1fb37a9a88796f49eeb2b4f027ae42bd0312f1f5d8fc`
- `xml-versions/L1225-55-20080501.xml` : `e2768239e362fdd52d16d2ded27f53d6ebf7dbc8093e0ca4f89042c3da1bbd47`
- `xml-versions/L1225-56-20190101.xml` : `2f26626108099c38c185cc54a753fd07a813345733dabe3b8e93286425b97d78`
- `xml-versions/L1225-57-20140806.xml` : `5cc365f827234b604e911efda77f3c81ab7af87bd8edb705431f5a0daf277705`
- `xml-versions/L1225-58-20080501.xml` : `3c4d4de2fc262a3dde5cff8ceaac294f3a465550536283cf0d302a29d9fe7c69`
- `xml-versions/L1225-59-20080501.xml` : `04e716f9f0ad9bef4bb4c3ad0bfc5cf0eb927b7d41e4f49c9d11a4eef5afd94f`
- `xml-versions/L1226-1-20151223.xml` : `d4466404adc80463d3eaa7a246938a0f40f96782e7ac5e5f8270904e0615123c`
- `xml-versions/L1226-1-20260627.xml` : `c234ab9cbf01ab9d267bbbb1b36854730943f2c75b4ec211c7ba367aa15885d9`
- `xml-versions/L1226-12-20170101.xml` : `ad41c3617cba47550f9811c41887fb9358d1e7dd1dc430c08e4b80f019598a2f`
- `xml-versions/L1226-14-20080501.xml` : `12d0198938b76fd9fd9690c2efb0d89580c7f1e9851d23b8de144baef0310f21`
- `xml-versions/L1226-16-20080501.xml` : `1cfa2027a6f32f4a9c8fb72e1de60152d8b9f5bb9bc5438fb97773c5d4816cd1`
- `xml-versions/L1226-20-20170101.xml` : `b87dec053f6e2861300840623b5ca71ee7bc995ce3117da3da6b85da601db5a6`
- `xml-versions/L1226-4-2-20110519.xml` : `ac041c248b4ac173499cf76208f8414566c4b5ae3a8d6c3f003adb160e71ba67`
- `xml-versions/L1226-4-20120324.xml` : `6bff848a1dd23f9186b5baf0829154496252dc54e9924df4e07f08466d0d3c82`
- `xml-versions/L1226-4-3-20110519.xml` : `5696e52a04ff9ffa8a91b6e16e414fbaa5c294838462c71bb20c70bd285d4835`
- `xml-versions/L1234-1-20080501.xml` : `263c966f0220c97c9f469106826520c1ced2885992e1c7b97cad26a7a094252f`
- `xml-versions/L1234-12-20080501.xml` : `9c75bed5a366dd83decd50eabb60b9343b440767eeedab79fa30247da0f16eda`
- `xml-versions/L1234-13-20080501.xml` : `e6c54674b5c7a938a1b1877029033855348d3c63865f9ec9934c8525a851e482`
- `xml-versions/L1234-19-20080501.xml` : `c7dc84b4126137c7391195a3b30efa0ee5c5b6e1e6e55363a1d2768e4128681b`
- `xml-versions/L1234-20-20080627.xml` : `121563cc94cdb152250b8b9b0d709f1d3b6d208528fe8db8ed6c1c399b2ab66e`
- `xml-versions/L1234-4-20080501.xml` : `33b58249b4f93d0a5926d352b32c3af96776385d4e586bfa178bc21346b0f07c`
- `xml-versions/L1234-5-20080501.xml` : `60cc0ae42be35ccbf3fcbb6d76c726c7fb367baf6ced87066a7954dff0fdae09`
- `xml-versions/L1234-7-20080501.xml` : `fdf21c1b564fe3fad32ab72f44b9e5d3581a5817146e17aeca8004faa78b1169`
- `xml-versions/L1234-9-20170924.xml` : `95834004aa4d71b9ca7d6debacc5c3d87f67185a91938a103884df5e8f0e44fa`
- `xml-versions/L1237-1-20080501.xml` : `23cf5f35120d37049b19ace2e9ee016d16ab339547206011c83d7474298df6b2`
- `xml-versions/L1237-10-20080501.xml` : `57f0b9d38cbef6b04c1063504cbccae29f1b957b246ab411aab148a8a55cc50d`
- `xml-versions/L1237-11-20080627.xml` : `f5a6ead7e5d5b82883ebf24bbbdbe1ec000411ef45556176ec5cc4a0b0f3173a`
- `xml-versions/L1237-12-20080627.xml` : `e3e1766c42b94231b61e905548bb4ef0aac87feb0abd3785bd3aaf5b5ccd6a8a`
- `xml-versions/L1237-13-20080627.xml` : `9b44e41d6ab3d92fce309eca93f20dedc18bdee196cd6374d5983c759305a4f6`
- `xml-versions/L1237-14-20080627.xml` : `38c3272440db8f5468ddca64ee9625e0999c016891a0f66ca9dd31fc080d534e`
- `xml-versions/L1237-15-20110725.xml` : `066c53a3a33a4a59174b060107ffa9f1e8ec1c334a12fb597321eed15a27aee1`
- `xml-versions/L1237-16-20180401.xml` : `113b92c7539eb498b682fe863612d42b400de2bb69e3262a34833c86e5098dc1`
- `xml-versions/L1237-2-20080501.xml` : `67a0f680c7e6d587cb85856bd381ae1f328e8c9ffd200b5328327068ac22a32c`
- `xml-versions/L1237-5-20110701.xml` : `0a47d7a4f98ffcabfb167a890b14af293d9302e23e600bf0032ad4f1e12a5aaf`
- `xml-versions/L1237-5-20251026.xml` : `d6a00af2d2ba318480fa77b06b7dce8f2fe7a8a22459d97e38fd099ecf7d26a9`
- `xml-versions/L1237-6-20080501.xml` : `5741192a4e87e7a258d84433461145a4b10497ebd2f97fcaa95df03383db55cf`
- `xml-versions/L1237-7-20230901.xml` : `6e4281fc2296594955b168362aefff8681588037d1da5efd2248877dd714956d`
- `xml-versions/L1237-8-20080501.xml` : `4bf36b8953d325687369a3419b743e9e110b89a0f34b44a22a48be7a30403fbc`
- `xml-versions/L1237-9-20230901.xml` : `cc077d4f4e05c0a2d115c8f3c49d151cc7e8d26101e654b6e08e14f658ea41dd`
- `xml-versions/L1237-9-20251026.xml` : `a496bc83a5fad778f95ea02432809db28f5e9d8a1ad92425fd2ec52ac040cf29`
- `xml-versions/L1242-10-20080501.xml` : `3af96a0506991157a37524bc06daf0dd72377ab4bb5f47e09914f142d161ade2`
- `xml-versions/L1242-12-20080501.xml` : `0e4319fc8cc39e17b86eb3b2af8ae4e92626a524851f80e29a7a7b794a8e768b`
- `xml-versions/L1242-13-20080501.xml` : `c330d58743898dbb2176695aca67fc68ba88e75e252e01930ca330469f52f948`
- `xml-versions/L1242-16-20080501.xml` : `87b2331f694e0883b261033b271a034a5426710fd2406067a25c1c82bdd5d068`
- `xml-versions/L1242-2-20180812.xml` : `c599b609d7c2acf9b88d16773333c33b34a6a851779450ab7693e8499d35e56d`
- `xml-versions/L1243-1-20141222.xml` : `ea811f57d108fb8cac37c3fe62593216ef95822ae1bb173086cd3b4a3274f706`
- `xml-versions/L1243-10-20080501.xml` : `07ab94e99702f8da12cb45ebf969ff0824f1aa995c4db314ec92e8d34be004dc`
- `xml-versions/L1243-2-20150819.xml` : `6e11e20e12907576807b288b8a520b615b467da8fe405da0a59e8b3aba6afe13`
- `xml-versions/L1243-3-20080501.xml` : `6032ae88607210650a0bb99abc5f28f420193115e91b2bff770c672448ae4588`
- `xml-versions/L1243-4-20110519.xml` : `38ff60584322327d10668c1308cfe4904633a30e72c115152c49646bd7ebdf3b`
- `xml-versions/L1243-5-20141222.xml` : `b4589aa15a3d6eccadfc52ff761a068e02503bdd43824cf689898d680fd4ec86`
- `xml-versions/L1243-8-20080501.xml` : `a1f310df3e628d980afef675c653ee0613af97dbafce8915c2b9686398717664`
- `xml-versions/L1243-9-20190101.xml` : `e490b7dfacbba27a95719a1ab0b0423e2e9f2a755a8bdc41c01a84a8b1cbf2c4`
- `xml-versions/L1245-1-20171222.xml` : `6af9ace8d02f9da93eaf4421a99cb2e7c5142138e995a423f1a8ea6514bdae40`
- `xml-versions/L2254-1-20080501.xml` : `d4f44c904149520c4c820eb6a9b5456eee91c375d19412b9e3ba5706236ca485`
- `xml-versions/L2311-2-20180101.xml` : `53b0781f96a7922292520ef9ffe34eb4b40c6c14ced328eb072fe79e0b2b1c36`
- `xml-versions/L2313-10-20180101.xml` : `d7802aa832b23f785163275400c195159594bc7b65fa797f1bc9633550222844`
- `xml-versions/L2314-33-20180401.xml` : `eed5ed7d01a4a33af659b2aee514e90dddc7cbfdf268ea596ef5953b1317f0da`
- `xml-versions/L2314-33-20251026.xml` : `e23585c83a65d22344f2907d28b9803312704bea5a99d6d30f7be653fe83ffc4`
- `xml-versions/L2314-34-20180101.xml` : `64ad3aca1b03efcb595fa7dc0bf0de64d57a9d2547b29b1f361726a4abfc9cf5`
- `xml-versions/L2315-61-20180401.xml` : `3a810bcbe9da33b3efbca6ea332ff3a0b0f0fd4617f8872adf10566e5c28d45c`
- `xml-versions/L3121-1-20160810.xml` : `d7ba33e405f43c0ad642e6e8f5bce9ec9bcca8510d48143213e097364b5e0a31`
- `xml-versions/L3121-16-20160810.xml` : `292ab9410bb99442ef32c5f035d05b49c15b1b06a61d4fe6016a8097bbe558f5`
- `xml-versions/L3121-18-20160810.xml` : `6dbc45ec65370c84b4bfb833493f41908befd054092df91b7f3f55bd8adf9778`
- `xml-versions/L3121-19-20160810.xml` : `f09be13001185f9318b022e64cc4582e7a3425cd666dd772405008003771ac45`
- `xml-versions/L3121-20-20160810.xml` : `9dabf085ba56f23bbe66d1ef9466a08b8f2090f7bb177911d20fc54a50aa15dd`
- `xml-versions/L3121-22-20160810.xml` : `2f7a8a6858f13f7f967cd06f35592ba8e110c55fcfca615514e6cfa629735a6a`
- `xml-versions/L3121-27-20160810.xml` : `eb0c7b6a4d37343b7ad1ab595de8c38379238b539b1c255b1c1f337d01c7af2d`
- `xml-versions/L3121-28-20160810.xml` : `7e97ad9b8ec05fabeea5e1cff10cd14c8cbcfe81b1f8e473b75ac0d6720b9876`
- `xml-versions/L3121-29-20160810.xml` : `4ba7be4f2d6ebdccc77f5625e1e178229c8e6179cbccc8adb3b071bde007d2d1`
- `xml-versions/L3121-30-20160810.xml` : `19a26498737f17b44f9b7eb04223d40d54532c279bc75028991b9c70db83368d`
- `xml-versions/L3121-33-20200101.xml` : `2c7ffb943921024a46a82433d16322bb4ea8cac58700612ee4b2e4ce52e7094b`
- `xml-versions/L3121-34-20160810.xml` : `a9a3e693888ee1f57d42501c7c588f38d22039d533eff1a424aea00cb9c58dfa`
- `xml-versions/L3121-35-20160810.xml` : `1568bf1f5ef54566058c0964d29a6ea7f2148453e4dc1e61c66bcdb5344863df`
- `xml-versions/L3121-36-20160810.xml` : `b4fd29027e7af4182d0910e66b36fb6806f23fffc859574e44cb5e5690e4f9c5`
- `xml-versions/L3121-53-20160810.xml` : `dcd81f4a990af344fed9874a98043aa614af4483a3bc85c2fb629ceee69705e9`
- `xml-versions/L3121-54-20160810.xml` : `0f6cb8cf4ce27af9e26982826d643ac61728aba468bfd0ff69321e98f406aa65`
- `xml-versions/L3121-55-20160810.xml` : `950efe140dc4ba6286145b6aaa19382ab61dfe686dd2d9ccf064fc47df0a3ed2`
- `xml-versions/L3121-56-20160810.xml` : `b792f7e1382f8ef04270fb4602f5f077a85b22014598ea505ca336345b558dc8`
- `xml-versions/L3121-57-20160810.xml` : `7790aa0be80eb775d692dd2bf1e1ef66a994679d6852e5d0f8b4e71c95741850`
- `xml-versions/L3121-58-20160810.xml` : `74a8f97de141cee6a0bca72888f13f38d4ab9dcd035afe0b28b56d59e312d8af`
- `xml-versions/L3121-59-20160810.xml` : `d12f6791b1c2c96d3dcde6b9bd42ec846c69f04a86f53792810ea3930a21b1fe`
- `xml-versions/L3121-60-20160810.xml` : `43faeb426f5f5c53b1a2b2d097d21e5d393fff9519a6d42500f7f8a1da15968b`
- `xml-versions/L3121-61-20160810.xml` : `c633050910240d78c58e44dce6ac23fb21c6d602d7f6f047a0ad378b1594a56b`
- `xml-versions/L3121-62-20160810.xml` : `acb6fb36d171a2e566745a2ee65d1b12ac00f7b95993f73fe4cbf0a668f05d37`
- `xml-versions/L3121-63-20160810.xml` : `2174d0bc2b2afd7b6a82da03961d46f74180f3a5508a18cccf993925cc2606ee`
- `xml-versions/L3121-64-20171222.xml` : `5acbe6ae63be49ce41fe3f1da9a7a7b785095486eeb8b6caf73ff6a7c6b695a0`
- `xml-versions/L3121-65-20171222.xml` : `23e3b26ef10bb08671ef47e203bb2a2fbccab06ff388b8339bcd3ba259aa7528`
- `xml-versions/L3121-66-20160810.xml` : `b201d7c8c5dd2e807d5eb9c612dd8731f2f49b8d21e5c05951604612d9b23940`
- `xml-versions/L3123-1-20160810.xml` : `037f7239280a8c594eb68e5cae044f199bc556ddfee1a70c50006706a5e5c4e1`
- `xml-versions/L3123-20-20160810.xml` : `24024aef9a107fd43f5a0a743494691ba38049501389f779b5bd27ac85d0b069`
- `xml-versions/L3123-21-20160810.xml` : `17c23ae095c9f14fa07fe145fae7e13704e2fc22a67e9daf3fb9c2084cb88d19`
- `xml-versions/L3123-22-20160810.xml` : `931589f81089a564f8a2a0dc99bd0e49a386dbc23bad8104286764d293faa02f`
- `xml-versions/L3123-28-20160810.xml` : `3acbce95f07f5caf0ddfe9c675fac5bbe39daa2e74a92e0fa3c47816b18cba5b`
- `xml-versions/L3123-29-20160810.xml` : `183d532165a8f09146651249c97b6f875c923878dcb2ed900d83cc784e024fc9`
- `xml-versions/L3123-5-20160810.xml` : `15310ef7f6a35b20ef4608282e316748718b9ce1f139e29e18871667a3c08a34`
- `xml-versions/L3123-6-20160810.xml` : `fc40895dd277376a2a283993eacefc096718a7680af3801e757d461b878b3855`
- `xml-versions/L3123-8-20160810.xml` : `028199bf0fff76301d63669762f083158d740b0ad413531c851a7fbeac5f0d7a`
- `xml-versions/L3131-1-20160810.xml` : `79c46df27fd4e34641a1a749c5f576e2c46dea128e19173afa3f9464aec97a8e`
- `xml-versions/L3131-2-20160810.xml` : `223e508ec1dbba2d3af791ab04b43003558e8b6185c1db3b04b8e7703621081e`
- `xml-versions/L3133-1-20160810.xml` : `42dcbc2a7a965aa210eb720aa71d1bf0fd8a36f63020c167a77b22cad24c5bfd`
- `xml-versions/L3133-2-20160810.xml` : `7f2e37460df209863284a61dc25f210cb0f3b441e8ed1b50e78dd69d93e1f5fc`
- `xml-versions/L3133-3-20160810.xml` : `79689c51b67335942d1c8564cfee600a9a1ad776d1a3a572791667dfc695b667`
- `xml-versions/L3133-4-20160810.xml` : `0ca882ca79c7cf5b6122f8f6edace09be13641828bb2ac41b687af68f7a43366`
- `xml-versions/L3133-5-20160810.xml` : `5a30d5c372614a8f78298d10a01374a7c481aa87d6ea5fcecba67f07cf89e0c3`
- `xml-versions/L3133-6-20160810.xml` : `959f85507c40fde5eda3253ed3ee0a0cb5348c084f0c0e8a0b327fef6f45187b`
- `xml-versions/L3141-1-20160810.xml` : `476e5d7fd624daa0247f797546ffe382b4f5b4d533740ecd84a3ff2253a00742`
- `xml-versions/L3141-10-20160810.xml` : `6ca93909c87061b3cff6e88512b6a3d57726ab902696ddac6ef814451ec457fb`
- `xml-versions/L3141-24-20240424.xml` : `c9f63fe007813935be30e1fbc213b8de40370cdc2b8f742ba9e27b869cde9164`
- `xml-versions/L3141-28-20160810.xml` : `cec6ec9122294009f082c8bf543ce627138f108abff00dbb822f214074f4de3e`
- `xml-versions/L3141-3-20160810.xml` : `0b3e396ff4d9b09275e96386bd844a2647d3f06f7f4ab4a2e01bee5132a0667d`
- `xml-versions/L3141-30-20160810.xml` : `fc17b2a84cb980f4b1f6b7018ce16f7675809143c4a630efcabae9aaa0a604b7`
- `xml-versions/L3141-32-20160810.xml` : `86ec8f3527ec81ef0f2082555797e2eca21118d83ddc6e737c44e0db429c628d`
- `xml-versions/L3141-4-20160810.xml` : `7aff750709e8251e4d2a45c28113fe9674c20cb547209f3e6e32061b37825193`
- `xml-versions/L3141-5-1-20240424.xml` : `1b87d010c5fa22bc97e394cac9e693fc33d05f960a0d06015330442e8f1c6a59`
- `xml-versions/L3141-5-20240424.xml` : `ab9c6086102c4e93a78651cde9158c81ac8f98068a7780b58f7daf8ef7c7a7f9`
- `xml-versions/L3141-5-20251224.xml` : `6febc78c0450665c1a054f3773ea11dc434df6d35b2c8e9b53c0371f572db8f2`
- `xml-versions/L3141-6-20160810.xml` : `5841f15139066312989ea3acd0e1c6a34098676d77b54448d6c136bc397471ae`
- `xml-versions/L3141-7-20160810.xml` : `cf817dec01769dbbe473b483eb00451523af4b50ca914b124853b5c10e1d9aa6`
- `xml-versions/L3141-9-20160810.xml` : `89db9406c61b75408e9d3ef8d3545da273dff82bb84f3ce1549c7afce3aebcec`
- `xml-versions/L3142-1-1-20200701.xml` : `51ca5cf06458ff9f554f3b8fe096a2e680631d0fd819afcf0283d6d3bd59f05b`
- `xml-versions/L3142-1-20220223.xml` : `a7ceb4d9c00eef2b88f8c6c5c871d7e641612c81dc2f8cee30ea96d9f994c064`
- `xml-versions/L3142-105-20160810.xml` : `810b29de74c0eea718f54de31af114974468cc4b639bf72f527e500a30267697`
- `xml-versions/L3142-106-20160810.xml` : `82f1c61ce0c2bb9d6aada482272953acfa2f0abf98f9b0f10386852255c78933`
- `xml-versions/L3142-107-20160810.xml` : `7a5488988b300b33393c15fb1ee34ad728fc1000768aee97c0f6f2ada2a87b55`
- `xml-versions/L3142-108-20160810.xml` : `e83dc00a95ccfb5589c1cf5225f88df296314c0d600595a414b2f58ae4372581`
- `xml-versions/L3142-109-20160810.xml` : `66761f7f3eeca545ef629871af0a7baf3d5b9a8a61494bbd8c996aa51ed73bdd`
- `xml-versions/L3142-2-20200701.xml` : `8ee7de9196fafe2213f8cf8583a26911b28e2da752d19adfc2d6361c305ebcca`
- `xml-versions/L3142-28-20190823.xml` : `e9a1d39f6528e429d1f34b737debfc06dc238961bfef48efb01d6e1fbf713974`
- `xml-versions/L3142-29-20160810.xml` : `5bb816d10dd44949bc45ee47cfc11b1599cd1d1d8aeeef67a449fa246eb1a4b4`
- `xml-versions/L3142-30-20171222.xml` : `cb5abc546b782eb11d8e5416ad83dbcca5abefa64c621933403495bab2d19b39`
- `xml-versions/L3142-31-20160810.xml` : `31d0d8bb6376984b86e216a9b647579c82c04bd7e32202898e485052c99bd266`
- `xml-versions/L3142-32-20160810.xml` : `9d1347b073dff8492e9e004a71d9233eb980afa3c62f58c4d5576ea58f835903`
- `xml-versions/L3142-33-20160810.xml` : `91c518f524a8f3001fe45293a2cbac63583270928bb4514628698fb5fa94e4db`
- `xml-versions/L3142-34-20160810.xml` : `ceba7c5590b7664d02459534b9a12044d0e9b607bb416eac749bfb75bde74fcf`
- `xml-versions/L3221-3-20080501.xml` : `6ff1b034880a5c0591ea83a0647aba68cd87842c446ff19015cad9929c93e7ed`
- `xml-versions/L3232-1-20080501.xml` : `7aa035b319492c3e4b1fefc7102eb6d923f3de2a8bb17da9e3881f10d4e7d7e8`
- `xml-versions/L3232-3-20080501.xml` : `a03d014d2fd9c26788b1607cfa01b2cfe18e8cd21741e9e6a98b376c049d781a`
- `xml-versions/L3232-5-20130617.xml` : `163c53aca69648459659e0716ca9e65e5c12cde5a831295aa3912bee7ee31e10`
- `xml-versions/L3242-1-20080501.xml` : `2cd5f3961164d8360e43672dd5a2fae04fb5b0356207519400732ff1c7a58cbe`
- `xml-versions/L3242-2-20080501.xml` : `38b82932c348b9e38aa3a241fdfcda7e584507d6ecd5f1d71aaa9f898c045e5c`
- `xml-versions/L3242-3-20080501.xml` : `06e7d06c49fa8b612dddd3744a10968754caffcceb52c357f243d54f711409cf`
- `xml-versions/L3243-1-20080501.xml` : `0e84a6d3a42d14e85affc2a1ff4d9d1f2068b4ef9e34f31fad108c915d58e73f`
- `xml-versions/L3243-2-20170101.xml` : `55bf12bc42e9b2b6a6a78e16bc925cb13f34201b90e3ed6d1abb831d428dee65`
- `xml-versions/L3243-3-20080619.xml` : `900847d398bebed5fc980338d446844a30d54bf72468e0880b5380b2779cc97a`
- `xml-versions/L3243-4-20090514.xml` : `f50c9c6054835b0a31a11c2dd98455442d5b125c07e7e06fef31311ddbb03318`
- `xml-versions/L3251-1-20080501.xml` : `19ba549c40def848950565af6cc66f4501a12e6e74a569c2e9a65c53c1c7d533`
- `xml-versions/L3251-3-20080501.xml` : `539104d118237af4a223cd9506527dff24e78f04df10647357e5aefb07ab2f3c`
- `xml-versions/L3253-18-20080501.xml` : `609ed8aa262333d6cc636407a80fbd93684f61782b6d3beac2d5803d84a9685f`
- `xml-versions/L3261-1-20200101.xml` : `a92363ad95c2f57500818d740c7a3b2095622566f3751230dfeacd6c7aabb554`
- `xml-versions/L3261-2-20081219.xml` : `4b4e1f30e0c44cfc1b556a0d91137354f67cf8ddcbdc4c3dca22b1b1853b7c2d`
- `xml-versions/L3261-3-1-20220101.xml` : `03d6b8102a2a4e7f28fab2a1f61e6162f9755c98286a9ae2b4d524fed77025f1`
- `xml-versions/L3261-3-20200101.xml` : `1ca100ab2556dfbbd2ab016c3f2048da6be60c903f5d958070d5269da356b051`
- `xml-versions/L3261-4-20200101.xml` : `d4885f2eb28030763c0436902e668b32e3c12816eccbaeeb8ac44526020ba10b`
- `xml-versions/L3261-5-20200101.xml` : `3012d48206c2b0a39f128a40826277293687a594bc43efd86911a0797cc58324`
- `xml-versions/L4625-2-20220331.xml` : `97a714de4560d885b6b105855b475164419b90ea681879cebdb730898bc110c9`
- `xml-versions/L5122-1-20230101.xml` : `af711c33a0aa7f8d84454d62d4393b5514b254ca809f7df08c08e811c71b26a4`
- `xml-versions/L5122-2-20130617.xml` : `625e0b522907fa33119c1508c3a04c44ad33596e719a1366e0da00255ac18fcf`
- `xml-versions/L5122-4-20201216.xml` : `6409c51da5dc324e075453baa46c43bf28cf666f0bfbdf9072a2479435a9c63f`
- `xml-versions/L5122-5-20220101.xml` : `77f2dcced22365ca4a42e4c9c4421190669842f6e1a2d271dc61107aa253a462`
- `xml-versions/L5422-14-20190101.xml` : `edfb4a0c63b1eedd5106c95eccc63b38aaa2288d3c6616708ed8534b22d20600`
- `xml-versions/L5422-20-20190101.xml` : `6b627e69c2f72b2fa0a557bc2e63ba3a48891447fd13d22b0f7329740ac8de25`
- `xml-versions/L5422-9-20190823.xml` : `35fc995ba54066bbbfa39598105923bdd7ad51d999bcd1d70648eea2618452bd`
- `xml-versions/L5427-1-20110519.xml` : `cefe4fc4f43db30cc16b605ef0cda4a0d914f439efc8274d8cd59729a77ffc6f`
- `xml-versions/L5427-1-20240101.xml` : `af2e43756f925425062f12fd3a775f601d8de581661539029d19f5f473451c8f`
- `xml-versions/L5427-1-20280101.xml` : `f5bb89eba6e51fc75217c41a0fb9f528533b0dea7a4e6ddec8e01502b9537476`
- `xml-versions/L6131-1-20240101.xml` : `0b10f6802d9792c07c61fdc665fb4148c69c4f1c2ab8b29d4fb922e3dd8dee10`
- `xml-versions/L6131-2-20190101.xml` : `536a98477648c4b07a9019e7d7cc0038aab0afd7ca712bf1d7252f64a88a539d`
- `xml-versions/L6241-1-1-20220101.xml` : `2f391ebe01e0808261150b1fdfd76386488e34c247320bcdef0d2e3325d6b469`
- `xml-versions/L6241-1-1-20250216.xml` : `a793ba0c38b1f025da07949c67782944c3d6483b0f195977e2ae240300d20d3d`
- `xml-versions/L6241-1-20220101.xml` : `7a81e98fbd4ff9765aa5c1a131633719189dc413e57288b157090ff80c3a36fe`
- `xml-versions/L6241-1-20250216.xml` : `b3422c9592553d4a0b32df797baeb4bfed3444fdb985b543a3055d0aed2e56e6`
- `xml-versions/L6241-1-20260221.xml` : `035415053f85df1c4bba9897adf2d4b6ac250633690d415aa041cc3ae8ed2fc3`
- `xml-versions/L6242-1-20231231.xml` : `caf04ef96c6ca745ff9b1ca1131f354b196c3ca3470a4917fa813b8e828b6672`
- `xml-versions/L6321-1-20240128.xml` : `9648c3f6534b0d3b2ea776d1d11fc51f5e4859afdf4a6461c09e1b02d8cdda08`
- `xml-versions/L6321-1-20251026.xml` : `893ca179f6bd568cce49c0a19b71ac686b1a0b01f6bfe2695531d4ffc9d3ae1b`
- `xml-versions/L6321-9-20190101.xml` : `194917ba6f6f0b632a3f0777b131bccd149f4b20777d0462aa99d7cc8884d7b6`
- `xml-versions/L6325-9-20080501.xml` : `fb13f98ba04ff50a0f02be22d3edcce3f5f4afd410059cf0f63d02c960df401e`
- `xml-versions/L6331-1-20220101.xml` : `99d8a77b03ecc2f3a36ef54a1f5cceb2f94d8157944037a844dc96735a385163`
- `xml-versions/L6331-1_A-20200101.xml` : `cce02e0dcb4b70c7abed1cf4b0a69a70cd2213669c94ba12722a4e0eb58a06b8`
- `xml-versions/L6331-3-20220101.xml` : `e0224645080c06d1f0965ea61e9e1f677890ce49fd748d9734775fb307e00eaa`
- `xml-versions/L6331-55-20220101.xml` : `80127d33f9ff67fc5840db82ffcbe7fb5f259d9a1396938bf9b44f6d74a9a690`
- `xml-versions/L6331-6-20220101.xml` : `72ace87e6ebc4b3ba14afa7e3ffcb4a6e7e4e3a32449882c1e0a2ebf28a1eeba`
- `xml-versions/L7121-3-20230101.xml` : `c26944fe6da513c7b78c4cbcb37e4eec0052552221a8467cd148ddf84c63e81d`
- `xml-versions/L7121-6-20080501.xml` : `1819a0994a7b1165c82a24638b83f19e3d45f1d7ab285acd4a4f9de8c9321d69`
- `xml-versions/L7122-1-20080501.xml` : `92e2a9881765c185e3767a5a0757cfb2c6f2e584147ff7c847bdea2639d7c9c7`
- `xml-versions/L7122-2-20080501.xml` : `bec36cb1b81ae711c239efd91d4608e2b6b20ab8f4b9a11836e191257d88de88`
- `xml-versions/L7122-22-20080501.xml` : `09c1cb919771d9c2b0cf2768c2c1749d5625a4b72d9e6990d98b43f3f4b8a503`
- `xml-versions/L7122-23-20190101.xml` : `9582b664e203dc4c47cdb65229fc36acd2294bb5059b7e693b5af36a7cbcb476`
- `xml-versions/L7122-24-20230311.xml` : `e2cd3d61020f798d50babfbf3671a3b4d2ba6d4ee4478c1de7baa544983854e9`
- `xml-versions/L7122-3-20191001.xml` : `b223baa424694d372eede24382289c51844542fb924f72e5222df5c8b62e4e8c`
- `xml-versions/L7122-4-20230101.xml` : `6d5c354d72ee21971bb7b0cc15e88d867e982fefa847ceac37e89da86c177a82`
- `xml-versions/L7122-5-20191001.xml` : `26c361cef7aacf70d1cfdffa35ed00d678866ac5dc39d26af1f28e25a66de046`
- `xml-versions/L7122-6-20191001.xml` : `09d0fa45e754c277cd786f4618847871bc0c9527bebb1bec9db90f5c49960aa8`
- `xml-versions/R1221-1-20170901.xml` : `5cd2183259a6a4e2452f16be2679bb8e3ae33834597186d789874be4c0075b6a`
- `xml-versions/R1221-2-20200101.xml` : `3db8f555bc6323daeea93170ee184d53fa7bbd423ede8015f6f6faa6d1700122`
- `xml-versions/R1221-26-20151029.xml` : `b00b7dfa47ca6fd6040ef15f69f45f675b609b3f1d49216513ae42743dcc8474`
- `xml-versions/R1221-3-20200101.xml` : `2dd33bc2eb5136b86f040d0502d8fbcbf7e91d23179d2cb802b34481b18bb2db`
- `xml-versions/R1221-34-20231101.xml` : `0aab626d5146ce960cffef0898546243fb6eed82f70913169bf015dd79e9fd81`
- `xml-versions/R1221-35-20231101.xml` : `243e95fdfdbaf24c176671eb6c12e1d0d3222bd9e7d78ef6239ab3ba1d64354e`
- `xml-versions/R1221-38-20231101.xml` : `9184b530e7bbb7053f73008efae77363a255306d9a3eab0caf8216d0a89cc670`
- `xml-versions/R1221-39-20231101.xml` : `cd139aeddcf756eb96b981a265aa40481f92e4de791af9f5db78bfeaf0ff3d1e`
- `xml-versions/R1221-4-20110801.xml` : `54e30454f53685baf39d6b053f35017348b61ace3263d601b37763f6a4e18c3e`
- `xml-versions/R1221-40-20231101.xml` : `e565d087b936e5fa64c98024d5e3975105e46a384a0533e39dc5820b7c9d0ef8`
- `xml-versions/R1234-1-20170927.xml` : `5f6ec8ee58567e51e4541862b0ce1ec8526ce26b0217bc726dab423914bc0de1`
- `xml-versions/R1234-2-20170927.xml` : `359d6afe6dad158feb91f7fbde85f0d87ee80a3a29203d9b2fc626ef3fc559a1`
- `xml-versions/R1234-4-20170927.xml` : `23e4613af99f2827dfb89f4d3ee1d5dfb4a7445d1b62165c4ae1988e78045f79`
- `xml-versions/R3141-4-20170101.xml` : `6f107f50e9f523fb662e08d957f95ddb0b9539cc4d1f1fa9e819e5008c99cf66`
- `xml-versions/R3243-1-20240101.xml` : `d885ac5f9d30d3457ecf4828b0cfa67d2776b7b3d4003f2f3e03192a95f783cc`
- `xml-versions/R3243-2-20240101.xml` : `22bb7943b3df0bf57df319725539696e51d019496c7c4d8a27ba1173abcef98b`
- `xml-versions/R3243-4-20080501.xml` : `73a8132040c386d8b129f9d86b1bbcc8e31ac93e4ad45bb4328c4d05d131d3a8`
- `xml-versions/R3243-5-20080501.xml` : `7f09b2c92709f3c274ac928c67263ebbaf99a65bc91c999d568c7fd6cf433d34`
- `xml-versions/R3243-6-20080501.xml` : `3c404dc02d36decb3d39fbb77dcd6d32076f82d5361f7d24bd1cfd22f352de6c`
- `xml-versions/R3252-2-20250101.xml` : `8e17f758690842b9cc5e770dc480e782a82a85f6a0dbe04fee20c0d73ea1f881`
- `xml-versions/R3252-2-20260101.xml` : `2971f128f30d46fe500fc3f9a17155edd50929d465efebf494d54eed349f4a75`
- `xml-versions/R3261-1-20090101.xml` : `906ae050bb8980e3267ac54147b815bd1dd9945d03bb22e0064b570102b9a0e3`
- `xml-versions/R3261-10-20090101.xml` : `a769056e978caea0d7e901ab50dcd7f9bb601daeb8d7790108451f3aabc05ab3`
- `xml-versions/R3261-11-20200511.xml` : `36308e5a4509ce251e8998a9a22b9daae430117381d007158ae42cee5822085a`
- `xml-versions/R3261-12-20200511.xml` : `7f79f1e9e5ac1427e3d1db8a19795490239f480269c7d1563665f2b84bd31463`
- `xml-versions/R3261-13-1-20211119.xml` : `a22faa16f9e214067d0026eb1aa1329e83b7830319b78c0c4ae71c854a2f9b45`
- `xml-versions/R3261-13-2-20200511.xml` : `4d5d5a6b0b2a18787cce4dba059d9e02063e56dcf3cd834ebce567ad53c6bd98`
- `xml-versions/R3261-13-20200511.xml` : `e21dd069afca34d5358e1c194f03c6067fb78f6ccd5bbaa341c50a8e2e0a1759`
- `xml-versions/R3261-2-20090101.xml` : `d84c67a8690a77f9afdaf3816a3a95f98c459eaf42efc00c35dd3423e193a555`
- `xml-versions/R3261-3-20090101.xml` : `dff6a86e947d244af6b9f81e692b2b3860c1b5fdb9cc1917f35edd1112d0b909`
- `xml-versions/R3261-4-20090101.xml` : `7949871997b489fb16a7de39ce6b1ad406182e936e00eac303bf2747341210ab`
- `xml-versions/R3261-5-20090101.xml` : `4d9b0eea0874a9763ef3f64ab46fd7a1e13ac370588c7b1da62db2938383d4e9`
- `xml-versions/R3261-6-20090101.xml` : `9f893b4a0f4d08df29720e7ada719cdde0f8c460078e94164d5698f01611de0e`
- `xml-versions/R3261-7-20090101.xml` : `891ef3de66c03c02d8c7090e8e47532bcd582bfb5b2eccbbdfa2f8587a609d05`
- `xml-versions/R3261-8-20090101.xml` : `9162b6cb52f07ca2fa962ce94577d11ff392325cc47443817959779b00f31cc3`
- `xml-versions/R3261-9-20090101.xml` : `b72569acc291195e2d0fd76191743a26d297b1f5548d4180b2ed9cc9599f017c`
- `xml-versions/R4624-10-20170101.xml` : `2f475752df5949ddf601e4f8c3721168fe8af8342814f8ed6f987ee68268aa02`
- `xml-versions/R4624-15-20170101.xml` : `a5137edd5d0ce667bdc6a00b929b1290af4bc438ba6a0ec3b96cc623888e021b`
- `xml-versions/R5122-1-20130701.xml` : `f210f286ba85c6c1a53d47118b407087aa4a63bebb9739d7687cfb7a734851be`
- `xml-versions/R5122-11-20201101.xml` : `f2ad5a07720f8236275397adaade7f89bdc89704b426d3d4bf009f6145acc69e`
- `xml-versions/R5122-18-20230101.xml` : `2f75f9ebec2ec0517a02b621b22941ffea6e9103e92a6bde0cea542fdab316d9`
- `xml-versions/R5122-19-20220227.xml` : `df2aefd686299bf50f09a6d3d283182b7f60da4ca4cc4e0a7ae67031799b776b`
- `xml-versions/R7122-12-20191001.xml` : `dba0617d846adac9ff073754a6d501bd8bc4831ebf9a79de41e99809383cbc91`
- `xml-versions/R7122-13-20191001.xml` : `a25b9e09da1f4d3dd1a03fcae5848e865920a39ecea906e4bd146a33f3aab014`
- `xml-versions/R7122-5-20191001.xml` : `4d4c2bcc91500cc67c36783845411439895802986b4cdce6dd2dc7e605a40f7a`
- `xml-versions/R7122-6-20191001.xml` : `f41272af5957ac573183811007d71f2fabd8bf62a99ce1480d6d979ca2641cbd`
