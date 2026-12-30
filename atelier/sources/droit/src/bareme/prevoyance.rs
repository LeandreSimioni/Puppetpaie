//! LA PREVOYANCE DE BRANCHE DES PERMANENTS : ce que la convention collective impose, lu dans
//! `donnees/prevoyance-conventionnelle-base.json`, rangé dans le programme, par sa forme (`Catalogue`), une fois par
//! processus (`socle::forme::livree`). Le catalogue porte le minimum de la branche ; ce que la compagnie souscrit se dit sur sa fiche
//! (`prevoyance_permanents`), et le moteur le confronte a ce minimum.

use super::{alsace_moselle, nom_du_salarie, ChampsEntreprise, Jour, Mutuelle, Pile, SalarieDuContrat};
use socle::date::{Anciennete, Duree, EnMois};
use socle::echec::{Classe, Lieu, R};
use crate::assiette::Assiette;
use crate::fiche::Lue as _;
use crate::fiche::{AnnexeConvention, CaseARemplir, CasePieceEntreprise, CasePieceSalarie, ExtensionT2, Idcc};
use crate::forme_bareme::Composant79;
use crate::natures::AuMois;
use crate::avis::Avis;
use crate::dit;
use crate::source::Fondement;
use socle::grandeurs::{Coefficient, Montant, Taux};
use socle::mois::Annee;
use socle::texte::pourcent;
use socle::valeur_de_texte::{FractionDeTexte, Lue as ValeurLue, PriseDEffet, ValeurDeTexte};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use crate::source::{regle, regles};

regles! {
    pub struct Catalogue {
        pub obligation_cadre: ObligationCadre,
        pub conventions: BTreeMap<Idcc, Regime>,
    }
}

regle! {
    pub struct ObligationCadre {
        pub taux: Taux,
    }
}

regles! {
    pub struct Regime {
        pub tranche_1: Option<ParStatut>,
        pub tranche_2: Option<ParStatut>,
        pub tranches_1_et_2: Option<ParStatut>,
        pub composant_de_la_tranche_2: Option<Composant79>,
        pub extension_a_la_tranche_2: Option<Extension>,
        pub annexes: Option<BTreeMap<AnnexeConvention, TauxDePrevoyance>>,
        pub non_cadres_sans_regime: Option<Fondement>,
        pub ouverture_des_non_cadres: Option<Ouverture>,
        pub sante: Option<Sante>,
        pub sante_minimum: Option<SanteMinimum>,
        pub financement_du_paritarisme: Option<Financement>,
    }
}

regles! {
    pub struct ParStatut {
        pub tous: Option<Vec<TauxDePrevoyance>>,
        pub non_cadres: Option<Vec<TauxDePrevoyance>>,
        pub cadres: Option<Vec<TauxDePrevoyance>>,
    }
}

regle! {
    pub struct TauxDePrevoyance {
        pub taux: Option<Taux>,
        pub part_de_l_employeur: PartDeLEmployeur,
        pub jusqu_en: Option<Annee>,
    }
}

#[derive(Debug, Clone, Copy)]
pub enum PartDeLEmployeur {
    Fraction(FractionDeTexte),
    Taux(Taux),
}

impl ValeurDeTexte for PartDeLEmployeur {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<PartDeLEmployeur, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum Ecrite {
            Fraction(ValeurLue<FractionDeTexte>),
            Taux(ValeurLue<Taux>),
        }
        Ok(match <Ecrite as serde::Deserialize>::deserialize(d)? {
            Ecrite::Fraction(f) => PartDeLEmployeur::Fraction(f.0),
            Ecrite::Taux(t) => PartDeLEmployeur::Taux(t.0),
        })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        match self {
            PartDeLEmployeur::Fraction(f) => f.se_lit_dans(texte),
            PartDeLEmployeur::Taux(t) => t.se_lit_dans(texte),
        }
    }
}

regle! {
    pub struct Ouverture {
        pub anciennete: Duree<EnMois>,
    }
}

regles! {
    pub struct Extension {
        pub tous: TauxDePrevoyance,
        pub cadres: TauxDePrevoyance,
    }
}

