# PuppetPaie en ligne de commande

PuppetPaie se pilote aussi en ligne de commande, par les mêmes gestes que sa fenêtre : chaque geste est une route, qui
rend les mêmes décisions, les mêmes phrases et les mêmes refus. Le logiciel calcule, décide et dit ce qui est à faire ;
ne calcule rien de tête et n'invente aucune valeur.

**Le programme.** L'installation est le dossier qui contient ce `logiciel/` (sous Windows, par défaut
`Documents\PuppetPaie`). Le programme, ci-dessous `moteur`, est `logiciel/linux/moteur` sous Linux, `logiciel/mac/moteur`
sous macOS, `logiciel\puppetpaie.exe` sous Windows.

**Demander.**
- `moteur routes` : les routes, écran par écran (`--avance` : toutes ; `--json`). `moteur routes NOM` : la fiche d'une route
  (sa charge, un exemple, ce qu'elle rend).
- `echo '{"route":"NOM","charge":{…}}' | moteur route [--racine <dossier de la compagnie>] [--texte]`. `--texte` : ce que
  l'écran montre, et chaque bouton avec sa commande, « → Bouton : NOM {charge} » : la jouer, c'est cliquer. Sans lui, la
  réponse entière, en JSON. Un refus sort avec le code 1, une commande mal dite avec le code 2.
- Fenêtre ouverte, c'est elle qui sert la route : la personne voit ce que tu changes, et tape son mot de passe dans la
  fenêtre quand la réponse le demande ; tu recommences alors.
- Les compagnies : `compagnies` (sans `--racine`) ; le `chemin` de chacune est le `--racine` de ses routes. Aucune :
  `compagnie-ajouter`.
- Engager quelqu'un : `trousse-des-cartes` (la carte neuve), `enregistrer-saisie`, `valider-engagement`.
- Ce qui est à faire : `pour-demarrer`, `rappels`, `etat-du-mois`. Ce qui a été fait, et par qui :
  `journal-des-gestes` ; lis-le avant de reprendre un travail.

**Lire une réponse.** Un écran se rend toujours pareil :
- `encarts` : ce qu'il faut savoir ; `rangs` : ses lignes (`titre`, `dit`, `pastille`) ; `tableaux` ; `replis` : ce qui se
  déplie ;
- un geste (`gestes`, `action`, `enregistrer`…) : son `libelle`, sa `route`, sa `charge` toute prête, et ses `cases` à y
  ajouter, chacune sous sa `cle` (`dans` : le champ où elles vont toutes ; une fiche ou une carte : `changements`,
  `[{"case": sa clé, "valeur": …}]`) ; `coches` : la part de ce qui est coché ; `puis` : la route de l'acte, après la première ;
  `demande` : le mot de passe sera demandé ;
- une case : `cle`, `libelle`, `forme`, `valeur`, `choix`, `aide` ; `choix.liste` : une longue liste, par la route `liste` ;
  `i` : la route qui en dit plus, à appeler seulement si tu en as besoin.

**Les règles.**
- Le mot de passe du logiciel : la personne le tape, dans la fenêtre ou dans son terminal, jamais toi. Chaque acte réel
  (dépôt, envoi, signature) le redemande, sauf si elle a décoché, avec lui, « Le demander à chaque acte réel » (Configuration › Mots
  de passe). Tu ne vois ni ne tapes un mot de passe, ne poses aucune variable de mot de passe, n'ouvres pas le coffre. Un
  essai (`mode: "test"`) s'en passe.
- Avant un acte réel, lis `historique-ecran` (`{}`) : ce qui est déjà parti et revenu.
- Un refus (`refus` : sa `phrase`, et `a_part`, le chemin, la clé ou le fichier en cause) dit quoi corriger : dis-le à la
  personne, n'invente pas de valeur.
- Écrire au développeur : `signalement-envoyer`, avec ou sans `--racine` (`ecran` : ce que tu as tenté ; `captures` : celles
  que la personne t'a montrées).
- Les fichiers `prive/config/*.bin` (et ceux d'une compagnie, `config/*.bin`) ne se lisent jamais.
