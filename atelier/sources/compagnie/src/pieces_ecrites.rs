//! LE JOURNAL DES PIECES ECRITES (`journal/dsn-ecrites.json`) : quand le moteur a ecrit chaque piece, ce qu'elle
//! declare, ce qu'une DSN porte dans son en-tete (`trace_de_la_dsn`), et le refus de recrire une piece partie.

use declarations::dsn_ecrite::TraceDeLaDsn;
use socle::echec::Classe;
use std::path::Path;

use socle::echec::erreur;
use socle::echec::Echec;
use socle::echec::R;
use disque::ecriture::ecrire_json;

fn os(chemin: &Path, e: std::io::Error) -> Echec {
    socle::echec::du_disque(chemin, &e).reclasser(Classe::Disque)
}

/// Le journal des pieces ecrites, sous la racine de la compagnie.
const DSN_ECRITES: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("journal/dsn-ecrites.json");

/// LE JOURNAL DES PIECES ECRITES (`journal/dsn-ecrites.json`) : chaque piece que le moteur ecrit -- une DSN, une
/// DPAE, un export compta -- y note QUAND, au temps du moteur (`temps.rs`, par `socle::paris::maintenant`). C'est ce que
/// l'ecran dit (« ecrit le ... ») : la date d'un fichier n'est pas celle de son ecriture (une fictive livree est
/// decompressee chez le visiteur, un banc simule le temps). `cle` : `<mois>/<fichier>`, ou `exercices/<fichier>` ;
/// `empreinte_saisie` : pour l'export compta de l'annee, les saisies qu'il declare
/// (`exercice_ecrit::empreintes_des_saisies`) ; `bulletins` : pour une DSN mensuelle, les bulletins du mois qu'elle porte
/// (`engagement::etats::BulletinsDuMois::faits`) ; `versions` : pour une DSN mensuelle, la version de
/// chaque engagement du mois sur laquelle elle s'est ecrite (`engagement::etats::declare_ces_versions`) ;
/// `versions_portees` : pour une DSN mensuelle, la version de chaque
/// engagement d'un mois passe dont elle porte la correction (`produire_regularisations::versions_portees`), que la ligne
/// du journal de son depot emporte (`versions_portees_de`) ; `dsn` : pour une DSN, ce que sa fabrication a mis dans son
/// en-tete (`declarations::dsn_ecrite::TraceDeLaDsn`).
pub fn noter_piece_ecrite(
    racine: &Path,
    cle: &str,
    empreinte_saisie: Option<EmpreinteNotee>,
    du_mois: Option<CeQuElleDeclare>,
    dsn: Option<TraceDeLaDsn>,
) -> R<()> {
    let (bulletins, versions, versions_portees) = match du_mois {
        Some(x) => (Some(x.bulletins), Some(x.versions), Some(x.versions_portees)),
        None => (None, None, None),
    };
    let mut d = journal_des_ecritures(racine)?;
    d.insert(cle.to_string(), PieceNotee { quand: socle::temps::secondes().a_la_seconde(), empreinte_saisie, bulletins, versions, versions_portees, dsn });
    ecrire_le_journal(racine, &d)
}

/// CE QU'UNE DSN MENSUELLE DECLARE, tel que sa note le garde (`PieceNotee`, ses trois cles) : les bulletins du mois, la
/// version de chacun de ses engagements, et celle de chaque engagement d'un mois passe qu'elle corrige.
#[derive(Debug, Clone)]
pub struct CeQuElleDeclare {
    pub bulletins: Vec<engagement::numeros::NumeroDeBulletin>,
    pub versions: Vec<envois::journal::Version>,
    pub versions_portees: Vec<envois::journal::Version>,
}

/// LA DSN DEJA ECRITE `cle` DECLARE LA PAIE D'AUJOURD'HUI, son contenu refait a l'identique : sa note en prend les
/// bulletins et les versions (`du_mois`), dont les numeros ont pu changer sans que rien de declare ne change, et sa trace
/// (`dsn`), qu'une note ancienne ne porte pas. Le jour de son ecriture reste : le fichier est le meme.
pub fn noter_la_reprise(racine: &Path, cle: &str, du_mois: CeQuElleDeclare, dsn: TraceDeLaDsn) -> R<()> {
    let mut d = journal_des_ecritures(racine)?;
    let Some(n) = d.get_mut(cle) else { return Ok(()) };
    (n.bulletins, n.versions, n.versions_portees, n.dsn) = (Some(du_mois.bulletins), Some(du_mois.versions), Some(du_mois.versions_portees), Some(dsn));
    ecrire_le_journal(racine, &d)
}