regle! {
    pub struct TauxDeSante {
        pub depuis: PriseDEffet,
        pub taux: Taux,
    }
}

regles! {
    pub struct SanteMinimum {
        pub socle: Vec<TauxDeSante>,
        pub annexes: Option<BTreeMap<AnnexeConvention, Vec<TauxDeSante>>>,
    }
}

regle! {
    pub struct Financement {
        pub taux: Taux,
        pub plancher: Montant,
        pub plafond: Montant,
    }
}

regles! {
    pub struct Sante {
        pub taux: Vec<TauxDeSante>,
        pub alsace_moselle: Vec<TauxDeSante>,
    }
}

const TRANCHE_1: Assiette = Assiette::T1Mensuelle;
const TRANCHE_2: Assiette = Assiette::T2Conventionnelle;

impl TauxDePrevoyance {
    fn de_l_annee(suite: &[TauxDePrevoyance], an: Option<Annee>) -> Option<&TauxDePrevoyance> {
        suite.iter().find(|t| an.is_none_or(|a| t.jusqu_en.is_none_or(|derniere| a <= derniere)))
    }

    fn part(&self) -> R<Coefficient> {
        match self.part_de_l_employeur {
            PartDeLEmployeur::Fraction(f) => Ok(f.de(Coefficient::UN)),
            PartDeLEmployeur::Taux(le_sien) => self.taux.and_then(|t| le_sien.rapportee_a(t)).map(socle::grandeurs::Par::en_coefficient).ok_or_else(|| socle::fichiers::absent("taux")),
        }
    }
}

impl ParStatut {
    fn du(&self, cadre: bool, an: Option<Annee>) -> Option<&TauxDePrevoyance> {
        let siens = if cadre { &self.cadres } else { &self.non_cadres };
        TauxDePrevoyance::de_l_annee(siens.as_ref().or(self.tous.as_ref())?, an)
    }
}

impl Regime {
    fn du<'a>(&'a self, tranche: &'a Option<ParStatut>, cadre: bool, an: Option<Annee>) -> Option<&'a TauxDePrevoyance> {
        [tranche, &self.tranches_1_et_2].into_iter().flatten().find_map(|p| p.du(cadre, an))
    }

    fn ouverture(&self, cadre: bool) -> Option<(Anciennete, &Ouverture)> {
        self.ouverture_des_non_cadres.as_ref().filter(|_| !cadre).map(|o| (Anciennete::from(o.anciennete), o))
    }
}

/// Le catalogue livre.
pub fn catalogue() -> R<Arc<Catalogue>> {
    static CACHE: OnceLock<Arc<Catalogue>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../../logiciel/donnees/prevoyance-conventionnelle-base.json"), socle::du_logiciel!("Le catalogue de la prévoyance de branche livré ne se lit pas."), Ok)
}

/// Le financement du paritarisme de la convention `idcc` (le FCAP-SVP de la 3090), si elle en a un.
pub fn financement(idcc: &Idcc) -> R<Option<Financement>> {
    Ok(catalogue()?.conventions.get(idcc).and_then(|r| r.financement_du_paritarisme.clone()))
}

fn dernier<'a>(suite: &'a [TauxDeSante], jour: Option<&Jour>) -> Option<&'a TauxDeSante> {
    suite.iter().filter(|t| jour.is_none_or(|j| t.depuis.jour() <= *j)).max_by_key(|t| t.depuis.jour())
}

/// La convention a-t-elle un regime de sante a elle ?
pub fn a_un_regime_de_sante(ent: &ChampsEntreprise) -> R<bool> {
    let c = catalogue()?;
    Ok(ent.idcc.dite().and_then(|i| c.conventions.get(i)).is_some_and(|r| r.sante.is_some()))
}

