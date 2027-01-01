//! L'ETAT D'UN ENGAGEMENT A UNE VALIDATION, EN CLAIR (Leandre, 27/12/2026 : « il doit juste écrire les différentes
//! validations et l'état à la validation », « c'est l'avenant qui compare, pas l'historique ») : ce que sa carte disait,
//! entier, sans rien comparer. Le lisent les versions d'un contrat (`routes::contrats`) et la ligne du temps de
//! l'Historique (`routes::ligne_du_temps`).

use droit::contexte::Contexte;
use droit::natures::NatureDeContrat;
use engagement::carte::{libelle, manque};
use engagement::ligne::DateDeLigne;
use engagement::saisie::{Carte, Champ, Groupe};
use engagement::stock::Saisie;
use engagement::LignePaie;
use socle::conditions::EnApprentissage;
use socle::date::Jour;
use socle::echec::{Panne, R};
use socle::liste::ListeFermee;
use socle::mois::Graphie;

use crate::avenant::{compte_et_taux, et, valeur_en_clair};

/// Les codes que le moteur tire du metier de la carte : le metier les dit.
const DITS_PAR_LE_METIER: [Champ; 4] = [Champ::PcsEse, Champ::CodeEmploiFt, Champ::StatutConventionnel, Champ::StatutCategorielRc];

/// CE QUE DISAIT LA SAISIE `s` : ses dates, chaque ligne avec ses jours, chaque case dite, sous le nom que la carte lui
/// donne ; puis ce qu'un avenant y change a un jour, et ce que chaque mois suivant dit de lui seul. Ce qui ne s'en lit
/// plus (un spectacle sans fiche) se dit a sa place, et tout le reste se montre.
pub fn etat_en_clair(ctx: &Contexte, s: &Saisie) -> Result<Vec<String>, Panne> {
    let Some(debut) = s.carte.debut_lu() else { return Ok(vec![manque(Champ::Debut).phrase]) };
    let Some(nature) = s.carte.nature else { return Ok(vec![manque(Champ::Nature).phrase]) };
    let mut out = vec![match s.carte.fin_lue() {
        Some(fin) if fin == debut => format!("Le {}", debut.jj_mm_aaaa()),
        Some(fin) => format!("Du {} au {}", debut.jj_mm_aaaa(), fin.jj_mm_aaaa()),
        None => format!("À partir du {}", debut.jj_mm_aaaa()),
    }];
    out.extend(de_la_carte(ctx, nature, &s.carte, &debut)?);
    for a in &s.avenants {
        let quand = a.depuis.jj_mm_aaaa();
        out.extend(de_la_carte(ctx, nature, &a.termes, &a.depuis)?.into_iter().map(|d| format!("À partir du {} : {}", quand, d)));
        out.extend(a.retires.iter().map(|k| format!("À partir du {} : {}, plus rien", quand, libelle(*k))));
    }
    for (m, c) in &s.faits {
        out.extend(de_la_carte(ctx, nature, c, &m.premier_jour())?.into_iter().map(|d| format!("En {} : {}", m.libelle(Graphie::Accentuee), d)));
    }
    Ok(out)
}

/// Les lignes et les cases que dit la carte `c`, au jour `jour`, d'un contrat de nature `nature`.
fn de_la_carte(ctx: &Contexte, nature: NatureDeContrat, c: &Carte, jour: &Jour) -> Result<Vec<String>, Panne> {
    let dit_ou_refus = |r: R<String>| {
        Ok(match socle::echec::ou_son_refus(r)? {
            Ok(dit) => dit,
            Err(e) => e.phrase,
        })
    };
    // Le metier se dit par son libelle ; son code, sur une carte qui ne porte pas de libelle.
    let se_dit = |k: &Champ| match k {
        Champ::Lignes => false,
        Champ::Metier | Champ::Emploi => c.dit(*k) && !c.dit(Champ::EmploiAffichage),
        _ => c.dit(*k) && !DITS_PAR_LE_METIER.contains(k),
    };
    let lignes = c.lignes().iter().map(|l| dit_ou_refus(de_la_ligne(ctx, l, jour)));
    let cases = Champ::des(&[Groupe::Terme, Groupe::Fait, Groupe::Fin])
        .chain([Champ::SuiteDuCdd, Champ::PrimeAnciennete])
        .filter(se_dit)
        .map(|k| dit_ou_refus(de_la_case(ctx, nature, c, k).map(|dit| format!("{} : {}", libelle(k), dit))));
    lignes.chain(cases).collect()
}

