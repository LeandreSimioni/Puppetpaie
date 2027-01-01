//! LES NETS D'UNE PAIE (7.10) : ce qui se verse, ce qui se declare et ce qui s'impose.

use socle::echec::R;
use socle::grandeurs::{AssietteDuChomage, Brut, CotisationsDeLEmployeur, CotisationsDuSalarie, CoutEmployeur, Montant, NetAvantImpot, NetImposable, NetSocial, SalaireDeBase, SalaireRetabli};

use crate::cotisation::{csg_non_admise_en_deduction, reintegrations, LigneCotisation};
use crate::entrees::{Entrees, Remuneration};

/// Ce que la paie verse et declare.
pub(crate) struct Nets {
    pub a_payer: NetAvantImpot,
    pub social: NetSocial,
    pub imposable: NetImposable,
    pub cout_employeur: CoutEmployeur,
}

/// La somme des lignes de remuneration que `f` retient.
fn somme(e: &Entrees, f: impl Fn(&Remuneration) -> bool) -> Montant {
    e.remuneration.iter().filter(|l| f(l)).fold(Montant::ZERO, |a, l| a + l.montant)
}

/// 7.10 : LES NETS de la paie `e`, de `brut` soumis, ses cotisations `tot_sal` et `tot_pat` par ses `lignes`, `exonere` le
/// net de ses heures en plus.
pub(crate) fn nets(e: &Entrees, lignes: &[LigneCotisation], brut: Brut, tot_sal: CotisationsDuSalarie, tot_pat: CotisationsDeLEmployeur, exonere: Montant) -> R<Nets> {
    let (brut, tot_sal) = (brut.montant(), tot_sal.montant());
    // Ce qui est hors assiette se paie ou se retient quand meme.
    let hors_assiette = somme(e, |l| !l.soumis.vraie());
    let en_nature = somme(e, |l| l.en_nature.vraie());
    let net = brut - tot_sal + hors_assiette - en_nature;
    // La remuneration nette fiscale (S21.G00.50.002) part du brut soumis, deduit les cotisations salariales et
    // reintegre la CSG/CRDS non deductible et la sante patronale (`reintegrations`). Des lignes hors assiette, elle ne
    // prend que celles que le catalogue dit imposables : la norme (2026.1, § 2.3.2, p. 60-61) fait « DEDUIRE les sommes
    // versees a titre de remboursement de frais professionnels » et « AJOUTER les indemnites imposables a l'impot sur
    // le revenu ». Un defraiement, une indemnite exoneree (CGI 80 duodecies) n'y entrent pas ; un acompte non plus : il
    // avance le net du mois, il ne change pas le revenu.
    let hors_assiette_imposable = somme(e, |l| !l.soumis.vraie() && l.imposable.vraie());
    // Le montant net social (S21.G00.58.004, type 03). C. trav. R. 3243-1, 9° bis, qui renvoie au CSS R. 844-1, II
    // (redaction du decret n° 2023-1378, que le decret n° 2026-535 n'a pas touchee) ; page du BOSS « Montant net
    // social » du 01/10/2026, II.A.1 et Q 20, 27 (textes : atelier/reference/sources/montant-net-social/LISEZ-MOI.md). La
    // totalite des sommes versees en contrepartie ou a l'occasion du travail, exonerees ou non, moins les cotisations et
    // contributions sociales du salarie (`tot_sal`, parts salariales de sante et de prevoyance comprises). Le
    // financement patronal des garanties collectives (sante, prevoyance, Fonds sante des intermittents) n'y entre pas :
    // R. 844-1, II, 1° l'excepte. La page du BOSS l'y range (II.A.1, Q 13, 14, 29) sans texte qui l'appuie ; le decret
    // prime (meme LISEZ-MOI, derniere section). Des lignes hors assiette, seules
    // celles qui sont un revenu (indemnites, imposables ou non) ; ni remboursement de frais dans ses limites, ni
    // mouvement de tresorerie (acompte) : la nature de la rubrique le dit, et une nature qui ne le dit pas refuse
    // (`Rubrique::hors_assiette`). Pas de prelevement a la source : un net SOCIAL.
    let hors_assiette_revenu = somme(e, |l| l.revenu_hors_du_brut.vraie());
    // La remuneration nette fiscale reintegre la CSG et la CRDS non deductibles (`reintegrations`) : sans leur ligne, la
    // pile du contrat ne la calcule pas (une couche qui l'a retiree, un bareme qui ne l'a pas). Un salarie domicilie hors
    // de France ne la doit pas (CSS L136-1, `bareme::bareme_non_resident`) : rien a reintegrer.
    let doit_la_csg = e.salarie.domicile == droit::fiche::DomicileFiscal::EnFrance;
    if doit_la_csg && !lignes.iter().any(|l| l.est(&droit::forme_bareme::CSG_CRDS_ND)) {
        return Err(socle::echec::cle(
            alloc::format!(
                socle::du_logiciel!("{} : le barème {} de son contrat n'a pas la ligne de la CSG et de la CRDS non déductibles, que la rémunération nette fiscale (S21.G00.50.002) réintègre. Rien n'est calculé."),
                e.qui,
                e.bareme.annee
            ),
            "rubriques_bulletin.csg_crds_nd",
        ));
    }
    let non_imposable = somme(e, |l| l.csg_sans_abattement.vraie() && !l.imposable.vraie());
    let soumise_non_imposable = somme(e, |l| l.soumis.vraie() && !l.imposable.vraie());
    let imposable = brut - soumise_non_imposable - tot_sal + hors_assiette_imposable + reintegrations(lignes) + csg_non_admise_en_deduction(lignes, non_imposable)? - exonere;
    Ok(Nets {
        a_payer: NetAvantImpot::dit(net),
        social: NetSocial::dit(brut - tot_sal + hors_assiette_revenu),
        imposable: NetImposable::dit(imposable),
        // La gratification d'un stagiaire dans la franchise se paie sans etre au brut soumis.
        cout_employeur: CoutEmployeur::dit(brut + tot_pat.montant() + somme(e, |l| l.gratification.vraie())),
    })
}

