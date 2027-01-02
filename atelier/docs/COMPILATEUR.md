# Le compilateur : une phrase entre, une règle de paie en sort

Cette page dit ce qu'on construit. Elle fait foi sur la lecture des textes. **Il est dans
`atelier/sources/compilateur/`, et ses premières règles arrivent à la paie** : la dernière partie dit ce que le logiciel fait aujourd'hui à la place.

Léandre, 01/01/2027 : « on passe d'une phrase à du Rust. Direct, il n'y a pas d'autre entrée. » ; « Le lecteur, pour moi, il
doit tout faire. Il n'y a pas de code écrit à la main. » ; « C'est la phrase qui décide de tout. »

## La règle

**Une règle de paie est une phrase.** Le compilateur la lit en entier et en sort la règle entière : quand elle s'applique,
sauf quand, à qui, à partir de quand, et le calcul. Aucune règle de paie ne s'écrit en Rust : ni un nombre, ni une formule,
ni une condition, ni une exception, ni le nom d'une convention ou d'un métier.

## Trois formats, et il n'y en a pas d'autre

Léandre, 01/01/2027 : « Ya que trois formats. Français vulgaire, français typé, code Rust. »

1. **Le français vulgaire** : le texte de loi, tel qu'il est publié.
2. **Le français typé** : la même règle, entière, dite avec les mots et les types du logiciel.
3. **Le code Rust** : l'équivalent exact du français typé. On passe de l'un à l'autre dans les deux sens, sans rien perdre ni deviner.

```
français vulgaire  →  français typé  =  code Rust  →  paie
```

**Ce sont deux étapes, et on ne fait jamais les deux en même temps.**

- **Du français vulgaire au français typé** : on comprend le texte. C'est la seule étape où l'on interprète, et elle se relit, l'article en
  face. Elle ne s'occupe pas du Rust.
- **Du français typé au Rust** : on ne comprend plus rien, on transcrit. Elle ne regarde jamais l'article, n'interprète pas, et réussit à
  tous les coups, ou nomme le mot qui n'a pas de type. Ce qui manque au français typé se corrige dans le français typé, jamais ici.
  C'est un module à part, `atelier/sources/equivalence/` : il va dans les deux sens, ne prend rien au compilateur, et ses mots
  (`mots.json`) donnent à chaque type du logiciel un nom, un seul. Son écriture est celle du compilateur (SI, ALORS, SINON, PAS, =, ×) ; l'une
  ou l'autre se change, jamais les deux en même temps.

**Chaque règle a son français typé, pour de bon.** Qu'il soit écrit par nous ou par le compilateur ne change rien : c'est le même objet, il
vaut autant, et le logiciel n'a pas à le savoir. La différence ne compte que quand on travaille sur le compilateur, dont le but est
d'écrire lui-même, petit à petit, le français typé de tous les articles.

**Le français typé est tenu pour vrai** (Léandre, 02/01/2027 : « On considère comme vrai le français typé »). Son sens se pèse une fois, en l'écrivant,
le texte en face. Ensuite plus rien ne le recontrôle : ni outil, ni test, ni comparaison automatique avec le texte. Vérifier ce que lit le compilateur est
un autre travail, à part, et c'est alors le français typé qui sert de corrigé.

### Rien n'a besoin de passer en force

Léandre, 01/01/2027 : « Si on peut pas, pas grave, on passe au suivant. » Le français typé vaut autant, que le compilateur l'écrive ou nous : il y
a donc toujours une autre sortie que de tordre quelque chose.

- **Le compilateur ne lit pas l'article** : on écrit le français typé, l'article en face.
- **Le module ne sait pas écrire une ligne** : on améliore le module, à un autre moment ; la ligne ne change pas.
- **Le texte ne dit pas quelque chose** : un autre texte le dit, et entre sous son propre nom, ou Léandre signe une décision.
- **Rien de tout cela ne marche** : on le dit, et on passe à la règle suivante.

**Les déviances à éviter.** Elles sont toutes arrivées, plusieurs fois, et c'est toujours la même : vouloir que le Rust marche, et plier le reste
pour ça.