fn ecrire_le_journal(racine: &Path, d: &std::collections::BTreeMap<String, PieceNotee>) -> R<()> {
    let p = DSN_ECRITES.dans(racine);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| os(parent, e))?;
    }
    ecrire_json(&p, d, 2).map_err(|e| e.reclasser(Classe::Disque))
}

/// CE QUE LE MOTEUR A MIS DANS LA DSN `fichier` (`TraceDeLaDsn`), tel que sa fabrication l'a note. Le seul endroit ou
/// une DSN des sorties se relit pour cela, quand sa note ne porte pas de trace : une DSN que le moteur a ecrite avant de
/// noter sa trace (une compagnie mise a jour), une DSN qu'il n'a pas ecrite (posee a la main dans les sorties, ou
/// designee pour un essai), ou celle dont le journal des ecritures ne se lit pas. Son en-tete se lit (`dsn_lue::lire`, puis `TraceDeLaDsn::de_l_en_tete`) a chaque appel, et
/// rien ne s'ecrit : cette fonction sert aussi les routes qui lisent, et une lecture n'ecrit rien. La trace d'une DSN
/// ancienne s'ecrit quand un geste la refait.
/// `None` : un en-tete qui ne dit pas tout ce qu'une trace porte. Un fichier qui ne se lit pas se refuse, et une valeur
/// qui ne se lit pas aussi (`DsnLue::non_lues`) : une DSN des sorties est celle que le logiciel ecrit, qui ne part que
/// dans les formes de la norme (regle 7), et non une DSN venue d'un autre logiciel, qui se lit au mieux.
pub fn trace_de_la_dsn(racine: &Path, fichier: &Path) -> R<Option<TraceDeLaDsn>> {
    if let Some(t) = socle::echec::de_cote(piece_notee(racine, fichier))?.flatten().and_then(|n| n.dsn) {
        return Ok(Some(t));
    }
    let octets = disque::fichiers::octets(fichier).map_err(|e| os(fichier, e))?;
    let nom = socle::fichiers::NomDeFichier::du(fichier)?;
    let lue = declarations::dsn_lue::relire(&octets, &nom)?;
    if let Some(n) = lue.non_lues.first() {
        return Err(socle::echec::refus_avec(
            socle::mots!("Cette DSN ne suit plus la norme : elle a changé depuis que le logiciel l'a écrite. Refaites-la. Rien n'est parti."),
            socle::echec::Lieu {
                chemin: Some(fichier.to_string_lossy().into_owned()),
                detail: Some(format!("{} (« {} »)", n.genre(), n.ecrit())),
                ..socle::echec::Lieu::default()
            },
        )
        .reclasser(Classe::Refuse));
    }
    Ok(TraceDeLaDsn::de_l_en_tete(&lue))
}

/// UNE PIECE PARTIE NE SE RECRIT JAMAIS (regle 4 de `atelier/AGENTS.md` : ce qui est depose ne se regenere pas) : le
/// fichier `cible` dont le contenu est celui d'un depot reel accepte, qu'aucun retour n'a refuse (`journal/depots.jsonl`,
/// par son empreinte), ne s'ecrit pas par-dessus ; `Some(le jour de son depot)`. Chaque ecriture d'une declaration sous
/// un nom qui ne depend pas de son contenu (un signalement, la DPAE du mois, la DSN mensuelle) le lit avant d'ecrire.
pub fn partie_le(racine: &Path, cible: &Path) -> R<Option<socle::date::Jour>> {
    if !cible.is_file() {
        return Ok(None);
    }
    let empreinte = envois::journal::empreinte_fichier(cible)?;
    let lignes = envois::journal::lu(racine)?.lignes;
    Ok(lignes
        .iter()
        .filter(|l| l.mode() == socle::mode::Mode::Reel && l.accepte() && l.empreinte() == Some(&empreinte))
        .find(|l| !envois::etats::refuse_par_un_retour(l))
        .map(|l| l.quand().jour()))
}

/// `partie_le`, en refus : `cible` est parti, rien n'est ecrit.
pub fn refuser_si_partie(racine: &Path, cible: &Path) -> R<()> {
    match partie_le(racine, cible)? {
        None => Ok(()),
        Some(le) => Err(erreur(
            Classe::Refuse,
            socle::mots!(
                "{} est parti le {} : ce qui est parti ne se réécrit pas. Rien n'est écrit.",
                socle::fichiers::NomDeFichier::du(cible)?,
                le.jj_mm_aaaa()
            ),
        )),
    }
}

