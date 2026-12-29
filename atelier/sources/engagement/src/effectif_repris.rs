//! L'EFFECTIF D'UNE ANNEE D'AVANT PUPPETPAIE, D'APRES SES PAIES REPRISES : l'import l'ecrit dans `config/effectifs.json`
//! (`envois::releve_retours::poser_les_repris`), sous ce que l'Urssaf a renvoye en 118 et ce que la compagnie a dit, qui
//! l'emportent. Le calcul est celui de L. 130-1 et R. 130-1 du code de la securite sociale (`droit::effectif`, le meme que
//! l'Urssaf simulee) ; ce module ne dit que les contrats que les pieces reprises portent, chaque paie versee
//! (`importe::PaieVersee`) sous le contrat qu'elle paie. Une piece reprise est juste a priori : ce qu'elle dit se prend
//! (Léandre, 20/12/2026 : « les calculs nous orientent vers plus de 11 on suppose plus de 11 ») ; une annee qui ne se
//! compte pas reste inconnue, et compte sous le seuil (`EffectifsParAnnee::atteint`).

use std::collections::{BTreeMap, BTreeSet};

use droit::contexte::{Contexte, IdSalarie};
use droit::effectif::{ContratDansLEffectif, TempsDansLEffectif};
use droit::fiche::Lue as _;
use droit::natures::{ModaliteDuTempsDeTravail, QuotiteDuContrat};
use socle::date::PeriodeOuverte;
use socle::echec::R;
use socle::grandeurs::{Effectif, Heures, NombreDeMois, Par};
use socle::mois::{Annee, Graphie, Mois};

use crate::importe::{Importe, PaieVersee};

/// LES HEURES PAR MOIS DU CONTRAT `contrat` que paie `p`, le mois `mois` (S21.G00.40.013, en heures) : celles que
/// l'engagement dit (la case « Heures par mois », `importation-nature`), sinon la quotite que la DSN deposee declare,
/// sinon, d'un mois que le contrat et le bulletin paient entier et sans DSN, la duree du travail que le bulletin imprime
/// en en-tete (« le nombre d'heures de travail auquel le salaire se rapporte », C. trav. R. 3243-1, 5° : la lecture que
/// le glossaire, `Heures`, ne permet qu'a cette condition, comme la comparaison, `ecarts::salaire_et_heures`). Les heures
/// d'une ligne de salaire sont celles que le mois paie : elles ne disent pas la duree du contrat.
fn heures_du_contrat(i: &Importe, contrat: PeriodeOuverte, mois: Mois, p: &PaieVersee) -> R<Option<Par<Heures, NombreDeMois>>> {
    let declarees = match p.quotite {
        Some(QuotiteDuContrat::Heures(h)) => Some(h),
        Some(QuotiteDuContrat::Jours(_)) | None => None,
    };
    let entier = p.contrat.d_un_bulletin() && crate::ecarts::couvre_le_mois(Some(contrat), mois) && crate::ecarts::couvre_le_mois(p.periode, mois);
    Ok(match i.objet().carte().quotite_contrat.or(declarees) {
        Some(h) => Some(h),
        None => p.duree_du_travail.filter(|_| entier).map(droit::natures::heures_d_une_piece).transpose()?,
    })
}

