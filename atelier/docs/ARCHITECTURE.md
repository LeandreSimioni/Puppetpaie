# Architecture

Ce fichier fait foi pour l'architecture : il dit comment le logiciel est fait, et pourquoi. Ce qui change l'architecture
le change dans le même commit.

## Le corps et ses portes

**Tout est en Rust**, et le logiciel est un corps solide sous une peau solide, percée de quelques portes seulement : les
routes (la page comme la ligne de commande), les fichiers, les imports. À la porte, on choisit ce qui entre ; partout ailleurs, rien
n'entre. Ce qui passe la porte est lu **une fois** et devient un type Rust ; dedans ne circulent que des types. **Une
route est une porte pour ce qui entre, pas pour ce qui s'ouvre** : sa charge et sa réponse sont des formes dont les champs
portent les types des notions (une grandeur y est sa grandeur, qui s'écrit elle-même) ; une grandeur ne s'ouvre en nombre
nu qu'à l'écriture ou la lecture d'un fichier ou d'une norme (`GLOSSAIRE.md`, la règle du typage).

- **Une donnée lue est une forme, déclarée une fois.** Fichier, barème, charge ou réponse d'une route : une structure
  `serde` (`deny_unknown_fields`), lue par `socle::forme`, écrite par `socle::ecriture`. Le JSON brut ne se touche
  qu'au bord, ces deux modules : tout autre passe par eux (la charge et la réponse d'une route y sont un
  `socle::forme::Objet`, qui ne se lit qu'en une forme ; le fichier d'un autre programme que le moteur nettoie, les réglages de l'appli Claude, est un `Objet` dont il ne retire que son entrée, `Objet::retirer_dans`, et garde le reste sans le lire ; le JSON ASCII s'écrit dans `socle::json_ascii`). Aucune lecture par clé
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
- **La porte des tiers : les réponses de Google, de Microsoft et du fournisseur de l'assistant.** On ne lit que des clés connues ; seule une
  réponse de Google, de Microsoft (les jetons d'une boîte courriel), ou du fournisseur de l'assistant (`envois::assistant`), peut porter en plus des clés qu'on ignore à la porte. Sa forme se déclare elle-même réponse d'un tiers
  (`impl socle::forme::ReponseDUnTiers`, à côté de sa structure, sans `deny_unknown_fields`) et ne se lit que par
  `socle::forme::lire_reponse_tiers` : stricte sur les clés qu'elle déclare (une clé exigée qui manque, ou d'un autre
  type, refuse la réponse) ; une clé qu'ils ajoutent et qu'on ne lit pas n'est ni lue, ni gardée, ni transmise. Rien
  d'inconnu n'entre dans le logiciel. **Pourquoi** : ils ajoutent des clés à leurs réponses sans prévenir ; en strict, la
  connexion du compte, le Drive ou l'assistant tomberaient jusqu'à une nouvelle version. Ne l'empruntent que le jeton, l'erreur, le
  compte et le Drive (`envois::google`, `google_autorisation`, `drive`), les jetons de Microsoft (`envois::microsoft`), et la réponse d'un modèle (`envois::assistant` :
  la charge d'un outil reste celle de sa route, stricte). Nos propres formes et les retours de la norme
  (net-entreprises, Urssaf) restent stricts : un format de la norme ne change pas sans nouvelle version de la norme.
- **Pourquoi** : aucun calcul ne se demande si une case est vide ou mal écrite ; le compilateur oblige chaque calcul à
  traiter chaque cas, et suit chaque lecteur quand une forme change. Et la vitesse : avant, ouvrir une page prenait
  jusqu'à 5 s parce que la même carte se relisait 40 à 50 fois ; lue une fois à la porte, elle se passe ensuite en type
  (`disque::forme::partagee`, le journal lu une fois par geste : `envois::journal::lu`). C'est la structure qui fait la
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
  fabrique, hors de l'espace, dans leur manifeste) ; seul `disque::systeme`, les
  appels au noyau de Windows et à l'hôte du navigateur, le lève, et c'est le seul endroit où un entier signé est imposé
  par l'extérieur. La crate `onglet` le lève aussi, à sa racine, pour le seul attribut de ses exports (`no_mangle`),
  sans aucun bloc `unsafe` : rien ne la prend.
- **Ce qui vient : le compilateur** (`docs/COMPILATEUR.md`, qui fait foi sur la lecture des textes) : une phrase entre, la règle entière en sort.
  Le dictionnaire ci-dessous est ce qui tient jusqu'à son branchement ; rien de neuf ne s'y ajoute.
- **Le dictionnaire** (Léandre, 30/12/2026 : « il n'y a que 4 parties. Il y a les textes officiels, mes textes à moi d'éditeur, et après il y a 2
  lecteurs, le vocabulaire et la grammaire ») : les textes déposés et la page des décisions (`atelier/reference/decisions-de-l-editeur.md`)
  d'un côté ; le **vocabulaire** (`vocabulaire.json`, `droit::mots` : les façons dont les textes disent un mot, et le texte qui le définit) et la
  **grammaire** (`droit::grammaire` : « dans la limite de », « compris entre », « tant de fois », « au taux de ») de l'autre. Rust lit la phrase
  mot à mot et en rend le calcul (`grammaire::calculs`) ; un mot inconnu, un mot qui n'est pas à sa place, deux textes du même mot qui disent
  deux calculs, et le logiciel ne se fabrique pas. Une rubrique y passe après l'autre, et ce qu'elle remplace (un nombre recopié dans le barème,
  une formule du code) disparaît avec elle. Ce qui n'y est pas encore passé se lit par la porte des valeurs, ci-dessous. **Le compte de ce qui
  reste vient du compilateur** : l'ancienne façon de faire un montant se marque `deprecated`, et la fermeture se dit à zéro (#1125).
- **Les choix de sens se voient** (Léandre, 31/12/2026 : « y aura toujours une part subjective, l'idée c'est qu'elle soit la plus petite possible et
  assumée (visible comme des choix de sens), pour pouvoir être contredit et affiner le logiciel ») : un mot courant qui ne change pas le calcul
  entre seul (`MotsSeuls` refuse un bout de phrase), rangé par son sens dans `choix_de_sens`, et refusé si aucun texte ne l'emploie. Le but qu'une
  phrase se donne (« afin de », « pour permettre ») se lit jusqu'au bout de sa proposition et se rend à part (`Calculs::buts`) ; s'il dit un taux, un
  montant ou une condition, la phrase se refuse. Un mot qui change le calcul (« dans la limite de », « moins de ») est une règle, ou porte son texte.
  **Ce qu'un texte ne dit pas ne se suppose pas** : une cotisation du vocabulaire dont aucun texte ne dit l'assiette se refuse.
  **Le taux et son assiette sortent ensemble de la phrase** (`TauxLu::sur`, `TauxDeCotisation::porte_sur`) : une ligne du barème dont la `base` ne prend pas cette part-là (`Assiette::prise_sur`) ne se lit pas, et le logiciel ne se fabrique pas. `"sur"` ne sert qu'à choisir, quand les textes disent plusieurs taux. Une ligne à qui son texte donne l'assiette d'une autre la nomme (`assiette_de` : la CASC-SVP et l'APPAV prennent celle de la retraite). Ce contrôle lit chaque couche du barème, pas leur empilement ; il ne voit ni un taux dont le texte ne dit pas l'assiette, ni les compléments, ni ce que le code compose.
  `textes phrases` écrit ce que Rust a compris de chaque phrase : la condition, le taux, l'assiette, le payeur, les dates, les buts laissés de côté.
  `textes comment-se-lit "<phrase>"` montre comment le lecteur lit déjà une phrase quelconque, ses mots inconnus compris : c'est la première étape d'un paquet.
- **Une phrase ne se recopie pas** (Léandre, 30/12/2026 : « c'est structurel, ça doit plus pouvoir arriver ») : une donnée ne porte pas de citation, elle
  désigne chaque phrase par ses premiers mots (`phrases`), et `officiel::phrase` la prend entière dans le texte déposé : l'élément d'une liste avec
  la phrase qui l'introduit, une case avec sa rangée, une décision par sa case « On fait ». Écrite à plusieurs endroits, c'est celle qui suit la phrase
  désignée avant elle. `droit/build.rs` le fait pour toutes les données, et une phrase introuvable, qu'on ne sait pas situer, ou coupée (elle finit sur
  un mot de liaison, un guillemet ou une parenthèse ouverts ; elle commence sans majuscule) arrête la fabrication. Une phrase coupée par une page ou une
  colonne se rejoint à la lecture (`officiel::page`). Aucune ne s'écrit plus à la main.
  La date d'un texte non plus : quand ses phrases ne la disent pas, `datee` désigne ce qui la dit (son titre, la balise du début ou de la fin de sa vigueur, la phrase qui dit un jour) et
  Rust y lit le jour (`grammaire::DateDUnTexte`).
- **La porte des valeurs du dehors** : une donnée livrée ne se lit que par `socle::forme::livree`, qui exige du fichier
  entier qu'il soit une `Regle` (`socle/src/valeur_de_texte.rs`) : des valeurs prises dans leur texte (`regle!`), des groupes
  de règles (`regles!`, `donnee_livree!`), ce qu'elles désignent sans rien valoir (`designations!` : un code, un libellé,
  un nom), ou une table refaite d'un texte déposé (`table_relevee!`, qui prend le texte dans le programme : sans lui, elle
  ne compile pas ; `atelier/tests/atelier/referentiels.rs` la refait). Une grandeur nue n'en est pas une : un fichier
  livré qui en porte une ne compile pas. **Une phrase livrée ne dit pas un nombre que sa source ne dit pas** : une règle
  d'une convention (`nombre_non_dit`), l'aide et le « i » d'une case pour une grandeur (`grandeur_non_dite`).
- **La porte des calculs** : les mots d'un texte sont des types, et le calcul naît de la phrase. « Deux jours et demi ouvrables
  par mois » est `Par<JoursOuvrables, NombreDeMois>` (`socle/src/grandeurs/par.rs`) : « par » n'a qu'un sens, écrit là une
  fois ; il ne se multiplie que par des mois (ou par des mois « par » autre chose), et rend des jours ouvrables. La porte des valeurs lit les deux mots et le
  « par » dans la citation. Passer d'un mot à un autre ne demande aucun texte quand les mots suffisent (le salaire du mois
  par ses jours ouvrables) ; un mot ne devient l'autre que par une règle qui le dit (« quatre semaines » valent « un
  mois », `EquivalentDUnMois`). Une opération qui perd son mot est marquée `deprecated` au socle, que l'espace interdit : le
  logiciel ne se fabrique pas tant qu'il en reste un usage. Un opérateur (`montant * coefficient`) ne sait pas porter la
  marque : il passe par `sans_mot`, qui la porte. Ce qu'aucun texte ne tranche encore la porte aussi.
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
  technicien de l'annexe I) ; la jauge de la salle de l'annexe I, sur la fiche Employeur, par cette même clé
  (`ChampsEntreprise::metier`). La représentation du personnel ne s'ouvre que par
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
  installation posée (`disque::forme::lire_fichier_pose_en_phrase`) : une valeur datée que le type de sa case ne lit plus
  est illisible (`Datee::illisible`), jamais vide : elle se garde et se réécrit telle quelle, la compagnie s'ouvre, et le
  logiciel la demande (la route `valeurs-illisibles`, `routes::redire`) ; redite par `enregistrer-fiche`, saisie ou vide
  exprès, elle est remplacée à son `depuis`, et elle seule (`droit::fiche::premiere_illisible`), quelle que soit la case ;
  la réponse ne juge que la case redite, et ce qui s'en dérive ne la suit que si elle est la dernière entrée de sa case.
  Dans le même enregistrement, les autres cases de la fiche s'écrivent comme d'ordinaire, tout ou rien
  (`routes::fiches::ecriture::enregistrer`). **Seul attend ce qui la lit** : chaque case dit ce qu'elle règle
  (`droit::fiche::CeQueRegleUneCase`, un `match` sans cas par défaut par sorte de fiche), une paie, un écrit (un contrat,
  une DPAE, une DSN, un bulletin), ou rien d'autre qu'elle. Le calcul d'une paie (`engagement::calcul::calculer_apres`),
  la lecture d'une carte en saisie, la correction d'un contrat, et chaque écrit le demandent pour l'employeur, leurs
  salariés et leurs spectacles (`Contexte::exiger_lisible`) et refusent alors (`Classe::ValeurARedire`), avec le geste
  qui ouvre la demande (`redire` : son libellé, sa route, sa charge, que la page suit) ; tout le reste se fait, et ce
  qui est écrit se lit. La fiche montre la valeur illisible en anomalie sur sa
  case, sa seule anomalie (`redire::anomalies_de`) ; le bandeau de chaque écran la dit, avec le geste qui ouvre la
  demande (`ouverture::BandeauDeLaPage`) ; la page n'ouvre la demande que par ce geste. Une clé que la forme ne connaît pas se
  garde, se réécrit, ne dit rien et ne demande rien (`socle::forme::ClesInconnues`) ; l'une et l'autre sont un
  `droit::fiche::NonLu`, et l'éditeur l'apprend, une fois par sorte de fiche et case, sans la valeur (`routes::non_lus`). Les données livrées et
  les charges ne passent jamais par là : elles restent strictes. Une structure d'ensemble fausse (pas du JSON, une case
  qui n'est pas une liste datée) refuse comme ailleurs. Une rubrique livrée que seul le calcul d'un salarié au mois paie est rangée à part
  (`au_mois` de `rubriques-base.json`, `droit::catalogue::Rubrique::piece`) ; un contrat d'organisme des permanents
  l'est par son rôle, prévoyance ou santé (`droit::organismes::Attendu::piece`). Aucune étiquette ne dit une pièce.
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
  - `aucune_porte_publique_du_socle_du_disque_ni_de_la_fabrique_n_a_d_entier_signe` : ils calculent en
    entiers dedans, mais aucune fonction publique, aucun type d'une constante publique, aucun champ ni alias public,
    aucune variante d'une énumération publique, aucun en-tête d'une implémentation d'un trait (`impl … for …`) de leur
    bibliothèque ne prend ni ne rend un entier signé, sur une ligne comme sur plusieurs : ce qu'ils offrent au reste
    du logiciel est typé, l'interne s'écrit `pub(crate)` ;
  - `la_fabrique_n_a_ni_decimal_ni_notion_de_la_paie` : `fabrique-pdf` ne prend ni crate de l'espace ni
    `rust_decimal`, n'écrit pas `Decimal`, et ne déclare aucun type au nom d'un type que le glossaire déclare hors
    d'elle ;
  - `chaque_forme_lue_refuse_une_cle_inconnue` : chaque `derive(Deserialize)` porte `deny_unknown_fields`, sauf une
    réponse d'un tiers, qui se déclare telle par son type (« Le corps et ses portes ») ;
  - `aucune_valeur_par_defaut_si_absent` : ni `unwrap_or`, `unwrap_or_default`, `unwrap_or_else`, `map_or`,
    `map_or_else` dans les sources des crates ;
  - `une_crate_ne_prend_qu_a_celles_du_dessous` : l'ordre des crates, et seul le `socle` prend `serde_json` et
    `rust_decimal`, lus dans les `Cargo.toml` ;
  - `les_niveaux_des_lints_tiennent` : chaque crate reprend les niveaux de l'espace, et aucune configuration de Cargo
    ne les abaisse ;
  - `l_atelier_reste_hors_du_logiciel` : aucun manifeste du logiciel ne prend l'atelier ni les textes ;
  - `l_exemple_de_chaque_fiche_est_accepte` : l'exemple de chaque fiche, joué par `moteur route`, est accepté et rend sa
    phrase ;
  - `champs_base_et_les_fiches_ont_les_memes_cases` : `champs-base.json` et la forme des fiches disent les mêmes choix
    et longueurs ;
  - `la_carte_valide_a_une_variante_par_nature` : une variante par nature de `contrats-base.json` ;
  - `une_liste_de_la_norme_est_celle_des_versions_livrees` : chaque `ListeDeLaNorme` est l'union des listes relevées
    des versions livrées ;
  - `le_catalogue_livre_n_ecrit_aucune_cle_que_sa_forme_tait` : relu puis réécrit, chaque `minima` de
    `emplois-base.json` se retrouve entier (une clé `socle::forme::NonLue` ne sert qu'aux fichiers d'une compagnie) ;
  - `deux_emplois_permanents_ne_portent_pas_le_meme_emploi` : la fiche d'un salarié en « 999SPT » se confronte à
    l'emploi permanent que son emploi nomme (`droit::emplois::controler_fiche`), qui doit être seul à le porter ;
  - `chaque_script_de_la_page_se_charge` : chaque script de la page passe `node --check`, sans nom déclaré deux fois ;
  - `la_page_ne_coupe_aucun_texte` : le CSS de la page ne cache aucun texte ;
  - `chaque_type_du_glossaire_existe` : chaque type que `GLOSSAIRE.md` cite est déclaré dans un des fichiers du code
    que sa ligne nomme, et chaque ligne y est courte.
