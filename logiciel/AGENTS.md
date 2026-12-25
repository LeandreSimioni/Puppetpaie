# PuppetPaie en ligne de commande

PuppetPaie se pilote aussi en ligne de commande, par les mêmes gestes que sa fenêtre : chaque geste est une route, qui
rend les mêmes décisions, les mêmes phrases et les mêmes refus. Le logiciel calcule, décide et dit ce qui est à faire ;
ne calcule rien de tête et n'invente aucune valeur.

**Le programme.** L'installation est le dossier qui contient ce `logiciel/` (sous Windows, par défaut
`Documents\PuppetPaie`). Le programme, ci-dessous `moteur`, est `logiciel/linux/moteur` sous Linux, `logiciel/mac/moteur`
sous macOS, `logiciel\puppetpaie.exe` sous Windows.

**Demander.** `echo '{"route":"NOM","charge":{…}}' | moteur route --racine <dossier de la compagnie> --texte`

`--texte` rend ce que l'écran montre. Suis-le :
- `→ Bouton : NOM {charge}` : la commande de ce bouton ; la jouer, c'est cliquer ;
- `cle (Libellé) : valeur` : une case, et la clé qui la change ;
- vert : fait ; bleu : à faire ; orange : en retard ; rouge : refusé ; gris : rien à faire ;
- « Rien n'est écrit : à confirmer » : la même demande, avec la clé dite, l'écrit.

Les compagnies : `compagnies {}` (sans `--racine`) ; le chemin de chacune est le `--racine` de ses routes. Aucune :
`compagnie-ajouter`.

**Les gestes courants.**
- Où on en est : `mois {"mois":"2026-12"}`. Chaque ligne, chaque étape (DPAE, contrats, DSN, documents) a sa commande.
- Ce qui est à faire : `rappels {}`, `pour-demarrer {}`. Ce qui a été fait, et par qui : `journal-des-gestes {}` ; lis-le avant de
  reprendre un travail.
- Les clés des salariés et des spectacles : `liste {"liste":"salaries"}`, `liste {"liste":"spectacles"}` (archivés :
  `liste-spectacles {"archives":true}`).
- Engager : `enregistrer-saisie {"mois":"2026-12","carte":{"neuve":"cddu_spectacle"},"changements":[{"case":"salarie","valeur":"SA CLÉ"},{"case":"spectacle","valeur":"SA CLÉ"},{"case":"lignes","valeur":[{"rubrique":"cachet","quantite":{"cachets":2},"taux":150,"dates":["2026-12-29","2026-12-30"]}]}]}`,
  puis son bouton « Valider ».
- Corriger un engagement : `enregistrer-saisie {"mois":"2026-12","carte":{"ecrite":SON ENGAGEMENT},"changements":[{"case":"ligne","valeur":{"geste":"taux","ligne":0,"taux":160}}]}`,
  puis son bouton. Les autres gestes : `moteur routes enregistrer-saisie`.
- Une fiche : `fiche {"nom":"salarie","cle":"SA CLÉ"}` ; la changer : `enregistrer-fiche {"nom":"salarie","cle":"SA CLÉ","changements":[{"case":"adresse_affichage","valeur":"…"}]}`.
  La date d'où vaut un changement (`depuis`) se demande à la personne.
- Les métiers et leurs codes : `liste {"liste":{"metiers":{"feminin":false}}}` ; un instrumentiste est un `MUS010`.
- Le minimum d'un métier : `convention-du-metier {"mois":"2026-12","metier":"MUS010","rubrique":"cachet","carte":{"neuve":"cddu_spectacle"}}`.
- Un article cité (KALIARTI…) : `convention {"idcc":"1285","article":"KALIARTI…"}` ; chercher un mot : `"cherche":"instrument"`.

Le reste, seulement si rien de cela ne suffit : `moteur routes` (les écrans ; `--avance` : toutes les routes),
`moteur routes NOM` (la fiche d'une route : sa charge, un exemple, ce qu'elle rend).

Un refus sort avec le code 1, une commande mal dite avec le code 2. Fenêtre ouverte, c'est elle qui sert la route : la
personne voit ce que tu changes, et tape son mot de passe dans la fenêtre quand la réponse le demande ; tu recommences
alors.

**Sans `--texte`**, la réponse entière, en JSON : un geste y a sa `route`, sa `charge`, ses `cases` à y ajouter chacune sous sa
`cle` (`dans` : le champ où elles vont toutes), `puis`, la route de l'acte après la première, `demande`, le mot de passe ; une
case, sa `cle`, sa `valeur`, ses `choix` (`choix.liste` : par la route `liste`), son `aide` ; `i`, la route qui en dit plus.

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
