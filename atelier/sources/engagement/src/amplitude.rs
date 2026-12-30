use std::collections::{BTreeMap, BTreeSet};

use droit::catalogue::{CodeDeRubrique, Rubrique};
use droit::clauses::AmplitudeJournaliere;
use droit::contexte::Contexte;
use droit::semaine::JourDeTravail;
use droit::fiche::Lue;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Heures, Montant, NonNul, Par};
use socle::mois::Mois;

use crate::ligne::{CaseCochee, LignePaie, PaiementDeLigne, QuantiteDeLigne};
use crate::saisie::{Carte, RangDansLeMois};

/// La rubrique que le moteur compose (`rubriques-base.json`).
pub const MAJORATION_AMPLITUDE: CodeDeRubrique = CodeDeRubrique::du_moteur("majoration_amplitude");

/// LA MAJORATION QUI VISE LA CARTE `carte` (`droit::clauses::amplitude_journaliere`) : celle de l'annexe de la fiche
/// Employeur, pour un salarie que sa carte dit technicien ou administratif, comme la paie le lira
/// (`proposees::lu_sur_la_carte` : son statut ecrit, sinon celui de son metier, sinon celui de sa fiche). `None` : aucune.
pub fn regle(ctx: &Contexte, carte: &Carte) -> R<Option<AmplitudeJournaliere>> {
    let (mensuelle, statut, _) = crate::proposees::lu_sur_la_carte(ctx, carte)?;
    // Une carte payee au mois ne prend pas la majoration (`crate::engagements` ne la compose que sur une carte qui ne l'est
    // pas) : la route ne la montre pas non plus.
    if mensuelle == Some(true) {
        return Ok(None);
    }
    droit::clauses::amplitude_journaliere(ctx.entreprise.idcc.dite(), ctx.entreprise.annexe_convention.dite().copied(), statut)
}

pub(crate) fn par_jour(lignes: &[(&LignePaie, &Rubrique)]) -> R<BTreeMap<Jour, JourDeTravail>> {
    let mut jours: BTreeMap<Jour, JourDeTravail> = BTreeMap::new();
    for (k, (l, r)) in lignes.iter().enumerate() {
        if !crate::ligne::compte_dans_la_semaine(r) {
            continue;
        }
        let Some(quantites) = l.quantites_des_jours(r.unite) else { continue };
        let case = l.taux_saisi().flatten();
        for (d, q) in l.dates().iter().zip(quantites) {
            let h = match (q, r.heures_par_unite(d.heures().or_else(|| l.heures()))) {
                (Some(QuantiteDeLigne::Heures(h)), _) => h,
                (Some(q), Some(chacune)) => q.fois(chacune),
                _ => Heures::ZERO,
            };
            let taux = case.zip(q).zip(NonNul::de(h)).map(|((case, q), h)| PaiementDeLigne::de(q, case).montant().par(h));
            jours.entry(d.jour()).or_insert(JourDeTravail::VIDE).ajouter(h, d.coche(CaseCochee::Amplitude), taux, k);
        }
    }
    Ok(jours)
}

/// LES JOURS QUE LA MAJORATION `a` COMPTE COCHES SANS QU'ON L'ECRIVE : ceux dont les heures, sur toutes les lignes
/// d'heures de travail `lignes`, passent forcement l'amplitude (`AmplitudeJournaliere::passe_forcement`). La case de ces
/// jours est cochee de base et obligatoire.
pub fn jours_au_dela(lignes: &[(&LignePaie, &Rubrique)], a: &AmplitudeJournaliere) -> R<BTreeSet<Jour>> {
    let mut jours = BTreeSet::new();
    for (d, j) in par_jour(lignes)? {
        if a.passe_forcement(j.heures())? {
            jours.insert(d);
        }
    }
    Ok(jours)
}

pub fn lignes_majorees(lignes: &[(&LignePaie, &Rubrique)], a: &AmplitudeJournaliere) -> R<Vec<(usize, LignePaie)>> {
    let mut par_taux: BTreeMap<Par<Montant, Heures>, (Heures, usize)> = BTreeMap::new();
    for j in par_jour(lignes)?.into_values() {
        let (Some((t, k)), Some(h)) = (j.taux()?, j.majorees(a)?) else { continue };
        let m = par_taux.entry(t).or_insert((Heures::ZERO, k));
        m.0 += h;
        m.1 = m.1.min(k);
    }
    let mut out: Vec<(usize, LignePaie)> = par_taux
        .into_iter()
        .map(|(t, (h, k))| (k, LignePaie::composee(MAJORATION_AMPLITUDE, PaiementDeLigne::HeuresMajorees(h, t, a.majoration.en_coefficient()))))
        .collect();
    out.sort_by_key(|(k, _)| *k);
    Ok(out)
}

/// LES LIGNES `lignes` DE LA CARTE DE RANG `rang` PARMI LES CARTES `cartes` DE `mois`, et apres elles les lignes de la
/// majoration (`lignes_majorees`), sous la regle qui vise la carte (`regle`), puis celles des heures supplementaires de
/// la semaine (`heures_en_plus::de_la_semaine`). Sans ligne d'heures de travail ou sans regle, rien de plus : une case
/// cochee qu'aucune regle ne lit ne paie rien. `validation` : celle sous laquelle la carte se calcule
/// (`etats::EnValidation`).
pub(crate) fn avec_les_majorations(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, cartes: &[Carte], rang: RangDansLeMois, mut lignes: Vec<LignePaie>, mois: Mois) -> R<Vec<LignePaie>> {
    let carte = rang.dans(cartes).ok_or_else(|| socle::refus!(socle::du_logiciel!("La carte {} n'est pas dans son mois."), rang))?;
    let mut rubriques = Vec::with_capacity(lignes.len());
    for l in &lignes {
        rubriques.push(ctx.lu.catalogues()?.rubrique(l.rubrique(), &l.jour_de_sa_rubrique(mois))?);
    }
    if !rubriques.iter().any(crate::ligne::compte_dans_la_semaine) {
        return Ok(lignes);
    }
    let avec: Vec<(&LignePaie, &Rubrique)> = lignes.iter().zip(&rubriques).collect();
    let mut plus: Vec<LignePaie> = match regle(ctx, carte)? {
        Some(a) => lignes_majorees(&avec, &a)?.into_iter().map(|(_, m)| m).collect(),
        None => Vec::new(),
    };
    if let Some(s) = crate::heures_en_plus::de_la_semaine(ctx, compagnie, cartes, rang, &avec, mois)? {
        plus.extend(s.lignes.into_iter().map(|l| l.ligne));
    }
    lignes.extend(plus);
    Ok(lignes)
}
