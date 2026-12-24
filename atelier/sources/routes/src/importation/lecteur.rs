//! LE LECTEUR DES PIECES EN IMAGE, POUR LA FENETRE DU LOGICIEL (Léandre, 12/12/2026 : « si les gens disent oui, ça
//! télécharge des petits ingénieurs et ça les lit et ça les importe du mieux possible »). C'est celui de la page des droits
//! de puppetpaie.fr (`atelier/site/droits/reconnaissance.js`, et ses fichiers sous `ocr/` : `atelier/site/droits/
//! LISEZ-MOI.md`) ; le logiciel n'en embarque que pdf.js, qui affiche aussi les PDF (`logiciel/interface/pdf/`,
//! `js/pdf.js`), pas le reste (4 Mo). La premiere fois qu'on lit une piece scannee, la fenetre prend
//! chacun de ses fichiers au depot public, au tag de la version installee, comme le texte d'une convention
//! (`convention::adresse_servie`), puis le garde sur le poste, hors de toute compagnie.
//!
//! LE LOGICIEL NE SERT QUE DES FICHIERS DONT IL CONNAIT L'EMPREINTE (`FICHIERS`) : ce que la fenetre fait tourner est ce
//! que le depot porte a cette version, octet pour octet ; un fichier recu qui en differe ne se garde ni ne se sert. Un test
//! de structure tient chaque empreinte contre le fichier du depot.

use std::path::{Path, PathBuf};

use socle::echec::{Classe, R};
use socle::fichiers::Empreinte;

/// UN FICHIER DU LECTEUR : son chemin sous `atelier/site/droits/` (et sous l'adresse ou la fenetre le sert), ce qu'il est
/// pour le navigateur, et son empreinte SHA-256.
///
/// Fichier du lecteur des pièces en image que la fenêtre sert sous `/lecture/` : son nom dans `atelier/site/droits/`,
/// son type, son empreinte SHA-256) ; pris une fois sur le dépôt de la version et gardé dans l'installation sous son
/// empreinte.
pub struct FichierDuLecteur {
    pub nom: &'static str,
    pub mime: &'static str,
    pub empreinte: &'static str,
}

/// LES FICHIERS DU LECTEUR, et eux seuls (les licences restent au depot et sur le site).
pub const FICHIERS: &[FichierDuLecteur] = &[
    FichierDuLecteur { nom: "reconnaissance.js", mime: "text/javascript; charset=utf-8", empreinte: "8e66f873d0732ecdbb0e4600da1052dd950c73c61f0de4f704514bd6ca4a1278" },
    FichierDuLecteur { nom: "ocr/tesseract.min.js", mime: "text/javascript; charset=utf-8", empreinte: "a8e29918d098b2b06e1012bdaeffb4aec0445c5d5654709023e0bd1f442a80e8" },
    FichierDuLecteur { nom: "ocr/worker.min.js", mime: "text/javascript; charset=utf-8", empreinte: "aca1229639fc9907d86f96e825955a2b7c5716d17f3bc3acd71f9c7ab66181fc" },
    FichierDuLecteur { nom: "ocr/tesseract-core-simd-lstm.js", mime: "text/javascript; charset=utf-8", empreinte: "4135a3f6f1cccf3bc92058c1273c49bb4cff6356e1ba15d1b8b4e76e9890526b" },
    FichierDuLecteur { nom: "ocr/tesseract-core-simd-lstm.wasm", mime: "application/wasm", empreinte: "66b601224a0c4a8977bc9d92dd39841189f9ca22cc4122fcd7208cdb0961eeef" },
    FichierDuLecteur { nom: "ocr/fra.traineddata.gz", mime: "application/gzip", empreinte: "d611139672b3752c7097e671e4a1d9209dfd37f2aeb081ef6487fba3351e9255" },
    FichierDuLecteur { nom: "ocr/pdf.min.js", mime: "text/javascript; charset=utf-8", empreinte: "5b5799e6f8c680663207ac5b42ee14eed2a406fa7af48f50c154f0c0b1566946" },
    FichierDuLecteur { nom: "ocr/pdf.worker.min.js", mime: "text/javascript; charset=utf-8", empreinte: "feabdf309770ed24bba31a5467836cdc8cf639c705af27d52b585b041bb8527b" },
];

/// Le dossier du depot ou sont les fichiers du lecteur.
pub const DOSSIER_DU_DEPOT: &str = "atelier/site/droits";

