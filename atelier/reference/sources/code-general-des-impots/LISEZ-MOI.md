# Code général des impôts : le relevé LEGI

Les `articles-AAAAMMJJ.md`, `releve.json` et `xml/` de ce dossier sont **écrits par `paie releve-codes`** (`moissonner`, puis
`rapport`) depuis la base LEGI de la DILA (`https://echanges.dila.gouv.fr/OPENDATA/LEGI/`) ; ils ne se retouchent pas à la
main. Les articles suivis sont la liste du texte `impots` de `atelier/sources/paie/src/releve_codes/textes.rs`, où chaque
domaine dit pourquoi il est là ; le dernier relevé est le plus récent des `articles-*.md`. `formulaires/` garde les notices
de la DGFiP de la taxe sur les salaires (2501-SD, 2502-SD), copiées telles que servies, chacune avec sa transcription
`.txt` (`pdftotext -layout`, faite le 04/11/2026 sur le PDF déposé ; `-en-colonnes.txt` : le tableau du rapport, lu par ses cadres, `textes lire-pdf`) : 2501-SD 2025, II (taux normal 4,25 % ; 1er taux
majoré 4,25 % au-delà de 9 147 €, 2e taux majoré 9,35 % au-delà de 18 259 €), III (franchise 1 200 €, abattement 24 041 €,
décote des trois quarts jusqu'à 2 040 €) ; 2501-SD 2026, mêmes paragraphes (9 229 €, 18 423 €, 1 200 €, 24 256 €,
2 040 €) ; 2502-SD 2025, II B et C (mêmes valeurs 2025 ; C, 1 : le chiffre d'affaires de 293 B). Où le moteur s'en sert :
`taxe_sur_les_salaires` des barèmes 2025 et 2026. Ce fichier dit, par sujet ajouté
depuis qu'il existe, ce qu'on en lit et où le moteur s'en sert (les sujets plus anciens sont décrits dans les commentaires de
`textes.rs` et dans les LISEZ-MOI des dossiers qui les citent : `bloc-44-assujettissement/`, `suspension-non-remuneree/`…).

## Les plafonds de la franchise en base de TVA (relevé du 21/10/2026, ticket #239)

`articles-20261021.md`, section « La taxe sur les salaires » : `xml/293_B.xml` (`LEGIARTI000052488142`, version en vigueur
depuis le 01/03/2025, modifiée par la loi n° 2025-127 du 14/02/2025, art. 32, et la loi n° 2025-1044 du 03/11/2025, art. 1),
à côté de `xml/231.xml`.

- **CGI art. 231, 1, 2e alinéa** : « Les rémunérations versées par les employeurs dont le chiffre d'affaires réalisé au cours
  de l'année civile précédant le versement de ces rémunérations n'excède pas les plafonds définis aux I et I bis de l'article
  293 B sont exonérées de la taxe sur les salaires. »
- **CGI art. 293 B, I** : la franchise vaut pour qui n'a pas réalisé un chiffre d'affaires « excédant les plafonds suivants »,
  ligne « Année civile précédente » : **85 000 €** de « chiffre d'affaires national total » et **37 500 €** de « chiffre
  d'affaires national afférent aux prestations de services autres que les ventes à consommer sur place et les prestations
  d'hébergement » (ligne « Année en cours » : 93 500 et 41 250 €, qui ne servent pas ici).
- **CGI art. 293 B, I bis** : les avocats, les auteurs d'œuvres de l'esprit et les artistes-interprètes, pour leurs propres
  opérations : 50 000 et 35 000 €.
- **Notice 2502-SD** (`formulaires/impots-2502-sd-2025-notice.pdf`, C, 1) : ce chiffre d'affaires « doit s'apprécier au regard
  de l'ensemble des recettes et autres produits, y compris ceux qui n'entrent pas dans le champ d'application de la TVA
  (notamment la perception de dividendes et subventions non imposables à la TVA) ».

