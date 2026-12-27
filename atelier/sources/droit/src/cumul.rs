//! Les cumuls des annexes 8 et 10 : ce qui s'accumule d'un bulletin a l'autre. Les heures et cachets declares, par
//! fenetre (mois, annee civile, 12 mois), et ce qui manque aux 507 heures. Le droit compte ce qu'on lui passe (les
//! lignes declarees, `Declare`) ; les lire dans les paies et l'historique est l'affaire de l'engagement.

use std::collections::BTreeMap;

use crate::catalogue::{annexes, Catalogues};
use crate::fiche::Lue;
use crate::contexte::{Contexte, IdSalarie};
use crate::emplois::AnnexeChomage;
use socle::date::{Duree, EnJours, Jour, Periode};
use socle::echec::R;
use socle::grandeurs::{Cachets, Heures, HeuresParUnite, Jours, Montant, NonNul};
use socle::mois::Mois;

/// Les constantes du decompte, lues dans les donnees livrees (le catalogue des rubriques et `annexes`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Constantes {
    /// Heures qu'un cachet fait compter (12).
    pub heures_par_cachet: HeuresParUnite,
    /// Cachets convertis en heures, par mois (28).
    pub cachets_par_mois: Cachets,
    /// Seuil d'ouverture des droits (507).
    pub seuil_heures: Heures,
    /// Les heures de formation qui s'assimilent au plus, l'enseignement retenu s'y imputant (338 : annexes VIII et X,
    /// art. 3 §1).
    pub plafond_formation: Heures,
    /// Fenetre des droits, en jours (365).
    pub fenetre_jours: Duree<EnJours>,
    /// La limite mensuelle des heures de travail (208), et celle d'un mois a plusieurs employeurs (250) : annexe VIII,
    /// art. 3 §1 (`catalogue::LimiteMensuelle`).
    pub limite_heures: Heures,
    pub limite_heures_plusieurs_employeurs: Heures,
    /// Le diviseur de la limite proratisee d'un mois que la periode de reference ne couvre qu'en partie (20,8).
    pub jours_du_prorata: NonNul<Jours>,
    /// Les heures qu'un jour d'une periode indemnisee fait compter, quand sa nature le veut (5 : annexes VIII et X, art.
    /// 3 §3 ; `NatureDeLaPeriode`).
    pub heures_par_jour_indemnise: HeuresParUnite,
}


impl Constantes {
    /// Les constantes a `jour`, le cachet lu au catalogue `catalogues` de la compagnie.
    pub fn de(catalogues: &Catalogues, jour: &Jour) -> R<Constantes> {
        let cachet = catalogues.rubrique(crate::catalogue::CACHET.code(), jour)?;
        let a = annexes()?;
        let l = &a.limite_mensuelle;
        Ok(Constantes {
            heures_par_cachet: cachet.heures_forfait.ok_or_else(|| socle::fichiers::absent("cachet.heures_forfait"))?,
            cachets_par_mois: cachet.plafond_mensuel.ok_or_else(|| socle::fichiers::absent("cachet.plafond_mensuel"))?,
            seuil_heures: a.seuil_heures,
            plafond_formation: a.plafond_formation_heures,
            fenetre_jours: a.fenetre_jours,
            limite_heures: l.heures,
            limite_heures_plusieurs_employeurs: l.heures_plusieurs_employeurs,
            jours_du_prorata: NonNul::de(l.jours_du_prorata).ok_or_else(|| {
                socle::echec::livree(&const { socle::fichiers::CheminRelatif::du_moteur("rubriques-base.json") }, "annexes.limite_mensuelle.jours_du_prorata")
            })?,
            heures_par_jour_indemnise: a.jour_indemnise.heures,
        })
    }
}

/// `plafond_enseignement` : 70 h, ou 120 h a partir de 50 ans a la date
/// donnee ; sans date de naissance, le plafond bas. La rubrique se lit au catalogue `catalogues`.
pub fn plafond_enseignement(catalogues: &Catalogues, date_naissance: Option<Jour>, a_la_date: Jour) -> R<Heures> {
    let r = catalogues.rubrique(&const { crate::catalogue::CodeDeRubrique::du_moteur("enseignement") }, &a_la_date)?;
    let Some(p) = r.plafond_annuel_heures else {
        return Err(socle::echec::livree(&const { socle::fichiers::CheminRelatif::du_moteur("rubriques-base.json") }, "rubriques.enseignement.plafond_annuel_heures"));
    };
    let (bas, haut) = (p.moins_de_50_ans, p.cinquante_ans_et_plus);
    let Some(n) = date_naissance else { return Ok(bas) };
    let age = crate::regles::regles()?.droits_au_chomage.enseignement.age.reportee(socle::date::Anciennete::from);
    Ok(if age.retient(socle::date::Anciennete::age(&n, &a_la_date)) { haut } else { bas })
}

/// Une ligne declaree : un contrat de l'historique ou un mois de nos paies. Ses heures se comptent en heures entieres.
/// Elle se situe par sa fin (la fenetre d'affiliation compte les contrats qui y finissent, les cachets se rattachent au
/// mois de la fin) ; son debut, quand il se dit : un contrat prevu peut ne dire que sa fin
/// (`routes::accueil::droits_des_pieces`).
#[derive(Debug, Clone, PartialEq)]
pub struct Declare {
    pub salarie: IdSalarie,
    pub debut: Option<Jour>,
    pub fin: Jour,
    pub heures: Heures,
    pub cachets: Cachets,
    /// Son brut ; aucun : un contrat prevu qui ne le dit pas (`routes::accueil::droits_des_pieces`).
    pub brut: Option<Montant>,
    /// Part de `heures` qui est de l'enseignement (dedans, pas en plus).
    pub heures_enseignement: Heures,
    /// Les heures de formation suivies (annexes VIII et X, art. 3 §1 : « les actions concourant au développement des
    /// compétences [...] sont assimilées à des heures de travail ») : en plus de `heures`, pas dedans ; elles ne
    /// comptent que pour les 507 heures, sous leur plafond (`Position::heures_formation_retenues`). Une paie d'une
    /// compagnie n'en porte pas : zero.
    pub heures_formation: Heures,
    /// Son employeur, pour la limite mensuelle des heures (`EmployeursDuMois`).
    pub employeur: EmployeurDeLaLigne,
    /// Son annexe, pour la limite d'un artiste (`MoisCompte::limite_d_un_artiste`) ; aucune : une ligne sans heures de
    /// travail (des cachets, de l'enseignement, de la formation), a qui elle ne sert pas. Une ligne d'heures de travail
    /// dont l'annexe ne se dit pas ne se compte pas tant qu'elle n'est pas dite (`engagement::cumul`,
    /// `routes::accueil::droits_des_pieces`).
    pub annexe: Option<AnnexeChomage>,
}

