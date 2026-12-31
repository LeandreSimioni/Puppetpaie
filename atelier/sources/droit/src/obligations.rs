use serde::{Deserialize, Serialize};

use std::sync::{Arc, OnceLock};

use crate::arrets::MotifDArret;
use crate::avis::Selon;
use crate::source::{regle, regles, Fondement};
use socle::date::{Duree, EnJours};
use socle::echec::{Echec, R};
use socle::fichiers::CheminRelatif;
use socle::valeur_de_texte::{Mots, MotsDuTexte};

regles! {
    /// Les textes de `obligations-base.json`.
    pub struct TextesDesObligations {
        pub delai_d_un_signalement: Fondement,
        pub avec_la_mensuelle: AvecLaMensuelle,
        pub obligations: LesObligations,
    }
}

/// LES OBLIGATIONS D'UN ARRET OU D'UNE FIN DE CONTRAT, leurs delais lus dans leurs textes.
#[derive(Debug, Clone)]
pub struct BaseDesObligations {
    pub delai_d_un_signalement: Fondement,
    pub avec_la_mensuelle: AvecLaMensuelle,
    pub obligations: LesObligations,
    pub delais: DelaisDesObligations,
}

/// CE QUE LEURS TEXTES DISENT DES DELAIS.
#[derive(Debug, Clone, Copy)]
pub struct DelaisDesObligations {
    pub signalement: socle::date::JoursOuvres,
    /// Dimanches et jours feries non compris.
    pub accident: socle::paris::DelaiEnHeures,
    pub maladie_professionnelle: Duree<EnJours>,
    /// Des jours francs.
    pub reserves: Duree<EnJours>,
    pub report: JourDuReport,
}

regle! {
    pub struct AvecLaMensuelle {
        pub dit: MotsDuTexte,
    }
}

regles! {
    pub struct LesObligations {
        pub signalement_arret: DeBase,
        pub signalement_arret_rectificatif: DeBase,
        pub signalement_reprise: DeBase,
        pub signalement_fin_contrat: DeBase,
        pub declaration_accident: DeBase,
        pub declaration_maladie_professionnelle: DeBase,
        pub attestation_salaire: DeBase,
    }
}

regles! {
    pub struct DeBase {
        pub delai: Delai,
        pub sauf_motifs: Option<SaufMotifs>,
        pub lieux: Option<Vec<Lieu>>,
        pub pieces: Option<Pieces>,
        pub suites: Option<Suites>,
        pub source: Fondement,
    }
    designe {
        pub libelle: Mots,
        pub destinataire: Mots,
        pub motifs: Option<Vec<MotifDArret>>,
        pub connaissance_presumee: Option<Mots>,
    }
}

regle! {
    pub struct Lieu {
        pub consignes: Option<Vec<MotsDuTexte>>,
    }
    designe {
        pub code: LieuHorsDsn,
        pub court: Mots,
        pub libelle: Mots,
    }
}

impl Lieu {
    pub fn en_entier(&self) -> String {
        std::iter::once(self.libelle.as_str()).chain(self.consignes.iter().flatten().map(MotsDuTexte::as_str)).collect::<Vec<_>>().join(" ")
    }
}

regle! {
    pub struct Pieces {}
    designe {
        pub liste: Vec<Mots>,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LieuHorsDsn {
    Courrier,
    NetEntreprises,
    NetEntreprisesEcran,
    NetEntreprisesEdi,
}

impl LieuHorsDsn {
    pub const TOUS: [LieuHorsDsn; 4] = [LieuHorsDsn::Courrier, LieuHorsDsn::NetEntreprises, LieuHorsDsn::NetEntreprisesEcran, LieuHorsDsn::NetEntreprisesEdi];

    pub fn texte(self) -> &'static str {
        match self {
            LieuHorsDsn::Courrier => "courrier",
            LieuHorsDsn::NetEntreprises => "net-entreprises",
            LieuHorsDsn::NetEntreprisesEcran => "net-entreprises-ecran",
            LieuHorsDsn::NetEntreprisesEdi => "net-entreprises-edi",
        }
    }
}

impl socle::valeur_de_texte::Designation for LieuHorsDsn {}

impl std::fmt::Display for LieuHorsDsn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.texte())
    }
}

impl Serialize for LieuHorsDsn {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.texte())
    }
}

impl<'de> Deserialize<'de> for LieuHorsDsn {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mot = String::deserialize(d)?;
        match LieuHorsDsn::TOUS.into_iter().find(|l| l.texte() == mot) {
            Some(l) => Ok(l),
            None => Err(serde::de::Error::custom(socle::liste::pas_de_la_liste("Lieu", &mot, &LieuHorsDsn::TOUS.map(LieuHorsDsn::texte)))),
        }
    }
}

regle! {
    pub struct SaufMotifs {}
    designe {
        pub codes: Vec<MotifDArret>,
    }
}

regles! {
    pub enum Delai {
        Signalement(DuSignalement),
        Accident(DuDelai),
        MaladieProfessionnelle(DuDelai),
        LeJourMeme(LeJourMeme),
        DesQuePossible(DesQuePossible),
    }
}

regles! {
    pub struct DuSignalement {}
    designe {
        pub apres: Mots,
    }
}

regles! {
    pub struct DuDelai {
        pub source: Fondement,
    }
    designe {
        pub apres: Mots,
    }
}

