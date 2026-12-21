# La base officielle des codes postaux de La Poste

| fichier | ce que c'est | relevé |
|---|---|---|
| `laposte-hexasmal-20261221.csv` (en-tête en Latin-1, lignes en ASCII, séparateur `;`, gardé tel quel) | **« Base officielle des codes postaux »** (laposte-hexasmal), La Poste, data.laposte.fr, **licence Etalab Open Licence 2.0** : `https://data.laposte.fr/data-fair/api/v1/datasets/laposte-hexasmal/raw` (page : `https://data.laposte.fr/datasets/laposte-hexasmal`), publiée le 17/11/2026 ; 39 192 lignes, 6 328 codes postaux | relevé le 21/12/2026 |

Données sous Licence Ouverte (Etalab 2.0) : republiées ici telles quelles, avec leur source.

## Ce qu'on en lit

- Une ligne par commune, par code postal et par lieu-dit : `Code_commune_INSEE`, `Nom_de_la_commune` (en capitales,
  sans accents : « PARIS 12 », « ST ELOI »), `Code_postal`, `Libellé_d_acheminement`, `Ligne_5` (le lieu-dit, souvent
  vide). Exemple : le 58000 a quatre communes (CHALLUY, NEVERS, SERMOISE SUR LOIRE, ST ELOI).
- Le libellé d'acheminement est ce qu'une adresse porte sous son code postal ; il diffère du nom de la commune sur 374
  lignes (le 11560 : la commune FLEURY s'achemine « FLEURY D AUDE »). Le logiciel écrit l'acheminement, et montre
  « FLEURY D AUDE (FLEURY) » quand les deux diffèrent ; un nom déjà écrit se reconnaît par l'un ou par l'autre.
- Les codes CEDEX n'y sont pas : une adresse en CEDEX, comme une adresse à l'étranger, écrit sa commune elle-même ; pour
  son versement mobilité, le logiciel demande alors le code postal de la commune.

## Où le moteur s'en sert

- `logiciel/donnees/communes.csv` est ce que le logiciel en lit (`sources.json`, `laposte-codes-postaux`) : chaque commune d'un code
  postal une fois, sans ses lieux-dits, son acheminement écrit vide quand c'est son nom (`moteur-atelier reduire-tables`,
  `droit::communes::pour_le_logiciel` ; la base déposée reste entière, et le test `referentiels` vérifie l'une par l'autre). Elle est lue par
  `droit::communes` : après un code postal, la commune d'une adresse se choisit dans la liste de ses communes (les
  fiches Employeur et Salarié, le simulateur, la page « Remplir ma fiche », `atelier/site/fiche/communes/`), et son code
  INSEE s'en déduit : celui de la commune du siège, ou d'un autre établissement, dit son versement mobilité (`droit::contexte`,
  `versement_mobilite_du_siege` ; `droit::bareme::surcharger`).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `laposte-hexasmal-20261221.csv` : `f921ac020ca3b9efebd8f0d01782555fb70d63d1ae36535109c67e4a74bd6e22`
