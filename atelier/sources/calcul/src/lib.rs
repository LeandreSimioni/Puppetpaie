//! LE CALCUL D'UNE PAIE. Il recoit ses variables typees (`Entrees`) et rend ses chiffres (`Chiffres`), etape par etape, dans
//! l'ordre du paragraphe 7 (`calculer`). Il n'ouvre rien : la crate est sans la bibliotheque du systeme (`no_std`), et ne
//! prend que `socle` et `droit`, qui n'ont ni disque ni reseau. Un fichier qu'on voudrait lire ici ne compile pas.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use socle::grandeurs::SorteDHeures as _;
use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use droit::assiette::Assiette;
use droit::forme_bareme::Rubrique;
use droit::plafond::Regularisees;
use droit::reduction::ReductionGenerale;
use socle::echec::{refus_avec, Echec, Lieu, R};
use socle::grandeurs::{AssietteDeLaCsg, AssietteDuChomage, Brut, CotisationsDeLEmployeur, CotisationsDuSalarie, CoutEmployeur, Heures, HeuresDAbsence, HeuresRemunerees, HeuresTravaillees, Montant, NetAvantImpot, NetImposable, NetSocial, SalaireDeBase, SalaireRetabli, Smic, Taux};

pub mod apprenti;
pub mod assiettes;
mod bases;
pub mod cotisation;
pub mod cotisations;
pub mod cout_vise;
pub mod deduction;
pub mod entrees;
pub mod garanties;
pub mod heures_en_plus;
mod net;
mod plafonds;
pub mod reduction;
mod remplacement;
mod rupture;

use assiettes::Assiettes;
use cotisation::{BaseDeCotisation, LigneCotisation};
use deduction::DeductionForfaitaire;
use entrees::Entrees;

/// LES CHIFFRES D'UNE PAIE, tels que son calcul les rend.
pub struct Chiffres {
    pub brut: Brut,
    pub base_csg: AssietteDeLaCsg,
    /// Le SMIC de ses heures, que la DSN retient.
    pub smic_des_heures: Smic,
    pub part_abattue_csg: Montant,
    pub heures: HeuresRemunerees,
    pub heures_absence: HeuresDAbsence,
    pub heures_travaillees: HeuresTravaillees,
    /// Les heures du SMIC de reference de la reduction generale : celles de la paie, ou, quand une absence retire du salaire,
    /// ce que le rapport des remunerations en laisse (`reduction::smic_d_une_absence`). La reduction d'un mois decoupe se
    /// fait sur leur somme (`engagement::periodes::assembler`).
    pub heures_de_la_reduction: HeuresRemunerees,
    pub bases: BTreeMap<Assiette, BaseDeCotisation>,
    pub lignes: Vec<LigneCotisation>,
    pub total_pat: CotisationsDeLEmployeur,
    pub total_sal: CotisationsDuSalarie,
    pub net_a_payer: NetAvantImpot,
    pub net_social: NetSocial,
    pub net_imposable: NetImposable,
    pub cout_employeur: CoutEmployeur,
    pub reduction_generale: Option<ReductionGenerale>,
    pub deduction_forfaitaire: Option<DeductionForfaitaire>,
    pub salaire_de_base: SalaireDeBase,
    pub salaire_retabli: SalaireRetabli,
    pub assiette_chomage: AssietteDuChomage,
    pub prevoyance_reintegree: Montant,
    /// Ce que la deduction forfaitaire specifique a a dire de cette paie, puis ce qu'en disent ses heures en plus.
    pub avis_de_la_deduction: Vec<droit::avis::Avis>,
    pub avis_des_heures: Vec<droit::avis::Avis>,
}