- Revenir au texte ou au compilateur pendant qu'on fait le Rust ; penser au Rust pendant qu'on lit le texte.
- Écrire une ligne « parce que sinon ça ne marche pas ». La seule raison d'écrire une ligne, c'est que le texte la dit.
- Dire « c'est bon » parce que l'aller-retour est exact ou que les montants tombent juste : cela ne dit rien du sens.
- Compiler ou essayer le logiciel quand rien n'est branché.
- Demander à Léandre ce que les textes disent, ou s'arrêter au premier texte sans chercher les autres (notice, commentaire officiel).
- Changer un français typé validé sans le dire.
- Tordre le compilateur, ou y ajouter un lien, pour faire passer un seul article.

**Le signe** : ça coince, et l'on cherche comment le faire passer. C'est là qu'on s'arrête, et qu'on dit « ça ne passe pas, et voici pourquoi ».

### Ce qu'un français typé porte, toujours

Il se tire de l'**article complet**, notes de date comprises, jamais d'un extrait. Il est entier, ou ce n'en est pas un :

1. **son texte** : le code ou la convention, l'article, et le lien de la version lue ; ses renvois à d'autres textes ;
2. **ses dates** : ce qui se date (le jour du versement, la fin du contrat…), à partir de quand, jusqu'à quand ;
3. **de quoi il parle** : la notion entière (« taxe sur les salaires de l'année », pas « taxe »), et chaque nom est celui d'un type ;
4. **ce qu'il faut pour le calculer** ;
5. **tous les cas que le texte dit, jusqu'au dernier** ; ce qu'il laisse seulement entendre se cherche dans un autre texte ;
6. **quand rien n'est dû, pourquoi** : la condition elle-même le dit.

Le module refuse celui à qui il manque son texte, sa date ou un type. Il ne voit pas un cas oublié ni un extrait : cela se relit, l'article
en face. **Des SI et des ALORS avec les mots de la loi dedans ne sont pas du français typé** : c'est du français vulgaire mis en ordre.

**Ce qui manque au format se trouve en déroulant un article entier, jamais de tête** : les dates, le texte et les fractions n'y sont
entrés qu'au premier article complet.

La décote de la taxe sur les salaires, dans l'article 1679 du code général des impôts :

```
SELON code général des impôts, article 1679
LIEN https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000026950015
VALABLE pour année de la taxe à partir du 01/01/2014
RENVOIE à l'article 231 pour : taxe sur les salaires
RENVOIE à un décret pour : conditions et délais du versement
décote IL FAUT montant annuel de la taxe sur les salaires
SI montant annuel de la taxe sur les salaires ≤ 1 200 €
  ALORS rien n'est dû
SI montant annuel de la taxe sur les salaires > 1 200 € ET montant annuel de la taxe sur les salaires ≤ 2 040 €
  ALORS décote = 3/4 × (2 040 € − montant annuel de la taxe sur les salaires)
SINON il n'y en a pas
```

**Un texte ne dit que ce qu'il dit** (Léandre, 02/01/2027 : « si il faut ajouter des articles des articles s'ajoute mais on ajoute pas un sens
a un article qui ne l'as pas »). L'arrondi n'est pas dans l'article 1679 : il vient de l'article 1724 et de la notice du formulaire, chacun avec son
français typé. La notice de 2025 reste à 2025, celle de 2026 à 2026 : que la dernière continue de valoir ensuite, c'est la décision D18 qui le dit, avec le sien.
**Chaque ligne du français typé devient une contrainte en Rust, jamais une étiquette** (Léandre, 02/01/2027 : « Ça veut dire que c'est pas bien
traduit en rust, non ? Tu compte encore sur toi... »). « AVANT LE CALCUL SUIVANT » : une somme calculée n'entre dans aucun autre calcul tant que ce
texte ne l'a pas réglée. « POUR CHAQUE … » : la fonction refuse toute somme que son texte ne vise pas. S'il faut penser à une règle au moment de
brancher, elle est mal traduite. **On branche ce qui sort de l'équivalence tel quel, sans aucune condition ajoutée** (Léandre, 02/01/2027 :
« Toutes les conditions doivent être directement dans son français typé ») : une condition qui manque se dit dans le texte, puis dans son français
typé, et le branchement attend. Une décision qui vaut pour tout se branche à un seul endroit (`droit::valeur_datee::au_jour` pour la D18). Seul un renvoi reste une mention : il dit où lire, il ne calcule rien.

