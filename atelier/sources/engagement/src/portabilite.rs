use droit::contexte::Contexte;
use droit::forme_bareme::{IdDeCotisation, MUTUELLE};
use socle::echec::R;

use crate::calcul::Paie;

/// Ce que le certificat signale.
#[derive(Debug, Clone, PartialEq)]
pub struct Portabilite {
    pub prevoyance: bool,
    pub sante: bool,
}

pub fn de(ctx: &Contexte, p: &Paie, numero: &crate::numeros::NumeroContrat) -> R<Option<Portabilite>> {
    let racine = &ctx.racine;
    let regles = droit::regles::regles()?;
    if p.engagement.motif_rupture.is_some_and(|m| regles.garanties_maintenues.sauf.contains(&m)) {
        return Ok(None);
    }
    let objets = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objets()?;
    // Les garanties : ce que la paie qui finit cotise, et chaque paie de l'engagement avant elle.
    let mut ids: Vec<IdDeCotisation> = p.lignes.iter().map(|l| l.id.clone()).collect();
    for o in objets.iter().filter(|o| !o.est_non_actif() && o.carte().salarie.as_ref() == Some(&p.salarie.id) && o.carte().numero.as_ref() == Some(numero)) {
        for paie in crate::paies::presentes(racine, o)?.into_values().filter_map(|c| c.ecrite().cloned()) {
            ids.extend(paie.paie.lignes.into_iter().map(|l| l.id));
        }
    }
    // Une garantie de prevoyance : une ligne que la pile de la paie range avec la prevoyance (`garanties_de_prevoyance`).
    let garanties = crate::calcul::garanties_de_prevoyance(ctx, p)?;
    let prevoyance = ids.iter().any(|i| garanties.contains(i));
    let fin = droit::bareme::jours_du_contrat(&p.engagement.contrat(), p.engagement.mois)?.fin();
    let dispense = p.engagement.nat()?.au_mois().and_then(|au| p.salarie.permanent.ouvrir(&au).dispense_de_sante()).is_some_and(|d| d.couvre(&fin));
    let sante = ids.iter().any(|i| *i == MUTUELLE) && !dispense;
    if !prevoyance && !sante {
        return Ok(None);
    }
    Ok(Some(Portabilite { prevoyance, sante }))
}
