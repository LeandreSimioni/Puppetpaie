//! LES HEURES EN PLUS D'UN SALARIE PAYE AU MOIS : les heures supplementaires d'un temps plein (C. trav. L3121-28 : toute
//! heure au-dela de la duree legale), les heures complementaires d'un temps partiel (L3123-20). Leur majoration se lit
//! dans la convention de la compagnie (`clauses-conventionnelles-base.json`, `heures_supplementaires`,
//! `heures_complementaires`), a defaut dans la loi (`permanents-base.json`, `heures_en_plus`) : L3121-33, I, 1° et
//! L3123-21 donnent la main a l'accord, L3121-36 et L3123-29 disent le taux « a defaut ». Ce qui suit les heures (la
//! reduction de cotisations salariales de L241-17, la deduction patronale de L241-18 et L241-18-1, l'exoneration
//! d'impot de 81 quater) se lit ici aussi ; l'engagement en fait les lignes et les montants (`engagement::heures_en_plus`).
//! Textes : `atelier/reference/sources/code-du-travail/articles-20261102.md`,
//! `code-de-la-securite-sociale/articles-20261102.md`, `code-general-des-impots/articles-20261102.md`,
//! `kali-1285-titre-vi-duree-du-travail-20261102.md`, `kali-3090-titre-viii-duree-du-travail-20261102.md`,
//! `boss/boss-heures-supplementaires-20260601.txt`.

use crate::avis::{texte_de, Avis};
use crate::dit;
use socle::echec::R;
use socle::grandeurs::{Heures, Montant, MontantUnitaire, Taux};
use socle::texte::virgule;

/// Des heures a une majoration.
#[derive(Debug, Clone, PartialEq)]
pub struct Palier {
    pub heures: Heures,
    pub majoration: Taux,
}

/// Les heures du mois reparties par majoration, et ce qu'il y a a en dire (un contingent, un plafond depasse).
///
/// Heures en plus d'un mois, réparties par majoration : les heures supplémentaires d'un temps plein, complémentaires
/// d'un temps partiel ; un palier : des heures à une majoration, un taux que le taux horaire du contrat prend en plus
/// de lui-même ; `permanents::HeuresEnPlus`, `clauses::HeuresSupplementaires` ; la loi et la convention les lisent en
/// grandeurs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reparties {
    pub paliers: Vec<Palier>,
    pub avis: Vec<Avis>,
}

/// La loi, a defaut d'accord (`permanents-base.json`, `heures_en_plus`).
fn loi() -> R<crate::permanents::HeuresEnPlus> {
    Ok(crate::permanents::regles()?.heures_en_plus.clone())
}

/// Ce que la convention `idcc` dit des heures supplementaires, s'il est releve.
fn supplementaires_de_la_convention(idcc: Option<&crate::fiche::Idcc>) -> R<Option<crate::clauses::HeuresSupplementaires>> {
    Ok(crate::clauses::releve(idcc)?.and_then(|c| c.heures_supplementaires))
}

/// LA CONVENTION FIXE-T-ELLE LES PALIERS DES HEURES SUPPLEMENTAIRES ? Sinon la loi : 25 % pour les huit premieres
/// heures de la semaine, 50 % au-dela (L3121-36), et le mois ne dit pas lesquelles sont au-dela de la huitieme d'une
/// semaine (elles se decomptent par semaine, L3121-29) : la carte le demande (`heures_supplementaires_a_50`).
pub fn paliers_conventionnels(idcc: Option<&crate::fiche::Idcc>) -> R<bool> {
    Ok(supplementaires_de_la_convention(idcc)?.is_some_and(|c| c.paliers_annuels.is_some()))
}

