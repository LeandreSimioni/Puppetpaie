//! LES LIMITES DES FRAIS : dans quelle situation, pour quelle depense, jusqu'a combien.

use super::faits::{self, remplis, si, Situation};
use super::mesures::notion;
use super::seuils::Effet;
use super::{Calculs, Lecteur, Lu, Phrase, Regle};
use crate::mots::{UnMot, Vocabulaire};
use crate::source::{Fondement, Source};
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Coefficient, Grandeur, Jours, Montant, NombreDeMois, Par, Repas};

/// UN MOT DES FRAIS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MotDesFrais {
    Depense(Depense),
    Lieu(Lieu),
    Fait(Fait),
    AutresDepartements,
    Residence,
    HorairesParticuliers,
    Indemnite,
    Exoneration,
    FraisProfessionnels,
}

/// CE QU'UNE INDEMNITE COMPENSE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Depense {
    Repas,
    Logement,
    HebergementProvisoire,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Lieu {
    Restaurant,
    LieuDeTravail,
}

pub(super) fn mots_des_frais(m: &Vocabulaire) -> [(&UnMot, MotDesFrais); 18] {
    [
        (&m.repas, MotDesFrais::Depense(Depense::Repas)),
        (&m.logement, MotDesFrais::Depense(Depense::Logement)),
        (&m.hebergement_provisoire, MotDesFrais::Depense(Depense::HebergementProvisoire)),
        (&m.restaurant, MotDesFrais::Lieu(Lieu::Restaurant)),
        (&m.lieu_de_travail, MotDesFrais::Lieu(Lieu::LieuDeTravail)),
        (&m.deplacement, MotDesFrais::Fait(Fait::EnDeplacement)),
        (&m.hors_des_locaux, MotDesFrais::Fait(Fait::HorsDesLocaux)),
        (&m.grand_deplacement, MotDesFrais::Fait(Fait::GrandDeplacement)),
        (&m.metropole, MotDesFrais::Fait(Fait::EnMetropole)),
        (&m.a_paris, MotDesFrais::Fait(Fait::AParis)),
        (&m.attente_d_un_logement, MotDesFrais::Fait(Fait::AttendUnLogement)),
        (&m.mobilite_professionnelle, MotDesFrais::Fait(Fait::EnMobilite)),
        (&m.autres_departements, MotDesFrais::AutresDepartements),
        (&m.residence, MotDesFrais::Residence),
        (&m.horaires_particuliers, MotDesFrais::HorairesParticuliers),
        (&m.indemnite_de_frais, MotDesFrais::Indemnite),
        (&m.exoneration, MotDesFrais::Exoneration),
        (&m.frais_professionnels, MotDesFrais::FraisProfessionnels),
    ]
}

/// UN FAIT DONT UNE LIMITE DEPEND.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Fait {
    EnMetropole,
    EnDeplacement,
    HorsDesLocaux,
    NePeutPasRentrer,
    GrandDeplacement,
    AParis,
    AttendUnLogement,
    /// Il change de residence pour son emploi.
    EnMobilite,
    Contraint(Lieu),
    HorairesParticuliers,
}

/// LE FRAIS QU'UNE LIGNE REMBOURSE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Frais {
    Repas(RepasPris),
    Logement(LogementPris),
}

/// COMMENT UN REPAS EST PRIS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepasPris {
    GrandDeplacement,
    PetitDeplacement,
    SurLeLieuDeTravail,
}

/// QUEL LOGEMENT, ET OU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogementPris {
    AParis,
    DansUnAutreDepartement,
    Provisoire,
}

impl Frais {
    fn est(self, fait: Fait) -> bool {
        match self {
            Frais::Repas(r) => match fait {
                Fait::EnMetropole => true,
                Fait::EnDeplacement | Fait::HorsDesLocaux | Fait::NePeutPasRentrer => r != RepasPris::SurLeLieuDeTravail,
                Fait::GrandDeplacement | Fait::Contraint(Lieu::Restaurant) => r == RepasPris::GrandDeplacement,
                Fait::Contraint(Lieu::LieuDeTravail) | Fait::HorairesParticuliers => r == RepasPris::SurLeLieuDeTravail,
                Fait::AParis | Fait::AttendUnLogement | Fait::EnMobilite => false,
            },
            Frais::Logement(l) => match fait {
                Fait::EnMetropole => true,
                Fait::EnDeplacement | Fait::HorsDesLocaux | Fait::NePeutPasRentrer | Fait::GrandDeplacement => l != LogementPris::Provisoire,
                Fait::AParis => l == LogementPris::AParis,
                Fait::AttendUnLogement | Fait::EnMobilite => l == LogementPris::Provisoire,
                Fait::Contraint(_) | Fait::HorairesParticuliers => false,
            },
        }
    }

