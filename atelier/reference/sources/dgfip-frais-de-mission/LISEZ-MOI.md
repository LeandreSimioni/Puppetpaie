# Les indemnités de mission à l'étranger et les taux de chancellerie (DGFiP)

Deux jeux de données de la DGFiP, publiés sur data.economie.gouv.fr, exportés en CSV par Léandre le 03/11/2026 (le site
refuse le conteneur du nuage) :

| fichier | jeu de données | ce qu'il dit |
|---|---|---|
| `dgfip-frais-de-mission-etranger-20261103.csv` | <https://data.economie.gouv.fr/explore/dataset/dgfip-frais-de-mission-etranger/> | l'indemnité journalière de mission par pays (`code_pays`, `nom_pays`), en monnaie locale (`code_monnaie`), et sa date d'effet (`date`) ; 961 lignes |
| `dgfip-taux-de-change-20261103.csv` | <https://data.economie.gouv.fr/explore/dataset/dgfip-taux-de-change/> (l'identifiant du jeu est confirmé par sa fiche, `dgfip-taux-de-change-fiche-20261201.json`) | le taux de chancellerie d'une monnaie (`monnaie_source`) pour un pays (`code_pays`), en euros pour une unité (`taux`), daté (`date`, le 1er ou le 16 du mois, quand il change) ; 24 168 lignes |
| `dgfip-taux-de-change-20261119.csv` | le même jeu, exporté le 19/11/2026 par Léandre sur son poste (le fichier servi se nomme `dgfip-taux-de-change.csv` : l'identifiant du jeu est donc bien celui-là) | les mêmes colonnes ; 24 256 lignes. Il ne dit pas plus que le premier de quel jour est le taux d'une mission : l'inférence ci-dessous reste une inférence |
| `dgfip-taux-de-change-fiche-20261201.json`, `dgfip-frais-de-mission-etranger-fiche-20261201.json` | la fiche de chaque jeu, servie par l'API du catalogue le 01/12/2026 (<https://data.economie.gouv.fr/api/explore/v2.1/catalog/datasets/dgfip-taux-de-change>, `…/dgfip-frais-de-mission-etranger`) | `"dataset_id": "dgfip-taux-de-change"`, titre « DGFIP - Taux de change (chancellerie) », description « Taux de chancellerie en vigueur avec historique complet. Mise à jour mensuelle », éditeur DGFIP ; `"dataset_id": "dgfip-frais-de-mission-etranger"`, « Barème des frais de mission en cours ». Les identifiants qu'emploie `moteur-atelier releve-missions` sont les bons. Ni l'une ni l'autre ne dit de quel jour est le taux d'une mission |
| `dgfip-webpays-20261103.txt`, `dgfip-webmonn-20261103.txt` | (les mêmes, tables annexes) | les pays et les monnaies, avec leurs remplacements |

**Ce qu'on en lit.**
- Le montant en vigueur est `groupe_1` (les groupes 2 à 5 sont à zéro depuis la réforme de 2006 : un seul taux par pays).
  Il vaut jusqu'à la ligne suivante du même code : une période saisonnière est une suite de lignes datées (New York :
  `2026-01-01` 360 USD puis `2026-09-01` 490 USD ; l'Afrique du Sud : `2025-12-15` 185 € puis `2026-03-02` 138 €). La
  table ne porte une saison qu'une fois publiée : d'où le relevé avant chaque publication.
- Une ville que l'annexe de l'arrêté du 3 juillet 2006 distingue a son propre code : `NY` New York, `VT` Toronto, `VV`
  Vancouver, `TY` Tokyo, `VL` Lomé, `NV` Abuja, Lagos et Port-Harcourt (`logiciel/donnees/missions/villes.json`). `LG`
  (Luxembourg-ville, 2006) n'a plus de ligne à l'annexe : un code qu'aucune liste ne nomme n'est pas proposé.
- Les valeurs sont celles de l'annexe en vigueur depuis le 27/11/2025 (`../arrete-2006-indemnites-de-mission/`) :
  Allemagne 240 €, Espagne 212 €, États-Unis 360 USD, Sénégal 91 800 XOF, Belgique 206 €.
- INFÉRENCE : la conversion en euros se fait au taux de chancellerie en vigueur le jour de la mission (la dernière ligne
  de la monnaie pour ce pays dont la date ne le passe pas). Aucun texte déposé ne dit quel taux : le décret n° 2006-781
  (`../decret-2006-781-deplacements/`) renvoie les taux à un arrêté et ne parle ni de monnaie ni de change ; la page
  Urssaf renvoie au site des taux de chancellerie (`../urssaf-frais-professionnels/urssaf-frais-professionnels-20261030.txt`
  l. 913-914), et cette page de la DGFiP (`economie.gouv.fr/dgfip/mission_taux_chancellerie/frais`) refuse le conteneur
  (403, 01/12/2026) : elle reste à relever. Seul un guide d'établissement public la soutient, et il ne fonde rien seul
  (« taux de chancellerie en application au moment de la mission », `../frais-de-mission-fonction-publique/`).
  La colonne « Paiement contre valeur en monnaie locale » de la table des indemnités n'est pas lue.

**Où le moteur s'en sert.** Les deux CSV se livrent dans `logiciel/donnees/missions/` (`indemnites.csv`, `change.csv`),
réduits à ce qu'une paie peut lire : pour chaque lieu, les lignes en vigueur depuis le 1er janvier de la plus ancienne
année dont un barème est livré (`droit::missions::pour_les_paies` ; 2025 au 03/11/2026 : 87 Ko au lieu de 1,3 Mo pour
les taux). Les tables entières restent ici. `droit::missions` les lit, `engagement::frais_au_dela` en tire la limite d'un
jour à l'étranger (le choix « Lieu » d'une ligne de nuitée ou de repas). `moteur-atelier releve-missions`
(`atelier/sources/atelier/src/releve/missions.rs`) les relève par l'API d'opendatasoft avant chaque publication,
les dépose ici, datées et entières, et livre la part lisible.

