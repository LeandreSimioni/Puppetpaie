//! LA RELEVE DES REPONSES « JE SIGNE », cote boite : ce que la releve rend (`ReleveSignatures`, `SignatureRecue`), la
//! reponse a un code attendu cherchee dans la boite et triee strictement (`chercher_reponse`), et le contrat contresigne
//! renvoye au salarie, note au journal (`renvoyer_contresigne`). Ce qui se passe entre les deux (la preuve archivee, le
//! contrat contresigne, ce qui revient sur la ligne de l'envoi) est fabrique et note par `moteur`.
//!
//! LE TRI STRICT. La boite cherche le code partout (objet, corps, pieces jointes) ; on trie ensuite :
//! - notre propre envoi est ecarte par son identifiant (le `Message-ID` note avec la demande, relu dans chaque message), et
//!   par sa phrase (« bouton « Je signe » ») -- pas par son expediteur : en test le salarie, c'est nous ;
//! - le code doit figurer dans la partie ECRITE de la reponse, avant la citation du message d'origine
//!   (`courriel_lecture::texte_propre`) ;
//! - elle doit venir de l'adresse a laquelle le contrat a ete envoye : une reponse venue d'ailleurs est signalee, pas
//!   retenue.

use std::path::{Path, PathBuf};



use crate::courriel::Courriel;
use crate::courriel_lecture as lecture;
use documents::fiche_questionnaire::CodeDeDemande;
use crate::envoi::{self, Message};
use crate::etats::Attendue;
use crate::journal::{self, ContratAttendu, DetailContresigne, Envoi, Ligne};
use socle::mode::Mode;
use socle::echec::R;
use socle::mois::{Graphie, Mois};
use socle::paris::Moment;

/// La fin du nom de l'exemplaire contresigne d'un contrat (le contrat parti, `<souche>` ; contresigne, `<souche>_signe.pdf`) :
/// la piece jointe du courriel qui le renvoie au signataire. Ses lecteurs passent par `nom_contresigne` et
/// `souche_contresignee`.
const SUFFIXE_CONTRESIGNE: &str = "signe.pdf";

/// Le nom de l'exemplaire contresigne du contrat de souche `souche`.
pub fn nom_contresigne(souche: &str) -> String {
    format!("{}_{}", souche, SUFFIXE_CONTRESIGNE)
}

/// La souche du contrat dont `nom` est l'exemplaire contresigne ; aucune si `nom` n'en est pas un.
pub fn souche_contresignee(nom: &str) -> Option<&str> {
    nom.strip_suffix(SUFFIXE_CONTRESIGNE)?.strip_suffix('_')
}

const SUJET_CONTRESIGNE: &str = "Ton contrat signé - {spectacle}";
/// Le contrat d'un permanent ne porte pas de spectacle.
const SUJET_CONTRESIGNE_SANS_SPECTACLE: &str = "Ton contrat signé";
const SUJET_CONTRESIGNE_PLURIEL: &str = "Tes contrats signés - {mois} {annee}";
const CORPS_CONTRESIGNE: &str = "Bonjour {prenom},\n\nNous avons bien reçu ta signature le {quand}. Ci-joint {quoi}, signé des deux parties : c'est l'exemplaire à conserver.\n\nBien à toi,\n{signataire}\n{raison_sociale}\n";

// ------------------------------------------------------------------ ce que la releve rend

/// Une signature trouvee, notee, contresignee (si elle a pu l'etre).
#[derive(Debug, Clone, serde::Serialize)]
pub struct SignatureRecue {
    pub mois: Mois,
    pub salarie: droit::contexte::IdSalarie,
    pub nom: String,
    pub code: CodeDeDemande,
    pub adresse: droit::fiche::Courriel,
    /// La date du message.
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub quand: Moment,
    /// `[{salarie, debut, fin, numero, spectacle, fichier, avenant, mois}]`, tels que le journal les donne.
    pub contrats: Vec<ContratAttendu>,
    pub fichier_signe: Vec<socle::fichiers::NomDeFichier>,
    pub preuve: String,
    pub renvoye: bool,
}

/// Combien de signatures attendaient, celles qui sont arrivees, ce qui a empeche le reste (`incidents` : la boite, le
/// transport, une reponse qui ne se lit pas). `illisibles` : les contrats dont ce qui attend ne se lit pas ; ils ne se
/// relevent pas, et chacun se dit sur sa ligne (il n'empeche rien d'autre).
#[derive(Debug, Clone, serde::Serialize)]
pub struct ReleveSignatures {
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub quand: Moment,
    pub attendues: usize,
    pub recues: Vec<SignatureRecue>,
    pub incidents: Vec<String>,
    pub illisibles: Vec<String>,
}

impl ReleveSignatures {
    pub fn nouvelle() -> ReleveSignatures {
        ReleveSignatures { quand: socle::temps::secondes().a_la_seconde(), attendues: 0, recues: Vec::new(), incidents: Vec::new(), illisibles: Vec::new() }
    }