- **Un texte ne devient un jour, un mois ou un instant qu'à sa porte**, et c'est la visibilité qui le garde : les
  lectures d'un texte (`Mois::lire`, `Jour::du_texte`, les `lire` de `socle::paris`) sont privées à `socle`. Hors de
  `socle`, il entre par la forme qui le porte (`Deserialize` d'une charge, d'un fichier, d'une pièce), ou par une porte
  qui nomme son origine dans son type, une par origine : le nom d'un fichier ou d'un dossier lu sur le disque
  (`disque::fichiers::nommes_d_un_mois`), un argument du processus (`socle::ligne::Argument` : seul `socle::ligne`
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
  configuration), jamais le dossier : il a sa crate, `calcul`, sans la bibliothèque du système (`no_std`), qui ne prend que
  `socle` et `droit`, sans disque ni réseau. Un fichier qu'on y ouvrirait ne compile pas. Tout ce qui y entre est
  `calcul::entrees::Entrees`, une variable typée par fait ; `engagement::calcul::calculer_periode` les rassemble et range
  les chiffres rendus dans la `Paie`. Une étape, un fichier : plafonds, garanties, assiettes, déduction, bases,
  cotisations, réduction, heures en plus, nets (`calcul::calculer` les enchaîne). Rassembler n'ouvre pas de fichier non
  plus : un budget le tient (`moteur/tests/budgets.rs`).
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
  affiches dont une variable a changé ; un avertissement, calculé seulement s'il s'affiche.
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

`docs/GLOSSAIRE.md` : une ligne courte par notion, son type et où il est déclaré. Un type neuf y entre dans le lot qui le
crée ; ce qu'il veut dire s'écrit au-dessus de lui, dans le code.

## Le principe

**L'argent est hors du logiciel.** Il dit combien et à qui ; la compagnie vire ; la DSN porte les ordres de
prélèvement.

**Un seul logiciel : le moteur et ses routes.** Cliquer dans la page ou appeler `moteur route` en ligne de commande,
c'est le même geste : la même route, la même réponse, les mêmes phrases, les mêmes refus. La route rend ce qui se lit
(phrase, état, geste) ; la page n'est qu'une façon de lire cette réponse : elle la met en page, ne décide rien et n'a rien en propre. Il n'y a donc **ni « côté écran », ni
« côté LLM »**, et on ne les distingue jamais, que ce soit dans un ticket, une consigne, un plan ou un commit. Une chose
est faite quand la route la fait ; un manque, où qu'on le voie, est un manque de la route. Chaque route porte sa fiche
dans son code (`routes/src/catalogue.rs`) ; `moteur routes` tire le catalogue de ces fiches. **Ce qu'un agent demande se
montre dans la fenêtre comme d'un clic**, lectures comprises (Léandre, 24/12/2026 : « même logiciel, c'est même
logiciel », « même si c'est trop rapide ») : `Fiche::ecran` dit où, et `js/servies.js` a une entrée par sorte d'écran,
sans valeur par défaut.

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
                       │   │       rien ne les prend. À côté, `textes`, le petit programme des textes déposés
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
                       engagement   la saisie, ce qui entre dans le calcul, la validation
                           │
                         calcul     le calcul d'une paie (le seul) ; n'ouvre rien
                           │
                         droit      barèmes datés, conventions, natures de contrat, règles ; lit tout à une date
                           │
                         officiel   les textes déposés : une donnée y désigne une phrase, elle en sort entière
                           │
                         disque     les fichiers, le verrou, le système, le garde-fou réseau ; ni `droit` ni `calcul` ne le prennent
                           │
                         socle      dates, heure de Paris, temps simulé, nombres, texte, formes, échecs
```

| crate | ce qu'elle fait | ce qu'elle ne fait pas |
|---|---|---|
| `socle` | dates, heure de Paris, temps simulé, nombres (`d28` : 28 chiffres significatifs, au pair sur le demi après chaque opération), texte, HTML et base64, formes, échecs | aucun droit, aucun métier ; n'ouvre ni fichier ni réseau |
| `disque` | les fichiers et leur écriture, la lecture stricte d'une forme dans un fichier, les classeurs, le verrou, ce que le système impose, le garde-fou réseau | aucun droit, aucun métier ; ni `droit` ni `calcul` ne le prennent |
| `officiel` | les textes officiels : ce que la DILA nomme, le texte d'une convention, la phrase entière qu'une donnée désigne | n'ouvre ni fichier ni réseau : on lui donne de quoi lire ; aucun calcul |
| `droit` | barèmes datés et leurs trois étages, conventions, natures de contrat, minima, congés, PAS, cumuls des annexes 8 et 10, effectif | ne connaît pas l'engagement |
| `calcul` | le calcul d'une paie, étape par étape, de ses entrées typées (`Entrees`) à ses chiffres (`Chiffres`) | n'ouvre rien, ne connaît ni l'engagement ni le `Contexte` |
| `engagement` | la saisie, ce qui entre dans le calcul de ses paies, la validation, la modification et ses versions, l'engagement importé, l'engagement non actif, les écarts d'une paie importée avec le calcul du moteur ; reçoit ce qui est parti (`departs`) | ne fabrique aucun document, ne lit jamais le journal |
| `mur` | le dossier de la compagnie et le monde (les fichiers, l'horloge), lus et écrits à un seul endroit ; y sont la lecture de ce que le `Contexte` reçoit (`mur::lu`, ses fiches, effectifs et surcouches, le jour lu une fois par `mur::contexte`) et celle des organismes saisis (`mur::organismes`) ; les autres lectures et les écritures y montent lot après lot | n'est pris par aucune crate du dessous : le calcul ne touche aucun fichier et reçoit ses variables typées |
| `documents` | contrat, avenant, bulletin, certificat Congés Spectacles, AER, questionnaire, récapitulatif annuel, bordereau, prélèvement, états de paie, du personnel et de comptabilité, plan comptable | ne calcule rien |
| `declarations` | DSN mensuelle et signalements, DPAE, régularisations, bloc 44, CSA, OETH, CASC-SVP, et la norme qui les contrôle (usages, formats, natures, champs) ; prend à `documents` | ne calcule rien, n'envoie rien |
| `envois` | ce qui part et revient : net-entreprises, DPAE, signature, courriel, Drive, retours et bilans ; le journal de ce qui est parti ; le branchement (le monde, le simulateur, le message) ; prend à `declarations` et à `documents` ce qui part | ne fabrique rien, n'ouvre jamais le coffre |
| `compagnie` | ce qui garde la compagnie et la fait vivre à côté de ses engagements : l'installation qui la porte sur le poste (`installation`, `instance`), le coffre et ses deux mots de passe, la preuve d'un acte réel (`preuve`) et sa demande (`demande`), la sauvegarde et la restauration, la mise à jour (`maj`), le lieu où il tourne (`demo`), les incidents et les signalements, le journal des pièces écrites, l'état de la DSN d'un mois (`etat_dsn`), les organismes et les taux de PAS reçus | ne prend rien aux routes |
| `import` | le passé d'une compagnie tenu dans un autre logiciel, tel que ses pièces le disent : le tri de la boîte aux lettres, les DSN et AEM (`dsn_aem`), le lecteur unique des bulletins (`bulletin_lu`), les certificats et les AEM en PDF, ce qu'une pièce atteste (`attestes`), les fiches proposées, le mois importé, les écarts de calcul, le caviardage | n'écrit rien pour une route : c'est `routes/src/importation/` |
| `routes` | `moteur route` : la porte (`lib.rs` : l'aiguillage ; `enveloppe`, `catalogue`), une route par geste de l'écran, et ce qu'elles font ; seules à décider, la ligne de commande et la page ne font que les appeler (règle 2) | ne prend rien à l'interface, aux commandes ni à l'atelier |
| `moteur` | la ligne de commande (`moteur`), la page, la publication par GitHub, en dossiers (ci-dessous) | ne touche pas le JSON brut (la porte est aux routes) ; ne connaît aucune commande de l'atelier |
| `fabrique-pdf` | la fabrique des PDF : les modèles, la mise en page, le marquage, la lecture ; hors de l'espace Cargo (`exclude`), prise par `documents` et ce qui est au-dessus | ne prend aucune crate de l'espace |
| `textes` | les textes déposés, dans un petit programme à part, `textes` : leur relevé (`releve/` : LEGI, KALI, les missions de la DGFiP), leur veille (`sources`, `veille`), leurs empreintes, et le garde avant commit (`verifier_avant_commit`) | n'est jamais livré ; ne prend rien au-dessus du mur (il se compile seul, et GitHub le refait dans ses flux) ; seul l'atelier le prend |
| `atelier` | tout ce qui n'est pas le logiciel, dans le binaire du nuage `moteur-atelier` (la ligne de commande du moteur, plus la sienne) : les référentiels extraits (`extraire/`), les tables Unicode (`generer_tables`), le guet, la fabrique des bulletins fictifs, les outils sur une compagnie (`commandes/outils/`), la redirection vers de faux serveurs, et les commandes `scenario` du banc | n'est jamais livré ; rien ne le prend, et il est hors de `default-members` (il allume la feature `atelier` de ce qu'il prend) |
| `onglet` | la porte du moteur vers l'hôte JavaScript d'un onglet du navigateur (la démo) : un module WebAssembly (`cdylib`) de quatre exports qui passent des octets (`onglet_entree`, `onglet_demarrer`, `onglet_traiter`, `onglet_sortie`) ; la logique est dans `moteur::interface::onglet` | ne décide rien, ne lit rien de ce qu'il passe ; hors de `default-members`, rien ne le prend, il ne se construit que pour le navigateur |

À part : `fenetre/` (la fenêtre Tauri, programme `puppetpaie`, qui affiche la page et porte la ligne de commande du moteur : sous Windows et sous Mac, c'est le seul programme).

**Les cibles** : Windows (`x86_64-pc-windows-gnu`, ce que les compagnies reçoivent), Linux, macOS, et le navigateur
(`wasm32-wasip1`), la démo de puppetpaie.fr : le même moteur, dans un onglet, sur ses seules fictives. Le navigateur est un système de
plus, aux seuls endroits où un système diffère d'un autre : aucun fil ne démarre (`routes::fil_de_routes` le dit), aucune prise réseau (`disque::garde_reseau` refuse
toute sortie ; seul le canal de l'éditeur joint le filet, par l'hôte JavaScript : `garde_reseau::par_l_hote`, l'import
`puppetpaie.poster` de `disque::systeme`), aucun programme ne se lance (`compagnie::poste`), et ni `canonicalize` ni le numéro du processus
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
des fictives), et ce que l'écran lit d'un mois : `apercu_dsn.rs`, `ligne_du_temps.rs` (l'Historique, fait par fait), `partis_et_revenus.rs`, `obligations.rs`,
`regularisation.rs`, `simulation_courriels.rs`.

**Les dossiers de `moteur/src/`** :

| dossier | ce qu'il porte |
|---|---|
| `interface/` | le serveur local de la page (127.0.0.1, un jeton par appel), l'accueil et ses compagnies, une fenêtre par installation, la veille qui tourne ; dans le navigateur (la cible WASI), la même fenêtre sert les demandes de l'onglet sans serveur (`onglet.rs`) |
| `publication/` | ce que le flux « Publier » appelle sur le `moteur` qu'il vient de compiler (`moteur maj --publier-github`, `--cle-github`, `--marquer-fictives`, qui écrit aussi le catalogue des fictives, `--conventions-accueil`) : les archives, la signature par la graine de GitHub, les fictives livrées, le tableau des conventions de l'accueil de puppetpaie.fr |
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
fiche porte, ou celle que la route rend sous la clé de la case : `choix` de la route etat, `rubriques[].choix`) ; plusieurs valeurs d'une liste fermée, une coche par
choix ; des lignes de paie, des rangées aux colonnes fixes, une colonne par clé de leur rubrique ; une valeur composée, telle quelle ;
un geste, un bouton. Il dessine les champs d'une fiche de route (« Avancé », la boîte d'un geste) et la carte d'un
engagement (`js/carte.js`) : les cases que la route rend avec elle, chacune entière, comme une case de fiche (`routes::mois::CasesDeLaCarte`), la valeur que la carte écrit
(route `saisie`, puis le brouillon que rend `enregistrer-saisie`, chaque case changée envoyée seule), ce que l'aperçu dit
de sa paie, son état et ses gestes. Aucune case n'y est écrite à la main, aucune ne se montre ou se cache par son nom :
**chaque case de la carte dit, dans sa nature (`nature!` de `engagement/src/carte.rs`), le fait qui l'ouvre et sa
place** (`si Ouverture => PlaceDeLaCase` : une case qui ne le dit pas ne compile pas). La route rend, pour chaque
carte ouverte, les seules cases ouvertes pour elle et leur place (`carte.cases` de sa paie dans l'aperçu,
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
changement l'emporte). Avant le motif, la case montre cette fin (son `prerempli`). Avant tout aperçu, la
route rend celles qu'elle ouvre sans rien lire du moteur (`ouvertes`, `CarteValide::cases_de_la_saisie`). Une case qu'aucun fait
n'ouvre n'est pas rendue ; ce que rien ne lit pour une nature n'est pas une de ses cases. Un fait qui ne se lit pas
pour un engagement fait la `faute` de sa carte rendue, et d'elle seule : l'aperçu des autres reste. Ce qu'offre une
case qui se choisit vient avec elle (`choix`) : une courte liste, ou le nom d'une longue, que la route `liste` rend quand
on l'ouvre (les fiches, les métiers, les motifs de la fin). **Le seul pré-remplissage**
est le `prerempli` de chaque case (`routes::mois::Prerempli`) : ce que le moteur prend pour une case que la carte ne dit pas (le
jour du versement, le métier que la paie applique, la fin d'un contrat aux
cachets qui se rompt), et ce qu'une
ligne neuve prend (`routes::mois::ligne_neuve` : le taux du cachet, celui du dernier cachet du mois, sinon le
dernier saisi du dossier, lu une fois par geste : `disque::forme::une_fois_par_geste`) . La page le montre, il ne s'écrit pas tant qu'on ne le change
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
montre celui que la paie applique (le `prerempli` de sa case, celui de la fiche), et rien ne s'y écrit tant qu'on ne le
choisit pas. **Pas de ligne avant le salarié** (Léandre, 04/12/2026 : « je veux pas de plus une ligne sinon les gens
vont peut-être cliquer dans le désordre ») : une carte de CDDU neuve s'ouvre sans ligne (ses lignes ne s'ouvrent que
quand elle nomme son salarié ou en porte, `FaitQuiOuvre::LignesASaisir`), et aucune carte n'offre « + une ligne » tant
qu'elle ne nomme pas son salarié (`gestes_des_lignes` de `routes::mois::CasesDeLaCarte`, que rendent l'aperçu et, avant lui, sous `ouvertes`,
`saisie`, `trousse-des-cartes`, `copier-engagement` et `enregistrer-saisie` à la première écriture). Une carte au mois (CDI, CDD) garde ses lignes ouvertes : son salaire se calcule.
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
`libelles` de la table), ses temps et sa faute, en mots ; son en-tête entier (titre, note, où lire le coût de l'année) et l'encart de ses erreurs ; l'historique de ses cases datées, en mots. Une case de route n'a qu'un dessin,
`caseDeRoute` (`js/avance.js`), que la carte, la fiche, la boîte d'un geste et « Pour démarrer » appellent avec leurs
données, dans la grille de la carte ; la page relit les cases par `lireLesCases` ; une case vide ne part pas, sauf celle que la
route dit s'effacer quand on la vide (`qui_se_vide`, lue par `declaration::ou_videe`) ; ce qu'on
tape repart à la même route, qui redit les cases, leurs fautes et l'encart : un seul appel. L'écriture reste
`enregistrer-fiche`. Les trois fiches passent par là, et la case que « Pour démarrer » fait remplir (`case_rendue` de
`pour-demarrer`, avec ce qui l'enregistre, `enregistrer` : la route et la fiche, la case partant dans ses
`changements`). « Avancé » s'ouvre de lui-même quand la personne y a dit autre chose que le réglage livré (`Champ::ecart`), ou quand le
logiciel y a mis une valeur, et c'est la route qui le dit (`avance_ouvert` de chaque catégorie, `ouverture::SousUnRepli`), jamais le dessin. Ce que la route récrit de la saisie, elle le nomme
(`reecrites`), et la page le montre tel qu'elle le rend : les quinze chiffres d'un NIR collé se répartissent entre le
numéro et sa clé, le métier choisi remplit l'intitulé, le PCS-ESE, le statut et les classements (`emplois::resoudre`) ; ce
que le moteur écrit à l'enregistrement dans une case vide (le département et le pays de naissance lus dans le NIR,
`SorteDeFiche::deriver`), la route le propose avant (`prerempli`). Une case qui renvoie ailleurs le dit
(`routes::fiches::RenvoiDeLaFiche` : les métiers, l'option de la déduction forfaitaire de l'employeur). L'en-tête d'un
salarié dit son coût de l'année, ce qui se fait depuis sa fiche et, neuf, la demande qui le fait remplir par la personne
(`fiche-demander`). **La mise en page est dans la donnée** : chaque case de `champs-base.json` nomme son bloc
(`bloc`, un des `blocs` déclarés pour sa fiche, dans leur ordre : la table se range bloc par bloc) et sa largeur
(`largeur`, `declarations::champs::Largeur`) ; la route les rend, avec l'exemple d'une case vide, et le dessin pose un
titre quand le bloc change. **Une case dit au survol ce qu'elle demande, en une phrase courte** (`aide`, 140 caractères au
plus), que toute réponse porte ; ce qu'il y a de plus à savoir est dans son « i » (`i` : la route `explication` et sa
charge), qui ne se lit que demandé, à la souris ou en ligne de commande, et s'ouvre alors en boîte à l'écran
(Léandre, 24/12/2026). **La forme d'une case n'est pas dans la donnée** : son type la dit (`droit::fiche::SorteDeCase`),
et la route rend un montant, un taux, un nombre écrits à la française (« 29 848,68 », « 17,5 »), qu'elle relit tapés
ainsi. Une case faite de cases rend ses parties (`routes::fiches::PartieDeLaFiche` : chacune ses
choix, son aide, et ce qui l'ouvre, `ouverte_par` : une autre partie et ce qu'elle dit alors, que le type de la case déclare
(`droit::fiche::Ouverture`) et que la page suit à chaque touche ; une case que rien à l'écran n'ouvre ne se fabrique pas ; un choix
qui porte des cases s'écrit avant qu'elles soient remplies, `choix_a_cases!`, et seul le calcul les demande ; une clé que la route ne
décrit pas se garde à l'écriture), une liste de cases
ses rangées ; ce que le moteur sait d'une case vient avec elle (`dit`, `prerempli`, ses choix) : la convention et
l'Urssaf se choisissent dans les listes du moteur, le taux AT/MP dit sous lui ce qui manque et, dans son « i », ses lignes, son risque et où lire la notification (`routes::atmp::dit_de_la_case`), la taxe sur les
salaires retire les questions que sa conclusion rend sans objet et dit ce qui en découle, le modèle du bulletin se choisit
entre ses deux modèles, chacun avec son bulletin d'exemple, que la route nomme par la route qui le rend, sa charge et son adresse
(`routes::ouverture::DocumentMontre`), et sans choix écrit montre le simplifié, qu'il n'écrit pas tant qu'on
n'en choisit pas un autre. Sur la fiche d'un salarié, les deux
pays se choisissent dans leurs listes (la table « Pays » de la DSN, le COG de l'INSEE) ; avec un pays de nationalité de
la liste, la nationalité DSN s'en déduit, ne s'ouvre pas et se dit sous le pays ; le métier se choisit dans ceux d'une
fiche ; la complémentaire santé dans les niveaux du barème du jour (ou dit pourquoi elle ne se choisit pas ici) ; les
jours travaillés se cochent dans ceux que leur forme déclare (`Declaree::valeurs`).
**Un écran se rend comme une fiche** : la lecture qui rend l'écran de sa place le dit dans sa fiche
(`catalogue::Ecran::Rendu(place)`, affichage `rendu`), et le dessinateur le pose tel qu'elle le rend
(`poserLEcranRendu`, `js/avance.js`), sans la nommer ; un écran qui s'ouvre en boîte d'un geste (`catalogue::Ecran::Boite`,
affichage `boite`, que la page lit au plan des routes pour le geste qui l'appelle) rend en plus son titre et le mot qui la referme
(`routes::ecran::EcranEnBoite`), et le même dessinateur le pose dans la boîte (`ouvrirLEcranEnBoite`). **Les quatre cases du tableau de bord ouvrent la même fenêtre**,
une pièce de la charte (`interface.css`, « LA FENÊTRE D'UNE CASE DU TABLEAU DE BORD ») que leurs routes rendent par un
seul constructeur (`EcranEnBoite::du_tableau_de_bord`) ; la changer là la change pour les quatre. L'écran rendu (`routes::ecran::EcranRendu`) a une seule forme,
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
ce qui le reprend quand on jette), et chaque sortie de la page (un onglet, une page du menu, une autre fiche, le mois,
« Les compagnies », le geste d'un rappel, la boîte de l'ouverture qui se ferme) passe par `quitterLEcran`, qui ne
demande (`demanderSiEnregistrer` : enregistrer, jeter, ou rester) que pour un écran dont les cases ne disent plus ce
qu'elles disaient. Sont retenus : un écran rendu qui a un geste qui enregistre, les trois fiches (où la frappe montre
aussi « modifié » et « Annuler », `quandChange`), et chaque liste de « Pour démarrer » (un geste qui redessine l'écran quitte d'abord ses écrans retenus :
`quitter` de `brancherLesGestes`). La boîte d'un geste ne l'est
pas : elle a son « Annuler ». Fermer la fenêtre par son bouton, revenir aux compagnies et redémarrer pour la mise à
jour y passent aussi (`avantDeQuitter`, `js/demarrage.js`) ; une fenêtre que le système ferme n'arrive pas à la page.
**Le texte d'une convention se lit dans le logiciel, à côté de lui** (route `convention`, une lecture qu'aucune place
n'appelle : `Ecran::Lecture`) : la route rend le plan, l'article ouvert en blocs tels que la DILA les livre
(`officiel::texte_de_convention::BlocDuTexte`), ses liens (chacun sa charge et l'adresse de sa page), les endroits du passage
qu'elle surligne et les cases qui ne portent qu'un nombre. **Un endroit de la convention a une seule adresse**,
`/convention?idcc=…&article=…&passage=…` (`officiel::texte_de_convention::adresse`, au-dessous de l'engagement : un avis de
la paie la garde telle qu'elle se fabrique), la même dans la fenêtre du poste et dans un navigateur : son chemin est
nommé une fois (`officiel::texte_de_convention::CHEMIN`, que `routes::convention` reprend pour le serveur et la fenêtre
Tauri), ses paramètres sont les clés de la charge (`CLES_DE_L_ADRESSE`, que `routes::convention` tient égales aux champs
de sa charge au compilateur) ; la fenêtre en fait la charge, que la route lit aussi strictement que celle
de `/api/convention` (un paramètre inconnu la refuse, et la page dit le refus), joue la route et pose sa réponse dans sa page (`convention.html`), que
`js/convention.js` dessine en marquant les endroits qu'elle nomme, sans rien chercher ni appeler aucune route. Un lien
qui l'ouvre dans un nouvel onglet (`target="_blank"`) ouvre, dans la fenêtre Tauri, une seconde fenêtre du logiciel,
« Convention », qu'on ferme ou garde à côté ; la fermer ne ferme pas le logiciel, fermer le logiciel la ferme
(`fenetre/src/main.rs`).

**L'assistant est une main de plus, pas un second logiciel** (`routes::assistant`, Configuration › Assistant). La compagnie le
connecte avec sa clé d'API (`envois::assistant` parle au fournisseur ; la clé reste dans le coffre, `compagnie::assistant`
garde le reste). Le modèle a deux outils : le catalogue, et une route sur la compagnie ouverte, servie par le chemin de la
ligne de commande ; la page montre donc ce qu'il fait, et un acte qui demande le mot de passe se refuse à lui : la personne
le fait, d'un clic à elle. Ses propres
routes lui sont refusées. La conversation vit en mémoire, et la fenêtre qui quitte la compagnie l'oublie (`interface::poser_phase`). À l'écran, un rond
(`js/assistant.js`), que l'état de la compagnie montre quand il est connecté ; il ouvre la conversation dans la page, ou,
dans la fenêtre du logiciel, une petite fenêtre à elle, toujours au-dessus (`assistant.html`, `fenetre/src/main.rs`),
qui se ferme avec la compagnie.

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
    (déduction forfaitaire spécifique, heures supplémentaires, exonération des heures en plus, plafond de la Sécurité sociale). Ce lecteur prend ses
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
- **Les versions datées sont l'historique des validations** (Léandre, 27/12/2026) : chaque validation qui change la carte
  garde celle d'avant dans l'engagement (`versions`, sa saisie), datée, ses paies sous son numéro dans le fichier de leur
  mois ; le présent prend le numéro suivant. Une version sur laquelle rien n'était parti le dit (`rien_n_est_parti`) :
  elle n'engage personne, et l'engagement se supprime encore. Un brouillon n'y entre pas ; un recalcul de la même carte
  n'est pas une validation (`stock::Ecrit::validations`). **L'historique montre l'état de la carte à chaque validation et
  ne compare rien** (`documents::validation_en_clair` : les versions d'un contrat, et la catégorie « Validations » de la
  ligne du temps, cachée tant qu'on ne la coche pas) ; seul l'avenant compare (`engagement::convenu`), le papier signé et la
  carte validée aujourd'hui, jamais ce qu'il y a eu entre les deux. Ce qui est à refaire (`etats::a_refaire` : avenant, DPAE,
  bulletin rectificatif, DSN) se tire de la comparaison entre le présent et la version sur laquelle chaque envoi est
  parti. L'engagement ne lit jamais le journal : le moteur lui passe ce qui est parti (`engagement/src/departs.rs`).
- **Chaque document se fabrique à son départ** (`routes/src/gestes/depart.rs`) : la DSN à son dépôt (`fabriquer_dsn`, route
  `depot-apercu`, la DSN désignée par son mois), dès qu'un engagement du mois est validé, sans attendre DPAE ni contrat, après les bulletins du mois qui manquent ; le bulletin et le certificat
  Congés Spectacles à l'envoi des documents (`fabriquer_documents`), qui écrit dans la paie le numéro du bulletin
  (`N/AAAA`, la suite de l'année, après le plus haut que porte une paie de l'année, importée comprise) et le premier
  N° CE (`etats::poser_numeros_des_documents`). Un bulletin parti dont la paie change ensuite a son rectificatif, sous
  le numéro suivant, l'original gardé ; un engagement dont aucun bulletin n'est parti a son bulletin ordinaire, du mois
  d'origine. Après la veille de l'échéance, la
  correction d'un mois déclaré part dans la DSN d'un mois suivant (`declarations::produire_regularisations::regularisations_pour`). La DSN d'un mois déposée par l'ancien logiciel ne
  se refait pas ici (règle 4) : ce que la saisie ajoute à ce mois se déclare dans la DSN suivante. L'AER ne se fabrique
  pas : France Travail la renvoie, et elle se vérifie contre les paies écrites.
- **Une pièce partie dont le fichier manque se refait pour se lire** (`depart::piece_partie`, route `piece-partie`, que
  la page appelle avant d'ouvrir le chemin rendu ; l'Historique liste ce que le journal dit parti, fichier présent ou non, au jour où
  c'est parti ou revenu). Elle se refait par la fonction qui l'a fabriquée, depuis ce que sa ligne du journal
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
  refait sous son numéro et dit tout ce qui change depuis le papier signé ; rien de ce qui a changé ne se fait plus
  signer : l'avenant n'attend plus. **Une seule décision** le tient, pour chaque engagement :
  `engagement::etats::etat_des_papiers` (le dernier papier signé, le papier qui attend, ce qu'il reste à faire, ou ce
  qui ne se compare pas, dit sur ce contrat seul) ; la boîte, l'étape Contrat, l'horloge, `avenant-apercu`, les gestes
  qui envoient et `contrat-recu` la lisent. Ce qui est parti à signer se lit une fois, à la lecture du journal
  (`envois::journal::noter_ligne`, ce qui a servi le salarié est parti, `papier_parti`) : chaque papier, contrat ou
  avenant, avec sa signature lue sur sa propre ligne (`envois::etats::papier_signe`), son rang et sa version
  (`engagement::departs::Papier`, `Departs::papiers`) ; c'est ce que la décision lit, et rien d'autre. Un papier remplacé
  ne se note plus reçu signé : ce qui revient se range sur la dernière ligne qui a fait partir le papier
  (`journal::rattacher`), et seuls les papiers que la décision dit attendus attendent (`EtatDesPapiers::demandes`,
  `envois::etats::signatures_attendues`). Un papier imprimé n'est signé que quand on le note signé, d'un clic
  sur sa pastille ; d'ici là, si l'engagement change, il se refait (`EtatDesPapiers::imprime_a_refaire`). Tout papier parti
  se garde et ressort tel quel, signé ou non, imprimé ou renvoyé (`renvois`, `routes::contrats::PapierRessorti`) : rien ne
  se refait et le journal n'y voit aucun départ à signer. Un avenant parti sans numéro ne se
  place pas (`envois::ligne::PieceDuContrat`) : la décision dit sur ce contrat ce qui ne se compare pas (`AFaire::Inconnu`).
- **Un avenant seulement quand il est nécessaire** (Léandre, 23/12/2026). Une seule liste le dit, `engagement::convenu` :
  ce qui change entre la version sur laquelle le papier signé est parti et l'engagement validé (`etats::changements_depuis`).
  Rien ne se fait signer : pas d'avenant. Sinon, l'avenant dit cette liste. La demande, la date d'effet, l'accord des
  parties, le texte de l'avenant la lisent tous ; rien d'autre ne compare un contrat. Les deux versions sont écrites
  entières à leur validation : la liste les lit, elle ne s'écrit pas à part, car ce qu'elle compare change le jour où un
  avenant est signé. Elle compare ce qui est convenu, jamais la façon de remplir la carte : le début et la fin, les
  termes, chacun à sa date, et chaque jour de travail (`LignePaie::convenues`). Des cachets sur une ligne ou sur deux,
  des dates dans un autre ordre, le lieu du contrat redit sur un jour, c'est le même contrat ; une case cochée, une
  facture, le contrat n'en dit rien, la liste non plus. Chaque changement dit s'il
  se fait signer (`Changement::se_signe`) : le métier, une date, un jour de plus ou de moins, moins d'heures, la durée du
  travail, le salaire ou le cachet, et ce que le contrat avait promis et qu'on baisse ou retire, un repas ou une prime
  compris (code civil, art. 1193). Ne se signe pas : un frais ou une prime en plus, la facture d'un frais
  (`reference/sources/cassation-avenant/`) ; des heures en plus un jour déjà convenu, au même taux, et celles qu'un jour
  du planning laissait à dire ; un taux ou un
  salaire qui monte au minimum de la convention ou au SMIC et pas au-delà (code du travail R. 1221-40, second alinéa).
  La paie, le bulletin et la DSN suivent dans tous les cas. Un contrat payé au mois ne compare que ses dates et ses
  termes : ses lignes sont le fait de chaque mois. L'avenant cite les articles du contrat, l'ancien texte et le nouveau,
  au premier mois dont le texte change ; ce qu'aucun article cité ne dit (`documents::avenant::dit_par_un_article` : un
  autre mois, un terme que le modèle n'écrit pas) s'y dit en clair (`changements_en_clair`). Un papier **pas encore
  signé** suit la même règle : ce que la validation annonce ne change pas quand la signature revient ; un avenant qui attendait et qui n'est plus nécessaire n'attend plus
  (`EtatDesPapiers::n_attend_plus`).
- **Un contrat rompu n'a pas d'avenant** (code du travail L. 1243-1, `reference/sources/code-du-travail/`) : la rupture
  d'un CDD avant son terme met fin au contrat signé, elle ne le modifie pas. Une saisie qui ne diffère du contrat parti
  que par sa rupture (le motif, la fin et le préavis qu'il appelle, les jours d'après la fin retirés) ne le rend pas à
  refaire signer (`engagement::convenu`) ; ce qui change en même temps (un taux) en fait un avenant.
- **Un contrat signé hors du logiciel a ses avenants** (`engagement::signe_ailleurs` : commencé avant le logiciel, ou
  repris d'un ancien logiciel ; code du travail R. 1221-40). Il ne se fait pas signer ici ; ce qu'il disait est ce que dit
  le premier mois de l'engagement, puis la version de son dernier avenant parti. Un terme daté depuis (`termes` de la
  saisie) en fait un avenant à signer (`etats::a_refaire`, `ARefaire::Avenant { depuis: None }`), qui ne cite aucun
  article : chaque terme qui change se dit en clair, l'ancienne valeur, la nouvelle, à partir de quand
  (`documents::avenant::changements_en_clair`, le paragraphe `{{modification.phrase}}` du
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
  la version ne s'écrit qu'une fois le livre rouvert. **La compagnie se prépare avant de se montrer**
  (`gestes::ouverture::preparer`) : cette marche est la première de l'ouverture, avant tout réseau, et refait aussi les
  affiches des mois suivis ; la page, qui demande la compagnie derrière elle, attend sous son voile. Le contrat qui part n'écrit aucune paie : la
  version sur laquelle il part a écrit les pages de ses chapitres, et l'avenant suivant les relit telles qu'elles
  sont écrites (`etats::paie_ecrite_relue`) ; une version de l'ancienne forme qui n'a pas écrit la page du mois qu'il
  cite dit ce qui change en clair (`engagement::convenu`), sans rien calculer. **Un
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
  qui change (le siège ou un autre établissement, quelle que soit sa source) rouvre, dans le geste qui l'écrit, chaque
  salarié depuis sa première paie, partie ou non, qui n'applique pas le taux de son établissement
  (`routes::atmp::recalculer_au_nouveau_taux`, `etats::rouvrir_a_l_ancien_taux_atmp`) ; celui dont la réouverture échoue
  garde ses pages, l'enregistrement le nomme, et le taux s'inscrit pour les autres ; un mois déclaré se corrige comme
  toute correction, et son bordereau annule l'assiette au taux déclaré puis la redéclare au nouveau
  (`dsn::lignes_regularisees`).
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
  le moteur compte de date à date, depuis le premier jour d'affectation du salarié sur le lieu que le contrat écrit ce jour-là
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
  (`engagement::convenu`). Un contrat fabriqué après
  elles (rare : on ne refait pas un contrat après le bulletin) les imprime avec le reste de la paie, son brut et son net
  compris (Léandre, 29/11/2026 : « au pire oui y aura un nouveau montant ») ; seuls les jours du contrat, qui disent le
  travail convenu, ne les comptent pas. La paie, le bulletin (rectificatif s'il est parti) et la DSN les lisent comme
  les autres. La forme écrite d'une compagnie ne change pas : la clé est dans la donnée livrée.
- **Le régime d'une rubrique livrée** : `soumis`, `imposable` et `conges_spectacles` ne s'écrivent pas sur la rubrique, elle
  nomme son régime (`regimes` de `rubriques-base.json`, `droit::catalogue::RegimeDeRubrique`), dont chaque réponse porte le texte
  qui la dit ; de même la CSG sans abattement. Sans régime, sans texte ou sans fondement, le logiciel ne se fabrique pas. Une
  rubrique que la compagnie crée, ou qu'elle ajuste, dit ses cases elle-même.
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
  (`caisse_conges`), la prime d'ancienneté et les statuts de la DSN le lisent là ; le code
  déclaré ne se lit que pour ce qui se déclare (40.005, l'AEM, la DPAE, l'import), car celui d'un métier `CAT-` est son
  voisin et celui d'un métier créé, sa copie.
  **Une fonction qu'une convention nomme et que la nomenclature de France Travail n'a pas** (l'accordeur, le nacelliste,
  Léandre, 29/11/2026 : « rattachés à un code voisin, information grise ») est au catalogue sous un code qui lui est
  propre (`CAT-` et son nom, `CodeEmploi::propre_au_catalogue` : ni un code de la nomenclature, ni celui d'un métier
  créé) et déclare le code le plus proche, que le logiciel propose et qu'un métier copié change, avec la phrase qui le dit (`FicheDuCatalogue::code_declare`,
  `CodeVoisin`, lu par le même `Metier` : `Metier::code_emploi_ft`) ; sa `note` dit pourquoi ce voisin. La carte d'un
  engagement de ce métier porte cette phrase en information (`Avis::info`, `informations` de la route `mois`).
  **Un code que la table ART a fermé** (sa date de fin, `EmploiFt::fin` : PRO080, le prompteur, fermé le 12/10/2020)
  ne se déclare plus. Il ne reste dans la nomenclature que si un métier du catalogue l'a pour clé : ce métier déclare,
  comme un `CAT-`, le code ouvert le plus proche (TEC680, technicien prompteur), avec sa phrase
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
  (`caisse_conges::intermittent`, `personnel_du_spectacle`), et **un CDD d'usage sur lui se calcule au chômage du droit
  commun, et se dit** (`caisse_conges::emploi_permanent_en_usage` : l'accord du 24/06/2008, art. 3.3.1 et annexe C, et la 3090, annexe 1, art. 4.3).
  Sa copie (un métier créé) n'a pas de code déclaré, jusqu'à ce que `MetierCree::declarer` lui en donne un.
  **Un métier de la compagnie se crée en copiant un métier** (Léandre, 20/11/2026 : « On copie et on modifie ») :
  `metier-cree` copie un métier du catalogue ou déjà créé, le nomme et dit s'il est cadre ; `metier-modifie` change
  ensuite son nom, son féminin, le cadre, et sous « Avancé » l'emploi déclaré, la PCS-ESE, le code France Travail (que
  l'annexe et le statut suivent, `MetierCree::declarer`) et le classement conventionnel ; d'un métier du catalogue, seul le **code Insee** change (la PCS-ESE, même route,
  « Avancé » à côté de sa coche : `emplois::MetiersCrees::codes_insee`, `FicheDuCatalogue::dire_la_pcs`), parce que l'Insee ne nomme
  pas tous les métiers (décision D17). Le métier créé (`droit::emplois::MetierCree`, `config/metiers-crees.json`, lu par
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
  (`clauses::prime_anciennete_possible` ; sur un contrat d'usage, ses contrats ajoutés, `engagement::presence`), ou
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
  mois : l'unité de sa rubrique) dont les heures se saisissent se compare, ramené à l'heure, au minimum horaire ; un
  salaire au mois d'un métier que l'annexe ne fixe qu'au mois (les artistes de la 1285), à ce minimum ramené à l'heure
  (`Convention::au_prix_compare`).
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
  montant que l'annexe fixe à plusieurs métiers se range une fois, dans son tableau, sous l'unité que
  l'en-tête du tableau dit (`annexes.<a>.montants.<unité>`), et chaque métier le reprend de là, ou la part que le texte fixe (`part`)
  (`droit::minima::MontantDuMinimum`, `Convention::montant_du`).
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
  (`conventions/`) et le texte recopié, que la route `convention` surligne (la fabrication du programme le
  retrouve dans l'article, `moteur/fabrication/sources.rs` ; un test, le montant dans le passage,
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
  l'aide dit chaque taux sans en choisir ; un contrat dont la grille ne nomme pas les heures (moins de 6 par semaine) se
  compare au plus bas de ces taux, et sa phrase dit jusqu'où ils vont : `RubriqueDeLAnnexe::hors_de_ses_paliers`),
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
  l'aide, celui du calcul (`droit::contexte::smic_au`, que la grammaire lit dans ses textes,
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
  quels fichiers de données elle nourrit. Tout autre texte que cite une donnée ou une
  page du site se suit d'office, par ce que dit sa citation (`veille::veilles`) : un article de loi, par le relevé des
  codes (`releve::codes::ArticlesSuivis` : aucun article ne se liste) ; une phrase d'une convention, dans un article en
  vigueur de `conventions/` ; une page, en la relisant à son adresse. La section `relectures` ne dit que ce qu'une personne
  sait (`veille::Relecture`) : le jour où elle relit une page qui refuse les robots, ou une édition qu'une autre
  remplacera (`a_relire`, `relu`), et pourquoi un texte ne changera plus (`fige`). Un texte que rien ne suit est refusé par le test `veille`
  de la crate `textes` ; `atelier/site/textes.json` relie chaque bloc des pages du site écrites à la main aux mêmes
  sources, et `veille::pages_du_site` pose leurs mots et leur lien dans la page. Le lien d'une phrase est écrit à côté d'elle, dans la
  règle, et là seulement ; quand un texte n'a pas de page publique, il ouvre notre copie, et `sans_page` dit pourquoi. `textes sources --verifier`
  (`textes/src/sources.rs`) retélécharge et compare ; une source `changee` est à RELIRE
  (`--relever` pose la nouvelle version à côté). Légifrance refuse les
  robots (403) : la copie ne se revérifie pas en ligne, mais la source
  porte un bloc `kali` (IDCC, conteneur, texte) et `textes/src/releve/kali.rs` lit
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
- `textes releve-codes` (`textes/src/releve/codes.rs`)
  — **les articles de loi eux-mêmes**, lus dans la base **LEGI**
  de la DILA (même voie que KALI) plutôt qu'à la main sur Légifrance, qui
  refuse les robots. Tous les textes en un seul passage
  (`textes/src/releve/codes/textes.rs`) : travail, sécurité sociale, collectivités
  territoriales (le versement mobilité), construction, impôts, et les arrêtés
  et la loi que la paie lit. Quatre verbes, sur le dossier des sources :
  - `moissonner` tient à jour l'entrepôt `legi-entrepot/`
    (`textes/src/releve/entrepot_dila.rs`) : la première fois, ou avec
    `--reconstruire`, l'archive globale défile (1,1 Go, en flux, jamais
    écrite sur le disque) puis **chaque livraison quotidienne depuis sa
    date** ; ensuite seules les livraisons nouvelles se téléchargent. Il garde
    chaque article et ses versions, avec leurs dates — le dossier
    `code_en_vigueur` porte aussi les versions périmées —, note au passage
    quel article a changé de version, et depuis quelle livraison, puis écrit
    `releve.json` et `xml/` de chaque texte : la version qui vaut le jour du
    relevé, jamais une version à venir ;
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
    d'heure. Il compare le `BLOC_TEXTUEL` seul, et le dit ;
  - `verifier` fait sonner : chaque dimanche (`.github/workflows/textes.yml`), il lit les livraisons
    parues depuis le relevé, n'écrit rien, et finit en échec si un article relevé a changé, est corrigé,
    va changer, est abrogé ou retiré, en nommant chaque valeur des données, chaque calcul et chaque page
    qui le cite (`codes/sonnerie.rs`). Le relevé neuf l'éteint, et la citation de chaque source se
    vérifie alors dans le texte neuf (`moteur/fabrication/sources.rs`). Il relit ensuite les autres
    textes cités (`textes/src/veille.rs`, ci-dessous).
- `textes releve-conventions` (`textes/src/releve/conventions.rs`) — le texte
  des conventions que cite `sources.json`, tel que le logiciel l'envoie
  (`conventions/<forme>/<IDCC>.json`) : `fichier` (le fabrique depuis la base
  KALI, 180 Mo), `article conventions <IDCC> <numéro>…`, `chercher conventions
  <IDCC> <mot>` (les tableaux en colonnes), `comparer <ancien> <neuf>`.

## Le barème, lu sur un bulletin

Un bulletin d'artiste au cachet de 2026, brut 260,00 €, dans la convention 3090 :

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

**Le SMIC et les plafonds de Sécurité sociale se lisent dans les textes qui les relèvent** (`droit::grammaire::mesures::Relevements` ;
l'annuel et l'horaire se tirent du mensuel par les phrases de CSS D. 242-19). Le module
(`droit/src/plafond.rs`) ne porte que la règle, et
`calcul::plafond_de_l_engagement` en est la seule source : le bas du bulletin,
les bases du calcul, la DSN et le bordereau la suivent. La règle, telle que
le module la dit avec ses textes (`atelier/reference/sources/`) :

- un **artiste** engagé moins de cinq jours calendaires : 12 × le PSS horaire
  par journée de travail de la paie (arrêté du 24/01/1975, art. 3, al. 2) ;
- tout **autre intermittent** (artiste engagé cinq jours ou plus, technicien) :
  le PSS mensuel au prorata des jours calendaires du contrat dans la période de
  la paie, mois par mois, quels que soient les jours travaillés (CSS R. 242-2,
  I, al. 3 ; BOSS § 700 et 740 ; le § 1090 admet de ne compter que
  les jours payés d'un artiste : la compagnie coche `plafond_artiste_jours_payes`) ;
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
d'un ancien logiciel entrent dans le cumul, telles que leurs pièces ou la fiche
les disent (`conges::masse_des_reprises`) ; le chômage, l'AGS et l'Apec ne se régularisent pas.
Une paie corrigée (une saisie d'un mois passé) n'est pas reprise par les
suivantes : la suivante lit ce qu'elle a appliqué et rattrape l'écart. Une
version qui change le calcul ne refait aucune paie validée : elle est écrite, et
ne change qu'en rouvrant son engagement. Revalidée, une paie dont un montant payé,
cotisé ou déclaré change (sans ses avertissements ni sa part abattue) et qui est
partie devient un bulletin rectificatif, si ce qu'il imprime change
(`etats::meme_bulletin`), et une correction due à la DSN suivante, si ce qu'elle
déclare change (`etats::correction_due`), qui déclare la différence sans réécrire la DSN
déposée ; comme l'avenant, chaque envoi ne se compare que sur ce qu'il écrit (`FormeDEngagement::lu_par` : une facture
gardée, une clause du contrat ne sont ni dans la DSN ni sur le bulletin) ; une modalité mal déclarée (le code du métier, le statut) est corrigée au bloc 41 de cette
DSN, même quand aucun montant ne change (cahier technique, § 2.1.2.5.2 ; `declarations::changements_contrat`), et
« Modifier l'engagement » n'annonce une correction que si la DSN la portera (`etats::correction_est_due`) ; sur un contrat parti dont elle change la rémunération (hors des lignes
d'un arrêt), un avenant, si ce qui change se fait signer (`engagement::convenu`).
Une paie dont aucun montant ne change garde ses numéros et s'écrit avec sa part
abattue, sans rectificatif ni correction.

**Un taux du barème s'écrit une fois, avec son texte** : la table `taux` ouvre `bareme.json`, un nom, ses valeurs datées
(le droit change en cours d'année), chacune avec la citation qui la dit :

```json
"chomage_pat": [{"valeur": {"taux": 4.05, "source": {…}}},
                {"depuis": "2025-05-01", "valeur": {"taux": 4, "source": {…}}}]
```

Une ligne du bulletin, une cotisation de la DSN, un statut, une nature ne réécrivent pas le nombre : ils le nomment
(`forme_bareme::TauxDeCotisation`) : `"csg"`, `["csg_non_deductible", "crds"]` (une somme, un seul arrondi),
`{"chacun_au_centime": ["taxe_apprentissage", "solde_taxe_apprentissage"]}` (plusieurs arrondis). Le texte suit le taux
jusqu'au « i » du bulletin (`Rubrique::fondement`). Un nom inconnu, un nombre écrit sur une ligne ne se lisent pas ; un
taux que rien ne nomme arrête la fabrication. Le SMIC, un plafond sont des règles datées de même.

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
quatre plafonds de la paie (`grammaire::Calculs::abattement_de_la_csg`), régularisés sur l'année comme lui : au-dessus, le brut entre entier (`calcul::assiettes`,
sur la part abattue que la paie écrit, `part_abattue_csg`, réparti entre les rubriques au prorata de leur montant).
La taxe sur les salaires reprend l'assiette de la CSG sans la réduction (CGI 231, 1) : l'abattement de cette part lui
est rendu (`documents::taxe_sur_les_salaires`).

**Une ligne du bulletin peut cacher deux cotisations** (`chacun_au_centime`). La ligne
« autres contributions 0,680 % » sur 286,00 € affiche 1,95 € alors que
286 × 0,68 % = 1,9448 → 1,94. Ce sont en réalité deux contributions arrondies
séparément : 0,590 % → 1,69 et 0,090 % → 0,26. Même mécanisme pour la
cotisation prévoyance `059` de la DSN (0,420 + 0,810 ; « Cotisation individuelle Prévoyance-Assurance-Mutuelle », versée à Audiens Santé Prévoyance, P0983).

**Un arrondi est une règle comme une autre** (`socle::arrondi::Arrondi`) : le texte le dit, ou ses exemples le montrent
(`Lecteur::arrondi_montre` : le seul sens qui rend tous ses exemples). Sans texte, une valeur garde ses décimales jusqu'à la somme payée, au
centime. **Tous les arrondis au centime sont au demi supérieur** : `eur`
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
bornées à `mesures::JourSansHoraire` × jours) : la valeur que ces DSN montrent. Un artiste n'a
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
du mois (la circulaire Unédic 2018-04 compte ainsi les heures d'un artiste aussi) ; et les heures et les cachets d'un
artiste ensemble, la conversion de 28 cachets (même circulaire, fiche 1, 2.1.2.2) : l'annexe de chaque ligne
(`Declare::annexe`) le dit. Une ligne d'heures de travail dont l'annexe ne se dit pas (une paie ou un contrat importé
d'une compagnie sans métier, une paie des pièces d'un intermittent qui ne dit ni artiste ni technicien) prend la seule
annexe que disent les autres lignes de la personne ; s'il n'y en a pas une seule, elle ne compte pas tant qu'elle
n'est pas dite, et se demande (Léandre, 01/12/2026 : rien ne se devine ; `engagement::cumul::Passe::engagements`, ses
phrases dans les notes du salarié à la route `droits` ; `accueil::droits_des_pieces`, dans `non_lues`). Quand la
limite des heures d'un mois en retranche, elle se prend d'abord sur les heures qui ne sont pas d'artiste
(`MoisCompte::heures_d_artiste_retenues`) : c'est une INFÉRENCE, aucun texte déposé ne disant lesquelles ; elle fait le
compte le plus bas, un plancher. Un mois que la période de référence ne couvre qu'en partie a ses limites proratisées (divisées par 20,8,
fois ses jours dans la période, sans arrondi).
Une ligne se rattache au mois de sa fin. Les employeurs d'un mois se lisent sur ses lignes
(`EmployeurDeLaLigne`) : les pièces d'un intermittent disent chacune le sien, et seuls deux Siren distincts font
plusieurs employeurs sûrs (une raison sociale peut nommer un Siren du mois) ; une compagnie ne connaît que ses paies,
et ne sait pas si le mois en a eu d'autres (`EmployeursDuMois::NonDits`) : seule la limite d'un employeur est sûre, et
se compte, la note disant la limite majorée. Ce qui dépasse se dit mois par mois dans les notes des droits
(`archives::comptes_de_la_position`). Ces lignes, c'est l'engagement qui les lit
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
leur mois. La position des droits (`routes/src/archives.rs`) lit la même chose.

**Les droits d'un intermittent, sans compagnie** (`droits-des-pieces`, une route de l'installation,
`routes/src/accueil/droits_des_pieces.rs`) : la personne pose les pièces de tous ses employeurs (bulletins, AEM en PDF
ou déposées, certificats Congés Spectacles) dans `mes-pieces/` de l'installation ; les lecteurs de l'import les lisent, par NIR, et le registre de
l'import (`import::attestes::Registre::vide`, un par employeur : deux employeurs ne font jamais un contrat) ne garde
chaque contrat qu'une fois, et deux bulletins qui impriment deux numéros y sont deux paies,
même aux mêmes dates (`import::attestes::Atteste::d_un_autre_bulletin`) ; la charge peut y ajouter des contrats prévus, qui se comptent pareil et ne s'écrivent pas
(une ligne prévue ne dit que sa fin : une ligne déclarée, `droit::cumul::Declare`, se situe par sa fin ; sa nature,
`NatureDUneLigne`, dit si ses heures sont d'artiste, de technicien, d'enseignement ou de formation). La formation compte pour les 507 heures, pas pour le
montant, dans la limite de 338 heures enseignement compris (annexes VIII et X, art. 3 §1 :
`Declare::heures_formation`, `Position::heures_formation_retenues`, le plafond, `allocation::HeuresDeFormation`) ;
une paie d'une compagnie n'en porte pas.
Le compte est un seul, `droit::allocation::affiliation_des_droits` : celui de la route `droits` d'une compagnie (par
`droit::cumul::position_droits`), de la colonne « Droits » du bulletin, et de celle-ci ; il se dit par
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
(art. 14 et 16), chaque paie sous sa limite (art. 11 §3 : quatre plafonds de la Sécurité sociale
pour un mois entier, par jour sinon, `Allocation::limite_des_paies` ; une ligne prévue, qui ne dit que sa fin, compte entière). Une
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
qu'elle touche. Le formulaire de l'AEM se lit de même sur une image
(`import::aem_lu::lire_sur_image`), chaque valeur par l'intitulé qui la porte, et entre comme une AEM lue par son texte
(`aem_lu::Aem`) ; un PDF dont le texte ne fait lire aucune pièce (une AEM imprimée dont seules les valeurs sont du
texte) se lit sur son image, comme un scan (Léandre, 04/12/2026). L'AER Cinéma Spectacle se lit par les cases de son
formulaire (`import::aem_lu::lire_un_formulaire`, dont le cadre 4 est lu par `documents::aer::lire_quantites`, le lecteur qui la
vérifie avant de la signer) : chaque période entre comme une AEM lue par son texte, et son emploi, quand il nomme un
métier du catalogue, dit artiste ou technicien (Léandre, 05/12/2026). Le feuillet du GUSO, la déclaration unique d'un
employeur occasionnel, se lit de même par ses cases et entre au même rang, pour son contrat entier. La route dit ce qu'elle en prend, ce qui reste à vérifier, chaque valeur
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
bilan : le salaire brut de l'année plus le chômage avec ce travail, et ce total de plus que sans travailler, puis de plus que sans le chômage. L'article 30 n'est que dans `allocation-intermittents.json`.
La route rend son écran bloc par bloc, dans l'ordre où il se lit (`ecran`, des `BlocDesDroits` ; la maquette de
Léandre, 04/12/2026) : ce qu'on cherche (`CeQuOnCherche` : le chômage, ou l'indemnité d'un arrêt maladie ou d'un congé
maternité ; Léandre, 26/12/2026), chacun son calcul et ses blocs ; la réponse, la même boîte dès l'ouverture, et le calcul
dans son « i » ; le tableau des paies où les lignes prévues se
saisissent, la date anniversaire sous lui ; le dépôt ; les pièces, une ligne chacune ; puis « Avancé » (`AvanceDit`),
replié, qui range l'allocation visée, l'année de chômage, les dates d'embauche et ce que dit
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
nature, et un engagement en choisit un (sa case `modele_contrat`). **Un spécial est une fiche**, comme un salarié ou un
spectacle : `modeles-contrat` les liste (la recherche, « + un modèle », leurs archives), `modele-contrat` rend la fiche
d'un modèle (son nom, « Par défaut », les paragraphes de son contrat et de son avenant en rangées, chacun son titre et
son texte, une ligne par alinéa, et les listes de ce qui s'y insère, `a_inserer`), et une seule route l'écrit,
`ecrire-modele-contrat` ; un paragraphe de la base se lit. Le texte enregistré passe par le vérificateur de sa partie
(`documents::contrat_ecrit::manques`, `manques_de_l_avenant`), qui dit, article par article, le champ inconnu, la
condition fausse ou la mention exigée qui manque : s'il laissait le modèle faux, rien ne s'écrit. Un spécial archivé
(`archives`) ne s'offre plus, et l'engagement qui l'avait choisi le garde ; s'il était le défaut, la base le redevient.
Un spécial supprimé garde son id dans `supprimes` : un id ne sert qu'une fois,
et l'engagement qui l'avait choisi suit le défaut de sa nature. **Une seule façon de personnaliser** : la compagnie
écrit ses clauses dans un paragraphe de son spécial ; celles d'un engagement (sa case `clauses_particulieres`) ne
s'impriment que par un alinéa `[si contrat.clauses_particulieres]`, que le vérificateur exige de tout modèle comme une
mention : elles ne se perdent jamais en silence. L'aperçu fait le contrat ou l'avenant d'un modèle, rempli avec un
engagement de la compagnie (l'avenant cite le premier article du contrat sans le changer). **Un contrat parti garde son texte** : au
départ, son contrat et son avenant se figent sous une empreinte (`gabarits/contrats/partis/`), que la ligne du journal
note (`ContratParti::modele`) ; le refaire ou lui faire un avenant relit ces textes-là ; l'avenant d'un contrat signé
ailleurs suit le modèle que son engagement suit (`routes::modeles_contrat`).

## L'import : le passé d'une compagnie

Une compagnie qui arrive d'un autre logiciel met tout ce qu'elle a dans sa boîte aux lettres `import/` (DSN, AEM,
bulletins en PDF, zip, doublons) ; l'import en tire ses fiches et ses **engagements importés**
(`import/src/`, routes `importation-apercu`, `importer`, `importation-etat`). `importation-apercu` range
d'abord dans cette boîte les fichiers qu'on lui donne (`pieces`), puis dit ce qui sera importé, avec « Importer » ;
`importer` la lit, sans charge (`routes::import::boite_d_import`, qui la crée vide si elle manque).

- **Le tri** (`import/tri.rs`) : chaque fichier reçoit une sorte, par son contenu, jamais par son nom (`dsn`, `aem`,
  `pdf_texte`, `pdf_sans_texte`, `archive`…). Une DSN d'une autre entreprise que la compagnie n'est pas lue. Quand
  les pièces portent plusieurs entreprises et que ni la fiche Employeur ni une seule DSN ne dit laquelle est la
  compagnie (`import::dsn_aem::siren_de_reference`), c'est à elle de le dire, pas un défaut de lecture : le geste
  « Importer » le lui demande, une case à choisir parmi les entreprises des pièces, l'`EntrepriseChoisie`. Elle fait la référence de l'import, comme
  l'aurait fait une seule entreprise : l'import écrit la fiche Employeur avec le reste, et les pièces des autres sont
  « autre entreprise ». Sans réponse, `importer` refuse en nommant les entreprises et n'écrit rien ; l'aperçu les montre
  qui attendent (`entreprise_a_dire`), sans incident. La question ne se pose plus dès que la
  fiche Employeur dit son Siren.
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
  (`DeductionDesProfessions::au_taux`), quand elle est seule, que la compagnie valide ou corrige ; un taux que plusieurs
  professions partagent (la catégorie 25 % : dramatique, lyrique, chorégraphique) ne choisit rien, et la phrase les
  nomme. Une paie dont le bulletin imprime un abattement ne se compare qu'une fois la profession dite sur la fiche
  (`SorteDeNonComparaison::CaseDeLaCompagnie`) : le calcul de la déduction lit plus que son taux (la profession, pour
  les frais que l'annexe 2 de l'arrêté laisse hors de l'assiette, l'option de la compagnie et l'accord du salarié).
- **L'aperçu n'écrit rien dans la compagnie** ; `importer` écrit ce qu'il annonce (`importation/ecrite.rs`) : les fiches à créer, par le même
  chemin que l'écran (`routes::fiches::ecrire_fiche`) ; dans une fiche qui existe, seulement ce qui y est vide ou
  « A COMPLETER » (`importation/completer.rs`), le reste étant signalé (`ecarts`), jamais appliqué ; les engagements
  importés, chacun dans `engagements/AAAA-MM.json`, le fichier du mois où il commence (le contrat qu'une AEM ou un
  bulletin atteste, et ce qui a été versé, mois par mois) ; la copie de chaque pièce reprise dans
  `historique/bulletins/`, nommée par son empreinte (rien de personnel dans un nom). Un import se rejoue sans dommage,
  et c'est **le seul chemin**, avant comme après une première reprise : on dépose une pièce, on importe, seul le neuf
  est repris.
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
  DSN pourrait donner se dit à part, au seul endroit que la page lit (l'écran de `pour-demarrer` : `ParUneDsn`), sous la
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
  que ce qu'elle tait (le bulletin du mois d'un permanent remplace ce qu'il imprime). Quand le bulletin compte autrement,
  il est gardé à côté (`ActiviteDuBulletin`), la page dit lequel est retenu et la compagnie peut prendre l'autre
  (`importation-activite`). Sans DSN, le contrat qu'une pièce atteste dit l'activité quand il tient dans le mois ; sinon, le bulletin du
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
  importée passe dans le moteur deux fois. **Chaque ligne du bulletin, seule, toujours** (`engagement/src/
  lignes_imprimees.rs`) : sa base, son taux et son montant se tiennent-ils, et son taux est-il un de ceux que le barème
  connaît pour cette cotisation à cette période (`droit::taux_connus`) ou une différence du glossaire
  (`ecarts-connus-base.json`) ? **Toute la paie ensuite, quand elle se refait** (`engagement/src/ecarts.rs`) : elle se
  compare à ce que le moteur aurait calculé de la même saisie, avec les barèmes et la configuration à la date de la
  période, et dit ce qu'une ligne seule ne dit pas. Chaque différence part une fois (`une_fois`). Les bulletins déposés
  sur la page des droits passent par la même lecture des lignes (`d_un_bulletin`), sans rien en dire à la personne. Rien ne change dans l'engagement importé. Les écarts partent chez l'éditeur comme un incident de
  fonctionnement (nature `logiciel`, `ecarts_import`, un incident par sorte d'écart ; son genre ne nomme que la cause,
  des codes du logiciel : la cotisation, la grandeur et le logiciel d'un écart, la sorte de raison d'une paie qui ne se
  refait pas, `SorteDeNonComparaison`, pour que le serveur range une cause sous un seul ticket ; une sorte a un seul
  comportement : la paie se compare de nouveau à chaque ouverture, sauf quand ce sont les pièces qui ne refont pas la
  saisie, `SorteDeNonComparaison::se_recompare`, `Comparaison::a_refaire` ; une paie qui ne se refait pas faute d'une case que
  la compagnie remplira (l'effectif, le taux AT/MP, une case d'une fiche, la fiche d'un spectacle), ou faute de pièces,
  ne part pas : ses lignes sont déjà lues, `SorteDeNonComparaison::dite_a_l_editeur` ; ce qui distingue deux
  rapports d'une cause est dans leur détail, signé ; la différence d'une paie part une fois, et le registre
  `journal/ecarts-import-notes.json` garde ce qui est parti, `import::ecarts::Deja`), sans rien afficher ni demander :
  ils ne désignent personne (ni nom, NIR, naissance, adresse, ni salaire ou montant d'une paie ; seulement la
  cotisation et ses libellés, le mois, l'IDCC et l'annexe, l'organisation patronale, la nature et le statut, d'où vient
  le taux AT/MP, le logiciel reconnu, les deux taux et l'écart relatif), et le texte passe quand même par le
  caviardage. Une paie se compare une fois. Un des trois registres (les paies comparées, les rapports notés, les
  écarts connus) qui ne se lit pas est un registre dont on ne sait rien, pas un registre vide (`import::ecarts::
  RegistreLu`) : il ne ferme rien, ne se réécrit pas, un incident le dit une fois par ouverture ; illisible, le
  premier ne dit d'aucune paie qu'elle est comparée, le second d'aucun rapport qu'il est noté, et la carte d'une paie
  importée dit en mots que l'explication de ses écarts connus ne se lit pas. Les écarts connus se gardent dès qu'ils
  sont constatés, la paie fût-elle comparée avec l'effectif seulement proposé ; ils se rangent par paie (son
  empreinte), et chaque comparaison remplace ceux de sa paie (aucun, si elle n'en constate plus) : la carte montre ceux
  de la dernière ; une paie qui ne se refait pas garde ceux de ses lignes. **Le glossaire des différences** (`ecarts-connus-base.json`,
  `droit::ecarts_connus`, `engagement::ecarts_connus` ; Léandre, 23/11/2026 : « on ne relève plus les défauts déjà relevés ») : un taux qu'un
  ancien logiciel a appliqué autrement que le texte, déjà relevé ; le taux du texte est celui que le barème nomme. Une part qui retombe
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
  (`moteur-atelier remplir-bulletins`, par `engagement::ecarts::calculee`, le même chemin), au taux AT/MP de la
  compagnie (celui que la DSN reprise déclare).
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
signalement (`droit/src/norme_dsn.rs`, `declarations/src/norme.rs`). Chaque
version a ses tables d'usages et de formats ; `usages` et `formats` prennent
celles de la version que le fichier porte (`S10.G00.00.006`), et le fichier en
fabrication décide par elles des rubriques qu'une version a retirées (`06.003`,
`11.002` en P27V01) ou ajoutées (`Fichier::norme`, `Norme::admet`). Les
tables P27V01 sont relevées des classeurs 2027.1.2 de net-entreprises (fiches
3357 et 3358) par `moteur-atelier extraire usages` et `moteur-atelier extraire formats` (`atelier/src/extraire/`).
La part patronale de la CET se déclare en `146` en P26V01 et en `148` en P27V01,
sous la base 78 du `131` qui la porte (type 23 d'un intermittent, cadre ou non ; 03, avec la tranche 2, d'un permanent : la CET
« entièrement sous l'assiette déplafonnée »), à l'Urssaf (fiche net-entreprises 2556 ;
`cet_patronale` de la donnée). Le code APE de la fiche Employeur se
saisit en NAF rév. 2 ou en NAF 2025 (`logiciel/donnees/naf-base.json`, relevé
de l'INSEE) ; aucune déclaration ne le refuse (la norme P27V01 ne porte plus le code APE), et la fiche signale un
code NAF rév. 2 à partir de décembre 2026, avec la page de l'Insee où lire le nouveau, sans le déduire de l'ancien
(`droit::naf::a_changer`).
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
s'arrête la veille à minuit (`Echeance::veille`). Le dépôt initial « peut être émis jusqu'à 1 mois à l'avance et 3 mois
en retard » (même §) : **la fenêtre de dépôt** (`Echeance::fenetre`, `FenetreDeDepot`) dit au jour du moteur si la DSN ne se
dépose pas encore (gris), se dépose dans les temps (bleu), se dépose en retard (orange) ou ne se dépose plus (gris, sans
geste) ; le tableau du mois, l'Historique, l'échéancier, les rappels et la fabrication la lisent, et rien d'autre. Une DSN
qui ne se dépose plus ne se réclame plus, et ne porte plus les corrections d'un autre mois. Les textes et le raisonnement :
`atelier/reference/sources/echeances-dsn/` (`RAPPORT-20261015.md`, le calendrier de net-entreprises : samedi
05/12/2026 → lundi 07/12, dimanche 15/11/2026 → lundi 16/11).

Trois **inférences** sur l'échéance, écrites dans le module et rendues dans le champ `inference` des réponses : « non ouvré » se lit
sur le calendrier du point de dépôt (samedi, dimanche, les onze fêtes légales de `feries::feries`), jamais sur les
fériés chômés de la compagnie (`feries::chomes`) ; « jour ouvrable suivant » se lit « premier jour ouvré » (un vendredi
férié reporte au lundi, aucune pièce officielle ne montre ce cas) ; la veille de l'annule-et-remplace est celle de
l'échéance reportée.

Tout ce qui parle de la date limite de dépôt passe par lui : l'état du mois et l'annule-et-remplace
(`Moteur::limite`), les régularisations, le bilan des mois, l'échéancier, les rappels, le mois
hors délai, l'horloge des compagnies fictives, et la date butoir d'un **signalement d'arrêt subrogé** (R. 133-14, II :
avec la DSN du mois de l'événement, donc avec son report). Les routes la disent en clair (`quand_dit`). **Une seule date n'en dépend pas** : la date de paiement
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
grille de l'article 204 H du CGI qui s'applique (`droit/src/pas.rs`), que le moteur
lit dans l'article (`vocabulaire.json`, `mesures.prelevement_sans_taux_transmis`).

Un salarié sans NIR, identifié par son seul NTT, a été déposé en test :
**0 anomalie bloquante, 0 non bloquante**, certificat de conformité délivré.

### Le montant Urssaf : un calcul

Le bordereau Urssaf d'une DSN (22.005, recopié en 20.005) est la somme de ses
lignes 23, chacune valorisée au taux de la table des CTP de l'Urssaf pour la
période (plafonné pour le qualifiant 921, déplafonné pour le 920, le taux AT
arrondi à part, les réductions de format F en déduction), arrondie à l'euro
ligne par ligne : `documents/src/bordereau.rs`, table
`atelier/reference/sources/urssaf-codes-types-personnel-20261221.csv`.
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
Un contrat **sous** le minimum de branche se calcule tel qu'il est dit, et la paie le dit (`Pile::sous_un_minimum`).

Et ce qui ne se devine pas se demande : la prévoyance d'un **non cadre**
s'ouvre après un an d'ancienneté **dans la branche**, pas dans l'entreprise.
Quand le salarié a moins d'un an chez nous et que sa fiche ne dit rien, le
moteur refuse et réclame `prevoyance_branche_depuis` — supposer qu'il vient de
la branche ferait cotiser pour rien, supposer le contraire laisserait un
salarié découvert pendant un an.

Le catalogue porte **dix** conventions : 1285, 1790, 1922, 2121, 2412, 2642, 3090, 3097, 3241 et 3252. Une convention
qui n'y est pas refuse, en disant quoi relever (`prevoyance::regime`, dans `droit/src/bareme/prevoyance.rs`). Chaque taux
y porte la phrase de son texte, avec la part de l'employeur et la date (`TauxDePrevoyance`, `TauxDeSante`) ; une date que
le texte ne dit pas se lit dans l'en-tête de l'article (`ArticleDeLaConvention::en_tete`). La **1285 (CCNEAC)**, le secteur
subventionné, y porte — non cadres 0,95 % T1,
cadres 1,50 % T1 + 0,81 % T2, 100 % patronal, dus dès l'embauche (art.
XII.2.1.2 et XII.2.1.5), la tranche 2 allant du plafond à **quatre**
plafonds. Le texte se lit dans la **base KALI de la DILA** (open data,
sans compte, là où Légifrance refuse les robots) : la base complète, puis
toutes ses livraisons quotidiennes jusqu'à la veille, pour lire la version
**en vigueur** de chaque article. Elle porte aussi la **santé** des
permanents, qui est un taux de la convention et non un contrat à niveaux :
0,81 % du PMSS depuis le 1er janvier 2026 (XII.2.1.10), la moitié au moins à l'employeur
(L911-7) — `droit::bareme::prevoyance::sante_conventionnelle`.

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
tranches de l'année chez la compagnie sous le plafond annuel (`Pss::annuel`), calculées par le même
chemin qu'une paie qui se régularise (`droit::plafond::tranches_sous_le_plafond_annuel`) sur ses paies d'intermittent
validées des mois d'avant (`conges::retraite_des_mois_anterieurs` ; une paie reprise d'un ancien logiciel y entre
par la case de sa fiche, « Cumuls de l'année à la reprise », quand elle est remplie), et les contrats précédents du mois. Le plafond de la Sécurité sociale de ses
paies se régularise à part, sur la somme de leurs plafonds, celui d'un technicien seulement (`droit::plafond::se_regularise`). Sous le plafond annuel, la tranche 1 de chaque rubrique est son brut : rien ne change.
Le 131 de sa tranche 1 (sa ligne `retraite_t1`) se déclare sous la base 43, `t1_annuelle` ; celui de sa tranche 2 et
de sa CET (`retraite_t2`, `cet`) sous la base 23. Seule la paie dont le barème pose `retraite_t1` sur `t1_annuelle`
écrit les tranches de l'année : un cadre intermittent retire la tranche 2 et la CET de l'année
(`par_categorie.cadre.rubriques_retirees`) et cotise sur ses tranches journalières, limitées depuis 2026 au plafond mensuel
pour le mois civil (`plafond_du_mois_d_un_intermittent`) ; un permanent les retire de même (`par_nature.permanent`).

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
| plafond de Sécurité sociale | par paie : 12 × le PSS horaire par journée pour un artiste engagé moins de cinq jours, sinon le PSS au prorata des jours calendaires du contrat dans la paie, ou des seuls jours payés d'un artiste si la compagnie coche la case (`plafond.rs`) ; pas de régularisation | la période de paie (R. 242-2), proratisé à la quotité d'un temps partiel sauf renonciation de l'établissement (`40.084` en P27V01) ; régularisé sur l'année civile, sauf un artiste |
| chômage | 9,75 / 2,40 dans la limite de quatre plafonds, recouvré par **France Travail** | 4,00 + AGS 0,25 dans la limite de quatre plafonds de la période, recouvré par l'**Urssaf** (CTP 772, 937) |
| retraite complémentaire | taux Audiens, tranches **journalières** | droit commun, tranches **mensuelles** |
| formation professionnelle | 2,00 % (CTP 983) | 0,55 % (CTP 959) |
| mutuelle santé | aucune | **obligatoire** (ANI, art. L911-7) |
| fin du contrat | contrat du spectacle à son terme (031) : DSN mensuelle, circuit dérogatoire 62.017 = 01, même commencé un mois d'avant ; un FCTU si le salarié le demande. Rompu avant son terme (036, 037, 084…) : 62.017 = 02 et **signalement nature 07**, sous cinq jours ouvrés (CCH-12, fiche 2062 ; `Nature::signalement_fctu`) | **signalement nature 07** (FCTU), sous cinq jours ouvrés |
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

**Le socle est une seule suite de valeurs datées, sans année.** Chaque règle de `bareme.json` est une liste
`{depuis, valeur}` (ou `{source, valeur}`, quand la source est datée), la plus ancienne d'abord ; la première vaut depuis le début de nos données (`debut`), et chaque
`depuis` qui suit se lit dans le texte de sa valeur, comme elle (`datee::regle`) ; une valeur vaut de son `depuis` jusqu'au `depuis` suivant de la
même case (une `valeur` nulle finit la case). Les tableaux de lignes (`rubriques_bulletin`,
`cotisations_dsn`, les sections d'un statut, d'une nature) ne se datent pas : une ligne qui ne vaut pas toujours nomme ce
qui la fait valoir, un taux ou un seuil de SMIC, qui porte déjà sa date et son texte (`forme_bareme::vigueur` :
`{"tant_que_vaut": {"taux": "sante_travail_tranche_a"}, "ligne": {…}}`, ou `tant_que_ne_vaut_pas`). Lu à un jour (`forme_bareme::lire_le_socle`), chaque case donne sa valeur de ce
jour ; les `depuis` font les époques (`EpoquesDuBareme`). Une case facultative qui n'a pas encore de valeur ce jour-là
est vide ; une case exigée sans valeur fait refuser, ce jour-là, le calcul qui lit le barème (`SansValeur`). La clé `socle` d'une surcouche écrite avant se lit
et ne dit rien.

**Trois étages, et le deuxième est une bifurcation.** Le corps du socle porte
le droit commun (Urssaf, Agirc-Arrco, CSG, plafond, SMIC) **et** ce qui vaut
pour tout le spectacle : Congés Spectacles 15,50 % (la même caisse pour la
3090 et la 1285), chômage 9,75 / 2,40 des annexes 8 et 10, prévoyance des
intermittents **non cadres** (0,12 / 1,11 en 2026 — identique dans les deux
conventions), formation 2,00 %, Thalie Santé 0,42 % en 2026. Ce qu'une **convention**
change est dans sa couche : la cotisation conventionnelle (CASC-SVP 0,50 %
pour la 3090, **FNAS 1,45 %** pour la CCNEAC) et la prévoyance des
intermittents **cadres** (1,69 interbranche, **2,14** en CCNEAC, plus 0,95 en
tranche B). C'est `idcc` de la fiche Employeur qui choisit — pas le code.

**Une convention sans couche fait refuser le moteur**, et c'est le point :
payer un salarié d'une autre branche avec la CASC-SVP de la 3090 — une
cotisation qu'il ne doit pas, un FNAS qu'il doit et qui manque — ne se
verrait sur aucun bulletin.

**Ce qu'une couche peut porter en plus de rubriques à fondre** :

- `contributions_conventionnelles` : des rubriques posées par
  `droit::bareme::bareme_convention` **après** le statut et la nature du contrat,
  donc pour tout le monde — la section `technicien` du socle recopie la
  CASC-SVP de la 3090 dans son `ccn`, et le FNAS doit la remplacer là aussi.
  Comme toute ligne du barème, chacune nomme ses taux, qui sont dans la table `taux`.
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
{"annee": 2026,
 "rubriques": {"autres_2": {"taux_pat": 0.35}}}
```

Une liste de **valeurs** (les paliers du SMIC, les composants d'une
cotisation), elle, se remplace en entier.

**Le taux AT/MP se lit dans la configuration** : la fiche Employeur (`taux_atmp`, datée comme toute la configuration)
pour le siège, la ligne de chaque autre établissement (`etablissements[].taux_atmp`) ; `droit::contexte` le pose sur la
pile, la surcouche ne le porte pas. Chaque ligne de la case dit le code, le taux, la date à partir de laquelle il vaut
et d'où il vient (l'import, la notification reçue, la saisie, le taux collectif de l'arrêté pour un risque « TC », inscrit
à l'ouverture : `routes::atmp`) ; la paie ne lit qu'elle (`droit::bareme::taux_atmp_applique`) : tant que
la CARSAT n'a pas notifié celui de l'année, celui de l'année d'avant continue, et le logiciel le dit. La ligne du socle
ne dit que lequel elle prend (`RempliPar` : le taux entier, ou au tarif d'un artiste) ; la part qu'un artiste en paie
n'est écrite que dans les règles, avec son arrêté et son arrondi (`regles::Regles::au_tarif_d_un_artiste`), et `droit::bareme::bareme_atmp` l'applique.

**Trois valeurs du socle supposent une entreprise de moins de onze
salariés** : le FNAL à 0,10 % (0,50 % à partir de 50), la formation
professionnelle des permanents à 0,55 % (1,00 % à partir de 11), et le
paramètre de la réduction générale, qui dépend de ce FNAL (`Pile::fnal`). Au-delà de chaque seuil, le socle porte aussi la valeur due,
avec son texte (`seuils_effectif[].au_dela`, `droit::forme_bareme::AuDelaDuSeuil`).

### L'effectif et ses seuils

**Ce que l'effectif change est écrit pour être LU** : la
section `seuils_effectif` du socle dit, pour chaque seuil, ce qu'il change (formation des permanents à onze salariés ;
FNAL, son assiette, son bloc 78 à cinquante, et avec lui le paramètre de la réduction générale) : la valeur sous le seuil (`effets`) et celle au-delà
(`au_dela`), écrite comme une surcouche l'écrit et fondue par le même chemin (`contexte::fondre_les_modifications`).
Les CTP du bordereau qui changent avec eux (959 et 971, 332 et 236) se choisissent par l'effectif (`sous`,
`au_dela_de` de `organismes-base.json`), et l'échéance de la DSN aussi.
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
Audiens (version 139) porte les permanents : la **santé** (un taux du PMSS par niveau et par personne couverte, `mesures.sante_des_permanents`, que la grammaire lit) et la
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
non en montant négatif (guide § 8.2, schéma ; `reduction_generale.ctp_regularisation`
du barème). Un mois qui porte un
permanent sans aucun CTP marqué `"nature": "permanent"` **refuse** : le
bordereau est un ordre de prélèvement.