- **CGI art. 256, IV, 1°** (`legifrance/legifrance-cgi-article-256-20261230.pdf`, imprimé de Légifrance et envoyé par Léandre le
  30/12/2026, « en vigueur depuis le 01 janv. 2022 » ; sa transcription `.txt`, `pdftotext -layout`) : les opérations autres que
  les livraisons de biens « sont considérés comme des prestations de services ». Une compagnie vend donc des prestations (un
  spectacle cédé, une billetterie, un atelier) : 37 500 € pour ces recettes, et 85 000 € pour l'ensemble, subventions comprises
  (la notice). Le lien cité ouvre la section des articles 256 à 257 ter : l'identifiant de l'article n'est pas sur le PDF.

Ce qui s'en lit :
- la colonne qui compte est « année civile précédente » : 231 compare le chiffre d'affaires de l'année d'avant le versement ;
- le I bis ne vise pas une compagnie employeur (elle n'est ni avocat, ni auteur, ni artiste-interprète) : il n'est pas repris ;
- **2025** : cette version de 293 B vaut depuis le 01/03/2025. Les salaires de janvier et février 2025 relevaient de la version
  précédente, qui n'est pas déposée : l'entrepôt LEGI ne garde que la version en vigueur, et le relevé dit seulement qu'elle a
  changé (`LEGIARTI000051215135` → `LEGIARTI000052488142`, livraison du 04/11/2025).

**Où le moteur s'en sert** : `logiciel/donnees/bareme.json` (2025 et 2026), `taxe_sur_les_salaires.plafonds_franchise`
(`prestations_de_services`, `total`, `en_vigueur_depuis`) ; `assujettissement::question_franchise`
(`atelier/sources/paie/src/assujettissement.rs`) en écrit l'aide et les deux réponses de la question « Vos recettes »
(Configuration › Entreprise, « Taxe sur les salaires »), sous la case de la fiche que rend la route `fiche` ;
depuis le ticket #245, chaque réponse dit ce que mesure chaque plafond, en mots de compagnie (37 500 € de « spectacles
vendus », 85 000 € de « recettes en tout, subventions comprises » : les deux inférences ci-dessus), et la conclusion sous les
cases (`assujettissement::regime_taxe_sur_les_salaires`) nomme les deux plafonds.
Le test `les_plafonds_de_la_franchise_viennent_du_bareme_qui_cite_le_texte_depose` (`tests/routes/routes_fiches.rs`) relit les
montants dans `xml/293_B.xml`.

## Le taux du prélèvement à la source qui vaut pour un salaire (lu le 30/10/2026)

`xml/204_A.xml` (`LEGIARTI000033812067`) : « 2. Le prélèvement prend la forme : 1° Pour les revenus mentionnés à l'article 204
B, d'une retenue à la source effectuée par le débiteur lors du paiement de ces revenus ». `xml/204_H.xml`, III, 4 : la DGFiP
« transmet le taux au débiteur ».

Le III, 1, a) à c), dans ses versions de `xml-versions/`, donne les grilles de qui n'a pas de taux transmis : le moteur les lit
(`mesures.prelevement_sans_taux_transmis` de `logiciel/donnees/vocabulaire.json`).

Ce que dit l'article 1671 (`articles-20261021.md`, l. 132 et 135) : la retenue est « effectuée par le débiteur lors du
paiement », et le débiteur « applique le taux calculé par l'administration fiscale, au plus tard le deuxième mois suivant
sa transmission » ; le BOFiP (`../bofip/BOI-IR-PAS-30-10-20-extrait-taux.md`, § 70 et 80) : le taux est applicable jusqu'à
la fin du deuxième mois qui suit sa mise à disposition, et le débiteur applique celui du compte rendu le plus récent. Un
taux vaut donc pour tout paiement fait à partir du jour de sa mise à disposition, et pour aucun avant.

**Où le moteur s'en sert** : le taux reçu s'écrit dans la fiche du salarié (`taux_pas`, daté de sa mise à disposition :
`compagnie/src/taux_pas.rs`) ; `droit::pas::en_vigueur` (`atelier/sources/droit/src/pas.rs`) y choisit le dernier mis
à disposition au plus tard le jour du paiement ; `engagement::etats::prelevement` le demande au jour du versement de
l'engagement (`Engagement::date_du_versement` : sa date de paiement, sinon la fin de sa période). Le test
`un_taux_vaut_pour_tout_paiement_a_partir_de_sa_mise_a_disposition` (`droit/src/pas.rs`).

