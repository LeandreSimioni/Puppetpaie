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

**Un français typé est entier, ou ce n'en est pas un** : le texte et son article, les dates où il vaut, chaque nom par son type, et tous les cas,
jusqu'au dernier. Il se tire de l'article complet, notes de date comprises, jamais d'un extrait. Le module refuse celui à qui il manque son
texte ou sa date.

**Chaque règle a son français typé, pour de bon.** Qu'il soit écrit par nous ou par le compilateur ne change rien : c'est le même objet, il
vaut autant, et le logiciel n'a pas à le savoir. La différence ne compte que quand on travaille sur le compilateur, dont le but est
d'écrire lui-même, petit à petit, le français typé de tous les articles.


Un exemple entier, le mois incomplet d'un artiste (convention 1285) :

**Le français vulgaire.** « Si le premier et/ ou le dernier mois civil est incomplet, le salaire de celui-ci est calculé en
multipliant 1/21 du montant du salaire mensuel inscrit au contrat (lequel ne peut être inférieur au minimum mensuel garanti)
par le nombre de jours ouvrés figurant au contrat. »

**Le français typé**, d'abord en phrases. « Si le premier ou le dernier mois du contrat est incomplet, alors le salaire de ce mois est égal au
salaire mensuel du contrat, divisé par 21, multiplié par le nombre de jours ouvrés du contrat dans ce mois. Le salaire
mensuel du contrat est au moins égal au minimum mensuel garanti. »

**Le même, tel que le compilateur le redit** : chaque condition et chaque calcul à sa place, prêt à se transcrire en Rust.

```
SI    (le mois est le premier du contrat OU le dernier du contrat)
  ET  le mois est incomplet
ALORS salaire du mois = le plus grand de (salaire mensuel du contrat, minimum mensuel garanti)
                        ÷ 21 × jours ouvrés du contrat dans ce mois
SINON cette phrase ne dit rien : une autre règle donne le salaire du mois
```

## Ce qui sort se branche à la place de la formule

Léandre, 01/01/2027 : « Qu'il puisse remplacer la formule à son endroit. » La règle sortie est du Rust de la paie ; le français qu'on
relit n'en est qu'une autre écriture.

- **Une règle entre par une seule liste**, `droit/src/regles_des_textes/liste.rs` : son nom, ce qu'elle reçoit, ce qu'elle rend, et la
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

**Devant une phrase mal lue, on part de la formule**, pas de la phrase (Léandre, 01/01/2027 : « partir de la finalité, c'est-à-dire de
la formule telle qu'on a à la fin, et de comprendre pourquoi une phrase n'est pas bien lue, plutôt que d'essayer de partir de la phrase
et de lui faire dire ce qu'on a envie qu'elle dise »). Si la phrase est claire et la tournure courante, il manque un lien général. Si
c'est la phrase qui est bancale, elle se réécrit. Dans le doute, on réécrit : une réécriture se voit et s'enlève, une exception fausse
d'autres phrases sans bruit. La même réécriture faite une dizaine de fois dit un lien qui manque.

Une tournure qui a deux sens se refuse : « augmenté de 50 euros, dans la limite de 1 000 euros » ne dit pas si c'est l'augmentation ou le
résultat qui est limité ; « si A et si B ou si C » ne dit pas ce que le « ou » sépare.

## À quoi on voit que c'est fait

Une règle est **lue** quand ces quatre réponses sont oui. Une seule qui manque, et elle ne l'est pas ; on ne dit alors ni
« lue » ni « finie ».

1. Ses conditions, ses exceptions, ses personnes, ses dates et son calcul sortent-ils tous de la phrase ?
2. Le calcul qui était écrit en Rust a-t-il disparu ?
3. Si l'on change un mot qui compte dans la phrase, le résultat change-t-il, ou la phrase est-elle refusée ?
4. Le code ajouté pour elle ne nomme-t-il aucun sujet de paie ?

## L'ordre du travail

1. **Ce qui doit sortir, d'abord** (Léandre, 01/01/2027 : « Il doit déjà capable être de sortir tout. Et après, on lui fera rentrer
   des trucs. ») : chaque formule du logiciel s'écrit en mots, et ce que le compilateur n'en comprend pas dit le lien qui manque.
   Ces phrases sont une épreuve, jamais une source.
2. **Le compilateur**, à part, mais branchable : ses mots désignent dès maintenant les valeurs de la paie.
3. **Toutes les citations dedans**, d'un coup : celles qui passent, celles à qui il manque un mot ou un lien, celles qu'on
   réécrit.
4. **Le branchement**, sujet par sujet. Le calcul d'aujourd'hui sert de contrôle ; quand les deux diffèrent, on cherche
   lequel a raison dans le texte. L'ancien calcul s'efface dans le commit qui branche le nouveau.

## Ce que le logiciel fait aujourd'hui

`droit::grammaire` prend dans les phrases les nombres, les taux, les dates et une partie des conditions. La formule et le
reste des conditions sont le plus souvent écrits en Rust, sujet par sujet (`droit/src/grammaire/mesures/`) : pour le mois
incomplet ci-dessus, seul le 21 est lu. Une seule règle va de la phrase à la formule, celle de la réduction générale
(`droit/src/grammaire/formule_ecrite.rs`). La grammaire est dans le code, et environ la moitié de ses règles sont en fait des
mots. Tout cela tient jusqu'au branchement, et rien de neuf ne s'y ajoute.
