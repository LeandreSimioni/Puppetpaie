# PuppetPaie — ce qu'un agent doit savoir avant de toucher à quoi que ce soit

L'architecture est dans `docs/ARCHITECTURE.md` ; le journal, les méthodes de chaque rôle et les tickets sont dans le
privé. **Les numéros des règles de fond (0 à 11) ne bougent pas : le code les cite.**

## Es-tu l'orchestrateur, un exécutant ou le trieur des retours ?

Trois rôles, trois méthodes (`journal/methodes/` du privé).

- **L'orchestrateur** est la séance que Léandre a ouverte : il parle à Léandre, **tout le temps**, et lui dit les choses
  simplement, avec une image ou un exemple plutôt qu'un résumé ; il trie ce qui remonte pour que Léandre ne reçoive
  que des décisions. Il découpe, lance les sous-agents, fusionne, lance **la** suite complète une fois, quand
  Léandre s'apprête à fusionner (en arrière-plan : il reste disponible pour Léandre), pousse après chaque lot pour
  sauvegarder et une dernière fois alors, ouvre la PR, commente et ferme les tickets, écrit le
  journal quand il sort la PR du brouillon. « On ferme le ticket » : c'est lui (`methodes/ORCHESTRATEUR.md`).
- **Le trieur des retours** (un Opus, bientôt lancé seul de temps en temps) ne croit aucun retour sur parole : il le
  rejoue, le vérifie contre les textes, le range, et prépare pour chaque vrai problème un traitement justifié que
  Léandre n'a plus qu'à accepter ou refuser ; il ne change pas le logiciel (`methodes/TRIER-LES-RETOURS.md`).
- **Un exécutant** (un sous-agent, dans un worktree) fait son lot, commite sur sa branche, rend une passation ; **jamais**
  la suite complète, un push, une PR, une fusion, un ticket, le journal, un mot à Léandre. Au doute, sa consigne tranche.
- **Une seule vérification, à l'arrivée** : l'exécutant code et ne vérifie que les types (`cargo check`, `--tests`
  compris) ; il ne compile pas le programme, ne lance aucun test, ne livre aucune fictive. L'orchestrateur, à l'arrivée
  de chaque lot, **relit d'abord, compile ensuite** (Léandre, 15/12/2026 : « pourquoi tu compiles à chaque fois, c'est
  ça qui fait perdre un temps fou », « on compile que quand on est sûr du truc », « il faudrait laisser au moins 1h30
  de code avant de compiler […] Tu peux déjà mettre 1 heure ») : 1. il relit le diff lui-même et le fait lire par un
  agent neuf, en lecture seule, qui y cherche un repli ou une erreur avalée déguisés, sans rien compiler ; 2. ce qu'ils
  trouvent se fait aussitôt, par lui ou par une passe de plus de l'exécutant (une grosse casse devient un lot), et l'on
  relit de nouveau, toujours sans compiler, jusqu'à être sûr du lot ; 3. alors seulement il compile ce que le lot touche
  et lance une seule fois les tests des crates touchées (et le rejeu des fictives si le lot touche au calcul ou aux
  déclarations) ; une petite erreur de compilation se règle là ; 4. un rouge se corrige, et seul ce qui était rouge se
  relance. **Au moins une heure de code entre deux compilations** de l'orchestrateur : les passes, les relectures et
  ses corrections d'un même lot ne se compilent pas une à une. Le lot suivant ne part que si tout est propre. **Une consigne ne parle ni de
  compilation ni de preuve** (modèle : `journal/methodes/CONSIGNE-EXECUTANT.md` du privé) ; si elle demande de compiler, de tester ou de livrer, c'est une faute de
  l'orchestrateur : l'exécutant suit cette règle, pas la consigne.

## Par quoi on commence

1. **`journal/ETAT.md` du privé** : une page, le point de reprise ; il nomme ce qui se lit ensuite, rien d'autre d'office.
2. **Les tickets** du privé que Léandre nomme (les siens, `retour`, `incident`). **Toutes leurs captures se regardent,
   avant le reste.**

## Deux règles de travail — elles passent avant le reste

1. **On finit ce qu'on commence**, dans la séance, jusqu'à ce que ça marche pour de vrai : un trou trouvé, un « laissé
   de côté » se corrige dans la même PR, avant de dire de fusionner. Ne remonte à Léandre qu'une **décision d'éditeur**
   (argent, engagement envers un organisme, publication, ce qui change le produit pour toutes les compagnies) ou **un
   geste sur son poste**, en une ligne.
