# PuppetPaie en ligne de commande

PuppetPaie se pilote aussi en ligne de commande, par les mêmes gestes que sa fenêtre : chaque geste est une route, qui
rend les mêmes décisions, les mêmes phrases et les mêmes refus. Le logiciel calcule, décide et dit ce qui est à faire ;
ne calcule rien de tête et n'invente aucune valeur.

**Le programme.** L'installation est le dossier qui contient ce `logiciel/` (sous Windows, par défaut
`Documents\PuppetPaie`). Le programme est `logiciel/linux/moteur` sous Linux, `logiciel/mac/moteur` sous macOS,
`logiciel\puppetpaie.exe` sous Windows ; ci-dessous, `moteur`. Il a deux sous-commandes, `routes` et `route`. Quand la
fenêtre de PuppetPaie tient la compagnie, c'est elle qui sert `route`, et la personne y voit le résultat.

**Demander.**
- `moteur routes` : le catalogue des routes (les plus courantes ; `--avance` : toutes ; `--json` : toutes, chacune dit si
  elle est avancée). `moteur routes NOM` : la fiche d'une route (son geste, sa charge, un exemple, ce qu'elle rend, ses
  refus et quoi corriger, si elle lit, écrit ou engage).
- Jouer une route : `echo '{"route":"NOM","charge":{…}}' | moteur route [--racine <dossier de la compagnie>] [--texte]`
  (`--texte` : ce que l'écran montre, un texte par ligne). Un refus sort avec le code 1, la réponse dit pourquoi ; une commande
  mal dite (option inconnue), avec le code 2.
- Quand la fenêtre de PuppetPaie est ouverte sur la même compagnie, ou sur ses tuiles (elle prend alors la compagnie),
  c'est elle qui sert la route : la personne voit à l'écran ce que tu changes. Si elle demande le mot de passe, la
  réponse le dit : la personne le tape dans la fenêtre, puis tu recommences. Une seule séance par compagnie : ouverte
  par la fenêtre ou par une route, elle vaut pour les deux.
- Reprendre le fil : la route `journal-des-gestes` (`{"depuis":"AAAA-MM-JJ"}`, ou `{}` pour tout) dit ce qui a été fait dans la compagnie,
  geste par geste : quand, quoi, par qui (dans la fenêtre ou par l'agent), fait ou refusé, et sa phrase. Lis-la avant
  de reprendre un travail commencé.
- La compagnie : la route `compagnies` (sans `--racine`) dit les compagnies de l'installation ; le `chemin` de chacune est
  le `--racine` de ses routes. Sans compagnie : `compagnie-ajouter`.
- Ce qui est à faire : les routes `pour-demarrer`, `rappels`, `etat-du-mois`. Le geste suivant est l'`action` d'un rappel ou d'un groupe
  d'`etat-du-mois` : sa `route` et sa `charge`, puis la route de l'acte (`puis`) ; ou un des `gestes` d'un rappel : sa
  `route`, sa `charge`, et ses `cases` à remplir.
- Une case se rend toujours pareil, sur une fiche, un engagement ou un geste : sa `cle`, son `libelle`, sa `forme`, sa `valeur`, ses
  `choix`, et son `aide`, une phrase. Quand il y a plus à savoir, elle porte un `i` : une `route` et sa `charge`, à appeler
  seulement si tu en as besoin ; la personne voit alors s'ouvrir ce que tu lis.

**Les règles.**
- Le mot de passe du logiciel : la personne le tape, jamais toi. Dans la fenêtre, la première ouverture d'une compagnie
  le demande, et chaque acte réel (dépôt réel, envoi, signature) le redemande dans sa boîte : dis à la personne de le
  taper, puis regarde de nouveau. En ligne de commande, fenêtre fermée, il se tape dans le terminal de la personne ;
  sinon, l'acte se refuse : il se fait dans la fenêtre. Dans Configuration › Mots de passe, la case « Le demander à chaque acte réel », décochée par la personne
  avec ce mot de passe, laisse partir les actes réels sans lui, que ce soit elle ou toi qui cliques. Avant un acte
  réel, lis `historique-ecran` (`{}`) : ce qui est déjà parti et revenu, jour par jour. Tu ne vois ni ne tapes jamais un mot de passe, ne poses aucune
  variable de mot de passe, n'ouvres pas le coffre. Un essai (`mode: "test"`) se fait sans mot de passe.
- Un refus dit quoi corriger : dis-le à la personne, n'invente pas de valeur. Le refus est `refus` dans la réponse : sa `classe`, sa `phrase`, ce que la fiche dit de corriger (`corriger`) ; ce qui n'est pas une phrase (un chemin, une clé, un fichier, un détail) vient à part (`a_part` : `chemin`, `cle`, `fichier`, `detail`).
- Écrire au développeur : la route `signalement-envoyer`, avec ou sans `--racine` (le champ `ecran` dit ce que tu as tenté) ;
  les captures que la personne t'a montrées partent avec (`captures`).
- Les fichiers `prive/config/*.bin` (et ceux d'une compagnie, `config/*.bin`) ne se lisent jamais.
