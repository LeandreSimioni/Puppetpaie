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

use crate::avis::{Avis, Selon};
use crate::dit;
use crate::fonde::Fonde;
use crate::mots::Defini;
use socle::echec::R;
use socle::grandeurs::{Heures, HeuresComplementaires, HeuresSupplementaires, Montant, MontantUnitaire, NombreDeMois, NonNul, Par, SorteDHeures, Taux};
use socle::texte::virgule;
use socle::valeur_de_texte::MajorationDeSalaire;

/// Des heures en plus, supplementaires ou complementaires (`H`), a une majoration, avec le texte qui la dit.
#[derive(Debug, Clone, PartialEq)]
pub struct Palier<H> {
    pub heures: H,
    pub majoration: Fonde<MajorationDeSalaire>,
}

impl<H> Palier<H> {
    /// Le taux de sa majoration.
    pub fn taux(&self) -> Taux {
        self.majoration.valeur().taux()
    }
}

/// Les heures du mois reparties par majoration, et ce qu'il y a a en dire (un contingent, un plafond depasse).
///
/// Heures en plus d'un mois, réparties par majoration : les heures supplémentaires d'un temps plein, complémentaires
/// d'un temps partiel ; un palier : des heures à une majoration, un taux que le taux horaire du contrat prend en plus
/// de lui-même ; `permanents::HeuresEnPlus`, `clauses::HeuresSupplementaires` ; la loi et la convention les lisent en
/// grandeurs.
#[derive(Debug, Clone, PartialEq)]
pub struct Reparties<H> {
    pub paliers: Vec<Palier<H>>,
    pub avis: Vec<Avis>,
}

impl<H> Reparties<H> {
    fn vides() -> Reparties<H> {
        Reparties { paliers: Vec::new(), avis: Vec::new() }
    }
}

/// LA REMUNERATION HORAIRE D'UN SALARIE AU MOIS (`mots::RemunerationHoraire`) : ce que vaut une de ses heures, que la
/// majoration multiplie. Elle ne se fait que de son salaire et de ses primes (`remuneration_horaire`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemunerationHoraire(Par<Montant, Heures>);

impl RemunerationHoraire {
    pub fn prix(self) -> Par<Montant, Heures> {
        self.0
    }
}

/// CE QUE VAUT UNE HEURE D'UN SALARIE AU MOIS : son `salaire` par mois rapporte a ses `heures` par mois, et la part d'une heure
/// dans les `primes` du mois qui paient le travail. `None` : ses heures par mois sont nulles.
pub fn remuneration_horaire(salaire: Par<Montant, NombreDeMois>, heures: Par<Heures, NombreDeMois>, primes: &PrimesDuTravail, sur: HeuresDuPartage) -> R<Option<Fonde<RemunerationHoraire>>> {
    let Some(du_salaire) = salaire.sur(heures) else { return Ok(None) };
    let mots = crate::mots::mots()?;
    let texte = &mots.remuneration_horaire.source;
    let prix = match primes.par_heure(sur)? {
        Some(p) => Fonde::de(RemunerationHoraire(du_salaire + *p.valeur()), texte).et(p.selon()),
        None => Fonde::de(RemunerationHoraire(du_salaire), texte),
    };
    Ok(Some(match &primes.selon {
        Some(s) => prix.et(s),
        None => prix,
    }))
}

/// LES PRIMES QUI PAIENT LE TRAVAIL, dans la remuneration horaire des heures en plus : leur somme, et le texte de ce que le
/// calcul en ecarte sans que le BOSS le nomme (`en_attente::PrimesHorsDuTauxHoraire`).
#[derive(Debug, Clone, PartialEq)]
pub struct PrimesDuTravail {
    montant: Montant,
    selon: Option<Selon>,
}

/// LES HEURES SUR LESQUELLES SE PARTAGENT LES PRIMES D'UN MOIS : celles du contrat dans le mois, comme l'exemple du BOSS (§ 310) ;
/// quand le contrat change dans le mois, aucun texte ne dit de laquelle de ses periodes est une prime
/// (`en_attente::PrimeSansJour`).
#[derive(Debug, Clone, Copy)]
pub enum HeuresDuPartage {
    DuMois(Heures),
    DUnMoisCoupe(Heures),
}

