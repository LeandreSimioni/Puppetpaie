# Code de la sécurité sociale : le relevé LEGI

Les `articles-AAAAMMJJ.md`, `releve.json` et `xml/` de ce dossier sont **écrits par `paie releve-codes`** (`moissonner`, puis
`rapport`) depuis la base LEGI de la DILA ; ils ne se retouchent pas à la main. Les articles suivis sont la liste du texte
`securite-sociale` de `atelier/sources/paie/src/releve_codes/textes.rs`, où chaque domaine dit pourquoi il est là ; le dernier
relevé est le plus récent des `articles-*.md`. Ce fichier dit, par sujet ajouté depuis qu'il existe, ce qu'on en lit et où le
moteur s'en sert (les sujets plus anciens sont décrits dans les commentaires de `textes.rs` et dans les LISEZ-MOI des dossiers
qui les citent : `dfs/`, `plafond-intermittents/`, `majoration-caisses-conges/`…).

`xml-versions/` est écrit par le même relevé (`textes releve-codes moissonner`, après `--reconstruire` pour un
entrepôt construit avant qu'il les garde) : chaque version datée d'un article suivi, en vigueur ou non, sous le jour où elle
commence (`D241-7-20260615.xml`), et `releve.json` les liste sous `versions`. `xml/` porte toujours la dernière version ; un
barème d'une année cite celle de son année dans `xml-versions/` (le barème 2026 : `xml-versions/D241-7-20260615.xml`, la
version du 15/06/2026 au 11/11/2026 ; le SMIC de référence de la réduction générale daté du 01/01/2027 : `xml-versions/D241-7-20261111.xml`, issue du décret n° 2026-1037, qui vaut pour les périodes d’emploi à compter du 1er janvier 2027), et le test des sources vérifie qu'elle est en vigueur cette année-là.

## Le fonctionnaire engagé en plus de son emploi public (relevé du 22/12/2026)

`legifrance-css-D171-2-a-D171-17-20261222.pdf`/`.txt` : la section entière, imprimée de Légifrance par Léandre le 22/12/2026
(https://www.legifrance.gouv.fr/codes/section_lc/LEGITEXT000006073189/LEGISCTA000006172111/).

**Un fonctionnaire titulaire engagé par une compagnie de droit privé cotise comme les autres**, et la compagnie aussi :

- **D. 171-3, I** (en vigueur depuis le 19/07/2015, décret n° 2015-877) : ces travailleurs « sont affiliés, cotisent et
  bénéficient des prestations simultanément auprès de chacun des régimes de sécurité sociale dont relèvent leurs activités » ;
  **II** : leurs employeurs « cotisent simultanément à l'ensemble des régimes de sécurité sociale auxquels sont affiliés ces
  travailleurs ». D. 171-2 les désigne par R. 711-1, qui n'est pas déposé : que le fonctionnaire en soit se déduit de
  D. 171-11, qui l'en excepte pour un seul cas.
- **La retraite complémentaire** : l'accord Agirc-Arrco vaut pour « les salariés soumis à titre obligatoire à l'assurance
  vieillesse du régime général » (art. 1er, `../agirc-arrco/legifrance-ani-agirc-arrco-20171117-p001-053-20261119.txt`), donc
  pour lui (inférence depuis D. 171-3, I). L'ancienne règle (ni vieillesse salariale, ni part salariale de la complémentaire), que
  des pages du secteur citent encore sous D. 171-4, n'est plus dans cet article.
- **D. 171-11, la seule exception** : quand l'activité accessoire est « au service de l'Etat, d'un département, d'une commune ou
  d'un établissement public », « aucune cotisation n'est due », ni par l'employeur ni par l'intéressé. Elle ne vise pas une
  compagnie de droit privé ; le logiciel ne la calcule pas.
- **Le plafond** (D. 171-3, II, second alinéa) : il tient compte des rémunérations de tous les régimes, selon L. 242-3 (pas
  déposé), comme pour tout salarié qui a plusieurs employeurs.

**Où le moteur s'en sert** : nulle part, il n'y a rien de propre au fonctionnaire à calculer ; ce texte dit pourquoi aucune case
ne le demande.

## Les signalements d'événement de la DSN et leur délai (relevé du 15/10/2026)

`articles-20261015.md`, section « Les signalements d'evenement de la DSN et leur delai » (`xml/R133-13.xml`, `xml/R133-14.xml`,
versions en vigueur depuis le 01/07/2026).

- **R. 133-13, I** : l'employeur « déclare également les événements suivants […] survenus au cours du mois considéré : 1° Le
  début et la fin de l'arrêt de travail […] ; 2° La fin du contrat de travail ».
- **R. 133-14, II** : ces événements se déclarent « au plus tard en même temps que la déclaration sociale nominative relative au
  mois au cours duquel cet événement est survenu » ; « Toutefois, sont déclarés dans un délai fixé par arrêté […], qui ne peut
  excéder cinq jours ouvrés, la fin du contrat de travail ainsi que, **lorsque l'employeur n'est pas subrogé** dans les droits de
  l'assuré aux indemnités journalières, le début et la fin de l'arrêt de travail ». Exceptions : 1° aucune retenue pour l'arrêt
  sur le salaire du mois où il débute ; 2° les fins de CDD d'usage (3° de L. 1242-2 du code du travail), sauf demande du
  salarié. Le délai est celui de l'arrêté du 2 juillet 2013 (`../arrete-2013-delai-evenements-dsn/`) : cinq jours ouvrés.
- **R. 133-14, IV, 1° et 2°** : la DSN tient lieu de l'attestation de salaire (R. 323-10, R. 441-4) et de l'attestation employeur
  (R. 1234-9 du code du travail).

**Où le moteur s'en sert** : `atelier/sources/paie/src/obligations.rs` et `logiciel/donnees/obligations-base.json`
(`signalement_arret`, `signalement_reprise`, `signalement_fin_contrat`).

## La déclaration d'un accident du travail ou de trajet, et celle d'une maladie professionnelle (relevé du 15/10/2026)

`articles-20261015.md`, sections « La declaration d'un accident du travail ou de trajet » et « La declaration d'une maladie
professionnelle (par la victime) ».

- **L. 441-2** : « L'employeur ou l'un de ses préposés doit déclarer tout accident dont il a eu connaissance à la caisse primaire
  d'assurance maladie dont relève la victime selon des modalités et dans un délai déterminés. »
- **R. 441-3** : « dans les quarante-huit heures non compris les dimanches et jours fériés », « par tout moyen conférant date
  certaine à sa réception » ; son second alinéa (le délai ne court que du jour où l'employeur a été informé) vise certaines
  catégories de L. 311-3, accidentées hors des locaux — L. 311-3 n'est pas relevé : le moteur compte de toute façon depuis la
  connaissance de l'accident par la compagnie (L. 441-2), ce qui couvre ce cas.
- **L. 441-1 et R. 441-2** : la victime informe l'employeur « dans la journée où l'accident s'est produit ou au plus tard dans
  les vingt-quatre heures ».
- **R. 441-6** : les réserves motivées de l'employeur, « dans un délai de dix jours francs à compter de la date à laquelle il
  l'a effectuée » ; **R. 441-7** : la caisse statue en trente jours francs, ou enquête (réserves reçues).
- **L. 411-1 et L. 411-2** : l'accident de trajet « est également considéré comme accident du travail » (motif d'arrêt 04).
- **L. 441-4** : le registre des accidents bénins (sans arrêt ni soins) ; **L. 441-5** : la feuille d'accident que l'employeur
  délivre ; **R. 441-1** ; **R. 441-4** : l'attestation de salaire, que la DSN remplit (R. 133-14, IV).
- **L. 461-5 et R. 461-5** : la maladie professionnelle se déclare « par les soins de la victime », dans les quinze jours de la
  cessation du travail. **Le motif d'arrêt 05 n'appelle donc pas de déclaration de l'employeur.**

**Où le moteur s'en sert** : `atelier/sources/paie/src/obligations.rs` (`de_l_arret`) et `logiciel/donnees/obligations-base.json`
(`declaration_accident`, `declaration_maladie_professionnelle`). Ce que disent le service et le formulaire :
`../accident-du-travail/`.

## Le congé de deuil : ses indemnités journalières et l'attestation de salaire (relevé du 15/10/2026, lot « le deuil »)

`articles-20261015.md`, section « Le conge de deuil d'un enfant : ses indemnites journalieres et l'attestation de salaire »
(`xml/L331-9.xml`, `xml/D331-7.xml`, `xml/R323-10.xml`) ; domaine `conge_de_deuil` de `paie/src/releve_codes/textes.rs`.

- **L. 331-9** (version du 31/12/2025, loi n° 2025-1403) : « Lorsqu'il exerce son droit au congé prévu à l'article L. 3142-1-1
  du code du travail, l'assuré perçoit, pendant la durée du congé et selon les mêmes conditions de liquidation et de service,
  l'indemnité journalière mentionnée à l'article L. 331-3 » ; « L'employeur qui a maintenu le salaire de l'assuré en application
  de l'article L. 3142-2 du code du travail est **subrogé de plein droit** dans les droits de son salarié à l'indemnité
  journalière. »
- **D. 331-7** : l'indemnisation se fractionne comme le congé (D. 3142-1-1 du code du travail).
- **R. 323-10** : l'employeur établit « une attestation se rapportant aux payes effectuées pendant les périodes de référence »,
  adressée à la caisse « sous forme électronique, par l'employeur » ; elle porte, pour chaque paye, la période, les journées et
  heures, le montant et la date, la retenue d'assurances sociales, le numéro de cotisant et l'organisme. R. 133-14, IV dit que la
  DSN en tient lieu — **pas pour le deuil**, que la DSN « ne couvre pas à ce jour » (la page de net-entreprises,
  `../accident-du-travail/`). Que R. 323-10, écrit pour la maladie, serve le deuil est ce que dit cette page (« Deuil
  d'enfant ») : une **inférence** du côté du code, dite dans `obligations-base.json`.

**Où le moteur s'en sert** : `logiciel/donnees/obligations-base.json`, obligation `attestation_salaire` (`textes`, `a_avoir`,
`inferences`) ; `atelier/sources/paie/src/obligations.rs` (`de_l_arret`, route `attestation-declare`).

## La majoration de la réduction générale chez un employeur affilié à une caisse de congés (relevé du 29/10/2026)

`articles-20261029.md`, section « La reduction generale et les deductions forfaitaires pour frais professionnels »
(`xml/D241-10.xml`, version en vigueur depuis le 15/06/2026, issue du décret n° 2026-509 du 12/06/2026) ; domaine
`reduction_generale` de `textes/src/releve/codes/textes.rs`.