/// L'EMPLOYEUR D'UNE LIGNE DECLAREE, tel qu'il compte pour la limite mensuelle des heures : elle est majoree « lorsque le
/// salarié a travaillé pour plusieurs employeurs au cours du mois considéré » (annexe VIII, art. 3 §1).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum EmployeurDeLaLigne {
    /// L'employeur que sa piece dit (`routes::accueil::droits_des_pieces`, qui range ses contrats par lui). Les pieces
    /// d'un intermittent sont celles de tous les employeurs qu'il y pose.
    Dit(EmployeurDit),
    /// La compagnie dont c'est une paie : elle ne connait que les siennes, et ne sait pas si son salarie a travaille
    /// ailleurs ce mois-la.
    LaCompagnie,
    /// Un employeur qui ne se dit pas : une ligne prevue, une piece qui ne dit ni Siren ni raison sociale.
    NonDit,
}

/// L'EMPLOYEUR QU'UNE PIECE DIT : son Siren (celui de son Siret), sinon sa raison sociale, en capitales. Deux Siren
/// distincts sont deux employeurs ; une raison sociale n'en identifie pas un : le meme employeur peut etre nomme par son
/// Siren sur une piece et par sa raison sociale sur une autre, et rien ne les rapproche (le registre des contrats d'une
/// personne les range a part : `routes::accueil::droits_des_pieces`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum EmployeurDit {
    Siren(crate::fiche::Siren),
    Nom(String),
}

impl EmployeurDit {
    /// En mots : « SIREN 123456789 », ou sa raison sociale.
    pub fn en_mots(&self) -> String {
        match self {
            EmployeurDit::Siren(s) => format!("SIREN {}", &**s),
            EmployeurDit::Nom(n) => n.clone(),
        }
    }
}

/// LES EMPLOYEURS D'UN MOIS, tels que ses lignes les disent, pour sa limite des heures (annexe VIII, art. 3 §1) : un
/// seul (la limite, 208 h), plusieurs (la limite majoree, 250 h), ou on ne sait pas. Plusieurs : deux Siren distincts.
/// On ne sait pas quand une ligne du mois est d'une compagnie ou ne dit pas son employeur, ou que deux employeurs dits
/// ne sont pas deux Siren (une raison sociale peut etre celle d'un Siren du mois, ou une autre ecriture d'une autre) :
/// alors seule la limite d'un employeur est sure, et c'est elle qui se compte ; la note le dit
/// (`routes::archives::comptes_de_la_position`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmployeursDuMois {
    Un,
    Plusieurs,
    NonDits,
}

impl EmployeursDuMois {
    /// Ceux de ces lignes, d'un meme mois.
    fn des_lignes<'a>(lignes: impl Iterator<Item = &'a Declare>) -> EmployeursDuMois {
        let mut dits = std::collections::BTreeSet::new();
        let mut non_dits = false;
        for l in lignes {
            match &l.employeur {
                EmployeurDeLaLigne::Dit(e) => {
                    dits.insert(e);
                }
                EmployeurDeLaLigne::LaCompagnie | EmployeurDeLaLigne::NonDit => non_dits = true,
            }
        }
        let sirens = dits.iter().filter(|e| matches!(e, EmployeurDit::Siren(_))).count();
        match (sirens, dits.len(), non_dits) {
            (2.., _, _) => EmployeursDuMois::Plusieurs,
            (_, _, true) | (_, 2.., _) => EmployeursDuMois::NonDits,
            _ => EmployeursDuMois::Un,
        }
    }
}