**Ce qu'est un montant pour un texte se dit aussi en français typé**, par une ligne « EST », dans les mots du texte et avec l'endroit qui le dit ; jamais
par une catégorie que nous aurions faite.
Les français typés sont dans `sources/equivalence/regles/`, un fichier par règle. Le module en sort tout le Rust, les types compris : rien ne s'en écrit à
la main. Un morceau qui manque en Rust veut dire que le français typé n'est pas fini : on retourne au texte.

**Une décision de l'éditeur entre comme un texte, par son français typé, et n'est écrite nulle part ailleurs.** La D18 devient la fonction
`regle_a_appliquer`, que toute règle datée consulte : sans elle, la règle ne rend rien. Les versions d'une règle se suivent dans un même fichier,
la plus ancienne d'abord : c'est ainsi que l'on sait s'il y en a une suivante. Et aucune somme ne se prend sans recevoir les avertissements.
**Le module écrit aussi l'enchaînement** : une seule fonction par somme à payer, qui appelle les règles dans l'ordre. Ce que chacune demande dit qui
passe avant, et ce que chaque texte vise dit quel arrondi va où ; une somme qu'aucun texte n'arrondit passe telle quelle. Qui branche donne ce que la paie sait, et reçoit la
somme, chaque étape avec son texte, et les avertissements. Une version qui demande une somme de plus que les autres ne la fait chercher que si c'est elle qui
vaut, et une étape dont le calcul ne s'est pas servi ne se dit pas. Les règles de `equivalence/regles` entrent dans le logiciel à la fabrication
(`droit::regles_typees`). Un texte qui raisonne par année se date par l'année (« au titre d'une année »), pas par son entrée en
vigueur ; l'année suffit alors, et le module refuse un texte qui change un jour sans dire de quelle année. « Rien n'est dû » arrête le compte ; « il n'y en a pas » le laisse continuer.
**Quand ce qui sort est confus, on relit d'abord le texte** : il est souvent plus clair que notre typé.
**On ajoute ce qu'un texte dit, jamais ce qu'on en comprend.** Un morceau qui manque se cherche dans un autre texte, et entre sous le nom de ce texte.
Que la décote se retire de la taxe, c'est le commentaire officiel (BOFiP, BOI-TPS-TS-30, § 360) qui l'écrit : elle « réduit le montant de la taxe ». Si aucun texte ne le dit, c'est une
décision, que Léandre signe.
**Un doute sur le sens se règle ici, avant l'équivalence** : elle transcrit tout, le faux comme le juste.

### L'ordre du travail : une règle à la fois

