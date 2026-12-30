//! LES LIMITES DES FRAIS : dans quelle situation, pour quelle depense, jusqu'a combien.

use super::{Calculs, Lecteur, Lu, Phrase, Quand, Regle};
use crate::mots::{UnMot, Vocabulaire};
use crate::source::{Fondement, Source};
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Montant, Par, Repas};
use std::collections::BTreeMap;

/// UN MOT DES FRAIS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MotDesFrais {
    Repas,
    Lieu(Lieu),
    Deplacement,
    HorsDesLocaux,
    Residence,
    HorairesParticuliers,
    Indemnite,
    Exoneration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Lieu {
    Restaurant,
    LieuDeTravail,
}

pub(super) fn mots_des_frais(m: &Vocabulaire) -> [(&UnMot, MotDesFrais); 9] {
    [
        (&m.repas, MotDesFrais::Repas),
        (&m.restaurant, MotDesFrais::Lieu(Lieu::Restaurant)),
        (&m.lieu_de_travail, MotDesFrais::Lieu(Lieu::LieuDeTravail)),
        (&m.deplacement, MotDesFrais::Deplacement),
        (&m.hors_des_locaux, MotDesFrais::HorsDesLocaux),
        (&m.residence, MotDesFrais::Residence),
        (&m.horaires_particuliers, MotDesFrais::HorairesParticuliers),
        (&m.indemnite_de_frais, MotDesFrais::Indemnite),
        (&m.exoneration, MotDesFrais::Exoneration),
    ]
}

/// UN FAIT DONT UNE LIMITE DEPEND.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fait {
    EnDeplacement,
    HorsDesLocaux,
    NePeutPasRentrer,
    Contraint(Lieu),
    HorairesParticuliers,
}

/// COMMENT UN REPAS EST PRIS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepasPris {
    AuRestaurant,
    HorsDuRestaurant,
    SurLeLieuDeTravail,
}

impl RepasPris {
    fn est(self, fait: Fait) -> bool {
        match fait {
            Fait::EnDeplacement | Fait::HorsDesLocaux | Fait::NePeutPasRentrer => self != RepasPris::SurLeLieuDeTravail,
            Fait::Contraint(Lieu::Restaurant) => self == RepasPris::AuRestaurant,
            Fait::Contraint(Lieu::LieuDeTravail) | Fait::HorairesParticuliers => self == RepasPris::SurLeLieuDeTravail,
        }
    }
}

type Faits = BTreeMap<Fait, bool>;

/// LA LIMITE QU'UNE PHRASE DIT.
#[derive(Debug, Clone)]
struct LimiteDite {
    faits: Faits,
    au_plus: Par<Montant, Repas>,
    a_compter_du: Option<Jour>,
    source: Source,
}

/// LA LIMITE A LAQUELLE UNE PHRASE RENVOIE : celle que dit la phrase de ce fait.
#[derive(Debug, Clone)]
struct Renvoi {
    faits: Faits,
    vers: Fait,
    source: Source,
}

#[derive(Debug)]
pub(super) struct Limites {
    dites: Vec<LimiteDite>,
    renvois: Vec<Renvoi>,
}

/// CE QU'UNE PHRASE DIT D'UNE LIMITE.
enum Dit {
    Limite(LimiteDite),
    Renvoi(Renvoi, LimiteDite),
}

/// LA LIMITE D'UN REPAS, lue dans une phrase, et cette phrase.
#[derive(Debug, Clone)]
pub struct LimiteDUnRepas {
    par_repas: Par<Montant, Repas>,
    source: Fondement,
}

impl LimiteDUnRepas {
    pub fn par_repas(&self) -> Par<Montant, Repas> {
        self.par_repas
    }

    pub fn source(&self) -> &Fondement {
        &self.source
    }
}

impl Calculs {
    pub fn limite_d_un_repas(&self, pris: RepasPris, jour: Jour) -> R<LimiteDUnRepas> {
        self.limites_des_frais.de(pris, jour)
    }

    /// LES FORMULES QUE LA GRAMMAIRE A LUES dans les phrases des frais.
    pub fn formules_des_frais(&self) -> Vec<String> {
        let l = &self.limites_des_frais;
        l.dites.iter().map(ToString::to_string).chain(l.renvois.iter().map(ToString::to_string)).collect()
    }
}

