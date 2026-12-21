# Le salaire de référence (R1234-4) quand le contrat a été suspendu — les textes

Relevé le **03/12/2026** pour #817 : quel salaire prendre pour l'indemnité de licenciement (R1234-4 : « la moyenne
mensuelle des douze derniers mois précédant le licenciement » ou « le tiers des trois derniers mois ») quand des mois
de la fenêtre n'ont rien versé, ou moins, parce que le contrat était suspendu (maladie, temps partiel thérapeutique,
congé parental, congé sans solde, congé sabbatique, mise à pied…).

Nommage : `<émetteur>-<objet>-<AAAAMMJJ>.<ext>` ; les arrêts de la base CASS gardent leur identifiant
(`cass-soc-<date de l'arrêt>-<pourvoi>-<JURITEXT>.xml`, comme `../suspension-non-remuneree/`).

## Les fichiers

| fichier | ce que c'est | d'où, quand |
|---|---|---|
| `legifrance-cass-soc-20170523-15-22223-20261203.pdf` + `.txt` (`pdftotext -layout`) | Cass. soc., **23 mai 2017, n° 15-22.223**, publié au bulletin (ECLI:FR:CCASS:2017:SO00923), tel que Légifrance l'imprime (page `https://www.legifrance.gouv.fr/juri/id/JURITEXT000034813531`, qui répond 403 depuis le conteneur). | envoyé par Léandre le 03/12/2026 |
| `cass-soc-20170523-15-22223-JURITEXT000034813531.xml` | Le même arrêt, tel que la DILA le livre (XML), avec son sommaire et ses titrages. | base CASS de la DILA, archive `https://echanges.dila.gouv.fr/OPENDATA/CASS/Freemium_cass_global_20261108-140000.tar.gz` (263 702 285 octets, SHA-256 `313d5d9e69a35f55d02eca7b521c4c8d2be0e194cb5121a492702bbad6409262`), membre `cass/global/sociale/JURI/TEXT/00/00/34/81/35/JURITEXT000034813531.xml`, 03/12/2026 |
| `cass-soc-20240612-23-13975-JURITEXT000049733698.xml` | Cass. soc., **12 juin 2024, n° 23-13.975**, publié au bulletin : le temps partiel thérapeutique. | même archive, membre `…/00/00/49/73/36/JURITEXT000049733698.xml` |
| `cass-soc-20250305-23-20172-JURITEXT000051311721.xml` | Cass. soc., **5 mars 2025, n° 23-20.172**, publié au bulletin : l'arrêt maladie qui suit un temps partiel thérapeutique. | même archive, membre `…/00/00/51/31/17/JURITEXT000051311721.xml` |
| `cass-soc-20180711-16-27825-JURITEXT000037384075.xml` | Cass. soc., **11 juillet 2018, n° 16-27.825**, publié au bulletin : la question préjudicielle posée à la CJUE (congé parental à temps partiel). | même archive, membre `…/00/00/37/38/40/JURITEXT000037384075.xml` |
| `cjue-20190508-c-486-18-praxair.xhtml` + `.txt` (`pandoc -t plain`, les tableaux de mise en page aplatis par un filtre qui garde chaque paragraphe) | CJUE, 1re chambre, **8 mai 2019, RE c. Praxair MRC, C-486/18** (CELEX 62018CJ0486), la réponse à cette question. | Office des publications de l'UE, `https://publications.europa.eu/resource/celex/62018CJ0486` (langue fra ; servi par `…/cellar/ea5453cd-7178-11e9-9f05-01aa75ed71a1.0001.05/DOC_1`), 03/12/2026 ; EUR-Lex et curia ne répondent pas au conteneur |
| `cass-soc-20200318-16-27825-JURITEXT000041795450.xml` | Cass. soc., **18 mars 2020, n° 16-27.825**, publié au bulletin : l'arrêt français qui suit la CJUE. | même archive DILA, membre `…/00/00/41/79/54/JURITEXT000041795450.xml` |

Il n'y a pas d'arrêt de la CJUE de 2025 sur renvoi de la Cour de cassation pour le congé parental à temps partiel : le
renvoi est celui de 2018, la réponse celle du 8 mai 2019 (C-486/18), l'arrêt français celui du 18 mars 2020. Les deux
arrêts de 2024 et 2025 portent sur le temps partiel thérapeutique.