Le CTP 983 de l'intermittent est conditionnel (`"nature": "intermittent"`) ;
les compléments abattus 432 et 636 ne portent que le brut des **artistes**
(`"statut": "artiste"`), et un technicien intermittent relève des compléments au
taux plein 430 et 635 (`"statut": "technicien"` : « Les
techniciens ne sont pas concernés » par les taux réduits, page Urssaf déposée dans
`atelier/reference/sources/urssaf-taux-reduits-artistes/`). Une ligne de
`ctp_urssaf` peut dépendre de l'effectif (`au_dela_de`, `sous`, lus
par `dsn::Seuils` dans `config/effectifs.json`) : le FNAL des artistes passe du 334
plafonné au 316 « totalité » à cinquante salariés. L'assiette de la taxe d'apprentissage se
compose — brut majoré de 10 % pour les intermittents, brut nu pour les
permanents, un seul CTP 992.

### Ce que la loi doit à un permanent

`logiciel/donnees/permanents-base.json` désigne les phrases ; `droit::grammaire::mesures` les lit (`conges.rs`,
`heures_en_plus.rs`, `maintien.rs`, `precarite.rs`, `preavis.rs`, `fin_de_contrat.rs`, `suspensions.rs`,
`indemnites_journalieres.rs`) ; `droit/src/permanents.rs` calcule ; les routes
(`routes/src/imprevus.rs`)
décident. Les articles sont relevés et datés dans
`atelier/reference/sources/code-du-travail/`.

