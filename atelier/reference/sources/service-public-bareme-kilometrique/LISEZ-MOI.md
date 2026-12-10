# Service Public : les barèmes kilométriques 2026

Relevé le 19/11/2026 par Léandre sur son poste (« Imprimer » de la page), depuis
`https://www.service-public.gouv.fr/particuliers/actualites/A14686` : « Impôts 2026 — Frais professionnels : les barèmes
kilométriques 2026 sont disponibles », publié le 09/04/2026 par la Direction de l'information légale et administrative.

| fichier | ce que c'est |
|---|---|
| `service-public-baremes-kilometriques-2026-20260409.pdf` | la page, telle qu'imprimée (3 p.) |
| `service-public-baremes-kilometriques-2026-20260409.txt` | sa transcription (`pdftotext -layout`) |

## Ce qu'on en lit

- Les barèmes sont ceux de la brochure fiscale 2026 (impôt 2026 sur les revenus 2025) ; « comme en 2025, les barèmes
  kilométriques ne sont pas revalorisés », la dernière hausse date de 2023.
- Voitures (thermiques, à hydrogène, hybrides), par puissance administrative et par tranche de distance annuelle
  (jusqu'à 5 000 km ; de 5 001 à 20 000 km ; au-delà) : par exemple 5 CV, `d × 0,636` ; `(d × 0,357) + 1 395` ;
  `d × 0,427`. Les véhicules électriques : une majoration de 20 %.
- Motocyclettes et cyclomoteurs : leurs propres tableaux (tranches à 3 000 et 6 000 km).

## Ce que ce texte ne dit pas

C'est une page d'information pour la **déclaration de revenus** d'un particulier : elle recopie le barème fiscal, elle
ne le fixe pas (l'arrêté qui le fixe n'est pas déposé), et elle ne dit rien des cotisations. Que l'indemnité
kilométrique versée par un employeur soit exclue de l'assiette dans la limite de ce barème est dit ailleurs
(`../boss/`, `../urssaf-frais-professionnels/`) ; quelle année de barème vaut pour une paie de 2026 n'est dit ici
nulle part.

## Où le moteur s'en sert

Dans la `source` de la rubrique `indemnite_kilometrique` (`logiciel/donnees/rubriques-base.json`), qui cite aussi la
brochure de la DGFiP dont cette page recopie les tableaux (`../impots-bareme-kilometrique/`, déposée le 01/12/2026, avec
les tableaux des véhicules 100 % électriques) ; et dans la note du barème de 2026 (`bareme_kilometrique` de
`logiciel/donnees/bareme.json`, depuis le 2026-01-01), pour dire que le barème n'est pas revalorisé : le moteur paie celui de la
brochure 2026 sur les kilomètres que la ligne dit (`droit::kilometrique`).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `service-public-baremes-kilometriques-2026-20260409.pdf` : `83f1875285cc66186a3fa6f901f434b361afa56c042b67f2043256759ed20cc6`
- `service-public-baremes-kilometriques-2026-20260409.txt` : `6a16afee467447992124e28d27d847449dac946d0bb76e626501aa81068d4c5f`
