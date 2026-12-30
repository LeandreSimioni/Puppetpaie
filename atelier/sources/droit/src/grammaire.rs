//! LA GRAMMAIRE : elle lit la phrase d'un texte, mot a mot, avec le vocabulaire (`mots`), et le calcul en sort. Un mot que ni
//! l'un ni l'autre ne connait, et le logiciel ne se fabrique pas.

use crate::mots::{mots, Facons, Vocabulaire};
use crate::source::{Fondement, Source};
use socle::echec::R;
use socle::date::Jour;
use socle::grandeurs::{Coefficient, Montant, Taux};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

/// Un mot que la paie donne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mot {
    Remuneration,
    Plafond,
}

/// Un mot qu'une phrase definit : le calcul qu'elle dit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MotCalcule {
    Tranche1,
    Tranche2,
    Tranches1Et2,
    ContributionDEquilibreTechnique,
    Apec,
    AssietteDuChomage,
    AbattementDeLaCsg,
    AssurancesSociales,
    AssuranceMaladie,
    AssuranceVieillesse,
    AllocationsFamiliales,
    AccidentsDuTravail,
    VersementMobilite,
    FondsNationalDAideAuLogement,
    ContributionSocialeGeneralisee,
    RemboursementDeLaDetteSociale,
    SolidaritePourLAutonomie,
    DialogueSocial,
}

/// A LA CHARGE DE QUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Qui {
    Employeur,
    Salarie,
}

/// Une regle de grammaire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Regle {
    /// Pour qui.
    Pour,
    Si,
    Depasse,
    DansLaLimiteDe,
    Entre,
    Et,
    Fois,
    Vaut,
    ACompterDu,
    ReduitDe,
    ARaisonDe,
    TauxPlein,
    AHauteurDe,
    EstDeduite,
    MemeAssiette,
    MoinsDe,
    /// Le renvoi d'un mot a l'article qui le definit.
    Renvoi,
    /// Un petit mot, sans effet sur le calcul.
    Petit,
}

const REGLES: &[(Regle, &[&str])] = &[
    (Regle::Pour, &["concerne les"]),
    (Regle::Si, &["si"]),
    (Regle::Depasse, &["dépasse", "excède"]),
    (Regle::DansLaLimiteDe, &["dans la limite de", "dans la limite du", "dans la limite d'un", "n'excède pas", "inférieur à", "inférieures à"]),
    (Regle::Entre, &["compris entre", "comprise entre"]),
    (Regle::Et, &["et"]),
    (Regle::Fois, &["fois"]),
    (Regle::Vaut, &["plafond fixé à", "montant égal à", "équivalent de", "soit"]),
    (Regle::ACompterDu, &["a compter du", "à compter du"]),
    (Regle::ReduitDe, &["est réduit de"]),
    (Regle::ARaisonDe, &["sont fixés à raison de"]),
    (Regle::TauxPlein, &["des taux du régime général des salariés", "des taux applicables aux salariés"]),
    (Regle::AHauteurDe, &["est, à hauteur de"]),
    (Regle::EstDeduite, &["admise en déduction du montant brut des sommes payées"]),
    (Regle::MemeAssiette, &["cette contribution a la même assiette que les"]),
    (Regle::MoinsDe, &["occupant moins de"]),
    (Regle::Renvoi, &["mentionné au premier alinéa de l'article", "prévues aux 1°, 2° et 3° de l'article", "visés au 15° de l'article", "mentionné à l'article", "prévu au premier alinéa de l'article", "fixé en application de l'article"]),
    (
        Regle::Petit,
        &[
            "la", "le", "les", "l'", "d'", "de", "de l'", "du", "des", "d'un", "un", "une", "ce", "ce même", "suivants", "est constituée de l'ensemble des", "dont le montant est", "dont le montant", "la valeur du",
            "porte sur", "sur la part de", "la cotisation est calculée sur", "est calculé sur", "sont comprises dans", "bénéficient d'une", "fixée à", "pour leur montant", "est due sur la totalité du", "la totalité du",
            "mentionnées au premier alinéa", "du code de la sécurité sociale", "le taux", "le taux de la", "le taux des", "les taux des", "est fixé à", "est fixé comme indiqué dans le tableau suivant", "sur la totalité de", "sur la totalité des",
            "cotisations assises sur", "ces cotisations sont intégralement", "dues au titre de l'emploi des", "et le taux de la",
            "le taux des contributions sociales est fixé", "1° a", "pour la", "pour les", "pour les autres", "au titre des revenus d'activité et de remplacement", "est instituée une", "au taux de", "due par les",
            "cette contribution est calculée selon les cas", "1° par application d'un taux de", "par application d'un taux de", "sur les", "et perçus par les assurés", "salariés",
        ],
    ),
];