- **congés payés** : 2,5 jours ouvrables par mois, 30 au plus (L3141-3), quatre semaines
  de service valant un mois sur la période entière (L3141-4, `CongesGagnes`) ;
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
  plus. Un CDI **continue le CDD** qui le précède quand sa carte le dit
  (« Suite du CDD ») ou, vide, quand moins de trois mois les séparent
  (`droit::regles::SuiteDUnCdd`, `solde::cdd_poursuivi`) : l'indemnité de
  fin de contrat, les congés et l'ancienneté suivent ensemble. Son
  ancienneté ajoute celle du CDD, sans le temps qui les sépare (L1243-11,
  `debut_du_service`) ; ce que la dernière paie du CDD a déjà payé quand le
  CDI se valide reste payé. Un mois du contrat sans paie connue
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
  n'existe pas. Un montant **supra-légal** se
  partage (plus bas) ;
- **les trois autres fins d'un CDI** — et c'est le
  **motif de rupture** qui choisit, jamais la ressemblance :
  - **rupture conventionnelle** (motif 043) : son indemnité spécifique ne
    peut pas être inférieure à celle du licenciement (L1237-13), et c'est
    tout ce que la loi dit — le montant est celui de la **convention
    signée**, il se saisit entier, dans la case « Indemnité de rupture ». Le moteur calcule le plancher, avertit en dessous,
    partage le montant, et **n'écrit rien** tant qu'il n'est pas dit. Pas de préavis :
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
  articles se relèvent avec le code du travail (`textes releve-codes`). Il en sort trois choses :
  - l'indemnité **légale** de licenciement et celle de mise à la retraite ne
    sont **ni soumises ni imposables** (80 duodecies 3° b et 4° b, qui
    exonèrent « le montant prévu […] par la loi ») ;
  - ce qu'une compagnie verse **au-delà** s'écrit sur ses propres lignes
    (`solde::partager`) : exonéré d'impôt et de cotisations jusqu'à la moitié de l'indemnité ou deux fois le
    brut de l'année d'avant (3° a), il paie la CSG et la CRDS sans abattement ; le reste cotise comme un salaire.
    Au-delà de deux plafonds annuels, la part que l'impôt exonère encore cotise sans s'imposer ; au-delà de dix,
    l'indemnité cotise entière. La DSN en fait un seul 022, et sa part exonérée d'impôt en 055 ;
  - l'indemnité de **départ volontaire** à la retraite, hors plan de
    sauvegarde de l'emploi, n'est dans aucune exonération : elle est
    **imposable, donc soumise**, et se traite comme un salaire. C'est la
    seule des quatre ;
  - celle de **rupture conventionnelle** dépend d'un fait du *salarié* :
    l'exonération d'impôt du 6° ne joue que s'il **n'est pas en droit de
    bénéficier d'une pension**. S'il l'est, elle est imposable — et reste
    hors cotisations (L242-1 II 7°, second alinéa, « y compris lorsqu'elles
    sont imposables »). D'où **deux rubriques** pour une seule indemnité.
    Avant huit mois d'ancienneté, aucun licenciement n'en donnerait : la moitié, ou deux fois le brut de l'année
    d'avant, est exonérée, et le reste cotise, même dû (BOSS, Indemnités de rupture, § 1010 à 1030).

  La **contribution de l'employeur** (40 %, 30 % avant 2026) sur la part d'une rupture conventionnelle ou d'une mise à la
  retraite qui ne cotise pas (L137-12) est dans le barème (`contribution_de_rupture`) : une ligne du bulletin
  (`calcul::rupture`), la cotisation 093 sous la base 03 et le CTP 719.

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
    pas de mutuelle sur le bulletin, et la DSN garde l'affiliation à la santé, à cotisation nulle (FAQ DSN des
    organismes complémentaires, § 1.2) ; ailleurs, la fiche Employeur dit ce que fait le contrat de santé,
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
  le tout imputé sur douze mois glissants. Une convention qui maintient dit sa
  propre période (`JoursDejaIndemnises`), et peut couvrir la maternité et
  l'adoption ; la loi garde le salaire entier au deuil d'un enfant (L3142-2). Le
  plus favorable des deux textes se paie, arrêt par arrêt. Le moteur rend le **brut avant
  déduction** : les indemnités journalières viennent de la caisse et se
  saisissent (D1226-5) ;