## L'exonération d'impôt sur le revenu des heures supplémentaires et complémentaires (relevé du 02/11/2026, lot LONG7)

81 quater (domaine `heures_supplementaires`) : les rémunérations et majorations de L241-17 CSS sont exonérées dans une limite
annuelle de 7 500 €. Leur montant net sort de la rémunération nette fiscale et se déclare en S21.G00.58.003 = 01 (fiche
net-entreprises 2066, `../net-entreprises-base-connaissances/`). Texte dans `articles-20261102.md`. **Où le moteur s'en
sert** : `logiciel/donnees/permanents-base.json` (`heures_en_plus.exoneration_impot`), `atelier/sources/engagement/src/
heures_en_plus.rs` (le net exonéré, la limite de l'année), `atelier/sources/declarations/src/dsn.rs` (`net_social`) ;
le net déjà exonéré dans l'année par un ancien logiciel, la case `cumuls_reprise.heures_en_plus_exonerees` de la fiche
du salarié (`droit::fiche::CumulsReprise`, lue par `engagement::conges::exonere_des_mois_anterieurs`).

## Les indemnités journalières subrogées et le prélèvement à la source (relevé du 02/11/2026)

`articles-20261102.md`, section « L'impot sur le revenu des indemnites journalieres » (`xml/154_quinquies.xml`,
`xml/80_quinquies.xml`, `xml/81.xml`) : **154 quinquies, I** (la CSG des revenus de L136-8, II, déductible « à hauteur de
3,8 points ») ; **80 quinquies** (les indemnités journalières imposables comme des salaires, sauf la fraction exonérée par
81, 8°, et les affections de longue durée) ; **81, 8°** (celles d'un accident du travail, « à hauteur de 50 % de leur
montant »). Avec le BOFiP BOI-IR-PAS-20-10-10, § 80 à 110 (`../suspension-non-remuneree/`), l'assiette du PAS des
indemnités qu'un employeur subrogé verse (`engagement::maintien`, `etats::prelevement`).

## Le forfait mobilités durables : 81, 19° ter, b (lu le 01/12/2026)

Dans l'entrepot (`../legi-entrepot/articles.jsonl.gz`, clé `impots` / `81`, version en vigueur depuis le 21/02/2026) :
sont affranchis de l'impôt l'avantage de la prise en charge de L. 3261-3 et « des frais mentionnés à l'article
L. 3261-3-1 du même code, dans la limite globale de 600 € par an, dont 300 € au maximum pour les frais de carburant » ;
cumulée avec la prise en charge obligatoire de l'abonnement (a), « l'avantage résultant de ces deux prises en charge ne
peut dépasser le montant maximal entre 900 € par an et le montant de l'avantage mentionné au a ».

**Où le moteur s'en sert** : le `fondement` de la rubrique `forfait_mobilites_durables`
(`logiciel/donnees/rubriques-base.json`), la section `forfait_mobilites_durables` des barèmes, et
`engagement::forfait_mobilites_au_dela`. Le `fondement` des rubriques `abonnement_transport`,
`abonnement_transport_au_dela` et `forfait_mobilites_durables` cite l'article dans le relevé `articles-20261110.md` (« 81 », `LEGIARTI000053560507`),
avec son nom et son lien sur Légifrance (`droit::dila::CodeDeLoi::Impots`).

## Le revenu imposable : 79 et 82 (déposés le 04/12/2026, depuis Légifrance)

