//! LA PAIE D'UN STAGIAIRE : la gratification de ses heures de presence, en deux lignes, celle de la franchise, qui ne cotise
//! pas, et celle de ce qui la depasse (`droit::stage` ; Urssaf, « Accueillir un stagiaire étudiant »,
//! `atelier/reference/sources/apprentissage-et-stages/urssaf-accueillir-un-stagiaire-etudiant-20260612.txt`).

use std::collections::BTreeSet;

use droit::catalogue::RubriqueDuMois;
use droit::contexte::Contexte;
use droit::plafond::JoursSansRemuneration;
use socle::date::{Jour, Periode};
use socle::echec::R;
use socle::grandeurs::{courte, Heures, Jours, Montant, MontantUnitaire};
use socle::mois::Mois;

use crate::calcul::Paie;
use crate::conges::{avertir, info, qui, salarie_de};
use crate::ligne::PaiementDeLigne;
use crate::saisie::Carte;
use crate::variables::VariablesDeLaCompagnie;
use crate::{Avis, LignePaie};

/// CE QUE L'ATTESTATION DE STAGE DIT : « la durée effective totale du stage et le montant total de la gratification versée »
/// (Urssaf, « Accueillir un stagiaire étudiant », l. 71-72 ; C. educ. D. 124-9, que cite le BOSS, montant net social, Q 11).
pub struct TotalDuStage {
    pub heures: Heures,
    pub gratification: Montant,
}

/// La ligne `l` recompense-t-elle le stage au-dela de la franchise : du salaire, une prime, un avantage en nature ? Un frais
/// rembourse n'en est pas, ni sa part au-dela de sa limite, une indemnite.
fn recompense(ctx: &Contexte, l: &crate::calcul::LigneBrut) -> R<bool> {
    use droit::catalogue::NatureDeRubrique as N;
    Ok(l.soumis && matches!(ctx.lu.catalogues()?.rubrique(&l.code, &ctx.lue_au)?.nature, N::Salaire | N::Prime | N::AvantageNature))
}

/// LE TOTAL DU STAGE QUE FINIT LA PAIE `p` : elle, et les paies validees de chaque mois d'avant depuis son debut. Un mois
/// qui n'a pas la sienne, ou que l'ancien logiciel a paye (ses pieces ne disent pas les heures de presence), se refuse en
/// se nommant : l'attestation serait fausse.
pub fn total_du_stage(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, p: &Paie) -> R<TotalDuStage> {
    let e = &p.engagement;
    let mut paies = vec![p.clone()];
    let avant: BTreeSet<Mois> = e.contrat().debut().mois_civil().jusqu_a(e.mois).into_iter().filter(|m| *m != e.mois).collect();
    if !avant.is_empty() {
        let v = crate::variables::panier(ctx, compagnie, &p.salarie.id, avant.clone());
        for m in avant {
            let siennes: Vec<Paie> = v.validees(m)?.into_iter().filter(|q| q.engagement.numero == e.numero).collect();
            if siennes.is_empty() {
                return Err(socle::refus!(
                    "L'attestation de stage dit les heures et la gratification de tout le stage, et {} n'a pas de paie validée ici : validez ce mois. S'il a été payé dans un autre logiciel, écrivez l'attestation à la main.",
                    m.libelle(socle::mois::Graphie::Accentuee)
                ));
            }
            paies.extend(siennes);
        }
    }
    let mut total = TotalDuStage { heures: Heures::ZERO, gratification: Montant::ZERO };
    for q in &paies {
        for l in &q.remuneration {
            // Ce qui recompense le stage : la gratification, dans la franchise et au-dela, un avantage en nature (« la fraction
            // de la gratification, en espèces ou en nature », fiche net-entreprises 1332), une prime ; jamais un frais
            // rembourse (`recompense`).
            let franchise = RubriqueDuMois::GratificationDeStage.nomme(&l.code);
            if franchise || recompense(ctx, l)? {
                total.gratification += l.montant;
            }
            if !franchise {
                continue;
            }
            let PaiementDeLigne::Heures(h, _) = l.paiement else {
                return Err(socle::echec::paie_illisible("remuneration"));
            };
            total.heures += h;
        }
    }
    Ok(total)
}