impl PrimesDuTravail {
    pub const AUCUNE: PrimesDuTravail = PrimesDuTravail { montant: Montant::ZERO, selon: None };

    /// UNE LIGNE DE LA RUBRIQUE `r`, qui paie `montant` (lu seulement si elle y entre). Le BOSS (heures supplementaires, § 310)
    /// prend « l'ensemble de la rémunération assujettie à prélèvements sociaux [...] à l'exclusion des primes qui ne sont
    /// pas la contrepartie du temps de travail ou de présence effective », « sans tenir compte des heures supplémentaires
    /// ni de leur rémunération » : une prime ou un avantage en nature soumis, et la majoration d'heures que le salaire paie
    /// deja (la nuit), sauf ce qu'il ecarte (`mots::RemunerationHoraire::hors`) et ce que la page de l'editeur ecarte en
    /// attendant. Une copie de la compagnie suit son originale.
    pub fn ajouter(&mut self, r: &crate::catalogue::Rubrique, montant: impl FnOnce() -> Montant) -> R<()> {
        use crate::catalogue::NatureDeRubrique as N;
        use crate::en_attente::{LigneDeSalaireAPart, UneIndemnite};
        if !r.soumis || crate::mots::mots()?.remuneration_horaire.hors.nomme(&r.regle()) {
            return Ok(());
        }
        let regles = crate::regles::regles()?;
        let en_attente = &regles.en_attente.primes_hors_du_taux_horaire;
        let entre = match r.nature {
            // Une ligne d'heures est le salaire lui-meme, qui se rapporte deja a ses heures.
            N::Salaire if !r.heures_deja_comptees && r.unite == crate::catalogue::Unite::Heure => return Ok(()),
            N::Salaire if !r.heures_deja_comptees => en_attente.a_part.fait(|c| match c {
                LigneDeSalaireAPart::NyEntrePas => false,
            }),
            N::Indemnite => en_attente.indemnites.fait(|c| match c {
                UneIndemnite::NyEntrePas => false,
            }),
            N::Prime | N::AvantageNature | N::Salaire => !en_attente.hors.nomme(&r.regle()),
            // Ni un frais, ni une retenue, ni une absence, ni une mention ne paient le travail.
            N::Frais | N::Retenue | N::Absence | N::Mention => return Ok(()),
        };
        match entre {
            true => self.montant += montant(),
            false => self.selon = Some(joints(self.selon.take(), &en_attente.source)),
        }
        Ok(())
    }

    pub fn montant(&self) -> Montant {
        self.montant
    }

    /// Ce qui dit ce qu'on en a ecarte.
    pub fn selon(&self) -> Option<&Selon> {
        self.selon.as_ref()
    }

    /// La part d'une heure ; aucune sans prime, ou quand le mois n'a aucune heure du contrat.
    fn par_heure(&self, sur: HeuresDuPartage) -> R<Option<Fonde<Par<Montant, Heures>>>> {
        let (mots, regles) = (crate::mots::mots()?, crate::regles::regles()?);
        let (heures, texte) = match sur {
            HeuresDuPartage::DuMois(h) => (h, &mots.remuneration_horaire.source),
            HeuresDuPartage::DUnMoisCoupe(h) => {
                let sans_jour = &regles.en_attente.prime_sans_jour;
                let sur = sans_jour.partage.fait(|c| match c {
                    crate::en_attente::PartageDUnePrime::SurToutesLesHeures => h,
                });
                (sur, &sans_jour.source)
            }
        };
        Ok(NonNul::de(heures).map(|h| self.montant.par(h)).filter(|p| !p.est_nul()).map(|p| Fonde::de(p, texte)))
    }
}

/// Les textes deja la, et ceux de `autres`.
pub(crate) fn joints(selon: Option<Selon>, autres: impl Into<Selon>) -> Selon {
    match selon {
        Some(s) => s.joint(autres),
        None => autres.into(),
    }
}

/// DES HEURES EN PLUS ET LEUR PRIX : ce qu'une ligne de paie en paie.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeuresPayees<H: SorteDHeures> {
    pub heures: H,
    pub prix: Par<Montant, H>,
}