- **certificat de travail** (L1234-19, D1234-6) et **reçu pour solde de tout
  compte** (L1234-20, D1234-7, D1234-8) : produits par
  `routes/src/imprevus.rs`, leur texte en donnée dans `logiciel/donnees/modeles/*.modele` (ou le modèle propre de la compagnie, `disque::fichiers::modele_de`).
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

**Un contrat d'usage du spectacle arrivé à son terme (031) n'a pas besoin de FCTU**,
qu'il tienne dans une seule DSN ou qu'il ait commencé un mois d'avant : sa fin part
dans la **DSN mensuelle** avec le circuit dérogatoire `S21.G00.62.017 = '01'` — une
rubrique justement **interdite** dans un FCTU. Pour un contrat à cheval, deux textes
officiels se contredisent : le cahier technique (62.017, § 2.5.3) et la fiche 2062
réservent la dérogation au contrat qu'aucune DSN n'a encore déclaré ; les guides de
France Travail (V1.4, 05/08/2026), qui délivre l'attestation, disent qu'à réception
d'une telle DSN il reprend « le contenu des DSN mensuelles précédentes ». **On suit
France Travail** (Léandre, 31/12/2026 : « Si c'est écrit dans les textes, on suit les
textes. On choisit juste lequel texte on suit »). Le guide ne parle que des contrats
« cinéma spectacle » : un contrat d'usage que la caisse des Congés Spectacles ne
connaît pas (emploi permanent, douze mois ou plus) garde la règle du cahier
technique, 62.017 = 02 et un signalement. Le moteur émet quand même un FCTU si le
salarié le demande (la norme le permet, p. 68 et p. 107), en le disant par un
avertissement (`fctu.rs`) ; la mensuelle qui suit écrit alors encore 62.017 = 01
(fiche 1902). Une seule règle (`Nature::signalement_fctu`, `Nature::codes_fin`, avec
ce que la DSN sait du contrat : `Nature::connu_de_la_dsn`), que lisent la mensuelle,
le FCTU, les fins à signaler et leurs rappels, l'attestation et la carte d'un
engagement (`contrat.rupture`).

