# La page d'un contrat

Le site puppetpaie.fr l'héberge sous `https://puppetpaie.fr/contrat/` : son déploiement prend ce dossier sur `main`
(sans ce fichier). L'accueil y mène, dans la porte des salariés. Un artiste ou un technicien
y dépose le contrat qu'on lui propose, ou plusieurs (un ou plusieurs, c'est le même geste), et voit, ligne par ligne, si
le salaire atteint le minimum de sa convention collective, avec le lien vers l'article qui le fixe. Tout se calcule dans
le navigateur ; la page ne garde rien ailleurs que dans cet onglet : recharger la page reprend ce qui est déposé et dit,
fermer l'onglet efface tout.

- `index.html` (le style y est, sauf celui de la boîte « Un problème, une idée ? ») et `contrat.js` : la page, telle que
  les maquettes de Léandre du 05/12/2026 la dessinent (ticket #844 du privé). Elle ne décide rien : elle demande la route
  `relecture-des-contrats` (`atelier/sources/routes/src/accueil/relecture_des_contrats.rs`) et pose ce qu'elle rend ;
  phrases, chiffres, cases et choix sont ceux de la route, la mise en page est la sienne. De haut en bas :
  - le chapeau, une phrase ;
  - la réponse (`reponse`) : combien de contrats sont sous le minimum, ou qu'ils l'atteignent (`titre`), ce qui manque
    sur chacun (`manque`), en orange ce qui attend la personne (`attend`) et les fichiers dont elle parle et qui ne sont
    pas déposés (`sans_contrat`). Dans son coin, le témoin : rien quand c'est à jour, le signe d'attente tant que
    la page attend le moteur ;
  - le dépôt (`depot`) : glisser les contrats, ou cliquer pour les choisir ; une réponse qui demande seulement de les
    déposer est dite dans sa boîte, une seule pour les deux ;
  - « Vos contrats » (`contrats`) : une ligne par contrat, dans l'ordre de la route : sa marque (! sous le minimum, à
    faire, ou un fichier qui ne se lit pas ; ✓ au minimum ; – rien ne s'y compare, ou une convention qui ne se relit
    pas), le fichier, ce qui s'en lit (`dit` : les dates, l'employeur, le métier et la convention), chaque ligne de
    travail (`lignes` : sa phrase, et « Lire l'article », dans un nouvel onglet, sur `puppetpaie.fr/convention/`), ce
    que le contrat demande (`demande`), ses cases (`cases`), et « Retirer ». Une case qui se choisit (la convention, le
    métier) est une liste déroulante, son libellé dans sa première ligne ; une case qui se tape (une date, un prix) a
    son libellé au-dessus, et celui de la case avant elles. Ce qui s'y dit part dans la charge (`dits`, `prix`), sur la
    valeur que la route donne à la case (le contrat, le travail), et la route relit. En dessous, dans un cadre
    (`deplacement`), ce que la convention doit en déplacement (ticket #845) : la chambre, chaque repas, le voyage, chacun
    avec son montant et son article, puis quand et comment ils se paient ; rien n'y est réclamé. Un contrat que la route n'a pas
    encore lu dit « lecture… » ;
  - « Avancé » (`avance`), replié : pour chaque métier des contrats, ce que sa convention lui fixe, tel que la route
    `convention-du-metier` le dit (la même aide que la bulle « i » du logiciel), l'argent d'abord : chaque rubrique, ce
    que la convention fixe à tout le personnel, chaque annexe et son minimum, puis chacune de ses règles, avec un lien
    par passage qu'elle cite ; les autres annexes, repliées.
- Le moteur : le worker de la démo (`/demo/moteur.js`), avec les deux mêmes fichiers (`/demo/onglet.wasm.gz`,
  `/demo/demo.tar.gz`), sans relais ni cadre, comme la page des droits : la page tient le bout du port où elle demande
  `/api/relecture-des-contrats`, et fait poser les contrats déposés dans le dossier que le dépôt nomme (`dossier`,
  `/demo/mes-contrats`, le message `poser` du worker). La première demande part dès que le moteur est prêt.
- **Les contrats en image** (une photo JPEG ou PNG, un scan, un PDF sans texte) : la route les dit (`sur_image`, leur
  nombre de pages) ; la page en reconnaît les mots dans l'onglet par la reconnaissance du site, la même que la page des
  droits (`/droits/reconnaissance.js`, et ses fichiers sous `/droits/ocr/` : `droits/LISEZ-MOI.md`), et les envoie
  tels quels à la route (`lu_sur_image`, le même type que celui de `droits-des-pieces`), qui les range en lignes, de haut
  en bas puis de gauche à droite, et les lit comme le texte d'un PDF. Pendant la reconnaissance, la ligne du contrat dit
  « lecture… » et le témoin se voit. Rien ne s'en garde ailleurs que dans l'onglet.
- « Un problème, une idée ? » : la boîte du logiciel, telle que la page des droits la porte (`droits/LISEZ-MOI.md`) ;
  la page prend ses fichiers là où le déploiement les pose, sous `/droits/logiciel/`.

## Ce que le serveur doit servir sous `/contrat/`

La même politique que `/droits/` : celle du site, plus `'wasm-unsafe-eval'` et `connect-src` pour le worker du moteur
(et l'envoi au filet), `style-src 'self'` et `img-src data:` pour la boîte « Un problème, une idée ? ». Elle suffit à
la reconnaissance, comme sous `/droits/` : ses deux workers sont des fichiers du site chargés par leur adresse
(`script-src 'self'`, faute de `worker-src` ; aucun `blob:`), son moteur se compile par `'wasm-unsafe-eval'`, le
modèle se télécharge par `connect-src 'self'`. Pas de cadre.

```
default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' data:; connect-src 'self' https://filet.puppetpaie.fr; base-uri 'none'; form-action 'none'; frame-ancestors 'none'
```

Le cache : comme le site (`expires -1`). Un `add_header` posé dans un `location /contrat/` de nginx annule ceux du
`server` : ce bloc redit les en-têtes de sécurité du site, comme celui de `/droits/`.
