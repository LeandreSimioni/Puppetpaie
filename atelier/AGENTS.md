# PuppetPaie — ce qu'un agent doit savoir avant de toucher à quoi que ce soit

**Les numéros des règles de fond (0 à 11) ne bougent pas, ni les titres de ce fichier : le code les cite.**

| Tu touches à… | Lis d'abord |
|---|---|
| un calcul, une phrase d'un texte, un français typé, un mot, un lien | `docs/COMPILATEUR.md` |
| le corps, une forme, un type, un calcul | `docs/ARCHITECTURE.md` (les parties concernées ; il fait foi) |
| l'import | `docs/IMPORT.md`, et « L'import » de `docs/ARCHITECTURE.md` |
| une compilation, un test, une fusion, une publication | `docs/TESTER-ET-PUBLIER.md` |
| une règle dont tu cherches l'origine | `docs/DECISIONS.md` (les mots de Léandre) |
| ce qu'aucun texte ne dit mot pour mot | on cherche le texte, on demande à Léandre celui qui manque ; sinon, `reference/decisions-de-l-editeur.md`, le seul endroit de tout ce qui n'a pas de source : un doute, une déduction s'y écrit « En attente de validation », et nulle part ailleurs (ni liste, ni note du code, ni ticket) ; Léandre seul décide |
| le journal, une méthode, un ticket | le dépôt privé (`journal/methodes/`) |

## Es-tu l'orchestrateur, un exécutant ou le trieur des retours ?

- **L'orchestrateur** est la séance que Léandre a ouverte. **Il code lui-même** (Léandre, 12/2026 : « Fais le lot toi »,
  « je ne veux pas que tu délègues ») ; il parle à Léandre simplement, avec un exemple, ne lui remonte que des décisions et
  ne le fait jamais attendre : ce qui est long tourne en arrière-plan. Il pousse, ouvre la PR, ferme les tickets,
  écrit le journal ; Léandre fusionne (`methodes/ORCHESTRATEUR.md`).
- **Le relecteur** est un agent neuf, en lecture seule, qui lit le diff de chaque lot de code avant toute compilation : il y
  cherche un repli ou une erreur avalée, un second chemin (ce que le lot ajoute existait-il déjà ailleurs ?), une notion
  sans type, une phrase fausse. **Son avis se vérifie, il ne s'obéit pas** : l'orchestrateur tranche contre le code, les
  textes et la décision de Léandre.
- **Le trieur des retours** rejoue chaque retour, le vérifie contre les textes et prépare un traitement que Léandre accepte
  ou refuse ; il ne change pas le logiciel (`methodes/TRIER-LES-RETOURS.md`).
- **Un exécutant** (un sous-agent qui code dans un worktree) n'existe que si Léandre le demande. Il commite sur sa branche
  et rend une passation ; il ne vérifie que les types (`cargo check --tests`). Jamais un test, un push, une PR, une fusion,
  un ticket, le journal, ni un mot à Léandre (`methodes/CONSIGNE-EXECUTANT.md`).

## Par quoi on commence

1. **`journal/ETAT.md` du privé** : une page, le point de reprise ; il nomme ce qui se lit ensuite, rien d'autre d'office.
2. **Les tickets** du privé que Léandre nomme (les siens, `retour`, `incident`). **Toutes leurs captures se regardent,
   avant le reste.**

## Deux règles de travail — elles passent avant le reste

1. **On finit ce qu'on commence**, dans la séance, jusqu'à ce que ça marche pour de vrai : ce qui bloque quelqu'un, un
   « laissé de côté » se corrige dans la même PR, avant de dire de fusionner ; une idée neuve va dans un ticket. Ne remonte à Léandre qu'une **décision d'éditeur**
   (argent, engagement envers un organisme, publication, ce qui change le produit pour toutes les compagnies) ou **un
   geste sur son poste**, en une ligne.
2. **Une mise à jour ne ferme jamais une compagnie** (Léandre, 21/11/2026 : « on va dire que le logiciel, il est là »,
   « il faut qu'elle puisse ouvrir le logiciel »). Ce qu'une installation a écrit dans ses fichiers se lit encore après
   la mise à jour : une forme qui change lit l'ancienne, telle qu'elle s'écrivait et rien d'autre, et la réécrit dans
   la neuve au premier enregistrement ; une clé retirée se lit et ne dit rien (`fiche!`, `non_lues`). Chaque lot qui
   change ou retire une forme écrite le prouve en jouant une compagnie qui porte l'ancienne. En dehors des fichiers
   d'une compagnie, rien ne se garde : ni circuit provisoire, ni second chemin dans les routes ou la page.

## L'architecture s'impose, elle ne se raconte pas

**`docs/ARCHITECTURE.md` fait foi.** Les os d'abord (l'engagement, un seul chemin), puis les muscles (les routes, une par
geste), puis la graisse (taux, imports, fonctions avancées).

- **Un garde-fou se met dans la structure** : le type et le compilateur, puis la visibilité, les `Cargo.toml`, quelques
  tests de structure courts ; jamais une consigne, jamais un verrou qui lit le texte du code, jamais une liste d'exceptions.
