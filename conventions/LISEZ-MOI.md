# Le texte des conventions collectives, servi par GitHub

Un fichier par convention suivie, `<forme>/<IDCC>.json` : le texte de la convention tel que la base KALI de la DILA le
livre (le plan, et chaque article en blocs : toutes ses versions, finies comprises), dans la forme que
la compagnie garde (`droit::texte_de_convention::TexteDeLaConvention`). Ce dossier est hors de `logiciel/` : il ne part
pas dans l'archive de mise à jour, mais il part à « Publier » : GitHub le sert au tag de la version publiée. Seul le
texte de la 1285 et de la 3090 part aussi avec le logiciel, compressé (« Le texte envoyé avec le logiciel », plus bas).

## La forme est dans l'adresse

`<forme>` est le numéro de la forme du fichier (`droit::texte_de_convention::FORME_SERVIE`, aujourd'hui `2` ; `1/` garde la forme d'avant, où le fichier ne portait que les articles en vigueur, ceux finis dans les
douze mois et ceux que citaient nos données). Une
installation lit le fichier dans la forme de sa version, en strict. Quand `TexteDeLaConvention` change (une clé de plus,
une clé retirée, un type autre), `FORME_SERVIE` prend le numéro suivant et les fichiers s'écrivent dans un dossier neuf
(`2/`). Chaque installation prend son texte au tag de sa version (« Qui le prend ») : c'est le tag qui sépare les
versions, et le numéro de forme dit au dossier de la compagnie dans quelle forme s'écrit le fichier qu'il garde. Une
installation à jour qui garde un fichier d'une ancienne forme ne le lit plus : la route `convention` répond que le
texte ne se lit pas dans cette version, et l'ouverture suivante d'une compagnie du monde réel le remplace.

## Qui le prend

GitHub le sert brut, **au tag de la version publiée de chaque installation**, jamais depuis `main`, à l'adresse
`https://raw.githubusercontent.com/LeandreSimioni/PuppetPaie/v<VERSION>/conventions/<forme>/<IDCC>.json`
(`routes::convention::adresse_servie`, le seul endroit où elle s'écrit ; `<VERSION>` est celle que le logiciel lit dans
`logiciel/VERSION`, `compagnie::maj::courante`, et `v<VERSION>` le tag que « Publier » donne à la Release). Le texte
d'une convention part donc à la publication, avec les données de calcul qui le citent, et après qu'on l'a traité
(Léandre, 02/12/2026 : « il faut qu'on décide nous quand la version à jour part en production, après traitement ») :

- **le logiciel**, à son ouverture (la route `ouverture`, pas les tours de la veille ; une compagnie du monde réel
  seulement, jamais une fictive ni la démo), prend le fichier de **sa** convention et le pose dans
  `config/conventions/<IDCC>.json` de la compagnie s'il y manque ou s'il a changé (`routes::convention::tenir_a_jour`),
  sans attendre plus que `routes::convention::DUREE_DU_TEXTE_SERVI`. Une convention que ce dossier ne sert pas à ce
  tag (404) n'a rien à prendre ; une panne du réseau (tout autre statut, un corps qui n'est pas du JSON) se dit avec ce
  qui n'a pas répondu (« Texte de la convention 3090 : réseau injoignable. » ; l'adresse et la cause vont au
  diagnostic) ; un JSON reçu qui n'est pas le texte de cette convention, ou une version installée qui ne se lit pas,
  fait un incident, et ne remplace rien. La route `convention` le montre ;
- **la page de puppetpaie.fr** `/convention/` (`atelier/site/convention/`) le prend à l'adresse que la route
  `convention` lui rend toujours (`servi`), à la première ouverture de chaque convention dans l'onglet, et le montre par
  la même route, dans le moteur du navigateur : elle montre le texte servi au tag de la version de la démo qu'elle fait
  tourner (la dernière Release).

Une installation sans version publiée n'en invente pas : une copie de développement ou un worktree porte le
`logiciel/VERSION` du dépôt et prend le texte à ce tag, comme la mise à jour et le filet lisent ce même fichier ; un tag
qui ne sert pas ce dossier répond 404, et rien ne se prend.

Un fichier changé ici sur `main` n'est servi qu'à la publication suivante ; les compagnies le prennent à leur ouverture
qui suit leur mise à jour.

**Le texte envoyé avec le logiciel** : celui de la 1285 et de la 3090 (`droit::texte_de_convention::ENVOYEES`) part
aussi dans `logiciel/donnees/conventions/<IDCC>.json.gz`, le fichier de ce dossier octet pour octet, compressé ;
`releve-conventions fichier` l'écrit avec lui. À l'ouverture de toute compagnie de l'une d'elles, fictives et démo
comprises, sans réseau, il se pose dans `config/conventions/<IDCC>.json` s'il y manque ou s'il en diffère
(`routes::convention::poser_le_texte_envoye`) : une fictive suit chaque mise à jour, et un fichier d'une ancienne forme
se remplace à la première ouverture qui suit ; une compagnie qu'on n'a pas ouverte ne l'a pas. Pour une compagnie du
monde réel, le texte servi se prend ensuite (`tenir_a_jour`) : à une même version, c'est le même texte, et rien ne
s'écrit (le test `le_texte_envoye_est_le_texte_servi` tient l'égalité) ; s'ils diffèrent (une copie de développement
dont le tag sert un autre texte), chaque ouverture écrit l'un puis l'autre, et le texte servi reste.