#[derive(Debug, Clone, PartialEq)]
enum Lu {
    Mot(Mot),
    Calcule(MotCalcule),
    Cadre,
    Artiste,
    Qui(Qui),
    Regle(Regle),
    Nombre(Coefficient),
    Taux(Taux),
    Points(Taux),
    Jour(Jour),
    Article(String),
}

/// TANT DE FOIS LE PLAFOND.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Plafonds(Coefficient);

/// LE CALCUL QU'UNE PHRASE DIT, tel que la grammaire l'a lu.
#[derive(Debug, Clone, PartialEq)]
pub struct Calcul {
    /// Elle ne vaut que pour les cadres.
    cadres: bool,
    /// Si la remuneration le depasse.
    si_depasse: Option<Plafonds>,
    au_dela_de: Option<Plafonds>,
    dans_la_limite_de: Plafonds,
}

/// UN CALCUL, AU TAUX QUE SA PHRASE DIT.
#[derive(Debug, Clone, PartialEq)]
pub struct AuTaux {
    pub assiette: Calcul,
    pub taux: Taux,
}

impl AuTaux {
    /// Ce que le taux donne de cette part.
    pub fn de_la_part(&self, part: Montant) -> Montant {
        part * self.taux.en_coefficient()
    }
}

impl Calcul {
    /// Vaut-il pour ce salarie ?
    pub fn vaut_pour(&self, cadre: bool) -> bool {
        cadre || !self.cadres
    }

    /// CE QU'IL DONNE d'une remuneration, `tant_de_fois` disant ce que valent tant de plafonds.
    pub fn de(&self, remuneration: Montant, tant_de_fois: &dyn Fn(Coefficient) -> Montant) -> Montant {
        if self.si_depasse.is_some_and(|p| remuneration <= tant_de_fois(p.0)) {
            return Montant::ZERO;
        }
        let limitee = remuneration.min(tant_de_fois(self.dans_la_limite_de.0));
        match self.au_dela_de {
            Some(p) => Montant::ZERO.max(limitee - tant_de_fois(p.0)),
            None => limitee,
        }
    }

    /// Ce qu'il donne sous ce plafond.
    pub fn sous(&self, remuneration: Montant, plafond: Montant) -> Montant {
        self.de(remuneration, &|n| plafond * n)
    }

    /// Le nombre de plafonds qui le limite.
    pub fn plafonds(&self) -> Coefficient {
        self.dans_la_limite_de.0
    }
}

/// UNE PART D'UNE COTISATION : sur quoi, a la charge de qui, a quel taux.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Part {
    dans_la_limite_de: Option<Plafonds>,
    qui: Qui,
    taux: Taux,
}

/// UNE COTISATION TELLE QUE SES TEXTES LA DISENT A COMPTER D'UN JOUR.
#[derive(Debug, Clone)]
struct Version {
    a_compter_du: Option<Jour>,
    parts: Vec<Part>,
    source: Fondement,
}

/// UNE COTISATION, TELLE QUE SES TEXTES LA DISENT.
#[derive(Debug, Clone)]
pub struct Cotisation {
    versions: Vec<Version>,
}

impl Cotisation {
    /// SON TAUX au jour `jour`, a la charge de `qui`, sur la part sous le plafond ou sur la totalite, et son texte.
    pub fn taux(&self, jour: Jour, qui: Qui, sous_le_plafond: bool) -> Option<(Taux, Fondement)> {
        let v = self.versions.iter().rev().find(|v| v.a_compter_du.is_none_or(|d| d <= jour))?;
        let part = v.parts.iter().find(|p| p.qui == qui && p.dans_la_limite_de.is_some() == sous_le_plafond)?;
        Some((part.taux, v.source.clone()))
    }
}

/// UN TAUX QU'UN TEXTE DIT, et ce texte.
#[derive(Debug, Clone)]
pub struct TauxLu {
    pub taux: Taux,
    pub source: Fondement,
}

/// UNE COTISATION, ET LES POINTS DONT UN TEXTE LA REDUIT.
#[derive(Debug, Clone)]
pub struct CotisationReduite {
    pub pleine: Cotisation,
    pub points: TauxLu,
}

