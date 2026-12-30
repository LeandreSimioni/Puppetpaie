

//! L'engagement : un salarie, un spectacle (ou un contrat paye au mois), des lignes de paie datees. Il est au centre :
//! il porte la saisie, ses paies se calculent ici, une par mois qu'il couvre, et c'est d'elles que tout document se
//! fabrique. Le droit (`droit`) juge ce qu'on lui passe ; l'engagement l'appelle, jamais l'inverse.
//!
//! SEUL L'ENGAGEMENT CALCULE. Le calcul (`calcul`, `charger_donnees`), les cumuls, les conges, les minima, le solde et
//! les periodes sont prives a la crate. Ce qui est public, ce sont les types qu'on lit (`Paie`, `Engagement`, le
//! compteur de conges) et les gestes : valider, modifier et relire (`etats`, `stock`, `relire`, `departs`, `numeros`),
//! et, pour les routes seules (la fonctionnalite Cargo `saisie`, que seule `routes` demande), le calcul d'une saisie
//! (`paies_de_la_saisie`), viser un montant (`viser`), la saisie lue sans paie et le preavis. Un document ou une declaration
//! ne lit que les paies ecrites d'un engagement valide.
#![forbid(unsafe_code)]

pub mod activite_partielle;
pub mod affectation;
pub mod affiches;
pub mod annee;
pub mod au_contrat;
pub mod amplitude;
pub mod apprentissage;
pub mod base_dite;
pub mod calcul;
pub mod carte;
pub mod conges;
pub mod convenu;
pub mod cumul;
pub mod duree;
pub mod departs;
pub mod ecarts;
pub mod ecarts_connus;
pub mod encaissements;
pub mod effectif_repris;
pub mod heures_en_plus;
pub mod etats;
pub mod importe;
pub mod ligne;
pub mod lignes_imprimees;
pub mod imprevus;
pub mod maintien;
pub mod minima;
pub mod periodes;
pub mod relire;
pub mod saisie;
pub mod solde;
pub mod stage;
pub mod numeros;
pub mod numero_d_engagement;
pub mod paie_ecrite;
pub mod paies;
pub mod permanents;
pub mod portabilite;
pub mod premiere;
pub mod presence;
pub mod proposees;
pub mod rappel;
pub mod stock;
pub mod taxe_apprentissage;
pub mod trop_percu;
pub mod variables;
pub mod versions;
#[cfg(feature = "saisie")]
pub mod viser;

use std::collections::{BTreeMap, BTreeSet};

use droit::fiche::Lue;
use std::sync::Arc;


use droit::catalogue::{CodeDeRubrique, RegleDeRubrique, Regles};
use crate::variables::VariablesDeLaCompagnie;
use droit::contexte::{Contexte, IdSalarie, IdSpectacle};
use droit::natures::{ModaliteDuTempsDeTravail, MotifDeRecours, MotifDeRupture, Nature, NatureDeContrat, QuotiteDuContrat};
pub use ligne::{DateDeLigne, LignePaie};
use socle::date::{Jour, Periode, PeriodeOuverte};
use socle::mois::Mois;
pub use droit::avis::Avis;
use droit::emplois;
use droit::avis::{Selon, TextesDesAvis};
use droit::{detail, dit};

use socle::echec::{refus, Echec, R};
use socle::grandeurs::{Cachets, courte, Heures, Jours, Montant, MontantUnitaire, NombreDeMois, NonNul, Par, ParUnite, Repas, sans_zero, Unites};

/// Engagement : ce qu'une compagnie engage d'un salarié, et ses calculs ; sa forme écrite est une forme.
#[derive(Debug, Clone)]
pub struct Engagement {
    /// La clé de la fiche du salarié, telle que la carte l'écrit.
    pub salarie: IdSalarie,
    /// Le salarié tel qu'une phrase d'écran le nomme (« NOM Prénom »).
    pub nom: String,
    /// La clé de la fiche du spectacle, telle que la carte l'écrit ; `None` : un contrat payé au mois n'en a pas.
    pub spectacle: Option<IdSpectacle>,
    pub dates_travail: Vec<Jour>,
    /// Ses lignes payees : aucune mention n'y est (`mentions`).
    pub lignes: Vec<LignePaie>,
    /// SES MENTIONS (`ligne::Mention`) : ce que le bulletin dit en nombre, a part des lignes payees,
    /// que ni le brut, ni une cotisation, ni une declaration ne lisent : elles ne sont pas dans `lignes`.
    pub mentions: Vec<ligne::Mention>,
    /// Les dates du contrat : son debut, et sa fin quand elle est dite (seul un contrat permanent ouvert n'en a pas).
    /// Elles se lisent par `contrat()`.
    contrat: PeriodeOuverte,
    /// Le numero du contrat (S21.G00.40.009) : `numeros::former` le donne a la validation ; `None` avant.
    pub numero: Option<numeros::NumeroContrat>,
    pub mois: Mois,
    pub planning: Vec<Jour>,
    pub planning_lieux: BTreeMap<Jour, String>,
    pub jours: Jours,
    pub jours_contrat: Jours,
    /// Le jour du versement que la saisie dit pour CET engagement (« Date de paiement » : un paiement fait un autre jour), ou
    /// `None` : celui que la compagnie a choisi (`versement`).
    pub date_paiement: Option<Jour>,
    /// Le jour du versement que la compagnie a choisi dans sa configuration (`droit::versement`), lu au dernier jour du
    /// mois de la paie (`engagements`) quand la saisie ne dit pas le sien (`date_paiement`) ; `None` : la saisie le dit,
    /// ou l'engagement vient des pieces d'un import, qui disent le leur.
    pub versement: Option<droit::versement::Versement>,
    /// Le taux de la premiere ligne de cachet ; sans cachet, celui que l'engagement ou son mois ecrit ; sinon `None`
    /// (regle 1 : aucun taux par defaut, aucun texte n'en fixe).
    pub taux_cachet: Option<Par<Montant, Cachets>>,
    pub cachets: Cachets,
    pub heures: Option<Heures>,
    pub lieu: String,
    pub lieux: BTreeMap<Jour, String>,
    /// Son emploi (`droit::emplois::EmploiEngagement`) : le libelle lisible de son metier, au feminin si la fiche le dit,
    /// quand il en choisit un.
    pub emploi: droit::emplois::EmploiEngagement,
    /// L'etablissement (NIC) ou le salarie est rattache pour CE contrat, quand la compagnie en a plusieurs ; `None` : le
    /// principal. La fiche du salarie le porte pour la paie et les declarations du contrat (`calcul::fiche_de_l_engagement`).
    pub etablissement: Option<droit::fiche::Nic>,
    /// Sa nature de contrat, toujours dite (regle 6).
    pub nature: NatureDeContrat,
    pub quotite_contrat: Option<Par<Heures, NombreDeMois>>,
    pub quotite_reference_saisie: Option<Par<Heures, NombreDeMois>>,
    pub modalite_temps_travail_saisie: Option<ModaliteDuTempsDeTravail>,
    pub motif_recours: Option<MotifDeRecours>,
    /// L'apprentissage ou la professionnalisation que dit la carte (`alternance_de`) ; un autre contrat n'en dit rien.
    pub(crate) alternance: Option<droit::alternance::Alternance>,
    pub motif_rupture: Option<MotifDeRupture>,
    pub notification_rupture: Option<Jour>,
    pub preavis: Option<saisie::Preavis>,
    /// Le dernier jour travaille et paye au salaire habituel que la saisie dit (`dernier_jour_paye`, AAAA-MM-JJ) ;
    /// ce que la DSN en declare se lit par `fctu::dernier_jour_paye`.
    pub dernier_jour_paye: Option<Jour>,
    /// Le jour ou prend effet ce que la saisie de CE mois change au contrat (avenant : nature, motif, duree du
    /// travail, emploi, date de debut ; AAAA-MM-JJ) : la « Date de la modification » du bloc 41 (`dsn::changements_contrat`).
    /// Il ne se recopie pas d'un mois a l'autre (`routes::mois::DEFINIT_LE_MENSUEL`) : le mois suivant declare deja
    /// la nouvelle valeur.
    pub date_modification: Option<Jour>,
    pub transaction: Option<droit::preavis::TransactionEnCours>,
    pub suspensions: Vec<imprevus::Suspension>,
    /// Les termes du contrat AVANT l'avenant que `date_modification` date en cours de mois (`salaire_mensuel`,
    /// `quotite_contrat`), quand la saisie les dit : la paie du mois se decoupe alors au jour de l'avenant
    /// (`periodes::bornes`). Comme `date_modification`, il ne se recopie pas d'un mois a l'autre.
    pub avant: Option<saisie::Avant>,
    /// Une periode elementaire de paie : les bornes de CE calcul quand la paie du mois est decoupee
    /// (`periodes`) ; `None` : la periode de paie entiere (le contrat borne au mois).
    pub periode: Option<socle::date::Periode>,
    /// Les jours du mois que l'employeur ne remunere pas et qui reduisent le plafond de la paie d'un salarie au mois
    /// (`conges::lignes_du_mois`, `calcul::plafond_de_l_engagement`) ; `None` : un engagement dont le moteur ne deduit
    /// pas le mois (au cachet, relu d'une paie ecrite, importe), dont le plafond ne se calcule pas.
    pub sans_remuneration: Option<droit::plafond::JoursSansRemuneration>,
    /// LES LIGNES D'UN MOIS DECOUPE QUI ONT LEUR PERIODE (`conges::LignesDUnMois::des_periodes`) : les absences, les conges,
    /// les heures en plus, au salaire de la periode elementaire ou elles tombent. Le calcul les pose dans la sienne
    /// (`periodes::engagements_des_periodes`), et la paie les porte alors parmi `lignes`. Vide : un mois d'un seul tenant.
    pub lignes_des_periodes: Vec<(Periode, LignePaie)>,
    /// Le metier que la carte du mois choisit, lu tel que l'engagement l'a choisi (`saisie::Carte::metier_lu`) ; `None` :
    /// la carte n'en choisit pas, ou l'engagement est relu d'une paie ecrite ou importe. La fiche de sa paie le porte
    /// (`calcul::fiche_de_l_engagement`).
    pub metier: Option<emplois::Metier>,
    /// Le niveau de son metier que la carte du mois dit (`saisie::Carte.niveau`) ; `None` comme `metier`. Le minimum de
    /// l'aide et de l'avertissement le lit (`minima`, `emplois::Metier::niveau_de_l_aide`).
    pub niveau: Option<droit::minima::CleDeGrille>,
    /// Ce que la saisie dit du contrat ECRIT et que rien d'autre ne porte (`ContratEcrit`) : la periode
    /// d'essai (L1242-12, 6° ; R1221-34, 7°), la personne remplacee (L1242-12, 1°), la repartition des horaires d'un
    /// temps partiel (L3123-6, 1°), les clauses particulieres de ce contrat. Vide : rien n'est dit.
    pub ecrit: ContratEcrit,
    /// UNE PAIE IMPORTEE QUE LA COMPARAISON REFAIT SANS SPECTACLE (`carte::CarteLue::CdduSansSpectacle`) : ses pieces
    /// n'en designent aucun, et elle se calcule sans lui (`calcul::calculer_periode`). `None` : tout autre engagement,
    /// dont un CDDU joue toujours son spectacle (`carte::Cddu`).
    pub(crate) sans_spectacle: Option<ecarts::PourLaComparaison>,
    /// CE QUI MANQUE A SON INDEMNITE KILOMETRIQUE POUR SE CALCULER (`kilometres_au_bareme`) : le vehicule que la fiche
    /// ne dit pas, une paie d'un mois d'avant qui ne dit pas ses kilometres. Le calcul de sa paie refuse avec lui
    /// (`calcul::calculer_apres`) ; ce qui lit l'engagement sans le payer ne le lit pas. `None` : rien ne manque.
    pub(crate) kilometres_a_dire: Option<Echec>,
    /// Le cout employeur que la carte vise (`saisie::Carte::cout_vise`) : le calcul seul le lit
    /// (`calcul::calculer_du_mois`). `None` : rien n'est vise.
    pub(crate) cout_vise: Option<Montant>,
    /// Ce que la caisse des Conges Spectacles compte du salaire qu'un arret a fait perdre (`imprevus::salaire_perdu`) : le
    /// calcul seul le lit, et sa base en porte la somme. `None` : rien.
    pub(crate) perdu_aux_conges: Option<Montant>,
}

/// QUI LIT LES CARTES D'UNE SAISIE (`engagements`, `charger_donnees`) : ce qui se saisit, se valide, se montre ou se
/// declare (`Saisie`), qui ne lit qu'une carte valide ; la relecture des paies ecrites (`Relecture`, la forme ecrite
/// de chacune, que seul `relire::engagements_ecrits` lit), qui lit la carte comme la saisie mais ne refuse aucune de
/// ses lignes pour sa rubrique (`frais_d_un_mois_paye`, `lignes_d_un_contrat_d_usage`) et en prend les lignes ecrites :
/// la paie est faite, elle se relit telle qu'elle a ete calculee ; ou la comparaison d'une paie importee
/// (`Comparaison`, que seule `ecarts::refaire` fabrique), qui lit aussi un CDDU dont les pieces ne disent pas le
/// spectacle (`carte::CarteLue`).
#[derive(Debug, Clone, Copy)]
pub(crate) enum LectureDesCartes<'a> {
    Saisie,
    Relecture(&'a [&'a paie_ecrite::FormeDePaie<Avis>]),
    Comparaison(ecarts::PourLaComparaison),
}

/// CE QUE LA SAISIE DIT DU CONTRAT ECRIT et que seul le contrat ecrit lit (`Engagement::ecrit`), chaque champ seulement
/// quand il est dit.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContratEcrit {
    #[serde(default, serialize_with = "socle::date::Duree::ecrite_en_jours_opt", deserialize_with = "socle::date::Duree::en_jours_opt")]
    pub periode_essai_jours: Option<socle::date::Duree<socle::date::EnJours>>,
    pub personne_remplacee: Option<String>,
    pub repartition_horaire: Option<String>,
    pub clauses_particulieres: Option<String>,
    /// Le modele special de la compagnie que ce contrat suit (son `id`) ; `None` : le modele par defaut de sa nature.
    pub modele_contrat: Option<carte::IdDeModele>,
}

impl ContratEcrit {
    /// Rien n'est dit.
    pub fn est_vide(&self) -> bool {
        *self == ContratEcrit::default()
    }
}

/// CE DONT UN ENGAGEMENT SE FABRIQUE (`Engagement::nouveau`) : la carte du mois telle que `engagements` l'assemble (le
/// metier resolu, les jours tires des lignes, les lignes deduites d'un contrat paye au mois). Chaque cle s'ecrit ; `null` : rien n'est dit.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assemble {
    pub salarie: Option<IdSalarie>,
    pub spectacle: Option<IdSpectacle>,
    pub dates_travail: Vec<DateDeLigne>,
    pub planning: Vec<DateDeLigne>,
    pub lignes: Option<Vec<LignePaie>>,
    pub mois: Option<Mois>,
    pub debut: Option<Jour>,
    pub fin: Option<Jour>,
    pub numero: Option<numeros::NumeroContrat>,
    pub nature: Option<NatureDeContrat>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub taux_cachet: Option<Par<Montant, Cachets>>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub jours: Option<Jours>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub jours_contrat: Option<Jours>,
    pub date_paiement: Option<Jour>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub cout_vise: Option<Montant>,
    pub lieu: Option<String>,
    pub emploi: droit::emplois::EmploiEngagement,
    pub etablissement: Option<droit::fiche::Nic>,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub quotite_contrat: Option<Par<Heures, NombreDeMois>>,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub quotite_reference_saisie: Option<Par<Heures, NombreDeMois>>,
    pub modalite_temps_travail_saisie: Option<ModaliteDuTempsDeTravail>,
    pub motif_recours: Option<MotifDeRecours>,
    /// L'apprentissage ou la professionnalisation que dit la carte (`alternance_de`) ; un autre contrat n'en dit rien.
    pub alternance: Option<droit::alternance::Alternance>,
    pub motif_rupture: Option<MotifDeRupture>,
    pub notification_rupture: Option<Jour>,
    pub preavis: Option<saisie::Preavis>,
    pub dernier_jour_paye: Option<Jour>,
    pub date_modification: Option<Jour>,
    pub transaction: Option<droit::preavis::TransactionEnCours>,
    pub avant: Option<saisie::Avant>,
    #[serde(default, serialize_with = "socle::date::Duree::ecrite_en_jours_opt", deserialize_with = "socle::date::Duree::en_jours_opt")]
    pub periode_essai_jours: Option<socle::date::Duree<socle::date::EnJours>>,
    pub personne_remplacee: Option<String>,
    pub repartition_horaire: Option<String>,
    pub clauses_particulieres: Option<String>,
    pub modele_contrat: Option<carte::IdDeModele>,
}

/// Des jours que la carte dit, en nombre entier (`4`, `4.0`). Un autre nombre se refuse.
fn jours_dits(v: Option<Jours>, nom: &str) -> R<Option<Jours>> {
    match v {
        None => Ok(None),
        Some(n) => match socle::grandeurs::entiere(n) {
            Some(j) => Ok(Some(j)),
            None => Err(socle::echec::a_la_cle("Un nombre entier est attendu.", nom, socle::grandeurs::ecrit::texte::dit(n))),
        },
    }
}

/// Les jours d'une liste de dates, et les lieux qu'elles disent (sans blancs aux bords).
fn jours_et_lieux(liste: &[DateDeLigne]) -> (Vec<Jour>, BTreeMap<Jour, String>) {
    let (mut jours, mut lieux) = (Vec::new(), BTreeMap::new());
    for x in liste {
        let jour = x.jour();
        if let Some(l) = x.lieu().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()) {
            lieux.insert(jour, l);
        }
        jours.push(jour);
    }
    (jours, lieux)
}

/// LA PLACE DU MOIS DANS UN CONTRAT (`Engagement::place_du_mois`) : son seul mois, son premier (il se poursuit), son
/// dernier (il a commence avant), ou un mois du milieu (il a commence avant et se poursuit). Le contrat qui commence ce
/// mois-ci se fait imprimer et declarer (DPAE) ; celui qui y finit porte le bloc 62 en DSN et son certificat Conges
/// Spectacles ; celui qui deborde du mois est « a cheval ».
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlaceDuMois {
    Seul,
    Premier,
    Dernier,
    Milieu,
}

impl Engagement {
    /// « NOM Prénom, contrat N » : qui une phrase de refus désigne.
    pub fn qui(&self) -> String {
        numeros::numero_dit(self.numero.as_ref(), &format!("{}, contrat ", self.nom), "", &format!("{}, contrat sans numéro", self.nom))
    }

    /// LE NUMERO DU CONTRAT QUE LA DSN DECLARE (S21.G00.40.009, obligatoire) : sans lui, l'engagement ne se declare pas,
    /// et le refus le dit.
    pub fn numero_declare(&self) -> R<&numeros::NumeroContrat> {
        self.numero.as_ref().ok_or_else(|| {
            socle::echec::cle(socle::mots!("{} : le contrat n'a pas de numéro (S21.G00.40.009), il ne se déclare pas. Valider l'engagement le lui donne.", self.qui()), "numero")
        })
    }