/// La complementaire sante que la CONVENTION fixe, quand elle en fixe une ; `None` si la convention n'a pas de section
/// `sante`.
pub(crate) fn sante_conventionnelle(bar: &Pile, ent: &ChampsEntreprise, sal: &SalarieDuContrat, au_mois: &AuMois, du_contrat: &socle::date::Periode, fin: Option<&Jour>) -> R<Option<Mutuelle>> {
    let c = catalogue()?;
    let Some(idcc) = ent.idcc.dite() else { return Ok(None) };
    let Some(sante) = c.conventions.get(idcc).and_then(|r| r.sante.as_ref()) else { return Ok(None) };
    if super::sans_sante(sal, au_mois, du_contrat) {
        return Ok(Some(Mutuelle::Sans));
    }
    let suite = if alsace_moselle(ent, sal) { &sante.alsace_moselle } else { &sante.taux };
    let Some(t) = dernier(suite, fin) else {
        return Err(socle::refus!(
            "Complémentaire santé des permanents, convention {} : aucun taux \
en vigueur au {} dans le catalogue de branche.",
            idcc,
            match fin {
                Some(j) => j.iso(),
                None => "jour de la paie".to_string(),
            }
        ));
    };
    let (pat, sous_un_minimum) = super::part_de_l_employeur_a_la_sante(bar, ent.permanent.ouvrir(au_mois).sante_permanents.dite())?;
    Ok(Some(Mutuelle::Pose { total: t.taux, pat, source: t.source.clone(), sous_un_minimum }))
}

/// LE MINIMUM DE LA COMPLEMENTAIRE SANTE que la convention exige : son taux du plafond, d'ou il vient, et son texte.
#[derive(Debug, Clone)]
pub struct MinimumDeSante {
    pub taux: Taux,
    pub origine: String,
    pub source: Fondement,
}

/// `super::minimum_sante`.
pub fn minimum_sante(ent: &ChampsEntreprise, jour: Option<&Jour>) -> R<Option<MinimumDeSante>> {
    let c = catalogue()?;
    let Some(m) = ent.idcc.dite().and_then(|i| c.conventions.get(i)).and_then(|r| r.sante_minimum.as_ref()) else { return Ok(None) };
    let annexe = ent.annexe_convention.dite();
    let (table, qui) = match annexe.and_then(|n| m.annexes.as_ref().and_then(|a| a.get(n)).map(|t| (n, t))) {
        Some((n, t)) => (t, format!("annexe {}", n)),
        None => (&m.socle, "socle".to_string()),
    };
    Ok(dernier(table, jour).map(|t| MinimumDeSante { taux: t.taux, origine: format!("{}, depuis le {}", qui, t.depuis.jour().jj_mm_aaaa()), source: t.source.clone() }))
}

fn regime<'a>(c: &'a Catalogue, idcc: &Idcc) -> R<&'a Regime> {
    c.conventions.get(idcc).ok_or_else(|| {
        let connues: Vec<&str> = c.conventions.keys().map(|k| k.as_ref()).collect();
        socle::echec::refus_avec(
            socle::du_logiciel!("La prévoyance des permanents de cette convention collective n'est pas relevée."),
            Lieu {
                detail: Some(format!(
                    "Prévoyance des permanents : la convention collective {} n'est pas \
relevée.\n  \
Relevées à ce jour : {}.\n  \
Ce qui manque n'est pas du code -- le mécanisme est écrit -- mais \
un bloc de nombres : le titre << prévoyance >> de cette convention \
sur Légifrance (taux, assiette, répartition, conditions \
d'ouverture), à ajouter dans logiciel/donnees/prevoyance-\
conventionnelle-base.json avec sa source.\n  \
Tant qu'il manque, le moteur refuse de payer un permanent : une \
prévoyance oubliée ne se voit pas sur un bulletin, elle se \
découvre le jour où le salarié en a besoin.",
                    idcc,
                    if connues.is_empty() { "aucune".to_string() } else { connues.join(", ") }
                )),
                ..Lieu::default()
            },
        )
    })
}

/// Les mois revolus de `depuis` a `jusqu_a`, quand l'un et l'autre sont dits.
fn mois_entre(depuis: Option<&Jour>, jusqu_a: Option<&Jour>) -> Option<Anciennete> {
    Some(Anciennete::revolue(depuis?, jusqu_a?))
}

