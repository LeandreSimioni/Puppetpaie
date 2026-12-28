//! LES DROITS D'UN INTERMITTENT DEPUIS SES PIECES (`droits-des-pieces`) : une route de l'installation, sans compagnie.
//! La personne pose dans un seul dossier, `mes-pieces/` de l'installation (cree vide s'il manque, comme la boite de
//! l'import), les pieces de tous ses employeurs : bulletins en PDF, AEM en PDF ou deposees, AER Cinéma Spectacle,
//! certificats Congés Spectacles, contrats de travail en PDF. La route les lit par les lecteurs de l'import (`import::tri`,
//! `certificat_lu`, `bulletin_lu`, `aem_lu`, `aem_lu::lire_un_formulaire`, `dsn_aem`, `contrat_lu`), PAR PERSONNE (le NIR), jamais en melant deux
//! personnes : plusieurs NIR, et la route fait choisir la personne (une case a choix), puis ne montre qu'elle. Une
//! personne choisie qu'aucune piece ne porte plus ne compte pas, et la route le dit ; sa case reste, pour la vider.
//!
//! UN CONTRAT NE S'ATTESTE QU'UNE FOIS, CHEZ SON EMPLOYEUR : le registre de l'import (`import::attestes::Registre`)
//! tient les contrats d'un employeur (son Siren, sinon sa raison sociale), un registre par employeur : deux employeurs
//! qui paient le meme jour font deux contrats, jamais un. LES PIECES SE PRENNENT AU GUICHET (`retenues`) : par paquet, de
//! celle qui dit le plus a celle qui dit le moins (le bulletin, l'AEM et l'AER, le certificat), les pieces entieres
//! d'abord ; une piece dont l'engagement est deja la est lue et ecartee, et sa ligne le dit (`ecartee_dite`). Un contrat
//! depose vient apres elles, hors du registre : il s'y confronte par la meme regle (`Registre::pareils`).
//!
//! LES LIGNES PREVUES : la charge peut porter des contrats a venir, saisis a la main (`LignePrevue` : leur fin, des
//! cachets ou des heures, leur nature, un brut facultatif) ; chacune se compte comme une paie, et rien ne s'ecrit. Sans
//! brut, elle compte pour les heures, pas pour l'allocation. Sans piece qui porte une personne, les lignes se comptent
//! seules (« simple pour les simples » : on pose ses bulletins, ou l'on remplit des lignes).
//!
//! L'ANNEXE (artiste, annexe X ; technicien, annexe VIII) : CHAQUE PAIE A LA SIENNE. Une paie des pieces, celle que sa
//! piece dit (la case d'une AEM, le statut ou l'emploi d'un bulletin) ou ses cachets ; une ligne prevue, sa nature
//! (`NatureDUneLigne` : artiste, technicien, enseignement, formation). Une paie qui ne la dit pas prend celle de base :
//! l'annexe de la personne, quand ses paies n'en disent qu'une (`AnnexesDesPaies`) ; sinon, quand elle a des heures, elle
//! ne compte pas, et la reponse demande sa nature (`PaieComptee::annexe_a_demander`). Les heures des deux annexes
//! s'additionnent pour les 507 heures, et L'ANNEXE APPLIQUEE EST CELLE QUI A LE PLUS D'HEURES dans les 12 mois : toute
//! l'activite compte sous elle (annexes VIII et X du 15/11/2024, art. 65 §9 :
//! `plafond-intermittents/unedic-annexe10-convention-20241115.txt` l. 1545-1549, `…annexe8…` l. 1509-1513 ; circulaire
//! Unedic 2018-04, fiche 1, § 2.3.1, `unedic-circulaire-2018-04-annexes-8-10.txt` l. 2232-2272).
//!
//! LES CASES : la route rend les cases de sa charge telles qu'on les saisit (`cases` : libelle, forme, valeur, choix,
//! parties des rangees), chacune tiree de la declaration de son champ ; la page de puppetpaie.fr les dessine, et qui lit
//! la reponse en ligne de commande voit les memes.
//!
//! LE PLAFOND D'UNE PAIE, pour la limite du salaire de reference (art. 11 §3) : quand il ne se connait pas, la paie compte
//! entiere (Leandre, 27/11/2026 : « L'estimation sort toujours ») ; la remarque de la paie le dit, dans le detail. Une
//! paie des pieces qui peut passer sa limite (au-dessus de quatre fois le plus bas plafond possible) et dont le debut
//! du contrat le dirait se demande par la case « Dates d'embauche » (`debuts`) ; une ligne prevue ne dit que sa fin, et
//! rien ne se demande pour elle.
//!
//! DEUX RECHERCHES, UNE A LA FOIS (`CeQuOnCherche` ; Léandre, 26/12/2026 : « ça devrait être un choix au début ») : le chomage,
//! que la suite dit, ou l'indemnite d'un arret maladie ou d'un conge maternite, plus bas ; chacune ne calcule et ne rend que
//! ce qu'elle montre.
//!
//! CE QUE LA ROUTE REND, pour la personne (Léandre, 04/12/2026 : « L'idée c'est que ça soit simple ») : d'abord la
//! reponse, la meme case des l'ouverture (`ReponseDite`) : rien de saisi, ce qu'il faut (le seuil que le moteur connait) ;
//! des paies, les 507 heures sur les 12 mois (365 jours) avant la derniere fin de contrat, lignes prevues comprises
//! (art. 3 ; `droit::allocation::affiliation_des_droits`, compte par le meme code que la route `droits` d'une compagnie,
//! `droit::cumul::Position`, `archives::comptes_de_la_position`) ; une date anniversaire dite dit la readmission : faute
//! des 507 heures, la periode remonte de 30 jours en 30 jours, 42 heures de plus chaque fois, sans passer la fin de
//! contrat qui a ouvert le droit precedent (art. 9 §1 a et b), et la reponse dit alors la periode et les heures
//! exigees. Les heures, en vert, et l'allocation journaliere de son annexe (`droit::allocation`, chaque paie sous sa
//! limite, art. 11 §3) ; ou ce qui manque, jusqu'a quand (la date anniversaire quand elle est a venir, sinon le jour ou
//! la plus ancienne paie sort de la periode) et la part faite. Puis une carte par paie (sa fin, sa nature, les cachets,
//! les heures, le brut, l'employeur), la date anniversaire sous la ligne a saisir, et le depot, avant les paies tant qu'aucune piece n'est
//! deposee, apres elles ensuite ; une ligne par piece (`PieceDite`). Le reste est sous
//! « Avancé » (`AvanceDit`) : l'allocation visee, l'annee de chomage, les dates d'embauche, et
//! ce que la route lit de chaque piece ; le calcul est dans le « i » de la reponse (`ExplicationDite`). Des chiffres, pas un
//! conseil.
//!
//! CE QUI NE SE COMPTE PAS ICI, et la route le dit : une DSN (ses contrats se comptent par leurs AEM ou leurs bulletins),
//! une piece qui ne se lit pas ; et, dans l'estimation, la clause de rattrapage, le differe d'indemnisation.
//! LES ARRETS ET CONGES (`periodes`, une case en rangees sous les paies) se comptent dans `droit` (`droit::cumul`,
//! `NatureDeLaPeriode::regle`) : cinq heures par jour et le salaire annuel de reference (annexes VIII et X, art. 3 §3 et
//! art. 11 §2), ou la periode allongee (art. 3 §4) ; la route ne dit que ce que chaque rangee compte (`periodes_dit`). UNE PIECE QUI NE SE LIT PAS N'EMPECHE PAS LE CALCUL (Léandre,
//! 30/11/2026) : il se fait avec ce qui se lit ; la ligne de la piece dit ce qu'elle est (`pieces_dites`).
//! Un certificat Congés Spectacles dit son brut, sans heures (`contrat_du_certificat`, comme a l'import) : il ne compte
//! que pour un engagement qu'aucune AEM ni aucun bulletin ne dit. Celui d'un technicien compte des jours ; celui d'un artiste, des cachets ou des
//! jours, sans dire lesquels : ni ses cachets ni ses jours ne sont dits. L'un et l'autre ne disent pas leurs heures :
//! elles ne comptent pas zero, la paie ne compte pas, et la ligne de sa piece le dit, avec le geste qui la complete
//! (`RemplirALaMain`), comme pour toute paie lue a qui manque une valeur. L'ALLOCATION S'ESTIME AVEC CE QUI SE LIT.
//!
//! UNE PAIE DES PIECES SE COMPLETE OU SE CORRIGE PAR LA PERSONNE (`corrections`, `CorrectionDUnePaie`) : celle lue sur une
//! image (« Modifier », dans ses paies), et celle a qui manque une valeur (« Remplir à la main », sur la ligne de sa
//! piece). Une valeur dite remplace la valeur lue ; ce que ni la piece ni la personne ne dit reste a demander, et la paie
//! ne compte pas : vide n'est pas zero (seule une ligne prevue, que la personne saisit entiere, compte sans ce qu'elle y
//! laisse vide).
//!
//! UNE PIECE EN IMAGE (un PDF scanne, une photo JPEG ou PNG d'une page ; Léandre, 30/11/2026 : « on essaye au moins
//! d'avoir le brut, le nombre d'heures et tout ça, et le nombre de cachets. On ne la prend pas comme une pièce complète »)
//! : la route la dit (`sur_image`, son nombre de pages), et lit les mots qu'on y a reconnus hors du moteur (`lu_sur_image`)
//! par le lecteur des AEM (`aem_lu::lire_sur_image`, quand la page est son formulaire) ou des bulletins ; elle n'en
//! prend que la periode, les cachets, les heures, les jours et le brut, chacun sur quand la piece le recoupe, a verifier
//! sinon, absent quand il ne se lit pas ou se contredit (`page_de_l_image`, `pris_sur_image`,
//! `bulletin_lu::ce_qu_une_image_dit` ; Léandre, 30/11/2026 : « pense aux salariés qui veulent savoir s'ils ont leurs
//! heures »). UN PDF DONT LE TEXTE NE FAIT LIRE AUCUNE PIECE se lit de meme sur son image (Léandre, 04/12/2026 : « si
//! jamais on n'arrive pas à le lire avec le détecteur de texte, est-ce qu'on peut le faire passer par le détecteur
//! d'images ? ») : une AEM imprimee dont le texte ne porte que les valeurs, ses intitules etant dans l'image du
//! formulaire vierge. Une page lue sur l'image passe au guichet comme une piece a texte de sa sorte (`retenues`), apres
//! elle a rang egal : une valeur qui ne s'y lit pas la fait passer apres les pieces entieres. Ce qu'elle en prend se dit ; chaque valeur a verifier, avec la boite de l'image ou elle se lit
//! (`BoutAVerifier`), que la page montre sous « Avancé ». La paie se corrige et se complete dans ses paies
//! (`corrections` : « Modifier » ouvre sa rangee, remplie de ce qui se lit) ; une valeur dite remplace la valeur lue, et
//! la route dit qu'elle vient de la personne.
//!
//! LE MINIMUM DE LA CONVENTION, POUR UN BULLETIN DEPOSE (Léandre, 28/11/2026, ticket #736) : chaque paie d'un bulletin
//! lu par son texte se confronte a la grille des minima de la convention qu'il imprime, pour le metier que son emploi
//! nomme, par le chemin de l'aide et de l'avertissement d'une compagnie (`minimum_du_bulletin`,
//! `engagement::minima::minimum_d_une_piece`) ; sous le minimum, la ligne de sa piece le dit, chiffres et article a
//! l'appui (`MinimumDit`). Quand le bulletin ne permet pas de comparer, la page ne dit rien et un incident part
//! chez l'editeur, sans rien de personnel (`noter_les_minimums_non_compares`), sauf ce que
//! `engagement::minima::ManqueAuMinimum::va_a_l_editeur` ecarte. Une ligne prevue, une AEM, un certificat,
//! une image ne se comparent pas.
//!
//! L'ANNEE DE CHOMAGE QUI VIENT, quand l'allocation s'estime (Léandre, 27/11/2026 ; `droit::annee_de_chomage`,
//! `annee_dite`) : sans aucun travail, du lendemain de la derniere fin de contrat (ou de la date anniversaire dite, quand
//! elle vient apres) au terme des douze mois qui suivent cette fin, le delai d'attente, les franchises, la participation
//! de 0,93 %, la CSG et la CRDS quand l'allocation brute passe leur plancher (au taux que la personne dit, `csg`, ou
//! sinon du taux plein a l'exoneration) ;
//! ce que rapporte un jour de travail (le salaire moyen de la personne, le chomage en moins ce mois-la, art. 30, et la
//! difference) ; et l'annee si elle ressemble a la derniere (le meme travail aux memes mois, et ce qu'il donne de plus que
//! sans travailler).
//!
//! CE QUE COUTE LE TRAVAIL A L'EMPLOYEUR, sous « Avancé », quand chaque paie des 12 mois le dit sur son bulletin
//! (`CoutDUnePaie` : le total verse par l'employeur, art. R3243-1 14° du code du travail, sinon le brut et les
//! cotisations patronales imprimees ; `cout_du_travail`) : le meme travail paye de moins en plus, et a chaque point ce
//! que l'employeur verse face a ce que la personne recoit (le net, les conges de la caisse, `IndemniteDeConges`, et
//! l'annee de chomage qui vient). Une attestation employeur, une image ou une ligne prevue ne disent pas ce que coute une
//! paie : rien ne s'emprunte a une autre, et sans elles toutes le bloc n'existe pas.
//!
//! L'INDEMNITE D'UN ARRET MALADIE OU D'UN CONGE MATERNITE (tickets #728 et #843, `indemnite_d_une_personne`) : l'arret ou le
//! conge que la personne dit (`ArretDit`), les jours payes par France Travail dans l'annee avant, et les paies de cette annee ;
//! la reponse dit le droit, le montant par jour et les jours, le calcul dans son « i ». Tout se compte par `droit::maladie` et
//! `droit::maternite`, sur les memes paies et les memes periodes indemnisees que le compte des droits.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use droit::allocation::{Affiliation, Allocation, BorneDeLAllocation, Visee};
use droit::annee_de_chomage::{AllocationDuJour, ManqueDeLAnnee, OuvertureDesDroits, PlafondDuCumul, TauxDeCsg, TravailDuMois};
use droit::cumul::{Constantes, Declare, EmployeurDit};
use droit::emplois::AnnexeChomage;
use droit::fiche::{Nir, NumeroObjetSpectacle, Siren};
use engagement::importe::{Attestation, ContratLu};
use import::attestes::{BlocDImport, Registre, Reste};
use import::aem_lu::Formulaire;
use import::reponse::Source;
use import::tri::Sorte;
use socle::date::{Anciennete, DateOuJourEtMois, Duree, Jour, Periode};
use socle::ecran::{ColonneRendue, RangeeRendue, SaisieDuTableau, SorteDeRangee, TableauRendu};
use socle::echec::{Classe, R};
use socle::fichiers::NomDeFichier;
use socle::grandeurs::ecrit::sans_zero::dit;
use socle::grandeurs::{Cachets, Coefficient, Heures, Jours, Montant, MontantUnitaire, Taux};
use socle::mois::Annee;
use socle::texte::euros;

use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Forme, Route};
use crate::declaration::{charge, cle, dit as legende};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Rendu};
use crate::importation::bulletins::{contrat_d_une_image, contrat_de_l_aem, contrat_du_bulletin, contrat_du_certificat, nir_lu, nom_copie};
use crate::importation::lecture::{CeQueDitLaPage, ImageLue, LectureDUnFichier, LectureDuDossier, PageSurSonImage, PdfLu, PdfOuvert, SansSonTexte};

/// Le dossier des pieces d'un intermittent, a la racine de l'installation.
pub const MES_PIECES: NomDeFichier = NomDeFichier::du_moteur("mes-pieces");

/// La route de ce module, et sa fiche.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::DroitsDesPieces,
    geste: "Dire les droits d'un intermittent depuis ses pièces, et son allocation estimée.",
    charge: &ChargeDroitsDesPieces::CHARGE,
    exemple: r#"{"allocation_visee":80,"previsionnel":[{"fin":"2026-12-12","cachets":1,"nature":"artiste","brut":250}]}"#,
    rend: "phrase : la réponse ; ecran : ses blocs dans l'ordre, chacun son est. reponse : heures (faites, ou ce qui \
        manque ; ou le droit à une indemnité), allocation (par jour, après la participation retraite ; ou l'indemnité et \
        ses jours), sous, part (en pourcent), attend (ce qu'il reste à faire), i (dit : le calcul ; textes ; details : \
        les annexes, le salaire de référence, l'estimation A + B + C). paies : un tableau, une ligne par paie, et les \
        cases à remplir : lignes (le travail prévu), corrections, anniversaire, periodes (arrêts et congés). arret : \
        l'arrêt ou le congé dont on cherche l'indemnité. depot : où \
        poser les pièces. pieces : par fichier, marque (lue, a_faire, non_prise), phrase, remplir (ce qui y manque), \
        sur_image (ses mots reconnus partent dans lu_sur_image), compter (la prendre quand même), minimums (une paie \
        sous le minimum de sa convention, et son article). avance : \
        visee (ce qu'il faudrait pour une allocation), annee (l'année de chômage, avec et sans travail), cout (ce que \
        le travail coûte à l'employeur et rapporte), lu_des_pieces (ce qui en est lu, a_verifier)",
    acte: Acte::Lit,
    phrase: 290,
    ecran: Ecran::Lecture,
}];

charge! {
    /// La charge de `droits-des-pieces` : ce que la personne cherche (aucun : le chomage) ; la personne (aucune : la seule des pieces, ou aucune s'il y en a plusieurs),
    /// la date anniversaire (aucune : ce qui manque se compte jusqu'a la sortie de la plus ancienne paie), l'allocation
    /// visee (aucune : rien ne se vise), les lignes prevues (aucune : les pieces seules).
    #[derive(Debug)]
    struct ChargeDroitsDesPieces {
        cherche: Option<CeQuOnCherche> = legende("Ce que vous cherchez", "chomage : les heures et l'allocation ; maladie : l'indemnité d'un arrêt maladie ou d'un congé maternité ; absent : le chômage"),
        personne: Option<Nir> = legende("Personne", "son numéro de sécurité sociale, parmi ceux que portent les pièces ; absent : la seule qu'elles portent ; un numéro qu'elles ne portent plus ne compte pas").rendue(),
        anniversaire: Option<Jour> = legende("Date anniversaire", "celle que France Travail a notifiée ; à venir, les heures qui manquent se comptent jusqu'à elle ; absente \
            ou passée : jusqu'au jour où la plus ancienne paie sort de la période"),
        allocation_visee: Option<Montant> = legende("Je voudrais", "l'allocation journalière qu'on voudrait, en euros par jour ; absente : rien ne se vise"),
        previsionnel: Option<Vec<LignePrevue<DateOuJourEtMois>>> = legende("Lignes prévues", "le travail à venir, une ligne par engagement : sa fin (le jour et le mois suffisent), ses cachets ou ses \
            heures, sa nature (artiste, technicien, enseignement ou formation ; vide, une ligne d'heures ne compte \
            pas), son brut ; rien ne s'écrit"),
        debuts: Option<Vec<DebutDUnContrat>> = legende("Dates d'embauche", "la date d'embauche d'une paie des pièces dont la route la demande (la case Dates d'embauche, ses choix), sous le nom de la paie ; absente : rien n'est dit"),
        csg: Option<TauxDeCsg> = legende("Votre CSG sur le chômage", "le taux de CSG de la personne sur son allocation, selon son revenu fiscal de référence ; elle ne compte que quand l'allocation brute passe le plancher de la CSG ; absente, l'année de chômage se dit du taux plein à l'exonération"),
        lu_sur_image: Option<Vec<PieceLueSurImage>> = legende("Pièces lues sur une image", "les mots reconnus sur les pièces dites sur_image : le fichier, et par page la taille de l'image en pixels \
            et chaque mot avec sa boîte [x0, y0, x1, y1] ; absents, ces pièces ne se lisent pas"),
        corrections: Option<Vec<CorrectionDUnePaie<DateOuJourEtMois>>> = legende("Paies dites par vous", "une paie des pièces corrigée ou complétée : son nom parmi les choix de la case, sa fin, ses cachets, ses \
            heures, son brut ; une valeur vide garde celle qui est lue"),
        periodes: Option<Vec<PeriodeDite>> = legende("Arrêts et congés", "une période indemnisée par la Sécurité sociale, hors d'un contrat : quoi, du, au ; incomplète, elle ne \
            compte pas"),
        jours_france_travail: Option<Jours> = legende("Jours payés par France Travail", "le total des jours de l'attestation des périodes indemnisées, sur les mois civils avant l'arrêt que l'attestation couvre, \
            maladie ou le congé maternité ; absent : le montant de l'indemnité ne se compte pas"),
        compter_quand_meme: Option<Vec<String>> = legende("Compter quand même", "les pièces à compter quand même, par leur nom : une trop ancienne se lit, une écartée passe avant celle \
            qui disait déjà son engagement"),
        au: Option<Jour> = legende("Calculer au", "le jour du calcul, pour refaire un calcul passé : une paie ou une ligne prévue qui finit après ne compte pas ; absent : aujourd'hui"),
    }
}

/// CE QU'ON VIENT CHERCHER SUR LA PAGE DES DROITS (Léandre, 26/12/2026 : « soit on vient chercher ses droits maladie, soit on
/// vient savoir si on est intermittent ») : les memes paies et les memes arrets servent aux deux, chacun son calcul et son
/// ecran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum CeQuOnCherche {
    Chomage,
    Maladie,
}

impl socle::liste::ListeFermee for CeQuOnCherche {
    const TOUTES: &'static [CeQuOnCherche] = &[CeQuOnCherche::Chomage, CeQuOnCherche::Maladie];

    fn code(&self) -> R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> R<&'static str> {
        Ok(match self {
            CeQuOnCherche::Chomage => "Chômage",
            CeQuOnCherche::Maladie => "Maladie, maternité",
        })
    }
}

impl ChargeDroitsDesPieces {
    /// Ce que la personne cherche : la page s'ouvre sur le chomage.
    fn cherchee(&self) -> CeQuOnCherche {
        match self.cherche {
            Some(x) => x,
            None => CeQuOnCherche::Chomage,
        }
    }

    /// Les arrets et conges complets de la charge.
    fn periodes_completes(&self) -> Vec<droit::cumul::PeriodeIndemnisee> {
        self.periodes.iter().flatten().filter_map(|p| p.indemnisee().ok()).collect()
    }

    /// Ce qui manque a chaque arret ou conge de la charge, dans son ordre ; complet, rien.
    fn manques_des_periodes(&self) -> Vec<String> {
        self.periodes.iter().flatten().map(|p| match p.indemnisee() {
            Ok(_) => String::new(),
            Err(manque) => manque,
        }).collect()
    }

    /// LE JOUR DU CALCUL : celui que la personne dit (`au`, sous « Avancé »), aujourd'hui sinon.
    fn jour_du_calcul(&self) -> R<Jour> {
        match self.au {
            Some(j) => Ok(j),
            None => droit::contexte::aujourdhui(),
        }
    }
}

/// UNE PERIODE INDEMNISEE TELLE QUE LA PERSONNE LA SAISIT (la maquette de Léandre, 04/12/2026, ticket #727 : « Quoi »,
/// « Du », « Au ») : sa nature (`droit::cumul::NatureDeLaPeriode`, une liste fermee) et ses jours. Chacune peut etre
/// vide pendant qu'on la saisit : elle ne compte pas, et ce qui se dit sous elle demande ce qui manque
/// (`ce_que_compte_la_periode`). Complete, elle est une `droit::cumul::PeriodeIndemnisee`.
#[derive(Debug, Clone, serde::Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PeriodeDite {
    quoi: Option<droit::cumul::NatureDeLaPeriode>,
    du: Option<Jour>,
    au: Option<Jour>,
}

/// Les cases d'une periode indemnisee, chacune la forme de son type.
const PARTIES_D_UNE_PERIODE: &[crate::catalogue::Partie] = &[
    crate::catalogue::Partie { cle: "quoi", libelle: Affiche::new("Quoi"), forme: Forme::Choix(crate::catalogue::ListeDeChoix::de::<droit::cumul::NatureDeLaPeriode>()), toujours: true },
    crate::catalogue::Partie { cle: "du", libelle: Affiche::new("Du"), forme: Forme::Date, toujours: true },
    crate::catalogue::Partie { cle: "au", libelle: Affiche::new("Au"), forme: Forme::Date, toujours: true },
];

/// Dans la charge, une periode indemnisee est une valeur faite de parties : les periodes, des rangees.
impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for PeriodeDite {
    const FORME: Forme = Forme::Parties(PARTIES_D_UNE_PERIODE);
}

/// Les boutons des periodes indemnisees : celui qui en ajoute une (sous le tableau des paies), et celui qui la retire.
const AJOUTER_UNE_PERIODE: Affiche = Affiche::new("Un arrêt, un congé");
const RETIRER_LA_PERIODE: Affiche = Affiche::new("Retirer");

impl PeriodeDite {
    /// Complete et ses jours dans l'ordre, la periode indemnisee qu'elle dit ; sinon, ce qui lui manque, en mots.
    fn indemnisee(&self) -> Result<droit::cumul::PeriodeIndemnisee, String> {
        let manque: Vec<&str> = [(self.quoi.is_none(), "« Quoi »"), (self.du.is_none(), "« Du »"), (self.au.is_none(), "« Au »")].into_iter().filter(|(m, _)| *m).map(|(_, q)| q).collect();
        match (self.quoi, self.du, self.au) {
            (Some(nature), Some(du), Some(au)) => match Periode::du_au(du, au) {
                Ok(periode) => Ok(droit::cumul::PeriodeIndemnisee { nature, periode }),
                Err(_) => Err(format!("Elle finit le {}, avant de commencer le {} : échangez « Du » et « Au ».", au.jj_mm_aaaa(), du.jj_mm_aaaa())),
            },
            _ => Err(format!("Remplissez {}.", et_dits(&manque))),
        }
    }
}

/// CE QUE COMPTE UNE PERIODE INDEMNISEE `p` dans la position `pos` (`x`, son compte : `droit::cumul::Position::comptes`),
/// en mots, sous sa rangee (la maquette : « compte 600 h (5 h par jour) ») ; ses jours qu'une periode d'avant compte deja
/// se disent, pour que les phrases fassent le total compte.
fn ce_que_compte_la_periode(pos: &droit::cumul::Position, p: &droit::cumul::PeriodeIndemnisee, x: &droit::cumul::CompteDeLaPeriode) -> String {
    use droit::cumul::RegleDeLaPeriode;
    let toute = x.jours.jours_a_ecrire() == p.periode.duree().jours_a_ecrire();
    let par_jour = dit(pos.constantes.heures_par_jour_indemnise);
    let deja = match x.deja.nulle() {
        true => String::new(),
        false => format!(", {} déjà comptés par une autre période", x.deja),
    };
    match (x.regle, x.jours.nulle(), x.deja.nulle()) {
        (RegleDeLaPeriode::SansDroitOuvert, _, _) => "ne compte qu'après un premier droit ouvert d'artiste ou de technicien : dites votre date anniversaire".to_string(),
        (_, true, true) => "hors de la période comptée : elle ne compte pas".to_string(),
        (_, true, false) => format!("ses {} dans la période sont déjà comptés par une autre période : elle ne compte rien de plus", x.deja),
        (RegleDeLaPeriode::CinqHeuresParJour { .. }, false, _) if toute => format!("compte {} h ({} h par jour)", dit(x.heures), par_jour),
        (RegleDeLaPeriode::CinqHeuresParJour { .. }, false, _) => format!("compte {} h ({} h par jour, {} sur {} dans la période{})", dit(x.heures), par_jour, x.jours, p.periode.duree(), deja),
        (RegleDeLaPeriode::AllongeLaPeriode, false, true) => format!("allonge la période de {}", x.jours),
        (RegleDeLaPeriode::AllongeLaPeriode, false, false) => format!("allonge la période de {} ({} déjà comptés par une autre période)", x.jours, x.deja),
    }
}

/// UNE PAIE DES PIECES DITE PAR LA PERSONNE (Léandre, 30/11/2026 : « permets aux gens de modifier, de remplir ou de
/// compléter ») : la paie, par le nom que la route lui donne (`Attestee::piece` : le fichier pose, sa page), et ce que la
/// personne y dit. Une valeur dite remplace celle qui se lit ; vide, la valeur lue reste. Sa rangee s'ouvre dans ses
/// paies (« Modifier », `tableau_des_paies`) ou depuis la ligne de sa piece (`RemplirALaMain`), remplie de ce qui se lit.
/// Elle s'ecrit aussi dans la valeur de sa case, ses nombres tels qu'on les lit (`a_lire`). Sa fin, telle que la charge la
/// porte, peut taire son annee (`F` : `DateOuJourEtMois`) ; la route la complete (`Ecartees`) : ailleurs, un jour.
///
/// Paie des pièces que la personne dit dans `droits-des-pieces` : lue sur une image, ou à qui manque une valeur : la
/// paie par son nom, sa fin, ses cachets, ses heures, son brut ; une valeur dite remplace la valeur lue : la charge
/// `corrections`) ; une paie des pièces qui se corrige, telle que le tableau la montre (ce qui s'en lit, le rang de sa
/// correction) ; « Remplir à la main » une telle paie depuis la ligne de sa pièce (la rangée qu'il pose, ce que les
/// pièces en disent, les cases à saisir) ; une valeur à vérifier, avec la boîte de l'image où elle se lit et la
/// question ; `PaieACorriger` ; `RemplirALaMain` ; `BoutAVerifier`.
#[derive(Debug, Clone, serde::Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CorrectionDUnePaie<F = Jour> {
    paie: String,
    fin: Option<F>,
    #[serde(serialize_with = "a_lire")]
    cachets: Option<Cachets>,
    #[serde(serialize_with = "a_lire")]
    heures: Option<Heures>,
    #[serde(serialize_with = "en_euros_a_lire")]
    brut: Option<Montant>,
}

/// UN MONTANT DANS LA VALEUR D'UNE CASE, au centime comme le bulletin l'imprime (« 1 244,20 »,
/// `socle::texte::chiffres_en_euros`), que `tapee` relit tel quel. Vide, `null`.
fn en_euros_a_lire<S: serde::Serializer>(m: &Option<Montant>, s: S) -> Result<S::Ok, S::Error> {
    match m {
        Some(m) => s.serialize_str(&socle::texte::chiffres_en_euros(*m)),
        None => s.serialize_none(),
    }
}

/// Les cases d'une paie dite par la personne, chacune la forme de son type ; la paie se choisit parmi celles qui se
/// corrigent.
const PARTIES_D_UNE_CORRECTION: &[crate::catalogue::Partie] = &[
    crate::catalogue::Partie { cle: "paie", libelle: Affiche::new("Paie"), forme: Forme::ChoixRendu, toujours: true },
    crate::catalogue::Partie { cle: "fin", libelle: Affiche::new("Fin"), forme: Forme::DateOuJourEtMois, toujours: true },
    crate::catalogue::Partie { cle: "cachets", libelle: Affiche::new("Cachets"), forme: Forme::Nombre, toujours: true },
    crate::catalogue::Partie { cle: "heures", libelle: Affiche::new("Heures"), forme: Forme::Nombre, toujours: true },
    crate::catalogue::Partie { cle: "brut", libelle: Affiche::new("Brut"), forme: Forme::Montant, toujours: true },
];

/// Dans la charge, une paie dite par la personne est une valeur faite de parties : les corrections, des rangees.
impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for CorrectionDUnePaie<DateOuJourEtMois> {
    const FORME: Forme = Forme::Parties(PARTIES_D_UNE_CORRECTION);
}

/// Les boutons d'une paie qui se corrige dans ses paies : celui qui ouvre sa rangee, remplie de ce qui se lit, et celui
/// qui la referme (la paie revient a ce qui se lit).
const MODIFIER_LA_PAIE: Affiche = Affiche::new("Modifier");
const REVENIR_A_LA_LECTURE: Affiche = Affiche::new("Revenir à ce qui est lu");

/// LES PARTIES QU'OUVRE LA RANGEE D'UNE PAIE QUI SE CORRIGE, sous les colonnes du tableau des paies. Ni ses jours : ils ne
/// comptent pas les heures ; lus sur la piece, l'annee de chomage les prend, sinon elle ne les compte pas, et rien ne
/// les demande (Léandre, 05/12/2026 : « on met pas de cases, mais par contre, on met le calcul dedans », « soit on peut
/// les lire, soit on les compte pas »). La fin reste sous sa colonne ; les autres se saisissent ensemble, chacune sous son libelle (le
/// rapport d'essai du 04/12/2026 : sous les colonnes, « 0 | 16 | Jours 4 » se lisait mal).
const SOUS_LEUR_COLONNE: &[&str] = &["fin"];
const EN_GRILLE: &[&str] = &["cachets", "heures", "brut"];

/// L'unite qui suit la saisie d'un brut, dans une rangee du tableau des paies.
fn unites_des_rangees() -> BTreeMap<&'static str, socle::ecran::UniteDUnePartie> {
    BTreeMap::from([(cle!(LignePrevue, brut), socle::ecran::UniteDUnePartie::Euro)])
}

/// UNE PAIE DES PIECES QUI SE CORRIGE (lue sur une image, ou a qui manque une valeur) : ce qui s'en lit (la rangee que
/// « Modifier » ou « Remplir à la main » ouvre, `CorrectionDUnePaie`), et le rang de sa correction dans la charge, quand
/// elle y est.
#[derive(Debug, Clone)]
struct PaieACorriger {
    lue: CorrectionDUnePaie,
    correction: Option<usize>,
}

/// UNE VALEUR A VERIFIER D'UNE PAGE LUE SUR UNE IMAGE (Léandre, 30/11/2026 : « demander de valider que c'est bien ça qui
/// est écrit, en montrant un petit bout de l'image là où ça doute ») : la page, ce qui est lu, pourquoi il est a verifier,
/// la boite de l'image ou il se lit (en pixels de l'image de la page, comme les mots de `lu_sur_image` ; aucune : rien
/// ne s'y retrouve), et la question. La page de puppetpaie.fr en decoupe le bout de son image, et le montre.
#[derive(Debug, Clone, Serialize)]
struct BoutAVerifier {
    page: usize,
    lu: String,
    pourquoi: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    boite: Option<[u32; 4]>,
    question: &'static str,
}

/// La question d'un bout a verifier.
const C_EST_BIEN_CA: &str = "C'est bien ça ? Sinon, corrigez-le dans vos paies (« Modifier »).";

/// UNE PIECE EN IMAGE, LUE HORS DU MOTEUR (Léandre, 30/11/2026 : « si jamais c'est une image, on essaye au moins d'avoir
/// le brut, le nombre d'heures et tout ça, et le nombre de cachets ») : le fichier pose dans `mes-pieces/`, et ses mots
/// reconnus (`import::lu_sur_image`). La reconnaissance (l'OCR) est le confort de la main, comme rendre une image : elle
/// ne decide rien ; c'est la route qui lit ces mots, par le lecteur des AEM ou des bulletins (`page_de_l_image`).
pub(crate) use import::lu_sur_image::{MotLuSurImage, PageLueSurImage, PieceLueSurImage};

/// Dans la charge, une piece lue sur une image est un objet.
impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for PieceLueSurImage {
    const FORME: Forme = Forme::Objet;
}

/// LE DEBUT DU CONTRAT D'UNE PAIE DES PIECES, que la route demande quand le plafond de la paie ne se connait pas et que
/// son brut peut passer sa limite (art. 11 §3) : la paie, par le nom que la route rend (les choix de sa case), et la
/// date. Une ligne prevue dit le sien dans sa ligne (`LignePrevue::debut`).
#[derive(Debug, Clone, serde::Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct DebutDUnContrat {
    paie: String,
    debut: Jour,
}

/// Les cases du debut du contrat d'une paie : la paie, parmi celles que sa case offre, et la date.
const PARTIES_D_UN_DEBUT: &[crate::catalogue::Partie] = &[
    crate::catalogue::Partie { cle: "paie", libelle: Affiche::new("Paie"), forme: Forme::ChoixRendu, toujours: true },
    crate::catalogue::Partie { cle: "debut", libelle: Affiche::new("Embauche le"), forme: Forme::Date, toujours: true },
];

/// Dans la charge, le debut du contrat d'une paie est une valeur faite de parties : les debuts, des rangees.
impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for DebutDUnContrat {
    const FORME: Forme = Forme::Parties(PARTIES_D_UN_DEBUT);
}

/// UNE LIGNE PREVUE : un contrat a venir, saisi a la main pour un previsionnel. Sa fin seule (la ligne declaree se situe
/// par elle, `droit::cumul::Declare` ; son debut ne se demande pas, Léandre, 27/11/2026 : « on s'en fiche ») ; des
/// cachets ou des heures ; sa nature (`NatureDUneLigne` ; vide, elle se demande : `PaieComptee::annexe_ou`) ; son brut,
/// facultatif (sans lui, la ligne compte pour les heures, pas pour l'allocation).
/// Elle s'ecrit aussi dans la valeur de sa case (`cases`), ses nombres tels qu'on les lit (`a_lire`). Sa fin, telle que la
/// charge la porte, peut taire son annee (`F` : `DateOuJourEtMois`) ; la route la complete (`Ecartees`) : ailleurs, un
/// jour.
///
/// Contrat prévu d'un intermittent, saisi pour un prévisionnel : la charge de `droits-des-pieces`) ; sa nature, une
/// liste fermée (artiste, technicien, enseignement, formation.
#[derive(Debug, Clone, serde::Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct LignePrevue<F = Jour> {
    fin: F,
    #[serde(serialize_with = "a_lire")]
    cachets: Option<Cachets>,
    #[serde(serialize_with = "a_lire")]
    heures: Option<Heures>,
    nature: Option<NatureDUneLigne>,
    #[serde(serialize_with = "a_lire")]
    brut: Option<Montant>,
}

/// LA NATURE D'UNE LIGNE PREVUE (Léandre, 27/11/2026 : « un seul déroulant : Artiste, Technicien, Enseignement,
/// Formation ») : ses heures ou ses cachets comptent sous elle. Artiste ou technicien : l'activite d'une annexe (X ou
/// VIII), pour les 507 heures, le choix de l'annexe et l'allocation. Enseignement ou formation : des heures seulement,
/// que les annexes assimilent a du travail sous leur plafond (art. 3 §1) ; elles ne se comptent sous aucune annexe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum NatureDUneLigne {
    Artiste,
    Technicien,
    Enseignement,
    Formation,
}

impl NatureDUneLigne {
    /// L'annexe dont elle est l'activite ; aucune : l'enseignement et la formation.
    fn annexe(self) -> Option<AnnexeChomage> {
        match self {
            NatureDUneLigne::Artiste => Some(AnnexeChomage::X),
            NatureDUneLigne::Technicien => Some(AnnexeChomage::Viii),
            NatureDUneLigne::Enseignement | NatureDUneLigne::Formation => None,
        }
    }

    /// La nature d'une annexe.
    fn de_l_annexe(a: AnnexeChomage) -> NatureDUneLigne {
        match a {
            AnnexeChomage::X => NatureDUneLigne::Artiste,
            AnnexeChomage::Viii => NatureDUneLigne::Technicien,
        }
    }
}

/// La nature d'une ligne est une liste fermee : la charge l'ecrit par son code (`artiste`…), l'ecran la fait choisir.
impl socle::liste::ListeFermee for NatureDUneLigne {
    const TOUTES: &'static [NatureDUneLigne] = &[NatureDUneLigne::Artiste, NatureDUneLigne::Technicien, NatureDUneLigne::Enseignement, NatureDUneLigne::Formation];

    fn code(&self) -> R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> R<&'static str> {
        Ok(self.dite())
    }
}

impl NatureDUneLigne {
    /// Son nom court, sans l'annexe : ce que le tableau des paies et la reponse en montrent.
    fn en_court(self) -> &'static str {
        match self {
            NatureDUneLigne::Artiste => "Artiste",
            NatureDUneLigne::Technicien => "Technicien",
            NatureDUneLigne::Enseignement => "Enseignement",
            NatureDUneLigne::Formation => "Formation",
        }
    }

    /// Son libelle : ce que la liste deroulante en montre.
    fn dite(self) -> &'static str {
        match self {
            NatureDUneLigne::Artiste => "Artiste (annexe 10)",
            NatureDUneLigne::Technicien => "Technicien (annexe 8)",
            NatureDUneLigne::Enseignement => "Enseignement",
            NatureDUneLigne::Formation => "Formation",
        }
    }
}

/// UN NOMBRE DANS LA VALEUR D'UNE CASE, tel qu'on le lit et qu'on le retape (`socle::texte::virgule` : « 2,5 »,
/// « 1250 ») ; la charge le relit comme tout nombre tape (`lu::tapee`). Vide, `null`.
fn a_lire<G: socle::grandeurs::Grandeur, S: serde::Serializer>(g: &Option<G>, s: S) -> Result<S::Ok, S::Error> {
    match g {
        Some(g) => s.serialize_str(&socle::texte::virgule(*g)),
        None => s.serialize_none(),
    }
}

/// Les cases d'une ligne prevue, chacune la forme de son type.
const PARTIES_D_UNE_LIGNE_PREVUE: &[crate::catalogue::Partie] = &[
    crate::catalogue::Partie { cle: "fin", libelle: Affiche::new("Fin"), forme: Forme::DateOuJourEtMois, toujours: true },
    crate::catalogue::Partie { cle: "cachets", libelle: Affiche::new("Cachets"), forme: Forme::Nombre, toujours: true },
    crate::catalogue::Partie { cle: "heures", libelle: Affiche::new("Heures"), forme: Forme::Nombre, toujours: true },
    crate::catalogue::Partie { cle: "nature", libelle: Affiche::new("Nature"), forme: Forme::Choix(crate::catalogue::ListeDeChoix::de::<NatureDUneLigne>()), toujours: true },
    crate::catalogue::Partie { cle: "brut", libelle: Affiche::new("Brut"), forme: Forme::Montant, toujours: true },
];

/// Dans la charge, une ligne prevue est une valeur faite de parties : les lignes, des rangees.
impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for LignePrevue<DateOuJourEtMois> {
    const FORME: Forme = Forme::Parties(PARTIES_D_UNE_LIGNE_PREVUE);
}

/// Le bouton qui retire une ligne prevue (une ligne vide attend toujours en bas du tableau), et ceux d'une date
/// d'embauche.
const RETIRER_LA_LIGNE: Affiche = Affiche::new("Retirer la ligne");
const AJOUTER_UNE_EMBAUCHE: Affiche = Affiche::new("Ajouter une date d'embauche");
const RETIRER_LA_DATE: Affiche = Affiche::new("Retirer la date d'embauche");

/// LES LIGNES PREVUES SANS PIECE : quand aucune piece ne porte de personne, les lignes de la charge se comptent seules, sous
/// cette cle (celle de `droit::cumul::Declare`, que la position range ; elle ne se montre pas).
const LIGNES_SEULES: &str = "lignes prévues";

/// LE CHAMP `nom` DE LA CHARGE, tel que sa declaration le dit (son libelle, sa forme, son sens) : une case que la route rend
/// pour lui en porte la forme et les mots, jamais une copie.
fn champ(nom: &'static str) -> R<crate::catalogue::Champ> {
    match ChargeDroitsDesPieces::CHARGE.champs.iter().find(|c| c.champ.nom == nom) {
        Some(c) => Ok(c.champ),
        None => Err(socle::echec::erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("La charge de droits-des-pieces n'a pas de champ {}."), nom))),
    }
}

/// LA CASE D'UN CHAMP D'UNE SEULE VALEUR de la charge, avec ce que la charge y porte : son libelle et sa forme sont ceux
/// de la declaration ; sans aide, son libelle se comprend seul (Léandre, 27/11/2026 : « supprime 1 et 2 ») : le sens du
/// champ reste dans la charge (`moteur routes`).
fn case_simple(nom: &'static str, valeur: Option<socle::ecriture::ValeurDeCase>) -> R<crate::fiches::CaseDeLaFiche<&'static str>> {
    let c = champ(nom)?;
    Ok(crate::fiches::CaseDeLaFiche::de_la_boite(nom, c.libelle, c.forme, "", valeur))
}

/// LA CASE DES RANGEES D'UN CHAMP de la charge (les dates d'embauche) : ses parties, ce que la charge y porte, le bouton
/// qui ajoute une rangee et celui qui en retire une ; sans aide, comme `case_simple`.
fn case_en_rangees(nom: &'static str, valeur: Option<socle::ecriture::ValeurDeCase>, parties: Vec<crate::fiches::PartieDeLaFiche>, ajouter: Affiche, retirer: Affiche) -> R<crate::fiches::CaseDeLaFiche<&'static str>> {
    let c = champ(nom)?;
    Ok(crate::fiches::CaseDeLaFiche::de_rangees(nom, c.libelle, valeur, parties).ajoutant(ajouter).retirant(retirer))
}

/// Le depot des pieces, tel que l'ecran le dit.
const DEPOSER: &str = "Déposer mes bulletins";

/// Ce qui se dit sous l'allocation visee, et le bouton qui vide sa case.
const PAR_JOUR: &str = "€ par jour";
const REINITIALISER: &str = "Réinitialiser";

/// L'ECRAN DES DROITS, BLOC PAR BLOC, dans l'ordre ou il se lit (la maquette de Léandre, 04/12/2026 : la reponse
/// d'abord, la meme boite des l'ouverture ; les paies ; le depot et la liste des pieces ; tout le reste sous « Avancé ») ;
/// chaque case porte ce que la charge y dit, ses nombres tels qu'on les lit (`a_lire`).
/// - Ce que la personne cherche (`CeQuOnCherche`) ; la personne, quand elle se choisit ; la reponse (`reponse`, sans calcul
///   ce qu'il y a a faire) ;
/// - qui cherche son indemnite : son arret (`ArretDit`) et ses jours payes par France Travail ;
/// - avec un calcul (`CalculDesDroits`), le tableau des paies, ou les lignes prevues se saisissent (leur nature montre
///   l'annexe de base pour une ligne qui ne la dit pas), et la date anniversaire sous elles ; sans calcul, le tableau
///   vide quand aucune piece ne porte de personne (`sans_personne`), sinon la date anniversaire seule ;
/// - le depot ; les pieces deposees, une ligne chacune (`pieces_dites`) ;
/// - « Avancé » (`AvanceDit`), quand il range quelque chose : le jour du calcul, l'allocation visee quand une allocation s'estime ou que la
///   charge en dit une, l'annee de chomage, les dates d'embauche quand la route en demande ou que la charge en dit,
///   et ce qui est lu de chaque piece.
/// La personne se choisit quand les pieces en portent plusieurs ou que la charge en dit une, meme qu'elles ne portent
/// plus (`personnes` : ses choix, celles des pieces, et ce qui se dit sous elle ; on la vide pour en sortir).
#[allow(clippy::too_many_arguments)]
fn ecran(
    ecartees: &Ecartees,
    personnes: Option<(Vec<crate::ouverture::Choix>, Vec<String>)>,
    reponse: ReponseDite,
    calcul: Option<CalculDesDroits>,
    sans_personne: bool,
    dossier: PathBuf,
    pieces: DitDesPieces,
    attestees: &[Attestee],
) -> R<Vec<BlocDesDroits>> {
    use socle::ecriture::ValeurDeCase;
    use socle::liste::ListeFermee;
    let c = &ecartees.lue;
    let chomage = c.cherchee() == CeQuOnCherche::Chomage;
    let cherches = CeQuOnCherche::TOUTES.iter().map(|x| Ok(crate::ouverture::Choix::de(x.code()?, x.libelle()?))).collect::<R<Vec<_>>>()?;
    let mut ecran = vec![BlocDesDroits::Case(case_simple(cle!(ChargeDroitsDesPieces, cherche), ValeurDeCase::de(&c.cherchee()))?.offrant(cherches))];
    let cle_personne = cle!(ChargeDroitsDesPieces, personne);
    // Sans personne a offrir (aucune piece n'en nomme), la case ne s'ouvre que pour dire ce qui y etait mal ecrit.
    let ouverte = match personnes {
        Some(p) => Some(p),
        None if ecartees.cases.contains_key(cle_personne) => Some((Vec::new(), Vec::new())),
        None => None,
    };
    if let Some((offerts, dit)) = ouverte {
        let case = case_simple(cle_personne, c.personne.as_ref().and_then(ValeurDeCase::de))?;
        ecran.push(BlocDesDroits::Case(case.offrant(offerts).disant(dit.into_iter().chain(ecartees.sous(cle_personne)).collect())));
    }
    ecran.push(BlocDesDroits::Reponse(reponse));
    let cle_anniversaire = cle!(ChargeDroitsDesPieces, anniversaire);
    let anniversaire = case_simple(cle_anniversaire, c.anniversaire.as_ref().and_then(ValeurDeCase::de))?
        .aidant("Celle que France Travail vous a notifiée, si vous en avez une.")
        .disant(ecartees.sous(cle_anniversaire));
    let depot = BlocDesDroits::Depot(DepotDit { dossier, libelle: DEPOSER, aide: crate::ecran::GLISSER_OU_CLIQUER });
    // Les lignes prevues : leurs parties et ce que la charge en dit ; elles se saisissent dans le tableau des paies, qui
    // dit ou chacune se pose, et ses boutons (`tableau_des_paies`). Leur nature se choisit parmi ses quatre valeurs ;
    // vide, elle reste vide, avant comme apres un depot (`PaieComptee::annexe_ou`) : la rangee dit de la choisir.
    let nom = cle!(ChargeDroitsDesPieces, previsionnel);
    let natures = NatureDUneLigne::TOUTES.iter().map(|n| Ok(crate::ouverture::Choix::de(n.code()?, n.libelle()?))).collect::<R<Vec<_>>>()?;
    let parties = PARTIES_D_UNE_LIGNE_PREVUE
        .iter()
        .map(|p| match p.cle {
            "nature" => crate::fiches::PartieDeLaFiche::de(p, Some(natures.clone())),
            _ => crate::fiches::PartieDeLaFiche::de(p, None),
        })
        .collect();
    let champ_des_lignes = champ(nom)?;
    let lignes = crate::fiches::CaseDeLaFiche::de_rangees(nom, champ_des_lignes.libelle, Some(&ecartees.lignes).filter(|v| !v.is_empty()).and_then(ValeurDeCase::de), parties);
    // LES PAIES DITES PAR VOUS se corrigent dans le tableau : leur case est toujours avec lui, comme celle des lignes
    // prevues, et porte ce que la charge y dit, meme quand sa paie ne se lit pas (ou pas encore : une image qui se
    // relit) ; la paie se choisit parmi celles qui se corrigent (`a_corriger`, aucune sans calcul).
    let corrections = |a_corriger: Vec<crate::ouverture::Choix>| -> R<crate::fiches::CaseDeLaFiche<&'static str>> {
        let parties = PARTIES_D_UNE_CORRECTION
            .iter()
            .map(|p| crate::fiches::PartieDeLaFiche::de(p, (p.forme == Forme::ChoixRendu).then(|| a_corriger.clone())))
            .collect();
        let nom = cle!(ChargeDroitsDesPieces, corrections);
        Ok(crate::fiches::CaseDeLaFiche::de_rangees(nom, champ(nom)?.libelle, Some(&ecartees.corrections).filter(|v| !v.is_empty()).and_then(ValeurDeCase::de), parties))
    };
    // Ce qui ne se lit pas dans une paie modifiee se dit au-dessus du tableau ; dans une ligne prevue, sous elle.
    // Elle nomme sa paie quand elle se lit parmi celles qui se corrigent (`paies_en_mots`).
    let corrections_ecartees = |paies_en_mots: &BTreeMap<String, String>| -> Vec<String> {
        ecartees
            .des_rangees(cle!(ChargeDroitsDesPieces, corrections))
            .map(|(r, p)| match ecartees.paies_des_corrections.get(&r).and_then(|id| paies_en_mots.get(id)) {
                Some(la_paie) => format!("Votre modification de {} ne compte pas encore. {}", la_paie, p),
                None => format!("Votre modification d'une paie ne compte pas encore. {}", p),
            })
            .collect()
    };
    let sous_les_lignes = |gardees: Vec<String>| ecartees.sous_chaque_rangee(nom, &ecartees.rangs_des_lignes, gardees);
    let sous_les_periodes = |gardees: Vec<String>| ecartees.sous_chaque_rangee(cle!(ChargeDroitsDesPieces, periodes), &ecartees.rangs_des_periodes, gardees);
    // LES ARRETS ET CONGES : leur nature se choisit dans sa liste fermee ; leurs rangees s'ajoutent sous le tableau.
    let nom_des_periodes = cle!(ChargeDroitsDesPieces, periodes);
    let quoi = droit::cumul::NatureDeLaPeriode::TOUTES.iter().map(|n| Ok(crate::ouverture::Choix::de(n.code()?, n.libelle()?))).collect::<R<Vec<_>>>()?;
    let parties_des_periodes =
        PARTIES_D_UNE_PERIODE.iter().map(|p| crate::fiches::PartieDeLaFiche::de(p, matches!(p.forme, Forme::Choix(_)).then(|| quoi.clone()))).collect();
    let periodes = case_en_rangees(nom_des_periodes, c.periodes.as_ref().and_then(ValeurDeCase::de), parties_des_periodes, AJOUTER_UNE_PERIODE, RETIRER_LA_PERIODE)?;
    // LES DATES D'EMBAUCHE : la paie se choisit parmi celles dont la route demande le debut (`embauches`) ; la case se
    // rend quand une paie le demande, ou que la charge en dit, avec ou sans calcul.
    let cle_debuts = cle!(ChargeDroitsDesPieces, debuts);
    let debuts_ecartes: Vec<String> = ecartees.des_rangees(cle_debuts).map(|(_, p)| p.clone()).collect();
    let dit_des_debuts = c.debuts.as_ref().is_some_and(|d| !d.is_empty()) || !debuts_ecartes.is_empty();
    let debuts = |embauches: Vec<crate::ouverture::Choix>, dit: Vec<String>| -> R<crate::fiches::CaseDeLaFiche<&'static str>> {
        let parties = PARTIES_D_UN_DEBUT
            .iter()
            .map(|p| crate::fiches::PartieDeLaFiche::de(p, (p.forme == Forme::ChoixRendu).then(|| embauches.clone())))
            .collect();
        Ok(case_en_rangees(cle_debuts, c.debuts.as_ref().and_then(ValeurDeCase::de), parties, AJOUTER_UNE_EMBAUCHE, RETIRER_LA_DATE)?.disant(dit.into_iter().chain(debuts_ecartes.iter().cloned()).collect()))
    };
    // Ce qui se range sous « Avancé », dans l'ordre : d'abord le jour du calcul, pour refaire un calcul passé (Léandre,
    // 05/12/2026 : « simple pour les simple c'est une regle hyper importante pour moi ») ; une indemnite ne l'offre pas,
    // et ne le montre que quand la charge le dit.
    let cle_au = cle!(ChargeDroitsDesPieces, au);
    let mut avance = Vec::new();
    if chomage || c.au.is_some() || ecartees.cases.contains_key(cle_au) {
        avance.push(BlocDesDroits::Case(case_simple(cle_au, c.au.as_ref().and_then(ValeurDeCase::de))?.disant(ecartees.sous(cle_au))));
    }
    let mut a_faire = BTreeMap::new();
    let mut trop_anciennes = BTreeMap::new();
    let mut veille = None;
    let mut guichet = Guichet::default();
    let mut du_chomage = None;
    let (mut dit_des_lignes, mut dit_des_periodes, mut mots) = (Vec::new(), Vec::new(), BTreeMap::new());
    let (mut tableau, mut choix_a_corriger) = (None, Vec::new());
    let cle_visee = cle!(ChargeDroitsDesPieces, allocation_visee);
    if let Some(x) = calcul {
        a_faire = x.a_faire;
        trop_anciennes = x.trop_anciennes;
        veille = x.veille;
        guichet = x.guichet;
        du_chomage = x.chomage;
        (dit_des_lignes, dit_des_periodes, mots) = (x.sous_les_lignes, x.periodes_dit, x.paies_en_mots);
        (tableau, choix_a_corriger) = (Some(x.paies), x.a_corriger);
    }
    // Les arrets et conges : sous les paies de qui compte ses heures, chacun avec ce qu'il compte ; en tete, pour
    // l'indemnite que l'un d'eux ouvre, chacun avec ce qui lui manque, meme sans paie.
    let periodes_dit = sous_les_periodes(match chomage {
        true => dit_des_periodes,
        false => c.manques_des_periodes(),
    });
    let (sous_les_paies, sous_la_reponse) = match chomage {
        true => (Some((periodes, periodes_dit)), None),
        false => (None, Some(ArretDit { titre: VOTRE_ARRET, periodes, periodes_dit })),
    };
    if let Some(a) = sous_la_reponse {
        ecran.push(BlocDesDroits::Arret(a));
        ecran.push(BlocDesDroits::Case(case_france_travail(ecartees)?));
    }
    let tableau = match tableau {
        None if sans_personne => Some(tableau_des_paies(&[], &[], None, None, ecartees)?),
        t => t,
    };
    let paies = match tableau {
        Some(tableau) => {
            let (periodes, periodes_dit) = match sous_les_paies {
                Some((p, dit)) => (Some(p), dit),
                None => (None, Vec::new()),
            };
            Some(BlocDesDroits::Paies(PaiesDites {
                tableau,
                lignes: lignes.disant(corrections_ecartees(&mots)),
                corrections: corrections(choix_a_corriger)?,
                anniversaire: chomage.then_some(anniversaire),
                periodes,
                periodes_dit,
                sous_les_lignes: sous_les_lignes(dit_des_lignes),
                completees: ecartees.completees.clone(),
            }))
        }
        None => chomage.then_some(BlocDesDroits::Case(anniversaire)),
    };
    let mut embauches = (Vec::new(), Vec::new());
    if let Some(x) = du_chomage {
        if x.visee_offerte || c.allocation_visee.is_some() || ecartees.cases.contains_key(cle_visee) {
            let remplie = c.allocation_visee.is_some() || ecartees.cases.contains_key(cle_visee);
            let reinitialiser = remplie.then_some(REINITIALISER);
            let valeur = c.allocation_visee.map(|m| ValeurDeCase::texte(socle::texte::virgule(m)));
            let case = case_simple(cle_visee, valeur)?.disant(ecartees.sous(cle_visee));
            avance.push(BlocDesDroits::Visee(ViseeDite { case, unite: PAR_JOUR, reponse: x.visee, reinitialiser }));
        }
        avance.extend(x.annee.map(|a| BlocDesDroits::Annee(Box::new(a))));
        avance.extend(x.cout.map(|a| BlocDesDroits::Cout(Box::new(a))));
        embauches = (x.embauches, x.demande.into_iter().chain(x.debuts_dit).collect());
    }
    // Sans calcul, la case des dates d'embauche porte encore ce que la charge y dit (sa paie ne se lit pas, ou pas
    // encore : des pieces qui se redeposent apres un rechargement), comme celle des paies dites par vous. Elles ne
    // changent que l'allocation.
    if chomage && (!embauches.0.is_empty() || dit_des_debuts) {
        avance.push(BlocDesDroits::Case(debuts(embauches.0, embauches.1)?));
    }
    // LE DEPOT, avant les paies tant qu'aucune piece n'est deposee (sur un telephone, il se voit sans passer un tableau
    // vide) ; apres elles ensuite.
    let au = c.jour_du_calcul()?;
    let dernier = match veille {
        Some(v) => au.min(v),
        None => au,
    };
    let (pieces, lu) = pieces_dites(pieces, attestees, a_faire, trop_anciennes, &guichet, dernier);
    match pieces {
        None => {
            ecran.push(depot);
            ecran.extend(paies);
        }
        Some(p) => {
            ecran.extend(paies);
            ecran.extend([depot, BlocDesDroits::Pieces(p)]);
        }
    }
    if let Some(l) = lu {
        avance.push(BlocDesDroits::LuDesPieces(l));
    }
    if !avance.is_empty() {
        ecran.push(BlocDesDroits::Avance(AvanceDit { libelle: AVANCE, blocs: avance }));
    }
    Ok(ecran)
}

pub fn route(inst: &Path, nom: Route, charge: &Charge) -> R<Rendu> {
    match nom {
        Route::DroitsDesPieces => {
            let (douces, en_rangees) = tapees();
            en_json(droits_des_pieces(inst, Ecartees::de(charge.lire_en_ecartant(&douces, &en_rangees)?)?)?)
        }
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

// ------------------------------------------------------------------ ce qui est tape et ne se lit pas

/// LES CASES QUE LA PERSONNE TAPE : une valeur qui ne s'y lit pas s'ecarte seule (`Charge::lire_en_ecartant`), avec sa
/// rangee, et la route dit sous la case quoi y mettre : une case fausse ne vide pas la reponse (AGENTS, « Le logiciel
/// est doux »). Les mots reconnus sur une image (`lu_sur_image`), que la page envoie sans qu'on les tape, se lisent
/// stricts. Celles d'une seule valeur, puis les listes de rangees ; une modification ecartee garde le nom de sa paie, que
/// sa phrase dit.
fn tapees() -> ([&'static str; 6], [socle::forme::RangeesDouces<'static>; 4]) {
    use socle::forme::RangeesDouces;
    type C = ChargeDroitsDesPieces;
    let sans_nom = |cle| RangeesDouces { cle, nommee_par: None };
    (
        [cle!(C, personne), cle!(C, anniversaire), cle!(C, allocation_visee), cle!(C, csg), cle!(C, jours_france_travail), cle!(C, au)],
        [
            sans_nom(cle!(C, previsionnel)),
            sans_nom(cle!(C, debuts)),
            RangeesDouces { cle: cle!(C, corrections), nommee_par: Some(cle!(CorrectionDUnePaie, paie)) },
            sans_nom(cle!(C, periodes)),
        ],
    )
}

/// LA CHARGE LUE, ET CE QUI S'EN ECARTE (`socle::forme::SaisieDouce`) : ce qui se lit ; ce qui ne se lit pas, en phrases
/// qui disent quoi y mettre, par case (une case d'une seule valeur) et par rangee (son rang envoye) ; et le rang envoye de
/// chaque rangee gardee des lignes prevues, des paies dites et des periodes, que l'ecran retrouve par lui
/// (`RangeeRendue::saisie`, `periodes_dit`). Un nombre negatif, que sa forme lit, s'ecarte aussi : aucune de ces cases
/// n'en prend (« Un nombre positif »).
struct Ecartees {
    /// La charge lue, sans ses lignes prevues ni ses paies dites, prises a part une fois leur fin complete (`lignes`,
    /// `corrections`).
    lue: ChargeDroitsDesPieces,
    /// Les lignes prevues gardees, leur fin complete.
    lignes: Vec<LignePrevue>,
    /// Les paies dites par vous gardees, leur fin complete.
    corrections: Vec<CorrectionDUnePaie>,
    /// Les fins tapees sans annee, telles que la route les complete.
    completees: Vec<DateCompletee>,
    cases: BTreeMap<String, String>,
    rangees: BTreeMap<(String, usize), String>,
    rangs_des_lignes: Vec<usize>,
    rangs_des_corrections: Vec<usize>,
    rangs_des_periodes: Vec<usize>,
    /// Le nom de la paie de chaque modification ecartee qui le dit, par son rang envoye.
    paies_des_corrections: BTreeMap<usize, String>,
}

/// UNE DATE TAPEE SANS ANNEE, TELLE QUE LA ROUTE LA COMPLETE (`DateOuJourEtMois`) : la case en rangees, le rang envoye de
/// la rangee, la partie, et la date entiere, que la case montre a la place de ce qui est tape.
#[derive(Debug, Clone, Serialize)]
struct DateCompletee {
    case: &'static str,
    rang: usize,
    partie: &'static str,
    date: Jour,
}

impl Ecartees {
    fn de(mut s: socle::forme::SaisieDouce<ChargeDroitsDesPieces>) -> R<Ecartees> {
        use socle::forme::CaseEcartee;
        // Les lignes prevues et les paies dites qui portent un nombre negatif.
        let cle_l = cle!(ChargeDroitsDesPieces, previsionnel);
        let mut a_ecarter = Vec::new();
        if let Some(v) = s.lue.previsionnel.as_mut() {
            let mut i = 0;
            while i < v.len() {
                let l = &v[i];
                let faute = [
                    (cle!(LignePrevue, cachets), l.cachets.filter(|x| *x < Cachets::ZERO).map(socle::texte::virgule)),
                    (cle!(LignePrevue, heures), l.heures.filter(|x| *x < Heures::ZERO).map(socle::texte::virgule)),
                    (cle!(LignePrevue, brut), l.brut.filter(|x| *x < Montant::ZERO).map(socle::texte::virgule)),
                ]
                .into_iter()
                .find_map(|(p, g)| g.map(|g| (p, g)));
                match faute {
                    Some((p, g)) => {
                        v.remove(i);
                        a_ecarter.push((i, p, g));
                    }
                    None => i += 1,
                }
            }
        }
        for (i, p, g) in a_ecarter {
            s.ecarter(cle_l, i, p, Some(g), None);
        }
        let cle_c = cle!(ChargeDroitsDesPieces, corrections);
        let mut a_ecarter = Vec::new();
        if let Some(v) = s.lue.corrections.as_mut() {
            let mut i = 0;
            while i < v.len() {
                let c = &v[i];
                let faute = [
                    (cle!(CorrectionDUnePaie, cachets), c.cachets.filter(|x| *x < Cachets::ZERO).map(socle::texte::virgule)),
                    (cle!(CorrectionDUnePaie, heures), c.heures.filter(|x| *x < Heures::ZERO).map(socle::texte::virgule)),
                    (cle!(CorrectionDUnePaie, brut), c.brut.filter(|x| *x < Montant::ZERO).map(socle::texte::virgule)),
                ]
                .into_iter()
                .find_map(|(p, g)| g.map(|g| (p, g)));
                match faute {
                    Some((p, g)) => {
                        let paie = v.remove(i).paie;
                        a_ecarter.push((i, p, g, paie));
                    }
                    None => i += 1,
                }
            }
        }
        for (i, p, g, paie) in a_ecarter {
            s.ecarter(cle_c, i, p, Some(g), Some(paie));
        }
        // LES FINS TAPEES SANS ANNEE prennent celle qui les place dans les 12 mois qui finissent a la date anniversaire
        // dite, sinon aujourd'hui ; pour une indemnite, a la veille de l'arret, des qu'il est dit (Léandre, 05/12/2026 : avec la date anniversaire 03/03/2027, « 02/01 » est le
        // 02/01/2027 et « 10/11 » le 10/11/2026). Une fin qui n'a pas de jour dans ces 12 mois (un 29 fevrier) s'ecarte,
        // comme une date qui ne se lit pas. Une date anniversaire tapee mais illisible n'est pas vide : tant qu'elle ne
        // se relit pas, aucune fin sans annee ne se complete, chacune s'ecarte (AGENTS, « Vide et illisible »).
        let chomage = s.lue.cherchee() == CeQuOnCherche::Chomage;
        let anniversaire_illisible = chomage && s.ecartees.iter().any(|e| e.cle == cle!(ChargeDroitsDesPieces, anniversaire));
        let borne = match chomage {
            true => s.lue.anniversaire,
            false => arret_pris(&s.lue.periodes_completes())?.map(|p| veille_de_l_arret(&p.periode.debut())).transpose()?,
        };
        let jusqu_au = match borne {
            Some(j) => j,
            None => s.lue.jour_du_calcul()?,
        };
        let completer = |f: DateOuJourEtMois| match f {
            DateOuJourEtMois::JourEtMois { .. } if anniversaire_illisible => None,
            f => f.dans_les_douze_mois_jusqu_au(jusqu_au),
        };
        let mut lignes: Vec<LignePrevue> = Vec::new();
        let mut lignes_completees: Vec<(usize, Jour)> = Vec::new();
        for l in s.lue.previsionnel.take().into_iter().flatten() {
            match completer(l.fin) {
                Some(fin) => {
                    if matches!(l.fin, DateOuJourEtMois::JourEtMois { .. }) {
                        lignes_completees.push((lignes.len(), fin));
                    }
                    lignes.push(LignePrevue { fin, cachets: l.cachets, heures: l.heures, nature: l.nature, brut: l.brut });
                }
                None => s.ecarter(cle_l, lignes.len(), cle!(LignePrevue, fin), Some(l.fin.ecrite()), None),
            }
        }
        let mut corrections: Vec<CorrectionDUnePaie> = Vec::new();
        let mut corrections_completees: Vec<(usize, Jour)> = Vec::new();
        for c in s.lue.corrections.take().into_iter().flatten() {
            let fin = match c.fin {
                Some(f) => match completer(f) {
                    Some(fin) => {
                        if matches!(f, DateOuJourEtMois::JourEtMois { .. }) {
                            corrections_completees.push((corrections.len(), fin));
                        }
                        Some(fin)
                    }
                    None => {
                        s.ecarter(cle_c, corrections.len(), cle!(CorrectionDUnePaie, fin), Some(f.ecrite()), Some(c.paie));
                        continue;
                    }
                },
                None => None,
            };
            corrections.push(CorrectionDUnePaie { paie: c.paie, fin, cachets: c.cachets, heures: c.heures, brut: c.brut });
        }
        // La paie de chaque modification ecartee, par son rang envoye : sa phrase la nomme.
        let paies_des_corrections: BTreeMap<usize, String> = s
            .ecartees
            .iter()
            .filter(|e| e.cle == cle_c)
            .filter_map(|e| Some((e.rang?, e.nommee.clone()?)))
            .collect();
        if let Some(m) = s.lue.allocation_visee.filter(|m| *m < Montant::ZERO) {
            s.lue.allocation_visee = None;
            s.ecartees.push(CaseEcartee { cle: cle!(ChargeDroitsDesPieces, allocation_visee).to_string(), rang: None, partie: None, ecrit: Some(socle::texte::virgule(m)), nommee: None });
        }
        if let Some(j) = s.lue.jours_france_travail.filter(|j| *j < Jours::ZERO) {
            s.lue.jours_france_travail = None;
            s.ecartees.push(CaseEcartee { cle: cle!(ChargeDroitsDesPieces, jours_france_travail).to_string(), rang: None, partie: None, ecrit: Some(socle::texte::virgule(j)), nommee: None });
        }
        let mut cases = BTreeMap::new();
        let mut rangees = BTreeMap::new();
        for e in &s.ecartees {
            let phrase = ce_qu_il_faut_y_mettre(e)?;
            match e.rang {
                Some(r) => rangees.insert((e.cle.clone(), r), phrase),
                None => cases.insert(e.cle.clone(), phrase),
            };
        }
        let rangs = |cle: &str, n: usize| (0..n).map(|i| s.rang(cle, i)).collect::<Vec<usize>>();
        let rangs_des_lignes = rangs(cle_l, lignes.len());
        let rangs_des_corrections = rangs(cle_c, corrections.len());
        let rangs_des_periodes = rangs(cle!(ChargeDroitsDesPieces, periodes), s.lue.periodes.iter().flatten().count());
        let completees = lignes_completees
            .into_iter()
            .map(|(i, date)| DateCompletee { case: cle_l, rang: rangs_des_lignes[i], partie: cle!(LignePrevue, fin), date })
            .chain(corrections_completees.into_iter().map(|(i, date)| DateCompletee { case: cle_c, rang: rangs_des_corrections[i], partie: cle!(CorrectionDUnePaie, fin), date }))
            .collect();
        Ok(Ecartees { lue: s.lue, lignes, corrections, completees, cases, rangees, rangs_des_lignes, rangs_des_corrections, rangs_des_periodes, paies_des_corrections })
    }

    /// Ce qui se dit sous la case d'une seule valeur `cle` quand elle ne se lit pas.
    fn sous(&self, cle: &str) -> Vec<String> {
        self.cases.get(cle).cloned().into_iter().collect()
    }

    /// Les phrases des rangees ecartees de la liste `cle`.
    fn des_rangees<'a>(&'a self, cle: &'a str) -> impl Iterator<Item = (usize, &'a String)> + 'a {
        self.rangees.iter().filter(move |((k, _), _)| k == cle).map(|((_, r), p)| (*r, p))
    }

    /// Ce qui se dit sous chaque rangee envoyee de la liste `cle`, dans l'ordre envoye : la phrase de la rangee ecartee,
    /// ou ce que `gardees` dit de chaque rangee gardee (`rangs` : leur rang envoye) ; vide quand rien ne s'y dit.
    fn sous_chaque_rangee(&self, cle: &str, rangs: &[usize], gardees: Vec<String>) -> Vec<String> {
        let mut dit: BTreeMap<usize, String> = rangs.iter().copied().zip(gardees).collect();
        dit.extend(self.des_rangees(cle).map(|(r, p)| (r, p.clone())));
        // Une liste par rang envoye ; la phrase vide est le rang ou rien ne se dit.
        let n = match dit.keys().next_back() {
            Some(r) => r + 1,
            None => return Vec::new(),
        };
        let out: Vec<String> = (0..n)
            .map(|r| match dit.remove(&r) {
                Some(p) => p,
                None => String::new(),
            })
            .collect();
        match out.iter().all(String::is_empty) {
            true => Vec::new(),
            false => out,
        }
    }
}

/// Des mots en une liste qu'on lit : « a », « a et b », « a, b et c ».
fn et_dits(mots: &[&str]) -> String {
    match mots {
        [] => String::new(),
        [seul] => seul.to_string(),
        [tete @ .., dernier] => format!("{} et {}", tete.join(", "), dernier),
    }
}

/// CE QU'IL FAUT METTRE DANS UNE CASE ECARTEE `e`, en une phrase, sous la case nommee par son
/// libelle : ce qu'on y tape, par la forme de la case, et ce qui y est ecrit (une date bien formee qui n'existe
/// pas, un nombre negatif).
fn ce_qu_il_faut_y_mettre(e: &socle::forme::CaseEcartee) -> R<String> {
    type C = ChargeDroitsDesPieces;
    let parties_de = |cle: &str| -> Option<&'static [crate::catalogue::Partie]> {
        [
            (cle!(C, previsionnel), PARTIES_D_UNE_LIGNE_PREVUE),
            (cle!(C, corrections), PARTIES_D_UNE_CORRECTION),
            (cle!(C, periodes), PARTIES_D_UNE_PERIODE),
            (cle!(C, debuts), PARTIES_D_UN_DEBUT),
        ]
        .into_iter()
        .find_map(|(c, parties)| (c == cle).then_some(parties))
    };
    let defaut = || socle::echec::erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("La case {} de droits-des-pieces n'a pas de libellé."), e.cle));
    let (libelle, forme) = match &e.partie {
        Some(p) => parties_de(&e.cle).and_then(|parties| parties.iter().find(|x| x.cle == p.as_str())).map(|x| (x.libelle.texte(), &x.forme)).ok_or_else(defaut)?,
        None => ChargeDroitsDesPieces::CHARGE.champs.iter().find(|c| c.champ.nom == e.cle).map(|c| (c.champ.libelle.texte(), &c.champ.forme)).ok_or_else(defaut)?,
    };
    // Une date bien formee, telle qu'elle s'ecrit (AAAA-MM-JJ) ou se tape (JJ/MM/AAAA, un ou deux chiffres au jour et au
    // mois), qui n'existe pas : le 31/02.
    let chiffres = |t: &str, n: std::ops::RangeInclusive<usize>| n.contains(&t.len()) && t.bytes().all(|c| c.is_ascii_digit());
    let date_bien_formee = |x: &str| {
        let x = x.trim();
        match (x.split('-').collect::<Vec<_>>().as_slice(), x.split('/').collect::<Vec<_>>().as_slice()) {
            ([a, m, j], _) => chiffres(a, 4..=4) && chiffres(m, 2..=2) && chiffres(j, 2..=2),
            (_, [j, m, a]) => chiffres(j, 1..=2) && chiffres(m, 1..=2) && chiffres(a, 4..=4),
            _ => false,
        }
    };
    let quoi = match (forme, e.ecrit.as_deref()) {
        (Forme::Date | Forme::DateOuJourEtMois, None) => "mettez la date.",
        (Forme::Date | Forme::DateOuJourEtMois, Some(x)) if date_bien_formee(x) => "cette date n'existe pas.",
        (Forme::Date | Forme::DateOuJourEtMois, Some(_)) => "une date, par exemple 15/03/2026.",
        (Forme::Nombre | Forme::Montant, Some(x)) if x.starts_with('-') || x.starts_with('−') => "un nombre positif.",
        (Forme::Nombre, _) => "en chiffres, par exemple 12 ou 7,5.",
        (Forme::Montant, _) => "en euros, par exemple 244,20.",
        (Forme::Choix(_) | Forme::ChoixRendu, _) => "choisissez dans la liste.",
        _ => return Err(defaut()),
    };
    Ok(socle::forme::case_refusee(libelle, quoi))
}

// ------------------------------------------------------------------ ce que les pieces attestent

/// LA CLE QUI RANGE LES CONTRATS D'UNE PIECE, un registre par cle : l'employeur qu'elle dit (`droit::cumul::EmployeurDit`
/// : son Siren, sinon sa raison sociale). Une piece qui ne dit pas un employeur seul (ni Siren ni raison sociale, ou une
/// AEM deposee a plusieurs Siren) est un employeur a elle seule (`Seule`, son rang parmi elles) : deux employeurs ne font
/// jamais un contrat, et la route le dit. Le registre ne rapproche pas un Siren d'une raison sociale : le meme employeur,
/// nomme de l'une et l'autre facon par deux pieces, a deux registres.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum CleDEmployeur {
    Dit(EmployeurDit),
    Seule(usize),
}

/// Une piece lue : de qui (NIR), chez quel employeur, et le contrat qu'elle atteste.
struct Attestee {
    /// La piece, telle que la route la nomme (le fichier pose, sa page).
    piece: String,
    /// Le fichier pose d'ou elle vient (`fichier_pose`), dont la ligne la dit (`pieces_dites`).
    fichier: String,
    nir: Nir,
    employeur: CleDEmployeur,
    raison_sociale: Option<String>,
    nom: Option<String>,
    naissance: Option<Jour>,
    periode: Periode,
    paie: PaieDeLaPiece,
    plafond: SourceDuPlafond,
    /// Artiste ou technicien, quand la piece le dit (la case d'une AEM, le statut ou l'emploi d'un bulletin) ; aucun :
    /// elle ne le dit pas.
    statut: Option<droit::fiche::Statut>,
    /// Le salaire de l'enseignement que la piece dit a part (`salaire_d_enseignement`, les lignes d'un bulletin) ;
    /// aucun : elle ne le dit pas (une AEM, un certificat).
    salaire_d_enseignement: Option<Montant>,
    /// Une page lue sur une image : ce qui s'en lit, et sa correction (`PaieACorriger`) ; aucune : une piece a texte.
    sur_image: Option<PaieACorriger>,
    /// Ce que sa paie coute et verse, quand un bulletin a texte le dit (`cout_lu`) ; aucun : une AEM, un certificat, une
    /// page lue sur une image, ou un bulletin qui ne le dit pas.
    cout: Option<CoutDUnePaie>,
}

impl Attestee {
    /// Le contrat qu'elle atteste au registre ; aucun : un contrat depose, qui n'y entre pas.
    fn ligne(&self) -> Option<&ContratLu> {
        match &self.paie {
            PaieDeLaPiece::Attestee { ligne, .. } => Some(ligne),
            PaieDeLaPiece::Contrat { .. } => None,
        }
    }
}

/// CE QU'UNE PIECE LUE APPORTE AU GUICHET (`retenues`) : le contrat qu'atteste une piece de l'import, que le registre de
/// son employeur prend (`import::attestes::Registre`) ; ou ce qu'un contrat depose imprime de sa paie
/// (`import::contrat_lu::ContratImprime`), qui n'entre pas au registre : le guichet le confronte, apres les autres
/// pieces, a ce que le registre tient (`Registre::pareils`).
enum PaieDeLaPiece {
    /// Un bulletin, une AEM, un certificat Congés Spectacles : sa ligne, sa sorte, le bloc qui la compte.
    Attestee { ligne: ContratLu, source: Source, bloc: BlocDImport },
    /// Un contrat depose : ses heures et ses cachets (ses lignes de travail qui se declarent en heures ou en cachets),
    /// son brut, son numero d'objet ; chacun vide quand il ne se lit pas. Il ne dit ni ses jours, ni son enseignement.
    Contrat { heures: Option<Heures>, cachets: Option<Cachets>, brut: Option<Montant>, numero_objet: Option<NumeroObjetSpectacle> },
}

impl PaieDeLaPiece {
    /// Ce qu'elle compte : ses heures, ses cachets, ses jours, son brut.
    fn compte(&self) -> (Option<Heures>, Option<Cachets>, Option<Jours>, Option<Montant>) {
        match self {
            PaieDeLaPiece::Attestee { ligne, .. } => (ligne.contrat.heures, ligne.contrat.cachets, ligne.contrat.jours, ligne.contrat.brut),
            PaieDeLaPiece::Contrat { heures, cachets, brut, .. } => (*heures, *cachets, None, *brut),
        }
    }
}

/// CE QUI ATTESTE DEJA L'ENGAGEMENT D'UNE PIECE ECARTEE AU GUICHET (`Guichet`, `ecartee_dite`) : une piece de l'import
/// (sa sorte, `Attestation`), ou un contrat depose.
#[derive(Clone, Copy)]
enum DejaAtteste {
    Piece(Attestation),
    Contrat,
}

/// CE QUE COUTE UNE PAIE A SON EMPLOYEUR ET CE QU'ELLE VERSE, tels que son bulletin les imprime (Léandre, 28/11/2026 :
/// « Sans bulletin on peut pas ») : son brut (R. 3243-1, 7°) ; le total verse par l'employeur (R. 3243-1, 14° : « la
/// somme de la rémunération mentionnée au 7° et des cotisations et contributions à la charge de l'employeur », relevé
/// dans `code-du-travail/LISEZ-MOI.md`), ou, quand il ne l'imprime pas, le brut et le total des cotisations patronales
/// qu'il imprime ; le net a payer avant l'impot (R. 3243-1, 10°) ; la base conge de sa ligne de la caisse des Conges
/// Spectacles (aucune : il ne l'imprime pas a part). Rien ne s'emprunte d'une autre paie.
///
/// Ce que coûte une paie d'un intermittent, lu sur son bulletin : son brut, le total versé par l'employeur, R3243-1
/// 14°, sinon le brut et les cotisations patronales imprimées ; son net ; la base de la caisse des Congés Spectacles) ;
/// aucun pour une attestation employeur, une image ou une ligne prévue.
#[derive(Debug, Clone, Copy)]
struct CoutDUnePaie {
    brut: Montant,
    verse: Montant,
    net: Montant,
    base_conge: Option<Montant>,
}

/// CE QU'UN BULLETIN LU DIT DE SON COUT (`CoutDUnePaie`) ; aucun : il n'imprime ni le total verse par l'employeur, ni le
/// total des cotisations patronales, ou pas son net avant impot.
fn cout_lu(b: &import::bulletin_lu::BulletinLu) -> Option<CoutDUnePaie> {
    use droit::bulletins::RegroupementDeComparaison;
    let verse = b.cout_employeur.or(b.total_employeur.map(|t| b.brut + t))?;
    let net = b.net_avant_impot?;
    let caisse = RegroupementDeComparaison::Cotisation(droit::forme_bareme::CONGES_SPEC);
    let base_conge = b
        .cotisations
        .iter()
        .find(|c| c.cotisation.as_ref() == Some(&caisse))
        .and_then(|c| c.base)
        .and_then(|n| engagement::calcul::BaseDeCotisation::imprimee(Some(&droit::forme_bareme::CONGES_SPEC), n).montant());
    Some(CoutDUnePaie { brut: b.brut, verse, net, base_conge })
}

/// LE SALAIRE DE L'ENSEIGNEMENT QU'UN BULLETIN DIT A PART, qui sort du salaire de reference (guide de France Travail,
/// `chomage-intermittents/francetravail-guide-intermittents-20261020.txt` : « les salaires au titre des heures
/// d'enseignement ne sont pas retenus dans le SR ») : la somme des montants de ses lignes dont la rubrique ne compte que
/// pour l'ouverture des droits (`droit::catalogue::ComptePour::OuvertureDesDroits`, comme `bulletin_lu::compteurs`) ;
/// aucune telle ligne : zero ; une telle ligne sans montant : aucun, il ne se dit pas.
fn salaire_d_enseignement(inst: &Path, b: &import::bulletin_lu::BulletinLu) -> R<Option<Montant>> {
    let mut total = Montant::ZERO;
    // La page des droits n'a pas de compagnie : le catalogue livre, a la racine de l'installation, ne refuse que la ligne
    // qui le lit.
    let catalogues = mur::catalogues(inst);
    for l in &b.lignes {
        let Some(code) = &l.rubrique else { continue };
        if catalogues.clone()?.rubrique(code, &b.periode.fin())?.compte_pour != droit::catalogue::ComptePour::OuvertureDesDroits {
            continue;
        }
        match l.montant {
            Some(m) => total += m,
            None => return Ok(None),
        }
    }
    Ok(Some(total))
}

/// D'OU VIENT LE PLAFOND D'UNE PAIE (le plafond de la Securite sociale de sa periode, `droit::plafond`), pour la limite du
/// salaire de reference (annexes, art. 11 §3) : celui que le bulletin imprime ; celui que le moteur calcule depuis le
/// contrat (`contrat`, entier quand la piece le dit : il dit si l'engagement d'un artiste est court) et la periode de la
/// paie. Le contrat ne se demande que quand la periode ne suffit pas : un artiste dont la paie fait moins de cinq jours
/// (`plafond_de`). La periode d'un bulletin est celle qu'il paie (R. 3243-1, 5°) : elle peut etre le mois entier quand le
/// contrat est plus court ; le plafond s'y calcule alors au mois, plus haut que celui du contrat, et la limite de la paie
/// est trop haute (INFERENCE : la periode payee d'un intermittent est celle de son contrat) ; une note de l'estimation le
/// dit, pour chaque paie dont la periode est un mois entier (`estimer`). Une ligne prevue ne dit que sa fin
/// (`SansDebut`) : elle n'a ni contrat ni periode, son plafond ne se connait pas, et elle compte entiere.
///
/// D'où vient le plafond d'une paie des pièces : imprimé, calculé du contrat, à calculer du contrat d'un bulletin, ou
/// inconnu d'une ligne prévue qui ne dit que sa fin) ; pourquoi il ne se connaît pas ; une paie dont le plafond ne se
/// connaît pas, qui compte entière (sa plus basse limite possible, au-dessus de laquelle l'estimation la suppose non
/// limitée ; `PlafondInconnu` ; `PlafondSuppose`.
#[derive(Clone, Debug)]
enum SourceDuPlafond {
    Imprime(Montant),
    DuContrat { contrat: Option<Periode>, paie: Periode },
    SansDebut,
}

/// POURQUOI LE PLAFOND D'UNE PAIE NE SE CONNAIT PAS : la phrase, et si la date de debut de son contrat le dirait.
struct PlafondInconnu {
    raison: String,
    le_debut_le_dit: bool,
}

impl SourceDuPlafond {
    /// La meme, avec la date de debut `debut` que la charge dit du contrat de la paie (`debuts`) : le contrat va de ce
    /// debut a la fin de la paie, et la paie n'en prend que ce qui est dans sa periode (INFERENCE : le debut ne se demande
    /// que pour une paie de moins de cinq jours, qui n'est pas un mois entier ; elle finit avec son contrat) ; un debut
    /// apres la fin de la paie ne dit rien, et la note le dit. Une ligne prevue n'a pas de debut : sa source reste ce
    /// qu'elle est.
    fn avec_le_debut(&self, debut: Jour) -> Option<SourceDuPlafond> {
        let paie = match self {
            SourceDuPlafond::DuContrat { contrat: None, paie } => *paie,
            SourceDuPlafond::Imprime(_) | SourceDuPlafond::DuContrat { contrat: Some(_), .. } | SourceDuPlafond::SansDebut => return Some(self.clone()),
        };
        let contrat = Periode::du_au(debut, paie.fin()).ok()?;
        let paie = Periode::du_au(debut.max(paie.debut()), paie.fin()).ok()?;
        Some(SourceDuPlafond::DuContrat { contrat: Some(contrat), paie })
    }
}

/// Le plafond que le bulletin imprime, colonne de la periode (`NomDeCumul::Plafond`).
fn plafond_imprime(b: &import::bulletin_lu::BulletinLu) -> Option<Montant> {
    b.cumuls.iter().find_map(|(n, c)| match (n, c) {
        (import::bulletin_lu::NomDeCumul::Plafond, import::bulletin_lu::Cumul::Euros(e)) => e.periode,
        _ => None,
    })
}

/// La cle de l'employeur que dit une piece ; aucune quand elle ne dit ni Siren ni raison sociale.
fn cle_d_employeur(siren: Option<Siren>, raison_sociale: Option<&String>) -> Option<CleDEmployeur> {
    match (siren, raison_sociale.map(|r| r.trim()).filter(|r| !r.is_empty())) {
        (Some(s), _) => Some(CleDEmployeur::Dit(EmployeurDit::Siren(s))),
        (None, Some(r)) => Some(CleDEmployeur::Dit(EmployeurDit::Nom(r.to_uppercase()))),
        (None, None) => None,
    }
}

/// LES CONTRATS DES PIECES QUI NE DISENT PAS UN EMPLOYEUR SEUL : chacun le sien (`CleDEmployeur::Seule`, son rang), et
/// une phrase par piece (`dites`, les pieces deja dites).
#[derive(Default)]
struct Seules {
    rang: usize,
    dites: std::collections::BTreeSet<String>,
}

impl Seules {
    /// La cle d'un contrat de la piece `chemin` : celle que dit `lue`, sinon une a lui seul ; la piece se dit une fois
    /// dans `pieces`, avec `pourquoi` et l'effet.
    fn cle(&mut self, lue: Option<CleDEmployeur>, chemin: &str, pourquoi: &str, pieces: &mut DitDesPieces) -> CleDEmployeur {
        if let Some(c) = lue {
            return c;
        }
        self.rang += 1;
        if self.dites.insert(chemin.to_string()) {
            pieces.dire(chemin, &format!("{} : si une autre pièce dit le même contrat, ses heures comptent deux fois.", pourquoi));
        }
        CleDEmployeur::Seule(self.rang)
    }
}

/// Pourquoi une piece n'a pas d'employeur.
const SANS_EMPLOYEUR: &str = "elle ne dit pas son employeur";

/// Ce que la route dit d'une page (ou d'un fichier entier) ou rien ne se reconnait.
const PIECE_INCONNUE: &str = "Ce n'est ni un bulletin de paie, ni une AEM, ni un certificat Congés Spectacles : elle ne compte pas.";

/// Ce que la route dit d'une page d'un PDF a texte qui n'est qu'une image.
const PAGE_EN_IMAGE: &str = "Une page est une image qui ne s'est pas lue : elle ne compte pas.";

/// Ce que la route dit d'un zip range dans trop de zips l'un dans l'autre (`import::tri::Sorte::ArchiveTropProfonde`).
const ARCHIVE_TROP_PROFONDE: &str = "Cette archive est rangée dans trop d'archives : elle ne s'ouvre pas, ses fichiers ne comptent pas. Sortez-les et déposez-les.";

/// Ce que la route dit d'une page seule ou rien ne se reconnait, dans une piece dont d'autres pages se lisent.
const PAGE_INCONNUE: &str = "Une page n'est ni un bulletin de paie, ni une AEM, ni un certificat Congés Spectacles : elle ne compte pas.";

/// Ce que la route dit d'un PDF que les lecteurs n'ouvrent pas (`e`, leur refus, que la personne n'a pas a lire) : il ne
/// compte pas, les autres pieces se lisent. Une erreur du disque ou du logiciel n'est pas un fait de la piece : elle
/// remonte.
fn fichier_illisible(e: socle::echec::Echec) -> R<String> {
    match e.classe {
        Some(Classe::Disque | Classe::DefautDuLogiciel) => Err(e),
        _ => Ok(format!("Ce fichier ne s'ouvre pas : il ne compte pas. {}", ACCEPTEES)),
    }
}

/// Ce que la page compte, dit a qui depose autre chose.
const ACCEPTEES: &str = "Déposez des bulletins de paie, des AEM ou des certificats Congés Spectacles, en PDF ou en photo, ou des contrats en PDF.";

/// LE PREMIER JOUR QU'UNE PAIE DOIT ATTEINDRE POUR COMPTER, tel que le calcul le tire de la charge `c` et de `derniere`,
/// un jour avant lequel la derniere fin de contrat ne tombe pas (`lire_le_dossier`) ; aucun quand rien ne le borne.
/// - Une date anniversaire dite : a la readmission, seules comptent les lignes qui finissent apres la fin de contrat qui
///   a ouvert le droit precedent (annexes VIII et X, art. 9 §1 a ; `droit::allocation::affiliation`, et son jour,
///   `droit::allocation::fin_qui_a_ouvert`), quelle que soit la fin ou se compte la periode ; le lendemain de ce jour.
/// - Sans date anniversaire, la periode est celle des 365 jours avant la derniere fin de contrat, allongee des arrets et
///   conges dits (art. 3 §1, §3 et §4 ; `droit::allocation::affiliation_des_droits`, qui ne remonte pas de 30 jours en
///   30 jours sans la readmission) ; cette fin est au plus tot `derniere` : la periode commence au plus tot au debut de
///   la periode a `derniere` (`droit::cumul::fenetre_des_droits`), les arrets comptes au plus jusqu'a elle. Aucune fin
///   ainsi bornee : rien ne s'ecarte.
/// - Qui cherche son indemnite ne regarde que les paies d'avant son arret (`paies_de_l_arret`) ; toutes, tant qu'il n'est
///   pas dit.
fn premier_jour_qui_compte(c: &ChargeDroitsDesPieces, derniere: Option<Jour>) -> R<Option<Jour>> {
    if c.cherchee() == CeQuOnCherche::Maladie {
        return Ok(match arret_pris(&c.periodes_completes())? {
            Some(a) => Some(paies_de_l_arret(&a.periode.debut())?.debut()),
            None => None,
        });
    }
    Ok(match (c.anniversaire, derniere) {
        (Some(a), _) => Some(droit::allocation::fin_qui_a_ouvert(a)?.lendemain()?),
        (None, Some(fin)) => {
            let constantes = Constantes::lues()?;
            Some(droit::cumul::fenetre_des_droits(&constantes, fin, Duree::NULLE, &c.periodes_completes(), false)?.0.debut())
        }
        (None, None) => None,
    })
}

/// L'ARRET OU LE CONGE DONT L'INDEMNITE SE CALCULE, parmi les periodes completes `periodes` : le dernier commence de ceux qui
/// se calculent ici (`indemnite_calculee`) ; une maladie, avec ce qu'elle prolonge (`droit::maladie::arret_entier`).
fn arret_pris(periodes: &[droit::cumul::PeriodeIndemnisee]) -> R<Option<droit::cumul::PeriodeIndemnisee>> {
    Ok(match periodes.iter().filter(|p| indemnite_calculee(p.nature)).max_by_key(|p| p.periode.debut()) {
        Some(p) if droit::maladie::est_une_maladie(p.nature) => Some(droit::maladie::arret_entier(p, periodes)?),
        autre => autre.copied(),
    })
}

/// Le dernier jour dont une paie compte pour un arret commence `debut`.
fn veille_de_l_arret(debut: &Jour) -> R<Jour> {
    debut.veille()
}

/// LES JOURS DONT LES PAIES COMPTENT POUR UN ARRET COMMENCE `debut` : du premier des mois du gain
/// (`droit::maternite::mois_du_gain`) a la veille de l'arret, que regardent les conditions d'ouverture.
fn paies_de_l_arret(debut: &Jour) -> R<Periode> {
    Periode::du_au(droit::maternite::mois_du_gain(debut)?.debut(), veille_de_l_arret(debut)?)
}

/// L'INDEMNITE D'UNE TELLE PERIODE SE CALCULE-T-ELLE ? Un arret pendant un contrat se compte comme une maladie, et le bloc le
/// dit (`maladie_dite`) ; un accident du travail, une paternite et une adoption ont leurs propres regles.
fn indemnite_calculee(n: droit::cumul::NatureDeLaPeriode) -> bool {
    use droit::cumul::NatureDeLaPeriode::*;
    match n {
        Maternite | Maladie | AffectionDeLongueDuree | ArretPendantUnContrat => true,
        Paternite | Adoption | AccidentDuTravail => false,
    }
}

/// Avant ce jour, une date d'un PDF ne vaut rien : le format n'existait pas (PDF 1.0 date de 1993), et le 1er janvier
/// 1980 que certains outils ecrivent faute de date tombe avant.
const PREMIER_JOUR_D_UNE_DATE_PDF: Jour = socle::annee!("1990").premier_jour();

/// LE JOUR OU LE PDF `chemin` DIT AVOIR ETE FAIT, qui borne par le haut la fin de ses paies (une piece ne se fait pas
/// avant la fin de sa paie) : le plus tard de sa creation et de sa derniere modification, telles que son dictionnaire
/// d'information les ecrit (ISO 32000-1, 14.3.3, table 317 : `CreationDate`, `ModDate` ; `fabrique_pdf::lecture::
/// information`) ; une page ajoutee apres la creation est d'au plus tard la modification. Aucun quand rien ne vaut : ni
/// l'une ni l'autre, ou l'une qui ne se lit pas, d'avant 1990 ou d'apres aujourd'hui `aujourdhui` ; un PDF qui ne
/// s'ouvre pas n'a pas de date (la route le dit par ailleurs). Les metadonnees XMP ne se lisent pas.
fn fait_le(chemin: &Path, aujourdhui: Jour) -> R<Option<Jour>> {
    // Un PDF que la fabrique ne lit pas n'a pas de date qui vaille ; un defaut du logiciel remonte.
    let illisible = |r: fabrique_pdf::Refus| match r.classe {
        fabrique_pdf::Classe::PieceIllisible => Ok(None),
        _ => Err(documents::fabrique::echec(r)),
    };
    let doc = match fabrique_pdf::lecture::ouvrir(chemin, true) {
        Ok((doc, _)) => doc,
        Err(r) => return illisible(r),
    };
    let mut jours = Vec::new();
    for cle in [b"CreationDate".as_slice(), b"ModDate".as_slice()] {
        match fabrique_pdf::lecture::information(&doc, cle) {
            Ok(None) => {}
            Ok(Some(t)) => match jour_d_une_date_pdf(&t).filter(|j| (PREMIER_JOUR_D_UNE_DATE_PDF..=aujourdhui).contains(j)) {
                Some(j) => jours.push(j),
                None => return Ok(None),
            },
            Err(r) => return illisible(r),
        }
    }
    Ok(jours.into_iter().max())
}

/// LE JOUR D'UNE DATE D'UN PDF (ISO 32000-1, 7.9.4 : « ( D : YYYYMMDDHHmmSSOHH ' mm ) », « The prefix D: shall be
/// present, the year field (YYYY) shall be present and all other fields may be present but only if all of their
/// preceding fields are also present ») : son jour, en heure locale, quand l'annee, le mois et le jour sont ecrits ;
/// aucun sinon (le mois et le jour qui manquent valent 01, qui avancerait la date).
fn jour_d_une_date_pdf(t: &str) -> Option<Jour> {
    let reste = t.strip_prefix("D:")?;
    let jour = reste.get(..8).filter(|j| j.bytes().all(|b| b.is_ascii_digit()))?;
    socle::piece::Zone::lue(jour, socle::piece::format::Aaaammjj).valeur()
}

/// Le bouton de la ligne d'une piece trop ancienne, qui la fait lire quand meme (`compter_quand_meme`).
const COMPTER_QUAND_MEME: &str = "Compter quand même";

/// Ce que dit la ligne d'un PDF fait le `j`, trop ancien pour compter.
fn trop_ancienne_dite(j: Jour) -> String {
    format!("Trop ancienne : faite le {}.", j.jj_mm_aaaa())
}

/// Ce que dit la ligne d'une piece dont chaque paie finit avant la periode des droits, la plus recente le `fin`.
fn paie_trop_ancienne_dite(fin: Jour) -> String {
    format!("Trop ancienne : paie du {}.", fin.jj_mm_aaaa())
}

/// Ce que la route dit d'une piece en image dont la charge ne porte pas les mots reconnus.
const IMAGE_NON_LUE: &str = "C'est une image qui ne s'est pas lue : elle ne compte pas. Déposez le PDF d'origine, ou ajoutez sa paie à la main.";

/// Ce que la route dit, sous une page lue sur une image, de ce qu'elle en prend.
const VERIFIEZ: &str = "Vérifiez-la, et corrigez-la avec « Modifier ».";

/// Ce que la route dit d'un PDF dont le texte ne donne aucune piece qu'elle sache lire, et dont la charge ne porte pas
/// les mots reconnus sur son image.
const TEXTE_NON_LU: &str = "Ce n'est ni un bulletin de paie, ni une AEM, ni un certificat Congés Spectacles, ni un contrat qui se lise : il ne compte pas. Déposez le PDF d'origine, ou ajoutez sa paie à la main.";

/// Ce que la route dit d'une page d'un PDF a texte dont le texte ne se place pas sur l'image (la page n'a pas de taille).
const TEXTE_SANS_PLACE: &str = "Une page ne se lit pas : elle ne compte pas.";

/// UNE PAGE LUE SUR UNE IMAGE, telle qu'elle se prend (`page_de_l_image`) : la personne, ses valeurs (sures, a verifier
/// ou absentes), le contrat qu'elle atteste tel qu'il se lit, et ce qu'elle dit de son employeur et de la personne.
struct PageDUneImage {
    nir: Nir,
    v: import::bulletin_lu::ValeursDUneImage,
    ligne: ContratLu,
    raison_sociale: Option<String>,
    siren: Option<Siren>,
    statut: Option<droit::fiche::Statut>,
    nom: Option<String>,
    naissance: Option<Jour>,
    source: Source,
    bloc: BlocDImport,
    salaire_d_enseignement: Option<Montant>,
    /// Les jours travailles qu'elle imprime (un bulletin), pour montrer ou se lisent ses jours.
    jours_travailles: Vec<Jour>,
}

/// Ce que donne une page lue sur une image : prise, inconnue (ni l'AEM, ni un bulletin : un PDF a texte dont rien ne
/// se lit le dit comme son texte, `PIECE_INCONNUE`), annexe d'un bulletin (rien a en dire), ou ce qui l'empeche de
/// compter, en mots, avec ses dates quand elles se lisent (la ligne de la piece dit si le bulletin de cette paie est deja
/// la, `DitDesPieces::dates`), et si c'est une AEM (la piece en est une, meme sans compter).
enum LectureDUneImage {
    Prise(Box<PageDUneImage>),
    Inconnue,
    Annexe,
    /// Une page d'un PDF a texte dont le texte ne se place pas sur l'image (`lecture::CeQueDitLaPage::SansPlace`).
    SansPlace,
    /// Sa phrase, ses dates, sa nature, et son employeur quand il se verifie sans que la page compte.
    NeComptePas(String, Option<Periode>, NatureDUnePiece, Option<CleDEmployeur>),
}

/// Ce qui empeche une page lue sur son image de compter, en une phrase qui nomme la piece (« AEM du … au … : … ») : la
/// liste des pieces la dit telle quelle.
fn ne_se_verifie_pas(aem: bool, periode: Option<Periode>, raison: &str) -> LectureDUneImage {
    let nature = if aem { NatureDUnePiece::AemSurImage } else { NatureDUnePiece::Image };
    LectureDUneImage::NeComptePas(ne_compte_pas(nature, periode, raison), periode, nature, None)
}

/// UNE AEM LUE SUR SON IMAGE (`a`, chaque valeur sure, a verifier ou absente : `v`) : complementaire ou rectificative,
/// elle ne se reprend pas, comme par son texte (`Aem::manque`) ; la personne par son NIR et sa cle, l'employeur par un
/// Siret dont la cle est juste, comme pour un bulletin (`lecture::CeQueDitLaPage::Bulletin`).
fn aem_de_l_image(a: import::aem_lu::Aem, v: import::bulletin_lu::ValeursDUneImage, copie: &NomDeFichier) -> R<LectureDUneImage> {
    if let Some(c) = a.corrige {
        return Ok(ne_se_verifie_pas(true, a.periode, &format!("c'est une AEM {}, qui corrige une autre attestation", c.en_mots())));
    }
    let Some(nir) = a.identite.nir.clone() else {
        return Ok(ne_se_verifie_pas(true, a.periode, "le numéro de sécurité sociale ne se lit pas"));
    };
    let Some(siret) = a.employeur.siret.as_ref().filter(|s| s.cle_juste()) else {
        return Ok(ne_se_verifie_pas(true, a.periode, "le Siret de l'employeur ne se lit pas"));
    };
    // Ses dates ne se lisent pas : son jour d'embauche, quand il se lit, et son employeur, dont le Siret se verifie,
    // disent encore l'engagement dont elle est (la ligne de la piece dit qu'il est deja la, `pieces_dites`).
    if let Some(raison) = v.periode.absente() {
        let embauche = a.embauche.map(|d| Periode::du_au(d, d)).transpose()?;
        let chez = cle_d_employeur(Some(siret.siren()), a.employeur.raison_sociale.as_ref());
        let nature = NatureDUnePiece::AemSurImage;
        return Ok(LectureDUneImage::NeComptePas(ne_compte_pas(nature, None, raison), embauche, nature, chez));
    }
    let ligne = match contrat_de_l_aem(&a, None, copie) {
        Ok((ligne, _)) => ligne,
        Err(e) if matches!(e.classe, Some(Classe::Disque | Classe::DefautDuLogiciel)) => return Err(e),
        Err(_) => return Ok(LectureDUneImage::NeComptePas(ne_se_lit_pas_en_entier(NatureDUnePiece::AemSurImage, a.periode), a.periode, NatureDUnePiece::AemSurImage, None)),
    };
    Ok(LectureDUneImage::Prise(Box::new(PageDUneImage {
        nir,
        ligne,
        raison_sociale: a.employeur.raison_sociale.clone(),
        siren: Some(siret.siren()),
        statut: a.statut,
        nom: nom_de(&a.identite),
        naissance: a.identite.naissance.and_then(|n| n.jour()),
        source: Source::Aem,
        bloc: BlocDImport::AemPdf,
        salaire_d_enseignement: None,
        jours_travailles: Vec::new(),
        v,
    })))
}

/// LA PAGE `page` D'UNE PIECE EN IMAGE, telle que la lecture la dit (`dit`, `importation::lecture`) : l'AEM, quand
/// c'est son formulaire, sinon un bulletin ; chacune n'apporte que ce que les droits comptent, chaque valeur sure, a
/// verifier ou absente. `de_texte` : un PDF a texte que son texte ne fait pas lire (une page qui n'est ni l'une ni
/// l'autre est inconnue, comme par son texte).
fn page_de_l_image(inst: &Path, dit: CeQueDitLaPage, page: usize, de_texte: bool, copie: &NomDeFichier) -> R<LectureDUneImage> {
    let (b, pris) = match dit {
        CeQueDitLaPage::SansPlace => return Ok(LectureDUneImage::SansPlace),
        CeQueDitLaPage::Refusee(import::bulletin_lu::Refus::Annexe) if de_texte => return Ok(LectureDUneImage::Annexe),
        CeQueDitLaPage::Refusee(import::bulletin_lu::Refus::SansEntetes(_) | import::bulletin_lu::Refus::SansTexte(_)) if de_texte => return Ok(LectureDUneImage::Inconnue),
        CeQueDitLaPage::Refusee(_) => return Ok(LectureDUneImage::NeComptePas(bulletin_de_la_page(page), None, NatureDUnePiece::Image, None)),
        CeQueDitLaPage::Bulletin(b, pris) => (*b, pris),
        CeQueDitLaPage::Aem(a, v) => return aem_de_l_image(*a, v, copie),
    };
    let (nir, v) = match pris {
        Ok(x) => x,
        Err(raison) => return Ok(ne_se_verifie_pas(false, Some(b.periode), &raison)),
    };
    // Artiste ou technicien : quand l'emploi ne le dit pas, la paie ne compte pas, et la ligne de sa piece dit quoi faire
    // (`a_faire`).
    let statut = match crate::importation::bulletins::statut_et_metier(b.salarie.statut.as_deref(), b.salarie.emploi.as_deref(), false, None) {
        Ok(e) => e.ecrit.statut,
        Err(e) if matches!(e.classe, Some(Classe::Disque | Classe::DefautDuLogiciel)) => return Err(e),
        Err(_) => None,
    };
    Ok(LectureDUneImage::Prise(Box::new(PageDUneImage {
        nir,
        ligne: contrat_d_une_image(&b, page, &v, copie),
        raison_sociale: b.entreprise.employeur.raison_sociale.clone(),
        siren: b.entreprise.employeur.siret.as_ref().map(droit::fiche::Siret::siren),
        statut,
        nom: b.salarie.nom_complet.clone().or_else(|| nom_de(&b.salarie.identite)),
        naissance: b.salarie.identite.naissance.and_then(|n| n.jour()),
        source: Source::Bulletin,
        bloc: BlocDImport::Bulletins,
        salaire_d_enseignement: salaire_d_enseignement(inst, &b)?,
        jours_travailles: b.jours_travailles.clone(),
        v,
    })))
}

/// UNE PIECE EN IMAGE (un PDF scanne, une photo d'une page ; ou un PDF dont le texte ne donne aucune piece que la route
/// sache lire, une AEM imprimee dont les intitules sont dans l'image du formulaire : `de_texte`), le fichier pose `nom`,
/// telle que la lecture la dit (`lue`, `importation::lecture`) : ses pages se lisent sur les mots que la charge porte,
/// chacune comme une AEM ou un bulletin (`page_de_l_image`), et n'apporte que ce que les droits comptent (sa periode, ses cachets, ses heures, ses
/// jours, son brut), chaque valeur sure, a verifier ou absente ; une page dont la personne, l'employeur ou la periode ne
/// se lisent pas ne compte pas, et la route le dit. Ce qui en est pris se dit, pour que la personne le verifie
/// (`VERIFIEZ`), chaque valeur a verifier avec le bout de l'image ou elle se lit (`BoutAVerifier`) ; la personne la
/// verifie, la corrige ou la complete dans ses paies (`corrections`, `paie_de_l_image`). Un PDF a texte dont l'image ne
/// dit rien non plus se dit comme par son texte (`PIECE_INCONNUE`), sans nature : il n'est pas pris en compte.
#[allow(clippy::too_many_arguments)]
fn piece_en_image(
    inst: &Path,
    f: &import::tri::Fichier,
    nom: &str,
    lue: ImageLue,
    de_texte: bool,
    corrections: Option<&[CorrectionDUnePaie]>,
    seules: &mut Seules,
    pieces: &mut DitDesPieces,
    attestees: &mut Vec<Attestee>,
) -> R<()> {
    // Un scan est une image d'emblee ; un PDF a texte ne l'est que si son image donne une paie (plus bas), sinon il n'est
    // pas pris en compte, comme par son texte.
    let pages = lue.pages;
    if !de_texte {
        pieces.nature(nom, NatureDUnePiece::Image);
    }
    pieces.sur_image(nom, pages);
    let import::lu_sur_image::MotsDeLaPiece::Lus(lues) = lue.lues else {
        pieces.dire(nom, if de_texte { TEXTE_NON_LU } else { IMAGE_NON_LUE });
        return Ok(());
    };
    let Some(empreinte) = f.empreinte.as_ref() else {
        return Err(socle::echec::erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("Le tri n'a pas d'empreinte pour {}."), nom)));
    };
    let copie = NomDeFichier::lire(&format!("{}.image", empreinte.courte()))?;
    if lues.len() != pages {
        pieces.dire(nom, &format!("{} pages sur {} se sont lues : les autres ne comptent pas.", lues.len(), pages));
    }
    let mut prises = 0usize;
    let mut aem = 0usize;
    // Les pages lues comme une AEM qui ne comptent pas : la piece en est une, et sa ligne le dit.
    let mut aem_refusees = 0usize;
    // Les pages ou rien ne se reconnait, et celles qui se disent autrement : comme par le texte, une phrase pour le
    // fichier quand aucune page ne se lit, sinon une par page.
    let mut inconnues: Vec<usize> = Vec::new();
    let mut autres = 0usize;
    for (i, PageSurSonImage { mots: p, dit }) in lues.into_iter().enumerate() {
        let page = i + 1;
        // Un PDF a texte : un seul jeu de mots, ceux du texte et les mots reconnus qu'il ne recouvre pas.
        let p = &p;
        let lue = match page_de_l_image(inst, dit, page, de_texte, &copie)? {
            LectureDUneImage::Prise(l) => *l,
            LectureDUneImage::SansPlace => {
                pieces.dire(nom, TEXTE_SANS_PLACE);
                autres += 1;
                continue;
            }
            LectureDUneImage::Annexe => continue,
            LectureDUneImage::Inconnue => {
                inconnues.push(page);
                continue;
            }
            LectureDUneImage::NeComptePas(phrase, periode, nature, chez) => {
                pieces.dire(nom, &phrase);
                pieces.dates(nom, periode);
                pieces.chez(nom, chez);
                autres += 1;
                if nature == NatureDUnePiece::AemSurImage {
                    aem_refusees += 1;
                }
                continue;
            }
        };
        let PageDUneImage { nir, v, ligne, raison_sociale, siren, statut, nom: nom_lu, naissance, source, bloc, salaire_d_enseignement, jours_travailles } = lue;
        let id = format!("{}, page {}", nom, page);
        let rang = corrections.and_then(|cs| cs.iter().position(|c| c.paie == id));
        let correction = corrections.zip(rang).map(|(cs, r)| &cs[r]);
        let (periode, ligne, corrigees) = match paie_de_l_image(ligne, &v, correction)? {
            Ok(x) => x,
            Err(raison) => {
                let nature = if source == Source::Aem { NatureDUnePiece::AemSurImage } else { NatureDUnePiece::Image };
                pieces.dire(nom, &ne_compte_pas(nature, v.periode.valeur(), &raison));
                if source == Source::Aem {
                    aem_refusees += 1;
                }
                pieces.dates(nom, v.periode.valeur());
                autres += 1;
                continue;
            }
        };
        let c = &ligne.contrat;
        // CE QUI EN EST PRIS, ce qui reste a verifier (et le bout de l'image ou il se lit) et ce qui ne se lit pas : une
        // paie que la personne a dite (sa rangee ouverte dans ses paies) n'a plus rien a verifier.
        let mut phrase = format!("{}{}.", majuscule(&dates_lues(Some(periode))), chiffres_dits(c.heures, c.cachets, c.jours, c.brut));
        if !corrigees.is_empty() {
            phrase.push_str(&format!(" Corrigé par vous : {}.", corrigees.join(", ")));
        }
        let doutes = doutes_de_l_image(&v, correction);
        if !doutes.is_empty() {
            let dits: Vec<String> = doutes.iter().map(|(quoi, lu, _, _)| format!("{} ({})", quoi, lu)).collect();
            phrase.push_str(&format!(" À vérifier : {}.", et_dits(&dits.iter().map(String::as_str).collect::<Vec<_>>())));
        }
        // Ce qui ne se lit pas : la personne le complete, sans la raison de la lecture.
        let absentes: Vec<&str> = [
            ("les cachets", v.cachets.absente().is_some() && c.cachets.is_none()),
            ("les heures", v.heures.absente().is_some() && c.heures.is_none()),
            ("le brut", v.brut.absente().is_some() && c.brut.is_none()),
        ]
        .into_iter()
        .filter_map(|(quoi, absente)| absente.then_some(quoi))
        .collect();
        if !absentes.is_empty() {
            phrase.push_str(&format!(" Ne se lisent pas : {}.", et_dits(&absentes)));
        }
        if correction.is_none() {
            phrase.push_str(&format!(" {}", VERIFIEZ));
        }
        pieces.dire(nom, &phrase);
        for (_, lu, pourquoi, ou) in doutes {
            let boite = ou_sur_l_image(p, ou, &jours_travailles, &v);
            pieces.a_verifier(nom, BoutAVerifier { page, lu, pourquoi: pourquoi.to_string(), boite, question: C_EST_BIEN_CA });
        }
        let telle_que_lue = CorrectionDUnePaie { paie: id.clone(), fin: Some(periode.fin()), cachets: c.cachets, heures: c.heures, brut: c.brut };
        let lue = cle_d_employeur(siren, raison_sociale.as_ref());
        let employeur = seules.cle(lue, nom, SANS_EMPLOYEUR, pieces);
        pieces.employeur(nom, employeur_lu(raison_sociale.as_ref(), &employeur));
        if source == Source::Aem {
            aem += 1;
        }
        attestees.push(Attestee {
            statut,
            salaire_d_enseignement,
            piece: id,
            fichier: fichier_pose(nom).to_string(),
            nir,
            employeur,
            raison_sociale,
            nom: nom_lu,
            naissance,
            periode,
            paie: PaieDeLaPiece::Attestee { ligne, source, bloc },
            // Le plafond imprime ne se prend pas d'une image : rien sur la page ne le verifie ; il se calcule sur la
            // periode, comme pour une piece qui n'en imprime pas.
            plafond: SourceDuPlafond::DuContrat { contrat: None, paie: periode },
            sur_image: Some(PaieACorriger { lue: telle_que_lue, correction: rang }),
            // Ce que coute une paie ne se prend pas d'une image : seuls la periode, les compteurs et le brut s'en lisent.
            cout: None,
        });
        prises += 1;
    }
    match (inconnues.len(), prises + autres) {
        (0, _) => {}
        (_, 0) => pieces.dire(nom, PIECE_INCONNUE),
        (1, _) => pieces.dire(nom, PAGE_INCONNUE),
        (n, _) => pieces.dire(nom, &format!("{} pages ne sont ni un bulletin de paie, ni une AEM, ni un certificat Congés Spectacles : elles ne comptent pas.", n)),
    }
    // Ce que l'image a donne : des AEM seules (comptees ou non), ou au moins un bulletin (un PDF a texte devient alors une
    // image lue).
    match (aem + aem_refusees, prises > aem) {
        (0, false) => {}
        (_, false) => pieces.nature(nom, NatureDUnePiece::AemSurImage),
        (_, true) => pieces.nature(nom, NatureDUnePiece::Image),
    }
    Ok(())
}

/// LA PAIE D'UNE PAGE LUE SUR UNE IMAGE, telle qu'elle compte : le contrat qu'elle atteste tel qu'il se lit (`ligne` :
/// ses valeurs lues, `v` ; une valeur absente reste vide), et les valeurs que la personne y dit (`correction`), qui
/// remplacent les valeurs lues (une fin dite ramene le debut a elle quand elle le precede). Rend la periode, le contrat
/// et, en mots, ce que la correction change. `Err` : la periode ne se lit pas.
fn paie_de_l_image(
    mut ligne: ContratLu,
    v: &import::bulletin_lu::ValeursDUneImage,
    correction: Option<&CorrectionDUnePaie>,
) -> R<Result<(Periode, ContratLu, Vec<String>), String>> {
    let lue = match (v.periode.valeur(), v.periode.absente()) {
        (Some(p), _) => p,
        (None, Some(raison)) => return Ok(Err(raison.to_string())),
        (None, None) => return Err(socle::echec::erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une période d'image ni lue ni absente.").to_string())),
    };
    let mut periode = lue;
    let mut corrigees = Vec::new();
    if let Some(c) = correction {
        if let Some(fin) = c.fin.filter(|f| *f != lue.fin()) {
            periode = Periode::du_au(lue.debut().min(fin), fin)?;
            corrigees.push(format!("la fin ({} lue, {} dite)", lue.fin().jj_mm_aaaa(), fin.jj_mm_aaaa()));
        }
        let a = &mut ligne.contrat;
        corriger(&mut a.cachets, c.cachets, "les cachets", &mut corrigees);
        corriger(&mut a.heures, c.heures, "les heures", &mut corrigees);
        corriger(&mut a.brut, c.brut, "le brut", &mut corrigees);
    }
    ligne.periode = Some(periode.into());
    // Le numero d'objet ne se prend pas d'une image : rien sur la page ne le verifie, et une lettre mal reconnue
    // (« 177Z… » pour « 1777… ») ferait deux contrats de l'AEM et du bulletin d'une meme paie. Sans lui, deux pieces
    // du meme employeur aux memes dates se rapprochent par leurs compteurs (`retenues`).
    ligne.contrat.numero_objet = None;
    Ok(Ok((periode, ligne, corrigees)))
}

/// Une valeur `lue` que la personne dit `dite` : dite, elle la remplace, et ce qui change se dit dans `corrigees` ; vide,
/// la valeur lue reste.
fn corriger<G: socle::grandeurs::Grandeur + PartialEq>(lue: &mut Option<G>, dite: Option<G>, quoi: &str, corrigees: &mut Vec<String>) {
    let Some(d) = dite else { return };
    if *lue != Some(d) {
        let avant = match *lue {
            Some(l) => format!("{} lu", dit(l)),
            None => "non lu".to_string(),
        };
        corrigees.push(format!("{} ({}, {} dit)", quoi, avant, dit(d)));
    }
    *lue = Some(d);
}

/// CE QUI RESTE A VERIFIER D'UNE PAGE LUE SUR UNE IMAGE (`v`) : chaque valeur a verifier, en mots (quoi, ce qui est lu,
/// pourquoi) et ou elle se lit ; rien quand la personne a verifie la paie (`correction` : sa rangee ouverte dans le
/// tableau des paies).
fn doutes_de_l_image<'v>(v: &'v import::bulletin_lu::ValeursDUneImage, correction: Option<&CorrectionDUnePaie>) -> Vec<(&'static str, String, &'v str, &'v import::bulletin_lu::OuElleSeLit)> {
    if correction.is_some() {
        return Vec::new();
    }
    let unite = |g: String, mot: &str| format!("{} {}(s)", g, mot);
    [
        ("la période", v.periode.doute(), v.periode.valeur().map(|p| dates_lues(Some(p)).trim_end_matches(" : ").to_string())),
        ("le brut", v.brut.doute(), v.brut.valeur().map(euros)),
        ("les cachets", v.cachets.doute(), v.cachets.valeur().map(|g| unite(dit(g), "cachet"))),
        ("les heures", v.heures.doute(), v.heures.valeur().map(|g| unite(dit(g), "heure"))),
    ]
    .into_iter()
    .filter_map(|(quoi, doute, lu)| match (doute, lu) {
        (Some((pourquoi, ou)), Some(lu)) => Some((quoi, lu, pourquoi, ou)),
        _ => None,
    })
    .collect()
}

/// OU SE LIT, SUR L'IMAGE DE LA PAGE `p`, UNE VALEUR A VERIFIER (`ou`) : la boite des mots reconnus qui la portent, et de
/// leur rang (en pixels, avec une marge), pour que la personne la voie telle qu'elle est imprimee. La recherche ne decide
/// rien : elle dit ou regarder. Aucune : rien ne s'y retrouve. Une valeur que la lecture a deja placee (`OuElleSeLit::Ici`,
/// une AEM) se montre la ou elle se lit ; les jours travailles d'un bulletin (`jours_travailles`) disent ou se lisent ses
/// jours.
fn ou_sur_l_image(p: &PageLueSurImage, ou: &import::bulletin_lu::OuElleSeLit, jours_travailles: &[Jour], v: &import::bulletin_lu::ValeursDUneImage) -> Option<[u32; 4]> {
    use import::bulletin_lu::{NomDeCumul, OuElleSeLit};
    // Un mot pour s'y retrouver : ses lettres et ses chiffres, en minuscules ; un nombre, ses chiffres et sa virgule, sans
    // les zeros qui finissent ses decimales (« 244,20 » et « 244,2 » se retrouvent).
    let canon = |t: &str| -> String { t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() };
    let chiffres = |t: &str| -> String {
        let n: String = t.chars().filter(|c| c.is_ascii_digit() || *c == ',' || *c == '.').map(|c| if c == '.' { ',' } else { c }).collect();
        match n.contains(',') {
            true => n.trim_end_matches('0').trim_end_matches(',').to_string(),
            false => n,
        }
    };
    let union = |a: [u32; 4], b: [u32; 4]| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])];
    let milieu = |m: &MotLuSurImage| (m.boite[1] + m.boite[3]) / 2;
    // Le rang d'un mot : les mots dont le milieu tombe dans sa hauteur.
    let rang = |m: &MotLuSurImage| p.mots.iter().filter(|x| (m.boite[1]..=m.boite[3]).contains(&milieu(x))).fold(m.boite, |a, x| union(a, x.boite));
    let meme_rang = |a: &MotLuSurImage, x: &MotLuSurImage| (a.boite[1]..=a.boite[3]).contains(&milieu(x));
    let trouve: Option<[u32; 4]> = match ou {
        OuElleSeLit::Ici(b) => Some(*b),
        OuElleSeLit::Lignes(libelles) => libelles
            .iter()
            .filter_map(|l| {
                let jetons: Vec<String> = l.split_whitespace().map(canon).filter(|j| j.chars().count() >= 3).collect();
                let premier = jetons.first()?;
                // Le rang ou se retrouvent le plus de mots du libelle, parmi ceux qui portent son premier mot.
                p.mots
                    .iter()
                    .filter(|m| canon(&m.texte) == *premier)
                    .max_by_key(|m| p.mots.iter().filter(|x| meme_rang(m, x) && jetons.contains(&canon(&x.texte))).count())
                    .map(rang)
            })
            .reduce(union),
        OuElleSeLit::Periode => {
            let debut = v.periode.valeur().map(|x| x.debut().jj_mm_aaaa())?;
            p.mots.iter().find(|m| m.texte.contains(&debut)).map(rang)
        }
        OuElleSeLit::DatesTravaillees => {
            // Le rang qui porte le plus de jours travailles (« 13/05 », chacun une fois) : celui des dates travaillees,
            // pas celui de la periode.
            let jours: Vec<String> = jours_travailles.iter().map(|j| j.jj_mm_aaaa().chars().take(5).collect()).collect();
            let porte = |m: &MotLuSurImage| jours.iter().any(|j| m.texte.contains(j.as_str()));
            let sur_son_rang = |m: &MotLuSurImage| jours.iter().filter(|j| p.mots.iter().any(|x| meme_rang(m, x) && x.texte.contains(j.as_str()))).count();
            p.mots.iter().filter(|m| porte(m)).max_by_key(|m| (sur_son_rang(m), std::cmp::Reverse(m.boite[1]))).map(rang)
        }
        OuElleSeLit::Brut => {
            let montant = chiffres(&socle::texte::virgule(v.brut.valeur()?.au_centime()));
            let portent: Vec<&MotLuSurImage> = p.mots.iter().filter(|m| chiffres(&m.texte) == montant).collect();
            let au_brut = portent.iter().find(|m| p.mots.iter().any(|x| meme_rang(m, x) && canon(&x.texte).starts_with("brut")));
            au_brut.or(portent.first()).map(|m| rang(m))
        }
        OuElleSeLit::Cumul(n) => {
            let (debut_du_nom, valeur) = match n {
                NomDeCumul::Cachets => ("cachet", v.cachets.valeur().map(dit)),
                NomDeCumul::Heures => ("heure", v.heures.valeur().map(dit)),
                _ => return None,
            };
            let valeur = chiffres(&valeur?);
            let noms: Vec<&MotLuSurImage> = p.mots.iter().filter(|m| canon(&m.texte).starts_with(debut_du_nom)).collect();
            // La valeur sur le rang du nom du cumul, ou sous lui dans sa colonne.
            p.mots.iter().filter(|m| !valeur.is_empty() && chiffres(&m.texte) == valeur).find_map(|m| {
                noms.iter()
                    .find(|x| meme_rang(m, x) || (x.boite[3] <= m.boite[1] && x.boite[0] <= m.boite[2] && m.boite[0] <= x.boite[2]))
                    .map(|x| union(m.boite, x.boite))
            })
        }
    };
    // Une marge d'une hauteur de lettre autour, dans l'image.
    trouve.map(|[x0, y0, x1, y1]| {
        let h = (y1 - y0).max(1);
        [x0.saturating_sub(h), y0.saturating_sub(h / 2), (x1 + h).min(p.largeur), (y1 + h / 2).min(p.hauteur)]
    })
}

/// Les dates qu'une piece qui ne compte pas laisse lire, en tete de ce qui s'en dit ; aucune : rien.
fn dates_lues(p: Option<Periode>) -> String {
    match p {
        Some(p) if p.debut() == p.fin() => format!("le {} : ", p.fin().jj_mm_aaaa()),
        Some(p) => format!("du {} au {} : ", p.debut().jj_mm_aaaa(), p.fin().jj_mm_aaaa()),
        None => String::new(),
    }
}

/// LA SORTE D'UNE PIECE, telle qu'une phrase la nomme, et son pronom.
fn sorte_dite(nature: NatureDUnePiece) -> (&'static str, &'static str) {
    match nature {
        NatureDUnePiece::Aem | NatureDUnePiece::AemSurImage => ("AEM", "elle"),
        NatureDUnePiece::Aer => ("AER", "elle"),
        NatureDUnePiece::Guso => ("Feuillet GUSO", "il"),
        NatureDUnePiece::Certificat => ("Certificat Congés Spectacles", "il"),
        NatureDUnePiece::Bulletin | NatureDUnePiece::Image => ("Bulletin", "il"),
        NatureDUnePiece::Archive => ("Archive", "elle"),
        NatureDUnePiece::Copie => ("Copie", "elle"),
        NatureDUnePiece::Contrat => ("Contrat", "il"),
    }
}

/// UNE PAGE QUI NE COMPTE PAS, en une phrase qui la nomme (« AEM du … au … : raison, elle ne compte pas. ») : la liste
/// des pieces la dit telle quelle.
fn ne_compte_pas(nature: NatureDUnePiece, periode: Option<Periode>, raison: &str) -> String {
    let (quoi, pronom) = sorte_dite(nature);
    let ou = match dates_lues(periode) {
        d if d.is_empty() => " : ".to_string(),
        d => format!(" {}", d),
    };
    format!("{}{}{}, {} ne compte pas.", quoi, ou, raison, pronom)
}

/// UNE PIECE QUI NE SE LIT PAS EN ENTIER : ce qui l'empeche (la raison du lecteur) ne se dit pas, la personne n'en a
/// rien a faire ; elle peut saisir sa paie elle-meme.
fn ne_se_lit_pas_en_entier(nature: NatureDUnePiece, periode: Option<Periode>) -> String {
    let (_, pronom) = sorte_dite(nature);
    format!("{} Ajoutez sa paie en bas de vos paies.", ne_compte_pas(nature, periode, &format!("{} ne se lit pas en entier", pronom)))
}

/// CE QUI NE SE LIT PAS DANS UNE AEM DEPOSEE (`import::dsn_aem::PourquoiUneAem`), en mots simples, avec quoi faire : un
/// contrat qui ne se lit pas se saisit en bas des paies. Sa copie que le disque ne rend pas est une erreur du disque.
fn aem_qui_ne_se_lit_pas(n: &import::dsn_aem::NoteDUneAem) -> R<String> {
    use import::dsn_aem::PourquoiUneAem as P;
    let contrat = match &n.pourquoi {
        P::Fichier(e) => return Err(socle::echec::erreur(Classe::Disque, socle::mots!("La copie de l'AEM {} ne se lit pas : {}.", n.fichier, e))),
        P::Nir => "Le numéro de sécurité sociale d'un contrat de cette AEM ne se lit pas",
        P::Dates => "Les dates d'un contrat de cette AEM ne se lisent pas",
        P::FinAvantDebut => "Un contrat de cette AEM finit avant de commencer",
        P::DateDAttestation => "La date d'attestation d'un contrat de cette AEM ne se lit pas",
        P::Compteurs => "Les heures, les cachets ou les jours d'un contrat de cette AEM ne se lisent pas",
        P::NumeroObjet(_) => return Ok("Le numéro d'objet d'un contrat de cette AEM ne se lit pas : le contrat compte sans lui.".to_string()),
    };
    Ok(format!("{} : ce contrat ne compte pas. Ajoutez sa paie en bas de vos paies.", contrat))
}

/// UNE PAGE D'AEM QUI N'ATTESTE PAS DE CONTRAT (`import::aem_lu::Aem::ce_qui_manque` ; `partiel` : ce qui s'en lit,
/// aucun quand ses libelles ne se lisent pas), en mots simples, avec quoi faire. Ce que la page dit d'elle-meme qui ne
/// tient pas (`ManqueDUneAem::Faute`) est la phrase du lecteur : elle ne se montre pas, l'AEM ne se lit pas en entier.
/// Une AEM lue que le lecteur refuse sans rien lui trouver a redire est un defaut du logiciel.
fn aem_refusee(sorte: NatureDUnePiece, partiel: Option<&import::aem_lu::Aem>) -> R<String> {
    use import::aem_lu::{CaseDUneAem as C, ManqueDUneAem as M};
    let periode = partiel.and_then(|a| a.periode);
    let ajoutez = "Ajoutez sa paie en bas de vos paies.";
    let Some(a) = partiel else {
        return Ok(format!("{} {}", ne_compte_pas(sorte, None, "ses libellés s'impriment en signes qui ne se lisent pas"), ajoutez));
    };
    Ok(match a.ce_qui_manque() {
        None => return Err(socle::echec::erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une AEM lue est refusée sans rien qui lui manque.").to_string())),
        Some(M::Corrige(c)) => format!(
            "{} Déposez le bulletin du même mois.",
            ne_compte_pas(sorte, periode, &format!("c'est une AEM {}, qui corrige une autre attestation", c.en_mots()))
        ),
        Some(M::Faute(_)) => ne_se_lit_pas_en_entier(sorte, periode),
        Some(M::Cases(cases)) => {
            // Chaque case, et si elle se dit au pluriel.
            let dits: Vec<(&str, bool)> = cases
                .iter()
                .map(|c| match c {
                    C::Nir => ("le numéro de sécurité sociale", false),
                    C::Mois => ("le mois", false),
                    C::Dates => ("les dates du contrat", true),
                    C::Compteurs => ("les heures, les cachets et les jours", true),
                    C::Brut => ("le salaire brut", false),
                    C::Periode => ("des dates dans le mois de l'attestation", true),
                })
                .collect();
            let verbe = match dits.as_slice() {
                [(_, false)] => "ne se lit pas",
                _ => "ne se lisent pas",
            };
            let mots: Vec<&str> = dits.iter().map(|(m, _)| *m).collect();
            format!("{} {}", ne_compte_pas(sorte, periode, &format!("{} {}", et_dits(&mots), verbe)), ajoutez)
        }
    })
}

/// UN BULLETIN QUI NE SE LIT PAS EN ENTIER, dont les dates ne se lisent pas : sa page `page` (a partir de 1) le situe
/// dans son fichier ; la personne peut saisir sa paie elle-meme.
fn bulletin_de_la_page(page: usize) -> String {
    format!("Le bulletin de la page {} ne se lit pas en entier : il ne compte pas. Ajoutez sa paie en bas de vos paies.", page)
}

/// LES CHIFFRES D'UNE PAIE, tels que la personne les lit (« 16 h, 2 cachets, 4 jours, 244,20 € ») : seulement ceux qui
/// sont dits, au singulier sous deux ; « aucun chiffre » quand rien ne l'est.
fn chiffres_dits(heures: Option<Heures>, cachets: Option<Cachets>, jours: Option<Jours>, brut: Option<Montant>) -> String {
    use socle::texte::{au_pluriel, par_milliers};
    let dits: Vec<String> = [
        heures.map(socle::texte::heures),
        cachets.map(|c| format!("{} {}", par_milliers(c), if au_pluriel(c) { "cachets" } else { "cachet" })),
        jours.map(|j| format!("{} {}", par_milliers(j), if au_pluriel(j) { "jours" } else { "jour" })),
        brut.map(euros),
    ]
    .into_iter()
    .flatten()
    .collect();
    match dits.is_empty() {
        true => "aucun chiffre".to_string(),
        false => dits.join(", "),
    }
}

/// Le nom d'une personne, tel qu'une piece l'imprime.
fn nom_de(identite: &declarations::identite::IdentiteDeclaree) -> Option<String> {
    let mots: Vec<&str> = [identite.prenoms.as_deref(), identite.nom.as_deref()].into_iter().flatten().filter(|m| !m.trim().is_empty()).collect();
    (!mots.is_empty()).then(|| mots.join(" "))
}

/// CE QUE LE DOSSIER DIT : les pieces lues, et une phrase par fichier.
struct DossierDesPieces {
    attestees: Vec<Attestee>,
    pieces: DitDesPieces,
    /// Les paies des bulletins deposes qui ne se comparent pas au minimum de leur convention, pour l'editeur.
    non_comparees: Vec<MinimumNonCompare>,
    /// Chaque bulletin lu ligne par ligne, avec sa convention, pour l'editeur (`import::ecarts::noter_les_bulletins_deposes`).
    lignes_lues: Vec<(Option<droit::fiche::Idcc>, engagement::ecarts::Comparaison)>,
}

/// CE QU'EST UNE PIECE DEPOSEE, tel que le tri et la lecture l'ont reconnu : sa ligne le dit (`pieces_dites`). Une piece
/// que rien ne reconnait n'en a pas (une DSN, un fichier qui ne se lit pas).
#[derive(Clone, Copy, PartialEq, Eq)]
enum NatureDUnePiece {
    Bulletin,
    Image,
    /// Une piece en image (un scan, ou un PDF dont le texte ne porte que les valeurs) dont les pages lues sont des AEM.
    AemSurImage,
    Certificat,
    Aem,
    /// L'AER Cinéma Spectacle de France Travail, lue par les cases de son formulaire (`aem_lu::lire_un_formulaire`).
    Aer,
    /// Le feuillet du GUSO d'un employeur occasionnel, lu de meme.
    Guso,
    Archive,
    Copie,
    /// Un contrat de travail, lu par le lecteur des contrats (`import::contrat_lu`), par son texte.
    Contrat,
}

/// CE QUE LA ROUTE DIT DES PIECES DEPOSEES, fichier par fichier : chaque fichier pose a la racine de `mes-pieces/` (une
/// archive tient ce qu'elle contient), meme s'il n'y a rien a en dire : sa nature, ses employeurs, ses phrases, et les
/// dates qu'une piece qui ne compte pas laisse lire. Le calcul se fait sans les pieces dont rien ne se lit (Léandre,
/// 30/11/2026 : « ça n'empêche pas de faire le calcul ») ; la ligne de chacune le dit (`pieces_dites`).
#[derive(Default)]
struct DitDesPieces {
    fichiers: BTreeMap<String, CeQuiSeDitDUnFichier>,
}

/// Ce que la route dit d'un fichier pose : sa nature (ce que le tri et la lecture en ont reconnu ; aucune : rien de
/// reconnu), les employeurs que ses pieces disent (aucun : aucun n'est lu), ses phrases, et les dates de ses pages qui
/// ne comptent pas, quand elles se lisent (`dates`).
#[derive(Default)]
struct CeQuiSeDitDUnFichier {
    nature: Option<NatureDUnePiece>,
    employeurs: std::collections::BTreeSet<String>,
    dit: Vec<String>,
    dates: Vec<Periode>,
    /// Les employeurs que disent ses pages qui ne comptent pas, quand ils se verifient (une AEM sur une image dont les
    /// dates ne se lisent pas, son Siret juste) : l'engagement dont elle est se cherche chez eux seuls (`pieces_dites`).
    chez: std::collections::BTreeSet<CleDEmployeur>,
    /// Une piece en image, pose lui-meme : son nombre de pages, que la charge peut porter lues (`lu_sur_image`).
    sur_image: Option<usize>,
    /// Ses valeurs lues sur l'image qui restent a verifier, chacune avec le bout de l'image ou elle se lit.
    a_verifier: Vec<BoutAVerifier>,
    /// Ses paies sous le minimum de leur convention (`minimum_du_bulletin`).
    minimums: Vec<MinimumDit>,
    /// Ce que sa ligne dit toujours, quoi qu'il s'en lise d'autre, avec ce qu'il faut faire (`a_faire_dire` : une
    /// archive rangee dedans qui ne s'ouvre pas).
    a_faire: Vec<String>,
    /// Le jour ou le PDF dit avoir ete fait, quand il se lit et vaut quelque chose (`fait_le`) : seul un PDF que la route
    /// lirait sur son image le lit.
    fait_le: Option<Jour>,
    /// Fait avant le premier jour qu'une paie doit atteindre pour compter (`premier_jour_qui_compte`) : ce jour-la ; la
    /// piece ne se lit pas sur son image, et ne compte pas.
    trop_ancienne: Option<Jour>,
}

/// UNE LIGNE D'UNE PIECE DEPOSEE COMPAREE AU MINIMUM DE SA CONVENTION, sur la ligne de sa piece : une paie d'un
/// bulletin sous le minimum (la maquette de Leandre du 04/12/2026, ticket #736), une ligne de travail d'un contrat
/// (route `relecture-des-contrats`) ; la phrase, chiffres a l'appui, et le lien qui ouvre l'article qui fixe le minimum
/// (`droit::source::TexteALire`, l'adresse de la bulle « i » du logiciel).
///
/// Une ligne d'une pièce déposée comparée au minimum de sa convention, telle qu'on la dit : une paie d'un bulletin sous
/// le minimum sur la page des droits, une ligne de travail d'un contrat sous ou au minimum (route
/// `relecture-des-contrats`) ; la phrase (ce qui a été payé et le minimum) et le lien vers l'article (ce que l'écran
/// dit d'un `engagement::minima::MinimumDUneLigne`) ; une ligne d'une pièce déposée qui ne se compare pas, telle
/// qu'elle part chez l'éditeur en incident (la convention lue, l'emploi imprimé, la rubrique, et la cause, un
/// `engagement::minima::ManqueAuMinimum` ; rien de personnel) ; d'où viennent ces lignes (les bulletins de la page des
/// droits, les contrats relus) : ce que l'incident nomme et ce que son résumé dit ; `MinimumNonCompare` ;
/// `PiecesComparees`.
#[derive(Debug, Serialize)]
pub(crate) struct MinimumDit {
    pub(crate) phrase: String,
    pub(crate) lire: droit::source::TexteALire,
}

/// UNE LIGNE D'UNE PIECE DEPOSEE QUI NE SE COMPARE PAS AU MINIMUM DE SA CONVENTION (une paie d'un bulletin, une ligne
/// de travail d'un contrat), telle qu'elle part chez l'editeur (`noter_les_minimums_non_compares`) : rien de personnel,
/// ni nom, ni NIR, ni montant ; la convention lue, l'emploi tel qu'imprime, la regle de la rubrique de la ligne, et ce
/// qui a manque.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(crate) struct MinimumNonCompare {
    pub(crate) idcc: Option<droit::fiche::Idcc>,
    pub(crate) emploi: Option<String>,
    pub(crate) rubrique: Option<droit::catalogue::RegleDeRubrique>,
    pub(crate) manque: engagement::minima::ManqueAuMinimum,
}

/// LES DATES D'UNE PAIE, en mots : « du 12/05/2026 au 15/05/2026 », « le 12/05/2026 », ou sa seule fin quand son debut
/// n'est pas dit.
fn dates_en_mots(debut: Option<Jour>, fin: Jour) -> String {
    match debut {
        Some(d) if d != fin => format!("du {} au {}", d.jj_mm_aaaa(), fin.jj_mm_aaaa()),
        Some(_) => format!("le {}", fin.jj_mm_aaaa()),
        None => format!("finissant le {}", fin.jj_mm_aaaa()),
    }
}

/// UNE PAIE EN MOTS, telle que la personne la reconnait, la seule facon de la dire : ses dates, et son employeur quand
/// il se lit (« la paie du 12/05/2026 au 15/05/2026 chez Théâtre X »).
fn paie_en_mots(debut: Option<Jour>, fin: Jour, employeur: Option<&str>) -> String {
    match employeur {
        Some(e) => format!("la paie {} chez {}", dates_en_mots(debut, fin), e),
        None => format!("la paie {}", dates_en_mots(debut, fin)),
    }
}

/// L'EMPLOYEUR D'UNE PIECE, en mots, tel que le moteur l'a lu : sa raison sociale, sinon son Siren ; aucun quand la
/// piece ne dit pas un employeur seul.
fn employeur_lu(raison_sociale: Option<&String>, cle: &CleDEmployeur) -> Option<String> {
    match (raison_sociale.map(|r| r.trim()).filter(|r| !r.is_empty()), cle) {
        (Some(r), _) => Some(r.to_string()),
        (None, CleDEmployeur::Dit(e)) => Some(e.en_mots()),
        (None, CleDEmployeur::Seule(_)) => None,
    }
}

/// Le fichier pose d'ou vient le chemin `chemin` (relatif au dossier ; dans une archive, `lot.zip/x.pdf` : `lot.zip`).
fn fichier_pose(chemin: &str) -> &str {
    match chemin.split_once('/') {
        Some((fichier, _)) => fichier,
        None => chemin,
    }
}

impl DitDesPieces {
    /// Le fichier d'ou vient `chemin`, sans rien en dire.
    fn fichier(&mut self, chemin: &str) {
        self.fichiers.entry(fichier_pose(chemin).to_string()).or_default();
    }

    /// Les dates `periode` d'une page de `chemin` qui ne compte pas, quand elles se lisent : sa ligne dit si le bulletin
    /// de cette paie est deja la (`pieces_dites`).
    fn dates(&mut self, chemin: &str, periode: Option<Periode>) {
        if let Some(p) = periode {
            self.fichiers.entry(fichier_pose(chemin).to_string()).or_default().dates.push(p);
        }
    }

    /// Ce que la route dit de `chemin` : la phrase, sous le fichier pose, precedee du chemin dans l'archive. Une page ne
    /// se nomme pas par son numero, qui ne dit rien a la personne : ses dates la disent.
    fn dire(&mut self, chemin: &str, phrase: &str) {
        let pose = fichier_pose(chemin);
        let dedans = chemin.strip_prefix(pose).and_then(|r| r.strip_prefix('/'));
        let dite = match dedans {
            None => {
                // La phrase seule commence par une capitale ; le reste tel qu'il s'ecrit (« AEM », « DSN »).
                let mut c = phrase.chars();
                c.next().into_iter().flat_map(char::to_uppercase).chain(c).collect()
            }
            Some(d) => format!("{} : {}", d, phrase),
        };
        self.fichiers.entry(pose.to_string()).or_default().dit.push(dite);
    }

    /// Ce que la route dit de `chemin` (`dire`), que la ligne du fichier pose dit aussi, avec ce qu'il faut faire, meme
    /// quand d'autres de ses pieces se lisent.
    fn a_faire_dire(&mut self, chemin: &str, phrase: &str) {
        self.dire(chemin, phrase);
        let f = self.fichiers.entry(fichier_pose(chemin).to_string()).or_default();
        if let Some(d) = f.dit.last().cloned() {
            f.a_faire.push(d);
        }
    }

    /// La phrase `phrase` sous le fichier pose d'ou vient `chemin`, telle quelle.
    fn dire_tel_quel(&mut self, chemin: &str, phrase: String) {
        self.fichiers.entry(fichier_pose(chemin).to_string()).or_default().dit.push(phrase);
    }

    /// La nature du fichier `chemin`, quand il est pose lui-meme (un fichier dans une archive : l'archive a la sienne).
    fn nature(&mut self, chemin: &str, nature: NatureDUnePiece) {
        if fichier_pose(chemin) == chemin {
            self.fichiers.entry(chemin.to_string()).or_default().nature = Some(nature);
        }
    }

    /// Le fichier pose `chemin` est une image de `pages` page(s) : ses mots reconnus se lisent dans `lu_sur_image`.
    fn sur_image(&mut self, chemin: &str, pages: usize) {
        if fichier_pose(chemin) == chemin {
            self.fichiers.entry(chemin.to_string()).or_default().sur_image = Some(pages);
        }
    }

    /// Le PDF pose `chemin`, que la route lirait sur son image, dit avoir ete fait le `fait` (aucun : rien qui vaille) ;
    /// fait dans un mois qui finit avant `premier` (aucun : rien ne s'ecarte), il est trop ancien pour compter, sa ligne
    /// le dit, et il ne se lit pas sur son image : rendu `true`. Le mois entier : la periode d'un bulletin peut etre son
    /// mois entier, et le bulletin s'editer avant la fin du mois (INFERENCE : la paie d'un mois ne finit pas apres lui).
    /// Un fichier dans une archive ne se lit pas sur son image (`sur_image`) : rien ne s'en note.
    fn fait_le(&mut self, chemin: &str, fait: Option<Jour>, premier: Option<Jour>) -> bool {
        if fichier_pose(chemin) != chemin {
            return false;
        }
        let f = self.fichiers.entry(chemin.to_string()).or_default();
        f.fait_le = fait;
        let Some(j) = fait.filter(|j| premier.is_some_and(|p| j.mois_civil().dernier_jour() < p)) else {
            return false;
        };
        f.trop_ancienne = Some(j);
        true
    }

    /// Une valeur a verifier du fichier pose `chemin` (une piece en image), et le bout de l'image ou elle se lit.
    fn a_verifier(&mut self, chemin: &str, bout: BoutAVerifier) {
        self.fichiers.entry(fichier_pose(chemin).to_string()).or_default().a_verifier.push(bout);
    }

    /// Une paie du fichier pose d'ou vient `chemin` sous le minimum de sa convention.
    fn sous_le_minimum(&mut self, chemin: &str, dit: MinimumDit) {
        self.fichiers.entry(fichier_pose(chemin).to_string()).or_default().minimums.push(dit);
    }

    /// Un employeur que dit une piece du fichier pose d'ou vient `chemin` ; aucun : rien a noter.
    fn employeur(&mut self, chemin: &str, employeur: Option<String>) {
        if let Some(e) = employeur {
            self.fichiers.entry(fichier_pose(chemin).to_string()).or_default().employeurs.insert(e);
        }
    }

    /// L'employeur verifie d'une page de `chemin` qui ne compte pas (`CeQuiSeDitDUnFichier::chez`).
    fn chez(&mut self, chemin: &str, employeur: Option<CleDEmployeur>) {
        if let Some(e) = employeur {
            self.fichiers.entry(fichier_pose(chemin).to_string()).or_default().chez.insert(e);
        }
    }
}

/// UN CONTRAT QUI NE COMPTE PAS (`raison`), et ce qu'il y a a faire : sa paie se saisit en bas des paies.
fn contrat_qui_ne_compte_pas(periode: Option<Periode>, raison: &str) -> String {
    format!("{} Ajoutez sa paie en bas de vos paies.", ne_compte_pas(NatureDUnePiece::Contrat, periode, raison))
}

/// UN CONTRAT DEPOSE, lu dans le fichier pose `nom` (`import::contrat_lu`) : la personne par son numero de securite
/// sociale, l'employeur par son Siret (`cle_d_employeur`, comme les autres pieces), ses dates,
/// son numero d'objet, ses heures et ses cachets (ses lignes de travail qui se declarent en heures ou en cachets,
/// `TravailImprime::declaree`), son brut, et artiste ou technicien par le metier du catalogue que son emploi nomme, comme
/// pour un certificat (`statut_et_metier`). Sans numero de securite sociale, sans dates, sans Siret ou sans numero
/// d'objet, il ne compte pas, et sa ligne le
/// dit, avec quoi faire. Une unite dont une ligne ne se lit pas (des cachets a virgule), ou qu'aucune ligne ne dit, reste
/// vide : la paie la demande (`PaieComptee::manque`). Ses dates sont celles du contrat : son plafond s'y calcule.
fn contrat_depose(c: import::contrat_lu::ContratImprime, nom: &str, seules: &mut Seules, pieces: &mut DitDesPieces, attestees: &mut Vec<Attestee>) -> R<()> {
    use droit::catalogue::Unite;
    use engagement::ligne::QuantiteDeLigne;
    pieces.nature(nom, NatureDUnePiece::Contrat);
    let periode = match (c.debut, c.fin) {
        (Some(d), Some(f)) => match Periode::du_au(d, f) {
            Ok(p) => p,
            Err(_) => {
                pieces.dire(nom, &contrat_qui_ne_compte_pas(None, &format!("il finit le {}, avant de commencer le {}", f.jj_mm_aaaa(), d.jj_mm_aaaa())));
                return Ok(());
            }
        },
        _ => {
            pieces.dire(nom, &contrat_qui_ne_compte_pas(None, "ses dates ne se lisent pas"));
            return Ok(());
        }
    };
    // Comme pour un bulletin : il n'imprime pas de numero, ou celui qu'il imprime ne se lit pas.
    let nir = match &c.nir {
        Some(Ok(n)) => n.clone(),
        lu => {
            let raison = match lu {
                None => "il n'imprime pas de numéro de sécurité sociale",
                Some(_) => "son numéro de sécurité sociale ne se lit pas",
            };
            pieces.dire(nom, &contrat_qui_ne_compte_pas(Some(periode), raison));
            pieces.dates(nom, Some(periode));
            return Ok(());
        }
    };
    // Un contrat ne compte seul que s'il se confronte aux autres pieces de son engagement : l'employeur par son Siret
    // (la cle des bulletins et des AEM), l'engagement par son numero d'objet (ce qui distingue deux spectacles du meme
    // employeur aux memes dates, `Registre::pareils`). Sans l'un ou l'autre, il compterait a cote de son bulletin.
    let (Some(siret), Some(numero_objet)) = (c.siret.as_ref(), c.numero_objet.clone()) else {
        let raison = if c.siret.is_none() { "le Siret de son employeur ne se lit pas" } else { "le numéro d'objet du spectacle ne se lit pas" };
        pieces.dire(nom, &contrat_qui_ne_compte_pas(Some(periode), raison));
        pieces.dates(nom, Some(periode));
        return Ok(());
    };
    // Le total d'une unite sur ses lignes declarees ; aucune telle ligne, ou une qui ne se lit pas : vide.
    let lignes = |unite: Unite| c.travail.iter().filter(move |t| t.declaree && t.unite == unite);
    let heures: Option<Heures> = match lignes(Unite::Heure).next() {
        None => None,
        Some(_) => lignes(Unite::Heure).map(|t| match &t.quantite {
            Ok(QuantiteDeLigne::Heures(h)) => Some(*h),
            _ => None,
        }).sum(),
    };
    let cachets: Option<Cachets> = match lignes(Unite::Cachet).next() {
        None => None,
        Some(_) => lignes(Unite::Cachet).map(|t| match &t.quantite {
            Ok(QuantiteDeLigne::Cachets(n)) => Some(*n),
            _ => None,
        }).sum(),
    };
    let statut = match crate::importation::bulletins::statut_et_metier(None, c.emploi.as_deref(), false, c.idcc.as_ref()) {
        Ok(e) => e.ecrit.statut,
        Err(e) if matches!(e.classe, Some(Classe::Disque | Classe::DefautDuLogiciel)) => return Err(e),
        Err(_) => None,
    };
    let lue = cle_d_employeur(Some(siret.siren()), c.employeur.as_ref());
    let employeur = seules.cle(lue, nom, SANS_EMPLOYEUR, pieces);
    pieces.employeur(nom, employeur_lu(c.employeur.as_ref(), &employeur));
    attestees.push(Attestee {
        piece: nom.to_string(),
        fichier: fichier_pose(nom).to_string(),
        nir,
        employeur,
        raison_sociale: c.employeur.clone(),
        nom: None,
        naissance: None,
        periode,
        paie: PaieDeLaPiece::Contrat { heures, cachets, brut: c.brut, numero_objet: Some(numero_objet) },
        plafond: SourceDuPlafond::DuContrat { contrat: Some(periode), paie: periode },
        statut,
        salaire_d_enseignement: None,
        sur_image: None,
        cout: None,
    });
    Ok(())
}

/// LE DOSSIER LU, fichier par fichier, par les lecteurs de l'import ; `travail` : le dossier de travail (les archives
/// ouvertes, les AEM deposees copiees pour leur lecteur), efface par l'appelant ; `lu_sur_image` : les mots reconnus sur
/// les pieces en image, dans la charge `charge` ; `corrections` : les paies que la personne en a verifiees, leur fin
/// complete (`Ecartees`) ; un PDF fait (`fait_le`, au plus tard `aujourdhui`) avant le premier jour qu'une paie doit
/// atteindre pour compter (`premier_jour_qui_compte`) ne se lit pas sur son image.
fn lire_le_dossier(
    inst: &Path,
    dossier: &Path,
    travail: &Path,
    charge: &ChargeDroitsDesPieces,
    corrections: &[CorrectionDUnePaie],
    aujourdhui: Jour,
) -> R<DossierDesPieces> {
    let lu_sur_image = charge.lu_sur_image.as_deref();
    let corrections = Some(corrections);
    // Les pieces qui se lisent sur leur image se lisent apres celles qui se lisent par leur texte : la derniere paie de
    // celles-ci borne ce qu'une image peut encore compter (`premier_jour_qui_compte`). Chacune : le fichier (sa sorte : un
    // PDF a texte, dont les mots se reprennent du releve, un PDF sans texte, ou une photo, qui n'a pas de date de
    // fabrication que la route lise), son nom, la piece lue, et si c'est un PDF a texte.
    let mut sur_image: Vec<(&import::tri::Fichier, String, ImageLue, bool)> = Vec::new();
    // LA LECTURE DU DOSSIER, la meme qu'a l'import (`importation::lecture`) : les pieces en image sur les mots que la
    // charge porte.
    let mots = |f: &import::tri::Fichier| {
        Ok(match lu_sur_image.into_iter().flatten().find(|p| p.fichier == f.chemin.texte()) {
            Some(p) => import::lu_sur_image::MotsDeLaPiece::Lus(p.pages.clone()),
            None => import::lu_sur_image::MotsDeLaPiece::PasLue,
        })
    };
    let LectureDuDossier { tri, fichiers: lus } = crate::importation::lecture::lire(crate::importation::lecture::PourQui::LesDroits, dossier, &travail.join("tri"), &mots, mur::catalogues(inst).as_deref().map_err(Clone::clone))?;
    let mut pieces = DitDesPieces::default();
    // Une entree mise de cote se dit sous le fichier pose qui la porte (l'archive), ou sous son nom ; une entree sans nom
    // a la racine, sous le dossier.
    for m in &tri.mises_de_cote {
        let sous = match (&m.dans, &m.entree) {
            (Some(d), _) => d.texte().to_string(),
            (None, import::tri::EntreeDeCote::Nommee(n)) => n.clone(),
            (None, import::tri::EntreeDeCote::SansNom(_)) => MES_PIECES.texte().to_string(),
        };
        pieces.fichier(&sous);
        pieces.dire_tel_quel(&sous, m.dit());
    }
    let mut attestees = Vec::new();
    let mut non_comparees = Vec::new();
    let mut lignes_lues = Vec::new();
    let mut bulletins: Vec<(String, usize, NomDeFichier, import::bulletin_lu::BulletinLu, Nir)> = Vec::new();
    let aem_dir = travail.join("aem");
    // Les AEM deposees, par leur copie : le nom du fichier pose, et l'employeur s'il est seul.
    let mut aem_employeurs: BTreeMap<String, (String, Option<CleDEmployeur>, usize)> = BTreeMap::new();
    let mut seules = Seules::default();
    for (f, lu) in tri.fichiers.iter().zip(lus) {
        let nom = f.chemin.texte().to_string();
        pieces.fichier(&nom);
        match (f.sorte, lu) {
            (Sorte::Aem, _) => {
                let Some(copie) = nom_copie(f)? else { continue };
                std::fs::create_dir_all(&aem_dir).map_err(|e| socle::echec::du_disque(&aem_dir, &e).reclasser(Classe::Disque))?;
                let cible = aem_dir.join(copie.texte());
                std::fs::copy(&f.disque, &cible).map_err(|e| socle::echec::du_disque(&cible, &e).reclasser(Classe::Disque))?;
                let e = import::dsn_aem::employeur_aem(&f.disque)?;
                let siren = (e.sirens.len() == 1).then(|| e.sirens.keys().next().cloned()).flatten();
                aem_employeurs.insert(copie.texte().to_string(), (nom.clone(), cle_d_employeur(siren, None), e.sirens.len()));
                pieces.nature(&nom, NatureDUnePiece::Aem);
            }
            (_, LectureDUnFichier::Texte(PdfLu { lu, bulletins: lectures, sans_son_texte })) => {
                let Some(copie) = nom_copie(f)? else { continue };
                // LES CERTIFICATS D'EMPLOI CONGES SPECTACLES du fichier se lisent a part (`certificat_lu`), pas comme des
                // bulletins, comme a l'import (`importation::bulletins`) ; ses autres pages se lisent ensuite.
                let mut pages_certificats = std::collections::HashSet::new();
                let mut certificats_lus = 0usize;
                let PdfOuvert { certificats, aem, formulaire } = match lu {
                    Ok(o) => o,
                    Err(e) => {
                        pieces.dire(&nom, &fichier_illisible(e)?);
                        continue;
                    }
                };
                // L'AER CINEMA SPECTACLE ET LE FEUILLET DU GUSO se lisent par leurs cases (`aem_lu::lire_un_formulaire`),
                // comme a l'import (`importation::bulletins`) : chaque periode entre comme une AEM, et le fichier n'est
                // rien d'autre. Plusieurs periodes tiennent sur une page : chacune se nomme aussi par ses dates.
                let sorte = match formulaire {
                    Some(Formulaire::Aer) => NatureDUnePiece::Aer,
                    Some(Formulaire::Guso) => NatureDUnePiece::Guso,
                    Some(Formulaire::Aem) | None => NatureDUnePiece::Aem,
                };
                for pc in certificats {
                    pages_certificats.insert(pc.page);
                    let c = match pc.resultat {
                        Ok(c) => c,
                        Err((_, partiel)) => {
                            pieces.dire(&nom, &ne_se_lit_pas_en_entier(NatureDUnePiece::Certificat, partiel.periode));
                            pieces.dates(&nom, partiel.periode);
                            continue;
                        }
                    };
                    let (Some(nir), Some(periode)) = (c.identite.nir.clone(), c.periode) else {
                        let manque = match (c.identite.nir.is_some(), c.periode.is_some()) {
                            (false, false) => "ni numéro de sécurité sociale ni dates",
                            (false, true) => "pas de numéro de sécurité sociale",
                            (true, _) => "pas ses dates",
                        };
                        pieces.dire(&nom, &ne_compte_pas(NatureDUnePiece::Certificat, c.periode, &format!("il n'imprime {}", manque)));
                        pieces.dates(&nom, c.periode);
                        continue;
                    };
                    // Artiste ou technicien : l'emploi, quand il nomme un metier du catalogue, comme pour un bulletin ; il
                    // dit si le nombre du certificat compte des cachets ou des jours (`contrat_du_certificat`).
                    // Quand il ne se lit pas, la paie ne compte pas, et la ligne de sa piece dit quoi faire (`a_faire`).
                    let statut = match crate::importation::bulletins::statut_et_metier(None, c.emploi.as_deref(), false, None) {
                        Ok(e) => e.ecrit.statut,
                        Err(e) if matches!(e.classe, Some(Classe::Disque | Classe::DefautDuLogiciel)) => return Err(e),
                        Err(_) => None,
                    };
                    let ligne = match contrat_du_certificat(&c, statut, None, &copie) {
                        Ok((ligne, _)) => ligne,
                        Err(e) if matches!(e.classe, Some(Classe::Disque | Classe::DefautDuLogiciel)) => return Err(e),
                        Err(_) => {
                            pieces.dire(&nom, &ne_se_lit_pas_en_entier(NatureDUnePiece::Certificat, Some(periode)));
                            pieces.dates(&nom, Some(periode));
                            continue;
                        }
                    };
                    let lue = cle_d_employeur(c.employeur.siret.as_ref().map(droit::fiche::Siret::siren), c.employeur.raison_sociale.as_ref());
                    let piece = format!("{}, page {}", nom, pc.page);
                    let employeur = seules.cle(lue, &nom, SANS_EMPLOYEUR, &mut pieces);
                    pieces.employeur(&nom, employeur_lu(c.employeur.raison_sociale.as_ref(), &employeur));
                    attestees.push(Attestee {
                        piece,
                        fichier: fichier_pose(&nom).to_string(),
                        nir,
                        employeur,
                        raison_sociale: c.employeur.raison_sociale.clone(),
                        nom: c.nom_complet.clone().or_else(|| nom_de(&c.identite)),
                        naissance: c.identite.naissance.and_then(|n| n.jour()),
                        periode,
                        paie: PaieDeLaPiece::Attestee { ligne, source: Source::Certificat, bloc: BlocDImport::Certificats },
                        // Les dates du certificat sont celles du contrat (« DEBUT », « FIN » : `certificat_lu`).
                        plafond: SourceDuPlafond::DuContrat { contrat: Some(periode), paie: periode },
                        statut,
                        salaire_d_enseignement: None,
                        sur_image: None,
                        cout: None,
                    });
                    certificats_lus += 1;
                }
                if certificats_lus > 0 {
                    pieces.nature(&nom, NatureDUnePiece::Certificat);
                }
                if !aem.is_empty() {
                    for p in aem {
                        if formulaire.is_none() && pages_certificats.contains(&p.page) {
                            continue;
                        }
                        let import::aem_lu::Lecture::Lue(a) = p.lecture else {
                            if let import::aem_lu::Lecture::Refusee { partiel, .. } = p.lecture {
                                let dates = partiel.as_ref().and_then(|a| a.periode);
                                pieces.dire(&nom, &aem_refusee(sorte, partiel.as_ref())?);
                                pieces.dates(&nom, dates);
                            }
                            continue;
                        };
                        let (Some(nir), Some(periode)) = (a.identite.nir.clone(), a.periode) else {
                            let manque = match (a.identite.nir.is_some(), a.periode.is_some()) {
                                (false, false) => "ni numéro de sécurité sociale ni période",
                                (false, true) => "pas de numéro de sécurité sociale",
                                (true, _) => "pas de période",
                            };
                            pieces.dire(&nom, &ne_compte_pas(sorte, a.periode, &format!("{} n'imprime {}", sorte_dite(sorte).1, manque)));
                            continue;
                        };
                        let ligne = match contrat_de_l_aem(&a, None, &copie) {
                            Ok((ligne, _)) => ligne,
                            Err(e) if matches!(e.classe, Some(Classe::Disque | Classe::DefautDuLogiciel)) => return Err(e),
                            Err(_) => {
                                pieces.dire(&nom, &ne_se_lit_pas_en_entier(sorte, Some(periode)));
                                pieces.dates(&nom, Some(periode));
                                continue;
                            }
                        };
                        // Le contrat entier, quand l'AEM imprime son embauche et sa fin : il dit si l'engagement est court.
                        // Une embauche apres la fin : les dates de l'AEM sont incoherentes, la route le dit, et le
                        // contrat entier ne se connait pas.
                        let contrat_imprime = match (a.embauche, a.fin_contrat) {
                            (Some(d), Some(f)) => match Periode::du_au(d, f) {
                                Ok(c) => Some(c),
                                Err(_) => {
                                    pieces.dire(&nom, &format!("{} {}son embauche, le {}, est après la fin de son contrat, le {} : vérifiez ses dates.", sorte_dite(sorte).0, dates_lues(Some(periode)), d.jj_mm_aaaa(), f.jj_mm_aaaa()));
                                    None
                                }
                            },
                            _ => None,
                        };
                        let lue = cle_d_employeur(a.employeur.siret.as_ref().map(droit::fiche::Siret::siren), a.employeur.raison_sociale.as_ref());
                        let piece = match formulaire.is_some() {
                            true => format!("{}, page {}, du {} au {}", nom, p.page, periode.debut().jj_mm_aaaa(), periode.fin().jj_mm_aaaa()),
                            false => format!("{}, page {}", nom, p.page),
                        };
                        let employeur = seules.cle(lue, &nom, SANS_EMPLOYEUR, &mut pieces);
                        pieces.employeur(&nom, employeur_lu(a.employeur.raison_sociale.as_ref(), &employeur));
                        // Artiste ou technicien : l'AER ne l'imprime pas, le feuillet du GUSO le coche ; son emploi, quand il nomme un metier du
                        // catalogue, le dit, comme pour un certificat.
                        let statut = match (a.statut, a.formulaire != Formulaire::Aem) {
                            (Some(s), _) => Some(s),
                            (None, true) => match crate::importation::bulletins::statut_et_metier(None, a.emploi.as_deref(), false, a.idcc.as_ref()) {
                                Ok(e) => e.ecrit.statut,
                                Err(e) if matches!(e.classe, Some(Classe::Disque | Classe::DefautDuLogiciel)) => return Err(e),
                                Err(_) => None,
                            },
                            (None, false) => None,
                        };
                        attestees.push(Attestee {
                            piece,
                            fichier: fichier_pose(&nom).to_string(),
                            nir,
                            employeur,
                            raison_sociale: a.employeur.raison_sociale.clone(),
                            nom: nom_de(&a.identite),
                            naissance: a.identite.naissance.and_then(|n| n.jour()),
                            periode,
                            paie: PaieDeLaPiece::Attestee { ligne, source: Source::Aem, bloc: BlocDImport::AemPdf },
                            plafond: SourceDuPlafond::DuContrat { contrat: contrat_imprime, paie: periode },
                            statut,
                            salaire_d_enseignement: None,
                            sur_image: None,
                            cout: None,
                        });
                    }
                    pieces.nature(&nom, sorte);
                    continue;
                }
                let lectures = match lectures {
                    Ok(l) => l,
                    Err(e) => {
                        pieces.dire(&nom, &fichier_illisible(e)?);
                        continue;
                    }
                };
                let mut lues = 0usize;
                // Les pages ou rien ne se reconnait (ni bulletin, ni AEM, ni certificat) : une phrase pour le fichier quand
                // aucune page ne se lit, sinon une par page.
                let mut inconnues: Vec<usize> = Vec::new();
                let mut autres = 0usize;
                for l in lectures {
                    let b = match l.resultat {
                        Ok(b) => b,
                        Err(import::bulletin_lu::Refus::Annexe) => continue,
                        Err(import::bulletin_lu::Refus::SansEntetes(_)) => {
                            inconnues.push(l.page);
                            continue;
                        }
                        Err(import::bulletin_lu::Refus::SansTexte(_)) => {
                            pieces.dire(&nom, PAGE_EN_IMAGE);
                            autres += 1;
                            continue;
                        }
                        Err(_) => {
                            // Ses dates ne se lisent pas : sa page le situe dans le fichier.
                            pieces.dire(&nom, &bulletin_de_la_page(l.page));
                            autres += 1;
                            continue;
                        }
                    };
                    match nir_lu(&b) {
                        Ok(Some((nir, _))) => {
                            bulletins.push((nom.clone(), l.page, copie.clone(), b, nir));
                            lues += 1;
                        }
                        Ok(None) => pieces.dire(&nom, &ne_compte_pas(NatureDUnePiece::Bulletin, Some(b.periode), "il n'imprime pas de numéro de sécurité sociale")),
                        Err(e) if matches!(e.classe, Some(Classe::Disque | Classe::DefautDuLogiciel)) => return Err(e),
                        Err(_) => pieces.dire(&nom, &ne_compte_pas(NatureDUnePiece::Bulletin, Some(b.periode), "son numéro de sécurité sociale ne se lit pas")),
                    }
                }
                match (inconnues.len(), lues + autres + certificats_lus) {
                    (0, _) => {}
                    // RIEN NE SE RECONNAIT PAR LE TEXTE : le PDF se lit sur son image, comme un scan (une AEM imprimee
                    // dont le texte ne porte que les valeurs, ses intitules etant dans l'image du formulaire), avec les mots
                    // de son texte, que le releve deja fait pour ses bulletins donne une seconde fois sans relire le PDF.
                    // Un contrat se lit par son texte, avant son image (`est_un_contrat`).
                    (_, 0) if sans_son_texte.is_some() => {
                        match sans_son_texte {
                            Some(SansSonTexte::Contrat(c)) => contrat_depose(c, &nom, &mut seules, &mut pieces, &mut attestees)?,
                            Some(SansSonTexte::Image(i)) => sur_image.push((f, nom.clone(), i, true)),
                            Some(SansSonTexte::Illisible(e)) => pieces.dire(&nom, &fichier_illisible(e)?),
                            None => {}
                        }
                        continue;
                    }
                    (1, _) => pieces.dire(&nom, PAGE_INCONNUE),
                    (n, _) => pieces.dire(&nom, &format!("{} pages ne sont ni un bulletin de paie, ni une AEM, ni un certificat Congés Spectacles : elles ne comptent pas.", n)),
                }
                // Un bulletin, meme quand aucune de ses pages ne se lit en entier : sa ligne dit qu'il est a refaire.
                if lues + autres > 0 && certificats_lus == 0 {
                    pieces.nature(&nom, NatureDUnePiece::Bulletin);
                }
            }
            (_, LectureDUnFichier::Image(i)) => sur_image.push((f, nom.clone(), i, false)),
            // Un contrat que PuppetPaie a fait : le lecteur des contrats le lit par son texte.
            (_, LectureDUnFichier::Contrat(lu)) => match lu {
                Some(c) => contrat_depose(c, &nom, &mut seules, &mut pieces, &mut attestees)?,
                None => {
                    pieces.nature(&nom, NatureDUnePiece::Contrat);
                    pieces.dire(&nom, &ne_se_lit_pas_en_entier(NatureDUnePiece::Contrat, None));
                }
            },
            (_, LectureDUnFichier::Illisible(e)) => pieces.dire(&nom, &fichier_illisible(e)?),
            (Sorte::Dsn, LectureDUnFichier::Autre) => {
                pieces.dire(&nom, "Une DSN ne compte pas ici : déposez les bulletins de ses paies.");
            }
            // Une archive se dit par ce qu'elle contient : ses fichiers ont chacun leur ligne.
            (Sorte::Archive, LectureDUnFichier::Autre) => pieces.nature(&nom, NatureDUnePiece::Archive),
            // Un zip range dans trop de zips ne s'ouvre pas : sa ligne dit de deposer ses fichiers sortis.
            (Sorte::ArchiveTropProfonde, LectureDUnFichier::Autre) => {
                pieces.a_faire_dire(&nom, ARCHIVE_TROP_PROFONDE);
                pieces.nature(&nom, NatureDUnePiece::Archive);
            }
            // Une copie exacte d'une piece deja deposee : la piece dont elle est la copie.
            (Sorte::Doublon, LectureDUnFichier::Autre) => {
                if let Some(premier) = &f.doublon_de {
                    pieces.dire(&nom, &format!("C'est la même pièce que {} : elle ne compte qu'une fois.", premier.texte()));
                }
                pieces.nature(&nom, NatureDUnePiece::Copie);
            }
            (Sorte::PdfSansTexte, LectureDUnFichier::Autre) => {
                pieces.dire(&nom, IMAGE_NON_LUE);
                pieces.nature(&nom, NatureDUnePiece::Image);
            }
            // Dans une archive (une archive rangee dedans qui ne s'ouvre pas, une entree qui ne s'extrait pas), la ligne de
            // l'archive le dit, meme quand ses autres pieces se lisent.
            (Sorte::Illisible | Sorte::Autre | Sorte::PdfTexte | Sorte::Contrat, LectureDUnFichier::Autre) => {
                let phrase = format!("Ce fichier ne se lit pas : il ne compte pas. {}", ACCEPTEES);
                match f.archive {
                    Some(_) => pieces.a_faire_dire(&nom, &phrase),
                    None => pieces.dire(&nom, &phrase),
                }
            }
        }
    }
    // Les AEM deposees, par le lecteur de l'import (`dsn_aem::lire_aem`), dans leur copie : ce qu'il dit d'une copie se
    // dit du fichier pose.
    if aem_dir.is_dir() {
        // Une case laissee vide (le numero d'objet) ne retire pas le contrat, et les droits ne la lisent pas : seul ce
        // qui ne se lit pas se dit.
        let (contrats, illisibles, _) = import::dsn_aem::lire_aem(&aem_dir)?;
        // Ce qui ne se lit pas dans une AEM se dit en mots simples, avec quoi faire : une fois par raison et par fichier.
        let mut dites = std::collections::BTreeSet::new();
        for n in illisibles {
            let pose = match aem_employeurs.get(&n.fichier) {
                Some((pose, _, _)) => pose.clone(),
                None => n.fichier.clone(),
            };
            let phrase = aem_qui_ne_se_lit_pas(&n)?;
            if dites.insert((pose.clone(), phrase.clone())) {
                pieces.dire(&pose, &phrase);
            }
        }
        for c in contrats {
            let (piece, lue, sirens) = match aem_employeurs.get(c.fichier.texte()) {
                Some((nom, e, n)) => (nom.clone(), e.clone(), *n),
                None => (c.fichier.texte().to_string(), None, 0),
            };
            let pourquoi = match sirens {
                0 | 1 => SANS_EMPLOYEUR.to_string(),
                n => format!("l'AEM porte {} employeurs, sans dire lequel est celui de chaque contrat", n),
            };
            let employeur = seules.cle(lue, &piece, &pourquoi, &mut pieces);
            pieces.employeur(&piece, employeur_lu(None, &employeur));
            attestees.push(Attestee {
                fichier: fichier_pose(&piece).to_string(),
                piece,
                nir: c.nir.clone(),
                employeur,
                raison_sociale: None,
                nom: None,
                naissance: None,
                periode: c.periode,
                paie: PaieDeLaPiece::Attestee { ligne: import::dsn_aem::ligne_du_contrat(&c, None), source: Source::Aem, bloc: BlocDImport::Declarations },
                plafond: SourceDuPlafond::DuContrat { contrat: Some(c.periode), paie: c.periode },
                // L'enregistrement d'une AEM deposee ne dit pas l'annexe que la route lirait.
                statut: None,
                salaire_d_enseignement: None,
                sur_image: None,
                cout: None,
            });
        }
    }
    // Les bulletins, comptes avec leurs freres (le meme salarie, le meme logiciel, une periode qui finit le meme mois),
    // comme a l'import (`importation::bulletins::compter`).
    let catalogues = mur::catalogues(inst);
    for (i, (nom, page, copie, b, nir)) in bulletins.iter().enumerate() {
        let freres: Vec<&import::bulletin_lu::BulletinLu> = bulletins
            .iter()
            .enumerate()
            .filter(|(k, x)| *k != i && x.4 == *nir && x.3.periode.fin().mois_civil() == b.periode.fin().mois_civil() && x.3.logiciel == b.logiciel)
            .filter(|(_, x)| (&x.3.numero, x.3.periode) != (&b.numero, b.periode))
            .map(|(_, x)| &x.3)
            .collect();
        let compte = import::bulletin_lu::compteurs(b, &freres, catalogues.as_deref().map_err(Clone::clone)).and_then(|c| contrat_du_bulletin(b, *page, &c, &None, copie));
        let ligne = match compte {
            Ok((_, ligne)) => ligne,
            Err(e) if matches!(e.classe, Some(Classe::Disque | Classe::DefautDuLogiciel)) => return Err(e),
            Err(_) => {
                pieces.dire(nom, &ne_se_lit_pas_en_entier(NatureDUnePiece::Bulletin, Some(b.periode)));
                pieces.dates(nom, Some(b.periode));
                continue;
            }
        };
        let raison = b.entreprise.employeur.raison_sociale.clone();
        let lue = cle_d_employeur(b.entreprise.employeur.siret.as_ref().map(droit::fiche::Siret::siren), raison.as_ref());
        let piece = format!("{}, page {}", nom, page);
        let employeur = seules.cle(lue, nom, SANS_EMPLOYEUR, &mut pieces);
        pieces.employeur(nom, employeur_lu(raison.as_ref(), &employeur));
        // Artiste ou technicien : le statut imprime, sinon l'emploi quand il nomme un metier du catalogue, comme a
        // l'import (`statut_et_metier`) ; un emploi qui ne se resout pas : la paie ne compte pas, et la ligne de sa piece
        // dit quoi faire (`a_faire`).
        let statut = match crate::importation::bulletins::statut_et_metier(b.salarie.statut.as_deref(), b.salarie.emploi.as_deref(), false, None) {
            Ok(e) => e.ecrit.statut,
            Err(e) if matches!(e.classe, Some(Classe::Disque | Classe::DefautDuLogiciel)) => return Err(e),
            Err(_) => None,
        };
        attestees.push(Attestee {
            statut,
            salaire_d_enseignement: salaire_d_enseignement(inst, b)?,
            sur_image: None,
            cout: cout_lu(b),
            piece,
            fichier: fichier_pose(nom).to_string(),
            nir: nir.clone(),
            employeur,
            raison_sociale: raison,
            nom: b.salarie.nom_complet.clone().or_else(|| nom_de(&b.salarie.identite)),
            naissance: b.salarie.identite.naissance.and_then(|n| n.jour()),
            periode: b.periode,
            paie: PaieDeLaPiece::Attestee { ligne, source: Source::Bulletin, bloc: BlocDImport::Bulletins },
            plafond: match plafond_imprime(b) {
                Some(m) => SourceDuPlafond::Imprime(m),
                None => SourceDuPlafond::DuContrat { contrat: None, paie: b.periode },
            },
        });
        minimum_du_bulletin(inst, &bulletins, i, &mut pieces, &mut non_comparees)?;
        // Une lecture pour l'editeur seul : ce qui l'empeche se dit au fil, et la page compte ce bulletin.
        match bulletin_ligne_par_ligne(b) {
            Ok(lu) => lignes_lues.push(lu),
            Err(e) => compagnie::diagnostic::noter_moteur(&format!("Un bulletin déposé ne se lit pas ligne par ligne : {}", e.phrase)),
        }
    }
    // Les pieces en image, une fois lues celles qui se lisent par leur texte : le plus tard des debuts des paies que
    // celles-ci attestent entieres borne ce qu'une image peut encore compter (`premier_jour_qui_compte`).
    // - Entiere : sa nature, ses heures, ses cachets et son brut se lisent, la personne ne la corrige pas, et elle compte
    //   (`declaree`), finie au jour du calcul ; une paie a qui il manque une valeur, ou dont la personne dit une autre fin,
//   ne borne rien.
    // - Son debut : deux pieces du meme contrat se rapprochent et une seule compte (`retenues`) ; elles se chevauchent,
    //   et celle qui compte finit au plus tot au debut de l'autre.
    // - Des pieces de plusieurs personnes : rien ne s'ecarte, la periode de l'une ne borne pas les images de l'autre.
    let entieres: Vec<&Attestee> = attestees
        .iter()
        .filter(|a| {
            let (heures, cachets, _, brut) = a.paie.compte();
            a.statut.is_some() && heures.is_some() && cachets.is_some() && brut.is_some() && !corrections.into_iter().flatten().any(|c| c.paie == a.piece) && a.periode.fin() <= aujourdhui
        })
        .collect();
    let une_personne = attestees.windows(2).all(|w| w[0].nir == w[1].nir);
    let premier = match une_personne {
        true => premier_jour_qui_compte(charge, entieres.iter().map(|a| a.periode.debut()).max())?,
        false => None,
    };
    for (f, nom, lue, de_texte) in sur_image {
        // Une piece que la personne demande de compter quand meme se lit sur son image, quelle que soit sa date.
        let quand_meme = charge.compter_quand_meme.iter().flatten().any(|n| *n == nom);
        if f.sorte != Sorte::Autre && !quand_meme && pieces.fait_le(&nom, fait_le(&f.disque, aujourdhui)?, premier) {
            continue;
        }
        piece_en_image(inst, f, &nom, lue, de_texte, corrections, &mut seules, &mut pieces, &mut attestees)?;
    }
    Ok(DossierDesPieces { attestees, pieces, non_comparees, lignes_lues })
}

/// LA PAIE DU BULLETIN DEPOSE `bulletins[i]` CONFRONTEE AU MINIMUM DE SA CONVENTION (Léandre, 28/11/2026 : « voir les
/// minimums sur la page pour savoir si notre employeur nous a payé moins que le syndical », ticket #736), par le chemin
/// de l'aide et de l'avertissement d'une compagnie (`engagement::minima::minimum_d_une_piece`) : la convention que le
/// bulletin imprime (`idcc_du_bulletin`, comme a l'import), le metier que son emploi nomme (`droit::emplois::par_intitule`,
/// comme `statut_et_metier`), ses lignes de salaire (celles dont le travail se declare en heures ou en cachets,
/// `droit::catalogue::Rubrique::declaree_en`) au prix d'une unite qu'elles impriment, et les representations que les
/// bulletins deposes du meme salarie chez le meme employeur comptent dans le mois de sa fin (aucune : une ligne de
/// representation ne dit pas ses cachets). Une ligne sous le minimum se dit sur la ligne de la piece ; ce qui empeche de
/// comparer ne se dit pas, et part chez l'editeur (`non_comparees`) quand `ManqueAuMinimum::va_a_l_editeur` le veut. Le bulletin lu sur une image n'est pas ici : ses
/// lignes ne se lisent pas.
fn minimum_du_bulletin(
    inst: &Path,
    bulletins: &[(String, usize, NomDeFichier, import::bulletin_lu::BulletinLu, Nir)],
    i: usize,
    pieces: &mut DitDesPieces,
    non_comparees: &mut Vec<MinimumNonCompare>,
) -> R<()> {
    use engagement::minima::ManqueAuMinimum as Manque;
    let (nom, page, _, b, nir) = &bulletins[i];
    let jour = b.periode.fin();
    let emploi = b.salarie.emploi.as_deref().map(str::trim).filter(|e| !e.is_empty()).map(str::to_string);
    let idcc = crate::importation::bulletins::idcc_du_bulletin(b)?;
    let mut manque = |rubrique: Option<droit::catalogue::RegleDeRubrique>, m: Manque| {
        if !m.va_a_l_editeur() {
            return;
        }
        let n =MinimumNonCompare { idcc: idcc.clone(), emploi: emploi.clone(), rubrique, manque: m };
        if !non_comparees.contains(&n) {
            non_comparees.push(n);
        }
    };
    // Les lignes de salaire, chacune au prix d'une unite qu'elle imprime (et son unite).
    let mut lignes: Vec<engagement::minima::LigneImprimee> = Vec::new();
    let mut mensuels: Vec<socle::grandeurs::MontantUnitaire> = Vec::new();
    let catalogues = mur::catalogues(inst);
    for l in b.lignes.iter().filter(|l| l.soumis) {
        let Some(code) = &l.rubrique else { continue };
        let r = catalogues.clone()?.rubrique(code, &jour)?;
        // Ce qui s'ajoute au prix d'heures qu'une autre ligne paie (leur majoration, leurs primes) n'est pas un salaire a
        // comparer.
        if r.declaree_en().is_none() || r.heures_deja_comptees {
            continue;
        }
        // Le prix d'une unite que la ligne imprime ; une quantite ou un taux absent, ou des cachets a virgule (qui ne sont
        // pas un nombre de cachets, la seule erreur de `imprime`), et la ligne ne se compare pas : l'editeur le recoit.
        let paye = match l.paiement(r.unite) {
            Ok(p) => p.and_then(|p| p.taux().par_unite()).ok_or(Manque::TauxNonImprime),
            Err(_) => Err(Manque::CachetsAVirgule),
        };
        match paye {
            Ok(mensuel) if r.unite == droit::catalogue::Unite::Mois => {
                if !mensuels.contains(&mensuel) {
                    mensuels.push(mensuel);
                }
            }
            Ok(paye) => lignes.push(engagement::minima::LigneImprimee { regle: r.regle(), paye, unite: r.unite }),
            Err(m) => manque(Some(r.regle()), m),
        }
    }
    // UN SALAIRE MENSUEL se compare a l'heure, comme sur une carte (`engagement::minima`, « le mensuel ramené à l'heure ») :
    // un temps partiel paie moins que le mensuel d'un temps plein, pas moins que l'heure. Ses heures sont la duree du
    // travail que le bulletin imprime ; un mois coupe par un avenant paie deux mensuels, et n'imprime que la duree du
    // dernier : aucun des deux ne se compare.
    if let [mensuel] = mensuels[..] {
        match b.duree_du_travail.and_then(|h| droit::minima::horaire_du_mensuel(mensuel, h)) {
            Some(paye) => lignes.push(engagement::minima::LigneImprimee { regle: engagement::conges::MOIS_PAYE, paye, unite: droit::catalogue::Unite::Heure }),
            None => manque(Some(engagement::conges::MOIS_PAYE), Manque::HeuresNonImprimees),
        }
    }
    if lignes.is_empty() {
        return Ok(());
    }
    let Some(idcc) = idcc.clone() else {
        manque(None, Manque::ConventionNonLue);
        return Ok(());
    };
    let Some((metier, _)) = (match &emploi {
        Some(e) => droit::emplois::par_intitule(e)?,
        None => None,
    }) else {
        manque(None, Manque::EmploiNonReconnu);
        return Ok(());
    };
    // Les representations du mois chez cet employeur : celles des bulletins deposes du meme salarie, du meme employeur
    // (son Siren, sinon sa raison sociale) et du meme mois ; un employeur qui ne se lit pas, ce bulletin seul.
    let employeur = |x: &import::bulletin_lu::BulletinLu| cle_d_employeur(x.entreprise.employeur.siret.as_ref().map(droit::fiche::Siret::siren), x.entreprise.employeur.raison_sociale.as_ref());
    let le_sien = employeur(b);
    let mut representations = Some(Cachets::ZERO);
    for (k, (_, _, _, x, n)) in bulletins.iter().enumerate() {
        let du_mois = n == nir && x.periode.fin().mois_civil() == jour.mois_civil() && le_sien.is_some() && employeur(x) == le_sien;
        if k != i && !du_mois {
            continue;
        }
        for l in x.lignes.iter().filter(|l| l.soumis) {
            let Some(code) = &l.rubrique else { continue };
            if !engagement::minima::est_une_representation(&catalogues.clone()?.rubrique(code, &x.periode.fin())?.regle())? {
                continue;
            }
            representations = match (representations, l.quantite.clone().map(|q| q.cachets())) {
                (Some(total), Some(Ok(c))) => Some(total + c),
                _ => None,
            };
        }
    }
    let (population, heures_du_contrat) = match b.duree_du_travail.filter(|_| !mensuels.is_empty()) {
        Some(par_mois) => (droit::natures::Paie::Mensuelle, droit::minima::HeuresDuContrat::ParSemaine(droit::natures::heures_par_semaine(par_mois)?)),
        None => (droit::natures::Paie::Activite, droit::minima::HeuresDuContrat::NonDites),
    };
    let compte = representations.map(|representations| droit::minima::CompteDuMois { representations, heures_du_contrat, population });
    let dit = engagement::minima::minimum_d_une_piece(&*catalogues.clone()?, &idcc, &metier, jour, compte, &lignes)?;
    for (rubrique, m) in dit.manques {
        manque(rubrique, m);
    }
    // Un fichier de plusieurs bulletins dit la page de la paie.
    let plusieurs = bulletins.iter().filter(|x| x.0 == *nom).count() > 1;
    for s in dit.comparees.into_iter().filter(engagement::minima::MinimumDUneLigne::sous) {
        let unite = match lignes.iter().find(|l| l.regle == s.regle).map(|l| l.unite) {
            Some(droit::catalogue::Unite::Cachet) => "le cachet",
            Some(droit::catalogue::Unite::Heure) => "l'heure",
            Some(droit::catalogue::Unite::Jour) => "la journée",
            Some(droit::catalogue::Unite::Service) => "le service",
            Some(droit::catalogue::Unite::Semaine) => "la semaine",
            Some(droit::catalogue::Unite::Mois) => "le mois",
            Some(droit::catalogue::Unite::Forfait) => "l'unité",
            // Une ligne sous le minimum est une des lignes lues, au prix d'une unite : ni introuvable, ni en pourcentage.
            Some(droit::catalogue::Unite::Pourcentage) | None => {
                return Err(socle::echec::erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une ligne sous le minimum n'a pas d'unité.").to_string()));
            }
        };
        let ou = if plusieurs { format!("Page {} : s", page) } else { "S".to_string() };
        let phrase = format!(
            "{}ous le minimum de la convention : payé {} {}, le minimum est de {} ({}, convention {})",
            ou,
            euros(s.paye),
            unite,
            euros(s.minimum),
            minuscule(&s.metier),
            idcc
        );
        pieces.sous_le_minimum(nom, MinimumDit { phrase, lire: droit::source::TexteALire::l_article(&idcc, &s.sources) });
    }
    Ok(())
}

/// UN BULLETIN DEPOSE, LU LIGNE PAR LIGNE (`engagement::ecarts::d_un_bulletin`), par le chemin d'une paie importee : la
/// page n'en dit rien, ce qu'on n'y connait pas part chez l'editeur.
fn bulletin_ligne_par_ligne(b: &import::bulletin_lu::BulletinLu) -> R<(Option<droit::fiche::Idcc>, engagement::ecarts::Comparaison)> {
    let statut = crate::importation::bulletins::statut_et_metier(b.salarie.statut.as_deref(), b.salarie.emploi.as_deref(), false, None)?.ecrit.statut;
    let inconnues: Vec<String> = b.lignes.iter().filter(|l| l.soumis && l.rubrique.is_none()).map(|l| l.libelle.clone()).collect();
    let situation = engagement::lignes_imprimees::Situation { logiciel: b.logiciel.as_ref(), mois: b.periode.fin().mois_civil(), statut, au_mois: None, remunerations: socle::compte::Compte::de(b.lignes.iter().filter(|l| l.soumis)) };
    Ok((crate::importation::bulletins::idcc_du_bulletin(b)?, engagement::ecarts::d_un_bulletin(&crate::importation::bulletins::cotisations_imprimees(b), &inconnues, situation)?))
}

/// Ce que les bulletins deposes ont de lignes inconnues, note pour l'editeur
/// (`import::ecarts::noter_les_bulletins_deposes`) ; un journal qui ne se lit pas se dit au fil et ne retient pas la route.
fn noter_les_lignes_des_bulletins(inst: &Path, attestees: &[Attestee], lues: Vec<(Option<droit::fiche::Idcc>, engagement::ecarts::Comparaison)>) {
    let mots = attestees.iter().filter_map(|a| a.nom.as_deref()).flat_map(str::split_whitespace).filter(|m| m.chars().count() > 2);
    let noms = import::caviardage::Connus { noms: mots.map(str::to_string).collect(), nirs: attestees.iter().map(|a| a.nir.to_string()).collect(), ..Default::default() };
    if let Err(e) = import::ecarts::noter_les_bulletins_deposes(compagnie::problemes::boite_du_poste(inst).dossier(), &noms, lues) {
        compagnie::diagnostic::noter_moteur(&format!("Les lignes inconnues d'un bulletin déposé ne se notent pas au journal des incidents : {}", e.phrase));
    }
}

/// D'OU VIENNENT LES LIGNES QUI NE SE COMPARENT PAS AU MINIMUM (`noter_les_minimums_non_compares`) : la page des droits
/// (les paies des bulletins deposes) ou la relecture des contrats (les lignes de travail d'un contrat depose) ; ce que
/// l'incident nomme (`ou`), et ce que son resume dit de la ligne (`quoi`).
pub(crate) struct PiecesComparees {
    pub(crate) ou: &'static str,
    pub(crate) quoi: &'static str,
}

/// Les paies des bulletins deposes sur la page des droits.
const BULLETINS_DEPOSES: PiecesComparees = PiecesComparees { ou: "droits/minimum", quoi: "Droits : une paie d'un bulletin déposé" };

/// LES LIGNES DES PIECES DEPOSEES QUI NE SE COMPARENT PAS AU MINIMUM DE LEUR CONVENTION (`minimum_du_bulletin`, la
/// relecture d'un contrat) : un
/// incident chacune, pour l'editeur, par le journal des incidents du poste (la boite du poste : la route est sans
/// compagnie), puis l'envoi ordinaire (`incidents::envoyer`, qui ne part que si l'envoi a l'editeur est actif ; dans
/// l'onglet du navigateur, l'envoi de la demo). La page des droits n'en dit rien (Léandre, 28/11/2026 : « Elle dit rien ! Simple.
/// Par contre si on lit pas ça fait un incident pour nous »). Le genre nomme la cause (ce qui a manque, la convention) ;
/// le resume dit l'emploi imprime et la rubrique. Une cause deja au journal, au meme resume, ne se note plus : la route
/// se recalcule a chaque saisie. Un journal qui ne se lit pas, ou un incident qui ne s'ecrit pas, se dit au fil et ne
/// retient pas la route.
pub(crate) fn noter_les_minimums_non_compares(inst: &Path, pieces: &PiecesComparees, non_comparees: &[MinimumNonCompare]) {
    use compagnie::incidents;
    let ou = pieces.ou;
    if non_comparees.is_empty() {
        return;
    }
    let boite = compagnie::problemes::boite_du_poste(inst);
    let racine = boite.dossier();
    let deja: Vec<(incidents::CleDIncident, String)> = match incidents::lire(racine) {
        Ok(lignes) => lignes.into_iter().map(|l| (l.empreinte, l.resume)).collect(),
        Err(e) => {
            compagnie::diagnostic::noter_moteur(&format!("Le journal des incidents ne se lit pas : une paie non comparée au minimum ne s'y note pas : {}", e.phrase));
            return;
        }
    };
    let mut notes = 0;
    for n in non_comparees {
        let convention = match &n.idcc {
            Some(i) => format!("convention {}", i),
            None => "convention non lue".to_string(),
        };
        let genre = format!("minimum non comparé : {} ({})", n.manque.dit(), convention);
        let dit: Vec<String> = std::iter::once(convention.clone())
            .chain(n.emploi.as_ref().map(|e| format!("emploi « {} »", e)))
            .chain(n.rubrique.as_ref().map(|r| format!("rubrique {}", r)))
            .collect();
        let resume = format!(
            "{} ne se compare pas au minimum de sa convention : {} ({}).",
            pieces.quoi,
            n.manque.dit(),
            dit.join(" ; "),
        );
        let empreinte = incidents::empreinte(incidents::LOGICIEL, ou, &genre);
        if deja.iter().any(|(e, r)| *e == empreinte && *r == resume) {
            continue;
        }
        let note = incidents::Note { nature: incidents::LOGICIEL, resume: &resume, ou, quoi: &genre, detail: n, trace: None, sans_contexte: true };
        match incidents::noter(racine, &note) {
            Ok(Some(_)) => notes += 1,
            Ok(None) => {}
            Err(e) => compagnie::diagnostic::noter_moteur(&format!("Une paie non comparée au minimum ne se note pas au journal des incidents : {}", e.phrase)),
        }
    }
    if notes > 0 && incidents::envoi_actif(racine) {
        incidents::envoyer(racine);
    }
}

// ------------------------------------------------------------------ les paies comptees

/// UNE PAIE COMPTEE : un contrat qu'une piece atteste, chez son employeur, une fois ; ou une ligne prevue. Ce qu'elle
/// compte (un compteur que la piece ne dit pas reste vide), et d'ou vient son plafond.
struct PaieComptee {
    /// Son nom, tel que la route le rend et que la charge le reprend (`debuts`) : sa piece (le fichier pose, sa page), ou
    /// le contrat prevu.
    id: String,
    /// Son employeur ; aucun : une ligne prevue, qui n'en a pas.
    employeur: Option<String>,
    /// Son employeur pour la limite mensuelle des heures (`droit::cumul::EmployeurDeLaLigne`) : la cle de son registre ;
    /// une piece qui ne dit pas un employeur seul, ou une ligne prevue, ne le dit pas.
    employeur_de_la_ligne: droit::cumul::EmployeurDeLaLigne,
    /// Son debut : celui de la periode que la piece atteste ; aucun pour une ligne prevue, qui ne dit que sa fin.
    debut: Option<Jour>,
    fin: Jour,
    cachets: Option<Cachets>,
    /// Ses heures, l'enseignement compris (`droit::cumul::Declare::heures`).
    heures: Option<Heures>,
    enseignement: Option<Heures>,
    /// Ses heures de formation, en plus des heures : une ligne prevue seule les dit.
    formation: Option<Heures>,
    jours: Option<Jours>,
    brut: Option<Montant>,
    /// Le salaire de son enseignement, quand sa piece le dit a part (`Attestee::salaire_d_enseignement`).
    salaire_d_enseignement: Option<Montant>,
    plafond: SourceDuPlafond,
    /// Une ligne prevue : son rang dans les lignes prevues de la charge (la rangee qui se saisit dans le tableau des
    /// paies) ; aucun : une paie qu'une piece atteste.
    prevue: Option<usize>,
    /// Son annexe, quand sa piece, sa nature ou ses cachets la disent (`annexe_de_la_paie`), et d'ou elle se lit ;
    /// aucune : elle prend celle de base (`AnnexesDesPaies::base`), s'il en est une.
    annexe: Option<(AnnexeChomage, String)>,
    /// Une paie des pieces qui se corrige (lue sur une image, a qui manque une valeur, ou que la personne a dite) : ce
    /// qui s'en lit, et sa correction ; aucune : une paie d'une piece a texte entiere, ou une ligne prevue.
    a_corriger: Option<PaieACorriger>,
    /// Sa piece imprime toutes ses lignes (un bulletin, une AEM, un contrat lus par leur texte ; une ligne prevue, saisie
    /// entiere) : des cachets sans heures y disent des heures nulles ; une page lue sur une image ne le dit pas
    /// (`heures_comptees`).
    imprime_tout: bool,
    /// Le fichier pose d'ou vient sa piece ; aucun : une ligne prevue.
    fichier: Option<String>,
    /// Ce que son bulletin dit qu'elle coute et verse (`Attestee::cout`) ; aucun : sa piece ne le dit pas, ou une ligne
    /// prevue.
    cout: Option<CoutDUnePaie>,
}

impl PaieComptee {
    /// Ce qu'elle coute et verse, quand son bulletin le dit et que son brut est celui du bulletin (une paie que la
    /// personne a corrigee, ou un contrat que le registre compte autrement, ne le dit plus).
    fn cout_dit(&self) -> Option<CoutDUnePaie> {
        self.cout.filter(|c| self.brut == Some(c.brut))
    }

    /// Ses dates, en mots.
    fn dates(&self) -> String {
        dates_en_mots(self.debut, self.fin)
    }

    /// SES HEURES, telles qu'elles se comptent : celles que sa piece dit ; aucune, quand une piece qui imprime toutes ses
    /// lignes paie des cachets sans imprimer d'heures (un cachet vaut 12 heures, annexe X, art. 3 §1 : ce n'est pas un
    /// manque, rien n'est a demander) ; vide quand elles ne se lisent pas sur une image
    /// (la valeur existe, elle se demande).
    fn heures_comptees(&self) -> Option<Heures> {
        match self.heures {
            Some(h) => Some(h),
            None if self.imprime_tout && self.cachets.is_some_and(|c| !c.est_nul()) => Some(Heures::ZERO),
            None => None,
        }
    }

    /// Ses cachets : ceux que sa piece ou la personne dit ; une paie de technicien (annexe 8) n'en a aucun quand rien ne
    /// s'en lit : seul un artiste recoit des cachets (annexe 10, art. 3), la case n'a pas de sens pour elle.
    fn cachets_comptes(&self) -> Option<Cachets> {
        match (self.cachets, &self.annexe) {
            (Some(c), _) => Some(c),
            (None, Some((AnnexeChomage::Viii, _))) => Some(Cachets::ZERO),
            (None, _) => None,
        }
    }

    /// Ce qui lui manque pour compter, en mots (« ses heures », « son brut ») : rien pour une ligne prevue, que la personne
    /// saisit entiere, comme une ligne d'engagement (ce qu'elle y laisse vide n'y est pas : `declaree`). Une paie des
    /// pieces, meme corrigee ou completee, garde a demander ce que ni sa piece ni la personne ne dit : sa piece atteste
    /// une valeur qui ne se lit pas, et vide n'est pas zero.
    fn manque(&self) -> Vec<&'static str> {
        if self.prevue.is_some() {
            return Vec::new();
        }
        [(self.heures_comptees().is_none(), "ses heures"), (self.cachets_comptes().is_none(), "ses cachets"), (self.brut.is_none(), "son brut")]
            .into_iter()
            .filter_map(|(manque, quoi)| manque.then_some(quoi))
            .collect()
    }

    /// Ce qui lui manque, en une phrase : « n'a ni ses heures ni son brut », « n'a pas ses heures » ; aucune : rien ne
    /// lui manque.
    fn manque_dit(&self) -> Option<String> {
        match self.manque().as_slice() {
            [] => None,
            [x] => Some(format!("n'a pas {}", x)),
            [a, b] => Some(format!("n'a ni {} ni {}", a, b)),
            xs => Some(format!("n'a ni {}", xs.join(", ni "))),
        }
    }

    /// Ce qui lui manque, a remplir : « ses heures et ses cachets » ; aucun : rien ne lui manque.
    fn manque_a_remplir(&self) -> Option<String> {
        let manque = self.manque();
        (!manque.is_empty()).then(|| et_dits(&manque))
    }

    /// Elle, en mots : la paie, ses dates et son employeur ; une ligne prevue, ses dates.
    fn en_mots(&self) -> String {
        paie_en_mots(self.debut, self.fin, self.employeur.as_deref())
    }

    /// Ses heures d'enseignement.
    fn heures_d_enseignement(&self) -> Heures {
        self.enseignement.into_iter().sum()
    }

    /// Toutes ses heures sont-elles de l'enseignement ? Son salaire sort alors du salaire de reference.
    fn d_enseignement(&self) -> bool {
        let ens = self.heures_d_enseignement();
        !ens.est_nul() && self.cachets.is_none_or(|c| c.est_nul()) && self.heures == Some(ens)
    }

    /// Mele-t-elle l'enseignement et d'autres heures ou des cachets, sans dire le salaire de chacun ?
    fn melee(&self) -> bool {
        !self.heures_d_enseignement().est_nul() && !self.d_enseignement() && self.salaire_d_enseignement.is_none()
    }

    /// Le brut qui entre au salaire de reference : son brut, moins le salaire de son enseignement quand sa piece le dit
    /// a part (il sort du salaire de reference, comme une paie toute d'enseignement : `estimer`).
    fn brut_de_reference(&self) -> Option<Montant> {
        match (self.brut, self.salaire_d_enseignement) {
            (Some(b), Some(e)) if !self.heures_d_enseignement().est_nul() => Some(b - e),
            (b, _) => b,
        }
    }

    /// Son annexe : celle qu'elle dit, sinon, pour une paie des pieces, celle de base (`AnnexesDesPaies::base`) ; aucune :
    /// ni l'une ni l'autre. Une ligne de la personne n'en prend pas d'autre que la sienne (Léandre, 01/12/2026 : « si la
    /// personne fait qu'écrire, il faut demander artiste ou technicien ») : sa nature est la meme avant et apres un depot.
    fn annexe_ou(&self, base: Option<AnnexeChomage>) -> Option<AnnexeChomage> {
        let dite = self.annexe.as_ref().map(|(a, _)| *a);
        match self.prevue {
            Some(_) => dite,
            None => dite.or(base),
        }
    }

    /// SON ANNEXE SE DEMANDE-T-ELLE ? Elle a des heures de travail (hors de l'enseignement) et ne dit pas son annexe, et
    /// les paies de la personne n'en disent pas une seule (`annexe_de_base` : elles disent les deux, ou aucune ; Léandre,
    /// 01/12/2026 : « uniquement si dans les payes que la personne a importées, il y a les deux. Et si la personne fait
    /// qu'écrire, il faut demander artiste ou technicien »). Elle ne compte pas tant que ce n'est pas dit (`declaree`) :
    /// rien ne se devine.
    fn annexe_a_demander(&self, base: Option<AnnexeChomage>) -> bool {
        let travail = self.heures.is_some_and(|h| !(h - self.heures_d_enseignement()).est_nul());
        self.annexe_ou(base).is_none() && travail
    }

    /// Sa nature, en mots, dans le tableau des paies : son annexe (celle de base se dit telle), l'enseignement qu'elle
    /// compte ; la formation d'une ligne prevue ; « non dite » quand rien ne la dit.
    fn nature_dite(&self, base: Option<AnnexeChomage>) -> String {
        if self.d_enseignement() {
            return NatureDUneLigne::Enseignement.dite().to_string();
        }
        if self.formation.is_some() && self.heures.is_none() && self.cachets.is_none() {
            return NatureDUneLigne::Formation.dite().to_string();
        }
        let annexe = match (&self.annexe, base) {
            (Some((a, _)), _) => NatureDUneLigne::de_l_annexe(*a).dite().to_string(),
            (None, Some(b)) => format!("{}, comme vos autres paies", NatureDUneLigne::de_l_annexe(b).dite()),
            (None, None) => "Non dite".to_string(),
        };
        match self.heures_d_enseignement().est_nul() {
            true => annexe,
            false => format!("{}, dont {} h d'enseignement", annexe, dit(self.heures_d_enseignement())),
        }
    }
}

/// L'ANNEXE D'UNE PAIE, quand elle se lit : le statut que dit une piece du contrat (`statut`, avec la piece), sinon ses
/// cachets : l'annexe X dit l'activite des artistes « déclarée sous la forme de cachets »
/// (`plafond-intermittents/unedic-annexe10-convention-20241115.txt`, art. 3 §1 ; un realisateur au
/// sens de L7121-2 y est un artiste, circulaire Unedic 2018-04). Aucune : rien ne la dit.
fn annexe_de_la_paie(statut: Option<(droit::fiche::Statut, &str)>, cachets: Option<Cachets>) -> Option<(AnnexeChomage, String)> {
    use droit::fiche::Statut;
    match statut {
        Some((Statut::Artiste, piece)) => Some((AnnexeChomage::X, format!("{} dit artiste", piece))),
        Some((Statut::Technicien, piece)) => Some((AnnexeChomage::Viii, format!("{} dit technicien", piece))),
        None if cachets.is_some_and(|c| !c.est_nul()) => Some((AnnexeChomage::X, "elle compte des cachets, que seul un artiste reçoit".to_string())),
        None => None,
    }
}

/// UNE PIECE ENTIERE, au guichet (`retenues`) : elle dit tout ce qu'une paie compte, ses heures, ses cachets et son brut,
/// comme `PaieComptee::manque` les demande (des cachets payes sur une piece a texte qui n'imprime pas d'heures ; aucun
/// cachet pour un technicien). Un certificat Congés Spectacles ne l'est jamais : il ne dit pas les heures
/// (`PaieComptee::heures_comptees`).
fn entiere(a: &Attestee) -> bool {
    let (h, c, _, brut) = a.paie.compte();
    let imprime_tout = a.sur_image.is_none();
    let heures = h.is_some() || (imprime_tout && c.is_some_and(|x| !x.est_nul()));
    let cachets = c.is_some() || a.statut == Some(droit::fiche::Statut::Technicien);
    heures && cachets && brut.is_some()
}

/// LE RANG D'UNE PIECE AU GUICHET, de celle qui dit le plus a celle qui dit le moins (Léandre, 05/12/2026 : « il faut
/// faire de celui qui donne le plus d'informations vers celui qui donne le moins d'informations ») ; un contrat depose
/// vient apres toutes (Léandre, 06/12/2026 : l'AEM avant le contrat), hors du registre (`retenues`).
fn rang_au_guichet(paie: &PaieDeLaPiece) -> u8 {
    match paie {
        PaieDeLaPiece::Attestee { source: Source::Bulletin, .. } => 0,
        PaieDeLaPiece::Attestee { source: Source::Aem, .. } => 1,
        PaieDeLaPiece::Attestee { source: Source::Certificat, .. } => 2,
        PaieDeLaPiece::Attestee { source: Source::Dsn, .. } => 3,
        PaieDeLaPiece::Contrat { .. } => 4,
    }
}

/// CE QUE LE GUICHET A FAIT DES PIECES DE LA PERSONNE (`retenues`), pour la ligne de chacune (`pieces_dites`).
///
/// Les pièces d'une personne prises au guichet de l'écran des droits : la plus propre d'abord, puis celle qui dit le
/// plus ; une pièce dont l'engagement est déjà là est écartée et dit ce qui l'atteste ; le reste d'un certificat qui
/// déborde compte encore ; un contrat déposé passe après les autres pièces.
#[derive(Default)]
struct Guichet {
    /// Les fichiers poses dont chaque paie est ecartee, chacun avec ce qui atteste deja son engagement (un bulletin, une
    /// AEM, un certificat, un contrat) : la piece est lue, et ne compte pas.
    ecartees: BTreeMap<String, DejaAtteste>,
    /// Les paies retenues, pour les pieces dont rien ne se lit que des dates : leur fichier pose, leurs dates, leur
    /// employeur, ce qui les atteste.
    retenues: Vec<(String, Periode, CleDEmployeur, DejaAtteste)>,
}

/// LES CONTRATS DE LA PERSONNE `nir`, AU GUICHET (Léandre, 05/12/2026 : « la première chose que je dois faire, c'est
/// faire des paquets ») : un registre par employeur, les pieces dans l'ordre du tri ci-dessous. Une piece dont
/// l'engagement est deja la (`Registre::pareils`) est lue et ecartee : elle ne remplace rien, ne s'ajoute pas
/// (`Guichet::ecartees`) ; quand elle dit un autre compte, l'ecart se dit dans `notes`. Une paie qui finit apres le jour du
/// calcul `au` n'y vient pas.
fn retenues(attestees: &[Attestee], nir: &Nir, au: Jour, quand_meme: Option<&[String]>, notes: &mut Vec<String>) -> R<(Vec<PaieComptee>, Guichet)> {
    let mut registres: BTreeMap<CleDEmployeur, (Registre, Option<String>)> = BTreeMap::new();
    let mut guichet = Guichet::default();
    let siennes = || attestees.iter().filter(|a| a.nir == *nir && a.periode.fin() <= au);
    let mut paquets: Vec<&Attestee> = siennes().collect();
    // Celles que la personne demande de compter (son bouton « Compter quand même »), la derniere demandee la premiere ;
    // puis les pieces entieres (un certificat, qui ne dit jamais les heures, ne passe pas devant le bulletin qui les dit) ;
    // a egalite, la piece propre avant la piece lue sur une image (Léandre, 05/12/2026 : « Tu prends évidemment le
    // document où il n'y a pas de tache de café ») ; enfin chacune a son rang.
    let demandee = |a: &Attestee| quand_meme.and_then(|q| q.iter().rposition(|n| *n == a.fichier));
    paquets.sort_by_key(|a| (demandee(a).is_none(), demandee(a).map(std::cmp::Reverse), !entiere(a), a.sur_image.is_some(), rang_au_guichet(&a.paie)));
    let mut ecartees: BTreeMap<&str, DejaAtteste> = BTreeMap::new();
    // Les contrats deposes, dans le meme ordre : ils passent apres les pieces du registre (plus bas).
    let mut contrats: Vec<&Attestee> = Vec::new();
    for a in paquets {
        let (ligne, source, bloc) = match &a.paie {
            PaieDeLaPiece::Attestee { ligne, source, bloc } => (ligne, *source, *bloc),
            PaieDeLaPiece::Contrat { .. } => {
                contrats.push(a);
                continue;
            }
        };
        let (registre, raison) = registres.entry(a.employeur.clone()).or_insert_with(|| (Registre::vide(), None));
        if raison.is_none() {
            raison.clone_from(&a.raison_sociale);
        }
        let c = &ligne.contrat;
        // Tout contrat deja la qui chevauche ses dates, certificat compris ; un autre bulletin aux memes dates est une autre
        // paie (`Atteste::d_un_autre_bulletin`).
        let deja = registre.pareils(&a.nir, &a.periode, c.numero_objet.as_ref(), c.nature, Source::Certificat).into_iter().find(|p| !p.d_un_autre_bulletin(c));
        let Some(p) = deja else {
            registre.ajouter(&a.nir, ligne.clone(), a.periode, source, bloc)?;
            continue;
        };
        // La paie se nomme par ses dates et son employeur, jamais par sa piece (un fichier, une page).
        let la_paie = majuscule(&paie_en_mots(Some(a.periode.debut()), a.periode.fin(), employeur_lu(a.raison_sociale.as_ref(), &a.employeur).as_deref()));
        // UN CERTIFICAT QUI DEBORDE ce que disent deja les bulletins et les AEM garde ses autres mois
        // (`Registre::reste_du_certificat`) : deux pieces justes ne s'effacent jamais l'une l'autre.
        let autres = registre.pareils(&a.nir, &a.periode, c.numero_objet.as_ref(), c.nature, Source::Bulletin);
        if source == Source::Certificat && !autres.is_empty() {
            match registre.reste_du_certificat(&a.nir, ligne, a.periode, &autres)? {
                Reste::Seul(l, reste) => {
                    registre.ajouter(&a.nir, l, reste, source, bloc)?;
                    continue;
                }
                Reste::NeSeComptePas(m) => notes.push(format!("{} : {}.", la_paie, m)),
                Reste::Rien => {}
            }
        }
        ecartees.entry(&a.fichier).or_insert(DejaAtteste::Piece(p.contrat().atteste_par));
        let le_sien = (c.heures, c.cachets, c.jours, c.brut);
        if p.compte() == le_sien {
            registre.confirmer(&p, c);
            continue;
        }
        // Un certificat ne dit pas les heures : qu'il les taise n'est pas un ecart.
        if source == Source::Certificat {
            continue;
        }
        let (h, ca, j, b) = p.compte();
        notes.push(format!(
            "{} : une autre pièce dit d'autres chiffres aux mêmes dates ({}, contre {} dans celle-ci) : c'est elle qui compte.",
            la_paie,
            chiffres_dits(h, ca, j, b),
            chiffres_dits(c.heures, c.cachets, c.jours, c.brut)
        ));
    }
    // LES CONTRATS DEPOSES, apres les autres pieces (Léandre, 06/12/2026 : l'AEM avant le contrat) : ils n'entrent pas au
    // registre ; chacun s'y confronte comme une AEM qui arrive apres un bulletin (`Registre::pareils` : son numero
    // d'objet, la nature qu'une AEM atteste, `NATURE_ATTESTEE` ; un contrat d'usage du spectacle, la meme), parmi les
    // contrats que le registre retient encore (une piece qu'un contrat demande a fait sortir n'en ecarte plus aucun).
    // Deja la, il est lu et ecarte ; sinon il fait la paie de son engagement. Celui que la personne demande de compter
    // passe devant les pieces qu'elle n'a pas demandees apres lui : elles sont ecartees, et il compte. Deux contrats
    // deposes chez le meme employeur sont deux paies, sauf s'ils disent la meme chose (les memes dates, le meme numero
    // d'objet quand tous deux le disent, les memes cachets, heures et brut) : le meme contrat depose deux fois, le premier
    // compte.
    let du_contrat = |a: &Attestee| match &a.paie {
        PaieDeLaPiece::Contrat { heures, cachets, brut, numero_objet } => (*heures, *cachets, *brut, numero_objet.clone()),
        PaieDeLaPiece::Attestee { .. } => (None, None, None, None),
    };
    let mut contrats_retenus: Vec<&Attestee> = Vec::new();
    for k in contrats {
        let (heures, cachets, brut, objet) = du_contrat(k);
        let le_meme = |r: &&Attestee| {
            let (h, c, b, o) = du_contrat(r);
            r.employeur == k.employeur && r.periode == k.periode && (h, c, b) == (heures, cachets, brut) && !matches!((&o, &objet), (Some(x), Some(y)) if !x.meme(y))
        };
        if contrats_retenus.iter().any(le_meme) {
            ecartees.entry(&k.fichier).or_insert(DejaAtteste::Contrat);
            continue;
        }
        let (registre, raison) = registres.entry(k.employeur.clone()).or_insert_with(|| (Registre::vide(), None));
        if raison.is_none() {
            raison.clone_from(&k.raison_sociale);
        }
        let retenu = |p: &import::attestes::Atteste| registre.retenus.iter().any(|(n, l, _)| *n == k.nir && l.contrat.fichier == p.contrat().fichier && l.contrat.page == p.contrat().page);
        let pareils: Vec<import::attestes::Atteste> = registre
            .pareils(&k.nir, &k.periode, objet.as_ref(), Some(crate::importation::bulletins::NATURE_ATTESTEE), Source::Certificat)
            .into_iter()
            .filter(|p| retenu(p))
            .collect();
        // La piece d'ou vient un contrat du registre : sa copie, sa page.
        let piece_de = |p: &import::attestes::Atteste| siennes().find(|x| x.ligne().is_some_and(|l| l.contrat.fichier == p.contrat().fichier && l.contrat.page == p.contrat().page));
        let devant = demandee(k).is_some_and(|d| pareils.iter().all(|p| piece_de(p).and_then(|x| demandee(x)).is_none_or(|e| e < d)));
        match pareils.first() {
            None => {}
            Some(_) if devant => {
                registre.retenus.retain(|(n, l, _)| !(*n == k.nir && pareils.iter().any(|p| p.contrat().fichier == l.contrat.fichier && p.contrat().page == l.contrat.page)));
                for x in pareils.iter().filter_map(|p| piece_de(p)) {
                    ecartees.entry(&x.fichier).or_insert(DejaAtteste::Contrat);
                }
            }
            Some(p) => {
                ecartees.entry(&k.fichier).or_insert(DejaAtteste::Piece(p.contrat().atteste_par));
                // Ce que le contrat ne dit pas (ses jours, une valeur qui ne se lit pas) n'est pas un ecart, ni ce que la
                // piece deja la tait : un certificat ne dit pas les heures.
                let (h, ca, j, b) = p.compte();
                let autre = heures.is_some_and(|x| !p.de_certificat() && Some(x) != h) || cachets.is_some_and(|x| Some(x) != ca) || brut.is_some_and(|x| Some(x) != b);
                if autre {
                    let la_paie = majuscule(&paie_en_mots(Some(k.periode.debut()), k.periode.fin(), employeur_lu(k.raison_sociale.as_ref(), &k.employeur).as_deref()));
                    notes.push(format!(
                        "{} : une autre pièce dit d'autres chiffres aux mêmes dates ({}, contre {} dans celle-ci) : c'est elle qui compte.",
                        la_paie,
                        chiffres_dits(h, ca, j, b),
                        chiffres_dits(heures, cachets, None, brut)
                    ));
                }
                continue;
            }
        }
        contrats_retenus.push(k);
    }
    // Les fichiers dont une paie compte : leur ligne dit qu'ils sont lus, meme quand une autre de leurs paies est ecartee.
    let mut comptent: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    let employeur_dit = |cle: &CleDEmployeur, raison: Option<&String>| match employeur_lu(raison, cle) {
        Some(e) => e,
        None => "employeur non lu".to_string(),
    };
    let employeur_de_la_ligne = |cle: &CleDEmployeur| match cle {
        CleDEmployeur::Dit(e) => droit::cumul::EmployeurDeLaLigne::Dit(e.clone()),
        CleDEmployeur::Seule(_) => droit::cumul::EmployeurDeLaLigne::NonDit,
    };
    for k in contrats_retenus {
        let (heures, cachets, brut, _) = du_contrat(k);
        let raison = registres.get(&k.employeur).and_then(|(_, r)| r.as_ref());
        comptent.insert(&k.fichier);
        guichet.retenues.push((k.fichier.clone(), k.periode, k.employeur.clone(), DejaAtteste::Contrat));
        out.push(PaieComptee {
            id: k.piece.clone(),
            plafond: k.plafond.clone(),
            employeur: Some(employeur_dit(&k.employeur, raison)),
            employeur_de_la_ligne: employeur_de_la_ligne(&k.employeur),
            debut: Some(k.periode.debut()),
            fin: k.periode.fin(),
            cachets,
            heures,
            enseignement: None,
            formation: None,
            jours: None,
            brut,
            salaire_d_enseignement: None,
            prevue: None,
            annexe: annexe_de_la_paie(k.statut.map(|s| (s, k.piece.as_str())), cachets),
            // Ce qui ne s'y lit pas se complete comme pour toute piece a texte (`completees`) ; il dit toute la remuneration
            // de l'engagement (L1242-12, 7°) : des cachets sans heures y sont un cachet qui vaut 12 heures, comme sur
            // une AEM.
            imprime_tout: true,
            a_corriger: None,
            fichier: Some(k.fichier.clone()),
            cout: None,
        });
    }
    for (cle, (registre, raison)) in registres {
        let employeur = employeur_dit(&cle, raison.as_ref());
        for (_, ligne, _) in registre.retenus {
            let a = &ligne.contrat;
            let Some(periode) = ligne.periode.and_then(|p| p.fermee()) else {
                notes.push(format!("Une paie chez {} ({}) n'a pas de date de fin : elle ne compte pas.", employeur, chiffres_dits(a.heures, a.cachets, a.jours, a.brut)));
                continue;
            };
            // La piece d'ou vient le contrat retenu (sa copie, sa page, des dates qui contiennent les siennes : le reste d'un
            // certificat n'en a qu'une part) : son nom et son plafond. Le registre ne retient que des contrats de ces
            // pieces : une piece qui ne se retrouve pas est un defaut du logiciel.
            let Some(x) = siennes().find(|x| x.periode.croise(&periode) == Some(periode) && x.ligne().is_some_and(|l| l.contrat.fichier == a.fichier && l.contrat.page == a.page)) else {
                return Err(socle::echec::erreur(
                    Classe::DefautDuLogiciel,
                    format!(socle::du_logiciel!("La pièce de la paie du {} au {} ne se retrouve pas."), periode.debut().jj_mm_aaaa(), periode.fin().jj_mm_aaaa()),
                ));
            };
            let (id, plafond, salaire_d_enseignement, a_corriger, fichier, cout) =
                (x.piece.clone(), x.plafond.clone(), x.salaire_d_enseignement, x.sur_image.clone(), Some(x.fichier.clone()), x.cout);
            // Son annexe : celle que dit sa piece, ou une autre piece du meme contrat (une AEM ecartee).
            let dite = siennes()
                .filter(|x| x.employeur == cle && x.periode.croise(&periode) == Some(periode))
                .find_map(|x| x.statut.map(|s| (s, x.piece.as_str())));
            let annexe = annexe_de_la_paie(dite, a.cachets);
            comptent.insert(&x.fichier);
            guichet.retenues.push((x.fichier.clone(), periode, cle.clone(), DejaAtteste::Piece(a.atteste_par)));
            out.push(PaieComptee {
                id,
                plafond,
                employeur: Some(employeur.clone()),
                employeur_de_la_ligne: employeur_de_la_ligne(&cle),
                debut: Some(periode.debut()),
                fin: periode.fin(),
                cachets: a.cachets,
                heures: a.heures,
                enseignement: a.heures_enseignement,
                formation: None,
                jours: a.jours,
                brut: a.brut,
                salaire_d_enseignement,
                prevue: None,
                annexe,
                // Seule une paie lue sur une image se corrige des sa lecture (`Attestee::sur_image`) ; celle d'une piece
                // a texte, quand elle se complete (`completees`).
                imprime_tout: a_corriger.is_none(),
                a_corriger,
                fichier,
                cout,
            });
        }
    }
    guichet.ecartees = ecartees.into_iter().filter(|(f, _)| !comptent.contains(f)).map(|(f, par)| (f.to_string(), par)).collect();
    Ok((out, guichet))
}

/// LES PAIES DES PIECES A TEXTE QUE LA PERSONNE COMPLETE OU CORRIGE (`corrections`) : une paie a qui manque une valeur
/// (ses heures, ses cachets, son brut) ou que la personne a dite se corrige (`PaieComptee::a_corriger`, remplie de ce
/// qui se lit) ; dite, ses valeurs remplacent celles qui se lisent, une valeur vide garde la valeur lue (`corriger`), et
/// une fin dite ramene le debut a elle quand elle le precede, comme pour une paie lue sur une image (`paie_de_l_image`).
/// Ce que la correction change se dit dans `notes`.
fn completees(comptees: &mut [PaieComptee], corrections: Option<&[CorrectionDUnePaie]>, notes: &mut Vec<String>) -> R<()> {
    for p in comptees.iter_mut().filter(|p| p.prevue.is_none() && p.a_corriger.is_none()) {
        let rang = corrections.and_then(|cs| cs.iter().position(|c| c.paie == p.id));
        if rang.is_none() && p.manque().is_empty() {
            continue;
        }
        let lue = CorrectionDUnePaie { paie: p.id.clone(), fin: Some(p.fin), cachets: p.cachets, heures: p.heures, brut: p.brut };
        if let Some(c) = corrections.zip(rang).map(|(cs, r)| &cs[r]) {
            let mut corrigees = Vec::new();
            if let Some(fin) = c.fin.filter(|f| *f != p.fin) {
                corrigees.push(format!("la fin ({} lue, {} dite)", p.fin.jj_mm_aaaa(), fin.jj_mm_aaaa()));
                p.debut = p.debut.map(|d| d.min(fin));
                p.fin = fin;
                if let SourceDuPlafond::DuContrat { paie, .. } = &mut p.plafond {
                    *paie = Periode::du_au(paie.debut().min(fin), fin)?;
                }
            }
            corriger(&mut p.cachets, c.cachets, "les cachets", &mut corrigees);
            corriger(&mut p.heures, c.heures, "les heures", &mut corrigees);
            corriger(&mut p.brut, c.brut, "le brut", &mut corrigees);
            // Des cachets dits disent l'annexe, quand aucune piece ne la dit (`annexe_de_la_paie`).
            if p.annexe.is_none() {
                p.annexe = annexe_de_la_paie(None, p.cachets);
            }
            if !corrigees.is_empty() {
                notes.push(format!("{} : dit par vous : {}.", majuscule(&p.en_mots()), corrigees.join(", ")));
            }
        }
        p.a_corriger = Some(PaieACorriger { lue, correction: rang });
    }
    Ok(())
}

/// Les lignes prevues de la charge, en paies comptees, chacune nommee par son rang envoye (`rangs`) ; une ligne qui ne
/// se compte pas, ou dont les cachets ne comptent pas, le dit sous elle (`sous`, dans l'ordre des lignes).
fn prevues(lignes: &[LignePrevue], rangs: &[usize], sous: &mut [String]) -> R<Vec<PaieComptee>> {
    let mut out = Vec::new();
    for (rang, l) in lignes.iter().enumerate() {
        if l.cachets.is_none() && l.heures.is_none() {
            sous[rang] = "Elle ne compte pas : mettez ses cachets ou ses heures.".to_string();
            continue;
        }
        // L'enseignement et la formation se comptent en heures : les cachets d'une telle ligne ne comptent pas.
        let (cachets, heures, enseignement, formation) = match l.nature {
            Some(n @ (NatureDUneLigne::Enseignement | NatureDUneLigne::Formation)) => {
                if l.cachets.is_some_and(|c| !c.est_nul()) {
                    sous[rang] = format!("Ses cachets ne comptent pas : {} se compte en heures.", if n == NatureDUneLigne::Enseignement { "l'enseignement" } else { "la formation" });
                }
                match n {
                    // Les heures d'enseignement sont dans les heures (`droit::cumul::Declare::heures`) ; celles de la
                    // formation a cote (`Declare::heures_formation`).
                    NatureDUneLigne::Enseignement => (None, l.heures, l.heures, None),
                    _ => (None, None, None, l.heures),
                }
            }
            _ => (l.cachets, l.heures, None, None),
        };
        // Son annexe, quand sa nature la dit ; sinon ses cachets (`annexe_de_la_paie`) ; l'enseignement et la formation
        // n'en ont pas.
        let annexe = match l.nature {
            Some(n) => n.annexe().map(|a| (a, "sa nature le dit".to_string())),
            None => annexe_de_la_paie(None, cachets),
        };
        out.push(PaieComptee {
            id: format!("ligne prévue n° {}", rangs[rang] + 1),
            employeur: None,
            employeur_de_la_ligne: droit::cumul::EmployeurDeLaLigne::NonDit,
            debut: None,
            fin: l.fin,
            cachets,
            heures,
            enseignement,
            formation,
            jours: None,
            brut: l.brut,
            salaire_d_enseignement: None,
            a_corriger: None,
            imprime_tout: true,
            fichier: None,
            plafond: SourceDuPlafond::SansDebut,
            prevue: Some(rang),
            annexe,
            cout: None,
        });
    }
    Ok(out)
}

/// LA LIGNE DECLAREE D'UNE PAIE COMPTEE (`droit::cumul::Declare`), sous la cle `cle` de la personne ; aucune quand sa
/// piece ne dit pas ses heures, ses cachets et son brut, ni la personne quand elle la corrige ou la complete
/// (`PaieComptee::manque`). Une ligne prevue, que la personne saisit entiere, declare ce qu'on y saisit : sans heures,
/// elle n'en declare aucune, sans cachets aucun, comme une paie de ce logiciel (`engagement::cumul`) ; son brut, s'il le
/// dit. Son annexe : la sienne, sinon celle de base (`annexe_de_base`, `base`), comme le tableau des paies la dit ; aucune
/// ligne quand elle se demande (`PaieComptee::annexe_a_demander`).
fn declaree(p: &PaieComptee, cle: &droit::contexte::IdSalarie, base: Option<AnnexeChomage>) -> Option<Declare> {
    let prevue = p.prevue.is_some();
    let (heures, cachets) = match (p.heures_comptees(), p.cachets_comptes(), prevue) {
        (Some(h), Some(c), _) => (h, c),
        (h, c, true) => (h.into_iter().sum(), c.into_iter().sum()),
        (_, _, false) => return None,
    };
    if !prevue && p.brut.is_none() || p.annexe_a_demander(base) {
        return None;
    }
    Some(Declare {
        salarie: cle.clone(),
        debut: p.debut,
        fin: p.fin,
        heures: heures.entieres(),
        cachets,
        brut: p.brut,
        heures_enseignement: p.heures_d_enseignement(),
        heures_formation: p.formation.into_iter().sum(),
        employeur: p.employeur_de_la_ligne.clone(),
        annexe: p.annexe_ou(base),
    })
}

// ------------------------------------------------------------------ ce que la route rend

/// UNE LIGNE PAR PAIE `paies` (celles que la fenetre compte, `droits_d_une_personne`), en tableau
/// (`socle::ecran::TableauRendu`), dans l'ordre des fins : sa
/// fin, ses cachets, ses heures (l'enseignement compris ; la formation d'une ligne prevue), sa nature (`nature_dite` :
/// son annexe, celle de base, l'enseignement, la formation ; pour une ligne prevue, la case de sa nature), son brut ; un
/// compteur que la piece ne dit pas reste vide ; l'employeur, en discret (sur un telephone, chaque paie est une carte :
/// la maquette de Leandre, 04/12/2026, le montre en tete de la carte). Avec une allocation visee (`visee` : son montant,
/// et le brut vise de chaque paie par son nom), une colonne de plus, « Pour … € / jour » : le brut qu'il faudrait a
/// chaque paie (Leandre, 27/11/2026 : « pour qu'on voie le brut »).
/// Les lignes prevues s'y saisissent, chacune a sa place parmi les paies (son rang dans la case `previsionnel`) ; une
/// ligne prevue qui ne se compte pas (ni cachets ni heures) prend aussi sa place, a sa fin : `lignes`, celles de la
/// charge.
/// Une paie des pieces qui se corrige (`PaieComptee::a_corriger` : lue sur une image, a qui manque une valeur, ou deja
/// dite par la personne) se corrige dans sa rangee (`RangeeACorriger`) : « Modifier » l'ouvre, remplie de ce qui s'en
/// lit, dans la case `corrections` ; ouverte, ses parties s'y saisissent sous les colonnes qui les tiennent : la fin, les
/// cachets, les heures, le brut (`EN_GRILLE`).
/// Chaque rangee saisie porte son rang tel qu'il a ete envoye (`Ecartees` : une rangee ecartee ne decale pas les autres).
fn tableau_des_paies(paies: &[&PaieComptee], lignes: &[LignePrevue], base: Option<AnnexeChomage>, visee: Option<(Montant, &BTreeMap<String, Montant>)>, ecartees: &Ecartees) -> R<TableauRendu> {
    let (rangs_l, rangs_c) = (&ecartees.rangs_des_lignes, &ecartees.rangs_des_corrections);
    let mut colonnes = vec![
        ColonneRendue::de_texte("Fin").tenant(&["fin"]),
        ColonneRendue::discrete("Employeur"),
        ColonneRendue::de_nombres("Cachets").tenant(&["cachets"]),
        ColonneRendue::de_nombres("Heures").tenant(&["heures"]),
        ColonneRendue::de_texte("Nature").tenant(&["nature"]),
        ColonneRendue::de_nombres("Brut").tenant(&["brut"]),
    ];
    if let Some((v, _)) = visee {
        colonnes.push(ColonneRendue::de_la_visee(format!("Pour {} € / jour", socle::texte::virgule(v))));
    }
    let vise = |id: &str| visee.map(|(_, par_paie)| par_paie.get(id).copied().map(euros));
    let mut rangees: Vec<(Jour, RangeeRendue)> = paies
        .iter()
        .map(|p| {
            let heures = p.heures.or(p.formation).map(dit);
            let mut cellules = vec![Some(p.fin.jj_mm_aaaa()), p.employeur.clone(), p.cachets.map(dit), heures, Some(p.nature_dite(base)), p.brut.map(euros)];
            cellules.extend(vise(&p.id));
            let rangee = match (p.prevue, &p.a_corriger) {
                (Some(rang), _) => RangeeRendue::saisie(cellules, rangs_l[rang]),
                (None, Some(i)) => {
                    let valeur = socle::ecriture::ValeurDeCase::de(&i.lue)
                        .ok_or_else(|| socle::echec::erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("La paie {} ne s'écrit pas."), p.id)))?;
                    RangeeRendue::a_corriger(cellules, socle::ecran::RangeeACorriger { rang: i.correction.map(|r| rangs_c[r]), valeur, sous_leur_colonne: SOUS_LEUR_COLONNE, en_grille: EN_GRILLE })
                }
                (None, None) => RangeeRendue::de(SorteDeRangee::Ligne, cellules),
            };
            Ok((p.fin, rangee))
        })
        .collect::<R<_>>()?;
    let corrige = paies.iter().any(|p| p.a_corriger.is_some());
    for (rang, l) in lignes.iter().enumerate().filter(|(rang, _)| !paies.iter().any(|p| p.prevue == Some(*rang))) {
        let nature = l.nature.map(|n| n.dite().to_string());
        let mut cellules = vec![Some(l.fin.jj_mm_aaaa()), None, l.cachets.map(dit), l.heures.map(dit), nature, l.brut.map(euros)];
        cellules.extend(visee.map(|_| None));
        rangees.push((l.fin, RangeeRendue::saisie(cellules, rangs_l[rang])));
    }
    // Le tri est stable : a la meme fin, les paies gardent l'ordre de `paies`, puis viennent les lignes qui ne se comptent pas.
    rangees.sort_by_key(|(fin, _)| *fin);
    let rangees = rangees.into_iter().map(|(_, r)| r).collect();
    let corrige = corrige.then(|| socle::ecran::CorrectionDuTableau {
        case: cle!(ChargeDroitsDesPieces, corrections),
        ouvrir: MODIFIER_LA_PAIE.texte(),
        retirer: REVENIR_A_LA_LECTURE.texte(),
        unites: unites_des_rangees(),
    });
    let saisie = SaisieDuTableau { case: cle!(ChargeDroitsDesPieces, previsionnel), retirer: RETIRER_LA_LIGNE.texte(), unites: unites_des_rangees(), corrige };
    Ok(TableauRendu::de(colonnes, rangees).intitule("Vos paies").saisissant(saisie))
}

/// LES PAIES DU SALAIRE DE REFERENCE D'UNE ANNEXE, en tableau : le brut de chacune, son plafond et sa limite (quatre
/// plafonds, art. 11 §3), ce qu'elle y compte, et pourquoi son plafond ne se connait pas.
fn tableau_du_salaire(lignes: Vec<Vec<Option<String>>>) -> TableauRendu {
    let colonnes = vec![
        ColonneRendue::de_texte("Période"),
        ColonneRendue::de_texte("Employeur"),
        ColonneRendue::de_nombres("Brut"),
        ColonneRendue::de_nombres("Plafond"),
        ColonneRendue::de_nombres("Limite"),
        ColonneRendue::de_nombres("Compte"),
        ColonneRendue::discrete("Remarque"),
    ];
    TableauRendu::de_lignes(colonnes, lignes).intitule("Le salaire de référence, paie par paie")
}

/// L'allocation de l'annexe de la personne, estimee : ses parties, leur somme, le salaire de reference, ce qui est
/// retenu, et les paies du salaire (`DetailsDits`).
#[derive(Debug, Serialize)]
struct EstimationDite {
    annexe: &'static str,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    a: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    b: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    c: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    calculee: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    salaire_de_reference: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    retenue: Montant,
    /// En bref : le salaire de reference, l'allocation par jour (A + B + C), et ce qui la rend approchee.
    resume: Vec<String>,
    paies: TableauRendu,
    /// De quoi refaire l'estimation, chaque paie augmentee ou baissee (`cout_du_travail`) ; il ne se rend pas.
    #[serde(skip)]
    refaire: SalaireEstime,
}

/// CE QUI REFAIT UNE ESTIMATION, chaque paie augmentee ou baissee dans la meme proportion (comme l'allocation visee,
/// `viser`) : chaque paie du salaire de reference, son brut et sa limite (`droit::allocation::salaire_limite`), les heures
/// travaillees, le plafond de l'allocation, et le salaire annuel de reference quand il s'applique (art. 11 §2).
#[derive(Debug)]
struct SalaireEstime {
    bruts: Vec<(Montant, Option<Montant>)>,
    nht: Heures,
    plafond: Montant,
    annuel: Option<droit::allocation::SalaireAnnuel>,
}

impl SalaireEstime {
    /// Le salaire de reference des paies, chacune multipliee par `k` et sous sa limite (art. 11 §3), et celui que prend
    /// la partie A : le salaire annuel de reference quand il s'applique (art. 11 §2), sinon le meme.
    fn de_reference(&self, k: Coefficient) -> (Montant, Montant) {
        let sr = droit::allocation::salaire_limite(&self.bruts, k);
        let de_la_partie_a = match &self.annuel {
            Some(a) => a.du_salaire(sr),
            None => sr,
        };
        (sr, de_la_partie_a)
    }
}

/// CE QUE L'ALLOCATION VISEE DEMANDE, calcule (`viser`) : la reponse (ce qu'il faudrait par cachet ou de l'heure), ce
/// qui arrete la hausse (dans le detail), et le brut vise de chaque paie, par son nom (la colonne du tableau des paies).
struct ViseeCalculee {
    reponse: String,
    arret: String,
    par_paie: BTreeMap<String, Montant>,
}

/// LA REPONSE, en tete de l'ecran, la meme boite des l'ouverture (Leandre, 04/12/2026, sa maquette : « vide »,
/// « manque », « atteint ») : le nom, quand les pieces portent plusieurs personnes ; sa couleur
/// (`socle::ecran::couleur_de_l_etat` : vert quand les heures sont la, gris sinon) ; les heures (sans calcul, ce qu'il y
/// a a faire ; sinon le seuil atteint, ou ce qui manque) ; en petit, ce qui les explique (le seuil sur les 12 mois ; les
/// heures faites sur le seuil et jusqu'a quand ; ou les heures, la fenetre et l'annexe) ; la part du seuil faite, quand
/// il en manque (la barre) ; l'allocation de l'annexe de la personne, quand les heures sont la ; et son « i », tout le calcul.
/// Qui cherche son indemnite lit la meme boite : son droit, le montant par jour et les jours, le net en petit.
#[derive(Debug, Serialize)]
struct ReponseDite {
    #[serde(skip_serializing_if = "Option::is_none")]
    nom: Option<String>,
    couleur: &'static str,
    heures: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    sous: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    part: Option<Taux>,
    #[serde(skip_serializing_if = "Option::is_none")]
    allocation: Option<String>,
    /// Les paies qui ne comptent pas encore, en une phrase sous les heures (le rapport d'essai du 04/12/2026 : le haut ne
    /// disait pas qu'une paie attendait) ; aucune : rien.
    #[serde(skip_serializing_if = "Option::is_none")]
    attend: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    i: Option<ExplicationDite>,
}

/// CE QUE DIT LE « i » DE LA REPONSE (Léandre, 26/12/2026 : « Les gens, s'ils veulent plus d'informations, ils en ont plus ») :
/// le calcul, une phrase par etape, et ses textes ; `details` : ce que la page ne montre pas, pour qui lit la route.
#[derive(Debug, Serialize)]
struct ExplicationDite {
    dit: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    textes: Option<TextesDuCalcul>,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<Box<DetailsDits>>,
}

impl ReponseDite {
    /// Une reponse qui n'a qu'une phrase a dire (ce qu'il y a a faire, ou ce qui ne se calcule pas).
    fn seule(heures: String, sous: Option<String>) -> ReponseDite {
        ReponseDite { nom: None, couleur: socle::ecran::couleur_de_l_etat(socle::ecran::EtatDEcran::Information), heures, sous, part: None, allocation: None, attend: None, i: None }
    }
}

/// LA REPONSE SANS CALCUL (aucune piece ne porte de personne, ou les pieces en portent plusieurs et aucune n'est
/// choisie) : ce qu'il y a a faire, et le seuil, que dit le moteur (`droit::cumul::Constantes`).
fn reponse_sans_calcul(ecartees: &Ecartees, personnes: usize, au_illisible: bool) -> R<ReponseDite> {
    let a_faire = match personnes {
        _ if au_illisible => Some("« Calculer au » ne se lit pas : saisissez-la de nouveau, ou videz-la.".to_string()),
        0 | 1 => None,
        n => Some(format!("Les pièces portent {} personnes : choisissez-en une.", n)),
    };
    match (a_faire, ecartees.lue.cherchee()) {
        (a_faire, CeQuOnCherche::Chomage) => {
            let seuil = Constantes::lues()?.seuil_heures.nombre();
            let heures = match a_faire {
                Some(x) => x,
                None => "Déposez vos bulletins, ou remplissez vos paies.".to_string(),
            };
            Ok(ReponseDite::seule(heures, Some(format!("Il faut {} h sur les 12 derniers mois.", dit(seuil)))))
        }
        (Some(a_faire), CeQuOnCherche::Maladie) => Ok(ReponseDite::seule(a_faire, None)),
        (None, CeQuOnCherche::Maladie) => Ok(ReponseDite::seule(
            match arret_a_dire(ecartees, false)? {
                Some(x) => x,
                None => SANS_PAIE_D_AVANT.to_string(),
            },
            None,
        )),
    }
}

/// L'ANNEE DE CHOMAGE, telle que l'ecran la dit (Léandre, 27/11/2026 : le chiffre principal est le chomage de l'annee
/// sans aucun travail, avec un exemple chiffré de chaque jour travaillé, et « un exemple sur l'année avec l'année
/// dernière » ; le 28/11/2026 : « Il faut pas ce qu'on perd en total mais ce qu'on gagne ») : son titre ; l'annee sans
/// travail ; la case du taux de CSG (aucune : l'allocation brute ne passe pas le plancher de la CSG, qui ne joue pas) ;
/// ce que rapporte un jour de travail (aucun : aucune paie ne dit le salaire moyen d'un exemple) ; l'annee si elle
/// ressemble a la derniere ; et ce que le calcul suppose (`droit::annee_de_chomage`).
#[derive(Debug, Serialize)]
struct AnneeDite {
    titre: &'static str,
    sans_travail: SansTravailDit,
    #[serde(skip_serializing_if = "Option::is_none")]
    case: Option<crate::fiches::CaseDeLaFiche<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rapporte: Option<CeQueRapporteUnJourDit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    comme: Option<CommeLaDerniereDite>,
    notes: Vec<String>,
    /// Ce que le calcul suppose toujours, et le detail des formules, que la page ne montre pas (Léandre, 28/11/2026 :
    /// « C'est beaucoup trop bavard ») : il reste dit a qui lit la route.
    precisions: Vec<String>,
}

/// UN CALCUL EN LIGNES : chaque ligne `[quoi, valeur]`, puis le total, en gras.
#[derive(Debug, Serialize)]
struct CalculDit {
    lignes: Vec<(String, String)>,
    total: (String, String),
}

/// L'ANNEE SANS AUCUN TRAVAIL : son titre, le chiffre (« au plus » quand une franchise ne se compte pas ; une fourchette
/// quand la CSG peut jouer et que le taux n'est pas dit), ce qu'il compte
/// en petit, le calcul des jours payes puis celui du montant, et ce qui s'en dit (la CSG, ce qui manque).
#[derive(Debug, Serialize)]
struct SansTravailDit {
    titre: &'static str,
    chiffre: String,
    sous: String,
    calculs: Vec<CalculDit>,
    aide: Vec<String>,
}

/// CE QUE RAPPORTE UN JOUR DE TRAVAIL : son titre, et des exemples.
#[derive(Debug, Serialize)]
struct CeQueRapporteUnJourDit {
    titre: &'static str,
    exemples: Vec<ExempleDit>,
}

/// UN EXEMPLE CHIFFRE : son titre, ce qu'il rapporte (le salaire brut, le chomage en moins ce mois-la, ce que la personne
/// gagne), et son detail, replie : ce que le calcul ne montre pas (les heures, les jours de travail, les jours de chomage
/// en moins et leur prix), sans rien redire du calcul.
#[derive(Debug, Serialize)]
struct ExempleDit {
    titre: String,
    calcul: CalculDit,
    detail: Vec<String>,
}

/// L'ANNEE SI ELLE RESSEMBLE A LA DERNIERE : le meme travail aux memes mois ; son titre, ce qu'il est, le tableau des mois
/// (le salaire brut et le chomage, et les totaux), les barres de chaque mois, le calcul de l'annee, son bilan (de plus
/// que sans travailler, et que sans le chomage), et ce qui ne se dit que quand cela arrive.
#[derive(Debug, Serialize)]
struct CommeLaDerniereDite {
    titre: &'static str,
    aide: String,
    tableau: TableauRendu,
    barres: Vec<BarreDite>,
    calcul: CalculDit,
    bilan: String,
    dit: Vec<String>,
}

/// LA BARRE D'UN MOIS : son nom court, son chomage et son salaire brut (aucun : il n'y a pas de travail, ou sa paie ne
/// dit pas son brut), les montants tels qu'ils s'ecrivent.
#[derive(Debug, Serialize)]
struct BarreDite {
    mois: String,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    chomage: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    salaire: Option<Montant>,
}

/// L'ALLOCATION VISEE, telle que l'ecran la dit : sa case (« Je voudrais »), son unite (« € par jour »), la reponse quand
/// elle est remplie (ce qu'il faudrait par cachet ou de l'heure), et le bouton qui la vide, quand elle a de quoi l'être.
#[derive(Debug, Serialize)]
struct ViseeDite {
    case: crate::fiches::CaseDeLaFiche<&'static str>,
    unite: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reponse: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reinitialiser: Option<&'static str>,
}

/// LE DETAIL DU CALCUL DES DROITS, que la page ne montre pas (le « i » de la reponse en dit l'essentiel) : la fenetre ;
/// le compte des heures (`[quoi, valeur]`, jusqu'au seuil) ; le seuil et ce qui manque ; l'estimation de l'annexe de la
/// personne (ses parties et les paies du salaire de reference). En tete, les heures de chaque annexe et celle qui s'applique (`annexes`, `AnnexesDesPaies::dites`).
#[derive(Debug, Serialize)]
struct DetailsDits {
    /// Ce que l'estimation suppose toujours, et sa formule, que la page ne montre pas.
    precisions: Vec<String>,
    annexes: Vec<String>,
    /// Le numero de la personne ; aucun : les lignes prevues seules, sans piece (`LIGNES_SEULES`).
    #[serde(skip_serializing_if = "Option::is_none")]
    nir: Option<Nir>,
    fenetre: String,
    compte: Vec<(String, String)>,
    /// Ce qui manque, compte a partir d'aujourd'hui quand la derniere fin de contrat est passee.
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    manque: Heures,
    #[serde(skip_serializing_if = "Option::is_none")]
    estimation: Option<EstimationDite>,
}

/// CE QUE LE CALCUL D'UNE PERSONNE DONNE A L'ECRAN (`ecran`), a cote de sa reponse (`ReponseDite`) : le tableau de ses paies,
/// ce qu'il y a a faire de ses pieces, et ce que le chomage seul range sous « Avancé » (`AvanceDuChomage`).
struct CalculDesDroits {
    /// Ce que le chomage seul range sous « Avancé » ; aucun : on cherche une indemnite.
    chomage: Option<AvanceDuChomage>,
    paies: TableauRendu,
    /// Les paies des pieces qui se corrigent : les choix de la case des corrections.
    a_corriger: Vec<crate::ouverture::Choix>,
    /// Les memes paies en mots (`PaieComptee::en_mots`), par leur nom : une modification qui ne compte pas encore
    /// nomme la sienne.
    paies_en_mots: BTreeMap<String, String>,
    /// Ce qu'il y a a faire de chaque piece dont une paie ne compte pas, par son fichier pose (`pieces_dites`).
    a_faire: BTreeMap<String, Vec<AFaireDUnePiece>>,
    /// Ce qui se dit sous chaque ligne prevue lue, dans l'ordre de la charge lue (vide : rien) : ce qui lui manque pour
    /// compter.
    sous_les_lignes: Vec<String>,
    /// Ce que compte chaque periode indemnisee de la charge, dans son ordre (`ce_que_compte_la_periode`), ou ce qui lui
    /// manque.
    periodes_dit: Vec<String>,
    /// Les pieces dont aucune paie ne compte parce qu'elle finit hors des jours qui comptent, chacune avec la fin de sa
    /// paie la plus recente (`trop_anciennes`).
    trop_anciennes: BTreeMap<String, Jour>,
    /// Le dernier jour dont les paies comptent, pour un arret : sa veille.
    veille: Option<Jour>,
    /// Ce que le guichet a fait des pieces (`retenues`) : leur ligne le dit.
    guichet: Guichet,
}

/// CE QUE LE CHOMAGE RANGE SOUS « AVANCÉ » : l'allocation visee (si elle s'offre, et sa reponse), l'annee de chomage, ce que
/// coute le travail a l'employeur, les dates d'embauche.
struct AvanceDuChomage {
    visee_offerte: bool,
    visee: Option<String>,
    annee: Option<AnneeDite>,
    /// Quand chaque paie des 12 mois dit son cout.
    cout: Option<CoutDuTravailDit>,
    embauches: Vec<crate::ouverture::Choix>,
    demande: Option<String>,
    /// Ce que la case des dates d'embauche dit d'une rangee dont la paie n'est plus dans les paies.
    debuts_dit: Vec<String>,
}

/// LES TEXTES D'UN CALCUL, sous lui, replies : les mots de chacun, et son lien (Léandre, 26/12/2026 : « avec les mots du
/// texte et avec un lien »).
#[derive(Debug, Serialize)]
struct TextesDuCalcul {
    libelle: &'static str,
    lire: Vec<droit::source::PassageALire>,
}

impl TextesDuCalcul {
    fn nouveau(lire: Vec<droit::source::PassageALire>) -> TextesDuCalcul {
        TextesDuCalcul { libelle: "Textes", lire }
    }
}

/// VOTRE ARRET : la case des arrets et conges (`periodes`), et ce qui manque a chacun. Une rangee vide y attend : la page la
/// montre ouverte.
#[derive(Debug, Serialize)]
struct ArretDit {
    titre: &'static str,
    periodes: crate::fiches::CaseDeLaFiche<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    periodes_dit: Vec<String>,
}

const VOTRE_ARRET: &str = "Votre arrêt";

/// Un arret ou un conge est dit, mais son indemnite ne se calcule pas ici (accident du travail, paternite, adoption).
const AUTRES_ARRETS: &str = "Ici se calculent une maladie et une maternité ; vos autres arrêts et congés ont leurs propres règles.";
/// L'arret est dit, et aucune paie d'avant lui.
const SANS_PAIE_D_AVANT: &str = "Déposez vos bulletins de l'année d'avant, ou remplissez vos paies.";

/// CE QUI MANQUE A L'ARRET pour que son indemnite se calcule ; aucun : il est dit. `des_paies` : elles sont deja la. Sa
/// rangee dit quoi y mettre.
fn arret_a_dire(ecartees: &Ecartees, des_paies: bool) -> R<Option<String>> {
    let c = &ecartees.lue;
    if arret_pris(&c.periodes_completes())?.is_some() {
        return Ok(None);
    }
    let illisible = ecartees.des_rangees(cle!(ChargeDroitsDesPieces, periodes)).next().is_some();
    let commence = c.periodes.iter().flatten().any(|p| p.quoi.is_none_or(indemnite_calculee));
    Ok(Some(
        match (illisible || commence, c.periodes.iter().flatten().next().is_some(), des_paies) {
            (true, _, _) => "Complétez votre arrêt ou votre congé.",
            (false, true, _) => AUTRES_ARRETS,
            (false, false, true) => "Dites votre arrêt ou votre congé.",
            (false, false, false) => "Dites votre arrêt, puis déposez vos bulletins de l'année d'avant.",
        }
        .to_string(),
    ))
}

/// LA FENETRE D'UNE CONDITION D'OUVERTURE, en mots, `avant` ce qui s'indemnise (« le congé », « l'arrêt ») : « dans l'année
/// avant le congé », « dans les 3 mois… », « dans les 90 jours… ».
fn fenetre_dite(c: &droit::maternite::ConditionDOuverture, avant: &str) -> String {
    match c.en_mois_civils {
        true => match c.sur.mois().len() {
            12 => format!("dans l'année avant {}", avant),
            n => format!("dans les {} mois avant {}", n, avant),
        },
        false => format!("dans les {} jours avant {}", c.sur.duree().jours_a_ecrire(), avant),
    }
}

/// CE QU'UNE CONDITION D'OUVERTURE COMPTE, en mots, et ce qu'il y faut : « 48 cachets dans l'année avant le congé (il en
/// faut 36) ».
fn condition_dite(c: &droit::maternite::ConditionDOuverture, avant: &str) -> String {
    use droit::maternite::CompteDOuverture;
    let (fait, exige) = match c.compte {
        CompteDOuverture::Cachets { fait, exige } => (format!("{} cachet{}", socle::texte::virgule(fait), if socle::texte::au_pluriel(fait) { "s" } else { "" }), socle::texte::virgule(exige.nombre())),
        CompteDOuverture::Heures { fait, exige } => (format!("{} heures", socle::texte::virgule(fait)), socle::texte::virgule(exige.nombre())),
        CompteDOuverture::Salaire { fait, exige } => (format!("{} de salaire brut", euros(fait)), euros(exige.nombre())),
    };
    format!("{} {} (il en faut {})", fait, fenetre_dite(c, avant), exige)
}

/// LES CONDITIONS D'OUVERTURE DANS LE CALCUL, une ligne chacune : ce qu'elle compte, « oui » ou « non », et ses jours.
fn conditions_du_calcul(conditions: &[droit::maternite::ConditionDOuverture], avant: &str) -> Vec<String> {
    conditions
        .iter()
        .map(|c| format!("{} : {}, du {} au {}.", majuscule(&condition_dite(c, avant)), if c.remplie() { "oui" } else { "non" }, c.sur.debut().jj_mm_aaaa(), c.sur.fin().jj_mm_aaaa()))
        .collect()
}

/// Les conditions de l'annee qui ne sont pas remplies, en une phrase (les cachets quand la personne en a, les heures).
fn ce_qui_manque_au_droit(conditions: &[droit::maternite::ConditionDOuverture], avant: &str) -> String {
    use droit::maternite::{CompteDOuverture, LongueurDOuverture};
    let longues: Vec<String> = conditions
        .iter()
        .filter(|c| c.longueur == LongueurDOuverture::Longue)
        .filter(|c| !matches!(c.compte, CompteDOuverture::Cachets { fait, .. } if fait.est_nul()))
        .filter(|c| !matches!(c.compte, CompteDOuverture::Salaire { .. }))
        .map(|c| condition_dite(c, avant))
        .collect();
    format!("{}.", majuscule(&longues.join(", ")))
}

/// Les paies sans brut d'un gain, qui n'y comptent pas ; aucune, rien.
fn paies_sans_brut_dites(n: usize) -> Option<String> {
    let (s, nt) = if n > 1 { ("s", "nt") } else { ("", "") };
    (n > 0).then(|| format!("{} paie{} sans brut ne compte{} pas : dites son brut dans vos paies.", n, s, nt))
}

/// CE QUI DIVISE LE GAIN, dans le calcul : l'annee moins les jours de France Travail et des conges, le gain d'un jour
/// (`par_jour`), et les arrets dont les jours ne se retirent pas.
fn diviseur_dit(j: &droit::maternite::JoursDuGain, par_jour: Option<MontantUnitaire>) -> Vec<String> {
    let conges = match j.securite_sociale.est_nul() {
        true => String::new(),
        false => format!(" et {} jours de congé maternité, paternité ou d'adoption", dit(j.securite_sociale)),
    };
    let retires = format!("{} moins {} jours payés par France Travail{}", dit(j.annee), dit(j.france_travail), conges);
    let mut out = vec![match par_jour {
        Some(p) => format!("Divisé par {} jours : {} : {} par jour.", dit(j.diviseur), retires, euros(p)),
        None => format!("Divisé par les jours de l'année : {} : il ne reste aucun jour.", retires),
    }];
    if j.periodes_non_comptees > 0 {
        out.push(format!("Vos arrêts maladie ou accident de l'année d'avant ne se retirent pas des {} jours : leurs jours indemnisés ne se lisent pas de leurs dates. Si la caisse les retire, l'indemnité est plus haute.", dit(j.annee)));
    }
    out
}

/// Les conges de la caisse, que les bulletins ne portent pas (la circulaire de 2017, annexe 1, III, 1).
const CONGES_DE_LA_CAISSE: &str = "Les congés payés que verse la caisse des Congés Spectacles comptent aussi ; ils ne sont pas sur vos bulletins : l'indemnité peut être un peu plus haute.";
/// Le gain que rien ne divise : ce qu'il y a a verifier.
const VERIFIER_FRANCE_TRAVAIL: &str = "Le montant ne se compte pas : vérifiez les jours payés par France Travail.";

/// CE QUI MANQUE AU GAIN, en mots : ce que la personne saisit, ou ce que le bareme ne livre pas.
fn manque_du_gain_dit(m: &droit::maternite::ManqueDuGain) -> String {
    use droit::maternite::ManqueDuGain;
    match m {
        ManqueDuGain::JoursFranceTravail => "Pour le montant, mettez le nombre de jours de l'attestation de France Travail.".to_string(),
        ManqueDuGain::Plafond(an) => format!("Le montant ne se compte pas : le plafond de la Sécurité sociale de {} manque.", an),
        ManqueDuGain::Smic(j) => format!("Le montant ne se compte pas : le SMIC au {} manque.", j.jj_mm_aaaa()),
    }
}

/// LA CASE DES JOURS PAYES PAR FRANCE TRAVAIL, et son « i » : pourquoi ils se demandent, ou les trouver (les mois de
/// l'attestation, ceux du gain, depuis le debut de l'arret ; sans lui, sans dates), et le texte qui les retire.
fn case_france_travail(ecartees: &Ecartees) -> R<crate::fiches::CaseDeLaFiche<&'static str>> {
    use socle::ecriture::ValeurDeCase;
    let c = &ecartees.lue;
    let mois = match arret_pris(&c.periodes_completes())? {
        Some(a) => {
            let gain = droit::maternite::mois_du_gain(&a.periode.debut())?;
            format!("date de début {}, date de fin {}", socle::mois::Mois::du_jour(&gain.debut()).mm_aaaa(), socle::mois::Mois::du_jour(&gain.fin()).mm_aaaa())
        }
        None => format!("sur les {} mois avant votre arrêt", droit::maternite::maternite()?.gain.mois_civils),
    };
    let aide = format!(
        "Ces jours ne comptent pas dans votre moyenne : votre indemnité est plus haute.\nOù les trouver : espace France Travail › Mes documents › Demander une attestation › « Attestation des périodes indemnisées », {}. Mettez le total de jours qu'elle donne.",
        mois
    );
    let cle_jft = cle!(ChargeDroitsDesPieces, jours_france_travail);
    let valeur = c.jours_france_travail.map(|j| ValeurDeCase::texte(socle::texte::virgule(j)));
    let texte = droit::maternite::texte_du_diviseur()?;
    Ok(case_simple(cle_jft, valeur)?.aidant(format!("{}\n{}", aide, texte.mots())).lisant(texte.liens()).disant(ecartees.sous(cle_jft)))
}

/// CE QUE LA REPONSE DIT D'UNE INDEMNITE : le droit (`Ok` : le montant par jour, quand il se compte, et les jours ; `Err` :
/// pourquoi rien n'est paye), ce qui se dit dessous en petit, ce qu'il reste a faire, et le calcul.
struct IndemniteDite {
    droit: Result<(Option<MontantUnitaire>, String), String>,
    sous: Vec<String>,
    attend: Vec<String>,
    calcul: Vec<String>,
    textes: Vec<droit::source::PassageALire>,
}

/// L'INDEMNITE DE LA PERSONNE `nom`, DANS LA REPONSE : celle de l'arret ou du conge `prise` (`arret_pris`), depuis ses paies
/// `lignes` et ses periodes indemnisees `periodes` ; `attend` : ses paies qui ne comptent pas encore ; `notes` : ce que ses pieces ont d'etrange.
fn indemnite_dite(nom: Option<String>, c: &ChargeDroitsDesPieces, prise: &droit::cumul::PeriodeIndemnisee, lignes: &[Declare], periodes: &[droit::cumul::PeriodeIndemnisee], attend: Option<String>, notes: Vec<String>) -> R<ReponseDite> {
    let mut x = match prise.nature == droit::cumul::NatureDeLaPeriode::Maternite {
        true => maternite_dite(&prise.periode.debut(), lignes, periodes, c.jours_france_travail)?,
        false => maladie_dite(prise, lignes, periodes, c.jours_france_travail)?,
    };
    // Plusieurs se calculent : celui-ci se nomme.
    if periodes.iter().any(|p| indemnite_calculee(p.nature) && prise.periode.croise(&p.periode).is_none()) {
        let (lequel, autre) = match prise.nature == droit::cumul::NatureDeLaPeriode::Maternite {
            true => ("Pour le congé", "Pour un arrêt, retirez ce congé"),
            false => ("Pour l'arrêt", "Pour un autre arrêt, retirez celui-ci"),
        };
        x.sous.insert(0, format!("{} du {}", lequel, prise.periode.debut().jj_mm_aaaa()));
        x.calcul.push(format!("{}, et changez les jours de France Travail.", autre));
    }
    let (etat, heures, allocation) = match x.droit {
        Ok((montant, jours)) => (
            socle::ecran::EtatDEcran::Fait,
            "Vous y avez droit".to_string(),
            Some(match montant {
                Some(m) => format!("{} par jour, {}", euros(m), jours),
                None => jours,
            }),
        ),
        Err(pourquoi) => (socle::ecran::EtatDEcran::Information, pourquoi, None),
    };
    let attend: Vec<String> = attend.into_iter().chain(x.attend).collect();
    Ok(ReponseDite {
        nom,
        couleur: socle::ecran::couleur_de_l_etat(etat),
        heures,
        sous: (!x.sous.is_empty()).then(|| x.sous.join(" · ")),
        part: None,
        allocation,
        attend: (!attend.is_empty()).then(|| attend.join(" ")),
        i: Some(ExplicationDite { dit: x.calcul.into_iter().chain(notes).collect(), textes: Some(TextesDuCalcul::nouveau(x.textes)), details: None }),
    })
}

/// L'INDEMNITE D'UN ARRET MALADIE `arret` (`droit::maladie`) : le calcul, une ligne par etape, et ce que la reponse en dit.
fn maladie_dite(arret: &droit::cumul::PeriodeIndemnisee, lignes: &[Declare], periodes: &[droit::cumul::PeriodeIndemnisee], jft: Option<Jours>) -> R<IndemniteDite> {
    use droit::cumul::NatureDeLaPeriode;
    use droit::maladie::BorneDesJours;
    const AVANT: &str = "l'arrêt";
    let x = droit::maladie::indemnite(arret, lignes, periodes, jft)?;
    let mut calcul = conditions_du_calcul(&x.conditions, AVANT);
    let mut attend = Vec::new();
    if let Ok(g) = &x.gain {
        calcul.push(format!(
            "Vos paies du {} au {} : {} paie{}, {} brut ; chaque mois compte au plus {} SMIC, {} : {}.",
            g.reference.debut().jj_mm_aaaa(),
            g.reference.fin().jj_mm_aaaa(),
            g.paies,
            if g.paies > 1 { "s" } else { "" },
            euros(g.bruts),
            g.fois_le_smic,
            euros(g.plafond),
            euros(g.total)
        ));
        attend.extend(paies_sans_brut_dites(g.sans_brut));
        calcul.extend(diviseur_dit(&g.jours, g.par_jour));
        if let Some((brute, nette)) = g.indemnite {
            calcul.push(format!("La caisse en paie la moitié, au plus {} par jour : {}. Moins {} % de CSG et de CRDS : {}.", euros(g.maximum), euros(brute), socle::texte::virgule(g.retenue), euros(nette)));
        }
        calcul.push(CONGES_DE_LA_CAISSE.to_string());
    }
    let j = &x.jours;
    let puis = match j.payes.nulle() {
        true => String::new(),
        false => format!(", puis {} payés, samedis et dimanches compris", j.payes),
    };
    calcul.push(format!("Votre arrêt, du {} au {} : {} sans indemnité{}.", arret.periode.debut().jj_mm_aaaa(), arret.periode.fin().jj_mm_aaaa(), j.carence, puis));
    if arret.nature == NatureDeLaPeriode::AffectionDeLongueDuree {
        calcul.push(format!("Pour une même affection de longue durée, les {} sans indemnité ne se comptent qu'au premier arrêt.", j.carence));
    }
    let textes = droit::maladie::textes()?;
    let non = |pourquoi: String, sous: Vec<String>, attend, calcul| IndemniteDite { droit: Err(pourquoi), sous, attend, calcul, textes: textes.clone() };
    if !x.conditions.iter().any(|c| c.remplie()) {
        let sous = format!("{} Si France Travail vous paie, vos droits d'avant peuvent être gardés : demandez à votre caisse.", ce_qui_manque_au_droit(&x.conditions, AVANT));
        return Ok(non("D'après vos paies, vous n'y avez pas droit.".to_string(), vec![sous], attend, calcul));
    }
    if j.payes.nulle() {
        return Ok(non(format!("Votre arrêt est trop court : ses {} premiers jours ne sont pas payés.", j.carence.jours_a_ecrire()), Vec::new(), attend, calcul));
    }
    let mut sous = Vec::new();
    let montant = match &x.gain {
        Ok(droit::maladie::GainDeMaladie { indemnite: Some((brute, nette)), .. }) => {
            sous.push(format!("{} net", euros(*nette)));
            Some(*brute)
        }
        Ok(_) => {
            attend.push(VERIFIER_FRANCE_TRAVAIL.to_string());
            None
        }
        Err(m) => {
            attend.push(manque_du_gain_dit(m));
            None
        }
    };
    // Ce qui borne les jours se dit sous la reponse, pas seulement dans son « i ».
    match j.borne {
        Some(BorneDesJours::SansLaLongue { mois }) => sous.push(format!("après {} d'arrêt, il faut remplir une des conditions de l'année : les jours d'après ne se comptent pas", mois)),
        Some(BorneDesJours::AuPlus { jours, sur }) => sous.push(format!("au plus {} d'indemnités sur {}, tous arrêts compris", jours, sur)),
        None => {}
    }
    if arret.nature == NatureDeLaPeriode::ArretPendantUnContrat {
        sous.push("c'est le montant d'une maladie ; un accident du travail est mieux indemnisé, et dès le lendemain".to_string());
    }
    Ok(IndemniteDite { droit: Ok((montant, j.payes.to_string())), sous, attend, calcul, textes })
}

/// L'INDEMNITE D'UN CONGE MATERNITE commence `conge` (`droit::maternite`) : le calcul, une ligne par etape, et ce que la
/// reponse en dit.
fn maternite_dite(conge: &Jour, lignes: &[Declare], periodes: &[droit::cumul::PeriodeIndemnisee], jft: Option<Jours>) -> R<IndemniteDite> {
    const AVANT: &str = "le congé";
    let x = droit::maternite::indemnite(conge, lignes, periodes, jft)?;
    let jours = dit(x.duree);
    let mut calcul = conditions_du_calcul(&x.conditions, AVANT);
    let mut attend = Vec::new();
    calcul.push(format!("Il faut aussi {} d'affiliation à la Sécurité sociale à la date prévue de l'accouchement : vos paies ne le disent pas.", x.affiliation));
    if let Ok(g) = &x.gain {
        let bruts: Montant = g.paies.iter().map(|p| p.brut).sum();
        calcul.push(format!(
            "Vos paies du {} au {} : {} paie{}, {} brut ; chacune compte au plus le plafond de la Sécurité sociale, {} par mois : {}.",
            g.reference.debut().jj_mm_aaaa(),
            g.reference.fin().jj_mm_aaaa(),
            g.paies.len(),
            if g.paies.len() > 1 { "s" } else { "" },
            euros(bruts),
            euros(g.plafond),
            euros(g.total)
        ));
        attend.extend(paies_sans_brut_dites(g.sans_brut));
        calcul.push(format!("Moins {} % de cotisations : {}.", socle::texte::virgule(g.abattement), euros(g.diminue)));
        calcul.extend(diviseur_dit(&g.jours, g.par_jour));
        calcul.push(format!(
            "Au plus {} par jour : {} plafonds mensuels, moins {} %, sur {} jours.",
            euros(g.maximum),
            g.plafonds_du_maximum,
            socle::texte::virgule(g.abattement),
            dit(g.jours.annee)
        ));
        // Un minimum nul (aucun salaire dans le trimestre qu'il regarde) ne dit rien.
        match &g.minimum {
            Some(m) if m.retenu.est_nul() => {}
            Some(m) => calcul.push(format!(
                "Au moins {} par jour : 1/{} du minimum annuel de la pension d'invalidité ({} par mois), sans dépasser votre salaire moyen par jour du {} au {} ({}) ; plus avec trois enfants ou plus à charge.",
                euros(m.retenu),
                dit(m.sur),
                euros(m.pension_mensuelle),
                m.trimestre.debut().jj_mm_aaaa(),
                m.trimestre.fin().jj_mm_aaaa(),
                euros(m.moyen_du_trimestre)
            )),
            None => calcul.push("Le minimum ne se compte pas : celui de la pension d'invalidité de cette date manque.".to_string()),
        }
        calcul.push(CONGES_DE_LA_CAISSE.to_string());
    }
    calcul.push(format!("{} jours : {} semaines, pour un premier ou un deuxième enfant ; plus pour des jumeaux, un troisième enfant ou une grossesse pathologique.", jours, x.semaines));
    let textes = droit::maternite::textes()?;
    if x.ouvre().is_none() {
        calcul.push(format!("Les conditions se regardent aussi au début du {} mois avant la date prévue de l'accouchement.", x.examen));
        return Ok(IndemniteDite { droit: Err("D'après vos paies, vous n'y avez pas encore droit.".to_string()), sous: vec![ce_qui_manque_au_droit(&x.conditions, AVANT)], attend, calcul, textes });
    }
    let montant = match &x.gain {
        Ok(droit::maternite::GainJournalier { indemnite: Some(ij), .. }) => Some(*ij),
        Ok(_) => {
            attend.push(VERIFIER_FRANCE_TRAVAIL.to_string());
            None
        }
        Err(m) => {
            attend.push(manque_du_gain_dit(m));
            None
        }
    };
    Ok(IndemniteDite { droit: Ok((montant, format!("{} jours", jours))), sous: Vec::new(), attend, calcul, textes })
}

/// LES ANNEXES DES PAIES D'UNE PERSONNE (annexes VIII et X, art. 65 §9 ; voir le module) : l'annexe de base, celle que
/// ses paies disent quand elles n'en disent qu'une (`base`) ; dans les 12 mois, les heures de chaque annexe, chaque paie
/// sous la sienne ou celle de base (`viii`, `x` ; une paie dont l'annexe ne se dit pas ne compte pas, elle se demande :
/// `PaieComptee::annexe_a_demander`) ; d'ou chaque annexe se lit, paie par paie (`sources`).
/// Les heures d'une paie sont celles de son activite : ses cachets a 12 heures et ses heures, sans l'enseignement ni la
/// formation, que les annexes assimilent a du travail sans en faire l'activite d'une annexe (art. 3 §1 ; INFERENCE :
/// l'art. 65 §9 compare « les activités », la circulaire 2018-04 des heures de travail, exemple 7).
struct AnnexesDesPaies {
    base: Option<AnnexeChomage>,
    viii: Heures,
    x: Heures,
    sources: Vec<String>,
}

/// L'ANNEXE QUI S'APPLIQUE : celle qui a le plus d'heures (`Une`) ; autant d'heures dans l'une que dans l'autre
/// (`Egales` : le texte ne dit que « la plus importante », rien ne se devine).
#[derive(Clone, Copy)]
enum AnnexeAppliquee {
    Une(AnnexeChomage),
    Egales,
}

impl AnnexesDesPaies {
    /// L'annexe qui s'applique.
    fn appliquee(&self) -> AnnexeAppliquee {
        if self.viii > self.x {
            AnnexeAppliquee::Une(AnnexeChomage::Viii)
        } else if self.x > self.viii {
            AnnexeAppliquee::Une(AnnexeChomage::X)
        } else {
            AnnexeAppliquee::Egales
        }
    }

    /// Les heures de l'annexe `a`.
    fn heures(&self, a: AnnexeChomage) -> Heures {
        match a {
            AnnexeChomage::Viii => self.viii,
            AnnexeChomage::X => self.x,
        }
    }

    /// Ce que le detail en dit : les heures de chaque annexe, celle qui s'applique et pourquoi, et d'ou chaque annexe se
    /// lit.
    fn dites(&self) -> Vec<String> {
        let mut out = Vec::new();
        let heures = [format!("annexe 8 (technicien) : {} h", dit(self.viii)), format!("annexe 10 (artiste) : {} h", dit(self.x))];
        out.push(format!("{}.", majuscule(&heures.join(" ; "))));
        out.push(self.pourquoi());
        out.extend(self.sources.iter().cloned());
        out
    }

    /// Celle qui s'applique, et pourquoi.
    fn pourquoi(&self) -> String {
        match self.appliquee() {
            AnnexeAppliquee::Une(a) => format!("C'est l'{} qui s'applique, celle qui a le plus d'heures.", annexe_en_petit(a)),
            AnnexeAppliquee::Egales => "Les deux annexes ont autant d'heures : le texte applique celle « ayant permis de constater l'affiliation la plus importante » et ne dit rien d'une égalité ; l'allocation ne s'estime pas.".to_string(),
        }
    }
}

/// Ce que rend `droits-des-pieces` : sa phrase, et l'ecran, bloc par bloc dans l'ordre ou il se lit (`BlocDesDroits`).
#[derive(Debug, Serialize)]
struct DroitsDesPieces {
    phrase: Phrase,
    ecran: Vec<BlocDesDroits>,
}

/// UN BLOC DE L'ECRAN DES DROITS, dans l'ordre que la route lui donne (`ecran`) : une case de la charge ; la reponse
/// (les heures, l'allocation, ou l'indemnite) ; l'arret dont on cherche l'indemnite ; l'allocation visee ; l'annee de chomage ; le tableau des paies, ou les lignes prevues se
/// saisissent ; le depot des pieces ; les pieces deposees, une ligne chacune ; ce qui est lu de chaque piece ;
/// « Avancé », replie, qui en range plusieurs.
#[derive(Debug, Serialize)]
#[serde(tag = "est", rename_all = "snake_case")]
enum BlocDesDroits {
    Case(crate::fiches::CaseDeLaFiche<&'static str>),
    Reponse(ReponseDite),
    Visee(ViseeDite),
    Annee(Box<AnneeDite>),
    Cout(Box<CoutDuTravailDit>),
    Arret(ArretDit),
    Paies(PaiesDites),
    Depot(DepotDit),
    Pieces(PiecesDites),
    LuDesPieces(LuDesPieces),
    Avance(AvanceDit),
}

/// LE TABLEAU DES PAIES : une ligne par paie, les lignes prevues s'y saisissant (`TableauRendu::saisie`), la case des
/// lignes prevues (son libelle, son sens, ses parties et leurs formes, ses rangees ; ce qui ne compte pas faute de sa
/// nature), celle des paies dites par vous, et, pour qui compte ses heures, la date anniversaire et les arrets
/// et conges, sous la ligne a saisir (la maquette de Leandre, 04/12/2026).
#[derive(Debug, Serialize)]
struct PaiesDites {
    tableau: TableauRendu,
    lignes: crate::fiches::CaseDeLaFiche<&'static str>,
    /// La case des paies dites par vous (`corrections`), dont les rangees se saisissent dans le tableau : toujours, pour
    /// que ce qui y est dit se garde pendant qu'une paie ne se lit pas encore.
    corrections: crate::fiches::CaseDeLaFiche<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    anniversaire: Option<crate::fiches::CaseDeLaFiche<&'static str>>,
    /// La case des arrets et conges (`periodes`), sous le tableau (la maquette de Léandre, 04/12/2026, ticket #727) : ses
    /// rangees s'ajoutent et se retirent ; et ce que compte chacune, dans l'ordre de la charge (vide sans calcul).
    #[serde(skip_serializing_if = "Option::is_none")]
    periodes: Option<crate::fiches::CaseDeLaFiche<&'static str>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    periodes_dit: Vec<String>,
    /// Ce qui se dit sous chaque ligne prevue envoyee, dans l'ordre de la charge (vide : rien) : ce qui lui manque pour
    /// compter, ou ce qu'il faut mettre dans une case qui ne se lit pas (`Ecartees`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    sous_les_lignes: Vec<String>,
    /// Les fins tapees sans annee dans les lignes prevues et les paies dites par vous, completees (`DateCompletee`) :
    /// chaque case les montre entieres.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    completees: Vec<DateCompletee>,
}

/// « AVANCÉ », replie en bas de l'ecran (Leandre, 04/12/2026 : rien de cela hors d'« Avancé ») : son libelle et
/// ses blocs, dans l'ordre.
#[derive(Debug, Serialize)]
struct AvanceDit {
    libelle: &'static str,
    blocs: Vec<BlocDesDroits>,
}

/// Le libelle d'« Avancé ».
const AVANCE: &str = "Avancé";

/// « REMPLIR À LA MAIN » une paie d'une piece a qui manque une valeur : le bouton, la case des paies dites par vous et
/// le rang de sa rangee quand elle y est deja, la rangee qu'il y pose (remplie de ce que les pieces disent), ce que les
/// autres pieces en disent (l'employeur, la fin, la nature), les parties qui se saisissent, et les deux boutons. La
/// paie s'enregistre dans la case des corrections, comme « Modifier » dans ses paies : un seul chemin.
#[derive(Debug, Clone, Serialize)]
struct RemplirALaMain {
    libelle: &'static str,
    case: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    rang: Option<usize>,
    valeur: socle::ecriture::ValeurDeCase,
    dit: String,
    parties: &'static [&'static str],
    enregistrer: &'static str,
    annuler: &'static str,
}

/// Le geste « Remplir à la main » de la paie `p` (`p.a_corriger` : ce qui s'en lit) ; sa nature, telle que ses paies la
/// disent (`base`) ; le rang de sa rangee, tel qu'il a ete envoye (`rangs` : celui de chaque correction lue).
fn remplir_a_la_main(p: &PaieComptee, base: Option<AnnexeChomage>, rangs: &[usize]) -> R<RemplirALaMain> {
    let defaut = || socle::echec::erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("La paie {} ne s'écrit pas."), p.id));
    let a = p.a_corriger.as_ref().ok_or_else(defaut)?;
    let valeur = socle::ecriture::ValeurDeCase::de(&a.lue).ok_or_else(defaut)?;
    // L'employeur quand il se lit, la fin, la nature.
    let dit: Vec<String> = p.employeur.clone().into_iter().chain([format!("fin le {}", p.fin.jj_mm_aaaa()), p.nature_dite(base)]).collect();
    Ok(RemplirALaMain {
        libelle: "Remplir à la main",
        case: cle!(ChargeDroitsDesPieces, corrections),
        rang: a.correction.map(|r| rangs[r]),
        valeur,
        dit: dit.join(" · "),
        parties: &["cachets", "heures", "brut"],
        enregistrer: "Enregistrer",
        annuler: "Annuler",
    })
}

/// Ce qu'il y a a faire d'une piece dont une paie ne compte pas : la phrase, et « Remplir à la main » quand ce sont ses
/// compteurs qui manquent.
#[derive(Debug)]
struct AFaireDUnePiece {
    phrase: String,
    remplir: Option<RemplirALaMain>,
}

/// LE DEPOT DES PIECES : le dossier ou elles se posent (`mes-pieces/`), son libelle et ce qu'on y fait.
#[derive(Debug, Serialize)]
struct DepotDit {
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    dossier: PathBuf,
    libelle: &'static str,
    aide: &'static str,
}

/// LES PIECES DEPOSEES, une ligne par fichier pose (la maquette de Leandre, 04/12/2026), le bouton qui en retire une,
/// et, quand aucune n'a rien a faire, ce que dit la liste repliee.
#[derive(Debug, Serialize)]
struct PiecesDites {
    titre: &'static str,
    pieces: Vec<PieceDite>,
    retirer: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    replie: Option<ListeRepliee>,
}

/// La liste des pieces, repliee : sa marque (lue quand toutes le sont, non prise quand une ne compte pas), ce qu'elle
/// compte, et le bouton qui l'ouvre.
#[derive(Debug, Serialize)]
struct ListeRepliee {
    marque: MarqueDUnePiece,
    resume: String,
    voir: &'static str,
}

/// LA MARQUE D'UNE PIECE : lue (✓), quelque chose a faire (!), ou non prise en compte (–).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum MarqueDUnePiece {
    Lue,
    AFaire,
    NonPrise,
}

/// UNE PIECE DEPOSEE, en une ligne : le fichier pose (son nom dans `mes-pieces/`), sa marque, sa phrase courte, « Remplir
/// à la main » pour chaque paie a qui manque un compteur, et, pour une image (un PDF scanne, une photo), son nombre de
/// pages, dont les mots reconnus se lisent dans la charge (`lu_sur_image`).
///
/// Pièce déposée sur l'écran des droits d'un intermittent, en une ligne : le fichier posé dans `mes-pieces/`, sa marque
/// : lue, à faire, non prise, sa phrase, « Remplir à la main ») ; la liste des pièces, et ce qu'elle dit repliée ; ce
/// que la route lit de chaque pièce, sous « Avancé » ; ce qu'est une pièce, tel que le tri et la lecture l'ont reconnu
/// ; ce qu'il y a à faire d'une pièce dont une paie ne compte pas ; ce que dit chaque fichier se range sous lui
/// (`DitDesPieces`, `CeQuiSeDitDUnFichier` ; `MarqueDUnePiece` ; `PiecesDites` ; `ListeRepliee` ; `LuDesPieces` ;
/// `LuDUnePiece` ; `NatureDUnePiece` ; `AFaireDUnePiece`.
#[derive(Debug, Serialize)]
struct PieceDite {
    fichier: String,
    marque: MarqueDUnePiece,
    phrase: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    remplir: Vec<RemplirALaMain>,
    /// Trop ancienne pour compter : le libelle du bouton qui la fait lire quand meme (son nom s'ajoute a
    /// `compter_quand_meme` de la charge).
    #[serde(skip_serializing_if = "Option::is_none")]
    compter: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sur_image: Option<usize>,
    /// Ses paies sous le minimum de leur convention (un bulletin depose), chacune sa phrase et son lien vers l'article.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    minimums: Vec<MinimumDit>,
}

/// CE QUE LA ROUTE LIT DE CHAQUE PIECE, sous « Avancé » : une phrase par piece lue (sa page, ce qu'elle atteste, ce qui
/// ne compte pas et pourquoi), et ce qui reste a verifier d'une image, chaque valeur avec le bout de l'image ou elle se
/// lit.
#[derive(Debug, Serialize)]
struct LuDesPieces {
    titre: &'static str,
    pieces: Vec<LuDUnePiece>,
}

/// Ce que la route lit d'une piece deposee.
#[derive(Debug, Serialize)]
struct LuDUnePiece {
    fichier: String,
    dit: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    a_verifier: Vec<BoutAVerifier>,
}

/// Le bouton qui retire une piece deposee.
const RETIRER_LA_PIECE: &str = "Retirer";

/// LES PIECES TROP ANCIENNES de la personne `nir` : chaque fichier dont aucune paie ne compte parce qu'elle finit avant la
/// periode des droits (`debut`), ou apres la veille de l'arret (`veille`), avec la fin de la plus recente. Une paie de la piece compte quand une paie comptee qui
/// finit dans la periode croise ses dates : la sienne, sa fin corrigee comprise, ou le contrat retenu au guichet
/// pour son engagement (`retenues`). Une piece lue sur une image dont une valeur reste a verifier n'en est pas :
/// sa date peut etre mal lue (`pieces_dites`).
fn trop_anciennes(attestees: &[Attestee], nir: &Nir, comptees: &[PaieComptee], debut: Jour, veille: Option<Jour>) -> BTreeMap<String, Jour> {
    let dans_la_periode: Vec<&PaieComptee> = comptees.iter().filter(|p| p.prevue.is_none() && p.fin >= debut && veille.is_none_or(|j| p.fin <= j)).collect();
    let compte = |a: &Attestee| dans_la_periode.iter().any(|p| p.id == a.piece || p.debut.is_some_and(|d| d <= a.periode.fin() && a.periode.debut() <= p.fin));
    let mut par_fichier: BTreeMap<String, Option<Jour>> = BTreeMap::new();
    for a in attestees.iter().filter(|a| a.nir == *nir) {
        let fin = match (compte(a), comptees.iter().find(|p| p.id == a.piece)) {
            (true, _) => None,
            (false, Some(p)) => Some(p.fin),
            (false, None) => Some(a.periode.fin()),
        };
        let la = par_fichier.entry(a.fichier.clone()).or_insert(fin);
        *la = la.zip(fin).map(|(x, y)| x.max(y));
    }
    par_fichier.into_iter().filter_map(|(fichier, fin)| fin.map(|f| (fichier, f))).collect()
}

/// UNE PIECE ECARTEE AU GUICHET, en une phrase (Léandre, 05/12/2026 : « Écarté, car un bulletin correspond déjà à
/// l'engagement ») : elle est lue, et ne compte pas ; ce qui atteste deja l'engagement se nomme.
fn ecartee_dite(nature: Option<NatureDUnePiece>, par: DejaAtteste) -> String {
    let ecartee = match nature {
        Some(NatureDUnePiece::Bulletin | NatureDUnePiece::Image | NatureDUnePiece::Certificat | NatureDUnePiece::Contrat) => "Écarté",
        _ => "Écartée",
    };
    let deja = match par {
        DejaAtteste::Piece(Attestation::Bulletin) => "un bulletin",
        DejaAtteste::Piece(Attestation::Aem) => "une AEM",
        DejaAtteste::Piece(Attestation::Certificat) => "un certificat Congés Spectacles",
        DejaAtteste::Contrat => "un contrat",
    };
    format!("{} : {} correspond déjà à cet engagement.", ecartee, deja)
}

/// LES PIECES DEPOSEES, une ligne chacune (`PieceDite`), et ce qui en est lu (`LuDesPieces`) ; `a_faire` : ce qu'il y a
/// a faire des pieces dont une paie ne compte pas (`droits_d_une_personne`) ; `attestees` : les paies que les pieces
/// attestent. Une piece :
/// - dont une paie ne compte pas : ce qu'il y a a faire ;
/// - qui atteste une paie : lue, et ce qu'elle est (« Bulletin lu · <employeur> ») ;
/// - copie exacte d'une autre : non prise ;
/// - lue, dont chaque paie a son engagement deja la (`Guichet::ecartees`), ou dont rien ne se lit que des dates qu'un
///   engagement retenu d'une autre piece chevauche, chez son employeur verifie : ecartee, et ce qui atteste
///   deja l'engagement (`ecartee_dite`) ; ce qui s'y lit a verifier ne se demande pas ;
/// - un PDF fait avant le premier jour qu'une paie doit atteindre pour compter : non pris, trop ancien, avec son jour ;
/// - dont aucune paie ne compte parce qu'elle finit avant la periode des droits (`trop_anciennes`) : non prise, trop
///   ancienne, avec la fin de sa paie la plus recente ;
/// - une image qui ne se lit pas : sa paie se saisit ;
/// - que rien ne reconnait : non prise (ni bulletin, ni AEM, ni certificat Congés Spectacles) ;
/// - reconnue mais qui n'atteste rien : ce qu'en dit sa premiere phrase.
fn pieces_dites(
    pieces: DitDesPieces,
    attestees: &[Attestee],
    mut a_faire: BTreeMap<String, Vec<AFaireDUnePiece>>,
    mut trop_anciennes: BTreeMap<String, Jour>,
    guichet: &Guichet,
    au: Jour,
) -> (Option<PiecesDites>, Option<LuDesPieces>) {
    let mut lignes = Vec::new();
    let mut lu = Vec::new();
    // DE LA PLUS RECENTE A LA PLUS ANCIENNE (Léandre, 05/12/2026 : « est-ce qu'on pourrait pas les trier par date
    // décroissante ? »), par la fin de la paie la plus recente que la piece dit (ce qu'elle atteste, les dates de ses
    // pages qui ne comptent pas), sinon par le jour ou le PDF dit avoir ete fait (`fait_le`) ; une piece dont aucune date
    // ne se lit vient apres ; a egalite, par le nom.
    let mut fichiers: Vec<(String, CeQuiSeDitDUnFichier)> = pieces.fichiers.into_iter().collect();
    fichiers.sort_by_cached_key(|(fichier, f)| {
        let dite = attestees.iter().filter(|a| a.fichier == *fichier).map(|a| a.periode.fin()).chain(f.dates.iter().map(Periode::fin)).max();
        (std::cmp::Reverse(dite.or(f.fait_le)), fichier.clone())
    });
    for (fichier, f) in fichiers {
        let siennes: Vec<&Attestee> = attestees.iter().filter(|a| a.fichier == fichier).collect();
        // Apres le jour du calcul, elle ne compte pas, quoi qu'il y ait a verifier.
        let apres = trop_anciennes.get(&fichier).is_some_and(|fin| *fin > au);
        let paie_trop_ancienne = trop_anciennes.remove(&fichier).filter(|_| apres || f.a_verifier.is_empty());
        let employeurs: Vec<String> = f.employeurs.iter().cloned().collect();
        let chez = match employeurs.is_empty() {
            true => String::new(),
            false => format!(" · {}", employeurs.join(", ")),
        };
        let ecartee = match guichet.ecartees.get(&fichier) {
            Some(par) => Some(*par),
            None if siennes.is_empty() => guichet
                .retenues
                .iter()
                .find(|(de, periode, cle, _)| *de != fichier && f.dates.iter().any(|d| periode.croise(d).is_some()) && f.chez.contains(cle))
                .map(|(_, _, _, par)| *par),
            None => None,
        };
        // Ecartee, ou apres le jour du calcul, elle n'a rien a verifier.
        let a_verifier: Vec<BoutAVerifier> = match (ecartee, apres) {
            (None, false) => f.a_verifier,
            _ => Vec::new(),
        };
        // Ce que la ligne dit toujours (une archive rangee dedans qui ne s'ouvre pas) vient avec ce qu'il y a a faire.
        if !f.a_faire.is_empty() {
            a_faire.entry(fichier.clone()).or_default().extend(f.a_faire.iter().map(|p| AFaireDUnePiece { phrase: p.clone(), remplir: None }));
        }
        // Le bouton qui la fait compter quand meme (`compter_quand_meme`) : trop ancienne, elle se lit ; ecartee, elle passe
        // avant ce qui atteste son engagement (`retenues`). Une piece dont rien ne se lit que des dates n'a rien a compter.
        let mut compter = f.trop_ancienne.map(|_| COMPTER_QUAND_MEME);
        let (marque, phrase, remplir) = match (a_faire.remove(&fichier), f.trop_ancienne, paie_trop_ancienne, ecartee) {
            (Some(faits), _, _, _) => {
                let phrase = faits.iter().map(|x| x.phrase.as_str()).collect::<Vec<_>>().join(" ");
                (MarqueDUnePiece::AFaire, phrase, faits.into_iter().filter_map(|x| x.remplir).collect())
            }
            // Trop ancienne pour compter, elle ne se lit pas sur son image : elle n'atteste rien.
            (None, Some(j), _, _) => (MarqueDUnePiece::NonPrise, trop_ancienne_dite(j), Vec::new()),
            // Chacune de ses paies finit avant la periode des droits, ou apres le jour du calcul : aucune ne compte.
            (None, None, Some(fin), _) => match fin > au {
                true => (MarqueDUnePiece::NonPrise, format!("Après le {} : ne compte pas.", au.jj_mm_aaaa()), Vec::new()),
                false => (MarqueDUnePiece::NonPrise, paie_trop_ancienne_dite(fin), Vec::new()),
            },
            // Son engagement est deja la : elle est lue, et ecartee.
            (None, None, None, Some(par)) => {
                if guichet.ecartees.contains_key(&fichier) {
                    compter = Some(COMPTER_QUAND_MEME);
                }
                (MarqueDUnePiece::NonPrise, ecartee_dite(f.nature, par), Vec::new())
            }
            (None, None, None, None) => {
                let (marque, phrase) = match (f.nature, siennes.is_empty()) {
                    (Some(NatureDUnePiece::Image), false) if a_verifier.is_empty() => (MarqueDUnePiece::Lue, format!("Bulletin lu sur une image{}", chez)),
                    (Some(NatureDUnePiece::Image), false) => (MarqueDUnePiece::AFaire, format!("Bulletin lu sur une image{} : à vérifier (« Modifier » dans vos paies)", chez)),
                    (Some(NatureDUnePiece::AemSurImage), false) if a_verifier.is_empty() => (MarqueDUnePiece::Lue, format!("AEM lue sur une image{}", chez)),
                    (Some(NatureDUnePiece::AemSurImage), false) => (MarqueDUnePiece::AFaire, format!("AEM lue sur une image{} : à vérifier (« Modifier » dans vos paies)", chez)),
                    (Some(NatureDUnePiece::Certificat), false) => (MarqueDUnePiece::Lue, "Certificat Congés Spectacles lu".to_string()),
                    (Some(NatureDUnePiece::Aem), false) => (MarqueDUnePiece::Lue, format!("AEM lue{}", chez)),
                    (Some(NatureDUnePiece::Aer), false) => (MarqueDUnePiece::Lue, format!("AER lue{}", chez)),
                    (Some(NatureDUnePiece::Guso), false) => (MarqueDUnePiece::Lue, format!("Feuillet GUSO lu{}", chez)),
                    (Some(NatureDUnePiece::Contrat), false) => (MarqueDUnePiece::Lue, format!("Contrat lu{}", chez)),
                    (Some(NatureDUnePiece::Archive), false) => (MarqueDUnePiece::Lue, "Archive lue".to_string()),
                    (_, false) => (MarqueDUnePiece::Lue, format!("Bulletin lu{}", chez)),
                    (Some(NatureDUnePiece::Copie), true) => (MarqueDUnePiece::NonPrise, "Ne compte pas : la même pièce est déjà là.".to_string()),
                    (Some(NatureDUnePiece::Image), true) => (MarqueDUnePiece::AFaire, "Cette image ne se lit pas : ajoutez sa paie en bas de vos paies.".to_string()),
                    (None, true) => match f.dit.first() {
                        Some(d) => (MarqueDUnePiece::NonPrise, d.clone()),
                        None => (MarqueDUnePiece::NonPrise, PIECE_INCONNUE.to_string()),
                    },
                    (Some(_), true) => match f.dit.first() {
                        Some(d) => (MarqueDUnePiece::AFaire, d.clone()),
                        None => (MarqueDUnePiece::NonPrise, "Ne compte pas.".to_string()),
                    },
                };
                (marque, phrase, Vec::new())
            }
        };
        if !f.dit.is_empty() || !a_verifier.is_empty() {
            lu.push(LuDUnePiece { fichier: fichier.clone(), dit: f.dit, a_verifier });
        }
        lignes.push(PieceDite { fichier, marque, phrase, remplir, compter, sur_image: f.sur_image, minimums: f.minimums });
    }
    if lignes.is_empty() {
        return (None, None);
    }
    // Rien a faire, et aucune paie sous le minimum de sa convention : la liste se replie, et dit ce qu'elle compte.
    let replie = lignes.iter().all(|l| l.marque != MarqueDUnePiece::AFaire && l.minimums.is_empty()).then(|| {
        let lues = lignes.iter().filter(|l| l.marque == MarqueDUnePiece::Lue).count();
        let non_prises = lignes.len() - lues;
        let mut resume = match lues {
            1 => "1 pièce lue".to_string(),
            n => format!("{} pièces lues", n),
        };
        match non_prises {
            0 => {}
            1 => resume.push_str(", 1 non prise en compte"),
            n => resume.push_str(&format!(", {} non prises en compte", n)),
        }
        let marque = if non_prises == 0 { MarqueDUnePiece::Lue } else { MarqueDUnePiece::NonPrise };
        ListeRepliee { marque, resume, voir: "voir la liste" }
    });
    let lu = (!lu.is_empty()).then_some(LuDesPieces { titre: "Ce que dit chaque pièce", pieces: lu });
    (Some(PiecesDites { titre: "Vos pièces", pieces: lignes, retirer: RETIRER_LA_PIECE, replie }), lu)
}

/// La phrase `phrase`, sa premiere lettre en minuscule (« AEM », « DSN » restent tels quels).
fn minuscule(phrase: &str) -> String {
    let mut c = phrase.chars();
    match (c.next(), c.clone().next()) {
        (Some(p), Some(s)) if !s.is_uppercase() => p.to_lowercase().chain(c).collect(),
        _ => phrase.to_string(),
    }
}

impl Dite for DroitsDesPieces {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

/// Le nom d'une annexe, tel que la route le dit.
fn annexe_dite(annexe: AnnexeChomage) -> &'static str {
    match annexe {
        AnnexeChomage::Viii => "Technicien (annexe 8)",
        AnnexeChomage::X => "Artiste (annexe 10)",
    }
}

/// LES DROITS D'UN INTERMITTENT DEPUIS SES PIECES (voir le module).
fn droits_des_pieces(inst: &Path, ecartees: Ecartees) -> R<DroitsDesPieces> {
    let c = &ecartees.lue;
    let dossier = inst.join(MES_PIECES.texte());
    if !dossier.exists() {
        std::fs::create_dir_all(&dossier).map_err(|e| socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque))?;
    }
    let travail = crate::import::dossier_de_travail();
    let aujourdhui = c.jour_du_calcul()?;
    let lu = lire_le_dossier(inst, &dossier, &travail, c, &ecartees.corrections, aujourdhui);
    if travail.exists() {
        std::fs::remove_dir_all(&travail).map_err(|e| socle::echec::du_disque(&travail, &e).reclasser(Classe::Disque))?;
    }
    let DossierDesPieces { attestees, pieces, non_comparees, lignes_lues } = lu?;
    noter_les_minimums_non_compares(inst, &BULLETINS_DEPOSES, &non_comparees);
    noter_les_lignes_des_bulletins(inst, &attestees, lignes_lues);
    // Les personnes des pieces, par leur NIR, chacune son nom tel qu'une piece l'imprime.
    let mut personnes: BTreeMap<Nir, Option<String>> = BTreeMap::new();
    for a in &attestees {
        let n = personnes.entry(a.nir.clone()).or_insert(None);
        if n.is_none() {
            n.clone_from(&a.nom);
        }
    }
    let nom_de = |nir: &Nir| match personnes.get(nir).cloned().flatten() {
        Some(n) => n,
        None => format!("NIR {}", &**nir),
    };
    // Une personne que la charge choisit et qu'aucune piece ne porte plus (ses bulletins retires) ne compte pas, et se
    // dit, sous sa case : les autres et les lignes seules se comptent comme sans choix, et sa case reste pour qu'on la
    // vide.
    let mut sous_la_personne: Vec<String> = Vec::new();
    let choisie: Option<Nir> = match (c.personne.as_ref().filter(|n| personnes.contains_key(*n)), personnes.len()) {
        (Some(n), _) => Some(n.clone()),
        (None, 1) => personnes.keys().next().cloned(),
        (None, _) => None,
    };
    if let Some(n) = c.personne.as_ref().filter(|n| !personnes.contains_key(*n)) {
        sous_la_personne.push(format!("Aucune pièce ne porte le numéro de sécurité sociale {} choisi dans « Personne » : ce choix ne compte pas.", &**n));
    }
    let offerts = (personnes.len() > 1 || c.personne.is_some()).then(|| personnes.keys().map(|k| crate::ouverture::Choix::de(&**k, nom_de(k))).collect());
    // Sans piece qui porte une personne, les lignes prevues se comptent seules.
    let lignes_seules = personnes.is_empty() && !ecartees.lignes.is_empty();
    // Le nom ne se dit que quand les pieces portent plusieurs personnes : il dit laquelle est choisie.
    // Un jour du calcul tape mais illisible n'est pas vide : rien ne se calcule tant qu'il ne se relit pas (AGENTS, « Vide et
    // illisible »).
    let au_illisible = ecartees.cases.contains_key(cle!(ChargeDroitsDesPieces, au));
    let calcul = match &choisie {
        _ if au_illisible => None,
        Some(nir) => Some(droits_d_une_personne(&attestees, Some(nir), (personnes.len() > 1).then(|| nom_de(nir)), &ecartees)?),
        None if lignes_seules => Some(droits_d_une_personne(&attestees, None, None, &ecartees)?),
        None => None,
    };
    let (reponse, calcul) = match calcul {
        Some((r, x)) => (r, Some(x)),
        None => (reponse_sans_calcul(&ecartees, personnes.len(), au_illisible)?, None),
    };
    // La phrase de la route : la reponse, en une ligne, dans l'ordre ou la page la montre.
    let dite: Vec<&str> = [Some(&reponse.heures), reponse.allocation.as_ref(), reponse.sous.as_ref(), reponse.attend.as_ref()].into_iter().flatten().map(|p| p.trim_end_matches('.')).collect();
    let phrase = match &reponse.nom {
        Some(nom) => socle::phrase!("{} : {}.", nom, dite.join(". ")),
        None => socle::phrase!("{}.", dite.join(". ")),
    };
    let ecran = ecran(&ecartees, offerts.map(|o| (o, sous_la_personne)), reponse, calcul, personnes.is_empty(), dossier, pieces, &attestees)?;
    Ok(DroitsDesPieces { phrase, ecran })
}

/// Le plafond de la Securite sociale de l'annee `an`, tel que le bareme livre le porte a son 1er janvier.
fn pss(an: Annee) -> R<droit::plafond::Pss> {
    match droit::contexte::socle_livre_au(&an.premier_jour())? {
        Ok(socle) => Ok(socle.plafond_securite_sociale.pss()),
        Err(_) => Err(socle::refus!("le plafond de la Sécurité sociale de {} manque", an)),
    }
}


/// LE PLAFOND D'UNE PAIE (`droit::plafond`) : celui que le bulletin imprime ; sinon celui que le moteur calcule, pour un
/// artiste (`artiste`, l'annexe X) ou un technicien ; ou la raison pour laquelle il ne se connait pas. Un artiste engage
/// moins de cinq jours a le plafond de ses journees de travail (arrete du 24/01/1975, art. 3, al. 2) : la piece ne les
/// date pas, sauf un contrat d'un seul jour.
fn plafond_de(s: &SourceDuPlafond, artiste: bool) -> Result<Montant, PlafondInconnu> {
    use droit::plafond::{duree_courte, engagement_court, plafond_de_la_periode, plafond_urssaf, JoursSansRemuneration};
    let inconnu = |raison: &str, le_debut_le_dit: bool| PlafondInconnu { raison: raison.to_string(), le_debut_le_dit };
    let illisible = |e: socle::echec::Echec| inconnu(e.phrase.as_ref(), false);
    let (contrat, paie) = match s {
        SourceDuPlafond::Imprime(m) => return Ok(*m),
        SourceDuPlafond::DuContrat { contrat, paie } => (contrat, paie),
        SourceDuPlafond::SansDebut => return Err(inconnu("une ligne prévue ne dit que sa fin", false)),
    };
    let court = match contrat {
        Some(c) => engagement_court(c, artiste).map_err(&illisible)?,
        None if !artiste || !duree_courte(paie.duree()).map_err(&illisible)? => false,
        None => {
            let regles = droit::regles::regles().map_err(&illisible)?;
            let court = regles.plafond_d_un_artiste.engagement.nombre();
            return Err(inconnu(&format!("la pièce ne dit pas la date d'embauche : l'engagement de l'artiste peut être de moins de {}", court), true));
        }
    };
    let r = match (court, contrat) {
        (false, _) => plafond_de_la_periode(paie, &JoursSansRemuneration::aucun(), None, &pss),
        (true, Some(c)) if c.duree() == Duree::UN_JOUR => plafond_urssaf(c, true, &pss, &[c.debut()]),
        (true, _) => {
            let court = droit::regles::regles().map_err(&illisible)?.plafond_d_un_artiste.engagement.nombre();
            return Err(inconnu(&format!("un artiste engagé moins de {} a le plafond de ses journées de travail, que la pièce ne date pas", court), false));
        }
    };
    r.map_err(|e| PlafondInconnu { raison: e.phrase.to_string(), le_debut_le_dit: false })
}

/// LE PLUS BAS PLAFOND QU'UNE PAIE QUI FINIT LE `fin` PEUT AVOIR, par `droit::plafond` : le plafond du mois au prorata
/// d'un jour (un contrat d'un jour, ou un jour paye d'un contrat plus long) ; pour un artiste, aussi celui d'un
/// engagement court d'une journee de travail (douze fois le plafond horaire, arrete du 24/01/1975, art. 3, al. 2) : le
/// plus petit des deux.
fn plafond_le_plus_bas(fin: Jour, artiste: bool) -> Result<Montant, PlafondInconnu> {
    use droit::plafond::{plafond_de_la_periode, plafond_urssaf, JoursSansRemuneration};
    let inconnu = |e: socle::echec::Echec| PlafondInconnu { raison: e.phrase.to_string(), le_debut_le_dit: false };
    let jour = Periode::du_au(fin, fin).map_err(inconnu)?;
    let au_prorata = plafond_de_la_periode(&jour, &JoursSansRemuneration::aucun(), None, &pss).map_err(inconnu)?;
    if !artiste {
        return Ok(au_prorata);
    }
    let court = plafond_urssaf(&jour, true, &pss, &[fin]).map_err(inconnu)?;
    Ok(au_prorata.min(court))
}

/// Ce que la route dit de la personne `nir` (aucune : les lignes prevues seules) : la reponse a ce qu'elle
/// cherche, et ce qui l'accompagne a l'ecran. `nom` : celui qui se dit, quand les pieces portent plusieurs personnes.
fn droits_d_une_personne(attestees: &[Attestee], nir: Option<&Nir>, nom: Option<String>, ecartees: &Ecartees) -> R<(ReponseDite, CalculDesDroits)> {
    let paies = PaiesDUnePersonne::de(attestees, nir, ecartees)?;
    match ecartees.lue.cherchee() {
        CeQuOnCherche::Chomage => chomage_d_une_personne(attestees, nir, nom, ecartees, paies),
        CeQuOnCherche::Maladie => indemnite_d_une_personne(attestees, nir, nom, ecartees, paies),
    }
}

/// LES PAIES D'UNE PERSONNE, celles de ses pieces et les lignes prevues, telles que ses deux calculs les lisent : chacune
/// (`comptees`), et ce qu'elle declare quand il ne lui manque rien (`declarees`, avec son rang dans `comptees`).
struct PaiesDUnePersonne {
    comptees: Vec<PaieComptee>,
    declarees: Vec<(Declare, usize)>,
    guichet: Guichet,
    /// Ce qui se dit sous chaque ligne prevue lue (vide : rien).
    sous_les_lignes: Vec<String>,
    /// Ce qu'il y a a faire d'une paie qui ne compte pas : le fichier de sa piece, et sa fin.
    a_faire: Vec<(String, AFaireDUnePiece, Jour)>,
    /// Ce que les pieces ont d'etrange.
    notes: Vec<String>,
    /// Celle que les compteurs rangent sous son NIR.
    cle: droit::contexte::IdSalarie,
    /// L'annexe de base (`annexe_de_base`).
    base: Option<AnnexeChomage>,
    /// Le jour du calcul de la charge : une paie qui finit apres n'existe pas encore.
    au: Option<Jour>,
}

impl PaiesDUnePersonne {
    fn de(attestees: &[Attestee], nir: Option<&Nir>, ecartees: &Ecartees) -> R<PaiesDUnePersonne> {
        let c = &ecartees.lue;
        let aujourdhui = c.jour_du_calcul()?;
        let mut notes = Vec::new();
        let (mut comptees, guichet) = match nir {
            Some(nir) => retenues(attestees, nir, aujourdhui, c.compter_quand_meme.as_deref(), &mut notes)?,
            None => (Vec::new(), Guichet::default()),
        };
        completees(&mut comptees, Some(&ecartees.corrections), &mut notes)?;
        let mut sous_les_lignes = vec![String::new(); ecartees.lignes.len()];
        comptees.extend(prevues(&ecartees.lignes, &ecartees.rangs_des_lignes, &mut sous_les_lignes)?);
        // PAR DATE DE FIN, les paies lues et les lignes prevues melees : une ligne prevue prend sa place des qu'elle a sa fin
        // (Leandre, 27/11/2026 : « si on choisit le 2 mars, elle va se mettre a l'endroit du 2 mars »).
        comptees.sort_by(|a, b| (a.fin, &a.employeur).cmp(&(b.fin, &b.employeur)));
        // La personne se range sous son NIR (les lignes seules, sous `LIGNES_SEULES`) : une seule, que `position` ne mele a
        // personne.
        let cle = droit::contexte::IdSalarie::lire(match nir {
            Some(n) => &**n,
            None => LIGNES_SEULES,
        })?;
        let mut declarees: Vec<(Declare, usize)> = Vec::new();
        // UNE PAIE QUI MANQUE D'UNE VALEUR ne compte pas, et la ligne de sa piece le dit (`a_faire`), avec le geste qui la
        // fait compter : « Remplir à la main » (`RemplirALaMain`) quand ce sont ses compteurs ; sa nature, elle, se saisit
        // dans ses paies (« Remplir à la main » ne dit que les compteurs). Une ligne prevue declare toujours ce qu'on y
        // saisit : seule sa nature peut lui manquer, et sa rangee le dit (`sous_les_lignes`).
        let mut a_faire_des_paies: Vec<(String, AFaireDUnePiece, Jour)> = Vec::new();
        let base = annexe_de_base(&comptees);
        for (i, p) in comptees.iter().enumerate() {
            if let Some(d) = declaree(p, &cle, base) {
                declarees.push((d, i));
                continue;
            }
            // Une ligne prevue ne manque que de sa nature ; une paie dont la piece ne se retrouve pas, de ce qui lui manque.
            let fichier = match (&p.fichier, p.prevue) {
                (_, Some(k)) => {
                    sous_les_lignes[k] = "Elle ne compte pas : choisissez Artiste ou Technicien dans « Nature ».".to_string();
                    continue;
                }
                (None, None) => {
                    let manque = match p.manque_dit() {
                        Some(m) => m,
                        None => "ne dit pas si elle est d'artiste ou de technicien".to_string(),
                    };
                    notes.push(format!("{} ne compte pas : elle {}.", majuscule(&p.en_mots()), manque));
                    continue;
                }
                (Some(f), None) => f,
            };
            // Ses dates, et son employeur quand il se lit.
            let quelle: Vec<String> = std::iter::once(p.dates()).chain(p.employeur.clone()).collect();
            let quelle = quelle.join(", ");
            let fait = match p.manque_a_remplir() {
                Some(manque) => AFaireDUnePiece { phrase: format!("La paie {} : il manque {}.", quelle, manque), remplir: Some(remplir_a_la_main(p, base, &ecartees.rangs_des_corrections)?) },
                None => AFaireDUnePiece {
                    phrase: format!("La paie {} ne dit pas si elle est d'artiste ou de technicien : elle ne compte pas. Ajoutez-la en bas de vos paies, avec sa nature.", quelle),
                    remplir: None,
                },
            };
            a_faire_des_paies.push((fichier.clone(), fait, p.fin));
        }
        Ok(PaiesDUnePersonne { comptees, declarees, guichet, sous_les_lignes, a_faire: a_faire_des_paies, notes, cle, base, au: c.au })
    }

    /// Ce que les calculs lisent : au jour du calcul, une paie qui finit apres n'existe pas encore, ni pour les heures, ni
    /// pour le butoir, ni pour une indemnite.
    fn lignes(&self) -> Vec<Declare> {
        self.declarees.iter().map(|(d, _)| d.clone()).filter(|d| self.au.is_none_or(|j| d.fin <= j)).collect()
    }

    /// Sous chaque ligne prevue qui ne compte pas, pourquoi : elle finit avant `debut`, le premier jour compte, ou apres le
    /// dernier, la veille de l'arret (`veille`) ou le jour du calcul (le rapport d'essai du 04/12/2026 : une fin en 2020 comptait 0 h sans un mot).
    fn dire_les_lignes_hors_du_compte(&mut self, debut: Jour, veille: Option<Jour>, compte: impl Fn(&Declare) -> bool) {
        let dernier = [self.au, veille].into_iter().flatten().min();
        for (d, i) in &self.declarees {
            let p = &self.comptees[*i];
            if let Some(k) = p.prevue.filter(|_| !compte(d) && p.fin < debut) {
                self.sous_les_lignes[k] = format!("Elle finit avant le {} : elle est trop ancienne pour compter.", debut.jj_mm_aaaa());
            }
            if let (Some(k), Some(j)) = (p.prevue, dernier.filter(|j| p.fin > *j)) {
                self.sous_les_lignes[k] = format!("Après le {} : elle ne compte pas.", j.jj_mm_aaaa());
            }
        }
    }

    /// LES PAIES QUI NE COMPTENT PAS ENCORE se disent en haut, sous la reponse, chacune ailleurs avec ce qu'il y faut :
    /// celles que `regarde` retient par leur fin (une plus ancienne n'y changerait rien), a remplir, ou a qui ne manque que
    /// sa nature.
    fn attendues(&self, regarde: impl Fn(Jour) -> bool) -> Option<String> {
        let (mut a_remplir, mut sans_nature) = (0usize, 0usize);
        for (i, p) in self.comptees.iter().enumerate() {
            if self.declarees.iter().any(|(_, j)| *j == i) || !regarde(p.fin) {
                continue;
            }
            match p.prevue.is_none() && p.manque_a_remplir().is_some() {
                true => a_remplir += 1,
                false => sans_nature += 1,
            }
        }
        match (a_remplir, sans_nature) {
            (0, 0) => None,
            (1, 0) => Some("1 paie n'est pas comptée : remplissez-la.".to_string()),
            (n, 0) => Some(format!("{} paies ne sont pas comptées : remplissez-les.", n)),
            (0, 1) => Some("1 paie n'est pas comptée : elle ne dit pas si elle est d'artiste ou de technicien. Choisissez sa nature dans vos paies.".to_string()),
            (0, n) => Some(format!(
                "{} paies ne sont pas comptées : elles ne disent pas si elles sont d'artiste ou de technicien. Choisissez leur nature dans vos paies.",
                n
            )),
            (a, n) => Some(format!(
                "{} paies ne sont pas comptées : {} à remplir, {} qui ne {} pas si elle{} d'artiste ou de technicien. Remplissez-les et choisissez {} nature dans vos paies.",
                a + n,
                a,
                n,
                if n > 1 { "disent" } else { "dit" },
                if n > 1 { "s sont" } else { " est" },
                if n > 1 { "leur" } else { "sa" }
            )),
        }
    }

    /// CE QUE L'ECRAN REND DE CES PAIES : le tableau de celles que `compte` retient, des lignes prevues, qui s'y saisissent, et
    /// des paies des pieces a qui manque une valeur, qui s'y completent, parmi celles que `regarde` retient par leur fin ; ce
    /// qu'il y a a faire de chaque piece ; les pieces hors des jours qui comptent (`bornes` : le premier ; le
    /// dernier, pour un arret). `visee` : l'allocation visee, et ce qu'elle demande de chaque paie.
    #[allow(clippy::too_many_arguments)]
    fn rendues(
        self,
        attestees: &[Attestee],
        nir: Option<&Nir>,
        ecartees: &Ecartees,
        bornes: (Option<Jour>, Option<Jour>),
        compte: impl Fn(&Declare) -> bool,
        regarde: impl Fn(Jour) -> bool,
        visee: Option<(Montant, &BTreeMap<String, Montant>)>,
        periodes_dit: Vec<String>,
        chomage: Option<AvanceDuChomage>,
    ) -> R<CalculDesDroits> {
        let PaiesDUnePersonne { comptees, declarees, guichet, sous_les_lignes, a_faire: des_paies, base, .. } = self;
        let mut a_faire: BTreeMap<String, Vec<AFaireDUnePiece>> = BTreeMap::new();
        for (fichier, fait, fin) in des_paies {
            if regarde(fin) {
                a_faire.entry(fichier).or_default().push(fait);
            }
        }
        // Le tableau ne montre que ce qui compte (Léandre, 27/11/2026 : « Si elle ne compte pas, elle n'a pas à être
        // affichée »).
        let comptent = |i: usize| declarees.iter().any(|(d, j)| *j == i && compte(d));
        let a_completer = |i: usize| !declarees.iter().any(|(_, j)| *j == i) && regarde(comptees[i].fin);
        let du_tableau: Vec<&PaieComptee> =
            comptees.iter().enumerate().filter(|(i, p)| p.prevue.is_some() || comptent(*i) || (p.a_corriger.is_some() && a_completer(*i))).map(|(_, p)| p).collect();
        let paies = tableau_des_paies(&du_tableau, &ecartees.lignes, base, visee, ecartees)?;
        // Les paies des pieces qui se corrigent : les choix de la case des corrections.
        let se_corrigent = || comptees.iter().filter(|p| p.a_corriger.is_some());
        let (debut, veille) = bornes;
        let trop_anciennes = match (nir, debut) {
            (Some(nir), Some(debut)) => trop_anciennes(attestees, nir, &comptees, debut, veille),
            _ => BTreeMap::new(),
        };
        Ok(CalculDesDroits {
            chomage,
            paies,
            a_corriger: se_corrigent().map(|p| crate::ouverture::Choix::de(&p.id, majuscule(&p.en_mots()))).collect(),
            paies_en_mots: se_corrigent().map(|p| (p.id.clone(), p.en_mots())).collect(),
            a_faire,
            sous_les_lignes,
            periodes_dit,
            trop_anciennes,
            veille,
            guichet,
        })
    }
}

/// L'INDEMNITE D'UN ARRET MALADIE OU D'UN CONGE MATERNITE, et les paies d'avant lui, les seules qu'elle regarde
/// (`paies_de_l_arret`) ; rien des heures ni de l'allocation. Sans arret, la reponse dit de le dire ; sans paie d'avant, de
/// les deposer.
fn indemnite_d_une_personne(attestees: &[Attestee], nir: Option<&Nir>, nom: Option<String>, ecartees: &Ecartees, mut paies: PaiesDUnePersonne) -> R<(ReponseDite, CalculDesDroits)> {
    let c = &ecartees.lue;
    let periodes = c.periodes_completes();
    let prise = arret_pris(&periodes)?;
    let avant = match &prise {
        Some(p) => Some(paies_de_l_arret(&p.periode.debut())?),
        None => None,
    };
    let regarde = |fin: Jour| avant.as_ref().is_none_or(|p| p.contient(&fin));
    let attend = paies.attendues(regarde);
    let lignes = paies.lignes();
    let a_dire = match &prise {
        Some(_) => (!lignes.iter().any(|d| regarde(d.fin))).then(|| SANS_PAIE_D_AVANT.to_string()),
        None => arret_a_dire(ecartees, !lignes.is_empty())?,
    };
    let notes = std::mem::take(&mut paies.notes);
    let reponse = match (a_dire, &prise) {
        (None, Some(p)) => indemnite_dite(nom, c, p, &lignes, &periodes, attend, notes)?,
        (Some(x), _) => {
            let i = (!notes.is_empty()).then_some(ExplicationDite { dit: notes, textes: None, details: None });
            ReponseDite { nom, attend, i, ..ReponseDite::seule(x, None) }
        }
        (None, None) => return Err(socle::echec::erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une indemnité se calcule sans son arrêt.").to_string())),
    };
    let (debut, veille) = (avant.as_ref().map(|p| p.debut()), avant.as_ref().map(|p| p.fin()));
    if let Some(d) = debut {
        paies.dire_les_lignes_hors_du_compte(d, veille, |_| false);
    }
    let au = paies.au;
    Ok((reponse, paies.rendues(attestees, nir, ecartees, (debut, veille), |d| regarde(d.fin) && au.is_none_or(|j| d.fin <= j), regarde, None, Vec::new(), None)?))
}

/// LES DROITS AU CHOMAGE D'UNE PERSONNE : ses heures, son allocation, l'annee qui vient et ce que coute son travail.
fn chomage_d_une_personne(attestees: &[Attestee], nir: Option<&Nir>, nom: Option<String>, ecartees: &Ecartees, mut paies: PaiesDUnePersonne) -> R<(ReponseDite, CalculDesDroits)> {
    let c = &ecartees.lue;
    let aujourdhui = c.jour_du_calcul()?;
    let constantes = Constantes::lues()?;
    let t = droit::allocation::allocation()?;
    let naissance = nir.and_then(|nir| attestees.iter().filter(|a| a.nir == *nir).find_map(|a| a.naissance));
    let mut notes = std::mem::take(&mut paies.notes);
    let cle = paies.cle.clone();
    let lignes = paies.lignes();
    // UNE SEULE QUESTION : la personne a-t-elle ses 507 heures sur les 12 mois (365 jours) avant sa derniere fin de
    // contrat, lignes prevues comprises (art. 3) (Leandre, 27/11/2026 : « les gens ils veulent savoir si ils ont leurs
    // heures ») ? Par le seul compte des droits (`droit::allocation::affiliation_des_droits`). Une date anniversaire
    // dite dit la readmission (Leandre, 01/12/2026 : « qu'ils puissent calculer aussi un peu en arrière, […] les 42
    // heures en plus tous les mois ») : faute des 507 heures, la periode remonte de 30 jours en 30 jours, 42 heures de
    // plus chaque fois, sans remonter a la fin de contrat qui a ouvert le droit precedent (annexes VIII et X, art. 9 §1 a
    // et b) ; passee, la date anniversaire la dit encore (art. 9 §1 c : la situation « est réexaminée en vue de sa
    // réadmission dès la rupture d'un contrat de travail »).
    let r = &t.readmission;
    // LES ARRETS ET CONGES que la personne dit (annexes VIII et X, art. 3 §3 et §4) : ceux qui sont complets se comptent,
    // par le meme compte que les paies.
    let periodes = c.periodes_completes();
    let aff = droit::allocation::affiliation_des_droits(&constantes, r, &lignes, &periodes, &cle, c.anniversaire, c.au, naissance)?;
    let fin = aff.position.periode.fin();
    let atteintes = aff.manque.est_nul();
    // Une paie qui finit avant la periode n'y changerait rien : elle ne se demande pas.
    let debut_compte = aff.position.periode.debut();
    let regarde = |fin: Jour| fin >= debut_compte;
    let attend = paies.attendues(regarde);
    // CE QUI MANQUE, compte a partir d'aujourd'hui quand cette fin est passee : un contrat de plus finira au plus tot
    // aujourd'hui. Le meme compte (`droit::allocation::affiliation`), a une autre fin, la meme readmission.
    let a_partir = match aujourdhui > fin && !atteintes {
        true => droit::allocation::affiliation(&constantes, r, &lignes, &periodes, &cle, aujourdhui, aff.precedente, naissance)?,
        false => aff.clone(),
    };
    // Ce que compte chaque periode de la charge, sous sa rangee, dans la periode de la reponse : les periodes completes
    // sont celles de la position (`periodes`), dans le meme ordre, et chacune y a son compte.
    let mut comptes = a_partir.position.periodes.iter().zip(a_partir.position.comptes());
    let mut periodes_dit: Vec<String> = Vec::new();
    for p in c.periodes.iter().flatten() {
        periodes_dit.push(match p.indemnisee() {
            Ok(_) => match comptes.next() {
                Some((x, compte)) => ce_que_compte_la_periode(&a_partir.position, x, &compte),
                None => return Err(socle::echec::erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une période de la charge n'est pas dans la position.").to_string())),
            },
            Err(manque) => manque,
        });
    }
    // JUSQU'A QUAND : la date anniversaire, quand elle est a venir ; sinon le jour ou la plus ancienne paie de la
    // periode en sort (`droit::allocation::butoir`, la periode allongee comme a cette fin).
    let anniversaire = c.anniversaire.filter(|da| *da >= aujourdhui);
    let butoir = match (atteintes, anniversaire) {
        (false, None) => droit::allocation::butoir(&constantes, r, &lignes, &periodes, &cle, naissance, &a_partir)?,
        (true, _) | (false, Some(_)) => None,
    };
    let (lignes_du_compte, notes_du_compte) = crate::archives::comptes_de_la_position(&aff)?;
    notes.extend(notes_du_compte);
    if crate::archives::naissance_manque(&aff) {
        notes.push("Vos pièces ne disent pas votre date de naissance : l'enseignement compte au plus bas de son plafond, qui monte avec l'âge.".to_string());
    }
    // Pourquoi ce jour, replie dans le detail : la paie qui sort des 12 mois, et ce qui manquera ensuite.
    if let Some(b) = &butoir {
        let veille = droit::allocation::affiliation(&constantes, r, &lignes, &periodes, &cle, b.jour, a_partir.precedente, naissance)?;
        notes.push(pourquoi_le_butoir(b, &veille));
    }
    paies.dire_les_lignes_hors_du_compte(debut_compte, None, |d| aff.position.engagements.contains(d));
    let (comptees, declarees) = (&paies.comptees, &paies.declarees);
    // Les paies que la fenetre compte : celles de la position retenue.
    let fenetre: Vec<(&Declare, &PaieComptee)> = declarees.iter().filter(|(d, _)| aff.position.engagements.contains(d)).map(|(d, i)| (d, &comptees[*i])).collect();
    let dans_la_fenetre: Vec<&PaieComptee> = fenetre.iter().map(|(_, p)| *p).collect();
    // L'ANNEXE : chaque paie la sienne, ou celle de base ; celle qui a le plus d'heures s'applique (`AnnexesDesPaies`).
    let annexes = annexes_des_paies(comptees, &fenetre, &aff.position.constantes);
    let appliquee = annexes.appliquee();
    // Les debuts de contrat que la charge dit des paies des pieces, par le nom de leur paie ; un nom qu'aucune ne porte se
    // dit sur la case.
    let mut debuts: BTreeMap<String, Jour> = BTreeMap::new();
    let mut debuts_dit = Vec::new();
    for d in c.debuts.iter().flatten() {
        if comptees.iter().any(|p| p.id == d.paie && p.prevue.is_none()) {
            debuts.insert(d.paie.clone(), d.debut);
        } else {
            debuts_dit.push(format!("L'embauche du {} ne compte pas : sa paie n'est plus dans vos paies. Choisissez sa paie dans la liste.",d.debut.jj_mm_aaaa()));
        }
    }
    // L'ALLOCATION, quand les heures sont la : sous l'annexe qui s'applique, le chiffre exact (Léandre, 27/11/2026 : « il
    // n'y a pas de environ, c'est un calcul exact ») ; sans elle, la reponse dit ce qu'elle attend.
    let mut supposees: BTreeMap<String, (Option<Montant>, bool)> = BTreeMap::new();
    let mut precisions = Vec::new();
    // `Err` : elle ne s'estime pas, et la reponse dit pourquoi.
    let estimee = match (atteintes, appliquee) {
        (true, AnnexeAppliquee::Une(a)) => Some(estimer(&t, &aff, &dans_la_fenetre, a, annexes.base, c.allocation_visee, fin, &debuts, &mut supposees, &mut notes, &mut precisions)?),
        (true, AnnexeAppliquee::Egales) | (false, _) => None,
    };
    // L'ANNEE DE CHOMAGE QUI VIENT, quand l'allocation s'estime (`droit::annee_de_chomage`).
    let annee = match (appliquee, &estimee) {
        (AnnexeAppliquee::Une(a), Some(Ok((e, _)))) => {
            let annee = annee_dite(&t, a, annexes.base, e, &aff, &dans_la_fenetre, ecartees)?;
            if annee.is_none() {
                notes.push(format!(
                    "L'année de chômage ne se compte pas : votre date anniversaire tombe au terme des {} qui suivent la dernière fin de contrat, le {}, ou après.",
                    t.date_anniversaire.apres,
                    fin.jj_mm_aaaa()
                ));
            }
            annee
        }
        _ => None,
    };
    let (annee, cout) = match annee {
        Some((a, _, cout)) => (Some(a), cout),
        None => (None, None),
    };
    // LA REPONSE : les heures d'abord, puis l'allocation (la maquette de Léandre, 04/12/2026).
    let exigees = dit(a_partir.heures_exigees);
    // Rien ne manque a la date du jour (`a_partir`) : il n'y a pas de jour jusqu'ou chercher les heures.
    let jusqu_a = match (atteintes || a_partir.manque.est_nul(), anniversaire, &butoir) {
        (true, _, _) | (false, None, None) => None,
        (false, Some(da), _) => Some(format!("d'ici votre date anniversaire, le {}", da.jj_mm_aaaa())),
        (false, None, Some(b)) => Some(format!("d'ici le {}", b.jour.jj_mm_aaaa())),
    };
    let faites = a_partir.position.heures_ouverture().au_centieme();
    let reponse = match atteintes {
        true => {
            let allocation = match (appliquee, &estimee) {
                (AnnexeAppliquee::Une(a), Some(Ok((e, _)))) => format!("{} par jour", euros(par_jour_dit(&t, a, e, &aff)?)),
                (AnnexeAppliquee::Une(_), Some(Err(raison))) => format!("L'allocation ne s'estime pas : {}", raison),
                (AnnexeAppliquee::Une(_), None) => {
                    return Err(socle::echec::erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("L'allocation d'une annexe qui s'applique n'a pas été estimée.").to_string()))
                }
                (AnnexeAppliquee::Egales, _) => "L'allocation ne s'estime pas : autant d'heures de technicien que d'artiste, et le texte ne prend que l'activité qui en a le plus".to_string(),
            };
            // L'annexe qui s'applique, et pourquoi, quand les paies en disent deux (la consigne de Léandre, 27/11/2026 :
            // « annexe 10 (artiste) : 260 h, contre 250 h en annexe 8 »).
            // Les heures, et leur periode quand elle s'allonge ; le « i » dit laquelle, et pourquoi.
            let periode = match periode_allongee(&a_partir, faites) {
                Some(p) => p,
                None => format!("{} h", dit(faites)),
            };
            let sous = match appliquee {
                AnnexeAppliquee::Une(a) => {
                    let autre = match a {
                        AnnexeChomage::X => AnnexeChomage::Viii,
                        AnnexeChomage::Viii => AnnexeChomage::X,
                    };
                    match annexes.heures(autre).est_nul() {
                        true => format!("{} · {}", periode, NatureDUneLigne::de_l_annexe(a).en_court()),
                        false => format!(
                            "{} · {} : {} h, contre {} h comme {}",
                            periode,
                            NatureDUneLigne::de_l_annexe(a).en_court(),
                            dit(annexes.heures(a)),
                            dit(annexes.heures(autre)),
                            NatureDUneLigne::de_l_annexe(autre).en_court().to_lowercase()
                        ),
                    }
                }
                AnnexeAppliquee::Egales => format!("{} · {} h comme technicien, autant comme artiste", periode, dit(annexes.viii)),
            };
            // Une date anniversaire a venir, apres la derniere fin de contrat : le droit se reexamine au lendemain de la
            // date anniversaire, au titre de cette fin de contrat, et la date anniversaire suivante tombe douze mois de
            // date a date apres elle (circulaire Unédic 2018-04, `unedic-circulaire-2018-04-annexes-8-10.txt`, fiche 1,
            // 2.4.1.1 et 2.4.1.2 ; l'exemple du 2.4.4 : date anniversaire au 1er février, droit rouvert au titre de la fin
            // de contrat du 15 janvier). L'ecart entre la fin de contrat et la date anniversaire est autant de temps en
            // moins pour faire les heures du reexamen suivant ; a partir d'un mois, il se dit (Léandre, 04/12/2026 : « On
            // considère que 1 mois, ça va », « à partir d'1 mois, on rajoute la phrase »).
            let sous = match anniversaire.filter(|da| fin <= *da) {
                Some(da) => {
                    let suivante = droit::annee_de_chomage::date_anniversaire(fin)?;
                    let mois = Anciennete::revolue(&fin, &da).mois_entiers()?;
                    let prochaine = format!("{} · votre prochaine date anniversaire sera le {}", sous, suivante.jj_mm_aaaa());
                    match mois.nulle() {
                        true => prochaine,
                        false => {
                            let atteint = Anciennete::from(mois).atteinte(&fin).ok_or_else(|| {
                                socle::echec::erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("{} après le {} ne se comptent pas."), mois, fin.jj_mm_aaaa()))
                            })?;
                            let jours = Duree::ecoulee(&atteint, &da);
                            let ecart = match jours.nulle() {
                                true => mois.to_string(),
                                false => format!("{} et {}", mois, jours),
                            };
                            format!("{} : vous aurez {} de moins pour faire vos {} h", prochaine, ecart, exigees)
                        }
                    }
                }
                None => sous,
            };
            ReponseDite {
                nom,
                couleur: socle::ecran::couleur_de_l_etat(socle::ecran::EtatDEcran::Fait),
                heures: format!("Vous avez vos {} h", exigees),
                sous: Some(sous),
                part: None,
                allocation: Some(allocation),
                attend,
                i: None,
            }
        }
        false => {
            // La part du seuil faite, en pourcent (la barre de la reponse), jamais au-dela du seuil.
            let part = faites.rapport(a_partir.heures_exigees).map(|r| r.en_taux().au_pair(0).min(Taux::CENT_POUR_CENT));
            // Les heures sur ce qu'il faut, et jusqu'a quand : sur les 12 mois (sans butoir ni date anniversaire, la
            // fenetre dit quand), ou sur la periode allongee par la date anniversaire, qui remonte au plus pres de la fin
            // de contrat qui a ouvert le droit precedent (art. 9 §1 a) sans les donner.
            let a_la_date = a_partir.position.periode.fin();
            let heures_sur = match (periode_allongee(&a_partir, faites), jusqu_a) {
                (Some(p), Some(j)) => format!("{}, {}", p, j),
                (Some(p), None) => p,
                (None, Some(j)) => format!("{} h sur {}, {}", dit(faites), exigees, j),
                (None, None) if a_la_date == aujourdhui => format!("{} h sur {}, sur les {} derniers jours", dit(faites), exigees, constantes.fenetre_jours.compte()),
                (None, None) => format!("{} h sur {}, sur les {} au {}", dit(faites), exigees, constantes.fenetre_jours, a_la_date.jj_mm_aaaa()),
            };
            let sous = match a_partir.precedente {
                Some(p) => format!("{} · même en remontant jusqu'au {}, la fin du contrat qui a ouvert votre dernier droit, il en manque", heures_sur, p.jj_mm_aaaa()),
                None => heures_sur,
            };
            // Les heures sont la a la date du jour, mais pas a la derniere fin de contrat : les 507 heures se cherchent au
            // cours des 12 mois qui precedent la fin de contrat de travail (circulaire Unédic 2018-04,
            // `unedic-circulaire-2018-04-annexes-8-10.txt`, fiche 1, l. 1698) ; le droit s'ouvre a la prochaine.
            let (heures, sous) = match a_partir.manque.est_nul() {
                true => (format!("Vous avez vos {} h", exigees), format!("{} · le droit s'ouvre à la fin de votre prochain contrat", sous)),
                false => (format!("Il vous manque {} h", dit(a_partir.manque.au_centieme())), sous),
            };
            ReponseDite {
                nom,
                couleur: socle::ecran::couleur_de_l_etat(socle::ecran::EtatDEcran::Information),
                heures,
                sous: Some(sous),
                part,
                allocation: None,
                attend,
                i: None,
            }
        }
    };
    // Une paie des pieces dont le debut dirait le plafond se demande par la case « Dates d'embauche » ; ce que
    // l'estimation suppose sans pouvoir le demander va dans le detail. Une date d'embauche deja dite reste un choix de
    // sa case, meme quand elle a comble la demande.
    let demandees = |p: &&PaieComptee| supposees.get(&p.id).is_some_and(|(_, le_debut_le_dit)| *le_debut_le_dit);
    let embauches: Vec<crate::ouverture::Choix> = comptees
        .iter()
        .filter(|p| p.prevue.is_none() && (demandees(p) || debuts.contains_key(&p.id)))
        .map(|p| crate::ouverture::Choix::de(&p.id, choix_d_embauche(p)))
        .collect();
    let demande = demande_dite(&supposees);
    let demande = match (demande, embauches.is_empty()) {
        (Some(d), true) => {
            notes.push(d);
            None
        }
        (d, _) => d,
    };
    let (estimation, visee) = match estimee {
        Some(Ok((e, v))) => (Some(e), v),
        Some(Err(_)) | None => (None, None),
    };
    if let Some(v) = &visee {
        notes.push(v.arret.clone());
    }
    // La colonne de l'allocation visee, quand une paie s'y augmente.
    let par_paie = visee.as_ref().map(|v| &v.par_paie).filter(|p| !p.is_empty());
    // Une correction dont la paie ne se lit pas (ou pas encore) ne dit rien, et se garde dans sa case.
    for x in ecartees.corrections.iter().filter(|x| !comptees.iter().any(|p| p.a_corriger.is_some() && p.id == x.paie)) {
        let quand = match x.fin {
            Some(f) => format!(" (fin le {})", f.jj_mm_aaaa()),
            None => String::new(),
        };
        notes.push(format!("Une paie que vous aviez modifiée{} n'est plus dans vos pièces : sa modification ne compte pas. Retirez-la de vos paies.", quand));
    }
    // EN BREF : les heures (« 60 cachets × 12 h = 720 h »), le seuil, et l'annexe ou ce qui manque ; puis le salaire de
    // reference et l'allocation par jour, quand elle s'estime.
    let pos = &a_partir.position;
    // Le travail sans l'enseignement (`heures_montant`), puis, s'il y en a, avec l'enseignement et la formation retenus
    // (`heures_ouverture`, plafonnes).
    // Des heures au centieme : une limite proratisee ne tombe pas toujours juste (`Heures::au_prorata`).
    let (cachets, heures, au_dela) = (pos.cachets_retenus(), pos.heures_de_travail_retenues(), pos.heures_d_un_artiste_au_dela());
    let des_cachets = format!("{} cachet{} × {} h", dit(cachets), if socle::texte::au_pluriel(cachets) { "s" } else { "" }, dit(pos.constantes.heures_par_cachet));
    let moins = match au_dela.est_nul() {
        true => String::new(),
        false => format!(" − {} h (limite d'un artiste)", dit(au_dela.au_centieme())),
    };
    let montant = dit(pos.heures_montant().au_centieme());
    let somme = match (cachets.est_nul(), heures.est_nul()) {
        (false, false) => format!("{} + {} h{} = {} h", des_cachets, dit(heures.au_centieme()), moins, montant),
        (false, true) => format!("{}{} = {} h", des_cachets, moins, montant),
        (true, _) => format!("{} h", montant),
    };
    let ouverture = pos.heures_ouverture();
    let indemnisees = pos.heures_indemnisees();
    let somme = match (ouverture - indemnisees == pos.heures_montant(), indemnisees.est_nul()) {
        (true, true) => somme,
        (false, true) => format!("{}, et {} h avec l'enseignement et la formation retenus", somme, dit(ouverture.au_centieme())),
        (true, false) => format!("{}, et {} h avec vos arrêts et congés ({} h)", somme, dit(ouverture.au_centieme()), dit(indemnisees)),
        (false, false) => format!("{}, et {} h avec l'enseignement et la formation retenus et vos arrêts et congés ({} h)", somme, dit(ouverture.au_centieme()), dit(indemnisees)),
    };
    let mut calcul = vec![format!("Du {} au {} : {}", pos.periode.debut().jj_mm_aaaa(), pos.periode.fin().jj_mm_aaaa(), match (atteintes, appliquee) {
        (true, AnnexeAppliquee::Une(a)) => format!("{}. Il en faut {} : vos droits s'ouvrent à l'{}.", somme, exigees, annexe_en_petit(a)),
        (true, AnnexeAppliquee::Egales) => format!("{}. Il en faut {}.", somme, exigees),
        (false, _) if a_partir.manque.est_nul() => format!("{} : vous avez vos {}.", somme, exigees),
        (false, _) => format!("{}. Il en faut {} : il en manque {}.", somme, exigees, dit(a_partir.manque.au_centieme())),
    })];
    // Pourquoi la periode remonte plus loin que douze mois.
    if !a_partir.periodes_en_plus.est_nul() {
        calcul.push(format!("Votre date anniversaire permet de remonter {} de plus, {}.", r.jours_par_periode.fois(a_partir.periodes_en_plus), par_periode(r)));
    }
    let arrets = pos.jours_qui_allongent();
    if !arrets.nulle() {
        calcul.push(format!("Vos arrêts et congés allongent la période de {}.", arrets));
    }
    if atteintes && !matches!(appliquee, AnnexeAppliquee::Une(_)) {
        calcul.push(annexes.pourquoi());
    }
    if let Some(e) = &estimation {
        calcul.extend(e.resume.iter().cloned());
    }
    calcul.extend(notes);
    let estimee_dite = estimation.is_some();
    let details = DetailsDits {
        precisions,
        annexes: annexes.dites(),
        nir: nir.cloned(),
        fenetre: aff.position.libelle_fenetre.clone(),
        compte: lignes_du_compte,
        manque: a_partir.manque.au_centieme(),
        estimation,
    };
    let chomage = AvanceDuChomage { visee_offerte: details.estimation.is_some(), visee: visee.as_ref().map(|v| v.reponse.clone()), annee, cout, embauches, demande, debuts_dit };
    let annexe_dite = match appliquee {
        AnnexeAppliquee::Une(a) => Some(a),
        AnnexeAppliquee::Egales => None,
    };
    let i = ExplicationDite { dit: calcul, textes: Some(TextesDuCalcul::nouveau(t.passages(annexe_dite, estimee_dite))), details: Some(Box::new(details)) };
    let compte = |d: &Declare| a_partir.position.engagements.contains(d);
    let rendues = paies.rendues(attestees, nir, ecartees, (Some(debut_compte), None), compte, regarde, c.allocation_visee.zip(par_paie), periodes_dit, Some(chomage))?;
    Ok((ReponseDite { i: Some(i), ..reponse }, rendues))
}

/// L'annexe en petit, sous la reponse : « annexe 10 (artiste) ».
fn annexe_en_petit(annexe: AnnexeChomage) -> &'static str {
    match annexe {
        AnnexeChomage::Viii => "annexe 8 (technicien)",
        AnnexeChomage::X => "annexe 10 (artiste)",
    }
}

/// L'ANNEXE DE BASE des paies `comptees` : celle qu'elles disent quand elles n'en disent qu'une ; aucune sinon.
fn annexe_de_base(comptees: &[PaieComptee]) -> Option<AnnexeChomage> {
    let dites: Vec<AnnexeChomage> = comptees.iter().filter_map(|p| p.annexe.as_ref().map(|(a, _)| *a)).collect();
    match dites.first() {
        Some(a) if dites.iter().all(|b| b == a) => Some(*a),
        _ => None,
    }
}

/// LES ANNEXES DES PAIES DE LA PERSONNE (`AnnexesDesPaies`) : l'annexe de base, celle que ses paies `comptees` disent
/// quand elles n'en disent qu'une (Léandre, 27/11/2026 : « celui de base pour ceux qui sont uniques ») ; puis, sur les
/// paies de la fenetre (`fenetre`, chacune avec sa ligne declaree), les heures d'activite de chaque annexe, chaque paie
/// sous la sienne, sinon sous celle de base. Une paie de la fenetre sans l'une ni l'autre n'a pas d'heures d'activite :
/// celle qui en a se demande, et ne compte pas (`declaree`).
fn annexes_des_paies(comptees: &[PaieComptee], fenetre: &[(&Declare, &PaieComptee)], c: &Constantes) -> AnnexesDesPaies {
    let base = annexe_de_base(comptees);
    let mut out = AnnexesDesPaies { base, viii: Heures::ZERO, x: Heures::ZERO, sources: Vec::new() };
    for (d, p) in fenetre {
        let heures = d.heures_montant(c);
        let (false, Some(annexe)) = (heures.est_nul(), p.annexe_ou(base)) else { continue };
        match annexe {
            AnnexeChomage::Viii => out.viii += heures,
            AnnexeChomage::X => out.x += heures,
        }
        let d_ou = match &p.annexe {
            Some((_, d_ou)) => d_ou.clone(),
            None => "l'annexe de vos autres paies".to_string(),
        };
        let annexe = annexe_en_petit(annexe);
        // Une ligne prevue dont la personne a choisi la nature n'apprend rien que le tableau des paies ne montre deja
        // (Leandre, 28/11/2026 : « beaucoup de redites ») : seule se dit l'annexe que le moteur a lue ou deduite.
        if p.prevue.is_some() && p.annexe.is_some() {
            continue;
        }
        out.sources.push(format!("{}, {} h : {} ({}).", majuscule(&p.en_mots()), dit(heures), annexe, d_ou));
    }
    out
}

/// Une phrase qui commence par une capitale.
fn majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().into_iter().flat_map(char::to_uppercase).chain(c).collect()
}

/// Le libelle d'une paie des pieces parmi les choix des dates d'embauche : ses dates, son employeur.
fn choix_d_embauche(x: &PaieComptee) -> String {
    majuscule(&x.en_mots())
}

/// LA PHRASE QUI DIT CE QUE L'ESTIMATION SUPPOSE, une fois pour toutes les paies `supposees` (par leur nom : la plus
/// basse limite au-dessus de laquelle chacune peut etre limitee, aucune quand elle ne se connait pas, et si le debut de
/// son contrat le dirait) : une paie au-dessus de la plus basse de ces limites peut etre limitee si elle a dure peu de
/// jours ; la phrase demande quand elle a commence, quand cela le dirait. Aucune : rien n'est suppose.
fn demande_dite(supposees: &BTreeMap<String, (Option<Montant>, bool)>) -> Option<String> {
    if supposees.is_empty() {
        return None;
    }
    let paie = match supposees.values().filter_map(|(limite, _)| *limite).min() {
        Some(seuil) => format!("Une paie de plus de {}", euros(seuil)),
        None => "Une paie".to_string(),
    };
    Some(match supposees.values().any(|(_, le_debut_le_dit)| *le_debut_le_dit) {
        true => format!("{} peut être limitée si elle a duré peu de jours : dites quand elle a commencé.", paie),
        false => format!("{} peut être limitée si elle a duré peu de jours ; ses pièces ne permettent pas de le savoir.", paie),
    })
}

/// POURQUOI LE JOUR BUTOIR, en une phrase des details : ce qui sort de la fenetre le lendemain (les paies qui comptent a
/// la `veille`, ce jour-la, et plus le lendemain ; sinon un jour d'un arret ou d'un conge qui compte cinq heures,
/// art. 3 §3), et ce qui manquera alors (art. 3).
fn pourquoi_le_butoir(b: &droit::allocation::Butoir, veille: &Affiliation) -> String {
    let c = &veille.position.constantes;
    let sortent: Vec<&Declare> = veille.position.engagements.iter().filter(|d| !b.lendemain.position.engagements.contains(d)).collect();
    let heures: Heures = sortent.iter().map(|d| d.heures_equivalentes(c)).sum();
    let fins: Vec<String> = sortent.iter().map(|d| d.fin.jj_mm_aaaa()).collect();
    let ou = if veille.precedente.is_some() { "de la période comptée".to_string() } else { format!("des {} comptés", c.fenetre_jours) };
    let manque = dit(b.lendemain.manque.au_centieme());
    match fins.is_empty() {
        true => format!("Après le {}, un jour de vos arrêts et congés sort {} : il vous manquera {} h.", b.jour.jj_mm_aaaa(), ou, manque),
        false => format!(
            "Après le {}, les {} h {} le {} sortent {} : il vous manquera {} h.",
            b.jour.jj_mm_aaaa(),
            dit(heures),
            if fins.len() > 1 { "des paies qui finissent" } else { "de la paie qui finit" },
            fins.join(" et le "),
            ou,
            manque
        ),
    }
}

/// LA PERIODE QUI COMPTE, quand elle s'est allongee a la readmission (`Affiliation::periodes_en_plus` ; annexes VIII et
/// X, art. 9 §1 b) ou par des arrets (art. 3 §4, `Position::jours_qui_allongent`) : les heures `faites`, ses jours et
/// les heures exigees (la maquette de Leandre, 04/12/2026 : « 560 h sur 395 jours (549 h exigées) ») ; aucune : elle est
/// des 12 mois.
fn periode_allongee(a: &Affiliation, faites: Heures) -> Option<String> {
    (!a.periodes_en_plus.est_nul() || !a.position.jours_qui_allongent().nulle()).then(|| format!("{} h sur {} ({} h exigées)", dit(faites), a.position.periode.duree(), dit(a.heures_exigees)))
}

/// Ce que chaque periode de plus demande, en mots (art. 9 §1 b : « majorée de 42 heures par période de 30 jours »).
fn par_periode(r: &droit::allocation::Readmission) -> String {
    format!("{} h de plus par période de {}", dit(r.heures_par_periode), r.jours_par_periode)
}

/// L'ALLOCATION DE L'ANNEXE `annexe` sur la fenetre de `aff`, et ce que demande l'allocation `visee` ; `Err` quand elle
/// ne s'estime pas : pourquoi, en mots, que la reponse dit en tete. Le salaire de
/// reference : le brut des paies de la fenetre, chacune sous sa limite (quatre fois son plafond, annexes, art. 11 §3) ;
/// une paie toute d'enseignement en sort, et le salaire de l'enseignement d'une paie qui le dit a part
/// (`PaieComptee::brut_de_reference` ; guide de France Travail,
/// `chomage-intermittents/francetravail-guide-intermittents-20261020.txt` : « les salaires au titre des heures
/// d'enseignement ne sont pas retenus dans le SR ») ; une paie qui mele l'enseignement a d'autres heures sans dire son
/// salaire a part : rien ne s'estime, et la raison dit laquelle. Les heures travaillees : celles du montant (sans
/// l'enseignement : `Position::heures_montant`). Sur les 365 jours, les diviseurs de A et B sont ceux de l'annexe.
/// UNE PAIE DONT LE PLAFOND NE SE CONNAIT PAS compte entiere (Leandre, 27/11/2026 : « L'estimation sort toujours ») ;
/// quand son brut passe quatre fois le plus bas plafond qu'elle puisse avoir (`plafond_le_plus_bas`), elle peut etre
/// limitee : l'estimation le suppose, la remarque de la paie le dit, et une paie des pieces entre dans `supposees` (son
/// nom : cette plus basse limite, et si le debut de son contrat dirait son plafond), d'ou la route tire sa seule
/// demande (`demande_dite`). Une ligne prevue, qui ne dit que sa fin, compte entiere sans rien demander (Léandre,
/// 27/11/2026).
#[allow(clippy::too_many_arguments)]
fn estimer(
    t: &Allocation,
    aff: &Affiliation,
    paies: &[&PaieComptee],
    annexe: AnnexeChomage,
    base: Option<AnnexeChomage>,
    visee: Option<Montant>,
    fin: Jour,
    debuts: &BTreeMap<String, Jour>,
    supposees: &mut BTreeMap<String, (Option<Montant>, bool)>,
    notes: &mut Vec<String>,
    precisions: &mut Vec<String>,
) -> R<Result<(EstimationDite, Option<ViseeCalculee>), String>> {
    let p = &aff.position;
    if let Some(m) = paies.iter().find(|x| x.melee()) {
        return Ok(Err(format!(
            "{} ne dit pas à part le salaire de ses {} h d'enseignement, qui sort du salaire de référence ; retirez sa pièce et saisissez sa paie dans vos paies, l'enseignement sur une ligne à part",
            m.en_mots(),
            dit(m.heures_d_enseignement())
        )));
    }
    for x in paies.iter().filter(|x| x.d_enseignement()) {
        notes.push(format!("Toute d'enseignement, {} sort du salaire de référence.", x.en_mots()));
    }
    for x in paies.iter().filter(|x| x.brut.is_none()) {
        notes.push(format!("La ligne prévue {} n'a pas de brut : elle compte pour les heures, pas pour l'allocation.", x.dates()));
    }
    let du_salaire: Vec<&&PaieComptee> = paies.iter().filter(|x| !x.d_enseignement() && x.brut.is_some()).collect();
    let annee = fin.annee();
    let pss_annuel = match droit::contexte::socle_livre_au(&annee.premier_jour())? {
        Ok(socle) => socle.plafond_securite_sociale.annuel(),
        Err(_) => return Ok(Err(format!("le plafond de la Sécurité sociale de {} manque", annee))),
    };
    for x in du_salaire.iter().filter(|x| x.brut_de_reference() != x.brut) {
        if let Some(e) = x.salaire_d_enseignement {
            notes.push(format!("Le salaire de l'enseignement de {} ({}) sort du salaire de référence.", x.en_mots(), euros(e)));
        }
    }
    let plafond = t.plafond(pss_annuel);
    // Les heures travaillees : celles du montant, et celles des arrets et conges a cinq heures par jour (le guide de
    // France Travail, l. 506-511 : NHT).
    let nht = p.heures_travaillees();
    // LE SALAIRE ANNUEL DE REFERENCE, quand un conge maternite, d'adoption ou une affection de longue duree compte dans
    // les heures (art. 11 §2) : la partie A le prend a la place du salaire de reference.
    let annuel = droit::allocation::SalaireAnnuel::de(p.periode.duree(), p.jours_du_salaire_annuel());
    precisions.push(format!(
        "Estimation : l'allocation par jour se dit après la participation retraite de {}, avant la CSG et la CRDS, qui se prennent ensuite ; l'année de chômage compte en plus le délai d'attente et les franchises.",
        taux_dit(t.participation.taux)
    ));
    // Combien de fois son plafond une paie compte au plus.
    let fois = socle::texte::virgule(t.limite_du_salaire.plafonds_par_paie);
    // D'ou vient le plafond de chaque paie, avec le debut de son contrat quand la charge le dit (`debuts`).
    let mut sources = Vec::new();
    for x in &du_salaire {
        let s = match debuts.get(&x.id) {
            Some(d) => match x.plafond.avec_le_debut(*d) {
                Some(s) => s,
                None => {
                    notes.push(format!("Le début dit pour {} ({}) est après sa fin : il ne dit rien.", x.en_mots(), d.jj_mm_aaaa()));
                    x.plafond.clone()
                }
            },
            None => x.plafond.clone(),
        };
        // Une paie sans plafond imprime ni contrat dont la periode est un mois entier : le plafond est celui du mois
        // (`SourceDuPlafond`, l'inference qu'elle ne fait que dire).
        if let SourceDuPlafond::DuContrat { contrat: None, paie } = &s {
            if *paie == Periode::du_mois(paie.debut().mois_civil()) {
                notes.push(format!(
                    "Sans plafond imprimé, {} paie le mois entier : sa limite se calcule sur le plafond du mois, peut-être plus haut que celui de son emploi ; l'estimation peut être trop haute.",
                    x.en_mots()
                ));
            }
        }
        sources.push(s);
    }
    let mut lignes = Vec::new();
    let mut bruts: Vec<(Montant, Option<Montant>)> = Vec::new();
    let mut a_viser: Vec<(&PaieComptee, Montant, Option<Montant>)> = Vec::new();
    let mut inconnues: Vec<PlafondSuppose> = Vec::new();
    let mut approchees: Vec<bool> = Vec::new();
    // Ce que chaque mois compte au salaire de reference (le mois de la fin de chaque paie, comme ses heures : `Declare::mois`).
    let mut du_mois: BTreeMap<socle::mois::Mois, Montant> = BTreeMap::new();
    for (x, source) in du_salaire.iter().zip(&sources) {
        let Some(brut) = x.brut_de_reference() else { continue };
        // Le plafond d'une paie est celui de son emploi : artiste quand son annexe est la X. Une paie dont l'annexe ne se
        // dit pas prend celle qui s'applique, dont son activite est « considérée comme relevant » (circulaire Unedic
        // 2018-04, fiche 1, § 2.3.1, `unedic-circulaire-2018-04-annexes-8-10.txt` l. 2271-2272 ; INFERENCE : la phrase
        // range les activites pour le chomage, le plafond de la Securite sociale suit l'emploi).
        let artiste = match x.annexe_ou(base) {
            Some(a) => a == AnnexeChomage::X,
            None => annexe == AnnexeChomage::X,
        };
        // Un plafond qui ne se connait pas : la paie compte entiere. Sous quatre fois le plafond d'un contrat d'un
        // jour, elle ne passe pas sa limite, quel que soit le contrat ; au-dessus, l'estimation suppose qu'elle ne la
        // passe pas, et une paie des pieces le fait savoir (`supposees`).
        let (plafond_paie, limite, note) = match plafond_de(source, artiste) {
            Ok(m) => (Some(m), Some(t.limite_de_la_paie(m)), None),
            Err(inconnu) => {
                let (au_plus_bas, note) = match plafond_le_plus_bas(x.fin, artiste) {
                    Ok(bas) => {
                        let l = t.limite_de_la_paie(bas);
                        match brut <= l {
                            true => (Some(l), format!("son plafond ne se connaît pas ({}) ; son brut ne passe pas {}, {} fois le plafond d'un emploi d'un jour : il compte entier", inconnu.raison, euros(l), fois)),
                            false => (Some(l), format!("son plafond ne se connaît pas ({}) ; son brut passe {}, {} fois le plafond d'un emploi d'un jour : il compte entier, comme s'il ne passait pas sa limite", inconnu.raison, euros(l), fois)),
                        }
                    }
                    Err(bas) => (None, format!("son plafond ne se connaît pas ({}), ni le plus bas qu'il puisse être ({}) : il compte entier, comme s'il ne passait pas sa limite", inconnu.raison, bas.raison)),
                };
                if au_plus_bas.is_none_or(|l| brut > l) {
                    approchees.push(x.prevue.is_some());
                    if x.prevue.is_none() {
                        supposer(supposees, x, au_plus_bas, inconnu.le_debut_le_dit);
                    }
                }
                // Une ligne prevue aussi : la visee dit ce qu'elle suppose d'elle (`viser`), sans rien demander.
                inconnues.push(PlafondSuppose { rang: bruts.len(), limite: au_plus_bas, le_debut_le_dit: inconnu.le_debut_le_dit, paie: x });
                (None, None, Some(note))
            }
        };
        let compte = droit::allocation::salaire_limite(&[(brut, limite)], Coefficient::UN);
        *du_mois.entry(x.fin.mois_civil()).or_insert(Montant::ZERO) += compte;
        bruts.push((brut, limite));
        a_viser.push((**x, brut, limite));
        lignes.push(vec![Some(x.dates()), x.employeur.clone(), Some(euros(brut)), plafond_paie.map(euros), limite.map(euros), Some(euros(compte)), note]);
    }
    // LA PAIE DE CE QUI DEPASSE LA LIMITE D'UN MOIS sort du salaire de reference (annexes VIII et X, art. 12 §2,
    // `plafond-intermittents/unedic-annexe10-convention-20241115.txt` l. 513-516, `…annexe8…` l. 537 : « Sont également
    // exclues les rémunérations correspondant aux heures de travail effectuées au-delà des limites […]. Il en est de même
    // des rémunérations correspondant aux cachets effectués au-delà de 28 par mois. ») ; le texte ne dit pas comment la
    // separer du reste de la paie. L'estimation ne retire donc rien, et le dit, mois par mois, avec l'ordre de grandeur de
    // ce qui sortirait : la part du mois au prorata de ses heures (Léandre, 01/12/2026 : « assumer que notre montant,
    // c'est une estimation, en expliquant exactement d'où ça vient »).
    for m in p.mois() {
        let tout = m.heures + m.cachets * m.heures_par_cachet;
        let au_dela = tout - m.heures_equivalentes_retenues();
        // Un mois sans paie au salaire de reference n'a rien qui en sorte.
        let Some(brut) = du_mois.get(&m.mois).copied() else { continue };
        if au_dela.est_nul() || tout.est_nul() || brut.est_nul() {
            continue;
        }
        let heures = m.heures_au_dela() + m.heures_d_un_artiste_au_dela();
        let (quoi, de_ces) = match (m.cachets_au_dela().est_nul(), heures.est_nul()) {
            (true, _) => (format!("{} h dépassent la limite du mois", dit(heures.au_centieme())), "ces heures"),
            (false, true) => (format!("{} cachets dépassent la limite du mois", dit(m.cachets_au_dela())), "ces cachets"),
            (false, false) => (format!("{} cachets et {} h dépassent les limites du mois", dit(m.cachets_au_dela()), dit(heures.au_centieme())), "ces cachets et de ces heures"),
        };
        notes.push(format!(
            "En {}, {} : la paie de {} (environ {} sur {}, au prorata des heures) compte encore dans votre salaire de référence. France Travail l'enlève : votre allocation peut être plus basse que cette estimation.",
            m.mois.libelle(socle::mois::Graphie::Accentuee),
            quoi,
            de_ces,
            environ(brut.prorata(au_dela, tout)),
            environ(brut)
        ));
    }
    let total: Montant = bruts.iter().fold(Montant::ZERO, |a, (b, _)| a + *b);
    let refaire = SalaireEstime { bruts, nht, plafond, annuel };
    let (sr, de_la_partie_a) = refaire.de_reference(Coefficient::UN);
    let e = t.estimer(annexe, de_la_partie_a, nht, plafond);
    let borne = match e.borne {
        Some(BorneDeLAllocation::Plancher) => format!(" ; le calcul donne {}, le plancher de l'annexe est de {}", euros(e.calculee), euros(e.plancher)),
        Some(BorneDeLAllocation::Plafond) => format!(" ; le calcul donne {}, le plafond est de {}", euros(e.calculee), euros(e.plafond)),
        None => String::new(),
    };
    let limitee = if sr < total { format!(" ; les paies ne comptent qu'à {} fois leur plafond : {} de salaire, {} retenus", fois, euros(total), euros(sr)) } else { String::new() };
    precisions.push(format!(
        "{} : A {} pour {} de salaire {}de référence, B {} pour {} h, C {}{}{}.",
        annexe_dite(annexe),
        euros(e.a),
        euros(de_la_partie_a),
        if annuel.is_some() { "annuel " } else { "" },
        euros(e.b),
        dit(nht.au_centieme()),
        euros(e.c),
        borne,
        limitee
    ));
    // EN BREF (Léandre, 28/11/2026 : « C'est beaucoup trop bavard ») : le salaire de reference, l'allocation par jour,
    // et ce qui la rend approchee.
    let n = lignes.len();
    let mut resume = vec![match (n, sr < total) {
        (0, _) => format!("Salaire de référence : {}, aucune paie ne dit son brut.", euros(sr)),
        (1, true) => format!("Salaire de référence : {}, votre paie ({}), comptée à {} fois son plafond au plus.", euros(sr), euros(total), fois),
        (1, false) => format!("Salaire de référence : {}, votre paie.", euros(sr)),
        (_, true) => format!("Salaire de référence : {}, vos {} paies ({}), chacune comptée à {} fois son plafond au plus.", euros(sr), n, euros(total), fois),
        (_, false) => format!("Salaire de référence : {}, vos {} paies.", euros(sr), n),
    }];
    if let Some(a) = &annuel {
        let (periode, conges) = a.jours();
        resume.push(format!(
            "Ramené à l'année : {} sur les {} hors congé, pour {}, soit {}.",
            euros(sr),
            periode.sans(conges),
            periode,
            euros(de_la_partie_a)
        ));
    }
    // Les trois parts de la formule (art. 16) : celle du salaire, celle des heures, la part fixe.
    let par_jour = format!(
        "Par jour : {} pour votre salaire, {} pour vos heures et {} de part fixe, soit {}",
        euros(e.a),
        euros(e.b),
        euros(e.c),
        euros(e.calculee)
    );
    resume.push(match e.borne {
        Some(BorneDeLAllocation::Plancher) => format!("{}, relevés au plancher de {}.", par_jour, euros(e.plancher)),
        Some(BorneDeLAllocation::Plafond) => format!("{}, ramenés au plafond de {}.", par_jour, euros(e.plafond)),
        None => format!("{}.", par_jour),
    });
    let (_, _, apres) = droit::annee_de_chomage::participation_retraite(t, annexe, de_la_partie_a, heures_du_salaire_journalier(aff), e.retenue)?;
    resume.push(format!("Moins {} de participation retraite : {} par jour.", euros(e.retenue - apres), euros(apres)));
    // Approchee : une paie au plafond inconnu dont le brut pourrait passer sa limite, et que l'estimation compte entiere.
    if !approchees.is_empty() {
        let toutes_prevues = approchees.iter().all(|prevue| *prevue);
        resume.push(match (toutes_prevues, approchees.len()) {
            (true, _) => "Montant approché, faute de bulletins.".to_string(),
            (false, 1) => "Montant approché : le plafond d'une paie ne se connaît pas.".to_string(),
            (false, k) => format!("Montant approché : le plafond de {} paies ne se connaît pas.", k),
        });
    }
    let visee = match visee {
        Some(v) => Some(viser(t, annexe, v, sr, refaire.annuel, nht, heures_du_salaire_journalier(aff), plafond, &refaire.bruts, &a_viser, &inconnues, supposees)?),
        None => None,
    };
    let estimation = EstimationDite {
        annexe: annexe_dite(annexe),
        a: e.a,
        b: e.b,
        c: e.c,
        calculee: e.calculee,
        salaire_de_reference: de_la_partie_a,
        retenue: e.retenue,
        resume,
        paies: tableau_du_salaire(lignes),
        refaire,
    };
    Ok(Ok((estimation, visee)))
}

/// LA PAIE `x`, QUE L'ESTIMATION SUPPOSE NON LIMITEE, dans `supposees` (`estimer`) : la plus basse de ses limites
/// possibles, d'une annexe a l'autre (`limite`, aucune quand elle ne se connait pas), et si le debut de son contrat dirait
/// son plafond.
fn supposer(supposees: &mut BTreeMap<String, (Option<Montant>, bool)>, x: &PaieComptee, limite: Option<Montant>, le_debut_le_dit: bool) {
    let deja = supposees.entry(x.id.clone()).or_insert((limite, le_debut_le_dit));
    deja.0 = match (deja.0, limite) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    deja.1 |= le_debut_le_dit;
}

/// UNE PAIE DONT LE PLAFOND NE SE CONNAIT PAS, QUI COMPTE ENTIERE : `rang`, sa place parmi les bruts de l'annexe ;
/// `limite`, quatre fois le plus bas plafond qu'elle puisse avoir (`plafond_le_plus_bas` ; aucune quand il ne se connait
/// pas) ; si le debut de son contrat dirait son plafond. Au-dessus de cette limite, brute ou augmentee pour une
/// allocation visee, elle peut etre limitee : l'estimation suppose qu'elle ne l'est pas (`supposer`).
struct PlafondSuppose<'a> {
    rang: usize,
    limite: Option<Montant>,
    le_debut_le_dit: bool,
    paie: &'a PaieComptee,
}

/// CE QUE L'ALLOCATION `v` DEMANDE SOUS L'ANNEXE `annexe` : le salaire de reference, chaque paie augmentee dans la meme
/// proportion (son brut vise), ce que cela fait par cachet et de l'heure, et ce qui arrete la hausse : la limite des
/// paies (art. 11 §3), ou le plafond de l'allocation (art. 16), celle des deux qui vient la premiere.
#[allow(clippy::too_many_arguments)]
fn viser(
    t: &Allocation,
    annexe: AnnexeChomage,
    v: Montant,
    sr: Montant,
    annuel: Option<droit::allocation::SalaireAnnuel>,
    nht: Heures,
    heures_sjm: Heures,
    plafond: Montant,
    bruts: &[(Montant, Option<Montant>)],
    a_viser: &[(&PaieComptee, Montant, Option<Montant>)],
    inconnues: &[PlafondSuppose],
    supposees: &mut BTreeMap<String, (Option<Montant>, bool)>,
) -> R<ViseeCalculee> {
    let au_plus = droit::allocation::salaire_au_plus(bruts);
    // Les salaires se disent en salaire de reference, celui des paies ; la partie A prend le salaire annuel de reference
    // quand il s'applique (art. 11 §2) : l'un se ramene a l'autre.
    let vers_a = |s: Montant| match &annuel {
        Some(a) => a.du_salaire(s),
        None => s,
    };
    let depuis_a = |s: Montant| match &annuel {
        Some(a) => a.salaire_pour(s),
        None => s,
    };
    let aj_de = |s: Montant| t.estimer(annexe, vers_a(s), nht, plafond).retenue;
    // L'allocation d'un jour telle qu'elle se dit partout, apres la participation retraite (`par_jour_dit`) : c'est
    // elle que la personne vise.
    let apres_de = |s: Montant| -> R<Montant> { Ok(droit::annee_de_chomage::participation_retraite(t, annexe, vers_a(s), heures_sjm, aj_de(s))?.2) };
    let pour_le_plafond = match t.salaire_vise(annexe, plafond, nht, plafond)? {
        Visee::Salaire(s) => Some(depuis_a(s)),
        Visee::DesLePlancher | Visee::SansSalaire | Visee::AuDelaDuPlafond => None,
    };
    // Le plafond se dit sur la base de la visee, apres la participation retraite : celle du salaire qui y mene ; sans ce
    // salaire, le plafond se dit tel quel, et sa base avec lui.
    let fois = socle::texte::virgule(t.limite_du_salaire.plafonds_par_paie);
    let arret = match (au_plus, pour_le_plafond) {
        (Some(m), Some(s)) if m < s => format!(
            "Ce qui arrête la hausse, c'est la limite des paies : chacune ne compte qu'à {} fois son plafond, soit au plus {} de salaire de référence et {} par jour, avant le plafond de {} par jour.",
            fois,
            euros(m),
            euros(apres_de(m)?),
            euros(apres_de(s)?)
        ),
        (_, Some(s)) => format!("Au-delà de {} par jour, le plafond, l'allocation ne monte plus : il y faut {} de salaire de référence.", euros(apres_de(s)?), euros(s)),
        (Some(m), None) => format!(
            "Les paies ne comptent qu'à {} fois leur plafond : au plus {} de salaire de référence, soit {} par jour.",
            fois,
            euros(m),
            euros(apres_de(m)?)
        ),
        (None, None) => format!("Le plafond de l'allocation est de {} par jour avant la participation retraite.", euros(plafond)),
    };
    let vide = |reponse: String| ViseeCalculee { reponse, arret: arret.clone(), par_paie: BTreeMap::new() };
    // L'allocation brute qui donne `v` apres la participation retraite : la participation depend du salaire qui y mene,
    // et ce salaire de l'allocation brute ; on les ajuste l'un a l'autre jusqu'au centime (la participation n'est que
    // quelques pour cent du salaire journalier : chaque tour divise l'ecart). Une allocation brute au plancher (ou que
    // les parties B et C donnent seules) ne demande aucun salaire : la personne l'a deja si, apres sa participation, elle
    // atteint la visee ; sinon, la participation la fait passer dessous, et la visee demande une brute au-dessus du
    // plancher, ou il faut un salaire.
    let deja = apres_de(sr)?;
    let plancher = t.formule(annexe).plancher;
    let mut brute = v;
    for _ in 0..20 {
        let suivante = match t.salaire_vise(annexe, brute, nht, plafond)? {
            Visee::Salaire(s) => {
                let s = depuis_a(s);
                (v + aj_de(s) - apres_de(s)?).au_centime()
            }
            Visee::AuDelaDuPlafond => break,
            Visee::DesLePlancher | Visee::SansSalaire if deja >= v => return Ok(vide(format!("Vous avez déjà {} par jour.", euros(deja)))),
            Visee::DesLePlancher | Visee::SansSalaire => (brute + (v - deja)).max(plancher + Montant::UN_CENTIME),
        };
        if suivante == brute {
            break;
        }
        brute = suivante;
    }
    let cible = match t.salaire_vise(annexe, brute, nht, plafond)? {
        Visee::Salaire(s) => depuis_a(s),
        Visee::AuDelaDuPlafond => return Ok(vide(format!("{} par jour dépasse le plafond de l'allocation : aucun salaire n'y mène. Visez une allocation plus basse.", euros(v)))),
        Visee::DesLePlancher | Visee::SansSalaire if deja >= v => return Ok(vide(format!("Vous avez déjà {} par jour.", euros(deja)))),
        Visee::DesLePlancher | Visee::SansSalaire => return Ok(vide(format!("Vous avez {} par jour ; {} par jour ne s'estime pas depuis vos paies.", euros(deja), euros(v)))),
    };
    let Some(k) = droit::allocation::facteur_vise(bruts, cible) else {
        return Ok(match au_plus {
            Some(m) if m < cible => vide(format!(
                "Il faudrait {} de salaire de référence ; la limite des paies l'arrête à {}, soit {} par jour.",
                euros(cible),
                euros(m),
                euros(apres_de(m)?)
            )),
            _ => vide(format!("Il faudrait {} de salaire de référence ; les paies de la période comptée n'ont aucun brut à augmenter.", euros(cible))),
        });
    };
    // Une paie dont le plafond ne se connait pas, augmentee au-dela de la plus basse limite qu'elle puisse avoir : la
    // visee suppose qu'elle ne la passe pas, et le dit avec ce qui arrete la hausse.
    let mut suppose = false;
    for s in inconnues.iter().filter(|s| bruts.get(s.rang).is_some_and(|(b, _)| s.limite.is_none_or(|l| *b * k > l))) {
        // Une ligne prevue ne dit que sa fin : rien ne se demande pour elle (Léandre, 27/11/2026).
        if s.paie.prevue.is_none() {
            supposer(supposees, s.paie, s.limite, s.le_debut_le_dit);
        }
        suppose = true;
    }
    let arret = match suppose {
        true => format!("{} Le calcul suppose que ces paies ne sont pas limitées.", arret),
        false => arret,
    };
    let atteinte = apres_de(cible)?;
    // Chaque paie augmentee dans la meme proportion : son brut vise (la colonne du tableau des paies) ; et ce que cela
    // fait par cachet (les paies faites de cachets seuls) et de l'heure (celles faites d'heures seules), aujourd'hui et
    // pour l'allocation visee (Léandre, 27/11/2026 : « on donne les deux montants »).
    let mut par_paie = BTreeMap::new();
    let (mut en_cachets, mut vise_en_cachets, mut cachets) = (Montant::ZERO, Montant::ZERO, Cachets::ZERO);
    let (mut en_heures, mut vise_en_heures, mut heures) = (Montant::ZERO, Montant::ZERO, Heures::ZERO);
    for (x, brut, _) in a_viser {
        let brut_vise = (*brut * k).au_centime();
        par_paie.insert(x.id.clone(), brut_vise);
        let (c, h) = (x.cachets.into_iter().sum::<Cachets>(), x.heures.into_iter().sum::<Heures>());
        if h.est_nul() && !c.est_nul() {
            (en_cachets, vise_en_cachets, cachets) = (en_cachets + *brut, vise_en_cachets + brut_vise, cachets + c);
        } else if c.est_nul() && !h.est_nul() {
            (en_heures, vise_en_heures, heures) = (en_heures + *brut, vise_en_heures + brut_vise, heures + h);
        }
    }
    let dits = |en_cachets: Montant, en_heures: Montant| -> Vec<String> {
        let cachet = (!cachets.est_nul()).then(|| format!("{} par cachet", euros(en_cachets.prorata(Cachets::UN, cachets).au_centime())));
        let heure = en_heures.par_heure(heures).map(|m| format!("{} de l'heure", euros(m)));
        cachet.into_iter().chain(heure).collect()
    };
    let vises = dits(vise_en_cachets, vise_en_heures);
    let aujourdhui = dits(en_cachets, en_heures);
    let reponse = match vises.is_empty() {
        false => format!("Il faudrait {}, sur vos paies de la période comptée (aujourd'hui : {}).", vises.join(", ou "), aujourdhui.join(", ")),
        true => format!("Il faudrait {} de salaire de référence sur vos paies de la période comptée (aujourd'hui : {}).", euros(cible), euros(sr)),
    };
    let (sens, ecart) = if k >= Coefficient::UN { ("augmentée", k - Coefficient::UN) } else { ("baissée", Coefficient::UN - k) };
    let arret = format!(
        "Pour {} par jour, il faut {} de salaire de référence au lieu de {}, chaque paie {} de {} % ; l'allocation serait de {}. {}",
        euros(v),
        euros(cible),
        euros(sr),
        sens,
        dit(ecart.en_taux().au_pair(1)),
        euros(atteinte),
        arret
    );
    Ok(ViseeCalculee { reponse, arret, par_paie })
}

// ------------------------------------------------------------------ l'annee de chomage qui vient

/// Le titre du bloc, et de ses parties (la maquette de Léandre, 27/11/2026).
const L_ANNEE: &str = "Votre année de chômage";
const SANS_TRAVAIL: &str = "Sans aucun travail";
const UN_JOUR_DE_TRAVAIL: &str = "Ce que vous rapporte un jour de travail";
const COMME_LA_DERNIERE: &str = "Si l'année qui vient ressemble à la dernière";

/// Un montant « environ », a l'euro : « 21 081 € ».
fn environ(m: Montant) -> String {
    format!("{}\u{a0}€", socle::texte::par_milliers(m.a_l_euro()))
}

/// Des jours tels qu'on les lit (« 19,56 »).
fn jours_dits(j: Jours) -> String {
    socle::texte::virgule(j.a_deux_decimales())
}

/// Des jours qu'un calcul retire : « − 7 », ou « 0 ».
fn moins(j: Jours) -> String {
    match j.est_nul() {
        true => "0".to_string(),
        false => format!("−\u{a0}{}", jours_dits(j)),
    }
}

/// Un taux en points tel qu'on le lit : « 6,2 % ».
fn taux_dit(t: socle::grandeurs::Taux) -> String {
    format!("{}\u{a0}%", socle::texte::virgule(t))
}

/// CE QUI MANQUE A L'ANNEE, en une phrase (`droit::annee_de_chomage::ManqueDeLAnnee`) : le calcul dit ce qu'il ne peut
/// pas dire, et son chomage est « au plus ».
fn manque_dit(t: &Allocation, m: &ManqueDeLAnnee, fin: Jour) -> String {
    match m {
        ManqueDeLAnnee::JoursTravailles => "La franchise de congés payés ne se compte pas : une paie ne dit pas ses jours de travail, ou sa nature ; le chômage dit est au plus.".to_string(),
        ManqueDeLAnnee::DelaiDAttente => format!("Le délai d'attente ne se compte pas : il est de {} jours si aucun ne vous a été appliqué dans les {} ; le chômage dit est au plus.", jours_dits(t.delai_d_attente.jours), t.delai_d_attente.sur),
        ManqueDeLAnnee::SalairesDeLaPeriode => "La franchise de salaires ne se compte pas : une paie de la période comptée ne dit pas son brut ; le chômage dit est au plus.".to_string(),
        ManqueDeLAnnee::Smic => format!("La franchise de salaires ne se compte pas : le SMIC du {} manque ; le chômage dit est au plus.", fin.jj_mm_aaaa()),
        ManqueDeLAnnee::SalaireDuMois(mois) => format!(
            "En {}, une paie ne dit pas son brut : le plafond du cumul ne se compte pas, et le chômage du mois est au plus.",
            mois.libelle(socle::mois::Graphie::Accentuee)
        ),
        ManqueDeLAnnee::PlafondDeLAnnee(an) => format!(
            "Le plafond de la Sécurité sociale de {} manque : le plafond du cumul ne se compte pas en {}, et le chômage d'un mois travaillé est au plus.",
            an, an
        ),
    }
}

/// CE QUE LA DATE ANNIVERSAIRE DITE FAIT AU DEBUT DE L'ANNEE ET A SON DELAI D'ATTENTE (`droit::annee_de_chomage`) ; rien
/// sans date anniversaire, ni quand le delai ne se compte pas (`manque_dit` le dit).
fn delai_dit(t: &Allocation, o: &OuvertureDesDroits, a: &droit::annee_de_chomage::AnneeDeChomage) -> Option<String> {
    let da = o.anniversaire?;
    match a.delai? {
        // A la readmission a la date anniversaire, le guide de France Travail (exemple 9) n'applique pas de delai ; mais
        // il s'applique quand aucun ne l'a ete dans les douze mois (art. 22), ce que la date ne dit pas : la phrase le
        // dit sous condition.
        d if d.est_nul() => Some(format!(
            "Avec votre date anniversaire du {}, l'année commence le {}. Délai d'attente : {} jours si aucun ne vous a été appliqué dans les {} ; il n'est pas compté ici.",
            da.jj_mm_aaaa(),
            a.periode.debut().jj_mm_aaaa(),
            jours_dits(t.delai_d_attente.jours),
            t.delai_d_attente.sur
        )),
        d => Some(format!("Avec votre date anniversaire du {}, un délai d'attente de {} jours s'applique.", da.jj_mm_aaaa(), jours_dits(d))),
    }
}

/// UN EXEMPLE DE TRAVAIL (art. 30), payé `salaire` brut : `quoi` (son titre), ce qu'il rapporte (le salaire, le chomage
/// en moins ce mois-la, la difference), et son detail (ses heures `heures`, decrites par `detail`, ses jours de chomage
/// en moins, ce qu'ils valent, et la difference).
fn exemple_de_jours(t: &Allocation, annexe: AnnexeChomage, jour: &AllocationDuJour, quoi: String, detail: String, heures: Heures, salaire: Montant) -> R<ExempleDit> {
    let a = t.activite(annexe);
    let activite = droit::annee_de_chomage::activite_du_mois(t, annexe, Jours::ZERO, heures)?;
    let (jt, en_moins) = (activite.jours_de_travail, activite.retires);
    // Le chomage en moins, sur la base du haut : apres la participation retraite, avant la CSG et la CRDS.
    let en_moins_vaut = jour.pour_les_jours(en_moins);
    let chomage = format!("−\u{a0}{}", euros(en_moins_vaut));
    // Ce que la personne y gagne ; quand le chomage en moins passe le salaire, ce qu'elle y perd, sans signe (Leandre,
    // 28/11/2026 : « Vous perdez il faut écrire »).
    let g = salaire - en_moins_vaut;
    let (bilan, gain) = match g < Montant::ZERO {
        true => ("Vous perdez", euros(g.abs())),
        false => ("Vous gagnez", format!("+\u{a0}{}", euros(g))),
    };
    Ok(ExempleDit {
        titre: quoi,
        calcul: CalculDit {
            lignes: vec![("Salaire brut".to_string(), format!("+\u{a0}{}", euros(salaire))), ("Chômage en moins ce mois-là".to_string(), chomage.clone())],
            total: (bilan.to_string(), gain),
        },
        detail: vec![
            format!("{} : {}, soit {} jour{} de travail ({} ÷ {}).", detail, socle::texte::heures(heures), jours_dits(jt), if socle::texte::au_pluriel(jt) { "s" } else { "" }, socle::texte::virgule(heures), socle::texte::virgule(a.heures_par_jour)),
            format!(
                "{} × {} = {} jours de chômage en moins, à {} par jour : {}.",
                jours_dits(jt),
                socle::texte::virgule(a.coefficient),
                jours_dits(en_moins),
                euros(jour.apres_participation()),
                chomage
            ),
        ],
    })
}

/// CE QUE L'ANNEE AVEC CE TRAVAIL DONNE DE PLUS, en une phrase, aux deux bouts de la fourchette du taux de CSG : de plus
/// que sans travailler (`ecart`, `ecart_haut` : le salaire brut et le chomage avec ce travail, moins le chomage sans
/// travail `sans` ; « de moins » quand il donne moins), et de plus que sans le chomage (`avec` : le chomage avec ce
/// travail, face au salaire brut de l'annee `brut` ; Léandre, 28/11/2026 : « je trouve ça bien d'écrire aussi sans le
/// chômage vu qu'on écrit sans le travail »).
fn de_plus_dit((ecart, ecart_haut): (Montant, Montant), sans: String, (avec, avec_haut): (Montant, Montant), brut: Montant) -> String {
    let travail = match ecart.min(ecart_haut) >= Montant::ZERO {
        true => format!("{} de plus que sans travailler ({})", bouts(ecart, ecart_haut, environ), sans),
        false if ecart.max(ecart_haut) <= Montant::ZERO => format!("{} de moins que sans travailler ({})", bouts(ecart.abs(), ecart_haut.abs(), environ), sans),
        false => {
            let signe = |m: Montant| match m < Montant::ZERO {
                true => format!("−\u{a0}{}", environ(m.abs())),
                false => format!("+\u{a0}{}", environ(m)),
            };
            format!("de {} à {} par rapport à sans travailler ({})", signe(ecart.min(ecart_haut)), signe(ecart.max(ecart_haut)), sans)
        }
    };
    format!("Soit {}, et {} de plus que sans le chômage ({}).", travail, bouts(avec, avec_haut, environ), environ(brut))
}

/// LE SALAIRE BRUT MOYEN DE LA PERSONNE, lu sur ses paies `paies` qui disent leur brut (comme `viser`) : par cachet (le
/// brut des paies faites de cachets seuls sur leurs cachets) et de l'heure (le brut des paies faites d'heures seules sur
/// leurs heures) ; aucun quand aucune paie de cette sorte ne dit son brut. Chacun avec le brut et ce qu'il divise.
#[allow(clippy::type_complexity)]
fn salaires_moyens(paies: &[&PaieComptee]) -> (Option<(Montant, Montant, Cachets)>, Option<(socle::grandeurs::MontantUnitaire, Montant, Heures)>) {
    let (mut en_cachets, mut cachets) = (Montant::ZERO, Cachets::ZERO);
    let (mut en_heures, mut heures) = (Montant::ZERO, Heures::ZERO);
    // L'enseignement sort du salaire de reference, comme dans `estimer` : son prix n'est pas celui d'une repetition.
    for p in paies.iter().filter(|p| !p.d_enseignement()) {
        let Some(brut) = p.brut else { continue };
        let (c, h) = (p.cachets.into_iter().sum::<Cachets>(), p.heures.into_iter().sum::<Heures>());
        if h.est_nul() && !c.est_nul() {
            (en_cachets, cachets) = (en_cachets + brut, cachets + c);
        } else if c.est_nul() && !h.est_nul() {
            (en_heures, heures) = (en_heures + brut, heures + h);
        }
    }
    (
        (!cachets.est_nul()).then(|| (en_cachets.prorata(Cachets::UN, cachets).au_centime(), en_cachets, cachets)),
        en_heures.par_heure(heures).map(|u| (u.au_centime(), en_heures, heures)),
    )
}

/// LES HEURES DU SALAIRE JOURNALIER MOYEN (art. 19) : « En cas de prise en compte d'un salaire annuel de référence, le
/// nombre d'heures fixé au dénominateur tient compte des périodes assimilées à raison de cinq heures par jour »
/// (`Position::heures_travaillees`) ; sinon, les heures de travail.
fn heures_du_salaire_journalier(aff: &Affiliation) -> Heures {
    match droit::allocation::SalaireAnnuel::de(aff.position.periode.duree(), aff.position.jours_du_salaire_annuel()) {
        Some(_) => aff.position.heures_travaillees(),
        None => aff.position.heures_montant(),
    }
}

/// L'ALLOCATION D'UN JOUR TELLE QU'ELLE SE DIT, partout (Léandre, 04/12/2026 : un seul montant par jour) : apres la
/// participation retraite (art. 19, `droit::annee_de_chomage::participation_retraite`), avant la CSG et la CRDS, qui
/// dependent du revenu de la personne.
fn par_jour_dit(t: &Allocation, annexe: AnnexeChomage, e: &EstimationDite, aff: &Affiliation) -> R<Montant> {
    Ok(droit::annee_de_chomage::participation_retraite(t, annexe, e.salaire_de_reference, heures_du_salaire_journalier(aff), e.retenue)?.2)
}

/// Un montant, ou les deux bouts de la fourchette du taux de CSG quand ils different (« 80,12 € à 85,90 € »).
fn bouts(a: Montant, b: Montant, dire: fn(Montant) -> String) -> String {
    match a == b {
        true => dire(a),
        false => format!("{} à {}", dire(a.min(b)), dire(a.max(b))),
    }
}

/// L'ANNEE DE CHOMAGE QUI VIENT, de l'annexe `annexe` et de son estimation `e` sur la fenetre de `aff` et ses paies `paies`
/// (`droit::annee_de_chomage`), telle que l'ecran la dit (`AnneeDite`), et la phrase de la reponse ; aucune : la date
/// anniversaire dite tombe au terme des douze mois qui suivent la derniere fin de contrat, ou apres. L'ouverture : les
/// salaires de toute la periode (art. 21 §1 b : toutes ses paies, quel que soit le regime ; aucune quand une paie ne dit pas
/// son brut), ses jours de travail (art. 21 §1 a : ceux de l'AEM, que dit la piece ; aucun quand une paie des pieces ne les
/// dit pas ; une ligne prevue, qui ne les dit jamais, les compte environ, `droit::annee_de_chomage::jours_travailles_environ`,
/// par mois et par annexe, hors enseignement : le guide ne retient que les « périodes d'emploi relevant exclusivement des
/// annexes 8 et 10 », p. 14), le SMIC de son dernier jour (`smic_horaire` du bareme livre), la date anniversaire que la
/// charge dit. Le meme travail aux memes mois : chaque paie de la fenetre au mois ou son contrat finit, douze mois plus
/// tard ; ses heures, ses cachets aux heures du catalogue des rubriques (`Constantes::heures_par_cachet`) et
/// l'enseignement compris ; la formation, qu'on suit, n'est pas un travail et ne retire rien (art. 30 : « les heures de
/// travail effectuées »).
fn annee_dite(t: &Allocation, annexe: AnnexeChomage, base: Option<AnnexeChomage>, e: &EstimationDite, aff: &Affiliation, paies: &[&PaieComptee], ecartees: &Ecartees) -> R<Option<(AnneeDite, String, Option<CoutDuTravailDit>)>> {
    let c = &ecartees.lue;
    use socle::ecriture::ValeurDeCase;
    use socle::liste::ListeFermee;
    let fin = aff.position.periode.fin();
    let ar = &t.activite_reprise;
    let hpc = aff.position.constantes.heures_par_cachet;
    let a = t.activite(annexe);
    let salaires = paies.iter().try_fold(Montant::ZERO, |s, p| p.brut.map(|b| s + b));
    // Les jours de travail : ceux des pieces, exacts ; ceux des lignes prevues, environ, par mois et par annexe.
    let mut des_pieces = Some(Jours::ZERO);
    let mut des_lignes: Vec<(socle::mois::Mois, Option<AnnexeChomage>, Heures)> = Vec::new();
    for p in paies {
        match p.prevue {
            None => des_pieces = des_pieces.and_then(|s| p.jours.map(|j| s + j)),
            Some(_) => {
                let h = p.cachets.into_iter().sum::<Cachets>() * hpc + p.heures.into_iter().sum::<Heures>() - p.enseignement.into_iter().sum::<Heures>();
                // Une ligne d'enseignement ou de formation n'a pas d'heures des annexes : elle n'a pas de jours.
                if h.est_nul() {
                    continue;
                }
                let cle = (p.fin.mois_civil(), p.annexe_ou(base));
                match des_lignes.iter_mut().find(|(m, x, _)| (*m, *x) == cle) {
                    Some((_, _, total)) => *total += h,
                    None => des_lignes.push((cle.0, cle.1, h)),
                }
            }
        }
    }
    // Une ligne prevue dont l'annexe n'est pas dite ne compte pas ses jours.
    let mut des_lignes_environ = Some(Jours::ZERO);
    for (_, x, h) in &des_lignes {
        des_lignes_environ = match (des_lignes_environ, x) {
            (Some(s), Some(x)) => Some(s + droit::annee_de_chomage::jours_travailles_environ(t, *x, *h)?),
            _ => None,
        };
    }
    let jours_travailles = match (des_pieces, des_lignes_environ) {
        (Some(p), Some(l)) => Some(p + l),
        _ => None,
    };
    let jours_environ = !des_lignes.is_empty();
    let smic = droit::contexte::socle_livre_au(&fin)?.ok().and_then(|p| droit::contexte::smic_en_vigueur(&p.smic_horaire, &fin)).map(|(_, v)| v);
    let o = OuvertureDesDroits {
        annexe,
        allocation: e.retenue,
        salaire_de_reference: e.salaire_de_reference,
        heures: heures_du_salaire_journalier(aff),
        fin,
        anniversaire: c.anniversaire,
        salaires_de_la_periode: salaires,
        jours_travailles,
        smic_horaire: smic,
        csg: None,
    };
    // LE TAUX DE CSG ne joue que quand l'allocation brute passe le plancher (circulaire Unedic 2026-06, exemple 20) :
    // dessous, sa case n'existe pas, et un taux envoye ne change rien ; dessus, le taux dit donne le chiffre exact, et sans
    // lui l'annee se compte aux deux bouts de la fourchette (Léandre, 28/11/2026 : « Mais donne quand même un chiffre »).
    let k = &t.contributions;
    let joue = k.jouent(e.retenue);
    let [plein, exonere] = TauxDeCsg::FOURCHETTE;
    let (taux_bas, taux_haut) = match (joue, c.csg) {
        (false, _) => (None, None),
        (true, Some(x)) => (Some(x), Some(x)),
        (true, None) => (Some(plein), Some(exonere)),
    };
    let fourchette = taux_bas != taux_haut;
    let (o_bas, o_haut) = (OuvertureDesDroits { csg: taux_bas, ..o.clone() }, OuvertureDesDroits { csg: taux_haut, ..o });
    let o = &o_bas;
    let pmss = droit::annee_de_chomage::plafond_mensuel_livre;
    // L'annee aux deux bouts (le meme, quand le taux est dit ou ne joue pas) : ses jours ne dependent pas du taux.
    let aux_bouts = |travail: &[TravailDuMois]| -> R<Option<(droit::annee_de_chomage::AnneeDeChomage, droit::annee_de_chomage::AnneeDeChomage)>> {
        let Some(bas) = droit::annee_de_chomage::annee(t, &o_bas, travail, &pmss)? else { return Ok(None) };
        let haut = match fourchette {
            true => droit::annee_de_chomage::annee(t, &o_haut, travail, &pmss)?.ok_or_else(|| socle::fichiers::absent("l'année au taux exonéré"))?,
            false => bas.clone(),
        };
        Ok(Some((bas, haut)))
    };
    let Some((sans, sans_haut)) = aux_bouts(&[])? else { return Ok(None) };
    let mut travail = Vec::new();
    let (mut cachets, mut heures) = (Cachets::ZERO, Heures::ZERO);
    for p in paies {
        let (cs, hs) = (p.cachets.into_iter().sum::<Cachets>(), p.heures.into_iter().sum::<Heures>());
        let h = cs * hpc + hs;
        if h.est_nul() {
            continue;
        }
        (cachets, heures) = (cachets + cs, heures + hs);
        travail.push(TravailDuMois { mois: droit::annee_de_chomage::date_anniversaire(p.fin)?.mois_civil(), heures: h, salaire: p.brut });
    }
    let comme = match travail.is_empty() {
        true => None,
        // Le meme travail se dit avant la CSG et la CRDS, comme le chiffre : le taux n'y change rien.
        false => droit::annee_de_chomage::annee(t, &o_bas, &travail, &pmss)?,
    };
    let jour = &sans.jour;
    let au_plus = !sans.manques.is_empty();
    // LE CHIFFRE DE L'ANNEE, sur la base de l'allocation d'un jour telle qu'elle se dit partout (`par_jour_dit`) : apres
    // la participation retraite, avant la CSG et la CRDS ; ses jours payes fois ce montant (`sous`), au centime pres de
    // chaque mois.
    let chiffre = environ(sans.apres_participation());
    let phrase = format!("Sans travailler, {} {} sur l'année qui vient", if au_plus { "au plus" } else { "environ" }, chiffre);
    let chiffre = match au_plus {
        true => format!("au plus {}", chiffre),
        false => chiffre,
    };
    // SANS AUCUN TRAVAIL : les jours payes, puis le montant.
    let somme = |f: fn(&droit::annee_de_chomage::MoisDeChomage) -> Jours| -> Jours { sans.mois.iter().map(f).sum() };
    let mut precisions = Vec::new();
    let conges = match (&sans.conges, jours_travailles) {
        (Some(f), Some(jt)) => {
            precisions.push(format!("Franchise congés payés : vos {}{} jours de travail ont acquis {} jours de congés.", if jours_environ { "environ " } else { "" }, jours_dits(jt), jours_dits(f.jours)));
            ("Franchise congés payés".to_string(), moins(somme(|m| m.conges)))
        }
        _ => ("Franchise congés payés".to_string(), "non comptée".to_string()),
    };
    let delai = match sans.delai {
        Some(_) => ("Délai d'attente".to_string(), moins(somme(|m| m.delai))),
        None => ("Délai d'attente".to_string(), "non compté".to_string()),
    };
    let franchise_salaires = match &sans.salaires {
        Some(f) => {
            precisions.push(format!(
                "Franchise salaires : {} jours, de vos salaires sur le SMIC mensuel de {}, et de votre salaire journalier moyen sur {} SMIC journaliers de {}, moins {} jours.",
                jours_dits(f.franchise.jours),
                euros(f.smic_mensuel),
                socle::texte::virgule(t.franchise_salaires.smic_journaliers),
                euros(f.smic_journalier),
                jours_dits(t.franchise_salaires.jours_deduits)
            ));
            ("Franchise salaires".to_string(), moins(somme(|m| m.franchise_salaires)))
        }
        None => ("Franchise salaires".to_string(), "non comptée".to_string()),
    };
    let jours = CalculDit {
        lignes: vec![
            (format!("Jours de l'année, du {} au {}", sans.periode.debut().jj_mm_aaaa(), sans.periode.fin().jj_mm_aaaa()), jours_dits(sans.jours())),
            delai,
            conges,
            franchise_salaires,
        ],
        total: ("Jours payés".to_string(), jours_dits(sans.jours_payes)),
    };
    precisions.push(format!(
        "Participation retraite : {} par jour, {} de votre salaire journalier moyen de {}, sans faire descendre l'allocation sous {}.",
        euros(jour.participation),
        taux_dit(t.participation.taux),
        euros(jour.salaire_journalier_moyen),
        euros(t.aj_minimale.montant)
    ));
    // LE MONTANT, sur la base du chiffre : l'allocation, moins la participation retraite ; la CSG et la CRDS, qui se
    // prennent ensuite, se disent sous lui, sans changer le chiffre.
    let lignes = vec![
        (format!("Allocation : {} jours à {}", jours_dits(sans.jours_payes), euros(jour.brute)), euros(sans.brute)),
        (format!("Participation retraite ({})", taux_dit(t.participation.taux)), format!("−\u{a0}{}", euros(sans.participation))),
    ];
    let total = match joue {
        true => "Sur l'année, avant la CSG et la CRDS",
        false => "Sur l'année",
    };
    let montant = CalculDit { lignes, total: (total.to_string(), euros(sans.apres_participation())) };
    // Sous le plancher, la CSG ne joue pas : aucune phrase n'en parle.
    let mut aide = Vec::new();
    if joue {
        aide.push(match (c.csg, fourchette) {
            (_, true) => format!(
                "La CSG et la CRDS se prennent ensuite, selon votre taux : de 0 à {} sur l'année. Choisissez votre taux ci-dessous.",
                euros(sans_haut.contributions.max(sans.contributions))
            ),
            (Some(TauxDeCsg::ExonereDeCsgEtDeCrds), false) => "Exonéré de CSG et de CRDS : ni l'une ni l'autre.".to_string(),
            (Some(TauxDeCsg::ExonereDeCsg), false) => format!(
                "Exonéré de CSG : la CRDS seule se prend ensuite, {} par jour, {} sur l'année.",
                euros(jour.contributions),
                euros(sans.contributions)
            ),
            (_, false) => format!("La CSG et la CRDS se prennent ensuite : {} par jour, {} sur l'année.", euros(jour.contributions), euros(sans.contributions)),
        });
        // La cotisation au regime local d'Alsace-Moselle (circulaire Unedic 2026-06, fiche 2, § 7) n'est pas comptee :
        // elle ne touche que les affilies a ce regime, et une case de plus pour eux seuls alourdirait la case de tous ; la
        // phrase le dit.
        if !matches!(c.csg, Some(TauxDeCsg::ExonereDeCsg | TauxDeCsg::ExonereDeCsgEtDeCrds)) {
            aide.push("La cotisation au régime local d'Alsace-Moselle n'est pas comptée : qui y est affilié la paie en plus, sur la même assiette que la CSG.".to_string());
        }
    }
    aide.push("Avant l'impôt sur le revenu.".to_string());
    if jours_environ && sans.conges.is_some() {
        precisions.push(format!(
            "La franchise de congés payés est environ : vos lignes prévues ne disent pas leurs jours de travail, comptés ici à {} heures par jour, un cachet pour {} ; les bulletins ou les attestations employeur les diraient.",
            socle::texte::virgule(a.heures_par_jour),
            socle::texte::heures(Cachets::UN * hpc)
        ));
    }
    aide.extend(delai_dit(t, o, &sans));
    aide.extend(sans.manques.iter().map(|m| manque_dit(t, m, fin)));
    let sans_travail = SansTravailDit {
        titre: SANS_TRAVAIL,
        chiffre,
        sous: format!(
            "{} jours payés à {} par jour{}",
            jours_dits(sans.jours_payes),
            euros(jour.apres_participation()),
            if joue { ", avant la CSG et la CRDS" } else { "" }
        ),
        calculs: vec![jours, montant],
        aide,
    };
    // CE QUE RAPPORTE UN JOUR DE TRAVAIL (art. 30), et ses exemples : un cachet et une journee de repetition pour un
    // artiste ; une journee pour un technicien, qui n'a pas de cachets.
    let journee_type = t.activite(AnnexeChomage::Viii).heures_par_jour;
    let journee = Jours::UN * journee_type;
    let mut regle_du_jour = format!(
        "Le chômage se compte en heures : toutes celles du mois, cachets et répétitions ensemble ; {} heures font un jour de travail, et chaque jour de travail fait {} jour de chômage en moins le même mois. À {} jours de travail dans le mois, rien n'est versé.",
        socle::texte::virgule(a.heures_par_jour),
        socle::texte::virgule(a.coefficient),
        jours_dits(a.jours_sans_allocation.nombre())
    );
    // Le salaire de chaque exemple : la moyenne de la personne, lue sur ses paies (Léandre, 28/11/2026 : « Pour un jour
    // travaillé : vous touchez 200 € du travail moins les 62 en moins du chômage ») ; un exemple dont le prix ne se lit
    // pas ne se montre pas.
    let (cachet_moyen, heure_moyenne) = salaires_moyens(paies);
    let mut exemples = Vec::new();
    let mut moyennes = Vec::new();
    if let (AnnexeChomage::X, Some((prix, brut, n))) = (annexe, cachet_moyen) {
        let cachet = Cachets::UN * hpc;
        exemples.push(exemple_de_jours(t, annexe, jour, format!("Un cachet à {} (votre cachet moyen)", euros(prix)), "Un cachet".to_string(), cachet, prix)?);
        moyennes.push(format!("{} par cachet ({} de brut pour {} cachet{})", euros(prix), euros(brut), socle::texte::virgule(n), if socle::texte::au_pluriel(n) { "s" } else { "" }));
    }
    if let Some((prix, brut, h)) = heure_moyenne {
        let titre = match annexe {
            AnnexeChomage::X => format!("Une journée de répétition de {} heures", socle::texte::virgule(journee_type)),
            AnnexeChomage::Viii => format!("Une journée de {} heures", socle::texte::virgule(journee_type)),
        };
        exemples.push(exemple_de_jours(t, annexe, jour, format!("{} (votre salaire moyen de l'heure, {})", titre, euros(prix)), "Une journée".to_string(), journee, journee * prix)?);
        moyennes.push(format!("{} de l'heure ({} de brut pour {})", euros(prix), euros(brut), socle::texte::heures(h)));
    }
    let rapporte = match exemples.is_empty() {
        true => None,
        false => {
            regle_du_jour.push_str(&format!(" Le salaire de chaque exemple est votre moyenne sur vos paies de la période comptée : {}.", moyennes.join(", et ")));
            precisions.push(regle_du_jour);
            Some(CeQueRapporteUnJourDit { titre: UN_JOUR_DE_TRAVAIL, exemples })
        }
    };
    // L'ANNEE SI ELLE RESSEMBLE A LA DERNIERE.
    let mut notes = Vec::new();
    precisions.push("Le travail d'un mois compte au mois où le contrat finit ; la formation qu'on suit n'est pas un travail et ne compte pas.".to_string());
    precisions.push("La franchise de congés payés compte les jours de travail de l'attestation employeur, pas les heures.".to_string());
    let comme = match comme {
        None => None,
        Some(cm) => {
            let mot =|n: Cachets, h: Heures| -> String {
                let c = (!n.est_nul()).then(|| format!("{} cachet{}", socle::texte::virgule(n), if socle::texte::au_pluriel(n) { "s" } else { "" }));
                let h = (!h.est_nul()).then(|| socle::texte::heures(h));
                c.into_iter().chain(h).collect::<Vec<_>>().join(" et ")
            };
            // Trois colonnes, qui tiennent sur un téléphone : le mois, son salaire brut, son chômage.
            let colonnes = vec![ColonneRendue::de_texte("Mois"), ColonneRendue::de_nombres("Salaire brut"), ColonneRendue::de_nombres("Chômage")];
            let mut rangees: Vec<RangeeRendue> = cm
                .mois
                .iter()
                .map(|m| RangeeRendue::de(SorteDeRangee::Ligne, vec![Some(m.mois.libelle(socle::mois::Graphie::Abregee)), m.salaire.map(euros), Some(euros(m.apres_participation()))]))
                .collect();
            let brut = cm.salaires();
            let (avec, sans_rien) = (cm.apres_participation(), sans.apres_participation());
            rangees.push(RangeeRendue::de(SorteDeRangee::TotalGeneral, vec![Some("Sur l'année".to_string()), brut.map(euros), Some(euros(avec))]));
            let barres = cm.mois.iter().map(|m| BarreDite { mois: m.mois.nom(socle::mois::Graphie::Abregee).to_string(), chomage: m.apres_participation(), salaire: m.salaire }).collect();
            // Le bilan : le salaire brut et le chomage avec ce travail, face au chomage sans travail (Léandre, 28/11/2026 :
            // « Il faut pas ce qu'on perd en total mais ce qu'on gagne »).
            let (calcul, bilan) = match brut {
                Some(b) => (
                    CalculDit {
                        lignes: vec![("Salaire brut de l'année".to_string(), euros(b)), ("Chômage avec ce travail".to_string(), euros(avec))],
                        total: ("Vous touchez".to_string(), euros(b + avec)),
                    },
                    de_plus_dit((b + avec - sans_rien, b + avec - sans_rien), environ(sans_rien), (avec, avec), b),
                ),
                None => (
                    CalculDit { lignes: vec![("Chômage sans travailler".to_string(), euros(sans_rien))], total: ("Chômage avec ce travail".to_string(), euros(avec)) },
                    "Une paie ne dit pas son brut : le salaire de l'année ne se dit pas, ni ce que vous touchez en tout.".to_string(),
                ),
            };
            let mut dit = Vec::new();
            if joue {
                dit.push("Le chômage se dit avant la CSG et la CRDS, comme plus haut.".to_string());
            }
            precisions.push("Le salaire net et les congés de la Caisse des Congés Spectacles ne se disent pas ici : il y faudrait les bulletins d'une compagnie.".to_string());
            for m in &cm.manques {
                let phrase = manque_dit(t, m, fin);
                if !sans.manques.contains(m) && !dit.contains(&phrase) {
                    dit.push(phrase);
                }
            }
            // Le plafond du cumul (art. 30) : les mois ou il ramene le chomage, ou qu'il ne joue pas.
            let plafonnes: Vec<String> = cm.mois.iter().filter(|m| matches!(m.cumul, PlafondDuCumul::Plafonne(_))).map(|m| m.mois.libelle(socle::mois::Graphie::Accentuee)).collect();
            let un_plafond = cm.mois.iter().find_map(|m| match m.cumul {
                PlafondDuCumul::Plafonne(p) | PlafondDuCumul::SousLePlafond(p) => Some(p),
                PlafondDuCumul::NeJouePas | PlafondDuCumul::Inconnu => None,
            });
            if let Some(p) = un_plafond {
                // Le plafond qui ne joue pas se precise ; celui qui ramene le chomage se dit.
                let (ou, phrase) = match plafonnes.is_empty() {
                    true => (&mut precisions, format!(
                        "Le plafond du cumul : le salaire brut et le chômage d'un mois ne dépassent pas {} ({} fois le plafond mensuel de la Sécurité sociale) ; il ne joue pas ici.",
                        euros(p),
                        socle::texte::virgule(ar.cumul.plafonds_mensuels)
                    )),
                    false => (&mut notes, format!(
                        "Le plafond du cumul : le salaire brut et le chômage d'un mois ne dépassent pas {} ({} fois le plafond mensuel de la Sécurité sociale) ; il ramène le chômage en {}.",
                        euros(p),
                        socle::texte::virgule(ar.cumul.plafonds_mensuels),
                        plafonnes.join(", ")
                    )),
                };
                ou.push(phrase);
            }
            Some(CommeLaDerniereDite {
                titre: COMME_LA_DERNIERE,
                aide: format!("Le même travail, aux mêmes mois : {}.", mot(cachets, heures)),
                tableau: TableauRendu::de(colonnes, rangees),
                barres,
                calcul,
                bilan,
                dit,
            })
        }
    };
    precisions.push(format!("Estimation : sans maternité, adoption ou maladie de longue durée, sans différé d'indemnisation ; l'année va du lendemain de la dernière fin de contrat, ou de votre date anniversaire quand elle vient après, au terme des {} qui suivent cette fin.", t.date_anniversaire.apres));
    // La case du taux, seulement quand il joue (« un champ n'apparaît que si un fait l'exige »).
    let case = match joue {
        true => {
            let choix = TauxDeCsg::TOUTES.iter().map(|x| Ok(crate::ouverture::Choix::de(x.code()?, x.libelle()?))).collect::<R<Vec<_>>>()?;
            Some(case_simple(cle!(ChargeDroitsDesPieces, csg), c.csg.as_ref().and_then(ValeurDeCase::de))?.offrant(choix).disant(ecartees.sous(cle!(ChargeDroitsDesPieces, csg))))
        }
        false => None,
    };
    let cout = cout_du_travail(t, annexe, e, &o_bas, &travail, paies, c.csg, &mut precisions)?;
    Ok(Some((AnneeDite { titre: L_ANNEE, sans_travail, case, rapporte, comme, notes, precisions }, phrase, cout)))
}

// ------------------------------------------------------------------ ce que coute le travail a l'employeur

/// Le titre du bloc (la maquette de Léandre, 04/12/2026 : sous « Avancé », « Ce que coûte votre travail à
/// l'employeur ») et de ses graphiques (les maquettes validees le 27/11/2026 : le coude, la balance, le prochain euro).
const LE_COUT: &str = "Ce que coûte votre travail à l'employeur";
const LE_COUDE: &str = "Le coude";
const LA_BALANCE: &str = "La balance";
const LE_PROCHAIN_EURO: &str = "Le prochain euro";
/// L'axe des trois graphiques : ce que le travail des 12 mois est paye.
const AXE_DU_COUT: &str = "salaire brut de l'année";
/// Les points de l'axe, de zero au plus haut, en plus de celui de la personne.
const POINTS_DU_COUT: u32 = 48;

/// CE QUE COUTE LE TRAVAIL A L'EMPLOYEUR, tel que l'ecran le dit (#734, #737 ; Léandre, 28/11/2026 : « si bulletins on
/// fait bilan plus complet ») : le travail des 12 mois, paye de moins en plus, chaque point du meme travail aux memes
/// mois (`PointDuCout`), celui de la personne (`ici` : paye comme ses bulletins le disent), les reperes (le coude,
/// l'equilibre, le mur), les graphiques que la page dessine de ces points, ce que le calcul suppose, et ce qui ne se dit
/// que quand cela arrive. Il n'existe que quand chaque paie des 12 mois dit son cout (`CoutDUnePaie`).
///
/// Ce que coûte le travail à l'employeur, tel que l'écran de `droits-des-pieces` le dit sous « Avancé » : ce qu'il
/// suppose, ses points (le même travail payé de moins en plus : le brut, ce que l'employeur verse, ce que la personne
/// reçoit, l'écart, l'allocation, ce que 100 € de plus rapportent, la phrase de chaque graphique), ses repères (le
/// coude, l'équilibre, le mur), ses graphiques (le coude, la balance, le prochain euro) ; `RepereDit`, `SorteDeRepere`
/// ; `GraphiqueDuCout`, `SorteDeGraphique`.
#[derive(Debug, Serialize)]
struct CoutDuTravailDit {
    titre: &'static str,
    suppose: String,
    ici: usize,
    points: Vec<PointDuCout>,
    reperes: Vec<RepereDit>,
    graphiques: Vec<GraphiqueDuCout>,
    notes: Vec<String>,
}

/// UN POINT DU COUT : le meme travail, ses paies toutes augmentees ou baissees dans la meme proportion. Son salaire brut
/// de l'annee, ce que l'employeur verse, ce que la personne recoit (le net, les conges, le chomage de l'annee qui vient,
/// leur somme), l'ecart entre les deux, l'allocation par jour ; ce que la personne recoit en plus pour 100 € de brut en
/// plus, et pour 100 € de plus verses par l'employeur (aucun : un seul point) ; et ce que chaque graphique en dit.
#[derive(Debug, Serialize)]
struct PointDuCout {
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    brut: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    verse: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    net: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    conges: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    chomage: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    recu: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    ecart: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    allocation: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pour_100_de_brut: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pour_100_verses: Option<Montant>,
    coude: String,
    balance: String,
    /// Ce que 100 € de plus rapportent, en une phrase ; aucune quand l'un des trois chiffres ne se dit pas.
    prochain: Option<String>,
}

/// UN REPERE DE L'AXE : sa sorte, son titre, le salaire brut de l'annee ou il tombe, et ce qu'il dit.
#[derive(Debug, Serialize)]
struct RepereDit {
    est: SorteDeRepere,
    titre: &'static str,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    brut: Montant,
    dit: String,
}

/// LES REPERES : le coude (le salaire de reference passe le seuil de l'annexe, art. 14), l'equilibre (la personne recoit
/// autant que l'employeur verse), le mur (le plafond du cumul ramene le chomage d'un mois, art. 30).
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum SorteDeRepere {
    Coude,
    Equilibre,
    Mur,
}

/// UN GRAPHIQUE DU COUT, que la page dessine des points : sa sorte, son titre, ce qu'il montre, son axe, et ses legendes
/// (le coude : la courbe ; la balance : la rangee de l'employeur, celle de la personne, puis le net, les conges et le
/// chomage ; le prochain euro : pour 100 € de brut, pour 100 € verses).
#[derive(Debug, Serialize)]
struct GraphiqueDuCout {
    est: SorteDeGraphique,
    titre: &'static str,
    aide: String,
    axe: &'static str,
    legendes: Vec<String>,
}

/// LES GRAPHIQUES DU COUT (les maquettes validees le 27/11/2026) : le coude (l'allocation par jour), la balance (ce que
/// l'employeur verse face a ce que la personne recoit, au point choisi), le prochain euro (ce que 100 € de plus
/// rapportent).
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum SorteDeGraphique {
    Coude,
    Balance,
    ProchainEuro,
}

/// Un ecart signe en mots : « 7 530 € de plus », « 1 200 € de moins ».
fn de_plus_ou_de_moins(m: Montant) -> String {
    match m < Montant::ZERO {
        true => format!("{} de moins", environ(m.abs())),
        false => format!("{} de plus", environ(m)),
    }
}

/// CE QUE COUTE LE TRAVAIL A L'EMPLOYEUR (`CoutDuTravailDit`), de l'annexe `annexe`, de son estimation `e` et de
/// l'ouverture `o` de l'annee qui vient, avec le travail de ses mois `travail` (`annee_dite`) ; aucun quand une paie des
/// 12 mois ne dit pas ce qu'elle coute (Léandre, 28/11/2026 : « Sans bulletin on peut pas, et alors on fait simple »),
/// et une precision le dit quand d'autres le disent.
/// Chaque point paie le meme travail aux memes mois, chaque paie augmentee ou baissee dans la meme proportion (comme
/// l'allocation visee, `viser`) : son salaire de reference (chaque paie sous sa limite, art. 11 §3), son allocation (art.
/// 14 a 16), son annee de chomage (`droit::annee_de_chomage::annee`, au taux de CSG que la personne dit, ou au taux plein,
/// comme les barres de l'annee), et ce que l'employeur verse, le net et les conges au rapport de ses bulletins
/// (INFERENCE : au-dessus du plafond de la Securite sociale, des cotisations ne suivent plus le salaire ; la phrase
/// `suppose` le dit). Les conges : `IndemniteDeConges` de la base conge que chaque bulletin imprime.
#[allow(clippy::too_many_arguments)]
fn cout_du_travail(
    t: &Allocation,
    annexe: AnnexeChomage,
    e: &EstimationDite,
    o: &OuvertureDesDroits,
    travail: &[TravailDuMois],
    paies: &[&PaieComptee],
    csg: Option<TauxDeCsg>,
    precisions: &mut Vec<String>,
) -> R<Option<CoutDuTravailDit>> {
    let couts: Vec<CoutDUnePaie> = paies.iter().filter_map(|p| p.cout_dit()).collect();
    if couts.is_empty() {
        return Ok(None);
    }
    if couts.len() < paies.len() {
        precisions.push(format!(
            "Ce que coûte votre travail à l'employeur ne se dit pas : {} de vos {} paies de la période comptée ne disent pas ce qu'elles coûtent (seul un bulletin le dit : ni une attestation employeur, ni une image, ni une ligne prévue).",
            paies.len() - couts.len(),
            paies.len()
        ));
        return Ok(None);
    }
    let somme = |f: fn(&CoutDUnePaie) -> Montant| couts.iter().map(f).fold(Montant::ZERO, |a, b| a + b);
    let (brut, verse, net) = (somme(|c| c.brut), somme(|c| c.verse), somme(|c| c.net));
    let base_conge = couts.iter().filter_map(|c| c.base_conge).fold(Montant::ZERO, |a, b| a + b);
    let conges = base_conge.fois_taux(t.indemnite_conges.part_de_la_base);
    if brut <= Montant::ZERO {
        return Ok(None);
    }
    let mut notes = Vec::new();
    match couts.iter().filter(|c| c.base_conge.is_none()).count() {
        0 => {}
        n => notes.push(format!(
            "Les congés de {} ne se comptent pas : {} n'imprime pas la base de la caisse des Congés Spectacles ; vous recevez au moins ce qui est dit.",
            if n == 1 { "une paie".to_string() } else { format!("{} paies", n) },
            if n == 1 { "son bulletin" } else { "leur bulletin" }
        )),
    }
    let employeurs: std::collections::BTreeSet<&String> = paies.iter().filter_map(|p| p.employeur.as_ref()).collect();
    let (qui, depense) = match employeurs.len() {
        1 => ("votre employeur", "dépense"),
        _ => ("vos employeurs", "dépensent"),
    };
    let f = t.formule(annexe);
    let refaire = &e.refaire;
    // L'axe : de zero au double de ce que paient les bulletins, ou du coude quand il vient plus loin.
    let k_coude = droit::allocation::facteur_vise(&refaire.bruts, f.seuil_du_salaire);
    let coude = k_coude.map(|k| (brut * k).au_centime());
    let haut = match coude {
        Some(c) => (brut + brut).max(c + c),
        None => brut + brut,
    };
    let k_haut = haut.rapport(brut).ok_or_else(|| socle::fichiers::absent("le salaire brut des bulletins"))?;
    let mut ks: Vec<Coefficient> = Coefficient::pas_egaux(socle::compte::Compte::de(0..POINTS_DU_COUT)).map(|part| k_haut * part).collect();
    ks.push(Coefficient::UN);
    ks.sort();
    ks.dedup();
    let ici = ks.iter().position(|k| *k == Coefficient::UN).ok_or_else(|| socle::fichiers::absent("le point de vos bulletins"))?;
    // Le plafond de la Securite sociale de chaque annee, lu une fois.
    let lus: std::cell::RefCell<BTreeMap<Annee, Option<Montant>>> = std::cell::RefCell::new(BTreeMap::new());
    let pmss = |an: Annee| -> R<Option<Montant>> {
        if let Some(x) = lus.borrow().get(&an) {
            return Ok(*x);
        }
        let x = droit::annee_de_chomage::plafond_mensuel_livre(an)?;
        lus.borrow_mut().insert(an, x);
        Ok(x)
    };
    // Chaque point : (brut, verse, net, conges, chomage, allocation, le plafond du cumul joue-t-il ?).
    let mut calcules = Vec::new();
    for k in &ks {
        // Le salaire de reference du point, et celui que prend la partie A, comme l'estimation (`SalaireEstime`).
        let (_, de_la_partie_a) = refaire.de_reference(*k);
        let aj = t.estimer(annexe, de_la_partie_a, refaire.nht, refaire.plafond).retenue;
        // Au-dessus du plancher de la CSG, le taux que la personne dit ; sinon le bas de la fourchette, comme les barres
        // de l'annee (`annee_dite`), et la phrase `suppose` le dit.
        let [bas, _] = TauxDeCsg::FOURCHETTE;
        let taux = match (t.contributions.jouent(aj), csg) {
            (false, _) => None,
            (true, Some(x)) => Some(x),
            (true, None) => Some(bas),
        };
        let ok = OuvertureDesDroits { allocation: aj, salaire_de_reference: de_la_partie_a, salaires_de_la_periode: o.salaires_de_la_periode.map(|s| s * *k), csg: taux, ..o.clone() };
        let mois: Vec<TravailDuMois> = travail.iter().map(|m| TravailDuMois { mois: m.mois, heures: m.heures, salaire: m.salaire.map(|s| s * *k) }).collect();
        let Some(a) = droit::annee_de_chomage::annee(t, &ok, &mois, &pmss)? else {
            return Ok(None);
        };
        let mur = a.mois.iter().any(|m| matches!(m.cumul, PlafondDuCumul::Plafonne(_)));
        let au = |m: Montant| (m * *k).au_centime();
        // L'allocation d'un jour telle que le haut la dit : apres la participation retraite.
        calcules.push((au(brut), au(verse), au(net), au(conges), a.versee, a.jour.apres_participation(), mur));
    }
    let par_100 = euros(Montant::CENT_EUROS);
    let verse_pour_100 = verse.rapport(brut).map(|r| (Montant::CENT_EUROS * r).au_centime());
    let mut points = Vec::new();
    for (i, &(b, v, nt, cg, ch, aj, _)) in calcules.iter().enumerate() {
        let recu = nt + cg + ch;
        let ecart = recu - v;
        let (avant, apres) = (i.saturating_sub(1), (i + 1).min(calcules.len() - 1));
        let recu_de = |j: usize| calcules[j].2 + calcules[j].3 + calcules[j].4;
        let pente = |de: Montant, a: Montant| -> Option<Montant> {
            (avant != apres).then(|| Montant::CENT_EUROS.rapport(a - de)).flatten().map(|r| ((recu_de(apres) - recu_de(avant)) * r).au_centime())
        };
        let pour_100_de_brut = pente(calcules[avant].0, calcules[apres].0);
        let pour_100_verses = pente(calcules[avant].1, calcules[apres].1);
        let a_ce_brut = match i == ici {
            true => format!("Payé comme sur vos bulletins, {} de brut sur l'année", environ(b)),
            false => format!("À {} de brut sur l'année", environ(b)),
        };
        let prochain = match (pour_100_de_brut, pour_100_verses, verse_pour_100) {
            (Some(pb), Some(pv), Some(c)) => Some(format!(
                "{}, {} de salaire brut en plus vous donnent {} de plus ; ils coûtent {} à {}, si bien que {} de plus dépensés vous rapportent {}.",
                a_ce_brut,
                par_100,
                euros(pb),
                euros(c),
                qui,
                par_100,
                euros(pv)
            )),
            _ => None,
        };
        points.push(PointDuCout {
            brut: b,
            verse: v,
            net: nt,
            conges: cg,
            chomage: ch,
            recu,
            ecart,
            allocation: aj,
            pour_100_de_brut,
            pour_100_verses,
            coude: format!("{} : {} par jour.", a_ce_brut, euros(aj)),
            balance: format!(
                "{}, {} {} {} ; vous recevez {} ({} net, {} de congés, {} de chômage sur l'année qui vient) : {}.",
                a_ce_brut,
                qui,
                depense,
                environ(v),
                environ(recu),
                environ(nt),
                environ(cg),
                environ(ch),
                de_plus_ou_de_moins(ecart)
            ),
            prochain,
        });
    }
    // LES REPERES.
    let mut reperes = Vec::new();
    if let Some(c) = coude {
        let par_mille = |part: Coefficient| (t.aj_minimale.montant * (f.diviseur_du_salaire.nombre().part(Montant::MILLE_EUROS) * part)).au_centime();
        reperes.push(RepereDit {
            est: SorteDeRepere::Coude,
            titre: LE_COUDE,
            brut: c,
            dit: format!(
                "Vers {} de brut sur l'année, votre salaire de référence atteint {} : jusque-là, 1 000 € de salaire de référence en plus donnent {} de plus par jour ; au-delà, {}.",
                environ(c),
                environ(f.seuil_du_salaire),
                euros(par_mille(f.part_du_salaire)),
                euros(par_mille(f.part_du_salaire_au_dela))
            ),
        });
    }
    if let Some(i) = (1..points.len()).find(|i| points[*i - 1].ecart >= Montant::ZERO && points[*i].ecart < Montant::ZERO) {
        reperes.push(RepereDit {
            est: SorteDeRepere::Equilibre,
            titre: "L'équilibre",
            brut: points[i].brut,
            dit: format!("Vers {} de brut sur l'année, vous recevez autant que ce que {} {} ; au-delà, moins.", environ(points[i].brut), qui, depense),
        });
    }
    if let Some(i) = calcules.iter().position(|x| x.6) {
        reperes.push(RepereDit {
            est: SorteDeRepere::Mur,
            titre: "Le mur",
            brut: points[i].brut,
            dit: format!(
                "Dès {} de brut sur l'année, le plafond du cumul ramène le chômage d'un mois au moins : ce mois-là, un euro de salaire en plus retire un euro de chômage.",
                environ(points[i].brut)
            ),
        });
    }
    let graphiques = vec![
        GraphiqueDuCout {
            est: SorteDeGraphique::Coude,
            titre: LE_COUDE,
            aide: "Votre allocation par jour selon ce que le même travail est payé ; le point bleu, vos bulletins.".to_string(),
            axe: AXE_DU_COUT,
            legendes: vec!["votre allocation par jour".to_string()],
        },
        GraphiqueDuCout {
            est: SorteDeGraphique::Balance,
            titre: LA_BALANCE,
            aide: format!("Ce que {} {} sur l'année, et ce que vous recevez : le salaire net, les congés de la caisse des Congés Spectacles et le chômage de l'année qui vient.", qui, depense),
            axe: AXE_DU_COUT,
            legendes: vec![majuscule(qui), "vous".to_string(), "salaire net".to_string(), "congés".to_string(), "chômage".to_string()],
        },
        GraphiqueDuCout {
            est: SorteDeGraphique::ProchainEuro,
            titre: LE_PROCHAIN_EURO,
            aide: format!("Ce que vous recevez de plus pour {} de salaire brut en plus, et pour {} de plus dépensés par {}.", par_100, par_100, qui),
            axe: AXE_DU_COUT,
            legendes: vec![format!("pour {} de brut", par_100), format!("pour {} dépensés", par_100)],
        },
    ];
    let suppose = format!(
        "Le même travail aux mêmes mois, payé plus ou moins : chaque paie dans la même proportion, et ce qu'elle coûte, son net et ses congés au même rapport que sur son bulletin ; les congés bruts ; le chômage après la CSG et la CRDS, comme le net{}.",
        match csg {
            Some(_) => "",
            None => ", au taux plein de CSG, votre taux n'étant pas dit",
        }
    );
    Ok(Some(CoutDuTravailDit { titre: LE_COUT, suppose, ici, points, reperes, graphiques, notes }))
}
