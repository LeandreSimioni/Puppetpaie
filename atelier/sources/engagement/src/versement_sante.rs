//! LE VERSEMENT SANTE D'UN MANNEQUIN (CCN 3252, annexe V, art. 3.10, KALIARTI000054174986 ; CSS L. 911-7-1) : la ligne
//! que l'agence verse chaque mois au mannequin couvert a titre individuel, que le moteur pose sur la carte d'une nature
//! qui le porte (`droit::natures::VersementSanteDuContrat`). Son regime social et fiscal est celui de sa rubrique
//! (`versement_sante`, `logiciel/donnees/rubriques-base.json`) : hors assiette des cotisations, imposable, dans la CSG
//! et la CRDS en entier et hors du montant net social par son type du bloc 54
//! (`droit::autre_revenu_brut::AutreElementDeRevenuBrut::finance_la_protection_sociale`).

use droit::contexte::Contexte;
use droit::fiche::Lue;
use socle::date::Duree;
use socle::echec::R;
use socle::grandeurs::{Heures, Montant};
use socle::mois::Mois;

use crate::ligne::PaiementDeLigne;
use crate::saisie::Carte;
use crate::LignePaie;

/// LA LIGNE DU VERSEMENT SANTE DU MOIS `mois` DE LA CARTE `e`, ses lignes `deja` posees (art. 3.10) : rien pour une
/// nature qui ne le porte pas, ni un mois fini avant que l'article entre en vigueur (`VersementSanteDuContrat::depuis`),
/// ni quand une ligne de sa rubrique est deja saisie (la compagnie la paie), ni sans
/// justificatifs (« dû à compter de la date à laquelle le mannequin a transmis l'ensemble des documents », 3.10.2, III :
/// la case vide dit qu'il ne les a pas remis), ni un mois ou ils ont plus d'un an (« La transmission de ces documents
/// doit être renouvelée [...] tous les ans », 3.10.2, I), ni pour un contrat de plus de trois mois (3.10.1 : la loi s'y
/// applique), ni sans heure travaillee. Sinon, (A / 151,67) x (1,25 x B), A les heures travaillees du mois, B le
/// montant de reference de l'annee (`forme_bareme::VersementSanteDeReference`, celui du regime local pour un
/// etablissement d'Alsace-Moselle ; l'arrete d'une annee ne vaut que pour elle, et le mois d'une annee dont le bareme
/// n'a pas l'arrete se refuse en le nommant), « sans pouvoir excéder le montant de la cotisation effectivement à la charge du
/// mannequin » (3.10.3, I). INFERENCE, ecrite comme telle : des justificatifs remis en cours de mois font verser le
/// mois entier ; le texte dit le jour d'ou le versement est du, pas comment se compte un mois commence.
pub(crate) fn du_mois(ctx: &Contexte, e: &Carte, mois: Mois, deja: &[LignePaie]) -> R<Option<LignePaie>> {
    let nat = e.nature_lue()?;
    let Some((v, cle)) = nat.au_versement_sante() else {
        return Ok(None);
    };
    if mois.dernier_jour() < v.depuis || deja.iter().any(|l| l.rubrique() == &v.rubrique) {
        return Ok(None);
    }
    let salarie = crate::conges::salarie_de(e)?;
    let fiche = ctx.fiche_de(salarie)?;
    let cases = fiche.versement_sante.ouvrir(&cle);
    let Some(depuis) = cases.versement_sante_depuis.dite().copied() else {
        return Ok(None);
    };
    let (premier, dernier) = (mois.premier_jour(), mois.dernier_jour());
    if depuis > dernier || premier >= depuis.apres(Duree::mois(12))? {
        return Ok(None);
    }
    let qui = crate::conges::qui(ctx, e);
    let a_la_fiche = |case: droit::fiche::CasePieceSalarie, phrase: String| {
        droit::fiche::CaseARemplir::du_salarie(salarie, &ctx.nomme(salarie), case).refus(socle::echec::Classe::Refuse, phrase)
    };
    let debut = crate::conges::debut_de(e)?;
    let Some(fin) = e.fin else {
        return Err(socle::refus!(
            "{} : le versement santé n'est dû que pour un contrat de {} mois au plus (CCN 3252, annexe V, 3.10.1), et le contrat ne dit pas sa fin. Dire la fin du contrat.",
            qui,
            v.duree_maximale_mois
        ));
    };
    if fin >= debut.apres(Duree::mois(v.duree_maximale_mois))? {
        return Ok(None);
    }
    let Some(cotisation) = cases.versement_sante_cotisation.dite().copied() else {
        return Err(a_la_fiche(
            droit::fiche::CasePieceSalarie::VersementSanteCotisation,
            format!(
                "{} : le versement santé ne peut pas dépasser la cotisation de sa complémentaire santé qui reste à sa charge (CCN 3252, annexe V, 3.10.3), et sa fiche ne la dit pas. La remplir.",
                qui
            ),
        ));
    };
    let heures = heures_travaillees(ctx, deja, &qui)?;
    if heures <= Heures::ZERO {
        return Ok(None);
    }
    let bar = ctx.bareme(&premier)?;
    let Some(reference) = bar.versement_sante.as_ref().filter(|r| r.annee == mois.annee()) else {
        return Err(socle::echec::cle(
            format!(
                "{} : le montant de référence du versement santé de {} (arrêté annuel, CSS D. 911-8) n'est pas dans le logiciel. Le signaler au développeur.",
                qui,
                mois.annee()
            ),
            "versement_sante",
        ));
    };
    let b = if droit::bareme::etablissement_en_alsace_moselle(&ctx.entreprise_au(&premier), e.etablissement.as_ref()) {
        reference.alsace_moselle
    } else {
        reference.general
    };
    let montant = (b.prorata(heures, v.heures_du_mois) * v.coefficient).au_centime();
    let montant = if montant > cotisation { cotisation } else { montant };
    if montant <= Montant::ZERO {
        return Ok(None);
    }
    Ok(Some(LignePaie::composee(v.rubrique.clone(), PaiementDeLigne::une_fois(droit::catalogue::Unite::Forfait, montant))))
}

