# PuppetPaie en ligne de commande

PuppetPaie se pilote aussi en ligne de commande, par les mêmes gestes que sa fenêtre : chaque geste est une route, qui
rend les mêmes décisions, les mêmes phrases et les mêmes refus. Le logiciel calcule, décide et dit ce qui est à faire ;
ne calcule rien de tête et n'invente aucune valeur.

**Le programme.** L'installation est le dossier qui contient ce `logiciel/` (sous Windows, par défaut
`Documents\PuppetPaie`). Le programme est `logiciel/linux/moteur` sous Linux, `logiciel/mac/moteur` sous macOS,
`logiciel\puppetpaie.exe` sous Windows ; ci-dessous, `moteur`. Il a trois sous-commandes, `routes`, `route` et `mcp`.

**Le serveur d'outils.** `moteur mcp --racine <dossier de la compagnie> [--fenetre oui|non]` parle le protocole MCP sur
l'entrée et la sortie standard : chaque route est un outil (sa fiche en description), servi comme par `moteur route`,
avec la même réponse et les mêmes refus ; l'outil `ouvrir-la-fenetre` ouvre la fenêtre. Avec `--fenetre oui` (le
défaut), la fenêtre s'ouvre s'il le faut et c'est elle qui sert les routes ; `--fenetre non` : le serveur sert seul.
Le plugin `atelier/plugin/` (catalogue : `https://puppetpaie.fr/claude/marketplace.json`) le pose, avec ses trois réglages ; à la main : `{"mcpServers": {"puppetpaie": {"command": "<le programme>", "args": ["mcp", "--racine", "<le
dossier de la compagnie>"]}}}`. La clé d'un agent, s'il y en a une, arrive au serveur par la variable
`PUPPETPAIE_CLE_AGENT`, que l'application de l'agent pose depuis son réglage protégé.

**Demander.**
- `moteur routes` : le catalogue des routes (les plus courantes ; `--avance` : toutes ; `--json` : toutes, chacune dit si
  elle est avancée). `moteur routes NOM` : la fiche d'une route (son geste, sa charge, un exemple, ce qu'elle rend, ses
  refus et quoi corriger, si elle lit, écrit ou engage).
- Jouer une route : `echo '{"route":"NOM","charge":{…}}' | moteur route [--racine <dossier de la compagnie>] [--texte]`
  (`--texte` : la phrase que la fenêtre affiche). Un refus sort avec le code 1, la réponse dit pourquoi ; une commande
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
  `route`, sa `charge`, et ses `cases` à remplir (ce qu'elles montrent d'abord, `valeurs`, et ce qu'elles offrent, `choix`).

**Les règles.**
- Le mot de passe du logiciel, comme dans la fenêtre : la première route sur une compagnie qui en a un ouvre une petite
  boîte où la personne le tape ; la compagnie reste ouverte douze heures. Chaque acte réel (dépôt réel, envoi,
  signature) le redemande dans la même boîte (« Envoyer », « Annuler »). C'est la route qui ouvre la boîte. Tu peux
  ouvrir la fenêtre de PuppetPaie (sous Windows, `puppetpaie.exe` sans argument ; l'outil `ouvrir-la-fenetre`) : la
  personne y voit ce qui se fait. Avant un acte réel, lis `historique-mois` : ce qui est déjà parti. La boîte attend trois minutes : lance
  la route au premier plan, sans délai plus court que cinq minutes, et dis à la personne de taper son mot de passe dans
  la boîte qui s'ouvre. Par le serveur d'outils, si la personne a posé une clé d'un agent (Configuration › Mots de
  passe) et l'a donnée à ton application, l'acte part sans la boîte, selon les autorisations qu'elle a réglées dans ton application. Tu ne vois
  ni ne tapes jamais un mot de passe ni cette clé, ne poses aucune variable de mot de passe, n'ouvres pas le coffre. Un essai (`mode: "test"`) se fait sans demander d'autre mot de passe.
- Un refus dit quoi corriger : dis-le à la personne, n'invente pas de valeur. Le refus est `refus` dans la réponse : sa `classe`, sa `phrase`, ce que la fiche dit de corriger (`corriger`) ; ce qui n'est pas une phrase (un chemin, une clé, un fichier, un détail) vient à part (`a_part` : `chemin`, `cle`, `fichier`, `detail`).
- Écrire au développeur : la route `signalement-envoyer`, avec ou sans `--racine` (le champ `ecran` dit ce que tu as tenté) ;
  les captures que la personne t'a montrées partent avec (`captures`).
- Les fichiers `prive/config/*.bin` (et ceux d'une compagnie, `config/*.bin`) ne se lisent jamais.
