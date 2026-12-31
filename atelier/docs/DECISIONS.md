# Les décisions de Léandre, dans ses mots

`AGENTS.md` dit chaque règle une fois. Cette page garde, telles qu'elles s'y lisaient avant le 22/12/2026, les sections
qu'il résume, avec les citations datées de Léandre : on l'ouvre pour savoir d'où vient une règle ou ce qu'elle visait, pas
pour travailler. En cas d'écart, `AGENTS.md` fait foi.

## Es-tu l'orchestrateur, un exécutant ou le trieur des retours ?

- **L'orchestrateur code lui-même** (Léandre, 12/2026 : « Fais le lot toi », « je ne veux pas que tu délègues ») ; un
  exécutant n'existe que s'il le demande. Avant, l'orchestrateur découpait et des sous-agents codaient.
- **On relit d'abord, on compile ensuite, une fois par lot** (Léandre, 15/12/2026 : « pourquoi tu compiles à chaque fois,
  c'est ça qui fait perdre un temps fou », « on compile que quand on est sûr du truc »). L'heure de code entre deux
  compilations, posée ce jour-là (« après, on pourra ajuster »), est retirée le 22/12/2026 : une vérification par lot
  la remplace.
- **Un « oui » donné à plusieurs lots vaut pour eux** (22/12/2026) ; avant, il en fallait un par ticket.
- **Un trou trouvé en route** (22/12/2026) : ce qui bloque quelqu'un se corrige aussitôt, une idée neuve va dans un ticket.

Ces cinq points se contredisaient d'une page à l'autre ; Léandre les a rangés le 22/12/2026 (« Oui range les cinq points »).

## L'architecture s'impose, elle ne se raconte pas

