# Faire tourner le code, vérifier avant une fusion, publier

La règle (quoi vérifier, et quand) est dans `AGENTS.md`, « La preuve d'un lot ». Cette page donne les commandes : elle se
lit quand on compile, qu'on teste, ou que Léandre s'apprête à fusionner.

## Faire tourner le code dans le conteneur, et les tests

**Rust est celui de GitHub : le dernier stable** (Léandre, 18/12/2026 : « Pourquoi on prendrait pas toujours la
version à jour plutôt »). Le 18/12, le conteneur, resté en 1.97, n'a pas vu une remarque que GitHub, en 1.100, a
refusée : « Publier » s'est arrêté. Avant toute compilation d'une séance : `rustup update stable && rustup default
stable`, puis `rustup target add wasm32-wasip1 x86_64-pc-windows-gnu`.

**Aucun programme compilé n'est rangé dans le dépôt** (Léandre, 27/12/2026 : « Ça éviterait de remplir le dépôt de
poubelle »). On se sert de deux programmes :

- **celui des tests** (`cargo build --profile essais -p atelier`, dans la cible de l'atelier : `essais/moteur-atelier`), pour
  jouer le code du jour ;
- **celui des compagnies**, pour reproduire un cas sans rien compiler, en quelques secondes :

```bash
V=$(gh api repos/LeandreSimioni/Puppetpaie/releases/latest --jq .tag_name)
curl -sSLo l.zip https://github.com/LeandreSimioni/Puppetpaie/releases/latest/download/puppetpaie-${V#v}-linux.zip && unzip -q l.zip
echo '{"route":"…","charge":{…}}' | PUPPETPAIE_ESSAIS_HORS_RESEAU=1 PUPPETPAIE_CODE=donnees linux/moteur route --racine <copie d'une fictive> --date AAAA-MM-JJ
```

**Rejouer une fictive** : `moteur-atelier scenario rejouer <dossier de la fictive> <installation
neuve> [--jusqu-au AAAA-MM-JJ]` (le dossier, pas son `gestes.jsonl`) ; la compagnie rejouée est dans
`<installation>/fictives/ajoutee-…`, avec son journal. `scenario livrer` rend la fictive telle qu'elle se publie : sans
journal des incidents. `PUPPETPAIE_INCIDENTS=<dossier>` déplace le journal des incidents dans
`<dossier>/incidents.json`.

**Une PR dont la suite est rouge ne se fusionne pas.** La suite complète (`cargo test --profile essais
--no-fail-fast --workspace --exclude atelier --exclude onglet`, dans `atelier/sources`) se lance **une fois, par l'orchestrateur, quand Léandre s'apprête à fusionner**, en arrière-plan ; à l'arrivée d'un
lot, il ne lance que les tests des crates que le lot touche (`-p <crate>` ; dans `moteur`, le binaire concerné :
`-p moteur --test routes`, `--test rejeu`…). **Après la suite, un test se relance par son nom avec les mots de
la suite** (`--workspace --exclude atelier --exclude onglet --test rejeu -- <son nom>`) : elle a déjà tout compilé. Avec
`-p moteur`, une bibliothèque commune (`syn`) prend d'autres options et les treize crates se recompilent. Avant, `rm -rf "${CARGO_TARGET_DIR:-target}/tmp"` (les dossiers de travail
des tests, ~3 Go). **À ce moment aussi, la cible Windows se vérifie**, celle que les compagnies reçoivent :
`cargo check --locked --target x86_64-pc-windows-gnu --manifest-path moteur/Cargo.toml`, puis celui de
`fenetre/Cargo.toml` (dans un conteneur neuf : `rustup target add x86_64-pc-windows-gnu` et le paquet
`gcc-mingw-w64-x86-64`) ; le flux « Tests » le fait aussi (son passage `windows`), après chaque fusion sur `main` ou
lancé à la main : un rouge sur `main` dit au suivant que rien n'est vert, et se corrige par une PR avant de publier. **Et la cible du
navigateur**, celle de la démo : `cargo check --locked --target wasm32-wasip1 --manifest-path moteur/Cargo.toml`, puis
celui d'`onglet/Cargo.toml` (dans
un conteneur neuf : `rustup target add wasm32-wasip1` ; le C de `ring` passe par le `clang` du système) ; le flux
« Tests » le fait aussi (son passage `navigateur`). **Et chaque route se clique**, en quinze secondes, avec le programme
des tests : `PUPPETPAIE_ATELIER=<moteur-atelier> node atelier/outils/garde/cliquable.js <dossier neuf>` parcourt la vraie
fenêtre comme une personne (l'accueil, le « + », chaque place d'une fictive) ; tout ce qui s'y voit doit recevoir le clic,
et chaque route qui a une place doit s'y trouver (le 11/12/2026, un voile couvrait les choix du « + ») ; le flux « Tests »
le refait (son passage `fenetre`). **Et chaque bouton va jusqu'au bout** (Léandre, 15/12/2026 : « on peut pas verifier tous
les boutons ? »), avec le même binaire : `PUPPETPAIE_ATELIER=<moteur-atelier> node atelier/outils/garde/tout-cliquer.js
<dossier neuf>` clique, sur une copie du Fil de Fer, chaque bouton de chaque place, ouvre ses replis et ses cartes, valide
chaque boîte pré-remplie et le fichier qu'elle écrit ; un geste de la fenêtre qu'elle ne sait pas lire, un refus d'une
classe de faute, une erreur de la page ou une boîte qui ne se ferme pas sont des fautes (le 14/12/2026, « Préparer les
virements » montrait une erreur de plomberie, #938) ; et ce que chaque clic ouvre, il le ferme et le redemande par la
ligne de commande : le même écran revient, mot pour mot, sinon c'est une faute ; ce qu'une route envoie (un texte, un nombre, une date, un oui ou non) et que la
page n'emploie jamais en est une aussi (`jamais-lus.js`) : il s'ôte du moteur ; le passage `fenetre` le refait aussi. **Et des vies de compagnie au hasard**
(Léandre, 23/12/2026, après une compagnie qu'un calcul sans fin fermait) : `PUPPETPAIE_ATELIER=<moteur-atelier> node
atelier/outils/garde/vies.js <dossier neuf>` joue pendant une minute, sur des copies du Fil de Fer, des gestes tirés au
sort ; le logiciel ne se ferme jamais et aucun calcul ne tourne en rond ; la graine qu'il dit refait les mêmes vies ; le
passage `fenetre` le refait aussi. **Et la démo s'ouvre**
(Léandre, 17/12/2026 : « Pourquoi on est pas capable de faire un truc fonctionnel », la démo publiée s'arrêtait dès
l'accueil et seule sa compilation était vérifiée) : `node atelier/outils/garde/demo.js <dossier>`, où le dossier porte
`onglet.wasm.gz`, `demo.tar.gz` et les archives des fictives (`atelier/site/demo/LISEZ-MOI.md` dit comment les
faire), ouvre la démo dans Chromium puis dans Firefox, entre dans le Fil de Fer et ouvre chaque onglet ; « Publier » le refait avant
que la démo ne parte, et une démo qui ne s'ouvre pas ne remplace pas celle du site. **Et ce qui part s'ouvre** (Léandre, 17/12/2026 : « il vaut mieux une version précédente qu'une nouvelle version qui s'ouvre pas » ; le moteur et la fenêtre Linux publiés depuis au moins le 05/12 jusqu’à la 2026.12.17 exigent la glibc d’Ubuntu 26.04 et ne démarrent sur aucune Ubuntu 24.04) : `node atelier/outils/garde/installations.js <dossier>` pose chaque installation comme une compagnie la pose (l'installeur sans clic sous Windows, l'archive décompressée ailleurs), lui fait servir l'accueil, ouvre chaque fictive livrée, et, sous Windows, lance la fenêtre et la regarde tenir ; « Publier » le joue sur un Windows (`essayer-windows`) et sur l'Ubuntu qui compile Linux (24.04, pas la dernière), et un rouge arrête tout avant la Release. **Et la mise à jour passe** : `node atelier/outils/garde/mise-a-jour.js <dépôt neuf> <installation d'avant.zip> <fictives d'avant.zip>` donne à l'installation Linux de la dernière Release, ses fictives ouvertes, ce qui vient d'être signé ; elle le reçoit, le vérifie, le contrôle et l'applique par son propre code, puis la neuve ouvre ses compagnies ; « Publier » le joue (`essayer-maj`) entre la signature et la Release. **Toute compilation et tout test de l'orchestrateur se lancent en arrière-plan**, sans exception
(Léandre : « en tant qu'orchestrateur, il faut que tu sois disponible ») : il attend leur fin en parlant avec Léandre.

- **On compile peu** (Léandre : « on code et après on compile », pas « tout le temps parce qu'on peut ») : pendant le lot,
  `cargo check` seulement ; le lot relu, une fois, ce qu'il touche ; après une correction, seul ce
  qui était rouge se relance. Une référence déjà fabriquée ne se refait pas.
- **Le nombre de tests ne monte pas** : un test par règle d'un texte déposé, un par bug réel échappé, un rejeu par
  fictive ; **les tests de structure sont les bienvenus** ; un test qui fige un détail ne s'écrit pas. Les tests
  éprouvent des fonctionnements d'ensemble, ils ne rattrapent pas les erreurs des agents. Un test monte sa
  propre compagnie (`outils::dossier_de_test`).
- **Aucun test ne sort de la machine** : gardé par `moteur/tests/fichiers/garde_reseau.rs`.
- **Les textes** (la crate `textes`, son petit programme `textes`, jamais livré : le relevé des lois et des conventions,
  leur veille, le garde avant commit) se compilent seuls (`cargo build --profile essais -p textes`) : le garde en a besoin
  avant le premier commit d'une séance, et GitHub les refait dans ses flux. Leurs tests passent avec la suite.
- **L'atelier** (la crate `atelier`, son programme `moteur-atelier`, jamais livré : les outils, les scénarios du banc) est
  hors de `default-members`. Il allume la feature `atelier` de ce qu'il prend, donc il se construit et se teste dans sa
  propre cible (`<cible>-atelier`, `-p atelier`) ; ce qui est sous `#[cfg(feature = "atelier")]` y compile sans
  avertissement. À son lancement, il compare l'empreinte des sources qu'il porte à celle des sources présentes
  (`atelier::fraicheur`) et dit « ATTENTION » s'il date d'avant elles ; ce qu'il rejoue alors ne prouve rien.

## L'ordre d'une compilation

Léandre, 27/12/2026 : « Je déteste quand on est en train de compiler des trucs qui ensuite vont être faux et qu'on attend
30 minutes ». D'abord les tests du lot, par leur nom ; verts, la suite, en même temps que les types de Windows et du
navigateur ; puis l'atelier, dont `cargo test --profile essais -p atelier` fait aussi le programme qui joue le lot.
**La finition des programmes livrés (`--release`) ne se fait jamais ici** : elle ne trouve pas d'erreur, et « Publier » la fait.

## Une refonte du calcul : la comparaison au centime

Seulement quand un chantier refait le calcul ou les déclarations (pas pour un lot ordinaire, que le rejeu tient) : toutes les
fictives se rejouent avec le moteur d'avant le chantier, gardé hors du code, et avec le neuf ; les paies se comparent au
centime, les DSN octet par octet, et un écart arrête tout. On relève aussi les compteurs et les budgets de chaque geste.

## Publier une version

Depuis GitHub seulement (`journal/methodes/PUBLIER.md` du privé) : suite verte, PR sur `main`, Léandre fusionne ; le
numéro est la date. **Le rythme est à Léandre : lui seul lance « Publier »**, sans rien remplir (Léandre, 28/11/2026 :
« je veux publier simple ») : les notes sont les titres des PR fusionnées depuis la dernière Release ; **Léandre approuve** (environnement `publication`), le moteur signe avec la clé de GitHub.
La forme de l'archive de mise à jour (`compagnie/src/maj.rs`) **est un contrat avec toutes les installations
posées et ne change plus**. Le manifeste publié (`derniere.json`) non plus : une installation le lit en strict, avec la
forme de sa version, et une clé de plus la couperait des mises à jour ; ce qui est neuf va dans l'archive. Un besoin
contraire se présente d'abord à Léandre, expliqué. Jamais pendant que l'interface tourne ; jamais republier un numéro.
