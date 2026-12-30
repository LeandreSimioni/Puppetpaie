//! LES HEURES SUPPLEMENTAIRES DE LA SEMAINE d'un salarie dont les heures sont ses lignes : tout le calcul, de ses jours a ce
//! que chaque paie en paie. Il recoit des jours, des heures et des prix ; il ne lit ni carte, ni compagnie. La regle generale
//! est celle du BOSS (`manieres::HeureSupplementaire`) ; la convention y fait exception par ses paliers et par la majoration d'une
//! longue journee, qu'elle en deduit. Qui l'appelle ne calcule rien : `engagement::heures_en_plus` lui donne les jours des
//! cartes, et ecrit les lignes.

use crate::avis::Selon;
use crate::clauses::AmplitudeJournaliere;
use crate::fonde::Fonde;
use crate::heures_en_plus::{ajouter, joints, loi, paliers_conventionnels, supplementaires, Palier, PrimesDuTravail};
use crate::manieres::{HeuresDesPrimes, HeuresQuiSeMajorent, PrixDUneHeure};
use crate::mots::Defini;
use crate::regles::regles;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Heures, HeuresSupplementaires, Montant, NonNul, Par, SorteDHeures};
use socle::valeur_de_texte::MajorationDeSalaire;
use std::collections::BTreeMap;

/// UN JOUR DE TRAVAIL D'UNE CARTE : ses heures sur toutes ses lignes d'heures de travail, s'il est coche « Amplitude de plus de
/// 10 heures » sur l'une d'elles, le rang de la premiere ligne qui dit son taux (`None` : aucune ne le dit encore), et ce que
/// paient celles de ses heures dont la ligne le dit.
#[derive(Debug, Clone, Copy)]
pub struct JourDeTravail {
    heures: Heures,
    coche: bool,
    premiere: Option<usize>,
    paye: Montant,
    payees: Heures,
}

impl JourDeTravail {
    pub const VIDE: JourDeTravail = JourDeTravail { heures: Heures::ZERO, coche: false, premiere: None, paye: Montant::ZERO, payees: Heures::ZERO };

    /// LES HEURES D'UNE LIGNE CE JOUR-LA, celle de rang `rang`, a son `taux` quand elle le dit.
    pub fn ajouter(&mut self, heures: Heures, coche: bool, taux: Option<Par<Montant, Heures>>, rang: usize) {
        self.heures += heures;
        self.coche |= coche;
        if let Some(t) = taux.filter(|_| heures > Heures::ZERO) {
            self.paye += heures * t;
            self.payees += heures;
            self.premiere = self.premiere.or(Some(rang));
        }
    }

    pub fn heures(&self) -> Heures {
        self.heures
    }

    /// Ce que vaut une heure du jour (`prix_d_une_heure`), que toute majoration majore, et la ligne sous laquelle elle se pose.
    pub fn taux(&self) -> R<Option<(Par<Montant, Heures>, usize)>> {
        Ok(prix_d_une_heure([self])?.zip(self.premiere))
    }

    /// Ses heures majorees sous la regle `a` : celles au-dela de `a.au_dela` d'un jour coche ou qui passe forcement
    /// l'amplitude (`AmplitudeJournaliere::passe_forcement`) ; `None` quand il n'en a pas.
    pub fn majorees(&self, a: &AmplitudeJournaliere) -> R<Option<Heures>> {
        Ok(if self.coche || a.passe_forcement(self.heures)? { a.majorees(self.heures) } else { None })
    }

    /// Ce que paie sa majoration d'amplitude sous la regle `a` ; un jour sans heure au-dela du seuil n'en a pas.
    fn amplitude(&self, a: &AmplitudeJournaliere) -> R<Montant> {
        Ok(match (self.taux()?, self.majorees(a)?) {
            (Some((t, _)), Some(h)) => (h * t) * a.majoration.en_coefficient(),
            _ => Montant::ZERO,
        })
    }
}

/// CE QUE VAUT UNE HEURE D'UN JOUR DU SALARIE, de ce que ses engagements y font (`jours`) : « l'ensemble de la rémunération [...]
/// rapportée au nombre d'heures » (BOSS, heures supplementaires, § 310). 4 h a 20 € et 4 h a 15 €, sous un engagement ou sous
/// deux : 17,50 €. `None` : aucune ligne ne dit encore son taux.
fn prix_d_une_heure<'a>(jours: impl IntoIterator<Item = &'a JourDeTravail>) -> R<Option<Par<Montant, Heures>>> {
    let (paye, payees) = jours.into_iter().fold((Montant::ZERO, Heures::ZERO), |(m, h), j| (m + j.paye, h + j.payees));
    let regles = regles()?;
    Ok(NonNul::de(payees).map(|h| {
        regles.manieres.heure_supplementaire.prix.fait(|c| match c {
            PrixDUneHeure::LaRemunerationSurSesHeures => paye.par(h),
        })
    }))
}