`legifrance/legifrance-cgi-articles-79-a-90-20261204.pdf` : la page de Légifrance « V : Traitements, salaires, pensions
et rentes viagères (Articles 79 à 90) » du Code général des impôts, « version en vigueur au 04/12/2026», imprimée en PDF
par Léandre le 04/12/2026 (`https://www.legifrance.gouv.fr/codes/section_lc/LEGITEXT000006069577/`, section des
articles 79 à 90) ; sa transcription, `legifrance-cgi-articles-79-a-90-20261204.txt` (`pdftotext -layout`, faite le
04/12/2026 sur le PDF déposé). Déposé à la main parce que le relevé LEGI (`releve-codes moissonner --reconstruire`, où le
domaine `revenu_imposable` du texte `impots` suit ces deux articles) n'a pas pu télécharger l'archive globale ce jour-là
(trois essais, connexion coupée) ; le relevé suivant qui aboutit les écrit dans `articles-*.md` et `xml/`.

- **CGI art. 79** (en vigueur depuis le 01/01/2011, loi n° 2010-1658 du 29/12/2010, art. 59) : « Les traitements,
  indemnités, émoluments, salaires, pensions et rentes viagères concourent à la formation du revenu global servant de
  base à l'impôt sur le revenu. »
- **CGI art. 82** (en vigueur depuis le 07/05/2012, décret n° 2012-653 du 04/05/2012, art. 1) : « Pour la détermination
  des bases d'imposition, il est tenu compte du montant net des traitements, indemnités et émoluments, salaires, pensions
  et rentes viagères, ainsi que de tous les avantages en argent ou en nature accordés aux intéressés en sus des
  traitements, indemnités, émoluments, salaires, pensions et rentes viagères proprement dits. »

**Où le moteur s'en sert** : le `fondement` de la rubrique `indemnite_trajet` (`logiciel/donnees/rubriques-base.json`),
qui la dit imposable.

## La taxe sur les salaires : 231 à 231 bis V (envoyés par Léandre le 31/12/2026)