- **Un repli est une absence qui devient une valeur** (0, CDDU, « 12 mois ») : il est interdit. La valeur vient d'un texte
  (dans la donnée, avec sa `source`), ou de la compagnie (une case, et le calcul refuse en la nommant), ou bien l'erreur
  technique remonte.
- **Une valeur du dehors entre par deux portes, et par elles seules** (Léandre, 27/12/2026 : « Il y a soit des données que
  rentre l'utilisateur, soit des données que rentre le moteur. Et les données que rentre le moteur, elles doivent être
  sourcées pour rentrer à l'intérieur ») : une case que la personne remplit, ou une règle livrée, le **petit engrenage** : la
  valeur, le côté qu'elle retient (« inférieur à 3 % »), la citation et le lien, ensemble (`droit::regles`, `regle!`,
  `socle::valeur_de_texte`), ou son **français typé**, qui porte sa valeur, son texte et son lien. Une règle `regle!` se refuse si sa citation ne dit pas sa valeur ou son sens. Le calcul, le « i » et la
  veille du dimanche partent d'elle. **Aucun chiffre d'un texte ne s'écrit dans le code**, même avec son article en
  commentaire. Une division n'est pas une valeur ; une équivalence (une semaine, sept jours ; un pour cent) s'écrit une
  fois, au socle. Un mois en jours n'en est pas une : c'est un texte qui le dit.
- **LA MÉTHODE D'UN CALCUL, et il n'y en a pas d'autre : une phrase entre, une règle en sort** (Léandre, 01/01/2027 : « on passe d'une
  phrase à du Rust. Direct, il n'y a pas d'autre entrée », « Il n'y a pas de code écrit à la main »). Il y a **trois formats** : le texte de loi, le
  **français typé** (la règle entière : ses conditions, ses exceptions, ses personnes, ses dates, son calcul), et le Rust, qui en est l'équivalent
  exact et que le module `equivalence` écrit seul. **Lire le seul nombre d'une phrase, et écrire la condition ou la formule en Rust, c'est ne pas
  l'avoir lue.** Le Rust ne contient que le mécanisme et les opérations de base, et ne nomme aucun sujet de paie.
- **Brancher une règle et améliorer le compilateur sont deux travaux, jamais en même temps.** Brancher : le texte, son français typé fidèle,
  complet et utilisable (`sources/equivalence/regles/`), le Rust qui en sort, et l'ancienne formule s'en va. **Le français typé est tenu pour vrai**
  (Léandre, 02/01/2027 : « On considère comme vrai le français typé ») : son sens se pèse en l'écrivant, le texte en face ; ensuite, rien ne le
  recontrôle, ni outil ni test, et le compilateur n'a rien à y voir. Améliorer le compilateur : lui apprendre à écrire lui-même le français typé, avec
  les mots au **vocabulaire** et les **liens** logiques (« si », « sauf », « dans la limite de »), chacun une fois. Tout est dans
  **`docs/COMPILATEUR.md`, qui se lit avant de toucher à un calcul, un mot ou une phrase**.
- **Quand on travaille sur le compilateur, on regarde d'abord comment une phrase se lit déjà** (Léandre, 31/12/2026 : « Comment tu fais pour écrire
  quelque chose si tu sais pas déjà comment c'est lu ? »), et cela dans cet ordre : 1. lui faire lire les phrases tel qu'il est ; 2. comparer avec ce
  que chaque phrase veut dire : le mot lu **de travers** d'abord, le mot inconnu ensuite ; 3. corriger, puis n'ajouter que ce qui manque ; 4. faire
  relire, ces phrases et toutes les autres. Aucun mot ni aucun lien ne s'y ajoute avant la première étape.
- **Une notion, un type**, au glossaire (`docs/GLOSSAIRE.md`, une ligne courte) dans le lot qui le crée. **Avant d'écrire un mot, on cherche s'il
  existe** (Léandre, 29/12/2026 : « ne pas recréer des mots de vocabulaire si les mots existent déjà », « un peu comme les synonymes ») : les
  façons dont les textes disent la même chose sont les façons d'un seul mot, d'un seul calcul. **Un seul chemin pour chaque
  chose** ; un second se ferme dans le commit qui ouvre le premier.
- **Chaque forme est déclarée une fois, en Rust** (`serde`, `deny_unknown_fields`) et lue par une seule fonction stricte.
  Seule une réponse de Google, de Microsoft ou du fournisseur de l'assistant peut porter des clés inconnues
  (`socle::forme::ReponseDUnTiers`, `lire_reponse_tiers`) ; nos formes et les retours de la norme restent stricts. Un
  fichier livré ne porte ni note ni raisonnement : ses textes, et rien d'autre.
- **Vide, illisible, non** : une valeur absente ou `null` est vide, et vide n'est pas zéro ; elle ne s'écrit pas et ne
  bloque que le calcul qui en a besoin. Une valeur refusée par son type est illisible : la fiche la montre et demande de
  la saisir de nouveau ou de dire qu'elle est vide ; d'ici là, seuls attendent la paie ou l'écrit qui la lisent
  (`CeQueRegleUneCase`, `Contexte::exiger_lisible`), jamais la compagnie. Une case à
  cocher n'a que deux états : pas cochée, c'est non. Une case n'existe que si
  un fait l'exige.
