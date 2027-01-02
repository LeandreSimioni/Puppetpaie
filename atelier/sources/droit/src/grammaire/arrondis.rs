//! LES ARRONDIS : a quelle unite, vers ou, et ce que devient un demi.

use super::seuils::MotDesSeuils;
use super::{Calculs, Lecteur, Lu, MotDeLaPaie, Qui, Regle};
use crate::forme_bareme::IdDeCotisation;
use crate::source::{Fondement, Source};
use socle::arrondi::{Arrondi, Unite, Vers};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Effectif, Grandeur, Taux};

/// UN MOT DES ARRONDIS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MotDesArrondis {
    Arrondi,
    A(Unite),
    Decimales,
    DeuxiemeDecimale,
    Vers(Vers),
    /// Chaque cotisation a la sienne.
    SurSaLigne,
    FractionDe,
    Demi,
    ComptePour,
    JusteAuMilieu,
    OnMonte,
    FinitPar,
    Exactement,
    PasseA,
    DuDessus,
    Vise,
    CoutEmployeur,
    TombePile,
    Manque,
    SePlaceSur,
    Jamais,
    EcarteLeMoins,
    CalculExact,
    TenuCompte,
    ProduitDe,
}

use MotDesArrondis as M;

pub(super) const REGLES_DES_ARRONDIS: &[(MotDesArrondis, &[&str])] = &[
    (M::Arrondi, &["arrondi", "arrondie", "arrondis", "arrondit", "arrondissent"]),
    (M::A(Unite::Entier), &["entier", "euro", "unité"]),
    (M::A(Unite::DizaineDeCentimes), &["dizaine de centimes d'euro"]),
    (M::A(Unite::Centime), &["centime", "centimes"]),
    (M::A(Unite::Centieme), &["centième"]),
    (M::A(Unite::DixMillieme), &["dix millième"]),
    (M::Decimales, &["décimales"]),
    (M::DeuxiemeDecimale, &["deuxième décimale"]),
    (M::Vers(Vers::LePlusProche), &["le plus proche", "la plus proche"]),
    (M::Vers(Vers::LeBas), &["inférieur", "inférieure", "immédiatement inférieur"]),
    (M::SurSaLigne, &["sur sa ligne"]),
    (M::FractionDe, &["la fraction d'"]),
    (M::Demi, &["demi"]),
    (M::ComptePour, &["est comptée pour", "compte pour"]),
    (M::JusteAuMilieu, &["juste au milieu"]),
    (M::OnMonte, &["on monte"]),
    (M::FinitPar, &["finit par"]),
    (M::Exactement, &["exactement"]),
    (M::PasseA, &["passe à"]),
    (M::DuDessus, &["du dessus"]),
    (M::Vise, &["vise"]),
    (M::CoutEmployeur, &["coût employeur"]),
    (M::TombePile, &["tombe pile"]),
    (M::Manque, &["manque"]),
    (M::SePlaceSur, &["se place sur"]),
    (M::Jamais, &["jamais"]),
    (M::EcarteLeMoins, &["écarte le moins"]),
    (M::CalculExact, &["calcul exact"]),
    (M::TenuCompte, &["tenu compte"]),
    (M::ProduitDe, &["produit de l'", "égale au produit", "égal au produit"]),
];

/// UN ARRONDI QU'UN TEXTE DIT, et ce texte.
#[derive(Debug, Clone)]
pub struct ArrondiLu {
    arrondi: Arrondi,
    source: Fondement,
}

impl ArrondiLu {
    pub fn de<G: Grandeur>(&self, g: G) -> G {
        self.arrondi.de(g)
    }

    /// Toutes les decimales qu'il garde, ecrites.
    pub fn en_toutes_decimales(&self, c: Coefficient) -> Coefficient {
        socle::grandeurs::decimales_ecrites(self.de(c), self.arrondi.decimales())
    }

    pub fn source(&self) -> &Fondement {
        &self.source
    }
}

/// LE CENTIME D'UN COUT VISE : quelles cotisations le prennent, et le texte qui le dit.
#[derive(Debug, Clone)]
pub struct CentimeDuCoutVise {
    sur: Vec<IdDeCotisation>,
    source: Fondement,
}

impl CentimeDuCoutVise {
    /// Celles dont il prend une : la ou il ecarte le moins.
    pub fn sur(&self) -> &[IdDeCotisation] {
        &self.sur
    }

    pub fn source(&self) -> &Fondement {
        &self.source
    }
}