impl Limites {
    /// LA LIMITE D'UN REPAS PRIS AINSI : celle des phrases dont il remplit chaque condition, a compter du dernier jour qu'elles
    /// disent ; un renvoi, quand il remplit les siennes, dit laquelle.
    fn de(&self, pris: RepasPris, jour: Jour) -> R<LimiteDUnRepas> {
        let remplit = |faits: &Faits| faits.iter().all(|(f, vrai)| pris.est(*f) == *vrai);
        let renvois: Vec<&Renvoi> = self.renvois.iter().filter(|r| remplit(&r.faits)).collect();
        let siennes: Vec<&LimiteDite> = self
            .dites
            .iter()
            .filter(|l| l.a_compter_du.is_none_or(|d| d <= jour) && remplit(&l.faits) && renvois.iter().all(|r| l.faits.get(&r.vers) == Some(&true)))
            .collect();
        let dernier = siennes.iter().map(|l| l.a_compter_du).max().ok_or_else(|| socle::fichiers::absent("la limite d'un repas"))?;
        let retenues: Vec<&LimiteDite> = siennes.into_iter().filter(|l| l.a_compter_du == dernier).collect();
        match retenues.split_first() {
            Some((l, autres)) if autres.iter().all(|a| a.au_plus == l.au_plus) => {
                let sources: Vec<Source> = retenues.iter().map(|l| l.source.clone()).chain(renvois.iter().map(|r| r.source.clone())).collect();
                Ok(LimiteDUnRepas { par_repas: l.au_plus, source: Fondement::de(sources.into()) })
            }
            _ => Err(socle::refus!("Deux textes disent deux limites du même repas ({:?}).", pris)),
        }
    }
}

impl std::fmt::Display for Fait {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Fait::EnDeplacement => "en déplacement",
            Fait::HorsDesLocaux => "hors des locaux",
            Fait::NePeutPasRentrer => "empêché de rentrer",
            Fait::Contraint(Lieu::Restaurant) => "contraint au restaurant",
            Fait::Contraint(Lieu::LieuDeTravail) => "contraint sur le lieu de travail",
            Fait::HorairesParticuliers => "horaires particuliers",
        })
    }
}

fn si(faits: &Faits) -> String {
    let dits: Vec<String> = faits.iter().map(|(f, vrai)| format!("{}[{}]", if *vrai { "" } else { "NON " }, f)).collect();
    format!("SI {}", dits.join(" ET "))
}

impl std::fmt::Display for LimiteDite {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} ALORS exonéré = le plus petit de [indemnité] et {} par repas", si(&self.faits), socle::texte::euros(self.au_plus.dans_sa_case()))?;
        match self.a_compter_du {
            Some(j) => write!(f, ", à compter du {}", j.jj_mm_aaaa()),
            None => Ok(()),
        }
    }
}

impl std::fmt::Display for Renvoi {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} ALORS la limite de [{}]", si(&self.faits), self.vers)
    }
}

impl Lecteur<'_> {
    pub(super) fn limites_des_frais(&self, textes: &Fondement) -> R<Limites> {
        let mut limites = Limites { dites: Vec::new(), renvois: Vec::new() };
        let mut rappels = Vec::new();
        for s in textes.sources() {
            match self.phrase(s)?.limite_d_un_frais()? {
                Dit::Limite(l) => limites.dites.push(l),
                Dit::Renvoi(r, rappel) => {
                    limites.renvois.push(r);
                    rappels.push(rappel);
                }
            }
        }
        for r in &rappels {
            let vers = |l: &&LimiteDite| l.a_compter_du == r.a_compter_du && r.faits.iter().all(|(f, vrai)| l.faits.get(f) == Some(vrai));
            if !limites.dites.iter().filter(vers).any(|l| l.au_plus == r.au_plus) {
                return Err(self.faute(&r.source, "la limite qu'elle rappelle n'est pas celle qu'une autre dit"));
            }
        }
        Ok(limites)
    }
}

/// Les faits qu'une phrase dit, a mesure qu'on la lit.
#[derive(Default)]
struct Situation {
    faits: BTreeMap<Fait, bool>,
    dernier: Option<(Fait, bool)>,
    /// « ou » vient d'etre lu.
    ou: bool,
    nie: bool,
}

impl Situation {
    /// Un fait de plus ; aucun quand « ou » le separe d'un autre fait, ou qu'elle a dit le contraire.
    fn dit(&mut self, fait: Fait, vrai: bool) -> Option<()> {
        if std::mem::take(&mut self.ou) && self.dernier != Some((fait, vrai)) {
            return None;
        }
        self.dernier = Some((fait, vrai));
        (self.faits.insert(fait, vrai).is_none_or(|d| d == vrai)).then_some(())
    }
}

