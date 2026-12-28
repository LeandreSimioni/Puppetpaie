//! LA LIGNE DU JOURNAL DES ENVOIS, telle que `journal` l'ecrit et la relit : une structure par sorte d'envoi (`Ligne`,
//! etiquetee par `quoi`), qui porte ce que toutes partagent (`Envoi` : quand, mode, accepte, flux, versions...), le
//! detail de sa sorte et ce qui en revient (`retours`). Chaque forme se lit strictement (`deny_unknown_fields`) : une
//! ligne qui porte une cle inconnue ne se lit pas. Le numero d'un contrat y est un `NumeroContrat`, le mois un `Mois`,
//! le salarie un `IdSalarie`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use declarations::dpae::EtatDeLaDpae;
use droit::contexte::IdSalarie;
use documents::fiche_questionnaire::CodeDeDemande;
use droit::fiche::{Courriel, Nic};
use droit::nature_declaration::NatureDeLaDeclaration;
use droit::type_declaration::TypeDeLaDeclaration;
use engagement::numeros::{NumeroContrat, NumeroDAvenant};
use socle::fichiers::{CheminRelatif, EmpreinteCourte, NomDeFichier};
use socle::mode::Mode;
use socle::mois::Mois;

use crate::envoi::IdDeCourriel;
use crate::retours::{IdDeFlux, StatutDuRetour, Verdict};

pub(crate) use documents::Acte;

/// Ce qui ne revient jamais d'un envoi (des documents, un contrat contresigne...) : sa liste `retours` reste vide.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Aucun {}

/// LA VERSION D'UN ENGAGEMENT QU'UN ENVOI EMPORTE (`journal::versions_du_mois`) : la cle du salarie, le numero du contrat
/// et la version ; `mois`, pour la correction d'un mois passe que porte une DSN (`produire_regularisations`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Version {
    pub salarie: IdSalarie,
    pub numero: NumeroContrat,
    pub version: engagement::stock::VersionDeLEngagement,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mois: Option<Mois>,
}

/// CE QUE TOUTE LIGNE PORTE, et le detail (`D`) et les retours (`R`) de sa sorte.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envoi<D, R> {
    /// L'heure de l'envoi (a la seconde), ou celle qu'une reprise lit dans sa piece (`journal::noter`).
    pub(crate) quand: socle::paris::InstantOuJour,
    /// D'ou vient une heure qui n'est pas celle de l'acte (une reprise, l'horloge d'une fictive) ; vide sinon.
    pub(crate) origine: String,
    pub mois: Option<Mois>,
    /// Le nom du fichier parti, sans son dossier.
    pub fichier: Option<NomDeFichier>,
    pub empreinte: Option<EmpreinteCourte>,
    pub mode: Mode,
    pub qui: String,
    pub accepte: bool,
    pub destinataire: String,
    /// Le flux que la plate-forme a donne au depot, si elle en a donne un.
    pub flux: Option<IdDeFlux>,
    pub retours: Vec<R>,
    pub reponse: String,
    /// La reponse de l'organisme archivee, relative a la compagnie.
    pub trace: Option<CheminRelatif>,
    pub detail: D,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub versions: Option<Vec<Version>>,
}

/// UNE LIGNE DU JOURNAL : une sorte d'envoi, son detail, ses retours.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "quoi", rename_all = "kebab-case")]
pub enum Ligne {
    Dsn(Envoi<DetailDsn, RetourOrganisme>),
    Dpae(Envoi<DetailDpae, RetourOrganisme>),
    Documents(Envoi<DetailDocuments, Aucun>),
    ContratSignature(Envoi<DetailSignature, RetourContrat>),
    ContratContresigne(Envoi<DetailContresigne, Aucun>),
    RegularisationCasc(Envoi<DetailCasc, Aucun>),
    DossierSalarie(Envoi<DetailDossier, Aucun>),
    FicheDemande(Envoi<DetailFiche, RetourFiche>),
}

/// `$x` sur la part commune (`Envoi`) de la ligne `$l`, quelle que soit sa sorte.
macro_rules! commun {
    ($l:expr, $e:ident => $x:expr) => {
        match $l {
            Ligne::Dsn($e) => $x,
            Ligne::Dpae($e) => $x,
            Ligne::Documents($e) => $x,
            Ligne::ContratSignature($e) => $x,
            Ligne::ContratContresigne($e) => $x,
            Ligne::RegularisationCasc($e) => $x,
            Ligne::DossierSalarie($e) => $x,
            Ligne::FicheDemande($e) => $x,
        }
    };
}