/// LES ARRONDIS QUE LEURS PHRASES DISENT.
#[derive(Debug, Clone)]
pub struct Arrondis {
    pub cotisations: ArrondiLu,
    pub declares: ArrondiLu,
    pub dus_au_fisc: ArrondiLu,
    pub effectif: ArrondiLu,
    pub grand_deplacement: ArrondiLu,
    pub certificat_conges_spectacles: ArrondiLu,
    pub liste_du_casc: ArrondiLu,
    pub tarif_d_un_artiste: ArrondiLu,
    pub reduction_generale: ArrondiLu,
    travailleurs_handicapes: ArrondiLu,
    pub cout_vise: CentimeDuCoutVise,
}

impl Arrondis {
    /// LES TRAVAILLEURS HANDICAPES A EMPLOYER : le produit de l'effectif par ce taux, arrondi.
    pub fn travailleurs_handicapes(&self, effectif: Effectif, taux: Taux) -> Effectif {
        self.travailleurs_handicapes.de(effectif.fois_taux(taux))
    }
}

impl Calculs {
    /// LES ARRONDIS QUE LA GRAMMAIRE A LUS.
    pub fn formules_des_arrondis(&self) -> Vec<String> {
        let a = &self.arrondis;
        let dit = |quoi: &str, a: &ArrondiLu| format!("[{}] arrondi {}", quoi, a.arrondi);
        vec![
            dit("cotisation, sur sa ligne", &a.cotisations),
            dit("cotisations déclarées et leurs assiettes", &a.declares),
            dit("somme due au fisc", &a.dus_au_fisc),
            dit("effectif annuel", &a.effectif),
            dit("limite réduite d'un grand déplacement", &a.grand_deplacement),
            dit("certificat de congés spectacles", &a.certificat_conges_spectacles),
            dit("salaires de la liste de la CASC-SVP", &a.liste_du_casc),
            dit("taux réduit d'un artiste", &a.tarif_d_un_artiste),
            dit("coefficient de la réduction générale", &a.reduction_generale),
            dit("travailleurs handicapés à employer = effectif × taux d'obligation", &a.travailleurs_handicapes),
            format!("[coût employeur visé] le total tombe pile, le centime sur {}", a.cout_vise.sur.iter().map(IdDeCotisation::to_string).collect::<Vec<_>>().join(" ou ")),
        ]
    }
}