regle! {
    pub struct LeJourMeme {
        pub des: MotsDuTexte,
    }
}

regle! {
    pub struct DesQuePossible {
        pub des: MotsDuTexte,
    }
}

impl BaseDesObligations {
    pub fn delai_dit(&self, delai: &Delai) -> String {
        match delai {
            Delai::Signalement(d) => format!("dans les {} qui suivent {}", self.delais.signalement, d.apres.as_str()),
            Delai::MaladieProfessionnelle(d) => format!("dans les {} qui suivent {}", self.delais.maladie_professionnelle, d.apres.as_str()),
            Delai::Accident(d) => format!("dans les {}, dimanches et jours fériés non compris, qui suivent {}", self.delais.accident, d.apres.as_str()),
            Delai::LeJourMeme(d) => d.des.to_string(),
            Delai::DesQuePossible(d) => d.des.to_string(),
        }
    }

    pub fn textes_de(&self, o: &DeBase) -> Selon {
        let delai = match &o.delai {
            Delai::Signalement(_) => &self.delai_d_un_signalement,
            Delai::Accident(d) | Delai::MaladieProfessionnelle(d) => &d.source,
            Delai::LeJourMeme(d) => &d.source,
            Delai::DesQuePossible(d) => &d.source,
        };
        Selon::from(&o.source).avec(delai)
    }
}

regles! {
    pub struct Suites {
        pub reserves: Reserves,
        pub report: Fondement,
        pub feuille_accident: FeuilleDAccident,
    }
}

regle! {
    pub struct Reserves {}
    designe {
        pub libelle: Mots,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JourDuReport {
    PremierJourOuvrableSuivant,
}

impl socle::valeur_de_texte::Designation for JourDuReport {}

regle! {
    pub struct FeuilleDAccident {}
    designe {
        pub libelle: Mots,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CleDObligation {
    SignalementArret,
    SignalementArretRectificatif,
    SignalementReprise,
    SignalementFinContrat,
    DeclarationAccident,
    DeclarationMaladieProfessionnelle,
    AttestationSalaire,
}

impl CleDObligation {
    pub fn nom(self) -> &'static str {
        match self {
            CleDObligation::SignalementArret => "signalement_arret",
            CleDObligation::SignalementArretRectificatif => "signalement_arret_rectificatif",
            CleDObligation::SignalementReprise => "signalement_reprise",
            CleDObligation::SignalementFinContrat => "signalement_fin_contrat",
            CleDObligation::DeclarationAccident => "declaration_accident",
            CleDObligation::DeclarationMaladieProfessionnelle => "declaration_maladie_professionnelle",
            CleDObligation::AttestationSalaire => "attestation_salaire",
        }
    }

    pub fn de_son_nom(nom: &str) -> Option<CleDObligation> {
        [
            CleDObligation::SignalementArret,
            CleDObligation::SignalementArretRectificatif,
            CleDObligation::SignalementReprise,
            CleDObligation::SignalementFinContrat,
            CleDObligation::DeclarationAccident,
            CleDObligation::DeclarationMaladieProfessionnelle,
            CleDObligation::AttestationSalaire,
        ]
        .into_iter()
        .find(|c| c.nom() == nom)
    }
}

impl Serialize for CleDObligation {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.nom())
    }
}

impl std::fmt::Display for CleDObligation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.nom())
    }
}

impl LesObligations {
    pub fn de(&self, cle: CleDObligation) -> &DeBase {
        match cle {
            CleDObligation::SignalementArret => &self.signalement_arret,
            CleDObligation::SignalementArretRectificatif => &self.signalement_arret_rectificatif,
            CleDObligation::SignalementReprise => &self.signalement_reprise,
            CleDObligation::SignalementFinContrat => &self.signalement_fin_contrat,
            CleDObligation::DeclarationAccident => &self.declaration_accident,
            CleDObligation::DeclarationMaladieProfessionnelle => &self.declaration_maladie_professionnelle,
            CleDObligation::AttestationSalaire => &self.attestation_salaire,
        }
    }
}

impl DeBase {
    pub fn sauf(&self) -> &[MotifDArret] {
        match &self.sauf_motifs {
            Some(s) => &s.codes,
            None => &[],
        }
    }

    pub fn nait_du(&self, motif: MotifDArret) -> bool {
        self.motifs.iter().flatten().any(|m| *m == motif)
    }

    pub fn presume(&self) -> R<String> {
        self.connaissance_presumee.as_ref().map(|m| m.as_str().to_string()).ok_or_else(|| livree("connaissance_presumee"))
    }

    pub fn lieux(&self) -> impl Iterator<Item = &Lieu> {
        self.lieux.iter().flatten()
    }
}

#[track_caller]
fn livree(cle: &str) -> Echec {
    socle::echec::livree(&BASE, cle)
}

const BASE: CheminRelatif = CheminRelatif::du_moteur("obligations-base.json");

pub fn base() -> R<Arc<BaseDesObligations>> {
    Ok(crate::grammaire::calculs()?.mesures.obligations.clone())
}

pub(crate) fn textes_livres() -> R<Arc<TextesDesObligations>> {
    static CACHE: OnceLock<Arc<TextesDesObligations>> = OnceLock::new();
    socle::forme::livree(&CACHE, crate::donnee!("obligations-base.json"), socle::du_logiciel!("Les obligations livrées avec le logiciel ne se lisent pas."), Ok)
}