/// LES CALCULS QUE LES PHRASES DU VOCABULAIRE DISENT.
#[derive(Debug)]
pub struct Calculs {
    pub tranche_1: Calcul,
    pub tranche_2: Calcul,
    pub tranche_2_de_la_prevoyance: Calcul,
    pub tranches_1_et_2: Calcul,
    pub contribution_d_equilibre_technique: Calcul,
    pub apec: Calcul,
    pub assiette_du_chomage: Calcul,
    pub abattement_de_la_csg: AuTaux,
    pub assurance_maladie: CotisationReduite,
    pub assurance_vieillesse: Cotisation,
    pub allocations_familiales: CotisationReduite,
    pub contribution_sociale_generalisee: TauxLu,
    pub part_deductible_de_la_csg: TauxLu,
    pub remboursement_de_la_dette_sociale: TauxLu,
    pub solidarite_pour_l_autonomie: Cotisation,
    pub fnal_de_moins_de_cinquante_salaries: Cotisation,
    pub fnal_des_autres_employeurs: Cotisation,
    pub dialogue_social: TauxLu,
    /// La part des taux du regime general que paie un artiste.
    pub tarif_des_artistes: TauxLu,
}

pub fn calculs() -> R<Arc<Calculs>> {
    static CACHE: OnceLock<Arc<Calculs>> = OnceLock::new();
    if let Some(c) = CACHE.get() {
        return Ok(c.clone());
    }
    let mots = mots()?;
    let l = Lecteur::de(&mots);
    let assurance_maladie = l.cotisation_reduite(MotCalcule::AssuranceMaladie, &mots.assurance_maladie)?;
    let c = Arc::new(Calculs {
        tranche_1: l.calcul(MotCalcule::Tranche1, &mots.tranche_1.source)?,
        tranche_2: l.calcul(MotCalcule::Tranche2, &mots.tranche_2.retraite_complementaire)?,
        tranche_2_de_la_prevoyance: l.calcul(MotCalcule::Tranche2, &mots.tranche_2.prevoyance)?,
        tranches_1_et_2: l.calcul(MotCalcule::Tranches1Et2, &mots.tranches_1_et_2.source)?,
        contribution_d_equilibre_technique: l.calcul(MotCalcule::ContributionDEquilibreTechnique, &mots.contribution_d_equilibre_technique.source)?,
        apec: l.calcul(MotCalcule::Apec, &mots.apec.source)?,
        assiette_du_chomage: l.calcul(MotCalcule::AssietteDuChomage, &mots.assiette_du_chomage.source)?,
        abattement_de_la_csg: l.au_taux(MotCalcule::AbattementDeLaCsg, &mots.abattement_de_la_csg.source)?,
        assurance_vieillesse: l.cotisation(MotCalcule::AssuranceVieillesse, &mots.assurance_vieillesse.source, None)?,
        allocations_familiales: l.cotisation_reduite(MotCalcule::AllocationsFamiliales, &mots.allocations_familiales)?,
        contribution_sociale_generalisee: l.seul_taux(MotCalcule::ContributionSocialeGeneralisee, &mots.contribution_sociale_generalisee.source)?,
        part_deductible_de_la_csg: l.taux_lu(&mots.part_deductible_de_la_csg, |lus| match lus {
            [Lu::Calcule(MotCalcule::ContributionSocialeGeneralisee), Lu::Regle(Regle::AHauteurDe), Lu::Points(p), Lu::Regle(Regle::EstDeduite)] => Some(*p),
            _ => None,
        })?,
        remboursement_de_la_dette_sociale: l.seul_taux(MotCalcule::RemboursementDeLaDetteSociale, &mots.remboursement_de_la_dette_sociale.source)?,
        solidarite_pour_l_autonomie: l.cotisation(MotCalcule::SolidaritePourLAutonomie, &mots.solidarite_pour_l_autonomie.source, Some((MotCalcule::AssuranceMaladie, &assurance_maladie.pleine)))?,
        fnal_de_moins_de_cinquante_salaries: l.cotisation(MotCalcule::FondsNationalDAideAuLogement, &mots.fonds_national_d_aide_au_logement.moins_de_cinquante_salaries, None)?,
        fnal_des_autres_employeurs: l.cotisation(MotCalcule::FondsNationalDAideAuLogement, &mots.fonds_national_d_aide_au_logement.autres_employeurs, None)?,
        dialogue_social: l.seul_taux(MotCalcule::DialogueSocial, &mots.dialogue_social.source)?,
        assurance_maladie,
        tarif_des_artistes: l.tarif_des_artistes(&mots.tarif_des_artistes)?,
    });
    l.chaque_facon_sert()?;
    Ok(CACHE.get_or_init(|| c).clone())
}

