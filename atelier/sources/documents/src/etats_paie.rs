//! Les etats de paie de l'onglet Exports : la periode, le livre de paie et ses trois ecrivains (CSV, XLSX, PDF), le livre
//! detaille, le recapitulatif annuel, la masse salariale, les virements, le prelevement a la source, la reduction
//! generale, les assiettes, les heures et cachets, le cout par spectacle.
//!
//! UN ETAT LIT CE QUE LE MOIS VERSE ET DECLARE (`engagement::etats::verses_du_mois`), par un seul chemin : les paies des
//! engagements valides telles que la DSN du mois les a declarees, celles des engagements importes, dans les mots du
//! moteur (ce que les pieces de l'ancien logiciel en disent : `engagement::importe::Importe::paie`), et les ecarts que la
//! DSN du mois porte d'un mois d'avant. Un engagement en saisie n'est pas paye, il n'y entre pas ; la periode couvre les
//! mois que des engagements touchent, et ceux dont la DSN porte des ecarts. Le PAS se lit par `prelevement::des_paies` ; aucun numero
//! n'est consomme. Un montant que la paie ne dit pas (`PaieDuMois`) est VIDE, pas zero, et le total ne le compte pas.

use socle::grandeurs::SorteDHeures as _;
use droit::assiette::Assiette;
use droit::fiche::Lue as _;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use socle::fichiers::NomDeFichier;
use std::path::PathBuf;
use std::rc::Rc;

use crate::classeur::{Feuille, Style, Vertical, CORPS_DU_CLASSEUR};
use crate::tableaux_export::{OrientationDeLaPage, SourcesDeLEtat};
use socle::ecran::SorteDeRangee;
use serde::Serialize;

use engagement::calcul::Paie;
use droit::contexte::Contexte;
use droit::detail;
use socle::echec::{erreur, Classe};
use socle::date::Jour;
use socle::mois::{Annee, Graphie, Mois, PeriodeDemandee};
use socle::grandeurs::{nulle, Brut, CotisationsDeLEmployeur, CotisationsDuSalarie, CoutEmployeur, DeLaPaie, Grandeur, ImpotPreleve, Montant, NetApresImpot, NetAvantImpot, NetImposable, Notion, PlafondDeLaSecuriteSociale};
use engagement::ligne::PaiementDeLigne;
use crate::prelevement::Prelevement;
use crate::plan_comptable::{EtatDExport, FormatDExport, LogicielComptable, RegroupementDEtat};
use engagement::etats::{PaieDuMois, RemunerationDuMois};
use engagement::variables::{variables_de_la_compagnie, VariablesDeLaCompagnie};
use crate::tableaux_export::{
    au_rang, ecrire as ecrire_tableau, format_possible, jj, libelle_mois, qui, refus, sans_mois, section_du_mois, sections_de, totaliser, colonne as C, ColonneDeTexte, Ligne,
    Section, Tableau, FORMATS_TABLEAU, R, TOTAL_GENERAL,
};

/// D'OU VIENNENT LES PAIES D'UN MOIS DES ETATS. Elle ne s'ecrit nulle part.
///
/// Origine d'un mois des états : d'où viennent les paies d'un mois qu'un état exporte : la saisie, ou l'import seul
/// (l'ancien logiciel l'a payé) ; écrite dans aucun fichier ; que porte `Periode.dispo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrigineDuMois {
    /// Un mois que la saisie touche.
    Saisie,
    /// Un mois que seuls des engagements importes touchent : l'ancien logiciel l'a paye.
    Importe,
    /// Un mois que la saisie ne touche pas, dont la DSN porte des ecarts d'un mois d'avant
    /// (`engagement::etats::PorteursDesCorrections::mois_qui_portent`).
    Ecarts,
}

/// Ce qu'un etat demande : la periode (une seule des trois), le format, ce qui ne sort que sur demande.
#[derive(Clone)]
pub struct Demande {
    pub mois: Option<Mois>,
    pub annee: Option<Annee>,
    pub toutes: bool,
    /// Le regroupement, quand l'etat en demande un.
    pub regroupement: Option<RegroupementDEtat>,
    /// Le format, quand l'etat en a.
    pub format: Option<FormatDExport>,
    pub coordonnees: bool,
    pub ecrire: bool,
    pub logiciel: Option<LogicielComptable>,
    /// Les ecritures par spectacle : la case cochee, oui ; pas cochee, non.
    pub analytique: bool,
    /// Ce qui est parti, que le moteur lit (`envois::journal::departs`) : le prelevement d'une paie declaree se lit dans la
    /// paie que la DSN a declaree (`prelevement::des_paies`).
    pub departs: engagement::departs::Departs,
    /// Les mois qui se corrigent dans la DSN d'un mois suivant, et ce mois (`compagnie::etat_dsn::porteurs_des_corrections`) :
    /// chaque etat compte un ecart dans le mois de la DSN qui le porte (`engagement::etats::verses_du_mois`). Calcules une
    /// fois pour le geste, partages par les demandes qu'un etat se fait (`livre_des_etats`).
    pub porteurs: std::rc::Rc<engagement::etats::PorteursDesCorrections>,
}

// ------------------------------------------------------------------ ou ca s'ecrit

/// `exports/`, et le sous-dossier de l'annee quand il y en a une.
pub fn dossier_exports(ctx: &Contexte, annee: Option<Annee>) -> PathBuf {
    let d = crate::DossierDeTravail::Exports.sous(&ctx.racine);
    match annee {
        Some(a) => d.join(a.to_string()),
        None => d,
    }
}

// ------------------------------------------------------------------ la periode

/// Le dossier des exports de la periode `quand` : `exports/` (toutes les annees) ou `exports/AAAA/`.
fn dossier_de(ctx: &Contexte, quand: &PeriodeDemandee) -> PathBuf {
    match quand {
        PeriodeDemandee::Toutes => dossier_exports(ctx, None),
        PeriodeDemandee::Mois(m) => dossier_exports(ctx, Some(Annee::du_mois(*m))),
        PeriodeDemandee::Annee(a) => dossier_exports(ctx, Some(*a)),
    }
}

const UNE_PERIODE: &str = "Un état se demande pour UNE période : un mois (AAAA-MM), une année (AAAA), ou toutes les années (toutes).";

/// Ce qu'on a demande, les mois qu'on a, et d'ou ils viennent.
pub struct Periode {
    pub dispo: BTreeMap<Mois, OrigineDuMois>,
    pub quand: PeriodeDemandee,
    pub mois: Vec<Mois>,
    pub libelle: String,
}

/// Les mois qu'il y a matiere a exporter : ceux que la saisie touche (`Saisie`), ceux ou seuls des engagements
/// importes ont ete payes (`Importe`), et ceux dont seule la DSN porte des ecarts d'un mois d'avant (`Ecarts`).
pub fn mois_disponibles(ctx: &Contexte, departs: &engagement::departs::Departs, porteurs: &engagement::etats::PorteursDesCorrections) -> R<BTreeMap<Mois, OrigineDuMois>> {
    let mois = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues).and_then(|s| s.mois_saisis(Mois::du_jour(&ctx.aujourdhui))).map_err(|m| m.reclasser(Classe::Illisible))?;
    let mut dispo: BTreeMap<Mois, OrigineDuMois> = porteurs.mois_qui_portent(departs).into_iter().map(|m| (m, OrigineDuMois::Ecarts)).collect();
    dispo.extend(mois_importes(ctx)?.into_iter().map(|m| (m, OrigineDuMois::Importe)));
    dispo.extend(mois.into_iter().map(|m| (m, OrigineDuMois::Saisie)));
    Ok(dispo)
}

/// Les mois ou un engagement importe a ete paye : ce que l'import a lu de ses paies (`engagement::importe`).
pub fn mois_importes(ctx: &Contexte) -> R<BTreeSet<Mois>> {
    let tous = engagement::importe::tous(&ctx.lu).map_err(|m| m.reclasser(Classe::Illisible))?;
    Ok(tous.iter().flat_map(|i| i.paies().keys().copied()).collect())
}

/// Le libelle de la periode d'un etat : un mois, une annee, ou toutes les annees (de la premiere a la derniere de
/// `mois`, quand il y en a).
fn libelle_periode(mois: &[Mois], quand: &PeriodeDemandee) -> String {
    match quand {
        PeriodeDemandee::Mois(m) => libelle_mois(*m),
        PeriodeDemandee::Annee(a) => a.to_string(),
        PeriodeDemandee::Toutes => {
            let annees: BTreeSet<Annee> = mois.iter().map(|m| m.annee()).collect();
            match (annees.first(), annees.last()) {
                (Some(p), Some(d)) if p != d => format!("toutes les années ({} à {})", p, d),
                (Some(p), _) => format!("toutes les années ({})", p),
                _ => "toutes les années".to_string(),
            }
        }
    }
}

impl Periode {
    /// La periode d'un etat : un mois, une annee, ou toutes les annees. `obligatoire` : ses mois sont ceux que la compagnie
    /// a (`mois_pris`), sinon ceux que la demande nomme.
    pub fn nouvelle(ctx: &Contexte, d: &Demande, mois: Option<Mois>, annee: Option<Annee>, toutes: bool, obligatoire: bool) -> R<Periode> {
        Periode::pour(ctx, d, PeriodeDemandee::des_trois(mois, annee, toutes, UNE_PERIODE)?, obligatoire)
    }

    /// La periode `quand`, et les mois qu'il y a matiere a exporter (`mois_disponibles`, avec ce qui est parti de `d`).
    pub fn pour(ctx: &Contexte, d: &Demande, quand: PeriodeDemandee, obligatoire: bool) -> R<Periode> {
        let dispo = mois_disponibles(ctx, &d.departs, &d.porteurs)?;
        let pris: Vec<Mois> = if obligatoire {
            mois_pris(&dispo, &quand)?
        } else {
            match &quand {
                PeriodeDemandee::Mois(m) => vec![*m],
                autre => dispo.keys().copied().filter(|m| autre.contient(*m)).collect(),
            }
        };
        let libelle = libelle_periode(&pris, &quand);
        Ok(Periode { dispo, quand, mois: pris, libelle })
    }

    /// La periode d'une demande (`mois`, `annee`, `toutes`).
    pub fn de(ctx: &Contexte, d: &Demande, obligatoire: bool) -> R<Periode> {
        Periode::nouvelle(ctx, d, d.mois, d.annee, d.toutes, obligatoire)
    }

    pub fn saisis(&self) -> Vec<Mois> {
        self.mois.iter().copied().filter(|m| self.dispo.get(m) == Some(&OrigineDuMois::Saisie)).collect()
    }

    /// Les mois de la periode que seul l'import a payes.
    pub fn importes(&self) -> Vec<Mois> {
        self.mois.iter().copied().filter(|m| self.dispo.get(m) == Some(&OrigineDuMois::Importe)).collect()
    }

    pub fn contient(&self, m: Mois) -> bool {
        self.quand.contient(m)
    }

    /// `Periode.nom` : ce qui entre dans le nom du fichier.
    pub fn nom(&self) -> NomDeFichier {
        self.quand.nom()
    }

    /// `Periode.dossier` : `exports/` (toutes les annees) ou `exports/AAAA/`.
    pub fn dossier(&self, ctx: &Contexte) -> PathBuf {
        dossier_de(ctx, &self.quand)
    }
}

/// Les mois demandes qu'on sait exporter -- et le refus qui dit lequel manque.
fn mois_pris(dispo: &BTreeMap<Mois, OrigineDuMois>, quand: &PeriodeDemandee) -> R<Vec<Mois>> {
    match quand {
        PeriodeDemandee::Toutes => {
            if dispo.is_empty() {
                return Err(RienSurLaPeriode::refus("Aucun engagement : il n'y a pas de livre de paie à faire."));
            }
            Ok(dispo.keys().copied().collect())
        }
        PeriodeDemandee::Mois(m) => {
            if !dispo.contains_key(m) {
                return Err(RienSurLaPeriode::refus(format!("Aucune paie en {} : aucun engagement ne touche ce mois.", m)));
            }
            Ok(vec![*m])
        }
        PeriodeDemandee::Annee(_) => {
            let pris: Vec<Mois> = dispo.keys().copied().filter(|m| quand.contient(*m)).collect();
            if pris.is_empty() {
                return Err(RienSurLaPeriode::refus(format!("Aucune paie en {} : aucun engagement ne touche cette année.", quand.nom())));
            }
            Ok(pris)
        }
    }
}

/// UN ETAT QUI N'A RIEN SUR SA PERIODE : aucun mois a lire (`mois_pris`), ou aucun bulletin dans ses mois (`livre_sur`).
/// Ce n'est pas un probleme, et ce qui lit l'etat pour son compte (`fiche_recapitulative`) le reconnait a ce fait, porte
/// a part du refus (`Echec::forme_a_part`), et le tait. Il ne porte que ce fait (il s'ecrit `{}`) : la route de l'etat
/// rend la phrase, et rien a cote.
#[derive(Debug, Clone, Serialize)]
pub struct RienSurLaPeriode {}

impl RienSurLaPeriode {
    fn refus(phrase: impl Into<String>) -> socle::echec::Echec {
        socle::echec::refus_avec(phrase, socle::echec::APart::forme(RienSurLaPeriode {}))
    }
}

// ------------------------------------------------------------------ les lectures

/// La saisie de `mois` reduite a ses engagements valides, et leurs paies telles qu'elles ont ete validees : ce que
/// lisent les etats et les exports.
pub fn charger_mois(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, mois: Mois, departs: &engagement::departs::Departs) -> R<(engagement::saisie::VueDuMois, Vec<Paie>)> {
    engagement::etats::validees_du_mois(ctx, compagnie, mois, departs)
        .map_err(|m| m.reclasser(Classe::Refuse))?
        .ok_or_else(|| erreur(Classe::Refuse, socle::mots!("{} : aucun engagement ne touche ce mois.", mois)))
}

/// Les paies validees d'un mois, lues une fois par export.
pub struct Lecture<'a> {
    ctx: &'a Contexte,
    compagnie: engagement::variables::VariablesDeLaCompagnie,
    departs: &'a engagement::departs::Departs,
    porteurs: &'a engagement::etats::PorteursDesCorrections,
    paies: HashMap<Mois, Rc<Vec<PaieDuMois>>>,
    pas: HashMap<Mois, Rc<Vec<Option<Prelevement>>>>,
    /// Les paies des mois lus mises de cote (`engagement::etats::PaieDeCote`), dans l'ordre lu.
    a_dire: Vec<engagement::etats::PaieDeCote>,
}

impl<'a> Lecture<'a> {
    pub fn nouvelle(ctx: &'a Contexte, departs: &'a engagement::departs::Departs, porteurs: &'a engagement::etats::PorteursDesCorrections) -> Self {
        Lecture { ctx, compagnie: variables_de_la_compagnie(&ctx.lu), departs, porteurs, paies: HashMap::new(), pas: HashMap::new(), a_dire: Vec::new() }
    }

