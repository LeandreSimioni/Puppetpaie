# La simulation d'une paie

Le site puppetpaie.fr l'héberge sous `https://puppetpaie.fr/simulateur/` : son déploiement prend ce dossier sur `main`.
Aucun lien de l'accueil n'y mène. N'importe qui y simule la paie d'un engagement du spectacle : il
dit la rubrique (un cachet, des heures…), combien, et le montant d'une unité, et voit ce que la personne reçoit, ce que
la compagnie paie, et où va chaque euro. Tout se calcule dans le navigateur ; rien ne se garde ailleurs que dans cet
onglet, et rien ne part au filet.

- `index.html` (le style y est entier, les polices du site sous `/assets/fonts/`) et `simulateur.js` : la page, telle
  que la maquette de Léandre la dessine (ticket #903 du privé). Elle ne calcule rien et ne décide rien : à chaque case
  changée, elle redemande la route `simuler-une-paie` (`atelier/sources/routes/src/accueil/simulation.rs`) avec tout ce
  que la personne a dit (une case qu'elle n'a pas touchée, ou vidée, ne part pas), et pose ce qu'elle rend ; les
  cases, leurs choix, la valeur prise quand une case est vide (`prerempli`, montrée en exemple), les phrases sous une
  case et les chiffres sont ceux de la route, la mise en page, les titres et les bulles sont les siens. De haut en bas :
  - le chapeau ;
  - les cases de base (`place` `base` : la rubrique, la quantité, le montant), puis, repliées sous « Plus de
    précisions », les autres (`place` `avance`) ; ce qui ne s'y lit pas se dit en orange sous la case (`dit`), et
    ouvre « Plus de précisions » quand c'est une de ses cases. La liste des métiers ne porte que le métier pris tant
    qu'on ne l'ouvre pas ; à la première ouverture, la page redemande la route avec `ouvrir` `metiers`, qui rend alors
    tous ceux de la convention ;
  - le résultat : trois chiffres (`chiffres` : le net avant l'impôt à la source tant que son taux n'est
    pas dit ; le brut ; le coût pour la compagnie), ou la phrase de ce qui manque (`phrase`), ou le refus du calcul
    (`refus`) ;
  - deux barres de la même longueur (`barres`) : le coût entier, et dessous le net, les cotisations
    salariales et patronales, chaque part à la mesure de son montant ; un nom qui ne tient pas dans sa part passe sous
    les barres, avec sa couleur ;
  - « Le détail » (`detail`) : une ligne par famille de cotisations, avec sa bulle au survol ; sur un téléphone, chaque
    ligne devient une carte ;
  - « Le bulletin en clair », un repli sous le détail : fermé, la route ne le fait pas ; ouvert, la charge porte
    `en_clair` et la route rend le tableau (`bulletin`) que montre aussi la boîte « Voir le bulletin » du logiciel
    (`routes::documents::bulletin_en_clair`) : chaque ligne, sa base, ses taux, ses parts, et dans la bulle d'une
    cotisation le texte qui fonde son taux ; la page le dessine tel quel ;
  - « Droits » (`droits`), la phrase de la route et le lien vers la page des droits ;
  - « Ce que le calcul suppose » (`suppose`), une phrase par supposition.
- Le moteur : le worker de la démo (`/demo/moteur.js`), avec ses deux fichiers (`/demo/onglet.wasm.gz`,
  `/demo/demo.tar.gz`), sans relais ni cadre, comme la page des droits : la page tient le bout du port où elle demande
  `/api/simuler-une-paie`. La première demande part dès que le moteur est prêt ; une réponse plus ancienne que la
  dernière demande ne se montre pas.

## Ce que le serveur doit servir sous `/simulateur/`

La politique du site, plus `'wasm-unsafe-eval'` (le moteur se compile dans l'onglet) et `connect-src 'self'` (le
worker télécharge ses fichiers sous `/demo/`). Ni filet, ni boîte « Un problème, une idée ? », ni image en `data:`.
Pas de cadre.

```
default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'unsafe-inline'; font-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'
```

Le cache : comme le site (`expires -1`). Un `add_header` posé dans un `location /simulateur/` de nginx annule ceux du
`server` : ce bloc redit les en-têtes de sécurité du site, comme celui de `/droits/`.