- **C'est au logiciel de mettre en forme, pas à la personne** : ce qu'on colle tel qu'un organisme l'affiche (« 90.39G »,
  les blancs d'un code postal) se range avant d'être lu (`FormeDeCase::RANGER`) ; ne se refuse que ce qui ne peut se rendre
  juste sans deviner.
- **Les mots** : l'**engagement** est au centre et porte ses calculs ; le **contrat** est ce qu'il fait signer ; la
  **paie** part avec le bulletin et ne nomme jamais l'engagement. Tout document se fabrique depuis l'engagement validé,
  sans recalcul. L'engagement ne lit pas le journal ; le moteur le lit une fois par geste (`envois::journal::lu`) ; le
  numéro du contrat est la clé de ce qui est parti.
- **Une carte écrit l'engagement de son salarié, et lui seul.** Le mois n'est jamais une unité d'écriture ; un mois importé
  prend un engagement neuf, et dit quelle DSN le déclarera. **Le métier appartient à l'engagement, pas au salarié** : on peut être chef technicien
  un jour et technicien le lendemain ; la fiche et l'onglet « Métiers » ne font que proposer, et ne réécrivent jamais un
  engagement déjà fait.
- **Un geste, une route, qui obéit** : ni état, ni bouton, ni refus de plus pour une règle, le droit vit dans le calcul. Un
  refus dit quoi corriger et n'écrit rien. Enregistrer sans rien changer n'est jamais une faute.
- **Le logiciel est doux, et jamais une chose ne bloque tout** (Léandre, 22/12/2026) : une route qui lit répond toujours,
  avec ce qu'elle sait ; une route de lecture qui refuse en bloc est un bug bloquant, que `moteur/tests/une_chose_abimee.rs`
  cherche sur toutes (une chose abîmée à la fois, et tout ce qui n'est pas elle répond encore). Une liste (un mois, les DPAE, les
  rappels) montre celles qui se lisent, et met de côté celle qui ne se lit pas, avec son refus, qui dit quoi corriger. Ce qui manque se demande, sur la chose à qui il manque. Seul refuse le calcul ou l'acte qui a besoin de la valeur, pour lui seul : la case d'un salarié
  ne ferme pas le mois des autres. Un effectif inconnu compte sous le seuil, et ne bloque rien (`EffectifsParAnnee::atteint`).
  **Un taux qui n'est plus à jour continue de valoir**, et le logiciel le dit, tant que le nouveau n'est pas arrivé (décision D18).
- **LE LOGICIEL NE CHOISIT JAMAIS À LA PLACE DE LA PERSONNE** (Léandre, 25/12/2026 : « Il peut déclarer ses limites mais
  jamais bloquer l'utilisateur sciemment », « même pour la DPAE, même pour les paies ») : ce qu'il voit d'anormal, il le dit
  **avant** le clic, à côté du bouton, et le bouton agit. Aucun garde-fou ne refuse un acte que le logiciel sait faire.
  **Chaque avertissement dit pourquoi et cite son texte** (« trop tôt », « trop tard » : « Tous les avertissements doivent
  être sourcés »). Ne s'arrête que ce qu'il **ne peut pas** faire (une
  donnée manque et ne se devine pas : il la demande, pour cette seule chose), et le mot de passe d'un acte réel. Un
  organisme peut refuser : le logiciel le prévoit, le dit, et envoie. Un document sort toujours : chaque chose imprimée a un cadre dont
  elle ne sort pas, et ce que la fabrique a dû corriger sonne au filet (Léandre, 28/12/2026 : « On bloque rien du tout »).
- **L'ordre des réflexes, devant ce qui manque ou ne se lit pas** (Léandre, 22/12/2026 : « Pourquoi le premier réflexe
  c'est de bloquer ? ») : 1. faire la chose, avec ce qu'on sait, ce qui se lit et ce qui se recalcule sans rien deviner ;
  2. sinon, mettre de côté cette seule chose, le dire, et continuer ; 3. ce qui reste douteux se dit, et la personne décide.
- **Aucun commentaire n'explique la loi ni un calcul** (Léandre, 30/12/2026 : « c'est les textes loi ou alors c'est mes décisions d'éditeur. Point
  final. […] Il n'y a rien d'autre ») : le texte le dit, et la grammaire le lit. Un commentaire dit en une ligne ce qu'est la chose ; celui
  qu'on croise et qui en dit plus s'efface.
- **Reconstruire, c'est renommer et rebrancher**, puis supprimer l'ancien et ses tests dans le même geste. Rien sans l'aval
  de Léandre ; une pause demandée est une pause.

## On ne calcule que ce qu'on montre

« Si tu décides de tourner une affiche qui est sur le mur, tu tournes que l'affiche. T'as pas besoin de recalculer tout le
mur » (Léandre, 06/12/2026). La forme, les budgets et leurs tests : `docs/ARCHITECTURE.md`, même titre.

- **Une feuille** (une fiche, un engagement, la configuration, un barème) se lit à un seul endroit, une fois par geste.
- **Un calcul reçoit ses variables typées et rien d'autre** ; il n'ouvre aucun fichier. Son résultat gardé, une
  **affiche**, reste juste tant qu'aucune de ses variables n'a changé. Un geste touche une affiche, puis celles qui en
  dépendent, et s'arrête là. Un refus reste sur l'affiche qui en a besoin.
- **On ne charge que ce qu'on ouvre** : une réponse ne porte que ce que l'écran montre. Une liste fermée y est sa valeur,
  son libellé et le nom de la liste ; ses choix se lisent quand on l'ouvre ou qu'on y tape. Une rubrique n'apporte ses
  cases que quand une ligne la prend, son aide quand on ouvre la bulle. Un onglet fermé ne se charge pas. « Au cas où »
  n'est jamais une raison.
- **Le brouillon est un piano, le validé est un livre écrit.** La carte en saisie fait le même calcul que la paie validée
  et montre le vrai net, complète en elle-même, tout de suite à chaque touche. La paie validée est complète ; d'elle seule
  se fabriquent les documents officiels, et ce circuit peut être long, en arrière-plan.
- **Chaque rubrique est une petite mécanique, dans un cadre ouvert** : elle dit de quoi elle a besoin, le moins possible,
  et rend ce qu'elle calcule ; on la remplace sans toucher au reste, et celle qui refuse ne ferme que sa ligne.
- **Une marche après l'autre** : ce qui écrit dans la compagnie (un geste, un retour qu'on range, le calcul qu'il rend
  nécessaire) se fait une chose à la fois, jusqu'au bout ; la suivante attend et n'est jamais refusée. Lire n'écrit ni ne
  calcule rien ; interroger un organisme ne fait que lire, ranger sa réponse est une marche. Aucun code ne prévoit deux
  marches en même temps.
