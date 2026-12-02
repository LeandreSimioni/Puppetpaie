//! LES MESSAGES DE L'EDITEUR (Leandre, 02/12/2026 : « J'aimerais bien pouvoir dire des trucs quand les gens ouvrent le
//! logiciel. J'aimerais bien pouvoir leur faire des messages »). Ils arrivent avec la mise a jour, dans une donnee livree
//! (`donnees/messages.json`, sa forme : `MessagesLivres`), sans reseau. La boite de l'ouverture (`rappels`) rend ceux que
//! la compagnie n'a pas encore lus, chacun avec son geste « Lu » (`message-lu`), qui le note dans ses fichiers
//! (`config/messages-lus.json`, sa forme : `MessagesLus`) : il ne revient plus. Un fichier sans message, rien ne se dit.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use droit::contexte::Contexte;
use socle::date::Jour;
use socle::echec::{erreur, Classe, R};

use crate::catalogue::{Affiche, Forme, Route};
use crate::declaration::{charge, dit, ParSaForme, ValeurDeLaCharge};
use crate::enveloppe::{Dite, Phrase};
use crate::imprevus::GesteDeRoute;
use crate::SansCharge;

/// Ce que dit le geste qui note un message lu.
const LU: Affiche = Affiche::new("Lu");

/// L'IDENTIFIANT D'UN MESSAGE DE L'EDITEUR : ce qui le nomme d'une version a l'autre, que la compagnie note lu. Un texte
/// non vide, choisi par l'editeur.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub(crate) struct IdDuMessage(String);

impl TryFrom<String> for IdDuMessage {
    type Error = socle::echec::Echec;
    fn try_from(texte: String) -> R<IdDuMessage> {
        if texte.trim().is_empty() {
            return Err(erreur(Classe::Illisible, "L'identifiant d'un message de l'éditeur est vide."));
        }
        Ok(IdDuMessage(texte))
    }
}

impl From<IdDuMessage> for String {
    fn from(i: IdDuMessage) -> String {
        i.0
    }
}

/// Dans une charge, l'identifiant d'un message se dit en texte.
impl ValeurDeLaCharge<ParSaForme> for IdDuMessage {
    const FORME: Forme = Forme::Texte;
}

/// UN MESSAGE DE L'EDITEUR, tel que `donnees/messages.json` le livre : son identifiant, sa date, son titre, son texte.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MessageDeLEditeur {
    id: IdDuMessage,
    date: Jour,
    titre: String,
    texte: String,
}

/// `donnees/messages.json` : les messages de l'editeur que la version livre ; aucun, rien ne se dit.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MessagesLivres {
    #[serde(rename = "quoi")]
    _quoi: String,
    messages: Vec<MessageDeLEditeur>,
}

/// Les messages que la version livre (`donnees/messages.json`), la seule lecture du fichier.
fn livres() -> R<Vec<MessageDeLEditeur>> {
    let p = socle::fichiers::dossier_du_code().join("messages.json");
    let m: MessagesLivres = socle::forme::lire_fichier(&p, "Les messages de l'éditeur livrés avec le logiciel ne se lisent pas : le signaler au développeur.").map_err(|e| e.reclasser(Classe::Illisible))?;
    Ok(m.messages)
}

/// Ou la compagnie note les messages lus.
const LUS: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("config/messages-lus.json");

/// Ce qu'est `config/messages-lus.json`.
const QUOI_LUS: &str = "Les messages de l'éditeur que la compagnie a lus, et le jour.";

/// `config/messages-lus.json` : chaque message lu, et le jour ou il l'a ete.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct MessagesLus {
    quoi: String,
    lus: BTreeMap<IdDuMessage, Jour>,
}

/// Les messages que la compagnie de `racine` a lus ; aucun s'il n'existe pas. La seule lecture du fichier ; `noter_lu`
/// est la seule ecriture.
fn lus(racine: &Path) -> R<MessagesLus> {
    let p = LUS.dans(racine);
    if !socle::fichiers::existe_lu(&p)? {
        return Ok(MessagesLus { quoi: QUOI_LUS.to_string(), lus: BTreeMap::new() });
    }
    socle::forme::lire_fichier(&p, "Les messages lus de la compagnie ne se lisent pas.").map_err(|e| e.reclasser(Classe::Illisible))
}

/// UN MESSAGE QUE LA BOITE DE L'OUVERTURE MONTRE : son titre, sa date, son texte, et le geste qui le note lu.
#[derive(Debug, Serialize)]
pub(crate) struct MessageDit {
    titre: String,
    date: String,
    texte: String,
    gestes: Vec<GesteDeRoute<ChargeMessageLu, SansCharge, SansCharge>>,
}

impl MessageDit {
    /// Le message en une phrase, pour qui lit les phrases de la boite : « Nouveaux taux (02/01/2027) : … ».
    pub(crate) fn en_phrase(&self) -> String {
        format!("{} ({}) : {}", self.titre, self.date, self.texte)
    }
}

