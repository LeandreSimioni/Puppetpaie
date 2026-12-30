# L'import : deux logiciels collés bout à bout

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
  écarts de calcul », `docs/ARCHITECTURE.md`).
- **Une paie d'avant nos données ne se compare pas** (Léandre, 27/12/2026 : « comme on a pas les données avant on peut
  pas comparer avant ») : quand le barème, la convention ou la grille que le logiciel livre commence après elle, elle entre
  dans l'historique sans comparaison et sans incident. Aucune année n'est écrite : ce sont les données qui le disent. Une
  convention que le logiciel ne connaît pas du tout, elle, fait un incident.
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
