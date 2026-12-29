//! LES HEURES SUPPLEMENTAIRES DE LA SEMAINE d'un salarie dont les heures sont ses lignes : tout le calcul, de ses jours a ce
//! que chaque paie en paie. Il recoit des jours, des heures et des prix ; il ne lit ni carte, ni compagnie. Chaque choix y
//! vient d'une regle : la loi, la convention, ou un point de la page de l'editeur (`en_attente`). Qui l'appelle ne calcule
//! rien : `engagement::heures_en_plus` lui donne les jours des cartes, et ecrit les lignes.

use crate::avis::Selon;
use crate::clauses::AmplitudeJournaliere;
use crate::en_attente::{
    DureeEquivalenteALaLegale, HeuresDUnArtiste, OrdreDesEngagements, PartageDUnePrime, PlusieursTaux, PrimesEnCommun, QuiLaDeduit, SurQuoi, TauxDUneLongueJournee, TauxDeLHeure,
};
use crate::fonde::Fonde;
use crate::heures_en_plus::{ajouter, joints, loi, paliers_conventionnels, supplementaires, Palier, PrimesDuTravail};
use crate::mots::Defini;
use crate::regles::regles;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Heures, HeuresSupplementaires, Montant, NonNul, Par, SorteDHeures};
use socle::valeur_de_texte::MajorationDeSalaire;
use std::collections::{BTreeMap, BTreeSet};

/// UN JOUR DE TRAVAIL D'UNE CARTE : ses heures sur toutes ses lignes d'heures de travail, s'il est coche « Amplitude de plus de
/// 10 heures » sur l'une d'elles, le taux qu'une longue journee majore, avec le rang de la premiere ligne qui le porte
/// (`None` : aucune ne dit encore son taux), et ce que paient celles de ses heures dont la ligne dit le taux.
#[derive(Debug, Clone, Copy)]
pub struct JourDeTravail {
    heures: Heures,
    coche: bool,
    taux: Option<(Par<Montant, Heures>, usize)>,
    /// Ses lignes n'ont pas toutes le meme taux.
    plusieurs: bool,
    paye: Montant,
    payees: Heures,
}

impl JourDeTravail {
    pub const VIDE: JourDeTravail = JourDeTravail { heures: Heures::ZERO, coche: false, taux: None, plusieurs: false, paye: Montant::ZERO, payees: Heures::ZERO };

    /// LES HEURES D'UNE LIGNE CE JOUR-LA, celle de rang `rang`, a son `taux` quand elle le dit. Quand le jour a deux taux, une
    /// longue journee majore celui que dit `en_attente::LongueJournee`.
    pub fn ajouter(&mut self, heures: Heures, coche: bool, taux: Option<Par<Montant, Heures>>, rang: usize) -> R<()> {
        self.heures += heures;
        self.coche |= coche;
        if let Some(t) = taux.filter(|_| heures > Heures::ZERO) {
            self.paye += heures * t;
            self.payees += heures;
            self.plusieurs |= self.taux.is_some_and(|(deja, _)| deja != t);
            self.taux = Some(match self.taux {
                None => (t, rang),
                Some(deja) => regles()?.en_attente.longue_journee.taux.fait(|c| match c {
                    TauxDUneLongueJournee::LePlusHaut if t > deja.0 => (t, rang),
                    TauxDUneLongueJournee::LePlusHaut => deja,
                }),
            });
        }
        Ok(())
    }

    pub fn heures(&self) -> Heures {
        self.heures
    }

    /// Le taux qu'une longue journee majore, et le rang de sa ligne.
    pub fn taux(&self) -> Option<(Par<Montant, Heures>, usize)> {
        self.taux
    }

    /// Ses heures majorees sous la regle `a` : celles au-dela de `a.au_dela` d'un jour coche ou qui passe forcement
    /// l'amplitude (`AmplitudeJournaliere::passe_forcement`) ; `None` quand il n'en a pas.
    pub fn majorees(&self, a: &AmplitudeJournaliere) -> R<Option<Heures>> {
        Ok(if self.coche || a.passe_forcement(self.heures)? { a.majorees(self.heures) } else { None })
    }