/// UN MOIS DE LA FENETRE, ce que ses lignes declarent et ses limites (annexe VIII, art. 3 §1 pour les heures, annexe X,
/// art. 3 §1 pour les cachets) : ce qui les depasse est travaille, paye et declare, mais sans effet sur les droits. Ses
/// heures sont celles du travail, sans l'enseignement, qui a son plafond (`Position::plafond_enseignement`).
///
/// Limite mensuelle d'un mois de la fenêtre des droits : annexe VIII, art. 3 §1 : 208 heures de travail, 250 quand le
/// salarié a travaillé pour plusieurs employeurs au cours du mois ; annexe X, art. 3 §1 : 28 cachets ; les heures et
/// les cachets d'un artiste ensemble, la conversion de 28 cachets, circulaire Unédic 2016-25 ; proratisées pour un mois
/// que la période de référence ne couvre qu'en partie, les cachets à l'entier supérieur) : ce qu'un mois déclare et ses
/// limites, `MoisCompte` (`Position::mois`), ce qui les dépasse étant travaillé, payé et déclaré, mais sans effet sur
/// les droits ; l'employeur d'une ligne déclarée, tel qu'il compte pour la limite (celui que sa pièce dit, la compagnie
/// qui ne connaît que ses paies, ou non dit), `EmployeurDeLaLigne` ; l'employeur qu'une pièce dit (son Siren, sinon sa
/// raison sociale), `EmployeurDit` ; les employeurs d'un mois (un, plusieurs, deux Siren distincts, ou on ne sait pas :
/// seule la limite d'un employeur est sûre, et se compte), `EmployeursDuMois` ; la forme livrée de la limite
/// (`rubriques-base.json`, `annexes.limite_mensuelle`), `LimiteMensuelle` (`droit/src/catalogue.rs` ;
/// `EmployeurDeLaLigne` ; `EmployeurDit` ; `EmployeursDuMois` ; `LimiteMensuelle`.
#[derive(Debug, Clone, PartialEq)]
pub struct MoisCompte {
    pub mois: Mois,
    pub employeurs: EmployeursDuMois,
    /// Ses jours dans la periode de reference, quand elle ne le couvre qu'en partie : ses limites sont alors
    /// proratisees ; aucun : le mois entier.
    pub jours_dans_la_periode: Option<Duree<EnJours>>,
    pub heures: Heures,
    pub limite_heures: Heures,
    /// La limite qu'auraient ses heures avec plusieurs employeurs : celle d'un mois dont on ne sait pas s'il en a eu.
    pub limite_heures_plusieurs_employeurs: Heures,
    pub cachets: Cachets,
    pub limite_cachets: Cachets,
    /// Les heures de travail (sans l'enseignement) de ses lignes de l'annexe X, pour la limite d'un artiste
    /// (`heures_d_un_artiste_au_dela`).
    pub heures_d_artiste: Heures,
    pub heures_par_cachet: HeuresParUnite,
}

impl MoisCompte {
    /// LA LIMITE D'UN ARTISTE payé en heures et en cachets, en heures : sa limite des cachets convertie (circulaire Unedic
    /// 2016-25, `atelier/reference/sources/unedic-circulaire-2016-25-annexes-8-10.txt`, fiche 1, 2.1.2.2 : « lorsque l'artiste a été rémunéré pour partie en heures et pour partie en cachets, le
    /// total mensuel des heures ainsi obtenu ne peut pas conduire à retenir un nombre d'heures supérieur à la conversion
    /// de 28 cachets » ; proratisee comme elle).
    pub fn limite_d_un_artiste(&self) -> Heures {
        self.limite_cachets * self.heures_par_cachet
    }

    /// CE QUE LES HEURES ET LES CACHETS D'UN ARTISTE RETENUS (chacun sous sa limite) DEPASSENT DE LA LIMITE D'UN ARTISTE.
    /// Ses heures sont celles des lignes de l'annexe X (`heures_d_artiste_retenues`).
    pub fn heures_d_un_artiste_au_dela(&self) -> Heures {
        (self.heures_d_artiste_retenues() + self.cachets_retenus() * self.heures_par_cachet - self.limite_d_un_artiste()).max(Heures::ZERO)
    }

    /// LES HEURES D'ARTISTE SOUS LA LIMITE DES HEURES DU MOIS. INFERENCE : aucun texte depose ne dit sur quelles heures
    /// d'un mois qui mele les deux annexes la limite des heures (annexe VIII, art. 3 §1 ; circulaire Unedic 2016-25,
    /// fiche 1) se prend ; elle se prend ici d'abord sur les heures qui ne sont pas d'artiste. Les heures d'artiste
    /// retenues sont ainsi les plus nombreuses qu'elles puissent etre, ce qui depasse la limite d'un artiste le plus grand,
    /// et le compte du mois le plus bas : un plancher, que France Travail ne peut pas retenir plus bas.
    pub fn heures_d_artiste_retenues(&self) -> Heures {
        self.heures_d_artiste.min(self.heures_retenues())
    }

    /// Ce que le mois retient, en heures : ses heures et ses cachets convertis, chacun sous sa limite, sous la limite
    /// d'un artiste.
    pub fn heures_equivalentes_retenues(&self) -> Heures {
        self.heures_retenues() + self.cachets_retenus() * self.heures_par_cachet - self.heures_d_un_artiste_au_dela()
    }

    pub fn heures_retenues(&self) -> Heures {
        self.heures.min(self.limite_heures)
    }

    /// Les heures au-dela de sa limite.
    pub fn heures_au_dela(&self) -> Heures {
        self.heures - self.heures_retenues()
    }

    pub fn cachets_retenus(&self) -> Cachets {
        self.cachets.min(self.limite_cachets)
    }

    /// Les cachets au-dela de sa limite.
    pub fn cachets_au_dela(&self) -> Cachets {
        self.cachets - self.cachets_retenus()
    }
}

impl Declare {
    /// Le mois de la fin, auquel se rattachent ses cachets et ses heures (une ligne se situe par sa fin).
    pub fn mois(&self) -> Mois {
        self.fin.mois_civil()
    }

    pub fn heures_equivalentes(&self, c: &Constantes) -> Heures {
        self.heures + self.cachets * c.heures_par_cachet
    }

    /// Tout sauf l'enseignement.
    pub fn heures_montant(&self, c: &Constantes) -> Heures {
        self.heures_equivalentes(c) - self.heures_enseignement
    }
}