    /// L'engagement que `v` décrit (`Assemble`), ses rubriques lues au catalogue de la compagnie (`catalogues`). `qui` :
    /// le salarie tel qu'un refus le nomme (`salarie_nomme`).
    pub fn nouveau(catalogues: &droit::catalogue::Catalogues, v: &Assemble, qui: &str, versement: Option<droit::versement::Versement>) -> R<Engagement> {
        let (mut jours_joues, mut lieux) = jours_et_lieux(&v.dates_travail);
        jours_joues.sort();
        let presents: BTreeSet<Jour> = jours_joues.iter().copied().collect();
        lieux.retain(|j, _| presents.contains(j));

        let Some(lignes_brutes) = &v.lignes else {
            return Err(socle::echec::cle("Un engagement se saisit en lignes de paie, et celui-ci n'en porte pas.", "lignes"));
        };
        for l in lignes_brutes {
            l.verifier_pourcentage()?;
        }
        // Les rubriques se lisent a la fin du mois paye (le mois dit, sinon celui de la premiere date jouee).
        let jour_lu = match (v.mois, jours_joues.first()) {
            (Some(m), _) => m.dernier_jour(),
            (None, Some(j)) => j.mois_civil().dernier_jour(),
            (None, None) => droit::contexte::jour_reel(),
        };
        // Les mentions se rangent a part des lignes payees : rien de ce qui lit `lignes` ne les voit. Une majoration
        // d'heures devient la ligne payee qu'elle est, au taux horaire de la ligne d'heures qu'elle majore : ce qui lui
        // manque se refuse en la nommant, comme une case vide.
        let heures = if lignes_brutes.iter().any(|l| matches!(l, LignePaie::MajorationDHeures(_))) { ligne::lignes_d_heures(catalogues, lignes_brutes, &jour_lu)? } else { Vec::new() };
        let (mut mentions, mut lignes) = (Vec::new(), Vec::new());
        for (i, l) in lignes_brutes.iter().cloned().enumerate() {
            match l {
                LignePaie::Mention(m) => mentions.push(m),
                LignePaie::MajorationDHeures(m) => {
                    let libelle = catalogues.rubrique(&m.rubrique, &jour_lu)?.libelle;
                    let payee = m.payee(&heures).map_err(|phrase| a_finir(format!("{} : sa ligne {} (« {} ») : {}", qui, i + 1, libelle, phrase)))?;
                    lignes.push(payee);
                }
                autre => lignes.push(autre),
            }
        }

        // Un refus nomme le salarie : c'est lui que la personne voit sur la carte.
        let qui = qui.to_string();
        // Le mois dit ; vide, il n'est pas dit.
        let mois_saisi = v.mois;
        let debut_saisi = v.debut.is_some();
        let fin_saisie = v.fin.is_some();
        if lignes.is_empty() && !(debut_saisi && fin_saisie) {
            return Err(socle::echec::cle(
                "Un engagement sans aucune ligne de paie est un mois du contrat sans cachet : il dit le début et la fin du contrat, rien ne permet de les déduire.",
                "debut",
            ));
        }
        if lignes.is_empty() && mois_saisi.is_none() {
            return Err(socle::refus!("Un engagement sans aucune ligne de paie doit dire son mois."));
        }

        // Un contrat permanent ne se deduit pas de ses dates.
        // Une nature se dit, elle ne se devine pas (regle 6).
        let Some(nature) = v.nature else {
            return Err(socle::echec::cle(socle::mots!("{}{}", qui, PAS_DE_NATURE), "nature").reclasser(socle::echec::Classe::SaisieIncomplete));
        };
        let nat = nature.proprietes()?;
        let mensuel = nat.mensuelle();
        let planning_brut = &v.planning;
        if mensuel {
            if !jours_joues.is_empty() || !planning_brut.is_empty() {
                return Err(socle::refus!(
                    "{} : un contrat payé au mois ({}) ne porte pas de jours joués ; il dit sa durée du travail, en \
                     heures par mois, et ses dates de début et de fin. Les jours d'absence se saisissent en lignes \
                     d'absence.",
                    qui,
                    nat.libelle
                ));
            }
            if !debut_saisi {
                return Err(socle::refus!(
                    "{} : saisissez la date de début de son {}, celle du contrat signé, sous « Contrat ».\n\
                     Elle identifie le contrat dans la déclaration (S21.G00.40.001) : elle ne se déduit de rien.",
                    qui,
                    nat.libelle
                ));
            }
            if mois_saisi.is_none() {
                return Err(socle::refus!(
                    "{} ({}) : le mois de paie n'est pas dit. Un contrat payé au mois n'a pas de jour joué d'où le \
                     tirer.",
                    qui,
                    nat.libelle
                ));
            }
            if !fin_saisie && !nat.duree_indeterminee {
                return Err(socle::refus!(
                    "{} : saisissez la date de fin de son {}, sous « Contrat ».",
                    qui,
                    nat.libelle
                )
                .selon(&droit::avis::textes()?.fin_d_un_cdd_declaree));
            }
        }

        // Ce que la declaration compte : cachets et heures, derives des lignes (`cachets_et_heures`).
        let mut comptes = Vec::new();
        let mut premier_cachet: Option<&LignePaie> = None;
        for l in &lignes {
            let r = catalogues.rubrique(l.rubrique(), &jour_lu)?;
            let quantite = l.quantite(r.unite);
            if let Some(ligne::QuantiteDeLigne::Cachets(_)) = quantite {
                premier_cachet.get_or_insert(l);
            }
            // Le signe porte aussi sur les heures, comme au calcul (`calcul::rattacher`) : une absence en retire. Un
            // acompte, au forfait et sans heures, n'en retire aucune.
            comptes.push((quantite, r.sens.de(l.heures_comptees(r.unite, r.heures_par_unite(l.heures()))?)));
        }
        let (cachets, heures) = cachets_et_heures(comptes, mensuel);
        // Le taux du cachet : celui de la premiere ligne de cachet ; sans cachet, celui qui est ecrit ; sinon aucun. Un
        // contrat qui ne paie aucun cachet n'a pas de taux de cachet, et le moteur n'en invente pas (regle 1).
        let mut taux_cachet = v.taux_cachet.map(courte);
        if let Some(l) = premier_cachet {
            let t = l.taux(droit::catalogue::Unite::Cachet).and_then(ligne::TauxDeLigne::par_unite).and_then(ParUnite::par_cachet).ok_or_else(|| socle::fichiers::absent("taux"))?;
            taux_cachet = Some(courte(t));
        }

        // Les jours travailles : un fait qui se saisit, sinon les dates distinctes.
        let jours = match v.jours {
            Some(j) => j,
            None => Jours::du_compte(socle::compte::Compte::de(presents.iter())),
        };
        if jours < Jours::ZERO || (!lignes.is_empty() && !mensuel && jours.est_nul()) {
            return Err(socle::refus!(
                "{} : {} jour(s) travaillé(s) pour {} ligne(s) de paie. Cochez les jours de ses lignes.\n\
                 Les jours partent dans la déclaration (bloc 53, unité 12) et dans l'AEM, et ce sont eux qui ouvrent \
                 les droits : un mois payé en compte au moins un.",
                qui,
                socle::texte::virgule(jours),
                lignes.len()
            ));
        }

        // Le planning se lit comme les dates jouees, et se range a part.
        let (brut, planning_lieux) = jours_et_lieux(planning_brut);
        let mut planning: Vec<Jour> = Vec::new();
        for j in brut {
            if !planning.contains(&j) {
                planning.push(j);
            }
        }
        planning.sort();
        let debut = match v.debut {
            Some(d) => d,
            None => *jours_joues.first().ok_or_else(|| refus(socle::fichiers::trop_courte("les jours joués")))?,
        };
        let fin = if v.fin.is_some() {
            v.fin
        } else if mensuel {
            None
        } else {
            let derniere = *jours_joues.last().ok_or_else(|| refus(socle::fichiers::trop_courte("les jours joués")))?;
            Some(planning.iter().copied().fold(derniere, Jour::max))
        };
        // LA FIN D'UN CONTRAT SANS TERME est sa rupture, et elle ne vaut qu'a sa date : le mois paye avant celui ou elle
        // tombe ne la connait pas. Un CDI n'a pas de date de fin previsionnelle (S21.G00.40.010 n'est exigee que d'un
        // contrat a duree determinee, CCH-12, `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt`, l. 517-527) ; sa
        // fin se declare dans la DSN du mois ou il finit (bloc S21.G00.62). La paie d'un mois d'avant ne change donc pas
        // quand la rupture se saisit.
        let fin = match fin {
            Some(f) if nat.duree_indeterminee && mois_saisi.is_some_and(|m| f > m.dernier_jour()) => None,
            autre => autre,
        };

        if !mensuel && lignes.is_empty() {
            let fin = fin.unwrap();
            if mois_saisi.is_some_and(|m| !(debut < m.premier_jour() || fin > m.dernier_jour())) {
                return Err(socle::refus!(
                    "{} : son contrat du {} au {} n'a aucune ligne de paie. Ajoutez-en une, ou retirez cet \
                     engagement : un mois sans cachet n'existe que pour un contrat qui déborde du mois.",
                    qui,
                    debut.jj_mm_aaaa(),
                    fin.jj_mm_aaaa()
                ));
            }
        }
        if let Some(f) = fin {
            if debut > f {
                return Err(socle::refus!(
                    "{} : la fin de son contrat ({}) précède son début ({}) : corrigez l'une des deux dates, sous \
                     « Contrat ».",
                    qui,
                    f.jj_mm_aaaa(),
                    debut.jj_mm_aaaa()
                ));
            }
        }

        // Les dates jouees tiennent dans le mois, quand le mois est dit.
        let hors: Vec<Jour> = jours_joues
            .iter()
            .filter(|j| mois_saisi.is_some_and(|m| !m.contient(j)))
            .copied()
            .collect();
        let mois = match mois_saisi {
            Some(m) => m,
            None => jours_joues.first().ok_or_else(|| refus(socle::fichiers::trop_courte("les jours joués")))?.mois_civil(),
        };
        let mut dates_contrat: Vec<Jour> = jours_joues.clone();
        dates_contrat.extend(&planning);
        let jours_contrat = match v.jours_contrat {
            Some(n) => n,
            None => Jours::du_compte(socle::compte::Compte::de(dates_contrat.iter().collect::<BTreeSet<_>>())),
        };
        if let Some(j) = hors.first() {
            return Err(socle::refus!(
                "Le {} n'est pas dans le mois {}. Les jours joués d'un \
                 engagement sont ceux du mois de paie ; un contrat qui se poursuit le mois suivant y porte ses jours suivants.",
                j.jj_mm_aaaa(),
                mois
            ));
        }
        // Un jour de planning est d'un mois SUIVANT.
        let fin_du_mois = mois.dernier_jour();
        if let Some(j) = planning.iter().find(|j| **j <= fin_du_mois) {
            return Err(socle::refus!(
                "Le {} est dans le mois {} : c'est un jour joué de ce mois, \
                 à cocher comme tel, pas un jour de planning.",
                j.jj_mm_aaaa(),
                mois
            ));
        }
        if let (Some(f), Some(dernier)) = (fin, planning.last()) {
            if *dernier > f {
                return Err(socle::refus!(
                    "Contrat du {} au {}, mais un jour de planning le {} : le \
                     planning ne dépasse pas la fin du contrat.",
                    debut.jj_mm_aaaa(),
                    f.jj_mm_aaaa(),
                    dernier.jj_mm_aaaa()
                ));
            }
        }
        // Un contrat contient ses jours joues.
        if let (Some(f), Some(premier), Some(dernier)) = (fin, jours_joues.first(), jours_joues.last()) {
            if *premier < debut || *dernier > f {
                return Err(socle::refus!(
                    "Contrat du {} au {}, mais des jours joués le {} et le {} : \
                     un jour joué hors du contrat n'est couvert par aucune DPAE.",
                    debut.jj_mm_aaaa(),
                    f.jj_mm_aaaa(),
                    premier.jj_mm_aaaa(),
                    dernier.jj_mm_aaaa()
                ));
            }
        }

        Ok(Engagement {
            salarie: v.salarie.clone().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))?,
            nom: qui.to_string(),
            spectacle: v.spectacle.clone(),
            dates_travail: jours_joues,
            lignes,
            mentions,
            contrat: PeriodeOuverte::du(debut, fin)?,
            numero: v.numero.clone(),
            mois,
            planning,
            planning_lieux,
            jours,
            jours_contrat,
            date_paiement: v.date_paiement.clone(),
            cout_vise: v.cout_vise,
            perdu_aux_conges: None,
            versement,
            taux_cachet,
            cachets,
            heures,
            // Le lieu dit ; vide, il n'est pas dit.
            lieu: v.lieu.iter().cloned().collect(),
            lieux,
            emploi: v.emploi.clone(),
            etablissement: v.etablissement.clone(),
            nature,
            quotite_contrat: v.quotite_contrat.map(courte),
            quotite_reference_saisie: v.quotite_reference_saisie.map(courte),
            modalite_temps_travail_saisie: v.modalite_temps_travail_saisie.clone(),
            motif_recours: v.motif_recours.clone(),
            alternance: v.alternance,
            motif_rupture: v.motif_rupture.clone(),
            notification_rupture: v.notification_rupture.clone(),
            preavis: v.preavis.clone(),
            dernier_jour_paye: v.dernier_jour_paye,
            date_modification: v.date_modification,
            transaction: v.transaction.clone(),
            suspensions: Vec::new(),
            avant: v.avant.clone(),
            periode: None,
            sans_remuneration: None,
            lignes_des_periodes: Vec::new(),
            metier: None,
            niveau: None,
            ecrit: ContratEcrit {
                periode_essai_jours: v.periode_essai_jours.filter(|j| !j.nulle()),
                personne_remplacee: v.personne_remplacee.clone().filter(|t| !t.is_empty()),
                repartition_horaire: v.repartition_horaire.clone().filter(|t| !t.is_empty()),
                clauses_particulieres: v.clauses_particulieres.clone().filter(|t| !t.is_empty()),
                modele_contrat: v.modele_contrat.clone(),
            },
            sans_spectacle: None,
            kilometres_a_dire: None,
        })
    }

    // ------------------------------------------------ le contrat et le mois

    /// Les proprietes de sa nature de contrat.
    pub fn nat(&self) -> R<Arc<Nature>> {
        self.nature.proprietes()
    }

    pub fn debut_mois(&self) -> Jour {
        self.mois.premier_jour()
    }

    pub fn fin_mois(&self) -> Jour {
        self.mois.dernier_jour()
    }

    /// Un mois du contrat sans aucun cachet : DSN oui, bulletin non.
    pub fn sans_paie(&self) -> bool {
        self.lignes.is_empty()
    }

    /// S21.G00.40.013 : les jours du contrat (CDDU), les heures du contrat signe (mensuel).
    pub fn quotite(&self) -> R<QuotiteDuContrat> {
        Ok(self.quotite_plafonnee()?.quotite())
    }

    /// S21.G00.40.013 et son plafond, dans l'unite que sa nature dit (`Nature::selon_l_unite`) : les jours du contrat,
    /// les heures du contrat signe.
    pub fn quotite_plafonnee(&self) -> R<droit::natures::QuotitePlafonnee> {
        let nat = self.nat()?;
        nat.selon_l_unite(
            |plafond| Ok(plafond.plafonne(self.jours_contrat)),
            // Les heures par mois du contrat signe, que la saisie dit (la seule lecture de la case) ; une nature que la quotite ne
            // concerne pas (40.011 = 99, un stage) n'en a pas : zero, que la norme y admet (CCH-11 du 40.012).
            |plafond| match nat.unite_quotite() {
                droit::natures::UniteDeQuotite::NonConcerne => Ok(plafond.plafonne(Par::zero())),
                _ => Ok(plafond.plafonne(courte(nat.heures_par_mois_du_contrat(self.quotite_contrat)?))),
            },
        )
    }

    /// S21.G00.40.012 : la quotite de reference de l'entreprise.
    pub fn quotite_reference(&self) -> R<Option<QuotiteDuContrat>> {
        Ok(self.reference_plafonnee()?.map(droit::natures::QuotitePlafonnee::quotite))
    }

    /// S21.G00.40.012 et son plafond, dans l'unite que sa nature dit (`Nature::selon_l_unite`) : les jours du contrat ;
    /// en heures, la duree collective saisie, sinon la duree legale que la nature porte.
    pub fn reference_plafonnee(&self) -> R<Option<droit::natures::QuotitePlafonnee>> {
        let nat = self.nat()?;
        nat.selon_l_unite(
            |plafond| Ok(Some(plafond.plafonne(courte(self.jours_contrat)))),
            |plafond| {
                // Une entreprise a la duree legale ne dit pas de duree collective : sa reference est la duree legale que
                // la nature porte (`quotite_reference_defaut`, C. trav. L. 3121-27, dans `contrats-base.json`).
                let reference = match self.quotite_reference_saisie {
                    _ if nat.unite_quotite() == droit::natures::UniteDeQuotite::NonConcerne => Some(Par::zero()),
                    Some(q) if q.est_nul() => {
                        return Err(socle::refus!("La quotité de référence saisie est nulle : elle dit la durée collective du travail de l'entreprise (en heures par mois), ou ne se saisit pas à la durée légale."))
                    }
                    Some(q) => Some(q),
                    None => nat.quotite_reference_defaut(),
                };
                Ok(reference.map(|quotite| plafond.plafonne(quotite)))
            },
        )
    }

    /// S21.G00.40.014 : temps plein (10) ou temps partiel (20). C. trav. L. 3123-1, 1° et 2° : est a temps partiel le
    /// salarie dont la duree du travail est inferieure « a la duree legale du travail ou, lorsque cette duree est
    /// inferieure a la duree legale, a la duree du travail fixee conventionnellement [...] ou applicable dans
    /// l'etablissement » (`atelier/reference/sources/code-du-travail/articles-20261010.md`). La reference est donc la plus
    /// courte de la duree legale (`quotite_reference_defaut`, 151,67 h) et de la quotite de reference (S21.G00.40.012) :
    /// a 35 h dans une compagnie a 39 h (40.012 = 169, admis en P26V01), un salarie est a temps plein. Sans quoi la
    /// caisse Agirc-Arrco, qui proratise elle-meme le plafond d'un « 20 » sur 40.013 / 40.012 (cahier CT2026, l. 3325-3343,
    /// `atelier/reference/sources/agirc-arrco/`), le proratiserait a tort, alors que la paie ne le fait pas
    /// (`calcul::duree_du_temps_partiel`, la meme plus courte des durees).
    /// La modalite que la nature fixe passe devant (le CDDU : 99, salarie non concerne, `contrats-base.json`), puis celle
    /// qui est saisie ; sans l'une ni l'autre, sans quotite de reference, elle ne se dit pas : refus.
    pub fn modalite_temps_travail(&self) -> R<ModaliteDuTempsDeTravail> {
        let nat = self.nat()?;
        if let Some(m) = nat.modalite_fixee() {
            return Ok(m);
        }
        if let Some(m) = self.modalite_temps_travail_saisie {
            return Ok(m);
        }
        let reference = match (self.quotite_reference()?, nat.quotite_reference_defaut().filter(|_| nat.mensuelle())) {
            (Some(r), Some(legale)) => {
                let legale = QuotiteDuContrat::Heures(legale);
                Some(if legale.au_moins(r)? { r } else { legale })
            }
            (r, _) => r,
        };
        let contrat = self.quotite()?;
        let reference = reference.ok_or_else(|| {
            socle::refus!("La quotité de référence de ce contrat manque (la durée collective du travail, en heures par mois) : sans elle, le temps plein ou partiel ne se dit pas.")
        })?;
        Ok(if contrat.au_moins(reference)? { ModaliteDuTempsDeTravail::TempsPlein } else { ModaliteDuTempsDeTravail::TempsPartiel })
    }

    /// Les dates du contrat : son debut, et sa fin quand elle est dite (un permanent ouvert n'en a pas).
    pub fn contrat(&self) -> PeriodeOuverte {
        self.contrat
    }

    /// SON CONTRAT A-T-IL FINI AVANT SON MOIS : l'engagement d'un versement de rappels d'un contrat fini
    /// (`rappel::contrat_fini_au_mois`). Son mois n'a pas de place dans le contrat (`place_du_mois` refuse) : ce mois ne
    /// le commence ni ne le finit, et rien de sa fin (bloc 62, certificat) ne s'y refait.
    pub fn fini_avant_son_mois(&self) -> bool {
        contrat_fini_avant(&self.contrat(), self.mois)
    }

    /// La place de son mois dans le contrat (`PlaceDuMois`) : il y commence s'il debute ce mois-ci, il y finit si sa fin
    /// tombe ce mois-ci. Refus : un contrat qui ne touche pas ce mois.
    pub fn place_du_mois(&self) -> R<PlaceDuMois> {
        let contrat = self.contrat();
        let dans = contrat_dans_le_mois(&contrat, self.mois, &self.nom)?;
        Ok(match (dans.debut() == contrat.debut(), Some(dans.fin()) == contrat.fin()) {
            (true, true) => PlaceDuMois::Seul,
            (true, false) => PlaceDuMois::Premier,
            (false, true) => PlaceDuMois::Dernier,
            (false, false) => PlaceDuMois::Milieu,
        })
    }

    /// CE QUE LE DERNIER MOIS D'UN CONTRAT PAYE AU MOIS LAISSE A FAIRE : le bulletin porte le solde de tout compte, et la
    /// fin du contrat se signale ensuite. La carte le dit, et la DSN du mois le rappelle avant son depot. `None` : un contrat d'usage, un contrat sans fin dite, ou un mois qui n'est pas le
    /// dernier.
    pub fn fin_de_contrat_a_faire(&self) -> R<Option<Avis>> {
        let nat = self.nat()?;
        let Some(fin) = self.contrat().fin().filter(|_| nat.mensuelle()) else { return Ok(None) };
        let textes = droit::avis::textes()?;
        Ok(match self.place_du_mois()? {
            // Un stage n'a ni signalement de fin ni solde de tout compte : l'attestation de stage (Urssaf, « Accueillir un
            // stagiaire étudiant » : « la durée effective totale du stage »), qu'ecrit le geste de sa carte.
            PlaceDuMois::Seul | PlaceDuMois::Dernier if nat.stage() => {
                Some(Avis::info(dit!("Le stage finit le {} : remettez au stagiaire son attestation.", fin.jj_mm_aaaa()), &textes.fin_d_un_stage))
            }
            PlaceDuMois::Seul | PlaceDuMois::Dernier => Some(
                Avis::info(dit!("Le contrat finit le {} : après cette paie, signalez sa fin (« Fin de contrat »).", fin.jj_mm_aaaa()), &textes.fin_d_un_contrat).en_detail(detail!(
                    "Le bulletin porte le solde de tout compte. L'attestation France Travail part avec le signalement de la fin. Le salarié reçoit aussi son certificat de travail et son reçu pour solde de tout compte."
                )),
            ),
            PlaceDuMois::Premier | PlaceDuMois::Milieu => None,
        })
    }

    /// LE CONTRAT D'ALTERNANCE QUE PAIE CETTE PERIODE : celui de sa carte, tant que dure sa periode dans un CDI
    /// (`Alternance::jusqu_au` ; celle d'un apprenti se coupe le lendemain : `periodes::bornes`). `None` : ce n'en est pas un, ou ce ne l'est plus.
    pub fn alternance_en_cours(&self) -> R<Option<&droit::alternance::ContratDAlternance>> {
        let Some(a) = &self.alternance else { return Ok(None) };
        let Some(jusqu_au) = a.jusqu_au else { return Ok(Some(&a.contrat)) };
        let payee = match self.contrat.fin() {
            Some(fin) if self.fini_avant_son_mois() => fin,
            Some(_) | None => self.periode_payee()?.fin(),
        };
        Ok((payee <= jusqu_au).then_some(&a.contrat))
    }

    /// Le dernier jour de l'alternance par laquelle commence ce CDI (`Alternance::jusqu_au`) ; `None` : il n'en a pas.
    pub fn alternance_finie_le(&self) -> Option<Jour> {
        self.alternance.as_ref().and_then(|a| a.jusqu_au)
    }

    /// L'alternance que dit sa carte est-elle une professionnalisation, finie ou non ?
    pub fn est_ou_fut_une_professionnalisation(&self) -> bool {
        matches!(self.alternance.as_ref().map(|a| &a.contrat), Some(droit::alternance::ContratDAlternance::Professionnalisation { .. }))
    }

    /// La formation de l'apprenti que paie cette periode (`alternance_en_cours`).
    pub fn formation_en_cours(&self) -> R<Option<&droit::contrat_d_apprentissage::Formation>> {
        Ok(match self.alternance_en_cours()? {
            Some(droit::alternance::ContratDAlternance::Apprentissage(f)) => Some(f),
            Some(droit::alternance::ContratDAlternance::Professionnalisation { .. }) | None => None,
        })
    }

    /// La paie de cette periode est-elle celle d'un apprenti : la formation que dit sa carte (`formation_en_cours`), ou la
    /// nature d'un contrat importe, dont les pieces ne disent pas toujours la formation.
    pub fn en_apprentissage(&self) -> R<bool> {
        Ok(self.nature == NatureDeContrat::Apprentissage || self.formation_en_cours()?.is_some())
    }

    /// La periode de paie : le contrat borne au mois, ou la periode elementaire quand ce calcul en est une (`periode`).
    /// Refus : un contrat qui ne touche pas ce mois.
    pub fn periode_payee(&self) -> R<Periode> {
        match self.periode {
            Some(p) => Ok(p),
            None => self.contrat_du_mois(),
        }
    }

    /// Le contrat borne au mois : la periode de paie entiere, que sa paie soit decoupee ou non (`periode_payee`).
    pub fn contrat_du_mois(&self) -> R<Periode> {
        contrat_dans_le_mois(&self.contrat(), self.mois, &self.nom)
    }

    /// Le jour du versement de ce que l'engagement paie (S21.G00.50.001, la « date de paiement » du bulletin) : celui que
    /// la saisie dit pour lui, sinon celui que la compagnie a choisi (`droit::versement`). C'est le jour ou se fait la
    /// retenue a la source (CGI, art. 1671, 1, `atelier/reference/sources/code-general-des-impots/articles-20261021.md`),
    /// donc celui ou se lit le taux de PAS du salarie. Ce que le logiciel paie a toujours l'un ou l'autre (la case de la
    /// fiche Employeur, exigee : `droit::versement::Versement::de_la_fiche`) ; une paie importee n'a que ce que ses
    /// pieces disent : `None`, elles ne le disent pas.
    pub fn versement_dit(&self) -> R<Option<Jour>> {
        match (self.date_paiement, &self.versement) {
            (Some(d), _) => Ok(Some(d)),
            (None, Some(v)) => v.jour(self.mois, self.periode_payee()?.fin()).map(Some),
            (None, None) => Ok(None),
        }
    }

    /// Le jour du versement d'une paie que le logiciel fait, declare ou imprime (`versement_dit`) : une paie importee
    /// dont les pieces ne disent pas le jour n'en a pas, et ne se refait pas ici.
    pub fn date_du_versement(&self) -> R<Jour> {
        self.versement_dit()?.ok_or_else(|| {
            socle::echec::cle(
                socle::mots!("{} : la paie importée de {} ne dit pas le jour de son versement ; elle ne se refait pas ici.", self.nom, self.mois),
                "date_paiement",
            )
        })
    }

    /// Les mois AAAA-MM que couvre le contrat, du premier au dernier : un contrat sans fin court jusqu'au mois de paie.
    /// Refus : un contrat sans fin qui commence apres le mois de paie.
    pub fn mois_du_contrat(&self) -> R<Vec<Mois>> {
        Ok(self.contrat().fermee_au(self.fin_mois())?.mois())
    }

    // ------------------------------------------------------------ les lieux

    /// Ou se joue CE jour-la : la date, puis le planning, puis l'engagement.
    pub fn lieu_de(&self, jour: &Jour) -> String {
        match [self.lieux.get(jour), self.planning_lieux.get(jour)].into_iter().flatten().find(|l| !l.is_empty()) {
            Some(l) => l.clone(),
            None => self.lieu.clone(),
        }
    }

    /// Tous les jours connus du contrat : ceux du mois, puis le planning.
    pub fn dates_du_contrat(&self) -> Vec<Jour> {
        let mut v = self.dates_travail.clone();
        v.extend(&self.planning);
        v
    }

    pub fn planning_connu(&self) -> bool {
        !self.planning.is_empty()
    }

    /// Les lieux du contrat, dans l'ordre des dates, sans repetition.
    pub fn lieux_joues(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for j in self.dates_du_contrat() {
            let ou = self.lieu_de(&j);
            if !ou.is_empty() && !out.contains(&ou) {
                out.push(ou);
            }
        }
        out
    }

    /// [(lieu, [dates])] dans l'ordre des dates, sans retrier.
    pub fn dates_par_lieu(&self, planning: bool) -> Vec<(String, Vec<Jour>)> {
        let mut out: Vec<(String, Vec<Jour>)> = Vec::new();
        let jours = if planning { self.dates_du_contrat() } else { self.dates_travail.clone() };
        for j in jours {
            let ou = self.lieu_de(&j);
            match out.last_mut() {
                Some((dernier, dates)) if *dernier == ou => dates.push(j),
                _ => out.push((ou, vec![j])),
            }
        }
        out
    }

    // -------------------------------------------------------- forme canonique

    /// La forme canonique d'un engagement : une ecriture stable, pour les empreintes.
    pub fn canon(&self) -> R<paie_ecrite::FormeDEngagement> {
        let par_mois = |x: Option<Par<Heures, NombreDeMois>>| x.map(courte);
        Ok(paie_ecrite::FormeDEngagement {
            salarie: self.salarie.clone(),
            spectacle: self.spectacle.clone(),
            dates_travail: self.dates_travail.clone(),
            lignes: self.lignes.iter().map(LignePaie::canon).collect(),
            mentions: self.mentions.iter().map(ligne::Mention::canon).collect(),
            contrat: self.contrat(),
            numero: self.numero.clone(),
            mois: self.mois,
            planning: self.planning.clone(),
            planning_lieux: self.planning_lieux.clone(),
            jours: self.jours,
            jours_contrat: self.jours_contrat,
            date_paiement: self.date_paiement.clone(),
            taux_cachet: self.taux_cachet.map(courte),
            cachets: self.cachets,
            heures: self.heures.map(courte),
            lieu: self.lieu.clone(),
            lieux: self.lieux.clone(),
            emploi: self.emploi.clone(),
            // Ecrit seulement quand il est dit.
            etablissement: self.etablissement.clone(),
            nature: self.nature,
            quotite_contrat: par_mois(self.quotite_contrat),
            quotite_reference_saisie: par_mois(self.quotite_reference_saisie),
            modalite_temps_travail_saisie: self.modalite_temps_travail_saisie.clone(),
            motif_recours: self.motif_recours.clone(),
            alternance: self.alternance,
            motif_rupture: self.motif_rupture.clone(),
            notification_rupture: self.notification_rupture.clone(),
            preavis: self.preavis.clone(),
            transaction: self.transaction.clone(),
            suspensions: self.suspensions.clone(),
            // Ecrit seulement quand la saisie le dit.
            contrat_ecrit: if self.ecrit.est_vide() {
                None
            } else {
                Some(self.ecrit.clone())
            },
            // Ce qui se deduit de l'engagement : sa periode, sa quotite, ses mois.
            periode: self.periode_payee()?,
            quotite: self.quotite()?,
            sans_paie: self.sans_paie(),
            place: self.place_du_mois()?,
            mois_du_contrat: self.mois_du_contrat()?,
        })
    }

    /// L'ENGAGEMENT QU'UNE PAIE ECRITE PORTE, relu de sa forme (`canon`, ecrite par la validation : `relire::ecrire`) et
    /// d'elle seule : rien ne s'y recalcule, rien ne s'y relit d'aujourd'hui (le jour du versement que la paie a dit,
    /// `Paie::forme`, l'emploi qu'elle a resolu, ses cachets et ses heures). `nom` : le salarie tel qu'un refus le nomme.
    /// La forme ne garde pas ce que seule la DSN lit de la saisie (le dernier jour paye, la date et les termes d'avant
    /// d'un avenant) : il n'y est pas. C'est ce que le contrat disait sur cette version (`etats::paie_ecrite_relue`).
    pub(crate) fn de_sa_forme(f: &paie_ecrite::FormeDEngagement, nom: String) -> Engagement {
        Engagement {
            salarie: f.salarie.clone(),
            nom,
            spectacle: f.spectacle.clone(),
            dates_travail: f.dates_travail.clone(),
            lignes: f.lignes.clone(),
            mentions: f.mentions.clone(),
            contrat: f.contrat,
            numero: f.numero.clone(),
            mois: f.mois,
            planning: f.planning.clone(),
            planning_lieux: f.planning_lieux.clone(),
            jours: f.jours,
            jours_contrat: f.jours_contrat,
            date_paiement: f.date_paiement,
            cout_vise: None,
            perdu_aux_conges: None,
            versement: None,
            taux_cachet: f.taux_cachet,
            cachets: f.cachets,
            heures: f.heures,
            lieu: f.lieu.clone(),
            lieux: f.lieux.clone(),
            emploi: f.emploi.clone(),
            etablissement: f.etablissement.clone(),
            nature: f.nature,
            quotite_contrat: f.quotite_contrat,
            quotite_reference_saisie: f.quotite_reference_saisie,
            modalite_temps_travail_saisie: f.modalite_temps_travail_saisie,
            motif_recours: f.motif_recours,
            alternance: f.alternance,
            motif_rupture: f.motif_rupture,
            notification_rupture: f.notification_rupture,
            preavis: f.preavis.clone(),
            dernier_jour_paye: None,
            date_modification: None,
            transaction: f.transaction.clone(),
            suspensions: f.suspensions.clone(),
            avant: None,
            periode: None,
            sans_remuneration: None,
            lignes_des_periodes: Vec::new(),
            metier: None,
            niveau: None,
            // `canon` ne l'ecrit que dit : absent, rien n'etait dit.
            ecrit: match &f.contrat_ecrit {
                Some(c) => c.clone(),
                None => ContratEcrit::default(),
            },
            sans_spectacle: None,
            kilometres_a_dire: None,
        }
    }
}

// ------------------------------------------------------- depuis un fichier

/// UNE LIGNE DE FRAIS NE FAIT PAS LES JOURS DE L'ENGAGEMENT (`ligne::Frais`, rangee comme telle a la porte : sa rubrique
/// est de nature `frais`). Un remboursement de frais professionnels n'est pas un revenu d'activite
/// (CSS L136-1-1, `atelier/reference/sources/code-de-la-securite-sociale/articles-20260923.md`, l. 47) : ce qui fait le
/// debut, la fin et les jours d'un engagement, ce sont ses lignes de travail. Le frais d'un voyage pour rejoindre le
/// lieu de travail, ou en revenir, est a la charge de l'employeur (CCN 1285, art. VIII.5.1, KALIARTI000005808081,
/// `conventions/`) : il se paie avec l'engagement qui le porte, au mois de
/// celui-ci, quel que soit son jour. Le temps du trajet, lui, est du travail ou une servitude qui se compte (art.
/// VIII.1, KALIARTI000023306777) : il se saisit sur une ligne de travail, qui fait son jour.
///
/// Les jours des lignes de travail, ceux du mois (`planning` faux) ou ceux du planning : leur reunion, dedoublonnee,
/// chacun nu ou detaille `{jour, lieu}` quand une ligne dit ou elle se joue.
pub(crate) fn jours_des_lignes(lignes: &[LignePaie], planning: bool) -> Vec<DateDeLigne> {
    let (mut out, mut vus) = (Vec::new(), BTreeSet::new());
    for l in lignes.iter().filter(|l| l.fait_des_jours()) {
        for j in if planning { l.planning() } else { l.dates() } {
            if !vus.insert(j.jour()) {
                continue;
            }
            // Le lieu de la date, sinon celui de la ligne ; ni l'un ni l'autre : la date est nue.
            let ou: String = j.lieu().or_else(|| l.lieu().map(String::from)).into_iter().collect();
            out.push(DateDeLigne::au(j.jour(), ou));
        }
    }
    out
}

/// LES LIGNES D'UN MOIS SANS FAITS d'un contrat d'usage, tirees des lignes `source` du dernier mois qui en dit
/// (`stock::Objet::lignes_du_planning`) : une ligne par ligne qui a des jours au planning de `mois` ou apres, a la meme
/// rubrique, au meme taux et au meme lieu, ses jours de `mois` en dates et ceux d'apres au planning ; une par date quand
/// l'unite se compte ainsi (`ligne::QuantiteDeLigne::par_dates` : un cachet, une journee, un service, une nuitee...) ;
/// une autre (des heures, des repas) ne se deduit pas d'un nombre de jours : sans quantite, a completer ; les heures par unite d'une ligne qui les dit, celles que la ligne portait en tete (une semaine, une ligne
/// sans jour de son mois, une ligne ecrite avant que ses jours disent les leurs : `UnitesEtHeures::heures_ecrites`), que
/// ses jours de `mois` prennent ; sinon ils arrivent vides, et se saisissent.
///
/// `nulles` : l'engagement porte une validation d'avant les mois a completer (`stock::Validation::mois_a_completer`),
/// ecrite quand une telle ligne valait une quantite nulle et que son fichier ne gardait pas les faits d'un mois qui
/// egalaient ces lignes : il se lit tel qu'il s'ecrivait (AGENTS.md, regle de travail 2, « Une mise a jour ne ferme
/// jamais une compagnie »), la quantite nulle.
pub(crate) fn lignes_du_planning(catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>, source: &[LignePaie], mois: Mois, nulles: bool) -> R<Vec<LignePaie>> {
    let mois_de = |x: &DateDeLigne| x.jour().mois_civil();
    let mut lignes = Vec::new();
    let avec_des_jours: Vec<(&LignePaie, Vec<DateDeLigne>, Vec<DateDeLigne>)> = source
        .iter()
        .map(|l| (l, l.planning().iter().filter(|x| mois_de(x) == mois).cloned().collect::<Vec<_>>(), l.planning().iter().filter(|x| mois_de(x) > mois).cloned().collect::<Vec<_>>()))
        .filter(|(_, dedans, apres)| !dedans.is_empty() || !apres.is_empty())
        .collect();
    // Seule une ligne qui a des jours ici lit sa rubrique.
    if avec_des_jours.is_empty() {
        return Ok(lignes);
    }
    let catalogue = catalogues.as_deref().map_err(Clone::clone)?;
    for (l, dedans, apres) in avec_des_jours {
        let r = catalogue.rubrique(l.rubrique(), &mois.dernier_jour())?;
        let unite = r.unite;
        // Vide n'est pas zero : des heures ne se deduisent pas d'un nombre de jours, la ligne arrive sans quantite, et la
        // carte de ce mois la dit a completer tant qu'on ne l'a pas tapee ; un engagement deja valide la lit nulle, telle
        // qu'il l'a ecrite.
        let quantite = match ligne::QuantiteDeLigne::par_dates(&r, socle::compte::Compte::de(dedans.iter()))? {
            None if nulles => ligne::QuantiteDeLigne::nulle(unite),
            dite => dite,
        };
        lignes.push(match (l, l.avec_les_jours(dedans, apres)) {
            (_, LignePaie::Unites(x)) => LignePaie::Unites(ligne::Unites { quantite, ..x }),
            // Les heures que la ligne portait en tete vont a ses jours de ce mois (`UnitesEtHeures::tenue`) ; celles que
            // ses jours du mois d'avant disaient ne passent pas a un jour qui n'a pas les siennes.
            (LignePaie::UnitesEtHeures(source), LignePaie::UnitesEtHeures(x)) => {
                let heures = source.heures_ecrites();
                LignePaie::UnitesEtHeures(ligne::UnitesEtHeures { quantite, heures, ..x }.tenue(ligne::QuantiteDeLigne::se_compte_par_jour(unite))?)
            }
            (_, LignePaie::Frais(x)) => LignePaie::Frais(ligne::Frais { quantite, ..x }),
            (_, autre) => return Err(socle::refus!(socle::du_logiciel!("La ligne {} n'a pas de planning."), autre.rubrique())),
        });
    }
    Ok(lignes)
}

/// LES CACHETS ET LES HEURES D'UN ENGAGEMENT, ceux que la DSN declare en activite (S21.G00.53.002 : `declarations::dsn`,
/// `MesureDActivite`), calcule ou importe : chacune de ses lignes dit sa quantite dans l'unite de sa rubrique, et les
/// heures qu'elle fait compter, sous le signe de sa rubrique (une absence en retire). Heures, cachets et jours sont trois
/// grandeurs independantes (ARCHITECTURE, « Heures, cachets et jours ») :
/// - les cachets, la somme des lignes de cachets (chacune un nombre entier, `Cachets`), sans zero inutile ;
/// - les heures, celles des autres lignes ; aucune quand elles sont nulles, dans leur forme la plus courte. Pour un
///   contrat paye au mois (`mensuel`), ce sont les heures de travail remunere : la quotite payee moins les absences,
///   comptees au reel (`imprevus::lignes_du_mois`). Au reel, un mois entier d'absence (154 h en septembre 2026) depasse
///   la quotite lissee (151,67 h) : l'activite remuneree est alors 0.00, jamais negative -- « Pour un individu
///   entierement absent sur le mois, avec une valeur a « 0.00 » », et « Si une DSN contient une activite negative sur la
///   periode courante, elle sera rejetee par l'assurance chomage » (fiche DSN 2640, `atelier/reference/sources/suspension-
///   non-remuneree/net-entreprises-fiche2640-volumes-activite-s21g00-53-20260929.txt`, « Regles generales »).
pub(crate) fn cachets_et_heures(lignes: impl IntoIterator<Item = (Option<ligne::QuantiteDeLigne>, Heures)>, mensuel: bool) -> (Cachets, Option<Heures>) {
    let (mut cachets, mut autres) = (Cachets::ZERO, Heures::ZERO);
    for (quantite, heures) in lignes {
        match quantite {
            Some(ligne::QuantiteDeLigne::Cachets(q)) => cachets += q,
            _ => autres += heures,
        }
    }
    let autres = if mensuel { autres.max(Heures::ZERO) } else { autres };
    (sans_zero(cachets), (!autres.est_nul()).then(|| courte(autres)))
}

/// Les jours, sans doublon, que des lignes jouent ou planifient.
pub(crate) fn jours_de_lignes(lignes: &[LignePaie]) -> socle::compte::Compte {
    let mut vus: BTreeSet<Jour> = jours_des_lignes(lignes, false).iter().map(DateDeLigne::jour).collect();
    vus.extend(jours_des_lignes(lignes, true).iter().map(DateDeLigne::jour));
    socle::compte::Compte::de(vus)
}

/// Le salarie qu'un refus nomme en tete, tel que l'ecran le nomme partout (`Contexte::nomme` : « NOM Prénom ») ;
/// « Cet engagement » quand la carte n'a pas encore de salarie.
pub(crate) fn salarie_nomme(ctx: &Contexte, salarie: Option<&IdSalarie>) -> String {
    match salarie {
        Some(c) => ctx.nomme(c),
        None => "Cet engagement".to_string(),
    }
}

/// L'ALTERNANCE QUE DIT LA CARTE : un contrat d'apprentissage, un contrat de professionnalisation, ou un CDI qui commence par
/// l'une des deux (la case de sa fin est remplie). Ce qui manque a un apprentissage se demande.
fn alternance_de(v: &carte::CarteLue, qui: &str) -> R<Option<droit::alternance::Alternance>> {
    use droit::alternance::{Alternance, ContratDAlternance as C};
    use droit::contrat_d_apprentissage::Formation;
    let au_terme = |contrat: C| Some(Alternance { contrat, jusqu_au: None });
    let valide = match v {
        carte::CarteLue::CdduSansSpectacle(_) => return Ok(None),
        carte::CarteLue::Valide(v) => v,
    };
    if let carte::CarteValide::Cdi(c) = valide {
        if let Some(fin) = [c.fin_d_apprentissage, c.fin_de_professionnalisation].into_iter().flatten().find(|f| *f < c.debut) {
            return Err(socle::refus!("{} : son apprentissage ou sa professionnalisation finit le {}, avant le début de son contrat, le {}. Corriger la date, sous « Avancé ».", qui, fin.jj_mm_aaaa(), c.debut.jj_mm_aaaa()));
        }
    }
    Ok(match valide {
        carte::CarteValide::Apprentissage(c) => au_terme(C::Apprentissage(Formation { annee_au_debut: c.annee_d_apprentissage, diplome: c.diplome_prepare, majoree: c.deja_ce_niveau == Some(true) })),
        carte::CarteValide::Professionnalisation(c) => au_terme(C::Professionnalisation { bac_pro: c.bac_pro == Some(true) }),
        carte::CarteValide::Cdi(c) => match (c.fin_d_apprentissage, c.fin_de_professionnalisation) {
            (None, None) => None,
            (None, jusqu_au) => Some(Alternance { contrat: C::Professionnalisation { bac_pro: c.bac_pro == Some(true) }, jusqu_au }),
            (jusqu_au, None) => {
                let (Some(annee_au_debut), Some(diplome)) = (c.annee_d_apprentissage, c.diplome_prepare) else {
                    return Err(socle::refus!("{} : son CDI commence par une période d'apprentissage. Dire aussi, sous « Avancé », l'année d'apprentissage au début et le diplôme préparé.", qui));
                };
                Some(Alternance { contrat: C::Apprentissage(Formation { annee_au_debut, diplome, majoree: c.deja_ce_niveau == Some(true) }), jusqu_au })
            }
            (Some(_), Some(_)) => {
                return Err(socle::refus!("{} : son CDI commence par un apprentissage ou par une professionnalisation, pas par les deux. Vider l'une des deux dates de fin, sous « Avancé ».", qui));
            }
        },
        carte::CarteValide::CdduSpectacle(_) | carte::CarteValide::Cdd(_) | carte::CarteValide::Stage(_) => None,
    })
}

/// CE QUE LA NATURE DECIDE D'UN ENGAGEMENT, lu de la variante de sa carte valide par un `match` exhaustif : un CDDU joue
/// un spectacle et se paie au cachet, au taux du mois quand sa carte n'en dit pas ; un contrat paye au mois dit ses heures
/// (et un CDD son motif). Ce qu'une nature n'a pas n'est rien.
struct Termes {
    spectacle: Option<IdSpectacle>,
    taux_cachet: Option<Par<Montant, Cachets>>,
    quotite_contrat: Option<Par<Heures, NombreDeMois>>,
    quotite_reference: Option<Par<Heures, NombreDeMois>>,
    modalite_temps_travail: Option<ModaliteDuTempsDeTravail>,
    motif_recours: Option<MotifDeRecours>,
    personne_remplacee: Option<String>,
    repartition_horaire: Option<String>,
}

impl Termes {
    /// `ecrit` : le `taux_cachet` que la carte ecrite porte (`saisie::Carte`, cle gardee), qu'aucune case ne saisit plus
    /// mais qu'une carte ecrite avant peut dire : il passe avant celui du mois.
    fn de(v: &carte::CarteLue, ecrit: Option<Par<Montant, Cachets>>, cachet_du_mois: Option<Par<Montant, Cachets>>) -> Termes {
        // Le taux d'un cachet est celui de sa ligne (`Engagement::nouveau`) ; sans ligne de cachet, celui que la carte
        // ecrit, sinon celui du mois.
        let cddu = |spectacle: Option<IdSpectacle>| Termes {
            spectacle,
            taux_cachet: match ecrit {
                Some(t) => Some(t),
                None => cachet_du_mois,
            },
            quotite_contrat: None,
            quotite_reference: None,
            modalite_temps_travail: None,
            motif_recours: None,
            personne_remplacee: None,
            repartition_horaire: None,
        };
        let v = match v {
            carte::CarteLue::CdduSansSpectacle(_) => return cddu(None),
            carte::CarteLue::Valide(v) => v,
        };
        match v {
            carte::CarteValide::CdduSpectacle(c) => cddu(Some(c.spectacle.clone())),
            // Un contrat payé au mois ne prend pas le cachet par défaut du mois : son calcul ne le lit pas, et sa paie ne
            // se recalcule pas quand il change.
            carte::CarteValide::Cdi(c) => Termes {
                spectacle: None,
                taux_cachet: None,
                quotite_contrat: Some(c.quotite_contrat),
                quotite_reference: c.quotite_reference,
                modalite_temps_travail: c.modalite_temps_travail.clone(),
                motif_recours: None,
                personne_remplacee: None,
                repartition_horaire: c.repartition_horaire.clone(),
            },
            carte::CarteValide::Cdd(c) => Termes {
                spectacle: None,
                taux_cachet: None,
                quotite_contrat: Some(c.quotite_contrat),
                quotite_reference: c.quotite_reference,
                modalite_temps_travail: c.modalite_temps_travail.clone(),
                motif_recours: Some(c.motif_recours),
                personne_remplacee: c.personne_remplacee.clone(),
                repartition_horaire: c.repartition_horaire.clone(),
            },
            // Son motif de recours est celui que sa nature fixe (`Nature::motif_recours_fixe`), comme celui d'un CDDU.
            carte::CarteValide::Professionnalisation(c) => Termes {
                spectacle: None,
                taux_cachet: None,
                quotite_contrat: Some(c.quotite_contrat),
                quotite_reference: c.quotite_reference,
                modalite_temps_travail: c.modalite_temps_travail.clone(),
                motif_recours: None,
                personne_remplacee: None,
                repartition_horaire: None,
            },
            // Un stage n'a ni duree contractuelle ni motif : ses heures sont celles de sa presence (`stage::presence`).
            carte::CarteValide::Stage(_) => Termes {
                spectacle: None,
                taux_cachet: None,
                quotite_contrat: None,
                quotite_reference: None,
                modalite_temps_travail: None,
                motif_recours: None,
                personne_remplacee: None,
                repartition_horaire: None,
            },
            carte::CarteValide::Apprentissage(c) => Termes {
                spectacle: None,
                taux_cachet: None,
                quotite_contrat: Some(c.quotite_contrat),
                quotite_reference: c.quotite_reference,
                modalite_temps_travail: c.modalite_temps_travail.clone(),
                motif_recours: None,
                personne_remplacee: None,
                repartition_horaire: None,
            },
        }
    }
}

/// Ce que `conges::lignes_du_mois` rend pour un engagement paye
/// au mois.
pub type LignesPermanent<'a> =
    &'a dyn Fn(&Contexte, &VariablesDeLaCompagnie, &saisie::Carte, Mois) -> R<conges::LignesDUnMois>;