1. **Le français typé, et lui seul, jusqu'au bout.** Il est fini quand il est **fidèle** (chaque ligne est dite par le texte qu'elle nomme), **complet** (chaque
   phrase du texte y est, et le calcul va d'un bout à l'autre) et **utilisable** (il ne demande que ce que la paie sait, et rien n'y reste à choisir).
   On le vérifie **en partant du texte, phrase par phrase**, et non du typé : une phrase qui change un montant (« est relevé chaque année ») n'est jamais un simple renvoi. Ce
   qu'un texte tranche ne se demande pas à Léandre et n'arrête pas le travail : on relit, on corrige, on finit.
   Puis le texte de loi, le français typé et son Rust se posent côte à côte.
2. Le français typé ou le Rust s'améliorent, jusqu'à être propres, équivalents et fidèles à l'article. **Le compilateur ne se touche pas.**
3. La fonction se branche à sa place unique, et l'ancienne formule disparaît.
4. Alors seulement : qu'apprend cette règle pour traduire **en général** ? Jamais pour elle, qui a déjà son français typé. Si rien ne
   vient, on passe à la suivante. Sinon, on affine le compilateur, comme suit.

### À cocher pour chaque règle, avant de la dire finie

- [ ] J'ai ouvert l'article, ses versions, la notice, le formulaire et le commentaire officiel.
- [ ] Chaque phrase de ces textes a sa ligne, ou je dis pourquoi elle ne change rien.
- [ ] Chaque ligne nomme l'endroit exact qui la dit, et ses nombres y sont.
- [ ] Chaque arrondi, ceux du milieu du calcul compris, a son texte ou une décision signée.
- [ ] Un fait que la paie ne connaît pas a sa case ou son avertissement, jamais une valeur supposée.
- [ ] L'ancien calcul et le nouveau sont comparés au centime, aux seuils et aux demi-euros ; tout écart a son texte, et Léandre le sait.
- [ ] L'ancien calcul, ses mots et ses citations sont partis ; le texte montré est celui de l'année ; les mises en garde de l'écran sont toujours là.

### Affiner le compilateur, après chaque règle branchée

1. **On lui fait lire les textes de la règle, tels qu'ils sont**, sans rien changer, et on compare à notre français typé. Ce qui est lu **de travers**
   passe avant ce qui n'est pas lu : une phrase refusée attend, une phrase fausse trompe.
2. **On compte chaque tournure qui manque** dans tous les textes (les phrases que le logiciel cite, les codes, les conventions), avec ses voisines de
   même sens, et on lit des exemples : une recherche par mots ramène des faux amis. On garde les **familles** fréquentes. Une tournure qu'on ne
   trouve que dans un texte ne s'ajoute pas : ce serait tailler pour lui.
3. **On vérifie que c'est bien elle qui manque** : on retire la tournure de la phrase et on la refait lire. Si elle passe sans et pas avec, c'est le
   lien ; sinon, la phrase bute ailleurs, et c'est cet autre endroit qu'il faut chercher.
4. **On écrit le lien une fois, à un seul endroit**, à la place des façons éparses qui disaient déjà la même chose. Ce qu'il laisse sans effet se voit.
5. **On le juge sur un grand lot de textes qui n'ont pas servi à l'écrire**, et sur nos formules : phrases gagnées, perdues, changées. **Les phrases
   changées et gagnées se relisent une à une** : « lue » ne veut pas dire juste. Une seule phrase devenue fausse, et le lien se corrige ou s'enlève.
6. On note ce qui reste, et on passe à la règle suivante.

**LA MÉTHODE, devant une phrase que le compilateur ne lit pas.** Léandre, 02/01/2027 : « on a un problème, on regarde à quel point c'est courant et on
peut améliorer pour toutes ces occurrences ». Quatre gestes, toujours dans cet ordre :

1. **Le problème.** On raccourcit la phrase jusqu'au plus petit morceau qui ne passe pas, et on dit ce qui manque à la langue, pas à l'article.
2. **Est-ce courant ?** On cherche la même tournure dans tous les textes de loi déposés et dans les conventions livrées. On compte les phrases qui
   l'emploient, et combien se lisent déjà.
3. **On améliore pour toutes ces phrases.** La règle dit la tournure avec ses variantes, jamais un morceau de la phrase de départ. Un mot simple qui manque
   au vocabulaire s'ajoute toujours.
4. **On recompte**, sur ces phrases et sur le groupe de contrôle, sans l'article de départ. D'autres textes se lisent mieux : la règle reste. Seul
   l'article de départ passe : elle s'enlève, et nous écrivons son français typé nous-mêmes.

*L'exemple.* Le 1679 A bute sur « l'année du franchissement de ce seuil ainsi que des trois années suivantes ». Ce qui manque : un nombre d'années
« suivantes » désigne des années précises, pas une durée. C'est courant : 62 phrases emploient une tournure de cette famille, dont « durant l'année de leur
création et les deux années civiles suivantes ». La règle s'écrit donc pour toutes : l'année, le mois, le jour, et ceux qui suivent.

Une phrase qui cesse de se lire se regarde aussi : si elle était lue de travers, la voir signalée est un progrès. L'article est un exemple, « mais il doit
servir à la collectivité » ; mieux lu sans l'être entièrement, c'est déjà un progrès, et ce qui reste ambigu attend.

**Quand on s'occupe du compilateur, on ne s'occupe que de lui** (Léandre, 02/01/2027 : « Ça touche pas le logiciel »). On ne fabrique que le
compilateur et on ne juge que ses lectures ; le logiciel entier ne se vérifie pas, ni pendant ni à la fin de ce travail.

**Le groupe de contrôle** est tiré au hasard dans tous les textes déposés, sans l'article dont on est parti, et se compte par curseurs, de l'original au
français typé :

| Curseur | Où il doit être |
|---|---|
| le numéro de l'article, le lien, le titre du texte, ses dates | 100 % : ils se recopient |
| les articles que le texte cite (`RENVOIE`) | 100 % : sans eux, aucune référence ne tient |
| les phrases, leurs conditions et leurs calculs | le plus possible, modèle après modèle |

Ce compte juge une modification ; il n'est pas le but. On ne cherche pas à le faire monter, on cherche à ne plus lire de travers.

## Ce que le compilateur doit rendre : notre français typé, et rien d'autre

Léandre, 02/01/2027 : « que le français typé corresponde à l'article et que le compilateur puisse sortir le maximum d'informations pour qu'on puisse
ensuite construire, grâce au module équivalence, un Rust ». On lui donne **un article entier**, tel que le fichier officiel le porte ; il rend un français
typé **dans le format exact du module**, celui que nous écrivons à la main. Il n'y a pas deux formats, ni d'étape entre les deux : c'est le
compilateur lui-même qui va jusqu'au français typé.

**Quand il n'y arrive pas, ce n'est pas grave : on l'écrit nous-mêmes**, et ce français typé lui sert ensuite de modèle. Léandre, 02/01/2027 : « petit à
petit, on va l'améliorer, modèle après modèle », « il y aura de moins en moins de non traduits ».

**On ne touche alors ni au module, ni aux règles déjà branchées : seulement au compilateur.**

**Une phrase finie ne laisse rien à compléter.** Quand les dates d'une phrase disent que son dernier effet précède la version de l'article qu'on lit, le
compilateur la met de côté et l'écrit (« plus aucun effet après le 31/12/2021 »). Il le tire des dates, jamais d'une liste. Un droit né dans une période,
sans terme dit, vaut toujours.

| Ligne | Où il la prend |
|---|---|
| `SELON`, `LIEN` | le fichier officiel : il les recopie |
| `VALABLE` | les dates du fichier, toujours : un article vaut à la date où on le lit, tant que le fichier ne dit pas qu'il a fini |
| `RENVOIE` | la phrase : « visée à l'article 231 », et ce qui s'y rapporte |
| `QUI` | la phrase : les employeurs qu'elle énumère, avec ses propres mots, conditions comprises ; ils prennent un seul nom (« employeur nommé par l'article… ») |
| `EST`, `POUR CHAQUE`, `AVANT LE CALCUL SUIVANT` | la phrase, et elle seule |
| `IL FAUT` | se déduit du calcul |
| `SI`, `ALORS`, `SINON`, `TOUJOURS` | la phrase ; chaque nom y est celui d'un type (`equivalence/mots.json`) |