struct Lecteur<'a> {
    facons: Vec<(Vec<String>, Lu)>,
    mots: &'a Vocabulaire,
    servies: RefCell<BTreeSet<Vec<String>>>,
}

impl<'a> Lecteur<'a> {
    fn de(mots: &'a Vocabulaire) -> Lecteur<'a> {
        let vocabulaire: [(&Facons, Lu); 24] = [
            (&mots.remuneration.facons, Lu::Mot(Mot::Remuneration)),
            (&mots.plafond.facons, Lu::Mot(Mot::Plafond)),
            (&mots.cadre.facons, Lu::Cadre),
            (&mots.tranche_1.facons, Lu::Calcule(MotCalcule::Tranche1)),
            (&mots.tranche_2.facons, Lu::Calcule(MotCalcule::Tranche2)),
            (&mots.tranches_1_et_2.facons, Lu::Calcule(MotCalcule::Tranches1Et2)),
            (&mots.contribution_d_equilibre_technique.facons, Lu::Calcule(MotCalcule::ContributionDEquilibreTechnique)),
            (&mots.apec.facons, Lu::Calcule(MotCalcule::Apec)),
            (&mots.assiette_du_chomage.facons, Lu::Calcule(MotCalcule::AssietteDuChomage)),
            (&mots.abattement_de_la_csg.facons, Lu::Calcule(MotCalcule::AbattementDeLaCsg)),
            (&mots.employeur.facons, Lu::Qui(Qui::Employeur)),
            (&mots.salarie.facons, Lu::Qui(Qui::Salarie)),
            (&mots.artiste_du_spectacle.facons, Lu::Artiste),
            (&mots.assurances_sociales.facons, Lu::Calcule(MotCalcule::AssurancesSociales)),
            (&mots.assurance_maladie.facons, Lu::Calcule(MotCalcule::AssuranceMaladie)),
            (&mots.assurance_vieillesse.facons, Lu::Calcule(MotCalcule::AssuranceVieillesse)),
            (&mots.allocations_familiales.facons, Lu::Calcule(MotCalcule::AllocationsFamiliales)),
            (&mots.accidents_du_travail.facons, Lu::Calcule(MotCalcule::AccidentsDuTravail)),
            (&mots.versement_mobilite.facons, Lu::Calcule(MotCalcule::VersementMobilite)),
            (&mots.fonds_national_d_aide_au_logement.facons, Lu::Calcule(MotCalcule::FondsNationalDAideAuLogement)),
            (&mots.contribution_sociale_generalisee.facons, Lu::Calcule(MotCalcule::ContributionSocialeGeneralisee)),
            (&mots.remboursement_de_la_dette_sociale.facons, Lu::Calcule(MotCalcule::RemboursementDeLaDetteSociale)),
            (&mots.solidarite_pour_l_autonomie.facons, Lu::Calcule(MotCalcule::SolidaritePourLAutonomie)),
            (&mots.dialogue_social.facons, Lu::Calcule(MotCalcule::DialogueSocial)),
        ];
        let du_vocabulaire = vocabulaire.into_iter().flat_map(|(f, lu)| f.toutes().iter().map(move |f| (en_mots(f), lu.clone())));
        let des_regles = REGLES.iter().flat_map(|(r, f)| f.iter().map(|f| (en_mots(f), Lu::Regle(*r))));
        let mut facons: Vec<_> = du_vocabulaire.chain(des_regles).collect();
        facons.sort_by_key(|(f, _)| std::cmp::Reverse(f.len()));
        Lecteur { facons, mots, servies: RefCell::new(BTreeSet::new()) }
    }

    /// LE CALCUL DU MOT `mot`, qui n'a pas de taux.
    fn calcul(&self, mot: MotCalcule, textes: &Fondement) -> R<Calcul> {
        match self.dit(mot, textes)? {
            (assiette, None) => Ok(assiette),
            (_, Some(_)) => Err(socle::refus!("Le texte d'une assiette dit un taux ({:?}).", mot)),
        }
    }

    /// LE CALCUL DU MOT `mot`, et son taux.
    fn au_taux(&self, mot: MotCalcule, textes: &Fondement) -> R<AuTaux> {
        match self.dit(mot, textes)? {
            (assiette, Some(taux)) => Ok(AuTaux { assiette, taux }),
            (_, None) => Err(socle::refus!("Le texte d'un taux n'en dit pas ({:?}).", mot)),
        }
    }

    /// Ce que chacun des textes du mot `mot` dit de meme.
    fn dit(&self, mot: MotCalcule, textes: &Fondement) -> R<(Calcul, Option<Taux>)> {
        let mut dit: Option<(Calcul, Option<Taux>)> = None;
        for s in textes.sources() {
            let (nomme, lu) = self.phrase(s)?.calcul()?;
            if nomme.is_some_and(|n| n != mot) {
                return Err(self.faute(s, "elle définit un autre mot"));
            }
            match &dit {
                Some(d) if *d != lu => return Err(self.faute(s, "deux textes du même mot disent deux calculs")),
                _ => dit = Some(lu),
            }
        }
        dit.ok_or_else(|| socle::fichiers::absent("le texte d'un mot"))
    }

    /// LA COTISATION DU MOT `mot` : ses textes la disent ensemble, ceux qui ont un jour a compter de lui.
    fn cotisation(&self, mot: MotCalcule, textes: &Fondement, deja_dite: Option<(MotCalcule, &Cotisation)>) -> R<Cotisation> {
        let sources = textes.sources();
        let mut dites = Vec::new();
        for s in &sources {
            dites.push((*s, self.phrase(s)?.cotisation(mot, textes, deja_dite)?));
        }
        let mut jours: Vec<Option<Jour>> = dites.iter().map(|(_, d)| d.a_compter_du).filter(Option::is_some).collect();
        if jours.is_empty() {
            jours.push(None);
        }
        jours.sort();
        let mut versions = Vec::new();
        for jour in jours {
            let siennes: Vec<_> = dites.iter().filter(|(_, d)| d.a_compter_du.is_none() || d.a_compter_du == jour).collect();
            let mut ensemble = CotisationDite::default();
            for (s, d) in &siennes {
                ensemble.joindre(d).ok_or_else(|| self.faute(s, "deux textes du même mot disent deux calculs"))?;
            }
            let parts = ensemble.parts().ok_or_else(|| socle::refus!("Les textes d'une cotisation ne disent pas tous ses taux ({:?}).", mot))?;
            versions.push(Version { a_compter_du: jour, parts, source: Fondement::de(siennes.iter().map(|(s, _)| (*s).clone()).collect()) });
        }
        Ok(Cotisation { versions })
    }

    fn cotisation_reduite(&self, mot: MotCalcule, dit: &crate::mots::UneCotisationReduite) -> R<CotisationReduite> {
        let points = self.taux_lu(&dit.reduction, |lus| match lus {
            [Lu::Calcule(m), Lu::Regle(Regle::ReduitDe), Lu::Points(p)] if *m == mot => Some(*p),
            _ => None,
        })?;
        Ok(CotisationReduite { pleine: self.cotisation(mot, &dit.source, None)?, points })
    }

    fn tarif_des_artistes(&self, textes: &Fondement) -> R<TauxLu> {
        self.taux_lu(textes, |lus| match lus {
            [cotisations @ .., Lu::Regle(Regle::ARaisonDe), Lu::Taux(t), Lu::Regle(Regle::TauxPlein)]
                if cotisations.iter().all(|l| matches!(l, Lu::Calcule(_) | Lu::Artiste | Lu::Article(_) | Lu::Regle(Regle::Et))) => Some(*t),
            _ => None,
        })
    }

    /// LE TAUX DU MOT `mot`, que sa phrase dit seul.
    fn seul_taux(&self, mot: MotCalcule, textes: &Fondement) -> R<TauxLu> {
        self.taux_lu(textes, |lus| match lus {
            [Lu::Taux(t), Lu::Calcule(m)] | [Lu::Calcule(m), Lu::Taux(t)] if *m == mot => Some(*t),
            _ => None,
        })
    }

    /// Le taux que `trouve` lit dans chacun des textes, le meme dans tous.
    fn taux_lu(&self, textes: &Fondement, trouve: impl Fn(&[Lu]) -> Option<Taux>) -> R<TauxLu> {
        let mut dit = None;
        for s in textes.sources() {
            let taux = trouve(&self.lire(s)?).ok_or_else(|| self.faute(s, "un de ses mots n'est pas à sa place"))?;
            if dit.is_some_and(|d| d != taux) {
                return Err(self.faute(s, "deux textes du même mot disent deux taux"));
            }
            dit = Some(taux);
        }
        Ok(TauxLu { taux: dit.ok_or_else(|| socle::fichiers::absent("le texte d'un taux"))?, source: textes.clone() })
    }

    fn phrase<'b>(&'b self, source: &'b Source) -> R<Phrase<'b>> {
        Ok(Phrase { lecteur: self, source, reste: self.lire(source)?.into_iter().peekable() })
    }

    fn faute(&self, s: &Source, quoi: &str) -> socle::echec::Echec {
        socle::refus!("La grammaire ne lit pas cette phrase, {} : « {} » ({}).", quoi, &*s.citation, s.nom_a_lire())
    }

    /// LES MOTS DE LA PHRASE, tous connus.
    fn lire(&self, s: &Source) -> R<Vec<Lu>> {
        let mots = en_mots(&s.citation);
        let mut lus = Vec::new();
        let mut reste = &mots[..];
        while let Some(premier) = reste.first() {
            if let Some((f, lu)) = self.facons.iter().find(|(f, _)| reste.starts_with(f)) {
                self.servies.borrow_mut().insert(f.clone());
                reste = &reste[f.len()..];
                if *lu == Lu::Regle(Regle::Renvoi) {
                    let (article, suite) = article_en_tete(reste).ok_or_else(|| self.faute(s, "elle renvoie à un article qui ne se lit pas"))?;
                    lus.push(Lu::Article(article));
                    reste = suite;
                } else if *lu == Lu::Regle(Regle::ACompterDu) {
                    let jour = match reste {
                        [j, m, a, ..] => socle::mois::jour_en_mots(j, m, a),
                        _ => None,
                    };
                    lus.push(Lu::Jour(jour.ok_or_else(|| self.faute(s, "un jour ne se lit pas"))?));
                    reste = &reste[3..];
                } else if *lu != Lu::Regle(Regle::Petit) {
                    lus.push(lu.clone());
                }
                continue;
            }
            let texte = reste.join(" ");
            let Some((n, suite)) = socle::valeur_de_texte::nombre_en_tete::<Coefficient>(&texte) else {
                return Err(self.faute(s, &format!("le mot « {} » n'est pas au dictionnaire", premier)));
            };
            let passes = reste.len() - en_mots(suite).len();
            reste = &reste[passes..];
            let unite: Option<fn(Taux) -> Lu> = match reste.first().map(String::as_str) {
                Some("%") => Some(Lu::Taux),
                Some("point" | "points") => Some(Lu::Points),
                _ => None,
            };
            match unite {
                Some(unite) => {
                    let (taux, _) = socle::valeur_de_texte::nombre_en_tete::<Taux>(&texte).ok_or_else(|| self.faute(s, "un taux ne se lit pas"))?;
                    lus.push(unite(taux));
                    reste = &reste[1..];
                }
                None => lus.push(Lu::Nombre(n)),
            }
        }
        Ok(lus)
    }

    /// CHAQUE FACON DU VOCABULAIRE EST CELLE D'UN TEXTE : une phrase lue, ou la definition du mot, l'emploie.
    fn chaque_facon_sert(&self) -> R<()> {
        let servies = self.servies.borrow();
        let m = self.mots;
        for mot in [&m.remuneration, &m.plafond, &m.cadre, &m.employeur, &m.salarie, &m.artiste_du_spectacle] {
            let (facons, texte) = (&mot.facons, &mot.source);
            for f in facons.toutes() {
                if !servies.contains(&en_mots(f)) && !texte.citations().iter().any(|c| socle::valeur_de_texte::mots_dits_dans(c, f)) {
                    return Err(socle::refus!("Aucun texte ne dit « {} » : cette façon n'est pas au dictionnaire.", f));
                }
            }
        }
        Ok(())
    }

    /// Cet article definit-il le plafond ?
    fn definit_le_plafond(&self, article: &str) -> bool {
        dit_l_article(&self.mots.plafond.source, article)
    }
}

/// Cet article est-il l'un de ces textes ?
fn dit_l_article(textes: &Fondement, article: &str) -> bool {
    textes.sources().iter().any(|s| match &s.legifrance {
        Some(l) => l.article.texte() == article,
        None => s.article_dit().is_some_and(|a| a == article),
    })
}

/// CE QU'UN TEXTE DIT D'UNE COTISATION : sur quoi, qui paie, a quels taux ; un tableau en dit plusieurs, dans l'ordre.
#[derive(Debug, Clone, Default)]
struct CotisationDite {
    a_compter_du: Option<Jour>,
    sur: Vec<Option<Plafonds>>,
    qui: Vec<Qui>,
    taux: Vec<Taux>,
}

impl CotisationDite {
    /// Ce que ce texte ajoute ; aucun quand il dit autre chose.
    fn joindre(&mut self, autre: &CotisationDite) -> Option<()> {
        fn un<T: Clone + PartialEq>(a: &mut Vec<T>, b: &[T]) -> Option<()> {
            if a.is_empty() {
                a.extend_from_slice(b);
            }
            (b.is_empty() || a == b).then_some(())
        }
        un(&mut self.sur, &autre.sur)?;
        un(&mut self.qui, &autre.qui)?;
        un(&mut self.taux, &autre.taux)
    }