/// L'EMPLOI QUE LA CARTE `carte` FAIT DECLARER (`EmploiEngagement`), tel que l'engagement le porte et que sa fiche le lit
/// (`emplois::emploi_de`) : ce que la carte ecrit a la main, puis le metier de la carte resolu (`emplois::resoudre` : six
/// champs declares et son libelle lisible). Le cadre est celui du metier, au niveau que la carte dit, dans la convention
/// du contrat (celle que la DSN declare, `minima::idcc_du_contrat`) ; seule la cle gardee d'une carte ecrite avant le dit
/// autrement (`saisie::Carte.cadre`). Une carte qui dit un niveau sans metier le dit du metier de la fiche de son salarie
/// (celui que la paie applique), quand ce metier a un niveau a dire (`emplois::Metier::niveau_a_dire`) : il se resout de
/// meme, et n'en prend que ce que le niveau decide, la PCS-ESE et les statuts conventionnel et categoriel ; l'emploi et son
/// libelle restent ceux de la fiche. Une carte sans metier choisi qui a ecrit l'emploi que sa case montrait
/// (`emploi_montre`) le fait declarer tout entier (`EmploiEngagement::entier`) ; une carte ecrite avant lui (sans emploi
/// ni libelle ecrits) lit la fiche de son salarie, comme elle l'a toujours fait. L'engagement (`engagements`) et le
/// solde de tout compte (`solde`) le lisent ici.
pub(crate) fn emploi_de_la_carte(ctx: &Contexte, carte: &saisie::Carte, qui: &str) -> R<droit::emplois::EmploiEngagement> {
    // Une carte enregistree sans metier choisi a ecrit ce que sa case « Métier » montrait (`emploi_montre`), l'emploi et
    // son libelle ensemble : l'emploi de l'engagement est celui-la, tout entier, et rien ne se relit de la fiche de son
    // salarie. Un libelle sans emploi ne dit pas quel metier declarer : le calcul refuse en nommant le metier.
    if let (None, Some(affichage)) = (&carte.metier, &carte.emploi_affichage) {
        let Some(ecrit) = carte.emploi.clone() else {
            return Err(socle::echec::cle(
                socle::mots!("{} : le métier « {} » ne dit pas l'emploi à déclarer ; le choisir sur la carte.", qui, affichage),
                saisie::Champ::Metier.nom(),
            )
            .reclasser(socle::echec::Classe::SaisieIncomplete));
        };
        return Ok(droit::emplois::EmploiEngagement { ecrit, emploi_affichage: Some(affichage.clone()), entier: true });
    }
    let nomme = |m: socle::echec::Echec| m.reformuler(|p| format!("{} : {}", qui, p));
    let resolu = |m: emplois::Metier, salarie: &droit::fiche::FicheSalarie| -> R<emplois::ChampsDuMetier> {
        let feminin = salarie.sexe() == Some(droit::fiche::Sexe::Feminin);
        let spectacle = carte.spectacle.as_ref().map(|s| fiche_du_spectacle(ctx, s)).transpose()?;
        let idcc = ctx.entreprise.idcc.dite().map(|i| crate::minima::idcc_du_contrat(i, spectacle.as_ref(), &salarie.champs, Some(&m))).transpose()?;
        emplois::resoudre(&m, carte.cadre, feminin, idcc.as_ref(), carte.niveau.as_ref()).map_err(nomme)
    };
    // `du_metier` : le metier de la carte, dont tout se prend ; `du_niveau` : ce que le niveau dit decide, de l'un ou de
    // celui de la fiche.
    let (du_metier, du_niveau) = match (&carte.metier, &carte.niveau, &carte.salarie) {
        (Some(code), _, _) => {
            let salarie = fiche_du_salarie(ctx, carte.salarie.as_ref().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))?)?;
            // Le metier tel que l'engagement l'a choisi (`saisie::Carte::metier_lu`).
            let m = code.metier_tel_que_choisi(carte.metier_cree.as_ref(), &ctx.lu).map_err(nomme)?;
            let r = resolu(m, &salarie)?;
            (Some(r.clone()), Some(r))
        }
        (None, Some(_), Some(cle)) => {
            let salarie = fiche_du_salarie(ctx, cle)?;
            let de_la_fiche = match droit::fiche::Lue::dite(&salarie.champs.code_emploi_ft) {
                Some(c) => emplois::CodeEmploi::du_code_declare(c)?,
                None => None,
            };
            match de_la_fiche.map(|code| code.metier(&ctx.lu).map_err(nomme)).transpose()? {
                Some(m) if m.niveau_a_dire() => (None, Some(resolu(m, &salarie)?)),
                _ => (None, None),
            }
        }
        (None, _, _) => (None, None),
    };
    // Une carte sans metier declare le code que le metier de la fiche de son salarie fait declarer
    // (`Metier::code_emploi_ft`) : le code ouvert voisin quand la table ART a ferme celui de la fiche (une fiche MEN050
    // declare MEN010, CCH-18) ; le libelle reste celui de la fiche, dont le metier n'a pas change.
    let voisin_de_la_fiche = match (&carte.metier, &carte.salarie) {
        (None, Some(cle)) => {
            let salarie = fiche_du_salarie(ctx, cle)?;
            let code_de_la_fiche = droit::fiche::Lue::dite(&salarie.champs.code_emploi_ft);
            match code_de_la_fiche.map(emplois::CodeEmploi::du_code_declare).transpose()?.flatten() {
                Some(code) => {
                    let mf = code.metier(&ctx.lu).map_err(nomme)?;
                    let declare = mf.code_emploi_ft();
                    match code_de_la_fiche.filter(|c| **c != declare) {
                        Some(_) => {
                            let affichage = match droit::fiche::Lue::dite(&salarie.champs.emploi_affichage) {
                                Some(a) => a.clone(),
                                None => mf.libelle(),
                            };
                            Some((declare, affichage))
                        }
                        None => None,
                    }
                }
                None => None,
            }
        }
        _ => None,
    };
    // Ce que la carte ecrit de l'emploi passe avant ce que le catalogue dit de son metier.
    let (m, n) = (du_metier.as_ref(), du_niveau.as_ref());
    let a_la_main = carte.emploi.as_ref();
    let emploi_ecrit = a_la_main.and_then(|e| e.emploi.clone()).filter(|s| !s.is_empty());
    Ok(droit::emplois::EmploiEngagement {
        // Le libelle que `resoudre` a donne a CE metier, feminin compris, quand la carte n'ecrit pas d'emploi (un `emploi`
        // ecrit a la main dirait un autre metier que lui).
        emploi_affichage: if emploi_ecrit.is_none() { m.map(|d| d.emploi_affichage.clone()).or_else(|| voisin_de_la_fiche.as_ref().map(|(_, a)| a.clone())) } else { None },
        ecrit: droit::emplois::EmploiEcrit {
            pcs_ese: a_la_main.and_then(|e| e.pcs_ese.clone()).or_else(|| n.and_then(|d| d.pcs_ese.clone())),
            code_emploi_ft: a_la_main
                .and_then(|e| e.code_emploi_ft.clone())
                .or_else(|| m.and_then(|d| d.code_emploi_ft.clone()))
                .or_else(|| voisin_de_la_fiche.as_ref().map(|(c, _)| c.clone())),
            statut: a_la_main.and_then(|e| e.statut).or_else(|| m.map(|d| d.statut)),
            statut_conventionnel: a_la_main.and_then(|e| e.statut_conventionnel).or_else(|| n.and_then(|d| d.statut_conventionnel)),
            statut_categoriel_rc: a_la_main.and_then(|e| e.statut_categoriel_rc).or_else(|| n.map(|d| d.statut_categoriel_rc)),
            emploi: emploi_ecrit.or_else(|| m.map(|d| d.emploi.clone())),
        },
        entier: false,
    })
}

/// CE QUE LA CASE « Métier » D'UN CONTRAT D'USAGE SANS METIER CHOISI MONTRE, et que sa validation ecrit sur lui
/// (Leandre, 16/12/2026 : « ce qu'on voit dans la case est ce qui est enregistré » ; `etats::avec_l_emploi_montre`) :
/// l'emploi que sa paie declare, la fiche de son salarie sous ce que la carte ecrit (`emploi_de_la_carte`,
/// `emplois::emploi_de`), lue au jour ou la paie la lit (le premier jour du contrat, `calcul::fiche_de_l_engagement`),
/// et son libelle : celui de cet emploi, sinon celui du metier que nomme son code, sinon l'emploi que la fiche fait
/// declarer. `None` : la carte choisit un metier, a deja ecrit le sien, est importee (elle garde l'emploi de son
/// bulletin), est payee au mois, ne nomme ni salarie ni nature, n'a pas encore de jour, ou la fiche ne dit aucun des six
/// champs ni aucun libelle (la case est vide, rien ne s'ecrit).
pub(crate) fn emploi_montre(ctx: &Contexte, carte: &saisie::Carte, qui: &str) -> R<Option<(emplois::EmploiEcrit, String)>> {
    if carte.metier.is_some() || carte.emploi_affichage.is_some() || carte.importe == Some(true) {
        return Ok(None);
    }
    let (Some(cle), Some(nature)) = (&carte.salarie, carte.nature) else { return Ok(None) };
    // Un contrat paye au mois declare chaque mois la fiche de sa derniere periode (`calcul::fiche_de_l_engagement`,
    // norme DSN 2026.1, § 2.1.2.4) : aucun emploi d'un seul jour n'est le sien, il n'en fige pas.
    if nature.proprietes()?.mensuelle() {
        return Ok(None);
    }
    let Some(jour) = carte.debut_lu() else { return Ok(None) };
    let fiche = emplois::emploi_de(&ctx.salarie_au(cle, &jour)?, &emploi_de_la_carte(ctx, carte, qui)?)?;
    let dit = |v: &Option<String>| v.as_ref().filter(|s| !s.trim().is_empty()).cloned();
    let ecrit = emplois::EmploiEcrit {
        emploi: dit(&fiche.emploi),
        pcs_ese: fiche.pcs_ese.clone(),
        code_emploi_ft: fiche.code_emploi_ft.clone(),
        statut: fiche.statut,
        statut_conventionnel: fiche.statut_conventionnel,
        statut_categoriel_rc: fiche.statut_categoriel_rc,
    };
    // L'emploi se fige des que la fiche en dit l'un des six champs : un CDI ou un CDD hors intermittence n'a pas de code
    // emploi (la DSN ecrit 999SPT, `declarations::dsn`), et son emploi n'en est pas moins celui que la case montre.
    if ecrit == emplois::EmploiEcrit::default() {
        return Ok(None);
    }
    let du_catalogue = match ecrit.code_emploi_ft.as_ref().map(emplois::CodeEmploi::du_code_declare).transpose()?.flatten() {
        Some(c) => Some(c.metier(&ctx.lu)?.libelle()),
        None => None,
    };
    let Some(libelle) = dit(&fiche.emploi_affichage).or(du_catalogue).or_else(|| dit(&fiche.emploi)) else { return Ok(None) };
    Ok(Some((ecrit, libelle)))
}

/// Les engagements d'un fichier de mois,
/// construits avant tout calcul. `lignes_permanent` fournit les lignes d'un
/// engagement paye au mois ; les avertissements rendus vont avec, un jeu par
/// engagement (vide hors des permanents). `lecture` : qui lit les cartes (`LectureDesCartes`). `en_saisie` : les
/// engagements de la saisie qui se calculent comme leur validation (`etats::CommeLeurValidation`) ; chaque carte se
/// construit sous la sienne (`CommeLeurValidation::pour_la_carte`).
pub(crate) fn engagements(
    ctx: &Contexte,
    compagnie: &VariablesDeLaCompagnie,
    data: &saisie::VueDuMois,
    en_saisie: &etats::CommeLeurValidation,
    lignes_permanent: LignesPermanent,
    lecture: LectureDesCartes<'_>,
) -> R<(Vec<Engagement>, Vec<Vec<Avis>>)> {
    socle::compteurs::compter(socle::compteurs::Compteur::EngagementsDUnMoisConstruits);
    let mois_dit = data.mois;
    // Le taux du mois, s'il en ecrit un ; sinon rien (regle 1).
    let defaut_taux = data.taux_cachet;
    let (mut out, mut dits) = (Vec::new(), Vec::new());
    // CE QUI N'EST PAS VALIDE N'EXISTE PAS (`atelier/AGENTS.md`) : une carte compte, dans le meme mois, ce que les cartes
    // valides de son salarie ont pris (les trajets, l'abonnement, les kilometres) ; une carte en saisie n'y ajoute rien
    // pour une autre. Sa validation ne lit pas davantage : elle ne calcule que les cartes valides et la sienne, comptee
    // valide (`etats::calculer_les_rangs`).
    // Ce que les cartes valides du mois ont deja pris en charge des trajets de chaque salarie (`forfait_mobilites_au_dela`).
    let mut transports: BTreeMap<IdSalarie, TransportsDeLAnnee> = BTreeMap::new();
    // La prise en charge obligatoire de l'abonnement de transport de chaque salarie dans les cartes valides du mois
    // (`abonnement_du_mois`) ; le refus d'une ligne qui ne dit pas son prix ou sa part, pour la carte qui le compte.
    let mut abonnements: BTreeMap<IdSalarie, R<Montant>> = BTreeMap::new();
    // Les kilometres que les cartes valides du mois ont deja payes a chaque salarie, et ce qui manque pour les compter
    // (`kilometres_au_bareme`).
    let mut kilometres: BTreeMap<IdSalarie, (droit::kilometrique::KilometresDeLAnnee, Option<Echec>)> = BTreeMap::new();
    let regles = ctx.lu.regles()?;
    for c in &data.engagements {
        if let (Some(s), Some(l)) = (c.salarie.as_ref(), c.lignes.as_ref()) {
            let total = abonnements.entry(s.clone()).or_insert(Ok(Montant::ZERO));
            if c.valide.is_none() {
                continue;
            }
            if let Ok(t) = total {
                match abonnement_obligatoire_des_lignes(l, &regles, &salarie_nomme(ctx, Some(s))) {
                    Ok(m) => *t += m,
                    Err(e) => *total = Err(e),
                }
            }
        }
    }
    for (rang, carte) in saisie::RangDansLeMois::de_chacun(&data.engagements) {
        // Les mois d'avant d'un engagement en saisie ne se lisent que pour sa carte (`etats::CommeLeurValidation::pour_la_carte`).
        let de_la_carte = en_saisie.pour_la_carte(compagnie, carte)?;
        let compagnie = &de_la_carte;
        let abonnement = abonnement_du_mois(ctx, carte, &abonnements, &regles);
        let qui = salarie_nomme(ctx, carte.salarie.as_ref());
        // Une carte en saisie dit la valeur a saisir de nouveau avant ce qu'elle ferait manquer, lue vide ; une carte validee
        // se lit, et son calcul seul refuse (`calcul::calculer_apres`).
        if carte.valide.is_none() && !matches!(lecture, LectureDesCartes::Relecture(_)) {
            ctx.exiger_lisible(droit::fiche::CeQueRegleUneCase::LaPaie, carte.debut_lu(), &carte.salarie, &carte.spectacle)?;
        }
        // Seule une carte valide entre dans le calcul : sa nature dite, ses cases obligatoires remplies, aucune case que
        // sa nature n'a pas (`carte::CarteValide::depuis`) ; la comparaison d'une paie importee lit aussi un CDDU sans
        // spectacle (`carte::CarteLue`). Ce qui depend de la nature se lit de sa variante.
        let valide = carte::CarteLue::depuis(carte, &qui, lecture)?;
        let nat = valide.nature().proprietes().map_err(|m| m.reformuler(|p| format!("{} : {}", qui, p)))?;
        let termes = Termes::de(&valide, carte.taux_cachet, defaut_taux);
        let tarifee;
        let carte = match lignes_au_tarif(ctx, carte.lignes(), mois_dit)? {
            Some(lignes) => {
                tarifee = saisie::Carte { lignes: Some(lignes), ..carte.clone() };
                &tarifee
            }
            None => carte,
        };
        if nat.mensuelle() {
            // Employer des permanents se declare, a partir d'un jour : un contrat paye au mois qui COMMENCE quand la
            // compagnie ne le dit pas se refuse ; celui commence avant que la case se decoche continue
            // (`permanents::Permanents`). Le jour d'un avenant qui le fait passer au mois : `stock::poser_la_saisie`.
            let debut = carte.debut.ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Debut))?;
            if !ctx.emploie_des_permanents_pendant(&socle::date::Periode::du_jour(debut)) {
                // Un stagiaire n'a ni complementaire sante ni prevoyance de la compagnie (`bareme::bareme_du_stage`).
                if nat.stage() {
                    return Err(socle::refus!(
                        concat!("{} : pour payer un stage qui commence le {}, cocher « La compagnie emploie aussi des salariés au mois » dans ", droit::page!(Employeur), " (bloc « Vos salariés »). Un stagiaire n'a besoin d'aucun contrat de santé ni de prévoyance."),
                        qui,
                        debut.jj_mm_aaaa()
                    ));
                }
                return Err(socle::refus!(
                    concat!("{} : cet engagement est un contrat payé au mois ({}) qui commence le {}, et la compagnie ne dit pas \
                     qu'elle emploie des salariés au mois ce jour-là.\n\
                     \x20 À faire, dans cet ordre : cocher « La compagnie emploie aussi des salariés au mois » dans \
                     ", droit::page!(Employeur), " (bloc « Vos salariés »), puis remplir ce que la case ouvre : la \
                     complémentaire santé de chaque permanent, obligatoire, et, pour un non-cadre de moins d'un an dans l'entreprise, son entrée dans la branche.\n\
                     \x20 Si ce n'était pas voulu : la nature se change sur la carte ; un intermittent au cachet est \
                     un « CDDU »."),
                    qui,
                    nat.libelle,
                    debut.jj_mm_aaaa()
                )
                .selon(&droit::avis::textes()?.sante_obligatoire));
            }
        }
        let jours = if nat.mensuelle() { Vec::new() } else { carte.dates() };
        // `lignes: []` ecrit est un mois du contrat sans cachet ; une ligne sans date est incomplete. Un rappel de salaire
        // n'a pas de jours (`ligne::RappelDeSalaire`) : un mois dont il est la seule ligne est un mois sans cachet, qui
        // le verse.
        if jours.is_empty() && !nat.mensuelle() && carte.lignes().iter().any(|l| l.rappel().is_none()) {
            return Err(a_finir(format!("{}{} Sans eux il n'y a ni début, ni fin, ni contrat.", qui, PAS_DE_JOUR)));
        }
        // Une paie ecrite se relit telle qu'elle a ete validee : ce qu'une saisie doit dire de plus depuis (le genre d'un
        // avantage en nature) ne la refuse pas.
        let relecture = matches!(lecture, LectureDesCartes::Relecture(_));
        match (lecture, nat.mensuelle()) {
            (LectureDesCartes::Relecture(_), _) => {}
            (_, true) => frais_d_un_mois_paye(ctx, carte.lignes(), &qui)?,
            (_, false) => lignes_d_un_contrat_d_usage(ctx, carte.lignes(), &qui)?,
        }
        if !relecture {
            lignes_dites(ctx, carte.lignes(), &qui)?;
        }
        rappels_d_un_mois_anterieur(ctx, carte.lignes(), mois_dit, &qui)?;
        // Les jours travailles d'un contrat paye au mois : ceux que le moteur tire du mois (`conges::lignes_du_mois`).
        let mut jours_du_mois: Option<Jours> = None;
        let mut sans_remuneration = None;
        let mut lignes_des_periodes = Vec::new();
        let mut kilometres_a_dire = None;
        let lignes = if let LectureDesCartes::Relecture(ecrites) = lecture {
            // UNE PAIE ECRITE SE RELIT TELLE QU'ELLE A ETE CALCULEE : ses lignes sont celles qu'elle a ecrites, abonnement,
            // forfait mobilites et rappels compris, et les jours travailles d'un permanent, les siens. Ses heures se
            // refont depuis ses jours, comme celles d'une carte (`stock::Objet::heures_lues`). Ses jours sans
            // remuneration ne se deduisent pas : son plafond se lit (`relire::paie_lue`).
            let ecrit = &rang.dans(ecrites).ok_or_else(|| socle::echec::paie_illisible("lignes"))?.engagement;
            dits.push(Vec::new());
            if nat.mensuelle() {
                jours_du_mois = Some(ecrit.jours);
            }
            let lues = ecrit.lignes.iter().cloned().map(|l| stock::Objet::heures_lues(&ctx.lu.catalogues, l, mois_dit)).collect::<R<Vec<_>>>()?;
            Some(lues).filter(|_| nat.mensuelle() || carte.lignes.is_some())
        } else {
            let lignes = if nat.mensuelle() {
                let m = lignes_permanent(ctx, compagnie, carte, mois_dit)?;
                dits.push(m.avis);
                jours_du_mois = Some(m.jours_travailles);
                sans_remuneration = Some(m.sans_remuneration);
                lignes_des_periodes = m.des_periodes;
                Some(m.lignes)
            } else {
                dits.push(activite_partielle::avis_du_contrat_d_usage(ctx, carte.lignes(), &mois_dit.dernier_jour())?.into_iter().collect());
                match &carte.lignes {
                    Some(l) => {
                        let l = frais_au_dela(entrees_des_frais(ctx, carte, l.clone(), mois_dit, &qui)?)?;
                        // Les heures des journees de grande amplitude, majorees (`amplitude`).
                        let l = amplitude::avec_les_majorations(ctx, compagnie, &data.engagements, rang, l, mois_dit)?;
                        // La prime d'anciennete de la convention (`presence`) ; les lignes d'une paie importee qu'on refait sont celles de
                        // ses pieces.
                        let l = if matches!(lecture, LectureDesCartes::Saisie) {
                            let (prime, avis) = presence::ligne_de_la_prime(ctx, compagnie, carte, &l, mois_dit)?;
                            if let Some(d) = dits.last_mut() {
                                d.extend(avis);
                            }
                            l.into_iter().chain(prime).collect()
                        } else {
                            l
                        };
                        let (l, manque) = kilometres_au_bareme(ctx, compagnie, carte, l, mois_dit, &mut kilometres, &qui)?;
                        kilometres_a_dire = manque;
                        Some(l)
                    }
                    None => None,
                }
            };
            // L'abonnement et le forfait mobilites durables, sur la carte de tout salarie (`se_saisit_au_mois`).
            let lignes = match lignes {
                Some(l) => {
                    let l = abonnement_au_dela(l, &regles, mois_dit.annee(), &qui)?;
                    Some(forfait_mobilites_au_dela(ctx, compagnie, carte, l, mois_dit, &mut transports, abonnement)?)
                }
                None => None,
            };
            lignes_du_calcul(lignes, carte.rappels_recus.as_deref())
        };
        // Un contrat d'usage commence dans l'ancien logiciel et continue ici : les jours du contrat entier comptent ceux
        // que les pieces importees attestent (`importe::Importe::jours_du_contrat_continue`).
        let continue_ = match &carte.jours_contrat {
            None if !nat.mensuelle() && carte.debut_lu().is_some_and(|d| d.mois_civil() < mois_dit) => {
                match compagnie.importe_que_continue(carte)? {
                    Some(i) => i.jours_du_contrat_continue(carte.jours_du_contrat()),
                    None => None,
                }
            }
            _ => None,
        };
        let assemble = Assemble {
            salarie: carte.salarie.clone(),
            spectacle: termes.spectacle,
            dates_travail: jours,
            taux_cachet: termes.taux_cachet,
            debut: carte.debut,
            fin: carte.fin,
            numero: carte.numero.clone(),
            mois: Some(mois_dit),
            jours: jours_dits(carte.jours, "jours")?.or(jours_du_mois),
            jours_contrat: jours_dits(carte.jours_contrat, "jours_contrat")?.or(continue_),
            planning: carte.planning(),
            lignes,
            date_paiement: carte.date_paiement,
            cout_vise: carte.cout_vise,
            lieu: carte.lieu.clone(),
            emploi: emploi_de_la_carte(ctx, carte, &qui)?,
            nature: Some(valide.nature()),
            quotite_contrat: termes.quotite_contrat,
            quotite_reference_saisie: termes.quotite_reference,
            modalite_temps_travail_saisie: termes.modalite_temps_travail,
            motif_recours: termes.motif_recours,
            alternance: alternance_de(&valide, &qui)?,
            etablissement: carte.etablissement.clone(),
            motif_rupture: carte.motif_rupture,
            // La fin du contrat telle que la saisie la dit : la mensuelle et le FCTU en tirent le meme S21.G00.62.006
            // (`fctu::dernier_jour_paye`).
            preavis: carte.preavis.clone(),
            dernier_jour_paye: carte.dernier_jour_paye,
            date_modification: carte.date_modification,
            avant: carte.avant.clone(),
            periode_essai_jours: carte.periode_essai_jours,
            personne_remplacee: termes.personne_remplacee,
            repartition_horaire: termes.repartition_horaire,
            clauses_particulieres: carte.clauses_particulieres.clone(),
            modele_contrat: carte.modele_contrat.clone(),
            notification_rupture: None,
            transaction: None,
        };
        // Le jour que la carte dit ; sinon celui que la compagnie a choisi, pour ce qu'elle va verser. Une paie importee
        // n'a que celui de ses pieces : sans lui, elle n'en a pas (`Engagement::versement_dit`).
        let versement = match (carte.date_paiement, carte.importe) {
            (Some(_), _) | (None, Some(_)) => None,
            (None, None) => Some(droit::versement::Versement::de_la_fiche(&ctx.entreprise_au(&mois_dit.dernier_jour()), &nat)?),
        };
        let mut eng = Engagement::nouveau(ctx.lu.catalogues()?, &assemble, &qui, versement)?;
        eng.sans_remuneration = sans_remuneration;
        eng.lignes_des_periodes = lignes_des_periodes;
        eng.kilometres_a_dire = kilometres_a_dire;
        if carte.importe.is_none() && !matches!(lecture, LectureDesCartes::Relecture(_)) {
            eng.perdu_aux_conges = imprevus::salaire_perdu(ctx, compagnie, carte, mois_dit)?.aux_conges;
        }
        eng.sans_spectacle = match valide {
            carte::CarteLue::CdduSansSpectacle(preuve) => Some(preuve),
            carte::CarteLue::Valide(_) => None,
        };
        eng.metier = carte.metier_lu(&ctx.lu)?;
        eng.niveau = carte.niveau.clone();
        // Les lignes que la saisie ecrit disent leurs heures. Celles qu'un mois de permanent deduit, quand sa
        // saisie n'en ecrit pas (`conges::lignes_du_mois`), portent la quotite du contrat en heures : rien a controler.
        if !nat.mensuelle() || carte.lignes.is_some() {
            heures_dites(ctx, &eng, &qui)?;
        }
        out.push(eng);
    }
    Ok((out, dits))
}

/// CE QU'UN TEXTE DIT CONTRE CE QUE LA CARTE DECIDE : la paie `p` se calcule comme la carte `carte` le dit, et ses
/// avertissements disent chacun son texte ; la personne decide (`atelier/AGENTS.md`, « LE LOGICIEL NE CHOISIT JAMAIS »). Ce
/// que l'ancien logiciel a paye est un fait : seul ce que la compagnie va verser se juge.
fn a_verifier(ctx: &Contexte, carte: &saisie::Carte, p: &calcul::Paie) -> R<Vec<Avis>> {
    if carte.importe.is_some() {
        return Ok(Vec::new());
    }
    let eng = &p.engagement;
    let nat = eng.nat()?;
    let mut dits = Vec::new();
    dits.extend(code_insee_pas_lu(ctx, carte)?);
    dits.extend(versement_trop_tard(ctx, p)?);
    dits.extend(notifiee_hors_du_contrat(carte, eng)?);
    dits.extend(unites_d_un_autre_statut(ctx, p)?);
    dits.extend(forfaits_et_jours(ctx, p)?);
    dits.extend(forfait_mobilites_repris(ctx, p)?);
    dits.extend(calcul::essai_trop_long(ctx, eng, &nat, &p.salarie)?);
    dits.extend(calcul::mutuelle_d_un_mois_commence(ctx, p)?);
    dits.extend(droit::caisse_conges::emploi_permanent_en_usage(&nat, &p.salarie)?);
    dits.extend(calcul::pile_de_la_paie(ctx, p)?.sous_un_minimum.iter().cloned());
    Ok(dits)
}

/// LE CODE INSEE QUE LA COMPAGNIE DONNE PEUT-ETRE AU METIER DE LA CARTE NE SE LIT PAS (`LuDeLaCompagnie::code_insee`) : la paie
/// se fait avec celui du logiciel, et le dit.
fn code_insee_pas_lu(ctx: &Contexte, carte: &saisie::Carte) -> R<Option<Avis>> {
    if carte.metier.as_ref().is_none_or(|m| m.numero_cree().is_some()) || ctx.lu.metiers_crees.is_ok() {
        return Ok(None);
    }
    Ok(Some(Avis::avertir(dit!("Vos métiers ne se lisent pas : si vous avez changé le code Insee de celui-ci, la DSN déclare celui du logiciel."), &droit::avis::textes()?.code_insee_le_plus_proche)))
}

/// Ce que les textes disent du jour du versement de `p` (`droit::versement::trop_tard`) ; `None` : ils l'admettent.
fn versement_trop_tard(ctx: &Contexte, p: &calcul::Paie) -> R<Option<Avis>> {
    let eng = &p.engagement;
    let verse = eng.date_du_versement()?;
    // L'artiste de cirque en contrat a duree determinee de la 1285 dont le contrat finit dans ce mois : la 1285 releve son
    // metier dans la partie des artistes de cirque (X.3.5, `droit::minima::ARTISTES_DE_CIRQUE`).
    let fin_mois = eng.fin_mois();
    let fin_cirque = match eng.contrat().fin().filter(|f| *f <= fin_mois) {
        Some(f) if !eng.nat()?.duree_indeterminee && droit::versement::au_plus_tard_cirque_1285(&f)? < verse => artiste_de_cirque_1285(ctx, p, &fin_mois)?.then_some(f),
        _ => None,
    };
    droit::versement::trop_tard(&verse, eng.mois, fin_cirque.as_ref())
}

/// La paie `p` engage-t-elle, dans une compagnie de la 1285 au jour `fin_mois`, un metier que la 1285 releve dans la partie
/// des artistes de cirque ? Une 1285 absente de la table livree est une erreur de la donnee, qui remonte.
fn artiste_de_cirque_1285(ctx: &Contexte, p: &calcul::Paie, fin_mois: &Jour) -> R<bool> {
    if ctx.entreprise_au(fin_mois).idcc.dite() != Some(&droit::clauses::IDCC_CCNEAC) {
        return Ok(false);
    }
    let Some(m) = p.salarie.metier_de_la_paie()? else { return Ok(false) };
    let t = droit::minima::table()?;
    let ccneac = t.convention(&droit::clauses::IDCC_CCNEAC).ok_or_else(|| socle::echec::livree(&droit::minima::BASE, "1285"))?;
    Ok(ccneac.nomme_dans(&m.code, &droit::minima::ARTISTES_DE_CIRQUE))
}

/// La rupture se notifie pendant le contrat : « La date de notification de la rupture de contrat doit être supérieure
/// ou égale à la date de début de contrat de travail et inférieure ou égale à la date de fin de contrat de travail »
/// (CCH-11 de S21.G00.62.003, `atelier/reference/norme-dsn/texte/bloc-S21.G00.62.txt`). La saisie `e` qui la dit
/// (`notification_rupture`) hors de lui le dit, avec les bornes du contrat `eng` ; un contrat sans fin ne borne que le debut.
fn notifiee_hors_du_contrat(e: &saisie::Carte, eng: &Engagement) -> R<Option<Avis>> {
    let Some(n) = e.notification_rupture else { return Ok(None) };
    // Une case que le motif n'appelle pas (`droit::permanents::faits_de_rupture`, au motif de la carte ou, sans lui, au
    // defaut de la nature) ne se juge pas.
    if !droit::permanents::faits_de_rupture(&*eng.nat()?, e.motif_rupture)?.contains(&droit::permanents::FaitDeRupture::NotificationRupture) || eng.contrat().contient(&n) {
        return Ok(None);
    }
    let debut = eng.contrat().debut().jj_mm_aaaa();
    let bornes = match eng.contrat().fin() {
        Some(f) => format!("entre le {} et le {}", debut, f.jj_mm_aaaa()),
        None => format!("à partir du {}", debut),
    };
    Ok(Some(Avis::avertir(
        dit!("La rupture est notifiée le {}, hors du contrat : corrigez la date, {}.", n.jj_mm_aaaa(), bornes),
        &droit::avis::textes()?.rupture_notifiee_pendant_le_contrat,
    )))
}

/// Ce que disent les refus d'une saisie pas encore finie, et non un defaut du logiciel : un spectacle pas encore
/// choisi, des jours pas encore coches, une ligne sans quantite, sans montant ou sans heures, une quantite qui ne compte
/// rien. L'ecran enregistre a chaque frappe, et ces refus montent sous `SaisieIncomplete`
/// (`routes::etapes::classer_saisie`, `routes::mois::refus_du_calcul`) ; leur message s'ouvre sur le
/// salarie, puis dit quoi faire.
pub(crate) const PAS_DE_NATURE: &str = " : choisissez la nature du contrat, sur sa carte.";

const PAS_DE_JOUR: &str = " : cochez les jours joués sur sa ligne de paie.";
const LIGNE_A_DIRE: &str = " : saisissez ";
const QUANTITE_SANS_COMPTE: &str = " : saisissez un nombre plus grand que zéro";
/// Une journee de plus de 24 heures (`duree::plus_d_une_journee`) : une faute de frappe, a corriger comme une saisie pas finie.
pub(crate) const JOURNEE_DE_PLUS_DE_24: &str = ", et une journée n'a que 24 heures";

/// LE REFUS D'UNE SAISIE PAS ENCORE FINIE : sa classe le dit (`Classe::SaisieIncomplete`), que `saisie_incomplete` lit.
pub(crate) fn a_finir(phrase: impl Into<String>) -> Echec {
    refus(phrase).reclasser(socle::echec::Classe::SaisieIncomplete)
}

/// LE TARIF DE LA CONVENTION d'une rubrique a ce jour (`tarifs_conventionnels.<code>` de la couche de la convention du
/// bareme, liste datee : l'avenant qui le fixe et sa date d'effet y sont cites), lu sans composer le bareme
/// (`Contexte::tarifs_conventionnels`). `None` : la convention n'en fixe pas, ou pas encore a ce jour, ou le logiciel n'a
/// pas le bareme de l'annee ; le taux se saisit.
/// Ce que la compagnie a pose et qui empeche de les lire (`Contexte::tarifs_conventionnels`) se refuse.
pub fn tarif_conventionnel(ctx: &Contexte, code: &RegleDeRubrique, jour: &Jour) -> R<Option<MontantUnitaire>> {
    tarif_lu(ctx, code, jour)?
}

use droit::forme_bareme::TarifDeLaConvention;

