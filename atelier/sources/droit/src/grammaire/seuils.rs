//! LES SEUILS D'EFFECTIF : a partir de combien de salaries un texte oblige, dispense ou ouvre un droit.

use super::faits::{si, Faits};
use super::{Calculs, Cas, Lecteur, Lu, MotCalcule, MotDeLaPaie, Phrase, Qui, Regle};
use crate::mots::{NomDeCotisation, NomDePublic, UnMot, Vocabulaire};
use crate::regles::SeuilDEffectif;
use crate::source::{Fondement, Source};
use socle::date::{Duree, EnMois, Jour};
use socle::echec::R;
use socle::grandeurs::{Effectif, Taux};
use socle::mois::JourDUnMois;
use socle::valeur_de_texte::Borne;

/// UN MOT DES SEUILS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MotDesSeuils {
    Franchissement,
    Seuil,
    Comite,
    MembresDuComite,
    HeureSupplementaire,
    DeductionDesHeuresSupplementaires,
    EmploiDesTravailleursHandicapes,
    PrevoyanceComplementaire,
    DispositifDActivitesSociales,
    EffortDeConstruction,
    Paie,
    PeriodeDeTravail,
    Echeances,
}

pub(super) fn mots_des_seuils(m: &Vocabulaire) -> [(&UnMot, MotDesSeuils); 12] {
    [
        (&m.franchissement, MotDesSeuils::Franchissement),
        (&m.seuil_d_effectif, MotDesSeuils::Seuil),
        (&m.comite_social_et_economique, MotDesSeuils::Comite),
        (&m.membres_du_comite, MotDesSeuils::MembresDuComite),
        (&m.deduction_des_heures_supplementaires, MotDesSeuils::DeductionDesHeuresSupplementaires),
        (&m.emploi_des_travailleurs_handicapes, MotDesSeuils::EmploiDesTravailleursHandicapes),
        (&m.prevoyance_complementaire, MotDesSeuils::PrevoyanceComplementaire),
        (&m.dispositif_d_activites_sociales, MotDesSeuils::DispositifDActivitesSociales),
        (&m.effort_de_construction, MotDesSeuils::EffortDeConstruction),
        (&m.paie, MotDesSeuils::Paie),
        (&m.periode_de_travail, MotDesSeuils::PeriodeDeTravail),
        (&m.echeances, MotDesSeuils::Echeances),
    ]
}

/// CE QU'UN TEXTE FAIT D'UNE ENTREPRISE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Effet {
    Assujetti,
    Exonere,
    OuvreDroit,
    Obligatoire,
    Renouvele,
}

/// CE DONT UN SEUIL DECIDE.
#[derive(Debug, Clone, PartialEq)]
enum Objet {
    Mot(MotDesSeuils),
    Cotisation(NomDeCotisation),
    /// Celui dont la phrase d'avant parle.
    LeSien,
}

/// CE QU'UNE PHRASE DIT D'UN SEUIL.
#[derive(Debug, Clone)]
struct Dite {
    faits: Faits<Cas>,
    objet: Objet,
    effet: Effet,
    vrai: bool,
    pendant: Option<Duree<EnMois>>,
    a_compter_du: Option<Jour>,
    y_compris: Vec<NomDePublic>,
    /// Le taux qu'elle demande, au moins, de la remuneration de l'exercice ecoule.
    au_moins: Option<Taux>,
}

/// LES SEUILS QUE LEURS PHRASES DISENT.
#[derive(Debug, Clone)]
pub struct Effectifs {
    pub franchissement: Franchissement,
    pub paie_d_un_apprenti: SeuilDEffectif,
    pub forfait_social: SeuilDEffectif,
    pub comite: ComiteSocialEtEconomique,
    pub deduction_des_heures_supplementaires: SeuilDEffectif,
    pub travailleurs_handicapes: SeuilDEffectif,
    pub echeance_de_la_dsn: EcheanceDeLaDsn,
    pub hors_de_la_casc: SeuilDEffectif,
    pub effort_de_construction: SeuilDEffectif,
    formules: Vec<String>,
}