/// Parmi `livres`, ceux que la compagnie de `racine` n'a pas lus, du plus ancien au plus recent.
fn non_lus_parmi(racine: &Path, livres: Vec<MessageDeLEditeur>) -> R<Vec<MessageDit>> {
    let lus = lus(racine)?;
    let mut restent: Vec<MessageDeLEditeur> = livres.into_iter().filter(|m| !lus.lus.contains_key(&m.id)).collect();
    restent.sort_by(|a, b| a.date.cmp(&b.date));
    Ok(restent
        .into_iter()
        .map(|m| MessageDit {
            date: m.date.jj_mm_aaaa(),
            gestes: vec![GesteDeRoute::avec_cases(Route::MessageLu, ChargeMessageLu { id: m.id }, LU, Vec::new(), SansCharge {}, SansCharge {})],
            titre: m.titre,
            texte: m.texte,
        })
        .collect())
}

/// LES MESSAGES DE L'EDITEUR QUE LA COMPAGNIE N'A PAS LUS, que la boite de l'ouverture montre (`rappels`).
pub(crate) fn non_lus(ctx: &Contexte) -> R<Vec<MessageDit>> {
    non_lus_parmi(&ctx.racine, livres()?)
}

charge! {
    /// La charge de `message-lu` : le message de l'editeur que la compagnie a lu.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeMessageLu {
        id: IdDuMessage = dit("Message", "l'identifiant du message de l'éditeur (celui que rappels rend)"),
    }
}

/// Ce que rend `message-lu`.
#[derive(Debug, Serialize)]
pub(crate) struct MessageLu {
    phrase: Phrase,
    id: IdDuMessage,
}

impl Dite for MessageLu {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// `message-lu` : le message `id`, que la version livre, se note lu dans les fichiers de la compagnie ; deja lu, rien ne
/// change. Un message que la version ne livre pas se refuse, rien n'est ecrit.
pub(crate) fn noter_lu(ctx: &Contexte, charge: ChargeMessageLu) -> R<MessageLu> {
    noter_lu_parmi(&ctx.racine, ctx.aujourdhui, &livres()?, charge.id)
}

/// `noter_lu`, parmi les messages `livres`, le jour `aujourdhui`, dans la compagnie de `racine`.
fn noter_lu_parmi(racine: &Path, aujourdhui: Jour, livres: &[MessageDeLEditeur], id: IdDuMessage) -> R<MessageLu> {
    if !livres.iter().any(|m| m.id == id) {
        return Err(erreur(Classe::Refuse, format!("Aucun message de l'éditeur ne porte l'identifiant {}. Rien n'est écrit.", socle::fichiers::repr(&id.0))));
    }
    let mut l = lus(racine)?;
    if !l.lus.contains_key(&id) {
        l.lus.insert(id.clone(), aujourdhui);
        l.quoi = QUOI_LUS.to_string();
        let p = LUS.dans(racine);
        if let Some(parent) = p.parent() {
            crate::fiches::creer_dossier(parent)?;
        }
        socle::ecriture::ecrire_json(&p, &l, 2).map_err(|e| e.reclasser(Classe::Disque))?;
    }
    Ok(MessageLu { phrase: Phrase::fixe("Message lu."), id })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un message livre se montre tant que la compagnie ne l'a pas lu ; « Lu » le note, il ne revient plus ; le noter
    /// une seconde fois ne change rien ; un message que la version ne livre pas se refuse.
    #[test]
    fn un_message_lu_ne_revient_plus() -> R<()> {
        let racine = std::env::temp_dir().join(format!("puppetpaie-messages-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&racine);
        std::fs::create_dir_all(&racine).map_err(|e| erreur(Classe::Disque, e.to_string()))?;
        let livres: Vec<MessageDeLEditeur> = socle::forme::lire_texte::<MessagesLivres>(
            r#"{"quoi": "essai", "messages": [{"id": "taux-2027", "date": "2027-01-02", "titre": "Nouveaux taux", "texte": "Les taux de 2027 sont arrivés."}]}"#,
            "les messages d'essai",
        )?
        .messages;
        let jour: Jour = socle::forme::lire_texte(r#""2027-01-05""#, "le jour d'essai")?;
        assert_eq!(non_lus_parmi(&racine, livres.clone())?.len(), 1);
        let id = IdDuMessage("taux-2027".into());
        noter_lu_parmi(&racine, jour, &livres, id.clone())?;
        assert!(non_lus_parmi(&racine, livres.clone())?.is_empty());
        let avant = std::fs::read(LUS.dans(&racine)).map_err(|e| erreur(Classe::Disque, e.to_string()))?;
        noter_lu_parmi(&racine, jour, &livres, id)?;
        assert_eq!(std::fs::read(LUS.dans(&racine)).map_err(|e| erreur(Classe::Disque, e.to_string()))?, avant);
        assert!(noter_lu_parmi(&racine, jour, &livres, IdDuMessage("inconnu".into())).is_err());
        let _ = std::fs::remove_dir_all(&racine);
        Ok(())
    }
}
