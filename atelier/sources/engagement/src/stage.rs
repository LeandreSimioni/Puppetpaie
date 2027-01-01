//! LA PAIE D'UN STAGIAIRE : la gratification de ses heures de presence, en deux lignes, celle de la franchise, qui ne cotise
//! pas, et celle de ce qui la depasse (`droit::stage` ; Urssaf, « Accueillir un stagiaire étudiant »,
//! `atelier/reference/sources/apprentissage-et-stages/urssaf-accueillir-un-stagiaire-etudiant-20260612.txt`).

use std::collections::BTreeSet;

use droit::catalogue::RubriqueDuMois;
use droit::contexte::Contexte;
use droit::plafond::JoursSansRemuneration;
use socle::date::{Jour, Periode};
use socle::echec::R;
use socle::grandeurs::{courte, Heures, Jours, Montant, Par};
use socle::mois::Mois;

use crate::calcul::Paie;
use crate::conges::{qui, salarie_de};
use droit::avis::{textes, Avis};
use droit::{detail, dit};
use crate::ligne::PaiementDeLigne;
use crate::saisie::Carte;
use crate::variables::VariablesDeLaCompagnie;
use crate::LignePaie;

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
    Ok(l.soumis.vraie() && matches!(ctx.lu.catalogues()?.rubrique(&l.code, &ctx.lue_au)?.nature, N::Salaire | N::Prime | N::AvantageNature))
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
            if RubriqueDuMois::dans_la_franchise(&l.code) || recompense(ctx, l)? {
                total.gratification += l.montant;
            }
            if !RubriqueDuMois::GratificationDeStage.nomme(&l.code) {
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
pub(crate) fn gratification_minimale(ctx: &Contexte, jour: &Jour) -> R<Par<Montant, Heures>> {
    let plafond = ctx.plafond_securite_sociale(jour.annee())?.horaire();
    Ok(droit::grammaire::calculs()?.mesures.stage.franchise_horaire(plafond.montant()).au_centime())
}

/// LES JOURS OU LE STAGIAIRE EST PRESENT dans `periode` : les jours que sa fiche programme, sans les feries que la compagnie
/// chome (« le nombre d'heures de présence effective de votre stagiaire », l. 113).
fn jours_de_presence(ctx: &Contexte, jours: &droit::conges::JoursTravailles, periode: &Periode) -> R<Jours> {
    let chomes = droit::feries::chomes_entre(periode, ctx.entreprise.feries_chomes())?;
    Ok(jours.jours_entre(periode) - Jours::du_compte(socle::compte::Compte::de(chomes.iter().filter(|(j, _)| jours.travaille(j)))))
}

/// LES LIGNES `lignes`, LEURS AVANTAGES EN NATURE DANS LA FRANCHISE a hauteur de ce qu'elle laisse (`reste`), dans l'ordre de la
/// carte ; ce qui la depasse cotise. Quand la gratification est obligatoire, elle ne laisse rien : « Les sommes
/// correspondantes aux avantages en nature [...] ne sont pas exonérées au titre de la franchise » ; sinon ils « sont pris en
/// compte dans l'appréciation du montant de la franchise » (Urssaf, l. 210-216).
fn avantages_dans_la_franchise(au: &droit::natures::AuMois, lignes: Vec<LignePaie>, mut reste: Montant) -> Vec<LignePaie> {
    let mut out = Vec::new();
    for l in lignes {
        match l {
            LignePaie::AvantageEnNature(crate::ligne::AvantageEnNature { rubrique, montant: Some(m), genre }) if reste > Montant::ZERO && m > Montant::ZERO => {
                let dedans = m.min(reste);
                reste -= dedans;
                out.push(LignePaie::avantage_dans_la_franchise(au, dedans, genre));
                if m > dedans {
                    out.push(LignePaie::AvantageEnNature(crate::ligne::AvantageEnNature { rubrique, montant: Some(m - dedans), genre }));
                }
            }
            autre => out.push(autre),
        }
    }
    out
}

/// LES LIGNES DU MOIS `mois` DU STAGE `e` (`conges::lignes_du_mois`) : ses heures de presence a la gratification d'une heure,
/// dans la franchise puis au-dela, et les lignes de la carte (ses frais, ses avantages en nature).
pub(crate) fn lignes_du_mois(
    ctx: &Contexte, au: &droit::natures::AuMois, e: &Carte, mois: Mois,
) -> R<crate::conges::LignesDUnMois> {
    let qui = qui(ctx, e);
    let Some(contrat) = e.contrat()? else {
        return Err(socle::refus!("{} : saisissez la date de début de son stage, celle de la convention signée, sous « Contrat ».", qui));
    };
    let taux = e.gratification_horaire.ok_or_else(|| crate::carte::manque(crate::saisie::Champ::GratificationHoraire))?;
    let presence = crate::contrat_dans_le_mois(&contrat, mois, &qui)?;
    let programme = droit::conges::JoursTravailles::de_la_fiche(&ctx.fiche_de(salarie_de(e)?)?, au)?;
    let calculs = droit::grammaire::calculs()?;
    let regles = &calculs.mesures.stage;
    let mut avis = Vec::new();
    let jours = match e.jours {
        Some(j) => j,
        None => jours_de_presence(ctx, &programme, &presence)?,
    };
    let heures = match e.heures_de_presence {
        Some(h) => h,
        None => {
            let h = regles.heures_de(jours);
            avis.push(
                Avis::info(dit!("{} jours de présence, soit {} h.", socle::texte::virgule(jours), socle::texte::virgule(h)), &textes()?.stage_en_jours)
                    .en_detail(detail!("Un jour absent, ou une autre durée : écrivez ses heures dans « Heures de présence ce mois ».")),
            );
            h
        }
    };
    let minimum = gratification_minimale(ctx, &mois.premier_jour())?;
    // La duree du stage entier, que la convention de stage date (C. educ. L. 124-6 et L. 124-5) : sans fin dite, elle ne se
    // juge pas.
    let mut facultative = false;
    if let Some(stage) = contrat.fermee() {
        let duree = regles.heures_de(jours_de_presence(ctx, &programme, &stage)?);
        facultative = !regles.gratification_obligatoire(duree);
        if taux < minimum && !facultative {
            avis.push(Avis::avertir(
                dit!("Ce stage de {} h doit être gratifié : au moins {} par heure de présence.", socle::texte::virgule(duree), socle::texte::euros_du_taux(minimum)),
                regles.textes_de_la_gratification(),
            ));
        }
        if regles.trop_long(duree) {
            avis.push(Avis::avertir(
                dit!("Ce stage dure {} h : c'est {} h au plus par année d'enseignement.", socle::texte::virgule(duree), socle::texte::virgule(regles.duree_au_plus())),
                regles.texte_de_la_duree(),
            ));
        }
    }
    let ligne = |rubrique: RubriqueDuMois, taux: Par<Montant, Heures>| LignePaie::du_mois(au, rubrique, PaiementDeLigne::Heures(courte(heures), courte(taux)));
    let mut lignes = vec![ligne(RubriqueDuMois::GratificationDeStage, taux.min(minimum))];
    if taux > minimum {
        lignes.push(ligne(RubriqueDuMois::GratificationDeStageAuDela, taux - minimum));
    }
    if let Some(l) = &e.lignes {
        let autres = crate::frais_au_dela(crate::entrees_des_frais(ctx, e, l.clone(), mois, &qui)?)?;
        let reste = if facultative { (heures * minimum).au_centime() - (heures * taux.min(minimum)).au_centime() } else { Montant::ZERO };
        lignes.extend(avantages_dans_la_franchise(au, autres, reste));
    }
    Ok(crate::conges::LignesDUnMois { lignes, des_periodes: Vec::new(), avis, jours_travailles: jours, sans_remuneration: JoursSansRemuneration::aucun() })
}