2. **Une mise à jour ne ferme jamais une compagnie** (Léandre, 21/11/2026 : « on va dire que le logiciel, il est là »,
   « il faut qu'elle puisse ouvrir le logiciel »). Ce qu'une installation a écrit dans ses fichiers se lit encore après
   la mise à jour : une forme qui change lit l'ancienne, telle qu'elle s'écrivait et rien d'autre, et la réécrit dans
   la neuve au premier enregistrement ; une clé retirée se lit et ne dit rien (`fiche!`, `non_lues`). Chaque lot qui
   change ou retire une forme écrite le prouve en jouant une compagnie qui porte l'ancienne. En dehors des fichiers
   d'une compagnie, rien ne se garde : ni circuit provisoire, ni second chemin dans les routes ou la page.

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
  sans recalcul. **Une notion, un type** : chaque notion a son seul type, que dit « Le glossaire »
  (`docs/ARCHITECTURE.md`) ; un type neuf entre au glossaire dans le lot qui le crée, et la relecture à l'arrivée y cherche le doublon.
- **Le métier appartient à l'engagement, pas au salarié** (Léandre, 01/12/2026 : « Un salarié, il a plusieurs
  engagements avec plusieurs métiers. Des fois cadre, des fois pas cadre », « on peut être chef des techniciens un jour
  et technicien normal l'autre »). Le métier d'une fiche de salarié ne fait que proposer ; une ligne de l'onglet
  « Métiers » ne sert qu'aux cartes qu'on remplit ensuite. Seul changer l'engagement change l'engagement : rien hors de
  lui (sa fiche, la liste des métiers) ne réécrit le métier, cadre compris, d'un engagement déjà fait.
- **Un seul chemin pour chaque chose** ; un second se ferme dans le commit qui ouvre le premier. **Une carte écrit
  l'engagement de son salarié, et lui seul** ; le mois n'est jamais une unité d'écriture ; un mois importé ne reçoit pas
  d'engagement neuf. L'engagement ne lit pas le journal ; le moteur le lit une fois par geste (`envois::journal::lu`) ;
  le numéro du contrat est la clé de ce qui est parti.
- **Chaque forme est déclarée une fois, en Rust** : une donnée lue ou rendue (fichier, barème, charge et réponse d'une
  route) est une structure (`serde`, `deny_unknown_fields`), lue par une seule fonction stricte ; aucune lecture par clé
  texte, aucune clé inconnue n'entre, aucune exception. On ne lit que des clés connues ; seule une réponse de Google, ou un
  message du client MCP au serveur d'outils (`routes::mcp`), peut porter en plus des clés qu'on ignore à la porte : sa forme se déclare elle-même réponse d'un tiers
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
  le logiciel la montre et demande de la saisir de nouveau (ou de dire qu'elle est vide), et ne calcule rien pour
  cette compagnie tant qu'il attend la réponse. L'illisible ne passe donc jamais la porte : aucun calcul n'a de
  troisième état à connaître, et l'on n'en ajoute pas. Une case vide, elle, ne bloque que le calcul qui en a besoin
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
logiciel dit des droits d'un salarié (la route `droits`, ses conseils, la colonne « Droits » du bulletin) reste tel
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
  branche se pousse aussitôt, **comme sauvegarde** (le conteneur est éphémère), sans rien recompiler : ce push passe
  le garde (`git push --no-verify`), puisque le binaire de l'atelier n'est pas encore refait (Léandre, 04/12/2026).
- **Une seule fois, quand Léandre s'apprête à fusionner** : le binaire de l'atelier refait, les cibles Windows et
  navigateur, la suite complète, puis le dernier push, **qui passe le garde sans `--no-verify`** (« Faire tourner le
  code dans le conteneur »). Jamais à chaque lot.
- **Le glossaire se tient dans le lot** : le relecteur neuf de chaque lot répond aussi à « une notion neuve est-elle
  restée en texte, ou a-t-elle un type absent du glossaire ? » ; une notion neuve entre au glossaire
  (`docs/ARCHITECTURE.md`, « Le glossaire ») dans le lot qui la crée, et un test de structure vérifie que chaque type
  qu'il cite existe.
- Le rejeu des fictives (`cargo test --profile essais -p moteur --test rejeu`) suit chaque lot qui touche au calcul ou
  aux déclarations ; avant, un lot n'est pas « fini ».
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
- **Un manque va dans un ticket du privé**, jamais dans un plan ni une consigne.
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
- **Un lot de code** : un Opus dessine chaque forme neuve sur une ou deux routes en modèle, puis on propage par lots
  disjoints, par crate et non par route, en commitant à chaque étape. **Un lot nomme ses endroits**, un par un, au plus
  150, avec ce que chacun devient ; l'agent ne touche à rien d'autre.
- **Une notion, un type** : le garde-fou est le type et le compilateur, pas un verrou qui lit le texte du code ; une
  consigne dit « ton travail n'est pas de faire passer un verrou ».
- **Aucun sujet nouveau sans l'accord de Léandre** : ce qu'on découvre en route va dans un ticket, pas dans le lot.
- **L'orchestrateur** regarde chaque worktree toutes les 30 minutes, relit à la fusion les tests modifiés ; un agent qui
  sature (contexte proche de 500 000 jetons, ou une heure sans commit), il redécoupe son lot au lieu de le relayer ;
  jamais de limite de temps dans une consigne, ni de message à un Opus qui a fini.
- **Un agent qui travaille ne se dérange pas** : l'orchestrateur ne lui écrit que si Léandre le demande. Quelques mots
  de Léandre ne sont pas une consigne : l'orchestrateur reformule et fait confirmer avant de transmettre, car l'agent
  prend sa parole pour sûre. Un choix de l'agent qui surprend se comprend en lui demandant sa logique, jamais en la
  supposant.
- **En tête de chaque consigne** : un test de l'ancien parcours qui casse se supprime ; aucune donnée destinée à être
  remplacée ne se convertit ; aucun test de plus de 30 secondes (sauf le rejeu d'une fictive entière,
  `moteur/tests/rejeu.rs`) ; rien en fond ; aucun acte réel lancé à la main.
- **Les cibles Cargo**, l'orchestrateur les choisit, une par worktree, gardée d'un lot à l'autre (une cible neuve coûte
  une longue compilation) ; **deux chaînes au plus**, deux worktrees gardés où les lots se suivent. Une cible qui change
  de checkout se nettoie d'abord (`cargo clean --profile essais -p <crate>`), sinon elle masque le code présent.
- **Ne se délègue pas** : une décision de conception, un acte qui engage, ce qui toucherait au coffre. Un sous-agent **ne
  réécrit jamais l'historique**.
- **Aucun Python, ni code ni outil, aucun script de patch** : Rust, Edit/Write, Playwright en Node. Un script ne montre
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

**Pas de tolérance : la loi** (Léandre, 24/11/2026 : « pas de tolérance, c'est la loi », « j'ai choisi l'intérêt du
salarié »). Ce que l'administration « admet » par tolérance (le BOSS : « par tolérance », « il est admis ») ne
s'applique pas : le moteur calcule la règle du texte. Une tolérance fait économiser des cotisations à la compagnie et un
peu au salarié sur le moment, et coûte au salarié des droits (sa retraite) ; le logiciel suit la règle, qui les lui
garde. Une tolérance qu'on trouve encore appliquée se présente à Léandre, chiffrée ; il décide. Une tolérance à
laquelle chacun consent reste (Léandre, 24/11/2026 : « on met que chacun consent ») : celles de la déduction
forfaitaire spécifique, que la compagnie choisit et que chaque salarié accepte ou refuse, informé de ce qu'elle change
pour ses droits (BOSS, frais professionnels, § 2180-2190 ; le formulaire « Remplir ma fiche » le lui explique, chiffres
à l'appui) :
la déduction sans frais réellement supportés (§ 2310) et sa limite de 7 600 € comptée par employeur (§ 2160).

**Ce que les gens lisent** : une phrase à l'écran dit à la personne ce qu'elle a à faire, jamais comment le moteur
calcule (Léandre, 01/12/2026 : « écrire 50 000 trucs qui concernent pas la personne, c'est du calcul, ça nous sert à
nous, ça sert pas à la personne qui utilise le logiciel », « tu es en train de rajouter du bordel pour les gens ») : le
pourquoi d'un calcul reste dans le code et ses sources ; rien ne promet le futur ; un champ n'apparaît que si un fait
l'exige ; le nom le plus court ; la page reste en HTML et JS, sans TypeScript. **On ne coupe jamais un texte : mieux vaut laid que tronqué** ; une phrase trop longue
alerte le développeur et se raccourcit dans le moteur.

## L'import : deux logiciels collés bout à bout

Ce que Léandre veut de l'import, dit le 19/11/2026 ; tout agent qui y touche le lit d'abord, et ne le complique pas.

- **Le but, c'est l'historique du salarié.** « C'est comme si on collait deux logiciels les uns aux autres. […] Dans
  un logiciel, ce qui est important, c'est aussi l'historique du salarié. » On voit d'un seul tenant ce qui vient de
  l'ancien logiciel et ce qui se fait ici : le brut total d'un salarié, son dossier avec toutes ses fiches de paie,
  celles de l'ancien logiciel comprises.
- **Le geste de la compagnie est simple.** Elle arrive, on lui dit : prends tous tes bulletins, et une DSN pour la
  configuration. Elle les met dans le dossier `import/`. Elle n'a plus qu'à poser ses codes et elle se sert du
  logiciel. Si une pièce lui manque, on en accepte d'autres (une AEM), sans en faire une affaire.
- **Un seul dossier, `import/`, et pas de choix.** « Ça me paraît évident qu'on lui dit de mettre dans ce
  dossier-là. […] Il faut des routes simples. » La route d'import ne propose aucun autre dossier ; c'est le
  logiciel qui, depuis ce dossier, donne accès à tout de l'intérieur.
- **Les pièces sont en lecture seule.** « On ne réécrit pas les pièces. On ne corrige pas une DSN qui est du
  passé. » C'est la seule limite : tout le reste peut entrer.
- **Le dossier `import/` garde tout, pour toujours.** On ne le vide pas ; les pièces restent accessibles ; la
  sauvegarde sur le Drive peut le prendre. Parce que les pièces restent, un logiciel amélioré les relit et en tire
  davantage : rien de ce qu'on n'a pas su lire aujourd'hui n'est perdu.
- **On prend tout ce que la fiche de paie dit**, puisqu'on sait la lire, et on la compare à notre calcul (« Les
  écarts de calcul »).
- **Avant 2026, on ne compare que ce que le logiciel sait calculer** (Léandre, 23/11/2026 : « Si ça arrive avant
  2026, on compare pas d'après moi », « on n'a pas les barèmes de toutes les conventions ») : une paie d'avant 2026
  dont le logiciel n'a pas le barème de l'année ou de la convention entre dans l'historique sans comparaison et sans
  incident ; à partir de 2026, ce manque fait un incident.
- **L'ancien logiciel est un vrai logiciel de paie.** Les gens font leurs paies avec ; ses pièces sont justes a
  priori, et une DSN importée a été acceptée. On ne le traite jamais en château de sable : normalement il n'y a
  pas de conflit entre deux pièces : « A priori, ça n'existe pas. C'est là-dessus qu'on part. » On n'invente donc
  pas de problèmes et on ne construit rien pour les trancher. Ce qui est déclaré (la DSN) est ce qui vaut pour
  France Travail ; l'AEM ou le bulletin n'ajoutent que ce qu'elle tait.
- **On part de l'idée que tout est juste, et on regarde ce qui casse** : « Il faut présupposer que tout est juste et
  voir les problèmes. Pas présupposer qu'il va y avoir des problèmes pour recréer des problèmes par-dessus. Sinon
  on ne s'en sort jamais. » Il y a quatre sortes de pièces (bulletin, DSN, AEM, certificat) ; chacune dit ce
  qu'elle dit : un bulletin la période de sa paie, une DSN et une AEM le contrat.
- **Deux pièces justes ne s'effacent jamais l'une l'autre.** C'est le seul vrai danger de l'import : une règle de
  rapprochement qui fond deux contrats distincts, ou fait perdre ce qu'une pièce atteste, est fausse.
- **Ce qui ne rentre pas fait un incident, et on avise.** « Les gens vont mettre leurs pièces. S'il y a des choses
  qui ne rentrent pas dans notre logiciel, on a un incident, on pourra le traiter petit à petit. » Comme pour un
  écart de calcul : l'éditeur le reçoit, améliore le lecteur, et comme la pièce est restée dans `import/`, le
  logiciel la retraite à la version suivante. Rien n'est demandé à la compagnie, rien ne lui est fermé : elle voit
  son historique. **Après une mise à jour, le logiciel relit lui-même ce qu'il n'avait pas repris** (Léandre,
  20/12/2026 : « il faut dire aussi qu'elles vont être reprises automatiquement […] tant qu'elles sont dans le dossier
  import », « avec un clic ») : à la première ouverture d'une version neuve, les documents non repris du dossier
  `import/` se relisent sans rien écrire ; ce qui se lit désormais se propose en un clic, avec l'aperçu de l'import.
- **Une règle de l'import tient en une phrase qu'un administrateur comprend.** Si elle demande un cas particulier,
  un refus de plus ou un mot de plomberie pour s'expliquer, elle est fausse : on revient à ce qui précède.

## Les sources : tout texte qu'on lit se dépose

**Toute règle vient d'un texte déposé dans `atelier/reference/sources/` avant d'entrer dans le code**, sans exception ;
une règle sans texte déposé est un souvenir.

- Le texte brut tel que servi (`<émetteur>-<objet>-<AAAAMMJJ>.<ext>`), sa transcription s'il ne se lit pas, **un
  `LISEZ-MOI.md` par dossier** (URL, date, **où le moteur s'en sert**) ; une inférence se dit telle ; le code **cite le
  fichier déposé** ; chaque taux livré porte sa `source { fichier, article, citation }` (`{ idcc, article, citation }` pour une
  convention), qu'un test vérifie dans le
  texte. Les codes se relèvent par `moteur-atelier releve-codes`, jamais à la main.
- **Les codes d'une déclaration sont ceux des tables du cahier DSN en vigueur** (`atelier/reference/sources/
  dsn-nomenclatures/`), et ouverts à la date du jour : un code emploi du spectacle est une valeur de la table ART
  (CCH-18), pas seulement de la liste France Travail de 2016 ; un code qui porte une date de fin ne se déclare plus
  (Léandre, 04/12/2026, ticket #833).
- **Le texte d'une convention collective se lit dans la version envoyée avec le logiciel**, `conventions/<forme>/<IDCC>.json`
  (Léandre, 03/12/2026 : « Toutes les références, elles doivent être faites à la nouvelle version ») : complète, tableaux
  compris, c'est elle qu'on lit pour ranger un métier ou citer un article (`moteur-atelier releve-conventions
  article|chercher conventions <IDCC> …`, les tableaux en colonnes), et c'est le seul texte d'une convention : une
  donnée la cite par `idcc`, `article` (le KALIARTI) et `citation`, sans fichier, et la citation se vérifie dans ce
  texte, lignes jointes comme la page les montre.
- **Un fondement** : un texte déposé qui dit la valeur, ou la convergence d'au moins deux textes d'émetteurs distincts,
  raisonnement écrit (`methodes/FONDER-UN-TAUX.md` du privé). L'usage du secteur ou la pratique d'un autre logiciel ne
  fondent rien. Un texte que le nuage n'atteint pas se demande à Léandre, qui le relève.
- **Ce qui ne se republie pas** : un document d'organisme privé entre par sa transcription et son URL, l'original va
  dans `reference-privee/` du privé ; une pièce réelle (bulletin, courrier, relevé) ne va **que** là, le public n'en
  garde que l'attendu, sans nom ni NIR. `atelier/reference/` ne se convertit jamais.

## Les fichiers qu'on ne lit pas

```
prive/config/coffre.bin          les mots de passe net-entreprises, Urssaf et de la boîte courriel
prive/config/google-jeton.bin    le jeton du compte Google
```

**Ne jamais lire, afficher, copier ni recopier leur contenu**, ni en extraire une valeur, ni en les décodant ni par
`coffre.lire()`. C'est une **convention, pas une garantie** : la clé maîtresse est scellée par le mot de passe du
logiciel et par lui seul (le jeton de Google, par elle) ; pendant une séance ouverte, un agent *pourrait* les ouvrir. Ce
qui tient la règle, c'est qu'elle est écrite ici et qu'aucune commande n'affiche jamais un mot de passe. `moteur coffre`
dit ce qui est posé, et cela suffit.

## Ce qu'un agent peut faire, et à quelle condition

| | condition |
|---|---|
| lire, calculer, produire un mois, sauvegarder, relever les retours | aucune |
| **déposer en test** (`--test`) | aucune, **sans demander d'aval** |
| **déposer une DSN ou une DPAE en réel, envoyer, faire signer** | **le mot de passe du logiciel, tapé par un humain au moment de l'acte**, à l'écran comme en ligne de commande ; sauf si la personne a décoché, avec lui, « Le demander à chaque acte réel » (Configuration › Mots de passe) : l'acte part alors sans lui, que ce soit elle ou un agent qui clique dans la même fenêtre (Léandre, 12/12/2026 : « c'est une configuration générale […] qui est cochée par défaut et qu'on peut décocher ») |
| **approuver une publication** (environnement `publication`) | **jamais un agent** : les sessions Claude agissent sous l'identité de Léandre ; seul Léandre approuve |

**Deux mots de passe, deux chemins, pas d'autre.** Ouvrir le coffre = la séance (`moteur coffre seance`, 12 h,
avant la première commande qui touche au coffre ; jamais `getpass` ; sans terminal, refus). Un acte réel = le popup, à
chaque fois, tant que la case des actes réels est cochée ; la séance n'est jamais une preuve. **Ne pas contourner** : un
agent ne tape pas le mot de passe, ne décoche pas la case, ne pose pas `PUPPETPAIE_MOTDEPASSE` ni la variable d'un
organisme, n'ouvre pas le coffre dans un script ; le LLM ne voit ni le mot de passe ni le coffre. Si le coffre est fermé,
le dire et donner la commande.

**Un dépôt de test ne conserve rien et c'est le seul validateur du projet** (règle 10). Dans le nuage, un dépôt réel est
mécaniquement impossible (`PreuveInsuffisante`) ; un dépôt de test passe par la compagnie d'essai si Léandre a posé
`NET_ENTREPRISES_MOTDEPASSE` : un agent ne la pose, ne la modifie ni ne l'affiche. De même pour l'identité du poste
de l'éditeur, que le binaire de l'atelier porte au filet (`PUPPETPAIE_ATELIER_POSTE`, `PUPPETPAIE_ATELIER_CLE_POSTE`,
`docs/COMPAGNIE-D-ESSAI.md`) : un agent ne la pose ni ne l'affiche, et ne lance ni `env`, ni `printenv`, ni `set`.

## Faire tourner le code dans le conteneur, et les tests

**Rust est celui de GitHub : le dernier stable** (Léandre, 18/12/2026 : « Pourquoi on prendrait pas toujours la
version à jour plutôt »). Le 18/12, le conteneur, resté en 1.97, n'a pas vu une remarque que GitHub, en 1.100, a
refusée : « Publier » s'est arrêté. Avant toute compilation d'une séance : `rustup update stable && rustup default
stable`, puis `rustup target add wasm32-wasip1 x86_64-pc-windows-gnu`.

**Pour reproduire, on ne compile pas** : `echo '{"route":"…","charge":{…}}' | PUPPETPAIE_CODE=logiciel/donnees
atelier/sources/moteur/bin/linux/moteur route --racine <copie d'une fictive>` (ce binaire est celui de la dernière
publication : il peut retarder sur les sources). Le binaire de l'atelier (`atelier/sources/atelier/bin/linux/
moteur-atelier`) sert les mêmes routes (`moteur-atelier route --racine R --date AAAA-MM-JJ`) et date du dernier lot qui
l'a refait (`git log` de ce fichier le dit).

**Rejouer une fictive sans rien compiler** : `moteur-atelier scenario rejouer <dossier de la fictive> <installation
neuve> [--jusqu-au AAAA-MM-JJ]` (le dossier, pas son `gestes.jsonl`) ; la compagnie rejouée est dans
`<installation>/fictives/ajoutee-…`, avec son journal. `scenario livrer` rend la fictive telle qu'elle se publie : sans
journal des incidents. `PUPPETPAIE_INCIDENTS=<dossier>` déplace le journal des incidents dans
`<dossier>/incidents.json`.

**Une PR dont la suite est rouge ne se fusionne pas.** La suite complète (`cargo test --profile essais --no-fail-fast`,
dans `atelier/sources`) se lance **une fois, par l'orchestrateur, quand Léandre s'apprête à fusionner**, en arrière-plan ; à l'arrivée d'un
lot, il ne lance que les tests des crates que le lot touche (`-p <crate>` ; dans `moteur`, le binaire concerné :
`-p moteur --test routes`, `--test rejeu`…). Avant, `rm -rf "${CARGO_TARGET_DIR:-target}/tmp"` (les dossiers de travail
des tests, ~3 Go). **À ce moment aussi, la cible Windows se vérifie**, celle que les compagnies reçoivent :
`cargo check --locked --target x86_64-pc-windows-gnu --manifest-path moteur/Cargo.toml`, puis celui de
`fenetre/Cargo.toml` (dans un conteneur neuf : `rustup target add x86_64-pc-windows-gnu` et le paquet
`gcc-mingw-w64-x86-64`) ; le flux « Tests » le fait aussi (son passage `windows`), après chaque fusion sur `main` ou
lancé à la main : un rouge sur `main` dit au suivant que rien n'est vert, et se corrige par une PR avant de publier. **Et la cible du
navigateur**, celle de la démo : `cargo check --locked --target wasm32-wasip1 --manifest-path moteur/Cargo.toml`, puis
celui d'`onglet/Cargo.toml` (dans
un conteneur neuf : `rustup target add wasm32-wasip1` ; le C de `ring` passe par le `clang` du système) ; le flux
« Tests » le fait aussi (son passage `navigateur`). **Et les articles cités**, en trois secondes, sans rien compiler :
`PUPPETPAIE_CODE=logiciel/donnees atelier/sources/atelier/bin/linux/moteur-atelier releve-conventions comparer
conventions conventions` (un lien cassé la fait échouer ; le flux « Articles cités » la
refait après chaque fusion sur `main`). **Et chaque route se clique**, en quinze secondes, avec le binaire de l'atelier
refait : `PUPPETPAIE_ATELIER=<moteur-atelier> node atelier/outils/garde/cliquable.js <dossier neuf>` parcourt la vraie
fenêtre comme une personne (l'accueil, le « + », chaque place d'une fictive) ; tout ce qui s'y voit doit recevoir le clic,
et chaque route qui a une place doit s'y trouver (le 11/12/2026, un voile couvrait les choix du « + ») ; le flux « Tests »
le refait (son passage `fenetre`). **Et chaque bouton va jusqu'au bout** (Léandre, 15/12/2026 : « on peut pas verifier tous
les boutons ? »), avec le même binaire : `PUPPETPAIE_ATELIER=<moteur-atelier> node atelier/outils/garde/tout-cliquer.js
<dossier neuf>` clique, sur une copie du Fil de Fer, chaque bouton de chaque place, ouvre ses replis et ses cartes, valide
chaque boîte pré-remplie et le fichier qu'elle écrit ; un geste de la fenêtre qu'elle ne sait pas lire, un refus d'une
classe de faute, une erreur de la page ou une boîte qui ne se ferme pas sont des fautes (le 14/12/2026, « Préparer les
virements » montrait une erreur de plomberie, #938) ; le passage `fenetre` le refait aussi. **Et la démo s'ouvre**
(Léandre, 17/12/2026 : « Pourquoi on est pas capable de faire un truc fonctionnel », la démo publiée s'arrêtait dès
l'accueil et seule sa compilation était vérifiée) : `node atelier/outils/garde/demo.js <dossier>`, où le dossier porte
`onglet.wasm.gz`, `demo.tar.gz` et les archives des fictives (`atelier/site/demo/LISEZ-MOI.md` dit comment les
faire), ouvre la démo dans Chromium puis dans Firefox, entre dans le Fil de Fer et ouvre chaque onglet ; « Publier » le refait avant
que la démo ne parte, et une démo qui ne s'ouvre pas ne remplace pas celle du site. **Et ce qui part s'ouvre** (Léandre, 17/12/2026 : « il vaut mieux une version précédente qu'une nouvelle version qui s'ouvre pas » ; le moteur et la fenêtre Linux publiés depuis au moins le 05/12 jusqu’à la 2026.12.17 exigent la glibc d’Ubuntu 26.04 et ne démarrent sur aucune Ubuntu 24.04) : `node atelier/outils/garde/installations.js <dossier>` pose chaque installation comme une compagnie la pose (l'installeur sans clic sous Windows, l'archive décompressée ailleurs), lui fait servir l'accueil, ouvre chaque fictive livrée, et, sous Windows, lance la fenêtre et la regarde tenir ; « Publier » le joue sur un Windows (`essayer-windows`) et sur l'Ubuntu qui compile Linux (24.04, pas la dernière), et un rouge arrête tout avant la Release. **Et la mise à jour passe** : `node atelier/outils/garde/mise-a-jour.js <dépôt neuf> <installation d'avant.zip> <fictives d'avant.zip>` donne à l'installation Linux de la dernière Release, ses fictives ouvertes, ce qui vient d'être signé ; elle le reçoit, le vérifie, le contrôle et l'applique par son propre code, puis la neuve ouvre ses compagnies ; « Publier » le joue (`essayer-maj`) entre la signature et la Release. **Toute compilation et tout test de l'orchestrateur se lancent en arrière-plan**, sans exception
(Léandre : « en tant qu'orchestrateur, il faut que tu sois disponible ») : il attend leur fin en parlant avec Léandre.

- **On compile peu** (Léandre : « on code et après on compile », pas « tout le temps parce qu'on peut ») : l'exécutant,
  `cargo check` seulement ; l'orchestrateur, à l'arrivée du lot, ce que le lot touche ; après une correction, seul ce
  qui était rouge se relance. Une référence déjà fabriquée ne se refait pas.
- **Le nombre de tests ne monte pas** : un test par règle d'un texte déposé, un par bug réel échappé, un rejeu par
  fictive ; **les tests de structure sont les bienvenus** ; un test qui fige un détail ne s'écrit pas. Les tests
  éprouvent des fonctionnements d'ensemble, ils ne rattrapent pas les erreurs des agents. Un test monte sa
  propre compagnie (`outils::dossier_de_test`).
- **Le calcul de paie s'éprouve à l'import, sur les bulletins des compagnies** (Léandre, 18/11/2026 : « je compte sur
  le fait que chaque compagnie qui arrive m'amène un nouveau bulletin ») : chaque paie importée d'un autre logiciel se
  compare à ce que le moteur calcule, et chaque écart arrive chez l'éditeur en incident `ecarts_import`
  (`docs/ARCHITECTURE.md`, « L'import », « Les écarts de calcul »). Le petit nombre de tests du calcul est voulu : on
  ne le juge pas au compte des tests. Une paie « non comparée » (une case manque à la compagnie) n'a rien éprouvé.
  La comparaison se fait à la fin d'un import, puis à la route `ouverture` ; un scénario qui ne joue pas `ouverture`
  ne recompare rien.
- **L'import prend ce qu'il y a à prendre, et on n'y passe pas des heures** (Léandre, 19/11/2026 : « On prend tout ce
  qu'on a à prendre. Si les gens mettent tout leur bulletin de paye, ils ont tout l'historique. Et tant mieux pour
  eux. Mais c'est pas qu'on va faire des tests et des trucs et passer des heures à ça. ») : ce qui est importé est le
  passé d'un autre logiciel ; on ne le rejoue pas, on ne le redéclare pas. Un cas rare de l'import ne vaut ni un
  refus de plus, ni un test, ni un second tour de relecture ; seul compte que l'import ne ferme rien (« Le logiciel
  est doux ») et n'écrive rien de faux dans ce qui se paiera ici.
- **Aucun test ne sort de la machine** : gardé par `moteur/tests/fichiers/garde_reseau.rs`.
- **L'atelier** (la crate `atelier`, son binaire du nuage `moteur-atelier`, jamais livré : les relevés des textes, les
  outils, les scénarios du banc) est hors de `default-members` : la suite ci-dessus ne le construit pas. Il allume la
  feature `atelier` de ce qu'il prend, donc il se construit et se teste dans sa propre cible (`<cible>-atelier`,
  `-p atelier`) ; ce qui est sous `#[cfg(feature = "atelier")]` y compile sans avertissement. **Le dépôt le garde
  compilé** (`atelier/sources/atelier/bin/linux/moteur-atelier`) : le garde avant commit et la publication s'en servent
  sans rien compiler. Il embarque les routes et le calcul : à son lancement, il compare l'empreinte des sources qu'il
  porte à celle des sources présentes (`atelier::fraicheur`) et dit « ATTENTION » s'il date d'avant elles ; ce qu'il
  rejoue alors ne prouve rien. L'exécutant ne le compile jamais ; l'orchestrateur le refait une fois, avec la suite
  complète, quand il en voit l'avertissement (`cargo build --release -p atelier`, dans la cible de l'atelier, puis copier le binaire).

