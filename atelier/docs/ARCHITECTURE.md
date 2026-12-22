# Architecture

Ce fichier fait foi pour l'architecture : il dit comment le logiciel est fait, et pourquoi. Ce qui change l'architecture
le change dans le même commit.

## Le corps et ses portes

**Tout est en Rust**, et le logiciel est un corps solide sous une peau solide, percée de quelques portes seulement : les
routes (la page comme la ligne de commande), les fichiers, les imports. À la porte, on choisit ce qui entre ; partout ailleurs, rien
n'entre. Ce qui passe la porte est lu **une fois** et devient un type Rust ; dedans ne circulent que des types. **Une
route est une porte pour ce qui entre, pas pour ce qui s'ouvre** : sa charge et sa réponse sont des formes dont les champs
portent les types des notions (une grandeur y est sa grandeur, qui s'écrit elle-même) ; une grandeur ne s'ouvre en nombre
nu qu'à l'écriture ou la lecture d'un fichier ou d'une norme (« Le glossaire », la règle du typage).

- **Une donnée lue est une forme, déclarée une fois.** Fichier, barème, charge ou réponse d'une route : une structure
  `serde` (`deny_unknown_fields`), lue par `socle::forme`, écrite par `socle::ecriture`. Le JSON brut ne se touche
  qu'au bord, ces deux modules : tout autre passe par eux (la charge et la réponse d'une route y sont un
  `socle::forme::Objet`, qui ne se lit qu'en une forme ; le fichier d'un autre programme que le moteur complète, les réglages de l'appli Claude, est un `Objet` où il ne pose que son entrée, `Objet::poser_dans`, et garde le reste sans le lire ; le JSON ASCII s'écrit dans `socle::json_ascii`). Aucune lecture par clé
  texte, aucune clé libre, aucun repli (une donnée facultative absente est `None`, une donnée exigée absente se refuse),
  aucune erreur avalée. Les états impossibles ne s'écrivent pas : une nature de contrat est une `enum`
  (`droit::natures::NatureDeContrat`), dont `contrats-base.json` dit les propriétés ; un motif de recours ou de rupture
  et la modalité du temps de travail aussi (`droit::natures::MotifDeRecours`, `MotifDeRupture`,
  `ModaliteDuTempsDeTravail`), et le code d'une base assujettie (`droit::base_assujettie::BaseAssujettie`, que le
  barème nomme en `bloc78` et dont la déduction forfaitaire spécifique abat certaines), et celui d'une cotisation d'établissement (`droit::cotisation_etablissement::CotisationDEtablissement`,
  S21.G00.82.002 : l'OETH, la taxe d'apprentissage, la CSA), et la nature d'une déclaration
  (`droit::nature_declaration::NatureDeLaDeclaration`, S20.G00.05.001 : le fichier l'écrit, le journal des envois la
  garde par son code ; un signalement d'arrêt, `declarations::signalement::NatureSignalement`, n'en est que 04 ou 05),
  et son type (`droit::type_declaration::TypeDeLaDeclaration`, S20.G00.05.002, avec ses libellés) :
  chacune est la liste entière de sa rubrique dans la norme (`ListeDeLaNorme`), tenue aux
  listes relevées des versions livrées par un test de structure ; un code propre à une version le dit (`depuis`,
  `jusqu_a`), et la DSN ne l'écrit que dans un fichier de cette version (`dsn::Fichier::ecrire_code`, classe
  `HorsDeLaVersion`). Le fichier, lu contre elles, dit ceux que chaque nature permet. Une assiette du calcul aussi
  (`droit::assiette::Assiette`) : un barème la nomme (`base`, `base78`) et une assiette inconnue le refuse à sa lecture ;
  elle indexe les bases d'une paie, calculée, écrite ou importée ; ce qui est propre à une assiette (par rubrique de
  salaire, sa forme abattue) est une de ses propriétés.
- **La porte des tiers : les réponses de Google, les messages du client MCP.** On ne lit que des clés connues ; seule une
  réponse de Google, ou un message du client MCP (Claude, au serveur d'outils `routes::mcp`), peut porter en plus des clés qu'on ignore à la porte. Sa forme se déclare elle-même réponse d'un tiers
  (`impl socle::forme::ReponseDUnTiers`, à côté de sa structure, sans `deny_unknown_fields`) et ne se lit que par
  `socle::forme::lire_reponse_tiers` : stricte sur les clés qu'elle déclare (une clé exigée qui manque, ou d'un autre
  type, refuse la réponse) ; une clé que Google ajoute et qu'on ne lit pas n'est ni lue, ni gardée, ni transmise. Rien
  d'inconnu n'entre dans le logiciel. **Pourquoi** : Google ajoute des clés à ses réponses sans prévenir ; en strict, la
  connexion du compte ou le Drive tomberaient jusqu'à une nouvelle version. Ne l'empruntent que le jeton, l'erreur, le
  compte et le Drive (`envois::google`, `google_autorisation`, `drive`), et l'enveloppe d'un message MCP (`routes::mcp` :
  son protocole ajoute des clés au fil de ses versions ; la charge d'un outil reste celle de sa route, stricte). Nos propres formes et les retours de la norme
  (net-entreprises, Urssaf) restent stricts : un format de la norme ne change pas sans nouvelle version de la norme.
- **Pourquoi** : aucun calcul ne se demande si une case est vide ou mal écrite ; le compilateur oblige chaque calcul à
  traiter chaque cas, et suit chaque lecteur quand une forme change. Et la vitesse : avant, ouvrir une page prenait
  jusqu'à 5 s parce que la même carte se relisait 40 à 50 fois ; lue une fois à la porte, elle se passe ensuite en type
  (`socle::forme::partagee`, le journal lu une fois par geste : `envois::journal::lu`). C'est la structure qui fait la
  vitesse, pas Rust seul.
- **La peau protège la forme, les sources protègent le contenu** : chaque valeur livrée cite le texte déposé qui la
  fonde (« Les sources », `AGENTS.md`). Il faut les deux.

## Les garde-fous sont dans la structure

Un garde-fou écrit dans le code ou dans une consigne finit contourné (un agent au long contexte l'oublie) ; un
garde-fou que le compilateur ou un test de structure tient ne s'oublie pas. On ne garde donc une règle d'architecture
que par la structure :

- **Le verrou des dépendances** : `serde_json` n'est au `Cargo.toml` que du `socle`, la porte (`moteur` et `atelier`
  l'ont pour leurs essais ; `fabrique-pdf`, hors de l'espace, l'a aussi : à ranger, #419) ; une autre crate qui
  voudrait lire du JSON brut ne compile pas (`une_crate_ne_prend_qu_a_celles_du_dessous` le lit dans les `Cargo.toml`).
  `rust_decimal` n'est au `Cargo.toml` que du `socle`, essais compris, et le socle garde internes son décimal et ce qui
  le prend ou le rend (`num`, `d28`, `fraction`, `grandeurs::decimal`, `du_decimal`, les champs de `forme::Nombre` et `Court`) :
  hors du socle, écrire `Decimal` ou rouvrir une grandeur ne compile pas. Un trait scellé du socle interdit qu'on
  l'implémente, pas qu'on appelle ses méthodes par un générique (`B::du(a.en_decimal())` rouvrirait un montant en
  heures) : chaque méthode scellée (`grandeurs::Grandeur`, `texte::EnEuros`, `piece::Format`, `date::Unite`) exige un
  jeton que seul son module fabrique. `unsafe` le fabriquerait (`std::mem::zeroed`) : l'espace interdit `unsafe_code`,
  chaque racine le refuse (`#![forbid(unsafe_code)]`, qu'aucun `allow` ne lève : chaque bibliothèque, binaire, essai,
  exemple et script de construction de l'espace, sauf la bibliothèque du socle et celle de l'onglet ; la fenêtre et la
  fabrique, hors de l'espace, dans leur manifeste) ; seul `socle::systeme`, les
  appels au noyau de Windows et à l'hôte du navigateur, le lève, et c'est le seul endroit où un entier signé est imposé
  par l'extérieur. La crate `onglet` le lève aussi, à sa racine, pour le seul attribut de ses exports (`no_mangle`),
  sans aucun bloc `unsafe` : rien ne la prend.
- **L'ordre des crates** : chaque crate ne prend qu'à celles du dessous (« Les parties ») ; le calcul n'est que dans
  `engagement`.
- **Les pièces d'une fiche** : une case qu'un seul genre de calcul lit est rangée, dans le type, dans sa pièce
  (`droit::fiche::PieceFermee`), qui ne s'ouvre que par sa clé. Les cases d'un salarié au mois
  (`ChampsSalarie::permanent`), et celles de l'entreprise que seul son calcul lit (`ChampsEntreprise::permanent`), ne
  s'ouvrent que par `droit::natures::AuMois`, que seule la nature d'un engagement payé au mois donne : un calcul qui n'a
  pas cette nature en main ne les lit pas, il ne compile pas. « Au moins cinquante salariés »
  (`ChampsEntreprise::avec_permanents`) ne s'ouvre que par la case « emploie des permanents » cochée. Les cases du
  métier (l'échelon de la CCNEAC, le poste, l'artiste stagiaire, l'expérience de la 3241) ne s'ouvrent que par
  `droit::minima::ParLaGrille`, que seule une grille trouvée donne (`grille_au`, et la prime d'ancienneté d'un
  technicien de l'annexe I) ; la jauge de la salle de l'annexe I, sur la fiche Employeur, par cette clé et
  `AuMois` ensemble (`ChampsEntreprise::metier`). La représentation du personnel ne s'ouvre que par
  `droit::contexte::UnCsePossible`, que seul l'effectif donne quand un comité peut exister (`EffectifsParAnnee::cse`) ;
  l'exemption de la CASC-SVP, par `droit::fiche::ExemptionCasc`, que seuls cinquante salariés
  (`EffectifsParAnnee::cinquante`) et un CSE dit donnent. La reprise des cumuls de l'année (`ChampsSalarie::reprise`)
  ne s'ouvre que par `droit::fiche::RepriseDesCumuls`, que seule une paie reprise d'un ancien logiciel donne
  (`engagement::importe::PaieVersee::reprise_des_cumuls`). Cette clé-là n'est pas tenue par la structure : la paie
  reprise vit au-dessus de `droit`, la clé y a un constructeur public, et toute crate au-dessus de `droit` peut l'appeler ;
  c'est la relecture du diff qui le tient. Ce que la fiche
  montre s'en déduit (`routes::fiches::montres`) : la pièce d'un permanent, sur la fiche d'un salarié, par un de ses
  engagements payés au mois (`engagement::permanents::cle_du_salarie`) ; celle du métier, case par case, par la grille
  du métier de chacun de ses engagements ; celles de l'effectif, par lui ; la reprise des cumuls, par une paie reprise
  du salarié d'une année qu'un de ses engagements d'ici touche (`engagement::importe::reprise_des_cumuls_de`) ; une
  pièce qu'aucun engagement ni l'effectif ne peut ouvrir ne pose aucune question. Le fichier reste à plat ; la pièce d'une case se lit dans sa forme, jamais dans
  `champs-base.json`. Une case d'une pièce n'est pas un `droit::fiche::NomDeCase` : `fiche!` la déclare à part
  (`droit::fiche::CaseDePiece`) ; la mécanique de toutes les cases (la table, l'écriture datée) les nomme ensemble
  (`droit::fiche::CaseDeFiche`). Ce que le moteur garde d'une fiche pour lui seul est une mémoire de sa fiche datée
  (la section `memoires` de `fiche!`, un champ facultatif de la seule fiche datée) : ni une case ni une note, elle
  n'est ni dans la fiche à un jour (`au()`), ni dans la plate, ni dans `changer` ni dans `cases()` ; rien de ce qui lit
  une fiche ne la voit, et une saisie ne la pose pas. Une case retirée qu'une installation posée a pu écrire dans son
  fichier est une clé non lue de la fiche datée (la section `non_lues` de `fiche!`, une `socle::forme::NonLue`) : elle
  se lit et ne dit rien, pour que la compagnie s'ouvre après sa mise à jour ; elle ne se réécrit pas, et ni la plate ni
  une charge ne l'ont. **Les fiches d'une compagnie se lisent par `mur::lire_fiche_posee`**, le fichier d'une
  installation posée (`socle::forme::lire_fichier_pose_en_phrase`) : une valeur datée que le type de sa case ne lit plus
  est illisible (`Datee::illisible`), jamais vide : elle se garde et se réécrit telle quelle, la compagnie s'ouvre, et le
  logiciel la demande (la route `valeurs-illisibles`, `routes::redire`) ; redite par `enregistrer-fiche`, saisie ou vide
  exprès, elle est remplacée à son `depuis`, et elle seule (`droit::fiche::premiere_illisible`), quelle que soit la case ;
  la réponse ne juge que la case redite, et ce qui s'en dérive ne la suit que si elle est la dernière entrée de sa case.
  Pendant la demande, `enregistrer-fiche` ne sert qu'à y répondre. **Tant qu'elle attend, rien ne se calcule** : le barrage, un seul, là où une route ouvre la compagnie (`routes::service::contexte_de_la_route`,
  que prennent la porte et l'état gardé de la fenêtre), refuse toute route que sa fiche ne dit pas servie
  (`routes::catalogue::PendantLaDemande`, champ obligatoire de chaque fiche) en renvoyant à la demande
  (`Classe::ValeurARedire`) ; aucun calcul n'a donc de troisième état à connaître. Ce qui calcule prend en argument la
  preuve que rien n'attend (`droit::contexte::RienNAttend`, que seul `Contexte::rien_n_attend` fabrique) : le calcul
  d'une paie (`engagement::calcul::calculer_apres`), les états du mois, ce qui manque pour démarrer, le mois à ouvrir,
  les corrections, l'annule-et-remplace ; sans elle, cela ne compile pas. Elle emprunte le contexte qui l'a fabriquée
  (`RienNAttend<'c>`) : elle se demande une fois en tête du geste ou de la route (`routes::redire::preuve`) et descend en
  argument jusqu'au calcul ; seule une pièce appelée par une signature fixe (la DSN d'un état des organismes) ou un
  contexte relu à neuf la redemande. Une lecture servie qui rassemble des pièces ne l'a pas : la pièce qui calcule rend
  sur elle-même le refus qui renvoie à la demande, avec le geste qui l'ouvre (`redire` : son libellé, sa route, sa
  charge, que la page suit) ; ce qui est écrit (une paie validée, l'état de la DSN, un dépôt) se lit. La fiche montre la valeur illisible en anomalie sur sa
  case, sa seule anomalie (`redire::anomalies_de`) ; le bandeau de chaque écran la dit, avec le geste qui ouvre la
  demande (`ouverture::BandeauDeLaPage`) ; la page n'ouvre la demande que par ce geste. Une clé que la forme ne connaît pas se
  garde, se réécrit, ne dit rien et ne demande rien (`socle::forme::ClesInconnues`) ; l'une et l'autre sont un
  `droit::fiche::NonLu`, et l'éditeur l'apprend, une fois par sorte de fiche et case, sans la valeur (`routes::non_lus`). Les données livrées et
  les charges ne passent jamais par là : elles restent strictes. Une structure d'ensemble fausse (pas du JSON, une case
  qui n'est pas une liste datée) refuse comme ailleurs. Une rubrique livrée que seul le calcul d'un salarié au mois paie est rangée à part
  (`au_mois` de `rubriques-base.json`, `droit::catalogue::Rubrique::piece`) ; un contrat d'organisme des permanents
  l'est par son rôle, prévoyance ou santé (`droit::organismes::Attendu::piece`). Aucune étiquette ne dit une pièce. Le
  rejeu des deux fictives le vérifie (`moteur/tests/rejeu.rs`, `aucune_piece_fermee_ne_se_montre`) : le Fil de fer,
  sans permanent, et un intermittent de l'Hôtel de Bourgogne ne voient aucune case d'une pièce qu'aucun de leurs
  engagements n'ouvre.
- **Les niveaux du compilateur** (`[workspace.lints.rust]` de `atelier/sources/Cargo.toml`, repris par chaque crate ;
  les mêmes dans `fabrique-pdf/` et `fenetre/`) : aucun avertissement, et le code mort, les imports et variables
  inutiles, le déprécié interdits (`forbid`). Aucun attribut ne lève un niveau `forbid` : le compilateur le refuse ;
  une clé connue qu'on ne lit pas est une `socle::forme::NonLue`, qui n'en garde rien ; un code mort se supprime ; un
  code propre à une cible se range sous son `cfg`.
- **Le verrou simple** : un verrou qui lit le texte du code se contourne en réécrivant le repli sans changer ce qu'il
  fait ; le garde-fou est le type et le compilateur. Restent donc : le compilateur sans appel (les niveaux ci-dessus) ;
  la visibilité (les lectures privées au `socle`) ; les `Cargo.toml` ; des tests courts, sans liste, qui lisent les
  sources des crates ; et la relecture du diff de chaque lot à l'arrivée, qui tient tout le reste.
- **Les tests de structure** (`moteur/tests/fichiers/structure.rs`), sans liste d'exceptions ; les tests de structure
  sont les bienvenus, un test qui fige un détail ne s'écrit pas :
  - `aucun_flottant_dans_le_code` : aucune source d'une crate n'écrit `f32` ni `f64` ;
  - `aucun_entier_signe_brut` : aucune source hors du `socle` et de `fabrique-pdf` (une porte entière, qui a son
    verrou) n'écrit un entier signé, de toute largeur (`i8` à `i128`, `isize`), ni un littéral qui en porte le suffixe,
    ni son nom de C (`c_int`…) ou ses alias de `libc` et de `std::os` (`RawFd`, `pid_t`, `time_t`, `ssize_t`, `off_t`…),
    ni `NonZeroI…`, `AtomicI…` : le logiciel, ses essais, exemples et scripts de construction, l'atelier, la fenêtre,
    `empreinte.rs` ; seule la cible de Cargo de l'espace (`target/`) n'est pas lue ;
  - `aucune_porte_publique_du_socle_ni_de_la_fabrique_n_a_d_entier_signe` : le socle et la fabrique calculent en
    entiers dedans, mais aucune fonction publique, aucun type d'une constante publique, aucun champ ni alias public,
    aucune variante d'une énumération publique, aucun en-tête d'une implémentation d'un trait (`impl … for …`) de leur
    bibliothèque ne prend ni ne rend un entier signé, sur une ligne comme sur plusieurs : ce qu'ils offrent au reste
    du logiciel est typé, l'interne s'écrit `pub(crate)` ;
  - `la_fabrique_n_a_ni_decimal_ni_notion_de_la_paie` : `fabrique-pdf` ne prend ni crate de l'espace ni
    `rust_decimal`, n'écrit pas `Decimal`, et ne déclare aucun type au nom d'un type que ce glossaire déclare hors
    d'elle ;
  - `chaque_forme_lue_refuse_une_cle_inconnue` : chaque `derive(Deserialize)` porte `deny_unknown_fields`, sauf une
    réponse d'un tiers, qui se déclare telle par son type (« Le corps et ses portes ») ;
  - `aucune_valeur_par_defaut_si_absent` : ni `unwrap_or`, `unwrap_or_default`, `unwrap_or_else`, `map_or`,
    `map_or_else` dans les sources des crates ;
  - `une_crate_ne_prend_qu_a_celles_du_dessous` : l'ordre des crates, et seul le `socle` prend `serde_json` et
    `rust_decimal`, lus dans les `Cargo.toml` ;
  - `les_niveaux_des_lints_tiennent` : chaque crate reprend les niveaux de l'espace, et aucune configuration de Cargo
    ne les abaisse ;
  - `le_catalogue_est_range` : une lecture n'écrit pas, une route sous « Avancé » n'a pas de champ objet, un module a
    une place, une route inconnue se refuse ;
  - `l_atelier_reste_hors_du_logiciel` : aucun manifeste du logiciel ne prend l'atelier ;
  - `chaque_route_dit_brievement_ce_qu_elle_fait` : chaque route du catalogue a sa fiche, une seule ;
  - `l_exemple_de_chaque_fiche_est_accepte` : l'exemple de chaque fiche, joué par `moteur route`, est accepté et rend sa
    phrase ;
  - `ce_que_l_ecran_affiche_est_fait_pour_l_ecran` : les boutons, libellés (ceux de la charge, et ceux des cases de la
    carte que les natures d'une fiche décrivent), aides et choix du catalogue et de `champs-base.json` sont brefs et en
    mots ;
  - `champs_base_et_les_fiches_ont_les_memes_cases` : `champs-base.json` et la forme des fiches disent les mêmes choix
    et longueurs ;
  - `la_carte_valide_a_une_variante_par_nature` : une variante par nature de `contrats-base.json` ;
  - `une_piece_produite_n_est_que_d_une_sorte` : aucun préfixe d'une sorte d'une pièce produite n'en commence un autre,
    et `du_nom` relit la sorte de son préfixe (chaque sorte est dans `TOUTES`, une fois, par construction :
    `sortes_de_pieces_produites!`) ;
  - `une_liste_de_la_norme_est_celle_des_versions_livrees` : chaque `ListeDeLaNorme` est l'union des listes relevées
    des versions livrées ;
  - `aucun_fichier_livre_ne_porte_une_cle_en_souligne` : aucune clé en `_` dans les données livrées ;
  - `le_catalogue_livre_n_ecrit_aucune_cle_que_sa_forme_tait` : relu puis réécrit, chaque `minima` de
    `emplois-base.json` se retrouve entier (une clé `socle::forme::NonLue` ne sert qu'aux fichiers d'une compagnie) ;
  - `deux_emplois_permanents_ne_portent_pas_le_meme_emploi` : la fiche d'un salarié en « 999SPT » se confronte à
    l'emploi permanent que son emploi nomme (`droit::emplois::controler_fiche`), qui doit être seul à le porter ;
  - `chaque_script_de_la_page_se_charge` : chaque script de la page passe `node --check`, sans nom déclaré deux fois ;
  - `la_page_ne_coupe_aucun_texte` : le CSS de la page ne cache aucun texte ;
  - `chaque_type_du_glossaire_existe` : chaque type que « Le glossaire » cite est déclaré dans un des fichiers du code
    que sa ligne nomme.
- **Un texte ne devient un jour, un mois ou un instant qu'à sa porte**, et c'est la visibilité qui le garde : les
  lectures d'un texte (`Mois::lire`, `Jour::du_texte`, les `lire` de `socle::paris`) sont privées à `socle`. Hors de
  `socle`, il entre par la forme qui le porte (`Deserialize` d'une charge, d'un fichier, d'une pièce), ou par une porte
  qui nomme son origine dans son type, une par origine : le nom d'un fichier ou d'un dossier lu sur le disque
  (`socle::fichiers::nommes_d_un_mois`), un argument du processus (`socle::ligne::Argument` : seul `socle::ligne`
  lit les arguments du processus et en fabrique, les parseurs de la ligne de commande les reçoivent), une zone d'une
  pièce lue, fabriquée avec le format que sa norme donne à cette zone (`socle::piece::Zone`, un type par format dans
  `socle::piece::format`, que le lecteur de chaque pièce passe : la lecture typée de ce qu'on lit, pas une preuve
  d'origine). Une charge dit son mois
  par sa forme : la déclaration d'un mois se désigne par `mois`, jamais par un chemin (`routes::depots::resoudre`).

## Compiler peu

Le découpage en crates sert aussi le temps : on code, et on compile après. Pendant le travail, `cargo check` seulement
(types, quelques secondes) ; à l'arrivée de chaque lot, l'orchestrateur compile ce que le lot touche et ce qui en
dépend, et lance les tests de ces crates seules (plus le rejeu des fictives si le lot touche au calcul ou aux
déclarations) ; la suite complète, **une fois, quand Léandre s'apprête à fusionner**. Compiler toutes les trente secondes ne coûte que du
temps ; ne compiler qu'à la fin laisse s'empiler les rouges. La règle de travail est dans `AGENTS.md` (« La
preuve d'un lot »).

## On ne calcule que ce qu'on montre

La règle est dans `AGENTS.md` (« On ne calcule que ce qu'on montre »). Sa forme, vers laquelle va le chantier du ticket
#867, et ce qui la tient :

- **Les feuilles** (ce que le dossier de la compagnie et les données livrées écrivent) se lisent par une seule fonction
  chacune, une fois par geste ; le barème se lit une fois avec toutes ses dates.
- **Le calcul d'une paie reçoit ses variables typées** (ses cartes, ses paies d'avant, les fiches, le barème, la
  configuration), jamais le dossier : le but est une crate du calcul qui ne dépend d'aucune crate qui lit le disque.
  Aujourd'hui `engagement` dépend de `socle::fichiers`, et des fonctions de `calcul.rs` reçoivent encore le `Contexte`
  entier ; ce qui tient la règle est un budget, zéro fichier ouvert pendant un calcul (`moteur/tests/budgets.rs`).
- **Chaque rubrique est une petite mécanique** (AGENTS, « Chaque rubrique est une petite mécanique ») : un type de ses
  entrées, les plus petites possible et typées, et une fonction pure qui rend sa ligne (son montant, sa phrase) ou son
  refus ; la mécanique d'une rubrique se choisit par un `match` sur sa règle, à un seul endroit (`FRAIS_LIMITES` en est
  le premier modèle). Le repas ne reçoit que son montant, son nombre, ses cases cochées et les deux limites du barème de
  son jour : ni le salarié, ni ses autres cartes. La limite des frais (`frais_au_dela`) est la première faite : elle ne
  reçoit que ses entrées (`EntreesDesFrais`) ; ce que la déduction forfaitaire met hors assiette n'est qu'un oui-non par
  rubrique, tiré des seules cases qui le disent (`CasesDeLaDfs`) ; le palier d'affectation se lit sur le jour
  (`JourDeLigne::affectation`) : il se compte à l'écriture de la carte, sur le stock que l'écriture lit déjà
  (`proposer_les_paliers`), et ne s'écrit que quand il baisse la limite, à partir du 4e mois sur un même lieu. Pas de
  trait, pas de macro, pas de graphe de dépendances.
- **La carte se rend en deux parts indépendantes** : ses lignes, chacune avec son résultat ou son refus, refaites à
  chaque touche (le piano) ; puis sa paie (le net), qui se garde en affiche. Ce qui manque à la paie (un spectacle) ne
  retire pas la phrase d'une ligne qui ne le lit pas.
- **Une affiche** est le résultat gardé d'un calcul, d'abord la paie d'un engagement sur un mois (environ une
  milliseconde). Elle se garde avec la date et la taille des fichiers d'où viennent ses
  variables, dans le dossier de la compagnie, et ne se recalcule que si l'une a changé : la page et la ligne de commande
  la retrouvent de même.
- **Une route ne demande que les affiches qu'elle montre** ; chacune a son résultat ou son refus, et le mois les
  rassemble sans jamais refuser en bloc.
- **Les compteurs d'un geste** (paies calculées, feuilles lues, fichiers ouverts pendant un calcul, barèmes décodés,
  fichiers cherchés et absents) sont un type fermé ; `moteur route --chrono` les dit et le journal des actions les
  porte. **Le budget de chaque geste**, tenu par un test sur les fictives : changer un nom, 0 paie calculée ; taper dans
  une case d'une carte, 1 paie, celle de la carte, et aucun fichier ouvert pendant le calcul ; ouvrir un mois où rien
  n'a changé, 0 paie ; valider, sa paie puis les mois suivants de son salarié ; après une écriture, seulement les
  affiches dont une variable a changé ; un avertissement, calculé seulement s'il s'affiche. Un plafond de temps large
  par geste tient la fictive la plus chargée.
- **On ne charge que ce qu'on ouvre** (AGENTS, même titre). Une liste qui ne tient pas en quelques choix connus sans
  rien lire (les métiers, les pays, les communes, les rubriques, les salariés, les spectacles) est une **liste longue** :
  un type fermé qui la nomme avec ce dont elle dépend (une salariée : les métiers au féminin ; une carte : les rubriques
  qu'elle cite en tête). Une case qui la porte rend son nom à la place de ses choix ; la route `liste` la rend, filtrée
  par ce qu'on tape, quand on l'ouvre. Une liste courte (oui-non, une nature, un préavis) se rend avec sa case. La
  forme d'une rubrique (ses cases, ses choix) se lit par la route `formes-des-rubriques` pour les seules rubriques que
  portent les lignes affichées ; d'où elle vient (`d-ou-vient-la-rubrique`) et ce que la convention lui fixe
  (`convention-du-metier`, pour cette seule rubrique), quand on ouvre sa bulle. Un écran qu'on n'a pas ouvert
  (l'historique, l'échéancier, la configuration) se lit à son ouverture. La page ne connaît des routes que leur plan
  (`plan-des-routes` : nom, acte, place, bouton) ; la fiche d'une route (sa charge, ses cases), elle la lit quand un geste
  l'appelle. L'écran de l'agent suit la même règle : une liste fermée y dit sa valeur ; cliquée, elle s'ouvre et dit ses
  choix.

## Le glossaire

**Une notion, un type ; une façon d'écrire n'est pas un type** : elle se dit dans la forme du fichier qui la porte (la
DSN, le journal, la saisie, l'UTC du filet), et son lecteur rend le type de la notion. Un type neuf entre dans
ce glossaire dans le lot qui le crée ; la relecture à l'arrivée y cherche le doublon. Des notions, pas des fonctions. Les chemins sont relatifs à `atelier/sources/`.
« À unifier (#419) » : le code a encore plusieurs types pour la notion, le type nommé est la cible. « À créer
(#419) » : la notion circule encore en `String` ou entier nu.

**Typer, c'est qu'une notion porte son type de bout en bout ; envelopper n'est pas typer.** Une grandeur ne s'ouvre en
nombre nu qu'au socle, à ses portes : l'écriture ou la lecture d'un fichier ou d'une norme (`socle::grandeurs::ecrit`,
`lu`, `socle::texte`) ; hors du socle, le décimal ne se nomme pas (seul le socle prend `rust_decimal`, et `num`, `d28`,
`grandeurs::decimal`, `du_decimal` lui sont internes) et un `as` entre nombres ne se fait qu'à une porte. Le calcul se
fait par les opérations des grandeurs (`socle/src/grandeurs.rs`), et une opération qui manque s'y ajoute. Un nombre lu d'un fichier se lit tout de suite en sa grandeur. Les champs d'un `Jour` ne s'ouvrent
pas. Un état ne se code pas en booléens quand il a son type. Les formes d'un fichier, les charges et réponses d'une
route et les types techniques ne sont pas des notions : ils n'ont pas de ligne ici, mais leurs champs portent les types
des notions. **Ne sont pas des notions** : un compte (« combien de… », `usize`) ; les notes d'une forme (`NonLue`). Une
phrase dite aux gens est une `Phrase` (« phrase » ci-dessous) ; celles qui sont encore des `String` sont le dernier
chantier (#419). Ni un texte tapé dans une charge (`socle::forme::TexteDit`, jamais vide), ni le libellé court de
l'écran qu'une fiche écrit en constante (`routes::affiche::Affiche`) ne sont une phrase composée : ce sont une saisie et
un libellé, chacun sa forme.

**Les notions que le typage (#419) unifie ou crée** (la carte du typage ; chacune rejoint sa section quand elle est faite)

| notion | son type | aujourd'hui |
|---|---|---|
| phrase dite aux gens (le dernier chantier : ce que le moteur compose pour qu'une personne le lise, la phrase que rend une route, un conseil, un refus, un avis) | `Phrase` (composée par `socle::phrase!`, fixe par `Phrase::fixe` ; un nombre y entre par l'écriture de sa grandeur, `socle::texte` ; écrite telle quelle) ; à unifier (#419) : le refus (`socle::echec`, sa phrase), les avertissements, avis et lignes (`phrases`) des réponses, encore du texte nu, qui entrent dans leur phrase à la frontière par `socle::phrase!("{}", …)` ; une phrase ne se compose que par `socle::phrase!` (sa seule porte, `Phrase::de_format`, ne prend qu'un `format_args!`), et en suit une autre sans se rouvrir par `Phrase::jointes` | `Phrase` dans `socle/src/texte.rs` : la phrase de chaque réponse de route (`routes::enveloppe::Dite` la rend), les conseils ; des `String` ailleurs |

**Le temps**

| notion | son type | déclaré dans |
|---|---|---|
| instant | `Moment` | `socle/src/paris.rs` |
| instant ou jour | `InstantOuJour` | `socle/src/paris.rs` |
| jour | `Jour` | `socle/src/date.rs` |
| date tapée qui peut taire son année (entière, ou le jour et le mois seuls : la route lui donne son année) | `DateOuJourEtMois` | `socle/src/date.rs` |
| mois | `Mois` | `socle/src/mois.rs` |
| mois de l'année | `MoisDeLAnnee` | `socle/src/mois.rs` |
| mois ou jour | `MoisOuJour` | `socle/src/mois.rs` |
| année | `Annee` | `socle/src/mois.rs` |
| rang d'un numéro dans la suite de son année (le contrat `FA1.26.16`, le bulletin `12/2026`) | `RangDansLAnnee` | `socle/src/mois.rs` |
| période | `Periode` | `socle/src/date.rs` |
| période demandée (un mois, une année ou toutes les années : celle d'un état exporté, d'un dossier de salarié ; écrite `AAAA-MM`, `AAAA` ou `toutes`, lue à la porte ; une case de forme `periode`) | `PeriodeDemandee` | `socle/src/mois.rs` |
| période ouverte | `PeriodeOuverte` | `socle/src/date.rs` |
| durée de droit | `Duree<EnJours>`, `Duree<EnMois>` | `socle/src/date.rs` |
| jour de la semaine | `JourDeLaSemaine` | `socle/src/date.rs` |
| semaine d'un calendrier (du lundi au vendredi, du lundi au samedi) | `Semaine` | `socle/src/date.rs` |
| jours ouvrés, jours ouvrables (un compte de jours que le calendrier change en jour : pas une `Duree`) | `JoursOuvres`, `JoursOuvrables` | `socle/src/date.rs` |
| jour que la loi rend chômé (le 1er mai : le nom de sa fête, la source de ce que la loi dit de ce jour et du salarié qui y travaille, telles que `feries-base.json` les livre, lues une fois, strictes, au chargement du fichier, en `droit::source::Fondement` : la seule lecture des fêtes est dans `droit`, qui voit la forme des sources) | `JourChomeDeDroit` | `droit/src/feries.rs` |
| jour d'une fête dans l'année : fixe (un mois et son quantième) ou à tant de jours après le dimanche de Pâques ; le socle n'en garde que le comput (`socle::feries::paques`) et les comptes du calendrier qui reçoivent des fériés | `QuandDUneFete` | `socle/src/feries.rs` |
| heure du jour | `HeureDuJour` | `socle/src/paris.rs` |
| délai en heures, dimanches et jours fériés non compris | `DelaiEnHeures` | `socle/src/paris.rs` |
| délai d'une obligation | `declarations::obligations::Delai` (il court d'un fait), `declarations::obligations::AvecLaMensuelle` (le signalement d'un employeur subrogé) | `declarations/src/obligations.rs` |
| ancienneté, âge | `Anciennete` | `socle/src/date.rs` |
| durée mesurée (ce qu'a pris un passage de l'ouverture, la séance du coffre, l'âge d'un doublon, l'âge de la dernière ouverture, le délai et l'âge d'un verrou) | `std::time::Duration` (ses écritures : `socle::temps::ecrit`) | la bibliothèque standard |
| ce qu'un geste compte (paies calculées, feuilles lues, fichiers écrits, fichiers ouverts, ouverts pendant un calcul, cherchés et absents, signatures, barèmes décodés, catalogues des rubriques, engagements d'un mois construits, paies validées relues, pièces déposées relues), les étapes dont sa durée se dit à part, ce qu'il a compté (remis à zéro par la frontière la plus extérieure d'un fil, `socle::forme::geste`, ou le geste entier d'une route en plusieurs marches, `socle::compteurs::GesteEntier`, dans lequel les gestes de ses marches comptent ; lu par `moteur route --chrono`, le journal des actions et les budgets des gestes), le calcul d'une paie en cours sur le fil | `socle::compteurs::Compteur`, `socle::compteurs::Etape`, `socle::compteurs::Compteurs`, `socle::compteurs::CalculDUnePaie`, `socle::compteurs::GesteEntier` | `socle/src/compteurs.rs` |
| décalage d'un fuseau sur l'UTC (celui qu'une date ou une heure de XML Schema porte, `Z` ou `+hh:mm` ; celui que la page dit de son fuseau, `PageDite.decalage_minutes`) | `DecalageSurUtc` (à la minute ; écrit et lu en minutes, en nombre ; celui de Paris à un instant, interne au socle, s'écrit `+HHMM` dans la date d'un courriel, `socle::paris::ecrit::rfc5322`) | `socle/src/paris.rs` |
| date mal écrite d'une zone (un morceau illisible tel qu'il s'écrit, ou une date qui n'existe pas et la phrase qui le dit : la date de la table des CTP, `format::AaaaMmJj`) | `DateMalEcrite` | `socle/src/piece.rs` |

**Le détail**

- **instant** : un point du temps, à la nanoseconde ; aussi « à la minute près ». Ses écritures (à la seconde, à la
  minute, la saisie, la française, l'UTC du filet, le bloc de la plate-forme DSN, les secondes locales) sont les modules
  de `socle::paris::ecrit`, dits par l'attribut serde du champ (et ses centièmes de seconde depuis 1970, la part de
  l'instant dans l'identifiant d'un courriel, `ecrit::centiemes`) ; « pas encore » : `Option<Moment>`.
- **instant ou jour** : l'instant d'un geste, ou le jour seul (un bilan qui ne dit que sa date, un geste de scénario dit
  d'un jour, une obligation d'un arrêt dite faite ou une connaissance sans heure). Écrit en un champ
  (`AAAA-MM-JJTHH:MM:SS` ou `AAAA-MM-JJ`), ou en deux, le jour et l'heure `HH:MM` (`socle::paris::ecrit::jour_et_heure` :
  la fiche de suivi des obligations d'un arrêt et ce que ses routes rendent, l'instant limite de l'échéance d'une DSN,
  `declarations::echeance_dsn::EcheanceDite`) ; l'heure qu'une charge saisit (`H:M`, un ou deux chiffres) se lit à sa
  porte par `jour_et_heure::saisie` (les charges des obligations d'un arrêt). Un instant à minuit est la fin du jour
  d'avant (« jusqu'à minuit ») : le jour qu'il dit se lit, à un seul endroit, par `jour_et_heure::jour_limite`, pour le
  butoir d'une obligation (`routes::obligations::Obligation.butoir`, écrit aussi en deux champs, `butoir` et
  `butoir_heure`, minuit écrit `24:00`) comme pour une échéance du mois (`droit::echeances::Echeance.quand` : la DPAE et
  la remise du contrat, un jour seul ; le dépôt d'une DSN, midi ; son annule-et-remplace, le minuit qui finit la veille,
  « avant le 14/12/2026 à minuit »).
- **jour** : un jour civil ; les marqueurs de `socle::piece::format` sont des formats de zone. Le numéro d'un jour dans
  son mois n'est pas une notion : il ne sort d'un `Jour` qu'à une écriture (`iso`, `jj_mm_aaaa`, `jj_mm`, `jj_mm_aa`,
  `jjmmaaaa`, `jjmmaa`, `aaaammjj`, `j_mm`, `j_mm_aa`, `cases`, `quantieme_ecrit`, `en_clair`) ; ses champs sont
  privés au socle, et un lecteur prend son mois (`mois_civil`), son année (`annee`), une comparaison
  (`premier_du_mois`, `meme_quantieme`), la veille ou le lendemain (`avant`, `apres` d'un jour : « durée de droit ») ;
  un `JJ/MM/AAAA` imprimé se lit par sa zone (`socle::piece::format::JjMmAaaa`, la date impossible dite par le socle) ;
  tapé dans une charge (le jour d'effet d'un
  changement), il se lit une fois en `Jour` dans le mois que la charge porte (`socle::forme::Objet::jour_du_mois`), et un
  jour qui n'est pas de ce mois se refuse à sa case.
- **mois** : un mois civil, clé d'une paie ; `Graphie` dit comment s'écrit son nom ; son numéro s'écrit `mm`,
  `mm_aaaa` (« 05/2026 ») ; un mois qu'un texte fixe s'écrit de son texte, lu à la compilation
  (`socle::mois!("2026-03")`, par `socle::mois::DateEcrite` : aucun texte lu à l'exécution n'y entre).
- **mois de l'année** : janvier à décembre, sans année (la colonne d'un mois au récapitulatif annuel) ; il porte la
  table des noms de mois ; un fichier qui l'écrit par son numéro (`echeancier-base.json`) se lit en lui.
- **mois ou jour** : le mois d'un acte ou le jour d'un événement.
- **année** : une année civile. Une seule forme : le nombre (`2025`), par sa serde ; clé d'un objet, son texte comme
  toute clé (`"2025"`, la clé de `paies_annuelles`). Elle se calcule par ses
  opérations (`precedente`, `suivante`, `les_precedentes`, `jusqu_a`, ses mois et ses jours), jamais en nombre ; une
  année qu'un texte fixe s'écrit de son texte, lu à la compilation (`socle::annee!("2026")`, comme le mois) ; un test écrit la
  sienne en texte (`"2026"`), lue par sa forme. Ses deux derniers chiffres s'écrivent `aa`.
- **période** : deux jours bornes, l'un et l'autre compris, le premier pas après le second ; elle ne se construit que
  par `Periode::du_au`, qui refuse un début après la fin (`du_jour`, `du_mois` : un jour, un mois civil). Ses bornes
  (`debut`, `fin`), ses jours (`jours`), sa durée (`duree`, en `Duree<EnJours>`), l'ancienneté qu'elle donne (celle
  d'un contrat : `anciennete`, `Anciennete::entre` de ses bornes), ce qu'elle contient, ce qu'elle a de
  commun avec une autre et la plus courte qui les contient toutes deux (`contient`, `croise`, `avec`) se lisent d'elle. Elle s'écrit `{"du": "AAAA-MM-JJ", "au": "AAAA-MM-JJ"}`
  et se dit dans une phrase « du 1er au 15 octobre 2026 » (`Display`).
- **période ouverte** : un premier jour, et un dernier quand il est dit, pas avant le premier (le contrat qui a commencé
  et dont la fin n'est pas dite : un CDI déclaré en DSN) ; elle ne se construit que par `PeriodeOuverte::du`, qui refuse
  une fin avant le début, ou d'une période (`From`). Ses bornes (`debut`, `fin`, facultative), la période qu'elle est
  quand sa fin est dite (`fermee`) ou fermée à un jour quand elle ne l'est pas (`fermee_au`), elle sans sa fin (`sans_fin`), ce qu'elle contient et ce qu'elle a de commun avec une période (`contient`,
  `croise`) se lisent d'elle. Elle s'écrit `{"du": "AAAA-MM-JJ", "au": "AAAA-MM-JJ" | null}`.
- **durée de droit** : des jours ou des mois de calendrier, jamais négative ; son nombre ne sort pas. **Son unité est
  dans son type** : `Duree<U>`, où `U` est `EnJours` ou `EnMois` (les marqueurs du socle ; `Unite`, scellé, n'en admet
  pas d'autre) ; une année d'un texte est douze mois. Une durée qu'un texte fixe s'écrit `Duree::jours`, `Duree::mois`,
  `Duree::annees` ; un fichier la dit en nombre, lu en elle à sa porte (`en_jours`, `en_mois`, et leurs facultatives ;
  écrite par `ecrite_en_jours`, `ecrite_en_jours_opt`, `ecrite_en_mois_opt`, et à la DSN par `jours_a_ecrire` ; dite en abrégé, « 3 j », par `dite_en_abrege` ; dans la
  charge d'une route, `en_jours` lit aussi des jours tapés, par la lecture du nombre tapé : la période d'essai d'une
  carte, les jours déjà indemnisés d'un arrêt, les jours de retours d'une ouverture). Elle se compte depuis un jour,
  dans l'une ou l'autre unité (`Jour::apres`, `Jour::avant`), en mois depuis un mois (`Mois::apres`, `Mois::avant`) ou
  une année (`Annee::les_precedentes`) ; des mois se disent en jours depuis un jour (`en_jours_depuis`) ; elle se
  mesure d'une suite de jours (`Duree::du_au`), ou des jours écoulés entre deux jours, du lendemain du premier au second
  (`Duree::ecoulee` : « il reste 3 jours », l'âge d'une source) ; des jours de vingt-quatre heures, elle recule ou
  avance un instant (`Moment::jours_plus_tot`, `jours_plus_tard` : les jours de retours qu'un relevé remonte, trente
  pour un passage, quatre-vingt-douze pour l'ordre d'un signalement ; la montre portée au jour posé) ; deux durées ne se comparent et ne s'ajoutent que dans la même unité,
  ce que le compilateur tient ; elle se dit dans une phrase (« 3 jours », « 2 mois »). La durée d'une tranche de
  maintien de salaire (`droit::maintien::DureeDUneTranche`) est une durée de droit en jours ou en mois, ou « tant que la
  caisse verse ses indemnités ».
- **jour de la semaine** : du lundi au dimanche, dans cet ordre ; celui d'un jour (`Jour::jour_de_la_semaine`), ou une
  case d'une fiche (les jours travaillés d'un permanent, `droit::conges::JoursTravailles`). Il s'écrit et se dit par son
  nom, la seule liste des noms (`JourDeLaSemaine::NOMS`) ; son numéro ISO (1 le lundi) ne sert qu'à lire une date de
  semaine ISO 8601.
- **semaine d'un calendrier** : les jours de la semaine qu'un calendrier compte, du lundi au vendredi (les jours ouvrés,
  le premier jour de semaine après un CDD) ou du lundi au samedi (les jours ouvrables, les heures de R. 441-3) ;
  `Semaine::contient`.
- **jours ouvrés, jours ouvrables** : un compte de jours, jamais négatif, qui n'est pas une durée de droit : il ne
  devient un jour que par **un seul calendrier par règle**, écrit une fois (`socle/src/date.rs`) : du lundi au vendredi
  pour les jours ouvrés (`JoursOuvres::apres`, `avant`, et le premier jour ouvré à partir d'un jour,
  `JoursOuvres::premier_a_partir_de`, le report de la DSN), du lundi au samedi pour les jours ouvrables
  (`JoursOuvrables::apres`, `avant` : « les quinze jours ouvrables précédant »), chacun moins les fériés qu'on lui donne,
  une année à la fois (les onze fêtes légales, `droit::feries::feries`, ou ceux que la compagnie chôme,
  `droit::feries::chomes`). Un
  texte le fixe (`JoursOuvres::de`) ; un fichier le dit en nombre, lu en lui à sa porte.
- **heure du jour** : un point dans le jour, à la minute, heure de Paris, de 00:00 à 23:59 (midi, l'heure limite de la
  DSN ; 8 h, l'heure d'embauche que la DPAE porte ; minuit). « Jusqu'à minuit » est le début du jour suivant. Une heure
  que le code tient d'un texte s'écrit `HeureDuJour::a` (`MIDI`, `MINUIT`) ; lue d'une pièce, `HeureDuJour::lue`. Elle
  fait l'instant d'un jour (`Moment::a_paris`, `jour_et_heure::a_la_minute`) et se lit d'un instant
  (`Moment::heure_de_paris`, `jour_et_heure::heure`) ; elle s'écrit `HH:MM` (son `Display`, sa serde) et se dit dans une
  phrase (`dite` : « à midi », « à minuit », « à 09:30 »).
- **délai en heures** : des heures qui courent d'une heure du jour sur le calendrier des jours ouvrables (dimanches et
  fériés non compris : CSS R. 441-3, quarante-huit heures) ; ni une quantité d'heures de travail, ni une durée mesurée.
  Lu en nombre à sa porte, il ne devient un instant que par `DelaiEnHeures::heures_apres`.
- **délai d'une obligation** : ce qui fixe, d'un fait, la date ou le moment limite d'une obligation (un signalement, une
  déclaration d'accident, une attestation) : en jours ouvrés, en jours, en heures hors dimanches et fériés (`Delai`, une
  `enum` qui court d'un fait, avec la phrase qui le dit, écrite par son cas dans `obligations-base.json`), ou, pour le
  signalement d'un employeur subrogé, avec la DSN mensuelle du mois de l'événement (`AvecLaMensuelle`, sa phrase seule :
  sa fin est l'échéance de cette DSN). Chaque champ du fichier n'admet que ce qui a un sens pour lui : `delai` et
  `delai_sans_subrogation` un `Delai`, `delai_avec_subrogation` un `AvecLaMensuelle`. La fin d'un délai se compte à un
  seul endroit (`routes::obligations`, `fin_du_delai`).
- **ancienneté, âge** : le temps passé depuis un jour, en mois ; un âge est l'ancienneté depuis la naissance
  (`Anciennete::age`). **Exacte** : ses mois sont une fraction (`socle::fraction::Fraction`, interne au socle, la forme
  de l'ancienneté et des mois de salaire, pas une notion), des jours sur la longueur de leur mois comme des années de
  douze mois, sans coupure ; elle ne devient un décimal qu'à ses écritures, et les mois de salaire qu'au montant. Elle se
  compte au seul `socle/src/date.rs`, de deux jours : en mois complets et fraction du mois
  entamé, le jour d'arrivée compris (`Anciennete::entre` : le préavis, les indemnités de fin de contrat, le maintien de
  salaire, le férié chômé), ou en mois révolus (`Anciennete::revolue` : une grille, la prime de présence, l'ouverture
  d'une prévoyance, l'âge en années révolues). Un seuil d'un texte se lit en elle à sa porte (`Deserialize` en mois,
  `en_annees`, `en_mois_entiers`, `en_annees_entieres` ; un seuil que le code tient d'un texte s'écrit `Anciennete::ans`,
  `Anciennete::mois_fixes`),
  et elle se compare à lui, s'en écarte (`au_dela_de`) ou
  le compte (`fois_entieres`) ; elle se dit dans l'unité que le texte
  demande (`semaines_entieres` en `Semaines`), en mois dans une phrase, ou telle qu'elle est (`mois_ecrits`,
  `annees_ecrites` : la phrase d'une convention ; écrite dans un fichier, `ecrite_en_mois`), en années au dixième
  (`annees_au_dixieme`), en années révolues
  (`ans_revolus_dits` : un nombre entier, négatif pour une ancienneté révolue qui l'est ; écrite dans un fichier,
  `ecrite_en_annees_entieres`, relue par `en_annees_entieres`) ; une tranche d'un barème par année
  lui donne des mois de salaire (`par_annee_dans_la_tranche`, des `MoisDeSalaire` exacts : R1234-2), et, de zéro sans
  borne, toutes ses années à une même part (un barème par bandes, un prorata, une mise à la retraite d'une convention,
  `droit::clauses`) ; dite en jours (S21.G00.86.003), elle est la durée de droit du jour d'arrivée au jour dit,
  compris (`Anciennete::en_jours`). D'où part l'ancienneté dans l'entreprise d'un salarié est un jour
  (`engagement::calcul::DebutDeLAnciennete`) ; une condition d'ancienneté d'une grille des minima est une forme
  (`droit::minima::ConditionDAnciennete`).
- **durée mesurée** : un temps écoulé, de la montre ou entre deux instants (`Moment::depuis`, `plus_duree`,
  `moins_duree`) ; ni une durée de droit (des jours de calendrier), ni des heures de travail. Des jours de 24 heures
  (la fenêtre des retours qu'un relevé remonte) en sont une (`socle::temps::jours_de_24_heures`), un délai d'attente
  du réseau aussi, le temps entre deux passages de la veille, et le délai d'un verrou et son âge (`socle::verrou` : un
  verrou d'un fichier daté du futur, d'une horloge reculée, dit son avance). Ses écritures sont toutes dans `socle::temps::ecrit` :
  dans un fichier, en secondes au dixième, en millisecondes, en minutes ou en jours entiers, dites par l'attribut serde
  du champ ; dans une phrase, en secondes au dixième ou entières, en millisecondes, en minutes entières ou commencées,
  à la seconde (« 1 h 12 min 5 s ») ou en heures (`heures_dites`, « 12 h »).

**L'argent et les quantités**

| notion | son type | déclaré dans |
|---|---|---|
| montant | `Montant` (les indemnités de rupture aussi : salaire de référence × mois de salaire, au centime, `droit::clauses`, `droit::permanents`) | `socle/src/grandeurs.rs` |
| mois de salaire (ce qu'une indemnité de rupture compte en salaire de référence : un barème par année d'ancienneté, R1234-2 ; le palier, le plafond, le plancher d'une convention ou de la loi) | `MoisDeSalaire` (exacts, une fraction comme l'ancienneté : un nombre de mois tel que le texte le dit, ou compté sur une ancienneté, `Anciennete::par_annee_dans_la_tranche` ; mois de salaire + mois de salaire, × coefficient (une majoration) ; salaire de référence × mois de salaire = montant, au centime, la valeur exacte arrondie une fois : leur seule porte vers l'argent, qui refuse un montant au-delà de vingt-huit chiffres (une saisie absurde) ; une majoration se fait sur les mois (mois × coefficient), jamais sur un montant déjà arrondi ; écrits à vingt-huit chiffres, `ecrits`, `ecrits_sans_zero`) | `socle/src/grandeurs.rs` |
| taux | `Taux` | `socle/src/grandeurs.rs` |
| minutes (une durée qu'un texte dit en minutes : la pause d'une journée de travail, `droit::clauses::PauseDuJour` ; des heures s'y comptent exactement, `Heures::en_minutes`) | `Minutes` | `socle/src/grandeurs.rs` |
| quantité | `Heures`, `Cachets`, `Jours`, `Services`, `Semaines`, `Unites` (le compte d'un forfait) ; des cachets ne se comptent qu'en entiers (Léandre, 17/11 : « 1,5 cachet, ça n'existe pas ») : chaque porte d'une grandeur refuse des cachets à virgule en nommant la case, et seule une grandeur qui se fractionne (`Fractionnable`, toutes les autres) se prend d'un décimal sans refus (`du_decimal`, `socle::forme::Nombre::grandeur`) ; la quantité imprimée d'une ligne de cachets se lit par `socle::forme::Nombre::cachets` | `socle/src/grandeurs.rs` |
| heures par unité (les heures d'un service, d'un cachet, d'un forfait : 14 services de 4 h ; le `heures` d'une ligne, le `heures_forfait` d'une rubrique ; les heures d'une grille des minima qui paie la semaine, la journée ou l'heure, `droit::minima::Grille.heures_par_unite`, et la semaine d'une convention, 35 h, 31,5 h, 40 h) | `HeuresParUnite` (quantité × heures par unité = `Heures`, au centième d'heure : `QuantiteDeLigne::heures` ; le prix d'une unité sur ses heures, `MontantUnitaire::par_heure_de_l_unite`) | `socle/src/grandeurs.rs` |
| heures du mois (la durée légale d'un mois à temps plein, 151,67 h : la quotité de référence d'une nature, `quotite_reference_defaut` ; celle sur laquelle une convention ramène ses mensuels à l'heure, `droit::minima::Convention.heures_mensuelles`, et une grille au mois sa valeur, `droit::minima::Grille.heures_du_mois` ; une grille ne dit ses heures que dans la grandeur de son unité, `droit::minima::table` refuse l'autre clé) | `Heures` (un mensuel sur les heures du mois : `MontantUnitaire::par_heure`, au centime le plus proche dans toute convention, `engagement::minima` ; dites dans une phrase en heures et minutes, « 151 h 40 », par `socle::texte::heures_et_minutes`) | `socle/src/grandeurs.rs` |
| grandeur non nulle (un diviseur dont la forme tient qu'il n'est jamais nul : des jours ouvrables lus non nuls, `NonNul::de` ; les jours de la semaine de 5 ou de 6 jours d'un artiste de la 3097, qu'un texte fixe, `Jours::non_nuls`) | `NonNul<G>` (montant unitaire / jours non nuls = montant unitaire, sans refus : `MontantUnitaire::par_jour`, la seule division d'un montant unitaire par des jours) | `socle/src/grandeurs.rs` |
| grandeur plus grande que zéro (ni négative ni nulle : ce qu'une ligne verse au salarié, le montant d'un rappel de salaire ; lue d'une grandeur, `StrictementPositif::lue`, qui refuse en disant quoi corriger ; rendue telle quelle, `grandeur`) | `StrictementPositif<G>` | `socle/src/grandeurs.rs` |
| jours par semaine (un rythme : « 1 jour par semaine calendaire » d'ancienneté, un préavis d'une convention, `clauses::TranchePreavis.jours_par_semaine`) | `JoursParSemaine` (semaines × jours par semaine = `Jours`) | `socle/src/grandeurs.rs` |
| nombre du certificat Congés Spectacles (sa case « NB JOURS OU CACHETS », une seule colonne : les cachets d'un contrat qui en paie, sinon ses jours) | `NombreDuCertificat` (des cachets ou des jours, chacun sa grandeur) | `documents/src/conges_spectacles.rs` |
| quantité d'une ligne de paie | `QuantiteDeLigne` (l'une des quantités, ou la part du mois payée ; une ligne en pourcentage n'en a pas, elle paie une part de sa base) | `engagement/src/ligne.rs` |
| jour d'une ligne de paie qui dit ce qu'il porte (sa quantité, dans l'unité de la ligne, son lieu, et son détail inscrit au contrat, un texte libre facultatif que seul le contrat écrit imprime après sa quantité, « 18/11/2026 (1 cachet de répétition, 2 services de répétition de 3 heures) », et que la paie ne compare pas, `LignePaie::sans_le_detail` : 4 des 10 heures, à Lyon ; la quantité de la ligne se répartit sur ses jours, le reste sur les premiers, `QuantiteDeLigne::repartie`, quand aucun ne dit la sienne ou qu'elle diffère de leur somme, sinon elle est leur somme, `LignePaie::jours_tenus` ; une date nue d'une ligne dont aucun jour ne dit sa quantité porte sa part, `LignePaie::quantites_des_jours` ; sur un frais, la facture que la compagnie garde pour ce jour, par unité, jusqu'à laquelle ce qui dépasse la limite est sans cotisations) | `JourDeLigne` (la date détaillée d'une `DateDeLigne`) | `engagement/src/ligne.rs` |
| taux d'une ligne de paie | `TauxDeLigne` (un montant unitaire, ou la part de sa base qu'une ligne en pourcentage paie : un coefficient) | `engagement/src/ligne.rs` |
| rappel de salaire (le salaire versé ce mois pour corriger la paie d'un mois d'avant de l'engagement : son mois rappelé, choisi parmi ceux qu'il a payés ici ou que l'import a lus, `paies::mois_rappelables`, et son montant, plus grand que zéro, `StrictementPositif<Montant>` ; saisi sur la carte du mois du versement, il se verse avec la paie de ce mois, son brut, ses nets et son prélèvement à la source compris ; BOSS, assiette générale, § 920) | `engagement::ligne::RappelDeSalaire` | `engagement/src/ligne.rs` |
| cotisations d'un rappel de salaire (ce qu'il ajoute à la paie du mois qu'il corrige, au contexte de ce mois : la différence de deux calculs de ce mois, avec et sans lui, ses lignes de rémunération, ses assiettes, ses cotisations et ses nets, et la situation de ce mois, sa nature, son statut et sa déduction forfaitaire, que sa paie porte ; la paie du mois du versement les porte à part, `calcul::Contenu::rappels` ; guide Urssaf des régularisations v5.2, § 3.1) | `engagement::rappel::RappelCotise` | `engagement/src/rappel.rs` |
| mois rappelé (la case d'un rappel de salaire : le mois qu'il corrige, et le contrat quand ce n'est pas celui de la carte, un contrat fini du salarié ; écrit « AAAA-MM » ou « AAAA-MM:numéro ») | `engagement::ligne::MoisRappele` | `engagement/src/ligne.rs` |
| versement de rappels (les rappels de salaire d'un contrat fini versés un mois d'après sa fin : une entrée à part au fichier des paies de ce mois, en saisie puis validée, qui ne rouvre pas le contrat) | `engagement::rappel::Versement` | `engagement/src/rappel.rs` |
| versement de rappels validé (ses rappels cotisés, son jour, son prélèvement à la source et le numéro de son bulletin ; il se lit en paie du mois qui ne verse que des rappels, `VersementDeRappels::en_paie`) | `engagement::rappel::VersementDeRappels` | `engagement/src/rappel.rs` |
| porteur de rappels de salaire d'un mois (la carte d'un engagement, par sa place, ou le versement de rappels d'un contrat fini, par son numéro : ce qu'une lecture des mois que les rappels du mois visent met à part, un mois rappelé ne se rappelant qu'une fois par mois, `paies::rappels_vises_ailleurs`, `paies::refuser_un_mois_rappele_deux_fois`) | `engagement::paies::PorteurDeRappels` | `engagement/src/paies.rs` |
| mois qu'un rappel de salaire d'une carte peut corriger, tels que la route du mois les rend (chacun et son choix, ceux que les autres rappels du mois visent, et le contrat de la carte : les choix de la case « Mois rappelé » de chaque ligne, sans ceux qu'une autre ligne du mois a pris) | `routes::mois::MoisARappeler` | `routes/src/mois.rs` |
| carte d'un versement de rappels (la carte de l'écran d'un mois qui verse les rappels de salaire d'un contrat fini : son salarié, son contrat, la carte que l'écran montre et le versement écrit ; validé, il se lit en paie du mois) | `engagement::etats::CarteDeVersement` | `engagement/src/etats.rs` |
| correction due d'un versement de rappels (son contrat valide, ce que les DSN en ont déclaré en dernier, en paie du mois, et son état présent : ce que la DSN d'un mois d'après annule et redéclare, `versements_a_corriger`) | `engagement::etats::VersementACorriger` | `engagement/src/etats.rs` |
| ce qu'un virement verse (une paie du mois, ou l'écart qu'une DSN porte d'un mois d'avant, `engagement::etats::EcartDeclare` : son salarié, son contrat, son spectacle, ce qui part au salarié, `LigneLivre::a_verser`, et son jour ; un écart qui reprend un trop-versé, `EcartDeclare::indu`, porté par `LigneLivre::indu`, n'est pas un virement : ni net, ni jour, ni motif, ce que le salarié doit dans la colonne « À récupérer sur le salarié », hors du total ; l'état des virements) | `documents::etats_paie::AVerser` | `documents/src/etats_paie.rs` |
| contrat fini d'une carte de versement de rappels (son premier et son dernier mois : ce que la route des étapes dit d'un contrat dont la carte du mois ne verse que des rappels, `ContratDit::Fini`) | `routes::etapes::ContratFini` | `routes/src/etapes.rs` |
| part de ce qu'une DSN a déclaré pour le contrat d'une correction (celle du mois corrigé, ou celle des rappels de salaire que la paie déclarée versait pour un mois d'avant, reconnue aux dates de ses blocs 51 et 78 : l'agrégé de la correction la retranche sous son mois, comme le nominatif l'annule à ses dates) | `declarations::dsn::PartDeclaree` | `declarations/src/dsn.rs` |
| effectif, un nombre de personnes, éventuellement moyen (celui que l'Urssaf calcule, A01 à A07 du 118 ; les bénéficiaires, les manquants et l'ECAP de l'OETH ; les alternants de la CSA ; un seuil d'effectif d'un texte, d'un barème ou d'une ligne du bordereau) | `Effectif` (effectif × taux = effectif, effectif × coefficient = effectif, effectif / effectif = coefficient, effectif × montant unitaire = montant ; une moyenne, `reparti_sur` ; écrit en 13.003 et dans le 118 que le banc rend par `norme::quantite` ; R. 130-1 le compte par `droit::effectif`, des DSN déposées pour le banc, `envois::organismes_simules`, des paies reprises pour « Pour démarrer », `engagement::effectif_repris`, chaque jour d'une personne une part, un `Coefficient`) | `socle/src/grandeurs.rs` |
| mesure d'activité (S21.G00.53.002, dans l'unité que dit 53.003) | `MesureDActivite` (des jours, des cachets, des heures ou des unités — la pige, la vacation, la tâche —, chacun sa grandeur, comme le dit la mesure de la nature ; lue d'une DSN dans la grandeur de son unité, `MesureDActivite::lue` ; écrite par `norme::quantite`) | `declarations/src/dsn.rs` |
| quotité d'un contrat (S21.G00.40.012, .013, dans l'unité que dit 40.011 : des jours d'un contrat d'usage, des heures par mois d'un salarié au mois) | `QuotiteDuContrat` (des heures ou des jours ; une DSN lue la dit en jours quand 40.011 dit des jours, en heures sinon ; le plafond de 40.012 et 40.013 d'une nature en est une, lu une fois dans l'unité de 40.011 ; l'unité d'un contrat, la seule source, est celle de sa nature, `Nature::selon_l_unite` ; dite dans une phrase par `QuotiteDuContrat::dite`) | `droit/src/natures.rs` |
| durée du travail imprimée (l'en-tête d'un bulletin, « Durée du travail : 151,67 h » : le nombre d'heures de travail auquel le salaire se rapporte, C. trav. R. 3243-1, 5° ; la comparaison et l'effectif repris la prennent pour les heures par mois du contrat d'un salarié au mois, d'un mois payé entier et sans DSN (`engagement::ecarts::couvre_le_mois`) : une inférence, le texte ne dit que les heures du salaire payé) | `Heures` (lue par la table de lecture, `import::bulletin_lu::BulletinLu.duree_du_travail`, gardée dans la paie importée, `engagement::importe::PaieVersee.duree_du_travail`) | `socle/src/grandeurs.rs` |
| quotité et son plafond (40.012 ou 40.013, et le plafond de sa nature dans la même unité : CCH-12, CCH-13 du bloc 40) | `QuotitePlafonnee` (des jours et des jours, ou des heures et des heures : `depasse` ne compare jamais deux unités ; elle ne se fait que du plafond que la nature donne dans son unité, `PlafondDeLaQuotite<G>`, une clé que seule `Nature::selon_l_unite` rend, par `PlafondDeLaQuotite::plafonne`) | `droit/src/natures.rs` |
| paiement d'une ligne de paie (sa quantité et son taux, qui vont ensemble) | `PaiementDeLigne` (l'unité de sa rubrique les dit, à un seul endroit ; quantité × taux = montant) | `engagement/src/ligne.rs` |
| décompte de la part du mois (la part payée d'un salaire mensuel, ses jours, sa règle, ses fériés non payés) | `DecompteDuMois` ; la part seule est un Coefficient (socle) | `droit/src/periodes.rs` |
| coefficient | `Coefficient` (la part de mois de salaire qu'un barème donne par année d'ancienneté aussi, `droit::clauses`, `droit::permanents` ; la part faite que montre une barre, de 0 à 1 : la mise à jour reçue, `maj::EtatDeLaRecherche`, la sauvegarde du Drive vérifiée, `ouverture::Etape`) | `socle/src/grandeurs.rs` |
| montant unitaire | `MontantUnitaire` | `socle/src/grandeurs.rs` |
| montant en devise (une somme dans la monnaie de son lieu, sa monnaie dite à côté, `droit::missions::CodeMonnaie` : l'indemnité journalière de mission d'un lieu à l'étranger, `droit::missions::Indemnite`) | `MontantEnDevise` (montant en devise × taux de change = montant) | `socle/src/grandeurs.rs` |
| taux de change (des euros pour une unité d'une monnaie : le taux de chancellerie d'une monnaie pour un lieu, `change.csv`) | `TauxDeChange` (`TauxDeChange::UN` : l'euro) | `socle/src/grandeurs.rs` |
| heures en plus d'un mois, réparties par majoration (les heures supplémentaires d'un temps plein, complémentaires d'un temps partiel ; un palier : des heures à une majoration, un taux que le taux horaire du contrat prend en plus de lui-même) | `droit::heures_en_plus::Reparties`, ses `Palier` (`Heures`, `Taux`) ; la loi et la convention les lisent en grandeurs (`permanents::HeuresEnPlus`, `clauses::HeuresSupplementaires`) | `droit/src/heures_en_plus.rs`, `socle/src/grandeurs.rs` |
| base d'une ligne de cotisation, valeur d'une assiette d'une paie (calculée, ou que les pièces d'une paie importée disent) | `BaseDeCotisation` (des euros, ou des heures : la déduction des heures supplémentaires, l'assiette des heures en plus, `Assiette::en_heures` ; une paie écrite l'écrit sans son unité, `en_nombre`, et la relit dans la grandeur que sa cotisation ou son assiette compte, `relue`, `de_l_assiette` ; un état l'écrit par `Ligne::base`) | `engagement/src/calcul.rs` |
| signe d'une grandeur (garder ou retirer : une ligne de paie, ce que son sens fait au brut, le `sens` d'une rubrique au catalogue ; l'annulation d'un montant déclaré dans la DSN) | `Signe` (signe × grandeur = grandeur) | `socle/src/grandeurs.rs` |
| plafond de la sécurité sociale d'une année | `Pss` (sa valeur mensuelle, en euros ; sa valeur horaire, en euros par heure ; en euros entiers, par le seul chemin qui en fait un, `Pss::en_euros_entiers`, ses champs privés : le barème de la compagnie, `Contexte::plafond_securite_sociale`, le socle livré de la CASC, le résolveur de l'atelier ; le plafond d'une paie se calcule en grandeurs, `droit::plafond`) | `droit/src/plafond.rs` |
| taille d'un fichier (une image posée et son poids visé, ce que la sauvegarde envoie et la restauration redescend, une archive, une capture, ce qu'une mise à jour reçoit) | `Octets` (écrite en octets dans un fichier, tapée en Ko dans une saisie, `Octets::ko` ; dite d'une seule façon, par son affichage : en Ko au centième, en Mo au dixième au-delà de mille Ko ; octets / octets = coefficient, `rapport`) | `socle/src/grandeurs.rs` |
| écart en octets dans un fichier lu (la position d'un octet depuis son début, ou l'écart entre deux positions : le répertoire et les membres d'une archive zip, `envois::retours` ; signé, car une archive abîmée place un membre avant le début, ce que sa lecture refuse en le disant) | `EcartEnOctets` (lu d'un champ, `lu`, ou d'une position en mémoire, `de_position` ; s'ajoute, se retranche, se compare, s'écrit en nombre ; redevient une position en mémoire s'il ne précède pas le début, `au_plus`) | `socle/src/grandeurs.rs` |
| nombre écrit (ce qu'une personne a tapé, converti en sa grandeur par `socle::grandeurs::lu::tapee`, la seule conversion : à la porte d'une route, une grandeur de sa charge se lit tapée, `socle::forme::lire_saisie` ; un nombre entier, une année, des jours de droit, un compte, par la même lecture, `lu::entier` (interne au socle), qu'il soit tapé ou en nombre JSON ; le numéro d'un jour, en `Jour` dans le mois de sa charge, `socle::forme::Objet::jour_du_mois` ; l'échelon d'une fiche par la même lecture, en rang dans sa grille (`socle::grandeurs::RangDansUneGrille`) ; un poids en Ko, `Octets::ko` ; un refus nomme la case dans la phrase de la route, `socle::echec::CaseRefusee`) | la grandeur elle-même, lue tapée à la porte | `socle/src/grandeurs.rs` |
| nombre lu (une grandeur qu'un fichier écrit « court », là où un champ ne se pose pas, se lit dans sa grandeur, `socle::grandeurs::lu::court::Lue` ; un nombre lu avant que sa place dise sa grandeur, une fois : celui qu'une pièce imprime, `Nombre::a_virgule`, ou que la norme écrit, `Nombre::de_la_norme`, les seules lectures dont `grandeurs::lu::texte` et `lu::norme` se servent ; l'entier qu'une zone écrit en chiffres, `socle::piece::EntierDUneZone`, que sa colonne lit en sa grandeur, `en`) | pas une notion : `socle::forme::Court`, `Nombre`, `NombreLu`, `socle::piece::EntierDUneZone` | `socle/src/forme.rs`, `socle/src/piece.rs` |
| rang dans une grille numérotée de 1 à N (l'échelon de la CCNEAC, une grille de douze, `droit::fiche::EchelonCcneac`) | `RangDansUneGrille<N>` (lu d'un nombre entier ou tapé, hors de 1 à N refusé en la phrase de sa notion ; il se compare à celui qu'un minimum attend, et son rang ne sort pas) | `socle/src/grandeurs.rs` |
| suite qui tourne au fil des jours (les conseils « Le saviez-vous ? », dont chaque jour montre un, `routes::gestes::conseils`) | `SuiteQuiTourne<T>` (jamais vide, `de` ; elle rend l'élément du jour, `du_jour`, au pas premier avec N à partir de N × 0,618 : son rang ne sort pas) | `socle/src/grandeurs.rs` |
| décalage dans une suite qui tourne (« un autre » conseil du jour : `1` le suivant, `-1` le précédent, `routes::gestes::conseils`) | `DecalageDansUneSuite` (lu d'un entier signé ; il décale l'élément du jour d'une `SuiteQuiTourne` en tournant, et son nombre ne sort pas) | `socle/src/grandeurs.rs` |
| entier d'un petit langage d'un fichier (le modèle `421{code:03}` d'un compte individuel du plan comptable, `documents::plan_comptable`) | `socle::texte::EntierEcrit` (lu de son texte ; son signe, sa valeur absolue écrite en base 10, 16, 8 ou 2, le caractère qu'il code) | `socle/src/texte.rs` |
| rotation d'une page d'un PDF (`/Rotate`, un multiple de 90 degrés : ce que le relevé d'un PDF écrit en degrés, que l'import et l'atelier lisent) | `fabrique_pdf::inspection::Rotation` (en quarts de tour, ramenée à un tour) | `fabrique-pdf/src/inspection.rs` |

**Le détail**

- **montant** : une somme en euros, au centime ; une case tapée d'une charge est sa
  grandeur, lue tapée à la porte de la route, pas un texte. **Le nombre tapé**
  (Léandre, 16/11) : « les gens tapent n'importe quoi et après on convertit automatiquement ; ce qui est affiché, c'est
  ce qui a été converti ; un chiffre solide, pas du texte ». Une seule conversion, celle de la route
  (`socle::grandeurs::lu::tapee`), jamais une copie ailleurs : la virgule ou le point séparent les décimales, seule
  l'espace sépare les milliers (« 1.500 » vaut 1,5 ; « 1 500 », mille cinq cents), le signe de l'unité se tolère à la
  fin ; tout le reste se refuse en nommant la case, dans la phrase de la route (`socle::forme::case_refusee`, la seule
  phrase : « Taux AT/MP : « 1 5 » ne se lit pas : … », la case nommée comme l'écran la montre). Ce qu'on garde et ce qu'on affiche est la grandeur convertie ; `engagement::ligne::AuMontant` et `EnPourcentage` sont des lignes de paie, pas des montants. L'arrondi au centime
  est un seul, `Montant::au_centime` (la moitié vers le haut, deux décimales écrites).
- **taux** : un pourcentage appliqué à une base (le solde de la taxe d'apprentissage se lit dans la forme
  `droit::forme_bareme::SoldeTaxeApprentissage`) ; le
  taux de PAS est sa notion à lui, `droit::pas::TauxDePas`. La majoration d'une heure en plus est un taux (« une
  majoration de salaire de 25 % », L3121-36) : le taux horaire majoré est le taux horaire × (100 % + majoration) ; ce
  n'est ni le multiplicateur d'une assiette (un coefficient) ni la majoration de la caisse des congés.
- **quantité** : des heures, des cachets, des jours : trois grandeurs indépendantes ; aujourd'hui aussi
  `i64`. La quantité d'une ligne de paie (`QuantiteDeLigne`) est dans l'unité que dit sa rubrique
  (`droit::catalogue::Unite` : heures, cachets, jours, services, semaines, part du mois, unités d'un forfait ; une ligne
  au montant compte 1, et paie son montant quelle que soit l'unité, `PaiementDeLigne::une_fois`) : elle s'écrit dans son
  unité, par sa forme (`{"cachets": "2"}`), la charge comme le fichier, et la porte d'une ligne saisie la range dans
  l'unité de sa rubrique (`LigneDonnee::ranger`) ; quantité × montant unitaire = montant. Une ligne en pourcentage n'a
  pas de quantité : elle paie une part de sa base en euros (`PaiementDeLigne::Base`, `EnPourcentage.base`). Une ligne
  que le moteur compose porte ce qu'elle paie (`PaiementDeLigne`, sa quantité et son taux) : une rubrique en pourcentage
  donne une base et la part qu'elle en paie, toute autre une quantité et un montant unitaire (`PaiementDeLigne::de`) ;
  une ligne composée d'une rubrique en pourcentage a la forme d'une ligne en
  pourcentage (`LignePaie::en_pourcentage`), et la saisie d'une rubrique dit une base et un pourcentage si, et seulement
  si, son unité est le pourcentage (`FormeSaisie::de`) ; l'abonnement de transport se lit comme une ligne de cachet, sa
  part remboursée sous la quantité, son prix sous le taux (`FormeSaisie::Abonnement`, `FormeSaisie::colonne`). Une ligne importée n'est pas une ligne de paie : rattachée à sa rubrique, elle
  garde le montant que son bulletin dit (`calcul::LigneRattachee`), qui ne se recompose pas ; sa quantité et son taux imprimés se lisent dans l'unité de sa
  rubrique (`PaiementDeLigne::imprime`).
- **coefficient** : un multiplicateur sans unité, ni taux ni montant (l'abattement de la CSG, le multiplicateur de
  l'assiette d'un employeur affilié à une caisse de congés, `majoration_conges_115` et `_110` du barème, 1,115, le
  coefficient de la réduction générale, la part du mois payée, la part de sa base qu'une ligne en pourcentage paie, la
  part reçue d'une mise à jour, la part salariée d'une répartition de la tranche 1) ;
  montant × coefficient = montant ; la part du mois × le salaire mensuel (un montant unitaire) = montant ; une valeur
  livrée qu'un gabarit des conseils cite se met à l'échelle d'un coefficient, ou s'y divise (`*12`, `/31` :
  montant, montant unitaire, taux ou coefficient × coefficient, et ÷ un coefficient non nul, `NonNul<Coefficient>` : la
  grandeur gardée). Il s'arrondit
  par une fonction par règle (`au_dix_millieme`, la moitié vers le haut ; `a_decimales`, la moitié au pair) ; ses quatre
  décimales s'écrivent à part (`socle::grandeurs::decimales_ecrites`).
- **montant unitaire** : des euros par unité (par heure, par cachet, par jour) : le taux d'une ligne de paie qui se
  paie à l'unité (`TauxDeLigne::ParUnite`), le plafond de la sécurité sociale horaire, le SMIC horaire, un minimum
  conventionnel et chaque valeur des grilles des minima (`droit::minima::Minimum`, par heure, par cachet, par service,
  par journée, par semaine, par mois), la limite d'exonération d'une nuitée ou d'un repas au barème
  (`forme_bareme::FraisParZone`, `FraisDeRepas`, `LogementEtRepas`, celle d'une restauration sur le lieu de travail,
  `FraisDeRestauration`, et celle de l'hébergement provisoire d'une mobilité, par jour, `HebergementProvisoire`) ;
  quantité × montant unitaire = montant. Les frais
  à l'étranger se comptent jour par jour en grandeurs : les unités d'un jour (`Unites::reparties_sur`), ce que la ligne
  paie un jour (unités × montant unitaire), l'écart au-dessus de la limite (un montant) et son prix par unité
  (`Montant::par_unite` : montant / unités = montant unitaire).
- Une grandeur qu'un texte fixe s'écrit par son écriture constante, au socle, jamais par `du_decimal` : `Montant::euros`,
  `Taux::points`, `Taux::centiemes_de_point`, `Taux::milliemes_de_point`, `Coefficient::entier_fixe`,
  `Coefficient::dixiemes`, `Coefficient::centiemes`, `Coefficient::dix_milliemes`, `Heures::fixes`, `Heures::centiemes`, `Jours::fixes`, `Effectif::personnes`, et les constantes nommées (`ZERO`,
  `UN`, `Heures::UNE`…) ; une grandeur qu'un exemple d'un test écrit se lit de son texte
  (`socle::grandeurs::lu::en_texte`).
- Chaque grandeur porte un décimal exact, son échelle gardée ; il n'en sort qu'au socle, par ses écritures et ses
  lectures (`grandeurs::decimal`, interne au socle) : hors du socle, il ne se nomme pas.
  Ses écritures sont les modules de `socle::grandeurs::ecrit` (`texte`, `court`, `centimes`, `sans_zero`, `entier`, et
  `en_centimes`, la zone d'un format comptable), dits par l'attribut serde du champ ; la case d'un état porte la
  grandeur elle-même (`documents::tableaux_export::Val`, une forme), posée une fois par sa colonne, qui dit ce qu'elle
  reçoit (une colonne totalisée, la seule grandeur que son total additionne : `Recoit` ; un cumul se fait avant, sur des
  grandeurs, `etats_paie::CumulDuLivre`), écrite à chacune de ses portes (le texte, le JSON,
  la feuille du classeur, `classeur::Feuille::nombre`, qui prend la grandeur) ; case d'une fiche (`fiche!`, ses listes datées), elle s'écrit en nombre JSON par
  `socle::ecriture::EcritureDeCase` (les heures du forfait d'une rubrique, son plafond de cachets par mois). Le modèle : `engagement::heures_en_plus::Suites` et la route `regularisations`. La DSN
  écrit un montant, un taux et une quantité par `socle::grandeurs::ecrit::norme` (`montant` : au centime, jamais
  « -0.00 » ; `taux` : ses décimales, la moitié au pair, toutes écrites ; `quantite` : au centième, la moitié vers le
  haut, jamais « -0.00 »). Un taux se calcule par `Taux::au_pair` ; son échelle ne se pose qu'à l'écriture, par la seule écriture des
  décimales d'une grandeur, `socle::grandeurs::decimales_ecrites` (une écriture, pas un arrondi : la case d'un état, le
  coefficient de la réduction générale ; un taux de PAS par `aux_centiemes`, qui refuse plus fin que le centième).
  Dans une phrase, une grandeur s'écrit par `socle::texte`, une fonction par écriture, qui prend la grandeur : `euros`
  (« 1 234,50 € »), `pourcent` (« 1,50 % »), `virgule` (sans zéro inutile, « 151,67 »), `a_virgule` (son échelle
  gardée, « 12,50 » ; aussi la case d'un état ou d'un CSV à la française), `par_milliers` et `par_milliers_a` (ce qu'un
  conseil cite, « 4 005 », « 46,07 »), `heures_et_minutes` (« 151 h 40 ») ; un compte, `compte` ; une ancienneté, ses
  mois dits (`Anciennete::mois_dits`, `mois_dits_au_dixieme`) ; la quotité d'un contrat, `QuotiteDuContrat::dite`.
- **nombre lu** : un nombre tel qu'un fichier l'écrit ; ce sont des écritures, lues à la porte. Un nombre lu comme
  `Court` se cite dans une phrase par `Court::dit` ; l'opérande d'un gabarit des conseils se lit en sa grandeur par
  `socle::grandeurs::lu::ecrite`.

**Les identifiants**

| notion | son type | déclaré dans |
|---|---|---|
| NIR | `droit::fiche::Nir` | `droit/src/fiche.rs` |
| NTT | `Ntt` | `declarations/src/ntt.rs` |
| identifiant d'un individu | `IdentifiantDIndividu` | `declarations/src/ntt.rs` |
| individu que les DSN lues déclarent, d'une DSN à l'autre (par son NIR, à défaut son NTT ; sans l'un ni l'autre, à part : sa DSN et son rang dans elle, deux individus sans identifiant ne se fondent jamais ; dans une seule DSN, un individu est son rang, `DsnLue::contrats_de`) | `import::dsn_aem::IndividuDesDsn` | `import/src/dsn_aem.rs` |
| identité déclarée d'une personne (nom, prénoms, naissance, NIR ou NTT) | `IdentiteDeclaree` | `declarations/src/identite.rs` |
| date de naissance déclarée (un jour, ou le jour ou le mois inconnus) | `NaissanceDeclaree` | `declarations/src/identite.rs` |
| employeur lu d'une pièce (sa raison sociale, son SIRET) | `EmployeurLu` | `declarations/src/identite.rs` |
| nom déclaré (de famille), prénom déclaré (les cases de la fiche d'un salarié, bornées par la DPAE) | `NomDeclare`, `PrenomDeclare` | `droit/src/fiche.rs` |
| nom d'usage d'un salarié (la case de sa fiche, bornée par la DSN, S21.G00.30.003) | `NomDUsage` | `droit/src/fiche.rs` |
| case d'identité | `CaseDIdentite` | `declarations/src/changements_individu.rs` |
| SIREN, NIC, SIRET | `Siren`, `Nic`, `Siret` | `droit/src/fiche.rs` |
| entreprise des pièces que la compagnie dit être, quand les pièces de l'import en portent plusieurs et que rien d'autre ne le dit (par son Siren ; la référence de l'import) | `EntrepriseChoisie` | `routes/src/import.rs` |
| IBAN, BIC | `Iban`, `Bic` | `droit/src/fiche.rs` |
| numéro de contrat | `NumeroContrat` | `engagement/src/numeros.rs` |
| numéro d'engagement (l'année et un rang croissant dans l'année, 2026-1, 2026-2… ; un numéro pour nous, rien de légal, ni le numéro de contrat ; donné à la première écriture de l'engagement et jamais redonné ; ceux d'avant lui, la route `ouverture` les donne) | `NumeroDEngagement` | `engagement/src/numero_d_engagement.rs` |
| adresse d'une carte (le numéro de son engagement, le mois de l'écran qui la montre, sa sorte ; rendue avec la carte, renvoyée telle quelle par chacun de ses gestes, qui ne lisent que l'engagement qu'elle désigne ; une carte neuve n'en a pas) | `AdresseDeLaCarte` | `engagement/src/stock.rs` |
| sorte d'une carte de l'écran d'un mois (celle d'un engagement, ou le versement de rappels d'un contrat fini) | `SorteDeCarte` | `engagement/src/stock.rs` |
| mois à relire, que porte à part le refus d'un geste qui désigne ce que l'écran du mois montrait et que le mois n'a plus tel quel (la porte en fait le geste `relire`, route `saisie`) | `engagement::stock::MoisARelire` | `engagement/src/stock.rs` |
| carte d'un mois qui ne se lit pas, dont la ligne refuse, ou dont la modification ne se lit pas (son engagement, son adresse quand il a un numéro à lui seul, le refus de sa lecture) : elle reste une carte, avec ses gestes quand elle a une adresse, et ne ferme que ce qui a besoin d'elle (un total, une déclaration, un document du mois quand elle est validée) | `engagement::stock::CarteRefusee` | `engagement/src/stock.rs` |
| lignes d'un mois (la ligne de chaque carte qui se lit, et à part chaque carte sans ligne, avec son refus pour elle seule) | `routes::etapes::LignesDuMois` | `routes/src/etapes.rs` |
| carte d'un mois sans ligne, avec son refus, pour elle seule : celle d'un engagement (la carte refusée), ou celle d'un versement de rappels dont la ligne refuse ; ses gestes viennent de la route `saisie` | `routes::etapes::LigneRefusee` | `routes/src/etapes.rs` |
| ce que les étapes du mois lisent d'une carte en saisie, sans rien calculer (son salarié, son spectacle, sa nature, son modèle de contrat, son début et sa fin lus, son métier, son numéro, son établissement, et si son affiche la dit à compléter) : deux égaux, les étapes sont les mêmes, et `enregistrer-saisie` ne les rend pas (`etat_du_mois`) | `routes::etapes::LuParLesEtapes` | `routes/src/etapes.rs` |
| DPAE à faire (les embauches dont la DPAE peut partir, et à part celles que leur carte ne laisse pas lire et les mois dont le fichier ne se lit pas) | `routes::etapes::EmbauchesADeclarer` ; une embauche qui ne se lit pas, avec son refus : `EmbaucheRefusee` | `routes/src/etapes.rs` |
| mois déclaré et corrigé depuis (la paie telle que sa DSN l'a déclarée, et telle qu'elle est : ce que la DSN suivante corrige au bloc 41) | `declarations::changements_contrat::MoisCorrige` | `declarations/src/changements_contrat.rs` |
| engagements non actifs d'un mois tels que l'écran les lit (ceux qui se lisent, et le refus de chacun des autres, qui le nomme) | `routes::etapes::NonActifsDuMois` | `routes/src/etapes.rs` |
| cartes importées d'un mois (celles qui se montrent, et le refus de chaque engagement importé mis de côté, qui le nomme) | `import::mois::CartesImportees` | `import/src/mois.rs` |
| mois avec les brouillons de ses cartes validées (sa vue, l'adresse de chaque carte, chaque carte modifiée, et chaque carte dont le brouillon ne se lit pas, montrée telle qu'elle est validée, avec son refus) | `routes::mois::BrouillonsDuMois` | `routes/src/mois.rs` |
| ancienneté qu'une validation pose sur la fiche de son salarié (décidée dans le brouillon de la validation, écrite après lui) | `routes::fiches::AncienneteAPoser` | `routes/src/fiches.rs` |
| cartes de l'écran d'un mois (ses engagements qui se lisent et leurs adresses, ceux qui ne se lisent pas, ses versements de rappels et leurs adresses, et ceux qui n'en ont pas) | `engagement::etats::CartesDeLEcran` | `engagement/src/etats.rs` |
| numéros de contrat déjà pris d'une année (le plus haut de chaque salarié, et tous ceux que portent les engagements, d'ici ou repris, que l'ancien logiciel a déclarés ou sous lesquels quelque chose est parti : `former` n'en redonne aucun) | `engagement::numeros::Pris` | `engagement/src/numeros.rs` |
| clé d'une paie versée | `CleDePaieVersee` | `engagement/src/importe.rs` |
| numéro de bulletin | `NumeroDeBulletin` | `engagement/src/numeros.rs` |
| numéro d'un certificat Congés Spectacles (N CE, le premier d'une paie partie) | `NumeroDeCertificat` | `engagement/src/numeros.rs` |
| numéro d'un avenant au contrat | `NumeroDAvenant` | `engagement/src/numeros.rs` |
| rang d'une ligne parmi celles de sa carte | `RangDeLigne` | `engagement/src/ligne.rs` |
| rang d'un engagement dans l'écran de son mois (dit à partir de un) | `RangDansLeMois` | `engagement/src/saisie.rs` |
| place où un engagement est écrit (le mois du fichier qui le porte, son rang dans ce fichier ; celle d'un engagement qu'un moteur d'avant laissait dans le fichier de son ancien mois n'est pas son premier mois : il se lit au mois de ses dates et y passe au premier enregistrement) | `PlaceEcrite` | `engagement/src/stock.rs` |
| rang d'une ligne dans son état (dit à partir de un : le numéro d'ordre du registre du personnel) | `RangDansLEtat` | `documents/src/tableaux_export.rs` |
| numéro d'une écriture comptable (le rang de son mois, sa pièce, parmi les mois de la période exportée, partagé par les lignes du mois ; seuls l'écrivent le FEC, `EcritureNum`, et XIMPORT) | `NumeroDEcriture` | `documents/src/etats_compta.rs` |
| version d'un engagement (la première à sa validation, la suivante quand ce qui est parti change) | `VersionDeLEngagement` | `engagement/src/stock.rs` |
| numéro d'objet spectacle | `NumeroObjetSpectacle` | `droit/src/fiche.rs` |
| IDCC | `Idcc` | `droit/src/fiche.rs` |
| identifiant d'organisme | `IdentifiantDOrganisme` | `droit/src/organismes.rs` |
| référence d'un contrat chez l'organisme | `ReferenceDeContrat` | `droit/src/organismes.rs` |
| contrats saisis chez les organismes | `Saisies` ; un contrat saisi : `Saisie` | `droit/src/organismes.rs` |
| référence d'une adhésion | `ReferenceDAdhesion` | `droit/src/organismes.rs` |
| code caisse | `CodeCaisse` | `droit/src/organismes.rs` |
| salarié | `IdSalarie` | `droit/src/contexte.rs` |
| salarié désigné | `SalarieDesigne` | `droit/src/contexte.rs` |
| spectacle | `IdSpectacle` | `droit/src/contexte.rs` |
| compagnie | `IdDeCompagnie` | `compagnie/src/installation.rs` |
| dossier rattaché | `DossierRattache` | `compagnie/src/installation.rs` |
| boîte du poste (les messages « Un problème, une idée ? » de l'installation, le dossier `.accueil`) | `BoiteDuPoste` | `compagnie/src/problemes.rs` |
| couleur d'une compagnie | `CouleurDeCompagnie` | `compagnie/src/installation.rs` |
| PCS-ESE | `CodePcsEse` | `droit/src/fiche.rs` |
| code emploi déclaré | `CodeEmploiFt` | `droit/src/fiche.rs` |
| matricule ; celui que le moteur a donné d'office à une fiche neuve, que la fiche datée garde (`matricule_d_office`, une de ses mémoires : ni case ni note, hors de la fiche à un jour) | `Matricule` | `droit/src/fiche.rs` |
| licence | du texte : la norme ne lui donne qu'une longueur | — |
| nationalité déclarée | `CodeNationalite` | `droit/src/fiche.rs` |
| code NAF, code postal ; celui du salarié, que sa fiche garde tel qu’il est écrit (sa forme est une anomalie qui se force) | `CodeNaf`, `CodePostal`, `CodePostalDuSalarie` | `droit/src/fiche.rs` |
| pays | `CodePays` | `socle/src/pays.rs` |
| pays de résidence hors du système postal français (S21.G00.30.011, table PAY : ni la France, ni ses DROM-COM, ni Monaco) | `PaysHorsDuSystemePostal` | `socle/src/pays.rs` |
| adresse d'un salarié hors du système postal français (son pays, son code de distribution à l'étranger S21.G00.30.012, et s'il garde son domicile fiscal en France, une case à cocher, et si une convention réserve l'impôt à son pays, une autre ; la voie et la localité restent `adresse` et `commune`) | `ResidenceALEtranger`, `CodeDeDistributionALEtranger` | `droit/src/fiche.rs` |
| où habite un salarié : en France par son code postal, ou à l'étranger (`ChampsSalarie::residence`, jamais les deux : CCH-12 de S21.G00.30.009) | `Residence` | `droit/src/fiche.rs` |
| domicile fiscal d'un salarié, en France ou hors de France (CGI, art. 4 B ; `ChampsSalarie::domicile_fiscal` : hors de France, ni CSG ni CRDS, sa cotisation maladie, et la retenue à la source au lieu du prélèvement) | `DomicileFiscal` | `droit/src/fiche.rs` |
| retenue à la source d'un salarié domicilié hors de France : due, ou exclue par une convention qui réserve l'impôt à son pays (fiche net-entreprises 2981 ; la case « Impôt réservé à son pays par une convention ») | `RetenueALaSource` | `droit/src/fiche.rs` |
| lieu de mission ; le pays d'une journée à l'étranger | `LieuDeMission` | `droit/src/missions.rs` |
| territoire hors métropole d'une ligne de frais | `TerritoireHorsMetropole` | `engagement/src/ligne.rs` |
| palier de l'affectation sur un même lieu de travail | `PalierDAffectation` | `engagement/src/ligne.rs` |
| entrées de la limite des frais (la petite mécanique `frais_au_dela` : les lignes de la carte, la règle de chaque rubrique, le mois, le nom dit dans les refus, ce que chaque jour d'une limite lit hors des lignes ; ni le `Contexte`, ni la carte, ni les engagements) | `EntreesDesFrais` | `engagement/src/lib.rs` |
| ce qu'une ligne de frais à limite lit hors d'elle au jour de sa limite (les limites du barème ce jour-là, `LimitesDuBareme` ; les frais que la DFS du salarié met hors assiette, `calcul::DfsDuSalarie::frais_hors_assiette` ; la convention et son tarif) | `AuJourDesFrais` | `engagement/src/lib.rs` |
| limites d'exonération des frais qu'un barème porte à un jour (ses seules sections de frais : nuitée, repas, restauration, hébergement provisoire, hors métropole) | `LimitesDuBareme` | `engagement/src/lib.rs` |
| lieu déjà écrit qui ressemble à ce qu'on tape (le lieu tel que la compagnie l'a écrit, une fois par clé du lieu, la plus fréquente de ses écritures ; coupé autour de la partie qui ressemble, que la liste met en gras ; la ressemblance se juge par la clé du lieu de l'affectation, `engagement::affectation`, la seule) | `LieuQuiRessemble` | `engagement/src/affectation.rs` |
| monnaie | `CodeMonnaie` | `droit/src/missions.rs` |
| ce que le salarié a eu gratuitement un jour à l'étranger (le logement, des repas : ce qui réduit l'indemnité de mission, arrêté du 3 juillet 2006, art. 2, `droit::missions::reduite`), chaque fait une fois ; les repas du midi et du soir offerts (aucun, un, deux) | `Gratuites`, `RepasOfferts` | `droit/src/missions.rs` |
| commune | `CodeInsee` | `droit/src/fiche.rs` |
| courriel | `Courriel` | `droit/src/fiche.rs` |
| code de demande | `CodeDeDemande` | `documents/src/fiche_questionnaire.rs` |
| numéro Congés Spectacles d'un salarié, ou qu'il n'en a pas (sa demande d'immatriculation est à faire ; écrit `{"numero": …}` ou `{"sans_numero": true}`, un texte seul se lit comme un numéro) | `NumeroCongesSpectacles` | `droit/src/fiche.rs` |
| question de « Remplir ma fiche » (la seule déclaration du formulaire : cle, libellé, aide, forme de la réponse (une liste de pays comprise), réponse « aucun » proposée, jeton du remplissage automatique, condition, case qu'elle remplit ; celles d'une demande, `a_poser`) | `Question`, `QuestionDeclaree`, `FormeDeReponse` | `documents/src/fiche_questionnaire.rs` |
| réponse « je n'en ai pas » qu'une question de « Remplir ma fiche » propose (son libellé, et si elle est cochée à l'ouverture de la page : un précochage ne se déclare qu'avec elle) | `AucunPropose` | `documents/src/fiche_questionnaire.rs` |
| formulaire publié de « Remplir ma fiche » (un `.js` par forme, nommé par son empreinte courte, sous `atelier/site/fiche/formulaires/`) | `FormulairePublie` | `documents/src/fiche_questionnaire.rs` |
| communes publiées de « Remplir ma fiche » (un `.js` par début de code postal, sous `atelier/site/fiche/communes/`, que la page charge après un code postal) | `CommunesPubliees` | `documents/src/fiche_questionnaire.rs` |
| communes de naissance publiées de « Remplir ma fiche » (un `.js` par début de code commune, sous `atelier/site/fiche/naissance/`, que la page charge après un numéro de sécurité sociale) | `NaissancesPubliees` | `documents/src/fiche_questionnaire.rs` |
| lien de « Remplir ma fiche » (la page, et dans le fragment : formulaire, questions, code, adresse de la compagnie, objet) | `LienDeFiche` | `documents/src/fiche_questionnaire.rs` |
| exemple chiffré de la déduction forfaitaire (un cachet de la compagnie fictive de l'aperçu payé sans puis avec elle, par le calcul des bulletins : nets, coûts, base abattue ; `routes::fiches::exemple_dfs` le calcule, `lignes` seul le compose, pour le formulaire publié et le courriel) | `ExempleDfs` | `documents/src/fiche_questionnaire.rs` |
| réponse à une question (« aucun », ou ce que la personne a écrit), la réponse lue, ce que la relève en tire | `Reponse`, `ReponseLue`, `FicheDesReponses` | `documents/src/fiche_questionnaire.rs` |
| identifiant de courriel | `IdDeCourriel` | `envois/src/envoi.rs` |
| courriel envoyé | `envois::envoi::Message<Pour>` | `envois/src/envoi.rs` |
| expéditeur d'un courriel lu | `envois::courriel_lecture::Expediteur` | `envois/src/courriel_lecture.rs` |
| version du logiciel | `compagnie::maj::VersionDuLogiciel` | `compagnie/src/maj.rs` |
| version de la forme du coffre (`coffre.bin`, `version` : seule celle de ce logiciel se lit, une autre se refuse) | `compagnie::coffre::VersionDuCoffre` | `compagnie/src/coffre.rs` |
| ce qu'un fichier scellé par le coffre (le jeton de Google) relit, et ce qui s'écrit à sa place quand il l'était par l'ancienne clé du poste | `compagnie::coffre::Deprotege` | `compagnie/src/coffre.rs` |
| paramètres de la dérivation du mot de passe du logiciel (scrypt : `n`, `r`, `p`, que `coffre.bin` écrit en nombres) | `compagnie::coffre::ParametresDuCoffre` (bornés à leur lecture, les refus dans l'ordre d'OpenSSL ; ceux de la bibliothèque, `scrypt::Params`) | `compagnie/src/coffre.rs` |
| qui ouvre le coffre d'une compagnie, donc le seul mot de passe du logiciel qu'elle accepte (la sienne, que dit son nom ; `routes::coffre::qui_ouvre` le dit) | `compagnie::demande::QuiOuvre` | `compagnie/src/demande.rs` |
| demande du mot de passe du logiciel (lequel, de qui, pour quel geste ; la même dans la page et le terminal, et dans le refus d'un mot de passe faux ; composée par `routes::coffre::demande`) | `compagnie::demande::DemandeDuMotDePasse` | `compagnie/src/demande.rs` |
| échec d'une mise à jour | `EchecDeMiseAJour` | `compagnie/src/maj.rs` |
| ce que l'éditeur apprend d'une mise à jour qui n'aboutit pas (son `EchecDeMiseAJour`, écrit par son mot, la version visée ; l'écran n'en dit rien, l'ouverture le note en incident une fois par processus pour chaque échec et version visée, depuis une compagnie dont l'envoi est actif : `maj::noter_l_echec_pour_l_editeur`) | `EchecPourLEditeur` | `compagnie/src/maj.rs` |
| catalogue des fictives d'une version (`logiciel/donnees/fictives-livrees.json`, que « Publier » écrit : le dossier, le nom et le lieu de chaque fictive livrée, qui fait sa tuile avant qu'elle soit là), une de ses fictives | `CatalogueDesFictives`, `FictiveDuCatalogue` | `compagnie/src/installation.rs` |
| ce qu'un clic demande d'une fictive livrée (la recevoir, absente ; la remettre à zéro) | `DemandeDeFictive` | `compagnie/src/maj.rs` |
| avancement d'une fictive qui se télécharge (la phrase, reçus, attendus, la progression ; `fini` une fois posée) | `AvancementDesFictives` | `compagnie/src/maj.rs` |
| numéro du ticket qui suit un retour chez l'éditeur (que le serveur du filet rend ; pas le numéro du retour, `NumeroDeRetour`) | `NumeroDeTicket` | `compagnie/src/editeur.rs` |
| système | `Systeme` | `compagnie/src/maj.rs` |
| clé d'archive | `CleDArchive` | `compagnie/src/maj.rs` |
| lieu où tourne une installation (le navigateur de la démo en ligne, un poste, la fabrique des fictives : l'installation d'un rejeu ou du banc) | `LieuDuLogiciel` | `compagnie/src/demo.rs` |
| conditions d'utilisation, lues dans la page du site (`atelier/site/utilisation/index.html`, le même fichier pris dans le moteur) : leur titre, leur tête, leurs parties, leur version | `ConditionsDUtilisation` | `routes/src/accueil/conditions.rs` |
| version des conditions d'utilisation : l'empreinte de leur texte lu | `VersionDesConditions` | `routes/src/accueil/conditions.rs` |
| acceptation des conditions par une installation (`.conditions.json`, à côté de `logiciel/`) : la version acceptée et le jour | `AcceptationDesConditions` | `routes/src/accueil/conditions.rs` |
| porte d'un dépôt chez un organisme (joué, ou envoyé au monde) | `envois::branchement::Porte` | `envois/src/branchement.rs` |
| dépôt ouvert le jour réel de la machine (sans lui, le transport d'un dépôt ne part pas) | `envois::branchement::AuJourDuJour` | `envois/src/branchement.rs` |
| escalier d'une route qui va à un organisme (« Une marche après l'autre ») : chaque marche ouvre la compagnie (celle de la route, rouverte), ou se fait dans celle que l'appelant tient (l'outil de dépôt de l'atelier ; un dépôt joué, dans la marche où il est demandé), fait ce qu'on lui donne et la ferme ; entre deux marches, le transport porte la lettre ou rapporte les retours, un humain tape le mot de passe | `routes::guichet::Escalier` | `routes/src/guichet.rs` |
| ce que la porte sert d'une route : sa fonction, en une marche, ou en escalier, qui va à un organisme hors de toute marche et prend ses marches par l'escalier (une route de la compagnie : `deposer`, `demander-taux`, `ouverture`, `suivre-depot`, `bilan-repetition`, `arret-signaler`, `fin-contrat-signaler`) | `Service` | `routes/src/lib.rs` |
| ce qu'une compagnie au monde va chercher à la boîte d'un organisme (la compagnie, le client de sa consultation, le canal, la plage, tout ou les seuls neufs, le flux d'une DPAE) : l'aller, hors de toute marche, n'écrit rien ; ce que la plate-forme a rendu (ses annonces, ses pièces et leurs octets, ce qu'elle n'a pas rendu, ce qui a empêché de la lire), que le rangement, dans une marche, archive et range en jugeant sur ce qu'il lit lui-même | `ALaBoite`, `Rapporte` | `envois/src/releve_retours.rs` |
| la relève en deux temps, la seule forme d'un geste qui va chercher la réponse d'un organisme : ce qu'on va chercher (l'aller, hors de toute marche, et le rangement de ce qu'il rapporte, dans la marche suivante, qui fait ses suites) ; ce qui reste à faire après la première marche (ce qu'elle a lu, ce qu'il y a à chercher, ce qui finit, ou ce qui se fait sans la compagnie si elle ne se rouvre pas) | `routes::guichet::AChercher`, `ApresLaBoite` | `routes/src/guichet.rs` |
| ce que l'aller a lu de la liste d'une plate-forme (la plage, complète ou non, et jusqu'où elle a été lue) ; une pièce annoncée que l'aller n'a pas rapportée (la plate-forme muette, la pièce retirée, une panne) | `PlageListee`, `PieceRatee` | `envois/src/releve_retours.rs` |
| numéro d'ordre d'un signalement tel qu'il arrive à la marche qui l'écrit : dit (la charge, la pièce partie qu'on refait), ou le prochain, sur les bilans déjà rangés (ce qui a empêché de lire la plate-forme, ce que leur rangement a dit) | `OrdreDuSignalement` | `routes/src/imprevus.rs` |
| ce que le passage de l'ouverture fait, décidé sur ce que sa marche lit (arrêté, la sauvegarde seule, ou entier, et alors la compagnie lue et ce qu'il fait), par une seule fonction que ses deux marches lisent ; les canaux où elle va (celui des DSN, celui des DPAE, ou les deux, jamais aucun) ; les retours qu'elle va chercher (la boîte de chaque canal dont l'accès est posé, ou ce qui a empêché de la lire) ; ce qu'elle en a rapporté, puis rangé, canal par canal (et l'étape de l'aller) | `DecisionDuPassage`, `LesCanaux`, `RetoursAChercher`, `RetoursDesCanaux` | `routes/src/gestes/ouverture.rs` |
| un dépôt parti que sa phrase attend (ce qu'il est, son mode, ce qu'il a fait), que ses retours à aller chercher ne font jamais refuser | `Parti` | `routes/src/depots.rs` |
| marque qu'une marche pose sur ce qu'elle décide et que les marches d'après finissent (en mémoire, tombée avec son garde ; une autre marche qui la trouve attend hors de toute marche, puis relit) ; ce qui se marque (ce qui dit si deux marques sont la même chose, son registre) ; le registre d'une sorte de marques ; ce qui se fait en plusieurs marches une fois à la fois par compagnie (la demande de taux d'un salarié, écrite et pas encore conclue) | `routes::guichet::Marque`, `Marquable`, `Registre`, `EnCours` | `routes/src/guichet.rs` |
| lettre au guichet (au monde seulement : une lettre jouée n'y va pas) : postée, son reçu pas encore agrafé (une marque) ; ce qui posterait la même déclaration attend son reçu, puis relit le journal ; ce qu'elle déclare et pour quelle compagnie, qui dit si deux lettres sont la même quel que soit leur fichier (une DSN : sa nature, son mois ou son événement, son établissement ; deux signalements réels de la compagnie, quels qu'ils soient ; une DPAE : ses embauches, le salarié et son contrat) | `routes::guichet::AuGuichet`, `DeclarationAuGuichet` | `routes/src/guichet.rs` |
| garde de l'horloge : la preuve que la racine est une compagnie fictive, vérifiée une fois en tête de sa marche et exigée de tout ce qui agit, et le jour qu'elle joue (chaque pas ouvre la compagnie à ce jour) | `routes::horloge::HorlogeFictive` | `routes/src/horloge.rs` |
| ce que la marche qui poste rend (la préparation d'un dépôt) : la lettre postée, le mot de passe d'un réel à taper avant d'écrire, la déclaration dont une lettre attend encore son reçu, ou l'essai d'une mensuelle au monde dont l'ordre attend les bilans de la plate-forme, que la marche qui les range prépare de nouveau ; la lettre postée (ce que le transport porte, la copie où son reçu s'agrafe, au guichet si elle va au monde) ; le reçu agrafé, dont la suite se fait dans la marche d'après, ou dans la même pour une lettre jouée (sur la compagnie de l'escalier, ou sans elle si elle ne se rouvre pas) | `Preparation`, `Postee`, `Agrafee` | `routes/src/gestes/depot_acte.rs` |
| demandes de taux de PAS qui partent l'une après l'autre (celles qui restent, ce qu'on en sait déjà) ; une demande écrite qui attend de partir (sa ligne, son fichier, le nom de son salarié) ; ce que la marche de la suite d'une DPAE laisse (ce que l'appelant a rendu, ou les demandes à faire partir) ; ce qu'un tour de dépôt laisse (le dépôt joué fini, ou ce que sa préparation a rendu) | `Demandes`, `routes::gestes::depot_acte::DemandeEcrite`, `Ensuite`, `TourDuDepot` | `routes/src/gestes/depot_acte.rs` |
| lettre d'un dépôt, telle que la préparation l'a décidée (la porte, le client de l'organisme, les octets qui partent) : le transport la porte sans rien lire de la compagnie | `envois::depot_acte::LettreDeDepot` | `envois/src/depot_acte.rs` |
| ce que la ligne du journal dira d'un dépôt, accepté ou refusé | `envois::depot_acte::DetailDuDepot` | `envois/src/depot_acte.rs` |
| sorte d'une copie | `SorteDeCopie` | `compagnie/src/installation.rs` |
| clé d'incident | `CleDIncident` | `compagnie/src/incidents.rs` |
| canal d'un incident de la page | `CanalDeLaPage` | `compagnie/src/incidents.rs` |
| témoin de la séance d'une fenêtre (dans son dossier sur le poste, un par port de sa page : deux fenêtres qui partagent un dossier ont chacune le sien) : son début, la dernière minute où elle vivait, la version, la compagnie ouverte, sa dernière panique et ses dernières actions ; posé à l'ouverture, levé par la fermeture voulue (le bouton, la croix, la mise à jour, la fin que le système demande à l'arrêt du poste ou à la fin de la session) ; trouvé au lancement suivant sur le même port, il devient l'incident « fermeture inattendue », sauf si le système a redémarré depuis sa dernière minute, et se lève alors sans rien dire | `Temoin` | `compagnie/src/fermeture.rs` |
| ce que la fenêtre sait du témoin d'une séance d'avant : lu, ou la phrase qui dit qu'il ne se lit pas ; la séance d'avant qui ne s'est pas fermée, poste non redémarré depuis : son témoin lu, et pourquoi on n'a pas su dire si le poste a redémarré, quand on ne l'a pas su | `TemoinLu` ; `Precedente` | `compagnie/src/fermeture.rs` |
| ce qu'un incident déjà parti a été revu sur le poste depuis son départ, dans le délai d'un doublon compté depuis ce départ (combien de fois, la dernière) : cela ne part pas, la ligne garde ce qui est parti ; ce que `noter` a fait d'un incident (sa ligne, neuve ou comptée sur une ligne déjà là : seule une ligne neuve fait partir quelque chose) | `DepuisLeDepart` ; `Notee` | `compagnie/src/incidents.rs` |
| la configuration du signalement d'un poste (`config/diagnostic.json` : l'envoi des incidents, l'identité du poste, son serveur, les années dont le nombre de paies est parti), lue une fois par geste et case par case : une case illisible garde ce qui y est écrit et ne touche qu'elle | `ConfigDiagnostic` | `compagnie/src/incidents.rs` |
| origine d'un appel | `OrigineDeLAppel` | `compagnie/src/diagnostic.rs` |
| numéro de poste | `NumeroDePoste` | `compagnie/src/incidents.rs` |
| signal de vie d'un poste (son numéro et sa version, partis chez l'éditeur au plus une fois par jour d'ouverture, sous l'interrupteur des incidents, pour compter les postes qui se servent du logiciel) : ce qu'un passage en a fait (parti, pourquoi pas, l'erreur qui fera recommencer) | `compagnie::signal_de_vie::BilanDeVie` | `compagnie/src/signal_de_vie.rs` |
| origine de l'identité du poste | `OrigineDeLIdentite` | `compagnie/src/editeur.rs` |
| secret | `Secret` | `socle/src/secret.rs` |
| numéro de retour | `NumeroDeRetour` | `compagnie/src/editeur.rs` |
| identifiant d'un message | `IdDeMessage` | `compagnie/src/problemes.rs` |
| numéro d'un message de l'éditeur (celui du ticket `message` qui le porte chez l'éditeur ; le poste retient par lui ceux qu'il garde) | `NumeroDeMessage` | `compagnie/src/editeur.rs` |
| message de l'éditeur à un poste (à tous, à ce poste, ou aux postes restés sur une vieille version), gardé dans la boîte du poste : son numéro, son texte entier, son jour, s'il est lu ; relevé à l'ouverture d'une compagnie, sous son interrupteur, jamais au lancement (`problemes::relever_messages`) ; montré, tant qu'il n'est pas lu, dans la boîte de l'ouverture d'une compagnie (`rappels`, un rang chacun : `routes::messages::MessageDit`), avec son geste « Lu » (`message-lu`), qui le note lu dans la boîte du poste (`problemes::message_lu`) | `MessageDeLEditeur`, `MessageDit` | `compagnie/src/problemes.rs`, `routes/src/messages.rs` |
| le chrono des problèmes réglés : combien de problèmes signalés une mise à jour publiée a réglés ces 90 derniers jours, et en combien de jours en moyenne, du message à la publication ; demandé au filet au même passage que les messages, sans rien envoyer, gardé dans la boîte du poste (`journal/chrono-editeur.json`) et dit en tête de « Un problème, une idée ? » (`routes::filet::chrono_dit`), rien sous cinq problèmes ni sept jours après son relevé ; la forme de la réponse ne change plus | `ChronoDesProblemes` | `compagnie/src/editeur.rs`, `compagnie/src/problemes.rs` |
| étiquette de caviardage | `EtiquetteDeCaviardage` | `compagnie/src/incidents.rs` |
| identifiant de la DILA | `IdDila` | `droit/src/dila.rs` |
| identifiant d'un article de LEGI (un `IdDila` de la seule famille LEGIARTI) | `Legiarti` | `droit/src/dila.rs` |
| identifiant d'un article de KALI, un article de convention (un `IdDila` de la seule famille KALIARTI) : celui d'un article du texte d'une convention (`ArticleDeLaConvention`), de l'article que la route `convention` ouvre (sa charge) et de son adresse (`droit::texte_de_convention::adresse`) | `Kaliarti` | `droit/src/dila.rs` |
| article d'un code sur Légifrance, que la source d'une valeur cite (`Source::legifrance`, où se dit son article, et pas encore dans `article`) : son code, son numéro et son LEGIARTI, relevés par `moteur-atelier releve-codes` ; il fait le nom du passage (« Code du travail, art. L. 1243-2 », `Source::nom_du_passage`, la seule rédaction d'un passage recopié : `Source::recopie`) et son adresse | `ArticleDeLegifrance` | `droit/src/dila.rs` |
| numéro d'un article de code (« L1243-2 », « 81 ») : la lettre de sa partie, quand son code en a une, et son numéro, lus à sa porte ; il se lit « L. 1243-2 » | `ArticleDeCode` | `droit/src/dila.rs` |
| code de loi dont une source cite un article, sous le nom de l'entrepôt LEGI (`travail`, `securite-sociale`, `impots`) : son nom et le dossier des sources de son relevé, les seuls, que l'atelier reprend (`atelier/src/releve/codes/textes.rs`) | `CodeDeLoi` | `droit/src/dila.rs` |
| livraison de la DILA | `LivraisonDila` | `atelier/src/releve/entrepot_dila.rs` |
| trou dans les livraisons de LEGI : celles que le serveur servait à la moisson précédente (l'entrepôt en garde la liste), que l'entrepôt n'a pas lues et que le serveur ne sert plus ; le relevé d'un code n'est alors pas complet | `TrouAvantLesServies` | `atelier/src/releve/codes.rs` |
| état d'un texte de la DILA | `EtatDuTexteDila` | `droit/src/dila.rs` |
| type d'une capture | `TypeDeCapture` | `compagnie/src/problemes.rs` |
| rubrique de la norme | `RubriqueDeLaNorme` | `droit/src/natures.rs` |
| comment une valeur écrite dans une déclaration se lit (une date JJMMAAAA, un nombre au point décimal, une heure HHMM) : pour une rubrique de la DSN, relevé au classeur de la norme ; pour une zone de la DPAE, dit par son dessin (`dpae::DESSIN`) ; il dit comment elle se montre en clair | `FormeEnClair` | `declarations/src/formats.rs` |
| bloc de la norme DSN (`S21.G00.40`), la rubrique sans son numéro ; le tableau des usages dit son nom (`blocs`) | `BlocDeLaNorme` | `droit/src/natures.rs` |
| rangée d'une déclaration en clair (une DSN, un signalement, une DPAE) : le titre de la partie qui commence (un bloc, une embauche), ou un morceau du fichier tel qu'il est écrit, ce qu'il est et ce qu'il dit (`declarations::en_clair`, que montre `fichier-de-la-declaration`) | `RangeeEnClair` | `declarations/src/en_clair.rs` |
| zone du dessin d'enregistrement de la DPAE (Format 120) : son nom à la norme, ses positions, ce qu'elle est, comment sa valeur se lit et ses codes ; la seule table des positions (`dpae::DESSIN`) | `ZoneDuDessin` | `declarations/src/dpae.rs` |
| nom de fichier | `NomDeFichier` | `socle/src/fichiers.rs` |
| chemin relatif | `CheminRelatif` | `socle/src/fichiers.rs` |
| nom d'un fichier d'export | `documents::etats_paie::NomDExport` | `documents/src/etats_paie.rs` |
| chemin d'un texte déposé : tel qu'écrit, et son fichier lu une fois en `CheminRelatif` à sa porte, que rien ne relit | `droit::source::CheminDepose` | `droit/src/source.rs` |
| texte qu'une source cite (`Source::texte`), lu à la porte de la source, une fois : un article d'une convention, par son IDCC et son identifiant (`Convention`, un `Idcc` et un `Kaliarti`, qui ouvre la convention à cet article ; écrit `idcc`, `article`, sans `fichier` : le texte est celui que le logiciel envoie, `conventions/`) ; ou un texte déposé (`Depose`, son `CheminDepose`, l'article tel qu'écrit s'il en nomme un, un `TexteDit`, et l'IDCC d'une transcription de convention) ; la citation de la source, elle aussi, est un `TexteDit`, jamais vide | `droit::source::TexteCite` | `droit/src/source.rs` |
| dossier de la sauvegarde dans le Drive | `compagnie::sauvegarde::DossierDuDrive` | `compagnie/src/sauvegarde.rs` |
| identité d'une compagnie sur le Drive | `compagnie::sauvegarde::IdentiteSurLeDrive` | `compagnie/src/sauvegarde.rs` |
| marque du dossier d'une compagnie dans le Drive | `envois::drive::MarqueDuDossier` | `envois/src/drive.rs` |
| poste nommé sur le Drive (`poste:` et l'identité du poste, `poste.txt`, jamais un secret ni un nom) | `compagnie::sauvegarde::PosteSurLeDrive` | `compagnie/src/sauvegarde.rs` |
| main sur le Drive d'une compagnie : le seul poste qui sauvegarde dans son dossier, et depuis quand | `compagnie::sauvegarde::LaMain` | `compagnie/src/sauvegarde.rs` |
| ce poste n'a pas la main (un autre poste la tient depuis une date, ou elle ne se lit pas), tel que le dernier passage l'a noté dans l'index ; tant qu'il le dit, ce poste ne sauvegarde pas sur le Drive, et la compagnie s'y sert comme avant | `compagnie::sauvegarde::SansLaMain` | `compagnie/src/sauvegarde.rs` |
| geste « Prendre la main » que le bandeau propose à côté de ce qui persiste de la sauvegarde | `routes::veille::PrendreLaMain` | `routes/src/veille.rs` |
| Drive lu, que le moteur garde pour la session de la compagnie (en mémoire, jamais dans un fichier) : le compte lié, les dossiers vus (ou ce qui ne s'est pas lu) et l'heure de la lecture ; lu en fond à l'ouverture, relu par « Actualiser » (`drive-actualiser`), après « Supprimer… » et « Prendre la main… », et à la fin d'une sauvegarde ; `drive-etat` le montre | `routes::drive::DriveLu` | `routes/src/drive.rs` |
| ce qui tient une compagnie ouverte (la fenêtre : sa veille, ses envois en fond, son journal) et la lâche quand une route remplace son dossier sous elle (`drive-prendre-la-main`), passé à la route par ses options ; en ligne de commande, rien ne la tient | `routes::enveloppe::LacherLaCompagnie` | `routes/src/enveloppe.rs` |
| récupération du Drive par « Prendre la main » quand un autre poste tient la main (ou qu'elle ne se lit pas) : le dossier de la compagnie revient dans un dossier caché à côté (`.recuperee-…`, par `restauration::restaurer`), ce qui est propre au poste y passe (le coffre, le jeton Google, les journaux), puis les deux dossiers s'échangent et l'ancienne compagnie s'efface, sans copie de côté (ce qu'elle a écrit sans la main est perdu, et la boîte le dit avant) ; ce qu'elle a fait (pas au bout, pas échangée, échangée) ; un échange coupé se répare au lancement | `compagnie::recuperation::Recuperation` | `compagnie/src/recuperation.rs` |
| main sur le dossier du Drive qu'une reprise allée au bout garde (rien à prendre, déjà la sienne, prise, pas prise et pourquoi), à l'accueil (`drive-reprendre`, que `moteur restaurer` sert sous un nom de commande) | `compagnie::restauration::MainDeLaReprise` | `compagnie/src/restauration.rs` |
| sous-dossier du Drive (son nom, son identifiant, sa marque) | `envois::drive::SousDossier` | `envois/src/drive.rs` |
| dossier du Drive demandé par son identifiant : en place avec sa marque, ou retiré (corbeille, disparu) | `envois::drive::DossierEnPlace` | `envois/src/drive.rs` |
| dossier sous la racine du Drive, tel que la vue le montre ; ce qu'il est : `GenreDuDossier` | `compagnie::sur_le_drive::DossierVu` | `compagnie/src/sur_le_drive.rs` |
| fichiers d'un dossier du Drive, par nom, homonymes compris | `envois::drive::FichiersDuDossier` | `envois/src/drive.rs` |
| corbeille du Drive, à part du client | `envois::drive::Corbeille` | `envois/src/drive.rs` |
| reprise du Drive pas finie sur ce poste | `compagnie::restauration::RepriseEnCours` | `compagnie/src/restauration.rs` |
| geste d'un écran de la reprise du Drive (la charge de sa route) | `GesteDeLaReprise` | `routes/src/accueil/drive.rs` |
| geste de l'écran du Drive d'une compagnie (la charge de sa route : supprimer un dossier, prendre la main) | `GesteDuDrive` | `routes/src/drive.rs` |
| provenance du coffre d'une compagnie restaurée (descendu du Drive, ou déjà là : seul le premier se met de côté) | `compagnie::restauration::OrigineDuCoffre` | `compagnie/src/restauration.rs` |
| ce que la page fait de la réponse d'un geste (poser l'écran rendu, le poser sous les gestes de l'écran, relire, ouvrir la compagnie, la relire entière quand elle revient changée, garder l'écran tel qu'il est et proposer le fichier écrit) | `ApresLeGeste` | `routes/src/ecran.rs` |
| un geste qui n'a pas fini et se refait, avec son délai (`apres` : attendre, `relire_ms`) | `Attente` | `routes/src/ecran.rs` |
| ce qu'on attend d'un dépôt pas encore tranché (relire sa route dans un délai, tant que son suivi n'a pas passé le sien depuis le dépôt : le bilan d'un dépôt réel, le compte rendu d'un test) | `routes::depots::AttenteDuRetour`, `routes::depots::SuiviDuRetour` | `routes/src/depots.rs` |
| déplacement du logiciel demandé, qui attend de partir (le dossier où il va ; posé en ligne de commande, il part au lancement suivant, et s'annule) | `compagnie::deplacement::Demande` | `compagnie/src/deplacement.rs` |
| ce que la vérification d'un déplacement conclut (déjà là, ou possible vers ce dossier) | `compagnie::deplacement::Verdict` | `compagnie/src/deplacement.rs` |
| déplacement du logiciel en cours (d'où, où, l'étape écrite avant d'être faite ; tant qu'il est là, rien ne s'ouvre dans ces deux dossiers ; sa reprise regarde les dossiers, pas seulement l'étape) | `compagnie::deplacement::DeplacementEnCours` | `compagnie/src/deplacement.rs` |
| étape d'un déplacement en cours (attente, renommage) | `compagnie::deplacement::Etape` | `compagnie/src/deplacement.rs` |
| charge du déplacement du logiciel (le dossier où il va, et, sous OneDrive, qu'on le sait) | `ChargeDeplacer` | `routes/src/accueil/deplacement.rs` |
| ce que rend « rendre le logiciel portable » (sa phrase : ce qu'il reste à faire, copier soi-même le dossier ; le dossier) | `LogicielPortable` | `routes/src/accueil/deplacement.rs` |
| ce qu'un déplacement en cours est pour une installation (rien, lu et la nommant, illisible et elle marquée) | `compagnie::deplacement::Ici` | `compagnie/src/deplacement.rs` |
| issue d'un déplacement (déplacé, resté entier, coupé) | `compagnie::deplacement::Issue` | `compagnie/src/deplacement.rs` |
| dernier déplacement du logiciel, ou la fin de celui qui vient de se faire (sa date, d'où, où, son issue, sa phrase) | `compagnie::deplacement::Dernier` | `compagnie/src/deplacement.rs` |
| geste de l'écran « où est le logiciel » (la charge de sa route : le dossier à saisir, ou celui des Documents) | `VersLeDossier` | `routes/src/accueil/deplacement.rs` |
| sorte d'une erreur de Google pour un fichier demandé (du fichier, passagère, arrêt — autorisation ou non) : le seul classement de la restauration | `envois::drive::SorteDErreur` | `envois/src/drive.rs` |
| pourquoi une restauration s'est arrêtée en route (hors ligne, autorisation perdue, refus de Google, verrou perdu) | `compagnie::restauration::ArretDeLaRestauration` | `compagnie/src/restauration.rs` |
| verrou d'une restauration du Drive sur un dossier (une à la fois, d'un processus à l'autre) | `compagnie::restauration::VerrouDeRestauration` | `compagnie/src/restauration.rs` |
| entrée mise de côté au tri d'un import | `import::tri::MiseDeCote` | `import/src/tri.rs` |
| raison d'une mise de côté | `import::tri::RaisonDeMiseDeCote` | `import/src/tri.rs` |
| titre d'un contrat que PuppetPaie fabrique (celui d'un modèle de base, ce qui reconnaît un contrat à l'import) | `documents::contrat_ecrit::TitreDeContrat` | `documents/src/contrat_ecrit.rs` |
| clé de dépôt du banc | `routes::scenario::CleDeDepot` | `routes/src/scenario.rs` |
| fichier d'une pièce du banc | `routes::scenario::FichierDeLaPiece` | `routes/src/scenario.rs` |
| geste joué par le rejeu et ce qu'il a pris (son numéro, sa route ou son genre, sa durée, les compteurs d'une route : le plafond de temps d'un geste) | `routes::scenario::GesteRejoue` | `routes/src/scenario.rs` |
| temps d'une sorte de geste au rejeu (sa route ou son genre, combien de fois, son temps en tout, son plus long geste : le chronomètre d'un lot) | `routes::scenario::TempsDUneSorte` | `routes/src/scenario.rs` |
| ce que joue un geste du scénario (un geste du banc, une route, un nom qui n'est celui d'aucune route) | `routes::scenario::CeQueJoueLeGeste` | `routes/src/scenario.rs` |
| différence entre deux formes écrites (le chemin d'une valeur, sa valeur de chaque côté : la comparaison de deux installations, `scenario comparer`) | `socle::ecriture::Difference` | `socle/src/ecriture.rs` |
| une valeur rendue sans ses cases vides (absent et `null` se confondent) : une carte dans la réponse d'une route | `socle::ecriture::SansLesVides` | `socle/src/ecriture.rs` |
| empreinte | `Empreinte` | `socle/src/fichiers.rs` |
| empreinte d'une saisie | `EmpreinteDeSaisie` | `socle/src/fichiers.rs` |
| empreinte courte | `EmpreinteCourte` | `socle/src/fichiers.rs` |
| empreinte MD5 | `EmpreinteMd5` | `envois/src/drive.rs` |
| identifiant de flux | `IdDeFlux` | `envois/src/retours.rs` |
| identifiant d'un envoi | `IdDEnvoi` | `envois/src/journal.rs` |
| nature d'un retour | `NatureDuRetour` | `envois/src/retours.rs` |
| identifiant d'un retour (`flux.retour.id`, le dernier segment de l'adresse de sa pièce) | `IdDuRetour` | `envois/src/retours.rs` |
| clé d'un retour (son flux et son identifiant ; sans identifiant, son flux, sa nature, son OPS, sa publication ; tirée de son annonce, jamais écrite) | `CleDuRetour` | `envois/src/retours.rs` |
| format d'une pièce de retour | `FormatDuRetour` | `envois/src/retours.rs` |
| pièce de retour qui ne se lit pas | `PieceIllisible` | `envois/src/retours.rs` |
| type d'une information collective | `TypeDInformationCollective` ; celui qu'un rapport donne : `TypeDInformationLu` | `envois/src/retours.rs` |
| genre d'un retour métier OC | `GenreDeRetourOc` | `envois/src/retours.rs` |
| canal des retours | `CanalDesRetours` | `envois/src/releve_retours.rs` |
| ce que Google dit de son erreur par sa raison, lue à la porte (l'autorisation perdue, le jeton refusé, une permission qui manque, le Drive plein, un fichier refusé, la limite de débit) | `RaisonDeGoogle` | `envois/src/drive.rs` |
| sorte d'un refus de la boîte courriel (le mot de passe refusé, la boîte injoignable, autre) ; le refus et sa sorte : `RefusDeLaBoite` | `SorteDeRefusDeLaBoite` | `envois/src/courriel.rs` |
| serveurs d'une boîte courriel (IMAP et SMTP, chacun son port), tels que la compagnie les a dits (`config/courriel.json`) ou qu'une messagerie les livre | `Serveurs` | `envois/src/courriel.rs` |
| les serveurs qui valent pour une adresse de boîte courriel : aucuns, des serveurs lus (ceux que le fichier écrit pour elle, sinon ceux de la page de sa messagerie), ou un fichier écrit qui ne se lit pas (il se saisit de nouveau) | `ServeursDeLaBoite` | `compagnie/src/boite.rs` |
| messagerie dont la page d'aide est déposée (`messageries-base.json`) : son nom, les domaines de ses adresses, ses serveurs, ce qu'elle dit du mot de passe d'un logiciel de messagerie | `Messagerie` | `compagnie/src/boite.rs` |
| ce qu'une messagerie dit du mot de passe d'un logiciel de messagerie, avec sa source | `MotDePasseDeLaMessagerie` | `compagnie/src/boite.rs` |
| une demande de la page dans un onglet du navigateur, sans serveur ; la réponse que la fenêtre lui sert : `ReponseALOnglet` ; la première page que l'hôte demande, la fenêtre née : `PremierePageDeLOnglet` | `DemandeDeLOnglet` | `moteur/src/interface/onglet.rs` |
| ce que fait « choisir un dossier », un geste de la fenêtre (`choisir_dossier`, offert seulement quand la fenêtre Tauri l'a posé) : le sélecteur de dossier du système, ouvert sur le dossier donné s'il en est un ; le dossier choisi, ou rien si l'on a annulé | `moteur::interface::ChoisirUnDossier` | `moteur/src/interface/mod.rs` |
| l'écran partagé avec l'agent : le geste qu'il demande (regarder, cliquer sur un repère, remplir une case), celui qu'une page de la fenêtre a pris et le dernier signe qu'elle y travaille, celui qu'aucune page n'a rendu (pas pris, ou pris par une page qui s'est tue) ; la charge de l'outil `route` du serveur d'outils (la route, sa charge, la compagnie), écrite en demande de `moteur route` | `routes::mcp::GesteALEcran`, `moteur::interface::EcranPartage`, `moteur::interface::GestePris`, `routes::mcp::GestePasFait` ; `routes::mcp::ChargeRoute`, `routes::enveloppe::DemandeEcrite` | `routes/src/mcp.rs`, `moteur/src/interface/mod.rs`, `routes/src/enveloppe.rs` |
| le canal du mot de passe d'une route que l'agent fait servir hors de la fenêtre : il ne le tape jamais, la personne le tape dans la fenêtre | `compagnie::demande::ParLaFenetre` | `compagnie/src/demande.rs` |
| ce qui arrête un envoi SMTP (la réponse négative et son code, le délai, le TLS, l'échange interrompu), avant sa phrase ; le dialogue SMTP sur un flux : `Smtp`, une réponse : `ReponseSmtp`, ce que le serveur offre : `Extensions` | `ArretDeLEnvoi` | `envois/src/courriel.rs` |
| ce qu'on faisait quand un organisme ou Google a mal répondu (s'identifier, relever, déposer, se servir du Drive, lier Google : la phrase de la panne en suit le conseil) | `CeQuOnFaisait` | `envois/src/transport.rs` |
| plage d'un relevé des retours | `PlageDuReleve` | `envois/src/releve_retours.rs` |
| jusqu'où le dernier relevé complet a lu | `ReleveComplet` | `envois/src/releve_retours.rs` |
| cadence d'un service de recherche (l'heure minimum du prochain appel, `Expires` ; l'étendue maximum d'une plage, `Accept-Ranges` : guide de l'API DSN v6.9, § 8.3) | `Cadence` | `envois/src/releve_retours.rs` |
| étape d'une ouverture et ce qu'elle a duré (la trace de l'ouverture les porte, dans l'ordre) | `EtapeMesuree` | `routes/src/gestes/ouverture.rs` |
| plate-forme de net-entreprises | `EnvironnementNetEntreprises` | `envois/src/releve_retours.rs` |
| ce qu'une relève a à dire (ses incidents, ce que ses retours laissent à faire, la conduite à tenir après un signalement refusé ; chaque route qui relève le rend en entier, la demande de taux partie avec une DPAE sans la conduite) | `ADire` | `envois/src/suites.rs` |
| verdict | `Verdict` | `envois/src/retours.rs` |
| compte rendu d'un test de dépôt | `CompteRenduDuTest` | `envois/src/retours.rs` |
| statut d'un retour | `StatutDuRetour` | `envois/src/retours.rs` |
| catégorie d'une anomalie | `CategorieDAnomalie` | `envois/src/retours.rs` |
| type d'un rapport de dépôt | `TypeDeRapport` | `envois/src/retours.rs` |
| codes d'un compte rendu | huit listes de codes, nommées dans le détail | `envois/src/retours.rs` |
| type d'un paramètre NEOReS | `TypeDeParametreNeores` | `droit/src/contexte.rs` |
| identifiant Drive | `IdDrive` | `envois/src/drive.rs` |
| adresse | `Url` | `socle/src/garde_reseau.rs` |
| un POST du module que l'hôte du navigateur fait vers le filet (sa seule porte vers dehors) ; ce que l'hôte en rend : `ReponseDeLHote`, lue en `RenduDeLHoteLu` ; la réponse du serveur ainsi reçue : `RenduDeLHote` | `DemandeALHote` | `socle/src/garde_reseau.rs` |
| l'archive d'une fictive que le moteur de l'onglet demande à l'hôte du navigateur de télécharger, et le dossier où la déballer ; ce que l'hôte en dit (reçus, attendus, `fini`) : `TelechargementDeLHote` ; la panne qui l'arrête (hors ligne, introuvable, illisible) : `PanneDeLHote` | `ATelecharger` | `compagnie/src/maj.rs` |
| un envoi parti en fond, dans la fenêtre (ce qu'il dit en partant : `EnvoiQuiPart` ; où il en est, et sa phrase : `EtatDUnEnvoi` ; tel que le bandeau et le cadre du mois le disent : `EnvoiDit`) | `EnvoiEnFond` | `routes/src/envois_en_fond.rs` |
| où un envoi parti en fond se dit, en plus du bandeau : l'étape du mois d'où il part, la fiche d'où part une demande de fiche, ailleurs | `PlaceDeLEnvoi` | `routes/src/envois_en_fond.rs` |
| ce qu'un envoi parti en fond emporte de son étape, nommé au départ : des contrats ou des embauches (salarié et numéro), les documents de ces salariés, la DSN d'un établissement | `CeQuiPartDeLEtape` | `routes/src/envois_en_fond.rs` |
| ce que les envois en fond disent d'un mois à sa lecture : les envois en cours (leur étape, ce qu'ils emportent), et les envois du mois | `EnvoisDuMois` | `routes/src/envois_en_fond.rs` |
| les envois partis en fond d'une compagnie, que la fenêtre garde | `EnvoisEnFond` | `routes/src/envois_en_fond.rs` |
| numéro d'un envoi parti en fond | `NumeroDEnvoi` | `routes/src/envois_en_fond.rs` |
| où en est le mois, le cadre sous lui : son dernier fait et sa prochaine étape | `OuEnEstLeMois` | `routes/src/etapes.rs` |
| étape d'un passage de la veille, telle que l'ouverture l'écrit en y entrant (`config/.ouverture-etape.json` : ce qu'il fait, depuis quand, et la part faite quand elle se compte, la sauvegarde du Drive) | `routes::gestes::ouverture::Etape` | `routes/src/gestes/ouverture.rs` |
| où en est le passage de la veille, que la page relit chaque seconde (`veille-etape` : la relève ou la sauvegarde qui tournent ou sont dues, l'étape et sa part faite, un envoi en cours, la fermeture qui l'attend) | `EtapeDeLaVeille` | `moteur/src/interface/veille.rs` |
| sauvegarde qui suit un geste (le Drive lié) : sa route et sa charge, que la réponse dit en `ensuite` ; l'appelant en ligne de commande l'appelle, la fenêtre la fait par sa veille ; pas un geste qu'on clique, qu'une réponse rend en `suite` (`etapes::Action`) | `SauvegardeQuiSuit` | `routes/src/veille.rs` |
| dépôt des mises à jour | `DepotDesMisesAJour` | `compagnie/src/maj.rs` |
| version de la norme | `VersionDeLaNorme` | `droit/src/natures.rs` |
| fraction | `Fraction` | `droit/src/natures.rs` |
| numéro d'ordre | `NumeroDOrdre` | `droit/src/natures.rs` |
| identifiant de déclaration | `IdentifiantDeDeclaration` | `droit/src/natures.rs` |
| code risque AT/MP | `CodeRisqueAt` | `droit/src/bareme.rs` |
| groupe d'un risque AT/MP en Alsace-Moselle (le numéro de groupe de l'annexe 3 de l'arrêté de tarification, auquel l'annexe donne un taux) | `GroupeAlsaceMoselle` | `droit/src/bareme.rs` |
| code Urssaf de la DPAE | `CodeUrssafDpae` | `declarations/src/urssaf.rs` |
| code du service de santé au travail (celui de la DPAE, la case de la fiche) | `CodeMedecine` | `droit/src/fiche.rs` |
| identifiant d'un service de prévention et de santé au travail (SPST) | `IdentifiantSpst` | `droit/src/fiche.rs` |
| identifiant du taux de PAS | `IdentifiantDuTauxPas` | `droit/src/pas.rs` |
| clé d'un contrat d'organisme | `CleDeContrat` | `droit/src/organismes.rs` |
| accord de salaires | `AccordDeSalaires` | `droit/src/minima.rs` |
| classe d'un échec noté | `ClasseNotee` | `socle/src/echec.rs` |
| case d'une saisie qu'un refus nomme (la clé de la charge, ou la case que nomme un changement de la carte) | `CaseDeLaSaisie` (le refus qui la porte : `CaseRefusee`) | `socle/src/echec.rs` |
| saisie lue en douceur (`Objet::lire_saisie_en_ecartant` : une case tapée qui ne se lit pas s'écarte seule, avec sa rangée, au lieu de refuser la charge), ce qui s'en lit et ses cases écartées ; une case écartée : la clé qui la porte, le rang envoyé de sa rangée et sa partie, ce qui y était écrit, et le nom que sa rangée portait, quand sa liste dit la partie qui la nomme ; une liste de rangées lue ainsi : sa clé et cette partie ; seule la valeur d'une partie déclarée s'écarte, une clé inconnue ou une liste mal formée refuse la charge (rien ne se refuse : ce n'est pas une `CaseDeLaSaisie`) | `SaisieDouce` ; `CaseEcartee` ; `RangeesDouces` | `socle/src/forme.rs` |
| ce qui s'écarte de la charge de `droits-des-pieces`, en phrases qui disent quoi taper, sous chaque case et chaque rangée, et le rang envoyé de chaque rangée gardée | `Ecartees` | `routes/src/accueil/droits_des_pieces.rs` |

**Le détail**

- **NIR** : le numéro de sécurité sociale ; treize caractères, saisi il se range sans blanc, point ni tiret, et en capitales
  (`Nir::rangee`). Celui d'une pièce importée se lit par `Nir::d_une_piece` (hors forme : aucun), coupé de sa clé par
  `Nir::et_sa_cle` ; le sexe qu'il dit, `Nir::sexe`, et celui d'une fiche, `ChampsSalarie::sexe` ; sa clé, `CleNir`
  (`droit/src/fiche.rs`), celle d'un `Nir` par `CleNir::du_nir`. Que portent la fiche, l'identité qu'une DSN partie a
  déclarée, une DSN lue, une AEM, une AER, un certificat, un bulletin importé (après sa porte), la paie versée d'un
  engagement importé, les retours ; un NIR en cours de saisie reste son texte.
- **NTT** : le numéro technique temporaire d'un individu sans NIR (S21.G00.30.020). Il se fabrique pour un salarié
  (`ntt::numero`, contrôlé avec le SIREN) ou se lit dans une DSN (`Ntt::lu`, sa forme seule), ou dans un retour de la
  norme (`Ntt::lire`, strict : RO.B009.R002 de NEOReS). Que porte l'identité déclarée (`IdentiteDeclaree`).
- **identifiant d'un individu** : ce qui identifie un individu dans une DSN : son NIR, ou, sans NIR, son NTT (« Un
  individu s'identifie par son NIR **ou** par son NTT »). `Nir(Nir)`, `Ntt(Ntt)`, écrit dans aucun fichier, trié NIR
  d'abord ; celui d'une identité déclarée, `IdentiteDeclaree::identifiant` (le NIR, sinon le NTT). Que portent
  l'effectif que le simulateur des organismes compte et le contrôle des doublons (CCH-14).
- **identité déclarée d'une personne** : ce qu'une pièce ou une DSN partie dit de qui elle est : son nom de famille, ses
  prénoms, sa date de naissance, son NIR, son NTT (le bloc 30 de la DSN : 30.001, .002, .004, .006, .020), chaque case
  vide quand la pièce ne la porte pas. Le NIR et le NTT vont ensemble sur la première DSN où le NIR arrive. Le nom et les
  prénoms sont du texte : la norme ne leur donne qu'une longueur (DSN 80, DPAE 32 : celle de la fiche,
  `droit::fiche::NomDeclare`), et la pièce d'autrui ne se refuse pas pour elle. Chaque lecture d'une pièce la rend une
  fois : l'individu d'une DSN lue (`dsn_lue::IndividuDeclare.identite`, que la fiche proposée écrit sous ses clés,
  `import::dsn_aem::SalarieDeclare::fiche`), une DPAE relue et une ligne du certificat de conformité
  (`dpae::EnregistrementRelu`, `dpae::LigneDuCertificat`), une AEM, un certificat d'emploi, un bulletin d'autrui (dont le
  NIR imprimé se lit à sa porte, `bulletin_lu::Salarie`, sa clé et sa faute à côté), l'identité déclarée et celle de
  référence d'un compte rendu NEOReS (`envois::retours::IdentiteNeores`) ; et l'identité qu'une DSN partie a déclarée
  (`changements_individu::Declaree`). Sa serde : `nom`, `prenoms`, `naissance`, `nir`, `ntt` (une réponse qui
  l'aplatit). L'identité de notre fiche n'en est pas une : ses cases gardent leurs types (`Nir`, `NomDeclare`,
  `PrenomDeclare`, un `Jour` de naissance, jamais incomplet), qu'elle se compare à une DPAE relue (`routes::depots`) ou
  s'écrive dans la liste nominative de la CASC-SVP (`routes::importation::casc::IndividuReg`).
- **nom déclaré, prénom déclaré** : les cases nom et prénom de la fiche d'un salarié, 32 caractères au plus (la DPAE
  en écrit 32, la DSN 80) ; un texte vide n'en est pas un.
- **date de naissance déclarée** : S21.G00.30.006, `JJMMAAAA`, dont le jour ou le mois peuvent être inconnus (`00` ou
  `99`) ; un compte rendu NEOReS l'écrit `AAAA-MM-JJ` (`lire_iso`), et sa naissance de référence (R009) inconnue du
  SNGI, `0000-00-00`, n'est aucune (l'identité de référence est sans naissance). Un jour connu (`Connue`, celui d'une fiche ou d'une
  pièce qui l'imprime, `du_jour`), ou ses chiffres tels que déclarés (`Incomplete`) ; écrite `jjmmaaaa`, `jj_mm_aaaa`,
  `iso` (sa serde) ; le jour qu'elle dit, `jour`.
- **employeur lu d'une pièce** : la raison sociale et le SIRET qu'une pièce d'autrui imprime (un bulletin, une AEM, un
  certificat d'emploi Congés Spectacles), chacun vide quand elle ne l'imprime pas ou, pour le SIRET, hors de sa forme
  (`Siret::d_une_piece` ; le SIRET imprimé d'un bulletin se lit à sa porte, `bulletin_lu::Entreprise`, sa faute à côté).
  La raison sociale est du texte tel qu'imprimé ; la fiche Employeur proposée la range (`RaisonSociale`). Ce que l'AEM
  dit en commun avec un certificat (`Aem::commun`) le passe tel quel. L'entreprise d'une DSN lue
  (`dsn_lue::EntrepriseDeclaree`) est une forme de la fiche Employeur, ses SIREN et NIC typés.
- **case d'identité** : un des quatre identifiants que le bloc « Changements individu » reporte quand il change : NIR,
  nom de famille, prénoms, date de naissance (S21.G00.31.008 à .011). Une liste de la norme : `TOUTES` dans l'ordre du
  bloc 31, sa rubrique (`r31`), son libellé, la case de la fiche qui la porte ; sa valeur telle que le bloc 30 l'écrit
  est privée au fichier.
- **SIREN, NIC, SIRET** : l'entreprise, l'établissement, les deux. Le SIRET qu'imprime une pièce importée se lit par
  `Siret::d_une_piece` (hors forme : aucun).
- **code NAF, code postal** : cinq caractères chacun. Celui qu'imprime une pièce importée se lit par `d_une_piece`, ses
  blancs de bord retirés (hors forme : aucun) ; le code NAF, sans le point de la notation de l'INSEE (« 90.01Z » :
  `9001Z`).
- **IBAN, BIC** : un compte bancaire ; leurs contrôles, `socle/src/iban.rs`.
- **numéro de contrat** : S21.G00.40.009 : il se lit, ne se recalcule pas. Ni `Deref` ni comparaison à un texte : il se
  compare à un numéro, s'imprime par `Display` (`numero_dit` quand il peut manquer ; le contrat d'un salarié dans un
  refus, `numeros::le_contrat`), s'écrit par `as_str` à la porte ; celui qu'imprime une pièce d'autrui se lit par
  `d_une_piece`. Son rang dans l'année ne sort pas du type : `numeros::former` reçoit le dernier numéro de l'année du
  salarié (ou aucun) et donne le suivant.
- **clé d'une paie versée** : ce qui reconnaît une paie versée d'un engagement importé d'un import à l'autre, et ce qui
  l'a déclarée : le numéro de contrat qu'une DSN déposée déclare ; sinon un bulletin seul, par le numéro qu'il imprime
  (le texte d'autrui), ou par sa copie et sa page. `Dsn(NumeroContrat)`, `Bulletin(String)`,
  `Copie { fichier: NomDeFichier, page }`, écrite avec son origine (`{"dsn": …}`, `{"bulletin": …}`,
  `{"copie": {…}}`) ; ce que la carte d'un engagement importé en montre, `dite()` ; que porte `PaieVersee.contrat`.
- **numéro de bulletin** : le numéro qu'un bulletin du logiciel porte, `N/AAAA` : son rang dans la suite de l'année, puis
  l'année ; le rang ne sort pas du type. La suite commence au `premier` de l'année, chaque numéro donne son `suivant` ;
  le prochain d'une année se cherche à un seul endroit (`documents::ecrire_documents::prochain_bulletin` : après ce que
  l'envoi a réservé, le compteur de `config/compteurs.json`, qui l'écrit par sa forme, et les bulletins importés) ; il
  se lit strictement. Que portent la paie, sa forme écrite, la paie écrite (`bulletin`, `rectifie`), le bulletin imprimé
  et son rectificatif, le dernier état déclaré d'un contrat, le compteur ; celui qu'un bulletin d'autrui imprime est du
  texte.
- **numéro d'un avenant** : 1 pour le premier avenant d'un contrat, puis le suivant du dernier signé
  (`routes::contrats::prochain_avenant`, le seul qui le donne) ; écrit en nombre ; il ne se dit que dans une phrase ou
  un nom de fichier. Que portent le contrat parti et son retour au journal des envois, l'avenant parti, le départ d'un
  engagement.
- **numéro d'objet spectacle** : S21.G00.40.050, natures 02 et 10 ; l'année de sa demande, ses deux premiers chiffres
  (`annee_de_la_demande`).
- **IDCC** : l'identifiant d'une convention collective : la notion « convention ». Quatre chiffres, il s'écrit et se trie
  comme son texte ; la clé des tables par convention (minima, clauses, organismes, prévoyance, emplois, barème, plan
  comptable) ; une convention que le moteur nomme est une constante (`Idcc::du_moteur` : `IDCC_3090`…,
  `clauses::IDCC_CCNEAC`). Dans l'atelier, le suivi KALI d'une source, la fiche d'une convention que la veille garde, l'IDCC que `releve-conventions` prend ; `minima::Convention`, `clauses::Convention`,
  `forme_bareme::Convention` sont des formes de fichiers.
- **identifiant d'organisme** : l'organisme de protection sociale que la DSN paie (S21.G00.20.001), d'une cotisation
  (81.002), d'une adhésion de prévoyance (15.002) : le SIRET de l'Urssaf, de France Travail, de la caisse Congés
  Spectacles, le code d'une institution (`P0983`), `DGFIP`. Que portent un versement de `organismes-base.json`, un
  contrat qu'un texte exige, une adhésion, la `org` d'une cotisation DSN du barème, les lignes 81 et les ordres de
  paiement de la DSN, ce que la lecture d'une DSN garde des blocs 15 et 20, l'organisme et le délégataire qu'un retour
  de la plate-forme ou un compte rendu d'organisme complémentaire nomme (`envois::retours`) ; `AUDIENS`,
  `SIRET_FRANCE_TRAVAIL`, `DGFIP` sont des constantes. Le code caisse d'un mois sans individu (S20.G00.08.001) est une
  autre notion.
- **référence d'un contrat chez l'organisme** : S21.G00.15.001, la « référence contrat » de la fiche de paramétrage DSN,
  de 1 à 30 caractères (le cahier technique : la seule règle, écrite une fois, `ReferenceDeContrat::bornee`). Celle que
  la compagnie saisit (`organismes-enregistrer`, la DSN reprise) se range sans blancs de bord, en capitales, à sa porte
  (`droit::organismes::Saisie::lue`) avec le code de l'organisme (la charge entière, `Saisies` : les fautes de tous ses
  contrats se disent ensemble) ; celle qu'un texte donne (`ReferenceDeContrat::du_contrat`,
  dans `composer`), que `config/organismes.json` garde (`Adhesion.libelle`) ou que `casc-svp-base.json` fixe se lit
  telle qu'elle est. Que portent l'adhésion, la contribution d'un mois (`ContributionDuMois.libelle`) et les écrivains
  du bloc 15.
- **référence d'une adhésion** : S21.G00.15.005, l'« identifiant technique Adhésion », que le bloc 70 d'un salarié cite
  en S21.G00.70.013 : une clé du logiciel (`droit::cle_opaque!`). Que portent l'adhésion (`Adhesion.reference`), un
  contrat que le texte fixe (`Contrat.reference`, la CASC-SVP), un rattachement (`Rattachement.references`), une
  affiliation et la contribution d'un mois (`declarations::dsn`), les écrivains des blocs 15 et 70, et les relectures
  d'une DSN que le moteur écrit (les affiliations d'un versement écrit ou déclaré, les composants de versement). Une
  DSN d'un autre logiciel la lit en texte (`declarations::dsn_lue`), au mieux.
- **code caisse** : l'organisme qui n'a plus d'individu rattaché, dans une DSN sans individu (S20.G00.08.001),
  « X [2,6] » de la table ODRT : Agirc-Arrco 88, France Travail 93, Congés Spectacles 97 ; que porte `sans_individu` de
  `organismes-base.json`.
- **salarié** : la clé de sa fiche.
- **salarié désigné** : le salarié tel qu'une personne ou une charge le désigne : la clé de sa fiche, son nom, son
  prénom, son NIR. Que portent les charges des imprévus et des obligations d'un arrêt ; il se résout en `IdSalarie` à un
  seul endroit, `Contexte::cle_du_salarie`.
- **spectacle** : la clé de sa fiche.
- **compagnie** : l'identifiant d'une compagnie de l'installation, celui de sa tuile. `Reelle`, `Cie(NomDeFichier)`,
  `Fictive(NomDeFichier)`, écrit `reelle`, `cie:<dossier>`, `fictive:<dossier>` ; la vraie compagnie est là où
  `dossier_reel` la met, `prive/` ou le logiciel lui-même. Que portent une tuile de l'accueil, les charges de l'accueil
  (couleur, remise à zéro, compagnies à garder), une compagnie gardée, le choix d'une
  tuile dans la fenêtre. Un scénario du banc l'écrit par son dossier relatif à l'installation (`installation::en_dossier` :
  `prive`, `compagnies/<dossier>`, `fictives/<dossier>`) ; une compagnie hors de l'installation ne s'y enregistre pas
  (`IdDeCompagnie::de_la_racine`) ; que portent un geste du scénario et les compagnies d'un rejeu. Sa racine ne se dit que
  par lui (`racine`, dont `IdDeCompagnie::dans` est l'inverse), le dossier d'une compagnie neuve par
  `IdDeCompagnie::libre`, l'installation d'une racine par `IdDeCompagnie::installation_de` ; les compagnies de
  l'installation, une seule liste, par `installation::compagnies`, dont chaque lecteur dit son filtre (`liste_de` : les
  tuiles).
- **dossier rattaché** : le dossier d'une compagnie relatif à l'installation, quel qu'il soit (`prive`, `logiciel`, `compagnies/<dossier>`,
  `prive-dev`, `ma-cie` d'une compagnie ouverte par son dossier). Ce n'est pas une tuile : toute compagnie sous
  l'installation se rattache. Fait par `DossierRattache::de`, lu tel qu'il s'écrit ; le même dans la boîte du poste, la compagnie d'où un message est parti et celle
  dont l'identité l'a fait partir (`problemes::Signalement`, `compagnie`, `parti_sous`).
- **boîte du poste** : les messages « Un problème, une idée ? » d'une installation, d'où qu'ils s'écrivent (une compagnie,
  l'accueil, la ligne de commande) : le dossier `.accueil` de l'installation, son journal `journal/signalements.json`,
  les corps qui attendent, l'identité sous laquelle ils partent et relèvent leurs réponses ; et les messages que
  l'éditeur écrit au poste (`journal/messages-editeur.json`, `problemes::MessageDeLEditeur`), et le chrono des problèmes réglés (`journal/chrono-editeur.json`, `editeur::ChronoDesProblemes`). Faite par
  `problemes::boite_du_poste` (une installation) et `problemes::boite_de` (celle d'une compagnie) seulement : la racine
  d'une compagnie n'en est pas une. L'ancienne boîte d'une compagnie (son `journal/signalements.json`) ne se lit que par
  `problemes::reprendre_l_ancienne_boite`.
- **couleur d'une compagnie** : la couleur qu'une compagnie choisit pour sa tuile et sa page. `#RRGGBB`, gardée telle que
  lue ; `poser_couleur` l'écrit en majuscules ; celle de la charte quand rien n'est posé. Que portent
  `config/affichage.json`, une tuile, la charge et la réponse de `compagnie-couleur`. La
  couleur d'une pastille (`socle::ecran`) est une autre notion.
- **PCS-ESE** : la profession et catégorie socioprofessionnelle d'un emploi (S21.G00.40.004), « X [4,4] » de la table de
  l'Insee. Que portent la fiche du salarié, la carte, l'engagement et sa paie écrite, le métier du catalogue, ce qu'un
  bulletin importé imprime, ce que la lecture d'une DSN garde du bloc 40 (`declarations::dsn_lue::EmploiDeclare`). Il
  ne fonde un statut (artiste, technicien) que pour un code dont la fiche de l'Insee est déposée et le dit
  (`CodePcsEse::statut_de_sa_fiche`).
- **code emploi déclaré** : le complément PCS-ESE d'un emploi (S21.G00.40.005), « X [2,6] » : pour le spectacle, un code
  de la nomenclature des emplois du spectacle, « 999SPT » pour un emploi permanent, « 50 », « 51 » (CCH-18) ; il ne
  nomme pas toujours un métier. Que portent la fiche du salarié, la carte, l'engagement et sa paie écrite, ce qu'un
  bulletin importé imprime, ce que la lecture d'une DSN garde du bloc 40 ; le métier qu'il nomme : `emplois::metier` ;
  celui qu'un métier fait déclarer : `Metier::code_emploi_ft` (le sien, ou pour un métier créé celui que la compagnie
  lui donne).
- **matricule** : le numéro d'un salarié dans la compagnie (S21.G00.30.019, « X [1,30] », que l'employeur choisit). Que
  portent la fiche du salarié (`code_salarie`), l'identité qu'une DSN partie a déclarée
  (`changements_individu::Declaree`), l'individu d'une DSN lue ; ce qu'un bulletin d'autrui imprime reste son texte.
- **pays** : un code ISO 3166 à deux lettres, que porte aussi le pays d'une ville de la table des missions
  (`villes.json`).
- **lieu de mission** : un pays, ou une ville que la table DGFiP des indemnités de mission à l'étranger distingue de son
  pays (« NY », New York). Deux lettres capitales, le `code_pays` de `indemnites.csv` et de `change.csv`, les clés de
  `villes.json` ; il s'écrit et se trie comme son texte. Que portent les tables lues ; le pays d'une journée à l'étranger
  (`pays` d'une ligne de frais, le choix « Pays », `missions::lieux`).
- **territoire hors métropole d'une ligne de frais** : où une nuitée ou un repas a lieu hors de la métropole (le choix
  « Hors métropole », sous « Avancé » ; absent : la métropole) : `dom`, `pacifique`, `monaco`, les clés de
  `frais_hors_metropole` du barème, et `taaf`, sans forfait ; écrit par sa clé, lu à sa porte. Que portent une ligne
  de frais (`territoire`), la ligne qu'un appelant donne, ce que le choix propose (`TerritoireHorsMetropole::TOUS`).
  L'étranger n'en est pas : c'est la journée à l'étranger, une rubrique à elle (`engagement::JOURNEE_A_L_ETRANGER`).
- **palier de l'affectation sur un même lieu de travail** : ce que la limite d'un grand déplacement garde au-delà de
  trois mois sur un même lieu, continus ou non (arrêté du 4 septembre 2025, art. 5, II) : entière les trois premiers
  mois, 85 % du 4e au 24e, 70 % du 25e au 60e, aucun forfait au-delà, arrondie à la dizaine de centimes
  (`PalierDAffectation::limite`). Une liste fermée (`socle::noms_fermes!`), écrite par son code (`trois_premiers_mois`,
  `du_4e_au_24e_mois`, `du_25e_au_60e_mois`, `au_dela_du_60e_mois`) avec son libellé. Que porte une ligne de frais quand la compagnie le choisit (`affectation`, le choix « Même
  lieu depuis plus de 3 mois », sous « Avancé ») ; absent, le moteur le compte depuis le lieu écrit au contrat
  (`engagement::affectation`).
- **monnaie** : la monnaie d'une indemnité de mission à l'étranger (« EUR », « USD ») ; trois lettres capitales,
  `code_monnaie` et `monnaie_source` des tables DGFiP ; que porte une indemnité d'un jour (`Indemnite`).
- **commune** : son code INSEE (versement mobilité, S21.G00.81.005).
- **courriel** : une adresse de courriel. Que portent la fiche, et au journal des envois l'expéditeur, les adresses
  servies (`partis`), celle où un envoi a échoué (`echec_a`), celle d'une demande (`adresse`) et celle d'où sa réponse
  est venue (`de`) ; l'expéditeur d'un courriel **reçu** est un `Expediteur`.
- **code de demande** : le code qu'une demande de signature ou de fiche porte, et qu'on cherche dans la réponse : `SIG-`
  ou `FIC-` (la sorte de demande, `SorteDeDemande`) et six signes de `ALPHABET_CODE`. Seul `code_au_hasard` le fait, il
  se lit strictement. Que portent un contrat parti, un avenant parti, ce qui en revient, le contrat contresigné, une
  demande de fiche et sa réponse, une signature attendue et relevée ; une réponse reçue est le texte d'un tiers, on y
  cherche `texte()`.
- **identifiant de courriel** : le `Message-ID` d'un courriel que le logiciel envoie, `<gauche@droite>` (RFC 5322,
  § 3.6.4). Écrit par `nouveau_message_id` et la boîte simulée, rendu par l'envoi (`Courriel::envoyer`). Que portent un
  contrat parti, une demande de fiche, une signature ou une fiche attendue (`envoyes`) ; un identifiant **reçu** (l'UID
  d'un message de la boîte, un en-tête) est le texte d'un tiers, qui se compare à `texte()`.
- **courriel envoyé** : un courriel qu'un geste envoie, et celui à qui il s'adresse, que l'envoyeur retrouve après
  l'envoi. `Pour` du type de ce qu'il est : `IdSalarie` (les documents du mois, le dossier, les contrats à signer et le
  contrat contresigné), le nom court de l'organisme (la régularisation CASC-SVP : celui du `.eml` gardé), `()` quand
  personne n'est à retrouver (la fiche demandée, la réponse d'une personne fictive) ; l'envoi ne le lit pas.
- **expéditeur d'un courriel lu** : une adresse, rien, ou un texte qui n'en est pas une.
- **version du logiciel** : le numéro d'une publication, des nombres séparés de points. Il garde le texte lu et s'écrit
  par lui (`2026.11.01` reste `2026.11.01` : `VERSION`, `derniere.json`, `prete.json`, les noms des archives,
  `maj/<version>/`) ; deux versions sont la même si elles s'écrivent pareil, « plus récente » compare les nombres
  (`plus_recente_que`) ; `lue()` la dit `JJ.MM.AAAA`. `VERSION` ne se lit que par `maj::courante` ; celle d'un incident
  est vide quand `VERSION` ne se lit pas.
- **échec d'une mise à jour** : ce qui a fait échouer une recherche de mise à jour, dit en un mot à l'écran : hors ligne,
  introuvable, dépôt illisible, signature refusée, archive altérée, refusée au contrôle, réglage illisible. Une liste du
  logiciel ; `mot()`.
- **système** : le système dont une archive porte les programmes, et ceux d'une installation : `windows`, `linux`,
  `mac`, le nom du dossier de ses programmes dans `logiciel/`. Une liste du logiciel : `TOUS`, `DE_CE_PROGRAMME` (celui
  qu'on a compilé), `lu()` (« Windows », « Linux », « macOS »). Que portent la liste `systemes` de l'archive de tous dans
  `derniere.json`, ce que `portable-completer` ajoute ou ne trouve pas, ce que `portable-retirer` retire, le système d'un fichier de `logiciel/`. Ce que
  `diagnostic` dit de la machine (`macos`, la constante du compilateur) est une description.
- **clé d'archive** : la clé d'une archive de mise à jour publiée dans `derniere.json` : celle d'un système, ou
  `tout-systeme` (le dossier portable, qui les porte tous). `Du(Systeme)` ou `DeTous`, écrite par son texte ; que
  portent les archives prises d'une version prête (`prete.json`), les noms des archives d'une version.
- **lieu où tourne une installation** : le navigateur (la démo en ligne : les fictives seules, ni import, ni envoi), un
  poste (le « + » ajoute une compagnie réelle ; une fictive n'importe pas de pièces, rien n'en part), la fabrique des
  fictives (le rejeu et le banc de l'atelier : le « + » ajoute une fictive, l'import s'y fait). Il se lit à la
  cible et à l'installation, rien ne l'écrit : `.edition.json` et `logiciel/EDITION.json`, qu'écrivaient les versions
  d'avant, ne se lisent plus, et la clé `edition` d'un incident se lit et ne dit rien (`NonLue`).
- **sorte d'une copie** : ce qu'une copie de compagnie est : une fictive (ses envois sont joués), la compagnie d'essai
  (ses dépôts partent en test), une copie de développement. Une liste du logiciel ; le marqueur
  (`COPIE-DE-DEVELOPPEMENT.json`) ne l'écrit pas à part : elle se lit au début de sa phrase `copie_de` (« compagnie
  fictive … », « compagnie d'essai … »), une fois, par `Marqueur::sorte`.
- **clé d'incident** : ce qui fait que deux incidents sont le même : la nature, l'endroit, le genre. Les douze premiers
  hexadécimaux minuscules du SHA-256 de `nature|ou|quoi`, que seul `incidents::empreinte` fait, lue strictement ; pas
  une `Empreinte`. Que portent une ligne du journal des incidents, un paquet, ce qui part chez l'éditeur, les clés
  reçues et écartées que le serveur du filet rend.
- **canal d'un incident de la page** : par où la page a vu casser (`js/tuyau.js`) : une erreur, une promesse rejetée,
  une ressource absente. Une liste du logiciel, écrite `erreur`, `promesse`, `ressource` ; que portent le rapport de la
  page (`incident-navigateur`) et le détail de l'incident.
- **origine d'un appel** : d'où vient l'appel d'une route servie par la fenêtre : la page, ou le fond (la veille, le
  filet, l'état des mois). Une liste du logiciel, écrite `page`, `fond` dans le fil du diagnostic.
- **numéro de poste** : le numéro que le serveur du filet donne à ce poste (`POST /poste`) ; 32 hexadécimaux minuscules
  (`RE_POSTE` du serveur). Que portent `config/diagnostic.json`, l'identité rendue par le serveur, le client du filet, ce
  qui part (`poste`) et une année de paies partie. La clé du poste, à côté, est un secret.
- **origine de l'identité du poste** : d'où le client du filet tient le numéro et la clé du poste : `config/diagnostic.json`
  de la compagnie qui la porte (le serveur l'y a donnée, `POST /poste`), ou, dans le seul binaire de l'atelier,
  l'environnement du nuage, qui porte l'identité du poste de l'éditeur (`PUPPETPAIE_ATELIER_POSTE`,
  `PUPPETPAIE_ATELIER_CLE_POSTE`, pour le seul serveur de l'éditeur, écrite nulle part ; `docs/COMPAGNIE-D-ESSAI.md`).
  Ce qu'il y a à faire quand le serveur ne la reconnaît plus en dépend.
- **secret** : un mot de passe (du logiciel, d'un organisme, de la boîte), un jeton (d'une session
  net-entreprises, de Google, de la fenêtre), une clé (celle du poste chez le serveur du filet, le secret de
  l'application Google, la graine de publication). Opaque ; `{:?}` écrit « [secret] », ni `Display` ni `Serialize` ; il
  se lit d'une charge, d'une réponse, d'une saisie ; `devoiler()` aux seules portes qui l'emploient (le transport, le
  coffre, la page servie à la fenêtre), `egal_a` le compare en temps constant. Là où le logiciel en garde un dans un
  fichier qu'il écrit (la séance gardée, le jeton Google scellé, la clé du poste dans `config/diagnostic.json`, la
  charge d'un dépôt groupé), l'écriture est nommée (`socle::secret::ecrit`, `ecrit_option`). Les enveloppes et les
  secrets scellés du coffre sont du chiffré en base64, pas des secrets ; le nom de l'algorithme de la dérivation reste
  le texte lu (`deriver` refuse un autre que scrypt en le nommant).
- **numéro de retour** : le numéro que le serveur du filet donne à un message à l'éditeur, celui que l'utilisateur
  lit ; `R-` et six hexadécimaux majuscules (`RE_NUMERO_RETOUR` du serveur). Que portent la réponse à `POST /retour`, les
  réponses relevées, la boîte des messages ; le ticket qui suit un message est autre chose (son adresse, une `Url` ; son
  numéro, un entier).
- **identifiant d'un message** : l'identifiant d'un message à l'éditeur, propre au poste, qui nomme son fichier
  d'attente. `AAAAMMJJTHHMMSS-` et douze hexadécimaux minuscules, la forme que seul `nouvel_id` fait, lue strictement ;
  que portent la boîte des messages (`journal/signalements.json` de la boîte du poste, le dossier `.accueil` de
  l'installation : `compagnie::problemes::boite_du_poste`), le nom de `journal/signalements/<id>.json`, la réponse de
  `signalement-envoyer`.
- **étiquette de caviardage** : ce que le caviardage a retiré d'un texte, jamais ce que c'était (`[NIR]`, `<NOM>`) :
  nom, prénom, NIR, date de naissance, adresse, numéro Congés Spectacles, courriel, téléphone, IBAN, code salarié
  (l'import) ; BIC, jeton de session (les incidents). Une liste du logiciel : écrite par son mot en capitales (`NOM`,
  `CS`, `JETON`), elle se trie comme lui ; `dit()`, ses mots pour la personne. Que portent une ligne du journal des
  incidents, un paquet, ce qui part chez l'éditeur (`caviarde`), le compte de ce que l'import a enlevé d'un bulletin
  (`import::caviardage::Caviarde::enleves`).
- **identifiant de la DILA** : un texte, un article, une section ou une convention des bases LEGI, KALI, JORF
  (« KALICONT000028157262 », « LEGITEXT000006072050 ») : sa famille (`LEGITEXT`, `LEGIARTI`, `KALITEXT`, `KALIARTI`,
  `KALISCTA`, `KALICONT`, `JORFTEXT`) et douze chiffres. Il s'écrit et se trie comme son texte ; un identifiant que
  l'atelier écrit en Rust, `IdDila::du_moteur`. Que portent le suivi KALI d'une source et une convention à relever
  (`sources.json`), le texte d'un code relevé (`releve::codes::textes`), les articles et les changements des entrepôts
  (`legi-entrepot/`), un relevé (`releve.json`), les événements de la veille KALI, et le texte d'une
  convention que la compagnie garde (`droit::texte_de_convention`) avec la charge de la route `convention`.
- **livraison de la DILA** : une livraison quotidienne des bases LEGI et KALI, nommée par son estampille
  `AAAAMMJJ-HHMMSS` (`KALI_20260922-214912.tar.gz`), qui commence par son jour. L'atelier seul : elle s'écrit et se trie
  comme son estampille, `jour()` dit son jour. Que portent les livraisons appliquées d'un entrepôt et ses changements, la
  dernière livraison d'un relevé, ce que la veille KALI a lu.
- **état d'un texte de la DILA** : l'élément `ETAT` d'un article, d'un texte ou d'une convention (`VIGUEUR_ETEN`,
  `ABROGE`…). Une liste relevée des bases (les entrepôts et les pièces de `atelier/reference/sources/`), écrite par son
  nom ; un autre nom se refuse. `de_vigueur()` : les états dont le nom commence par `VIGUEUR` ; `libelle()` : ce que
  l'on en dit à la personne qui lit (« En vigueur, étendu »). Que portent la fiche d'une convention, un texte modifié de la veille KALI, et un texte et un article du texte d'une
  convention que la compagnie garde.
- **type d'une capture** : le type d'image d'une capture jointe à un message à l'éditeur : PNG ou JPEG. Une liste du
  logiciel, écrit `image/png`, `image/jpeg` ; que portent une capture de la page, celle qui part et celle que l'aperçu
  montre.
- **rubrique de la norme** : l'identifiant d'une rubrique de la DSN, « structure, groupe, bloc, rubrique »
  (`S21.G00.40.021`, cahier technique, chapitre 3, règles de nommage). Que portent la rubrique d'une liste de la norme
  (`ListeDeLaNorme::RUBRIQUE`), les clés des tables d'usages et de formats, les `codes`, `champs`, `absents` et
  `interdits` d'une nature de `contrats-base.json`, la rubrique d'une case de `champs-base.json`, ce que la lecture
  d'une DSN garde, chaque ligne que l'écrivain pose (`dsn::Fichier::lignes`, qu'il reparcourt par bloc :
  `du_meme_bloc`) ; une rubrique que le moteur nomme se vérifie à la compilation (`droit::rubrique!`). Les rubriques que
  l'écrivain de la DSN passe à `dsn::Fichier::add` restent des littéraux.
- **nom de fichier** : le nom d'un fichier seul, sans son dossier : le fichier parti que le journal des envois note, le
  modèle d'un contrat, une table de la norme livrée, l'archive d'une version, la copie d'une pièce importée. Ni vide, ni
  `.` ni `..`, sans `/`, `\` ni caractère nul ; il peut porter `:`, permis sous Mac et Linux (« Relevé 03/2026.pdf »
  du Finder s'écrit `Relevé 03:2026.pdf`), jamais lu sur un disque Windows, et refusé dans un nom écrit ailleurs
  (`NomDeFichier::ecrit_ailleurs` : la charge d'une route, un scénario du banc, par `socle::fichiers::ecrit_ailleurs` ;
  `CheminRelatif::ecrit_ailleurs` ; la restauration sous Windows) ; il se fait d'un chemin par `NomDeFichier::du`, qui refuse un chemin sans
  nom ; un nom que le moteur écrit en Rust, `NomDeFichier::du_moteur` ; le nom du dossier d'un mois, de son `Mois`. Deux
  noms bout à bout en font un (`suivi_de`), un nom et son extension aussi (`avec_l_extension`).
- **nom d'un fichier d'export** : le nom d'un export autour de sa période (`avant<période>après` : le livre de paie, les
  écritures comptables d'une période, l'export compta d'une année), ou fixe (`COMPTES.TXT`, qu'EBP cherche sous ce nom
  à côté des écritures). Les `.eml` gardés de la CASC-SVP n'en sont pas : leur nom est fait de l'instant et du
  destinataire.
- **chemin relatif** : un chemin sous une racine que son champ dit (la compagnie, le dossier de la sauvegarde) : la trace
  d'un dépôt, un fichier de la sauvegarde, une pièce du mois que la fenêtre ouvre, la copie d'un bulletin repris. Des
  `NomDeFichier` séparés par des barres droites sur tous les systèmes, ni vide ni avec une racine ; il se fait d'un
  chemin par `CheminRelatif::sous(racine, chemin)`, d'un chemin qu'écrit un autre système (une entrée d'archive, la
  barre inverse lue droite, les noms vides et `.` retirés, `:` refusé sur tous les systèmes) par `CheminRelatif::ecrit_ailleurs`, ou s'écrit en Rust (`CheminRelatif::du_moteur` : les fichiers que le
  moteur nomme sous la compagnie, `config/…`, `journal/…`), et se joint à sa racine nom par nom (`dans`, la seule
  jointure : il n'est pas un `Path`). Un dossier de premier
  niveau de la compagnie (`config`, `sorties`, `journal`, `historique`, `retours`…) est un `NomDeFichier` : un nom seul
  sous la racine. Les fichiers que trie un import aussi sont des chemins relatifs, au dossier trié. Le fichier qu'un
  refus vise (`socle::echec::Lieu::fichier`, `livree`) en est un, relatif à sa racine (une table sous
  `donnees/`, un fichier de la compagnie) ; ce qui le situe en mots va au détail du refus. Un chemin
  absolu du disque est un `PathBuf` ; rendu par une route, il s'écrit par `socle::fichiers::ecrire_chemin` ; le fichier
  qu'une charge nomme (un signalement écrit à déposer, un dépôt du banc), absolu ou relatif, aussi.
- **chemin d'un texte déposé** : le fichier d'une source, depuis la racine du dépôt, sous `atelier/reference/` (ou le mode
  d'emploi), suivi pour un article de l'entrepôt LEGI de son code (`…/articles.jsonl.gz#travail`) ; que portent une
  `Source` qui ne cite pas une convention (`TexteCite::Depose`) et les titres de la banque des conseils.
- **dossier de la sauvegarde dans le Drive** : sous le dossier de la compagnie, `sauvegarde`, puis le dossier de la
  compagnie qu'il tient, écrit avec des barres droites ; une seule construction (`DossierDuDrive::segments`, que le
  Drive parcourt, et `de`, qui les joint), pour la sauvegarde et la restauration. Que porte l'index de la sauvegarde (`config/.sauvegarde.json`, `dossiers`, avec le dossier de la compagnie, `compagnie`).
- **identité d'une compagnie sur le Drive** : ce qui marque le dossier d'une compagnie sous `PuppetPaie/` sans dépendre
  de son nom ni d'aucune donnée de la compagnie : `cie:<32 hexadécimaux>` tiré au hasard à sa première sauvegarde ;
  gardée dans `config/drive.json`, qui part avec la sauvegarde et revient avec une reprise, et elle ne change plus. La
  sauvegarde retrouve son dossier par elle (`sauvegarde::dossier_de_la_compagnie`).
- **fichiers d'un dossier du Drive** : ce que `Drive::lister` rend, par nom, homonymes compris ; deux fichiers du même
  nom ne se départagent pas (`FichiersDuDossier::le_seul` les refuse en les nommant : la sauvegarde reporte le fichier,
  la restauration le dit en incident).
- **corbeille du Drive** : mettre un dossier à la corbeille de Google, à part du client (`Corbeille`) : un `Client` (la
  sauvegarde, la restauration, la vue) n'a pas de quoi effacer ; une corbeille se fait d'une autorisation
  que seul `routes::coffre` lit, et il ne la fait qu'après le mot de passe du logiciel, pour le geste qui supprime un
  dossier (`routes::drive`).
- **reprise en cours** : la marque qu'une reprise du Drive à l'accueil pose d'abord dans le dossier neuf qu'elle remplit
  (`config/reprise-en-cours.json`, propre au poste) : de quel dossier du Drive il revient. Tant qu'elle est là, ce
  dossier n'est pas une compagnie du poste (ni tuile, ni ouvert, et aucune route ne s'y sert : `routes::service::contexte`) ;
  les reprises commencées se cherchent par elle (`installation::reprises_commencees`), et chacune se voit à l'accueil,
  que son dossier du Drive se voie ou non, avec le geste qui l'abandonne (son dossier sur ce poste s'efface ; le Drive
  ne change pas). Une reprise coupée (la connexion, un fichier à retenter) se continue dans ce dossier, et dans aucun
  autre ; allée au bout (`Restauration::complete`, la fiche Employeur revenue et lisible), elle s'efface. Commencée
  dans `fictives/`, elle reste une fictive ; dans `compagnies/`, une compagnie réelle.
- **provenance du coffre** : un coffre qu'une restauration laisse est descendu du Drive (par elle, ou dans le dossier
  d'une reprise), ou il était là. Seul le premier, s'il ne s'ouvre pas ici, se met de côté
  (`config/coffre-de-l-ancien-poste.bin`, propre au poste : il ne monte pas au Drive) ; un coffre qui était là n'est
  jamais déplacé.
- **après un geste** : ce que la page fait de la réponse d'un geste, que la route dit (`apres`) : poser l'écran qu'elle
  rend, relire l'écran, ou ouvrir la compagnie qu'elle nomme ; la page ne le devine pas à la forme de la réponse.
- **geste d'un écran de la reprise du Drive** : ce que porte le geste d'un rang de l'accueil « De mon Drive », la charge
  de sa route et rien de plus : rien (lier, oublier le compte Google de l'accueil), un dossier du Drive (le reprendre),
  une compagnie de ce poste (l'ouvrir), le dossier d'une reprise pas finie (l'abandonner). Le geste « Supprimer… »
  d'une compagnie porte la charge de `drive-supprimer`.
- **marque du dossier d'une compagnie** : ses propriétés privées à l'application (`appProperties`) : l'identité, la date
  de la dernière sauvegarde qui a envoyé quelque chose, le volume ; telle que Drive la rend, du texte, que
  `sur_le_drive` lit en ses types (ce qui ne s'en lit pas se dit, sans fermer la vue).
- **dossier vu** : un dossier sous la racine du Drive, tel que la vue le montre (`sur_le_drive::voir`) : le dossier d'une
  compagnie, l'ancienne sauvegarde commune (`sauvegarde`), ou un dossier d'une ancienne version ; ce que la vue du Drive,
  la reprise à l'accueil et la suppression lisent.
- **entrée mise de côté au tri d'un import** : une entrée d'archive dont le nom ne fait pas un chemin sous l'archive
  (`..`, `:`, un chemin absolu, rien qui reste), un fichier du disque dont le nom n'est pas un `NomDeFichier`, ou une
  entrée, d'archive ou du disque, qui ne se lit pas : elle ne s'écrit jamais sur le disque, le reste se trie, et le
  compte rendu la dit (`TriVu.mises_de_cote`), par son nom, ou par son rang quand elle n'en a pas
  (`import::tri::EntreeDeCote` : `Nommee` ou `SansNom`, une façon de la désigner, pas une notion).
- **raison d'une mise de côté** : laquelle des trois, avec sa phrase ; celle d'une entrée illisible porte l'erreur.
- **clé de dépôt du banc** : la clé d'une charge qui nomme ce que la route lit hors du moteur (`dossier`, `export`,
  `fichier`, `chemin`) ; une liste du logiciel (`socle::noms_fermes!`), sous laquelle un scénario garde ses pièces.
- **fichier d'une pièce du banc** : un fichier d'une pièce déposée, relatif à elle : la pièce elle-même quand elle est
  un fichier seul (écrite `.`), ou un chemin relatif sous le dossier qu'elle est.
- **empreinte** : le SHA-256 entier d'un contenu : une source déposée, une archive de mise à jour et les fictives
  (`derniere.json`, `.livraison.json`, `.livree.json`), un exercice clos, un état gardé. 64 caractères hexadécimaux
  minuscules ; elle ne se fait que par `Empreinte::des_octets` (ou `du_hachage`, un contenu haché par morceaux ;
  `du_fichier`), elle se lit par `Empreinte::lire`.
- **empreinte d'une saisie** : ce dont la saisie d'un mois est faite : ce que le mois pose pour tous (le taux du
  cachet), et ses engagements valides, deux empreintes. `mois`, `engagements`, écrite `<mois>:<engagements>` et relue
  strictement ; seul `engagement::stock::empreinte_de_saisie` la fait, à la demande (`Stock::empreinte_de_la_saisie_du_mois`). Que
  portent l'état d'un mois de l'horloge, les empreintes des saisies de l'année qu'un export compta note au journal des écritures
  (`EmpreinteNotee::Annee`).
- **empreinte courte** : les 16 premiers caractères du SHA-256 : ce que le journal des envois écrit d'un fichier parti et
  d'un modèle figé, une paie importée déjà comparée, une DPAE due, l'état d'un mois de l'horloge ; on n'en retrouve pas
  l'entière. Elle ne se fait que par `Empreinte::courte`.
- **empreinte MD5** : le `md5Checksum` que Drive publie d'un fichier, et celui que la sauvegarde et la restauration
  calculent pour s'y comparer ; 32 caractères hexadécimaux minuscules ; un `md5Checksum` vide se lit absent, à la porte.
- **identifiant de flux** : l'identifiant que la plate-forme donne à un dépôt (`idflux`), et par lequel elle range ses
  retours : celui de net-entreprises, celui du canal DPAE, le `FICTIF-…` du simulateur. Son fichier est la porte des
  retours : chiffres, lettres, `.`, `-`, `_`, de 1 à 50 caractères (guide de l'API DSN v6.8 ; la classe est une
  inférence). Que portent une ligne du journal des envois (`null` quand la plate-forme n'en a pas donné ; la liste des
  retours de l'API l'écrit `""`, lu absent à sa porte : `socle::forme::absent_si_vide`), l'ouverture d'un dépôt réel, un retour listé, un dépôt listé, un bilan, la reprise ;
  `IdDeFlux::est_fictif` reconnaît un dépôt joué.
- **identifiant d'un envoi** : l'`id` qu'un envoi porte au journal des envois, et que `a` reprend pour ce qui lui revient.
  Privé au journal : l'empreinte courte du texte de la ligne, suivie de `-<rang>` (à partir de 2) quand une ligne au
  même texte la porte déjà ; la forme que le seul écrivain fait (`noter`), lue strictement.
- **nature d'un retour** : ce qu'est un retour d'organisme, des deux canaux : un accusé, un bilan, un compte rendu, une
  AER, le certificat des DPAE (« 10 », « 11 », « 46 », « 118 », « 41 »…). `droit::codes_fermes!` sur son texte : la
  liste du guide de l'API DSN v6.8 (l. 573-788, chaque code à sa ligne) et le retour 41 de la FAQ de l'API DPAE (p. 5).
  Que portent un retour listé, un retour rangé au journal des envois, son complément, l'incident d'un retour, le nom
  d'une archive (`archive_de_nature`) ; les natures qu'une compagnie reçoit ont leur fiche (libellé, organisme, format).
- **format d'une pièce de retour** : le « Format phase 3 » de la fiche d'une nature (guide v6.8, l. 573-788) :
  harmonisé, aucun (un accusé sans document), PDF, NEOReS, organisme complémentaire, AGIRC-ARRCO (non publié) ; une
  liste du logiciel (`socle::noms_fermes!`), écrite dans aucun fichier ; ce qui dit d'une pièce qu'elle ne se traduit
  pas, ou qu'un accusé n'a pas de document.
- **type d'une information collective** : ce qu'un rapport harmonisé communique dans un bloc
  `information_collective` (schéma des bilans VT2.2, l. 291-294) : `atmp` (le taux AT/MP), `bmcc` (le bonus-malus de
  la contribution chômage) ; une liste du texte (`socle::noms_fermes!`). Le lecteur des rapports lit au mieux : le type
  qu'un rapport donne (`TypeDInformationLu`) est un type prévu, ou le texte d'un type que le schéma ne prévoit pas,
  gardé et dit tel (« Information (…) ») ; un rapport qui ne le dit pas n'en a pas. Que porte une information d'un
  rapport (`InformationCollective`), que la lecture d'une pièce traduit.
- **genre d'un retour métier OC** : erreur ou information, que dit la première lettre (`E`, `I`) du code d'un retour
  métier d'un compte rendu d'organisme complémentaire (schéma CRM DSN OC P3 V1.1.4, l. 276) ; une liste du texte
  (`socle::noms_fermes!`), `du_code` ; un code d'une autre lettre n'en a pas. Ce que la lecture d'un compte rendu en
  dit (la catégorie de l'anomalie, « pris en compte » ou « attendu »).
- **canal des retours** : le canal d'un retour d'organisme (règle 5) : la DSN sur net-entreprises, la DPAE sur l'Urssaf,
  services, mots de passe et archives distincts. Une liste du logiciel : `Dsn`, `Dpae` ; il ne s'écrit dans aucun
  fichier ; `dossier()` : ses pièces dans `retours/` ou `retours/dpae/`. Que portent la relève, l'archive d'une pièce, le
  journal des retours vus, l'incident d'un retour (sa nature au journal des incidents), la pièce que l'Historique relit.
- **plage d'un relevé des retours** : `Complete` (celui de l'ouverture : toutes les natures, depuis ce que le relevé
  complet précédent a lu, moins une journée de recouvrement, jusqu'à maintenant, jamais plus loin que les jours de
  l'ouverture) ou `Bornee` (début, fin, et la seule nature prise s'il y en a une : suivre un dépôt, le relevé avant un
  ordre, l'enquête de l'éditeur). Seule la complète avance le relevé complet.
- **jusqu'où le dernier relevé complet a lu** : par canal, `retours/releve-complet.json` ou
  `retours/dpae/releve-complet.json`, une seule forme (`quoi`, `lu_jusqu_a`, `a_reprendre`, `rates`, `prochain_appel`, `etendue`), lue et écrite par
  `envois::releve_retours` seul : la fin de la dernière tranche qu'un relevé complet a listée sans échec, et les retours
  listés pas encore vus (leur annonce, `retours::Annonce`, telle que la liste l'a rendue). La liste coûte, pas la
  reprise : un retour à reprendre ne retient pas l'instant ; le relevé complet suivant liste depuis l'instant, moins le
  recouvrement, et reprend ces retours par leur annonce, par le même chemin qu'un retour listé (une archive déjà sur le
  disque se relit sans réseau) ; vus, ils en sortent ; publiés depuis plus de quatre-vingt-dix jours (§ 8.2), ils en
  sortent notés vus, chez l'éditeur comme un retour retiré. Un retour repris n'est pas compté nouveau. La liste filtre
  sur la publication, la mise à disposition du retour (guide de l'API DSN v6.9, § 3.4.2 et § 3.4.4) : un retour publié
  tard tombe dans le relevé suivant.
  Le relevé complet n'appelle pas la recherche avant l'heure que sa dernière réponse a fixée (`Cadence`, § 8.3.1) : il
  s'arrête là, et le suivant reprend ; ses tranches ont l'étendue que le service a dite en dernier (§ 8.3.2), gardée
  d'un relevé à l'autre, une journée tant qu'il ne l'a pas dite.
- **plate-forme de net-entreprises** : la plate-forme à laquelle le client de la DSN parle : la production, ou la
  plate-forme d'essai de l'éditeur, où rien n'est déclaré (un dépôt réel n'y part pas). Une liste du logiciel :
  `Production`, `Editeur`, nommés `production`, `editeur` (`NOMS`, ce que la ligne de commande propose, lu à sa porte
  par `lire`) ; elle choisit les adresses et le service. Que portent le client de la DSN, le dépôt d'une DSN, la relève.
- **verdict** : ce que la pièce d'un retour dit d'un envoi, d'une déclaration ou des données analysées : OK, KO, ANO.
  `etat_type`, `envoi_etat_type` et `ok_ko` du schéma des bilans, RO.B003.R002 de NEOReS ; il se lit sans casse, à sa
  seule porte (`Verdict::lu`), et s'écrit en capitales. Que portent un bilan, une déclaration qu'il identifie, un
  rapport, un NEOReS, un retour d'organisme au journal des envois et l'état de la déclaration qu'une ligne reprise
  garde. Ce que la pièce en dit au journal (le verdict, les anomalies en phrases, les personnes d'une DPAE) :
  `ligne::VerdictDeLaPiece`.
- **compte rendu d'un test de dépôt** : ce que le test conforme d'un fichier dit à l'heure où on le lit : son bilan
  attendu, conforme, refusé (`attendu`, `ok`, `ko`, en minuscules). Que portent la répétition d'un fichier
  (`etats::Repetition`, `null` sans test conforme) et l'ouverture d'un dépôt réel au journal des envois
  (`ligne::Ouverture`), qui garde ce qu'il valait au départ du dépôt.
- **statut d'un retour** : ce que la liste des retours dit d'un retour (`flux.retour.statut`) : OK, KO, ANO, EN COURS,
  ANOBLOQUANTE (France Travail). `droit::codes_fermes!` sur son texte : guide de l'API DSN v6.8, l. 1733-1745, et « De
  la DSN à l'attestation employeur » v3.2, l. 235-243. Que portent un retour listé, un retour d'organisme au journal des
  envois ; le simulateur écrit OK, et KO au bilan d'anomalies d'une DSN refusée (guide v6.8, § 5.2.3) ; un retour joué
  se reconnaît à son flux (`IdDeFlux::est_fictif`).
- **catégorie d'une anomalie** : bloquante ou non, ce qu'un bilan dit d'une anomalie (`categorie`). `codes_fermes!` sur
  `categorie_anomalie_type` du schéma des bilans, l. 839-855 : « bloquant », « non-bloquant ». Que portent une anomalie
  en codes, une anomalie d'un rapport, l'anomalie d'un incident de retour (les bloquantes d'abord).
- **type d'un rapport de dépôt** : ce qu'est le bilan d'un dépôt (`rapport/@type`) : l'accusé d'enregistrement, le
  certificat de conformité, le bilan d'anomalies. `codes_fermes!` sur le guide de l'API DSN v6.8, l. 4825-4828 : AEE,
  CCO, BAN ; que porte un bilan. Un rapport d'un autre type n'est pas un bilan de dépôt, et l'Historique le lit sous son
  type tel qu'écrit.
- **codes d'un compte rendu** : ce que les comptes rendus NEOReS et des organismes complémentaires disent par un code, et
  dont l'Historique fait ses phrases. Chacun par `codes_fermes!` sur son texte, avec son libellé. NEOReS (cahiers
  techniques 2026.1.2 et 2027.1.0) : le déclencheur `DeclencheurNeores` (RO.B001.R001), le type de retour
  `TypeDeRetourNeores` (RO.B002.R004 : 02 annule et remplace), le type d'action `TypeDActionNeores` (RO.B004.R003), le
  résultat du contrôle `ResultatDuControleNeores` (RO.B004.R006, RO.B007.R009), le caractère substituable
  `SubstituableNeores` (RO.B004.R016, RO.B005.R005). CRM OC (schéma V1.1.4) : `TypeDeCrmOc` (`TypCRM`), `RetourGlobalOc`
  (`CodeRetourDecla`), `CriticiteOc` (`CriticiteRetour`).
- **type d'un paramètre NEOReS** : l'effectif qu'un compte rendu 118 communique (`RO.B008.R001` : A01 l'effectif de
  sécurité sociale, A02 à A05, A07), et la clé d'un effectif de `config/effectifs.json`. `codes_fermes!` sur la table
  que net-entreprises sert, `neores/gip-mds-neores-table-types-de-parametres-20230703.csv`, avec son libellé. Que portent
  un paramètre d'un NEOReS, un effectif mesuré d'un 118, les clés de `config/effectifs.json` (par `Annee`, puis par
  type).
- **identifiant Drive** : l'identifiant que Drive donne à un fichier ou à un dossier : ce qu'un listage rend, le dossier
  où l'on dépose, ce que l'index de la sauvegarde garde de chaque dossier. Un texte opaque, non vide (Google n'en publie
  pas la forme) ; lu à la porte de la réponse de Google ; `IdDrive::RACINE`, le dossier racine du compte (`root`). Le
  nom de la racine de la sauvegarde (`PuppetPaie`) est un nom, pas un identifiant.
- **adresse** : une adresse que le moteur appelle ou montre : un service (Google, net-entreprises, l'Urssaf, le serveur
  du filet, le dépôt des mises à jour), un texte (Légifrance, le CASC-SVP). Son fichier est la porte du réseau : elle
  commence par `http://` ou `https://`, rien d'autre n'est vérifié ; elle s'écrit et s'envoie au caractère près. Une
  adresse que le code compose, `Url::joindre` ; une que le moteur écrit en Rust, `Url::du_moteur` ; une adresse que rend
  un tiers (un lien du Drive, une redirection) se lit à sa porte. Une adresse de courriel est un `Courriel`.
- **dépôt des mises à jour** : d'où une installation reçoit ses versions (`maj/reglage.json`, `depot`), ou ce que la
  publication relit. `Adresse(Url)` ou `Dossier(PathBuf)`, choisi à sa lecture par le début du texte ; il s'écrit tel
  qu'on l'a lu.
- **version de la norme** : la version de la norme DSN d'un fichier (S10.G00.00.006 : `P26V01`, `P27V01`). Une liste de
  la norme, que porte `declarations::norme::Norme` ; une DSN lue d'une version non livrée n'en a pas.
- **fraction** : le numéro de fraction d'une déclaration (S20.G00.05.003), « nd » : la fraction n sur d, n au plus d ;
  « 11 » pour une entreprise non fractionnée. Que portent les options de la DSN mensuelle, la DSN lue, le journal des
  envois et le bilan d'un dépôt ; `Fraction::NON_FRACTIONNEE`.
- **numéro d'ordre** : le rang de constitution d'une déclaration (S20.G00.05.004, et RO.B000.R012 de NEOReS),
  `0|[1-9][0-9]*`, au plus quinze chiffres. Que portent les options des déclarations, la DSN lue, le journal des envois,
  les retours, les charges des signalements ; « aucun » est `None`, le suivant `NumeroDOrdre::suivant` ; écrit en nombre
  par `droit::natures::en_nombre` là où la forme le dit.
- **identifiant de déclaration** : la déclaration qu'un annule-et-remplace ou un annule vise (S20.G00.05.006) : sa date
  de constitution `JJMMAAAA` et son numéro d'ordre ; que portent les options des signalements, la DSN lue, les charges
  des signalements.
- **licence** : la licence d'entrepreneur de spectacles (S21.G00.40.049) reste du texte : la norme ne lui donne qu'une
  longueur (`X [1,100]`), aucun texte déposé ne dit sa forme.
- **nationalité déclarée** : la codification UE du salarié (S21.G00.30.013 : 01 France, 02 Union européenne, 03 EEE hors
  Union, 04 reste du monde). Elle se déduit du pays de nationalité de la liste (la case « Nationalité » de la fiche), ou
  se choisit pour un pays hors de la liste (`droit/src/nationalite.rs` : `codification`, `codification_ue`, la liste
  servie, `servir`). Que portent la fiche, la DSN, l'état du personnel.
- **code risque AT/MP** : S21.G00.40.040, `X [5,6]` de la table RAT : trois chiffres, deux caractères, et le « B » du
  taux bureau ; `SANS_NOTIFICATION` (999ZZ). Il s'écrit comme la DSN l'écrit ; l'arrêté de tarification l'écrit avec un
  point (`92.3AD` : `de_l_arrete`, `a_l_arrete`) ; une saisie se range sans point ni blanc, en capitales. Que portent la
  case du taux AT/MP, un risque de l'arrêté, le taux du barème, la DSN lue (hors forme : vide), la notification de la
  CARSAT (cinq signes, `avec_bureau`), ce que le simulateur annonce.
- **code Urssaf de la DPAE** : l'organisme de recouvrement que la DPAE vise en C_URSSAF (positions 133-136, annexe II.1
  du Format 120) : trois chiffres, s'écrit et se trie comme son texte ; ceux qui existent sont ceux de
  `urssaf-dpae-base.json` (`existe`). Que portent un organisme de la table et celui du territoire d'un département,
  les paramètres d'une DPAE, ce que la route `fiche` dit du code postal tapé (le choix vide de la case) ; celui que la fiche Employeur tape
  (`code_urssaf`, du texte) se lit par `dpae::code_urssaf_saisi`, qui nomme la case.
- **code du service de santé au travail, identifiant d'un SPST** : le service de prévention et de santé au travail
  auquel la compagnie adhère. La DPAE l'écrit en C_MT_DCL, « MT » et trois chiffres, et MT999 pour une médecine interne
  (`CodeMedecine`, la case `medecine_travail` de la fiche) ; le référentiel « sst_dpae » de l'Urssaf
  (`spst-base.json`, `declarations::spst`) et la DSN 2027 (S21.G00.11.025) l'écrivent `IdentifiantSpst`, MT01 pour la
  médecine interne. On passe de l'un à l'autre par `CodeMedecine::du_referentiel` et `CodeMedecine::identifiant_spst`,
  et nulle part ailleurs. Que portent la fiche, la DPAE, le référentiel livré, la DSN écrite et la DSN lue.
- **identifiant du taux de PAS** : S21.G00.50.008, `-1|0|[1-9][0-9]{0,17}` ; `SansCrm` (« -1 », un contrat court sans
  compte rendu) ou le numéro que la DGFiP donne, écrit comme lu. Que portent un taux reçu de la fiche, le compte rendu
  PAS relevé (strict), le taux qui vaut, le prélèvement d'un versement, la paie versée d'un engagement importé, la DSN
  lue (hors forme : vide).
- **clé d'un contrat d'organisme** : un contrat de `organismes-base.json` (`prevoyance_permanents`, `tsintermittents`),
  la CASC-SVP (`CASC`), une contribution de branche (`contribution_<nom>`, `de_la_contribution`). Une clé du logiciel,
  non vide ; que portent une adhésion saisie (`config/organismes.json`), un contrat attendu, la ligne de l'écran, la
  saisie d'`organismes-enregistrer`. Le contrat d'organisme lui-même est `droit::organismes::Contrat`.
- **accord de salaires** : l'`id` d'un accord de `minima-conventionnels.json`, que nomme une valeur du barème datée par
  lui (`accord`). Une clé du logiciel, non vide.
- **classe d'un échec noté** : ce que la mémoire des échecs dit d'un échec : sa classe, un refus ordinaire (`-`), une
  panique (`panique`) ; ce que le diagnostic montre.
- **case d'une saisie qu'un refus nomme** : là où une faute de la charge d'une route se trouve, quel que soit son niveau
  (`socle::forme::lire_saisie`, `Objet::jour_du_mois`) : la clé de la charge qui la porte, ou la case que nomme le
  changement qui la porte (`{"case": "salaire_mensuel", "valeur": …}`). La route en fait sa phrase, la case nommée comme
  sa fiche la montre (`routes::case_nommee`, la seule fabrique, quelle que soit l'entrée qui lit la charge). La case d'un
  changement (`DUnChangement`) est le texte de la clé de la carte : le socle, où se lit la charge, ne voit pas
  `engagement`, dont la carte nomme ses cases (`engagement::carte::libelle_de_la_case`, que la route lit) ; il ne la lit
  pas, il la rend.

**Les codes de la norme** : une liste fermée par rubrique (`droit::natures::ListeDeLaNorme`) : `NatureDeContrat`,
`MotifDeRecours`, `MotifDeRupture`, `ModaliteDuTempsDeTravail`, `BaseAssujettie`, `CotisationDEtablissement`,
`NatureDeLaDeclaration`, `TypeDeLaDeclaration`, `CodeCotisation81`… ; les choix d'une fiche (`StatutConventionnel`, `Civilite`, `Sexe`…)
aussi. Le CTP Urssaf (S21.G00.23.001) se lit dans la table datée de l'Urssaf, pas dans la norme : `CodeCtp`
(`droit/src/organismes.rs`), que portent une ligne de la table des CTP, une ligne du bordereau, les CTP de la réduction
générale et du régime local ; son format dans la table (A, B, C, D, E, F, K, R, V, Y, Z : guide Urssaf de la
régularisation, § 1.3), `FormatDeCtp` (même fichier), lu à la porte de la table, dit comment une ligne se valorise. La
fin du contrat : le type de préavis (S21.G00.63.001), `TypeDePreavis`, la transaction
en cours (62.008), `TransactionEnCours`, le mois de rattachement d'un FCTU (50.020), `RattachementDuVersement`
(`droit/src/preavis.rs`, `fctu-base.json` en dit les propriétés) ; le type d'une prime ou d'une indemnité
(52.001), `TypeDePrime` (`droit/src/type_de_prime.rs`), que portent la rubrique (`dsn_bloc52`), ses lignes de paie et
`permanents-base.json`. L'arrêt (bloc 60) : son motif (60.001), `MotifDArret`, le motif de la reprise (60.011),
`MotifDeReprise`, la subrogation (60.004), `SubrogationDeLArret` (`droit/src/arrets.rs`, `arrets-base.json` en dit
les propriétés ; la case « subrogation » d'un permanent, `fiche::Subrogation`, et la subrogation qu'une convention donne, `clauses::Subrogation` (une pièce du maintien de salaire), sont deux autres notions). Le motif d'une
suspension (65.001), `MotifDeSuspension` (`droit/src/permanents.rs`, ses propriétés : `ProprietesDeSuspension`). Le
contrat et son activité (`droit/src/natures.rs`, `contrats-base.json` dit celles de chaque nature) : l'unité de la
quotité (40.011), `UniteDeQuotite` ; la modalité de déclaration de la fin (62.017, le circuit dérogatoire),
`ModaliteDeDeclarationDeFin` ; le type d'une activité (53.001), `TypeDActivite`, et son unité de mesure (53.003),
`UniteDeMesure`, que portent aussi les activités d'une DSN lue. Le type d'un composant de base assujettie (79.001),
`TypeDeComposant` (`droit/src/base_assujettie.rs`) ; un composant que le barème déclare, son type et le texte qui le
dit (source obligatoire), `Composant79` (`droit/src/forme_bareme.rs`), que portent chaque ligne d'une cotisation de base
31 (`Rubrique::composant_79` : la santé, la prévoyance, les contributions de branche), une cotisation de base 31 à son
taux (`CotisationDsn::composant_79`) et la tranche 2 d'un régime de prévoyance du catalogue (`Tranche2`, son taux, son
assiette, son composant et sa part patronale, `droit/src/bareme/prevoyance.rs`), comme son extension. Le qualifiant
d'assiette d'une ligne du bordereau (23.002), `QualifiantDAssiette` (`droit/src/organismes.rs`), que portent un CTP de
`organismes-base.json`, la réduction du barème et la ligne du bordereau. Le type d'un bénéficiaire externe de l'OETH
(13.002), `TypeDeBoethExterne` (`droit/src/cotisation_etablissement.rs`). L'envoi d'essai ou réel (S10.G00.00.005) est le
mode d'un envoi (`socle::mode::Mode`), dont `droit/src/nature_declaration.rs` déclare la liste de la norme ; la nature de
l'événement déclencheur d'un amorçage (S20.G00.05.011), `NatureDEvenementDeclencheur` (même fichier). Le code d'une taxe du bloc 44 (44.001), `CodeTaxe` (`droit/src/apprentissage.rs`) ;
son motif de non-assujettissement (44.004, table MNATA) est le choix de la fiche `MotifNonAssujettissement`. Le type
de rémunération (51.011), `TypeDeRemuneration` (`droit/src/natures.rs`), la liste entière : ceux que nos natures
déclarent à chaque paie, fermés aux quatre que le moteur calcule (`RemunerationDeChaquePaie`, même fichier, lu de
`contrats-base.json` : 001, 002, 003, 010 ; un autre code ne se lit pas), les heures en plus (017) et l'absence (028, 029)
que `dsn::remunerations` écrit, celui que le `dsn_type` d'une rubrique nomme ; une DSN lue d'un code hors de la
liste laisse la case vide. La période d'affectation d'un composant de versement
(55.004, « AAAAPNN »), `PeriodeDAffectation` (`declarations/src/dsn.rs`) : le trimestre, le semestre ou l'année que le
moteur écrit. La nature du contrat déclarée (40.007), `NatureDuContratDsn`, et le dispositif de politique publique
(40.008), `DispositifDePolitiquePublique` (`droit/src/natures.rs`), que `contrats-base.json` dit par nature
(`Nature::nature_dsn`, `Nature::dispositif`) et dont le calcul lit le CDD de droit privé et le « non concerné »
(CPF-CDD, majoration du chômage). Le code d'option de prévoyance (70.004) reste du texte : « les valeurs de code sont
fournies par l'organisme de prévoyance » (`X [1,30]`).

**Le métier**

| notion | son type | déclaré dans |
|---|---|---|
| engagement | `Engagement` | `engagement/src/lib.rs` |
| contrat (ce que l'engagement fait signer) | aucun type : ce n'est pas une donnée, c'est le document qu'on fabrique depuis l'engagement validé (`Engagement`), comme le bulletin depuis la paie (le contrat, l'avenant, le certificat et l'AER lisent la `Paie` et son engagement ; l'ancien texte d'un avenant, la paie que la version partie a écrite, `etats::paie_ecrite_relue`). Ce que seule la saisie dit du contrat écrit : `engagement::ContratEcrit` ; ses formes : la paie écrite, `FormeDEngagement`, et le contrat parti, `envois::ligne::ContratParti`. Ce qu'une pièce ou un organisme dit d'un contrat est une autre notion : « contrat déclaré ou attesté », qui suit | — |
| contrat déclaré ou attesté (ce qu'une pièce ou un organisme en dit ; une forme par pièce, à sa porte : le bloc 40 d'une DSN lue, `declarations::dsn_lue::ContratDeclare`, et ce que la dernière DSN reprise en déclare pour un contrat de permanent dont la nature est à dire, son `ContratDeclare` avec la nature et le salaire d'un mois entier, `routes::importation::nature::DeclareParLaDsn`, celui qu'une DSN partie a écrit, `changements_contrat::Declare`, ce qu'une AEM, un bulletin ou un certificat atteste, `engagement::importe::ContratAtteste`, avec ses bornes dans la ligne de l'import, `ContratLu`, `ContratRelu`, l'enregistrement AEM, `import::dsn_aem::ContratAtteste`, la colonne d'une AER, `aer::Ligne` ; le registre de l'import le lit dans sa ligne, `import::attestes::Atteste`, et le calendrier des mois passés dans la sienne, `routes::mois::Atteste`. Le contrat d'un permanent s'atteste mois par mois, aux dates du mois dans le contrat, par un seul découpage, `Importe::mois_par_mois`) | `ContratDeclare` | — |
| acte d'un contrat parti | `envois::ligne::ActeDuContrat` | `envois/src/ligne.rs` |
| ce qu'est un papier parti parmi ceux de son contrat, la seule clé qui le place (le contrat, ou celui qui l'a refait ; un avenant sous son numéro ; un avenant parti sans numéro, qui ne se place pas) | `envois::ligne::PieceDuContrat` | `envois/src/ligne.rs` |
| question d'un papier imprimé qui attend et se refait (« L'avenant n° 1 imprimé a-t-il été signé ? »), que pose le bouton qui le fait partir, et ses deux réponses, chacune ce qu'elle fait (`CeQueFaitLaReponse`) : oui, il se note signé par son geste (`contrat-recu`) et le changement part en avenant suivant ; non, elle met le contrat dans la case `non_signes`, et il se refait | `routes::contrats::QuestionDuPapier` ; `routes::ecran::QuestionDuRang` ; `ReponseDuRang` ; `CeQueFaitLaReponse` | `routes/src/contrats.rs`, `routes/src/ecran.rs` |
| contrats du mois dans la boîte des contrats (`signature-apercu`) : chacun le papier que sa pastille nomme et le geste qui l'ouvre, `papier-apercu` ou `piece-partie` ; ce qu'il ajoute, coché, à chaque bouton du bas, case par case (contrats, avenants, renvois, papiers à noter signés ou pas signés) ; un bouton du bas, qui fait partir (imprimer, envoyer / réenvoyer à la signature) ou qui note (signé, non signé) | `routes::contrats::ContratASigner` ; `PartDuContrat` ; `GesteDesContrats` ; `GesteDesRecus` | `routes/src/contrats.rs` |
| papier noté signé ou pas signé (`contrat-recu`) : ce qui le désigne, le contrat et son avenant ; ce que la route rend, la note de chacun ; une note prête à s'écrire, tout ce qui peut la refuser déjà lu | `routes::contrats::PapierVise` ; `ChargeRecu` ; `NotesRecues` ; `NoteRecue` ; `NotePreparee` | `routes/src/contrats.rs` |
| les versions d'un contrat (`versions-du-contrat`) : celles où un terme change, chacune avec les papiers partis sur elle et leurs gestes ; et la carte qui reprend une version (`revenir-a-la-version`) | `routes::contrats::ChargeVersions` ; `VersionsDuContrat` ; `VersionDuContrat` ; `PapierDeLaVersion` ; `ChargeRevenir` ; `Revenue` | `routes/src/contrats.rs` |
| ce qui est parti pour la DPAE d'une embauche (`dpae-partie`) : chaque dépôt qui la porte, test et réel, son fichier et ses retours | `routes::historique_mois::ChargeDpaePartie` ; `DpaePartie` ; `DepotParti` ; `PieceDeLaFrise` (une pièce envoyée ou reçue, qui s'ouvre d'un clic) | `routes/src/historique_mois.rs` |
| ce qui est parti pour la DSN d'un mois (`dsn-partie`) : son échéance, le jour où elle se dépose, chacun de ses dépôts | `routes::historique_mois::DsnPartie` ; `DepotParti` | `routes/src/historique_mois.rs` |
| une lecture d'un salarié pour un mois (`documents-partis`, `apercu-du-bulletin`) : sa charge, le mois et le salarié | `routes::etapes::ChargeDuSalarieDuMois` | `routes/src/etapes.rs` |
| les documents d'un salarié partis pour un mois (`documents-partis`) : chaque envoi, chaque fichier | `routes::historique_mois::FriseDesDocuments` ; `DepotParti` | `routes/src/historique_mois.rs` |
| le journal des gestes de la compagnie (`journal-des-gestes`, `journal/gestes.jsonl`) : chaque geste qui écrit ou engage, qui l'a fait, fait ou refusé | `routes::journal_des_gestes::GesteNote` ; `Main` ; `ChargeJournal` ; `JournalDesGestes` | `routes/src/journal_des_gestes.rs` |
| boîte des documents à envoyer (`envoi-apercu`) : le mois, ou depuis le carré Documents d'une carte, son seul salarié (seules ses paies se lisent) | `routes::documents::ChargeEnvoiApercu` | `routes/src/documents.rs` |
| bulletin d'une paie validée, regardé sans rien envoyer (`apercu-du-bulletin`) : ce que la route rend, sa phrase et sa boîte, le PDF écrit, sans numéro (« aperçu »), dans le dossier des aperçus, puis le bulletin en clair de chaque paie | `routes::documents::BulletinVu` | `routes/src/documents.rs` |
| bulletin en clair d'une paie (que montrent la boîte d'un bulletin et le simulateur, `routes::documents::bulletin_en_clair`) : une rangée (une ligne de rémunération, un remboursement, une rangée du détail des cotisations, un montant du bulletin, l'impôt) ; ce qu'est un montant (mis en valeur, seulement dit, versé par l'employeur) ; l'impôt sur le revenu, sa ligne, sa base, son taux et ce qu'il retient | `documents::bulletin::RangeeDuBulletin` ; `SorteDeMontantDuBulletin` ; `ImpotDuBulletin` | `documents/src/bulletin.rs` |
| détail des cotisations d'une paie, celui de l'annexe du modèle complet et du bulletin en clair : une partie, la ligne du bulletin qui porte des cotisations, une ligne de cotisation, une contribution qu'elle regroupe (« dont … »), un total | `documents::bulletin::RangeeDuDetail` | `documents/src/bulletin.rs` |
| papier qui partirait, regardé avant l'envoi (`papier-apercu`) : ce qui le désigne, un seul papier, le contrat ou l'avenant avec sa date d'effet, dans les cases d'un départ (`ContratVise`, `AvenantVoulu`) ; ce que la route rend, sa phrase et son PDF ; le geste « voir » qui l'ouvre | `routes::contrats::ChargePapier` ; `PapierVu` ; `GesteDuVoir` | `routes/src/contrats.rs` |
| état des papiers à signer d'un engagement (le dernier papier signé, le papier qui attend, ce qu'il reste à faire, l'avenant qui n'attend plus : la seule décision) | `engagement::etats::EtatDesPapiers` | `engagement/src/etats.rs` |
| ce qu'il reste à faire signer d'un engagement (rien, le contrat refait, un avenant, ou ce qui ne se compare pas) | `engagement::etats::AFaire` | `engagement/src/etats.rs` |
| papier parti à signer (contrat ou avenant : son numéro d'avenant, sa signature lue sur sa ligne, par courriel ou non, la version de l'engagement qu'il portait, son jour, son rang au journal), tel que la lecture du journal le note | `engagement::departs::Papier` | `engagement/src/departs.rs` |
| papiers dont la décision attend la réponse (rang de la ligne, salarié, contrat, avenant) : ce que la relève de la boîte cherche | `envois::etats::PapiersQuiAttendent` | `envois/src/etats.rs` |
| acte qu'une case exige | `declarations::champs::ActeExigeant` | `declarations/src/champs.rs` |
| marqueur | `droit::marqueurs::Marqueur` | `droit/src/marqueurs.rs` |
| modèle de contrat choisi | `IdDeModele` | `engagement/src/carte.rs` |
| carte que le calcul lit (une carte valide, `CarteValide`, seule voie de ce qui se saisit, se valide, se montre ou se déclare : un CDDU y joue toujours son spectacle ; ou, pour la seule comparaison d'une paie importée, un CDDU dont les pièces ne désignent aucun spectacle, calculé sans lui, sur la convention de la compagnie) ; qui lit les cartes (la saisie, ou la comparaison, dont la preuve ne se fabrique que dans `ecarts::refaire`) | `CarteLue`, `LectureDesCartes`, `PourLaComparaison` | `engagement/src/carte.rs`, `engagement/src/lib.rs`, `engagement/src/ecarts.rs` |
| fait qui ouvre une case de la carte (plusieurs établissements, contrat écrit ici, modèles au choix, numéro à dire, fin ce mois, motif avant terme, fait que le motif de la fin appelle, préavis non effectué, paie importée, temps plein, heures décomptées par semaine, temps partiel, niveau du métier à dire, lignes à saisir : la carte de CDDU nomme son salarié ou porte des lignes) | `FaitQuiOuvre` | `engagement/src/carte.rs` |
| fait de la fin qu'un motif appelle (notification, engagement du licenciement, signature de la convention, transaction, droit à la retraite, préavis non effectué, précarité due, salaire reconstitué, congé parental à temps partiel) | `droit::permanents::FaitDeRupture` | `droit/src/permanents.rs` |
| brut d'un mois du salaire de référence d'une indemnité de fin de contrat (R. 1234-4) : sa part ordinaire et ses primes annuelles, que la moyenne des douze derniers mois prend telles quelles et le tiers des trois derniers pour trois douzièmes (« à due proportion ») ; d'une paie validée, les lignes soumises d'une rubrique de prime annuelle (`Rubrique::prime_annuelle`) ; la paie reprise, telle que l'import la rend au solde, ne garde pas ses lignes : son brut entier est ordinaire (`engagement::solde`, le seul lecteur) | `droit::permanents::BrutDuMoisDeReference` | `droit/src/permanents.rs` |
| carte d'un engagement telle que la route la rend (ses cases ouvertes et leur place, le geste « + une ligne » quand elle nomme son salarié, ses choix, son pré-remplissage, ses lignes, sa faute) | `routes::mois::CarteRendue` | `routes/src/mois.rs` |
| ce qu'une carte montre tant que l'aperçu n'a pas rendu sa paie (ses cases ouvertes sans rien lire du moteur, `CarteValide::cases_de_la_saisie`, et le geste « + une ligne » quand elle nomme son salarié), que rendent les routes `saisie`, `copier-engagement` et `enregistrer-saisie` (`ouvertes`) | `routes::mois::CasesDeLaSaisie` | `routes/src/mois.rs` |
| ligne de paie d'une carte telle que la route la rend (sa place, sa quantité, la somme de ses jours quand ils disent la leur, son montant, s'il se vise, le « Détail » de ses jours, ce que le moteur pose sous elle, ses cases obligatoires vides, `a_remplir`, d'où l'étoile de chacune, et les choix de ses cases qui ne valent que pour elle, `choix` : les mois qu'un rappel de salaire peut corriger) | `routes::mois::LigneRendue` | `routes/src/mois.rs` |
| mots de la boîte du montant visé, autour de sa case et de la liste de ce qui se vise (« Viser [ ] € de [ ▾ ] »), que rend la route `ajuster` sans montant | `routes::mois::MotsDeLaVisee` | `routes/src/mois.rs` |
| une ligne de la boîte qui date le changement d'une fiche : son titre, avant, après, et son détail ; le métier y tient en une ligne | `routes::fiches::ecriture::LigneADater` | `routes/src/fiches/ecriture.rs` |
| faute qui empêche les lignes d'une carte de se rendre en entier, dite une fois sur la carte (le mois où elle vit qui ne se lit pas, la carte, ou l'une de ses lignes avec son `RangDeLigne`) | `routes::mois::FauteDesLignes` | `routes/src/mois.rs` |
| ce qui se vise d'une paie (le brut, le net, le coût employeur, avec ou sans les indemnités de frais) | `engagement::viser::Cible` | `engagement/src/viser.rs` |
| montant qui se vise, d'où l'on part (sa cible, son libellé, ce qu'il fait aujourd'hui ; pour une ligne, ce qu'elle ajoute à la carte) | `routes::mois::Depart` | `routes/src/mois.rs` |
| ce que la visée d'un montant a trouvé (atteint, écart, taux qui changent) | `routes::mois::Trouve` | `routes/src/mois.rs` |
| montant que la carte montre sous ses cases (le net en tête, le net payé quand il se connaît, le brut, le coût employeur) : son nom, sa valeur, la cible sous laquelle il se vise | `routes::mois::MontantDeLaCarte` | `routes/src/mois.rs` |
| détail des jours du mois d'une ligne (« Détail », son étoile tant qu'une case obligatoire y est vide, replié, ouvert de lui-même quand un jour dit son détail ou coche une case ; ouvert, les titres de ses colonnes une fois, autant que la ligne en demande, puis une rangée par jour, puis son pied) | `routes::mois::ParJour` | `routes/src/mois.rs` |
| clé d'une ligne au pied de son détail, la case telle que la route la rend (sa clé, `engagement::ligne::Cle` ; sa place, `engagement::carte::PlaceDeLaCase` : en tête du détail, avant les jours, visible son nom devant, les heures d'une semaine, d'un mois ou d'une ligne sans jour du mois (« Heures par semaine ») ; au pied, visible son nom devant, le pays d'une journée à l'étranger ; ou repliée sous son nom, le territoire et le palier d'un frais ; son nom, sa forme, son survol) | `routes::mois::CleAuPied` | `routes/src/mois.rs` |
| titre d'une colonne du détail des jours (son nom, son survol, son aide, et le titre commun qu'elle partage avec ses voisines, `groupe`, un texte fixe : « Directement par la compagnie » au-dessus de Logé, Nourri le midi, Nourri le soir ; le « i » et le survol se posent sur le nom de la case, jamais sur une valeur ; l'étoile, sur chaque case qui manque) | `routes::mois::TeteDuDetail` | `routes/src/mois.rs` |
| d'où vient une rubrique, sous le « i » de sa ligne (les textes qui la fondent, ce qu'en dit l'article de convention, les passages à lire : tout du fondement que le catalogue livre, ce qu'en lit une compagnie de sa convention, `droit::source::PassagesLus`, et `d_une_autre_convention` quand ce sont ceux d'une autre convention : la bulle est alors en ocre) | `routes::ouverture::DOuVientLaRubrique` | `routes/src/ouverture.rs` |
| ce qu'une compagnie lit du fondement d'une valeur (`Fondement::pour_la_convention`) : les passages de sa convention, sinon ceux d'aucune convention (la loi, le BOSS, net-entreprises) (`SesTextes`) ; faute d'eux, ceux d'une autre convention (`DUneAutreConvention`), pour qu'aucune rubrique qui a une définition déposée ne reste sans « i » | `droit::source::PassagesLus` | `droit/src/source.rs` |
| une aide et sa référence, sous un « i » (ce qu'elle demande ou dit pour remplir, puis sa référence, le texte déposé qui la fonde : la convention, son annexe, son article, et les passages à lire) : l'aide d'une case, qui en a toujours une (une colonne du détail, une clé d'une ligne, une case qu'un frais coche, `engagement::aide_de_case`) ; pas celle d'une case de fiche, qui est un texte | `engagement::ligne::AideCitee` | `engagement/src/ligne.rs` |
| l'aide d'une ligne, sous son « i » : ses deux formes, citée (`engagement::ligne::AideCitee`) quand un texte la fonde, ou seule (ce qu'elle dit, ses passages à lire) ; ce que le moteur pose sur elle (`engagement::ligne::Marques::aide`), celle qu'une rubrique porte toujours (`engagement::aide_de_la_rubrique`) | `engagement::ligne::Aide` | `engagement/src/ligne.rs` |
| aide d'une ligne d'une carte, à son rang (son rang, et son aide, `engagement::ligne::Aide`) | `routes::mois::AideDeLigne` | `routes/src/mois.rs` |
| rangée d'un jour d'une ligne, dans son détail (sa date, une case par colonne, la croix qui retire le jour) | `routes::mois::JourRendu` | `routes/src/mois.rs` |
| geste d'une carte sur ses lignes tel que la route le rend (son libellé, et le changement qu'il ajoute à ceux d'`enregistrer-saisie`), et ceux d'une carte (« + une ligne », la croix de chacune) | `routes::mois::GesteSurLesLignes`, `routes::mois::GestesDesLignes` | `routes/src/mois.rs` |
| case d'un jour sous une colonne du détail (sa quantité suivie du mot de sa rubrique accordé, son détail, son lieu, ou une case qu'il coche) | `routes::mois::CaseDuDetail` | `routes/src/mois.rs` |
| case qu'un jour coche, telle que la route la rend (la clé `cases` du jour, son code, sa forme, si elle est cochée, le mot « oui ») | `routes::mois::CaseCocheeRendue` | `routes/src/mois.rs` |
| ligne que le moteur pose sous une ligne de la carte (ce qu'elle dit, son montant : la majoration des heures des journées de grande amplitude, celle des heures supplémentaires de la semaine à chaque palier, la majoration d'amplitude qui s'en déduit) ; la route les rend en liste, `posees` ; elle n'est pas une case | `routes::mois::LignePosee` | `routes/src/mois.rs` |
| ce que lit une case d'une ligne de paie (la paie, le contrat, la DSN, et si l'un ne se fait pas sans elle : son étoile, son survol « Écrit au contrat ») ; ses actes sont ceux de `declarations::champs::ActeExigeant`, et ce qu'elle sert `declarations::champs::Sert` | `routes::ouverture::CeQueLitUneCase` | `routes/src/ouverture.rs` |
| colonne fixe des lignes d'une carte (« Rubrique, Jours, Quantité, Taux, Montant », toujours là, même vide : son rang, sa clé, son titre, sa forme, son survol ; aucune étoile, elle est dans la case qui manque ; la liste, `engagement::ligne::COLONNES`) | `routes::ouverture::ColonneDeLigne` | `routes/src/ouverture.rs` |
| ce que compte une unité d'un frais à limite, celle de sa limite : une nuit (la nuitée), un jour (la double résidence, l'installation, la journée à l'étranger), un repas (le repas, la restauration) ; une nuit et un jour se comptent un par jour coché (`QuantiteDeLigne::par_dates`), un repas se tape ; son nom dans l'aide d'une ligne coupée | `engagement::UniteDUnFrais` | `engagement/src/lib.rs` |
| case cochée, d'une ligne (ses `cases`, qui valent pour chacun de ses jours : Paris, l'hôtel ou un repas payé par la compagnie) comme d'un de ses jours (les `cases` du jour : l'amplitude de ce jour a passé celle que la convention fixe ; un repas au restaurant), un seul type aux deux endroits, écrite par son code, et lue par sa forme écrite (`CaseCocheeEcrite`), où l'ancien « justificatif conservé » se lit et ne dit rien ; un jour ne coche que celles que sa rubrique se coche jour par jour (`cases_du_jour`, `frais_coches_par_jour`) | `engagement::ligne::CaseCochee`, `CaseCocheeEcrite` | `engagement/src/ligne.rs` |
| majoration des heures d'une journée de grande amplitude qu'une annexe fixe, une par annexe avec son texte (l'amplitude, les heures au-delà desquelles on majore, le pourcentage, la pause qui fixe le seuil au-delà duquel le jour la passe forcément, `passe_forcement` ; 3090 : annexe IV, art. 3.3.1 ; annexe 2, note [1] de l'avenant de salaires) | `droit::clauses::AmplitudeJournaliere` | `droit/src/clauses.rs` |
| pause qu'une journée de travail impose (sa durée, dès que le travail du jour atteint tant d'heures ; 3090, annexe IV, art. 3.2.7 ; C. trav. L. 3121-16), celle que l'amplitude d'un jour compte | `droit::clauses::PauseDuJour` | `droit/src/clauses.rs` |
| heures supplémentaires de la semaine civile qu'une annexe fixe à ses techniciens, quel que soit leur contrat, une par annexe avec son texte : aux seuil et taux de la loi (`droit::permanents::HeuresSupplementaires`, qu'elle ne recopie pas), et ce qu'elle y ajoute, si la majoration d'amplitude de la semaine s'en déduit (3090 : annexe IV, art. 3.2.9 et 3.3.1 ; annexe II, III.3, art. 3) | `droit::clauses::HeuresSupplementairesDeLaSemaine` | `droit/src/clauses.rs` |
| délai de l'avenant écrit qu'une convention fixe après l'accord des parties (3090, art. 7.1 ; 1285, V.3 : 15 jours ouvrés), d'où l'échéance de l'avenant à faire, comptée depuis la validation de la version qu'il fait signer (`droit::echeances::avenant_ecrit`) | `droit::clauses::AvenantEcrit` | `droit/src/clauses.rs` |
| heures supplémentaires de la loi : la durée légale de la semaine au-delà de laquelle une heure est supplémentaire, et les deux paliers de leur majoration (C. trav. L3121-27, L3121-28, L3121-36) | `droit::permanents::HeuresSupplementaires` | `droit/src/permanents.rs` |
| heures supplémentaires de la semaine d'une carte, telles que le moteur les pose : la loi qui les majore, et les lignes de leur majoration et de l'amplitude déduite, chacune sous la ligne d'heures qui porte son taux ; chaque heure a son rang dans la semaine du salarié, par son jour, puis par l'engagement (le premier commencé, puis l'ordre de l'écran), lu dans la saisie des autres cartes valides, jamais en calculant leur paie ; la majoration d'amplitude de toute la semaine se déduit, paie après paie dans l'ordre de leur première heure, chacune au plus sa majoration d'heures supplémentaires | `engagement::heures_en_plus::DeLaSemaine` | `engagement/src/heures_en_plus.rs` |
| paie de la semaine d'un salarié, telle que le décompte de ses heures supplémentaires la désigne et range ses heures un même jour (le début de son engagement, son mois, son rang dans l'écran de ce mois) ; et ce qu'un de ses jours apporte à la semaine (ses heures, son taux, la majoration d'amplitude qu'il paie) | `engagement::heures_en_plus::PaieDeLaSemaine`, `engagement::heures_en_plus::Apport` | `engagement/src/heures_en_plus.rs` |
| jour des lignes d'une carte : ses heures sur toutes ses lignes d'heures de travail, s'il est coché « Amplitude de plus de 10 heures », le taux le plus haut de ses lignes et le rang de la première qui le porte ; la majoration d'amplitude et les heures supplémentaires de la semaine le lisent (`engagement::amplitude::par_jour`) | `engagement::amplitude::JourDeTravail` | `engagement/src/amplitude.rs` |
| case d'un jour d'une ligne (sa quantité, son détail, son lieu : sa clé, celle du jour ou celle de la ligne, `de_la_ligne`, pour le lieu du premier jour, libellé, forme, valeur, pré-rempli, si elle est obligatoire et si elle manque, obligatoire et vide, d'où son étoile, et rien d'autre ; elle porte sa valeur, quand `engagement::carte::CaseOuverte` ne dit que quelle case de la carte s'ouvre et sa place, la valeur restant sur la carte ; elle n'a ni bloc, ni largeur, ni place, ni aide, que `routes::fiches::CaseDeLaFiche` exige d'une case de fiche : sa place est sa rangée dans le détail inscrit au contrat) | `routes::mois::CaseDuJour` | `routes/src/mois.rs` |
| carte proposée à un autre salarié (la copie d'un engagement du mois, lignes et rubriques comprises, sans son salarié, son métier et son niveau, ni ce qui est au salarié ou à un acte, `Brouillon::proposee_a_un_autre_salarie` : les changements qui la font d'une carte neuve ; la route `copier-engagement` la rend avec le geste qui l'écrit, `enregistrer-saisie` sur une carte neuve. Ni la copie d'une paie versée, `Copie` d'une pièce importée, ni une copie de compagnie, `SorteDeCopie`) | `routes::mois::CarteProposee` | `routes/src/mois.rs` |
| carte d'un engagement validé qu'on modifie, pas encore écrite : son mois et sa carte, posés par-dessus l'engagement (ou le versement de rappels) qui reste validé ; l'écran la montre et la calcule à sa place, dans le mois tel qu'elle le voit, et les totaux du mois la comptent ; les autres cartes, ce qui s'écrit et ce qui part comptent l'engagement validé ; « Modifier l'engagement » l'écrit, « Annuler » l'efface | `engagement::stock::CarteEnBrouillon` | `engagement/src/stock.rs` |
| carte validée de l'écran, que `enregistrer-saisie` change par son brouillon : telle qu'elle est écrite, son brouillon, et ce qui la porte (un engagement validé, ou le versement validé de rappels d'un contrat fini, `routes::mois::PorteurValide`) | `routes::mois::CarteValidee` | `routes/src/mois.rs` |
| carte validée que l'aperçu montre par son brouillon : son brouillon, et la carte qu'il montre à sa place, que l'aperçu calcule dans le mois tel qu'elle le voit (elle par son brouillon, les autres telles qu'elles sont validées) | `routes::mois::CarteModifiee` | `routes/src/mois.rs` |
| brouillons de cartes validées qu'un mois prend : tous (l'écran les montre), celui d'une seule carte (le mois tel qu'elle le voit, pour son calcul), ou aucun (le mois tel qu'il est validé) | `routes::mois::Brouillons` | `routes/src/mois.rs` |
| fiche telle que la route la rend, telle qu'on la saisit (route `fiche` : son en-tête, l'encart de ses erreurs, ses cases ouvertes dans l'ordre de `champs-base.json`, si « Avancé » s'ouvre, les cases dont la route a récrit la saisie, l'historique de ses cases datées en mots) | `routes::fiches::FicheRendue` | `routes/src/fiches/rendue.rs` |
| case ouverte d'une fiche telle que la route la rend (sa clé, son bloc, sa largeur, son libellé, sa forme, sa place, son aide, son exemple, sa valeur, son pré-rempli, ses choix et s'ils se cochent en boutons, ses parties, ce que le moteur dit sous elle, les pages que cela fait lire (`lire`, des `TexteALire`), où elle renvoie, ses temps en mots, sa faute ; aussi la case qu'une ligne de « Pour démarrer » fait remplir, et la case d'un écran rendu, sous sa propre clé : un contrat de la DSN) | `routes::fiches::CaseDeLaFiche` | `routes/src/fiches/rendue.rs` |
| une lecture qu'une case fait avec les cases de son écran (le lien « Ce qui part avec votre message » sous la case du message) : son libellé, sa route et sa charge, à laquelle la page ajoute ce que disent les cases de l'écran ; la route rend l'écran qui se pose sous la case | `routes::fiches::LectureDeLaCase` | `routes/src/fiches/rendue.rs` |
| écran qu'une route rend tel qu'on le voit et le saisit (ce qu'il dit en tête, ses encarts ; les gestes de l'écran entier, « Remettre les comptes livrés » ; ses rangs ; ses cases ; l'historique de ses cases datées en mots ; ses tuiles ; l'écran qui se pose dessous ; la route qu'il appelle en se montrant ; le geste qui enregistre ses cases ; ses gestes posés en bas plutôt qu'en tête, `gestes_a_la_fin` ; ses rangs sous ses gestes plutôt qu'au-dessus de ses cases, `rangs_sous_les_gestes` (un besoin des Exports) ; ce qu'il n'a pas ne s'écrit pas ; la route le dit par sa fiche, `catalogue::Ecran::Rendu`, ou `catalogue::Ecran::RenduAvance` sous « Avancé », et la page le pose, `poserLEcranRendu` : Configuration › Organismes et contrats et Configuration › Plan comptable, des cases ; Configuration › Signature & tampon et Configuration › Mots de passe, des rangs) | `routes::ecran::EcranRendu` | `routes/src/ecran.rs` |
| rubriques propres à la compagnie (`config/rubriques-compagnie.json` : une rubrique livrée qu'elle ajuste, une rubrique à elle, ou la copie d'une rubrique, `copie_de`, qui se paie et se déclare comme son originale, son nom par-dessus ; ce que la livraison dit de l'originale par son code vaut pour la copie, `catalogue::Regles::de`) ; lue par une seule fonction, écrite par Configuration › Rubriques | `droit::catalogue::RubriquesDeLaCompagnie` | `droit/src/catalogue.rs` |
| rubriques que la compagnie passe sous la barre de la liste d'une ligne (`config/rubriques-sous-la-barre.json` : pour tous les salariés, ou pour un métier ; rien ne monte au-dessus par elle ; Configuration › Rubriques, « Proposées en tête de liste ») | `engagement::proposees::RubriquesSousLaBarre` | `engagement/src/proposees.rs` |
| ligne de la page « Plan comptable » : un compte que l'export comptable écrit, par sa place dans le plan (le brut, les frais, le net, le prélèvement à la source, une retenue, une cotisation, un regroupement, un organisme, le compte d'attente de ce qui est à répartir, les congés), sa section, et les comptes qu'elle porte (de charge, de tiers) ; ce que la page en montre et ce qu'elle envoie | `documents::plan_comptable::LigneDuPlan`, `documents::plan_comptable::SectionDuPlan`, `documents::plan_comptable::ComptesDeLaLigne`, `documents::plan_comptable::LigneMontree`, `documents::plan_comptable::ComptesSaisis` | `documents/src/plan_comptable.rs` |
| plan comptable que la compagnie écrit (`config/plan-comptable.json` : les seuls comptes qui diffèrent du plan livré, et ce qui n'est pas un compte, tel qu'elle l'écrivait), tel que la route l'écrit | `documents::plan_comptable::PlanDeLaCompagnie` | `documents/src/plan_comptable.rs` |
| organisme qui encaisse un montant de cotisation : sous l'identifiant que la DSN lui donne (le SIRET d'un versement, le code d'un organisme complémentaire délégataire), ou, pour un organisme que la DSN ne paie pas, sa clé hors DSN dans `organismes-base.json` (`afdas`) ; la clé de `organismes` du plan comptable, qui n'en dit que le compte de tiers | `droit::organismes::CleDOrganisme` ; `droit::organismes::CleHorsDsn` | `droit/src/organismes.rs` |
| organisme que la DSN ne paie pas (l'Afdas) : sa clé, son nom, le texte qui dit qu'il collecte ; le taux de ce qu'il encaisse est un composant d'une ligne du barème | `droit::organismes::OrganismeHorsDsn` | `droit/src/organismes.rs` |
| cotisation de la DSN qui paie une ligne du bulletin (`paie_la_ligne` : le chômage, les Congés Spectacles, la prévoyance), déclarée à son organisme, et son montant au taux sur une assiette | `droit::forme_bareme::CotisationDsn` | `droit/src/forme_bareme.rs` |
| composant d'une part patronale que plusieurs organismes encaissent (`autres_1` des intermittents) : son nom, un taux et l'organisme qui l'encaisse ; le taux de la ligne en est la somme | `droit::forme_bareme::ComposantAUnOrganisme` | `droit/src/forme_bareme.rs` |
| contribution qu'une ligne d'une paie regroupe : son composant au barème (nom, taux, texte) et ce qu'elle fait du montant de la ligne | `engagement::encaissements::ContributionDeLaLigne` | `engagement/src/encaissements.rs` |
| ce qu'un organisme encaisse d'une ligne d'une paie (qui l'encaisse : un organisme, ou à répartir, avec l'origine de la paie, son mois et pourquoi ; sa part, son taux et sa base, ses montants salarial et patronal), chaque ligne avec ses parts : le journal comptable et les cotisations par organisme le lisent, seul chemin d'une ligne vers son organisme, celui de la DSN ; ce qui est à répartir va au compte d'attente du plan | `engagement::encaissements::PartEncaissee` ; `engagement::encaissements::LigneEncaissee` ; `engagement::encaissements::Encaisseur` | `engagement/src/encaissements.rs` |
| ce qui est à répartir sur une période, dit en peu de phrases : une par origine de la paie (importée, faite dans le logiciel) et par raison, avec ses mois, son nombre de lignes de bulletin et leur montant ; le journal comptable et les cotisations par organisme le disent ainsi | `engagement::encaissements::ARepartir` ; `engagement::encaissements::OrigineDeLaPaie` ; `engagement::encaissements::ARepartirDeLaPeriode` | `engagement/src/encaissements.rs` |
| geste qui enregistre les cases d'un écran rendu (sa route, sa charge, le champ de la charge où vont toutes les cases de l'écran, chacune sous sa clé, ou aucun : chacune sous sa clé dans la charge même, celles d'une boîte de saisie ; son libellé ; la case de l'écran posée à côté de son bouton, « Urgent » à côté de « Envoyer » ; pas un `GesteDeRoute`, qui fait saisir dans sa boîte des champs de la charge que sa fiche décrit) | `routes::ecran::EnregistrerLEcran` | `routes/src/ecran.rs` |
| colonne d'un tableau qu'une route rend à l'écran (son en-tête, à droite pour un nombre, discrète pour ce qui précise la ligne, les parties qu'elle tient dans un tableau qui se saisit, la colonne d'un fichier tel qu'il est écrit, `fichier`, la marque de la colonne de ce que vise la personne : le livre de paie des Exports, les lignes du bulletin d'une carte importée ; pas une colonne d'un état exporté, `documents::tableaux_export::Colonne`, que sa clé d'état et son genre font) | `socle::ecran::ColonneRendue` | `socle/src/ecran.rs` |
| tableau qu'une route rend à l'écran (son titre s'il en a un, ses colonnes, ses rangées : le livre de paie des Exports, les lignes du bulletin d'une carte importée, les paies de `droits-des-pieces`) | `socle::ecran::TableauRendu` | `socle/src/ecran.rs` |
| fichier que le logiciel vient d'écrire, tel que sa boîte le propose (ce qu'elle dit et ce qu'il faut en savoir ; le fichier sous la compagnie, son nom, et l'adresse où la fenêtre le sert, `socle::ecran::ADRESSE_D_UN_FICHIER_ECRIT`, et le bouton qui le télécharge ; le dossier où il est rangé et le bouton qui l'ouvre ; les fichiers écrits avec lui, `avec`, des `FichierJoint`) : le dossier de salariés, un état exporté, l'export comptable | `socle::ecran::FichierEcrit` | `socle/src/ecran.rs` |
| fichier écrit avec un autre, dans le même dossier, que la boîte de l'autre propose (sa phrase, le fichier sous la compagnie, son nom, son adresse, le bouton qui le télécharge ; ni titre ni dossier, ceux de l'autre) : le fichier pour la banque de l'état des virements | `socle::ecran::FichierJoint` | `socle/src/ecran.rs` |
| ce que le dossier de salariés écrit, et donc ce qu'on en fait (le trait que `construire` suit) | `RangementDuDossier` | `routes/src/dossier_salarie.rs` |
| un fichier pour tous : un zip, un dossier par salarié dedans, ou le fichier d'un seul salarié (`dossier-salarie` : on le télécharge) | `UnFichierPourTous` | `routes/src/dossier_salarie.rs` |
| un fichier par salarié, le sien : le seul dossier qui s'envoie (`dossier-envoyer`) | `UnFichierParSalarie` | `routes/src/dossier_salarie.rs` |
| rangée d'un tableau qu'une route rend à l'écran (ce qu'elle est : une ligne, le sous-total d'un groupe, le total général, le titre d'une partie ; ses cellules déjà dites, une par colonne ; ce que dit le « i » d'une cellule, quand on l'ouvre, `infos` ; ce que dit une cellule, écrit devant elle, `legendes` ; dans un tableau qui se saisit, son rang dans la case) ; la sorte d'une rangée, la même pour un état exporté : une ligne, le **détail** d'une ligne (une paie sous le virement qui la compte, que la réponse de la route porte sous sa ligne, `detail`, que le PDF et le classeur écrivent en gris et en retrait, et que le CSV et le TSV disent dans leur colonne « Rangée »), un sous-total, le total général | `socle::ecran::RangeeRendue`, `socle::ecran::SorteDeRangee` | `socle/src/ecran.rs` |
| rangées qui se saisissent dans un tableau rendu (la case de la charge dont elles sont les rangées, le bouton qui en ajoute une, celui qui en retire une ; chaque colonne dit les parties qu'elle tient, chaque rangée son rang, l'unité qui suit la saisie d'une partie : les lignes prévues dans le tableau des paies de `droits-des-pieces`) ; cette unité, telle qu'elle s'écrit (l'euro) | `socle::ecran::SaisieDuTableau` ; `socle::ecran::UniteDUnePartie` | `socle/src/ecran.rs` |
| ce que le lecteur des AEM déposées dit d'un fichier du dossier lu (son nom, et pourquoi : le fichier ne se lit pas ; dans un enregistrement ignoré, son numéro de sécurité sociale, ses dates, une fin avant son début, sa date d'attestation, ses heures, cachets ou jours ; ou une case laissée vide, son numéro d'objet) | `import::dsn_aem::NoteDUneAem` ; `import::dsn_aem::PourquoiUneAem` | `import/src/dsn_aem.rs` |
| ce qui manque à une AEM lue dans un PDF pour attester un contrat (elle en corrige une autre, ce qu'elle dit d'elle-même ne tient pas, ou ses cases qui ne se lisent pas : le numéro de sécurité sociale, le mois, les dates, les heures, cachets et jours, le brut, une période dans le mois) | `import::aem_lu::ManqueDUneAem` ; `import::aem_lu::CaseDUneAem` | `import/src/aem_lu.rs` |
| pièce en image de l'écran des droits d'un intermittent, du dossier d'import, ou contrat en image de la relecture des contrats, lue hors du moteur (le fichier posé dans `mes-pieces/`, `import/` ou `mes-contrats/`, et page par page la taille de l'image en pixels et les mots reconnus, chacun sa boîte : la charge `lu_sur_image` de `droits-des-pieces`, d'`importer` et de `relecture-des-contrats`) ; l'import range les mots d'une pièce dans la compagnie sous l'empreinte de la pièce (`historique/lu-sur-image/`), la pièce restant telle quelle ; ce qu'on sait des mots d'une pièce : pas encore lue, ses mots, ou une feuille qui ne se relit pas, et la pièce attend d'être relue | `import::lu_sur_image::PieceLueSurImage`, `PageLueSurImage`, `MotLuSurImage`, `MotsDeLaPiece` | `import/src/lu_sur_image.rs` |
| lecture d'un dossier de pièces, la même pour `droits-des-pieces` et pour l'import : le tri, et ce que chaque fichier donne, chaque lecteur rendant sa pièce entière (un PDF à texte : ce qu'en lisent les lecteurs du certificat, de l'AEM et de l'AER, ses autres pages comme des bulletins, et ce qu'il est quand son texte ne fait reconnaître aucune pièce : un contrat, une pièce en image, ou un relevé qui ne se fait pas ; une pièce en image : ses pages, chacune ses mots et ce qu'elle dit, l'AEM, le bulletin et ce qu'il apporte, ou ce qui empêche de la lire ; un contrat de PuppetPaie ; un fichier que la lecture ne lit pas) ; pour qui elle lit : l'import ne fait lire ni les contrats ni l'image d'un PDF à texte où rien ne se reconnaît | `importation::lecture::PourQui`, `LectureDuDossier`, `LectureDUnFichier`, `PdfLu`, `PdfOuvert`, `SansSonTexte`, `ImageLue`, `PageSurSonImage`, `CeQueDitLaPage` | `routes/src/importation/lecture.rs` |
| sorte d'image qu'est un fichier posé hors d'un PDF (JPEG ou PNG, reconnue à ses premiers octets) : son extension et son type quand la fenêtre la sert au lecteur | `importation::lecture::ImageDUnePage` | `routes/src/importation/lecture.rs` |
| fichier du lecteur des pièces en image que la fenêtre sert sous `/lecture/` (son nom dans `atelier/site/droits/`, son type, son empreinte SHA-256) ; pris une fois sur le dépôt de la version et gardé dans l'installation sous son empreinte | `importation::lecteur::FichierDuLecteur` | `routes/src/importation/lecteur.rs` |
| ce que fait le geste « Lire les pièces scannées » de l'import avant d'appeler sa route : le lecteur à charger, la phrase s'il ne se charge pas, celle de l'avancement, et chaque pièce à lire avec l'adresse où la fenêtre la sert | `import::LectureDesImages`, `PieceALire` | `routes/src/import.rs` |
| ce que donne une page lue sur une image dans `droits-des-pieces` : prise (la personne, ses valeurs, le contrat qu'elle atteste tel qu'il se lit, son employeur), inconnue, annexe d'un bulletin, une page dont le texte ne se place pas sur son image, ou ce qui l'empêche de compter ; la page prise elle-même | `LectureDUneImage` ; `PageDUneImage` | `routes/src/accueil/droits_des_pieces.rs` |
| mot reconnu sur l'image d'une page, que le lecteur des bulletins lit comme un mot d'un PDF (son texte, sa boîte en pixels ; `lire_sur_image`) | `import::bulletin_lu::MotSurImage` | `import/src/bulletin_lu.rs` |
| ce qu'est la page que lit le lecteur des bulletins : la page d'un PDF, ou une image dont on a reconnu les mots (où la somme versée peut ne pas se reconnaître) | `Support` | `import/src/bulletin_lu.rs` |
| ce qu'une page lue sur une image apporte aux droits (la période, le brut, les cachets, les heures, les jours), chaque valeur sûre (deux choses du bulletin ou de l'AEM la disent), à vérifier (elle se lit sans se recouper : pourquoi, et où elle se lit) ou absente (elle ne se lit pas, ou la pièce se contredit : pourquoi) | `import::bulletin_lu::ValeursDUneImage` ; `import::bulletin_lu::ValeurDUneImage` ; `import::bulletin_lu::OuElleSeLit` | `import/src/bulletin_lu.rs` |
| paie des pièces que la personne dit dans `droits-des-pieces` (lue sur une image, ou à qui manque une valeur : la paie par son nom, sa fin, ses cachets, ses heures, son brut ; une valeur dite remplace la valeur lue : la charge `corrections`) ; une paie des pièces qui se corrige, telle que le tableau la montre (ce qui s'en lit, le rang de sa correction) ; « Remplir à la main » une telle paie depuis la ligne de sa pièce (la rangée qu'il pose, ce que les pièces en disent, les cases à saisir) ; une valeur à vérifier, avec la boîte de l'image où elle se lit et la question | `CorrectionDUnePaie` ; `PaieACorriger` ; `RemplirALaMain` ; `BoutAVerifier` | `routes/src/accueil/droits_des_pieces.rs` |
| rangées déjà lues qui se corrigent dans un tableau rendu (la case où leurs corrections se saisissent, le bouton qui en ouvre une, remplie de ce qui est lu, celui qui la referme) ; une telle rangée (son rang dans la case quand elle y est, la rangée qu'ouvrir y pose, les parties qu'elle saisit, ouverte : celles qui restent sous leur colonne, puis celles qui se saisissent en grille ; l'unité qui suit chaque partie qui en a une) : les paies lues sur une image dans le tableau des paies de `droits-des-pieces` | `socle::ecran::CorrectionDuTableau` ; `socle::ecran::RangeeACorriger` | `socle/src/ecran.rs` |
| pièce déposée sur l'écran des droits d'un intermittent, en une ligne (le fichier posé dans `mes-pieces/`, sa marque : lue, à faire, non prise, sa phrase, « Remplir à la main ») ; la liste des pièces, et ce qu'elle dit repliée ; ce que la route lit de chaque pièce, sous « Avancé » ; ce qu'est une pièce, tel que le tri et la lecture l'ont reconnu ; ce qu'il y a à faire d'une pièce dont une paie ne compte pas ; ce que dit chaque fichier se range sous lui (`DitDesPieces`, `CeQuiSeDitDUnFichier`) | `PieceDite` ; `MarqueDUnePiece` ; `PiecesDites` ; `ListeRepliee` ; `LuDesPieces` ; `LuDUnePiece` ; `NatureDUnePiece` ; `AFaireDUnePiece` | `routes/src/accueil/droits_des_pieces.rs` |
| les pièces d'une personne prises au guichet de l'écran des droits : la plus propre d'abord, puis celle qui dit le plus ; une pièce dont l'engagement est déjà là est écartée et dit ce qui l'atteste ; le reste d'un certificat qui déborde compte encore ; un contrat déposé passe après les autres pièces | `Guichet` | `routes/src/accueil/droits_des_pieces.rs` |
| la relecture des contrats déposés dans `mes-contrats/` (route `relecture-des-contrats`, ticket #844) : ce que la personne dit d'un contrat qui ne se lit pas entier (sa convention, son métier, ses dates) et le prix d'une sorte de travail qu'il n'imprime pas (la charge) ; leur valeur à l'ouverture d'une question ; un contrat à relire (ce qui s'en lit et ce qui en est dit) et un métier relu sous « Avancé » (une aide par ce dont elle dépend) ; ce qui empêche de compter les représentations du mois d'un contrat (plusieurs mois, ou un employeur qui ne se lit pas quand d'autres contrats tombent dans son mois) ; la réponse entière, son en-tête (et les fichiers dont la charge parle sans qu'ils soient déposés), le dépôt, la liste des contrats, un contrat relu et sa marque (sous, au minimum, à faire, sans minimum, hors convention, non lu), ce qu'il demande (ce qui lui manque, ou pourquoi il ne se relit pas), ce qui lui manque pour se comparer et qui rend sa phrase (ce qui ne s'y lit pas, un métier hors de sa convention ou de sa grille, des dates à l'envers, un prix, le travail) et une chose qui ne s'y lit pas (la convention, le métier, le début, la fin), une ligne de travail par sa marque (sous ou au minimum : un `MinimumDit` ; sans minimum : sa phrase, qui dit pourquoi), l'« Avancé », un métier et ce que sa convention lui fixe (l'aide de la route `convention-du-metier`, `ConventionDuMetier`) | `ContratDit` ; `PrixDit` ; `ContratNomme` ; `PrixNomme` ; `ContratALire` ; `MetierARelire` ; `RepresentationsNonComptees` ; `RelectureDite` ; `ReponseDesContrats` ; `DepotDesContrats` ; `ContratsDits` ; `ContratRelu` ; `MarqueDuContrat` ; `DemandeDuContrat` ; `ManqueAuContrat` ; `ChoseALire` ; `LigneRelue` ; `AvanceDesContrats` ; `MetierRelu` | `routes/src/accueil/relecture_des_contrats.rs` |
| la simulation d'une paie d'un intermittent, sans compagnie (route `simuler-une-paie`, ticket #903, la page `atelier/site/simulateur/`) : sa charge (la rubrique, la quantité, le montant, et « Plus de précisions ») et la liste longue qu'elle ouvre (les métiers d'une convention) ; la réponse entière ; un montant tel qu'il se compte et se lit ; les chiffres (le net avant impôt, le brut, le coût, l'impôt et le net après impôt quand le taux est dit) ; les deux barres (le net, les cotisations salariales et patronales) ; le détail par famille de cotisations du barème et la ligne « En tout » ; le bulletin en clair, quand la charge le demande ; ce que la paie compte pour les droits d'un intermittent ; ce que la charge dit, tel que le calcul le prend, et les phrases sous chaque case ; ce que le calcul rend (la paie, son refus, ou ce qui manque pour le faire) | `ChargeSimulerUnePaie` ; `ListeOuverte` ; `PaieSimulee` ; `MontantDit` ; `ChiffresDeLaPaie` ; `BarresDeLaPaie` ; `DetailDeLaPaie` ; `PartDUneFamille` ; `EnTout` ; `DroitsDeLaPaie` ; `SaisieSimulee` ; `PhrasesSousLesCases` ; `IssueDeLaSimulation` ; `PaieMontree` | `routes/src/accueil/simulation.rs` |
| bloc de l'écran des droits d'un intermittent, dans l'ordre que la route `droits-des-pieces` lui donne (une case de sa charge, la réponse, l'allocation visée, l'année de chômage, le tableau des paies et ses lignes prévues, le dépôt des pièces, les pièces déposées, ce que dit chaque pièce, le détail du calcul, « Avancé » qui en range plusieurs ; pas un rang d'un `EcranRendu`, qui n'a ni tableau ni dépôt) ; « Avancé » lui-même (son libellé, ce qu'il range, ses blocs) | `BlocDesDroits` ; `AvanceDit` | `routes/src/accueil/droits_des_pieces.rs` |
| quand, sur une carte fermée (celle d'un engagement validé, celle d'une paie importée : ses jours du mois en clair et au plus court, un seul compositeur ; une période quand ils ne sont pas lus ; s'ils sont épars ; au survol, ce qu'ils sont ; le mois abrégé) | `socle::ecran::QuandDeLaCarte` | `socle/src/ecran.rs` |
| carte fermée d'une paie importée (quand, et au survol ses dates ; si ses jours sont épars ; le mois abrégé ; qui, le mot « importé », ce qu'il est ; ses pastilles ; le montant qu'elle dit et ce qu'il est) | `ResumeDeLaCarte` | `import/src/mois.rs` |
| pastille d'un acte d'une carte importée (son titre : DPAE, Contrat, Documents ; son état, `EtatDeCarte` : sa couleur, son mot court, sa phrase au survol ; pas une `socle::ecran::Pastille`, qui n'a que sa couleur et ses mots) | `PastilleDeLaCarte` | `import/src/mois.rs` |
| case d'une carte importée, en lecture (son libellé, sa valeur dite et la pièce d'où elle vient ; vide, ce qu'elle montre à sa place, si l'import ne l'a pas lue, et pourquoi) | `CaseLue` | `import/src/mois.rs` |
| spectacle d'une carte importée, par la seule règle du spectacle d'une paie importée : le titre de sa fiche, ou ce qui manque pour la retrouver, que la carte dit sous sa case | `SpectacleDeLaCarte` | `import/src/mois.rs` |
| boîte qui saisit un imprévu, telle qu'une lecture la rend pour les faits déjà dits (`arret-obligations` pour un arrêt, `suspension-saisie` pour une absence : son titre, ses cases ouvertes, chacune sous la clé d'un champ du geste qui l'enregistre, ce qu'elle dit sous ses cases, et ce geste, sa charge déjà remplie ; la page la redemande à chaque case changée et la redessine) | `SaisieDUnImprevu` | `routes/src/imprevus.rs` |
| contrat qu'un imprévu en saisie suspend, tel que sa boîte le traite (rien à demander : un seul contrat couvre le jour, ou le jour n'est pas dit ; le sien, celui de la carte d'où l'on vient ; à choisir parmi plusieurs ; aucun, et la phrase qui le dit) | `ContratDeLaSaisie` | `routes/src/imprevus.rs` |
| où renvoie un bouton d'une fiche rendue (sous une case : le sous-onglet des métiers, ou la case d'une autre fiche, l'option de la déduction forfaitaire de l'employeur ; en tête d'un salarié : son dossier dans Exports) | `routes::fiches::RenvoiDeLaFiche` | `routes/src/fiches/rendue.rs` |
| ce que les cases d'un geste de l'en-tête d'une fiche montrent d'abord (le courriel que la fiche dit déjà, pour la demande de fiche ; l'année finie la plus récente, pour l'effectif d'une année) | `routes::fiches::ValeursDeLaDemande` | `routes/src/fiches/rendue.rs` |
| charge d'une route qui ne prend rien, ou d'un geste dont les cases font toute la charge (`{}`) | `routes::SansCharge` | `routes/src/lib.rs` |
| ce que le moteur sait de plus sur les cases d'une fiche qu'on saisit (celles de l'entreprise, celles d'un salarié) | `routes::fiches::Completer` | `routes/src/fiches/rendue.rs` |
| listes que la fiche d'un salarié offre, lues une fois par réponse (les pays de naissance et de nationalité, les métiers, ce que l'entreprise dit de la déduction forfaitaire) | `routes::fiches::ListesDuSalarie` | `routes/src/fiches/rendue.rs` |
| complémentaire santé d'un salarié au mois telle que sa fiche la fait dire (hors fiche, ce qui manque pour la payer, ou les niveaux où l'on choisit) | `routes::fiches::SanteDuSalarie` | `routes/src/fiches/rendue.rs` |
| niveau de garantie de la complémentaire santé que le barème du jour offre (son code et son libellé) | `routes::ouverture::NiveauDeSante` | `routes/src/ouverture.rs` |
| choix d'une liste qu'une route rend (son code et son libellé ; s'il est le défaut, ce qu'il dit de lui-même une fois choisi, son groupe, le document qui le montre ; ce qu'il ouvre, `ouvre` : les parties d'une valeur faite de parties, le type d'un préavis ouvrant ses dates, ou les cases de son geste qui ne valent que pour lui, la nature d'un contrat repris ouvrant ce qu'elle demande ; une partie ou une case qu'aucun choix n'ouvre est toujours là, une autre seulement quand l'un de ceux qui l'ouvrent est choisi) | `routes::ouverture::Choix` | `routes/src/ouverture.rs` |
| liste longue (une liste qu'un écran ne porte pas : son nom seul, les métiers au masculin ou au féminin, les rubriques d'une ligne au jour de la carte avec celles qui sont citées pour le salarié, les « Pour » de l'onglet Rubriques ; ses choix, la route `liste` les rend quand on l'ouvre) | `routes::liste::ListeLongue` | `routes/src/liste.rs` |
| case dont les choix sont une liste longue (le nom de la liste, et ce qui y est choisi, code et libellé) | `routes::liste::CaseALaListe` | `routes/src/liste.rs` |
| mots communs de la page (les mots que toute page dit sans qu'une route les rende : « Annuler », « Compris », « Avancé », « Historique des valeurs »… ; la fenêtre les pose avec sa cale, `window.MOTS`, et une page du site les demande à la route `mots-de-la-page`) | `routes::catalogue::MotsDeLaPage` (leur liste : `routes::ouverture::mots_de_la_page`) | `routes/src/catalogue.rs`, `routes/src/ouverture.rs` |
| route au plan (ce que la page sait d'une route sans sa fiche : son nom, son acte, sa place, si elle est hors du chemin simple, et la sorte de son écran ; la fiche entière, la route `routes` la rend quand un geste l'appelle) | `routes::catalogue::RouteAuPlan` | `routes/src/catalogue.rs` |
| bandeau de la page (ce que la page montre de la configuration en s'ouvrant : ses erreurs, ce qui manque pour payer, les compteurs) | `routes::ouverture::BandeauDeLaPage` | `routes/src/ouverture.rs` |
| ce que la configuration dit d'elle-même (le nom de la compagnie, le compte de ses fiches, leurs erreurs, ce qui manque pour payer, les compteurs), d'où se tirent la phrase et le bandeau de `etat` et de `configuration` | `routes::ouverture::ConfigurationDeLaPage` | `routes/src/ouverture.rs` |
| case de texte libre qui se propose pendant qu'on tape (sa clé, celle de la case ; la route `propositions` dit sous elle ce que la compagnie a déjà écrit qui ressemble à ce qu'on tape : le lieu de la carte, d'une ligne ou d'un jour) | `routes::propositions::TexteAPropositions` | `routes/src/propositions.rs` |
| document qu'une route nomme pour qu'on le regarde (un aperçu, un exemple, une image posée : nommé par la route qui le rend et sa charge, par l'adresse où la fenêtre le sert à la page, et par son libellé ; le bulletin d'exemple de chaque modèle du bulletin, à côté de son choix ; la signature, le tampon et le logo de l'écran Signature & tampon) | `routes::ouverture::DocumentMontre` | `routes/src/ouverture.rs` |
| la façon dont les cases d'un écran rendu se montrent, une seule à la fois : en grille, comme une fiche ; en tableau (`ListeEnTableau`) ; en coches pareilles rangées par bloc, repliées, que filtre une case dont la route dit le mot | `routes::ecran::DispositionDesCases` | `routes/src/ecran.rs` |
| cases d'un écran rendu qui sont une liste de choses pareilles, montrées en tableau (le nom de la première colonne, ses colonnes ; Configuration › Plan comptable) ; une colonne de ce tableau (la partie qu’elle montre, son nom, qui est celui de la partie) ; pas un `TableauRendu` : chaque rangée y est une case qui se saisit et se lit comme sur une fiche, pas des cellules déjà dites ni les rangées d’une seule case (`SaisieDuTableau`) | `routes::ecran::ListeEnTableau` ; `routes::ecran::ColonneDeLaListe` | `routes/src/ecran.rs` |
| ce qui se lit replié sous un écran rendu (« Ce qu’on met dans le dossier d’import ») : son titre, ses lignes ; une ligne, son titre et ses phrases | `routes::ecran::Depliant` ; `routes::ecran::LigneDuDepliant` | `routes/src/ecran.rs` |
| lecture qui rend une pièce d'un écran : sa route et sa charge, que la page appelle sans nommer la route (les pièces du mois, les imprévus d'un salarié sous sa fiche) | `routes::ecran::LectureDUnePiece` | `routes/src/ecran.rs` |
| pièce de l'écran d'un mois (ses cartes, les contrats à reprendre, l'aperçu, les imprévus, ce qui est dû, l'état de chaque engagement et celui du mois) et la lecture qui la rend, que rend la route `mois` | `routes::etat_garde::SorteDePieceDuMois` ; `routes::etat_garde::PieceDuMois` | `routes/src/etat_garde.rs` |
| routes que les cartes d'un mois appellent, que rend `saisie` : écrire leurs changements, lire la paie entière d'une carte validée et sa ligne entière, lire la trousse des cartes, viser un montant, lire les contrats d'un mois passé, les cases d'une nature, ce que la convention dit d'un métier | `routes::mois::RoutesDesCartes` | `routes/src/mois.rs` |
| trousse des cartes d'un mois (`trousse-des-cartes`), lue à la première carte qui s'ouvre ou au « + » : ce qui dessine une carte ouverte, et la carte neuve | `routes::mois::TrousseDesCartes` | `routes/src/mois.rs` |
| ce qui dessine une carte ouverte, le même chaque mois : les listes fixes de ses cases, les clés et les colonnes des lignes, les natures, les parties, l'aide de chaque case | `routes::ouverture::CasesDesCartes` | `routes/src/ouverture.rs` |
| bouton « Un problème, une idée ? » tel que l'ouverture le rend : son titre et les réponses non lues ; sa boîte se lit quand il se clique | `routes::filet::BoutonDuFilet` | `routes/src/filet.rs` |
| portes de la page : les routes qu'elle appelle d'elle-même, que rend `plan-des-routes`, la seule route qu'elle nomme | `routes::catalogue::PortesDeLaPage` | `routes/src/catalogue.rs` |
| groupe des portes hors du chemin simple de la Configuration (son nom, « Réglages de la paie », et les routes `RenduAvance` dont il porte la porte, dans l'ordre du catalogue), que rend `plan-des-routes` et que la page dessine en liste repliée | `routes::catalogue::GroupeDesPortes` | `routes/src/catalogue.rs` |
| ce que la page fait d'une action (aller à la case, au mois, la boîte des DPAE, le bilan, la clôture, appeler sa route), dit par la route qui la rend | `routes::etapes::CeQueFaitLAction` | `routes/src/etapes.rs` |
| charge qui lit les imprévus d'un salarié, telle que sa fiche la rend | `routes::imprevus::ImprevusDUnSalarie` | `routes/src/imprevus.rs` |
| ce qui s’insère dans le texte qu’on écrit sur un écran rendu (« Insérer une donnée » d’un modèle de contrat) : son libellé, sa liste longue, chaque choix le texte qu’il insère | `routes::ecran::AInserer` | `routes/src/ecran.rs` |
| rang d'un écran qu'une route rend (son titre, ce qu'il dit, sa pastille et son état, le document qui s'y regarde, le dossier qu'il dit, ses gestes, la lecture qui se pose dessous quand il se déplie, et ce qu'il ouvre à côté d'un clic sur lui) | `routes::ecran::RangDeLEcran` | `routes/src/ecran.rs` |
| liste longue d'un écran (le journal, les mois de l'Historique, les messages à l'éditeur) : ses plus récents, `MONTRES_D_ABORD`, puis le rang « Voir les autres » qui se déplie sur le reste, lu quand on l'ouvre (`EcranRendu::suite`, ou un rang du bloc des mois) | `routes::ecran::RangDeLEcran::les_autres` | `routes/src/ecran.rs` |
| la charge de l'écran de l'Historique : rien, l'écran entier ; `mois_anciens`, les mois d'après ceux qu'il montre d'abord | `routes::historique::ChargeDeLEcran` | `routes/src/historique.rs` |
| tuile d'un écran qu'une route rend (le bloc qui les range), celle d'une compagnie à l'accueil (son bloc, son nom, ce qu'elle dit, sa tête : la couleur, l'initiale et le logo d'une compagnie, ou le « + » ; ce que fait un clic sur elle : un geste, ou ce qu'il ouvre à côté ; ses gestes) ; la lecture dont l'écran se pose sous un écran rendu | `routes::ecran::TuileDeLEcran` ; `TeteDeLaTuile` ; `ClicDeLaTuile` ; `LectureDessous` | `routes/src/ecran.rs` |
| d'où vient une compagnie qu'on ajoute (neuve, d'un logiciel précédent, de son Drive), la liste de l'écran du « + » de l'accueil, et la charge qui la porte ; l'écran du « + » (`compagnie-a-ajouter`) et ce que ses gestes peuvent offrir ; la compagnie qui s'ouvre après un geste de l'accueil (ajoutée, ou reprise de son Drive), que la fenêtre ouvre | `Provenance` ; `ProvenanceChoisie` ; `AAjouter` ; `ChoixDeLaProvenance` ; `CompagnieQuiSOuvre` | `routes/src/accueil/ajout.rs` |
| une compagnie de l'accueil, telle que sa tuile la montre ; la charge d'un geste de l'accueil (une compagnie, une provenance, une venue, rien) ; ce que les cases des gestes de l'accueil montrent d'abord (la couleur d'une compagnie, les compagnies de la démo à garder) et ce qu'elles offrent ; la réponse d'un téléchargement de fictive, qui attend tant qu'il n'a pas fini et l'ouvre ensuite | `Tuile` ; `ChargeDeLAccueil` ; `ValeursDeLAccueil` ; `ChoixDeLAccueil` ; `Telechargee` | `routes/src/accueil.rs` |
| ce qu'un écran ouvre à côté de lui sans rien écrire (une fiche, une fiche neuve) : ce qui le dit, la lecture qui le rend (sa route et sa charge) ; la page de sa place le pose (`quandOuvre`) ; ce qu'un rang ouvre d'un clic sur lui, et ce qu'il ouvre aussi (les anciens numéros d'un spectacle) | `routes::ecran::AOuvrir` ; `CeQueLeRangOuvre` ; `OuvrirAussi` | `routes/src/ecran.rs` |
| une valeur d'une fiche telle que la recherche la fouille : où on l'a trouvée, sa case, ce qu'elle dit, si elle est d'une autre date | `Trouvable` | `routes/src/ouverture/liste_des_fiches.rs` |
| la liste des salariés ou des spectacles, telle que sa route la rend (`liste-salaries`, `liste-spectacles`) : ce qu'on y cherche, les archivées, les fiches attendues ; ce qui est propre à chaque sorte ; la charge qu'elle donne à ses gestes ; ce qu'une ligne lit de sa fiche, la même en tête de la fiche | `ListeDesFiches` ; `SorteListee` ; `ChargeDeLaListe` ; `ListeDemandee` ; `ValeursDeLaListe` ; `LueDansLaListe` ; `LigneDeLaFiche` | `routes/src/ouverture/liste_des_fiches.rs`, `routes/src/ouverture.rs` |
| dossier qu'un rang dit, et le bouton qui l'ouvre dans l'explorateur du poste (la ligne qui le dit, son chemin, le libellé du bouton ; la page l'ouvre par le geste de la fenêtre `ouvrir` : où est le logiciel, à l'accueil, où ce geste n'ouvre que le dossier de l'installation) | `routes::ecran::DossierDuRang` | `routes/src/ecran.rs` |
| question qui confirme un dossier choisi dans le sélecteur du système (une phrase dont le trou `{}`, une fois, reçoit le chemin choisi, que la page ne fait que remplir : « Déplacer PuppetPaie dans {} ? » ; sans sélecteur, le dossier se tape dans sa case) | `routes::imprevus::QuestionDuDossier` | `routes/src/imprevus.rs` |
| ce qu'un arrêt pour accident du travail ou de trajet dit à son récapitulatif, à recopier dans la déclaration d'accident (`accident-recapitulatif` : le motif, le jour de l'accident, quand la compagnie l'a connu, le dernier jour travaillé, l'arrêt prescrit, le délai de la déclaration et sa date butoir, la déclaration notée faite) | `documents::recapitulatif_accident::AccidentDit` | `documents/src/recapitulatif_accident.rs` |
| ce qui est parti d'un imprévu, lu une fois pour son résumé (`routes::obligations::ce_qui_est_parti`) : les mois des DSN qui l'ont reporté, combien de fois chaque signalement est parti, et d'un arrêt ses signalements et l'état du sien (`SignalementsDUnArret`) ; ou le refus qui empêche de le lire, entier, que l'imprévu dit une fois, sans fermer la lecture des autres : ce qui en dépend (ses signalements dus, les gestes qui le lisent) ne se dit pas | `CeQuiEnEstParti` | `routes/src/imprevus.rs` |
| obligation due d'un arrêt, dans ce qui est dû du mois (`imprevus`, `dus` : pour qui, son rang parmi ce qui est dû, qui se range en texte avec celui des fins de contrat dues de `fins-de-contrat`, `Obligation::rang`, l'obligation, ses gestes) | `RangDu` | `routes/src/imprevus.rs` |
| avertissement d'un retrait d'engagement dont un envoi est parti (`retirer-engagement` : ce qui est parti, et la boîte qui le montre : son titre, garder l'engagement, ou le rendre non actif) | `Avertissement` | `routes/src/engagement.rs` |
| ce qu'un imprévu qu'on vient d'enregistrer appelle encore (`arret-enregistrer`, `suspension-enregistrer` : le titre de la page qui le dit, ce qu'elle dit au-dessus des jours payés, le mot qui la laisse pour plus tard et celui qui enregistre, quand il a le geste de ses indemnités ou des jours payés pendant lui ; rien sinon) | `GesteDeRoute<Designe>` | `routes/src/imprevus.rs` |
| partie d'une case de fiche faite de cases, ou de chaque rangée d'une liste (son chemin, son libellé, sa forme, son aide, ses choix, si elle est ouverte) | `routes::fiches::PartieDeLaFiche` | `routes/src/fiches/rendue.rs` |
| largeur d'une case de fiche à l'écran (toute la ligne, ou la moitié) | `declarations::champs::Largeur` | `declarations/src/champs.rs` |
| case qui ne s'ouvre que si une autre est trop longue (le complément d'adresse, au-delà de ce que la DSN admet) | `declarations::champs::PlusLong` | `declarations/src/champs.rs` |
| case à cocher fermée pour l'instant, et pourquoi (`fermee` de `champs-base.json` : dans une compagnie réelle, grisée, elle ne se coche pas et le dit au survol, et l'écriture qui la cocherait se refuse avec la même phrase ; une compagnie fictive la garde ouverte) | `declarations::champs::CaseFermee` | `declarations/src/champs.rs` |
| en-tête d'une fiche rendue (son titre, ce qui le suit, si « Annuler » ramène à la liste, le bouton vers le dossier d'un salarié, et l'écran rendu de l'en-tête : ses encarts, ses gestes, ce qui se lit dessous, le coût de l'année et de la précédente, les droits d'un salarié ; le dossier des imprévus d'un salarié ; et les gestes de l'« Avancé » de la fiche, rangés avec ses cases avancées : demander un taux, l'effectif d'une année, supprimer la compagnie) ; cet écran et la charge de ses gestes (supprimer un salarié ou la compagnie, demander un taux, une fiche, l'effectif d'une année, lire un coût, des droits) | `routes::fiches::EnteteDeLaFiche` ; `EcranDeLEntete` ; `ChargeDeLEntete` | `routes/src/fiches/rendue.rs` |
| coût d'une fiche sur une année, tel que l'en-tête de la fiche le lit (route `couts` avec un spectacle ou un salarié) : un encart, ou rien | `CoutDUneFiche` | `routes/src/fiches.rs` |
| droits d'un salarié tels que sa fiche les lit dessous (route `conseils-salarie`) : les conseils, un encart chacun | `ConseilsDuSalarie` | `routes/src/gestes/conseils.rs` |
| ce que la suppression de la compagnie dit et demande, tel que l'en-tête de la fiche Employeur le met dans son geste (ce qui sera effacé, la conservation, la sauvegarde, le mot de passe, un Drive lié) | `CeQuOnSupprime` | `routes/src/accueil/suppression.rs` |
| pré-remplissage d'une carte (ce que le moteur prend pour une case vide ; il ne s'écrit pas, sauf la fin d'un contrat aux cachets qui se rompt, que le moteur écrit avec le motif) | `routes::mois::Prerempli` | `routes/src/mois.rs` |
| ce qu'une ligne neuve d'une rubrique prend (le taux d'un cachet), sous le code de sa rubrique | `routes::mois::LignePreremplie`, `routes::mois::LignesPreremplies` | `routes/src/mois.rs` |
| rubriques que la compagnie emploie dans ses paies, et combien de lignes portent chacune (sous la barre de la liste d'une ligne, elles viennent d'abord) : un classement figé, `config/rubriques-employees.json`, compté quand une DSN part en réel, à la fin d'un import et après une mise à jour (`RubriquesDesPaies::classer`), lu tel quel par chaque geste | `engagement::proposees::RubriquesDesPaies` | `engagement/src/proposees.rs` |
| fin du contrat telle que la route la rend (aucune, la rupture lue, ou une rupture qui ne se lit pas) | `routes::mois::FinDuContrat` | `routes/src/mois.rs` |
| ce que le moteur sait d'un engagement pour rendre sa carte (contrat appelé, rupture, modalité du temps de travail d'un contrat payé au mois, `droit::natures::ModaliteDuTempsDeTravail`, pré-remplissage et ce qui ne se pré-remplit pas) | `routes::mois::CeQueLeMoteurSait` | `routes/src/mois.rs` |
| ce que le contrat écrit d'un engagement appelle sur sa carte (contrat signé ici, modèles au choix, numéro à dire) | `routes::mois::ContratAppelle` | `routes/src/mois.rs` |
| partie d'une valeur faite de parties (le type et les dates d'un préavis) | `routes::catalogue::Partie` | `routes/src/catalogue.rs` |
| clé gardée d'une carte ou d'une ligne (écrite et relue telle quelle, sans case : le taux du cachet d'une carte, le cadre qu'une carte disait de son métier, le lieu d'une ligne de frais) | aucun type : la marque `#[garde]` de `saisie::carte!`, et `ligne::FormeSaisie::gardees` | `engagement/src/saisie.rs`, `engagement/src/ligne.rs` |
| clé portée d'une carte (posée par la vue d'un engagement écrit pour le moteur, portée par son brouillon, ni case, ni écrite, ni lue, ni rendue : la ligne du métier créé que la carte choisit, `Carte::metier_cree`, qui s'écrit dans `Saisie::metiers_crees` ; la place de l'engagement écrit qu'elle montre, `Carte::place`, qui ne s'écrit jamais ; les rappels de salaire saisis sur un mois d'après qui corrigent le sien, `Carte::rappels_recus`) | aucun type : la marque `#[portee]` de `saisie::carte!`, qui la fait sauter par `serde` | `engagement/src/saisie.rs` |
| saisie d'un engagement telle qu'une installation l'a écrite (une case qu'aucune nature de l'engagement n'a plus, le lieu d'un CDDU écrit avant, s'y lit et ne dit rien : `carte::sans_les_cases_retirees`) | `SaisieEcrite` (la forme écrite de `stock::Saisie`) | `engagement/src/stock.rs` |
| avis de la paie (sa phrase, s'il se montre en gris (`info`) : il renseigne sans rien demander, ou il vient de la convention (sous un minimum conventionnel, sous le plus bas cachet de la convention), et en orange ce qui vient de la loi (le SMIC), et les textes qu'il renvoie à lire, à part de la phrase, leur libellé et leur adresse résolus quand il se fabrique (`droit::source::TexteALire`) ; sa forme écrite, `AvisEcrit`, `liens`, qui lit aussi l'ancienne, l'adresse de sa seule convention (`convention`), ou collée au bout de la phrase telle qu'elle s'écrivait ; sa forme rendue, `AvisVu`, sa phrase et ses textes à lire tels qu'il les garde : elle ne relit rien et ne refuse pas) | `engagement::Avis` | `engagement/src/lib.rs` |
| avenant d'un engagement (les termes qui changent à partir d'un jour, et ceux qui se retirent ; sa forme écrite, `AvenantEcrit`, dont chaque retiré, `Retire`, est un champ de la carte ou la clé gardée `cadre`) | `engagement::stock::Avenant` | `engagement/src/stock.rs` |
| dernier jour engagé d'un spectacle (la fin la plus tardive des engagements actifs qui le nomment, importés compris, ou un contrat payé au mois sans fin qui le tient en cours, ou indécis quand un engagement qui le nomme ne dit pas sa fin lisible ; seul le rangement des spectacles endormis le lit, `derniers_jours_engages`) | `engagement::stock::DernierJourEngage` | `engagement/src/stock.rs` |
| stock des engagements d'une compagnie (ses fichiers d'engagements tels qu'ils sont lus, les engagements qu'on en tire, chacun au mois de ses dates, et le catalogue des rubriques avec lequel ils se lisent ; une valeur tirée de ses fichiers et du catalogue, qui ne lit rien ; le seul chemin vers elle est `Stock::du_dossier`, qui reçoit le dossier de la compagnie et son catalogue tel que le mur l'a lu (`LuDeLaCompagnie::catalogues`, ou `mur::catalogues` sans contexte), et la refait quand ses fichiers changent ou que le catalogue ne dit plus les mêmes rubriques (`Catalogues::dit_les_memes`) ; un catalogue illisible ne refuse que la vue d'un engagement ; tout ce qu'on lit des engagements se lit sur elle : `objets`, `du_mois`, `vue_du_mois`, `mois_saisis`, `du_contrat`, `mois_valides`) | `engagement::stock::Stock` | `engagement/src/stock.rs` |
| ouverture d'une case (toujours, ou si un fait) | `engagement::carte::Ouverture` | `engagement/src/carte.rs` |
| geste sur les lignes d'une carte, que le moteur fait sur elles telles qu'elles sont (ajouter, retirer, changer la rubrique, retirer un jour, déplacer, poser une ligne copiée), et l'absence de geste d'un changement posé | `engagement::carte::GesteDeLigne`, `engagement::carte::AucunGeste` | `engagement/src/carte.rs` |
| ce qu'une ligne neuve d'une rubrique prend sur une carte (le taux du cachet, le pourcentage du métier), que la route donne au moteur | `engagement::carte::LignesNeuves` | `engagement/src/carte.rs` |
| place d'une case ouverte (de base, « Avancé », « Imprévu… », rendue, en tête du « Détail » de sa ligne, visible, ou à son pied, repliée ou visible, sur sa ligne dans les colonnes qu'elle laisse vides) | `PlaceDeLaCase` | `engagement/src/carte.rs` |
| case ouverte pour un engagement (sa clé, un `saisie::Champ` ; sa place) | `CaseOuverte` | `engagement/src/carte.rs` |
| modèle du bulletin | `ModeleBulletin` | `droit/src/fiche.rs` |
| véhicule personnel, sur la fiche d'un salarié (voiture, moto, cyclomoteur) | `VehiculePersonnel` | `droit/src/fiche.rs` |
| puissance administrative d'un véhicule, par les tranches du barème kilométrique | `PuissanceAdministrative` | `droit/src/fiche.rs` |
| catégorie d'un document | `documents::CategorieDeDocument` | `documents/src/lib.rs` |
| sorte d'une pièce produite | `documents::SorteDePieceProduite` | `documents/src/lib.rs` |
| pièce d'un mois | `documents::PieceDuMois` | `documents/src/lib.rs` |
| fichier que le journal nomme | `documents::FichierDuJournal` | `documents/src/lib.rs` |
| rangement d'une pièce produite | `documents::Rangement` | `documents/src/lib.rs` |
| dossier hors d'un mois | `documents::DossierHorsDuMois` | `documents/src/lib.rs` |
| dossier d'un mois | `documents::DossierDuMois` | `documents/src/lib.rs` |
| sorties d'un mois (en vrac, ou dans l'archive de son exercice clos) | `documents::sorties_du_mois::SortiesDuMois` | `documents/src/sorties_du_mois.rs` |
| fichier d'un mois clos que l'archive de son exercice ne porte pas (son nom et l'exercice, sans chemin : il n'est pas là, ce n'est pas une panne ; `/fichier-ecrit` le dit en 404, toute autre faute de la porte en 500) | `documents::sorties_du_mois::PasDansLArchive` | `documents/src/sorties_du_mois.rs` |
| exercices clos de la compagnie (`config/exercices.json` : chaque année close et sa clôture, `ExerciceNote` ; les clôtures retirées, `ExerciceRouvertNote`) | `documents::sorties_du_mois::Exercices` | `documents/src/sorties_du_mois.rs` |
| dossier de travail | `documents::DossierDeTravail` | `documents/src/lib.rs` |
| rubrique de l'Historique | `RubriqueDeLHistorique` | `routes/src/historique_mois.rs` |
| mandat SEPA à acquitter, dit sous son retour dans l'Historique (nature 90 au statut KO, guide de l'API DSN v6.9, § 5.17.1) : l'organisme qui l'attend, ce qui s'en dit, l'adresse où il s'acquitte, lue dans l'annonce que le journal des vus garde (`envois::releve_retours::mandat_a_acquitter`) | `MandatDit` | `routes/src/historique_mois.rs` |
| état d'export | `EtatDExport` | `documents/src/plan_comptable.rs` |
| besoin d'export : ce que l'employeur vient chercher dans les Exports (son comptable, les salaires, les caisses, une contribution de l'année, ce qu'on garde) ; chaque état en sert un, l'écran des exports en fait ses rangs | `BesoinDExport` | `documents/src/plan_comptable.rs` |
| libellé court d'un compte ou d'un journal, sous ce qu'il nomme et sa clé (`quoi:cle`, la clé de sa case dans l'écran des libellés courts) | `CleDUnLibelle` | `routes/src/libelles_courts.rs` |
| courriels qu'un geste envoie, et qu'une compagnie fictive montre après lui : les documents du dossier d'un salarié, ou le courriel de la régularisation CASC-SVP | `CircuitDesCourriels` | `routes/src/imprevus.rs` |
| format d'export | `FormatDExport` | `documents/src/plan_comptable.rs` |
| regroupement d'un état | `RegroupementDEtat` | `documents/src/plan_comptable.rs` |
| logiciel du comptable | `LogicielComptable` | `documents/src/plan_comptable.rs` |
| période d'export | `PeriodeDExport` | `documents/src/plan_comptable.rs` |
| sens de la page A4 d'un état au PDF (paysage pour tous ; portrait, choisi par l'état des virements) | `OrientationDeLaPage` | `documents/src/tableaux_export.rs` |
| colonne d'un état (la clé d'une case ; chaque colonne a le type de ce qu'elle reçoit, `Recoit` : un texte, une grandeur à droite sans total, ou, totalisée, la seule grandeur que son total additionne — un montant, des heures, des cachets, des jours travaillés, un compte, la base d'une assiette ; ce qui ne s'additionne pas a sa sorte sans total — les jours d'un compteur de congés, un compte, un montant —, jamais un total effacé après coup) | `ColonneDEtat` ; ses sortes : `ColonneDeTexte`, `ColonneADroite`, `ColonneDeMontant`, `ColonneDHeures`, `ColonneDeCachets`, `ColonneDeJoursTravailles`, `ColonneDeJours`, `ColonneDeCompte`, `ColonneDeCompteSansTotal`, `ColonneDeMontantSansTotal`, `DuMois`, `DeLAssiette` | `documents/src/tableaux_export.rs` |
| motif d'un virement de salaire (`<compagnie> <mois> <contrats>`, des lettres sans accent, des chiffres, l'espace, le point, le tiret ; 140 caractères au plus : ce que l'état des virements montre et que le fichier pour la banque écrit tel quel, `Ustrd`) | `MotifDeVirement` | `documents/src/motif_de_virement.rs` |
| virement du fichier pour la banque (un salarié : son nom, son compte, le net viré, le jour de débit, le motif) | `VirementPourLaBanque` | `documents/src/virement_sepa.rs` |
| fichier de virements pour la banque d'un mois (la compagnie, son compte, ses virements ; un lot par jour de débit), écrit en message `pain.001.001.03` du virement SEPA (guide du CFONB V2.6, § 3.2.1) à côté de l'état des virements ; l'état montre chaque compte abrégé, ses quatre premiers et ses quatre derniers caractères (`virement_sepa::iban_abrege`) | `RemiseDeVirements` | `documents/src/virement_sepa.rs` |
| code journal | `CodeJournal` | `documents/src/ecritures_comptables.rs` |
| numéro de compte | `NumeroDeCompte` | `documents/src/ecritures_comptables.rs` |
| ce qu'une paie (ou un écart) porte au journal d'un mois, avant que ses lignes s'écrivent : ses montants par compte de charge, de tiers et de chaque salarié, et ce qui reste à répartir ; une paie qui refuse n'y entre pas, le mois s'écrit avec les autres (`ecritures_du_mois`) | `PartsDuJournal` | `documents/src/ecritures_comptables.rs` |
| avertissement d'un état, avec la case à remplir que porte le refus qu'il reprend (`droit::fiche::CaseARemplir` : la page du plan comptable où ajouter un compte) ; la route le rend une fois, en encart qui mène à sa case (`Encart::de_l_avertissement`, `Encart.remplir`) | `AvertissementSitue` | `documents/src/tableaux_export.rs` |
| cumul de lignes du livre de paie (combien de lignes, paies et écarts, ce que chaque somme compte et tait ; combien de bulletins, les paies seules ; et chacun de ses montants : le seul cumul des états, `cumuls_par` ; le livre, le récapitulatif annuel, la masse salariale, le coût par spectacle, le coût de l'année d'une fiche, la masse des contributions de branche, le taux patronal réel ; la clé et les lignes retenues se disent à la porte de chaque état) | `CumulDuLivre` | `documents/src/etats_paie.rs` |
| somme d'un montant du livre sur des lignes (ce que portent celles qui le disent, et combien le disent : une paie importée peut le taire) | `SommeDuLivre` | `documents/src/etats_paie.rs` |
| total d'un compte sur les écritures d'une période (son libellé, son débit, son crédit, son solde : le sous-total du grand livre et la ligne de la balance, un seul calcul, `totaux_par_compte`) | `TotalDuCompte` | `documents/src/etats_compta.rs` |
| poste analytique | `PosteAnalytique` | `documents/src/ecritures_comptables.rs` |
| code analytique d'un spectacle | `CodeAnalytique` | `droit/src/fiche.rs` |
| formalité d'une DPAE | `declarations::dpae::FormaliteDpae` | `declarations/src/dpae.rs` |
| code retour d'une DPAE | `declarations::dpae::CodeRetourDpae` | `declarations/src/dpae.rs` |
| état d'une personne déclarée par DPAE | `declarations::dpae::EtatDeLaDpae` | `declarations/src/dpae.rs` |
| dossier d'une DPAE | `declarations::dpae::DossierDpae` | `declarations/src/dpae.rs` |
| code retour du lot | `declarations::dpae::CodeRetourDuLot` | `declarations/src/dpae.rs` |
| type de contrat de la DPAE | `TypeContratDpae` | `droit/src/natures.rs` |
| lieu d'une obligation hors DSN | `declarations::obligations::LieuHorsDsn` | `declarations/src/obligations.rs` |
| origine du retour d'un contrat | `envois::ligne::OrigineDuRetourDeContrat` | `envois/src/ligne.rs` |
| paie calculée d'un engagement (sa forme écrite, celle du fichier `paies` et des empreintes, est `PaieEcrite`, `FormeDePaie`) | `engagement::calcul::Paie` | `engagement/src/calcul.rs` |
| paie d'un mois importé (ce que les pièces disent, rien de calculé ; sa forme écrite, celle de la zone `importe` d'un engagement, est `PaieVersee` ; une ligne de l'aperçu d'import, `PaieLue`, `PaieRelue`) | `engagement::importe::PaieImportee` | `engagement/src/importe.rs` |
| paie du mois qu'un état lit (une paie calculée validée, ou une paie importée, ou l'écart d'un mois d'avant que la DSN du mois porte ; ses sommes rendent leurs grandeurs) | `engagement::etats::PaieDuMois` | `engagement/src/etats.rs` |
| ce qu'un mois a versé et déclaré, que lit chaque état (virements, journal, masse salariale, PAS, livre, récapitulatif, coût par spectacle) : les paies telles que la DSN du mois les a déclarées, ou la paie validée si elle n'est pas partie, plus les écarts que cette DSN porte des mois d'avant, et les paies mises de côté ; une seule fonction, `etats::verses_du_mois` | `engagement::etats::VersesDuMois` | `engagement/src/etats.rs` |
| écart qu'une DSN porte d'un mois d'avant (le mois d'origine, le mois porteur, la paie déclarée avant et celle d'après, annulée pour un engagement retiré, `Paie::annulee`, son prélèvement à la source, `pas`, et ce qu'il verse, `a_verser`, tirés d'un seul calcul, `EcartDeNet`) ; quand ce qu'il verse est négatif (`indu` : `a_verser` < 0), ce que le salarié doit se dit « à récupérer sur le salarié », sans retenue ni virement ; un trop-versé sans taux d'origine ne se compte pas : la lecture le met de côté avec la phrase de la DSN, `phrase_sans_taux_d_origine` | `engagement::etats::EcartDeclare` | `engagement/src/etats.rs` |
| l'écart de net entre une paie déclarée et sa correction (le net à payer versé avant et après, rappels compris, la différence de net imposable, le mois du versement et le prélèvement de la correction, au taux initialement utilisé pour un trop-versé) : le seul calcul de ce qu'une correction verse, `a_verser`, que lisent le bulletin rectificatif (`documents::bulletin::Rectificatif`) et l'écart déclaré (`EcartDeclare`) | `engagement::etats::EcartDeNet` | `engagement/src/etats.rs` |
| mois dont les corrections se déclarent dans la DSN d'un mois suivant, et ce mois porteur, les mois dont les porteurs ne se lisent pas (avec la phrase) et les corrections qui attendent des mois que porte un mois lu (bâti par `compagnie::etat_dsn::porteurs_des_corrections` depuis le journal lu une fois, jusqu'au dernier mois lu, reçu par l'engagement ; un mois n'est porteur que si une correction l'attend, `mois_qui_portent`) | `engagement::etats::PorteursDesCorrections` | `engagement/src/etats.rs` |
| corrections d'un mois qui attendent d'être portées par la DSN d'un mois suivant : les écarts, et ceux qui ne se calculent pas (calculées une fois par geste, `corrections_qui_attendent`, relues par les états du mois porteur) | `engagement::etats::CorrectionsQuiAttendent` | `engagement/src/etats.rs` |
| engagement validé d'un mois et sa correction : due (les paies déclarées qu'elle corrige), ou rien, ou le refus qui empêche de le dire ; choisie à un seul endroit, `corrections_dues` (calculée à la lecture, pour les engagements que le lecteur garde : un établissement), que lisent la DSN qui la porte (`declarations::produire_regularisations::regularisations_pour`), la route `regularisation`, l'état de la DSN du mois (`routes::etapes`) et les corrections qui attendent | `engagement::etats::CorrectionLue` | `engagement/src/etats.rs` |
| engagement retiré d'un mois déclaré et son annulation : due, ou rien, ou le refus qui empêche de le dire ; choisie à un seul endroit, `annulations_dues`, avec les mêmes lecteurs | `engagement::etats::AnnulationLue` | `engagement/src/etats.rs` |
| état qui n'a rien sur sa période (aucun mois à lire, aucun bulletin dans ses mois) : le fait, porté à part de son refus, que la fiche récapitulative du dossier reconnaît et tait | `documents::etats_paie::RienSurLaPeriode` | `documents/src/etats_paie.rs` |
| où se déclare la correction d'un mois : dans sa propre DSN, dans celle d'un mois suivant, ou nulle part tant que ses porteurs ne se lisent pas (la phrase) | `engagement::etats::OuSeCorrige` | `engagement/src/etats.rs` |
| activité d'un mois repris (ses cachets, heures et jours de travail rémunéré, chacun vide quand les pièces le taisent ; une seule règle, `importe::activite_du_mois`, que lisent la carte du mois importé, la comparaison, la CASC-SVP et les états par `PaieDuMois::activite`) | `engagement::importe::ActiviteDuMois` | `engagement/src/importe.rs` |
| paie mise de côté (ce qui regarde les paies du mois, un état ou le coût de l'année, la rend à part, ne la compte pas et la dit sur son contrat, sans refuser le reste, `etats::verses_du_mois` ; ce qui fabrique la paie refuse avec elle. Elle porte l'établissement que son contrat dit, `etablissement`, vide pour le siège, que lit l'année d'un établissement par `droit::bareme::est_de_l_etablissement`, et le numéro du contrat qu'elle paie, `numero`, et les dates qu'elle paie, `dates`, que lit la garde du doublon, `IdentiteDePaie` ; un seul endroit les assemble avec les paies d'ici et les reprises, `etats::paies_du_mois_de`) | `engagement::etats::PaieDeCote` | `engagement/src/etats.rs` |
| l'identité d'une paie que compare « ce qui est déjà payé ici n'est pas repris » : son salarié, le numéro de contrat et la période qu'elle paie, quand ils sont dits ; d'ici, la période que l'engagement du mois paie, avenants compris (`d_une_paie`, `d_un_engagement`, `PaieDeCote::dates`) ; d'une pièce, ce qu'elle dit (`d_une_piece`, le numéro par `importe::PaieVersee::numero_dit`). Une seule règle, `payee_par` : le même salarié et des périodes qui se chevauchent ; le numéro seulement quand la pièce ne dit pas ses dates ; ni l'un ni l'autre, pas payée ici. L'import, la lecture et le bulletin qui complète une paie déclarée la lisent | `engagement::etats::IdentiteDePaie` | `engagement/src/etats.rs` |
| pourquoi une paie est mise de côté (une paie reprise dont la nature du contrat reste à dire, `NatureADire`, qui porte ses chiffres : l'état « taxe sur les salaires » les compte, la nature n'y changeant rien, `PaieDeCote::chiffres` ; une paie validée qui ne se calcule pas faute d'une case, avec la phrase du refus ; une paie dont ce qui a été déclaré ne se lit pas, `NonLue`, avec sa phrase ; un écart que porte la DSN d'un mois et qui ne se compte pas, `Ecart`, avec son mois d'origine et la phrase ; une paie reprise qu'une paie d'ici, comptée ou mise de côté, paie aussi, `PayeeDeuxFois` : ce qui est déjà payé ici n'est pas repris, `IdentiteDePaie::payee_par`, la règle que l'import suit aussi ; la paie d'ici fait foi, la reprise se dit dans les états par la phrase de l'import et ne bloque aucun montant de l'année, `PaieDeCote::comptee_ici`) | `engagement::etats::PourquoiDeCote` | `engagement/src/etats.rs` |
| paie d'un autre mois qu'un calcul lit (ce que l'employeur a versé au salarié : une paie validée, ou une paie reprise d'un ancien logiciel telle que ses pièces la disent, sans rien ranger ni calculer d'elle ; chaque calcul y lit sa grandeur, vide quand les pièces la taisent) | `engagement::etats::PaieAnterieure` | `engagement/src/etats.rs` |
| le panier d'une paie : le passé de son salarié qu'un calcul lit, rempli avant lui (`variables::panier`) pour les mois que son lecteur nomme (la paie, `variables::mois_lus` : les mois de son année avant le sien ; le compteur de congés, le mois d'avant ou les mois saisis qu'il lit ; le solde, les indemnités journalières, les cumuls de l'année, les leurs), chacun un `PasseDUnMois` ; le panier de l'année d'une paie (`variables::panier_de_l_annee`) ne porte que ce que ses mois apportent à l'année (`ApportsDUnMois`), sans relire une paie ; un mois qu'il n'a pas refuse la lecture comme un défaut du logiciel ; il porte aussi la clé de la fiche du salarié, les paies des cartes validées du mois qui précèdent la paie (`du_mois`, puis les périodes déjà calculées de son mois) et les imprévus du salarié (`ImprevusLus`) ; le calcul n'a pas d'autre porte | `engagement::variables::VariablesDUnePaie` | `engagement/src/variables.rs` |
| les imprévus d'un salarié tels qu'un calcul les reçoit (le panier d'une paie, ou qui construit sa fiche hors du calcul, `calcul::fiche_de_l_engagement`, par `VariablesDeLaCompagnie::imprevus_lus`) : lus une fois par geste (`imprevus::lus_du_salarie`) et partagés, leur refus ne se dit que quand le calcul s'en sert | `engagement::imprevus::ImprevusLus` | `engagement/src/imprevus.rs` |
| le passé d'un salarié dans un mois, tel qu'un panier le porte (`etats::passe_du_mois`, une fois par geste) : ses paies validées relues, ce qui lui a été versé (`PaieAnterieure` : ses paies validées et ses paies reprises) ; et chaque paie validée relue à son rang, d'où se prend la dernière paie d'un contrat fini (`etats::derniere_paie`) | `engagement::variables::PasseDUnMois` | `engagement/src/variables.rs` |
| la porte par où ce qu'un geste traverse lit ce que sa compagnie a écrit hors de ses fiches et de ses engagements (`variables::variables_de_la_compagnie`) : une valeur, ouverte à l'entrée d'une route, d'un document ou d'une déclaration (l'écriture des rubriques rend celle qu'elle ouvre après elle, `routes::rubriques`), et reçue de son appelant par tout ce qu'elle appelle (le calcul d'un mois, le visa, les taux, les rubriques proposées, les paies relues, les conseils, la comparaison de l'import) ; le passé d'un salarié que le geste garde (`etats::passe_du_mois`) en a été lu par la copie du geste qui l'a demandé le premier ; le catalogue des rubriques, ses copies et les métiers ne sont pas les siens : ils se lisent dans le `Contexte` (`LuDeLaCompagnie`) ; ses engagements et la saisie de ses mois non plus : ils se lisent au stock (`stock::Stock::du_dossier`) ; elle donne les imprévus d'un salarié (`imprevus_du_salarie`, ou `imprevus_lus` pour un calcul) de leur magasin, ses versements de rappels d'un mois (`versements_du_mois`), l'engagement importé qu'une carte continue (`importe_que_continue`) et les paies reprises d'un salarié (`reprises_du_salarie`) de ses pièces importées, à chaque demande ; le jour de l'horloge n'est rien de ce qu'elle a écrit : il se lit au `Contexte` (`Contexte::aujourdhui_lu`, l'âge d'un salarié ; `etats::mois_present`) ; les paies d'un mois qu'un calcul lit lui arrivent par son panier (`VariablesDUnePaie`) ; elle porte la validation sous laquelle le calcul se fait (`etats::EnValidation`, aucune à l'entrée d'un geste ; `sous` en donne une copie sous une autre) | `engagement::variables::VariablesDeLaCompagnie` | `engagement/src/variables.rs` |
| le catalogue des rubriques d'une compagnie, toutes ses époques (`Catalogues::au`, `Catalogues::rubrique`, `Catalogues::rubrique_a_saisir`) : construit une fois par geste par `mur::catalogues`, lu par le mur avec le reste du dossier (`LuDeLaCompagnie::catalogues`) ; le stock des engagements est tiré avec lui (`Stock::du_dossier`), et la vue d'un engagement le reçoit (`Objet::vue`) ; sans compagnie, par ce que `mur::catalogues` nomme (ce qui se lit depuis l'installation, l'atelier) | `droit::catalogue::Catalogues` | `droit/src/catalogue.rs` |
| ce que le geste a lu d'un mois pour un salarié, la seule lecture des paies d'un mois d'avant (`etats::lu_du_mois`), une fois par geste, sous le mois, le salarié, ce que le contexte du mois prend au calcul et l'état de la validation en cours ; une écriture du geste, sur le disque ou dans un brouillon, la défait : la saisie et les engagements valides du mois, la paie de chacun, écrite ou calculée et ses paies reprises, chacun avec son refus gardé comme une valeur ; ce que le panier en reçoit (`PasseDUnMois`, `etats::passe_du_mois`) en est tiré, chaque paie validée relue une fois | `engagement::etats::LuDUnMois` | `engagement/src/etats.rs` |
| une validation en cours, en valeur : l'engagement qu'elle valide (sa place) et les paies de ses mois qu'elle vient de calculer, du premier au dernier, que chaque mois suivant lit comme écrites (`etats::engagements_valides_du_mois`) ; un numéro neuf par état, qui sépare ce que le geste a lu d'un mois sous chacun (`etats::cle_du_mois`) ; aucune hors d'une validation (`EnValidation::aucune`) ; le calcul la reçoit de qui le demande, portée par `VariablesDeLaCompagnie` (`validation`, `sous`) | `engagement::etats::EnValidation` | `engagement/src/etats.rs` |
| un chapitre écrit d'un engagement dans le fichier de son mois (`paies/AAAA-MM.json`) : sa page (`PaieEcrite`), ou le refus de son calcul, écrit à sa place (`RefusDuChapitre`) | `engagement::paies::Chapitre` | `engagement/src/paies.rs` |
| l'affiche d'une carte en saisie (`affiches/AAAA-MM/<empreinte>.json`) : ce que son calcul a rendu, sa paie (`PaieAffichee`) ou son refus (`RefusDuChapitre`, la case à remplir comprise), et l'étiquette de ce qu'il a lu, qui dit si elle est encore vraie ; refaite par le geste qui écrit, lue telle quelle par la lecture du mois | `engagement::affiches::RenduDeLAffiche` | `engagement/src/affiches.rs` |
| ce qu'une paie validée apporte à son année, écrit avec sa page (`PaieEcrite::annee`) au moment où elle se calcule (`ApportALAnnee::de_la_paie`) : sa période, sa déduction forfaitaire, son forfait mobilités et son abonnement, ses kilomètres (`KilometresPayes`, chacun à son jour), ses heures supplémentaires et la part exonérée de ses heures en plus, ce qu'elle ajoute aux cumuls régularisés (`droit::plafond::AnneeAnterieure`, partie de rien) et, pour un contrat d'intermittent, à sa retraite ; ce que les mois suivants de l'année lisent à la place de la paie relue | `engagement::annee::ApportALAnnee`, `engagement::annee::KilometresPayes` | `engagement/src/annee.rs` |
| le fichier des apports d'un mois (`apports/AAAA-MM.json`), tiré du fichier de ses paies par la seule fonction qui l'écrit (`paies::ecrire`) : pour chaque contrat, l'apport de sa page présente ou le refus de son chapitre, et son versement de rappels ; un mois payé sans lui (une compagnie d'avant) s'écrit à la marche d'après la mise à jour (`etats::donner_leur_apport_aux_pages`) | `engagement::paies::FichierDesApports` | `engagement/src/paies.rs` |
| ce qu'un mois apporte à l'année d'un salarié, lu une fois par geste (`etats::apports_du_mois`) dans le fichier des apports, sans relire une paie : ce qui lui a été versé (`VerseeDansLAnnee` : l'apport d'une paie validée, ou une paie reprise d'un ancien logiciel), ce que ses paies qui se régularisent ajoutent aux cumuls (versements de rappels compris), et ce que ses contrats d'intermittent ajoutent à la retraite ; ce que porte le panier de l'année (`variables::panier_de_l_annee`) | `engagement::annee::ApportsDUnMois`, `engagement::annee::VerseeDansLAnnee` | `engagement/src/annee.rs` |
| le refus du calcul d'un chapitre, écrit à la place de sa page : sa phrase, sa classe, son lieu et le jour où il s'est écrit ; la lecture du mois le dit sur la carte de ce chapitre, un document de ce mois refuse en le nommant (`Chapitre::page`) | `engagement::paies::RefusDuChapitre` | `engagement/src/paies.rs` |
| les bulletins d'un mois, lus sur les pages écrites sans rien calculer (`etats::bulletins_du_mois`) : les numéros de ceux qui sont faits, rectificatifs compris, que la note d'une DSN garde (`PieceNotee::bulletins`), et les salariés dont un bulletin manque, qui se fabrique au dépôt de la DSN | `engagement::etats::BulletinsDuMois` | `engagement/src/etats.rs` |
| les chapitres qu'une revalidation touche, lus champ par champ dans ce qui change de la saisie qu'elle remplace à la sienne (`etats::chapitres_touches`) : à partir d'un mois (un terme, une borne, un imprévu), et des mois seuls (un fait) ; les autres gardent leur page | `engagement::etats::ChapitresTouches` | `engagement/src/etats.rs` |
| les engagements en saisie d'un écran qui se calculent comme leur validation les calculera, et pour leur seule carte (`etats::CommeLeurValidation::calculer`, par `charger_donnees` et `lue_sans_paie`) : pour chacun, sa place, et la validation (`EnValidation`) sous laquelle sa carte se calcule, ou le refus du calcul de ses mois d'avant, que seule sa carte rend (`pour_la_carte`) ; aucun hors d'un calcul d'écran | `engagement::etats::CommeLeurValidation` | `engagement/src/etats.rs` |
| chiffres d'une paie reprise que lisent les montants de l'année (taxe sur les salaires, PEEC, taxe d'apprentissage : le brut que ses pièces disent, sinon celui que la compagnie a dit, `PaieVersee::brut_dit` et `brut_lu`, écrit à côté des pièces, jamais dedans ; les bases 04 et 03 et l'assiette de la taxe d'apprentissage que sa DSN déclare ; le seul porteur des chiffres d'une reprise, `RepriseDeLAnnee`, `PourquoiDeCote::NatureADire` ; l'assiette de sécurité sociale, que lisent la PEEC et la taxe d'apprentissage, `assiette_securite_sociale`) | `engagement::etats::ChiffresDUneReprise` | `engagement/src/etats.rs` |
| paie reprise telle que la lisent les montants de l'année d'un établissement (le bloc 44 de décembre, le solde de la taxe d'apprentissage d'avril, la contribution supplémentaire de mars), rangée ou dont la nature reste à dire : sa nature, son motif, ses chiffres et sa déclaration à la caisse des Congés Spectacles, `caisse_conges`, sans sa paie rangée, dont ces montants ne lisent rien, `dsn::paies_de_l_annee`) | `engagement::etats::RepriseDeLAnnee` | `engagement/src/etats.rs` |
| un mois des paies de l'année d'un établissement (ses paies d'ici, ses reprises, ses paies mises de côté, `paies_de_l_annee`) | `declarations::dsn::MoisDeLAnnee` | `declarations/src/dsn.rs` |
| sort du salaire brut qu'une compagnie dit d'une paie reprise (écrit à côté des pièces, ou déjà dit ainsi : rien ne change ; une pièce qui dit le brut fait foi, un autre montant se refuse, `importe::dire_le_brut`, la route `importation-brut`) | `engagement::importe::SortDuBrut` | `engagement/src/importe.rs` |
| graine d'une paie versée (ce qui la reconnaît d'une comparaison à l'autre, la seule chose que son empreinte signe : la liste fixe des champs que ses pièces disaient quand l'empreinte est née, écrits comme ils l'étaient ; ce que l'import lui ajoute ensuite, l'abattement, les heures qu'une ligne imprime, n'y entre jamais, `PaieVersee::graine`, `ecarts::empreinte`) | `engagement::importe::GraineDUnePaie` | `engagement/src/importe.rs` |
| paie reprise qu'un calcul d'un autre mois lit (ce qui a été versé, tel que les pièces le disent, `PaieVersee`, et le numéro du contrat qu'elle paie) | `engagement::importe::PaieReprise` | `engagement/src/importe.rs` |
| cumuls de l'année à la reprise (ce qu'un ancien logiciel avait cumulé pour un salarié dans l'année civile, avant le jour où PuppetPaie paie, et que ses pièces ne disent pas : la déduction forfaitaire spécifique pratiquée, les heures supplémentaires payées, le net des heures en plus exonéré d'impôt ; la case `cumuls_reprise` de sa fiche, dans la pièce que seule une paie reprise ouvre, `RepriseDesCumuls`) | `droit::fiche::CumulsReprise` | `droit/src/fiche.rs` |
| contrat qu'un certificat Congés Spectacles couvre (l'engagement de son dernier mois, la fiche du salarié, et chacun de ses mois payés, lus dans leurs paies validées, sans recalcul ; `decouper` le coupe au 31 mars) | `documents::conges_spectacles::ContratDuCertificat` | `documents/src/conges_spectacles.rs` |
| mois payé d'un contrat, tel que sa paie validée le porte (dernier jour, dates travaillées, cachets, jours, heures, brut), que le certificat Congés Spectacles somme | `documents::conges_spectacles::MoisPaye` | `documents/src/conges_spectacles.rs` |
| population | `droit::natures::Paie` | `droit/src/natures.rs` |
| sorte d'une case de fiche (ce que sa valeur est : un texte, un texte déclaré, des chiffres, un courriel, du HTML collé, un jour, un mois, un moment, un montant, un taux, un nombre, un choix, un pays, un code risque, un oui-non, une structure ; dite par le type de la case, `FormeDeCase::SORTE`, obligatoire, et par lui seul ; la route `fiche` en tire sa forme, `routes::fiches::forme_de`, et rend une grandeur écrite à la française, `socle::texte::dans_sa_case`) | `droit::fiche::SorteDeCase` | `droit/src/fiche.rs`, `routes/src/fiches/rendue.rs` |
| ce que la table des fiches dit d'un texte libre (`texte` d'une ligne de `champs-base.json` : un texte déclaré, des chiffres, du HTML collé ; seulement sur une case dont le type ne dit que `Texte`, faute d'un type qui tienne la règle) | `declarations::champs::SorteDeTexte` | `declarations/src/champs.rs` |
| ligne de paie (ses formes écrites, qui lisent aussi les anciennes : `FraisEcrit`, celle d'un frais, et `UnitesEtHeuresEcrites`, celle d'une ligne qui dit ses heures, qui n'écrit pas sur elle celles que ses jours font ; leur place, `UnitesEtHeures::tenue`) | `engagement::ligne::LignePaie` | `engagement/src/ligne.rs` |
| forme d'une case (ce qu'on y saisit : un texte, un texte libre qui se propose pendant qu'on tape (`Forme::TextePropose` : la route `propositions` dit, sous la clé de la case, ce qui est déjà écrit et lui ressemble ; un clic l'écrit tel quel ; le lieu), un texte long sur plusieurs lignes (`Forme::TexteLong`, une zone de texte), un dossier du poste, dit en entier (`Forme::Dossier`, mot `dossier` : il se tape comme un texte, et la fenêtre qui a le sélecteur du système le fait choisir), un nombre, un mois, un jour, des jours, un oui-non, une liste, la quantité d'une ligne dans l'unité de sa rubrique, des lignes de paie, un objet, un mot de passe qu'un humain tape, que la case masque et que la page ne garde pas, plusieurs valeurs d'une liste fermée, qui se cochent, plusieurs valeurs que la route rend à côté, qui se cochent de même (`Forme::PlusieursChoixRendus` : les salariés d'un départ des documents), une valeur d'une liste fermée, que la fiche porte ou que la route rend à côté, sous la clé de la case : `choix` de la route etat, `nouvelle_carte.choix` de la route saisie, `rubriques[].choix` ; écrite par son mot ; la page dessine chaque forme d'une seule façon, `js/avance.js`. Une case de la carte la tient de son champ, à un seul endroit, `Forme::de_la_case`, que prennent les cases que les fiches nomment ; une clé d'une ligne de paie, `Forme::de_la_cle`. La portent le champ d'une fiche, `routes::catalogue::Champ`, la case d'une nature décrite, générique sur sa forme parce qu'`engagement` est au-dessous des routes, et la clé d'une ligne que la route etat rend) | `routes::catalogue::Forme` (ses porteurs : `engagement::carte::CaseDecrite`, `routes::ouverture::CleDeLaLigne`) | `routes/src/catalogue.rs`, `engagement/src/carte.rs`, `routes/src/ouverture.rs` |
| liste fermée (un type dont les valeurs se comptent : chacune, son code, celui que sa lecture attend, et son libellé, dits par le type lui-même ; une `enum` que serde écrit en un mot tire son code de son écriture, `socle::liste::code_ecrit` ; `socle::noms_fermes!` la déclare avec ses libellés. Le champ d'une charge qu'elle lit a la forme `choix`, une liste de ses valeurs la forme `plusieurs_choix`, dont les valeurs ne se tirent que de son type, `routes::catalogue::ListeDeChoix::de` ; une valeur hors de la liste se refuse par une seule phrase, `socle::liste::pas_de_la_liste`, celle de la porte pour une `enum`. Tenu par le compilateur : une liste fermée à qui l'on donnerait aussi une forme à la main ne se déclare pas) | `socle::liste::ListeFermee` (sa forme au catalogue : `routes::catalogue::ListeDeChoix`) | `socle/src/liste.rs`, `routes/src/catalogue.rs` |
| charge d'une route déclarée (une seule déclaration, `charge!`, donne la structure que la route lit, `Deserialize` et `deny_unknown_fields` compris, et les champs que sa fiche dit, dans l'ordre de la structure : le nom de chacun est celui du champ, sa forme celle que son type donne, il est obligatoire si son type n'est pas `Option` ; une liste fermée est un `choix` par son type, un autre type a sa forme dite une fois, dans la table du module ou à côté de lui, et une liste fermée à qui l'on donnerait aussi une forme à la main ne compile pas ; ne s'écrivent à la main que le libellé et le sens, sa légende, et un texte peut s'y préciser en choix rendu ou en fichier. Le mot de passe tapé, que l'enveloppe lit et retire avant la structure, s'y dit en tête (`motdepasse = légende;`) : la charge le porte en dernier, sa forme tirée du type que l'enveloppe lit. La fiche la nomme, `charge: &Type::CHARGE` ; une charge que la macro ne déclare pas (une énumération, une structure d'une autre crate, une clé lue hors de la structure) s'écrit champ par champ, chacun tiré de son type, son nom seul à la main. Un geste rendu nomme ses cases par `cle!`, que le compilateur tient) | `routes::declaration::ValeurDeLaCharge` (sa légende : `routes::declaration::Legende` ; un champ : `routes::declaration::ChampDuType` ; la charge : `routes::declaration::ChargeDuType`) | `routes/src/declaration.rs`, `routes/src/catalogue.rs` |
| ligne de rémunération (ce qu'une ligne de paie paie, sa rubrique et son montant. Celle que le calcul rend dit toujours ce qu'elle paie, `LigneBrut` (son paiement obligatoire) ; celle d'un bulletin importé que l'import a rattachée à sa rubrique garde son montant lu, et ce qu'elle paie quand il l'imprime, `LigneRattachee` (la même ligne, son paiement facultatif : un forfait imprimé à son seul montant) ; un seul rattachement, `importe::LigneImprimee::rattachee` : une rubrique et un montant ; elle n'est pas une ligne de paie (`LignePaie`). Ses formes : la paie écrite, la ligne du calcul elle-même (son paiement écrit sans zéro, `EcritSansZero`) ; la zone `importe`, `LigneImprimee`, qu'une ligne non rattachée garde. Un état la lit d'une paie du mois sans recopie, `etats::RemunerationDuMois` : la ligne calculée, la ligne rattachée, ou ce que le bulletin importé imprime) | `engagement::calcul::LigneBrut`, `engagement::calcul::LigneRattachee` | `engagement/src/calcul.rs` |
| ligne du bulletin dont le montant change d'une version de l'engagement à l'autre (une ligne de rémunération sous la désignation que le bulletin lui imprime, celle de la paie présente, son montant avant et après, en plus ou en moins ; ou un net du bas du bulletin refait : le net à payer après impôt, ou ceux du rectificatif qui porte l'écart. Ce que dit « Ce qui a changé » du renvoi des documents, `routes::documents::bulletins_a_refaire`, qui compare les deux paies et jamais les cases de la saisie) | `documents::bulletin::LigneChangee` | `documents/src/bulletin.rs` |
| attente des documents d'un salarié pour un mois, la même pour toutes ses lignes (la boîte, ses départs, l'étape, le carré d'un engagement ou d'un versement) : ils partent dès un jour qui n'est pas venu, le dernier jour de son travail du mois lu sur ses paies validées (`PaieEcrite::dernier_jour_travaille`), ou ils attendent pour une raison (une de ses paies validées ne dit pas son jour) ; un salarié sans attente voit ses documents partir (`documents::pas_encore`) | `routes::documents::AttenteDesDocuments` | `routes/src/documents.rs` |
| ce qui a changé pour un salarié dont les documents du mois sont partis et dont un bulletin est à refaire : les lignes que dit le courriel de renvoi, ou l'empêchement (la phrase du refus qui empêche de les lire), qui ne fait aucun renvoi, ne se coche pas et ne part dans aucun courriel | `routes::documents::CeQuiAChange` | `routes/src/documents.rs` |
| ligne de cotisation (celle que le calcul rend ; la forme de la zone `importe`, la ligne qu'un bulletin importé imprime, `importe::CotisationImprimee`, ce qu'il ne dit pas vide ; la forme écrite, la ligne du calcul elle-même, lue sa base en nombre puis relue (`LigneCotisation::relue`). Un état la lit d'une paie du mois sans recopie, `etats::CotisationDuMois` : la ligne calculée, ou celle du bulletin importé) | `engagement::calcul::LigneCotisation` | `engagement/src/calcul.rs` |
| versement mobilité (son taux, la commune de l'établissement, l'autorité qui l'institue ; ses formes : la case d'une fiche, `droit::fiche::VersementMobilite`, ce que la surcouche du barème écrit, `forme_bareme::VersementMobiliteEcrit`, `VersementMobiliteTaux`) | `droit::bareme::VersementMobilite` | `droit/src/bareme.rs` |
| réponse au versement mobilité (ce qu'une compagnie écrit au lieu d'un taux, un choix : « aucun » ; une réponse inconnue refuse à la lecture en disant celles qui se donnent ; la surcouche d'une compagnie l'écrit ; la fiche Employeur dit 0) | `droit::forme_bareme::ReponseAuVersementMobilite` | `droit/src/forme_bareme.rs` |
| ce que la compagnie dit de son versement mobilité (le versement qu'elle doit, ou sa réponse qu'elle n'en doit pas, `ReponseAuVersementMobilite`), lu une fois : de sa surcouche à l'empilement (`VersementMobiliteDit::lu`), de la commune du siège que dit la fiche Employeur (`DeLaCommune`, dont les taux se lisent dans la table de l'Urssaf), ou de la case de l'établissement du salarié, qui le remplace (`bareme::surcharger`) ; la paie, la DSN, les contrôles et l'ouverture le lisent sur la pile | `droit::bareme::VersementMobiliteDit` | `droit/src/bareme.rs` |
| salarié | `IdSalarie`, `droit::fiche::FicheSalarie` | `droit/src/contexte.rs`, `droit/src/fiche.rs` |
| compagnie | `compagnie::installation::Compagnie` | `compagnie/src/installation.rs` |
| spectacle | `IdSpectacle`, `droit::fiche::Spectacle` | `droit/src/contexte.rs`, `droit/src/fiche.rs` |
| fiche | `droit::fiche::NomDeFiche`, `Datee<T>` | `droit/src/fiche.rs` |
| fiche nommée | `FicheNommee` | `droit/src/fiche.rs` |
| case à remplir (où elle vit, la fiche Employeur, celle d'un salarié ou d'un spectacle avec son nom, ou une page de la Configuration, `OuRemplir`, et la case, visée à la case de sa structure qui manque quand le refus la connaît, `CaseARemplir::a_la_case` ; un refus qui manque d'elle la porte à part, typée, `CaseARemplir::refus`, reprise par la couche qui la connaît, `socle::echec::Echec::forme_a_part` ; la route la rend avec l'endroit complet en mots, composé de la place de la case dans sa fiche, et le lien qui y mène, sous le refus, `enveloppe::APart`, sur la carte, `routes::mois::ACompleter`, et sous l'avertissement d'un état, `Encart.remplir`) | `droit::fiche::CaseARemplir` (rendue : `routes::fiches::CaseARemplirVue`) | `droit/src/fiche.rs`, `routes/src/fiches/rendue.rs` |
| ce qui manque à une carte pour se calculer (« À compléter » : la phrase, et la case à remplir quand le manque en nomme une) | `routes::mois::ACompleter` | `routes/src/mois.rs` |
| ce qu'une fiche de la compagnie porte et que le moteur ne lit pas (une valeur datée que le type de sa case ne lit plus, gardée telle qu'écrite, `Datee::illisible` ; une clé que la forme ne connaît pas, gardée, qui ne dit rien) : la compagnie saisit la première de nouveau (`routes::redire`), l'éditeur apprend l'une et l'autre par un incident (`routes::non_lus`) | `droit::fiche::NonLu` | `droit/src/fiche.rs` |
| ce qu'une route fait pendant qu'une valeur d'une fiche attend d'être saisie de nouveau : servie, ou refusée en renvoyant à la demande | `PendantLaDemande` | `routes/src/catalogue.rs` |
| la preuve qu'aucune valeur d'une fiche n'attend d'être saisie de nouveau (que seul `Contexte::rien_n_attend` fabrique ; ce qui calcule la prend en argument, et sans elle ne compile pas ; elle emprunte le contexte qui l'a fabriquée et descend du geste au calcul ; une lecture servie qui rassemble des pièces la demande au point du calcul, `routes::redire::preuve`, et la pièce qui ne l'a pas refuse sur elle-même) | `droit::contexte::RienNAttend` | `droit/src/contexte.rs` |
| les valeurs qui attendent d'être saisies de nouveau (ce que `Contexte::rien_n_attend` rend à la place de la preuve : la demande les dit, `routes::redire`) | `droit::contexte::ValeursEnAttente` | `droit/src/contexte.rs` |
| valeur illisible (ce qu'un fichier posé écrit et que le type de sa case ne lit plus, gardé tel qu'écrit pour se réécrire tel quel ; la demande la dit en mots, courte : `routes::redire`) | `socle::forme::ValeurIllisible` | `socle/src/forme.rs` |
| valeur lue ou illisible (la porte d'une valeur dans un fichier posé : lue dans son type, ou gardée illisible ; partout ailleurs, stricte) | `socle::forme::LueOuIllisible` | `socle/src/forme.rs` |
| clés inconnues d'une forme (gardées telles qu'écrites dans un fichier posé, réécrites telles quelles, elles ne disent rien ; partout ailleurs, une clé inconnue refuse) | `socle::forme::ClesInconnues` | `socle/src/forme.rs` |
| fiche visée par l'import | `FicheVisee` | `import/src/reponse.rs` |
| pièce d'où vient une valeur reprise | `import::reponse::Source` | `import/src/reponse.rs` |
| ce que l'import n'a pas écrit d'une fiche, et pourquoi : un salarié que ses pièces ne nomment pas, `SansNom`, reste de côté avec ce que ses pièces attestent, décidé à l'aperçu une fois toutes ses pièces lues (`bulletins::ecarter_les_sans_nom`) ; le refus d'une fiche à l'écriture (`Classe::Refuse`) met de côté un salarié à créer, `PasCreee`, ou laisse telle quelle une fiche qui existe, `PasCompletee` ; le reste de l'import se fait, la fiche le dit dans ses fautes et l'éditeur le reçoit en incident ; une panne arrête l'import | `import::reponse::FicheNonEcrite` | `import/src/reponse.rs` |
| ce qu'une page non reprise dit à l'éditeur, et pas à la personne : la personne lit en clair qu'elle n'est pas reprise et reste dans `import/` ; l'incident porte ce que le lecteur n'y a pas trouvé, `Lecteur`, masqué, ou ce qui rapproche deux bulletins d'une même paie aux montants différents, `DeuxBulletins` | `import::reponse::PourLEditeur` | `import/src/reponse.rs` |
| ce qui rapproche deux bulletins qu'un import rattache à la même paie sans les mêmes montants, sans un montant : la paie déclarée ou datée, leurs numéros, leur fichier, leur brut et leur net pareils ou non | `import::reponse::DeuxBulletins` | `import/src/reponse.rs` |
| les numéros que deux bulletins impriment : aucun, un seul, les mêmes, différents | `import::reponse::NumerosImprimes` | `import/src/reponse.rs` |
| dernière fois que les pièces reprises portent un salarié (le dernier mois qu'elles datent, un contrat qui court encore, ou aucune), qui range sa fiche neuve active ou archivée | `import::derniere_piece::DernierePiece` | `import/src/derniere_piece.rs` |
| pièce qui porterait ce qui manque à la configuration (une DSN déposée, ou aucune : cela se saisit) | `declarations::dsn_lue::PieceQuiLaPorte` | `declarations/src/dsn_lue.rs` |
| valeur non lue d'une DSN (ce qu'une DSN venue d'ailleurs porte et qui ne se lit pas : une valeur hors de la forme de sa rubrique, ou une ligne qui n'est pas une rubrique ; sa case reste vide, la DSN n'est pas refusée ; notée par la lecture, `DsnLue::non_lues`, portée par le tri, `import::tri::Fichier.non_lues`, et partie chez l'éditeur en incident masqué, `routes::importation::incident`) | `declarations::dsn_lue::NonLue` | `declarations/src/dsn_lue.rs` |
| fichier qu'on ne reconnaît pas comme une DSN (le seul refus d'une DSN lue : il n'a pas l'en-tête d'une DSN, ou pas ce que toute DSN porte, la nature de sa déclaration, le SIREN et le NIC qui font son SIRET ; jugé par une seule fonction, `declarations::dsn_lue::reconnaitre` ; le tri de l'import le dit illisible, avec sa phrase) | `declarations::dsn_lue::PasUneDsn` | `declarations/src/dsn_lue.rs` |
| ce que l'import a repris (rien, des pièces sans DSN avec les années de leurs paies et les natures à dire, une DSN au moins), qui range ce qui manque | `declarations::demarrage::CeQueLImportARepris` | `declarations/src/demarrage.rs` |
| ce qu'une DSN pourrait donner à la configuration, après un import sans DSN (la phrase, et les lignes) | `declarations::demarrage::ParUneDsn` | `declarations/src/demarrage.rs` |
| valeur proposée (ce que le moteur propose dans la case d'une ligne de « Pour démarrer », à valider ou à corriger : un texte, un jour ; écrite comme la case la tient, dite dans la phrase, une fois : celle que `trouver` dit déjà, avec ce qui la fonde, ne s'y redit pas) | `declarations::demarrage::ValeurProposee` | `declarations/src/demarrage.rs` |
| ce qui atteste un contrat ou complète une paie (une pièce, ou l'historique) | `Attestant` | `import/src/reponse.rs` |
| champ qu'un bulletin et la paie qu'il complète disent autrement (le brut, les nets, l'impôt, le numéro d'objet, les cachets, les heures, les jours, les dates du contrat ; son libellé : `EcartPaie.champ_dit`) | `ChampDEcart` | `import/src/reponse.rs` |
| bloc du compte rendu d'un import | `BlocDImport` | `import/src/attestes.rs` |
| d'où le calendrier tient un contrat passé (un engagement, l'historique) | `SourceDuContratPasse` | `routes/src/mois.rs` |
| nature d'une AEM qui corrige | `NatureDUneAem` | `import/src/aem_lu.rs` |
| avertissement d'un bulletin lu | `import::bulletin_lu::Avertissement` | `import/src/bulletin_lu.rs` |
| sorte d'un message à l'éditeur | `SorteDeMessage` | `routes/src/import.rs` |
| question d'identité de l'import (un individu qu'une DSN déclare sous un NIR qu'aucune fiche ne porte ressemble au salarié d'une fiche sans NIR : est-ce la même personne ? rien de lui ne se reprend avant la réponse) | `QuestionDIdentite` | `import/src/reponse.rs` |
| réponse à une question d'identité (la même personne : la fiche reçoit le NIR ; une autre : elle se garde) | `ReponseDIdentite` | `routes/src/importation/identite.rs` |
| réponse « ce n'est pas la même personne », gardée (le NIR déclaré, la fiche) | `PasLaMemePersonne` | `routes/src/importation/identite.rs` |
| contrat repris qu'une AEM, un bulletin ou un certificat et la DSN datent autrement : la DSN vaut, la pièce part chez l'éditeur | `ContratDitAutrement` | `routes/src/importation/incident.rs` |
| les réponses gardées (`config/import-identites.json` : sa note, les paires) | `ReponsesDIdentite` | `routes/src/importation/identite.rs` |
| questions d'identité qui attendent la compagnie, leur titre, et ce qui ne s'est pas relu pour les poser (`importation-etat`) | `IdentitesEnAttente` | `routes/src/importation/identite.rs` |
| ce que `importation-apercu` et `importer` rendent : ce que l'import lit ou a écrit (`import::reponse::Importation`), le geste « Reprendre » tant que rien n'est écrit, et les titres du compte rendu | `CompteRenduDeLImport` | `routes/src/import.rs` |
| titres du compte rendu de l'import (ses parties, les colonnes de ses tableaux) | `MotsDuCompteRenduDeLImport` | `routes/src/import.rs` |
| geste qu'une route rend et que la page dessine en bouton (sa route, sa charge, son libellé, ses cases, ce qu'elles montrent d'abord et ce qu'elles offrent, ce que sa boîte dit, et la demande du mot de passe du logiciel quand il l'exige : la page le fait taper avant de partir ; un geste sans case qui dit des phrases ouvre sa boîte pour les dire, une confirmation ; un geste dont la route est avancée se range sous « Avancé » de son rang, sauf sur un écran où l'on est arrivé par « Avancé » ; dessiné en sa case, `GesteEnCase` ; les cases de fiches que sa boîte fait remplir ou corriger sans quitter l'écran, `cases_de_fiche` (des `CaseDUneFiche`, une écriture par fiche) ; le bouton de sa boîte qui le fait partir, `bouton`, quand ce n'est pas son libellé ; la question qui confirme le dossier que le sélecteur du système a fait choisir, `dossier`, une `QuestionDuDossier` ; un geste qui prend des fichiers du poste, choisis ou lâchés sur son écran, et ce que l'écran dit pendant qu'on les y glisse, `lacher`) : celui d'un imprévu, de « Où est le logiciel » à l'accueil (sa charge et ce que ses cases montrent d'abord, `VersLeDossier` : rien, ou un dossier ; changer de dossier, le ranger dans Documents, annuler une demande, le rendre portable, lui ajouter les systèmes qui manquent, ou, quand aucun ne manque, retirer ceux des autres ordinateurs), d'une question d'identité, de l'onglet Métiers (créer un métier, modifier un métier créé, montrer les autres conventions : leur charge `ChargeDesMetiers` ; leurs cases montrent `ValeursDuMetier` et offrent `ChoixDuMetier`), de l'écran Signature & tampon (poser une image, ses cases montrent `ValeursDeLaPose` et offrent `ChoixDeLaPose`, l'allègement, « alléger » ouvrant le poids visé, et sa boîte montre l'aperçu que rend `identite-allegement` ; la retirer), de l'écran Mots de passe (sa charge `ServiceDuRang`, le service du rang ; poser un mot de passe d'organisme, ses cases montrent `CompteMontre`), de l'écran Modèles de contrat (`GesteDuModele` : sa charge `SurLeModele`, la nature, le modèle, sa partie, un paragraphe et son sens ; renommer un modèle, ses cases montrent `ValeursDuModele` ; l'aperçu, sa case offre `ChoixDuModele`, les engagements qu'il remplit), de l'Historique d'un mois (`GesteDuMois` : sa charge `ChargeMois` ; déposer ses documents dans le Drive), de l'import (`GesteDeLImport` : il ne désigne rien, `SansCharge` ; importer, l'aperçu, reprendre ce que l'aperçu a lu ; importer et reprendre partent sans case, sauf quand les pièces portent plusieurs entreprises et que rien ne dit laquelle est la compagnie : ils font alors choisir la case `compagnie` de `ChargeImporter`, une `EntrepriseChoisie`, parmi les entreprises des pièces, qu'offre `ChoixDeLImport` ; enregistrer la nature à dire d'un salarié, `GesteDeLaNature`, sa charge `NatureDuSalarie`, ce qui désigne le salarié, ses cases montrent `ValeursDeLaNature` et offrent `ChoixDeLaNature`, les natures proposées, chacune ouvrant les cases de ce qu'elle demande ; donner ou changer le salaire brut d'une paie reprise que ses pièces taisent, `GesteDuBrut`, sa charge `PaieDesignee`, ses cases montrent `ValeursDuBrut`, le brut que la compagnie a donné ; corriger une fiche que l'import a créée avec des valeurs fausses, et remplir ce que « Pour démarrer » demande une fois l'historique repris, `corrigeant` ; mettre des pièces dans le dossier d'import, `prenant_les_fichiers`), de la tête de l'Historique (reprendre le journal, `journal-reprendre`, sans charge ; clore une année ouverte, sa boîte fait cocher « Clore malgré tout », et rouvrir une année close, leur charge `ChargeCloture`), de l'écran des états dans les Exports (`GesteDesEtats` : ouvrir un autre état du besoin, sa charge `ChargeDesEtats` ; l'aperçu et l'écrire, `exporter-apercu` et `exporter`, leur charge `ExportFixe`, l'état, et les cases de l'écran, celles de `ChargeDesEtats` sous leur clé, qui montrent `CasesDUnEtat` ; lire les libellés trop longs, `libelles_courts::ChargeLire`), du dossier d'un salarié dans les Exports (`GesteDuDossier` : sa charge `DemandeDeDossier` ; l'aperçu, l'écrire, l'envoyer à chacun ; ses cases, sur l'écran avec eux (`QuestionsDuDossier`), montrent `ValeursDuDossier` et offrent les salariés et les périodes), de la régularisation CASC-SVP dans les Exports (noter une année régularisée, un geste par année : sa charge `ChargeAnnee`, ses cases montrent `ValeursDeLaCasc`), d'une échéance de l'échéancier et des rappels (`GesteDEcheance` : sa charge `ChargeDuGeste` ; « C'est fait » et « Pas encore fait », `ChargeFaite` ; choisir les spectacles qui continuent, `ChargeRevue`, ses cases montrent `ValeursDeLEcheance` et offrent `ChoixDeLEcheance`), d'une obligation due d'un arrêt ou d'une fin de contrat, dans ce qui est dû des imprévus et dans les rappels (les mêmes `GesteDEcheance` : signaler l'arrêt, sa reprise, la fin, dont la réponse rend le dépôt en `suite`, un `etapes::Action` ; noter faite une obligation hors DSN, sa charge `ChargeObligationDArret`, ses cases montrent ce qui en est dit et offrent ses lieux ; dire le jour où on l'a su, `ChargeConnaissance` ; les papiers de fin, `ChargeFinContratDocuments`), d'un dépôt (`GesteDuDepot` : sa charge `ChargeDeposer` ; le test, le réel une fois le test conforme, le réel sans test et son motif ; voir le fichier tel qu'il part, sa charge `ChargeDuFichier`), de l'en-tête de la fiche d'un salarié (supprimer ce salarié, sa charge `ChargeSupprimerSalarie` ; sous « Avancé », demander son taux de PAS quand la demande n'est pas partie avec la DPAE, sa charge `ChargeDemanderTaux`), des documents du mois (`GesteDesDocuments` : imprimer, envoyer par courriel ; leur case des salariés montre `ValeursDesDocuments`, tous, et offre `ChoixDesDocuments`, chaque message) et des contrats (`GesteDesContrats` : imprimer, envoyer / réenvoyer à la signature ; `GesteDesRecus` : noter signé, noter non signé ; leurs cases montrent `PartDuContrat`, la part des contrats cochés ; voir le papier tel qu'il partirait, `GesteDuVoir`, sa charge `ChargePapier`), et de l'aperçu d'un avenant (`GesteDeLAvenant` : envoyer l'avenant, que complète la case que la route rend avec lui, des rangées qui ne s'ajoutent ni ne se retirent, l'avenant et sa date d'effet ; voir l'avenant, `GesteDuVoir`), de l'aperçu du mois (préparer les virements : l'état des virements du mois en PDF, par `exporter`, sa charge `ChargeDesVirements`, dès qu'un engagement du mois est validé) et d'un arrêt pour accident du travail ou de trajet (son récapitulatif, `accident-recapitulatif`) | `GesteDeRoute` | `routes/src/imprevus.rs` |
| rang d'un geste rendu dans son écran : le geste principal (« Importer », « Reprendre », « Envoyer le réel »), que le dessinateur seul dessine en bouton principal (`classeDuGeste`), un geste second, en lien, ou un geste secondaire, en bouton secondaire à côté du principal (« Annuler » de la carte ouverte d'un engagement) ; aucune réponse ne porte un `principal` à côté ; le portent aussi le geste d'un clic (`etapes::Action`, principal dans un rappel), les gestes des pièces d'un engagement et le mot qui mène à la case qui manque à une fin (`VersLaCase`) | `RangDuGeste` | `routes/src/imprevus.rs` |
| gestes de la carte ouverte d'un engagement, que sa carte rendue porte toujours (`gestes`, `CarteRendue`) et dont la page dessine les boutons sans en décider aucun : en brouillon, retirer, et valider quand rien ne manque à la carte (`avec_ce_qui_manque`) ; validé, retirer, et dès qu'il a un brouillon du mois, annuler (`annuler-modification`, qui efface le brouillon) et modifier (`modifier-engagement`, qui l'écrit à sa place) : `routes::engagement::GestesDuValideModifie` ; l'ouvrir et la réduire ne sont pas des gestes (rien ne s'écrit : la page la referme d'un clic à côté) ; une carte neuve jamais écrite, celui que sa carte neuve rend (`nouvelle_carte.carte` de la trousse des cartes, `carte` d'une copie) : « Retirer cet engagement », qui relit le mois sans rien écrire ; un engagement validé n'a pas de geste qui le valide, chacun un `etapes::Action` | `routes::engagement::GestesDeLaCarte` | `routes/src/engagement.rs` |
| porte « Imprévu… » d'une carte validée : son mot, et ce que la boîte d'un imprévu reçoit de la carte d'où elle s'ouvre (`ChargeDeLaPorte` : son salarié et le numéro de son contrat, le contrat touché) | `routes::engagement::PorteDeLaCarte` | `routes/src/engagement.rs` |
| ce que la boîte d'un imprévu reçoit de la carte d'où elle s'ouvre (son salarié, le numéro de son contrat), que sa porte rend | `routes::engagement::ChargeDeLaPorte` | `routes/src/engagement.rs` |
| ce que la DSN reprise déclare autrement que le logiciel : une valeur d'un contrat repris, ou un matricule | `ValeurDeclaree` | `import/src/reponse.rs` |
| valeur d'un contrat repris que la DSN reprise déclare autrement que sa carte (la nature, le début, la fin, le numéro : ce que la carte porte, ce qu'elle déclare) | `ValeurDuContrat` | `import/src/reponse.rs` |
| matricule qu'une DSN qui arrive déclare autrement que la fiche (ce que la fiche porte, ce que la DSN déclare), ou matricule donné d'office qu'une fiche cède au salarié pour qui la DSN le déclare (et le suivant qu'elle prend) | `ValeurDuMatricule` | `import/src/reponse.rs` |
| sort de cette valeur (complétée, remplacée, ou gardée : l'engagement est validé ou déjà déclaré d'ici, le matricule est engagé d'ici ou n'a pas été donné d'office, une de ces fiches le porte, ou les pièces le donnent à plus d'un salarié) | `SortDeLaValeur` | `import/src/reponse.rs` |
| ce que l'import en dit (le salarié, la valeur, son sort, sa phrase) | `ValeurDeLaDsn` | `import/src/reponse.rs` |
| image de l'identité de la compagnie | `SorteDImage` | `documents/src/lib.rs` |
| format d'une image posée | `FormatDImage` | `fabrique-pdf/src/alleger.rs` |
| allègement d'une image à sa pose (la garder telle qu'elle est reçue, ou l'alléger au poids visé : la personne choisit en voyant ce que chacune pèse dans chaque document) | `Allegement` | `routes/src/identite.rs` |
| image reçue telle qu'elle se poserait (ses octets, l'original ou l'image allégée, leur format, et ce que la phrase en dit : ce qu'elle pèse) : ce que montre `identite-allegement` et qu'écrit `poser-identite`, un seul calcul | `ImageAPoser` | `routes/src/identite.rs` |
| ce que l'allègement d'une image a donné, tel que la phrase le dit (son poids dans chaque document, sa largeur en pixels quand elle a été ramenée, le poids visé) ; l'image allégée elle-même est `Allegee` | `Allege` | `routes/src/identite.rs` |
| image allégée par la fabrique (ses octets, son format, sa largeur, le poids reçu, gardée telle quelle ou non) | `Allegee` | `fabrique-pdf/src/alleger.rs` |
| numéro du format d'une description donnée à la fabrique (FORMAT.md, son champ `format` : un document, un remplissage, un ajout de champs ; celui que le logiciel écrit, `fabrique_pdf::FORMAT`) | `NumeroDuFormat` (lu tel qu'il est écrit ; la fabrique dit si elle le lit, ou le refuse en le citant) | `fabrique-pdf/src/description.rs` |
| source de la durée d'un préavis | `SourceDuPreavis` | `engagement/src/solde.rs` |
| durée d'un préavis | `DureeDuPreavis` | `engagement/src/solde.rs` |
| préavis d'une fin de contrat (son type, S21.G00.63.001, et ses dates, que la carte saisit) | `Preavis` | `engagement/src/saisie.rs` |
| préavis que le solde compte (sa durée, ce qu'en donnent la loi et la convention, et ce qui le dit en mots) | `PreavisCompte` | `engagement/src/solde.rs` |
| préavis que la convention dit pour un salarié (sa durée en mois de salaire, en jours quand elle le dit ainsi, son article, ou pourquoi elle n'en donne pas ; ce que la convention en écrit est une forme de `clauses-base.json`, `SectionDuPreavis`, et ce que la loi en dit, une forme de `permanents-base.json`, `droit::permanents::ReglesDuPreavis`) | `PreavisDit` | `droit/src/clauses.rs` |
| fiche saisie (une fiche que la table des cases juge) | `FicheSaisie` | `droit/src/fiche.rs` |
| faute d'une case saisie | `FauteDeCase` | `droit/src/fiche.rs` |
| saisie qui colle deux cases (le NIR et sa clé, tels que la carte Vitale les imprime), coupée avant d’être lue | `SaisieCollee` | `droit/src/fiche.rs` |
| fiche proposée (par l'import, l'une des trois, typée) | `FicheProposee` | `import/src/proposee.rs` |
| note d'une fiche | `NoteDeFiche` | `droit/src/fiche.rs` |
| fiche à juger (l'une des trois, typée) | `FicheAJuger` | `declarations/src/champs.rs` |
| ce qu'une case écrit | `MotEcrit` | `socle/src/ecriture.rs` |
| valeur d'une case d'une fiche | `ValeurDeCase` | `socle/src/ecriture.rs` |
| liste lue élément par élément | `socle::forme::Liste` | `socle/src/forme.rs` |
| liste qu'un fichier ne peut pas laisser vide (une liste vide se refuse à sa lecture : les paliers des heures complémentaires, les paliers annuels des heures supplémentaires d'une convention, ses tranches de préavis communes à toutes les catégories, ses suppléments et majorations selon l'âge, les paliers et tranches de ses indemnités de retraite, les changements d'une carte ; dans une charge, les salariés et les sortes de pièces d'un dossier, que rien de coché ne remplace par « tous » ; une forme qui le dit en ses mots la fait de sa liste, `AuMoinsUn::de`) | `socle::forme::AuMoinsUn` | `socle/src/forme.rs` |
| clé d'échéance | `CleDEcheance` | `routes/src/rappels.rs` |
| échéance de l'année | `CleDAnnuelle` | `routes/src/rappels.rs` |
| genre d'une échéance | `GenreDEcheance` | `routes/src/rappels.rs` |
| ce que vise l'échéance d'un salarié | `QuoiDuSalarie` | `routes/src/rappels.rs` |
| étape d'une échéance | `EtapeDEcheance` | `routes/src/rappels.rs` |
| tournure d'une échéance | `droit::echeances::Tournure` | `droit/src/echeances.rs` |
| origine d'un mois des états | `documents::etats_paie::OrigineDuMois` | `documents/src/etats_paie.rs` |
| étape du dépôt d'une déclaration écrite | `EtapeDuDepot` | `routes/src/etapes.rs` |
| mode d'un envoi (test ou réel) | `socle::mode::Mode` | `socle/src/mode.rs` |
| pour quoi la DSN d'un mois se fabrique : son dépôt, qui fabrique d'abord les bulletins du mois qui ne le sont pas encore et note la DSN au journal des pièces, ou son aperçu, qui ne fabrique aucun bulletin et ne note que le fichier déjà noté qu'il refait (`depart::fabriquer_dsn`, `depots::designee`) | `routes::gestes::depart::DsnPour` | `routes/src/gestes/depart.rs` |
| mode de remise d'une pièce remise aux salariés | `ModeDeRemise` | `documents/src/lib.rs` |
| sorte d'un envoi au journal des envois | `documents::Acte` | `documents/src/lib.rs` |
| place où se dit la remise | `PlaceDeLaRemise` | `envois/src/etats.rs` |
| place du mois dans un contrat | `engagement::PlaceDuMois` | `engagement/src/lib.rs` |
| ce que la compagnie a pris en charge des trajets d'un salarié dans l'année civile, pour la limite du forfait mobilités durables (la part du forfait restée hors assiette, la prise en charge obligatoire de l'abonnement ; `forfait_mobilites_au_dela`, `conges::transports_des_mois_anterieurs`) | `engagement::TransportsDeLAnnee` | `engagement/src/lib.rs` |
| ce que la DSN sait d'un contrat (infra DSN mensuelle, ou déjà déclaré) | `droit::natures::ConnuDeLaDsn` | `droit/src/natures.rs` |
| une fin de la liste des fins à signaler : lue, ou sur une carte à corriger | `routes::imprevus::FinASignaler` (`FinLue`, `FinACorriger`) | `routes/src/imprevus.rs` |
| début d'un contrat au mois d'une étape | `routes::etapes::DebutDansLeMois` | `routes/src/etapes.rs` |
| acte d'un carré qui a des pièces, dont s'ouvre la boîte (la DPAE, ou le contrat parti à la signature ; sa clé est celle du carré), une liste fermée de la charge de `pieces-parties` | `routes::etapes::ActeDuCarre` | `routes/src/etapes.rs` |
| boîte d'un carré de l'engagement dont on l'ouvre, que `pieces-parties` rend avec les pièces parties : son titre, ce qu'est l'engagement, l'état du carré, la phrase sans pièce, l'encart d'un contrat qui n'est plus le bon, le dossier d'un contrat signé ailleurs, ses gestes ; elle se pose en encart et en rang de l'écran de la boîte | `routes::etapes::BoiteDUnCarre` | `routes/src/etapes.rs` |
| écran qui s'ouvre en boîte, d'un geste dont la route le dit dans sa fiche (`Ecran::Boite`) : son titre, le mot qui la referme, l'écran rendu (les pièces d'un carré) | `routes::ecran::EcranEnBoite` | `routes/src/ecran.rs` |
| versions d'une ligne de l'état du mois, sous sa carte fermée : leur phrase et la lecture qui les montre quand on les ouvre (`versions-du-contrat`) | `routes::etapes::VersionsDeLaLigne` | `routes/src/etapes.rs` |
| la charge d'`etat-par-engagement` : le mois, et la carte qu'on ouvre, qui seule se rend (`UneCarte`) | `routes::etat_garde::ChargeEtatParEngagement` | `routes/src/etat_garde.rs` |
| ligne d'un engagement du mois telle que la page la lit (`etat-par-engagement` sur tout le mois) : fermée, celle d'un engagement validé qu'on ne modifie pas, ou ouverte, en saisie ou modifiée : sa carte rendue | `routes::etapes::LigneLue` | `routes/src/etapes.rs` |
| carte rendue, le seul type qui la porte : retirée, neuve (ses gestes), ou écrite (son engagement, si elle est validée, que la page lit d'elle et jamais de ses carrés, ses gestes, toujours, et ses états, sa ligne entière, ou le refus de leur calcul, qui ne remplace que ses carrés) ; faite par une seule fonction (`CarteRendue::de`) ; chaque route qui pose ou change une carte la rend (`carte` : `trousse-des-cartes`, `copier-engagement`, `enregistrer-saisie`, `valider-engagement`, `modifier-engagement`, `annuler-modification`, `retirer-engagement`), et la page la met à la place de ce que la carte montrait | `routes::etapes::CarteRendue` | `routes/src/etapes.rs` |
| ligne ouverte d'une carte, telle qu'`etat-par-engagement` la rend (son engagement, si elle est validée, et ses états ou le refus de leur calcul), sans gestes : ceux de chaque carte viennent de la route `saisie`, de son adresse | `routes::etapes::LigneOuverte` | `routes/src/etapes.rs` |
| quelle carte on rend : retirée, neuve, ou écrite (son identité, ses gestes, tirés de ce que la route a lu de cette seule carte, les variables de la compagnie que ses états calculent, et la route qui la rend, que porte le refus de ses états) | `routes::etapes::QuelleCarte` | `routes/src/etapes.rs` |
| une carte lue (`etat-par-engagement` qui nomme son engagement) : sa phrase et sa carte rendue | `routes::etapes::UneCarte` | `routes/src/etapes.rs` |
| ligne entière d'un engagement, les états de sa carte : ce que dit sa ligne, ses versions, ses carrés avec leurs gestes | `routes::etapes::LigneDePage` | `routes/src/etapes.rs` |
| ligne fermée d'un engagement validé : qui, pour quoi, ses carrés tels qu'ils se voient, la validation et le contrat au survol, le clic qui l'ouvre, le geste de son « … » | `routes::etapes::LigneFermee` | `routes/src/etapes.rs` |
| carré d'une ligne fermée : son nom, son état, sa couleur, sa phrase, ce qui lui reste ; ses gestes viennent avec la ligne entière | `routes::etapes::CarreFerme` | `routes/src/etapes.rs` |
| boîte des DPAE du mois (`embauches-du-mois`) : son titre, sa note, chaque embauche, l'heure, le geste qui envoie les cochées | `routes::etapes::EmbauchesDuMois` | `routes/src/etapes.rs` |
| embauche dans la boîte des DPAE : qui, son spectacle et sa date d'embauche, son contrat, son choix, une date d'embauche changée | `routes::etapes::EmbaucheDeLaBoite` | `routes/src/etapes.rs` |
| ce qu'un refus porte à part, tel que la route le rend et le relit, la seule forme qu'un refus des routes fabrique (`APart::refus`) ; l'état qu'un refus de dépôt y porte : celui de la DSN déjà partie pour le mois (avec la boîte qui le fait confirmer), ou celui du test du fichier | `routes::enveloppe::APart` ; `routes::enveloppe::EtatAPart` | `routes/src/enveloppe.rs` |
| geste qui se confirme (la DSN déjà partie ; un engagement dont un envoi est parti, qu'on retire ou qu'on modifie ; un message urgent) : sa boîte, ce qu'elle dit, la case du jour d'effet, le mot de passe du logiciel que « oui » demande quand la compagnie le demande aux actes réels, non (qui refait le geste, la case fausse, quand la boîte le dit), oui et la case de la charge que « oui » rend vraie ; le jour d'où vaut ce qu'on confirme : ce qu'il en dit, sa case, ce qu'elle propose, sa clé | `routes::ecran::ConfirmerLeGeste` ; `routes::ecran::JourDEffet` | `routes/src/ecran.rs` |
| ce qu'un écran attend (le compte rendu d'un test) : la route qui le cherche, sa charge, quand ; l'écran se relit ensuite | `routes::ecran::AttenteDeLEcran` | `routes/src/ecran.rs` |
| boîte du dépôt d'une DSN ou d'une DPAE, rendue par `depot-apercu` : l'écran, sa charge (le dépôt, ou la désignation qu'attend le bilan d'un test) ; ce qu'une DSN déclare, tel que la boîte le montre (l'encart d'état en tête, `ApercuDsn::encart_d_etat` : la comparaison à la paie, les avertissements de l'écriture, le test, ce qui ferme le réel ; puis les contrats, les prélèvements et leur total) ; ce que dit l'encart d'état, une couleur pour un état (prêt, à faire, bloqué) et sa phrase ; la déclaration qu'une charge désigne par son fichier, une DSN, une DPAE ou un signalement des sorties d'un mois (`sorties/<mois>/<nom>`), et rien d'autre ; voir le fichier tel qu'il part, sans rien y changer, par la route `fichier-de-la-declaration` (sa charge, le mois et le nom ; sa réponse, la boîte qui le montre en clair, `declarations::en_clair`, et le fichier qui s'ouvre ou se télécharge) | `routes::depots::EcranDuDepot` ; `routes::depots::ChargeDuDepot` ; `routes::apercu_dsn::CeQuElleDeclare` ; `routes::depots::DeclarationEcrite` ; `routes::apercu_dsn::CeQueDitLEtat` ; `routes::depots::ChargeDuFichier` ; `routes::depots::FichierDeLaDeclaration` | `routes/src/depots.rs`, `routes/src/apercu_dsn.rs` |
| case où mène un geste, dans la carte d'un contrat (la fin à qui il manque une case) : le mois, l'identité de la carte dans l'écran de ce mois (`engagement`), la clé de la case, ce qui se dit quand la carte ne la montre pas | `routes::etapes::CaseDUneCarte` | `routes/src/etapes.rs` |
| écran de ce qui est dû dans un mois, rendu par `fins-de-contrat` : un rang par obligation d'un arrêt, fin qui se signale ou carte à corriger, dans son rang, le pourquoi de chacune replié | `routes::imprevus::EcranDesDus` | `routes/src/imprevus.rs` |
| jour payé pendant un imprévu, à retirer de sa ligne : l'un de ceux que la route offre, coché dans ce que l'imprévu enregistré appelle encore | `routes::imprevus::JourARetirer` | `routes/src/imprevus.rs` |
| jours à retirer, vérifiés avant toute écriture : les cartes à écrire, une fois chacune avec tous ses jours, et leur nombre | `routes::imprevus::JoursARetirer` | `routes/src/imprevus.rs` |
| boîte qui dit un envoi refusé par la compagnie (la version démo) : son titre et le mot qui la referme, portés à part du refus | `envois::branchement::BoiteDuRefus` | `envois/src/branchement.rs` |
| point de départ présumé d'un délai, tel que le « pourquoi » d'une obligation le montre : son titre et ce qu'il est | `routes::obligations::PresumeDit` | `routes/src/obligations.rs` |
| flèches d'une carte dont le contrat déborde du mois : de chaque côté, ce qu'elle dit et le mois voisin où elle mène | `routes::mois::Chevrons` ; `Chevron` | `routes/src/mois.rs` |
| case | `NomDeCase`, `CaseDePiece`, toutes deux `CaseDeFiche` | `droit/src/fiche.rs` |
| mémoire d'une fiche datée (ce que le moteur garde d'une fiche pour lui seul, ni case ni note : la section `memoires` de `fiche!` ; le matricule donné d'office, `matricule_d_office`) | un champ facultatif de la fiche datée d'un salarié (celle que range `Salaries`), du type de ce qu'il garde | `droit/src/fiche.rs` |
| rubrique | `droit::catalogue::Rubrique` | `droit/src/catalogue.rs` |
| rubrique livrée telle que `rubriques-base.json` l'écrit (`rubriques`, `au_mois`) : ses cases, celles qu'une compagnie peut ajuster (`ChampsRubrique`), et le texte déposé qui la fonde (`fondement`, de la forme du fondement d'un taux, `droit::source::Fondement`), que seule la livraison écrit et que le test des sources lit dans son texte ; à côté, sa `source` dit en mots ce qu'elle est. La rubrique du calcul le porte (`Rubrique::fondement`) ; vide pour une rubrique livrée dont le texte n'est pas relevé, et pour une rubrique de la compagnie | `RubriqueLivree` | `droit/src/catalogue.rs` |
| unité d'une rubrique | `Unite` | `droit/src/catalogue.rs` |
| ce qu'une rubrique compte pour les droits | `ComptePour` | `droit/src/catalogue.rs` |
| ce en quoi se déclare le travail qu'une ligne paie, en heures ou en cachets (`Rubrique::declaree_en`, de sa nature et de son unité), pour dire quel plancher la compare (le SMIC ou le plus bas cachet de la convention) ; ce n'est pas `droit::natures::Mesure`, ce que compte une unité d'activité de la DSN (une journée y est des jours, ici des heures, que le SMIC compare) | `DeclareeEn` | `droit/src/catalogue.rs` |
| case qu'une rubrique fait saisir | `CaseSaisie` | `droit/src/catalogue.rs` |
| origine d'une rubrique | `OrigineDeRubrique` | `droit/src/catalogue.rs` |
| rubrique qui ne change pas le contrat : ses lignes sont un effet de la convention ou de la loi, que la paie de la période porte, et non une clause signée ; rangée dans `hors_du_contrat` de `rubriques-base.json` avec le texte qui le fonde, lue par un seul chemin (`droit::catalogue::ne_change_pas_le_contrat`, `LignePaie::change_le_contrat`) ; ses lignes n'entrent pas dans ce que le contrat compare (`engagement::etats`, `carte_du_contrat` : aucun avenant) ; un contrat fabriqué après elles les imprime avec le reste de la paie, et la paie et les déclarations les lisent | `HorsDuContrat` | `droit/src/catalogue.rs` |
| ligne qui dit un nombre et ne paie rien (les heures de nuit que le bulletin dit) : sa quantité dans l'unité de sa rubrique (nature `mention`) et ses jours du mois, ni taux ni montant ; l'engagement la range à part de ses lignes payées (`Engagement::mentions`), la paie écrite la garde, le bulletin la dit en nombre du mois | `Mention` | `engagement/src/ligne.rs` |
| ligne d'heures majorées (la majoration des heures de nuit) : ses heures, son pourcentage, ses jours du mois, et le taux horaire qu'elle majore quand les lignes d'heures de la carte en ont plusieurs (`majore`, choisi parmi les leurs, `taux_des_heures` : une ligne se désigne par son taux, jamais par son rang) ; son taux horaire n'est pas une case, il se lit de ces lignes ; l'engagement la compose en ligne payée (`MajorationDHeures::payee`) | `MajorationDHeures` | `engagement/src/ligne.rs` |
| ligne d'heures d'une carte, qu'une majoration d'heures peut majorer : une ligne de travail payée à l'heure (nature `salaire`, en heures, heures non déjà comptées), son libellé, son taux horaire (`lignes_d_heures`, `ligne_majoree`) | `LigneDHeures` | `engagement/src/ligne.rs` |
| ce qu'un texte fixe à tout un personnel sans nommer ses métiers (`a_tout_un_personnel` d'une convention, ses clauses générales, et d'une annexe) : les personnels visés et les métiers que le texte en écarte (`sauf`, que le relevé d'un métier écarté ne porte pas : `RubriqueDUnPersonnel::vise`), la rubrique, ses règles et le pourcentage qu'il fixe seul ; la seule place d'une règle qui vaut au-delà d'un métier, écrite une fois au niveau où le texte la pose ; le relevé d'un métier de ce personnel porte celle d'une annexe dans cette annexe, à part de ce qu'elle fixe au métier, avec les personnels qu'elle vise (`RubriqueDeLAnnexe::du_personnel`), et celle de la convention une fois, au-dessus de ses annexes (`MetierDansLaConvention::generales` ; `Convention::releve_du_metier`) ; l'aide d'une ligne dit chacune une fois, à son niveau (route `convention-du-metier`) | `RubriqueDUnPersonnel` | `droit/src/minima.rs` |
| ce qu'un texte fixe à tout un personnel dont est le métier, dans l'aide d'une ligne (route `convention-du-metier`), au niveau où le texte le pose : la convention, au-dessus des annexes ; une annexe, après ce qu'elle fixe au métier : à qui, tel que les personnels visés le disent (`RubriqueDUnPersonnel::libelle_dans_l_annexe`, « Pour tous ses artistes : », « Pour tout son personnel : » ; `libelle_dans_la_convention`, « Pour tout le personnel de la convention : » ; l'information du 1er mai d'une ligne les lit aussi), et chaque règle avec chaque passage qu'elle cite (`TexteALire`) | `ReglesDuPersonnel` | `routes/src/convention_du_metier.rs` |
| un texte à lire, tel qu'on le montre : son libellé et son adresse, résolus une fois ; un passage qu'une ligne de l'aide ou un avis de la paie cite (`droit::source::lus`, la seule rédaction d'un passage cité), un par passage de sa source, le premier étant la règle elle-même ; ou le texte entier d'une convention, que l'avis renvoie à vérifier (« Voir la convention », `TexteALire::la_convention`) : un passage de la convention, « lire dans la convention » et l'adresse de la convention ouverte à son article, le passage surligné (`droit::texte_de_convention::adresse`) ; un passage d'un autre texte, recopié avec son nom (`droit::source::Source::recopie`), et l'adresse de son article sur Légifrance quand sa source la dit (`ArticleDeLegifrance`) ; sans adresse, il ne se dessine pas en lien. Sous une ligne d'une pièce déposée comparée au minimum, l'article qui le fixe : « l'article » sur la page des droits (`TexteALire::l_article`), « Lire l'article » au bout de la phrase d'un contrat relu (`TexteALire::lire_l_article`). Sous une case de fiche, la page d'un organisme où lire une valeur que lui seul donne (`TexteALire::page` : le code APE en NAF 2025, sur sirene.gouv.fr) ; sous l'aide d'une case de frais, chaque texte qu'elle cite, sur la page d'où vient son texte déposé (`engagement::TexteDesFrais` : l'arrêté de 2025, celui de 2006, le BOSS), et sous celle du genre d'un avantage en nature, la fiche 827 de net-entreprises. Sous un conseil « Le saviez-vous ? », dont le nom des sources est déjà écrit, un « lire » par source qui a une adresse (`droit::source::a_lire`). Un avis de la paie le garde tel quel dans la paie (`engagement::Avis`, `liens`) : ce qui s'y relit est ce que la personne a vu, sans rien relire des sources | `TexteALire`, `TexteDesFrais` | `droit/src/source.rs`, `engagement/src/lib.rs` |
| personnel qu'un texte vise en entier : les artistes, le personnel technique, le personnel administratif (`emplois::Metier::personnel`) | `Personnel` | `droit/src/minima.rs` |
| à qui un texte fixe ce qu'il fixe à tout un personnel (`RubriqueDUnPersonnel::pour`) : l'ensemble du personnel, qui vaut pour tout métier, que son personnel se dise ou non (`APersonnel::vise`), ou les personnels qu'il nomme, un au moins, chacun une fois, tous s'il les nomme tous, qui ne valent que pour un métier de l'un d'eux (`PersonnelsNommes`, qui ne se fait qu'à la lecture) ; il s'écrit `"tout_le_personnel"` ou la liste des personnels nommés, et ce qui n'est ni l'un ni l'autre se refuse en disant quoi écrire | `APersonnel` | `droit/src/minima.rs` |
| les personnels qu'un texte nomme, un au moins, chacun une fois (`APersonnel::Nommes`) | `PersonnelsNommes` | `droit/src/minima.rs` |
| des métiers qu'un texte désigne par ce qu'ils font, sans les nommer un par un (« les musiciens ») : ce que l'aide en dit, les métiers du catalogue que le relevé y range, et le passage qui les désigne ; ceux qu'un texte écarte de ce qu'il fixe à tout un personnel (`RubriqueDUnPersonnel::sauf`, que le libellé dit : « Pour tous ses artistes, sauf les musiciens : »), et ceux d'un genre de spectacle (`GenreDeLAnnexe::genre`) ; il s'écrit comme il se lit (`MetiersDuTexteEcrit`) : un métier au moins, chacun une fois, chacun du catalogue (vérifié à la lecture de la table, `table`), sinon la porte refuse en disant quoi écrire ; son nom et ses métiers sont privés, il ne se fait que par cette lecture | `MetiersDuTexte` | `droit/src/minima.rs` |
| un genre de spectacle qu'une annexe règle à part (le théâtre musical et le théâtre de l'annexe 1 de la 3090) : sa clé, ses métiers et le passage qui les y range, et ce qu'elle fixe à tout un personnel de ce genre seul, écrit une fois (`Annexe::genres` : absente quand l'annexe n'en règle aucun, jamais une liste vide) ; le relevé d'un métier du genre le porte dans cette annexe avec le genre (`RubriqueDUnPersonnel::genres`, qui ne s'écrit pas), et le libellé le dit (« Pour tous ses artistes, en théâtre musical… : ») | `GenreDeLAnnexe` | `droit/src/minima.rs` |
| la clé d'un genre de spectacle d'une annexe, par laquelle la citation d'une règle de plusieurs genres dit le sien ; une par genre de l'annexe | `CleDeGenre` | `droit/src/minima.rs` |
| ce qu'une annexe fixe à tout un personnel dans plusieurs de ses genres par la même phrase (`Annexe::a_des_genres`, le 1er Mai du comédien) : chaque règle une fois ; le relevé d'un métier ne garde de chaque règle que les citations de ses genres, et ne nomme que ces genres (`RubriqueDeGenres::pour_les_genres`) ; un métier d'aucun ne la porte | `RubriqueDeGenres` | `droit/src/minima.rs` |
| une règle que plusieurs genres d'une annexe disent par la même phrase : ce qu'elle dit, une fois, et la citation de chaque genre, deux genres au moins, chacun une fois | `RegleDeGenres` | `droit/src/minima.rs` |
| la citation d'un genre dans une règle de plusieurs genres : la clé du genre et le passage qui la pose pour lui | `CitationDUnGenre` | `droit/src/minima.rs` |
| pourcentage qu'un texte fixe seul à une rubrique (15 % de la majoration de nuit des techniciens, CCN 3090, annexes 2 et 4), avec son passage : une ligne neuve de la rubrique le prend (`routes::mois::LignePreremplie`) | `PourcentageReleve` | `droit/src/minima.rs` |
| le taux horaire d'une majoration d'heures tel que la route le rend sur sa ligne, sous la colonne qu'elle dit : écrit, et la case qui le choisit quand il se choisit | `MajorationRendue` | `routes/src/mois.rs` |
| une case d'une autre fiche montrée sur une carte (`d_une_fiche` de la carte que rend `apercu` : la première représentation prévue du spectacle) : la case et ce qui l'enregistre (`redire::CaseDUneFiche`), et sa place sur la carte ; la carte n'écrit que son engagement | `CaseDUneFicheSurLaCarte` | `routes/src/mois.rs` |
| une case d'une fiche montrée hors de sa fiche (sur une carte, sur une ligne de « Pour démarrer », dans la boîte d'un geste qui fait remplir ou corriger des fiches) : la case comme dans sa fiche (`fiches::case_a_remplir`) et ce qui l'enregistre dans sa fiche (`EnregistrerLaCase`) | `routes::redire::CaseDUneFiche` | `routes/src/redire.rs` |
| le fil d'un écran, la pièce « fil » de la charte (« Vos messages » de « Un problème, une idée ? ») : son intitulé, chaque message sa question et son jour (`MessageDuFil`), et ce qui lui répond (`ReponseDuFil` : la réponse de l'éditeur, son libellé, son jour, la pastille « Nouvelle » tant qu'elle n'est pas lue ; ou ce qui en tient lieu, « Pas encore de réponse. ») | `routes::ecran::FilRendu` ; `routes::ecran::MessageDuFil` ; `routes::ecran::ReponseDuFil` | `routes/src/ecran.rs` |
| la case des captures d'un message à l'éditeur (`catalogue::Forme::Captures` : des images collées, choisies ou prises de l'écran, chacune son type et ses octets) : combien au plus, leur poids, leurs types, et les mots de ses gestes (choisir, capturer, retirer, celle qui se prend encore, celle qui a manqué) | `routes::filet::CaseDesCaptures` | `routes/src/filet.rs` |
| où l'on était quand on a ouvert « Un problème, une idée ? » (l'écran, ou ce que le LLM a tenté) : ce que la boîte que rend `signalements` met dans la charge du geste qui envoie le message (sa propre charge, `ChargeDeLaBoite`, le reçoit) | `routes::filet::OuLOnEtait` | `routes/src/filet.rs` |
| ce que la boîte « Un problème, une idée ? » donne à ses routes : où l'on était, au geste qui envoie le message (`OuLOnEtait`) ; les messages plus anciens, au rang qui les déplie (`ChargeDeLaBoite` et `autres`), qui rendent `AutresMessages` ; ce qui part chez l'éditeur, au rang de l'Avancé qui le déplie (`ChargeCeQuiPart`) | `routes::filet::ChargeDeLaBoiteRendue` ; `routes::filet::AutresMessages` | `routes/src/filet.rs` |
| ce qui part chez l'éditeur, que l'Avancé de « Un problème, une idée ? » déplie (`diagnostic-etat`) : la coche qui envoie ou non les incidents (`ChargeRegler`), les incidents gardés par sorte (`SorteDIncident` : son empreinte, et l'instant d'un rejet de DPAE ou de DSN, qui ne se regroupe pas ; son dernier, combien attendent), chacune ouverte sur ce qui part d'elle, mot pour mot (`ChargeCeQuiPart`, son `empreinte` et son `le`), le geste qui les efface, le nombre de paies de chaque année et le numéro du poste, tel qu'il part ; les charges des gestes de cet écran (`ChargeDuCeQuiPart`) | `routes::filet::CeQuiPart` ; `routes::filet::ChargeCeQuiPart` ; `routes::filet::ChargeRegler` ; `routes::filet::ChargeDuCeQuiPart` ; `routes::filet::SorteDIncident` | `routes/src/filet.rs` |
| ce que rend `incident-navigateur` : sa phrase, si l'incident s'est noté, s'il l'a été sur une ligne neuve (la seule qui fasse partir les incidents : la fenêtre la relit en sa forme, `Reponse::lire`) et son empreinte | `routes::filet::IncidentNote` | `routes/src/filet.rs` |
| un fichier choisi ou glissé depuis le poste, son nom et ses octets en base64 (une case `fichiers`, `catalogue::Forme::Fichiers`, en porte plusieurs) ; ceux d'`importation-deposer` se copient dans le dossier d'import, sa charge `ChargeDesPieces` | `routes::import::FichierDuPoste` | `routes/src/import.rs` |
| un geste dessiné en sa case, que changer fait partir sans boîte : une case à cocher, cochée ou non, la liste de sa seule case (« Pour » des rubriques), ou la case où l'on cherche (une liste de fiches), ou la couleur qu'on choisit (celle d'une compagnie, sur sa tuile) | `routes::imprevus::GesteEnCase` | `routes/src/imprevus.rs` |
| ce qui enregistre une case d'une fiche rendue hors de sa fiche (une ligne de « Pour démarrer », une carte) : `enregistrer-fiche`, la fiche et sa clé ; la case part dans ses `changements` | `EnregistrerLaCase` | `routes/src/redire.rs` |
| la case du taux qu'une majoration d'heures majore, que la route rend quand les lignes d'heures de la carte ont plusieurs taux, ou que le taux écrit n'est plus le leur (`engagement::ligne::taux_a_choisir`), et seulement alors (ses choix : ces taux) | `CaseDuTauxMajore` | `routes/src/mois.rs` |
| rubrique dont les heures sont déjà comptées par la ligne de travail qui les paie (les heures de nuit, les heures majorées) : rangée dans `heures_deja_comptees` de `rubriques-base.json` avec le texte qui le fonde, lue par un seul chemin (`Rubrique::heures_par_unite`, zéro heure par unité) ; ses lignes n'entrent dans aucun compte d'heures (déclarées, des annexes 8 et 10, du mois, du bulletin, la durée quotidienne) | `HeuresDejaComptees` | `droit/src/catalogue.rs` |
| rubrique de la rupture d'un contrat à durée indéterminée (préavis d'un licenciement, rupture conventionnelle, départ ou mise à la retraite ; l'indemnité de L. 1226-14) : rangée dans `ruptures_d_un_cdi` de `rubriques-base.json` avec le texte qui le fonde (C. trav. titre III du livre II, L. 1234-5, L. 1237-7, L. 1237-9, L. 1237-11 ; L. 1226-20), lue par un seul chemin (`Rubrique::hors_d_un_contrat_d_usage`) ; une de ses lignes se refuse sur un contrat d'usage (`engagement::lignes_d_un_contrat_d_usage`) | `RuptureDUnCdi` | `droit/src/catalogue.rs` |
| rubrique d'une prime ou d'une gratification de caractère annuel : rangée dans `primes_annuelles` de `rubriques-base.json` avec le texte qui le fonde (C. trav. R. 1234-4, 2°) : la « Gratification annuelle » (`gratification_annuelle`), lue par un seul chemin (`Rubrique::prime_annuelle`, le salaire de référence d'une indemnité de fin de contrat, `BrutDuMoisDeReference`) | `PrimeAnnuelle` | `droit/src/catalogue.rs` |
| pourquoi une ligne ne se paie pas sur un contrat d'usage : un texte (la rupture d'un CDI), ou ce que son calcul ne sait pas payer (une pièce du salarié au mois, le salaire d'un mois, des congés pris, ce qu'une absence ou un arrêt retire d'un salaire du mois) ; rendu par `Rubrique::hors_d_un_contrat_d_usage`, dit par le refus de la ligne, sur sa carte seule (`engagement::lignes_d_un_contrat_d_usage`) | `HorsDUnContratDUsage` | `droit/src/catalogue.rs` |
| rubrique qui paie une répétition (le cachet de répétition, le service de répétition) : rangée dans `repetitions` de `rubriques-base.json` avec le texte qui le fonde, lue par un seul chemin (`catalogue::travail_du_spectacle`) ; une rubrique de la compagnie n'en est jamais une | `PaieUneRepetition` | `droit/src/catalogue.rs` |
| rubrique du cachet de représentation (le cachet) : rangée dans `representations` de `rubriques-base.json` avec le texte qui le fonde, lue par un seul chemin (`catalogue::travail_du_spectacle`) ; une de ses lignes dit que le spectacle a été joué, et c'est elle que les grilles de cachets comparent et que leurs paliers comptent (`engagement::minima`) ; une rubrique de la compagnie n'en est jamais une | `CachetDeRepresentation` | `droit/src/catalogue.rs` |
| ce que le travail qu'une ligne paie fait du spectacle : le répéter (une rubrique de `repetitions`) ou le jouer (une rubrique de `representations`) ; rien pour toute autre (`catalogue::travail_du_spectacle`, par le code de la rubrique, la livraison lue une fois) ; la première représentation prévue d'un spectacle se dit pour un engagement qui le répète sans le jouer, quand aucun engagement validé et actif de la compagnie ne l'a joué avant lui (`engagement::premiere::se_dit_pour`) | `TravailDuSpectacle` | `droit/src/catalogue.rs` |
| cotisation du bulletin | `IdDeCotisation` | `droit/src/forme_bareme.rs` |
| famille d'une cotisation | `FamilleDeCotisation` | `droit/src/forme_bareme.rs` |
| regroupement de la comparaison (aussi ce que la table de lecture des bulletins dit qu'une ligne de cotisation imprimée est, lu à sa porte : `cotisations` de `bulletins-lecture-base.json`) | `RegroupementDeComparaison`, `TotalDuBulletin` | `engagement/src/ecarts.rs` |
| taux AT/MP (la ligne datée de la case : code risque, taux, depuis, provenance, notification ; le barème d'une année la porte, `Pile.taux_atmp`, et le refus d'un établissement à part, `Pile.taux_atmp_manque`. Ses formes, à leur porte : la notification d'une CARSAT, `envois::retours::TauxAtmpNotifie`, que la seule `routes::atmp::recue` fait ligne de la case ; ce qu'un scénario du banc annonce, `envois::organismes_simules::TauxAtmpAnnonce` ; la ligne d'un CTP qui prend le taux du barème, `droit::organismes::TauxAtDuBareme`, une forme de `organismes-base.json`) | `droit::fiche::TauxAtmp` | `droit/src/fiche.rs` |
| ce que dit la case du taux AT/MP du siège sur la fiche Employeur (sous elle, ce qui manque ; dans son « i », la ligne d'avant, celle en vigueur et celle à venir avec d'où elles viennent, le risque et où lire la notification ; la date qu'une ligne neuve propose) | `routes::atmp::DitDeLaCase` | `routes/src/atmp.rs` |
| origine du taux AT/MP comparé | `OrigineDuTauxAtmp` | `engagement/src/ecarts.rs` |
| mesure d'un écart de la comparaison (l'écart relatif d'une base ou d'un montant, notre taux et le leur, ou une cotisation d'un seul côté ; sa variante dit ce qui diffère) | `MesureDeLEcart` | `engagement/src/ecarts.rs` |
| ce qui diffère dans un écart de la comparaison (la base, un taux, un montant, une cotisation d'un seul côté) | `CeQuiDiffere` | `engagement/src/ecarts.rs` |
| écart connu d'un ancien logiciel (un taux qu'il a appliqué autrement que le texte, sur une cotisation et une part, une période, avec la source du taux du texte et l'explication pour la compagnie : une ligne de `ecarts-connus-base.json`), ce qu'il constate (le taux d'une part, un `CeQuiDiffere`, appliqué et du texte ; ou une cotisation que le bulletin imprime à tort et que le moteur ne calcule pas, avec son effet sur ce que la paie a cotisé : une déduction), et l'écart connu constaté sur une paie importée (ce que la compagnie et le salarié ont cotisé de plus ou de moins que le texte ; il est aussi sa note dans `journal/ecarts-connus.json`, sous l'empreinte de sa paie) | `EcartConnu`, `Constat`, `EffetSurLaPaie`, `EcartConnuConstate` | `engagement/src/ecarts_connus.rs` |
| taux appliqué par un ancien logiciel (la cotisation, la part du barème, le taux du texte et celui appliqué, que la pile d'une paie porte en mémoire pour refaire une paie importée qui retombe sur ses écarts connus) | `TauxApplique` | `droit/src/contexte.rs` |
| revue des paies importées pas encore comparées (les rapports à noter au journal des incidents, les paies qui ne sont plus à comparer, les écarts connus constatés : ce que `import::ecarts::noter` écrit) | `Revue` | `import/src/ecarts.rs` |
| registre des écarts d'import tel qu'il se lit (les paies comparées, les rapports notés, les écarts connus constatés : ce qu'il garde, ou illisible, un registre dont on ne sait rien, qui n'est pas un registre vide ; la carte d'une paie importée lit ainsi ses écarts connus) | `RegistreLu` | `import/src/ecarts.rs` |
| paie importée qui ne se compare pas (la sorte de sa raison, tirée de l'endroit et de la classe du refus, jamais de sa phrase, et le refus qui la dit ; la sorte fait le genre de son incident, sans aucune valeur du cas) | `NonComparee`, `SorteDeNonComparaison` | `engagement/src/ecarts.rs` |
| logiciel d'un bulletin importé | `LogicielDUnBulletin` | `engagement/src/importe.rs` |
| ce qui dit si le contrat écrit sur une version passée de l'engagement dit autre chose qu'aujourd'hui, article par article (la couche qui écrit l'avenant le dit à l'engagement, qui ne demande ni avenant vide ni contrat refait pour rien) | `AvenantModifie` | `engagement/src/etats.rs` |
| cotisation de la DSN | `CodeCotisation81` | `droit/src/code_cotisation.rs` |
| clé de totalisation | `CleDeTotalisation` | `droit/src/code_cotisation.rs` |
| assiette | `droit::assiette::Assiette` | `droit/src/assiette.rs` |
| barème | `droit::forme_bareme::Pile` | `droit/src/forme_bareme.rs` |
| barème d'une compagnie pour une année, par époques (entre deux jours où une valeur datée du socle commence, son `depuis`, celui d'un accord tel qu'il lie la compagnie, celui du SMIC, la pile est la même ; chacune se lit une fois, la première fois qu'un jour la demande, et un jour lit la sienne sans rien calculer ; gardé d'un geste à l'autre tant que ses variables ne changent pas, une entrée par compagnie et par année, `Contexte::epoques`) | `droit::contexte::EpoquesDuBareme` | `droit/src/contexte.rs` |
| variables du barème d'une compagnie pour une année (la compagnie, l'année, la fiche Employeur avec laquelle il s'empile, ses effectifs, le taux AT/MP qu'une pièce atteste, la surcouche de l'année), comparées entières : les mêmes variables font les mêmes époques | `droit::contexte::VariablesDuBareme` | `droit/src/contexte.rs` |
| valeur datée du barème livré (elle vaut depuis son `depuis`, ou le jour où l'accord qui la porte lie la compagnie, jusqu'à la suivante de sa liste ; une case du barème, ou une valeur à l'intérieur d'une case, est la liste des siennes ; sa `source` se lit dans son type ; distincte de la valeur datée d'une fiche, `droit::fiche::Datee`, qui garde l'illisible) | `droit::forme_bareme::Datee<T>` | `droit/src/forme_bareme.rs` |
| ce que le `Contexte` d'une compagnie a lu de son dossier (sa fiche Employeur datée, ses salariés, ses spectacles, ses effectifs, la surcouche de chaque année, et ce que chaque lecture a noté pour les affiches ; son catalogue des rubriques, `catalogues`, et ses copies, `regles` ; ses métiers créés, `metiers_crees`, le seul chemin dans un geste, que le calcul note là où il s'en sert, `CodeEmploi::metier`), lu une fois par geste par `mur::lu` et reçu tel quel par `Contexte::de`, qui n'ouvre aucun fichier | `droit::contexte::LuDeLaCompagnie` | `droit/src/contexte.rs` |
| limites de l'année du forfait mobilités durables (la sienne, et avec la prise en charge obligatoire de l'abonnement de transport ; CGI art. 81, 19° ter, b) | `droit::forme_bareme::ForfaitMobilitesDurables` | `droit/src/forme_bareme.rs` |
| barème kilométrique de l'administration fiscale (brochure IR, tableaux 5 à 7), une ligne par véhicule, puissance et électrique ou non, et une tranche de kilomètres de l'année avec sa formule | `droit::forme_bareme::BaremeKilometrique`, `LigneKilometrique`, `TrancheKilometrique` | `droit/src/forme_bareme.rs` |
| ce que le barème dit des salariés domiciliés hors de France : leur cotisation maladie par statut (CSS L131-9, D242-3), l'abattement de leurs salaires, la retenue d'un artiste (CGI 182 A bis), le seuil de 8 € (CGI 1671 A) | `droit::forme_bareme::NonResidents`, `RetenueDesArtistes` | `droit/src/forme_bareme.rs` |
| ce que le barème dit du forfait social sur les contributions de l'employeur aux garanties de prévoyance et de santé : son taux, le seuil d'effectif sous lequel il n'est pas dû (CSS L. 137-15 ; BOSS, protection sociale complémentaire, § 50 ; assiette générale, § 480), sa base 05 et sa cotisation 071, le CTP de sa régularisation (478) ; la pile de tout contrat en porte la cotisation (`bareme::bareme_forfait_social`), l'empilement dit si la compagnie le doit (`Pile::forfait_social_est_du`, `contexte`), la paie en porte alors la ligne et l'assiette (`Assiette::ForfaitSocial`) quand son salarié va à la CSG, et la DSN le déclare si et seulement si la paie porte l'assiette | `droit::forme_bareme::ForfaitSocial` | `droit/src/forme_bareme.rs` |
| la compagnie doit-elle le forfait social cette année (son effectif atteint le seuil, CSS L. 137-15) : seul l'empilement le pose, et une pile qui n'y est pas passée ne dit pas « non dû » (`Pile::forfait_social_est_du` remonte un défaut du logiciel) | `droit::forme_bareme::ForfaitSocialDu` | `droit/src/forme_bareme.rs` |
| la limite d'exclusion de l'assiette des contributions de l'employeur à la prévoyance et à la santé (CSS D. 242-1 ; BOSS, protection sociale complémentaire, § 170-180 : une part du plafond annuel, une part de la rémunération soumise, au plus une part du plafond), que le barème date ; ce qu'une paie validée y compte (ses contributions aux garanties collectives, au centime, `calcul::contributions_aux_garanties`, la seule définition, que la CSG et le forfait social lisent aussi ; la rémunération soumise sans l'excédent ; ce qu'elle a réintégré), écrit dans son apport à l'année quand elle se valide (`ApportALAnnee::prevoyance`) ; ce que les paies d'avant de l'année comptent, chacune son apport ou, pour un apport écrit avant qu'il le porte, sa page lue une fois, ou le refus qui la nomme (lu par `conges::prevoyance_des_mois_anterieurs`) ; ce qu'une paie a écrit, tel que la limite le lit (les lignes de chacune de ses parts, sa rémunération, ce qu'elle a réintégré : de quoi se compte son apport, une paie d'un contrat précédent du mois, une page d'avant) ; ce qu'une paie réintègre dans l'assiette des cotisations (`plafond::prevoyance_a_reintegrer`, écrit sur la paie : `Contenu::prevoyance_reintegree`) | `droit::forme_bareme::LimiteDeLaPrevoyance`, `droit::plafond::CumulDeLaPrevoyance`, `engagement::annee::ALaLimite`, `engagement::annee::EcritALaLimite` | `droit/src/forme_bareme.rs`, `droit/src/plafond.rs`, `engagement/src/annee.rs` |
| tranches mensuelles de la retenue à la source sur les salaires d'un non-résident (CGI 182 A, III), revues chaque année | `droit::forme_bareme::TranchesDeLaRetenue`, `TrancheDeLaRetenue` | `droit/src/forme_bareme.rs` |
| véhicule personnel d'un salarié tel que le barème kilométrique le lit (son genre, sa puissance, 100 % électrique ; fait d'une fiche qui le dit entier) | `droit::kilometrique::Vehicule` | `droit/src/kilometrique.rs` |
| kilomètres de l'année civile d'un salarié dans la compagnie, véhicule par véhicule (le barème d'une ligne se lit sur ceux de son véhicule) | `droit::kilometrique::KilometresDeLAnnee` | `droit/src/kilometrique.rs` |
| case sans valeur (une case exigée du barème livré, ou une valeur datée dans une case, dont aucune valeur n'a encore commencé au jour lu : le barème de ce jour ne se lit pas, et chaque calcul qui le lit ce jour-là refuse, en nommant la case et le jour ; un autre jour de l'année, et ce qui ne lit pas le barème, ne refusent pas) | `droit::contexte::SansValeur` | `droit/src/contexte.rs` |
| une case du barème livré, par son chemin dans `bareme.json` tel que sa lecture le rend (ce que nomme une case sans valeur) | `droit::contexte::CaseDuBareme` | `droit/src/contexte.rs` |
| socle lu (le barème livré, `logiciel/donnees/bareme.json`, une suite de valeurs datées par case, décodé à un jour, en une seule lecture stricte : sa pile, et tous les jours où la lecture a vu une valeur datée commencer, d'où se tirent les époques ; seul `lire_le_socle` le fait) | `droit::forme_bareme::SocleLu` | `droit/src/forme_bareme.rs` |
| table des usages, table des formats qu'une version de la norme DSN nomme (`norme-dsn-base.json`), rangées dans le programme ; un nom qu'il ne range pas ne se lit pas | `declarations::norme::TableDesUsages`, `declarations::norme::TableDesFormats` | `declarations/src/norme.rs` |
| ce que le logiciel ne livre pas pour calculer une paie (une case du barème sans valeur au jour de la paie, `SansValeur`, ou la couche de la convention de la compagnie, absente ou relevée sans être confirmée ; `Contexte::de_quoi_calculer` le rend à part, un refus partout ailleurs) | `droit::contexte::RienDeLivre` | `droit/src/contexte.rs` |
| emploi (un métier par son code ; sa fiche vient du catalogue ou de la nomenclature, `FicheDuMetier`, dont `FicheDuCatalogue` et `EmploiFt` sont les formes des fichiers ; les sept champs qu'il fait déclarer, `ChampsDuMetier` ; la PCS-ESE que la catégorie d'un niveau dit lui donne, `PcsDUneCategorie` ; un métier d'un déroulant, `MetierDuDeroulant`, une réponse) | `Metier` | `droit/src/emplois.rs` |
| emploi d'un engagement (ce qu'un engagement dit de l'emploi qu'il fait déclarer, chaque champ seulement quand il est dit : le métier de sa carte résolu sous ce que la carte écrit à la main, ou ce qu'un bulletin importé imprime, `PaieVersee.emploi_imprime` ; et le libellé lisible de son métier, que l'engagement résout ; le reste vient de la fiche, `emploi_de`, sauf quand il est entier, `EmploiEngagement.entier` : la carte sans métier choisi a écrit l'emploi que sa case « Métier » montrait, `engagement::emploi_montre`, et rien ne se relit de la fiche ; écrit à plat, ses sept champs et `entier`) | `EmploiEngagement` | `droit/src/emplois.rs` |
| emploi écrit (les six champs de l'emploi qu'une carte écrit à la main ou qu'un bulletin importé imprime, sans libellé lisible ; un emploi qui n'en dit aucun n'est pas écrit, sa case est vide, `EmploiEcrit::dit`. La carte le porte en une case, `engagement::saisie::Carte.emploi`, et un changement de la carte l'écrit entier, `{"case": "emploi", "valeur": {…}}` ; chacun de ses champs reste un champ de la carte, `saisie::Champ`, qu'un avenant change et retire seul ; l'import y pose l'emploi qu'un bulletin imprime, `EmploiEngagement.ecrit` ; la validation d'un contrat d'usage y pose, dans sa propre écriture, celui que la case « Métier » d'une carte sans métier choisi montre, avec son libellé, `Carte.emploi_affichage`, par un seul chemin, `engagement::emploi_montre` ; un contrat au mois lit la fiche de son salarié à chaque mois, et une carte validée avant lui la lit aussi, comme elle s'écrivait ; deux formes de la même carte ne comparent pas leur emploi, `stock::Saisie::emploi_comparable`) | `EmploiEcrit` | `droit/src/emplois.rs` |
| code d'un métier | `CodeEmploi` | `droit/src/emplois.rs` |
| code voisin d'un métier du catalogue que la nomenclature ne nomme pas (son code est propre au catalogue, `CAT-` et son nom) ou dont la table ART a fermé le code ; il déclare ce code ouvert de la nomenclature, et la carte le dit en gris | `CodeVoisin` | `droit/src/emplois.rs` |
| métier créé (copié d'un métier par la compagnie, puis modifié ; son fichier, `MetiersCrees`, une forme ; le code de la nomenclature qu'il fait déclarer, `code_declare` ; la même ligne, telle qu'un engagement l'a choisie, dans sa saisie : `Saisie::metiers_crees`) | `MetierCree` | `droit/src/emplois.rs` |
| métier figé (un métier tel que le calcul d'une paie l'a lu, écrit dans la fiche figée de chaque paie, `paies/AAAA-MM.json` : son code, le code qu'il fait déclarer, sa fiche du catalogue entière ou de la nomenclature ; une forme écrite chez les compagnies) | `MetierFige` | `droit/src/emplois.rs` |
| métier d'un contrat (celui que la carte choisit, ou celui que nomme le code déclaré de la fiche, lu au calcul et figé dans la paie écrite, ou absent d'une fiche écrite avant qu'il s'écrive ; écrit sous la clé `metier` de la fiche figée, `MetierEcrit`) | `MetierDuContrat` | `droit/src/fiche.rs` |
| cadre ou non, tel que la création d'un métier le dit | `Encadrement` | `droit/src/emplois.rs` |
| ce que la compagnie a dit de ses métiers, lu pour une lecture (cochés, décochés, créés ; un fichier qui ne se lit pas ne ferme rien, sa faute se dit) | `DitsDeLaCompagnie` | `routes/src/metiers.rs` |
| famille d'un métier | `FamilleDeMetier` | `droit/src/emplois.rs` |
| sorte DSN d'une rubrique | `SorteDsnDeRubrique` ; le `dsn_type` qui la porte : `DsnTypeDeRubrique` | `droit/src/catalogue.rs` |
| annexe du règlement d'assurance chômage (celle d'un métier ; aucune pour un emploi permanent du spectacle, `FicheDuCatalogue::annexe` vide, `Metier::emploi_permanent`) | `AnnexeChomage` | `droit/src/emplois.rs` |
| allocation journalière estimée d'un intermittent (annexes VIII et X, art. 14 et 16 : ses parties A, B et C, son plancher, le plafond, la borne qui la ramène, `Borne`) ; et ce qu'une allocation visée demande au salaire de référence | `Estimation` ; `Visee` | `droit/src/allocation.rs` |
| affiliation d'un intermittent à une fin de contrat (art. 3, art. 9 §1 a et b : sa position dans la fenêtre de 365 jours, allongée de 30 jours en 30 jours à la réadmission, les heures exigées, ce qui manque ; les valeurs de la réadmission, `Readmission`, et la limite du salaire de référence, `LimiteDuSalaire`, sont des formes de `allocation-intermittents.json`) ; et le jour butoir, le dernier où, sans contrat de plus, aucune ligne ne sort de la fenêtre (allongée comme à la fin de contrat, à la réadmission) | `Affiliation` ; `Butoir` | `droit/src/allocation.rs` |
| limite mensuelle d'un mois de la fenêtre des droits (annexe VIII, art. 3 §1 : 208 heures de travail, 250 quand le salarié a travaillé pour plusieurs employeurs au cours du mois ; annexe X, art. 3 §1 : 28 cachets ; les heures et les cachets d'un artiste ensemble, la conversion de 28 cachets, circulaire Unédic 2016-25 ; proratisées pour un mois que la période de référence ne couvre qu'en partie, les cachets à l'entier supérieur) : ce qu'un mois déclare et ses limites, `MoisCompte` (`Position::mois`), ce qui les dépasse étant travaillé, payé et déclaré, mais sans effet sur les droits ; l'employeur d'une ligne déclarée, tel qu'il compte pour la limite (celui que sa pièce dit, la compagnie qui ne connaît que ses paies, ou non dit), `EmployeurDeLaLigne` ; l'employeur qu'une pièce dit (son Siren, sinon sa raison sociale), `EmployeurDit` ; les employeurs d'un mois (un, plusieurs, deux Siren distincts, ou on ne sait pas : seule la limite d'un employeur est sûre, et se compte), `EmployeursDuMois` ; la forme livrée de la limite (`rubriques-base.json`, `annexes.limite_mensuelle`), `LimiteMensuelle` (`droit/src/catalogue.rs`) | `MoisCompte` ; `EmployeurDeLaLigne` ; `EmployeurDit` ; `EmployeursDuMois` ; `LimiteMensuelle` | `droit/src/cumul.rs`, `droit/src/catalogue.rs` |
| période indemnisée par la Sécurité sociale hors d'un contrat, dans le compte des droits d'un intermittent (annexes VIII et X, art. 3 §3 et §4, art. 11 §2) : sa nature (maladie entre deux contrats, affection de longue durée, congé maternité, congé paternité, adoption, accident du travail), la règle que suit chaque nature (cinq heures par jour, avec ou sans le salaire annuel de référence ; la période allongée ; rien sans droit déjà ouvert), la période dite et ce qu'elle compte dans une fenêtre (ses jours qu'aucune période d'avant ne compte déjà, ses heures, ceux qu'une période d'avant compte déjà) ; la forme livrée des cinq heures (`rubriques-base.json`, `annexes.jour_indemnise`) | `NatureDeLaPeriode` ; `RegleDeLaPeriode` ; `PeriodeIndemnisee` ; `CompteDeLaPeriode` ; `JourIndemnise` | `droit/src/cumul.rs`, `droit/src/catalogue.rs` |
| salaire annuel de référence (annexes VIII et X, art. 11 §2 : le salaire de référence ramené aux jours de la période hors les jours de congé maternité, d'adoption, d'ALD) | `SalaireAnnuel` | `droit/src/allocation.rs` |
| période saisie sur la page des droits (quoi, du, au), telle que la charge la dit avant qu'elle ne devienne une période indemnisée | `PeriodeDite` | `routes/src/accueil/droits_des_pieces.rs` |
| table livrée de l'allocation des intermittents, entière (`allocation-intermittents.json`) | `Allocation` | `droit/src/allocation.rs` |
| allocation journalière minimale des annexes VIII et X (art. 14) | `AjMinimale` | `droit/src/allocation.rs` |
| formule d'une annexe : ses seuils, ses parts, ses diviseurs, son plancher (art. 14) | `Formule` | `droit/src/allocation.rs` |
| plafond de l'allocation (art. 16 : une part de 1/365e de quatre plafonds annuels) | `PlafondDeLAllocation` | `droit/src/allocation.rs` |
| réadmission : les heures de plus par période de jours au-delà de la fenêtre (art. 9 §1 b) | `Readmission` | `droit/src/allocation.rs` |
| indemnité de congés que la caisse des Congés Spectacles verse au salarié : la part de la base congé déclarée, brute (Audiens, mode d'emploi de l'employeur) ; une forme de `allocation-intermittents.json`, que lit ce que coûte le travail à l'employeur | `IndemniteDeConges` | `droit/src/allocation.rs` |
| limite du salaire de référence : les plafonds d'une paie qu'il compte au plus (art. 11 §3, art. 49) | `LimiteDuSalaire` | `droit/src/allocation.rs` |
| activité reprise pendant l'indemnisation (art. 30) : les heures d'un cachet, le plafond du cumul, et par annexe les heures d'un jour de travail (aussi celles du salaire journalier moyen, art. 19), le coefficient, le seuil ; la participation de 0,93 % (art. 19) ; le délai d'attente (art. 22) ; la franchise de congés payés et celle de salaires (art. 21, 23 §2) ; la CSG et la CRDS sur l'allocation (circulaire Unédic 2026-06) : des formes de `allocation-intermittents.json`, que lisent l'année de chômage et les conseils | `ActivitesReprises`, `ActiviteReprise` ; `Participation` ; `DelaiDAttente` ; `FranchiseDeConges`, `FranchiseDeSalaires` ; `ContributionsSurLAllocation` | `droit/src/allocation.rs` |
| année d'indemnisation d'un intermittent, estimée mois par mois, du lendemain de la fin de contrat à sa date anniversaire (`annee`) : ce que l'ouverture lui donne, le travail d'un mois, l'allocation d'un jour payé (participation, CSG et CRDS), les franchises comptées, un mois (son activité, art. 30, et le plafond du cumul), l'année, et ce qui lui manque pour se compter entière ; le taux de CSG de la personne, une liste fermée | `OuvertureDesDroits` ; `TravailDuMois` ; `AllocationDuJour` ; `FranchiseComptee`, `FranchiseDeSalairesComptee` ; `ActiviteIndemnisee`, `PlafondDuCumul`, `MoisDeChomage` ; `AnneeDeChomage` ; `ManqueDeLAnnee` ; `TauxDeCsg` | `droit/src/annee_de_chomage.rs` |
| l'année de chômage telle que l'écran de `droits-des-pieces` la dit : sans aucun travail, ce que rapporte un jour de travail et ses exemples (chacun ce qu'il rapporte et son détail), l'année comme la dernière et ses barres, un calcul en lignes | `AnneeDite` ; `SansTravailDit` ; `CeQueRapporteUnJourDit`, `ExempleDit` ; `CommeLaDerniereDite`, `BarreDite` ; `CalculDit` | `routes/src/accueil/droits_des_pieces.rs` |
| ce que coûte une paie d'un intermittent, lu sur son bulletin (son brut, le total versé par l'employeur, R3243-1 14°, sinon le brut et les cotisations patronales imprimées ; son net ; la base de la caisse des Congés Spectacles) ; aucun pour une attestation employeur, une image ou une ligne prévue | `CoutDUnePaie` | `routes/src/accueil/droits_des_pieces.rs` |
| ce qu'une estimation de l'allocation garde pour se refaire à un autre salaire (les bruts des paies et leurs limites, les heures, le plafond, le salaire annuel de référence quand il s'applique, art. 11 §2) | `SalaireEstime` | `routes/src/accueil/droits_des_pieces.rs` |
| ce que coûte le travail à l'employeur, tel que l'écran de `droits-des-pieces` le dit sous « Avancé » : ce qu'il suppose, ses points (le même travail payé de moins en plus : le brut, ce que l'employeur verse, ce que la personne reçoit, l'écart, l'allocation, ce que 100 € de plus rapportent, la phrase de chaque graphique), ses repères (le coude, l'équilibre, le mur), ses graphiques (le coude, la balance, le prochain euro) | `CoutDuTravailDit`, `PointDuCout` ; `RepereDit`, `SorteDeRepere` ; `GraphiqueDuCout`, `SorteDeGraphique` | `routes/src/accueil/droits_des_pieces.rs` |
| table livrée de l'indemnité de maternité d'une intermittente, entière (`maternite-intermittents.json`) ; ses formes : les conditions d'ouverture d'une période (R. 313-3, 1° ; R. 313-7 ; arrêté du 4 mai 2017), les heures d'un cachet, les mois du gain, son diviseur, son maximum, son minimum et le minimum mensuel de la pension d'invalidité daté (arrêté du 22 décembre 1955), la durée du congé (L. 331-3) | `Maternite` ; `SeuilsDOuverture`, `HeuresDUnCachet`, `PeriodeDuGain`, `DiviseurDuGain`, `MaximumDuGain`, `MinimumDeLIndemnite`, `PensionMinimale`, `DureeDuConge` | `droit/src/maternite.rs` |
| indemnité de maternité d'une intermittente, estimée pour un congé (ce que le calcul dit : les conditions d'ouverture, le gain, la durée) ; une condition d'ouverture (sa période, courte ou longue ; ce qu'elle compte et ce qu'il y faut : cachets, heures ou salaire) ; le gain journalier (les paies retenues sous le plafond, le taux forfaitaire, le diviseur, le maximum, le minimum compté sur le trimestre civil précédent, l'indemnité par jour) ; ce qui manque au gain (les jours payés par France Travail, le plafond de l'année) | `IndemniteDeMaternite` ; `ConditionDOuverture`, `LongueurDOuverture`, `CompteDOuverture` ; `GainJournalier`, `PaieDuGain`, `MinimumRetenu` ; `ManqueDuGain` | `droit/src/maternite.rs` |
| « Mes indemnités de maternité », tel que l'écran de `droits-des-pieces` le dit, toujours, avant « Avancé » : son ancre, le titre, la case des jours payés par France Travail (son aide dit les mois de l'attestation ; absente sans calcul), la réponse, ce qui se dit dessous et « le calcul », replié ; la ligne sous la réponse qui y mène (sa question, son lien, l'ancre où il mène) | `MaterniteDite` ; `RenvoiDit` | `routes/src/accueil/droits_des_pieces.rs` |
| contrat prévu d'un intermittent, saisi pour un prévisionnel (la charge de `droits-des-pieces`) ; sa nature, une liste fermée (artiste, technicien, enseignement, formation) | `LignePrevue` ; `NatureDUneLigne` | `routes/src/accueil/droits_des_pieces.rs` |
| fin d'une ligne prévue ou d'une paie dite par vous tapée sans année, telle que `droits-des-pieces` la complète (la case, le rang envoyé, la partie, la date entière) | `DateCompletee` | `routes/src/accueil/droits_des_pieces.rs` |
| date de début du contrat d'une paie des pièces, que `droits-des-pieces` demande quand le plafond de la paie ne se connaît pas (une ligne prévue ne dit que sa fin) | `DebutDUnContrat` | `routes/src/accueil/droits_des_pieces.rs` |
| les annexes des paies d'un intermittent (l'annexe de base, les heures de chaque annexe dans les 12 mois, d'où chacune se lit) ; l'annexe qui s'applique, celle qui a le plus d'heures (annexes VIII et X, art. 65 §9), ou l'égalité | `AnnexesDesPaies` ; `AnnexeAppliquee` | `routes/src/accueil/droits_des_pieces.rs` |
| ce que le calcul des droits d'un intermittent donne à l'écran de `droits-des-pieces` (la réponse, la visée, l'annexe de base, le tableau des paies, ce qu'il y a à faire des pièces, les dates d'embauche demandées, le détail) ; la réponse elle-même, la même boîte dès l'ouverture (sans calcul, ce qu'il y a à faire et le seuil ; les heures, en vert quand elles sont là, ou ce qui manque, jusqu'à quand et la part faite ; l'allocation) ; l'allocation visée telle que l'écran la dit, et calculée (ce qu'il faudrait par cachet ou de l'heure, le brut visé de chaque paie) ; le détail du calcul, replié | `CalculDesDroits` ; `ReponseDite` ; `ViseeDite`, `ViseeCalculee` ; `DetailsDits` | `routes/src/accueil/droits_des_pieces.rs` |
| clé qui range les contrats des pièces d'un intermittent (l'employeur qu'elles disent, `droit::cumul::EmployeurDit`, ou la pièce seule) ; et le compte des pièces seules | `CleDEmployeur` ; `Seules` | `routes/src/accueil/droits_des_pieces.rs` |
| pièce d'un intermittent lue, avant son registre (de qui, chez quel employeur, son nom, sa naissance, le contrat qu'elle atteste, d'où vient son plafond) ; elle entre dans le registre de son employeur, `import::attestes::Atteste` (un contrat n'y entre pas : il se confronte au registre, et ne compte que si rien n'y dit son engagement), qui ne garde ni l'employeur, ni le nom de la pièce, ni le plafond | `Attestee` | `routes/src/accueil/droits_des_pieces.rs` |
| ce qu'une pièce d'un intermittent apporte au guichet : le contrat qu'atteste un bulletin, une AEM ou un certificat, que le registre de l'import prend ; ou ce qu'un contrat déposé imprime de sa paie (heures, cachets, brut, numéro d'objet), qui n'entre pas au registre et s'y confronte après les autres pièces | `PaieDeLaPiece` | `routes/src/accueil/droits_des_pieces.rs` |
| ce qui atteste déjà l'engagement d'une pièce écartée au guichet : une pièce de l'import (sa sorte, `engagement::importe::Attestation`) ou un contrat déposé | `DejaAtteste` | `routes/src/accueil/droits_des_pieces.rs` |
| d'où vient le plafond d'une paie des pièces (imprimé, calculé du contrat, à calculer du contrat d'un bulletin, ou inconnu d'une ligne prévue qui ne dit que sa fin) ; pourquoi il ne se connaît pas ; une paie dont le plafond ne se connaît pas, qui compte entière (sa plus basse limite possible, au-dessus de laquelle l'estimation la suppose non limitée) | `SourceDuPlafond` ; `PlafondInconnu` ; `PlafondSuppose` | `routes/src/accueil/droits_des_pieces.rs` |
| ce que la compagnie a déclaré pour les droits de ses intermittents : les lignes qui se comptent (`droit::cumul::Declare`) et celles qui ne se comptent pas ; une ligne qui ne se compte pas, son salarié, ses dates et pourquoi (sa pièce importée ne dit pas ses heures, ses cachets ou son brut ; son métier ne se lit pas ; son annexe ne se dit pas), que dit chaque lecteur qui rend un compte | `LignesDeclarees` ; `LigneNonComptee` | `engagement/src/cumul.rs` |
| paie d'un intermittent comptée depuis ses pièces ou un contrat prévu : ce que sa pièce dit (un compteur qu'elle tait reste vide), son employeur, d'où vient son plafond ; elle devient une ligne déclarée (`droit::cumul::Declare`) quand elle dit ce que la ligne demande | `PaieComptee` | `routes/src/accueil/droits_des_pieces.rs` |
| clé de grille des minima | `CleDeGrille` | `droit/src/minima.rs` |
| période des paliers d'une grille de cachets (le mois, trois mois) | `PeriodeDesPaliers` | `droit/src/minima.rs` |
| jauge de la salle qu'une grille de cachets vise, et celle des autres jauges qu'elle porte pour mémoire (`autres_jauges`) | `JaugeDeLaGrille` | `droit/src/minima.rs` |
| ce que la convention relève pour un métier (`metiers` de la table des minima : ses codes du catalogue, chaque annexe qui le nomme et le nom qu'elle lui donne, chaque rubrique qu'elle prévoit pour lui sous le nom qu'elle lui donne, ses minimums avec leur palier et ses règles sans montant, chacun avec son passage ; un minimum s'écrit à plat, `MinimumEcrit`, et dit ce qu'il paie, sa part comprise, par `MinimumDeLAnnexe::dit`) | `MetierDansLaConvention`, `MetierDansLAnnexe`, `RubriqueDeLAnnexe`, `MinimumDeLAnnexe`, `RegleDeLAnnexe` | `droit/src/minima.rs` |
| ce qu'une grille par niveau fixe à un niveau de la grille de fonctions (`techniciens` des clauses communes et d'une annexe : le nom que le texte donne au niveau, et ses rubriques dans la forme d'un relevé), ou une grille par classement d'une partie à un classement du catalogue (`Annexe::par_classement`, `emplois::Metier::cle_par_classement` : le groupe d'un emploi autre qu'artistique de la CCNEAC) ; ce que la convention fixe à un métier en est fait, annexe par annexe, avec ce que ses relevés nomment (`Convention::releve_du_metier` : la grille de l'annexe là où elle nomme la fonction, le niveau ou le classement, les clauses communes ailleurs) | `NiveauDeLaGrille` | `droit/src/minima.rs` |
| le palier d'un minimum relevé : ses bornes, et ce qu'elles comptent, que le relevé dit pour chaque minimum (`compte`) : les représentations du salarié dans le mois, les heures par semaine du contrat, ou ce que le logiciel ne compte pas (les journées de répétition du spectacle, les représentations prévues au contrat, une grille qui ne dit pas sur quelle période), et chacun de ces paliers peut alors valoir | `PalierDuMinimum`, `CeQueComptentLesPaliers` | `droit/src/minima.rs` |
| les bornes d'un palier, chacune avec sa grandeur (des cachets, des heures) et son sens : comprise (`de`, `jusqu_a`) ou stricte (`plus_de`) | `BornesDuPalier`, `BorneDuPalier`, `SensDeLaBorne` | `droit/src/minima.rs` |
| les heures par semaine du contrat d'un engagement, que lit un palier qui les compte : dites (la case « Heures par mois », lue par la seule lecture de la case, ramenée à la semaine par la seule conversion), ou non dites | `HeuresDuContrat` | `droit/src/minima.rs` |
| ce qu'un palier dit de ce que le salarié compte : il vaut, il ne vaut pas, ou il ne se compte pas (les heures d'un contrat qui ne les dit pas) | `SelonLePalier` | `droit/src/minima.rs` |
| ce que les minimums d'une rubrique disent pour ce que le salarié compte : le plus bas de ceux qui valent, aucun (le plus bas ne se sait pas), ou un palier qui ne se compte pas, et aucun taux ne se choisit | `LePlusBas` | `droit/src/minima.rs` |
| les heures par mois du contrat signé (S21.G00.40.013), la seule lecture de la case « Heures par mois » : la DSN, les congés et le palier d'un minimum ; vide ou nulle, elle se demande | `Nature::heures_par_mois_du_contrat` | `droit/src/natures.rs` |
| la seule conversion des heures par mois en heures par semaine : × 12 / 52, au centième ; L3242-1 pose ce rapport pour la durée légale, et c'est une INFÉRENCE qu'il vaille pour toute durée | `heures_par_semaine` | `droit/src/natures.rs` |
| le montant d'un minimum relevé (aucun : le texte nomme le cas sans montant qui se lise, `MinimumDeLAnnexe::montant` vide) : écrit pour le métier, ou repris de la répétition que l'annexe fixe à tous ses artistes, moins l'abattement qu'un texte permet sur lui, ou du palier d'une grille de cachets de l'annexe qui finit où il finit, ou de la part de ce palier qu'un texte fixe (« 75 % du cachet de base »), ou d'un montant que l'annexe fixe à plusieurs métiers sans palier (l'indemnité vestimentaire par costume fourni, le mensuel d'un échelon d'un groupe de la CCNEAC, `montants` de l'annexe), tel quel ou ramené à l'heure sur les heures du mois de la grille qui le date (`MontantRepris::a_l_heure`, `Convention::heures_mensuelles`), ou de la ligne d'une grille de salaires de la convention (`grilles`, une ligne par fonction de la 3252, qui ne vaut que pour la population de sa grille et qu'aux jours où la grille qui lie la compagnie a cette ligne, `Convention::grille_de_la_ligne` : une ligne que seule la base, ou seul un accord, porte est dans au moins une grille, `table`, et ne vaut pas, sans rien refuser, les autres jours ; elle prend les majorations de la grille qui valent pour le salarié, `Grille::valeurs_pour`), tel quel ou, d'une grille au mois, ramené à l'heure sur ses heures du mois (`LigneReprise`) (leur seule place, lue par le relevé comme par les autres métiers) ; une reprise se lit dans la grille qui lie la compagnie au jour de la paie (`grille_au` : la convention, ou l'accord de salaires qui la suit, chacun avec les montants de ses parties), et une convention qui a des accords ne relève que des montants repris (`table`) ; une convention sans accords cite à chaque rubrique son texte de salaires (`RubriqueDeLAnnexe::texte`, exigé par `table`) | `MontantDuMinimum`, `RepetitionReprise`, `MontantDeLaRepetition`, `CachetRepris`, `MontantRepris`, `MontantDeLAnnexe`, `LigneReprise` | `droit/src/minima.rs` |
| le tarif du barème qu'un minimum relevé reprend sans le recopier, un montant que le texte fixe « sur la base d'un minimum » et que ses accords datent à part de leurs grilles (la prime de feux de la CCNEAC) ; il se lit dans les tarifs du jour d'une paie ou d'une aide (`Tarifs`, `engagement::minima::tarifs_repris`) | `TarifRepris` | `droit/src/minima.rs` |
| la journée qu'un minimum relevé paie en plusieurs cachets ensemble, une rubrique par cachet (`journee` : « montant à verser sous la forme de 2 cachets ») : sa somme se compare un jour où la carte paie ces cachets-là (`JourneeEnCachets::paie`, `MetierDansLAnnexe::journee_pour`), et aucun d'eux seul | `JourneeEnCachets` | `droit/src/minima.rs` |
| un tarif que la convention fixe, par le nom de son champ du barème (`Tarifs::du`) : celui qu'une rubrique au taux vide prend (`engagement::AU_TARIF`), ou qu'un minimum reprend (`TarifRepris`) | `TarifDeLaConvention` | `droit/src/forme_bareme.rs` |
| l'abattement qu'un texte fixe à une catégorie de salariés sur toute la grille d'une partie (« stagiaires 1re année – 30 %/2e année – 15 % », CCNEAC, accord de salaires, art. 1.1.1) : écrit une fois, dans la partie (`Annexe::abattements`), à qui (`quoi`), ce que la fiche du salarié en dit (`si_salarie`, `SiSalarie`), son taux et son passage ; un minimum qui reprend un montant de la partie en est abattu pour un salarié de la catégorie, et pour lui seul (`Convention::abattement_pour`, `RubriqueDeLAnnexe::minimum_pour`) : l'avertissement le lit, l'aide le dit une fois sous les minimums, la fiche montre la case qu'il nomme (`engagement::minima::cases_du_metier`). La part d'un cachet (`CachetRepris::part`) et l'abattement d'une répétition (`RepetitionReprise::abattement`) s'écrivent sous chaque minimum et valent pour tous | `AbattementDUneCategorie` | `droit/src/minima.rs` |
| l'artiste stagiaire de la CCNEAC, de 1re ou de 2e année (la case `stagiaire_ccneac` de la fiche du salarié, une case du métier : seule une grille qui la nomme l'ouvre, `minima::ParLaGrille`) : ce que lit la condition d'un abattement (`SiSalarie`, `AbattementDUneCategorie`) | `droit::fiche::StagiaireCcneac` | `droit/src/fiche.rs` |
| l'échelon d'un emploi autre qu'artistique de la CCNEAC, de 1 à 12, que l'employeur attribue (X.4.1 ; la case `echelon_ccneac` de la fiche du salarié, une case du métier, que montre la fiche d'un salarié dont un minimum relevé l'attend, `engagement::minima::cases_du_metier`) : ce qu'attend un minimum d'un échelon (`MinimumDeLAnnexe::si_salarie`, `SiSalarie`) | `droit::fiche::EchelonCcneac` | `droit/src/fiche.rs` |
| ce que la fiche d'un salarié dit de ce qu'un minimum relevé attend d'elle (`MinimumDeLAnnexe::si_salarie` : `SiSalarie::dite`, oui, non, ou elle ne le dit pas) : ce par quoi un minimum peut valoir pour lui (`MinimumDeLAnnexe::peut_valoir`) ; une case vide, ou pas de fiche (une carte sans salarié, le plancher des cachets), laisse valoir chacun, et le plus bas se compare | `FicheLue` | `droit/src/minima.rs` |
| le salarié d'une paie ou d'une carte tel qu'un minimum le lit : les conditions d'une grille ou d'une majoration valent-elles pour lui (sa catégorie, les cases de sa fiche, son ancienneté) ; par lui une majoration de grille s'ajoute (`Grille::valeurs_pour`, seul calcul du montant d'une ligne de grille) et un abattement se retire ; sans lui (une carte sans salarié), le minimum entier | `SalarieLu` | `droit/src/minima.rs` |
| ce qu'un minimum lit du salarié d'une ligne : la convention du contrat et son métier, sa fiche, le spectacle et la fiche Employeur, la durée du contrat, le jour où son ancienneté se compte ; le seul chemin de ses conditions (`conditions`, le `SalarieLu` de l'avertissement, tiré de la paie, et de l'aide d'une ligne, tiré de la carte : `CeQueFixeAuMetier::salarie`) ; ce que `droit` ne voit pas (il ne prend pas à `engagement`) : `SalarieLu` n'est que la question que `droit` lui pose, et lui seul y répond, ce n'est pas un doublon | `SalarieDuMinimum` | `engagement/src/minima.rs` |
| ce que le salarié compte dans le mois, que les paliers d'un minimum relevé peuvent compter : ses représentations, sur ses cartes validées et la carte qu'on remplit, et les heures par semaine du contrat de cette carte ; et la population de cette carte (la face de paie de sa nature), la seule que vise un minimum qui reprend la ligne d'une grille | `CompteDuMois` | `droit/src/minima.rs` |
| la carte dont une ligne se compare à un minimum, telle que le compte du mois la lit : neuve, sa seule nature ; écrite, la carte | `CarteDuCompte` | `engagement/src/minima.rs` |
| une ligne de salaire qu'une pièce déposée imprime (un bulletin de la page des droits, un contrat de la relecture des contrats, sans compagnie) : la règle de sa rubrique et le prix d'une unité qu'elle imprime | `LigneImprimee` | `engagement/src/minima.rs` |
| ce qu'une paie d'une pièce déposée dit du minimum de sa convention (`minimum_d_une_piece`, par le chemin de l'aide : `minimum_aux_tarifs`) : chaque ligne comparée (`MinimumDUneLigne`), ce qui empêche d'en comparer une, et ce que le salarié compte dans le mois tel que la comparaison l'a lu (le `CompteDuMois` que la relecture des contrats passe à l'aide) | `MinimumDUnePiece` | `engagement/src/minima.rs` |
| une ligne d'une pièce déposée comparée au minimum de sa convention, telle qu'on la dit : une paie d'un bulletin sous le minimum sur la page des droits, une ligne de travail d'un contrat sous ou au minimum (route `relecture-des-contrats`) ; la phrase (ce qui a été payé et le minimum) et le lien vers l'article (ce que l'écran dit d'un `engagement::minima::MinimumDUneLigne`) ; une ligne d'une pièce déposée qui ne se compare pas, telle qu'elle part chez l'éditeur en incident (la convention lue, l'emploi imprimé, la rubrique, et la cause, un `engagement::minima::ManqueAuMinimum` ; rien de personnel) ; d'où viennent ces lignes (les bulletins de la page des droits, les contrats relus) : ce que l'incident nomme et ce que son résumé dit | `MinimumDit` ; `MinimumNonCompare` ; `PiecesComparees` | `routes/src/accueil/droits_des_pieces.rs` |
| ce qu'un contrat déposé imprime, tel que le seul lecteur de contrats le lit (`LecteurDeContrats`, table `contrats-lecture-base.json`, code du travail, art. L1242-12) : la marque d'un contrat (un de ses titres, et aucune mention que seul un bulletin imprime), l'employeur et son Siret, le numéro d'objet, le numéro de sécurité sociale du salarié (absent quand il ne l'imprime pas, sa faute quand il ne se lit pas), l'emploi tel qu'il s'imprime et, à côté, le métier qu'il nomme, la convention, le début et la fin, le travail (chaque ligne, primes comprises, et si elle se déclare en heures ou en cachets), le brut total ; chaque chose absente quand elle ne se lit pas ou se lit deux fois différemment | `ContratImprime` | `import/src/contrat_lu.rs` |
| une sorte de travail qu'un contrat imprime (« 3 cachets de représentation à 150,00 € ») : sa rubrique, sa quantité (ou ce qui empêche de la lire dans l'unité de la rubrique : des cachets à virgule, `ManqueAuMinimum::CachetsAVirgule`), son prix d'une unité quand il l'imprime, à la suite (« à 150,00 € ») ou ailleurs (« 150 € par cachet ») | `TravailImprime` | `import/src/contrat_lu.rs` |
| une ligne d'une pièce déposée comparée au minimum de sa convention : ce qu'elle paie d'une unité, le minimum, le métier dans l'annexe, les passages (`sous` : elle paie moins) | `MinimumDUneLigne` | `engagement/src/minima.rs` |
| ce qui empêche de comparer une paie d'un bulletin déposé à la grille de sa convention (la convention ne se lit pas ou n'a pas de grille, l'emploi ne nomme pas un métier ou la grille ne le relève pas, la rubrique hors de la grille, un palier qui ne se compte pas, un montant qui ne se lit pas, une ligne sans taux, une ligne de cachets à virgule) : la page n'en dit rien, l'éditeur le reçoit, sauf la rubrique hors de la grille et une grille d'après une paie d'avant 2026 (`va_a_l_editeur`) | `ManqueAuMinimum` | `engagement/src/minima.rs` |
| ce que la convention de la compagnie relève pour un métier pour une carte d'un mois, la partie que dit sa fiche Employeur, et la grille qui la lie ce mois-là, lue au même jour et par le même chemin que l'avertissement de minimum (`grille_du_mois`) (ce que lisent l'aide d'une ligne de paie, route `convention-du-metier`, et les rubriques qu'une carte propose en tête) ; ou, sans compagnie, ce que la convention d'un contrat déposé relève pour son métier, toutes ses annexes, au jour du contrat (`ce_que_fixe_la_convention_au_contrat`, route `relecture-des-contrats`, sous « Avancé ») | `CeQueFixeAuMetier` | `engagement/src/minima.rs` |
| pour qui se lisent un minimum, un tarif de la convention et le SMIC, par le même chemin : une compagnie (son contexte : sa configuration, sa fiche) ou un contrat déposé, sans compagnie (l'installation, sa convention et son jour : le socle livré et la couche de la convention, `droit::contexte::tarifs_conventionnels_livres`, `smic_livre_au`) | `LuPour` | `engagement/src/minima.rs` |
| un jour de la carte dont les cachets sont ceux d'une journée que la convention paie en plusieurs cachets ensemble (`droit::minima::JourneeEnCachets::paie`) : ses cachets et ce qu'ils paient ensemble, les lignes qui les paient, et le plus bas de ce que la convention permet pour eux ce jour-là, sur chaque partie qui vaut (`minimum_du_jour`, `plancher_du_jour`), ou qu'il ne se sait pas, ou ce qui empêche de lire un tarif (`journees_de_la_carte`, que l'avertissement de minimum lit) | `JourneeDeLaCarte` | `engagement/src/minima.rs` |
| catégorie dans la convention | `CategorieConventionnelle` | `droit/src/fiche.rs` |
| les cadres de direction d'une annexe de la convention : les fonctions d'une grille à un niveau que son texte nomme ainsi (3090, annexe I, titre V, art. 5.1), que le métier de l'engagement dit par son niveau, dans l'annexe que dit la fiche de l'entreprise (`clauses::profil`) | `droit::clauses::CadresDeDirection` | `droit/src/clauses.rs` |
| la catégorie d'un métier non cadre selon le texte de la convention de l'engagement (2642 IV.1, 3090 tableau des niveaux, 1285 XI.3.1), seule lecture que suivent le profil, le bulletin et la DSN 40.002 (`clauses::categorie_du_non_cadre`) | `droit::clauses::LectureDuNonCadre` | `droit/src/clauses.rs` |
| annexe de la convention 3090 ou 3252, celle de l'activité principale, que la fiche Employeur offre parmi les annexes de sa convention (`annexes` de la table des minima) | `AnnexeConvention` | `droit/src/fiche.rs` |
| partie d'une convention, par laquelle un relevé range ce qu'elle fixe à un métier et la clé de ses grilles (`Convention::annexes`, son nom et son passage dans `Annexe`) : une annexe de la 3090 (le code de la case de la fiche Employeur, `de_l_annexe`), un titre par personnel de la 1285, la grille d'un article de ses accords de salaires qui vaut pour plusieurs titres (l'art. 1.1.1, pour les artistes dramatiques et chorégraphiques), ou une grille de cet article pour une partie d'un personnel (un des quatre ensembles des musiciens de X.3.3, les chœurs ou les solistes de X.3.4), qu'aucune case ne dit ; un de ses relevés nomme-t-il un métier dans une partie (`Convention::nomme_dans` : l'artiste de cirque, `ARTISTES_DE_CIRQUE`, dont la date de paiement suit X.3.5.4) ; celle de la compagnie, quand la fiche la dit et que la convention l'a (`Convention::partie_de_l_entreprise`), et telle qu'une phrase la nomme (`Convention::partie_dite`) | `PartieDeLaConvention` | `droit/src/minima.rs` |
| texte d'une convention, tel que la base KALI de la DILA le livre et que la compagnie le garde (`config/conventions/<IDCC>.json`, que `moteur-atelier releve-conventions fichier` fabrique et que la route `convention` montre) : son plan dans l'ordre du texte reçu (les rubriques du conteneur, `RubriqueDuPlan` ; leurs textes, `TexteDuPlan` ; ce qu'ils portent, `ElementDuPlan` : une section, `SectionDuPlan`, ou un article), qui porte chacun de ses articles, toutes leurs versions, finies comprises, à sa place (le plan de la route `convention` montre ceux en vigueur, ceux finis dans les douze mois et l'article ouvert) : un lien du plan vers un article absent, un article hors du plan ne s'écrivent pas ; porte-t-il un article (`porte_un_article`, le seul chemin de la question) ; le texte que le logiciel envoie, pour les conventions qu'il envoie (`ENVOYEES` : la 1285 et la 3090), compressé dans ses données (`envoye_sous`, `logiciel/donnees/conventions/<IDCC>.json.gz`, le texte servi de la même version, qu'un test de structure tient égal), et qui se pose chez toute compagnie à chaque ouverture s'il y manque ou en diffère (`routes::convention::poser_le_texte_envoye`) | `droit::texte_de_convention::TexteDeLaConvention` ; un article : `ArticleDeLaConvention` | `droit/src/texte_de_convention.rs` |
| d'où vient le texte d'une convention (sa note `source`, une phrase lue à la porte en sa forme et recrite à l'identique) : l'archive globale de la base KALI lue, son nom et son jour, puis les livraisons lues après elle, combien et le jour de la dernière ; le jour de la dernière mise à jour du texte en vient (`mis_a_jour_le`), et non de sa fabrication (`fabrique_le`) | `droit::texte_de_convention::SourceDuTexte` ; l'archive : `ArchiveKali` ; les livraisons : `LivraisonsLues` | `droit/src/texte_de_convention.rs` |
| convention que le logiciel vise (une décision d'éditeur, `logiciel/donnees/conventions-visees.json`, dans l'ordre où l'accueil de puppetpaie.fr les montre) : son IDCC et son nom ; prise en charge quand le logiciel envoie son texte (`routes::convention::texte_envoye`), ce que la route `conventions-prises` rend | `droit::conventions_visees::ConventionVisee` | `droit/src/conventions_visees.rs` |
| article de convention que citent nos données (un identifiant KALIARTI écrit dans un fichier de `logiciel/donnees/`, `source` ou note) : l'article, sa convention (celle dont un texte servi le porte, `textes_servis`) et chaque endroit qui le cite (`CitationDeConvention` : le fichier, le pointeur JSON ou la ligne, ce que dit l'entrée qui le porte) ; le texte servi le garde quelle que soit sa fin, le passage de la semaine compare l'ancien et le neuf pour lui (`comparer` : les liens cassés, cités et absents du neuf, puis les articles cités qui changent), et le test `conventions_servies` le cherche dans le texte servi de sa convention | `ArticleCiteParNosDonnees` ; un endroit : `CitationDeConvention` ; ce que le passage a à traiter : `ComparaisonDesArticlesCites` ; le balayage d'un JSON qui les trouve, dans le socle (seul à lire le JSON brut) : `socle::forme::TexteDuJson` | `atelier/src/releve/texte_kali.rs`, `socle/src/forme.rs` |
| bloc du contenu d'un article d'une convention (ce que le XML de la DILA porte, et rien d'autre : un paragraphe, du texte hors de tout paragraphe, un tableau, une division) ; ses pièces, chacune nommée « de convention » (la fabrique de PDF et les exports ont leur `Alignement`, leur `Tableau`, leur `Morceau`) : un alinéa et ses lignes (`AlineaDeConvention`), un morceau de texte (`MorceauDeConvention`) et ses styles (`StyleDeConvention`), un alignement (`AlignementDeConvention`, `AlignementVerticalDeConvention`), un tableau (`TableauDeConvention`), sa rangée (`RangeeDeConvention`), sa case (`CaseDeConvention`, d'en-tête ou de donnée) et ce qu'elle porte (`ContenuDeCaseDeConvention`), une division (`DivisionDeConvention`). **Un tableau d'une convention n'est pas un `socle::ecran::TableauRendu`** : celui-ci a des colonnes fixes et des cellules déjà dites en un texte, quand le tableau reçu a des cases qui couvrent plusieurs colonnes ou rangées (`colspan`, `rowspan`), ses alignements, du texte en gras ou en exposant, et parfois un tableau dans une case ; le rendre en `TableauRendu` perdrait la forme reçue | `droit::texte_de_convention::BlocDuTexte` | `droit/src/texte_de_convention.rs` |
| où le texte d'une convention est servi et où il se pose dans la compagnie (l'adresse au tag de la version publiée de l'installation, `v<VERSION>`, dans le dépôt public, `routes::convention::adresse_servie` ; le dossier, `CONVENTIONS` ; le nom du fichier), que la route `convention` rend à chaque fois : la page de puppetpaie.fr qui montre une convention le prend et le pose ainsi, le logiciel n'en fait rien | `routes::convention::TexteServi` | `routes/src/convention.rs` |
| endroit dans le contenu d'un article d'une convention (le chemin, rang par rang, d'un bloc, d'une rangée ou d'une case : le passage que la route `convention` surligne, `surligner`, les mots qu'elle cherche, `surligner_les_mots`, et les cases d'un nombre, `nombres`) | `droit::texte_de_convention::EndroitDansLArticle` | `droit/src/texte_de_convention.rs` |
| statut | `droit::fiche::Statut` | `droit/src/fiche.rs` |
| colonne de la répartition de branche | `ColonneDeRepartition` | `droit/src/bareme.rs` |
| répartition de la tranche 1 | `RepartitionDeLaTrancheUne` | `droit/src/bareme.rs` |
| majoration de la caisse des congés | `MajorationCaisseConges` | `droit/src/forme_bareme.rs` |
| plafond de la base Congés Spectacles d'une convention (le montant journalier qu'un accord écrit pour des emplois qu'il nomme, C. trav. D. 7121-37 ; la case `plafond_conges_spectacles` de la fiche Employeur dit si l'accord lie la compagnie) | `PlafondCongesSpectacles` ; ses montants par emplois : `PlafondDesEmplois` | `droit/src/clauses.rs` |
| date d'un métier sur la liste de l'annexe 8 d'une convention (le jour où il y entre, ou le dernier jour où il y est ; la liste d'un contrat est celle de son premier jour) | `SurLaListe` | `droit/src/emplois.rs` |
| chômage du CDD d'usage hors des annexes (la section du barème qui paie au règlement général, à l'Urssaf, le CDDU d'un technicien que la liste de l'annexe 8 de sa convention ne nomme pas ; qui en relève : `caisse_conges::cddu_hors_des_annexes`) | `ChomageHorsDesAnnexes` | `droit/src/forme_bareme.rs` |
| catégorie du barème | `CategorieDuBareme` | `droit/src/forme_bareme.rs` |
| section d'un statut dans une nature du barème (`par_nature.<nature>.par_statut` : ce que la nature, écrite pour tous ses salariés, change pour un seul statut, ses rubriques et ses cotisations de la DSN modifiées, posé juste après elle, `bareme::bareme_du_statut_dans_la_nature` ; l'artiste en CDI y garde ses taux abattus de 30 %, arrêté du 24/01/1975, art. 1 ; une couche, la convention ou la compagnie, la change par la même forme, `NatureModifiee::par_statut`, fondue par `contexte::modifier_la_nature` ; un effet de seuil y porte, `Section::StatutDansLaNature`, écrit `{"statut_dans_la_nature": {"nature": …, "statut": …}}` : le FNAL de l'artiste en CDI à cinquante salariés) | `CoucheStatutDeLaNature` | `droit/src/forme_bareme.rs` |
| population d'une paie au bordereau (sous quels CTP ses cotisations de sécurité sociale se totalisent : l'artiste, quel que soit son contrat ; le permanent qui n'est pas artiste, au taux plein ; le technicien intermittent ; lue par `assiettes_ctp` et `assiette_declaree`, et nulle part ailleurs) | `declarations::dsn::PopulationDuBordereau` | `declarations/src/dsn.rs` |
| rôle d'un contrat d'organisme | `RoleDuContrat` | `droit/src/organismes.rs` |
| adhésion d'une cotisation (celle sous laquelle sa base 31 se déclare : le rôle du contrat d'un permanent, ou la clé d'un contrat ; le barème la nomme, `CotisationDsn::adhesion`, une contribution du mois porte la clé de la sienne ; elle se résout en référence, `Organismes::est_de`) | `AdhesionDeLaCotisation` | `droit/src/organismes.rs` |
| compagnie du bloc d'un contrat en DSN (sa fiche, les contributions du mois que son bloc 70 rattache, et le barème du mois là où la déclaration écrit le taux AT/MP ou la place d'une affiliation ; l'amorçage ne le lit pas) | `CompagnieDuContrat` | `declarations/src/dsn.rs` |
| barème que lit le bloc d'un contrat en DSN (celui du mois du contrat, et les places d'affiliation de chaque contrat de l'individu, au mois déclaré) | `BaremeDuContrat` | `declarations/src/dsn.rs` |
| barème que la déclaration donne au bloc d'un contrat (celui du mois, avec ses contributions du mois ; aucun dans un amorçage, qui ne rattache aucune contribution) | `BaremeDeLaDeclaration` | `declarations/src/dsn.rs` |
| contribution de branche | `ContributionDeBranche` | `droit/src/forme_bareme.rs` |
| niveau de garantie santé | `NiveauDeGarantie` | `droit/src/forme_bareme.rs` |
| organisation patronale | `OrganisationPatronale` | `droit/src/forme_bareme.rs` |
| catégorie de la DFS | `CategorieDfs` | `droit/src/forme_bareme.rs` |
| DFS d'un salarié (sa profession, son taux, ses lignes abattues, son plafond) | `DfsDuSalarie` | `engagement/src/calcul.rs` |
| cases qui disent si la DFS vaut pour un salarié (la profession et l'accord de sa fiche, l'option de l'employeur, son nom pour les refus) : tout ce que `deduction_forfaitaire` lit des fiches | `CasesDeLaDfs` | `engagement/src/calcul.rs` |
| déduction forfaitaire spécifique d'une paie (sa catégorie, sa profession, son taux, ses lignes abattues, ce qu'elle retient, les frais qu'elle réintègre, ce que l'année avait déjà déduit) | `DeductionForfaitaire` | `engagement/src/calcul.rs` |
| option de l'employeur pour la DFS (une case de sa fiche, une condition de la DFS d'un salarié) | `droit::fiche::OptionDfs` | `droit/src/fiche.rs` |
| premier mois de l'année des heures supplémentaires (une case des permanents de la fiche Employeur : vide, l'année civile ; un autre mois quand un accord collectif le fixe) | `droit::fiche::DebutAnneeHeuresSupplementaires` | `droit/src/fiche.rs` |
| commune d'un code postal dans la base officielle de La Poste (son code INSEE, son nom et son libellé d'acheminement, qu'une adresse écrit) : l'adresse la choisit dans la liste de son code postal, et la commune du siège ou d'un établissement dit son versement mobilité | `droit::communes::CommuneDeLaPoste` | `droit/src/communes.rs` |
| nom daté d'une commune (son nom, du jour où il commence au jour où le suivant commence) dans le code officiel géographique depuis 1943, codes extension compris : le lieu de naissance que dit le numéro de sécurité sociale, nommé au jour de la naissance | `droit::communes_de_naissance::CoupleDeCommune` | `droit/src/communes_de_naissance.rs` |
| les taux du versement mobilité d'une commune un jour donné (le versement mobilité, l'additionnel, le régional et rural ; chacun absent s'il n'est pas dû), lus dans la table de l'Urssaf livrée | `droit::mobilite::TauxDeLaCommune` | `droit/src/mobilite.rs` |
| sorte d'un versement mobilité (le versement mobilité, l'additionnel, le régional et rural : sa rubrique, son code de cotisation, ses CTP) | `droit::bareme::SorteDeMobilite` | `droit/src/bareme.rs` |
| un versement mobilité qu'une paie doit (sa sorte, son taux, la commune) | `droit::bareme::VersementDeMobilite` | `droit/src/bareme.rs` |
| ce que le barème porte au-delà d'un seuil d'effectif (les rubriques et les cotisations qu'il change, écrites comme une surcouche, chacune avec son texte ; le moteur les pose quand le seuil est franchi) | `droit::forme_bareme::AuDelaDuSeuil` | `droit/src/forme_bareme.rs` |
| jour du versement des salaires que la compagnie choisit (à la fin du mois, à la fin du contrat, un jour du mois, un jour du mois suivant ; les cases `date_de_versement_permanents` et `date_de_versement_intermittents` de la fiche Employeur l'écrivent dans sa forme, `droit::fiche::VersementEcrit` : un choix, `droit::fiche::QuandDuVersement`, et le numéro du jour pour les deux derniers) | `droit::versement::Versement` | `droit/src/versement.rs` |
| taux de PAS reçu (son taux, son type, son identifiant, l'instant de sa mise à disposition, la DSN mensuelle à laquelle il répond ; la case `taux_pas` de la fiche d'un salarié le porte, qui ne se saisit pas ; il se reçoit pour un salarié, la clé de sa fiche à côté ; la paie applique celui en vigueur, `taux_dgfip`. Ses formes, à leur porte : ce qu'un compte rendu de nature 94 dit, `envois::retours::ReleveTauxPas` ; ce qu'un scénario du banc annonce, `envois::organismes_simules::TauxPasAnnonce` ; la situation du taux d'un salarié, `Situation`) | `droit::pas::TauxRecu` | `droit/src/pas.rs` |
| prélèvement d'un versement (le taux appliqué, son type et son identifiant, l'abattement, le montant soumis, l'impôt prélevé : S21.G00.50.006 à .013, et la retenue d'un salarié domicilié hors de France, sa cotisation 077 ; ce que les pièces d'une paie importée en disent, sans abattement ni montant soumis, `engagement::importe::PasImporte`) | `droit::pas::Versement` | `droit/src/pas.rs` |
| ce que les paies d'un mois d'un salarié domicilié hors de France apportent à sa retenue : ses salaires (CGI 182 A) et ses rémunérations d'artiste (CGI 182 A bis) | `droit::pas::BaseDeLaRetenue` | `droit/src/pas.rs` |
| taux de PAS que la dernière DSN déposée d'un salarié dit (un taux transmis, qui se reçoit, ou un taux illisible, qui ne pose rien) | `compagnie::taux_pas::TauxDUneDsn` | `compagnie/src/taux_pas.rs` |
| réduction générale d'une paie (ce que le barème en écrit est une forme de sa section, `droit::forme_bareme::ParametresDeLaReduction`, et ses codes en DSN, `droit::forme_bareme::CodesDeLaReductionEnDsn`) | `droit::reduction::ReductionGenerale` | `droit/src/reduction.rs` |
| formule de la réduction générale | `FormuleDeReduction` | `droit/src/forme_bareme.rs` |
| identifiant d'une affiliation | `IdentifiantDAffiliation` | `droit/src/code_cotisation.rs` |
| place d'une affiliation dans le versement d'un individu | `PlaceDAffiliation` | `declarations/src/dsn.rs` |
| ayants droit d'une affiliation (le conjoint couvert ou non, le nombre d'enfants, lus une fois de `sante_svp`, `droit::bareme::ayants_droit`, que la cotisation santé compte et que la DSN déclare en 70.008, 70.011) | `AyantsDroit` | `droit/src/bareme.rs` |
| ordre de paiement (bloc S21.G00.20 : à qui, combien, pour quelle période, pour quand, et le crédit que sa somme due laisse, `documents::bordereau::Credit`. Ce qu'une somme due fait verser et laisse en crédit est un calcul, `documents::bordereau::AVerser` ; l'ordre en clair que la boîte du dépôt montre, `declarations::ordres_paiement::OrdreEnClair`, une réponse) | `OrdreDePaiement` | `declarations/src/dsn.rs` |
| versement déclaré (ce qu'une DSN partie a déclaré pour un contrat : ses rubriques écrites, ses nets, son brut, ses frais, son taux de PAS ; ce qu'une correction annule ; avec la paie et le bulletin qu'il annule, `DernierDeclare`. Ses formes : ce que la mensuelle écrit, `declarations::dsn::VersementEcrit` ; le bloc 50 d'une DSN lue, `declarations::dsn_lue::VersementLu`, et ce qu'il dit des nets et du prélèvement, `engagement::importe::Nets`, que la paie d'un contrat qu'il paie seul reprend, et que porte la paie versée d'un engagement importé, `PaieVersee.nets`) | `VersementDeclare` | `declarations/src/versement_declare.rs` |
| trace d'une DSN écrite (ce que le moteur a mis dans l'en-tête d'une DSN qu'il a fabriquée, mensuelle ou signalement : sa nature, son envoi, son type, son numéro d'ordre, le mois ou le jour de l'événement qu'elle déclare, sa date de constitution, son établissement ; rendue avec son texte par sa fabrication, `dsn::Fabriquee.trace`, et notée avec elle au journal des pièces écrites, `compagnie::pieces_ecrites::PieceNotee`. Le dépôt, l'ordre des dépôts, la refabrication et l'horloge la lisent par une seule fonction, `compagnie::pieces_ecrites::trace_de_la_dsn`, jamais en relisant le fichier par le lecteur des DSN venues d'ailleurs, `dsn_lue` ; seule cette fonction lit l'en-tête d'une DSN écrite avant que sa trace se note, ou d'une DSN posée à la main, sans rien écrire : sa trace s'écrit quand un geste la refait) | `declarations::dsn_ecrite::TraceDeLaDsn` | `declarations/src/dsn_ecrite.rs` |
| rang d'un fichier déposable d'un mois (la mensuelle, et une DPAE ; puis les signalements ; puis une DSN dont l'en-tête ne dit pas tout, qui ne part pas et n'est jamais « la DSN à déposer » du mois ; lu par `etapes::ordre_de_depot`, de la trace d'une DSN) | `RangDeDepot` | `routes/src/etapes.rs` |
| numéro d'un versement d'un individu dans une DSN | `NumeroDeVersement` | `declarations/src/dsn.rs` |
| rang d'un contrat sous l'individu dans une DSN | `RangDuContrat` | `declarations/src/dsn.rs` |
| établissement | son `Nic` | `droit/src/fiche.rs` |
| effectifs par année (les effectifs annuels A01 de la compagnie, et ce qui s'en lit : les seuils, le CSE, cinquante salariés) | `droit::contexte::EffectifsParAnnee` | `droit/src/contexte.rs` |
| contrat dans l'effectif (un contrat tel que L. 130-1 et R. 130-1 CSS le comptent : sa personne, ses dates, et la part qu'un jour du contrat compte, aucune quand il est exclu du décompte, un CDD de remplacement ou un dispositif de L. 1111-3 du code du travail, `ContratDansLEffectif::de` ; le temps de travail, la part entière ou le rapport des quotités d'un temps partiel, une référence nulle refusée ; la seule règle, `droit::effectif::effectif_du_mois`, `effectif_au_jour` et `effectif_annuel`, que lisent l'Urssaf simulée depuis les DSN et l'effectif repris) | `droit::effectif::ContratDansLEffectif`, `droit::effectif::TempsDansLEffectif` | `droit/src/effectif.rs` |
| provenance d'un effectif (d'où vient l'effectif écrit d'une année : l'Urssaf, un compte rendu 118 ; la compagnie, la route `effectif` ; les paies reprises d'un ancien logiciel, l'import ; ce que la route `effectif` dit après « d'après ») | `droit::contexte::ProvenanceDeLEffectif` | `droit/src/contexte.rs` |
| taxe sur les salaires (ce que le texte fixe pour une année : taux, majorations, seuils, franchise, décote, abattement) | `droit::forme_bareme::TaxeSurLesSalaires` | `droit/src/forme_bareme.rs` |
| taxe d'apprentissage en Alsace-Moselle (le taux unique, sans solde, d'un salarié d'un établissement du Bas-Rhin, du Haut-Rhin ou de la Moselle, C. trav. L. 6241-1-1, II ; la pile le pose sur la ligne du bulletin et la cotisation 130, `droit::bareme::bareme_taxe_apprentissage_en_zone`) | `droit::forme_bareme::TaxeApprentissageAlsaceMoselle` | `droit/src/forme_bareme.rs` |
| limite de l'abattement de la CSG (le nombre de plafonds de la paie sous lequel le brut est abattu de 1,75 %, CSS L. 136-2, I ; l'assiette qu'elle donne, `Pile::assiette_csg`, sur la part abattue que les assiettes plafonnées disent) | `droit::forme_bareme::LimiteDeLAbattementCsg` | `droit/src/forme_bareme.rs` |
| régularisation du plafond (les textes, que le barème cite : CSS R. 242-2, II ; BOSS § 290, 1220-1250 ; la règle est dans le moteur : toute paie qui n'est pas celle d'un artiste se régularise, permanent ou technicien intermittent, `droit::plafond::se_regularise`) | `droit::forme_bareme::RegularisationDuPlafond` | `droit/src/forme_bareme.rs` |
| tranches du plafond (les bornes des tranches d'une paie en nombre de plafonds, chacune avec son texte : la tranche 2 de la retraite complémentaire, ANI Agirc-Arrco art. 32 ; la tranche 2 de la prévoyance conventionnelle, CCNEAC XII.2 ; le chômage et l'AGS, règlement Unédic art. 49 ; l'Apec, Audiens) | `droit::forme_bareme::TranchesDuPlafond` | `droit/src/forme_bareme.rs` |
| limite des tranches journalières d'un intermittent (le plafond journalier par jour du contrat, « dans la limite du plafond mensuel » : Audiens 2026, absente en 2025 ; le plafond qui limite) | `droit::forme_bareme::LimiteDuPlafondJournalier`, `droit::forme_bareme::PlafondQuiLimite` | `droit/src/forme_bareme.rs` |
| jours sans rémunération d'une paie (les jours d'absence que l'employeur ne maintient pas, qui réduisent le plafond d'un permanent : CSS R. 242-2, I, al. 4 ; BOSS § 820-920 ; `engagement::conges::lignes_du_mois` les dit, l'engagement les porte, `Engagement::sans_remuneration`) | `droit::plafond::JoursSansRemuneration` | `droit/src/plafond.rs` |
| assiettes plafonnées d'une paie (celles qui se régularisent : tranches 1 et 2, T2 conventionnelle, T1 + T2, CET, part abattue de la CSG, `Regularisees` ; et le brut dans la limite des plafonds de l'Apec, `apec`, qui ne se régularise pas, comme l'assiette du chômage, `droit::plafond::chomage` ; le seul calcul, `droit::plafond::assiettes_plafonnees`, qui exige le plafonnement) | `droit::plafond::AssiettesPlafonnees`, `droit::plafond::Regularisees` | `droit/src/plafond.rs` |
| bascule de la contribution d'équilibre technique (la paie où la rémunération de l'année passe au-dessus de la somme de ses plafonds, ou repasse dessous : la CET de l'année devient due, ou se rend ; jugée par `BasculeDeLaCet::entre` sur l'année avant la paie et l'année jusqu'à elle, un mois découpé entre l'année avant sa première période et l'année après sa dernière, dite par un avis de la paie du mois, `calcul::avis_de_la_bascule`) ; l'année de part et d'autre d'une période qui se régularise ou dont la retraite se compte sur le plafond de l'année, interne au calcul | `droit::plafond::BasculeDeLaCet`, `engagement::calcul::AnneeDeLaPeriode` | `droit/src/plafond.rs`, `engagement/src/calcul.rs` |
| ce qui précède une paie dans l'année (un cumul par assiette régularisée, `CumulDeLAssiette` : la somme des rémunérations, des plafonds et des assiettes appliquées des seules paies qui portent l'assiette, depuis le 1er janvier ou l'embauche, tous contrats confondus, BOSS § 1230 ; lue par `conges::plafonds_des_mois_anterieurs` et les contrats précédents du mois ; pour la retraite complémentaire d'un intermittent, ses paies d'intermittent de l'année sous le plafond annuel, `AnneeAnterieure::sous_le_plafond_annuel`, lues par `conges::retraite_des_mois_anterieurs`) ; les rémunérations qu'une paie y compte (la base de calcul des cotisations, abattue sous DFS, pour les tranches ; le brut entier pour la part abattue de la CSG, § 290) ; les assiettes qu'une paie y porte (toutes pour une paie au mois ; la tranche 1 et la part abattue de la CSG pour un technicien intermittent) ; le plafonnement d'une paie (régularisé sur elle, ou par paie) | `droit::plafond::AnneeAnterieure`, `droit::plafond::CumulDeLAssiette`, `droit::plafond::RemunerationsRegularisees`, `droit::plafond::PorteesParLaPaie`, `droit::plafond::Plafonnement` | `droit/src/plafond.rs` |
| assujettissement à la taxe sur les salaires (ce que la compagnie déclare : sa TVA, la part de ses recettes soumise, la franchise, l'association de 1679 A) ; chacune de ses cases est une clé de sa forme, comme celles de toute fiche (la macro `cases!`) : celles que le régime montre (`RegimeTaxeSalaires::champs`) et celle qu'ouvre le choix « assujettie » | `droit::fiche::AssujettissementALaTaxe` | `droit/src/fiche.rs` |
| jugement d'un contrat pour la contribution CPF-CDD (il l'ouvre, il ne l'ouvre pas, ou le motif du CDD reste à dire, une case que la compagnie n'a pas dite et qui ne bloque le bloc S21.G00.44 que si aucun autre contrat de l'année n'ouvre la contribution ; un défaut ou une panne remonte, `cpf_cdd::juger` ; le bulletin, le nominatif et le bordereau lisent `ouvre_cpf_cdd`, qui refuse le motif à dire) | `droit::cpf_cdd::Jugement` | `droit/src/cpf_cdd.rs` |
| où se dit le motif d'un CDD qui manque, tel que le refus de la CPF-CDD le nomme (sur la carte d'un engagement d'ici, ou, d'un contrat repris, dans la ligne de sa nature de « Reprendre l'historique », `importation-nature`) | `droit::cpf_cdd::OuSeDitLeMotif` | `droit/src/cpf_cdd.rs` |
| genre d'un imprévu | `engagement::imprevus::GenreDImprevu` | `engagement/src/imprevus.rs` |
| maintien de salaire (ce qu'un texte, la loi ou la convention, garantit pour un arrêt, à l'ancienneté du salarié : sa base, sa carence, ses tranches, son plafond net, la subrogation que la convention donne) | `droit::maintien::MaintienDeSalaire` ; ses pièces : `Droit` (il est dû, ou pourquoi pas), `Tranche` (sa durée, `DureeDUneTranche`, et son taux), `Origine` (maladie, accident du travail, maladie professionnelle, trajet), `Base` (brut ou net), `droit::clauses::Subrogation` (la subrogation que la convention donne : à tout salarié) ; la ligne de paie du maintien est `engagement::ligne::Maintien`, une variante de `LignePaie` ; les sommes d'un mois, internes au calcul : `engagement::maintien::DuMois`, `AuNet`, `Reconstitution` ; ce que la reconstitution d'un maintien en net rend au calcul (son montant, son avis, les jours que son complement maintient) : `engagement::maintien::Reconstitue` | `droit/src/maintien.rs`, `droit/src/clauses.rs`, `engagement/src/ligne.rs`, `engagement/src/maintien.rs` |

**Le détail**

- **engagement** : ce qu'une compagnie engage d'un salarié, et ses calculs ; sa forme écrite est une forme.
- **contrat** : ce que l'engagement fait signer et déclare : son numéro et ses termes. `ContratEcrit`, `ContratParti`,
  `ContratLu`, `ContratAtteste`, `ContratDeclare`… sont des lectures, à ranger par origine ;
  `droit::organismes::Contrat` est un contrat d'organisme, à renommer.
- **acte d'un contrat parti** : ce qu'est une pièce partie à la signature qui n'est pas le contrat lui-même : un avenant,
  le contrat refait qui annule et remplace celui qui est parti ; aucun : le contrat. `avenant`, `remplace` : une liste
  du logiciel, qu'il écrit lui-même. Que portent un contrat parti, le détail d'un envoi à la signature, ce qui en
  revient, une signature attendue, une réponse relevée par courriel.
- **acte qu'une case exige** : un acte qui ne se fait pas sans une case de fiche (`exige_par` de `champs-base.json`), ou
  qu'elle sert sans le bloquer (`utile_pour`) : la DSN, la DPAE, le contrat, le bulletin, le certificat Congés
  Spectacles, toute paie, l'envoi par courriel. Une liste du logiciel, écrit `dsn`, `dpae`, `contrat`, `bulletin`,
  `certificat`, `paie`, `envoi`. Que portent une ligne et une case de `champs-base.json`, leur description, ce qu'une
  case sert (`Sert`), le refus d'un acte quand une fiche n'a pas ce qu'il exige (`refus_des_manques`). La sorte d'un
  envoi au journal (`documents::Acte`) est une autre notion.
- **marqueur** : un champ qu'un modèle de document cite (`{{employeur.siret}}`) ; aussi une clause d'un contrat parti.
  Une liste du logiciel : il s'écrit, se lit et se trie par son nom (`nom()`). Il est dans `droit` pour que la table des
  natures (`contrats-base.json`, ses mentions obligatoires) le lise à sa porte. Que portent une mention d'une nature, les
  valeurs d'un document, un modèle lu (`documents::marqueurs`), les clauses d'un contrat parti au journal des envois (`ContratParti.clauses`, rangées dans l'ordre de leurs
  noms) ; ce qu'un refus ou la liste des champs d'un modèle écrivent entre accolades reste leur texte.
- **modèle de contrat choisi** : un modèle de contrat propre à la compagnie, qu'une carte choisit (`modele_contrat`) ;
  aucun : le défaut de sa nature. `m` et un entier, gardé tel qu'écrit ; seul `IdDeModele::de` en fait un neuf (la copie
  d'une base, `routes::modeles_contrat`). Que portent la carte, le contrat écrit d'un engagement, un modèle spécial, le
  défaut d'une nature, les supprimés (`gabarits/contrats/modeles.json`), et les charges des routes de modèles, lues à
  leur porte. Le modèle du bulletin (« simplifié », « complet ») est une autre notion.
- **modèle du bulletin** : le bulletin que la compagnie remet, le simplifié (le modèle de l'arrêté du 25/02/2016, art.
  1, I) ou le complet (le même, suivi d'une page annexe) ; un choix de la fiche (`modele_bulletin`, écrit `simplifié`,
  `complet`), celui du salarié l'emportant ; sans choix, le simplifié, que l'arrêté donne
  (`documents::bulletin::modele_de_la_compagnie`, qui le cite). Que portent les fiches Employeur et Salarié, la charge
  et la réponse de la route de son bulletin d'exemple (`bulletin-modele-apercu`) ; l'adresse d'un aperçu l'écrit sans accent (`dans_l_adresse`).
- **catégorie d'un document** : une sorte de pièce du dossier d'un salarié : bulletins, contrats, contrats signés,
  certificats Congés Spectacles, attestations, documents de fin, fiche récapitulative. Une liste du logiciel, dans
  l'ordre où le dossier se lit : `TOUTES` ; écrite `bulletins`, `contrats-signes`… Que portent la charge du dossier, le
  dossier rendu, les catégories proposées, le dossier parti au journal des envois (`DetailDossier.categories`).
- **sorte d'une pièce produite** : ce que le moteur écrit dans les sorties d'un mois (et son `envoi/`), celles des
  exercices ou un dossier de salariés, dit au début du nom de son fichier (`Bulletin_`, `CertificatCS_`, `AER_`,
  `Contrat`, `Avenant`, `DPAE_`, `DSN_`, `Amorcage`, `SignalementArret_`, `Impression_`, `Signature_`, `Compta_`,
  `Dossiers_`, `Fiche_`…) ; déclarée avec son préfixe et son rangement, une ligne chacune (`sortes_de_pieces_produites!` :
  chaque sorte est dans `TOUTES`, une fois, par construction) ; une seule fonction écrit ce début (`prefixe`), une
  seule le relit (`du_nom`), une seule dit où elle se range (`rangement`), et aucun début n'en commence un autre. Ce
  n'est pas une catégorie du dossier : la DPAE, la DSN, l'amorçage n'en sont pas. Un fichier de travail, une pièce reçue
  d'un organisme (l'AER de France Travail, dans `retours/`, dont le nom commence aussi par `AER_`) et un fichier de
  l'ancien logiciel (`AEM_`) n'en sont pas.
- **pièce d'un mois** : une sorte qui se range dans un dossier d'un mois, ou une pièce gardée (le bulletin d'origine
  gardé à côté de son rectificatif, `BulletinGarde` : un `Bulletin` par son nom, qui ne part à personne et se range
  dans les sorties du mois) ; son dossier se dit sans condition (`PieceDuMois::dossier`), et une sorte hors d'un mois
  n'en est pas une (`SorteDePieceProduite::du_mois`). Que prennent l'écrivain et les lecteurs d'une pièce d'un mois
  (`envois::envoi::chemin_de_la_piece`, les pièces d'un envoi et d'une impression).
- **fichier que le journal nomme** : le fichier d'un dépôt, une pièce d'un envoi, dit par l'acte de sa ligne, jamais
  par son nom ni son extension seuls : celui d'un dépôt (DSN, signalement, amorçage, DPAE), quel que soit son nom, est
  dans les sorties du mois (`FichierDuJournal::Depose` : une pièce qu'un dépôt écrit, qui s'y range, ou un fichier
  que la compagnie a posé) ; une pièce d'un envoi, par sa sorte (`de_l_envoi`) ; son dossier, sans condition
  (`FichierDuJournal::dossier`). Le journal n'en garde que le nom : un fichier déposé hors des sorties de son mois ne
  s'y retrouve pas. Que lisent le fichier déposé (par les sorties du mois), une pièce partie
  (`depart::piece_partie`) et l'Historique.
- **rangement d'une pièce produite** : où elle se range : dans un dossier d'un mois (`DossierDuMois`), ou hors d'un
  mois (`DossierHorsDuMois`) ; dit par sa sorte (`SorteDePieceProduite::rangement`).
- **dossier hors d'un mois** : où se range une pièce produite d'aucun mois : les exercices (`sorties/exercices/`), les
  dossiers de salariés (`exports/dossiers/`), les réponses aux demandes de fiche (`sorties/fiches-salaries/`) ; leur
  chemin n'est écrit que par `DossierHorsDuMois::sous`.
- **dossier de travail** : un dossier de la compagnie où le moteur écrit ce qui n'est pas une pièce produite : les
  aperçus des modèles (`sorties/apercus/`), les états exportés (`exports/`), la régularisation de la CASC-SVP
  (`exports/casc-svp/`) ; leur chemin n'est écrit que par `DossierDeTravail::sous`.
- **dossier d'un mois** : les sorties d'un mois (`sorties/<mois>/` : ses archives, ses déclarations, les documents de
  fin de contrat, le bulletin gardé) ou leur envoi (`sorties/<mois>/envoi/` : ce que le moteur prépare pour les
  salariés, leurs pièces, le PDF qui les réunit pour l'imprimer, la preuve d'une signature). L'écrivain et les
  lecteurs d'une pièce le prennent d'elle (`PieceDuMois::dossier`) et le joignent par `sous`, ou sous la compagnie par
  `dans` ; son chemin relatif à la compagnie, `chemin`, est le seul à écrire `sorties/<mois>` (`DES_MOIS` : `sorties`,
  écrit une fois ; `des_mois` le joint). C'est le chemin qu'écrit une pièce ; elle s'y lit par les sorties du mois.
- **sorties d'un mois** : la porte de toute lecture d'une pièce d'un mois : en vrac sous `sorties/<mois>/` tant que son
  année est ouverte, dans l'archive de son exercice (`Exercice_AAAA.zip`, sous le même chemin relatif) dès qu'elle est
  close ; `config/exercices.json` le décide, et rien d'autre (`SortiesDuMois::du_mois`, qui lit aussi ce fichier :
  `lire_exercices`, `ecrire_exercices`). Elle rend la liste des pièces d'un dossier du mois (`noms`), leur présence
  (`existe`), leurs octets (`octets`), et, pour ce qui s'ouvre par un chemin (la fabrique PDF, le poste, la lecture
  d'une DSN), un fichier (`fichier` : la copie d'une pièce d'une année close va dans le dossier temporaire du
  système, et une copie identique déjà posée ne se réécrit pas) ; une pièce que `noms` a listée et qui ne se trouve pas
  est une erreur (`fichier_liste`, `octets_listes`) ; un nom seul se cherche dans l'envoi puis les sorties
  (`chercher`) ; un chemin rendu à la page est relatif à la compagnie (`rendu`, pour un fichier que la porte a donné)
  et s'ouvre par `a_ouvrir`, qui sert aussi au dépôt d'un fichier désigné par son chemin (`depots::resoudre`) ; les mois qui ont des sorties, en vrac ou archivées : `mois_des_sorties`. Toute écriture d'une pièce
  d'un mois passe aussi par elle (`ecrire`) : le geste reçoit le dossier des sorties du mois et y écrit comme dans un
  dossier ; dans une année close, c'est une copie du mois tirée de l'archive dans un dossier qui part vide, l'archive
  refermée avant le geste (ce qui y est ne se refait pas), et ce
  qu'il y écrit de neuf ou de changé entre dans l'archive, dont la note de clôture (octets, empreinte, nombre de
  fichiers) suit. Aucun lecteur ni écrivain ne joint `sorties/<mois>/` lui-même ; seule la clôture le retire. Une
  archive absente ne fait rien refuser : son année n'a plus de pièces. Une archive présente qui ne se lit pas ne ferme
  aucun écran (la liste des pièces et des mois la voit vide, `noms`, `existe`, `mois_des_sorties`) ; seul le geste qui
  prend une de ses pièces le dit (`octets`, `fichier`, `ecrire`).
- **exercices clos** : `config/exercices.json`, lu par sa forme (`lire_exercices`) et écrit par `ecrire_exercices` :
  chaque année close et sa clôture (quand, par qui, l'archive, sa taille, son empreinte, son nombre de fichiers, si
  elle a été forcée, les mois clos sans DSN acceptée), et les clôtures retirées par une réouverture. Il décide où sont
  les sorties d'un mois.
- **rubrique de l'Historique** : où un document du mois se range dans l'Historique : bulletins, certificats,
  attestations, contrats, DPAE, DSN, demandes de taux, AEM (l'ancien logiciel), autres pièces ; dans cet ordre, celui du
  type. Écrite par son libellé (« Bulletins de paie »…), que portent un document de `historique-mois` (`sorte`) et les
  pièces d'un message de l'aperçu d'un envoi ; dite d'une pièce produite par sa sorte, d'un fichier de l'ancien logiciel
  par `AEM_` (`rubrique_de`).
- **état d'export**, **format d'export**, **regroupement d'un état**, **logiciel du comptable**, **période d'export** :
  les listes du logiciel que les tables des exports livrent (`exports_tables.json`) : les états que la page propose
  (`livre-de-paie`…), leurs formats (les six des tableaux, `csv`… `json`, puis ceux des logiciels du comptable, `fec`…
  `pennylane`), leurs regroupements (`mois`, `organisme`, `salarie`, `spectacle`), les logiciels du comptable
  (`oxygene`… `autre`, chacun avec son format ; `FormatBorne` dit ceux dont la notice borne les zones), les périodes
  qu'un état propose (`annee`, `mois`, `toutes`). Chacune s'écrit, se lit et se trie par son texte ; une autre se refuse
  à sa lecture (les tables, la charge d'`exporter`, de `retenir-logiciel` et des libellés courts, `config/compta.json`).
  Que portent la demande d'un état (`etats_paie::Demande`), un tableau rendu, le livre de paie, les limites d'un format.
- **colonne d'un état** : une colonne d'un tableau exporté, la case d'une de ses lignes, et ce sous quoi le livre de
  paie nomme ses totaux et compte ce qu'un bulletin ne déclare pas. Déclarées une fois (`colonnes_des_etats!`) : sa clé
  écrite, ce qu'elle porte (`tableaux_export::Genre`), son en-tête, qu'un état peut titrer autrement. Une clé écrite
  peut porter deux notions (`mois`, `base`, `assiette`, `du`) : deux variantes, qu'aucun état ne pose ensemble ; un
  état nomme toujours sa colonne par sa variante.
- **code journal**, **numéro de compte**, **poste analytique** : les codes d'une écriture comptable que le plan
  comptable dit (`plan-comptable-base.json`, recouvert par `config/plan-comptable.json`) : le journal (`OD`), les comptes
  (du brut, du net, des frais, du prélèvement à la source, des retenues, des lignes, des tiers, de la provision de
  congés ; le sous-compte individuel qu'un modèle fait pour chaque salarié, `compte_du_salarie`), le poste analytique
  d'Oxygène (la zone CODAGE). Des clés du logiciel (`droit::cle_opaque!`), non vides, gardées telles que lues ; chaque
  logiciel du comptable borne leur largeur et leurs caractères à l'écriture (`plan_comptable::controler_plan`). Que
  portent le plan comptable et une ligne d'écriture (`ecritures_comptables::Ecriture`), ce que rend `export-compta`. Le
  modèle du sous-compte (`net.par_salarie`, « 421{code:03} ») n'est pas un compte ; le code analytique d'un spectacle
  (`sections`) est une autre notion.
- **code analytique d'un spectacle** : la section où l'export comptable ventile les salaires bruts d'un spectacle, une
  clé de la compagnie (`droit::cle_opaque!`, une saisie sans ses blancs de bord) : la case `code_analytique` de la fiche
  spectacle, les `sections` du plan comptable propre (titre → code ; un code vide n'en choisit pas), le code qu'un
  bulletin importé imprime, celui que l'export tire du titre (`etats_compta::codes_sections`).
- **formalité d'une DPAE** : ce que le certificat de conformité d'une DPAE dit fait : CERTIF, IMMA, MT, PMF5 (Format 120,
  I_CERTIF à I_PMF5). Une liste de la norme, que portent une ligne du certificat et la personne certifiée au journal des
  envois.
- **code retour d'une DPAE** : ce que le certificat de conformité dit de chaque DPAE (C_RETOUR_AR, positions 430-431 du
  Format 120) : 00 enregistrée, 98 déjà existante, 99 autre erreur, les codes d'anomalie. `codes_fermes!` sur l'onglet
  « Codes retour » du Format 120, avec son libellé mot pour mot, PDF p. 9-10. Un code hors de la liste, ou la zone à
  blanc, refuse le certificat ; que portent une ligne du certificat et la personne certifiée au journal des envois.
- **état d'une personne déclarée par DPAE** : ce que le certificat de conformité dit qu'elle est devenue : enregistrée
  sous son dossier (00 ou 99, avec R_DOSSIER), déjà existante (98), ou refusée (un autre code, ou un code qui enregistre
  sans dossier). Lu une fois, à la lecture du certificat (`lire_certificat`) ; chaque état porte le dossier que le
  certificat dit : l'enregistrée toujours, la déjà existante et la refusée quand il en dit un. Que portent une ligne du
  certificat, la personne certifiée au journal des envois, qui l'écrit par sa forme (`etat`), l'état d'une embauche déclarée (`EtatEmbauche::certifiee`).
- **dossier d'une DPAE** : la référence sous laquelle l'Urssaf enregistre une DPAE (R_DOSSIER, positions 425-429), lue
  dans le certificat sans ses blancs ; jamais vide (la zone à blanc : aucun). S'écrit tel quel ; que portent l'état
  d'une personne déclarée par DPAE et la personne certifiée au journal.
- **code retour du lot** : ce que le certificat de conformité dit du traitement du message (C_RET_AR_LOT, positions
  76-77) : 00 correct, 11, 15. `codes_fermes!`, avec son libellé ; un code hors de la liste refuse le certificat ; à
  blanc, aucun ; que porte une ligne du certificat (un lot autre que correct est une anomalie de la pièce).
- **lieu d'une obligation hors DSN** : où une obligation qu'un arrêt fait naître se fait soi-même : `courrier`,
  `net-entreprises`, `net-entreprises-ecran`, `net-entreprises-edi`. Une liste du logiciel, que portent les lieux
  d'`obligations-base.json` (`ou`), la charge d'`accident-declare` et d'`attestation-declare` (`depot`), l'obligation
  dite faite de la fiche de suivi.
- **origine du retour d'un contrat** : d'où vient la réponse à un contrat parti : un « Je signe » relevé par courriel ;
  aucune : la mention posée à la main. `courriel` : une liste du logiciel, que porte ce qui revient d'un contrat parti.
- **paie** : ce qui part avec le bulletin d'un mois ; `droit::natures::Paie` est une autre notion (la population), à
  renommer.
- **population** : la face de paie d'une nature : à l'activité (l'intermittent) ou au mois (le permanent). `Activite`,
  `Mensuelle`, écrits `activite`, `mensuelle` dans `contrats-base.json` (`paie`), et `intermittent`, `permanent` là où
  les fichiers livrés nomment la population (`natures::population`) : les sections `par_nature` du barème et de ses
  couches, la `nature` d'un effet de seuil, la section d'une nature (`bareme`), la `nature` d'une ligne du bordereau, la
  `population` d'une grille des minima (absente : toutes).
- **ligne de paie** : une ligne datée : cachet, heures, prime, frais ; une date de ligne, `DateDeLigne`.
- **salarié** : une personne que la compagnie emploie ; `SalarieDuContrat`, la fiche figée d'un contrat.
- **compagnie** : l'employeur et son installation.
- **spectacle** : une production. Il s'archive à la main (`activer-fiche`), ou se range de lui-même au geste
  `ouverture` après 24 mois sans engagement ni réactivation (ticket #621, `fiches::ranger_les_spectacles_endormis`),
  écrit comme à la main ; archivé ou non, c'est sa case `actif` (`ChampsSpectacle::archivee`).
- **fiche** : entreprise, salarié ou spectacle, datée ; `routes::catalogue::Fiche`, la fiche d'une route, est une autre
  notion, à renommer.
- **fiche nommée** : une fiche et ce qui la désigne : l'entreprise (le fichier entier, sans clé), un salarié ou un
  spectacle par la clé de sa fiche. `Entreprise`, `Salarie(IdSalarie)`, `Spectacle(IdSpectacle)`, que porte une fiche
  que l'import complète ou vise. La clé d'une sorte de fiche, `SorteDeFiche::Cle` (`()` pour l'entreprise), que portent
  l'écriture d'une fiche, sa charge (`enregistrer-fiche`, `activer-fiche`), la fiche que la configuration montre et ce
  que l'écriture rend.
- **fiche visée par l'import** : la fiche qu'une ligne de l'import vise : une fiche nommée (qui existe, ou que l'import
  vient d'écrire), ou la sorte d'une fiche encore à créer, sans clé. `Nommee(FicheNommee)`, `ACreer(NomDeFiche)` ;
  écrite en deux champs, `nom` et `cle` (`null` pour l'entreprise et une fiche à créer) ; que porte une fiche de la
  réponse de l'import (`FicheImportee`).
- **pièce d'où vient une valeur reprise** : la DSN, un bulletin, un certificat Congés Spectacles, une AEM ; écrite
  `dsn`, `bulletin`, `certificat`, `AEM` (`nom()`), « DSN » sur une carte d'un mois importé (`import::mois`), `DSN`,
  `AEM`, `certificats`, `bulletins` dans l'état de l'import (`routes::import`, une reprise). Que portent l'origine d'une
  valeur de la réponse (`Origine`), un numéro d'objet que la DSN déclare (`dsn_aem::ObjetDeclare`), d'où vient chaque
  montant d'une carte et la pièce qui y déclare la paie. Ce qui atteste un contrat (`engagement::importe::Attestation`)
  est une autre notion : un contrat de l'historique garde la sienne.
- **ce qui atteste un contrat ou complète une paie** : une pièce de cet import (`Piece(Source)`), ou l'historique déjà
  repris (`Historique`) ; écrit par son nom (`historique` pour l'historique). Que portent un contrat du registre des
  attestations (`import::attestes::Atteste`) et la paie qu'un bulletin complète (`EcartPaie.source`).
- **bloc du compte rendu d'un import** : les déclarations (les contrats d'une DSN), les bulletins, les certificats, les
  AEM en PDF ; que porte un contrat que l'import retient (`import::attestes::Retenu`).
- **d'où le calendrier tient un contrat passé** : un engagement du logiciel (`paie`) ou l'historique de l'ancien
  logiciel (`historique`) ; que porte un contrat de `contrats-passes` (`routes::mois`).
- **nature d'une AEM qui corrige** : complémentaire ou rectificative (sa case cochée) ; une telle AEM ne se reprend pas
  seule.
- **avertissement d'un bulletin lu** : ce qu'un bulletin lu signale sans être refusé : une incohérence (la page se
  contredit, le bulletin fait foi), un libellé absent de la table de lecture, une autre faute de lecture ; écrit par sa
  phrase (`texte`, « incohérent : … », « libellé inconnu : « … » »).
- **sorte d'un message à l'éditeur** : un incident de ce poste, ou un signalement que la compagnie lui a envoyé ; écrite
  `incident`, `signalement` (l'état de l'import, `canal`).
- **image de l'identité de la compagnie** : sa signature, son cachet (le tampon), son logo ; écrite `signature`,
  `cachet`, `logo` (le nom du fichier posé et de la charge) ; la largeur qu'un document en imprime
  (`largeur_imprimee`).
- **format d'une image posée** : PNG, JPEG ou SVG, reconnu à ses premiers octets (`FormatDImage::des_octets`, la seule
  reconnaissance) ; l'extension du fichier (`.png`, `.jpg`, `.svg`, et son nom sans point que rend `identite`) et son
  type MIME, dits par lui ; l'image posée se cherche dans ses formats (`FormatDImage::TOUS`).
- **allègement d'une image à sa pose** : garder l'original, ou l'alléger au poids visé (`fabrique_pdf::alleger::alleger`,
  le poids visé ne vaut que pour lui) ; écrit `garder`, `alleger`. Ce que chacune pèse dans chaque document est ce que
  la fabrique en écrit (`fabrique_pdf::alleger::poids_dans_un_document`).
- **source de la durée d'un préavis** : le motif de la rupture (aucun préavis), la loi (L1234-1), ou l'article de la
  convention ; dite par `DureeDuPreavis::qui`.
- **durée d'un préavis** : une durée qui se compte, en mois, avec sa source, l'une n'allant pas sans l'autre
  (`PreavisCompte.duree` ; aucune quand elle ne se compte pas, `PreavisCompte.pourquoi` le dit). Ses mois sont des mois de salaire,
  ce que paie son indemnité compensatrice : un `Coefficient` (la part du mois que sa ligne paie), de la loi
  (`permanents::preavis_mois`, des mois entiers ; zéro : le motif n'en ouvre pas), de la convention
  (`clauses::PreavisDit.mois`, une fraction quand elle le dit en jours, rendus en mois de trente jours,
  `Jours::en_mois_de_trente_jours`, au dix-millième), ou de la carte (`preavis_mois`) ; son terme ne se compte que de
  mois entiers (`Coefficient::en_mois_entiers`, qui dit sinon pourquoi : `socle::grandeurs::MoisNonEntiers`, une
  fraction, qui n'a pas de terme, ou hors du calendrier, qui se refuse).
- **fiche saisie** : la saisie d'une fiche est la fiche typée elle-même (`ChampsEntreprise`, `ChampsSalarie`,
  `ChampsSpectacle`), ses fautes à côté ; chaque case se nettoie et se type une fois, à l'entrée (`lire_cases`, la seule
  porte d'un formulaire ; `Changements::lire` pour `enregistrer-fiche`), et personne ne relit le texte tapé. La table
  (`declarations::champs`) la juge par ce trait : ce qu'une case écrit (`ecrite`), si elle est remplie (`dite` : zéro
  l'est, une case à cocher non cochée ne l'est pas, une structure l'est par une de ses cases).
- **faute d'une case saisie** : la case, le chemin sous elle dans une structure, la phrase de ce que son type refuse ;
  la case reste vide dans la fiche typée, la faute devient une anomalie non forçable (`champs::des_fautes`), dite avec
  toutes les autres. Une valeur saisie n'a pas d'autre forme : elle est sa case typée, ou cette faute. Celle d'une pièce
  importée (une valeur qu'elle porte hors du type de sa case) laisse la case vide dans la fiche proposée, et se
  redemande tant que la case reste vide ; la pièce ne se refuse pas pour elle.
- **fiche proposée** : la fiche que l'import propose, de l'entreprise, d'un salarié ou d'un spectacle, typée, lue des
  formes des pièces par la porte d'une fiche saisie (`import::proposee::de`, `lire_cases`) ; écrite à plat comme sa
  fiche. Que portent une fiche de la réponse de l'import (`FicheImportee.donnees`, ses cases sans ses notes), une fiche
  que l'import crée (`ACreer`, avec les fautes de ses pièces, qui se redisent après son écriture tant que leur case
  reste vide) ou complète (`ACompleter`).
- **note d'une fiche** : un texte qu'une fiche porte et qui n'est pas une case (d'où elle vient, le titre que l'import
  propose à un spectacle), nommée par `fiche!` seul ; que lisent l'import qui complète une fiche (`notes_dites`,
  `prendre_la_note`).
- **mémoire d'une fiche datée** : ce que le moteur garde d'une fiche pour lui seul, qui n'est ni une case ni une note
  (la section `memoires` de `fiche!`) : un champ facultatif de la fiche datée, écrit à plat dans son fichier, absent de
  la fiche à un jour, de la plate, des changements et des cases ; seul le moteur la pose (`SorteDeFiche::memoriser`, à
  la création, ou l'import), et seul celui qui l'a posée la lit. Aujourd'hui le matricule donné d'office
  (`matricule_d_office`), que lit `routes::importation::matricules`.
- **ce qu'une case écrit** : vide, un mot (un texte, un nombre écrit), oui ou non, une structure ; la valeur typée dans
  l'écriture de son fichier (`socle::ecriture::mot`), ce que lisent les règles de `champs-base.json` (`si`, `exige_si`,
  `avance`, la norme, la longueur).
- **valeur d'une case d'une fiche** : la valeur typée d'une case, écrite comme le fichier l'écrit ; que portent la boîte
  « Ce qui change » (`ChangementDit`) et l'historique d'une fiche.
- **liste lue élément par élément** : une liste d'une charge dont chaque élément se lit seul en sa forme, une faute ne
  faisant pas taire les suivants (`chacun`) ; les changements d'`enregistrer-fiche`.
- **clé d'échéance** : ce qui nomme une échéance des rappels d'un rappel à l'autre : une échéance de l'année
  (`quoi:AAAA`), la DSN d'un mois (`dsn:AAAA-MM`), les DPAE d'un jour (`dpae:AAAA-MM-JJ`), une obligation qui vise un
  salarié (`<quoi>:<salarié>:<jour>` : une fin de contrat, ce qu'un arrêt fait naître).
  `DeLAnnee { quoi: CleDAnnuelle, .. }`, `Dsn`, `Dpae`, `DuSalarie { quoi: QuoiDuSalarie, .. }` ; écrite par son texte,
  lue strictement par lui (`quoi` jusqu'au premier deux-points, le jour après le dernier), triée comme lui. Que portent
  une échéance et ce que les rappels en rendent, la charge et la réponse d'`echeance-faite`, les échéances cochées
  (`config/echeancier.json`).
- **échéance de l'année** : une échéance de calendrier : la `cle` d'une échéance d'`echeancier-base.json`, ou l'export
  comptable (une clé du logiciel). Une clé non vide, sans deux-points, écrite comme son texte ; celles que le moteur
  lit, `CLOTURE` (une clé de l'échéancier livré) et `EXPORT_COMPTA` (qui n'en est pas une), tenues par un test de
  structure.
- **genre d'une échéance** : ce qu'est une échéance des rappels : la DSN d'un mois, les DPAE d'un jour, une obligation
  due, une échéance de l'année. `Dsn`, `Dpae`, `Obligation`, `DeLAnnee(CleDAnnuelle)` ; écrit `dsn`, `dpae`,
  `obligation` ou la clé ; que porte une échéance, que les rappels rendent (`quoi`).
- **ce que vise l'échéance d'un salarié** : la fin de son contrat à signaler, une obligation qu'un arrêt fait naître, ou
  un arrêt dont ce qui est parti ne se lit pas (son rappel dit pourquoi, à la place de ses signalements, qu'on ne sait
  pas dus). `FinContrat` (écrit `fin-contrat`), `Obligation(CleDObligation)` (écrit son nom), `PartiIllisible` (écrit
  `parti-illisible`) ; le `quoi` d'une clé d'échéance `<quoi>:<salarié>:<jour>`.
- **étape d'une échéance** : où en est ce qu'elle rappelle : le mois d'une DSN (à saisir, à produire, à déposer, à
  corriger), ou l'état d'une obligation (`DUneObligation(EtatDObligation)`) ; écrite par son nom (`a_saisir`… ; celui
  de l'état), vide pour une échéance qui n'en a pas.
- **tournure d'une échéance** : ce qui précède son jour : « avant le » (le jour exclu : la DPAE, la DSN) ou « au plus
  tard le » (le jour inclus : la remise du contrat), dit « jusqu'au » sans l'année ; écrite dans aucun fichier, elle
  n'entre que dans les phrases que rend une échéance (`texte`, `court`).
- **origine d'un mois des états** : d'où viennent les paies d'un mois qu'un état exporte : la saisie, ou l'import seul
  (l'ancien logiciel l'a payé) ; écrite dans aucun fichier ; que porte `Periode.dispo`.
- **étape du dépôt d'une déclaration écrite** : la paie a changé depuis son écriture, ou l'état de son test
  (`envois::etats::EtatDuTest`) ; le geste d'une case qui dépose s'en choisit.
- **mode d'un envoi (test ou réel)** : réel (il engage) ou test (un dépôt de test, qui ne conserve rien). Que portent
  une ligne du journal, un dépôt (`envois::depot_acte::Depot`, `DepotFait`), les options d'une DSN, d'un signalement,
  d'un FCTU et d'une demande de taux (S10.G00.00.005), celui que la trace d'une DSN écrite note
  (`TraceDeLaDsn::envoi`), le mode qu'un fichier lu dit (`DsnLue::nature_envoi`,
  `envois::depot::mode_dpae`), un bilan, un rapport, un NEOReS et un compte rendu d'organisme complémentaire
  (`essai_reel`), le filtre du journal (`journal::filtrer`), la base d'un ordre de mensuelle
  (`dernier_ordre_des_mensuelles`). Il s'écrit `reel`, `test` (le journal, les charges et les réponses des routes, les
  retours lus) ; la DSN et les retours de la norme l'écrivent par son code `01`, `02` (S10.G00.00.005 :
  `droit::nature_declaration`, sa liste de la norme) ; l'indicateur d'une DPAE, `120`, `TST`.
- **mode de remise d'une pièce remise aux salariés** : comment un contrat (ou un avenant), ou les documents d'un mois
  (bulletin, certificat, attestation), sont partis : imprimés (remis en main propre) ou par courriel ; écrit `imprime`,
  `courriel`. Une ligne du journal des envois dit sa remise si elle en a une (`Ligne::remise` : une demande de
  signature, un envoi de documents : leur `remise`) ; une DSN, une DPAE, un dossier, une
  demande de fiche n'en ont pas, et la phrase d'un envoi (`resume`) dit leur acte (`mot_de_l_acte` : « envoyé »). Dit
  par une seule fonction, à sa place (`mot_de_la_remise`, `PlaceDeLaRemise`) : « imprimé », « envoyé »
  dans une phrase, « imprimé », « envoyé à la signature » dans le récit de ce qui est parti. `contrats_partis_par` ne lit
  que les lignes acceptées : un contrat parti sans remise notée est parti par un courriel coupé en route (sa ligne n'est
  pas acceptée, elle a servi le salarié), et se dit comme un courriel.
- **place où se dit la remise** : une phrase (la réponse d'une route, la phrase d'un envoi du journal) ou le récit de ce
  qui est parti (l'Historique du mois, les pièces d'un contrat) ; ce que `mot_de_la_remise` reçoit.
- **place du mois dans un contrat** : le seul mois du contrat, son premier (il se poursuit), son dernier (il a commencé
  avant) ou un mois du milieu, dite par l'engagement (`Engagement::place_du_mois`). Le premier fait imprimer le contrat et
  la DPAE ; le dernier, le bloc 62 et le certificat Congés Spectacles ; hors du seul mois, le contrat est « à cheval ».
  Écrite `seul`, `premier`, `dernier`, `milieu` (`place`), dans la forme canonique d'un engagement et ce que rendent la
  paie d'un mois et la carte d'un engagement.
- **ce que la DSN sait d'un contrat** : rien encore (« infra DSN mensuelle », fiche net-entreprises 1741 : il commence
  dans le mois déclaré : une hypothèse, la paie du moteur se fermant au mois civil, que la fiche 1741 ne dit pas
  « calendaire ») ou déjà déclaré (il a commencé avant : la DSN de son premier mois l'a porté). Décidé au seul
  calendrier, sur le début du contrat et le mois de l'engagement (`ConnuDeLaDsn::du_contrat`), que lisent la mensuelle,
  sa correction, le FCTU, les attestations attendues, la liste des fins et la carte : ce que le moteur a écrit hier se
  redécide aujourd'hui de la même façon, sans relire ce qui est parti ; une correction d'une fin redit donc le choix
  « précédemment transmis » (fiche 1902). Le premier ouvre le circuit dérogatoire d'un CDDU
  (`Nature::circuit_derogatoire_pour`) ; il ne s'écrit dans aucun fichier.
- **une fin à signaler** : lue (son salarié et son contrat dits : son obligation, ce qui manque pour la signaler) ou
  sur une carte validée qui ne se lit plus (son contrat finit avant de commencer, son salarié n'est plus dit) : celle-ci
  ne dit que quoi corriger et où, reste listée seule, et ne ferme ni la liste, ni les rappels, ni l'horloge. Écrite
  `lue`, `a_corriger` (`lecture`) dans la réponse de `fins-de-contrat`.
- **début d'un contrat au mois d'une étape** : ce mois-ci (l'embauche : la DPAE, le contrat à signer) ou avant ; ce
  qu'en sait un engagement à compléter, dont la fin n'est pas sûre, et qu'un engagement complet tire de sa place.
  Écrit `ce_mois`, `avant` (`debut`), dans la carte d'un engagement à compléter.
- **case** : un champ d'une fiche ; `engagement::ligne::Case` (un `Option<Decimal>`) est mal nommé.
- **rubrique** : une ligne du catalogue de paie ; `droit::catalogue::Rubrique` est sa définition. Son code,
  `CodeDeRubrique` (`droit/src/catalogue.rs`), que portent une ligne de paie (`engagement::ligne`), une ligne du brut
  (`LigneBrut.code`), une prime saisie, une ligne imprimée d'un bulletin importé ; un code que le moteur compose sans
  jamais le reconnaître est une constante (`CodeDeRubrique::du_moteur`).
- **règle d'une rubrique** : la rubrique dont une ligne suit la règle : l'originale pour une copie de la compagnie
  (« la copie se paie et se déclare exactement comme l'originale, seul son nom change »), elle-même sinon :
  `RegleDeRubrique` (`droit/src/catalogue.rs`). Seule elle se compare à une rubrique que le moteur reconnaît (les
  constantes `CACHET`, `HEURE`, `REPAS`…, ce qu'une convention cite dans `minima`, les frais d'une profession au
  barème `frais_hors_assiette`, les retenues du plan comptable) ; d'une ligne, on ne l'obtient que par les copies de
  la compagnie, `Regles` (que le calcul lit dans ce que le mur a lu, `LuDeLaCompagnie::regles`, de la lecture de son catalogue ; sans compagnie, `Catalogues::regles`), ou par sa rubrique au catalogue
  (`Rubrique::regle`).
- **unité d'une rubrique** : ce que la quantité d'une ligne compte : cachet, heure, jour, semaine, mois, service,
  forfait, pourcentage (`rubriques-base.json`). Que portent la rubrique, ses cases `unite`, `plafond` et `aem`, une ligne du brut (`LigneBrut`,
  sa forme écrite), une ligne de rémunération d'un mois, une grille des minima (`droit::minima::Grille::unite`, ce que
  sa valeur paie).
- **sens d'une rubrique** : ce que sa ligne fait au brut, l'ajouter ou l'en retirer : `Plus`, `Moins`, écrits `+`, `-`
  (`sens` de `rubriques-base.json`) ; `signe()` donne 1 ou -1. Que portent la rubrique, sa case, la rubrique rendue à la
  page.
- **ce qu'une rubrique compte pour les droits** : les heures et le montant (`droits_et_montant`), ou les heures pour
  l'ouverture des droits seulement (`ouverture_des_droits`, l'enseignement de l'annexe X). Une liste du logiciel ; que
  portent la rubrique, sa case, la rubrique rendue.
- **case qu'une rubrique fait saisir** : une case de la ligne d'une rubrique (`saisie` de `rubriques-base.json`) :
  `quantite`, `taux`, `heures`, `jours`, `base`, `taux_majoration`, `montant`, `genre`. Une liste du logiciel ; la
  forme d'une ligne s'en déduit (`engagement::ligne::FormeSaisie::de`). Que portent la rubrique, sa case, la rubrique
  rendue.
- **origine d'une rubrique** : livrée (`base`) ou propre à la compagnie (`compagnie`) ; le catalogue la pose à sa
  construction, la rubrique rendue l'écrit.
- **cotisation du bulletin** : une ligne de cotisation du barème (`rubriques_bulletin`), par sa clé : `maladie`,
  `retraite_t1`. Que nomment les modifications d'une couche, `rubriques_retirees`, `apres`, `du_corps`, les `lignes`
  d'une cotisation DSN ou d'une contribution, `rubriques_abattues` de la DFS et les rubriques d'une DFS calculée ; une
  clé que le moteur nomme est une constante (`MUTUELLE`, `RETRAITE_T1`…). À unifier : `LigneCotisation.id` et ce qui la
  relit, en `String`. Ce n'est ni une rubrique du catalogue, ni une cotisation de la DSN.
- **famille d'une cotisation** : la famille sous laquelle le bulletin range une cotisation (arrêté du 25/02/2016 :
  `RETRAITE`, `SANTÉ`, `ASSURANCE CHÔMAGE`…). Une clé du logiciel (`droit::cle_opaque!`), gardée telle que lue : le
  barème écrit l'AT/MP avec un tiret court ou un tiret long. La table de lecture des bulletins (`familles`) écrit chaque
  famille comme le barème l'écrit (l'AT/MP avec le tiret long, celui du corps du socle), et celles que le barème n'a pas
  comme l'arrêté les nomme (`COTISATIONS ET CONTRIBUTIONS SOCIALES FACULTATIVES`, `EXONÉRATIONS ET ALLÈGEMENTS DE
  COTISATIONS`) ; elle les lit dans ce type (`import::bulletin_lu`). Celles que le moteur lit ou pose,
  `FAMILLE_RETRAITE`, `FAMILLE_ALLEGEMENTS`, `FAMILLE_CONGES_SPECTACLES`. Que portent une rubrique du barème, sa
  modification par une couche, une contribution conventionnelle, une ligne de cotisation calculée et sa forme écrite,
  une ligne qu'un bulletin importé imprime (`bulletin_lu::Cotisation.famille`), une ligne de cotisation d'une paie
  importée, le rang d'une famille que le bulletin ne range pas.
- **regroupement de la comparaison** : ce que la comparaison d'un bulletin importé au calcul nomme, au grain où un
  bulletin l'imprime : une cotisation du barème (`Cotisation(IdDeCotisation)`), les contributions que l'employeur paie
  seul (`autres`), celles de la convention (`convention`), les tranches de l'Apec (`apec`), ou un total du bulletin
  (`Total(TotalDuBulletin)` : `cotisations_salariales`, `cotisations_patronales`, `net_social`, `net_imposable`).
  Écrit par son texte, trié comme lui ; la clé de `cotisations` de la table de lecture des bulletins. Que portent un
  écart, la ligne de cotisation qu'un bulletin imprime (`importe::CotisationImprimee.cotisation` : la cotisation d'une
  paie validée, la cotisation ou le regroupement d'une paie importée), l'incident d'un écart d'import, et les `regroupements` du plan comptable (`autres`, `convention`, `apec` seuls, à
  part des `lignes`, qui ne prennent que des cotisations).
- **origine du taux AT/MP comparé** : d'où vient le taux AT/MP du calcul d'une comparaison : la compagnie, ou le
  bulletin importé (l'AT/MP n'est alors pas comparé). Une liste du logiciel, écrite `compagnie`, `bulletin`.
- **logiciel d'un bulletin importé** : le logiciel de paie qu'un bulletin importé est reconnu avoir fait, à sa signature
  (une clé de `logiciels` de `bulletins-lecture-base.json`). Une clé du logiciel (`droit::cle_opaque!`) ; aucun : un
  autre. Que portent un bulletin lu, le bulletin d'une paie versée, ce qu'une page dit d'elle-même dans le compte rendu
  de l'import, une comparaison ; l'incident d'un écart d'import l'écrit « autre » quand il n'y en a pas
  (`import::ecarts::LogicielDuRapport`, une écriture).
- **cotisation de la DSN** : une ligne du bloc 81, par son code S21.G00.81.001. Que portent `cotisations_dsn` (`code81`,
  `apres`), `cotisations_dsn_retirees`, `du_corps`, les codes de la réduction générale, la CET patronale d'une version
  de la norme ; une couche la nomme par son code et, quand plusieurs le partagent, son affectation (`059:203`) ou la
  base 78 qui la porte (`131/43`, le 131 de la tranche 1 d'un intermittent) : `CleDeCotisationDsn` (même fichier).
- **clé de totalisation** : le versement (bloc S21.G00.20) dont le montant (20.005) compte une cotisation de la DSN : son
  code 81.001 et, quand ce code va à deux versements, qui le recouvre, écrits `code` ou `code:recouvreur`
  (`018:urssaf`, `018:chomage`, `040:urssaf`) ; une cotisation que le barème ne clé pas se totalise sous son code. Son
  recouvreur, `Recouvreur`. Que portent les `codes81` d'un versement de `organismes-base.json`, `cle_total` d'une
  cotisation DSN du barème, `cle_total_urssaf` et `cle_total_chomage` de la réduction générale, les totaux des
  versements de la DSN.
- **assiette** : ce sur quoi une cotisation se calcule.
- **barème** : les taux d'un jour, en trois étages.
- **case sans valeur** : une case exigée du barème livré dont aucune valeur n'a encore commencé au jour lu
  (`SansValeur`) ; le barème de ce jour ne se lit pas, et chaque calcul qui le lit ce jour-là refuse, en nommant la
  case et le jour (`CaseDuBareme`).
- **emploi** : ce que fait le salarié.
- **code d'un métier** : un code de la nomenclature des emplois du spectacle de France Travail
  (`nomenclature-emplois-ft.json`), qui désigne un métier : du catalogue (`emplois-base.json`, dont chaque clé en est
  un), sinon de la nomenclature ; ou celui d'un métier que la compagnie a créé, `CIE-` et un numéro, qui ne s'écrit
  jamais comme un code de la nomenclature. Que portent le métier qu'une carte choisit (`metier`), la clé du catalogue,
  un métier et celui d'un déroulant, les `codes` d'une grille des minima, les métiers retenus par la compagnie, un
  métier créé et celui qu'il copie ; son métier : `CodeEmploi::metier`, le seul chemin, et pour celui qu'un engagement
  a choisi, `CodeEmploi::metier_tel_que_choisi`, qui y passe quand l'engagement ne porte pas sa ligne. Le code emploi qu'une fiche
  déclare (S21.G00.40.005) est une autre notion, `CodeEmploiFt`, qui peut n'en nommer aucun (« 999SPT »).
- **métier créé** : un métier que la compagnie a créé dans Configuration › Métiers en copiant un métier, puis modifié :
  son code, celui qu'il copie, le code de la nomenclature qu'il fait déclarer, et une fiche de la forme d'un métier du
  catalogue (`FicheDuCatalogue`). Le moteur le lit comme un métier du catalogue (`CodeEmploi::metier`).
- **famille d'un métier** : le groupe d'un métier du catalogue (« Artistes », « Son »…), qui ordonne le déroulant
  (`emplois::familles` : les artistes en tête) ; une liste du logiciel (`socle::noms_fermes!`), écrite par son nom dans
  `emplois-base.json` et `familles_costume` des clauses ; un métier hors du catalogue n'en a pas
  (`Metier::famille`). Que portent un métier du catalogue et celui d'un déroulant, ce que rendent `metiers-catalogue`
  et la page de configuration ; « Artistes » et « Cirque et rue » disent l'artiste-interprète de la 1734.
- **sorte DSN d'une rubrique** : un mot du logiciel, `prime` ou `absence`, que le `dsn_type` d'une rubrique écrit à la
  place d'un type de rémunération de la norme (`010`, `017` : `TypeDeRemuneration`, l'autre notion) ; une liste du
  logiciel (`socle::noms_fermes!`). Le champ porte l'une ou l'autre (`DsnTypeDeRubrique`, écrit par son texte, un autre
  texte se refuse) ; rien ne l'applique (`docs/RUBRIQUES.md`, § 5) : seule la page le montre. Que portent
  `rubriques-base.json`, `config/rubriques-compagnie.json` et la rubrique de la page.
- **annexe du règlement d'assurance chômage** : l'annexe VIII (les ouvriers et techniciens) ou X (les artistes) dont
  relève un intermittent. `Viii`, `X` ; écrite par son nom (`X`, `VIII` : l'annexe d'une rubrique, celle d'une source)
  ou par son numéro (`8`, `10` : `emplois-base.json`, la nomenclature, un métier rendu, `emplois::annexe_en_nombre`).
  Que portent un métier (`Metier::annexe`), la rubrique, une source citée, les annexes en jeu d'un conseil.
- **clé de grille des minima** : ce qui nomme une ligne ou une colonne des grilles de `minima-conventionnels.json` (une
  grille de cachets `music_hall`, une fonction de la 2642 ou de la 3097, un groupe de la 1285, un niveau de la 3090,
  une jauge, une période, une catégorie de grille, le groupe d'une majoration) et ce qui la désigne : la ligne de minima
  d'un métier et sa classification 3090 (`emplois-base.json`), les niveaux et les grilles de la prime d'ancienneté
  (`clauses-conventionnelles-base.json`). Une clé du logiciel, non vide ; celles que le moteur lit sont des constantes
  (`TECHNIQUE`, `ADMINISTRATIF`, `ACTEUR`, `CIRQUE`). Le nom d'une grille (`nom`, que `remplace` cite) et les
  classements de ses `valeurs` restent leur texte. Un test de structure tient que chaque clé citée existe là où elle
  désigne (`chaque_cle_citee_existe_dans_le_fichier_qu_elle_designe`).
- **catégorie dans la convention** : la catégorie d'un salarié dans les clauses d'une convention. Une liste du
  logiciel, fermée, écrite par son texte : `artiste`, `employe`, `technicien`, `agent_de_maitrise`, `cadre`,
  `cadre_de_direction`, et `non_cadre` (une clause qui vaut pour tous ceux qui ne sont pas cadres). Que portent les
  clauses (`categories.valeurs` de `clauses-conventionnelles-base.json`, le préavis par catégorie, la catégorie d'un
  niveau 3090, lus par `de_la_convention`) et le profil d'un salarié pour un engagement (`clauses::Profil`), que le
  métier de l'engagement dit seul (`clauses::profil`) : la fiche du salarié ne la porte pas.
- **annexe de la convention 3090** : l'annexe (`1` à `6`) de la convention du spectacle vivant privé dont relève
  l'entreprise, un choix de sa fiche. Que portent la fiche Employeur, les annexes des minima, les annexes où la 3090
  relève un métier, les clauses d'annexe de l'indemnité de licenciement, la prime d'ancienneté, la prévoyance par annexe.
- **statut** : artiste ou technicien ; écrit `artiste`, `technicien`. Que portent la fiche, les sections `par_statut` du
  barème (d'une catégorie aussi), la section d'un effet de seuil, les `statuts` de la réduction générale, le `statut`
  d'une ligne du bordereau et d'une grille des minima (absent : tous).
- **colonne de la répartition de branche** : la colonne de la répartition de la retraite complémentaire en tranche 1
  d'une branche (tableau n° 3 de la fiche Audiens « Taux et répartitions ») : le permanent, ou l'intermittent artiste
  ou technicien. `Permanent`, `Intermittent(Statut)` ; elle lit sa colonne dans `retraite_t1_repartition.par_idcc` du
  socle (`permanent`, `artiste`, `technicien`) et s'écrit par ce nom dans le refus d'une branche sans répartition.
- **répartition de la tranche 1** : la part employeur et la part salariée de la retraite complémentaire en tranche 1
  d'une branche (`retraite_t1_repartition` du socle : `avant_1999`, chaque colonne de `par_idcc`). Deux écritures,
  gardées telles que lues et réécrites ainsi : en pourcentages (`EnPourcentages`, « 60/40 »), en fractions
  (`EnFractions`, « 2/3-1/3 ») ; ce que le calcul partage, ses deux parts, chacune un coefficient (`parts` ; taux ×
  coefficient = taux, `parts_t1`). Ce n'est pas une fraction de la norme (`natures::Fraction`, S20.G00.05.003).
- **majoration de la caisse des congés** : ce par quoi le coefficient de la réduction générale d'un salarié déclaré à
  la caisse des Congés Spectacles se multiplie (`majoration_caisse_conges` du barème, « 100/90 ») : son numérateur et
  son dénominateur tels qu'écrits, sans les réduire (le calcul reste `c × 100 / 90`) ; réécrite comme lue.
- **catégorie du barème** : la section d'un cadre dans le barème (`par_categorie` : `cadre`, `cadre_permanent`). Une clé
  du logiciel (`droit::cle_opaque!`), qui se trie comme son texte ; celles que le moteur lit, `CADRE`, `CADRE_PERMANENT`.
- **établissement** : un lieu d'emploi ; son `Nic` a cinq chiffres. Que portent la fiche Employeur et ses autres
  établissements (`nic_principal`, `nics`, `etablissement`), la carte et l'engagement, la fiche d'un contrat
  (`SalarieDuContrat`), la DSN fabriquée et lue, le journal des envois, la désignation d'un dépôt ; aucun (`None`) : le
  siège.
- **effectifs par année** : les effectifs que l'Urssaf calcule, chacun une grandeur `Effectif`. Ceux que la compagnie dit, et ceux que les paies reprises d'un ancien logiciel donnent (`engagement::effectif_repris::effectifs_repris`, écrits à l'import avec leur date, `repris_le`) quand ni l'Urssaf ni la compagnie ne disent l'année ; chacun dit d'où il vient (`ProvenanceDeLEffectif`). Leur fichier, `config/effectifs.json`, a une seule forme,
  `droit::contexte::FichierEffectifs` (par `Annee`, puis par `TypeDeParametreNeores`, un `EffectifEcrit`), lue par
  `mur::effectifs_lus` seule, une fois par geste, et rendue par `Contexte::effectifs_ecrits` (l'effectif A01, la CSA et l'OETH, le relevé des retours), écrite par
  `envois::releve_retours` seul.
- **genre d'un imprévu** : un arrêt de travail (bloc 60) ou une autre suspension du contrat (bloc 65), écrit `arret`,
  `suspension` en tête de chaque imprévu du magasin (`genre`, l'étiquette de `engagement::imprevus::Imprevu`, qui dit
  sa forme : `ArretSaisi` ou `SuspensionSaisie`, qui ne le portent pas) ; une liste du logiciel
  (`socle::noms_fermes!`), déclarée avec `Imprevu` par un seul appel (`imprevus!`), où chaque nom s'écrit une fois pour
  le genre et pour l'étiquette ; par elle une lecture du magasin choisit les uns ou les autres (`Imprevu::genre`). Que
  portent le résumé d'un arrêt et celui d'une suspension.
- **type de contrat de la DPAE** : C_TYPE_CONTRAT du Format 120 (1 CDD, 2 CDI, 3 CTT), `codes_fermes!` avec son libellé ;
  que portent la DPAE d'une nature (`contrats-base.json`) et une DPAE relue.
- **rôle d'un contrat d'organisme** : la prévoyance ou la santé d'un salarié payé au mois (`role` de
  `organismes-base.json`, écrit `prevoyance`, `sante`) ; une liste du logiciel. Il range le contrat dans la pièce d'un
  permanent (`Attendu::piece`) et ordonne son rattachement. Ceux qu'un contrat couvre (`beneficiaires`) sont une
  population (`intermittents`, `permanents` : `natures::population::au_pluriel`).
- **contribution de branche** : une contribution conventionnelle déclarée sous une adhésion Audiens (FNAS, FCAP,
  PARITARISME, CCHSCT, APPAV), gardée telle que le barème l'écrit (`contributions_dsn`) ; deux noms sont la même sans
  égard à la casse (`est`), une adhésion la tient aussi par son libellé (`est_le_libelle`). Que portent une contribution
  DSN du barème, une adhésion saisie, un contrat attendu.
- **niveau de garantie santé** : le niveau de la complémentaire santé d'un permanent (`1`, `2`, `3`) : la clé des
  niveaux du relevé santé du barème, des options d'un contrat d'organisme, la case `sante_svp.niveau` ; une clé du
  logiciel, non vide.
- **organisation patronale** : la clé d'une couche du barème par organisation (`par_organisation_patronale`, son
  sigle), la case de la fiche Employeur, et un signataire d'un accord de salaires (`minima::Convention::signataires`,
  écrit par sa clé du barème ; le nom que l'accord lui donne reste dans sa source). Lue à l'entrée par sigle ou alias :
  une saisie se range en sigle, se reconnaît (`enregistrer-fiche` et `fiche`, une seule fonction,
  `SorteDeFiche::reconnaitre`) dans le socle livré en vigueur au jour de l'écran (`Contexte::socle_au`, lu sans
  convention, surcouche ni taux AT/MP), par `Pile::organisation`, la seule porte, et s'écrit par sa clé ; une
  organisation qu'il ne couvre pas est la faute de sa case ; une case du barème sans valeur ce jour-là (`SansValeur`)
  refuse le calcul qui la lit ; tout autre refus remonte entier. Une
  fiche écrite avant sous un alias se reconnaît de même à chaque lecture : le socle se lit avec la clé reconnue
  (`forme_bareme::lire_le_socle`), les minima la demandent à `Contexte::organisation_reconnue`, et un signataire se
  compare à elle (`minima::signataire`). Les cases du métier qu'une fiche montre
  (`engagement::minima::cases_du_metier`) ne demandent aucun barème : elles lisent la clé que la fiche écrit.
- **catégorie de la DFS** : la catégorie d'une profession de la déduction forfaitaire spécifique (`20`, `25` : art. 5
  de l'annexe IV du CGI), la clé des taux de l'année ; que portent une profession du barème, la DFS d'un contrat et sa
  forme écrite. La profession elle-même est le choix de la fiche `ProfessionDfs`.
- **déduction forfaitaire spécifique d'une paie** : ce que le calcul d'un contrat abat (`calcul::abattement_dfs`, en
  montants : le taux de l'année par rubrique de salaire, les remboursements de frais que l'annexe 2 de l'arrêté ne laisse
  pas dehors réintégrés avant l'abattement, le plafond annuel, l'assiette minimum), et ce que la paie écrite garde telle
  quelle (sa forme est la sienne, ses grandeurs en texte normalisé ; `frais_reintegres`, absent quand elle n'en
  réintègre aucun) ; le bulletin en imprime le taux et le montant, la DSN le taux (40.023), le montant (54 de type 10) et
  les frais réintégrés (54 de type 35), sans le recomposer. Ce que l'année avait déjà
  déduit (`deja`) est le cumul de l'année des paies validées (`conges::dfs_des_mois_anterieurs`) et des contrats
  précédents du mois ; un cumul de l'année est la grandeur de ce qu'il somme, pas une notion. La règle de l'année est
  la section du barème (`forme_bareme::DfsDuBareme`, une forme), dont `calcul::deduction_forfaitaire` tire la DFS d'un
  salarié (`DfsDuSalarie`).
- **formule de la réduction générale** : celle que le barème nomme (`formule`) : `fillon`, au coefficient `t` ; sans
  elle, le coefficient se calcule par `tmin`, `tdelta` et `puissance`. Une liste du logiciel.
- **identifiant d'une affiliation** : l'« Identifiant technique Affiliation » de la norme, une seule rubrique sous deux
  blocs : le bloc 70 le déclare (S21.G00.70.012), la base 31 le cite (S21.G00.78.005) (`bloc-S21.G00.70.txt` l. 75-80,
  `bloc-S21.G00.78.txt` l. 409-417). Il se compose à un seul endroit (`202` et suivants,
  `declarations::dsn::identifiant_d_affiliation`), du **rang du contrat** sous l'individu (`RangDuContrat` : l'ordre
  de ses blocs 40, les contrats payés ce mois puis ceux qu'une régularisation ajoute ; le premier, puis le suivant ; son
  nombre ne sert qu'ici, il ne s'écrit dans aucune rubrique) et de la **place d'une
  affiliation** (`PlaceDAffiliation` : l'affectation que la pile de barème de la paie donne à l'adhésion,
  `declarations::dsn::place_de_la_reference`, lue seulement où 70.012 s'écrit ; une contribution du mois, la CASC-SVP
  ou une contribution de branche, prend la sienne à un seul endroit, `declarations::dsn::placer`, qui voit les
  adhésions de la nature et les contributions déjà placées), chaque contrat se réservant un nombre de places
  (`places_par_contrat`, un compte) ; sa relecture (`place_de`) rend une `PlaceDAffiliation`. La base 31 ne compose pas
  d'identifiant : elle cite celui que le bloc 70 de son contrat a écrit dans la déclaration pour l'adhésion de sa
  cotisation (`AdhesionDeLaCotisation`, `affiliation_citee`), une régularisation d'une autre année comprise. Le **numéro d'un
  versement** (`NumeroDeVersement`, S21.G00.50.003, de 01 à 99 : le premier, puis le suivant ; il s'écrit sur deux
  chiffres par son affichage) n'est pas le rang du contrat : une régularisation d'un contrat aussi payé ce mois a le
  rang de ce contrat et un numéro de versement à elle. Le barème nomme l'identifiant pour une cotisation (`affectation`, `202`, `203`)
  quand plusieurs partagent un code 81.001, et il distingue leur clé (`059:203`, `CleDeCotisationDsn`). Que portent la
  contribution d'un mois, les affiliations d'un versement écrit ou déclaré
  (avec leur référence d'adhésion, 70.013), la ligne 81 d'une DSN relue et les relectures du fichier en cours
  (composants de versement, contrôles CCH-13 et SIG-23).

## Le principe

**L'argent est hors du logiciel.** Il dit combien et à qui ; la compagnie vire ; la DSN porte les ordres de
prélèvement.

**Un seul logiciel : le moteur et ses routes.** Cliquer dans la page ou appeler `moteur route` en ligne de commande,
c'est le même geste : la même route, la même réponse, les mêmes phrases, les mêmes refus. La route rend ce qui se lit
(phrase, état, geste) ; la page n'est qu'une façon de lire cette réponse : elle la met en page, ne décide rien et n'a rien en propre. Il n'y a donc **ni « côté écran », ni
« côté LLM »**, et on ne les distingue jamais, que ce soit dans un ticket, une consigne, un plan ou un commit. Une chose
est faite quand la route la fait ; un manque, où qu'on le voie, est un manque de la route. Chaque route porte sa fiche
dans son code (`routes/src/catalogue.rs`) ; `moteur routes` tire le catalogue de ces fiches.

**Tout est daté.** Barèmes, configuration entière de la compagnie, engagements et leurs versions, journal : chaque
valeur porte sa date, et le moteur lit à la date de la période payée, jamais « à aujourd'hui ». Une donnée non datée
est un trou : elle rend le passé faux dès qu'elle change. Une compagnie se rejoue donc depuis son premier jour en
avançant l'horloge (« L'horloge des compagnies fictives »).

**Le calcul est du code, pas du langage.** Un modèle de langage ne calcule jamais
une cotisation. La crate `engagement` applique les barèmes datés ; elle est la seule
du moteur à calculer. Claude ne fait que traduire une phrase en saisie et appeler
une route.

**Les formats à largeur fixe partent d'un enregistrement.** La DPAE se fabrique sur
un gabarit de 990 caractères (`donnees/modeles/due_tel_gabarit.txt`, un enregistrement
neutre, ou celui du `gabarits/` de la compagnie) dont seule l'en-tête constante reste :
chaque zone variable est réécrite (`declarations/src/dpae.rs`).

**Rien n'est réputé juste sans preuve.** Une règle se prouve par un test qui cite
le texte déposé qui la fonde ; une déclaration, par le dépôt de test, seul
validateur (règle de fond 10).

## Les parties

L'espace Cargo `atelier/sources/` a une crate par partie ; chaque flèche descend, jamais l'inverse
(`atelier/sources/Cargo.toml`, en tête).

```
                 atelier   onglet  le binaire du nuage `moteur-atelier`, jamais livré ; le module du navigateur ;
                       │   │       rien ne les prend
                         moteur   la ligne de commande et la page ; la publication par GitHub
                           │
                         routes   la porte, une route par geste, ce qu'elles font
                           │
                         import   les pièces d'un autre logiciel, telles qu'elles le disent
                           │
                        compagnie l'installation, le coffre, la mise à jour, la sauvegarde, les incidents
                           │
                         envois     ce qui part et revient ; le journal
                           │
                       declarations la DSN, la DPAE, la norme
                           │
                       documents    contrat, bulletin, certificat… (ne calcule rien)
                           │
                          mur       le dossier de la compagnie et le monde, lus et écrits à un seul endroit
                           │
                       engagement   la saisie, le calcul (le seul), la validation
                           │
                         droit      barèmes datés, conventions, natures de contrat, règles ; lit tout à une date
                           │
                         socle      dates, heure de Paris, temps simulé, nombres, texte, fichiers, garde-fou réseau
```

| crate | ce qu'elle fait | ce qu'elle ne fait pas |
|---|---|---|
| `socle` | dates, heure de Paris, temps simulé, nombres (`d28` : 28 chiffres significatifs, au pair sur le demi après chaque opération), texte, HTML et base64, fichiers, échecs, garde-fou réseau | aucun droit, aucun métier |
| `droit` | barèmes datés et leurs trois étages, conventions, natures de contrat, minima, congés, PAS, cumuls des annexes 8 et 10, effectif | ne connaît pas l'engagement |
| `engagement` | la saisie, le calcul de ses paies, la validation, la modification et ses versions, l'engagement importé, l'engagement non actif, les écarts d'une paie importée avec le calcul du moteur ; reçoit ce qui est parti (`departs`) | ne fabrique aucun document, ne lit jamais le journal |
| `mur` | le dossier de la compagnie et le monde (les fichiers, l'horloge), lus et écrits à un seul endroit ; y sont la lecture de ce que le `Contexte` reçoit (`mur::lu`, ses fiches, effectifs et surcouches, le jour lu une fois par `mur::contexte`) et celle des organismes saisis (`mur::organismes`) ; les autres lectures et les écritures y montent lot après lot | n'est pris par aucune crate du dessous : le calcul ne touche aucun fichier et reçoit ses variables typées |
| `documents` | contrat, avenant, bulletin, certificat Congés Spectacles, AER, questionnaire, récapitulatif annuel, bordereau, prélèvement, états de paie, du personnel et de comptabilité, plan comptable | ne calcule rien |
| `declarations` | DSN mensuelle et signalements, DPAE, régularisations, bloc 44, CSA, OETH, CASC-SVP, et la norme qui les contrôle (usages, formats, natures, champs) ; prend à `documents` | ne calcule rien, n'envoie rien |
| `envois` | ce qui part et revient : net-entreprises, DPAE, signature, courriel, Drive, retours et bilans ; le journal de ce qui est parti ; le branchement (le monde, le simulateur, le message) ; prend à `declarations` et à `documents` ce qui part | ne fabrique rien, n'ouvre jamais le coffre |
| `compagnie` | ce qui garde la compagnie et la fait vivre à côté de ses engagements : l'installation qui la porte sur le poste (`installation`, `instance`), le coffre et ses deux mots de passe, la preuve d'un acte réel (`preuve`) et sa demande (`demande`), la sauvegarde et la restauration, la mise à jour (`maj`), le lieu où il tourne (`demo`), les incidents et les signalements, le journal des pièces écrites, l'état de la DSN d'un mois (`etat_dsn`), les organismes et les taux de PAS reçus | ne prend rien aux routes |
| `import` | le passé d'une compagnie tenu dans un autre logiciel, tel que ses pièces le disent : le tri de la boîte aux lettres, les DSN et AEM (`dsn_aem`), le lecteur unique des bulletins (`bulletin_lu`), les certificats et les AEM en PDF, ce qu'une pièce atteste (`attestes`), les fiches proposées, le mois importé, les écarts de calcul, le caviardage | n'écrit rien pour une route : c'est `routes/src/importation/` |
| `routes` | `moteur route` : la porte (`lib.rs` : l'aiguillage ; `enveloppe`, `catalogue`), une route par geste de l'écran, et ce qu'elles font ; seules à décider, la ligne de commande et la page ne font que les appeler (règle 2) | ne prend rien à l'interface, aux commandes ni à l'atelier |
| `moteur` | la ligne de commande (`moteur`), la page, la publication par GitHub, en dossiers (ci-dessous) | ne touche pas le JSON brut (la porte est aux routes) ; ne connaît aucune commande de l'atelier |
| `fabrique-pdf` | la fabrique des PDF : les modèles, la mise en page, le marquage, la lecture ; hors de l'espace Cargo (`exclude`), prise par `documents` et ce qui est au-dessus | ne prend aucune crate de l'espace |
| `atelier` | tout ce qui n'est pas le logiciel, dans le binaire du nuage `moteur-atelier` (la ligne de commande du moteur, plus la sienne) : le relevé des textes (`releve/` : LEGI, KALI, les missions de la DGFiP), les référentiels extraits (`extraire/`), les tables Unicode (`generer_tables`), la vérification avant commit, le guet, la veille des sources (`sources`), la fabrique des bulletins fictifs, les outils sur une compagnie (`commandes/outils/`), la redirection vers de faux serveurs, et les commandes `scenario` du banc | n'est jamais livré ; rien ne le prend, et il est hors de `default-members` (il allume la feature `atelier` de ce qu'il prend) |
| `onglet` | la porte du moteur vers l'hôte JavaScript d'un onglet du navigateur (la démo) : un module WebAssembly (`cdylib`) de quatre exports qui passent des octets (`onglet_entree`, `onglet_demarrer`, `onglet_traiter`, `onglet_sortie`) ; la logique est dans `moteur::interface::onglet` | ne décide rien, ne lit rien de ce qu'il passe ; hors de `default-members`, rien ne le prend, il ne se construit que pour le navigateur |

À part : `fenetre/` (la fenêtre Tauri, programme `puppetpaie`, qui ne fait qu'afficher la page).

**Les cibles** : Windows (`x86_64-pc-windows-gnu`, ce que les compagnies reçoivent), Linux, macOS, et le navigateur
(`wasm32-wasip1`), la démo de puppetpaie.fr : le même moteur, dans un onglet, sur ses seules fictives. Le navigateur est un système de
plus, aux seuls endroits où un système diffère d'un autre : aucun fil ne démarre (`routes::fil_de_routes` le dit), aucune prise réseau (`socle::garde_reseau` refuse
toute sortie ; seul le canal de l'éditeur joint le filet, par l'hôte JavaScript : `garde_reseau::par_l_hote`, l'import
`puppetpaie.poster` de `socle::systeme`), aucun programme ne se lance (`compagnie::poste`), et ni `canonicalize` ni le numéro du processus
(`socle::fichiers::resolu`, `socle::processus`), ni le dossier temporaire du système, celui que l'hôte nomme
(`socle::fichiers::dossier_temporaire`). La page y parle à la fenêtre sans serveur (`interface::onglet`), par
les exports de la crate `onglet` ; le module se fabrique par `cargo build --profile navigateur --target wasm32-wasip1
-p onglet` : le profil `navigateur` est celui de `release` en « abort » (une panique abandonne le module, et l'appel
JavaScript lève une exception que l'hôte dit à la page), et la pile du module est celle d'un fil de route
(`.cargo/config.toml`, `[target.wasm32-wasip1]`). Avant chaque PR, `cargo check` vérifie les cibles Windows et du
navigateur (`AGENTS.md`, le flux « Tests »).

**Ce que porte `routes/src/`**, à côté d'une route par fichier :

| dossier | ce qu'il porte |
|---|---|
| `gestes/` | les gestes de la compagnie qui appellent des routes : les portes d'un dépôt réel (`depot_acte`), le départ des pièces (`depart`), le passage de la sauvegarde, l'ouverture, la clôture et l'export compta (`exercice_ecrit`) |
| `importation/` | ce que l'import compose et écrit pour les routes : les engagements importés (`ecrite`), la nature à dire, la CASC-SVP des mois importés, le document pas lu |
| `accueil/` | ce que l'accueil fait des compagnies de l'installation (`accueil.rs` : ses routes, l'ajout ; `suppression`) |
| `metier/` | le métier que des routes partagent (`imprevus`) |

À sa racine, à côté des routes : `service.rs` (la demande et la réponse de `moteur route`), `etat_garde.rs` (l'état
d'un mois et de l'ouverture tels que l'écran les lit), `veille.rs` (ce que la veille dit à la page),
`envois_en_fond.rs` (les envois que la fenêtre fait partir en fond, et ce que le bandeau en dit),
`horloge.rs` (l'horloge des compagnies fictives), `scenario.rs` (le scénario d'une compagnie et son rejeu, le circuit
des fictives), et ce que l'écran lit d'un mois : `apercu_dsn.rs`, `historique_mois.rs`, `obligations.rs`,
`regularisation.rs`, `simulation_courriels.rs`.

**Les dossiers de `moteur/src/`** :

| dossier | ce qu'il porte |
|---|---|
| `interface/` | le serveur local de la page (127.0.0.1, un jeton par appel), l'accueil et ses compagnies, une fenêtre par installation, la veille qui tourne ; dans le navigateur (la cible WASI), la même fenêtre sert les demandes de l'onglet sans serveur (`onglet.rs`) |
| `publication/` | ce que le flux « Publier » appelle sur le `moteur` qu'il vient de compiler (`moteur maj --publier-github`, `--cle-github`, `--marquer-fictives`, qui écrit aussi le catalogue des fictives) : les archives, la signature par la graine de GitHub, les fictives livrées |
| `commandes/` | ce qui n'est pas un geste de l'écran : le coffre, la restauration, la mise à jour ; l'aiguillage de la ligne de commande (`ligne_de_commande`), que `moteur-atelier` reprend avec ses commandes ; les gestes passent par `moteur route` |

À la racine : `lib.rs`, `main.rs`.

## Le flux

```
   la page (logiciel/interface/) ou la ligne de commande
              │  moteur route
              ▼
   routes/ ── un geste : saisir, valider, modifier, envoyer…
              ▼
   engagement ── engagements/AAAA-MM.json, paies/AAAA-MM.json et apports/AAAA-MM.json ; lit config/ (datée)
              │   et les barèmes au jour de la période ; calcule et écrit les paies à la validation
              ▼
   documents, declarations ── contrat, DPAE, bulletin, certificat, DSN…
              │                fabriqués au départ, depuis les paies écrites
              ▼
   envois ── dépôt par l'API, signature, courriel, contre le mot de passe du logiciel
              │
              ▼
   journal/depots.jsonl ─ ce qui est parti, sur quelle version de chaque
                          engagement, et ce que l'organisme en a dit
```

Plus d'AEM à produire : la compagnie est en 100 % DSN, France Travail édite l'attestation lui-même et la renvoie
(la relève des retours) ; l'import relit les AEM d'un ancien logiciel (`import/src/dsn_aem.rs`, `lire_aem`). La source :
le courriel de France Travail du 28/05/2026 (`reference-privee/sources/francetravail-100-dsn/
francetravail-courriel-fin-phase-pilote-100-dsn-20260528.pdf`, dépôt privé) — fin des AEM, AE Cinéma Spectacle remise
au salarié, `S21.G00.40.025` vide ; la date vaut pour la compagnie qui l'a reçu, une autre reçoit la sienne.

## La page affiche les routes

La page lit ce que les routes rendent et fait saisir ce qu'elles attendent, depuis la forme que le moteur dit de chaque
case (`routes::catalogue::Forme`), par un seul dessinateur (`js/avance.js`) : une table, à chaque forme sa case — un
jour, le calendrier ; des jours, le calendrier où l'on coche (`js/calendrier.js`, le seul) ; une quantité, sa case dans
l'unité de sa rubrique ; un nombre, un texte, sa case ; un texte qui se propose (`Forme::TextePropose`, le lieu), sa case,
sous laquelle s'ouvre, pendant qu'on tape, ce que rend la route `propositions` ; un texte long (`Forme::TexteLong` : un alinéa d'un modèle de
contrat, le motif d'un dépôt réel sans test), une zone de texte ; un oui-non, une coche ; une liste fermée, un choix (celle que la
fiche porte, ou celle que la route rend sous la clé de la case : `choix` de la route etat, `nouvelle_carte.choix` de la route saisie, `rubriques[].choix`) ; plusieurs valeurs d'une liste fermée, une coche par
choix ; des lignes de paie, des rangées aux colonnes fixes, une colonne par clé de leur rubrique ; une valeur composée, telle quelle ;
un geste, un bouton. Il dessine les champs d'une fiche de route (« Avancé », la boîte d'un geste) et la carte d'un
engagement (`js/carte.js`) : les cases de sa nature (`natures[].carte` de la route etat), la valeur que la carte écrit
(route `saisie`, puis le brouillon que rend `enregistrer-saisie`, chaque case changée envoyée seule), ce que l'aperçu dit
de sa paie, son état et ses gestes. Aucune case n'y est écrite à la main, aucune ne se montre ou se cache par son nom :
**chaque case de la carte dit, dans sa nature (`nature!` de `engagement/src/carte.rs`), le fait qui l'ouvre et sa
place** (`si Ouverture => PlaceDeLaCase` : une case qui ne le dit pas ne compile pas). La route rend, pour chaque
engagement, les seules cases ouvertes pour lui et leur place (`carte.cases` de chaque paie de l'aperçu,
`CarteValide::cases_ouvertes`, les faits lus du moteur par `routes::mois::carte_rendue`) : de base, sous « Avancé »,
derrière « Imprévu… » (la fin d'un contrat qui finit ce mois, ou d'un contrat aux cachets qui se rompt, le dernier
mois où il est joué, que son planning continue ou non : une fin de rupture après le mois de la carte, ou avant les
jours joués d'un autre mois, se refuse ; son motif, puis ce que le motif appelle), ou rendue (le
début, la fin et les jours travaillés d'un CDDU, tirés des jours cochés : montrés, pas saisis, et lus une seule fois,
sous les lignes, dans la phrase du contrat : `contrat_dit`, « Du 04/12/2026 au 05/12/2026 · 2 jours travaillés »,
composée par `routes::mois::bornes_dites`). Une case passe à une autre place quand un fait le dit
(`=> Rendue puis Imprevu apres MotifRupture si F::FinCeMois`, `DEPLACEES`) : la fin d'un CDDU se dit dans sa rupture,
juste après son motif (avant ce que le motif appelle), et
le moteur l'écrit quand un changement écrit le motif sur une carte qui ne dit pas de fin : le dernier jour joué
(`engagement::carte::Changements::appliquer`, le seul endroit où elle s'écrit d'elle-même ; une fin dite dans le même
changement l'emporte). Avant le motif, la case montre cette fin (`carte.prerempli.fin`). Avant tout aperçu, la
page montre les cases de toute carte de sa nature (`ouverte` : « toujours », `natures[].carte`). Une case qu'aucun fait
n'ouvre n'est pas rendue ; ce que rien ne lit pour une nature n'est pas une de ses cases. Un fait qui ne se lit pas
pour un engagement fait la `faute` de sa carte rendue, et d'elle seule : l'aperçu des autres reste. Ce qu'offrent les
cases qui se choisissent vient sous la clé de leur case : `choix` de la route etat (la transaction, le type d'un
préavis), de la nature (`natures[].choix` : ses motifs de recours), de l'écran du mois (`nouvelle_carte.choix` de la
route saisie, relu quand on ouvre la case : les fiches, les métiers sous leur famille, les établissements ; la nature
quand elle se choisit, qui est alors une case de `nouvelle_carte.cases`) et de
la paie (`carte.choix` : le motif de la fin, le choix vide en tête ; les modèles de contrat). **Le seul pré-remplissage**
est `carte.prerempli` (`routes::mois::Prerempli`) : ce que le moteur prend pour une case que la carte ne dit pas (le
jour du versement, le début que la porte « Imprévu… » lit, le métier que la paie applique, la fin d'un contrat aux
cachets qui se rompt) et ce qu'une
ligne neuve prend (`lignes`, sous le code de sa rubrique : le taux du cachet, celui du dernier cachet du mois, sinon le
dernier saisi du dossier, lu une fois par geste : `socle::forme::une_fois_par_geste`) ; avant toute paie, une carte
neuve a celui de `nouvelle_carte.prerempli` (ses lignes). La page le montre, il ne s'écrit pas tant qu'on ne le change
pas ; un oui-non pré-rempli se change dans les deux sens, et y revenir
n'écrit rien ; un choix pré-rempli (le métier) le montre dans sa case vide, et choisir une valeur de la liste l'écrit,
celle qui est montrée comprise. **Un pré-remplissage ne refuse ni ne ferme rien** : celui qui ne se lit pas laisse sa
case vide, la `faute` de la carte dit pourquoi (la phrase de la route `saisie` pour une carte neuve), et l'écriture
d'une carte n'en dépend jamais. **Le métier est sur l'engagement, et il s'écrit** : une carte de CDDU qui nomme son
salarié sans dire de métier écrit celui de son dernier contrat (`engagement::carte::dernier_contrat`, lu une fois par
`enregistrer-saisie` pour le métier, le niveau et la rubrique, et seulement quand la carte nomme un autre salarié que
celui qu'elle portait et qu'elle n'a pas de métier, ou pas de ligne et n'est pas au mois), un des métiers de la
compagnie, et le niveau de ce contrat quand la carte n'en dit pas et qu'il est encore un choix de ce métier
(`engagement::carte::Brouillon::preremplir_le_metier`) ; le dernier contrat qui ne se lit pas arrête la recherche (un
contrat plus ancien n'est pas le dernier) : rien ne s'en écrit, et la `faute` de la carte le dit
(`routes::mois::dernier_contrat_illisible` : « n'en reprend rien » quand le contrat ou son métier ne se lisent pas, « n'en
reprend pas la rubrique » quand seules ses lignes ne se lisent pas).
Sans dernier contrat qui en dise un, rien ne s'écrit non plus : la paie applique l'emploi de la fiche du salarié, tel
que la fiche le dit, et l'écrire à sa place par le métier du catalogue changerait la paie. Une carte sans métier
montre celui que la paie applique (`prerempli.metier`, celui de la fiche), et rien ne s'y écrit tant qu'on ne le
choisit pas. **Pas de ligne avant le salarié** (Léandre, 04/12/2026 : « je veux pas de plus une ligne sinon les gens
vont peut-être cliquer dans le désordre ») : une carte de CDDU neuve s'ouvre sans ligne (ses lignes ne s'ouvrent que
quand elle nomme son salarié ou en porte, `FaitQuiOuvre::LignesASaisir`), et aucune carte n'offre « + une ligne » tant
qu'elle ne nomme pas son salarié (`ajouter_une_ligne`, que la carte rendue et `routes::mois::CasesDeLaSaisie` disent ;
celle-ci, ce qu'une carte montre avant que l'aperçu rende sa paie, rendue par `saisie`, `copier-engagement`, et
`enregistrer-saisie` quand l'écriture a fait naître la première ligne, `ouvertes`). Une carte au mois (CDI, CDD) garde ses lignes ouvertes : son salaire se calcule.
**Sa première ligne naît quand elle nomme son salarié**, sur une carte qui n'est pas au mois (`enregistrer-saisie`,
posée par `Changements::d_une_ligne`, et montrée dès sa réponse) : de la rubrique des lignes de travail (de nature
salaire) du dernier contrat du salarié, quand elles n'en portent qu'une, que la carte l'emploie et qu'elle dit le même
métier que ce contrat (comme le niveau), sinon de celle que la carte propose
(`engagement::proposees::de_la_premiere_ligne`, `routes::mois::rubrique_de_la_premiere_ligne`) : une carte neuve qui
nomme un salarié payé en « Service de répétition » à son dernier contrat naît avec cette ligne. La naissance ne refuse
jamais l'écriture : la ligne qui ne se pose pas laisse naître celle que la carte propose, ou aucune. Une copie arrive
avec ses lignes et n'en reçoit pas de plus. **La rubrique d'une ligne suit le métier que la personne change, tant que
personne ne l'a choisie**, sur une carte déjà écrite : à chaque écriture, une ligne qui porte encore la rubrique proposée
avant (`propose.par_defaut`, `engagement::proposees::par_defaut_de_la_carte`), et rien d'autre que ses jours, prend
celle que la carte propose après les changements de la charge
(`engagement::carte::Brouillon::avec_les_lignes_qui_suivent`, appelé par `enregistrer-saisie` avant tout
pré-remplissage : le métier qu'apporte le dernier contrat ne fait rien suivre) : un machiniste de la 1285 dont la ligne
est en « Activités connexes » passe en « Heure de travail » quand on choisit son métier. La première écriture d'une
carte (une copie) garde ses lignes telles qu'elle les porte. Une rubrique choisie à la main, ou une ligne où l'on a
saisi autre chose que ses jours, ne bouge plus. **La carte n'a pas de case « Cadre »** (Léandre, 20/11/2026 : « J'enlève la case cadre. Si quelqu'un un
jour veut créer un marionnettiste cadre, il peut toujours le créer dans le métier ») : le cadre se lit du métier
(`droit::emplois::resoudre`), et un métier cadre se crée dans Configuration › Métiers. La clé `cadre` d'une carte
écrite avant reste gardée (`#[garde]` de `engagement::saisie::Carte`) : elle se relit telle quelle, chaque mois la porte
comme un terme, avenants compris (`stock::Objet::vue`), et la carte se calcule comme elle se calculait ; un métier
choisi ensuite la retire (`Carte::reprendre_le_cadre` au premier mois, l'avenant qui change le métier après lui), et le
cadre se lit alors de lui seul. Un montant (le taux d'une ligne, sa base, son montant,
le salaire du mois) a sa forme (`Forme::Montant`) : la page l'écrit comme ses montants (« 140,00 »), et il se tape
avec une virgule ou un point. Une valeur
faite de parties (le préavis : son type, puis ses dates quand le type en a) a sa forme (`Forme::Parties`, ses parties
sous `parties` de la route etat) : le dessinateur la fait saisir partie par partie. Un choix d'une case de la boîte
d'un geste ouvre de même les cases du geste qui ne valent que pour lui (`ouvre` d'un `routes::ouverture::Choix` : la
nature d'un contrat repris, `importation-nature`) : la boîte ne montre que les cases du choix fait, se redessine quand il
change, et ce qu'elle cache ne part pas. Les jours d'une ligne partent tous
dans sa première clé de jours ; le moteur les range par mois (`ligne::ranger`) et tient ensemble la quantité d'une ligne
et celle de chacun de ses jours (`LignePaie::jours_tenus`). Une grandeur s'écrit elle-même dans la réponse (des
cachets en entier) ; la page montre ce qu'elle reçoit. **Une fiche se rend comme une carte** : la route `fiche`
(`routes::fiches::rendue`) rend une fiche telle qu'on la saisit (`{nom, cle, changements}` : ce qui est saisi, posé sur
la fiche enregistrée comme à l'écriture et comme sur la carte, une case qu'on ne nomme pas gardant sa valeur ; sans
`changements`, telle qu'elle est enregistrée, ses anomalies comptées comme la pastille de sa ligne), ses seules cases
ouvertes (`fiches::montres`), dans l'ordre de `champs-base.json`, chacune son
libellé, sa forme, sa place (de base, ou « Avancé » quand la table la dit avancée), son aide, sa valeur, ses choix (les
`libelles` de la table), ses temps et sa faute, en mots ; son en-tête entier (titre, note, où lire le coût de l'année,
« Annuler ») et l'encart de ses erreurs ; l'historique de ses cases datées, en mots. Une case de route n'a qu'un dessin,
`caseDeRoute` (`js/avance.js`), que la carte, la fiche, la boîte d'un geste et « Pour démarrer » appellent avec leurs
données, dans la grille de la carte ; la page relit les cases par `lireLesCases` ; ce qu'on
tape repart à la même route, qui redit les cases, leurs fautes et l'encart : un seul appel. L'écriture reste
`enregistrer-fiche`. Les trois fiches passent par là, et la case que « Pour démarrer » fait remplir (`case_rendue` de
`pour-demarrer`, avec ce qui l'enregistre, `enregistrer` : la route et la fiche, la case partant dans ses
`changements`). « Avancé » ne s'ouvre que sur un écart, et c'est la route qui le dit (`avance_ouvert`, d'après
`Champ::ecart`), jamais le dessin d'après une valeur présente. Ce que la route récrit de la saisie, elle le nomme
(`reecrites`), et la page le montre tel qu'elle le rend : les quinze chiffres d'un NIR collé se répartissent entre le
numéro et sa clé, le métier choisi remplit l'intitulé, le PCS-ESE, le statut et les classements (`emplois::resoudre`) ; ce
que le moteur écrit à l'enregistrement dans une case vide (le département et le pays de naissance lus dans le NIR,
`SorteDeFiche::deriver`), la route le propose avant (`prerempli`). Une case qui renvoie ailleurs le dit
(`routes::fiches::RenvoiDeLaFiche` : les métiers, l'option de la déduction forfaitaire de l'employeur). L'en-tête d'un
salarié dit son coût de l'année, ce qui se fait depuis sa fiche et, neuf, la demande qui le fait remplir par la personne
(`fiche-demander`). **La mise en page est dans la donnée** : chaque case de `champs-base.json` nomme son bloc
(`bloc`, un des `blocs` déclarés pour sa fiche, dans leur ordre : la table se range bloc par bloc) et sa largeur
(`largeur`, `declarations::champs::Largeur`) ; la route les rend, avec l'exemple d'une case vide, et le dessin pose un
titre quand le bloc change. **La forme d'une case n'est pas dans la donnée** : son type la dit (`droit::fiche::SorteDeCase`),
et la route rend un montant, un taux, un nombre écrits à la française (« 29 848,68 », « 17,5 »), qu'elle relit tapés
ainsi. Une case faite de cases rend ses parties (`routes::fiches::PartieDeLaFiche` : chacune ses
choix, son aide, si elle est ouverte ; une clé que la route ne décrit pas se garde à l'écriture), une liste de cases
ses rangées ; ce que le moteur sait d'une case vient avec elle (`dit`, `prerempli`, ses choix) : la convention et
l'Urssaf se choisissent dans les listes du moteur, le taux AT/MP dit sous lui ce qui manque et, dans son « i », ses lignes, son risque et où lire la notification (`routes::atmp::dit_de_la_case`), la taxe sur les
salaires n'ouvre que les questions que sa conclusion pose et dit ce qui en découle, le modèle du bulletin se coche
entre ses deux modèles (`boutons`), chacun avec son bulletin d'exemple, que la route nomme par la route qui le rend, sa charge et son adresse
(`routes::ouverture::DocumentMontre`), et sans choix écrit montre coché le simplifié, qu'il n'écrit pas tant qu'on
n'en coche pas un autre. Sur la fiche d'un salarié, les deux
pays se choisissent dans leurs listes (la table « Pays » de la DSN, le COG de l'INSEE) ; avec un pays de nationalité de
la liste, la nationalité DSN s'en déduit, ne s'ouvre pas et se dit sous le pays ; le métier se choisit dans ceux d'une
fiche ; la complémentaire santé dans les niveaux du barème du jour (ou dit pourquoi elle ne se choisit pas ici) ; les
jours travaillés se cochent dans ceux que leur forme déclare (`Declaree::valeurs`).
**Un écran se rend comme une fiche** : la lecture qui rend l'écran de sa place le dit dans sa fiche
(`catalogue::Ecran::Rendu(place)`, affichage `rendu`), et le dessinateur le pose tel qu'elle le rend
(`poserLEcranRendu`, `js/avance.js`), sans la nommer ; un écran qui s'ouvre en boîte d'un geste (`catalogue::Ecran::Boite`,
affichage `boite`, que la page lit au plan des routes pour le geste qui l'appelle) rend en plus son titre et le mot qui la referme
(`routes::ecran::EcranEnBoite`), et le même dessinateur le pose dans la boîte (`ouvrirLEcranEnBoite`). L'écran rendu (`routes::ecran::EcranRendu`) a une seule forme,
dont chaque partie ne s'écrit que s'il en a : ce qu'il dit en tête (ses encarts) ; ses rangs
(`routes::ecran::RangDeLEcran`), chacun son titre, ce qu'il dit, sa pastille et son état, le document qui s'y regarde
(`routes::ouverture::DocumentMontre`, que la fenêtre sert à son adresse par la même route) et ses gestes
(`GesteDeRoute`, chacun sa boîte) ; ses cases (`routes::fiches::CaseDeLaFiche`, sous la clé de l'écran) et l'historique
de ses cases datées ; et le geste qui enregistre ses cases (`routes::ecran::EnregistrerLEcran` : la route, sa charge, et
le champ où vont les cases, chacune sous sa clé), dont la route rend l'écran enregistré. Sa lecture reçoit le mois de
l'onglet Engagements quand sa fiche prend un `mois`. Un fichier que la personne choisit sur son poste est une forme de case
(`Forme::Fichier`, les types qu'elle admet dans la fiche) : il part en base64, comme la ligne de commande le donne.
Un dossier du poste aussi (`Forme::Dossier`, `Legende::dossier`) : il se tape comme un texte ; la fenêtre qui a le
sélecteur de dossier du système (son geste `choisir_dossier`, que seule la fenêtre Tauri pose) l'ouvre d'abord quand
le geste en a la question (`QuestionDuDossier`), puis la boîte la pose avec le chemin choisi ; annulé, rien ne s'ouvre.
Le bouton qui fait partir une boîte est le libellé du geste, ou celui que la route lui donne (`bouton`).
Configuration › Signature & tampon a des rangs (route `identite`, l'image par `identite-image`). **Un geste peut
nommer son aperçu** (`apercu` du `GesteDeRoute`, une lecture, `Ecran::Lecture`) : à chaque case changée de sa boîte, le
dessinateur l'appelle avec la charge en cours et pose sous les cases ce qu'elle rend, ses phrases et son image
(`montrerLApercu`) ; poser une image le fait (`identite-allegement` : ce qu'elle pèse gardée ou allégée, et l'image
qui se poserait, le même calcul que `poser-identite`). Configuration ›
Organismes et contrats a des cases : un contrat par case, ses parties à saisir (l'organisme, la référence), ce que les
textes en donnent dit dessous ; un écran où rien ne se saisit n'a pas de geste qui enregistre. Configuration › Mots de
passe a des rangs (route `coffre-etat`) : le mot de passe du logiciel, chaque service du coffre, le
compte Google (dit sans réseau ; « Vérifier » l'essaie, par `google-etat`) ; un mot de passe s'y tape dans une case
masquée (`Forme::MotDePasse`), et un geste qui exige celui du logiciel porte sa demande (`demande`), que la page fait
taper dans sa boîte du mot de passe avant de partir. Un geste dont la route est avancée se range sous « Avancé » de son
rang, pour tout écran rendu. **Quitter sans
enregistrer** se demande d'un seul mécanisme, celui du dessinateur (`js/avance.js`) : chaque écran qui se saisit est
retenu tel qu'il s'ouvre (`retenirLEcran` : le bloc de ses cases, ce qu'elles disent à l'ouverture, ce qui l'enregistre,
ce qui le reprend quand on jette), et chaque sortie de la page (un onglet, un sous-onglet, une autre fiche, le mois,
« Les compagnies », le geste d'un rappel, la boîte de l'ouverture qui se ferme) passe par `quitterLEcran`, qui ne
demande (`demanderSiEnregistrer` : enregistrer, jeter, ou rester) que pour un écran dont les cases ne disent plus ce
qu'elles disaient. Sont retenus : un écran rendu qui a un geste qui enregistre, les trois fiches (où la frappe montre
aussi « modifié » et « Annuler », `quandChange`), et chaque liste de « Pour démarrer » (un geste qui redessine l'écran quitte d'abord ses écrans retenus :
`quitter` de `brancherLesGestes`). La boîte d'un geste ne l'est
pas : elle a son « Annuler ». Fermer la fenêtre par son bouton, revenir aux compagnies et redémarrer pour la mise à
jour y passent aussi (`avantDeQuitter`, `js/demarrage.js`) ; une fenêtre que le système ferme n'arrive pas à la page.
**Le texte d'une convention se lit dans le logiciel, à côté de lui** (route `convention`, une lecture qu'aucune place
n'appelle : `Ecran::Lecture`) : la route rend le plan, l'article ouvert en blocs tels que la DILA les livre
(`droit::texte_de_convention::BlocDuTexte`), ses liens (chacun sa charge et l'adresse de sa page), les endroits du passage
qu'elle surligne et les cases qui ne portent qu'un nombre. **Un endroit de la convention a une seule adresse**,
`/convention?idcc=…&article=…&passage=…` (`droit::texte_de_convention::adresse`, au-dessous de l'engagement : un avis de
la paie la garde telle qu'elle se fabrique), la même dans la fenêtre du poste et dans un navigateur : son chemin est
nommé une fois (`droit::texte_de_convention::CHEMIN`, que `routes::convention` reprend pour le serveur et la fenêtre
Tauri), ses paramètres sont les clés de la charge (`CLES_DE_L_ADRESSE`, que `routes::convention` tient égales aux champs
de sa charge au compilateur) ; la fenêtre en fait la charge, que la route lit aussi strictement que celle
de `/api/convention` (un paramètre inconnu la refuse, et la page dit le refus), joue la route et pose sa réponse dans sa page (`convention.html`), que
`js/convention.js` dessine en marquant les endroits qu'elle nomme, sans rien chercher ni appeler aucune route. Un lien
qui l'ouvre dans un nouvel onglet (`target="_blank"`) ouvre, dans la fenêtre Tauri, une seconde fenêtre du logiciel,
« Convention », qu'on ferme ou garde à côté ; la fermer ne ferme pas le logiciel, fermer le logiciel la ferme
(`fenetre/src/main.rs`).

## L'engagement : un objet, ses paies validées dans le fichier de leur mois

L'engagement est au centre (crate `engagement`, `atelier/sources/engagement/`). Il vit dans
`engagements/AAAA-MM.json`, le fichier **du mois où il commence**, et nulle part ailleurs ; un engagement de
novembre à janvier est un seul objet de `engagements/2026-11.json`. Ses paies n'y sont pas : chacune vit dans
`paies/AAAA-MM.json`, le fichier du mois payé (`engagement/src/paies.rs`, `{"mois", "paies": [...]}`), une entrée
par engagement désignée par son salarié et son numéro de contrat, et sous `versions` la paie de ce mois de chaque
version passée ; `engagement::paies` seul lit et écrit ce fichier, dans le même brouillon que l'engagement.

- **Sa forme** (`engagement/src/stock.rs`) : son premier mois en clair (salarié, spectacle, `debut`, `fin`, lignes de
  paie datées…). Un terme du contrat (nature, salaire, durée du travail, emploi, spectacle… : `engagement::saisie::Groupe::Terme`) qui change
  ensuite s'écrit sous `termes`, une liste datée par terme (`[{"depuis": "AAAA-MM-JJ", "valeur"}]`, la forme de la
  configuration ; `null` : retiré), et vaut de son jour au changement suivant : le mois de la carte qui le change est le
  « à partir de » (le 1er, ou le jour dit). Ce qu'un mois d'après dit de lui seul (lignes, congés pris, primes, rupture)
  s'écrit sous `faits`, à ce mois. Le salarié, les bornes et le numéro de contrat sont ceux de l'engagement dans tous
  ses mois (`saisie::Groupe::Partage`). La vue d'un mois se lit à la date, sans relire les mois d'entre-deux : chaque terme au dernier
  jour du mois, les faits du mois ; un contrat d'usage sans faits ce mois-là prend les jours que le planning du dernier
  mois qui en dit y met ; un contrat au mois dont un terme change dans le mois y porte l'avenant daté
  (`date_modification`, et `avant` quand il change en cours de mois), déduits. Le fichier d'un mois porte aussi les
  défauts du mois (`taux_cachet`, `date_paiement`).
- **Le mois de l'écran** (`Stock::vue_du_mois`) : le fichier du mois et chaque engagement d'un mois d'avant qui court
  encore, vu ce mois-là. L'écran lit et écrit cette vue (`stock::ecrire_la_carte`, `stock::poser_la_saisie`) ; chaque engagement y retrouve
  son objet (numéro, puis salarié). Un engagement validé ne change pas par ce chemin.
- **Ses états** (`engagement/src/etats.rs`), chacun son type : **en saisie** (`EnSaisie` : calculé à mesure pour
  l'écran, rien ne part de lui ; dans son mois, sa carte ne lit des autres que les cartes validées de son salarié, comme
  sa validation, et n'ajoute rien à ce qu'elles lisent : les paies précédentes du mois, les trajets, l'abonnement et les
  kilomètres déjà pris, `engagement::charger_donnees`, `engagement::engagements`) ; **validé** (`Valide` : « Valider l'engagement » écrit sous `valide` la date, le numéro
  de sa version et sa saisie telle qu'elle était, et dans `paies/` une paie par chapitre, avec son prélèvement à la
  source et les fiches que son calcul a lues) ;
  **documents partis** pour un mois (`Partis` : le bulletin, le certificat Congés Spectacles et l'AER du mois sont
  partis au salarié). Seul un engagement validé donne une paie à qui fabrique un document : tout document se fabrique
  depuis les paies écrites (`etats::validees_du_mois`) ; un état lit ce que le mois a versé et déclaré
  (`etats::verses_du_mois`) ; aucun ne recalcule. Deux états de plus, à part :
  - **importé** (`engagement/src/importe.rs`, la clé `importe`) : tiré par l'import des pièces d'un autre logiciel,
    validé et documents partis (ce qui en est parti, c'est l'import lui-même). Il se lit, ne se modifie pas et ne se
    recalcule jamais : il ne touche aucun mois de la saisie (`stock::Objet::couvre`), donc aucun calcul ne le refait,
    aucune déclaration ni aucun document ne le prend, et l'écran ne peut ni le réécrire ni en poser un double. Son numéro de
    contrat est celui que la DSN déposée lui a donné (S21.G00.40.009). Il compte dans les cumuls des annexes 8 et 10
    (`engagement/src/cumul.rs`) et dans les numéros pris. Ce qu'il a versé compte comme ce que versent les paies
    validées pour les calculs qui lisent le salaire d'un autre mois, par un seul lecteur (le panier,
    `variables::VariablesDUnePaie::versees`, qui rend `etats::PaieAnterieure`) : le salaire des indemnités journalières d'un arrêt,
    le salaire de référence et la rémunération du contrat du solde de tout compte, les cumuls de l'année civile
    (déduction forfaitaire spécifique, heures supplémentaires, exonération des heures en plus). Ce lecteur prend ses
    paies telles que les pièces les disent (`importe::PaieReprise`), sans les ranger ni rien calculer d'elles : une
    nature encore à dire, le barème ou la convention de leur mois ne font refuser aucun de ces calculs. Le calcul qui les
    lit note leur empreinte (`reprises <mois> <salarié>`, comme `paies <mois> <salarié>` pour les validées, et `paies-regularisees <mois> <salarié>` pour les seules
    validées de ses contrats qui se régularisent (pas d'artiste), que la régularisation du plafond lit sans calculer les autres, et
    `paies-intermittentes <mois> <salarié>` pour celles de ses contrats d'intermittent, que l'année de sa retraite
    complémentaire lit). Une paie reprise et une paie validée du même contrat le même mois refusent, en nommant le mois et le contrat :
    une paie ne se compte pas deux fois. Une grandeur que ses pièces ne disent pas (son brut, la déduction qu'il a
    retenue) ne se devine pas : le calcul refuse en nommant le mois ; pour les cumuls de l'année, la fiche du salarié
    dit ce que l'ancien logiciel avait cumulé à la reprise (`cumuls_reprise`, `droit::fiche::CumulsReprise`), qui vaut
    pour les mois d'avant sa date. Le compteur de congés ne le lit pas : la fiche reprend celui de l'ancien logiciel
    (`conges_reprise`).
  - **non actif** (`etats::NonActif`, la clé `non_actif`) : un engagement dont quelque chose est parti ne se supprime
    plus ; « Retirer cet engagement » (route `retirer-engagement`) le rend non actif. Il garde ses versions, ne se calcule
    plus, n'entre dans aucun document ni aucune déclaration ; le moteur dit ce que sa désactivation rend faux (un mois
    déclaré à corriger). Un engagement dont rien n'est parti se supprime, même validé, et rend son numéro. Dans un mois
    dont la DSN ne se remplace plus, la DSN suivante en annule les montants (`produire_regularisations::annulations`) :
    un versement de correction daté de la fin de son propre mois, la différence de RNF en S21.G00.50.002, ses
    rémunérations et ses bases déclarées reprises en négatif à leurs périodes, un bloc 56 de type 03 pour un indu
    seulement. Ce n'est pas la forme que la fiche net-entreprises 898 demande pour un contrat déclaré à tort (blocs 41
    et 40 à la nature 90, bloc 62 au jour du début, motif 999 ; montants datés du mois de l'erreur ; RNF et PAS par un
    bloc 56 de type 01, fiche 1821), qui ne s'écrit pas : la norme dit la date de S21.G00.41.001 (« la date de
    survenance du changement de caractéristique du Contrat »), mais aucun texte déposé ne dit ce que porte le bloc 40
    d'un contrat de nature 90. Une fin corrigée se déclare par un bloc 62 dans la DSN suivante (fiche 1722), et la
    correction l'écrit ; mais seul un engagement non actif voit annulé ce qu'une DSN a déclaré pour un mois.
    « Modifier l'engagement » refuse donc d'en changer le salarié ou de le sortir d'un tel mois, et dit quoi faire
    (`routes::regularisation::refus_non_declarable`).
- **Les versions datées** : tant que rien n'est parti d'un engagement, il se modifie librement, sans historique. Dès
  qu'un envoi est parti sur sa version, une revalidation qui le change garde la version d'avant dans l'engagement
  (`versions`, sa saisie), datée, ses paies sous son numéro dans le fichier de leur mois ; le présent prend le numéro suivant. Ce qui est à refaire (`etats::a_refaire` : avenant, DPAE,
  bulletin rectificatif, DSN) se tire de la comparaison entre le présent et la version sur laquelle chaque envoi est
  parti. L'engagement ne lit jamais le journal : le moteur lui passe ce qui est parti (`engagement/src/departs.rs`).
- **Chaque document se fabrique à son départ** (`routes/src/gestes/depart.rs`) : la DSN à son dépôt (`fabriquer_dsn`, route
  `depot-apercu`, la DSN désignée par son mois), dès qu'un engagement du mois est validé, sans attendre DPAE ni contrat, après les bulletins du mois qui manquent ; le bulletin et le certificat
  Congés Spectacles à l'envoi des documents (`fabriquer_documents`), qui écrit dans la paie le numéro du bulletin
  (`N/AAAA`, la suite de l'année, après le plus haut que porte une paie de l'année, importée comprise) et le premier
  N° CE (`etats::poser_numeros_des_documents`). Un bulletin parti dont la paie change ensuite a son rectificatif, sous
  le numéro suivant, l'original gardé ; un engagement dont aucun bulletin n'est parti a son bulletin ordinaire, du mois
  d'origine. Après la veille de l'échéance, un mois déclaré ne se redépose plus (`AnnuleRemplaceHorsDelai`) : sa
  correction part dans la DSN d'un mois suivant (`declarations::produire_regularisations::regularisations_pour`). La DSN d'un mois déposée par l'ancien logiciel ne
  se refait pas ici (règle 4) : ce que la saisie ajoute à ce mois se déclare dans la DSN suivante. L'AER ne se fabrique
  pas : France Travail la renvoie, et elle se vérifie contre les paies écrites.
- **Une pièce partie dont le fichier manque se refait pour se lire** (`depart::piece_partie`, route `piece-partie`, que
  la page appelle avant d'ouvrir le chemin rendu ; l'Historique liste ce que le journal dit parti, fichier présent ou non, et un mois y lit aussi
  les signalements de ses jours). Elle se refait par la fonction qui l'a fabriquée, depuis ce que sa ligne du journal
  porte : les engagements dans la version qu'elle a emportée (`versions`), au jour et à l'heure où elle a été écrite (le
  journal des écritures, `dsn-ecrites.json`, sinon l'instant de la ligne ; `socle::temps::pendant`), sous le numéro
  d'ordre de sa ligne. Se refont ainsi la DSN mensuelle (avec les arrêts qu'elle reporte et les corrections qu'elle
  portait), la DPAE (son `.zip`, son récapitulatif), les signalements d'amorçage, d'arrêt, de reprise et de fin de
  contrat, le contrat et l'avenant (et leur description gardée), le bulletin, le rectificatif et le bulletin d'origine
  gardé à côté de lui, le certificat Congés Spectacles, et l'archive du mois. Ce qui a une empreinte au journal (DSN,
  DPAE, signalements, contrat et avenant partis à la signature) se vérifie par elle, un contrat aussi par les clauses que
  sa ligne a notées : une pièce refaite qui ne dit pas ce qui est parti s'efface et la page dit que le fichier manque.
  L'exemplaire contresigné est le contrat parti, octet pour octet, plus la mention de l'artiste (une mise à jour
  incrémentale, `fabrique_pdf::marquage::contresigner`) : il se refait du contrat parti et de la mention notée. La fabrique des PDF est déterministe (date de
  création fixe), rien n'y dépend de l'heure de la machine. **Ne se refait jamais ce qui vient de dehors** : les bilans et comptes rendus ; l'AER se relit dans `retours/` (l'archive du retour
  46) et se range comme à sa relève. Règle 4 : une pièce refaite se lit, elle ne repart jamais ; ce qui repart se
  fabrique à son départ. Un annule-et-remplace de signalement ne se refait pas : sa ligne ne dit pas ce qu'il remplaçait.
- **On compare toujours au dernier papier signé, et un seul papier attend sa signature : le plus récent** (Léandre,
  06/12/2026 ; code civil, art. 1193, `reference/sources/code-civil/articles-20261203.md` : un contrat ne se modifie
  que du consentement des deux parties). Rien n'est signé et l'engagement change : le contrat se refait, le nouveau
  annule et remplace celui qui est parti, quelle que soit sa date de début (`ARefaire::Contrat`) ; jamais d'avenant à un
  contrat pas signé. Le contrat est signé (ici, hors du logiciel, ou repris) : un avenant, numéroté après le dernier
  avenant signé, qui compare au dernier papier signé tel qu'il est parti, jamais à une version enregistrée sans envoi
  (`ARefaire::Avenant`, `etats::version_du_papier`). Un avenant parti pas signé, et l'engagement change encore : il se
  refait sous son numéro et dit tout ce qui change depuis le papier signé ; l'engagement revient à ce que dit le papier
  signé : rien à signer, et l'avenant n'attend plus. **Une seule décision** le tient, pour chaque engagement :
  `engagement::etats::etat_des_papiers` (le dernier papier signé, le papier qui attend, ce qu'il reste à faire, ou ce
  qui ne se compare pas, dit sur ce contrat seul) ; la boîte, l'étape Contrat, l'horloge, `avenant-apercu`, les gestes
  qui envoient et `contrat-recu` la lisent. Ce qui est parti à signer se lit une fois, à la lecture du journal
  (`envois::journal::noter_ligne`, ce qui a servi le salarié est parti, `papier_parti`) : chaque papier, contrat ou
  avenant, avec sa signature lue sur sa propre ligne (`envois::etats::papier_signe`), son rang et sa version
  (`engagement::departs::Papier`, `Departs::papiers`) ; c'est ce que la décision lit, et rien d'autre. Un papier remplacé
  ne se note plus reçu signé : ce qui revient se range sur la dernière ligne qui a fait partir le papier
  (`journal::rattacher`), et seuls les papiers que la décision dit attendus attendent (`EtatDesPapiers::demandes`,
  `envois::etats::signatures_attendues`). Un papier imprimé qui attend et se refait a pu revenir signé sans que le
  logiciel le sache : il pose sa question (`EtatDesPapiers::a_demander`), et aucun geste ne le refait sans la réponse
  « non » (`ChargeSignature::non_signes`) ; les autres papiers du geste partent. Un avenant parti sans numéro ne se
  place pas (`envois::ligne::PieceDuContrat`) : la décision dit sur ce contrat ce qui ne se compare pas (`AFaire::Inconnu`).
- **Un contrat rompu n'a pas d'avenant** (code du travail L. 1243-1, `reference/sources/code-du-travail/`) : la rupture
  d'un CDD avant son terme met fin au contrat signé, elle ne le modifie pas. Une saisie qui ne diffère du contrat parti
  que par sa rupture (le motif, la fin et le préavis qu'il appelle, les jours d'après la fin retirés) ne le rend pas à
  refaire signer (`engagement::etats::seule_la_rupture`, lu par `routes::etapes::a_refaire_du_mois`) ; ce qui change en
  même temps (un taux) en fait un avenant.
- **Un contrat signé hors du logiciel a ses avenants** (`engagement::signe_ailleurs` : commencé avant le logiciel, ou
  repris d'un ancien logiciel ; code du travail R. 1221-40). Il ne se fait pas signer ici ; ce qu'il disait est ce que dit
  le premier mois de l'engagement, puis la version de son dernier avenant parti. Un terme daté depuis (`termes` de la
  saisie) en fait un avenant à signer (`etats::a_refaire`, `ARefaire::Avenant { depuis: None }`), qui ne cite aucun
  article : chaque terme qui change se dit en clair, l'ancienne valeur, la nouvelle, à partir de quand
  (`versions::termes_changes`, `documents::avenant::changements_en_clair`, le paragraphe `{{modification.phrase}}` du
  modèle d'avenant, `{{avenant.reference}}` : « commencé le 01/03/2022 »). Le PDF du contrat signé, déposé par la
  compagnie dans `salaries/<clé>/contrat-du-<début>/` (le chemin que rendent `avenant-apercu` et
  `etat-par-engagement`, la fenêtre l'ouvre), part joint à chaque avenant envoyé ; le logiciel ne le lit pas.
- **Une paie validée est écrite** (`etats::tels_qu_ecrits`, la seule lecture des engagements d'un mois) : la validation
  valide l'engagement et ses mois, ses chapitres, d'un coup (`etats::valider`) ; elle calcule et écrit la page de
  chacun de ses chapitres, une fois (Léandre, 08/12/2026 : « la carte de décembre, elle est déjà écrite. C'est pas
  qu'elle est calculée à chaque fois qu'on l'affiche »). **Ses chapitres** vont jusqu'à sa fin, sans dépasser douze mois devant le geste qui les donne
  (Léandre, 08/12/2026 : « quand on fabrique un bulletin, on écrit les 12 mois suivants s'ils ne sont pas écrits ») :
  la validation, douze mois après le mois validé ; la fabrication des bulletins d'un mois, douze mois après lui, pour
  chaque engagement en cours, qui calcule et écrit la page de ceux qu'elle ajoute, sous la validation de l'engagement
  (`etats::EnValidation`), comme la validation (`etats::prolonger_les_chapitres`) ;
  jamais la date du jour. L'engagement les garde sous `valide` (`stock::Validation::chapitres_jusqu_a`) ; au-delà, il
  ne touche aucun mois (`stock::Objet::couvre`) : ni paie, ni déclaration. **Rien ne se calcule à la lecture** : la
  validation porte `chapitres_jusqu_a` (`stock::Objet::valide_par_chapitres`) et a écrit la page de chacun de ses
  chapitres ; un chapitre sans page est une erreur, qui remonte. Une validation de l'ancienne forme (écrite sans cette
  clé, quand la validation n'écrivait ses pages que jusqu'au présent) se réécrit dans la neuve à l'ouverture qui suit
  la mise à jour : **après une mise à jour, le livre se rouvre une fois** (`etats::apres_une_mise_a_jour`). La trace de
  l'ouverture note la version du logiciel qui l'a rouvert (`gestes::ouverture::Trace::version`, absente d'une trace
  d'avant) ; une version qui manque ou qui diffère de `logiciel/VERSION` rouvre, dans une marche, chaque engagement
  valide de chaque salarié (`etats::rouvrir`) depuis le premier mois dont ni le bulletin ni la DSN ne sont partis, et
  la version ne s'écrit qu'une fois la marche finie. Le contrat qui part n'écrit aucune paie : la
  version sur laquelle il part a écrit les pages de ses chapitres, et l'avenant suivant les relit telles qu'elles
  sont écrites (`etats::paie_ecrite_relue`) ; une version de l'ancienne forme qui n'a pas écrit la page du mois qu'il
  cite dit, en clair, les termes que sa saisie écrite date (`versions::termes_changes`), sans rien calculer. **Un
  chapitre qui ne se calcule pas s'écrit refusé**, à la place de sa page (`paies::Chapitre`, `paies::RefusDuChapitre`) :
  la validation et la prolongation écrivent chaque chapitre, page ou refus ; la lecture du mois le dit sur la carte de
  ce chapitre, et la fabrication d'un document de ce mois pour son salarié refuse en le nommant ; les bulletins des
  autres salariés se fabriquent sans lui (`gestes::depart::fabriquer_documents`), et la DSN du mois refuse en le nommant. La DSN n'écrit aucune paie : à son dépôt, les bulletins du
  mois qui ne sont pas encore fabriqués se fabriquent d'abord, dans le même geste (Léandre : « Quand on fabrique la DSN,
  on ferme aussi le mois, c'est-à-dire qu'on fabrique aussi tous les bulletins par le même geste »), après les refus
  qui ne lisent pas les paies, et elle se fabrique depuis les paies écrites ; son aperçu ne fabrique aucun bulletin et
  ne note que le fichier déjà noté qu'il refait (`gestes::depart::DsnPour`). Sa note porte les numéros des bulletins du
  mois qu'elle porte, rectificatifs compris (`pieces_ecrites::PieceNotee::bulletins`) : elle est à jour tant que ceux du
  mois sont ceux-là, comparés par valeur, sans qu'aucun ne manque (`etats::BulletinsDuMois`), et qu'elle corrige les
  mêmes versions. Rien ne
  recalcule une paie écrite à la lecture, ni une règle, ni la saisie d'un mois. Pour la changer, on rouvre l'engagement, on le modifie, on le revalide : la revalidation ne
  recalcule que les chapitres que le changement de sa saisie touche, comparée par valeur à celle qu'elle remplace
  (`etats::ChapitresTouches`, Léandre, 08/12/2026 : « si je modifie dans novembre, ça devrait toucher que novembre ») :
  chaque chapitre se compare champ par champ, tel que chacune des deux saisies le dit (`stock::Objet::vue`), jamais en
  bloc ; un fait d'un mois (ses lignes, ses congés) touche ce mois seul ; un terme qui y change (le groupe `Terme`, la
  catégorie cadre, le métier créé choisi, que ce soit par la carte ou par un avenant) touche ce mois et ceux d'après ;
  une borne du contrat (`debut`, `fin`) qui change touche à partir du mois de la plus tôt des deux, l'ancienne et la
  neuve ; un autre salarié ou un autre numéro, c'est un autre engagement : tout ; jamais un mois d'avant, sauf un
  chapitre d'avant écrit refusé, qui se réessaie à chaque revalidation (`etats::paies_a_valider`). Le compteur de
  congés suit : la page d'un chapitre que le changement ne touche pas relit le compteur que la page d'avant tient pour
  elle, et seul ce compteur change, sauf si sa paie le lit (des congés pris, le solde d'un contrat qui finit), qui se
  recalcule alors (`etats::paies_a_valider`) ; il suit aussi le salarié dans ses autres engagements (un CDD puis un
  CDI), sur leurs chapitres écrits d'après, ce compteur seul (`etats::le_compteur_suit`). Les autres pages restent telles qu'elles sont écrites, et
  aucune ne s'efface d'un mois qui reste son chapitre ; une paie partie touchée suit le rectificatif et la DSN qui
  annule et remplace. Un imprévu saisi après, ou un taux de PAS reçu, rouvre de même, dans le geste qui l'écrit, chaque
  engagement du salarié qui a un chapitre écrit à partir du mois qu'il touche (`etats::rouvrir`) : ce chapitre et ceux
  d'après se recalculent ; le taux de PAS, depuis le mois d'avant celui où il vaut (une paie se paie parfois le mois
  suivant, et le taux qui vaut est celui du jour du paiement), et dans la même marche que le taux qu'il écrit
  (`gestes::taux_pas::enregistrer`) : si la réouverture échoue, ni le taux ni un chapitre ne s'écrit. Une ligne AT/MP
  qui change (le siège ou un autre établissement, quelle que soit sa source) rouvre, dans le geste qui l'écrit, ce
  qui n'est pas parti de chaque salarié, à partir du mois de la ligne (`routes::atmp::recalculer_ce_qui_n_est_pas_parti`,
  `etats::rouvrir_ce_qui_n_est_pas_parti`) : tant que la DSN d'un mois n'est pas partie, sa paie prend le taux en vigueur.
- **Modifier…** : une case changée sur la carte d'un engagement validé s'écrit dans son brouillon
  (`enregistrer-saisie`, `stock::CarteEnBrouillon`), posé par-dessus lui : l'écran le montre et le calcule à sa place,
  avec les autres cartes telles qu'elles sont validées (`routes::mois::apercu`, Léandre, 11/12/2026), et les totaux du
  mois comptent sa paie validée (« Ce qui n'est pas validé n'existe pas » : le net à virer est celui que « Préparer les
  virements » vire) ; l'engagement reste validé, et seul compte pour les autres cartes, ce qui s'écrit et ce qui part. « Annuler » (`annuler-modification`) l'efface ;
  « Modifier l'engagement » (`modifier-engagement`) l'écrit à sa place et revalide. Si ce qui est parti le demande, la route rend un avertissement et n'écrit rien sans `confirme` ; la
  revalidation garde telles qu'elles sont écrites les pages des chapitres que le changement ne touche pas, et fait une
  version si quelque chose est parti sur elle.
- **Le numéro de contrat** (`engagement/src/numeros.rs`, règle 4) s'écrit dans l'engagement à sa validation
  (`numeros::a_la_validation`) : le suivant du plus haut que portent, pour le même salarié et la même année, les
  engagements et ce qui est parti. Tout ce qui part (le contrat signé ou imprimé, la DPAE, la DSN, le bulletin) le lit
  là. Tant que rien n'est parti sous lui, un engagement dont le salarié ou le début change en reçoit un nouveau ; dès
  qu'un envoi l'a porté, il ne change plus. La norme n'exige aucune suite continue (S21.G00.40.009, CCH-12).

## La ligne de paie datée

Le fichier de saisie ne décrit pas un engagement par ses dates et son lieu,
mais par ses **lignes de paie** : « 4 cachets à 130 € au Théâtre 71 le 14, 15,
17, 18 ». Une ligne est un groupe de cachets, à un taux, à un endroit, à des
dates. Deux villes, deux lignes — et c'est une seule paie, donc un contrat, un
bulletin, une AEM. Le format est dans le `README.md`.

Ce que ça impose au moteur :

- `jours_des_lignes` (`engagement/src/lib.rs`) est le **seul endroit** qui sache où
  chercher les jours d'un engagement : dans ses lignes de travail (une ligne de frais ni une mention n'en font
  aucun, `LignePaie::fait_des_jours`), et nulle part
  ailleurs. Une ligne de frais n'a donc pas de lieu (rien ne le lirait) ; un repas ou une nuitée hors de la
  métropole dit son territoire, qui change sa limite (`ligne::Frais::territoire`, sous « Avancé » : `ligne::Cle::place`).
  Chaque ligne de frais s'exonère à sa limite. Au-delà de trois mois sur un même lieu, la limite d'un grand déplacement
  baisse (`ligne::PalierDAffectation`) : la ligne choisit son palier (`ligne::Frais::affectation`, sous « Avancé »), sinon
  le moteur additionne les jours d'affectation du salarié (le temps passé sur place) sur le lieu que le contrat écrit ce jour-là
  (`engagement::affectation` : ses seuls engagements qui portent un frais de déplacement, tous les jours de la période
  de chacun, suspensions comprises, BOSS § 1300, et ceux de ses lignes de frais de déplacement ; ses engagements valides se lisent une fois, `Stock::mois_valides`, et la paie note leurs jours,
  `affectations <mois> <salarié>`) ; deux passages sur un lieu séparés de plus de trois mois font deux affectations, le
  compte repart à zéro (décision de l'éditeur, 30/11/2026). Le non-cumul des indemnités de repas et de restauration (arrêté du 4
  septembre 2025, art. 3 ; BOSS § 170) vaut pour « une même période de travail », que le logiciel ne sait pas : le calcul
  ne le tranche pas, l'aide de la ligne l'explique et la compagnie choisit (`Limites::regle_a_dire`). La lecture d'un engagement (`Engagement::nouveau`) passe par lui, et le décompte des droits (`cumul.rs`)
  lit ce qu'elle a lu.
- **Une seule écriture.** `Engagement` exige
  `lignes` ; `cachets` et `heures` en sont **dérivés** (l'AEM, le bloc 53 de
  la DSN, le plafond et `cumul` les lisent toujours), `taux_cachet` est le
  taux de la première ligne `cachet`. Un
  engagement portant `dates`, `cachets`, `heures` ou `taux_horaire` est
  refusé, avec ce que le moteur a vu et ce qu'une saisie porte.
- Une date de ligne est une `engagement::ligne::DateDeLigne` : nue (un jour), ou détaillée
  `{"jour": …, "quantite": …, "heures": …, "lieu": …, "detail": …, "cases": ["amplitude"], "facture": …}` (`JourDeLigne`, chacun ne
  s'écrivant que s'il est dit ; `cases`, les cases que le jour coche, `CaseCochee`, absente d'une ligne écrite avant
  elles ; une ligne de frais de déplacement écrite avant que ses cases se cochent jour par jour (repas, nuitée, double
  résidence, journée à l'étranger) les porte sur elle : elle se lit, à la porte, ces cases portées sur chacun de ses
  jours, `engagement::ligne::Frais` lu par sa forme écrite, et s'écrit ainsi au premier enregistrement ; `facture`, la facture du jour, par unité, d'un frais qui la prend (`prend_la_facture`) : ce qui dépasse sa limite est sans cotisations jusqu'à elle ; un frais sans
  jour les garde sur lui, sous sa ligne ; `heures`, les heures par unité du jour d'une ligne qui dit ses heures :
  leur place n'a qu'une règle, `engagement::ligne::UnitesEtHeures::tenue`, à la porte comme là où la carte se lit avec
  sa rubrique (`engagement::stock::Objet::vue`) : jour par jour sur une ligne qui se compte jour par jour et a des jours
  du mois où sa carte vit, quand aucun n'a les siennes chacun recevant celles que la ligne porte, la ligne portant
  celles que ses jours font (`UnitesEtHeures::heures_de_ses_jours`), qu'elle n'écrit pas sur elle ; une semaine, un
  mois, une ligne sans jour du mois les disent sur elles, en tête de leur Détail ; un jour d'un mois suivant n'en porte
  jamais : elles se saisissent quand son mois vient, et ce mois-là ses jours prennent celles que la ligne portait en
  tête (`engagement::lignes_du_planning`) ; une ligne écrite avant les disait sur elle seule, et se lit telle, ses
  heures portées sur ses jours là où sa rubrique se lit ; une indemnité kilométrique écrite avec des jours se lit sans
  eux) ;
  une date détaillée est une date, tout ce qui parcourt des jours continue de marcher sans le savoir.
- **Le détail inscrit au contrat** (Léandre, 29/11/2026) : chaque jour d'une ligne de travail dit, s'il le veut, ce que
  le contrat en écrit après sa quantité (`detail`, un texte libre : « 18/11/2026 (1 cachet de répétition, 2 services de
  répétition de 3 heures) », la quantité dans le mot de sa rubrique, `engagement::calcul::mot_de_la_quantite` ; un
  contrat refait le dit ainsi, même parti avant (Léandre, 29/11/2026 : « ça enrichit »), `documents::avenant`). Seul le contrat le lit : le changer demande un avenant, jamais un
  bulletin rectificatif ni une DSN (`LignePaie::sans_le_detail`, que la comparaison des paies prend). Le lieu se dit
  aussi jour par jour, dans ce détail : la ligne n'a plus de colonne « Lieu » (`ligne::Cle::place`, rendue) ; la case du
  lieu de son premier jour, quand il n'en dit pas d'autre, est celle du lieu de la ligne, que chaque jour suivant qui
  n'en dit pas prend (`routes::mois::JourRendu`) : la forme écrite ne change pas.
- **Des lignes qui ne changent pas le contrat** (Léandre, 29/11/2026 : « des choses qu'on doit changer mais qui n'ont
  pas besoin de refaire un contrat ») : une rubrique livrée rangée dans `hors_du_contrat` de `rubriques-base.json`, avec
  le texte qui fait de son droit un effet de la convention ou de la loi (`droit::catalogue::HorsDuContrat`). Ses lignes
  s'ajoutent, changent ou se retirent sur un engagement validé sans avenant : le contrat ne les compare pas
  (`engagement::etats::carte_du_contrat`, que `a_refaire` et `mois_du_changement` prennent). Un contrat fabriqué après
  elles (rare : on ne refait pas un contrat après le bulletin) les imprime avec le reste de la paie, son brut et son net
  compris (Léandre, 29/11/2026 : « au pire oui y aura un nouveau montant ») ; seuls les jours du contrat, qui disent le
  travail convenu, ne les comptent pas. La paie, le bulletin (rectificatif s'il est parti) et la DSN les lisent comme
  les autres. La forme écrite d'une compagnie ne change pas : la clé est dans la donnée livrée.
- **Des heures déjà comptées** : une rubrique livrée rangée dans `heures_deja_comptees` de `rubriques-base.json`, avec le
  texte qui dit que ses heures sont des heures déjà travaillées (`droit::catalogue::HeuresDejaComptees`). Le seul chemin
  qui le lise est celui où les heures d'une ligne se comptent (`Rubrique::heures_par_unite` : zéro heure par unité) :
  ses lignes n'entrent ni dans les heures déclarées, ni dans celles des annexes 8 et 10, ni dans celles du mois, ni dans
  les heures de travail du bulletin, ni dans la durée quotidienne (`engagement::duree`).
- **Une ligne qui dit un nombre et ne paie rien** (Léandre, 29/11/2026 : « Heures de nuit ») : une rubrique de nature
  `mention` (`droit::catalogue::NatureDeRubrique::Mention`), saisie par sa quantité et ses jours du mois
  (`engagement::ligne::Mention`, `FormeSaisie::Mention`). Elle n'a ni taux ni montant : l'engagement la range à part de ses
  lignes payées (`Engagement::mentions`), que lisent le brut, les cotisations, la DSN, l'AEM, les Congés Spectacles et
  les droits, et qui ne la contiennent donc pas ; elle ne fait aucun jour du contrat (`LignePaie::fait_des_jours`), n'a pas
  de planning, et la paie écrite la garde (`FormeDEngagement::mentions`, écrite quand il y en a) : le bulletin la dit en
  nombre du mois, dans sa période (« Heures de nuit : 3 h », `documents::bulletin::mentions`).
- **Une ligne heures × taux horaire × pourcentage** (Léandre, 29/11/2026 : « Majoration heures de nuit ») : une rubrique
  en heures saisie par ses heures et son pourcentage (`engagement::ligne::MajorationDHeures`). Son taux horaire n'est pas
  une case : il se lit des lignes d'heures de la carte (`ligne::lignes_d_heures`, `ligne_majoree`), et les suit. Quand
  elles n'ont qu'un taux, elle n'écrit rien et le lit ; quand elles en ont plusieurs, elle écrit le taux qu'elle majore,
  choisi dans la liste fermée des leurs (`majore`, `ligne::taux_des_heures` ; la route rend la case et ses choix,
  `routes::mois::CaseDuTauxMajore`, seulement alors) : une ligne se désigne par son taux, jamais par son rang, qui change
  quand une ligne d'avant se retire. Le taux écrit qui n'est plus celui d'aucune ligne d'heures rend la liste, et la
  majoration seule refuse en le disant. L'engagement la compose en ligne payée
  (`PaiementDeLigne::HeuresMajorees`, heures × taux horaire × part, au centime comme toute ligne) ; sans ligne d'heures,
  elle ne se calcule pas et le dit, sur elle. Le bulletin dit ses heures et le taux appliqué (« Majoration heures de nuit,
  1 h à 15,00 × 15 % », C. trav. R. 3243-1, 5° ; `ligne::TauxDeLigne::Majore`). Le pourcentage qu'un texte fixe seul au
  métier de la carte (`droit::minima::PourcentageReleve`, dans ce qu'il fixe à tout un personnel,
  `RubriqueDUnPersonnel`) remplit la case d'une ligne neuve (`routes::mois::avec_les_pourcentages`), qui se change.
- **Une quantité par jour** (Léandre, 25/11/2026) : une ligne qui se compte jour par jour (des heures, des cachets, des
  journées, des services, un forfait) a une quantité par jour du mois. La porte des lignes (`LignePaie::jours_tenus`,
  `ligne::ranger`) ne compare la ligne reçue à rien d'autre qu'elle-même : quand aucun jour ne dit sa quantité (des
  dates nues), la quantité de la ligne se répartit sur eux, le reste sur les premiers (10 h sur 3 jours : 4 · 3 · 3) ;
  quand des jours disent la leur et que la quantité est absente ou égale à leur somme, les jours comptent : la quantité
  est leur somme, un jour qui n'en dit pas est vide (5 · 3 · 2 avec 10 reste 5 · 3 · 2 ; 4 · 3 · 3 puis un jour ajouté :
  4 · 3 · 3 · vide, 10) ; quand elle en diffère, elle a été tapée et se répartit sur tous les jours (5 · 3 · 2 avec 12 :
  4 · 4 · 4), ce que disaient les jours étant remplacé sans refus (on change de rubrique en tapant la quantité). Quand
  les jours comptent, une quantité de jour dans une autre unité que la ligne, sur une ligne qui ne se compte pas jour par
  jour, ou sur un jour d'un mois suivant se refuse en le nommant. **En cachets, en journées, en services, et en nuitées, en
  doubles résidences, en jours d'installation ou en journées à l'étranger, une par jour coché** (Léandre, 30/11/2026, #753 ; 06/12/2026, #859 :
  « un jour une nuit » ; un repas se tape, un jour en compte un ou deux) : sur une ligne dont l'unité se compte une par
  date (`QuantiteDeLigne::par_dates` ; pour un frais, ce que compte l'unité de sa limite, `UniteDUnFrais`, une nuit ou un
  jour ; la même que pour les lignes du planning), la quantité que personne ne dit s'écrit avec
  la carte, une par jour coché, et un jour qui n'en dit pas en prend une (16 jours cochés : 16 cachets ; un 17e : 17).
  Aucun texte ne fixe un cachet par jour : c'est une proposition de saisie, qu'une quantité tapée remplace, et le calcul
  ne lit que la quantité écrite. **Une seule forme écrite** : des
  dates nues et un total veulent dire « le total réparti ainsi » ; une ligne ne porte la quantité de ses jours que
  quand ils en diffèrent (un jour modifié, un jour vide), et dès qu'un jour dit la sienne, un jour qui n'en dit pas est
  vide (`LignePaie::quantites_des_jours`, que lisent la route et le contrôle des 10 heures par jour,
  `engagement::duree`). Une ligne lue (route ou fichier) et renvoyée telle quelle ne change donc rien,
  `copier-engagement` compris. Ce qui lit la quantité d'une ligne
  (bulletin, DSN, AEM, Congés Spectacles, contrat) lit son total.
- **Ce qu'on tape sur une carte, c'est le mois de cette carte** (Léandre, 18/12/2026 : « le nombre d'heures qu'on tape
  soit lié au mois en cours », « on doit aller dans le mois suivant pour taper les heures du mois suivant », « dans les
  CDDU, j'aime bien pouvoir taper l'engagement en entier à cheval sur plusieurs mois ») : sur la carte de janvier, on
  coche tous les jours de l'engagement, février compris (le planning) ; la quantité d'une ligne est celle de janvier, et
  se répartit sur ses jours de janvier seulement. Un jour d'un mois suivant ne porte pas de quantité : la carte de son
  mois le prend (`engagement::lignes_du_planning`), une par jour quand l'unité se compte ainsi
  (`QuantiteDeLigne::par_dates`), sinon vide (pas « 0 h ») : la carte est à compléter tant qu'on ne l'a pas tapée. Un engagement qui a une
  validation (`Objet::carte_validee`) a été écrit quand cette ligne valait 0 h, sans garder les faits d'un mois qui
  l'égalaient : il la lit à 0 h, telle qu'il l'écrivait. Sous la ligne, la route dit où vont ces jours
  (`routes::mois::LigneRendue::ailleurs` : « 1 jour en février : ses heures se tapent sur la carte de février. »).
- La construction d'un `Engagement` (`engagement/src/lib.rs`) réunit les deux écritures et n'en
  laisse qu'une : `dates_travail` reste une liste de dates triées, le lieu part
  dans `lieux` (`lieu_de()`, `lieux_joues()`). Le contrat groupe les dates par
  lieu ; le lieu ne se déclare nulle part ailleurs (ni DSN, ni AEM, ni DPAE).
- **Une autre écriture ne se lit pas** (`dates`, `cachets`, `heures` ou
  `taux_horaire` sur l'engagement). Le moteur refuse un tel engagement et dit ce qu'une
  saisie porte (`engagement/src/lib.rs`, à la
  lecture d'un engagement sans `lignes` et à la lecture du mois). Ce qui reste
  lu tel quel, ce sont les dates d'une ligne écrites sans lieu (une chaîne) à
  côté des dates détaillées.

## Les métiers, les minima, et les sources qu'on date

Trois fichiers de données livrés avec le moteur, et une règle : **toute
donnée réglementaire part d'une source officielle téléchargée, décrite,
datée, vérifiable**.

- `logiciel/donnees/nomenclature-emplois-ft.json` — les **1 257 codes emploi** du
  spectacle (annexes 8 et 10), **relevés** de la table ART de la DSN
  (`dsn-nomenclatures/table-ART-20260924.txt`, `moteur-atelier extraire emplois`) ; l'annexe vient de la liste France
  Travail de 2016 (1 079 codes), sinon des listes de l'annexe VIII (178). Un code fermé n'y est, avec sa date de fin,
  que si un métier du catalogue l'a pour clé (15) ; les 157 autres codes fermés et les 21 codes de la table qu'aucun de
  ces textes ne range n'y sont pas.
- `logiciel/donnees/emplois-base.json` — **1 030 métiers** en vingt familles, du spectacle vivant, de
  l'audiovisuel, du cinéma, du disque, de la radio, de la télévision, de l'animation et de l'événement (dont 344 clés
  `CAT-` propres au catalogue et 231 emplois permanents, sans annexe). Chaque métier : libellé (et féminin), `emploi` officiel
  (S21.G00.40.006), `pcs_ese` (40.004, depuis les fiches Insee), `statut`
  (déduit de l'annexe, jamais saisi), `cadre_par_defaut`,
  `statut_conventionnel` (40.002 : cadre → 04, artiste et agent de maîtrise
  → 05, administratif non cadre → 06, employé technique → 07 ; une convention dont la règle le dit autrement le dit
  pour elle, `statut_selon_la_convention`, comme `cadre_selon_la_convention`, lus par `Metier::statut_non_cadre` et
  `Metier::cadre_par_defaut` avec la convention de la compagnie),
  `classification_3090` et `minima`. `droit::emplois::resoudre`
  rend sept champs : les six déclarés et le libellé lisible
  (`emploi_affichage`, au féminin si la fiche dit sexe 2). La lecture de l'engagement les
  pose tous les sept sur l'engagement, sauf ce que l'engagement écrit
  lui-même (un `emploi` écrit à la main ne garde pas le libellé du métier) ;
  `emplois::emploi_de` les reporte sur la fiche de cet engagement, et le contrat lit
  le libellé de là. Le cadre se combine au statut.
  **Le métier est celui de l'engagement**, pas de la personne : la carte le choisit dans les métiers de la compagnie
  (Configuration › Métiers, `routes::metiers::metiers`, la liste que la route etat rend), un autre se refuse en disant
  d'aller l'y ajouter (`engagement::carte::Changements::appliquer`) ; une carte de CDDU qui nomme son salarié prend le
  métier de son dernier contrat, d'ici ou repris d'un ancien logiciel, quand il est dans ces métiers
  (`engagement::carte::dernier_contrat` et `engagement::carte::metier_de` : le début le plus tard, puis le fichier du mois le plus tard, puis
  le rang ; le dernier contrat qui ne se lit pas arrête la recherche, sans rien refuser, et la carte le dit), sinon la
  paie prend l'emploi de sa fiche. La
  PCS-ESE, le code France Travail, les statuts et le cadre se lisent de son métier, jamais de sa carte. **Le métier
  d'une paie se lit par un seul chemin** (`droit::emplois::metier_paye`, `SalarieDuContrat::metier_de_la_paie`) : celui
  que la carte choisit (la fiche du contrat le porte, `SalarieDuContrat::metier_de_la_carte`, que
  `engagement::calcul::fiche_de_l_engagement` pose), sinon celui que nomme le code déclaré de la
  fiche (une reprise, une paie importée). **Toute paie calculée écrit son métier** avec sa fiche, tel que le calcul l'a
  lu, celui de la carte ou celui du code déclaré (`SalarieDuContrat::fige`, la clé `metier` de la fiche écrite, un
  `MetierFige`), ou qu'il n'en avait aucun (`aucun`) ; la relecture d'une paie écrite le prend de là, sans rien relire
  d'aujourd'hui. Une fiche écrite sans cette clé l'a été avant qu'elle s'écrive : la relecture le relit de la carte, et la
  comparaison de deux fiches (`SalarieDuContrat::lit_comme`) ne le compare pas. Le minimum, les rubriques prévues, les cases du métier, la liste de l'annexe 8
  (`caisse_conges`), la prime d'ancienneté, les statuts de la DSN et l'annexe d'un conseil le lisent là ; le code
  déclaré ne se lit que pour ce qui se déclare (40.005, l'AEM, la DPAE, l'import), car celui d'un métier `CAT-` est son
  voisin et celui d'un métier créé, sa copie.
  **Une fonction qu'une convention nomme et que la nomenclature de France Travail n'a pas** (l'accordeur, le nacelliste,
  Léandre, 29/11/2026 : « rattachés à un code voisin, information grise ») est au catalogue sous un code qui lui est
  propre (`CAT-` et son nom, `CodeEmploi::propre_au_catalogue` : ni un code de la nomenclature, ni celui d'un métier
  créé) et déclare le code voisin que l'éditeur choisit, avec la phrase qui le dit (`FicheDuCatalogue::code_declare`,
  `CodeVoisin`, lu par le même `Metier` : `Metier::code_emploi_ft`) ; sa `note` dit pourquoi ce voisin. La carte d'un
  engagement de ce métier porte cette phrase en information (`Avis::info`, `informations` de la route `mois`).
  **Un code que la table ART a fermé** (sa date de fin, `EmploiFt::fin` : PRO080, le prompteur, fermé le 12/10/2020)
  ne se déclare plus. Il ne reste dans la nomenclature que si un métier du catalogue l'a pour clé : ce métier déclare,
  comme un `CAT-`, le code ouvert voisin que l'éditeur choisit (TEC680, technicien prompteur), avec sa phrase
  (`BaseEmplois::tenue` exige ce voisin, et le refuse fermé) ; les autres codes fermés ne se choisissent plus. Un
  métier créé ne déclare pas un code fermé (`MetierCree::declarer`), et une carte sans métier déclare le code déclaré
  du métier de la fiche (`Metier::code_emploi_ft`). **Un `CAT-` dont la table a maintenant le code** devient ce code.
  Un test de structure tient que chaque code que le
  catalogue déclare est ouvert dans la table (`chaque_code_declare_par_le_catalogue_est_ouvert`).
  **Un emploi permanent du spectacle** (l'ouvreur, le caissier, le serveur de cabaret, le chargé de diffusion : ticket
  #790) est au catalogue sous un code propre (`CAT-`), **sans annexe** (`FicheDuCatalogue::annexe` vide) ni code voisin
  (`BaseEmplois::tenue` tient les deux ensemble) : aucune annexe de l'assurance chômage ne le range. Il déclare
  « 999SPT » (CCH-18, `Metier::code_emploi_ft`, comme sa nature au mois), son statut est technicien (tout ce qui n'est
  pas artiste) ; il n'est jamais le contrat d'un intermittent ni du personnel des Congés Spectacles
  (`caisse_conges::intermittent`, `personnel_du_spectacle`), et **un CDD d'usage sur lui se refuse au calcul**
  (`caisse_conges::usage_refuse` : l'accord du 24/06/2008, art. 3.3.1 et annexe C, et la 3090, annexe 1, art. 4.3).
  Sa copie (un métier créé) n'a pas de code déclaré, jusqu'à ce que `MetierCree::declarer` lui en donne un.
  **Un métier de la compagnie se crée en copiant un métier** (Léandre, 20/11/2026 : « On copie et on modifie ») :
  `metier-cree` copie un métier du catalogue ou déjà créé, le nomme et dit s'il est cadre ; `metier-modifie` change
  ensuite son nom, son féminin, le cadre, et sous « Avancé » l'emploi déclaré, la PCS-ESE, le code France Travail (que
  l'annexe et le statut suivent, `MetierCree::declarer`) et le classement conventionnel ; un métier du catalogue ne se
  modifie pas. Le métier créé (`droit::emplois::MetierCree`, `config/metiers-crees.json`, lu par
  `mur::metiers_crees`, une fois par geste, `LuDeLaCompagnie::metiers_crees`) a la fiche d'un métier du catalogue et se lit par le même chemin
  (`CodeEmploi::metier`). **Le métier appartient à l'engagement** (Léandre, 01/12/2026) :
  l'engagement garde la ligne de chaque métier créé que ses cartes choisissent, telle qu'il l'a choisie
  (`engagement::stock::Saisie::metiers_crees`, prise de la liste quand l'écriture de sa carte choisit un code que rien
  de l'engagement ne nomme, `stock::figer_les_metiers`, puis gardée tant qu'elle le nomme ; revenir au code de sa
  validation en reprend la ligne ; ni l'écriture d'un autre engagement, ni une
  validation, ni une version partie ne la reprennent à la liste) ; la vue la pose sur la carte
  (`saisie::Carte::metier_cree`, une clé portée, `#[portee]` : ni écrite ni rendue), et le métier d'une carte se lit par elle
  (`Carte::metier_lu`, `CodeEmploi::metier_tel_que_choisi`, puis `Engagement::metier`, déjà lu). Modifier une ligne de
  la liste ne change donc que les cartes qui la choisissent ensuite ; une saisie écrite avant sans ces lignes lit la
  liste telle qu'elle est pour le code qu'elle nommait déjà, jusqu'à ce que sa carte choisisse un métier ; son code, `CIE-` et un numéro, ne s'écrit jamais comme un code de
  la nomenclature, et ne masque donc aucun métier du catalogue ; la DSN déclare son code France Travail
  (`Metier::code_emploi_ft`). Il se propose d'office dans les cartes, et se retire comme les autres (décoché). Il n'a
  pas de minimum relevé (Léandre, 21/11/2026 : « vide, c'est pas le métier original ») : ni la bulle ni l'avertissement
  de minimum ne le comparent à la grille de sa copie (l'engagement garde le métier de sa carte, `Engagement::metier`) ;
  aucun texte déposé n'interdit d'employer sur un métier hors des listes des
  annexes 8 et 10 (elles disent qui relève de l'assurance chômage des intermittents, `caisse_conges::hors_de_l_annexe8`),
  et rien ne se refuse de plus.
  **Le niveau d'un technicien vient de son métier, et se dit sur la carte quand le catalogue ne le sait pas** (Léandre,
  29/11/2026) : aucun texte ne range le métier, il est hors catalogue, ou la grille hésite entre plusieurs de ses
  fonctions (`Classification3090::parmi`, le plus bas pour l'aide seulement : `Metier::niveau_sur`,
  `Metier::niveau_a_dire`). La case « Niveau dans la grille » de la carte (`saisie::Carte.niveau`, un terme, choisie
  parmi les niveaux que le métier peut avoir dans la grille par niveau de la convention du contrat,
  `Convention::niveaux_de_la_grille` et `Metier::niveaux_possibles` ; un autre se refuse à l'enregistrement) ne
  s'ouvre que là, et seulement quand un calcul payé ou une déclaration la lit (`engagement::minima::niveaux_a_dire`,
  `carte::FaitQuiOuvre::NiveauADire`, à côté du métier) : la prime d'ancienneté de l'annexe de la compagnie
  (`clauses::prime_anciennete_possible`), sur un contrat payé au mois seulement (elle ne se calcule pas sur un CDDU), ou
  le statut DSN quand ces niveaux n'ont pas tous la même catégorie (`emplois::categories_des_niveaux`) ; elle se
  revérifie quand ce dont ses choix dépendent change (le métier, le salarié, le spectacle, la nature) : un niveau que la
  carte n'ouvre plus s'efface, un niveau dit à l'instant hors des choix se refuse, renvoyer le même ne dit rien. Ce qu'elle dit est une seule vérité (`Metier::niveau_paye`) : la base
  de la prime d'ancienneté (qui refuse en la nommant quand elle manque, `Classe::CaseExigee`), la catégorie du solde de
  tout compte et du bulletin (`clauses::profil`), et le cadre, le statut conventionnel et la PCS-ESE que la DSN
  déclare (`Metier::cadre_par_defaut`, `Metier::statut_non_cadre`, `BaseEmplois::pcs_par_categorie`, par
  `emplois::resoudre` dans la convention du contrat : un niveau que la convention range « Cadres » se déclare cadre,
  04, 01 et 353c ; « Agents de maîtrise », 05, 04 et 465b ; un niveau « Cadres » déclaré non cadre (40.003 = 04) se
  classe 04 en 40.002, « au sens de la convention collective », et reste cadre de la convention, sauf le classement non
  cadre que le métier dit lui-même (un métier créé) ; un employé d'un métier en 353c, 465b ; la PCS ne change que
  pour un métier du catalogue dont la PCS est une de celles que l'entrée de la table remplace, `PcsDUneCategorie`, ou
  que sa fiche du catalogue dit pour la convention, `pcs_selon_la_convention` : le responsable presse et communication,
  cadre de la 1285, 375b ; `Metier::pcs_ese_dans` est la seule lecture de ces sources) ; une carte qui dit un niveau sans métier le dit du métier
  de la fiche de son salarié, résolu de même, dont il ne prend que la PCS-ESE et les statuts (l'emploi et son libellé
  restent ceux de la fiche). Le minimum de l'aide et de l'avertissement la lit aussi, et la catégorie de `profil` quand
  elle est vide (`Metier::niveau_de_l_aide`, le plus bas sans elle, `Engagement::niveau`) ; la prime, jamais sur le plus
  bas. Le solde de tout compte lit la fiche telle que l'engagement la voit (`engagement::emploi_de_la_carte`). **Vide, la DSN garde le classement du
  catalogue** : c'est une donnée sourcée du métier, pas une absence qui devient une valeur ; elle ne refuse ni ne
  demande rien (la case est là pour qui veut préciser), seule la prime d'ancienneté la demande. La prime ne vise que le personnel
  technique (`Metier::du_personnel_technique` : ni artiste, ni ce qu'un texte range hors de lui,
  `FicheDuCatalogue::personnel_technique`).
- `logiciel/donnees/minima-conventionnels.json` — les grilles de la **3090** (annexes
  1 à 6 et clauses communes ; un technicien se lit, annexe par annexe, dans ce que la convention lui fixe
  (`droit::minima::Convention::releve_du_metier`) : la grille de l'annexe là où elle nomme sa fonction (les annexes 1
  et 3, relevées métier par métier) ou son niveau (les annexes 2, 4 et 5, par `NiveauDeLaGrille`), les clauses communes
  ailleurs, comme à l'annexe 6 du bal, art. 1er ; l'aide et l'avertissement lisent le même) et de la **1285** (ses artistes
  relevés métier par métier, chaque partie — un titre, une grille de l'accord de salaires, un des quatre ensembles des
  musiciens — avec ses montants ; ses emplois autres qu'artistiques par la grille par classement de leur partie
  (`Annexe::par_classement`), un classement par groupe de XI.3, que le catalogue donne au métier, `classement` ; les
  accords suivants sous `accords`, chacun avec sa grille entière et la date où il lie la compagnie, `droit::minima::lie_depuis`)
  et de la **3252** (ses fonctions relevées métier par métier dans leur annexe, chaque montant repris de sa ligne dans
  ses grilles, une ligne par fonction, `LigneReprise` ; un métier qu'elle ne relève pas dans l'annexe de la compagnie se compare à
  sa grille de fonctions, `engagement::minima::minimum_dans`).
  `engagement::minima::avertissements` compare chaque ligne à son plancher et
  rend une phrase : un salaire sous son minimum ne se refuse pas. **Toute inconnue tire vers le bas** :
  jauge minimale, palier du mois pour un barème trimestriel, la plus basse
  des annexes quand la fiche Employeur ne dit pas la sienne
  (`annexe_convention`), l'échelon d'un emploi autre qu'artistique de la CCNEAC quand la fiche ne le dit pas
  (`echelon_ccneac`, un entier de 1 à 12, attribué par l'employeur, X.4.1, Léandre, 30/11/2026) : chaque minimum
  d'un échelon attend la case de la fiche (`MinimumDeLAnnexe::si_salarie`) et peut valoir tant qu'elle ne dit pas un
  autre échelon (`MinimumDeLAnnexe::peut_valoir`, `FicheLue`) ; l'avertissement compare au plus bas, l'échelon 1, et
  l'aide dit les douze, ou celui de la fiche et son minimum quand elle le dit.
  Sauf l'ancienneté, que seule la compagnie connaît : l'ancienneté dans le poste
  (`poste_depuis`) partout où un minimum en dépend (la grille administrative
  de la 3090, les conditions `anciennete` des grilles) ; sans la case, le
  minimum refuse en la nommant, jamais « aucune ancienneté » : l'avertissement de la ligne le dit et la demande, le
  reste du mois se calcule (une aide ne ferme jamais le mois : `engagement::minima::minimum_dans`, un refus
  `Echec::manque_une_case` ; une panne remonte). Un salaire payé à une unité de temps (la journée, la semaine, le
  mois : l'unité de sa rubrique) dont les heures se saisissent se compare, ramené à l'heure, au minimum horaire.
  **Ce que la convention fixe au métier** (l'aide d'une ligne de paie, un « i » au bout de la ligne ; Léandre,
  28/11/2026) : `metiers` d'une convention de cette table relève, pour un métier (ses codes du catalogue), **chaque
  annexe dont le texte le nomme**, sous le nom qu'elle lui donne, et dans chacune chaque rubrique qu'elle prévoit pour
  lui, sous le nom qu'elle lui donne (« Cachet par représentation », « Cachet de base des journées de répétition ») et
  payée par **la rubrique du catalogue qui a le même sens** (le « Cachet par représentation » est le `cachet`) : une
  rubrique neuve seulement quand aucune n'a ce sens, jamais une rubrique d'un autre sens ; l'aide dit le nom du texte.
  Chaque rubrique dit le texte de salaires qui fixe ses minimums (`texte` : le plus récent qui en dit quelque chose,
  que l'avertissement cite), ses minimums (ce que chacun paie, son palier et ce que ses bornes
  comptent, son montant) et ses règles sans montant. **Un montant n'a qu'une place** : le repas, la nuitée, le petit
  déjeuner seul et les primes d'un montant fixe (le panier, l'équipement, la tenue, la participation au jeu) n'ont
  pas de minimum dans le relevé, leur tarif est celui du barème (`tarifs_conventionnels`, daté, une valeur tirée d'un
  accord de salaires du jour où il lie la compagnie), que l'aide, l'avertissement et le calcul lisent par
  `engagement::tarif_conventionnel` (`engagement::minima::minimum_de_la_rubrique`), au jour où le calcul le pose
  (`engagement::jour_du_tarif`) ; l'aide cite les passages de la source des tarifs qui portent ce montant
  (`engagement::tarif_et_passages`), et une règle dit « le tarif de la convention » sans le recopier ; une autre rubrique sans minimum (le salaire du metteur
  en scène, « sur la base du Smic horaire », annexe 1, titre VI), ou que l'annexe ne prévoit pas pour le métier, n'a
  pas de minimum de la convention : l'aide dit « Il n'y a pas de minimum fixé par la convention pour ce métier. », et
  rien d'autre ; l'avertissement sonne quand même sous un plancher, sans refuser, selon ce en quoi la ligne se déclare
  (`droit::catalogue::Rubrique::declaree_en`) : des heures sous le SMIC (`sous_le_smic`, ses heures réellement faites),
  un cachet sous le plus bas cachet que la convention fixe, toutes ses grilles comprises (son relevé, dans l'annexe de
  la compagnie ou, sans elle, dans toutes, ceux d'une répétition ou d'un service isolé compris)
  (`engagement::minima::plancher_des_cachets`), en disant d'où vient le plancher et en demandant si l'on est sûr ; un
  montant que l'annexe fixe à la répétition de tous ses artistes (`annexes.<a>.repetition`, que lisent les autres
  métiers), ou à une grille de cachets d'autres métiers (`annexes.<a>.cachets.<grille>`, le palier qui finit où finit
  le minimum, ou la part de ce palier que le texte fixe, `part`), ou à plusieurs métiers sans palier
  (`annexes.<a>.montants.<clé>`), se reprend de là (`droit::minima::MontantDuMinimum`, `Convention::montant_du`).
  Un montant que le texte fixe « sur la base d'un minimum » et que ses accords datent à part de leurs grilles (la prime
  de feux de la 1285, XVI.5, au 01/09/2026 quand les grilles de l'accord valent au 01/08) vit au barème, qui le date,
  et le minimum du relevé le reprend sans le recopier (`{"tarif": …}`, `droit::minima::TarifRepris`) : il se lit au
  jour de la paie ou de l'aide, dans les tarifs du barème (`engagement::minima::tarifs_repris`, qui ne les lit que si un
  minimum en reprend un, `droit::forme_bareme::Tarifs::du`), et une ligne au taux vide ne le prend pas
  (`engagement::AU_TARIF` ne le nomme pas) ; l'aide dit le minimum, l'avertissement compare.
  **Une journée que le texte paie en plusieurs cachets ensemble** (« Journée de 2 services (montant à verser sous la
  forme de 2 cachets) », la journée avec un service de répétition et un service de représentation : 1285, X.3.3 et
  X.3.4) a un minimum qui nomme ses cachets, une rubrique par cachet (`journee`, `droit::minima::JourneeEnCachets`),
  écrit sous la rubrique de l'un d'eux : il ne vaut pour aucun cachet seul (`RubriqueDeLAnnexe::minimum_pour` ne le
  compte pas, ni le plancher des cachets, puisque le texte n'écrit pas la part d'un cachet), et son palier et
  l'abattement d'une catégorie y comptent comme pour un cachet (`MetierDansLAnnexe::journee_pour`). Un jour où les
  lignes de la carte paient exactement ces cachets-là (`engagement::minima::journees_de_la_carte`, leurs jours et leurs
  quantités par jour), leur somme se compare au plus bas de ce que la convention permet pour eux ce jour-là, sous
  chaque lecture : sur chaque partie qui vaut, sa journée quand elle en fixe une pour ces cachets, sinon la somme du
  plus bas de chacun chez elle (`minimum_du_jour`) ; pour un métier qu'elle ne relève pas, le plus bas de ses journées
  pour ces cachets et de ces cachets au plancher des cachets (`plancher_du_jour`). Ces cachets ne se comparent pas un
  par un ; une ligne qui a d'autres jours se compare cachet par cachet pour eux seuls, et la phrase les nomme. Un plus
  bas qui ne se sait pas ne fait rien sonner ; un tarif que ce que la compagnie a posé empêche de lire, l'avis le dit
  avec le jour et les lignes. Un jour d'un seul cachet se compare comme tout cachet.
  Un cas que le texte nomme sans montant qui se lise (une case vide de sa grille, un nombre abîmé) est un minimum sans
  montant : il peut valoir comme un autre, le plus bas ne se sait donc plus, et ni l'aide ni l'avertissement n'en
  annoncent un plus haut (`RubriqueDeLAnnexe::minimum_pour`, `sans_montant_qui_peut_valoir`) ; l'aide dit que le texte
  n'en donne pas le montant, une fois, et pourquoi (une case vide, un nombre abîmé) est sa note, pour le relevé
  (`MinimumDeLAnnexe::note`). Une ligne de salaire
  (en cachets, en heures, à la journée : `Rubrique::declaree_en`) dont une date est une fête que la loi rend chômée (le
  1er mai, `droit::feries::chome_de_droit`, `JourChomeDeDroit`) porte une information, chiffrée pour elle, sans rien
  pré-remplir ni refuser (Léandre, 29/11/2026) : les règles du relevé qui le disent (`RegleDeLAnnexe::chome_de_droit`),
  puis le salaire d'une unité de la ligne (`engagement::minima::jours_chomes_de_droit_travailles`) ; chaque passage
  cité est un lien à part, comme dans l'aide, résolu quand l'avis se fabrique (`droit::source::lus`, `TexteALire`) : ce que
  la loi dit de ce jour et de ce jour travaillé (la source de `chome` et de `si_travaille` de `feries-base.json`, L3133-4
  et L3133-6, qui vise tout salarié occupé ce jour, sur Légifrance), puis chaque passage des règles, la convention
  ouverte à son article. **Chacun porte son passage** : la convention, l'article de son texte servi
  (`conventions/`) et le texte recopié, que la route `convention` surligne (un test le retrouve dans l'article,
  `chaque_source_est_un_texte_depose_et_sa_citation_s_y_lit`, et le montant dans le passage,
  `chaque_minimum_releve_pour_un_metier_est_dans_son_passage`). Rien n'y rattache un métier à une ligne que le texte ne
  lui donne pas. **Chaque minimum à palier dit ce que ses bornes comptent** (`compte`,
  `droit::minima::CeQueComptentLesPaliers`), tel que son texte le dit, et le code ne nomme aucune rubrique : **les
  représentations du salarié dans le mois, sur ses cartes validées et la carte qu'on remplit** (`representations_du_mois`, une grille « par
  mois » ; `engagement::minima::compte_du_salarie`, les cachets de la rubrique `droit::catalogue::CACHET`, le cachet de
  répétition n'en est pas une : `droit::minima::CompteDuMois`), **les heures par semaine du contrat**
  (`heures_par_semaine_du_contrat`, la grille salle/cuisine/plonge de la 3090 : `droit::minima::HeuresDuContrat::du_contrat`
  lit la case « Heures par mois » comme la DSN et les congés la lisent, `droit::natures::Nature::heures_par_mois_du_contrat`,
  et la ramène à la semaine par la seule conversion, `droit::natures::heures_par_semaine`, 12/52 au centième, L3242-1
  par INFÉRENCE ; l'avertissement et l'aide la lisent de la même carte que les représentations, `engagement::minima::compte_du_salarie` (la carte de la paie, la carte visée de la charge ; une carte neuve ne la dit pas) ; un contrat qui ne la dit pas
  ne choisit aucun de ces paliers (`droit::minima::LePlusBas::NeSeComptePas`) : l'avertissement demande la case, et
  l'aide dit chaque taux sans en choisir),
  ou ce que le logiciel ne compte pas (`non_compte` : les
  journées de répétition du spectacle entier des abattements des annexes 1, art. 2.13, et 2, que le mois ne voit pas
  en entier ; les représentations prévues au contrat, annexe 1, art. 1.6 ; une grille qui ne dit pas sur quelle
  période) : tous ses paliers peuvent alors valoir, et le plus bas se compare (`MinimumDeLAnnexe::peut_valoir`). Sans
  compte (une carte sans salarié, un mois qui ne se lit pas), l'aide dit le plus bas de tous les paliers. La convention est celle du contrat, la même pour l'aide et
  l'avertissement (`engagement::minima::convention_du_contrat`). **Une règle se range au niveau où le texte la pose,
  s'écrit une fois, et l'aide la dit une fois, à ce niveau** (Léandre, 29/11/2026). Quatre niveaux, du plus large au
  plus étroit : **la convention** (ses clauses générales, `a_tout_un_personnel` de la convention) ; **l'annexe et son
  personnel** (`a_tout_un_personnel` d'une annexe) ; **un genre de spectacle de l'annexe** (`Annexe::genres`,
  `droit::minima::GenreDeLAnnexe` : les métiers que son texte y range, le théâtre musical et le théâtre de l'annexe 1,
  et ce qu'elle fixe à leur personnel ; un métier de deux genres lit les règles de chacun sous le libellé de chacun ; une
  règle que plusieurs genres disent par la même phrase s'écrit une fois, chaque citation avec son genre
  (`Annexe::a_des_genres`, `droit::minima::RubriqueDeGenres`), et le relevé d'un métier n'en garde que les citations de
  ses genres, sous un libellé qui ne nomme qu'eux) ; **le métier** (`metiers`, une ligne de grille). Aux trois premiers, la règle est une
  `droit::minima::RubriqueDUnPersonnel`, la seule place d'une règle qui vaut au-delà d'un métier, qui dit à qui tel que
  le texte le dit : l'ensemble du personnel, qui vaut pour tout métier, ou les personnels qu'il nomme, tous s'il les
  nomme tous (`APersonnel`) ; et qui le texte en écarte (`sauf`, des métiers et le passage qui les écarte, les
  musiciens du cachet journalier de répétition de l'annexe 4) : le relevé d'un métier écarté ne la porte pas
  (`RubriqueDUnPersonnel::vise`), et rien ne liste d'exception dans le code. Le relevé d'un métier
  (`Convention::releve_du_metier`) porte, au-dessus de ses annexes, ce que la convention fixe à son personnel, puis,
  dans chaque annexe qui le nomme, ce qu'elle lui fixe, ce qu'elle fixe à son personnel, et ce qu'elle fixe au
  personnel d'un genre dont il est, avec ce genre. L'aide (route
  `convention-du-metier`) dit d'abord, une fois, ce que la convention fixe à tout un personnel dont est le métier,
  sous un libellé qui nomme ce personnel ; puis, par
  annexe, deux lignes : l'annexe et le minimum le plus bas qu'elle fixe pour ces représentations (« à partir de »), ce
  à quoi il correspond, puis « voir plus », qui déplie sur place chaque minimum et chaque règle que l'annexe fixe au
  métier, puis ce qu'elle fixe à tout un personnel, sous un libellé qui le nomme avec le genre et ceux que le texte
  écarte (`RubriqueDUnPersonnel::libelle_dans_l_annexe` : « Pour tous ses artistes : », « Pour tous ses artistes, en
  théâtre musical… : », « Pour tous ses artistes, sauf les musiciens : »), chacun avec l'adresse de la convention à son
  premier passage ; un article auquel la règle renvoie n'est pas dans ce qu'elle dit, il est un passage de sa source
  (une règle peut en citer plusieurs) ; une rubrique que l'annexe règle sans minimum ni tarif (une majoration) n'a que ses règles,
  dites d'emblée sous l'annexe, chacune une fois ; les
  représentations du mois ne se disent que dans l'aide d'une rubrique dont un minimum en dépend
  (`RubriqueDeLAnnexe::compte_les_representations`), en tête des annexes qui viennent d'emblée, ou de celles à
  déplier, là où il y en a un, de la même façon ; l'annexe de la fiche Employeur vient
  seule, les autres se déplient (sans annexe dite, toutes). Ce que le relevé note d'une règle (une inférence, ce que
  le texte tait : `RegleDeLAnnexe::note`) ne se dit pas dans l'aide, qui dit le texte. Le relevé
  écrit chaque minimum tel que son texte le dit, même sous le SMIC ; l'aide met par-dessus le SMIC horaire du jour de
  l'aide, celui du calcul (`droit::contexte::Contexte::smic_livre`, lu dans le socle que le barème de l'année reprend,
  sans le taux AT/MP), pour toute convention : un minimum d'une rubrique payée à l'heure qui est plus bas se rend barré,
  avec le SMIC qui s'applique (en gras sur la ligne « à partir de » seulement), et, quand c'est le minimum « à partir
  de » lui-même, la deuxième ligne le dit (« Minimum de la convention sous le SMIC du … : le SMIC s'applique. »,
  `engagement::minima::smic_par_dessus`) ; un
  cachet ne se compare pas au SMIC horaire, comme pour `sous_le_smic`. La forme ne
  contraint pas : sous le minimum, l'avertissement le dit, rien ne se refuse. **Un seul chemin** : pour un métier
  relevé, l'avertissement de minimum ne lit que ce relevé, le même minimum que l'aide
  (`engagement::minima::minimum_de_la_rubrique`), dans l'annexe de la compagnie ou, sans elle, le plus bas des
  annexes qui le nomment ; une rubrique sans minimum pour lui n'a que les planchers dits plus haut. Dans
  la 3090 et la 1285, `metiers` est le seul chemin du minimum d'un artiste : un artiste que rien n'y relève n'est comparé à aucun
  minimum fixé pour son métier ; ses cachets le sont au plancher des cachets de la convention, ses heures réellement
  faites au SMIC (`engagement::minima::sous_le_smic` saute une ligne dont les heures sont au forfait, un cachet) ; les techniciens et les administratifs lisent leurs grilles par niveau (la 3090) ou par classement (la
  1285), par le même relevé.
  **Un métier que le texte nomme sans lui fixer de minimum** (la nomenclature des emplois artistiques de la 1285, XI.2.2 :
  le metteur en scène, le marionnettiste, le conteur…) est relevé dans la partie qui le nomme, sans rubrique
  (`MetierDansLaConvention::ne_fixe_rien`) : l'aide de chaque rubrique de salaire qu'une carte lui propose dit « Il n'y a
  pas de minimum fixé par la convention pour ce métier. », sous ce que la convention fixe à tout son personnel ; il n'a
  ni rubrique prévue ni pourcentage proposé, et ses lignes ne se comparent qu'aux planchers, comme celles d'un métier que
  rien ne relève. Une
  carte propose au-dessus de sa barre rien que les rubriques citées pour le salarié : celles que la convention prévoit
  pour son métier, puis pour sa catégorie, puis pour tout le personnel (`engagement::minima::rubriques_prevues`,
  `MetierDansLaConvention::rubriques_par_etage`), ou, sur une carte au mois, celles que la loi y cite ; et sous la barre
  toutes les autres qui se saisissent, celles que les paies de la compagnie emploient d'abord (Léandre, 02/12/2026 :
  « Toutes les rubriques accessibles, ça doit être la règle », `engagement::proposees`). Une ligne
  que le calcul de ce genre de carte ne paie pas se refuse, sa carte seule, en disant quoi faire (au mois :
  `frais_d_un_mois_paye` ; d'usage : `lignes_d_un_contrat_d_usage`, `Rubrique::hors_d_un_contrat_d_usage`) ; une paie
  écrite se relit sans ce refus (`LectureDesCartes::Relecture`). Ajouter un
  métier, c'est ajouter son entrée, texte par texte.
- `logiciel/donnees/sources.json` — le **manifeste** : pour chaque source, titre,
  éditeur, URL, description, version et d'où on la lit, date de relevé,
  fichier de la copie (dans `atelier/reference/sources/`, versionnée dans le
  dépôt ; l'original d'un organisme privé n'y est pas, seule
  sa transcription), SHA-256, mode de vérification, et
  quels fichiers de données elle nourrit. `moteur-atelier sources --verifier`
  (`atelier/src/sources.rs`) retélécharge et compare ; une source `changee` est à RELIRE
  (`--relever` pose la nouvelle version à côté). Légifrance refuse les
  robots (403) : la copie ne se revérifie pas en ligne, mais la source
  porte un bloc `kali` (IDCC, conteneur, texte) et `atelier/src/releve/kali.rs` lit
  les **livraisons open data KALI** de la DILA
  (`echanges.dila.gouv.fr/OPENDATA/KALI/`, une archive par soir) depuis
  le relevé : fiche de la convention relivrée avec des textes nouveaux,
  texte modifié (état, arrêté d'extension). Un texte dont le titre parle
  de salaires, ou le texte cité, rend la source `changee` ; le reste est
  montré en second. Lecture incrémentale, résumée dans
  `atelier/reference/sources/veille-kali.json` (livraisons lues, liste des
  textes de chaque convention, trous de l'index) ; à la première veille,
  l'index est remonté jusqu'à la dernière fiche de chaque convention.
  L'ouverture d'une compagnie ne fait pas cette vérification
  (`routes/src/gestes/ouverture.rs`) : elle se lance dans le nuage,
  avant chaque publication.
- `moteur-atelier releve-codes` (`atelier/src/releve/codes.rs`)
  — **les articles de loi eux-mêmes**, lus dans la base **LEGI**
  de la DILA (même voie que KALI) plutôt qu'à la main sur Légifrance, qui
  refuse les robots. Tous les textes en un seul passage
  (`atelier/src/releve/codes/textes.rs`) : travail, sécurité sociale, collectivités
  territoriales (le versement mobilité), construction, impôts, et les arrêtés
  et la loi que la paie lit. Trois verbes, sur le dossier des sources :
  - `moissonner` tient à jour l'entrepôt `legi-entrepot/`
    (`atelier/src/releve/entrepot_dila.rs`) : la première fois, ou avec
    `--reconstruire`, l'archive globale défile (1,1 Go, en flux, jamais
    écrite sur le disque) puis **chaque livraison quotidienne depuis sa
    date** ; ensuite seules les livraisons nouvelles se téléchargent. Il garde
    la version *en vigueur* de chaque article — `<ETAT>` à VIGUEUR et
    `<DATE_FIN>` à 2999-01-01, vérifié, parce que le dossier
    `code_en_vigueur` porte aussi les versions périmées —, note au passage
    quel article a changé de version, et depuis quelle livraison, puis écrit
    `releve.json` et `xml/` de chaque texte ;
  - `rapport` écrit le document lisible d'un code à partir de ce qui a été
    moissonné, chaque article cité avec l'identifiant de **sa** version ;
  - `comparer` répond à la question que `moissonner` pose. « Huit articles
    ont changé de version » ne dit pas si le *droit* a changé : il faut
    relire chacun contre sa version d'avant, et **cette version-là ne se
    trouve que dans l'archive globale** — ni le relevé, qui ne garde que la
    version en vigueur, ni l'historique Git, où un relevé précédent portait
    déjà celle d'après. `comparer` va l'y chercher **par son identifiant**
    (jamais par le numéro : l'archive porte plusieurs rédactions du même
    article), la range dans `<code>/xml-anterieur/` et écrit le diff,
    alinéa par alinéa. Il s'arrête dès qu'il les a toutes : comptez un quart
    d'heure. Il compare le `BLOC_TEXTUEL` seul, et le dit.
- `moteur-atelier releve-conventions` (`atelier/src/releve/conventions.rs`) — le texte
  des conventions que cite `sources.json`, tel que le logiciel l'envoie
  (`conventions/<forme>/<IDCC>.json`) : `fichier` (le fabrique depuis la base
  KALI, 180 Mo), `article conventions <IDCC> <numéro>…`, `chercher conventions
  <IDCC> <mot>` (les tableaux en colonnes), `comparer <ancien> <neuf>`.

## Le barème, lu sur un bulletin

Un bulletin d'artiste au cachet, brut 260,00 €, dans la convention 3090 :

| Rubrique | Base | Patronal | Salarial |
|---|---|---|---|
| Maladie maternité invalidité décès | brut | 9,100 | — |
| Prévoyance Audiens | brut | 1,110 | 0,120 |
| Thalie Santé, tranches A et B (deux lignes) | brut, dans la limite de quatre plafonds journaliers | 0,420 | — |
| AT/MP | brut | 1,050 | — |
| Vieillesse plafonnée | brut | 5,990 | 4,830 |
| Vieillesse déplafonnée | brut | 1,480 | 0,280 |
| Retraite complémentaire T1 | brut | 5,740 | 5,300 |
| Famille | brut | 3,680 | — |
| Chômage | brut | 9,750 | 2,400 |
| Autres contributions | brut | 2,416 | — |
| Autres contributions | brut × 1,115 | 0,070 | — |
| Autres contributions | brut × 1,10 | 0,590 + 0,090 | — |
| Congés Spectacles | brut | 15,500 | — |
| Cotisations statutaires CCN | brut | 0,500 | — |
| CSG déductible | assiette CSG | — | 6,800 |
| CSG/CRDS non déductible | assiette CSG | — | 2,900 |

Les taux de vieillesse et de famille sont les taux de droit commun réduits de
30 % : c'est l'abattement applicable aux artistes du spectacle (8,55 × 0,70 =
5,985 ≈ 5,990 ; 6,90 × 0,70 = 4,83 ; 5,25 × 0,70 = 3,675 ≈ 3,680).

**Le plafond de Sécurité sociale est dans le barème** (`plafond_securite_sociale`
: `{"mensuel": 4005, "horaire": 30}`, source BOSS). Le module
(`droit/src/plafond.rs`) ne porte que la règle, et
`calcul::plafond_de_l_engagement` en est la seule source : le bas du bulletin,
les bases du calcul, la DSN et le bordereau la suivent. La règle, telle que
le module la dit avec ses textes (`atelier/reference/sources/`) :

- un **artiste** engagé moins de cinq jours calendaires : 12 × le PSS horaire
  par journée de travail de la paie (arrêté du 24/01/1975, art. 3, al. 2) ;
- tout **autre intermittent** (artiste engagé cinq jours ou plus, technicien) :
  le PSS mensuel au prorata des jours calendaires du contrat dans la période de
  la paie, mois par mois, quels que soient les jours travaillés (CSS R. 242-2,
  I, al. 3 ; BOSS § 700 et 740 ; la tolérance du § 1090 sur les jours
  rémunérés n'est pas appliquée) ;
- un **permanent** : le PSS au prorata des jours de sa période de paie
  couverts par le contrat (CSS R. 242-2), moins les jours d'absence que
  l'employeur ne rémunère pas (R. 242-2, I, al. 4 ; BOSS § 820-920 : une
  suspension non rémunérée, les jours d'un arrêt où le maintien ne verse aucun
  complément, `maintien::DuMois::jours_maintenus` ; aucun dans un mois sans jour
  travaillé où une prime de la carte est versée, § 860 et 920 :
  `conges::plafond_du_mois`) ; à **temps partiel**, proratisé
  aussi à sa quotité (CSS L. 242-8), sauf si la fiche Employeur dit que
  l'établissement y renonce (`plafond_temps_partiel` : « entier ») ; un
  artiste à temps partiel garde le plafond entier (BOSS § 1090). Le choix se
  déclare en `S21.G00.40.084` à partir de P27V01 (`calcul::plafond_temps_partiel`,
  `dsn::proratisation_du_plafond`).

Sur ce plafond s'assoient, pour un intermittent, la vieillesse plafonnée, le
FNAL (`brut_plafonne`, `brut_x115_plafonne`) et le chômage, dans la limite de
quatre plafonds (`brut_chomage`) ; pour un permanent, les tranches et le
chômage, dans la limite de quatre plafonds de la période (`brut_chomage`).

**Le plafond se régularise sur l'année civile** (CSS R. 242-2, II ; BOSS,
assiette générale, § 1220-1250) : les assiettes plafonnées d'une paie se
calculent à un seul endroit, `droit::plafond::assiettes_plafonnees`, qui ne se
calcule pas sans son plafonnement. Une paie qui se régularise (un permanent qui
n'est pas artiste : `regularisation_du_plafond` du barème) prend la somme des
rémunérations sous la somme des plafonds, depuis le 1er janvier ou l'embauche,
moins ce que les paies d'avant ont appliqué (lues dans les paies validées de
l'année, `conges::plafonds_des_mois_anterieurs`, puis les contrats précédents du
mois) : la vieillesse plafonnée, le FNAL, les tranches de la retraite
complémentaire et de la prévoyance, et la part que la CSG abat
(`part_abattue_csg`, un champ de la paie, pas une assiette : rien ne s'y
assoit, la DSN ne la déclare pas ; une paie qui ne l'écrit pas a abattu
toutes ses rubriques soumises, ce que dit sa base de CSG, son brut soumis
abattu plus la prévoyance patronale : sa part abattue est son brut,
`FormeDePaie::part_abattue_csg`). Une tranche
régularisée peut être négative, la DSN la déclare signée. L'artiste garde le
plafond de chaque paie (BOSS § 1250). Le technicien intermittent se régularise
(§ 1220-1230), tous ses contrats à la compagnie confondus, CDI compris : sa
tranche 1 de la sécurité sociale (`brut_plafonne`, sous DFS `brut_plafonne_dfs`
sur le brut abattu) et sa part abattue de la CSG (sur le brut entier, § 290) ;
chaque assiette a son cumul, des seules paies qui la portent
(`droit::plafond::CumulDeLAssiette`, `PorteesParLaPaie`) : sa retraite et sa
prévoyance ont leurs règles (l'année, les tranches journalières) et n'entrent
pas dans la tranche 2, la CET ni la T2 conventionnelle d'un CDI. Les paies reprises
d'un ancien logiciel n'entrent pas dans le cumul (la régularisation commence
au premier mois payé ici) ; le chômage, l'AGS et l'Apec ne se régularisent pas.
Une paie corrigée (une saisie d'un mois passé) n'est pas reprise par les
suivantes : la suivante lit ce qu'elle a appliqué et rattrape l'écart. Une
version qui change le calcul ne refait aucune paie validée : elle est écrite, et
ne change qu'en rouvrant son engagement. Revalidée, une paie dont un montant payé,
cotisé ou déclaré change (sans ses avertissements ni sa part abattue) et qui est
partie devient un bulletin rectificatif, si ce qu'il imprime change
(`etats::meme_bulletin`), et une correction due à la DSN suivante, si ce qu'elle
déclare change (`etats::correction_due`), qui déclare la différence sans réécrire la DSN
déposée ; une modalité mal déclarée (le code du métier, le statut) est corrigée au bloc 41 de cette
DSN, même quand aucun montant ne change (cahier technique, § 2.1.2.5.2 ; `declarations::changements_contrat`), et
« Modifier l'engagement » n'annonce une correction que si la DSN la portera (`etats::correction_est_due`) ; sur un contrat parti dont elle change la rémunération (hors des lignes
d'un arrêt), un avenant, s'il modifie un article (`etats::AvenantModifie`).
Une paie dont aucun montant ne change garde ses numéros et s'écrit avec sa part
abattue, sans rectificatif ni correction.

**Une valeur du barème peut être datée** : le SMIC (`smic_horaire`, liste de `{depuis, valeur}`), et toute autre
valeur — un taux, un plafond —, parce que le droit change en cours d'année (AGS 0,20 → 0,25 au 01/07/2024,
chômage 11,45 → 11,40 au 01/06/2025) :

```json
"taux": [{"depuis": "2024-01-01", "valeur": 0.20},
         {"depuis": "2024-07-01", "valeur": 0.25}]
```

`Contexte::bareme(jour)` rend le barème **résolu à cette date** ; le calcul et
la DSN lisent des nombres et n'en savent rien. Une date antérieure à toute
entrée est un refus, pas un zéro.

**La configuration de la compagnie est datée de même.** Chaque valeur d'une
fiche — `config/entreprise.json` (convention, annexe, adresse, établissements…),
chaque salarié de `salaries.json`, chaque spectacle de `spectacles.json` —
s'écrit `[{"valeur": …}, {"depuis": "AAAA-MM-JJ", "valeur": …}]` : la première
valeur, sans `depuis`, vaut **de tout temps** (un contrat commencé avant la
saisie de la fiche, un mois repris d'un autre logiciel la trouvent), chacune des
suivantes à partir de sa date ; les clés `_…` sont des notes. Les organismes
et contrats saisis par la compagnie (`config/organismes.json`, le reste se composant des textes à la date lue :
`droit::organismes`, `mur::organismes` ; enregistrer pour un mois écrit à partir de son premier
jour) et les rubriques propres à la compagnie (`config/rubriques-compagnie.json`,
lues par `catalogue::Catalogues::au(jour)`) sont datés de même. Une seule
lecture, `droit::fiche::valeur_au` ; une valeur non datée ne passe pas la forme
`Datee`. Le
`Contexte` garde les fiches datées et les lit à `lue_au` ; `Contexte::au(jour)`
et `du_mois(mois)` donnent le contexte d'une période. Le calcul d'une période
lit tout à sa fin (`calculer_periode`), la DSN d'un mois et ses documents à son
dernier jour (`dsn::fabriquer`, `entreprise_du_mois`, et toute route qui porte un
`mois`, `routes::dans_la_fenetre`), et le barème d'un jour applique la
convention de ce jour. On écrit par `droit::fiche::dater`, et seulement par lui : la
première valeur d'un champ s'y écrit de tout temps, quelle que soit la date
donnée ; changer une valeur existante exige sa date d'effet
(`ecrire_datee`, `routes/src/fiches/ecriture.rs` ; l'écran la demande alors) ; ce qui précède
garde l'ancienne valeur, et ce qui suit, jusqu'au jour où l'écran l'a montrée, prend la nouvelle (`dater`, `montree_au` :
ce qu'on change est ce qu'on a vu ; une valeur à venir après ce jour reste). Ce qu'une case datée dit à un jour (sa valeur en vigueur, la dernière d'avant, la prochaine à
venir, chacune avec sa note, et toutes) se lit par `fiche::temps_au`, seule (la valeur d'avant dit un changement : jamais une case vide, ni la même valeur
réécrite) : la route de chaque fiche le rend à la date du jour sous chaque case (`historique` de la fiche, les autres
établissements case par case), les contrats de la DSN saisis (`organismes-contrats`) et le taux AT/MP (dans le « i » de sa case, `routes::atmp`) de
même, mis en phrases par `routes::temps`.

Trois subtilités, chacune trouvée en cherchant pourquoi un centime manquait.

**L'assiette CSG n'est pas 98,25 % du brut.** Elle vaut
`arrondi(brut × 0,9825) + part patronale de prévoyance`, soit
255,45 + 2,89 = 258,34 pour 260 € de brut, et 510,90 + 5,77 = 516,67 pour 520 €. L'abattement ne vaut que sous
quatre plafonds de la paie (CSS L. 136-2, I ; le plafond de la vieillesse, BOSS § 290 : `limite_abattement_csg` du
barème), régularisés sur l'année comme lui : au-dessus, le brut entre entier (`droit::forme_bareme::Pile::assiette_csg`,
sur la part abattue que la paie écrit, `part_abattue_csg`, réparti entre les rubriques au prorata de leur montant).
La taxe sur les salaires reprend l'assiette de la CSG sans la réduction (CGI 231, 1) : l'abattement de cette part lui
est rendu (`documents::taxe_sur_les_salaires`).

**Une ligne du bulletin peut cacher deux cotisations.** La ligne
« autres contributions 0,680 % » sur 286,00 € affiche 1,95 € alors que
286 × 0,68 % = 1,9448 → 1,94. Ce sont en réalité deux contributions arrondies
séparément : 0,590 % → 1,69 et 0,090 % → 0,26. Même mécanisme pour la
cotisation prévoyance `059` de la DSN (0,420 + 0,810 ; « Cotisation individuelle Prévoyance-Assurance-Mutuelle », versée à Audiens Santé Prévoyance, P0983).

**Tous les arrondis au centime sont au demi supérieur** : `eur`
(`socle/src/num.rs`) arrondit un `Decimal` au demi qui s'éloigne de zéro
(`MidpointAwayFromZero`) ; un arrondi au pair se tromperait d'un centime régulièrement.

## Le SMIC déclaré en DSN (composant 01 de la base 03)

Ce n'est pas un plafond. `S21.G00.79.001 = '01'` est le « Montant du SMIC retenu pour le
calcul de la Réduction générale », rattaché à une base 03 (cahier technique
2026.1, p. 299-300 ; `atelier/reference/norme-dsn/texte/bloc-S21.G00.79.txt`).

Dans des DSN acceptées d'une compagnie, il vaut **SMIC horaire × 7 h × nombre de
cachets**. Vu sur soixante-dix contrats de 2021 à 2026 : la valeur par
cachet suit exactement les revalorisations du SMIC (10,25 → 10,48 → 10,57 →
10,85 → 11,07 → 11,27 → 11,65 → 11,88 → 12,02 → 12,31), et pour les contrats
payés à l'heure c'est SMIC × nombre d'heures — 52 h en octobre 2025, 140 h en
novembre 2023.

Le moteur (`dsn::bases_et_cotisations`) écrit sous chaque base 03 le SMIC de
référence de la réduction générale quand la paie en a une
(`ReductionGenerale::smic_reference`), sinon `Paie::plafond` — qui, malgré
son nom, n'est pas un plafond de Sécurité sociale mais le SMIC horaire × les
heures de la paie (`engagement/src/calcul.rs`, « 7.5 » ; les heures d'un intermittent
bornées à `heures_par_cachet` × jours) : la valeur que ces DSN montrent. Un artiste n'a
pas de réduction générale et reçoit quand même ce composant. Le plafond de Sécurité sociale est
décrit plus haut, avec le barème.

## L'AEM V5

Le moteur n'émet pas d'AEM : il relit, à l'import, celles qu'un ancien logiciel a déposées
(`import/src/dsn_aem.rs`, `lire_aem`). Enregistrements de 1000 caractères, latin-1, séparés par CRLF. La
queue numérique est celle-ci :

| Position | Contenu |
|---|---|
| 650-653 | nombre d'**heures** effectuées |
| 653-655 | nombre de **cachets** |
| 655-659 | nombre de **jours** travaillés |
| 659-668 | brut en centimes |
| 668-677 | assiette des contributions chômage en centimes |
| 677-681 | taux de contribution chômage × 100 (1215 = 12,15 %) |
| 681-690 | montant de contribution, **arrondi à l'euro** puis × 100 |
| 690-712 | zéros |
| 712-721 | même montant |

Ce schéma se vérifie sur 189 enregistrements déposés de 2021 à 2026 : 189/189. La contribution est arrondie à
l'euro, non au centime (119,79 → 120, 7,29 → 7, 36,30 → 36).

### Les positions 650-659

Le formulaire officiel de l'AEM V5 donne les trois champs accolés : **Nombre d'HEURES effectuées**, **Nombre de
CACHETS**, **Nombre de JOURS travaillés**, en 3 / 2 / 4 caractères. Un contrat au cachet pur a autant de jours que
de cachets (`000` `02` `0002`) ; un contrat mixte les distingue : `012` `01` `0004` = 12 heures, 1 cachet, 4 jours
travaillés, pour un brut de 370 € = 130 € de cachet + 12 h à 20 €.

`lire_aem` lit 650-653 en heures, 653-655 et 655-657 en cachets (les deux zones sommées) et 657-659 en jours : sur
une AEM où les jours tiennent en deux chiffres, c'est la même lecture.

Un contrat mixte se saisit avec une ligne `cachet` **et** une
ligne `heure`, chacune à son taux : le taux du cachet ne s'applique pas aux
heures.

### Heures, cachets et jours sont trois grandeurs indépendantes

Et elles se lisent toutes au même endroit, sur l'engagement. Les **cachets**
sont la somme des quantités des lignes en unité cachet, les **heures** celles
des autres lignes, et les **jours** sont un fait qui se saisit (`jours` sur
l'engagement) : on peut jouer un cachet réparti sur trois jours, ou deux
cachets le même jour. À défaut, les jours valent le nombre de dates jouées
**distinctes**.

Ces trois valeurs partent dans la DSN (bloc
`S21.G00.53` : unité 12 journée, 37 cachets, 35 heures), les cachets et les heures
dans les droits (`cumul.rs`). Aucune de ces destinations ne les recalcule. Un engagement qui porte des
lignes de paie et **zéro jour** est refusé : les jours (l'unité 12) se déclarent
en DSN, et un mois payé en compte au moins un. Un mois du contrat sans paye
(`lignes: []`) et un contrat mensuel, qui compte en heures, en sont exclus.

## Les droits (annexes 8 et 10), et d'où viennent les contrats

`droit/src/cumul.rs` compte les 507 heures sur 12 mois (un cachet = 12 h, les
heures d'enseignement plafonnées) sur les lignes qu'on lui passe (`Declare`) ; il
ne sait pas ce qu'est un engagement. Chaque mois a ses limites (`Position::mois`, `MoisCompte` ; annexes VIII et X,
art. 3 §1) : 28 cachets, et 208 heures de travail, 250 quand le salarié a travaillé pour plusieurs employeurs au cours
du mois (la circulaire Unédic 2016-25 compte ainsi les heures d'un artiste aussi) ; et les heures et les cachets d'un
artiste ensemble, la conversion de 28 cachets (même circulaire, fiche 1, 2.1.2.2) : l'annexe de chaque ligne
(`Declare::annexe`) le dit. Une ligne d'heures de travail dont l'annexe ne se dit pas (une paie ou un contrat importé
d'une compagnie sans métier, une paie des pièces d'un intermittent qui ne dit ni artiste ni technicien) prend la seule
annexe que disent les autres lignes de la personne ; s'il n'y en a pas une seule, elle ne compte pas tant qu'elle
n'est pas dite, et se demande (Léandre, 01/12/2026 : rien ne se devine ; `engagement::cumul::Passe::engagements`, ses
phrases dans les notes du salarié à la route `droits` et à la suite de ses conseils ; `accueil::droits_des_pieces`, dans `non_lues`). Quand la
limite des heures d'un mois en retranche, elle se prend d'abord sur les heures qui ne sont pas d'artiste
(`MoisCompte::heures_d_artiste_retenues`) : c'est une INFÉRENCE, aucun texte déposé ne disant lesquelles ; elle fait le
compte le plus bas, un plancher. Un mois que la période de référence ne couvre qu'en partie a ses limites proratisées (divisées par 20,8,
fois ses jours dans la période ; les cachets à l'entier supérieur, que la circulaire donne, les heures sans arrondi).
Une ligne se rattache au mois de sa fin. Les employeurs d'un mois se lisent sur ses lignes
(`EmployeurDeLaLigne`) : les pièces d'un intermittent disent chacune le sien, et seuls deux Siren distincts font
plusieurs employeurs sûrs (une raison sociale peut nommer un Siren du mois) ; une compagnie ne connaît que ses paies,
et ne sait pas si le mois en a eu d'autres (`EmployeursDuMois::NonDits`) : seule la limite d'un employeur est sûre, et
se compte, la note disant la limite majorée. Ce qui dépasse se dit mois par mois dans les notes des droits
(`archives::comptes_de_la_position`) et dans les conseils de la compagnie (`historique:cachets-perdus`,
`historique:heures-perdues`). Ces lignes, c'est l'engagement qui les lit
(`engagement/src/cumul.rs`, `Passe::engagements`, qui rend aussi celles qui ne se comptent pas, `LignesDeclarees` :
chaque lecteur qui rend un compte à une personne dit ce qui n'y entre pas), dans **une seule source, la
compagnie** :

| | quoi |
|---|---|
| les engagements importés | les contrats que l'import atteste (une AEM, un bulletin : dates, numéro d'objet, cachets, heures, jours, brut), lus par `importe::contrats_lus` |
| les paies écrites des engagements validés | une ligne par paie d'intermittent, mois par mois (`etats::validees_du_mois`) : mêmes cachets, heures et brut que le bulletin et la DSN ; ce qui est en saisie n'est pas payé et n'entre dans aucun cumul |

Un mois qui a des paies écrites est lu là, et les engagements importés de ce mois
se taisent : rien ne se compte deux fois. Les bornes d'une ligne tirée d'une paie
sont celles de sa **période de paie** (le contrat borné au mois) : un contrat
d'octobre à décembre compte ses cachets d'octobre en octobre.

Le bulletin se compte lui-même : `documents::bulletin` passe les paies qu'il
imprime à `Passe::engagements(Some(paies))` (`engagement::cumul`), qui les substitue à celles de
leur mois. Les conseils (`routes/src/gestes/conseils.rs`) et la position des droits
(`routes/src/archives.rs`) lisent la même chose.

**Les droits d'un intermittent, sans compagnie** (`droits-des-pieces`, une route de l'installation,
`routes/src/accueil/droits_des_pieces.rs`) : la personne pose les pièces de tous ses employeurs (bulletins, AEM en PDF
ou déposées, certificats Congés Spectacles) dans `mes-pieces/` de l'installation ; les lecteurs de l'import les lisent, par NIR, et le registre de
l'import (`import::attestes::Registre::vide`, un par employeur : deux employeurs ne font jamais un contrat) ne garde
chaque contrat qu'une fois, et deux bulletins qui impriment deux numéros y sont deux paies,
même aux mêmes dates (`import::attestes::Atteste::d_un_autre_bulletin`) ; la charge peut y ajouter des contrats prévus, qui se comptent pareil et ne s'écrivent pas
(une ligne prévue ne dit que sa fin : une ligne déclarée, `droit::cumul::Declare`, se situe par sa fin ; sa nature,
`NatureDUneLigne`, dit si ses heures sont d'artiste, de technicien, d'enseignement ou de formation). La formation compte pour les 507 heures, pas pour le
montant, dans la limite de 338 heures enseignement compris (annexes VIII et X, art. 3 §1 :
`Declare::heures_formation`, `Position::heures_formation_retenues`, le plafond dans `rubriques-base.json`, `annexes`) ;
une paie d'une compagnie n'en porte pas.
Le compte est un seul, `droit::allocation::affiliation_des_droits` : celui de la route `droits` d'une compagnie (par
`droit::cumul::position_droits`), de ses conseils, de la colonne « Droits » du bulletin, et de celle-ci ; il se dit par
`archives::comptes_de_la_position` : à la dernière fin de contrat (sinon aujourd'hui), sur 365 jours, allongés de 30
jours en 30 jours à la réadmission (`droit::allocation::affiliation`, art. 9 §1 b ; la date anniversaire de la fiche
dit la réadmission : la fin de contrat précédente est douze mois avant). La page, elle, ne pose qu'une question, sur
un an (Léandre, 27/11/2026 : « on fait sur 1 an […] les gens ils veulent savoir si ils ont leurs heures ») : les
507 heures sur les 365 jours avant la dernière fin de contrat, lignes prévues comprises ; une date anniversaire dite
dit la réadmission (Léandre, 01/12/2026 : « qu'ils puissent calculer aussi un peu en arrière ») : faute des 507 heures,
la période remonte de 30 jours en 30 jours, 42 heures de plus chaque fois, sans passer la fin de contrat qui a ouvert
le droit précédent, et la réponse dit ses jours et les heures exigées. La réponse vient d'abord (`ReponseDite`) : les heures, en vert quand elles sont là
(`socle::ecran::couleur_de_l_etat`), puis l'allocation journalière, le chiffre exact, de l'annexe de la personne ; ou
ce qui manque (compté à partir d'aujourd'hui quand cette fin est passée) et jusqu'à quand : la date anniversaire dite,
quand elle est à venir ; sinon le jour butoir (`droit::allocation::butoir`, le dernier où, sans contrat de plus, aucune
paie ne sort de la période comptée), dont le détail dit pourquoi. Chaque paie a son annexe (`AnnexeChomage`) : celle que sa
pièce dit (la case d'une AEM, le statut ou l'emploi d'un bulletin), la nature d'une ligne prévue, ou ses cachets ;
sinon celle de base, quand les paies n'en disent qu'une. Les heures des deux annexes s'additionnent pour les 507 heures,
et l'annexe qui s'applique est celle qui a le plus d'heures dans les 12 mois, toute l'activité comptant sous elle
(annexes VIII et X, art. 65 §9 ; `AnnexesDesPaies`, `AnnexeAppliquee`) ; une paie d'heures dont l'annexe ne se dit
pas, quand les paies n'en disent pas une seule, ne compte pas et se demande ; à égalité, l'allocation ne s'estime pas
et la réponse dit ce qu'elle attend. Elle s'estime par `allocation-intermittents.json`
(art. 14 et 16), chaque paie sous quatre fois son plafond (art. 11 §3 ; celui que le bulletin imprime, sinon
`droit::plafond` ; un plafond qui ne se connaît pas compte entier, et une paie des pièces qui peut passer sa limite et
dont le début du contrat le dirait se demande par « Dates d'embauche » ; une ligne prévue ne demande rien). Une
allocation visée dit ce qu'il faudrait par cachet ou de l'heure, et le tableau des paies gagne une colonne, le brut visé
de chacune (chaque paie de la fenêtre augmentée dans la même proportion) ; ce qui arrête la hausse va dans le détail. Une
DSN ne s'y compte pas ; un certificat Congés Spectacles dit son brut, sans heures, comme à l'import, et l'AEM ou le
bulletin du même contrat le remplace ; son « NB JOURS OU CACHETS » compte les jours d'un technicien, et, d'un artiste,
des cachets ou des jours sans dire lesquels : ni ses cachets ni ses jours ne sont dits (l'import ne le compte pas aux
droits de la compagnie, `engagement::cumul`). Ses heures ne sont pas dites, et ne comptent pas zéro : sa paie ne
compte pas, et la ligne de sa pièce offre « Remplir à la main » (`RemplirALaMain`). Une pièce en image (un PDF scanné, une photo JPEG ou
PNG) se lit sur les mots qu'on y a reconnus hors du moteur (Léandre, 30/11/2026 : « on ne la prend pas comme une pièce
complète ») : la route la dit (`sur_image`, son nombre de pages), la page de puppetpaie.fr en reconnaît les mots dans
l'onglet (`atelier/site/droits/LISEZ-MOI.md`) et les renvoie dans la charge (`lu_sur_image`, `PieceLueSurImage`), et le
lecteur des bulletins les lit comme une page de PDF (`import::bulletin_lu::lire_sur_image` ; la somme versée peut ne
pas s'y reconnaître, les droits ne la lisent pas) ; la route n'en prend que la période, les cachets, les heures, les
jours et le brut, quand le NIR (avec sa clé) et le Siret (avec la sienne) s'y lisent, et chacun pour ce qu'il est
(`import::bulletin_lu::ce_qu_une_image_dit`, `ValeurDUneImage` ; Léandre, 30/11/2026 : « assouplis l'OCR : pense aux
salariés qui veulent savoir s'ils ont leurs heures ») : sûr quand deux choses du bulletin, lues séparément, le disent
(chaque ligne de salaire, quantité fois taux, et leur somme, le brut ; une période qu'une date travaillée ou le jour du
règlement confirme ; un cumul de la période qui dit pareil) ; à vérifier quand il se lit sans que rien ne le recoupe ;
absent quand il ne se lit pas ou que le bulletin se contredit à son sujet, et cette contradiction ne fait tomber que ce
qu'elle touche. Jamais son plafond imprimé. Le formulaire de l'AEM se lit de même sur une image
(`import::aem_lu::lire_sur_image`), chaque valeur par l'intitulé qui la porte, et entre comme une AEM lue par son texte
(`aem_lu::Aem`) ; un PDF dont le texte ne fait lire aucune pièce (une AEM imprimée dont seules les valeurs sont du
texte) se lit sur son image, comme un scan (Léandre, 04/12/2026). L'AER Cinéma Spectacle se lit par les cases de son
formulaire (`import::aem_lu::lire_aer`, dont le cadre 4 est lu par `documents::aer::lire_quantites`, le lecteur qui la
vérifie avant de la signer) : chaque période entre comme une AEM lue par son texte, et son emploi, quand il nomme un
métier du catalogue, dit artiste ou technicien (Léandre, 05/12/2026). La route dit ce qu'elle en prend, ce qui reste à vérifier, chaque valeur
avec la boîte de l'image où elle se lit (`BoutAVerifier`, que la page découpe et montre), et ce qui ne se lit pas ; la
paie se vérifie, se corrige et se complète dans le tableau des paies (`corrections`, `CorrectionDUnePaie` : « Modifier »
ouvre sa rangée, remplie de ce qui se lit, `socle::ecran::RangeeACorriger`), une valeur dite remplaçant la valeur lue,
et la route dit qu'elle vient de la personne. Une paie d'une pièce à texte à qui manque une valeur se complète de même
(`PaieACorriger`), depuis ses paies ou depuis la ligne de sa pièce (« Remplir à la main ») ; une paie dite par la
personne se compte comme une ligne saisie : ce qu'elle laisse vide n'y est pas. Une pièce qui ne se lit pas n'empêche
pas le calcul (Léandre, 30/11/2026) : il se fait avec ce qui se lit, et la ligne de chaque pièce dit, en une phrase,
ce qu'elle est (lue, à faire, non prise en compte, `MarqueDUnePiece`) ; ce que la route en lit en détail se range sous
« Avancé » (`LuDesPieces`). Une paie toute d'enseignement sort du salaire de référence, et le salaire de l'enseignement
qu'un bulletin dit à part ; une paie qui mêle l'enseignement à d'autres heures sans le dire empêche l'estimation, et la
réponse dit laquelle, à la place de l'allocation (Léandre, #757 : « plutôt que ce message cryptique »). Sans pièce qui porte une personne, les
lignes prévues se comptent seules.
Quand l'allocation s'estime, la route dit aussi l'année de chômage qui vient (`droit::annee_de_chomage`, Léandre,
27/11/2026 : le chiffre principal est l'année sans aucun travail) : du lendemain de la dernière fin de contrat (ou de la
date anniversaire dite, quand elle vient après : art. 23 §1) au terme des douze mois qui suivent cette fin, mois par
mois dans l'ordre du guide de France Travail (p. 16-17) : l'activité du mois (art. 30), le plafond du cumul, puis le
délai d'attente (art. 22 ; aucun à la réadmission à la date anniversaire, exemple 9), la franchise de congés payés du
mois, celle de salaires du mois, et leurs reliquats ; la participation de 0,93 % (art. 19), la CSG et la CRDS. Celles-ci
ne jouent que si l'allocation brute passe le plancher de 62 € (exemple 20) : dessous, la route n'a ni case ni phrase
de CSG ; dessus, elle rend la case du taux (une liste fermée, où l'exonération de la CSG se choisit avec ou sans la
CRDS), et tant qu'elle est vide, une fourchette, du taux plein à l'exonération (Léandre, 28/11/2026). Les jours de
travail d'une paie des pièces sont ceux de son AEM ; ceux d'une ligne prévue se comptent environ, à 8 ou 10 heures par
jour (Léandre, 28/11/2026). Ce qui ne se compte pas (une paie sans ses jours ou sans son brut, un délai que la date
anniversaire ne tranche pas) ne devient pas zéro : le chômage est « au plus ». Puis ce que rapporte un jour de travail
(Léandre, 28/11/2026 : « Il faut pas ce qu'on perd en total mais ce qu'on gagne ») : un cachet au cachet moyen de la
personne, une journée de 8 heures à son salaire moyen de l'heure, lus sur ses paies faites de cachets seuls ou
d'heures seules qui disent leur brut (un exemple sans prix ne se montre pas) ; chacun dit le salaire brut, le chômage
en moins ce mois-là (art. 30 : les heures du mois, cachets aux heures du catalogue des rubriques, font des jours de
travail, chacun ôtant 1,3 ou 1,4 jour de chômage) et la différence. Enfin l'année si elle ressemble à la dernière : le
même travail aux mêmes mois, sous le plafond du cumul (1,18 fois le plafond mensuel de la Sécurité sociale de l'année
du mois ; une année que le barème ne porte pas encore prend le dernier qu'il porte, Léandre, 28/11/2026), et son
bilan : le salaire brut de l'année plus le chômage avec ce travail, et ce total de plus que sans travailler, puis de plus que sans le chômage. L'article 30 n'est que dans `allocation-intermittents.json` : les
conseils de saisie le lisent là.
La route rend son écran bloc par bloc, dans l'ordre où il se lit (`ecran`, des `BlocDesDroits` ; la maquette de
Léandre, 04/12/2026) : la réponse, la même boîte dès l'ouverture ; le tableau des paies où les lignes prévues se
saisissent, la date anniversaire sous lui ; le dépôt ; les pièces, une ligne chacune ; les indemnités de maternité, où
mène la ligne sous la réponse (Léandre, 05/12/2026) ; puis « Avancé » (`AvanceDit`),
replié, qui range l'allocation visée, l'année de chômage, les dates d'embauche, le détail du calcul et ce que dit
chaque pièce ; chaque case est tirée de la déclaration de son champ. La page `puppetpaie.fr/droits/`
(`atelier/site/droits/`) les pose dans cet ordre, le moteur tournant dans l'onglet par le worker de la démo, et pose
les pièces déposées dans `mes-pieces/`. Pendant que le moteur se charge, elle pose ce que la route rend sans charge,
figé dans `premier-ecran.json` (un test de structure le tient égal à la route) ; le moteur prêt, elle fait le premier
calcul seule.

### Le modèle d'un contrat, et le contrat parti

Un modèle de contrat est un texte `.modele` : ses `ARTICLE:` sont les paragraphes du contrat, dans l'ordre ; un alinéa
qui commence par `[si un.champ]` ne s'écrit que si ce champ a une valeur (`fabrique_pdf::modele::retenu`), ce qui
remplace tout morceau de phrase vide calculé dans le code (le numéro d'objet, la personne remplacée, le hors-brut, les
clauses particulières) ; un paragraphe dont aucun alinéa ne s'écrit se tait, titre compris. Un modèle est **un contrat
et son avenant**. Chaque nature a sa **base**, livrée (`contrat_ecrit.modele` et `.avenant` de `contrats-base.json`),
qui suit les mises à jour et ne se modifie pas ; la compagnie en copie des **modèles spéciaux**
(`gabarits/contrats/modeles.json` : chacun sa nature, son contrat et son avenant, chacun avec le texte de la base au
jour de la copie, d'où la route dit quels paragraphes de la base ont changé depuis), choisit le défaut de chaque
nature, et un engagement en choisit un (sa case `modele_contrat`). Un spécial s'écrit **paragraphe par paragraphe**,
contrat ou avenant (`partie`), une route par geste (écrire, ajouter, déplacer, supprimer un paragraphe ; renommer),
que les écrans rendus portent sur la chose où ils se font (`GesteDuModele` : chaque modèle de `modeles-contrat`,
chaque paragraphe et chaque partie de `modele-contrat`), la page les posant sans rien décider ; un paragraphe d'un
spécial s'ouvre seul (`numero` de `modele-contrat`) : ses cases (son titre ; ses alinéas en rangées, chacun sa
condition, au choix dans sa liste, et son texte long), les données qui s'y insèrent et le geste qui les enregistre ; un
paragraphe de la base se lit ;
chaque geste passe par le vérificateur de sa partie (`documents::contrat_ecrit::manques`, `manques_de_l_avenant`), qui
dit, article par article, le champ inconnu, la condition fausse ou la mention exigée qui manque : un geste qui
laisserait le modèle faux n'écrit rien. Un spécial supprimé garde son id dans `supprimes` : un id ne sert qu'une fois,
et l'engagement qui l'avait choisi suit le défaut de sa nature. **Une seule façon de personnaliser** : la compagnie
écrit ses clauses dans un paragraphe de son spécial ; celles d'un engagement (sa case `clauses_particulieres`) ne
s'impriment que par un alinéa `[si contrat.clauses_particulieres]`, que le vérificateur exige de tout modèle comme une
mention : elles ne se perdent jamais en silence. L'aperçu fait le contrat ou l'avenant d'un modèle, rempli avec un
engagement de la compagnie (l'avenant cite le premier article du contrat sans le changer). **Un contrat parti garde son texte** : au
départ, son contrat et son avenant se figent sous une empreinte (`gabarits/contrats/partis/`), que la ligne du journal
note (`ContratParti::modele`) ; le refaire ou lui faire un avenant relit ces textes-là ; l'avenant d'un contrat signé
ailleurs suit le modèle que son engagement suit (`routes::modeles_contrat`).

### Les conseils « Le saviez-vous ? »

Une **option de la compagnie** (fiche Employeur, `conseils`, décochée par défaut) : sans elle, aucune route ne rend
rien. Le texte, ses chiffres et ses sources sont des données (`logiciel/donnees/conseils.json`, chaque citation lue à
l'identique dans un texte déposé, `tests/fichiers/sources.rs`) ; `routes/src/gestes/conseils.rs` n'a que les conditions.
Trois familles, qui parlent à l'employeur :

| | où | ce qui décide |
|---|---|---|
| le conseil du jour (`conseil-du-jour`, « un autre » : `decalage`) | l'accueil (`js/conseils.js`) | `quand` = « toujours », hors `suspendu` ; rang = `jour × pas mod N`, `pas` premier avec N : N jours de suite font le tour sans répétition, rien ne s'écrit |
| le conseil de saisie (champ `conseil` d'une paie de `apercu`) | sous la carte d'engagement, au plus un | `ordre_saisie` : plus de 208 h d'un technicien, plus de 28 cachets, mois sans allocation (art. 30), heures de l'affiliation assurées chez nous, cachet de répétition de la 3090, heures qu'une même somme couvre au minimum horaire, enseignement, suspension, cachets et heures |
| ce que la compagnie a fait (`conseils-salarie`, le résumé de `conseil-du-jour`) | la fiche du salarié ; l'écran des conseils | `cumul::position_droits`, l'affiliation à la dernière fin de contrat (la réadmission quand la fiche porte `anniversaire_droits`, sinon les 12 mois qui précèdent cette fin) : heures comptées chez nous et part des heures exigées (507, davantage quand la fenêtre de la réadmission s'allonge), cachets et heures au-delà de la limite d'un mois, ce que les conseils de saisie auraient changé |

Un conseil de saisie n'est **pas un avis** (`engagement::Avis`) : il ne passe ni dans les avertissements de la paie, ni au
bulletin ; un engagement validé n'en a pas. Il tient en **une phrase** (`texte`) ; son
`detail` (les deux faces, les chiffres) et sa référence se déplient derrière « pourquoi ? » : le moteur rend les deux, la
page n'affiche que ce qu'elle reçoit. Le salarié s'y nomme **par son seul prénom** (`{prenom}`, `conseils::prenom`), jamais
par un pronom qui le genre. Les deux conseils « plus d'heures » ne se montrent que si
la somme couvre le minimum conventionnel (`minima::cachet_de_repetition`, `minima::minimum_de_la_ligne`) et disent leurs
deux faces : précieux s'il manque des heures pour les 507, à éviter si elles sont assurées un mois indemnisé (le coût se
dit en jours d'allocation, art. 30, au demi-jour le plus proche, jamais en euros ; un coût qui s'arrondit à zéro se dit
« moins d'un demi-jour », variante `-minime` de la banque). « Heures pour la même somme » ne parle qu'à partir d'un gain
du poids d'un cachet (12 heures, `conseils::gain_heures`, la justification y est) : hors du seuil des 507 heures, une
heure de plus coûte plus qu'elle ne rapporte. **Le seul cas de certitude** : nos contrats font à eux seuls au moins
507 heures sur la fenêtre ; ses droits sont ouverts, et « intense plutôt que dilué » prend la place des conseils « plus
d'heures ».

## L'import : le passé d'une compagnie

Une compagnie qui arrive d'un autre logiciel met tout ce qu'elle a dans sa boîte aux lettres `import/` (DSN, AEM,
bulletins en PDF, zip, doublons) ; l'import en tire ses fiches et ses **engagements importés**
(`import/src/`, routes `importation-apercu`, `importer`, `importation-etat`). `importation-apercu` et `importer` ne lisent
que cette boîte, sans charge (`routes::import::boite_d_import`, qui la crée vide si elle manque) ; la page l'ouvre par
le bouton « Ouvrir le dossier d'import » (`Guide::ouvrir`).

- **Le tri** (`import/tri.rs`) : chaque fichier reçoit une sorte, par son contenu, jamais par son nom (`dsn`, `aem`,
  `pdf_texte`, `pdf_sans_texte`, `archive`…). Une DSN d'une autre entreprise que la compagnie n'est pas lue. Quand
  les pièces portent plusieurs entreprises et que ni la fiche Employeur ni une seule DSN ne dit laquelle est la
  compagnie (`import::dsn_aem::siren_de_reference`), c'est à elle de le dire, pas un défaut de lecture : le geste
  « Importer » (et « Reprendre ») le lui demande, une case à choisir parmi les entreprises des pièces
  (`importation::bulletins::entreprises_du_dossier`), l'`EntrepriseChoisie`. Elle fait la référence de l'import, comme
  l'aurait fait une seule entreprise : l'import écrit la fiche Employeur avec le reste, et les pièces des autres sont
  « autre entreprise ». Sans réponse, `importer` refuse en nommant les entreprises et n'écrit rien ; l'aperçu les montre
  qui attendent (`entreprise_a_dire`), sans incident. « Importer » ne pose la question qu'avant la première reprise
  (`importation-etat` ne relit les pièces que tant que rien n'est repris et que la fiche Employeur n'a pas de Siren) :
  ensuite, la fiche Employeur dit son Siren dès qu'une pièce reprise le portait. Si aucune ne le portait, un import
  suivant de pièces de plusieurs entreprises part sans case, `importer` refuse en les nommant, et la case n'est rendue
  que par « Reprendre » de l'aperçu (`importation-apercu`, qui lit le dossier).
- **Les DSN et les AEM d'abord** (`import/dsn_aem.rs`) : l'identité, l'emploi, les numéros d'objet, l'entreprise, ce
  qui a été déclaré et versé ; les AEM, les contrats. La dernière DSN où un salarié figure fait foi pour son identité ;
  l'annule-et-remplace d'un mois passe après l'original. Un numéro d'objet sans titre devient `objet-<numéro>`, titre
  « A COMPLETER », et l'année se lit dans le numéro (`266Z` = 2026).
- **Puis les bulletins, par un lecteur unique** (`import/bulletin_lu.rs`), le même pour tout logiciel : il ne connaît
  aucune mise en page. Il trouve les mentions que tout bulletin imprime (art. R. 3243-1 du code du travail) par leurs
  libellés, et les colonnes du tableau par leurs en-têtes, d'après la table livrée `bulletins-lecture-base.json`, qui dit
  aussi la rubrique du catalogue de chaque libellé de ligne ; un logiciel connu se reconnaît à sa signature, pour le
  compte rendu seulement. Rien ne se devine : une page sans texte, sans en-têtes, qui se lit de deux façons
  (`ambigu`), ou dont ce qui identifie le bulletin ne se lit pas (`incomplet`) est refusée, et le compte rendu dit
  pourquoi. Deux contrôles sans correction (le brut vaut la somme des lignes soumises ; le net se retrouve) : un écart
  avertit, le bulletin est repris avec ce qu'il imprime. Chaque bulletin est rapproché de la paie que sa DSN déclare
  (NIR, début, fin) et la complète (`importation/bulletins.rs`) ; sans DSN, il fait foi seul. Ce que les deux disent
  autrement (les montants, le numéro d'objet, les cachets, les heures, les jours, les dates du contrat) se dit dans le
  compte rendu de l'import, et là seulement (`EcartPaie`). Un bulletin d'un salarié
  qu'un engagement saisi paie le même mois n'est pas repris, sauf pour compléter une paie déclarée. **L'abattement** que
  l'en-tête imprime (« Abattement : 21 », la déduction forfaitaire spécifique appliquée, un choix de la compagnie
  salarié par salarié ; Léandre, 23/11/2026 : « on fait l'abattement qu'on veut ») se garde dans la paie importée
  (`PaieVersee::abattement`, hors de l'empreinte de la paie, qui ne signe que sa graine : `GraineDUnePaie`). L'import n'écrit rien de la
  déduction forfaitaire : une profession posée sans l'option de la compagnie ferait refuser chaque paie d'ici du salarié.
  « Pour démarrer » la propose, sur la ligne du salarié dont la fiche ne la dit pas (`demarrage::abattements_a_dire`,
  le bulletin repris le plus récent) : la profession dont le taux de l'année de ce bulletin est celui-là
  (`DfsDuBareme::professions_au_taux`), quand elle est seule, que la compagnie valide ou corrige ; un taux que plusieurs
  professions partagent (la catégorie 25 % : dramatique, lyrique, chorégraphique) ne choisit rien, et la phrase les
  nomme. Une paie dont le bulletin imprime un abattement ne se compare qu'une fois la profession dite sur la fiche
  (`SorteDeNonComparaison::CaseDeLaCompagnie`) : le calcul de la déduction lit plus que son taux (la profession, pour
  les frais que l'annexe 2 de l'arrêté laisse hors de l'assiette, l'option de la compagnie et l'accord du salarié).
- **L'aperçu n'écrit rien** ; `importer` écrit ce qu'il annonce (`importation/ecrite.rs`) : les fiches à créer, par le même
  chemin que l'écran (`routes::fiches::ecrire_fiche`) ; dans une fiche qui existe, seulement ce qui y est vide ou
  « A COMPLETER » (`importation/completer.rs`), le reste étant signalé (`ecarts`), jamais appliqué ; les engagements
  importés, chacun dans `engagements/AAAA-MM.json`, le fichier du mois où il commence (le contrat qu'une AEM ou un
  bulletin atteste, et ce qui a été versé, mois par mois) ; la copie de chaque pièce reprise dans
  `historique/bulletins/`, nommée par son empreinte (rien de personnel dans un nom). Un import se rejoue sans dommage,
  et c'est **le seul chemin**, avant comme après une première reprise : on ajoute une pièce au dossier d'import, on relance
  `importer`, seul le neuf est repris ; l'aperçu (`importation-apercu`) est hors du chemin simple.
- **Active ou archivée** (`import::derniere_piece` ; Léandre, 21/11/2026 : « tous les salariés qui viennent des années
  précédentes […] ils doivent être mis comme archivés » ; 23/11/2026 : « 24 mois ») : une fiche de salarié ou de
  spectacle que l'import crée est active si une pièce reprise la porte dans les vingt-quatre derniers mois (`recente`,
  `RECENTE`, le seul seuil), archivée sinon. Pour un
  salarié, toutes ses pièces comptent, une fois lues (`DernierePiece`, `importation::bulletins::ranger_les_salaries`) :
  un bulletin, la période de sa paie ; une DSN, son mois, et la fin de chaque contrat quand elle la dit
  (S21.G00.62.001, à défaut .40.010 ; une fin à venir date encore) ; une AEM, son mois, et la fin du contrat quand elle
  la dit ; un certificat, la période qu'il atteste. Un contrat sans fin ne date rien de plus : tant qu'il court, chaque
  DSN mensuelle le déclare, et c'est son mois qui date le salarié. Une fiche qu'aucune
  pièce ne date garde la case vide. Une fiche qui existe n'est jamais rangée par l'import (`completer`) ; une fiche
  archivée garde tout son historique, et « Pour démarrer » ne lui demande rien.
- **Une fiche sans NIR et la DSN ajoutée ensuite** (`importation/identite.rs`) : un salarié ne se rattache à sa DSN que
  par son NIR. Un individu qu'une DSN déclare sous un NIR qu'aucune fiche ne porte, et qui ressemble au salarié d'une
  fiche sans NIR (même nom, même premier prénom, même date de naissance quand les deux la disent), ne se crée pas :
  l'import le met de côté (ni fiche, ni contrat, ni paie) et demande si c'est la même personne
  (`QuestionDIdentite`, dans la réponse d'`importer` et dans `importation-etat`, avec ses gestes) ; la ressemblance
  pose la question, elle ne décide rien. `importation-identite` y répond : la même, la fiche reçoit le NIR et l'import
  rejoué la complète ; une autre, la réponse se garde avec la configuration (`config/import-identites.json`) et
  l'import rejoué crée sa fiche.
- **Le guide** (`import/guide.rs`, rendu par `importation-etat`) dit l'essentiel d'abord : les bulletins refont
  l'historique, une DSN déposée pré-remplit la configuration, tout dans le dossier d'import ; puis ce qu'on peut
  mettre si certains documents manquent. Chaque phrase ne dit que ce que l'import lit.
- **Ce qu'une DSN pourrait donner** : chaque ligne de « Pour démarrer » dit la pièce qui la porterait
  (`declarations::dsn_lue::PieceQuiLaPorte`), jugée sur la case déclarée, pas sur sa forme lisible : une DSN quand
  l'import la remplit de toute DSN mensuelle (chaque forme lue range chacun de ses champs, `EntrepriseDeclaree`,
  `IndividuDeclare`, `EmploiDeclare` : un champ que la norme ne rend pas obligatoire, ou que la lecture ne garde que
  sous condition, n'y est pas), aucune sinon ; un salarié sans NIR ne se rattache à aucune DSN, rien de lui n'y est.
  L'import ne complète qu'une case vide : une case d'une structure déjà entamée (une de ses cases dite) se saisit.
  Quand l'import a repris des pièces sans aucune DSN (`declarations::demarrage::CeQueLImportARepris`,
  `importation::parametrage::ce_que_l_import_a_repris`, qui reconnaît une DSN reprise au nom de sa copie), ce qu'une
  DSN pourrait donner se dit à part, au seul endroit que la page lit (`pour-demarrer`, `dsn` : `ParUneDsn`), sous la
  phrase qui dit de l'ajouter au dossier et de relancer l'import ; avec une DSN reprise, ce qui manque encore se saisit.
  Le taux AT/MP de l'année n'y entre que si l'import a repris une paie de cette année (une DSN ne déclare que celui de
  la sienne) ; celui d'une année d'avant se demande quand une paie reprise de cette année, dont le bulletin ne
  l'imprime pas, ne se compare pas sans lui (`engagement::ecarts::annees_du_taux_atmp_a_dire`), sur une ligne utile,
  non exigée : la fiche Employeur le porte, daté de l'effet de sa notification, et la case s'ouvre au 1er janvier de
  la première année demandée (`Manque::depart`). Cette ligne ne ferme pas la liste : un engagement importé qui ne se
  lit pas, une année dont le barème ne se lit pas, n'y demandent rien (seul le disque qui refuse remonte), et les
  engagements ne s'y relisent que si un fichier d'engagements est d'une année d'avant ; la nature d'un contrat de permanent à dire y entre pour le salarié dont la fiche a un NIR, et reste à dire
  à sa place. Le titre compte toutes les cases exigées, où qu'elles soient rangées. Ce qui ne se lit pas est une panne :
  elle remonte.
- **La nature à dire** (`importation/nature.rs`) : un bulletin sans marque du spectacle est celui d'un permanent ; la page
  demande sa nature (CDI ou CDD), la route `importation-nature` l'écrit. Un contrat d'usage que la DSN déclare n'est pas à
  dire : sa nature (S21.G00.40.007, « 02 ») et son motif de recours (.021, « 05 - Contrat d'usage », que le CDDU fixe)
  la désignent, et elle seule ; l'import la pose sur la paie versée (`droit::natures::d_usage_declaree`,
  `PaieVersee::nature`). Le code et le motif se lisent toujours ensemble (`Nature::declaree_par`) : un contrat de
  nature 02 sans motif, ou d'un motif que le CDD ne propose pas, ne reçoit pas la nature d'un CDD. Un contrat que ses
  seules DSN déclarent sans ce qui désigne sa nature reste à dire, comme celui d'un bulletin ; la page ne propose que les
  natures que ses pièces permettent (`nature::natures_permises` : payée au mois pour un bulletin sans marque du
  spectacle ; le code .007 que la DSN déclare, avec son motif quand elle le déclare ; aucune nature qui interdit le
  numéro d'objet .050 qu'elle déclare ou que le bulletin imprime, `contrats-base.json`), et `importation-nature` écrit celle que la compagnie dit
  (`engagement::importe::nature_de`). Ce que la dernière DSN reprise déclare du
  contrat ne se demande pas (`nature::DeclareParLaDsn`) : `importation-etat` ne propose que la nature qu'elle déclare et
  ne demande que ce qu'elle tait (le salaire seul, le plus souvent), et `importation-nature` prend sur elle ce que sa
  charge tait ; tout déclaré, l'import l'écrit de lui-même. Le contrat déclaré est celui à dire, retrouvé comme
  `la_dsn_fait_foi` le retrouve : par le numéro sous lequel la DSN a déclaré une paie que l'import lui a rattachée, au
  dernier mois où elle en déclare une ; deux numéros ce mois-là, ou aucune paie rattachée, et la DSN n'en déclare rien :
  tout se demande. Une DSN reprise qui ne se relit plus ne déclare rien non plus, et la route le dit sur le salarié
  (`dsn_non_relue`) ; une panne remonte. Son salaire mensuel, seulement d'un mois que sa paie couvre
  entier : une seule ligne de
  salaire de base (51 de type 010) dont la période est le mois, sous un contrat qui le couvre
  (`dsn_lue::Mesures::salaire_habituel_du_mois`) ; plusieurs lignes 010 sont chacune le salaire d'une période
  élémentaire de paie (norme, chapitre 2, § 2.1.3.3), et le salaire se demande. Le type 029 (« Rémunération habituelle
  mois complet hors éléments non affectés par l'absence ») ne se lit pas pour lui : la norme ne le définit que comme
  l'évolution qui proratise le SMIC de la réduction générale (`texte-2027/chapitre-2-principes-de-constitution.txt`,
  P25V01), il compte tout ce que l'absence touche, pas le seul salaire de base. **La DSN fait foi** (Léandre,
  18/11/2026) : quand une DSN qui arrive avec un import déclare le début, la fin, le numéro ou la nature d'un contrat de
  permanent autrement que sa carte, la carte prend les valeurs déclarées et l'import dit chacune (`ValeurDeLaDsn`,
  `nature::la_dsn_fait_foi`) ; seule la carte change (`engagement::importe::completer`). Un engagement validé, ou dont
  quelque chose est parti d'ici, garde sa carte (règle 4 : son numéro déclaré ne se recalcule pas) et l'import dit
  l'écart. Un import rejoué sur le même dossier n'apporte aucune paie déclarée neuve, et ne remplace rien de nouveau.
- **Le matricule que déclare une DSN qui arrive** (`importation/matricules.rs` ; Léandre, 18/11/2026) : une fiche neuve
  dont personne n'a dit le matricule reçoit le suivant, et sa fiche datée le garde comme donné d'office
  (`matricule_d_office`, une mémoire du moteur : ni case ni note, rien de ce qui lit une fiche ne la voit). Quand une DSN
  qui arrive avec un import déclare pour son salarié un autre matricule (S21.G00.30.019), la fiche prend celui de la
  DSN, de tout temps, et l'import le dit (`ValeurDuMatricule`) : les bulletins puis la DSN donnent les matricules de
  l'import en une fois. Ne se remplacent pas, et se disent : le matricule que ce qui est fait d'ici a engagé (une DSN ou
  un signalement partis, que dit le journal ; un numéro de contrat que le moteur a formé avec lui,
  `engagement::numeros::formes` : le numéro dit le matricule, et ne se recalcule pas), celui qui n'a pas été donné
  d'office, celui qu'une de ces fiches porte ou a porté, celui
  que les pièces reprises donnent à plus d'un salarié (aucun ne le prend). Tout se décide sur l'état final puis s'écrit
  en une fois, avant les fiches neuves : deux matricules d'office s'échangent sans doublon, et un matricule d'office que
  la DSN (ou le bulletin qui crée une fiche neuve : c'est le même logiciel qui parle) déclare pour un autre salarié se
  cède (sa fiche prend le suivant) ; chaque phrase nomme la pièce (`import::reponse::Source`). Une fiche a un seul sort.
  Le matricule de chaque fiche neuve se décide aussi sur l'état final : celui de ses pièces s'il se pose, sinon le
  suivant, d'office, qu'aucune autre ne prend ; celle dont le matricule ne se pose pas le dit. Une fiche sans matricule
  que la pièce complète passe par la même décision (celle dont le matricule ne se pose pas reste sans, et le dit) : rien
  ne se refuse en bloc (règle 1), et aucun import n'écrit deux fiches au même matricule.
  `importation-apercu` dit ce qu'`importer` ferait.
- **Le mois importé** (`import/mois.rs`) : un mois qu'aucun engagement de la saisie ne touche et que des engagements
  importés touchent. La page Paie le montre par ses engagements, une carte fermée « importé » chacun, sans geste ;
  une case qu'aucune pièce ne porte reste vide et dit pourquoi. Sa DSN est celle de l'ancien logiciel (le journal des
  dépôts, à défaut la DSN importée) : rien ne propose de la refaire.
- **L'activité d'un mois repris** (`engagement::importe::activite_du_mois`) : la DSN déposée déclare, pour chaque
  contrat et chaque mois, ses heures, ses cachets et ses jours de travail rémunéré (S21.G00.53 de type 01, hors rappel) ;
  l'import les garde dans la paie versée, au centième près (`PaieVersee::heures`, `cachets`, `jours`). Ce que la DSN
  déclare l'emporte ; la pièce du contrat (AEM, bulletin, certificat) et le bulletin du mois d'un intermittent n'ajoutent
  que ce qu'elle tait (le bulletin du mois d'un permanent remplace ce qu'il imprime). Sans DSN, le contrat qu'une pièce atteste dit l'activité quand il tient dans le mois ; sinon, le bulletin du
  mois. Une seule règle (`ActiviteDuMois`), que lisent la carte du mois importé, le calendrier des mois passés, la
  comparaison, la CASC-SVP et la paie importée (`PaieImportee::activite`, que les états lisent par
  `PaieDuMois::activite`).
- **Deux pièces, le même contrat : la DSN vaut** (Léandre, 19/11/2026 : « ce qu'on déclare, c'est ce qui est valable
  pour France Travail » ; « a priori, ça n'existe pas ») : deux pièces du même salarié disent le même contrat quand
  elles ont les mêmes dates, ou portent le même numéro de contrat. Un bulletin, qui imprime la période de sa paie, est
  aussi du contrat que la DSN déclare quand il commence le même jour ou que sa période y tient (le bulletin d'un mois
  d'un CDDU sur deux mois) ; une AEM ou un certificat attestent le contrat entier : les mêmes dates ou le même numéro
  seulement. Deux numéros d'objet, ou deux natures, différents : deux contrats, même aux dates qui se chevauchent (deux
  spectacles la même semaine ; S21.G00.40.050 et .007 sont des rubriques du contrat), une pièce qui n'en dit pas ne
  contredisant rien ; la même règle (`engagement::importe::deux_contrats`) tient le registre des contrats attestés
  (`import::attestes` : un contrat du même salarié aux dates qui chevauchent celles de la pièce l'atteste déjà, sauf
  celui d'un autre spectacle ou d'une autre nature, ou celui d'un autre bulletin : deux bulletins qui impriment deux
  numéros sont deux paies, `Atteste::d_un_autre_bulletin`, et l'AEM qu'un bulletin confirme est celle de son contrat,
  qu'un bulletin d'un autre numéro ne remplace pas, `Registre::confirmer`) ; une page de bulletin qui imprime son numéro
  se reconnaît par lui : elle ne complète pas la paie d'un autre numéro aux mêmes dates, dans un même import comme d'un
  import à l'autre (`importation::bulletins`), et sa paie va au contrat de son numéro (`engagements_importes`) ; un contrat qu'une paie déclarée dit
  par ses dates ou son numéro ne se prend pas par une ressemblance plus faible ; une paie d'un autre mois ne se
  complète qu'aux mêmes dates (`ecrite::les_plus_proches`). La règle est `importation::ecrite::meme_contrat`, que
  lisent la paie qu'une page de bulletin complète à l'aperçu (`importation::bulletins`, DSN de l'aperçu et de
  l'historique), celle de l'écriture (`rapprocher`) et l'engagement (`engagements_importes`) : l'aperçu et l'écriture
  lisant la même règle, un import rejoué ne trouve rien à faire. Un seul engagement, une seule paie par mois, aux
  dates de la DSN, quel que soit l'ordre des imports ; l'AEM ou le bulletin n'ajoutent que ce qu'elle tait. Rien ne
  se demande à la compagnie : un bulletin dont la période ne tient pas dans le contrat déclaré, une AEM ou un
  certificat qui ressemble à un contrat déclaré sans en avoir les dates (il reste un engagement à part), part chez
  l'éditeur, en silence, une fois par sorte de pièce (`importation::incident::ContratDitAutrement`) ; un journal des
  incidents illisible ne fait pas refuser l'import. Le contrat d'un permanent suit la DSN qui
  arrive (« La DSN fait foi », plus haut).
- **La CASC-SVP des mois importés** (`importation/casc.rs`) : un mois tenu dans un autre logiciel a pu partir sans elle ;
  `exporter regularisation-casc-svp` prépare la régularisation depuis les engagements importés, `casc-regularise`
  note l'année faite. L'alerte qui suit un import (`importation::ecrite::alerte_apres_import`) ne calcule rien
  elle-même : elle dit ce que cette régularisation ferait partir, ou son refus.
- **Les écarts de calcul** (`import/ecarts.rs`, `engagement/src/ecarts.rs`) : à la fin de chaque import, et à
  l'ouverture de la compagnie pour les paies importées pas encore comparées (`journal/ecarts-import.json`), chaque paie
  importée se compare à ce que le moteur aurait calculé de la même saisie, avec les barèmes et la configuration à la
  date de la période. Rien ne change dans l'engagement importé. Les écarts partent chez l'éditeur comme un incident de
  fonctionnement (nature `logiciel`, `ecarts_import`, un incident par sorte d'écart ; son genre ne nomme que la cause,
  des codes du logiciel : la cotisation, la grandeur et le logiciel d'un écart, la sorte de raison d'une paie non
  comparée, `SorteDeNonComparaison`, pour que le serveur range une cause sous un seul ticket ; une sorte a un seul
  comportement : la paie se compare de nouveau à chaque ouverture, sauf quand ce sont les pièces qui ne refont pas la
  saisie, `SorteDeNonComparaison::se_recompare`, `Comparaison::a_refaire` ; une paie non comparée faute d'une case que
  la compagnie remplira (l'effectif, le taux AT/MP, une case d'une fiche, la fiche d'un spectacle) ne part pas : les
  tickets sont pour l'éditeur, les avertissements pour la compagnie, `SorteDeNonComparaison::dite_a_l_editeur` ; ce qui distingue deux
  rapports d'une cause est dans leur détail, signé, et le registre `journal/ecarts-import-notes.json` garde les
  signatures notées ; une compagnie déjà posée, dont ce registre n'existe pas encore, renote une fois ses rapports sous
  leur genre par cause, et c'est voulu : le filet les regroupe désormais par cause), sans rien afficher ni demander :
  ils ne désignent personne (ni nom, NIR, naissance, adresse, ni salaire ou montant d'une paie ; seulement la
  cotisation et ses libellés, le mois, l'IDCC et l'annexe, l'organisation patronale, la nature et le statut, d'où vient
  le taux AT/MP, le logiciel reconnu, les deux taux et l'écart relatif), et le texte passe quand même par le
  caviardage. Une paie se compare une fois. Un des trois registres (les paies comparées, les rapports notés, les
  écarts connus) qui ne se lit pas est un registre dont on ne sait rien, pas un registre vide (`import::ecarts::
  RegistreLu`) : il ne ferme rien, ne se réécrit pas, un incident le dit une fois par ouverture ; illisible, le
  premier ne dit d'aucune paie qu'elle est comparée, le second d'aucun rapport qu'il est noté, et la carte d'une paie
  importée dit en mots que l'explication de ses écarts connus ne se lit pas. Les écarts connus se gardent dès qu'ils
  sont constatés, la paie fût-elle comparée avec l'effectif seulement proposé ; ils se rangent par paie (son
  empreinte), et chaque comparaison qui aboutit remplace ceux de sa paie (aucun, si elle n'en constate plus) : la carte
  montre ceux de la dernière comparaison, et une comparaison qui échoue n'en écrit rien. **Les écarts connus des anciens logiciels** (`ecarts-connus-base.json`,
  `engagement::ecarts_connus` ; Léandre, 23/11/2026 : « on ne relève plus les défauts déjà relevés ») : un taux qu'un
  ancien logiciel a appliqué autrement que le texte, déjà relevé, avec la source du taux du texte. Une part qui retombe
  exactement sur une ligne (le taux du bulletin est celui appliqué quand le nôtre est celui du texte ; son montant est le
  nôtre, chaque ligne au taux du texte refaite au taux appliqué, à la tolérance de la comparaison) n'est pas un écart :
  la paie se refait alors en mémoire, ces lignes-là au taux que l'ancien logiciel a appliqué, par le même chemin du
  barème (`droit::contexte::TauxApplique`, `Contexte::avec_les_taux_appliques` : la compagnie que la pile lit les
  porte, `entreprise_lue`, comme l'effectif proposé, et le dernier étage de `bareme_applique` les pose), et se compare tout de nouveau ; ce qui
  en retombe (la prévoyance patronale dans l'assiette de la CSG, les nets, les totaux) ne sonne pas, ce qui s'écarte
  encore sonne, et rien ne s'écrit. Une ligne peut aussi constater une cotisation que le bulletin imprime à tort et que
  le moteur ne calcule pas (`ecarts_connus::Constat::AbsenteDuCalcul` : la réduction générale appliquée à un artiste en
  2026, arrêté du 24/01/1975, art. 1, BOSS « Allègements généraux » § 220, Urssaf « Les règles de cumul » ; elle ne vaut
  que pour la paie du statut qu'elle nomme), avec son effet, que la ligne dit et fonde (`EffetSurLaPaie` : une
  déduction, la mention « Exonérations et allègements de cotisations » de l'arrêté du 25/02/2016, art. 4, compte de
  moins la somme des lignes imprimées, signes compris (une régularisation de sens contraire s'en retranche), puis en
  valeur absolue, quel que soit le signe de la somme) : ce n'est pas un écart, et le total des cotisations de sa part la compte,
  sauf quand le bulletin l'imprime hors de son total. Elle ne fait pas d'incident, se note dans
  `journal/ecarts-connus.json`, et la carte de la paie importée dit, en une phrase chiffrée, ce que la compagnie (ou le
  salarié) a cotisé de moins ou de plus que le texte, pour quoi, et pourquoi (« Écart connu »,
  `EcartConnuConstate::phrase`, `import::mois`). Ce qui n'y retombe pas exactement sonne comme avant. Ce qui ne se compare pas le dit (une période sans barème, une convention
  sans couche, une ligne sans rubrique). Ce que le logiciel ne livre pas pour calculer une paie (le barème de son année,
  la couche de sa convention : `droit::contexte::RienDeLivre`, que `Contexte::de_quoi_calculer` rend à part) ne l'inscrit pas au registre : la
  version qui le livrera la comparera à l'ouverture. Avant 2026 (`engagement::ecarts::COMPAREE_TOUJOURS_DES`, une
  décision de l'éditeur), ce manque ne fait aucun incident : la paie entre dans l'historique sans comparaison ; à partir
  de 2026, il en fait un. Une case qui manque à la compagnie reste ce qu'elle est, quelle que soit l'année ;
  l'effectif n'en est pas une : celui que les paies reprises donnent est écrit à l'import, et une année inconnue compte
  sous le seuil. La paie d'un contrat payé au mois se refait comme on la saisit : ses dates
  (`Importe::contrat_de_la_paie`, jamais la fin du mois qu'un bulletin paie), son motif de recours (celui que sa DSN
  déclare, S21.G00.40.021 : `Importe::motif_recours`), et son salaire mensuel et ses heures par mois dans les cases de sa
  carte, d'un mois que le contrat et la paie couvrent entier (`ecarts::contrat_au_mois`, `salaire_et_heures`). Le
  salaire mensuel est le montant de sa ligne de salaire. Les heures par mois sont la quotité que la DSN déclare pour le
  contrat (S21.G00.40.013, « la durée contractuelle de travail ») quand elle la déclare (Léandre, 18/11/2026) ; sinon
  celles que le bulletin imprime (« le nombre d'heures de travail auxquels se rapporte le salaire », C. trav. R. 3243-1,
  5°) : sur une ligne en heures (« Heures », « Heure de travail »), ou en en-tête (« Durée du travail », une mention
  de la table de lecture gardée dans la paie importée, `PaieVersee::duree_du_travail`) sous une ligne « Salaire mensuel
  de base » qui ne les dit pas. Le mois payé entier : une paie qu'un bulletin seul déclare a la période de ce bulletin,
  qui couvre le mois ; une paie que la DSN déclare a les dates du contrat, et le mois qu'elle paie se lit sur sa ligne
  (des heures égales à la quotité déclarée, ou le mois). Un bulletin qui n'imprime ses heures nulle part sans DSN qui
  les déclare, une ligne en heures qui n'en paie pas la quotité déclarée (une absence, des congés), un mois partiel, le
  mois où le contrat finit ou une autre ligne que ses frais (repas, nuitées, restauration, double résidence, installation,
  journée à l'étranger, abonnement de transport, forfait mobilités durables) et ses avantages en nature
  (`engagement::se_porte_au_mois`) (ses
  congés, ses absences, ses primes, qui se
  disent en cases) ne se comparent pas, et la raison dit ce qui manque. Les bulletins des fictives disent ce que le moteur calcule de leur paie
  (`moteur-atelier remplir-bulletins`, par `engagement::ecarts::calculee`, le même chemin) : leur rejeu exige que
  chaque paie importée se compare, la compagnie complète, sans écart, au taux AT/MP de la compagnie (celui que la DSN
  reprise déclare) (`moteur/tests/rejeu.rs`) ; un écart y est une régression du calcul.
- **Le document accepté mais pas lu** (`importation/incident.rs`) : à chaque import, un PDF à texte que l'import n'a pas repris
  part en incident, en silence, un seul par famille (même suite de mots du vocabulaire sur sa première page, même
  logiciel) ; son texte, masqué par liste blanche (les mots de la table de lecture et des pièces, les codes de rubrique
  DSN restent ; toute autre lettre devient `X`, tout chiffre `9`), jamais le fichier. Un scan et un fichier qui n'est
  ni PDF, ni DSN, ni AEM se refusent à l'écran avec leur raison (`import/tri.rs`), sans incident. Un contrat se lit :
  le code du travail dit ce qu'un contrat à durée déterminée écrit (art. L1242-12 : son terme, l'emploi occupé,
  l'intitulé de la convention collective, le montant de la rémunération et ses composantes), et le seul lecteur de
  contrats (`import::contrat_lu`) l'y cherche, pour la relecture des contrats (route `relecture-des-contrats`).
  L'import ne reprend pas encore un contrat dans une compagnie (ticket #285) : un contrat que PuppetPaie a fait s'y dit
  « contrat, non lu », sans incident, reconnu à la marque de la fabrique dans ses propriétés (`/Producer` :
  `fabrique_pdf::PRODUCTEUR`) avec le titre d'un modèle de base de contrat ou d'avenant
  (`documents::contrat_ecrit::titres_des_contrats`, `import::tri::Sorte::Contrat`) ; un contrat d'un autre logiciel y
  reste un document non lu.

## La DSN

Norme NEODeS P26V01, puis P27V01 : la version se choisit **par fichier**
depuis `logiciel/donnees/norme-dsn-base.json` — le mois
principal déclaré pour une mensuelle, le jour de constitution pour un
signalement (`declarations/src/norme.rs`). Cette règle de bascule est une **inférence**
(la `note` de la donnée) : le cahier technique ne la donne pas. Chaque
version a ses tables d'usages et de formats ; `usages` et `formats` prennent
celles de la version que le fichier porte (`S10.G00.00.006`), et le fichier en
fabrication décide par elles des rubriques qu'une version a retirées (`06.003`,
`11.002` en P27V01) ou ajoutées (`Fichier::norme`, `Norme::admet`). Les
tables P27V01 sont relevées des classeurs 2027.1.2 de net-entreprises (fiches
3357 et 3358) par `moteur-atelier extraire usages` et `moteur-atelier extraire formats` (`atelier/src/extraire/`).
La part patronale de la CET se déclare en `146` en P26V01 et en `148` en P27V01,
sous la base 78 du `131` qui la porte (type 23 d'un intermittent, cadre ou non ; 03, avec la tranche 2, d'un permanent : la CET
« entièrement sous l'assiette déplafonnée »), à l'Urssaf (fiche net-entreprises 2556 ;
`cotisation_cet_patronale` de la donnée). Le code APE de la fiche Employeur se
saisit en NAF rév. 2 ou en NAF 2025 (`logiciel/donnees/naf-base.json`, relevé
de l'INSEE) ; aucune déclaration ne le refuse (la norme P27V01 ne porte plus le code APE), et la fiche signale un
code NAF rév. 2 à partir de décembre 2026, avec la page de l'Insee où lire le nouveau, sans le déduire de l'ancien
(`declarations::naf::a_changer`).
`declarations/src/dsn.rs` émet les blocs dans l'ordre que la norme donne, et que des DSN acceptées montrent.

Ce que le moteur écrit, d'après la norme déposée (`atelier/reference/norme-dsn/texte/`) :

- `S21.G00.70.012` et `S21.G00.78.005` sont l'« Identifiant technique
  Affiliation » : « interne au message », unique pour chaque affiliation du
  salarié, le 78.005 d'une base 31 citant le 70.012 de son affiliation (cahier
  technique 2026.1, p. 286 et p. 297 ; `atelier/reference/norme-dsn/texte/bloc-S21.G00.70.txt`,
  `bloc-S21.G00.78.txt`). Ce n'est ni une affectation ni une « contribution
  formation ». La norme laisse la numérotation libre ; le moteur prend 202 + la
  place de la référence d'adhésion, décalée de `places_par_contrat` × (rang du
  contrat − 1), où `places_par_contrat` = max(3, 2 + contributions de branche
  déclarées) : 3 en 3090, 4 en 1285 (`dsn.rs` : `places_par_contrat`,
  `bloc_contrat_fctu`, `bases_et_cotisations`).
- `S21.G00.40.043` est le taux AT/MP notifié à l'établissement (`taux_atmp`,
  lu dans la configuration ; refus s'il manque). Il
  n'a aucun lien avec le bloc 54.
- `S21.G00.54.002` est un **montant** en euros (p. 258). Le moteur écrit un
  bloc 54 par ligne du bulletin qui porte `dsn_autres_bruts`, le type `10` pour
  la déduction forfaitaire spécifique, et les types `92` (santé) et `93`
  (prévoyance et retraite supplémentaire) : `cotisation_sante_patronale` et
  `cotisation_prevoyance_retraite_supp` du barème (les lignes patronales du
  bulletin, ou un taux sur une base), arrondis à l'euro (`dsn::autre_revenu`).
- `S21.G00.53` : `12` et `37` sont des **unités** (53.003), pas des types :
  `12` = journée (les jours distincts travaillés), `37` = cachets isolés (le
  nombre de cachets), `35` = heures d'intermittent hors cachets ; un permanent
  déclare `10` (heure), et ses absences en type `02` (p. 256-257 ; `activites`
  de chaque nature dans `logiciel/donnees/contrats-base.json`, `dsn::activites`).
- `S21.G00.86` (type 07, unité 01) = l'ancienneté en jours depuis
  `date_anciennete` de la fiche jusqu'à la fin du mois déclaré, jamais zéro
  (CCH-12, p. 322 ; `dsn::anciennete_du_mois`). Une fiche qui ne la porte pas
  refuse.
- `S21.G00.23` : une ligne par CTP des organismes de la compagnie (composés depuis
  `ctp_urssaf` de `logiciel/donnees/organismes-base.json`), sur l'assiette que
  la ligne nomme (`brut`, `csg`, `brut_artiste`, `brut_x115_artiste`,
  `ta_principale`, `chomage_permanent`… : une `droit::bordereau::AssietteDuBordereau`,
  ou un `MontantDuBordereau`, lus strictement ; celles qui somment une assiette du
  calcul sur toutes les paies le disent, `de_toutes_les_paies`), sommée sur les paies du mois
  (`dsn::assiettes_ctp`, plafonnée sous le qualifiant 921) et arrondie à
  l'euro ; le montant se calcule depuis la table des CTP (`bordereau.rs`). La
  norme ne définit pas ces assiettes, elle renvoie au guide Urssaf (p. 42 et
  p. 168).
- `S21.G00.50.008` est l'identifiant du taux porté par le compte rendu métier
  (CRM) du PAS que transmet la DGFiP (p. 244) : il se lit dans les retours
  (`retours.rs`), ne se calcule pas, et ne s'écrit qu'avec un taux de type 01
  (`dsn::bloc_versement`).

**Un contrat qui déborde du mois.** `Engagement` connaît le mois de la saisie qui le porte
(`mois`) et en déduit s'il en est le premier ou le dernier (`premier_mois`, `dernier_mois`),
et `debut_periode`/`fin_periode` (le contrat borné au mois). La DSN en tire :

- bloc 40 identique chaque mois — 40.001 début, 40.009 numéro, 40.010 fin
  prévisionnelle sont les identifiants du contrat (fiche net-entreprises
  n° 3344) ;
- blocs 50, 51, 54, 58, 78 sur la **période de paie du mois**, pas sur le
  contrat : la norme veut « a minima » la période de paie (§ 2.1.3.2, p. 28),
  et une date au plus le dernier jour du mois principal (§ 4.4.12, p. 99) ; les
  CCH-11 de 51.001 et CCH-13 de 51.002 (p. 246-247) bornent, elles, par le
  contrat. En P27V01, le 58 d'un versement du mois n'est plus daté :
  il hérite de la datation du 50 (fiche net-entreprises 2983,
  `dsn::dates_du_58_du_mois`) ;
- bloc 62 (fin de contrat) **le dernier mois seulement** ;
- bloc 53 : l'activité du mois, comme toujours ;
- date de constitution (S20.G00.05.007) : le jour où le fichier est fabriqué, comme pour les signalements et la FCTU
  (`dsn::fabriquer`) ; un fichier refait un autre jour porte une autre date.

`Engagement.planning` (jours des mois suivants, lus sous `planning` sur les
lignes, avec leur lieu dans `planning_lieux`) ne compte ni dans
`dates_travail`, ni dans les cachets, ni dans la DSN : il donne `fin` par
défaut, `dates_du_contrat()` pour le contrat imprimé, et les lignes du
mois suivant (`lignes_du_planning`). Le certificat CS d'un contrat sur
plusieurs mois (`paie_du_contrat_entier`) ne recalcule rien : il lit la paie
validée de chacun de ses mois (`conges_spectacles::MoisPaye` : dates
travaillées, cachets, jours, heures, brut) et en fait la somme ; le planning
n'y compte pas : chaque mois a payé le sien.

Le barème et le SMIC (`engagement::calcul`) sont ceux de `fin_periode`, pas de
`fin` : un contrat de décembre à février se paie en décembre au barème de
décembre. Sur un contrat qui tient dans son mois, ces propriétés valent
`debut`/`fin`. La quotité 40.012/013 est celle du **contrat entier** (jours
signés : dates du premier mois + planning, `Engagement.jours_contrat`),
identique chaque mois et jamais zéro : le cahier technique 2026.1 interdit
le zéro en unité journée (bloc 40, CCH-11). Comme elle ne bouge pas d'un mois
à l'autre, le CDDU n'a pas de changement de quotité à déclarer en bloc 41, sauf
la correction d'une quotité mal déclarée ; le bloc 41 (41.007 pour la quotité) s'écrit quand une modalité d'un contrat
déjà déclaré change (`changements_contrat.rs`). Plafond 31 en journée
(CCH-12), 250 en heure (CCH-13), sur 40.012 comme sur 40.013 : au-delà,
`dsn::bloc_contrat_fctu` refuse (`unite_quotite.plafond` de `contrats-base.json`).

**Un mois du contrat sans aucun cachet** (`lignes: []`, `Engagement.sans_paie`)
a quand même sa DSN : le contrat en cours avec un versement à zéro — bloc 50,
quatre 51, 53 à 0 jour, 58, et par affiliation prévoyance une base 78 « 31 »
avec sa cotisation 81 « 059 », tous à `0.00` ; ni 54, ni autre base. Pas de
bulletin.

### L'échéance de dépôt : le 5 ou le 15, reportée au jour ouvré, à midi

**Un seul endroit** la donne : `declarations/src/echeance_dsn.rs` (`du_mois`, `de_la_compagnie`).
Le jour est celui de R. 243-6, II (le 5 du mois suivant à partir de cinquante salariés quand la paie est faite dans le
mois, le 15 sinon ; `Contexte::echeance_dsn` choisit selon l'effectif) ; R. 133-14, I le **reporte** : « Si le délai
imparti pour effectuer la déclaration sociale nominative expire un jour férié ou non ouvré, il est prorogé jusqu'au jour
ouvrable suivant » ; l'heure limite est **midi** (cahier technique 2026.1, § 1.4.2), et l'annule-et-remplace intégral
s'arrête la veille à minuit (`Echeance::veille`). Les textes et le raisonnement :
`atelier/reference/sources/echeances-dsn/` (`RAPPORT-20261015.md`, le calendrier de net-entreprises : samedi
05/12/2026 → lundi 07/12, dimanche 15/11/2026 → lundi 16/11).

Trois **inférences**, écrites dans le module et rendues dans le champ `inference` des réponses : « non ouvré » se lit
sur le calendrier du point de dépôt (samedi, dimanche, les onze fêtes légales de `feries::feries`), jamais sur les
fériés chômés de la compagnie (`feries::chomes`) ; « jour ouvrable suivant » se lit « premier jour ouvré » (un vendredi
férié reporte au lundi, aucune pièce officielle ne montre ce cas) ; la veille de l'annule-et-remplace est celle de
l'échéance reportée.

Tout ce qui parle de la date limite de dépôt passe par lui : l'état du mois et l'annule-et-remplace
(`Moteur::limite`), les régularisations, le bilan des mois, l'échéancier, les rappels, le mois
hors délai, l'horloge des compagnies fictives, et la date butoir d'un **signalement d'arrêt subrogé** (R. 133-14, II :
avec la DSN du mois de l'événement, donc avec son report). Les routes rendent
`echeance_depot` (`echeance_dsn` sur une obligation) : `jour`, `heure` (`12:00`), `nominale`, `reportee`, `pourquoi`,
`phrase`, `veille_annule_et_remplace`, `textes`, `inference`. **Une seule date n'en dépend pas** : la date de paiement
du bloc 20 (`S21.G00.20.011`, `dsn.rs`, `echeance_mois_suivant`) reste le 5 ou le 15 de R. 243-6, qui ne prévoit
aucun report, et aucun texte déposé ne dit qu'un prélèvement se reporte.

### Un individu s'identifie par son NIR **ou** par son NTT

`S21.G00.30.001` (le NIR) est **conditionnelle**, et c'est ce qui permet de
déclarer quelqu'un qui n'est pas encore immatriculé — une première embauche,
un artiste étranger. En son absence, la norme exige le **numéro technique
temporaire** `S21.G00.30.020` (CCH-12), et le moteur le fabrique :
`sexe + SIREN + matricule`, jamais saisi (`declarations/src/ntt.rs`).

| | |
|---|---|
| ce qui l'écrit | `ntt::poser_nir` / `ntt::poser_ntt`, appelés par les émetteurs de bloc 30 — `dsn.rs`, `fctu.rs`, `signalement.rs`, `amorcage.rs` |
| les règles | CSL-11 (commence par 1 ou 2), CSL-12 (aucun espace), CCH-13 (caractères 2 à 10 = le SIREN), longueur [11,40] — trois d'entre elles ne sont **pas** dans le relevé des formats, comme pour le NIR |
| quand les deux partent ensemble | la déclaration du mois où le NIR a pris effet : « le NTT doit être renseigné sur la première DSN où le NIR est attribué », pour raccorder les deux identités |
| ce qui le date | l'arrivée du NIR sur une fiche qui existait est un changement daté (`changements_a_dater`, `routes/src/fiches/ecriture.rs`) : la fiche dit « sans NIR » jusqu'à la veille — seule case qui, en se remplissant, demande sa date |
| ce qu'il n'est pas | une donnée de gestion : il n'ouvre **aucun droit**, et ne s'imprime ni sur un bulletin, ni sur un contrat, ni sur un certificat |

Deux conséquences hors DSN : la **DPAE** part alors avec sa zone NIR à blanc,
ce qui vaut demande d'immatriculation (formalité `IMMA`) ; et le **taux de
PAS** ne viendra jamais, la DGFiP n'ayant personne à qui répondre — c'est la
grille de l'article 204 H du CGI qui s'applique (`droit/src/pas.rs`, la section
`pas_taux_par_defaut` du barème de l'année).

Un salarié sans NIR, identifié par son seul NTT, a été déposé en test :
**0 anomalie bloquante, 0 non bloquante**, certificat de conformité délivré.

### Le montant Urssaf : un calcul

Le bordereau Urssaf d'une DSN (22.005, recopié en 20.005) est la somme de ses
lignes 23, chacune valorisée au taux de la table des CTP de l'Urssaf pour la
période (plafonné pour le qualifiant 921, déplafonné pour le 920, le taux AT
arrondi à part, les réductions de format F en déduction), arrondie à l'euro
ligne par ligne : `documents/src/bordereau.rs`, table
`logiciel/donnees/urssaf-codes-types-personnel.csv`.
Rejouée sur 75 DSN mensuelles acceptées d'une compagnie, la règle en retrouve 74 au centime
(octobre 2025 : 394 pour 393). Un code absent de la table fait refuser : le
bloc est un **ordre de télépaiement**, un montant faux fait un prélèvement faux.

### Les cotisations se calculent rubrique par rubrique

Le moteur n'applique pas les taux au brut global : il les applique à **chaque
rubrique de salaire**, arrondit chaque montant, puis somme (`engagement/src/calcul.rs`, « les assiettes, par rubrique
de salaire »). L'assiette CSG suit la même règle ; les cotisations CSG, en revanche, se calculent une seule fois
sur l'assiette agrégée.

La différence ne se voit pas sur un contrat au cachet pur, qui n'a qu'une rubrique. Sur un bulletin d'un cachet à
130 € et de 12 h à 20 €, elle se voit, et c'est le calcul par rubrique que les DSN acceptées montrent :

| | rubrique par rubrique | brut global | DSN acceptée |
|---|---|---|---|
| Assiette CSG | 367,63 | 367,64 | **367,63** |
| Charges patronales | 212,99 | 213,00 | **212,99** |
| Coût employeur | 582,99 | 583,00 | **582,99** |

L'arrondi est **au demi supérieur** (`socle::grandeurs::Montant::au_centime`, le seul arrondi au centime ; le même, sur
la valeur exacte, fait le montant d'une indemnité de rupture, `Montant × MoisDeSalaire`) : c'est ce que montrent les 144 cas ambigus des cotisations
`S21.G00.81` de ces DSN, 144 sur 144.

## La nature du contrat, et les salariés permanents

Le calcul, la déclaration, le signalement de fin de contrat et l'écran d'un permanent sont ceux d'un intermittent,
avec ce que la nature du contrat change. La prévoyance des permanents est un taux que **la convention fixe, donc le
logiciel le livre**.

**La case « emploie des permanents » ne règle que ce que le moteur propose.** Elle est datée (l'historique de la fiche
Employeur) et se lit par une seule fonction, à la date qui compte : `Contexte::emploie_des_permanents_pendant(debut,
fin)`. Ce que le moteur propose et ce qui est dû sur une période, une seule réponse le dit,
`engagement::permanents::Permanents::de` : `proposes` (la case sur la période : un CDI ou un CDD neuf s'y propose) et
`dus` (les engagements payés au mois qui y courent et ont commencé la case cochée). Les natures d'une carte neuve
(route `saisie` du mois), les modèles de contrat, les cases des fiches (`montres`), les contrats des organismes,
« Pour démarrer » et les états d'export la lisent. **Ce qui est dû se montre toujours** : un permanent engagé avant
que la case se décoche se paie, se termine et reçoit ses documents (la portabilité de ses garanties comprise) comme
avant ; seul un contrat payé au mois qui **commence** sans la case se refuse (au calcul, à son début ; l'avenant qui y
ferait passer un contrat, à l'écriture).

### Le taux d'une branche n'est pas une donnée de compagnie

`logiciel/donnees/prevoyance-conventionnelle-base.json` porte la prévoyance des
permanents telle que la fixe la convention collective, et `droit/src/bareme.rs` (module `prevoyance`)
la lit. 1,20 % de la tranche A est vrai pour **toutes** les entreprises de
l'IDCC 3090 : le mettre dans le barème d'une compagnie, c'est le ranger là où
aucune autre ne le trouvera. La ligne de partage, et elle vaut pour la suite :

| | où ça vit | qui tranche |
|---|---|---|
| ce que la loi ou la convention **impose** | catalogue livré avec le code | personne — le moteur applique |
| ce que l'entreprise **choisit** | `config/entreprise.json` | la compagnie |
| ce que le moteur **ne peut pas savoir** | la fiche du salarié | il pose la question |

Concrètement, pour l'IDCC 3090 : le moteur applique **1,20 % de la tranche A,
100 % patronal** (art. 12.6), **porté à 1,50 %** pour un cadre (ANI du
17/11/2017) — sans rien demander, parce que c'est obligatoire. Une compagnie
qui n'a rien saisi est donc correctement couverte. Elle n'écrit
`prevoyance_permanents` dans sa fiche que pour ce qu'elle a **en plus** :
l'extension facultative à la tranche 2 conventionnelle (2,32 % pour tous,
2,62 % pour les cadres — assiette : du plafond à **quatre** plafonds, pas huit,
d'où la base `t2_conventionnelle`), ou un contrat d'entreprise plus favorable.
Un contrat **sous** le minimum de branche est refusé : ce n'est pas un choix.

Et ce qui ne se devine pas se demande : la prévoyance d'un **non cadre**
s'ouvre après un an d'ancienneté **dans la branche**, pas dans l'entreprise.
Quand le salarié a moins d'un an chez nous et que sa fiche ne dit rien, le
moteur refuse et réclame `prevoyance_branche_depuis` — supposer qu'il vient de
la branche ferait cotiser pour rien, supposer le contraire laisserait un
salarié découvert pendant un an.

Le catalogue porte **dix** conventions : 1285, 1790, 1922, 2121, 2412, 2642, 3090, 3097, 3241 et 3252. Une convention
qui n'y est pas refuse, et une convention relevée mais pas confirmée (`applicable: false`) refuse aussi, en disant ce
qui a été lu (`prevoyance::regime`, dans `droit/src/bareme/prevoyance.rs`). La **1285 (CCNEAC)**, le secteur
subventionné, y porte — non cadres 0,95 % T1,
cadres 1,50 % T1 + 0,81 % T2, 100 % patronal, dus dès l'embauche (art.
XII.2.1.2 et XII.2.1.5), la tranche 2 allant du plafond à **quatre**
plafonds. Le texte se lit dans la **base KALI de la DILA** (open data,
sans compte, là où Légifrance refuse les robots) : la base complète, puis
toutes ses livraisons quotidiennes jusqu'à la veille, pour lire la version
**en vigueur** de chaque article. Elle porte aussi la **santé** des
permanents, qui est un taux de la convention et non un contrat à niveaux :
0,81 % du PMSS en 2026, 0,89 % au 01/01/2027, au moins pour moitié patronal
(XII.2.1.10 et 11) — `droit::bareme::prevoyance::sante_conventionnelle`.

Un écart est à connaître : la CCNEAC ajoute à l'interbranche, **pour ses
intermittents cadres techniciens seulement** (XII.2.2.1), 0,45 % en TA et
0,95 % en TB — 2,14 patronal en TA au lieu de 1,69, et une tranche B qu'une
compagnie privée n'a pas. Ses artistes cadres restent à l'interbranche
(XII.2.2.4). La couche 1285 du barème le porte sous
`par_categorie.cadre.par_statut.technicien`, et la tranche B s'assied sur
`t2_prevoyance_journaliere` (du plafond journalier à quatre fois lui).

### Ce qu'un permanent déclare, et ce qui se réclame salarié par salarié

La prévoyance des permanents :
1,20 % de la tranche A pour la 3090, porté à 1,50 % pour un cadre, 100 %
patronal ; la CASC-SVP d'un permanent est celle de l'article 4.22 (0,50 % de la
tranche A mensuelle, 100 % patronale) ; les blocs 54 (92 santé, 93 prévoyance)
et les bases 31 (059) se lisent sur les lignes du bulletin. La section
`par_nature.permanent` du barème est complète en 2025 et en 2026.

Ce qui reste est **propre à chaque compagnie** et ne bloque qu'elle :
les références de ses contrats de prévoyance et de santé (`adhesions_prevoyance` de `config/organismes.json`, composées
en `par_nature.permanent` des organismes, dans l'ordre prévoyance puis santé), que seule la DSN demande
(`declarations::dsn::affiliations`) : la paie se valide sans elles. **Deux faits se réclament salarié par
salarié** : le niveau de garantie santé (`sante_svp`) et, pour un non cadre de
moins d'un an dans l'entreprise, son ancienneté **dans la branche**
(`prevoyance_branche_depuis`), qui ouvre sa prévoyance.

### Un cadre permanent n'est pas un cadre intermittent

`par_categorie.cadre` du barème décrit un cadre **intermittent** : tranches
journalières, prévoyance de l'accord interbranches. Appliquée à une
administratrice en CDI, elle lui donnerait des plafonds à la journée et la
prévoyance de quelqu'un d'autre, en silence.
`droit::bareme::bareme_cadre` lit `par_categorie.cadre_permanent` quand le contrat est
mensuel, et refuse si le barème n'a pas cette section : mêmes taux Agirc-Arrco (le régime est unifié), mais l'Apec sur
quatre plafonds **du mois**. Sa prévoyance, elle, vient de la convention.

**La CET est due par tout permanent, cadre ou non** (ANI Agirc-Arrco du 17/11/2017, art. 37 : « Pour les participants
dont la rémunération excède le plafond » ; le tableau des permanents d'Audiens) : la ligne `cet` est de
`par_nature.permanent`, sur `cet_mensuelle` (`droit::plafond::Regularisees`), régularisée sur l'année et dite à sa
bascule (`droit::plafond::BasculeDeLaCet`) ; nulle, elle n'est pas au bulletin. Un cadre intermittent la paie fondue
dans ses tranches journalières (`cet_si_depasse`, `Assiette::Cet`).

**La retraite complémentaire d'un intermittent non cadre se compte sur l'année** (Audiens, Paramètres : « ce sont les
plafonds annuels qui doivent être retenus, quelle que soit la durée du travail » ; circulaire Agirc-Arrco 2018-09-DC,
annexe A, art. 1 : « dans les limites annuelles des assiettes T1 et T2 ») : ses lignes `retraite_t1`, `retraite_t2` et
`cet` (le corps du barème et `par_statut.technicien`) sont sur `t1_annuelle`, `t2_annuelle` et `cet_annuelle`, ses
tranches de l'année chez la compagnie sous le plafond annuel (`plafond_securite_sociale.annuel`), calculées par le même
chemin qu'une paie qui se régularise (`droit::plafond::tranches_sous_le_plafond_annuel`) sur ses paies d'intermittent
validées des mois d'avant (`conges::retraite_des_mois_anterieurs` ; une paie reprise d'un ancien logiciel n'y entre
pas : l'année commence au premier mois payé ici), et les contrats précédents du mois. Le plafond de la Sécurité sociale de ses
paies se régularise à part, sur la somme de leurs plafonds, celui d'un technicien seulement (`droit::plafond::se_regularise`). Sous le plafond annuel, la tranche 1 de chaque rubrique est son brut : rien ne change.
Le 131 de sa tranche 1 (sa ligne `retraite_t1`) se déclare sous la base 43, `t1_annuelle` ; celui de sa tranche 2 et
de sa CET (`retraite_t2`, `cet`) sous la base 23. Seule la paie dont le barème pose `retraite_t1` sur `t1_annuelle`
écrit les tranches de l'année : un cadre intermittent retire la tranche 2 et la CET de l'année
(`par_categorie.cadre.rubriques_retirees`) et cotise sur ses tranches journalières, limitées en 2026 au plafond mensuel
pour le mois civil (`limite_du_plafond_journalier`) ; un permanent les retire de même (`par_nature.permanent`).

`logiciel/donnees/contrats-base.json` porte ce que la DSN écrit de la **structure** d'un
contrat, par nature. Trois
natures : `cddu_spectacle` (l'intermittent, et le défaut d'un engagement qui
ne dit rien), `cdi`, `cdd`. Chaque code y porte sa valeur, sa phrase et sa
source ; `droit/src/natures.rs` les lit et ne décide rien.

Ce qui sépare un permanent d'un intermittent, en une page :

| | intermittent | permanent |
|---|---|---|
| ce qu'il vend | des cachets, des heures, **à des dates** | une **durée du travail** |
| quotité (40.011) | journée (12), ≤ 31 (CCH-12 du bloc 40) | heure (10), ≤ 250 (CCH-13 du bloc 40, p. 189 ; 3250 est le plafond de la mesure 53.002) |
| fin prévisionnelle | obligatoire | absente sur un CDI |
| numéro d'objet (40.050) | oui | **INTERDIT** — CCH-11 ne l'autorise que pour les natures 02 et 10 |
| congés payés | caisse des Congés Spectacles (40.022, cotisation 15,5 %), sauf un CDDU de douze mois ou plus | chez l'employeur : compteur, indemnité, solde ; sauf le CDD de droit commun de moins de douze mois d'un artiste, déclaré à la caisse (`caisse_conges::affilie`) |
| assiettes FNAL / taxe d'apprentissage | brut **majoré** de 11,5 % et de 10 % (CSS L. 243-1-3, D. 243-0-2), pour un contrat déclaré à la caisse des Congés Spectacles | brut nu ; tranche 1 majorée de 11,5 % (FNAL) et brut majoré de 11,5 % (taxe d'apprentissage) pour un contrat déclaré à la caisse (`par_caisse_conges.affilie` du barème) |
| plafond de Sécurité sociale | par paie : 12 × le PSS horaire par journée pour un artiste engagé moins de cinq jours, sinon le PSS au prorata des jours calendaires du contrat dans la paie (`plafond.rs`) ; pas de régularisation | la période de paie (R. 242-2), proratisé à la quotité d'un temps partiel sauf renonciation de l'établissement (`40.084` en P27V01) ; régularisé sur l'année civile, sauf un artiste |
| chômage | 9,75 / 2,40 dans la limite de quatre plafonds, recouvré par **France Travail** | 4,00 + AGS 0,25 dans la limite de quatre plafonds de la période, recouvré par l'**Urssaf** (CTP 772, 937) |
| retraite complémentaire | taux Audiens, tranches **journalières** | droit commun, tranches **mensuelles** |
| formation professionnelle | 2,00 % (CTP 983) | 0,55 % (CTP 959) |
| mutuelle santé | aucune | **obligatoire** (ANI, art. L911-7) |
| fin du contrat | contrat infra DSN mensuelle à son terme (031) : DSN mensuelle, circuit dérogatoire 62.017 = 01 (la norme le réserve au contrat infra DSN mensuelle, p. 277) ; un FCTU si le salarié le demande. Rompu avant son terme (036, 037, 084…), ou déjà déclaré par la DSN d'un mois précédent : 62.017 = 02 et **signalement nature 07**, sous cinq jours ouvrés (CCH-12, fiche 2062 ; `Nature::signalement_fctu`) | **signalement nature 07** (FCTU), sous cinq jours ouvrés |
| blocs 51 | les quatre valent le brut | 001 brut, 002 assiette chômage, 003 salaire rétabli, 010 salaire de base |
| bloc 53 | jours (12), cachets (37), heures (35) | heures (10), absences en type 02 |

### Le barème a trois étages : le socle livré, la couche de convention, la surcouche de la compagnie

Les taux de **droit commun** — Urssaf, Agirc-Arrco, chômage, CSG, plafond, SMIC, et les taux de la **branche** du
spectacle — sont les mêmes pour tout le monde ; ce qui est **propre à une entreprise** tient en un nombre : son taux
AT/MP notifié, lu dans sa configuration. Les premiers sont livrés : une compagnie qui installe PuppetPaie ne relève pas
elle-même les taux nationaux.

```
logiciel/donnees/bareme.json            le socle : droit commun + tout le spectacle, chaque case datée
  └─ section `par_convention`           la couche de SA convention, choisie par l'IDCC
config/baremes/2026.json                la surcouche de la compagnie, ce qu'elle corrige du socle
config/effectifs.json                   son effectif, écrit par le moteur depuis
                                        les retours de nature 118 (envois/src/releve_retours.rs)
```

**Le socle est une seule suite de valeurs datées, sans année.** Chaque case de `bareme.json` est une liste
`{depuis, valeur, source}`, la plus ancienne d'abord ; une valeur vaut de son `depuis` jusqu'au `depuis` suivant de la
même case (une `valeur` nulle finit la case). Une case qui n'a jamais changé n'a qu'une valeur ; un bloc qui change
d'un coup est une seule valeur datée. Lu à un jour (`forme_bareme::lire_le_socle`), chaque case donne sa valeur de ce
jour ; les `depuis` font les époques (`EpoquesDuBareme`). Une case facultative qui n'a pas encore de valeur ce jour-là
est vide ; une case exigée sans valeur fait refuser, ce jour-là, le calcul qui lit le barème (`SansValeur`). La clé `socle` d'une surcouche écrite avant se lit
et ne dit rien.

**Trois étages, et le deuxième est une bifurcation.** Le corps du socle porte
le droit commun (Urssaf, Agirc-Arrco, CSG, plafond, SMIC) **et** ce qui vaut
pour tout le spectacle : Congés Spectacles 15,50 % (la même caisse pour la
3090 et la 1285), chômage 9,75 / 2,40 des annexes 8 et 10, prévoyance des
intermittents **non cadres** (0,12 / 1,11 — identique dans les deux
conventions), formation 2,00 %, Thalie Santé 0,42 %. Ce qu'une **convention**
change est dans sa couche : la cotisation conventionnelle (CASC-SVP 0,50 %
pour la 3090, **FNAS 1,45 %** pour la CCNEAC) et la prévoyance des
intermittents **cadres** (1,69 interbranche, **2,14** en CCNEAC, plus 0,95 en
tranche B). C'est `idcc` de la fiche Employeur qui choisit — pas le code.

**Une convention sans couche fait refuser le moteur**, et c'est le point :
payer un salarié d'une autre branche avec la CASC-SVP de la 3090 — une
cotisation qu'il ne doit pas, un FNAS qu'il doit et qui manque — ne se
verrait sur aucun bulletin. Une couche `applicable: false` refuse aussi :
ses nombres sont relevés, pas confirmés, et le refus dit ce qu'il reste à relever.

**Ce qu'une couche peut porter en plus de rubriques à fondre** :

- `contributions_conventionnelles` : des rubriques posées par
  `droit::bareme::bareme_convention` **après** le statut et la nature du contrat,
  donc pour tout le monde — la section `technicien` du socle recopie la
  CASC-SVP de la 3090 dans son `ccn`, et le FNAS doit la remplacer là aussi.
  Un taux peut y dépendre de la **représentation du personnel** de la fiche
  entreprise (`representation_personnel`, lue par
  `droit::bareme::representation_du_personnel`, confrontée à l'effectif) et de la
  nature du contrat : c'est le FNAS, 1,45 % sous onze salariés ou sans
  représentation, 0,825 % (permanents) / 1,325 % (intermittents) avec un CSE
  conventionnel ou un CSE adhérent, rien avec un CSE qui n'adhère pas.
- `contributions_dsn` : les contributions que la DSN déclare sous une
  **adhésion Audiens** de la compagnie, comme la CASC-SVP de la 3090 — le
  FNAS et le FCAP de la CCNEAC. `dsn::contributions_dsn` les résout mois par
  mois (l'adhésion, `"contribution": "FNAS"`, se compose du barème du mois, `droit::organismes`,
  sans rien de la compagnie), et `dsn::places_par_contrat` réserve autant
  d'identifiants d'affiliation de plus : trois pour la 3090, quatre pour la 1285.

`EpoquesDuBareme::empiler` (`droit/src/contexte.rs`) empile les trois, une fois par époque de l'année (entre deux
jours où une valeur datée du socle commence, le barème est le même : `droit::contexte::EpoquesDuBareme`), sous
`Contexte::bareme`, et c'est le seul endroit qui le fait : le reste du moteur lit un barème déjà fondu et n'a pas à
savoir d'où vient quel nombre.

**La règle de fusion a une subtilité.** Un dictionnaire se fond clé par clé.
Une **liste d'objets nommés** — les rubriques du bulletin (`id`), les
cotisations DSN (`code81` + `affectation`) — ne se remplace pas en bloc : la
surcouche reprend celles qu'elle nomme et laisse les autres. Une entreprise
de plus de cinquante salariés corrige son FNAL en une ligne :

```json
{"annee": 2026, "socle": 2026,
 "rubriques_bulletin": [{"id": "autres_2", "taux_pat": 0.35}]}
```

Une liste de **valeurs** (les paliers du SMIC, les composants d'une
cotisation), elle, se remplace en entier.

**Le marqueur `socle` est explicite, et c'est voulu.** Un fichier qui ne le
porte pas est un barème **complet**, pris tel quel (`droit/src/contexte.rs`, la lecture du marqueur). Deviner serait
dangereux dans les deux sens — une surcouche prise pour un barème complet paierait avec trois taux,
un barème complet pris pour une surcouche hériterait de taux qu'il a de
bonnes raisons de ne pas avoir.

**Le taux AT/MP se lit dans la configuration** : la fiche Employeur (`taux_atmp`, datée comme toute la configuration)
pour le siège, la ligne de chaque autre établissement (`etablissements[].taux_atmp`) ; `droit::contexte` le pose sur la
pile, la surcouche ne le porte pas. Chaque ligne de la case dit le code, le taux, la date à partir de laquelle il vaut
et d'où il vient (l'import, la notification reçue, la saisie, le taux collectif de l'arrêté pour un risque « TC », inscrit
à l'ouverture : `routes::atmp`) ; la paie ne lit qu'elle (`droit::bareme::taux_atmp_de_l_annee`). Les rubriques du socle
portent leur **facteur** (`_facteur_atmp`) — 0,70 pour un artiste, dont les taux Urssaf sont abattus de 30 % (arrêté
du 24/01/1975), 1 pour tout le monde d'autre — et `droit::bareme::bareme_atmp` fait la multiplication.

**Trois valeurs du socle supposent une entreprise de moins de onze
salariés** : le FNAL à 0,10 % (0,50 % à partir de 50), la formation
professionnelle des permanents à 0,55 % (1,00 % à partir de 11), et le
`tdelta` de la réduction générale, 0,3781 au FNAL 0,10. Au-delà de chaque seuil, le socle porte aussi la valeur due,
avec son texte (`seuils_effectif.valeurs[].au_dela`, `droit::forme_bareme::AuDelaDuSeuil`).

### L'effectif et ses seuils

**Ce que l'effectif change est écrit pour être LU** : la
section `seuils_effectif` du socle dit, pour chaque seuil, ce qu'il change (formation des permanents à onze salariés ;
FNAL, son assiette, son bloc 78 et `tdelta` à cinquante) : la valeur sous le seuil (`effets`) et celle au-delà
(`au_dela`), écrite comme une surcouche l'écrit et fondue par le même chemin (`contexte::fondre_les_modifications`).
Les CTP du bordereau qui changent avec eux (959 et 971, 332 et 236) se choisissent par l'effectif (`effectif_sous`,
`effectif_au_moins` de `organismes-base.json`), et l'échéance de la DSN aussi.
`droit/src/contexte.rs` la confronte à l'effectif de chaque année (`EffectifsParAnnee`), qui se lit dans
`config/effectifs.json`, écrit par `envois/src/releve_retours.rs` seul, avec d'où il vient
(`ProvenanceDeLEffectif`) : celui que l'Urssaf calcule et renvoie en CRM de nature 118, au relevé ; sinon celui que la
compagnie dit (la route `effectif`, sous « Avancé » de la fiche Employeur) ; sinon celui que les paies reprises d'un
ancien logiciel donnent, écrit à l'import et à la première ouverture d'une version neuve. Un seuil n'est franchi
qu'après cinq années consécutives connues, toutes au moins au seuil (L. 130-1, II) ; **une année dont l'effectif n'est
pas connu compte sous le seuil** (Léandre, 20/12/2026 : « Pour justement éviter de bloquer ») : rien ne refuse faute
d'effectif, et « Pour démarrer » ne le demande pas. **Un seuil franchi, le moteur pose lui-même ce que le socle porte
au-delà** (`contexte::franchir_les_seuils`), avant la surcouche de la compagnie, qui n'a rien à écrire ; il ne refuse
que la surcouche qui écrit, sous un seuil, une autre valeur que celle du socle (`contexte::controler_effectif`). **À
partir de onze salariés, le versement mobilité se dit** : son taux est celui de la commune du siège, que l'adresse de la
fiche Employeur dit : sa commune se choisit dans la liste de son code postal (la base officielle de La Poste,
`droit::communes`), et son code INSEE s'en déduit (`contexte::versement_mobilite_du_siege`) ; aucune case de plus. Tant
que la commune n'est pas l'une de celles de son code postal, les paies d'une compagnie d'au moins onze salariés la
demandent en la nommant (`contexte::controler_le_versement_mobilite`). Ses taux (le versement mobilité, l'additionnel, le
régional et rural) se lisent au jour de la paie dans la table de l'Urssaf livrée (`droit::mobilite`,
`logiciel/donnees/versement-mobilite.csv`) ; chacun fait sa ligne de paie et sa ligne du bordereau
(`bareme::versements_mobilite`). Une surcouche qui écrit un versement mobilité sous onze salariés refuse, comme celle
qui écrit autrement ce que le socle pose au-delà d'un seuil (`contexte::controler_l_au_dela`).

- **Une compagnie neuve** n'a qu'à renseigner `premiere_embauche` sur sa fiche :
  avant elle, aucun salarié, et pendant cinq ans aucun seuil ne peut être franchi.
- **Une compagnie venue d'un autre logiciel** reçoit, à l'import, l'effectif de chaque année que ses paies reprises
  donnent, calculé selon R. 130-1 (`droit::effectif`, la règle même de l'Urssaf simulée) depuis les contrats que ces
  paies paient (`engagement::effectif_repris::effectifs_repris`) ; la moyenne ne prend que les mois dont une paie est
  reprise. Une année ne s'écrit pas quand une de ses paies a un contrat qui ne se compte pas (sa nature, son motif de
  recours d'un CDD, les heures d'un permanent : aucune pièce ne les dit), quand un de ses mois se paie ici, quand elle
  n'est pas finie, quand c'est l'année de la première embauche sans paie reprise du mois de l'embauche (L. 130-1, I,
  troisième alinéa : l'effectif présent le dernier jour de ce mois), ni, sans date de première embauche, quand c'est
  l'année de la plus ancienne paie reprise (peut-être celle de l'embauche). Ce que la compagnie dit ensuite l'emporte,
  et un 118 l'emporte sur tout. Les taux qu'une pièce reprise a appliqués ne disent pas l'effectif : sur un bulletin,
  le modèle (arrêté du 25/02/2016) les regroupe en « Autres contributions dues par l'employeur », et dans une DSN le
  taux d'une cotisation ne se lit qu'avec le contrat qu'elle cotise.
- Ces seuils-là (formation, FNAL, échéance de la DSN) sont ceux du code de la
  sécurité sociale ; ceux du CSE (CCNEAC, 11 et 50) relèvent du code du travail,
  et le moteur ne les tranche pas avec l'effectif de l'Urssaf : la représentation
  déclarée fait foi (`droit::bareme::representation_du_personnel`).
- Le FNAL de l'artiste en CDI a sa propre valeur, dans la section de son statut sous la nature
  (`par_nature.permanent.par_statut.artiste`, `Section::StatutDansLaNature`) : à cinquante salariés, le socle y porte
  0,35 (la page Urssaf des taux réduits).
- Le même module refuse une **adhésion à une organisation patronale** dont la
  couche n'est pas relevée (`par_organisation_patronale`) et un **second
  établissement** incomplet (adresse, taux AT/MP) ; complet, il a sa propre DSN
  (`droit/src/contexte.rs`, `declarations/src/dsn.rs`). Le contrôle (`contexte::controler`) est fait à l'empilement de
  chaque époque (`EpoquesDuBareme::empiler`), par où passe toute lecture du barème.

### Le barème a deux axes, pas un

Le corps d'un barème **décrit un intermittent**. `par_statut` dit s'il est
artiste ou technicien — c'est-à-dire si ses taux Urssaf sont abattus de 30 %
(arrêté du 24/01/1975). `par_nature` dit si son contrat est un CDDU ou un
contrat permanent. **Les deux sont indépendants** : un comédien en CDI garde
ses taux abattus *et* perd les Congés Spectacles. La pile est toujours la
même, dans cet ordre, et elle ne s'écrit qu'à un endroit, `droit::bareme::bareme_applique` :

```
établissement du salarié → statut (bareme_du_statut) → taux AT/MP → nature (bareme_de_la_nature) → statut dans la
nature (bareme_du_statut_dans_la_nature) → caisse des Congés Spectacles → convention → CASC → santé → retraite en tranche 1 → catégorie (bareme_cadre) →
prévoyance → régime local → versement mobilité
```

La pile finie se lit une fois, typée (`droit::forme_bareme::Pile`, qui refuse une clé inconnue) ; le calcul du bulletin
et la DSN (`dsn::cotisations`, le bloc 54) lisent ces types ; en sauter un étage,
ce serait déclarer les cotisations de quelqu'un d'autre.

La section `par_nature` empile par identifiant (`rubriques` remplace,
`rubriques_retirees` enlève, `rubriques_ajoutees` insère) ; seule la
**réduction générale se complète** au lieu d'être remplacée — sa formule vient
du statut, et la nature ne change que la destination de la part chômage
(`018:urssaf` et CTP 668 pour un permanent, `018:chomage` et CTP 671 pour un
intermittent).

**La section `par_nature.permanent`** des barèmes 2025 et 2026 porte la source de chaque taux. La fiche de paramétrage
Audiens (version 139) porte les permanents : la **santé** (1,44 / 1,84 / 2,04 % du PMSS selon le niveau) et la
**CASC-SVP** (0,50 % de la tranche A). La **prévoyance des permanents** vient de la convention, pas du barème (voir
plus haut), et la rubrique porte `rempli_par` comme la mutuelle. Les identifiants techniques des deux
**affiliations DSN 059** viennent de la fiche de paramétrage de l'entreprise, qui n'existe qu'une fois l'entreprise
adhérée au régime de sa branche : ce sont ses références d'adhésion, saisies dans `config/organismes.json`. La santé ne
se relève pas dans un barème : c'est un **forfait** dont le niveau se lit sur
le bulletin d'adhésion du salarié (`sante_svp` sur sa fiche), et sans ce
choix le moteur refuse, salarié par salarié.

### Le bordereau Urssaf d'un permanent

Les CTP viennent de la **table des CTP de l'Urssaf** (open data,
`open.urssaf.fr`, re-téléchargeable et donc re-vérifiable) : 100 (RG cas
général, avec le taux AT), 635 et 430 (compléments maladie et allocations
familiales — le CTP 100 porte encore les anciens taux réduits 7,00 et 3,45),
332 (FNAL plafonné), 772 (chômage), 937 (AGS), 959 (CFP), 987 (CPF-CDD, 1 % du
brut d'un CDD de droit commun, C. trav. L. 6331-6 : la somme des cotisations 129 du
nominatif ; le barème l'ajoute par `bareme::bareme_cpf_cdd`), 668 (réduction
générale **étendue**, celle qui inclut le chômage : la somme des 018 de l'Urssaf
du nominatif, parts sécurité sociale et chômage, guide déclaratif Urssaf § 8.2 ;
`dsn::reduction_a_l_urssaf`, la même lecture pour le bordereau courant et pour
celui d'une correction). Une correction qui fait
**baisser** la réduction l'écrit sous son CTP de régularisation, 669 (801 pour
le 671 d'un technicien intermittent), en assiette (23.004) et sans signe, et
non en montant négatif (guide § 8.2, schéma ; `reduction_generale.dsn.ctp_regularisation`
du barème). Un mois qui porte un
permanent sans aucun CTP marqué `"nature": "permanent"` **refuse** : le
bordereau est un ordre de prélèvement.

Le CTP 983 de l'intermittent est conditionnel (`"nature": "intermittent"`) ;
les compléments abattus 432 et 636 ne portent que le brut des **artistes**
(`"statut": "artiste"`), et un technicien intermittent relève des compléments au
taux plein 430 et 635 (`"statut": "technicien"` : « Les
techniciens ne sont pas concernés » par les taux réduits, page Urssaf déposée dans
`atelier/reference/sources/urssaf-taux-reduits-artistes/`). Une ligne de
`ctp_urssaf` peut dépendre de l'effectif (`effectif_au_moins`, `effectif_sous`, lus
par `dsn::Seuils` dans `config/effectifs.json`) : le FNAL des artistes passe du 334
plafonné au 316 « totalité » à cinquante salariés. L'assiette de la taxe d'apprentissage se
compose — brut majoré de 10 % pour les intermittents, brut nu pour les
permanents, un seul CTP 992.

### Ce que la loi doit à un permanent

`logiciel/donnees/permanents-base.json` porte les nombres, chacun avec son article ;
`droit/src/permanents.rs` porte la règle ; les routes
(`routes/src/imprevus.rs`)
décident. Les articles sont relevés et datés dans
`atelier/reference/sources/code-du-travail/`.

- **congés payés** : 2,5 jours ouvrables par mois, 30 au plus (L3141-3) ;
  période de référence au 1er juin (R3141-4 — le 1er avril du même article
  est celui des *caisses* de congés, donc des intermittents : les deux dates
  cohabitent dans une compagnie de spectacle) ; indemnité **calculée deux
  fois**, le dixième (L3141-24 I) et le maintien (II), le plus favorable
  retenu ; indemnité compensatrice à la fin, **due quelle que soit la cause
  de la rupture** (L3141-28). Le compteur se **dérive des saisies**, jamais
  stocké — même règle que les 507 heures d'un intermittent ;
- **précarité** : 10 % (L1243-8), **pas due pour un contrat d'usage**
  (L1243-10 1°, qui renvoie au 3° de L1242-2), sur la rémunération de chaque
  mois du contrat ;
- **préavis** : L1234-1, et **rien sous six mois d'ancienneté** — la loi y
  renvoie à la convention ou aux usages, et le moteur demande plutôt que
  d'inventer ;
- **indemnité de licenciement** : huit mois d'ancienneté (L1234-9), un quart
  puis un tiers de mois (R1234-2), salaire de référence le plus favorable des
  deux formules (R1234-4), sur les mois du service du salarié, douze au
  plus, depuis le début de son service, comme l'ancienneté de l'indemnité
  elle-même et du préavis (`solde::debut_du_service`) : le début du contrat
  de la carte, ou celui du contrat à durée déterminée, validé ici ou repris
  en entier, qui précède immédiatement le CDI et que celui-ci poursuit à son
  issue (L1243-11 : « Le salarié conserve
  l'ancienneté qu'il avait acquise au terme du contrat de travail à durée
  déterminée » ; « à son issue » se lit comme pour l'indemnité de fin de
  contrat, inférence). Un mois du contrat sans paie connue
  n'est pas un zéro : le salaire de référence et la précarité refusent en le
  nommant, et lisent leurs mois par un seul chemin
  (`solde::brut_d_un_mois_de_service`) : les mois de l'engagement lui-même,
  encore en saisie, s'y calculent comme sa validation les calculera, pour le
  calcul de sa seule carte, qui porte la place de son engagement écrit
  (`saisie::Carte::place`, une clé portée que la vue pose et que la carte
  garde dans toute saisie qui la reprend, entière ou en partie ;
  `etats::CommeLeurValidation`) ;
  un autre engagement du même salarié encore en saisie ne s'y lit pas, ni à
  l'écran ni à la validation, et ne fait rien refuser : ce qui n'est pas validé
  n'existe pas. Un montant **supra-légal est refusé** : son régime
  social est autre, et le moteur ne sait pas l'assujettir ;
- **les trois autres fins d'un CDI** — et c'est le
  **motif de rupture** qui choisit, jamais la ressemblance :
  - **rupture conventionnelle** (motif 043) : son indemnité spécifique ne
    peut pas être inférieure à celle du licenciement (L1237-13), et c'est
    tout ce que la loi dit — le montant est celui de la **convention
    signée**, il se saisit. Le moteur calcule le plancher, refuse en dessous,
    et **n'écrit rien** tant que le montant n'est pas dit. Pas de préavis :
    la convention *fixe* la date de rupture ;
  - **mise à la retraite** (038) : au moins l'indemnité de licenciement
    (L1237-7), préavis de L1234-1 (L1237-6). La **condition d'âge n'est pas
    vérifiée** — L1237-5 renvoie au code de la sécurité sociale — et si elle
    n'est pas remplie, « la rupture constitue un licenciement » (L1237-8) :
    le moteur le rappelle à chaque fois ;
  - **départ à la retraite** (039) : **un palier, pas un cumul** (D1237-1).
    Un demi-mois après dix ans, un mois après quinze, un et demi après vingt,
    deux après trente — douze ans valent un demi-mois, pas trois —, et
    **rien du tout sous dix ans**. Salaire de référence de D1237-2, les deux
    mêmes formules que R1234-4 ;

  **Ce qu'elles supportent ne se lit pas dans le code du travail**, qui n'en
  dit pas un mot : le régime social sort de **L242-1 II 7° du code de la
  sécurité sociale**, et lui-même renvoie au régime fiscal de **l'article 80
  duodecies du code général des impôts** — est exclu des cotisations, dans la
  limite de deux plafonds annuels, ce qui n'est pas imposable. Les deux
  articles se relèvent avec le code du travail (`moteur-atelier releve-codes`). Il en sort trois choses :
  - l'indemnité **légale** de licenciement et celle de mise à la retraite ne
    sont **ni soumises ni imposables** (80 duodecies 3° b et 4° b, qui
    exonèrent « le montant prévu […] par la loi ») ;
  - l'indemnité de **départ volontaire** à la retraite, hors plan de
    sauvegarde de l'emploi, n'est dans aucune exonération : elle est
    **imposable, donc soumise**, et se traite comme un salaire. C'est la
    seule des quatre ;
  - celle de **rupture conventionnelle** dépend d'un fait du *salarié* :
    l'exonération d'impôt du 6° ne joue que s'il **n'est pas en droit de
    bénéficier d'une pension**. S'il l'est, elle est imposable — et reste
    hors cotisations (L242-1 II 7°, second alinéa, « y compris lorsqu'elles
    sont imposables »). D'où **deux rubriques** pour une seule indemnité, et
    un moteur qui refuse de calculer tant que le fait n'est pas dit.

  La **contribution patronale de 40 %** sur la part exonérée d'une rupture conventionnelle ou d'une mise à la
  retraite (L137-12) n'est dans aucune section du barème : le solde de tout compte avertit, à chaque fois, de ce
  qu'elle vaut (`engagement/src/solde.rs`). Son taux **se lit** dans `permanents-base.json`
  (`regime_des_indemnites_de_rupture.contribution_patronale`, d'après la version de L137-12 en vigueur au
  31/12/2025).

  Chacune a **son** code d'indemnité au bloc S21.G00.52 — 001, 003, 005 —,
  et le cahier technique interdit de les intervertir (CCH-21 à CCH-24). Le
  contrôle est au point d'écriture du bloc, dans `dsn.rs` (`permanents::code_52_permis`) : c'est le seul
  endroit par où passent toutes les lignes ;
- **suspensions** (bloc S21.G00.65) : congé sans solde, parental, sabbatique…
  Saisies une fois comme **imprévus** du salarié (`engagement/src/imprevus.rs`) : chaque mois
  traversé en tire sa ligne et son bloc 65, entier, sans recopie. Un **congé payé n'en est pas une** — il est payé, le contrat n'est pas
  suspendu, et le moteur refuse d'écrire le motif « 200 - COP ».

  **Un mois entier sans rémunération** (textes et rapport :
  `atelier/reference/sources/suspension-non-remuneree/`) :
  - la **retenue** d'une absence (arrêt comme suspension) se calcule **au réel du mois** : le salaire du mois
    fois les heures d'absence sur les heures de travail du mois (Cass. soc. 11/02/1982), au taux exact,
    jamais arrondi avant de multiplier ; les heures se comptent au réel, jours ouvrés (lundi à vendredi,
    moins les fériés chômés) fois la durée hebdomadaire sur cinq (fiche DSN 2640 : l'hypothèse « classique »
    quand le planning n'est pas connu ; fiche 2693 : septembre 2026 entier = 22 × 7 = 154 h). Un mois
    entier retire le salaire entier : le brut est 0,00, l'activité rémunérée (53 type 01) 0.00, l'absence
    (53 type 02) les heures réelles ;
  - la **complémentaire santé** : en 3090 les garanties sont suspendues (accord du 19/07/2024, art. 4.2) —
    pas de mutuelle sur le bulletin, pas de rattachement santé dans la DSN ce mois-là (inférence pour la DSN :
    aucune fiche ne le dit) ; ailleurs, la fiche Employeur dit ce que fait le contrat de santé,
    `sante_suspension_non_indemnisee` = « suspendue » ou « maintenue », et sans réponse le mois refuse
    (`calcul::sante_de_la_suspension`) ;
  - un **net fiscal négatif** (une part patronale de santé maintenue et réintégrée) se déclare tel quel en
    50.002, et le montant soumis au PAS (50.013) comme le PAS (50.009) à 0.00 (fiche DSN 1810,
    `pas::du_versement`) ; le net social négatif s'affiche (BOSS, FAQ Q37) ;
  - les **congés payés** ne s'acquièrent pas sur les jours d'une suspension qui n'acquiert pas
    (`acquiert_conges`, L3141-5 ; `imprevus::jours_de_conges_non_acquis`) ; l'**ancienneté** compte pour moitié
    le congé parental (L1225-54) et ne compte pas, en l'avertissant, une autre suspension non rémunérée
    (`imprevus::anciennete_depuis`), pour le maintien de salaire comme pour les années de présence de la prime
    d'ancienneté de la 3090 (texte manquant : ce que l'art. 3.11 compte d'une suspension) ; la prime du mois perd la
    part que perd le salaire (Cass. soc. 12/05/1980, 02/04/2025, `prime-anciennete-absence/`) ;
  - le **salaire de référence** (R1234-4) d'un salarié en arrêt pour sa santé à la rupture se prend sur les mois qui
    précèdent l'arrêt, et des arrêts de santé qu'aucun jour travaillé ne sépare (Cass. soc. 23/05/2017, 12/06/2024,
    05/03/2025 ; `permanents::mois_du_salaire_de_reference`, `imprevus::debut_de_l_absence_qui_deplace_la_reference`) ;
    un congé parental d'éducation à temps plein en cours à la fin les déplace de même (choix de l'éditeur,
    21/12/2026), et un congé parental à temps partiel que la carte d'un licenciement date (`conge_parental_partiel`,
    CJUE 08/05/2019 C-486/18) les déplace à son premier jour ; la
    rupture conventionnelle et la mise à la retraite suivent par leur renvoi à L1234-9, le départ à la retraite prend
    D1237-2 à la lettre ; un arrêt qui ne laisse aucun mois avant lui refuse ; une autre suspension ne déplace rien, et
    ses mois comptent pour ce qu'ils ont versé (`salaire-de-reference-suspension/`).

- **jours fériés** : les onze fêtes légales de L3133-1, dont trois qui
  dépendent de Pâques — le seul calcul du logiciel qui remplace un relevé,
  aucune table officielle ne publiant cette date. Mais **férié n'est pas
  chômé** : la loi n'impose que le 1er mai (L3133-4), les dix autres relèvent
  de la convention ou de l'usage. `droit/src/feries.rs` ne retire donc du
  décompte des jours ouvrables que ce que `config/entreprise.json` déclare
  chômer (`jours_feries_chomes`), et **dit** ce qu'il a compté comme
  ouvrable. À noter : L3133-3 exclut nommément les **intermittents** du
  maintien de salaire un jour férié ;
- **maintien de salaire** pendant un arrêt (L1226-1, D1226-1 à D1226-8) : un
  an d'ancienneté appréciée au premier jour de l'absence, sept jours de
  carence — **aucune** pour un accident du travail, mais l'accident de
  *trajet* garde la sienne —, trente jours à 90 % puis trente aux deux tiers,
  allongés de dix jours par tranche de cinq ans et plafonnés à quatre-vingt-dix,
  le tout imputé sur douze mois glissants. Le moteur rend le **brut avant
  déduction** : les indemnités journalières viennent de la caisse et se
  saisissent (D1226-5) ;
- **certificat de travail** (L1234-19, D1234-6) et **reçu pour solde de tout
  compte** (L1234-20, D1234-7, D1234-8) : produits par
  `routes/src/imprevus.rs`, leur texte en donnée dans `logiciel/donnees/modeles/*.modele` (ou le modèle propre de la compagnie, `socle::fichiers::modele_de`).
  Le certificat est le seul document du logiciel dont le contenu soit
  **plafonné** par la loi — D1234-6 dit « exclusivement ».

## Les signalements d'événements (DSN événementielle)

Le moteur en écrit quatre, dans trois modules :

| `S20.G00.05.001` | message | écrit par |
|---|---|---|
| `04` | signalement d'arrêt de travail | `declarations/src/signalement.rs` |
| `05` | signalement de reprise suite à arrêt de travail | `declarations/src/signalement.rs` |
| `07` | **fin de contrat de travail unique** (FCTU) | `declarations/src/fctu.rs` |
| `08` | **amorçage des données variables** (SADV) | `declarations/src/amorcage.rs` |

**Trois modules et non un**, parce qu'ils ne portent pas la même chose. Les
deux premiers ne portent pas de paie ; le FCTU ne porte que ça — il déclare le
**solde de tout compte** (cahier technique p. 107, « y compris les données du
mois en cours calculées dans le cadre du solde de tout compte »). Le quatrième ne porte
ni paie ni événement de contrat : il **demande** — c'est la seule façon
d'obtenir de la DGFiP le taux de prélèvement à la source d'un salarié sans
attendre une DSN mensuelle, depuis que TOPAze est fermé. Un signalement
d'amorçage vaut pour **un unique individu** (base de connaissances DSN, fiche
2117) : cinq salariés à amorcer, c'est cinq fichiers.

**Le bloc 40 est le même dans les quatre**, et c'est voulu : `fctu.rs` et
`amorcage.rs` appellent `dsn::bloc_contrat` (ou `bloc_contrat_fctu`) avec leur nature de déclaration,
et `si_admise` retire ce que cette nature n'admet pas **en lisant le tableau
des usages** de la version du fichier (`usages-dsn-base.json` pour P26V01,
`usages-dsn-p27v01-base.json` pour P27V01) au lieu de recopier la
différence. Une seule vérité sur la façon de décrire un contrat. Ce que la
nature 08 retire par rapport à une mensuelle : le spectacle (`40.049`,
`40.050`, `40.051`), l'accident du travail (`40.039`, `40.040`, `40.043`),
l'identifiant technique d'affiliation (`70.012`) et le bloc 71 — et à
l'inverse, elle **exige** le code APET (`11.002`), que le signalement d'arrêt
interdit — en P26V01 : la norme P27V01 le retire.

**Un CDDU contenu dans une seule DSN n'a pas besoin de FCTU** : à son terme
(031), la fin d'un contrat d'usage **infra DSN mensuelle** part dans la **DSN
mensuelle** avec le circuit dérogatoire `S21.G00.62.017 = '01'` — une
rubrique justement **interdite** dans un FCTU. Le moteur en émet un quand même
si le salarié le demande (la norme le permet, p. 68 et p. 107), en le disant
par un avertissement (`fctu.rs`) ; la mensuelle qui suit écrit alors encore
62.017 = 01 (fiche 1902). **Un CDDU qu'une DSN précédente a déclaré** (il a
commencé un mois d'avant, `droit::natures::ConnuDeLaDsn`) n'a pas cette
dérogation : « le circuit dérogatoire ne peut être utilisé que pour un contrat
d'usage qui n'a pas encore fait l'objet d'une déclaration dans une précédente
DSN mensuelle validée » (bloc 62, 62.017 ; § 2.5.3 : « Dans les autres cas, le
déclarant doit procéder selon la procédure de droit commun (signalement) » ;
fiche 2062 : « la dérogation n'est applicable en DSN que pour les contrats CDDU
infra-DSN »). Sa fin se signale, et la mensuelle écrit 62.017 = 02. Une seule
règle (`Nature::signalement_fctu`, `Nature::codes_fin`, avec ce que la DSN sait
du contrat, au calendrier : `ConnuDeLaDsn::du_contrat`), que lisent la
mensuelle, le FCTU, les fins à signaler et leurs rappels, l'attestation et la
carte d'un engagement (`contrat.rupture`).

**Le délai du signalement d'un contrat d'usage** est celui de toute fin qui se
signale : cinq jours ouvrés. CSS R. 133-14, II, 2° écarte les cinq jours
« conformément aux modalités mises en œuvre pour l'application des articles
R. 1234-9 à R. 1234-12 », et ces modalités, pour un contrat d'usage, sont le
circuit dérogatoire de la fiche 2062 et du § 2.5.3, qui renvoient tout autre
cas à « la procédure de droit commun (signalement) » ; la fiche 1902 dit
« dans les 5 jours » même pour un 031 que le salarié refuse de voir au circuit
dérogatoire. Signaler sous cinq jours ouvrés est juste dans les deux lectures ;
`obligations-base.json`, `signalement_fin_contrat`, `inferences`, dit ce qui
reste ouvert (la lettre du décret, plus large). **Rien de ce qui est parti ne
se relit pour le décider** : le moteur écrit 62.017 au calendrier, et le bloc 62
d'une mensuelle qui redéclare une fin redit ce que le calendrier dit, c'est-à-dire
ce que la DSN de son mois avait écrit (le choix « précédemment transmis » se
reporte, fiche 1902). **L'attestation
attendue** reste l'AER de la mensuelle pour tout intermittent dont le contrat
finit (`aer::due`), sauf pour le contrat d'usage déjà déclaré arrivé à son
terme, qui attend celle du signalement (`aer::attestation_fctu`) : une
INFÉRENCE, écrite sur `aer::due` (la phrase de la fiche 1902 vise un CDDU-D
corrigé, et aucun texte déposé ne dit quelle attestation revient d'un FCTU
d'intermittent).

**INFÉRENCE : la dérogation « AEM » du § 5.2 ne joue plus.** Le § 5.2 compte
parmi les dérogations au signalement les artistes, ouvriers et techniciens du
spectacle « (AEM) », et la fiche 2062 exclut des FCTU les contrats « faisant
l'objet d'une attestation employeur mensuelle (AEM) », désignés par le motif
d'exclusion 40.025. Ce qui la porte : le courriel de France Travail du
28/05/2026 dit que ce motif « doit rester vide » depuis le 100 % DSN (il n'est
qu'au dépôt privé) ; le logiciel ne l'écrit donc pas, et la règle générale des
CDDU s'applique à l'intermittent. Ce qui s'y oppose : le cahier technique
2027.1.1 garde le § 5.2 mot pour mot, et aucun texte public ne dit la
dérogation retirée.

**Ce que l'arborescence tranche, et que le tableau des usages ne dit pas.**
Le tableau dit qu'une rubrique a le droit d'être là ; il ne dit pas si son
bloc s'applique. Les cardinalités du modèle (p. 122, recopiées dans
`logiciel/donnees/fctu-base.json`) le disent :

```
S21.G00.30 - Individu               (1,1)   UN individu, UN contrat :
S21.G00.40 - Contrat                (1,1)   c'est le mot « unique » du nom
S21.G00.62 - Fin du contrat         (1,1)   obligatoire
S21.G00.63 - Préavis                (1,*)   OBLIGATOIRE AUSSI — même sans
                                            préavis, code « 90 »
S21.G00.78 / 81 - bases, cotisations (0,*)  facultatives
```

Et deux contrôles lui sont propres, tenus par le moteur avant tout dépôt :
**CCH-14** (la valeur 31 — base assujettie de prévoyance — interdite en
`S21.G00.78.001`) et **CCH-15** (au moins trois blocs 51, types 001, 002 et
010, par versement).

Un FCTU déposé en test : **0 anomalie bloquante, 0 non bloquante**,
certificat de conformité délivré.

**Un signalement d'arrêt n'est pas une petite DSN mensuelle.** Il ne porte ni
paie, ni cotisation, ni versement, ni bordereau. (Un FCTU, lui, porte la paie
du solde de tout compte — mais pas plus de bordereau ni d'ordre de
télépaiement : les blocs 20, 22 et 23 lui sont interdits aussi.) Son arborescence tient en huit blocs —
envoi, déclaration, contact, entreprise, établissement, adhésions prévoyance,
individu, contrat, arrêt — et le *tableau des usages* du cahier technique
(2026.1, p. 363-371) **interdit** dans une nature 04 ou 05 la quasi-totalité
des rubriques qu'une mensuelle écrit : le code APE, l'adresse de l'entreprise,
le lieu et le pays de naissance du salarié, son adresse, et tout le bloc 40
sauf trois rubriques.

```
S21.G00.40.001   date de début du contrat      O
S21.G00.40.009   numéro du contrat             O
S21.G00.40.019   identifiant du lieu de travail  C
tout le reste du bloc 40                       I  (interdit)
```

Le contrat est donc **désigné**, jamais redécrit : c'est la DSN mensuelle qui
l'a déclaré, et ce sont ces deux identifiants-là qui doivent correspondre.
D'où `contrats_au` (`routes/src/imprevus.rs`), qui lit les contrats des engagements
plutôt que d'en fabriquer un.

Une rubrique interdite écrite par mégarde, c'est une anomalie bloquante
**CST-04** côté plate-forme, et le fichier ne déclare rien. Tout signalement
produit se confronte, avant dépôt, au tableau des usages de la norme
(`logiciel/donnees/usages-dsn-base.json`, natures 01, 04 et 05 ;
`declarations::usages::verifier_fichier`, appelé par `declarations/src/signalement.rs`).

### Le bloc 60, et ses trois visages

Le même bloc « Arrêt de travail » s'écrit à quatre endroits, avec quatre jeux
de rubriques — et c'est `dsn::bloc_60` qui les tient tous, pour qu'il n'y ait
pas deux vérités sur ce qui part. Il décide de ce qu'il écrit par le tableau
des usages, pour la nature du fichier et jamais une autre (`dsn::usage_admet` ;
`atelier/reference/norme-dsn/texte/tableaux-des-usages.txt`, bloc S21.G00.60).

| rubrique | mensuelle (01) | arrêt (04) | reprise (05) | fin de contrat (07) |
|---|---|---|---|---|
| `60.001` motif de l'arrêt | O | O | O | O |
| `60.002` dernier jour travaillé | O | O | O | O |
| `60.003` fin prévisionnelle | O | O | O | O |
| `60.004` subrogation | C | **O** | **I** | **I** |
| `60.005/.006` dates de subrogation | C | C | I | I |
| `60.007/.008` IBAN / BIC | C | C | I | I |
| `60.010` date de la reprise | C | C | **O** | C |
| `60.011` motif de la reprise | C | C | **O** | C |
| `60.012` date de l'accident | **I** | C | C | **I** |

Trois conséquences qui ne se devinent pas :

- la **subrogation est obligatoire** dans un signalement d'arrêt. Elle ne se
  déduit de rien : répondre *oui* engage la compagnie à percevoir les
  indemnités journalières et à maintenir le salaire. Le moteur refuse un arrêt
  saisi sans réponse ;
- la **date de l'accident** est interdite en DSN mensuelle. Elle ne part que
  dans le signalement, et seulement pour les motifs 04, 05 et 06 (CCH-11) ;
- la **date de reprise** ne se renseigne que si la reprise est **anticipée**
  par rapport à la fin prévisionnelle. Connue mais non anticipée, *« elle ne
  doit pas être valorisée »*.

### Le report dans la DSN mensuelle

Cahier technique §2.5.2 : *« il est nécessaire de reporter les informations
d'un signalement dans la DSN mensuelle consécutive »* — la mensuelle est la
« photo » de fin de mois, et c'est elle qui constitue l'historique de vie
professionnelle sur lequel s'exploitent les signalements suivants. Et bloc
60 : *« en cas de suspension supra-mensuelle, la suspension doit être déclarée
dans TOUTES les DSN mensuelles dont le mois principal déclaré présente une
période commune »*.

`dsn::fabriquer` le fait : le bloc 60 s'écrit sous le bloc 40 du
contrat suspendu, entre le contrat et la fin de contrat (l'ordre de
l'arborescence : 41, 60, 62, 65, 70, 71). La fabrication de la DSN du mois (`routes/src/gestes/depart.rs`,
`fabriquer_dsn`) lit les arrêts qui croisent le mois et les annonce dans les avertissements — y compris quand
l'arrêt n'a **jamais été signalé**, parce que la mensuelle ne remplace pas le
signalement : elle le répète.

Si le contrat suspendu n'est déclaré dans aucune paie du mois, la DSN
**refuse** plutôt que de laisser tomber l'arrêt en silence : le bloc 60 est
fils du bloc 40, il n'aurait rien où s'accrocher.

### Le magasin, et la trace des envois

`imprevus/AAAA-MM.json` sous les données (`engagement/src/imprevus.rs`) :
le magasin des **imprévus** d'un salarié, arrêts de travail (`"genre": "arret"`, au mois du
dernier jour travaillé) et suspensions du bloc 65 (`"genre": "suspension"`, au mois de leur
premier jour). Un imprévu se saisit une fois ; le moteur en tire la ligne de paie d'un
permanent (`imprevus::lignes_du_mois`, le seul endroit qui la tire), le bloc 60 ou 65 de chaque
DSN dont le mois le croise, et nomme les cachets d'un intermittent datés pendant l'imprévu.
Chaque arrêt garde ses `envois` : les
signalements déposés pour de vrai (nature, type, numéro d'ordre, identifiant
rendu par le point de dépôt) et les DSN mensuelles qui l'ont reporté. C'est
cette liste qui donne son rang au prochain annule-et-remplace — le cahier
technique (§1.4.3.4) exige une séquence croissante par événement — et un
dépôt de **test** n'y écrit rien : il n'a rien déclaré.

Le dépôt passe par la même route `deposer` qu'une mensuelle. Deux adaptations
seulement : un signalement n'a pas de mois principal déclaré (la rubrique y
est interdite), donc c'est le **jour de l'événement** qui s'affiche et se
recopie ; et le garde-fou « une DSN réelle est déjà partie pour ce mois » ne
s'applique pas — plusieurs signalements peuvent partir le même mois, un par
arrêt.

## La DPAE (ex-DUE)

Enregistrements de 990 caractères, **saut de ligne compris** : 989 caractères
puis `LF`, comme le dit le Format 120 (« 990 en incluant le saut de ligne »).
Un enregistrement par contrat, encodage latin-1. Zones dans `declarations/src/dpae.rs` :

| Position | Contenu |
|---|---|
| 121-133 | horodatage de l'envoi, `JJMMAAAAHHMM` — **sans secondes** : le dessin officiel (Format 120) place `C_URSSAF` juste après |
| 133-136 | `C_URSSAF`, code de l'Urssaf réceptrice (117 Île-de-France), lu dans `entreprise.json` → `code_urssaf` |
| 283-315 | nom (32 c.) |
| 315-347 | prénom (32 c.) |
| 347-360 | NIR (13 c., sans la clé) — **facultatif** : à blanc, la DPAE vaut demande d'immatriculation (formalité `IMMA`, transmise à la CPAM). C'est par elle que le NIR arrive, et la DSN déclare l'individu sous son NTT en attendant (`declarations/src/ntt.rs`) |
| 360-368 | date de naissance `JJMMAAAA` |
| 368-412 | lieu de naissance (44 c.) |
| 412-420 | date d'embauche `JJMMAAAA` |
| 420-424 | heure d'embauche `HHMM` |
| 730-731 | sexe `M` / `F` — lu sur le NIR quand il y en a un, sur la case `sexe` de la fiche sinon (`ntt::sexe_de` ; le sexe d'un NIR ne se lit que par `droit::fiche::Sexe::du_nir`, que `Nir::sexe` appelle) |
| 827-829 | département de naissance |
| 864-865 | `C_TYPE_CONTRAT` : `1` CDD, `2` CDI, `3` CTT — **la DPAE n'en connaît que trois**, quand la DSN en a une vingtaine. La valeur vient de la nature du contrat (`logiciel/donnees/contrats-base.json`, section `dpae`) |
| 865-873 | `D_FIN_CDD`, fin prévue du CDD `JJMMAAAA` — **à blanc pour un CDI**, qui n'a pas de terme |

Le gabarit (celui de la compagnie s'il en a un, sinon l'enregistrement neutre livré,
`logiciel/donnees/modeles/due_tel_gabarit.txt`) ne donne que l'en-tête constante : marqueur `DUE`, `912` (N_LG_MESS,
la longueur du message hors entête — pas un code Urssaf), `120` (C_VERSION). Les zones de l'employeur se lisent dans
la fiche Employeur (`dpae::employeur` : SIRET, raison sociale, adresse, téléphone, code NAF, et le code du service de
santé au travail, `medecine_travail`, qui ne se devine pas : sans lui, la DPAE refuse, sauf quand le gabarit est celui
de la compagnie, au même SIRET, et le porte).

`C_TYPE_CONTRAT` (position 864) suit le dessin officiel (catégorie V « CONTRAT »), qui donne les trois valeurs : un
CDI part à durée indéterminée, sans terme.

**Ce que l'Urssaf répond** (onglet « Codes retour » du Format 120, tables dans
`declarations/src/dpae.rs`) : le bilan de conformité (nature 11, XML) porte un `<code>`
par anomalie, et le certificat de conformité (nature 41) est **notre
enregistrement renvoyé** avec ses zones de retour remplies — `C_RET_AR_LOT`
(76-77, le traitement du message), `R_DOSSIER` (425-429, la référence sous
laquelle la DPAE est enregistrée), `C_RETOUR_AR` (430-431, le code par DPAE)
et les formalités déclenchées (`I_CERTIF`, `I_IMMA`, `I_MT`, `I_PMF5`,
971-976). `envois/src/etats.rs` lit le certificat (`dpae::lire_certificat`) et pose sur
chaque embauche sa référence de dossier.

Deux lectures à connaître, observées sur les certificats reçus :

- **`99` « autre erreur, données facultatives » est l'état nominal**, toujours
  avec un `R_DOSSIER` et `CERTIF` + `MT` levées. Le tableau de 2013 est plus
  sévère que le service ; une DPAE en `99` avec un dossier est enregistrée.
- **`98` « DPAE déjà existante »** : l'Urssaf n'a rien créé (formalités à `N`)
  parce qu'une DPAE identique existait — vu sur le second test des mêmes
  embauches. L'embauche est déclarée, par la première.

Le moteur écrit le `.txt` **et** le `.txt.zip` du même nom ; net-entreprises accepte les deux.
`DPAE_<mois>_recapitulatif.txt` (`dpae::recapitulatif`, écrit par `routes/depots.rs`) donne la même chose en clair
pour la saisie en ligne.

## Le dépôt, et le journal

Ces déclarations engagent l'employeur. Le moteur les dépose **par l'API**
(`envois/src/depot.rs` le prépare, `envois/src/transport.rs` l'envoie : net-entreprises
pour la DSN, l'Urssaf pour la DPAE), jamais
par un portail : un contrat écrit, des retours lus par programme, et une
erreur qui se voit (un code Urssaf faux, qu'un portail laisserait passer, fait refuser le dépôt).

Trois garde-fous, tous dans le moteur (`compagnie/src/preuve.rs`, `routes/src/gestes/depot_acte.rs`, `compagnie/src/demande.rs`) :

- **Une preuve par acte.** Rien ne part en réel sans le mot de passe du
  logiciel tapé au moment de l'acte (`README.md`) ; la séance qui ouvre le
  coffre n'en est jamais une. Sans mot de passe posé, rien ne part du tout.
  Une version exigée et pas encore installée bloque tout dépôt réel
  (`compagnie::preuve::exigee_en_attente`).
- **Pas deux fois.** Une DSN réelle déjà partie pour le mois ne repart pas
  (`DsnDejaDeposee`), une embauche déjà déclarée n'est plus à déclarer.
  Une déclaration **refusée** repart sans forcer —
  c'est la seule raison de la refaire.
- **Un dépôt n'est pas fini quand il est parti.** `envois/src/journal.rs` écrit une ligne
  par acte sortant à la fin de `journal/depots.jsonl`, sans réécrire ce qui y est (un enregistrement par ligne ; dépôt, courriel, demande de
  signature ou contrat imprimé pour la main propre, documents), avec le `flux` rendu par le point de dépôt et, pour chaque engagement qu'il
  couvre, le numéro de la version sur laquelle il est parti (`journal::departs`, que le moteur passe à l'engagement) ;
  les retours relevés
  à l'ouverture s'y rattachent. `verdict_du_retour` (`envois/src/etats.rs`) lit les bilans (natures
  10/11) : une DPAE est **passée quand son bilan est OK**, le certificat 41
  confirme, il ne décide pas. `resume` dit « REFUSÉ : motif », « bilan OK »,
  « en TEST ».

Déposer la DSN en test avant le dépôt réel, et garder l'ancien logiciel installé le temps
de faire tourner un ou deux mois en parallèle et de comparer.

### Une installation, des compagnies

Une installation (le dossier qui porte `logiciel/`, `prive/`, `compagnies/*`, `fictives/*`) porte une ou plusieurs
compagnies ; chacune garde son coffre (`config/coffre.bin`) et sa clé maîtresse, scellée par son mot de passe du logiciel
et par lui seul. Il n'y a pas d'administrateur central (Léandre, 12/12/2026 : « si tous les chemins sont hyper rapides
avec un agent, ça prend 2 secondes de faire toutes les déclarations juste en rentrant dans la compagnie ») : qui gère
plusieurs compagnies entre dans chacune et y fait ses gestes, par les mêmes routes.

- **Une fenêtre par installation** (`compagnie/instance.rs`) : deux installations s'ouvrent côte à côte sur un poste (la
  clé USB arrive sur un poste qui a déjà son logiciel) ; la même, relancée, ramène sa fenêtre devant. Chacune tient un
  **créneau** de la plage 7330-7429 : un verrou (une prise d'écoute, rendue par le système à la mort du processus) et, au
  port suivant, sa page. Le créneau est **retenu** dans `.fenetre.json` à la racine de l'installation (il voyage avec
  elle) ; à défaut, tiré d'une empreinte de son chemin. Pourquoi un port stable : le navigateur retient un mot de passe
  par origine (`hôte:port`). Un créneau tenu par une autre installation (son verrou répond par son dossier, un autre),
  par une copie de celle-ci (même `.fenetre.json`, autre dossier) ou par un autre programme se saute, et le suivant est
  retenu ; aucun créneau libre : la fenêtre s'ouvre quand même, sans verrou. Ce qui est propre à une fenêtre sur le poste
  (le profil de WebView2/WebKit ou du Chromium, le jeton de sa page, son journal d'avant toute compagnie) va dans
  `<profil>/fenetres/<port>/` — en portable, dans `.fenetre/` de l'installation ; le cookie du jeton porte le port
  (`jeton-<port>`). Ce qui reste commun aux installations d'un poste, toujours sur la machine : son identité
  (`poste.txt`, celle que l'ancienne clé du poste lui donnait quand il l'avait) et la clé des séances (`cle-seance.bin`,
  posée une fois, `O_EXCL`), qui ne scelle que les séances gardées, **une par coffre**
  (`ouverture-gardee-<empreinte>.bin`). Le coffre, lui, ne s'ouvre que par le mot de passe du logiciel : la fenêtre le
  tient ouvert pour la compagnie ouverte (`Coffre::tenir_ouvert`), en mémoire ; un coffre d'avant se rouvre par
  l'ancienne clé du poste (`cle-poste.bin`, lue, jamais posée) et se recrit sans elle à sa première ouverture. La mise à jour est déjà
  par installation (`maj/`) ; son relais attend la fin de **sa** fenêtre (le processus sous Windows, le créneau de son
  installation ailleurs), et `moteur maj --appliquer` ne refuse que si **cette** installation est ouverte.
- **Le logiciel se déplace entier, logiciel fermé, et rien ne se déplace d'office** (`compagnie/src/deplacement.rs`,
  `routes/src/accueil/deplacement.rs`). L'installeur propose les Documents (`Documents\PuppetPaie`) ou un autre dossier.
  L'accueil dit d'emblée où est le logiciel (la route `logiciel-ou`, l'écran rendu de sa place) avec le geste qui le
  déplace (`logiciel-deplacer`, sa charge : le dossier) ; une **ancienne installation** — celle qui est le dossier de
  l'utilisateur lui-même (`installation::dossier_de_l_utilisateur`, `AppData\Local\PuppetPaie`), cachée — y voit en
  plus pourquoi la ranger, et « Ranger dans Documents ». Un dossier que OneDrive synchronise (sous un dossier que
  Windows nomme dans `OneDrive`, `OneDriveConsumer` ou `OneDriveCommercial`) se dit dans la boîte du geste, avant de
  partir, et la route le refuse tant que la charge ne dit pas qu'on le sait (`onedrive`). **Déplacer se prouve comme un
  acte réel** : le mot de passe du logiciel, tapé par une personne au moment du geste, celui de la première compagnie
  réelle des tuiles qui en a un (il n'y a pas de mot de passe de l'installation ; aucune n'en a : le geste n'est pas
  offert). **Le logiciel ne se déplace que sur le disque où il est** (Léandre, 25/11/2026 : « Même disque ok sauf si on
  fait une installation portable ») : un dossier sur un autre disque se refuse, sans rien toucher, et le refus dit la
  façon. Pour une clé USB, l'accueil offre à côté **« Rendre portable »** (`logiciel-rendre-portable`, prouvé du même
  mot de passe ; pas offert à une installation déjà portable) : la clé du poste se copie dans le dossier du logiciel (le
  poste garde la sienne) et le marqueur `PORTABLE.json` se pose (`coffre::rendre_portable`, `coffre::marquer_portable`) ; la personne copie ensuite elle-même le dossier sur la clé, et n'efface
  l'ancien qu'une fois la copie réussie. La route de déplacement vérifie tout ce qui se vérifie (un dossier neuf ou
  vide, dit en entier, hors de l'installation, sur le même disque, où l'on écrit ; aucun autre déplacement en cours sur
  le poste, son journal lisible ou non) et pose `maj/deplacer.json` ; la fenêtre qui l'a
  servie la fait partir une fois ses envois en vol finis, et se ferme (posée en ligne de commande, elle part au
  lancement suivant de la fenêtre ; d'ici là, `logiciel-ou` la dit et offre de l'annuler : le même geste, vers le
  dossier où il est). Partir, c'est effacer la demande, écrire le **déplacement en cours** (`DeplacementEnCours`, dans
  le dossier de l'utilisateur : d'où, où, l'étape écrite sur le disque avant d'être faite), poser une **marque** dans l'ancien
  dossier et le neuf (`.deplacement-en-cours`) et lancer le **relais**, du dossier temporaire du poste (Windows ne
  déplace pas un dossier qui porte un programme en marche ni le dossier courant d'un processus). Le relais tient un
  verrou du système de bout en bout ; tant que le déplacement en cours concerne une installation (il la nomme, ou il ne
  se lit pas et elle porte la marque : `Ici`), rien ne s'y ouvre (la fenêtre le dit dans une boîte, avant même son
  propre verrou ; la ligne de commande refuse, sauf `logiciel-ou`, qui dit où il en est) ; toute autre installation du
  poste s'ouvre ; un relais mort en route est repris au lancement suivant, qui **regarde les deux dossiers** nom par
  nom (le journal peut retarder sur le disque) et finit ce qui était fini, défait ce qui était commencé, ou s'arrête
  « coupé » sans rien toucher quand ce qui est où ne se lit pas sûrement (un dossier illisible n'est jamais pris pour
  vide). Le relais
  **renomme** chaque entrée de l'installation dans le nouveau dossier, `logiciel/` la dernière (elle revient la
  première), pour que le raccourci trouve le programme après une coupure (instantané, sans place en double) ; il réécrit ce que l'installeur a posé (la clé de désinstallation sous `HKCU`, le
  raccourci du menu Démarrer), puis rouvre la fenêtre. Au moindre échec tout revient et la fenêtre se rouvre à l'ancien
  endroit ; ce qui ne revient pas se dit tel quel, ce qui est où, et la fenêtre ne se rouvre pas. L'issue (`Dernier`)
  se retient dans le dossier de l'utilisateur, et l'accueil la redit. Le créneau retenu (`.fenetre.json`) voyage avec
  l'installation : le port de la page, donc ce que le navigateur retient, ne change pas.
- **Une marche après l'autre** (`socle::marche`, `routes::marche`) : toute route est une marche, prise à la porte
  (`servir_la_route`, et `garde_dans_la_fenetre` pour ce que la fenêtre fait elle-même). Aller à un organisme ne fait que lire et se fait hors de toute marche, par l'escalier de sa route
  (`guichet::Escalier`) : la lettre d'un dépôt se porte, la boîte se relève (`releve_retours::ALaBoite::aller`, qui
  n'écrit rien), puis la marche suivante range ce qui est revenu, en jugeant sur ce qu'elle lit elle-même
  (`releve_retours::ranger`). Les autres sorties (la boîte courriel, le Drive, Google, le serveur de l'éditeur, la mise
  à jour) se font hors d'elle (`marche::dehors`, que le transport prend, `transport::envoyer`). **Revenir aux compagnies
  n'attend pas la sauvegarde** (#1003) : la veille quittée ne commence plus rien, sa relève en cours se finit, et sa
  sauvegarde, partie sous son drapeau (`socle::laisser`), s'arrête avant son appel suivant au Drive, sans écrire d'index ;
  le passage suivant reprend ce qui reste.
- **Ce que la page lit est écrit** (#874) : chaque geste qui écrit refait, dans sa marche, ce qui dépend de lui (`routes::apres_l_ecriture`) ; `mois` et `demarrage` sont des routes comme les autres, qui lisent sans rien calculer, servies par le même chemin à la fenêtre et en ligne de commande. Une mise à jour ne réécrit rien d'elle-même : une paie validée reste telle qu'elle est écrite. La veille (réseau, coffre, relève, sauvegarde) ne démarre qu'à l'ouverture d'une compagnie.
- **Les envois longs partent en fond** (#683 ; `routes::envois_en_fond`). Une route qui engage (sa fiche :
  `Acte::Engage` : la signature, les documents, le dépôt, la demande de fiche, le dossier, la régularisation CASC-SVP)
  se fait, dans la fenêtre, sur un fil à elle (`EnvoisEnFond::servir`) ; c'est la même route, la même fonction, de bout
  en bout. La page attend ce que ce fil lui dit d'abord : un refus, ou la réponse entière, comme avant ; mais dès que la
  route arrive au point où tout est vérifié, le mot de passe compris, et où seul le transport reste (`partir`, juste
  avant le premier courriel ou le dépôt réel ; un essai se suit dans sa boîte et n'y va pas), la page reçoit « en cours
  d'envoi » (`en_fond`, le numéro de l'envoi) et la route continue. Son issue se dit dans le bandeau
  (`DitDuBandeau::envois` : en cours, partie avec la phrase de la route, ou échouée avec le geste qui rouvre la boîte d'où
  elle est partie ; un dépôt réel parti se suit ensuite par `suivre-depot`) ; un refus en fond se note en incident comme
  celui d'une route attendue. En ligne de commande, dans la veille, dans l'horloge d'une fictive, pour une compagnie aux
  envois simulés et dans le navigateur, `partir` ne fait rien : la route va au bout avant de rendre. **Un envoi à la fois
  par compagnie**, dans l'ordre des clics : le second attend que le premier soit au bout avant même de se vérifier, et lit
  le journal qu'il a écrit. **Tant qu'un envoi est en cours, sa place le dit à la place du geste de ce qu'il emporte,
  et de cela seul** (`PlaceDeLEnvoi`, `CeQuiPartDeLEtape` : ce que la route a vérifié, nommé au départ ; une seule
  surcouche à la lecture, `etapes::LesDeuxEtats` et `EnvoisDuMois` : dans `etat-du-mois`, chaque case de son étape,
  dont le geste couvre l'étape entière, et la prochaine étape quand c'est elle ; dans `etat-par-engagement`, les carrés
  (et leur détail) et les choix de DPAE des engagements qu'il emporte, les autres gardant leur geste, qui ne vise
  qu'eux ; un geste qui n'envoie rien, le dossier d'un contrat signé ailleurs, reste ; la demande de fiche se dit sur
  la fiche d'où elle part, celle d'un salarié neuf, à la place de son geste) : un second clic ne le refait pas partir.
  Un envoi qui part efface l'échec de la même route dont il reprend tout ce qui partait ; un échec dont une part
  n'est pas reprise reste dit, avec son geste. Un envoi qui attend son tour derrière un autre se refuse si la fermeture ou le lâcher sont venus entre-temps. **Fermer ou redémarrer pour la mise à jour
  attend les envois en vol** (`envois_en_fond::fermer_apres_les_envois`, dans `Fenetre::fermer_le_logiciel`, avant de
  quitter la compagnie : son bandeau dit l'attente), et refuse dès lors tout envoi neuf, comme lâcher une compagnie
  qui s'en va (`envois_en_fond::lacher`) : la version neuve ne s'installe qu'après eux, et ne se prend en compte qu'au
  lancement suivant. **Sous le mois, le cadre « où en
  est » le dit en entier** (`etat-du-mois` : `ou_en_est`, `OuEnEstLeMois`, et `envois`, ceux du mois partis en fond) :
  le dernier fait du mois, lu au journal comme l'Historique le dit (son acte, ce qui en est revenu, les retours d'un
  dépôt à mesure qu'ils arrivent), et la prochaine étape telle que la colonne des étapes la montre ; le bandeau garde sa
  phrase courte.


## L'horloge des compagnies fictives

Une compagnie fictive (livrée, ou ajoutée par le « + » puis rendue simulée au banc) vit en temps réel : à chaque
ouverture, et à chaque passage de la veille, son horloge (`routes/src/horloge.rs`, `rattraper`) joue ce qu'une compagnie
bien tenue aurait fait **avant aujourd'hui**, à sa date, et seulement ce qui n'est pas fait. Hors d'une compagnie fictive
elle ne touche à rien (`HorlogeFictive::verifier`, une fois, en tête) ; ses dépôts passent par `depot_acte` contre le
simulateur, ses courriels par une boîte muette. **Tout étant joué, l'horloge est un seul geste, en une marche** : celle
de la route `horloge-rattraper`, ou celle de l'ouverture qui la joue. Elle y lit sa mémoire, joue chaque pas à son
instant et écrit ce qui est fait ; un dépôt joué s'y fait entier, de la lettre aux retours et à leurs suites, sans
guichet (`guichet::au_guichet` : la porte du simulateur ne met rien au guichet). Rien ne s'intercale entre ce qu'elle
lit et ce qu'elle dépose. `courriels-simules/` montre au visiteur ce que
SES gestes envoient : une fictive livrée (`scenario::livrer`) n'a pas ceux de son scénario, sauf ceux d'une demande
encore attendue (signature, fiche), où la boîte qui répond retrouve le bouton ou le lien (`scenario::courriels_gardes`).

**Ce qu'elle joue, et à quel instant** (heure de Paris) :

| instant | pas |
|---|---|
| le jour de l'embauche, 5 h | les engagements qui commencent ce jour-là se valident |
| 6 h | les contrats partent à la signature : ceux qui ne sont jamais partis, et ceux que l'engagement a rendus faux avant leur retour signé (dans leur version présente) |
| 7 h | la DPAE (test puis réel), et le signalement d'amorçage qui part avec elle |
| 8 h | les contrats reviennent signés (imprimés, pour un salarié sans courriel) |
| l'instant de la dernière validation d'un engagement | l'avenant d'un contrat revenu signé que l'engagement a rendu faux part, puis revient signé |
| la date butoir que rend `obligations`, 9 h 30 | les signalements dus : arrêt (04), reprise anticipée (05), fin de contrat (07) |
| le 1er du mois suivant, 9 h | ce qui reste en saisie du mois se valide |
| l'échéance de la DSN (`echeance_dsn`), 10 h, puis 11 h | la DSN du mois se fabrique et part (test puis réel) ; puis les documents aux salariés, rectificatifs compris (ce que l'étape Documents dit à envoyer) |
| le 31 janvier, 10 h, puis 11 h | l'exercice d'avant se clôt, puis s'exporte pour la comptabilité |

Les pas se rassemblent avec leur instant, se trient, et se jouent du plus ancien au plus récent : une embauche du 3 avril
passe avant la DSN de mars du 15. Chaque pas regarde, à son instant, ce que le moteur en dit (le journal, l'aperçu des
signatures, les embauches à déclarer, les obligations, le bilan du mois) et ne fait rien si c'est fait. Les mois d'un
contrat sans terme se jouent comme les autres : `engagement::stock::Stock::mois_saisis` les mène jusqu'au mois du jour du contexte.

**Ce qui est « fait »** : un mois dont l'échéance est passée, dont toutes les étapes sont vertes
(`Moteur::etapes_restantes`, ce que l'écran montre) et dont aucun signalement n'est dû. La mémoire de l'horloge
(`config/horloge.json`) le garde avec l'empreinte de sa saisie et de ses imprévus : il ne se relit plus tant qu'elles ne
changent pas et que sa DSN n'est pas refusée. Une année est faite quand l'année d'avant est close et exportée. Une
échéance annuelle n'est faite que par son fait (l'exercice clos, ou la compagnie qui la coche) : l'horloge n'en coche aucune.

**Ce qu'elle ne fait jamais** : saisir, ni corriger une saisie (un signalement que la saisie ne permet pas d'écrire, un
engagement que le moteur refuse de valider, restent à faire, et le pas le dit) ; redéposer les octets qu'un organisme a
refusés. Une DSN refusée laisse son mois à faire : à chaque ouverture l'horloge la refait, datée de son échéance, et ne la
redépose pas tant qu'elle est identique ; quand une personne a corrigé ce qui la faisait refuser, le fichier change, part à
l'instant où l'horloge le trouve, et les documents suivent. Ce qui vient après aujourd'hui reste au visiteur.

**Une fictive fraîchement installée** (sa configuration et ses engagements validés, ni journal, ni `sorties/`, ni
`retours/`) : sa première ouverture fabrique et joue tout le passé dû, dans l'ordre du calendrier ; la seconde ne fait rien.

## La version, et la mise à jour dans l'ombre

`VERSION` (une date, `AAAA.MM.JJ`, comparée en entiers). Ce qu'une installation reçoit, vérifie et applique est dans
`compagnie/src/maj.rs` ; ce que le flux « Publier » publie (les archives, la signature par la clé de GitHub) dans
`moteur/src/publication/`. **Une mise à jour par installation** : tout se passe dans `<installation>/maj/`, à
côté de `logiciel/`. Un dépôt est une adresse qui sert
`derniere.json` et les archives de `logiciel/`.

**Une version s'installe dès qu'elle est prête** : au lancement suivant, ou au clic « Redémarrer pour mettre à jour ».
Rien ne la retient, ni une DSN à déposer ni un mois en cours. Sa phrase `calcul` (la case de « Publier ») dit à la
compagnie ce qu'elle change d'un calcul de paie : l'indicateur la montre avec la version prête, puis, une fois, au
lancement qui suit son installation (« PuppetPaie X est en place. Elle change un calcul de paie : … » ;
`maj/appliquee.json`, qui passe à `vue: true`) ; une version sans phrase `calcul` ne dit rien de plus que « Logiciel à
jour ». Une version **exigée** bloque tout dépôt réel tant qu'elle n'est pas installée
(`compagnie::preuve::exigee_en_attente`), et l'indicateur le dit, sans survol.

**Quatre archives de mise à jour par version** : une par système
(`windows`, `linux`, `mac` : les fichiers communs et les programmes de ce
système) et une pour tous (`tout-systeme`). Dans `logiciel/`, les programmes de
Windows sont à la racine (`puppetpaie.exe`, `WebView2Loader.dll`), ceux de Linux
et de Mac dans `linux/` et `mac/` (`puppetpaie`, `moteur`), posés par le flux
seulement (`maj::dossier_programmes_de`, `maj::systeme_du_fichier`).
`derniere.json` porte `version`, `notes`, `calcul`, `exigee`, et sous `archives`
une entrée par système publié (`archive`, `sha256`, `signature` ; celle de tous
dit en plus les systèmes qu'elle porte, `systemes`). « Publier » fabrique
toujours les trois ; une installation dont le système n'est pas publié ne
télécharge rien et garde sa version.

**La forme de l'archive de mise à jour est un contrat** avec toutes les
installations posées : le contenu de `logiciel/` à sa racine, rien d'autre. Le
code déjà installé la déballe telle quelle dans `maj/<version>/logiciel/` et y
lit `VERSION` ; une autre forme couperait toutes les installations de leurs
mises à jour, sans retour possible. `derniere.json` peut gagner une clé à sa
racine (les installations posées ne lisent que `version` et `archives`),
jamais en perdre ni rien gagner sous `archives` qui ne soit un système.

**Deux autres sortes d'archives, à côté.** L'**archive des fictives**
(`puppetpaie-<version>-fictives.zip`, `publication::publier::archiver_fictives`), signée, que
`derniere.json` nomme sous `fictives` avec l'**empreinte** de leur contenu
(SHA-256 des fichiers livrés et de leurs noms, ni compression ni dates). Les
**archives d'installation** (`puppetpaie-<version>-<système>-installation.zip`,
Linux, Mac et tous ; `publication::publier::archiver_installation`) : `logiciel/`,
ce qu'on décompresse pour installer, sans aucune fictive ; ni signées ni nommées,
comme l'installeur Windows, qui n'en pose pas non plus.

**Les fictives se téléchargent au clic.** Le logiciel porte le catalogue des
fictives de sa version (`logiciel/donnees/fictives-livrees.json`,
`installation::CatalogueDesFictives`, que `moteur maj --marquer-fictives` écrit ;
une installation publiée qui ne l'a pas est abîmée, et le dit ; le dépôt de
travail, qui porte `.git` à côté de `logiciel/`, n'en a pas besoin : ses fictives
se refont) : l'accueil en fait les tuiles, `a_telecharger` pour celles qui ne sont
pas là. Ni la mise à jour ni l'installeur ne téléchargent de fictive. Le clic
appelle `fictives-telecharger` (`maj::fictive_au_clic`, `DemandeDeFictive::Venue`) :
un fil prend l'archive des fictives de la version installée (`derniere.json` doit
nommer cette version, sinon « mettez d'abord PuppetPaie à jour »), la vérifie
(condensat, signature, puis l'empreinte de ce qu'elle porte), la déballe dans
`maj/fictives-recues/` et pose les fictives qui manquent, sans jamais toucher à
une fictive déjà là. **« Là » se lit d'une seule fonction** (#1004,
`installation::fictive_posee`) : la tuile, le clic et la pose la lisent ; un dossier
sans fiche Employeur ni reprise en cours (`installation::reste_sans_compagnie`, ce que
laisse le désinstalleur d'une version qui posait les fictives) n'est pas une compagnie,
la tuile se montre et la fictive reçue prend sa place ; le reste se met de côté dans
`maj/fictives-avant/` (`maj::mettre_de_cote`), comme ce qu'une livraison remplace. La route rend l'avancement (`AvancementDesFictives`), que la
page relit jusqu'à `fini` ; `moteur route` attend la fin (`Options::au_terminal`).
« Remettre à zéro » (`DemandeDeFictive::RemiseAZero`) retélécharge de même et
remplace la fictive, en gardant ce qui appartient au poste (`PROPRES_AU_POSTE`) ;
hors ligne, rien n'est effacé. Le dépôt de travail ne reçoit rien. Les photos
d'origine qu'une version d'avant prenait (`fictives/.origine/`) s'effacent au
lancement (`installation::effacer_les_anciennes_photos`). Une
installation retient ce qu'elle a posé dans `fictives/.livraison.json`
(`empreinte`, et `posees` : le nom et l'empreinte de chaque fictive) ; chaque
fictive posée porte sa marque, `.livree.json` (son empreinte). Dans la démo du
navigateur, la page télécharge l'archive de la seule fictive (`<dossier>.tar.gz`,
import `puppetpaie.telecharger`, `atelier/site/demo/LISEZ-MOI.md`).

Une livraison qu'une version d'avant a rangée dans `maj/fictives-pretes/` se pose
encore au lancement, avant toute fenêtre (`maj::poser_les_fictives_pretes`) : elle
remplace ce que la livraison avait posé (un dossier dont le nom est dans `posees`
et dont la marque dit l'empreinte retenue ; sans livraison retenue, un dossier au
nom d'une fictive livrée dont `COPIE-DE-DEVELOPPEMENT.json` dit « compagnie
fictive <ce nom> »), joué ou non ; retire ce qu'elle avait posé et ne porte plus ;
pose ce qui est nouveau. Un dossier qu'elle n'a pas posé n'est jamais touché : si
une fictive livrée en porte le nom, elle n'est pas posée, et `maj/journal.log` le
dit.

- `verifier` — au lancement, en fond : lit `derniere.json`, prend une version
  plus récente, télécharge l'archive de son système (`maj::SYSTEME`), ou celle
  de tous (si elle le porte) quand la sienne n'est pas nommée ou ne se
  télécharge pas, vérifie son
  condensat et sa **signature** de l'éditeur (Ed25519 ; une archive qui ne
  passe pas est refusée, sans repli), la déballe dans `maj/<version>/` (les
  programmes Unix redeviennent exécutables), la **contrôle** (son programme,
  `puppetpaie route`, lit la configuration de chaque compagnie de
  l'installation) et pose `maj/prete.json`.
- `appliquer` — au démarrage suivant, par un relais lancé avant toute
  fenêtre (`maj::au_lancement`, `maj::relais` : sous Windows, un programme ne
  se remplace pas pendant qu'il tourne) : `logiciel/` → `logiciel/.avant/`, la
  version prête prend sa place ; si ça casse en route, tout revient.
- `revenir` — `.avant/` reprend la place (`moteur maj --revenir`).
- `publier` — par le flux « Publier » du dépôt public
  (`.github/workflows/publier.yml`), qui compile les systèmes choisis (le Mac
  sur `macos-latest`), attend l'approbation de Léandre, signe
  (`publication::publier::publier_depuis_l_environnement`) et pose leurs archives, celle de
  tous et celle des fictives, les archives d'installation, `derniere.json` et
  l'installeur dans une Release ; jamais republier un numéro.


## L'exercice : rappels, clôture, export compta

`routes/src/gestes/exercice_ecrit.rs` (la clôture,
l'export compta) et `routes/src/rappels.rs` (les rappels). Trois choses qui regardent plus loin
que le mois affiché.

**Les rappels** (`rappels(ctx, aujourdhui)`) rendent une liste de `Rappel`,
dans l'ordre où ça se fait. Les mois dont la DSN manque d'abord : depuis le
mois qui suit la dernière DSN réelle passée au journal (ou en attente de son
bilan) jusqu'au mois d'avant aujourd'hui ; sans aucune DSN au journal, le
seul mois d'avant. Chaque rappel porte l'état du mois — `a_saisir` (pas de
fichier de paie : la DSN « néant » passe par l'écriture d'un mois vide),
`a_produire` (saisi, jamais écrit), `a_deposer` (le fichier DSN, choisi par
`fichiers_deposables`), `a_corriger` (bilan KO) — et `en_retard` passé
l'échéance de dépôt (`declarations/src/echeance_dsn.rs` : le 5 ou le 15 du mois suivant,
reporté au jour ouvré, à midi ; le rappel la rend dans `echeance_depot`). Puis, quand l'année d'avant n'est pas close et a des mois :
la clôture (seulement si la DSN de décembre est au journal — sinon c'est son
rappel qui parle), l'export compta (absent, ou plus vieux que la dernière
saisie de l'année). Ce qui fait taire un rappel, c'est le fait ; jamais un
clic. « À faire » ne se dit que de ce qui est dû : la DSN d'un mois qui n'est
pas fini, une échéance de l'année avant son premier mois, une DPAE plus de huit
jours avant l'embauche (R1221-4), une clôture avant la DSN de décembre sont
« à venir » (`EtatEcheance::AVenir`, pastille grise).

**La clôture** (`cloturer`) refuse une année déjà close, l'année en cours,
et une année dont un mois avec des paies n'a pas de DSN réelle acceptée
(`forcer` passe outre, et `exercices.json` le garde). Elle écrit l'export
compta si besoin, puis `sorties/exercices/Exercice_<année>.zip` : `engagements/` (le fichier de chaque mois de l'année, et celui du mois où commence un engagement qui court dans l'année),
chaque `sorties/<mois>/` en entier (les contrats signés sont dans `envoi/`),
les retours dont le nom commence par l'année ou par janvier suivant (le
bilan de la DSN de décembre arrive en janvier), `journal/depots.jsonl`, les
fiches de `config/` et le barème de l'année, `compta/`, un `LISEZ-MOI.txt`.
Elle note dans `config/exercices.json` la date, l'archive, son empreinte
SHA-256 et le nombre de fichiers, puis retire `sorties/<mois>/` de chaque mois de l'année : l'année close a ses pièces
dans son archive, et seulement là ; tout ce qui les lit passe par les sorties du mois (`SortiesDuMois`, « Le
glossaire »), et une pièce partie d'une année close ne se refait pas (`depart::piece_partie`) ; une pièce neuve d'une
année close (l'AER de décembre qui arrive en février) entre dans son archive, sans refus ni réouverture. La réouverture remet
ces fichiers en vrac depuis l'archive, à l'octet près, puis retire l'année de `exercices.json`. **Figer** vit dans le moteur
(`routes::mois::refuser_si_clos`), appelé par l'écriture d'une saisie et par
la fabrication de la DSN (`depart::fabriquer_dsn`) : un front qui l'esquiverait n'existe pas. `rouvrir_exercice`
retire la note et garde l'archive (avec une trace `_rouverts`).

**L'export compta** (`export_compta`) lit les paies écrites des engagements validés
(`documents::ecritures_comptables`) — les mêmes lignes, les mêmes arrondis que les bulletins — et
construit une écriture par mois, datée du dernier jour : au débit le brut
par spectacle (l'analytique) et la part patronale de chaque ligne de
bulletin ; au crédit un tiers par organisme (part patronale + part
salariale, la RGDU ventilée selon `Paie.reduction_generale`), le PAS s'il y
en a, et le net par salarié. Débit = crédit par construction (brut + charges
patronales = tiers + net), et l'écriture est refusée si ça ne tombe pas.
Les comptes viennent de `plan-comptable-base.json` (PCG : 641, 645x, 431,
437x, 421, 4421), recouvert clé par clé par `config/plan-comptable.json` ;
une ligne de bulletin sans compte fait refuser — on ne devine pas un compte.
Une ligne prend son compte de charge à sa cotisation (`lignes`) ; celle qu'un
bulletin importé imprime pour plusieurs cotisations, à son regroupement
(`regroupements` : `autres`, `convention`, `apec`). Elle se crédite au compte
de tiers de l'organisme qui l'encaisse (`organismes`, par son identité dans la
DSN), celui que la DSN lui donne (`engagement::encaissements`, depuis les
cotisations du barème et les adhésions de la compagnie) : une part qu'un autre
organisme encaisse (l'Afdas, que la DSN ne paie pas, `organismes-base.json`)
va à son compte, le reste de la ligne au sien ; une
ligne que la DSN ne verse à aucun autre organisme est au bordereau de l'Urssaf.
Une paie dont une ligne ne dit pas son organisme se met de côté, dite.
Le fichier : `Compta_<année>.csv`, `;`, virgule décimale, UTF-8 avec BOM.
Pourquoi les bulletins et pas la DSN : le montant Urssaf de la DSN est un
bordereau recopié, pas un calcul, et les blocs 81 ne couvrent pas tout ce
que l'Urssaf facture — la comptabilité de la paie, c'est le bulletin ; le
prélèvement réel se rapproche ensuite du compte de tiers.

## Les tests, par partie

Chaque partie a ses tests et une cible qu'elle ne dépasse pas : pour en ajouter un, on en retire un. Un test s'écrit
pour une règle tirée d'un texte déposé (il le cite), pour un bug réel qui a échappé, ou pour un parcours ; jamais pour
une forme, ni pour comparer le moteur à ce qu'il faisait. Un test qui monte une compagnie passe par le moteur entier et
vit dans `moteur/tests/` ; un test qui n'appelle qu'une crate sur des valeurs vit dans cette crate.

| partie | où | cible | ce qu'ils prouvent |
|---|---|--:|---|
| socle | `socle/` | 10 | dates, heure de Paris, arrondis ; l'écriture des fichiers et le verrou |
| droit | `droit/` | 80 | une règle = un texte déposé cité ; une grille à graine fixe par barème |
| engagement | `engagement/`, `moteur/tests/calcul/` | 15 | rien ne part sans validation ; ce qui est parti fige ; daté ou corrigé |
| documents | `documents/` | 20 | la forme relue, les chiffres égaux à l'engagement |
| déclarations | `declarations/`, `moteur/tests/dsn/` | 90 | la norme : usages, formats, blocs, ordre, échéances |
| envois | `envois/` | 40 | la lecture des retours réels transcrits, le garde-fou réseau, aucun envoi réel sans mot de passe |
| routes | `routes/`, `moteur/tests/routes/`, `interface_fichiers.rs`, `interface_http.rs`, `moteur/src/interface/` | 20 | une route refuse et rien n'est écrit ; l'ouverture |
| compagnie | `moteur/tests/fichiers/` (coffre, mise à jour, sauvegarde, restauration, essai, installations, Drive, banque des conseils), `tests/routes/compagnie_supprimee.rs`, `demarrage.rs`, `tests/drive_jeton.rs`, `compagnie/` | 40 | le coffre et ses deux mots de passe, la signature des mises à jour et la forme des archives, la sauvegarde et la restauration |
| import | `moteur/tests/fichiers/bulletin_lu.rs`, `caviardage.rs`, `tests/routes/import_neuve.rs`, `import/` | 15 | un passé importé se relit (bulletins, DSN) ; ce qui part chez l'éditeur ne désigne personne |
| atelier | `atelier/tests/atelier/` (`donnees_reelles.rs`, `verifier_avant_commit.rs`, `referentiels.rs` : sa propre cible), `moteur/tests/fichiers/garde_reseau.rs`, `moteur/tests/atelier.rs`, la garde de l'horloge | 15 | les garde-fous de `atelier/AGENTS.md` ; la fidélité des référentiels livrés aux textes déposés ; le binaire livré ne porte rien de l'atelier |
| parcours | `moteur/tests/rejeu.rs` | 4 | un scénario joué de bout en bout à l'horloge, ses sorties comparées à un oracle |

Total visé : environ 350, plafond 400. La commande : `atelier/docs/TESTER-ET-PUBLIER.md`.
