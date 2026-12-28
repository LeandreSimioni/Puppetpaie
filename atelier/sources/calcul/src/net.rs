//! LES NETS D'UNE PAIE (7.10) : ce qui se verse, ce qui se declare et ce qui s'impose.

use socle::echec::R;
use socle::grandeurs::Montant;

use crate::cotisation::{csg_non_admise_en_deduction, reintegrations, LigneCotisation};
use crate::entrees::{Entrees, Remuneration};

/// Ce que la paie verse et declare.
pub(crate) struct Nets {
    pub a_payer: Montant,
    pub social: Montant,
    pub imposable: Montant,
    pub cout_employeur: Montant,
}

/// La somme des lignes de remuneration que `f` retient.
fn somme(e: &Entrees, f: impl Fn(&Remuneration) -> bool) -> Montant {
    e.remuneration.iter().filter(|l| f(l)).fold(Montant::ZERO, |a, l| a + l.montant)
}

/// 7.10 : LES NETS de la paie `e`, de `brut` soumis, ses cotisations `tot_sal` et `tot_pat` par ses `lignes`, `exonere` le
/// net de ses heures en plus.
pub(crate) fn nets(e: &Entrees, lignes: &[LigneCotisation], brut: Montant, tot_sal: Montant, tot_pat: Montant, exonere: Montant) -> R<Nets> {
    // Ce qui est hors assiette se paie ou se retient quand meme.
    let hors_assiette = somme(e, |l| !l.soumis);
    // L'avantage en nature est dans le brut (il est soumis), ou dans ce qui est hors assiette quand la franchise d'un
    // stagiaire le prend, et le salarie l'a recu en nature, pas en argent : le net a
    // payer avant impot, « la somme qui aurait été versée au salarié en l'absence de retenue à la source » (C. trav.
    // R. 3243-1, 9°, `atelier/reference/sources/code-du-travail/xml/R3243-1.xml`), ne le compte pas, ni donc ce net moins
    // l'impot preleve, « la somme effectivement reçue par le salarié » (10°). Une valeur fournie
    // en nature n'est pas une somme versee. Le bulletin l'imprime en deduction (`documents::bulletin`, `Jeu::en_nature`).
    // Le net social, le net imposable et le net verse de la DSN le gardent : le montant net
    // social compte « les avantages et accessoires en nature ou en argent » (arrete du 25/02/2016, art. 1er, II, 1°,
    // `atelier/reference/sources/montant-net-social/legi-arrete-20160225-bulletin.md`), et le net verse part de la
    // remuneration nette fiscale (S21.G00.50.004).
    let en_nature = somme(e, |l| l.en_nature);
    let net = brut - tot_sal + hors_assiette - en_nature;
    // La remuneration nette fiscale (S21.G00.50.002) part du brut soumis, deduit les cotisations salariales et
    // reintegre la CSG/CRDS non deductible et la sante patronale (`reintegrations`). Des lignes hors assiette, elle ne
    // prend que celles que le catalogue dit imposables : la norme (2026.1, § 2.3.2, p. 60-61) fait « DEDUIRE les sommes
    // versees a titre de remboursement de frais professionnels » et « AJOUTER les indemnites imposables a l'impot sur
    // le revenu ». Un defraiement, une indemnite exoneree (CGI 80 duodecies) n'y entrent pas ; un acompte non plus : il
    // avance le net du mois, il ne change pas le revenu.
    let hors_assiette_imposable = somme(e, |l| !l.soumis && l.imposable);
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
    let hors_assiette_revenu = somme(e, |l| l.revenu_hors_du_brut);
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
    // Une indemnite de rupture que l'impot exonere et qui paie la CSG : sa CSG n'est pas deductible, et sa part qui cotise
    // (au-dela de deux plafonds annuels) sort du brut. Ses autres cotisations se deduisent : « Les cotisations de
    // sécurité sociale » (CGI, art. 83, 1°).
    let non_imposable = somme(e, |l| l.csg_sans_abattement && !l.imposable);
    let soumise_non_imposable = somme(e, |l| l.soumis && !l.imposable);
    let imposable = brut - soumise_non_imposable - tot_sal + hors_assiette_imposable + reintegrations(lignes) + csg_non_admise_en_deduction(lignes, non_imposable)? - exonere;
    Ok(Nets {
        a_payer: net,
        social: brut - tot_sal + hors_assiette_revenu,
        imposable,
        // La gratification d'un stagiaire dans la franchise se paie sans etre au brut soumis.
        cout_employeur: brut + tot_pat + somme(e, |l| l.gratification),
    })
}

/// Ce que le bloc 51 de la DSN declare du salaire.
pub(crate) struct Remunerations51 {
    pub base: Montant,
    pub retabli: Montant,
    pub chomage: Montant,
}

/// Le 51 de type 002 (« Salaire brut soumis à contributions d'Assurance chômage ») : sous deduction forfaitaire
/// specifique, les frais reintegres y entrent avec le brut (fiche net-entreprises 484, `bases::bases`).
pub(crate) fn remunerations_51(e: &Entrees, brut: Montant, cotise: Montant) -> Remunerations51 {
    let nat = e.nature;
    let soumis_au_chomage = cotise + e.frais_reintegres();
    if nat.remunerations_au_brut() {
        return Remunerations51 { base: brut, retabli: brut, chomage: soumis_au_chomage };
    }
    // S21.G00.51.011 = 003, « Salaire rétabli – reconstitué », qui « doit toujours être déclaré pour la période de paie
    // courante dans la DSN mensuelle » (cahier technique 2026.1, bloc S21.G00.51, Type :
    // `atelier/reference/norme-dsn/texte/bloc-S21.G00.51.txt`) : le salaire RECONSTITUE, le brut sans les absences qui
    // l'ont reduit (les rubriques `retabli`). Un mois entierement suspendu declare donc 001 a 0.00 et 003 au salaire du
    // mois.
    let retabli = brut - somme(e, |l| l.retabli);
    let chomage = soumis_au_chomage - somme(e, |l| l.prime_declaree && l.soumis);
    // Un stagiaire ne cotise pas au chomage : 002 a « 0.00 » (fiche net-entreprises 1332,
    // `atelier/reference/sources/apprentissage-et-stages/net-entreprises-fiche1332-declarer-un-stagiaire-20250322.txt`).
    Remunerations51 { base: somme(e, |l| l.salaire_de_base), retabli, chomage: if nat.stage() { Montant::ZERO } else { chomage } }
}
