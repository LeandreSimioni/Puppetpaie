//! LES BASES D'UNE PAIE (7.6) : chaque assiette globale, dont les cotisations, la DSN et le bulletin partent.

use alloc::collections::BTreeMap;
use droit::assiette::Assiette;
use droit::plafond::Regularisees;
use socle::echec::{refus, R};
use socle::grandeurs::Montant;

use crate::assiettes::{Reintegree, Rubriques};
use crate::entrees::Entrees;
use crate::plafonds::{plafonnees, Journalier};

/// Les bases en euros d'une paie, par assiette.
pub(crate) type Bases = BTreeMap<Assiette, Montant>;

/// LES BASES de la paie `e`.
pub(crate) fn bases(e: &Entrees, rubriques: &Rubriques, base_csg: Montant, r: &Reintegree, retraite: Option<&Regularisees>, brut_abattu: Option<Montant>, journalier: &Journalier) -> R<Bases> {
    let (nat, bar) = (e.nature, e.bareme);
    let (brut, brut_csg, cotise, plafond_urssaf) = (rubriques.brut, rubriques.brut_csg, r.cotise, e.plafond_urssaf);
    let regularisees = r.plafonnees.regularisees;
    let (plafond_journalier, maj115, zero) = (bar.plafond_journalier, bar.majoration_conges_115, Montant::ZERO);
    // L'assiette du chomage : le brut, et les frais que la deduction forfaitaire specifique reintegre, l'assiette de
    // securite sociale avant l'abattement (annexes VIII et X du 15/11/2024, art. 49 : les remunerations << entrant dans
    // l'assiette des cotisations de securite sociale >>, << prises en compte avant application de l'abattement >>,
    // atelier/reference/sources/plafond-intermittents/unedic-annexe8-convention-20241115.txt, l. 1196-1202 ; fiche
    // net-entreprises 484, l'exemple d'un intermittent : << 4500 + 500 = 5000 >> au 51 de type 002,
    // atelier/reference/sources/net-entreprises-base-connaissances/), dans la limite de ses plafonds.
    // La prevoyance reintegree y entre aussi, partie de cette assiette (7.5 quater).
    let brut_chomage = droit::plafond::chomage(cotise + e.frais_reintegres(), plafond_urssaf, &bar.tranches_du_plafond);
    let mut bases = Bases::new();
    // La base de calcul des cotisations sur le brut : la prevoyance reintegree comprise (7.5 quater).
    bases.insert(Assiette::Brut, cotise);
    bases.insert(Assiette::BrutCs, rubriques.somme(|b| b.brut_cs));
    bases.insert(Assiette::Csg, base_csg);
    bases.insert(Assiette::BrutX115, rubriques.somme(|b| b.x115));
    bases.insert(Assiette::BrutX110, rubriques.somme(|b| b.x110));
    // L'assiette du forfait social, quand la compagnie le doit (`Pile::forfait_social_est_du` : son effectif atteint le
    // seuil) : les contributions de l'employeur aux garanties collectives de la paie (7.3), au centime, si elles vont a la
    // CSG. Le
    // forfait social ne porte que sur ce qui est assujetti a la CSG (`fiche::DomicileFiscal::assujetti_a_la_csg`) : la
    // paie d'un salarie domicilie hors de France a une assiette nulle, sa ligne tombe, et la base avec elle (apres 7.7). La
    // part reintegree dans l'assiette des cotisations n'y est pas (7.5 quater, BOSS § 110) ; INFERENCE, ecrite comme telle :
    // l'assiette ne descend pas sous zero quand la paie reintegre plus que ses propres contributions.
    if bar.forfait_social_est_du()? {
        let assiette = match e.salarie.domicile.assujetti_a_la_csg() {
            true => Montant::ZERO.max(r.contribue - r.montant),
            false => Montant::ZERO,
        };
        bases.insert(Assiette::ForfaitSocial, assiette);
    }
    // Les tranches journalieres d'un intermittent (Audiens, Parametres : « le plafond applicable est le plafond journalier »).
    if let Some(pj) = plafond_journalier.filter(|_| !nat.mensuelle()) {
        let t1 = journalier.t1(pj);
        bases.insert(Assiette::T1Journaliere, brut.min(t1));
        // La tranche B de la prevoyance, de un a quatre plafonds (« Tranche du salaire brut comprise entre 1 et 4 PMSS »,
        // specification FPOC 1.4.0, `atelier/reference/sources/fpoc-format/fpoc-specification-r1.4.0-20260721.txt`
        // l. 321-322 ; la CCNEAC, titre XII.2, « l'equivalent de 4 plafonds » : `tranches_du_plafond.t2_conventionnelle`),
        // sur le plafond journalier de tout intermittent (Parametres Audiens 2026, p. 1 : « le plafond applicable est le
        // plafond journalier - dans la limite du plafond mensuel »). Thalie Sante la prend pour tous (fiche Audiens 139,
        // `<TBPrev>`), la tranche B d'un cadre technicien de la CCNEAC aussi (XII.2.2.2).
        bases.insert(Assiette::T2PrevoyanceJournaliere, zero.max(brut.min(journalier.jusqu_a(pj, Some(bar.tranches_du_plafond.t2_conventionnelle), |d| d.t1_et_tranche_b)) - t1));
    }
    // Les tranches d'un cadre intermittent, au-dela de la T1 (`bareme_cadre`).
    if let Some(pj) = plafond_journalier.filter(|_| !nat.mensuelle() && e.salarie.cadre) {
        let t1 = journalier.t1(pj);
        // Les memes bornes que celles d'un permanent, en nombre de plafonds (`tranches_du_plafond`, leurs textes) : la
        // tranche 2 jusqu'a huit (ANI Agirc-Arrco, art. 32), l'Apec dans la limite de quatre (Audiens, Parametres).
        let huit = journalier.jusqu_a(pj, Some(bar.tranches_du_plafond.t2), |d| d.t1_et_t2);
        let quatre_apec = journalier.jusqu_a(pj, Some(bar.tranches_du_plafond.apec), |d| d.apec);
        bases.insert(Assiette::T2Journaliere, zero.max(brut.min(huit) - t1));
        // L'Apec, sur le brut dans la limite de quatre plafonds : en tout, et au-dela de la T1.
        bases.insert(Assiette::Apec, brut.min(quatre_apec));
        bases.insert(Assiette::ApecT2Journaliere, zero.max(brut.min(quatre_apec) - t1));
        // La CET, due quand le brut depasse la T1, sur T1 + T2 : huit plafonds au plus (Agirc-Arrco, « jusqu'a 8 PSS »).
        bases.insert(Assiette::Cet, if brut > t1 { brut.min(huit) } else { zero });
    }
    // La majoration de 11,5 % (CSS L. 243-1-3, D. 243-0-2) s'applique a l'assiette plafonnee : quand le plafond la limite,
    // c'est elle qu'elle majore (lettre circulaire Acoss 2013-019, annexe 1, R2, et sa « Regularisation progressive » :
    // l'assiette plafonnee regularisee, puis x 11,5 % ; atelier/reference/sources/majoration-caisses-conges/LISEZ-MOI.md) ;
    // sinon, le brut majore tel qu'il est.
    let majoree = |t1: Montant, remuneration: Montant, x115: Montant| if t1 == remuneration { x115 } else { (t1 * maj115).au_centime() };
    if nat.mensuelle() {
        // `pss_periode` : l'assiette du forfait de sante (rubrique `mutuelle`, base 18 du bloc 79), le plafond de la
        // periode sans la correction du temps partiel (`plafond_de_la_sante`). Les tranches (`t1_mensuelle`...) suivent,
        // elles, le plafond corrige, regularisees sur l'annee (`regularisees`).
        bases.insert(Assiette::PssPeriode, e.plafond_sante.ok_or_else(|| refus(socle::du_logiciel!("Le plafond de la santé d'un contrat payé au mois manque.")))?);
        bases.insert(Assiette::T1Mensuelle, regularisees.t1);
        // Le FNAL plafonne d'un permanent declare a la caisse (CDD de moins de douze mois d'un
        // artiste) : seul le montant plafonne se majore (lettre circulaire Acoss 2013-019, annexe 1, R2), comme
        // `brut_x115_plafonne` d'un intermittent. Sans majoration (1,0), c'est la tranche 1.
        bases.insert(Assiette::T1MensuelleX115, majoree(regularisees.t1, cotise, bases[&Assiette::BrutX115]));
        bases.insert(Assiette::T2Mensuelle, regularisees.t2);
        // Quatre plafonds de la periode : le chomage et l'AGS d'un permanent, et l'Apec d'un cadre dans sa propre limite
        // (`AssiettesPlafonnees::apec`, Audiens : « 4 fois le plafond de la Securite sociale »). Les contributions
        // d'assurance chomage « sont assises sur les remunerations brutes dans la limite d'un plafond » (C. trav.
        // L. 5422-9), « fixe a quatre fois le plafond mentionne a l'article L. 241-3 du code de la securite sociale »
        // (reglement general annexe a la convention du 15/11/2024, art. 49, al. 2) ; l'AGS suit la meme assiette
        // (L. 3253-18). Le plafond est celui de la periode de paie, reduit au prorata des jours d'emploi quand le contrat
        // ne couvre pas le mois (CSS R. 242-2, al. 3), sans regularisation (`droit::plafond::chomage`, le multiple
        // lu au bareme : `tranches_du_plafond`). Textes : atelier/reference/sources/chomage-permanents/.
        bases.insert(Assiette::ApecMensuelle, r.plafonnees.apec);
        bases.insert(Assiette::BrutChomage, brut_chomage);
        bases.insert(Assiette::T2Conventionnelle, regularisees.t2_conventionnelle);
        // La CET d'un permanent, cadre ou non : due au-dela de la T1, sur le brut dans la limite de la T2
        // (`tranches_du_plafond.t2` ; ANI Agirc-Arrco, art. 32 et 37 : « Pour les participants dont la remuneration
        // excede le plafond » ; Audiens, « dans la limite de la T1 + T2 »), regularisee comme le dit l'exemple 2 d'Audiens
        // (`droit::plafond::Regularisees`).
        bases.insert(Assiette::CetMensuelle, regularisees.cet);
        bases.insert(Assiette::T1T2Mensuelle, regularisees.t1_t2);
    } else {
        // Le plafond d'un intermittent : celui que le bas du bulletin imprime (`plafond_de_l_engagement`), et la seule
        // source. Textes : atelier/reference/sources/plafond-intermittents/LISEZ-MOI.md. La vieillesse plafonnee et le
        // FNAL s'assoient « dans la limite » du plafond de L. 241-3 CSS ; le chomage des annexes VIII et X « dans la
        // limite d'un plafond fixe a quatre fois le plafond mentionne a l'article L. 241-3 » (annexes VIII et X du
        // 15/11/2024, art. 49). Sous le plafond, rien ne bouge : les bases sont le brut, et le brut majore tel qu'il
        // etait.
        // Sous deduction forfaitaire specifique, la tranche 1 de la securite sociale se regularise sur le brut abattu
        // (`brut_plafonne_dfs`, plus bas : la vieillesse plafonnee, le FNAL, la base 02, `dsn::cle_abattue`). La forme
        // non abattue reste lue par ce que la deduction n'abat pas : la contribution conventionnelle de la 3090 (`ccn`,
        // CASC-SVP, « dans la limite de la tranche A », hors de `rubriques_abattues`). Elle est alors celle de la paie
        // seule : le cumul de l'annee ne garde la tranche 1 que sur la base de calcul des cotisations, abattue
        // (`droit::plafond::AnneeAnterieure`), et la tranche A d'un brut non abattu regularisee n'a pas de cumul.
        let t1 = if brut_abattu.is_some() { brut.min(plafond_urssaf) } else { regularisees.t1 };
        bases.insert(Assiette::BrutPlafonne, t1);
        bases.insert(Assiette::BrutX115Plafonne, majoree(t1, cotise, bases[&Assiette::BrutX115]));
        bases.insert(Assiette::BrutChomage, brut_chomage);
        // Les tranches de l'annee de sa retraite complementaire (7.5 ter) : la tranche 1 de la paie, sa tranche 2 et sa CET.
        if let Some(t) = retraite {
            bases.insert(Assiette::T1Annuelle, t.t1);
            bases.insert(Assiette::T2Annuelle, t.t2);
            bases.insert(Assiette::CetAnnuelle, t.cet);
        }
    }
    if let Some(s) = brut_abattu {
        bases.insert(Assiette::BrutDfs, s);
        let x115 = rubriques.somme_dite(|b| b.x115_dfs);
        bases.insert(Assiette::BrutX115Dfs, x115);
        bases.insert(Assiette::BrutX110Dfs, rubriques.somme_dite(|b| b.x110_dfs));
        if !nat.mensuelle() {
            // Le plafond limite l'assiette abattue : la vieillesse plafonnee et la base 02 sur le brut abattu dans la
            // limite du plafond, regularise sur l'annee quand la paie se regularise, le brut abattu etant la base de
            // calcul des cotisations qu'elle compte (BOSS, assiette generale, § 1220 ;
            // `droit::plafond::RemunerationsRegularisees`).
            let t1 = plafonnees(e, s, brut_csg).regularisees.t1;
            bases.insert(Assiette::BrutPlafonneDfs, t1);
            bases.insert(Assiette::BrutX115PlafonneDfs, majoree(t1, s, x115));
        }
    }
    Ok(bases)
}