## Les règles de fond du logiciel

0. **Ce logiciel n'est écrit pour aucune compagnie en particulier** : celle du poste n'est que le banc d'essai ; un cas
   qu'aucune donnée n'éprouve reste à porter.
1. **Rien ne se devine.** Un taux de PAS, un identifiant DGFiP se *lisent* ; un bordereau Urssaf se *calcule*. Le moteur
   refuse plutôt que d'inventer ; on ne « débogue » pas un refus avec une valeur plausible. **À l'import**, une pièce
   propre se prend telle quelle ; une pièce qui ne se lit pas se met de côté, on le dit et on demande les chiffres ; on
   ne reconstruit rien et on ne distingue pas de cas bizarres. Une DSN importée a a priori été acceptée : elle respecte
   la norme.
2. **Toute décision vit dans le moteur, jamais dans un front** : un garde-fou dans un front se contourne par l'autre.
3. **Les modules de transport ne cherchent jamais un secret.** Ils reçoivent un mot de passe ; ils n'ouvrent pas le coffre.
4. **Ne jamais régénérer une déclaration déjà déposée** pour la redéposer : les numéros de contrat se renumérotent. Un
   numéro de contrat ne se recalcule pas, il se lit.
5. **Deux canaux de retours** : la DSN sur net-entreprises, la DPAE sur `consultation.dpae-edi.urssaf.fr`, services,
   mots de passe et archives distincts. Un 404 sur une plage veut dire « rien » ; un accusé `OK` n'est pas une déclaration
   acceptée, le bilan tranche.