/// Ce que le bloc 51 de la DSN declare du salaire.
pub(crate) struct Remunerations51 {
    pub base: SalaireDeBase,
    pub retabli: SalaireRetabli,
    pub chomage: AssietteDuChomage,
}

/// Le 51 de type 002 (« Salaire brut soumis à contributions d'Assurance chômage ») : sous deduction forfaitaire
/// specifique, les frais reintegres y entrent avec le brut (fiche net-entreprises 484, `bases::bases`).
pub(crate) fn remunerations_51(e: &Entrees, brut: Brut, cotise: Montant) -> Remunerations51 {
    let (nat, brut) = (e.nature, brut.montant());
    let soumis_au_chomage = cotise + e.frais_reintegres();
    if nat.remunerations_au_brut() {
        return Remunerations51 { base: SalaireDeBase::dit(brut), retabli: SalaireRetabli::dit(brut), chomage: AssietteDuChomage::dit(soumis_au_chomage) };
    }
    // S21.G00.51.011 = 003, « Salaire rétabli – reconstitué », qui « doit toujours être déclaré pour la période de paie
    // courante dans la DSN mensuelle » (cahier technique 2026.1, bloc S21.G00.51, Type :
    // `atelier/reference/norme-dsn/texte/bloc-S21.G00.51.txt`) : le salaire RECONSTITUE, le brut sans les absences qui
    // l'ont reduit (les rubriques `retabli`). Un mois entierement suspendu declare donc 001 a 0.00 et 003 au salaire du
    // mois.
    let retabli = brut - somme(e, |l| l.retabli.vraie());
    let chomage = soumis_au_chomage - somme(e, |l| l.prime_declaree.vraie() && l.soumis.vraie());
    // Un stagiaire ne cotise pas au chomage : 002 a « 0.00 » (fiche net-entreprises 1332,
    // `atelier/reference/sources/apprentissage-et-stages/net-entreprises-fiche1332-declarer-un-stagiaire-20250322.txt`).
    Remunerations51 {
        base: SalaireDeBase::dit(somme(e, |l| l.salaire_de_base.vraie())),
        retabli: SalaireRetabli::dit(retabli),
        chomage: if nat.stage() { AssietteDuChomage::ZERO } else { AssietteDuChomage::dit(chomage) },
    }
}