- **La même réponse et le même coût**, que la main soit la page ou la ligne de commande.

**Trois penchants sont des fautes** : juger un changement à son gain immédiat plutôt qu'à ce qu'il rend juste ; prendre ce
qui existe pour une contrainte et ajouter à côté au lieu de remplacer ; poser une rustine (un cache de plus, une relecture
« pour être sûr », un recalcul large « par prudence », le `Contexte` entier passé pour ne pas ajouter une variable).

## Un seul logiciel, qui que soit la main

**Tout se décide dans la route ; la page montre.** Une personne clique dans la page, un LLM lit la réponse des routes : ce
sont deux écrans du même logiciel, et ce que la page déciderait seule, l'autre ne le saurait pas. On ne distingue donc
jamais un « côté écran » et un « côté LLM ». **Ce qu'on retire de l'écran se retire de la route ; cacher n'est pas
simplifier** (Léandre, 24/12/2026 : « si c'est pas utile pour l'humain, c'est pas utile pour l'agent »). La page ne parle au moteur que par `/api/<route>` ; le
pont de la fenêtre ne fait que ses listes `NOMS_ACCUEIL`, `NOMS_LOGICIEL` et `NOMS_ASSISTANT` (`moteur/src/interface/mod.rs`).

*La structure* (Léandre, 25/12/2026 : « Toutes les informations du moteur doivent arriver aux deux. Et si jamais il y a une
information du moteur qui n'est pas pertinente, on l'enlève pour les deux »)
1. **Le moteur décide de tout** : ce qui est vrai, ce qui se montre, dans quel ordre, dans quel état, ce qu'on peut faire et
   ouvrir.
2. **Il répond avec des pièces**, peu de sortes, toujours les mêmes (une ligne, une case, un geste, un tableau). Chacune
   arrive complète : ce qu'elle dit, son état, la route qu'elle déclenche avec sa charge. Une seule réponse, qui que
   demande ; un affichage n'a rien à y recoller.
3. **L'affichage écrit les pièces** : la page les dessine, `moteur route --texte` les met en lignes. Une règle par sorte de
   pièce, et rien d'autre : il ne trie, ne cache, ne raccourcit rien, et ne sait ni quelle route il montre, ni de quoi elle
   parle. Une couleur est un état : elle arrive jusqu'au bout, peinte ou écrite. Seule la mise en page (une largeur, un
   alignement) ne s'écrit pas.
4. **Cliquer ou écrire la commande est le même geste**, la même route, et on ne reçoit que ce qu'on ouvre.

**L'épreuve** : un écran neuf, fait dans le moteur, se montre aux deux sans qu'on touche à un affichage. S'il faut y écrire
quelque chose, il manque au moteur. « Seulement pour l'agent », « seulement pour l'écran » : on se trompe d'endroit.