**`docs/ARCHITECTURE.md` fait foi** : le corps tout en Rust et ses portes, les garde-fous dans la structure, compiler
peu. **Les os** (l'engagement, un seul chemin), **puis les muscles** (les routes, une par geste, bien faites), **puis la
graisse** (taux, imports, fonctions avancées) : un lot de graisse attend que les os et les muscles qu'il traverse
soient droits.

- **Un garde-fou se met dans la structure, jamais dans une consigne ni dans le code** : le type d'abord (un champ
  obligatoire n'est pas `Option`) et le compilateur, puis la visibilité, les `Cargo.toml` et quelques tests de structure
  courts (`docs/ARCHITECTURE.md`, « Les garde-fous sont dans la structure ») ; jamais un verrou qui lit le texte du code.
  L'orchestrateur relit le diff de chaque lot ; un repli, quelle que soit sa forme, se corrige ; un verrou n'a aucune
  liste d'exceptions. Un repli de métier se range : la valeur vient d'un texte (dans la donnée, avec sa `source`) ;
  seule la compagnie la connaît (une case de sa fiche, et le calcul refuse en la nommant) ; technique (l'erreur remonte).

- **Le code dit ce qui est** : un commentaire donne le *pourquoi* (le texte déposé), jamais l'historique ; celui
  qu'on croise s'efface.
- **Les mots** : l'**engagement** est au centre et porte ses calculs ; le **contrat** est ce qu'il fait signer ; la
  **paie** part avec le bulletin et ne nomme jamais l'engagement. Tout document se fabrique depuis l'engagement validé,
  sans recalcul. **Une notion, un type** : chaque notion a son seul type, que dit
  `docs/GLOSSAIRE.md` ; un type neuf entre au glossaire dans le lot qui le crée, et la relecture à l'arrivée y cherche le doublon.
- **Le métier appartient à l'engagement, pas au salarié** (Léandre, 01/12/2026 : « Un salarié, il a plusieurs
  engagements avec plusieurs métiers. Des fois cadre, des fois pas cadre », « on peut être chef des techniciens un jour
  et technicien normal l'autre »). Le métier d'une fiche de salarié ne fait que proposer ; une ligne de l'onglet
  « Métiers » ne sert qu'aux cartes qu'on remplit ensuite. Seul changer l'engagement change l'engagement : rien hors de
  lui (sa fiche, la liste des métiers) ne réécrit le métier, cadre compris, d'un engagement déjà fait.
- **Un seul chemin pour chaque chose** ; un second se ferme dans le commit qui ouvre le premier. **Une carte écrit
  l'engagement de son salarié, et lui seul** ; le mois n'est jamais une unité d'écriture. L'engagement ne lit pas le journal ; le moteur le lit une fois par geste (`envois::journal::lu`) ;
  le numéro du contrat est la clé de ce qui est parti.
- **Chaque forme est déclarée une fois, en Rust** : une donnée lue ou rendue (fichier, barème, charge et réponse d'une
  route) est une structure (`serde`, `deny_unknown_fields`), lue par une seule fonction stricte ; aucune lecture par clé
  texte, aucune clé inconnue n'entre, aucune exception. On ne lit que des clés connues ; seule une réponse de Google, ou du
  fournisseur de l'assistant (`envois::assistant`), peut porter en plus des clés qu'on ignore à la porte : sa forme se déclare elle-même réponse d'un tiers
  (`socle::forme::ReponseDUnTiers`) et ne se lit que par `socle::forme::lire_reponse_tiers`, stricte sur les clés
  qu'elle déclare (`docs/ARCHITECTURE.md`, « Le corps et ses portes »). Nos formes et les retours de la norme
  (net-entreprises, Urssaf) restent stricts. Les notes d'un fichier sont `source`, `note` et `quoi`.
- **Un champ facultatif ne s'écrit que s'il est rempli** : absent ou `null`, il est vide (`None`), et vide n'est pas
  zéro ; on n'invente rien pour lui. Une case qui n'a pas de sens pour ce qu'on saisit n'existe pas. Un repli, c'est une
  absence qui devient une valeur (0, CDDU, « 12 mois ») : c'est cela qui est interdit.
- **Une case à cocher n'a que deux états : cochée, c'est oui ; pas cochée, c'est non** (Léandre, 05/12/2026 : « une
  case qu'on voit, c'est pas une absence », « ça vaut pour des valeurs, ça vaut pas pour un oui-non »). Le vide ne vaut
  que pour une valeur (un montant, une date, un nom) : un oui-non non coché ne manque jamais à un calcul.
- **Vide et illisible sont deux choses, et c'est la porte qui les distingue** (Léandre, 21/11/2026 : « dans le typage
  y a déjà la différence entre illisible et null », « si c'est illisible on demande de renommer »). Le type de chaque
  case lit sa valeur : absente ou `null`, la case est vide ; écrite mais refusée par son type, elle est illisible.
  Une valeur illisible dans le fichier d'une compagnie ne ferme pas la compagnie et ne se prend jamais pour vide :
  le logiciel la montre et demande de la saisir de nouveau (ou de dire qu'elle est vide). Jusqu'au 22/12/2026, rien ne
  se calculait pour cette compagnie d'ici la réponse ; depuis, seul attend ce qui lit la case (Léandre, 22/12/2026 :
  « change la case illisible », « s'il y a un truc illisible, il faut pouvoir le modifier, le récupérer », « ça s'arrête
  jamais. Le logiciel, il marche toujours »). Une case vide, elle, ne bloque que le calcul qui en a besoin
  (« je peux pas faire une tarte aux pommes si j'ai pas de pommes, mais je peux faire un gâteau au chocolat »).
- **C'est au logiciel de mettre en forme, pas à la personne** (Léandre, 17/12/2026, devant le « 90.39G » que le site
  de l'Insee affiche, refusé pour son point : « c'est pas à l'user à mettre la bonne mise en forme c'est au logiciel de
  transformer si possible »). Ce qu'on tape ou colle tel qu'un organisme l'affiche (le point d'un code APE, les blancs
  d'un code postal, une lettre dans la casse de la norme) se range dans la forme de son type avant d'être lu
  (`FormeDeCase::RANGER`) ; ne se refuse que ce qu'aucune mise en forme ne rend juste sans rien deviner.
- **Un geste, une route, qui obéit** : ni état, ni bouton, ni refus de plus pour une règle (le droit vit dans le calcul) ;
  un refus dit quoi corriger et n'écrit rien ; la route rend ce que la page lit, **phrases comprises** (la relecture du
  diff à l'arrivée le tient). **Enregistrer sans rien changer n'est jamais une faute** (Léandre : « on peut appuyer sur
  enregistrer comme on veut ») : rien ne change, rien ne se refuse.
- **Le logiciel est doux** (Léandre, 18/11/2026 : « l'idée, c'est une logique douce du logiciel ») : regarder n'est
  jamais refusé. Une route qui lit (l'état de la compagnie, un mois, une fiche) répond toujours, avec ce qu'elle sait ;
  ce qui manque se demande, sur la chose à qui il manque, et ne ferme rien d'autre. Seul refuse le calcul ou l'acte qui
  a besoin de la valeur, pour lui seul : la case d'un salarié ne ferme pas le mois des autres, l'effectif qui manque ne
  vide pas la page. Une route de lecture qui refuse en bloc est un bug bloquant, à corriger avant tout le reste.
  **Jamais une chose ne bloque tout** (Léandre, 22/12/2026 : « j'aimerais a partir de maintenant que Jamais une chose
  bloque tout », devant une convention collective vidée qui fermait l'état du mois, l'échéancier, les rappels et les DPAE
  pour une seule carte) : dans une liste, chaque chose se lit pour elle-même ; celle qui refuse reste dans la liste, avec
  son refus, et les autres suivent leur cours. Ce qu'un organisme veut entier (la DSN d'un mois) attend, lui, ce qui lui
  manque.
  **Ce qui est abîmé se refait** (Léandre, 22/12/2026 : « on fait une mise à jour, et il y a une des payes qui est plus
  lisible. On peut toujours la refaire », « dans mon idée, ça s'arrête jamais. Le logiciel, il marche toujours ») : une
  carte dont une case ne se lit plus garde le reste et se complète par « Modifier l'engagement » (`ARefaire`) ; une paie
  écrite dont un morceau ne se lit plus garde tout le reste, et ce morceau se recalcule de sa carte à l'ouverture
  (`etats::refaire_les_pages`). Aux mêmes chiffres, ni la version ni le numéro du bulletin ne bougent.
  **Un effectif inconnu compte sous le seuil** (Léandre, 20/12/2026 : « Je voulais que l'on suppose de base moins de
  11 », « Pour justement éviter de bloquer ») : un seuil n'est franchi qu'après cinq années connues, toutes au moins au
  seuil (`EffectifsParAnnee::atteint`) ; rien ne refuse faute d'effectif, il se demande sans bloquer.
- **Reconstruire, c'est renommer et rebrancher** : vérifier une fois à la main sur une fictive, puis supprimer l'ancien
  et ses tests dans le même geste ; un lot finit avec moins de lignes et de tests (sauf une forme qu'on déclare). Rien
  sans l'aval de Léandre ; une pause demandée est une pause.

## On ne calcule que ce qu'on montre

Léandre, 06/12/2026 : « chaque case qui est affichée à l'écran, elle est liée à un calcul. Et c'est uniquement ce dont
dépend ce calcul qui doit être calculé. C'est tout. Rien de plus. » ; « si tu décides de tourner une affiche qui est sur
le mur, tu tournes que l'affiche. T'as pas besoin de recalculer tout le mur » ; « on est en Rust. Chaque calcul, il
dépend de variables. Et ces variables, elles sont typées ». La forme et ses garde-fous : `docs/ARCHITECTURE.md`, « On ne
calcule que ce qu'on montre ».

- **Le mur est le dossier de la compagnie** : ce qui y est écrit (une **feuille** : une fiche, un engagement, la
  configuration, un barème) se lit à un seul endroit, une fois par geste.
- **Chaque valeur montrée est un calcul qui reçoit ses variables typées, et rien d'autre** ; un calcul n'ouvre aucun
  fichier. Son résultat gardé est une **affiche** (la paie d'un engagement sur un mois, les totaux du mois), juste tant
  qu'aucune de ses variables n'a changé.
- **On ne calcule que ce qui est montré ou utilisé**, quand on en a besoin : un geste touche une affiche, puis celles qui
  en dépendent, et s'arrête là. Ce qui ne se calcule pas se lit : changer le nom d'un salarié ne recalcule rien.
- **Un refus reste sur l'affiche qui en a besoin** ; le mois rassemble et ne refuse jamais en bloc.
- **La même réponse et le même coût**, que la main soit la page ou la ligne de commande.
- **On ne charge que ce qu'on ouvre** (Léandre, 12/12/2026 : « la plupart du temps, les gens, ils vont faire un cachet
  pour un marionnettiste. On sait déjà qu'il est marionnettiste […] ça sert à rien de tout charger », « on n'a pas
  besoin d'avoir tous les pays de naissance, tous les codes postaux », « quand on sélectionne une rubrique, on dessine
  la rubrique », « est-ce qu'on est obligé d'avoir 200 000 caractères juste pour faire une page ? » ; 14/12/2026 : « l'user
  et le LLM ont besoin de peu pour avoir un aperçu, ça c'est l'ouverture, et on rentre dans le détail si besoin »). La réponse d'une
  route qui rend un écran ne porte que ce qui y est visible. Une liste fermée y est sa valeur et son libellé, et le nom
  de la liste : ses choix se lisent quand on l'ouvre ou qu'on y tape, et seulement alors. Une rubrique y est son code et
  son libellé : ses cases arrivent quand une ligne la prend, son aide quand on ouvre la bulle. Un onglet qu'on n'a pas
  ouvert ne se charge pas. L'agent qui regarde l'écran le lit comme la personne le voit : une liste fermée, sa valeur ;
  ouverte, ses choix. « Au cas où » n'est jamais une raison de charger, ni de calculer.

**Deux circuits : le brouillon est un piano, le validé est un livre écrit** (Léandre, 07/12/2026 : « le brouillon,
c'est un livre ouvert, mais un livre un peu particulier. Quand on écrit des trucs dedans, il y a d'autres choses qui se
bougent », « Comme un piano, on appuie sur la touche et ça fait la note, direct », « Une paye validée, c'est écrit dans
un livre. Si on décide de la modifier, on réouvre le livre », « Il y en a un qui peut se permettre d'être long »). La
carte en saisie fait le même calcul que la paie validée, et montre le vrai net ; elle n'a pas le même besoin de
complétude : elle est petite, complète en elle-même, et chaque touche fait sa note tout de suite, sans ralentir
l'écran. La paie validée est complète et précise ; c'est d'elle seule que se fabriquent les documents officiels
(bulletin, DSN, contrat), et ce circuit peut être long, en arrière-plan après la validation. Le plafond d'un repas en
est la mesure : taper 20 € dit tout de suite s'ils dépassent le plafond, sans connaître le nom du salarié.

**Chaque rubrique est une petite mécanique, dans un cadre ouvert** (Léandre, 07/12/2026 : « toutes les rubriques, elles
doivent avoir une horlogerie interne. Hyper efficace. Qui se base sur le moins de trucs possible », « ce qui est
important, c'est de ne pas fermer le cadre, c'est plutôt de laisser ouvert », « Si la petite mécanique pète, il n'y a
que cette petite mécanique à changer »). Une mécanique dit de quoi elle a besoin, le moins possible, et rend ce qu'elle
calcule ; le cadre ne fait que la faire tourner quand une de ses entrées change, puis ce qui dépend d'elle. Une
mécanique se remplace sans toucher au reste ; celle qui refuse ne ferme que sa ligne. Le millier de lignes n'est là que
s'il est nécessaire (« On ne fait que ce dont on a besoin ») : une DSN de l'année prend toutes les paies validées si elle
en a besoin, une touche du piano ne prend que ses entrées.

**Trois penchants ont fait de l'ancienne structure un empilement de rustines ; chacun est une faute** : juger un
changement à son gain immédiat ou au nombre de lots plutôt qu'à ce qu'il rend juste ; prendre ce qui existe pour une
contrainte et ajouter à côté au lieu de remplacer ; poser une rustine (un cache de plus, une relecture « pour être
sûr », un recalcul large « par prudence », le `Contexte` entier passé pour ne pas ajouter une variable). Chaque geste a
un budget de calculs (`docs/ARCHITECTURE.md`) qu'un test tient : un lot peut en faire passer au vert, jamais au rouge.

**Une marche après l'autre** (Léandre, 07/12/2026 : « C'est une action après une autre […] une marche d'escalier
après l'autre marche d'escalier. Sinon […] on s'étale dans les escaliers », « il faut différencier […] une chose qui
est écrite à l'intérieur du logiciel et […] une chose qui fait que lire, faire de l'affichage »). Ce qui écrit dans la
compagnie (un geste, le retour d'un organisme qu'on range, le calcul de ce qu'un geste touche) est une marche : une
seule à la fois, faite jusqu'au bout, la suivante attend son tour et n'est jamais refusée. Le calcul fait partie de la
marche qui le rend nécessaire. Lire et montrer n'écrit rien et ne calcule rien : plusieurs lectures vont ensemble, et
attendent seulement qu'une marche finisse. Envoyer une demande à un organisme ou aller chercher sa réponse ne fait que
lire ; ranger cette réponse est une marche. Aucun code ne prévoit deux marches en même temps.

**L'orchestrateur vérifie tout, à l'arrivée de chaque lot** (Léandre : « ton rôle, c'est de vérifier tout ça ») : les
tests des crates touchées ; toutes les fictives rejouées avec l'étalon (le moteur d'avant le chantier, gardé hors du
code) et avec le code neuf, comparées paie par paie au centime et DSN octet par octet, un écart arrête tout ; les
compteurs et les budgets ; les lignes avant et après ; une compagnie à l'ancienne qui s'ouvre si une forme écrite
change ; sa relecture, puis celle d'un agent neuf qui y cherche les trois penchants. Il montre à Léandre les chiffres du
lot et attend son « oui » avant le suivant.

## Un seul logiciel, qui que soit la main

**Pourquoi, d'abord : le logiciel a deux écrans** (Léandre, 23/11/2026 : « on fait un logiciel pour deux écrans
différents »). Une personne clique dans la page ; un LLM lit la réponse des routes en ligne de commande. Ce sont deux
façons de voir le même logiciel, et aucune des deux n'est la vraie. Ce que la page décide toute seule (cacher un
bouton, proposer une liste, dire comment remplir une case), le LLM ne le sait pas : il tente ce que l'écran interdit,
ou rate ce que l'écran propose, et il y a deux logiciels à tenir. Donc **tout ce qui se décide se dit dans la route**,
et chaque écran ne fait que le montrer. Trois questions jugent un écran, et rien d'autre :

1. Qui lit la réponse de la route voit-il **les mêmes cases, les mêmes choix, les mêmes phrases** que la personne ?
2. Y voit-il **les gestes qu'il a le droit de faire ici** (le bouton, son libellé, sa route, sa charge), ou est-ce la
   page qui les écrit et les cache ?
3. La page **décide-t-elle** encore quelque chose (une condition, une valeur, un texte) ?

Passer un écran, c'est rendre les trois réponses bonnes : c'est un travail sur la route, pas sur le dessin. Les types
ont raison, la page les suit (« La consigne, c'est que la page respecte les chemins des types »). Ce qui n'est que le
confort de la main (le curseur, un calendrier où l'on coche) reste dans la page : il ne décide rien. On ne demande
jamais à Léandre s'il faut passer un écran ; on ne lui remonte que ce que la personne y perdrait.

**Le logiciel, c'est le moteur et ses routes.** Cliquer dans la page ou appeler `moteur route` en ligne de commande,
c'est le même geste : la même route, la même réponse, les mêmes phrases, les mêmes refus. **Il n'y a ni « côté écran »,
ni « côté LLM »**, et on ne les distingue jamais, que ce soit dans un ticket, une consigne, un plan ou un commit : une
chose est faite quand la route la fait. La page ne parle au moteur que par `/api/<route>`, qui sert la même chose ; le
pont de la fenêtre ne fait que ses listes `NOMS_ACCUEIL` et `NOMS_LOGICIEL` (`moteur/src/interface/mod.rs`).

**La charte est la maquette** (Léandre, 13/12/2026 : « On a déjà une maquette pour tout, pour les tableaux, pour les
boutons, pour tout », « C'est à ça que ça sert, notre charte »). La charte de la fenêtre a été validée pièce par pièce
(`logiciel/interface/interface.css`, en tête : ses valeurs ; une règle par pièce : la boîte, le tableau, la case, la
coche, la liste, le bouton, le titre) ; le garde « chaque route se clique » (`atelier/outils/garde/cliquable.js`) tient
que tout ce qui se voit la suit, une pièce un dessin, et qu'aucun texte n'est coupé. Un écran, une boîte, une case qui
s'assemblent avec ces pièces se font sans maquette et sans rien demander. Seule une pièce que la charte n'a pas se
montre d'abord à Léandre, et y entre avec son oui. Une consigne ne demande pas de maquette : elle nomme les pièces de
la charte qu'elle emploie. Une case
pour un cas rare n'est pas sur la carte : au plus sous « Avancé », et seulement là où elle sert. **Toutes les
rubriques restent accessibles sur toutes les cartes** (Léandre, 02/12/2026 : « Toutes les rubriques accessibles, ça doit
être la règle. Juste pas dans celle avant la barre ») : la liste d'une ligne a une seule barre ; au-dessus, rien que
celles qui sont citées pour le salarié (« on garantit que ce qui y est est ce qui est cité ») : par la convention, celles
de son métier, puis de sa catégorie, puis de tout le personnel, ou par la loi sur une carte au mois, la rubrique d'une
ligne neuve en tête quand elle en est ; rien de cité, pas de barre ; en dessous, toutes les autres, celles que les paies
de la compagnie emploient d'abord, de la plus employée à la moins employée, puis les autres, par ordre alphabétique ; on
ne retire jamais une rubrique d'une liste.

**L'écran sert le logiciel, et reste le plus simple possible** (Léandre, 20/11/2026 : « il y a un logiciel et après,
il y a un écran qui sert le logiciel. Mais il doit être le plus simple possible »). Un lot d'écran (une mise en page,
un calendrier, une case) ne crée pas de route et ne change pas ce qu'une route lit ou refuse : ce que le moteur
vérifiait déjà, l'écran ne le lui redemande pas par un autre chemin. Si l'écran a besoin que le moteur dise quelque
chose de plus, cela se présente à Léandre avant, en une ligne.

**Le nom d'une case ne s'écrit qu'une fois** (Léandre, 02/12/2026 : « il y a marqué 2 fois heure […] il n'y a besoin
que sur la colonne », « ça évite que ça soit trop large ») : une case sous une colonne n'est suivie d'aucun mot qui
redit son titre (« heures de travail », « cachet », « oui ») ; la route ne le rend pas.

**Ce sont les routes qui font la mise en page** (Léandre, 21/11/2026 : « c'est les routes qui doivent faire la mise
en page », « regarde ce qu'on a fait pour la carte engagement »). La carte d'un engagement en est le modèle : un seul
dessinateur (`js/avance.js`), et la route dit les cases ouvertes, la forme, le libellé, les choix, ce qui est
pré-rempli et la place de chacune. Une case qui se choisit déclare ses choix dans la route ; une valeur que le moteur
propose arrive par la route (`propose`), et « Enregistrer » la valide. La fiche d'un spectacle
est le modèle des fiches : la route `fiche` la rend telle qu'on la saisit, et le même dessin d'une case (`caseDeRoute`,
`js/avance.js`) sert à la carte et à la fiche. Les trois fiches (Employeur, Salarié,
Spectacle) sont rendues par la route `fiche` et dessinées par ce même dessinateur : rien ne s'y ajoute qui décide
dans la page. **Tout le logiciel suit, écran par écran** (Léandre, 21/11/2026 : « la même chose qu'on a fait pour la
carte, il faut la faire pour tout le logiciel », « la page, il faut juste faire un petit peu de mise en forme »).
**Avant de toucher à un écran, on relève tout ce qu'il a** (« regarder tout ce qu'avait la page pour voir qu'on ne
perd rien ») : chaque case, bouton, phrase, condition d'affichage et geste, avec la ligne du JS qui le fait et ce que
la route en dit déjà. Ce que le passage ferait perdre ne se retire ni ne se garde d'office : c'est une question à
Léandre, une par chose (« on la garde ou pas, et si oui, comment »).

**Les routes priment, la page ne fait que montrer** (Léandre, 23/11/2026 : « c'est les routes qui priment partout »,
« la page, elle ne fait que montrer ce qu'on a décidé avec les routes », « le LLM, il a besoin de voir la même chose
que l'humain », « j'ai pas à faire deux mises en page »). Il n'y a qu'une mise en page, celle que les routes rendent :
qui lit la réponse d'une route en ligne de commande voit ce que la personne voit à l'écran, les mêmes cases, les mêmes
choix, les mêmes phrases, et ce qui se regarde (un aperçu, un exemple) est un fichier que la route nomme. Passer un
écran se fait donc dans ce sens, et jamais dans l'autre : **on enlève la page faite main**, le dessinateur montre ce
que les routes rendent, **on regarde ce qu'on a perdu**, et pour chaque chose perdue Léandre décide si elle entre dans
la route (alors tout le monde la voit) ou si l'on s'en passe. On ne recopie jamais d'office une page dans une route :
ce serait faire primer la page. Une chose qui manque à l'écran est un manque de la route. **Il n'y a plus d'écran fait
main** (14/12/2026) : le type `Ecran` n'a pas de sorte pour lui, et le compilateur refuse qu'on en rouvre une. **Tout
écran s'assemble avec les pièces de la charte** (ci-dessous, « La charte est la maquette ») : une pièce qui n'y est pas
se montre d'abord à Léandre.

**Les pages de puppetpaie.fr ne sont pas le logiciel** (Léandre, 27/11/2026 : « si on l'utilise en ligne de commande,
le moteur, après on peut lui mettre quelle forme on veut », « les calculs, ça doit être les mêmes, il ne doit y avoir
aucun calcul dans la page. Mais sinon, tout le reste, on le sort comme on veut », « il y a juste dans le logiciel que
je veux pas »). Une page publique du site qui appelle le moteur (`atelier/site/droits/`) prend ses calculs aux routes,
sans en refaire aucun ; sa mise en page, ses phrases et ce qu'elle montre sont les siens. Le logiciel
(`logiciel/interface/`, l'accueil) reste sous la règle ci-dessus.

**Les droits d'un intermittent se comptent sur la page publique** (Léandre, 01/12/2026 : « c'est très rare que des
intermittents aient qu'un seul employeur », « on peut un peu laisser tomber cette partie-là du logiciel et se
concentrer sur la page droits qui est sur le site »). Une compagnie ne voit que les heures qu'elle a payées : ce que le
logiciel dit des droits d'un salarié (la route `droits`, la colonne « Droits » du bulletin) reste tel
qu'il est et ne se développe plus ; le travail sur les droits va à la page publique (`atelier/site/droits/`, la route
`droits-des-pieces`). **Ses améliorations attendent** (Léandre, 12/12/2026) : elles portent `en-attente` ; ses
incidents se corrigent comme les autres.

**C'est le type qui décide de l'affichage** (Léandre, 23/11/2026 : « il y a un typage, et le typage, il est affiché
d'une certaine façon », « si le typage, c'est une liste fermée, c'est pas qu'on écrit dans les consignes comment
écrire », « les choix qu'on a, c'est vraiment une liste déroulante », pour le LLM « ça doit être le même principe »).
Chaque case d'une route, celles de sa charge comme celles qu'elle rend, porte la forme de son type, et chaque forme
n'a qu'un dessin : une liste fermée (un type à choix) se déclare `choix`, avec ses codes et leurs libellés, se dessine
en liste déroulante, et se lit telle quelle en ligne de commande ; jamais en texte libre dont une phrase dirait les
valeurs admises. Ni une consigne, ni une phrase, ni la page ne dit comment une case se saisit : son type le dit.

**Quitter sans enregistrer se demande, partout** (Léandre, 23/11/2026 : « ça doit être une règle générale »). Dès
qu'une case d'un écran porte une saisie qui n'est pas enregistrée, quitter cet écran ouvre la même boîte
(`demanderSiEnregistrer` : enregistrer, jeter, ou rester) ; rien si l'on n'a rien changé, ou si l'on est revenu à ce
qui était. C'est le dessinateur qui le tient, depuis les cases qu'il a dessinées et leur valeur à l'ouverture : un
écran ne l'écrit pas pour lui-même, et un écran qui passe au dessinateur l'a sans rien faire.

**Chaque route porte sa fiche dans son code**, brève, d'où `moteur routes` tire le catalogue. **Rien du métier ne
s'écrit à côté** : un manque, où qu'on le voie, est un manque de la route. Rien ne se débranche : chaque route du
catalogue joue l'exemple de sa fiche par `moteur route` (`moteur/tests/fichiers/structure.rs`), la relecture du diff à
l'arrivée tient la page, et c'est prouvé en jouant (tout cliquer ; une compagnie créée depuis zéro).

**Le moteur rend, la page lit la réponse** et n'a que ses règles d'affichage. **Où chaque route
se voit, c'est sa fiche qui le dit** (`Fiche::ecran`, obligatoire, `routes/src/catalogue.rs`) : `Rendu(place)` (la lecture qui rend l'écran de cette place, ce qu'il dit, ses
rangs, ses cases et le geste qui les enregistre : `js/avance.js` le pose depuis sa réponse, `poserLEcranRendu`),
`Boite(place)` (la route qui rend un écran qui s'ouvre en boîte, d'un geste de cette place : le même
dessinateur l'y pose, parce que sa fiche le dit, `ouvrirLEcranEnBoite`), `Geste(place)` (une route de cette place la rend en geste : route,
charge, libellé, cases ; `js/avance.js` en dessine le bouton et la boîte depuis sa fiche), `Piece(place)` (une lecture qui
nourrit une pièce de l'écran de cette place : la page l'appelle par la route et la charge qu'une autre réponse lui
donne, les `pieces` de `mois`, les `routes_des_cartes` de `saisie`), `Lecture` (elle nourrit plusieurs écrans, n'écrit
rien), `SansEcran` (aucun écran ne la montre : la page l'appelle par ses portes, ou d'un geste caché) ; `RenduAvance(place)`, `GesteAvance(place)`, `PieceAvancee(place)` et `LectureAvancee` : les mêmes, hors du chemin
simple. L'avancé se calcule depuis l'écran (`Ecran::avance()`), nulle part ailleurs. Les pages sont
`logiciel/interface/` et `atelier/sources/moteur/src/interface/pages/` (l'accueil). **La page ne nomme qu'une route,
`plan-des-routes`** (Léandre, 14/12/2026 : « léger et solide ») : le catalogue, et les portes de la page (`portes`,
`routes::catalogue::PortesDeLaPage` : les routes qu'elle appelle d'elle-même) ; toute autre lui vient d'une réponse
(une pièce, une route des cartes, un geste, une action). Le garde « chaque route se clique » relève les routes que les
réponses donnent et refuse un appel qu'aucune n'a donné ; seule une route `Rendu` se trouve par sa place.

## La preuve d'un lot

- **Un lot dit ce qu'il touche** : chaque fonction, clé, format changés, et **chaque lecteur** trouvé par `grep`.
- **La preuve joue chaque lecteur** (route ou banc, avant et après), par l'orchestrateur à l'arrivée, notée avec ce
  qu'elle n'a pas joué. **Ce n'est pas un test de plus.**
- **La vérification se fait à l'arrivée de chaque lot**, pas à la fin : relu par l'orchestrateur puis par un agent
  neuf, corrigé, puis compilé et testé une fois (« Une seule vérification, à l'arrivée ») : une passation crue sur parole cache ses replis, et des
  lots compilés ensemble à la fin empilent les rouges. Le lot propre se fusionne sur la branche de séance, et la
  branche se pousse aussitôt, **comme sauvegarde** (le conteneur est éphémère), sans rien recompiler (Léandre, 04/12/2026).
- **Une seule fois, quand Léandre s'apprête à fusionner** : les cibles Windows et navigateur, la suite complète, puis le
  dernier push. Jamais à chaque lot.
- **Aucun programme compilé dans le dépôt, et jamais la finition longue ici** (Léandre, 27/12/2026 : « Mon problème c'est une
  question de temps », « Qu'on arrête de perdre ce temps infini », « Ça éviterait de remplir le dépôt de poubelle aussi ») :
  ce que GitHub et le garde avant commit demandaient au gros programme de l'atelier est un petit programme à part, `textes`.
- **Le glossaire se tient dans le lot** : le relecteur neuf de chaque lot répond aussi à « une notion neuve est-elle
  restée en texte, ou a-t-elle un type absent du glossaire ? » ; une notion neuve entre au glossaire
  (`docs/GLOSSAIRE.md`) dans le lot qui la crée, et un test de structure vérifie que chaque type
  qu'il cite existe.
- Le rejeu des fictives (`cargo test --profile essais -p moteur --test rejeu`) suit, une fois, chaque lot qui touche au calcul ou
  aux déclarations.
- **Aucune attente fixe** : on attend un état ; une lenteur se cherche à la cause. **Une lenteur se juge au geste, pas à
  la durée d'un rejeu** : le rejeu d'une fictive joue une année de gestes par les vraies routes (l'Hôtel de Bourgogne,
  503 routes en 18,6 s au binaire optimisé le 18/11/2026 : 37 ms par geste ; le Fil de Fer, 160 routes en 3 s).

## Une séance, par tickets

- **Un ticket** : le reproduire, corriger dans le public, prouver, le **commenter** (quoi, où, comment le voir) et le
  **fermer** dès que c'est sur la branche : « ce sera réglé dans la nouvelle version ». Ce qu'il demande se fait entier.
- **Un ticket étiqueté `en-attente`** (Léandre, 02/12/2026 : « ça sert à rien qu'ils reviennent dans notre liste ») ne
  revient dans aucune liste de travail, aucun repérage, aucun point de séance : seul Léandre le relève.
- **Un vieux ticket se relit avec les yeux d'aujourd'hui** (Léandre, 01/12/2026 : « de manière générale il faut voir
  les vieux problèmes avec nos yeux actuels ») : avant d'en faire un lot, on regarde ce que le logiciel a déjà (une
  rubrique, une case, une route) ; ce qu'il demandait peut être fait, ou plus simple qu'il ne le dit.
- **Un incident du filet se lit par sa machine** : `version` est le numéro de la dernière publication
  (`logiciel/VERSION`), que porte aussi un binaire compilé des sources du jour : elle ne date pas le code. C'est
  `moteur`, l'empreinte des sources compilées, qui distingue deux moteurs ; `installation`, `chemin` et `compagnie`
  disent d'où il vient (un worktree, une fictive livrée dans `/tmp`, un poste). **Les incidents d'une fictive rejouée dans
  le nuage partent au filet quand il se joint, et c'est voulu** : on voit le problème avant une compagnie (Léandre,
  18/11/2026). Un incident
  fermé qui revient ouvre un ticket neuf.
- **Il n'y a pas d'administrateur central** (Léandre, 12/12/2026 : « si tous les chemins sont hyper rapides avec
  un agent, ça prend 2 secondes de faire toutes les déclarations juste en rentrant dans la compagnie ») : chaque
  compagnie a son mot de passe ; qui en gère plusieurs entre dans chacune, par les mêmes routes. Ce qui rendrait
  ce chemin lent est un manque de la route.
- **Une idée neuve va dans un ticket du privé**, jamais dans un plan ni une consigne ; ce qui bloque quelqu'un se corrige aussitôt.
- **Un retour se trie avant de se corriger** (`journal/methodes/TRIER-LES-RETOURS.md` du privé) : ne se corrige que
  ce qui est reproduit et **que les textes autorisent** ; une question de métier va d'abord à Léandre. **Un retour
  étiqueté `editeur` vient du poste de Léandre** (le filet le marque) : c'est sa demande, on ne la trie pas comme celle
  d'un inconnu, on ne lui redemande pas s'il la veut (Léandre, 24/11/2026 : « tu pourrais savoir que c'est mes retours
  et pas les discuter »). Elle suit pourtant le chemin de tout lot : ses enjeux (ce qui change, ce qui pourrait casser,
  qui est touché) lui sont présentés, et rien ne part sans son « oui » (Léandre : « tu imagines si quelqu'un demande
  casser le logiciel, tu acceptes directement ? »).
- **Une consigne ne donne pas de règle sans texte** : elle pose la question, l'exécutant cherche le texte.
- **Avant toute question à Léandre, les textes** (Léandre, 02/12/2026 : « est-ce que les textes tranchent ? […]
  c'est à toi de savoir. C'est pas à moi de savoir et à moi de décider, t'imagines si je te dis un truc faux ? ») : ce
  qu'un texte déposé ou le calcul du moteur tranche déjà ne se demande pas, cela se cherche et se suit ; ne remonte que
  ce qu'aucun texte ne dit.
- **À Léandre**, une décision se présente entière, avec ses contre-arguments, et s'explique par un exemple ; réponses
  courtes ; un point de passation ne se répète qu'une fois vu.
- **La branche** part de `main`, PR en brouillon, Léandre fusionne. **Sortir la PR du brouillon clôt la séance**
  (Léandre, 05/12/2026 : « à chaque fois que tu fais une PR et que tu la sors du brouillon, c'est-à-dire à chaque fois
  que tu veux publier, il faudrait que le journal de séance s'écrive ») : la suite verte, le journal s'écrit et
  `ETAT.md` se remplace dans le même geste ; fusionner suffit, il n'y a pas de « fin de séance » à attendre. Ce qui se
  fait ensuite part d'une branche neuve et sa PR écrit la suite du journal.

## Les sous-agents : des Opus

- **Opus par défaut**, pour coder comme pour juger ; Sonnet ou Haiku seulement quand une méthode le dit (le tamis de
  `methodes/FONDER-UN-TAUX.md`) ; au plus quatre Opus en même temps.
- **Quand Léandre demande un exécutant**, ce qui suit vaut ; sinon l'orchestrateur code lui-même.
- **Une notion, un type** : le garde-fou est le type et le compilateur, pas un verrou qui lit le texte du code ; une
  consigne dit « ton travail n'est pas de faire passer un verrou ».
- **Aucun sujet nouveau sans l'accord de Léandre** : une idée neuve va dans un ticket, pas dans le lot.
- **L'orchestrateur** regarde chaque worktree toutes les 30 minutes, relit à la fusion les tests modifiés ; un agent qui
  sature (contexte proche de 500 000 jetons, ou une heure sans commit), il redécoupe son lot au lieu de le relayer ;
  jamais de limite de temps dans une consigne, ni de message à un Opus qui a fini.
- **Un agent qui travaille ne se dérange pas** : l'orchestrateur ne lui écrit que si Léandre le demande. Quelques mots
  de Léandre ne sont pas une consigne : l'orchestrateur reformule et fait confirmer avant de transmettre, car l'agent
  prend sa parole pour sûre. Un choix de l'agent qui surprend se comprend en lui demandant sa logique, jamais en la
  supposant.
- **En tête de chaque consigne** : un test de l'ancien parcours qui casse se supprime ; aucune donnée destinée à être
  remplacée ne se convertit ; aucun test de plus de 30 secondes ;
  rien en fond ; aucun acte réel lancé à la main.
- **Les cibles Cargo**, l'orchestrateur les choisit, une par worktree, gardée d'un lot à l'autre (une cible neuve coûte
  une longue compilation) ; **deux chaînes au plus**, deux worktrees gardés où les lots se suivent. Une cible qui change
  de checkout se nettoie d'abord (`cargo clean --profile essais -p <crate>`), sinon elle masque le code présent.
- **Ne se délègue pas** : une décision de conception, un acte qui engage, ce qui toucherait au coffre. Un sous-agent **ne
  réécrit jamais l'historique**.
- **Aucun Python, ni code ni outil** : Rust, Edit/Write, Playwright en Node. Un script ne montre
  jamais une requête d'authentification ni son corps.

## Où sont les choses

**Le code n'est que dans le public** ; le privé a `journal/`, `reference-privee/` et les tickets ; les données de la
compagnie, aucun dépôt (règle 9). `logiciel/` est **exactement ce qu'une compagnie reçoit** et ce que publie la mise à
jour ; `fictives/` est livrée par « Publier », hors Git ; `atelier/sources/` est l'espace Cargo (`docs/ARCHITECTURE.md`,
« Les parties » ; `declarations` prend à `documents`, jamais l'inverse) ; les textes : « Les sources ».
`atelier/site/` **est puppetpaie.fr** (Léandre, 22/11/2026 : « tout ici ») : l'accueil, ses pages, et `fiche/`, la
page où un salarié prépare sa réponse ; ce qui est sur `main` part en ligne au déploiement suivant du serveur
(`atelier/site/LISEZ-MOI.md` dit comment, et ce que la politique de sécurité du site admet).

**On développe dans le nuage, et seulement là** : le poste de Léandre est une installation ordinaire.

**Une case de base change la paie ou une déclaration** (Léandre, 20/11/2026 : « si c'est juste pour informer, ça
doit pas être une case de base »). Une case que ni le calcul, ni le contrat, ni une déclaration ne lit n'est pas sur
la carte : si elle ne sert qu'à renseigner, elle se pose dans l'infobulle, quand on l'ouvre. Avant de mettre une case
sur une carte, on nomme son lecteur dans le moteur. **Et rien ne se retire sans la même preuve** (Léandre : « une
logique qui te permette de ne pas supprimer tout un travail qu'on a fait ») : une case, une clé ou une règle ne quitte
le logiciel que si l'on a montré, fichier et ligne à l'appui, que plus rien ne la lit ; la passation du lot liste
chaque retrait avec cette preuve. On part de la liste entière de ce que le moteur déclare, les cases des lignes de
paie comprises, jamais d'un dessin ni d'un souvenir ; ce qui a un lecteur reste, et l'on ne décide que de sa place.

**Simple pour les simples, compliqué pour ceux qui veulent** (Léandre, 20/11/2026). Ce que presque tout le monde
fait se voit d'emblée et tient en peu de cases ; ce que peu de gens changent reste possible, sous « Avancé », et ne
pèse sur personne d'autre. On ne retire pas une possibilité pour faire simple : on la range.

**On ne coupe pas les cheveux en quatre** (Léandre, 02/12/2026, devant un plafond annuel dépassé seulement si une paie
de novembre se valide après celle de décembre, pour plus de 30 000 € de brut : « C'est absurde », « Je comprends
vraiment pas ce bordel »). Un cas qu'une compagnie ne rencontre pas, ou qu'elle ne rencontre qu'en faisant les choses
dans le désordre, ne vaut ni mécanique, ni ticket, ni lot : avant de l'ouvrir, on le dit à Léandre avec son exemple
chiffré, en une ligne, et on demande s'il existe. **Ce qui n'est pas validé n'existe pas** (« pas de DSN, pas de
paiement ») : aucun calcul ne compte un engagement en saisie.

**Le logiciel est neutre** (Léandre, 22/11/2026 : « on n'est pas du côté des patrons », « il y a une vraie
neutralité du logiciel », « chacun sait exactement combien prend l'État, qu'est-ce qui va aux retraites, qu'est-ce
qui va à la sécu »). Ce qu'il explique à un salarié, il le dit entier, chiffres à l'appui, calculés par le moteur :
ce que la personne gagne, ce qu'elle perd, et ce que la compagnie y gagne ; jamais une phrase arrangée du côté de
l'employeur, ni un commentaire. Une explication se donne par un exemple chiffré avant une grande phrase.

**Quand la loi n'est pas claire, le BOSS** (Léandre, 28/12/2026 : « On s'appuie sur des textes, on ne prend pas une décision
contre des textes qui sont censés clarifier la loi. », « Sauf si après la convention est faite différemment. »). Le BOSS dit
comment l'Urssaf lit la loi, et l'Urssaf ne peut redresser qui le suit (CSS, L. 243-6-2) : on l'applique, on le cite, et on ne
demande rien. La convention l'emporte quand elle dit autre chose. Là où le BOSS laisse la compagnie choisir (« par
tolérance », « il est admis »), le réglage de départ est le sien et une case permet l'autre : « On suit le boss de base et on
peut la cocher » (cotiser aussi sur les frais remboursés, sous la déduction forfaitaire spécifique). Cela remplace « pas de
tolérance, c'est la loi » (24/11/2026). La déduction elle-même reste un choix de la compagnie, que chaque salarié accepte ou
refuse, informé de ce qu'elle change pour ses droits (BOSS, frais professionnels, § 2160, § 2180-2190 et § 2310).

**Un choix laissé dans une case n'est pas une décision de l'éditeur** (Léandre, 28/12/2026 : « Quand on laisse le choix, on
laisse le choix. »). La case porte à côté d'elle le texte qui fonde son réglage de départ ; la page des décisions n'a que ce que
personne ne peut changer dans le logiciel. Un chiffre du logiciel qui ne touche ni une paie ni une déclaration s'y dit aussi,
dans « Les réglages du logiciel » : « Un chiffre, il peut pas apparaître comme ça, il faut qu'il soit assumé. »

**Tout ce qu'on imprime a son cadre, et le document sort toujours** (Léandre, 28/12/2026 : « Il n'y a rien de bloquant. On
bloque rien du tout. Par contre, ça doit se faire sonner une alerte. », « quand on met une image, on lui met un cadre, on
l'empêche de dépasser », « Je préfère que ça soit hyper moche, mais que tout soit dessus. »). La fabrique des PDF met chaque
chose dans un cadre dont elle ne sort pas : le contenu se réduit. Ce qu'elle a dû corriger part au filet, sans rien dire à la
personne, qui a son document. Le contrat tient sur le nombre de pages choisi, une au départ, et le logiciel s'en souvient.

**Quatre couleurs, un sens chacune** (Léandre, 23/12/2026 : « tableau vert tout est fait bleu a faire orange en retard et
rouge erreur ») : vert, c'est fait ; bleu, c'est à faire ; orange, c'est en retard et se fait encore ; rouge, c'est refusé
ou c'est une erreur. Le gris n'est pas un état. Chaque chose a ses dates : la DSN (« on a un mois de fenêtre bleue, après
on est orange, et avant on est gris » ; une fois passée, « elle peut rester verte » ; son bouton « Envoyer » n'est jamais
grisé, trop tôt et trop tard se disent : « Le logiciel ne choisit jamais », 25/12/2026) ;
le contrat (deux jours pour l'envoyer, « après […] on n'est plus dans les temps, mais on doit toujours pouvoir l'envoyer »).

**Ce que les gens lisent** : une phrase à l'écran dit à la personne ce qu'elle a à faire, jamais comment le moteur
calcule (Léandre, 01/12/2026 : « écrire 50 000 trucs qui concernent pas la personne, c'est du calcul, ça nous sert à
nous, ça sert pas à la personne qui utilise le logiciel », « tu es en train de rajouter du bordel pour les gens ») : le
pourquoi d'un calcul reste dans le code et ses sources ; rien ne promet le futur ; un champ n'apparaît que si un fait
l'exige ; le nom le plus court ; la page reste en HTML et JS, sans TypeScript. **On ne coupe jamais un texte : mieux vaut laid que tronqué** ; une phrase trop longue
alerte le développeur et se raccourcit dans le moteur.


**Un avenant seulement quand il est nécessaire** (Léandre, 23/12/2026 : « il faudrait que les avenants, ils partent
vraiment quand ils sont nécessaires », « si on veut ajouter un repas, est-ce qu'il faut vraiment faire un avenant ? »).
Le cachet, le salaire, une date, le métier, la durée du travail, un défraiement promis qu'on baisse : un avenant. Le
minimum de la convention ou la loi, un repas, un hôtel, des kilomètres, des heures en plus : pas d'avenant, le bulletin
le dit. Cela remplace sa règle du 02/12/2026 (« si on recalcule, […] ça doit obligatoirement déclencher un avenant ») :
« cette règle, elle était pourrie », « on peut mettre du détail pour éviter justement ces espèces d'avenants permanents ».

**Un assistant dans le logiciel, sur la clé de la compagnie** (Léandre, 23/12/2026 : « une fenêtre de LLM dans le logiciel »,
  « il faut aussi pouvoir juste rentrer une clé API », « Fais juste l'API alors »). Il est éteint tant qu'on ne l'a pas
  connecté (« Il faut qu'il y ait une coche… une configuration où on puisse choisir le modèle, la clé API »). Il passe par
  les routes, comme la personne, et par elles seules (« Même chemin exactement ») ; un acte réel reste à elle :
  elle clique et tape son mot de passe. Un Minitel dans un rond, en bas à droite, « qu'on puisse déplacer n'importe où sur la page » ; dans la fenêtre du
  logiciel, il ouvre « vraiment une deuxième fenêtre », qui en sort. L'ancien plugin de Claude part avec lui : un agent du
  dehors a `logiciel/AGENTS.md` et `moteur route`, et rien d'autre à installer.

**Le logiciel ne choisit jamais à la place de la personne** (Léandre, 25/12/2026, l'envoi réel de sa DSN refusé par un
garde-fou du code que Léandre n'avait jamais demandé : « le message il peut me prévenir mais pas me bloquer », « ça doit être un
avertissement, pas un blocage, les gens font ce qu'ils veulent », « même pour la DPAE, même pour les paies », « le
logiciel ne doit jamais choisir. Il peut déclarer ses limites mais jamais bloquer l'utilisateur sciemment »,
« l'avertissement est bien, même s'il y en a trop, je veux pas de blocage »). Chaque avertissement s'explique et cite son
texte (« trop tôt, avec la référence dans le texte, trop tard aussi », « Tous les avertissements doivent être sourcés »).
Cela remplace le bouton grisé d'une DSN passée (23/12/2026) et la carte neuve refusée dans un mois importé.

**Un métier dit s'il ouvre à l'intermittence, dans les mots des conventions** (Léandre, 25/12/2026, ticket #1097 : « on
pourrait voir si c'est des métiers ouverts à l'intermittence ou non ? », « on peut pas utiliser les mots de la
convention ? ») : « Intermittent ou permanent », ou « Permanent » (1285, art. XII.2 ; 3090, art. 12.2).

**Une source, un verrou, et l'annuaire de ce qu'aucun texte ne dit** (Léandre, 26/12/2026 : « Chaque calcul, chaque
explication doit sourcer », « Et pour moi, il faut un verrou », « Tout doit être prouvé, vérifié, vérifiable. Et contestable
aussi »). « Il faut un annuaire », « pour pouvoir en discuter, ou laisser le prochain modèle plus performant
donner son avis, ou un juriste ».

**Tout choix passe par Léandre, et le registre n'a que les siens** (Léandre, 27/12/2026 : « Soit c'est dans un texte, c'est
cité, soit ça doit passer par moi. Tout. », « l'éditeur, c'est pas toi », « C'est un texte de responsabilité », « c'est pas un
échappatoire »). Un texte qui manque se demande à Léandre, jamais à internet : « si on les a pas, faut que je les prenne, que je te
les donne et qu'on les mette ». La surveillance du dimanche vient après : « Tous les textes qui nous servent seront cités et
toutes les citations seront vérifiées ».

**Le délai des tickets a sa couleur, et leur numéro ne se montre pas** (Léandre, 27/12/2026 : « si on dépasse la semaine, on
devrait être orange. Bleu, si on est en dessous de 3 jours. Vert, si on est entre 3 et la semaine. Et rouge, si c'est
au-dessus du mois », « je veux pas le numéro du ticket dans l'application »). C'est le seul bleu qui ne dit pas « à faire ».

**Une seule règle pour l'avenant, que le papier attende ou soit signé** (Léandre, 27/12/2026 : « si on demande un avenant, on
demande un avenant. Si on n'en demande pas, on n'en demande pas », « ça va pas qu'il y ait deux mécanismes »). La facture
d'une nuit ou d'un repas n'en demande jamais : elle ne change que le bulletin. **Et jamais un avenant pour rien** (« si un
avenant il partait alors qu'il n'y avait rien qui changeait, c'est un gros problème ») : une seule liste de ce qui change,
que tout lit. Rien à signer dedans, pas d'avenant ; sinon l'avenant dit cette liste. Elle se lit dans les deux versions que la
validation a écrites (« Le mécanisme, il est quand on valide l'engagement. Et c'est tout »).

**« Réenvoyer » est un curseur** (Léandre, 27/12/2026 : « soit c'est déjà envoyé, soit c'est pas envoyé ») : un papier a un
seul fait, son départ, que lisent son étiquette, sa case et le bouton. Imprimé n'est pas envoyé : l'étiquette dit
« imprimé », rien n'est coché d'avance (il est remis), et le bouton dit « Envoyer ».

**Les cases d'une colonne de jours** (Léandre, 27/12/2026 : « on écrit la description à côté de chaque. Et après on met une
case en haut qui fait tout », « ça devrait faire partie de la charte », « juste genre facture conservée […] une limite de
taille dans la colonne et après il y a un petit i ») : chaque jour a sa case, son nom court à côté ; « Tout » en tête ; ce qui
s'explique va dans le « i ». La même pièce partout : la facture (à droite de son montant), Paris, le restaurant, l'étranger,
l'amplitude. « Facture conservée » écrit le taux payé et garde ce qui est tapé.

**L'historique écrit, l'avenant compare** (Léandre, 27/12/2026 : « L'historique, il doit rien comparer du tout. L'historique,
il doit juste écrire les différentes validations et l'état à la validation », « c'est l'avenant qui compare, pas
l'historique »). Un cachet signé à 120 €, validé à 150 €, puis revalidé à 120 € : trois validations à l'historique, et rien à
signer (« il y a le minimum d'avenants possible »). La page Historique les montre toutes sous leur case, « décochée par
défaut », « comme la case test ».

**Le bandeau ne redit pas un envoi parti** (Léandre, 27/12/2026 : « dès qu'ils sont envoyés, il est écrit sur le truc à
droite ») : il dit l'envoi en cours, un échec, un avertissement, et ce qui n'a pas de place à soi.

**Le Drive ne passe jamais devant, la compagnie se prépare avant de se montrer, et le travail se voit** (Léandre,
27/12/2026 : « Le drive pour moi il doit toujours être en arrière-plan. Il doit jamais empêcher autre chose de se faire »,
« un truc en arrière-plan qui peut se mettre sur pause, qui peut reprendre » ; « il devrait préparer toutes les cases qui ont
changé avec la mise à jour […] Quitte à qu'on attende un peu avant d'arriver sur la compagnie » ; « il faudrait qu'il y ait un
petit truc qui montre que ça travaille »). C'est la marque du logiciel, petite, au
milieu de la page éclaircie, dont le rond tourne autour de la barre du P (Léandre : « la page en transparence derrière »,
« qu'on puisse continuer à cliquer », « et plus petit pour moi ») ; aucune phrase ne l'accompagne.

**Le contrat dit un défraiement entier, à côté du brut** (Léandre, 27/12/2026 : « dès le début, j'ai trouvé ça bizarre […] de
mettre tout ensemble. Un défraiement, c'est pas un brut », « il y a des textes officiels qui règlent comment un contrat doit
être écrit »). La loi veut au contrat la rémunération et chacune de ses composantes (C. trav. L. 1242-12, 7°) ; l'annexe du
cirque de la convention 3090 nomme à part la rémunération et la prise en charge des frais (KALIARTI000028157878, 2.1.2).
« 499,31 € de nuitée (7 × 71,33 €) » se lit entier, la facture n'y change rien : la part au-delà de la limite n'entre dans
le brut que sur le bulletin.

**Un chiffre de la loi entre avec son texte, et un test après coup ne sert plus à rien** (Léandre, 27/12/2026 : « tout ce qui
est écrit pour justifier un calcul, ça doit toujours être sourcé », « C'est comme un petit engrenage, tu vois. Tout doit être
basé sur le petit engrenage. Comme ça, si le petit engrenage tourne, on voit tout ce qui a bougé en même temps », « si jamais
il y a une règle qui dit que c'est inférieur ou égal […] c'est une règle, elle doit elle aussi avoir son petit engrenage »,
« On ne retire pas les essais si on n'aime pas régler le problème à la racine »). Le 0,4 % de la contribution apprentissage
était écrit dans le calcul et recopié dans son test, son article en commentaire : le test comparait deux copies. Il se lit
depuis dans sa phrase, « 0,4 % lorsque le quotient […] est inférieur à 1 % », et une règle dont la citation ne dit pas le
chiffre ou le sens ne se lit pas. « Une semaine, c'est 7 jours […] C'est juste une table d'équivalence » : elle ne se source
pas, elle s'écrit une fois. **Une règle qui n'a pas de texte disparaît** (Léandre, 27/12/2026 : « A priori j'aimerais que toutes ces
règles disparaissent car non sourcées ») : elle ne reste que si son texte se trouve, ou s'il la signe.

**Pas de conseils dans le logiciel** (Léandre, 27/12/2026 : « Retire ça du logiciel et l'option pour les faire apparaître ») : « Le
saviez-vous ? » et sa case sont partis. Ce qui en valait la peine se lit dans les questions de puppetpaie.fr (« certains conseils
était bien et il se trouveront dans la FAQ »), chaque réponse avec ses textes.

**Quatre endroits où un texte devient du code, et pas un de plus** (Léandre, 31/12/2026 : « Il n'y a que 4 endroits où on traduit
des textes en code. C'est ces 4 endroits: grammaire, vocabulaire, décision d'éditeur, texte officiel »). Ce qui est trop compliqué
mot par mot se prend par bloc, et cela s'écrit là aussi : « c'est pas à côté, c'est pas dans le code, c'est dans les décisions
d'éditeur. Ou dans la grammaire […] Le moins possible. […] Moins il y en a, plus c'est facile à traiter et à vérifier. » Les blocs
sont une liste du vocabulaire (`blocs`), mot pour mot, rangés par ce que le logiciel en fait ; un bloc qui n'y est pas se refuse,
un bloc qu'aucun texte ne dit aussi. **L'ordre** (Léandre, 31/12/2026 : « finissons bien les calculs. Les taux et tout ça. Les
règles. », puis « Oui, on fait dans cet ordre, vas-y ») : les règles de la loi, les taux et les cotisations, les clauses et les
tarifs des conventions, une pause pour regarder ensemble, puis les grilles de minimums.