    /// La porte de la compagnie de l'export.
    pub fn compagnie(&self) -> &engagement::variables::VariablesDeLaCompagnie {
        &self.compagnie
    }

    /// Ce qui est verse et declare dans le mois (`engagement::etats::verses_du_mois`), ecarts portes compris ; les paies
    /// qui ne se rangent pas se disent (`avertissements`).
    pub fn paies(&mut self, mois: Mois) -> R<Rc<Vec<PaieDuMois>>> {
        if !self.paies.contains_key(&mois) {
            let engagement::etats::VersesDuMois { paies, de_cote: a_dire } = engagement::etats::verses_du_mois(self.ctx, &self.compagnie, mois, self.departs, self.porteurs).map_err(socle::echec::Echec::refus_du_mois)?;
            self.a_dire.extend(a_dire);
            self.paies.insert(mois, Rc::new(paies));
        }
        Ok(Rc::clone(&self.paies[&mois]))
    }

    /// CE QUE L'ETAT DIT DES PAIES QU'IL N'A PAS COMPTEES : une phrase par paie des mois lus mise de cote
    /// (`engagement::etats::PaieDeCote::phrase`). L'etat repond avec le reste.
    pub fn avertissements(&self) -> Vec<String> {
        self.a_dire().iter().map(engagement::etats::PaieDeCote::phrase).collect()
    }

    /// Les paies des mois lus mises de cote.
    pub fn a_dire(&self) -> &[engagement::etats::PaieDeCote] {
        &self.a_dire
    }

    /// LES PAIES DU SALARIE `cle` MISES DE COTE, de `du` a `au` (ces mois sont lus) : un calcul de ce
    /// salarie qui a besoin de ses paies de ces mois refuse pour lui seul, en les nommant ; vide : il les a toutes.
    pub fn a_dire_de(&mut self, cle: &droit::contexte::IdSalarie, du: Mois, au: Mois) -> R<Vec<engagement::etats::PaieDeCote>> {
        for m in du.jusqu_a(au) {
            self.paies(m)?;
        }
        Ok(self.a_dire.iter().filter(|a| a.salarie.as_ref() == Some(cle) && du <= a.mois && a.mois <= au).cloned().collect())
    }

    /// Le PAS de chaque paie du mois, par position dans `paies(mois)`.
    pub fn pas(&mut self, mois: Mois) -> R<Rc<Vec<Option<Prelevement>>>> {
        if !self.pas.contains_key(&mois) {
            let paies = self.paies(mois)?;
            let v = crate::prelevement::du_mois(&paies).map_err(socle::echec::Echec::refus_du_mois)?;
            self.pas.insert(mois, Rc::new(v));
        }
        Ok(Rc::clone(&self.pas[&mois]))
    }
}

/// Le titre du spectacle d'une paie, quand elle en a un.
pub fn titre_spectacle(p: &PaieDuMois) -> Option<String> {
    p.spectacle().and_then(|s| s.titre.dite()).cloned()
}

fn nat_libelle(p: &PaieDuMois) -> R<String> {
    Ok(p.engagement().nat().map_err(|m| m.reclasser(Classe::Refuse))?.libelle.clone())
}

// ------------------------------------------------------------------ le livre de paie

/// Les montants du livre de paie, dans son ordre : la notion sous laquelle chacun s'ecrit et se compte quand il manque,
/// ce que chaque ligne en dit, et sa somme dans un cumul.
type Cumulable = (Notion, fn(&LigneLivre) -> Option<Montant>, fn(&CumulDuLivre) -> SommeDuLivre<Montant>);

/// Un montant du livre : sa notion est celle du type que son champ porte.
macro_rules! cumulable {
    ($champ:ident: $notion:ident) => {
        ($notion::NOTION, |l: &LigneLivre| l.$champ.map($notion::montant), |c: &CumulDuLivre| c.$champ.en_euros($notion::montant))
    };
}

const CUMULABLES: [Cumulable; 7] = [
    cumulable!(brut: Brut),
    cumulable!(cotisations_salariales: CotisationsDuSalarie),
    cumulable!(cotisations_patronales: CotisationsDeLEmployeur),
    cumulable!(net_imposable: NetImposable),
    cumulable!(net_a_payer: NetAvantImpot),
    cumulable!(pas: ImpotPreleve),
    cumulable!(cout_employeur: CoutEmployeur),
];

/// LA SOMME D'UN MONTANT DU LIVRE SUR DES LIGNES : ce que portent celles qui le disent, et combien le disent (les pieces
/// d'une paie importee peuvent le taire ; une somme que nulle ligne ne dit est zero, dite par aucune).
#[derive(Clone, Copy, Debug)]
pub struct SommeDuLivre<N> {
    pub montant: N,
    pub dite: usize,
}

impl<N: std::ops::AddAssign> SommeDuLivre<N> {
    fn ajouter(&mut self, m: Option<N>) {
        if let Some(m) = m {
            self.montant += m;
            self.dite += 1;
        }
    }

    /// La somme, quand une ligne au moins la dit.
    pub fn si_dite(self) -> Option<N> {
        (self.dite > 0).then_some(self.montant)
    }

    fn en_euros(self, montant: fn(N) -> Montant) -> SommeDuLivre<Montant> {
        SommeDuLivre { montant: montant(self.montant), dite: self.dite }
    }
}

/// La somme, dans la colonne de sa notion, quand une ligne au moins la dit.
fn poser_la_somme<N: DeLaPaie + std::ops::AddAssign>(ligne: &mut Ligne, s: SommeDuLivre<N>) {
    if let Some(v) = s.si_dite() {
        ligne.de_la_paie(v);
    }
}

#[derive(Clone, Debug)]
pub struct CumulDuLivre {
    pub lignes: usize,
    pub bulletins: usize,
    pub brut: SommeDuLivre<Brut>,
    pub cotisations_salariales: SommeDuLivre<CotisationsDuSalarie>,
    pub cotisations_patronales: SommeDuLivre<CotisationsDeLEmployeur>,
    pub net_imposable: SommeDuLivre<NetImposable>,
    pub net_a_payer: SommeDuLivre<NetAvantImpot>,
    pub pas: SommeDuLivre<ImpotPreleve>,
    pub cout_employeur: SommeDuLivre<CoutEmployeur>,
}

impl CumulDuLivre {
    /// Le cumul d'aucune ligne.
    pub const VIDE: CumulDuLivre = CumulDuLivre {
        lignes: 0,
        bulletins: 0,
        brut: SommeDuLivre { montant: Brut::ZERO, dite: 0 },
        cotisations_salariales: SommeDuLivre { montant: CotisationsDuSalarie::ZERO, dite: 0 },
        cotisations_patronales: SommeDuLivre { montant: CotisationsDeLEmployeur::ZERO, dite: 0 },
        net_imposable: SommeDuLivre { montant: NetImposable::ZERO, dite: 0 },
        net_a_payer: SommeDuLivre { montant: NetAvantImpot::ZERO, dite: 0 },
        pas: SommeDuLivre { montant: ImpotPreleve::ZERO, dite: 0 },
        cout_employeur: SommeDuLivre { montant: CoutEmployeur::ZERO, dite: 0 },
    };

    fn ajouter(&mut self, l: &LigneLivre) {
        self.lignes += 1;
        if l.ecart_de.is_none() {
            self.bulletins += 1;
        }
        self.brut.ajouter(l.brut);
        self.cotisations_salariales.ajouter(l.cotisations_salariales);
        self.cotisations_patronales.ajouter(l.cotisations_patronales);
        self.net_imposable.ajouter(l.net_imposable);
        self.net_a_payer.ajouter(l.net_a_payer);
        self.pas.ajouter(l.pas);
        self.cout_employeur.ajouter(l.cout_employeur);
    }

    /// Le cumul des `lignes`.
    pub fn des<'l>(lignes: impl IntoIterator<Item = &'l LigneLivre>) -> CumulDuLivre {
        let mut c = CumulDuLivre::VIDE;
        for l in lignes {
            c.ajouter(l);
        }
        c
    }
}

/// Le cumul des `lignes` sous chaque cle que `cle` leur donne, dans l'ordre ou les lignes les rencontrent ; une ligne sans
/// cle (`None`) n'entre dans aucun.
pub fn cumuls_par<'l, K: PartialEq>(lignes: impl IntoIterator<Item = &'l LigneLivre>, cle: impl Fn(&LigneLivre) -> Option<K>) -> Vec<(K, CumulDuLivre)> {
    let mut out: Vec<(K, CumulDuLivre)> = Vec::new();
    for l in lignes {
        let Some(k) = cle(l) else { continue };
        match out.iter_mut().find(|(x, _)| *x == k) {
            Some((_, c)) => c.ajouter(l),
            None => {
                let mut c = CumulDuLivre::VIDE;
                c.ajouter(l);
                out.push((k, c));
            }
        }
    }
    out
}

/// Le cumul sous la cle `k` parmi `cumuls` ; celui d'aucune ligne quand aucune ne la porte.
pub fn cumul_de<K: PartialEq>(cumuls: &[(K, CumulDuLivre)], k: &K) -> CumulDuLivre {
    match cumuls.iter().find(|(x, _)| x == k) {
        Some((_, c)) => c.clone(),
        None => CumulDuLivre::VIDE,
    }
}

/// `LigneLivre` : un bulletin, vu du livre de paie.
#[derive(Clone, Debug)]
pub struct LigneLivre {
    pub mois: Mois,
    pub salarie: String,
    pub cle_salarie: droit::contexte::IdSalarie,
    /// Le numero du contrat, quand il est ecrit (un mois produit l'a fige).
    pub contrat: Option<engagement::numeros::NumeroContrat>,
    /// Le libelle de sa nature de contrat.
    pub libelle_nature: String,
    /// Le titre du spectacle ; vide (`""`) sans spectacle, tant que `fiche_recapitulative` le lit en texte.
    pub spectacle: String,
    pub brut: Option<Brut>,
    pub cotisations_salariales: Option<CotisationsDuSalarie>,
    pub cotisations_patronales: Option<CotisationsDeLEmployeur>,
    pub net_imposable: Option<NetImposable>,
    pub net_a_payer: Option<NetAvantImpot>,
    pub pas: Option<ImpotPreleve>,
    /// CE QUI PART AU SALARIE : d'une paie, son net a payer, son prelevement deduit (vide quand le bulletin ne dit pas
    /// son net) ; d'un ecart, ce qu'il verse (`engagement::etats::EcartDeclare::a_verser`, le meme que le bulletin
    /// rectificatif), negatif pour un trop-verse. L'etat des virements le lit ; il ne s'ecrit pas au livre.
    pub a_verser: Option<Montant>,
    /// La ligne est un ecart qui reprend un trop-verse (`engagement::etats::EcartDeclare::indu`) : ce qu'elle verse est a
    /// recuperer sur le salarie. L'etat des virements le lit ; il ne s'ecrit pas au livre.
    pub indu: bool,
    pub cout_employeur: Option<CoutEmployeur>,
    /// Le jour du versement (`Engagement::versement_dit`) ; vide pour une paie importee dont les pieces ne le disent pas.
    pub verse_le: Option<Jour>,
    /// Le mois d'origine, quand la ligne est un ecart que la DSN de son mois porte (`engagement::etats::EcartDeclare`) :
    /// ses montants sont la difference avec ce qui a ete declare et paye dans ce mois-la.
    pub ecart_de: Option<Mois>,
    pub nir: Option<droit::fiche::Nir>,
    pub date_naissance: Option<Jour>,
    pub adresse: Option<String>,
}

/// LES TOTAUX D'UN GROUPE DU LIVRE : le cumul de ses lignes, et les colonnes
/// que des lignes taisent, dans l'ordre ou on l'a vu.
#[derive(Clone, Debug)]
pub struct Totaux {
    cumul: CumulDuLivre,
    taisent: Vec<(Notion, fn(&CumulDuLivre) -> SommeDuLivre<Montant>)>,
}

impl Totaux {
    /// Les totaux des `lignes`.
    fn des(lignes: &[&LigneLivre]) -> Totaux {
        let mut taisent: Vec<(Notion, fn(&CumulDuLivre) -> SommeDuLivre<Montant>)> = Vec::new();
        for l in lignes {
            for (c, montant, somme) in CUMULABLES {
                if montant(l).is_none() && !taisent.iter().any(|(k, _)| *k == c) {
                    taisent.push((c, somme));
                }
            }
        }
        Totaux { cumul: CumulDuLivre::des(lignes.iter().copied()), taisent }
    }

    /// Combien de bulletins.
    pub fn bulletins(&self) -> usize {
        self.cumul.bulletins
    }

    /// Combien de lignes taisent chaque colonne qu'une ligne au moins tait, dans l'ordre ou on l'a vu.
    pub fn inconnus(&self) -> Vec<(Notion, usize)> {
        self.taisent.iter().map(|(c, somme)| (*c, self.cumul.lignes - somme(&self.cumul).dite)).collect()
    }

    /// Le total de la somme `s` de ce cumul, ou `None` quand AUCUNE de ses lignes ne la dit.
    fn total(&self, s: SommeDuLivre<Montant>) -> Option<Montant> {
        (s.dite > 0 || self.cumul.lignes == 0).then_some(s.montant)
    }
}

impl Totaux {
    /// Le nombre de bulletins, dit (« 3 bulletins »).
    pub fn bulletins_dit(&self) -> String {
        let bulletins = self.bulletins();
        format!("{} {}", bulletins, if bulletins == 1 { "bulletin" } else { "bulletins" })
    }

    /// La somme de chaque montant du livre, dite, dans l'ordre de ses colonnes (`CUMULABLES`).
    pub fn sommes_dites(&self) -> Vec<String> {
        CUMULABLES.iter().map(|(_, _, somme)| socle::texte::chiffres_en_euros(somme(&self.cumul).montant)).collect()
    }
}

impl LigneLivre {
    /// Les montants de la ligne, dans l'ordre des colonnes du livre (`CUMULABLES`) ; vide, celui qu'elle ne dit pas.
    pub fn montants(&self) -> Vec<Option<Montant>> {
        CUMULABLES.iter().map(|(_, montant, _)| montant(self)).collect()
    }

    /// La nature, telle que le livre l'ecrit : celle d'un ecart dit son mois d'origine (« CDDU, écart de septembre 2026 »).
    pub fn nature_dite(&self) -> String {
        match self.ecart_de {
            Some(m) => format!("{}, écart {}", self.libelle_nature, socle::texte::de(&m.libelle(socle::mois::Graphie::Accentuee))),
            None => self.libelle_nature.clone(),
        }
    }
}

/// Un groupe du livre : son libelle, celui de son sous-total (`total_dit`), ses lignes, ses totaux.
#[derive(Debug)]
pub struct Groupe {
    pub libelle: String,
    pub total_dit: String,
    pub lignes: Vec<LigneLivre>,
    pub totaux: Totaux,
}