/// LA NATURE D'UNE PERIODE INDEMNISEE PAR LA SECURITE SOCIALE, hors d'un contrat de travail ou pendant (sa suspension),
/// telle que les annexes VIII et X la distinguent (art. 3 §2, §3 et §4, `plafond-intermittents/unedic-annexe8-convention-20241115.txt` l. 161-175,
/// `…annexe10…` l. 143-165 ; le guide de France Travail, `chomage-intermittents/francetravail-guide-intermittents-20261020.txt`,
/// l. 135-140 et 337-349) : ce qu'elle compte, `regle`. Elle se dit d'un intermittent, qui la saisit
/// (`routes::accueil::droits_des_pieces`) : aucune piece ne la porte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NatureDeLaPeriode {
    /// Une maladie entre deux contrats (art. 3 §4 : « Les périodes de prise en charge par l'assurance maladie, autres que
    /// celles mentionnées au §3 »).
    Maladie,
    /// Un arret maladie au titre d'une affection de longue duree (art. 3 §3 c).
    AffectionDeLongueDuree,
    /// Un conge maternite (art. 3 §3 a et b).
    Maternite,
    /// Un conge paternite, que le guide range avec la maladie entre deux contrats (l. 135-137 : « Les périodes de
    /// maladie intervenant entre deux contrats de travail (y compris le congé paternité) »).
    Paternite,
    /// Un conge d'adoption (art. 3 §3 a : « d'indemnisation accordée à la mère ou au père adoptif »).
    Adoption,
    /// Un arret consecutif a un accident du travail, qui se prolonge a l'issue du contrat (art. 3 §3 d).
    AccidentDuTravail,
    /// Un arret pendant un contrat, quelle qu'en soit la cause (art. 3 §2 : « Les périodes de suspension du contrat de
    /// travail sont retenues à raison de cinq heures de travail par journée de suspension », annexe VIII l. 148,
    /// annexe X l. 138).
    ArretPendantUnContrat,
}

/// La nature d'une periode est une liste fermee : la charge l'ecrit par son code (`maternite`…), l'ecran la fait choisir.
impl socle::liste::ListeFermee for NatureDeLaPeriode {
    const TOUTES: &'static [NatureDeLaPeriode] = &[
        NatureDeLaPeriode::Maladie,
        NatureDeLaPeriode::AffectionDeLongueDuree,
        NatureDeLaPeriode::Maternite,
        NatureDeLaPeriode::Paternite,
        NatureDeLaPeriode::Adoption,
        NatureDeLaPeriode::AccidentDuTravail,
        NatureDeLaPeriode::ArretPendantUnContrat,
    ];

    fn code(&self) -> R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> R<&'static str> {
        Ok(match self {
            // Court, pour se lire entier dans sa liste sur un ecran etroit ; « hors contrat » la distingue de l'arret
            // pendant un contrat.
            NatureDeLaPeriode::Maladie => "Maladie hors contrat",
            NatureDeLaPeriode::AffectionDeLongueDuree => "Affection de longue durée",
            NatureDeLaPeriode::Maternite => "Congé maternité",
            NatureDeLaPeriode::Paternite => "Congé paternité",
            NatureDeLaPeriode::Adoption => "Adoption",
            NatureDeLaPeriode::AccidentDuTravail => "Accident du travail",
            NatureDeLaPeriode::ArretPendantUnContrat => "Arrêt pendant un contrat",
        })
    }
}

/// CE QU'UNE PERIODE INDEMNISEE COMPTE pour les droits (annexes VIII et X, art. 3 §3 et §4, art. 11 §2) : cinq heures par
/// jour (`Constantes::heures_par_jour_indemnise`), et le salaire de reference ramene a l'annee
/// (`allocation::SalaireAnnuel`) pour celles que l'art. 11 §2 nomme ; ou elle allonge d'autant la periode ou se
/// cherchent les heures ; ou rien, une affection de longue duree sans droit deja ouvert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegleDeLaPeriode {
    CinqHeuresParJour { salaire_annuel: bool },
    AllongeLaPeriode,
    /// Art. 3 §3 c : « L'allocataire doit justifier d'au moins une ouverture de droit au titre de la présente annexe ou
    /// au titre de l'annexe X ».
    SansDroitOuvert,
}

impl NatureDeLaPeriode {
    /// CE QU'ELLE COMPTE, `droit_ouvert` : la personne a deja eu un droit ouvert sous l'une des annexes (une date
    /// anniversaire le dit : `allocation::affiliation`).
    pub fn regle(self, droit_ouvert: bool) -> RegleDeLaPeriode {
        match self {
            NatureDeLaPeriode::Maladie | NatureDeLaPeriode::Paternite => RegleDeLaPeriode::AllongeLaPeriode,
            NatureDeLaPeriode::Maternite | NatureDeLaPeriode::Adoption => RegleDeLaPeriode::CinqHeuresParJour { salaire_annuel: true },
            NatureDeLaPeriode::AffectionDeLongueDuree if droit_ouvert => RegleDeLaPeriode::CinqHeuresParJour { salaire_annuel: true },
            NatureDeLaPeriode::AffectionDeLongueDuree => RegleDeLaPeriode::SansDroitOuvert,
            NatureDeLaPeriode::AccidentDuTravail | NatureDeLaPeriode::ArretPendantUnContrat => RegleDeLaPeriode::CinqHeuresParJour { salaire_annuel: false },
        }
    }
}

/// UNE PERIODE INDEMNISEE PAR LA SECURITE SOCIALE, hors d'un contrat de travail : sa nature et ses jours. Seuls ses jours
/// dans la periode ou se cherchent les heures comptent (`Position::comptes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeriodeIndemnisee {
    pub nature: NatureDeLaPeriode,
    pub periode: Periode,
}

/// CE QU'UNE PERIODE INDEMNISEE COMPTE DANS UNE POSITION (`Position::comptes`) : sa regle, ses jours dans la periode ou se
/// cherchent les heures qu'aucune periode d'avant ne compte deja, les heures qu'ils font compter (aucune, sauf a cinq
/// heures par jour), et ses jours de la periode qu'une periode d'avant compte deja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompteDeLaPeriode {
    pub regle: RegleDeLaPeriode,
    pub jours: Duree<EnJours>,
    pub deja: Duree<EnJours>,
    pub heures: Heures,
}