impl Effectifs {
    pub fn que_la_fiche_dit(&self, seuil: Borne<Effectif>) -> bool {
        seuil.nombre() >= self.echeance_de_la_dsn.effectif.nombre()
    }
}

/// AU BOUT DE COMBIEN DE TEMPS UN SEUIL EST FRANCHI.
#[derive(Debug, Clone)]
pub struct Franchissement {
    pub annees: Duree<EnMois>,
    pub source: Fondement,
}

#[derive(Debug, Clone)]
pub struct ComiteSocialEtEconomique {
    pub effectif: Borne<Effectif>,
    pub pendant: Duree<EnMois>,
    pub mandat: Duree<EnMois>,
    pub source: Fondement,
}

#[derive(Debug, Clone)]
pub struct EcheanceDeLaDsn {
    pub effectif: Borne<Effectif>,
    /// A partir de cet effectif, quand la paie est versee dans le mois du travail.
    pub jour: JourDUnMois,
    pub jour_sinon: JourDUnMois,
    pub source: Fondement,
}

impl Calculs {
    /// LES SEUILS QUE LA GRAMMAIRE A LUS.
    pub fn formules_des_seuils(&self) -> &[String] {
        &self.effectifs.formules
    }
}

pub(super) const TAXE_D_APPRENTISSAGE: NomDeCotisation = NomDeCotisation::du_moteur("taxe_d_apprentissage");
const ACTIVITES_SOCIALES: NomDeCotisation = NomDeCotisation::du_moteur("activites_sociales");