    fn compense(self, depense: Depense) -> bool {
        match self {
            Frais::Repas(_) => depense == Depense::Repas,
            Frais::Logement(LogementPris::Provisoire) => depense == Depense::HebergementProvisoire,
            Frais::Logement(_) => depense == Depense::Logement,
        }
    }
}

type Faits = faits::Faits<Fait>;

/// LA LIMITE QU'UNE PHRASE DIT, par repas ou par jour selon la depense.
#[derive(Debug, Clone)]
struct LimiteDite {
    faits: Faits,
    depense: Depense,
    au_plus: Montant,
    /// Les premiers mois pendant lesquels elle vaut.
    mois: Option<NombreDeMois>,
    a_compter_du: Option<Jour>,
    sources: Vec<Source>,
}

/// LA LIMITE A LAQUELLE UNE PHRASE RENVOIE : celle que dit la phrase de ce fait.
#[derive(Debug, Clone)]
struct Renvoi {
    faits: Faits,
    depense: Depense,
    vers: Fait,
    /// Il vaut pour les limites de ce jour et celles d'avant, pas pour les suivantes.
    a_compter_du: Option<Jour>,
    source: Source,
}

#[derive(Debug)]
pub(super) struct Limites {
    dites: Vec<LimiteDite>,
    renvois: Vec<Renvoi>,
}

/// LE MONTANT QU'UNE PHRASE DIT, elle-meme ou par l'alinea d'un article.
#[derive(Debug, Clone, PartialEq)]
enum AuPlus {
    Montant(Montant),
    CeluiDe { alinea: Coefficient, article: String },
}

/// UN MONTANT, et ce que la phrase dit de lui seul.
#[derive(Debug, Clone)]
struct UnMontant {
    au_plus: AuPlus,
    a_compter_du: Option<Jour>,
    faits: Faits,
}

/// CE QU'UNE PHRASE DIT D'UNE INDEMNITE.
struct Dite {
    faits: Faits,
    depense: Depense,
    mois: Option<NombreDeMois>,
    montants: Vec<UnMontant>,
    /// Elle rappelle la limite d'un autre fait.
    vers: Option<Fait>,
}

/// LA LIMITE D'UN FRAIS, lue dans une phrase, et cette phrase.
#[derive(Debug, Clone)]
pub struct LimiteDUnFrais<B: Grandeur> {
    au_plus: Par<Montant, B>,
    source: Fondement,
}

impl<B: Grandeur> LimiteDUnFrais<B> {
    pub(super) fn de(au_plus: Par<Montant, B>, source: Fondement) -> LimiteDUnFrais<B> {
        LimiteDUnFrais { au_plus, source }
    }

    pub fn au_plus(&self) -> Par<Montant, B> {
        self.au_plus
    }

    pub fn source(&self) -> &Fondement {
        &self.source
    }
}

impl Calculs {
    pub fn limite_d_un_repas(&self, pris: RepasPris, jour: Jour) -> R<LimiteDUnFrais<Repas>> {
        self.limites_des_frais.d_un_repas(pris, jour)
    }

    pub fn limite_d_un_logement(&self, pris: LogementPris, jour: Jour) -> R<LimiteDUnFrais<Jours>> {
        self.limites_des_frais.d_un_logement(pris, jour)
    }

    /// LES FORMULES QUE LA GRAMMAIRE A LUES dans les phrases des frais.
    pub fn formules_des_frais(&self) -> Vec<String> {
        let l = &self.limites_des_frais;
        l.dites.iter().map(ToString::to_string).chain(l.renvois.iter().map(ToString::to_string)).collect()
    }
}

impl Limites {
    pub(super) fn d_un_repas(&self, pris: RepasPris, jour: Jour) -> R<LimiteDUnFrais<Repas>> {
        self.de(Frais::Repas(pris), jour)
    }

