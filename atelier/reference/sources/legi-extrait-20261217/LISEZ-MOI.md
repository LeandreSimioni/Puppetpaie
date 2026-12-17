# Code du travail : des articles lus dans l'entrepôt LEGI le 17/12/2026

Les articles du CDD à objet défini (L1242-2, L1242-7, L1242-8-1, L1242-8-2, L1242-12-1) et du contrat d'un mannequin
mis à disposition (R7123-1, R7123-2), que le moteur cite et que `../code-du-travail/xml/` n'a pas encore : ils sont dans
`atelier/sources/atelier/src/releve/codes/textes.rs` (domaines `cdd_objet_defini` et `mannequins`), mais le binaire de
l'atelier du dépôt date d'avant ces domaines, et `moissonner` ne les écrit qu'avec le binaire refait. Chaque extrait est
la version en vigueur de l'entrepôt local, texte de `BLOC_TEXTUEL/CONTENU`, mise en forme retirée (même façon que
`../suspension-non-remuneree/legi-extrait-code-du-travail-20261015.md`). Légifrance répond 403 depuis le conteneur.

## Les fichiers

| fichier | ce que c'est | source, date | SHA-256 |
|---|---|---|---|
| `legi-extrait-code-du-travail-cdd-objet-defini-20261217.md` | L1242-2 (`LEGIARTI000037312980`), L1242-7 (`LEGIARTI000033024651`), L1242-8-1 (`LEGIARTI000035643961`), L1242-8-2 (`LEGIARTI000035639344`), L1242-12-1 (`LEGIARTI000029929010`) | base LEGI de la DILA (`https://echanges.dila.gouv.fr/OPENDATA/LEGI/`), entrepôt `../legi-entrepot/` mis à jour le 2026-12-12, lu le 17/12/2026 | `018eaf353a2d959a8f45c4fda8c1fcfe55022d85dc668d907763c17554840889` |
| `legi-extrait-code-du-travail-mannequins-20261217.md` | R7123-1 (`LEGIARTI000037584116`), R7123-2 (`LEGIARTI000018521645`) | idem | `08c66b73685b2aea4cfd46ad67d71380d2f9426b8bb60299008a43aa8def7e0e` |

## Où le moteur s'en sert

- **L1242-2, 6°** : le CDD à objet défini, réservé aux « ingénieurs et cadres, au sens des conventions collectives » :
  le motif de recours 06 ne se prend que pour un engagement cadre (`documents::contrat_ecrit`, `marqueurs_au_mois`) ;
  `logiciel/donnees/contrats-base.json` (nature 02, motif 06).
- **L1242-7, 6°** : il n'a pas de terme précis, une durée minimale, et prend fin à la réalisation de son objet : la
  date de fin de sa carte est sa fin prévisible (`contrat.fin_previsible`, `contrat.fin` vide).
- **L1242-8-2** : de dix-huit à trente-six mois, non renouvelable : la fin prévisible se contrôle
  (`droit::natures::DureeDUnObjetDefini`, lue au motif 06 de `contrats-base.json` ; `documents::contrat_ecrit`,
  `poser_l_accord_du_cdd_a_objet_defini`), et `modeles/contrat-cdd.modele` le dit.
- **L1242-8-1, dernier alinéa** : la durée maximale des autres CDD ne lui vaut pas.
- **L1242-12-1** : ses mentions (1° à 5°, `contrats-base.json`, `contrat_ecrit.mentions` du CDD ; 6° et 7°, la phrase
  `rupture_objet_defini`), et leurs marqueurs (`droit::marqueurs`, `contrat.objet_defini_*`).
- **R7123-1** : les mentions du contrat d'un mannequin mis à disposition (`contrats-base.json`, nature `mannequin`,
  `contrat_ecrit.mentions` ; `modeles/contrat-mannequin.modele`) : la date du contrat de mise à disposition (1°), la
  qualification (2°), la rémunération (3°), le rapatriement (4°), les caisses de retraite complémentaire et de
  prévoyance (5°), l'enregistrement (6°).
- **R7123-2** : signé par les représentants légaux d'un mannequin mineur (`modeles/contrat-mannequin.modele`, les
  signatures).