/// LES RUBRIQUES DONT UNE CONVENTION PEUT FIXER LE TARIF, chacune avec son tarif du bareme
/// (`droit::forme_bareme::TarifDeLaConvention`) : le repas, la nuitee, le petit dejeuner seul, le panier, l'equipement,
/// le feu habille, la participation au jeu. La seule liste. La prime de feux n'y est pas : le texte la fixe « sur la base
/// d'un minimum » (CCNEAC, XVI.5, KALIARTI000026922455), que le releve du choeur reprend du bareme
/// (`droit::minima::TarifRepris`).
static AU_TARIF: [(RegleDeRubrique, TarifDeLaConvention); 7] = [
    (REPAS, TarifDeLaConvention::Repas),
    (NUITEE, TarifDeLaConvention::Nuitee),
    (RegleDeRubrique::du_moteur("petit_dejeuner"), TarifDeLaConvention::PetitDejeuner),
    (RESTAURATION, TarifDeLaConvention::Restauration),
    (RegleDeRubrique::du_moteur("indemnite_equipement"), TarifDeLaConvention::IndemniteEquipement),
    (RegleDeRubrique::du_moteur("feu_habille"), TarifDeLaConvention::FeuHabille),
    (RegleDeRubrique::du_moteur("feu_participation_jeu"), TarifDeLaConvention::FeuParticipationJeu),
];

/// LA RUBRIQUE `code` A-T-ELLE UN TARIF QU'UNE CONVENTION PEUT FIXER (`AU_TARIF`, `tarifs_conventionnels` du bareme) ?
/// Une autre rubrique qu'une convention prevoit sans minimum n'a pas de minimum de la convention (l'aide d'une ligne le
/// dit) ; sous un plancher, son travail s'avertit : des heures sous le SMIC, un cachet sous le plancher des cachets de
/// la convention (`droit::catalogue::Rubrique::declaree_en`, `minima::plancher_des_cachets`).
pub fn a_un_tarif_conventionnel(code: &RegleDeRubrique) -> bool {
    AU_TARIF.iter().any(|(c, _)| c == code)
}

/// Le meme tarif, la seule lecture des tarifs d'une rubrique ; `Ok(Err)` : ce que la compagnie a pose empeche de les
/// lire. Le calcul le refuse (`tarif_conventionnel`) ; une lecture qui peut s'en passer le dit et continue (l'aide d'une
/// ligne, `engagement::minima::minimum_de_la_rubrique`).
pub fn tarif_lu(ctx: &Contexte, code: &RegleDeRubrique, jour: &Jour) -> R<Result<Option<MontantUnitaire>, Echec>> {
    Ok(tarif_et_passages(&minima::LuPour::Compagnie(ctx), code, jour)?.map(|t| t.map(|(montant, _)| montant)))
}

/// LE TARIF DE LA CONVENTION d'une rubrique a ce jour (`tarif_lu`), et les passages de la source des tarifs qui
/// portent ce montant (`droit::forme_bareme::Tarifs::source`, `droit::source::Fondement::passages_du_montant`, la
/// lecture que le test des sources verifie), ceux que l'aide d'une ligne cite pour lui. Les tarifs se lisent tels que
/// le bareme les date (`Contexte::tarifs_conventionnels`, lu aussi par `minima::tarifs_repris`), chacun par son nom
/// (`droit::forme_bareme::Tarifs::du`). `None` : la convention ne le fixe pas, ou pas encore a ce jour, ou le logiciel
/// n'a pas le bareme de l'annee. Sans compagnie (un contrat depose), les tarifs livres de sa convention
/// (`minima::LuPour::tarifs_conventionnels`).
pub fn tarif_et_passages(lu: &minima::LuPour, code: &RegleDeRubrique, jour: &Jour) -> R<Result<Option<(MontantUnitaire, Vec<droit::source::Source>)>, Echec>> {
    let Some((_, tarif)) = AU_TARIF.iter().find(|(c, _)| c == code) else { return Ok(Ok(None)) };
    let tarif = *tarif;
    let tarifs = match lu.tarifs_conventionnels(jour)? {
        Ok(Some(t)) => t,
        Ok(None) => return Ok(Ok(None)),
        Err(e) => return Ok(Err(e)),
    };
    let Some(dit) = tarifs.du(tarif) else { return Ok(Ok(None)) };
    let montant = dit.montant.montant();
    let passages = dit.source.passages_du_montant(montant).into_iter().cloned().collect();
    Ok(Ok(Some((montant, passages))))
}

/// LE JOUR OU SE LIT LE TARIF D'UNE LIGNE DU MOIS `mois` (`tarif_conventionnel`) : le premier de ses jours `dates`, a
/// defaut le premier jour du mois. Le calcul le pose ce jour-la (`lignes_au_tarif`) ; l'avertissement d'une ligne et
/// l'aide d'une rubrique, qui n'a pas de jours, le lisent de meme (`minima`, route `convention-du-metier`).
pub fn jour_du_tarif(dates: &[DateDeLigne], mois: Mois) -> Jour {
    match dates.first() {
        Some(j) => j.jour(),
        None => mois.premier_jour(),
    }
}

/// Les lignes d'un engagement dont la rubrique a un tarif de la convention (`tarif_conventionnel`) et qui ne
/// disent pas leur taux le prennent, au jour de son tarif (`jour_du_tarif`). Le bareme ne se lit que pour une telle
/// ligne.
pub(crate) fn lignes_au_tarif(ctx: &Contexte, lignes: &[LignePaie], mois: Mois) -> R<Option<Vec<LignePaie>>> {
    let mut neuves = lignes.to_vec();
    let mut change = false;
    let regles = ctx.lu.regles()?;
    for l in neuves.iter_mut() {
        let jour = jour_du_tarif(l.dates(), mois);
        let rubrique = regles.de(l.rubrique());
        // Une ligne dont le taux est une case (`LignePaie::taux_saisi_mut`), et vide.
        let Some(case @ None) = l.taux_saisi_mut() else { continue };
        if let Some(t) = tarif_conventionnel(ctx, &rubrique, &jour)? {
            *case = Some(t);
            change = true;
        }
    }
    Ok(change.then_some(neuves))
}

/// UNE PAIE VALIDEE QU'ON OUVRE, AVEC CE QUE SES LIGNES DE FRAIS DISENT A L'ECRAN (`ligne::Marques` : ses cases, sa facture,
/// ses aides), qui ne s'ecrit pas avec elle : elles se refont des lignes de sa carte (`frais_au_dela`), comme le calcul
/// les pose, et se posent sur les lignes ecrites de memes rubrique, quantite et jours. Aucun montant ne change. Une ligne
/// que la fiche d'aujourd'hui couperait a un autre taux ne garde que son rang et son taux saisi : ses aides diraient une
/// autre paie que celle qui est ecrite.
#[cfg(feature = "saisie")]
pub fn avec_ses_marques(ctx: &Contexte, p: &calcul::Paie, carte: &saisie::Carte, mois: Mois) -> R<calcul::Paie> {
    let mut p = p.clone();
    let lignes = match carte_au_tarif(ctx, carte, mois)? {
        Some(l) => l,
        None => carte.lignes().to_vec(),
    };
    let regles = ctx.lu.regles()?;
    let mut refaites = frais_au_dela(entrees_des_frais(ctx, carte, lignes, mois, &conges::qui(ctx, carte))?)?;
    for (rang, l) in ligne::RangDeLigne::de_chacun(carte.lignes()) {
        let Some(f) = l.frais().filter(|f| regles.de(&f.rubrique) == INDEMNITE_KILOMETRIQUE) else { continue };
        if let Some(x) = refaites.iter_mut().filter_map(LignePaie::frais_mut).find(|x| x.marques.rang.is_none() && x.rubrique == f.rubrique && x.dates == f.dates && x.quantite == f.quantite) {
            x.marques.rang = Some(rang);
            x.marques.aide = Some(aide_kilometrique()?);
        }
    }
    for x in refaites.iter().filter_map(LignePaie::frais).filter(|x| x.marques.rang.is_some()) {
        let mut ecrites = p.ecrire().engagement.lignes.iter_mut().filter_map(LignePaie::frais_mut);
        if let Some(l) = ecrites.find(|l| l.marques.rang.is_none() && l.rubrique == x.rubrique && l.dates == x.dates && l.quantite == x.quantite) {
            // La ligne refaite d'une indemnite kilometrique n'a pas de taux : le bareme de l'annee le donne ensuite.
            l.marques = if l.taux == x.taux || regles.de(&x.rubrique) == INDEMNITE_KILOMETRIQUE {
                x.marques.clone()
            } else {
                let saisi = x.marques.rang.and_then(|r| r.dans(carte.lignes())).and_then(LignePaie::frais).and_then(|f| f.taux);
                ligne::Marques { rang: x.marques.rang, taux_saisi: saisi, ..Default::default() }
            };
        }
    }
    Ok(p)
}

/// Les engagements d'une saisie de mois, leurs lignes au tarif de la convention (`lignes_au_tarif`).
#[cfg(feature = "saisie")]
pub(crate) fn saisie_au_tarif(ctx: &Contexte, data: &mut saisie::VueDuMois) -> R<()> {
    for e in data.engagements.iter_mut() {
        if let Some(neuves) = carte_au_tarif(ctx, e, data.mois)? {
            e.lignes = Some(neuves);
        }
    }
    Ok(())
}

/// Les lignes de la carte `e` du mois `mois` au tarif de la convention (`lignes_au_tarif`) ;
/// `None` : rien n'y change.
#[cfg(feature = "saisie")]
pub(crate) fn carte_au_tarif(ctx: &Contexte, e: &saisie::Carte, mois: Mois) -> R<Option<Vec<LignePaie>>> {
    lignes_au_tarif(ctx, e.lignes(), mois)
}


/// Les rubriques des frais de deplacement rembourses au forfait, et celles de leur part au-dela de la limite.
/// (Les rubriques que le calcul reconnait sont des regles, `RegleDeRubrique` : une copie de la compagnie suit la sienne ;
/// leur part au-dela, que le calcul seul compose, garde son code.)
pub const NUITEE: RegleDeRubrique = RegleDeRubrique::du_moteur("nuitee");
pub const NUITEE_AU_DELA: CodeDeRubrique = CodeDeRubrique::du_moteur("nuitee_au_dela");
pub const REPAS: RegleDeRubrique = RegleDeRubrique::du_moteur("repas");
pub const REPAS_AU_DELA: CodeDeRubrique = CodeDeRubrique::du_moteur("repas_au_dela");
/// La journee a l'etranger (le logement et les repas d'un jour, `journees_a_l_etranger`), et sa part au-dela de la limite.
pub const JOURNEE_A_L_ETRANGER: RegleDeRubrique = RegleDeRubrique::du_moteur("journee_a_l_etranger");
const JOURNEE_A_L_ETRANGER_AU_DELA: CodeDeRubrique = CodeDeRubrique::du_moteur("journee_a_l_etranger_au_dela");
/// La restauration sur le lieu de travail ; sa part au-dela de la limite est celle d'un repas (`REPAS_AU_DELA`).
pub const RESTAURATION: RegleDeRubrique = RegleDeRubrique::du_moteur("restauration");
/// L'indemnite de double residence et l'indemnite d'installation, des parts d'une indemnite de deplacement
/// (`rubriques-base.json`), et leur part au-dela de la limite.
const DOUBLE_RESIDENCE: RegleDeRubrique = RegleDeRubrique::du_moteur("indemnite_double_residence");
const DOUBLE_RESIDENCE_AU_DELA: CodeDeRubrique = CodeDeRubrique::du_moteur("indemnite_double_residence_au_dela");
const INSTALLATION: RegleDeRubrique = RegleDeRubrique::du_moteur("indemnite_installation");
const INSTALLATION_AU_DELA: CodeDeRubrique = CodeDeRubrique::du_moteur("indemnite_installation_au_dela");
use ligne::CaseCochee::{Loge as LOGE, MidiOffert as MIDI_OFFERT, Paris as PARIS, Restaurant as RESTAURANT, SoirOffert as SOIR_OFFERT};
pub use ligne::CaseCochee;

pub use ligne::{PalierDAffectation, TerritoireHorsMetropole};

/// La limite d'exoneration d'une rubrique de frais au barème, et la rubrique de sa part au-dela.
struct Limites {
    rubrique: RegleDeRubrique,
    au_dela: CodeDeRubrique,
    /// Ce que la ligne paie, tel que l'aide d'une ligne coupee le dit.
    quoi: &'static str,
    /// Le texte de la limite en metropole, celui que le bareme porte avec elle.
    source: fn(&LimitesDuBareme) -> &droit::source::Fondement,
    sorte: SorteDeLimite,
    /// Ce que la ligne paie est le logement du jour (la nuitee, la double residence) : un repas du jour ou du lendemain
    /// est en grand deplacement (`frais_au_dela`).
    logement: bool,
    /// Une regle de son texte qui depend d'un fait que la ligne ne dit pas : le calcul ne la tranche pas a la place de
    /// la compagnie, l'aide de la ligne l'explique (`frais_au_dela`).
    regle_a_dire: Option<fn(&TextesDesAvis) -> RegleADire>,
}

/// LE NON-CUMUL DES INDEMNITES DE NOURRITURE (arrete du 4 septembre 2025, art. 3, dernier alinea,
/// `atelier/reference/sources/dfs/arrete-2025-frais-professionnels/articles-20261103.md` l. 146 ; BOSS, Frais
/// professionnels, § 170, `atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt` l. 250-252) : le texte
/// dit « une même période de travail », et le logiciel ne sait pas si deux indemnites d'un meme jour en sont une.
fn non_cumul_de_la_nourriture(textes: &TextesDesAvis) -> RegleADire {
    (detail!("Une seule indemnité de repas ou de restauration s'exonère pour une même période de travail. S'il y en a deux, à la compagnie de payer la moins élevée en salaire."), (&textes.un_seul_repas_exonere).into())
}

/// LA LIMITE D'UNE INDEMNITE DE DOUBLE RESIDENCE (CCNEAC, VII.5 : le salarie a l'essai qui justifie « la nécessité
/// d'une double résidence ») : un grand deplacement, dont l'employeur justifie que le salarie « engage des frais de double
/// résidence » (BOSS, Frais professionnels, § 1270, `atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt`
/// l. 1515-1516) ; l'arrete fixe sa limite a chaque objet, et la double residence est un logement : celle du logement et
/// du petit dejeuner (arrete du 4 septembre 2025, art. 5, I, 1°,
/// `atelier/reference/sources/dfs/arrete-2025-frais-professionnels/articles-20261103.md`), au jour, comme la nuitee.
fn double_residence_au_logement(textes: &TextesDesAvis) -> RegleADire {
    (detail!("La double résidence est un grand déplacement : son indemnité s'exonère dans la limite par jour du logement et du petit déjeuner ; les repas ont la leur."), (&textes.double_residence_au_logement).into())
}

/// LA LIMITE D'UNE INDEMNITE D'INSTALLATION (CCNEAC, XIII.2.8, XIV.3.3 : le salarie qui ne justifie pas d'une double
/// residence, ou qui « élisant domicile » au lieu de son activite pour un contrat de plus de 9 mois, la recoit les 30
/// premiers jours) : sans double residence, ce n'est pas un grand deplacement (BOSS § 1270), mais une mobilite
/// professionnelle, le changement de residence qu'une embauche en CDD entraine (§ 1550) ; l'indemnite paie l'hebergement
/// et la nourriture des premiers jours, a la place de l'indemnite de deplacement : la limite par jour de l'hebergement
/// provisoire (arrete du 4 septembre 2025, art. 8 ; BOSS § 1580, l. 1843-1845 ; bareme `hebergement_provisoire`), non
/// celle de l'installation dans le nouveau logement (§ 1610 : les frais de sa remise en service et en etat).
fn installation_en_mobilite(textes: &TextesDesAvis) -> RegleADire {
    (
        detail!("Sans double résidence, c'est une mobilité professionnelle : l'indemnité s'exonère dans la limite par jour de l'hébergement provisoire, pour le temps et la distance que le texte fixe."),
        Selon::from(&textes.installation_en_mobilite),
    )
}

/// Ce que dit une regle que le calcul ne tranche pas, et les textes qui la fondent.
type RegleADire = (droit::avis::Detail, Selon);

/// CE QUE COMPTE UNE UNITE D'UN FRAIS A LIMITE, celle que sa limite compte : une nuit (la nuitee, arrete du 4 septembre
/// 2025, art. 5, I, 1° : le logement « par jour »), un jour (la double residence, au logement comme la nuitee ;
/// l'installation, l'hebergement provisoire « par jour », art. 8 ; la journee a l'etranger, « l'indemnité journalière »,
/// BOSS, frais professionnels, § 1380), un repas (le repas et la restauration, « par repas », art. 3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum UniteDUnFrais {
    Nuit,
    Jour,
    Repas,
}

impl UniteDUnFrais {
    /// Son nom, tel que l'aide d'une ligne coupee le dit (« 12 € par nuit »).
    fn nom(self) -> &'static str {
        match self {
            UniteDUnFrais::Nuit => "nuit",
            UniteDUnFrais::Jour => "jour",
            UniteDUnFrais::Repas => "repas",
        }
    }

    /// UNE PAR JOUR COCHE : un salarie n'a qu'une nuit, qu'un jour par jour ; un jour peut
    /// compter un ou deux repas, qui se tapent. Lu par `ligne::QuantiteDeLigne::compte_ses_jours`.
    pub(crate) fn une_par_jour(self) -> bool {
        matches!(self, UniteDUnFrais::Nuit | UniteDUnFrais::Jour)
    }
}

/// CE QUE COMPTE UNE UNITE D'UNE LIGNE DE LA RUBRIQUE `code` (`UniteDUnFrais`) : celle de sa limite (`FRAIS_LIMITES`),
/// le jour d'une journee a l'etranger ; `None` : une rubrique qui n'est pas un frais a limite.
pub(crate) fn unite_d_un_frais(code: &RegleDeRubrique) -> Option<UniteDUnFrais> {
    match FRAIS_LIMITES.iter().find(|x| x.rubrique == *code) {
        Some(x) => Some(x.unite()),
        None => (*code == JOURNEE_A_L_ETRANGER).then_some(UniteDUnFrais::Jour),
    }
}

/// Les limites d'un frais de deplacement, qui dependent du lieu et d'une case de la ligne ; ou une limite seule.
enum SorteDeLimite {
    Deplacement {
        /// La case de la ligne (d'un jour, pour un repas) qui choisit la plus haute des limites de la metropole.
        case: CaseCochee,
        limites: ParSonUnite<LimitesDUnDeplacement<Jours>, LimitesDUnDeplacement<Repas>>,
    },
    /// Une seule limite au bareme, sans lieu ni case qui la choisisse : la restauration sur le lieu de travail (arrete
    /// du 4 septembre 2025, art. 3, 2° ; BOSS, Frais professionnels, § 180), l'hebergement provisoire d'une mobilite
    /// (art. 8 ; § 1580). Sa ligne n'a que la facture de chaque jour.
    Seule(ParSonUnite<fn(&LimitesDuBareme) -> Par<Montant, Jours>, fn(&LimitesDuBareme) -> Par<Montant, Repas>>),
}

/// CE QUE COMPTE UNE UNITE DE LA LIGNE, ET SA LIMITE, que son texte dit « par » la meme chose : un jour, un repas ; une nuit prend
/// celle d'un jour : « 75,60 euros par jour » de logement (arrete du 4 septembre 2025, art. 5, I, 1°).
enum ParSonUnite<J, R> {
    Nuit(J),
    Jour(J),
    Repas(R),
}

impl<J, R> ParSonUnite<J, R> {
    fn unite(&self) -> UniteDUnFrais {
        match self {
            ParSonUnite::Nuit(_) => UniteDUnFrais::Nuit,
            ParSonUnite::Jour(_) => UniteDUnFrais::Jour,
            ParSonUnite::Repas(_) => UniteDUnFrais::Repas,
        }
    }
}

/// Les limites d'un frais de deplacement, par B.
struct LimitesDUnDeplacement<B: socle::grandeurs::Grandeur> {
    /// Celles de la metropole au bareme (la haute, la basse).
    metropole: fn(&LimitesDuBareme) -> (Par<Montant, B>, Par<Montant, B>),
    /// Celle d'un territoire hors de la metropole.
    hors_metropole: fn(&droit::forme_bareme::FraisHorsMetropole, &droit::forme_bareme::LogementEtRepas) -> Par<Montant, B>,
}

/// Le logement d'un grand deplacement : sa nuit, ou son jour (la double residence).
const LOGEMENT: LimitesDUnDeplacement<Jours> = LimitesDUnDeplacement {
    metropole: |b| (b.logement_grand_deplacement.paris, b.logement_grand_deplacement.autres),
    hors_metropole: |zones, z| z.logement.du_tableau(zones.limite_du_logement.prix_de),
};

impl Limites {
    /// Ce que compte une unite de sa ligne.
    fn unite(&self) -> UniteDUnFrais {
        match &self.sorte {
            SorteDeLimite::Deplacement { limites, .. } => limites.unite(),
            SorteDeLimite::Seule(l) => l.unite(),
        }
    }

    /// Ses deux limites de la metropole (la haute, la basse), telles que la case de sa ligne les ecrirait ; `None` : elle n'en a qu'une.
    fn metropole(&self, b: &LimitesDuBareme) -> Option<(MontantUnitaire, MontantUnitaire)> {
        fn dans_leur_case<B: socle::grandeurs::Grandeur>((haute, basse): (Par<Montant, B>, Par<Montant, B>)) -> (MontantUnitaire, MontantUnitaire) {
            (haute.dans_sa_case(), basse.dans_sa_case())
        }
        match &self.sorte {
            SorteDeLimite::Deplacement { limites: ParSonUnite::Nuit(l) | ParSonUnite::Jour(l), .. } => Some(dans_leur_case((l.metropole)(b))),
            SorteDeLimite::Deplacement { limites: ParSonUnite::Repas(l), .. } => Some(dans_leur_case((l.metropole)(b))),
            SorteDeLimite::Seule(_) => None,
        }
    }

    /// Sa limite dans le territoire `ou` ; `None` : la sienne n'en depend pas.
    fn hors_metropole(
        &self,
        zones: &droit::forme_bareme::FraisHorsMetropole,
        ou: TerritoireHorsMetropole,
    ) -> Option<MontantUnitaire> {
        let SorteDeLimite::Deplacement { limites, .. } = &self.sorte else { return None };
        let zone = match ou {
            TerritoireHorsMetropole::Taaf => return Some(MontantUnitaire::ZERO),
            TerritoireHorsMetropole::Dom => &zones.dom,
            TerritoireHorsMetropole::Pacifique => &zones.pacifique,
            TerritoireHorsMetropole::Monaco => &zones.monaco,
        };
        Some(match limites {
            ParSonUnite::Nuit(l) | ParSonUnite::Jour(l) => (l.hors_metropole)(zones, zone).dans_sa_case(),
            ParSonUnite::Repas(l) => (l.hors_metropole)(zones, zone).dans_sa_case(),
        })
    }

    /// Sa limite, quand elle est seule.
    fn seule(&self, b: &LimitesDuBareme) -> Option<MontantUnitaire> {
        match &self.sorte {
            SorteDeLimite::Deplacement { .. } => None,
            SorteDeLimite::Seule(ParSonUnite::Nuit(l) | ParSonUnite::Jour(l)) => Some(l(b).dans_sa_case()),
            SorteDeLimite::Seule(ParSonUnite::Repas(l)) => Some(l(b).dans_sa_case()),
        }
    }
}

static FRAIS_LIMITES: [Limites; 5] = [
    Limites {
        rubrique: NUITEE, au_dela: NUITEE_AU_DELA, quoi: "Nuitée",
        source: |b| &b.logement_grand_deplacement.source,
        sorte: SorteDeLimite::Deplacement { case: PARIS, limites: ParSonUnite::Nuit(LOGEMENT) },
        logement: true,
        regle_a_dire: None,
    },
    Limites {
        rubrique: REPAS, au_dela: REPAS_AU_DELA, quoi: "Repas",
        source: |b| &b.repas_deplacement.source,
        sorte: SorteDeLimite::Deplacement {
            case: RESTAURANT,
            limites: ParSonUnite::Repas(LimitesDUnDeplacement {
                metropole: |b| (b.repas_deplacement.restaurant, b.repas_deplacement.hors_restaurant),
                hors_metropole: |zones, z| z.repas.du_tableau(zones.limite_d_un_repas.prix_de),
            }),
        },
        logement: false,
        regle_a_dire: Some(non_cumul_de_la_nourriture),
    },
    Limites {
        rubrique: RESTAURATION, au_dela: REPAS_AU_DELA, quoi: "Restauration",
        source: |b| &b.restauration_sur_le_lieu_de_travail.source,
        sorte: SorteDeLimite::Seule(ParSonUnite::Repas(|b| b.restauration_sur_le_lieu_de_travail.par_repas)),
        logement: false,
        regle_a_dire: Some(non_cumul_de_la_nourriture),
    },
    Limites {
        rubrique: DOUBLE_RESIDENCE, au_dela: DOUBLE_RESIDENCE_AU_DELA, quoi: "Indemnité de double résidence",
        source: |b| &b.logement_grand_deplacement.source,
        sorte: SorteDeLimite::Deplacement {
            case: PARIS,
            limites: ParSonUnite::Jour(LOGEMENT),
        },
        logement: true,
        regle_a_dire: Some(double_residence_au_logement),
    },
    Limites {
        rubrique: INSTALLATION, au_dela: INSTALLATION_AU_DELA, quoi: "Indemnité d'installation",
        source: |b| &b.hebergement_provisoire.source,
        sorte: SorteDeLimite::Seule(ParSonUnite::Jour(|b| b.hebergement_provisoire.par_jour)),
        logement: false,
        regle_a_dire: Some(installation_en_mobilite),
    },
];

/// LA REMUNERATION DONT CETTE RUBRIQUE EST UNE PART : un frais que sa limite coupe en deux (un repas, sa part au-dela)
/// et sa part n'en font qu'une, nommee par la part ; tout le reste est la sienne. Baisser la limite ou changer de case ne
/// change que le partage, pas ce qui est paye (`convenu::remunerations_baissees`).
pub(crate) fn remuneration_ensemble(regle: &RegleDeRubrique) -> RegleDeRubrique {
    let regles = droit::catalogue::Regles::d_avant_les_copies();
    let part = match FRAIS_LIMITES.iter().find(|x| x.rubrique == *regle) {
        Some(x) => x.au_dela.clone(),
        None if *regle == JOURNEE_A_L_ETRANGER => JOURNEE_A_L_ETRANGER_AU_DELA,
        None if *regle == FORFAIT_MOBILITES => FORFAIT_MOBILITES_AU_DELA,
        None if *regle == ABONNEMENT_TRANSPORT || *regle == regles.de(&ABONNEMENT_TRANSPORT_EXONERE) => ABONNEMENT_TRANSPORT_AU_DELA,
        None => return regle.clone(),
    };
    regles.de(&part)
}

/// Une limite d'exoneration (`FRAIS_LIMITES`, la journee a l'etranger) est-elle attachee a cette rubrique ? Ses lignes se
/// saisissent sur la carte d'un contrat paye au mois, aux memes limites que celles de tout salarie (le reste de sa paie
/// se compose de ses faits).
pub fn a_une_limite(code: &RegleDeRubrique) -> bool {
    FRAIS_LIMITES.iter().any(|x| x.rubrique == *code) || *code == JOURNEE_A_L_ETRANGER
}

/// Cette rubrique est-elle un frais de deplacement, dont les jours font l'affectation sur un meme lieu
/// (`affectation`) : un repas, une nuitee, une double residence (`a_un_lieu`), une journee a l'etranger ?
pub(crate) fn est_un_deplacement(code: &RegleDeRubrique) -> bool {
    a_un_lieu(code) || *code == JOURNEE_A_L_ETRANGER
}

/// UNE LIGNE DE CETTE RUBRIQUE SE SAISIT-ELLE SUR LA CARTE D'UN CONTRAT PAYE AU MOIS ? Ses frais a limite (`a_une_limite`),
/// la prise en charge de son abonnement de transport (C. trav. L. 3261-2 : « ses salariés ») et son forfait mobilites
/// durables (R. 3261-13-2 : « l'ensemble des salariés de l'entreprise ») ; le reste de sa paie se compose de ses faits
/// (`conges::lignes_du_mois`). Le rappel de salaire (`ligne::RappelDeSalaire`) n'en est pas : aucun texte ne le cite pour
/// une carte au mois, il reste sous la barre de sa liste (`proposees`), et le refus d'une autre ligne l'admet par sa
/// forme (`frais_d_un_mois_paye`). Lu par ce refus, la comparaison d'une paie importee (`ecarts`) et la liste des
/// rubriques de sa carte (`proposees`).
pub fn se_saisit_au_mois(code: &RegleDeRubrique) -> bool {
    a_une_limite(code) || *code == ABONNEMENT_TRANSPORT || *code == FORFAIT_MOBILITES
}

/// UNE LIGNE DE CETTE RUBRIQUE SE PORTE-T-ELLE SUR LA CARTE D'UN CONTRAT PAYE AU MOIS ? Celles qui s'y saisissent
/// (`se_saisit_au_mois`), et un avantage en nature (la nature `avantage_nature` de sa rubrique) : un logement, un vehicule
/// que la compagnie fournit a un permanent ne se dit dans aucune case de sa carte, et le BOSS en tient le maintien pendant
/// une absence pour une absence remuneree (assiette generale, § 830 : `conges::plafond_du_mois`). Il reste sous la barre
/// de sa liste (`proposees`) : aucun texte ne le cite pour tout salarie. Et une prime (la nature `prime` de sa rubrique),
/// que la carte porte en ligne, sauf la prime d'anciennete, que son calcul compose
/// (`conges::lignes_du_mois`). Lu par le refus d'une autre ligne
/// (`frais_d_un_mois_paye`) et ce qu'une carte au mois emploie (`proposees`).
pub fn se_porte_au_mois(r: &droit::catalogue::Rubrique) -> bool {
    se_saisit_au_mois(&r.regle())
        || r.nature == droit::catalogue::NatureDeRubrique::AvantageNature
        || (r.nature == droit::catalogue::NatureDeRubrique::Prime && r.regle() != droit::clauses::RUBRIQUE_PRIME_ANCIENNETE)
}

/// LA LIGNE `l`, DE RUBRIQUE `r`, EST-ELLE UN AVANTAGE EN NATURE QUI VAUT POUR LE MOIS ? Un avantage en nature (la nature
/// `avantage_nature` de sa rubrique, comme `se_porte_au_mois`), d'un autre genre que le repas (S21.G00.54.001, 02) : un
/// logement, un vehicule, des outils NTIC, un autre avantage se fournissent au mois ; un repas fourni est un fait du
/// jour, comme un repas de frais. Sur la carte d'un contrat paye au mois, il revient chaque mois
/// (`stock::Objet::lignes_qui_reviennent`), et son montant du mois dit que la compagnie le maintient
/// (`conges::plafond_du_mois`).
pub(crate) fn avantage_du_mois(r: &droit::catalogue::Rubrique, l: &LignePaie) -> bool {
    r.nature == droit::catalogue::NatureDeRubrique::AvantageNature && l.genre() != Some(droit::autre_revenu_brut::AutreElementDeRevenuBrut::AvantageRepas)
}

/// Les limites de cette rubrique dependent-elles du lieu et d'une case de la ligne (un repas ou une nuitee en
/// deplacement) ? Sa ligne les dit alors (`ligne::FormeSaisie::Frais`) ; une limite seule n'a que la facture de
/// chaque jour (`ligne::FormeSaisie::FraisALimiteSeule`).
pub fn a_un_lieu(code: &RegleDeRubrique) -> bool {
    FRAIS_LIMITES.iter().any(|x| x.rubrique == *code && matches!(x.sorte, SorteDeLimite::Deplacement { .. }))
}

/// Le forfait mobilites durables (`rubriques-base.json`), et sa part au-dela de la limite de l'annee
/// (`forfait_mobilites_au_dela`).
pub const FORFAIT_MOBILITES: RegleDeRubrique = RegleDeRubrique::du_moteur("forfait_mobilites_durables");
const FORFAIT_MOBILITES_AU_DELA: CodeDeRubrique = CodeDeRubrique::du_moteur("forfait_mobilites_durables_au_dela");
/// La prise en charge obligatoire de l'abonnement de transport public (C. trav. L. 3261-2), que la limite du forfait
/// mobilites durables compte avec lui (CGI art. 81, 19° ter, b).
pub const ABONNEMENT_TRANSPORT: RegleDeRubrique = RegleDeRubrique::du_moteur("abonnement_transport");
/// Ce que la compagnie prend en charge de l'abonnement au-dela de la prise en charge obligatoire (`abonnement_au_dela`) :
/// la part que l'impot laisse (`droit::regles::AbonnementExonere`), puis la part imposable. La deduction forfaitaire
/// specifique reintegre les deux (`calcul::dfs_applicable`).
const ABONNEMENT_TRANSPORT_EXONERE: CodeDeRubrique = CodeDeRubrique::du_moteur("abonnement_transport_exonere");
pub(crate) const ABONNEMENT_TRANSPORT_AU_DELA: CodeDeRubrique = CodeDeRubrique::du_moteur("abonnement_transport_au_dela");

/// LA PRISE EN CHARGE OBLIGATOIRE DE L'ABONNEMENT (`droit::regles::AbonnementDeTransport`). Ce que la ligne d'abonnement
/// prend en charge jusqu'a elle est la prise en charge obligatoire, au-dela la facultative (`abonnement_au_dela`) ; une
/// ligne neuve la propose (`routes::mois::lignes_preremplies`), et une part plus basse se dit sous la ligne
/// (`avis_de_l_abonnement`).
pub fn part_obligatoire_de_l_abonnement() -> R<socle::grandeurs::Taux> {
    Ok(droit::regles::regles()?.abonnement_de_transport.part)
}

/// CE QUE LA LIGNE D'ABONNEMENT `l` PREND EN CHARGE OBLIGATOIREMENT : son prix a sa part, jusqu'a la part obligatoire
/// `obligatoire` (`part_obligatoire_de_l_abonnement`), au centime comme la ligne le paie. `Ok(None)` : ce n'est pas une ligne
/// d'abonnement. `Err` : ce qu'elle ne dit pas encore (le prix, la part remboursee), que la limite du forfait mobilites
/// durables ne peut pas compter.
fn abonnement_obligatoire(l: &LignePaie, regles: &Regles, obligatoire: socle::grandeurs::Taux) -> Result<Option<Montant>, &'static str> {
    let LignePaie::Pourcentage(x) = l else { return Ok(None) };
    if regles.de(&x.rubrique) != ABONNEMENT_TRANSPORT {
        return Ok(None);
    }
    let prix = x.base.ok_or("le prix")?;
    let part = x.taux_majoration.ok_or("la part remboursée")?;
    Ok(Some(prix.fois_taux(part.min(obligatoire)).au_centime()))
}