    pub(super) fn d_un_logement(&self, pris: LogementPris, jour: Jour) -> R<LimiteDUnFrais<Jours>> {
        self.de(Frais::Logement(pris), jour)
    }

    /// LA LIMITE DE CE FRAIS : celle des phrases dont il remplit chaque condition, a compter du dernier jour qu'elles
    /// disent ; un renvoi, quand il remplit les siennes, dit laquelle.
    fn de<B: Grandeur>(&self, frais: Frais, jour: Jour) -> R<LimiteDUnFrais<B>> {
        let remplit = |faits: &Faits| remplis(faits, |f| frais.est(f));
        let siennes: Vec<&LimiteDite> = self
            .dites
            .iter()
            .filter(|l| frais.compense(l.depense) && l.a_compter_du.is_none_or(|d| d <= jour))
            .filter(|l| remplit(&l.faits))
            .collect();
        let dernier = siennes.iter().map(|l| l.a_compter_du).max().ok_or_else(|| socle::fichiers::absent("la limite d'un frais"))?;
        let renvois: Vec<&Renvoi> = self.renvois.iter().filter(|r| dernier <= r.a_compter_du && frais.compense(r.depense) && frais.est(r.vers) && remplit(&r.faits)).collect();
        let retenues: Vec<&LimiteDite> = siennes.into_iter().filter(|l| l.a_compter_du == dernier && renvois.iter().all(|r| l.faits.get(&r.vers) == Some(&true))).collect();
        match retenues.split_first() {
            Some((l, autres)) if autres.iter().all(|a| a.au_plus == l.au_plus) => {
                let mut sources: Vec<Source> = Vec::new();
                for s in retenues.iter().flat_map(|l| &l.sources).chain(renvois.iter().map(|r| &r.source)) {
                    if !sources.contains(s) {
                        sources.push(s.clone());
                    }
                }
                Ok(LimiteDUnFrais { au_plus: Par::pour_un(l.au_plus), source: Fondement::de(sources.into()) })
            }
            _ => Err(socle::refus!("Deux textes disent deux limites du même frais ({:?}).", frais)),
        }
    }
}

impl std::fmt::Display for Fait {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let mots = crate::mots::mots().map_err(|_| std::fmt::Error)?;
        let du_texte = |mot: MotDesFrais| {
            let (trouve, _) = mots_des_frais(&mots).into_iter().find(|(_, m)| *m == mot).ok_or(std::fmt::Error)?;
            trouve.facons.premiere().map_err(|_| std::fmt::Error)
        };
        match self {
            Fait::NePeutPasRentrer => write!(f, "ne peut regagner {}", du_texte(MotDesFrais::Residence)?),
            Fait::Contraint(lieu) => write!(f, "contraint de prendre son repas {}", du_texte(MotDesFrais::Lieu(*lieu))?),
            Fait::HorairesParticuliers => f.write_str(du_texte(MotDesFrais::HorairesParticuliers)?),
            Fait::EnMetropole | Fait::EnDeplacement | Fait::HorsDesLocaux | Fait::GrandDeplacement | Fait::AParis | Fait::AttendUnLogement | Fait::EnMobilite => f.write_str(du_texte(MotDesFrais::Fait(*self))?),
        }
    }
}

