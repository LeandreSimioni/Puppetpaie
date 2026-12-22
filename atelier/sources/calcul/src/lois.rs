//! LES LOIS D'UNE PAIE : ce qui est vrai de toute paie, quels que soient son contrat, son salaire et son bareme. Elles se
//! verifient sur la paie finie, ses montants, ses lignes et ses bases, qu'elles recroisent ; elles prennent au calcul ce
//! qui dit les choses (quelle ligne cotise, `entrees::brut` ; quelle assiette a une rubrique, `assiette_de_la_ligne` ; ce
//! que l'impot reintegre, `reintegrations`), et une faute la ne se voit pas ici. Une loi fausse est une faute du calcul ; elle se dit sur cette paie, ne ferme rien, et
//! previent l'editeur (`engagement::lois`, `routes::repondre`).
//!
//! UNE LOI NE SE CHANGE PAS POUR FAIRE PASSER UN CODE : c'est le code qui a tort. Une loi se change, s'ajoute ou se retire
//! avec l'accord de Leandre.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use droit::assiette::Assiette;
use droit::forme_bareme::{IdDeCotisation, Pile};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Montant};
use socle::texte::euros;

use crate::cotisation::{reintegrations, BaseDeCotisation, LigneCotisation, ALLEGEMENTS};
use crate::cotisations::assiette_de_la_ligne;
use crate::deduction::DeductionForfaitaire;
use crate::entrees::{brut, Remuneration};
use crate::garanties::garanties_collectives;

/// UNE LOI D'UNE PAIE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loi {
    /// Le brut est la somme des lignes qui cotisent.
    Brut,
    /// Chaque cotisation est sa base multipliee par son taux, a l'arrondi pres (`ARRONDI_PAR_RUBRIQUE`).
    Cotisations,
    /// La base de chaque cotisation est celle que la DSN declare (`Chiffres::bases`).
    Bases,
    /// Les totaux, du salarie et de l'employeur, sont la somme des lignes.
    Totaux,
    /// Les reductions du salarie, et celles de l'employeur, ne depassent pas ce qu'il cotise.
    Reductions,
    /// Le net a payer est le brut, moins les retenues, plus ce qui se paie sans cotiser, moins ce qui est recu en nature.
    Net,
    /// Le net imposable est le brut, moins les retenues, plus ce qui s'impose sans cotiser et ce que l'impot ne deduit
    /// pas, moins ce qui en est exonere.
    NetImposable,
}

impl Loi {
    pub const TOUTES: [Loi; 7] = [Loi::Brut, Loi::Cotisations, Loi::Bases, Loi::Totaux, Loi::Reductions, Loi::Net, Loi::NetImposable];

    /// CE QU'ELLE DIT, dans la phrase qui dit la paie verifiee.
    pub fn dite(self) -> &'static str {
        match self {
            Loi::Brut => "le brut est la somme de ce qui cotise",
            Loi::Cotisations => "chaque cotisation est sa base multipliée par son taux",
            Loi::Bases => "les bases déclarées sont celles du bulletin",
            Loi::Totaux => "les totaux sont la somme des lignes",
            Loi::Reductions => "les réductions ne dépassent pas les cotisations",
            Loi::Net => "le brut moins les retenues donne le net",
            Loi::NetImposable => "le net imposable se retrouve depuis le brut",
        }
    }
}

/// LE BAREME SUR LEQUEL LES LIGNES D'UNE PAIE SE JUGENT.
#[derive(Clone, Copy)]
pub enum BaremeJuge<'a> {
    /// Celui de son calcul.
    DuCalcul(&'a Pile),
    /// Celui de son mois tel que le logiciel le livre aujourd'hui, pour une paie qu'on relit : une mise a jour a pu changer
    /// l'assiette d'une rubrique depuis, et la base de la ligne se cherche parmi toutes celles que la paie declare.
    DAujourdhui(&'a Pile),
}

/// UNE LOI QU'UNE PAIE NE RESPECTE PAS, la cotisation ou elle se casse (aucune : une somme de la paie), et ce qui l'a
/// montre : ce que la paie porte et ce que la loi attend.
#[derive(Debug, Clone, PartialEq)]
pub struct LoiFausse {
    pub loi: Loi,
    pub cotisation: Option<IdDeCotisation>,
    pub constat: String,
}

/// UNE PAIE FINIE, telle que ses lois la lisent : celle qui vient de se calculer, ou celle qu'on relit.
pub struct PaieFinie<'a> {
    pub remuneration: &'a [Remuneration],
    pub lignes: &'a [LigneCotisation],
    pub bases: &'a BTreeMap<Assiette, BaseDeCotisation>,
    pub deduction_forfaitaire: Option<&'a DeductionForfaitaire>,
    pub brut: Montant,
    pub total_sal: Montant,
    pub total_pat: Montant,
    pub net_a_payer: Montant,
    pub net_imposable: Montant,
}

/// Ce que l'arrondi peut ecarter, en euros, une cotisation de sa base multipliee par son taux, par rubrique de salaire : la part de
/// chaque rubrique s'arrondit au centime, et chacun des composants d'un taux avec elle (`cotisations::cotisations`).
const ARRONDI_PAR_RUBRIQUE: Coefficient = Coefficient::centiemes(5);