/// LES JOURS DE `dans` QUE LES PERIODES `periodes` DE REGLE `garder` COUVRENT, chacun une fois (deux periodes qui se
/// recouvrent ne le comptent pas deux fois).
fn jours_couverts(dans: &Periode, periodes: &[PeriodeIndemnisee], droit_ouvert: bool, garder: impl Fn(RegleDeLaPeriode) -> bool) -> std::collections::BTreeSet<Jour> {
    periodes
        .iter()
        .filter(|p| garder(p.nature.regle(droit_ouvert)))
        .filter_map(|p| p.periode.croise(dans))
        .flat_map(|p| p.jours().collect::<Vec<_>>())
        .collect()
}

/// Les jours `jours`, comptes en duree (ceux d'une fenetre de quelques centaines de jours).
fn en_duree(jours: &std::collections::BTreeSet<Jour>) -> Duree<EnJours> {
    Duree::des_jours(jours.iter().copied())
}

/// LES JOURS QUI ALLONGENT LA PERIODE de `jours` jours qui finit a `fin` (art. 3 §4 : elles « allongent d'autant la
/// période au cours de laquelle est recherchée la condition d'affiliation ») : ceux des periodes qui l'allongent, dans la
/// periode allongee d'autant, jusqu'a ce qu'elle ne s'allonge plus (une periode plus ancienne y entre a son tour).
pub fn jours_qui_allongent(fin: Jour, jours: Duree<EnJours>, periodes: &[PeriodeIndemnisee], droit_ouvert: bool) -> R<Duree<EnJours>> {
    let mut n = Duree::NULLE;
    loop {
        let p = jours_jusqu_au(fin, jours.plus(n))?;
        let m = en_duree(&jours_couverts(&p, periodes, droit_ouvert, |r| r == RegleDeLaPeriode::AllongeLaPeriode));
        if m.jours_a_ecrire() == n.jours_a_ecrire() {
            return Ok(n);
        }
        n = m;
    }
}

/// Etat d'un salarie sur une fenetre.
#[derive(Debug, Clone)]
pub struct Position {
    pub constantes: Constantes,
    /// Le plafond de l'enseignement a la fin de la fenetre (`plafond_enseignement`), ou son refus.
    plafond_enseignement: R<Heures>,
    pub salarie: IdSalarie,
    pub periode: Periode,
    pub libelle_fenetre: String,
    pub engagements: Vec<Declare>,
    /// La date de naissance du salarie, que l'archive des droits dit (`routes::archives`).
    pub date_naissance: Option<Jour>,
    /// Les periodes indemnisees de la personne (`avec_les_periodes`) ; une compagnie n'en connait aucune.
    pub periodes: Vec<PeriodeIndemnisee>,
    /// Un droit deja ouvert sous l'une des annexes (`NatureDeLaPeriode::regle`).
    pub droit_ouvert: bool,
}

impl Position {
    /// LA MEME, AVEC LES PERIODES INDEMNISEES `periodes` de la personne, qui a deja eu un droit ouvert quand
    /// `droit_ouvert`.
    pub fn avec_les_periodes(self, periodes: &[PeriodeIndemnisee], droit_ouvert: bool) -> Position {
        Position { periodes: periodes.to_vec(), droit_ouvert, ..self }
    }

    /// CE QUE COMPTE ICI CHAQUE PERIODE de la position (`periodes`, dans leur ordre) : ses jours dans la fenetre qu'aucune
    /// periode d'avant ne compte deja de la meme facon (cinq heures par jour, ou l'allongement : chaque jour une fois,
    /// comme `heures_indemnisees` et `jours_qui_allongent`), cinq heures pour chacun quand sa regle le veut, et ceux
    /// qu'une periode d'avant compte deja.
    pub fn comptes(&self) -> Vec<CompteDeLaPeriode> {
        // Les jours deja comptes, pour chaque facon de compter.
        let mut cinq_heures: std::collections::BTreeSet<Jour> = std::collections::BTreeSet::new();
        let mut allongent: std::collections::BTreeSet<Jour> = std::collections::BTreeSet::new();
        let mut out = Vec::new();
        for p in &self.periodes {
            let regle = p.nature.regle(self.droit_ouvert);
            // Une periode qui ne croise pas la fenetre n'y a aucun jour.
            let siens: Vec<Jour> = match p.periode.croise(&self.periode) {
                Some(x) => x.jours().collect(),
                None => Vec::new(),
            };
            let comptes = match regle {
                RegleDeLaPeriode::CinqHeuresParJour { .. } => Some(&mut cinq_heures),
                RegleDeLaPeriode::AllongeLaPeriode => Some(&mut allongent),
                RegleDeLaPeriode::SansDroitOuvert => None,
            };
            let (neufs, deja): (std::collections::BTreeSet<Jour>, std::collections::BTreeSet<Jour>) = match comptes {
                Some(c) => siens.into_iter().partition(|j| c.insert(*j)),
                None => (siens.into_iter().collect(), std::collections::BTreeSet::new()),
            };
            let heures = match regle {
                RegleDeLaPeriode::CinqHeuresParJour { .. } => Jours::de_dates(socle::compte::Compte::de(neufs.iter())) * self.constantes.heures_par_jour_indemnise,
                RegleDeLaPeriode::AllongeLaPeriode | RegleDeLaPeriode::SansDroitOuvert => Heures::ZERO,
            };
            out.push(CompteDeLaPeriode { regle, jours: en_duree(&neufs), deja: en_duree(&deja), heures });
        }
        out
    }

    /// LES HEURES DES PERIODES INDEMNISEES, a cinq heures par jour de la fenetre (art. 3 §3), chaque jour une fois.
    pub fn heures_indemnisees(&self) -> Heures {
        let jours = jours_couverts(&self.periode, &self.periodes, self.droit_ouvert, |r| matches!(r, RegleDeLaPeriode::CinqHeuresParJour { .. }));
        Jours::de_dates(socle::compte::Compte::de(jours.iter())) * self.constantes.heures_par_jour_indemnise
    }

