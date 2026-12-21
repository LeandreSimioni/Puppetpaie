# Table des CTP Urssaf avec historique, relevée le 21/12/2026

- **D'où** : `https://open.urssaf.fr/explore/dataset/histocodestypescsv/download/?format=csv&timezone=Europe/Berlin&use_labels_for_header=true&csv_separator=%3B`
  (l'entrée `urssaf-codes-types-personnel` de `logiciel/donnees/sources.json`), téléchargée depuis le conteneur le
  21/12/2026, telle que servie (UTF-8, CRLF). 6 379 lignes.
- **Ce qui a changé depuis le relevé du 13/10/2026** :
  - **les dates sont en AAAA-MM-JJ** : l'export du 13/10 les écrivait en AAAA-JJ-MM (« 2025-01-07 » pour le CTP 820, dont
    la table du 29/10 déposée par Léandre dit « 01/07/2025 ») ; celui-ci écrit « 2025-07-01 ».
  - **les CTP 820 et 822 (VMRR) n'ont plus qu'une ligne, au format V** (« Taux à renseigner hors taux AT », guide Urssaf
    v5.2, `editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt`), comme la table du 29/10 ; l'export du 13/10 en
    portait deux, ouvertes à la même date, l'une au format E (taux 0,15 et 0,12), que le bordereau aurait prise.
  - les lignes en double de l'ancien export ont disparu (7 752 lignes alors).
  - Comparés à trois dates (01/01/2026, 01/12/2026, 01/01/2027), les codes que le logiciel cite ne changent pas, sauf le
    820 et le 822, et des codes que les compagnies du spectacle ne déclarent pas (310, 630 à 643, 932, 009, 015...).
- **Où le moteur s'en sert** : la copie livrée `logiciel/donnees/urssaf-codes-types-personnel.csv` (la même, octet pour
  octet), que lit `documents::bordereau` (le format et les taux d'un CTP au jour du mois déclaré).
