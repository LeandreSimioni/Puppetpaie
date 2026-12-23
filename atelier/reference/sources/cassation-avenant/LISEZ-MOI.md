# Ce qui demande un avenant, et ce qui n'en demande pas — les arrêts

Relevé le **23/12/2026** pour #1078 : ajouter un repas, des kilomètres ou une prime à un contrat signé demande-t-il un
avenant ? Le code du travail (R. 1221-34, R. 1221-40, `../code-du-travail/articles-20261029.md`) parle des « éléments
constitutifs de la rémunération » sans dire ce qu'est un défraiement ; ces deux arrêts le disent.

Nommage : `<émetteur>-<objet>-<AAAAMMJJ>.<ext>`, la date étant celle du dépôt.

## Les fichiers

| fichier | ce que c'est | d'où, quand |
|---|---|---|
| `legifrance-cass-soc-20170111-15-23341-20261223.pdf` + `.txt` (`pdftotext -layout`) | Cass. soc., **11 janvier 2017, n° 15-23.341**, publié au bulletin, tel que Légifrance l'imprime. | envoyé par Léandre le 23/12/2026 (Légifrance répond 403 au conteneur) |
| `legifrance-cass-soc-19821020-80-41143-20261223.pdf` + `.txt` (`pdftotext -layout`) | Cass. soc., **20 octobre 1982, n° 80-41.143 et 80-41.152**, publié au bulletin (n° 560), tel que Légifrance l'imprime. | envoyé par Léandre le 23/12/2026 |

## Ce qu'on en lit, et où le moteur s'en sert

- **2017** (`.txt` l. 36 et suivantes) : une prime de panier et une indemnité de transport « constituent, nonobstant leur
  caractère forfaitaire et le fait que leur versement ne soit soumis à la production d'aucun justificatif, un
  remboursement de frais et non un complément de salaire ». Un repas, un hôtel ou des kilomètres ajoutés ne changent
  donc pas la rémunération convenue : pas d'avenant.
- **1982** (`.txt` l. 37 à 41) : une prime que l'employeur fixe lui-même chaque année « ne présentait pas un caractère
  fixe et obligatoire dont les salariés pouvaient exiger le maintien ». L'arrêt ne parle pas d'avenant. INFÉRENCE : une
  prime que le contrat ne promettait pas et que la compagnie donne en plus n'est pas une clause du contrat, et ne demande
  pas d'avenant ; une prime écrite au contrat signé, elle, est promise : la baisser ou la retirer en demande un (code
  civil, art. 1193).

Le moteur : `engagement::etats::se_signe_en_l_ajoutant` et `remuneration_baissee`.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `legifrance-cass-soc-19821020-80-41143-20261223.pdf` : `9305e077603e90d4575914512ada9083a9f0558795b93d2c7582ebbd3fe051f8`
- `legifrance-cass-soc-19821020-80-41143-20261223.txt` : `d0934d167ee838629e8677176c2fe3fe4a199ac7dea9e63071c382a67dc0756c`
- `legifrance-cass-soc-20170111-15-23341-20261223.pdf` : `35a2d1ab33a1010ce378e7135dde75c6b13d716ec965c6fdf0c3e2a543b43cb2`
- `legifrance-cass-soc-20170111-15-23341-20261223.txt` : `986aa9f02745007005c429b2a97066d873dabf64d2f0d285fcc944ff5abc62d4`