impl Ligne {
    /// LA LIGNE TELLE QU'ELLE SE LIT : une demande de signature dont la ligne dit « avenant » (`DetailSignature::acte`) ne
    /// porte que des avenants, et chacun le dit (`ContratParti::acte`) : un avenant parti sans numero ne se prend jamais pour
    /// le contrat (`ContratParti::piece`).
    pub(crate) fn lue(mut self) -> Ligne {
        if let Ligne::ContratSignature(e) = &mut self {
            if e.detail.acte == Some(ActeDuContrat::Avenant) {
                for c in e.detail.contrats.iter_mut().filter(|c| c.acte.is_none()) {
                    c.acte = Some(ActeDuContrat::Avenant);
                }
            }
        }
        self
    }

    pub fn acte(&self) -> Acte {
        match self {
            Ligne::Dsn(_) => Acte::Dsn,
            Ligne::Dpae(_) => Acte::Dpae,
            Ligne::Documents(_) => Acte::Documents,
            Ligne::ContratSignature(_) => Acte::ContratSignature,
            Ligne::ContratContresigne(_) => Acte::ContratContresigne,
            Ligne::RegularisationCasc(_) => Acte::RegularisationCasc,
            Ligne::DossierSalarie(_) => Acte::DossierSalarie,
            Ligne::FicheDemande(_) => Acte::FicheDemande,
        }
    }

    pub fn quand(&self) -> socle::paris::InstantOuJour {
        commun!(self, e => e.quand)
    }

    pub fn origine(&self) -> &str {
        commun!(self, e => &e.origine)
    }

    pub fn mois(&self) -> Option<Mois> {
        commun!(self, e => e.mois)
    }

    pub fn fichier(&self) -> Option<&NomDeFichier> {
        commun!(self, e => e.fichier.as_ref())
    }

    pub fn empreinte(&self) -> Option<&EmpreinteCourte> {
        commun!(self, e => e.empreinte.as_ref())
    }

    pub fn mode(&self) -> Mode {
        commun!(self, e => e.mode)
    }

    pub fn qui(&self) -> &str {
        commun!(self, e => &e.qui)
    }

    pub fn accepte(&self) -> bool {
        commun!(self, e => e.accepte)
    }

    pub fn destinataire(&self) -> &str {
        commun!(self, e => &e.destinataire)
    }

    pub fn flux(&self) -> Option<&IdDeFlux> {
        commun!(self, e => e.flux.as_ref())
    }

    pub fn reponse(&self) -> &str {
        commun!(self, e => &e.reponse)
    }

    pub fn trace(&self) -> Option<&CheminRelatif> {
        commun!(self, e => e.trace.as_ref())
    }

    pub fn versions(&self) -> Option<&[Version]> {
        commun!(self, e => e.versions.as_deref())
    }

    /// Le nombre de retours rattaches.
    pub fn nombre_de_retours(&self) -> usize {
        commun!(self, e => e.retours.len())
    }

    /// Les retours des organismes d'une DSN ou d'une DPAE ; aucun pour un autre envoi.
    pub fn retours_organisme(&self) -> &[RetourOrganisme] {
        match self {
            Ligne::Dsn(e) => &e.retours,
            Ligne::Dpae(e) => &e.retours,
            _ => &[],
        }
    }

    /// Le detail d'une DSN.
    pub fn dsn(&self) -> Option<&Envoi<DetailDsn, RetourOrganisme>> {
        match self {
            Ligne::Dsn(e) => Some(e),
            _ => None,
        }
    }

    /// Le detail d'une DPAE.
    pub fn dpae(&self) -> Option<&Envoi<DetailDpae, RetourOrganisme>> {
        match self {
            Ligne::Dpae(e) => Some(e),
            _ => None,
        }
    }

    pub fn signature(&self) -> Option<&Envoi<DetailSignature, RetourContrat>> {
        match self {
            Ligne::ContratSignature(e) => Some(e),
            _ => None,
        }
    }

    pub fn documents(&self) -> Option<&Envoi<DetailDocuments, Aucun>> {
        match self {
            Ligne::Documents(e) => Some(e),
            _ => None,
        }
    }

    pub fn fiche(&self) -> Option<&Envoi<DetailFiche, RetourFiche>> {
        match self {
            Ligne::FicheDemande(e) => Some(e),
            _ => None,
        }
    }

    /// CE QUI EST PARTI POUR LE SALARIE `cle` : la ligne emporte une version de l'un de ses engagements (`versions`), ou
    /// son detail le nomme (une embauche declaree, des documents servis, un contrat a signer ou contresigne, son dossier).
    /// Une demande de fiche ne le nomme pas : elle part avant que sa fiche existe, et sa reponse n'est qu'une fiche recue.
    pub fn nomme(&self, cle: &IdSalarie) -> bool {
        self.nommes().contains(cle)
    }