/// LA REGLE DES HEURES SUPPLEMENTAIRES D'UN SALARIE DONT LES HEURES SONT SES LIGNES, artiste ou non : toute heure de sa semaine au-dela de la duree legale (L3121-27 et L3121-28), majoree au taux de la convention, a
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
    /// La semaine ou elles se comptent, quand l'annexe la dit.
    semaine: Option<Selon>,
    /// Le texte qui le dit ; aucun : elle ne s'en deduit pas.
    pub amplitude_deduite: Option<Selon>,
}

/// Ce qui range une heure supplementaire dans son palier : son rang dans la semaine, ou dans l'annee de la convention.
#[derive(Debug, Clone)]
enum PaliersDeLaSemaine {
    ParRangDansLaSemaine(Vec<crate::permanents::PalierHebdomadaire>),
    ParRangDansLAnnee(crate::fiche::Idcc),
}

impl RegleDeLaSemaine {
    /// Celle d'un salarie de statut `statut` et de metier `metier`, dans une compagnie de la convention `idcc` et de
    /// l'annexe `annexe`. Un artiste paye a l'heure ou au service a les siennes, de la convention entiere ou de la loi : les
    /// annexes n'en fixent qu'au personnel technique et administratif ; le cachet, un forfait, n'a pas d'heure dans sa semaine.
    /// `None` : un statut qui n'est pas encore dit.
    pub fn visant(
        idcc: Option<&crate::fiche::Idcc>, annexe: Option<crate::fiche::AnnexeConvention>, statut: Option<crate::fiche::Statut>, metier: Option<&crate::emplois::CodeEmploi>,
    ) -> R<Option<RegleDeLaSemaine>> {
        let Some(statut) = statut else { return Ok(None) };
        let loi = loi()?.heures_supplementaires;
        let seuil = crate::mots::duree_legale()? * socle::grandeurs::Semaines::UNE;
        let de_la_loi = || PaliersDeLaSemaine::ParRangDansLaSemaine(loi.paliers().into());
        let de_l_annexe = match statut {
            crate::fiche::Statut::Technicien => crate::clauses::heures_supplementaires_de_la_semaine(idcc, annexe, metier)?,
            crate::fiche::Statut::Artiste => None,
        };
        if let Some(a) = de_l_annexe {
            let paliers = PaliersDeLaSemaine::ParRangDansLaSemaine(a.paliers.iter().map(|p| crate::permanents::PalierHebdomadaire { heures: p.heures.combien(), majoration: Fonde::de(p.majoration, &p.source) }).collect());
            return Ok(Some(RegleDeLaSemaine { seuil, paliers, semaine: a.semaine.as_ref().map(|t| (&t.source).into()), amplitude_deduite: a.amplitude_deduite.as_ref().map(|t| (&t.source).into()) }));
        }
        let paliers = match idcc {
            Some(i) if paliers_conventionnels(idcc)? => PaliersDeLaSemaine::ParRangDansLAnnee(i.clone()),
            _ => de_la_loi(),
        };
        Ok(Some(RegleDeLaSemaine { seuil, paliers, semaine: None, amplitude_deduite: None }))
    }

    /// Ses paliers comptent-ils les heures supplementaires de l'annee ?
    pub fn par_annee(&self) -> bool {
        matches!(self.paliers, PaliersDeLaSemaine::ParRangDansLAnnee(_))
    }

    /// Combien de `heures`, faites dans la semaine apres `avant` heures, y passent la duree legale.
    pub fn au_dela(&self, avant: Heures, heures: Heures) -> HeuresSupplementaires {
        HeuresSupplementaires::au_dela(avant, heures, self.seuil)
    }