/// LES LOIS QUE LA PAIE `p` NE RESPECTE PAS ; aucune : elle est verifiee. `bareme` : celui de ses
/// lignes ; `None` pour la paie d'un mois decoupe, somme de ses periodes, qui se verifient chacune sur le sien.
pub fn fausses(p: &PaieFinie, bareme: Option<BaremeJuge>) -> R<Vec<LoiFausse>> {
    let mut out = Vec::new();
    let mut egal = |loi: Loi, quoi: &str, porte: Montant, attendu: Montant| {
        if porte != attendu {
            out.push(LoiFausse { loi, cotisation: None, constat: format!("{} : {} au lieu de {}", quoi, euros(porte), euros(attendu)) });
        }
    };
    let payees = |f: &dyn Fn(&Remuneration) -> bool| p.remuneration.iter().filter(|l| f(l)).fold(Montant::ZERO, |a, l| a + l.montant);
    let en_euros = |a: Assiette| p.bases.get(&a).map(|b| b.en_euros(a)).transpose().map(|m| m.into_iter().sum::<Montant>());

    egal(Loi::Brut, "le brut", p.brut, brut(p.remuneration));
    egal(Loi::Totaux, "les retenues du salarié", p.total_sal, p.lignes.iter().map(|l| l.montant_sal).sum());
    egal(Loi::Totaux, "les cotisations de l'employeur", p.total_pat, p.lignes.iter().map(|l| l.montant_pat).sum());
    egal(Loi::Net, "le net à payer", p.net_a_payer, p.brut - p.total_sal + payees(&|l| !l.soumis) - payees(&|l| l.en_nature));
    let exonere = en_euros(Assiette::HeuresEnPlusExonere)? + en_euros(Assiette::ApprentiNonImposable)?;
    let imposable = p.brut - p.total_sal + payees(&|l| !l.soumis && l.imposable) + reintegrations(p.lignes) - exonere;
    egal(Loi::NetImposable, "le net imposable", p.net_imposable, imposable);

    let allegement = |l: &&LigneCotisation| ALLEGEMENTS.contains(&l.id);
    for (qui, part) in [("du salarié", (|l| l.montant_sal) as fn(&LigneCotisation) -> Montant), ("de l'employeur", |l| l.montant_pat)] {
        let reduit = -p.lignes.iter().filter(allegement).map(part).sum::<Montant>();
        let du: Montant = p.lignes.iter().filter(|l| !allegement(l)).map(part).filter(|m| *m > Montant::ZERO).sum();
        if reduit > du {
            out.push(LoiFausse { loi: Loi::Reductions, cotisation: None, constat: format!("les réductions {} : {} pour {} de cotisations", qui, euros(reduit), euros(du)) });
        }
    }

    let (bareme, relue) = match bareme {
        None => return Ok(out),
        Some(BaremeJuge::DuCalcul(b)) => (b, false),
        Some(BaremeJuge::DAujourdhui(b)) => (b, true),
    };
    let rubriques = p.remuneration.iter().filter(|l| l.soumis).count() + 1;
    let arrondi = Montant::euros(1).fois(rubriques) * ARRONDI_PAR_RUBRIQUE;
    let garanties = garanties_collectives(bareme);
    for l in p.lignes.iter().filter(|l| !allegement(l)) {
        let Some(r) = bareme.rubrique(&l.id) else { continue };
        let assiette = assiette_de_la_ligne(r, p.deduction_forfaitaire, |a| p.bases.contains_key(&a))?;
        let base = l.base.en_euros(assiette)?;
        // Une garantie collective se declare sur la base de sa propre ligne (`dsn::composants_79`), prise avant que la paie
        // reintegre ce qui depasse la limite de la prevoyance (`garanties`) : elle n'en a pas d'autre.
        let une_des_siennes = || relue && p.bases.iter().any(|(a, b)| b.en_euros(*a).is_ok_and(|b| b == base));
        let declaree = if garanties.contains(&l.id) || une_des_siennes() { Some(base) } else { p.bases.get(&assiette).map(|b| b.en_euros(assiette)).transpose()? };
        match declaree {
            Some(declaree) if declaree == base => {}
            declaree => out.push(LoiFausse {
                loi: Loi::Bases,
                cotisation: Some(l.id.clone()),
                constat: format!("{} : une base de {}, et {} déclarés", l.libelle, euros(base), euros(declaree.into_iter().sum::<Montant>())),
            }),
        }
        for (taux, montant) in [(l.taux_sal, l.montant_sal), (l.taux_pat, l.montant_pat)] {
            let Some(taux) = taux else { continue };
            let attendu = base.fois_taux(taux);
            let ecart = montant - attendu;
            if ecart.max(-ecart) > arrondi {
                out.push(LoiFausse {
                    loi: Loi::Cotisations,
                    cotisation: Some(l.id.clone()),
                    constat: format!("{} : {} pour {} à {} %", l.libelle, euros(montant), euros(base), socle::texte::taux_au_millieme(taux)),
                });
            }
        }
    }
    Ok(out)
}