/// LES HEURES SUPPLEMENTAIRES DU MOIS, par majoration. `heures` : celles du mois ; `a_50` : celles d'entre elles qui
/// passent la huitieme d'une semaine (la loi seule les lit) ; `deja` : celles des mois d'avant dans l'annee, que les
/// paliers annuels d'une convention et son contingent comptent (1285, VI.9 et VI.12).
pub fn supplementaires(idcc: Option<&crate::fiche::Idcc>, heures: Heures, a_50: Heures, deja: Heures) -> R<Reparties> {
    let mut r = Reparties::default();
    if heures <= Heures::ZERO {
        return Ok(r);
    }
    let conv = supplementaires_de_la_convention(idcc)?;
    match conv.as_ref().and_then(|c| c.paliers_annuels.as_ref().map(|p| (c, p))) {
        Some((c, paliers)) => {
            // Les paliers annuels de la convention : la n-ieme heure de l'annee prend la majoration de son palier ; au-dela
            // du dernier palier (le contingent), `au_dela_du_contingent`.
            let mut debut = Heures::ZERO;
            let mut reste = heures;
            let mut rang = deja;
            for p in paliers.iter() {
                let fin = debut + p.heures;
                let ici = (fin - rang).max(Heures::ZERO).min(reste);
                if ici > Heures::ZERO {
                    ajouter(&mut r.paliers, ici, p.majoration);
                    reste -= ici;
                    rang += ici;
                }
                debut = fin;
            }
            if reste > Heures::ZERO {
                let au_dela = c.au_dela_du_contingent.ok_or_else(|| socle::echec::livree(&crate::clauses::FICHIER, "heures_supplementaires.au_dela_du_contingent"))?;
                ajouter(&mut r.paliers, reste, au_dela);
            }
        }
        None => {
            if a_50 > heures {
                return Err(socle::refus!(
                    "{} heures supplémentaires au-delà de la huitième d'une semaine, pour {} heures supplémentaires dans le mois : \
                     les premières sont une part des secondes. Rien n'est calculé.",
                    virgule(a_50), virgule(heures)
                ));
            }
            let (premier, second) = loi()?.heures_supplementaires.paliers_hebdomadaires;
            ajouter(&mut r.paliers, heures - a_50, premier.majoration);
            ajouter(&mut r.paliers, a_50, second.majoration);
        }
    }
    if let Some(contingent) = conv.as_ref().and_then(|c| c.contingent_annuel).filter(|c| !c.est_nul()) {
        if deja + heures > contingent {
            let convention = conv.as_ref().map(|c| &c.source).ok_or_else(|| socle::echec::livree(&crate::clauses::FICHIER, "heures_supplementaires"))?;
            r.avis.push(
                Avis::avertir(
                    dit!("{} heures supplémentaires cette année, pour {} au plus dans votre convention : donnez du repos en échange.", virgule(deja + heures), virgule(contingent)),
                    &crate::avis::textes()?.au_dela_du_contingent,
                )
                .et_selon(texte_de(convention, &crate::clauses::FICHIER, "heures_supplementaires")?)
                .en_detail(crate::detail!("Ce repos se prend hors de la paie.")),
            );
        }
    }
    Ok(r)
}

/// CE QUI FONDE LA MAJORATION DES HEURES EN PLUS : la loi, et la convention `idcc` quand elle en dit une.
pub fn textes(idcc: Option<&crate::fiche::Idcc>, partiel: bool) -> R<crate::avis::Selon> {
    use crate::{clauses::FICHIER, permanents::BASE};
    let (loi, releve) = (loi()?, crate::clauses::releve(idcc)?);
    let (de_la_loi, de_la_convention) = match partiel {
        true => (texte_de(&loi.heures_complementaires.source, &BASE, "heures_en_plus.heures_complementaires")?, releve.and_then(|c| c.heures_complementaires).map(|c| c.source)),
        false => (texte_de(&loi.heures_supplementaires.source, &BASE, "heures_en_plus.heures_supplementaires")?, releve.and_then(|c| c.heures_supplementaires).map(|c| c.source)),
    };
    let selon = crate::avis::Selon::from(de_la_loi);
    Ok(match &de_la_convention {
        Some(source) => selon.avec(texte_de(source, &FICHIER, "heures_en_plus")?),
        None => selon,
    })
}

/// UNE LIGNE DE LA RUBRIQUE `r` ENTRE-T-ELLE DANS LE TAUX HORAIRE DES HEURES EN PLUS ? Le BOSS (heures supplementaires,
/// § 310) prend « l'ensemble de la rémunération assujettie à prélèvements sociaux [...] à l'exclusion des primes qui ne
/// sont pas la contrepartie du temps de travail ou de présence effective », « sans tenir compte des heures
/// supplémentaires ni de leur rémunération » : une prime ou un avantage en nature soumis, et la majoration d'heures que
/// le salaire paie deja (la nuit), sauf ceux que la donnee ecarte (`permanents::TauxHoraire::hors`). INFERENCE : une ligne
/// de salaire qui compte ses heures a elle (un cachet, une heure, une representation en plus) paie ce temps-la ; ni elle ni
/// ses heures n'entrent dans le taux du contrat. Une copie de la compagnie suit son originale.
pub fn dans_le_taux_horaire(r: &crate::catalogue::Rubrique) -> R<bool> {
    use crate::catalogue::NatureDeRubrique as N;
    let d_un_travail_du_mois = match r.nature {
        N::Prime | N::AvantageNature => true,
        N::Salaire => r.heures_deja_comptees,
        _ => false,
    };
    Ok(d_un_travail_du_mois && r.soumis && !loi()?.taux_horaire.hors.contains(&r.regle()))
}

