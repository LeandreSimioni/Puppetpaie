# Arrêté du 4 décembre 2026 : la liste du champ de l'annexe VIII est modifiée

Relevé le 22/12/2026 dans l'open data du Journal officiel de la DILA (`echanges.dila.gouv.fr/OPENDATA/JORF/`, livraison
`JORF_20261206-205548.tar.gz`). NOR PRMG2631209A, JORF n° 0285 du 6 décembre 2026, texte n° 5 (JORFTEXT000055195536). Les
XML sont ceux que la DILA sert ; le `.txt` est leur transcription.

## Ce qu'on en lit

L'avenant n° 3 du 8 octobre 2026 à la convention d'assurance chômage du 15 novembre 2024, « portant modification de la liste
relative au champ d'application de l'annexe VIII », est obligatoire pour tous dès l'entrée en vigueur de l'arrêté. L'arrêté
ne reproduit pas l'avenant, transmis par Léandre le 22/12/2026 : `unedic-avenant-3-liste-annexe-viii-20261008.pdf` (Unédic,
27 pages ; `.txt` : `pdftotext -layout`).

- **Art. 1er** : il remplace trois points de l'article 71 de l'annexe VIII, et eux seuls : le 2 (production
  cinématographique, 3097), le 4 (création et événement, 3252, qui prend la place de la 2717) et le 9 (télédiffusion,
  3241). Les points 6 et 7 (spectacle vivant, 1285 et 3090) ne changent pas.
- Des fonctions entrent, d'autres sortent : « Secrétaire de production cinéma » n'est plus au point 2.
- **Les codes NAF de l'employeur**, à compter du 1er janvier 2027 : 3252, 59.11 J, 59.12 Y, 59.20 Y et 90.39 H ; 3241,
  60.20 G et 60.20 H. Le point 2 ne donne que les codes de l'ancienne nomenclature (59.11 B et 59.11 C).
- **Art. 2** : en vigueur « au lendemain de la publication de son arrêté d'agrément », soit le 7 décembre 2026.

## Où le moteur s'en sert

`logiciel/donnees/emplois-base.json` : `avenant_aux_listes` cite l'avenant et le jour où son arrêté est publié (le 06/12/2026) ;
`sur_la_liste` dit les métiers qu'il fait entrer (`entre`) ou sortir (`sort`) des listes 2 (3097), 4 (3252) et 9 (3241), lu par `droit::emplois::SurLaListe` ; les
inférences de lecture sont dans la `note` du catalogue. Les autres métiers viennent de la convention du 15 novembre 2024
(`../plafond-intermittents/unedic-annexe8-convention-20241115.txt`). Les fonctions neuves qui n'ont pas encore de métier au
catalogue (3097 : assistant de direction de casting... ; 3241 : chef de car, technicien décor...) y entrent quand le
logiciel ouvre leur convention.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `dila-jorf-agrement-avenant-3-annexe-viii-20261206-article-1.xml` : `8d9cc7763f0549cf9f1487d664abfb2f72132f734c7aac3a888e6851a02d9298`
- `dila-jorf-agrement-avenant-3-annexe-viii-20261206-article-2.xml` : `cfb8994c5974af6fe30c690264c2bdd3bf60908de61e4acec7e5b2e2c7392669`
- `dila-jorf-agrement-avenant-3-annexe-viii-20261206-texte.xml` : `53c01cedc6f17c5ce297e63a3ab3b7a4d2b864025391db5e4f3ea5fd470e885e`
- `dila-jorf-agrement-avenant-3-annexe-viii-20261206.txt` : `5777b21ebe656f3b2c60dfbf2e0f64aae51e666b5a9c427ff68c4367d3971fbf`
- `unedic-avenant-3-liste-annexe-viii-20261008.pdf` : `01fdfda4ca08d2560cf99be085c0ab515cfe3017a0328c86367d1a8ff1670f0e`
- `unedic-avenant-3-liste-annexe-viii-20261008.txt` : `28e38d2334f7515dd5ecde1c8c16e9da4e0ad220600527a04908108340f04a2d`