- **Ce qu'il ne sait pas dire, il le signale à sa place, par une ligne « À COMPLÉTER »** : une phrase qu'il ne lit pas, un nom sans type, un cas dont le
  texte ne parle pas. Il ne l'invente jamais, et le module refuse un français typé où il en reste.
- **Ce qu'il a lu sans lui donner d'effet se dit à côté**, pour être relu.
- **Nos français typés servent de modèle** : on lui donne le même article, et l'on regarde ligne par ligne s'il retrouve la même chose. Un écart se
  regarde dans le texte avant de se corriger dans le compilateur.

## Ce qui sort se branche à la place de la formule

Léandre, 01/01/2027 : « Qu'il puisse remplacer la formule à son endroit. » La règle sortie est du Rust de la paie ; le français qu'on
relit n'en est qu'une autre écriture.

- **Une règle que nous avons écrite en français typé entre par `equivalence/regles`** (plus haut). **Une règle que le compilateur lit lui-même dans son texte
  entre par une seule liste**, `droit/src/regles_des_textes/liste.rs` : son nom, ce qu'elle reçoit, ce qu'elle rend, et la
  donnée qui cite son texte. `droit/build.rs` prend la citation dans le texte déposé, ou sa réécriture écrite en face d'elle, et la
  compile ; **le logiciel ne se fabrique pas** si la règle n'en sort pas avec ces types-là. Aucun texte ne se relit chez la compagnie.