/// CE QUE DIT UNE LIGNE D'ABONNEMENT QUI PREND EN CHARGE MOINS QUE LA PART OBLIGATOIRE, sous elle (Leandre, 02/12/2026 :
/// un avis, pas un refus) : la loi demande la part obligatoire, sauf pour un salarie qui travaille moins d'un
/// mi-temps, a qui elle est due au prorata de ses heures sur la moitie de la duree a temps complet (R. 3261-9, que cite le
/// `fondement` d'`abonnement_transport`). Le moteur ne compte pas ce prorata : la compagnie le connait. `None` : une
/// autre ligne, ou une part dite qui n'est pas plus basse. `regle` : celle que suit la rubrique de `l`.
fn avis_de_l_abonnement(l: &LignePaie, regle: &RegleDeRubrique) -> R<Option<Avis>> {
    let LignePaie::Pourcentage(x) = l else { return Ok(None) };
    let obligatoire = part_obligatoire_de_l_abonnement()?;
    if *regle != ABONNEMENT_TRANSPORT || x.taux_majoration.is_none_or(|p| p >= obligatoire) {
        return Ok(None);
    }
    Ok(Some(Avis::info(dit!("La loi demande {} %, sauf pour un salarié qui travaille moins d'un mi-temps.", socle::texte::virgule(obligatoire)), &droit::regles::regles()?.abonnement_de_transport.source)))
}

/// CE QUI N'EST PAS DU TRAVAIL, dans les mots de la convention, dit sous une ligne d'heures quand elle l'en separe
/// (`droit::clauses::Convention::heures_d_attente`) : la personne tape ses heures de travail, le calcul les prend.
fn avis_de_l_attente(regle: &RegleDeRubrique, idcc: Option<&droit::fiche::Idcc>) -> R<Option<Avis>> {
    if *regle != droit::catalogue::HEURE {
        return Ok(None);
    }
    let attente = droit::clauses::releve(idcc)?.and_then(|c| c.heures_d_attente);
    Ok(attente.map(|a| Avis::info(dit!("Les heures de travail seulement : {}.", a.dit()), &a)))
}

/// CE QU'UNE LIGNE DE LA CARTE DIT SOUS ELLE, avec son texte : la part d'un abonnement, les heures d'attente. `regle` : celle
/// que suit la rubrique de `l` ; `idcc` : la convention de la compagnie.
pub fn avis_de_la_ligne(l: &LignePaie, regle: &RegleDeRubrique, idcc: Option<&droit::fiche::Idcc>) -> R<Option<Avis>> {
    Ok(match avis_de_l_abonnement(l, regle)? {
        Some(a) => Some(a),
        None => avis_de_l_attente(regle, idcc)?,
    })
}

/// LA PRISE EN CHARGE FACULTATIVE DE L'ABONNEMENT, a part. Ce que la ligne d'abonnement prend en charge au-dela de la part
/// obligatoire (`part_obligatoire_de_l_abonnement`) est une prise en charge facultative (BOSS, Frais professionnels, § 620,
/// `atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt` : « l’employeur peut prendre en charge une
/// fraction supérieure à 50 % du coût des titres d’abonnement voire la totalité (prise en charge facultative) »), qui n'a
/// pas le regime de l'obligatoire : l'impot n'en laisse qu'une part du prix, certaines annees
/// (`droit::regles::AbonnementExonere`), le reste est imposable ; et toute elle se reintegre sous deduction forfaitaire specifique (l'annexe 2, II, 1° de l'arrete du 4 septembre
/// 2025 ne laisse dehors que « La prise en charge obligatoire de 50 % ») : ses deux rubriques
/// (`rubriques-base.json`). La ligne d'abonnement garde la part obligatoire, et les lignes que le moteur pose portent le
/// reste, du meme prix, apres les lignes de la carte. Une part au-dela du prix entier
/// ne rembourse plus un abonnement (§ 620 : « dans la limite des frais réellement engagés ») : refus, en disant quoi faire.
pub(crate) fn abonnement_au_dela(lignes: Vec<LignePaie>, regles: &Regles, annee: socle::mois::Annee, qui: &str) -> R<Vec<LignePaie>> {
    let exoneree = droit::regles::regles()?.abonnement_exonere.de_l_annee(annee);
    let part_obligatoire = part_obligatoire_de_l_abonnement()?;
    let mut au_dela = Vec::new();
    let mut out = Vec::with_capacity(lignes.len());
    for l in lignes {
        let LignePaie::Pourcentage(mut x) = l else {
            out.push(l);
            continue;
        };
        if let (true, Some(prix), Some(part)) = (regles.de(&x.rubrique) == ABONNEMENT_TRANSPORT, x.base, x.taux_majoration) {
            if part > socle::grandeurs::Taux::CENT_POUR_CENT {
                return Err(socle::refus!(
                    "{} : l'abonnement de transport est pris en charge à {} % : au-delà du prix entier, ce n'est plus un remboursement. Ramenez-le au prix entier, et versez le reste en prime.",
                    qui,
                    socle::texte::virgule(part)
                ));
            }
            if part > part_obligatoire {
                // Chaque ligne se paie au centime : la part facultative est le total au centime moins la part obligatoire
                // au centime, et les deux ensemble ne depassent jamais le prix a sa part (86,01 € a 100 % : 43,01 + 43,00).
                let total = prix.fois_taux(part).au_centime();
                let obligatoire = prix.fois_taux(part_obligatoire).au_centime();
                x.taux_majoration = Some(part_obligatoire);
                let facultative = total - obligatoire;
                let sans_impot = match exoneree {
                    Some(t) => facultative.min(prix.fois_taux(t).au_centime()),
                    None => Montant::ZERO,
                };
                for (rubrique, montant) in [(ABONNEMENT_TRANSPORT_EXONERE, sans_impot), (ABONNEMENT_TRANSPORT_AU_DELA, facultative - sans_impot)] {
                    if !montant.est_nul() {
                        au_dela.push(LignePaie::composee(rubrique, ligne::PaiementDeLigne::une_fois(droit::catalogue::Unite::Pourcentage, montant)));
                    }
                }
            }
        }
        out.push(LignePaie::Pourcentage(x));
    }
    out.extend(au_dela);
    Ok(out)
}

/// CE QUE LA COMPAGNIE A PRIS EN CHARGE DES TRAJETS D'UN SALARIE ENTRE SA RESIDENCE ET SON TRAVAIL, pour la limite de
/// l'annee civile du forfait mobilites durables (`forfait_mobilites_au_dela`) : la part du forfait restee hors assiette
/// (`forfait`), et la prise en charge obligatoire de son abonnement (`abonnement`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TransportsDeLAnnee {
    pub(crate) forfait: Montant,
    pub(crate) abonnement: Montant,
}

impl TransportsDeLAnnee {
    pub(crate) const RIEN: TransportsDeLAnnee = TransportsDeLAnnee { forfait: Montant::ZERO, abonnement: Montant::ZERO };

    pub(crate) fn ajouter(&mut self, autre: TransportsDeLAnnee) {
        self.forfait += autre.forfait;
        self.abonnement += autre.abonnement;
    }
}

/// La prise en charge obligatoire des lignes d'abonnement de `lignes` (`abonnement_obligatoire`) : « l'avantage
/// mentionné au a » que compte la limite du forfait mobilites durables (CGI art. 81, 19° ter, b). Une ligne qui ne dit pas
/// encore son prix ou sa part se refuse en nommant ce qui manque (`qui` : le salarie), pour la carte qui compte cette
/// limite : celle qui la porte se refuse deja elle-meme (`lignes_dites`).
fn abonnement_obligatoire_des_lignes(lignes: &[LignePaie], regles: &Regles, qui: &str) -> R<Montant> {
    let obligatoire = part_obligatoire_de_l_abonnement()?;
    let mut total = Montant::ZERO;
    for l in lignes {
        match abonnement_obligatoire(l, regles, obligatoire) {
            Ok(Some(m)) => total += m,
            // Une ligne d'une autre rubrique.
            Ok(None) => {}
            Err(quoi) => {
                return Err(a_finir(format!(
                    "{}{}{} de son abonnement de transport : la limite du forfait mobilités durables le compte.",
                    qui, LIGNE_A_DIRE, quoi
                )))
            }
        }
    }
    Ok(total)
}

/// LE FORFAIT MOBILITES DURABLES AU-DELA DE LA LIMITE DE L'ANNEE. La prise en charge des frais de trajet de L. 3261-3-1
/// du code du travail est hors de l'assiette des cotisations (BOSS, Frais professionnels, § 1130,
/// `atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt`), de la CSG et de la CRDS (CSS L. 136-1-1,
/// III, 4°, e) et de l'impot (CGI art. 81, 19° ter, b ; `code-general-des-impots/articles-20261110.md`) « dans la limite globale de
/// 600 € par an », par salarie ; avec la prise en charge obligatoire de l'abonnement (`ABONNEMENT_TRANSPORT`), « l'avantage
/// résultant de ces deux prises en charge ne peut dépasser le montant maximal entre 900 € par an et le montant de
/// l'avantage mentionné au a » (§ 1140 : 900 − 465 = 435). Les limites sont au bareme de l'annee
/// (`forfait_mobilites_durables`). Ce qui reste de la limite pour ce salarie compte ce que la compagnie lui a deja pris en
/// charge dans l'annee civile : les mois d'avant (`conges::transports_des_mois_anterieurs`), puis les cartes valides
/// precedentes du meme mois (`du_mois`, dans l'ordre de la saisie, comme `calcul::dfs_deja_deduite`), puis l'abonnement
/// du mois. Chaque ligne du forfait garde hors assiette ce qui reste, dans l'ordre de la carte ; ce qui depasse est une
/// ligne soumise que le moteur pose (`FORFAIT_MOBILITES_AU_DELA`), apres les lignes saisies. Le forfait qu'une carte
/// valide garde hors assiette s'ajoute a `du_mois` ; celui d'une carte en saisie ne compte que pour elle. L'abonnement du
/// mois (`abonnement_du_mois`) est celui des cartes valides du mois de ce salarie et de cette carte, quel que soit leur
/// ordre : la limite commune ne depend pas de l'ordre de la saisie.
/// Un abonnement pris en charge plus tard dans l'annee fait baisser la limite (§ 1140 : « déduction faite de la prise en
/// charge par l'employeur de l'abonnement ») : ce que le forfait deja exonere depasse se reprend sur la carte qui le voit, une
/// ligne qui l'ote du forfait et une qui le soumet, sans rien changer a ce qui est verse.
/// Sous deduction forfaitaire specifique, la ligne hors assiette se reintegre dans l'assiette des cotisations avant
/// l'abattement (BOSS § 1170 ; `calcul::dfs_applicable`) : sa limite reste celle de la CSG et de l'impot.
pub(crate) fn forfait_mobilites_au_dela(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, carte: &saisie::Carte, mut lignes: Vec<LignePaie>, mois: Mois, du_mois: &mut BTreeMap<IdSalarie, TransportsDeLAnnee>,
    abonnement_du_mois: R<Montant>,
) -> R<Vec<LignePaie>> {
    let regles = ctx.lu.regles()?;
    let a_la = |r: &RegleDeRubrique| lignes.iter().any(|l| regles.de(l.rubrique()) == *r);
    let son_forfait = a_la(&FORFAIT_MOBILITES);
    if !son_forfait && !a_la(&ABONNEMENT_TRANSPORT) {
        return Ok(lignes);
    }
    let salarie = carte.salarie.as_ref().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))?;
    let mut ici = TransportsDeLAnnee::RIEN;
    let avant = conges::transports_des_mois_anterieurs(ctx, &variables::panier_de_l_annee(ctx, compagnie, salarie, mois), mois);
    // Un abonnement seul n'attend pas une paie d'avant qui ne se lit pas : rien ne se reprend tant qu'elle ne se lit pas.
    let mut avant = match son_forfait {
        true => avant?,
        false => match socle::echec::de_cote(avant)? {
            Some(a) => a,
            None => return Ok(lignes),
        },
    };
    if let Some(d) = du_mois.get(salarie) {
        avant.ajouter(*d);
    }
    // Un abonnement sans forfait dans l'annee n'a rien a reprendre.
    if !son_forfait && avant.forfait.est_nul() {
        return Ok(lignes);
    }
    let abonnement_du_mois = abonnement_du_mois?;
    let bar = ctx.bareme(&mois.premier_jour())?;
    let limites = &bar.forfait_mobilites_durables;
    let abonnement_de_l_annee = avant.abonnement + abonnement_du_mois;
    let seul = limites.par_an - avant.forfait;
    let avec_l_abonnement = limites.avec_l_abonnement.max(abonnement_de_l_annee) - abonnement_de_l_annee - avant.forfait;
    let mut reste = seul.min(avec_l_abonnement);
    let mut au_dela = Vec::new();
    let une_fois = |m| ligne::PaiementDeLigne::une_fois(droit::catalogue::Unite::Forfait, m);
    if reste < Montant::ZERO && !avant.forfait.est_nul() {
        au_dela.push(LignePaie::composee(FORFAIT_MOBILITES.code().clone(), une_fois(reste)));
        au_dela.push(LignePaie::composee(FORFAIT_MOBILITES_AU_DELA, une_fois(Montant::ZERO - reste)));
        ici.forfait += reste;
    }
    reste = reste.max(Montant::ZERO);
    for l in lignes.iter_mut() {
        let LignePaie::Montant(x) = l else { continue };
        if regles.de(&x.rubrique) != FORFAIT_MOBILITES {
            continue;
        }
        let m = x.montant.ok_or_else(|| socle::fichiers::absent("montant"))?;
        if m <= reste {
            reste = reste - m;
            ici.forfait += m;
            continue;
        }
        x.montant = Some(reste);
        ici.forfait += reste;
        au_dela.push(LignePaie::composee(FORFAIT_MOBILITES_AU_DELA, une_fois(m - reste)));
        reste = Montant::ZERO;
    }
    lignes.extend(au_dela);
    if carte.valide.is_some() {
        du_mois.entry(salarie.clone()).or_insert(TransportsDeLAnnee::RIEN).ajouter(ici);
    }
    Ok(lignes)
}

/// LA PRISE EN CHARGE OBLIGATOIRE DE L'ABONNEMENT DU MOIS que compte la limite du forfait mobilites durables de `carte`
/// (`forfait_mobilites_au_dela`) : celle des cartes valides du mois de son salarie (`valides`, que `engagements` somme), et
/// la sienne quand elle est en saisie, comme sa validation la comptera (elle y est comptee valide,
/// `etats::calculer_les_rangs`). Le refus d'une ligne qui ne dit pas son prix ou sa part ne ferme que la carte qui compte
/// cette limite.
fn abonnement_du_mois(ctx: &Contexte, carte: &saisie::Carte, valides: &BTreeMap<IdSalarie, R<Montant>>, regles: &Regles) -> R<Montant> {
    let salarie = carte.salarie.as_ref().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))?;
    let mut total = valides.get(salarie).ok_or_else(|| socle::fichiers::absent("abonnement du mois"))?.clone()?;
    if let (None, Some(l)) = (&carte.valide, carte.lignes.as_ref()) {
        total += abonnement_obligatoire_des_lignes(l, regles, &salarie_nomme(ctx, Some(salarie)))?;
    }
    Ok(total)
}

/// L'indemnite kilometrique (`rubriques-base.json`) : ses kilometres seuls, au bareme (`kilometres_au_bareme`).
pub const INDEMNITE_KILOMETRIQUE: RegleDeRubrique = RegleDeRubrique::du_moteur("indemnite_kilometrique");

/// CE QUE DIT UNE LIGNE DE L'INDEMNITE KILOMETRIQUE, son aide (`ligne::Marques::aide`) : la ligne d'une carte qui se
/// calcule (`kilometres_au_bareme`) comme celle d'une carte a completer (`routes::mois`) la portent.
pub const AIDE_KILOMETRIQUE: &str = "Les kilomètres faits pour la compagnie avec son véhicule. Le montant suit le barème des impôts.";

/// L'INDEMNITE KILOMETRIQUE AU BAREME. Les indemnites forfaitaires kilometriques sont hors assiette « dans les limites
/// fixées par les barèmes kilométriques annuellement publiés par l’administration fiscale » (BOSS, Frais
/// professionnels, § 390, `atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt`) : le moteur paie le
/// bareme, rien ne va au-dela. Le bareme est celui de l'annee de la paie (`bareme_kilometrique`), pour le vehicule que la
/// fiche du salarie dit au dernier jour du mois (la ligne n'a pas de jours ; `droit::kilometrique::Vehicule`),
/// sur les kilometres de l'annee civile dans la compagnie faits avec ce vehicule (« d représente la distance annuelle
/// parcourue à titre professionnel », brochure IR, `atelier/reference/sources/impots-bareme-kilometrique/` ;
/// `droit::kilometrique::KilometresDeLAnnee`) : chaque ligne paie le bareme aux kilometres de l'annee jusqu'a elle
/// comprise, moins le bareme aux kilometres d'avant elle (`droit::kilometrique::indemnite`). Les kilometres d'avant : les
/// paies versees des mois d'avant (`conges::kilometres_des_mois_anterieurs`), puis les cartes valides precedentes du meme
/// mois (`du_mois`, dans l'ordre de la saisie, comme `forfait_mobilites_au_dela`), puis les lignes precedentes de la carte. La
/// ligne prend pour taux son montant par kilometre (`Montant::par`), qui le redonne au centime, et l'aide de la
/// ligne : le taux qu'elle porte ne se lit pas. Une ligne sans kilometre n'a pas de taux.
///
/// UNE PAIE VALIDEE GARDE CE QU'ELLE A PAYE (AGENTS, « Une mise à jour ne ferme jamais une compagnie ») : la ligne d'une
/// carte validee dont la paie ecrite du mois porte, a son rang, la meme ligne aux memes kilometres
/// (`saisie::Validee::paie_ecrite`) reprend le taux ecrit, dans tout recalcul, passage d'une version compris ; le bareme
/// ne fait que le taux d'une ligne qui n'a pas encore de paie validee. Ses kilometres comptent pour les lignes qui
/// suivent, avec le vehicule que la fiche dit a son jour (`conges::vehicule_d_une_ligne_payee`).
///
/// CE QUI MANQUE A L'INDEMNITE NE FERME QU'ELLE (AGENTS, « Le logiciel est doux ») : un vehicule que la fiche ne dit pas,
/// une paie d'avant qui ne dit pas ses kilometres ou leur vehicule (`Echec::manque_une_case`). Les lignes au bareme se
/// rendent sans taux, et le refus se rend a part (`Engagement::kilometres_a_dire`) : le calcul de la paie le dit
/// (`calcul::calculer_apres`) ; ce qui lit l'engagement sans le payer (le contrat, la DPAE, les contrats du mois) se lit.
/// Une ligne qui garde son taux ecrit n'en a pas besoin. Toute autre erreur remonte.
pub(crate) fn kilometres_au_bareme(
    ctx: &Contexte,
    compagnie: &VariablesDeLaCompagnie,
    carte: &saisie::Carte,
    mut lignes: Vec<LignePaie>,
    mois: Mois,
    du_mois: &mut BTreeMap<IdSalarie, (droit::kilometrique::KilometresDeLAnnee, Option<Echec>)>,
    qui: &str,
) -> R<(Vec<LignePaie>, Option<Echec>)> {
    let regles = ctx.lu.regles()?;
    if !lignes.iter().any(|l| regles.de(l.rubrique()) == INDEMNITE_KILOMETRIQUE) {
        return Ok((lignes, None));
    }
    let salarie = carte.salarie.as_ref().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))?;
    let bar = ctx.bareme(&mois.premier_jour())?;
    let bareme = &bar.bareme_kilometrique;
    let ecrites = carte.valide.as_ref().and_then(|v| v.paie_ecrite.as_deref());
    // Ce qui empeche de compter les kilometres d'avant : il ne ferme que les lignes au bareme.
    let mut avant_inconnu: Option<Echec> = None;
    let mut avant = match conges::kilometres_des_mois_anterieurs(ctx, &variables::panier_de_l_annee(ctx, compagnie, salarie, mois), mois) {
        Ok(k) => k,
        Err(e) if e.manque_une_case() => {
            avant_inconnu = Some(e);
            droit::kilometrique::KilometresDeLAnnee::default()
        }
        Err(e) => return Err(e),
    };
    if let Some((d, inconnu)) = du_mois.get(salarie) {
        avant.joindre(d);
        if avant_inconnu.is_none() {
            avant_inconnu = inconnu.clone();
        }
    }
    let mut manque: Option<Echec> = None;
    let mut ici = droit::kilometrique::KilometresDeLAnnee::default();
    for (rang, l) in ligne::RangDeLigne::de_chacun(lignes.iter_mut()) {
        let LignePaie::Frais(x) = l else { continue };
        if regles.de(&x.rubrique) != INDEMNITE_KILOMETRIQUE {
            continue;
        }
        x.marques.rang = Some(rang);
        x.marques.aide = Some(aide_kilometrique()?);
        let km = match x.quantite {
            Some(ligne::QuantiteDeLigne::Unites(u)) => socle::grandeurs::Kilometres::d_une_ligne(u),
            Some(_) => return Err(socle::refus!(socle::du_logiciel!("{} : la ligne « Indemnité kilométrique » ne dit pas ses kilomètres."), qui)),
            None => return Err(socle::fichiers::absent("quantite")),
        };
        let jour = mois.dernier_jour();
        let ecrite = ecrites.and_then(|e| match rang.dans(e) {
            Some(LignePaie::Frais(e)) if e.rubrique == x.rubrique && e.quantite == x.quantite => Some(e.taux),
            _ => None,
        });
        if let Some(taux) = ecrite {
            x.taux = taux;
            match conges::vehicule_d_une_ligne_payee(ctx, salarie, qui, jour, mois) {
                Ok(v) => ici.ajouter(v, km),
                Err(e) if e.manque_une_case() => {
                    if avant_inconnu.is_none() {
                        avant_inconnu = Some(e);
                    }
                }
                Err(e) => return Err(e),
            }
            continue;
        }
        // Une ligne sans kilometre ne paie rien : zero euro par kilometre, sans vehicule a lire.
        if km.est_nul() {
            x.taux = Some(MontantUnitaire::ZERO);
            continue;
        }
        x.taux = None;
        let fiche = ctx.salarie_au(salarie, &jour)?;
        let vehicule = match droit::kilometrique::Vehicule::de_la_fiche(&fiche.champs, salarie, &ctx.nomme(salarie)) {
            Ok(v) => v,
            Err(e) if e.manque_une_case() => {
                if manque.is_none() {
                    manque = Some(e.reformuler(|p| format!("{} : {}", qui, p)));
                }
                continue;
            }
            Err(e) => return Err(e),
        };
        match &avant_inconnu {
            Some(e) => {
                if manque.is_none() {
                    manque = Some(e.clone());
                }
            }
            None => {
                let montant = droit::kilometrique::indemnite(bareme, &vehicule, avant.avec(&vehicule) + ici.avec(&vehicule), km)?;
                x.taux = NonNul::de(km).map(|km| montant.par(km).dans_sa_case());
            }
        }
        ici.ajouter(vehicule, km);
    }
    // Les cartes suivantes du mois comptent les kilometres d'une carte valide ; ceux qu'on n'a pas su compter les
    // ferment de meme. Ceux d'une carte en saisie ne comptent que pour elle (`engagements`).
    if carte.valide.is_some() {
        let entree = du_mois.entry(salarie.clone()).or_default();
        entree.0.joindre(&ici);
        if entree.1.is_none() {
            entree.1 = avant_inconnu.or_else(|| manque.clone());
        }
    }
    Ok((lignes, manque))
}

impl Engagement {
    /// LES LIGNES DE L'INDEMNITE KILOMETRIQUE TELLES QUE LA PAIE ECRITE LES A PAYEES (`ecrites`, les lignes de son
    /// engagement, dans le meme ordre) : un document se fabrique depuis l'engagement valide, sans recalcul. Chaque ligne
    /// kilometrique reprend le taux ecrit a son rang, et rien ne manque plus a l'indemnite (`kilometres_a_dire`). Une
    /// ligne ecrite d'une autre rubrique a ce rang : la paie ecrite ne se lit pas.
    pub(crate) fn kilometres_ecrits(&mut self, ecrites: &[LignePaie], regles: &Regles) -> R<()> {
        for (i, l) in self.lignes.iter_mut().enumerate() {
            let LignePaie::Frais(x) = l else { continue };
            if regles.de(&x.rubrique) != INDEMNITE_KILOMETRIQUE {
                continue;
            }
            match ecrites.get(i) {
                Some(LignePaie::Frais(e)) if e.rubrique == x.rubrique => x.taux = e.taux,
                _ => return Err(socle::echec::paie_illisible("lignes")),
            }
        }
        self.kilometres_a_dire = None;
        Ok(())
    }
}

/// LE TEXTE QUI FONDE UNE CASE QU'UN FRAIS COCHE JOUR PAR JOUR (`ligne::frais_coches_par_jour`), celui que le calcul
/// cite (`frais_au_dela`, `journees_a_l_etranger`) : la limite du repas au restaurant (arrete du 4 septembre 2025, art.
/// 3, 1° ; BOSS, Frais professionnels, § 240-260, `atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt`
/// l. 306-330), celle du logement a Paris et dans les Hauts-de-Seine, la Seine-Saint-Denis et le Val-de-Marne (art. 5,
/// I, 1°, `atelier/reference/sources/dfs/arrete-2025-frais-professionnels/articles-20261103.md`), la limite d'un jour a
/// l'etranger reduite quand le salarie est loge ou nourri (arrete du 3 juillet 2006, art. 2,
/// `atelier/reference/sources/arrete-2006-indemnites-de-mission/` ; art. 5, I, 4° de l'arrete de 2025), l'exoneration de
/// ce qui la depasse quand la compagnie le justifie se dit par la facture (`aide_de_la_facture`).
fn textes_de_case(textes: &TextesDesAvis, case: CaseCochee) -> Option<Selon> {
    match case {
        RESTAURANT => Some((&textes.repas_au_restaurant).into()),
        PARIS => Some((&textes.nuit_a_paris).into()),
        LOGE => Some((&textes.loge_a_l_etranger).into()),
        MIDI_OFFERT | SOIR_OFFERT => Some((&textes.nourri_a_l_etranger).into()),
        _ => None,
    }
}

/// L'AIDE D'UNE CASE QU'UN FRAIS COCHE, et dessous le texte qui la fonde (`textes_de_case`), avec les limites de
/// l'annee (`haute`, `basse`) ; le repas au restaurant, sans elles, se dit sans ses nombres.
pub fn aide_de_case(case: CaseCochee, limites: Option<(MontantUnitaire, MontantUnitaire)>) -> R<Option<ligne::AideCitee>> {
    let textes = droit::avis::textes()?;
    Ok(textes_de_case(&textes, case).zip(texte_de_l_aide_de_case(case, limites)).map(|(selon, aide)| ligne::AideCitee::de(aide, selon)))
}

/// L'aide d'une indemnite kilometrique, et le texte qui la fonde.
fn aide_kilometrique() -> R<ligne::Aide> {
    Ok(ligne::AideCitee::de(AIDE_KILOMETRIQUE, &droit::avis::textes()?.indemnite_kilometrique).into())
}

/// L'AIDE D'UNE JOURNEE A L'ETRANGER, et les textes qu'elle cite, a lire.
fn aide_journee_a_l_etranger() -> R<ligne::Aide> {
    Ok(ligne::AideCitee::de(AIDE_JOURNEE_A_L_ETRANGER, &droit::avis::textes()?.journee_a_l_etranger).into())
}

/// Ce que dit l'aide d'une case (`aide_de_case`).
fn texte_de_l_aide_de_case(case: CaseCochee, limites: Option<(MontantUnitaire, MontantUnitaire)>) -> Option<String> {
    let eur = socle::texte::euros;
    match (case, limites) {
        (PARIS, Some((h, b))) => Some(format!(
            "Paris ou petite couronne : le logement et le petit déjeuner sont exonérés jusqu'à {} par jour au lieu de {}.",
            eur(h),
            eur(b)
        )),
        (RESTAURANT, Some((h, b))) => Some(format!(
            "Cocher si le salarié, en déplacement et empêché de rentrer chez lui ou à son lieu habituel de travail, était contraint de manger au restaurant, ou si les usages de la profession l'y conduisent. La limite sans cotisations est alors de {} par repas ; sinon (un sandwich, un repas dans le véhicule), de {}.",
            eur(h),
            eur(b)
        )),
        (RESTAURANT, None) => Some("Cocher si le salarié, en déplacement et empêché de rentrer chez lui ou à son lieu habituel de travail, était contraint de manger au restaurant, ou si les usages de la profession l'y conduisent : la limite sans cotisations du repas est alors plus haute.".to_string()),
        (LOGE, _) => Some("Le salarié est logé gratuitement : la compagnie fournit le logement, ou règle directement l'hôtelier.".to_string()),
        (MIDI_OFFERT, _) => Some("Le salarié est nourri gratuitement au repas du midi.".to_string()),
        (SOIR_OFFERT, _) => Some("Le salarié est nourri gratuitement au repas du soir.".to_string()),
        _ => None,
    }
}

/// LES LIMITES D'EXONERATION DES FRAIS QUE LE BAREME PORTE A UN JOUR, et elles seules (`du_bareme`) : ce qu'une ligne de
/// frais a limite lit du bareme (`FRAIS_LIMITES`). `None` : le bareme ne porte pas la limite, et la ligne qui en a besoin
/// refuse en la nommant (`frais_au_dela`).
///
/// Limites d'exonération des frais qu'un barème porte à un jour : ses seules sections de frais : nuitée, repas,
/// restauration, hébergement provisoire, hors métropole.
#[derive(Debug, Clone)]
pub(crate) struct LimitesDuBareme {
    logement_grand_deplacement: droit::forme_bareme::FraisParZone,
    repas_deplacement: droit::forme_bareme::FraisDeRepas,
    restauration_sur_le_lieu_de_travail: droit::forme_bareme::FraisDeRestauration,
    hebergement_provisoire: droit::forme_bareme::HebergementProvisoire,
    frais_hors_metropole: droit::forme_bareme::FraisHorsMetropole,
}

/// Les textes qui disent la limite `lim` : celui que le bareme porte avec elle ; dans le territoire `ou`, le sien, et ce qui dit de quoi
/// elle est la limite.
fn textes_de_la_limite(lim: &Limites, limites: &LimitesDuBareme, ou: Option<TerritoireHorsMetropole>) -> R<Selon> {
    let zones = &limites.frais_hors_metropole;
    let du_territoire = |zone: &droit::forme_bareme::LogementEtRepas| {
        Selon::from(&zone.source).avec(match lim.unite() {
            UniteDUnFrais::Repas => &zones.limite_d_un_repas.source,
            UniteDUnFrais::Nuit | UniteDUnFrais::Jour => &zones.limite_du_logement.source,
        })
    };
    let dite = match ou {
        None => (lim.source)(limites).into(),
        Some(TerritoireHorsMetropole::Taaf) => return Ok((&zones.taaf.source).into()),
        Some(TerritoireHorsMetropole::Dom) => du_territoire(&zones.dom),
        Some(TerritoireHorsMetropole::Pacifique) => du_territoire(&zones.pacifique),
        Some(TerritoireHorsMetropole::Monaco) => (&zones.monaco.source).into(),
    };
    Ok(dite)
}

/// CE QUI FONDE L'AIDE D'UNE LIGNE, a mesure que ses phrases s'ecrivent : rien tant qu'aucune ne dit une regle.
#[derive(Default)]
struct Fondee(Option<Selon>);

impl Fondee {
    /// Une phrase de plus tient de ce texte.
    fn sur(&mut self, texte: impl Into<Selon>) {
        self.0 = Some(match self.0.take() {
            Some(s) => s.avec(texte),
            None => texte.into(),
        });
    }

    /// L'aide qui dit `aide`, avec ce qui la fonde.
    fn aide(self, aide: String) -> ligne::Aide {
        match self.0 {
            Some(selon) => ligne::AideCitee::de(aide, selon).into(),
            None => ligne::Aide::constat(aide),
        }
    }
}

impl LimitesDuBareme {
    /// Les limites des frais du bareme `bar`.
    fn du_bareme(bar: &droit::forme_bareme::Pile) -> LimitesDuBareme {
        LimitesDuBareme {
            logement_grand_deplacement: bar.logement_grand_deplacement.clone(),
            repas_deplacement: bar.repas_deplacement.clone(),
            restauration_sur_le_lieu_de_travail: bar.restauration_sur_le_lieu_de_travail.clone(),
            hebergement_provisoire: bar.hebergement_provisoire.clone(),
            frais_hors_metropole: bar.frais_hors_metropole.clone(),
        }
    }
}

/// CE QU'UNE LIGNE DE FRAIS A LIMITE LIT HORS D'ELLE-MEME, AU JOUR DE SA LIMITE (`jour_du_tarif` : le premier de ses
/// jours, a defaut le premier du mois) : les limites du bareme ce jour-la, les frais que la deduction forfaitaire du
/// salarie met hors assiette, entiers (`calcul::DfsDuSalarie::frais_hors_assiette` ; aucun quand il ne l'exerce pas), la
/// convention de la compagnie et le tarif qu'elle fixe a chaque rubrique dont une ligne de ce jour dit son taux
/// (`tarif_lu` ; l'aide de la ligne le dit).
#[derive(Debug, Clone)]
pub(crate) struct AuJourDesFrais {
    limites: LimitesDuBareme,
    hors_assiette: Vec<RegleDeRubrique>,
    idcc: Option<droit::fiche::Idcc>,
    tarifs: Vec<TarifDUnFrais>,
}

/// Le tarif que la convention fixe a une rubrique de frais, et les passages qui le disent (`tarif_et_passages`).
type TarifDUnFrais = (RegleDeRubrique, Result<Option<(MontantUnitaire, Vec<droit::source::Source>)>, Echec>);

/// LES ENTREES DE LA LIMITE DES FRAIS (`frais_au_dela`), et rien d'autre : les lignes de la carte (le montant, les jours,
/// les cases cochees, le lieu de chacune ; ses nuitees disent le grand deplacement d'un repas), la regle que suit chaque
/// rubrique, le mois de la paie, le salarie tel que les refus le nomment, et ce que chaque jour d'une limite lit hors des
/// lignes (`AuJourDesFrais`). Le palier d'affectation d'un jour est sur le jour (`ligne::JourDeLigne::affectation`). Ni
/// le `Contexte`, ni la carte, ni les engagements : ce qu'elle ne recoit pas, elle ne le lit pas. Fournies par
/// `entrees_des_frais`.
pub(crate) struct EntreesDesFrais<'a> {
    pub(crate) lignes: Vec<LignePaie>,
    pub(crate) regles: Regles,
    pub(crate) mois: Mois,
    pub(crate) qui: &'a str,
    pub(crate) au_jour: BTreeMap<Jour, AuJourDesFrais>,
}

