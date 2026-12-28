# DGFiP : le barème kilométrique, dans la brochure pratique de l'impôt sur le revenu

Relevé le 01/12/2026 dans le nuage (HTTP 200), sur impots.gouv.fr :

| fichier | ce que c'est |
|---|---|
| `impots-brochure-ir2026-traitements-salaires-20261201.pdf` | brochure pratique IR 2026 (revenus de 2025), chapitre « Traitements et salaires », p. 85-114 : `https://www.impots.gouv.fr/www2/fichiers/documentation/brochure/ir_2026/pdf_som/06-traitements_salaires_85a114.pdf` (le lien que donne la page de Service Public déposée dans `../service-public-bareme-kilometrique/`) |
| `impots-brochure-ir2026-traitements-salaires-20261201.txt` | sa transcription (`pdftotext -layout`) |
| `impots-brochure-ir2025-traitements-salaires-20261201.pdf` | brochure pratique IR 2025 (revenus de 2024), même chapitre, p. 83-112 : `https://www.impots.gouv.fr/www2/fichiers/documentation/brochure/ir_2025/pdf_som/06-traitements_salaires_83a112.pdf` |
| `impots-brochure-ir2025-traitements-salaires-20261201.txt` | sa transcription (`pdftotext -layout`) |

## Ce qu'on en lit

- Le barème kilométrique (tableaux 5, 6 et 7, p. 108 de la brochure 2026, l. 1647-1716 de la transcription ; l. 1656-1725
  de celle de 2025) : automobiles par puissance administrative (3 CV et moins à 7 CV et plus) sur la distance annuelle
  professionnelle d (jusqu'à 5 000 km ; de 5 001 à 20 000 km ; au-delà de 20 000 km) ; motos et scooters de plus de 50 cm3
  (1 ou 2 CV ; 3, 4 ou 5 CV ; plus de 5 CV) et cyclomoteurs (tranches à 3 000 et 6 000 km). Chaque tableau a ses deux
  versions, « véhicules 100 % électriques » et « autres véhicules (thermiques, à hydrogène et hybrides) » : la majoration
  de 20 % des électriques y est déjà faite et arrondie (CGI, annexe IV, art. 6 B ; par exemple 5 CV, `d × 0,763` au lieu
  de `d × 0,636`).
- « d représente la distance annuelle parcourue à titre professionnel » : le barème se lit sur les kilomètres de toute
  l'année.
- **Les deux brochures portent les mêmes tableaux**, chiffre pour chiffre : le barème n'a pas été revalorisé depuis 2023
  (Service Public, `../service-public-bareme-kilometrique/`, « comme en 2025, les barèmes kilométriques ne sont pas
  revalorisés » ; BOFiP, `../bofip/BOI-BAREME-000001-20230720.html`, l'arrêté du 27 mars 2023).

## Ce que ces textes ne disent pas

- Quel barème vaut pour une indemnité versée **en 2026** : la brochure 2026 dit le barème des revenus de 2025 ; celui
  des revenus de 2026 paraîtra au printemps 2027. Le BOSS (§ 380-390) et l'Urssaf disent « les barèmes kilométriques
  annuellement publiés par l'administration fiscale », sans dire l'année. L'exemple de l'Urssaf
  (`../urssaf-frais-professionnels/`, l. 590-617) applique aux kilomètres de 2025 les chiffres que portent ces deux
  brochures.
- Rien des cotisations : l'exclusion de l'assiette dans la limite du barème est dite par le BOSS (§ 380-400,
  `../boss/`) et l'arrêté du 4 septembre 2025, art. 4 (`../dfs/arrete-2025-frais-professionnels/`).

## Où le moteur s'en sert

- Le barème de l'année (`bareme_kilometrique` de `logiciel/donnees/bareme.json`, 2025 et 2026, lu par
  `droit::forme_bareme::BaremeKilometrique`) : une ligne par véhicule, puissance et version (100 % électrique ou non),
  chacune citant sa ligne des tableaux 5 à 7 de la brochure 2026. Les deux années portent les mêmes tableaux ; pour
  2026, celui des revenus de 2026 n'étant pas publié, le moteur prend celui-ci, le dernier publié (décision de
  l'éditeur, Léandre, 02/12/2026, dite dans la note du barème : tant que le barème d'une année n'est pas publié, le
  logiciel prend le dernier barème publié).
- Plusieurs véhicules dans l'année : « le barème doit être appliqué de façon séparée pour chaque véhicule […] Il ne doit
  donc pas être fait masse des kilomètres parcourus par l'ensemble des véhicules » (BOFiP, BOI-RSA-BASE-30-50-30-20,
  § 440, `../bofip/BOI-RSA-BASE-30-50-30-20-20170224.txt`). Le véhicule est une case datée de la fiche (Léandre,
  02/12/2026 : « il suffit de dater la modification »), chaque ligne prend celui de son jour, et les kilomètres de
  l'année se comptent véhicule par véhicule
  (`droit::kilometrique::KilometresDeLAnnee`).
- Le calcul (`droit::kilometrique`, `engagement::kilometres_au_bareme`) : la ligne « Indemnité kilométrique » dit les
  kilomètres, le moteur paie le barème du véhicule de la fiche du salarié sur les kilomètres de l'année civile (le
  barème jusqu'à la ligne comprise, moins le barème avant elle).
- La `source` et le `fondement` de la rubrique `indemnite_kilometrique` (`logiciel/donnees/rubriques-base.json`).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `impots-brochure-ir2025-traitements-salaires-20261201.pdf` : `8f2f61e21547e7ac335554817ed7b9ff5829b39706192eba40a07af04f794f62`
- `impots-brochure-ir2025-traitements-salaires-20261201.txt` : `88119d90fb31b3b7530638469b93ac1e04249c82566ac6feeab590546c41c49b`
- `impots-brochure-ir2026-traitements-salaires-20261201.pdf` : `1fa017bbbb9e7d3bd21ae6e4105993006ef9cbe4405e04b811fd0b514bd9c8bb`
- `impots-brochure-ir2026-traitements-salaires-20261201.txt` : `ef6fa0f12817e15dff10eabbc80a5a179ccf46db59425c1f25594bef26b4db8b`