- **On part du logiciel** : chaque endroit où une formule est écrite à la main, ce qu'elle reçoit, ce qu'elle rend. C'est la liste de ce
  qui doit sortir.
- **Les types se font dans le logiciel, et la liste est fermée** : le brut, chacun des nets, les cotisations du salarié, celles de
  l'employeur, le coût employeur, l'impôt prélevé, l'assiette de la CSG, le SMIC, le plafond de la Sécurité sociale, les deux salaires de
  référence. Une notion que les textes nomment, ou qui revient souvent, a le sien ; un intermédiaire du calcul n'en a
  pas besoin.
- **C'est cette liste qui dit au compilateur comment traduire** (Léandre, 01/01/2027 : « c'est ceux-là qui vont après expliquer au
  compilateur comment il doit traduire les textes ») : un nom qui entre dans un calcul se traduit en un type de la liste, ou la règle se
  refuse en le nommant. « Salaire brut » et « rémunération brute » sont le même brut ; « salaire brut mensuel » dit un mot de plus, et se
  refuse tant que rien ne dit ce que ce mot change.
- **Le mot porte son type, au même endroit** (Léandre, 01/01/2027 : « c'est bien une seule liste, et comme ça, c'est plus facile pour le
  compilateur de sortir les types ») : `type`, dans `langue/mots.json`. Un mot sans type sert à lire ; un type sans mot n'est nommé par aucun
  texte.
- **Une unité n'est pas un type de mot** : « euro », « heure », « jour », « mois », « taux » disent comment une valeur se compte, pas laquelle c'est.
  Ce qui a son nom a son type : les heures supplémentaires, les heures complémentaires, les jours ouvrables, le nombre de cachets, l'effectif.
- **Un type qui manque s'ajoute au logiciel**, jamais au compilateur ; une phrase mal dite se réécrit.
- **Le même type va de la phrase à la fiche de paye** : le brut qu'une règle reçoit est celui que le calcul a fait et que le bulletin
  imprime ; une ligne montrée tire son nom de la notion, jamais d'un mot écrit à côté.
- **Ce que cela montre de trous se règle** : une formule qu'aucun texte ne remplit, un mot sans valeur, une valeur sans mot, deux valeurs
  pour une même notion.

Rust tient le branchement ; le sens d'une phrase se relit au début, la phrase, la règle et la formule d'aujourd'hui côte à côte.

## Un tableau se lit comme une phrase

Chaque case chiffrée est une règle : sa ligne et sa colonne en disent les conditions, le titre de la colonne dit ce qu'elle vaut, et
« (En euros.) » au-dessus dit l'unité. Le compilateur lit chaque titre avec les mêmes mots et les mêmes liens qu'une phrase ; un titre
qu'il ne lit pas est un nom que le texte donne lui-même (un métier, un groupe, une salle), et reste une condition. Un titre trop court
pour dire de quoi il parle (« 1 à 7 », sans dire sept quoi) se réécrit en face, comme une phrase.

## Un texte en appelle un autre

« Au taux prévu à l'article L. 241-3 », « dans les conditions prévues à… », « par dérogation à… » : le compilateur ouvre les règles de
cet autre texte, dans sa version du jour, et y prend la valeur ou les conditions. Un texte absent se nomme, et seul attend le calcul
qui en a besoin ; deux textes qui se renvoient l'un à l'autre se refusent, en les nommant.