    /// SES PARTS : un taux pour chaque payeur nomme, et les payeurs repartis egalement entre ce qui cotise.
    fn parts(&self) -> Option<Vec<Part>> {
        let par_colonne = self.qui.len().checked_div(self.sur.len()).filter(|n| *n > 0)?;
        (self.taux.len() == self.qui.len() && par_colonne * self.sur.len() == self.qui.len()).then(|| {
            let colonnes = self.sur.iter().flat_map(|s| std::iter::repeat_n(*s, par_colonne));
            colonnes.zip(&self.qui).zip(&self.taux).map(|((dans_la_limite_de, qui), taux)| Part { dans_la_limite_de, qui: *qui, taux: *taux }).collect()
        })
    }
}

/// UNE PHRASE QU'ON LIT, mot apres mot.
struct Phrase<'a> {
    lecteur: &'a Lecteur<'a>,
    source: &'a Source,
    reste: std::iter::Peekable<std::vec::IntoIter<Lu>>,
}

impl Phrase<'_> {
    fn faute(&self, quoi: &str) -> socle::echec::Echec {
        self.lecteur.faute(self.source, quoi)
    }

    /// Le mot qu'elle definit, quand elle le nomme, et son calcul.
    fn calcul(mut self) -> R<(Option<MotCalcule>, (Calcul, Option<Taux>))> {
        let (mut nomme, mut nomme_par_sa_limite, mut remuneration, mut cadres) = (None, None, false, false);
        let (mut si_depasse, mut au_dela_de, mut dans_la_limite_de, mut taux) = (None, None, None, None);
        while let Some(lu) = self.reste.next() {
            match lu {
                Lu::Calcule(m) if nomme.is_none() => nomme = Some(m),
                Lu::Mot(Mot::Remuneration) => remuneration = true,
                Lu::Taux(t) if taux.is_none() => taux = Some(t),
                Lu::Regle(Regle::Pour) if self.reste.next() == Some(Lu::Cadre) => cadres = true,
                Lu::Regle(Regle::Si) if self.reste.next() == Some(Lu::Mot(Mot::Remuneration)) && self.reste.next() == Some(Lu::Regle(Regle::Depasse)) => si_depasse = Some(self.plafonds()?.1),
                Lu::Regle(Regle::DansLaLimiteDe) if dans_la_limite_de.is_none() => {
                    let (nom, p) = self.plafonds()?;
                    (nomme_par_sa_limite, dans_la_limite_de) = (nom, Some(p));
                }
                Lu::Regle(Regle::Entre) if dans_la_limite_de.is_none() && au_dela_de.is_none() => {
                    au_dela_de = Some(self.plafonds()?.1);
                    if self.reste.next() != Some(Lu::Regle(Regle::Et)) {
                        return Err(self.faute("« entre » attend « et »"));
                    }
                    dans_la_limite_de = Some(self.plafonds()?.1);
                }
                _ => return Err(self.faute("un de ses mots n'est pas à sa place")),
            }
        }
        if !remuneration {
            return Err(self.faute("elle ne dit pas de quoi elle parle"));
        }
        let dans_la_limite_de = dans_la_limite_de.ok_or_else(|| self.faute("elle ne dit aucune limite"))?;
        Ok((nomme.or(nomme_par_sa_limite), (Calcul { cadres, si_depasse, au_dela_de, dans_la_limite_de }, taux)))
    }

    /// Ce qu'elle dit de la cotisation `mot`.
    fn cotisation(mut self, mot: MotCalcule, textes: &Fondement, deja_dite: Option<(MotCalcule, &Cotisation)>) -> R<CotisationDite> {
        let mut dite = CotisationDite::default();
        while let Some(lu) = self.reste.next() {
            match lu {
                Lu::Calcule(m) if m == mot => {}
                Lu::Article(a) if dit_l_article(textes, &a) => {}
                Lu::Mot(Mot::Remuneration) => {
                    let limite = match self.reste.next_if_eq(&Lu::Regle(Regle::DansLaLimiteDe)) {
                        Some(_) => Some(self.plafonds()?.1),
                        None => None,
                    };
                    dite.sur.push(limite);
                }
                Lu::Regle(Regle::MemeAssiette) => match (self.reste.next(), deja_dite) {
                    (Some(Lu::Calcule(m)), Some((d, autre))) if m == d => dite.sur.extend(autre.versions.iter().flat_map(|v| v.parts.iter().map(|p| p.dans_la_limite_de))),
                    _ => return Err(self.faute("elle renvoie à une assiette qui ne se lit pas")),
                },
                Lu::Regle(Regle::MoinsDe) if matches!(self.reste.next(), Some(Lu::Nombre(_))) => {}
                Lu::Qui(q) => dite.qui.push(q),
                Lu::Taux(t) => dite.taux.push(t),
                Lu::Jour(j) if dite.a_compter_du.is_none() => dite.a_compter_du = Some(j),
                _ => return Err(self.faute("un de ses mots n'est pas à sa place")),
            }
        }
        Ok(dite)
    }

    /// TANT DE FOIS LE PLAFOND : « le plafond », « quatre fois le plafond », « 4 plafonds », « la T1 + T2 (soit huit fois le PSS) ».
    fn plafonds(&mut self) -> R<(Option<MotCalcule>, Plafonds)> {
        let nomme = match self.reste.next_if(|l| matches!(l, Lu::Calcule(_))) {
            Some(Lu::Calcule(m)) => Some(m),
            _ => None,
        };
        self.reste.next_if_eq(&Lu::Regle(Regle::Vaut));
        let fois = match self.reste.next_if(|l| matches!(l, Lu::Nombre(_))) {
            Some(Lu::Nombre(n)) => n,
            _ => Coefficient::UN,
        };
        self.reste.next_if_eq(&Lu::Regle(Regle::Fois));
        if self.reste.next() != Some(Lu::Mot(Mot::Plafond)) {
            return Err(self.faute("une limite est un nombre de plafonds"));
        }
        if let Some(Lu::Article(a)) = self.reste.next_if(|l| matches!(l, Lu::Article(_))) {
            if !self.lecteur.definit_le_plafond(&a) {
                return Err(self.faute("elle renvoie à un article qui ne définit pas le plafond"));
            }
        }
        Ok((nomme, Plafonds(fois)))
    }
}