**Trois questions jugent un écran :** qui lit la route voit-il les mêmes cases, les mêmes choix, les mêmes phrases ? Y
voit-il les gestes permis ici (bouton, libellé, route, charge) ? La page décide-t-elle encore quelque chose ? N'est à la
page que le confort de la main (le curseur, un calendrier où l'on coche).

*Ce que fait la route*
- Elle rend la mise en page, **phrases comprises** ; la carte d'un engagement en est le modèle, la route `fiche` celui des
  fiches, et un seul dessinateur les pose (`js/avance.js`, `caseDeRoute`). Il n'y a plus d'écran fait main.
- **C'est le type qui décide de l'affichage** : une liste fermée se déclare `choix` et se dessine en liste ; aucune phrase
  ne dit les valeurs admises. Une valeur que le moteur propose arrive par `propose` ; « Enregistrer » la valide.
- **Chaque route porte sa fiche dans son code**, d'où `moteur routes` tire le catalogue ; où elle se voit, c'est
  `Fiche::ecran` qui le dit (`Rendu`, `Boite`, `Geste`, `Piece`, `Lecture`, `SansEcran`, et leurs formes avancées :
  `routes/src/catalogue.rs`). La page ne nomme qu'une route, `plan-des-routes` ; toute autre lui vient d'une réponse.
- Un lot d'écran ne crée pas de route et ne change pas ce qu'une route lit ou refuse ; s'il faut que le moteur dise plus,
  cela se présente à Léandre en une ligne. Une chose qui manque à l'écran est un manque de la route.

*Ce que voit la personne*
- **La charte est la maquette** (`logiciel/interface/interface.css`, en tête) : une pièce, un dessin. Un écran s'assemble
  avec ses pièces sans rien demander ; une pièce qu'elle n'a pas se montre d'abord à Léandre et y entre avec son oui. **Quatre couleurs, un sens chacune** :
  vert fait, bleu à faire, orange en retard, rouge refusé ou erreur ; gris, rien à faire (`couleur_de_l_etat`).
- **Simple pour les simples, compliqué pour ceux qui veulent** : ce que presque tout le monde fait se voit d'emblée ; ce que
  peu de gens changent se range sous « Avancé », là où il sert. On range une possibilité, on ne la retire pas.
- **Rien de ce que le logiciel écrit ne se cache** (Léandre, 30/12/2026 : « à partir du moment où on écrit automatiquement quelque
  chose dans une fenêtre, ça doit s'ouvrir pour que les gens les voient », « c'est une règle structurelle ») : un repli où il a mis une
  valeur s'ouvre de lui-même (`routes::ouverture::SousUnRepli`). Seul ce qu'il reprend de ce que la personne a déjà validé
  ailleurs ne l'ouvre pas.
- **Une case de base change la paie ou une déclaration** : avant de la mettre, on nomme son lecteur dans le moteur ; une case
  qui ne fait que renseigner va dans l'infobulle. **Et rien ne se retire sans la même preuve**, fichier et ligne, que plus
  rien ne la lit.
- **Avant de toucher à un écran, on relève tout ce qu'il a** ; ce que le changement ferait perdre est une question à
  Léandre, une par chose.
- **Toutes les rubriques restent accessibles sur toutes les cartes.** Une seule barre : au-dessus, celles que cite pour ce
  salarié la convention (son métier, sa catégorie, tout le personnel) ou, sur une carte au mois, la loi ; la rubrique d'une
  ligne neuve en tête quand elle en est. Rien de cité, pas de barre. En dessous, toutes les autres : les plus employées par
  la compagnie d'abord, puis par ordre alphabétique.
- **Une phrase dit à la personne ce qu'elle a à faire**, jamais comment le moteur calcule ; rien ne promet le futur. Le nom
  d'une case ne s'écrit qu'une fois, le plus court. On ne coupe jamais un texte : une phrase trop longue se raccourcit dans
  le moteur.
- **Quitter sans enregistrer se demande, partout**, et seulement si quelque chose a changé (`demanderSiEnregistrer`, tenu par le dessinateur).

*Ce qui est à part*
- **Les pages de puppetpaie.fr ne sont pas le logiciel** : leurs calculs viennent des routes, leur mise en page et leurs
  phrases sont les leurs. Le travail sur les droits des intermittents va à `atelier/site/droits/` ; ses améliorations
  attendent (`en-attente`), ses incidents se corrigent. Dans le logiciel, les droits restent tels quels.
- La page reste en HTML et JS, sans TypeScript.

## Les partis pris du logiciel

- **Quand la loi n'est pas claire, le BOSS** (Léandre, 28/12/2026) : ce qu'il répond s'applique et se cite, sans rien demander ;
  la convention l'emporte quand elle dit autre chose. Ce qu'il laisse à la compagnie (« par tolérance », « il est admis ») est une
  case, réglée au départ comme il le dit. Un choix laissé dans une case n'est pas une décision de l'éditeur. La déduction
  forfaitaire spécifique reste un choix de la compagnie, que chaque salarié accepte ou refuse, informé, chiffres à l'appui, de
  ce qu'elle change pour ses droits (BOSS, frais professionnels, § 2160, § 2180-2190 et § 2310).
- **Le logiciel est neutre** : ce qu'il explique à un salarié, il le dit entier, chiffres du moteur à l'appui, ce qu'il
  gagne, ce qu'il perd et ce que la compagnie y gagne ; un exemple chiffré avant une grande phrase.
- **On ne coupe pas les cheveux en quatre** : un cas qu'une compagnie ne rencontre pas, ou seulement en faisant les choses dans le
  désordre, ne vaut ni mécanique, ni ticket, ni lot ; on le dit à Léandre, chiffré, en une ligne, et on demande s'il existe. **Ce qui n'est pas validé
  n'existe pas** : aucun calcul ne compte un engagement en saisie.

## La preuve d'un lot

**Le logiciel est juste parce qu'il est bien construit, pas parce que des essais le surveillent** (Léandre, 27/12/2026 : « si c'est
écrit bien une fois, ça sera écrit bien partout », « si jamais il y a un problème, c'est un problème de conception initiale. Et c'est
pas un test qui va vérifier que la conception initiale, elle est bien faite »). Une chose est écrite à un seul endroit, tout le reste la
prend là, et le compilateur tient la chaîne. **Avant de lancer la machine, on nomme ce qu'elle apprendra et que la lecture du code ne
dit pas** ; si l'on ne trouve rien, on ne la lance pas. Se rassurer n'est pas une raison.