/// CE QUI FONDE LE TAUX HORAIRE DES HEURES EN PLUS (`dans_le_taux_horaire`).
pub fn texte_du_taux_horaire() -> R<crate::avis::Selon> {
    Ok(texte_de(&loi()?.taux_horaire.source, &crate::permanents::BASE, "heures_en_plus.taux_horaire")?.into())
}

/// LES HEURES COMPLEMENTAIRES DU MOIS, par majoration, sur un contrat de `contrat` heures par mois. La loi (L3123-29) :
/// 10 % dans le dixieme des heures du contrat, 25 % jusqu'au tiers ; une convention qui ne fixe pas d'autre taux la
/// laisse (1285, VI.13 bis : 25 % au-dela du dixieme, rien dans le dixieme). Le plafond : le dixieme sans accord
/// (L3123-28), le tiers quand la convention le permet ; au-dela, un avis.
pub fn complementaires(idcc: Option<&crate::fiche::Idcc>, heures: Heures, contrat: Heures) -> R<Reparties> {
    let mut r = Reparties::default();
    if heures <= Heures::ZERO {
        return Ok(r);
    }
    let hc = loi()?.heures_complementaires;
    let mut debut = Heures::ZERO;
    let mut reste = heures;
    for p in hc.paliers.iter() {
        let fin = p.jusqu_au.de(contrat);
        let ici = (fin - debut).max(Heures::ZERO).min(reste);
        if ici > Heures::ZERO {
            ajouter(&mut r.paliers, ici, p.majoration);
            reste -= ici;
        }
        debut = fin;
    }
    if reste > Heures::ZERO {
        // Au-dela du dernier palier, sa majoration.
        ajouter(&mut r.paliers, reste, hc.paliers.dernier().majoration);
    }
    // Le plafond de la convention quand elle en fixe un, celui de la loi (L. 3123-28) sinon.
    let (plafond, source) = match crate::clauses::releve(idcc)?.and_then(|c| c.heures_complementaires) {
        Some(c) => (c.plafond, texte_de(&c.source, &crate::clauses::FICHIER, "heures_complementaires")?.clone()),
        None => (hc.plafond_sans_accord, texte_de(&hc.source, &crate::permanents::BASE, "heures_en_plus.heures_complementaires")?.clone()),
    };
    let limite = plafond.de(contrat);
    if heures > limite {
        r.avis.push(
            Avis::avertir(
                dit!("{} heures complémentaires pour {} au contrat : plus que le {} permis. Revoyez la durée du contrat.", virgule(heures), virgule(contrat.a_deux_decimales()), plafond.en_mots()),
                &source,
            )
            .en_detail(crate::detail!("Le logiciel les paie toutes.")),
        );
    }
    Ok(r)
}

/// LA REGLE DES HEURES SUPPLEMENTAIRES D'UN SALARIE DONT LES HEURES SONT SES LIGNES, un salarie qui n'est pas artiste :
/// toute heure de sa semaine au-dela de la duree legale (L3121-27 et L3121-28), majoree au taux de la convention, a
/// defaut a celui de la loi (L3121-33, I, 1° ; L3121-36). Un seul choix, dans cet ordre : ce que l'annexe de la
/// compagnie fixe (`clauses::HeuresSupplementairesDeLaSemaine`), les paliers annuels de la convention (1285, VI.12),
/// la loi.
///
/// Règle des heures supplémentaires d'un salarié payé par ses lignes d'heures : la durée légale au-delà de laquelle une
/// heure de la semaine se majore, ses paliers (par rang dans la semaine, ou dans l'année), et si la majoration
/// d'amplitude s'en déduit.
#[derive(Debug, Clone)]
pub struct RegleDeLaSemaine {
    pub seuil: Heures,
    paliers: PaliersDeLaSemaine,
    pub amplitude_deduite: bool,
}