impl Lecteur<'_> {
    pub(super) fn effectifs(&self) -> R<Effectifs> {
        use MotDesSeuils as M;
        let t = &self.mots.seuils_d_effectif;
        let mut formules = Vec::new();
        let mut seuil = |textes: &Fondement, objet: Objet, conditions: &[Cas], du_a_partir: bool| self.seuil(textes, objet, conditions, du_a_partir, &mut formules);
        let paie_d_un_apprenti = seuil(&t.paie_d_un_apprenti, Objet::Cotisation(TAXE_D_APPRENTISSAGE), &[Cas::Apprenti], true)?.0;
        let forfait_social = seuil(&t.forfait_social, Objet::Mot(M::PrevoyanceComplementaire), &[], true)?.0;
        let deduction_des_heures_supplementaires = seuil(&t.deduction_des_heures_supplementaires, Objet::Mot(M::DeductionDesHeuresSupplementaires), &[Cas::DuChampDeLaReduction], true)?.0;
        let travailleurs_handicapes = seuil(&t.travailleurs_handicapes, Objet::Mot(M::EmploiDesTravailleursHandicapes), &[], true)?.0;
        let effort_de_construction = seuil(&t.effort_de_construction, Objet::Mot(M::EffortDeConstruction), &[Cas::AssujettiALaTaxeSurLesSalaires], true)?.0;
        let hors_de_la_casc = seuil(&t.hors_de_la_casc, Objet::Mot(M::DispositifDActivitesSociales), &[Cas::AvecUnCse, Cas::VerseAutantAuxActivites], false)?.0;
        let (du_comite, pendant) = seuil(&t.comite.mise_en_place, Objet::Mot(M::Comite), &[], true)?;
        let comite = ComiteSocialEtEconomique {
            effectif: du_comite.effectif,
            pendant: pendant.ok_or_else(|| socle::fichiers::absent("la durée d'un seuil"))?,
            mandat: self.une_duree(&t.comite.mandat, &[Lu::DesSeuils(M::MembresDuComite), Lu::DesSeuils(M::Comite)], |l| match l {
                Lu::EluPour(d) => Some(*d),
                _ => None,
            })?,
            source: Fondement::reunis(vec![&t.comite.mise_en_place, &t.comite.mandat]).ok_or_else(|| socle::fichiers::absent("le texte d'un seuil"))?,
        };
        let franchi = [Regle::PrisEnCompte, Regle::Lorsque].map(Lu::Regle);
        let atteint = [Regle::Atteint, Regle::Ou, Regle::Atteint].map(Lu::Regle);
        let avant: Vec<Lu> = [Lu::DesSeuils(M::Franchissement), Lu::DesSeuils(M::Seuil)].into_iter().chain(franchi).chain([Lu::DesSeuils(M::Seuil)]).chain(atteint).collect();
        let franchissement = Franchissement {
            annees: self.une_duree(&t.franchissement, &avant, |l| match l {
                Lu::Pendant(d) => Some(*d),
                _ => None,
            })?,
            source: t.franchissement.clone(),
        };
        let echeance_de_la_dsn = self.echeance(&t.echeance_de_la_dsn)?;
        formules.push(format!("SI [seuil atteint ou dépassé] pendant {} de suite ALORS [seuil franchi]", franchissement.annees));
        formules.push(format!("[membres du comité social et économique] élus pour {}", comite.mandat));
        formules.push(format!(
            "SI [{} salariés ou plus] ET [paie versée dans le mois du travail] ALORS [cotisations versées le {} du mois suivant] SINON [le {}]",
            socle::texte::virgule(echeance_de_la_dsn.effectif.nombre()),
            echeance_de_la_dsn.jour.a_ecrire(),
            echeance_de_la_dsn.jour_sinon.a_ecrire()
        ));
        Ok(Effectifs { franchissement, paie_d_un_apprenti, forfait_social, comite, deduction_des_heures_supplementaires, travailleurs_handicapes, echeance_de_la_dsn, hors_de_la_casc, effort_de_construction, formules })
    }

    /// LE SEUIL QUE TOUS CES TEXTES DISENT de cet objet, et la duree pendant laquelle il se tient. Le calcul connait les
    /// `conditions` ; une autre se refuse.
    fn seuil(&self, textes: &Fondement, objet: Objet, conditions: &[Cas], du_a_partir: bool, formules: &mut Vec<String>) -> R<(SeuilDEffectif, Option<Duree<EnMois>>)> {
        let mut dit: Option<(Effectif, Option<Duree<EnMois>>)> = None;
        for s in textes.sources() {
            let d = self.phrase(s)?.seuil()?;
            let mut faits = d.faits.clone();
            let n = d.faits.keys().find_map(|c| c.effectif()).ok_or_else(|| self.faute(s, "elle ne dit aucun effectif"))?.nombre();
            let dessous = faits.remove(&Cas::MoinsDe(n)) == Some(true);
            if d.objet != Objet::LeSien && d.objet != objet {
                return Err(self.faute(s, "elle parle d'autre chose que ce seuil"));
            }
            if faits.keys().collect::<Vec<_>>() != conditions.iter().collect::<Vec<_>>() || faits.values().any(|vrai| !vrai) {
                return Err(self.faute(s, "elle dit une condition que le calcul ne connaît pas"));
            }
            let doit = (d.effet != Effet::Exonere) == d.vrai;
            if (doit != dessous) != du_a_partir {
                return Err(self.faute(s, "elle dit le contraire de ce que le calcul attend"));
            }
            if dit.replace((n, d.pendant)).is_some_and(|avant| avant != (n, d.pendant)) {
                return Err(self.faute(s, "deux textes du même seuil disent deux nombres"));
            }
            formules.push(d.formule(&objet)?);
        }
        let (n, pendant) = dit.ok_or_else(|| socle::fichiers::absent("le texte d'un seuil"))?;
        Ok((SeuilDEffectif { effectif: Borne::moins_de(n), source: textes.clone() }, pendant))
    }

    /// La duree par laquelle ces textes finissent, apres les mots `avant`.
    fn une_duree(&self, textes: &Fondement, avant: &[Lu], duree: impl Fn(&Lu) -> Option<Duree<EnMois>>) -> R<Duree<EnMois>> {
        let mut dite = None;
        for s in textes.sources() {
            let lus = self.lire(s)?;
            let d = lus.split_last().filter(|(_, debut)| *debut == avant).and_then(|(l, _)| duree(l)).ok_or_else(|| self.faute(s, "un de ses mots n'est pas à sa place"))?;
            if dite.replace(d).is_some_and(|x| x != d) {
                return Err(self.faute(s, "deux textes disent deux durées"));
            }
        }
        dite.ok_or_else(|| socle::fichiers::absent("le texte d'une durée"))
    }

    fn echeance(&self, textes: &Fondement) -> R<EcheanceDeLaDsn> {
        use Lu::{DesSeuils as D, Regle as G};
        use MotDesSeuils as M;
        let dites = textes.sources().into_iter().map(|s| Ok((s, self.lire(s)?))).collect::<R<Vec<(&Source, Vec<Lu>)>>>()?;
        match &dites[..] {
            [(s, lus)] => match &lus[..] {
                [G(Regle::Effectue), G(Regle::MoisSuivant), D(M::PeriodeDeTravail), Lu::Mot(MotDeLaPaie::Remuneration), G(Regle::AuPlusTard), D(M::Echeances), Lu::JourDuMois(jour), Lu::Qui(Qui::Employeur), Lu::Effectif, Lu::Cas(Cas::MoinsDe(n), false), G(Regle::Et), D(M::Paie), G(Regle::Effectue), G(Regle::AuCoursDuMemeMois), D(M::PeriodeDeTravail), Lu::JourDuMois(jour_sinon), G(Regle::DansLesAutresCas)] => {
                    Ok(EcheanceDeLaDsn { effectif: Borne::moins_de(*n), jour: *jour, jour_sinon: *jour_sinon, source: textes.clone() })
                }
                _ => Err(self.faute(s, "un de ses mots n'est pas à sa place")),
            },
            _ => Err(socle::fichiers::absent("le texte de l'échéance")),
        }
    }
}

