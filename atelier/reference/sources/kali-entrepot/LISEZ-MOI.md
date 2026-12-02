# L'entrepôt KALI : le texte entier de nos conventions collectives

**Ce que ce dossier tient** : tous les articles des conventions collectives que cite `logiciel/donnees/sources.json`,
tels que la base KALI de la DILA les publie (open data, `https://echanges.dila.gouv.fr/OPENDATA/KALI/`) : le texte de
base, **toutes les annexes**, les avenants et les accords (salaires année par année, prévoyance, frais de santé,
formation…), **toutes leurs versions** (en vigueur, étendues ou non, abrogées), avec leurs dates. 7 141 articles, à jour
au 30/11/2026 (`etat.json`, `mis_a_jour_le`).

| IDCC | convention | articles |
|---|---|---|
| 1285 | entreprises artistiques et culturelles (1er janvier 1984) | 1 364 |
| 3090 | entreprises du secteur privé du spectacle vivant (3 février 2012) | 871 |
| 3097 | production cinématographique (19 janvier 2012) | 697 |
| 1790 | espaces de loisirs, d'attractions et culturels (5 janvier 1994) | 700 |
| 2121 | édition (14 janvier 2000) | 616 |
| 3252 | entreprises au service de la création et de l'événement (27 juin 2024) | 546 |
| 3241 | télédiffusion (2 juillet 2021) | 439 |
| 2642 | production audiovisuelle (13 décembre 2006) | 393 |
| 2770 | édition phonographique (30 juin 2008) | 390 |
| 1922 | radiodiffusion (11 avril 1996) | 360 |
| 1734 | artistes-interprètes engagés pour des émissions de télévision (30 décembre 1992) | 305 |
| 2412 | production de films d'animation (6 juillet 2004) | 239 |
| 2411 | chaînes thématiques (19 juin 2017) | 221 |