/// LES ENTREES DE LA LIMITE DES FRAIS DES LIGNES `lignes` DE LA CARTE `carte` du mois `mois` (`EntreesDesFrais`), chacune
/// lue au plus juste : rien quand aucune ligne n'a de limite ; pour chaque jour d'une limite, le bareme et la fiche
/// Employeur de ce jour, dont seules les limites, l'option de la deduction forfaitaire et la convention se gardent ; de
/// la fiche du salarie, les seules cases de sa deduction (`calcul::CasesDeLaDfs`) : une carte sans salarie dont une ligne
/// a une limite refuse ; et le tarif de la convention d'une ligne qui dit son taux.
pub(crate) fn entrees_des_frais<'a>(ctx: &Contexte, carte: &saisie::Carte, lignes: Vec<LignePaie>, mois: Mois, qui: &'a str) -> R<EntreesDesFrais<'a>> {
    let regles = ctx.lu.regles()?;
    let mut jours: BTreeMap<Jour, Vec<(RegleDeRubrique, Option<MontantUnitaire>)>> = BTreeMap::new();
    for f in lignes.iter().filter_map(LignePaie::frais) {
        let regle = regles.de(&f.rubrique);
        if a_une_limite(&regle) {
            jours.entry(jour_du_tarif(&f.dates, mois)).or_default().push((regle, f.taux));
        }
    }
    if jours.is_empty() {
        return Ok(EntreesDesFrais { lignes, regles, mois, qui, au_jour: BTreeMap::new() });
    }
    let salarie = carte.salarie.as_ref().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))?;
    let sal = &ctx.fiche_lue(salarie)?.champs;
    let mut au_jour = BTreeMap::new();
    for (jour, du_jour) in jours {
        let bar = ctx.bareme(&jour)?;
        let ent = ctx.entreprise_au(&jour);
        let hors_assiette = match calcul::deduction_forfaitaire(&bar, &calcul::CasesDeLaDfs::des_fiches(sal, &ent))? {
            Some(dfs) => dfs.frais_hors_assiette,
            None => Vec::new(),
        };
        let idcc = ent.idcc.dite().cloned();
        let mut tarifs: Vec<TarifDUnFrais> = Vec::new();
        if idcc.is_some() {
            for (regle, taux) in du_jour {
                let limitee = FRAIS_LIMITES.iter().any(|x| x.rubrique == regle);
                if limitee && taux.is_some() && !tarifs.iter().any(|(r, _)| *r == regle) {
                    let lu = tarif_et_passages(&minima::LuPour::Compagnie(ctx), &regle, &jour)?;
                    tarifs.push((regle, lu));
                }
            }
        }
        au_jour.insert(jour, AuJourDesFrais { limites: LimitesDuBareme::du_bareme(&bar), hors_assiette, idcc, tarifs });
    }
    Ok(EntreesDesFrais { lignes, regles, mois, qui, au_jour })
}

/// LES NUITS DONT UNE LIGNE PAIE LE LOGEMENT (la nuitee, la double residence) : le salarie y est en grand deplacement.
fn nuits_payees(lignes: &[LignePaie], regles: &Regles) -> Vec<Jour> {
    lignes.iter().filter(|l| FRAIS_LIMITES.iter().any(|x| x.logement && x.rubrique == regles.de(l.rubrique()))).flat_map(|l| l.jours()).collect()
}

/// LE REPAS D'UN JOUR DONT LA NUIT, OU CELLE DE LA VEILLE, EST PAYEE EN NUITEE (`nuits`) : le grand deplacement (arrete du
/// 4 septembre 2025, art. 5, I, 1°), a la limite haute sans case. La limite est celle de chaque repas (art. 3 : « par
/// repas ») : chaque jour d'une ligne de repas a la sienne, un jour sans nuitee ni la veille ni le soir garde celle du
/// petit deplacement.
fn repas_en_grand_deplacement_le(lim: &Limites, jour: Jour, nuits: &[Jour]) -> R<bool> {
    Ok(lim.rubrique == REPAS && (nuits.contains(&jour) || nuits.contains(&jour.veille()?)))
}

/// Un des repas de la ligne (`dates`) est-il en grand deplacement (`repas_en_grand_deplacement_le`) ? Tous ?
fn repas_en_grand_deplacement(lim: &Limites, dates: &[DateDeLigne], nuits: &[Jour]) -> R<(bool, bool)> {
    let jours = dates.iter().map(|d| repas_en_grand_deplacement_le(lim, d.jour(), nuits)).collect::<R<Vec<bool>>>()?;
    Ok((jours.iter().any(|x| *x), !jours.is_empty() && jours.iter().all(|x| *x)))
}

/// LA LIMITE D'UN GRAND DEPLACEMENT SUIT L'AFFECTATION SUR UN MEME LIEU (art. 5, II : « des indemnités prévues au I ») :
/// la nuitee et la double residence, et le repas en grand deplacement (`en_grand_deplacement`), en metropole (I, 1°),
/// outre-mer (`ou` ; 2°, 3°), quand la ligne a un taux et que la deduction forfaitaire ne la met pas hors assiette
/// (`de_l_annexe`).
fn suit_l_affectation(lim: &Limites, de_l_annexe: bool, taux: Option<MontantUnitaire>, ou: Option<TerritoireHorsMetropole>, en_grand_deplacement: bool) -> bool {
    !de_l_annexe
        && taux.is_some()
        && matches!(lim.sorte, SorteDeLimite::Deplacement { .. })
        && (lim.rubrique != REPAS || ou.is_some() || en_grand_deplacement)
}

/// UNE JOURNEE A L'ETRANGER SE COMPTE-T-ELLE JOUR PAR JOUR (`journees_a_l_etranger`) ? Quand elle a un taux et que la
/// deduction forfaitaire ne la met pas hors assiette (`de_l_annexe`) ; sinon seules ses cases se disent.
fn journee_comptee(de_l_annexe: bool, taux: Option<MontantUnitaire>) -> bool {
    !de_l_annexe && taux.is_some()
}

/// LA DEDUCTION FORFAITAIRE MET-ELLE HORS ASSIETTE, ENTIERS, LES FRAIS DE LA REGLE `r` A UN JOUR (`AuJourDesFrais`) ?
fn de_l_annexe(au: &AuJourDesFrais, r: &RegleDeRubrique) -> bool {
    au.hors_assiette.contains(r)
}

/// Ce que le jour `jour` d'une limite lit hors des lignes (`entrees_des_frais` le fournit pour chacun).
fn au_jour_des_frais<'a>(au_jour: &'a BTreeMap<Jour, AuJourDesFrais>, jour: &Jour) -> R<&'a AuJourDesFrais> {
    au_jour.get(jour).ok_or_else(|| refus(socle::du_logiciel!("Un jour de frais à limite sans ses limites.")))
}

/// LA LIGNE DE FRAIS `f` PEUT-ELLE SUIVRE L'AFFECTATION D'UN GRAND DEPLACEMENT (`suit_l_affectation`, la journee a
/// l'etranger) ? Sans la deduction forfaitaire, que l'ecriture de la carte ne lit pas : sous elle, le calcul ne lit pas le
/// palier (`frais_au_dela`). `nuits` : les nuits que la carte paie (`nuits_payees`).
fn peut_suivre_l_affectation(f: &ligne::Frais, regles: &Regles, nuits: &[Jour]) -> R<bool> {
    let regle = regles.de(&f.rubrique);
    if regle == JOURNEE_A_L_ETRANGER {
        return Ok(journee_comptee(false, f.taux));
    }
    Ok(match FRAIS_LIMITES.iter().find(|x| x.rubrique == regle) {
        Some(lim) => suit_l_affectation(lim, false, f.taux, f.territoire, repas_en_grand_deplacement(lim, &f.dates, nuits)?.0),
        None => false,
    })
}

/// LES PALIERS D'AFFECTATION QUE LE MOTEUR PROPOSE A L'ECRITURE DE LA CARTE `carte` du mois `mois`, sur le `stock` que
/// l'ecriture a lu : chaque jour d'une ligne qui peut suivre l'affectation (`peut_suivre_l_affectation`) porte le palier
/// que le compte lui donne quand il baisse la limite (`affectation::paliers_des_jours`) ; tout autre jour n'en porte
/// aucun. « Enregistrer » le valide, comme toute valeur que le moteur propose. Une carte sans salarie n'a rien a compter.
pub(crate) fn proposer_les_paliers(stock: &stock::Stock, regles: &Regles, carte: &saisie::Carte, mois: Mois) -> R<saisie::Carte> {
    let mut proposee = carte.clone();
    let Some(lignes) = proposee.lignes.as_mut() else {
        return Ok(proposee);
    };
    let nuits = nuits_payees(lignes, regles);
    let mut suivent = Vec::with_capacity(lignes.len());
    let mut a_compter = BTreeSet::new();
    for l in lignes.iter() {
        let suit = match l.frais() {
            Some(f) => peut_suivre_l_affectation(f, regles, &nuits)?,
            None => false,
        };
        if suit {
            a_compter.extend(l.jours());
        }
        suivent.push(suit);
    }
    let paliers = match &carte.salarie {
        Some(s) if !a_compter.is_empty() => affectation::paliers_des_jours(stock, regles, s, carte, mois, &a_compter)?,
        _ => BTreeMap::new(),
    };
    for (l, suit) in lignes.iter_mut().zip(suivent) {
        if let Some(f) = l.frais_mut() {
            f.dates = f.dates.iter().map(|d| d.au_palier(paliers.get(&d.jour()).copied().filter(|_| suit))).collect();
        }
    }
    Ok(proposee)
}

/// LES FRAIS DE DEPLACEMENT AU-DELA DE LEUR LIMITE. Au-dela, la fraction excedentaire entre dans l'assiette, sauf si
/// l'employeur prouve qu'elle a ete utilisee conformement a son objet (BOSS § 270 ; § 1280) : une ligne soumise
/// (`au_dela`), sauf ce que la facture de chaque jour justifie (`ligne::JourDeLigne::facture`). La ligne de frais garde
/// la limite, hors assiette. Le lieu de la ligne (`LignePaie::territoire`) dit la limite :
/// - EN METROPOLE (arrete du 4 septembre 2025,
///   `atelier/reference/sources/dfs/arrete-2025-frais-professionnels/articles-20261103.md`, montants revalorises chaque
///   1er janvier, art. 10 ; BOSS, Frais professionnels, `atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt` ;
///   bareme `repas_deplacement` et `logement_grand_deplacement`) :
///   - le repas (art. 3) : la limite du salarie en deplacement « empêché de regagner sa résidence » (1°), quand il est
///     contraint de prendre son repas au restaurant ou que les usages de la profession l'y conduisent (BOSS § 240-260) ;
///     sinon celle du repas hors des locaux (3°). En grand deplacement, la limite du 1° (art. 5, I, 1°) : un repas d'un
///     jour dont la nuit, ou celle de la veille, est une nuitee de l'engagement. Hors de lui, la case `RESTAURANT` de la
///     ligne dit le fait ; elle n'a lieu d'etre qu'au-dessus de la plus basse ;
///   - la nuitee (art. 5, I, 1°) : le logement et le petit-dejeuner, par jour, a Paris et dans les Hauts-de-Seine, la
///     Seine-Saint-Denis et le Val-de-Marne, ou dans les autres departements de metropole (BOSS § 1310) : la case `PARIS` ;
///     l'indemnite de double residence, le logement d'un grand deplacement, a la meme limite (`double_residence_au_logement`) ;
///   - l'indemnite d'installation, sans double residence : une mobilite, a la limite par jour de l'hebergement provisoire
///     (art. 8, bareme `hebergement_provisoire`, `installation_en_mobilite`), une limite seule ;
/// - EN OUTRE-MER ET A MONACO : les taux des indemnites de mission de l'Etat (arrete du 3 juillet 2006, art. 1, a) ;
///   BOSS § 1340-1360 et 1400 ; bareme `frais_hors_metropole`), par nuit et par repas ; dans les Terres australes, aucun
///   forfait (§ 1370) : seule la depense justifiee s'exonere.
/// - A L'ETRANGER, une ligne a elle, la journee (`journees_a_l_etranger`).
/// - Sous deduction forfaitaire specifique, les frais que l'annexe 2 de l'arrete de 2025 met hors assiette pour la
///   profession (I, 2° et 5°, `atelier/reference/sources/dfs/annexes-2025/legi-arrete-20250904-frais-professionnels-annexe2-frais-hors-assiette-20250907.txt`
///   l. 8 et 11 ; bareme, `frais_hors_assiette`) le sont entiers : « en cas de déduction forfaitaire spécifique » (l. 5).
///   Tout autre salarie suit les limites.
/// - AU-DELA DE TROIS MOIS SUR UN MEME LIEU (art. 5, II), la limite d'un grand deplacement, en metropole et outre-mer,
///   suit le palier de l'affectation (`ligne::PalierDAffectation`) : celui que la ligne choisit, sinon celui du jour
///   (`ligne::JourDeLigne::affectation`, compte a l'ecriture de la carte : `proposer_les_paliers`) ; aucun : la limite
///   du I.
pub(crate) fn frais_au_dela(e: EntreesDesFrais) -> R<Vec<LignePaie>> {
    let EntreesDesFrais { lignes, regles, mois, qui, au_jour } = e;
    let limites_de = |l: &ligne::Frais| FRAIS_LIMITES.iter().find(|x| regles.de(&l.rubrique) == x.rubrique);
    let a_l_etranger = |l: &ligne::Frais| regles.de(&l.rubrique) == JOURNEE_A_L_ETRANGER;
    if !lignes.iter().any(|l| l.frais().is_some_and(|f| limites_de(f).is_some() || a_l_etranger(f))) {
        return Ok(lignes);
    }
    let territoire = |l: &ligne::Frais| l.territoire;
    let nuits = nuits_payees(&lignes, &regles);
    let (mut out, mut au_dela) = (Vec::new(), Vec::new());
    // Les journees a l'etranger se comptent ensemble, jour par jour, apres les autres : leur rang dans `out`.
    let mut journees: Vec<usize> = Vec::new();
    for (rang, l) in ligne::RangDeLigne::de_chacun(lignes) {
        let (mut l, lim) = match l {
            LignePaie::Frais(mut f) if a_l_etranger(&f) => {
                f.marques.rang = Some(rang);
                // Le jour de la limite de la ligne : son premier ; une ligne qui ne dit pas encore ses jours lit le
                // premier du mois de sa paie, et se refuse plus loin (`journees_a_l_etranger`).
                let au = au_jour_des_frais(&au_jour, &jour_du_tarif(&f.dates, mois))?;
                // Sous deduction forfaitaire, la journee que l'annexe 2 met hors assiette l'est entiere ; une journee sans
                // taux ne paie rien : seules ses cases se disent.
                if journee_comptee(de_l_annexe(au, &JOURNEE_A_L_ETRANGER), f.taux) {
                    journees.push(out.len());
                } else {
                    let cases = cases_d_une_journee();
                    marquer_les_cases(&mut f, &cases, None)?
                }
                f.marques.aide = Some(aide_journee_a_l_etranger()?);
                out.push(LignePaie::Frais(f));
                continue;
            }
            LignePaie::Frais(f) => match limites_de(&f) {
                Some(lim) => (f, lim),
                None => {
                    out.push(LignePaie::Frais(f));
                    continue;
                }
            },
            autre => {
                out.push(autre);
                continue;
            }
        };
        l.marques.rang = Some(rang);
        let mut cases: Vec<CaseCochee> = Vec::new();
        let taux = l.taux;
        let dates: Vec<DateDeLigne> = l.dates.clone();
        // Le jour de la limite de la ligne, celui de son tarif (`jour_du_tarif`, comme `lignes_au_tarif`).
        let jour = jour_du_tarif(&dates, mois);
        let au = au_jour_des_frais(&au_jour, &jour)?;
        let bar = &au.limites;
        let de_l_annexe = de_l_annexe(au, &lim.rubrique);
        let ou = territoire(&l);
        let (quoi, unite) = (lim.quoi, lim.unite().nom());
        // LE TAUX AU TARIF DE LA CONVENTION SE DIT, dans l'aide de la ligne : d'ou vient son montant (le tarif lu au jour
        // ou le calcul le pose).
        let mut aides: Vec<String> = Vec::new();
        let mut fondee = Fondee::default();
        if let (Some(t), Some(idcc)) = (taux, au.idcc.as_ref()) {
            // Une aide ne refuse pas le calcul : ce qui empeche de lire les tarifs, elle le dit (`tarif_lu`, comme
            // `minimum_de_la_rubrique`).
            let lu = au.tarifs.iter().find(|(r, _)| *r == lim.rubrique).map(|(_, lu)| lu);
            match lu.ok_or_else(|| refus(socle::du_logiciel!("Le tarif d'une ligne de frais n'est pas lu.")))? {
                Ok(Some((lu, passages))) if *lu == t => {
                    aides.push(format!("{} à {}, le tarif de la convention collective {}.", quoi, socle::texte::euros(t), idcc));
                    passages.iter().for_each(|p| fondee.sur(p));
                }
                Ok(_) => {}
                Err(e) => aides.push(e.phrase.clone()),
            }
        }
        // Les deux limites de la metropole d'un frais de deplacement : les cases et leurs aides les disent. Une limite seule n'a ni lieu ni case qui la choisisse.
        let metropole = lim.metropole(bar);
        let case_de_la_ligne = match &lim.sorte {
            SorteDeLimite::Deplacement { case, .. } => Some(*case),
            SorteDeLimite::Seule(_) => None,
        };
        // Un de ses repas en grand deplacement, ou tous (`repas_en_grand_deplacement`) ; chaque jour, le sien.
        let (un_en_grand_deplacement, tous_en_grand_deplacement) = repas_en_grand_deplacement(lim, &dates, &nuits)?;
        // Une ligne sans jour n'a pas de nuit qui la mette en grand deplacement.
        let en_grand_deplacement_le = |d: Option<&DateDeLigne>| -> R<bool> {
            match d {
                Some(d) => repas_en_grand_deplacement_le(lim, d.jour(), &nuits),
                None => Ok(false),
            }
        };
        // LE PALIER D'UN JOUR d'une ligne qui suit l'affectation (`suit_l_affectation`) : celui que la ligne choisit, sinon
        // celui du jour ; aucun : la limite du I.
        let suit = suit_l_affectation(lim, de_l_annexe, taux, ou, un_en_grand_deplacement);
        let choisi = l.affectation;
        let palier_de = |d: Option<&DateDeLigne>| -> R<Option<PalierDAffectation>> {
            let suit_le = suit_l_affectation(lim, de_l_annexe, taux, ou, en_grand_deplacement_le(d)?);
            Ok(choisi.or(d.and_then(DateDeLigne::affectation)).filter(|_| suit_le))
        };
        // Un palier choisi sur une ligne qui n'est pas de grand deplacement (un repas en petit deplacement) ne s'y applique
        // pas : l'aide le dit.
        if let Some(p) = choisi.filter(|_| !suit && lim.rubrique == REPAS) {
            aides.push(affectation::aide_hors_grand_deplacement(p)?);
            fondee.sur(droit::regles::regles()?.affectation_sur_un_lieu.selon());
        }
        // Les paliers qui baissent la limite, chacun depuis son premier jour : l'aide de la ligne les dit.
        let mut paliers: Vec<(Option<Jour>, PalierDAffectation)> = Vec::new();
        // LA LIMITE DU I d'un jour, selon que la case qui choisit la plus haute de la metropole (`case_de_la_ligne`) est
        // cochee ce jour-la, ou que son repas est en grand deplacement.
        let limite_du_i_de = |coche: bool, en_grand_deplacement: bool| -> Option<MontantUnitaire> {
            if de_l_annexe || taux.is_none() {
                return None;
            }
            match (ou, metropole) {
                (Some(t), Some(_)) => lim.hors_metropole(&bar.frais_hors_metropole, t),
                (None, Some((haute, basse))) => Some(if en_grand_deplacement || coche { haute } else { basse }),
                (_, None) => lim.seule(bar),
            }
        };
        // La case qui choisit la plus haute des limites de la metropole a lieu d'etre au-dessus de la plus basse.
        if let (SorteDeLimite::Deplacement { case, .. }, None, Some(taux), false, Some((_, basse))) = (&lim.sorte, &ou, taux, de_l_annexe, metropole) {
            if taux > basse && !tous_en_grand_deplacement {
                cases.push(*case);
            }
        }
        // LA LIMITE DE CHAQUE JOUR, ET SA FACTURE. La limite et ce qui la depasse se comptent par repas, par nuit
        // (arrete du 4 septembre 2025, art. 3, 1° : « pour la fraction qui n'excède pas » son montant « par repas » ; art.
        // 5) ; la case d'un frais de deplacement se coche jour par jour (`ligne::frais_coches_par_jour`), celle qu'une ligne
        // porte vaut pour chacun de ses jours (`ligne::Frais::cochee_le`). Chaque jour a la limite du I que sa case choisit, a son palier
        // (des jours a plusieurs paliers : le 4e mois commence au milieu de la ligne), et ses jours se groupent par limite
        // et facture ; une ligne sans jour, une fois, avec ses cases, sans facture.
        let a_des_jours = !dates.is_empty();
        let une_facture = l.facture_un_jour();
        let faits: Vec<(bool, Option<MontantUnitaire>, Option<DateDeLigne>)> = if dates.is_empty() {
            vec![(case_de_la_ligne.is_some_and(|k| l.cochee(k)), None, None)]
        } else {
            dates.iter().map(|d| (case_de_la_ligne.is_some_and(|k| l.cochee_le(k, d)), d.facture(), Some(d.clone()))).collect()
        };
        let mut groupes: Vec<JoursALaMemeLimite> = Vec::new();
        for (coche, facture, d) in faits {
            let limite_du_i = limite_du_i_de(coche, en_grand_deplacement_le(d.as_ref())?);
            let palier = palier_de(d.as_ref())?;
            if let Some(p) = palier.filter(|p| *p != PalierDAffectation::TroisPremiersMois) {
                if !paliers.iter().any(|(_, q)| *q == p) {
                    paliers.push((d.as_ref().map(DateDeLigne::jour), p));
                }
            }
            let limite = match (limite_du_i, palier) {
                (Some(base), Some(p)) => Some(p.limite(base)?),
                (base, _) => base,
            };
            // LA FACTURE DU JOUR MONTE SA LIMITE JUSQU'A ELLE, sans depasser le taux : la fraction excedentaire s'exonere
            // quand l'employeur justifie son utilisation (BOSS, Frais professionnels, `boss-frais-professionnels-20261013.txt`,
            // § 120, l. 195-196 : « l'employeur doit justifier leur utilisation conformément à leur objet pour obtenir
            // l'exonération de la fraction excédentaire » ; § 270), et seulement ce que la facture justifie.
            let plafond = match (limite, facture, taux) {
                (Some(lim), Some(f), Some(t)) if f > lim => Some(f.min(t)),
                (lim, _, _) => lim,
            };
            match groupes.iter_mut().find(|g| g.plafond == plafond && g.limite == limite) {
                Some(g) => g.jours.extend(d),
                None => groupes.push(JoursALaMemeLimite { coche, limite_du_i, limite, plafond, jours: d.into_iter().collect() }),
            }
        }
        // La limite du I que la ligne dit (celle de son premier jour).
        let limite_du_i = groupes.first().and_then(|g| g.limite_du_i);
        // La ligne appelle la facture de chaque jour quand un jour depasse sa limite, ou qu'un jour en dit une ; ce qui entre
        // dans le brut se dit sous elle.
        let mut appelle_la_facture = l.facture_un_jour();
        let mut soumis_de_la_ligne = Montant::ZERO;
        if let (Some(taux), [_, _, ..]) = (taux, groupes.as_slice()) {
            // DES JOURS A PLUSIEURS LIMITES : chaque groupe au-dessus de la sienne (sa facture comprise) se coupe
            // comme une ligne a une seule limite : ses jours se paient a sa limite, et ce qui la depasse entre dans le brut
            // (une ligne au-dela a lui). Les autres jours restent sur la ligne, a son taux : un taux saisi ne se
            // reecrit pas en une moyenne qu'aucun texte ne dit. Une ligne de frais a lui porte les jours d'un groupe coupe ;
            // la ligne saisie garde son rang (la case de l'ecran le lit), et devient le premier groupe coupe quand aucun
            // jour ne reste a son taux.
            if groupes.iter().any(|g| g.plafond.is_some_and(|p| taux > p)) {
                appelle_la_facture = true;
                let unites = unites_des_jours(l.quantite, &dates)?;
                let unites_de = |jours: &[DateDeLigne]| dates.iter().zip(&unites).filter(|(d, _)| jours.contains(d)).filter_map(|(_, u)| *u).reduce(|s, u| s + u);
                let mut restent: Vec<DateDeLigne> = Vec::new();
                let mut coupes: Vec<(&JoursALaMemeLimite, MontantUnitaire, socle::grandeurs::Unites)> = Vec::new();
                for g in &groupes {
                    match (g.plafond.filter(|p| taux > *p), unites_de(&g.jours).filter(|q| !q.est_nul())) {
                        (Some(plafond), Some(q)) => coupes.push((g, plafond, q)),
                        _ => restent.extend(g.jours.iter().cloned()),
                    }
                }
                if !coupes.is_empty() {
                    let soumis = coupes.iter().fold(Montant::ZERO, |s, (_, plafond, q)| s + au_prix(*q, taux - *plafond));
                    soumis_de_la_ligne = soumis;
                    let dans_l_ordre = |jours: &[DateDeLigne]| dates.iter().filter(|d| jours.contains(d)).cloned().collect::<Vec<_>>();
                    let a_cocher = match case_de_la_ligne {
                        Some(k) if ou.is_none() && coupes.iter().any(|(g, _, _)| !g.coche && g.limite_du_i != metropole.map(|m| m.0)) => {
                            if k == PARIS { "« Paris ou petite couronne » si c'est le lieu" } else { "« contraint d'aller au restaurant » si c'est le cas" }
                        }
                        _ => "",
                    };
                    fondee.sur(textes_de_la_limite(lim, bar, ou)?);
                    aides.push(format!(
                        "{} de {} au-dessus des limites de ses jours : {} entrent dans le brut. {}",
                        quoi,
                        socle::texte::euros(taux),
                        socle::texte::euros(soumis),
                        que_faire(a_cocher, a_des_jours)
                    ));
                    let au_taux = unites_de(&restent).filter(|q| !q.est_nul());
                    let mut coupes = coupes.into_iter();
                    match au_taux {
                        Some(q) => {
                            l.quantite = Some(ligne::QuantiteDeLigne::Unites(q));
                            l.dates = dans_l_ordre(&restent);
                        }
                        None => {
                            if let Some((g, plafond, q)) = coupes.next() {
                                l.marques.taux_saisi = Some(socle::grandeurs::sans_zero(taux));
                                l.taux = Some(socle::grandeurs::sans_zero(plafond));
                                l.quantite = Some(ligne::QuantiteDeLigne::Unites(q));
                                l.dates = dans_l_ordre(&g.jours.iter().chain(&restent).cloned().collect::<Vec<_>>());
                                au_dela.push(au_dela_du_groupe(&lim.au_dela, q, taux - plafond, g.jours.clone())?);
                            }
                        }
                    }
                    for (g, plafond, q) in coupes {
                        au_dela.push(LignePaie::Frais(ligne::Frais {
                            rubrique: l.rubrique.clone(),
                            quantite: Some(ligne::QuantiteDeLigne::Unites(q)),
                            taux: Some(socle::grandeurs::sans_zero(plafond)),
                            territoire: l.territoire,
                            pays: l.pays.clone(),
                            affectation: l.affectation,
                            cases: l.cases.clone(),
                            lieu: l.lieu.clone(),
                            dates: g.jours.clone(),
                            planning: Vec::new(),
                            marques: ligne::Marques { taux_saisi: Some(socle::grandeurs::sans_zero(taux)), ..Default::default() },
                        }));
                        au_dela.push(au_dela_du_groupe(&lim.au_dela, q, taux - plafond, g.jours.clone())?);
                    }
                }
            }
        }
        // LE PALIER QUI BAISSE LA LIMITE SE DIT, dans l'aide de la ligne : la regle chiffree sur sa limite, et le palier de
        // ses jours.
        if !paliers.is_empty() {
            aides.push(affectation::aide(&paliers, choisi.is_some(), limite_du_i)?);
            fondee.sur(droit::regles::regles()?.affectation_sur_un_lieu.selon());
        }
        // Au-dela de la limite, la part entre dans le brut, sauf ce que la facture du jour justifie (`plafond`, ci-dessus) :
        // une limite seule comme les autres.
        let mut part = None;
        if let (Some(taux), [g]) = (taux, groupes.as_slice()) {
            if let (Some(plafond), Some(limite)) = (g.plafond.filter(|p| taux > *p), g.limite) {
                appelle_la_facture = true;
                part = Some((taux, plafond, limite, g.coche, g.limite_du_i));
            }
        }
        if let Some(k) = case_de_la_ligne.filter(|_| ou.is_none()) {
            if l.cochee_un_jour(k) && !cases.contains(&k) {
                cases.push(k);
            }
        }
        marquer_les_cases(&mut l, &cases, metropole)?;
        if let Some((taux, plafond, limite, coche, limite_du_i)) = part {
            let quantite = l.quantite.ok_or_else(|| socle::fichiers::absent("quantite"))?;
            let paiement = ligne::PaiementDeLigne::de(quantite, socle::grandeurs::sans_zero(taux - plafond));
            soumis_de_la_ligne = paiement.montant();
            au_dela.push(LignePaie::Composee(ligne::Composee {
                rubrique: lim.au_dela.clone(),
                paiement,
                heures: None,
                a_son_taux: None,
                precision: None,
                libelle: None,
                dates,
            }));
            // LA LIGNE COUPEE SE DIT, dans son aide : la limite, la facture qui la monte, ce qui entre dans le brut, et ce
            // qui l'eviterait. C'est la facon de remplir la ligne, pas un fait qui serait une erreur : ni un
            // avertissement, ni une information sous la carte.
            let haute = metropole.map(|m| m.0);
            let a_cocher = match case_de_la_ligne {
                None => "",
                Some(PARIS) if ou.is_some() || coche || limite_du_i == haute => "",
                Some(PARIS) => "« Paris ou petite couronne » si c'est le lieu",
                Some(_) if ou.is_some() || coche || limite_du_i == haute => "",
                Some(_) => "« contraint d'aller au restaurant » si c'est le cas",
            };
            let au_dessus = if plafond > limite {
                format!("de la limite de {} et de la facture de {}", socle::texte::euros(limite), socle::texte::euros(plafond))
            } else {
                format!("de la limite de {}", socle::texte::euros(limite))
            };
            fondee.sur(textes_de_la_limite(lim, bar, ou)?);
            aides.push(format!(
                "{} de {} au-dessus {} : {} par {} entrent dans le brut. {}",
                quoi,
                socle::texte::euros(taux),
                au_dessus,
                socle::texte::euros(taux - plafond),
                unite,
                que_faire(a_cocher, a_des_jours)
            ));
            l.marques.taux_saisi = Some(socle::grandeurs::sans_zero(taux));
            l.taux = Some(socle::grandeurs::sans_zero(plafond));
        }
        // LA FACTURE DE CHAQUE JOUR, quand la ligne l'appelle : sa colonne et son aide, avec la limite de la ligne ; et, au
        // survol de son montant, ce qui entre dans le brut faute de facture.
        if appelle_la_facture && a_des_jours && !de_l_annexe {
            // Un palier d'affectation baisse la limite, jour par jour : l'aide de la facture ne redit pas la limite, que
            // l'aide du palier dit (`affectation::aide`).
            let jusqu_a = if paliers.is_empty() { jusqu_a_la_limite(unite, limite_du_i, metropole.filter(|_| ou.is_none()), case_de_la_ligne) } else { None };
            l.marques.facture = Some(aide_de_la_facture(quoi, unite, jusqu_a)?);
        }
        if soumis_de_la_ligne > Montant::ZERO {
            l.marques.dans_le_brut = Some(part_dans_le_brut(soumis_de_la_ligne, une_facture));
        }
        // LA REGLE QUE LE CALCUL NE TRANCHE PAS SE DIT, dans l'aide de la ligne, la ou le texte qui la porte vaut : en
        // metropole, hors de la deduction forfaitaire qui met la ligne hors assiette.
        if let Some(regle) = lim.regle_a_dire.filter(|_| ou.is_none() && !de_l_annexe) {
            let (dit, selon) = regle(&*droit::avis::textes()?);
            aides.push(dit.to_string());
            fondee.sur(selon);
        }
        if !aides.is_empty() {
            l.marques.aide = Some(fondee.aide(aides.join(" ")));
        }
        out.push(LignePaie::Frais(l));
    }
    let parts = journees_a_l_etranger(&mut out, &journees, qui)?;
    // Les parts au-dela viennent apres les lignes saisies : une ligne garde son rang (la case de l'ecran le lit).
    out.extend(au_dela);
    out.extend(parts);
    Ok(out)
}

/// LES JOURS D'UNE LIGNE DE FRAIS QUI ONT LA MEME LIMITE ET LA MEME PART SANS COTISATIONS (`frais_au_dela`) : la case qui
/// choisit la plus haute limite de la metropole, cochee sur le premier d'entre eux (`coche`), la limite du I
/// (`limite_du_i`), celle de leur palier (`limite`), ce qui s'en exonere par jour, leur facture comprise (`plafond` ;
/// `None` pour les deux : aucune, la ligne n'a pas de taux ou est hors assiette), et ces jours (aucun : une ligne qui
/// n'en dit pas).
struct JoursALaMemeLimite {
    coche: bool,
    limite_du_i: Option<MontantUnitaire>,
    limite: Option<MontantUnitaire>,
    plafond: Option<MontantUnitaire>,
    jours: Vec<DateDeLigne>,
}

/// CE QUE LA PERSONNE PEUT FAIRE d'une ligne de frais au-dela de sa limite, dans son aide : cocher la case qui monte la
/// limite (`a_cocher`, ce qu'elle dit ; vide : aucune), ou taper la facture de chaque jour ; une ligne qui ne dit pas
/// ses jours (`a_des_jours` faux) les dit d'abord : la facture se tape jour par jour.
fn que_faire(a_cocher: &str, a_des_jours: bool) -> String {
    const FACTURE: &str = "la facture de chaque jour dans le « Détail » si la compagnie la garde.";
    if !a_des_jours {
        format!("{}Dire ses jours, puis taper {}", if a_cocher.is_empty() { String::new() } else { format!("Cocher {}, ou ", a_cocher) }, FACTURE)
    } else if a_cocher.is_empty() {
        format!("Taper {}", FACTURE)
    } else {
        format!("Cocher {}, ou taper {}", a_cocher, FACTURE)
    }
}

/// CE QUE LE MONTANT D'UNE LIGNE DE FRAIS DIT AU SURVOL quand une part entre dans le brut (`soumis`) : faute de facture,
/// ou, quand un jour en dit une (`avec_facture`), ce qu'elles ne couvrent pas (Léandre, 21/12/2026 : le survol du
/// montant, plutôt qu'une ligne sous elle).
fn part_dans_le_brut(soumis: Montant, avec_facture: bool) -> String {
    let pourquoi = if avec_facture { "ce que les factures ne couvrent pas" } else { "faute de facture" };
    format!("Dont {} dans le brut, {}.", socle::texte::euros(soumis.au_centime()), pourquoi)
}