/// LE LIVRE DE PAIE d'une periode, et le fichier ecrit.
#[derive(Debug)]
pub struct LivreDePaie {
    pub periode: String,
    pub mois: Vec<Mois>,
    pub regroupement: RegroupementDEtat,
    pub groupes: Vec<Groupe>,
    pub totaux: Totaux,
    pub coordonnees: bool,
    pub format: FormatDExport,
    pub fichier: Option<PathBuf>,
    /// Ce que le livre dit, dont chaque paie qu'il ne compte pas (`engagement::etats::PaieDeCote::phrase`) : la route le
    /// dit une fois, dans le rang du titre de son ecran (`routes::archives::exporter`).
    pub avertissements: Vec<String>,
}

/// `REGROUPEMENTS`.
/// Ce qu'une demande dit, dans la phrase de son refus : son texte, rien quand elle ne dit rien (« « » »).
fn ecrit_ou_vide<T: std::fmt::Display>(v: Option<T>) -> String {
    match v {
        Some(v) => v.to_string(),
        None => String::new(),
    }
}

/// Le refus d'un regroupement que le livre de paie n'a pas.
fn regroupement_inconnu(r: Option<RegroupementDEtat>) -> socle::echec::Echec {
    socle::refus!("Regroupement inconnu : « {} ». Les regroupements possibles sont mois, salarié, spectacle.", ecrit_ou_vide(r))
}

fn regroupement_lisible(r: RegroupementDEtat) -> &'static str {
    match r {
        RegroupementDEtat::Salarie => "par salarié",
        RegroupementDEtat::Mois => "par mois",
        RegroupementDEtat::Spectacle => "par spectacle",
        RegroupementDEtat::Organisme => "par organisme",
    }
}

/// Le NIR, la date de naissance et l'adresse (la forme lisible quand la fiche la porte, la declaree sinon) d'une fiche,
/// quand le livre porte les coordonnees ; chacune vide quand la fiche ne la dit pas.
fn coordonnees_de(s: &droit::fiche::ChampsSalarie, coordonnees: bool) -> (Option<droit::fiche::Nir>, Option<Jour>, Option<String>) {
    if !coordonnees {
        return (None, None, None);
    }
    (s.nir.dite().cloned(), s.date_naissance.dite().copied(), s.adresse_affichage.clone().or_else(|| s.adresse.en_texte()))
}

/// Les lignes du livre pour un mois (`engagement::etats::verses_du_mois` : les paies declarees ou ecrites des engagements
/// valides, celles que l'import a lues, puis les ecarts que la DSN du mois porte), ce qu'il a fallu taire, si ses numeros de contrat sont tous ecrits, et les paies
/// qu'il ne compte pas (`engagement::etats::PaieDeCote`, en phrases). Un montant que les pieces d'une paie importee ne
/// disent pas reste vide (`PaieDuMois`) ; aucun numero n'est invente.
fn lignes_du_mois(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, mois: Mois, coordonnees: bool, departs: &engagement::departs::Departs, porteurs: &engagement::etats::PorteursDesCorrections) -> R<(Vec<LigneLivre>, Vec<String>, bool, Vec<engagement::etats::PaieDeCote>)> {
    if engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.vue_du_mois(mois)?.is_none() && !mois_importes(ctx)?.contains(&mois) && !porteurs.mois_qui_portent(departs).contains(&mois) {
        return Err(erreur(Classe::Refuse, socle::mots!("{} : aucun engagement ne touche ce mois.", mois)));
    }
    let engagement::etats::VersesDuMois { paies, de_cote: a_dire } = engagement::etats::verses_du_mois(ctx, compagnie, mois, departs, porteurs).map_err(socle::echec::Echec::refus_du_mois)?;
    let pas = crate::prelevement::du_mois(&paies).map_err(socle::echec::Echec::refus_du_mois)?;
    let (mut lignes, mut sans_pas) = (Vec::new(), Vec::new());
    for (p, r) in paies.iter().zip(pas.iter()) {
        if r.is_none() && p.validee().is_some() {
            sans_pas.push(ctx.nomme(&p.salarie().id));
        }
        let s = p.salarie();
        let (nir, date_naissance, adresse) = coordonnees_de(s, coordonnees);
        let e = p.engagement();
        let pas_retenu = r.as_ref().map(|v| v.impot_retenu().au_centime());
        let net_a_payer = p.net_a_payer().map(NetAvantImpot::au_centime);
        let a_verser = match p.ecart() {
            Some(x) => Some(x.a_verser().au_centime()),
            None => net_a_payer.map(NetAvantImpot::montant).map(|n| match pas_retenu {
                Some(pr) => n - pr.montant(),
                None => n,
            }),
        };
        lignes.push(LigneLivre {
            mois,
            salarie: qui(s)?,
            cle_salarie: s.id.clone(),
            contrat: e.numero.clone(),
            libelle_nature: nat_libelle(p)?,
            // `fiche_recapitulative` lit encore le titre en texte : vide sans spectacle.
            spectacle: titre_spectacle(p).into_iter().collect(),
            brut: p.brut().map(Brut::au_centime),
            cotisations_salariales: p.total_sal().map(CotisationsDuSalarie::au_centime),
            cotisations_patronales: p.total_pat().map(CotisationsDeLEmployeur::au_centime),
            net_imposable: p.net_imposable().map(NetImposable::au_centime),
            net_a_payer,
            pas: pas_retenu,
            a_verser,
            indu: p.ecart().is_some_and(engagement::etats::EcartDeclare::indu),
            cout_employeur: p.cout_employeur().map(CoutEmployeur::au_centime),
            // Une paie importee : ce que ses pieces disent ; un ecart, le dernier jour du mois de la DSN qui le porte,
            // celui que cette DSN declare pour son versement (`declarations::dsn`, `bloc_regularisation`) ; une paie du
            // logiciel a toujours son jour.
            verse_le: match (p.importee(), p.ecart()) {
                (Some(_), _) => e.versement_dit()?,
                (None, Some(x)) => Some(x.porteur.dernier_jour()),
                (None, None) => Some(e.date_du_versement()?),
            },
            ecart_de: p.ecart().map(|x| x.mois_origine),
            nir,
            date_naissance,
            adresse,
        });
    }
    // Ses numeros de contrat sont ecrits quand chaque engagement est valide, ou que la DSN de l'ancien logiciel les a donnes.
    let figes = paies.iter().all(|p| p.engagement().numero.is_some());
    Ok((lignes, sans_pas, figes, a_dire))
}

/// Les lignes en groupes, chacun avec son sous-total. L'ordre DANS un groupe est chronologique puis
/// alphabetique : deux editions de la meme periode donnent le meme fichier.
fn grouper(lignes: &[LigneLivre], regroupement: RegroupementDEtat) -> R<Vec<Groupe>> {
    // Le livre ne se regroupe pas par organisme (`livre_de_paie` le refuse avant).
    if regroupement == RegroupementDEtat::Organisme {
        return Err(regroupement_inconnu(Some(regroupement)));
    }
    // Par mois, la cle est le mois ; sinon, le salarie ou le spectacle.
    let cle = |l: &LigneLivre| -> (Option<Mois>, String) {
        match regroupement {
            RegroupementDEtat::Salarie => (None, l.salarie.clone()),
            RegroupementDEtat::Mois => (Some(l.mois), String::new()),
            RegroupementDEtat::Spectacle | RegroupementDEtat::Organisme => {
                if l.spectacle.is_empty() {
                    (None, "(sans spectacle)".to_string())
                } else {
                    (None, l.spectacle.clone())
                }
            }
        }
    };
    let dedans = |l: &LigneLivre| -> (String, String, Option<engagement::numeros::NumeroContrat>) {
        match regroupement {
            RegroupementDEtat::Salarie => (l.mois.to_string(), l.spectacle.clone(), l.contrat.clone()),
            RegroupementDEtat::Mois => (au_rang(&l.salarie), l.spectacle.clone(), l.contrat.clone()),
            RegroupementDEtat::Spectacle | RegroupementDEtat::Organisme => (l.mois.to_string(), au_rang(&l.salarie), l.contrat.clone()),
        }
    };
    let mut paquets: BTreeMap<(Option<Mois>, String, String), Vec<LigneLivre>> = BTreeMap::new();
    for l in lignes {
        let (m, k) = cle(l);
        paquets.entry((m, au_rang(&k), k)).or_default().push(l.clone());
    }
    let mut out = Vec::new();
    for ((m, _, k), mut v) in paquets {
        v.sort_by_cached_key(|l| dedans(l));
        let refs: Vec<&LigneLivre> = v.iter().collect();
        let totaux = Totaux::des(&refs);
        // Groupe par mois : il se nomme par son mois ; sinon par sa cle (le salarie, le spectacle).
        let libelle = match m {
            Some(m) => libelle_mois(m),
            None => k,
        };
        out.push(Groupe { total_dit: format!("Total {}", libelle), libelle, lignes: v, totaux });
    }
    Ok(out)
}

/// Le livre de paie d'UNE periode (un mois, une annee ou toutes), au format et dans le regroupement demandes.
pub fn livre_de_paie(ctx: &Contexte, d: &Demande) -> R<LivreDePaie> {
    Ok(livre_lu(ctx, &variables_de_la_compagnie(&ctx.lu), d)?.0)
}

/// Le livre de paie (`livre_de_paie`), et les paies qu'il ne compte pas (`engagement::etats::PaieDeCote`,
/// que ses avertissements disent chacune).
fn livre_lu(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, d: &Demande) -> R<(LivreDePaie, Vec<engagement::etats::PaieDeCote>)> {
    let quand = PeriodeDemandee::des_trois(
        d.mois,
        d.annee,
        d.toutes,
        "Un livre de paie se demande pour UNE période : un mois (AAAA-MM), une année (AAAA), ou toutes les années (toutes).",
    )?;
    let format = match d.format {
        Some(f @ (FormatDExport::Csv | FormatDExport::Xlsx | FormatDExport::Pdf)) => f,
        autre => return Err(socle::refus!("Format inconnu : « {} ». Les formats possibles sont csv, pdf, xlsx.", ecrit_ou_vide(autre))),
    };
    let regroupement = match d.regroupement {
        Some(r @ (RegroupementDEtat::Salarie | RegroupementDEtat::Mois | RegroupementDEtat::Spectacle)) => r,
        autre => return Err(regroupement_inconnu(autre)),
    };
    let p = Periode::pour(ctx, d, quand, true)?;
    livre_sur(ctx, compagnie, d, &p, format, regroupement)
}