    /// Les salaries pour qui c'est parti (`nomme`).
    fn nommes(&self) -> std::collections::BTreeSet<&IdSalarie> {
        let du_detail: Vec<&IdSalarie> = match self {
            Ligne::Dpae(e) => e.detail.embauches.iter().map(|x| &x.salarie).collect(),
            Ligne::Documents(e) => e.detail.salaries.iter().map(|x| &x.cle).collect(),
            Ligne::ContratSignature(e) => e.detail.contrats.iter().map(|x| &x.salarie).collect(),
            Ligne::ContratContresigne(e) => vec![&e.detail.salarie],
            Ligne::DossierSalarie(e) => e.detail.salaries.iter().map(|x| &x.cle).collect(),
            Ligne::Dsn(_) | Ligne::RegularisationCasc(_) | Ligne::FicheDemande(_) => Vec::new(),
        };
        self.versions().into_iter().flatten().map(|x| &x.salarie).chain(du_detail).collect()
    }

    /// CET ENVOI A-T-IL ETE REFAIT par `suivants`, des envois partis apres lui : la meme declaration (une DSN : sa nature,
    /// son etablissement, et pour un signalement son evenement et ses salaries ; une DPAE : chacune de ses embauches), le
    /// meme courriel a chacun de ses salaries, sinon au meme destinataire.
    pub fn refait(&self, suivants: &[&Ligne]) -> bool {
        let mut memes = suivants.iter().filter(|s| s.acte() == self.acte());
        match self {
            Ligne::Dsn(e) => memes.any(|s| {
                let le_meme_evenement = || s.dsn().map(|x| x.detail.evenement) == Some(e.detail.evenement) && s.nommes() == self.nommes();
                s.nature_dsn() == self.nature_dsn() && s.etablissement() == self.etablissement() && (!self.signalement() || le_meme_evenement())
            }),
            Ligne::Dpae(e) if !e.detail.embauches.is_empty() => {
                let refaites: Vec<&EmbaucheDeclaree> = memes.filter_map(|s| s.dpae()).flat_map(|s| &s.detail.embauches).collect();
                e.detail.embauches.iter().all(|x| refaites.iter().any(|y| y.salarie == x.salarie && y.contrat.debut() == x.contrat.debut()))
            }
            _ if self.nommes().is_empty() => memes.any(|s| s.destinataire() == self.destinataire()),
            _ => {
                let servis: std::collections::BTreeSet<&IdSalarie> = memes.flat_map(|s| s.nommes()).collect();
                self.nommes().is_subset(&servis)
            }
        }
    }

    /// SA REMISE, dite seulement par les lignes qui en ont une : celles qui donnent une piece au salarie imprimee (a
    /// remettre en main propre) ou par courriel, et le notent (`remise`) : des contrats a signer, des documents
    /// (bulletins, certificats, attestations). Les autres n'ont pas de remise : une DSN, une DPAE se deposent ; une
    /// regularisation de la CASC, un dossier, une demande de fiche, un contrat contresigne ne partent que par courriel.
    pub fn remise(&self) -> Option<documents::ModeDeRemise> {
        match self {
            Ligne::ContratSignature(e) => Some(e.detail.remise),
            Ligne::Documents(e) => Some(e.detail.remise),
            Ligne::Dsn(_) | Ligne::Dpae(_) | Ligne::ContratContresigne(_) | Ligne::RegularisationCasc(_) | Ligne::DossierSalarie(_) | Ligne::FicheDemande(_) => None,
        }
    }

    /// L'etablissement (son NIC) qu'une DSN declare ; `None` : l'etablissement principal.
    pub fn etablissement(&self) -> Option<&Nic> {
        self.dsn().and_then(|e| e.detail.etablissement.as_ref())
    }

    /// La nature d'une DSN (`01` mensuelle, `04` `05` `07` `08` un signalement) ; `None` si la ligne ne la dit pas.
    pub fn nature_dsn(&self) -> Option<NatureDeLaDeclaration> {
        self.dsn().and_then(|e| e.detail.nature_declaration)
    }

    /// Une DSN de signalement (arret, reprise, fin de contrat, amorcage).
    pub fn signalement(&self) -> bool {
        self.nature_dsn().is_some_and(NatureDeLaDeclaration::signalement_envoye)
    }
}

// ------------------------------------------------------------------ la DSN et la DPAE

/// CE QUI A OUVERT UN DEPOT REEL (`routes::gestes::depot_acte::ouverture_du_reel`) : le test conforme de ce contenu
/// (son heure, son flux, son compte rendu), ou le motif, facultatif, d'un reel parti sans test.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ouverture {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flux: Option<IdDeFlux>,
    pub empreinte: EmpreinteCourte,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compte_rendu: Option<crate::retours::CompteRenduDuTest>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contournement: Option<String>,
}

/// Les montants d'une DSN deposee, chacun ecrit en texte tel que `socle::grandeurs::ecrit::texte` l'ecrit, et relu dans
/// cette seule forme (un texte que l'ecriture ne redonnerait pas se refuse).
mod versements_en_texte {
    use serde::{Deserialize, Serialize};
    use socle::grandeurs::Montant;