/// LE CALCUL D'UNE PAIE, etape par etape.
pub fn calculer(e: &Entrees) -> R<Chiffres> {
    // 7.2 : le brut, et ses tranches sous le plafond de la securite sociale. La CSG d'un apprenti ne porte que sur ce qui
    // depasse le plafond de son exoneration, apres le meme abattement : c'est ce brut-la que l'abattement compte, dans la
    // paie comme sur l'annee ; la part de l'employeur aux garanties collectives y entre entiere si le brut le depasse, et pas
    // du tout sinon (BOSS, exoneration contrat d'apprentissage, § 110 et sa derniere remarque : « dépend de
    // l'assujettissement de la rémunération de l'apprenti »).
    let brut = e.brut();
    let qui_s_abat = match &e.apprenti {
        Some(a) => a.exoneration.soumis_a_la_csg(brut),
        None => e.qui_s_abat(),
    };
    let plafonnees = plafonds::plafonnees(e, brut.montant(), qui_s_abat)?;
    let journalier = plafonds::Journalier::de(e)?;

    let regularisees: Regularisees = plafonnees.regularisees;
    let garanties = garanties::garanties(e, brut, &regularisees, &journalier)?;
    let assiettes = Assiettes::de(e, brut, qui_s_abat, regularisees.abattue_csg, garanties.contributions)?;
    // Une indemnite de rupture au-dela du du y entre, meme sans cotiser (CSS L. 136-1-1, III, 5°, a).
    let au_dela_du_du = AssietteDeLaCsg::dit(e.remuneration.iter().filter(|l| !l.soumis.vraie() && l.csg_sans_abattement.vraie()).fold(Montant::ZERO, |a, l| a + l.montant));
    let base_csg = assiettes.csg + au_dela_du_du;

    let faites = e.heures();
    let heures = e.heures_du_smic();
    let smic_des_heures = (heures.en_heures() * e.smic).au_centime();
    let assiette_minimale = (Heures::ZERO.max(e.heures_hors_cachets()) * e.smic).au_centime();

    let mut abattue = deduction::abattre(e, brut, assiette_minimale.montant())?;
    let reintegree = assiettes::reintegrer_la_prevoyance(e, &assiettes, &mut abattue, plafonnees, garanties.contributions)?;
    let retraite = assiettes::retraite(e, reintegree.cotise, abattue.as_ref())?;
    let apres_deduction = abattue.as_ref().map(|a| a.assiette);

    // 7.6 et 7.7 : les bases, puis les cotisations.
    let mut bases = bases::bases(e, &assiettes, base_csg, &reintegree, retraite.as_ref(), apres_deduction, &journalier)?;
    let mut c = cotisations::cotisations(e, &bases, garanties.lignes, reintegree.cotise, abattue.as_ref().map(|a| &a.deduction))?;
    // La paie ne porte l'assiette du forfait social que si elle en porte la ligne : c'est la seule decision, et la DSN
    // declare la base 05 et la cotisation 071 si et seulement si la paie porte cette assiette (`dsn::cotisations`). Une
    // assiette nulle ne se declare pas, comme un CTP d'une population qui n'a rien (`dsn::lignes_bordereau`).
    if !c.lignes.iter().any(|l| l.est(&droit::forme_bareme::FORFAIT_SOCIAL)) {
        bases.remove(&Assiette::ForfaitSocial);
    }

    // 7.9 : ce qui allege les cotisations calculees : la reduction generale, l'exoneration d'un apprenti, les heures en plus.
    let (reduction_generale, heures_de_la_reduction) = reduction::reduire(e, &mut bases, &mut c, brut, reintegree.cotise, apres_deduction)?;
    if let Some(a) = &e.apprenti {
        let (exonere, ligne) = apprenti::exonere_de_la_paie(&a.exoneration, &c.lignes)?;
        if let Some(l) = ligne {
            c.salariales += CotisationsDuSalarie::dit(l.montant_sal);
            c.lignes.push(l);
        }
        bases.insert(Assiette::ApprentiExonere, exonere);
        // Sous onze salaries, sa remuneration n'est soumise ni a la taxe d'apprentissage (C. trav. L. 6241-1-1, I) ni a la taxe
        // sur les salaires (BOSS, exoneration contrat d'apprentissage, § 110, remarque).
        if a.moins_de_onze.vraie() {
            bases.insert(Assiette::ApprentiSansTaxes, brut.montant());
        }
    }
    let suites = e.heures_en_plus.as_ref().map(|h| heures_en_plus::apres_les_cotisations(e, h, &c.lignes, &assiettes, c.patronales.montant())).transpose()?;
    let mut exonere = Montant::ZERO;
    let mut avis_des_heures = Vec::new();
    // Le nombre des heures en plus se range dans la grandeur que son assiette compte.
    let mut heures_en_plus = None;
    if let Some(h) = suites {
        c.lignes.extend(h.lignes);
        c.salariales -= CotisationsDuSalarie::dit(h.reduction);
        c.patronales -= CotisationsDeLEmployeur::dit(h.deduction);
        exonere = h.exonere;
        bases.insert(Assiette::HeuresEnPlus, h.remuneration);
        bases.insert(Assiette::HeuresEnPlusExonere, h.exonere);
        bases.insert(Assiette::CsgDesHeuresExonerees, h.csg_exoneree);
        heures_en_plus = Some(h.heures);
        avis_des_heures = h.avis;
    }
    // Les indemnites journalieres que la compagnie subrogee reverse (`maintien::lignes`) : le montant net social les
    // compte, la DSN les dit en S21.G00.58 de type 10, et le prelevement a la source les prend pour assiette, a cote du
    // net imposable (`etats::prelevement`).
    for (l, assiette_pas) in e.remuneration.iter().filter_map(|l| l.ij_subrogees.map(|a| (l, a))) {
        *bases.entry(Assiette::IjSubrogeesNettes).or_insert(Montant::ZERO) += l.montant;
        *bases.entry(Assiette::IjSubrogeesAssiettePas).or_insert(Montant::ZERO) += assiette_pas;
    }

    // La CSG et la CRDS de l'indemnite d'activite partielle, une fois connu ce que le salaire laisse.
    if let Some(d) = remplacement::csg_du_remplacement(e, brut, c.salariales)? {
        c.salariales += d.lignes.iter().map(|l| CotisationsDuSalarie::dit(l.montant_sal)).sum();
        bases.extend(remplacement::assiettes(&d));
        c.lignes.extend(d.lignes);
    }

    // La contribution de l'employeur sur l'indemnite d'une rupture conventionnelle ou d'une mise a la retraite.
    if let Some((ligne, assiette)) = rupture::contribution(e)? {
        c.patronales += CotisationsDeLEmployeur::dit(ligne.montant_pat);
        bases.insert(Assiette::ContributionDeRupture, assiette);
        c.lignes.push(ligne);
    }

    // 7.10 : les nets.
    let nets = net::nets(e, &c.lignes, brut, c.salariales, c.patronales, exonere)?;
    let mut net_imposable = nets.imposable;
    if let Some(reste) = &e.reste_non_imposable {
        let part = if net_imposable <= NetImposable::ZERO { Montant::ZERO } else { net_imposable.montant().min(reste.clone()?) };
        net_imposable -= NetImposable::dit(part);
        bases.insert(Assiette::ApprentiNonImposable, part);
    }
    let r51 = net::remunerations_51(e, brut, reintegree.cotise);
    let (deduction_forfaitaire, avis_de_la_deduction) = match abattue {
        Some(a) => (Some(a.deduction), a.avis),
        None => (None, Vec::new()),
    };
    Ok(Chiffres {
        brut,
        base_csg,
        smic_des_heures,
        part_abattue_csg: assiettes.abattue,
        heures,
        heures_absence: HeuresDAbsence::dites(-e.remuneration.iter().filter(|l| l.heures_annexes < Heures::ZERO).fold(Heures::ZERO, |a, l| a + l.heures_annexes)),
        heures_travaillees: HeuresTravaillees::ZERO.max(faites),
        heures_de_la_reduction,
        bases: bases
            .into_iter()
            .map(|(a, m)| (a, BaseDeCotisation::Montant(m)))
            .chain(heures_en_plus.map(|h| (Assiette::HeuresEnPlusHeures, BaseDeCotisation::Heures(h))))
            .map(|(a, v)| Ok((a, BaseDeCotisation::calculee(a, v)?)))
            .collect::<R<_>>()?,
        lignes: c.lignes,
        total_pat: c.patronales,
        total_sal: c.salariales,
        net_a_payer: nets.a_payer,
        net_social: nets.social,
        net_imposable,
        cout_employeur: nets.cout_employeur,
        reduction_generale,
        deduction_forfaitaire,
        salaire_de_base: r51.base,
        salaire_retabli: r51.retabli,
        assiette_chomage: r51.chomage,
        prevoyance_reintegree: reintegree.montant,
        avis_de_la_deduction,
        avis_des_heures,
    })
}

/// L'assiette d'une rubrique : le calcul ne cotise pas sur une assiette que la rubrique ne dit pas.
fn base_de(r: &Rubrique) -> R<Assiette> {
    r.base.ok_or_else(|| socle::fichiers::absent("base"))
}

/// Le taux patronal d'une rubrique, si elle en dit un (0 % est un taux).
fn part_patronale(r: &Rubrique) -> Option<Taux> {
    r.taux_pat.as_ref().map(|t| t.taux())
}

/// UN REFUS DU CALCUL QUI PORTE A PART le champ a dire, quand il y en a un, et le detail, pour le developpeur.
#[track_caller]
pub fn refus_detaille(phrase: impl Into<String>, cle: Option<&str>, detail: String) -> Echec {
    refus_avec(phrase, Lieu { cle: cle.map(ToString::to_string), detail: Some(detail), ..Lieu::default() })
}