fn seuil_atteint(seuil: Anciennete, sal: &SalarieDuContrat, au_mois: &AuMois, fin: Option<&Jour>) -> R<bool> {
    if let Some(mois) = mois_entre(sal.permanent.ouvrir(au_mois).prevoyance_branche_depuis.dite(), fin) {
        return Ok(mois >= seuil);
    }
    let mois_maison = mois_entre(sal.date_anciennete.dite(), fin);
    if mois_maison.is_some_and(|m| m >= seuil) {
        return Ok(true);
    }
    let nom = nom_du_salarie(sal);
    Err(CaseARemplir::du_salarie(&sal.id, &nom, CasePieceSalarie::PrevoyanceBrancheDepuis).refus(Classe::Manque, socle::mots!(
        "{} : sa prévoyance commence après {} mois dans le spectacle vivant, ici ou dans une autre compagnie, et {}. Dire « Dans la \
branche depuis » sur sa fiche : s'il n'y travaillait pas avant, son jour d'embauche chez nous.",
        nom,
        seuil.mois_dits(),
        match mois_maison {
            Some(m) => format!("il n'en a que {} ici", m.mois_dits()),
            None => "la fiche ne dit pas son ancienneté ici".to_string(),
        }
    )))
}

struct Minimum {
    taux: Taux,
    part: Coefficient,
    origine: String,
    source: Fondement,
}

impl Minimum {
    fn de(t: &TauxDePrevoyance, qui: String) -> R<Option<Minimum>> {
        t.taux.map(|taux| Ok(Minimum { taux, part: t.part()?, origine: format!("{} : {}", qui, pourcent(taux)), source: t.source.clone() })).transpose()
    }
}

fn minimum_t1(reg: &Regime, obligation: &ObligationCadre, annexe: Option<&AnnexeConvention>, cadre: bool, an: Option<Annee>) -> R<Option<Minimum>> {
    let convention = match reg.du(&reg.tranche_1, cadre, an) {
        Some(t) => Minimum::de(t, "la convention".to_string())?,
        None => None,
    };
    let annexe = match annexe.and_then(|n| reg.annexes.as_ref()?.get(n).map(|t| (n, t))) {
        Some((n, t)) => Minimum::de(t, format!("l'annexe {} de la convention", n))?,
        None => None,
    };
    let retenu = match (convention, annexe) {
        (Some(c), Some(a)) if a.taux > c.taux => Some(a),
        (None, a) => a,
        (c, _) => c,
    };
    if !cadre || retenu.as_ref().is_some_and(|m| obligation.taux <= m.taux) {
        return Ok(retenu);
    }
    let origine = match &retenu {
        Some(m) => format!("{}, porté à {} par l'obligation cadre", m.origine, pourcent(obligation.taux)),
        None => format!("l'obligation cadre : {}", pourcent(obligation.taux)),
    };
    Ok(Some(Minimum { taux: obligation.taux, part: Coefficient::UN, origine, source: obligation.source.clone() }))
}

/// Une tranche de la prevoyance d'un permanent : ses deux parts, en pourcent, son assiette, et si le regime de la
/// convention l'impose (la tranche 2 obligatoire) ou si c'est son extension ; `source` : le texte de son taux, aucun quand
/// c'est celui du contrat de la compagnie.
#[derive(Debug, Clone)]
pub struct Part {
    pub taux_pat: Taux,
    pub taux_sal: Taux,
    pub base: Assiette,
    pub obligatoire: bool,
    pub source: Option<Fondement>,
}

/// Ce qu'un permanent cotise en prevoyance ce mois-la.
#[derive(Debug, Clone)]
pub enum Cotisation {
    /// La convention n'a pas de regime pour ses non cadres : pas de ligne.
    SansRegime,
    /// Le regime existe, l'anciennete qui l'ouvre n'est pas atteinte (`ouverture`) : la ligne est a taux nul ; `source` : le
    /// texte qui dit quand elle s'ouvre.
    PasDue { source: Fondement },
    /// La tranche 1, et la tranche 2 quand le regime ou son extension la porte.
    /// `sous_un_minimum` : ce que le contrat de la compagnie a sous la convention ou la loi.
    Due { t1: Part, t2: Option<(Part, Composant79)>, sous_un_minimum: Vec<Avis> },
}