    /// Ce que paie sa majoration d'amplitude sous la regle `a` ; un jour sans heure au-dela du seuil n'en a pas.
    fn amplitude(&self, a: &AmplitudeJournaliere) -> R<Montant> {
        Ok(match (self.taux, self.majorees(a)?) {
            (Some((t, _)), Some(h)) => (h * t) * a.majoration.en_coefficient(),
            _ => Montant::ZERO,
        })
    }

    /// CE QUE VAUT UNE HEURE DU JOUR (`en_attente::HeureDeLaSemaine`) : « l'ensemble de la rémunération [...] rapportée au nombre
    /// d'heures » (BOSS, heures supplementaires, § 310), celles du jour, et leur moyenne quand ses lignes ont plusieurs taux.
    /// `None` : aucune ligne ne dit encore son taux.
    fn prix_d_une_heure(&self) -> R<Option<Par<Montant, Heures>>> {
        let regles = regles()?;
        Ok(NonNul::de(self.payees).map(|h| {
            regles.en_attente.heure_de_la_semaine.plusieurs.fait(|c| match c {
                PlusieursTaux::LeurMoyenne => self.paye.par(h).garde(regles.en_attente.prix_garde.finesse),
            })
        }))
    }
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
    /// l'annexe `annexe`. `None` : un artiste (au cachet, il est paye au forfait, sans heure), ou un statut qui n'est pas
    /// encore dit.
    pub fn visant(
        idcc: Option<&crate::fiche::Idcc>, annexe: Option<crate::fiche::AnnexeConvention>, statut: Option<crate::fiche::Statut>, metier: Option<&crate::emplois::CodeEmploi>,
    ) -> R<Option<RegleDeLaSemaine>> {
        let regles = regles()?;
        match statut {
            Some(crate::fiche::Statut::Technicien) => {}
            Some(crate::fiche::Statut::Artiste) => {
                return Ok(regles.en_attente.artiste_a_l_heure.heures.fait(|c| match c {
                    HeuresDUnArtiste::Aucune => None,
                }))
            }
            None => return Ok(None),
        }
        let loi = loi()?.heures_supplementaires;
        let seuil = regles.en_attente.duree_equivalente.compte.fait(|c| match c {
            DureeEquivalenteALaLegale::NeCompteQueLaLegale => crate::mots::duree_legale().map(|d| d * socle::grandeurs::Semaines::UNE),
        })?;
        let de_la_loi = || PaliersDeLaSemaine::ParRangDansLaSemaine(loi.paliers().into());
        if let Some(a) = crate::clauses::heures_supplementaires_de_la_semaine(idcc, annexe, metier)? {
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

/// CE QU'UN JOUR D'UNE PAIE APPORTE A LA SEMAINE : la paie (`P` la designe, et son ordre est celui de `EngagementsDuMemeJour` : la
/// premiere commencee d'abord, puis celle que l'ecran montre avant), le lundi de sa semaine, le jour, ce qu'il a saisi, la
/// majoration d'amplitude qu'il paie, et sa part des primes du travail de la paie.
pub struct Apport<P> {
    paie: P,
    lundi: Jour,
    jour: Jour,
    travail: JourDeTravail,
    amplitude: Montant,
    primes: Montant,
}

impl<P> Apport<P> {
    pub fn lundi(&self) -> Jour {
        self.lundi
    }
}

/// LES APPORTS DES JOURS `jours` DE LA PAIE `paie`, sous la majoration d'amplitude `a` qui la vise (`None` : aucune, ou elle ne
/// se deduit pas), et avec ses `primes` du travail, partagees sur celles de ses heures que la semaine compte dans la duree
/// legale (`en_attente::PrimeSansJour`). Un jour sans majoration d'amplitude n'en paie aucune ; un jour dont aucune ligne ne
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
        let primes = match en_tout.est_nul() {
            true => Montant::ZERO,
            false => regles.en_attente.prime_sans_jour.partage.fait(|c| match c {
                PartageDUnePrime::SurToutesLesHeures => primes.montant().prorata(h, en_tout),
            }),
        };
        out.push(Apport { paie, lundi, jour: *d, travail: *j, amplitude, primes });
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
    Majoration { heures: HeuresSupplementaires, prix: Par<Montant, Heures>, majoration: MajorationDeSalaire },
    Primes { heures: HeuresSupplementaires, part: Par<Montant, Heures> },
    AmplitudeDeduite(Montant),
}

/// Des heures d'un meme prix (celui des lignes, la part des primes) et d'une meme majoration.
struct AuMemePrix {
    prix: Par<Montant, Heures>,
    primes: Par<Montant, Heures>,
    palier: Palier<HeuresSupplementaires>,
    sous: usize,
}

/// CE QUE LA PAIE `sienne` DOIT DES HEURES SUPPLEMENTAIRES DE SES SEMAINES, sous la regle `regle`, et tous les textes qui l'ont
/// fait ; `None` : rien. `apports` : les siens et ceux des autres paies du salarie. Chaque semaine, les heures prennent rang
/// par leur jour puis par leur paie ; chaque paie a la majoration de ses heures de rang au-dela de la duree legale ; puis les
/// paies, dans l'ordre de leur premiere heure, deduisent la majoration d'amplitude de la semaine, chacune au plus la
/// sienne, moins ce que les precedentes ont deduit. `primes` : les siennes. `du_mois` : une paie du meme mois que la sienne.
/// `deja` : les heures supplementaires de l'annee avant le mois, lues seulement si les paliers comptent l'annee et que la
/// paie en a.
pub fn dues<P: Copy + Ord>(
    regle: &RegleDeLaSemaine, sienne: P, primes: &PrimesDuTravail, apports: &[Apport<P>], du_mois: &dyn Fn(&P) -> bool, deja: &dyn Fn() -> R<HeuresSupplementaires>,
) -> R<Option<Fonde<Vec<Due>>>> {
    let regles = regles()?;
    let en_attente = &regles.en_attente;
    let mut semaines: BTreeMap<Jour, Vec<&Apport<P>>> = BTreeMap::new();
    for x in apports {
        semaines.entry(x.lundi).or_default().push(x);
    }
    let mut par_palier: Vec<AuMemePrix> = Vec::new();
    let mut deduite = Montant::ZERO;
    let mut cas = CasDeLaSemaine::default();
    let mut avant_le_mois: Option<HeuresSupplementaires> = None;
    let mut dans_le_mois = HeuresSupplementaires::ZERO;
    for jours in semaines.values_mut() {
        en_attente.engagements_du_meme_jour.ordre.fait(|c| match c {
            OrdreDesEngagements::LePremierCommence => jours.sort_by_key(|x| (x.jour, x.paie)),
        });
        cas.meme_jour |= jours.windows(2).any(|d| d[0].jour == d[1].jour && d[0].paie != d[1].paie);
        let mut prix_de_la_semaine: BTreeSet<Par<Montant, Heures>> = BTreeSet::new();
        let mut faites = Heures::ZERO;
        let mut amplitude = Montant::ZERO;
        let duree_legale = NonNul::de(regle.seuil).ok_or_else(|| socle::echec::livree(&crate::mots::MOTS, "duree_legale"))?;
        let des_primes = en_attente.primes_de_plusieurs_engagements.partage.fait(|c| match c {
            PrimesEnCommun::SurLaDureeLegale => jours.iter().map(|x| x.primes).sum::<Montant>().par(duree_legale).garde(en_attente.prix_garde.finesse),
        });
        cas.primes_en_commun |= !des_primes.est_nul() && jours.windows(2).any(|d| d[0].paie != d[1].paie);
        // Les paies dans l'ordre de leur premiere heure, et la majoration des heures supplementaires de chacune.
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
            if !paies.iter().any(|(p, _)| *p == x.paie) {
                paies.push((x.paie, Montant::ZERO));
            }
            // Un jour dont aucune ligne ne dit encore son taux : ses heures comptent, sa ligne demande son taux.
            let prix = en_attente.heure_de_la_semaine.taux.fait(|c| match c {
                TauxDeLHeure::DuJour => x.travail.prix_d_une_heure(),
            })?;
            let (Some((_, sous)), Some(prix)) = (x.travail.taux, prix) else { continue };
            cas.plusieurs_taux |= x.travail.plusieurs;
            cas.longue_journee |= x.travail.plusieurs && !x.amplitude.est_nul();
            prix_de_la_semaine.insert(prix);
            for palier in paliers {
                let m = en_attente.amplitude_deduite.sur.fait(|c| match c {
                    SurQuoi::SansLesPrimes => (palier.heures.en_heures() * prix) * palier.taux().en_coefficient(),
                });
                if let Some(s) = paies.iter_mut().find(|(q, _)| *q == x.paie) {
                    s.1 += m;
                }
                if x.paie != sienne {
                    continue;
                }
                match par_palier.iter_mut().find(|y| y.prix == prix && y.primes == des_primes && y.palier.majoration.valeur() == palier.majoration.valeur()) {
                    Some(y) => {
                        y.palier.heures += palier.heures;
                        y.sous = y.sous.min(sous);
                    }
                    None => par_palier.push(AuMemePrix { prix, primes: des_primes, palier, sous }),
                }
            }
        }
        cas.plusieurs_taux |= prix_de_la_semaine.len() > 1;
        deduite += en_attente.amplitude_deduite.tour.fait(|c| match c {
            QuiLaDeduit::ChacunSonTour => {
                let mut reste = amplitude;
                let mut de_la_sienne = Montant::ZERO;
                for (p, des_heures) in paies {
                    let d = des_heures.min(reste);
                    reste -= d;
                    if p == sienne {
                        de_la_sienne = d;
                    }
                }
                de_la_sienne
            }
        });
    }
    cas.primes = par_palier.iter().any(|x| !x.primes.est_nul());
    let mut selon = primes.selon().filter(|_| !par_palier.is_empty()).cloned();
    for x in &par_palier {
        selon = Some(joints(selon, textes_de_la_semaine(&x.palier.majoration, regle, &cas)?));
    }
    let mut out: Vec<Due> = par_palier
        .iter()
        .map(|x| Due { sous: x.sous, quoi: CeQuiEstDu::Majoration { heures: x.palier.heures, prix: x.prix + x.primes, majoration: *x.palier.majoration.valeur() } })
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
            selon = Some(joints(selon, t).joint(&en_attente.amplitude_deduite.source));
        }
        if cas.longue_journee {
            selon = Some(joints(selon, &en_attente.longue_journee.source));
        }
    }
    out.sort_by_key(|l| l.sous);
    Ok(selon.map(|s| Fonde::de(out, s)))
}