impl std::fmt::Display for LimiteDite {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let (indemnite, unite) = match self.depense {
            Depense::Repas => ("indemnité de repas", "repas"),
            Depense::Logement => ("indemnité de logement et de petit déjeuner", "jour"),
            Depense::HebergementProvisoire => ("indemnité d'hébergement provisoire et de nourriture", "jour"),
        };
        write!(f, "{} ALORS exonéré = le plus petit de [{}] et {} par {}", si(&self.faits), indemnite, socle::texte::euros(self.au_plus), unite)?;
        if let Some(m) = self.mois {
            write!(f, ", {} mois au plus", socle::texte::virgule(m))?;
        }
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
        let (mut rappels, mut par_un_article) = (Vec::new(), Vec::new());
        for s in textes.sources() {
            let phrase = self.phrase(s)?;
            let dites = match phrase.son_annee() {
                Some(annee) => vec![phrase.limite_d_un_tableau(annee)?],
                None => phrase.limites_d_un_frais()?,
            };
            for d in dites {
                for m in d.montants {
                    let mut faits = d.faits.clone();
                    faits.extend(m.faits);
                    let limite = |au_plus| LimiteDite { faits, depense: d.depense, au_plus, mois: d.mois, a_compter_du: m.a_compter_du, sources: vec![s.clone()] };
                    match (m.au_plus, d.vers) {
                        (AuPlus::Montant(au_plus), None) => limites.dites.push(limite(au_plus)),
                        (AuPlus::Montant(au_plus), Some(vers)) => {
                            let rappel = limite(au_plus);
                            limites.renvois.push(Renvoi { faits: rappel.faits.clone(), depense: rappel.depense, vers, a_compter_du: rappel.a_compter_du, source: s.clone() });
                            rappels.push((s, rappel));
                        }
                        (AuPlus::CeluiDe { alinea, article }, None) => par_un_article.push((s, limite(Montant::ZERO), alinea, article)),
                        (AuPlus::CeluiDe { .. }, Some(_)) => return Err(self.faute(s, "elle renvoie deux fois")),
                    }
                }
            }
        }
        for (s, r) in &rappels {
            let vers = |l: &&LimiteDite| l.a_compter_du == r.a_compter_du && r.faits.iter().all(|(f, vrai)| l.faits.get(f) == Some(vrai));
            if !limites.dites.iter().filter(vers).any(|l| l.au_plus == r.au_plus) {
                return Err(self.faute(s, "la limite qu'elle rappelle n'est pas celle qu'une autre dit"));
            }
        }
        for (s, mut l, alinea, article) in par_un_article {
            let dit = limites.dites.iter().find(|d| d.depense == l.depense && d.sources.iter().any(|x| x.est_du_texte_de(s) && est_l_alinea(x, &article, alinea)));
            let dit = dit.ok_or_else(|| self.faute(s, "elle renvoie à un article qui ne se lit pas"))?.clone();
            l.au_plus = dit.au_plus;
            l.sources.extend(dit.sources);
            limites.dites.push(l);
        }
        Ok(limites)
    }
}

/// Cette source est-elle cet alinea de cet article (« art. 3, 1° ») ?
fn est_l_alinea(s: &Source, article: &str, alinea: Coefficient) -> bool {
    let mots = s.article_dit().map(|a| super::en_mots(&a));
    mots.as_deref().and_then(<[String]>::split_last).is_some_and(|(dernier, avant)| {
        avant.ends_with(&["art".to_string(), article.to_string()]) && socle::valeur_de_texte::nombre_en_tete::<Coefficient>(dernier).is_some_and(|(n, _)| n == alinea)
    })
}

/// L'indemnite dont une phrase parle, a mesure qu'on la lit.
#[derive(Default)]
struct Indemnite {
    depense: Option<Depense>,
    exoneree: bool,
    vers: Option<Fait>,
    mois: Option<NombreDeMois>,
    montants: Vec<UnMontant>,
}

impl Indemnite {
    /// Ce qui en est dit, quand tout l'est.
    fn dite(self, faits: &Faits) -> Option<Dite> {
        let complete = !self.montants.is_empty() && self.montants.iter().all(|m| !faits.is_empty() || !m.faits.is_empty());
        (complete && (self.exoneree || self.vers.is_some()))
            .then(|| Some(Dite { faits: faits.clone(), depense: self.depense?, mois: self.mois, montants: self.montants, vers: self.vers }))
            .flatten()
    }

    fn un_montant(&mut self, au_plus: AuPlus) -> bool {
        self.montants.push(UnMontant { au_plus, a_compter_du: None, faits: Faits::new() });
        true
    }
}