/// LA LIMITE QUE DIT L'AIDE DE LA FACTURE d'une ligne de frais compte par `unite` : la limite que la ligne lit
/// (`limite`), et, en metropole, les deux que sa case choisit (`metropole`, `case`) ; `None` : la ligne n'a pas de
/// limite (hors assiette).
fn jusqu_a_la_limite(unite: &str, limite: Option<MontantUnitaire>, metropole: Option<(MontantUnitaire, MontantUnitaire)>, case: Option<CaseCochee>) -> Option<String> {
    Some(match (metropole, case) {
        (Some((haute, basse)), Some(PARIS)) => format!("Jusqu'à {} par {} ({} à Paris ou en petite couronne)", socle::texte::euros(basse), unite, socle::texte::euros(haute)),
        (Some((haute, basse)), Some(_)) => format!("Jusqu'à {} par {} ({} au restaurant ou en grand déplacement)", socle::texte::euros(basse), unite, socle::texte::euros(haute)),
        _ => format!("Jusqu'à {} par {}", socle::texte::euros(limite?), unite),
    })
}

/// L'AIDE DE LA FACTURE DE CHAQUE JOUR (`ligne::JourDeLigne::facture`) d'une ligne de frais (`quoi`, compte par
/// `unite`), jusqu'a sa limite (`jusqu_a`, `jusqu_a_la_limite` ; `None` : elle n'en a pas) ; ce qu'elle change sur la
/// carte se chiffre a l'ouverture (`viser::la_facture`). BOSS, frais professionnels, § 120 et § 270 : sous la limite,
/// l'allocation est presumee utilisee conformement a son objet ; au-dessus, la fraction excedentaire ne s'exonere que
/// justifiee.
fn aide_de_la_facture(quoi: &str, unite: &str, jusqu_a: Option<String>) -> R<ligne::AideCitee> {
    let dessous = match jusqu_a {
        Some(j) => format!("{}, la ligne « {} » est sans cotisations, sans rien prouver. Au-dessus, elle", j, quoi),
        None => format!("Au-dessus de sa limite, la ligne « {} »", quoi),
    };
    let aide = format!(
        "{} n'est sans cotisations que jusqu'au montant de la facture que la compagnie garde, à taper ici, par {}. Le salarié touche toujours le montant de la ligne.",
        dessous, unite
    );
    Ok(ligne::AideCitee::de(aide, &droit::avis::textes()?.facture_au_dela))
}

/// LA PART AU-DELA D'UN GROUPE DE JOURS COUPE A SA LIMITE (`frais_au_dela`) : `q` unites a ce qui depasse la limite
/// (`depasse`), sous la rubrique au-dela de la ligne (`rubrique`), sur ces jours.
fn au_dela_du_groupe(rubrique: &CodeDeRubrique, q: socle::grandeurs::Unites, depasse: MontantUnitaire, jours: Vec<DateDeLigne>) -> R<LignePaie> {
    Ok(LignePaie::Composee(ligne::Composee {
        rubrique: rubrique.clone(),
        paiement: ligne::PaiementDeLigne::de(ligne::QuantiteDeLigne::Unites(q), depasse).sans_zero(),
        heures: None,
        a_son_taux: None,
        precision: None,
        libelle: None,
        dates: jours,
    }))
}

/// LES UNITES DE CHACUN DES JOURS `dates` D'UNE LIGNE DE FRAIS de quantite `quantite`, au forfait
/// (`rubriques-base.json`) : celles que chaque jour dit quand un jour en dit (un jour qui n'en dit pas n'en a aucune,
/// `LignePaie::quantites_des_jours`), sinon sa part de la ligne, le reste sur les premiers, comme le « Détail » la
/// montre (`ligne::QuantiteDeLigne::repartie`).
fn unites_des_jours(quantite: Option<ligne::QuantiteDeLigne>, dates: &[DateDeLigne]) -> R<Vec<Option<socle::grandeurs::Unites>>> {
    let au_forfait = |q: ligne::QuantiteDeLigne| match q {
        ligne::QuantiteDeLigne::Unites(u) => Ok(u),
        _ => Err(refus(socle::du_logiciel!("Une ligne de frais qui ne se compte pas au forfait."))),
    };
    let ligne = quantite.ok_or_else(|| socle::fichiers::absent("quantite"))?;
    if dates.iter().any(|d| d.quantite().is_some()) {
        // Un jour qui ne dit pas la sienne n'en a aucune.
        return dates.iter().map(|d| d.quantite().map(au_forfait).transpose()).collect();
    }
    ligne.repartie(socle::compte::Compte::de(dates.iter())).into_iter().map(|q| au_forfait(q).map(Some)).collect()
}

/// Pose sur la ligne `l` les cases qui ont lieu d'etre et leurs aides (`ligne::Marques`).
fn marquer_les_cases(l: &mut ligne::Frais, cases: &[CaseCochee], metropole: Option<(MontantUnitaire, MontantUnitaire)>) -> R<()> {
    if cases.is_empty() {
        return Ok(());
    }
    l.marques.cases = cases.to_vec();
    for k in cases {
        if let Some(a) = aide_de_case(*k, metropole)? {
            l.marques.aides.insert(*k, a);
        }
    }
    Ok(())
}

/// LES CASES D'UNE JOURNEE A L'ETRANGER, toujours : ce que la compagnie a paye elle-meme, jour par jour (l'hotel, le
/// repas de midi, le repas du soir ; arrete du 3 juillet 2006, art. 2).
const CASES_D_UNE_JOURNEE: [CaseCochee; 3] = [LOGE, MIDI_OFFERT, SOIR_OFFERT];

/// Les cases qu'une journee a l'etranger porte avant de savoir si elle depasse sa limite : les siennes
/// (`CASES_D_UNE_JOURNEE`) ; celle qui depasse appelle aussi la facture de chaque jour (`journees_a_l_etranger`).
fn cases_d_une_journee() -> Vec<CaseCochee> {
    CASES_D_UNE_JOURNEE.to_vec()
}

/// LES CASES QU'UNE LIGNE APPELLE AVANT QUE SA PAIE SE CALCULE (une carte a completer : une journee sans pays, une fiche
/// incomplete), et leurs aides : celles que sa forme declare sans calcul, les cases d'une journee a l'etranger, comme
/// une carte qui se calcule les pose (`frais_au_dela`). `regle` : celle que suit la rubrique de `l`.
pub fn cases_avant_le_calcul(l: &LignePaie, regle: &RegleDeRubrique) -> R<Vec<(CaseCochee, Option<ligne::AideCitee>)>> {
    match l.frais() {
        Some(_) if *regle == JOURNEE_A_L_ETRANGER => cases_d_une_journee().into_iter().map(|k| Ok((k, aide_de_case(k, None)?))).collect(),
        _ => Ok(Vec::new()),
    }
}

/// CE QUE DIT UNE JOURNEE A L'ETRANGER, son aide (`ligne::Marques::aide`) : ce que la personne a a faire, et, dessous,
/// ses textes (`journee_a_l_etranger`, `avis-base.json`). La ligne d'une carte qui se calcule
/// (`frais_au_dela`) comme celle d'une carte a completer (`aide_de_la_rubrique`) la portent.
pub const AIDE_JOURNEE_A_L_ETRANGER: &str = "L'indemnité journalière versée au salarié en déplacement à l'étranger, pour compenser ses dépenses supplémentaires de repas et de logement.";

/// L'AIDE QU'UNE LIGNE DE LA RUBRIQUE `code` PORTE TOUJOURS, avant meme que sa paie se calcule (une carte a completer),
/// et sa reference quand elle en a une : l'indemnite kilometrique, la journee a l'etranger.
pub fn aide_de_la_rubrique(code: &RegleDeRubrique) -> R<Option<ligne::Aide>> {
    Ok(if *code == INDEMNITE_KILOMETRIQUE {
        Some(aide_kilometrique()?)
    } else if *code == JOURNEE_A_L_ETRANGER {
        Some(aide_journee_a_l_etranger()?)
    } else {
        None
    })
}

/// Un ecart d'une journee a l'etranger sur des unites nulles : une ligne qui ne compte aucune unite ne paie rien, et
/// n'en porte aucun.
const SANS_UNITES: &str = socle::du_logiciel!("Un écart de frais à l'étranger sur une ligne sans quantité.");

/// LA LIMITE D'UNE JOURNEE A L'ETRANGER, telle que l'aide de sa facture la dit (`journees_a_l_etranger`).
const JUSQU_A_L_INDEMNITE: &str = "Jusqu'à l'indemnité du pays, réduite de ce que la compagnie paie elle-même";

/// Les unites d'une ligne de frais, au prix que sa case dit d'une d'elles (`socle::grandeurs::au_prix_de_sa_case`).
fn au_prix(unites: Unites, case: MontantUnitaire) -> Montant {
    let (unites, d_une) = socle::grandeurs::au_prix_de_sa_case(unites, case);
    d_une * unites
}

/// LES JOURNEES A L'ETRANGER (`journees`, leurs rangs dans `lignes`),
/// jour par jour. Le logement et les repas d'un salarie en deplacement a l'etranger sont hors assiette dans une
/// seule limite par jour, l'indemnite journaliere de mission du pays (BOSS, Frais professionnels, § 1380-1390 ;
/// `droit::missions::du_jour`), reduite de 65 % quand la compagnie a paye l'hotel (`LOGE`), de 17,5 % par repas qu'elle a
/// paye (`MIDI_OFFERT`, `SOIR_OFFERT`) (arrete du 3 juillet 2006, art. 2 ; `droit::missions::reduite`). Le montant du jour
/// d'une ligne est son taux par sa quantite d'un jour ; deux journees d'un meme jour se comptent ensemble, a la limite du
/// pays de la premiere, chaque case cochee sur l'une valant pour le jour. Ce qui depasse entre dans le brut, au-dessus de ce que
/// justifient les factures du jour (`ligne::JourDeLigne::facture`) : une part soumise par ecart d'un jour
/// (`JOURNEE_A_L_ETRANGER_AU_DELA`), et la ligne garde ce qui reste exonere sur toute sa quantite ; chaque ligne coupee
/// le dit dans son aide. Au-dela de trois mois sur un meme lieu, l'indemnite du jour suit le palier de l'affectation que
/// la ligne choisit (`ligne::Frais::affectation`), sinon celui du jour (`ligne::JourDeLigne::affectation`) ; aucun : l'indemnite entiere (arrete du 4 septembre 2025, art. 5, II, « des indemnités prévues au
/// I », dont le 4° ; `PalierDAffectation::limite_du_jour`), avant les reductions : le II baisse les « indemnités
/// prévues au I », et celles du jour se reduisent ensuite. Rend les parts soumises.
fn journees_a_l_etranger(lignes: &mut [LignePaie], journees: &[usize], qui: &str) -> R<Vec<LignePaie>> {
    // Une journee a l'etranger est une ligne de frais (`frais_au_dela`).
    fn frais(l: &mut LignePaie) -> R<&mut ligne::Frais> {
        l.frais_mut().ok_or_else(|| refus(socle::du_logiciel!("Une journée à l'étranger qui n'est pas une ligne de frais.")))
    }
    // Pour chaque ligne : son pays, ses jours, ce qu'elle paie un jour (taux x quantite d'un jour), et ses cases.
    struct Journee {
        rang: usize,
        pays: droit::missions::LieuDeMission,
        jours: Vec<(Jour, DateDeLigne)>,
        par_jour: Montant,
        unites: Par<Unites, Jours>,
        taux: MontantUnitaire,
        /// Le palier de l'affectation de chacun de ses jours, dans l'ordre de `jours` ; aucun : l'indemnite entiere.
        paliers: Vec<Option<PalierDAffectation>>,
        /// Ce que la compagnie a paye elle-meme chacun de ses jours, dans l'ordre de `jours` (`ligne::Frais::cochee_le`).
        loge: Vec<bool>,
        midi: Vec<bool>,
        soir: Vec<bool>,
        /// La facture de chacun de ses jours, par unite, dans l'ordre de `jours` (`ligne::JourDeLigne::facture`) ; aucune :
        /// `None`.
        factures: Vec<Option<MontantUnitaire>>,
    }
    let mut es: Vec<Journee> = Vec::new();
    for i in journees {
        let i = *i;
        let f = frais(&mut lignes[i])?;
        let cases = cases_d_une_journee();
        marquer_les_cases(f, &cases, None)?;
        let Some(taux) = f.taux else { continue };
        // Le pays fait la limite : une journee qui ne le dit pas ne se calcule pas.
        let pays = f.pays.clone().ok_or_else(|| socle::refus!("{} : choisissez le pays de la ligne « Journée à l'étranger ». Rien n'est calculé.", qui))?;
        // La quantite d'une ligne saisie est dite (`lignes_dites`), dans l'unite de sa rubrique : la journee se compte au
        // forfait (`rubriques-base.json`).
        let unites = match f.quantite {
            Some(ligne::QuantiteDeLigne::Unites(u)) => u,
            Some(_) => return Err(refus(socle::du_logiciel!("Une journée à l'étranger qui ne se compte pas au forfait."))),
            None => return Err(socle::fichiers::absent("quantite")),
        };
        if f.dates.is_empty() {
            return Err(socle::refus!("{} : cochez les jours de la ligne « Journée à l'étranger » : sa limite est celle d'un jour. Rien n'est calculé.", qui));
        }
        let jours: Vec<(Jour, DateDeLigne)> = f.dates.iter().map(|x| (x.jour(), x.clone())).collect();
        // Une par jour ; la meme part chaque jour quand la ligne en dit un autre nombre (`forfaits_et_jours`). Une ligne sans
        // jour s'est refusee.
        let unites = unites.par(NonNul::de(Jours::du_compte(socle::compte::Compte::de(jours.iter()))).ok_or_else(|| socle::fichiers::absent("dates"))?);
        // Le palier de chaque jour : celui que la ligne choisit (« Durée sur ce lieu »), sinon celui du jour.
        let paliers: Vec<Option<PalierDAffectation>> = jours.iter().map(|(_, d)| f.affectation.or(d.affectation())).collect();
        // Chaque jour dit ce que la compagnie a paye ce jour-la (maquette validee par Leandre le 02/12/2026 : une case par
        // jour ; arrete du 3 juillet 2006, art. 2 : la limite de chaque jour se reduit de ce qui est offert ce jour).
        let par_jour_coche = |k: CaseCochee| jours.iter().map(|(_, d)| f.cochee_le(k, d)).collect::<Vec<bool>>();
        let (loge, midi, soir) = (par_jour_coche(LOGE), par_jour_coche(MIDI_OFFERT), par_jour_coche(SOIR_OFFERT));
        let factures: Vec<Option<MontantUnitaire>> = jours.iter().map(|(_, d)| d.facture()).collect();
        es.push(Journee { rang: i, pays, jours, par_jour: au_prix(unites * Jours::UN, taux), unites, taux, paliers, loge, midi, soir, factures });
    }
    let mut tous_les_jours: Vec<Jour> = es.iter().flat_map(|e| e.jours.iter().map(|(j, _)| *j)).collect();
    tous_les_jours.sort();
    tous_les_jours.dedup();
    // L'ecart de chaque ligne, jour par jour.
    let mut ecarts: Vec<Vec<Montant>> = es.iter().map(|e| vec![Montant::ZERO; e.jours.len()]).collect();
    // Les lignes d'un jour qui depasse sa limite : elles appellent la facture de chaque jour.
    let mut depassent: Vec<bool> = vec![false; es.len()];
    let mut limites_du_jour: Vec<(Jour, Montant, String)> = Vec::new();
    for j in &tous_les_jours {
        let du_jour: Vec<(usize, usize)> = es.iter().enumerate().filter_map(|(k, e)| e.jours.iter().position(|(x, _)| x == j).map(|p| (k, p))).collect();
        // Un jour de `tous_les_jours` a au moins une ligne.
        let (k, p) = du_jour.first().ok_or_else(|| refus(socle::du_logiciel!("Un jour à l'étranger sans ligne.")))?;
        let lieu = &es[*k].pays;
        let indemnite = droit::missions::du_jour(lieu, j).map_err(|m| m.reformuler(|p| format!("{} : {}", qui, p)))?;
        let du_palier = match es[*k].paliers[*p] {
            Some(palier) => palier.limite_du_jour(indemnite.euros)?,
            None => indemnite.euros,
        };
        let paye = |case: fn(&Journee) -> &Vec<bool>| du_jour.iter().any(|(k, p)| case(&es[*k])[*p]);
        let gratuites = droit::missions::Gratuites { loge: paye(|e| &e.loge), repas: droit::missions::RepasOfferts::de(paye(|e| &e.midi), paye(|e| &e.soir)) };
        let limite = droit::missions::reduite(du_palier, gratuites)?;
        let total: Montant = du_jour.iter().map(|(k, _)| es[*k].par_jour).sum();
        // LES FACTURES DU JOUR MONTENT SA LIMITE JUSQU'A ELLES : la fraction excedentaire d'une allocation forfaitaire
        // s'exonere quand l'employeur justifie son utilisation (BOSS, Frais professionnels,
        // `boss-frais-professionnels-20261013.txt`, § 120, l. 195-196 ; § 270), et seulement ce que la facture justifie,
        // comme en France (`frais_au_dela`). Ce qui depasse s'impute sur les lignes du jour, dans leur ordre.
        let factures: Montant = du_jour.iter().filter_map(|(k, p)| es[*k].factures[*p].map(|f| au_prix(es[*k].unites * Jours::UN, f.min(es[*k].taux)))).sum();
        let mut reste = (total - limite.max(factures)).max(Montant::ZERO);
        for (k, _) in &du_jour {
            depassent[*k] |= reste > Montant::ZERO;
        }
        for (k, p) in du_jour.iter().copied() {
            if reste <= Montant::ZERO {
                continue;
            }
            let pris = reste.min(es[k].par_jour);
            ecarts[k][p] = pris;
            reste -= pris;
        }
        // Le lieu se dit par son nom quand la table des lieux le nomme (`droit::missions::lieux`), sinon par son code.
        let dit = match droit::missions::nom(&lieu)? {
            Some(nom) => nom,
            None => lieu.texte().to_string(),
        };
        limites_du_jour.push((*j, limite, dit));
    }
    let mut parts = Vec::new();
    for (k, e) in es.iter().enumerate() {
        // Une ligne dont un jour depasse, ou qui dit une facture, appelle la facture de chaque jour, comme une ligne de
        // frais au-dela de sa limite.
        if depassent[k] || e.factures.iter().any(Option::is_some) {
            frais(&mut lignes[e.rang])?.marques.facture = Some(aide_de_la_facture("Journée à l'étranger", "jour", Some(JUSQU_A_L_INDEMNITE.to_string()))?);
        }
        // Les jours groupes par ecart : une part soumise par groupe ; la ligne garde ce qui reste exonere, sur toute sa
        // quantite.
        let mut groupes: Vec<(Montant, Vec<DateDeLigne>)> = Vec::new();
        for ((_, x), ecart) in e.jours.iter().zip(&ecarts[k]) {
            match groupes.iter_mut().find(|(g, _)| g == ecart) {
                Some((_, v)) => v.push(x.clone()),
                None => groupes.push((*ecart, vec![x.clone()])),
            }
        }
        let soumis: Montant = ecarts[k].iter().copied().sum();
        if soumis > Montant::ZERO {
            let soumis_par_unite = NonNul::de(e.unites * Jours::du_compte(socle::compte::Compte::de(e.jours.iter()))).map(|u| soumis.par(u).dans_sa_case()).ok_or_else(|| refus(SANS_UNITES))?;
            let l = frais(&mut lignes[e.rang])?;
            l.marques.taux_saisi = Some(sans_zero(e.taux));
            l.taux = Some(sans_zero(e.taux - soumis_par_unite));
            l.marques.dans_le_brut = Some(part_dans_le_brut(soumis, e.factures.iter().any(Option::is_some)));
        }
        let mut aides: Vec<String> = Vec::new();
        for (ecart, dates) in groupes.into_iter().filter(|(g, _)| *g > Montant::ZERO) {
            let quantite = e.unites * Jours::du_compte(socle::compte::Compte::de(dates.iter()));
            let premier = dates.first().map(DateDeLigne::jour);
            let ecart_par_unite = NonNul::de(e.unites * Jours::UN).map(|u| ecart.par(u)).ok_or_else(|| refus(SANS_UNITES))?;
            parts.push(LignePaie::Composee(ligne::Composee {
                rubrique: JOURNEE_A_L_ETRANGER_AU_DELA,
                paiement: ligne::PaiementDeLigne::Unites(sans_zero(quantite), sans_zero(ecart_par_unite)),
                heures: None,
                a_son_taux: None,
                precision: None,
                libelle: None,
                dates,
            }));
            // LA LIGNE COUPEE SE DIT, dans son aide : la limite du pays, et ce qui entre dans le brut.
            if let Some((j0, lim, lieu)) = limites_du_jour.iter().find(|(j, _, _)| Some(*j) == premier) {
                aides.push(format!(
                    "{} : la limite du {} est de {} par jour ; {} par jour entrent dans le brut.",
                    lieu,
                    j0.jj_mm_aaaa(),
                    socle::texte::euros(*lim),
                    socle::texte::euros(ecart)
                ));
            }
        }
        if !aides.is_empty() {
            aides.push(que_faire("", true));
            let m = &mut frais(&mut lignes[e.rang])?.marques;
            // L'aide que la ligne disait deja vient d'abord, et garde sa reference.
            m.aide = Some(match m.aide.take() {
                Some(deja) => {
                    aides.insert(0, deja.texte().to_string());
                    deja.disant(aides.join(" "))
                }
                None => ligne::AideCitee::de(aides.join(" "), &droit::avis::textes()?.journee_a_l_etranger).into(),
            });
        }
    }
    Ok(parts)
}

/// LES LIGNES DE LA CARTE D'UN CONTRAT PAYE AU MOIS : ses frais a limite (`a_une_limite`), son abonnement de transport,
/// son forfait mobilites durables, ses avantages en nature et ses primes (`se_porte_au_mois`), et ses rappels de salaire
/// (`ligne::RappelDeSalaire`). Le reste de sa paie se compose de ses faits (`conges::lignes_du_mois`) : une autre ligne se
/// refuse comme une saisie pas finie (`a_finir`), pour sa carte seule ; la relecture d'une paie ecrite ne la refuse pas
/// (`LectureDesCartes::Relecture`).
fn frais_d_un_mois_paye(ctx: &Contexte, lignes: &[LignePaie], qui: &str) -> R<()> {
    for (i, l) in lignes.iter().enumerate() {
        // Un rappel de salaire corrige la paie d'un mois d'avant (BOSS, assiette generale, § 920) : aucun fait du mois ne
        // le dit, la carte le porte en ligne.
        if l.rappel().is_some() {
            continue;
        }
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
        if se_porte_au_mois(&r) {
            continue;
        }
        return Err(a_finir(format!(
            "{} : retirez sa ligne {} (« {} ») : un contrat payé au mois ne porte en ligne que ses frais (repas, nuitée, restauration, double \
             résidence, installation, journée à l'étranger, abonnement de transport, forfait mobilités durables), ses \
             avantages en nature, ses primes et ses rappels de salaire ; son salaire et ses congés se disent dans ses cases.",
            qui,
            i + 1,
            r.libelle
        )));
    }
    Ok(())
}

/// LES LIGNES DE LA CARTE D'UN CONTRAT D'USAGE : toutes, sauf celles d'une rubrique qu'il ne paie pas
/// (`Rubrique::hors_d_un_contrat_d_usage` : un texte le dit, ou son calcul ne sait pas la payer). Une telle ligne se
/// refuse comme une saisie pas finie (`a_finir`), pour sa carte seule ; la relecture d'une paie ecrite ne la refuse pas
/// (`LectureDesCartes::Relecture`).
fn lignes_d_un_contrat_d_usage(ctx: &Contexte, lignes: &[LignePaie], qui: &str) -> R<()> {
    use droit::catalogue::HorsDUnContratDUsage as H;
    for (i, l) in lignes.iter().enumerate() {
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
        let Some(pourquoi) = r.hors_d_un_contrat_d_usage() else { continue };
        let raison = match pourquoi {
            H::RuptureDUnCdi => "elle paie la rupture d'un CDI, qu'un contrat d'usage n'a pas",
            H::PieceDuSalarieAuMois => "le logiciel ne la pose que dans la paie d'un salarié au mois",
            H::SalaireDUnMois => {
                "le logiciel paie un contrat d'usage aux jours, heures, services ou cachets de ses lignes, pas au mois"
            }
            H::CongesPris => "le logiciel ne tient pas de compteur de congés pour un contrat d'usage",
            H::RetenueSurLeMois => {
                "un contrat d'usage n'a pas de salaire du mois d'où la retirer : un jour non travaillé ne se met pas en \
                 ligne, et un arrêt se saisit dans les imprévus du salarié"
            }
        };
        return Err(a_finir(format!("{} : retirez sa ligne {} (« {} ») : {}.", qui, i + 1, r.libelle, raison)));
    }
    Ok(())
}

/// Chaque ligne de paie saisie dit sa quantite et son taux (ou sa base et son pourcentage ; un avantage en nature, son
/// montant et son genre) : la saisie s'enregistre sans eux, en saisie, et ce refus dit ce qui manque, ligne par ligne,
/// avec le salarie (`qui`). Une paie ecrite ne le relit pas (`LectureDesCartes::Relecture`).
///
/// Une quantite (ou une base) dit combien la ligne paie : nulle, elle ne paie rien ; negative, elle retirerait ce
/// qu'elle dit payer, et ses jours partiraient en DSN sans un euro (une absence se saisit en ligne d'absence, de
/// quantite positive : c'est sa rubrique qui retire). L'une et l'autre se refusent, en disant la ligne. Seule une ligne
/// qui ne porte que des jours a venir (`planning`, sans jour de ce mois) a une quantite nulle : elle ne paie rien ce
/// mois-ci.
fn lignes_dites(ctx: &Contexte, lignes: &[LignePaie], qui: &str) -> R<()> {
    for (i, l) in lignes.iter().enumerate() {
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
        let ligne = format!("sa ligne {} (« {} »)", i + 1, r.libelle);
        // Ce que la ligne dit qu'elle paie (une quantite, une base, ou rien a compter : un montant), et son prix ; de ce
        // qu'elle compte : negatif, nul, et tel qu'une phrase le dit.
        let mesure = |q: Option<ligne::QuantiteDeLigne>| q.map(|q| (q.est_negative(), q.est_nul(), q.dit()));
        let (quantite, taux, quoi, prix) = match l {
            // Une mention dit sa quantite, et rien qui paie.
            LignePaie::Mention(x) => (Some(mesure(x.quantite)), true, "la quantité", ""),
            // Une majoration d'heures dit ses heures et son pourcentage ; son taux horaire est celui de la ligne qu'elle
            // majore (`ligne::MajorationDHeures::payee`).
            LignePaie::MajorationDHeures(x) => (Some(mesure(x.quantite)), x.taux_majoration.is_some(), "la quantité", "le pourcentage"),
            LignePaie::Unites(x) => (Some(mesure(x.quantite)), x.taux.is_some(), "la quantité", "le montant"),
            LignePaie::UnitesEtHeures(x) => (Some(mesure(x.quantite)), x.taux.is_some(), "la quantité", "le montant"),
            // L'indemnite kilometrique n'a pas de taux : le moteur en paie le bareme (`kilometres_au_bareme`).
            LignePaie::Frais(x) => (Some(mesure(x.quantite)), x.taux.is_some() || r.regle() == INDEMNITE_KILOMETRIQUE, "la quantité", "le montant"),
            // L'abonnement de transport dit son prix et la part que la compagnie en rembourse (`ligne::FormeSaisie::Abonnement`).
            LignePaie::Pourcentage(x) if r.regle() == ABONNEMENT_TRANSPORT => {
                (Some(x.base.map(|b| (b < Montant::ZERO, b.est_nul(), socle::texte::euros(b)))), x.taux_majoration.is_some(), "le prix", "la part remboursée")
            }
            LignePaie::Pourcentage(x) => (Some(x.base.map(|b| (b < Montant::ZERO, b.est_nul(), socle::texte::euros(b)))), x.taux_majoration.is_some(), "la base", "le pourcentage"),
            LignePaie::Montant(x) => (None, x.montant.is_some(), "", "le montant"),
            // Un avantage en nature dit son montant, puis son genre (S21.G00.54.001 : `droit::catalogue::code_54`).
            LignePaie::AvantageEnNature(x) if x.montant.is_none() => (None, false, "", "le montant"),
            LignePaie::AvantageEnNature(x) => (None, x.genre.is_some(), "", "le genre"),
            // Un rappel de salaire dit le mois qu'il corrige, puis son montant.
            LignePaie::Rappel(x) if x.mois_rappele.is_none() => (None, false, "", "le mois rappelé"),
            LignePaie::Rappel(x) => (None, x.montant.is_some(), "", "le montant"),
            // UNE LIGNE QUE LE MOTEUR POSE ne se saisit pas.
            LignePaie::Composee(_) | LignePaie::RetenueArret(_) | LignePaie::IndemniteJournaliere(_) | LignePaie::Maintien(_) => {
                return Err(socle::refus!("{} : {} ne se saisit pas : le moteur la pose lui-même. Retirez-la.", qui, ligne));
            }
        };
        if let Some(quantite) = quantite {
            let Some((negative, nulle, dite)) = quantite else {
                return Err(a_finir(format!("{}{}{} de {}.", qui, LIGNE_A_DIRE, quoi, ligne)));
            };
            let a_venir_seulement = l.dates().is_empty() && !l.planning().is_empty();
            if negative || (nulle && !a_venir_seulement) {
                // La ligne dit ses jours et le mois ou elle se saisit : la ligne d'un mois suivant d'un contrat a cheval
                // (`stock::Objet::vue`) porte les jours de son planning, et ses heures se disent sur la carte de ce mois.
                let jours: Vec<Jour> = l.jours();
                let (ou, carte) = match jours.first() {
                    Some(j) => (
                        format!(", {} {}", if jours.len() > 1 { "les" } else { "le" }, jours.iter().map(Jour::jj_mm_aaaa).collect::<Vec<_>>().join(", ")),
                        format!(" sur sa carte {}", socle::texte::de(&j.mois_civil().libelle(socle::mois::Graphie::Accentuee))),
                    ),
                    None => (String::new(), String::new()),
                };
                return Err(a_finir(format!(
                    "{} : {} de {}{} est {}{}{}, ou retirez la ligne (×).",
                    qui,
                    quoi,
                    ligne.trim_end_matches(')'),
                    if ou.is_empty() { ")".to_string() } else { format!("{})", ou) },
                    dite,
                    QUANTITE_SANS_COMPTE,
                    carte
                )));
            }
        }
        if !taux {
            return Err(a_finir(format!("{}{}{} de {}.", qui, LIGNE_A_DIRE, prix, ligne)));
        }
    }
    match duree::plus_d_une_journee(ctx, lignes, qui)? {
        Some(phrase) => Err(a_finir(phrase)),
        None => Ok(()),
    }
}

/// UN RAPPEL DE SALAIRE CORRIGE UNE PAIE ANTERIEURE (`ligne::RappelDeSalaire`) : « un rappel de salaire ou [un élément
/// qui] vise à corriger une erreur sur une paie antérieure » (BOSS, assiette generale, § 920,
/// atelier/reference/sources/boss/boss-assiette-generale-20260801.txt l. 1229). Le mois qu'il dit vient donc avant celui
/// ou il est verse (`mois`) ; sinon la ligne se refuse, en le disant.
fn rappels_d_un_mois_anterieur(ctx: &Contexte, lignes: &[LignePaie], mois: Mois, qui: &str) -> R<()> {
    for (i, l) in lignes.iter().enumerate() {
        let Some(ligne::RappelDeSalaire { mois_rappele: Some(ligne::MoisRappele { mois: m, .. }), .. }) = l.rappel() else { continue };
        if *m >= mois {
            let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
            return Err(a_finir(format!(
                "{} : le mois rappelé de sa ligne {} (« {} ») est {} : un rappel corrige la paie d'un mois d'avant {}. \
                 Choisissez-en un dans la liste.",
                qui,
                i + 1,
                r.libelle,
                m.libelle(socle::mois::Graphie::Accentuee),
                mois.libelle(socle::mois::Graphie::Accentuee)
            )));
        }
    }
    Ok(())
}

/// LES LIGNES QUE LE CALCUL D'UN MOIS PAIE : celles de sa carte, sans ses rappels de salaire, et avec les rappels qui le
/// corrigent quand le calcul des cotisations d'un rappel les pose (`saisie::Carte::rappels_recus`). Un rappel « est
/// rattaché à la période d'emploi à laquelle elle se rapporte » et y prend « les taux et plafonds » (guide Urssaf des
/// regularisations v5.2, § 3.1, `atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt`
/// l. 633-635 et 651-654) : ses cotisations ne sont pas celles du mois ou il est verse, et la paie de ce mois le porte
/// a part (`rappel::RappelCotise`, `etats::rappels_verses`). Les rappels de la carte sont retires apres que chaque ligne
/// a pris son rang (`ligne::Marques::rang`) : le rang d'une ligne reste celui de la carte.
fn lignes_du_calcul(lignes: Option<Vec<LignePaie>>, recus: Option<&[LignePaie]>) -> Option<Vec<LignePaie>> {
    match (lignes, recus) {
        (Some(l), r) => Some(l.into_iter().filter(|x| x.rappel().is_none()).chain(r.into_iter().flatten().cloned()).collect()),
        (None, r) => r.map(<[LignePaie]>::to_vec),
    }
}

/// Ce refus de `engagements` dit-il une saisie pas encore finie (`a_finir`) ? Sa classe le dit.
pub fn saisie_incomplete(e: &Echec) -> bool {
    e.classe == Some(socle::echec::Classe::SaisieIncomplete)
}