fn repartir(taux: Taux, part: Coefficient, base: Assiette, obligatoire: bool, source: Option<Fondement>) -> Part {
    let pat = taux * part;
    Part { taux_pat: pat, taux_sal: taux - pat, base, obligatoire, source }
}

/// Ce qu'un permanent cotise en prevoyance ce mois-la.
pub fn cotisation(sal: &SalarieDuContrat, au_mois: &AuMois, cadre: bool, fin: Option<&Jour>, entreprise: &ChampsEntreprise) -> R<Cotisation> {
    let c = catalogue()?;
    let idcc = super::la_convention(entreprise)?;
    let reg = regime(&c, idcc)?;
    let an = fin.map(|j| j.annee());
    let ent = entreprise.permanent.ouvrir(au_mois).prevoyance_permanents.dite();
    let contrat = ent.is_some_and(|p| p.regime.est_dite());
    let ent_taux = ent.and_then(|p| p.taux.dite());
    let part_du_contrat = ent_taux.and_then(|t| t.part_patronale.dite()).map(|p| socle::grandeurs::courte(*p).en_coefficient());
    let pour = if cadre { "cadres" } else { "non-cadres" };
    if !cadre && reg.non_cadres_sans_regime.is_some() && !contrat {
        return Ok(Cotisation::SansRegime);
    }
    let du_texte = reg.du(&reg.tranche_1, cadre, an);
    if !contrat && du_texte.is_some_and(|t| t.taux.is_none()) {
        return Err(CaseARemplir::de_l_entreprise(CasePieceEntreprise::PrevoyancePermanents).refus(Classe::Manque, socle::mots!(
            "La convention {} ne fixe pas le taux de la prévoyance des permanents : c'est celui du contrat que la compagnie a souscrit. \
Dans la fiche Employeur, « Prévoyance des permanents », choisir le régime « Un contrat d'entreprise » et dire ses taux, lus sur \
le contrat ou l'appel de cotisations.",
            idcc
        )));
    }
    if let Some((seuil, ouverture)) = reg.ouverture(cadre) {
        if !seuil_atteint(seuil, sal, au_mois, fin)? {
            return Ok(Cotisation::PasDue { source: ouverture.source.clone() });
        }
    }

    let minimum = minimum_t1(reg, &c.obligation_cadre, entreprise.annexe_convention.dite(), cadre, an)?;
    let mut sous_un_minimum = Vec::new();
    let (taux, part, source) = if contrat {
        let Some(t1_contrat) = ent_taux.and_then(|t| if cadre { t.t1_cadre.dite() } else { t.t1_non_cadre.dite() }) else {
            return Err(socle::refus!(
                "Fiche Employeur, « Prévoyance des permanents » : le régime \
est « contrat d'entreprise » mais son taux {} manque. Un contrat \
d'entreprise remplace le taux conventionnel : il faut le dire \
en entier, sinon le moteur ne sait pas s'il atteint le \
minimum de la branche.",
                pour
            ));
        };
        let propose = socle::grandeurs::courte(*t1_contrat);
        if let Some(m) = minimum.as_ref().filter(|m| propose < m.taux) {
            sous_un_minimum.push(
                Avis::avertir(
                    dit!("La prévoyance des {} est à {}, votre convention demande au moins {} (fiche Employeur).", pour, pourcent(propose), pourcent(m.taux)),
                    &m.source,
                )
                .en_detail(crate::detail!("Ce minimum : {}.", m.origine)),
            );
        }
        let seul = c.obligation_cadre.taux.rapportee_a(propose).filter(|_| cadre).map(|p| p.en_coefficient().min(Coefficient::UN));
        let part = match (part_du_contrat, du_texte, seul) {
            (Some(p), _, _) => p,
            (None, Some(t), Some(seul)) => t.part()?.max(seul),
            (None, Some(t), None) => t.part()?,
            (None, None, Some(seul)) if seul == Coefficient::UN => seul,
            (None, None, _) => {
                return Err(CaseARemplir::de_l_entreprise(CasePieceEntreprise::PrevoyancePermanents).refus(Classe::Manque, socle::mots!(
                    "Prévoyance des {} : la part de l'employeur est à remplir (fiche Employeur, « Prévoyance des permanents »). La \
convention {} ne la fixe pas : elle est sur le contrat de la compagnie.",
                    pour, idcc
                )))
            }
        };
        (propose, part, None)
    } else {
        let Some(m) = minimum else {
            return Err(CaseARemplir::de_l_entreprise(CasePieceEntreprise::PrevoyancePermanents).refus(Classe::Manque, socle::mots!(
                "Prévoyance des permanents : la convention {} ne fixe pas de taux de tranche 1 ; celui du contrat de \
la compagnie se dit dans la fiche Employeur, « Prévoyance des permanents ».",
                idcc
            )));
        };
        (m.taux, m.part, Some(m.source))
    };

    let de_l_employeur = taux * part;
    let exigee = c.obligation_cadre.taux;
    if cadre && de_l_employeur < exigee {
        sous_un_minimum.push(Avis::avertir(
            dit!("Pour un cadre, la compagnie paie {} de prévoyance sur la tranche 1, elle en doit au moins {} (fiche Employeur).", pourcent(de_l_employeur), pourcent(exigee)),
            &c.obligation_cadre.source,
        ));
    }

    let t1 = repartir(taux, part, TRANCHE_1, false, source);
    let composant = || reg.composant_de_la_tranche_2.clone().ok_or_else(|| socle::fichiers::absent("composant_de_la_tranche_2"));
    let mut t2: Option<(Part, Composant79)> = None;
    if let Some((t, taux)) = reg.du(&reg.tranche_2, cadre, an).filter(|_| !contrat).and_then(|t| t.taux.map(|taux| (t, taux))) {
        t2 = Some((repartir(taux, t.part()?, TRANCHE_2, true, Some(t.source.clone())), composant()?));
    }
    let ext = ent.and_then(|p| p.extension_t2.dite());
    if let Some(ext) = ext.filter(|e| **e == ExtensionT2::Tous || cadre) {
        let propre = reg.extension_a_la_tranche_2.as_ref().map(|o| match ext {
            ExtensionT2::Tous => &o.tous,
            ExtensionT2::Cadres => &o.cadres,
        });
        let Some((t, taux)) = propre.and_then(|t| t.taux.map(|taux| (t, taux))) else {
            return Err(socle::refus!(
                "L'extension T2 << {} >> n'existe pas dans le régime de la \
convention {}.",
                ext.as_str(),
                idcc
            ));
        };
        let part = match part_du_contrat {
            Some(p) => p,
            None => t.part()?,
        };
        t2 = Some((repartir(taux, part, TRANCHE_2, false, Some(t.source.clone())), composant()?));
    }
    Ok(Cotisation::Due { t1, t2, sous_un_minimum })
}