impl Phrase<'_> {
    fn son_annee(&self) -> Option<socle::mois::Annee> {
        self.reste.clone().find_map(|l| if let Lu::Annee(a) = l { Some(a) } else { None })
    }

    /// LA LIMITE QU'UN TABLEAU DIT POUR UNE ANNEE : son titre annonce des depenses et des faits, la rangee en retient une.
    fn limite_d_un_tableau(mut self, annee: socle::mois::Annee) -> R<Dite> {
        use MotDesFrais as M;
        let (mut faits, mut annoncees, mut i) = (Faits::new(), Vec::<Depense>::new(), Indemnite::default());
        let (mut de_l_annee, mut nie) = (false, false);
        while let Some(lu) = self.reste.next() {
            let a_sa_place = match lu {
                Lu::Annee(a) => a == annee && !std::mem::replace(&mut de_l_annee, true),
                Lu::Regle(Regle::Effet(Effet::Exonere)) => {
                    i.exoneree = true;
                    // « Pour etre exonerees, les indemnites doivent respecter les limites suivantes. »
                    self.reste.next_if_eq(&Lu::Regle(Regle::Effet(Effet::Assujetti))).is_none() || self.reste.next() == Some(notion("respecter"))
                }
                Lu::DesFrais(M::FraisProfessionnels) => {
                    i.exoneree = true;
                    [Lu::Regle(Regle::Nie), Lu::Regle(Regle::Effet(Effet::Assujetti)), Lu::Regle(Regle::Et), notion("csg"), notion("crds")].into_iter().all(|l| self.reste.next() == Some(l))
                }
                Lu::Notion(_) if lu == notion("indemnite") => true,
                Lu::Qui(_) => true,
                Lu::DesFrais(M::Fait(f)) if !nie => faits.insert(f, true) != Some(false),
                Lu::DesFrais(M::AutresDepartements) => faits.insert(Fait::AParis, false).is_none(),
                Lu::Regle(Regle::Non) => !std::mem::replace(&mut nie, true),
                Lu::Regle(Regle::Contraint) => self.suit(M::Depense(Depense::Repas)) && match self.reste.next() {
                    Some(Lu::DesFrais(M::Lieu(l))) => faits.insert(Fait::Contraint(l), !std::mem::take(&mut nie)).is_none(),
                    _ => false,
                },
                Lu::DesFrais(M::Depense(d)) if annoncees.is_empty() => {
                    annoncees.push(d);
                    while self.reste.next_if_eq(&Lu::Regle(Regle::Et)).is_some() {
                        match self.reste.next() {
                            Some(Lu::DesFrais(M::Depense(d))) => annoncees.push(d),
                            _ => return Err(self.faute("elle annonce autre chose que des dépenses")),
                        }
                    }
                    true
                }
                Lu::DesFrais(M::Depense(d)) => annoncees.contains(&d) && {
                    annoncees = vec![d];
                    true
                },
                Lu::Regle(Regle::DansLaLimiteDe) => matches!(self.reste.peek(), Some(Lu::Mois(_))),
                Lu::Mois(n) => i.mois.replace(n).is_none(),
                Lu::Regle(Regle::ParJour) => true,
                Lu::Montant(m) => i.montants.is_empty() && i.un_montant(AuPlus::Montant(m)),
                _ => false,
            };
            if !a_sa_place {
                return Err(self.faute("un de ses mots n'est pas à sa place"));
            }
        }
        let [depense] = annoncees[..] else { return Err(self.faute("elle ne dit pas quelle dépense")) };
        i.depense = Some(depense);
        i.montants.iter_mut().for_each(|m| m.a_compter_du = Some(annee.premier_jour()));
        i.dite(&faits).filter(|_| de_l_annee && !nie).ok_or_else(|| self.faute("elle ne dit pas son année, sa situation, ou sa limite"))
    }

    /// LES LIMITES QU'ELLE DIT : « lorsque » une situation, une indemnite est exoneree dans la limite d'un montant.
    fn limites_d_un_frais(mut self) -> R<Vec<Dite>> {
        use MotDesFrais as M;
        const PLACE: &str = "un de ses mots n'est pas à sa place";
        const INCOMPLETE: &str = "elle ne dit pas dans quelle situation, quelle indemnité, ou quelle limite";
        let (mut s, mut i, mut dites) = (Situation::default(), Indemnite::default(), Vec::new());
        while let Some(lu) = self.reste.next() {
            let nommee = i.depense.is_some();
            let a_sa_place = match lu {
                Lu::Regle(Regle::SiNonDemontre) if s.faits.is_empty() => !std::mem::replace(&mut s.nie, true),
                Lu::Regle(Regle::Et | Regle::Lorsque) if !nommee => {
                    s.nie = false;
                    !s.ou
                }
                Lu::Regle(Regle::Et) => i.exoneree,
                Lu::Regle(Regle::DansCeCas) => !s.faits.is_empty(),
                Lu::Qui(_) | Lu::DesFrais(M::FraisProfessionnels) => true,
                Lu::Regle(Regle::Ou) if s.dernier.is_some() && !nommee => !std::mem::replace(&mut s.ou, true),
                Lu::DesFrais(M::Fait(f)) if !s.nie => match i.montants.last_mut() {
                    Some(m) => s.faits.get(&f) == Some(&true) || m.faits.insert(f, true).is_none(),
                    None => s.dit(f, true).is_some(),
                },
                Lu::DesFrais(M::AutresDepartements) => i.montants.last_mut().is_some_and(|m| m.faits.insert(Fait::AParis, false).is_none()),
                Lu::Regle(Regle::Empeche) if !s.nie => self.suit(M::Residence) && {
                    self.suit(M::Depense(Depense::Repas));
                    s.dit(Fait::NePeutPasRentrer, true).is_some()
                },
                Lu::Regle(Regle::NonDemontre) => !std::mem::replace(&mut s.nie, true),
                Lu::Regle(Regle::Cause) => {
                    if self.reste.next_if_eq(&Lu::Regle(Regle::Ou)).is_some() && self.reste.next() != Some(Lu::Regle(Regle::Cause)) {
                        return Err(self.faute(PLACE));
                    }
                    matches!(self.reste.peek(), Some(Lu::Regle(Regle::Contraint | Regle::YContraint)))
                }
                Lu::Regle(Regle::Contraint) => self.suit(M::Depense(Depense::Repas)) && {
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
                Lu::DesFrais(M::Indemnite) if !nommee && !s.ou => match self.reste.next() {
                    Some(Lu::DesFrais(M::Depense(d))) => i.depense.replace(d).is_none(),
                    _ => false,
                },
                Lu::Regle(Regle::SAgissantDe) if nommee => {
                    dites.push(std::mem::take(&mut i).dite(&s.faits).ok_or_else(|| self.faute(INCOMPLETE))?);
                    true
                }
                Lu::Regle(Regle::LimitePrevuePour) if !nommee && !s.ou => {
                    i.depense = self.suit(M::Depense(Depense::Repas)).then_some(Depense::Repas);
                    i.vers = self.suit(M::Fait(Fait::HorsDesLocaux)).then_some(Fait::HorsDesLocaux);
                    match self.reste.next() {
                        Some(Lu::Montant(m)) => i.depense.is_some() && i.vers.is_some() && i.un_montant(AuPlus::Montant(m)),
                        _ => false,
                    }
                }
                Lu::Regle(Regle::CelleCi) => nommee,
                Lu::DesFrais(M::Exoneration) => {
                    i.exoneree = true;
                    true
                }
                Lu::Regle(Regle::DansLaLimiteDe) if nommee && i.exoneree && i.montants.is_empty() => match self.reste.next() {
                    Some(Lu::Montant(m)) => i.un_montant(AuPlus::Montant(m)),
                    Some(Lu::DeLAlinea(alinea)) => match self.reste.next() {
                        Some(Lu::Article(article)) => i.un_montant(AuPlus::CeluiDe { alinea, article }),
                        _ => false,
                    },
                    _ => false,
                },
                Lu::Montant(m) if !i.montants.is_empty() => i.un_montant(AuPlus::Montant(m)),
                Lu::Regle(Regle::ParRepas) => !i.montants.is_empty() && i.depense == Some(Depense::Repas),
                Lu::Regle(Regle::ParJour) => !i.montants.is_empty() && i.depense != Some(Depense::Repas),
                Lu::Regle(Regle::PourUneDuree) if !i.montants.is_empty() => match self.reste.next() {
                    Some(Lu::Mois(n)) => i.mois.replace(n).is_none(),
                    _ => false,
                },
                Lu::Mois(n) if !i.montants.is_empty() => i.mois.replace(n).is_none(),
                Lu::Jour(j) => i.montants.last_mut().is_some_and(|m| m.a_compter_du.replace(j).is_none()),
                _ => false,
            };
            if !a_sa_place {
                return Err(self.faute(PLACE));
            }
        }
        dites.push(i.dite(&s.faits).ok_or_else(|| self.faute(INCOMPLETE))?);
        Ok(dites)
    }

    fn suit(&mut self, mot: MotDesFrais) -> bool {
        self.reste.next_if_eq(&Lu::DesFrais(mot)).is_some()
    }
}