impl Dite {
    fn formule(&self, objet: &Objet) -> R<String> {
        let mots = crate::mots::mots()?;
        let nom = match objet {
            Objet::Cotisation(c) => mots.cotisations.get(c).ok_or_else(|| socle::fichiers::absent("une cotisation"))?.facons.premiere()?,
            Objet::Mot(m) => mots_des_seuils(&mots).into_iter().find(|(_, x)| x == m).ok_or_else(|| socle::fichiers::absent("un mot des seuils"))?.0.facons.premiere()?,
            Objet::LeSien => return Err(socle::fichiers::absent("l'objet d'un seuil")),
        };
        let effet = match self.effet {
            Effet::Assujetti => "assujetti à",
            Effet::Exonere => "exonéré de",
            Effet::OuvreDroit => "droit à",
            Effet::Obligatoire => "obligatoire :",
            Effet::Renouvele => "renouvelé :",
        };
        let mut dite = si(&self.faits);
        if let Some(d) = self.pendant {
            dite.push_str(&format!(" pendant {} de suite", d));
        }
        dite.push_str(&format!(" ALORS {}[{} {}]", if self.vrai { "" } else { "NON " }, effet, nom));
        if let Some(j) = self.a_compter_du {
            dite.push_str(&format!(", à compter du {}", j.jj_mm_aaaa()));
        }
        if let Some(t) = self.au_moins {
            dite.push_str(&format!(", {} % au moins de la rémunération de l'exercice écoulé", socle::texte::virgule(t)));
        }
        for p in &self.y_compris {
            dite.push_str(&format!(", y compris [{}]", mots.publics.get(p).ok_or_else(|| socle::fichiers::absent("un public"))?.facons.premiere()?));
        }
        Ok(dite)
    }
}

