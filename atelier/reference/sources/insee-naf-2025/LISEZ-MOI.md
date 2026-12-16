# La NAF 2025 (INSEE) — structure et table de correspondance depuis la NAF rév. 2

## D'où ça vient

Deux fichiers de l'INSEE, **transmis par Léandre le 11/10/2026** depuis le poste, page insee.fr « NAF 2025 » :
`https://www.insee.fr/fr/information/8181066` (donnée par Léandre le 11/10/2026). Déposés tels que reçus, sans conversion.

| fichier | ce que c'est | date interne | SHA-256 (16) |
|---|---|---|---|
| `insee-naf-2025-structure-20241004.xlsx` | `Structure_NAF_2025_Maj_2024-10-04.xlsx` : la nomenclature NAF 2025 complète (onglet « NAF 2025 » : NACE Rev. 2.1, sous-classe NAF 2025, intitulé ; onglets sections, divisions, groupes, classes, sous-classes) | modifié le 04/10/2024 | `6bbb9b9affc7d547` |
| `insee-naf-2025-correspondances-naf-rev2-vers-naf-2025-20260107.xlsx` | `Correspondances_NAFrev2-NAF2025.xlsx` : pour chaque sous-classe NAF rév. 2 (2008), la ou les sous-classes NAF 2025 et le contenu qui y passe, avec le type (« Unique », « Multiple ») | modifié le 07/01/2026 | `8746ed6b5ec70dca` |

Transcriptions (extraites par `openpyxl`, lignes prises telles quelles) : les divisions **59, 60, 90 et 91** (audiovisuel,
radio-télé, création artistique et spectacle, patrimoine) de chaque fichier, dans les deux `.txt` à côté.

Et le texte qui les porte : `legifrance-decret-2025-736-naf-2025-20250731.mht` (page Légifrance
`https://www.legifrance.gouv.fr/loda/id/JORFTEXT000052019213/`, capturée par Léandre le 11/10/2026, SHA-256
`151a69440762f124`), transcription des visas et des articles 1 à 7 dans le `.txt` à côté. **Décret n° 2025-736 du
31/07/2025** (JORF du 01/08/2025) : art. 1er, la NAF 2025 est approuvée, « adaptation de la NACE Rév. 2.1 » ; **art. 2,
« entre en vigueur le 1er janvier 2027 »** ; art. 5, le code APE attribué par l'INSEE « ne saurait suffire à créer des
droits ou des obligations » ; art. 6, le décret de 2007 (NAF rév. 2) abrogé au 01/01/2027 pour la nomenclature
d'activités.

Et la page où une entreprise lit son nouveau code : **`https://sirene.gouv.fr/`** (INSEE, « Consultation et
rectification du code APE en NAF 2025 »), relevée le 16/12/2026 depuis le nuage : la page servie
(`insee-sirene-consultation-code-ape-naf-2025-20261216.html`, qui n'a qu'un titre), l'application qu'elle charge
(`/assets/index-CNpmmJaa.js`, déposée telle que servie : `insee-sirene-consultation-code-ape-naf-2025-application-20261216.js`)
et la transcription de ses phrases (`insee-sirene-consultation-code-ape-naf-2025-20261216.txt`) : on y saisit son
« Numéro SIREN », et la fiche de l'entreprise (et de chaque établissement) montre le « Code APE actuel » et le **« Code
APE NAF 2025 »** ; une entreprise peut y demander à le rectifier.

## Ce qu'on en lit

- **Les codes NAF 2025 du spectacle** (structure, division 90) : `90.11Y` création littéraire et composition musicale,
  `90.12Y` création en arts visuels, `90.13Y` autres activités de création artistique (dont la chorégraphie),
  **`90.20Y` activités de spectacle**, `90.31G` lieux d'arts visuels, `90.31H` gestion de salles de spectacle vivant,
  **`90.39G` production et organisation d'évènements culturels**, `90.39H` soutien technique aux spectacles.
- **`90.01Z` (arts du spectacle vivant) se scinde** (correspondance « Multiple ») : « à l'exception de la production
  de spectacle, tout le contenu » → **`90.20Y`** ; « la production de spectacle » → **`90.39G`**. `90.02Z` (soutien au
  spectacle vivant) se scinde en `90.39G` (production, organisation) et `90.39H` (soutien technique). `90.04Z` (salles)
  → `90.31G` ou `90.31H`.