    /// LES HEURES SUPPLEMENTAIRES, par majoration, de `heures` faites dans la semaine apres `avant` heures qui y prennent
    /// rang avant elles : chacune prend la majoration du palier ou tombe son rang (« de la 36e à la 43e heure », puis « à
    /// compter de la 44e heure »), ou son rang dans l'annee, apres `deja` heures supplementaires.
    pub fn majorees(&self, avant: Heures, heures: Heures, deja: HeuresSupplementaires) -> R<Vec<Palier<HeuresSupplementaires>>> {
        let paliers = match &self.paliers {
            PaliersDeLaSemaine::ParRangDansLAnnee(idcc) => return Ok(supplementaires(Some(idcc), self.au_dela(avant, heures), HeuresSupplementaires::ZERO, deja)?.paliers),
            PaliersDeLaSemaine::ParRangDansLaSemaine(p) => p,
        };
        let mut out = Vec::new();
        // Leurs rangs parmi les heures supplementaires de la semaine : apres `faites`, jusqu'a `fin`.
        let (faites, fin) = (self.au_dela(Heures::ZERO, avant), self.au_dela(Heures::ZERO, avant + heures));
        let mut debut = HeuresSupplementaires::ZERO;
        for p in paliers {
            let bas = faites.max(debut);
            let Some(h) = p.heures else {
                ajouter(&mut out, fin - bas, p.majoration.clone());
                break;
            };
            let haut = debut + h;
            ajouter(&mut out, fin.min(haut) - bas, p.majoration.clone());
            debut = haut;
        }
        Ok(out)
    }
}

/// CE QU'UN JOUR D'UNE PAIE APPORTE A LA SEMAINE : la paie (`P` la designe et range ses heures un meme jour), le lundi de sa semaine, le jour, ce qu'il a saisi, la
/// majoration d'amplitude qu'il paie, et sa part des primes du travail de la paie.
pub struct Apport<P> {
    paie: P,
    lundi: Jour,
    jour: Jour,
    travail: JourDeTravail,
    amplitude: Montant,
    /// Sa paie est sous une majoration d'amplitude, qui se deduit de ses heures supplementaires : celle d'un artiste ne l'est pas.
    deduit: bool,
    primes: Montant,
}

impl<P> Apport<P> {
    pub fn lundi(&self) -> Jour {
        self.lundi
    }
}

/// LES APPORTS DES JOURS `jours` DE LA PAIE `paie`, sous la majoration d'amplitude `a` qui la vise (`None` : aucune, ou elle ne
/// se deduit pas), et avec ses `primes` du travail, rapportees a celles de ses heures que la semaine compte dans la duree
/// legale (`manieres::HeuresDesPrimes`). Un jour sans majoration d'amplitude n'en paie aucune ; un jour dont aucune ligne ne
/// dit son taux n'en paie pas encore (sa ligne le demande, et sa paie ne se calcule pas sans lui).
pub fn apports<P: Copy>(regle: &RegleDeLaSemaine, paie: P, jours: &BTreeMap<Jour, JourDeTravail>, a: Option<&AmplitudeJournaliere>, primes: &PrimesDuTravail) -> R<Vec<Apport<P>>> {
    let regles = regles()?;
    // Le lundi de chaque jour, et ses heures dans la duree legale, apres celles des jours d'avant de sa semaine.
    let mut legales: Vec<(Jour, Heures)> = Vec::with_capacity(jours.len());
    let mut faites = Heures::ZERO;
    for (d, j) in jours {
        let lundi = crate::mots::semaine_du(*d)?.debut();
        if legales.last().is_none_or(|(l, _)| *l != lundi) {
            faites = Heures::ZERO;
        }
        legales.push((lundi, j.heures - regle.au_dela(faites, j.heures).en_heures()));
        faites += j.heures;
    }
    let en_tout: Heures = legales.iter().map(|(_, h)| *h).sum();
    let mut out = Vec::with_capacity(jours.len());
    for ((d, j), (lundi, h)) in jours.iter().zip(legales) {
        let amplitude = match a {
            Some(a) => j.amplitude(a)?,
            None => Montant::ZERO,
        };
        // Des jours sans aucune heure n'ont pas d'heure supplementaire que les primes rencheriraient.
        let primes = match NonNul::de(en_tout) {
            None => Montant::ZERO,
            Some(en_tout) => regles.manieres.heure_supplementaire.primes.fait(|c| match c {
                HeuresDesPrimes::CellesDeLaDureeLegale => primes.montant().par(en_tout) * h,
            }),
        };
        out.push(Apport { paie, lundi, jour: *d, travail: *j, amplitude, deduit: a.is_some(), primes });
    }
    Ok(out)
}