/// LES HEURES TRAVAILLEES DU MOIS (le A de 3.10.3, I) : celles des lignes de travail `lignes` (un salaire qui n'est pas
/// maintenu), les heures qu'elles saisissent, ou leur quantite quand elles paient a l'heure. Pour un mannequin paye au
/// cachet ou au forfait, la 3252 ne dit pas ce que vaut A autrement que par « le nombre d'heures travaillées par le
/// mannequin au cours du mois concerné » (3.10.3, I) : aucun cachet ne se convertit en heures, la ligne qui ne dit pas
/// ses heures se refuse en nommant sa case « Heures » (la cle `heures` a part).
fn heures_travaillees(ctx: &Contexte, lignes: &[LignePaie], qui: &str) -> R<Heures> {
    let mut total = Heures::ZERO;
    for l in lignes {
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
        if r.nature != droit::catalogue::NatureDeRubrique::Salaire || r.retabli {
            continue;
        }
        let b = crate::calcul::ligne_brut(l, ctx)?;
        total += match (b.heures_faites, r.unite) {
            (Some(h), _) => h,
            (None, droit::catalogue::Unite::Heure) => b.heures_annexes,
            (None, _) => {
                return Err(socle::echec::refus_avec(
                    format!("{} : la ligne « {} » ne dit pas les heures travaillées. Remplir sa case « Heures ».", qui, r.libelle),
                    socle::echec::Lieu { cle: Some(crate::ligne::Cle::Heures.nom().to_string()), ..socle::echec::Lieu::default() },
                ))
            }
        };
    }
    Ok(total)
}
