# La page des droits d'un intermittent

Le site puppetpaie.fr l'héberge sous `https://puppetpaie.fr/droits/` : son déploiement prend ce dossier sur `main`
(sans ce fichier). L'accueil y mène. Un intermittent y dépose ses bulletins de paie (de
tous ses employeurs) ou remplit ses paies, et voit d'abord s'il a ses heures (en vert) et son allocation, ou ce qui
lui manque et jusqu'à quand. Tout se calcule dans le navigateur ; la page ne garde rien ailleurs que dans cet onglet :
recharger la page reprend ce qui est saisi et déposé, fermer l'onglet efface tout.

- `index.html` (le style y est, sauf celui de la boîte « Un problème, une idée ? », `logiciel/filet.css`) et
  `droits.js` : la page, telle que la maquette de Léandre du 04/12/2026 la dessine. Elle ne décide rien : elle demande
  la route `droits-des-pieces` (`atelier/sources/routes/src/accueil/droits_des_pieces.rs`) et pose son écran bloc par
  bloc, dans l'ordre où la route le rend (`ecran`) ; phrases, états et gestes sont ceux de la route, la mise en page
  est la sienne. De haut en bas :
  - le chapeau, une phrase ;
  - ce qu'on cherche (`cherche`, une case de la charge, dessinée en deux boutons ; Léandre, 26/12/2026 : « ça devrait être un
    choix au début ») : « Chômage », où la page s'ouvre, ou « Maladie, maternité ». Chacun a sa réponse et ses blocs ; les
    paies et les arrêts sont les mêmes, et ce qui est saisi pour l'un se garde pendant qu'on lit l'autre ;
  - la réponse (`reponse`), haute de ce qu'elle dit : quand elle demande seulement de déposer ses bulletins, sa phrase
    est dans la boîte pointillée du dépôt, une seule boîte pour les deux ; sinon la sienne, en tête : il manque des
    heures, combien, en petit les heures faites sur le seuil et jusqu'à quand, et la barre de la part faite (`part`) ; les heures sont là, en vert, avec l'annexe et l'allocation.
    Avec une date anniversaire, la période remonte de 30 jours en 30 jours (42 h de plus chaque fois) quand les 12
    mois ne suffisent pas, et la réponse dit ses jours et les heures exigées, ou qu'en remontant il en manque encore ;
    ces phrases sont celles de la route. Quand des paies ne sont pas comptées faute d'une valeur, une ligne orange le
    dit dessous (`attend`). Son « i » ouvre dessous le calcul, une ligne par étape, et ses textes ; tout « i » de la page fait
    de même (la date anniversaire, les jours payés par France Travail). Pendant une lecture de pièces (la maquette de Léandre du 06/12/2026), à la place de cette ligne et
    sous un trait fin, la lecture en cours : « Lecture de vos pièces en cours », puis ses étapes, chacune sa coche
    verte faite, le signe d'attente en cours, un point gris à venir : « Ouverture des fichiers : 115 pièces » (les
    fichiers déposés, zips ouverts), « Tri : 75 pièces lues, 40 scannées à lire » (les pièces que la route rend, et
    celles qu'elle dit `sur_image`), « Lecture des pièces scannées : 12 sur 40 » et sa barre (les pages reconnues sur
    les pages que la route donne), « Calcul ». « Compter quand même » lance « Lecture de la pièce en
    cours », le nom de la pièce, la lecture de ses pages si la route la dit en image, puis le calcul ; un calcul sans
    pièce à lire (une case changée) ne montre que le signe d'attente, dans le coin de la boîte, et seulement s'il dure. Pendant la lecture, le compteur peut bouger,
    rien d'orange n'arrive, et le reste de l'écran ne se redessine pas : il se redessine d'un coup quand elle finit, et
    la lecture laisse sa place à `attend`. Une lecture appelle la route, reconnaît toutes les images qu'elle dit
    l'une après l'autre sans la rappeler entre deux, puis l'appelle encore (les mots d'une image ne changent pas
    quelles pièces sont en image : un tour suffit) ;
  - tant qu'aucune pièce n'est déposée, le dépôt vient avant les paies (la route le range ainsi) ;
  - « Vos paies » (`paies`) : sur un grand écran un tableau, sur un téléphone une ligne par paie (« 30/09 · 220 h ·
    Technicien · 4 600 € »), qu'un toucher ouvre en carte, chaque valeur son libellé au-dessus, et « + une paie » qui ouvre
    la ligne vide ; les lignes prévues s'y saisissent (une ligne vide attend en bas ; leur
    nature dans une liste déroulante, vide tant qu'on ne l'a pas choisie) ; une paie des pièces qui se corrige
    porte « Modifier », qui ouvre la fin sous sa colonne et une petite grille où chaque case a son libellé (cachets,
    heures, brut au centime) ; une date se tape au clavier sur un ordinateur (dans le tableau, le jour et le mois seuls
    suffisent : la route y met l'année qui la place dans les 12 mois qui finissent à la date anniversaire, ou
    aujourd'hui, et la page montre la date entière qu'elle rend, `completees`), et
    ouvre le calendrier sur un écran tactile (refermé sans date, le toucher suivant ouvre le clavier de chiffres) ; sous le tableau, « + un arrêt, un congé » (`periodes`) ouvre une
    rangée : « Quoi » (la liste fermée que la route déclare), « Du », « Au », « Retirer », et dessous ce qu'elle compte,
    la phrase de la route (`periodes_dit` : « compte 600 h (5 h par jour) », « allonge la période de 30 jours », ou
    pourquoi elle ne compte pas) ; ce qu'on y a dit se garde au rechargement, comme les lignes prévues ;
  - la date anniversaire, puis le dépôt, puis « Vos pièces » (`pieces`). Déposer un zip, c'est déposer ses fichiers : la page l'ouvre et pose
    chacun sous son nom, sans ses dossiers, comme s'il avait été glissé seul (un zip dedans de même, sur quatre
    niveaux), sans ce que le Mac ou Windows y ajoutent seuls ; un zip qu'elle n'ouvre pas (chiffré, ZIP64, abîmé, une
    entrée dont le CRC ne correspond pas…) se pose tel quel, et la route dit ce qu'elle en sait. Une ligne par pièce, de la plus récente à la plus ancienne (l'ordre de la route) : sa marque (✓ lue, ! à faire, – non prise), son
    nom, la phrase de la route, « Remplir à la main » quand la route l'offre, « Retirer ». Sur un ordinateur, des
    fichiers glissés au-dessus de la page font de toute la fenêtre la zone de dépôt (« Lâchez vos pièces », « n'importe
    où dans la page ») : lâchés n'importe où, ils s'ajoutent comme par la zone, où l'on clique pour choisir. Sous un bulletin déposé dont une paie est sous le minimum de sa convention, sur fond
    ambre, la phrase de la route (`minimums` : « Sous le minimum de la convention : 98,70 € le cachet (artiste
    musicien, convention 3090) ») et son lien « ▸ l'article », qui ouvre `puppetpaie.fr/convention/` à l'article
    dans un nouvel onglet (la même adresse que la bulle « i » du logiciel). Quand le bulletin ne permet pas de comparer
    (une convention sans grille, un emploi que la grille ne nomme pas, un palier qui dépend d'un fait absent), la page
    ne dit rien, et le moteur note un incident pour l'éditeur (la convention, l'emploi imprimé, la rubrique, ce qui a
    manqué ; ni nom, ni NIR, ni montant) et l'envoie par l'envoi de la démo. Quand aucune n'a rien à faire ni de paie
    sous le minimum, la liste se replie (« 9 pièces lues ▸ voir la liste », sa marque dite par la route) ;
  - « ▸ Avancé » (`avance`), replié : ce que la route y range (l'allocation visée, l'année de chômage et ses
    graphiques, ce que coûte le travail à l'employeur, les dates d'embauche, et ce que dit chaque pièce, avec les bouts d'image à vérifier), dessiné comme le reste. Rien
    de cela ne se montre hors d'« Avancé ».
  - pour qui cherche « Maladie, maternité » (tickets 728 et 843) : la réponse dit le droit, « 16,00 € par jour, 44 jours »
    et le net, ou pourquoi rien n'est payé, ou ce qu'il reste à dire ; puis « Votre arrêt » (`arret` : la case des arrêts et
    congés, une rangée ouverte ; le dernier commencé compte, s'il y en a plusieurs), les jours payés par France Travail,
    dont le « i » dit les mois de l'attestation à demander, le dépôt, et les paies de l'année d'avant l'arrêt. Le calcul est
    celui du moteur (`droit::maladie`, `droit::maternite`, sur les textes de
    `atelier/reference/sources/ij-maternite-intermittents/`) ; la page ne calcule rien.
  - « Ce que coûte votre travail à l'employeur » (`cout`), seulement quand chaque paie des 12 mois dit son coût sur son
    bulletin (le total versé par l'employeur, sinon le brut et les cotisations patronales imprimées ; une attestation
    employeur, une image ou une ligne prévue ne le disent pas, et le bloc n'existe pas) : la phrase de ce que le calcul
    suppose, puis trois graphiques, le coude (l'allocation par jour), la balance (ce que l'employeur dépense face au
    net, aux congés et au chômage) et le prochain euro (ce que 100 € de plus rapportent), chacun avec la phrase que la
    route dit du point choisi. La route rend les points (le même travail payé de moins en plus) et toutes les phrases ;
    le point bleu est celui des bulletins, et toucher un graphique puis glisser choisit le point rendu le plus proche,
    le même pour les trois. La page ne calcule rien.
- « Remplir à la main » : sur tout l'écran d'un téléphone (une grande fenêtre sur un ordinateur), en haut la pièce
  déposée telle quelle, chaque page dessinée (pdf.js pour un PDF, le navigateur pour une photo), qui défile et qu'un
  toucher agrandit ; en bas, fixes, ce que les pièces en disent déjà (`dit` : l'employeur, la fin, la nature), les
  cases que la route nomme (`parties`), « Enregistrer » et « Annuler ». Enregistrer pose la paie dans la case des
  corrections (`corrections`), remplie de ce que la route dit (`valeur`), comme « Modifier » dans les paies : un seul
  chemin, et la route recalcule ; la pièce passe à ✓.
- `premier-ecran.json` : ce que la route rend sans charge (le choix, la réponse vide, le dépôt, le tableau vide, les arrêts et congés, la date anniversaire), le dossier du dépôt à `null`. La page le pose dès l'ouverture, avec les mêmes fonctions que toute
  réponse, pendant que le moteur se charge : on y tape, on y dépose, on y ajoute des lignes. Un test de structure le
  tient égal à la route (`moteur/tests/fichiers/structure.rs`) : la route changée, il se recopie. Le moteur prêt, la
  page fait le premier calcul seule, et ensuite tout se recalcule seul.
- Le moteur : le worker de la démo (`/demo/moteur.js`), avec les deux mêmes fichiers (`/demo/onglet.wasm.gz`,
  `/demo/demo.tar.gz`), sans relais ni cadre : la page tient elle-même le bout du port où elle demande
  `/api/droits-des-pieces`, et fait poser les bulletins déposés dans le dossier que le dépôt nomme (`dossier`, le
  message `poser` du worker). Elle s'ouvre tout de suite ; le moteur se charge derrière, et le premier calcul part
  dès qu'il est prêt. Un envoi au filet, s'il y en a, est celui de la démo (l'import `poster` du worker).
- **Les pièces en image** (un PDF scanné, une photo JPEG ou PNG d'un bulletin ou d'une AEM ; et un PDF dont le texte ne
  fait lire aucune pièce, comme une AEM imprimée dont seules les valeurs sont du texte, les intitulés étant dans l'image
  du formulaire) : la route les dit (`sur_image`, leur nombre de pages) ; la page en reconnaît les mots dans l'onglet,
  sur la page dessinée entière (pdf.js dessine l'image et le texte), comme elle rendrait une image, et les envoie tels
  quels à la route (`lu_sur_image` : la taille de chaque page en pixels, chaque mot et sa boîte), qui seule les lit,
  comme une AEM (`aem_lu::lire_sur_image` : chaque valeur par l'intitulé du formulaire qui la porte) ou un bulletin, et
  dit chaque valeur sûre, à vérifier ou absente (`droits_des_pieces.rs`, `page_de_l_image`) ; la page n'en tire rien.
  Une page lue sur une image ne remplace jamais une pièce à texte (certificat, AEM, bulletin) aux mêmes dates : le
  contrat de la pièce à texte compte, et l'écart se dit comme entre deux pièces (`retenues`).
  Pour un PDF à texte, la route lit un seul jeu de mots : ceux du texte de la page, placés sur l'image reconnue, et les
  mots reconnus que le texte ne recouvre pas (les intitulés du formulaire) (`avec_son_texte`).
  Un PDF dont l'image ne dit rien non plus n'est pas pris en compte, comme un document que rien ne reconnaît. Un PDF
  fait (sa date de création ou de modification) avant le premier jour qu'une paie peut atteindre pour compter (avec une
  date anniversaire, le lendemain de la fin du contrat qui a ouvert le droit précédent ; sinon, le début de la période
  qui finit à la dernière paie entière que les pièces à texte attestent ; pour une indemnité, le premier des mois dont
  le salaire compte, et aucun tant que l'arrêt n'est pas dit) n'est pas dit `sur_image` : la page ne le lit pas, et sa ligne dit qu'il est trop ancien. Elle
  garde l'image de chaque page, réduite de moitié, dans l'onglet : pour chaque valeur que la route dit à vérifier
  (`a_verifier`, sous « Avancé », dans ce que dit chaque pièce : la page et la boîte en pixels), elle en découpe le
  bout et le montre, avec ce qui est lu et la question. Dans le tableau des paies, une paie lue sur une image porte
  « Modifier » (`corrige` de sa rangée) : la page pose sa rangée dans la case des corrections, remplie de ce que la
  route dit lu, et les cases que la route dit de sa rangée (`corrige.parties` : ses jours aussi, sous ses heures, avec
  leur libellé) s'y saisissent comme celles d'une ligne prévue ; la croix la referme. La case des corrections est
  toujours dans les paies (`corrections`), comme celle des lignes prévues : ce qu'on y a dit se garde au rechargement,
  même pendant qu'une lecture est en cours.
  Pendant la reconnaissance (quelques secondes par page), la case de la réponse dit, sous le compteur, la lecture des
  pièces scannées et sa barre, page par page ; la liste des pièces ne se redessine qu'à la fin. Les fichiers de la
  reconnaissance sont sous `ocr/`, servis par le site, et ne se chargent qu'à la première pièce en image ; rien ne
  s'en garde ailleurs que dans l'onglet (ni cache, ni IndexedDB : `cacheMethod: "none"`). Le logiciel
  (`logiciel/interface/`) n'en a pas.
- « Un problème, une idée ? » (le bouton du bas, qui arrive avec le moteur) : **la boîte du logiciel elle-même**,
  `logiciel/interface/js/filet.js`, avec ce qu'elle prend comme sur l'accueil des compagnies (`montrer.js`,
  `boites.js`, `dates.js`, `calendrier.js`, `avance.js`), son style (`filet.css`) et son outil de capture
  (`html2canvas.min.js`). Aucune copie dans Git : le déploiement les prend dans `demo.tar.gz` (l'installation que le
  moteur déballe, donc de la même publication que lui) et les pose sous `droits/logiciel/` (la liste ci-dessous). La
  page donne à la boîte ce que l'accueil lui donne : `CATALOGUE` (vide), `ETAT` (`null`), `MOTS` (les mots communs, que la route `mots-de-la-page` rend), `api` (la route, par le
  port du worker), `dire` (l'avis de la page), le voile et la boîte (`#voile`, `#boite`) et leur style. Les routes
  (`signalements`, `signalement-apercu`, `signalement-envoyer`) sont servies sans compagnie ; dans l'onglet, le
  message part sur place, et la boîte ne promet ni réponse ni renvoi (la démo en ligne : `routes::filet`,
  `ecran_du_message`).

## Ce que le déploiement pose sous `/droits/logiciel/`

Pris dans `demo.tar.gz` (la Release, comme `/demo/`), sous `./logiciel/interface/`, posés tels quels (la page d'un
contrat, `/contrat/`, prend les mêmes, à cette place) :

```
./logiciel/interface/filet.css               -> droits/logiciel/filet.css
./logiciel/interface/html2canvas.min.js      -> droits/logiciel/html2canvas.min.js
./logiciel/interface/js/montrer.js           -> droits/logiciel/js/montrer.js
./logiciel/interface/js/boites.js            -> droits/logiciel/js/boites.js
./logiciel/interface/js/dates.js             -> droits/logiciel/js/dates.js
./logiciel/interface/js/calendrier.js        -> droits/logiciel/js/calendrier.js
./logiciel/interface/js/avance.js            -> droits/logiciel/js/avance.js
./logiciel/interface/js/filet.js             -> droits/logiciel/js/filet.js
```

## La reconnaissance des pièces en image, sous `ocr/`

Des fichiers tiers, tels que leurs paquets npm les livrent, posés dans Git (5,1 Mo) et servis par le site lui-même
(aucun CDN : la politique du site les refuse) :

```
tesseract.min.js, worker.min.js         tesseract.js 5.1.1, dist/ (Apache-2.0, LICENSE-tesseract.js.md)
tesseract-core-simd-lstm.js, .wasm      tesseract.js-core 5.1.1 : le moteur de Tesseract en WebAssembly, SIMD et LSTM
                                        seulement (Apache-2.0, LICENSE-tesseract.js-core.txt)
fra.traineddata.gz                      @tesseract.js-data/fra 1.0.0, 4.0.0_best_int/ : le modèle français (707 Ko)
pdf.min.js, pdf.worker.min.js           pdfjs-dist 3.11.174, build/ : dessiner la page d'un PDF scanné (Apache-2.0,
                                        LICENSE-pdf.js.txt)
```

Ce qui les charge et s'en sert est un seul fichier du site, `reconnaissance.js` (`Reconnaissance.chaquePage`,
`Reconnaissance.reconnaitre`), que cette page et celle d'un contrat (`/contrat/`) chargent toutes deux ; il les trouve
sous `ocr/`, à côté de lui. Ce qu'il leur donne : des chemins du site (`workerPath`, `corePath`,
`langPath`, `workerSrc`), le worker de tesseract chargé par son adresse et non par un `blob:` (`workerBlobURL: false`),
pas de cache (`cacheMethod: "none"`), pdf.js sans `eval` (`isEvalSupported: false`), la page entière en blocs
(`tessedit_pageseg_mode` 3 : sinon les en-têtes du tableau d'un bulletin se perdent). Un navigateur sans WebAssembly
SIMD ne lit pas les images : la page le dit, et la pièce ne compte pas.

**La feuille se remet droite avant d'être lue** (`redressee`, ticket #1116 : le lecteur de la route tient la largeur de
l'image pour celle de la feuille et ses lignes pour droites, et une photo de travers, ou avec la table autour, ne se
lisait pas). Dans l'ordre, dans l'onglet et sans fichier de plus :

- les quatre bords de la feuille se repèrent par sa couleur (le papier est gris ou blanc, même à l'ombre), puis par sa
  clarté, et elle revient à plat, en A4. Une feuille qui touche le bord de
  l'image n'est entière que si elle a les proportions d'une feuille A4 : coupée, elle ne se remet pas à plat ;
- l'image tourne de l'angle de ses lignes de texte, d'un quart de tour de plus si elle est couchée ;
- l'ombre s'éclaircit, quand un coin de la feuille reçoit moins de la moitié de la lumière d'un autre, et des lignes courbes (un papier qui gondole) se déploient ;
- une page qui se lit mal se relit retournée ; un mot coupé par le bord de l'image ne se lit pas.

Une page de PDF qui porte du texte reste telle quelle : la route pose ce texte sur l'image, à sa place dans la page.
Restent hors de portée : un reflet ou un flou qui efface des chiffres, une photo en gris ou presque noire autour de la
feuille, une feuille prise de trop loin ou presque à l'horizontale, d'autres papiers posés contre elle. Un seul chiffre
mal lu là où le lecteur en a besoin suffit à écarter la pièce : la page le dit, et la paie se saisit à la main.

La politique de `/droits/` (ci-dessous) suffit telle quelle : les deux workers sont des fichiers du site
(`script-src 'self'`, faute de `worker-src`), le moteur de Tesseract se compile par `'wasm-unsafe-eval'`, le modèle se
télécharge par `connect-src 'self'`. Rien ne change sur le serveur. Le `.wasm` gagne à être servi en
`application/wasm` (le `mime.types` de nginx le fait) : sinon le moteur se compile quand même, plus lentement.

## Ce que le serveur doit servir sous `/droits/`

La politique de sécurité du chemin `/droits/` : celle du site, plus `'wasm-unsafe-eval'` et `connect-src`, pour le
worker du moteur qu'elle lance (un navigateur qui donne au worker la politique de la page qui le crée en a besoin ici ;
un autre lui donne celle de `/demo/moteur.js`, qui les a déjà). Pour la boîte « Un problème, une idée ? » :
`style-src 'self'` (sa feuille, `logiciel/filet.css`) et `img-src data:` (les vignettes des captures, que la boîte
montre en `data:`). Pas de cadre : ni `frame-src`, ni relais.

```
default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' data:; connect-src 'self' https://filet.puppetpaie.fr; base-uri 'none'; form-action 'none'; frame-ancestors 'none'
```

Le cache : comme le site (`expires -1`). Un `add_header` posé dans un `location /droits/` de nginx annule ceux du
`server` : ce bloc redit les en-têtes de sécurité du site, comme celui de `/demo/`.