`dgfip-bareme-frais-de-mission-etranger-20261201.pdf` : la page « Barème des frais de mission à l'étranger » de la DGFiP
(economie.gouv.fr/dgfip, rubrique des taux de chancellerie), enregistrée en PDF par Léandre le 01/12/2026, le nuage n'y
ayant pas accès. Elle liste les jeux de données (taux de change, frais de mission, pays, monnaies) et renvoie à
« Modalités de conversion et d'arrondis » et « Frais de déplacement temporaire (définition) » ; elle ne dit pas le jour
du taux de change qu'une mission prend.

`dgfip-frais-deplacement-temporaire-etranger-outre-mer-20261201.pdf` : la page « Frais de déplacement temporaire des
personnels de l'Etat à l'étranger et en outre-mer » de la DGFiP, enregistrée en PDF par Léandre le 01/12/2026, et la
transcription du passage utilisé (`.txt`) : l'indemnité de mission « recouvre les frais d'hébergement et de
restauration, à raison respectivement de 65 et 35 % » du montant. Avec le guide de l'UBFC
(`../frais-de-mission-fonction-publique/`), c'est le second émetteur qui découpe l'indemnité en 65 % de logement et
35 % de repas : `droit::missions::reduite` ajoute les réductions de l'art. 2 de l'arrêté du 3 juillet 2006 sur ce
découpage. Elle ne dit pas le jour du taux de change.

`dgfip-les-arrondis-20261201.pdf` : la page « Les arrondis » de la DGFiP (« Modalités de conversion et d'arrondis »),
enregistrée en PDF par Léandre le 01/12/2026. Elle porte sur le passage du franc à l'euro (période de transition
1999-2001) et ne dit pas le jour du taux de change d'une mission ; le moteur ne s'en sert pas.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `dgfip-bareme-frais-de-mission-etranger-20261201.pdf` : `c8ffdd097b52f9e314bc4ddf74594b87b176e34642d6e37ecbe3f54b48fd04eb`
- `dgfip-frais-deplacement-temporaire-etranger-outre-mer-20261201.pdf` : `3abf4b32c9ad0124a245bea5224d5c0ce9280f95d7d7ab35c1f49ea4c39fed34`
- `dgfip-frais-deplacement-temporaire-etranger-outre-mer-20261201.txt` : `afd1d99a03ade122c7e55092e9f018dee648599fc3c3cd1f27113e88d20e0a1a`
- `dgfip-les-arrondis-20261201.pdf` : `3002e44a5a0e02aa5064b7683efb7208c28c7eb92a8159de7fe09fd70f57e813`
- `dgfip-frais-de-mission-etranger-20261103.csv` : `aed19085ff268e6bb54b84f82bf57e0068884d1a6e1f56ddd9e2b32233ac2331`
- `dgfip-frais-de-mission-etranger-fiche-20261201.json` : `521385e85820c8ecc4d5f35d465b250e4b031f80ccc1dbae4080bbce4b33bc68`
- `dgfip-taux-de-change-20261103.csv` : `014055d4673e435af915c3432ad0545fb605cd630b426551b48131c25cef533c`
- `dgfip-taux-de-change-20261119.csv` : `8711735a535b42634db97eb4b67c4a500477527cb0da3445a7bf37934d652cd0`
- `dgfip-taux-de-change-fiche-20261201.json` : `fb5db7279356fbf1869aa123625f15d4c4d051c512d45dddeb6aab0eed7e4470`
- `dgfip-webmonn-20261103.txt` : `a6754bb13254b28adfcd1b12528671f91dc669942bd14e163c9cde2c57983990`
- `dgfip-webpays-20261103.txt` : `a52d5f31fb1b6d8d63f366cfdee062736e1ff836af9d498eef6cd5f46be33bb9`