Les articles du code cités ci-dessous sont dans l'entrepôt LEGI (`../legi-entrepot/`) : R1234-4 et L3123-5 sont relevés
(`../code-du-travail/articles-20261203.md`, `xml/`) ; **L1132-1** (`LEGIARTI000045391841`, depuis le 01/09/2022) et
**L1226-16** (`LEGIARTI000006900983`, depuis le 01/05/2008) n'y sont pas encore relevés (lus dans l'entrepôt le
03/12/2026 ; leur relevé se fait par `moteur-atelier releve-codes` quand le moteur s'en servira).

## Ce qu'on en lit

- **Cass. soc. 23/05/2017, n° 15-22.223** (`.txt` l. 93-105 ; sommaire, l. 569-578) : « Vu les articles L. 1234-9 et
  R. 1234-4 du code du travail, ensemble l'article L. 1132-1 du code du travail » ; « le salaire de référence à prendre
  en considération pour le calcul de l'indemnité légale ou conventionnelle de licenciement est, selon la formule la plus
  avantageuse pour le salarié, celui des douze ou des trois derniers mois précédant l'arrêt de travail pour maladie ».
  Le fondement est **L1132-1**, la discrimination « en raison de son état de santé » : la fenêtre recule avant l'arrêt
  parce que prendre les mois de maladie pénaliserait le salarié pour sa santé.
- **Cass. soc. 12/06/2024, n° 23-13.975** (sommaire) : la même règle pour un temps partiel thérapeutique, toujours par
  L1132-1 : « l'assiette de calcul de l'indemnité légale ou conventionnelle de licenciement est, selon la formule la plus
  avantageuse pour le salarié, celle des douze ou des trois derniers mois précédant le temps partiel thérapeutique et
  l'arrêt de travail pour maladie l'ayant, le cas échéant, précédé » ; et pour le préavis : « le salaire perçu par le
  salarié antérieurement au temps partiel thérapeutique ».
- **Cass. soc. 05/03/2025, n° 23-20.172** (sommaire) : arrêt maladie qui suit un temps partiel thérapeutique, la
  fenêtre est celle des « douze ou des trois derniers mois précédant le temps partiel thérapeutique ».
- **CJUE 08/05/2019, C-486/18** (`.txt`, dispositif, l. 335-339) : « La clause 2, point 6, de l'accord-cadre sur le congé
  parental […] doit être interprétée en ce sens qu'elle s'oppose à ce que, lorsqu'un travailleur engagé à durée
  indéterminée et à temps plein est licencié au moment où il bénéficie d'un congé parental à temps partiel,
  l'indemnité de licenciement et l'allocation de congé de reclassement à verser à ce travailleur soient déterminées au
  moins en partie sur la base de la rémunération réduite qu'il perçoit quand le licenciement intervient. » ; 2) l'article
  157 TFUE s'y oppose aussi (discrimination indirecte : le congé parental à temps partiel est pris surtout par des femmes).
- **Cass. soc. 18/03/2020, n° 16-27.825** (motifs, point 17) : la cour d'appel a violé l'article 157 TFUE « sans calculer le
  montant de l'indemnité de licenciement et de l'allocation de congé de reclassement de la salariée entièrement sur la
  base de sa rémunération à temps complet ».
- **L1226-16** (accident du travail ou maladie professionnelle, inaptitude) : les indemnités de L1226-14 et L1226-15
  « sont calculées sur la base du salaire moyen qui aurait été perçu par l'intéressé au cours des trois derniers mois
  s'il avait continué à travailler au poste qu'il occupait avant la suspension du contrat de travail ». Seul texte qui
  dise de **reconstituer** un salaire ; il ne vaut que pour ces indemnités-là.