    /// La phrase de la veille, vide quand rien n'etait attendu ni arrive : contrat par contrat, chaque salarie et les
    /// numeros de ce qu'il a signe (une reponse « Je signe » porte tous les contrats d'une demande).
    pub fn resume(&self) -> String {
        if self.attendues == 0 && self.recues.is_empty() {
            return String::new();
        }
        if self.recues.is_empty() {
            let s = if self.attendues > 1 { "s" } else { "" };
            return format!("{} demande{} de signature en attente, aucune réponse arrivée", self.attendues, s);
        }
        let mut n = 0;
        let qui: Vec<String> = self
            .recues
            .iter()
            .map(|r| {
                let numeros: Vec<String> = r
                    .contrats
                    .iter()
                    .map(|c| {
                        n += 1;
                        match (c.avenant, c.numero.as_ref()) {
                            (Some(a), Some(n)) => format!("avenant {} au {}", a, n),
                            (Some(a), None) => format!("avenant {} au contrat sans numéro", a),
                            (None, Some(n)) => n.to_string(),
                            (None, None) => "contrat sans numéro".to_string(),
                        }
                    })
                    .collect();
                format!("{} ({})", r.nom, numeros.join(", "))
            })
            .collect();
        format!("{} revenu{} signé{} : {}", if n > 1 { format!("{} contrats", n) } else { "1 contrat".into() }, if n > 1 { "s" } else { "" }, if n > 1 { "s" } else { "" }, qui.join(" ; "))
    }

    /// La releve telle qu'une route la rend : ce qu'elle a trouve, et sa phrase (`resume`).
    pub fn dite(self) -> ReleveDite {
        let resume = self.resume();
        ReleveDite { releve: self, resume }
    }
}

/// La releve et sa phrase (`ReleveSignatures::dite`).
#[derive(Debug, Clone, serde::Serialize)]
pub struct ReleveDite {
    #[serde(flatten)]
    pub releve: ReleveSignatures,
    pub resume: String,
}

/// Les `Message-ID` de NOS envois pour cette demande, tels qu'ecrits : un identifiant RECU (de la boite, d'un en-tete) est
/// le texte d'un tiers, qui se compare a eux.
pub fn identifiants_de(a: &Attendue) -> Vec<&str> {
    a.envoyes.iter().map(|i| i.texte()).collect()
}

// ------------------------------------------------------------------ la reponse

/// La reponse retenue a un code : son identifiant dans la boite, le message tel qu'il est arrive, son auteur (l'adresse
/// a laquelle la demande est partie), sa date.
pub struct Reponse {
    pub identifiant: String,
    pub brut: Vec<u8>,
    pub de: droit::fiche::Courriel,
    pub quand: Moment,
}

/// LA REPONSE A LA DEMANDE `a` (une signature attendue, `etats::signatures_attendues`), triee strictement. `expediteur` :
/// la boite de la compagnie. Ce qui ecarte une reponse se dit dans `incidents`. `Err` : la boite ne repond pas (une erreur
/// de transport ne se corrige pas en essayant le code suivant).
pub fn chercher_reponse(client: &mut dyn Courriel, a: &Attendue, expediteur: &str, incidents: &mut Vec<String>) -> Result<Option<Reponse>, ()> {
    // Une demande partie sans adresse (remise en main propre) n'attend pas de reponse par courriel.
    let Some(a_adresse) = a.adresse.clone() else { return Ok(None) };
    let (code, a_nom) = (a.code.clone(), a.qui());
    let envoyes = identifiants_de(a);
    let identifiants = match client.rechercher(&format!("\"{}\"", code), 10) {
        Ok(i) => i,
        Err(e) => {
            incidents.push(format!("Recherche de {} : {}", code, e.phrase));
            return Err(());
        }
    };
    for ident in identifiants {
        if envoyes.contains(&ident.as_str()) {
            continue; // notre propre demande
        }
        let brut = match client.message_brut(&ident) {
            Ok(b) => b,
            Err(e) => {
                incidents.push(format!("Lecture du message {} : {}", ident, e.phrase));
                continue;
            }
        };
        // Un bloc d'en-tetes rompu se recoupe, et le message se lit quand meme.
        let lu = lecture::recouper_les_entetes(&brut);
        let m = match mailparse::parse_mail(&lu) {
            Ok(m) => m,
            Err(e) => {
                incidents.push(format!("Lecture du message {} : {}", ident, e));
                continue;
            }
        };
        if lecture::identifiant_de(&m).is_some_and(|i| envoyes.contains(&i.as_str())) {
            continue; // notre propre demande, par son en-tete
        }
        let texte = lecture::texte_propre(&m);
        if !texte.to_uppercase().contains(code.texte()) {
            continue; // le code n'est que dans la citation
        }
        if texte.contains("bouton « Je signe »") {
            continue; // notre demande elle-meme (envoyee avant que son identifiant soit note)
        }
        let de = match lecture::adresse_de(&m) {
            lecture::Expediteur::Adresse(de) => de,
            sans_adresse => {
                incidents.push(format!(
                    "{} : une reponse portant {} ne dit pas d'ou elle vient ({}) ; elle n'est pas retenue.",
                    a_nom,
                    code,
                    sans_adresse.pourquoi_aucune_adresse()
                ));
                continue;
            }
        };
        if de == expediteur && de != *a_adresse {
            continue; // un autre de nos envois (le contresigne)
        }
        if de != *a_adresse {
            incidents.push(format!("{} : une reponse portant {} vient de {} et non de {} ; elle n'est pas retenue.", a_nom, code, de, a_adresse));
            continue;
        }
        let quand = lecture::date_de(&m, socle::temps::secondes().a_la_seconde());
        // Elle vient de l'adresse de la demande, a la lettre pres.
        return Ok(Some(Reponse { identifiant: ident, brut: brut.clone(), de: a_adresse, quand }));
    }
    Ok(None)
}