`legifrance/legifrance-cgi-articles-231-a-231-bis-V-20261231.pdf` : la page de Légifrance « Section II : Taxe sur les salaires »,
imprimée ; sa transcription porte le même nom. Le moteur lit l'article 231 dans `xml/`, et la version en vigueur en 2027 dans `xml-versions/` ; le relèvement de 2027 vient
de la loi de finances (`../loi-de-finances-2027/`).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `articles-20260919.md` : `5bad43a30b1bb1f1033b6da303f0a4f96cb33e639a36d7f58ef3c9c10c2cadd1`
- `articles-20260921.md` : `69bbd44b93fdfa6609561e040bb8be35845882ff646243b25245e192dc36f916`
- `articles-20260923.md` : `3bbebb2119b6387c2cf4694df9a4fd0d911285fdb6a3a8886c6e50caf6620cac`
- `articles-20260924.md` : `5f349ba11f234960114926032185d11539ee15a5ebd85fad3744a7cf1e7d0bb0`
- `articles-20261010.md` : `34186d1696d27218f2f6b44ea024f126e30a2504af8bfbf3c5082d7268f46a04`
- `articles-20261013.md` : `dcbb6ab6dc66d73f304d5ea229bd152f29d2aa75a355df120814d593b1609ba6`
- `articles-20261015.md` : `f1fbac3211330bc56a59da3daa9fd174f5bc37972197e4899eb14bb92d277092`
- `articles-20261021.md` : `142d9e94d5d7be947933b14d22a4d4d955a823b3cadf88d0f6d42a8fc0a7177e`
- `articles-20261102.md` : `a1f9bacd2d2142559abf9335ed200bf2af0c58d56b2a11cd034d0f2d8e2d2d20`
- `articles-20261103.md` : `5545a70bbafa728d49757f8dc2ee60a31cd4f5dc9e931fe50d8942085f2518af`
- `articles-20261110.md` : `542b7e1e5168813d484ae0bd3351760dffbee4b8541675eeeb81af9764e75d49`
- `articles-20261202.md` : `9b6c1f47ec3c543e5593731df041004184121c59ae9d98b2bcfacbe0337feaa9`
- `articles-20261203.md` : `837424a9aebe1f301a1b306e88d3e87ccdba3704144e5fe762276cc008f9958a`
- `formulaires/impots-2501-sd-2025-notice.pdf` : `eb24a1341c4b5b2a6237cbc5a54cfed803d00fef3cf0c6f7e1c2b1faaa9c3ee5`
- `formulaires/impots-2501-sd-2025-notice.txt` : `13c0878828b08a0c9e530badcad3a8f95ca286daf77eff6f40b17c4ba29a3ae1`
- `formulaires/impots-2501-sd-2026-notice-en-colonnes.txt` : `a417229aecc9088d88c61e2018522f4f190edf74af8b0ea3c39737663330a078`
- `formulaires/impots-2501-sd-2026-notice.pdf` : `6bac48cbafca098014c98fe3e0337edb5a351c70433af5261de3264d35d39a2e`
- `formulaires/impots-2501-sd-2026-notice.txt` : `7426c910632fa8391d96b0babda6ce43247e30db4da5f037f23b5131d9143cde`
- `formulaires/impots-2502-sd-2025-notice.pdf` : `5594dd62ec563ef38062d4c733d2560fe4df440b686c3c160a7234b776d4cdbd`
- `formulaires/impots-2502-sd-2025-notice.txt` : `a94dfe761e611c731a998cb6b29fb3990b6bd5195db763ae9e88bb18b4444551`
- `legifrance/legifrance-cgi-article-256-20261230.pdf` : `5c0c3b93d308dae1ce501d74189d4cecb799c642965d9acf0c2494274ca4d93f`
- `legifrance/legifrance-cgi-article-256-20261230.txt` : `350c86b1aa252e83c944edc7f3c893ffc57f4ba60224e2377ae9ae850a14009f`
- `legifrance/legifrance-cgi-articles-231-a-231-bis-V-20261231.pdf` : `2cbf79e51a7851bda2ddce3448131b5bbb3ffab4ccc26117058ad1f7c693bb0b`
- `legifrance/legifrance-cgi-articles-231-a-231-bis-V-20261231.txt` : `00c0642daa2142422eb2dbefca412a1d61725d72defcba7a828aa76f8291f50a`
- `legifrance/legifrance-cgi-articles-79-a-90-20261204.pdf` : `c2fd39ad4bd2c0d985bad9a4c5c6fd7229f03ef76dff36b0c8afcd7416076b8c`
- `legifrance/legifrance-cgi-articles-79-a-90-20261204.txt` : `40d66dc96808fdb5e33cfc8f897f260f2f84644d54773d0ec1224f4d9c608c3e`
- `releve.json` : `acd35ae08bd147c6d45ca37af0f9c15d04b311222df76bbe77e02170baadbb57`
- `xml/154_quinquies.xml` : `defdff156357a556e7d82d086557748004e59ac7eabb6c6a6037643b03829f96`
- `xml/1671.xml` : `f55c653516600ba3474d9743dd83586e51216bdbdb34206ba89deb31da51a763`
- `xml/1671_A.xml` : `c7874e75c7708972307f688622b6164962b1cff667c5d487f3bd7426b03155c6`
- `xml/1679.xml` : `5343b9318796e66bbbfad79aec67724287c5a2a1321d96e9d2de9da2660db90d`
- `xml/1679_A.xml` : `c8acfcf30f224ac4b049a32664ef2a73db6a0983f4b59be0271eb98cf394244d`
- `xml/1724.xml` : `bfb28089905081231b1a75272c4cfbb74c0084eedf4738f79aa03b27c90f07b2`
- `xml/182_A.xml` : `4365b6aafc1d4e190df6b567f7d68acf4288a380560fcfd1eb9a4e9b1cda9b1d`
- `xml/182_A_bis.xml` : `1de891f4bda64e6125be1a388cada75e519e42fbcd2f62d730ce7ff806a635dc`
- `xml/204_A.xml` : `fa9d5298a87ae808a190139167f6d9713b5ef3322127fc2f95d7b668dd1ed012`
- `xml/204_B.xml` : `9a74bdb1f12f17a063058a6eefec957edd2422d9b9994b96da4dfb25fc113290`
- `xml/204_E.xml` : `69608e523fd970484ffd5c2c9eae77b8878af7a62927c829d19924737fea0a3a`
- `xml/204_F.xml` : `01a6d11884821dfdc64b7c691c9464ae45332d811843f77720cbfd4d62380d2f`
- `xml/204_H.xml` : `ecb8913dfb72a3a7dca244ea5ea3dff658daeb0a602a1cb3bd358927b7950289`
- `xml/231.xml` : `d5440d211d1ee819d8e0a4fb3fcd364c3b081c60673cea0a53197acf7c8b7e17`
- `xml/235_bis.xml` : `7822674997b786ea65af57934d4fa779bd4512df7b675776420dab53ec47e9ab`
- `xml/293_B.xml` : `52bc5a05a4a7f2e55492e3be8379e3e6fb3f25d5ead63eaa83b46f2ac4756ca6`
- `xml/79.xml` : `4eb5e1abfbafbb0d9c5a7147734153b957dc4b8a4ac3757896415d0d01659a3c`
- `xml/80_duodecies.xml` : `0069cb3e76cae53bf24e785f5fa08c2b9f297580197de665f73d96e35eb6e0a8`
- `xml/80_quinquies.xml` : `71a57ff67649eb19fea9a39c4db1da7b190d947b5823e1eaa78431d89240af12`
- `xml/81.xml` : `0d624f50ab233359903cafe0d4b7f8045942db0ec016be9976ecc9e5e9ad26f8`
- `xml/81_bis.xml` : `7c2cd3bd79e8a963499fb75aaf541cf84ea15341dfde3f1a26fcaa4742ff4e01`
- `xml/81_quater.xml` : `97c24d8f0685ad16a3ad59c6bf3dba1e562adb6e4cc96925c5023b77abe827a7`
- `xml/82.xml` : `45be01a7f850808da8f23c954ffe055a9337e5174f792426bb34cdcd31241da0`
- `xml/83.xml` : `2b3916aa1eb872511e8a9628f16c26ffcdafeaf1571abc0da4f18b4a9f6ada7c`
- `xml-anterieur/1671.xml` : `0bca3f89298d7516c01616e31fc5f6755445d15577a9c5c9c0f511393e33c821`
- `xml-anterieur/231.xml` : `1acae2bb40e647bd6d4cadbdd50d15f2045d5a695b580e3a593d94ad588ff3a5`
- `xml-anterieur/293_B.xml` : `81c0ad8c05ff8cc72b8609ba5052572bd818d84be53498942fc5770dd59111a3`
- `xml-anterieur/81.xml` : `7ab340d79c0e2cc4e26c500974f91b512b045d096991d3a03f082bf6dea31a90`
- `xml-versions/154_quinquies-20230311.xml` : `34b18d5e1e1ef7d83397078125d895bc2138a6c7ea67b28204100c5cb111e48f`
- `xml-versions/154_quinquies-20260627.xml` : `defdff156357a556e7d82d086557748004e59ac7eabb6c6a6037643b03829f96`
- `xml-versions/1671-20191230.xml` : `f55c653516600ba3474d9743dd83586e51216bdbdb34206ba89deb31da51a763`
- `xml-versions/1671-20270101.xml` : `44f430a37a535e841beee6e1da24f2a01bd45f56bf4e84b9740eb081db6da8b9`
- `xml-versions/1671_A-20220101.xml` : `3569ac07592a190ecd5b5da22b1bb489bf89829badd9b0e3b4fdd889167fa540`
- `xml-versions/1671_A-20260221.xml` : `c7874e75c7708972307f688622b6164962b1cff667c5d487f3bd7426b03155c6`
- `xml-versions/1679-20140101.xml` : `5343b9318796e66bbbfad79aec67724287c5a2a1321d96e9d2de9da2660db90d`
- `xml-versions/1679_A-20240602.xml` : `934ed82feb6a98195d153eb3429b07c5839205e00846b9fcd3c51b39b683ad98`
- `xml-versions/1679_A-20250619.xml` : `7ad26482dd66ec197ac0dcfa7ec1bd594de540ceb207a9ed733bb04df3280577`
- `xml-versions/1679_A-20251231.xml` : `6f738d8328419c4b0d723c296cc1355d21b072fe20e22d9d842fc5f7ae682ff5`
- `xml-versions/1679_A-20260701.xml` : `c8acfcf30f224ac4b049a32664ef2a73db6a0983f4b59be0271eb98cf394244d`
- `xml-versions/1724-20020331.xml` : `bfb28089905081231b1a75272c4cfbb74c0084eedf4738f79aa03b27c90f07b2`
- `xml-versions/182_A-20240602.xml` : `b9add181cebe0671b280077ac89b122c355e7a19ab1617604807b4a6ca10173a`
- `xml-versions/182_A-20250619.xml` : `dd824975d0d8c10c699ae08b2c1e8e9e759722a9452bc137136302b266bef286`
- `xml-versions/182_A-20260221.xml` : `8210ee598c407075ed075a5aafa435a47c9588c7ad531c68f77c5dc6fdb15d47`
- `xml-versions/182_A-20260701.xml` : `4365b6aafc1d4e190df6b567f7d68acf4288a380560fcfd1eb9a4e9b1cda9b1d`
- `xml-versions/182_A_bis-20201231.xml` : `1de891f4bda64e6125be1a388cada75e519e42fbcd2f62d730ce7ff806a635dc`
- `xml-versions/204_A-20190101.xml` : `fa9d5298a87ae808a190139167f6d9713b5ef3322127fc2f95d7b668dd1ed012`
- `xml-versions/204_B-20230101.xml` : `9a74bdb1f12f17a063058a6eefec957edd2422d9b9994b96da4dfb25fc113290`
- `xml-versions/204_E-20190101.xml` : `380551ca1d2885adf3bab80cf4f3b38971d6b5fbdd1124ac3ea6fc3ec4e190a1`
- `xml-versions/204_E-20250901.xml` : `69608e523fd970484ffd5c2c9eae77b8878af7a62927c829d19924737fea0a3a`
- `xml-versions/204_F-20190101.xml` : `01a6d11884821dfdc64b7c691c9464ae45332d811843f77720cbfd4d62380d2f`
- `xml-versions/204_H-20240602.xml` : `5eeac6011df89cf02b4fe676d27c3034454fcdf02ccce25c653a49fa9f656d70`
- `xml-versions/204_H-20250216.xml` : `6152b163341cc4f2bbed15db71c652eb5bc94d7b9712853cf00a77380a0fff74`
- `xml-versions/204_H-20250619.xml` : `825342a811c4c58642811db5d726d86d7e88913580cef488c16a7e0eb550f553`
- `xml-versions/204_H-20260221.xml` : `79439ea677676ccfa8d20f64856f533e00105bdd995f2423d9b16aa1ebf7bc86`
- `xml-versions/204_H-20260701.xml` : `ecb8913dfb72a3a7dca244ea5ea3dff658daeb0a602a1cb3bd358927b7950289`
- `xml-versions/231-20250101.xml` : `2f00e4b12104a02ff4544c8ca79e2a23baaa54c0861f535bd6d2f305db5afeb9`
- `xml-versions/231-20250301.xml` : `0cad258fd8a4ba3e94b915b539d35329a503f7e8f0d17f0f3687a5e73251ef16`
- `xml-versions/231-20250619.xml` : `f3bea674d95b709d87aba72d5b222b371a1bf547e374b761ec2c18e7498e3075`
- `xml-versions/231-20260101.xml` : `036c4bf87cd55da471652c8900acb1a88986638da64f9781cc82b3951627bd65`
- `xml-versions/231-20260701.xml` : `d5440d211d1ee819d8e0a4fb3fcd364c3b081c60673cea0a53197acf7c8b7e17`
- `xml-versions/231-LEGIARTI000053154595.xml` : `5720a472899d05763e9061b434f74f41ee11602ff2a94e7e50c9e18d351f7251`
- `xml-versions/231-LEGIARTI000054567303.xml` : `7bdb4a9b3fc53ce2b90a1ed03ad7a6dfad4058dd2242342af09f9113141bcc93`
- `xml-versions/235_bis-20190524.xml` : `7822674997b786ea65af57934d4fa779bd4512df7b675776420dab53ec47e9ab`
- `xml-versions/293_B-20230101.xml` : `9c7b2818c79e7992648e0c7e3317a1fe70d5960458e031f8a7272e794d0b58c6`
- `xml-versions/293_B-20250101.xml` : `a88a93dd7b2f8842a9e633458cd9f67fb10d63d5032b3a124486ec9f506e3865`
- `xml-versions/293_B-LEGIARTI000051215135.xml` : `4a4c6033e2de319701390ccce63ecaa122486397d2cdbf27e7a3ab899acce936`
- `xml-versions/293_B-LEGIARTI000052488142.xml` : `52bc5a05a4a7f2e55492e3be8379e3e6fb3f25d5ead63eaa83b46f2ac4756ca6`
- `xml-versions/79-20110101.xml` : `4eb5e1abfbafbb0d9c5a7147734153b957dc4b8a4ac3757896415d0d01659a3c`
- `xml-versions/80_duodecies-20230101.xml` : `1e748f13ccda8f956031b942e4b0a2649100539bed4282f58b8b24be1ef1b552`
- `xml-versions/80_duodecies-20250216.xml` : `0069cb3e76cae53bf24e785f5fa08c2b9f297580197de665f73d96e35eb6e0a8`
- `xml-versions/80_quinquies-20100101.xml` : `71a57ff67649eb19fea9a39c4db1da7b190d947b5823e1eaa78431d89240af12`
- `xml-versions/81-20180101.xml` : `13b5c6c60d2e2022c510c5364afa089bdc051330b67a1806fee04a12f2fc4a6a`
- `xml-versions/81-20250101.xml` : `027edc7850c435153ea9a6326214cb8b0ad8fe2df48ec19191c12a0ed2bbd2ed`
- `xml-versions/81-20250619.xml` : `3acea1c89c8d27181e21705799cb5340b454ccc2dac0da4e7828720dab25a3c0`
- `xml-versions/81-20260101.xml` : `c56192f0da9ef0c0ab86815df893daf5b58eb08d45aca17ab89ef0f59fbe5480`
- `xml-versions/81-20260221.xml` : `f9fe772afb0cd22bad07848394c7e45a7ed8b8af3ad7c52bba6dfebe4416a921`
- `xml-versions/81-20260701.xml` : `f09bc189e5ec81a2c3dfaa0ec56abc7f1d4fca3881882866db6c1ef05c96c081`
- `xml-versions/81-20260819.xml` : `f3ec73bc3468b5f561ead9064fe91fe630b1c6295edab5cf947f3dc33069a161`
- `xml-versions/81-20261031.xml` : `0d624f50ab233359903cafe0d4b7f8045942db0ec016be9976ecc9e5e9ad26f8`
- `xml-versions/81-20290101.xml` : `f5fbc13d1fda38f93812b9fa8096d9d3c03729cf4989d192fa7e1b84fcb1e327`
- `xml-versions/81_bis-20140712.xml` : `7c2cd3bd79e8a963499fb75aaf541cf84ea15341dfde3f1a26fcaa4742ff4e01`
- `xml-versions/81_quater-20220818.xml` : `97c24d8f0685ad16a3ad59c6bf3dba1e562adb6e4cc96925c5023b77abe827a7`
- `xml-versions/82-20120507.xml` : `45be01a7f850808da8f23c954ffe055a9337e5174f792426bb34cdcd31241da0`
- `xml-versions/83-20240602.xml` : `91c239feaa7f6effae8ccbe3e6e47bb69e9f023759f268b25c120fdfbf8784db`
- `xml-versions/83-20250619.xml` : `1123a9cd3dd91b2bbef4a7e4b11cae9b520cff7ab2622b72097c5f93f818511c`
- `xml-versions/83-20260221.xml` : `52a875abd2d704ea4153a04500d10aa0701829d41f5848cab92b010612a77805`
- `xml-versions/83-20260701.xml` : `2b3916aa1eb872511e8a9628f16c26ffcdafeaf1571abc0da4f18b4a9f6ada7c`