/// CE QUE LES HEURES SUPPLEMENTAIRES DE LA SEMAINE PAIENT SOUS UNE LIGNE d'heures, celle de rang `sous`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Due {
    pub sous: usize,
    pub quoi: CeQuiEstDu,
}

/// Leur majoration, d'un palier ; la part des primes du travail dans leur prix ; la majoration d'amplitude qui s'en deduit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CeQuiEstDu {
    /// `a_son_taux` : ce que la paie donne elle-meme de ces heures, que `prix` compte avec les autres engagements du jour.
    Majoration { heures: HeuresSupplementaires, prix: Par<Montant, Heures>, a_son_taux: Par<Montant, Heures>, majoration: MajorationDeSalaire },
    Primes { heures: HeuresSupplementaires, part: Par<Montant, Heures> },
    AmplitudeDeduite(Montant),
}

/// Des heures d'un meme prix (celui des lignes, la part des primes) et d'une meme majoration.
struct AuMemePrix {
    prix: Par<Montant, Heures>,
    a_son_taux: Par<Montant, Heures>,
    primes: Par<Montant, Heures>,
    palier: Palier<HeuresSupplementaires>,
    sous: usize,
}

/// CE QUE LA PAIE `sienne` DOIT DES HEURES SUPPLEMENTAIRES DE SES SEMAINES, sous la regle `regle`, et tous les textes qui l'ont
/// fait ; `None` : rien. `apports` : les siens et ceux des autres paies du salarie. Chaque semaine, les heures prennent rang
/// par leur jour puis par leur paie ; chaque paie a la majoration de ses heures de rang au-dela de la duree legale, au prix du
/// jour, le meme pour tous ses engagements ; puis les paies qui la deduisent, dans l'ordre de leur premiere heure, retirent la
/// majoration d'amplitude de la semaine, chacune au plus la sienne, moins ce que les precedentes ont deduit. `primes` : les siennes. `du_mois` : une paie du meme mois que la sienne.
/// `deja` : les heures supplementaires de l'annee avant le mois, lues seulement si les paliers comptent l'annee et que la
/// paie en a.
pub fn dues<P: Copy + Ord>(
    regle: &RegleDeLaSemaine, sienne: P, primes: &PrimesDuTravail, apports: &[Apport<P>], du_mois: &dyn Fn(&P) -> bool, deja: &dyn Fn() -> R<HeuresSupplementaires>,
) -> R<Option<Fonde<Vec<Due>>>> {
    let regles = regles()?;
    let heure = &regles.manieres.heure_supplementaire;
    let mut semaines: BTreeMap<Jour, Vec<&Apport<P>>> = BTreeMap::new();
    for x in apports {
        semaines.entry(x.lundi).or_default().push(x);
    }
    let mut par_palier: Vec<AuMemePrix> = Vec::new();
    let mut deduite = Montant::ZERO;
    let mut avant_le_mois: Option<HeuresSupplementaires> = None;
    let mut dans_le_mois = HeuresSupplementaires::ZERO;
    for jours in semaines.values_mut() {
        jours.sort_by_key(|x| (x.jour, x.paie));
        let mut faites = Heures::ZERO;
        let mut amplitude = Montant::ZERO;
        let duree_legale = NonNul::de(regle.seuil).ok_or_else(|| socle::echec::livree(&crate::mots::MOTS, "duree_legale"))?;
        let des_primes = heure.primes.fait(|c| match c {
            HeuresDesPrimes::CellesDeLaDureeLegale => jours.iter().map(|x| x.primes).sum::<Montant>().par(duree_legale),
        });
        // Les paies qui deduisent l'amplitude, dans l'ordre de leur premiere heure, et la majoration des heures supplementaires de chacune.
        let mut paies: Vec<(P, Montant)> = Vec::new();
        for x in jours.iter() {
            let au_dela = regle.au_dela(faites, x.travail.heures);
            // Le rang dans l'annee ne sert qu'aux heures supplementaires de cette paie.
            let deja = if regle.par_annee() && x.paie == sienne && au_dela > HeuresSupplementaires::ZERO {
                let avant = match avant_le_mois {
                    Some(h) => h,
                    None => deja()?,
                };
                avant_le_mois = Some(avant);
                avant + dans_le_mois
            } else {
                HeuresSupplementaires::ZERO
            };
            let paliers = regle.majorees(faites, x.travail.heures, deja)?;
            if du_mois(&x.paie) {
                dans_le_mois += au_dela;
            }
            faites += x.travail.heures;
            amplitude += x.amplitude;
            if x.deduit && !paies.iter().any(|(p, _)| *p == x.paie) {
                paies.push((x.paie, Montant::ZERO));
            }
            // Un jour dont aucune ligne ne dit encore son taux : ses heures comptent, sa ligne demande son taux.
            let prix = heure.se_majorent.fait(|c| match c {
                HeuresQuiSeMajorent::CellesDuJour => prix_d_une_heure(jours.iter().filter(|y| y.jour == x.jour).map(|y| &y.travail)),
            })?;
            let (Some(sous), Some(prix), Some(a_son_taux)) = (x.travail.premiere, prix, prix_d_une_heure([&x.travail])?) else { continue };
            for palier in paliers {
                if let Some(s) = paies.iter_mut().find(|(q, _)| *q == x.paie) {
                    s.1 += (palier.heures.en_heures() * (prix + des_primes)) * palier.taux().en_coefficient();
                }
                if x.paie != sienne {
                    continue;
                }
                match par_palier.iter_mut().find(|y| y.prix == prix && y.a_son_taux == a_son_taux && y.primes == des_primes && y.palier.majoration.valeur() == palier.majoration.valeur()) {
                    Some(y) => {
                        y.palier.heures += palier.heures;
                        y.sous = y.sous.min(sous);
                    }
                    None => par_palier.push(AuMemePrix { prix, a_son_taux, primes: des_primes, palier, sous }),
                }
            }
        }
        let mut reste = amplitude;
        for (p, des_heures) in paies {
            let d = des_heures.min(reste);
            reste -= d;
            if p == sienne {
                deduite += d;
            }
        }
    }
    let mut selon = primes.selon().filter(|_| !par_palier.is_empty()).cloned();
    for x in &par_palier {
        selon = Some(joints(selon, textes_de_la_semaine(&x.palier.majoration, regle)?));
    }
    let mut out: Vec<Due> = par_palier
        .iter()
        .map(|x| Due { sous: x.sous, quoi: CeQuiEstDu::Majoration { heures: x.palier.heures, prix: x.prix + x.primes, a_son_taux: x.a_son_taux + x.primes, majoration: *x.palier.majoration.valeur() } })
        .collect();
    // La part des primes, une ligne par part, sous la premiere ligne des heures supplementaires qui la prend.
    let mut parts: Vec<(Par<Montant, Heures>, HeuresSupplementaires, usize)> = Vec::new();
    for x in par_palier.iter().filter(|x| !x.primes.est_nul()) {
        match parts.iter_mut().find(|y| y.0 == x.primes) {
            Some(y) => {
                y.1 += x.palier.heures;
                y.2 = y.2.min(x.sous);
            }
            None => parts.push((x.primes, x.palier.heures, x.sous)),
        }
    }
    out.extend(parts.into_iter().map(|(part, heures, sous)| Due { sous, quoi: CeQuiEstDu::Primes { heures, part } }));
    let deduite = deduite.au_centime();
    if let Some(sous) = par_palier.iter().map(|x| x.sous).min().filter(|_| deduite > Montant::ZERO) {
        out.push(Due { sous, quoi: CeQuiEstDu::AmplitudeDeduite(deduite) });
        if let Some(t) = &regle.amplitude_deduite {
            selon = Some(joints(selon, t));
        }
    }
    out.sort_by_key(|l| l.sous);
    Ok(selon.map(|s| Fonde::de(out, s)))
}

/// TOUS LES TEXTES QUI ONT FAIT LA MAJORATION `majoration` D'HEURES SUPPLEMENTAIRES DE LA SEMAINE, au prix du jour.
fn textes_de_la_semaine(majoration: &Fonde<MajorationDeSalaire>, regle: &RegleDeLaSemaine) -> R<Selon> {
    let (mots, regles) = (crate::mots::mots()?, regles()?);
    let mut selon = majoration
        .selon()
        .clone()
        .joint(HeuresSupplementaires::definition()?)
        .joint(MajorationDeSalaire::definition()?)
        .joint(&mots.remuneration_horaire.source)
        .joint(mots.remuneration_des_heures_en_plus.texte())
        .joint(&regles.manieres.heure_supplementaire.source);
    if let Some(t) = &regle.semaine {
        selon = selon.joint(t);
    }
    Ok(match regle.par_annee() {
        true => selon.joint(&regles.decisions.annee_des_heures.source),
        false => selon,
    })
}