impl Lecteur<'_> {
    pub(super) fn arrondis(&self) -> R<Arrondis> {
        let t = &self.mots.arrondis;
        let handicapes = Lu::DesSeuils(MotDesSeuils::EmploiDesTravailleursHandicapes);
        let produit = [handicapes.clone(), arrondi(M::ProduitDe), Lu::Effectif, handicapes, Lu::Article("L5212-2".into())];
        Ok(Arrondis {
            cotisations: self.arrondi(&t.cotisations, &[], &[arrondi(M::SurSaLigne)])?,
            declares: self.arrondi(&t.declares, &[Lu::Regle(Regle::Et), Lu::Regle(Regle::Et), Lu::Regle(Regle::Ou)], &[])?,
            dus_au_fisc: self.arrondi(&t.dus_au_fisc, &[Lu::Regle(Regle::Et)], &[])?,
            effectif: self.arrondi(&t.effectif, &[Lu::Effectif, Lu::Qui(Qui::Employeur)], &[])?,
            grand_deplacement: self.arrondi(&t.grand_deplacement, &[], &[])?,
            certificat_conges_spectacles: self.arrondi(&t.certificat_conges_spectacles, &[], &[])?,
            liste_du_casc: self.arrondi(&t.liste_du_casc, &[Lu::Mot(MotDeLaPaie::Remuneration)], &[])?,
            tarif_d_un_artiste: self.arrondi(&t.tarif_d_un_artiste, &[], &[])?,
            reduction_generale: self.arrondi(&t.reduction_generale, &[], &[])?,
            travailleurs_handicapes: self.arrondi(&t.travailleurs_handicapes, &produit, &[])?,
            cout_vise: self.centime_du_cout_vise(&t.cout_vise)?,
        })
    }

    fn centime_du_cout_vise(&self, textes: &Fondement) -> R<CentimeDuCoutVise> {
        let [s] = textes.sources()[..] else { return Err(socle::fichiers::absent("le texte du coût visé")) };
        let dit = [
            Lu::Regle(Regle::Lorsque),
            arrondi(M::Vise),
            arrondi(M::CoutEmployeur),
            Lu::Regle(Regle::Colonne(super::ColonneDeTaux::Total)),
            arrondi(M::TombePile),
            arrondi(M::A(Unite::Centime)),
            arrondi(M::Manque),
            Lu::Regle(Regle::Ou),
            Lu::Regle(Regle::Depasse),
            arrondi(M::SePlaceSur),
            Lu::Qui(Qui::Employeur),
            arrondi(M::Jamais),
            super::mesures::notion("retraite"),
        ];
        let lus = self.lire(s)?;
        let lus = lus.strip_prefix(&dit[..]).ok_or_else(|| self.pas_a_sa_place(s))?;
        let debut = [arrondi(M::A(Unite::Centime)), arrondi(M::Manque), Lu::Regle(Regle::Ou), Lu::Regle(Regle::Depasse), arrondi(M::SePlaceSur)];
        let fin = [Lu::Nombre(Coefficient::UN + Coefficient::UN), arrondi(M::EcarteLeMoins), arrondi(M::CalculExact)];
        let nommees = lus.strip_prefix(&debut[..]).and_then(|l| l.strip_suffix(&fin[..]));
        let Some([une, Lu::Regle(Regle::Ou), autre]) = nommees else { return Err(self.pas_a_sa_place(s)) };
        let lignes = self.lignes_de_la_paie(s)?;
        let la_ligne = |nommee: &Lu| match lignes.iter().filter(|(_, dits)| dits[..] == [nommee.clone()]).collect::<Vec<_>>()[..] {
            [(id, _)] => Ok(id.clone()),
            _ => Err(self.faute(s, "elle ne nomme pas une ligne de la paie, et une seule")),
        };
        Ok(CentimeDuCoutVise { sur: vec![la_ligne(une)?, la_ligne(autre)?], source: textes.clone() })
    }

    /// L'ARRONDI QUE CE TEXTE DIT de ce que nomme `de_quoi`, et a l'endroit que nomme `ou`.
    fn arrondi(&self, textes: &Fondement, de_quoi: &[Lu], ou: &[Lu]) -> R<ArrondiLu> {
        let sources = textes.sources();
        let s = *sources.first().ok_or_else(|| socle::fichiers::absent("le texte d'un arrondi"))?;
        let lus: Vec<Lu> = sources.iter().map(|s| self.lire(s)).collect::<R<Vec<_>>>()?.concat();
        // « ceci s'arrondit », ou « le logiciel arrondit ceci ».
        let arrondit = [arrondi(M::Arrondi)];
        let suite = lus.strip_prefix(de_quoi).and_then(|l| l.strip_prefix(&arrondit[..])).or_else(|| lus.strip_prefix(&arrondit[..])?.strip_prefix(de_quoi));
        let (unite, vers, suite) = suite.and_then(unite_et_vers).ok_or_else(|| self.pas_a_sa_place(s))?;
        let suite = suite.strip_prefix(ou).ok_or_else(|| self.pas_a_sa_place(s))?;
        let vers = le_demi(unite, vers, suite).ok_or_else(|| self.pas_a_sa_place(s))?;
        Ok(ArrondiLu { arrondi: Arrondi::a(unite, vers), source: textes.clone() })
    }

    /// L'ARRONDI QUE CETTE PHRASE DIT, ou qu'elle le dise.
    pub(super) fn arrondi_dit(&self, s: &Source) -> R<Arrondi> {
        let lus = self.lire(s)?;
        let suite = lus.iter().position(|l| *l == arrondi(M::Arrondi)).and_then(|i| lus.get(i + 1..)).ok_or_else(|| self.pas_a_sa_place(s))?;
        let n = super::mesures::notion;
        let (unite, vers) = match suite {
            [obtenu, ..] if *obtenu == n("nombre_entier_obtenu") => (Unite::Entier, Some(Vers::LeBas)),
            [Lu::Regle(Regle::DesArrondis(M::A(unite))), haut, ..] if *haut == n("plus_eleve") => (*unite, Some(Vers::LeHaut)),
            _ => unite_et_vers(suite).map(|(unite, vers, _)| (unite, vers)).ok_or_else(|| self.pas_a_sa_place(s))?,
        };
        Ok(Arrondi::a(unite, vers.ok_or_else(|| self.faute(s, "elle ne dit pas vers où s'arrondit ce qu'elle arrondit"))?))
    }

    /// L'ARRONDI QUE CES EXEMPLES MONTRENT : le seul qui donne a chacun ce que le texte ecrit.
    pub(super) fn arrondi_montre<G: Grandeur + PartialEq>(&self, s: &Source, unite: Unite, exemples: &[(G, G)]) -> R<Arrondi> {
        let montre = |vers: &Vers| exemples.iter().all(|(exact, ecrit)| Arrondi::a(unite, *vers).de(*exact) == *ecrit);
        match [Vers::LeBas, Vers::LePlusProche, Vers::LePlusProcheUnDemiPourRien, Vers::LeHaut].into_iter().filter(montre).collect::<Vec<_>>()[..] {
            // Aucun demi dans ses exemples.
            [seul] | [seul @ Vers::LePlusProche, Vers::LePlusProcheUnDemiPourRien] => Ok(Arrondi::a(unite, seul)),
            _ => Err(self.faute(s, "ses exemples ne montrent pas un arrondi, et un seul")),
        }
    }

    fn pas_a_sa_place(&self, s: &Source) -> socle::echec::Echec {
        self.faute(s, "un de ses mots n'est pas à sa place")
    }
}