**Une seule vérification, à l'arrivée.** Opus vérifie beaucoup de lui-même : ici, il vérifie une fois, au bon moment.

**On compile une fois, quand le lot est fini, et c'est Léandre qui le dit** (24/12/2026 : « Moi, je choisis ») : plus rien à
coder, la relecture faite, aucun agent en train de chercher des défauts. L'orchestrateur lui demande alors s'il a encore
quelque chose à changer ; **« compile », en tête de son message, ouvre une compilation du binaire ou d'une suite, et une
seule** ; « Compile pendant 8 heures » la laisse à l'orchestrateur ce temps-là (12 heures au plus, une par heure), pour un lot
fini et relu, jamais pour voir ; « Ne compile plus » referme. **À côté, sur une copie détachée du dépôt, une compilation est
permise de temps en temps** (Léandre, 30/12/2026 : « L'important, c'est que tu n'attendes pas pendant la compilation ») : le travail continue
sans l'attendre.
**Attendre son mot n'arrête jamais le travail** (Léandre, 24/12/2026 : « que tu continues à travailler pour faire le maximum
avant la compilation ») : on code, relit, vérifie les types, relance un test par son nom, rejoue avec le binaire déjà fait,
toujours dans le lot en cours, jusqu'à ce qu'il soit fini ; on ne demande « compile » que quand il ne reste rien d'autre à faire dans le lot. Le binaire et les tests du lot se font dans la même commande ; un test rouge se corrige et se relance seul, par son
nom, autant qu'il faut. Un balayage de l'écran ou une mesure suit la même règle : une
fois, à la fin du lot, et seulement s'il répond à une question. On passe son temps à coder, pas à faire tourner la machine.
Un verrou le tient (`.claude/hooks/compiler-peu.js`), sans exception, la fusion et l'urgence comprises ; une séance ouverte
au-dessus du dépôt le reçoit du script de l'environnement. Le contourner est une faute ; un refus de trop se dit à Léandre.

1. **Regarder d'abord ce qui est déjà là** (Léandre, 27/12/2026 : « tu vas dans l'entrée et tu construis un porte-manteau, la
   première chose à faire, c'est quand même de regarder s'il y a déjà un porte-manteau, non ? ») : la boîte, la route, la
   pièce, le type de cet endroit, cherchés dans le code et nommés à Léandre en une ligne avant d'écrire. On branche dessus.
   **Puis coder, sans compiler** : `cargo check` pour les types, rien d'autre.
2. **Relire** : l'orchestrateur relit son diff, le relecteur neuf aussi ; on corrige, toujours sans compiler. Un lot nomme
   ce qu'il change (fonctions, clés, formats) et chaque lecteur, trouvé par `grep`.
3. **Tester une fois**, en arrière-plan : les parties que le lot touche, avec les mots de la suite et leur nom
   (`--test <partie>`, jamais `-p` : `docs/TESTER-ET-PUBLIER.md`), et le rejeu des fictives s'il touche au calcul ou aux
   déclarations. Un rouge se corrige, et **seul ce qui était rouge se relance**.
4. **Jouer une fois** ce que le lot change, par la route, comme la personne le fera, avec un binaire refait des sources du
   lot (`docs/TESTER-ET-PUBLIER.md`) ; et dire à Léandre ce qui n'a pas été joué.
5. **Pousser** pour sauvegarder.

**Ce qu'on ne fait pas, sauf si Léandre le demande** : relancer un test déjà vert, lancer la suite complète pendant un lot,
mesurer des temps, comparer l'ancien et le nouveau moteur, écrire un test « pour être sûr », passer un second relecteur sur
un lot déjà relu. Un texte, une phrase, une couleur : on relit soi-même, on regarde l'écran, c'est tout, sans relecteur. **Font exception** ce qui
peut fausser une paie ou fermer une compagnie : une forme écrite qui change se joue sur une compagnie qui porte l'ancienne,
et une refonte du calcul se compare au centime (`docs/TESTER-ET-PUBLIER.md`).

**Une seule fois, quand Léandre s'apprête à fusionner** : les cibles Windows et navigateur, la suite complète et les
gardes, puis le dernier push (`docs/TESTER-ET-PUBLIER.md`). Une PR dont la suite est rouge ne se fusionne pas. **Ce que GitHub refait
après la fusion ne s'attend pas ici** : le robot qui clique partout y passe tout seul, et Léandre fusionne sans lui.