/// LE CONTRAT QUE PAIE `p`, LE MOIS `mois`, tel que l'effectif le compte (`droit::effectif::ContratDansLEffectif`).
///
/// Sa nature d'abord, puis son motif de recours (celui de l'engagement ou de la DSN, sinon celui que la nature fixe ; un
/// CDI n'en a pas) : un CDD qui remplace un absent ne compte pas, et son temps de travail ne se lit pas.
///
/// SES DATES (R. 130-1, II, quatrieme alinea : « à due proportion du nombre de jours du mois pendant lequel elles ont été
/// employées ») : celles du contrat (`Importe::contrat_de_la_paie`). Le contrat d'un permanent ne se compte que du mois
/// paye : des mois d'apres, les pieces ne disent rien. Les autres (le CDDU) ont leurs dates d'une DSN deposee
/// (S21.G00.40.001, .010) ou d'une AEM (le contrat imprime, `import::aem_lu`) ; connu par son seul bulletin, le contrat a
/// les dates que l'import lui donne partout, la periode que le bulletin imprime (`Importe::contrat_de_la_paie`) (Léandre,
/// 18/11/2026 : « j'ai donné tous les bulletins de paie, il devrait prendre ça comme acquis »).
///
/// SON TEMPS DE TRAVAIL (troisieme alinea) : temps plein ou partiel au sens de L. 3123-1 du code du travail ; a temps
/// partiel, ses heures par mois (`heures_du_contrat`) sur la plus courte de la duree de reference et de la duree legale,
/// comme `Engagement::modalite_temps_travail` le dit. Le CDDU, que sa nature dit « salarié non concerné » par
/// la modalite du temps de travail (S21.G00.40.014 = 99, `contrats-base.json`) : `droit::en_attente::UsageDansLEffectif`.
///
/// Refus, qui nomme le salarie : ce qu'aucune piece ne dit et dont le compte depend.
fn contrat_repris(ctx: &Contexte, i: &Importe, mois: Mois, p: &PaieVersee) -> R<ContratDansLEffectif<IdSalarie>> {
    let cle = i.cle_ecrite()?;
    let qui = ctx.nomme(&cle);
    let Some(nature) = i.nature() else {
        return Err(socle::refus!("la nature du contrat de {} (CDI ou CDD) reste à dire : un CDD qui remplace un salarié absent ne compte pas", qui));
    };
    let nat = nature.proprietes()?;
    let motif_recours = i.motif_recours().or(nat.motif_recours_fixe());
    if motif_recours.is_none() && !nat.duree_indeterminee {
        return Err(socle::refus!("aucune pièce ne dit le motif de recours du {} de {} : un CDD qui remplace un salarié absent ne compte pas", nat.libelle, qui));
    }
    let Some(contrat) = i.contrat_de_la_paie(p)? else {
        return Err(socle::refus!("ni l'engagement repris ni la paie {} ne disent le début du contrat de {}", socle::texte::de(&mois.libelle(Graphie::Accentuee)), qui));
    };
    let periode: PeriodeOuverte = match contrat.fin() {
        Some(_) => contrat,
        None => crate::contrat_dans_le_mois(&contrat, mois, &qui)?.into(),
    };
    let carte = i.objet().carte();
    let temps = || {
        match nat.modalite_fixee().or(carte.modalite_temps_travail) {
            Some(ModaliteDuTempsDeTravail::NonConcerne) => {
                return Ok(droit::regles::regles()?.en_attente.usage_dans_l_effectif.temps.fait(|c| match c {
                    droit::en_attente::TempsDUnContratDUsage::Entier => TempsDansLEffectif::PLEIN,
                }));
            }
            Some(m) if m != ModaliteDuTempsDeTravail::TempsPartiel => return Ok(TempsDansLEffectif::PLEIN),
            Some(_) | None => {}
        }
        let Some(heures) = heures_du_contrat(i, contrat, mois, p)? else {
            return Err(socle::refus!(
                "aucune pièce {} ne dit les heures par mois du contrat de {} : la DSN les déclare ; la « Durée du travail » d'un bulletin ne les dit que d'un mois qu'il paie entier",
                socle::texte::de(&mois.libelle(Graphie::Accentuee)),
                qui
            ));
        };
        let legale = nat.quotite_reference_defaut().ok_or_else(|| socle::echec::livree(&droit::natures::BASE, &format!("{}.quotite_reference_defaut", nat.libelle)))?;
        let reference = match carte.quotite_reference {
            Some(r) if r < legale => r,
            Some(_) | None => legale,
        };
        TempsDansLEffectif::partiel(QuotiteDuContrat::Heures(heures), QuotiteDuContrat::Heures(reference)).map_err(|e| e.reformuler(|m| format!("le contrat de {} : {}", qui, m)))
    };
    ContratDansLEffectif::de(cle, periode, motif_recours, nat.dispositif()?, temps)
}