/// Le livre des mois de `p`, et d'eux seuls : la periode recue dit les mois lus, a un seul endroit. Ce qui est parti, les
/// coordonnees et l'ecriture se lisent dans `d`.
fn livre_sur(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, d: &Demande, p: &Periode, format: FormatDExport, regroupement: RegroupementDEtat) -> R<(LivreDePaie, Vec<engagement::etats::PaieDeCote>)> {
    let (mut lignes, mut avert, mut sans_pas, mut sans_numeros) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut a_dire: Vec<engagement::etats::PaieDeCote> = Vec::new();
    for &m in &p.mois {
        let (l_m, sans, figes, non_comptees) = lignes_du_mois(ctx, compagnie, m, d.coordonnees, &d.departs, &d.porteurs)?;
        lignes.extend(l_m);
        sans_pas.extend(sans);
        a_dire.extend(non_comptees);
        if !figes {
            sans_numeros.push(m.to_string());
        }
    }
    // Des paies que le livre ne compte pas encore (`PaieDeCote`) : il repond, vide s'il le faut, et dit pourquoi.
    if lignes.is_empty() && a_dire.is_empty() {
        return Err(RienSurLaPeriode::refus("Aucun bulletin sur la période : rien à porter au livre de paie."));
    }
    avert.extend(a_dire.iter().map(engagement::etats::PaieDeCote::phrase));
    if !sans_numeros.is_empty() {
        avert.push(format!(
            "Numéros de contrat absents pour {} : ces mois n'ont pas été produits par PuppetPaie, rien n'y a été figé. La colonne Contrat reste vide plutôt que de porter un numéro qui n'a jamais été déclaré.",
            sans_numeros.join(", ")
        ));
    }
    if !sans_pas.is_empty() {
        let uniques: BTreeSet<&String> = sans_pas.iter().collect();
        avert.push(format!(
            "Prélèvement à la source inconnu pour {} ({}) : aucun taux DGFiP reçu et le barème de l'année ne porte pas la grille par défaut. La colonne reste vide et le total du PAS ne les compte pas.",
            socle::ecran::compte(sans_pas.len(), "bulletin", "bulletins"),
            uniques.into_iter().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    if d.coordonnees {
        avert.push("Ce fichier porte le NIR, la date de naissance et l'adresse des salariés : il reste dans le dossier de la compagnie, et ne s'envoie qu'à qui en a besoin.".to_string());
    }
    let groupes = grouper(&lignes, regroupement)?;
    let refs: Vec<&LigneLivre> = lignes.iter().collect();
    let mut livre = LivreDePaie {
        periode: p.libelle.clone(),
        mois: p.mois.clone(),
        regroupement,
        groupes,
        totaux: Totaux::des(&refs),
        coordonnees: d.coordonnees,
        format,
        fichier: None,
        avertissements: avert,
    };
    if d.ecrire {
        livre.fichier = Some(ecrire_livre(ctx, &livre, &p.quand)?);
    }
    Ok((livre, a_dire))
}

/// LE NOM D'UN FICHIER D'EXPORT, ecrit en Rust : autour de la periode (`Periode::nom`, `PeriodeDemandee::nom`, une annee), ou fixe
/// (`COMPTES.TXT`, qu'EBP cherche sous ce nom-la, a cote des ecritures).
pub enum NomDExport {
    Autour(NomDeFichier, NomDeFichier),
    Fixe(NomDeFichier),
}

impl NomDExport {
    /// Le nom autour de la periode : `avant<periode>apres`.
    pub const fn autour(avant: &'static str, apres: &'static str) -> NomDExport {
        NomDExport::Autour(NomDeFichier::du_moteur(avant), NomDeFichier::du_moteur(apres))
    }

    /// Le nom du fichier de la periode `periode`.
    pub fn de(&self, periode: &NomDeFichier) -> NomDeFichier {
        match self {
            NomDExport::Autour(avant, apres) => avant.suivi_de(periode).suivi_de(apres),
            NomDExport::Fixe(nom) => nom.clone(),
        }
    }
}

/// Ecrit le livre dans `exports/AAAA/livre-de-paie-<periode>-<regroupement>[-coordonnees].<ext>`.
fn ecrire_livre(ctx: &Contexte, livre: &LivreDePaie, quand: &PeriodeDemandee) -> R<PathBuf> {
    let dossier = dossier_de(ctx, quand);
    std::fs::create_dir_all(&dossier).map_err(|e| socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque))?;
    let octets = match livre.format {
        FormatDExport::Csv => csv_livre(livre),
        FormatDExport::Xlsx => xlsx_livre(livre)?,
        FormatDExport::Pdf => pdf_livre(ctx, livre)?,
        autre => return Err(socle::refus!("Format inconnu : « {} ». Les formats possibles sont csv, pdf, xlsx.", autre)),
    };
    let groupe = const { NomDeFichier::du_moteur("-") }.suivi_de(&livre.regroupement.nom());
    let groupe = match livre.coordonnees {
        true => groupe.suivi_de(&const { NomDeFichier::du_moteur("-coordonnees") }),
        false => groupe,
    };
    let nom = NomDExport::Autour(const { NomDeFichier::du_moteur("livre-de-paie-") }, groupe.avec_l_extension(&livre.format.nom())).de(&quand.nom());
    let chemin = dossier.join(nom);
    std::fs::write(&chemin, octets).map_err(|e| socle::echec::du_disque(&chemin, &e).reclasser(Classe::Disque))?;
    Ok(chemin)
}

// --------------------------------------------------- les ecrivains du livre de paie

/// Les noms des montants du livre, dans son ordre : ceux de leurs notions. Ils s'alignent a droite au PDF et se formatent en euros
/// au classeur.
pub fn montants_du_livre() -> [&'static str; 7] {
    CUMULABLES.map(|(notion, _, _)| notion.nom())
}

/// `colonnes(livre)` : l'en-tete, dans l'ordre.
fn colonnes_livre(livre: &LivreDePaie) -> Vec<&'static str> {
    let mut c = vec!["Mois", "Salarié"];
    if livre.coordonnees {
        c.extend(["NIR", "Date de naissance", "Adresse"]);
    }
    c.extend(["Contrat", "Nature", "Spectacle"]);
    c.extend(montants_du_livre());
    c
}

/// Une cellule du livre : un texte (ou son absence), un montant (ou son absence).
#[derive(Clone)]
enum CelL {
    T(String),
    Vide,
    M(Option<Montant>),
}

fn cellules(l: &LigneLivre, coordonnees: bool) -> Vec<CelL> {
    let t = |s: &str| CelL::T(s.to_string());
    let o = |s: &Option<String>| match s {
        Some(x) => CelL::T(x.clone()),
        None => CelL::Vide,
    };
    let mut c = vec![t(&l.mois.to_string()), t(&l.salarie)];
    if coordonnees {
        c.extend([o(&l.nir.as_ref().map(ToString::to_string)),o(&l.date_naissance.map(|j| j.iso())), o(&l.adresse)]);
    }
    c.extend([o(&l.contrat.as_ref().map(ToString::to_string)), t(&l.nature_dite()), t(&l.spectacle)]);
    c.extend(CUMULABLES.iter().map(|(_, montant, _)| CelL::M(montant(l))));
    c
}

fn cellules_totaux(tot: &Totaux, libelle: &str, coordonnees: bool) -> Vec<CelL> {
    let t = |s: &str| CelL::T(s.to_string());
    let mut c = vec![t(""), t(libelle)];
    if coordonnees {
        c.extend([t(""), t(""), t("")]);
    }
    c.extend([CelL::T(format!("{} bulletin(s)", tot.bulletins())), t(""), t("")]);
    c.extend(CUMULABLES.iter().map(|(_, _, somme)| CelL::M(tot.total(somme(&tot.cumul)))));
    c
}

/// Les lignes du livre dans l'ordre d'ecriture : (cellules, ce qu'est la rangee).
fn rangees_livre(livre: &LivreDePaie) -> Vec<(Vec<CelL>, SorteDeRangee)> {
    let mut out = Vec::new();
    for g in &livre.groupes {
        for l in &g.lignes {
            out.push((cellules(l, livre.coordonnees), SorteDeRangee::Ligne));
        }
        out.push((cellules_totaux(&g.totaux, &format!("Total {}", g.libelle), livre.coordonnees), SorteDeRangee::SousTotal));
    }
    out.push((cellules_totaux(&livre.totaux, TOTAL_GENERAL, livre.coordonnees), SorteDeRangee::TotalGeneral));
    out
}

fn titre_livre(livre: &LivreDePaie) -> String {
    format!("Livre de paie — {}, {}", livre.periode, regroupement_lisible(livre.regroupement))
}

/// `csv_livre` : point-virgule, virgule decimale, UTF-8 avec BOM.
pub fn csv_livre(livre: &LivreDePaie) -> Vec<u8> {
    let mut s = String::from("\u{feff}");
    let ligne = |s: &mut String, c: &[String]| s.push_str(&socle::csv::ligne(c, ';'));
    let texte = |c: &CelL| -> String {
        match c {
            CelL::T(t) => t.clone(),
            CelL::Vide | CelL::M(None) => String::new(),
            CelL::M(Some(d)) => socle::texte::a_virgule(*d),
        }
    };
    ligne(&mut s, &[titre_livre(livre)]);
    ligne(&mut s, &[]);
    ligne(&mut s, &colonnes_livre(livre).iter().map(|c| c.to_string()).collect::<Vec<_>>());
    for g in &livre.groupes {
        for l in &g.lignes {
            ligne(&mut s, &cellules(l, livre.coordonnees).iter().map(texte).collect::<Vec<_>>());
        }
        ligne(&mut s, &cellules_totaux(&g.totaux, &format!("Total {}", g.libelle), livre.coordonnees).iter().map(texte).collect::<Vec<_>>());
        ligne(&mut s, &[]);
    }
    ligne(&mut s, &cellules_totaux(&livre.totaux, TOTAL_GENERAL, livre.coordonnees).iter().map(texte).collect::<Vec<_>>());
    for a in &livre.avertissements {
        ligne(&mut s, &[]);
        ligne(&mut s, &[format!("! {}", a)]);
    }
    s.into_bytes()
}

/// `xlsx_livre` : une feuille, les colonnes en place, les montants en nombres (le comptable les additionne).
pub fn xlsx_livre(livre: &LivreDePaie) -> R<Vec<u8>> {
    let mut ws = Feuille::nouvelle("Livre de paie");
    ws.texte(0, 0, titre_livre(livre), &Style::gras(13));
    let cl = colonnes_livre(livre);
    let entete = Style { gras: true, retour_a_la_ligne: true, vertical: Some(Vertical::Centre), ..Style::CLASSEUR };
    for (i, c) in cl.iter().enumerate() {
        ws.texte(2, i as u16, *c, &entete);
    }
    let mut ligne: u32 = 3;
    let ecrire_rang = |ws: &mut Feuille, cel: &[CelL], gras: bool, corps: u32, ligne: u32| {
        for (i, c) in cel.iter().enumerate() {
            let style = Style { gras, corps, ..Style::CLASSEUR };
            match c {
                CelL::T(t) => {
                    if !t.is_empty() {
                        ws.texte(ligne, i as u16, t.clone(), &style);
                    }
                }
                CelL::Vide | CelL::M(None) => {}
                CelL::M(Some(d)) => {
                    let style = Style { format: montants_du_livre().contains(&cl[i]).then_some("# ##0.00 \u{20ac}"), ..style };
                    ws.nombre(ligne, i as u16, *d, &style);
                }
            }
        }
    };
    for g in &livre.groupes {
        for l in &g.lignes {
            ecrire_rang(&mut ws, &cellules(l, livre.coordonnees), false, CORPS_DU_CLASSEUR, ligne);
            ligne += 1;
        }
        ecrire_rang(&mut ws, &cellules_totaux(&g.totaux, &format!("Total {}", g.libelle), livre.coordonnees), true, CORPS_DU_CLASSEUR, ligne);
        ligne += 2;
    }
    ecrire_rang(&mut ws, &cellules_totaux(&livre.totaux, TOTAL_GENERAL, livre.coordonnees), true, 12, ligne);
    ligne += 1;
    for a in &livre.avertissements {
        ligne += 1;
        ws.texte(ligne, 0, format!("! {}", a), &Style::CLASSEUR);
        ligne += 1;
    }
    for (i, nom) in cl.iter().enumerate() {
        ws.largeur(i as u16, i as u16, if ["Salarié", "Adresse", "Spectacle"].contains(nom) { 34 } else { 16 });
    }
    ws.figer(3);
    ws.octets()
}

/// `pdf_livre` : A4 paysage, l'en-tete des colonnes a chaque page, un pied qui numerote.
pub fn pdf_livre(ctx: &Contexte, livre: &LivreDePaie) -> R<Vec<u8>> {
    let cel = |c: &CelL| -> String {
        match c {
            CelL::T(t) => t.clone(),
            CelL::Vide => String::new(),
            CelL::M(None) => "—".to_string(),
            CelL::M(Some(d)) => socle::texte::a_virgule(*d),
        }
    };
    let rangs: Vec<(Vec<String>, SorteDeRangee)> = rangees_livre(livre).iter().map(|(c, g)| (c.iter().map(cel).collect(), *g)).collect();
    let entetes: Vec<(String, bool)> = colonnes_livre(livre).iter().map(|c| (c.to_string(), montants_du_livre().contains(c))).collect();
    // Le nom d'usage (pas la raison sociale).
    let nom = ctx.entreprise.nom_affichage.remplie();
    let sous = format!("{} — {}{}", livre.periode, regroupement_lisible(livre.regroupement), if livre.coordonnees { " — avec les coordonnées des salariés" } else { "" });
    let d = crate::tableaux_export::description_pdf(
        "Livre de paie",
        &livre.periode,
        nom,
        &sous,
        &format!("Livre de paie — {}", livre.periode),
        &entetes,
        &rangs,
        &livre.avertissements,
        &[],
        OrientationDeLaPage::Paysage,
    );
    crate::tableaux_export::pdf_fabrique(&d)
}

// ------------------------------------------------------------------ _finir, _sections

/// Le format, les totaux, puis -- si on ecrit -- le fichier `<nom>-<periode>.<ext>` dans le dossier
/// de la periode (celui d'`exports/` sans periode).
pub fn finir(ctx: &Contexte, t: &mut Tableau, p: Option<&Periode>, nom: &str, format: Option<FormatDExport>, ecrire: bool) -> R<()> {
    finir_sous(ctx, t, p, nom, format, ecrire, TOTAL_GENERAL)
}

/// `finir`, le total general sous le libelle `total` (l'etat des virements y dit combien il en compte).
fn finir_sous(ctx: &Contexte, t: &mut Tableau, p: Option<&Periode>, nom: &str, format: Option<FormatDExport>, ecrire: bool, total: &str) -> R<()> {
    t.format = format_possible(format, &FORMATS_TABLEAU)?;
    totaliser(t, total);
    if ecrire {
        ecrire_fini(ctx, t, p, nom)?;
    }
    Ok(())
}

/// L'ecriture d'un tableau fini : `tb.ecrire(t, dossier, "<nom>-<periode>" ou "<nom>", ctx)`.
pub fn ecrire_fini(ctx: &Contexte, t: &mut Tableau, p: Option<&Periode>, nom: &str) -> R<()> {
    let (dossier, fichier) = match p {
        Some(p) => (p.dossier(ctx), format!("{}-{}", nom, p.nom())),
        None => (dossier_exports(ctx, None), nom.to_string()),
    };
    ecrire_tableau(t, &dossier, &fichier, ctx)?;
    Ok(())
}

/// Les lignes du livre de paie, et ses avertissements -- les etats de synthese se
/// construisent dessus, pour tomber sur le livre.
pub fn lignes_livre(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, p: &Periode, avert: &mut Vec<String>, d: &Demande) -> R<Vec<LigneLivre>> {
    let (livre, _) = livre_des_etats(ctx, compagnie, p, d)?;
    avert.extend(livre.avertissements.iter().filter(|a| !a.starts_with("Numéros de contrat")).cloned());
    Ok(livre.groupes.into_iter().flat_map(|g| g.lignes).collect())
}

/// Le livre de paie des mois de `p` (ses mois, tels qu'ils sont : rien ne les rebatit) que lisent les etats de synthese
/// (`lignes_livre`) et le cout de l'annee : regroupe par salarie, sans coordonnees, sans fichier ; et les paies reprises
/// qu'il ne compte pas (ses avertissements les disent). Ce qui est parti se lit dans `demande`.
pub fn livre_des_etats(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, p: &Periode, demande: &Demande) -> R<(LivreDePaie, Vec<engagement::etats::PaieDeCote>)> {
    let d = Demande {
        regroupement: Some(RegroupementDEtat::Salarie),
        format: Some(FormatDExport::Csv),
        departs: demande.departs.clone(),
        porteurs: std::rc::Rc::clone(&demande.porteurs),
        coordonnees: false,
        ecrire: false,
        logiciel: None,
        analytique: false,
        mois: demande.mois,
        annee: demande.annee,
        toutes: demande.toutes,
    };
    livre_sur(ctx, compagnie, &d, p, FormatDExport::Csv, RegroupementDEtat::Salarie)
}

/// Le salarie tel que le dit la premiere des `lignes` d'un cumul (celles que `du_cumul` retient).
fn premier_nom(lignes: &[LigneLivre], du_cumul: impl Fn(&LigneLivre) -> bool) -> R<String> {
    match lignes.iter().find(|l| du_cumul(l)) {
        Some(l) => Ok(l.salarie.clone()),
        None => Err(erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Un cumul du livre de paie n'a aucune ligne."))),
    }
}

/// L'annee du mois, sur quatre chiffres.
fn annee_de(m: Mois) -> String {
    format!("{:04}", m.annee())
}

/// Les cles tri : un tuple de textes (`au_rang`).
fn cle_tri(l: &Ligne, cles: &[ColonneDeTexte]) -> Vec<String> {
    cles.iter().map(|c| au_rang(&l.texte(*c))).collect()
}

// =========================================================== 1. le livre de paie detaille

/// Chaque bulletin ligne a ligne -- la remuneration, puis chaque cotisation,
/// base, taux et montants.
pub fn livre_detaille(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    let p = Periode::de(ctx, d, true)?;
    let avert = Vec::new();
    let mut lecture = Lecture::nouvelle(ctx, &d.departs, &d.porteurs);
    let mut sections = Vec::new();
    for m in p.mois.clone() {
        let paies = lecture.paies(m)?;
        let mut ordre: Vec<(String, Option<engagement::numeros::NumeroContrat>, usize)> = Vec::new();
        for (i, paie) in paies.iter().enumerate() {
            ordre.push((qui(paie.salarie())?, paie.engagement().numero.clone(), i));
        }
        ordre.sort_by_cached_key(|x| (au_rang(&x.0), x.1.clone()));
        for (nom, numero, i) in ordre {
            let paie = &paies[i];
            let titre = titre_spectacle(paie);
            let socle = |l: &mut Ligne, genre: &str| {
                l.m(C::Mois, m).t(C::Salarie, nom.clone()).ot(C::Contrat, numero.clone()).t(C::Genre, genre);
            };
            let mut lignes = Vec::new();
            // LES RAPPELS DE SALAIRE VERSES AVEC LA PAIE (`engagement::rappel::RappelCotise`), dont ses nets comptent
            // deja : leurs lignes de remuneration et de cotisation suivent les siennes, chacune « au titre » du mois
            // qu'elle corrige, comme le bulletin les imprime (`bulletin`, « Au titre de … »).
            let au_titre = |r: &engagement::rappel::RappelCotise| format!(" — au titre {}", socle::texte::de(&r.mois_rappele.libelle(Graphie::Accentuee)));
            let remunerations = paie
                .remuneration()
                .into_iter()
                .map(|r| (r, String::new()))
                .chain(paie.rappels().iter().flat_map(|x| x.remuneration.iter().map(move |r| (RemunerationDuMois::Calculee(r), au_titre(x)))));
            let cotisations = paie
                .cotisations()
                .into_iter()
                .map(|c| (c, String::new()))
                .chain(paie.rappels().iter().flat_map(|x| x.lignes.iter().map(move |c| (engagement::etats::CotisationDuMois::Calculee(c), au_titre(x)))));
            for (r, titre) in remunerations {
                // Une ligne rattachee a sa rubrique : son code et son libelle au catalogue ; une ligne d'un bulletin
                // importe qui ne l'est pas : ce qu'il imprime. Ce qu'elle paie, quand elle le dit (une ligne calculee le
                // dit toujours ; une ligne importee, quand le bulletin l'imprime).
                let (code, libelle, paiement, montant) = match r {
                    RemunerationDuMois::Calculee(r) => (Some(r.code.clone()), r.libelle.clone(), Some(r.paiement), Some(r.montant)),
                    RemunerationDuMois::Rattachee(r) => (Some(r.code.clone()), r.libelle.clone(), r.paiement, Some(r.montant)),
                    RemunerationDuMois::Imprimee(i) => (None, i.libelle.clone(), None, i.montant),
                };
                let mut l = Ligne::nouvelle();
                socle(&mut l, "Rémunération");
                l.ot(C::Code, code).t(C::Libelle, format!("{}{}", libelle, titre));
                // La colonne « Base ou quantité » : la base en euros d'une ligne en pourcentage, la quantité d'une autre.
                match paiement {
                    Some(PaiementDeLigne::Base(b, _)) => l.om(C::Base, Some(b)),
                    p => l.grandeur_ou_rien(C::Base, p.and_then(PaiementDeLigne::quantite)),
                };
                l.grandeur_ou_rien(C::TauxSal, paiement.map(PaiementDeLigne::taux)).om(C::Gain, montant.map(Montant::au_centime));
                lignes.push(l);
            }
            for (c, titre) in cotisations {
                let mut l = Ligne::nouvelle();
                socle(&mut l, "Cotisation");
                l.ot(C::Code, c.cotisation().map(|i| i.as_str().to_string()));
                l.t(C::Libelle, format!("{}{}", c.libelle(), titre)).base(C::Base, c.base().map(|x| x.au_centime()));
                l.taux(C::TauxSal, c.taux_salarie()).om(C::PartSal, c.montant_salarie().map(Montant::au_centime));
                l.taux(C::TauxPat, c.taux_employeur()).om(C::PartPat, c.montant_employeur().map(Montant::au_centime));
                lignes.push(l);
            }
            for (lib, v) in [(Notion::NetImposable.nom(), paie.net_imposable().map(NetImposable::montant)), (Notion::NetAvantImpot.nom(), paie.net_a_payer().map(NetAvantImpot::montant))] {
                let mut l = Ligne::nouvelle();
                socle(&mut l, "Résultat");
                l.t(C::Libelle, lib).om(C::NetDuBulletin, v.map(Montant::au_centime));
                lignes.push(l);
            }
            let sec = format!("{} — {}{}", nom, libelle_mois(m), titre.filter(|t| !t.is_empty()).map(|t| format!(" — {}", t)).into_iter().collect::<String>());
            sections.push(Section::nouvelle(sec, lignes));
        }
    }
    let mut t = Tableau::nouveau(EtatDExport::LivreDePaieDetaille, "Livre de paie détaillé", p.libelle.clone());
    t.mois = p.mois.clone();
    t.sections = sections;
    t.avertissements = avert;
    t.avertissements.extend(lecture.avertissements());
    t.colonnes = vec![
        C::Mois.colonne(),
        C::Salarie.colonne(),
        C::Contrat.colonne(),
        C::Genre.colonne(),
        C::Code.colonne(),
        C::Libelle.colonne(),
        C::Base.titree("Base ou quantité"),
        C::TauxSal.titree("Taux (sal.) ou unitaire"),
        C::Gain.colonne(),
        C::PartSal.colonne(),
        C::TauxPat.colonne(),
        C::PartPat.colonne(),
        C::NetDuBulletin.colonne(),
    ];
    t.sources = SourcesDeLEtat::de(detail!("Les bulletins de paie, tels que le logiciel les calcule et les imprime.")).selon(&droit::avis::textes()?.mentions_d_un_bulletin);
    // Le total du Net additionnerait net imposable et net a payer : sa colonne n'en a pas (`NetDuBulletin`).
    finir(ctx, &mut t, Some(&p), "livre-de-paie-detaille", d.format,false)?;
    if d.ecrire {
        ecrire_fini(ctx, &mut t, Some(&p), "livre-de-paie-detaille")?;
    }
    Ok(t)
}

// ===================================================== 2. le recapitulatif annuel par salarie

/// Le recapitulatif annuel : une ligne par salarie et par annee (pas pour un mois).
pub fn recapitulatif_annuel(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    if d.mois.is_some() {
        return Err(socle::refus!("Le récapitulatif annuel se demande pour une année, ou pour toutes les années — pas pour un mois."));
    }
    let p = Periode::nouvelle(ctx, d, None, d.annee, d.toutes, true)?;
    let mut avert = Vec::new();
    let lignes = lignes_livre(ctx, &variables_de_la_compagnie(&ctx.lu), &p, &mut avert, d)?;
    // Le cumul de chaque salarie par annee, et celui de chacun de ses mois.
    let par_mois = cumuls_par(&lignes, |l| Some((annee_de(l.mois), l.cle_salarie.clone(), l.mois.de_l_annee())));
    let mut a_trier = Vec::new();
    for ((annee, cle), c) in cumuls_par(&lignes, |l| Some((annee_de(l.mois), l.cle_salarie.clone()))) {
        let mut ligne = Ligne::nouvelle();
        ligne.t(C::Annee, annee.clone()).t(C::Salarie, premier_nom(&lignes, |l| annee_de(l.mois) == annee && l.cle_salarie == cle)?).t(C::CleSalarie, cle.to_string()).compte(C::Bulletins, c.bulletins);
        // Le brut de chaque mois : ce que les bulletins du mois en disent ; un mois sans brut dit reste vide.
        for m in socle::mois::MoisDeLAnnee::TOUS {
            if let Some(brut) = cumul_de(&par_mois, &(annee.clone(), cle.clone(), m)).brut.si_dite() {
                ligne.grandeur(C::DuMois(m), brut);
            }
        }
        // Une somme qu'aucun bulletin ne dit reste vide.
        poser_la_somme(&mut ligne, c.brut);
        poser_la_somme(&mut ligne, c.net_imposable);
        poser_la_somme(&mut ligne, c.net_a_payer);
        poser_la_somme(&mut ligne, c.pas);
        poser_la_somme(&mut ligne, c.cotisations_patronales);
        poser_la_somme(&mut ligne, c.cout_employeur);
        a_trier.push(ligne);
    }
    let mut cols = vec![C::Salarie.colonne()];
    // Une colonne par mois de l'annee (l'annee n'y paraît pas).
    cols.extend(socle::mois::MoisDeLAnnee::TOUS.map(|m| C::DuMois(m).colonne()));
    cols.extend([
        C::DeLaNotion(Notion::Brut).titree("Brut annuel"),
        C::DeLaNotion(Notion::NetImposable).colonne(),
        C::DeLaNotion(Notion::ImpotPreleve).colonne(),
        C::DeLaNotion(Notion::NetAvantImpot).colonne(),
        C::DeLaNotion(Notion::CoutEmployeur).colonne(),
        C::Bulletins.colonne(),
    ]);
    let mut t = Tableau::nouveau(EtatDExport::RecapitulatifAnnuel, "Récapitulatif annuel par salarié", p.libelle.clone());
    t.mois = p.mois.clone();
    t.colonnes = cols;
    t.avertissements = avert;
    t.sections = sections_de(a_trier, |l| l.texte(C::Annee), |k| Ok(k.clone()), Some(&|l| cle_tri(l, &[C::Salarie, C::CleSalarie])))?;
    t.sources = SourcesDeLEtat::de(detail!("Les cumuls des bulletins de l'année ; le net imposable est celui que la DSN transmet à l'administration fiscale."));
    finir(ctx, &mut t, Some(&p), "recapitulatif-annuel", d.format,d.ecrire)?;
    Ok(t)
}

// ================================================== 3. la masse salariale par mois

/// Un mois par ligne -- ce que le comptable rapproche du compte 641.
pub fn masse_salariale(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    let p = Periode::de(ctx, d, true)?;
    let mut avert = Vec::new();
    let lignes = lignes_livre(ctx, &variables_de_la_compagnie(&ctx.lu), &p, &mut avert, d)?;
    let mut a_trier = Vec::new();
    for (m, c) in cumuls_par(&lignes, |l| Some(l.mois)) {
        let mut ligne = Ligne::nouvelle();
        ligne.m(C::Mois, m).t(C::Libelle, libelle_mois(m)).compte(C::Bulletins, c.bulletins);
        // Une somme qu'aucun bulletin du mois ne dit reste vide.
        poser_la_somme(&mut ligne, c.brut);
        poser_la_somme(&mut ligne, c.cotisations_salariales);
        poser_la_somme(&mut ligne, c.cotisations_patronales);
        poser_la_somme(&mut ligne, c.net_imposable);
        poser_la_somme(&mut ligne, c.net_a_payer);
        poser_la_somme(&mut ligne, c.pas);
        poser_la_somme(&mut ligne, c.cout_employeur);
        // Les salaries distincts du mois : un compte, pas une somme.
        let salaries: BTreeSet<&droit::contexte::IdSalarie> = lignes.iter().filter(|l| l.mois == m).map(|l| &l.cle_salarie).collect();
        ligne.compte(C::Salaries, salaries.len());
        a_trier.push(ligne);
    }
    let mut t = Tableau::nouveau(EtatDExport::MasseSalariale, "Masse salariale par mois", p.libelle.clone());
    t.mois = p.mois.clone();
    t.avertissements = avert;
    t.sections = sections_de(a_trier, |l| l.mois(C::Mois).map(annee_de), |k| k.clone().ok_or_else(sans_mois), Some(&|l| cle_tri(l, &[C::Mois])))?;
    t.colonnes = vec![
        C::Libelle.titree("Mois"),
        C::Salaries.colonne(),
        C::Bulletins.colonne(),
        C::DeLaNotion(Notion::Brut).colonne(),
        C::DeLaNotion(Notion::CotisationsDuSalarie).colonne(),
        C::DeLaNotion(Notion::CotisationsDeLEmployeur).colonne(),
        C::DeLaNotion(Notion::NetImposable).colonne(),
        C::DeLaNotion(Notion::ImpotPreleve).colonne(),
        C::DeLaNotion(Notion::NetAvantImpot).colonne(),
        C::DeLaNotion(Notion::CoutEmployeur).colonne(),
    ];
    t.sources = SourcesDeLEtat::de(detail!("Les cumuls des bulletins du mois."));
    finir(ctx, &mut t, Some(&p), "masse-salariale", d.format,false)?;
    if d.ecrire {
        ecrire_fini(ctx, &mut t, Some(&p), "masse-salariale")?;
    }
    Ok(t)
}

// ===================================================== 4. l'etat des virements

/// CE QU'UN VIREMENT VERSE : une ligne du livre du mois, une paie ou un ecart que la DSN du mois porte d'un mois d'avant
/// (`LigneLivre::ecart_de`) ; son salarie (sa cle, pas son nom), son contrat, son spectacle (et l'ecart qu'il verse),
/// ce qui part au salarie (`LigneLivre::a_verser`) et son jour. Le jour d'un ecart est celui que la DSN qui le porte
/// declare pour son versement, le dernier du mois (S21.G00.50.001, `declarations::dsn::bloc_regularisation`). UN ECART
/// QUI REPREND UN TROP-VERSE (`LigneLivre::indu`, ce que l'ecart dit : `engagement::etats::EcartDeclare::indu`) n'est
/// pas un virement : ni net, ni jour de versement, ni motif ; ce que le salarie doit se dit dans sa colonne, « À récupérer
/// sur le salarié » (`a_recuperer`, positif), hors du total des virements, sous le jour de sa ligne du livre (`jour`).
/// CE QUE LA COMPAGNIE A NOTE DEJA VERSE d'une paie (`deja`, `engagement::trop_percu::DejaParti`) ne se verse pas deux fois :
/// son net est ce qui reste ; verse en entier, ou au-dela, il est nul, et rien ne part (le trop-percu se dit ailleurs).
/// De meme un ecart qui redonne au salarie ce qu'il avait garde de trop du meme mois d'origine (`sans_ce_qu_il_a_garde`).
struct AVerser {
    salarie: String,
    cle_salarie: droit::contexte::IdSalarie,
    contrat: Option<engagement::numeros::NumeroContrat>,
    /// Le mois dont la ligne est un ecart ; aucun : une paie du mois.
    origine: Option<Mois>,
    spectacle: String,
    net: Option<Montant>,
    verse_le: Option<Jour>,
    jour: Option<Jour>,
    a_recuperer: Option<Montant>,
    deja: Option<Montant>,
}

impl AVerser {
    /// Une ligne du livre du mois : une paie, moins ce qui en est deja parti (`partis`), ou un ecart.
    fn de_la_ligne(l: &LigneLivre, partis: &[engagement::trop_percu::DejaParti]) -> AVerser {
        let Some(origine) = l.ecart_de else {
            let deja = partis.iter().find(|d| d.note && d.salarie == l.cle_salarie && d.contrat == l.contrat).map(|d| d.montant);
            let net = match deja {
                Some(deja) => l.a_verser.map(|n| (n - deja.montant()).max(Montant::ZERO)),
                None => l.a_verser,
            };
            return AVerser { salarie: l.salarie.clone(), cle_salarie: l.cle_salarie.clone(), contrat: l.contrat.clone(), origine: None, spectacle: l.spectacle.clone(), net, verse_le: l.verse_le, jour: l.verse_le, a_recuperer: None, deja: deja.map(NetApresImpot::montant) };
        };
        let rectificatif = format!("écart du bulletin rectificatif {}", socle::texte::de(&origine.libelle(socle::mois::Graphie::Accentuee)));
        let spectacle = if l.spectacle.is_empty() { rectificatif } else { format!("{}, {}", l.spectacle, rectificatif) };
        let (net, verse_le, a_recuperer) = match l.indu {
            true => (None, None, l.a_verser.map(|n| Montant::ZERO - n)),
            false => (l.a_verser, l.verse_le, None),
        };
        AVerser { salarie: l.salarie.clone(), cle_salarie: l.cle_salarie.clone(), contrat: l.contrat.clone(), origine: Some(origine), spectacle, net, verse_le, jour: l.verse_le, a_recuperer, deja: None }
    }
}

/// UN ECART QUI REDONNE CE QUE LE SALARIE A GARDE NE SE VIRE PAS : une paie declaree qui baisse, puis revient, laisse
/// l'argent ou il est. Chaque ecart de `lignes` qui verse perd ce que son salarie a encore de trop du meme mois d'origine :
/// d'une DSN d'avant (`garde`, `engagement::trop_percu::encore_garde`), puis d'un ecart du mois meme qui le reprend, qui
/// n'est alors plus a recuperer (un contrat retire, puis ressaisi sous un autre numero).
fn sans_ce_qu_il_a_garde(lignes: &mut [AVerser], mut garde: impl FnMut(&droit::contexte::IdSalarie) -> R<BTreeMap<Mois, Montant>>) -> R<()> {
    let qui_versent: std::collections::BTreeSet<droit::contexte::IdSalarie> =
        lignes.iter().filter(|l| l.origine.is_some() && l.net.is_some_and(|n| n > Montant::ZERO)).map(|l| l.cle_salarie.clone()).collect();
    for salarie in qui_versent {
        let mut garde = garde(&salarie)?;
        for i in 0..lignes.len() {
            let (Some(origine), Some(net)) = (lignes[i].origine, lignes[i].net) else { continue };
            if lignes[i].cle_salarie != salarie || net <= Montant::ZERO {
                continue;
            }
            let mut reste = net;
            if let Some(g) = garde.get_mut(&origine) {
                let pris = reste.min(*g);
                *g -= pris;
                reste -= pris;
            }
            for l in lignes.iter_mut().filter(|l| l.cle_salarie == salarie && l.origine == Some(origine)) {
                if let Some(a_rendre) = l.a_recuperer {
                    let pris = reste.min(a_rendre);
                    reste -= pris;
                    l.a_recuperer = Some(a_rendre - pris).filter(|m| *m > Montant::ZERO);
                }
            }
            if reste < net {
                lignes[i].net = Some(reste);
                lignes[i].deja = Some(net - reste);
            }
        }
    }
    Ok(())
}

/// UN VIREMENT DE L'ETAT DES VIREMENTS : ce qu'un mois verse a un salarie (sa cle, pas son nom) le meme jour
/// (`AVerser`), et son net (`net`, la somme de leurs nets verses). Ce qui n'a pas de net positif ou pas de date de
/// paiement n'en est pas un (`compte` faux) : il s'ecrit a part, seul, sans motif, et ne se joint a rien.
struct Virement<'l> {
    paies: Vec<&'l AVerser>,
    net: Option<Montant>,
    compte: bool,
}

/// Les virements de ce qu'un mois verse (`lignes`), dans l'ordre du salarie, du jour, puis du contrat.
fn virements_du_mois<'l>(lignes: &[&'l AVerser]) -> Vec<Virement<'l>> {
    let mut out: Vec<Virement<'l>> = Vec::new();
    for &l in lignes {
        let net = l.net;
        let compte = net.is_some_and(|n| n > Montant::ZERO) && l.verse_le.is_some();
        // Le virement du meme salarie au meme jour, quand la paie a son net (positif) et sa date.
        let joint = match (compte, net, l.verse_le) {
            (true, Some(n), Some(jour)) => out.iter_mut().find(|v| v.compte && v.paies[0].cle_salarie == l.cle_salarie && v.paies[0].verse_le == Some(jour)).map(|v| (v, n)),
            _ => None,
        };
        match joint {
            Some((v, n)) => {
                v.paies.push(l);
                v.net = v.net.map(|somme| somme + n);
            }
            None => out.push(Virement { paies: vec![l], net, compte }),
        }
    }
    for v in out.iter_mut() {
        v.paies.sort_by_key(|l| l.contrat.clone());
    }
    out.sort_by_cached_key(|v| (au_rang(&v.paies[0].salarie), v.paies[0].verse_le, v.paies[0].contrat.clone()));
    out
}