- **D. 241-10, I** : pour les salariés du IV de L. 241-13, « Coefficient = (T min + (T delta × [(1/2) × (3 × a × salaire minimum
  calculé pour un an / rémunération annuelle brute - 1)] P )) × b », les autres valeurs étant celles de D. 241-7.
- **D. 241-10, IV** : pour les salariés du 3° du IV de L. 241-13 (le paiement des congés mutualisé par une caisse de congés),
  « les valeurs a et b sont respectivement fixées à 1 et à 100/90 ».
- Avec **D. 241-7, II** (`xml/D241-7.xml`), qui arrondit « le résultat obtenu par application de cette formule » à quatre
  décimales : le coefficient majoré s'arrondit une fois, après la multiplication par b.

**Où le moteur s'en sert** : `atelier/sources/droit/src/reduction.rs` (`reduction_generale`, argument `caisse_conges`) et la
règle `reduction_generale.majoration_des_caisses` de `logiciel/donnees/bareme.json` ; le test de la règle est
`droit/tests/droit/reduction.rs`.

## L'effectif au sens de la sécurité sociale, et son décompte (relevé du 29/10/2026)

`articles-20261029.md`, section « L'effectif au sens de la securite sociale » (`xml/L130-1.xml`, `xml/R130-1.xml`, R. 130-1
en vigueur depuis le 02/01/2020).

- **L. 130-1, I** : l'effectif annuel est « la moyenne du nombre de personnes employées au cours de chacun des mois de
  l'année civile précédente » ; **II** : un seuil n'est franchi qu'après cinq années civiles consécutives.
- **L. 130-1, I, troisième alinéa** : l'année de création du premier emploi salarié, l'effectif est « l'effectif présent
  le dernier jour du mois au cours duquel a été réalisée cette première embauche » (`droit::effectif::effectif_au_jour`) ;
  pas une moyenne. INFÉRENCE : le prorata des jours du mois (R. 130-1, II, quatrième alinéa) n'a pas d'objet pour un seul
  jour ; le temps partiel s'y décompte comme ailleurs.
- **R. 130-1, I** : « les mois au cours desquels aucun salarié n'est employé » ne comptent pas dans la moyenne ;
  l'effectif se tronque au centième. INFÉRENCE : le mois où seuls travaillent des salariés exclus du décompte (un
  CDD de remplacement, un apprenti) compte dans la moyenne, à zéro. Le texte n'écarte que les mois où « aucun salarié
  n'est employé », et un salarié exclu du décompte est un salarié employé ; il ne dit pas ce cas en toutes lettres.
- **R. 130-1, II** : comptent les titulaires d'un contrat de travail, sauf les CDD qui remplacent un salarié absent
  (deuxième phrase du 2° de L. 1111-2 du code du travail) ; à temps plein, entièrement ; à temps partiel au sens de
  L. 3123-1, au rapport des horaires du contrat à la durée légale ou conventionnelle (dernier alinéa de L. 1111-2) ; chacun
  « à due proportion du nombre de jours du mois pendant lequel [il a] été employé ». Une quotité de référence nulle ne
  rapporte rien : le contrat ne se compte pas, et le refus le dit (`TempsDansLEffectif::partiel`). INFÉRENCE : le CDDU,
  que sa nature déclare « salarié non concerné » par la modalité du temps de travail (S21.G00.40.014 = 99), n'est pas à
  temps partiel au sens de L. 3123-1 (il n'a pas de durée contractuelle hebdomadaire, mensuelle ni annuelle à comparer à
  la durée légale, `../code-du-travail/articles-20261015.md`, L3123-1) : il compte entier, à due proportion des jours de
  son contrat (jamais de ses seuls jours travaillés).
- **R. 130-1, III** renvoie à L. 1111-3 du code du travail (1°, 2°, 4° et 6° : apprentis, CIE, CAE, professionnalisation),
  déposé dans `../code-du-travail/legifrance-code-du-travail-L1111-3-20261118.pdf` : ce que la DSN en déclare
  (S21.G00.40.008) s'applique ; ce que les paies reprises ne disent pas se dit dans la phrase de l'effectif proposé
  (`../code-du-travail/LISEZ-MOI.md`, « Ceux que l'effectif ne compte pas »).
- **R. 130-1, V** (le transfert des contrats, L. 1224-1) : ni appliqué ni lu d'une pièce reprise.

**Où le moteur s'en sert** : `atelier/sources/droit/src/effectif.rs` (`ContratDansLEffectif::de`, `effectif_du_mois`,
`effectif_au_jour`, `effectif_annuel`), la seule
règle, que lisent `atelier/sources/envois/src/organismes_simules.rs`, le compte rendu de nature 118 que le simulateur
rend à une compagnie fictive, depuis ses DSN, et `atelier/sources/engagement/src/effectif_repris.rs`, l'effectif que
« Pour démarrer » propose d'après les paies reprises d'un ancien logiciel ; `droit/src/contexte.rs` (`EffectifsParAnnee::atteint`) pour la règle
des cinq ans, et `EffectifsParAnnee::a_dire` pour les années qui manquent ; `routes/src/fiches.rs` (route `effectif`) pour
l'effectif qu'une compagnie venue d'un autre logiciel dit d'une année sans compte rendu 118, tronqué au centième (R. 130-1, I),
qu'un 118 de la même année remplace (`envois/src/releve_retours.rs`, `poser_effectif`).

## Le mode de tarification des AT/MP : D. 242-6-2 et D. 242-6-14 (relevé du 29/10/2026)

Domaine `atmp_tarification` de `textes/src/releve/codes/textes.rs`, relevé le 29/10/2026 (`textes releve-codes
moissonner`, puis `rapport`) : `articles-20261029.md`, section « Le mode de tarification des accidents du travail et
maladies professionnelles » ; `xml/D242-6-2.xml`, `xml/D242-6-14.xml`.

- **D. 242-6-2** (`LEGIARTI000034668407`, en vigueur depuis le 01/01/2018) : « Le mode de tarification est déterminé en
  fonction de l'effectif global de l'entreprise, tel que défini à l'article R. 130-1, que celle-ci comporte un ou plusieurs
  établissements : 1° La tarification collective est applicable aux entreprises dont l'effectif est inférieur à 20
  salariés ; 2° La tarification individuelle est applicable aux entreprises dont l'effectif est au moins égal à 150
  salariés ; 3° La tarification mixte est applicable aux entreprises dont l'effectif est au moins égal à 20 et inférieur à
  150. »
- **D. 242-6-14** (`LEGIARTI000006735892`, en vigueur depuis le 08/07/2010) : « I. - Les établissements exerçant une
  activité dont la liste est fixée par arrêté du ministre chargé de la sécurité sociale conservent un taux de cotisation
  collectif quel que soit leur effectif de salariés ou celui de l'entreprise dont ils relèvent. II. - Les travailleurs à
  domicile des entreprises constituent des établissements distincts auxquels sont applicables les taux collectifs. »

Ce qu'on en lit : l'arrêté annuel de tarification marque « TC » les activités du I (son article 5) ; pour elles, le taux
est le taux collectif de l'arrêté, quel que soit l'effectif. Hors « TC », sous 20 salariés (effectif de R. 130-1), le taux
est aussi collectif.

**Où le moteur s'en sert** : nulle part encore (déposés pour que la règle du taux AT/MP s'écrive dessus).

## Le taux AT/MP d'un établissement (relevé du 30/10/2026)

`articles-20261030.md`, section « Le mode de tarification des accidents du travail et maladies professionnelles »
(`xml/D242-6-1.xml`, `xml/D242-6-17.xml`, versions issues du décret n° 2026-951, en vigueur au 15/10/2026 et applicables aux
cotisations dues à compter de 2027 : `../tarification-atmp/`).

- **D. 242-6-1** : « Le taux de la cotisation due au titre des accidents du travail et des maladies professionnelles est
  déterminé par établissement » ; « Le classement d'un établissement dans une catégorie de risque est effectué en fonction de
  l'activité exercée » (la nomenclature et les modalités : arrêté du 17/10/1995, `../tarification-atmp/`).