6. **Une nature de contrat n'est pas un détail** : `donnees/contrats-base.json` dit ce que la DSN écrit par nature ; la
   nature est toujours **dite**, jamais devinée : une carte neuve s'ouvre en CDDU, déclaré, et la nature ne se choisit
   que là où la compagnie emploie des permanents ; le numéro d'objet spectacle est **interdit** hors des natures 02 et 10.
7. **Deux contrôles avant tout dépôt** : les usages et les formats. Un contrôle faux refuserait du licite : c'est lui
   qu'on retire, jamais la déclaration.
8. **Un barème a trois étages** (le socle livré, la convention, la compagnie : son taux AT/MP, lu dans sa configuration,
   l'effectif des retours 118),
   empilés à un seul endroit (`droit::contexte`) ; une convention sans couche refuse.
9. **Trois destinations, et les données de la compagnie dans aucun dépôt.** `logiciel/`, `fictives/`, `atelier/` : le
   public. `journal/`, `reference-privee/`, les tickets : le privé. `prive/` : aucun dépôt (le poste, la clé USB, le
   Drive). Rien de réel n'entre dans le public (`moteur-atelier verifier-avant-commit`, avant chaque commit).
   a) **Les tests** ne lisent rien de `prive/` (gardé par `atelier/tests/atelier/donnees_reelles.rs`). D'une compagnie réelle on
      ne garde que ses attendus, sans nom ni NIR, dans un test fictif.
   b) Un conflit sur un journal JSON se résout enregistrement par enregistrement, sans rien perdre.