    /// LES JOURS DE LA FENETRE QUI RAMENENT LE SALAIRE DE REFERENCE A L'ANNEE (art. 11 §2 : le conge maternite,
    /// d'adoption, l'arret au titre d'une affection de longue duree, retenus au §3 de l'art. 3), chacun une fois.
    pub fn jours_du_salaire_annuel(&self) -> Duree<EnJours> {
        en_duree(&jours_couverts(&self.periode, &self.periodes, self.droit_ouvert, |r| r == RegleDeLaPeriode::CinqHeuresParJour { salaire_annuel: true }))
    }

    /// Les jours de la fenetre des periodes qui l'allongent (art. 3 §4).
    pub fn jours_qui_allongent(&self) -> Duree<EnJours> {
        en_duree(&jours_couverts(&self.periode, &self.periodes, self.droit_ouvert, |r| r == RegleDeLaPeriode::AllongeLaPeriode))
    }

    /// LES HEURES TRAVAILLEES DE L'ALLOCATION (NHT, annexes VIII et X, art. 14) : celles du montant, et les heures des
    /// periodes indemnisees (le guide de France Travail, l. 506-511 : « NHT = heures travaillées en annexe 8 et 10 […],
    /// heures assimilées au titre du congé maternité, du congé d’adoption, de l’accident du travail, de l’affection de
    /// longue durée (ALD) »).
    pub fn heures_travaillees(&self) -> Heures {
        self.heures_montant() + self.heures_indemnisees()
    }

    pub fn cachets(&self) -> Cachets {
        self.engagements.iter().map(|e| e.cachets).sum()
    }

    pub fn heures(&self) -> Heures {
        self.engagements.iter().map(|e| e.heures).sum()
    }

    /// Le total declare, enseignement compris.
    pub fn heures_equivalentes(&self) -> Heures {
        self.engagements.iter().map(|e| e.heures_equivalentes(&self.constantes)).sum()
    }

    /// LES MOIS DE SES LIGNES, chacun avec ce qu'il declare et ses limites (`MoisCompte`) : 28 cachets (annexe X, art. 3
    /// §1) ; 208 heures de travail, 250 quand le salarie a travaille pour plusieurs employeurs au cours du mois (annexe
    /// VIII, art. 3 §1 ; la circulaire Unedic 2016-25 compte de meme les heures d'un artiste) ; les heures et les cachets
    /// d'un artiste ensemble, la conversion de 28 cachets (`MoisCompte::limite_d_un_artiste`) ; un mois que la periode de
    /// reference ne couvre qu'en partie a ses limites proratisees, divisees par 20,8 puis multipliees par ses jours dans la
    /// periode (`Cachets::au_prorata_superieur`, `Heures::au_prorata`).
    pub fn mois(&self) -> Vec<MoisCompte> {
        let c = &self.constantes;
        let mut par_mois: BTreeMap<Mois, Vec<&Declare>> = BTreeMap::new();
        for e in &self.engagements {
            par_mois.entry(e.mois()).or_default().push(e);
        }
        par_mois
            .into_iter()
            .map(|(mois, lignes)| {
                let employeurs = EmployeursDuMois::des_lignes(lignes.iter().copied());
                let entier = Periode::du_mois(mois);
                // La part du mois dans la periode, quand elle n'est pas le mois entier.
                let partie = self.periode.croise(&entier).filter(|p| *p != entier);
                let jours_dans_la_periode = partie.map(|p| p.duree());
                let jours = partie.map(|p| Jours::de_dates(socle::compte::Compte::de(p.jours())));
                let au_prorata_h = |h: Heures| match jours {
                    Some(j) => h.au_prorata(j, c.jours_du_prorata),
                    None => h,
                };
                let (limite_heures, limite_heures_plusieurs_employeurs) = (
                    au_prorata_h(match employeurs {
                        EmployeursDuMois::Plusieurs => c.limite_heures_plusieurs_employeurs,
                        EmployeursDuMois::Un | EmployeursDuMois::NonDits => c.limite_heures,
                    }),
                    au_prorata_h(c.limite_heures_plusieurs_employeurs),
                );
                let limite_cachets = match jours {
                    Some(j) => c.cachets_par_mois.au_prorata_superieur(j, c.jours_du_prorata),
                    None => c.cachets_par_mois,
                };
                MoisCompte {
                    mois,
                    employeurs,
                    jours_dans_la_periode,
                    heures: lignes.iter().map(|l| l.heures - l.heures_enseignement).sum(),
                    limite_heures,
                    limite_heures_plusieurs_employeurs,
                    cachets: lignes.iter().map(|l| l.cachets).sum(),
                    limite_cachets,
                    heures_d_artiste: lignes.iter().filter(|l| l.annexe == Some(AnnexeChomage::X)).map(|l| l.heures - l.heures_enseignement).sum(),
                    heures_par_cachet: c.heures_par_cachet,
                }
            })
            .collect()
    }

    /// Les cachets que les annexes convertissent : sous la limite de chaque mois.
    pub fn cachets_retenus(&self) -> Cachets {
        self.mois().iter().map(MoisCompte::cachets_retenus).sum()
    }

    /// Les heures de travail, sans l'enseignement, sous la limite de chaque mois.
    pub fn heures_de_travail_retenues(&self) -> Heures {
        self.mois().iter().map(MoisCompte::heures_retenues).sum()
    }

    /// Ce qui depasse la limite d'un artiste, sur tous les mois (`MoisCompte::heures_d_un_artiste_au_dela`).
    pub fn heures_d_un_artiste_au_dela(&self) -> Heures {
        self.mois().iter().map(MoisCompte::heures_d_un_artiste_au_dela).sum()
    }

    /// Le total retenu : chaque mois, ses heures de travail et ses cachets convertis sous leurs limites
    /// (`MoisCompte::heures_equivalentes_retenues`) ; et l'enseignement.
    pub fn heures_retenues(&self) -> Heures {
        self.mois().iter().map(MoisCompte::heures_equivalentes_retenues).sum::<Heures>() + self.heures_enseignement()
    }

