//! L'ETAT D'UN ENGAGEMENT A UNE VALIDATION, EN CLAIR (Leandre, 27/12/2026 : « il doit juste écrire les différentes
//! validations et l'état à la validation », « c'est l'avenant qui compare, pas l'historique ») : ce que sa carte disait,
//! entier, sans rien comparer. Ses mots sont ceux de l'avenant (`crate::avenant`). Le lisent les versions d'un contrat
//! (`routes::contrats`) et la ligne du temps de l'Historique (`routes::ligne_du_temps`).

use droit::contexte::Contexte;
use droit::natures::Nature;
use engagement::ligne::DateDeLigne;
use engagement::saisie::{Carte, Champ};
use engagement::stock::Saisie;
use engagement::LignePaie;
use socle::date::Jour;
use socle::echec::R;
use socle::mois::Graphie;

use crate::avenant::{compte_et_taux, et, terme_nomme, valeur_en_clair};

/// Les clauses de la carte, apres ses dates et ses lignes, dans l'ordre ou l'etat les dit.
const CLAUSES: [Champ; 20] = [
    Champ::Nature, Champ::MotifRecours, Champ::Spectacle, Champ::Lieu, Champ::Emploi, Champ::Metier, Champ::Statut, Champ::SalaireMensuel,
    Champ::GratificationHoraire, Champ::QuotiteContrat, Champ::QuotiteReference, Champ::ModaliteTempsTravail, Champ::PeriodeEssaiJours,
    Champ::PersonneRemplacee, Champ::AnneeDApprentissage, Champ::DiplomePrepare, Champ::FinDApprentissage, Champ::FinDeProfessionnalisation,
    Champ::BacPro, Champ::ClausesParticulieres,
];

/// CE QUE DISAIT LA SAISIE `s` : ses dates, chaque ligne avec ses jours, chaque clause dite ; puis ce qu'un avenant y change
/// a un jour, et ce que chaque mois suivant dit de lui seul.
pub fn etat_en_clair(ctx: &Contexte, s: &Saisie) -> R<Vec<String>> {
    let manque = engagement::carte::manque;
    let nat = s.carte.nature.ok_or_else(|| manque(Champ::Nature))?.proprietes()?;
    let debut = s.carte.debut_lu().ok_or_else(|| manque(Champ::Debut))?;
    let mut out = vec![match s.carte.fin_lue() {
        Some(fin) if fin == debut => format!("Le {}", debut.jj_mm_aaaa()),
        Some(fin) => format!("Du {} au {}", debut.jj_mm_aaaa(), fin.jj_mm_aaaa()),
        None => format!("À partir du {}", debut.jj_mm_aaaa()),
    }];
    out.extend(de_la_carte(ctx, &nat, &s.carte, &debut)?);
    for a in &s.avenants {
        let quand = a.depuis.jj_mm_aaaa();
        out.extend(de_la_carte(ctx, &nat, &a.termes, &a.depuis)?.into_iter().map(|d| format!("À partir du {} : {}", quand, d)));
        out.extend(a.retires.iter().map(|k| format!("À partir du {} : {}, plus rien", quand, terme_nomme(*k).0)));
    }
    for (m, c) in &s.faits {
        out.extend(de_la_carte(ctx, &nat, c, &m.premier_jour())?.into_iter().map(|d| format!("En {} : {}", m.libelle(Graphie::Accentuee), d)));
    }
    Ok(out)
}

/// Les lignes et les clauses que dit la carte `c`, au jour `jour`.
fn de_la_carte(ctx: &Contexte, nat: &Nature, c: &Carte, jour: &Jour) -> R<Vec<String>> {
    let mut out = c.lignes().iter().map(|l| de_la_ligne(ctx, l, jour)).collect::<R<Vec<String>>>()?;
    for k in CLAUSES {
        if let Some(v) = c.valeur_du(k) {
            out.push(format!("{} : {}", terme_nomme(k).0, valeur_en_clair(ctx, nat, k, &v)?));
        }
    }
    Ok(out)
}

/// UNE LIGNE ET SES JOURS : « 2 cachets de représentation à 150,00 € : 14/11 et 15/11 ». Les jours qui precisent la meme chose
/// (leur quantite, leurs heures, leur lieu, leur detail, leur facture, leurs cases) se disent ensemble : « 1 nuitée à
/// 90,00 € : 14/11 (facture 90,00 €) ; 15/11 ».
fn de_la_ligne(ctx: &Contexte, l: &LignePaie, jour: &Jour) -> R<String> {
    let mut groupes: Vec<(String, Vec<String>)> = Vec::new();
    for d in l.dates().iter().chain(l.planning()) {
        let precise = precisions(d).join(", ");
        match groupes.iter_mut().find(|(p, _)| *p == precise) {
            Some((_, jours)) => jours.push(d.jour().jj_mm()),
            None => groupes.push((precise, vec![d.jour().jj_mm()])),
        }
    }
    let jours: Vec<String> = groupes.iter().map(|(p, jours)| if p.is_empty() { et(jours) } else { format!("{} ({})", et(jours), p) }).collect();
    let mut dite = socle::texte::capitaliser(&compte_et_taux(ctx, l, jour, None)?);
    if let Some(ou) = l.hors_de_la_metropole().or(l.lieu()) {
        dite += &format!(" ({})", ou);
    }
    Ok(if jours.is_empty() { dite } else { format!("{} : {}", dite, jours.join(" ; ")) })
}

/// Ce qu'un jour dit de plus que sa date.
fn precisions(d: &DateDeLigne) -> Vec<String> {
    let quantite = d.quantite().map(|q| format!("{} {}", q.dit(), q.unite_dite()));
    let heures = d.heures().map(|h| format!("{} h par unité", socle::texte::virgule(h)));
    let facture = d.facture().map(|f| format!("facture {}", socle::texte::euros(f)));
    let cases = d.cases().iter().map(|c| c.libelle().to_string());
    quantite.into_iter().chain(heures).chain(d.lieu()).chain(d.detail()).chain(facture).chain(cases).collect()
}