**Un défaut ne donne jamais un test de plus.** Il se répare là où la construction le permettait, le plus souvent une chose écrite deux
fois : on n'en garde qu'une. Ne s'essaie que ce que le code ne peut pas garantir, parce que cela vient du dehors : la DSN et les documents
officiels face à leur norme, les fichiers qu'une version d'avant a écrits. Un test ne retient ni une phrase, ni une somme, ni une valeur
que le code va chercher, ni la copie d'un résultat.
**Un test après coup arrive trop tard** : quand la valeur entre par une seule porte, qui la refuse sans son texte, ce qui
suit est juste par construction. Le test qui recopie un chiffre du code compare deux copies : la loi change, les deux sont
fausses, et il reste vert. Un essai ne s'enlève pas pour autant tant que son chiffre est dans le code : le chiffre passe
d'abord la porte. Et aucun test ne dit qu'on a bien compris une phrase : la règle se relit à côté d'elle. Aucune attente fixe : on attend un état. Une lenteur se juge au geste et se cherche à
la cause.

## Une séance, par tickets

- **Un ticket** : le reproduire, corriger, prouver, le **commenter** (quoi, où, comment le voir), et le **fermer** quand tout
  ce qu'il demande est sur la branche. Toutes ses captures se regardent d'abord.
- **`en-attente`** : seul Léandre le relève ; il n'entre dans aucune liste ni aucun point.
- **Un vieux ticket se relit avec les yeux d'aujourd'hui** : ce qu'il demandait existe peut-être déjà, ou plus simplement.
- **Un retour se trie avant de se corriger** (`methodes/TRIER-LES-RETOURS.md`) : on ne corrige que ce qui est reproduit et
  que les textes autorisent. **Un retour `editeur` vient de Léandre** : on ne lui redemande pas s'il le veut, on lui présente
  ses enjeux, et rien ne part sans son « oui ».