/// La cle d'une piece au journal des ecritures : `<son dossier>/<son nom>` (`2026-11/DPAE_Novembre2026.txt`,
/// `exercices/Compta_2026.csv`) : les deux dernieres parties de son chemin.
pub fn cle_de_piece(fichier: &Path) -> String {
    let mut parties: Vec<String> = fichier.components().rev().take(2).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    parties.reverse();
    parties.join("/")
}

/// Le journal des pieces ecrites : chaque piece sous sa cle `<mois>/<fichier>` (`PieceNotee`). Un journal absent est
/// vide ; un journal qui ne se lit pas se refuse.
pub fn journal_des_ecritures(racine: &Path) -> R<std::collections::BTreeMap<String, PieceNotee>> {
    let p = DSN_ECRITES.dans(racine);
    if !p.exists() {
        return Ok(std::collections::BTreeMap::new());
    }
    disque::forme::lire_fichier(&p, "Le journal des pièces écrites ne se lit pas.").map_err(|e| e.reclasser(Classe::Illisible))
}

/// QUAND LE MOTEUR A ECRIT CETTE PIECE, a la minute, lu au journal des ecritures (`noter_piece_ecrite`) ; `None` s'il ne
/// le dit pas. Jamais la date du fichier.
pub fn ecrit_le(racine: &Path, fichier: &Path) -> R<Option<socle::paris::Moment>> {
    Ok(piece_notee(racine, fichier)?.map(|n| n.quand.a_la_minute()))
}

/// UNE PIECE NOTEE AU JOURNAL DES ECRITURES, telle que `noter_piece_ecrite` l'ecrit : quand, ce qu'elle declare (les
/// saisies de l'export compta, les bulletins d'une DSN mensuelle), et ce qu'une DSN mensuelle corrige.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PieceNotee {
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub quand: socle::paris::Moment,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub empreinte_saisie: Option<EmpreinteNotee>,
    /// Pour une DSN mensuelle : les bulletins du mois qu'elle porte, rectificatifs compris. Absente d'une note ecrite
    /// avant qu'elle les note : cette DSN est a refaire.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bulletins: Option<Vec<engagement::numeros::NumeroDeBulletin>>,
    /// Pour une DSN mensuelle : la version de chaque engagement du mois sur laquelle elle s'est ecrite. Absente d'une note
    /// ecrite avant qu'elle les note : cette DSN est a refaire.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub versions: Option<Vec<envois::journal::Version>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub versions_portees: Option<Vec<envois::journal::Version>>,
    /// Pour une DSN : ce que sa fabrication a mis dans son en-tete (`trace_de_la_dsn`). Absente d'une note ecrite avant
    /// qu'elle se note, et d'une piece qui n'est pas une DSN.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dsn: Option<TraceDeLaDsn>,
}

/// Ce qu'une piece declare, empreinte faite : les saisies d'une annee pour l'export compta
/// (`exercice_ecrit::empreintes_des_saisies`) ; `Saisie` : l'empreinte des paies d'une DSN, telle que sa note s'ecrivait
/// avant qu'elle note ses bulletins (`PieceNotee::bulletins`), qui se lit et ne dit rien.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum EmpreinteNotee {
    Saisie(socle::fichiers::EmpreinteCourte),
    Annee(std::collections::BTreeMap<socle::mois::Mois, socle::fichiers::EmpreinteDeSaisie>),
}

/// La note de la piece `fichier` au journal des ecritures (`PieceNotee`) ; aucune si le moteur ne l'a pas ecrite.
pub fn piece_notee(racine: &Path, fichier: &Path) -> R<Option<PieceNotee>> {
    Ok(journal_des_ecritures(racine)?.remove(&cle_de_piece(fichier)))
}

/// CE QUE CETTE DSN MENSUELLE CORRIGE, tel que sa fabrication l'a note (`noter_piece_ecrite`) ; `None` si le moteur ne l'a
/// pas ecrite.
pub fn versions_portees_de(racine: &Path, fichier: &Path) -> R<Option<Vec<envois::journal::Version>>> {
    Ok(piece_notee(racine, fichier)?.and_then(|n| n.versions_portees))
}