    /// Un montant ecrit par `ecrit::texte`.
    struct EnTexte<'a>(&'a Montant);

    impl Serialize for EnTexte<'_> {
        fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            socle::grandeurs::ecrit::texte::serialize(self.0, s)
        }
    }

    pub fn serialize<S: serde::Serializer>(v: &Option<Vec<Montant>>, s: S) -> Result<S::Ok, S::Error> {
        v.as_ref().map(|l| l.iter().map(EnTexte).collect::<Vec<_>>()).serialize(s)
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Vec<Montant>>, D::Error> {
        let Some(textes) = Option::<Vec<String>>::deserialize(d)? else { return Ok(None) };
        let mut out = Vec::with_capacity(textes.len());
        for t in textes {
            let m = socle::grandeurs::lu::en_texte::<Montant>(&t).map_err(|e| serde::de::Error::custom(e.phrase))?;
            if socle::grandeurs::ecrit::texte::texte(m).as_ref() != Ok(&t) {
                return Err(serde::de::Error::custom(format!("versement {} : un montant s'écrit en chiffres, un point avant ses décimales.", socle::fichiers::repr(&t))));
            }
            out.push(m);
        }
        Ok(Some(out))
    }
}

/// LE DETAIL D'UNE DSN : ce que le fichier deposé declare (sa nature, son type, son ordre, son etablissement, ses
/// versements), ce qui l'a ouverte, ce qui l'a fait echouer (`erreur`) ; pour un depot repris des retours
/// (`reconstruit`), ce que son bilan en dit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetailDsn {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preuve: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub erreur: Option<String>,
    pub reconstruit: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logiciel: Option<String>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub type_declaration: Option<TypeDeLaDeclaration>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fraction: Option<droit::natures::Fraction>,
    #[serde(rename = "nature", skip_serializing_if = "Option::is_none")]
    pub nature_declaration: Option<NatureDeLaDeclaration>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ordre: Option<droit::natures::NumeroDOrdre>,
    /// Les montants versés aux organismes (S21.G00.20.005), écrits en texte (`socle::grandeurs::ecrit::texte`).
    #[serde(default, skip_serializing_if = "Option::is_none", with = "versements_en_texte")]
    pub versements: Option<Vec<socle::grandeurs::Montant>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub salaries: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contrats: Option<String>,
    /// Ce qui a ete preleve sur la grille, et non sur le taux du salarie.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pas_bareme: Option<usize>,
    pub repetition: Option<Ouverture>,
    /// Ecrit en nombre, `null` quand il n'y en a pas ; une cle absente se lit vide, comme un `Option` ordinaire.
    #[serde(default, with = "droit::natures::en_nombre::option")]
    pub ordre_test: Option<droit::natures::NumeroDOrdre>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub etablissement: Option<Nic>,
    /// Le jour de l'evenement qu'un signalement declare (le dernier jour travaille d'un arret, la fin d'un contrat...) ; la
    /// ligne porte le mois de ce jour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evenement: Option<socle::date::Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub etat_envoi: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub etat_declaration: Option<Verdict>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verdict_connu: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pieces: Option<Vec<NomDeFichier>>,
}

impl DetailDsn {
    /// Le detail d'un depot de ce logiciel (`reconstruit` faux) ou repris des retours, dont rien d'autre n'est encore dit.
    pub fn nouveau(reconstruit: bool) -> DetailDsn {
        DetailDsn {
            preuve: None,
            erreur: None,
            reconstruit,
            logiciel: None,
            type_declaration: None,
            fraction: None,
            nature_declaration: None,
            ordre: None,
            versements: None,
            salaries: None,
            contrats: None,
            pas_bareme: None,
            repetition: None,
            ordre_test: None,
            etablissement: None,
            evenement: None,
            etat_envoi: None,
            etat_declaration: None,
            verdict_connu: None,
            pieces: None,
        }
    }
}

/// Une embauche qu'une DPAE declare : le salarie, le numero du contrat de son engagement, la periode de son contrat.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmbaucheDeclaree {
    pub salarie: IdSalarie,
    pub numero: Option<NumeroContrat>,
    pub contrat: socle::date::PeriodeOuverte,
}

/// LE DETAIL D'UNE DPAE : ce qui l'a ouverte, ses embauches, ce qui l'a fait echouer ; pour une DPAE reprise des
/// certificats (`reconstruit`), les embauches qu'ils attestent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetailDpae {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preuve: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub erreur: Option<String>,
    pub reconstruit: bool,
    pub repetition: Option<Ouverture>,
    pub embauches: Vec<EmbaucheDeclaree>,
    pub certificat: bool,
}

impl DetailDpae {
    /// Le detail d'un depot de ce logiciel (`reconstruit` faux) ou repris des certificats, sans embauche encore dite.
    pub fn nouveau(reconstruit: bool, certificat: bool) -> DetailDpae {
        DetailDpae { preuve: None, erreur: None, reconstruit, repetition: None, embauches: Vec::new(), certificat }
    }
}