/// REGLE 1 : une ligne dont la rubrique demande ses heures (`heures` dans sa `saisie`, aucun forfait --
/// `Rubrique::heures_a_saisir` : le service de repetition, la journee, la semaine, le mois, l'absence a la journee)
/// les dit, sinon l'engagement se refuse. Sans elles, la ligne paierait et declarerait zero heure en DSN, en AEM, aux
/// Conges Spectacles et a l'assurance chomage, sans un mot : `Rubrique::heures` n'a rien d'autre a compter. Une ligne
/// de quantite nulle ne paie rien et ne compte rien : elle n'a pas d'heures a dire.
fn heures_dites(ctx: &Contexte, eng: &Engagement, qui: &str) -> R<()> {
    for (i, l) in eng.lignes.iter().enumerate() {
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
        if !r.heures_a_saisir() {
            continue;
        }
        let quantite = l.quantite(r.unite).ok_or_else(|| socle::fichiers::absent("quantite"))?;
        if quantite.est_nul() || l.heures().is_some_and(|h| !h.est_nul()) {
            continue;
        }
        // Ou se dit la case : le jour du « Détail » qui n'a pas ses heures, sur une ligne qui les dit jour par jour
        // (`ligne::JourDeLigne::heures`) ; sinon la tete du « Détail » (une semaine, un mois, une ligne sans jour) : la
        // place que la route leur donne (`LignePaie::heures_au_detail`).
        let par_jour = l.heures_au_detail(r.unite, eng.mois) == Some(true);
        let ou = match l.dates().iter().find(|d| d.heures().is_none_or(|h| h.est_nul())) {
            Some(d) if par_jour => format!("le {}, dans le Détail", d.jour().en_bref()),
            _ if par_jour => "dans le Détail".to_string(),
            _ => "en tête du Détail".to_string(),
        };
        return Err(a_finir(format!(
            "{}{}ses heures par {} {} de sa ligne {} (« {} »).\nCette rubrique n'a pas de forfait d'heures, comme le \
             cachet en a un : ses heures sont un fait, que la DSN, l'AEM, les Congés Spectacles et l'assurance chômage \
             comptent, et le logiciel ne les devine pas.",
            qui,
            LIGNE_A_DIRE,
            r.unite,
            ou,
            i + 1,
            r.libelle
        )));
    }
    Ok(())
}

/// LES LIGNES DE FRAIS DONT LE NOMBRE N'EST PAS CELUI DE LEURS JOURS COCHES, quand chaque jour en compte un
/// (`ligne::QuantiteDeLigne::compte_ses_jours`) : la paie `p` les paie comme la carte les dit, et le dit, avec le texte de sa limite.
fn forfaits_et_jours(ctx: &Contexte, p: &calcul::Paie) -> R<Vec<Avis>> {
    let mut dits = Vec::new();
    let textes = droit::avis::textes()?;
    for l in &p.engagement.lignes {
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
        let regle = r.regle();
        let sa_limite = match () {
            _ if regle == JOURNEE_A_L_ETRANGER => &textes.journee_a_l_etranger,
            _ if regle == DOUBLE_RESIDENCE => &textes.double_residence_au_logement,
            _ if regle == INSTALLATION => &textes.installation_en_mobilite,
            _ => &textes.un_forfait_par_jour,
        };
        let (Some(false), Some(q)) = (l.autant_que_de_jours(&r)?, l.quantite(r.unite)) else { continue };
        let coches = l.dates().len();
        let jours = if coches > 1 { "jours cochés" } else { "jour coché" };
        dits.push(Avis::avertir(dit!("{} pour {} {}. Cochez chaque jour, ou corrigez le nombre.", ligne::Mention::dite(&r.libelle, q), coches, jours), sa_limite));
    }
    Ok(dits)
}

/// LE FORFAIT MOBILITES DURABLES QUE L'ABONNEMENT DE LA PAIE `p` FAIT REPRENDRE (`forfait_mobilites_au_dela`) : verse les mois
/// d'avant, il depasse la limite de l'annee, et devient du salaire.
fn forfait_mobilites_repris(ctx: &Contexte, p: &calcul::Paie) -> R<Option<Avis>> {
    let regles = ctx.lu.regles()?;
    let repris: Montant = p.engagement.lignes.iter().filter(|l| regles.de(l.rubrique()) == FORFAIT_MOBILITES).filter_map(LignePaie::montant_dit).filter(|m| *m < Montant::ZERO).map(|m| Montant::ZERO - m).sum();
    if repris.est_nul() {
        return Ok(None);
    }
    let bar = ctx.bareme(&p.engagement.mois.premier_jour())?;
    Ok(Some(
        Avis::info(dit!("Avec cet abonnement, {} de forfait mobilités déjà versés cette année deviennent du salaire.", socle::texte::euros(repris)), &bar.forfait_mobilites_durables.source)
            .en_detail(detail!("Ce que vous avez versé ne change pas : cette part passe la limite de l'année, et elle cotise.")),
    ))
}

/// UNE LIGNE RESERVEE A UN AUTRE STATUT (`Rubrique::reservee_au_statut` : le service et le cachet, unites de paie des seuls
/// artistes, que l'annexe 10 compte et que l'annexe 8, elle, compte en heures) : la paie `p` la paie comme la carte le dit,
/// et dit comment payer ce salarie ; aucune, `None`.
fn unites_d_un_autre_statut(ctx: &Contexte, p: &calcul::Paie) -> R<Option<Avis>> {
    for (i, l) in p.engagement.lignes.iter().enumerate() {
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
        let Some(voulu) = r.reservee_au_statut() else { continue };
        if crate::calcul::statut_de(&p.salarie)? != voulu {
            // Les heures d'un service se lisent sur lui ; celles d'un cachet sont celles du travail fait.
            let combien = if r.unite == droit::catalogue::Unite::Service { " (celles du service)" } else { "" };
            return Ok(Some(
                Avis::avertir(dit!("La ligne {} paie un technicien au {}, comme un artiste : payez-le en heures.", i + 1, r.unite), &droit::avis::textes()?.heures_d_un_technicien)
                    .en_detail(detail!("Sa ligne est « {} ». Une ligne « Heure de travail », ses heures pour quantité{}, le paie à l'heure.", r.libelle, combien)),
            ));
        }
    }
    Ok(None)
}

// ------------------------------------------- le contrat qui deborde du mois

/// LE CONTRAT `contrat` A-T-IL FINI AVANT LE `mois` : sa fin, dite, tombe avant le premier jour du mois. Le seul a le
/// dire, pour l'engagement (`Engagement::fini_avant_son_mois`) comme pour sa paie ecrite
/// (`PaieEcrite::dernier_jour_travaille`).
pub fn contrat_fini_avant(contrat: &PeriodeOuverte, mois: Mois) -> bool {
    contrat.fin().is_some_and(|f| f < mois.premier_jour())
}

/// LE CONTRAT `contrat` BORNE AU `mois` : la periode de paie ; refus, nommant `qui`, d'un contrat qui ne touche pas le mois.
pub fn contrat_dans_le_mois(contrat: &PeriodeOuverte, mois: Mois, qui: &str) -> R<Periode> {
    contrat
        .croise(&Periode::du_mois(mois))
        .ok_or_else(|| socle::refus!("{} : le contrat du {} ne touche pas {}.", qui, contrat.debut().jj_mm_aaaa(), mois))
}

/// Le debut de l'engagement ecrit `e`, comme `Engagement` le deduirait : `debut` s'il le dit, sinon son premier jour
/// joue (`Carte::debut_lu`).
pub fn debut_brut(e: &stock::Ecrit) -> Option<Jour> {
    e.saisie.carte.debut_lu()
}

/// Le debut dit, sinon le premier jour joue des lignes ; `None` quand ni l'un ni l'autre n'est dit (une carte neuve).
pub(crate) fn debut_de(dit: Option<Jour>, lignes: &[LignePaie]) -> Option<Jour> {
    dit.or_else(|| jours_des_lignes(lignes, false).iter().map(DateDeLigne::jour).min())
}

/// LA FICHE DU SALARIE de cle `cle`, par sa cle exacte : celle que la carte et l'engagement portent. Le calcul ne cherche
/// jamais un salarie par un nom (c'est l'affaire des portes : `Contexte::cle_du_salarie`) ; une cle sans fiche se refuse
/// en la nommant.
pub(crate) fn fiche_du_salarie(ctx: &Contexte, cle: &IdSalarie) -> R<droit::fiche::FicheSalarie> {
    ctx.fiche_de(cle)
}

/// LA FICHE DU SPECTACLE de cle `cle`, par sa cle exacte (`fiche_du_salarie`) ; une cle sans fiche se refuse en la nommant.
pub fn fiche_du_spectacle(ctx: &Contexte, cle: &IdSpectacle) -> R<droit::fiche::Spectacle> {
    let champs = ctx.spectacles.get(cle).ok_or_else(|| match ctx.lu.spectacles.illisibles.contains_key(cle.as_str()) {
        true => socle::echec::erreur(socle::echec::Classe::Manque, droit::fiche::fiche_illisible_dite(droit::fiche::NomDeFiche::Spectacle, cle.as_str())),
        false => socle::refus!("Spectacle inconnu : {}.", socle::fichiers::repr(cle)),
    })?;
    Ok(droit::fiche::Spectacle { cle: cle.clone(), champs: champs.clone() })
}

/// Le salarie d'une fiche, tel que l'ecran le nomme (`socle::texte::salarie_nomme`).
pub(crate) fn qui_de(fiche: &droit::fiche::FicheSalarie) -> R<String> {
    use droit::fiche::QuiSeRemplit as _;
    fiche.nomme().ok_or_else(|| fiche.a_remplir(droit::fiche::CaseSalarie::Nom).manque())
}

/// LE CONTRAT DE CET ENGAGEMENT SE FAIT-IL SIGNER PAR LE LOGICIEL ? Oui quand sa nature a un contrat ecrit (`contrat_ecrit`
/// de `contrats-base.json` : le CDD « est etabli par ecrit », L1242-12 ; tout salarie recoit l'ecrit de L1221-5-1) et
/// qu'il n'a pas ete signe ailleurs (`signe_ailleurs`).
pub fn contrat_a_signer(lu: &droit::contexte::LuDeLaCompagnie, eng: &Engagement) -> R<bool> {
    Ok(eng.nat()?.modele_contrat().is_some() && !signe_ailleurs(lu, eng)?)
}

/// LE CONTRAT ECRIT DE CET ENGAGEMENT A-T-IL ETE SIGNE HORS DU LOGICIEL ? Un contrat repris d'un ancien logiciel -- celui
/// d'un permanent, ou le contrat d'usage qui continue ici un contrat importe -- a ete signe la-bas
/// (`importe::vient_d_un_ancien_logiciel`) ; un contrat commence avant le logiciel (`Stock::commence_avant_le_logiciel`),
/// avant ; un CDI qui commence par un apprentissage ou une professionnalisation, sur son formulaire Cerfa
/// (`atelier/reference/sources/apprentissage-et-stages/urssaf-embaucher-en-contrat-d-apprentissage-20260703.txt`). Il ne se refait pas signer ici ; un terme qui change s'y dit par un avenant (code du travail R. 1221-40 : « un
/// document indiquant ces modifications », `atelier/reference/sources/code-du-travail/xml/R1221-40.xml`), qui ne connait
/// pas son texte et dit en clair ce qui change (`documents::avenant::changements_en_clair`).
pub fn signe_ailleurs(lu: &droit::contexte::LuDeLaCompagnie, eng: &Engagement) -> R<bool> {
    signe_ailleurs_de(lu, &*eng.nat()?, &eng.salarie, eng.contrat().debut(), eng.numero.as_ref(), eng.mois, eng.alternance_finie_le().is_some())
}

/// `signe_ailleurs`, de ce que l'engagement dit : sa nature, son salarie, son debut, son numero, et le mois d'ou on le
/// regarde ; `sur_un_cerfa` : il commence par une alternance.
pub fn signe_ailleurs_de(lu: &droit::contexte::LuDeLaCompagnie, nat: &Nature, salarie: &IdSalarie, debut: Jour, numero: Option<&numeros::NumeroContrat>, mois: Mois, sur_un_cerfa: bool) -> R<bool> {
    if sur_un_cerfa {
        return Ok(true);
    }
    if nat.modele_contrat().is_none() {
        return Ok(false);
    }
    Ok(stock::Stock::du_dossier(&lu.racine, &lu.catalogues)?.commence_avant_le_logiciel(debut, mois) || importe::vient_d_un_ancien_logiciel(lu, salarie, debut, numero)?)
}


// ------------------------------------------------------------------ charger

/// Une saisie chargee : le mois et ses paies calculees.
pub struct Saisie {
    pub mois: Mois,
    pub paies: Vec<crate::calcul::Paie>,
}

/// La saisie de `mois` telle que l'ecran la montre (`Stock::vue_du_mois`) ; refus quand aucun engagement ne le touche.
pub fn vue_requise(lu: &droit::contexte::LuDeLaCompagnie, mois: Mois) -> R<saisie::VueDuMois> {
    stock::Stock::du_dossier(&lu.racine, &lu.catalogues)?.vue_du_mois(mois)?.ok_or_else(|| socle::echec::cle(socle::mots!("Aucun engagement ne touche le mois {}.", mois), stock::DOSSIER.texte()))
}

/// Les engagements de la saisie `data` lus et ses paies calculees, sans numeroter les contrats ; les minima et le SMIC
/// y portent leurs avertissements. La validation (`etats`) et la saisie (`paies_de_la_saisie`) passent par lui, et la comparaison
/// d'une paie importee (`ecarts::refaire`) ; `lecture` : qui lit les cartes (`LectureDesCartes`). `relues` : au rang d'une
/// carte validee, sa paie ecrite deja relue, qui ne se recalcule pas : elle entre telle quelle dans le calcul des cartes
/// qui la suivent, et rien ne s'y ajoute ; vide, chaque carte se calcule.
pub(crate) fn charger_donnees(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &saisie::VueDuMois, lecture: LectureDesCartes<'_>, relues: &[Option<calcul::Paie>]) -> R<Saisie> {
    let _posee = socle::pile::question("le chargement d'un mois", format!("{} {:?} {:?}", data.mois, data.engagements.iter().map(|c| c.place).collect::<Vec<_>>(), compagnie.validation().place()))?;
    let relue = |i: usize| relues.get(i).and_then(Option::as_ref);
    // Un engagement en saisie se calcule comme sa validation le calculera : ses propres mois d'avant comptent, pour le
    // calcul de sa carte seule (`etats::CommeLeurValidation`, ici et dans `engagements`).
    let mois = data.mois;
    let en_saisie = crate::etats::CommeLeurValidation::calculer(ctx, compagnie, data)?;
    let lignes: LignesPermanent = &crate::conges::lignes_du_mois;
    let (engs, dits) = engagements(ctx, compagnie, data, &en_saisie, lignes, lecture)?;
    // Chaque paie compte les paies des cartes valides qui la precedent dans le mois (`calcul::calculer_apres` : le
    // plafond, la deduction forfaitaire, la retraite de l'annee) ; une carte en saisie n'y entre pas pour une autre, comme
    // `engagements` le dit. Ce que ses mois d'avant lui apportent, elle le recoit dans son panier (`variables::panier_de_l_annee`), rempli
    // sous la validation de sa carte (`etats::CommeLeurValidation::pour_la_carte`) : ce sont ceux que sa validation calculera.
    let mut paies = Vec::new();
    let mut valides: Vec<crate::calcul::Paie> = Vec::new();
    let mut de_l_annee: Vec<Vec<Avis>> = Vec::new();
    for (i, (e, carte)) in engs.iter().zip(&data.engagements).enumerate() {
        let p = match relue(i) {
            Some(p) => {
                de_l_annee.push(Vec::new());
                p.clone()
            }
            None => {
                let de_la_carte = en_saisie.pour_la_carte(compagnie, carte)?;
                let panier = crate::variables::panier_de_l_annee(ctx, &de_la_carte, &e.salarie, mois).apres(&valides).en_refaisant(carte.importe.is_some());
                let p = crate::calcul::calculer_apres(ctx, e, &panier)?;
                // Ce que l'ancien logiciel a paye est un fait (`a_verifier`).
                de_l_annee.push(match carte.importe {
                    None => {
                        let hors_du_plafond = crate::calcul::mois_hors_du_plafond_de_l_annee(ctx, &p, &panier)?;
                        hors_du_plafond.into_iter().chain(crate::conges::cumuls_repris_sans_effet(ctx, &panier, mois)?).collect()
                    }
                    Some(_) => Vec::new(),
                });
                p
            }
        };
        if carte.valide.is_some() {
            valides.push(p.clone());
        }
        paies.push(p);
    }
    // Ce que la deduction des lignes d'un permanent a eu a dire, ses suspensions (bloc 65), tirees du magasin des
    // imprevus pour le contrat de chaque paie, et les jours payes pendant un imprevu (`imprevus`).
    let jours_payes = crate::imprevus::avertir_les_jours_payes(ctx, compagnie, data)?;
    for (i, ((p, dit), payes)) in paies.iter_mut().zip(dits).zip(jours_payes).enumerate() {
        if relue(i).is_some() {
            continue;
        }
        let suspensions = crate::imprevus::suspensions_du_mois(ctx, compagnie, p, mois)?;
        let p = p.ecrire();
        p.avertissements.extend(dit);
        p.avertissements.extend(payes);
        p.engagement.suspensions = suspensions;
    }
    // Les minima conventionnels, puis le SMIC : des avertissements, jamais un refus. Leurs paliers comptent les
    // representations du salarie dans le mois, sur ses cartes validees et la carte de la paie, comme sa validation, et
    // les heures par semaine du contrat de cette carte (`minima::compte_du_salarie`).
    for (i, ((p, carte), dit)) in paies.iter_mut().zip(&data.engagements).zip(de_l_annee).enumerate() {
        if relue(i).is_some() {
            continue;
        }
        let compte = crate::minima::compte_du_salarie(&ctx.lu.regles()?, data, &p.salarie.id, crate::minima::CarteDuCompte::Ecrite(carte))?;
        p.ecrire().compte_du_mois = Some(compte);
        let mut avis = crate::minima::avertissements(ctx, p)?;
        avis.extend(crate::minima::sous_le_smic(ctx, p)?);
        avis.extend(crate::minima::jours_chomes_de_droit_travailles(ctx, p)?);
        avis.extend(crate::calcul::net_negatif(ctx, p)?);
        avis.extend(a_verifier(ctx, carte, p)?);
        if carte.importe.is_none() && p.declaree_a_la_caisse_des_conges()? {
            avis.extend(crate::imprevus::salaire_perdu(ctx, compagnie, carte, mois)?.avis);
        }
        avis.extend(dit);
        p.ecrire().avertissements.extend(avis);
    }
    // Une carte ecrite avant, dont la cle gardee dit non cadre un metier habituellement cadre (`saisie::Carte.cadre`) : on
    // le dit.
    let tous = &data.engagements;
    for (i, (p, e)) in paies.iter_mut().zip(tous).enumerate() {
        if relue(i).is_some() {
            continue;
        }
        let m = match (&e.metier, e.cadre) {
            (Some(metier), Some(false)) => Some((metier, metier.metier_tel_que_choisi(e.metier_cree.as_ref(), &ctx.lu)?)),
            _ => None,
        };
        let habituellement_cadre = match &m {
            Some((_, m)) => {
                let idcc = ctx.entreprise.idcc.dite().map(|i| crate::minima::idcc_du_contrat(i, p.spectacle.as_ref(), &p.salarie, Some(m))).transpose()?;
                m.cadre_par_defaut(idcc.as_ref(), e.niveau.as_ref())? == Some(true)
            }
            None => false,
        };
        if let Some((metier, m)) = m.filter(|_| habituellement_cadre) {
            // Le metier se nomme par son libelle, ou par son code quand il n'en a pas.
            let libelle = match Some(m.libelle()).filter(|l| !l.is_empty()) {
                Some(l) => l,
                None => metier.to_string(),
            };
            let avis = Avis::avertir(dit!("{} est habituellement cadre, et cette carte le dit non cadre : vérifiez.", libelle), &droit::avis::textes()?.cadre_ou_non_cadre)
                .en_detail(detail!("Si c'est voulu, rien à faire. Sinon, choisissez un autre métier, ou créez-en un dans {}.", droit::page!(Metiers)));
            p.ecrire().avertissements.push(avis);
        }
        // Un technicien que la liste de l'annexe 8 de la convention ne nomme pas (CDD ou CDDU) : on dit ce qui en suit
        // (`caisse_conges::hors_de_l_annexe8`, `cddu_hors_des_annexes`).
        // L'AER Cinema Spectacle suit le contrat d'intermittent (`documents::aer::due`, `caisse_conges::intermittent`) :
        // un CDDU l'a, le CDD de droit commun de ce technicien non.
        // Sans convention dite, la liste ne se lit pas : l'avis ne se dit pas, et c'est le calcul de la paie qui en a
        // besoin qui le refuse (`caisse_conges::cddu_hors_des_annexes`, `intermittent`), pas le chargement du mois.
        let nat = p.engagement.nat()?;
        let hors_liste = match p.salarie.idcc_de_l_employeur {
            Some(_) => droit::caisse_conges::hors_de_l_annexe8(&nat, &p.salarie, &p.engagement.periode_payee()?.fin())?,
            None => None,
        };
        if let Some((metier, idcc)) = hors_liste {
            let avis = droit::caisse_conges::avis_hors_de_l_annexe8(&nat, &metier, &idcc)?;
            p.ecrire().avertissements.push(avis);
        }
        // Un metier du catalogue que la nomenclature de France Travail ne nomme pas se declare sous le code le plus
        // proche : la carte le dit, en gris, avec la phrase du catalogue (`emplois::CodeVoisin`), et ou le changer (un
        // metier copie a le sien, `emplois::MetierCree::code_declare`).
        if let Some(m) = e.metier_lu(&ctx.lu)? {
            if let Some(v) = m.code_voisin() {
                let avis = Avis::info(dit!("Son métier se déclare sous le code {}, le plus proche.", v.code), &droit::avis::textes()?.code_emploi_du_spectacle);
                p.ecrire().avertissements.push(avis.en_detail(detail!("{} Pour en déclarer un autre, copiez ce métier dans {} et donnez-lui le sien.", v.dit, droit::page!(Metiers))));
            }
        }
        if let Some(avis) = deja_engage(data, e)? {
            p.ecrire().avertissements.push(avis);
        }
        // Un jour, une semaine ou douze semaines au-dela de la duree maximale du travail, toutes les cartes du salarie
        // comprises : on le dit, l'employeur en repond.
        let longs = duree::au_dela_des_maximums(ctx, compagnie, data, e, &p.salarie.id)?;
        p.ecrire().avertissements.extend(longs);
    }
    Ok(Saisie { mois, paies })
}

/// LE MEME ENGAGEMENT SAISI DEUX FOIS SE DIT : une autre carte validee du mois engage le meme salarie, pour le meme
/// spectacle, sous le meme metier, un meme jour. Deux engagements ce jour-la peuvent etre voulus : la carte le dit, et ne
/// refuse rien.
pub fn deja_engage(vue: &saisie::VueDuMois, carte: &saisie::Carte) -> R<Option<Avis>> {
    let jours = |c: &saisie::Carte| c.lignes().iter().flat_map(|l| l.dates().iter().map(|d| d.jour())).collect::<std::collections::BTreeSet<_>>();
    let siens = jours(carte);
    let autre = vue.engagements.iter().filter(|c| !std::ptr::eq(*c, carte) && c.est_validee());
    let communs = autre
        .filter(|c| c.salarie == carte.salarie && c.spectacle.is_some() && c.spectacle == carte.spectacle && c.metier == carte.metier)
        .find_map(|c| Some((c, jours(c).intersection(&siens).copied().collect::<Vec<_>>())).filter(|(_, j)| !j.is_empty()));
    let Some(communs) = communs else { return Ok(None) };
    // Les premiers jours suffisent a le reconnaitre.
    const JOURS_DITS: usize = 5;
    let dits = communs.1.iter().take(JOURS_DITS).map(|j| j.jj_mm()).collect::<Vec<_>>().join(", le ");
    let suite = match communs.1.len().saturating_sub(JOURS_DITS) {
        0 => String::new(),
        1 => " et un autre jour".to_string(),
        n => format!(" et {} autres jours", n),
    };
    Ok(Some(
        Avis::avertir(dit!("Déjà un engagement pour ce spectacle le {}{} : si c'est le même, supprimez l'un des deux.", dits, suite), &droit::avis::textes()?.un_contrat_un_numero)
            .en_detail(detail!("L'autre est le contrat{}.", crate::numeros::numero_dit(communs.0.numero.as_ref(), " n° ", "", " validé"))),
    ))
}

// ------------------------------------------------------------------ le calcul d'une saisie

/// LE CALCUL D'UNE SAISIE : les paies de la saisie `data` (un formulaire, enregistre ou non) telles que
/// la validation les calculera, avec leurs avertissements (minima, SMIC), et chacune son
/// prelevement a la source (`etats::prelevement`). Rien ne s'ecrit et rien ne part d'elles : un document ne lit que les
/// paies ecrites d'un engagement valide (`etats`), sauf le bulletin modele, qui imprime celles-ci. `relues` : au rang
/// d'une carte validee, sa paie ecrite deja relue, qui ne se recalcule pas (`charger_donnees`) ; vide, chaque carte se
/// calcule.
#[cfg(feature = "saisie")]
pub fn paies_de_la_saisie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &saisie::VueDuMois, relues: &[Option<calcul::Paie>]) -> R<Saisie> {
    let data = &compagnie.avec_les_paies_ecrites(data)?;
    let mut s = charger_donnees(ctx, compagnie, data, LectureDesCartes::Saisie, relues)?;
    let relue = |i: usize| relues.get(i).is_some_and(Option::is_some);
    // LES RAPPELS DE SALAIRE D'UNE CARTE se calculent comme la validation les calculera (`etats::rappels_verses`) : la
    // paie montree est celle qui s'ecrira, son prelevement compris. Seule une carte qui porte un rappel les lit.
    let objets = match data.engagements.iter().any(|c| c.lignes().iter().any(|l| l.rappel().is_some())) {
        true => compagnie.du_mois(data.mois)?,
        false => Vec::new(),
    };
    // Une paie par carte (`charger_donnees`) : autrement, le rappel d'une carte irait a la paie d'une autre.
    if s.paies.len() != data.engagements.len() {
        return Err(socle::echec::erreur(
            socle::echec::Classe::DefautDuLogiciel,
            socle::du_logiciel!("Le calcul du mois ne rend pas une paie par carte ; les rappels de salaire ne se placent pas."),
        ));
    }
    for (i, (p, carte)) in s.paies.iter_mut().zip(&data.engagements).enumerate() {
        if relue(i) || !carte.lignes().iter().any(|l| l.rappel().is_some()) {
            continue;
        }
        // Une carte que le mois n'a pas encore ecrite n'a pas d'engagement : ses rappels sont ceux d'un autre contrat,
        // qu'ils nomment (`etats::rappels_des_lignes`, sans porteur), ou ils se refusent en le disant.
        p.ecrire().rappels = match objets.iter().find(|o| Some(o.place) == carte.place) {
            Some(o) => etats::rappels_verses(ctx, compagnie, o, data.mois, carte)?,
            None => {
                let salarie = carte.salarie.clone().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))?;
                etats::rappels_des_lignes(ctx, compagnie, None, &salarie, data.mois, carte.lignes())?
            }
        };
    }
    // La retenue d'un salarie domicilie hors de France compte les paies de son salarie qui precedent (`etats::prelevement`).
    for i in 0..s.paies.len() {
        if relue(i) {
            continue;
        }
        let (avant, apres) = s.paies.split_at_mut(i);
        let pas = etats::prelevement(ctx, &apres[0], avant)?;
        let trop = trop_percu::au_dela(ctx, &apres[0], pas.as_ref())?;
        let p = apres[0].ecrire();
        p.avertissements.extend(trop);
        p.pas = pas;
    }
    Ok(s)
}

/// Les engagements de la saisie `data`, lus tels que l'ecran les montre (les lignes d'un permanent deduites de ses
/// conges et de sa fin de contrat), sans paie.
pub fn engagements_de_la_saisie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &saisie::VueDuMois) -> R<Vec<Engagement>> {
    Ok(engagements(ctx, compagnie, data, &etats::CommeLeurValidation::aucun(), &conges::lignes_du_mois, LectureDesCartes::Saisie)?.0)
}

/// Le refus que donne la lecture de la saisie `data` quand elle est encore incomplete (`saisie_incomplete`), lignes
/// d'un permanent mises a part ; `None` si elle se lit, ou si elle refuse pour une autre raison.
pub fn refus_de_saisie_incomplete(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &saisie::VueDuMois) -> Option<Echec> {
    let vide: LignesPermanent = &|_, _, _, _| Ok(conges::LignesDUnMois::vide());
    match engagements(ctx, compagnie, data, &etats::CommeLeurValidation::aucun(), vide, LectureDesCartes::Saisie) {
        Err(m) if saisie_incomplete(&m) => Some(m),
        _ => None,
    }
}

/// UNE EMBAUCHE : un engagement et la fiche du salarie telle que sa paie la lit (`calcul::fiche_de_l_engagement`),
/// sans paie ; les montants de la `Paie` rendue sont a zero. C'est ce que la DPAE declare et ce que lit un signalement.
pub fn embauche(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, eng: &Engagement) -> R<calcul::Paie> {
    let nat = eng.nat()?;
    let sal = calcul::fiche_de_l_engagement(ctx, &compagnie.imprevus_lus(ctx.fiche_de(&eng.salarie).map(|f| f.id)), compagnie.premier_engagement(&eng.salarie), eng)?;
    let spec = if nat.mensuelle() {
        None
    } else {
        Some(fiche_du_spectacle(ctx, eng.spectacle.as_ref().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Spectacle))?)?)
    };
    let tp = calcul::plafond_temps_partiel(&ctx.entreprise, eng, &sal)?;
    Ok(calcul::Paie::nouveau(eng.clone(), sal, spec, Montant::ZERO, Montant::ZERO, Montant::ZERO, Montant::ZERO, Montant::ZERO, Par::zero(), Heures::ZERO, tp))
}

/// LA SAISIE LUE SANS PAIE (l'ecran, le panneau, les DPAE a faire) : l'embauche de chaque engagement de la saisie `data`
/// (`embauche`), dans l'ordre de l'ecran ; et les lignes de remuneration de chaque engagement paye au cachet telles que
/// le calcul les comprend (elles ne dependent que de l'engagement). Rien ne se calcule au-dela.
#[cfg(feature = "saisie")]
pub fn lue_sans_paie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &saisie::VueDuMois) -> R<Vec<calcul::Paie>> {
    // Les lignes d'un permanent en saisie se deduisent de ses mois d'avant tels que sa validation les calculera, comme
    // dans sa paie (`charger_donnees`).
    let en_saisie = crate::etats::CommeLeurValidation::calculer(ctx, compagnie, data)?;
    let mut paies = Vec::new();
    for e in &engagements(ctx, compagnie, data, &en_saisie, &conges::lignes_du_mois, LectureDesCartes::Saisie)?.0 {
        paies.push(embauche(ctx, compagnie, e)?);
    }
    for p in paies.iter_mut() {
        let p = p.ecrire();
        if !p.engagement.nat()?.mensuelle() {
            // Une indemnite kilometrique qui ne se calcule pas n'a pas de montant : ce qui lui manque se dit.
            if let Some(manque) = &p.engagement.kilometres_a_dire {
                return Err(manque.clone());
            }
            p.remuneration = calcul::lignes_brut(&p.engagement, ctx)?;
        }
    }
    Ok(paies)
}

/// Le preavis de l'engagement `e` (sa saisie), pour la periode de son contrat et un motif de rupture : la loi (L1234-1)
/// et la convention, et laquelle s'applique (`solde::duree_du_preavis`), a l'anciennete du contrat et a l'age du salarie
/// (`solde::age`).
#[cfg(feature = "saisie")]
pub fn preavis(ctx: &Contexte, e: &saisie::Carte, contrat: &Periode, motif: Option<MotifDeRupture>) -> R<solde::PreavisCompte> {
    let emploi = emploi_de_la_carte(ctx, e, &salarie_nomme(ctx, e.salarie.as_ref()))?;
    solde::duree_du_preavis(ctx, e, &emploi, contrat, motif, solde::age(ctx, e)?)
}

/// LES LIGNES `presentes` SONT-ELLES CELLES DE `partie` ARRETEES A LA `fin` (AAAA-MM-JJ) d'un contrat rompu
/// (`convenu::coupes_par_la_rupture`) : une ligne garde ses jours et son planning jusqu'a la fin
/// (`carte::Changements::appliquer` retire le planning d'apres), celle qui n'en a plus disparait, et la quantite d'une
/// ligne coupee ne croit pas.
pub(crate) fn lignes_coupees_a_la_fin(partie: &[LignePaie], presentes: &[LignePaie], fin: Jour) -> bool {
    let mut attendues: Vec<(LignePaie, bool)> = Vec::new();
    for l in partie {
        let gardes: Vec<DateDeLigne> = l.dates().iter().filter(|j| j.jour() <= fin).cloned().collect();
        let planning: Vec<DateDeLigne> = l.planning().iter().filter(|j| j.jour() <= fin).cloned().collect();
        let avait = !l.dates().is_empty() || !l.planning().is_empty();
        if avait && gardes.is_empty() && planning.is_empty() {
            continue;
        }
        let coupee = gardes.len() != l.dates().len() || planning.len() != l.planning().len();
        attendues.push((l.avec_les_jours(gardes, planning), coupee));
    }
    presentes.len() == attendues.len()
        && presentes.iter().zip(&attendues).all(|(p, (a, coupee))| if *coupee { sur_ses_jours(p) == sur_ses_jours(a) && pas_plus(quantite_datee(p), quantite_datee(a)) } else { p == a })
}

/// UNE LIGNE COUPEE, TELLE QU'ELLE SE COMPARE SUR SES JOURS GARDES : sans sa quantite (`pas_plus` la compare), et sans les
/// heures par unite qu'une ligne porte quand ses jours disent les leurs (`ligne::UnitesEtHeures::heures_de_ses_jours`) :
/// celles de la ligne entiere (un service de 4 h le 5 et un de 3 h le 19 : 3,5 h) ne sont pas celles de ses jours gardes
/// (le 5 seul : 4 h), et les jours, eux, se comparent avec leurs heures.
fn sur_ses_jours(l: &LignePaie) -> LignePaie {
    match l.sans_quantite() {
        LignePaie::UnitesEtHeures(x) if x.dates.iter().any(|d| d.heures().is_some()) => LignePaie::UnitesEtHeures(ligne::UnitesEtHeures { heures: None, ..x }),
        autre => autre,
    }
}

/// La quantite `p` d'une ligne coupee ne croit pas depuis `a` : une case vide n'est pas plus qu'aucune ; une quantite
/// dite, pas plus que celle d'avant dans sa grandeur (`QuantiteDeLigne::pas_plus_que`).
fn pas_plus(p: Option<ligne::QuantiteDeLigne>, a: Option<ligne::QuantiteDeLigne>) -> bool {
    match (p, a) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(p), Some(a)) => p.pas_plus_que(a),
    }
}

/// La quantite d'une ligne qui a des jours (une ligne saisie, ou composee), dans l'unite de sa rubrique ; `None` : une
/// case vide, ou une ligne sans jours.
fn quantite_datee(l: &LignePaie) -> Option<ligne::QuantiteDeLigne> {
    match l {
        LignePaie::Unites(x) => x.quantite,
        LignePaie::UnitesEtHeures(x) => x.quantite,
        LignePaie::Frais(x) => x.quantite,
        LignePaie::Composee(x) => x.paiement.quantite(),
        _ => None,
    }
}