/// LES SERVICES CIVIQUES QUE `mois` PAIE : chacun, son nom et sa prestation (`ServiceCivique::prestation`). « Le versement de
/// cette prestation doit être effectué : à terme échu » (guide des organismes, § 4.3) : le dernier jour du mois. Ce qui
/// manque a l'un se dit dans `avert`, et ne retient que son virement.
fn services_civiques_a_virer<'a>(ctx: &'a Contexte, mois: Mois, avert: &mut Vec<String>) -> R<Vec<(&'a droit::fiche::ServiceCivique, String, Montant)>> {
    use droit::service_civique::PrestationDuMois as P;
    let mut a_virer = Vec::new();
    for s in ctx.entreprise.services_civiques() {
        let qui = s.nomme();
        let dit = match &qui {
            Some(qui) => format!("Service civique de {}", qui),
            None => "Un service civique".to_string(),
        };
        match (s.prestation(mois)?, qui) {
            (P::Rien, _) => {}
            (P::AVirer(montant), Some(qui)) => a_virer.push((s, qui, montant)),
            (P::AVirer(_), None) => avert.push(format!("{} : son nom manque (Configuration › Employeur), son virement n'est pas compté.", dit)),
            (P::SansDebut, _) => avert.push(format!("{} : sa date de début manque (Configuration › Employeur), son virement n'est pas compté.", dit)),
        }
    }
    Ok(a_virer)
}

