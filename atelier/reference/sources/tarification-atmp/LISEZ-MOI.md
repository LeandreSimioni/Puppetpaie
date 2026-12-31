# La tarification des accidents du travail (AT/MP) : les arrêtés (relevés le 29/10/2026)

Les arrêtés ont été relevés par Léandre sur Légifrance depuis son poste (Légifrance refuse le conteneur), imprimés en PDF
tels que le site les sert, annexes dépliées ; leur transcription est faite par `pdftotext -layout`. Les articles du code de
la sécurité sociale qu'ils appliquent (D. 242-6-2, D. 242-6-14) sont relevés depuis LEGI dans
`../code-de-la-securite-sociale/xml/`.

| fichier | ce que c'est | URL | SHA-256 |
|---|---|---|---|
| `dila-jorf-arrete-tarification-atmp-2027.txt` et ses `.xml` | Arrêté du 30 décembre 2026 relatif à la tarification des risques AT/MP pour l'année 2027 (NOR SFHS2634648A, JORF n° 0305 du 31/12/2026), relevé dans la base JORF de la DILA le 31/12/2026 ; quatre de ses taux, colonne nationale, sont dans `bareme.json`, `risques_atmp` ; il n'a plus d'annexe 3 : la colonne « Alsace-Moselle » de l'annexe 1 donne les taux de ces trois départements, pas encore dans les données | https://www.legifrance.gouv.fr/eli/arrete/2026/12/30/SFHS2634648A/jo/texte | en bas |
| `legifrance-arrete-tarification-atmp-2026-complet-20261029.pdf` | Arrêté du 30 décembre 2025 relatif à la tarification des risques AT/MP pour l'année 2026 (NOR SFHS2536273A, JORF n°0306 du 31/12/2025), version initiale, ses trois annexes dépliées | https://www.legifrance.gouv.fr/eli/arrete/2025/12/30/SFHS2536273A/jo/texte | `a22476fa…7c03fe` |
| `legifrance-arrete-tarification-atmp-2026-complet-20261029.txt` | Sa transcription (`textes lire-pdf`, ses tableaux en rangées) | — | `9ad8ea91…19ee9ba` |
| `legifrance-arrete-tarification-atmp-2025-complet-20261029.pdf` | Arrêté du 29 avril 2025 relatif à la tarification des risques AT/MP pour l'année 2025 (NOR TSSS2510229A, JORF n°0102 du 30/04/2025), version initiale, ses trois annexes dépliées | https://www.legifrance.gouv.fr/eli/arrete/2025/4/29/TSSS2510229A/jo/texte | `89f20200…c09f8d` |
| `legifrance-arrete-tarification-atmp-2025-complet-20261029.txt` | Sa transcription (`textes lire-pdf`, ses tableaux en rangées) | — | `0937b0f1…6e73a1` |
| `legifrance-arrete-tarification-atmp-1995-20261029.pdf` | Arrêté du 17 octobre 1995 relatif à la tarification des risques AT/MP (NOR SANS9502262A), version consolidée en vigueur au 29/10/2026 : règles de classement et nomenclature | https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000555723 (par son NOR, à vérifier au prochain relevé) | `21a84c1e…ea20499` |
| `legifrance-arrete-tarification-atmp-1995-20261029.txt` | Sa transcription | — | `8820081a…c9c57e33` |
| `legifrance-decret-2026-951-atmp-niveau-entreprise-20261030.pdf` | Décret n° 2026-951 du 13 octobre 2026 généralisant le calcul des taux de cotisation AT/MP au niveau de l'entreprise (NOR TRSS2625216D, JORF n°0240 du 14/10/2026), version initiale, relevé par Léandre le 30/10/2026 | https://www.legifrance.gouv.fr/eli/decret/2026/10/13/TRSS2625216D/jo/texte | `5faecc11…0d445cde8` |
| `legifrance-decret-2026-951-atmp-niveau-entreprise-20261030.md` | Sa transcription, à la main (le PDF n'a pas de couche de texte lisible) | — | `7bdae1eb…bd88cca0` |

## Ce qu'on en lit

- **Arrêté du 30/12/2025** (transcription 2026) : **article 1** (l. 32-37) : « Les taux nets collectifs visés aux articles
  D. 242-6-11 et D. 242-6-18 à D. 242-6-23 du code de la sécurité sociale sont fixés par l'annexe 1 » ; **article 4**
  (l. 54-60) : ceux de l'article D. 242-35, « applicables dans les départements du Haut-Rhin, du Bas-Rhin et de la
  Moselle », par l'annexe 3 ; **article 5** (l. 63-70) : les activités visées au I de l'article D. 242-6-14 sont celles de
  l'annexe 1 « pour lesquelles le taux net est suivi des lettres TC » ; **article 6** : il s'applique aux cotisations de 2026.
  L'arrêté du 29/04/2025 dit la même chose pour 2025 (transcription 2025, articles 1 à 6).
- **Annexe 1**, les risques qu'une structure du spectacle peut se voir notifier (2026, l. 486-551 ; 2025, l. 474-525) :
  - **92.3AD**, « Création et interprétation littéraires et artistiques (y compris les artistes). (3) Services annexes des
    spectacles (tout intermittent du spectacle). », **TC**, **1,50 %** en 2026, **1,65 %** en 2025 ; note (3) : « Y compris la
    décoration sur émail, sur faïence et sur porcelaine (non annexée à une fabrique) » ;
  - **92.1CC**, « Production de films et de programmes pour le cinéma, la télévision, la radiodiffusion, etc. …
    Enregistrement sonore et édition musicale. Distribution et projection de films. Activités photographiques (hors
    agences de presse). Gestion d'activités de spectacles et gestion d'activités culturelles et socio-éducatives. », sans TC,
    **1,07 %** (2026), **1,04 %** (2025) ;
  - **91.3EA**, « Associations culturelles et socio-éducatives ne gérant pas d'équipements. », **TC**, **1,20 %** (2026),
    **1,22 %** (2025) ;
  - **92.7CC**, « Attractions foraines avec et sans montage de manèges ou de chapiteaux (5), et autres spectacles et services
    récréatifs (6). », sans TC, **1,78 %** les deux années ; (5) : « les cirques ambulants, les ménageries et toutes
    attractions mues par la force motrice, mécanique ou électrique » ; (6) : « bal, dancing, patinage, curiosités
    naturelles, spectacles son et lumière, parcs zoologiques, parc d'attractions et de loisirs ».
- **Annexe 3** (Alsace-Moselle), par groupes (2026, l. 1495-1600 ; 2025, l. 1379-1484) : 91.3EA et 92.1CC au **groupe 1**
  (1,23 % en 2026, 1,00 % en 2025) ; 92.3AD et 92.7CC au **groupe 3** (3,34 % en 2026, 3,42 % en 2025). L'annexe 3 ne porte
  pas de lettres TC : le moteur ne pose pas ces taux de lui-même (le taux se saisit).
- **2027 : l'annexe 1 porte une colonne « Alsace-Moselle »** (3,30 % en 92.3AD et 92.7CC, 1,31 % en 92.1CC et 91.3EA) sur la
  même rangée que le taux national et les lettres TC ; l'article 1 dit que ce sont les taux nets collectifs de D. 242-35. Le
  moteur la lit, et inscrit le taux d'un risque TC comme ailleurs.
- **D. 242-6-14, I** (`../code-de-la-securite-sociale/xml/D242-6-14.xml`) : « Les établissements exerçant une activité dont
  la liste est fixée par arrêté du ministre chargé de la sécurité sociale conservent un taux de cotisation collectif quel
  que soit leur effectif de salariés ». Avec l'article 5 : **le taux d'un risque « TC » est le taux collectif de l'annexe 1,
  quel que soit l'effectif**.
- **D. 242-6-2** (`../code-de-la-securite-sociale/xml/D242-6-2.xml`) : tarification collective sous 20 salariés, mixte de
  20 à 149, individuelle à 150 et plus (effectif global de l'entreprise, R. 130-1). Un risque sans « TC » n'a le taux
  collectif de l'annexe que sous 20 salariés ; au-delà, son taux est celui que la CARSAT notifie.
- **Arrêté du 17/10/1995, article 1, I, 1°** (transcription, l. 31-38) : le classement d'un établissement « est effectué
  en fonction de l'activité exercée » ; plusieurs activités : « son activité principale, qui est celle exercée par le plus
  grand nombre de salariés » ; à égalité, celle qui « engendre le risque le plus important ». **III** (l. 73-79) : le taux
  « fonctions support » se demande, mais « ces dispositions ne s'appliquent pas aux établissements dont le taux est fixé en
  application de l'article D. 242-6-14 » : pas de taux bureau (« B ») en 92.3AD ni en 91.3EA.
- **La norme DSN** (`../../norme-dsn/texte/bloc-S21.G00.40.txt`, l. 1224-1252 et 1303-1315) : le code risque
  (S21.G00.40.040) se lit sur la notification de la CARSAT, « B » compris s'il y est ; l'employeur ne déclare qu'un code
  qui lui a été notifié ; sans notification, **999ZZ**, et alors le taux (S21.G00.40.043) est interdit (SIG-11).
  **Aucun texte déposé ne dit ce que le bulletin cotise sous 999ZZ** : le moteur ne calcule pas de paie sans taux et le dit.

## Où le moteur s'en sert

- `logiciel/donnees/bareme.json` (2025 à 2027), `risques_atmp` : les cinq codes (92.3AD, 92.1CC, 91.3EA, 92.7CC,
  999ZZ), leur libellé tel que l'annexe 1 l'écrit, leur taux, leur « TC » et leur groupe de l'annexe 3 ; `_source` cite ce
  dossier.
- `droit::bareme::risques_atmp`, `droit::bareme::taux_de_l_arrete` : la lecture de cette table ; le taux d'un risque TC
  (et celui d'un autre établissement nouvellement créé, D. 242-6-17) ; en Alsace-Moselle, le taux de sa colonne à partir de 2027, rien avant.
- Le code risque et le taux du siège et de chaque autre établissement sont une case de la configuration, datée
  (`taux_atmp` : code, taux, `depuis`, `provenance` ; `routes::atmp`) : chaque ligne vaut à partir de sa date,
  écrite par l'import, la notification reçue, la saisie, et le taux collectif de l'annexe 1 de l'arrêté pour un risque
  « TC » (D. 242-6-14, I), que `routes::atmp::inscrire_l_arrete` inscrit au 1er janvier, à l'ouverture, dès que
  le socle livré porte l'arrêté de cette année : l'arrêté est « pour l'année » qu'il nomme (son titre), et `risques_atmp`
  porte cette année (`annee`, lue par `droit::bareme::arrete_de_l_annee`) ; l'arrêté de 2026 ne s'inscrit pas en 2027. La paie ne lit que la case (`droit::bareme::taux_atmp_applique`) ; la ligne d'un
  risque sans TC (ou en Alsace-Moselle) continue une année au plus, avec un avis, et le taux notifié se demande. La
  fiche Employeur dit, dans le « i » de la case AT/MP, le taux en vigueur, celui d'avant et celui à venir (`routes::atmp::dit_de_la_case`),
  `declarations::demarrage::poses` dans « Pour démarrer ».
- `routes::importation::parametrage` : le code risque et le taux qu'une DSN importée déclare (S21.G00.40.040, .043).
- **Le décret n° 2026-951 du 13/10/2026** (transcription `legifrance-decret-2026-951-atmp-niveau-entreprise-20261030.md`) :
  pour les cotisations dues **à compter de 2027**, une entreprise en tarification individuelle ou mixte a un taux
  déterminé au niveau de l'entreprise « pour chaque établissement ou groupe d'établissements appartenant à la même
  catégorie de risque » (art. 1, D. 242-6-1 ; art. 5) ; un établissement nouvellement créé dans une catégorie de risque
  que l'entreprise n'a pas encore, et toute entreprise en tarification collective, ont les **taux nets collectifs**
  l'année de la création et les deux années civiles suivantes (art. 4, D. 242-6-17). **Le moteur ne s'en sert pas
  encore** : le taux par établissement est au ticket #311 ; D. 242-6-17 dit le taux d'un établissement nouveau, pas ce
  que le bulletin cotise sous 999ZZ avant la notification (ticket #307).
- **Les autres établissements** (Configuration › Entreprise › Avancé) : chacun son code risque et son taux
  (`etablissements[].taux_atmp`, D. 242-6-1, `../code-de-la-securite-sociale/xml/D242-6-1.xml`) ; le classement suit l'activité
  exercée dans l'établissement (arrêté du 17/10/1995, art. 1, I, 1°). Un code laissé vide prend celui de la compagnie pour
  l'année de l'ouverture (une INFÉRENCE, dite à l'écran avec ces textes : `routes::fiches::ecrire_etablissements`,
  `routes::atmp::d_un_etablissement`) ; un taux laissé vide est celui de l'annexe 1 pour un risque « TC »
  (`droit::bareme::taux_atmp_applique`, lu par `bareme_atmp` pour la compagnie comme pour ses établissements). Tout autre
  taux se saisit tel que la CARSAT le notifie à l'établissement.
- **Le taux d'une année pas encore notifié** : celui de l'année d'avant continue, une année au plus
  (`droit::bareme::taux_atmp_applique`). C'est une INFÉRENCE tirée de l'exemple de la fiche 863 de net-entreprises : un
  taux notifié en novembre avec effet au 1er janvier, les mois déclarés à l'ancien taux restant à régulariser.
  La DSN suivante annule ces mois et les redéclare au nouveau taux (guide Urssaf des régularisations v5.2, § 3.5 ;
  `../net-entreprises-base-connaissances/net-entreprises-fiche863-code-risque-taux-atmp-20250409.txt`).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `dila-jorf-arrete-tarification-atmp-2027-article-1.xml` : `73cac75979c138c7b107c83e236eef123f17881c643a1057687e32650122d707`
- `dila-jorf-arrete-tarification-atmp-2027-article-2.xml` : `7cbc7346c8deea373ee22de0ebf27df53ff6cd1f059e2a951810f2d1cd21e6cd`
- `dila-jorf-arrete-tarification-atmp-2027-article-3.xml` : `cb02deaca06f92ca637b6ccbef4b9a5f66bbd2d8bfb01db2fe18e549f58b57b5`
- `dila-jorf-arrete-tarification-atmp-2027-article-4.xml` : `0ce63b1fa5d2945a653dc86afc63be696f89844bf36fc9660f716dce6466c569`
- `dila-jorf-arrete-tarification-atmp-2027-article-5.xml` : `fcffef149ef30575323c44e10075c3bb31a4261d26d3788225c3837df07c85ab`
- `dila-jorf-arrete-tarification-atmp-2027-article-6.xml` : `78c09fb168e31e8c050cc3afa11dad54afff1343b54ba411cde899bd525419e4`
- `dila-jorf-arrete-tarification-atmp-2027-article-7.xml` : `eff3ead2b59cba0f3323998468a9b9fc937359539dddaaa76c2c899778b42df9`
- `dila-jorf-arrete-tarification-atmp-2027-article-annexe-1.xml` : `e921f1b95011ff884263e00dbc02d7ced9312d24b5a18a5f68ea22af6eeb1e70`
- `dila-jorf-arrete-tarification-atmp-2027-article-annexe-2.xml` : `bb1e03015357662a897a12f0980cec6c6e41569e2c374646025fe423200264f3`
- `dila-jorf-arrete-tarification-atmp-2027-texte.xml` : `8620d2f02ac580bc2ddaa88f688d6590492e10c3bc18d9e1c93b9997f1cf0415`
- `dila-jorf-arrete-tarification-atmp-2027.txt` : `0a0b8bb1cf51c62791106768144ba41586ed3f5c176d8a8e2e1dcaca5739dfa9`
- `legifrance-arrete-tarification-atmp-1995-20261029.pdf` : `21a84c1e93833b1e3c5bce2e7b68c41a29026456953a33f0cdaa36b51ea20499`
- `legifrance-arrete-tarification-atmp-1995-20261029.txt` : `8820081a262013f106344733cc535b537db5bc9bfeb15459f2fce349c9c57e33`
- `legifrance-arrete-tarification-atmp-2025-complet-20261029.pdf` : `89f20200f2805c58954e3b025edf0e90e90d84ffe15bed8ee2aa5e8e1bc09f8d`
- `legifrance-arrete-tarification-atmp-2025-complet-20261029.txt` : `97a012a47475bb9f06ce976e9b0cb341f32cdb2eea903e0af9d804cd1d3214ad`
- `legifrance-arrete-tarification-atmp-2026-complet-20261029.pdf` : `a22476faa234efa328eb8ece653c96a469c04a20524ca5e10bcb81d68c7c03fe`
- `legifrance-arrete-tarification-atmp-2026-complet-20261029.txt` : `775238cc3e513952b55dd71be94acb68479e68decc09b50b6d4deffb970a6d3d`
- `legifrance-decret-2026-951-atmp-niveau-entreprise-20261030.md` : `7bdae1eb1ab66be26fd27fcc79e16960c9a04337fe56d9a456a68355bd88cca0`
- `legifrance-decret-2026-951-atmp-niveau-entreprise-20261030.pdf` : `5faecc114da3152f260bbc4235fa8551ede66381b78da58728d0ace0d445cde8`