/// Une personne du certificat de conformite d'une DPAE (nature 41, `declarations::dpae::lire_certificat`), et ce qu'elle
/// est devenue (`EtatDeLaDpae`), lu une fois dans le certificat.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonneCertifiee {
    /// Le nom et le prenom que le certificat dit ; aucun : sa zone est a blanc.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nom: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prenom: Option<String>,
    /// Le premier jour que le certificat dit ; aucun : sa zone est a blanc.
    pub embauche: Option<socle::date::Jour>,
    pub etat: EtatDeLaDpae,
    /// C_RETOUR_AR.
    pub code: declarations::dpae::CodeRetourDpae,
    /// Le libelle de son code (Format 120).
    pub libelle: String,
    pub formalites: Vec<declarations::dpae::FormaliteDpae>,
    /// Ce que la page en montre (`routes::depots`) : pose sur ce qu'une route rend, jamais ecrit ni lu au journal.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub pastille: Option<socle::ecran::Pastille>,
}

impl PersonneCertifiee {
    /// Sa pastille : enregistree, faite ; deja existante, une information ; refusee, refusee.
    pub fn pastille_due(&self) -> socle::ecran::Pastille {
        use socle::ecran::{EtatDEcran, Pastille};
        match &self.etat {
            EtatDeLaDpae::Enregistree { dossier } => Pastille::de(EtatDEcran::Fait, &format!("enregistrée — dossier {}", dossier)),
            EtatDeLaDpae::DejaExistante { .. } => Pastille::de(EtatDEcran::Information, "déjà existante"),
            EtatDeLaDpae::Refusee { .. } => Pastille::de(EtatDEcran::Refuse, self.code.libelle()),
        }
    }
}

/// CE QU'UN COMPTE RENDU DIT, lu dans sa piece (`etats::verdict_du_retour`) : son verdict, ses anomalies en phrases, et
/// pour le certificat d'une DPAE, chaque personne.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerdictDeLaPiece {
    pub verdict: Verdict,
    pub anomalies: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dpae: Option<Vec<PersonneCertifiee>>,
}

/// CE QU'UN ORGANISME A RENDU d'une DSN ou d'une DPAE : sa nature, son libelle, son statut, sa publication, et ce que sa
/// piece en dit quand elle s'est lue (`verdict`, `anomalies`, `dpae`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetourOrganisme {
    /// La nature du retour (un compte rendu, un bilan, un certificat...).
    #[serde(rename = "nature")]
    pub nature_retour: crate::retours::NatureDuRetour,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anomalies: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dpae: Option<Vec<PersonneCertifiee>>,
    pub libelle: String,
    pub statut: Option<StatutDuRetour>,
    /// L'heure ou la plate-forme l'a mis a disposition (`retours::Annonce`).
    #[serde(with = "socle::paris::ecrit::compacte::option")]
    pub publication: Option<socle::paris::Moment>,
}

impl RetourOrganisme {
    pub fn verdict(&self) -> Option<Verdict> {
        self.verdict
    }

    /// Son verdict : celui de sa piece ; sinon celui de son statut, sauf les anomalies que France Travail annonce toujours.
    pub fn juge(&self) -> Option<Verdict> {
        let du_statut = self.statut.and_then(crate::retours::StatutDuRetour::verdict);
        self.verdict.or(du_statut.filter(|v| *v != Verdict::Ano || !self.nature_retour.se_lit_dans_sa_piece()))
    }

    /// Refuse-t-il le depot ?
    pub fn ko(&self) -> bool {
        self.nature_retour.tranche_le_depot() && self.verdict == Some(Verdict::Ko)
    }

    pub fn anomalies(&self) -> Option<&[String]> {
        self.anomalies.as_deref()
    }

    pub fn personnes(&self) -> Option<&[PersonneCertifiee]> {
        self.dpae.as_deref()
    }

    /// Le meme compte rendu (sa nature et sa publication).
    pub fn meme(&self, autre: &RetourOrganisme) -> bool {
        self.nature_retour == autre.nature_retour && self.publication == autre.publication
    }

    /// Ce que sa piece en dit, pose sur lui.
    pub fn poser(&mut self, v: VerdictDeLaPiece) {
        self.verdict = Some(v.verdict);
        self.anomalies = Some(v.anomalies);
        if v.dpae.is_some() {
            self.dpae = v.dpae;
        }
    }

    /// Ce qu'un autre poste en savait de plus (un verdict), sans rien retirer.
    pub fn completer(&mut self, autre: &RetourOrganisme) {
        if self.verdict.is_none() {
            self.verdict = autre.verdict;
        }
        if self.anomalies.is_none() {
            self.anomalies = autre.anomalies.clone();
        }
        if self.dpae.is_none() {
            self.dpae = autre.dpae.clone();
        }
    }
}

// ------------------------------------------------------------------ les envois au salarie