« Chaque mois », « pour chaque salarié », « le total de », « le plus élevé des » : le calcul se fait élément par élément, sur une liste
que la paie donne.

## Les pièces

| Pièce | Ce qu'elle contient | Où |
|---|---|---|
| **Les textes officiels** | la citation, sa date, son lien | un fichier, lisible par tous |
| **Le français typé** | la règle de chaque article, en face de sa citation | un fichier, lisible par tous |
| **Les décisions de l'éditeur** | ce qu'aucun texte ne dit, et le sens choisi quand une phrase en a deux | la page des décisions |
| **Le vocabulaire** | les mots : noms, verbes, articles, noms propres | un fichier, lisible par tous |
| **Les liens** | la façon de les agencer : les liens logiques | un fichier, lisible par tous |
| **Les types de la paie** | la liste fermée, dans le logiciel, et les mots qui disent chacun | du Rust, et un fichier lisible par tous |
| **Le compilateur** | le mécanisme qui assemble, et les opérations de base | du Rust, le plus petit possible |

### Le vocabulaire : les mots

Un mot s'écrit une fois, avec sa nature, ses synonymes, ses accords et, s'il a un sens en droit, sa définition et le texte
qui la donne. Un nom composé (« contrat à durée déterminée ») est un mot. Un mot qui a plusieurs sens les a tous, et le
compilateur prend celui qui va là où il est ; s'il ne peut pas choisir, il refuse. **Jamais un morceau de phrase.**

Une définition sert à comprendre, pas à calculer : chaque mot se clique dans la citation, même quand aucun calcul n'a
besoin de sa définition.

### Les liens logiques

Un lien relie des mots et dit ce qu'il en fait. Il s'écrit une fois, pour toute la paie, et ne nomme jamais un sujet de paie.

```
« X dans la limite de Y »      →  le plus petit de X et Y
« X sans être inférieur à Y »  →  le plus grand de X et Y
« X majoré de T % »            →  X + X × T %
« X seulement si C »           →  si C, alors X ; sinon, rien
« X lorsque C »                →  si C, alors X ; les autres cas se disent ailleurs
« X sauf C »                   →  X, et pas dans le cas C
« X ne peut excéder Y »        →  X, limité à Y ; d'une durée, une obligation : elle se respecte, elle ne se recalcule pas
```

**Un synonyme s'écrit une fois** : « d'après » est « selon », « ainsi que » est « et », « tant que » est « lorsque ». Un lien ne s'écrit
qu'avec le mot principal, et se lit avec tous les autres. Une liste à puces (« 1° A ; 2° B ; 3° C ») se lit comme « A, B et C ».

**« Excepté pour les emplois saisonniers » n'est pas un lien** : « excepté pour » est un lien, « emploi saisonnier » est un mot.

Quand deux lectures se présentent, le lien le plus précis l'emporte ; un complément se rattache au mot le plus proche avec lequel il
s'accorde ; et l'autre sens est signalé, pour être relu. Une valeur par cas (« 1 mois si…, 2 mois dans les autres cas ») est un seul
calcul, dont une seule ligne vaut. Un emplacement peut exiger sa mesure : « deux mois de [une somme] » lit un salaire, pas une
ancienneté.

### Le compilateur : le mécanisme

Il ne contient que les opérations de base (additionner, multiplier, diviser, comparer, arrondir, si, et, ou, l'ordre de deux
dates) et leurs types : ajouter des jours à des euros ne se compile pas. Un an a douze mois et une semaine sept jours ; un mois en
jours, c'est un texte qui le dit, sinon le calcul refuse. Il ne sait pas s'il lit une cotisation ou un congé.

**Il lit toute la phrase, ou il la refuse en disant quel morceau il n'a pas compris.** Il ne saute rien : un mot qu'il laisse
sans effet se voit. Un montant ou un taux qui se cacherait dans un nom (« la cotisation de 5 % ») se refuse aussi : un chiffre entre
dans le calcul, ou la phrase ne passe pas. Deux paliers qui se touchent (« de dix à quinze ans », « à partir de quinze ans ») ne valent
jamais ensemble.