pub fn affiliation(sal: &SalarieDuContrat, au_mois: &AuMois, cadre: bool, fin: &Jour, entreprise: &ChampsEntreprise) -> R<super::AffiliationPrevoyance> {
    use super::AffiliationPrevoyance as A;
    match cotisation(sal, au_mois, cadre, Some(fin), entreprise)? {
        Cotisation::SansRegime | Cotisation::PasDue { .. } => return Ok(A::NonAffilie),
        Cotisation::Due { .. } => {}
    }
    let c = catalogue()?;
    let Some((seuil, _)) = regime(&c, super::la_convention(entreprise)?)?.ouverture(cadre) else {
        return Ok(A::DesLEmbauche);
    };
    if let Some(j) = sal.permanent.ouvrir(au_mois).prevoyance_branche_depuis.dite().copied().and_then(|d| seuil.atteinte(&d)) {
        return Ok(A::Le(j));
    }
    match sal.date_anciennete.dite().copied().and_then(|d| seuil.atteinte(&d)) {
        Some(j) => Ok(A::AuPlusTardLe(j)),
        None => Err(socle::refus!(
            "{} : la prévoyance s'ouvre après {} mois d'ancienneté dans la branche. Dites sur sa fiche ({}) \
son entrée dans la branche (« Dans la branche depuis ») ou son ancienneté (« Dans la compagnie depuis »).",
            nom_du_salarie(sal),
            seuil.mois_dits(),
            crate::page!(Salaries)
        )),
    }
}