/// Les durees d'un envoi de documents, ecrites en millisecondes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Durees {
    #[serde(with = "socle::temps::ecrit::millisecondes")]
    pub preparation: std::time::Duration,
    #[serde(with = "socle::temps::ecrit::millisecondes")]
    pub mot_de_passe: std::time::Duration,
    #[serde(with = "socle::temps::ecrit::millisecondes")]
    pub envoi: std::time::Duration,
}

/// Un salarie que des documents ont servi : ses pieces, celles qu'on a laissees de cote (`laisses`), et si c'etait un renvoi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Servi {
    pub cle: IdSalarie,
    pub nom: Option<String>,
    pub pieces: Vec<NomDeFichier>,
    /// Le brut et le net de sa paie, qu'un envoi ecrivait : ce qui a change se lit dans les paies des versions
    /// (`engagement::versions`) ; la cle se lit dans un journal deja ecrit et ne dit rien ; elle ne se reecrit pas.
    #[serde(default, skip_serializing, deserialize_with = "socle::forme::non_lue")]
    pub resume: socle::forme::NonLue,
    pub renvoi: bool,
    /// Ce qui lui restait du et que l'envoi n'a pas emporte, parce qu'on n'a coche que d'autres papiers : cela reste a
    /// envoyer. Vide, il ne s'ecrit pas : l'envoi a tout emporte.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub laisses: Vec<NomDeFichier>,
}

/// LE DETAIL D'UN ENVOI DE DOCUMENTS : les salaries servis, imprimes (`remise`) ou partis par courriel (de
/// `expediteur`) ; un envoi coupe en route dit ceux qui ont recu (`partis`) et l'adresse ou il a echoue (`echec_a`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetailDocuments {
    pub salaries: Vec<Servi>,
    pub remise: documents::ModeDeRemise,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expediteur: Option<Courriel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub durees_ms: Option<Durees>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partis: Option<Vec<Courriel>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub echec_a: Option<Courriel>,
}

/// UN CONTRAT (OU UN AVENANT) PARTI A LA SIGNATURE : son engagement (salarie, bornes, numero), sa piece, ce que le
/// contrat dit (`clauses`), et ce qu'il faut pour reconnaitre la reponse (le code, l'adresse, le message). Un avenant
/// (`acte`) dit son numero, son effet et ses modifications ; un contrat refait, celui qu'il remplace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContratParti {
    pub salarie: IdSalarie,
    pub contrat: socle::date::PeriodeOuverte,
    pub numero: Option<NumeroContrat>,
    pub fichier: NomDeFichier,
    pub spectacle: Option<String>,
    pub mois: Mois,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acte: Option<ActeDuContrat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avenant: Option<NumeroDAvenant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remplace: Option<NumeroContrat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effet: Option<socle::date::Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modifie: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modifications: Option<Vec<ArticleModifie>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clauses: Option<BTreeMap<droit::marqueurs::Marqueur, Option<String>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<CodeDeDemande>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adresse: Option<Courriel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relance: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub empreinte: Option<EmpreinteCourte>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<IdDeCourriel>,
    pub ailleurs: bool,
    /// L'empreinte du modele avec lequel ce contrat est parti (son texte et celui de son avenant), fige sous ce nom avec la compagnie
    /// (`routes::modeles_contrat::figer`) ; un avenant ne la porte pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modele: Option<EmpreinteCourte>,
    /// Le nombre de pages ou son texte s'est ecrit (`documents::contrat::Pages`), pour le refaire tel qu'il est parti ;
    /// absent, il est parti au corps ordinaire, avant que ce nombre se choisisse.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pages: Option<droit::fiche::PagesDuContrat>,
}

impl ContratParti {
    /// CE QU'EST CE PAPIER parmi ceux de son contrat, la seule cle qui le place : un avenant (son acte, ou le numero
    /// d'avenant qu'il porte) sous son numero, ou sans numero ; sinon le contrat (ou celui qui l'a refait). Un avenant
    /// n'est jamais pris pour le contrat.
    pub fn piece(&self) -> PieceDuContrat {
        match (self.acte == Some(ActeDuContrat::Avenant) || self.avenant.is_some(), self.avenant) {
            (true, Some(n)) => PieceDuContrat::Avenant(n),
            (true, None) => PieceDuContrat::AvenantSansNumero,
            (false, _) => PieceDuContrat::Contrat,
        }
    }

    /// Le numero d'avenant de ce papier, tel que sa cle le dit (`piece`) : `None` pour le contrat (et pour un avenant
    /// parti sans numero, qui ne se place pas).
    pub fn numero_d_avenant(&self) -> Option<NumeroDAvenant> {
        match self.piece() {
            PieceDuContrat::Avenant(n) => Some(n),
            PieceDuContrat::Contrat | PieceDuContrat::AvenantSansNumero => None,
        }
    }
}

/// CE QU'EST UN PAPIER PARTI parmi ceux de son contrat (`ContratParti::piece`) : le contrat (ou celui qui l'a refait), un
/// avenant sous son numero, ou un avenant parti sans numero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceDuContrat {
    Contrat,
    Avenant(NumeroDAvenant),
    AvenantSansNumero,
}