/// Ce qui range une heure supplementaire dans son palier : son rang dans la semaine, ou dans l'annee de la convention.
#[derive(Debug, Clone)]
enum PaliersDeLaSemaine {
    ParRangDansLaSemaine(Vec<crate::permanents::PalierHebdomadaire>),
    ParRangDansLAnnee(crate::fiche::Idcc),
}

impl RegleDeLaSemaine {
    /// Celle d'un salarie de statut `statut` et de metier `metier`, dans une compagnie de la convention `idcc` et de
    /// l'annexe `annexe`. `None` : un artiste (au cachet, il est paye au forfait, sans heure), ou un statut qui n'est pas
    /// encore dit.
    pub fn visant(
        idcc: Option<&crate::fiche::Idcc>, annexe: Option<crate::fiche::AnnexeConvention>, statut: Option<crate::fiche::Statut>, metier: Option<&crate::emplois::CodeEmploi>,
    ) -> R<Option<RegleDeLaSemaine>> {
        if statut != Some(crate::fiche::Statut::Technicien) {
            return Ok(None);
        }
        let loi = loi()?.heures_supplementaires;
        let seuil = loi.duree_legale_hebdomadaire;
        let de_la_loi = || PaliersDeLaSemaine::ParRangDansLaSemaine(vec![loi.paliers_hebdomadaires.0.clone(), loi.paliers_hebdomadaires.1.clone()]);
        if let Some(a) = crate::clauses::heures_supplementaires_de_la_semaine(idcc, annexe, metier)? {
            let paliers = match a.paliers {
                Some(p) => PaliersDeLaSemaine::ParRangDansLaSemaine(p.iter().cloned().collect()),
                None => de_la_loi(),
            };
            return Ok(Some(RegleDeLaSemaine { seuil, paliers, amplitude_deduite: a.amplitude_deduite }));
        }
        let paliers = match idcc {
            Some(i) if paliers_conventionnels(idcc)? => PaliersDeLaSemaine::ParRangDansLAnnee(i.clone()),
            _ => de_la_loi(),
        };
        Ok(Some(RegleDeLaSemaine { seuil, paliers, amplitude_deduite: false }))
    }

    /// Ses paliers comptent-ils les heures supplementaires de l'annee ?
    pub fn par_annee(&self) -> bool {
        matches!(self.paliers, PaliersDeLaSemaine::ParRangDansLAnnee(_))
    }

    /// Combien de `heures`, faites dans la semaine apres `avant` heures, y passent la duree legale.
    pub fn au_dela(&self, avant: Heures, heures: Heures) -> Heures {
        (avant + heures - avant.max(self.seuil)).max(Heures::ZERO)
    }

    /// LES HEURES SUPPLEMENTAIRES, par majoration, de `heures` faites dans la semaine apres `avant` heures qui y prennent
    /// rang avant elles : chacune prend la majoration du palier ou tombe son rang (« de la 36e à la 43e heure », puis « à
    /// compter de la 44e heure »), ou son rang dans l'annee, apres `deja` heures supplementaires.
    pub fn majorees(&self, avant: Heures, heures: Heures, deja: Heures) -> R<Vec<Palier>> {
        let paliers = match &self.paliers {
            PaliersDeLaSemaine::ParRangDansLAnnee(idcc) => return Ok(supplementaires(Some(idcc), self.au_dela(avant, heures), Heures::ZERO, deja)?.paliers),
            PaliersDeLaSemaine::ParRangDansLaSemaine(p) => p,
        };
        let mut out = Vec::new();
        let fin = avant + heures;
        let mut seuil = self.seuil;
        for p in paliers {
            let bas = avant.max(seuil);
            let Some(h) = p.heures else {
                ajouter(&mut out, fin - bas, p.majoration);
                break;
            };
            let haut = seuil + h;
            ajouter(&mut out, fin.min(haut) - bas, p.majoration);
            seuil = haut;
        }
        Ok(out)
    }
}

fn ajouter(v: &mut Vec<Palier>, heures: Heures, majoration: Taux) {
    if heures <= Heures::ZERO {
        return;
    }
    match v.iter_mut().find(|p| p.majoration == majoration) {
        Some(p) => p.heures += heures,
        None => v.push(Palier { heures, majoration }),
    }
}

/// Le taux maximum de la reduction de cotisations salariales (D241-21 : 11,31 %).
pub fn taux_maximum_de_reduction() -> R<Taux> {
    Ok(loi()?.reduction_salariale.taux_maximum)
}