- **Un incident se lit par sa machine** : `moteur` (l'empreinte des sources) distingue deux moteurs, `version` non ;
  `installation`, `chemin` et `compagnie` disent d'où il vient. Ceux de nos essais restent au filet, sans ticket.
  Il se lit en entier avant le code : la cause y est souvent écrite. Il se ferme en disant ce qui, dans la construction, empêche son
  retour (l'endroit devenu unique, le texte ajouté, le cas maintenant lu) ; s'il revient, un ticket neuf s'ouvre.
- **Aucun sujet nouveau sans l'accord de Léandre** : ce qu'on découvre va dans un ticket du privé, jamais dans le lot, un plan
  ou une consigne.
- **Avant toute question à Léandre, les textes** : ce qu'un texte déposé ou le calcul tranche ne se demande pas. Un texte
  qui manque se demande à Léandre, jamais à internet. Une décision se présente entière, avec ses contre-arguments et un exemple.
  Aucun lot ne part sans son « oui » ; un « oui » donné à plusieurs lots vaut pour eux.
- **Il n'y a pas d'administrateur central** : chaque compagnie a son mot de passe ; ce qui rend ce chemin lent est un manque
  de la route.
- **La branche** part de `main`, PR en brouillon, Léandre fusionne. **Tout va dans la PR ouverte**, un commit par
  sujet : une PR à part ne se propose pas, Léandre la demande s'il la veut. **Sortir la PR du brouillon clôt la séance** : la suite
  verte, le journal s'écrit et `ETAT.md` se remplace dans le même geste ; la suite part d'une branche neuve.

## Les sous-agents : des Opus

- Un relecteur par lot de code ; un exécutant seulement si Léandre le demande. Opus par défaut, quatre au plus en même temps.
- Le relecteur reçoit le diff et la décision de Léandre mot pour mot, pas la conclusion de l'orchestrateur. Un exécutant
  reçoit une consigne tirée du modèle du privé.
- Un agent qui travaille ne se dérange pas ; un choix qui surprend se comprend en lui demandant sa logique.
- **Ne se délègue pas** : une décision de conception, un acte qui engage, ce qui toucherait au coffre. Un sous-agent ne
  réécrit jamais l'historique.
- Une cible Cargo par worktree, gardée d'un lot à l'autre ; celle qui change de checkout se nettoie d'abord
  (`cargo clean --profile essais -p <crate>`), sinon elle masque le code présent.
- **Aucun Python, ni code ni outil** : Rust, et Node pour Playwright et les petits scripts jetables. Un script ne montre jamais une requête
  d'authentification ni son corps.

## Où sont les choses

**Le code n'est que dans le public** ; le privé a `journal/`, `reference-privee/` et les tickets ; les données de la
compagnie, aucun dépôt (règle 9). `logiciel/` est **exactement ce qu'une compagnie reçoit** et ce que publie la mise à
jour ; `fictives/` est livrée par « Publier », hors Git ; `atelier/sources/` est l'espace Cargo (`docs/ARCHITECTURE.md`,
« Les parties » ; `declarations` prend à `documents`, jamais l'inverse). `atelier/site/` **est puppetpaie.fr** : ce qui est
sur `main` part en ligne au déploiement suivant du serveur (`atelier/site/LISEZ-MOI.md`). **On développe dans le nuage, et
seulement là** : le poste de Léandre est une installation ordinaire.

## Les sources : tout texte qu'on lit se dépose

**Toute règle vient d'un texte déposé dans `atelier/reference/sources/` avant d'entrer dans le code**, sans exception ;
une règle sans texte déposé est un souvenir.

- Le texte brut tel que servi (`<émetteur>-<objet>-<AAAAMMJJ>.<ext>`), sa transcription s'il ne se lit pas, **un
  `LISEZ-MOI.md` par dossier** (URL, date, **où le moteur s'en sert**) ; une inférence s'écrit dans la page des décisions, « En attente de validation » ; chaque valeur qu'un
  texte fixe entre avec lui (« Une valeur du dehors entre par deux portes ») ; chaque taux livré porte sa `source { fichier, article, lien, phrases }` (`{ idcc, lien, phrases }` pour une
  convention). **Une phrase ne se recopie pas** : `phrases` la désigne par ses premiers mots, et Rust la prend entière dans son
  texte (`officiel::phrase`) ; ce qu'il n'y trouve pas ne se fabrique pas. Un PDF se transcrit par `textes lire-pdf`, ses
  tableaux en rangées. Les codes se relèvent par `textes releve-codes`, jamais à la main.
- **Les codes d'une déclaration sont ceux des tables du cahier DSN en vigueur** (`atelier/reference/sources/
  dsn-nomenclatures/`), et ouverts à la date du jour : un code emploi du spectacle est une valeur de la table ART
  (CCH-18), pas seulement de la liste France Travail de 2016 ; un code qui porte une date de fin ne se déclare plus
  (Léandre, 04/12/2026, ticket #833).
- **Le texte d'une convention collective se lit dans la version envoyée avec le logiciel**, `conventions/<forme>/<IDCC>.json`
  (Léandre, 03/12/2026 : « Toutes les références, elles doivent être faites à la nouvelle version ») : complète, tableaux
  compris, c'est elle qu'on lit pour ranger un métier ou citer un article (`textes releve-conventions
  article|chercher conventions <IDCC> …`, les tableaux en colonnes), et c'est le seul texte d'une convention : une
  donnée la cite par `idcc`, `lien` (qui finit par le KALIARTI) et `phrases`, sans fichier, et chaque phrase se prend dans ce
  texte, lignes jointes comme la page les montre.
- **Une source, un endroit, liée à tous ses calculs** (Léandre, 26/12/2026) : ce qui se montre, dans le logiciel comme sur
  puppetpaie.fr, tire son texte de la source de la donnée que le calcul lit, jamais d'une copie ; un texte qui change fait
  sonner tout ce qui le cite (chaque dimanche : `textes.yml`). Citer un texte suffit à le
  surveiller (`textes/src/veille.rs`), par son lien, écrit dans la règle à côté de la phrase : sans lien, la règle
  ne se lit pas ; un article de loi ouvre celui que le texte déposé porte, sinon le programme ne se fabrique pas.
- **Chaque explication montre les mots de son texte et son lien** (Léandre, 26/12/2026 : « il faut un verrou », « je veux pas
  que tu prennes le loisir de te donner une exception ») : un avis ou un refus se fait d'une phrase courte et d'une source
  (`droit::avis::{Avis, Selon, Raison}`, `refus!(…).selon(…)`), que son « i » ouvre ; une explication du site, de
  `atelier/site/textes.json`. Aucune phrase ne nomme un texte à la main : le compilateur la refuse (`socle::texte`). Ce
  qu'aucun texte ne fonde ne s'explique pas : on l'apporte à Léandre.
- **Un fondement** : un texte déposé qui dit la valeur, porté par son français typé ou lu par la grammaire ; deux textes du même
  mot disent le même calcul. L'usage du secteur ou la pratique d'un autre logiciel ne
  fondent rien. Un texte que nous n'avons pas se demande à Léandre, qui le relève.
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
dit ce qui est posé, et cela suffit. `.claude/settings.json` refuse en plus leur lecture directe et la fusion d'une PR : un
verrou qui rattrape un oubli, pas une permission pour ce qu'il ne voit pas.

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

Les commandes sont dans `docs/TESTER-ET-PUBLIER.md`. L'essentiel :

- **Aucun programme compilé n'est dans le dépôt.** Pour reproduire un cas sans compiler, on prend celui des compagnies, dans
  la dernière Release ; pour jouer le code du jour, celui des tests (`essais/moteur-atelier`). S'il dit « ATTENTION », il
  date d'avant les sources : ce qu'il rejoue ne prouve rien du code du jour.
- **Le garde avant commit est un petit programme à part** (`cargo build --profile essais -p textes`, que le verrou laisse
  passer) ; rien ne se compile en `--release` ici : la finition des programmes livrés est à « Publier ».
- **Avant la première compilation d'une séance** : `rustup update stable && rustup default stable`.
- **Toute compilation et tout test part en arrière-plan** : l'orchestrateur reste disponible pour Léandre.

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
   Drive). Rien de réel n'entre dans le public (`textes verifier-avant-commit`, avant chaque commit).
   a) **Les tests** ne lisent rien de `prive/` (gardé par `textes/tests/textes/donnees_reelles.rs`). D'une compagnie réelle on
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

**Léandre seul lance « Publier » et l'approuve.** La forme de l'archive de mise à jour (`compagnie/src/maj.rs`) et le
manifeste publié (`derniere.json`) sont un contrat avec toutes les installations posées et ne changent plus : un besoin
contraire se présente d'abord à Léandre (`docs/TESTER-ET-PUBLIER.md`).