/// CE QU'EST UN CONTRAT PARTI QUI N'EST PAS LE CONTRAT LUI-MEME : un avenant (`avenant`), ou le contrat refait qui annule
/// et remplace celui qui est parti (`remplace`). Une liste du logiciel, qu'il ecrit lui-meme ; aucun acte : le contrat
/// lui-meme.
///
/// Acte d'un contrat parti : ce qu'est une pièce partie à la signature qui n'est pas le contrat lui-même : un avenant,
/// le contrat refait qui annule et remplace celui qui est parti ; aucun : le contrat. `avenant`, `remplace` : une liste
/// du logiciel, qu'il écrit lui-même. Que portent un contrat parti, le détail d'un envoi à la signature, ce qui en
/// revient, une signature attendue, une réponse relevée par courriel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActeDuContrat {
    Avenant,
    Remplace,
}

/// D'OU EST VENUE LA REPONSE A UN CONTRAT PARTI : un « Je signe » releve par courriel (`courriel`). Une liste du
/// logiciel, qu'il ecrit lui-meme ; aucune : la mention posee a la main.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OrigineDuRetourDeContrat {
    Courriel,
}

/// CE QU'UN AVENANT CHANGE, un article ou un terme : l'article du modele de contrat et son numero, l'ancien texte et le
/// nouveau (`documents::avenant::modifications`, les paragraphes `blocs` de l'article) ; ou ce qui change dit en clair
/// (`phrase`), sans numero, et le jour ou il change (`documents::avenant::changements_en_clair`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArticleModifie {
    pub numero: Option<usize>,
    pub article: String,
    pub avant: Vec<String>,
    pub apres: Vec<String>,
    pub blocs: Vec<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phrase: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jour: Option<socle::date::Jour>,
}

impl ArticleModifie {
    /// Un changement dit en clair, pas un article cite.
    pub fn en_clair(&self) -> bool {
        self.phrase.as_deref().is_some_and(|p| !p.is_empty())
    }
}

/// LE DETAIL D'UN ENVOI A LA SIGNATURE : ses contrats (ou ses avenants, `acte`), imprimes (`remise`) ou partis par
/// courriel (de `expediteur`, une relance ou non) ; un envoi coupe en route dit ceux qui ont recu et ou il a echoue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetailSignature {
    pub contrats: Vec<ContratParti>,
    pub remise: documents::ModeDeRemise,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expediteur: Option<Courriel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relance: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acte: Option<ActeDuContrat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partis: Option<Vec<Courriel>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub echec_a: Option<Courriel>,
}

/// CE QUI REVIENT D'UN CONTRAT PARTI (`routes::contrats::contrat_recu_avec`) : le contrat (salarie, periode,
/// numero, avenant), s'il est revenu signe (`recu`, ou la mention retiree), et, pour une reponse « Je signe » relevee
/// par courriel (`origine`), ce qui la prouve. `quand`, `qui`, `reponse` : la note.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetourContrat {
    pub salarie: IdSalarie,
    pub contrat: socle::date::PeriodeOuverte,
    pub recu: bool,
    pub numero: Option<NumeroContrat>,
    pub nom: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avenant: Option<NumeroDAvenant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origine: Option<OrigineDuRetourDeContrat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<CodeDeDemande>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adresse: Option<Courriel>,
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub quand: socle::paris::Moment,
    /// L'identifiant de la reponse dans la boite (son UID IMAP) : celui d'un message recu, pas un `Message-ID`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preuve: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fichier_signe: Option<NomDeFichier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mention: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acte: Option<ActeDuContrat>,
    pub qui: String,
    pub reponse: String,
}

impl RetourContrat {
    /// Une reponse « Je signe » relevee par courriel.
    pub fn par_courriel(&self) -> bool {
        self.origine == Some(OrigineDuRetourDeContrat::Courriel)
    }
}

/// UN AVENANT PARTI (`etats::avenants_par_contrat`), tel que sa ligne l'ecrit : son numero, quand et dans quel mois il
/// est parti, sa piece, son code de signature, le contrat qu'il modifie, son effet, ses modifications. S'il est revenu
/// signe, s'il attend, comment il est parti : la seule lecture du journal le dit (`engagement::departs::Papier`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AvenantParti {
    pub numero: Option<NumeroDAvenant>,
    pub quand: socle::paris::InstantOuJour,
    pub mois: Mois,
    pub fichier: NomDeFichier,
    pub code: Option<CodeDeDemande>,
    pub contrat: Option<NumeroContrat>,
    pub effet: Option<socle::date::Jour>,
    pub modifications: Vec<ArticleModifie>,
}