- **D. 242-6-17** : un établissement nouvellement créé d'une entreprise en tarification collective, ou dans une catégorie de
  risque que l'entreprise n'avait pas, a les taux nets collectifs l'année de sa création et les deux années civiles
  suivantes (version du décret, cotisations de 2027 et après : le moteur ne s'en sert pas). **La version applicable aux
  cotisations jusqu'à 2026** (`xml-anterieur/D242-6-17.xml`, `LEGIARTI000022446511`, en vigueur du 01/01/2012 au
  15/10/2026, relevée le 30/10/2026 par `textes releve-codes comparer` dans l'archive globale LEGI) : « Les taux nets
  collectifs sont applicables aux établissements nouvellement créés durant l'année de leur création et les deux années
  civiles suivantes, quel que soit leur effectif ou celui de l'entreprise dont ils relèvent », sauf le taux unique d'une
  entreprise qui l'a choisi, et sauf un établissement issu d'un précédent (même activité, mêmes moyens, la moitié du
  personnel repris).

- **D. 242-6-15** (`xml/D242-6-15.xml`, version du même décret, cotisations de 2027 et après ; la version applicable
  jusqu'à 2026 : `xml-anterieur/D242-6-15.xml`, `LEGIARTI000028429426`, relevée le 30/10/2026) : « le taux net notifié ne
  peut varier d'une année sur l'autre ». Il ne dit pas que le taux notifié vaut pour une année : il le suppose. Que le taux
  d'un risque sans « TC » ne vaille que pour l'année de sa date est une **inférence** (l'arrêté est « pour l'année », la
  CARSAT notifie chaque année).

**Où le moteur s'en sert** : `droit/src/bareme.rs` (`taux_atmp_de_l_annee`, la même règle pour le siège et chaque
établissement, `surcharger`) : une ligne du taux vaut à partir de sa date ; celle d'un risque sans « TC » ne vaut pas
au-delà du 31 décembre de son année (l'inférence ci-dessus), et la paie demande la suivante. `droit/src/bareme.rs`
(`etablissement_neuf`, D. 242-6-17 de 2012) et `routes/src/atmp.rs` (`inscrire_l_arrete`) : un établissement
ouvert dans l'année ou les deux précédentes reçoit, jusqu'en 2026, le taux collectif de l'arrêté pour son risque (TC ou
non), inscrit à l'ouverture ; ce que l'article excepte se dit par le taux notifié, qui s'inscrit.
`routes/src/etablissements.rs` (`ecrire`) : la ligne d'un établissement dont le taux change se date à la date de
ce taux.

## La réduction de cotisations salariales des heures supplémentaires et complémentaires, et la déduction patronale (relevé du 02/11/2026, lot LONG7)

Domaine `heures_supplementaires` de `textes/src/releve/codes/textes.rs` : L241-17 (la réduction, son taux par
décret, son imputation sur la vieillesse de L241-3 et sa limite), L241-18 et L241-18-1 (la déduction forfaitaire patronale
par heure supplémentaire, sous vingt salariés et à partir de vingt), D241-21 (le taux : la somme des taux de vieillesse à la
charge du salarié, au plus 11,31 %), D241-22, D241-24 (1,50 € et 0,50 €), D241-25 ; D241-23 et D241-26 n'ont plus de
version en vigueur (le relevé les dit périmés : retirés de la liste). D241-7, IV (déjà relevé) majore le SMIC de la
réduction générale des heures supplémentaires et complémentaires. Texte dans `articles-20261102.md`, avec la page du BOSS
(`../boss/boss-heures-supplementaires-20260601.txt`). **Où le moteur s'en sert** : `logiciel/donnees/permanents-base.json`
(`heures_en_plus`), `atelier/sources/droit/src/heures_en_plus.rs`, `atelier/sources/engagement/src/heures_en_plus.rs`
(`apres_les_cotisations`) ; la DSN (codes 114 et 021, CTP 003 et 004) dans `atelier/sources/declarations/src/dsn.rs`.

## Les indemnités journalières, la subrogation et leur CSG (relevé du 02/11/2026)

`articles-20261102.md`, sections « Les indemnites journalieres et la subrogation de l'employeur » et « La CSG des revenus
de remplacement » (`xml/L321-1.xml` … `xml/R433-3.xml`, `xml/L136-1-2.xml`, `xml/L136-8.xml`).

- **L323-1, R323-1, 1°** : l'indemnité journalière est « due pour chaque jour ouvrable ou non », à partir du « quatrième
  jour de l'incapacité de travail ». **L433-1** : celle d'un accident du travail, dès « le premier jour qui suit l'arrêt du
  travail consécutif à l'accident » (la journée de l'accident est « intégralement à la charge de l'employeur ») ;
  **R433-1** et **R433-3** : 60 % du salaire journalier, puis 80 % « à partir du vingt-neuvième jour ».
- **L323-4, R323-4, R323-5, R323-9** (R323-9 relevé le 03/11/2026, `articles-20261103.md`) : son montant, la moitié de
  1/91,25 des trois dernières paies d'un salaire réglé mensuellement, chacune dans la limite de 1,4 SMIC du mois, et au
  plus 1/730 du plafond annuel. Le moteur le **propose** sur l'arrêt d'une maladie avant le relevé de la caisse
  (`maintien::ij_de_principe`) ; la personne le garde ou le corrige au relevé.
- **L433-2, R433-1 à R433-4** (L433-2, R433-2, R433-4 relevés le 03/11/2026) : l'accident du travail, 60 % puis 80 % de la
  paie du mois précédent / 30,42, plafonnée à 0,226 % du plafond annuel (R433-2, version du 02/10/2026 ; Ameli dit le
  plafond valoir pour les accidents survenus à compter du 1er novembre 2026 et donne les maxima, 65,17 et 86,90 €,
  `../accident-du-travail/ameli-reglementation-atmp-1er-novembre-2026-20261030.md`), et l'indemnité au plus le gain
  journalier net du taux forfaitaire de R331-5 (relevé le 03/11/2026), fixé à 21 % (`../arrete-2013-taux-forfaitaire-r331-5/`). Le moteur le
  **propose** pour un accident du travail ou de trajet, ou une maladie professionnelle, survenu depuis le 1er novembre 2026
  (L461-1, relevé le 03/11/2026 : la date de la première constatation médicale vaut date de l'accident ; `maintien::ij_de_principe`) ;
  pas pour un accident d'avant (la version d'avant de R433-2 n'est pas déposée).
- **R323-11** : l'employeur qui maintient le salaire en totalité est « subrogé de plein droit » ; en partie, il l'est à
  condition que le salaire maintenu soit au moins égal aux indemnités.
- **R331-5** : l'indemnité d'un jour de maternité se tire des trois dernières paies (R323-4), chacune dans la limite du plafond
  mensuel, moins 21 % ; R323-11 s'y applique, donc la subrogation (`maintien::ij_de_principe`, et le maintien de la 1285).
  **L331-9** : l'indemnité du deuil d'un enfant suit les mêmes règles, et l'employeur qui a maintenu le salaire est subrogé de
  plein droit (`droit::maintien::legal`).
- **L136-8, II, 1°, b** : la CSG des indemnités journalières est de 6,2 %, dans la version en vigueur (`xml/L136-8.xml`,
  du 27/06/2026 ; la même, imprimée de Légifrance par Léandre le 03/11/2026 : `legifrance-css-L136-8-20260627.pdf`/`.txt`)
  comme dans les deux versions de 2025 (`xml-anterieur/L136-8-20201216.xml`, en vigueur du 16/12/2020 au 01/07/2025, et
  `xml-anterieur/L136-8-20250701.xml`, du 01/07/2025 au 31/12/2025 ; LEGIARTI000042683546 et …051287395, relevées dans la
  livraison LEGI du 02/01/2026, qui les republie avec leur date de fin ; la seconde aussi imprimée de Légifrance par Léandre,
  `legifrance-css-L136-8-20250701.pdf`/`.txt`). Entre les deux, seul le I, 3° change (6,2 % puis 7,2 % pour la contribution
  de L136-7-1, art. 32 de la loi n° 2025-199, en vigueur le 01/07/2025) : le II, 1°, b ne bouge pas. La CRDS de 0,5 % :
  `../ordonnance-96-50-crds/`.

**Où le moteur s'en sert** : `atelier/sources/engagement/src/maintien.rs` (les jours que la caisse indemnise, la subrogation),
`logiciel/donnees/permanents-base.json` (section `indemnites_journalieres`).

## Le forfait mobilités durables hors de l'assiette de la CSG : L. 136-1-1, III, 4°, e (lu le 01/12/2026)

Dans l'entrepot (`../legi-entrepot/articles.jsonl.gz`, clé `securite-sociale` / `L136-1-1`, version en vigueur depuis
le 22/10/2026) : ne sont pas dans l'assiette de la CSG l'avantage de la prise en charge de L. 3261-3 du code du travail
« et des frais mentionnés à l'article L. 3261-3-1 du même code, dans les limites fixées par décret ». Le décret n'est pas
déposé ; la limite que le moteur prend est celle du CGI (art. 81, 19° ter, b) et du BOSS (Frais professionnels,
§ 1130, 1140), qui convergent (600 € par an ; 900 € avec l'abonnement).

**Où le moteur s'en sert** : le `fondement` de la rubrique `forfait_mobilites_durables`
(`logiciel/donnees/rubriques-base.json`) ; celui-ci et celui d'`abonnement_transport` citent l'article dans le relevé
`articles-20261110.md` (L136-1-1, `LEGIARTI000055004433`), avec son nom et son lien sur Légifrance.

## Le « i » des rubriques : ce que chacune paie (02/12/2026, lot « i »)

Du relevé `articles-20261110.md`, cité avec son article de Legifrance (`legifrance`, code `securite-sociale`) : L321-1 (l'incapacité de travail que la caisse indemnise, et les indemnités journalières qu'elle verse :
`absence_maladie`, `ijss_brutes`), L411-1 (l'accident du travail : `absence_accident_travail`), L411-2 (l'accident de
trajet : `absence_accident_trajet`), L461-1 (la maladie professionnelle : `absence_maladie_professionnelle`) ; L136-1-1
(`articles-20261110.md`, `LEGIARTI000055004433`) : `abonnement_transport`, `forfait_mobilites_durables`.

**Où le moteur s'en sert** : le `fondement` de ces rubriques dans `logiciel/donnees/rubriques-base.json`, que la route
`etat` rend sous le « i » de leur ligne ; aucun calcul ne le lit.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `articles-20260919.md` : `b5e15225c72f130ae44b26bafc47756756a827793545c1290f266ea350acee01`
- `articles-20260921.md` : `a62c1dfd90be51b251f2126afbdbe4596d652851c361d200cf5a566e21631059`
- `articles-20260923.md` : `a580ef7b491b6bdb8cef68417edcff847b414662c3054b605245b559a1bb64eb`
- `articles-20260924.md` : `f932002f82b3a766c35f7394e786b4f9baf39378768f490cf644b845b3392d33`
- `articles-20261010.md` : `e460aa722f7c392d3a9913304509be5be4f794633c84c675f61d556bdef38b36`
- `articles-20261011.md` : `5b8b8995e1102d28fba34709803add331c9b2d05e027ee40acfba4511fb39210`
- `articles-20261013.md` : `aef1ff5ed8a5ccfa6a793d7d2030ad81d3bd428d469dbb0d86b10f8ea19e7b9c`
- `articles-20261015.md` : `decf70df79a023937f249e3a649b1aea907f2a05495c54a7f6e83581960d914f`
- `articles-20261029.md` : `9c06fddb37bb511de2c022201ca27d033f88d8c0f19a56ddc9e22589d35d9e4e`
- `articles-20261030.md` : `1370db390e43d004c0197cef39d94d638e978feb9c63150fe5738a0ec9034c90`
- `articles-20261102.md` : `dcf9b7b7164a77dc8d4203799ed77f425d80279216edd3f17fefdaf1df438027`
- `articles-20261103.md` : `7618ce7c13dd17df9585ded4a8147405f2670d69858d4dcaec304d737fc4b57b`
- `articles-20261110.md` : `ec305c16ca578a0ce714273d5558a151dde47467a66461c8d164182d308cf206`
- `articles-20261202.md` : `7c773ed13e2b3e8cf2290ab0bc4b4dd6355a16266b117df34e867f259fbbd098`
- `articles-20261203.md` : `bf41f8a52dd2dc808ac17077d2415539283ab3c666a585612980be20da70c1f6`
- `legifrance-css-D171-2-a-D171-17-20261222.pdf` : `57395cfa55ef35aaa35799fb09618ac7d9ac905aedfb5cf509869911ac89f852`
- `legifrance-css-D171-2-a-D171-17-20261222.txt` : `fe5fa880059cf72fa090dcfd6044812e6068275c942a0b2c7b1dc216b839cf58`
- `legifrance-css-L136-8-20250701.pdf` : `c00cfb281af77488f3f6976b41cc032a891e69ba0d317535f7714e77a4e01b71`
- `legifrance-css-L136-8-20250701.txt` : `97c02bc78eb90335bfbfd7d03889ec873b24c227f8b040cb45286255e384ad1e`
- `legifrance-css-L136-8-20260627.pdf` : `1f8d636b432bab0a9f96659d3c986d21e33bcb9abe9a64d469d5902b7722c627`
- `legifrance-css-L136-8-20260627.txt` : `75dd8f1c2405b0f6c156dcd185a73a0ebbc1f3f20da16e4792e7e4b54da5fb83`
- `releve.json` : `ddf25466919d0dc956e48076bd8e2940a97fd4fc557b47fb64231ee8e75d4d6d`
- `xml/D171-11.xml` : `72609bad3b7d08cb04ee2ab77b20fc3e060139a8ac41db56eb7bf89f85a62741`
- `xml/D171-3.xml` : `0621b4e9b6ba4051fa4238a581ea92369cd826d214d291a5cad3a9a56ba1e4da`
- `xml/D241-1-2.xml` : `daeb8f11eb5320c82ea61e1a3555069eb2d1549dd51881306ff8fb7efdbc73cb`
- `xml/D241-10.xml` : `a0e6a9d170c220cbfcc97773a22caacd6ae9cb1b8b056080586df338fdee3cc1`
- `xml/D241-21.xml` : `e909234c7195bb9192381322628a32901e95864ffed79a3037473c9dab4a3c41`
- `xml/D241-22.xml` : `120bf2e0cf7385962c153094cffeff08cffe1976207efc44e54808c0281a358d`
- `xml/D241-24.xml` : `e118ec1d73138729fde4e4e506caa4d058a2226562bd137c776d161f9ed81e73`
- `xml/D241-25.xml` : `22acaf6d2733420de30e8c1744ccb5bc932b1d8f86b218fdcfc63d685799c025`
- `xml/D241-3-1.xml` : `cd398b8c0d11cb7fefc7f89229a8fa13d2f0b7efba87cb7823cce418e578de6e`
- `xml/D241-3-2.xml` : `a3969527a54e241c52ca6975bc1a8fb582651ddb9d6108fe1ac5f1bab9708ef1`
- `xml/D241-7.xml` : `21759d83e802e9fff440dd895b450ecda97fd07a95628625a78f1d3892473f1a`
- `xml/D242-1.xml` : `67220bf2d4251968bc283f65bfba32610474877bc0b9b81a16ba45208764d14b`
- `xml/D242-17.xml` : `42a1615e67fba5c8276a12ce400deef3acc3be16cae0031fba9c5e323926c781`
- `xml/D242-18.xml` : `3cce1e93f9920a22ab715fa4836a5b6c5f989593928dcd44e5060e24f6ad3bc4`
- `xml/D242-19.xml` : `b4fe7db5c412a24e2c099eede68a6ec95893066a5b36b1fdedafa6eaf76c6551`
- `xml/D242-3.xml` : `b50db66c51c18771702883b37c355ae752bae5b238b1de77215a143e42e171c5`
- `xml/D242-4.xml` : `169637e3ada36ab646a0e9031d7fb34a7326a08430aeeeb37be11ad64b298fda`
- `xml/D242-6-1.xml` : `50fc220ee4f2223e29dad81ef7fd30a3db0a227e6d860cc0c393b904c23cf853`
- `xml/D242-6-14.xml` : `5af322b4e2c67294a10c75ab72e94a8a45d8ece24692864a093e0d938393a7ed`
- `xml/D242-6-15.xml` : `732dc87f93aa792292d40d9cac308f2292c6b76c8dc26b5f7a3eb408bf6afac9`
- `xml/D242-6-17.xml` : `e829356f6e1ef145df489d3f7618b175824fe2495c941260b0184f411d03da03`
- `xml/D242-6-2.xml` : `c5c217186544ce99b71c6ee758586df9ca0ae42eb221b0c468f5e21c80bc24c9`
- `xml/D243-0-2.xml` : `7c27eff1591dba2898efe0889099b63c383ab018788998a1a65e7557e71d0fad`
- `xml/D243-0-3.xml` : `95f17d387045b76ab04a601c5058ebde49b4b9465ed17efb02d0896d872ad3a1`
- `xml/D331-7.xml` : `df043506bd946bc3c1e3bda9aa3e2199f1d1cdcd2751b4a8e866aa4b60952ad3`
- `xml/D911-1.xml` : `4cdb07a07326c4f12e51b9131e7ce7b395b6450473295881cc4376c0baf1a3ef`
- `xml/D911-2.xml` : `a34d71d9f435b6e9a0e4df283b7a92de31c53c5d13a0df76cd8aad2c31ea515e`
- `xml/D911-3.xml` : `974bd2127148be5c2acabf5495b0109a2b6092efe3f1fbef6b18d77353ab69fc`
- `xml/D911-4.xml` : `6ebbcc525be0461845c8aa024876bde7d885d1d8c23b9184c3b28eeb8dc696f8`
- `xml/D911-5.xml` : `a0d4ee186143cc7a31fab2fdddc216e03a47947970b728f55f6e46f892c10aec`
- `xml/D911-6.xml` : `05bd99cf6aff1fbe09e955d977af46ffcafe6e881a425dfc9be45f12ba4192f5`
- `xml/D911-7.xml` : `13c0c80d58f7f4ece554c0a12735c9225dfaed988fd31bcb8a2cf924961cf017`
- `xml/D911-8.xml` : `e27de776158b390865fe0e3077c9a6f05173715a33a4130b4e2aba1e8e4b05b5`
- `xml/L130-1.xml` : `8fbbc15ebf7e25287491ac8c6a23c59966cd502e72afa672b2619c2df7adb3e6`
- `xml/L131-9.xml` : `4a22f68f0b8e3c8e9097315308e680f604325f0ca02fbf3ba6cf14068a7dac9a`
- `xml/L133-10.xml` : `d4479e9b9e3d99862125c21f567eb7b3861400ed10e4cf7c982561780a9ee05d`
- `xml/L133-5-3-1.xml` : `fd7568f2ee62a07948148233d43aa601a0abc41105021a424f1683f28b519413`
- `xml/L133-5-3.xml` : `3d62877956e12e25add7032424e91640dad67c3d3c77a7d1b41a0aa8983a663d`
- `xml/L133-5-4.xml` : `1e3ef057313587a7f4a97af7fb1d5c2b6bb69ebad8a1d2a549e27b4c9445b5a8`
- `xml/L136-1-1.xml` : `b2e746dd1fd7f4b5333bc90cd078294a2e123c1141bdcd07d5f395d90bc12fe6`
- `xml/L136-1-2.xml` : `8ad74c26c15ad0ede69793eac07c6b3f40587460d5647fe4a9a6ecf1a763d433`
- `xml/L136-2.xml` : `6e84db1b8828a450b08bd02cc7c09f5dbf87fa444e873d270fbad39bac5f0c05`
- `xml/L136-8.xml` : `b1192c6c3659eb16c7fff0eb8537fd79b980f77a956dd465aa4ec35b194846ab`
- `xml/L137-12.xml` : `3e58ad5ce2392f60e1b6211bb75fba0dd5902fbd6dadd5058f351ab99a91845b`
- `xml/L137-15.xml` : `484d59ea3b072eed01311e892439341b0c7b2623a84c8eee8dc7500d3422c5fc`
- `xml/L137-16.xml` : `d7b4c6248ffd81b2ecacc59c9c483b6577b5bed0762e845ad303b5884804d382`
- `xml/L161-17-2.xml` : `22098be08643f8e1f5567d9b1c8523ceddd610a0665d9d632135997e74dd2d8f`
- `xml/L161-8.xml` : `dc6793d359383d482299a976d722e6c39d2062d15675b91e5670c732dae85bd7`
- `xml/L241-13.xml` : `906c1489ebbdcd796d8421ab3afb781ed770fd2659e977196135797ea144806b`
- `xml/L241-17.xml` : `9ce3b972cdbfb62be90ac7017fd3650e6f82bc5967276f066f930b9f0a51e6ce`
- `xml/L241-18-1.xml` : `e132f8df8279a758dacad4ebcf0c858d7c5df5c4730c0d1f4572e0c0044c3556`
- `xml/L241-18.xml` : `4c284d5de59c142da81544521eb5511ddbfef5341301c1b432b987c1b09e2bc0`
- `xml/L241-2-1.xml` : `c1be8ff3e834d4ea2376d0ee5f1d22197aa57c196bb55f527a67d08a785aec45`
- `xml/L241-2.xml` : `46b15148ce05b12debab0ee33712cd76354b9ffce7a1c2ecb130ae9f5b6eec26`
- `xml/L241-3.xml` : `86385f1b33cb5195f98db22aa4cd57c0e339ac539f7cf8b2c9b7c5a3fdf9e101`
- `xml/L241-6-1.xml` : `eda420a946b89fdf30dfe7784b162a8d2ef2cc50cdf69dbc0c12ecc37b346f13`
- `xml/L241-6.xml` : `290d3d2c7f4e8fcd229e03338437baf276cd9849c4f86cb8d6b04f425bdd3a0c`
- `xml/L242-1.xml` : `3f5b7d4c0437200c7158097621e50a9f895382ac6214e388b177c8f89fd0e705`
- `xml/L242-10.xml` : `60a9f4bf7fb2ade57e677026e22157e7d09120edb136dedd646ce10c4ea459f3`
- `xml/L242-13.xml` : `47d34f860fd3625616b907066a55ea06cb24110c5ee0bb66bfc78aac700658f7`
- `xml/L242-5.xml` : `07ab386684b88fc219a90486f81b18e86b2883550a534daafa7c5eeea009f6e6`
- `xml/L242-8.xml` : `47b5e90dce23f78e5ee17222617d7d5047653bd41baef57e597323d109f7456b`
- `xml/L243-1-3.xml` : `8a1777ff85bb9f3b52763131b277eb60a08a2b30a2ba2d3b1688bcb3908be454`
- `xml/L311-5.xml` : `24ee66929e130ad6b5a0f4ba4ec9333b05fbe7ba3d1f6e0e3d376a37a95e9d68`
- `xml/L313-1.xml` : `712c2c849a5e2b186975e0d7fc1c9f98973b8562900008fae5dd43ca860d646f`
- `xml/L321-1.xml` : `5c6650eadf1d58b9b115d520efbee0658df51f00d4408ed189b22f2c997acd40`
- `xml/L323-1.xml` : `f339717713c1ad57358165606352d6047f5455596537997b543d7e7ab0a06bef`
- `xml/L323-4.xml` : `0f4199ed507e2ad9702a9e49fec0e6b72b16842c01609c317360a5ceabef123e`
- `xml/L331-3.xml` : `eb393d5684e1c35c81fb9dcafe0c08c8a7d66cc48358defe825fb4cd81015151`
- `xml/L331-4.xml` : `d65b9a253e2bc9a0d140cd05621cefcfd5a436d1b76d08d6c1156abfef6bbd8b`
- `xml/L331-5.xml` : `81cc839307f679916eb252f8d89f32e03d28ffc83457d36b49647f1cd9b94ab7`
- `xml/L331-9.xml` : `3c18c4e4fd05ea59c0dc64d2c7cb90e3517081ebabb1368337d25e55e15a4204`
- `xml/L351-1.xml` : `83180abaf071b2009c7410028f5be6cc9b4b7bd2dcdc5e9c4f3f5e5d3935f19b`
- `xml/L351-8.xml` : `ca86fd0e3a864318360c7128b4acee02893cb93ebc33c42861eb956f6d1a5fd2`
- `xml/L411-1.xml` : `f818f30b2ff76c954109870bde0a6800265c67764c7f40da80204536cc590bb1`
- `xml/L411-2.xml` : `f84c14668fb64023ffe8b698553c36c609ef416c5c809f71de61db62e8c6930a`
- `xml/L433-1.xml` : `afbf14a328d7f3d4b44b1082d7d6878e9f6ea578cf6af9568fbfae6dd12439d0`
- `xml/L433-2.xml` : `8aa4f9df8197d845f70c9ba5a7ec6e692865735aa1344e8d5fa53465569559db`
- `xml/L441-1.xml` : `a0de00d5b58d7be97dcadb78b91ea9847de4bd4d29896b9fbd32fcae079da10d`
- `xml/L441-2.xml` : `e6e5f60feea5de06856784499849d48d5aa2c5fd142c30184bf9a2dec3361ded`
- `xml/L441-4.xml` : `a34a09941b8c55006f2d21e6992058af147cd5cf3afdcd9112817566225dde4f`
- `xml/L441-5.xml` : `4017c53e693acca690a87a0f520b56e73f6943ef681c68623600eb6c4d709427`
- `xml/L461-1.xml` : `70755ed1c3078c6f38a6bbfea848c3723788163cae9e5fb1f28b1e6f2c31c6c4`
- `xml/L461-5.xml` : `ac6343dcee445034fe96e72c893ca52f7d8683e7d7157a13d9a4af72d3a9f123`
- `xml/L911-1.xml` : `01e010704e8c59b2f3b664de9acb8e42e9510d28906450025f4a8c2079d82d8c`
- `xml/L911-2.xml` : `8a9f53608511e2a885aaed1aee4c02ba88d52779dae7fb9c2d8009dd04a15b25`
- `xml/L911-7.xml` : `507c7f02226c7c48c9da6005be2fc1ea1a09f0a50988d42b46921ac541e23cad`
- `xml/L911-8.xml` : `6a9f6fc341a5dc24aaddf69116dfabf42e99b14b2a4909a561573ef0fa68c0eb`
- `xml/R130-1.xml` : `fcd1f1b8a8af34dac2d24a39181b09f1b37f5bea1217d33252a21a1b05dca8d0`
- `xml/R133-13.xml` : `d9cac05571560b6632904718be927b00e5f1c6b6a7ea0730aa1ad683748c6ffc`
- `xml/R133-14.xml` : `d4b4d26be6d1352515da2e45d35ec6bebf628204cea7d2e6ce31c323d90e2930`
- `xml/R161-3.xml` : `4b4daa8d1c63f875489b8f792c68e4ae937af4ad6fad0dad4094918910ac2498`
- `xml/R242-1-1.xml` : `84b44293be8660c43295d22fe7360bcb98c16975faef938ea61198eb8029fa34`
- `xml/R242-1-2.xml` : `3b17d327e70b150cdea0cd83e584ce1151264150ccf31486a93fda700ead9156`
- `xml/R242-1-3.xml` : `3e55cc09005693df8ec03300491d1e05ea956c88290ecabfc702a05739be59df`
- `xml/R242-1-4.xml` : `0ba7c0aa27cfda49c8bb1554c4982cf24bc16b9e2051173ed9bbcdf12264ade1`
- `xml/R242-1-5.xml` : `8925e3e0f25c2b46cd975e4f568fbacf2f79c0739a6799c77806fc08e1c794c3`
- `xml/R242-1-6.xml` : `7ab634081068bcc0c8452b5c71c84821d585b3708a08e6f32470341a9462a261`
- `xml/R242-1.xml` : `752086de826b98d50e7bbc405aa48856bf8520a486d7c35cd8130112399d768b`
- `xml/R242-2.xml` : `39986878cb3f02e1aa76b18086053e226cf5e2d4e13ad9efeb30e7a549b620c8`
- `xml/R243-6.xml` : `016ef94c6fabec0942ff2ad48522a6a2fc8457aa2b52ee426a16c554ddf5cf25`
- `xml/R311-1.xml` : `dcc0f69e82f06db3a628e026b0ce46ac2fb50978b3616f0d612813ad0e25ff99`
- `xml/R313-1.xml` : `602c8c40e762f0e4b04990249eec0567885bab84996feec327a6e8538f3cbb04`
- `xml/R313-3.xml` : `41ad8e9789d1ad8810eb67c953b1670f8e9abe3e2ab65a409042af585ba70c86`
- `xml/R313-4.xml` : `59741674c9924e939a13baa346dccaf187984756d6dbaa8cab4916b0b59d00e5`
- `xml/R313-5.xml` : `fb78cb0392b149ab95855f5bb5835341c45b4c2bc405e57665aeb4d69409a285`
- `xml/R313-6.xml` : `b5f3d792c1c4dc03c33bd3e45e5e28285463ff71451b9e90c6b80c4be0e2f563`
- `xml/R313-7.xml` : `41779b6da6e48260589cbc4746613d1e8f89731c1949e7ebdb41285dba7f9029`
- `xml/R313-8.xml` : `2883bddc6c79cb841386de9c0480dc51491a11436120382e45a5a79691599903`
- `xml/R313-9.xml` : `f115657ae7b931d9fc981972dafeb4bd441ed8cb7dae16891a020c3057d49e8e`
- `xml/R323-1.xml` : `c76d572baeeb6d3dd93903fb884201303e7dc8213771fb929ee2adcc951c7785`
- `xml/R323-10.xml` : `4291d92ccfb6fd6e60e1e5890017e417e5d03aed82785a0e6e0b4bb2b768458c`
- `xml/R323-11.xml` : `ab80c24ba8bc08124ed875fd84d60676662734b38e434a243e10f5e0ce3147a2`
- `xml/R323-4.xml` : `d3965f539a99d483443244af1ec6833f418bac919c95aaf8ad7f0791488a44ae`
- `xml/R323-5.xml` : `b88d1ad11686d4ddc46161838713a5eda9ba5410b1e495c011bcff1518407a69`
- `xml/R323-7.xml` : `a72f24c771012e2b9ad692e607ebd5720bb1ab116480cd1417619421981ba61d`
- `xml/R323-8.xml` : `3c30775f2af612b28b18ae702266c2ed7de194cd5e655d745fbb2e4da83ad2fe`
- `xml/R323-9.xml` : `983724ef279db7f06c4455150b6d4f25c29d69822376685010a03cb033de1f95`
- `xml/R331-5.xml` : `7673f43fc711ef4d32341e22734c02e0d3382f4772e6c8df334b432c75d97789`
- `xml/R331-6.xml` : `b060911bd0a97a4b3c1ef4a2fafd038dbf65bdba771f655d3c6f63c51e548397`
- `xml/R331-7.xml` : `fd9f7cda5a6770a78edfe499595cba0c44387e5b26a006d659e09c0a4e921cdb`
- `xml/R433-1.xml` : `423eed05818feaf8ec5ad6791a8a53b71248bab5d6d74ad7a95ce01208a85f30`
- `xml/R433-2.xml` : `88e9180016938e55882a0e1a2ad074b81c4a0bbdc338618432e8db1596448ba8`
- `xml/R433-3.xml` : `da924e24eef597cc0bd5286def7b88c0abf2b59308ba66d2ad1705b0fdd206e6`
- `xml/R433-4.xml` : `d5dbb23f7905fca67202b8167fd1998e3d8f55a1deeae6e855f7dd0cf049b9cd`
- `xml/R441-1.xml` : `0ba4bfdceb2928fdd08fda243e6d3e8c2ffac5b45e768b2ba9b03f88fca9ec6b`
- `xml/R441-2.xml` : `90c976ed16e64763722b955635ef2f6c59793a13b2f59b86128ca01ef1b2b5db`
- `xml/R441-3.xml` : `0962a8e429c27d00f5a9e8c70ce0fab4f02ad6a84415c50b1877d83f95a45941`
- `xml/R441-4.xml` : `00a9e5ed74fc1d208954b54b3888e968b040912785b2234a36481fdca99377a1`
- `xml/R441-6.xml` : `cff284f17fb98127a4c5b5d663a7880b3782781b8256d63a2d470b57a329ee7c`
- `xml/R441-7.xml` : `df5613aa51afc9e888bdbdef0443103166509c4e568c415082f77f9d5b46b2eb`
- `xml/R461-5.xml` : `10a2a30cc087ee59c17be072b9d58c04bf7c1d83f33723d50637ccef3f168f10`
- `xml/R844-1.xml` : `9162a2f14d42c08f827a35800a4df27ee7d3572dadfffb9763400ff924f5465e`
- `xml-anterieur/D241-7.xml` : `b5ad91c8acb7b6f2e283f30eeb1dccce86565d2520c81815e020163420521a84`
- `xml-anterieur/D242-6-15.xml` : `1c7d2a3ce4c0f6862c258b1bb420ac7af4e7c2d8dc1512670153e5c4cf4552fd`
- `xml-anterieur/D242-6-17.xml` : `db854fe741d9cddf09220cd1a8dcf3420c16ef9e17378bf9e57c8b6c490569e3`
- `xml-anterieur/L136-1-1.xml` : `bcd33f519488f8de0e20ce20271cae3d8c2438beef71c97c982e4cac676131c3`
- `xml-anterieur/L136-8-20201216.xml` : `0248ca93171c920827fb0dd98d18412a6da9d89fe57f8128c7779aa998d37a1d`
- `xml-anterieur/L136-8-20250701.xml` : `582acbe8dff1a6fe3abbc6853d30ae79b34b3451cb8b00aa458012b96f3de541`
- `xml-anterieur/L137-12.xml` : `ca1848b99a00afc5455d141a676e7d9fcd9803e9854f49b74798ac765c7bd5bd`
- `xml-anterieur/L161-17-2.xml` : `111fd29f2814dae3fae89abcc9bd070d5305e39dd4adad9bc829873296c66dff`
- `xml-anterieur/L241-13.xml` : `70053b82368837c7ed1d1dbd6c24862828dad9ba9878aae2790fbe5b814560f3`
- `xml-anterieur/L242-1.xml` : `01cf84ddf8d1e127229fbe83a467936d36045a23c6ae19a5f1a92ef3edc474a4`
- `xml-anterieur/R844-1.xml` : `1930dfb7c5439caedab36f3b9b62df12d72fa51ef3936ad7c7de376ead075039`
- `xml-versions/D171-11-20150719.xml` : `72609bad3b7d08cb04ee2ab77b20fc3e060139a8ac41db56eb7bf89f85a62741`
- `xml-versions/D171-3-20150719.xml` : `0621b4e9b6ba4051fa4238a581ea92369cd826d214d291a5cad3a9a56ba1e4da`
- `xml-versions/D241-1-2-20231231.xml` : `495f49013ffccbbf5b1bebc2f9770cd8208663911bcce75eb5469150757802d9`
- `xml-versions/D241-1-2-20250407.xml` : `daeb8f11eb5320c82ea61e1a3555069eb2d1549dd51881306ff8fb7efdbc73cb`
- `xml-versions/D241-10-20170101.xml` : `3b269864681d679a0d6ea166cb11913ddecc05e909be73421e39e8be6664ca0b`
- `xml-versions/D241-10-20260101.xml` : `711be37b9dc85b22dab8a161b8d6aefaeebc30e377434c566babdf42d114b422`
- `xml-versions/D241-10-20260615.xml` : `a0e6a9d170c220cbfcc97773a22caacd6ae9cb1b8b056080586df338fdee3cc1`
- `xml-versions/D241-21-20190101.xml` : `e909234c7195bb9192381322628a32901e95864ffed79a3037473c9dab4a3c41`
- `xml-versions/D241-22-20190101.xml` : `120bf2e0cf7385962c153094cffeff08cffe1976207efc44e54808c0281a358d`
- `xml-versions/D241-24-20120901.xml` : `f057d47d08b24dfcf0c89ce37bf9b0b9208f63c4788d1a49a3c1f847628c56d6`
- `xml-versions/D241-24-20250407.xml` : `e118ec1d73138729fde4e4e506caa4d058a2226562bd137c776d161f9ed81e73`
- `xml-versions/D241-25-20190101.xml` : `ee7ff70f794b916b9323101fb258c6d57d11eaa36b99228fbf24693fd2a7987c`
- `xml-versions/D241-25-20250407.xml` : `22acaf6d2733420de30e8c1744ccb5bc932b1d8f86b218fdcfc63d685799c025`
- `xml-versions/D241-3-1-20180101.xml` : `d75abf3b8db3e02bf1dbc388702400fbb413994099adf2cdb6e182ca4849be9f`
- `xml-versions/D241-3-1-20260101.xml` : `cd398b8c0d11cb7fefc7f89229a8fa13d2f0b7efba87cb7823cce418e578de6e`
- `xml-versions/D241-3-2-20231231.xml` : `c212f94c3f25b426ad052f935d092466afa3c3e1713e0a69db415d7bc0e9d6bd`
- `xml-versions/D241-3-2-20250407.xml` : `a3969527a54e241c52ca6975bc1a8fb582651ddb9d6108fe1ac5f1bab9708ef1`
- `xml-versions/D241-7-20231231.xml` : `c2bd7d2fa20e3d560a2bf0e574ec8bf7293749e38d4b7061d20c8f42c61569a1`
- `xml-versions/D241-7-20250407.xml` : `f690af506bff32056b86887d88e57fd1de12ea125db788f88209986bb91aad6e`
- `xml-versions/D241-7-20260615.xml` : `62923508c38459a3b240e1d1d2364afaaceb3efd104eec0afab7b6733f628d71`
- `xml-versions/D241-7-20261111.xml` : `21759d83e802e9fff440dd895b450ecda97fd07a95628625a78f1d3892473f1a`
- `xml-versions/D241-7-LEGIARTI000052196860.xml` : `c2812fa201c8ebe2f70b84f97536333a0b7c825c0b0652cba100d6459c8488d5`
- `xml-versions/D241-7-LEGIARTI000053302444.xml` : `262fb900924899cdbb3010da11c7bd92969a6e2f0d189d48288a50ff323e9c9c`
- `xml-versions/D242-1-20220923.xml` : `67220bf2d4251968bc283f65bfba32610474877bc0b9b81a16ba45208764d14b`
- `xml-versions/D242-17-20210730.xml` : `42a1615e67fba5c8276a12ce400deef3acc3be16cae0031fba9c5e323926c781`
- `xml-versions/D242-18-20120101.xml` : `3cce1e93f9920a22ab715fa4836a5b6c5f989593928dcd44e5060e24f6ad3bc4`
- `xml-versions/D242-19-20170101.xml` : `b4fe7db5c412a24e2c099eede68a6ec95893066a5b36b1fdedafa6eaf76c6551`
- `xml-versions/D242-3-20180308.xml` : `b50db66c51c18771702883b37c355ae752bae5b238b1de77215a143e42e171c5`
- `xml-versions/D242-4-20231231.xml` : `e792de79283f1a3d08b39ecd1e375daed974deb2c9a9efe7cb75e0984aab2cf8`
- `xml-versions/D242-4-20260101.xml` : `169637e3ada36ab646a0e9031d7fb34a7326a08430aeeeb37be11ad64b298fda`
- `xml-versions/D242-6-1-20120101.xml` : `2cc59b8f17664a75b3cee47b97dd60b710986f2669fc832c04a0912086af2137`
- `xml-versions/D242-6-1-20261015.xml` : `50fc220ee4f2223e29dad81ef7fd30a3db0a227e6d860cc0c393b904c23cf853`
- `xml-versions/D242-6-14-20100708.xml` : `5af322b4e2c67294a10c75ab72e94a8a45d8ece24692864a093e0d938393a7ed`
- `xml-versions/D242-6-15-20140101.xml` : `a4dada8163a0741373441fd4ff5b83549f07101eb4b81a11a101b6efe14f6f84`
- `xml-versions/D242-6-15-20261015.xml` : `732dc87f93aa792292d40d9cac308f2292c6b76c8dc26b5f7a3eb408bf6afac9`
- `xml-versions/D242-6-17-20120101.xml` : `2cc207a955df91290873123efaa2610b025cb84a2aa893911ae22ff06a3da34a`
- `xml-versions/D242-6-17-20261015.xml` : `e829356f6e1ef145df489d3f7618b175824fe2495c941260b0184f411d03da03`
- `xml-versions/D242-6-2-20180101.xml` : `c5c217186544ce99b71c6ee758586df9ca0ae42eb221b0c468f5e21c80bc24c9`
- `xml-versions/D243-0-2-20220101.xml` : `7c27eff1591dba2898efe0889099b63c383ab018788998a1a65e7557e71d0fad`
- `xml-versions/D243-0-3-20190101.xml` : `95f17d387045b76ab04a601c5058ebde49b4b9465ed17efb02d0896d872ad3a1`
- `xml-versions/D331-7-20210701.xml` : `df043506bd946bc3c1e3bda9aa3e2199f1d1cdcd2751b4a8e866aa4b60952ad3`
- `xml-versions/D911-1-20190203.xml` : `4cdb07a07326c4f12e51b9131e7ce7b395b6450473295881cc4376c0baf1a3ef`
- `xml-versions/D911-2-20191101.xml` : `a34d71d9f435b6e9a0e4df283b7a92de31c53c5d13a0df76cd8aad2c31ea515e`
- `xml-versions/D911-3-20140911.xml` : `974bd2127148be5c2acabf5495b0109a2b6092efe3f1fbef6b18d77353ab69fc`
- `xml-versions/D911-4-20160101.xml` : `6ebbcc525be0461845c8aa024876bde7d885d1d8c23b9184c3b28eeb8dc696f8`
- `xml-versions/D911-5-20160101.xml` : `a0d4ee186143cc7a31fab2fdddc216e03a47947970b728f55f6e46f892c10aec`
- `xml-versions/D911-6-20160101.xml` : `05bd99cf6aff1fbe09e955d977af46ffcafe6e881a425dfc9be45f12ba4192f5`
- `xml-versions/D911-7-20160101.xml` : `13c0c80d58f7f4ece554c0a12735c9225dfaed988fd31bcb8a2cf924961cf017`
- `xml-versions/D911-8-20160101.xml` : `e27de776158b390865fe0e3077c9a6f05173715a33a4130b4e2aba1e8e4b05b5`
- `xml-versions/L130-1-20250101.xml` : `8fbbc15ebf7e25287491ac8c6a23c59966cd502e72afa672b2619c2df7adb3e6`
- `xml-versions/L130-1-20260101.xml` : `2e2aadd1981bf4ee449e857e57841b11a7410ecdc00cb6078b3123ba0df23b1f`
- `xml-versions/L131-9-20231228.xml` : `4a22f68f0b8e3c8e9097315308e680f604325f0ca02fbf3ba6cf14068a7dac9a`
- `xml-versions/L133-10-20150101.xml` : `d4479e9b9e3d99862125c21f567eb7b3861400ed10e4cf7c982561780a9ee05d`
- `xml-versions/L133-5-3-1-20230101.xml` : `fd7568f2ee62a07948148233d43aa601a0abc41105021a424f1683f28b519413`
- `xml-versions/L133-5-3-20250101.xml` : `ed273e1b4edc810a9ee0ca2b31aac8a7b08bda59d1715d8ce6ad8bbc62dbcde0`
- `xml-versions/L133-5-3-20250228.xml` : `3d62877956e12e25add7032424e91640dad67c3d3c77a7d1b41a0aa8983a663d`
- `xml-versions/L133-5-4-20200101.xml` : `1e3ef057313587a7f4a97af7fb1d5c2b6bb69ebad8a1d2a549e27b4c9445b5a8`
- `xml-versions/L136-1-1-20241201.xml` : `bb883830b535f8979493f83feb2d5d5e039b08fe4ea99fe04dd5530298a7ac38`
- `xml-versions/L136-1-1-20250216.xml` : `7849d5ca0c3859334e538742d51ede3330f5358afa6509fa93d889efa6dad899`
- `xml-versions/L136-1-1-20250301.xml` : `c3b6a67f61650275479455e58c8f38e2348c5319626cd6387263b064ccbae469`
- `xml-versions/L136-1-1-20251231.xml` : `da22c40dad00b12648df0094e94835f17ada43211b899cfeb15f57171cd59f82`
- `xml-versions/L136-1-1-20261022.xml` : `b2e746dd1fd7f4b5333bc90cd078294a2e123c1141bdcd07d5f395d90bc12fe6`
- `xml-versions/L136-1-2-20230701.xml` : `d68a5ef861ab1f86374f5699a87378bf3bbfddc87bd3583c2cd281af8666fecb`
- `xml-versions/L136-1-2-20250228.xml` : `8ad74c26c15ad0ede69793eac07c6b3f40587460d5647fe4a9a6ecf1a763d433`
- `xml-versions/L136-2-20201216.xml` : `6e84db1b8828a450b08bd02cc7c09f5dbf87fa444e873d270fbad39bac5f0c05`
- `xml-versions/L136-8-20201216.xml` : `2f1c234cf1dbd6c30bcd213a4b5e044809f59bfd2cf4015e3dddf10f12e2bf2c`
- `xml-versions/L136-8-20250701.xml` : `749763f40d69aa383e41a038cc4c4ce8e9e18d3cb3dac2d0aa5f56c22197e9a6`
- `xml-versions/L136-8-20251231.xml` : `8f868befa2aec63ab039d628fd8539aff40be689c314a475422196898d2bcf75`
- `xml-versions/L136-8-20260627.xml` : `b1192c6c3659eb16c7fff0eb8537fd79b980f77a956dd465aa4ec35b194846ab`
- `xml-versions/L137-12-20230901.xml` : `a36f0f684bdb56e0535c4c7c3ce74f731cf86aa83ade0afdf78fbcec814ef4a6`
- `xml-versions/L137-12-20251231.xml` : `3e58ad5ce2392f60e1b6211bb75fba0dd5902fbd6dadd5058f351ab99a91845b`
- `xml-versions/L137-15-20230901.xml` : `484d59ea3b072eed01311e892439341b0c7b2623a84c8eee8dc7500d3422c5fc`
- `xml-versions/L137-16-20220101.xml` : `d7b4c6248ffd81b2ecacc59c9c483b6577b5bed0762e845ad303b5884804d382`
- `xml-versions/L161-17-2-20230901.xml` : `8729c53b24c88080617479e7e7b817447e0a9d49f44b7f7ec0e32cd9241d872b`
- `xml-versions/L161-17-2-20250228.xml` : `b4f98d2d2a1fb6a723f08d6591a610a2dc5bcdd8c6f52d73fb24505726abcdc3`
- `xml-versions/L161-17-2-20251231.xml` : `22098be08643f8e1f5567d9b1c8523ceddd610a0665d9d632135997e74dd2d8f`
- `xml-versions/L161-8-20211225.xml` : `dc6793d359383d482299a976d722e6c39d2062d15675b91e5670c732dae85bd7`
- `xml-versions/L241-13-20210101.xml` : `788ad5016535d1f9adc28f439b981ea537245ea4010552b55b44175a2ed6ac28`
- `xml-versions/L241-13-20250228.xml` : `5a5085a8fb29e3293545ed1caf7399b8dc21671c8fa57ccf84e0aac146df45e3`
- `xml-versions/L241-13-20251231.xml` : `685a0e727e0a8b798864b1ef523cb361acdaff598b9b5e88c727187b3c3036c4`
- `xml-versions/L241-13-20280101.xml` : `b8c523dc83bf5ea30d6f8b44174278ca6a154436cb7340cfca709e37456ab8ea`
- `xml-versions/L241-13-LEGIARTI000051286005.xml` : `b1d59b44948b50484e7e304c5b5e8c5cb862a470e5513f428deceb21857e1d18`
- `xml-versions/L241-13-LEGIARTI000053280526.xml` : `906c1489ebbdcd796d8421ab3afb781ed770fd2659e977196135797ea144806b`
- `xml-versions/L241-17-20190101.xml` : `9ce3b972cdbfb62be90ac7017fd3650e6f82bc5967276f066f930b9f0a51e6ce`
- `xml-versions/L241-18-1-20221225.xml` : `afa5cf665c3cb0c33d89d658225395cb4643d0db8ba42596f54ccaefb289e9c4`
- `xml-versions/L241-18-1-20251231.xml` : `e132f8df8279a758dacad4ebcf0c858d7c5df5c4730c0d1f4572e0c0044c3556`
- `xml-versions/L241-18-20200101.xml` : `4c284d5de59c142da81544521eb5511ddbfef5341301c1b432b987c1b09e2bc0`
- `xml-versions/L241-2-1-20250101.xml` : `c1be8ff3e834d4ea2376d0ee5f1d22197aa57c196bb55f527a67d08a785aec45`
- `xml-versions/L241-2-20230101.xml` : `46b15148ce05b12debab0ee33712cd76354b9ffce7a1c2ecb130ae9f5b6eec26`
- `xml-versions/L241-3-20250101.xml` : `7f93cde1ca468528b5256c0f303a4d228c7b15d6df081a9ba3ac426ebf4d767e`
- `xml-versions/L241-3-20250228.xml` : `2aa8e9803df8e577d8816ebfb2c2ef8cafe7d18b2298b351a96b7d831a68903c`
- `xml-versions/L241-3-20260101.xml` : `86385f1b33cb5195f98db22aa4cd57c0e339ac539f7cf8b2c9b7c5a3fdf9e101`
- `xml-versions/L241-6-1-20250101.xml` : `eda420a946b89fdf30dfe7784b162a8d2ef2cc50cdf69dbc0c12ecc37b346f13`
- `xml-versions/L241-6-20190901.xml` : `290d3d2c7f4e8fcd229e03338437baf276cd9849c4f86cb8d6b04f425bdd3a0c`
- `xml-versions/L242-1-20231228.xml` : `06bdda5f72121f2fbc18b7b0e62dd104c404ead1a2c4ad885c496aa2758d8646`
- `xml-versions/L242-1-20250216.xml` : `7ee6c34a5f912217da981bfa8eaa7d7618617aab5acbf5bfd0ac35bc3bae91da`
- `xml-versions/L242-1-20251231.xml` : `3f5b7d4c0437200c7158097621e50a9f895382ac6214e388b177c8f89fd0e705`
- `xml-versions/L242-10-20160101.xml` : `60a9f4bf7fb2ade57e677026e22157e7d09120edb136dedd646ce10c4ea459f3`
- `xml-versions/L242-13-20240101.xml` : `47d34f860fd3625616b907066a55ea06cb24110c5ee0bb66bfc78aac700658f7`
- `xml-versions/L242-5-20230416.xml` : `8cc466546fcdd2b1d449827fcf84a87a94fd64993770eea56a50e1e2f503f4cc`
- `xml-versions/L242-5-20250228.xml` : `cb3365c6645e824315702f05d8a0488e0ec3dd72442fdd031d57fb7b9324812b`
- `xml-versions/L242-5-20251231.xml` : `07ab386684b88fc219a90486f81b18e86b2883550a534daafa7c5eeea009f6e6`
- `xml-versions/L242-8-20160810.xml` : `47b5e90dce23f78e5ee17222617d7d5047653bd41baef57e597323d109f7456b`
- `xml-versions/L243-1-3-20220101.xml` : `8a1777ff85bb9f3b52763131b277eb60a08a2b30a2ba2d3b1688bcb3908be454`
- `xml-versions/L311-5-20211225.xml` : `24ee66929e130ad6b5a0f4ba4ec9333b05fbe7ba3d1f6e0e3d376a37a95e9d68`
- `xml-versions/L313-1-20180101.xml` : `712c2c849a5e2b186975e0d7fc1c9f98973b8562900008fae5dd43ca860d646f`
- `xml-versions/L321-1-20231228.xml` : `d6662eb40db5df7991721bd6b71534e707b43a0654c61b57058888b3970d8965`
- `xml-versions/L321-1-20251231.xml` : `5c6650eadf1d58b9b115d520efbee0658df51f00d4408ed189b22f2c997acd40`
- `xml-versions/L323-1-20160101.xml` : `f339717713c1ad57358165606352d6047f5455596537997b543d7e7ab0a06bef`
- `xml-versions/L323-4-20200701.xml` : `0f4199ed507e2ad9702a9e49fec0e6b72b16842c01609c317360a5ceabef123e`
- `xml-versions/L331-3-20060324.xml` : `eb393d5684e1c35c81fb9dcafe0c08c8a7d66cc48358defe825fb4cd81015151`
- `xml-versions/L331-4-20061222.xml` : `d65b9a253e2bc9a0d140cd05621cefcfd5a436d1b76d08d6c1156abfef6bbd8b`
- `xml-versions/L331-5-20060324.xml` : `81cc839307f679916eb252f8d89f32e03d28ffc83457d36b49647f1cd9b94ab7`
- `xml-versions/L331-9-20200701.xml` : `0238899ac3e10c6030377d7e8e81a432902db6e7d15427b6d94833ed617d7b32`
- `xml-versions/L331-9-20251231.xml` : `3c18c4e4fd05ea59c0dc64d2c7cb90e3517081ebabb1368337d25e55e15a4204`
- `xml-versions/L351-1-20101111.xml` : `83180abaf071b2009c7410028f5be6cc9b4b7bd2dcdc5e9c4f3f5e5d3935f19b`
- `xml-versions/L351-8-20230901.xml` : `e0f880ef9c16bb439d6bbd43023682904d076633826e9761cd7f3e8e03b9a195`
- `xml-versions/L351-8-20250228.xml` : `ca86fd0e3a864318360c7128b4acee02893cb93ebc33c42861eb956f6d1a5fd2`
- `xml-versions/L411-1-20230901.xml` : `f818f30b2ff76c954109870bde0a6800265c67764c7f40da80204536cc590bb1`
- `xml-versions/L411-2-20010718.xml` : `f84c14668fb64023ffe8b698553c36c609ef416c5c809f71de61db62e8c6930a`
- `xml-versions/L433-1-20231228.xml` : `a6b0441234541785b523ee9db91ab2ac172fd4bdb42c331b5b192af3cc941127`
- `xml-versions/L433-1-20251231.xml` : `afbf14a328d7f3d4b44b1082d7d6878e9f6ea578cf6af9568fbfae6dd12439d0`
- `xml-versions/L433-2-19910101.xml` : `8aa4f9df8197d845f70c9ba5a7ec6e692865735aa1344e8d5fa53465569559db`
- `xml-versions/L441-1-19860717.xml` : `a0de00d5b58d7be97dcadb78b91ea9847de4bd4d29896b9fbd32fcae079da10d`
- `xml-versions/L441-2-19851221.xml` : `e6e5f60feea5de06856784499849d48d5aa2c5fd142c30184bf9a2dec3361ded`
- `xml-versions/L441-4-20201216.xml` : `a34a09941b8c55006f2d21e6992058af147cd5cf3afdcd9112817566225dde4f`
- `xml-versions/L441-5-19851221.xml` : `4017c53e693acca690a87a0f520b56e73f6943ef681c68623600eb6c4d709427`
- `xml-versions/L461-1-20180701.xml` : `87519e7f37d0dfa9d0abbc24fbc05b5c8ec095e6033c4df0814ad121de5b188d`
- `xml-versions/L461-1-20260930.xml` : `0e647ab086f4961244781f3b467fe5bfdd8499e41de1d44969f0644614400997`
- `xml-versions/L461-1-20261101.xml` : `70755ed1c3078c6f38a6bbfea848c3723788163cae9e5fb1f28b1e6f2c31c6c4`
- `xml-versions/L461-1-20270101.xml` : `e705f3a22e0290ac333538cc8f691b83736d9bc6d24495664f8919d4fbc56e97`
- `xml-versions/L461-5-20180701.xml` : `ac6343dcee445034fe96e72c893ca52f7d8683e7d7157a13d9a4af72d3a9f123`
- `xml-versions/L911-1-20060624.xml` : `01e010704e8c59b2f3b664de9acb8e42e9510d28906450025f4a8c2079d82d8c`
- `xml-versions/L911-2-20060624.xml` : `8a9f53608511e2a885aaed1aee4c02ba88d52779dae7fb9c2d8009dd04a15b25`
- `xml-versions/L911-7-20160101.xml` : `507c7f02226c7c48c9da6005be2fc1ea1a09f0a50988d42b46921ac541e23cad`
- `xml-versions/L911-8-20130617.xml` : `6a9f6fc341a5dc24aaddf69116dfabf42e99b14b2a4909a561573ef0fa68c0eb`
- `xml-versions/R130-1-20200102.xml` : `fcd1f1b8a8af34dac2d24a39181b09f1b37f5bea1217d33252a21a1b05dca8d0`
- `xml-versions/R133-13-20240101.xml` : `da553cdfdbf55e8cb60f20e0b4e850eb259dadf30638e6f51139b7dd0cfea78b`
- `xml-versions/R133-13-20260701.xml` : `d9cac05571560b6632904718be927b00e5f1c6b6a7ea0730aa1ad683748c6ffc`
- `xml-versions/R133-14-20240101.xml` : `08174cbaad80e0d263ef92efb5dacb2bc980fc296d536db428bd9f5ce1bdc553`
- `xml-versions/R133-14-20260701.xml` : `0b90f98eb04490a05eed510784e5adc14f241570bd8af3d2ab7d0f9413727fac`
- `xml-versions/R133-14-20261223.xml` : `d4b4d26be6d1352515da2e45d35ec6bebf628204cea7d2e6ce31c323d90e2930`
- `xml-versions/R133-14-20270701.xml` : `4e9fdc36f278bb59fde6dd6a31c8f72a4081de297117ea58da972a1a9d86dd95`
- `xml-versions/R161-3-20190101.xml` : `4b4daa8d1c63f875489b8f792c68e4ae937af4ad6fad0dad4094918910ac2498`
- `xml-versions/R242-1-1-20220101.xml` : `84b44293be8660c43295d22fe7360bcb98c16975faef938ea61198eb8029fa34`
- `xml-versions/R242-1-2-20220101.xml` : `3b17d327e70b150cdea0cd83e584ce1151264150ccf31486a93fda700ead9156`
- `xml-versions/R242-1-20240101.xml` : `79407d1dbbb133245c64bd2d45fa427cdcdb9c9f232a6b7840ce8cc1f297c46b`
- `xml-versions/R242-1-20251228.xml` : `752086de826b98d50e7bbc405aa48856bf8520a486d7c35cd8130112399d768b`
- `xml-versions/R242-1-3-20120112.xml` : `3e55cc09005693df8ec03300491d1e05ea956c88290ecabfc702a05739be59df`
- `xml-versions/R242-1-4-20180930.xml` : `0ba7c0aa27cfda49c8bb1554c4982cf24bc16b9e2051173ed9bbcdf12264ade1`
- `xml-versions/R242-1-5-20180930.xml` : `8925e3e0f25c2b46cd975e4f568fbacf2f79c0739a6799c77806fc08e1c794c3`
- `xml-versions/R242-1-6-20191101.xml` : `7ab634081068bcc0c8452b5c71c84821d585b3708a08e6f32470341a9462a261`
- `xml-versions/R242-2-20200101.xml` : `39986878cb3f02e1aa76b18086053e226cf5e2d4e13ad9efeb30e7a549b620c8`
- `xml-versions/R243-6-20180101.xml` : `016ef94c6fabec0942ff2ad48522a6a2fc8457aa2b52ee426a16c554ddf5cf25`
- `xml-versions/R311-1-20211119.xml` : `dcc0f69e82f06db3a628e026b0ce46ac2fb50978b3616f0d612813ad0e25ff99`
- `xml-versions/R313-1-20160101.xml` : `1e1023e754b05047eafecc0b7b2835a29f864c99d8e0f829a59fb6aadaad402c`
- `xml-versions/R313-1-20260701.xml` : `602c8c40e762f0e4b04990249eec0567885bab84996feec327a6e8538f3cbb04`
- `xml-versions/R313-3-20230820.xml` : `41ad8e9789d1ad8810eb67c953b1670f8e9abe3e2ab65a409042af585ba70c86`
- `xml-versions/R313-4-20230820.xml` : `59741674c9924e939a13baa346dccaf187984756d6dbaa8cab4916b0b59d00e5`
- `xml-versions/R313-5-20220401.xml` : `fb78cb0392b149ab95855f5bb5835341c45b4c2bc405e57665aeb4d69409a285`
- `xml-versions/R313-6-20160101.xml` : `b5f3d792c1c4dc03c33bd3e45e5e28285463ff71451b9e90c6b80c4be0e2f563`
- `xml-versions/R313-7-20190101.xml` : `41779b6da6e48260589cbc4746613d1e8f89731c1949e7ebdb41285dba7f9029`
- `xml-versions/R313-8-20160101.xml` : `2883bddc6c79cb841386de9c0480dc51491a11436120382e45a5a79691599903`
- `xml-versions/R313-9-20160101.xml` : `f115657ae7b931d9fc981972dafeb4bd441ed8cb7dae16891a020c3057d49e8e`
- `xml-versions/R323-1-20160101.xml` : `bc861daf0209a946c9c0e64930ab92870a86ecb44cee96e8d16fc3e4e2821f24`
- `xml-versions/R323-1-20260919.xml` : `c76d572baeeb6d3dd93903fb884201303e7dc8213771fb929ee2adcc951c7785`
- `xml-versions/R323-10-20210414.xml` : `4291d92ccfb6fd6e60e1e5890017e417e5d03aed82785a0e6e0b4bb2b768458c`
- `xml-versions/R323-11-20210414.xml` : `ab80c24ba8bc08124ed875fd84d60676662734b38e434a243e10f5e0ce3147a2`
- `xml-versions/R323-4-20210414.xml` : `88504d51a4244afc25c9009ba554b5ebdc3a65c6dfb5a1db7dc6776ba88fb273`
- `xml-versions/R323-4-20250222.xml` : `d3965f539a99d483443244af1ec6833f418bac919c95aaf8ad7f0791488a44ae`
- `xml-versions/R323-5-20210414.xml` : `b88d1ad11686d4ddc46161838713a5eda9ba5410b1e495c011bcff1518407a69`
- `xml-versions/R323-7-20210414.xml` : `a72f24c771012e2b9ad692e607ebd5720bb1ab116480cd1417619421981ba61d`
- `xml-versions/R323-8-20241101.xml` : `3c30775f2af612b28b18ae702266c2ed7de194cd5e655d745fbb2e4da83ad2fe`
- `xml-versions/R323-9-20210414.xml` : `983724ef279db7f06c4455150b6d4f25c29d69822376685010a03cb033de1f95`
- `xml-versions/R331-5-20210414.xml` : `f260aa2f1d6f93cacd11266300ffe35084ab04b232eeb1a3e08c4108a2f0f204`
- `xml-versions/R331-5-20260701.xml` : `7673f43fc711ef4d32341e22734c02e0d3382f4772e6c8df334b432c75d97789`
- `xml-versions/R331-6-19851221.xml` : `b060911bd0a97a4b3c1ef4a2fafd038dbf65bdba771f655d3c6f63c51e548397`
- `xml-versions/R331-7-19851221.xml` : `fd9f7cda5a6770a78edfe499595cba0c44387e5b26a006d659e09c0a4e921cdb`
- `xml-versions/R433-1-20060205.xml` : `423eed05818feaf8ec5ad6791a8a53b71248bab5d6d74ad7a95ce01208a85f30`
- `xml-versions/R433-2-20060205.xml` : `a21a6401d309e14fc061c3e67964ec274e2647f4ebe499e49fb800ddfb7eb0fe`
- `xml-versions/R433-2-20261002.xml` : `88e9180016938e55882a0e1a2ad074b81c4a0bbdc338618432e8db1596448ba8`
- `xml-versions/R433-3-20060205.xml` : `da924e24eef597cc0bd5286def7b88c0abf2b59308ba66d2ad1705b0fdd206e6`
- `xml-versions/R433-4-20150101.xml` : `d5dbb23f7905fca67202b8167fd1998e3d8f55a1deeae6e855f7dd0cf049b9cd`
- `xml-versions/R441-1-20191201.xml` : `0ba4bfdceb2928fdd08fda243e6d3e8c2ffac5b45e768b2ba9b03f88fca9ec6b`
- `xml-versions/R441-2-20191201.xml` : `90c976ed16e64763722b955635ef2f6c59793a13b2f59b86128ca01ef1b2b5db`
- `xml-versions/R441-3-20191201.xml` : `0962a8e429c27d00f5a9e8c70ce0fab4f02ad6a84415c50b1877d83f95a45941`
- `xml-versions/R441-4-20060205.xml` : `00a9e5ed74fc1d208954b54b3888e968b040912785b2234a36481fdca99377a1`
- `xml-versions/R441-6-20191201.xml` : `cff284f17fb98127a4c5b5d663a7880b3782781b8256d63a2d470b57a329ee7c`
- `xml-versions/R441-7-20191201.xml` : `df5613aa51afc9e888bdbdef0443103166509c4e568c415082f77f9d5b46b2eb`
- `xml-versions/R461-5-19851221.xml` : `10a2a30cc087ee59c17be072b9d58c04bf7c1d83f33723d50637ccef3f168f10`
- `xml-versions/R844-1-20231231.xml` : `078931da8917dd054ad0a27149cacce0551d3a53c088a0e10ecdbc903bfcaf1b`
- `xml-versions/R844-1-20260627.xml` : `4d137ecc6c230f1f50f829a01bbb47e27ce9c3f229ed0266425f79b5416126da`
- `xml-versions/R844-1-20261206.xml` : `9162a2f14d42c08f827a35800a4df27ee7d3572dadfffb9763400ff924f5465e`
