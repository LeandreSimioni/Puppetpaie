# Les communes du code officiel géographique depuis 1943 (Insee)

| fichier | ce que c'est | relevé |
|---|---|---|
| `insee-cog-communes-depuis-1943-20260101.csv` | **« Communes depuis 1943 »**, COG au 1er janvier 2026, Insee : `https://www.insee.fr/fr/statistiques/fichier/8740222/v_commune_depuis_1943.csv` (page : `https://www.insee.fr/fr/information/8740222`) ; 42 333 couples (code, nom daté) | relevé le 21/12/2026 |
| `insee-cog-communes-outremer-depuis-1943-20260101.csv` | **« Communes des collectivités d'outre-mer depuis 1943 »**, même page : `…/v_commune_outremer_depuis_1943.csv` ; 830 couples | relevé le 21/12/2026 |
| `insee-cog-codes-extension-20260101.csv` | **« Codes extension et territoire de rattachement »**, même page : `…/v_codes_extension_2026.csv` ; 527 codes | relevé le 21/12/2026 |

Les trois sont en CSV, champs entre guillemets, séparés par des virgules, lignes en CRLF, gardés tels quels. Le dessin
de chaque fichier est déposé avec la page de téléchargement (`insee-cog-pays/insee-cog-2026-page-telechargement-20260101.txt`,
l. 524-548 pour les codes extension, l. 715-830 pour les communes depuis 1943).

## Ce qu'on en lit

- **Communes depuis 1943** : une ligne par code et par nom, `COM` (le code), `LIBELLE`, `DATE_DEBUT`, `DATE_FIN`. La
  fin est le jour où le couple suivant commence (l'exemple du dessin : 01004 s'appelle Ambérieu jusqu'au 31/03/1955,
  et Ambérieu-en-Bugey à partir de ce jour, avec `DATE_FIN` du premier au 31/03/1955) : un nom couvre son début, pas sa
  fin. Un couple sans fin est le nom d'aujourd'hui. Le fichier d'outre-mer a le même dessin, sa colonne de code
  s'appelle `COM_COMER`.
- **Codes extension** : `CODE_EXT`, le code que le numéro de sécurité sociale porte ; `CODE_GEO` et `LIBGEO`, le
  territoire qu'il désigne (13155 → 13055 Marseille ; 97609 → 97209 Fort-de-France ; 91011 → 99352 Algérie). Les
  noms d'un code extension sont ceux de son territoire, quand c'est une commune et qu'elle porte ce nom ; un pays n'est
  pas une commune, et rien ne se propose pour lui.
- 33 codes extension sont aussi le code d'une vraie commune (97609 : Fort-de-France, et Kani-Kéli, à Mayotte) : le
  code est une extension jusqu'au jour où la commune le prend, puis le code de la commune. C'est une inférence (un code
  ne nomme qu'un lieu à la fois au répertoire), aucun texte déposé ne datant ces extensions.

## Pourquoi

La DSN demande le lieu de naissance « tel qu'enregistré à l'état civil » (S21.G00.30.007), donc le nom que la commune
portait le jour de la naissance ; les caractères 6 à 10 du numéro de sécurité sociale sont le code de ce lieu (schéma
du NIR, `insee-nir-siret/`), et peuvent être un code extension.

## Où le moteur s'en sert

- `logiciel/donnees/communes-de-naissance.csv` est ce que le logiciel en lit (`sources.json`,
  `insee-cog-communes-depuis-1943`, `insee-cog-communes-outremer-depuis-1943`, `insee-cog-codes-extension`) : par code,
  chaque nom avec son début et sa fin, les codes extension compris (`moteur-atelier reduire-tables`,
  `droit::communes_de_naissance::pour_le_logiciel` ; les fichiers déposés restent entiers, et le test `referentiels`
  vérifie l'une par les autres).
- `droit::communes_de_naissance` la lit : la fiche d'un salarié propose sa commune de naissance depuis son numéro de
  sécurité sociale et sa date de naissance (`routes::fiches::rendue`, `proposer_au_salarie`), et la page « Remplir ma
  fiche » en fait autant (`atelier/site/fiche/naissance/`, `documents::fiche_questionnaire::communes_de_naissance_publiees`).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `insee-cog-codes-extension-20260101.csv` : `8d9c77ffa087bde81bd066f3404724354893cc753b76f54cbdfb916ea27b965e`
- `insee-cog-communes-depuis-1943-20260101.csv` : `08c532ed8dade0a048aa4e1d72b8a25852a3aa05ce79c7911276031235d6eeee`
- `insee-cog-communes-outremer-depuis-1943-20260101.csv` : `d2e2d3b376540d5c5e624e1cdf3d6a1959f6f24d6763268eec67883fe82ce748`