/// CE QUE LA SEMAINE A DE PARTICULIER, et que les textes laissent ouvert : ce qu'elle a fait lire de la page de l'editeur.
#[derive(Debug, Clone, Default)]
struct CasDeLaSemaine {
    /// Ses heures n'ont pas toutes le meme taux.
    plusieurs_taux: bool,
    /// Deux engagements y ont des heures le meme jour.
    meme_jour: bool,
    /// Des primes entrent dans le prix de ses heures.
    primes: bool,
    /// Elles viennent de plusieurs engagements, ou rencherissent les heures de plusieurs.
    primes_en_commun: bool,
    /// Une longue journee y a deux taux.
    longue_journee: bool,
}

/// TOUS LES TEXTES QUI ONT FAIT LA MAJORATION `majoration` D'HEURES SUPPLEMENTAIRES DE LA SEMAINE, au taux du jour : ceux des heures
/// payees au mois (`payees`), et ceux du cas.
fn textes_de_la_semaine(majoration: &Fonde<MajorationDeSalaire>, regle: &RegleDeLaSemaine, cas: &CasDeLaSemaine) -> R<Selon> {
    let (mots, regles) = (crate::mots::mots()?, regles()?);
    let en_attente = &regles.en_attente;
    let mut selon = majoration
        .selon()
        .clone()
        .joint(HeuresSupplementaires::definition()?)
        .joint(MajorationDeSalaire::definition()?)
        .joint(&mots.remuneration_horaire.source)
        .joint(mots.remuneration_des_heures_en_plus.texte())
        .joint(&en_attente.prix_garde.source);
    if let Some(t) = &regle.semaine {
        selon = selon.joint(t);
    }
    for (vaut, texte) in [
        (cas.plusieurs_taux, &en_attente.heure_de_la_semaine.source),
        (cas.meme_jour, &en_attente.engagements_du_meme_jour.source),
        (cas.primes, &en_attente.prime_sans_jour.source),
        (cas.primes_en_commun, &en_attente.primes_de_plusieurs_engagements.source),
        (regle.par_annee(), &en_attente.annee_des_heures.source),
    ] {
        if vaut {
            selon = selon.joint(texte);
        }
    }
    Ok(selon)
}