**Ce que la page montre** : le fichier porte tout, mais le plan de la route `convention` ne montre que les articles en
vigueur, ceux finis dans les douze mois avant aujourd'hui, et l'article ouvert, quelle que soit sa fin : un article
abrogé que cite une donnée s'ouvre par son lien, à sa place dans le plan (`routes::convention`, `Montrer::montre`).

## Le lire

C'est le seul texte d'une convention (Léandre, 03/12/2026 : « Toutes les références, elles doivent être faites à la
nouvelle version ») : on y lit un article pour ranger un métier ou le citer, et une donnée le cite par l'IDCC et
l'article (`{"idcc": "3090", "emetteur": "convention", "article": "KALIARTI…", "citation": "…"}`,
`droit::source::TexteCite::Convention`), sa citation vérifiée dans ce texte, lignes jointes comme la page les montre
(`moteur/tests/fichiers/sources.rs`). Depuis la racine du dépôt :

```
atelier/sources/atelier/bin/linux/moteur-atelier releve-conventions article conventions 1285 X.3
atelier/sources/atelier/bin/linux/moteur-atelier releve-conventions chercher conventions 3090 cachet
```

La première rend chaque version des articles d'un numéro, avec leur état, leurs dates, le texte qui les porte et leur
contenu, chaque tableau en colonnes ; la deuxième, une ligne par article dont le texte porte le mot.

**Où le moteur s'en sert** : chaque `source` d'une donnée livrée qui cite une convention (`minima-conventionnels.json`,
`clauses-conventionnelles-base.json`, `rubriques-base.json`, `prevoyance-conventionnelle-base.json`,
`organismes-base.json`, `bareme.json`), que la route `convention` ouvre à l'article cité, le passage surligné.

## Comment les refaire

**Chaque semaine, tout seul** : le flux « Conventions » (`.github/workflows/conventions.yml`, le dimanche à 3 h 17 UTC,
ou à la main depuis l'onglet Actions) refait le fichier de chaque convention suivie, compare pour chaque article que citent nos données le
texte servi sur `main` et le neuf (`releve-conventions comparer`), et, si un texte a changé, pousse la branche fixe
`conventions` (à la place de la précédente) et met à jour sa PR en brouillon vers `main`, ou l'ouvre, en nommant les
conventions changées, puis les listes de la comparaison, puis ce qui a raté :

- **les liens cassés** : un article cité, absent du texte neuf de sa convention ; le flux finit en échec ;
- **les textes de salaires à porter** : un texte en vigueur, dont le titre parle de salaires ou qui écrit un montant en
  euros, que `minima-conventionnels.json` ne nomme pas ; il ne change aucun article cité, il s'ajoute. Ou un accord que
  nos grilles portent sans son extension, alors que son texte est étendu. Le flux finit en échec jusqu'à ce que sa grille soit portée (et ses tarifs au
  barème), ou que la note de la convention le nomme et dise pourquoi il ne l'est pas ;
- **les articles cités qui changent** (en vigueur dans l'ancien, fini ou remplacé dans le neuf, ou son contenu autre),
  chacun avec la donnée qui le cite (le fichier, l'endroit, ce que dit l'entrée : la rubrique, le métier…) et l'article
  qui le remplace quand la base le dit (le même numéro, dans le même texte, qui commence le jour où il finit) : **à
  traiter avant de fusionner** ; le flux ne finit pas en échec pour cela (une donnée d'une année passée cite
  légitimement un article fini) ;
- **les textes nouveaux ou étendus** : à lire, ils peuvent changer une règle.

Rien de changé : pas de PR. Le flux ne sert rien par lui-même : sa PR va sur `main`, et le texte part à la publication
suivante. Une PR ouverte par le jeton de GitHub ne lance pas « Tests » : son texte dit comment le lancer à la main, et
« Tests » repasse de lui-même après sa fusion sur `main`, comme après toute fusion.
Une fusion qui citerait un article absent du fichier servi de sa convention se voit aussitôt : le flux « Articles
cités » (`.github/workflows/articles-cites.yml`) part à chaque fusion sur `main` qui touche `logiciel/donnees/` ou ce
dossier, et finit en échec en nommant chaque lien cassé ; on le corrige par une PR avant de publier. Le test
`conventions_servies` de l'atelier dit la même chose (`cargo test --profile essais -p atelier`, dans la cible de
l'atelier).

**Un fichier ne change que si son texte change** : la commande laisse tel quel le fichier qui dit déjà la même chose
(la même convention, le même titre, le même plan, article par article) ; `source` et `fabrique_le` disent
alors le jour où il a changé pour la dernière fois. Le texte change quand la DILA livre un article ou un texte neuf,
modifié ou abrogé ; un article fini reste dans le fichier.

**À la main**, depuis `atelier/sources` (le réseau de la DILA est nécessaire ; la base entière, 180 Mo, et ses
livraisons se lisent une fois pour toutes les conventions) :

```
atelier/bin/linux/moteur-atelier releve-conventions fichier ../../conventions
```

La commande écrit dans `../../conventions/<forme>/`. Sans IDCC, elle fabrique le fichier de chaque convention que cite
`logiciel/donnees/sources.json` (et de celles mises de côté pour être relevées) ; avec des IDCC (`… fichier
../../conventions 1285 3090`), de celles-là seulement. Une convention qui n'est pas suivie, qui ne s'assemble pas ou ne
s'écrit pas n'arrête pas les autres : la commande la nomme et refuse à la fin.
