//! LES HEURES D'UNE JOURNEE DE GRANDE AMPLITUDE : un jour qu'une ligne d'heures de travail coche (« Amplitude de plus de
//! 10 heures », `ligne::CaseCocheeDuJour::Amplitude`), les heures travaillees ce jour-la au-dela de celles que la
//! convention fixe sont majorees (3090, annexe IV, titre III, art. 3.3.1 : « Pour une amplitude de travail supérieure à
//! 10 heures, les heures effectuées au-delà de 8 heures seront majorées de 25 % »,
//! `atelier/reference/sources/kali-3090-annexe-iv-titre-iii/kali-3090-annexe-iv-titre-iii-20261202.md` ;
//! `droit::clauses::AmplitudeJournaliere`). Le moteur pose seul la ligne de la majoration (`MAJORATION_AMPLITUDE`) :
//! heures majorees x taux horaire de la ligne x pourcentage. Les heures de chaque jour sont celles de son detail
//! (`ligne::LignePaie::quantites_des_jours` : celles qu'il dit, sinon sa part de la ligne).

use droit::catalogue::{CodeDeRubrique, NatureDeRubrique, Rubrique, Unite};
use droit::clauses::AmplitudeJournaliere;
use droit::contexte::Contexte;
use droit::fiche::Lue;
use socle::echec::R;
use socle::grandeurs::Heures;
use socle::mois::Mois;

use crate::ligne::{CaseCocheeDuJour, LignePaie, PaiementDeLigne, QuantiteDeLigne};
use crate::saisie::Carte;

/// La rubrique que le moteur compose (`rubriques-base.json`).
pub const MAJORATION_AMPLITUDE: CodeDeRubrique = CodeDeRubrique::du_moteur("majoration_amplitude");

/// LA MAJORATION QUI VISE LA CARTE `carte` (`droit::clauses::amplitude_journaliere`) : celle de l'annexe de la fiche
/// Entreprise, pour un salarie que sa carte dit technicien ou administratif, comme la paie le lira
/// (`proposees::lu_sur_la_carte` : son statut ecrit, sinon celui de son metier, sinon celui de sa fiche). `None` : aucune.
pub fn regle(ctx: &Contexte, carte: &Carte) -> R<Option<AmplitudeJournaliere>> {
    let (_, statut, _) = crate::proposees::lu_sur_la_carte(ctx, carte)?;
    droit::clauses::amplitude_journaliere(ctx.entreprise.idcc.dite(), ctx.entreprise.annexe_convention.dite().copied(), statut)
}

/// UNE LIGNE QUE LA CASE DU JOUR CONCERNE : une ligne d'heures de travail (sa rubrique `r` : un salaire, a l'heure, dont
/// les heures ne sont pas deja comptees).
pub fn se_coche_sur(r: &Rubrique) -> bool {
    r.nature == NatureDeRubrique::Salaire && r.unite == Unite::Heure && !r.heures_deja_comptees
}

/// LES HEURES MAJOREES DE LA LIGNE `l` (de rubrique `r`) sous la regle `a` : pour chaque jour qu'elle coche, ses heures
/// au-dela de `a.au_dela`. Zero : aucun jour coche, ou aucun au-dela.
pub fn heures_majorees(l: &LignePaie, r: &Rubrique, a: &AmplitudeJournaliere) -> Heures {
    if !se_coche_sur(r) {
        return Heures::ZERO;
    }
    let Some(quantites) = l.quantites_des_jours(r.unite) else { return Heures::ZERO };
    l.dates()
        .iter()
        .zip(quantites)
        .filter(|(d, _)| d.coche(CaseCocheeDuJour::Amplitude))
        .map(|(_, q)| match q {
            Some(QuantiteDeLigne::Heures(h)) if h > a.au_dela => h - a.au_dela,
            _ => Heures::ZERO,
        })
        .sum()
}

/// LA LIGNE DE LA MAJORATION DE LA LIGNE `l` (de rubrique `r`) sous la regle `a` : ses heures majorees, au taux horaire
/// de la ligne, au pourcentage de la regle (`PaiementDeLigne::HeuresMajorees`). `None` : aucune heure majoree, ou une
/// ligne qui ne dit pas encore son taux (la ligne d'heures le demande elle-meme, `LignePaie::paiement`).
pub fn ligne_majoree(l: &LignePaie, r: &Rubrique, a: &AmplitudeJournaliere) -> Option<LignePaie> {
    let heures = heures_majorees(l, r, a);
    if heures.est_nul() {
        return None;
    }
    let taux = l.taux_saisi().flatten()?;
    Some(LignePaie::composee(MAJORATION_AMPLITUDE, PaiementDeLigne::HeuresMajorees(heures, taux, a.majoration.en_coefficient())))
}

/// LES LIGNES `lignes` DE LA CARTE `carte` DE `mois`, et apres elles la ligne de la majoration de chacune qui en a une
/// (`ligne_majoree`), sous la regle qui vise la carte (`regle`). Sans regle, les lignes telles quelles : une case cochee
/// qu'aucune regle ne lit ne paie rien.
pub(crate) fn avec_les_majorations(ctx: &Contexte, carte: &Carte, mut lignes: Vec<LignePaie>, mois: Mois) -> R<Vec<LignePaie>> {
    if !lignes.iter().flat_map(LignePaie::dates).any(|d| d.coche(CaseCocheeDuJour::Amplitude)) {
        return Ok(lignes);
    }
    let Some(a) = regle(ctx, carte)? else { return Ok(lignes) };
    let mut majorees = Vec::new();
    for l in &lignes {
        let r = droit::catalogue::rubrique(&ctx.racine, l.rubrique(), &l.jour_de_sa_rubrique(mois))?;
        majorees.extend(ligne_majoree(l, &r, &a));
    }
    lignes.extend(majorees);
    Ok(lignes)
}