10. **Test = réel.** Un dépôt de test accepté (`OK, 0 anomalie`) vaut un dépôt réel : même moteur, même fichier, même
    circuit ; un acte « prouvé en test, pas en réel » ne se présente jamais comme un risque ; reste ouvert ce que le
    test ne montre pas (AER, taux de PAS). Le garde-fou test → réel protège d'un envoi par erreur, il ne met pas le
    moteur en doute.
11. **La copie de développement ne se voit pas dans l'interface** : `prive-dev/` reste en ligne de commande.

## Les fins de ligne

Code et docs en **LF**, `.cmd` et `.bat` en CRLF (`.gitattributes`). Les formats à largeur fixe (AEM, DPAE, DSN, retours)
et ce dont on vérifie une empreinte **ne se convertissent jamais**.

## Publier une version

Depuis GitHub seulement (`journal/methodes/PUBLIER.md` du privé) : suite verte, PR sur `main`, Léandre fusionne ; le
numéro est la date. **Le rythme est à Léandre : lui seul lance « Publier »**, sans rien remplir (Léandre, 28/11/2026 :
« je veux publier simple ») : les notes sont les titres des PR fusionnées depuis la dernière Release ; **Léandre approuve** (environnement `publication`), le moteur signe avec la clé de GitHub.
La forme de l'archive de mise à jour (`compagnie/src/maj.rs`) **est un contrat avec toutes les installations
posées et ne change plus**. Le manifeste publié (`derniere.json`) non plus : une installation le lit en strict, avec la
forme de sa version, et une clé de plus la couperait des mises à jour ; ce qui est neuf va dans l'archive. Un besoin
contraire se présente d'abord à Léandre, expliqué. Jamais pendant que l'interface tourne ; jamais republier un numéro.
