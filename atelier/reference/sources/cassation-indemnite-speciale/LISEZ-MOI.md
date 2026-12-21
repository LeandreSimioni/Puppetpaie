# L'indemnité spéciale de licenciement sans condition d'ancienneté — les arrêts

Relevé le **21/12/2026** pour #818 : l'indemnité spéciale de l'inaptitude d'origine professionnelle (L1226-14, « égale
au double de l'indemnité prévue par l'article L. 1234-9 ») est-elle due avant les huit mois d'ancienneté que L1234-9
demande ? Le code ne le dit pas ; ces deux arrêts le disent, sur les articles d'avant la recodification de 2008
(L. 122-32-6 est devenu L1226-14 et L1226-16, L. 122-9 est devenu L1234-9).

Nommage : `<émetteur>-<objet>-<AAAAMMJJ>.<ext>`, la date étant celle du dépôt.

## Les fichiers

| fichier | ce que c'est | d'où, quand |
|---|---|---|
| `legifrance-cass-soc-19881110-86-41100-20261221.pdf` + `.txt` (`pdftotext -layout`) | Cass. soc., **10 novembre 1988, n° 86-41.100**, publié au bulletin (Bull. 1988 V n° 589 p. 380), tel que Légifrance l'imprime. | envoyé par Léandre le 21/12/2026 (Légifrance répond 403 au conteneur) |
| `legifrance-cass-soc-19940525-91-40442-20261221.pdf` + `.txt` (`pdftotext -layout`) | Cass. soc., **25 mai 1994, n° 91-40.442**, inédit, tel que Légifrance l'imprime. | envoyé par Léandre le 21/12/2026 |

## Ce qu'on en lit, et où le moteur s'en sert

- **1988** (`.txt` l. 50-53, et le sommaire l. 79-82) : « l'article L. 122-32-6 ne prévoit aucune condition de durée
  d'emploi pour l'octroi de ladite indemnité, la référence qui y est faite à l'article L. 122-9 concernant
  exclusivement le montant de l'indemnité instituée par ce texte et non sa condition d'attribution ».
- **1994** : la même règle (« l'article L. 122-32-6 du Code du travail ne prévoit aucune condition de durée d'emploi
  pour l'octroi des indemnités qu'il prévoit ») pour un salarié licencié après quatorze mois, dont un mois et demi de
  travail ; et le salaire de ces indemnités est « le salaire moyen qui aurait été perçu par l'intéressé au cours des
  trois derniers mois s'il avait continué à travailler au poste qu'il occupait », avec « les primes, les avantages de
  toute nature, les indemnités et les gratifications qui composent le revenu » : ce que dit aujourd'hui L1226-16.

Le moteur : `droit::permanents::indemnite_speciale_licenciement` compte le double du barème de L1234-9 (R1234-2) sans
condition d'ancienneté, sur le salaire reconstitué (`engagement::solde`, case « Salaire reconstitué » de la carte).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `legifrance-cass-soc-19881110-86-41100-20261221.pdf` : `d95a0fe4c9351415fe28467d82195438d956c96d8b3c5abec0fe9c9a44a34201`
- `legifrance-cass-soc-19881110-86-41100-20261221.txt` : `6fc03773c8bb611fb57334ae1f578ac59eece3a42b93c3d3a358a1e699ab7a66`
- `legifrance-cass-soc-19940525-91-40442-20261221.pdf` : `9921b7e7ece3981a48a91ebae08d918753b360e724024461d3b9c6aab85c565c`
- `legifrance-cass-soc-19940525-91-40442-20261221.txt` : `dbe206527698d5f4452466e40dcd56a80285370b31833b2871c4a63ed8a9398a`