/// L'ETAT DES VIREMENTS DE SALAIRES : un virement par salarie et par date de paiement (`Virement`), son net, sa date et
/// son motif (`MotifDeVirement`) ; sous un virement de plusieurs paies, une ligne par paie (son contrat, son spectacle,
/// son net verse). Un mois montre ce qu'il a verse tel que sa DSN l'a declare ; un ecart que la DSN d'un mois porte d'un
/// mois d'avant (`engagement::etats::EcartDeclare`) se verse dans ce mois-la, une fois, au salarie et au jour de son
/// versement, et un trop-verse s'y dit a recuperer (`AVerser`). Ce qui est note deja verse n'y repart pas ; une question
/// sans reponse se rappelle, et des notes qui ne se lisent pas retiennent le fichier pour la banque. Le total dit combien de virements il compte.
pub fn etat_des_virements(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    let p = Periode::de(ctx, d, true)?;
    let mut avert = Vec::new();
    let porte = variables_de_la_compagnie(&ctx.lu);
    let lignes = lignes_livre(ctx, &porte, &p, &mut avert, d)?;
    // Le nom de la compagnie tel que le bulletin l'imprime (`bulletin`, `nom_affichage`).
    let compagnie = ctx.entreprise.nom_affichage.remplie();
    // Ce qui retient le fichier pour la banque : un motif qui ne s'ecrit pas, des notes de deja verse qui ne se lisent pas.
    let mut retenu: Option<socle::echec::Echec> = None;
    // Les virements du fichier pour la banque, et les salaries dont la fiche n'a pas d'IBAN (chacun une fois).
    let (mut pour_la_banque, mut sans_iban): (Vec<crate::virement_sepa::VirementPourLaBanque>, Vec<(droit::contexte::IdSalarie, String)>) = (Vec::new(), Vec::new());
    let (mut sections, mut virements, mut a_recuperer) = (Vec::new(), 0usize, false);
    let (mut deja_verse, mut un_service_civique) = (false, false);
    let mut sans_date = Vec::new();
    for &m in &p.mois {
        let paies_du_mois: Vec<&LigneLivre> = lignes.iter().filter(|l| l.mois == m).collect();
        let partis = match socle::echec::ou_son_refus(engagement::trop_percu::deja_partis(ctx, m))? {
            Ok(partis) => partis,
            Err(e) => {
                retenu.get_or_insert(e);
                Vec::new()
            }
        };
        let mut a_verser: Vec<AVerser> = paies_du_mois.iter().map(|l| AVerser::de_la_ligne(l, &partis)).collect();
        // Ce qui ne se lit pas ne se vire pas au jugé : l'etat le dit, et le fichier pour la banque attend.
        if let Err(e) = socle::echec::ou_son_refus(sans_ce_qu_il_a_garde(&mut a_verser, |s| engagement::trop_percu::encore_garde(ctx, &porte, &d.departs, &d.porteurs, s, m)))? {
            retenu.get_or_insert(e);
        }
        // Un ecart repris en entier par un autre du mois ne verse rien et ne reprend rien.
        a_verser.retain(|v| v.origine.is_none() || v.net.is_some() || v.a_recuperer.is_some());
        let services_civiques = services_civiques_a_virer(ctx, m, &mut avert)?;
        if a_verser.is_empty() && services_civiques.is_empty() {
            continue;
        }
        deja_verse |= a_verser.iter().any(|v| v.deja.is_some());
        // Un mois qui se corrige dans une DSN suivante ne demande plus rien : cette DSN dit elle-meme ce qui a ete verse,
        // et sa carte ne pose plus la question (`routes::trop_percu::deja_versee`).
        let se_demande = !matches!(d.porteurs.de(m), engagement::etats::OuSeCorrige::Ailleurs(_));
        for d in partis.iter().filter(|d| se_demande && !d.note) {
            avert.push(format!("{} : avant de faire son virement, dites sur sa carte {} si les {} d'avant la correction ont déjà été versés.", ctx.nomme(&d.salarie), socle::texte::de(&m.libelle(socle::mois::Graphie::Accentuee)), socle::texte::euros(d.montant)));
        }
        let n_sans_date = paies_du_mois.iter().filter(|l| l.verse_le.is_none()).count();
        if n_sans_date > 0 {
            let (paies, carte) = if n_sans_date == 1 { ("paie", "sa carte") } else { ("paies", "leur carte") };
            sans_date.push(format!("{} : {} {} sans date de paiement, à remplir sur {} (Avancé).", libelle_mois(m), n_sans_date, paies, carte));
        }
        let du_mois: Vec<&AVerser> = a_verser.iter().collect();
        let mut rangs = Vec::new();
        for v in virements_du_mois(&du_mois) {
            let premiere = v.paies[0];
            // Une paie sans net ou sans date de paiement n'est pas un virement : elle n'a pas de motif.
            let motif = match (v.compte, compagnie) {
                (true, Some(nom)) => {
                    // Un contrat se nomme une fois, meme quand le virement verse sa paie et l'ecart d'un de ses rectificatifs.
                    let mut contrats: Vec<engagement::numeros::NumeroContrat> = Vec::new();
                    for c in v.paies.iter().filter_map(|l| l.contrat.clone()) {
                        if !contrats.contains(&c) {
                            contrats.push(c);
                        }
                    }
                    match crate::motif_de_virement::MotifDeVirement::de(nom, m, &contrats) {
                        Ok(motif) => Some(motif),
                        Err(e) => {
                            retenu.get_or_insert(e);
                            None
                        }
                    }
                }
                _ => None,
            };
            if v.compte {
                virements += 1;
            }
            // Un virement qui a son motif part dans le fichier pour la banque, avec le compte de la fiche du salarie. Une
            // date de paiement passee s'y execute aujourd'hui : une banque n'execute rien hier.
            if let (Some(motif), Some(net), Some(le)) = (motif.clone(), v.net, premiere.verse_le) {
                let compte = ctx.salaries.get(&premiere.cle_salarie).and_then(|f| f.champs.banque.clone()).filter(|b| b.iban.is_some());
                match compte {
                    Some(compte) => pour_la_banque.push(crate::virement_sepa::VirementPourLaBanque { nom: premiere.salarie.clone(), compte, montant: net, le: le.max(ctx.aujourdhui), motif }),
                    None if sans_iban.iter().any(|(cle, _)| *cle == premiere.cle_salarie) => {}
                    None => sans_iban.push((premiere.cle_salarie.clone(), ctx.nomme(&premiere.cle_salarie))),
                }
            }
            let motif = motif.map(|x| x.texte().to_string());
            a_recuperer |= premiere.a_recuperer.is_some();
            let mut x = Ligne::nouvelle();
            x.t(C::Salarie, premiere.salarie.clone());
            if let [seule] = v.paies.as_slice() {
                x.ot(C::Contrat, seule.contrat.clone()).ot(C::Spectacle, Some(seule.spectacle.clone()).filter(|s| !s.is_empty()));
            } else {
                let detail = v
                    .paies
                    .iter()
                    .map(|l| {
                        let mut paie = Ligne::nouvelle();
                        paie.ot(C::Contrat, l.contrat.clone()).ot(C::Spectacle, Some(l.spectacle.clone()).filter(|s| !s.is_empty())).om(C::DejaVerse, l.deja).om(C::NetAVirer, l.net);
                        paie
                    })
                    .collect();
                x.detaillee(detail);
            }
            // Le compte ou va le virement, abrege, pour le reconnaitre avant de deposer le fichier pour la banque.
            let iban = ctx.salaries.get(&premiere.cle_salarie).and_then(|f| f.champs.banque.as_ref()).and_then(|b| b.iban.remplie()).map(crate::virement_sepa::iban_abrege);
            x.ot(C::Iban, iban);
            let deja = v.paies.iter().filter_map(|l| l.deja).reduce(|a, b| a + b);
            x.om(C::DejaVerse, deja).om(C::NetAVirer, v.net).om(C::ARecuperer, premiere.a_recuperer).ot(C::VerseLe, premiere.verse_le.map(|j| j.jj_mm_aaaa())).ot(C::Motif, motif);
            rangs.push((premiere.jour, x));
        }
        for (s, qui, montant) in services_civiques {
            virements += 1;
            un_service_civique = true;
            let le = m.dernier_jour();
            let motif = match compagnie.map(|nom| crate::motif_de_virement::MotifDeVirement::du_service_civique(nom, m)).transpose() {
                Ok(motif) => motif,
                Err(e) => {
                    retenu.get_or_insert(e);
                    None
                }
            };
            let iban = s.iban.dite();
            match (motif.clone(), iban) {
                (Some(motif), Some(iban)) => {
                    let compte = droit::fiche::Banque { iban: Some(iban.clone()), bic: None };
                    pour_la_banque.push(crate::virement_sepa::VirementPourLaBanque { nom: qui.clone(), compte, montant, le: le.max(ctx.aujourdhui), motif });
                }
                (_, None) => avert.push(format!("Service civique de {} : son IBAN manque (Configuration › Employeur), son virement n'est pas dans le fichier pour la banque.", qui)),
                (None, Some(_)) => {}
            }
            let mut x = Ligne::nouvelle();
            x.t(C::Salarie, qui).ot(C::Iban, iban.map(|i| crate::virement_sepa::iban_abrege(i.as_ref()))).t(C::Contrat, "Service civique");
            x.om(C::NetAVirer, Some(montant)).t(C::VerseLe, le.jj_mm_aaaa()).ot(C::Motif, motif.map(|x| x.texte().to_string()));
            rangs.push((Some(le), x));
        }
        // Une section par date de paiement, comme les lots du fichier pour la banque : chacune son total, celui que la
        // banque montre pour son lot ; les paies sans date a la fin.
        let mut dates: Vec<Option<Jour>> = rangs.iter().map(|(le, _)| *le).collect();
        dates.sort_by_key(|d| (d.is_none(), *d));
        dates.dedup();
        for date in dates {
            let du_jour: Vec<Ligne> = rangs.iter().filter(|(le, _)| *le == date).map(|(_, x)| x.clone()).collect();
            let libelle = match date {
                Some(j) => format!("{}, payé le {}", libelle_mois(m), j.jj_mm_aaaa()),
                None => format!("{}, sans date de paiement", libelle_mois(m)),
            };
            sections.push(Section::nouvelle(libelle, du_jour));
        }
    }
    if compagnie.is_none() && virements > 0 {
        avert.push("Remplir le nom d'usage (Configuration › Employeur) : sans lui, les virements n'ont pas de motif, et le fichier pour la banque ne s'écrit pas.".to_string());
    }
    let est_retenu = retenu.is_some();
    if let Some(e) = retenu {
        avert.push(format!("{} Le fichier pour la banque ne s'écrit pas.", socle::texte::avec_son_point(&e.phrase)));
    }
    avert.extend(sans_date);
    // Le fichier pour la banque d'un mois (`virement_sepa`) : chaque virement du mois, quand chacun a son motif et que
    // chaque salarie a son IBAN ; sinon il ne s'ecrit pas, et l'etat dit ce qui le retient. Il compte les virements que
    // l'etat compte : un virement a un net positif et une date (`Virement::compte`), et son motif (`compagnie`).
    let mut message_pour_la_banque = None;
    match (p.mois.as_slice(), compagnie, virements > 0) {
        (_, _, false) | (_, None, true) => {}
        // Ce qui le retient est deja dit.
        (_, Some(_), true) if est_retenu => {}
        ([mois], Some(nom), true) => match (sans_iban.as_slice(), ctx.entreprise.banque.clone().filter(|b| b.iban.is_some())) {
            ([], Some(compte)) => {
                let remise = crate::virement_sepa::RemiseDeVirements { compagnie: nom.to_string(), compte, mois: *mois, virements: pour_la_banque };
                match remise.message(socle::temps::secondes()) {
                    Ok(x) => message_pour_la_banque = Some(x),
                    Err(e) => avert.push(e.phrase),
                }
            }
            ([], None) => avert.push("Le fichier pour la banque ne s'écrit pas : l'IBAN de la compagnie manque (Configuration › Employeur).".to_string()),
            (manquent, _) => avert.push(format!(
                "Le fichier pour la banque ne s'écrit pas. IBAN à remplir (Configuration › Salariés) : {}.",
                manquent.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(", ")
            )),
        },
        (_, Some(_), true) => avert.push("Le fichier pour la banque s'écrit pour un mois : choisir un seul mois.".to_string()),
    }
    let mut t = Tableau::nouveau(EtatDExport::EtatDesVirements, "État des virements de salaires", p.libelle.clone());
    t.orientation = OrientationDeLaPage::Portrait;
    t.mois = p.mois.clone();
    t.avertissements = avert;
    t.sections = sections;
    // Le compte de la compagnie qui est debite, sous le titre.
    t.sous_titre = ctx.entreprise.banque.as_ref().and_then(|b| b.iban.remplie()).map(|i| format!("débité du compte {}", crate::virement_sepa::iban_abrege(i)));
    t.colonnes = vec![
        C::Salarie.colonne(),
        C::Iban.colonne(),
        C::Contrat.colonne(),
        C::Spectacle.colonne(),
    ];
    // La colonne de ce qui est deja verse n'est la que si une paie du mois l'est.
    if deja_verse {
        t.colonnes.push(C::DejaVerse.colonne());
    }
    t.colonnes.push(C::NetAVirer.colonne());
    // La colonne de ce qui est a recuperer n'est la que si un ecart du mois baisse le net.
    if a_recuperer {
        t.colonnes.push(C::ARecuperer.colonne());
    }
    t.colonnes.extend([C::VerseLe.colonne(), C::Motif.colonne()]);
    let textes = droit::avis::textes()?;
    t.sources = SourcesDeLEtat::de(detail!(
        "Le net à payer de chaque bulletin, prélèvement à la source déduit, à la date de paiement de sa paie. S'y ajoute l'écart de chaque bulletin rectificatif que la DSN du mois porte, au dernier jour du mois ; quand il baisse le net, il est à récupérer sur le salarié, hors des virements. Ce que la compagnie a noté déjà versé, et ce que le salarié a gardé d'une correction défaite depuis, en sont retirés."
    ))
    .et_de(detail!("Un virement par salarié et par date de paiement, un total par date. Les comptes, abrégés, sont ceux des fiches."))
    .selon(&textes.versement_d_un_salaire);
    if un_service_civique {
        t.sources = t.sources.selon(&textes.prestation_d_un_volontaire);
    }
    let total = format!("{} · {} {}", TOTAL_GENERAL, virements, if virements == 1 { "virement" } else { "virements" });
    finir_sous(ctx, &mut t, Some(&p), "etat-des-virements", d.format, d.ecrire, &total)?;
    // Le fichier pour la banque s'ecrit a cote du PDF (`virements-pour-la-banque-<periode>.xml`). Quand il ne s'ecrit
    // pas, celui d'un export d'avant s'efface : le dossier ne garde pas des virements que l'etat ne montre plus.
    if let (true, Some(pdf)) = (d.ecrire, t.fichier.clone()) {
        let chemin = pdf.with_file_name(format!("virements-pour-la-banque-{}.xml", p.nom()));
        let disque = |e: std::io::Error| socle::echec::du_disque(&chemin, &e).reclasser(socle::echec::Classe::Disque);
        match message_pour_la_banque {
            Some(x) => {
                std::fs::write(&chemin, x).map_err(disque)?;
                t.fichier_pour_la_banque = Some(chemin.clone());
            }
            None => match std::fs::remove_file(&chemin) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(disque(e)),
            },
        }
    }
    Ok(t)
}

