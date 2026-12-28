//! LA BASE DES OBLIGATIONS (`logiciel/donnees/obligations-base.json`) : chaque obligation qu'un arret ou une fin de
//! contrat fait naitre, son delai, son point de depart et ses textes. Sa forme est declaree ici et `base` est la seule
//! fonction qui lit le fichier ; le signalement (`declarations::signalement::avertissement_hors_dsn`) et le compte des
//! obligations (`routes::obligations`) la lisent par elle.

use serde::{Deserialize, Serialize};

use std::sync::{Arc, OnceLock};

use crate::arrets::MotifDArret;
use crate::avis::Selon;
use crate::source::{regle, regles, Fondement};
use socle::echec::{Echec, R};
use socle::fichiers::CheminRelatif;
use socle::valeur_de_texte::{Mots, MotsDuTexte};

regles! {
    /// `obligations-base.json` : le delai d'un signalement, que toute obligation qui se signale prend la, et chaque
    /// obligation.
    pub struct BaseDesObligations {
        pub delai_d_un_signalement: DelaiDUnSignalement,
        pub avec_la_mensuelle: AvecLaMensuelle,
        pub obligations: LesObligations,
    }
}

regle! {
    /// LE DELAI D'UN SIGNALEMENT en DSN, compte du fait qu'il declare (« Le glossaire ») : le meme pour un arret, une reprise
    /// et une fin de contrat (CSS R. 133-14, II, et son arrete).
    pub struct DelaiDUnSignalement {
        pub jours: socle::date::JoursOuvres,
    }
}

regle! {
    /// LE DELAI D'UN SIGNALEMENT QUAND L'EMPLOYEUR EST SUBROGE (« Le glossaire ») : avec la DSN mensuelle du mois de
    /// l'evenement (CSS R. 133-14, II), dans les mots du texte. Il ne court d'aucun fait : sa fin est l'echeance de cette
    /// DSN (`echeance_dsn`).
    pub struct AvecLaMensuelle {
        pub dit: MotsDuTexte,
    }
}

regles! {
    /// Les obligations que le moteur sait compter, une par cle.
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
    /// Une obligation telle que le fichier la livre : son delai, les motifs qui n'en font pas naitre, les lieux ou la faire
    /// soi-meme (hors DSN), les pieces a avoir, ce qui la suit et les textes qui la fondent. Ce que la compagnie doit savoir de
    /// plus (d'ou elle nait, ce que le moteur en infere) est dans la `note` du fichier.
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
        /// Les motifs d'arret qui la font naitre ; aucun : ce n'est pas le motif qui en decide.
        pub motifs: Option<Vec<MotifDArret>>,
        /// Le jour que le moteur presume quand la compagnie n'a pas dit quand elle l'a su.
        pub connaissance_presumee: Option<Mots>,
    }
}

regle! {
    /// Un lieu ou faire une obligation hors DSN, que la page propose et que `accident-declare` et `attestation-declare`
    /// acceptent : ce qu'en dit l'ecran (court, puis en entier), et ce que son texte en dit mot pour mot (`consignes`).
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
    /// Ce qu'il est, en entier : sa phrase, puis les consignes de son texte.
    pub fn en_entier(&self) -> String {
        std::iter::once(self.libelle.as_str()).chain(self.consignes.iter().flatten().map(MotsDuTexte::as_str)).collect::<Vec<_>>().join(" ")
    }
}

regle! {
    /// Les pieces a avoir pour la faire, et le texte qui les demande.
    pub struct Pieces {}
    designe {
        pub liste: Vec<Mots>,
    }
}

/// OU SE FAIT UNE OBLIGATION HORS DSN : les lieux que `obligations-base.json` propose (`lieux`), que la compagnie choisit en
/// la disant faite (`accident-declare`, `attestation-declare`) et que sa fiche de suivi garde. Ecrit par son mot ; un
/// autre mot se refuse a la lecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LieuHorsDsn {
    Courrier,
    NetEntreprises,
    NetEntreprisesEcran,
    NetEntreprisesEdi,
}

impl LieuHorsDsn {
    /// Tous, dans l'ordre de la liste.
    pub const TOUS: [LieuHorsDsn; 4] = [LieuHorsDsn::Courrier, LieuHorsDsn::NetEntreprises, LieuHorsDsn::NetEntreprisesEcran, LieuHorsDsn::NetEntreprisesEdi];

    /// Son mot, tel que la donnee, la charge et la fiche de suivi l'ecrivent.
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
    /// Les motifs d'arret que la DSN ne couvre pas.
    pub struct SaufMotifs {}
    designe {
        pub codes: Vec<MotifDArret>,
    }
}

regles! {
    /// LE DELAI D'UNE OBLIGATION QUI COURT D'UN FAIT (« Le glossaire »), l'un de ses cinq cas, chacun avec le fait dont il
    /// court (`apres`) : celui de tout signalement (`DelaiDUnSignalement`), des jours, des heures, le jour meme, ou au plus
    /// vite sans date butoir. Le signalement d'un employeur subroge n'en a pas : il part avec la DSN mensuelle (`AvecLaMensuelle`). Sa fin se compte a
    /// un seul endroit (`routes::obligations`, `fin_du_delai`).
    pub enum Delai {
        Signalement(DuSignalement),
        Jours(EnJours),
        HeuresHorsDimanchesEtFeries(EnHeuresHorsDimanchesEtFeries),
        LeJourMeme(LeJourMeme),
        DesQuePossible(DesQuePossible),
    }
}