/// LES MOTS D'UN TEXTE, en minuscules : un nombre garde sa decimale, « % » est un mot, la ponctuation n'en est pas un.
fn en_mots(texte: &str) -> Vec<String> {
    let lettres: Vec<char> = texte.to_lowercase().chars().collect();
    let mut mots: Vec<String> = Vec::new();
    let mut mot = String::new();
    for (i, c) in lettres.iter().enumerate() {
        let decimale = *c == ',' && mot.chars().all(|c| c.is_ascii_digit()) && !mot.is_empty() && lettres.get(i + 1).is_some_and(char::is_ascii_digit);
        if c.is_alphanumeric() || decimale {
            mot.push(*c);
            continue;
        }
        if !mot.is_empty() {
            mots.push(std::mem::take(&mut mot));
        }
        if *c == '%' {
            mots.push("%".to_string());
        }
    }
    if !mot.is_empty() {
        mots.push(mot);
    }
    mots
}

/// L'article par lequel commencent ces mots (« l. 241-3 » : « L241-3 »), et ce qui le suit.
fn article_en_tete(mots: &[String]) -> Option<(String, &[String])> {
    let (partie, reste) = match mots.split_first() {
        Some((p, reste)) if ["l", "r", "d"].contains(&p.as_str()) => (p.to_uppercase(), reste),
        _ => (String::new(), mots),
    };
    let numeros = reste.iter().take_while(|m| m.chars().all(|c| c.is_ascii_digit())).count();
    (numeros > 0).then(|| (format!("{}{}", partie, reste[..numeros].join("-")), &reste[numeros..]))
}