    pub fn heures_enseignement(&self) -> Heures {
        self.engagements.iter().map(|e| e.heures_enseignement).sum()
    }

    pub fn plafond_enseignement(&self) -> R<Heures> {
        self.plafond_enseignement.clone()
    }

    pub fn heures_enseignement_retenues(&self) -> R<Heures> {
        Ok(self.heures_enseignement().min(self.plafond_enseignement()?))
    }

    /// Les heures du MONTANT de l'ARE : tout sauf l'enseignement.
    pub fn heures_montant(&self) -> Heures {
        self.heures_retenues() - self.heures_enseignement()
    }

    /// Les heures de formation des lignes.
    pub fn heures_formation(&self) -> Heures {
        self.engagements.iter().map(|e| e.heures_formation).sum()
    }

    /// LES HEURES DE FORMATION RETENUES : dans la limite du plafond (338 h), sur lequel l'enseignement retenu s'impute
    /// (annexes VIII et X, art. 3 §1 : « Les heures d'enseignement ainsi prises en compte sont imputées sur le contingent
    /// des actions de formation »).
    pub fn heures_formation_retenues(&self) -> R<Heures> {
        let reste = (self.constantes.plafond_formation - self.heures_enseignement_retenues()?).max(Heures::ZERO);
        Ok(self.heures_formation().min(reste))
    }

    /// Les heures de formation au-dela de leur plafond.
    pub fn formation_perdue(&self) -> R<Heures> {
        Ok(self.heures_formation() - self.heures_formation_retenues()?)
    }

    /// Les heures qui comptent pour les 507 (l'enseignement et la formation y entrent, plafonnes ; les periodes
    /// indemnisees, a cinq heures par jour : art. 3 §3).
    pub fn heures_ouverture(&self) -> R<Heures> {
        Ok(self.heures_montant() + self.heures_enseignement_retenues()? + self.heures_formation_retenues()? + self.heures_indemnisees())
    }

    pub fn enseignement_perdu(&self) -> R<Heures> {
        Ok(self.heures_enseignement() - self.heures_enseignement_retenues()?)
    }

    /// Le brut des lignes qui le disent.
    pub fn brut(&self) -> Montant {
        self.engagements.iter().filter_map(|e| e.brut).fold(Montant::ZERO, |a, b| a + b)
    }

    /// Heures restant a acquerir pour atteindre le seuil ; 0 si atteint.
    pub fn manque(&self) -> R<Heures> {
        Ok((self.constantes.seuil_heures - self.heures_ouverture()?).max(Heures::ZERO))
    }

    pub fn atteint(&self) -> R<bool> {
        Ok(self.heures_ouverture()? >= self.constantes.seuil_heures)
    }
}


// ------------------------------------------------------------------ fenetres

/// Une fenetre : sa periode, et son libelle.
pub type Fenetre = (Periode, String);

/// L'annee civile, arretee a la fin du mois `jusqu_au`.
pub fn fenetre_annee_civile(jusqu_au: socle::mois::Mois) -> R<Fenetre> {
    let annee = jusqu_au.annee();
    Ok((Periode::du_au(annee.premier_jour(), jusqu_au.dernier_jour())?, format!("année civile {}", annee)))
}

/// LES `jours` JOURS QUI FINISSENT A `fin`, bornes comprises : le guide de France Travail
/// (`atelier/reference/sources/chomage-intermittents/francetravail-guide-intermittents-20261020.txt`, sur deux lignes de
/// sa colonne de gauche) : « Exemple : FCT du 10 février 2023. Période de référence : du 11 février 2022 au 10 février
/// 2023. » (365 jours).
fn jours_jusqu_au(fin: Jour, jours: Duree<EnJours>) -> R<Periode> {
    Periode::du_au(fin.avant(jours)?.lendemain()?, fin)
}

/// Les 12 mois (les 365 jours) qui finissent a une date.
pub fn fenetre_douze_mois(c: &Constantes, fin: Jour) -> R<Fenetre> {
    Ok((jours_jusqu_au(fin, c.fenetre_jours)?, format!("12 mois au {}", fin.jj_mm_aaaa())))
}

/// LA FENETRE ALLONGEE DE LA READMISSION (annexes VIII et X, art. 9 §1 b : « au-delà du 365ème jour précédant la fin du
/// contrat de travail ») : les 365 jours qui finissent a `fin`, plus `en_plus`.
pub fn fenetre_allongee(c: &Constantes, fin: Jour, en_plus: Duree<EnJours>) -> R<Fenetre> {
    let jours = c.fenetre_jours.plus(en_plus);
    Ok((jours_jusqu_au(fin, jours)?, format!("{} jours au {}, réadmission", jours.jours_a_ecrire(), fin.jj_mm_aaaa())))
}

/// LA FENETRE DES DROITS A LA FIN DE CONTRAT `fin` : les 365 jours, plus `en_plus` a la readmission (`fenetre_allongee`),
/// plus les jours des periodes indemnisees qui l'allongent (art. 3 §4, `jours_qui_allongent`).
pub fn fenetre_des_droits(c: &Constantes, fin: Jour, en_plus: Duree<EnJours>, periodes: &[PeriodeIndemnisee], droit_ouvert: bool) -> R<Fenetre> {
    let allongee = jours_qui_allongent(fin, c.fenetre_jours.plus(en_plus), periodes, droit_ouvert)?;
    match (en_plus.nulle(), allongee.nulle()) {
        (true, true) => fenetre_douze_mois(c, fin),
        (false, true) => fenetre_allongee(c, fin, en_plus),
        (sans_readmission, false) => {
            let jours = c.fenetre_jours.plus(en_plus).plus(allongee);
            let quoi = if sans_readmission { "" } else { ", réadmission" };
            Ok((jours_jusqu_au(fin, jours)?, format!("{} jours au {}{}, dont {} d'arrêt", jours.jours_a_ecrire(), fin.jj_mm_aaaa(), quoi, allongee)))
        }
    }
}