/// UN CONTRAT QUE LA SIGNATURE ATTEND (`etats::signatures_attendues`), et que le contrat contresigne renvoie.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContratAttendu {
    pub salarie: IdSalarie,
    pub contrat: socle::date::PeriodeOuverte,
    pub numero: Option<NumeroContrat>,
    pub spectacle: Option<String>,
    pub fichier: NomDeFichier,
    pub avenant: Option<NumeroDAvenant>,
    pub mois: Mois,
}


/// LE DETAIL DU CONTRAT CONTRESIGNE RENVOYE AU SALARIE : qui, sous quel code, ses contrats, les PDF contresignes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetailContresigne {
    pub salarie: IdSalarie,
    pub nom: String,
    pub code: CodeDeDemande,
    pub contrats: Vec<ContratAttendu>,
    pub fichiers: Vec<NomDeFichier>,
}

/// Une annee de la regularisation CASC-SVP : son montant, et le jour du virement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnneeCasc {
    pub annee: socle::mois::Annee,
    pub vire_le: socle::date::Jour,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize", deserialize_with = "socle::grandeurs::ecrit::texte::deserialize")]
    pub montant: socle::grandeurs::Montant,
}

/// LE DETAIL DE LA REGULARISATION CASC-SVP envoyee a Audiens et au CASC-SVP : ses annees, ses mois, son total, les
/// messages gardes (`eml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetailCasc {
    pub annees: Vec<AnneeCasc>,
    pub mois: Vec<Mois>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize", deserialize_with = "socle::grandeurs::ecrit::texte::deserialize")]
    pub total: socle::grandeurs::Montant,
    pub expediteur: Courriel,
    pub eml: Vec<NomDeFichier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partis: Option<Vec<Courriel>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub echec_a: Option<Courriel>,
}

/// CE QU'UN SALARIE A RECU : la piece de son dossier ; ou, avec le `mois` ou il est range, un papier de son contrat renvoye
/// en copie, tel qu'il etait parti.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DossierServi {
    pub cle: IdSalarie,
    pub piece: Option<NomDeFichier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mois: Option<Mois>,
}

/// LE DETAIL DE L'ENVOI DU DOSSIER AUX SALARIES : la periode, ce qu'il porte, qui l'a recu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetailDossier {
    pub periode: String,
    pub categories: Vec<documents::CategorieDeDocument>,
    pub salaries: Vec<DossierServi>,
    pub expediteur: Courriel,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partis: Option<Vec<Courriel>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub echec_a: Option<Courriel>,
}

impl DetailDossier {
    /// Des papiers de contrat renvoyes en copie, et non des dossiers : chacun dit le mois ou il est range.
    pub fn des_papiers_en_copie(&self) -> bool {
        !self.salaries.is_empty() && self.salaries.iter().all(|s| s.mois.is_some())
    }
}

/// LE DETAIL D'UNE DEMANDE DE FICHE : son code, a qui, et l'identifiant du message parti.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetailFiche {
    pub code: CodeDeDemande,
    pub adresse: Courriel,
    /// Le prenom pour lui ecrire, s'il a ete dit.
    pub prenom: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<IdDeCourriel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expediteur: Option<Courriel>,
    /// Les questions que le courriel parti portait, avec leur information : la preuve de ce qui a ete demande (BOSS,
    /// frais professionnels, § 2200 : l'employeur prouve l'information). Absentes d'une demande d'avant cette cle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub questions: Option<Vec<documents::fiche_questionnaire::Question>>,
}

/// CE QUI REVIENT D'UNE DEMANDE DE FICHE : la fiche recue (la cle de la fiche, illisible ou non, ses erreurs, le
/// message), ou la demande abandonnee.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetourFiche {
    pub code: CodeDeDemande,
    pub abandon: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub salarie: Option<IdSalarie>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub illisible: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub erreurs: Option<usize>,
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub quand: socle::paris::Moment,
    pub qui: String,
    /// L'adresse d'ou la reponse est vraiment venue (`courriel_lecture::Expediteur::Adresse`, la seule retenue) : celle
    /// de la demande (`DetailFiche::adresse`), ou une autre (un alias de la personne), la reponse etant alors retenue
    /// comme si elle venait de celle de la demande.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub de: Option<Courriel>,
    /// L'identifiant de la reponse dans la boite (son UID IMAP) : celui d'un message recu, pas un `Message-ID`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    pub reponse: String,
}

/// UN ENVOI COUPE EN ROUTE (`ligne_d_envoi::noter_echec_d_envoi`) : son detail dit ceux qui ont recu et l'adresse ou il
/// a echoue.
pub trait EnRoute {
    fn coupe(&mut self, partis: Vec<Courriel>, echec_a: Courriel);
}

macro_rules! en_route {
    ($($t:ty),*) => {
        $(impl EnRoute for $t {
            fn coupe(&mut self, partis: Vec<Courriel>, echec_a: Courriel) {
                self.partis = Some(partis);
                self.echec_a = Some(echec_a);
            }
        })*
    };
}

en_route!(DetailDocuments, DetailSignature, DetailCasc, DetailDossier);