fn arrondi(m: MotDesArrondis) -> Lu {
    Lu::Regle(Regle::DesArrondis(m))
}

/// A quelle unite, vers ou, et ce qui suit.
fn unite_et_vers(lus: &[Lu]) -> Option<(Unite, Option<Vers>, &[Lu])> {
    let r = |l: &Lu| match l {
        Lu::Regle(Regle::DesArrondis(m)) => Some(*m),
        _ => None,
    };
    let (dite, lus) = match lus {
        [Lu::Nombre(n), d, suite @ ..] if r(d) == Some(M::Decimales) => (Some(Unite::a_tant_de_decimales(*n)?), suite),
        _ => (None, lus),
    };
    let (nommee, lus) = match lus {
        [u, suite @ ..] => match r(u) {
            Some(M::A(u)) => (Some(u), suite),
            _ => (None, lus),
        },
        [] => (None, lus),
    };
    if dite.is_some() && nommee.is_some() && dite != nommee {
        return None;
    }
    let (vers, lus) = match lus {
        [v, suite @ ..] => match r(v) {
            Some(M::Vers(v)) => (Some(v), suite),
            _ => (None, lus),
        },
        [] => (None, lus),
    };
    Some((dite.or(nommee)?, vers, lus))
}

/// Vers ou, quand le texte dit aussi ce que devient un demi, ou ce qui depasse.
fn le_demi(unite: Unite, vers: Option<Vers>, lus: &[Lu]) -> Option<Vers> {
    let est = |l: &Lu, m: MotDesArrondis| *l == arrondi(m);
    let monte = match lus {
        // Au plus proche, un texte dit ce que devient un demi.
        [] => return vers.filter(|v| *v != Vers::LePlusProche),
        // La loi le dit de l'euro ; il vaut de meme pour une autre unite.
        [fraction, u, Lu::Nombre(demi), compte, Lu::Nombre(un)] => est(fraction, M::FractionDe) && matches!(u, Lu::Regle(Regle::DesArrondis(M::A(_)))) && *demi + *demi == Coefficient::UN && est(compte, M::ComptePour) && *un == Coefficient::UN,
        [demi, u, compte, un] => est(demi, M::Demi) && est(u, M::A(unite)) && est(compte, M::ComptePour) && est(un, M::A(unite)),
        [milieu, monte] => est(milieu, M::JusteAuMilieu) && est(monte, M::OnMonte),
        [Lu::Mot(MotDeLaPaie::Remuneration), finit, Lu::Nombre(n), c, exactement, passe, u, dessus] => {
            let demi = est(c, M::A(Unite::Centime)) && Unite::Centime.font(*n + *n, unite);
            demi && est(finit, M::FinitPar) && est(exactement, M::Exactement) && est(passe, M::PasseA) && est(u, M::A(unite)) && est(dessus, M::DuDessus)
        }
        [Lu::Regle(Regle::Nie), compte, fraction, Lu::Effectif, Lu::Regle(Regle::AuDelaDe), decimale] => {
            let coupe = vers.is_none() && est(compte, M::TenuCompte) && est(fraction, M::FractionDe) && unite == Unite::Centieme && est(decimale, M::DeuxiemeDecimale);
            return coupe.then_some(Vers::LeBas);
        }
        _ => false,
    };
    (monte && vers.is_none_or(|v| v == Vers::LePlusProche)).then_some(Vers::LePlusProche)
}