/// LES EFFECTIFS QUE LES PAIES REPRISES DONNENT, annee par annee : celles d'une paie reprise d'un ancien logiciel. Une
/// annee n'en a pas :
/// - quand un engagement d'ici touche un de ses mois : ses paies faites dans PuppetPaie ne sont pas des paies reprises,
///   et la moyenne des seules paies reprises ne serait pas celle de l'annee ;
/// - quand une de ses paies a un contrat qui ne se compte pas (`contrat_repris`) ;
/// - quand c'est l'annee de la premiere embauche dite, et que le mois de cette embauche n'a pas de paie reprise : pour
///   cette annee-la, L. 130-1, I, troisieme alinea, ne demande pas une moyenne mais l'effectif present le dernier jour de
///   ce mois (`droit::effectif::effectif_au_jour`) ;
/// - quand la premiere embauche n'est pas dite et que c'est l'annee de la plus ancienne paie reprise : elle est peut-etre
///   celle de la premiere embauche, qui ne se compte pas en moyenne (les annees d'apres ne le sont pas : un salarie y
///   etait deja paye) ;
/// - quand elle n'est pas finie : l'effectif annuel est celui d'une annee civile entiere (L. 130-1, I).
///
/// Sinon, l'effectif de chaque mois compte chaque contrat repris qui le touche (`droit::effectif::effectif_du_mois`) ; la
/// moyenne ne prend que les mois dont une paie est reprise : un mois sans paie reprise n'est pas un mois sans salarie
/// (R. 130-1, I). Une panne remonte.
pub fn effectifs_repris(ctx: &Contexte) -> R<BTreeMap<Annee, Effectif>> {
    let objets = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objets()?;
    let importes: Vec<Importe> = objets.iter().filter(|o| !o.est_non_actif()).filter_map(|o| Importe::de(o.clone())).collect();
    // Chaque paie reprise, sous son contrat ; ce qui ne se compte pas, l'annee de sa paie.
    let mut contrats: Vec<ContratDansLEffectif<IdSalarie>> = Vec::new();
    let mut manques: BTreeSet<Annee> = BTreeSet::new();
    let mut repris: BTreeSet<Mois> = BTreeSet::new();
    // Un stagiaire n'est pas un salarie (Urssaf, « Accueillir un stagiaire étudiant » : exclu du decompte).
    for i in importes.iter().filter(|i| i.nature() != Some(droit::natures::NatureDeContrat::Stage)) {
        for (mois, p) in i.paies() {
            repris.insert(*mois);
            match contrat_repris(ctx, i, *mois, p) {
                Ok(c) => contrats.push(c),
                Err(e) if e.dit_un_manque() => {
                    manques.insert(mois.annee());
                }
                Err(e) => return Err(e),
            }
        }
    }
    let premiere = ctx.entreprise.premiere_embauche.dite().copied();
    let annees: BTreeSet<Annee> = repris.iter().copied().map(Mois::annee).filter(|a| *a < ctx.aujourdhui.annee()).collect();
    let plus_ancienne = repris.iter().next().map(|m| m.annee());
    let mut out = BTreeMap::new();
    for an in annees.into_iter().filter(|a| !manques.contains(a)) {
        // Les mois que la saisie d'ici touche.
        let mut ici = false;
        for m in an.les_mois() {
            for o in &objets {
                ici = ici || o.couvre(m)?;
            }
        }
        if ici {
            continue;
        }
        let valeur = match premiere {
            // L'ANNEE DE LA PREMIERE EMBAUCHE (L. 130-1, I, troisieme alinea) : l'effectif present le dernier jour du mois
            // de cette embauche.
            Some(j) if j.annee() == an => {
                let m = j.mois_civil();
                let arrondi = droit::regles::regles()?.arrondis.effectif.a;
                repris.contains(&m).then(|| arrondi.de(droit::effectif::effectif_au_jour(m.dernier_jour(), &contrats)))
            }
            None if Some(an) == plus_ancienne => None,
            Some(_) | None => {
                let par_mois = an.les_mois().into_iter().filter(|m| repris.contains(m)).map(|m| droit::effectif::effectif_du_mois(m, &contrats)).collect::<R<Vec<_>>>()?;
                droit::effectif::effectif_annuel(par_mois)?
            }
        };
        out.extend(valeur.map(|v| (an, v)));
    }
    Ok(out)
}