/// CE QUE PAIENT LES HEURES D'UN PALIER : leur nombre, et la remuneration horaire majoree, a quatre decimales. Il porte tous ses
/// textes : la regle qui majore ces heures, la definition de ces heures et d'une majoration, la remuneration horaire, et ce
/// que des heures en plus paient.
pub fn payees<H: SorteDHeures + Defini>(palier: &Palier<H>, horaire: &Fonde<RemunerationHoraire>) -> R<Fonde<HeuresPayees<H>>> {
    let regles = crate::regles::regles()?;
    let garde = &regles.en_attente.prix_garde;
    let prix = horaire.valeur().prix().majoree::<H>(palier.taux()).garde(garde.finesse);
    Ok(palier
        .majoration
        .clone()
        .et(H::definition()?)
        .et(MajorationDeSalaire::definition()?)
        .et(horaire.selon())
        .et(crate::mots::mots()?.remuneration_des_heures_en_plus.texte())
        .et(&garde.source)
        .puis(|_| HeuresPayees { heures: palier.heures, prix }))
}

/// La loi, a defaut d'accord (`permanents-base.json`, `heures_en_plus`).
pub(crate) fn loi() -> R<crate::permanents::HeuresEnPlus> {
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
pub fn supplementaires(idcc: Option<&crate::fiche::Idcc>, heures: HeuresSupplementaires, a_50: HeuresSupplementaires, deja: HeuresSupplementaires) -> R<Reparties<HeuresSupplementaires>> {
    let mut r = Reparties::vides();
    let conv = supplementaires_de_la_convention(idcc)?;
    let regles = crate::regles::regles()?;
    let en_trop = &regles.en_attente.a_50_au_dela_du_total;
    let heures = match a_50 > heures && !paliers_conventionnels(idcc)? {
        true => {
            r.avis.push(Avis::avertir(dit!("Les heures au-delà de la huitième de la semaine dépassent les heures supplémentaires du mois : elles sont toutes payées. Revoyez les deux cases."), &en_trop.source));
            en_trop.heures.fait(|c| match c {
                crate::en_attente::A50EnTrop::ToutesPayees => a_50,
            })
        }
        false => heures,
    };
    if heures <= HeuresSupplementaires::ZERO {
        return Ok(r);
    }
    match conv.as_ref().and_then(|c| c.paliers_annuels.as_ref()) {
        Some(annuels) => {
            // Les paliers annuels de la convention : la n-ieme heure de l'annee prend la majoration de son palier ; au-dela
            // du dernier palier (le contingent), `au_dela_du_contingent`.
            let mut debut = HeuresSupplementaires::ZERO;
            let mut reste = heures;
            let mut rang = deja;
            for p in annuels.paliers.iter() {
                let fin = debut + p.heures;
                let ici = (fin - rang).max(HeuresSupplementaires::ZERO).min(reste);
                if ici > HeuresSupplementaires::ZERO {
                    ajouter(&mut r.paliers, ici, Fonde::de(p.majoration, &p.source));
                    reste -= ici;
                    rang += ici;
                }
                debut = fin;
            }
            if reste > HeuresSupplementaires::ZERO {
                let au_dela = &annuels.au_dela_du_contingent;
                ajouter(&mut r.paliers, reste, Fonde::de(au_dela.majoration, &au_dela.source));
            }
        }
        None => {
            let [premier, second] = loi()?.heures_supplementaires.paliers();
            ajouter(&mut r.paliers, heures - a_50, premier.majoration);
            ajouter(&mut r.paliers, a_50, second.majoration);
        }
    }
    if let Some(contingent) = conv.as_ref().and_then(|c| c.contingent.as_ref()) {
        if (deja + heures).en_heures() > contingent.heures {
            r.avis.push(
                Avis::avertir(
                    dit!("{} heures supplémentaires cette année, pour {} au plus dans votre convention : donnez du repos en échange.", virgule(deja + heures), virgule(contingent.heures)),
                    &crate::avis::textes()?.au_dela_du_contingent,
                )
                .et_selon(&contingent.source)
                .en_detail(crate::detail!("Ce repos se prend hors de la paie.")),
            );
        }
    }
    Ok(r)
}

/// LES HEURES COMPLEMENTAIRES DU MOIS, par majoration, sur un contrat de `contrat` heures par mois. La loi (L3123-29) :
/// 10 % dans le dixieme des heures du contrat, 25 % jusqu'au tiers ; une convention qui ne fixe pas d'autre taux la
/// laisse (1285, VI.13 bis : 25 % au-dela du dixieme, rien dans le dixieme). Le plafond : le dixieme sans accord
/// (L3123-28), le tiers quand la convention le permet ; au-dela, un avis.
pub fn complementaires(idcc: Option<&crate::fiche::Idcc>, en_plus: HeuresComplementaires, contrat: Heures) -> R<Reparties<HeuresComplementaires>> {
    let mut r = Reparties::vides();
    let heures = en_plus.en_heures();
    if heures <= Heures::ZERO {
        return Ok(r);
    }
    let hc = loi()?.heures_complementaires;
    let mut deja = HeuresComplementaires::ZERO;
    for p in hc.paliers.iter() {
        let au = en_plus.dans(p.jusqu_au.de(contrat));
        ajouter(&mut r.paliers, au - deja, Fonde::de(p.majoration, &p.source));
        deja = au;
    }
    if en_plus > deja {
        let regles = crate::regles::regles()?;
        let au_dela = &regles.en_attente.au_dela_du_dernier_palier;
        let dernier = hc.paliers.dernier();
        let majoration = au_dela.majoration.fait(|c| match c {
            crate::en_attente::ApresLeDernierPalier::SaMajoration => dernier.majoration,
        });
        ajouter(&mut r.paliers, en_plus - deja, Fonde::de(majoration, &dernier.source).et(&au_dela.source));
    }
    // Le plafond de la convention quand elle en fixe un, celui de la loi (L. 3123-28) sinon.
    let (plafond, source) = match crate::clauses::releve(idcc)?.and_then(|c| c.heures_complementaires) {
        Some(c) => (c.plafond, c.source),
        None => (hc.sans_accord.part, hc.sans_accord.source.clone()),
    };
    let limite = plafond.de(contrat);
    if heures > limite {
        r.avis.push(
            Avis::avertir(
                dit!("{} heures complémentaires pour {} au contrat : plus que la limite, {} du contrat. Revoyez la durée du contrat.", virgule(heures), virgule(contrat.a_deux_decimales()), plafond),
                &source,
            )
            .en_detail(crate::detail!("Le logiciel les paie toutes.")),
        );
    }
    Ok(r)
}

/// `heures` de plus a cette majoration : deux paliers du meme taux n'en font qu'un, qui a les textes des deux.
pub(crate) fn ajouter<H: SorteDHeures + std::ops::AddAssign>(v: &mut Vec<Palier<H>>, heures: H, majoration: Fonde<MajorationDeSalaire>) {
    if heures.en_heures() <= Heures::ZERO {
        return;
    }
    match v.iter_mut().find(|p| p.majoration.valeur() == majoration.valeur()) {
        Some(p) => {
            p.heures += heures;
            p.majoration = p.majoration.clone().et(majoration.selon());
        }
        None => v.push(Palier { heures, majoration }),
    }
}

/// Le taux maximum de la reduction de cotisations salariales (D241-21).
pub fn taux_maximum_de_reduction() -> R<Taux> {
    Ok(loi()?.reduction_salariale.taux_maximum)
}

/// La deduction patronale par heure supplementaire (D241-24), selon que l'effectif atteint le seuil
/// (`regles::Effectifs::deduction_des_heures_supplementaires`).
pub fn deduction_par_heure(au_seuil: bool) -> R<MontantUnitaire> {
    let d = loi()?.deduction_patronale;
    Ok(if au_seuil { d.au_seuil.par_heure } else { d.sous_le_seuil.par_heure })
}

/// La limite annuelle de l'exoneration d'impot sur le revenu (CGI 81 quater), et son texte.
pub fn limite_de_l_exoneration() -> R<(Montant, crate::source::Fondement)> {
    let e = loi()?.exoneration_impot;
    Ok((e.limite_annuelle, e.source.clone()))
}
