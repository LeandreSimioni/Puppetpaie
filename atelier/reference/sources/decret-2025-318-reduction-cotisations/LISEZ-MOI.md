# Décret n° 2025-318 du 4 avril 2025 relatif aux modalités d'application de divers dispositifs de réduction de cotisations patronales

Relevé par Léandre depuis son poste le 06/11/2026 (Légifrance refuse le conteneur). NOR ECOS2508412D, JORF n° 0083 du
6 avril 2025, texte n° 20, « version initiale » (JORFTEXT000051430146).
ELI : https://www.legifrance.gouv.fr/eli/decret/2025/4/4/ECOS2508412D/jo/texte

| fichier | ce que c'est | SHA-256 |
|---|---|---|
| `legifrance-decret-2025-318-20250406.pdf` | le texte, imprimé de Légifrance | `1a5722a4…03e9e119` |
| `legifrance-decret-2025-318-20250406.txt` | sa transcription (`pdftotext -layout`) | `7590ed4f…abaa675f` |

## Ce qu'on en lit

**Article 1er, 5°, a** : à D. 241-7, I, « les valeurs : « 0,3194 » et : « 0,3234 » sont respectivement remplacées par les
valeurs : « 0,3193 » et : « 0,3233 » » (le T de la réduction générale, FNAL 0,10 % et 0,50 %). **Article 5** : ce 5°, a
s'applique aux rémunérations des périodes d'emploi à compter du **1er mai 2025**. **Article 1er, 1° et 3°** : les
seuils des taux réduits de 2025, 2,25 SMIC pour la maladie (D. 241-1-2) et 3,3 SMIC pour les allocations familiales
(D. 241-3-2), applicables depuis le **1er janvier 2025** (art. 5). Les autres articles (D. 241-6, D. 241-24, D. 711-8)
ne servent pas le moteur.

## Où le moteur s'en sert

Le `t` daté (0,3194 jusqu'au 30/04/2025, 0,3193 ensuite) de `par_statut.technicien.reduction_generale` du barème 2025
(`logiciel/donnees/bareme.json`, depuis le 2025-01-01), avec D. 241-7 en ses versions du 31/12/2023 et du 07/04/2025
(`../legifrance-versions-datees/`). La date des seuils de la maladie et des allocations familiales de 2025
(`rubriques_bulletin` `maladie` et `famille`, et leurs compléments, CTP 635 et 430, du même barème).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `legifrance-decret-2025-318-20250406.pdf` : `1a5722a41a2d86346fb6979bafceb2634777b26e3379633b92f3225003e9e119`
- `legifrance-decret-2025-318-20250406.txt` : `7590ed4fc8c57c102143b0d9287a06dabb167e9df621e6a13b9cb7ffabaa675f`