/// LA GRATIFICATION D'UNE HEURE DE STAGE AU MINIMUM quand elle est obligatoire, qui est aussi la franchise d'une heure, au
/// plafond horaire de l'annee de `jour`.
pub(crate) fn gratification_minimale(ctx: &Contexte, jour: &Jour) -> R<MontantUnitaire> {
    let plafond = ctx.plafond_securite_sociale(jour.annee())?.horaire();
    Ok(droit::stage::regles()?.franchise_horaire(plafond).au_centime())
}

/// LES JOURS OU LE STAGIAIRE EST PRESENT dans `periode` : les jours que sa fiche programme, sans les feries que la compagnie
/// chome (« le nombre d'heures de présence effective de votre stagiaire », l. 113).
fn jours_de_presence(ctx: &Contexte, jours: &droit::conges::JoursTravailles, periode: &Periode) -> R<Jours> {
    let chomes = droit::feries::chomes_entre(periode, ctx.entreprise.feries_chomes())?;
    Ok(jours.jours_entre(periode) - Jours::de_dates(chomes.iter().filter(|(j, _)| jours.travaille(j)).count()))
}

/// LES LIGNES DU MOIS `mois` DU STAGE `e` (`conges::lignes_du_mois`) : ses heures de presence a la gratification d'une heure,
/// dans la franchise puis au-dela, et les lignes de la carte (ses frais).
pub(crate) fn lignes_du_mois(
    ctx: &Contexte, au: &droit::natures::AuMois, e: &Carte, mois: Mois,
) -> R<(Vec<LignePaie>, Vec<Avis>, Option<Jours>, Option<JoursSansRemuneration>)> {
    let qui = qui(ctx, e);
    let Some(contrat) = e.contrat()? else {
        return Err(socle::refus!("{} : saisissez la date de début de son stage, celle de la convention signée, sous « Contrat ».", qui));
    };
    let taux = e.gratification_horaire.ok_or_else(|| socle::fichiers::absent("gratification_horaire"))?;
    let presence = crate::contrat_dans_le_mois(&contrat, mois, &qui)?;
    let programme = droit::conges::JoursTravailles::de_la_fiche(&ctx.fiche_de(salarie_de(e)?)?, au)?;
    let regles = droit::stage::regles()?;
    let mut avis = Vec::new();
    let jours = match e.jours {
        Some(j) => j,
        None => jours_de_presence(ctx, &programme, &presence)?,
    };
    let heures = match e.heures_de_presence {
        Some(h) => h,
        None => {
            let h = regles.heures_de(jours);
            avis.push(info(format!(
                "{} : {} jours de présence, soit {} h. Un jour absent ou une autre durée : écrire ses heures dans « Heures de présence ce mois ».",
                qui,
                socle::texte::virgule(jours),
                socle::texte::virgule(h)
            )));
            h
        }
    };
    let minimum = gratification_minimale(ctx, &mois.premier_jour())?;
    // La duree du stage entier, que la convention de stage date (C. educ. L. 124-6 et L. 124-5) : sans fin dite, elle ne se
    // juge pas.
    if let Some(stage) = contrat.fermee() {
        let duree = regles.heures_de(jours_de_presence(ctx, &programme, &stage)?);
        if taux < minimum && regles.gratification_obligatoire(duree) {
            avis.push(avertir(format!(
                "{} : son stage dure {} h, plus de deux mois : la gratification est obligatoire, au moins {} par heure de présence (code de l'éducation, L. 124-6).",
                qui,
                socle::texte::virgule(duree),
                socle::texte::euros_du_taux(minimum)
            )));
        }
        if regles.trop_long(duree) {
            avis.push(avertir(format!(
                "{} : son stage dure {} h ; un stage ne dépasse pas six mois par année d'enseignement, soit {} h (code de l'éducation, L. 124-5).",
                qui,
                socle::texte::virgule(duree),
                socle::texte::virgule(regles.duree_au_plus())
            )));
        }
    }
    let ligne = |rubrique: RubriqueDuMois, taux: MontantUnitaire| LignePaie::du_mois(au, rubrique, PaiementDeLigne::Heures(courte(heures), courte(taux)));
    let mut lignes = vec![ligne(RubriqueDuMois::GratificationDeStage, taux.min(minimum))];
    if taux > minimum {
        lignes.push(ligne(RubriqueDuMois::GratificationDeStageAuDela, taux - minimum));
    }
    if let Some(l) = &e.lignes {
        lignes.extend(crate::frais_au_dela(crate::entrees_des_frais(ctx, e, l.clone(), mois, &qui)?)?);
    }
    Ok((lignes, avis, Some(jours), Some(JoursSansRemuneration::aucun())))
}