// ------------------------------------------------------------------ le contresigne

/// Ce qui part avec le contrat contresigne.
pub struct Contresigne<'a> {
    /// La demande (`etats::signatures_attendues`).
    pub a: &'a Attendue,
    /// Les contrats qu'elle porte, chacun avec son `avenant` quand c'en est un.
    pub contrats: &'a [ContratAttendu],
    pub est_avenant: bool,
    /// L'adresse de la reponse, et sa date lisible.
    pub de: &'a str,
    pub quand_lisible: &'a str,
    /// Les PDF contresignes.
    pub signes: &'a [PathBuf],
    pub signataire: &'a str,
    pub raison: &'a str,
    pub expediteur: &'a str,
    /// Le mois de la demande, pour l'objet.
    pub mois: Mois,
}

/// LE CONTRAT CONTRESIGNE, RENVOYE AU SALARIE, puis sa ligne `contrat-contresigne` au journal. `qui` : la ligne.
pub fn renvoyer_contresigne(racine: &Path, client: &mut dyn Courriel, c: &Contresigne, qui: &str) -> R<()> {
    let a = c.a;
    let nb = c.contrats.len();
    let mut spectacles: Vec<Option<&str>> = Vec::new();
    for x in c.contrats {
        if !spectacles.contains(&x.spectacle.as_deref()) {
            spectacles.push(x.spectacle.as_deref());
        }
    }
    // Le numero de l'avenant : celui du contrat, sinon celui de la demande.
    let numero = c.contrats.first().and_then(|x| x.avenant.or(a.avenant));
    let avenant_signe = if nb == 1 { "Ton avenant signé" } else { "Tes avenants signés" };
    let (sujet, quoi) = if c.est_avenant {
        (
            match spectacles[0] {
                Some(s) => format!("{} - {}", avenant_signe, s),
                None => avenant_signe.to_string(),
            },
            match (nb, numero) {
                (1, Some(n)) => format!("l'avenant n° {} à ton contrat", n),
                (1, None) => "l'avenant à ton contrat".to_string(),
                _ => format!("tes {} avenants (un document chacun)", nb),
            },
        )
    } else {
        (
            if nb == 1 || spectacles.len() == 1 {
                match spectacles[0] {
                    Some(s) => envoi::formater(SUJET_CONTRESIGNE, &[("spectacle", s.to_string())]),
                    None => SUJET_CONTRESIGNE_SANS_SPECTACLE.to_string(),
                }
            } else {
                envoi::formater(SUJET_CONTRESIGNE_PLURIEL, &[("mois", c.mois.nom(Graphie::Accentuee).to_string()), ("annee", c.mois.annee().to_string())])
            },
            if nb == 1 { "ton contrat d'engagement".to_string() } else { format!("tes {} contrats d'engagement (un par page)", nb) },
        )
    };
    let prenom = a.prenom.clone().ok_or_else(|| socle::fichiers::absent("prenom"))?;
    let nom = a.nom.clone().ok_or_else(|| socle::fichiers::absent("nom"))?;
    let message = Message {
        pour: a.salarie.clone(),
        nom: nom.clone(),
        destinataire: c.de.to_string(),
        sujet,
        corps: envoi::formater(
            CORPS_CONTRESIGNE,
            &[
                ("prenom", prenom),
                ("quand", c.quand_lisible.to_string()),
                ("quoi", quoi),
                ("signataire", c.signataire.to_string()),
                ("raison_sociale", c.raison.to_string()),
            ],
        ),
        pieces: c.signes.to_vec(),
        html: None,
    };
    let noms_signes = c.signes.iter().map(|p| socle::fichiers::NomDeFichier::du(p)).collect::<R<Vec<_>>>()?;
    envoi::envoyer(&[message], c.expediteur, client, None, None)?;
    let detail = DetailContresigne { salarie: a.salarie.clone(), nom, code: a.code.clone(), contrats: c.contrats.to_vec(), fichiers: noms_signes };
    let mut e = Envoi::nouveau(Mode::Reel, qui, true, c.de, "contrat contresigne renvoye au salarie", detail);
    e.mois = a.mois;
    journal::noter(racine, Ligne::ContratContresigne(e), Some(&c.signes[0]), journal::Datation::Maintenant).map(|_| ())
}