**Le délai du signalement d'un contrat d'usage** est celui de toute fin qui se
signale : cinq jours ouvrés. CSS R. 133-14, II, 2° écarte les cinq jours
« conformément aux modalités mises en œuvre pour l'application des articles
R. 1234-9 à R. 1234-12 », et ces modalités, pour un contrat d'usage, sont le
circuit dérogatoire de la fiche 2062 et du § 2.5.3, qui renvoient tout autre
cas à « la procédure de droit commun (signalement) » ; la fiche 1902 dit
« dans les 5 jours » même pour un 031 que le salarié refuse de voir au circuit
dérogatoire. Signaler sous cinq jours ouvrés est juste dans les deux lectures ;
la `note` de `signalement_fin_contrat`, dans `obligations-base.json`, dit ce qui
reste ouvert (la lettre du décret, plus large). **Rien de ce qui est parti ne
se relit pour le décider** : le bloc 62 d'une mensuelle qui redéclare une fin
redit ce que la règle dit aujourd'hui, quand la fiche 1902 demande de reporter
le choix « précédemment transmis ». Une fin à cheval déclarée « 02 » entre le 19/11 et le
31/12/2026, puis redéclarée par une correction, écrirait donc « 01 ».
**L'attestation attendue** est l'AER de la mensuelle pour tout intermittent dont
le contrat finit (`aer::due`) ; un contrat dont la fin se signale attend celle du
signalement (`aer::attestation_fctu`).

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
| 133-136 | `C_URSSAF`, code de l'Urssaf dont relève l'établissement (`droit::urssaf::de_l_etablissement`, que la DSN lit aussi) |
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
- **Ce qui est anormal se demande, et la personne décide** (`depot_acte::demander_si_anormal`) : une DSN réelle déjà
  partie pour le mois, une embauche déjà déclarée, un envoi trop tôt ou trop tard, un contenu qu'aucun test n'a dit conforme, en une seule
  question ; « Envoyer quand même » l'envoie. Son oui (`forcer`) porte ce qu'il a lu (`Anormal`) : le même geste rejoué,
  sa réponse perdue en route, trouve la déclaration déjà partie et le demande au lieu de l'envoyer deux fois. Une déclaration **refusée** repart sans question.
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
  La boîte « Le logiciel sur ce poste », au pied de l'accueil, dit où il est (la route `logiciel-ou`) avec le geste qui le
  déplace (`logiciel-deplacer`, sa charge : le dossier) ; ce qui demande quelque chose (un déplacement manqué ou demandé,
  un dossier caché) se dit sur l'accueil même ; une **ancienne installation** — celle qui est le dossier de
  l'utilisateur lui-même (`installation::dossier_de_l_utilisateur`, `AppData\Local\PuppetPaie`), cachée — y voit en
  plus pourquoi la ranger, et « Ranger dans Documents ». Un dossier que OneDrive synchronise (sous un dossier que
  Windows nomme dans `OneDrive`, `OneDriveConsumer` ou `OneDriveCommercial`) se dit dans la boîte du geste, avant de
  partir, et la route le refuse tant que la charge ne dit pas qu'on le sait (`onedrive`). **Déplacer se prouve comme un
  acte réel** : le mot de passe du logiciel, tapé par une personne au moment du geste, celui de la première compagnie
  réelle des tuiles qui en a un (il n'y a pas de mot de passe de l'installation ; aucune n'en a : le geste n'est pas
  offert). **Le logiciel ne se déplace que sur le disque où il est** (Léandre, 25/11/2026 : « Même disque ok sauf si on
  fait une installation portable ») : un dossier sur un autre disque se refuse, sans rien toucher, et le refus dit la
  façon. Pour une clé USB, la même boîte offre **« Rendre portable »** (`logiciel-rendre-portable`, prouvé du même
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
  (`servir_la_route`, et `garde_dans_la_fenetre` pour ce que la fenêtre fait elle-même) ; seules celles qui ne lisent rien
  de la compagnie (`routes::sans_attendre`) n'attendent pas leur tour. Aller à un organisme ne fait que lire et se fait
  hors de toute marche, par l'escalier de sa route (`guichet::Escalier`) : la lettre d'un dépôt se porte, la boîte se
  relève (`releve_retours::ALaBoite::aller`, qui n'écrit rien), puis la marche suivante range ce qui est revenu, en
  jugeant sur ce qu'elle lit elle-même (`releve_retours::ranger`). Les autres sorties (la boîte courriel, Google, le
  serveur de l'éditeur, la mise à jour) se font hors d'elle (`marche::dehors`, que le transport prend,
  `transport::envoyer`). **Le Drive est en arrière-plan** : la sauvegarde entière se fait hors de toute marche
  (`gestes::sauvegarde::sauvegarder`) ; chaque fichier se lit dans une petite marche à lui, qui attend son tour derrière
  ce que la personne a demandé, et un envoi en vol la met en pause (`EnvoisEnFond::laisser_passer`). La liste du Drive
  s'attend, elle aussi, hors de toute marche (`drive::le_drive`). **Revenir aux compagnies n'attend pas la sauvegarde**
  (#1003) : la veille quittée ne commence plus rien, sa relève en cours se finit, et sa sauvegarde, partie sous son
  drapeau (`socle::laisser`), s'arrête avant son appel suivant au Drive, sans écrire d'index ; le passage suivant
  reprend ce qui reste.
- **Ce que la page lit est écrit** (#874) : chaque geste qui écrit refait, dans sa marche, ce qui dépend de lui (`routes::apres_l_ecriture`) ; `mois` et `demarrage` sont des routes comme les autres, qui lisent sans rien calculer, servies par le même chemin à la fenêtre et en ligne de commande. Une mise à jour ne réécrit rien d'elle-même : une paie validée reste telle qu'elle est écrite. La veille (réseau, coffre, relève, sauvegarde) ne démarre qu'à l'ouverture d'une compagnie.
- **Les envois longs partent en fond** (#683 ; `routes::envois_en_fond`). Une route qui engage (sa fiche :
  `Acte::Engage` : la signature, les documents, le dépôt, la demande de fiche, le dossier, la régularisation CASC-SVP)
  se fait, dans la fenêtre, sur un fil à elle (`EnvoisEnFond::servir`) ; c'est la même route, la même fonction, de bout
  en bout. La page attend ce que ce fil lui dit d'abord : un refus, ou la réponse entière, comme avant ; mais dès que la
  route arrive au point où tout est vérifié, le mot de passe compris, et où seul le transport reste (`partir`, juste
  avant le premier courriel ou le dépôt réel ; un essai se suit dans sa boîte et n'y va pas), la page reçoit « en cours
  d'envoi » (`en_fond`, le numéro de l'envoi) et la route continue. Son issue se dit dans le bandeau
  (`DitDuBandeau::envois` : en cours, ou échouée avec le geste qui rouvre la boîte d'où elle est partie ; partie, sa place
  le dit, et le bandeau ne le répète pas, sauf un envoi qui n'a pas de place ou qui avertit ; un dépôt réel parti se suit
  ensuite par `suivre-depot`) ; un refus en fond se note en incident comme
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

**La boîte de bienvenue est le seul endroit où l'éditeur parle** (route `bienvenue`, `routes/src/messages.rs`) : ses
messages, tant que leur ticket `message` est ouvert ; les nouveautés de la mise à jour, une fois ; dessous, ce que la
compagnie a à faire (`rappels`). Le clic sur la compagnie la prépare et relève les messages pendant que la personne tape son
mot de passe (`gestes::ouverture::preparer_d_avance`) ; la page s'ouvre aussitôt, éclaircie, le signe du travail dessus et la
boîte devant ; elle se remplit quand la compagnie est prête.

**Une version s'installe dès qu'elle est prête** : au lancement suivant, ou au clic « Redémarrer pour mettre à jour ».
Rien ne la retient, ni une DSN à déposer ni un mois en cours. Sa phrase `calcul` (la case de « Publier ») dit à la
compagnie ce qu'elle change d'un calcul de paie : l'indicateur la montre avec la version prête. **Au lancement qui suit
son installation, la boîte de bienvenue dit les nouveautés, une fois** (`Recherche::nouveautes`, tirées de
`maj/appliquee.json`, qui passe à `vue: true` quand une compagnie s'ouvre) : le titre de chaque PR publiée, la phrase
`calcul`, et les taux à venir pas encore dits (`taux_dits`). Une version **exigée** bloque tout dépôt réel tant qu'elle
n'est pas installée (`compagnie::preuve::exigee_en_attente`), et l'indicateur le dit, sans survol.

**Quatre archives de mise à jour par version** : une par système
(`windows`, `linux`, `mac` : les fichiers communs et les programmes de ce
système) et une pour tous (`tout-systeme`). Dans `logiciel/`, les programmes de
Windows sont à la racine (`puppetpaie.exe`, `WebView2Loader.dll`), ceux de Linux
et de Mac dans `linux/` et `mac/` (`puppetpaie`, `moteur` ; sous Mac, `moteur` n'est qu'un lanceur de `puppetpaie`, qui
porte toute la ligne de commande), posés par le flux seulement (`maj::dossier_programmes_de`, `maj::systeme_du_fichier`).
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
  sur un seul Mac Apple de GitHub, ou un Intel s'il n'en vient pas), attend l'approbation de Léandre, signe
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
reporté au jour ouvré, à midi ; le rappel la dit). Puis, quand l'année d'avant n'est pas close et a des mois :
la clôture (seulement si la DSN de décembre est au journal — sinon c'est son
rappel qui parle), l'export compta (absent, ou plus vieux que la dernière
saisie de l'année). Ce qui fait taire un rappel, c'est le fait ; jamais un
clic. « À faire » ne se dit que de ce qui est dû : la DSN d'un mois avant son
premier jour de dépôt, une échéance de l'année avant son premier mois, une DPAE plus de huit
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
(`routes::mois::refuser_si_clos`), appelé par l'écriture d'une saisie ; la DSN d'un mois clos, elle, le dit et
part si la personne le veut (`depart::avis_du_depot`). `rouvrir_exercice`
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

Ce qui mérite un test est dit dans `atelier/AGENTS.md` (« La preuve d'un lot »). Un test qui monte une compagnie passe par le moteur entier et
vit dans `moteur/tests/` ; un test qui n'appelle qu'une crate sur des valeurs vit dans cette crate.

| partie | où | cible | ce qu'ils prouvent |
|---|---|--:|---|
| socle | `socle/` | 10 | dates, heure de Paris, arrondis ; l'écriture des fichiers et le verrou |
| droit | `droit/` | 80 | une règle = un texte déposé cité ; une grille à graine fixe par barème |
| engagement | `engagement/` | 15 | rien ne part sans validation ; ce qui est parti fige ; daté ou corrigé |
| documents | `documents/` | 20 | la forme relue, les chiffres égaux à l'engagement |
| déclarations | `declarations/`, `moteur/tests/dsn/` | 90 | la norme : usages, formats, blocs, ordre, échéances |
| envois | `envois/` | 40 | la lecture des retours réels transcrits, le garde-fou réseau, aucun envoi réel sans mot de passe |
| routes | `routes/`, `moteur/tests/routes/`, `interface_fichiers.rs`, `interface_http.rs`, `moteur/src/interface/` | 20 | une route refuse et rien n'est écrit ; l'ouverture |
| compagnie | `moteur/tests/fichiers/` (coffre, mise à jour, sauvegarde, restauration, essai, installations, Drive), `tests/routes/compagnie_supprimee.rs`, `demarrage.rs`, `tests/drive_jeton.rs`, `compagnie/` | 40 | le coffre et ses deux mots de passe, la signature des mises à jour et la forme des archives, la sauvegarde et la restauration |
| import | `moteur/tests/fichiers/bulletin_lu.rs`, `caviardage.rs`, `tests/routes/import_neuve.rs`, `import/` | 15 | un passé importé se relit (bulletins, DSN) ; ce qui part chez l'éditeur ne désigne personne |
| atelier | `textes/tests/textes/` (`donnees_reelles.rs`, `verifier_avant_commit.rs`, `veille.rs`, `conventions_servies.rs`), `atelier/tests/atelier/referentiels.rs` (sa propre cible), `moteur/tests/fichiers/garde_reseau.rs`, `moteur/tests/atelier.rs`, la garde de l'horloge | 15 | les garde-fous de `atelier/AGENTS.md` ; la fidélité des référentiels livrés aux textes déposés ; le binaire livré ne porte rien de l'atelier |
| ce qui est parti ou abîmé | `moteur/tests/rejeu.rs`, `une_chose_abimee.rs` | 10 | ce qui est parti ne repart ni ne change ; ce qui ne se lit plus se refait, sans toucher au reste |

Total visé : environ 350, plafond 400. La commande : `atelier/docs/TESTER-ET-PUBLIER.md`.