/// Ce que dit la case `k` de la carte `c`, en clair ; une valeur que le logiciel ne connait plus se refuse.
fn de_la_case(ctx: &Contexte, nature: NatureDeContrat, c: &Carte, k: Champ) -> R<String> {
    let inconnue = || socle::refus!("{} : ce que la carte disait ne se lit plus.", libelle(k));
    let nat = nature.proprietes()?;
    let du_au = |debut: Option<Jour>, fin: Option<Jour>| {
        let bornes = [("du", debut), ("au", fin)];
        bornes.iter().filter_map(|(mot, j)| j.map(|j| format!("{} {}", mot, j.jj_mm_aaaa()))).collect::<Vec<_>>().join(" ")
    };
    Ok(match k {
        Champ::CongesPris => et(&c.conges_pris.iter().flatten().map(|x| du_au(x.debut, x.fin)).collect::<Vec<_>>()),
        Champ::Primes => {
            let prime = |p: &engagement::saisie::Prime| p.libelle.iter().cloned().chain([socle::texte::euros(p.montant)]).collect::<Vec<_>>().join(" : ");
            c.primes.iter().flatten().map(prime).collect::<Vec<_>>().join(" ; ")
        }
        Champ::Preavis => {
            let p = c.preavis.as_ref().ok_or_else(inconnue)?;
            let genre = droit::preavis::base()?.types_preavis.du_code(p.genre).ok_or_else(inconnue)?.libelle.clone();
            [genre, du_au(p.debut, p.fin)].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ")
        }
        Champ::Transaction => droit::preavis::base()?.transaction.codes.iter().find(|x| Some(x.code) == c.transaction).ok_or_else(inconnue)?.libelle.clone(),
        Champ::MotifRupture => nat.motifs_rupture(EnApprentissage::si(true)).into_iter().find(|m| Some(m.code) == c.motif_rupture).ok_or_else(inconnue)?.libelle.clone(),
        Champ::DiplomePrepare => c.diplome_prepare.as_ref().ok_or_else(inconnue)?.libelle()?.to_string(),
        _ => valeur_en_clair(ctx, &nat, k, &c.valeur_du(k).ok_or_else(inconnue)?)?,
    })
}

/// UNE LIGNE ET SES JOURS : « 2 cachets de représentation à 150,00 € : 14/11 et 15/11 ». Les jours qui precisent la
/// meme chose (leur quantite, leurs heures, leur lieu, leur detail, leur facture, leurs cases) se disent ensemble : « 1
/// nuitée à 90,00 € : 14/11 (facture 90,00 €) ; 15/11 ».
fn de_la_ligne(ctx: &Contexte, l: &LignePaie, jour: &Jour) -> R<String> {
    let mut groupes: Vec<(String, Vec<String>)> = Vec::new();
    for d in l.dates().iter().chain(l.planning()) {
        let precise = precisions(d)?.join(", ");
        match groupes.iter_mut().find(|(p, _)| *p == precise) {
            Some((_, jours)) => jours.push(d.jour().jj_mm()),
            None => groupes.push((precise, vec![d.jour().jj_mm()])),
        }
    }
    let jours: Vec<String> = groupes.iter().map(|(p, jours)| if p.is_empty() { et(jours) } else { format!("{} ({})", et(jours), p) }).collect();
    let mut dite = socle::texte::majuscule(&compte_et_taux(ctx, l, jour, None)?);
    if let Some(ou) = l.hors_de_la_metropole().or(l.lieu()) {
        dite += &format!(" ({})", ou);
    }
    Ok(if jours.is_empty() { dite } else { format!("{} : {}", dite, jours.join(" ; ")) })
}

/// Ce qu'un jour dit de plus que sa date.
fn precisions(d: &DateDeLigne) -> R<Vec<String>> {
    let quantite = d.quantite().map(|q| format!("{} {}", q.dit(), q.unite_dite()));
    let heures = d.heures().map(|h| format!("{} h par unité", socle::texte::virgule(h)));
    let facture = d.facture().map(|f| format!("facture {}", socle::texte::euros(f)));
    let cases = d.cases().iter().map(|c| c.libelle()).collect::<R<Vec<_>>>()?;
    Ok(quantite.into_iter().chain(heures).chain(d.lieu()).chain(d.detail()).chain(facture).chain(cases).collect())
}