regles! {
    /// Celui de tout signalement, compte de ce fait.
    pub struct DuSignalement {}
    designe {
        pub apres: Mots,
    }
}

regle! {
    pub struct EnJours {
        pub duree: socle::date::Duree<socle::date::EnJours>,
    }
    designe {
        pub apres: Mots,
    }
}

regle! {
    pub struct EnHeuresHorsDimanchesEtFeries {
        pub heures: socle::paris::DelaiEnHeures,
    }
    designe {
        pub apres: Mots,
    }
}

regle! {
    /// « Dès réception » : le jour du fait, dans les mots du texte.
    pub struct LeJourMeme {
        pub des: MotsDuTexte,
    }
}

regle! {
    /// « Le plus rapidement possible » : le texte ne fixe pas de date.
    pub struct DesQuePossible {
        pub des: MotsDuTexte,
    }
}

impl BaseDesObligations {
    /// La phrase qui dit ce delai.
    pub fn delai_dit(&self, delai: &Delai) -> String {
        match delai {
            Delai::Signalement(d) => format!("dans les {} qui suivent {}", self.delai_d_un_signalement.jours, d.apres.as_str()),
            Delai::Jours(d) => format!("dans les {} qui suivent {}", d.duree, d.apres.as_str()),
            Delai::HeuresHorsDimanchesEtFeries(d) => format!("dans les {}, dimanches et jours fériés non compris, qui suivent {}", d.heures, d.apres.as_str()),
            Delai::LeJourMeme(d) => d.des.to_string(),
            Delai::DesQuePossible(d) => d.des.to_string(),
        }
    }

    /// Les textes de l'obligation `o` : ceux qui la fondent, et celui qui fixe son delai.
    pub fn textes_de(&self, o: &DeBase) -> Selon {
        let delai = match &o.delai {
            Delai::Signalement(_) => &self.delai_d_un_signalement.source,
            Delai::Jours(d) => &d.source,
            Delai::HeuresHorsDimanchesEtFeries(d) => &d.source,
            Delai::LeJourMeme(d) => &d.source,
            Delai::DesQuePossible(d) => &d.source,
        };
        Selon::from(&o.source).avec(delai)
    }
}

regles! {
    /// Ce qui suit une declaration d'accident.
    pub struct Suites {
        pub reserves: Reserves,
        pub report: ReportDuDelai,
        pub feuille_accident: FeuilleDAccident,
    }
}

regle! {
    /// Les reserves motivees (R. 441-6) : des jours francs apres la declaration.
    pub struct Reserves {
        pub jours_francs: socle::date::Duree<socle::date::EnJours>,
    }
    designe {
        pub libelle: Mots,
    }
}

/// Le jour ou se reporte un delai qui finirait un samedi, un dimanche ou un jour ferie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JourDuReport {
    PremierJourOuvrableSuivant,
}

impl socle::valeur_de_texte::Designation for JourDuReport {}

regle! {
    /// Le report de ce delai (code de procedure civile, art. 642).
    pub struct ReportDuDelai {}
    designe {
        pub au: JourDuReport,
    }
}

regle! {
    /// La feuille d'accident a remettre au salarie (L. 441-5).
    pub struct FeuilleDAccident {}
    designe {
        pub libelle: Mots,
    }
}

/// Une obligation que le moteur sait compter : chacune est un champ de `LesObligations`, et son nom (`nom`) est la cle du
/// fichier, celle que la page et les rappels lisent.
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
    /// Son nom, la cle de `obligations-base.json`.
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

    /// L'obligation dont `nom` est le nom ; `None` pour un nom qui n'en est aucun.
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
    /// L'obligation `cle`, telle que le fichier la livre.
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
    /// Les motifs que la DSN ne couvre pas (`sauf_motifs`), aucun sinon.
    pub fn sauf(&self) -> &[MotifDArret] {
        match &self.sauf_motifs {
            Some(s) => &s.codes,
            None => &[],
        }
    }

    /// Le motif `motif` la fait-il naitre ?
    pub fn nait_du(&self, motif: MotifDArret) -> bool {
        self.motifs.iter().flatten().any(|m| *m == motif)
    }

    /// Le point de depart presume, que l'obligation doit porter quand elle court de la connaissance.
    pub fn presume(&self) -> R<String> {
        self.connaissance_presumee.as_ref().map(|m| m.as_str().to_string()).ok_or_else(|| livree("connaissance_presumee"))
    }

    /// Les lieux ou la faire soi-meme (aucun pour un signalement).
    pub fn lieux(&self) -> impl Iterator<Item = &Lieu> {
        self.lieux.iter().flatten()
    }
}

/// Une valeur que la base doit porter, et qu'elle ne porte pas.
#[track_caller]
fn livree(cle: &str) -> Echec {
    socle::echec::livree(&BASE, cle)
}

/// La table livree des obligations, sous `donnees/`.
const BASE: CheminRelatif = CheminRelatif::du_moteur("obligations-base.json");

/// `obligations-base.json`, rangé dans le programme, lu par sa forme une fois par processus.
pub fn base() -> R<Arc<BaseDesObligations>> {
    static CACHE: OnceLock<Arc<BaseDesObligations>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/obligations-base.json"), socle::du_logiciel!("Les obligations livrées avec le logiciel ne se lisent pas."), Ok)
}