impl Phrase<'_> {
    /// CE QU'ELLE FAIT D'UNE ENTREPRISE selon son effectif.
    fn seuil(mut self) -> R<Dite> {
        use MotDesSeuils as M;
        let mut faits: Faits<Cas> = Faits::new();
        let (mut objet, mut effet, mut pendant, mut a_compter_du, mut y_compris, mut au_moins) = (None, None, None, None, Vec::new(), None);
        let (mut nie, mut seulement, mut reserve) = (false, false, false);
        while let Some(lu) = self.reste.next() {
            let a_sa_place = match lu {
                Lu::Cas(cas, vrai) => cas.ajoute(vrai, &mut faits).is_some(),
                // De qui, ou de quoi, elle parle.
                Lu::Qui(_) | Lu::Mot(MotDeLaPaie::Remuneration) | Lu::Regle(Regle::Et) => true,
                Lu::Effectif => matches!(self.reste.peek(), Some(Lu::Cas(Cas::MoinsDe(_), _))),
                Lu::Regle(Regle::Atteint) => faits.keys().any(|c| c.effectif().is_some()),
                Lu::Taux(t) => {
                    let suite = [Lu::Regle(Regle::AuMoins), Lu::Mot(MotDeLaPaie::Remuneration), Lu::Regle(Regle::ExerciceEcoule), Lu::Regle(Regle::PrisEnCompte)];
                    au_moins.replace(t).is_none() && suite.iter().all(|l| self.reste.next_if_eq(l).is_some())
                }
                Lu::PrevuPar(_) => faits.contains_key(&Cas::AssujettiALaTaxeSurLesSalaires),
                Lu::Article(a) => self.lecteur.definit_l_effectif(&a) || au_moins.is_some() && self.lecteur.definit_la_remuneration(&a),
                Lu::Regle(Regle::NEst) => !std::mem::replace(&mut seulement, true),
                Lu::Regle(Regle::QueSi) => std::mem::take(&mut seulement) && effet.is_some(),
                Lu::Regle(Regle::Si) => effet.is_some(),
                Lu::Regle(Regle::Nie) => effet.is_none() && !std::mem::replace(&mut nie, true),
                Lu::Regle(Regle::Effet(e)) => effet.replace((e, !std::mem::take(&mut nie))).is_none(),
                Lu::Pendant(d) => pendant.replace(d).is_none(),
                Lu::Regle(Regle::LeSien) => objet.replace(Objet::LeSien).is_none(),
                Lu::Regle(Regle::Dispose) => self.reste.next() == Some(Lu::DesSeuils(M::Comite)) && Cas::AvecUnCse.ajoute(true, &mut faits).is_some(),
                Lu::Regle(Regle::YCompris) => match self.reste.next() {
                    Some(Lu::Public(p)) => {
                        y_compris.push(p);
                        true
                    }
                    _ => false,
                },
                Lu::Regle(Regle::SousReserveQue) => effet.is_some() && !std::mem::replace(&mut reserve, true),
                Lu::Calcule(MotCalcule::Cotisation(c)) if reserve => {
                    c == ACTIVITES_SOCIALES && self.reste.next() == Some(Lu::Regle(Regle::Vaut)) && self.reste.next() == Some(Lu::Regle(Regle::AuMoinsEgale)) && Cas::VerseAutantAuxActivites.ajoute(true, &mut faits).is_some()
                }
                Lu::Calcule(MotCalcule::Cotisation(c)) => objet.replace(Objet::Cotisation(c)).is_none(),
                Lu::DesSeuils(M::HeureSupplementaire) => self.reste.next() == Some(Lu::Regle(Regle::Effectue)) && match self.reste.next() {
                    Some(Lu::Jour(j)) => a_compter_du.replace(j).is_none(),
                    _ => false,
                },
                Lu::Regle(Regle::AHauteurDe) => objet == Some(Objet::Mot(M::DeductionDesHeuresSupplementaires)),
                Lu::Regle(Regle::ALExpirationDuMandat) => self.reste.next() == Some(Lu::DesSeuils(M::MembresDuComite)) && self.reste.next() == Some(Lu::DesSeuils(M::Comite)),
                Lu::DesSeuils(m) => objet.replace(Objet::Mot(m)).is_none(),
                _ => false,
            };
            if !a_sa_place {
                return Err(self.faute("un de ses mots n'est pas à sa place"));
            }
        }
        match (objet, effet) {
            (Some(objet), Some((effet, vrai))) if !nie && !seulement => Ok(Dite { faits, objet, effet, vrai, pendant, a_compter_du, y_compris, au_moins }),
            _ => Err(self.faute("elle ne dit pas ce que son seuil décide")),
        }
    }
}