impl Phrase<'_> {
    /// LA LIMITE QU'ELLE DIT : « lorsque » une situation, une indemnite est exoneree dans la limite d'un montant.
    fn limite_d_un_frais(mut self) -> R<Dit> {
        use MotDesFrais as M;
        const PLACE: &str = "un de ses mots n'est pas à sa place";
        let mut s = Situation::default();
        let (mut indemnite, mut exoneree, mut au_plus, mut quand, mut vers) = (false, false, None, Quand::Toujours, None);
        match self.reste.next() {
            Some(Lu::Regle(Regle::Lorsque)) => {}
            Some(Lu::Regle(Regle::SiNonDemontre)) => s.nie = true,
            _ => return Err(self.faute("elle ne dit pas dans quelle situation")),
        }
        while let Some(lu) = self.reste.next() {
            let a_sa_place = match lu {
                Lu::Regle(Regle::Et | Regle::Lorsque) if !indemnite => {
                    s.nie = false;
                    !s.ou
                }
                Lu::Regle(Regle::Et) => exoneree,
                Lu::Qui(_) => true,
                Lu::Regle(Regle::Ou) if s.dernier.is_some() && !indemnite => !std::mem::replace(&mut s.ou, true),
                Lu::DesFrais(M::Deplacement) if !s.nie => s.dit(Fait::EnDeplacement, true).is_some(),
                Lu::DesFrais(M::HorsDesLocaux) if !s.nie => s.dit(Fait::HorsDesLocaux, true).is_some(),
                Lu::Regle(Regle::Empeche) if !s.nie => self.suit(M::Residence) && {
                    self.suit(M::Repas);
                    s.dit(Fait::NePeutPasRentrer, true).is_some()
                },
                Lu::Regle(Regle::NonDemontre) => !std::mem::replace(&mut s.nie, true),
                Lu::Regle(Regle::Cause) => {
                    if self.reste.next_if_eq(&Lu::Regle(Regle::Ou)).is_some() && self.reste.next() != Some(Lu::Regle(Regle::Cause)) {
                        return Err(self.faute(PLACE));
                    }
                    matches!(self.reste.peek(), Some(Lu::Regle(Regle::Contraint | Regle::YContraint)))
                }
                Lu::Regle(Regle::Contraint) => self.suit(M::Repas) && {
                    let vrai = !s.nie;
                    match self.reste.next() {
                        Some(Lu::DesFrais(M::Lieu(l))) => s.dit(Fait::Contraint(l), vrai).is_some(),
                        _ => false,
                    }
                },
                Lu::Regle(Regle::YContraint) => {
                    let vrai = !s.nie;
                    match s.dernier {
                        Some((f @ Fait::Contraint(_), _)) => s.dit(f, vrai).is_some(),
                        _ => false,
                    }
                }
                Lu::Regle(Regle::EnRaisonDe) if !s.nie => self.suit(M::HorairesParticuliers) && {
                    if self.reste.next_if_eq(&Lu::Regle(Regle::TellesQue)).is_some() {
                        while self.suit(M::HorairesParticuliers) || self.reste.next_if_eq(&Lu::Regle(Regle::Ou)).is_some() {}
                    }
                    s.dit(Fait::HorairesParticuliers, true).is_some()
                },
                Lu::DesFrais(M::Indemnite) if !indemnite && !s.ou => {
                    indemnite = self.suit(M::Repas);
                    indemnite
                }
                Lu::Regle(Regle::LimitePrevuePour) if !indemnite && !s.ou => self.suit(M::Repas) && self.suit(M::HorsDesLocaux) && {
                    vers = Some(Fait::HorsDesLocaux);
                    match self.reste.next() {
                        Some(Lu::Montant(m)) => {
                            au_plus = Some(m);
                            true
                        }
                        _ => false,
                    }
                },
                Lu::Regle(Regle::CelleCi) => indemnite,
                Lu::DesFrais(M::Exoneration) => {
                    exoneree = true;
                    true
                }
                Lu::Regle(Regle::DansLaLimiteDe) if indemnite && exoneree && au_plus.is_none() => match self.reste.next() {
                    Some(Lu::Montant(m)) => {
                        au_plus = Some(m);
                        self.reste.next_if_eq(&Lu::Regle(Regle::Par)).is_none() || self.suit(M::Repas)
                    }
                    _ => false,
                },
                Lu::Jour(j) if au_plus.is_some() && quand == Quand::Toujours => {
                    quand = Quand::ACompterDu(j);
                    true
                }
                _ => false,
            };
            if !a_sa_place {
                return Err(self.faute(PLACE));
            }
        }
        let au_plus = au_plus.ok_or_else(|| self.faute("elle ne dit aucune limite"))?;
        if s.faits.is_empty() {
            return Err(self.faute("elle ne dit pas dans quelle situation"));
        }
        let a_compter_du = match quand {
            Quand::ACompterDu(j) => Some(j),
            Quand::Toujours | Quand::Avant => None,
        };
        let limite = LimiteDite { faits: s.faits, au_plus: Par::pour_un(au_plus), a_compter_du, source: self.source.clone() };
        Ok(match vers {
            Some(vers) => Dit::Renvoi(Renvoi { faits: limite.faits.clone(), vers, source: limite.source.clone() }, limite),
            None => Dit::Limite(limite),
        })
    }

    fn suit(&mut self, mot: MotDesFrais) -> bool {
        self.reste.next_if_eq(&Lu::DesFrais(mot)).is_some()
    }
}