**Ce qu'aucun texte trouvé ne dit** : rien n'étend la règle du 15-22.223 à une suspension **sans lien avec la santé ni
avec le congé parental** (congé sans solde, congé sabbatique, mise à pied disciplinaire, absence non payée, grève).
Recherche faite le 03/12/2026 dans toute la base CASS de la DILA (chambre sociale, 36 774 décisions de l'archive
`Freemium` du 08/11/2026, qui porte les arrêts publiés au bulletin) : les 20 arrêts qui citent R1234-4 et les 24 qui
parlent d'indemnité de licenciement, de salaire de référence et d'une suspension ou d'un congé ; aucun ne le fait. Le
fondement des arrêts de 2017, 2024 et 2025 (L1132-1, l'état de santé) et celui de 2019-2020 (l'égalité entre femmes et
hommes, le congé parental) ne se transposent pas d'eux-mêmes à une absence voulue par le salarié ou à une sanction.
Pour le **congé parental à temps plein** (aucun salaire), aucun arrêt trouvé ; la clause 2, point 6, de l'accord-cadre
(« Les droits acquis ou en cours d'acquisition par le travailleur à la date du début du congé parental sont maintenus
dans leur état jusqu'à la fin du congé parental ») est celle que la CJUE lit pour le temps partiel, mais aucun texte
déposé ne l'applique au salaire de référence d'un congé à temps plein.

## Où le moteur s'en sert

`droit::permanents::mois_du_salaire_de_reference` (les mois de la fenêtre) et `engagement::solde::bruts_precedents` :
un salarié en arrêt pour sa santé à la fin du contrat (maladie, accident, temps partiel thérapeutique, et les arrêts
qui le précèdent sans un jour travaillé entre eux : `engagement::imprevus::debut_de_l_absence_qui_deplace_la_reference`) prend
les douze et les trois mois qui précèdent le mois où l'arrêt commence (2017, 2024, 2025), pour le licenciement et, par
leur renvoi à L1234-9, la rupture conventionnelle (L1237-13) et la mise à la retraite (L1237-7) ; le départ à la
retraite (D1237-2, son propre texte) prend ses mois à la lettre ; un arrêt qui commence avant tout mois payé refuse. Le congé parental d'éducation à temps plein en cours à la fin (la
suspension 632) déplace les mois de même : aucun texte ne le tranche, et c'est le choix de l'éditeur (Léandre,
21/12/2026 : « Salaire d'avant le congé »), appuyé sur la clause 2, point 6, de l'accord-cadre. Une autre suspension ne
déplace rien, et ses
mois comptent pour ce qu'ils ont versé, zéro s'ils n'ont rien versé (R1234-4 à la lettre). Le congé parental à temps
partiel (CJUE 2019, Cass. 2020) déplace les mois de même, à son premier jour : la DSN ne le déclare pas (un temps partiel
n'est pas une suspension), la carte d'un licenciement le dit, case « Congé parental à temps partiel depuis le »
(`conge_parental_partiel`, `engagement::solde::absence_qui_deplace_la_reference`). L1226-16 (le salaire de l'indemnité spéciale) : `code-du-travail/LISEZ-MOI.md`.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `cass-soc-20170523-15-22223-JURITEXT000034813531.xml` : `ec1a123ab195de10f9d9fc2d7b762ac69e18643d30d83500a8b7e0524a9eb47d`
- `cass-soc-20180711-16-27825-JURITEXT000037384075.xml` : `ccaf7fd47afa1dd0dc391b0b574f3082821928bb866cd0d581a2f4abf496d020`
- `cass-soc-20200318-16-27825-JURITEXT000041795450.xml` : `d36731d1e4844f8fedc2dc58e2703eee36e112ad64585f17bcafa8e52ad02ab7`
- `cass-soc-20240612-23-13975-JURITEXT000049733698.xml` : `27ea057184a0896c77711ad7dd8b9572df13ce13c4632fa1a1e6fda411d8a5ab`
- `cass-soc-20250305-23-20172-JURITEXT000051311721.xml` : `56b3345b878b8cac2585c51c6d086a4f5436be35e8c2a648e6d28e1b4a03b0c7`
- `cjue-20190508-c-486-18-praxair.txt` : `95813c996061211feae927ef15f4803f49c566c38f4d244e4fbc883a230b27a2`
- `cjue-20190508-c-486-18-praxair.xhtml` : `ca59a00f281a76e4609068dd78b27a83d290b291c4b4be1b413b5f60eff286d9`
- `legifrance-cass-soc-20170523-15-22223-20261203.pdf` : `446bb6a3508316b3ef3b36673ff0b7269e9f443255f35bd9d7e10ba9b0cdb7e7`
- `legifrance-cass-soc-20170523-15-22223-20261203.txt` : `54acb2371c0e82b2215a3e54bb65d571625f573156d3291812691aab044b1266`
