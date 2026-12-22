//! Les routes du mois a l'ecran : `saisie`, `apercu`, `enregistrer-saisie`, `ajuster`, et ce que la saisie
//! consulte (`contrats-en-cours`, `contrats-passes`, `emploi`).
//!
//! `saisie` : le mois tel que l'ecran l'ouvre -- la saisie que ses engagements montrent (`engagement::stock::Stock::vue_du_mois`)
//! ou, pour un mois neuf, un squelette vide au dernier taux saisi --, avec les noms resolus en cles de fiche et les lignes
//! de paie telles que le moteur les comprend. Aucun calcul pour l'ecran : la saisie se charge jusqu'au contrat qui
//! deborde, sans chiffrer. Les engagements valides que l'ecran montre se lisent tels qu'ils sont ecrits
//! (`engagement::etats::tels_qu_ecrits`).
//!
//! `apercu` : le mois pour l'ecran, rien d'ecrit. Un engagement valide montre la paie qu'il a ecrite ; un engagement en
//! saisie se calcule en memoire, tel que son brouillon est enregistre (`paies_de_l_ecran`) ; le brouillon d'un
//! engagement valide qu'on modifie se calcule a sa place, dans le mois tel qu'il le voit, les autres cartes validees
//! (`apercu`) ; les numeros se reservent sans rien
//! ecrire.
//!
//! Chaque charge est une structure (`ChargeCase`, `ChargeApercu`, `ChargeAjuster`, `ChargeContratsPasses`,
//! et `etapes::ChargeMois`), lue une fois a la porte (`Charge::lire`) ; chaque reponse en est une aussi,
//! qui porte sa phrase (`Dite`).
//!
//! La carte d'un engagement et la vue du mois sont `engagement::saisie::{Carte, VueDuMois}`. Les cartes importees
//! (`import::mois::cartes`) se composent en JSON dans leur module, et passent ici telles quelles ; le conseil de saisie
//! est la forme de son module (`gestes::conseils::ConseilVu`).

use droit::fiche::Lue as _;
use droit::fiche::NumeroObjetSpectacle;
use engagement::numeros::NumeroContrat;
use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::fiches::refus;
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::etapes::ChargeMois;
use engagement::calcul::Paie;
use droit::natures::NatureDeContrat;
use engagement::carte::{Brouillon, Changements};
use engagement::saisie::{Carte as SaisieCarte, RangDansLeMois, VueDuMois};
use engagement::stock::AdresseDeLaCarte;
use engagement::importe::ActiviteDuMois;
use engagement::viser::Cible;
use engagement::variables::{variables_de_la_compagnie, VariablesDeLaCompagnie};
use droit::contexte::{Contexte, IdSalarie, LuDeLaCompagnie};
use engagement::{self, LignePaie, PlaceDuMois};
use socle::date::{Jour, Periode, PeriodeOuverte};
use socle::echec::{erreur, Classe, Echec, R};
use socle::mois::{Graphie, Mois};
use socle::grandeurs::{Cachets, Coefficient, Heures, Jours, Montant, MontantUnitaire};

use crate::catalogue::{Acte, Forme, Fiche, FORME, ILLISIBLE, MANQUE, OPERATION};
use crate::catalogue::Route;
use crate::declaration::{charge, dit, legendes, Legende, ParSaForme, ValeurDeLaCharge};
use crate::engagement::{ADRESSE, CHANGEMENTS, SAISIE_INCOMPLETE};
use crate::catalogue::{Ecran, Place};

/// La carte visee (`CarteVisee`), dans une charge.
pub(crate) const CARTE_VISEE: Legende = dit(
    "Carte",
    "{\"neuve\": sa nature (l'une des `nouvelle_carte.natures` de la route trousse-des-cartes)} pour une carte neuve, ou {\"ecrite\": son adresse, celle que le moteur a rendue}",
);

/// Ou ces routes se voient a l'ecran (une place par module).
const ECRAN: Ecran = Ecran::Piece(Place::Paie);


/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::Saisie,
        geste: "Lire les engagements d'un mois et le cachet par défaut.",
        charge: &crate::etapes::ChargeMois::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "saisie (les engagements du mois : chacun sans ses cases vides ; une carte fermée, seulement sa validation, valide : ses cases viennent avec sa paie quand on l'ouvre, apercu avec son engagement), adresses (celle de chaque carte, dans son ordre, que ses gestes renvoient), a_completer (ce qui manque à chacun pour se lire, ou null), fermees (pour chaque carte, dans son ordre : oui, un engagement ou un versement validé qu'on ne modifie pas, qui se montre fermé, en sa ligne), ouvertes (ce que chaque carte ouverte montre tant que l'aperçu n'a pas rendu sa paie, null pour une carte fermée : cases, celles qu'il ouvre, chacune sa place, ses lignes quand il nomme son salarié ou en porte, et gestes_des_lignes (ses gestes sur ses lignes, chacun son libelle et le changement qu'il ajoute aux changements d'enregistrer-saisie sur la carte : ajouter, « + une ligne », seulement quand elle nomme son salarié ; retirer, la croix de chaque ligne, dans leur ordre)), se_revalide_en_partant (pour chaque carte, dans son ordre : oui pour un contrat payé au mois, qui, validé et modifié sans être écrit, se revalide de lui-même quand on quitte le mois ; non : quitter le demande), importes (chaque paie importée telle qu'elle se lit : son résumé et ses pastilles, ce que l'import n'a pas lu, ses cases en lecture, les lignes de son bulletin), ferme_aux_neufs, ajouter (le bouton qui ouvre une carte neuve, « + un engagement », null pour un mois importé ou un exercice clôturé : ce qu'elle peut être se lit avec ce qui dessine une carte ouverte, routes_des_cartes.trousse), phrase (ce que l'écran dit de la saisie), vide_dit (ce que dit le mois quand l'aperçu n'a aucune paie d'ici), demo (la mention d'un mois saisi en démo), rubriques (celles que prennent les lignes des cartes en saisie : chacune son code, son libellé, ses clés et ses choix ; une autre, celles d'une carte validée comprises, par la route formes-des-rubriques quand une ligne la prend ou que la carte s'ouvre), cartes_des_natures (les cases de la carte de la nature de chaque carte en saisie ; celles d'une carte validée ou neuve, par la route cases-de-la-nature quand elle s'ouvre : chacune son libellé, sa forme, obligatoire ou non, sa place, et les motifs de recours d'un CDD), routes_des_cartes (les routes que les cartes appellent : enregistrer, ses changements ; paie, la paie entière d'une carte validée qu'on ouvre ; ligne, sa ligne entière et ses gestes ; trousse, ce qui dessine une carte ouverte et la carte neuve, lus à la première qui s'ouvre ; viser, un montant ; contrats_passes, ceux d'un mois passé qu'une case propose) ; quand une valeur d'une fiche que sa paie lit est à saisir de nouveau, la carte en saisie se lit telle qu'elle est écrite, et son a_completer dit titre (« Attend une valeur »), la phrase qui nomme la valeur et redire (le geste qui ouvre la demande : dit, route valeurs-illisibles, charge) ; une carte validée n'a rien à compléter",
        refus: &[MANQUE, ILLISIBLE],
        acte: Acte::Lit,
        phrase: 0,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::Apercu,
        geste: "Calculer sans rien écrire les paies du mois, brouillons compris.",
        charge: &ChargeApercu::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "paies (une par engagement ; une carte validée et fermée n'y est que sa ligne : quand, paye_dit, bulletin_dit, net_paye et son nom (net_paye_dit), numero_contrat et contrat.chevrons (avant, apres : chacun ce qu'il dit et le mois où il mène, vers) ; avec engagement, la seule carte qu'on ouvre, sa paie entière : ses bornes debut et fin, ou ce qui lui manque : a_completer, avec les cases et les aides_de_ligne qu'elle a déjà ; brouillon, pour une carte validée qu'on modifie : son brouillon, comme enregistrer-saisie le rend, calculé à sa place avec les autres cartes telles qu'elles sont validées, qui la comptent validée ; saisie, pour une carte validée qu'on ouvre sans brouillon : sa carte, sans ses cases vides, comme la route saisie la rendrait ouverte ; carte : les cases que sa carte ouvre, chacune sa place (base, avance, imprevu : la fin du contrat, rendue : montrée, pas saisie), gestes_des_lignes (ses gestes sur ses lignes, chacun son libelle et le changement qu'il ajoute aux changements d'enregistrer-saisie sur la carte : ajouter, « + une ligne », seulement quand elle nomme son salarié ; retirer, la croix de chaque ligne, dans leur ordre), ce qu'offrent ses cases à choix qui dépendent de lui (motif_rupture, modele_contrat ; metier : le nom de sa liste, au féminin pour une salariée, et ce qui y est choisi ; la route liste rend ses choix quand on l'ouvre), ce que le moteur prend pour une case vide (prerempli, dont le métier que la paie applique, fin : celle d'un contrat aux cachets dont la fin se dit dans sa rupture, que le moteur écrit avec son motif, precarite_due : oui, l'indemnité de fin de contrat due quand sa case est ouverte et que la carte ne dit pas non, salaire_reconstitue : le salaire mensuel du contrat, que l'indemnité spéciale prend quand sa case est vide, et lignes : ce qu'une ligne neuve prend), si son repli « Avancé » s'ouvre de lui-même (avance_ouverte : une de ses cases est dite), si le bloc de la fin s'ouvre de lui-même (fin_ouverte : une de ses cases est dite, sauf la fin d'un contrat aux cachets ; sinon il s'ouvre par « Imprévu… »), lignes : chaque ligne de paie à sa place (ligne), sa quantite (la somme de ses jours quand ils disent la leur), son montant, s'il se vise (se_vise : la cible choisie d'avance pour ajuster avec cette ligne, ou null), avis (ce qu'elle dit sous elle : un abonnement de transport pris en charge à moins de la moitié), survol_du_montant (ce que son montant dit au survol : la part d'un frais qui entre dans le brut, au-dessus de sa limite et de ses factures), ailleurs (sous elle, où vont ses jours des mois suivants : sa quantité est celle du mois de la carte, et la carte de chaque mois suivant prend les siens, « 1 jour en février : ses heures se tapent sur la carte de février. », « 5 jours en février : sur la carte de février. »), a_remplir (ses clés obligatoires vides, sur la ligne ou au pied de son détail : l'étoile se pose à côté de chacune), et par_jour pour une ligne qui a des jours du mois : son détail (titre, obligatoire tant qu'une case obligatoire y est vide, d'un jour ou de son pied ; replié, il s'ouvre à la main ; rendu sans jour quand la ligne a des cases à son pied ; pied : les cases de la ligne à son pied, chacune sa cle, sa place (tete_du_detail_visible, en tête du détail, avant les jours, son nom devant : les heures d'une semaine, d'un mois ou d'une ligne sans jour du mois, « Heures par semaine » ; pied_du_detail_visible, son nom devant : le pays d'une journée à l'étranger ; pied_du_detail, repliée sous son nom : le territoire et le palier d'un frais), son libelle, sa forme et son survol ; rendu même quand le reste de la ligne ne se rend pas, avec la quantité et les heures de ses jours quand elle les dit jour par jour) ; tetes : les titres de ses colonnes, autant que la ligne en demande, chacun son titre, survol (ses lecteurs : « Écrit au contrat »), aide (ce qu'elle demande, sa référence, les textes à lire), chiffre (la route qui chiffre l'aide quand on l'ouvre, appelée avec la ligne : la-facture pour la facture) et groupe (le titre commun de colonnes voisines, au-dessus d'elles : « Directement par la compagnie ») ; jours : une rangée par jour, dates, et cases, une par colonne : sa quantite, ses heures par unité (heures, d'une ligne qui les dit : la ligne prend celles qu'ils font), son detail, sa facture (cle facture, en montant par unité, d'un frais qui la prend : ce qui dépasse sa limite est sans cotisations jusqu'à elle ; le jour s'écrit {jour, facture}), son lieu (texte_propose : la route propositions dit les lieux déjà écrits qui ressemblent à ce qu'on tape ; de_la_ligne pour le lieu du premier jour, celui de la ligne, que les jours suivants prennent, prerempli), chacune sa cle, obligatoire et manque (obligatoire et vide : l'étoile se pose à côté d'elle), ou une case qu'il coche (cle cases, son code, amplitude, ou celles d'un frais de déplacement : restaurant, paris, loge, midi_offert, soir_offert ; le jour s'écrit {jour, cases: [code]} ; valeur, oui quand le jour l'écrit ; prerempli et obligatoire, le jour dont les heures sur toutes les lignes d'heures passent forcément l'amplitude, pause comprise) ; retirer : la croix qui retire ce jour de la ligne, son libelle et le changement qu'elle ajoute aux changements d'enregistrer-saisie), posees (ce que le moteur pose sous elle, chacune dit et montant, sous la première ligne qui porte son taux : la majoration des heures des journées de plus de 10 heures d'amplitude, celle des heures supplémentaires de la semaine par palier, et la majoration d'amplitude qui s'en déduit), d_une_fiche : les cases d'une autre fiche que la carte montre et saisit, chacune enregistrée dans sa fiche (la première représentation prévue du spectacle, quand la carte n'a que des répétitions et qu'aucun engagement ne l'a joué avant elle) : la case comme dans sa fiche (case), sa place sur la carte, et enregistrer (la route de sa fiche et sa charge, la case dans ses changements), et faute quand un fait ne se lit pas ; contrat_dit : ses bornes et ses jours travaillés, ce qu'il fait du mois (en cours depuis, se poursuit, dernier mois), la paie découpée en périodes et un mois sans paie, lus sous ses lignes, et contrat_survol, ce que dit son numéro ; contrat.rupture : sa fin (celle que le moteur prend, la même que prerempli.fin quand la carte ne la dit pas), la porte qui l'ouvre et ce qu'elle devient (dit : un signalement de fin de contrat, ou la DSN du mois), ou illisible ; a_dire : la case de fiche qu'il appelle, comme « Pour démarrer » ; propose : par_defaut, la rubrique d'une ligne neuve, et liste, le nom de la liste où se choisit la rubrique d'une ligne, que la route liste rend quand on l'ouvre ; cases : celles qu'une ligne de frais appelle, avec leur aide et ce qui la chiffre (chiffre) ; aides_de_ligne : ce qu'une ligne dit d'elle-même pour la remplir (son rang, ligne, son aide, sa reference quand elle en a une : les textes qui la fondent, cités, dits sous l'aide, et lire, ses passages à lire), sous son « i » ; avertissements et informations : chacun son texte, et le lien vers le texte qu'il renvoie à vérifier, à part : libellé, adresse ; montants : ce que la carte montre sous ses cases, dans son ordre, le net en tête : chacun son libelle, son montant et se_vise, la cible sous laquelle il se vise par ajuster sans ligne, ou null), les trois nombres de chaque carte, le mois, ses deux nombres (total_net, total_cout) et ce qu'ils disent (total_net_dit, total_cout_dit), et gestes (sous eux, dès qu'un engagement du mois est validé : « Préparer les virements », l'état des virements du mois en PDF par exporter) ; quand une valeur d'une fiche que sa paie lit est à saisir de nouveau, la carte en saisie, ou validée sans paie écrite du mois, est à compléter, et les autres se calculent (a_completer : titre « Attend une valeur », la phrase qui nomme la valeur, redire : le geste qui ouvre la demande, dit, route valeurs-illisibles, charge), sans montant ni le net que son affiche garde ; une carte validée dont la paie est écrite se lit ; le mois le dit (phrase_du_mois)",
        refus: &[SAISIE_INCOMPLETE, MANQUE, FORME],
        acte: Acte::Lit,
        phrase: 0,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::ContratsEnCours,
        geste: "Lire les contrats d'un mois passé qui courent encore ce mois.",
        charge: &crate::etapes::ChargeMois::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "contrats : ceux qu'aucun engagement de l'écran ne reprend encore, chacun avec reprendre, le geste qui le reprend (« Reprendre » : enregistrer-saisie sur une carte neuve, avec les changements qui font son engagement, auxquels s'ajoutent ceux qu'on y fait) ; reprise : ce que l'écran en dit ; cartes_des_natures : les cases de la carte de la nature de chaque contrat à reprendre",
        refus: &[MANQUE, ILLISIBLE],
        acte: Acte::Lit,
        phrase: 0,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::TrousseDesCartes,
        geste: "Lire ce qui dessine une carte ouverte du mois, et la carte neuve.",
        charge: &crate::etapes::ChargeMois::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "phrase, mois ; ce qui dessine une carte ouverte, le même chaque mois : choix (les listes fixes de ses cases : la transaction, le type d'un préavis), cles_sans_rubrique (chaque clé d'une ligne qui n'a pas encore de rubrique, sa colonne, sa place (base ; rendue : dans le Détail de sa ligne, jour par jour, ou en tête du Détail quand elle vaut pour toute la ligne (les heures d'une semaine, d'un mois, « Heures par semaine ») ; pied_du_detail : au pied du Détail, repliée ; pied_du_detail_visible : au pied du Détail, visible ; sur_la_ligne : sur la ligne, dans les colonnes qu'elle laisse vides, son nom devant), obligatoire (son étoile à côté de sa case tant qu'elle est vide), survol et aide (sous son « i ») ; colonnes_de_ligne : les colonnes fixes des lignes d'une carte, Rubrique, Jours, Quantité, Taux, Montant (le montant que paie la ligne, calculé ; une ligne au montant le saisit là), chacune son titre et son survol ; aucune ne porte d'étoile : l'étoile est dans la case qui manque), natures (chacune ses choix), parties (celles des cases faites de parties), aides (l'aide de chaque case, et les phrases que des routes rendent, chacune sous sa clé) ; nouvelle_carte (les natures qu'une carte neuve du mois peut prendre, la case de la nature quand plus d'une se choisit, choix (ce que les cases qui se choisissent dans les fiches offrent : salarie, spectacle, etablissement, relus à chaque lecture ; nature, quand elle se choisit ; metier : le nom de sa liste, que la route liste rend quand on l'ouvre), nature par nature ce qu'elle propose avant de nommer son salarié (propose : par_defaut et liste, comme celui d'une paie de l'aperçu), et prerempli.lignes : ce qu'une ligne neuve prend, le taux du cachet par défaut ; carte : la carte neuve rendue, comme etat-par-engagement rend une carte (sorte neuve, ses seuls gestes : annuler, « Retirer cet engagement », qui relit le mois) ; brouillon : la carte neuve telle qu'elle s'ouvre, sans ligne (sa première naît quand elle nomme son salarié), et enregistrer : le geste qui l'écrit à son premier changement)",
        refus: &[MANQUE],
        acte: Acte::Lit,
        phrase: 0,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::ContratsPasses,
        geste: "Lire les contrats déclarés d'un mois importé.",
        charge: &ChargeContratsPasses::CHARGE,
        exemple: r#"{"mois":"2026-11","salarie":null}"#,
        rend: "contrats : ceux que les engagements importés attestent ; non_lus : les contrats repris qui ne se lisent pas",
        refus: &[MANQUE],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::PieceAvancee(Place::Paie),
    },
    Fiche {
        route: Route::EnregistrerSaisie,
        geste: "Changer des cases d'une carte ; validée, son brouillon se pose par-dessus elle.",
        charge: &ChargeCase::CHARGE,
        exemple: r#"{"mois":"2026-11","carte":{"neuve":"cddu_spectacle"},"changements":[{"case":"salarie","valeur":"FULLER"},{"case":"spectacle","valeur":"le-banc-des-menteurs"},{"case":"lignes","valeur":[{"rubrique":"cachet","quantite":{"cachets":1},"taux":150,"lieu":null,"dates":["2026-11-20"],"planning":[]}]}]}"#,
        rend: "les clés de la réponse :
      engagement : l'adresse de la carte écrite, à passer à valider-engagement ;
      carte : la carte telle que l'écriture l'a laissée, comme etat-par-engagement la rend (sorte ecrite, engagement, gestes, et etats, sa ligne entière, ou refus à leur place) ; ses gestes disent ce qui se fait ensuite : en saisie, retirer, dès la première écriture d'une carte neuve, et valider quand rien ne lui manque ; validée, tels que son brouillon les laisse : retirer, la porte des imprévus, et annuler et modifier avec lui ;
      a_completer : ce qui lui manque pour être validé, ou null ;
      brouillon : chacune des cases de sa nature, null tant qu'elle n'est pas remplie ; chaque grandeur écrite par elle-même ;
      apercu : la réponse de la route apercu sur le mois qui montre la carte, une fois écrite : le net de la carte et les nombres du mois ;
      ouvertes : quand cette écriture a fait naître sa première ligne, ce que la carte montre jusqu'à ce que l'aperçu rende sa paie (cases, chacune sa place, sa ligne née comprise, et gestes_des_lignes) ; null sinon ;
      etat_du_mois : la réponse de la route etat-du-mois sur ce mois, ses étapes telles que la carte écrite les laisse ; seulement quand l'écriture change ce qu'elles lisent de la carte (elle naît, elle part, elle devient complète ou à compléter, modifiée ou plus, ou son salarié, son spectacle, sa nature, son modèle de contrat, son début, sa fin, son métier, son numéro ou son établissement change) ; absente sinon, et quand la carte part dans un autre mois ;
      enregistre_a : vide si rien n'a changé ; enregistre_dit : la note à montrer, l'heure de l'enregistrement, ou que rien n'a changé, et qu'il reste à compléter",
        refus: &[OPERATION, FORME, MANQUE],
        acte: Acte::Brouillon,
        phrase: 0,
        ecran: Ecran::Geste(Place::Paie),
    },
    Fiche {
        route: Route::CopierEngagement,
        geste: "Copier un engagement du mois pour un autre salarié, sans rien écrire.",
        charge: &ChargeCarteProposee::CHARGE,
        exemple: r#"{"mois":"2026-11","engagement":{"engagement":{"annee":2026,"rang":6},"mois":"2026-11","sorte":"engagement"}}"#,
        rend: "phrase, brouillon (la carte neuve proposée : le spectacle, les lignes, leurs rubriques et leurs dates, les termes du contrat et la date du paiement ; vides : le salarié, son métier et son niveau (la carte qui le nomme prend ceux de son dernier contrat), le numéro, ce que la carte rend sans le faire saisir, ce que le salarié a fait ou pris ce mois, la fin du contrat, la facture des frais), ouvertes (ce qu'elle montre tant qu'elle n'a pas de paie : cases, chacune sa place, ses lignes comprises, et gestes_des_lignes, sans « + une ligne » tant qu'elle ne nomme pas son salarié), enregistrer (le geste qui l'écrit : enregistrer-saisie sur une carte neuve, avec les changements qui la font ; s'y ajoutent ceux qu'on y fait), carte (la carte neuve rendue, comme etat-par-engagement rend une carte : sorte neuve, ses seuls gestes) ; rien n'est écrit",
        refus: &[OPERATION, FORME],
        acte: Acte::Lit,
        phrase: 200,
        // `etat-par-engagement` la rend en geste sur la ligne de chaque engagement (`copier`) ; le menu « … » de la
        // ligne la montre, et la carte proposée se dessine comme une carte neuve (`js/carte.js`, `copierLEngagement`).
        ecran: Ecran::Geste(Place::Paie),
    },
    Fiche {
        route: Route::Ajuster,
        geste: "Trouver le taux qui donne un net, un brut ou un coût voulu, carte ou ligne.",
        charge: &ChargeAjuster::CHARGE,
        exemple: r#"{"mois":"2026-11","engagement":{"engagement":{"annee":2026,"rang":6},"mois":"2026-11","sorte":"engagement"},"cible":"brut","montant":200}"#,
        rend: "phrase (sans montant : d'où l'on part, « Coût employeur 428,94 € · net 213,46 € » ; avec : ce qui est atteint, et le taux qu'il faudrait), depart (ce que la carte, ou la ligne, offre de viser, le premier choisi d'avance : cible, libelle, et ce qu'il est aujourd'hui, montant ; pour une ligne, ce qu'elle ajoute à la carte), viser (sans montant, les mots de la boîte autour de sa case et de sa liste : avant, entre, et son bouton), trouve (avec un montant : cible, vise, atteint, ecart, changements, ceux qui l'écrivent, à ajouter à enregistrer-saisie sur la carte : le taux de chaque ligne qui change, {\"case\": \"ligne\", \"valeur\": {\"geste\": \"taux\", ligne, taux}}, puis le salaire du mois s'il change ; engagements, les taux qui changent, et paies) ; rien n'est écrit",
        refus: &[OPERATION, FORME, SAISIE_INCOMPLETE],
        acte: Acte::Lit,
        phrase: 200,
        // Les montants qui se visent se cliquent (`se_vise` de l'apercu) ; la boite qui s'ouvre (`js/carte.js`,
        // `ouvrirLaVisee`) appelle la route que `saisie` nomme (`routes_des_cartes.viser`) sans montant, puis avec la
        // cible et le montant.
        ecran: Ecran::Piece(Place::Paie),
    },
    Fiche {
        route: Route::LaFacture,
        geste: "Dire ce que la facture d'une ligne de frais change à la carte.",
        charge: &ChargeLaFacture::CHARGE,
        exemple: r#"{"mois":"2026-11","engagement":{"engagement":{"annee":2026,"rang":6},"mois":"2026-11","sorte":"engagement"},"ligne":1}"#,
        rend: "phrase : sans aucune facture sur la ligne, ce qui entre dans le brut, ce que le salarié touche de moins en net, et les cotisations de plus pour la compagnie, chacun comparé à la carte dont chaque jour a une facture à son taux ; rien n'est écrit",
        refus: &[OPERATION, FORME, SAISIE_INCOMPLETE],
        acte: Acte::Lit,
        phrase: 240,
        // L'aide de la colonne « Facture » du « Détail » la nomme (`chiffre`) ; son « i », ouvert, l'appelle et dit sa phrase dessous
        // (`js/avance.js`, `brancherLesAidesDeCase`).
        ecran: Ecran::Piece(Place::Paie),
    },
];

// ------------------------------------------------------------------ les charges

/// LA CARTE QU'UN CHANGEMENT VISE : une carte neuve, nee dans sa nature (`nouvelle_carte` de la route trousse-des-cartes, ou la
/// carte proposee de `copier-engagement`), ou celle d'un engagement ecrit, par son adresse.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum CarteVisee {
    Neuve(NatureDeContrat),
    Ecrite(AdresseDeLaCarte),
}

/// Dans une charge, la carte visee se dit d'un objet.
impl ValeurDeLaCharge<ParSaForme> for CarteVisee {
    const FORME: Forme = Forme::Objet;
}

charge! {
    /// LA CHARGE DES CHANGEMENTS D'UNE CARTE (`enregistrer-saisie`) : le mois de l'ecran, la carte visee, et ses
    /// changements, dans l'ordre. La carte proposee a un autre salarie la rend (`copier-engagement`, `enregistrer`).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeCase {
        pub(crate) mois: Mois = legendes::MOIS,
        pub(crate) carte: CarteVisee = CARTE_VISEE,
        pub(crate) changements: Changements = CHANGEMENTS,
    }
}

charge! {
    /// La charge de la carte proposee a un autre salarie (`copier-engagement`) : le mois de l'ecran, et l'adresse de
    /// la carte copiee. `etat-par-engagement` la rend dans le geste de chaque ligne (`copier`).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeCarteProposee {
        pub(crate) mois: Mois = legendes::MOIS,
        pub(crate) engagement: AdresseDeLaCarte = ADRESSE,
    }
}

charge! {
    /// La charge de l'apercu : le mois (le brouillon d'une carte validee s'y lit, `mois_designe`), et la carte qu'on
    /// ouvre, s'il n'en rend qu'une.
    #[derive(Debug)]
    struct ChargeApercu {
        mois: Mois = legendes::MOIS,
        engagement: Option<AdresseDeLaCarte> = dit("Carte ouverte", "l'adresse de la carte qu'on ouvre : l'aperçu ne rend qu'elle, avec sa paie entière ; absente : chaque carte du mois, une carte validée et fermée par sa seule ligne"),
    }
}

charge! {
    /// La charge du montant vise : le mois, l'engagement a ajuster (l'adresse de sa carte), la ligne dont on vise le
    /// montant (absente : la carte), ce qui se vise et combien ; sans montant ni cible, d'ou l'on part.
    #[derive(Debug)]
    struct ChargeAjuster {
        mois: Mois = legendes::MOIS,
        engagement: AdresseDeLaCarte = ADRESSE,
        ligne: Option<engagement::ligne::RangDeLigne> = dit("Ligne", "le rang de la ligne de paie dont on vise le montant (0 pour la première), l'une de celles que l'aperçu dit se viser (se_vise) ; seul son taux change ; absente : la carte"),
        cible: Option<Cible> = dit("Ce qui se vise", "le montant que la paie atteint, l'un de ceux que rend depart ; absent avec le montant : rien ne se vise, la route rend d'où l'on part"),
        /// Le montant vise, un nombre, ou tel qu'il est tape (« 1 850,00 € »), converti a la porte (`Charge::lire`).
        montant: Option<Montant> = dit("Montant voulu", "le montant voulu, en euros ; absent avec la cible : la route rend d'où l'on part"),
    }
}

charge! {
    /// La charge de ce que change la facture : le mois, l'engagement (l'adresse de sa carte), et sa ligne de frais.
    #[derive(Debug)]
    struct ChargeLaFacture {
        mois: Mois = legendes::MOIS,
        engagement: AdresseDeLaCarte = ADRESSE,
        ligne: engagement::ligne::RangDeLigne = dit("Ligne", "le rang de la ligne de frais (0 pour la première)"),
    }
}

charge! {
    /// La charge des contrats d'un mois passe : le mois, et le salarie dont ne lire que les siens (absent : tous).
    #[derive(Debug)]
    struct ChargeContratsPasses {
        mois: Mois = legendes::MOIS,
        salarie: Option<IdSalarie> = dit("Salarié", "la clé d'un salarié, pour ne lire que les siens ; null : tous"),
    }
}

// ------------------------------------------------------------------ les reponses

/// UNE CARTE NEUVE DU MOIS S'OUVRE EN CDDU, sa nature ecrite des l'ouverture : le logiciel paie surtout des
/// intermittents, un permanent s'ajoute rarement. Les natures qu'elle peut prendre sont celles que le mois propose
/// (`engagement::permanents::Permanents::natures_neuves`) : un CDI ou un CDD neuf seulement quand la fiche Employeur dit
/// employer des permanents ce mois-la ; sinon rien ne se choisit, et la carte n'a pas de case nature. Une carte qui a
/// deja sa nature la garde. Changer de nature change la carte de variante (`engagement::carte::CarteValide`).
#[derive(Debug, Serialize)]
struct NouvelleCarte {
    nature: NatureDeContrat,
    natures: Vec<NatureDeContrat>,
    /// Les cases qu'une carte neuve montre en plus de celles de sa nature : la nature, quand plus d'une se choisit ce mois.
    cases: Vec<engagement::carte::CaseDecrite<crate::catalogue::Forme>>,
    /// Ce que les cases d'une carte du mois qui se choisissent dans les fiches offrent (`ouverture::choix_des_fiches` :
    /// salarie, spectacle, etablissement), relus a chaque lecture ; le metier, la liste ou il se choisit
    /// (`liste::ListeLongue::Metiers`) ; et, quand elle se choisit, la nature : celles qu'une carte neuve peut prendre
    /// ce mois. Sous la cle de leur case.
    choix: std::collections::BTreeMap<&'static str, ChoixDeLaCase>,
    /// Les rubriques qu'une carte neuve propose avant de nommer son salarie, nature par nature (`natures`) : celles de sa
    /// nature (`engagement::proposees`).
    propose: std::collections::BTreeMap<NatureDeContrat, Propose>,
    /// Ce qu'une carte neuve pre-remplit avant sa premiere paie (`Prerempli`) : ses lignes neuves.
    prerempli: Prerempli,
    /// La carte neuve rendue (`etapes::CarteRendue`) : ses gestes tant que rien ne l'a ecrite.
    carte: crate::etapes::CarteRendue,
    /// LA CARTE NEUVE TELLE QU'ELLE S'OUVRE (« + un engagement »), dans la nature `nature` : sans ligne, ni « + une
    /// ligne », avant son salarie (`carte_neuve`). Rien n'est ecrit : elle s'ecrit a son premier changement
    /// (`enregistrer`, comme une carte copiee).
    brouillon: Brouillon,
    enregistrer: crate::etapes::Action,
}

/// LES ROUTES QUE LES CARTES D'UN MOIS APPELLENT, que la page ne nomme pas : écrire les changements d'une carte
/// (`enregistrer`, charge : le mois, la carte visée et ses changements), lire la paie entière d'une carte validée qu'on
/// ouvre (`paie`, charge : le mois et l'engagement), viser un montant (`viser`, charge : le mois, l'engagement ou la carte
/// neuve, la ligne s'il y a lieu, puis la cible et le montant) et lire les contrats d'un mois passé qu'une case propose
/// (`contrats_passes`, charge : le mois et le salarié), lire les cases qu'une nature de contrat ouvre (`nature`, charge :
/// la nature) et ce que la convention dit d'un métier, quand sa bulle s'ouvre (`convention`).
#[derive(Debug, Serialize)]
struct RoutesDesCartes {
    enregistrer: crate::catalogue::Route,
    paie: crate::catalogue::Route,
    ligne: crate::catalogue::Route,
    trousse: crate::catalogue::Route,
    viser: crate::catalogue::Route,
    contrats_passes: crate::catalogue::Route,
    nature: crate::catalogue::Route,
    convention: crate::catalogue::Route,
}

const ROUTES_DES_CARTES: RoutesDesCartes = RoutesDesCartes {
    enregistrer: crate::catalogue::Route::EnregistrerSaisie,
    paie: crate::catalogue::Route::Apercu,
    ligne: crate::catalogue::Route::EtatParEngagement,
    trousse: crate::catalogue::Route::TrousseDesCartes,
    viser: crate::catalogue::Route::Ajuster,
    contrats_passes: crate::catalogue::Route::ContratsPasses,
    nature: crate::catalogue::Route::CasesDeLaNature,
    convention: crate::catalogue::Route::ConventionDuMetier,
};

/// LE MOIS TEL QUE L'ECRAN L'OUVRE (`saisie`).
#[derive(Debug, Serialize)]
struct SaisieDuMois {
    mois: Mois,
    /// Les routes que ses cartes appellent (`RoutesDesCartes`).
    routes_des_cartes: RoutesDesCartes,
    phrase: Phrase,
    /// Les cartes importees (`import::mois::cartes`).
    importes: Vec<import::mois::CarteImportee>,
    importes_titre: &'static str,
    importes_dit: String,
    ferme_aux_neufs: Option<String>,
    /// Ce que dit le mois quand l'apercu n'a aucune paie d'ici : que ses engagements viennent de l'ancien logiciel, ou
    /// l'aide d'un mois vide (`aide_du_mois_vide`).
    vide_dit: &'static str,
    /// La mention d'un mois saisi en demo, dans une compagnie gardee (`accueil::suppression::mention`) ; aucune sinon.
    #[serde(skip_serializing_if = "Option::is_none")]
    demo: Option<String>,
    /// Le bouton qui ouvre une carte neuve, « + un engagement », absent (`null`) d'un mois qui ne recoit pas d'engagement
    /// neuf (`ferme_aux_neufs`, `exercice_clos_dit`) : ce qu'elle peut etre (`NouvelleCarte`) se lit quand il se
    /// clique, avec ce qui dessine une carte ouverte (`TrousseDesCartes`).
    ajouter: Option<&'static str>,
    /// La vue du mois (`engagement::stock::Stock::vue_du_mois`), les lignes des permanents calculees (`avec_les_lignes_calculees_des_permanents`),
    /// chaque carte sans ses cases vides (`sans_les_cases_vides`).
    #[serde(serialize_with = "sans_les_cases_vides")]
    saisie: VueDuMois,
    /// L'adresse de la carte de chaque engagement de `saisie.engagements`, dans son ordre : ce que chaque geste de sa
    /// carte renvoie.
    adresses: Vec<AdresseDeLaCarte>,
    /// LES GESTES DE CHAQUE CARTE de `saisie.engagements`, dans son ordre, tires de son adresse et de ce qui est ecrit,
    /// sans calcul (`gestes_de_l_objet`, `gestes_du_versement`) : une carte que rien ne calcule les a tous, sauf
    /// « Valider l'engagement » quand `a_completer` dit ce qui lui manque.
    gestes: Vec<crate::engagement::GestesDeLaCarte>,
    /// Ce qui manque a chaque engagement de `saisie.engagements` pour se lire, dans son ordre (`null` : rien) : la case
    /// de la fiche de son salarie, une saisie pas finie (`avec_les_lignes_calculees_des_permanents`).
    a_completer: Vec<Option<ACompleter>>,
    /// Ce que chaque carte de `saisie.engagements` montre, dans son ordre, tant que l'apercu n'a pas rendu sa paie
    /// (`CasesDeLaSaisie`) ; rien pour une carte fermee (`fermees`).
    ouvertes: Vec<Option<CasesDeLaSaisie>>,
    /// ON NE CHARGE QUE CE QU'ON OUVRE (`AGENTS.md`) : chaque carte de `saisie.engagements`, dans son ordre, se montre-t-elle
    /// fermee, en sa ligne (`etat-par-engagement`) ? Oui pour un engagement, ou un versement, valide qu'on ne modifie pas :
    /// la carte n'y est que sa validation (`valide`), et ses cases viennent avec sa paie quand on l'ouvre (`apercu` avec
    /// son engagement, `saisie`). Non pour une carte en saisie ou modifiee.
    fermees: Vec<bool>,
    /// Chaque carte de `saisie.engagements`, dans son ordre, se revalide-t-elle d'elle-meme quand on quitte le mois avec
    /// des changements qu'on n'y a pas ecrits ? Oui pour un contrat paye au mois (un CDI, un CDD au mois) : il existe
    /// avant et apres ce mois, on ne le quitte pas en laissant sa paie en suspens (Leandre, 09/12/2026, ticket #873) ;
    /// les autres demandent (enregistrer, jeter ou rester).
    se_revalide_en_partant: Vec<bool>,
    /// LES CASES DES LIGNES QUE L'ECRAN MONTRE (`ouverture::RubriqueDeLaPage`) : celles des rubriques que portent les
    /// lignes de ses cartes en saisie. Une autre rubrique se lit quand une ligne la prend (route `formes-des-rubriques`).
    rubriques: Vec<crate::ouverture::RubriqueDeLaPage>,
    /// LES CASES DE CHAQUE NATURE QUE LE MOIS MONTRE (`catalogue::natures_des_cartes`) : celles de ses cartes en saisie.
    /// Une carte se dessine depuis celles de sa nature ; une autre nature se lit quand une carte la prend (une carte
    /// validee qu'on ouvre, une carte neuve : route `cases-de-la-nature`), ou avec le contrat en cours qui la porte
    /// (`ContratsEnCours::cartes_des_natures`).
    cartes_des_natures: Vec<engagement::carte::NatureDecrite<crate::catalogue::Forme>>,
}

/// LA VUE DU MOIS TELLE QUE L'ECRAN LA LIT : chaque carte sans ses cases vides ; absent et `null` se confondent
/// (`engagement::saisie::Carte`). Une carte fermee n'y est deja que sa validation (`SaisieDuMois::fermees`). La carte
/// ecrite, elle, garde sa forme (son empreinte la lit).
fn sans_les_cases_vides<S: serde::Serializer>(vue: &VueDuMois, s: S) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeStruct;
    struct Taux<'a>(&'a Option<MontantUnitaire>);
    impl Serialize for Taux<'_> {
        fn serialize<T: serde::Serializer>(&self, s: T) -> Result<T::Ok, T::Error> {
            socle::grandeurs::ecrit::nombre_json::option::serialize(self.0, s)
        }
    }
    let mut x = s.serialize_struct("VueDuMois", 3)?;
    x.serialize_field("mois", &vue.mois)?;
    x.serialize_field("taux_cachet", &Taux(&vue.taux_cachet))?;
    let cartes: Vec<socle::ecriture::SansLesVides<SaisieCarte>> = vue.engagements.iter().map(socle::ecriture::SansLesVides).collect();
    x.serialize_field("engagements", &cartes)?;
    x.end()
}

/// CE QUI MANQUE A UNE CARTE POUR SE CALCULER (« À compléter ») : la phrase qui dit ce qui manque, et, quand le manque
/// est une case d'une fiche ou d'une page de la Configuration, cette case, son endroit en mots et le lien qui y mene
/// (`fiches::CaseARemplirVue`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ACompleter {
    /// Son titre, devant la phrase : « À compléter » ; « Attend une valeur » quand c'est une valeur d'une fiche (la
    /// sienne ou une autre, que la phrase nomme), a saisir de nouveau, qui l'empeche de se calculer.
    titre: &'static str,
    phrase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    remplir: Option<crate::fiches::CaseARemplirVue>,
    /// Le geste qui ouvre la demande, quand c'est une valeur a saisir de nouveau (`redire::la_demande`).
    #[serde(skip_serializing_if = "Option::is_none")]
    redire: Option<crate::ecran::AOuvrir<crate::SansCharge>>,
}

impl ACompleter {
    /// Ce que le refus `e` dit qu'il manque : sa phrase, et ce qu'il porte a part (la case a remplir, ou le geste qui
    /// ouvre la demande d'une valeur a saisir de nouveau).
    pub(crate) fn de(e: &Echec) -> R<ACompleter> {
        let redire = crate::redire::demande_du_refus(e);
        let titre = if redire.is_some() { "Attend une valeur" } else { "À compléter" };
        Ok(ACompleter { titre, phrase: e.phrase.clone(), remplir: crate::fiches::CaseARemplirVue::du_refus(e)?, redire })
    }

    /// Une valeur a saisir de nouveau l'empeche-t-elle de se calculer ?
    pub(crate) fn attend_une_valeur(&self) -> bool {
        self.redire.is_some()
    }

    /// Le meme, `avant` dit devant sa phrase.
    fn precede_de(self, avant: Option<String>) -> ACompleter {
        match avant {
            Some(a) => ACompleter { phrase: format!("{} {}", a, self.phrase), ..self },
            None => self,
        }
    }

    /// La phrase seule.
    pub(crate) fn phrase(&self) -> &str {
        &self.phrase
    }
}

/// Ce qui ne se lit plus de la carte d'adresse `id` de `mois`, et quoi faire (`engagement::stock::ARefaire`) ; `None` : tout se lit.
fn a_refaire_dit(ctx: &Contexte, mois: Mois, id: &AdresseDeLaCarte) -> R<Option<String>> {
    Ok(engagement::stock::a_l_adresse(ctx, mois, id)?.brut.a_refaire.as_ref().map(engagement::stock::ARefaire::dit))
}

/// Une carte ecrite (`enregistrer-saisie`).
#[derive(Debug, Serialize)]
struct CarteEcrite {
    phrase: Phrase,
    /// L'ecran qui montre la carte, celui de son adresse (`engagement`) : celui de la carte, ou celui ou ses dates l'ont
    /// fait passer (`engagement::stock::ecran_qui_le_montre`).
    mois: Mois,
    engagement: AdresseDeLaCarte,
    /// Le brouillon tel qu'il est ecrit, chacune de ses cases (`null` : pas encore remplie).
    brouillon: Brouillon,
    /// Ce que la carte ecrite montre avant que l'apercu rende sa paie (`CasesDeLaSaisie`), quand cette ecriture a fait
    /// naitre sa premiere ligne : la ligne et « + une ligne » se montrent des cette reponse. `null` sinon : la carte
    /// montre ce qu'elle montrait.
    ouvertes: Option<CasesDeLaSaisie>,
    a_completer: Option<ACompleter>,
    /// LE MOIS QUI MONTRE LA CARTE, une fois ecrite, tel que l'ecran le montre (`apercu`) : la
    /// page y lit le net de la carte et les nombres du mois, sans le redemander. Son refus se lit a sa place.
    apercu: crate::enveloppe::Reponse,
    /// LES ETAPES DU MOIS QUI MONTRE LA CARTE, une fois ecrite, telles qu'`etat-du-mois` les rend
    /// (`etat_garde::etapes_du_mois`), quand l'ecriture change ce qu'elles lisent de la carte (`etapes_si_elles_changent`)
    /// : une carte qui se complete n'est plus « à compléter », une carte de plus compte dans la DSN ; la page les peint
    /// sans relire le mois. Leur refus se lit a leur place. Absentes quand rien n'y change, ou quand la carte est partie
    /// dans un autre mois.
    #[serde(skip_serializing_if = "Option::is_none")]
    etat_du_mois: Option<crate::enveloppe::Reponse>,
    /// Quand la carte s'est ecrite ; `null` quand rien n'a change (rien n'est ecrit).
    #[serde(with = "socle::paris::ecrit::seconde::option")]
    enregistre_a: Option<socle::paris::Moment>,
    /// La note que la page montre telle quelle (`enveloppe::enregistre_dit`).
    enregistre_dit: String,
    /// LA CARTE ECRITE RENDUE (`etapes::CarteRendue`), telle que la compagnie l'a apres cette ecriture : ses gestes, et
    /// ses etats ou leur refus.
    carte: crate::etapes::CarteRendue,
}

/// LA NOTE D'UNE CARTE ECRITE (`enregistre_dit`) : l'heure, ou que rien n'a change, et, quand il lui manque un fait,
/// que la valider attend qu'elle soit complete.
fn note_de_la_carte(enregistre_dit: String, a_completer: bool) -> String {
    if a_completer { format!("{} — {}", enregistre_dit, A_COMPLETER_DIT) } else { enregistre_dit }
}
const A_COMPLETER_DIT: &str = "Un engagement au moins reste à compléter avant de le valider : sa carte dit ce qui manque.";

/// LA CARTE PROPOSEE A UN AUTRE SALARIE, copiee d'un engagement du mois (`copier-engagement`,
/// `Brouillon::proposee_a_un_autre_salarie`) : la carte neuve telle qu'elle s'ouvre, et le geste qui l'ecrit
/// (`enregistrer-saisie` sur une carte neuve, avec les changements qui la font, ceux-la memes dont la carte montree est
/// faite). Rien n'est ecrit : elle s'ecrit a son premier changement, qui s'ajoute aux siens.
///
/// Carte proposée à un autre salarié : la copie d'un engagement du mois, lignes et rubriques comprises, sans son
/// salarié, son métier et son niveau, ni ce qui est au salarié ou à un acte, `Brouillon::proposee_a_un_autre_salarie` :
/// les changements qui la font d'une carte neuve ; la route `copier-engagement` la rend avec le geste qui l'écrit,
/// `enregistrer-saisie` sur une carte neuve. Ni la copie d'une paie versée, `Copie` d'une pièce importée, ni une copie
/// de compagnie, `SorteDeCopie`.
#[derive(Debug, Serialize)]
struct CarteProposee {
    phrase: Phrase,
    brouillon: Brouillon,
    /// Ce qu'elle montre tant qu'elle n'a pas de paie (`CasesDeLaSaisie` : ses lignes, qu'elle porte, sans « + une
    /// ligne » avant son salarie).
    ouvertes: CasesDeLaSaisie,
    enregistrer: crate::etapes::Action,
    /// La carte rendue (`etapes::CarteRendue`) : neuve, rien ne l'a ecrite.
    carte: crate::etapes::CarteRendue,
}

/// UN CONTRAT D'USAGE REPRIS D'UN AUTRE LOGICIEL QUI COURT SUR LE MOIS, qu'aucun engagement de l'écran ne reprend encore,
/// et le geste qui le reprend.
#[derive(Debug, Serialize)]
struct EnCours {
    salarie: IdSalarie,
    nom: String,
    spectacle: Option<droit::contexte::IdSpectacle>,
    contrat: Periode,
    numero: NumeroContrat,
    depuis: Option<Mois>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    taux_cachet: Option<MontantUnitaire>,
    /// LE GESTE QUI LE REPREND, « Reprendre » : l'engagement d'une carte neuve, ecrit par `enregistrer-saisie` avec les
    /// changements qui le font (`reprise`).
    reprendre: crate::etapes::Action,
}

/// L'ENGAGEMENT D'UN CONTRAT EN COURS, pour le fichier du mois (une carte neuve de CDDU : un contrat qui continue ici est
/// un contrat d'usage, `importe::Importe::continue_apres` : jamais un permanent), les changements qui le font : le contrat
/// tel qu'il a ete signe (son salarie, son spectacle, ses bornes, son numero), et une ligne de cachets a dater, au taux
/// `taux`, sans quantite (aucun cachet n'est encore dit : la case est vide, pas zero).
fn reprise(ctx: &Contexte, mois: Mois, salarie: &IdSalarie, spectacle: Option<&droit::contexte::IdSpectacle>, contrat: &Periode, numero: &NumeroContrat, taux: Option<MontantUnitaire>) -> R<crate::etapes::Action> {
    use engagement::carte::Changement;
    let code = const { droit::catalogue::CodeDeRubrique::du_moteur("cachet") };
    let mut ligne = engagement::ligne::LigneDonnee::neuve(&ctx.lu.catalogues()?.rubrique_a_saisir(&code, &mois.premier_jour())?)?;
    ligne.taux = Some(taux);
    let changements = engagement::carte::Changements::de(vec![
        Changement::Salarie(Some(salarie.clone().into())),
        Changement::Spectacle(spectacle.map(|s| s.clone().into())),
        // La carte du mois les ecrit en deux cases.
        Changement::Debut(Some(contrat.debut())),
        Changement::Fin(Some(contrat.fin())),
        Changement::Numero(Some(numero.clone())),
        Changement::Lignes(Some(vec![ligne])),
    ]);
    Ok(crate::etapes::action(Route::EnregistrerSaisie, ChargeCase { mois, carte: CarteVisee::Neuve(NatureDeContrat::CdduSpectacle), changements }, None, "Reprendre".into()))
}

#[derive(Debug, Serialize)]
struct ContratsEnCours {
    phrase: Phrase,
    mois: Mois,
    contrats: Vec<EnCours>,
    reprise: Option<String>,
    /// Les cases de la nature de chaque contrat a reprendre (`SaisieDuMois::cartes_des_natures`) : sa carte s'y dessine.
    cartes_des_natures: Vec<engagement::carte::NatureDecrite<crate::catalogue::Forme>>,
}

/// Les cases de la carte de chacune des natures `natures` (`catalogue::natures_des_cartes`), dans l'ordre du catalogue.
pub(crate) fn cartes_des_natures(natures: &[NatureDeContrat]) -> R<Vec<engagement::carte::NatureDecrite<crate::catalogue::Forme>>> {
    Ok(crate::catalogue::natures_des_cartes()?.into_iter().filter(|d| natures.contains(&d.nature)).collect())
}

/// UN CONTRAT QUI TOUCHE UN MOIS PASSE, tel que le calendrier le montre. LECTURE SEULE, ET UN PLANCHER : c'est ce que la
/// compagnie a declare, pas la position du salarie.
#[derive(Debug, Serialize)]
struct Passe {
    dit: String,
    salarie: IdSalarie,
    nom: String,
    periode: Periode,
    /// Ses cachets, ses heures et ses jours du mois ; ce que les pieces taisent est vide.
    #[serde(flatten)]
    activite: ActiviteDuMois,
    titre: Option<String>,
    numero_objet: Option<NumeroObjetSpectacle>,
    spectacle: Option<droit::contexte::IdSpectacle>,
    dates: Vec<Jour>,
    source: SourceDuContratPasse,
}

/// D'OU LE CALENDRIER TIENT UN CONTRAT PASSE : un engagement du logiciel (`paie`), ou l'historique de l'ancien logiciel
/// (`historique`).
///
/// D'où le calendrier tient un contrat passé : un engagement, l'historique ; un engagement du logiciel (`paie`) ou
/// l'historique de l'ancien logiciel (`historique`) ; que porte un contrat de `contrats-passes` (`routes::mois`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum SourceDuContratPasse {
    Paie,
    Historique,
}

#[derive(Debug, Serialize)]
struct ContratsPasses {
    phrase: Phrase,
    mois: Mois,
    contrats: Vec<Passe>,
    /// Les contrats repris qui ne se lisent pas, une phrase chacun : ils ne ferment pas le reste.
    non_lus: Vec<String>,
    rien_dit: &'static str,
}

/// Une ligne de la carte dont le taux change, pour le montant vise. TRAVAIL A FAIRE (chaine A) : les taux et la rubrique
/// se lisent de la saisie, telle que son fichier l'ecrit.
#[derive(Debug, Serialize)]
struct TauxQuiChange {
    rang: engagement::ligne::RangDeLigne,
    rubrique: droit::catalogue::CodeDeRubrique,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    taux_avant: Option<MontantUnitaire>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    taux: Option<MontantUnitaire>,
}

/// Ce qui a change, pour l'engagement ajuste : son salaire du mois s'il change, ses lignes dont le taux change.
#[derive(Debug, Serialize)]
struct CeQuiChange {
    index: RangDansLeMois,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "salaire_qui_change")]
    salaire_mensuel: Option<Option<MontantUnitaire>>,
    lignes: Vec<TauxQuiChange>,
}

/// CE QUE CHANGE LA FACTURE D'UNE LIGNE DE FRAIS (`la_facture`), dit en une phrase ; rien n'est ecrit.
#[derive(Debug, Serialize)]
struct LaFacture {
    phrase: Phrase,
}

/// LE MONTANT VISE (`ajuster`) : d'ou l'on part, et, quand un montant se vise, ce qui est atteint et le taux qu'il
/// faudrait ; rien n'est ecrit.
#[derive(Debug, Serialize)]
struct Ajuste {
    phrase: Phrase,
    /// Ce que la carte, ou sa ligne, offre de viser (`engagement::viser::offertes`), dans son ordre (le premier est choisi
    /// d'avance), chacun tel qu'il est avant la visee.
    depart: Vec<Depart>,
    /// Sans montant, les mots de la boîte qui le vise, autour de sa case et de sa liste : « Viser [ ] € de [ ▾ ] ».
    #[serde(skip_serializing_if = "Option::is_none")]
    viser: Option<MotsDeLaVisee>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trouve: Option<Trouve>,
}

/// LES MOTS DE LA BOÎTE DU MONTANT VISÉ : avant sa case, entre sa case et la liste de ce qui se vise, et son bouton.
///
/// Mots de la boîte du montant visé, autour de sa case et de la liste de ce qui se vise : « Viser [ ] € de [ ▾ ] »),
/// que rend la route `ajuster` sans montant.
#[derive(Debug, Serialize)]
struct MotsDeLaVisee {
    avant: &'static str,
    entre: &'static str,
    bouton: &'static str,
}
const MOTS_DE_LA_VISEE: MotsDeLaVisee = MotsDeLaVisee { avant: "Viser", entre: "€ de", bouton: "OK" };

/// UN MONTANT QUI SE VISE, D'OU L'ON PART : ce qu'il est (`Cible`, son code et son libelle), et combien il fait
/// aujourd'hui ; pour une ligne, ce qu'elle ajoute a la carte.
#[derive(Debug, Serialize)]
struct Depart {
    cible: Cible,
    libelle: &'static str,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    montant: Montant,
}

/// CE QUE LA VISEE A TROUVE : ce qui est atteint, l'ecart au centime, le taux qu'il faudrait.
#[derive(Debug, Serialize)]
struct Trouve {
    cible: Cible,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    vise: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    atteint: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    ecart: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    facteur: Coefficient,
    tours: usize,
    /// LES CHANGEMENTS QUI L'ECRIVENT, a ajouter a ceux d'`enregistrer-saisie` sur la carte : le taux de chaque ligne
    /// qui change (`engagement::carte::GesteDeLigne::Taux`), puis le salaire du mois s'il change.
    changements: Vec<engagement::carte::Changement<engagement::ligne::LigneDonnee, String, String, String, engagement::carte::GesteDeLigne>>,
    engagements: [CeQuiChange; 1],
    paies: [VuePaie; 1],
}

// ------------------------------------------------------------------ les routes

/// Une route de ce module.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    let compagnie = || variables_de_la_compagnie(&ctx.lu);
    match porte.route {
        Route::Saisie => en_json(saisie(ctx, &compagnie(), charge.lire::<ChargeMois>()?.mois)?),
        Route::Apercu => {
            let c: ChargeApercu = charge.lire()?;
            let rendues = match &c.engagement {
                Some(id) => Rendues::Seule(id),
                None => Rendues::Toutes,
            };
            en_json(apercu(ctx, &compagnie(), c.mois, rendues)?)
        }
        Route::TrousseDesCartes => en_json(trousse_des_cartes(ctx, charge.lire::<ChargeMois>()?.mois)?),
        Route::ContratsEnCours => en_json(contrats_en_cours_route(ctx, charge.lire::<ChargeMois>()?.mois)?),
        Route::ContratsPasses => en_json(contrats_passes_route(ctx, &compagnie(), charge.lire()?)?),
        Route::EnregistrerSaisie => en_json(enregistrer_saisie(ctx, &compagnie(), charge.lire()?)?),
        Route::CopierEngagement => en_json(copier_engagement(ctx, charge.lire()?)?),
        Route::Ajuster => en_json(ajuster(ctx, &compagnie(), charge.lire()?)?),
        Route::LaFacture => en_json(la_facture(ctx, &compagnie(), charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

macro_rules! dites {
    ($($t:ty),* $(,)?) => {
        $(impl Dite for $t {
            fn phrase(&self) -> &Phrase {
                &self.phrase
            }
        })*
    };
}

dites!(SaisieDuMois, TrousseDesCartes, ContratsEnCours, ContratsPasses, CarteEcrite, CarteProposee, Ajuste, LaFacture, Apercu);

// ------------------------------------------------------------------ outils



// ============================================================ la saisie

/// LES ENGAGEMENTS DU MOIS TELS QUE L'ECRAN LES OUVRE, chacun lu seul (`engagement::lue_sans_paie` : une paie ne lit
/// que son engagement et la fiche de son salarie) : ses lignes telles que le moteur les a comprises (`lignes_affichees`),
/// et, dans le meme ordre, ce qui lui manque pour se lire (`None` : rien). Un engagement qui ne se lit pas encore (une
/// saisie pas finie, une case de la fiche de son salarie) se rend tel qu'il est ecrit, avec sa phrase : ouvrir le mois
/// n'est pas payer, et le refus vient au calcul de sa paie (`apercu`, `valider-engagement`), pas aux autres. Ce qui ne
/// se lit pas pour un engagement sans etre un manque (un fichier livre) refuse sa carte, et elle seule ; seul le disque
/// qui refuse remonte.
fn avec_les_lignes_calculees_des_permanents(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, saisie: VueDuMois) -> R<(VueDuMois, Vec<R<Option<ACompleter>>>)> {
    let sans_engagement = VueDuMois { engagements: Vec::new(), ..saisie.clone() };
    let mut engagements = Vec::new();
    let mut a_completer = Vec::new();
    for e in &saisie.engagements {
        let seul = VueDuMois { engagements: vec![e.clone()], ..sans_engagement.clone() };
        let mut resolu = e.clone();
        let lue = engagement::lue_sans_paie(ctx, compagnie, &seul).and_then(|paies| {
            for p in &paies {
                // Les lignes d'un permanent sont CALCULEES, pas saisies.
                if !p.engagement.nat()?.mensuelle() {
                    resolu.lignes = Some(lignes_affichees(p, e.lignes()));
                }
            }
            Ok(())
        });
        match lue {
            Ok(()) => a_completer.push(Ok(None)),
            Err(m) if m.vient_du_disque() => return Err(m),
            Err(m) if m.dit_un_manque() => a_completer.push(ACompleter::de(&m).map(Some)),
            Err(m) => a_completer.push(Err(m)),
        }
        engagements.push(resolu);
    }
    Ok((VueDuMois { engagements, ..saisie }, a_completer))
}

/// Ce que dit, a l'ecran, la case d'une ligne de frais (`engagement::ligne::Marques::cases`) ; `None` pour l'amplitude,
/// qui n'est pas une case de frais : sa colonne prend le titre que la convention lui donne (`tete_de_l_amplitude`).
fn libelle_de_case(case: engagement::CaseCochee) -> Option<&'static str> {
    use engagement::CaseCochee as K;
    Some(match case {
        K::Paris => "Paris ou petite couronne",
        K::Restaurant => "contraint d'aller au restaurant",
        K::Loge => "hôtel payé par la compagnie",
        K::MidiOffert => "repas de midi payé par la compagnie",
        K::SoirOffert => "repas du soir payé par la compagnie",
        K::Amplitude => return None,
    })
}

/// LE TITRE DE LA COLONNE D'UNE CASE QU'UN JOUR D'UN FRAIS COCHE, dans son « Détail » (maquettes validees par Leandre le
/// 02/12/2026 : « Au restaurant », « Paris ou petite couronne ») : le libelle de la case,
/// capitalise ; ce que la compagnie paie elle-meme un jour a l'etranger, sous son titre commun
/// (`groupe_de_la_case_du_jour`), dans les mots de l'arrete du 3 juillet 2006, art. 2 (« logé gratuitement », « nourri
/// à l'un des repas du midi ou du soir », `atelier/reference/sources/arrete-2006-indemnites-de-mission/`).
fn titre_de_la_case_du_jour(case: engagement::CaseCochee) -> Option<String> {
    use engagement::CaseCochee as K;
    match case {
        K::Loge => Some("Logé".to_string()),
        K::MidiOffert => Some("Nourri le midi".to_string()),
        K::SoirOffert => Some("Nourri le soir".to_string()),
        autre => libelle_de_case(autre).map(socle::texte::capitaliser),
    }
}

/// LE TITRE COMMUN de colonnes voisines du « Détail », au-dessus d'elles : ce que la compagnie paie elle-meme un jour a
/// l'etranger (maquette validee par Leandre le 02/12/2026 : « Directement par la compagnie ») ; `None` ailleurs.
fn groupe_de_la_case_du_jour(case: engagement::CaseCochee) -> Option<&'static str> {
    use engagement::CaseCochee as K;
    matches!(case, K::Loge | K::MidiOffert | K::SoirOffert).then_some("Directement par la compagnie")
}

/// LES LIGNES DE PAIE TELLES QUE LE MOTEUR LES A COMPRISES. `remuneration` suit les lignes du fichier une a une
/// (`calcul::lignes_brut`) ; la part d'un frais au-dela de sa limite, que le moteur pose apres elles
/// (`engagement::frais_au_dela`), ne se montre pas en ligne de saisie, et la ligne garde le taux saisi
/// (`ligne::Marques::taux_saisi`). Une ligne en unites ou de frais prend la quantite et le taux que le calcul a lus (le
/// tarif de la convention d'un repas qui ne dit pas le sien) ; le reste de la ligne du fichier se garde (ses heures, ses
/// cases de frais, ses jours et son lieu ; une ligne en pourcentage, au montant ou en avantage en nature telle quelle) :
/// la page le relit pour le remettre dans ses champs.
fn lignes_affichees(p: &engagement::calcul::Paie, brutes: &[LignePaie]) -> Vec<LignePaie> {
    let mut out = Vec::new();
    // Une mention ne paie rien : elle n'a pas de ligne de remuneration (`Engagement::mentions`), et se garde telle
    // quelle, a sa place ; les autres suivent les lignes de remuneration une a une.
    let mut payees = p.remuneration.iter().enumerate();
    for src in brutes {
        if !src.paie() {
            out.push(src.clone());
            continue;
        }
        let Some((i, l)) = payees.next() else { break };
        let marques = p.engagement.lignes.get(i).and_then(|x| x.marques());
        let saisi = marques.and_then(|m| m.taux_saisi);
        // Une ligne de frais dont des jours se paient a part (coupes a leur limite) garde la quantite saisie.
        let quantite = marques.and_then(|m| m.quantite_saisie).or_else(|| l.paiement.quantite());
        let taux = match saisi {
            Some(t) => Some(t),
            None => l.paiement.taux().par_unite(),
        };
        out.push(match src.clone() {
            LignePaie::Unites(x) => LignePaie::Unites(engagement::ligne::Unites { quantite, taux, ..x }),
            LignePaie::UnitesEtHeures(x) => LignePaie::UnitesEtHeures(engagement::ligne::UnitesEtHeures { quantite, taux, ..x }),
            LignePaie::Frais(x) => LignePaie::Frais(engagement::ligne::Frais { quantite, taux, ..x }),
            autre => autre,
        });
    }
    out
}

/// La route `saisie`.
fn saisie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois) -> R<SaisieDuMois> {
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    // UN MOIS DONT LE FICHIER D'ENGAGEMENTS NE SE LIT PAS (« Vide et illisible ») se montre et dit quoi faire : ses cartes
    // ne se devinent pas, et rien ne s'y ajoute (une carte neuve recrirait le fichier).
    if let Some((_, e)) = stock.fichiers_illisibles().find(|(m, _)| *m == mois) {
        return Ok(SaisieDuMois {
            cartes_des_natures: Vec::new(),
            routes_des_cartes: ROUTES_DES_CARTES,
            mois,
            phrase: socle::phrase!("{}", e.phrase),
            importes_titre: "Importé",
            importes_dit: String::new(),
            importes: Vec::new(),
            ferme_aux_neufs: None,
            vide_dit: "",
            demo: None,
            ajouter: None,
            saisie: VueDuMois::vide(mois),
            adresses: Vec::new(),
            gestes: Vec::new(),
            a_completer: Vec::new(),
            rubriques: Vec::new(),
            ouvertes: Vec::new(),
            fermees: Vec::new(),
            se_revalide_en_partant: Vec::new(),
        });
    }
    let existe = stock.a_une_saisie(mois)?;
    // Un mois neuf s'ouvre VIDE, avec le dernier taux saisi (`squelette`) ; un mois que des engagements touchent, tel qu'ils
    // le montrent.
    // Ce qui ne se pre-remplit pas ne ferme pas le mois : la phrase de la route le dit (`ne_se_preremplit`).
    let mut ne_se_preremplit = Vec::new();
    let (ecrite, au_dossier) = ecrite_du_mois(ctx, &stock, mois, &mut ne_se_preremplit)?;
    // Une carte neuve prend ses lignes du mois tel qu'il est valide : un brouillon ne propose rien aux autres.
    if let Err(e) = lignes_preremplies(ctx, &ecrite) {
        ne_se_preremplit.push(e.phrase);
    }
    // Une carte validee qu'on modifie se montre par son brouillon, a sa place (`avec_les_brouillons`) ; celle dont le
    // brouillon ne se lit pas, telle qu'elle est validee, et son refus se dit dans la phrase du mois.
    let (saisie, brouillons_refuses) = match au_dossier {
        true => {
            let b = avec_les_brouillons(ctx, &stock, mois, ecrite)?;
            (b.vue, b.refuses)
        }
        false => (ecrite, Vec::new()),
    };
    // LES ENGAGEMENTS IMPORTES QUI TOUCHENT LE MOIS, en cartes fermees : ils se lisent, rien ne les calcule
    // (`import::mois`). Un mois qui en porte ne recoit pas d'engagement neuf : `ferme_aux_neufs` est la phrase qui le
    // dit (`null` : le mois en recoit). Un engagement importe qui ne se lit pas se met de cote : son refus se dit dans la
    // phrase du mois, les autres se montrent.
    let import::mois::CartesImportees { cartes: importes, de_cote: importes_de_cote } = import::mois::cartes(ctx, mois)?;
    let ferme = ferme_aux_neufs(ctx, mois)?;
    let clos = exercice_clos_dit(ctx, mois)?;
    // Un mois importe ou d'un exercice cloture ne recoit pas d'engagement neuf : « + un engagement » n'y est pas.
    let ajouter = (ferme.is_none() && clos.is_none()).then_some(AJOUTER);
    // CE QUE L'ECRAN DIT DE LA SAISIE : pour un mois importe, `ferme_aux_neufs` ; pour un exercice cloture, qu'il l'est.
    let phrase = match (&ferme, &clos, existe) {
        (Some(f), _, _) => socle::phrase!("{}", f),
        (None, Some(c), _) => socle::phrase!("{}", c),
        (None, None, true) => Phrase::fixe("Saisie chargée. L'enregistrement est automatique."),
        (None, None, false) => Phrase::fixe("Nouveau mois — l'enregistrement est automatique dès la première saisie."),
    };
    let phrase = match ne_se_preremplit.is_empty() {
        true => phrase,
        false => Phrase::jointes([phrase, socle::phrase!("Le taux d'un cachet neuf ne se pré-remplit pas : {}", ne_se_preremplit.join(" "))], " "),
    };
    let p = engagement::permanents::Permanents::de(ctx, &socle::date::Periode::du_mois(mois))?;
    // L'en-tete des cartes importees : son titre, et combien d'engagements viennent de l'ancien logiciel.
    let n_importes = importes.len();
    let vide_dit = crate::ouverture::aide(if n_importes > 0 { "importes" } else { aide_du_mois_vide(&p) })?;
    let demo = crate::accueil::suppression::mention(&ctx.racine)?.and_then(|m| m.du_mois(mois).map(str::to_string));
    let (saisie, a_completer) = avec_les_lignes_calculees_des_permanents(ctx, compagnie, saisie)?;
    // LES VERSEMENTS DE RAPPELS D'UN CONTRAT FINI sont des cartes du mois comme les autres, apres les engagements
    // (`engagement::etats::cartes_de_l_ecran`) : ce qui leur manque se dit dans l'apercu, a leur calcul.
    let ecran = engagement::etats::cartes_de_l_ecran(ctx, mois)?;
    let objets: Vec<(AdresseDeLaCarte, engagement::stock::Objet)> = ecran.adresses.iter().cloned().zip(ecran.objets).collect();
    let (mut saisie, lues, mut adresses) = par_date(ctx, saisie, a_completer, ecran.adresses);
    // LES GESTES DE CHAQUE CARTE, tires de son adresse et de ce qui est ecrit (`gestes_de_l_objet`) : aucun calcul ne
    // les retire ; seul ce qui manque a la carte lui ote « Valider l'engagement », plus bas.
    let mut gestes = Vec::with_capacity(adresses.len());
    for a in &adresses {
        let o = objets.iter().find(|(b, _)| b == a).map(|(_, o)| o).ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une carte du mois n'a pas son engagement.")))?;
        gestes.push(gestes_de_l_objet(o, mois, a));
    }
    // CE QUE CHAQUE CARTE MONTRE, pour elle seule : ce qui lui manque, ses cases si elle est ouverte, si elle se revalide
    // en partant. Un engagement valide qu'on modifie se montre par son brouillon, sans `valide` : validee, sa carte est
    // fermee. UNE CARTE QUI NE SE LIT PAS se ferme, avec ses gestes, et sa phrase se dit dans celle du mois ; les autres
    // se lisent. Seul le disque qui refuse remonte.
    let mut fermees = Vec::with_capacity(adresses.len());
    let mut ouvertes = Vec::with_capacity(adresses.len());
    let mut se_revalide_en_partant = Vec::with_capacity(adresses.len());
    let mut a_completer = Vec::with_capacity(adresses.len());
    let mut sans_adresse: Vec<String> = ecran.versements_sans_adresse.into_iter().chain(brouillons_refuses.into_iter().map(|c| c.refus)).chain(importes_de_cote).map(|e| e.phrase).collect();
    for ((c, lue), a) in saisie.engagements.iter_mut().zip(lues).zip(&adresses) {
        let fermee = c.valide.is_some();
        let montree = lue.and_then(|manque| {
            let cases = (!fermee).then(|| CasesDeLaSaisie::de(ctx, c)).transpose()?;
            // Une carte a refaire ne se revalide pas d'elle-meme : c'est la personne qui dit qu'elle est complete.
            let a_refaire = objets.iter().any(|(b, o)| b == a && o.brut.a_refaire.is_some());
            let se_revalide = !a_refaire && c.nature.map(|n| n.proprietes()).transpose()?.is_some_and(|n| n.mensuelle());
            Ok((manque, cases, se_revalide))
        });
        match montree {
            Ok((manque, cases, se_revalide)) => {
                if let Some((_, o)) = objets.iter().find(|(b, _)| b == a) {
                    sans_adresse.extend(o.brut.a_refaire.as_ref().map(|r| format!("{} : {}", engagement::etats::qui_de(ctx, o), r.dit())));
                }
                a_completer.push(manque);
                ouvertes.push(cases);
                fermees.push(fermee);
                se_revalide_en_partant.push(se_revalide);
            }
            Err(e) if e.vient_du_disque() => return Err(e),
            Err(e) => {
                let qui = match objets.iter().find(|(b, _)| b == a) {
                    Some((_, o)) => engagement::etats::qui_de(ctx, o),
                    None => qui_de_la_carte(ctx, c),
                };
                sans_adresse.push(format!("{} : {}", qui, e.phrase));
                *c = SaisieCarte { valide: c.valide.take(), ..SaisieCarte::default() };
                a_completer.push(None);
                ouvertes.push(None);
                fermees.push(true);
                se_revalide_en_partant.push(false);
            }
        }
    }
    // UNE CARTE QUI NE SE LIT PAS reste une carte, fermee, avec son adresse et ses gestes (`stock::CarteRefusee`) :
    // `etat-par-engagement` rend le refus de son calcul, a sa place. Celle qui n'a pas d'adresse (pas de numero, ou le
    // meme qu'une autre), et le versement dont le contrat n'en a pas, se disent dans la phrase du mois.
    for c in ecran.refusees {
        let valide = c.validee();
        match c.adresse {
            Some(a) => {
                saisie.engagements.push(SaisieCarte { valide, ..SaisieCarte::default() });
                gestes.push(gestes_de_l_objet(&c.objet, mois, &a));
                adresses.push(a);
                ouvertes.push(None);
                fermees.push(true);
                se_revalide_en_partant.push(false);
                a_completer.push(None);
            }
            None => sans_adresse.push(c.refus.phrase),
        }
    }
    for (v, a) in ecran.versements {
        gestes.push(gestes_du_versement(&v, mois, &a));
        // Un versement valide qu'on modifie se montre par son brouillon, qui garde sa validation : il est ouvert. Celui
        // dont le brouillon ne se lit pas se ferme, avec ses gestes, et sa phrase se dit dans celle du mois.
        match carte_montree_du_versement(ctx, mois, &v) {
            Ok((carte, brouillon)) => {
                let fermee = carte.valide.is_some() && brouillon.is_none();
                ouvertes.push((!fermee).then(|| CasesDeLaSaisie::du_versement(&carte)));
                fermees.push(fermee);
                saisie.engagements.push(carte);
            }
            Err(e) if e.vient_du_disque() => return Err(e),
            Err(e) => {
                sans_adresse.push(format!("{} : {}", qui_de_la_carte(ctx, &v.carte), e.phrase));
                ouvertes.push(None);
                fermees.push(true);
                saisie.engagements.push(SaisieCarte { valide: v.carte.valide.clone(), ..SaisieCarte::default() });
            }
        }
        se_revalide_en_partant.push(false);
        a_completer.push(None);
        adresses.push(a);
    }
    // UNE CARTE A QUI IL MANQUE UNE CASE n'a pas « Valider l'engagement » : ce qui lui manque, qu'on vient de lire, le
    // ferait refuser.
    let gestes: Vec<_> = gestes.into_iter().zip(&a_completer).map(|(g, manque)| g.avec_ce_qui_manque(manque.is_some())).collect();
    // UNE PHRASE DITE UNE FOIS : les cartes qui attendent leur numero (`engagement::stock::AVANT_LES_NUMEROS`), et les
    // versements de leurs contrats, ont la meme pour toutes.
    let mut vues = std::collections::HashSet::new();
    sans_adresse.retain(|p| vues.insert(p.clone()));
    let phrase = match sans_adresse.is_empty() {
        true => phrase,
        false => Phrase::jointes([phrase, socle::phrase!("{}", sans_adresse.join(" "))], " "),
    };
    // ON NE CHARGE QUE CE QU'ON OUVRE : une carte fermee n'est que sa validation ; les formes de ses rubriques
    // (`formes-des-rubriques`) et les cases de sa nature (`cases-de-la-nature`) se lisent quand elle s'ouvre. Seules
    // viennent ici celles des cartes ouvertes et de la carte neuve.
    for (c, _) in saisie.engagements.iter_mut().zip(&fermees).filter(|(_, f)| **f) {
        *c = SaisieCarte { valide: c.valide.take(), ..SaisieCarte::default() };
    }
    let en_saisie = || saisie.engagements.iter().zip(&fermees).filter(|(_, f)| !**f).map(|(c, _)| c);
    let rubriques = crate::ouverture::rubriques_de_la_page(ctx, en_saisie().flat_map(|c| c.lignes.iter().flatten().map(|l| l.rubrique())))?;
    let montrees: Vec<NatureDeContrat> = en_saisie().filter_map(|c| c.nature).collect();
    let cartes_des_natures = cartes_des_natures(&montrees)?;
    Ok(SaisieDuMois {
        cartes_des_natures,
        routes_des_cartes: ROUTES_DES_CARTES,
        mois,
        phrase,
        importes_titre: if n_importes > 1 { "Importés" } else { "Importé" },
        importes_dit: format!("{} de l'ancien logiciel", socle::ecran::compte(n_importes, "engagement", "engagements")),
        importes,
        ferme_aux_neufs: ferme,
        vide_dit,
        demo,
        ajouter,
        saisie,
        adresses,
        gestes,
        a_completer,
        rubriques,
        ouvertes,
        fermees,
        se_revalide_en_partant,
    })
}

/// LE MOIS TEL QU'IL EST ECRIT (oui : au dossier), ou neuf : vide, avec le dernier taux saisi (`squelette`). Ce qui ne
/// se pre-remplit pas ne ferme pas le mois : sa phrase s'ajoute a `ne_se_preremplit`, et le mois s'ouvre vide.
fn ecrite_du_mois(ctx: &Contexte, stock: &engagement::stock::Stock, mois: Mois, ne_se_preremplit: &mut Vec<String>) -> R<(VueDuMois, bool)> {
    Ok(match stock.vue_du_mois(mois)? {
        Some(vue) => (vue, true),
        None => match engagement::stock::squelette(ctx, mois) {
            Ok(vue) => (vue, false),
            Err(e) => {
                ne_se_preremplit.push(e.phrase);
                (VueDuMois::vide(mois), false)
            }
        },
    })
}

/// Le bouton qui ouvre une carte neuve, sous les cartes du mois.
const AJOUTER: &str = "+ un engagement";

/// L'aide d'un mois vide (`ouverture::AIDES`) : celle qui nomme le salaire mensuel d'un permanent quand le mois en propose
/// ou en paie un.
fn aide_du_mois_vide(p: &engagement::permanents::Permanents) -> &'static str {
    if p.ouverts() { "apercu_vide_permanents" } else { "apercu_vide" }
}

/// CE QU'UNE CARTE NEUVE DU MOIS PEUT ETRE (`NouvelleCarte`), depuis ce que le mois propose (`p`) et les lignes qu'une
/// carte neuve prend d'abord (`lignes_neuves`).
fn nouvelle_carte(ctx: &Contexte, mois: Mois, p: &engagement::permanents::Permanents, lignes_neuves: LignesPreremplies) -> R<NouvelleCarte> {
    // CE QUE LE MOIS PROPOSE D'UNE CARTE NEUVE : ses natures, lues sur le mois (`engagement::permanents`).
    let mut neuves = Vec::new();
    let mut offertes = Vec::new();
    let mut propose = std::collections::BTreeMap::new();
    for n in p.natures_neuves()?.iter() {
        neuves.push(n.cle);
        offertes.push(crate::ouverture::Choix::de(n.cle, &n.libelle));
        propose.insert(n.cle, Propose::de(engagement::proposees::proposees(ctx, Some(n.mensuelle()), None, None, &mois.premier_jour())?, &mois.premier_jour()));
    }
    // La case de la nature, quand plus d'une se choisit ce mois : de base, en tete de la carte.
    let au_choix = neuves.len() > 1;
    let nature = engagement::saisie::Champ::Nature;
    let mut choix: std::collections::BTreeMap<&'static str, ChoixDeLaCase> = crate::ouverture::choix_des_fiches(ctx)?.into_iter().map(|(k, l)| (k, ChoixDeLaCase::Liste(l))).collect();
    choix.insert(engagement::saisie::Champ::Metier.nom(), ChoixDeLaCase::ALaListe(crate::liste::CaseALaListe { liste: crate::liste::ListeLongue::Metiers { feminin: false }, choisi: None }));
    if au_choix {
        choix.insert(nature.nom(), ChoixDeLaCase::Liste(offertes));
    }
    let (brouillon, enregistrer) = carte_neuve(mois, NatureDeContrat::CdduSpectacle);
    Ok(NouvelleCarte {
        brouillon,
        enregistrer,
        nature: NatureDeContrat::CdduSpectacle,
        cases: if au_choix {
            vec![engagement::carte::CaseDecrite {
                cle: nature.nom(),
                libelle: engagement::carte::libelle(nature),
                exige: engagement::carte::Exige::Obligatoire,
                forme: crate::catalogue::Forme::de_la_case(nature),
                ouverte: engagement::carte::Ouverture::Toujours,
                place: engagement::carte::PlaceDeLaCase::Base,
            }]
        } else {
            Vec::new()
        },
        choix,
        natures: neuves,
        propose,
        // Une carte neuve n'a pas encore de paie ni de carte rendue : seules ses lignes neuves se pre-remplissent.
        prerempli: Prerempli { lignes: lignes_neuves, ..Prerempli::default() },
        carte: crate::etapes::CarteRendue::de(ctx, mois, crate::etapes::QuelleCarte::Neuve),
    })
}

/// CE QUI DESSINE UNE CARTE OUVERTE DU MOIS (`trousse-des-cartes`) : ce que la page lit a la premiere carte qui s'ouvre,
/// ou au clic de « + un engagement », et jamais en ouvrant le mois (on ne charge que ce qu'on ouvre) : les cases de toute
/// carte (`ouverture::CasesDesCartes`), et la carte neuve du mois (`NouvelleCarte`).
#[derive(Debug, Serialize)]
struct TrousseDesCartes {
    phrase: Phrase,
    mois: Mois,
    #[serde(flatten)]
    cases: crate::ouverture::CasesDesCartes,
    nouvelle_carte: NouvelleCarte,
}

/// La route `trousse-des-cartes`. Ce qu'une carte neuve ne pre-remplit pas, sa phrase le dit, comme celle de la saisie :
/// ses lignes neuves sont alors vides.
fn trousse_des_cartes(ctx: &Contexte, mois: Mois) -> R<TrousseDesCartes> {
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let mut ne_se_preremplit = Vec::new();
    let (ecrite, _) = ecrite_du_mois(ctx, &stock, mois, &mut ne_se_preremplit)?;
    let lignes_neuves = lignes_ou_vide(&lignes_preremplies(ctx, &ecrite), &mut ne_se_preremplit);
    let p = engagement::permanents::Permanents::de(ctx, &socle::date::Periode::du_mois(mois))?;
    let phrase = Phrase::fixe("Ce qui dessine une carte ouverte, et la carte neuve.");
    Ok(TrousseDesCartes {
        phrase: match ne_se_preremplit.is_empty() {
            true => phrase,
            false => Phrase::jointes([phrase, socle::phrase!("Le taux d'un cachet neuf ne se pré-remplit pas : {}", ne_se_preremplit.join(" "))], " "),
        },
        mois,
        cases: crate::ouverture::CasesDesCartes::de(ctx)?,
        nouvelle_carte: nouvelle_carte(ctx, mois, &p, lignes_neuves)?,
    })
}

/// L'ORDRE DES CARTES DU MOIS (Léandre, 04/12/2026 : « par date ») : par la premiere date du contrat de chaque
/// engagement (`Carte::debut_lu`), puis par le nom de son salarie ; une carte qui ne dit encore ni debut ni jour vient
/// apres les autres. Le tri est stable : deux cartes du meme salarie au meme debut gardent leur ordre. Chaque carte
/// garde son adresse (`AdresseDeLaCarte`) : seul l'ordre rendu change, les fichiers n'en savent rien.
fn par_date<T>(ctx: &Contexte, saisie: VueDuMois, a_completer: Vec<T>, adresses: Vec<AdresseDeLaCarte>) -> (VueDuMois, Vec<T>, Vec<AdresseDeLaCarte>) {
    let n = saisie.engagements.len();
    let nom = |e: &SaisieCarte| e.salarie.as_ref().and_then(|s| ctx.salaries.get(s)).and_then(|f| f.nomme());
    let mut cartes: Vec<_> = saisie.engagements.iter().cloned().zip(a_completer).zip(adresses).collect();
    cartes.sort_by_cached_key(|((e, _), _)| (e.debut_lu().is_none(), e.debut_lu(), nom(e)));
    let mut engagements = Vec::with_capacity(n);
    let mut manques = Vec::with_capacity(n);
    let mut ids = Vec::with_capacity(n);
    for ((e, m), id) in cartes {
        engagements.push(e);
        manques.push(m);
        ids.push(id);
    }
    (VueDuMois { engagements, ..saisie }, manques, ids)
}

// ------------------------------------------------------- les jours d'un engagement

/// Les jours travailles d'un engagement brut, AAAA-MM-JJ, tries : ceux de ses lignes de travail
/// (`engagement::dates_engagement`).
fn jours_joues(e: &SaisieCarte) -> Vec<Jour> {
    let mut jours: Vec<Jour> = e.dates().iter().map(|j| j.jour()).collect();
    jours.sort();
    jours
}

// ------------------------------------------------------------ les fichiers de mois

/// Les engagements que le mois montre (`engagement::stock::Stock::vue_du_mois`), avec la cle du salarie ; vide si aucun
/// engagement ne le touche. Une carte qui ne nomme pas son salarie est sautee.
pub(crate) fn engagements_du_mois(ctx: &Contexte, mois: Mois) -> R<Vec<(IdSalarie, SaisieCarte)>> {
    // Un mois sans saisie n'a aucun engagement.
    Ok(engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.vue_du_mois(mois)?.into_iter().flat_map(|data| data.engagements).filter_map(|e| Some((e.salarie.clone()?, e))).collect())
}

// ------------------------------------------------------------- contrats en cours

/// LES CONTRATS D'USAGE REPRIS D'UN AUTRE LOGICIEL QUI COURENT SUR `mois`. Un engagement d'ici commence un mois precedent
/// est deja a l'ecran de `mois` (un seul objet, lu dans le fichier du mois ou il commence : `engagement::stock`), comme
/// le contrat repris d'un permanent, qui continue dans son engagement (`engagement::importe`) ; ne restent que les
/// contrats d'usage que l'historique importe porte. Le geste qui le reprend (`reprendre`) n'est pas rendu quand un
/// engagement de l'ecran a son salarie, son debut et son numero. Jamais lu dans la DSN.
///
/// LE CONTRAT D'USAGE COMMENCE DANS L'ANCIEN LOGICIEL ET CONTINUE ICI (`engagement::importe::Importe::continue_apres`) :
/// ses mois verses sont importes, les suivants se paient ici, sous le numero et les dates que la DSN deposee lui a
/// donnes (regle 4). Le spectacle est celui de son numero d'objet, le cachet celui que l'ancien logiciel a paye ; son
/// engagement, pour le fichier du mois, est le contrat tel qu'il a ete signe, et une ligne de cachets a dater, au taux du
/// contrat, sinon au dernier saisi (la page ne choisit pas de taux ; un dossier qu'on ne sait pas relire, ou qui n'a
/// encore aucun cachet, R12, n'en propose aucun : la ligne reste a completer).
fn contrats_en_cours(ctx: &Contexte, mois: Mois) -> R<Vec<EnCours>> {
    let mut out: Vec<EnCours> = Vec::new();
    let mut deja: HashSet<(IdSalarie, Option<Jour>, Option<NumeroContrat>)> = HashSet::new();
    for (c, e) in engagements_du_mois(ctx, mois)? {
        deja.insert((c, e.debut_lu(), e.numero.clone()));
    }
    let mut vus: HashSet<(IdSalarie, Jour, NumeroContrat)> = HashSet::new();
    let regles = ctx.lu.regles()?;
    for i in engagement::importe::qui_continuent(&ctx.lu, mois)? {
        let b = i.objet().carte();
        // Un contrat qui continue ici porte le salarie, les bornes et le numero que la DSN deposee lui a donnes.
        let (Some(salarie), Some(contrat), Some(numero)) = (b.salarie.clone(), b.contrat()?.and_then(|c| c.fermee()), b.numero.clone()) else {
            return Err(erreur(Classe::Illisible, "Un contrat repris d'un autre logiciel ne dit pas son salarié, ses bornes ou son numéro : le reprendre à l'import."));
        };
        if !vus.insert((salarie.clone(), contrat.debut(), numero.clone())) {
            continue;
        }
        let fiche = ctx.fiche_de(&salarie)?;
        let derniere = i.paies().values().last();
        let numero_objet = match i.contrat().and_then(|c| c.numero_objet.as_ref()) {
            Some(n) => Some(n),
            None => derniere.and_then(|p| p.numero_objet.as_ref()),
        };
        let spectacle = numero_objet.and_then(|no| ctx.spectacles.iter().find(|(_, s)| s.numero_objet.dite().is_some_and(|n| n.meme(no))).map(|(k, _)| k.clone()));
        let taux_cachet = derniere
            .into_iter()
            .flat_map(|p| p.lignes.iter())
            .find(|l| l.rubrique.as_ref().is_some_and(|c| regles.de(c) == droit::catalogue::CACHET))
            .and_then(|l| match l.paiement {
                Some(engagement::ligne::PaiementDeLigne::Cachets(_, t)) => Some(t),
                _ => None,
            });
        let taux = match taux_cachet.filter(|t| !t.est_nul()) {
            Some(t) => Some(t),
            None => engagement::stock::dernier_taux(ctx)?,
        };
        // Un engagement de l'ecran le reprend deja : sa carte le montre.
        if deja.contains(&(fiche.id.clone(), Some(contrat.debut()), Some(numero.clone()))) {
            continue;
        }
        let reprendre = reprise(ctx, mois, &fiche.id, spectacle.as_ref(), &contrat, &numero, taux)?;
        out.push(EnCours { nom: ctx.nomme(&salarie), salarie: fiche.id, spectacle, contrat, numero, depuis: i.continue_apres()?, taux_cachet, reprendre });
    }
    Ok(out)
}

fn contrats_en_cours_route(ctx: &Contexte, mois: Mois) -> R<ContratsEnCours> {
    let contrats = contrats_en_cours(ctx, mois)?;
    // Ce que l'ecran dit en posant les contrats qui ne sont pas encore repris : qui, et que ses jours restent a poser.
    let de_mois = socle::texte::de(&mois.libelle(Graphie::Accentuee));
    let noms: Vec<&str> = contrats.iter().map(|c| c.nom.as_str()).collect();
    let reprise = match noms.len() {
        0 => None,
        1 => Some(format!("Contrat en cours repris : {} — poser ses jours {}.", noms[0], de_mois)),
        n => Some(format!("{} contrats en cours repris ({}) — poser leurs jours {}.", n, noms.join(", "), de_mois)),
    };
    let natures: Vec<NatureDeContrat> = contrats.iter().map(|_| NatureDeContrat::CdduSpectacle).collect();
    let cartes_des_natures = cartes_des_natures(&natures)?;
    Ok(ContratsEnCours { phrase: socle::phrase!("Contrats d'un mois passé à reprendre ce mois : {}.", contrats.len()), mois, contrats, reprise, cartes_des_natures })
}

// ------------------------------------------------------------- contrats passes


const TITRE_A_COMPLETER: &str = "A COMPLETER";
/// Les spectacles retrouves par leur cle ou par leur numero d'objet.
struct Spectacles<'a> {
    ctx: &'a Contexte,
    par_objet: HashMap<&'a NumeroObjetSpectacle, (&'a droit::contexte::IdSpectacle, &'a droit::fiche::ChampsSpectacle)>,
}

impl<'a> Spectacles<'a> {
    fn nouveau(ctx: &'a Contexte) -> Spectacles<'a> {
        let mut par_objet = HashMap::new();
        for (k, v) in &ctx.spectacles {
            if let Some(n) = v.numero_objet.dite() {
                par_objet.entry(n).or_insert((k, v));
            }
        }
        Spectacles { ctx, par_objet }
    }

    /// Le spectacle de cle `x`, sinon de numero d'objet `x` (le texte qu'un engagement ecrit de son spectacle) : sa cle et
    /// sa fiche.
    fn trouver(&self, x: &str) -> Option<(&'a droit::contexte::IdSpectacle, &'a droit::fiche::ChampsSpectacle)> {
        self.ctx.spectacles.get_key_value(x).or_else(|| self.par_objet.iter().find_map(|(n, v)| (***n == *x).then_some(*v)))
    }
}

/// Le titre de la fiche, sinon le numero d'objet ; rien si ni l'un ni l'autre n'est dit.
fn titre_de(spec: Option<&droit::fiche::ChampsSpectacle>, numero: Option<&str>) -> Option<String> {
    match spec.and_then(|s| s.titre.remplie()).map(str::trim).filter(|t| !t.is_empty() && *t != TITRE_A_COMPLETER) {
        Some(t) => Some(t.to_string()),
        None => numero.map(String::from),
    }
}

/// Le nombre de cachets d'un engagement : la somme des quantites de ses lignes dont la rubrique est un cachet (une case
/// vide n'en compte aucun).
fn cachets_de(ctx: &Contexte, e: &SaisieCarte) -> R<Cachets> {
    let mut cachets = Cachets::ZERO;
    for l in e.lignes() {
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
        if let Some(engagement::ligne::QuantiteDeLigne::Cachets(q)) = l.quantite(r.unite) {
            cachets += q;
        }
    }
    Ok(socle::grandeurs::sans_zero(cachets))
}

/// Ce qu'une ligne de la liste dit d'un contrat passe : ses bornes, ses cachets et ses heures, quand ils sont dits.
fn dit_du_contrat(periode: &Periode, cachets: Option<Cachets>, heures: Option<Heures>) -> String {
    use socle::grandeurs::ecrit::sans_zero::dit as nombre;
    let mut dit = format!("{}→{}", periode.debut().jj_mm(), periode.fin().jj_mm());
    if let Some(c) = cachets {
        let c = c.max(Cachets::ZERO);
        dit.push_str(&format!(" · {} {}", nombre(c), if c > Cachets::UN { "cachets" } else { "cachet" }));
    }
    if let Some(h) = heures.filter(|h| *h > Heures::ZERO) {
        dit.push_str(&format!(" + {} h", nombre(h)));
    }
    dit
}

/// UNE LIGNE DU CALENDRIER : un mois verse d'un engagement importe, aux dates du mois dans le contrat, comme le registre
/// de l'import l'atteste (`Importe::mois_par_mois`), ou le contrat entier que rien ne paie ; avec l'activite que les
/// pieces disent du mois (`Importe::activite_du_mois`). Ce que les pieces ne disent pas reste vide.
struct Atteste {
    salarie: IdSalarie,
    periode: Periode,
    numero_objet: Option<NumeroObjetSpectacle>,
    activite: ActiviteDuMois,
}

/// Les contrats que les engagements importes attestent ; un contrat sans ses bornes ne se place dans aucun mois. LE
/// CALENDRIER SE LIT TOUJOURS : un engagement importe dont la carte ne se lit pas ne ferme que lui, et se dit (la
/// seconde liste : une phrase par engagement) ; une panne remonte.
fn historique(ctx: &Contexte) -> R<(Vec<Atteste>, Vec<String>)> {
    let (mut out, mut non_lus) = (Vec::new(), Vec::new());
    for i in engagement::importe::tous(&ctx.lu)? {
        let Some(salarie) = i.objet().carte().salarie.clone() else { continue };
        match attestes_par(&i, &salarie) {
            Ok(a) => out.extend(a),
            Err(e) if e.dit_un_manque() => non_lus.push(format!("Un contrat repris de {} ne se lit pas : {}", ctx.nomme(&salarie), e.phrase)),
            Err(e) => return Err(e),
        }
    }
    Ok((out, non_lus))
}

/// Ce que l'engagement importe `i` du salarie `salarie` atteste, pour le calendrier : chaque mois verse, aux dates du
/// mois dans le contrat (`Importe::mois_par_mois`) ; un mois verse que les dates du contrat ne touchent pas (la DSN de
/// fevrier paie un CDDU de fin janvier : le mois d'une paie est celui de sa DSN), et un contrat que rien ne paie (une
/// AEM, un certificat), le contrat entier. L'activite est celle que les pieces
/// disent du mois (`Importe::activite_du_mois`), la seule regle, que les etats lisent aussi.
fn attestes_par(i: &engagement::importe::Importe, salarie: &IdSalarie) -> R<Vec<Atteste>> {
    let objet = i.contrat().and_then(|c| c.numero_objet.clone());
    let atteste = |periode: Periode, mois: Mois, numero_objet: Option<NumeroObjetSpectacle>| -> R<Atteste> {
        Ok(Atteste { salarie: salarie.clone(), periode, numero_objet, activite: i.activite_du_mois(mois)? })
    };
    let entier = i.objet().carte().contrat()?.and_then(|o| o.fermee());
    if i.paies().is_empty() {
        return entier.map(|p| atteste(p, p.debut().mois_civil(), objet)).into_iter().collect();
    }
    i.mois_par_mois()?
        .into_iter()
        .filter_map(|(mois, periode, p)| {
            let objet = objet.clone().or_else(|| p.numero_objet.clone());
            match periode {
                Some(periode) => Some(atteste(periode, mois, objet)),
                // Verse un mois que ses dates ne touchent pas (la DSN du mois suivant le paie) : le contrat entier.
                None => entier.map(|e| atteste(e, mois, objet)),
            }
        })
        .collect()
}

/// LES CONTRATS QUI TOUCHENT `mois`, pour le calendrier des mois passes. Deux sources : un mois qui a son fichier de paie
/// est lu la (avec ses jours exacts), l'historique importe parle pour les autres. Trie par salarie puis debut.
/// `salarie` : ses seuls contrats (absent : ceux de tous).
/// Rend aussi ce qui ne s'est pas lu, une phrase chacun : une carte d'ici, un contrat de l'historique (`historique`).
fn contrats_passes(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, salarie: Option<&IdSalarie>) -> R<(Vec<Passe>, Vec<String>)> {
    let le_mois = Periode::du_mois(mois);
    let voulu = |cle: &IdSalarie| salarie.is_none_or(|s| s == cle);
    let spectacles = Spectacles::nouveau(ctx);

    let mut couverts: HashSet<Mois> = HashSet::new();
    // Un contrat sur plusieurs mois est dans chacun de ses fichiers de mois, avec les memes bornes : on le garde une
    // fois, de preference tel que le fichier du mois regarde l'ecrit (c'est lui qui a les jours joues).
    let mut vus: HashMap<(IdSalarie, Periode), usize> = HashMap::new();
    let mut out: Vec<Passe> = Vec::new();
    let mut illisibles: Vec<String> = Vec::new();
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let mut connus = stock.mois_saisis(Mois::du_jour(&ctx.aujourdhui))?;
    connus.reverse();
    for &mc in &connus {
        couverts.insert(mc);
        let Some(data) = stock.vue_du_mois(mc)? else { continue };
        for e in data.engagements.clone() {
            let Some(cle) = e.salarie.clone().filter(|s| voulu(s)) else { continue };
            // UNE CARTE QUI NE SE LIT PAS NE FERME QU'ELLE : elle se dit (`non_lus`), les autres contrats se lisent. Les jours
            // de chaque contrat sont ceux de son engagement (`Engagement::jours`) : une seule regle ; seul un contrat qui
            // touche `mois` se lit.
            let lue = || -> R<Option<(Periode, Jours, Cachets)>> {
                let Some(contrat) = e.contrat()? else { return Ok(None) };
                // Un contrat sans jour finit le jour ou il commence.
                let periode = contrat.fermee_au(contrat.debut())?;
                if periode.croise(&le_mois).is_none() {
                    return Ok(None);
                }
                let seule = engagement::saisie::VueDuMois { engagements: vec![e.clone()], ..data.clone() };
                let jours = engagement::engagements_de_la_saisie(ctx, compagnie, &seule)?.into_iter().next().map(|x| x.jours);
                let cachets = cachets_de(ctx, &e)?;
                Ok(jours.map(|j| (periode, j, cachets)))
            };
            let (periode, jours, cachets) = match lue() {
                Ok(Some(x)) => x,
                Ok(None) => continue,
                Err(panne) if panne.vient_du_disque() => return Err(panne),
                Err(refus) => {
                    let dit = engagement::stock::refus_d_une_carte(mc, e.est_validee(), &ctx.nomme(&cle), &refus).phrase;
                    if !illisibles.contains(&dit) {
                        illisibles.push(dit);
                    }
                    continue;
                }
            };
            let trouve = e.spectacle.as_ref().and_then(|r| spectacles.trouver(r));
            let spec = trouve.map(|(_, s)| s);
            let numero_objet = spec.and_then(|s| s.numero_objet.dite()).cloned();
            // Le titre d'une fiche sans titre se dit par son numero d'objet, sinon par le spectacle que l'engagement nomme.
            let titre = match &numero_objet {
                Some(n) => titre_de(spec, Some(&n.to_string())),
                None => titre_de(spec, e.spectacle.as_deref()),
            };
            let dates = jours_joues(&e);
            let ident = (cle.clone(), periode);
            let deja = vus.get(&ident).copied();
            if deja.is_some() && mc != mois {
                continue;
            }
            let contrat = Passe {
                dit: dit_du_contrat(&periode, Some(cachets), None),
                nom: ctx.nomme(&cle),
                salarie: cle.clone(),
                periode,
                activite: ActiviteDuMois { cachets: Some(cachets), heures: None, jours: Some(jours) },
                titre,
                numero_objet,
                spectacle: e.spectacle.clone(),
                dates: dates.into_iter().filter(|j| j.mois_civil() == mois).collect(),
                source: SourceDuContratPasse::Paie,
            };
            match deja {
                Some(i) => out[i] = contrat,
                None => {
                    vus.insert(ident, out.len());
                    out.push(contrat);
                }
            }
        }
    }
    let (attestes, non_lus) = historique(ctx)?;
    for a in attestes {
        if a.periode.croise(&le_mois).is_none() {
            continue;
        }
        // Un mois produit ici se tait dans l'historique : ce sont les memes contrats, declares deux fois pendant le
        // double run.
        if couverts.contains(&a.periode.fin().mois_civil()) || !voulu(&a.salarie) {
            continue;
        }
        let trouve = a.numero_objet.as_ref().and_then(|n| spectacles.par_objet.get(n).copied());
        let spec = trouve.map(|(_, s)| s);
        out.push(Passe {
            dit: dit_du_contrat(&a.periode, a.activite.cachets, a.activite.heures),
            nom: ctx.nomme(&a.salarie),
            titre: titre_de(spec, a.numero_objet.as_deref()),
            spectacle: trouve.map(|(k, _)| k.clone()),
            salarie: a.salarie,
            periode: a.periode,
            activite: a.activite,
            numero_objet: a.numero_objet,
            dates: Vec::new(),
            source: SourceDuContratPasse::Historique,
        });
    }
    out.sort_by(|a, b| (&a.salarie, &a.periode).cmp(&(&b.salarie, &b.periode)));
    illisibles.extend(non_lus);
    Ok((out, illisibles))
}

fn contrats_passes_route(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargeContratsPasses) -> R<ContratsPasses> {
    let (contrats, non_lus) = contrats_passes(ctx, compagnie, c.mois, c.salarie.as_ref())?;
    Ok(ContratsPasses {
        phrase: socle::phrase!("Contrats déclarés dans ce mois importé : {}.", contrats.len()),
        mois: c.mois,
        contrats,
        non_lus,
        // Ce que la liste dit quand elle est vide : rien de declare pour ce salarie, ou aucun salarie choisi.
        rien_dit: if c.salarie.is_some() { "aucun contrat déclaré" } else { "aucun salarié coché" },
    })
}

// ---------------------------------------------------------------- rubriques cochees


/// `refuser_si_clos` : un exercice cloture ne bouge plus.
pub(crate) fn refuser_si_clos(ctx: &Contexte, mois: Mois) -> R<()> {
    match exercice_clos_dit(ctx, mois)? {
        Some(phrase) => Err(refus(phrase)),
        None => Ok(()),
    }
}

/// Ce que dit le mois d'un exercice cloture (`None` : il se modifie) : la saisie le montre, et n'offre pas de carte neuve.
fn exercice_clos_dit(ctx: &Contexte, mois: Mois) -> R<Option<String>> {
    let annee = mois.annee();
    Ok(crate::rappels::exercice_clos(ctx, annee)?.map(|clos| {
        format!(
            "L'exercice {} est clôturé depuis le {} : {} ne se modifie plus. Rouvrir l'exercice (Historique › L'exercice) \
             avant de toucher à ce mois.",
            annee,
            clos.le.jour_de_paris().jj_mm_aaaa(),
            mois.libelle(Graphie::Accentuee)
        )
    }))
}

/// UN MOIS QUI PORTE DES PAIES IMPORTEES NE RECOIT PAS D'ENGAGEMENT NEUF : ses paies ont ete calculees et declarees par
/// l'ancien logiciel (`engagement::importe`), et sa DSN avec elles ; un engagement de plus la changerait, et une
/// declaration deja faite ne se regenere pas (regle 4). Ce mois se finit dans l'ancien logiciel. Rien ne passe outre.
/// Rend la phrase qui le dit (`None` : le mois recoit des engagements) ; la route `saisie` la rend a la page, les
/// ecritures et l'apercu d'une carte neuve refusent avec elle.
fn ferme_aux_neufs(ctx: &Contexte, mois: Mois) -> R<Option<String>> {
    Ok(engagement::importe::un_verse_en(&ctx.lu, mois)?.then(|| {
        format!(
            "Le mois de {} porte des paies importées de votre ancien logiciel : il ne reçoit pas d'engagement neuf. Finissez ce mois \
             dans l'ancien logiciel.",
            mois.libelle(Graphie::Accentuee)
        )
    }))
}

fn refuser_si_importe(ctx: &Contexte, mois: Mois) -> R<()> {
    match ferme_aux_neufs(ctx, mois)? {
        Some(phrase) => Err(refus(format!("{} Rien n'est écrit.", phrase))),
        None => Ok(()),
    }
}

/// UN MOIS D'AVANT LA PREMIERE EMBAUCHE NE SE SAISIT PAS : la DSN est due par l'employeur pour les salaries qu'il
/// emploie, et le premier mois du est celui de la premiere embauche (`premiere_embauche` de la fiche Employeur, la
/// borne que l'echeancier, les rappels et le panneau lisent : `compagnie::etat_dsn::premier_mois_du`), une fois l'echeance
/// de sa DSN passee (`echeance_dsn`). Avant elle, une compagnie qui commence saisit ce mois, et sa DSN se depose a temps.
/// Un mois qui a deja des engagements se modifie.
pub(crate) fn refuser_si_avant_la_premiere_embauche(ctx: &Contexte, mois: Mois) -> R<()> {
    // Sans premiere embauche dite, aucun mois ne la precede.
    let Some(embauche) = ctx.entreprise.premiere_embauche.dite() else { return Ok(()) };
    if mois < Mois::du_jour(&embauche)
        && declarations::echeance_dsn::de_la_compagnie(ctx, mois)?.passee_au(&ctx.aujourdhui)
        && !engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.a_une_saisie(mois)?
    {
        return Err(droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CaseEntreprise::PremiereEmbauche).refus(socle::echec::Classe::Refuse, format!(
            "{} precede la premiere embauche de la compagnie ({}) : aucune DSN n'y est due, rien ne s'y saisit. Si la \
             compagnie employait deja, corriger la date de premiere embauche. Rien n'est ecrit.",
            mois,
            embauche.jj_mm_aaaa()
        )));
    }
    Ok(())
}


/// LES CHANGEMENTS D'UNE CARTE, ECRITS : le brouillon de la carte visee (neuf, ou celui que son engagement ecrit pour ce
/// mois, `engagement::stock::Objet::vue`) prend chaque changement dans l'ordre, tout ou rien (`Changements::appliquer`),
/// puis s'ecrit entier (`ecrire_une_carte`). Rend l'adresse de la carte ecrite, le brouillon tel qu'il est ecrit, et
/// ce qui lui manque pour etre valide.
/// LES METIERS QU'UNE CARTE CHOISIT : ceux de la compagnie (Configuration › Métiers, `metiers::metiers`), la liste que
/// la route trousse-des-cartes rend (`nouvelle_carte.choix.metier`).
pub(crate) fn metiers_de_la_compagnie(ctx: &Contexte) -> engagement::carte::MetiersDeLaCompagnie<'_> {
    engagement::carte::MetiersDeLaCompagnie::par(move || crate::metiers::codes(ctx))
}

/// LA RUBRIQUE DE LA PREMIERE LIGNE DE LA CARTE `c`, qui nait quand elle nomme son salarie
/// (`engagement::proposees::de_la_premiere_ligne`) : celle des lignes de travail du dernier contrat `dernier` du salarie,
/// sinon celle que la carte propose (`engagement::proposees::par_defaut_de_la_carte`) ; celle-ci aussi quand le salarie
/// n'a pas de contrat, que la carte dit un autre metier que lui (la rubrique, comme le niveau, est celle du metier du
/// contrat), ou que son metier ou ses lignes ne se lisent pas (la carte rendue dit pourquoi,
/// `dernier_contrat_illisible`).
fn rubrique_de_la_premiere_ligne(ctx: &Contexte, mois: Mois, c: &engagement::saisie::Carte, dernier: Option<&engagement::stock::Objet>) -> R<Option<droit::catalogue::CodeDeRubrique>> {
    let jour = mois.premier_jour();
    let du_meme_metier = match dernier {
        Some(o) => match socle::echec::de_cote(engagement::carte::metier_de(o))? {
            Some(m) if m.as_ref() == c.metier.as_ref() => Some(o),
            _ => None,
        },
        None => None,
    };
    let lues = match du_meme_metier {
        Some(o) => socle::echec::de_cote(engagement::carte::rubriques_du_contrat(o, &ctx.lu.catalogues))?,
        None => None,
    };
    match lues {
        Some(rubriques) => engagement::proposees::de_la_premiere_ligne(ctx, c, &jour, &rubriques),
        None => engagement::proposees::par_defaut_de_la_carte(ctx, c, &jour),
    }
}

/// DES CHANGEMENTS D'UNE CARTE QU'UNE AUTRE ROUTE FAIT DANS SA MARCHE (les jours payes pendant un imprevu, retires de
/// leur ligne : `imprevus`) : le chemin de `enregistrer-saisie`, et lui seul.
pub(crate) fn enregistrer_les_changements(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargeCase) -> R<()> {
    enregistrer_saisie(ctx, compagnie, c).map(|_| ())
}

fn enregistrer_saisie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargeCase) -> R<CarteEcrite> {
    let mois = c.mois;
    // Les refus d'avant d'ecrire (un mois importe, un exercice clos) attendent de savoir si la carte change : sans
    // changement, rien ne se refuse (plus bas).
    let refus_du_mois = avant_d_ecrire(ctx, mois);
    // UNE CARTE VALIDEE (un engagement, ou le versement de rappels d'un contrat fini) RESTE VALIDEE : ce qu'on y change
    // s'ecrit dans son brouillon, qui ne compte pour rien (`brouillon_d_une_carte_validee`).
    if let CarteVisee::Ecrite(id) = &c.carte {
        if let Some(sur) = carte_validee(ctx, mois, id)? {
            return brouillon_d_une_carte_validee(ctx, compagnie, mois, refus_du_mois, id, sur, c.changements);
        }
    }
    // L'ECRITURE SE FAIT DANS UN BROUILLON DE FICHIERS (`engagement::stock::Brouillon`) : elle ne se pose sur le disque
    // qu'une fois la carte relue sur l'ecran qui la montre ; un refus en chemin n'a rien ecrit.
    let fichiers = engagement::stock::Brouillon::ouvrir(&ctx.racine);
    // LA CARTE D'UN VERSEMENT DE RAPPELS D'UN CONTRAT FINI (`engagement::etats::CarteDeVersement`) s'ecrit par son chemin
    // (`enregistrer_le_versement`) : son adresse le dit (`SorteDeCarte::Versement`).
    if let CarteVisee::Ecrite(id) = &c.carte {
        if let Some(v) = engagement::etats::versement_a_l_adresse(ctx, mois, id).map_err(|m| m.reclasser(Classe::Refuse))? {
            return enregistrer_le_versement(ctx, compagnie, mois, refus_du_mois, fichiers, id.clone(), v, c.changements);
        }
    }
    let (mut brouillon, id, ecrit) = match c.carte {
        CarteVisee::Neuve(n) => (Brouillon::neuf(n), None, None),
        CarteVisee::Ecrite(id) => {
            let (b, _, o) = brouillon_et_qui(ctx, mois, &id)?;
            (b, Some(id), Some(o))
        }
    };
    // Les heures que la charge dit sur un jour d'un mois suivant celui ou la carte vit (`b`, les changements appliques)
    // ne s'ecrivent pas : la reponse le dit (`engagement::ligne::heures_qui_ne_s_ecrivent_pas`). Elles se lisent avant que
    // les changements s'appliquent ; leur faute (une rubrique qui ne se lit pas) est celle que l'application dit d'abord.
    let jours_aux_heures = c.changements.jours_aux_heures(ctx.lu.catalogues()?, mois);
    let heures_a_venir = |b: &Brouillon| -> R<Option<String>> {
        let jours = jours_aux_heures.as_ref().map_err(Clone::clone)?;
        let vit = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.mois_ou_vit(mois, &b.en_carte());
        Ok(engagement::ligne::heures_qui_ne_s_ecrivent_pas(jours, vit))
    };
    let avec_les_heures_a_venir = |p: Phrase, n: Option<String>| match n {
        Some(n) => socle::phrase!("{} {}", p, n),
        None => p,
    };
    let metiers = metiers_de_la_compagnie(ctx);
    let avant = brouillon.en_carte();
    let applique = c.changements.appliquer(ctx, mois, ecrit.as_ref(), &mut brouillon, &metiers, &|c, code| ligne_neuve(ctx, mois, c, code), |b| qui_de_la_carte(ctx, &b.en_carte()));
    // ENREGISTRER SANS RIEN CHANGER N'EST JAMAIS UNE FAUTE : la carte ecrite d'un mois qui refuse toute ecriture
    // (`avant_d_ecrire`) que les changements laissent telle qu'elle est ne s'ecrit pas, et la reponse le dit comme
    // `modifier-engagement`, sans heure d'enregistrement. Ailleurs, une carte en saisie se reecrit telle qu'elle est.
    if let Some(i) = id.as_ref().filter(|_| applique.is_ok() && brouillon.en_carte() == avant) {
        if refus_du_mois.is_err() {
            let (apercu, a_completer) = le_mois_de_la_carte(ctx, compagnie, mois, i);
            return Ok(CarteEcrite {
                carte: ecrite_en_saisie(ctx, compagnie, mois, i, a_completer.is_some()),
                phrase: avec_les_heures_a_venir(Phrase::fixe(crate::enveloppe::RIEN_N_A_CHANGE), heures_a_venir(&brouillon)?),
                mois,
                engagement: i.clone(),
                ouvertes: None,
                brouillon: brouillon_ecrit(ctx, mois, i)?,
                enregistre_dit: note_de_la_carte(crate::enveloppe::enregistre_dit(None), a_completer.is_some()),
                a_completer,
                apercu,
                etat_du_mois: None,
                enregistre_a: None,
            });
        }
    }
    refus_du_mois?;
    applique.map_err(|m| m.reclasser(Classe::Refuse))?;
    // Ce que les etapes lisaient de la carte, avant que rien ne s'ecrive ; une carte neuve nait.
    let avant_pour_les_etapes = match &id {
        Some(i) => lu_par_les_etapes_avant(ctx, compagnie, mois, i, &avant)?,
        None => None,
    };
    // Sur une carte deja ecrite, une ligne dont personne n'a choisi la rubrique prend celle que la carte propose apres
    // les changements de la charge (un metier dit, `Brouillon::avec_les_lignes_qui_suivent`), avant tout
    // pre-remplissage : seul un metier que la personne change fait suivre les lignes, pas celui qu'apporte le dernier
    // contrat du salarie (plus bas). La premiere ecriture d'une carte (une copie) garde ses lignes telles qu'elle les
    // porte (Leandre, 04/12/2026 : « on copie tout »). C'est un pre-remplissage, qui ne refuse jamais l'ecriture : si ce
    // que la carte propose ne se lit pas, les lignes s'ecrivent telles quelles, et l'ecran du mois, qui lit ce qu'elle
    // propose (`Propose`, `engagement::proposees`, sur le meme catalogue), dit pourquoi ; le disque qui refuse remonte.
    if ecrit.is_some() {
        if let Some(b) = socle::echec::de_cote(brouillon.avec_les_lignes_qui_suivent(ctx, mois, &avant, &qui_de_la_carte(ctx, &brouillon.en_carte())))? {
            brouillon = b;
        }
    }
    // LE DERNIER CONTRAT DU SALARIE QUE LA CARTE NOMME, quand ce n'est pas celui qu'elle portait, et seulement si elle en
    // prend quelque chose : son metier (une carte de CDDU qui n'en dit pas) ou sa premiere ligne (une carte sans ligne qui
    // n'est pas au mois : une carte au mois, dont le salaire se calcule, n'en recoit pas).
    // Lu une fois (`engagement::carte::dernier_contrat`, sans l'engagement de la carte elle-meme), pour le metier, le
    // niveau et la rubrique (Leandre, 04/12/2026 : « le dernier métier et rubrique doit aussi vivre avec le salarié »). Un
    // pre-remplissage ne refuse jamais l'ecriture d'une carte : le contrat qui ne se lit pas ne pre-remplit rien, et la
    // carte rendue dit pourquoi, elle seule (`dernier_contrat_illisible`, la meme lecture) ; le disque qui refuse remonte
    // (`socle::echec::de_cote`).
    let apres = brouillon.en_carte();
    let nouveau = apres.salarie.clone().filter(|s| avant.salarie.as_ref() != Some(s));
    let sans_ligne = !apres.lignes.as_ref().is_some_and(|l| !l.is_empty());
    let naitra = nouveau.is_some() && sans_ligne && !brouillon.nature().proprietes()?.mensuelle();
    let dernier = match &nouveau {
        Some(s) if naitra || brouillon.salarie_sans_metier().is_some() => socle::echec::de_cote(engagement::carte::dernier_contrat(&*engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?, s, ecrit.as_ref()))?.flatten(),
        _ => None,
    };
    // Une carte de CDDU qui nomme son salarie ecrit le metier de son dernier contrat, si elle n'en dit pas, et le niveau de
    // ce contrat avec lui (`Brouillon::preremplir_le_metier`) ; seulement un metier de la compagnie (`metiers` : ceux que
    // la carte offre au choix). Sans dernier contrat qui en dise un, aucun metier ne s'ecrit : la paie applique l'emploi de
    // la fiche du salarie, tel que la fiche le dit (ses statuts, sa PCS-ESE), la case le montre (`Prerempli::metier`), et
    // la validation l'ecrit (`engagement::etats`). Ecrire a sa place le metier du catalogue que nomme son code changerait
    // la paie.
    if let (Some(o), true) = (&dernier, brouillon.salarie_sans_metier().is_some()) {
        let du_dernier = socle::echec::de_cote(engagement::carte::metier_de(o))?.flatten();
        if let Some(m) = match du_dernier {
            Some(m) if metiers.contient(&m)? => Some(m),
            _ => None,
        } {
            let qui = qui_de_la_carte(ctx, &brouillon.en_carte());
            brouillon.preremplir_le_metier(ctx, mois, m, engagement::carte::niveau_de(o), &qui)?;
        }
    }
    // Le salaire minimum d'un salarie en alternance, pour une carte qui ne dit pas le sien ; un pre-remplissage, comme les autres.
    socle::echec::de_cote(brouillon.preremplir_le_salaire_de_l_alternance(ctx, mois))?;
    // LA PREMIERE LIGNE NAIT QUAND LA CARTE NOMME SON SALARIE (Leandre, 04/12/2026 : « pas de ligne avant le salarié ») :
    // une carte sans ligne, qui n'est pas au mois, et qui nomme un autre salarie que celui qu'elle portait (`naitra`)
    // prend une ligne de la rubrique de son dernier contrat, sinon de celle qu'elle propose
    // (`rubrique_de_la_premiere_ligne`), posee par le seul chemin d'une carte (`Changements::appliquer`). Sans rubrique
    // proposee, la carte reste sans ligne. Comme les lignes qui suivent, un pre-remplissage, qui ne refuse jamais
    // l'ecriture : la ligne du dernier contrat qui ne se pose pas laisse naitre celle que la carte propose
    // (`par_defaut_de_la_carte`), et celle-ci qui ne se pose pas laisse la carte sans ligne ; ce que la carte propose qui
    // ne se lit pas, l'ecran du mois le dit (`Propose`) ; le disque qui refuse remonte.
    let nee = naitra && {
        let carte = brouillon.en_carte();
        let jour = mois.premier_jour();
        let poser = |code: &droit::catalogue::CodeDeRubrique, b: &mut Brouillon| -> R<()> {
            let r = ctx.lu.catalogues()?.rubrique_du_code(code, &jour)?
                .ok_or_else(|| socle::echec::refus(format!(socle::du_logiciel!("La rubrique {} que la carte propose n'est pas au catalogue."), code)))?;
            engagement::carte::Changements::d_une_ligne(&r)?.appliquer(ctx, mois, ecrit.as_ref(), b, &metiers, &|c, code| ligne_neuve(ctx, mois, c, code), |b| qui_de_la_carte(ctx, &b.en_carte()))
        };
        let choisie = socle::echec::de_cote(rubrique_de_la_premiere_ligne(ctx, mois, &carte, dernier.as_ref()))?.flatten();
        let posee = match &choisie {
            Some(code) => socle::echec::de_cote(poser(code, &mut brouillon))?.is_some(),
            None => false,
        };
        posee || match socle::echec::de_cote(engagement::proposees::par_defaut_de_la_carte(ctx, &carte, &jour))?.flatten().filter(|p| Some(p) != choisie.as_ref()) {
            Some(code) => socle::echec::de_cote(poser(&code, &mut brouillon))?.is_some(),
            None => false,
        }
    };
    let qui = qui_de_la_carte(ctx, &brouillon.en_carte());
    sans_l_emploi_d_avant(&avant, &mut brouillon, &qui)?;
    let a_venir = heures_a_venir(&brouillon)?;
    // UNE CARTE EN SAISIE QUI NE VERSE PLUS QUE DES RAPPELS D'UN CONTRAT FINI devient son versement de rappels
    // (`engagement::etats::versement_de_la_carte`, Leandre, 03/12/2026, decision B : le contrat ne se rouvre pas) : son
    // brouillon d'engagement s'efface et le versement s'ecrit.
    let carte = engagement::etats::avec_les_contrats_vises(ctx, mois, &brouillon.en_carte(), ecrit.as_ref())?;
    if let Some(n) = engagement::etats::versement_de_la_carte(ctx, mois, &carte)? {
        if let Some(o) = &ecrit {
            let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
            engagement::etats::supprimer(ctx, o, &departs).map_err(|m| m.reclasser(Classe::Refuse))?;
        }
        // La carte part : elle devient un versement.
        return versement_ecrit(ctx, compagnie, mois, fichiers, &carte, &n);
    }
    carte_ecrite(ctx, compagnie, mois, fichiers, id.as_ref(), &brouillon, a_venir, nee, avant_pour_les_etapes)
}

/// UNE CARTE VALIDEE DE L'ECRAN (`carte_validee`) : telle qu'elle est ecrite et que l'ecran la montre sans son brouillon
/// (`ecrite`), son brouillon (`engagement::stock::CarteEnBrouillon`), et ce qui la porte.
pub(crate) struct CarteValidee {
    ecrite: SaisieCarte,
    brouillon: Option<engagement::stock::CarteEnBrouillon>,
    porteur: PorteurValide,
}

/// Ce qui porte une carte validee : un engagement valide, ou le versement valide de rappels d'un contrat fini.
enum PorteurValide {
    Engagement(engagement::stock::Objet),
    Versement(engagement::etats::CarteDeVersement),
}

/// LA CARTE QUE L'ECRAN DE `mois` MONTRE POUR LE VERSEMENT `v` : valide et modifie, son brouillon de ce mois, a sa place
/// (rendu aussi), avec la validation de la carte ecrite ; sinon sa carte ecrite.
fn carte_montree_du_versement(ctx: &Contexte, mois: Mois, v: &engagement::etats::CarteDeVersement) -> R<(SaisieCarte, Option<Brouillon>)> {
    Ok(match v.versement.brouillon.as_ref().filter(|m| m.mois == mois && v.versement.valide.is_some()) {
        Some(m) => {
            let b = Brouillon::de_la_carte(&m.carte, &qui_de_la_carte(ctx, &v.carte)).map_err(|e| e.reclasser(Classe::Refuse))?;
            (SaisieCarte { valide: v.carte.valide.clone(), ..b.en_carte() }, Some(b))
        }
        None => (v.carte.clone(), None),
    })
}

/// LA CARTE VALIDEE D'ADRESSE `id` DE L'ECRAN DE `mois` ; `None` : une carte en saisie, qui s'ecrit telle qu'elle est.
/// Refus : l'adresse ne designe rien a cet ecran (`engagement::stock::a_l_adresse`).
pub(crate) fn carte_validee(ctx: &Contexte, mois: Mois, id: &AdresseDeLaCarte) -> R<Option<CarteValidee>> {
    if let Some(v) = engagement::etats::versement_a_l_adresse(ctx, mois, id).map_err(|m| m.reclasser(Classe::Refuse))? {
        if v.versement.valide.is_none() {
            return Ok(None);
        }
        return Ok(Some(CarteValidee { ecrite: v.carte.clone(), brouillon: v.versement.brouillon.clone(), porteur: PorteurValide::Versement(v) }));
    }
    let o = engagement::stock::a_l_adresse(ctx, mois, id).map_err(|m| m.reclasser(Classe::Refuse))?;
    if !o.est_valide() {
        return Ok(None);
    }
    let qui = engagement::etats::qui_de(ctx, &o);
    let ecrite = o.vue(mois, &ctx.lu.catalogues)?.ok_or_else(|| engagement::stock::hors_de_ce_mois(mois, &qui))?;
    Ok(Some(CarteValidee { ecrite, brouillon: o.brut.brouillon.clone(), porteur: PorteurValide::Engagement(o) }))
}

/// LES GESTES DE LA CARTE D'ADRESSE `id` DE L'ECRAN DE `mois`, lus sans calculer sa carte : validee ou non, avec ou sans
/// brouillon de ce mois par-dessus elle. Une carte dont la saisie ne se calcule pas les garde tous (Léandre, 18/12/2026 :
/// « Le bouton retirer une carte, il devrait jamais disparaître »). Refus : l'adresse ne designe rien a cet ecran.
pub(crate) fn gestes_de_l_adresse(ctx: &Contexte, mois: Mois, id: &AdresseDeLaCarte) -> R<crate::engagement::GestesDeLaCarte> {
    if let Some(v) = engagement::etats::versement_a_l_adresse(ctx, mois, id).map_err(|m| m.reclasser(Classe::Refuse))? {
        return Ok(gestes_du_versement(&v, mois, id));
    }
    let o = engagement::stock::a_l_adresse(ctx, mois, id).map_err(|m| m.reclasser(Classe::Refuse))?;
    Ok(gestes_de_l_objet(&o, mois, id))
}

/// Les gestes de la carte d'adresse `id` de l'ecran de `mois`, que l'engagement `o` porte, tels que sa saisie ecrite les
/// dit sans la calculer : valide, avec la porte des imprevus, et modifie s'il a un brouillon de ce mois.
pub(crate) fn gestes_de_l_objet(o: &engagement::stock::Objet, mois: Mois, id: &AdresseDeLaCarte) -> crate::engagement::GestesDeLaCarte {
    crate::engagement::GestesDeLaCarte::de_l_engagement(mois, id, o)
}

/// Les gestes de la carte d'adresse `id` de l'ecran de `mois` que le versement de rappels `v` porte, tels que son ecrit
/// les dit sans le calculer : valide, et modifie s'il a un brouillon de ce mois.
pub(crate) fn gestes_du_versement(v: &engagement::etats::CarteDeVersement, mois: Mois, id: &AdresseDeLaCarte) -> crate::engagement::GestesDeLaCarte {
    match v.versement.valide.is_some() {
        true => crate::engagement::GestesDeLaCarte::du_versement(mois, id, Some(crate::engagement::ChargeDeLaPorte::de(&v.carte)), v.versement.brouillon.as_ref().is_some_and(|b| b.mois == mois)),
        false => crate::engagement::GestesDeLaCarte::de(mois, id, None, false),
    }
}

impl CarteValidee {
    /// La carte que l'ecran de `mois` montre : son brouillon de ce mois, ou, sans lui, la carte ecrite.
    fn montree(&self, mois: Mois) -> &SaisieCarte {
        match &self.brouillon {
            Some(b) if b.mois == mois => &b.carte,
            _ => &self.ecrite,
        }
    }

    /// A-t-elle un brouillon de `mois` par-dessus elle ?
    pub(crate) fn modifiee_en(&self, mois: Mois) -> bool {
        self.brouillon.as_ref().is_some_and(|b| b.mois == mois)
    }

    /// Les gestes de la carte d'adresse `id` de l'ecran de `mois`, validee, par ce qui la porte : un engagement, ou un
    /// versement de rappels (sans la porte des imprevus) ; `modifiee`, avec un brouillon de ce mois par-dessus elle.
    pub(crate) fn gestes(&self, mois: Mois, id: &AdresseDeLaCarte, modifiee: bool) -> crate::engagement::GestesDeLaCarte {
        match &self.porteur {
            PorteurValide::Engagement(o) => crate::engagement::GestesDeLaCarte::de(mois, id, Some(crate::engagement::ChargeDeLaPorte::de(o.carte())), modifiee),
            PorteurValide::Versement(v) => crate::engagement::GestesDeLaCarte::du_versement(mois, id, Some(crate::engagement::ChargeDeLaPorte::de(&v.carte)), modifiee),
        }
    }
}

/// LE BROUILLON DE LA CARTE VALIDEE D'ADRESSE `id` DE L'ECRAN DE `mois` S'EFFACE (« Annuler », `annuler-modification`) ;
/// la carte validee reste telle qu'elle est. Rend s'il y en avait un, de ce mois, et les gestes de la carte, sans
/// brouillon. Refus : une carte en saisie (elle n'a pas de brouillon par-dessus elle : elle est le brouillon).
pub(crate) fn effacer_le_brouillon(ctx: &Contexte, mois: Mois, id: &AdresseDeLaCarte) -> R<(bool, crate::engagement::GestesDeLaCarte)> {
    let Some(sur) = carte_validee(ctx, mois, id)? else {
        return Err(refus(format!("{} : cette carte n'est pas validée ; elle se retire (« Retirer cet engagement »). Rien n'est écrit.", mois.libelle(Graphie::Accentuee))));
    };
    let gestes = sur.gestes(mois, id, false);
    if !sur.modifiee_en(mois) {
        return Ok((false, gestes));
    }
    let fichiers = engagement::stock::Brouillon::ouvrir(&ctx.racine);
    match &sur.porteur {
        PorteurValide::Engagement(_) => engagement::stock::poser_le_brouillon(ctx, mois, id, None)?,
        PorteurValide::Versement(v) => engagement::etats::poser_le_brouillon_du_versement(ctx, &v.salarie, &v.numero, mois, None)?,
    }
    fichiers.ecrire()?;
    Ok((true, gestes))
}

/// LES CHANGEMENTS D'UNE CARTE VALIDEE (`sur`, d'adresse `id`) S'ECRIVENT DANS SON BROUILLON (Leandre, 11/12/2026 :
/// « Quand une carte elle est déjà validée, elle reste validée. Le brouillon, il se rajoute par-dessus ») : ils
/// s'appliquent a la carte que l'ecran montre (`CarteValidee::montree`), comme sur toute carte (`Changements::appliquer`),
/// et le brouillon devient la carte changee ; revenue a la carte ecrite, elle n'a plus de brouillon. L'engagement reste
/// valide et rien de ce qu'il compte ne change : « Modifier l'engagement » ecrira le brouillon, « Annuler » l'effacera.
/// Refus, rien d'ecrit : un changement qui ne s'applique pas ; un mois qui refuse toute ecriture (`avant_d_ecrire`), pour
/// un changement ; une carte dont le brouillon est celui d'un autre mois (il s'ecrit ou s'annule la d'abord).
#[allow(clippy::too_many_arguments)]
fn brouillon_d_une_carte_validee(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, refus_du_mois: R<()>, id: &AdresseDeLaCarte, sur: CarteValidee, changements: Changements) -> R<CarteEcrite> {
    let qui = qui_de_la_carte(ctx, &sur.ecrite);
    let mut b = Brouillon::de_la_carte(sur.montree(mois), &qui).map_err(|m| m.reclasser(Classe::Refuse))?;
    let avant = b.en_carte();
    // Les heures que la charge dit sur un jour d'un mois suivant celui ou la carte vit ne s'ecrivent pas : la reponse le
    // dit (`engagement::ligne::heures_qui_ne_s_ecrivent_pas`), comme pour toute carte.
    let jours_aux_heures = changements.jours_aux_heures(ctx.lu.catalogues()?, mois);
    let objet = match &sur.porteur {
        PorteurValide::Engagement(o) => Some(o),
        PorteurValide::Versement(_) => None,
    };
    let applique = changements.appliquer(ctx, mois, objet, &mut b, &metiers_de_la_compagnie(ctx), &|c, code| ligne_neuve(ctx, mois, c, code), |b| qui_de_la_carte(ctx, &b.en_carte()));
    if applique.is_ok() {
        sans_l_emploi_d_avant(&avant, &mut b, &qui)?;
    }
    let carte = b.en_carte();
    let change = applique.is_err() || carte != avant;
    let modifiee = if change {
        refus_du_mois?;
        applique.map_err(|m| m.reclasser(Classe::Refuse))?;
        if let Some(ailleurs) = sur.brouillon.as_ref().filter(|x| x.mois != mois) {
            return Err(refus(format!(
                "{} : sa carte {} est modifiée sans être écrite ; « Modifier l'engagement » ou « Annuler » d'abord sur elle. Rien n'est écrit.",
                qui,
                crate::regularisation::de_mois_en_clair(ailleurs.mois)
            )));
        }
        // La carte validee se compare dans la forme du brouillon : la vue porte en plus ce que l'ecran deduit (sa place,
        // sa validation), qu'un brouillon ne dit jamais.
        let validee = Brouillon::de_la_carte(&sur.ecrite, &qui).map_err(|m| m.reclasser(Classe::Refuse))?.en_carte();
        let brouillon = (carte != validee).then(|| engagement::stock::CarteEnBrouillon { mois, carte: carte.clone() });
        let modifiee = brouillon.is_some();
        let fichiers = engagement::stock::Brouillon::ouvrir(&ctx.racine);
        match &sur.porteur {
            PorteurValide::Engagement(_) => engagement::stock::poser_le_brouillon(ctx, mois, id, brouillon)?,
            PorteurValide::Versement(v) => engagement::etats::poser_le_brouillon_du_versement(ctx, &v.salarie, &v.numero, mois, brouillon)?,
        }
        fichiers.ecrire()?;
        modifiee
    } else {
        sur.modifiee_en(mois)
    };
    let vit = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.mois_ou_vit(mois, &carte);
    let a_venir = engagement::ligne::heures_qui_ne_s_ecrivent_pas(jours_aux_heures.as_ref().map_err(Clone::clone)?, vit);
    let phrase = Phrase::fixe(match (change, modifiee) {
        (false, _) => crate::enveloppe::RIEN_N_A_CHANGE,
        (true, true) => "Carte modifiée ; « Modifier l'engagement » l'écrit.",
        (true, false) => "Carte revenue telle qu'elle est validée.",
    });
    let (apercu, a_completer) = le_mois_de_la_carte(ctx, compagnie, mois, id);
    // Les etapes ne lisent d'une carte validee que si elle est modifiee : elles ne changent que quand cela change.
    let etat_du_mois = etapes_si_elles_changent(ctx, compagnie, mois, mois, modifiee != sur.modifiee_en(mois));
    let a = change.then(|| socle::temps::secondes().a_la_seconde());
    Ok(CarteEcrite {
        carte: crate::etapes::CarteRendue::de(
            ctx,
            mois,
            crate::etapes::QuelleCarte::Ecrite {
                id,
                gestes: sur.gestes(mois, id, modifiee),
                compagnie,
                route: Route::EnregistrerSaisie,
            },
        ),
        phrase: match a_venir {
            Some(n) => socle::phrase!("{} {}", phrase, n),
            None => phrase,
        },
        mois,
        engagement: id.clone(),
        ouvertes: None,
        brouillon: b,
        enregistre_dit: note_de_la_carte(crate::enveloppe::enregistre_dit(a), a_completer.is_some()),
        a_completer,
        apercu,
        etat_du_mois,
        enregistre_a: a,
    })
}

/// LA CARTE `brouillon` D'UN ENGAGEMENT EN SAISIE, d'adresse `id` (absente : neuve), S'ECRIT (`ecrire_une_carte`) et se
/// relit sur l'ecran qui la montre : celui du mois, ou celui ou ses dates l'ont fait passer. `a_venir` : les heures que
/// la charge dit sur un jour d'un mois suivant, qui ne s'ecrivent pas. `nee` : cette ecriture a fait naitre sa premiere
/// ligne (la reponse rend alors ce que la carte montre, `CarteEcrite::ouvertes`). `avant` : ce que les etapes lisaient
/// d'elle avant l'ecriture (`lu_par_les_etapes_avant` ; `None` : neuve, ou on ne le sait pas).
#[allow(clippy::too_many_arguments)]
fn carte_ecrite(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, fichiers: engagement::stock::Brouillon, id: Option<&AdresseDeLaCarte>, brouillon: &Brouillon, a_venir: Option<String>, nee: bool, avant: Option<crate::etapes::LuParLesEtapes>) -> R<CarteEcrite> {
    let avec_les_heures_a_venir = |p: Phrase, n: Option<String>| match n {
        Some(n) => socle::phrase!("{} {}", p, n),
        None => p,
    };
    let (ecran, id, fichier) = ecrire_une_carte(ctx, mois, id, &brouillon.en_carte())?;
    let brouillon = brouillon_ecrit(ctx, ecran, &id)?;
    fichiers.ecrire()?;
    // UN MOIS FAIT EN DEMO, retravaille dans la compagnie gardee : il cesse d'etre « de demo » (`suppression::sortir_de_la_demo`),
    // celui de la carte comme celui qui recoit l'engagement.
    for m in [mois, fichier] {
        crate::accueil::suppression::sortir_de_la_demo(&ctx.racine, m).map_err(|m| m.reclasser(Classe::Disque))?;
    }
    // L'AFFICHE DE LA CARTE se refait dans la marche qui l'a changee, du calcul que l'ecran montre (une fois par geste,
    // `engagement::affiches::la_carte_seule`) : la lecture du mois la trouve vraie. L'ecran d'abord : ecrire
    // les affiches defait ce que le geste a lu sous la compagnie, ce calcul compris.
    let (apercu, a_completer) = le_mois_de_la_carte(ctx, compagnie, ecran, &id);
    let apres = crate::etapes::LuParLesEtapes::de(&brouillon.en_carte(), a_completer.is_some());
    let etat_du_mois = etapes_si_elles_changent(ctx, compagnie, mois, ecran, avant.as_ref() != Some(&apres));
    let carte = ecrite_en_saisie(ctx, compagnie, ecran, &id, a_completer.is_some());
    // La carte est ecrite : la reponse est celle de son ecriture ; une affiche qui ne se refait pas reste a refaire.
    if let Err(e) = refaire_les_affiches(ctx, ecran, Some(&id)) {
        crate::affiches_qui_ne_se_refont_pas(Route::EnregistrerSaisie, e);
    }
    let a = socle::temps::secondes().a_la_seconde();
    // CE QUE LA CARTE MONTRE, rendu avec elle quand sa premiere ligne nait : la carte est ecrite, un refus de ce calcul
    // ne change pas la reponse en refus, il se dit dans sa phrase.
    let (ouvertes, pas_ouvertes) = match nee.then(|| CasesDeLaSaisie::de(ctx, &brouillon.en_carte())).transpose() {
        Ok(o) => (o, None),
        Err(e) if e.vient_du_disque() => return Err(e),
        Err(e) => (None, Some(e.phrase)),
    };
    let phrase = avec_les_heures_a_venir(
        match &a_completer {
            Some(m) => socle::phrase!("Carte enregistrée ; à compléter avant de valider : {}", m.phrase()),
            None => Phrase::fixe("Carte enregistrée."),
        },
        a_venir,
    );
    Ok(CarteEcrite {
        carte,
        phrase: match pas_ouvertes {
            Some(p) => socle::phrase!("{} Ses cases ne se montrent pas : {}", phrase, p),
            None => phrase,
        },
        mois: ecran,
        engagement: id,
        ouvertes,
        brouillon,
        enregistre_dit: note_de_la_carte(crate::enveloppe::enregistre_dit(Some(a)), a_completer.is_some()),
        a_completer,
        apercu,
        etat_du_mois,
        enregistre_a: Some(a),
    })
}

/// La carte d'adresse `id` de l'ecran de `mois`, en saisie (ni validee, ni modifiee) : celle d'un engagement, ou d'un
/// versement de rappels d'un contrat fini, qui en saisie a les memes gestes ; rendue telle que la compagnie l'a apres le
/// geste (`etapes::CarteRendue`) ; `manque`, s'il lui manque une case pour se calculer (son apercu le dit).
fn ecrite_en_saisie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, id: &AdresseDeLaCarte, manque: bool) -> crate::etapes::CarteRendue {
    let gestes = crate::engagement::GestesDeLaCarte::de(mois, id, None, false).avec_ce_qui_manque(manque);
    crate::etapes::CarteRendue::de(ctx, mois, crate::etapes::QuelleCarte::Ecrite { id, gestes, compagnie, route: Route::EnregistrerSaisie })
}

/// LE MOIS `ecran` OU VIT LA CARTE D'ADRESSE `id` QU'ON VIENT D'ECRIRE, tel que l'ecran le montre (`apercu`) : ses chiffres, et cette seule carte avec sa paie (`Rendues::Seule`, les autres n'ont pas change) ; et ce qui
/// manque a la carte pour se calculer, lu sur sa paie a completer : sa paie ne se calcule qu'une fois.
/// L'apercu qui refuse se lit a sa place, et la carte n'y a rien a completer.
fn le_mois_de_la_carte(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, ecran: Mois, id: &AdresseDeLaCarte) -> (crate::enveloppe::Reponse, Option<ACompleter>) {
    let lu = apercu(ctx, compagnie, ecran, Rendues::Seule(id));
    let a_completer = match &lu {
        Ok(a) => a.paies.iter().find(|p| p.engagement == *id).and_then(|p| match &p.paie {
            PaieVue::ACompleter(x) => Some(x.a_completer.clone()),
            _ => None,
        }),
        Err(_) => None,
    };
    (crate::enveloppe::Reponse::de(Route::Apercu, lu.and_then(en_json)), a_completer)
}

/// LES ETAPES DE `ecran`, telles qu'`etat-du-mois` les rend (`etat_garde::etapes_du_mois`), SEULEMENT QUAND L'ECRITURE
/// CHANGE CE QU'ELLES LISENT DE LA CARTE (`change`) : elle nait, elle part, ce qu'elles lisent d'elle en saisie change
/// (`etapes::LuParLesEtapes`), ou elle devient modifiee ou ne l'est plus ; et seulement quand elle reste sur l'ecran de `mois`, celui ou
/// on l'a ecrite (partie dans un autre mois, la page relit l'ecran qui la montre). Sinon rien ne se calcule : les etapes
/// ne changent pas.
fn etapes_si_elles_changent(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, ecran: Mois, change: bool) -> Option<crate::enveloppe::Reponse> {
    (change && ecran == mois).then(|| crate::etat_garde::etapes_du_mois(ctx, compagnie, ecran))
}

/// CE QUE LES ETAPES LISAIENT DE LA CARTE EN SAISIE `carte`, D'ADRESSE `id` DE `mois`, AVANT QU'ON L'ECRIVE
/// (`etapes::LuParLesEtapes`) : ses cases, telles qu'elle les dit, et si elle est a completer, tel que sa seule affiche
/// le dit (`engagement::affiches::affichee`) ; rien ne se calcule pour le savoir. `None` : on ne le sait pas sans
/// calcul (son affiche ne dit pas vrai, la carte n'est pas de ce mois), et les etapes se rendent avec l'ecriture. Une
/// lecture que la compagnie peut corriger (une fiche, un engagement qui ne se lit pas) ne le dit pas non plus : les
/// etapes se rendent, et disent elles-memes ce qui ne se lit pas. Le disque qui refuse et un defaut du logiciel
/// remontent.
fn lu_par_les_etapes_avant(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, id: &AdresseDeLaCarte, carte: &SaisieCarte) -> R<Option<crate::etapes::LuParLesEtapes>> {
    let lu = || -> R<Option<bool>> {
        let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
        let Some(vue) = stock.vue_du_mois(mois)? else { return Ok(None) };
        let Some(i) = stock.adresses_du_mois(mois)?.iter().position(|a| a == id) else { return Ok(None) };
        let commun = engagement::affiches::Commun::de(ctx, env!("PAIE_SOURCES"))?;
        Ok(engagement::affiches::affichee(ctx, compagnie, &commun, &vue, i)?.map(|r| r.is_err()))
    };
    let a_completer = match lu() {
        Ok(a) => a,
        Err(e) if e.vient_du_disque() || e.classe == Some(Classe::DefautDuLogiciel) => return Err(e),
        Err(_) => None,
    };
    Ok(a_completer.map(|a| crate::etapes::LuParLesEtapes::de(carte, a)))
}

/// LA CARTE D'UN VERSEMENT DE RAPPELS D'UN CONTRAT FINI (`v`, d'adresse `id`) PREND SES CHANGEMENTS comme toute carte
/// (`Changements::appliquer`), puis s'ecrit ou sa regle la met (`engagement::etats::versement_de_la_carte`) : le
/// versement de son contrat, celui d'un autre contrat fini qu'elle nomme maintenant, ou un engagement en saisie
/// (`carte_ecrite`) quand elle ne verse plus seulement des rappels d'un contrat fini ; le versement d'avant s'efface
/// alors (`engagement::etats::retirer_le_versement`). Rien n'a change : rien ne s'ecrit, la reponse le dit.
fn enregistrer_le_versement(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, refus_du_mois: R<()>, fichiers: engagement::stock::Brouillon, id: AdresseDeLaCarte,
    v: engagement::etats::CarteDeVersement, changements: engagement::carte::Changements,
) -> R<CarteEcrite> {
    let qui = qui_de_la_carte(ctx, &v.carte);
    let mut brouillon = Brouillon::de_la_carte(&v.carte, &qui).map_err(|m| m.reclasser(Classe::Refuse))?;
    let avant = brouillon.en_carte();
    let metiers = metiers_de_la_compagnie(ctx);
    let applique = changements.appliquer(ctx, mois, None, &mut brouillon, &metiers, &|c, code| ligne_neuve(ctx, mois, c, code), |b| qui_de_la_carte(ctx, &b.en_carte()));
    if applique.is_ok() && brouillon.en_carte() == avant {
        let (apercu, a_completer) = le_mois_de_la_carte(ctx, compagnie, mois, &id);
        return Ok(CarteEcrite {
            carte: ecrite_en_saisie(ctx, compagnie, mois, &id, a_completer.is_some()),
            phrase: Phrase::fixe(crate::enveloppe::RIEN_N_A_CHANGE),
            mois,
            engagement: id,
            ouvertes: None,
            brouillon,
            enregistre_dit: note_de_la_carte(crate::enveloppe::enregistre_dit(None), a_completer.is_some()),
            a_completer,
            apercu,
            etat_du_mois: None,
            enregistre_a: None,
        });
    }
    refus_du_mois?;
    applique.map_err(|m| m.reclasser(Classe::Refuse))?;
    let carte = engagement::etats::avec_les_contrats_vises(ctx, mois, &brouillon.en_carte(), None)?;
    match engagement::etats::versement_de_la_carte(ctx, mois, &carte)? {
        Some(n) => {
            if n != v.numero {
                engagement::etats::retirer_le_versement(ctx, &v.salarie, &v.numero, mois).map_err(|m| m.reclasser(Classe::Refuse))?;
            }
            // Ce que les etapes lisaient du versement ne se sait pas sans calcul (`lu_par_les_etapes_avant` ne lit que
            // les engagements) : elles se rendent avec lui.
            versement_ecrit(ctx, compagnie, mois, fichiers, &carte, &n)
        }
        None => {
            engagement::etats::retirer_le_versement(ctx, &v.salarie, &v.numero, mois).map_err(|m| m.reclasser(Classe::Refuse))?;
            // Le versement part, un engagement nait.
            carte_ecrite(ctx, compagnie, mois, fichiers, None, &brouillon, None, false, None)
        }
    }
}

/// LA CARTE `carte` S'ECRIT EN VERSEMENT DE RAPPELS DU CONTRAT FINI `n` de son salarie
/// (`engagement::etats::ecrire_le_versement`, ses lignes et son jour de paiement), et se relit a l'ecran de `mois` : son
/// adresse, son brouillon, ce qui manque a son calcul. Ce que les etapes lisaient d'elle avant ne se sait pas sans
/// calcul (elle nait, ou c'etait un versement) : les etapes se rendent avec elle.
fn versement_ecrit(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, fichiers: engagement::stock::Brouillon, carte: &SaisieCarte, n: &engagement::numeros::NumeroContrat) -> R<CarteEcrite> {
    let salarie = carte.salarie.clone().ok_or_else(|| refus("la carte ne nomme pas son salarié"))?;
    engagement::etats::ecrire_le_versement(ctx, &salarie, n, mois, carte.lignes().to_vec(), carte.date_paiement).map_err(|m| m.reclasser(Classe::Refuse))?;
    let ne_se_relit_pas = || erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Le versement écrit ne se relit pas."));
    let contrat = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(&salarie, n)?.ok_or_else(ne_se_relit_pas)?;
    let id = AdresseDeLaCarte::du_versement(&contrat, mois).map_err(|m| m.reclasser(Classe::Refuse))?;
    let v = engagement::etats::versement_a_l_adresse(ctx, mois, &id)?.ok_or_else(ne_se_relit_pas)?;
    let brouillon = Brouillon::de_la_carte(&v.carte, &qui_de_la_carte(ctx, &v.carte)).map_err(|m| m.reclasser(Classe::Refuse))?;
    fichiers.ecrire()?;
    crate::accueil::suppression::sortir_de_la_demo(&ctx.racine, mois).map_err(|m| m.reclasser(Classe::Disque))?;
    let (apercu, a_completer) = le_mois_de_la_carte(ctx, compagnie, mois, &id);
    let etat_du_mois = etapes_si_elles_changent(ctx, compagnie, mois, mois, true);
    let a = socle::temps::secondes().a_la_seconde();
    Ok(CarteEcrite {
        carte: ecrite_en_saisie(ctx, compagnie, mois, &id, a_completer.is_some()),
        phrase: match &a_completer {
            Some(m) => socle::phrase!("Carte enregistrée ; à compléter avant de valider : {}", m.phrase()),
            None => Phrase::fixe("Carte enregistrée."),
        },
        mois,
        engagement: id,
        ouvertes: None,
        brouillon,
        enregistre_dit: note_de_la_carte(crate::enveloppe::enregistre_dit(Some(a)), a_completer.is_some()),
        a_completer,
        apercu,
        etat_du_mois,
        enregistre_a: Some(a),
    })
}

/// LE BROUILLON QU'ECRIT L'ENGAGEMENT DE LA CARTE D'ADRESSE `id` de l'ecran de `mois` : sa vue de ce mois
/// (`engagement::stock::Objet::vue`), lue en brouillon, avec la ligne du metier cree qu'il garde (sa cle portee,
/// `saisie::Carte::metier_cree`).
pub(crate) fn brouillon_ecrit(ctx: &Contexte, mois: Mois, id: &AdresseDeLaCarte) -> R<Brouillon> {
    Ok(brouillon_et_qui(ctx, mois, id)?.0)
}

/// Le brouillon qu'ecrit l'engagement de la carte d'adresse `id` de l'ecran de `mois` (`brouillon_ecrit`), son salarie
/// tel qu'un refus le nomme, et l'engagement lui-meme, lu seul (`engagement::stock::a_l_adresse`).
fn brouillon_et_qui(ctx: &Contexte, mois: Mois, id: &AdresseDeLaCarte) -> R<(Brouillon, String, engagement::stock::Objet)> {
    let o = engagement::stock::a_l_adresse(ctx, mois, id).map_err(|m| m.reclasser(Classe::Refuse))?;
    let qui = engagement::etats::qui_de(ctx, &o);
    let vue = o.vue(mois, &ctx.lu.catalogues)?.ok_or_else(|| engagement::stock::hors_de_ce_mois(mois, &qui))?;
    let b = Brouillon::de_la_carte(&vue, &qui).map_err(|m| m.reclasser(Classe::Refuse))?;
    Ok((b, qui, o))
}

/// CE QUE LA CARTE D'UN ENGAGEMENT PROPOSE (`engagement::proposees::Proposees`) : la rubrique d'une ligne neuve
/// (`par_defaut`), et la liste ou la rubrique d'une ligne se choisit (`liste`, `liste::ListeLongue::Rubriques` :
/// celles que la carte cite en tete, puis les autres), que la route `liste` rend quand on l'ouvre.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct Propose {
    par_defaut: Option<droit::catalogue::CodeDeRubrique>,
    liste: crate::liste::ListeLongue,
}

impl Propose {
    /// Ce que `p` propose, a `jour`.
    fn de(p: engagement::proposees::Proposees, jour: &socle::date::Jour) -> Propose {
        Propose { par_defaut: p.par_defaut, liste: crate::liste::ListeLongue::Rubriques { jour: *jour, citees: p.citees } }
    }
}

/// LA CARTE NEUVE DE NATURE `n` TELLE QU'ELLE S'OUVRE, et le geste qui l'ecrit : sans ligne, puisqu'elle ne nomme pas
/// encore son salarie (sa premiere ligne nait quand elle le nomme, `enregistrer_saisie`).
fn carte_neuve(mois: Mois, n: NatureDeContrat) -> (Brouillon, crate::etapes::Action) {
    let enregistrer = crate::etapes::action(Route::EnregistrerSaisie, ChargeCase { mois, carte: CarteVisee::Neuve(n), changements: engagement::carte::Changements::aucun() }, None, "Enregistrer".into());
    (Brouillon::neuf(n), enregistrer)
}

/// `copier-engagement` : la carte proposee a un autre salarie, copiee de l'engagement `c.engagement`
/// (`Brouillon::proposee_a_un_autre_salarie`) ; rien n'est ecrit. La carte montree est faite des changements que son
/// geste ecrira, appliques a une carte neuve par le seul chemin d'une carte (`Changements::appliquer`) : ce qui s'ecrit
/// est ce qu'elle montrait, et un refus nomme la carte neuve (`qui_de_la_carte`).
fn copier_engagement(ctx: &Contexte, c: ChargeCarteProposee) -> R<CarteProposee> {
    let mois = c.mois;
    // Une carte se copie de ce qu'elle montre : une carte validee qu'on modifie, de son brouillon ; la carte d'un
    // versement de rappels d'un contrat fini comme les autres.
    let (source, qui) = match engagement::etats::versement_a_l_adresse(ctx, mois, &c.engagement).map_err(|m| m.reclasser(Classe::Refuse))? {
        Some(v) => {
            let qui = qui_de_la_carte(ctx, &v.carte);
            let (carte, _) = carte_montree_du_versement(ctx, mois, &v)?;
            (Brouillon::de_la_carte(&carte, &qui).map_err(|m| m.reclasser(Classe::Refuse))?, qui)
        }
        None => match carte_validee(ctx, mois, &c.engagement)? {
            Some(sur) => {
                let qui = qui_de_la_carte(ctx, &sur.ecrite);
                (Brouillon::de_la_carte(sur.montree(mois), &qui).map_err(|m| m.reclasser(Classe::Refuse))?, qui)
            }
            None => {
                let (source, qui, _) = brouillon_et_qui(ctx, mois, &c.engagement)?;
                (source, qui)
            }
        },
    };
    let n = source.nature();
    let changements = source.proposee_a_un_autre_salarie(&ctx.lu.regles()?);
    let mut brouillon = Brouillon::neuf(n);
    let metiers = metiers_de_la_compagnie(ctx);
    changements.clone().appliquer(ctx, mois, None, &mut brouillon, &metiers, &|c, code| ligne_neuve(ctx, mois, c, code), |b| qui_de_la_carte(ctx, &b.en_carte())).map_err(|m| m.reclasser(Classe::Refuse))?;
    Ok(CarteProposee {
        carte: crate::etapes::CarteRendue::de(ctx, mois, crate::etapes::QuelleCarte::Neuve),
        phrase: socle::phrase!("Copie de l'engagement de {}, sans son salarié : choisissez-le. La carte s'écrit à sa première case changée.", qui),
        ouvertes: CasesDeLaSaisie::de(ctx, &brouillon.en_carte())?,
        brouillon,
        enregistrer: crate::etapes::action(
            Route::EnregistrerSaisie,
            ChargeCase { mois, carte: CarteVisee::Neuve(n), changements },
            None,
            "Enregistrer".into(),
        ),
    })
}

/// AVANT TOUTE ECRITURE D'UN ENGAGEMENT (saisir, valider, modifier, retirer) : les trois refus du mois : des paies
/// importees (`refuser_si_importe`), un exercice clos (`refuser_si_clos`), un mois d'avant la premiere embauche
/// (`refuser_si_avant_la_premiere_embauche`).
pub(crate) fn avant_d_ecrire(ctx: &Contexte, mois: Mois) -> R<()> {
    refuser_si_importe(ctx, mois)?;
    refuser_si_clos(ctx, mois)?;
    refuser_si_avant_la_premiere_embauche(ctx, mois)
}

/// LA CARTE D'UN ENGAGEMENT EN SAISIE, ECRITE (`engagement::stock::ecrire_la_carte`) : `saisie`, et `id`, son adresse
/// (absente : un engagement neuf). Un mois sans fichier le prend avec ce qu'il dit par defaut
/// (`engagement::stock::squelette`). Une carte a laquelle il manque un fait s'ecrit aussi : seule la validation refuse. Rend
/// l'ecran qui montre l'engagement ecrit et son adresse (`engagement::stock::ecrire_la_carte`), et le mois du fichier qui
/// le porte. L'appelant a passe les refus du mois (`avant_d_ecrire`) et tient le brouillon de fichiers (`engagement::stock::Brouillon`).
pub(crate) fn ecrire_une_carte(ctx: &Contexte, lu: Mois, id: Option<&AdresseDeLaCarte>, saisie: &SaisieCarte) -> R<(Mois, AdresseDeLaCarte, Mois)> {
    // L'ENGAGEMENT S'ECRIT AU MOIS QUE SES DATES DISENT (`engagement::stock::Stock::ou_s_ecrit`) : ce mois-la passe les memes
    // refus que celui de la carte (`refuser_au_mois_qui_le_recoit`), et donne ce qu'il dit par defaut.
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let o = id.map(|a| stock.a_l_adresse(lu, a)).transpose().map_err(|m| m.reclasser(Classe::Refuse))?;
    let fichier = stock.ou_s_ecrit(lu, o.as_ref(), saisie);
    let ecrit_dans = o.as_ref().map(|o| o.place.fichier);
    refuser_au_mois_qui_le_recoit(ctx, lu, ecrit_dans, fichier)?;
    let (ecran, id) = engagement::stock::ecrire_la_carte(ctx, lu, id, saisie).map_err(|m| m.reclasser(Classe::Refuse))?;
    Ok((ecran, id, fichier))
}

/// UN ENGAGEMENT QUI PASSE AU MOIS `fichier` QUE SES DATES DISENT (depuis le fichier `ecrit_dans`, ou neuf : `None`), que
/// la carte de `lu` ecrit : le mois qui le recoit passe les refus du mois de la carte (`avant_d_ecrire` : des paies
/// importees, un exercice clos, un mois d'avant la premiere embauche), et le mois qu'il quitte celui d'un exercice clos
/// (il y perdrait sa paie). Rien n'est ecrit.
pub(crate) fn refuser_au_mois_qui_le_recoit(ctx: &Contexte, lu: Mois, ecrit_dans: Option<Mois>, fichier: Mois) -> R<()> {
    if fichier != lu && ecrit_dans != Some(fichier) {
        refuser_si_importe(ctx, fichier)?;
        refuser_si_clos(ctx, fichier)?;
        refuser_si_avant_la_premiere_embauche(ctx, fichier)?;
    }
    if let Some(quitte) = ecrit_dans.filter(|q| *q != fichier && *q != lu) {
        refuser_si_clos(ctx, quitte)?;
    }
    Ok(())
}

/// CE QUI MANQUE A CHAQUE ENGAGEMENT DE LA SAISIE `data` pour se calculer, dans son ordre (`None` : rien). Une saisie
/// qui se calcule entiere n'a rien qui manque. Sinon, chaque engagement en saisie se calcule seul avec les engagements
/// valides du mois qui ne manquent de rien, ce que son calcul lit (une carte en saisie ne lit que les cartes validees de
/// son salarie, `engagement::charger_donnees`) : le refus d'un engagement ne se pose que sur lui. Un engagement valide ne
/// manque de rien, sa validation l'a calcule, sauf les indemnites journalieres d'un arret venu apres elle
/// (`engagement::maintien::indemnites_a_dire`).
pub(crate) fn manques_de_la_saisie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois) -> Vec<Option<Echec>> {
    let tous = &data.engagements;
    let mois = data.mois;
    let a_dire = |e: &SaisieCarte| -> Option<Echec> {
        if !e.est_validee() {
            return None;
        }
        // Ce qui empeche de les lire manque aussi a l'engagement.
        match engagement::maintien::indemnites_a_dire(ctx, compagnie, e, mois) {
            Ok(manque) => manque.map(socle::echec::refus),
            Err(m) => Some(m),
        }
    };
    let valides: Vec<Option<Echec>> = tous.iter().map(a_dire).collect();
    // Une carte en saisie dont une affiche dit vrai manque de ce qu'elle garde : rien, ou son refus
    // (`engagement::affiches::affichees`) ; elle ne se calcule pas. Une configuration qui ne se lit pas n'en montre
    // aucune : chaque carte se calcule, et son calcul le dit.
    let affichees = match engagement::affiches::Commun::de(ctx, env!("PAIE_SOURCES")).and_then(|commun| engagement::affiches::affichees(ctx, compagnie, &commun, data)) {
        Ok(a) => a,
        Err(_) => vec![None; tous.len()],
    };
    // Chaque autre carte en saisie manque de ce que son calcul refuse : le calcul de la carte seule avec les cartes
    // validees qui ne manquent de rien (`engagement::affiches::la_carte_seule`), celui que l'ecran montre. Ce qui
    // empeche de lire les paies ecrites manque a chacune.
    let gardes: Vec<usize> = (0..tous.len()).filter(|j| !tous[*j].est_validee() || valides[*j].is_none()).collect();
    let lue = VueDuMois { engagements: gardes.iter().map(|j| tous[*j].clone()).collect(), ..data.clone() };
    let relues = if tous.iter().zip(&affichees).all(|(e, a)| e.est_validee() || a.is_some()) { Ok(Vec::new()) } else { paies_ecrites(ctx, compagnie, &lue, mois) };
    let mut manques = Vec::new();
    for (j, (e, manque)) in tous.iter().zip(valides).enumerate() {
        if e.est_validee() {
            manques.push(manque);
            continue;
        }
        if let Some(a) = &affichees[j] {
            manques.push(a.clone().err());
            continue;
        }
        let rang = gardes.partition_point(|g| *g < j);
        manques.push(match &relues {
            Ok(relues) => match engagement::affiches::la_carte_seule(ctx, compagnie, &lue, rang, relues) {
                Ok(s) => s.paie.as_ref().err().cloned(),
                Err(m) => Some(m),
            },
            Err(m) => Some(m.clone()),
        });
    }
    // Une carte validee sans paie ecrite du mois se calcule pour l'ecran (`paies_de_l_ecran`) : quand une valeur qu'elle lit
    // est a saisir de nouveau, elle porte le refus qui la nomme, et les autres se montrent ; celle dont la paie est ecrite
    // se lit.
    let mut ecrites = None;
    for (j, (e, x)) in tous.iter().zip(manques.iter_mut()).enumerate() {
        if !e.est_validee() || x.is_some() {
            continue;
        }
        let Err(m) = ctx.exiger_lisible(droit::fiche::CeQueRegleUneCase::LaPaie, e.debut_lu(), &e.salarie, &e.spectacle) else { continue };
        *x = match ecrites.get_or_insert_with(|| paies_ecrites(ctx, compagnie, data, mois)) {
            Ok(ecrites) => ecrites.get(j).is_none_or(Option::is_none).then_some(m),
            Err(illisible) => Some(illisible.clone()),
        };
    }
    manques
}

/// CE QUI MANQUE A L'ENGAGEMENT `i` DE LA SAISIE `data` (`manques_de_la_saisie`), sur ce que son calcul lit : les
/// engagements de son salarie (une paie ne lit que les siens, `engagement::etats`). Les autres salaries du mois ne se
/// calculent pas pour lui.
pub(crate) fn manque_de(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois, i: RangDansLeMois) -> Option<Echec> {
    let e = i.dans(&data.engagements)?;
    let cle = &e.salarie;
    let mut rang = 0;
    let mut siens = Vec::new();
    for (j, x) in RangDansLeMois::de_chacun(&data.engagements) {
        let meme_salarie = cle.is_some() && x.salarie == *cle;
        if j == i {
            rang = siens.len();
        }
        if j == i || meme_salarie {
            siens.push(x.clone());
        }
    }
    manques_de_la_saisie(ctx, compagnie, &VueDuMois { engagements: siens, ..data.clone() }).swap_remove(rang)
}


// ------------------------------------------------------------------ le montant vise


/// Ce qui a change, de l'engagement `avant` a l'engagement `apres` (la saisie que la recherche a ajustee).
fn ce_qui_a_change(avant: &SaisieCarte, apres: &SaisieCarte, index: RangDansLeMois) -> CeQuiChange {
    let mut lignes = Vec::new();
    for (rang, (a, b)) in engagement::ligne::RangDeLigne::de_chacun(avant.lignes().iter().zip(apres.lignes().iter())) {
        let par_unite = |l: &LignePaie| l.taux().and_then(engagement::ligne::TauxDeLigne::par_unite);
        let (ta, tb) = (par_unite(a), par_unite(b));
        if ta.is_none() && tb.is_none_or(|t| t.est_nul()) {
            continue; // restee sans taux : rien a ecrire
        }
        if ta != tb {
            lignes.push(TauxQuiChange { rang, rubrique: b.rubrique().clone(), taux_avant: ta, taux: tb });
        }
    }
    let change = avant.salaire_mensuel != apres.salaire_mensuel;
    CeQuiChange { index, salaire_mensuel: change.then_some(apres.salaire_mensuel), lignes }
}

/// Le salaire du mois qui change, ecrit en nombre (`null` : il n'en dit plus).
fn salaire_qui_change<S: serde::Serializer>(s: &Option<Option<MontantUnitaire>>, ser: S) -> Result<S::Ok, S::Error> {
    match s {
        Some(x) => socle::grandeurs::ecrit::nombre_json::option::serialize(x, ser),
        None => ser.serialize_none(),
    }
}

/// CE QUE CHANGE LA FACTURE de la ligne de frais `ligne` de l'engagement `engagement` (son brouillon enregistre, celui de
/// sa carte validee qu'on modifie compris, `mois_vu_par`) : la carte sans aucune facture, comparee a celle dont chaque jour en a une a son taux
/// (`engagement::viser::la_facture`). N'ecrit rien.
fn la_facture(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargeLaFacture) -> R<LaFacture> {
    let (data, ids) = mois_vu_par(ctx, c.mois, Some(&c.engagement))?;
    let i = rang_a_l_adresse(ctx, c.mois, &ids, &c.engagement)?;
    let f = engagement::viser::la_facture(ctx, compagnie, &data, i, c.ligne).map_err(|r| match r {
        engagement::viser::RefusVisee::Refus(m) => m,
        engagement::viser::RefusVisee::Calcul(m) => refus_du_calcul_de(ctx, compagnie, &data, i, m),
    })?;
    if f.brut.au_centime().est_nul() {
        return Ok(LaFacture { phrase: Phrase::fixe("Sur cette carte, la facture ne change rien.") });
    }
    let eur = |m: Montant| socle::texte::euros(m.au_centime());
    Ok(LaFacture {
        phrase: socle::phrase!(
            "Sur cette carte, sans aucune facture : {} entrent dans le brut ; le salarié touche {} de moins en net, et cotise sur ce montant pour ses droits (retraite, chômage) ; la compagnie paie {} de cotisations de plus.",
            eur(f.brut),
            eur(f.net),
            eur(f.cotisations)
        ),
    })
}

/// Le taux qu'il faudrait, pour que l'engagement `engagement` (l'adresse de sa carte ; son brouillon enregistre, celui de sa carte
/// validee qu'on modifie compris, `mois_vu_par`), ou sa ligne `ligne`, coute CE montant ; sans montant, d'ou l'on part. N'ecrit rien.
fn ajuster(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargeAjuster) -> R<Ajuste> {
    let texte = c.mois.libelle(Graphie::Accentuee);
    let (data, ids) = mois_vu_par(ctx, c.mois, Some(&c.engagement))?;
    let i = rang_a_l_adresse(ctx, c.mois, &ids, &c.engagement)?;
    let du_moteur = |r: engagement::viser::RefusVisee| match r {
        engagement::viser::RefusVisee::Refus(m) => m,
        engagement::viser::RefusVisee::Calcul(m) => refus_du_calcul_de(ctx, compagnie, &data, i, m),
    };
    let offertes = engagement::viser::offertes(c.ligne);
    let mut depart = Vec::new();
    for (&cible, montant) in offertes.iter().zip(engagement::viser::depart(ctx, compagnie, &data, i, c.ligne, offertes).map_err(du_moteur)?) {
        depart.push(Depart { cible, libelle: socle::liste::ListeFermee::libelle(&cible)?, montant: montant.au_centime() });
    }
    let (cible, montant) = match (c.cible, c.montant) {
        (Some(cible), Some(montant)) => (cible, montant),
        (None, None) => {
            let dits: Vec<String> = depart.iter().map(|d| format!("{} {}", d.libelle, socle::texte::euros(d.montant))).collect();
            return Ok(Ajuste { phrase: socle::phrase!("{}.", socle::texte::capitaliser(&dits.join(" · "))), depart, viser: Some(MOTS_DE_LA_VISEE), trouve: None });
        }
        (Some(_), None) | (None, Some(_)) => {
            return Err(refus("Un montant visé se dit avec ce qui se vise (cible) et combien (montant) ; sans l'un ni l'autre, la route dit d'où l'on part."));
        }
    };
    let vise = socle::grandeurs::courte(montant).au_centime();
    if vise <= Montant::ZERO {
        return Err(refus(format!("Un montant vise se dit en euros et il est positif (recu : {}).", socle::grandeurs::ecrit::texte::dit(vise))));
    }
    let v = engagement::viser::viser(ctx, compagnie, &data, i, c.ligne, cible, vise).map_err(du_moteur)?;
    // Le calcul rend une paie par engagement de la saisie visee, dans son ordre.
    let apres_et_paie = RangDansLeMois::de_chacun(&v.saisie.engagements).zip(&v.paies).find(|((j, _), _)| *j == i).map(|((_, e), p)| (e, p));
    let (avant, apres, paie) = match (i.dans(&data.engagements), apres_et_paie) {
        (Some(a), Some((b, p))) => (a, b, p),
        _ => return Err(socle::refus!("{} : l'engagement visé n'a pas de paie calculée.", texte)),
    };
    let vue = vue_paie(ctx, paie, i, &c.engagement, &v.saisie, &lignes_preremplies(ctx, &v.saisie))?;
    let atteint = v.atteint.au_centime();
    let mut change = ce_qui_a_change(avant, apres, i);
    // Une ligne visee seule change seule : une autre ligne au tarif de la convention, que la visee calcule a son taux,
    // garde sa case vide.
    if let Some(k) = c.ligne {
        change.lignes.retain(|l| l.rang == k);
    }
    // Le taux qu'il faudrait : chaque ligne qui change, puis le salaire du mois s'il change.
    let mut faut: Vec<String> = change
        .lignes
        .iter()
        .map(|l| {
            let taux = match l.taux {
                Some(t) => format!("{} à {}", l.rubrique, socle::texte::euros_du_taux(t)),
                None => l.rubrique.to_string(),
            };
            match l.taux_avant {
                Some(a) => format!("{} au lieu de {}", taux, socle::texte::euros_du_taux(a)),
                None => taux,
            }
        })
        .collect();
    if let Some(Some(s)) = &change.salaire_mensuel {
        faut.push(format!("salaire du mois à {}", socle::texte::euros_du_taux(*s)));
    }
    let avec = if faut.is_empty() { String::new() } else { format!(" ; {}", faut.join(", ")) };
    let ecart = atteint - vise;
    let pres = if ecart.est_nul() {
        " au centime près".to_string()
    } else {
        // Aucun taux au dix-millieme n'atteint le montant au centime (un centime de brut fait bouger les cotisations de
        // plusieurs centimes) : la visee rend le plus proche.
        format!(" ({}{} : au plus près)", if ecart > Montant::ZERO { "+" } else { "" }, socle::texte::euros(ecart))
    };
    // La ligne se nomme par sa rubrique (« ligne Cachet ») ; son rang n'est que celui de la charge.
    let de_la_ligne = match c.ligne {
        Some(k) => format!(" (ligne {})", engagement::viser::nom_de_la_ligne(ctx.lu.catalogues()?, avant, k, c.mois)?),
        None => String::new(),
    };
    let cible_dite = socle::texte::capitaliser(socle::liste::ListeFermee::libelle(&cible)?);
    Ok(Ajuste {
        phrase: socle::phrase!("{}{} : visé {} → {}{}{}.", cible_dite, de_la_ligne, socle::texte::euros(vise), socle::texte::euros(atteint), pres, avec),
        depart,
        viser: None,
        trouve: Some(Trouve {
            cible,
            vise,
            atteint,
            ecart,
            facteur: v.facteur.a_decimales(6),
            tours: v.tours,
            changements: change
                .lignes
                .iter()
                .map(|l| engagement::carte::Changement::Ligne(engagement::carte::GesteDeLigne::Taux { ligne: l.rang, taux: l.taux }))
                .chain(change.salaire_mensuel.map(engagement::carte::Changement::SalaireMensuel))
                .collect(),
            engagements: [change],
            paies: [vue],
        }),
    })
}

// ============================================================== l'apercu

/// Le refus du calcul d'une saisie : le moteur refuse avec sa phrase, mais
/// quand la saisie elle-meme est encore incomplete (un spectacle pas encore
/// choisi, des jours ou des heures pas encore saisis :
/// `engagement::saisie_incomplete`) c'est cette phrase-la, sous son nom
/// (`SaisieIncomplete`), qui monte. La page les
/// dit sobrement ; l'ecran enregistre a chaque frappe, donc ce ne sont pas des
/// defauts du logiciel.
pub(crate) fn refus_du_calcul(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois, e: Echec) -> Echec {
    if engagement::saisie_incomplete(&e) {
        return e;
    }
    match engagement::refus_de_saisie_incomplete(ctx, compagnie, data) {
        Some(m) => m,
        None => e,
    }
}

/// LE REFUS DU CALCUL D'UN ACTE SUR L'ENGAGEMENT DE RANG `i` de la saisie `data` (valider, modifier, viser un montant) :
/// comme `refus_du_calcul`, mais la saisie incomplete qui monte est la sienne (`manque_de`), jamais celle d'un autre
/// salarie du mois : la case qui manque a une carte ne ferme pas l'acte d'une autre, qui garde son « à compléter ».
pub(crate) fn refus_du_calcul_de(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois, i: RangDansLeMois, e: Echec) -> Echec {
    if engagement::saisie_incomplete(&e) {
        return e;
    }
    match manque_de(ctx, compagnie, data, i) {
        Some(m) => m,
        None => e,
    }
}

/// LE MOIS QUE L'APERCU CALCULE : ses engagements tels qu'ils sont ecrits (le brouillon enregistre de chaque carte en
/// saisie, la validation de chaque engagement valide), dans l'ordre de l'ecran (`vue_du_mois`). Rend ce mois,
/// l'adresse de la carte de chacun de ses engagements, dans son ordre, et, au meme rang, chaque carte validee qu'on
/// modifie (`None` : pas modifiee), qui s'y calcule par son brouillon, dans le mois tel qu'elle le voit
/// (`vu_par_la_carte`). Rien ne s'ecrit.
fn mois_designe(ctx: &Contexte, mois: Mois) -> R<BrouillonsDuMois> {
    // Un mois qu'aucun engagement ne touche encore se calcule vide.
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let v = match stock.vue_du_mois(mois)? {
        Some(v) => v,
        None => VueDuMois::vide(mois),
    };
    avec_le_brouillon_de(ctx, &stock, mois, v, Brouillons::Aucun)
}

/// LE MOIS `v` TEL QUE L'ECRAN LE MONTRE : chaque engagement valide qui a un brouillon de ce mois par-dessus lui
/// (`engagement::stock::CarteEnBrouillon`) se montre par lui, a sa place ; les autres, tels qu'ils sont ecrits. Rend
/// aussi les adresses des cartes, et celles dont le brouillon ne se lit pas. Il ne se calcule pas : chaque carte se
/// calcule dans le mois tel qu'elle le voit (`apercu`).
fn avec_les_brouillons(ctx: &Contexte, stock: &engagement::stock::Stock, mois: Mois, v: VueDuMois) -> R<BrouillonsDuMois> {
    avec_le_brouillon_de(ctx, stock, mois, v, Brouillons::Tous)
}

/// LE MOIS `v` AVEC LES BROUILLONS `lesquels` (`Brouillons`) : une carte validee qui en a un de ce mois se montre par lui,
/// a sa place, les autres telles qu'elles sont validees (Leandre, 11/12/2026 : la version validee reste en fond pour les
/// autres cartes tant qu'elle n'est pas revalidee). Rend aussi les adresses des cartes, et chaque carte modifiee du mois,
/// prise ou non. UN BROUILLON QUI NE SE LIT PAS laisse sa carte telle qu'elle est validee : son refus est a elle seule
/// (`BrouillonsDuMois::refuses`), les autres cartes se lisent.
fn avec_le_brouillon_de(ctx: &Contexte, stock: &engagement::stock::Stock, mois: Mois, mut v: VueDuMois, lesquels: Brouillons<'_>) -> R<BrouillonsDuMois> {
    let texte = mois.libelle(Graphie::Accentuee);
    let objets = stock.du_mois(mois)?;
    let ids = stock.adresses_du_mois(mois)?;
    if ids.len() != v.engagements.len() {
        return Err(socle::refus!("{} : {} cartes pour {} engagements.", texte, ids.len(), v.engagements.len()));
    }
    let mut appliquees: Vec<Option<CarteModifiee>> = (0..ids.len()).map(|_| None).collect();
    let mut refuses = Vec::new();
    for (((o, ecrit), appliquee), id) in objets.iter().zip(v.engagements.iter_mut()).zip(appliquees.iter_mut()).zip(&ids) {
        // Le mois d'une seule carte ne lit pas le brouillon des autres.
        if matches!(lesquels, Brouillons::DeLaCarte(seule) if seule != id) {
            continue;
        }
        let Some(m) = o.brut.brouillon.as_ref().filter(|m| m.mois == mois && o.est_valide()) else { continue };
        let lu = Brouillon::de_la_carte(&m.carte, &qui_de_la_carte(ctx, ecrit)).and_then(|b| engagement::stock::en_forme(&b.en_carte()).map(|s| (b, s)));
        let (b, saisie) = match lu {
            Ok(x) => x,
            Err(e) if e.vient_du_disque() => return Err(e),
            Err(e) => {
                let qui = qui_de_la_carte(ctx, ecrit);
                let refus = e.reclasser(Classe::Refuse).reformuler(|p| format!("{} La modification de la carte de {} ne se lit donc pas : la carte se montre telle qu'elle est validée, et « Annuler » efface la modification.", p, qui));
                refuses.push(engagement::stock::CarteRefusee { objet: o.clone(), adresse: Some(id.clone()), refus, attend_son_numero: false });
                continue;
            }
        };
        // L'avenant du mois se deduit des termes dates de l'engagement ecrit (`stock::Objet::vue`) : le brouillon ne le
        // porte pas ; ses cles portees (la ligne du metier cree, la place de l'engagement) ne s'ecrivent pas
        // (`stock::en_forme`) : la carte changee reste celle de son engagement, quel que soit le debut qu'elle dit.
        let montree = SaisieCarte {
            date_modification: ecrit.date_modification.clone(),
            avant: ecrit.avant.clone(),
            metier_cree: ecrit.metier_cree.clone(),
            place: ecrit.place,
            ..saisie
        };
        if lesquels.prend(id) {
            *ecrit = montree.clone();
        }
        *appliquee = Some(CarteModifiee { brouillon: b, montree });
    }
    Ok(BrouillonsDuMois { vue: v, adresses: ids, modifiees: appliquees, refuses })
}

/// LE MOIS AVEC SES BROUILLONS (`avec_le_brouillon_de`) : sa vue, l'adresse de chaque carte, au meme rang chaque carte
/// validee qu'on modifie (`None` : pas modifiee, ou son brouillon ne se lit pas), et chaque carte dont le brouillon ne se
/// lit pas, avec son refus (`engagement::stock::CarteRefusee`) : elle se montre telle qu'elle est validee.
struct BrouillonsDuMois {
    vue: VueDuMois,
    adresses: Vec<AdresseDeLaCarte>,
    modifiees: Vec<Option<CarteModifiee>>,
    refuses: Vec<engagement::stock::CarteRefusee>,
}

impl BrouillonsDuMois {
    /// Le refus du brouillon de la carte d'adresse `id`, s'il ne se lit pas.
    fn refus_de(&self, id: &AdresseDeLaCarte) -> Option<&Echec> {
        self.refuses.iter().find(|c| c.adresse.as_ref() == Some(id)).map(|c| &c.refus)
    }
}

/// LE MOIS `data`, TEL QUE LE VOIT SA CARTE VALIDEE DE RANG `i` QU'ON MODIFIE : elle par son brouillon (`montree`), les
/// autres telles qu'elles sont validees (Leandre, 11/12/2026). Son calcul n'en lit qu'elle et les cartes validees de son
/// salarie (`engagement::affiches::seule`).
fn vu_par_la_carte(data: &VueDuMois, i: usize, montree: &SaisieCarte) -> R<VueDuMois> {
    let mut vu = data.clone();
    *vu.engagements.get_mut(i).ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une carte modifiée n'est pas dans le mois.")))? = montree.clone();
    Ok(vu)
}

/// CE QUI MANQUE A CHAQUE CARTE DU MOIS `data` (`manques_de_la_saisie`) ; a une carte validee qu'on modifie
/// (`montrees`), ce que refuse son calcul par son brouillon, celui que l'ecran montre (`engagement::affiches::la_carte_seule`) ;
/// a une autre carte validee, le refus de sa paie ecrite (`refusees`, `paies_refusees`).
fn manques_vus(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois, montrees: &[Option<SaisieCarte>], refusees: &[Option<Echec>]) -> Vec<Option<Echec>> {
    let mut manques = manques_de_la_saisie(ctx, compagnie, data);
    for (manque, refusee) in manques.iter_mut().zip(refusees) {
        *manque = manque.take().or_else(|| refusee.clone());
    }
    if montrees.iter().all(Option::is_none) {
        return manques;
    }
    let relues = paies_ecrites(ctx, compagnie, data, data.mois);
    for (i, (manque, montree)) in manques.iter_mut().zip(montrees).enumerate() {
        let Some(montree) = montree else { continue };
        let calcul = relues.as_ref().map_err(Clone::clone).and_then(|relues| engagement::affiches::la_carte_seule(ctx, compagnie, &vu_par_la_carte(data, i, montree)?, i, relues));
        *manque = match calcul {
            Ok(s) => s.paie.as_ref().err().cloned(),
            Err(m) => Some(m),
        };
    }
    manques
}

/// Au rang de chaque carte de `data`, le refus de sa paie ecrite (`paies_ecrites_ou_refus`) ; ce qui empeche de les lire
/// toutes est le refus de chacune.
fn paies_refusees(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois) -> Vec<Option<Echec>> {
    match paies_ecrites_ou_refus(ctx, compagnie, data, data.mois) {
        Ok(lues) => lues.into_iter().map(|p| p.and_then(Result::err)).collect(),
        Err(e) => vec![Some(e); data.engagements.len()],
    }
}

/// UNE CARTE VALIDEE QUE L'ECRAN MONTRE PAR SON BROUILLON (`avec_le_brouillon_de`) : son brouillon, et la carte qu'il
/// montre a sa place.
///
/// Carte validée que l'aperçu montre par son brouillon : son brouillon, et la carte qu'il montre à sa place, que
/// l'aperçu calcule dans le mois tel qu'elle le voit (elle par son brouillon, les autres telles qu'elles sont
/// validées).
struct CarteModifiee {
    brouillon: Brouillon,
    montree: SaisieCarte,
}

/// LE MOIS QUE LA CARTE D'ADRESSE `id` CALCULE (son aide, son montant vise, sa facture) : elle par son brouillon, les
/// autres telles qu'elles sont validees (`avec_le_brouillon_de`). Rend ce mois et l'adresse de la carte de chacun de ses
/// engagements. Rien ne s'ecrit.
pub(crate) fn mois_vu_par(ctx: &Contexte, mois: Mois, id: Option<&AdresseDeLaCarte>) -> R<(VueDuMois, Vec<AdresseDeLaCarte>)> {
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let v = match stock.vue_du_mois(mois)? {
        Some(v) => v,
        None => VueDuMois::vide(mois),
    };
    // Une carte neuve n'a pas de brouillon par-dessus elle : elle voit le mois tel qu'il est valide.
    let lesquels = match id {
        Some(id) => Brouillons::DeLaCarte(id),
        None => Brouillons::Aucun,
    };
    let b = avec_le_brouillon_de(ctx, &stock, mois, v, lesquels)?;
    // Le brouillon de cette carte qui ne se lit pas refuse ce qu'elle calcule, a elle seule.
    if let Some(e) = id.and_then(|id| b.refus_de(id)) {
        return Err(e.clone());
    }
    Ok((b.vue, b.adresses))
}

/// Les brouillons de cartes validees qu'un mois prend (`avec_le_brouillon_de`).
#[derive(Clone, Copy)]
enum Brouillons<'a> {
    /// Chacun, tel que l'ecran les montre.
    Tous,
    /// Celui de cette carte seule : les autres comptent telles qu'elles sont validees.
    DeLaCarte(&'a AdresseDeLaCarte),
    /// Aucun : le mois tel qu'il est valide.
    Aucun,
}

/// LE RANG DANS LE MOIS (`ids`, les adresses de ses cartes, `mois_vu_par`) DE LA CARTE D'ADRESSE `a`, pour un calcul qui
/// lit le mois : son engagement se lit d'abord a son adresse (`engagement::stock::a_l_adresse`), qui refuse pour elle
/// seule ; une carte qui n'est pas celle d'un engagement du mois (un versement de rappels) ne s'y calcule pas.
pub(crate) fn rang_a_l_adresse(ctx: &Contexte, mois: Mois, ids: &[AdresseDeLaCarte], a: &AdresseDeLaCarte) -> R<RangDansLeMois> {
    let o = engagement::stock::a_l_adresse(ctx, mois, a).map_err(|m| m.reclasser(Classe::Refuse))?;
    RangDansLeMois::du_premier(ids, |x| x == a).ok_or_else(|| engagement::stock::hors_de_ce_mois(mois, &engagement::etats::qui_de(ctx, &o)))
}

impl Brouillons<'_> {
    fn prend(self, id: &AdresseDeLaCarte) -> bool {
        match self {
            Brouillons::Tous => true,
            Brouillons::DeLaCarte(seule) => seule == id,
            Brouillons::Aucun => false,
        }
    }
}

/// Le salarie qu'une carte nomme, pour un refus (« Cette carte » sans lui).
pub(crate) fn qui_de_la_carte(ctx: &Contexte, c: &SaisieCarte) -> String {
    match &c.salarie {
        Some(s) => ctx.nomme(s),
        None => "Cette carte".to_string(),
    }
}

/// LES PAIES QUE L'ECRAN MONTRE POUR LA SAISIE `data` : un engagement valide se lit (sa paie ecrite, `etats::Valide::paie`),
/// un engagement en saisie se calcule, sans rien ecrire, comme un engagement valide qui n'a pas encore de paie ecrite
/// du mois. Un mois dont toutes les paies sont ecrites ne calcule rien.
///
/// L'ecran rend chaque engagement valide tel que le moteur le lui a montre (`valide` pose) : il retrouve le sien, sur le
/// disque, par son salarie et son numero de contrat (ecrit a la validation).
///
/// Rend aussi, au rang de chaque carte validee qu'on modifie (`vus`), sa paie telle qu'elle est validee : ce que le mois
/// compte (« Ce qui n'est pas validé n'existe pas »), la carte montrant son brouillon.
pub(crate) fn paies_de_l_ecran(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois, mois: Mois, ecrite: Option<usize>, vus: &[Option<VueDuMois>]) -> R<(Vec<Paie>, Vec<Option<Paie>>)> {
    // Une paie ecrite qui se refuse refuse l'ecran entier, que sa carte reprend a son compte (`apercu_des_paies`) ; celle
    // d'une carte qu'on modifie se montre par son brouillon, et le mois la compte par lui.
    let mut relues = Vec::new();
    let mut par_le_brouillon = Vec::new();
    for (i, p) in paies_ecrites_ou_refus(ctx, compagnie, data, mois)?.into_iter().enumerate() {
        let (lue, refusee) = match p {
            Some(Err(e)) if vus.get(i).is_none_or(Option::is_none) => return Err(e),
            Some(Err(_)) => (None, true),
            Some(Ok(p)) => (Some(p), false),
            None => (None, false),
        };
        par_le_brouillon.push(refusee);
        relues.push(lue);
    }
    let mut lues = relues.clone();
    // Une carte en saisie dont l'affiche dit encore vrai se lit (`engagement::affiches`) ; les autres se calculent
    // seules, du calcul que leurs autres lecteurs lisent dans le geste (`engagement::affiches::la_carte_seule`).
    // `ecrite` : la seule carte que le geste vient d'ecrire ; les affiches des autres se lisent sans se juger.
    let commun = engagement::affiches::Commun::de(ctx, env!("PAIE_SOURCES"))?;
    let refus = engagement::affiches::poser(ctx, compagnie, &commun, data, ecrite, &mut lues)?;
    // Une carte validee qu'on modifie (`vus`, le mois tel qu'elle le voit) se montre par la paie de son brouillon,
    // calculee seule comme une carte en saisie ; dans ce que les autres lisent (`lues`), elle reste telle qu'elle est
    // validee.
    let mut des_brouillons: Vec<Option<Paie>> = vec![None; data.engagements.len()];
    for (i, e) in data.engagements.iter().enumerate() {
        if let Some(vu) = vus.get(i).and_then(Option::as_ref) {
            let s = engagement::affiches::la_carte_seule(ctx, compagnie, vu, i, &relues)?;
            match &s.paie {
                Ok(p) => {
                    if par_le_brouillon.get(i).is_some_and(|x| *x) {
                        lues[i] = Some(p.clone());
                    }
                    des_brouillons[i] = Some(p.clone());
                }
                Err(m) => return Err(refus_du_calcul(ctx, compagnie, vu, m.clone())),
            }
            continue;
        }
        if e.est_validee() || lues[i].is_some() {
            continue;
        }
        if let Some(Some(m)) = refus.get(i) {
            return Err(refus_du_calcul(ctx, compagnie, data, m.clone()));
        }
        let s = engagement::affiches::la_carte_seule(ctx, compagnie, data, i, &relues)?;
        match &s.paie {
            Ok(p) => lues[i] = Some(p.clone()),
            Err(m) => return Err(refus_du_calcul(ctx, compagnie, data, m.clone())),
        }
    }
    // Restent les cartes validees sans paie ecrite du mois.
    let calculees = if lues.iter().any(Option::is_none) {
        engagement::pour_l_ecran(ctx, compagnie, data, &lues).map_err(|m| refus_du_calcul(ctx, compagnie, data, m))?.paies
    } else {
        Vec::new()
    };
    let mut out = Vec::new();
    let mut sous_les_brouillons = Vec::new();
    for (i, (l, b)) in lues.into_iter().zip(des_brouillons).enumerate() {
        let validee = match l {
            Some(l) => l,
            None => calculees.get(i).cloned().ok_or_else(|| socle::echec::refus("le calcul du mois n'a pas cette paie"))?,
        };
        match b {
            Some(b) => {
                out.push(b);
                sous_les_brouillons.push(Some(validee));
            }
            None => {
                out.push(validee);
                sous_les_brouillons.push(None);
            }
        }
    }
    Ok((out, sous_les_brouillons))
}

/// LES AFFICHES DU MOIS `mois`, REFAITES celles qui ne disent plus vrai (`engagement::affiches::refaire`), sur la saisie
/// telle qu'elle est ecrite, dans la marche d'un geste qui ecrit : apres lui, chacune se juge (`apres_l_ecriture`,
/// `ecrite` vide) ; la carte qu'on vient d'enregistrer (`ecrite`) se juge seule.
pub(crate) fn refaire_les_affiches(ctx: &Contexte, mois: Mois, ecrite: Option<&AdresseDeLaCarte>) -> R<()> {
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let Some(data) = stock.vue_du_mois(mois)? else {
        return Ok(());
    };
    let ecrite = match ecrite {
        Some(id) => stock.adresses_du_mois(mois)?.iter().position(|a| a == id),
        None => None,
    };
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    // Sans carte en saisie, aucune affiche ne se calcule : les paies ecrites ne se lisent pas.
    let relues = if data.engagements.iter().all(engagement::saisie::Carte::est_validee) { Vec::new() } else { paies_ecrites(ctx, compagnie, &data, mois)? };
    let commun = engagement::affiches::Commun::de(ctx, env!("PAIE_SOURCES"))?;
    engagement::affiches::refaire(ctx, compagnie, &commun, &data, ecrite, &relues)
}

/// AU RANG DE CHAQUE CARTE VALIDEE DE `data` qui a sa paie ecrite du mois, cette paie, lue ; `None` aux autres rangs, et a
/// celui d'une paie refusee (`paies_ecrites_ou_refus`) : sa carte le dit, les autres se montrent.
fn paies_ecrites(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois, mois: Mois) -> R<Vec<Option<Paie>>> {
    Ok(paies_ecrites_ou_refus(ctx, compagnie, data, mois)?.into_iter().map(|p| p.and_then(Result::ok)).collect())
}

/// `paies_ecrites`, chacune lue ou refusee : le refus d'un chapitre (`Echec::refuse_un_chapitre` : une page qui ne se lit
/// plus, une carte a refaire) reste a son rang ; une panne remonte.
fn paies_ecrites_ou_refus(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois, mois: Mois) -> R<Vec<Option<R<Paie>>>> {
    let disque = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.vue_du_mois(mois)?;
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let etats = if disque.is_some() { engagement::etats::tels_qu_ecrits(ctx, mois, &departs)? } else { Vec::new() };
    // TRAVAIL A FAIRE (chaine A) : l'engagement ecrit (`stock::Objet::champs`) se lit par ses cles.
    let qui = |b: &engagement::saisie::Carte| (b.salarie.clone(), b.numero.clone());
    let mut lues: Vec<Option<R<Paie>>> = Vec::new();
    for e in &data.engagements {
        let mut lue = None;
        if e.est_validee() {
            let sien = (e.salarie.clone(), e.numero.clone());
            // Un engagement valide sans paie ecrite du mois s'y calcule pour l'ecran.
            let mut trouve = None;
            for (j, x) in RangDansLeMois::de_chacun(&etats) {
                if x.valide().is_none() || sien.1.is_none() || qui(x.objet().carte()) != sien {
                    continue;
                }
                match x.paie_ecrite(&ctx.racine, mois) {
                    Ok(Some(_)) => {
                        trouve = Some((j, x));
                        break;
                    }
                    Ok(None) => {}
                    Err(e) if e.refuse_un_chapitre() => {
                        lue = Some(Err(e));
                        break;
                    }
                    Err(e) => return Err(e),
                }
            }
            if let (Some((j, x)), Some(d)) = (trouve, disque.as_ref()) {
                let v = x.valide().ok_or_else(|| socle::echec::refus("engagement en saisie"))?;
                lue = Some(match v.paie(ctx, compagnie, d, j) {
                    Err(e) if !e.refuse_un_chapitre() => return Err(e),
                    lue => lue,
                });
            }
        }
        lues.push(lue);
    }
    Ok(lues)
}

/// LA RUPTURE d'un engagement, telle que la page la propose (« Un imprévu… ») : le libelle de la porte et la fin du
/// contrat (celle qu'il dit, ou son dernier jour travaille quand il est aux cachets) ; si cette fin se signale, au motif
/// que dit la carte (au motif par defaut sans lui ; `Nature::signalement_fctu`, avec ce que la DSN sait du contrat : un
/// CDDU a son terme part dans la mensuelle s'il est infra DSN mensuelle, il se signale s'il est rompu avant ou deja
/// declare, au calendrier : `ConnuDeLaDsn::du_contrat`) ; et le choix vide des motifs (le defaut d'une fin qui ne se
/// signale pas), que la carte offre en tete de ses motifs (`CarteRendue`). La page ne decide rien.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Rupture {
    porte: &'static str,
    fin: Option<Jour>,
    /// Ce que devient cette fin : un signalement de fin de contrat, ou la DSN du mois (`Nature::signalement_fctu`).
    dit: &'static str,
    #[serde(skip)]
    motif_vide_dit: String,
}

/// LA FIN DU CONTRAT TELLE QUE LA ROUTE LA REND (`contrat.rupture`) : aucune (`null` : elle n'a pas de sens ici), la
/// rupture lue, ou une rupture qui ne se lit pas (`illisible`, sa phrase). Celle-la n'est jamais rendue comme « pas de
/// rupture » : la carte dit aussi ce qui ne se lit pas (`CarteRendue::faute`), et la page n'ouvre aucune fin qu'elle ne
/// sait pas dire ; l'apercu des autres reste.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum FinDuContrat {
    Lue(Option<Rupture>),
    Illisible { illisible: String },
}

impl FinDuContrat {
    fn de(r: R<Option<Rupture>>) -> FinDuContrat {
        match r {
            Ok(r) => FinDuContrat::Lue(r),
            Err(e) => FinDuContrat::Illisible { illisible: e.phrase },
        }
    }
}

/// LA RUPTURE de cet engagement : `None` quand elle n'a pas de sens ici -- une nature sans motif de rupture
/// (S21.G00.62.002, CCH-11 : `Nature::motifs_rupture`), ou un contrat aux cachets qui n'en dit pas et dont ce mois n'est
/// pas le dernier joue (`dernier_joue` : `se_rompt_ce_mois`). `brut` : sa carte du mois. Les motifs et ce que chacun
/// demande viennent de `natures`.
fn rupture_de(e: &engagement::Engagement, brut: &SaisieCarte, nat: &droit::natures::Nature, dernier_joue: bool) -> R<Option<Rupture>> {
    if nat.motifs_rupture().is_empty() {
        return Ok(None);
    }
    let connu = droit::natures::ConnuDeLaDsn::du_contrat(e.contrat().debut(), e.mois);
    // Un contrat paye au mois (CDI, CDD) dit sa fin dans sa case : elle se tape, le mois ou elle a lieu.
    if nat.duree_indeterminee || nat.mensuelle() {
        return Ok(Some(rupture_pour(nat, connu, e.contrat().fin(), e.motif_rupture)));
    }
    // Un contrat aux cachets se rompt le mois de son dernier jour joue, que son planning continue apres ou non : sa fin se
    // dit dans sa rupture (`Champ::Fin`, a la place « Imprévu… »), son motif est un fait de ce mois, et le bloc 62 s'ecrit
    // le mois de cette fin (fiche n° 3344, `fin_de_contrat` de `contrats-base.json`) : les deux sont du meme mois. Un
    // motif deja dit se montre toujours.
    if !dernier_joue && e.motif_rupture.is_none() {
        return Ok(None);
    }
    // Sa fin est celle que sa case montre et que le moteur prend (`Carte::fin_que_la_rupture_prend`, comme `prerempli`).
    Ok(Some(rupture_pour(nat, connu, brut.fin_que_la_rupture_prend(), e.motif_rupture)))
}

/// LA RUPTURE D'UN CONTRAT AUX CACHETS SE PROPOSE LE MOIS DE SON DERNIER JOUR JOUE : la carte `c` de `mois` a au moins un
/// jour joue (`Carte::fin_de_la_rupture`), et l'engagement de son adresse (`id`) n'en ecrit aucun apres ce mois
/// (`engagement::stock::Objet::joue_apres`). Un mois qui n'a que du planning ne la propose pas : son motif n'y ecrirait
/// pas de fin (`engagement::carte::Changements::appliquer` le refuse).
fn se_rompt_ce_mois(ctx: &Contexte, mois: Mois, c: &SaisieCarte, id: &AdresseDeLaCarte) -> R<bool> {
    Ok(c.fin_de_la_rupture().is_some() && engagement::stock::a_l_adresse(ctx, mois, id)?.joue_apres(mois).is_none())
}

/// LA RUPTURE D'UNE CARTE QUI NE SE CALCULE PAS ENCORE (`a_completer`), lue sur sa saisie `e` du mois `mois` : le bloc de
/// fin se dessine avant que la paie se calcule, pour que ce qui lui manque (une date de notification, un preavis) se tape
/// ou il se demande. La meme que `rupture_de`, depuis ce que la carte dit : sa nature, son debut lu et la fin que sa
/// rupture prend (`Carte::debut_lu`, `Carte::fin_que_la_rupture_prend`). `None` sans nature ni debut (rien ne dit encore le contrat), pour une nature
/// sans motif de rupture, ou pour un contrat aux cachets qui n'en dit pas et dont ce mois n'est pas le dernier joue
/// (`se_rompt_ce_mois`, l'engagement de l'adresse `id`).
fn rupture_en_saisie(ctx: &Contexte, e: &SaisieCarte, id: &AdresseDeLaCarte, mois: Mois) -> R<Option<Rupture>> {
    let (Some(_), Some(debut)) = (e.nature, e.debut_lu()) else { return Ok(None) };
    let nat = e.nature_lue()?;
    if nat.motifs_rupture().is_empty() {
        return Ok(None);
    }
    if !nat.duree_indeterminee && !nat.mensuelle() && e.motif_rupture.is_none() && !se_rompt_ce_mois(ctx, mois, e, id)? {
        return Ok(None);
    }
    let connu = droit::natures::ConnuDeLaDsn::du_contrat(debut, mois);
    let fin = if nat.duree_indeterminee || nat.mensuelle() { e.fin } else { e.fin_que_la_rupture_prend() };
    Ok(Some(rupture_pour(&nat, connu, fin, e.motif_rupture)))
}

const FIN_SIGNALEE_DIT: &str = "Ce que le signalement de fin de contrat (nature 07) déclarera.";
const FIN_DEROGATOIRE_DIT: &str = "Elle part dans la DSN du mois, par le circuit dérogatoire : rien à signaler.";
/// Le survol du numéro de contrat, sur la ligne du contrat (`VuePaie::contrat_survol`).
const NUMERO_CONTRAT_DIT: &str = "Attribué à la production, il ne change plus.";
/// Un contrat sans paie ce mois-ci, dit au bout de la ligne du contrat.
const SANS_CACHET_DIT: &str = "Pas de bulletin, la DSN porte le contrat.";

/// La rupture d'un contrat de nature `nat`, que la DSN connait comme `connu`, qui finit le `fin` au motif `motif` : si
/// cette fin se signale (`Nature::signalement_fctu`), et le choix vide des motifs.
fn rupture_pour(nat: &droit::natures::Nature, connu: droit::natures::ConnuDeLaDsn, fin: Option<Jour>, motif: Option<droit::natures::MotifDeRupture>) -> Rupture {
    let porte = if nat.duree_indeterminee { "La fin du contrat (licenciement, démission…)" } else { "Une rupture avant terme" };
    let motif_vide_dit = match nat.motif_rupture_par_defaut() {
        Some(d) if !nat.signalement_fctu(None, connu) => format!("— {}, à son terme —", d),
        _ => "— à choisir —".to_string(),
    };
    let dit = if nat.signalement_fctu(motif, connu) { FIN_SIGNALEE_DIT } else { FIN_DEROGATOIRE_DIT };
    Rupture { porte, fin, dit, motif_vide_dit }
}


/// CE QUE LE CONTRAT ECRIT DE CET ENGAGEMENT APPELLE SUR SA CARTE, les faits qui en ouvrent les cases
/// (`engagement::carte::FaitQuiOuvre::{ContratEcrit, ModelesAuChoix, NumeroADire}`) :
/// - `ecrit` : le contrat se fait signer ici (`engagement::contrat_a_signer`) ; sa carte dit sa periode d'essai et ses
///   clauses particulieres (`engagement::ContratEcrit`) ;
/// - `modeles` : la compagnie a des modeles speciaux de sa nature (`modeles_contrat::au_choix`) ;
/// - `numero` : un contrat commence avant le logiciel (`engagement::stock::Stock::commence_avant_le_logiciel`), signe ailleurs,
///   dont aucune DSN importee ne dit le numero (`engagement::importe::numero_declare_du_contrat`) : un numero ne se
///   recalcule pas, il se lit (regle 4) ; celui que l'ancien logiciel a declare (S21.G00.40.009) se dit dans sa case
///   (`engagement::numeros::a_la_validation` le garde). Vide, le logiciel en donne un.
#[derive(Debug, Clone, Copy, Default)]
struct ContratAppelle {
    ecrit: bool,
    modeles: bool,
    numero: bool,
}

/// Ce qu'appelle le contrat d'un contrat commence avant le logiciel : la case de son numero, s'il n'est pas deja lu.
fn numero_a_dire(ctx: &Contexte, salarie: &IdSalarie, debut: Jour) -> R<ContratAppelle> {
    Ok(ContratAppelle { numero: !engagement::importe::numero_declare_du_contrat(&ctx.lu, salarie, debut)?, ..ContratAppelle::default() })
}

/// `ContratAppelle` d'un engagement calcule `e`, de nature `nat`.
fn contrat_appelle(ctx: &Contexte, e: &engagement::Engagement, nat: &droit::natures::Nature) -> R<ContratAppelle> {
    if engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.commence_avant_le_logiciel(e.contrat().debut(), e.mois) {
        return numero_a_dire(ctx, &e.salarie, e.contrat().debut());
    }
    if !engagement::contrat_a_signer(&ctx.lu, e)? {
        return Ok(ContratAppelle::default());
    }
    Ok(ContratAppelle { ecrit: true, modeles: !crate::modeles_contrat::au_choix(ctx, nat.cle)?.is_empty(), numero: false })
}

/// `ContratAppelle` d'un engagement qui ne se calcule pas encore (`a_completer`), lu sur sa saisie `e` de `mois` : la
/// periode d'essai et les clauses se disent avant que le reste soit complet. Une carte qui ne nomme pas encore son
/// salarie ou sa nature n'appelle encore rien ; un contrat repris d'un ancien logiciel (sa date de debut dite) ne se
/// refait pas.
fn contrat_appelle_en_saisie(ctx: &Contexte, e: &SaisieCarte, mois: Mois) -> R<ContratAppelle> {
    let Some(cle) = e.salarie.as_ref() else { return Ok(ContratAppelle::default()) };
    let debut = e.debut_lu();
    if let Some(d) = debut {
        if engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.commence_avant_le_logiciel(d, mois) {
            return numero_a_dire(ctx, cle, d);
        }
    }
    let Some(n) = e.nature else { return Ok(ContratAppelle::default()) };
    if n.proprietes()?.modele_contrat().is_none() || e.commence_par_une_alternance() {
        return Ok(ContratAppelle::default());
    }
    if let Some(d) = debut {
        if engagement::importe::vient_d_un_ancien_logiciel(&ctx.lu, cle, d, e.numero.as_ref())? {
            return Ok(ContratAppelle::default());
        }
    }
    Ok(ContratAppelle { ecrit: true, modeles: !crate::modeles_contrat::au_choix(ctx, n)?.is_empty(), numero: false })
}

/// LES GESTES DE LA CARTE `c` SUR SES LIGNES (`GesteSurLesLignes`) : la croix de chacune, et « + une ligne », qui en
/// ajoute une de la rubrique qu'une ligne neuve de la carte prend (`engagement::carte::GesteDeLigne::Ajouter`),
/// seulement quand elle nomme son salarie (Leandre, 04/12/2026 : « je veux pas de plus une ligne sinon les gens vont
/// peut-être cliquer dans le désordre » ; sa premiere ligne nait quand elle le nomme, `enregistrer_saisie`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct GestesDesLignes {
    /// « + une ligne » ; `None` : il n'est pas offert.
    ajouter: Option<GesteSurLesLignes>,
    /// La croix de chaque ligne, dans leur ordre (`engagement::ligne::RangDeLigne`).
    retirer: Vec<GesteSurLesLignes>,
}

fn gestes_des_lignes(c: &SaisieCarte) -> GestesDesLignes {
    GestesDesLignes {
        ajouter: c.salarie.is_some().then(|| GesteSurLesLignes::de("+ une ligne", engagement::carte::GesteDeLigne::Ajouter { rubrique: None })),
        retirer: engagement::ligne::RangDeLigne::de_chacun(c.lignes.iter().flatten()).map(|(r, _)| GesteSurLesLignes::retirer_la_ligne(r)).collect(),
    }
}

/// LES CASES D'UNE CARTE QUI N'A PAS ENCORE DE PAIE RENDUE (une carte du mois avant l'apercu, une copie, une carte qui
/// vient de s'ecrire) : celles qu'elle ouvre sans rien lire du moteur, chacune sa place
/// (`engagement::carte::CarteValide::cases_de_la_saisie`), et les gestes sur ses lignes (`gestes_des_lignes`), les
/// memes cles que la carte rendue (`CarteRendue`), et ce qu'offre sa case du metier (`case_du_metier`).
///
/// Ce qu'une carte montre tant que l'aperçu n'a pas rendu sa paie : ses cases ouvertes sans rien lire du moteur,
/// `CarteValide::cases_de_la_saisie`, et le geste « + une ligne » quand elle nomme son salarié), que rendent les routes
/// `saisie`, `copier-engagement` et `enregistrer-saisie` (`ouvertes`.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct CasesDeLaSaisie {
    cases: Vec<engagement::carte::CaseOuverte>,
    /// Comme la carte rendue : son repli « Avancé » s'ouvre de lui-même (`avance_ouverte`).
    avance_ouverte: bool,
    gestes_des_lignes: GestesDesLignes,
    choix: BTreeMap<&'static str, ChoixDeLaCase>,
}

/// LE REPLI « AVANCÉ » D'UNE CARTE S'OUVRE DE LUI-MÊME quand la carte `c` dit une de ses cases : rien de saisi ne se cache.
fn avance_ouverte(cases: &[engagement::carte::CaseOuverte], c: &SaisieCarte) -> bool {
    cases.iter().any(|x| x.place == engagement::carte::PlaceDeLaCase::Avance && c.dit(x.cle))
}

impl CasesDeLaSaisie {
    /// Celles de la carte `c` ; aucune tant qu'elle n'a pas de nature.
    fn de(ctx: &Contexte, c: &SaisieCarte) -> R<CasesDeLaSaisie> {
        let cases = match c.nature {
            Some(n) => engagement::carte::CarteValide::cases_de_la_saisie(n, c)?,
            None => Vec::new(),
        };
        // Une fiche qui ne se lit pas ne ferme pas l'ecran du mois : la case offre la liste de l'ecran du mois, et la
        // carte rendue dit ce qui ne se lit pas (`CarteRendue::faute`).
        let choix = match case_du_metier(ctx, c, None) {
            Ok(m) => BTreeMap::from([(engagement::saisie::Champ::Metier.nom(), m)]),
            Err(_) => BTreeMap::new(),
        };
        Ok(CasesDeLaSaisie { avance_ouverte: avance_ouverte(&cases, c), cases, gestes_des_lignes: gestes_des_lignes(c), choix })
    }

    /// Celles de la carte `c` d'un versement de rappels (`CASES_DU_VERSEMENT`, comme sa carte rendue).
    fn du_versement(c: &SaisieCarte) -> CasesDeLaSaisie {
        let cases = cases_du_versement();
        CasesDeLaSaisie { avance_ouverte: avance_ouverte(&cases, c), cases, gestes_des_lignes: gestes_des_lignes(c), choix: BTreeMap::new() }
    }
}

/// LA CARTE D'UN ENGAGEMENT TELLE QUE LA ROUTE LA REND : les cases ouvertes pour lui, chacune sa place
/// (`engagement::carte::CarteValide::cases_ouvertes`), ce qu'offrent celles de ses cases a choix qui dependent de lui
/// (le motif de la fin, le choix vide dit en tete ; les modeles de contrat), sous la cle de leur case, ce qui
/// pre-remplit une case qu'il ne dit pas (`Prerempli`). Un fait qui ne se lit pas pour lui ne ferme ni sa carte ni
/// l'apercu des autres (« le logiciel est doux ») : sa carte montre ses cases de toujours et dit ce qui ne se lit pas
/// (`faute`).
///
/// Carte d'un engagement telle que la route la rend : ses cases ouvertes et leur place, le geste « + une ligne » quand
/// elle nomme son salarié, ses choix, son pré-remplissage, ses lignes, sa faute.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct CarteRendue {
    cases: Vec<engagement::carte::CaseOuverte>,
    /// Ses gestes sur ses lignes (`gestes_des_lignes`).
    gestes_des_lignes: GestesDesLignes,
    /// Le libellé du geste qui ouvre son repli « Avancé » (`engagement::carte::titre_de_l_avance`) ; `None` : rien n'y est.
    avance: Option<String>,
    /// Son repli « Avancé » s'ouvre de lui-même : une de ses cases est dite (`avance_ouverte`) ; rien de saisi ne se cache.
    avance_ouverte: bool,
    choix: BTreeMap<&'static str, ChoixDeLaCase>,
    prerempli: Prerempli,
    /// Le bloc de la fin (les cases `imprevu`) s'ouvre de lui-meme : une de ses cases est dite
    /// (`engagement::carte::CarteValide::fin_ouverte`) ; sinon il s'ouvre par la porte « Imprévu… ».
    fin_ouverte: bool,
    /// Ses lignes de paie telles que la route les rend sous leurs cases (`lignes_rendues`), dans l'ordre de la carte.
    lignes: Vec<LigneRendue>,
    /// Les cases d'une autre fiche qu'elle montre (`cases_des_fiches`) ; aucune ne s'ecrit vide.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    d_une_fiche: Vec<CaseDUneFicheSurLaCarte>,
    #[serde(skip_serializing_if = "Option::is_none")]
    faute: Option<String>,
}

/// UNE CASE D'UNE AUTRE FICHE MONTREE SUR UNE CARTE : une carte n'ecrit que l'engagement de son salarie, et une case
/// qui appartient a une autre fiche (celle du spectacle) s'y montre et s'y saisit, mais s'enregistre dans sa fiche
/// (`redire::CaseDUneFiche` : la case, sa valeur celle de la fiche, et ce qui l'enregistre), au meme geste que les
/// cases de la carte ; sa place sur la carte. Deux ecritures, deux fichiers : celle de la fiche ne depend
/// pas de celle de l'engagement, et un refus de l'une n'ecrit rien d'elle et laisse l'autre telle qu'elle est.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct CaseDUneFicheSurLaCarte {
    #[serde(flatten)]
    la: crate::redire::CaseDUneFiche,
    place: engagement::carte::PlaceDeLaCase,
}

/// LES CASES D'UNE AUTRE FICHE QUE MONTRE LA CARTE `e` (`CaseDUneFicheSurLaCarte`) : la premiere representation prevue de son
/// spectacle, sous « Avancé », quand elle se dit pour elle (`engagement::premiere::se_dit_pour` : la carte n'a que des
/// repetitions, et le spectacle n'a ete joue avant elle dans aucun engagement de la compagnie), remplie de ce que dit la
/// fiche du spectacle. Aucune pour une carte qui ne nomme pas son spectacle ou n'a encore aucun jour. Un refus nomme la
/// case par son libelle (`champs-base.json`).
fn cases_des_fiches(ctx: &Contexte, e: &SaisieCarte) -> R<Vec<CaseDUneFicheSurLaCarte>> {
    use droit::fiche::FicheSaisie;
    let (Some(s), Some(debut)) = (e.spectacle.as_ref(), e.debut_lu()) else { return Ok(Vec::new()) };
    let Some(f) = ctx.spectacles.get(s) else { return Ok(Vec::new()) };
    let k: droit::fiche::CaseDeFiche = droit::fiche::CaseSpectacle::PremiereRepresentation.into();
    let libelle = declarations::champs::champ(droit::fiche::NomDeFiche::Spectacle, k)?
        .ok_or_else(|| socle::refus!(socle::du_logiciel!("La case {} du spectacle n'est pas décrite dans champs-base.json."), k))?
        .libelle;
    // Ce qui ne se lit pas de la case elle-meme (sa valeur, telle que sa fiche la dessine) la nomme ; une erreur de la
    // livraison ou des engagements (`se_dit_pour`) remonte telle quelle : elle ne vient pas de la case.
    let ne_se_lit_pas = |mut m: socle::echec::Echec| {
        m.phrase = format!("« {} » du spectacle ne se lit pas : {}", libelle, m.phrase);
        m
    };
    if !engagement::premiere::se_dit_pour(&ctx.racine, &ctx.lu.catalogues, &ctx.lu.regles()?, s, e.lignes(), debut)? {
        return Ok(Vec::new());
    }
    let listes = std::cell::OnceCell::new();
    let chemin = declarations::champs::CheminDeFiche::de(k);
    let case = crate::fiches::case_a_remplir(ctx, &listes, declarations::champs::FicheAJuger::Spectacle(f), &chemin, FicheSaisie::valeur_ecrite(f, k), &|k, ch| {
        FicheSaisie::ecrite_au_chemin(f, k, ch)
    })
    .map_err(ne_se_lit_pas)?;
    let fiche = droit::fiche::FicheNommee::Spectacle(s.clone());
    Ok(case.into_iter().map(|case| CaseDUneFicheSurLaCarte { la: crate::redire::CaseDUneFiche::de(&fiche, case), place: engagement::carte::PlaceDeLaCase::Avance }).collect())
}

/// UNE LIGNE DE PAIE DE LA CARTE, TELLE QUE LA ROUTE LA REND sous ses cases (`ligne` : sa place sur la carte) : la
/// quantite qu'elle paie (`quantite` : la sienne, la somme de ses jours quand ils disent la leur, `LignePaie::jours_tenus`),
/// ce qu'elle paie, sous la colonne « Montant » quand ses cases le disent, et le « Détail » de ses jours du mois, un par
/// un (`ParJour`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct LigneRendue {
    ligne: engagement::ligne::RangDeLigne,
    #[serde(skip_serializing_if = "Option::is_none")]
    quantite: Option<engagement::ligne::QuantiteDeLigne>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    montant: Option<Montant>,
    /// Son montant se vise (`ajuster` avec cette `ligne`), et la cible choisie d'avance (`engagement::viser::D_UNE_LIGNE`) :
    /// une ligne de salaire qui a une quantite et un taux (`engagement::viser::lignes_qui_se_visent`, la regle que la visee
    /// lit). Une ligne de frais, une prime, un acompte ne se visent pas (`None`) : leur montant est ce qu'on tape.
    se_vise: Option<Cible>,
    #[serde(skip_serializing_if = "Option::is_none")]
    par_jour: Option<ParJour>,
    /// Ce qu'une majoration d'heures (`engagement::ligne::MajorationDHeures`) montre de son taux horaire ; `None` : ce
    /// n'est pas une majoration.
    #[serde(skip_serializing_if = "Option::is_none")]
    majoration: Option<MajorationRendue>,
    /// Ce qui manque a la ligne pour se calculer, dit sur elle seule (une majoration sans ligne d'heures).
    #[serde(skip_serializing_if = "Option::is_none")]
    manque: Option<String>,
    /// CE QUE LA LIGNE DIT SOUS ELLE, un avis, pas un refus : un abonnement de transport pris en charge a moins de la
    /// moitie (`engagement::avis_de_l_abonnement`).
    #[serde(skip_serializing_if = "Option::is_none")]
    avis: Option<&'static str>,
    /// CE QUE SON MONTANT DIT AU SURVOL : la part d'un frais qui entre dans le brut, au-dessus de sa limite et de ses
    /// factures (`engagement::ligne::Marques::dans_le_brut`).
    #[serde(skip_serializing_if = "Option::is_none")]
    survol_du_montant: Option<String>,
    /// OU VONT SES JOURS DES MOIS SUIVANTS (`jours_d_apres`) : ce qu'on tape sur une carte est la quantite de son mois, et
    /// la carte de chaque mois suivant prend ses jours. `None` : la ligne n'en a pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    ailleurs: Option<String>,
    /// CE QUE LE MOTEUR POSE SOUS ELLE (`LignePosee`), dans l'ordre : la majoration des heures de ses journees de grande
    /// amplitude, celle des heures supplementaires de la semaine et la majoration d'amplitude qui s'en deduit.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    posees: Vec<LignePosee>,
    /// LES CASES DE LA LIGNE QUI MANQUENT : ses cles obligatoires (`crate::ouverture::cle_obligatoire`) qui sont vides, ni
    /// dites ni prises par le moteur (le tarif de la convention d'un taux vide) ; l'etoile de chacune se pose a cote
    /// d'elle (sur la ligne, ou au pied de son « Détail »). Les cases de ses jours le disent chacune
    /// (`CaseDuDetail::avec_son_manque`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    a_remplir: Vec<engagement::ligne::Cle>,
    /// LES CHOIX DE SES CASES QUI NE VALENT QUE POUR ELLE, sous la cle de chaque case : les mois qu'un rappel de salaire
    /// peut corriger (`engagement::paies::mois_rappelables`), sous « mois_rappele ».
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    choix: BTreeMap<&'static str, Vec<crate::ouverture::Choix>>,
}

/// OU VONT LES JOURS DES MOIS SUIVANTS DE LA LIGNE `l`, de la rubrique `r` (`LigneRendue::ailleurs`), en une phrase
/// courte (Leandre, 18/12/2026 : « le nombre d'heures qu'on tape soit lié au mois en cours », « on doit aller dans le
/// mois suivant pour taper les heures du mois suivant ») : la quantite d'une ligne est celle du mois de sa carte ; la
/// carte de chaque mois suivant prend ses jours (`engagement::lignes_du_planning`), une par jour quand l'unite se compte
/// ainsi (`QuantiteDeLigne::par_dates`), sinon a taper sur elle. En cachets : « 5 jours en février : sur la carte de
/// février. » ; en heures : « 1 jour en février : ses heures se tapent sur la carte de février. » ; sur plusieurs mois : « 5 jours en février,
/// 3 en mars : sur la carte de leur mois. ». `None` : elle n'a pas de jour apres.
fn jours_d_apres(l: &LignePaie, r: &droit::catalogue::Rubrique) -> Option<String> {
    let mut par_mois: BTreeMap<Mois, usize> = BTreeMap::new();
    for d in l.planning() {
        *par_mois.entry(d.jour().mois_civil()).or_default() += 1;
    }
    let jours: usize = par_mois.values().sum();
    // Un seul mois se redit (« la carte de février ») ; plusieurs, chacun la sienne.
    let ou = match par_mois.keys().collect::<Vec<_>>().as_slice() {
        [m] => format!("la carte {}", socle::texte::de(&m.nom(Graphie::Accentuee))),
        _ => "la carte de leur mois".to_string(),
    };
    let quand: Vec<String> = par_mois
        .into_iter()
        .enumerate()
        .map(|(i, (m, n))| match (i, n) {
            (0, 1) => format!("1 jour en {}", m.nom(Graphie::Accentuee)),
            (0, n) => format!("{} jours en {}", n, m.nom(Graphie::Accentuee)),
            (_, n) => format!("{} en {}", n, m.nom(Graphie::Accentuee)),
        })
        .collect();
    if quand.is_empty() {
        return None;
    }
    let une_par_jour = engagement::ligne::QuantiteDeLigne::par_dates(r, 1).is_some();
    let heures = r.unite == droit::catalogue::Unite::Heure;
    let un_jour = jours == 1;
    let ce_qui_se_tape = match (une_par_jour, heures, un_jour) {
        (true, _, _) => String::new(),
        (false, true, true) => "ses heures se tapent ".to_string(),
        (false, true, false) => "leurs heures se tapent ".to_string(),
        (false, false, true) => "sa quantité se tape ".to_string(),
        (false, false, false) => "leur quantité se tape ".to_string(),
    };
    Some(format!("{} : {}sur {}.", quand.join(", "), ce_qui_se_tape, ou))
}

/// LES CHOIX DE LA CASE « Mois rappelé » D'UN RAPPEL DE SALAIRE DE LA CARTE `rang` DE L'ECRAN DE `mois`
/// (`engagement::ligne::RappelDeSalaire`) : les mois d'avant `mois` ou un contrat de son salarie a une paie, le sien et
/// ses contrats finis (`engagement::paies::mois_rappelables_du_salarie`), du plus ancien au plus recent. Le libelle est le
/// mois (« octobre 2026 ») ; seul un mois ou le salarie a deux contrats dit en plus les dates de chacun (« octobre 2026,
/// du 14 au 16 »). Le code est le mois, suivi du numero du contrat quand ce n'est pas celui de la carte
/// (`engagement::ligne::MoisRappele`). Aucun pour une carte sans salarie.
///
/// UN MOIS RAPPELE NE SE RAPPELLE QU'UNE FOIS PAR MOIS (Leandre, 03/12/2026 : « quand oct 26 existe en dec 26, on peut
/// plus faire un oct 26, il disparaît de la liste ») : rendue avec les mois que les rappels des autres cartes du salarie
/// et de ses versements de rappels visent dans `mois` (`engagement::paies::rappels_vises_ailleurs`), que la ligne ne
/// propose plus (`MoisARappeler::de_la_ligne`). La carte d'un versement de rappels (`du_versement`, son contrat fini) n'a
/// pas d'engagement du mois : chacun de ses rappels nomme ce contrat.
fn mois_a_rappeler(
    ctx: &Contexte, mois: Mois, rang: RangDansLeMois, carte: &SaisieCarte, du_versement: Option<&engagement::numeros::NumeroContrat>,
) -> R<MoisARappeler> {
    let Some(salarie) = carte.salarie.as_ref() else { return Ok(MoisARappeler { choix: Vec::new(), ailleurs: Vec::new(), numero: None }) };
    let (o, hors, numero) = match du_versement {
        Some(n) => (None, engagement::paies::PorteurDeRappels::Versement(n), None),
        None => {
            let o = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objet_du_mois(mois, rang)?;
            let place = o.as_ref().map(|o| o.place);
            let numero = match &o {
                Some(o) => o.carte().numero.clone(),
                None => carte.numero.clone(),
            };
            (o, engagement::paies::PorteurDeRappels::Engagement(place), numero)
        }
    };
    let mois_rappeles = engagement::paies::mois_rappelables_du_salarie(&ctx.lu, salarie, o.as_ref(), mois)?;
    let choix = mois_rappeles
        .iter()
        .map(|(m, periode)| {
            let deux = mois_rappeles.iter().filter(|(x, _)| x.mois == m.mois).count() > 1;
            let libelle = match periode.filter(|_| deux) {
                Some(p) => format!("{}, du {} au {}", m.mois.libelle(Graphie::Accentuee), p.debut().quantieme_ecrit(), p.fin().quantieme_ecrit()),
                None => m.mois.libelle(Graphie::Accentuee),
            };
            (m.clone(), crate::ouverture::Choix::de(m, libelle))
        })
        .collect();
    let ailleurs = engagement::paies::rappels_vises_ailleurs(&ctx.lu, salarie, mois, hors)?.into_iter().map(|(m, n, _)| (m, n)).collect();
    Ok(MoisARappeler { choix, ailleurs, numero })
}

/// LES MOIS QU'UN RAPPEL DE SALAIRE D'UNE CARTE PEUT CORRIGER (`mois_a_rappeler`) : chacun et son choix, ceux que les
/// rappels d'ailleurs dans le mois visent, et le contrat de la carte, que vise un rappel qui n'en nomme pas.
struct MoisARappeler {
    choix: Vec<(engagement::ligne::MoisRappele, crate::ouverture::Choix)>,
    ailleurs: Vec<(Mois, engagement::numeros::NumeroContrat)>,
    numero: Option<engagement::numeros::NumeroContrat>,
}

impl MoisARappeler {
    /// Les choix de la ligne de rang `i` parmi `lignes`, celles de sa carte : sans ceux qu'un autre rappel du mois vise,
    /// sur une autre ligne de la carte ou ailleurs ; celui que la ligne porte reste.
    fn de_la_ligne(&self, lignes: &[LignePaie], i: usize) -> Vec<crate::ouverture::Choix> {
        let numero = self.numero.as_ref();
        let cle = |m: &engagement::ligne::MoisRappele| (m.mois, m.contrat_vise(numero).cloned());
        let sien = lignes.get(i).and_then(|l| l.rappel()?.mois_rappele.as_ref()).map(cle);
        let pris: Vec<(Mois, Option<engagement::numeros::NumeroContrat>)> = lignes
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .filter_map(|(_, l)| l.rappel()?.mois_rappele.as_ref().map(cle))
            .chain(self.ailleurs.iter().map(|(m, n)| (*m, Some(n.clone()))))
            .collect();
        self.choix
            .iter()
            .filter(|(m, _)| {
                let k = cle(m);
                sien.as_ref() == Some(&k) || !pris.contains(&k)
            })
            .map(|(_, c)| c.clone())
            .collect()
    }
}

/// LE TAUX HORAIRE D'UNE MAJORATION D'HEURES, TEL QUE LA ROUTE LE REND (`LigneRendue::majoration`), sous la colonne
/// `colonne` (le rang de colonne de `Cle::Majore`, celui que les cles des lignes disent) : le taux qu'elle majore, ecrit,
/// qui n'est pas une case (`taux`, « 15,00 € », apres son mot, `mot` : « de » ; `None` : il se choisit, ou il ne se lit
/// pas, `manque` le dit), et la case qui le choisit quand il se choisit (`case`, `engagement::ligne::taux_a_choisir`) ;
/// tous suivent la case du pourcentage (« [10] % de 10,00 € »). Le mot se lit comme les mots d'une ligne, le taux comme
/// une valeur.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct MajorationRendue {
    colonne: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mot: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    taux: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    case: Option<CaseDuTauxMajore>,
}

/// LA CASE DU TAUX QU'UNE MAJORATION D'HEURES MAJORE (`MajorationRendue::case`) : sa cle, son libelle, sa forme (une
/// liste fermee), sa valeur (le taux qu'elle ecrit, en nombre : le code de son choix), et ses choix, chaque taux des
/// lignes d'heures de la carte (« 15,00 € », `engagement::ligne::taux_des_heures`).
///
/// La case du taux qu'une majoration d'heures majore, que la route rend quand les lignes d'heures de la carte ont
/// plusieurs taux, ou que le taux écrit n'est plus le leur : `engagement::ligne::taux_a_choisir`), et seulement alors
/// (ses choix : ces taux.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct CaseDuTauxMajore {
    cle: &'static str,
    libelle: &'static str,
    forme: Forme,
    valeur: Option<String>,
    choix: Vec<crate::ouverture::Choix>,
}

/// LE DETAIL DES JOURS DU MOIS D'UNE LIGNE (maquette de la ligne validee par Leandre le 02/12/2026 : « Détail », sans
/// « facultatif ») : son titre (`titre`), son etoile tant qu'une case obligatoire y est vide (`obligatoire` : une case
/// d'un jour, ou une cle de son pied), replie sous lui (il s'ouvre a la main, jamais de lui-meme : Leandre, 10/12/2026) ;
/// ouvert, les titres de ses colonnes une fois en tete (`tetes`, `TeteDuDetail`), puis une rangee par jour
/// (`JourRendu`), chacune une case par colonne, dans le meme ordre. Les colonnes sont celles que la ligne demande, autant
/// qu'elle en a (Leandre, 02/12/2026 : « le détail est mobile ») : la quantite d'un jour (« Heures »), ses heures par
/// unite (« Heures », apres des services), son detail (« Détails »), son lieu (« Lieu »), puis la zone des cases du jour
/// (« Amplitude de plus de 10 heures », « Au restaurant »). Sous les jours, son pied (`pied`, `CleAuPied`) : les cles de
/// la ligne qui valent pour toute la ligne, dans leur ordre. Ouvrir ou fermer le titre ne decide rien.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ParJour {
    titre: &'static str,
    obligatoire: bool,
    tetes: Vec<TeteDuDetail>,
    jours: Vec<JourRendu>,
    pied: Vec<CleAuPied>,
}

/// UNE CLE DE LA LIGNE AU PIED DE SON « DÉTAIL » (`ParJour::pied`), la case que la route rend telle qu'elle se dessine :
/// sa cle, sa place (`place` : `TeteDuDetailVisible`, en tete du detail, avant les jours, son nom devant : les heures
/// d'une semaine, d'un mois ou d'une ligne qui n'a pas encore de jour du mois, « Heures par semaine » ;
/// `PiedDuDetailVisible`, son nom devant : le pays d'une journee a l'etranger ; `PiedDuDetail`, repliee sous son nom : le
/// territoire et le palier d'un frais de deplacement, rarement changes), son nom, sa forme et son survol (ses lecteurs,
/// `crate::ouverture::CeQueLitUneCase`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct CleAuPied {
    cle: engagement::ligne::Cle,
    place: engagement::carte::PlaceDeLaCase,
    libelle: String,
    forme: Forme,
    survol: String,
}

/// LES CLES DE LA LIGNE `l` (de la rubrique `r`, de forme `forme`) AU PIED DE SON « DÉTAIL », dans l'ordre de ses cles :
/// celles que leur place y range (`engagement::ligne::Cle::place` : le territoire, le palier et le pays d'un frais de
/// deplacement), et ses heures quand elles ne se disent pas jour par jour au mois `vit` ou sa carte vit
/// (`LignePaie::heures_au_detail` : une semaine, un mois, une ligne sans jour de ce mois), visibles. Le detail se rend,
/// meme sans jour, pour les porter.
fn pied_de_la_ligne(l: &LignePaie, r: &droit::catalogue::Rubrique, forme: engagement::ligne::FormeSaisie, vit: Mois) -> Vec<CleAuPied> {
    use engagement::carte::PlaceDeLaCase as P;
    use engagement::ligne::Cle;
    forme
        .cles()
        .iter()
        .filter_map(|c| {
            let place = match c.place() {
                p @ (P::PiedDuDetail | P::PiedDuDetailVisible) => p,
                _ if *c == Cle::Heures && l.heures_au_detail(r.unite, vit) == Some(false) => P::TeteDuDetailVisible,
                _ => return None,
            };
            // Les heures qui valent pour toute la ligne disent ce qu'elles comptent (« Heures par semaine »).
            let libelle = match c {
                Cle::Heures => format!("Heures par {}", r.unite),
                autre => crate::ouverture::libelle_de_la_cle(*autre).to_string(),
            };
            Some(CleAuPied {
                cle: *c,
                place,
                libelle,
                forme: Forme::de_la_cle(*c),
                survol: crate::ouverture::CeQueLitUneCase::de_la_cle(r, *c).survol(),
            })
        })
        .collect()
}

/// LES CASES DE LA LIGNE `l` QUI MANQUENT (`LigneRendue::a_remplir`) : ses cles obligatoires (`crate::ouverture::cle_obligatoire`)
/// vides, sur la ligne ou a son pied (`pied`) ; `au_tarif` : son taux vide prend le tarif de la convention, il ne manque
/// pas.
fn cases_qui_manquent(l: &LignePaie, r: &droit::catalogue::Rubrique, forme: engagement::ligne::FormeSaisie, pied: &[CleAuPied], au_tarif: bool) -> Vec<engagement::ligne::Cle> {
    use engagement::ligne::Cle;
    let Some(d) = l.donnee(&r.regle()) else { return Vec::new() };
    forme
        .cles()
        .iter()
        .copied()
        .filter(|c| *c != Cle::Rubrique && (c.place() != engagement::carte::PlaceDeLaCase::Rendue || pied.iter().any(|x| x.cle == *c)))
        .filter(|c| crate::ouverture::cle_obligatoire(r, forme, *c) && cle_vide(*c, l, &d, r, au_tarif))
        .collect()
}

/// LE TITRE DE LA COLONNE DES HEURES DU « DÉTAIL » d'une ligne de la rubrique `r` qui les dit jour par jour
/// (`LignePaie::heures_au_detail`).
fn tete_des_heures(r: &droit::catalogue::Rubrique) -> TeteDuDetail {
    use engagement::ligne::Cle;
    TeteDuDetail::de(crate::ouverture::libelle_de_la_cle(Cle::Heures), crate::ouverture::CeQueLitUneCase::de_la_cle(r, Cle::Heures), None)
}

/// LA CASE DES HEURES DU JOUR `d` d'une ligne de la rubrique `r` qui les dit jour par jour, sous la colonne
/// `tete_des_heures` : obligatoire quand la paie se refuse sans elles (`crate::ouverture::CeQueLitUneCase::de_la_cle`),
/// et disant si elle manque (`CaseDuDetail::avec_son_manque`).
fn case_des_heures(r: &droit::catalogue::Rubrique, d: &engagement::ligne::DateDeLigne) -> CaseDuDetail {
    use engagement::ligne::Cle;
    CaseDuDetail::Texte(CaseDuJour {
        cle: Cle::Heures.nom(),
        de_la_ligne: false,
        libelle: crate::ouverture::libelle_de_la_cle(Cle::Heures),
        forme: Forme::de_la_cle(Cle::Heures),
        valeur: d.heures().map(|h| socle::grandeurs::ecrit::nombre::texte(h)),
        prerempli: None,
        obligatoire: crate::ouverture::CeQueLitUneCase::de_la_cle(r, Cle::Heures).obligatoire(),
        manque: false,
    })
}

/// UNE LIGNE DONT LES CLES `cles` (de la rubrique `r`) DISENT LE LIEU A-T-ELLE UNE COLONNE DU LIEU DANS SON « DÉTAIL » ?
/// Une absence n'en a pas (maquette validee par Leandre le 02/12/2026) : on n'y travaille pas.
fn avec_le_lieu(cles: &[engagement::ligne::Cle], r: &droit::catalogue::Rubrique) -> bool {
    cles.contains(&engagement::ligne::Cle::Lieu) && r.nature != droit::catalogue::NatureDeRubrique::Absence
}

/// LA LIGNE `l` (de la rubrique `r`, de cles `cles`, de pied `pied`) A-T-ELLE UN « DÉTAIL » ? Oui quand elle a des cles a
/// son pied (elles n'ont pas d'autre place) ; sinon quand elle a des jours du mois, qu'elle se dit par ses jours et qu'ils
/// sont au contrat (`LignePaie::change_le_contrat`), et qu'une colonne les porte : leur quantite, leur lieu, ou leur
/// detail au contrat (une ligne de travail). Le meme pour une ligne qui se rend et une qui ne se rend pas
/// (`lignes_rendues`, `lignes_qui_demandent`). Les regles de la compagnie ne se lisent que pour une ligne qui a des jours.
fn a_un_detail(lu: &LuDeLaCompagnie, l: &LignePaie, r: &droit::catalogue::Rubrique, cles: &[engagement::ligne::Cle], pied: &[CleAuPied]) -> R<bool> {
    if !pied.is_empty() {
        return Ok(true);
    }
    let colonne = l.quantites_des_jours(r.unite).is_some() || avec_le_lieu(cles, r) || r.nature == droit::catalogue::NatureDeRubrique::Salaire;
    Ok(!l.dates().is_empty() && cles.contains(&engagement::ligne::Cle::Dates) && l.change_le_contrat(&lu.regles()?)? && colonne)
}

/// LE TITRE DE LA COLONNE DE LA QUANTITE DU « DÉTAIL » d'une ligne de la rubrique `r` qui se compte jour par jour.
fn tete_de_la_quantite(r: &droit::catalogue::Rubrique) -> TeteDuDetail {
    TeteDuDetail::de(titre_de_la_quantite(r), crate::ouverture::CeQueLitUneCase::QuantiteDuJour, None)
}

/// LA CASE DE LA QUANTITE `q` D'UN JOUR, sous la colonne `tete_de_la_quantite`.
fn case_de_la_quantite(q: Option<engagement::ligne::QuantiteDeLigne>) -> CaseDuDetail {
    use engagement::ligne::Cle;
    CaseDuDetail::Quantite(CaseDuJour {
        cle: Cle::Quantite.nom(),
        de_la_ligne: false,
        libelle: crate::ouverture::libelle_de_la_cle(Cle::Quantite),
        forme: Forme::de_la_cle(Cle::Quantite),
        valeur: q,
        prerempli: None,
        obligatoire: crate::ouverture::CeQueLitUneCase::QuantiteDuJour.obligatoire(),
        manque: false,
    })
}

/// LES LIGNES DE LA CARTE `e`, QUAND ELLES NE SE RENDENT PAS EN ENTIER (`lignes_rendues` refuse : la carte le dit dans sa
/// `faute`) : chacune qui a un « Détail » (`a_un_detail`, comme `lignes_rendues`) rend encore les cases de son pied et
/// celles qui y manquent (`pied_de_la_ligne`, `cases_qui_manquent`), et, quand elle dit ses heures jour par jour
/// (`LignePaie::heures_au_detail`), ses jours : la quantite de chacun, quand le « Détail » d'une ligne qui se rend la
/// montre (la croix d'un jour le retire, sa quantite avec lui), et ses heures (`case_des_heures`), que le refus demande
/// (« le 19/12, dans le Détail ») : la carte demande de les remplir. Aucune cle du pied n'est un taux : ce qu'il prend du
/// tarif ne s'y lit pas. Ses jours sont ceux du mois ou la carte vit, comme dans `lignes_rendues`. Une ligne qui ne se lit
/// pas ne se rend pas, et sa raison va aux fautes rendues, que la carte dit (`CarteRendue::faute`) : les autres se rendent
/// (une route de lecture repond avec ce qu'elle sait). `faute` : celle qui a fait refuser `lignes_rendues`
/// (`FauteDesLignes`), dite une fois : celle d'une ligne, avec son rang, a la place de ce que sa ligne dirait ici (une
/// ligne dit une faute a la fois : la suivante se dit quand celle-ci est corrigee). Le disque qui refuse remonte.
fn lignes_qui_demandent(lu: &LuDeLaCompagnie, e: &SaisieCarte, mois: Mois, faute: FauteDesLignes) -> R<(Vec<LigneRendue>, Vec<String>)> {
    let dite = |numero: usize, phrase: &str| format!("Ligne {} : {}", numero, phrase);
    let (vit, de_la_ligne, mut fautes) = match faute {
        FauteDesLignes::DuMois(m) => return Ok((Vec::new(), vec![m.phrase])),
        FauteDesLignes::DeLaCarte { vit, echec } => (vit, None, vec![echec.phrase]),
        FauteDesLignes::DUneLigne { vit, rang, echec } => (vit, Some((rang, echec)), Vec::new()),
    };
    let mut out = Vec::new();
    for (i, (rang, l)) in engagement::ligne::RangDeLigne::de_chacun(e.lignes.iter().flatten()).enumerate() {
        let rendue = ligne_qui_demande(lu, rang, &l.jours_ranges(vit), mois, vit);
        if let Err(m) = &rendue {
            if m.vient_du_disque() {
                return Err(m.clone());
            }
        }
        match (&de_la_ligne, rendue) {
            (Some((r, m)), rendue) if *r == rang => {
                fautes.push(dite(i + 1, &m.phrase));
                out.extend(rendue.ok().flatten());
            }
            (_, Ok(rendue)) => out.extend(rendue),
            (_, Err(m)) => fautes.push(dite(i + 1, &m.phrase)),
        }
    }
    Ok((out, fautes))
}

/// LA LIGNE `l`, DE RANG `rang`, D'UNE CARTE DE L'ECRAN DE `mois` QUI VIT AU MOIS `vit`, SES JOURS RANGES A CE MOIS-LA,
/// TELLE QUE `lignes_qui_demandent` LA REND ; `None` : elle n'a pas de « Détail » qui demande quelque chose.
fn ligne_qui_demande(lu: &LuDeLaCompagnie, rang: engagement::ligne::RangDeLigne, l: &LignePaie, mois: Mois, vit: Mois) -> R<Option<LigneRendue>> {
    let r = lu.catalogues()?.rubrique(l.rubrique(), &l.jour_de_sa_rubrique(mois))?;
    let Some(forme) = engagement::ligne::FormeSaisie::de(&r)? else { return Ok(None) };
    let pied = pied_de_la_ligne(l, &r, forme, vit);
    let avec_les_heures = l.heures_au_detail(r.unite, vit) == Some(true);
    if (pied.is_empty() && !avec_les_heures) || !a_un_detail(lu, l, &r, forme.cles(), &pied)? {
        return Ok(None);
    }
    let a_remplir: Vec<engagement::ligne::Cle> = cases_qui_manquent(l, &r, forme, &pied, false).into_iter().filter(|c| pied.iter().any(|x| x.cle == *c)).collect();
    let (tetes, jours): (Vec<TeteDuDetail>, Vec<JourRendu>) = if avec_les_heures {
        let quantites = l.quantites_des_jours(r.unite);
        let du_jour: Vec<Option<engagement::ligne::QuantiteDeLigne>> = match &quantites {
            Some(q) => q.clone(),
            None => vec![None; l.dates().len()],
        };
        let jours = l
            .dates()
            .iter()
            .zip(du_jour)
            .map(|(d, q)| {
                let mut cases = Vec::new();
                if quantites.is_some() {
                    cases.push(case_de_la_quantite(q));
                }
                cases.push(case_des_heures(&r, d));
                JourRendu { jour: d.jour(), dates: d.jour().en_bref(), cases: cases.into_iter().map(CaseDuDetail::avec_son_manque).collect(), retirer: GesteSurLesLignes::retirer_le_jour(rang, d.jour()) }
            })
            .collect();
        let mut tetes = Vec::new();
        if quantites.is_some() {
            tetes.push(tete_de_la_quantite(&r));
        }
        tetes.push(tete_des_heures(&r));
        (tetes, jours)
    } else {
        (Vec::new(), Vec::new())
    };
    let case_qui_manque = jours.iter().flat_map(|j| &j.cases).any(CaseDuDetail::manque);
    let par_jour = ParJour { titre: "Détail", obligatoire: !a_remplir.is_empty() || case_qui_manque, tetes, jours, pied };
    Ok(Some(LigneRendue {
        ligne: rang,
        quantite: l.quantite(r.unite),
        montant: None,
        se_vise: None,
        par_jour: Some(par_jour),
        majoration: None,
        manque: None,
        avis: None,
        survol_du_montant: None,
        ailleurs: jours_d_apres(l, &r),
        posees: Vec::new(),
        a_remplir,
        choix: BTreeMap::new(),
    }))
}

/// LE TITRE D'UNE COLONNE DU DETAIL, celui de la case que chaque jour y porte (Leandre, 02/12/2026 : le « i » et le
/// survol « sur le nom de la case, jamais sur chaque valeur ») : son titre, ce que dit son survol (`survol` : ses
/// lecteurs, « Écrit au contrat »), son aide et sa reference, quand elle en a une (`aide`, `engagement::ligne::AideCitee`), et le titre commun qu'elle
/// partage avec ses voisines, au-dessus d'elles (`groupe` : « Directement par la compagnie » au-dessus de « Logé »,
/// « Nourri le midi », « Nourri le soir » ; maquette validee par Leandre le 02/12/2026). Son etoile est celle de chaque
/// case vide (`CaseDuJour::obligatoire`, `CaseCocheeRendue::obligatoire`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct TeteDuDetail {
    titre: String,
    survol: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    aide: Option<engagement::ligne::AideCitee>,
    #[serde(skip_serializing_if = "Option::is_none")]
    groupe: Option<&'static str>,
    /// La lecture qui chiffre son aide, appelee quand elle s'ouvre (la facture de chaque jour : `la-facture`).
    #[serde(skip_serializing_if = "Option::is_none")]
    chiffre: Option<Route>,
}

impl TeteDuDetail {
    fn de(titre: impl Into<String>, lit: crate::ouverture::CeQueLitUneCase, aide: Option<engagement::ligne::AideCitee>) -> TeteDuDetail {
        TeteDuDetail { titre: titre.into(), survol: lit.survol(), aide, groupe: None, chiffre: None }
    }
}

/// UN JOUR D'UNE LIGNE, dans son detail : sa date (`dates`), une case par colonne du detail (`cases`, `CaseDuDetail`, dans
/// l'ordre de `ParJour::tetes`), puis sa croix (`retirer`, son libelle : elle retire ce jour de la ligne, avec tout ce
/// qu'il dit ; Leandre, 25/11/2026 : « une petite croix pour retirer la ligne qui retire le jour et les heures qui vont
/// avec »). `jour` : le jour qu'elle est.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct JourRendu {
    jour: Jour,
    dates: String,
    cases: Vec<CaseDuDetail>,
    retirer: GesteSurLesLignes,
}

/// UN GESTE DE LA CARTE SUR SES LIGNES, tel que la route le rend la ou il se fait (la croix d'une ligne, celle d'un
/// jour, « + une ligne ») : son libelle, et le changement qu'il ajoute a ceux d'`enregistrer-saisie` sur la carte
/// (`engagement::carte::GesteDeLigne`), que le moteur fait sur ses lignes telles qu'elles sont.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct GesteSurLesLignes {
    libelle: std::borrow::Cow<'static, str>,
    changement: engagement::carte::Changement<engagement::ligne::LigneDonnee, String, String, String, engagement::carte::GesteDeLigne>,
}

/// Le nom du geste qui retire un jour de sa ligne : la croix de la carte, et un jour paye pendant un imprevu
/// (`imprevus`).
pub(crate) const RETIRER_CE_JOUR: &str = "retirer ce jour";

impl GesteSurLesLignes {
    fn de(libelle: impl Into<std::borrow::Cow<'static, str>>, g: engagement::carte::GesteDeLigne) -> GesteSurLesLignes {
        GesteSurLesLignes { libelle: libelle.into(), changement: engagement::carte::Changement::Ligne(g) }
    }

    /// La croix qui retire le jour `jour` de la ligne `ligne`.
    fn retirer_le_jour(ligne: engagement::ligne::RangDeLigne, jour: Jour) -> GesteSurLesLignes {
        GesteSurLesLignes::de(RETIRER_CE_JOUR, engagement::carte::GesteDeLigne::RetirerUnJour { ligne, jour })
    }

    /// « Retenir 150,00 € » : pose sur la carte de `mois` la ligne « Trop-perçu retenu » de ce montant.
    pub(crate) fn retenir_le_trop_percu(ctx: &Contexte, mois: Mois, montant: Montant) -> R<GesteSurLesLignes> {
        let regle = droit::catalogue::TROP_PERCU;
        let neuve = engagement::ligne::LigneDonnee::neuve(&ctx.lu.catalogues()?.rubrique_a_saisir(regle.code(), &mois.premier_jour())?)?;
        let ligne = engagement::ligne::LigneDonnee { montant: Some(Some(montant)), ..neuve };
        Ok(GesteSurLesLignes::de(format!("Retenir {}", socle::texte::euros(montant)), engagement::carte::GesteDeLigne::Poser { ligne, rang: None }))
    }

    /// La croix qui retire la ligne `ligne`.
    fn retirer_la_ligne(ligne: engagement::ligne::RangDeLigne) -> GesteSurLesLignes {
        GesteSurLesLignes::de("retirer cette ligne", engagement::carte::GesteDeLigne::Retirer { ligne })
    }
}

/// UNE CASE D'UN JOUR, sous une colonne du detail : sa quantite (une case, qui se modifie, sur une ligne qui se compte
/// jour par jour), son detail (un texte que seul le contrat lit), son lieu (celui de la ligne
/// pour le premier jour qui n'en dit pas d'autre, que les jours suivants qui n'en disent pas prennent, pre-remplis ;
/// Leandre, 29/11/2026 : « quand on écrit le lieu pour la première date, ça s'écrit automatiquement dans toute celle
/// d'après »), ou une case qu'il coche (`CaseCocheeRendue`). Chacune se lit a sa forme.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum CaseDuDetail {
    Quantite(CaseDuJour<engagement::ligne::QuantiteDeLigne>),
    Texte(CaseDuJour<String>),
    Cochee(CaseCocheeRendue),
}

/// UNE CASE QU'UN JOUR COCHE (`engagement::ligne::CaseCochee`), dans la zone des cases du jour : la cle du jour ou
/// elle s'ecrit (`cle` : `cases`), son code (`code`, ce que le jour ecrit dans ses `cases` quand elle est cochee), sa
/// forme (un oui-non), sa valeur (`valeur` : oui quand le jour l'ecrit, vide sinon), ce que la paie prend pour elle
/// vide (`prerempli` : oui quand les heures du jour, sur toutes les lignes d'heures de la carte, passent forcement
/// l'amplitude, `engagement::amplitude::jours_au_dela`), si elle est obligatoire (`obligatoire` : ce jour-la seulement)
/// et si elle manque (`manque` : obligatoire, ni cochee ni pre-remplie ; son etoile se pose a cote d'elle).
/// Son titre, son survol et son aide sont ceux de sa colonne (`TeteDuDetail`) : aucun mot ne la suit (Leandre,
/// 02/12/2026 : le nom d'une case n'est que sur sa colonne).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct CaseCocheeRendue {
    cle: &'static str,
    code: engagement::ligne::CaseCochee,
    forme: Forme,
    valeur: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prerempli: Option<bool>,
    obligatoire: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    manque: bool,
}

impl CaseDuDetail {
    /// LA CASE, DISANT SI ELLE MANQUE (`manque` : obligatoire et vide, ni valeur ni ce qui la pre-remplit ; l'etoile de
    /// la case se pose a cote d'elle tant qu'elle manque, et le « Détail » porte la sienne) : la route le dit, la page
    /// le montre.
    fn avec_son_manque(self) -> CaseDuDetail {
        fn manque<V>(obligatoire: bool, valeur: &Option<V>, prerempli: &Option<V>) -> bool {
            obligatoire && valeur.is_none() && prerempli.is_none()
        }
        match self {
            CaseDuDetail::Quantite(c) => CaseDuDetail::Quantite(CaseDuJour { manque: manque(c.obligatoire, &c.valeur, &c.prerempli), ..c }),
            CaseDuDetail::Texte(c) => CaseDuDetail::Texte(CaseDuJour { manque: manque(c.obligatoire, &c.valeur, &c.prerempli), ..c }),
            CaseDuDetail::Cochee(c) => CaseDuDetail::Cochee(CaseCocheeRendue { manque: manque(c.obligatoire, &c.valeur, &c.prerempli), ..c }),
        }
    }

    /// Manque-t-elle (`avec_son_manque`) ?
    fn manque(&self) -> bool {
        match self {
            CaseDuDetail::Quantite(c) => c.manque,
            CaseDuDetail::Texte(c) => c.manque,
            CaseDuDetail::Cochee(c) => c.manque,
        }
    }
}

/// CE QUE LE MOTEUR POSE SOUS UNE LIGNE, une ligne qu'il compose d'elle (la majoration des heures de ses journees de
/// grande amplitude, `engagement::amplitude::lignes_majorees` ; celle des heures supplementaires de la semaine,
/// `engagement::heures_en_plus::de_la_semaine`) : ce qu'elle dit (`dit`) et son montant, celui que la paie verse.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct LignePosee {
    dit: String,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    montant: Montant,
}

/// UNE CASE D'UN JOUR D'UNE LIGNE (sa quantite, son detail, son lieu) : sa cle (`cle` : celle du jour, ou celle de la
/// ligne quand `de_la_ligne` le dit : le lieu du premier jour est celui de la ligne), son libelle, sa forme
/// (`Forme::de_la_cle`), sa valeur, ce qui la pre-remplit vide (le lieu de la ligne), et si elle est obligatoire
/// (`obligatoire` : `CeQueLitUneCase`, `crate::ouverture::cle_obligatoire`), et si elle manque (`manque` : obligatoire et
/// vide, `CaseDuDetail::avec_son_manque` ; son etoile rouge se pose a cote d'elle). Aucun mot ne la suit : son nom est
/// celui de sa colonne (`TeteDuDetail`).
///
/// Case d'un jour d'une ligne : sa quantité, son détail, son lieu : sa clé, celle du jour ou celle de la ligne,
/// `de_la_ligne`, pour le lieu du premier jour, libellé, forme, valeur, pré-rempli, si elle est obligatoire et si elle
/// manque, obligatoire et vide, d'où son étoile, et rien d'autre ; elle porte sa valeur, quand
/// `engagement::carte::CaseOuverte` ne dit que quelle case de la carte s'ouvre et sa place, la valeur restant sur la
/// carte ; elle n'a ni bloc, ni largeur, ni place, ni aide, que `routes::fiches::CaseDeLaFiche` exige d'une case de
/// fiche : sa place est sa rangée dans le détail inscrit au contrat.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct CaseDuJour<V> {
    cle: &'static str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    de_la_ligne: bool,
    libelle: &'static str,
    forme: Forme,
    valeur: Option<V>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prerempli: Option<V>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    obligatoire: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    manque: bool,
}

/// La cle du detail d'un jour (`engagement::ligne::JourDeLigne::detail`), et ce qu'en disent sa case et sa colonne.
const CLE_DU_DETAIL: &str = "detail";
const DETAILS: &str = "Détails";
/// La cle des cases qu'un jour coche (`engagement::ligne::JourDeLigne::cases`).
const CLE_DES_CASES: &str = "cases";
/// La cle de la facture d'un jour (`engagement::ligne::JourDeLigne::facture`), et le titre de sa colonne.
const CLE_DE_LA_FACTURE: &str = "facture";
const FACTURE: &str = "Facture";

/// LE TITRE DE LA COLONNE DE LA QUANTITE D'UN JOUR DE LA RUBRIQUE `r` : ce qu'elle compte. Son unite, au pluriel
/// (« Heures », « Cachets » ; le mois n'en prend pas) ; une rubrique au forfait compte ce qu'elle nomme, son libelle
/// (« Repas », « Nuitée » ; Leandre, 02/12/2026 : « forfait » n'est que notre mot).
fn titre_de_la_quantite(r: &droit::catalogue::Rubrique) -> String {
    use droit::catalogue::Unite;
    match r.unite {
        Unite::Forfait => r.libelle.clone(),
        Unite::Mois => socle::texte::capitaliser(r.unite.cle()),
        u => format!("{}s", socle::texte::capitaliser(u.cle())),
    }
}

/// LE TITRE DE LA CASE DU JOUR « Amplitude de plus de 10 heures » (la regle `a`, `droit::clauses::AmplitudeJournaliere`) :
/// la paie la lit (`CeQueLitUneCase::CaseDuJour`) ; il n'est obligatoire que sur une ligne dont un jour passe forcement
/// l'amplitude (`lignes_rendues`) ; son aide dit ce qu'on coche et ce que le moteur en fait,
/// avec les nombres de la regle, et sa reference, la convention, son annexe et son article, et le passage a lire.
fn tete_de_l_amplitude(ctx: &Contexte, a: &droit::clauses::AmplitudeJournaliere) -> R<TeteDuDetail> {
    let h = |x: socle::grandeurs::Heures| socle::texte::virgule(socle::grandeurs::sans_zero(x));
    let idcc = ctx.entreprise.idcc.dite();
    let Some(convention) = droit::clauses::releve(idcc)?.map(|c| c.libelle) else {
        return Err(socle::refus!(socle::du_logiciel!("La convention de la majoration d'amplitude n'a pas de relevé.")));
    };
    let reference = match idcc {
        Some(i) => format!("{} (IDCC {}), {}.", convention, i, a.article),
        None => format!("{}.", a.article),
    };
    let lire = match &a.source {
        Some(f) => droit::source::lus(f.sources().into_iter().map(|s| (s, idcc))),
        None => Vec::new(),
    };
    let aide = engagement::ligne::AideCitee {
        aide: format!(
            "Cochez le jour où la journée a duré plus de {} heures, pauses comprises (de l'arrivée au départ). Les heures travaillées ce jour-là au-delà de {} heures sont alors payées {} % de plus.",
            h(a.amplitude),
            h(a.au_dela),
            socle::texte::virgule(socle::grandeurs::sans_zero(a.majoration))
        ),
        reference,
        lire,
    };
    Ok(TeteDuDetail::de(format!("Amplitude de plus de {} heures", h(a.amplitude)), crate::ouverture::CeQueLitUneCase::CaseDuJour, Some(aide)))
}

/// CE QUE LE MOTEUR POSE SOUS UNE LIGNE D'HEURES (`LignePosee`) : une ligne de la majoration `m` sous la regle `a`, celle
/// de son taux, que `engagement::amplitude::lignes_majorees` pose sous la premiere ligne qui le porte ; ce qu'elle dit et
/// son montant, au centime comme la paie le pose.
fn ligne_posee(m: &LignePaie, a: &droit::clauses::AmplitudeJournaliere) -> R<LignePosee> {
    use engagement::ligne::PaiementDeLigne;
    let LignePaie::Composee(c) = m else {
        return Err(socle::refus!(socle::du_logiciel!("La majoration d'amplitude n'est pas une ligne composée.")));
    };
    let PaiementDeLigne::HeuresMajorees(heures, taux, _) = c.paiement else {
        return Err(socle::refus!(socle::du_logiciel!("La majoration d'amplitude ne paie pas des heures majorées.")));
    };
    let pourcentage = socle::texte::virgule(socle::grandeurs::sans_zero(a.majoration));
    let h = |x: socle::grandeurs::Heures| socle::texte::virgule(socle::grandeurs::sans_zero(x));
    Ok(LignePosee {
        dit: format!(
            "Heures majorées de {} % (au-delà de {} h, amplitude de plus de {} heures) : {} h × {} × {} %",
            pourcentage,
            h(a.au_dela),
            h(a.amplitude),
            h(heures),
            socle::texte::euros_du_taux(taux),
            pourcentage
        ),
        montant: c.paiement.montant().au_centime(),
    })
}

/// CE QUE LE MOTEUR POSE SOUS UNE LIGNE D'HEURES DES HEURES SUPPLEMENTAIRES DE LA SEMAINE (`LignePosee`), sous la loi
/// `s` qui les majore : une ligne `m` de leur majoration, a un palier, ou la majoration d'amplitude qui s'en deduit
/// (`engagement::heures_en_plus::de_la_semaine`) ; ce qu'elle dit et son montant, au centime comme la paie le pose, ote
/// du brut pour la majoration deduite.
fn ligne_posee_de_la_semaine(m: &LignePaie, s: &droit::permanents::HeuresSupplementaires) -> R<LignePosee> {
    use engagement::ligne::PaiementDeLigne;
    let LignePaie::Composee(c) = m else {
        return Err(socle::refus!(socle::du_logiciel!("Une ligne des heures supplémentaires n'est pas une ligne composée.")));
    };
    let montant = c.paiement.montant().au_centime();
    if c.rubrique == engagement::heures_en_plus::AMPLITUDE_DEDUITE {
        return Ok(LignePosee { dit: "Majoration d'amplitude déduite des heures supplémentaires".into(), montant: -montant });
    }
    let PaiementDeLigne::HeuresMajorees(heures, taux, part) = c.paiement else {
        return Err(socle::refus!(socle::du_logiciel!("Une ligne des heures supplémentaires ne paie pas des heures majorées.")));
    };
    let Some(p) = [&s.paliers_hebdomadaires.0, &s.paliers_hebdomadaires.1].into_iter().find(|p| p.majoration.en_coefficient() == part) else {
        return Err(socle::refus!(socle::du_logiciel!("Une ligne des heures supplémentaires n'a la majoration d'aucun palier.")));
    };
    let pourcentage = socle::texte::virgule(socle::grandeurs::sans_zero(p.majoration));
    let h = |x: socle::grandeurs::Heures| socle::texte::virgule(socle::grandeurs::sans_zero(x));
    Ok(LignePosee {
        dit: format!(
            "Heures supplémentaires majorées de {} % (au-delà de {} h dans la semaine) : {} h × {} × {} %",
            pourcentage,
            h(s.duree_legale_hebdomadaire),
            h(heures),
            socle::texte::euros_du_taux(taux),
            pourcentage
        ),
        montant,
    })
}

/// LES LIGNES DE PAIE DE LA SAISIE `e`, TELLES QUE LA ROUTE LES REND (`LigneRendue`) : chacune sa quantite et son montant
/// quand ses cases le disent, et, quand elle a des jours du mois et qu'elle se compte jour par jour, dit son lieu ou
/// inscrit ses jours au contrat (une ligne de travail), le detail de chacun de ses jours
/// (`engagement::LignePaie::quantites_des_jours`). Sa rubrique se lit au jour ou la carte de `mois` l'ecrit
/// (`engagement::LignePaie::jour_de_sa_rubrique`) : son premier jour, sinon le dernier jour du mois.
/// CE QUI MANQUE A UNE LIGNE D'INDEMNITE KILOMETRIQUE `l` DE LA CARTE `e` pour se calculer, dit sur elle : le vehicule
/// que la fiche de son salarie ne dit pas entier au dernier jour du mois (la ligne n'a pas de jours, comme
/// `engagement::kilometres_au_bareme`) ; `None` : rien de la fiche, ou une carte sans salarie.
fn vehicule_a_dire(ctx: &Contexte, e: &SaisieCarte, mois: Mois) -> R<Option<String>> {
    let Some(salarie) = e.salarie.as_ref() else { return Ok(None) };
    let fiche = ctx.salarie_au(salarie, &mois.dernier_jour())?;
    match droit::kilometrique::Vehicule::de_la_fiche(&fiche.champs, salarie, &ctx.nomme(salarie)) {
        Ok(_) => Ok(None),
        Err(e) if e.manque_une_case() => Ok(Some(e.phrase)),
        Err(e) => Err(e),
    }
}

/// LA CLE `c` DE LA LIGNE `l` (de rubrique `r`, telle qu'elle se donne : `d`) EST-ELLE VIDE, ni dite ni prise par le
/// moteur ? La quantite, celle qu'elle paie (la somme de ses jours quand ils disent la leur) ; le taux, le sien ou le
/// tarif de la convention qu'elle prend (`au_tarif`) ; les jours, ceux du mois et des mois suivants ; les heures, celles
/// qu'elle porte ; une autre cle, ce qu'elle dit. Une cle qui ne se dit pas sur la ligne (le lieu, le taux majore) n'est
/// jamais vide ici : elle se dit ailleurs.
fn cle_vide(c: engagement::ligne::Cle, l: &LignePaie, d: &engagement::ligne::LigneDonnee, r: &droit::catalogue::Rubrique, au_tarif: bool) -> bool {
    use engagement::ligne::Cle;
    fn vide<T>(x: &Option<Option<T>>) -> bool {
        !matches!(x, Some(Some(_)))
    }
    match c {
        Cle::Quantite => l.quantite(r.unite).is_none(),
        Cle::Taux => vide(&d.taux) && !au_tarif,
        Cle::Heures => l.heures().is_none(),
        Cle::Base => vide(&d.base),
        Cle::TauxMajoration => vide(&d.taux_majoration),
        Cle::Montant => vide(&d.montant),
        Cle::Genre => vide(&d.genre),
        Cle::MoisRappele => vide(&d.mois_rappele),
        Cle::Territoire => vide(&d.territoire),
        Cle::Pays => vide(&d.pays),
        Cle::Affectation => vide(&d.affectation),
        Cle::Dates | Cle::Planning => l.dates().is_empty() && l.planning().is_empty(),
        Cle::Cases | Cle::Rubrique | Cle::Lieu | Cle::Majore => false,
    }
}

/// LA FAUTE QUI EMPECHE LES LIGNES D'UNE CARTE DE SE RENDRE EN ENTIER (`lignes_rendues`), dite une fois sur la carte
/// (`CarteRendue::faute`), a qui elle est : la carte, ou l'une de ses lignes. Ses lignes se rendent alors avec ce
/// qu'elles demandent (`lignes_qui_demandent`), leurs jours au mois ou la carte vit, que la faute porte quand il se lit.
#[derive(Debug)]
enum FauteDesLignes {
    /// Le stock des engagements ne se lit pas (`engagement::stock::Stock::du_dossier`) : aucune ligne ne se range.
    DuMois(Echec),
    /// La carte, qui vit au mois `vit` (ce qu'elle vise, ses lignes d'heures, son amplitude).
    DeLaCarte { vit: Mois, echec: Echec },
    /// Sa ligne de rang `rang`, la carte vivant au mois `vit`.
    DUneLigne { vit: Mois, rang: engagement::ligne::RangDeLigne, echec: Echec },
}

impl FauteDesLignes {
    fn echec(&self) -> &Echec {
        match self {
            FauteDesLignes::DuMois(echec) | FauteDesLignes::DeLaCarte { echec, .. } | FauteDesLignes::DUneLigne { echec, .. } => echec,
        }
    }

    fn en_echec(self) -> Echec {
        match self {
            FauteDesLignes::DuMois(echec) | FauteDesLignes::DeLaCarte { echec, .. } | FauteDesLignes::DUneLigne { echec, .. } => echec,
        }
    }
}

/// LES LIGNES DE LA CARTE DE RANG `rang` PARMI LES CARTES `cartes` DE L'ECRAN DE `mois`, RENDUES (`LigneRendue`), ou la
/// faute qui les en empeche (`FauteDesLignes`), que la carte dit ; le disque qui refuse remonte (`Echec::vient_du_disque`).
/// `du_versement` : le contrat fini dont la carte est le versement de rappels (`carte_du_versement`) ; `None` : la carte
/// d'un engagement.
fn lignes_rendues(
    ctx: &Contexte, cartes: &[SaisieCarte], rang: RangDansLeMois, mois: Mois, paie: Option<&Paie>, du_versement: Option<&engagement::numeros::NumeroContrat>,
) -> R<Result<Vec<LigneRendue>, FauteDesLignes>> {
    match lignes_ou_leur_faute(ctx, cartes, rang, mois, paie, du_versement) {
        Err(f) if f.echec().vient_du_disque() => Err(f.en_echec()),
        rendues => Ok(rendues),
    }
}

fn lignes_ou_leur_faute(
    ctx: &Contexte, cartes: &[SaisieCarte], rang: RangDansLeMois, mois: Mois, paie: Option<&Paie>, du_versement: Option<&engagement::numeros::NumeroContrat>,
) -> Result<Vec<LigneRendue>, FauteDesLignes> {
    let e = rang.dans(cartes).ok_or_else(|| FauteDesLignes::DuMois(socle::refus!(socle::du_logiciel!("La carte {} n'est pas dans son mois."), rang)))?;
    use engagement::ligne::{Cle, FormeSaisie, RangDeLigne};
    let mut out = Vec::new();
    let vit = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues).map_err(FauteDesLignes::DuMois)?.mois_ou_vit(mois, e);
    let de_la_carte = |echec: Echec| FauteDesLignes::DeLaCarte { vit, echec };
    let de_la_ligne = |rang: RangDeLigne| move |echec: Echec| FauteDesLignes::DUneLigne { vit, rang, echec };
    let se_visent = engagement::viser::lignes_qui_se_visent(ctx, e, mois).map_err(de_la_carte)?;
    // Les lignes de la carte telles que le calcul de la paie de la meme reponse les lit (la carte de l'ecran de `mois`,
    // `engagement::lignes_au_tarif` au jour `engagement::jour_du_tarif` de ses dates de ce mois) : leur tarif, leur
    // montant, l'amplitude et les lignes d'heures que leurs majorations majorent s'y lisent, comme il les lit (au dernier
    // jour du mois, `engagement::Engagement::nouveau`). Seul leur « Détail » (ses jours, leurs quantites, leurs heures) se
    // range au mois ou la carte vit (`au_detail`).
    let toutes: Vec<LignePaie> = e.lignes.iter().flatten().cloned().collect();
    // Les mois qu'un rappel de salaire de la carte peut corriger, lus une fois, et seulement si elle en a un.
    let rappelables = if toutes.iter().any(|l| l.rappel().is_some()) { Some(mois_a_rappeler(ctx, mois, rang, e, du_versement).map_err(de_la_carte)?) } else { None };
    let heures = ctx.lu.catalogues().and_then(|c| engagement::ligne::lignes_d_heures(c, &toutes, &mois.dernier_jour())).map_err(de_la_carte)?;
    // La majoration des journees de grande amplitude qui vise la carte, et le titre de sa case du jour, une fois ; ne se
    // lit que sur une carte qui a une ligne d'heures de travail : une autre carte ne depend pas de ce qu'elle lit.
    let mut rubriques = Vec::with_capacity(toutes.len());
    for (rang, l) in RangDeLigne::de_chacun(&toutes) {
        rubriques.push(ctx.lu.catalogues().and_then(|c| c.rubrique(l.rubrique(), &l.jour_de_sa_rubrique(mois))).map_err(de_la_ligne(rang))?);
    }
    // Une ligne au taux vide prend le tarif de la convention (`engagement::lignes_au_tarif`), au jour ou le calcul le
    // pose : son montant se dit au meme taux. Ce que la compagnie a pose et qui empeche de le lire (sa surcouche du bareme,
    // sa convention sans couche : `droit::contexte::Contexte::tarifs_conventionnels`) se dit sur la ligne qui le prend
    // (`LigneRendue::manque`), comme le calcul le refuse ; le disque qui refuse remonte.
    let mut tarifs = Vec::with_capacity(toutes.len());
    for ((rang, l), r) in RangDeLigne::de_chacun(&toutes).zip(&rubriques) {
        tarifs.push(match (l.taux(), l.quantite(r.unite)) {
            (None, Some(q)) => match engagement::tarif_lu(ctx, &r.regle(), &engagement::jour_du_tarif(l.dates(), mois)).map_err(de_la_ligne(rang))? {
                Ok(Some(t)) => (Some((q, t)), None),
                Ok(None) => (None, None),
                Err(m) if m.vient_du_disque() => return Err(de_la_ligne(rang)(m)),
                Err(m) => (None, Some(m.phrase)),
            },
            _ => (None, None),
        });
    }
    let d_heures = rubriques.iter().any(engagement::ligne::paie_des_heures_de_travail);
    let amplitude = if d_heures { engagement::amplitude::regle(ctx, e).map_err(de_la_carte)? } else { None };
    let tete_de_l_amplitude = match &amplitude {
        Some(a) => Some(tete_de_l_amplitude(ctx, a).map_err(de_la_carte)?),
        None => None,
    };
    // Ce que les majorations lisent, sur toutes les lignes d'heures de la carte comme le calcul : chacune a son taux, ou au
    // tarif qu'il prend quand elle n'en dit pas (`engagement::lignes_au_tarif`) ; les jours que l'amplitude compte coches
    // sans qu'on l'ecrive, et les lignes que le moteur pose, chacune sous la ligne qui porte son taux : la majoration
    // d'amplitude, puis celles des heures supplementaires de la semaine (`engagement::heures_en_plus::de_la_semaine`).
    let mut posees: std::collections::BTreeMap<usize, Vec<LignePosee>> = std::collections::BTreeMap::new();
    let mut au_dela = std::collections::BTreeSet::new();
    if d_heures {
        let au_taux: Vec<LignePaie> = toutes
            .iter()
            .zip(&tarifs)
            .map(|(l, (tarif, _))| {
                let mut l = l.clone();
                if let (Some(taux @ None), Some((_, t))) = (l.taux_saisi_mut(), tarif) {
                    *taux = Some(*t);
                }
                l
            })
            .collect();
        let avec: Vec<(&LignePaie, &droit::catalogue::Rubrique)> = au_taux.iter().zip(&rubriques).collect();
        if let Some(a) = &amplitude {
            for (k, m) in engagement::amplitude::lignes_majorees(&avec, a) {
                posees.entry(k).or_default().push(ligne_posee(&m, a).map_err(de_la_carte)?);
            }
            au_dela = engagement::amplitude::jours_au_dela(&avec, a);
        }
        if let Some(s) = engagement::heures_en_plus::de_la_semaine(ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), cartes, rang, &avec, mois).map_err(de_la_carte)? {
            for (k, m) in &s.lignes {
                posees.entry(*k).or_default().push(ligne_posee_de_la_semaine(m, &s.loi).map_err(de_la_carte)?);
            }
        }
    }
    for (k, ((rang, l), (r, (tarif, tarif_illisible)))) in RangDeLigne::de_chacun(&toutes).zip(rubriques.into_iter().zip(tarifs)).enumerate() {
        let de_la_ligne = de_la_ligne(rang);
        // UNE MAJORATION D'HEURES : le taux horaire qu'elle majore, ecrit ; la case qui le choisit quand il se choisit ;
        // son montant, heures x taux horaire x pourcentage, au centime comme le calcul le pose
        // (`engagement::calcul::ligne_brut`) ; ce qui lui manque, sur elle. Le tarif de la convention ne se lit que pour
        // une rubrique au tarif (`engagement::tarif_lu`), jamais une majoration d'heures ni une indemnite kilometrique :
        // ce qui l'empeche de se lire est seul a manquer a sa ligne.
        let (mut majoration, mut manque, mut montant_majore) = (None, tarif_illisible, None);
        if let LignePaie::MajorationDHeures(m) = l {
            let code = |t: MontantUnitaire| socle::grandeurs::ecrit::nombre::texte(t);
            let case = engagement::ligne::taux_a_choisir(&heures).then(|| CaseDuTauxMajore {
                cle: Cle::Majore.nom(),
                libelle: crate::ouverture::libelle_de_la_cle(Cle::Majore),
                forme: Forme::de_la_cle(Cle::Majore),
                valeur: m.majore.map(code),
                choix: engagement::ligne::taux_des_heures(&heures).into_iter().map(|t| crate::ouverture::Choix::de(code(t), socle::texte::euros_du_taux(t))).collect(),
            });
            let taux = match engagement::ligne::ligne_majoree(&heures, m.majore) {
                Ok((_, t)) => Some(socle::texte::euros_du_taux(t)),
                Err(phrase) => {
                    manque = Some(phrase);
                    None
                }
            };
            // « [10] % de 10,00 € » (maquette validee par Leandre le 02/12/2026) : le taux qu'elle majore suit son
            // pourcentage ; quand il se choisit, sa liste est a sa place, et il ne s'ecrit pas une seconde fois.
            let taux = if case.is_some() { None } else { taux };
            let mot = (taux.is_some() || case.is_some()).then_some("de");
            majoration = Some(MajorationRendue { colonne: Cle::Majore.colonne(), mot, taux, case });
            if let Ok(payee) = m.payee(&heures) {
                montant_majore = Some(payee.paiement(r.unite).map_err(de_la_ligne)?.montant().au_centime());
            }
        }
        let au_tarif = tarif.map(|(q, t)| engagement::ligne::PaiementDeLigne::de(q, t).montant());
        // Ce que le moteur pose sous elle : la majoration de son taux, quand elle est la premiere ligne qui le porte.
        let posees = posees.remove(&k).into_iter().flatten().collect();
        let forme = FormeSaisie::de(&r).map_err(de_la_ligne)?;
        let montant = if forme == Some(FormeSaisie::FraisAuBareme) {
            // L'INDEMNITE KILOMETRIQUE : son montant est celui que la paie calcule au bareme (`engagement::kilometres_au_bareme`,
            // la ligne de l'engagement de meme rang) ; un taux qu'une ligne ecrite avant porte ne dit plus rien. Sans paie,
            // aucun ; ce qui manque se dit sur la ligne.
            let calculee = paie.and_then(|p| p.engagement.lignes.iter().find(|x| x.marques().and_then(|m| m.rang) == Some(rang)));
            if paie.is_none() {
                manque = vehicule_a_dire(ctx, e, mois).map_err(de_la_ligne)?;
            }
            calculee.and_then(|x| x.montant_dit(r.unite)).map(Montant::au_centime)
        } else {
            l.montant_dit(r.unite).or(au_tarif).map(Montant::au_centime).or(montant_majore)
        };
        let cles = match forme {
            Some(f) => f.cles(),
            None => &[],
        };
        // SON « DÉTAIL », SES JOURS RANGES AU MOIS OU LA CARTE VIT, quel que soit l'ecran (l'apercu d'un engagement valide
        // dont les jours passent au mois suivant) : les jours qu'il rend, leurs quantites et leurs heures sont ceux ou la
        // place des heures se decide (`LignePaie::heures_au_detail`). Rien de ce qui se paie ne s'y lit.
        let au_detail = l.jours_ranges(vit);
        let quantites = au_detail.quantites_des_jours(r.unite);
        let avec_lieu = avec_le_lieu(cles, &r);
        // Le contrat ne dit jour par jour que le travail (`documents::avenant`) : seule une ligne de travail a un detail.
        // Une ligne qui ne change pas le contrat (`LignePaie::change_le_contrat`) n'a pas de jour au contrat : rien d'inscrit.
        let au_contrat = r.nature == droit::catalogue::NatureDeRubrique::Salaire;
        // La zone des cases du jour : l'amplitude, sur une ligne d'heures de travail d'un salarie que la regle vise.
        let amplitude_du_jour = match (&amplitude, &tete_de_l_amplitude) {
            (Some(_), Some(t)) if engagement::ligne::paie_des_heures_de_travail(&r) => Some(t.clone()),
            _ => None,
        };
        // LES CASES QU'UN FRAIS COCHE JOUR PAR JOUR (`engagement::ligne::frais_coches_par_jour`) : une colonne chacune,
        // quand la paie dit qu'elle a lieu d'etre (`engagement::ligne::Marques::cases` ; sans paie, celles qu'une ligne
        // appelle avant le calcul, `engagement::cases_avant_le_calcul`) ou qu'un jour la coche ; son aide est celle que la
        // paie en dit, avec sa reference, le texte que le calcul cite (`engagement::aide_de_case`). Aucun mot ne suit la
        // case.
        let marques = paie.and_then(|p| p.engagement.lignes.iter().find_map(|x| x.marques().filter(|m| m.rang == Some(rang))));
        let regle = r.regle();
        let avant_le_calcul: Vec<engagement::CaseCochee> = engagement::cases_avant_le_calcul(l, &regle).into_iter().map(|(k, _)| k).collect();
        let frais = l.frais();
        // Un frais sans jour du mois n'a pas de colonne : ses cases sont sous sa ligne (`VuePaie::cases`).
        let par_jour_du_mois = if au_detail.dates().is_empty() { &[][..] } else { engagement::ligne::frais_coches_par_jour(&regle) };
        let frais_du_jour: Vec<(engagement::CaseCochee, TeteDuDetail)> = par_jour_du_mois
            .iter()
            .filter(|k| match marques {
                Some(m) => m.cases.contains(k),
                None => avant_le_calcul.contains(k),
            } || frais.is_some_and(|f| f.cochee_un_jour(**k)))
            .filter_map(|k| {
                let aide = marques.and_then(|m| m.aides.get(k).cloned()).or_else(|| engagement::aide_de_case(*k, None));
                let tete = TeteDuDetail::de(titre_de_la_case_du_jour(*k)?, crate::ouverture::CeQueLitUneCase::CaseDuJour, aide);
                Some((*k, TeteDuDetail { groupe: groupe_de_la_case_du_jour(*k), ..tete }))
            })
            .collect();
        // LA FACTURE DE CHAQUE JOUR (`engagement::ligne::JourDeLigne::facture`) : une colonne, apres les cases, quand la
        // paie dit que la ligne l'appelle (`engagement::ligne::Marques::facture`, avec son aide) ou qu'un jour en dit une,
        // sur un frais qui la prend et qui a des jours du mois. Son aide se chiffre quand elle s'ouvre (`la-facture`).
        let facture_du_jour: Option<TeteDuDetail> = (!au_detail.dates().is_empty()
            && engagement::ligne::prend_la_facture(&regle)
            && (marques.is_some_and(|m| m.facture.is_some()) || frais.is_some_and(|f| f.facture_un_jour())))
        .then(|| TeteDuDetail { chiffre: Some(Route::LaFacture), ..TeteDuDetail::de(FACTURE, crate::ouverture::CeQueLitUneCase::CaseDuJour, marques.and_then(|m| m.facture.clone())) });
        // Les heures par unite d'une ligne qui les dit jour par jour (`engagement::ligne::JourDeLigne::heures`), apres la
        // quantite de chaque jour (maquette validee par Leandre le 02/12/2026 : « Services », « Heures ») ; ailleurs, au pied
        // de son « Détail » (`pied_de_la_ligne`) : la place que leur donne l'engagement au mois ou la carte vit
        // (`LignePaie::heures_au_detail`).
        let avec_les_heures = au_detail.heures_au_detail(r.unite, vit) == Some(true);
        let pied = match forme {
            Some(f) => pied_de_la_ligne(&au_detail, &r, f, vit),
            None => Vec::new(),
        };
        let a_remplir = match forme {
            Some(f) => cases_qui_manquent(&au_detail, &r, f, &pied, au_tarif.is_some()),
            None => Vec::new(),
        };
        let pied_manque = pied.iter().any(|x| a_remplir.contains(&x.cle));
        let par_jour = if !a_un_detail(&ctx.lu, &au_detail, &r, cles, &pied).map_err(de_la_ligne)? {
            None
        } else {
            let du_jour: Vec<Option<engagement::ligne::QuantiteDeLigne>> = match &quantites {
                Some(q) => q.clone(),
                None => vec![None; au_detail.dates().len()],
            };
            let lieu_de_la_ligne = l.lieu().map(String::from);
            let case_du_lieu = |rang: usize, d: &engagement::ligne::DateDeLigne| {
                let (libelle, forme) = (crate::ouverture::libelle_de_la_cle(Cle::Lieu), Forme::de_la_cle(Cle::Lieu));
                match (rang, d.lieu()) {
                    (0, None) => CaseDuJour { cle: Cle::Lieu.nom(), de_la_ligne: true, libelle, forme, valeur: lieu_de_la_ligne.clone(), prerempli: None, obligatoire: false, manque: false },
                    (_, valeur) => CaseDuJour { cle: Cle::Lieu.nom(), de_la_ligne: false, libelle, forme, valeur, prerempli: lieu_de_la_ligne.clone(), obligatoire: false, manque: false },
                }
            };
            use crate::ouverture::CeQueLitUneCase as Lit;
            // Les colonnes du detail, dans leur ordre, chacune son titre et la case de chaque jour.
            let mut tetes = Vec::new();
            if quantites.is_some() {
                tetes.push(tete_de_la_quantite(&r));
            }
            if avec_les_heures {
                tetes.push(tete_des_heures(&r));
            }
            if au_contrat {
                tetes.push(TeteDuDetail::de(DETAILS, Lit::DetailDuJour, None));
            }
            if avec_lieu {
                tetes.push(TeteDuDetail::de(crate::ouverture::libelle_de_la_cle(Cle::Lieu), Lit::de_la_cle(&r, Cle::Lieu), None));
            }
            let avec_l_amplitude = amplitude_du_jour.is_some();
            tetes.extend(amplitude_du_jour);
            tetes.extend(frais_du_jour.iter().map(|(_, t)| t.clone()));
            let avec_la_facture = facture_du_jour.is_some();
            tetes.extend(facture_du_jour);
            let jours = au_detail
                .dates()
                .iter()
                .zip(&du_jour)
                .enumerate()
                .map(|(k, (d, q))| {
                    let mut cases = Vec::new();
                    if quantites.is_some() {
                        cases.push(case_de_la_quantite(*q));
                    }
                    if avec_les_heures {
                        cases.push(case_des_heures(&r, d));
                    }
                    if au_contrat {
                        cases.push(CaseDuDetail::Texte(CaseDuJour {
                            cle: CLE_DU_DETAIL,
                            de_la_ligne: false,
                            libelle: DETAILS,
                            forme: Forme::Texte,
                            valeur: d.detail(),
                            prerempli: None,
                            obligatoire: Lit::DetailDuJour.obligatoire(),
                            manque: false,
                        }));
                    }
                    if avec_lieu {
                        cases.push(CaseDuDetail::Texte(case_du_lieu(k, d)));
                    }
                    if avec_l_amplitude {
                        let de_base = au_dela.contains(&d.jour());
                        cases.push(CaseDuDetail::Cochee(CaseCocheeRendue {
                            cle: CLE_DES_CASES,
                            code: engagement::ligne::CaseCochee::Amplitude,
                            forme: Forme::OuiNon,
                            valeur: d.coche(engagement::ligne::CaseCochee::Amplitude).then_some(true),
                            prerempli: de_base.then_some(true),
                            obligatoire: de_base,
                            manque: false,
                        }));
                    }
                    for (k, _) in &frais_du_jour {
                        cases.push(CaseDuDetail::Cochee(CaseCocheeRendue {
                            cle: CLE_DES_CASES,
                            code: *k,
                            forme: Forme::OuiNon,
                            valeur: frais.is_some_and(|f| f.cochee_le(*k, d)).then_some(true),
                            prerempli: None,
                            obligatoire: false,
                            manque: false,
                        }));
                    }
                    if avec_la_facture {
                        cases.push(CaseDuDetail::Texte(CaseDuJour {
                            cle: CLE_DE_LA_FACTURE,
                            de_la_ligne: false,
                            libelle: FACTURE,
                            forme: Forme::Montant,
                            valeur: d.facture().map(socle::grandeurs::ecrit::texte::dit),
                            prerempli: None,
                            obligatoire: false,
                            manque: false,
                        }));
                    }
                    let cases = cases.into_iter().map(CaseDuDetail::avec_son_manque).collect();
                    JourRendu { jour: d.jour(), dates: d.jour().en_bref(), cases, retirer: GesteSurLesLignes::retirer_le_jour(rang, d.jour()) }
                })
                .collect();
            let jours: Vec<JourRendu> = jours;
            let case_qui_manque = jours.iter().flat_map(|j| &j.cases).any(CaseDuDetail::manque);
            Some(ParJour {
                titre: "Détail",
                obligatoire: case_qui_manque || pied_manque,
                tetes,
                jours,
                pied,
            })
        };
        let se_vise = se_visent.contains(&rang).then_some(engagement::viser::D_UNE_LIGNE[0]);
        let choix = match (l.rappel(), &rappelables) {
            (Some(_), Some(mois)) => BTreeMap::from([(Cle::MoisRappele.nom(), mois.de_la_ligne(&toutes, k))]),
            _ => BTreeMap::new(),
        };
        let ailleurs = jours_d_apres(l, &r);
        out.push(LigneRendue { ligne: rang, quantite: l.quantite(r.unite), montant, se_vise, par_jour, majoration, manque, avis: engagement::avis_de_l_abonnement(l, &regle), survol_du_montant: marques.and_then(|m| m.dans_le_brut.clone()), ailleurs, posees, a_remplir, choix });
    }
    Ok(out)
}

/// CE QUE LA ROUTE POSE DANS UNE CASE QUE LA CARTE NE DIT PAS, le seul pre-remplissage d'une carte : ce que le moteur
/// prend pour elle quand elle est vide. La carte le montre, il ne s'ecrit pas tant qu'on ne le change pas ; `None` : la
/// carte le dit, ou le moteur ne le sait pas (encore).
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct Prerempli {
    /// Le jour du versement que dit la configuration (`Engagement::date_du_versement`).
    date_paiement: Option<Jour>,
    /// Le debut du contrat, que ses jours coches disent (`Engagement::contrat` ; a completer, `debut_lu`) : la porte
    /// « Imprévu… » le lit (le debut d'un contrat dont la fin se dit). La fin et les jours se lisent dans `contrat_dit`.
    debut: Option<Jour>,
    /// Le metier que la paie applique quand la carte n'en dit pas : celui que nomme le code emploi de la fiche du
    /// salarie (`droit::emplois::CodeEmploi::du_code_declare`, `engagement::lib` : sans metier sur la carte, l'emploi est
    /// celui de la fiche). Montre, il ne s'ecrit que si on le choisit.
    metier: Option<droit::emplois::CodeEmploi>,
    /// LA FIN D'UN CONTRAT AUX CACHETS OU A L'HEURE, quand sa case est dans la rupture (`Champ::Fin` a la place
    /// « Imprévu… ») et que la carte ne la dit pas (`avec_la_fin_de_la_rupture`).
    fin: Option<Jour>,
    /// L'INDEMNITE DE FIN DE CONTRAT, due, quand sa case est ouverte et que la carte ne dit pas non
    /// (`avec_la_precarite`) : sa case ne s'ouvre que pour un CDD dont la nature et le motif de la rupture la laissent due
    /// (`droit::permanents::precarite_due`, L1243-8 et L1243-10), et le solde de tout compte la paie tant que la carte ne
    /// dit pas non (`engagement::solde`). La case se montre cochee ; decochee, elle s'ecrit non.
    precarite_due: Option<bool>,
    /// LE SALAIRE RECONSTITUE DE L'INDEMNITE SPECIALE (L1226-16), quand sa case est ouverte et que la carte ne le dit pas
    /// (`avec_le_salaire_reconstitue`) : celui que le moteur propose et prend pour elle vide
    /// (`engagement::solde::salaire_reconstitue_propose`, le salaire mensuel du contrat).
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    salaire_reconstitue: Option<MontantUnitaire>,
    /// CE QU'UNE LIGNE NEUVE DE CHAQUE RUBRIQUE PREND, sous son code (`lignes_preremplies`) : une ligne de cachet, le
    /// taux du cachet du mois ou du dossier ; une ligne d'heures, celui de la derniere heure du mois ou du dossier ; une
    /// ligne d'abonnement de transport, la part obligatoire.
    lignes: LignesPreremplies,
}

impl Prerempli {
    /// LA FIN QUE LE MOTEUR ECRIT OU PREND POUR LA CARTE `e`, dont les cases ouvertes sont `cases`, quand sa case est dans
    /// la rupture et que la carte ne la dit pas (`Carte::fin_que_la_rupture_prend`, la meme que `contrat.rupture.fin`) :
    /// avant qu'un motif soit dit, celle qu'il ecrira avec lui, le dernier jour joue (ecrite par
    /// `engagement::carte::Changements::appliquer`) ; un motif deja dit sans fin (une rupture ecrite avant que le motif
    /// ecrive sa fin), celle que le contrat prend (`Carte::fin_lue`) : rien ne
    /// s'ecrit de soi-meme a l'ouverture ni a un enregistrement sans changement.
    fn avec_la_fin_de_la_rupture(self, e: &SaisieCarte, cases: &[engagement::carte::CaseOuverte]) -> Prerempli {
        use engagement::carte::PlaceDeLaCase;
        use engagement::saisie::Champ;
        let dans_la_rupture = cases.iter().any(|c| c.cle == Champ::Fin && c.place == PlaceDeLaCase::Imprevu);
        if !dans_la_rupture || e.fin.is_some() {
            return self;
        }
        Prerempli { fin: e.fin_que_la_rupture_prend(), ..self }
    }

    /// L'INDEMNITE DE FIN DE CONTRAT QUE LE MOTEUR PREND POUR LA CARTE `e`, dont les cases ouvertes sont `cases` : due,
    /// quand sa case est ouverte et que la carte ne dit pas non (`precarite_due`).
    fn avec_la_precarite(self, e: &SaisieCarte, cases: &[engagement::carte::CaseOuverte]) -> Prerempli {
        use engagement::saisie::Champ;
        let ouverte = cases.iter().any(|c| c.cle == Champ::PrecariteDue);
        Prerempli { precarite_due: (ouverte && e.precarite_due != Some(false)).then_some(true), ..self }
    }

    /// LE SALAIRE RECONSTITUE QUE LE MOTEUR PREND POUR LA CARTE `e`, dont les cases ouvertes sont `cases` : celui qu'il
    /// propose, quand sa case est ouverte et vide (`salaire_reconstitue`).
    fn avec_le_salaire_reconstitue(self, e: &SaisieCarte, cases: &[engagement::carte::CaseOuverte]) -> Prerempli {
        use engagement::saisie::Champ;
        let ouverte = cases.iter().any(|c| c.cle == Champ::SalaireReconstitue);
        let propose = if ouverte && e.salaire_reconstitue.is_none() { engagement::solde::salaire_reconstitue_propose(e) } else { None };
        Prerempli { salaire_reconstitue: propose, ..self }
    }
}

/// Ce qu'une ligne neuve de chaque rubrique prend, sous son code (`Prerempli::lignes`).
pub(crate) type LignesPreremplies = BTreeMap<droit::catalogue::CodeDeRubrique, LignePreremplie>;

/// Ce qu'une ligne neuve d'une rubrique prend (`Prerempli::lignes`), sous la cle de la ligne : son taux (une ligne de
/// cachet ou d'heures de travail), ou son pourcentage (`taux_majoration` : celui que la convention fixe, seul, au metier de la carte,
/// `pourcentages_du_metier`). Chacun ne s'ecrit que dit.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct LignePreremplie {
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", skip_serializing_if = "Option::is_none")]
    taux: Option<MontantUnitaire>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", skip_serializing_if = "Option::is_none")]
    taux_majoration: Option<socle::grandeurs::Taux>,
}

/// CE QU'UNE LIGNE NEUVE PREND SUR LA CARTE `e` D'UN METIER `code` (au mois `mois`) : en plus de ce que le mois
/// pre-remplit (`lignes`), le pourcentage que la convention du contrat fixe seul a une rubrique pour ce metier, dans
/// chaque annexe que son aide lit (`engagement::minima::CeQueFixeAuMetier::pourcentages_proposes`), lue comme l'aide la
/// lit (`crate::convention_du_metier::de_la_carte` : son salarie et son spectacle). Il remplit la case d'une ligne neuve,
/// qui se change. Une carte sans metier, ou un metier pour qui elle n'en fixe pas un seul : rien de plus.
fn avec_les_pourcentages(ctx: &Contexte, lignes: &LignesPreremplies, e: &SaisieCarte, code: Option<&droit::emplois::CodeEmploi>, mois: Mois) -> R<LignesPreremplies> {
    let Some(code) = code else { return Ok(lignes.clone()) };
    let Some(f) = crate::convention_du_metier::de_la_carte(ctx, code, e.niveau.as_ref(), mois, e.salarie.as_ref(), e.spectacle.as_ref())? else { return Ok(lignes.clone()) };
    let mut out = lignes.clone();
    // Une copie prend le pourcentage de son originale (`droit::catalogue::Rubrique::regle`).
    let cat = ctx.lu.catalogues()?.au(&mois.premier_jour())?;
    for (regle, taux) in f.pourcentages_proposes() {
        for r in cat.iter().filter(|r| r.regle() == regle) {
            out.entry(r.code.clone()).or_default().taux_majoration = Some(taux);
        }
    }
    Ok(out)
}

/// `avec_les_pourcentages`, qui ne ferme rien : ce qui ne se lit pas va a `fautes` (`ou_vide`), et la ligne neuve prend
/// ce que le mois pre-remplit.
fn lignes_du_metier(ctx: &Contexte, lignes: LignesPreremplies, e: &SaisieCarte, code: Option<&droit::emplois::CodeEmploi>, mois: Mois, fautes: &mut Vec<String>) -> LignesPreremplies {
    match avec_les_pourcentages(ctx, &lignes, e, code, mois) {
        Ok(l) => l,
        Err(e) => {
            fautes.push(e.phrase);
            lignes
        }
    }
}

/// LE TAUX D'UNE LIGNE DE CACHET NEUVE, un pre-remplissage : celui du dernier cachet du mois `data`, sinon le dernier
/// taux saisi du dossier (`dernier_taux`) ; rien quand aucun cachet n'en dit (regle 1 : aucun texte ne fixe un taux de
/// cachet, la compagnie saisit le sien). Chaque rubrique de cachet du catalogue de la compagnie le prend. Un mois du
/// dossier qui ne se lit pas fait la faute de chaque carte (`CarteRendue::faute`, par `Prerempli`), pas de l'apercu. Et
/// la part d'une ligne d'abonnement de transport neuve : la prise en charge obligatoire (C. trav. R. 3261-1). Et le taux
/// d'une ligne d'heures de travail neuve, de la meme facon : celui de la derniere heure du mois, sinon du dossier
/// (`dernier_taux_horaire`) ; rien quand aucune n'en dit.
pub(crate) fn lignes_preremplies(ctx: &Contexte, data: &VueDuMois) -> R<LignesPreremplies> {
    // L'abonnement de transport, et chacune de ses copies, propose la prise en charge obligatoire
    // (`engagement::PART_OBLIGATOIRE_DE_L_ABONNEMENT`).
    let cat = ctx.lu.catalogues()?.au(&data.mois.premier_jour())?;
    let mut out: LignesPreremplies = cat
        .iter()
        .filter(|r| r.regle() == engagement::ABONNEMENT_TRANSPORT)
        .map(|r| (r.code.clone(), LignePreremplie { taux: None, taux_majoration: Some(engagement::PART_OBLIGATOIRE_DE_L_ABONNEMENT) }))
        .collect();
    let taux = match engagement::stock::taux_du_mois(ctx, data)? {
        Some(t) => Some(t),
        None => engagement::stock::dernier_taux(ctx)?,
    };
    if let Some(taux) = taux {
        out.extend(cat.iter().filter(|r| r.unite == droit::catalogue::Unite::Cachet).map(|r| (r.code.clone(), LignePreremplie { taux: Some(taux), taux_majoration: None })));
    }
    // L'heure de travail, et chacune de ses copies : un mois du dossier qui ne se lit pas ne lui laisse que sa case
    // vide, et ne retire rien au cachet ni a l'abonnement (le mois qui ne se lit pas se dit la ou il se regarde).
    if let Some(t) = socle::echec::de_cote(engagement::stock::dernier_taux_horaire(ctx, data))?.flatten() {
        out.extend(cat.iter().filter(|r| r.regle() == droit::catalogue::HEURE).map(|r| (r.code.clone(), LignePreremplie { taux: Some(t), taux_majoration: None })));
    }
    Ok(out)
}

/// CE QU'UNE LIGNE NEUVE DE LA RUBRIQUE `code` PREND SUR LA CARTE `c` DE `mois` (`engagement::carte::LignesNeuves` :
/// « + une ligne », une ligne qui change de rubrique) : la ligne neuve de sa rubrique (`LigneDonnee::neuve`), et dans ses
/// cases ce que la carte en montre (`Prerempli::lignes` : le taux du cachet du mois valide, le pourcentage que la
/// convention fixe a son metier, celui de la carte, sinon celui de la fiche de son salarie), lu comme l'ecran le lit. Un
/// pre-remplissage ne refuse jamais l'ecriture : ce qui ne se lit pas laisse sa case vide, et la carte rendue dit
/// pourquoi ; le disque qui refuse remonte (`socle::echec::de_cote`).
pub(crate) fn ligne_neuve(ctx: &Contexte, mois: Mois, c: &SaisieCarte, code: &droit::catalogue::CodeDeRubrique) -> R<engagement::ligne::LigneDonnee> {
    let mut l = engagement::ligne::LigneDonnee::neuve(&ctx.lu.catalogues()?.rubrique_a_saisir(code, &mois.premier_jour())?)?;
    let preremplies = socle::echec::de_cote((|| -> R<LignesPreremplies> {
        let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
        let vue = match stock.vue_du_mois(mois)? {
            Some(v) => v,
            None => engagement::stock::squelette(ctx, mois)?,
        };
        let metier = match &c.metier {
            Some(m) => Some(m.clone()),
            None => metier_propose(c, fiche_de_la_carte(ctx, c))?,
        };
        avec_les_pourcentages(ctx, &lignes_preremplies(ctx, &vue)?, c, metier.as_ref(), mois)
    })())?;
    if let Some(p) = preremplies.as_ref().and_then(|x| x.get(code)) {
        if let (Some(t), Some(_)) = (p.taux, &l.taux) {
            l.taux = Some(Some(t));
        }
        if let (Some(t), Some(_)) = (p.taux_majoration, &l.taux_majoration) {
            l.taux_majoration = Some(Some(t));
        }
    }
    Ok(l)
}

/// LES BORNES ET LES JOURS DU CONTRAT, tels qu'ils se lisent une fois, sous les lignes de la carte (`contrat_dit`) :
/// « Du 04/12/2026 au 05/12/2026 · 2 jours travaillés ». Ce sont les cases que la carte rend sans les faire saisir
/// (`PlaceDeLaCase::Rendue` : le debut, la fin, les jours travailles), lues la et nulle part ailleurs. Un contrat sans
/// fin se dit par son debut, et `sans_terme` (un contrat paye au mois) le dit ; `jours` : ceux que la DSN declare, quand
/// la paie les connait.
fn bornes_dites(debut: Jour, fin: Option<Jour>, sans_terme: bool, jours: Option<Jours>) -> String {
    let mut t = match fin {
        Some(f) => format!("Du {} au {}", debut.jj_mm_aaaa(), f.jj_mm_aaaa()),
        None if sans_terme => format!("Du {}, sans terme", debut.jj_mm_aaaa()),
        None => format!("Du {}", debut.jj_mm_aaaa()),
    };
    if let Some(j) = jours {
        let mot = if j > Jours::de_dates(1) { "jours travaillés" } else { "jour travaillé" };
        t.push_str(&format!(" · {} {}", socle::texte::virgule(j), mot));
    }
    t
}

/// LE METIER QUE PROPOSE LA CASE « Métier » D'UNE CARTE (`Prerempli::metier`), le seul : aucun quand la carte en choisit
/// un (le metier appartient a l'engagement) ; sinon celui que nomme l'emploi qu'elle a ecrit avec son libelle a sa
/// validation (`SaisieCarte::emploi_affichage`), ou a defaut celui de `fiche`, celle de son salarie : la paie donne celle
/// qu'elle a lue (`Paie::salarie`), la case et sa ligne neuve celle du jour (`fiche_de_la_carte`). Seulement s'il a de quoi
/// etre paye : un statut, artiste ou technicien, dit avec lui, sans quoi la paie le refuse (`engagement::calcul::statut_de`)
/// et la carte ne le propose pas. La case, sa ligne neuve et sa paie le lisent ici.
fn metier_propose(c: &SaisieCarte, fiche: Option<&droit::fiche::FicheSalarie>) -> R<Option<droit::emplois::CodeEmploi>> {
    if c.metier.is_some() {
        return Ok(None);
    }
    let (code, statut) = match (&c.emploi_affichage, &c.emploi) {
        (Some(_), Some(e)) => (e.code_emploi_ft.as_ref(), e.statut),
        (Some(_), None) => return Ok(None),
        (None, _) => match fiche {
            Some(f) => (f.code_emploi_ft.dite(), f.statut.dite().copied()),
            None => return Ok(None),
        },
    };
    match (code, statut) {
        (Some(code), Some(_)) => droit::emplois::CodeEmploi::du_code_declare(code),
        _ => Ok(None),
    }
}

/// La fiche du jour du salarie que la carte `c` nomme ; aucune s'il n'est pas nomme.
fn fiche_de_la_carte<'a>(ctx: &'a Contexte, c: &SaisieCarte) -> Option<&'a droit::fiche::FicheSalarie> {
    c.salarie.as_ref().and_then(|s| ctx.salaries.get(s))
}

/// L'EMPLOI QU'UNE CARTE A ECRIT A SA VALIDATION S'EN VA AVEC CE QUI LE DECIDAIT (`engagement::etats`, l'emploi montre) :
/// `avant`, la carte telle qu'elle etait avant les changements ; `b`, telle qu'elle s'ecrit. Un metier ou un niveau
/// choisi ou change, ou un autre salarie, retire l'emploi ecrit avec son libelle, si la charge ne l'a pas change
/// elle-meme : la carte relit la fiche de son salarie, et sa prochaine validation ecrit l'emploi qu'elle montre alors.
/// Le niveau d'une carte sans metier decide de la PCS-ESE et des statuts que sa case montre
/// (`engagement::emploi_de_la_carte`). Une carte importee garde l'emploi de son bulletin.
fn sans_l_emploi_d_avant(avant: &SaisieCarte, b: &mut Brouillon, qui: &str) -> R<()> {
    let mut c = b.en_carte();
    let autre = c.metier != avant.metier || c.salarie != avant.salarie || c.niveau != avant.niveau;
    if c.importe == Some(true) || !autre || avant.emploi_affichage.is_none() || c.emploi != avant.emploi || c.emploi_affichage != avant.emploi_affichage {
        return Ok(());
    }
    c.emploi = None;
    c.emploi_affichage = None;
    *b = Brouillon::de_la_carte(&c, qui)?;
    Ok(())
}

/// CE QUE LE MOTEUR SAIT D'UN ENGAGEMENT ET QUE SA CARTE LIT (`carte_rendue`), chaque chose telle qu'elle se lit : une qui
/// ne se lit pas fait la `faute` de sa carte, et d'elle seule.
struct CeQueLeMoteurSait<'a> {
    contrat: R<ContratAppelle>,
    rupture: &'a R<Option<Rupture>>,
    /// La modalite du temps de travail d'un contrat paye au mois, qui ouvre ses heures en plus
    /// (`FaitQuiOuvre::{TempsPlein, TempsPartiel}`) ; `None` pour un autre.
    temps: R<Option<droit::natures::ModaliteDuTempsDeTravail>>,
    /// Son pre-remplissage, chaque case le sien : un qui ne se lit pas laisse sa case vide (`ou_vide`).
    prerempli: Prerempli,
    /// Pourquoi une case ne se pre-remplit pas : la `faute` de la carte le dit, et aucune case ne se ferme pour lui.
    ne_se_preremplit: Vec<String>,
    /// La paie que la carte calcule ; `None` : elle ne se calcule pas (elle est a completer).
    paie: Option<&'a Paie>,
}

/// UN PRE-REMPLISSAGE QUI NE SE LIT PAS LAISSE SA CASE VIDE, et rien d'autre ne bouge : sa raison va a `fautes`
/// (`CeQueLeMoteurSait::ne_se_preremplit`, que la carte dit dans sa `faute`).
fn ou_vide<T>(r: R<Option<T>>, fautes: &mut Vec<String>) -> Option<T> {
    match r {
        Ok(v) => v,
        Err(e) => {
            fautes.push(e.phrase);
            None
        }
    }
}

/// Ce qu'une ligne neuve prend, pour une carte (`ou_vide`) : rien quand il ne se lit pas, et sa raison va a `fautes`.
fn lignes_ou_vide(lignes: &R<LignesPreremplies>, fautes: &mut Vec<String>) -> LignesPreremplies {
    match lignes {
        Ok(l) => l.clone(),
        Err(e) => {
            fautes.push(e.phrase.clone());
            BTreeMap::new()
        }
    }
}

/// POURQUOI UNE CARTE EN SAISIE QUI NOMME SON SALARIE N'A PAS REPRIS CE QU'ELLE PRENDRAIT DE SON DERNIER CONTRAT, quand
/// il ne se lit pas, par la meme lecture que celle d'`enregistrer_saisie` (qui n'ecrit alors rien et ne refuse rien) : le
/// contrat (`engagement::carte::dernier_contrat`) ou son metier (`metier_de`) illisibles, la carte n'en reprend rien (ni
/// metier, ni niveau, ni rubrique, qui ne valent qu'avec son metier) ; ses lignes illisibles (`rubriques_du_contrat`),
/// la carte n'en reprend pas la rubrique de sa premiere ligne. Cela ne se dit que la ou la carte l'aurait repris : le
/// metier, sur une carte de CDDU qui n'en dit pas ; la rubrique, sur une carte qui n'est pas au mois et qui n'a pas plus
/// d'une ligne (celle qui est nee), et du meme metier que le contrat (`rubrique_de_la_premiere_ligne`). La carte le dit
/// dans sa `faute`. Le dernier contrat se cherche sans l'engagement de la carte elle-meme (son adresse, `id`), comme a
/// l'ecriture.
fn dernier_contrat_illisible(ctx: &Contexte, mois: Mois, id: &AdresseDeLaCarte, e: &SaisieCarte, fautes: &mut Vec<String>) -> R<()> {
    let (Some(s), Some(n), false) = (&e.salarie, e.nature, e.est_validee()) else { return Ok(()) };
    let sans_metier = n == NatureDeContrat::CdduSpectacle && e.metier.is_none();
    let une_ligne_au_plus = !n.proprietes()?.mensuelle() && e.lignes.as_ref().is_none_or(|l| l.len() <= 1);
    if !(sans_metier || une_ligne_au_plus) {
        return Ok(());
    }
    // La carte rendue est sur l'ecran de `mois`, a son adresse (`engagement::stock::Stock::a_l_adresse`).
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let soi = stock.a_l_adresse(mois, id)?;
    let lu = engagement::carte::dernier_contrat(&stock, s, Some(&soi)).and_then(|o| match o {
        Some(o) => {
            let metier = engagement::carte::metier_de(&o)?;
            Ok(Some((o, metier)))
        }
        None => Ok(None),
    });
    let o = match socle::echec::ou_son_refus(lu)? {
        Ok(o) => o,
        Err(m) => {
            fautes.push(format!("Le dernier contrat du salarié ne se lit pas, la carte n'en reprend rien : {}", m.phrase));
            return Ok(());
        }
    };
    if let (Some((o, metier)), true) = (o, une_ligne_au_plus) {
        if metier.as_ref() != e.metier.as_ref() {
            return Ok(());
        }
        if let Err(m) = socle::echec::ou_son_refus(engagement::carte::rubriques_du_contrat(&o, &ctx.lu.catalogues))? {
            fautes.push(format!("Les lignes du dernier contrat ne se lisent pas, la carte n'en reprend pas la rubrique : {}", m.phrase));
        }
    }
    Ok(())
}

/// LA CARTE RENDUE DE LA SAISIE DE RANG `rang` PARMI LES CARTES `cartes` DE L'ECRAN DE `mois` (`CarteRendue`). Ses cases
/// se lisent des faits ; un fait qui ne se lit pas ne laisse que les cases de toute carte, et le dit (`faute`), avec ce
/// qui ne se pre-remplit pas. Le disque qui refuse en lisant ses lignes remonte (`lignes_rendues`).
fn carte_rendue(ctx: &Contexte, cartes: &[SaisieCarte], rang: RangDansLeMois, mois: Mois, sait: CeQueLeMoteurSait) -> R<CarteRendue> {
    let e = rang.dans(cartes).ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une carte de l'écran n'est pas dans son mois.")))?;
    let Some(n) = e.nature else {
        return Ok(CarteRendue { cases: Vec::new(), gestes_des_lignes: GestesDesLignes { ajouter: None, retirer: Vec::new() }, avance: None, avance_ouverte: false, choix: BTreeMap::new(), prerempli: Prerempli::default(), fin_ouverte: false, lignes: Vec::new(), d_une_fiche: Vec::new(), faute: None });
    };
    let CeQueLeMoteurSait { contrat, rupture, temps, prerempli, mut ne_se_preremplit, paie } = sait;
    // Des lignes qui ne se rendent pas ne ferment pas la carte : elle le dit (`faute`), ses lignes restent leurs cases.
    // Chacune rend toujours les cases qu'elle demande, a son pied (`lignes_qui_demandent`).
    let lignes = match lignes_rendues(ctx, cartes, rang, mois, paie, None)? {
        Ok(l) => l,
        Err(faute) => {
            let (lignes, fautes) = lignes_qui_demandent(&ctx.lu, e, mois, faute)?;
            ne_se_preremplit.extend(fautes);
            lignes
        }
    };
    // De meme, une case d'une autre fiche qui ne se lit pas ne se montre pas, et la carte le dit.
    let d_une_fiche = match cases_des_fiches(ctx, e) {
        Ok(c) => c,
        Err(m) => {
            ne_se_preremplit.push(m.phrase);
            Vec::new()
        }
    };
    // Le metier de la carte, sinon celui que la paie applique : son niveau est peut-etre a dire. Des niveaux qui ne se
    // lisent pas (le metier, le salarie, le spectacle) ne ferment pas la carte : la case ne s'ouvre pas, et elle le dit.
    let metier = e.metier.clone().or_else(|| prerempli.metier.clone());
    let niveaux = match niveaux_de_la_carte(ctx, e, n, mois, metier.as_ref()) {
        Ok(n) => n,
        Err(m) => {
            ne_se_preremplit.push(format!("{} : {}", engagement::carte::libelle(engagement::saisie::Champ::Niveau), m.phrase));
            Vec::new()
        }
    };
    // La case du metier, sa liste et ce qui y est choisi (`case_du_metier`). Une fiche qui ne se lit pas ne ferme pas la
    // carte : la case offre la liste de l'ecran du mois.
    let metiers = match case_du_metier(ctx, e, prerempli.metier.as_ref()) {
        Ok(m) => Some(m),
        Err(m) => {
            ne_se_preremplit.push(format!("{} : {}", engagement::carte::libelle(engagement::saisie::Champ::Metier), m.phrase));
            None
        }
    };
    let dite = |avant: Option<String>| -> Option<String> {
        let toutes: Vec<String> = avant.into_iter().chain(ne_se_preremplit.iter().cloned()).collect();
        (!toutes.is_empty()).then(|| toutes.join(" "))
    };
    let titre = |cases: &[engagement::carte::CaseOuverte]| engagement::carte::titre_de_l_avance(cases.iter().map(|c| (c.cle, c.place)));
    let avec_les_metiers = |choix: ChoixDeLaCarte| {
        let mut choix: BTreeMap<&'static str, ChoixDeLaCase> = choix.into_iter().map(|(k, l)| (k, ChoixDeLaCase::Liste(l))).collect();
        if let Some(m) = metiers.clone() {
            choix.insert(engagement::saisie::Champ::Metier.nom(), m);
        }
        choix
    };
    Ok(match carte_lue(ctx, e, n, niveaux, contrat, rupture, temps) {
        Ok((cases, choix)) => CarteRendue {
            avance: titre(&cases),
            avance_ouverte: avance_ouverte(&cases, e),
            prerempli: prerempli.avec_la_fin_de_la_rupture(e, &cases).avec_la_precarite(e, &cases).avec_le_salaire_reconstitue(e, &cases),
            fin_ouverte: engagement::carte::CarteValide::fin_ouverte(n, &cases, e),
            cases,
            gestes_des_lignes: gestes_des_lignes(e),
            choix: avec_les_metiers(choix),
            lignes,
            d_une_fiche,
            faute: dite(None),
        },
        Err(faute) => {
            let cases = engagement::carte::CarteValide::cases_de_la_saisie(n, e)?;
            let prerempli = prerempli.avec_la_precarite(e, &cases).avec_le_salaire_reconstitue(e, &cases);
            CarteRendue {
                avance: titre(&cases),
                avance_ouverte: avance_ouverte(&cases, e),
                cases,
                gestes_des_lignes: gestes_des_lignes(e),
                choix: avec_les_metiers(BTreeMap::new()),
                prerempli,
                fin_ouverte: false,
                lignes,
                d_une_fiche,
                faute: dite(Some(faute.phrase)),
            }
        }
    })
}

/// Les choix des cases d'une carte qui dependent d'elle, sous la cle de leur case.
type ChoixDeLaCarte = BTreeMap<&'static str, Vec<crate::ouverture::Choix>>;

/// CE QU'OFFRE UNE CASE D'UNE CARTE QUI SE CHOISIT : une liste courte, ses choix (`Liste`) ; une liste longue, son nom et
/// ce qui y est choisi (`ALaListe`), ses choix se lisant par la route `liste` quand on l'ouvre (AGENTS, « On ne charge
/// que ce qu'on ouvre ») ; la partie des rangees d'une case, qui se choisit dans une liste longue, son nom et ce que chaque
/// rangee y a choisi (`DesRangees`).
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum ChoixDeLaCase {
    Liste(Vec<crate::ouverture::Choix>),
    ALaListe(crate::liste::CaseALaListe),
    DesRangees(crate::liste::RangeesALaListe),
}

/// LA CASE « Métier » DE LA CARTE `e` : la liste ou il se choisit, au feminin a une salariee, quand la fiche de son
/// salarie dit son sexe feminin (`droit::fiche::FicheSalarie::sexe` ; Leandre, 29/11/2026 : « C'est un homme Loïe ? »),
/// et ce qui y est choisi : son metier, sinon celui que la paie applique (`prerempli`), sous son libelle
/// (`emplois::CodeEmploi::metier_tel_que_choisi` : le metier cree que l'engagement garde, sous le libelle de sa ligne,
/// meme renomme ou retire de la liste depuis).
fn case_du_metier(ctx: &Contexte, e: &SaisieCarte, prerempli: Option<&droit::emplois::CodeEmploi>) -> R<ChoixDeLaCase> {
    let feminin = match e.salarie.as_ref() {
        Some(s) => ctx.fiche_de(s)?.sexe() == Some(droit::fiche::Sexe::Feminin),
        None => false,
    };
    let choisi = match e.metier.as_ref().or(prerempli) {
        Some(code) => {
            let m = code.metier_tel_que_choisi(e.metier_cree.as_ref(), &ctx.lu)?;
            Some(crate::ouverture::Choix::de(code, if feminin { m.feminin() } else { m.libelle() }))
        }
        None => None,
    };
    Ok(ChoixDeLaCase::ALaListe(crate::liste::CaseALaListe { liste: crate::liste::ListeLongue::Metiers { feminin }, choisi }))
}

/// Les niveaux que la carte `e` du mois `mois` peut dire pour son metier `metier`, lu tel que l'engagement l'a choisi
/// (`CodeEmploi::metier_tel_que_choisi`, la ligne que sa vue porte), comme l'aide de ses lignes lit la convention :
/// celle de son salarie et de son spectacle, pour sa nature `n` (`engagement::minima::niveaux_a_dire`).
fn niveaux_de_la_carte(ctx: &Contexte, e: &SaisieCarte, n: NatureDeContrat, mois: Mois, metier: Option<&droit::emplois::CodeEmploi>) -> R<Vec<(droit::minima::CleDeGrille, String)>> {
    let Some(code) = metier else { return Ok(Vec::new()) };
    let metier = code.metier_tel_que_choisi(e.metier_cree.as_ref(), &ctx.lu)?;
    let salarie = e.salarie.as_ref().map(|s| ctx.fiche_de(s)).transpose()?;
    let spectacle = e.spectacle.as_ref().map(|s| engagement::fiche_du_spectacle(ctx, s)).transpose()?;
    engagement::minima::niveaux_a_dire(ctx, &metier, n, mois, salarie.as_ref().map(|s| (spectacle.as_ref(), &s.champs)))
}

/// Les cases ouvertes de la carte `e` de nature `n`, lues des faits que le moteur sait d'elle
/// (`engagement::carte::FaitQuiOuvre`) : la configuration (ses etablissements), ce que son contrat ecrit appelle, sa fin
/// ce mois (`rupture`), son motif et son preavis, sa duree du travail, son metier ecrit, son origine (une paie
/// importee), les niveaux que son metier peut dire (`niveaux`, `niveaux_de_la_carte`) ; et les choix qui dependent
/// d'elle.
fn carte_lue(
    ctx: &Contexte,
    e: &SaisieCarte,
    n: droit::natures::NatureDeContrat,
    niveaux: Vec<(droit::minima::CleDeGrille, String)>,
    contrat: R<ContratAppelle>,
    rupture: &R<Option<Rupture>>,
    temps: R<Option<droit::natures::ModaliteDuTempsDeTravail>>,
) -> R<(Vec<engagement::carte::CaseOuverte>, ChoixDeLaCarte)> {
    use engagement::carte::FaitQuiOuvre as F;
    let nat = n.proprietes()?;
    let rupture = rupture.as_ref().map_err(Clone::clone)?.as_ref();
    let contrat = contrat?;
    let temps = temps?;
    let fin_ce_mois = rupture.is_some();
    let faits = droit::permanents::faits_de_rupture(&nat, e.motif_rupture)?;
    let plusieurs = crate::ouverture::choix_d_etablissement(ctx)?.is_some();
    let non_effectue = match &e.preavis {
        Some(p) => declarations::fctu::preavis_non_effectue(p.genre)?,
        None => false,
    };
    // Le temps partiel (modalite 20) dit des heures complementaires (L. 3123-20) ; les autres modalites, des heures
    // supplementaires, comme le calcul les lit (`engagement::heures_en_plus::lignes`).
    use droit::natures::ModaliteDuTempsDeTravail::TempsPartiel;
    let plein = temps.is_some_and(|m| m != TempsPartiel);
    let partiel = temps == Some(TempsPartiel);
    let par_semaine = plein && engagement::heures_en_plus::decomptees_par_semaine(ctx)?;
    let vrai = |f: F| -> R<bool> {
        Ok(match f {
            F::PlusieursEtablissements => plusieurs,
            F::ContratEcrit => contrat.ecrit,
            F::ModelesAuChoix => contrat.modeles,
            F::NumeroADire => contrat.numero,
            F::FinCeMois => fin_ce_mois,
            F::MotifAvantTerme => fin_ce_mois && e.motif_rupture.is_some_and(|m| Some(m) != nat.motif_rupture_par_defaut()),
            F::DuMotif(fait) => fin_ce_mois && faits.contains(&fait),
            F::PreavisNonEffectue => fin_ce_mois && non_effectue,
            F::TempsPlein => plein,
            F::HeuresDecompteesParSemaine => par_semaine,
            F::TempsPartiel => partiel,
            F::NiveauADire => !niveaux.is_empty(),
            F::LignesASaisir => engagement::carte::lignes_a_saisir(e),
            F::PrimesEcrites => engagement::carte::primes_ecrites(e),
            F::PeriodeDApprentissage => e.fin_d_apprentissage.is_some(),
            F::PeriodeDeProfessionnalisation => e.fin_de_professionnalisation.is_some(),
        })
    };
    let cases = engagement::carte::CarteValide::cases_ouvertes(n, &vrai)?;
    let ouverte = |c: engagement::saisie::Champ| cases.iter().any(|x| x.cle == c);
    let mut choix = BTreeMap::new();
    if let (true, Some(r)) = (ouverte(engagement::saisie::Champ::MotifRupture), rupture) {
        let vide = crate::ouverture::Choix::de("", &r.motif_vide_dit);
        let motifs = nat.motifs_rupture().iter().map(|m| crate::ouverture::Choix::de(m.code, &m.libelle).disant(m.dit.clone()));
        choix.insert(engagement::saisie::Champ::MotifRupture.nom(), std::iter::once(vide).chain(motifs).collect());
    }
    if ouverte(engagement::saisie::Champ::ModeleContrat) {
        choix.insert(engagement::saisie::Champ::ModeleContrat.nom(), crate::modeles_contrat::au_choix(ctx, n)?.iter().map(|m| m.en_choix()).collect());
    }
    if ouverte(engagement::saisie::Champ::Niveau) {
        choix.insert(engagement::saisie::Champ::Niveau.nom(), niveaux.iter().map(|(n, nom)| crate::ouverture::Choix::de(n.as_str(), nom)).collect());
    }
    Ok((cases, choix))
}

/// Le salarie d'une paie a l'ecran : sa cle, son nom, son prenom (celui d'usage s'il en a un).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct SalarieVu {
    cle: IdSalarie,
    nom: Option<String>,
    prenom: Option<String>,
}

/// Le spectacle d'une paie : son titre et son numero d'objet, s'il est dit.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct SpectacleVu {
    titre: String,
    numero_objet: Option<droit::fiche::NumeroObjetSpectacle>,
}

/// La nature du contrat : sa cle, son libelle, et s'il se paie au mois.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct NatureVue {
    cle: NatureDeContrat,
    libelle: String,
    mensuelle: bool,
}

/// LES CHEVRONS D'UN CONTRAT SUR PLUSIEURS MOIS : de chaque cote ou il deborde du mois, ce qu'on en lit au survol et le
/// mois voisin ou mene le clic.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Chevrons {
    avant: Option<Chevron>,
    apres: Option<Chevron>,
}

/// UN CHEVRON : ce qu'il dit, et le mois ou il mene.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Chevron {
    dit: String,
    vers: Mois,
}

/// Le contrat par rapport au mois : un contrat qui deborde n'a pas de DPAE ni de contrat imprime hors de son premier mois.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ContratVu {
    /// `None` : le versement de rappels d'un contrat fini, que le mois ne touche pas (`vue_du_versement`).
    place: Option<PlaceDuMois>,
    chevrons: Chevrons,
    depuis: Mois,
    jusqu_a: Mois,
    /// La periode de paie du contrat dans le mois.
    periode: socle::date::Periode,
    rupture: FinDuContrat,
}

/// Une case qu'une ligne de frais appelle : le rang de la ligne dans la saisie, la case, ce qu'elle dit, son aide et sa
/// reference (`engagement::ligne::AideCitee`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct CaseDeFrais {
    ligne: engagement::ligne::RangDeLigne,
    case: engagement::CaseCochee,
    libelle: &'static str,
    aide: Option<engagement::ligne::AideCitee>,
}

/// CE QUE DISENT D'ELLES-MEMES LES MENTIONS ET LES MAJORATIONS D'HEURES DE LA CARTE `e` de `mois` (`AideDeLigne`), ce que
/// la convention en dit etant l'aide de leur rubrique (route `convention-du-metier`) : une mention ne paie rien ; une
/// majoration dit d'ou vient son taux horaire (la ligne d'heures qu'elle majore, deja payee) et ce que le bulletin en dit
/// (C. trav. R. 3243-1, 5°), ou ce qui lui manque.
fn aides_des_mentions_et_des_majorations(catalogues: &droit::catalogue::Catalogues, e: &SaisieCarte, mois: Mois) -> R<Vec<AideDeLigne>> {
    use engagement::ligne::RangDeLigne;
    let toutes: Vec<LignePaie> = e.lignes.iter().flatten().cloned().collect();
    let mut out = Vec::new();
    if !toutes.iter().any(|l| matches!(l, LignePaie::Mention(_) | LignePaie::MajorationDHeures(_))) {
        return Ok(out);
    }
    let heures = engagement::ligne::lignes_d_heures(catalogues, &toutes, &mois.dernier_jour())?;
    for (rang, l) in RangDeLigne::de_chacun(&toutes) {
        let aide = match l {
            LignePaie::Mention(_) => "Ces heures sont déjà payées par la ligne d'heures.".to_string(),
            LignePaie::MajorationDHeures(m) => {
                let r = catalogues.rubrique(l.rubrique(), &l.jour_de_sa_rubrique(mois))?;
                match (engagement::ligne::ligne_majoree(&heures, m.majore), m.quantite, m.taux_majoration) {
                    (Ok((h, taux)), q, p) => {
                        let au_bulletin = match (q, p) {
                            (Some(q), Some(p)) => format!(
                                " Le bulletin dit : {}, {} h à {} × {} %.",
                                r.libelle,
                                q.au_centieme().dit(),
                                socle::texte::euros_du_taux(taux),
                                socle::texte::virgule(socle::grandeurs::sans_zero(p))
                            ),
                            _ => String::new(),
                        };
                        format!("Les {} sont le taux de la ligne « {} », déjà payée.{}", socle::texte::euros_du_taux(taux), h.libelle, au_bulletin)
                    }
                    (Err(phrase), _, _) => {
                        let mut c = phrase.chars();
                        let tete: String = c.next().into_iter().flat_map(char::to_uppercase).collect();
                        format!("{}{}", tete, c.as_str())
                    }
                }
            }
            _ => continue,
        };
        out.push(AideDeLigne { ligne: rang, aide: engagement::ligne::Aide::de(aide) });
    }
    Ok(out)
}

/// L'AIDE D'UNE LIGNE DE LA CARTE, a son rang (`ligne`) : ce qu'elle dit d'elle-meme pour la remplir, sous son « i »,
/// puis, dessous, sa reference quand elle en a une (`engagement::ligne::Aide`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct AideDeLigne {
    ligne: engagement::ligne::RangDeLigne,
    #[serde(flatten)]
    aide: engagement::ligne::Aide,
}

/// Une ligne de la remuneration, telle que la paie la calcule.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct LigneVue {
    rubrique: droit::catalogue::CodeDeRubrique,
    designation: String,
    /// Sa quantite (la base d'une ligne en pourcentage) et son taux, dans l'unite de sa rubrique, en texte.
    #[serde(serialize_with = "engagement::ligne::en_texte::quantite")]
    quantite: engagement::ligne::PaiementDeLigne,
    #[serde(serialize_with = "engagement::ligne::en_texte::taux")]
    taux: engagement::ligne::TauxDeLigne,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    montant: Montant,
}

/// L'emploi du salarie, tel que sa fiche le dit.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct EmploiVu {
    libelle: Option<String>,
    code_emploi_ft: Option<droit::fiche::CodeEmploiFt>,
    statut: Option<droit::fiche::Statut>,
    cadre: bool,
}

/// UN AVIS DE LA PAIE TEL QUE LA CARTE LE MONTRE (`engagement::Avis`) : sa phrase, en mots, et a cote d'elle chaque
/// texte qu'elle renvoie a lire (`lire`), tel que l'avis l'a garde quand il s'est fabrique
/// (`droit::source::TexteALire`, comme l'aide d'une ligne montre ses passages) : le texte d'une convention, ou chaque
/// passage qu'elle cite. Rien ne se relit : la vue d'un avis ne refuse jamais.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct AvisVu {
    texte: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    lire: Vec<droit::source::TexteALire>,
}

impl AvisVu {
    /// Une phrase que la vue ajoute, sans lien.
    pub(crate) fn phrase(texte: String) -> AvisVu {
        AvisVu { texte, lire: Vec::new() }
    }

    pub(crate) fn de(a: &engagement::Avis) -> AvisVu {
        AvisVu { texte: a.texte.clone(), lire: a.liens.clone() }
    }

    /// L'avis en encart de cet etat, ses textes a lire avec lui.
    pub(crate) fn en_encart(&self, etat: socle::ecran::EtatDEcran) -> crate::Encart {
        crate::Encart::de(etat, "", self.texte.clone()).lisant(self.lire.clone())
    }

    /// Sa phrase seule, pour une ligne de `moteur route --texte`.
    pub(crate) fn texte(&self) -> &str {
        &self.texte
    }
}

/// UNE PAIE POUR L'ECRAN (`apercu`, `ajuster`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct VuePaie {
    /// Les cases que sa carte ouvre, et leur place (`carte_rendue`).
    carte: CarteRendue,
    contrat_dit: String,
    /// Son survol, quand le contrat a son numéro.
    #[serde(skip_serializing_if = "Option::is_none")]
    contrat_survol: Option<&'static str>,
    /// Ce que la carte validee dit de la paie : ce qu'elle paye, en bref, son bulletin.
    paye_dit: String,
    bulletin_dit: Option<String>,
    numero_bulletin: Option<engagement::numeros::NumeroDeBulletin>,
    numero_contrat: Option<engagement::numeros::NumeroContrat>,
    salarie: SalarieVu,
    /// UN PERMANENT N'A PAS DE SPECTACLE, et `None` est la reponse juste.
    spectacle: Option<SpectacleVu>,
    nature: NatureVue,
    /// La periode du contrat (`Engagement::contrat`).
    bornes: PeriodeOuverte,
    contrat: ContratVu,
    dates_travail: Vec<Jour>,
    /// Ce que dit sa carte validee, fermee : ses jours travailles du mois en clair, et le mois abrege.
    quand: socle::ecran::QuandDeLaCarte,
    #[serde(serialize_with = "socle::grandeurs::ecrit::entier::serialize")]
    cachets: Cachets,
    /// Le taux de la premiere ligne de cachet ; sans cachet, celui que la carte ou son mois ecrit.
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    taux_cachet: Option<MontantUnitaire>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::a_virgule::option::serialize")]
    heures: Option<Heures>,
    /// Les rubriques que sa carte propose, et celle d'une ligne neuve (`engagement::proposees`, `Propose`).
    propose: Propose,
    cases: Vec<CaseDeFrais>,
    /// Ce qu'une ligne dit d'elle-meme, son aide (`engagement::ligne::Marques::aide`) : la bulle « i » de la ligne.
    aides_de_ligne: Vec<AideDeLigne>,
    remuneration: Vec<LigneVue>,
    /// Les jours de l'engagement (ceux que la carte declare, sinon ceux du calcul) ; le lieu qu'elle ecrit.
    #[serde(serialize_with = "socle::grandeurs::ecrit::entier::serialize")]
    jours: Jours,
    lieu: Option<String>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    brut: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    net_a_payer: Montant,
    /// Le net paye, connu quand le prelevement a la source l'est (`Paie::pas`, a la validation) ; vide avant.
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    net_paye: Option<Montant>,
    /// Le nom du net paye, que la carte fermee montre au survol de son net.
    net_paye_dit: &'static str,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    net_imposable: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    cout_employeur: Montant,
    /// Ce que la carte montre sous ses cases, dans son ordre (`MontantDeLaCarte`).
    montants: Vec<MontantDeLaCarte>,
    avertissements: Vec<AvisVu>,
    informations: Vec<AvisVu>,
    emploi: EmploiVu,
    /// Le conseil que la saisie appelle (`gestes::conseils::de_saisie`).
    #[serde(skip_serializing_if = "Option::is_none")]
    conseil: Option<crate::gestes::conseils::ConseilVu>,
    /// La ligne de « Pour démarrer » qui demande les conges acquis avant le logiciel (`declarations::demarrage::conges_a_dire`).
    #[serde(skip_serializing_if = "Option::is_none")]
    a_dire: Option<[declarations::demarrage::Manque; 1]>,
    /// Ce que son salarie doit d'un trop-percu, et ce qui s'en retient ici ; et, qui baisse avant sa DSN, si l'ancien montant
    /// est deja verse (`trop_percu::de_la_carte_en_saisie`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    trop_percu: Vec<crate::trop_percu::TropPercuDeLaCarte>,
}

/// UN MONTANT QUE LA CARTE MONTRE SOUS SES CASES (`montants_de_la_carte`) : son nom, sa valeur, et la cible sous
/// laquelle il se vise (`ajuster`, sans ligne), celle que la boite qui le vise choisit d'avance ; `None` : il ne se vise
/// pas. Le premier, son net, se lit en tete.
///
/// Montant que la carte montre sous ses cases : le net en tête, le net payé quand il se connaît, le brut, le coût
/// employeur) : son nom, sa valeur, la cible sous laquelle il se vise.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct MontantDeLaCarte {
    libelle: &'static str,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    montant: Montant,
    se_vise: Option<Cible>,
}

/// Le nom du net paye : sous la carte ouverte, et au survol du net de la carte fermee. Le mot du bulletin (« MONTANT NET
/// À PAYER », `documents::bulletin`) et des exports.
const NET_PAYE: &str = "Net à payer";

/// LES MONTANTS D'UNE CARTE : son net, son net paye quand le prelevement a la source est connu (a la validation), son
/// brut et son cout employeur. Se visent ceux que la carte offre (`engagement::viser::DE_LA_CARTE`), quand elle a de
/// quoi faire varier (`la_carte_se_vise`, `engagement::viser::la_carte_se_vise`) ; le net paye jamais : il depend du
/// prelevement a la source du salarie.
fn montants_de_la_carte(net: Montant, net_paye: Option<Montant>, brut: Montant, cout: Montant, la_carte_se_vise: bool) -> Vec<MontantDeLaCarte> {
    let si = |c: Cible| (la_carte_se_vise && engagement::viser::DE_LA_CARTE.contains(&c)).then_some(c);
    let mut out = vec![MontantDeLaCarte { libelle: "Net", montant: net, se_vise: si(Cible::Net) }];
    if let Some(m) = net_paye {
        out.push(MontantDeLaCarte { libelle: NET_PAYE, montant: m, se_vise: None });
    }
    out.push(MontantDeLaCarte { libelle: "Brut", montant: brut, se_vise: si(Cible::Brut) });
    out.push(MontantDeLaCarte { libelle: "Coût employeur", montant: cout, se_vise: si(Cible::Cout) });
    out
}

/// Une paie pour l'ecran. `rang` : celui de la carte de l'engagement dans `data`, `id` : l'adresse de sa carte dans
/// l'ecran du mois ; `data` : la saisie du mois (son `taux_cachet`, ses cartes) ; `lignes` : ce qu'une ligne neuve prend
/// (`lignes_preremplies`), lu une fois pour le mois.
#[allow(clippy::too_many_arguments)]
pub(crate) fn vue_paie(ctx: &Contexte, p: &Paie, rang: RangDansLeMois, id: &AdresseDeLaCarte, data: &VueDuMois, lignes: &R<LignesPreremplies>) -> R<VuePaie> {
    let brut = rang.dans(&data.engagements).ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une paie de l'aperçu n'a pas sa carte.")))?;
    let e = &p.engagement;
    let nat = e.nat()?;
    let s = &p.salarie;
    let regles = ctx.lu.regles()?;
    let salarie = salarie_vu(s)?;
    let spectacle = spectacle_vu(p)?;
    let mois_du_contrat = e.mois_du_contrat()?;
    // Le taux du cachet, tel que le contrat l'imprime : celui de la premiere ligne a l'unite « cachet » ; sans cachet, le
    // cachet par defaut du mois, et rien quand rien n'est ecrit (regle 1 : plus de 130 EUR).
    let mut premier_cachet = None;
    for l in &e.lignes {
        if ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?.unite == droit::catalogue::Unite::Cachet {
            premier_cachet = Some(l);
            break;
        }
    }
    let taux_cachet = match premier_cachet {
        Some(l) => Some(l.taux().and_then(engagement::ligne::TauxDeLigne::par_unite).ok_or_else(|| socle::fichiers::manque("taux"))?),
        None => data.taux_cachet,
    };
    let lieu = brut.lieu.clone();
    // Le net paye : le net a payer moins le prelevement a la source que la validation a calcule ; une paie que rien n'a
    // encore validee n'en a pas (`Paie::pas`) : son net paye n'est pas encore connu.
    // Les rappels de salaire verses avec la paie y comptent (`engagement::rappel::RappelCotise`), comme au bulletin : ses
    // nets, son brut et son cout employeur.
    let net_a_payer = p.net_a_payer + engagement::rappel::RappelCotise::net_a_payer_de(&p.rappels);
    let net_imposable = p.net_imposable + engagement::rappel::RappelCotise::net_imposable_de(&p.rappels);
    let chiffres = Chiffres::de(p)?;
    // LA LIGNE DU CONTRAT, SOUS SES LIGNES DE PAIE, la seule ou la carte dit ce qu'elle a compris : ses bornes et ses
    // jours travailles (`bornes_dites`), la periode payee d'un contrat a cheval, ce que le mois paye, en total
    // (« 3 cachets + 6 h », `Paie::paye_en_bref`), son numero de contrat et son bulletin ; puis ce qu'il fait par rapport
    // au mois (en cours depuis un mois passe, se poursuit au mois suivant, son dernier mois) et ce que cela fait de ce
    // mois, et la paie decoupee en periodes elementaires (`engagement::periodes::decoupage_dit`).
    let contrat_dit = {
        let debut = e.contrat().debut();
        let mut t = bornes_dites(debut, e.contrat().fin(), nat.mensuelle(), Some(e.jours));
        if e.place_du_mois()? != PlaceDuMois::Seul {
            let payee = e.periode_payee()?;
            t.push_str(&format!(" · paie du {} au {}", payee.debut().jj_mm_aaaa(), payee.fin().jj_mm_aaaa()));
        }
        let paye = p.paye_en_bref();
        if !paye.is_empty() {
            t.push_str(&format!(" · {}", paye));
        }
        if let Some(n) = &e.numero {
            t.push_str(&format!(" · contrat {}", n));
        }
        if let (Some(n), false) = (&p.numero_bulletin, e.sans_paie()) {
            t.push_str(&format!(" · bulletin {}", n));
        }
        if let Some(a_faire) = e.fin_de_contrat_a_faire()? {
            t.push_str(&format!(" — dernier mois : {}", a_faire));
        }
        if e.contrat().fin().is_some() {
            let place = e.place_du_mois()?;
            let d_usage = !nat.mensuelle();
            if let PlaceDuMois::Dernier | PlaceDuMois::Milieu = place {
                t.push_str(&format!(" — en cours depuis {}", debut.mois_civil().libelle(Graphie::Accentuee)));
                if d_usage {
                    t.push_str(" : le contrat et la DPAE sont faits avec son premier mois, ce mois-ci n'a que son bulletin");
                }
            }
            if let PlaceDuMois::Premier | PlaceDuMois::Milieu = place {
                let suivant = e.debut_mois().mois_civil().suivant().libelle(Graphie::Accentuee);
                t.push_str(&format!(" — se poursuit en {}", suivant));
                if d_usage {
                    let planning = match (place, e.planning_connu()) {
                        (PlaceDuMois::Premier, true) => " ; le contrat imprimé couvre toutes les dates",
                        (PlaceDuMois::Premier, false) => " ; le contrat imprimé chiffre ce mois-ci et renvoie au planning pour la suite",
                        (PlaceDuMois::Seul | PlaceDuMois::Dernier | PlaceDuMois::Milieu, _) => "",
                    };
                    t.push_str(&format!(
                        " : ce mois-ci est payé maintenant, la suite le sera avec {} ; le certificat Congés Spectacles partira à la fin du contrat, pour le contrat entier{}",
                        suivant, planning
                    ));
                }
            }
        }
        if let Some(d) = engagement::periodes::decoupage_dit(p)? {
            t.push_str(&format!(" — {}", d));
        }
        if e.sans_paie() {
            t.push_str(&format!(" · {}", SANS_CACHET_DIT));
        }
        t
    };
    let trop_courte = || socle::echec::refus(socle::fichiers::trop_courte("les mois du contrat"));
    let rupture = se_rompt_ce_mois(ctx, data.mois, brut, id).and_then(|dernier_joue| rupture_de(e, brut, &nat, dernier_joue));
    let temps = || -> R<Option<droit::natures::ModaliteDuTempsDeTravail>> {
        if !nat.mensuelle() {
            return Ok(None);
        }
        Ok(Some(e.modalite_temps_travail()?))
    };
    let mut ne_se_preremplit = Vec::new();
    let f = &mut ne_se_preremplit;
    let prerempli = Prerempli {
        date_paiement: if brut.date_paiement.is_none() { ou_vide(e.date_du_versement().map(Some), f) } else { None },
        debut: brut.debut.is_none().then(|| e.contrat().debut()),
        metier: ou_vide(metier_propose(brut, Some(&s.fiche)), f),
        ..Prerempli::default()
    };
    let du_mois = lignes_ou_vide(lignes, f);
    let metier = brut.metier.clone().or(prerempli.metier.clone());
    let prerempli = Prerempli { lignes: lignes_du_metier(ctx, du_mois, brut, metier.as_ref(), data.mois, f), ..prerempli };
    dernier_contrat_illisible(ctx, data.mois, id, brut, &mut ne_se_preremplit)?;
    let sait = CeQueLeMoteurSait { contrat: contrat_appelle(ctx, e, &nat), rupture: &rupture, temps: temps(), prerempli, ne_se_preremplit, paie: Some(p) };
    let carte = carte_rendue(ctx, &data.engagements, rang, data.mois, sait)?;
    let rupture = FinDuContrat::de(rupture);
    Ok(VuePaie {
        carte,
        contrat_survol: e.numero.as_ref().map(|_| NUMERO_CONTRAT_DIT),
        contrat_dit,
        paye_dit: p.paye_en_bref(),
        bulletin_dit: p.numero_bulletin.as_ref().map(|n| format!("bulletin {}", n)),
        numero_bulletin: p.numero_bulletin.clone(),
        numero_contrat: e.numero.clone(),
        salarie,
        spectacle,
        nature: NatureVue { cle: nat.cle, libelle: nat.libelle.clone(), mensuelle: nat.mensuelle() },
        bornes: e.contrat(),
        contrat: ContratVu {
            place: Some(e.place_du_mois()?),
            chevrons: chevrons_dits(e)?,
            depuis: mois_du_contrat.first().copied().ok_or_else(trop_courte)?,
            jusqu_a: mois_du_contrat.last().copied().ok_or_else(trop_courte)?,
            periode: e.periode_payee()?,
            rupture,
        },
        dates_travail: e.dates_travail.clone(),
        quand: socle::ecran::QuandDeLaCarte::des_jours(&e.dates_travail, data.mois)?,
        cachets: e.cachets,
        taux_cachet,
        heures: e.heures,
        // LES RUBRIQUES QUE SA CARTE PROPOSE : sa nature, et le statut et le metier de la fiche telle que la paie la lit
        // (le metier de la carte par-dessus celui du salarie).
        propose: Propose::de(engagement::proposees::proposees(ctx, Some(nat.mensuelle()), s.statut.dite().copied(), s.metier_de_la_paie()?.as_ref(), &data.mois.premier_jour())?, &data.mois.premier_jour()),
        // LES CASES QU'UNE LIGNE DE FRAIS APPELLE : le lieu d'une nuitée, la case d'un frais sans jour du mois
        // (`engagement::frais_au_dela`). Celles qu'un frais coche jour par jour sont dans son « Détail », sur chacun de
        // ses jours du mois (`engagement::ligne::frais_coches_par_jour`, `lignes_rendues`) ; un frais sans jour du mois
        // les porte sous sa ligne, d'ou elles se renvoient (sa cle `cases`).
        cases: e
            .lignes
            .iter()
            .filter_map(|l| Some((if l.dates().is_empty() { &[][..] } else { engagement::ligne::frais_coches_par_jour(&regles.de(l.rubrique())) }, l.marques()?)))
            .filter_map(|(du_jour, m)| Some((m.rang?, du_jour, m)))
            .flat_map(|(i, du_jour, m)| {
                m.cases.iter().filter(|k| !du_jour.contains(k)).filter_map(move |k| Some(CaseDeFrais { ligne: i, case: *k, libelle: libelle_de_case(*k)?, aide: m.aides.get(k).cloned() }))
            })
            .collect(),
        aides_de_ligne: e
            .lignes
            .iter()
            .filter_map(|l| l.marques())
            .filter_map(|m| Some(AideDeLigne { ligne: m.rang?, aide: m.aide.clone()? }))
            .chain(aides_des_mentions_et_des_majorations(ctx.lu.catalogues()?, brut, data.mois)?)
            .collect(),
        remuneration: p
            .remuneration
            .iter()
            .map(|l| LigneVue { rubrique: l.code.clone(), designation: l.designation(), quantite: l.paiement, taux: l.paiement.taux(), montant: l.montant.au_centime() })
            .collect(),
        jours: e.jours,
        lieu,
        brut: chiffres.brut,
        net_a_payer: net_a_payer.au_centime(),
        net_paye: chiffres.net_paye,
        net_paye_dit: NET_PAYE,
        net_imposable: net_imposable.au_centime(),
        cout_employeur: chiffres.cout_employeur,
        montants: montants_de_la_carte(net_a_payer.au_centime(), chiffres.net_paye, chiffres.brut, chiffres.cout_employeur, engagement::viser::la_carte_se_vise(ctx.lu.catalogues()?, brut, data.mois)?),
        avertissements: p.avertissements.iter().filter(|a| !a.info).map(AvisVu::de).collect(),
        informations: p.avertissements.iter().filter(|a| a.info).map(AvisVu::de).collect(),
        emploi: EmploiVu { libelle: s.emploi.clone(), code_emploi_ft: s.code_emploi_ft.clone(), statut: s.statut.clone(), cadre: droit::bareme::est_cadre(s) },
        conseil: None,
        a_dire: None,
        trop_percu: Vec::new(),
    })
}

/// Le salarie d'une paie a l'ecran (`SalarieVu`) : son nom et son prenom (celui d'usage s'il en a un) sont exiges.
fn salarie_vu(s: &droit::fiche::FicheSalarie) -> R<SalarieVu> {
    let exige = |c: &Option<String>, k: &str| if c.is_none() { Err(socle::fichiers::manque(k)) } else { Ok(c.clone()) };
    Ok(SalarieVu {
        cle: s.id.clone(),
        nom: exige(&s.nom.en_texte(), "nom")?,
        prenom: match s.prenom_affichage {
            Some(_) => s.prenom_affichage.clone(),
            None => exige(&s.prenom.en_texte(), "prenom")?,
        },
    })
}

/// Le spectacle de la paie `p` a l'ecran (`SpectacleVu`) ; son titre est exige.
fn spectacle_vu(p: &Paie) -> R<Option<SpectacleVu>> {
    Ok(match &p.spectacle {
        Some(s) => match s.titre.dite() {
            Some(titre) => Some(SpectacleVu { titre: titre.clone(), numero_objet: s.numero_objet.dite().cloned() }),
            None => return Err(socle::fichiers::manque("titre")),
        },
        None => None,
    })
}

/// LES CASES DE LA CARTE D'UN VERSEMENT DE RAPPELS D'UN CONTRAT FINI : son salarie et ses lignes, et le jour du versement
/// sous « Avancé », comme sur la carte d'un CDDU. Le reste est le contrat fini, qui ne se rouvre pas (Leandre,
/// 03/12/2026) : ses bornes se lisent sous les lignes (`contrat_dit`).
const CASES_DU_VERSEMENT: [(engagement::saisie::Champ, engagement::carte::PlaceDeLaCase); 3] = [
    (engagement::saisie::Champ::Salarie, engagement::carte::PlaceDeLaCase::Base),
    (engagement::saisie::Champ::Lignes, engagement::carte::PlaceDeLaCase::Base),
    (engagement::saisie::Champ::DatePaiement, engagement::carte::PlaceDeLaCase::Avance),
];

/// Les cases ouvertes d'une carte de versement de rappels (`CASES_DU_VERSEMENT`).
fn cases_du_versement() -> Vec<engagement::carte::CaseOuverte> {
    CASES_DU_VERSEMENT.iter().map(|&(cle, place)| engagement::carte::CaseOuverte { cle, place }).collect()
}

/// LA CARTE RENDUE D'UN VERSEMENT DE RAPPELS (`CASES_DU_VERSEMENT`), telle que `carte` le dit dans l'ecran de `mois`, ses
/// lignes rendues comme celles de toute carte (`lignes_rendues`), et le jour du versement que le moteur prend (`paie` :
/// le versement calcule ; `None` : il ne se calcule pas).
fn carte_du_versement(ctx: &Contexte, v: &engagement::etats::CarteDeVersement, carte: &SaisieCarte, mois: Mois, paie: Option<&Paie>) -> R<CarteRendue> {
    let cartes = std::slice::from_ref(carte);
    let (rang, _) = RangDansLeMois::de_chacun(cartes).next().ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("La carte du versement n'est pas dans son mois.")))?;
    let mut fautes = Vec::new();
    let lignes = match lignes_rendues(ctx, cartes, rang, mois, paie, Some(&v.numero))? {
        Ok(l) => l,
        Err(faute) => {
            let (lignes, f) = lignes_qui_demandent(&ctx.lu, carte, mois, faute)?;
            fautes.extend(f);
            lignes
        }
    };
    let cases = cases_du_versement();
    Ok(CarteRendue {
        avance: engagement::carte::titre_de_l_avance(cases.iter().map(|c| (c.cle, c.place))),
        avance_ouverte: avance_ouverte(&cases, carte),
        cases,
        gestes_des_lignes: gestes_des_lignes(carte),
        choix: BTreeMap::new(),
        prerempli: Prerempli { date_paiement: if carte.date_paiement.is_none() { paie.and_then(|p| p.engagement.date_paiement) } else { None }, ..Prerempli::default() },
        fin_ouverte: false,
        lignes,
        d_une_fiche: Vec::new(),
        faute: (!fautes.is_empty()).then(|| fautes.join(" ")),
    })
}

/// LA PAIE A L'ECRAN D'UN VERSEMENT DE RAPPELS D'UN CONTRAT FINI (`engagement::etats::CarteDeVersement`) tel que `carte` le
/// dit : valide et inchange, ce que sa validation a ecrit ; sinon calcule, sans rien ecrire ; ce qui manque a son calcul
/// le laisse a completer, avec ce qu'il dit. Ses nombres sont ceux de ses rappels (`engagement::rappel::RappelCotise`),
/// comme au bulletin ; ses bornes, celles du contrat.
fn vue_du_versement(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, v: &engagement::etats::CarteDeVersement, carte: &SaisieCarte) -> R<PaieVue> {
    let jour = mois.premier_jour();
    let propose = Propose::de(engagement::proposees::de_la_carte(ctx, carte, &jour)?, &jour);
    let ecrite = match (&v.versement.valide, carte == &v.carte) {
        (Some(_), true) => v.paie(ctx, compagnie, mois),
        _ => v.paie_calculee(ctx, compagnie, mois, carte).map(Some),
    };
    let p = match ecrite {
        Ok(Some(p)) => p,
        Ok(None) => return Err(erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Le versement validé ne se relit pas."))),
        Err(m) if m.classe == Some(Classe::Disque) => return Err(m),
        Err(m) => {
            return Ok(PaieVue::ACompleter(PaieACompleter {
                carte: carte_du_versement(ctx, v, carte, mois, None)?,
                a_completer: ACompleter::de(&m)?,
                salarie: CleEcrite { cle: Some(v.salarie.clone()) },
                avertissements: [],
                informations: [],
                contrat: EcritsSeuls { rupture: FinDuContrat::de(Ok(None)) },
                contrat_dit: carte.debut_lu().map(|d| bornes_dites(d, carte.fin_lue(), false, None)),
                propose,
                aides_de_ligne: Vec::new(),
                cases: Vec::new(),
            }))
        }
    };
    let e = &p.engagement;
    let nat = e.nat()?;
    let s = &p.salarie;
    let debut = e.contrat().debut();
    let fin = e.contrat().fin().ok_or_else(|| {
        erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("Le contrat fini n° {} de {} ne dit pas son dernier jour."), v.numero, ctx.nomme(&v.salarie)))
    })?;
    let mut contrat_dit = bornes_dites(debut, Some(fin), nat.mensuelle(), None);
    if let Some(n) = &e.numero {
        contrat_dit.push_str(&format!(" · contrat {}", n));
    }
    if let Some(n) = &p.numero_bulletin {
        contrat_dit.push_str(&format!(" · bulletin {}", n));
    }
    if p.sans_paie() {
        contrat_dit.push_str(&format!(" · {}", SANS_CACHET_DIT));
    }
    let r = &p.rappels;
    let net_a_payer = p.net_a_payer + engagement::rappel::RappelCotise::net_a_payer_de(r);
    let net_imposable = p.net_imposable + engagement::rappel::RappelCotise::net_imposable_de(r);
    let brut = p.brut + r.iter().map(|x| x.brut).sum::<Montant>();
    let cout_employeur = p.cout_employeur + r.iter().map(|x| x.cout_employeur).sum::<Montant>();
    Ok(PaieVue::Calculee(Box::new(VuePaie {
        carte: carte_du_versement(ctx, v, carte, mois, Some(&p))?,
        contrat_survol: e.numero.as_ref().map(|_| NUMERO_CONTRAT_DIT),
        contrat_dit,
        paye_dit: p.paye_en_bref(),
        bulletin_dit: p.numero_bulletin.as_ref().map(|n| format!("bulletin {}", n)),
        numero_bulletin: p.numero_bulletin.clone(),
        numero_contrat: e.numero.clone(),
        salarie: salarie_vu(s)?,
        spectacle: spectacle_vu(&p)?,
        nature: NatureVue { cle: nat.cle, libelle: nat.libelle.clone(), mensuelle: nat.mensuelle() },
        bornes: e.contrat(),
        contrat: ContratVu {
            place: None,
            chevrons: Chevrons { avant: None, apres: None },
            depuis: debut.mois_civil(),
            jusqu_a: fin.mois_civil(),
            periode: socle::date::Periode::du_mois(mois),
            rupture: FinDuContrat::de(Ok(None)),
        },
        dates_travail: Vec::new(),
        quand: socle::ecran::QuandDeLaCarte::des_jours(&[], mois)?,
        cachets: Cachets::ZERO,
        taux_cachet: None,
        heures: None,
        propose,
        cases: Vec::new(),
        aides_de_ligne: Vec::new(),
        remuneration: Vec::new(),
        jours: Jours::ZERO,
        lieu: None,
        brut: brut.au_centime(),
        net_a_payer: net_a_payer.au_centime(),
        net_paye: p.pas.as_ref().map(|x| (net_a_payer - x.impot_retenu()).au_centime()),
        net_paye_dit: NET_PAYE,
        net_imposable: net_imposable.au_centime(),
        cout_employeur: cout_employeur.au_centime(),
        montants: montants_de_la_carte(net_a_payer.au_centime(), p.pas.as_ref().map(|x| (net_a_payer - x.impot_retenu()).au_centime()), brut.au_centime(), cout_employeur.au_centime(), false),
        avertissements: p.avertissements.iter().filter(|a| !a.info).map(AvisVu::de).collect(),
        informations: p.avertissements.iter().filter(|a| a.info).map(AvisVu::de).collect(),
        emploi: EmploiVu { libelle: s.emploi.clone(), code_emploi_ft: s.code_emploi_ft.clone(), statut: s.statut.clone(), cadre: droit::bareme::est_cadre(s) },
        conseil: None,
        a_dire: None,
        trop_percu: Vec::new(),
    })))
}

/// LES CHEVRONS D'UN CONTRAT SUR PLUSIEURS MOIS : ses bornes, ce qu'il fait du cote ou il deborde du mois (commence
/// avant, se poursuit apres), et le mois voisin ou mene le clic. `None` du cote ou il ne deborde pas.
pub(crate) fn chevrons_dits(e: &engagement::Engagement) -> R<Chevrons> {
    let clair = |m: Mois| m.libelle(Graphie::Accentuee);
    let bornes = match e.contrat().fin() {
        Some(f) => format!("Contrat du {} au {}", e.contrat().debut().jj_mm_aaaa(), f.jj_mm_aaaa()),
        None => format!("Contrat du {}, sans date de fin", e.contrat().debut().jj_mm_aaaa()),
    };
    let mois = e.mois_du_contrat()?;
    let premier = e.debut_mois();
    let place = e.place_du_mois()?;
    let avant = match place {
        PlaceDuMois::Seul | PlaceDuMois::Premier => None,
        PlaceDuMois::Dernier | PlaceDuMois::Milieu => {
            let voisin = premier.avant(socle::date::Duree::jours(1))?.mois_civil();
            let dit = match mois.first() {
                Some(&m) => format!("{} — commencé en {} · voir {}", bornes, clair(m), clair(voisin)),
                None => format!("{} — voir {}", bornes, clair(voisin)),
            };
            Some(Chevron { dit, vers: voisin })
        }
    };
    let apres = match place {
        PlaceDuMois::Seul | PlaceDuMois::Dernier => None,
        PlaceDuMois::Premier | PlaceDuMois::Milieu => {
            let suite = match (e.contrat().fin(), mois.last()) {
                (Some(_), Some(&j)) => format!("se poursuit jusqu'en {}", clair(j)),
                _ => "se poursuit".to_string(),
            };
            let vers = premier.mois_civil().suivant();
            Some(Chevron { dit: format!("{} — {} · voir {}", bornes, suite, clair(vers)), vers })
        }
    };
    Ok(Chevrons { avant, apres })
}

/// Ce qui, dans ce mois, porte sur une
/// fiche archivee. On n'INTERDIT pas : rejouer une paie passee, reimprimer un
/// bulletin perdu, cela doit marcher. Mais une paie NEUVE sur une fiche mise de
/// cote est presque toujours une erreur, et elle ne se verrait nulle part ailleurs.
pub(crate) fn archives_employees(paies: &[Paie]) -> R<Vec<String>> {
    let mut out = Vec::new();
    for p in paies {
        if p.salarie.archivee() {
            let qui = match p.salarie.nomme() {
                Some(n) => n,
                None => p.salarie.id.to_string(),
            };
            out.push(format!(
                "{} : sa fiche est archivee. Pour refaire une paie passee, rien a faire ; pour une nouvelle embauche, la \
                 reactiver (Configuration › Salaries, « Reactiver »).",
                qui
            ));
        }
        // Un permanent n'a pas de spectacle -- le numero d'objet lui est interdit
        // (CCH-11) -- donc rien a verifier de ce cote.
        if let Some(sp) = p.spectacle.as_ref().filter(|s| s.archivee()) {
            let titre = sp.titre.ecrite("titre")?;
            let lequel = match sp.numero_objet.portee() {
                Some(objet) => format!("« {} » (objet {})", titre, objet),
                None => format!("« {} »", titre),
            };
            out.push(format!("Le spectacle {} est archive : pour le jouer a nouveau, le reactiver (Configuration › Spectacles).", lequel));
        }
    }
    Ok(out)
}

/// Les trois nombres d'une carte (un engagement) ou d'un salarie (la colonne « Le mois »).
#[derive(Debug, Clone, Serialize)]
struct Trois {
    /// Vide tant que le net paye d'une de ces paies ne l'est (`VuePaie::net_paye`).
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    net_paye: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    brut: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    cout_employeur: Montant,
    engagements: usize,
}

/// LES CHIFFRES D'UNE PAIE QUE LE MOIS SOMME (`Trois`), tires d'elle seule : son salarie, son brut, son net paye, son
/// cout employeur. Les rappels de salaire verses avec la paie y comptent (`engagement::rappel::RappelCotise`), comme au
/// bulletin. La vue d'une paie (`vue_paie`) les montre tels quels.
struct Chiffres {
    salarie: SalarieVu,
    /// Le nom du salarie tel que la colonne « Le mois » l'ecrit.
    nom: String,
    brut: Montant,
    /// CE QUE LA COMPAGNIE VIRE : la somme effectivement recue par le salarie (C. trav. R. 3243-1, 10°,
    /// `atelier/reference/sources/code-du-travail/articles-20261029.md`), le « MONTANT NET À PAYER » du bulletin : le net
    /// a payer moins l'impot preleve a la source. Une paie que rien n'a encore validee n'en a pas (`Paie::pas`) : vide.
    net_paye: Option<Montant>,
    cout_employeur: Montant,
}

impl Chiffres {
    fn de(p: &Paie) -> R<Chiffres> {
        let net_a_payer = p.net_a_payer + engagement::rappel::RappelCotise::net_a_payer_de(&p.rappels);
        Ok(Chiffres {
            salarie: salarie_vu(&p.salarie)?,
            nom: super::nom_a_l_ecran(&p.salarie, &p.salarie.id),
            brut: (p.brut + p.rappels.iter().map(|r| r.brut).sum::<Montant>()).au_centime(),
            net_paye: p.pas.as_ref().map(|v| (net_a_payer - v.impot_retenu()).au_centime()),
            cout_employeur: (p.cout_employeur + p.rappels.iter().map(|r| r.cout_employeur).sum::<Montant>()).au_centime(),
        })
    }

    /// Ceux qu'une vue montre deja (un versement de rappels, `vue_du_versement`) ; `nom` : celui de son salarie.
    fn de_la_vue(v: &VuePaie, nom: String) -> Chiffres {
        Chiffres { salarie: v.salarie.clone(), nom, brut: v.brut, net_paye: v.net_paye, cout_employeur: v.cout_employeur }
    }
}

/// LES CARTES QUE L'APERCU REND, chacune avec sa carte et sa paie (`PaieDeLApercu`) : toutes (le mois qu'on lit : une
/// carte validee et fermee n'y est que sa ligne, `PaieFermee`), ou la seule qu'un geste vient d'ecrire
/// (`enregistrer-saisie` : une touche ne redessine que sa carte) ou qu'on ouvre, avec sa paie entiere. Les chiffres du
/// mois (`Chiffres`, `Trois`) comptent toujours chaque paie.
#[derive(Clone, Copy)]
enum Rendues<'a> {
    Toutes,
    Seule(&'a AdresseDeLaCarte),
}

impl Rendues<'_> {
    fn toutes(self) -> bool {
        matches!(self, Rendues::Toutes)
    }

    fn rend(self, id: &AdresseDeLaCarte) -> bool {
        match self {
            Rendues::Toutes => true,
            Rendues::Seule(seule) => seule == id,
        }
    }

    /// Le rang, parmi `ids`, de la seule carte que le geste vient d'ecrire : les affiches des autres se lisent sans se juger
    /// (`engagement::affiches::poser`) ; `None` quand toutes se rendent, ou qu'elle n'est pas a l'ecran : chacune se juge.
    fn ecrite(self, ids: &[AdresseDeLaCarte]) -> Option<usize> {
        match self {
            Rendues::Toutes => None,
            Rendues::Seule(seule) => ids.iter().position(|x| x == seule),
        }
    }
}

/// Le net paye de `chiffres` : leur somme, quand chacun est connu ; vide sinon.
fn net_paye_de<'a>(chiffres: impl Iterator<Item = &'a Chiffres>) -> Option<Montant> {
    chiffres.map(|c| c.net_paye).sum::<Option<Montant>>().map(Montant::au_centime)
}

impl Trois {
    fn de(chiffres: &[&Chiffres]) -> Trois {
        let somme = |f: fn(&Chiffres) -> Montant| chiffres.iter().fold(Montant::ZERO, |t, c| t + f(c)).au_centime();
        Trois { net_paye: net_paye_de(chiffres.iter().copied()), brut: somme(|c| c.brut), cout_employeur: somme(|c| c.cout_employeur), engagements: chiffres.len() }
    }
}

/// La ligne d'un salarie dans la colonne « Le mois » : ses trois nombres, son nom, ses engagements, et au survol le cout
/// et le brut.
#[derive(Debug, Serialize)]
struct ParSalarie {
    #[serde(flatten)]
    trois: Trois,
    salarie: SalarieVu,
    nom: String,
    engagements_dit: String,
    survol_dit: String,
}

/// Un engagement de la saisie qui ne se calcule pas encore : ce qui lui manque, son salarie tel que la saisie l'ecrit,
/// ses bornes comme le moteur les lit de ses lignes de travail (la carte les montre avant tout calcul), les cases du
/// contrat ecrit qu'il appelle deja.
#[derive(Debug, Serialize)]
struct PaieACompleter {
    a_completer: ACompleter,
    salarie: CleEcrite,
    avertissements: [AvisVu; 0],
    informations: [AvisVu; 0],
    contrat: EcritsSeuls,
    /// Ses bornes, lues de ce que sa carte dit ou de ses jours coches (`bornes_dites`, sans ses jours travailles que la
    /// paie seule connait) ; rien tant qu'elle ne dit pas son debut.
    contrat_dit: Option<String>,
    /// Les cases que sa carte ouvre deja, lues sur sa saisie (`carte_rendue`) ; son debut et sa fin lus de ses jours
    /// (`prerempli`) : une carte a completer peut ecrire une fin avant son debut, c'est alors ce qui lui manque
    /// (`a_completer`).
    carte: CarteRendue,
    /// Les rubriques que sa carte propose deja, lues sur sa saisie (`engagement::proposees::de_la_carte`, `Propose`).
    propose: Propose,
    /// Ce qu'une ligne dit d'elle-meme avant que la paie se calcule : l'aide de l'indemnite kilometrique, de la journee a
    /// l'etranger (`engagement::aide_de_la_rubrique`), sous le « i » de sa ligne, comme sur une carte qui se calcule.
    aides_de_ligne: Vec<AideDeLigne>,
    /// Les cases qu'une ligne de frais appelle avant que la paie se calcule (`engagement::cases_avant_le_calcul` : celles
    /// d'une journee a l'etranger), comme sur une carte qui se calcule (`VuePaie::cases`).
    cases: Vec<CaseDeFrais>,
}

/// Le salarie tel que la carte le nomme.
#[derive(Debug, Serialize)]
struct CleEcrite {
    cle: Option<IdSalarie>,
}

#[derive(Debug, Serialize)]
struct EcritsSeuls {
    /// Sa rupture, lue sur sa saisie (`rupture_en_saisie`) : le bloc de fin se dessine avant que la paie se calcule.
    rupture: FinDuContrat,
}

/// Une paie de l'apercu : calculee, a completer, ou celle d'une carte validee et fermee, que sa ligne montre.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum PaieVue {
    Calculee(Box<VuePaie>),
    ACompleter(PaieACompleter),
    Fermee(PaieFermee),
}

/// UNE CARTE VALIDEE ET FERMEE, TELLE QUE SA LIGNE LA MONTRE : ses jours du mois (`quand`), ce qu'elle paye, son bulletin,
/// son net paye, son numero de contrat (les imprevus du mois s'y rattachent) et les chevrons d'un contrat a cheval sur
/// plusieurs mois. Le reste de sa paie se lit quand on l'ouvre (`apercu` avec son `engagement`).
#[derive(Debug, Serialize)]
struct PaieFermee {
    quand: socle::ecran::QuandDeLaCarte,
    paye_dit: String,
    bulletin_dit: Option<String>,
    numero_contrat: Option<engagement::numeros::NumeroContrat>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    net_paye: Option<Montant>,
    /// Le nom du net paye, que la ligne montre au survol de son net.
    net_paye_dit: &'static str,
    contrat: ChevronsDeLaLigne,
}

/// Les chevrons d'une carte fermee (`ContratVu::chevrons`).
#[derive(Debug, Serialize)]
struct ChevronsDeLaLigne {
    chevrons: Chevrons,
}

impl PaieFermee {
    fn de(p: &Paie, mois: Mois) -> R<PaieFermee> {
        let e = &p.engagement;
        Ok(PaieFermee {
            quand: socle::ecran::QuandDeLaCarte::des_jours(&e.dates_travail, mois)?,
            paye_dit: p.paye_en_bref(),
            bulletin_dit: p.numero_bulletin.as_ref().map(|n| format!("bulletin {}", n)),
            numero_contrat: e.numero.clone(),
            net_paye: Chiffres::de(p)?.net_paye,
            net_paye_dit: NET_PAYE,
            contrat: ChevronsDeLaLigne { chevrons: chevrons_dits(e)? },
        })
    }
}

impl PaieVue {
    fn textes(&self) -> impl Iterator<Item = &String> {
        match self {
            PaieVue::Calculee(v) => Some(v.avertissements.iter().chain(v.informations.iter()).map(|a| &a.texte)),
            PaieVue::ACompleter(_) | PaieVue::Fermee(_) => None,
        }
        .into_iter()
        .flatten()
    }
}

/// Une paie de l'apercu, et l'adresse de sa carte : la carte retrouve la sienne. Un engagement valide qu'on
/// modifie rend aussi son brouillon (`brouillon`, comme `enregistrer-saisie` le rend) : ce qu'ils ecrivent d'eux-memes s'y lit (la fin qu'ecrit le motif d'une rupture).
#[derive(Debug, Serialize)]
struct PaieDeLApercu {
    #[serde(flatten)]
    paie: PaieVue,
    engagement: AdresseDeLaCarte,
    #[serde(skip_serializing_if = "Option::is_none")]
    brouillon: Option<Brouillon>,
    /// UNE CARTE VALIDEE QU'ON OUVRE (`Rendues::Seule`, sans brouillon) : ses cases, sans les vides, telles que l'ecran du
    /// mois les montrerait (`avec_les_lignes_calculees_des_permanents`) ; fermee, elle n'y etait que sa ligne (`saisie`).
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "carte_sans_les_vides")]
    saisie: Option<SaisieCarte>,
}

/// Une carte sans ses cases vides (`socle::ecriture::SansLesVides`).
fn carte_sans_les_vides<S: serde::Serializer>(c: &Option<SaisieCarte>, s: S) -> Result<S::Ok, S::Error> {
    c.as_ref().map(socle::ecriture::SansLesVides).serialize(s)
}

/// LES CASES D'UNE CARTE VALIDEE QU'ON OUVRE, telles que la saisie du mois les montrerait : ses lignes calculees quand
/// elle paie au mois (`avec_les_lignes_calculees_des_permanents`, sur elle seule).
fn carte_qu_on_ouvre(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: &VueDuMois, c: &SaisieCarte) -> R<Option<SaisieCarte>> {
    let seule = VueDuMois { mois: mois.mois, taux_cachet: mois.taux_cachet, engagements: vec![c.clone()] };
    let (vue, lues) = avec_les_lignes_calculees_des_permanents(ctx, compagnie, seule)?;
    // Ce qui refuse sa lecture est son refus.
    if let Some(Err(e)) = lues.into_iter().next() {
        return Err(e);
    }
    Ok(vue.engagements.into_iter().next())
}

/// Les paies de la saisie, et ce que le mois en compte.
struct Calcul {
    phrase_du_mois: Option<String>,
    /// LA PHRASE QUI VAUT POUR LE MOIS, devant ce que les chiffres ne comptent pas : le bareme livre sans valeur au mois,
    /// ou la valeur d'une fiche a saisir de nouveau qui empeche une carte (un versement compris) de se calculer.
    phrase_qui_prime: Option<String>,
    mois: Mois,
    libelle: String,
    /// Au rang de chaque carte, sa paie vue ; vide pour une carte que l'apercu ne rend pas (`Rendues`).
    paies: Vec<Option<PaieVue>>,
    /// Les cartes a completer, rendues ou non : elles ne comptent pas dans les chiffres (`phrase_du_mois`).
    a_completer: usize,
    total_cout: Montant,
    /// Vide tant qu'un net paye du mois ne l'est (`Chiffres::net_paye`).
    total_net: Option<Montant>,
    /// Au rang de chaque carte, ses chiffres ; vide pour une carte a completer. Ceux du mois s'en somment (`compter`).
    chiffres: Vec<Option<Chiffres>>,
    /// Au rang de chaque carte validee qu'on modifie, les chiffres de sa paie validee : la carte montre son brouillon, le
    /// mois compte ce qui est valide (« Ce qui n'est pas validé n'existe pas » : le net a virer est celui que
    /// « Préparer les virements » vire). Vide pour toute autre carte.
    sous_les_brouillons: Vec<Option<Chiffres>>,
    /// Au rang de chaque carte, ses trois nombres ; vide pour une carte a completer.
    blocs: Vec<Option<Trois>>,
    par_salarie: Vec<ParSalarie>,
    /// Au rang de chaque carte, ce qu'elle emploie d'archive (`archives_employees`), en tete des avertissements du mois.
    archivees: Vec<Vec<AvisVu>>,
    avertissements: Vec<AvisVu>,
    informations: Vec<AvisVu>,
}

/// L'APERCU (`apercu`) : le mois tel que l'ecran le montre, rien d'ecrit.
#[derive(Debug, Serialize)]
struct Apercu {
    phrase: Phrase,
    phrase_du_mois: Option<String>,
    mois: Mois,
    libelle: String,
    paies: Vec<PaieDeLApercu>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    total_cout: Montant,
    /// Vide tant qu'un net paye du mois ne l'est (`VuePaie::net_paye`).
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    total_net: Option<Montant>,
    /// Ce que disent les deux nombres du mois : le net (ce qu'on vire), le cout employeur.
    total_net_dit: &'static str,
    total_cout_dit: &'static str,
    blocs: Vec<Option<Trois>>,
    par_salarie: Vec<ParSalarie>,
    /// Les gestes du mois, sous ses nombres : « Préparer les virements » (`archives::geste_des_virements`), des qu'un
    /// engagement du mois est valide ; aucun sinon.
    gestes: Vec<crate::imprevus::GesteDeRoute<crate::archives::ChargeDesVirements, crate::SansCharge, crate::SansCharge>>,
    avertissements: Vec<AvisVu>,
    informations: Vec<AvisVu>,
    /// Ce que le moteur dit de chaque engagement (les encarts de sa carte), en phrases : le mois, puis ses paies. Les
    /// textes seuls, pour `moteur route --texte` ; le lien d'un avis est dans `avertissements` et `informations`, et dans
    /// ceux de sa paie.
    phrases: Vec<String>,
}

/// `apercu` : le mois tel que l'ecran le montre, rien d'ecrit -- ni fichier, ni compteur.
///
/// Un engagement valide montre la paie qu'il a ecrite, avec ses numeros du moment. Un engagement en saisie se calcule,
/// et porte ses conseils de saisie.
/// L'APERCU D'UNE SAISIE DONT DES ENGAGEMENTS NE SE CALCULENT PAS ENCORE (`manques_de_la_saisie`) : les autres se
/// calculent, et chacun de ceux-la tient sa place dans `paies` avec ce qui lui manque (`a_completer`), sans montant ;
/// la carte qui en porte un n'a pas de total. Une saisie dont aucun refus ne se rapporte a un engagement refuse. Un mois
/// dont le bareme livre n'a pas de valeur (`droit::contexte::SansValeur`) se montre : chaque carte le dit.
fn apercu(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, rendues: Rendues) -> R<Apercu> {
    // Les versements de rappels de contrats finis suivent les engagements a l'ecran (`engagement::etats::cartes_de_l_ecran`)
    // : le brouillon de chacun, valide et modifie, se montre a la place de sa carte.
    let ecran = engagement::etats::cartes_de_l_ecran(ctx, mois)?;
    // UNE CARTE QUI NE SE LIT PAS (`engagement::stock::CarteRefusee`) n'a pas de paie : son apercu est son refus, a elle
    // seule ; celui du mois ne la compte pas, et le dit.
    if let Rendues::Seule(seule) = rendues {
        if let Some(c) = ecran.refusees.iter().find(|c| c.adresse.as_ref() == Some(seule)) {
            return Err(c.refus.clone());
        }
    }
    let non_comptees = ecran.refusees.len();
    let (versements, ids_versements): (Vec<_>, Vec<_>) = ecran.versements.into_iter().unzip();
    let BrouillonsDuMois { vue: data, adresses, modifiees, refuses: brouillons_refuses } = mois_designe(ctx, mois)?;
    // UNE CARTE DONT LE BROUILLON NE SE LIT PAS se compte telle qu'elle est validee ; son apercu seul est son refus, et
    // celui du mois le dit.
    if let Rendues::Seule(seule) = rendues {
        if let Some(c) = brouillons_refuses.iter().find(|c| c.adresse.as_ref() == Some(seule)) {
            return Err(c.refus.clone());
        }
    }
    // Ce qui n'est pas valide ne se paie pas : les virements se preparent des qu'un engagement du mois l'est.
    let un_valide = data.engagements.iter().any(|e| e.est_validee()) || versements.iter().any(|v| v.versement.valide.is_some());
    let gestes = if un_valide { vec![crate::archives::geste_des_virements(mois)] } else { Vec::new() };
    // Le mois tel qu'il est valide, en un tour : chaque carte validee qu'on modifie s'y calcule et s'y montre par son
    // brouillon, les autres la comptent telle qu'elle est validee (Leandre, 11/12/2026) ; le mois additionne ce qui
    // est valide (`Calcul::sous_les_brouillons`).
    let (montrees, appliquees): (Vec<Option<SaisieCarte>>, Vec<Option<Brouillon>>) = modifiees.into_iter().map(|m| m.map(|m| (m.montree, m.brouillon)).unzip()).unzip();
    let mut r = apercu_des_paies(ctx, compagnie, &data, &montrees, &adresses, rendues)?;
    // Chaque carte du mois compte, rendue ou non : la phrase du mois les nomme toutes.
    let toutes = r.paies.len() + versements.len();
    let mut paies = Vec::new();
    let mut blocs = Vec::new();
    for (i, (((paie, bloc), engagement), brouillon)) in std::mem::take(&mut r.paies).into_iter().zip(std::mem::take(&mut r.blocs)).zip(adresses).zip(appliquees).enumerate() {
        if let Some(paie) = paie {
            let saisie = match (rendues.toutes(), &brouillon) {
                (false, None) => {
                    let c = data.engagements.get(i).ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une paie de l'aperçu n'a pas sa carte.")))?;
                    match c.valide {
                        Some(_) => carte_qu_on_ouvre(ctx, compagnie, &data, c)?,
                        None => None,
                    }
                }
                (true, _) | (false, Some(_)) => None,
            };
            paies.push(PaieDeLApercu { paie, engagement, brouillon, saisie });
            blocs.push(bloc);
        }
    }
    for (v, id) in versements.iter().zip(ids_versements) {
        let (carte, brouillon) = carte_montree_du_versement(ctx, mois, v)?;
        let paie = vue_du_versement(ctx, compagnie, mois, v, &carte)?;
        let bloc = compter_le_versement(ctx, &mut r, &paie);
        if rendues.rend(&id) {
            // Valide et non modifie, le versement qu'on ouvre porte sa carte : fermee, elle n'etait que sa ligne.
            let saisie = (!rendues.toutes() && brouillon.is_none() && carte.valide.is_some()).then(|| carte.clone());
            paies.push(PaieDeLApercu { paie, engagement: id, brouillon, saisie });
            blocs.push(bloc);
        }
    }
    if !versements.is_empty() {
        r.dire_le_mois();
    }
    let phrase = match &r.phrase_du_mois {
        Some(p) => socle::phrase!("{}", p),
        None => socle::phrase!("{} : {}.", r.libelle, socle::ecran::compte(toutes, "paie", "paies")),
    };
    let phrase = match non_comptees {
        0 => phrase,
        1 => Phrase::jointes([phrase, Phrase::fixe("Une carte ne se lit pas : sa paie n'est pas comptée, et la carte dit pourquoi.")], " "),
        n => Phrase::jointes([phrase, socle::phrase!("{} cartes ne se lisent pas : leur paie n'est pas comptée, et chacune dit pourquoi.", n)], " "),
    };
    let phrase = match brouillons_refuses.is_empty() {
        true => phrase,
        false => Phrase::jointes([phrase, socle::phrase!("{}", brouillons_refuses.iter().map(|c| c.refus.phrase.as_str()).collect::<Vec<_>>().join(" "))], " "),
    };
    let mut phrases: Vec<String> = Vec::new();
    for t in r.avertissements.iter().chain(r.informations.iter()).map(|a| &a.texte).chain(paies.iter().flat_map(|p| p.paie.textes())) {
        if !phrases.contains(t) {
            phrases.push(t.clone());
        }
    }
    Ok(Apercu {
        phrase,
        phrase_du_mois: r.phrase_du_mois,
        mois: r.mois,
        libelle: r.libelle,
        paies,
        total_cout: r.total_cout,
        total_net: r.total_net,
        total_net_dit: "Net à virer",
        total_cout_dit: "Coût employeur",
        blocs,
        par_salarie: r.par_salarie,
        gestes,
        avertissements: r.avertissements,
        informations: r.informations,
        phrases,
    })
}

/// LE VERSEMENT DE RAPPELS `paie` COMPTE DANS LES NOMBRES DU MOIS `r`, comme une carte (`apercu_de`) : son cout et son
/// net dans les totaux, ses trois nombres en bloc et dans la colonne de son salarie, ses avis ; a completer, il n'a pas
/// de total.
/// Rend ses trois nombres (`blocs`), vides s'il est a completer.
fn compter_le_versement(ctx: &Contexte, r: &mut Calcul, paie: &PaieVue) -> Option<Trois> {
    let PaieVue::Calculee(v) = paie else {
        r.a_completer += 1;
        // La valeur a saisir de nouveau qui l'empeche de se calculer se dit pour le mois.
        if let PaieVue::ACompleter(p) = paie {
            if p.a_completer.attend_une_valeur() && r.phrase_qui_prime.is_none() {
                r.phrase_qui_prime = Some(p.a_completer.phrase().to_string());
            }
        }
        return None;
    };
    let nom = match ctx.salaries.get(&v.salarie.cle) {
        Some(f) => super::nom_a_l_ecran(f, &v.salarie.cle),
        None => v.salarie.cle.to_string(),
    };
    let c = Chiffres::de_la_vue(v, nom);
    r.total_cout = (r.total_cout + c.cout_employeur).au_centime();
    r.total_net = r.total_net.zip(c.net_paye).map(|(a, b)| (a + b).au_centime());
    r.avertissements.extend(v.avertissements.iter().cloned());
    r.informations.extend(v.informations.iter().cloned());
    let ajoute = |t: &Trois| Trois {
        net_paye: t.net_paye.zip(c.net_paye).map(|(a, b)| (a + b).au_centime()),
        brut: (t.brut + c.brut).au_centime(),
        cout_employeur: (t.cout_employeur + c.cout_employeur).au_centime(),
        engagements: t.engagements + 1,
    };
    let trois = match r.par_salarie.iter().position(|s| s.salarie.cle == c.salarie.cle) {
        Some(i) => {
            let s = &mut r.par_salarie[i];
            s.trois = ajoute(&s.trois);
            s
        }
        None => {
            r.par_salarie.push(ParSalarie { trois: Trois::de(&[&c]), salarie: c.salarie.clone(), nom: c.nom.clone(), engagements_dit: String::new(), survol_dit: String::new() });
            r.par_salarie.last_mut()?
        }
    };
    trois.engagements_dit = socle::ecran::compte(trois.trois.engagements, "engagement", "engagements");
    trois.survol_dit = format!("coût employeur {} · brut {}", socle::texte::euros(trois.trois.cout_employeur), socle::texte::euros(trois.trois.brut));
    Some(Trois::de(&[&c]))
}

/// « Nom Prenom », de ce que la fiche dit ; rien quand elle ne dit ni l'un ni l'autre.
fn nom_prenom(nom: Option<&str>, prenom: Option<&str>) -> Option<String> {
    match (nom, prenom) {
        (Some(n), Some(p)) => Some(format!("{} {}", n, p)),
        (Some(un), None) | (None, Some(un)) => Some(un.to_string()),
        (None, None) => None,
    }
}

/// UN CONTRAT COMMENCE AVANT LE LOGICIEL, SUR SA CARTE PAS ENCORE VALIDEE (`engagement::stock::Stock::commence_avant_le_logiciel`) :
/// la phrase qui dit ce qui se passe (ni DPAE ni contrat ici ; le numero sous lequel la DSN le declare, et qu'un numero
/// deja declare par l'ancien logiciel se dit dans sa case, `NUMERO_DIT`), et, pour un contrat paye au mois dont la fiche
/// ne dit pas ses conges a la reprise, la ligne de « Pour démarrer » qui y mene (`a_dire`,
/// `declarations::demarrage::conges_a_dire`) : le compteur de conges part du solde de l'ancien bulletin (L3141-3,
/// `engagement::conges::reprise_conges`). `brut` : l'engagement tel que la saisie l'ecrit ; `v` : sa vue (`vue_paie`).
fn dire_l_entree(ctx: &Contexte, mois: Mois, brut: &SaisieCarte, v: &mut VuePaie) -> R<()> {
    if brut.est_validee() || !engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.commence_avant_le_logiciel(v.bornes.debut(), mois) {
        return Ok(());
    }
    let qui = match nom_prenom(v.salarie.nom.as_deref(), v.salarie.prenom.as_deref()) {
        Some(q) => q,
        None => v.salarie.cle.to_string(),
    };
    let le = v.bornes.debut().jj_mm_aaaa();
    // L'apercu numerote chaque paie qu'il montre (`ecrire_documents::numeroter`).
    let Some(numero) = v.numero_contrat.as_ref().map(|n| n.as_str().to_string()) else {
        return Err(erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une paie de l'aperçu n'a pas de numéro de contrat.")));
    };
    let phrase = if brut.numero.is_some() {
        format!("{} : contrat commencé le {}, avant PuppetPaie : ni DPAE ni contrat à faire ici. La DSN le déclare sous le n° {}, celui que votre ancien logiciel a déclaré.", qui, le, numero)
    } else {
        format!(
            "{} : contrat commencé le {}, avant PuppetPaie : ni DPAE ni contrat à faire ici. La DSN le déclare sous le n° {} ; si votre ancien logiciel l'a déjà déclaré en DSN, dites son numéro (« Numéro en DSN »), sinon il compterait pour un second contrat.",
            qui, le, numero
        )
    };
    v.informations.insert(0, AvisVu::phrase(phrase));
    let au_mois = v.nature.cle.proprietes()?.au_mois();
    if au_mois.is_some_and(|au| !declarations::demarrage::conges_repris(ctx, &au, &v.salarie.cle)) {
        let depuis = mois.premier_jour();
        v.a_dire = Some([declarations::demarrage::conges_a_dire(&v.salarie.cle, &qui, depuis)]);
    }
    Ok(())
}

/// Les paies de l'apercu de `data`, une par engagement, dans son ordre ; `ids` : l'adresse de la carte de chacun, au meme
/// rang.
fn apercu_des_paies(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois, montrees: &[Option<SaisieCarte>], ids: &[AdresseDeLaCarte], rendues: Rendues) -> R<Calcul> {
    let lignes = &lignes_preremplies(ctx, data);
    // Ce qui est ecrit se lit (une paie validee) ; seule une carte qui se calcule refuse, sur elle (une valeur d'une
    // fiche a saisir de nouveau, comme ce qui lui manque : `manques_de_la_saisie`).
    let refus = match apercu_de(ctx, compagnie, data, montrees, ids, lignes, rendues) {
        Ok(c) => return Ok(c),
        Err(refus) => refus,
    };
    // Le bareme livre sans valeur au premier jour du mois (`droit::contexte::SansValeur`) : aucune paie du mois ne se
    // calcule ; chaque carte le dit, et le mois aussi. Une surcouche illisible ne ferme pas l'apercu : chaque carte dit ce
    // qui lui manque (`manques_de_la_saisie`).
    let sans_valeur = droit::contexte::socle_livre_au(&data.mois.premier_jour())?.err().map(Echec::from);
    let refusees = paies_refusees(ctx, compagnie, data);
    let manques = match &sans_valeur {
        Some(s) => vec![Some(s.clone()); data.engagements.len()],
        None => manques_vus(ctx, compagnie, data, montrees, &refusees),
    };
    if manques.iter().all(Option::is_none) {
        return Err(refus);
    }
    // La valeur a saisir de nouveau qui empeche une carte de se calculer se dit aussi pour le mois.
    let attente = manques.iter().flatten().find(|m| crate::redire::demande_du_refus(m).is_some()).map(|m| m.phrase.clone());
    let tous = &data.engagements;
    // Le mois que les cartes completes lisent : une carte validee qu'on modifie y reste, telle qu'elle est validee, quand
    // son brouillon est a completer (les autres la comptent validee) ; elle n'y montre rien (plus bas). Quand aucune paie
    // du mois ne se calcule (`sans_valeur`), qu'elle attend une valeur a saisir de nouveau, ou que sa paie ecrite se refuse
    // (`refusees`), elle n'y reste pas : elle s'y calculerait.
    let attend = |m: &Echec| sans_valeur.is_some() || m.classe == Some(Classe::ValeurARedire);
    let garde: Vec<bool> = manques.iter().zip(montrees).zip(&refusees).map(|((m, montree), refusee)| m.as_ref().is_none_or(|m| montree.is_some() && refusee.is_none() && !attend(m))).collect();
    let gardes = |n: usize| garde.get(n).copied().is_some_and(|g| g);
    let complete = VueDuMois { engagements: tous.iter().enumerate().filter(|(n, _)| gardes(*n)).map(|(_, e)| e.clone()).collect(), ..data.clone() };
    let ids_complets: Vec<AdresseDeLaCarte> = ids.iter().enumerate().filter(|(n, _)| gardes(*n)).map(|(_, id)| id.clone()).collect();
    let montrees_completes: Vec<Option<SaisieCarte>> =
        montrees.iter().zip(&manques).enumerate().filter(|(n, _)| gardes(*n)).map(|(_, (c, m))| if m.is_none() { c.clone() } else { None }).collect();
    let mut r = apercu_de(ctx, compagnie, &complete, &montrees_completes, &ids_complets, lignes, rendues)?;
    let regles = ctx.lu.regles()?;
    let mut calculees = std::mem::take(&mut r.paies).into_iter();
    let mut calcules = std::mem::take(&mut r.chiffres).into_iter();
    let mut validees = std::mem::take(&mut r.sous_les_brouillons).into_iter();
    let mut archivees = std::mem::take(&mut r.archivees).into_iter();
    let mois = data.mois;
    for (n, ((rang, _), (m, id))) in RangDansLeMois::de_chacun(tous).zip(manques.iter().zip(ids)).enumerate() {
        match m {
            None => {
                r.paies.extend(calculees.next());
                r.chiffres.push(calcules.next().flatten());
                r.sous_les_brouillons.push(validees.next().flatten());
                r.archivees.push(archivees.next().ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une paie de l'aperçu n'a pas son rang.")))?);
            }
            Some(m) => {
                // Une carte validee qu'on modifie, gardee validee pour les autres (`garde`) : sa paie validee ne se
                // montre pas ; le mois la compte (`sous_les_brouillons`).
                let validee = if gardes(n) {
                    calculees.next();
                    validees.next();
                    archivees.next().ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une paie de l'aperçu n'a pas son rang.")))?;
                    calcules.next().flatten()
                } else {
                    None
                };
                // Une carte a completer n'a pas de total ; validee, le mois la compte telle qu'elle est validee.
                if validee.is_none() {
                    r.a_completer += 1;
                }
                r.sous_les_brouillons.push(validee);
                r.chiffres.push(None);
                r.archivees.push(Vec::new());
                if !rendues.rend(id) {
                    r.paies.push(None);
                    continue;
                }
                // Une carte validee qu'on modifie se montre par son brouillon, dans le mois tel qu'elle le voit.
                let vu = montrees.get(n).and_then(Option::as_ref).map(|x| vu_par_la_carte(data, n, x)).transpose()?;
                let cartes = match &vu {
                    Some(v) => &v.engagements,
                    None => tous,
                };
                let e = rang.dans(cartes).ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une carte modifiée n'est pas dans le mois.")))?;
                let rupture = rupture_en_saisie(ctx, e, id, mois);
                // Rien ne pre-remplit le jour du versement tant que la paie ne se calcule pas : le debut est celui que
                // ses jours coches disent ; le metier, celui que la carte propose (`metier_propose`).
                let mut ne_se_preremplit = Vec::new();
                let f = &mut ne_se_preremplit;
                let prerempli = Prerempli {
                    debut: if e.debut.is_none() { e.debut_lu() } else { None },
                    metier: ou_vide(metier_propose(e, fiche_de_la_carte(ctx, e)), f),
                    ..Prerempli::default()
                };
                let du_mois = lignes_ou_vide(lignes, f);
                let metier = e.metier.clone().or(prerempli.metier.clone());
                let prerempli = Prerempli { lignes: lignes_du_metier(ctx, du_mois, e, metier.as_ref(), mois, f), ..prerempli };
                dernier_contrat_illisible(ctx, mois, id, e, &mut ne_se_preremplit)?;
                let sait = CeQueLeMoteurSait { contrat: contrat_appelle_en_saisie(ctx, e, mois), rupture: &rupture, temps: Ok(None), prerempli, ne_se_preremplit, paie: None };
                let carte = carte_rendue(ctx, cartes, rang, mois, sait)?;
                r.paies.push(Some(PaieVue::ACompleter(PaieACompleter {
                    carte,
                    a_completer: ACompleter::de(m)?.precede_de(a_refaire_dit(ctx, mois, id)?),
                    salarie: CleEcrite { cle: e.salarie.clone() },
                    avertissements: [],
                    informations: [],
                    contrat: EcritsSeuls { rupture: FinDuContrat::de(rupture) },
                    // Sa nature n'est pas encore lue : un contrat sans fin s'y dit par son debut seul.
                    contrat_dit: e.debut_lu().map(|d| bornes_dites(d, e.fin_lue(), false, None)),
                    propose: Propose::de(engagement::proposees::de_la_carte(ctx, e, &data.mois.premier_jour())?, &data.mois.premier_jour()),
                    aides_de_ligne: engagement::ligne::RangDeLigne::de_chacun(e.lignes())
                        .filter_map(|(ligne, l)| engagement::aide_de_la_rubrique(&regles.de(l.rubrique())).map(|aide| AideDeLigne { ligne, aide }))
                        .collect(),
                    // Celles qu'un frais coche jour par jour sont dans son « Détail », quand il a des jours du mois
                    // (`lignes_rendues`).
                    cases: engagement::ligne::RangDeLigne::de_chacun(e.lignes())
                        .flat_map(|(ligne, l)| {
                            let regle = regles.de(l.rubrique());
                            let du_jour = if l.dates().is_empty() { &[][..] } else { engagement::ligne::frais_coches_par_jour(&regle) };
                            engagement::cases_avant_le_calcul(l, &regle)
                                .into_iter()
                                .filter(move |(case, _)| !du_jour.contains(case))
                                .filter_map(move |(case, aide)| Some(CaseDeFrais { ligne, case, libelle: libelle_de_case(case)?, aide }))
                        })
                        .collect(),
                })));
            }
        }
    }
    r.compter();
    r.phrase_qui_prime = sans_valeur.map(|s| s.phrase).or(attente);
    r.dire_le_mois();
    Ok(r)
}

/// CE QUE LES CHIFFRES DU MOIS NE COMPTENT PAS, en une phrase sous eux (`None` : rien), de `attendent` cartes a
/// completer : un engagement a completer ne se calcule pas, mais il est la ; un mois sans aucun engagement se dit aussi.
fn phrase_des_cartes(attendent: usize, aucun_chiffre: bool) -> Option<String> {
    match (attendent, aucun_chiffre) {
        (0, true) => Some("Aucun engagement ce mois-ci.".to_string()),
        (0, false) => None,
        (1, vide) => Some(format!("1 engagement à compléter{} : il compte quand il est complet.", if vide { "" } else { ", pas encore compté" })),
        (k, vide) => Some(format!("{} engagements à compléter{} : ils comptent quand ils sont complets.", k, if vide { "" } else { ", pas encore comptés" })),
    }
}

/// L'apercu de la saisie `data` : chaque engagement se calcule. `lignes` : ce qu'une ligne neuve prend
/// (`lignes_preremplies`, de la saisie entiere).
fn apercu_de(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois, montrees: &[Option<SaisieCarte>], ids: &[AdresseDeLaCarte], lignes: &R<LignesPreremplies>,
    rendues: Rendues,
) -> R<Calcul> {
    let mois = data.mois;
    let lu = data.mois;
    // Au rang de chaque carte validee qu'on modifie, le mois tel qu'elle le voit (`vu_par_la_carte`) : elle s'y calcule
    // et s'y montre ; chaque autre carte, dans le mois tel qu'il est valide.
    let vus = montrees.iter().enumerate().map(|(i, m)| m.as_ref().map(|m| vu_par_la_carte(data, i, m)).transpose()).collect::<R<Vec<_>>>()?;
    let vu = |i: usize| match vus.get(i) {
        Some(Some(v)) => v,
        _ => data,
    };
    let (mut paies, sous_les_brouillons) = paies_de_l_ecran(ctx, compagnie, data, mois, rendues.ecrite(ids), &vus)?;
    let journal = envois::journal::lu(&ctx.racine)?;
    documents::ecrire_documents::numeroter(ctx, &mut paies, lu.annee(), &journal.departs)?;
    // Chaque paie de l'apercu est celle d'une carte de la saisie, au meme rang.
    let carte = |i: usize| vu(i).engagements.get(i).ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une paie de l'aperçu n'a pas sa carte.")));
    let id = |i: RangDansLeMois| i.dans(ids).ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une paie de l'aperçu n'a pas l'adresse de sa carte.")));
    // LES CHIFFRES DE CHAQUE PAIE, et la vue de celles que l'apercu rend (`Rendues`).
    // Le mois lu entier : une carte validee, sans brouillon, s'y montre fermee, par sa seule ligne (`PaieFermee`).
    let mut chiffres = Vec::new();
    let mut vues = Vec::new();
    let mut fermees = Vec::new();
    for (n, (i, p)) in RangDansLeMois::de_chacun(&paies).enumerate() {
        chiffres.push(Chiffres::de(p)?);
        let id = id(i)?;
        let fermee = rendues.toutes() && montrees.get(n).is_some_and(Option::is_none) && carte(n)?.est_validee();
        fermees.push(if fermee { Some(PaieFermee::de(p, mois)?) } else { None });
        vues.push(if rendues.rend(id) && !fermee { Some(vue_paie(ctx, p, i, id, vu(n), lignes)?) } else { None });
    }
    // LES CONSEILS DE SAISIE : au plus un par carte, quand l'option de la compagnie est cochee, pour un
    // engagement en saisie seulement. Ils ne vivent qu'ici, dans la vue de l'ecran : ni dans les avertissements de la
    // paie, ni au bulletin, ni a `produire`.
    if vues.iter().any(Option::is_some) {
        for (i, (v, c)) in vues.iter_mut().zip(crate::gestes::conseils::de_saisie(ctx, compagnie, &paies)?).enumerate() {
            if let Some(v) = v.as_mut().filter(|_| !carte(i).is_ok_and(SaisieCarte::est_validee)) {
                v.conseil = c;
            }
        }
    }
    for (n, ((i, p), v)) in RangDansLeMois::de_chacun(&paies).zip(vues.iter_mut()).enumerate() {
        if let Some(v) = v {
            if !carte(n)?.est_validee() {
                v.trop_percu = crate::trop_percu::de_la_carte_en_saisie(ctx, compagnie, &journal, mois, id(i)?, p)?;
            }
            dire_l_entree(ctx, mois, carte(n)?, v)?;
            if let Some(a) = a_refaire_dit(ctx, mois, id(i)?)? {
                v.avertissements.insert(0, AvisVu::phrase(a));
            }
        }
    }
    let mut c = Calcul {
        phrase_du_mois: None,
        phrase_qui_prime: None,
        mois: lu,
        libelle: lu.libelle(socle::mois::Graphie::TitreAccentue),
        paies: vues
            .into_iter()
            .zip(fermees)
            .map(|(v, f)| match (v, f) {
                (Some(v), _) => Some(PaieVue::Calculee(Box::new(v))),
                (None, Some(f)) => Some(PaieVue::Fermee(f)),
                (None, None) => None,
            })
            .collect(),
        a_completer: 0,
        total_cout: Montant::ZERO,
        total_net: None,
        chiffres: chiffres.into_iter().map(Some).collect(),
        sous_les_brouillons: sous_les_brouillons.iter().map(|p| p.as_ref().map(Chiffres::de).transpose()).collect::<R<Vec<_>>>()?,
        blocs: Vec::new(),
        par_salarie: Vec::new(),
        archivees: paies.iter().map(|p| Ok(archives_employees(std::slice::from_ref(p))?.into_iter().map(AvisVu::phrase).collect())).collect::<R<Vec<_>>>()?,
        avertissements: Vec::new(),
        informations: Vec::new(),
    };
    c.compter();
    c.dire_le_mois();
    Ok(c)
}

impl Calcul {
    /// LA PHRASE DU MOIS (`phrase_du_mois`) : celle qui prime (`phrase_qui_prime`), sinon ce que les chiffres ne comptent
    /// pas (`phrase_des_cartes`).
    fn dire_le_mois(&mut self) {
        self.phrase_du_mois = self.phrase_qui_prime.clone().or_else(|| phrase_des_cartes(self.a_completer, self.par_salarie.is_empty()));
    }

    /// LES CHIFFRES DU MOIS, SOMMES DE CEUX DE SES CARTES (`chiffres`) : par carte (une carte, un engagement), par salarie
    /// (la colonne « Le mois ») et pour le mois ; ses avertissements et informations, ceux des cartes rendues.
    fn compter(&mut self) {
        // Une carte validee qu'on modifie compte au mois telle qu'elle est validee (`sous_les_brouillons`).
        let comptees: Vec<&Chiffres> = self
            .chiffres
            .iter()
            .enumerate()
            .filter_map(|(n, c)| match self.sous_les_brouillons.get(n) {
                Some(Some(validee)) => Some(validee),
                _ => c.as_ref(),
            })
            .collect();
        self.total_cout = comptees.iter().fold(Montant::ZERO, |t, c| t + c.cout_employeur).au_centime();
        self.total_net = net_paye_de(comptees.iter().copied());
        self.blocs = self.chiffres.iter().map(|c| c.as_ref().map(|c| Trois::de(&[c]))).collect();
        let mut salaries: Vec<Vec<&Chiffres>> = Vec::new();
        for c in &comptees {
            match salaries.iter_mut().find(|cs| cs[0].salarie.cle == c.salarie.cle) {
                Some(cs) => cs.push(c),
                None => salaries.push(vec![c]),
            }
        }
        self.par_salarie = salaries
            .iter()
            .map(|cs| {
                let trois = Trois::de(cs);
                ParSalarie {
                    engagements_dit: socle::ecran::compte(cs.len(), "engagement", "engagements"),
                    survol_dit: format!("coût employeur {} · brut {}", socle::texte::euros(trois.cout_employeur), socle::texte::euros(trois.brut)),
                    salarie: cs[0].salarie.clone(),
                    nom: cs[0].nom.clone(),
                    trois,
                }
            })
            .collect();
        self.avertissements = self.archivees.iter().flatten().cloned().collect();
        self.informations = Vec::new();
        for p in self.paies.iter().flatten() {
            if let PaieVue::Calculee(v) = p {
                self.avertissements.extend(v.avertissements.iter().cloned());
                self.informations.extend(v.informations.iter().cloned());
            }
        }
    }
}