/// Le dossier de l'installation ou la fenetre garde les fichiers du lecteur, chacun sous son empreinte.
const GARDES: &str = "lecteur";

/// Le depot a servi un fichier du lecteur qui n'est pas celui de cette version (son empreinte differe) : rien ne se garde.
const LECTEUR_D_UNE_AUTRE_VERSION: &str = "Le lecteur des pièces scannées reçu n'est pas celui de cette version : rien n'est gardé. Dites-le à l'éditeur par « Un problème, une idée ? ».";

/// Le temps qu'on attend que le depot reponde, puis qu'un fichier arrive en entier (le plus gros fait 3 Mo).
const ATTENTE: std::time::Duration = std::time::Duration::from_secs(10);
const DUREE: std::time::Duration = std::time::Duration::from_secs(120);

/// LE FICHIER `nom` DU LECTEUR, et ses octets, pour l'installation `installation` : celui que le logiciel embarque
/// (`livre`), ou qu'elle garde, sinon pris au depot et garde. `None` : `nom` n'est pas un fichier du lecteur. Le depot injoignable est une panne du reseau
/// (`Classe::Reseau`) ; un fichier recu qui n'a pas son empreinte se refuse et ne se garde pas.
pub fn fichier(installation: &Path, nom: &str) -> R<Option<(&'static FichierDuLecteur, Vec<u8>)>> {
    let Some(f) = FICHIERS.iter().find(|f| f.nom == nom) else { return Ok(None) };
    let garde = garde(installation, f);
    for sur_le_poste in [livre(f), garde.clone()] {
        match disque::fichiers::octets(&sur_le_poste) {
            Ok(o) if Empreinte::des_octets(&o).texte() == f.empreinte => return Ok(Some((f, o))),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(socle::echec::du_disque(&sur_le_poste, &e).reclasser(Classe::Disque)),
        }
    }
    let octets = prendre(f)?;
    disque::ecriture::ecrire_octets_sur_le_disque(&garde, &octets)?;
    Ok(Some((f, octets)))
}

/// Ou le logiciel livre le fichier `f`, s'il l'embarque.
pub fn livre(f: &FichierDuLecteur) -> PathBuf {
    compagnie::installation::logiciel().join(compagnie::INTERFACE).join(f.nom.replace("ocr/", "pdf/"))
}

/// Ou l'installation garde le fichier `f`.
fn garde(installation: &Path, f: &FichierDuLecteur) -> PathBuf {
    installation.join(GARDES).join(f.empreinte)
}

/// LE FICHIER `f`, PRIS AU DEPOT au tag de la version installee (`v<VERSION>`), et verifie par son empreinte.
fn prendre(f: &FichierDuLecteur) -> R<Vec<u8>> {
    use envois::transport::{envoyer, Panne, Requete};
    let version = compagnie::maj::courante(&compagnie::maj::dossier_installe()?)?;
    // Le depot public, tel que GitHub le sert brut, comme pour le texte d'une convention.
    let url = crate::convention::DEPOT_SERVI.joindre(&format!("v{}/{}/{}", version, DOSSIER_DU_DEPOT, f.nom));
    // La phrase dit ce que la personne a a savoir ; l'adresse et la cause vont au diagnostic.
    let injoignable = |pourquoi: &str| {
        compagnie::diagnostic::noter_moteur(&format!("Lecteur des pièces scannées : {} ne répond pas ({}).", url, pourquoi));
        socle::echec::erreur(Classe::Reseau, crate::import::LECTEUR_INJOIGNABLE.to_string())
    };
    let requete = Requete { total: Some(DUREE), ..Requete::get(&url, ATTENTE) };
    let octets = match envoyer(&requete) {
        Ok((octets, _)) => octets,
        Err(Panne::Statut { code, .. }) => return Err(injoignable(&format!("HTTP {}", code.as_str()))),
        Err(Panne::Reseau(r)) => return Err(injoignable(&r)),
        Err(Panne::Brute(e)) => return Err(injoignable(&e.phrase)),
    };
    if Empreinte::des_octets(&octets).texte() != f.empreinte {
        // Le depot a repondu, mais pas avec le fichier de cette version : ce n'est pas la connexion.
        compagnie::diagnostic::noter_moteur(&format!("Lecteur des pièces scannées : {} n'a pas l'empreinte attendue.", url));
        return Err(socle::echec::refus(LECTEUR_D_UNE_AUTRE_VERSION.to_string()));
    }
    Ok(octets)
}