- Conséquence pour une compagnie : **le code n'est pas déductible mécaniquement** de l'ancien ; c'est l'INSEE qui
  attribue le nouveau code APE (notification à l'entreprise, ou avis de situation SIRENE). La fiche entreprise de la
  compagnie du poste et des quatre démonstrations porte `9001Z` (`config/entreprise.json`, clé `naf`) : **au
  01/01/2027, à remplacer par le code notifié** (`90.20Y` ou `90.39G` selon ce que l'INSEE retient).
- Le format change : lettre finale **Y, G, H**… (plus seulement Z, A, B) ; la table NAF du fichier des nomenclatures
  DSN (`../dsn-nomenclatures/`, table `NAF`, 732 lignes) est à confronter le jour du lot (est-ce déjà la 2025 ?).

## Où le moteur s'en sert

**Lot R5b (11/10/2026)** : `paie extraire naf` (`paie/src/extraire/naf.rs` ; jusqu'au 15/10/2026, l'outil Python
`atelier/outils/extraire_naf.py`) relève les deux classeurs dans
`logiciel/donnees/naf-base.json` (747 sous-classes NAF 2025, 732 sous-classes NAF rév. 2 et leurs correspondances ;
codes sans point, comme la fiche entreprise les porte ; aucun code commun aux deux nomenclatures, l'outil le vérifie) :

```
paie extraire naf atelier/reference/sources/insee-naf-2025/insee-naf-2025-structure-20241004.xlsx atelier/reference/sources/insee-naf-2025/insee-naf-2025-correspondances-naf-rev2-vers-naf-2025-20260107.xlsx logiciel/donnees/naf-base.json --remplacer
```

`atelier/sources/declarations/src/naf.rs` s'en sert : à la saisie (`champs.rs`, `faute_de_saisie`), un code APE de l'une
ou l'autre nomenclature passe, un code inconnu des deux refuse (et « 90.20Y » dit de l'écrire sans le point) ; à partir
du mois qui précède l'entrée en vigueur (`en_vigueur_naf_2025` de `naf-base.json`, le 01/12/2026), la fiche Employeur
signale sous sa case un code NAF rév. 2 qu'elle portera en dernier (`a_changer`, rendu par `routes/src/fiches/rendue.rs`,
`completer_l_entreprise`), sans rien fermer, avec le lien vers `https://sirene.gouv.fr/` (`naf::SIRENE`) : le moteur ne
déduit pas le nouveau code de l'ancien. Aucune déclaration ne refuse plus un code NAF rév. 2 (16/12/2026, ticket #937) :
la norme P27V01 ne porte plus le code APE (S21.G00.06.003 et S21.G00.11.002 retirés), et le logiciel n'écrit pas le bloc
S21.G00.85 qui le garde. Références dans `logiciel/donnees/sources.json` (`insee-naf-2025-structure`,
`insee-naf-rev2-vers-naf-2025`). Reste ouvert : le bulletin, le contrat et la DPAE impriment ou écrivent le code de la
fiche tel quel (aucun texte déposé ne dit quelle nomenclature la DPAE accepte en janvier 2027).

Avant le lot R5b (11/10/2026, séance « documents ») : nulle part. Ce qu'un lot devra regarder : `logiciel/donnees/champs-base.json`
(le champ `naf`, « Code APE (NAF) », son contrôle de forme s'il en a un), `paie/src/bulletin.rs` et `avenant.rs` (le
code imprimé), `amorcage.rs` (`11.002` en P26V01) ; et la page de l'actualité net-entreprises du 08/10/2026
(`../net-entreprises-actualites/`) pour la DSN.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `insee-naf-2025-correspondances-divisions-59-60-90-91-20260107.txt` : `36e0f728e3bdb4f303647a318b3978cc97be6151ea28742cf8e2369c5acd070a`
- `insee-naf-2025-correspondances-naf-rev2-vers-naf-2025-20260107.xlsx` : `8746ed6b5ec70dca426a158a9b43b91e97fd71cf34bc0d8094b982b7260397ab`
- `insee-naf-2025-structure-20241004.xlsx` : `6bbb9b9affc7d547f7b2b4a790043d6c942362d743bf38377d5e32bd7ceba2d7`
- `insee-naf-2025-structure-divisions-59-60-90-91-20241004.txt` : `40d47bb12c23d9ff4f1a43a0aa86e790b8a151be2a3b9853d6b81fc16c3c0101`
- `insee-sirene-consultation-code-ape-naf-2025-20261216.html` : `4c347bcb23055fb3bb73ec87091c91b2be60043994cb74b99b12bd278be5b2ac`
- `insee-sirene-consultation-code-ape-naf-2025-20261216.txt` : `21d737c471c3b7e3cfadd9eaf528871622f00744c6b89f1381fb5467ab09f462`
- `insee-sirene-consultation-code-ape-naf-2025-application-20261216.js` : `ea729bd572de57e4ae2c09d6f00f2bc942c58f80db81ea1d9b12352109b2fd3a`
- `legifrance-decret-2025-736-naf-2025-20250731.mht` : `151a69440762f1246008707948ef73391c8af9faeebbbca738d4d1c8073c596b`
- `legifrance-decret-2025-736-naf-2025-20250731.txt` : `2e901a99223e9ff0d17a126d4db3b4852231ab0a7403c8638d84e9bb505b57b3`