// ================================================ 5. le prelevement a la source

/// Ce qui a ete retenu au titre de l'impot sur le revenu.
pub fn prelevement_a_la_source(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    let p = Periode::de(ctx, d, true)?;
    let (mut avert, mut lignes, mut sans) = (Vec::new(), Vec::new(), Vec::new());
    let mut lecture = Lecture::nouvelle(ctx, &d.departs, &d.porteurs);
    let coord = d.coordonnees;
    for m in p.mois.clone() {
        let r_pas = lecture.pas(m)?;
        let paies = lecture.paies(m)?;
        for (paie, r) in paies.iter().zip(r_pas.iter()) {
            if r.is_none() && paie.validee().is_some() {
                sans.push(ctx.nomme(&paie.salarie().id));
            }
            let mut l = Ligne::nouvelle();
            // Un ecart que la DSN du mois porte se dit avec son mois d'origine (`EcartDeclare::dit`).
            let salarie = match paie.ecart() {
                Some(e) => format!("{}, {}", qui(paie.salarie())?, e.dit()),
                None => qui(paie.salarie())?,
            };
            l.m(C::Mois, m).t(C::Salarie, salarie).ot(C::Contrat, paie.engagement().numero.clone());
            l.ot(C::Nir, paie.salarie().nir.portee().filter(|_| coord));
            l.de_la_paie_ou_rien(paie.net_imposable().map(NetImposable::au_centime));
            match r {
                Some(v) => {
                    // Ce que la paie ne dit pas (une paie importee dont les pieces ne l'impriment pas) reste vide.
                    l.om(C::Abattement, v.abattement()).om(C::AssiettePas, v.montant_soumis());
                    l.ot(C::Type, v.type_taux().map(|t| format!("{} — {}", t, t.libelle())));
                    l.taux_de_pas(C::Taux, v.taux());
                    l.montant(C::Prelevement, v.prelevement().au_centime().montant());
                }
                None => {
                    l.rien(C::Abattement).rien(C::AssiettePas).rien(C::Type).rien(C::Taux).rien(C::Prelevement);
                }
            }
            lignes.push(l);
        }
    }
    if !sans.is_empty() {
        let uniques: BTreeSet<&String> = sans.iter().collect();
        avert.push(format!(
            "Prélèvement inconnu pour {} : aucun taux DGFiP reçu et le barème ne porte pas la grille par défaut. La ligne reste vide.",
            uniques.into_iter().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    let mut cols = vec![C::Mois.colonne(), C::Salarie.colonne(), C::Contrat.colonne()];
    if coord {
        cols.push(C::Nir.colonne());
    }
    cols.extend([
        C::DeLaNotion(Notion::NetImposable).colonne(),
        C::Abattement.colonne(),
        C::AssiettePas.colonne(),
        C::Type.colonne(),
        C::Taux.colonne(),
        C::Prelevement.colonne(),
    ]);
    let mut t = Tableau::nouveau(EtatDExport::PrelevementALaSource, "Prélèvement à la source", p.libelle.clone());
    t.mois = p.mois.clone();
    t.avertissements = avert;
    t.avertissements.extend(lecture.avertissements());
    t.colonnes = cols;
    t.donnees_personnelles = coord;
    t.sections = sections_de(lignes, |l| l.mois(C::Mois), section_du_mois, Some(&|l| cle_tri(l, &[C::Salarie, C::Contrat])))?;
    let textes = droit::avis::textes()?;
    t.sources = SourcesDeLEtat::de(detail!("Les prélèvements écrits sur les bulletins.")).selon(&textes.prelevement_a_la_source).selon(&textes.taux_du_prelevement).selon(&droit::grammaire::calculs()?.mesures.contrat_court.source);
    finir(ctx, &mut t, Some(&p), "prelevement-a-la-source", d.format,d.ecrire)?;
    Ok(t)
}

// ================================================ 9. la reduction generale

/// Une grandeur de la reduction generale, un zero ecrit `0` (son echelle nulle).
fn ou_zero<G: Grandeur + PartialEq>(g: G) -> G {
    if g == nulle() {
        nulle()
    } else {
        g
    }
}

/// La reduction generale de chaque paie de la periode : brut, heures, SMIC de reference, coefficient.
pub fn reduction_generale(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    let p = Periode::de(ctx, d, true)?;
    let (mut avert, mut lignes) = (Vec::new(), Vec::new());
    let mut lecture = Lecture::nouvelle(ctx, &d.departs, &d.porteurs);
    for m in p.mois.clone() {
        // Une paie importee ne porte pas de reduction generale : rien n'y est calcule.
        for paie in lecture.paies(m)?.iter().filter_map(PaieDuMois::validee) {
            let Some(rg) = &paie.reduction_generale else { continue };
            let mut l = Ligne::nouvelle();
            l.m(C::Mois, m).t(C::Salarie, qui(&paie.salarie)?).ot(C::Contrat, paie.engagement.numero.clone());
            // Les cases du tableau : leur porte.
            l.de_la_paie(paie.brut.au_centime()).grandeur(C::Heures, ou_zero(rg.heures.en_heures())).de_la_paie(rg.smic_reference.au_centime()).grandeur(C::Coefficient, ou_zero(rg.coefficient));
            l.montant(C::Montant, rg.montant.au_centime()).montant(C::Urssaf, rg.urssaf.au_centime()).montant(C::Chomage, rg.chomage.au_centime()).montant(C::Retraite, rg.agirc_arrco.au_centime());
            lignes.push(l);
        }
        // UN ECART QUE LA DSN DU MOIS PORTE (`engagement::etats::EcartDeclare`) compte dans ce mois-la la difference de sa
        // reduction generale, entre ce que la DSN declare et ce qu'elle avait declare (BOI-IR-PAS-30-10-50, § 1, le
        // mois du versement) ; ni SMIC de reference ni coefficient : ils sont ceux du mois d'origine, que l'ecart ne
        // refait pas.
        for e in lecture.paies(m)?.iter().filter_map(PaieDuMois::ecart) {
            let (avant, apres) = (e.avant.reduction_generale.as_ref(), e.apres.reduction_generale.as_ref());
            if avant.is_none() && apres.is_none() {
                continue;
            }
            // Une paie sans reduction generale n'en porte aucune (le calcul ne l'applique pas) : sa part est nulle.
            let part = |f: fn(&droit::reduction::ReductionGenerale) -> Montant| apres.into_iter().map(f).sum::<Montant>() - avant.into_iter().map(f).sum::<Montant>();
            let mut l = Ligne::nouvelle();
            l.m(C::Mois, m).t(C::Salarie, format!("{}, {}", qui(&e.apres.salarie)?, e.dit())).ot(C::Contrat, e.apres.engagement.numero.clone());
            l.de_la_paie((e.apres.brut - e.avant.brut).au_centime());
            l.montant(C::Montant, part(|r| r.montant).au_centime()).montant(C::Urssaf, part(|r| r.urssaf).au_centime()).montant(C::Chomage, part(|r| r.chomage).au_centime()).montant(C::Retraite, part(|r| r.agirc_arrco).au_centime());
            lignes.push(l);
        }
    }
    if lignes.is_empty() {
        avert.push("Aucun bulletin de la période ne porte la réduction générale (elle ne s'applique pas aux artistes du spectacle).".to_string());
    }
    // Les paies reprises qui ne se rangent pas : l'etat ne les lit pas, et le dit.
    avert.extend(lecture.avertissements());
    let mut t = Tableau::nouveau(EtatDExport::ReductionGenerale, "Réduction générale des cotisations", p.libelle.clone());
    t.mois = p.mois.clone();
    t.avertissements = avert;
    t.sections = sections_de(lignes, |l| l.mois(C::Mois), section_du_mois, Some(&|l| cle_tri(l, &[C::Salarie])))?;
    t.colonnes = vec![
        C::Mois.colonne(),
        C::Salarie.colonne(),
        C::Contrat.colonne(),
        C::DeLaNotion(Notion::Brut).colonne(),
        C::Heures.colonne(),
        C::DeLaNotion(Notion::Smic).titree("SMIC de référence"),
        C::Coefficient.colonne(),
        C::Montant.titree("Réduction"),
        C::Urssaf.colonne(),
        C::Chomage.colonne(),
        C::Retraite.colonne(),
    ];
    t.sources = SourcesDeLEtat::de(detail!("Le calcul est celui du bulletin.")).selon(&droit::avis::textes()?.reduction_generale);
    finir(ctx, &mut t, Some(&p), "reduction-generale", d.format,false)?;
    // Un SMIC de reference ne s'additionne pas.
    for tot in t.sections.iter_mut().map(|s| &mut s.total).chain(std::iter::once(&mut t.total)) {
        if let Some(x) = tot.as_mut() {
            x.rien(C::DeLaNotion(Notion::Smic));
        }
    }
    if d.ecrire {
        ecrire_fini(ctx, &mut t, Some(&p), "reduction-generale")?;
    }
    Ok(t)
}

// ===================================================== 10. les assiettes

/// LE TITRE DE LA COLONNE D'UNE ASSIETTE, dans l'etat des assiettes : chaque assiette a le sien, en mots de qui le lit
/// (le compilateur tient la liste entiere).
fn titre_de_l_assiette(a: Assiette) -> &'static str {
    match a {
        Assiette::Brut => "Brut",
        Assiette::BrutCs => "Assiette Congés Spectacles",
        Assiette::Csg => "Assiette CSG/CRDS",
        Assiette::CsgRemplacement => "Assiette CSG/CRDS de l'activité partielle",
        Assiette::CsgRemplacementEcretee => "CSG/CRDS de l'activité partielle, retirée par le Smic",
        Assiette::BrutX115 => "Brut majoré pour les congés payés",
        Assiette::BrutX110 => "Brut majoré pour les congés payés (taxe d'apprentissage)",
        Assiette::BrutDfs => "Brut après DFS",
        Assiette::BrutX115Dfs => "Brut majoré pour les congés payés, après DFS",
        Assiette::BrutX110Dfs => "Brut majoré pour les congés payés (taxe d'apprentissage), après DFS",
        Assiette::T1Journaliere => "Tranche 1 (plafond du jour)",
        Assiette::T2Journaliere => "Tranche 2 (plafond du jour)",
        Assiette::T2PrevoyanceJournaliere => "Tranche 2 prévoyance (plafond du jour)",
        Assiette::Apec => "APEC (plafond du jour)",
        Assiette::ApecT2Journaliere => "APEC tranche 2 (plafond du jour)",
        Assiette::Cet => "CET (plafond du jour)",
        Assiette::T1Annuelle => "Tranche 1 (plafond de l'année)",
        Assiette::T2Annuelle => "Tranche 2 (plafond de l'année)",
        Assiette::CetAnnuelle => "CET (plafond de l'année)",
        Assiette::T1Mensuelle => "Tranche 1 (salariés au mois)",
        Assiette::T1MensuelleX115 => "Tranche 1 majorée pour les congés payés (salariés au mois)",
        Assiette::T2Mensuelle => "Tranche 2 (salariés au mois)",
        Assiette::ApecMensuelle => "APEC (plafond du mois)",
        Assiette::CetMensuelle => "CET (salariés au mois)",
        Assiette::T1T2Mensuelle => "Tranches 1 et 2 (salariés au mois)",
        Assiette::T2Conventionnelle => "Tranche 2 prévoyance (salariés au mois)",
        Assiette::PssPeriode => "Plafond de la période (forfait santé)",
        Assiette::BrutChomage => "Brut chômage et AGS",
        Assiette::BrutPlafonne => "Brut plafonné",
        Assiette::BrutX115Plafonne => "Brut majoré pour les congés payés, plafonné",
        Assiette::BrutPlafonneDfs => "Brut plafonné après DFS",
        Assiette::BrutX115PlafonneDfs => "Brut majoré pour les congés payés, plafonné, après DFS",
        Assiette::ForfaitSocial => "Assiette forfait social",
        Assiette::ContributionDeRupture => "Assiette de la contribution de rupture",
        Assiette::Zero => "Sans assiette",
        Assiette::RemunerationPercueHorsEna => "Rémunération perçue (absence)",
        Assiette::RemunerationHabituelleHorsEna => "Rémunération habituelle (absence)",
        Assiette::HeuresEnPlus => "Heures en plus",
        Assiette::HeuresEnPlusHeures => "Heures en plus (nombre)",
        Assiette::HeuresEnPlusExonere => "Heures en plus, net exonéré",
        Assiette::CsgDesHeuresExonerees => "Heures en plus exonérées, assiette CSG",
        Assiette::ApprentiExonere => "Apprenti, part exonérée",
        Assiette::ApprentiNonImposable => "Apprenti, net non imposable",
        Assiette::ApprentiSansTaxes => "Apprenti, brut hors taxes sur les salaires et d'apprentissage",
        Assiette::IjSubrogeesNettes => "IJ subrogées nettes",
        Assiette::IjSubrogeesAssiettePas => "IJ subrogées, assiette PAS",
    }
}

/// Les assiettes de cotisation de chaque paie de la periode, et son plafond.
pub fn assiettes(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    let p = Periode::de(ctx, d, true)?;
    let (avert, mut lignes) = (Vec::new(), Vec::new());
    let mut lecture = Lecture::nouvelle(ctx, &d.departs, &d.porteurs);
    let mut vues: BTreeSet<Assiette> = BTreeSet::new();
    for m in p.mois.clone() {
        for paie in lecture.paies(m)?.iter() {
            let mut l = Ligne::nouvelle();
            l.m(C::Mois, m).t(C::Salarie, qui(paie.salarie())?).ot(C::Contrat, paie.engagement().numero.clone());
            l.de_la_paie_ou_rien(paie.plafond().map(PlafondDeLaSecuriteSociale::au_centime));
            for (k, v) in paie.bases() {
                l.assiette(*k, Some(v.au_centime()))?;
                vues.insert(*k);
            }
            if !paie.bases().contains_key(&Assiette::Csg) {
                l.assiette(Assiette::Csg, paie.base_csg()?.map(|m| engagement::calcul::BaseDeCotisation::Montant(m.au_centime().montant())))?;
                vues.insert(Assiette::Csg);
            }
            lignes.push(l);
            // LES RAPPELS DE SALAIRE VERSES AVEC LA PAIE (`engagement::rappel::RappelCotise`) : la DSN du mois declare les
            // assiettes de chacun, en difference, a la periode du mois qu'il corrige (`declarations::dsn::rappels_du_versement`) ;
            // une ligne chacun, « au titre » de ce mois, comme le bulletin les imprime. Il n'ouvre aucun plafond (BOSS,
            // assiette generale, § 920 : « aucun plafond n'est applicable »).
            for r in paie.rappels() {
                let mut l = Ligne::nouvelle();
                let numero = r.contrat.clone().or_else(|| paie.engagement().numero.clone());
                l.m(C::Mois, m).t(C::Salarie, format!("{} — au titre {}", qui(paie.salarie())?, socle::texte::de(&r.mois_rappele.libelle(Graphie::Accentuee)))).ot(C::Contrat, numero);
                l.de_la_paie(PlafondDeLaSecuriteSociale::ZERO);
                for (k, v) in &r.bases {
                    l.assiette(*k, Some(v.au_centime()))?;
                    vues.insert(*k);
                }
                if !r.bases.contains_key(&Assiette::Csg) {
                    l.assiette(Assiette::Csg, Some(engagement::calcul::BaseDeCotisation::Montant(r.base_csg.au_centime().montant())))?;
                    vues.insert(Assiette::Csg);
                }
                lignes.push(l);
            }
        }
    }
    let mut cols = vec![C::Mois.colonne(), C::Salarie.colonne(), C::Contrat.colonne()];
    for k in Assiette::TOUTES.iter().copied().filter(|k| vues.contains(k)) {
        cols.push(C::DeLAssiette(k).titree(titre_de_l_assiette(k)));
    }
    cols.push(C::DeLaNotion(Notion::PlafondDeLaSecuriteSociale).colonne());
    let mut t = Tableau::nouveau(EtatDExport::Assiettes, "Assiettes de cotisation", p.libelle.clone());
    t.mois = p.mois.clone();
    t.avertissements = avert;
    t.avertissements.extend(lecture.avertissements());
    t.colonnes = cols;
    t.sections = sections_de(lignes, |l| l.mois(C::Mois), section_du_mois, Some(&|l| cle_tri(l, &[C::Salarie, C::Contrat])))?;
    t.sources = SourcesDeLEtat::de(detail!("Les assiettes du calcul, telles que la DSN les déclare ; le plafond, tel que le bulletin l'applique.")).selon(&droit::avis::textes()?.plafond_de_chaque_paie);
    finir(ctx, &mut t, Some(&p), "assiettes", d.format,d.ecrire)?;
    Ok(t)
}

// =============================================== 11. les heures et les cachets

/// Contrat par contrat, cachets, heures retenues pour les annexes 8 et 10,
/// jours travailles, brut, lus dans les paies ecrites des engagements valides.
pub fn heures_et_cachets(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    let p = Periode::de(ctx, d, false)?;
    let mut lignes = Vec::new();
    let mut lecture = Lecture::nouvelle(ctx, &d.departs, &d.porteurs);
    let avert = Vec::new();
    for m in p.mois.clone() {
        // Une activite se date par ses jours : l'ecart que la DSN du mois porte d'un mois d'avant
        // (`engagement::etats::EcartDeclare`) n'en est pas une de ce mois-la.
        for paie in lecture.paies(m)?.iter().filter(|p| p.ecart().is_none()) {
            let e = paie.engagement();
            // Les cachets et les jours que la paie compte (`PaieDuMois::activite` : pour une paie importee, ce que les
            // pieces disent du mois, une mesure tue restant vide) ; les heures pour les annexes, celles de ses lignes
            // (une paie importee dont aucune ligne n'est rattachee a une rubrique ne les dit pas).
            let (activite, heures) = (paie.activite(), paie.heures_annexes());
            let emploi = e.emploi.ecrit.emploi.clone().filter(|x| !x.is_empty()).or_else(|| paie.salarie().emploi.en_texte());
            let debut = e.contrat().debut().iso();
            // La fin du contrat, sinon son dernier jour travaille.
            let fin = match e.contrat().fin() {
                Some(f) => Some(f.iso()),
                None => e.dates_travail.last().map(|j| j.iso()),
            };
            let mut l = Ligne::nouvelle();
            l.m(C::Mois, m).t(C::Salarie, qui(paie.salarie())?).t(C::CleSalarie, paie.salarie().id.to_string());
            l.ot(C::Contrat, e.numero.clone()).ot(C::Spectacle, titre_spectacle(paie)).ot(C::Emploi, emploi).t(C::Debut, jj(&debut)).ot(C::Fin, fin.as_deref().map(jj));
            l.grandeur_ou_rien(C::Cachets, activite.cachets).grandeur_ou_rien(C::Heures, heures).grandeur_ou_rien(C::Jours, activite.jours).de_la_paie_ou_rien(paie.brut().map(Brut::au_centime));
            lignes.push(l);
        }
    }
    // Des paies que l'etat ne compte pas encore (`PaieDeCote`) : il repond, vide s'il le faut, et dit pourquoi. Rien du
    // tout sur la periode : l'apercu le montre, vide, et le dit ; seul le fichier, qui n'aurait rien a porter, se refuse.
    let rien = lignes.is_empty() && lecture.avertissements().is_empty();
    let vide = format!("Aucun contrat validé sur la période ({}).", p.libelle);
    if rien && d.ecrire {
        return Err(refus(vide));
    }
    let mut t = Tableau::nouveau(EtatDExport::HeuresEtCachets, "Heures et cachets (annexes 8 et 10)", p.libelle.clone());
    if rien {
        t.avertissements.push(vide);
    }
    t.mois = lignes.iter().filter_map(|l| l.mois(C::Mois)).collect::<BTreeSet<_>>().into_iter().collect();
    t.sections = sections_de(lignes, |l| (au_rang(&l.texte(C::Salarie)), l.texte(C::CleSalarie), l.texte(C::Salarie)), |k| Ok(k.2.clone()), Some(&|l| cle_tri(l, &[C::Mois, C::Debut, C::Contrat])))?;
    t.colonnes = vec![
        C::Mois.colonne(),
        C::Salarie.colonne(),
        C::Contrat.colonne(),
        C::Spectacle.colonne(),
        C::Emploi.colonne(),
        C::Debut.colonne(),
        C::Fin.colonne(),
        C::Cachets.colonne(),
        C::Heures.titree("Heures (annexes)"),
        C::Jours.colonne(),
        C::DeLaNotion(Notion::Brut).colonne(),
    ];
    t.sources = SourcesDeLEtat::de(detail!("Les heures sont celles que déclare la rubrique de chaque cachet ; l'AEM est l'attestation déposée chaque mois à France Travail.")).selon(&droit::avis::textes()?.heures_d_un_cachet);
    t.avertissements = avert;
    t.avertissements.extend(lecture.avertissements());
    finir(ctx, &mut t, Some(&p), "heures-et-cachets", d.format,d.ecrire)?;
    Ok(t)
}

// =============================================== 12. le cout par spectacle

/// Chaque spectacle, salarie par salarie : deux homonymes, chacun par la cle de sa fiche, font deux lignes.
pub fn cout_par_spectacle(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    let p = Periode::de(ctx, d, true)?;
    let mut avert = Vec::new();
    let lignes = lignes_livre(ctx, &variables_de_la_compagnie(&ctx.lu), &p, &mut avert, d)?;
    let spectacle_de = |l: &LigneLivre| if l.spectacle.is_empty() { "(sans spectacle)".to_string() } else { l.spectacle.clone() };
    let mut a_trier = Vec::new();
    for ((sp, cle), c) in cumuls_par(&lignes, |l| Some((spectacle_de(l), l.cle_salarie.clone()))) {
        let mut ligne = Ligne::nouvelle();
        let nom = premier_nom(&lignes, |l| spectacle_de(l) == sp && l.cle_salarie == cle)?;
        ligne.t(C::Spectacle, sp).t(C::Salarie, nom).t(C::CleSalarie, cle.to_string()).compte(C::Bulletins, c.bulletins);
        // Une somme qu'aucun bulletin ne dit reste vide.
        poser_la_somme(&mut ligne, c.brut);
        poser_la_somme(&mut ligne, c.cotisations_patronales);
        poser_la_somme(&mut ligne, c.cout_employeur);
        poser_la_somme(&mut ligne, c.net_a_payer);
        a_trier.push(ligne);
    }
    let mut t = Tableau::nouveau(EtatDExport::CoutParSpectacle, "Coût employeur par spectacle", p.libelle.clone());
    t.mois = p.mois.clone();
    t.avertissements = avert;
    t.sections = sections_de(a_trier, |l| l.texte(C::Spectacle), |k| Ok(k.clone()), Some(&|l| cle_tri(l, &[C::Salarie, C::CleSalarie])))?;
    t.colonnes = vec![
        C::Spectacle.colonne(),
        C::Salarie.colonne(),
        C::Bulletins.colonne(),
        C::DeLaNotion(Notion::Brut).colonne(),
        C::DeLaNotion(Notion::CotisationsDeLEmployeur).titree("Charges patronales"),
        C::DeLaNotion(Notion::CoutEmployeur).colonne(),
        C::DeLaNotion(Notion::NetAvantImpot).colonne(),
    ];
    t.sources = SourcesDeLEtat::de(detail!("Les bulletins, rattachés au spectacle de leur engagement."));
    finir(ctx, &mut t, Some(&p), "cout-par-spectacle", d.format,d.ecrire)?;
    Ok(t)
}
