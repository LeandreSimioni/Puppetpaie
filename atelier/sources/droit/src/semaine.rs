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

    pub fn taux(&self) -> R<Option<(Par<Montant, Heures>, usize)>> {
        Ok(prix_d_une_heure([self])?.zip(self.premiere))
    }

    pub fn majorees(&self, a: &AmplitudeJournaliere) -> R<Option<Heures>> {
        Ok(if self.coche || a.passe_forcement(self.heures)? { a.majorees(self.heures) } else { None })
    }

    fn amplitude(&self, a: &AmplitudeJournaliere) -> R<Montant> {
        Ok(match (self.taux()?, self.majorees(a)?) {
            (Some((t, _)), Some(h)) => (h * t) * a.majoration.en_coefficient(),
            _ => Montant::ZERO,
        })
    }
}

fn prix_d_une_heure<'a>(jours: impl IntoIterator<Item = &'a JourDeTravail>) -> R<Option<Par<Montant, Heures>>> {
    let (paye, payees) = jours.into_iter().fold((Montant::ZERO, Heures::ZERO), |(m, h), j| (m + j.paye, h + j.payees));
    let regles = regles()?;
    Ok(NonNul::de(payees).map(|h| {
        regles.manieres.heure_supplementaire.prix.fait(|c| match c {
            PrixDUneHeure::LaRemunerationSurSesHeures => paye.par(h),
        })
    }))
}

#[derive(Debug, Clone)]
pub struct RegleDeLaSemaine {
    pub seuil: Heures,
    paliers: PaliersDeLaSemaine,
    semaine: Option<Selon>,
    pub amplitude_deduite: Option<Selon>,
}

#[derive(Debug, Clone)]
enum PaliersDeLaSemaine {
    ParRangDansLaSemaine(Vec<crate::permanents::PalierHebdomadaire>),
    ParRangDansLAnnee(crate::fiche::Idcc),
}

impl RegleDeLaSemaine {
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

    pub fn par_annee(&self) -> bool {
        matches!(self.paliers, PaliersDeLaSemaine::ParRangDansLAnnee(_))
    }

    pub fn au_dela(&self, avant: Heures, heures: Heures) -> HeuresSupplementaires {
        HeuresSupplementaires::au_dela(avant, heures, self.seuil)
    }

    pub fn majorees(&self, avant: Heures, heures: Heures, deja: HeuresSupplementaires) -> R<Vec<Palier<HeuresSupplementaires>>> {
        let paliers = match &self.paliers {
            PaliersDeLaSemaine::ParRangDansLAnnee(idcc) => return Ok(supplementaires(Some(idcc), self.au_dela(avant, heures), HeuresSupplementaires::ZERO, deja)?.paliers),
            PaliersDeLaSemaine::ParRangDansLaSemaine(p) => p,
        };
        let mut out = Vec::new();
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

pub struct Apport<P> {
    paie: P,
    lundi: Jour,
    jour: Jour,
    travail: JourDeTravail,
    amplitude: Montant,
    deduit: bool,
    primes: Montant,
}

impl<P> Apport<P> {
    pub fn lundi(&self) -> Jour {
        self.lundi
    }
}

pub fn apports<P: Copy>(regle: &RegleDeLaSemaine, paie: P, jours: &BTreeMap<Jour, JourDeTravail>, a: Option<&AmplitudeJournaliere>, primes: &PrimesDuTravail) -> R<Vec<Apport<P>>> {
    let regles = regles()?;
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

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Due {
    pub sous: usize,
    pub quoi: CeQuiEstDu,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CeQuiEstDu {
    Majoration { heures: HeuresSupplementaires, prix: Par<Montant, Heures>, a_son_taux: Par<Montant, Heures>, majoration: MajorationDeSalaire },
    Primes { heures: HeuresSupplementaires, part: Par<Montant, Heures> },
    AmplitudeDeduite(Montant),
}

struct AuMemePrix {
    prix: Par<Montant, Heures>,
    a_son_taux: Par<Montant, Heures>,
    primes: Par<Montant, Heures>,
    palier: Palier<HeuresSupplementaires>,
    sous: usize,
}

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
        let mut paies: Vec<(P, Montant)> = Vec::new();
        for x in jours.iter() {
            let au_dela = regle.au_dela(faites, x.travail.heures);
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