**Les fichiers** :
- `articles.jsonl.gz` : **un seul fichier compressé**, un article par ligne (JSON). `ls` et `grep` ne voient rien
  dedans : il se lit par les commandes ci-dessous, ou par `zcat`. Clés : `cle` (`[IDCC, identifiant KALIARTI]`), `num`
  (le numéro de l'article), `etat` (`VIGUEUR_ETEN`, `VIGUEUR_NON_ETEN`, `ABROGE`, `REMPLACE`…), `debut`, `fin`,
  `titre_texte` (le texte auquel l'article appartient : la convention, telle annexe, tel accord), `texte` (son
  identifiant KALITEXT), `chemin` (titres et sections au-dessus de l'article), `contenu` (le texte de l'article),
  `conteneur` (la convention, KALICONT).
- `etat.json` : les livraisons de la DILA déjà appliquées et les changements d'état qu'elles ont portés.

**Le lire** (depuis la racine du dépôt ; `<sources>` est `atelier/reference/sources`) :

```
atelier/sources/atelier/bin/linux/moteur-atelier releve-conventions article atelier/reference/sources 1285 X.3
atelier/sources/atelier/bin/linux/moteur-atelier releve-conventions chercher atelier/reference/sources 3090 cachet
zcat atelier/reference/sources/kali-entrepot/articles.jsonl.gz | grep '"cle": \["3090' | grep -o '"titre_texte": "[^"]*' | sort | uniq -c
```

La première rend les articles en vigueur d'un numéro, avec leur état, leurs dates et leur texte ; la deuxième, les
articles en vigueur qui portent un mot ; la troisième, les textes (annexes, accords, avenants) d'une convention et leur
nombre d'articles.

**Le tenir à jour** : `moteur-atelier releve-conventions mettre-a-jour atelier/reference/sources` (les seules
livraisons nouvelles ; `--reconstruire` relit la base entière, 180 Mo, pour une convention nouvelle). Le code :
`atelier/sources/atelier/src/releve/conventions.rs`.

**Le texte d'une convention, pour la compagnie** : l'entrepôt ne garde que le texte à plat (un tableau y devient une case
par ligne), ni l'ordre des articles ni le plan. Le fichier qu'une compagnie garde pour lire sa convention
(`config/conventions/<IDCC>.json`, route `convention`) se fabrique donc depuis la base même :
`moteur-atelier releve-conventions fichier <dossier> [<IDCC>...]` relit l'archive globale et les livraisons parues depuis, et
écrit `<dossier>/<forme>/<IDCC>.json` (`atelier/sources/atelier/src/releve/texte_kali.rs`) ; le flux « Conventions » le
fait chaque semaine pour le dossier `conventions/` du dépôt (`conventions/LISEZ-MOI.md`).

**Où le moteur s'en sert** : les sources qui le citent article par article (`…/articles.jsonl.gz#<IDCC>`, avec le
KALIARTI) : ce que `minima-conventionnels.json` relève pour un métier de la 3090 et de la 1285 (`metiers` : chaque minimum
et chaque règle avec son passage, celui que la route `convention` surligne ; pour la 1285, chaque minimum cite le
passage de chaque accord de salaires qui le date), ce que leurs clauses générales fixent à tout un personnel
(`a_tout_un_personnel`), l'abattement que l'art. 1.1.1 des accords de salaires de la 1285 fixe à l'artiste stagiaire
(`abattements` de sa partie), les groupes A, B, C1 et C2 de la nomenclature des emplois artistiques de la 1285 (XI.2.2,
les parties où ses métiers sans minimum sont relevés), les emplois autres qu'artistiques de la 1285 (leur partie, XI.3.1
et X.4 ; X.4.1, X.4.2 et X.4.5 dans ce qu'elle fixe à tout son personnel ; chaque minimum d'un échelon d'un groupe cite
la ligne de son groupe dans l'art. 1.2 de chaque accord de salaires, KALIARTI000049949398 et KALIARTI000055108378), et
quelques valeurs des grilles ; dans les barèmes (`baremes/<an>.json`), les tarifs de la
1285 (`tarifs_conventionnels` de sa couche : le repas, la nuitée, le petit déjeuner seul, le panier, l'équipement, le
feu habillé, la participation au jeu, art. 2 et 3 de ses accords de salaires ; la prime de feux, art. 1.1.3 de l'accord de
2024 et art. 3 de celui de 2026, que le relevé du chœur reprend en minimum, XVI.5), dont l'aide d'une ligne cite le
passage ;
et, dans `rubriques-base.json`, le passage qui fonde chaque
rubrique d'une convention, que la route `etat` rend sous le « i » de sa ligne : à une compagnie de cette convention, et,
en ocre, à une autre quand ni sa convention ni la loi ne définissent la rubrique
(`droit::source::Fondement::pour_la_convention` ; `d_une_convention` : la majoration des
heures de nuit de la 3090, et ce que paient le cachet (annexe II, II.5, art. 1er : « Le cachet est une rémunération
forfaitaire »), le cachet de répétition (annexe IV, 2.2.1), le service de répétition (annexe I, 1.12), la journée
(annexe II, III.3, art. 10), l'indemnité vestimentaire (annexe IV, 2.3.9), la prime d'ancienneté (annexe I, 3.11),
la semaine (art. 8.5), les heures de nuit (art. 8.12) et la représentation supplémentaire (annexe I, II, 2.5) ; le
cachet, le cachet de répétition (X.3) et le service de répétition (XV.2) de la 1285 ; les activités connexes, la
représentation supplémentaire, le petit déjeuner, les indemnités d'installation, de double résidence, de chausson, d'équipement, de conduite, le feu de participation au jeu et
l'indemnité spéciale CDII, la prime de feux, le feu parlé, la partie soliste, le dépassement du temps d'un service,
l'intéressement à la recette, la majoration de service supplémentaire et l'indemnité de rupture pendant l'essai de la
1285, dont la 3090 fonde aussi le feu de participation au jeu (son « indemnité de feux », annexe 1), l'indemnité
d'équipement (art. 15.2), l'indemnité spéciale CDII (annexe 1, 4.4), le dépassement du temps d'un service (annexe 1,
2.14), l'intéressement à la recette (annexe 5, 3.5.2) et la majoration de service supplémentaire (annexes 2 et 5) ; les
indemnités de transport d'instruments volumineux (annexe 2, art. 6), de bleu (avenant du 21/07/2025, annexe 1),
d'astreinte (annexe 2, III.3, art. 8 ; annexe 5, 4.1.1), compensatrice de repos (annexe 4, 2.2 ; annexe 5, 2.2), les
primes de capitaine remplaçant, de swing (annexe 3, 4.3.1) et sur les ventes (annexe 1, 4.6 et 4.9), la majoration d'un
jour férié (art. 10.2) et le salaire de création (annexe 6, 3.2) de la 3090 ; et, dans les barèmes, l'indemnité
d'équipement de la 3090, 1 € par jour (`tarifs_conventionnels`, art. 15.2)). Les autres règles entrent par une transcription citée (`kali-<IDCC>-…` dans le dossier
au-dessus), faite d'après cet entrepôt. Les minima et clauses relevés ne couvrent que la 1285 et la 3090 (ticket #437
du privé).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `articles.jsonl.gz` : `e9843882c8cfe99d314791e0ddcdc5caef77f7bdb8f9b3b15bad9936ac13b4c0`
- `etat.json` : `b0550247312e7a76a7dbdae3ae49d5d89607bd92b4e97b0f1e9b2f8b4baf9ab4`