/// Les engagements du salarie dont la FIN est dans la fenetre. `catalogues` : celui de la compagnie, qui dit le plafond
/// de l'enseignement ; sans compagnie (les pieces d'un intermittent), le catalogue livre.
pub fn position(
    catalogues: &Catalogues,
    c: &Constantes,
    engagements: &[Declare],
    salarie: &IdSalarie,
    fenetre: &Fenetre,
    date_naissance: Option<Jour>,
) -> Position {
    let (periode, libelle) = fenetre;
    Position {
        constantes: *c,
        plafond_enseignement: plafond_enseignement(catalogues, date_naissance, periode.fin()),
        salarie: salarie.clone(),
        periode: *periode,
        libelle_fenetre: libelle.clone(),
        engagements: engagements.iter().filter(|e| e.salarie == *salarie && periode.contient(&e.fin)).cloned().collect(),
        date_naissance,
        periodes: Vec::new(),
        droit_ouvert: false,
    }
}

/// Date de naissance du salarie, ou `None`.
pub fn naissance(ctx: &Contexte, salarie: &IdSalarie) -> R<Option<Jour>> {
    Ok(ctx.salaries.get(salarie).and_then(|f| f.date_naissance.dite().copied()))
}

/// Fin du dernier contrat declare : le depart de la fenetre par defaut.
pub fn derniere_fin(engagements: &[Declare], salarie: &IdSalarie) -> Option<Jour> {
    engagements.iter().filter(|e| e.salarie == *salarie).map(|e| e.fin).max()
}

/// L'AFFILIATION D'UN SALARIE D'UNE COMPAGNIE au regard des annexes 8 et 10 : le meme compte que les droits d'un
/// intermittent depuis ses pieces (`allocation::affiliation_des_droits`), sa date anniversaire (notifiee par France
/// Travail, dans sa fiche) declenchant la readmission ; `jusqu_au` : le jour ou l'on se place (aucun : tout ce qui est
/// declare). `catalogues` : celui de la compagnie.
pub fn position_droits(
    ctx: &Contexte,
    catalogues: &Catalogues,
    salarie: &IdSalarie,
    engagements: &[Declare],
    anniversaire: Option<Jour>,
    jusqu_au: Option<Jour>,
) -> R<crate::allocation::Affiliation> {
    let c = Constantes::de(catalogues, &ctx.lue_au)?;
    let r = &crate::allocation::allocation()?.readmission;
    crate::allocation::affiliation_des_droits(catalogues, &c, r, engagements, &[], salarie, anniversaire, jusqu_au, naissance(ctx, salarie)?)
}

// ------------------------------------------------------- bloc du bulletin

/// Une colonne du bloc de cumul imprime en bas du bulletin.
#[derive(Debug, Clone, PartialEq)]
pub struct Colonne {
    pub titre: String,
    pub sous_titre: String,
    pub cachets: Cachets,
    pub heures: Heures,
    pub heures_equivalentes: Heures,
    pub brut: Montant,
    pub enseignement: Heures,
    pub heures_ouverture: Option<Heures>,
}

/// Les colonnes : le mois, l'annee civile (arretee a la fin du mois), et
/// la fenetre des droits quand `anniversaire_droits` est dans la fiche. `catalogues` : celui de la compagnie.
pub fn tableau_cumul(
    ctx: &Contexte,
    catalogues: &Catalogues,
    salarie: &IdSalarie,
    mois: socle::mois::Mois,
    engagements: &[Declare],
) -> R<Vec<Colonne>> {
    let c = Constantes::de(catalogues, &ctx.lue_au)?;
    let annee = mois.annee();
    let ne = naissance(ctx, salarie)?;
    let p_mois = position(catalogues, &c, engagements, salarie, &(Periode::du_mois(mois), "periode".to_string()), ne);
    let p_annee = position(catalogues, &c, engagements, salarie, &fenetre_annee_civile(mois)?, ne);

    let col = |titre: &str, sous: String, p: &Position| -> R<Colonne> {
        Ok(Colonne {
            titre: titre.to_string(),
            sous_titre: sous,
            cachets: p.cachets(),
            heures: p.heures(),
            heures_equivalentes: p.heures_equivalentes(),
            brut: p.brut(),
            enseignement: p.heures_enseignement(),
            heures_ouverture: Some(p.heures_ouverture()?),
        })
    };
    let mut colonnes = vec![
        col("Période", format!("{:02}/{}", mois.numero(), annee), &p_mois)?,
        col("Cumul", format!("année {}", annee), &p_annee)?,
    ];
    // La colonne des droits, quand la fiche porte la date anniversaire : le compte de la route `droits`
    // (`position_droits`), a la derniere fin de contrat jusqu'a la fin du mois ; son sous-titre, la fenetre telle que
    // l'affiliation la nomme (allongee a la readmission).
    if let Some(anniv) = anniversaire_configure(ctx, salarie)? {
        let a = position_droits(ctx, catalogues, salarie, engagements, Some(anniv), Some(mois.dernier_jour()))?;
        colonnes.push(col("Droits", a.position.libelle_fenetre.clone(), &a.position)?);
    }
    Ok(colonnes)
}

/// Date anniversaire des droits, si elle est dans `config/salaries.json`
/// (`anniversaire_droits`) ; absente tant que France Travail ne l'a pas notifiee.
pub fn anniversaire_configure(ctx: &Contexte, salarie: &IdSalarie) -> R<Option<Jour>> {
    Ok(ctx.salaries.get(salarie).and_then(|f| f.anniversaire_droits.dite().copied()))
}