**La règle comprise se redit en français**, à partir de la formule seule et sans regarder la phrase. Les deux se relisent côte à côte :
c'est ainsi qu'on voit une phrase lue de travers, et qu'une personne qui ne code pas peut la juger.

### Le français typé que nous écrivons : ce que le compilateur ne lit pas encore

On l'appelle ici une réécriture.

Le but n'est pas un lecteur qui comprenne toutes les phrases de la loi. Devant une phrase qui ne passe pas :

1. un mot ou un lien **général** manque : on l'ajoute au vocabulaire ou aux liens ;
2. la phrase est mal tournée : on la réécrit, et la réécriture se montre en face de la citation ;
3. la phrase a deux sens : on le dit à Léandre, et la réécriture porte le sens choisi.

Une réécriture dit toute la règle et rien de plus : ni une valeur, ni une condition, ni une assiette que la citation ne dit pas. Chaque
réécriture dit son **motif**. Dès que le compilateur tire de la citation le même français typé, c'est le sien qui sert : la règle, elle, n'a
pas changé.

On n'ajoute jamais au compilateur ni aux liens une exception pour une seule phrase. Il y a le moins de réécritures
possible, et il y en aura.

**Quand on travaille sur le compilateur, et là seulement : devant une phrase mal lue, on part de la formule**, pas de la phrase (Léandre, 01/01/2027 : « partir de la finalité, c'est-à-dire de
la formule telle qu'on a à la fin, et de comprendre pourquoi une phrase n'est pas bien lue, plutôt que d'essayer de partir de la phrase
et de lui faire dire ce qu'on a envie qu'elle dise »). Si la phrase est claire et la tournure courante, il manque un lien général. Si
c'est la phrase qui est bancale, elle se réécrit. Dans le doute, on réécrit : une réécriture se voit et s'enlève, une exception fausse
d'autres phrases sans bruit. Cela sert à trouver le lien qui manque, jamais à plier un français typé au calcul que le logiciel fait déjà. La même réécriture faite une dizaine de fois dit un lien qui manque.

Une tournure qui a deux sens se refuse : « augmenté de 50 euros, dans la limite de 1 000 euros » ne dit pas si c'est l'augmentation ou le
résultat qui est limité ; « si A et si B ou si C » ne dit pas ce que le « ou » sépare.

## À quoi on voit que c'est fait

Une règle est **lue** quand ces quatre réponses sont oui. Une seule qui manque, et elle ne l'est pas ; on ne dit alors ni
« lue » ni « finie ».

1. Ses conditions, ses exceptions, ses personnes, ses dates et son calcul sortent-ils tous de la phrase ?
2. Le calcul qui était écrit en Rust a-t-il disparu ?
3. Si l'on change un mot qui compte dans la phrase, le résultat change-t-il, ou la phrase est-elle refusée ?
4. Le code ajouté pour elle ne nomme-t-il aucun sujet de paie ?

## Ce que le logiciel fait aujourd'hui

`droit::grammaire` prend dans les phrases les nombres, les taux, les dates et une partie des conditions. La formule et le
reste des conditions sont le plus souvent écrits en Rust, sujet par sujet (`droit/src/grammaire/mesures/`) : pour le mois
incomplet d'un artiste (convention 1285), seul le 21 est lu. Trois vont plus loin : la formule de la réduction générale sort de sa phrase
(`droit/src/grammaire/formule_ecrite.rs`) ; ce qui reste dû de la taxe sur les salaires sort des français typés (`droit::regles_typees`) ; l'indemnité
de fin de contrat est lue par le compilateur, mais la paie ne l'appelle pas encore (`regles_des_textes/liste.rs`). La grammaire est dans le code, et environ la moitié de ses règles sont en fait des
mots. Tout cela tient jusqu'au branchement, et rien de neuf ne s'y ajoute.