/// La deduction patronale par heure supplementaire (D241-24) : 1,50 EUR sous vingt salaries, 0,50 EUR a partir de vingt.
pub fn deduction_par_heure(au_moins_20: bool) -> R<MontantUnitaire> {
    let d = loi()?.deduction_patronale;
    Ok(if au_moins_20 { d.au_moins_20_salaries } else { d.moins_de_20_salaries })
}

/// La limite annuelle de l'exoneration d'impot sur le revenu (CGI 81 quater : 7 500 EUR), et son texte.
pub fn limite_de_l_exoneration() -> R<(Montant, crate::source::Fondement)> {
    let e = loi()?.exoneration_impot;
    Ok((e.limite_annuelle, texte_de(&e.source, &crate::permanents::BASE, "heures_en_plus.exoneration_impot")?.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` heures.
    fn h(n: usize) -> Heures {
        Heures::UNE.fois(n)
    }

    #[test]
    fn la_loi_majore_de_25_les_huit_premieres_heures_d_une_semaine_et_de_50_les_suivantes() {
        // L3121-36, sans convention relevee (une compagnie sans IDCC).
        let r = supplementaires(None, h(12), h(3), Heures::ZERO).unwrap();
        assert_eq!(r.paliers, vec![Palier { heures: h(9), majoration: Taux::points(25) }, Palier { heures: h(3), majoration: Taux::points(50) }]);
    }

    #[test]
    fn une_semaine_de_46_heures_se_majore_selon_la_convention_et_a_defaut_selon_la_loi() {
        // 11 heures au-dela de 35. La loi (L3121-36), les annexes II et IV de la 3090, une annexe qui ne dit rien : 8 h a
        // 25 %, 3 a 50 %. L'annexe III, art. 7.2, un barman : 4 a 10 %, 4 a 20 %, 3 a 50 %. La 1285, VI.12, apres 75 h
        // dans l'annee : 5 a 25 %, 6 a 50 %. Un artiste : aucune.
        use crate::fiche::{AnnexeConvention as A, Statut};
        let idcc_3090 = crate::fiche::Idcc::lire("3090").unwrap();
        let barman = crate::emplois::CodeEmploi::lire("CAT-BARMAN").unwrap();
        let de = |idcc, annexe, metier| {
            let r = RegleDeLaSemaine::visant(idcc, annexe, Some(Statut::Technicien), metier).unwrap().unwrap();
            r.majorees(Heures::ZERO, h(46), h(75)).unwrap().iter().map(|p| (p.heures, p.majoration)).collect::<Vec<_>>()
        };
        let t = Taux::points;
        let loi = vec![(h(8), t(25)), (h(3), t(50))];
        for annexe in [None, Some(A::A1), Some(A::A2), Some(A::A3), Some(A::A4)] {
            assert_eq!(de(Some(&idcc_3090), annexe, None), loi, "{:?}", annexe);
        }
        assert_eq!(de(None, None, None), loi);
        assert_eq!(de(Some(&idcc_3090), Some(A::A3), Some(&barman)), vec![(h(4), t(10)), (h(4), t(20)), (h(3), t(50))]);
        assert_eq!(de(Some(&crate::clauses::IDCC_CCNEAC), None, None), vec![(h(5), t(25)), (h(6), t(50))]);
        assert!(RegleDeLaSemaine::visant(None, None, Some(Statut::Artiste), None).unwrap().is_none());
    }

    #[test]
    fn la_1285_majore_les_80_premieres_heures_de_l_annee_de_25_puis_de_50() {
        // CCNEAC VI.12 : 75 heures deja faites dans l'annee, 10 ce mois : 5 a 25 %, 5 a 50 % ; la semaine ne compte pas.
        let r = supplementaires(Some(&crate::clauses::IDCC_CCNEAC), h(10), h(4), h(75)).unwrap();
        assert_eq!(r.paliers, vec![Palier { heures: h(5), majoration: Taux::points(25) }, Palier { heures: h(5), majoration: Taux::points(50) }]);
    }

    #[test]
    fn la_loi_majore_de_10_les_heures_complementaires_du_dixieme_et_de_25_les_suivantes() {
        // L3123-29 : un contrat de 100 heures par mois, 14 heures complementaires : 10 a 10 %, 4 a 25 %.
        let r = complementaires(None, h(14), h(100)).unwrap();
        assert_eq!(r.paliers, vec![Palier { heures: h(10), majoration: Taux::points(10) }, Palier { heures: h(4), majoration: Taux::points(25) }]);
    }
}
